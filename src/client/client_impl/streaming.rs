use crate::error::{Mt5Error, Result};
use crate::ffi::{Mt5EventCallback, ProtocolCmd, MT5_ERR_BUFFER_TOO_SMALL};
use crate::types::*;
use std::ffi::CString;
use std::os::raw::c_int;
use std::sync::Arc;

use super::client::{ClientTransport, Mt5Client};

impl Mt5Client {
    /// Subscribe to real-time pushed market data ticks for a symbol (protocol v5+ push model).
    ///
    /// By default uses [`StreamMode::Latest`] which drops stale quotes on consumer lag to prioritize lowest latency.
    pub fn subscribe_ticks(&self, symbol: &str) -> Result<crate::stream::TickSubscription> {
        self.subscribe_ticks_with_mode(symbol, StreamMode::Latest)
    }

    /// Subscribe to real-time pushed market data ticks for a symbol with an explicit [`StreamMode`] (protocol v5+).
    pub fn subscribe_ticks_with_mode(
        &self,
        symbol: &str,
        mode: StreamMode,
    ) -> Result<crate::stream::TickSubscription> {
        let symbol = symbol.trim();
        let rx = self.event_bus.subscribe_ticks(symbol);
        let res = match &self.transport {
            ClientTransport::Direct(direct) => direct.control_symbol_cmd(
                ProtocolCmd::SubscribeTicks,
                "SubscribeTicks",
                symbol,
                None,
            ),
            ClientTransport::Dll(dll) => {
                let fn_sub = dll
                    .fn_subscribe_ticks
                    .ok_or(Mt5Error::UnsupportedFeature("SubscribeTicks"));
                match fn_sub {
                    Ok(f) => {
                        let sym_c = CString::new(symbol)?;
                        let ret = unsafe { f(sym_c.as_ptr()) };
                        if ret == 1 {
                            Ok(())
                        } else {
                            Err(Mt5Error::Other(format!(
                                "SubscribeTicks failed for {symbol} (status={ret})"
                            )))
                        }
                    }
                    Err(e) => Err(e),
                }
            }
        };
        if let Err(err) = res {
            self.event_bus.remove_tick_sender(symbol);
            return Err(err);
        }
        self.register_tick_subscription(symbol);
        Ok(crate::stream::TickSubscription::new(symbol, mode, rx))
    }

    /// Unsubscribe from real-time pushed ticks for a symbol (protocol v5+).
    pub fn unsubscribe_ticks(&self, symbol: &str) -> Result<()> {
        let symbol = symbol.trim();
        match &self.transport {
            ClientTransport::Direct(direct) => {
                direct.control_symbol_cmd(
                    ProtocolCmd::UnsubscribeTicks,
                    "UnsubscribeTicks",
                    symbol,
                    None,
                )?;
            }
            ClientTransport::Dll(dll) => {
                let fn_unsub = dll
                    .fn_unsubscribe_ticks
                    .ok_or(Mt5Error::UnsupportedFeature("UnsubscribeTicks"))?;
                let sym_c = CString::new(symbol)?;
                let ret = unsafe { fn_unsub(sym_c.as_ptr()) };
                if ret != 1 {
                    return Err(Mt5Error::Other(format!(
                        "UnsubscribeTicks failed for {symbol} (status={ret})"
                    )));
                }
            }
        }
        self.unregister_tick_subscription(symbol);
        self.event_bus.remove_tick_sender(symbol);
        Ok(())
    }

    /// Subscribe to asynchronous broker trade transaction events (protocol v5+).
    ///
    /// Returns a [`TradeSubscription`](crate::stream::TradeSubscription) wrapping the broadcast
    /// receiver with explicit consumer-side lag detection (`recv_checked()` returns
    /// [`crate::stream::StreamError::Lagged`] when the broadcast buffer overflows).
    pub fn subscribe_trade(&self) -> Result<crate::stream::TradeSubscription> {
        match &self.transport {
            ClientTransport::Direct(direct) => {
                direct.control_empty_cmd(ProtocolCmd::SubscribeTrade, "SubscribeTrade")?;
            }
            ClientTransport::Dll(dll) => {
                let fn_sub = dll
                    .fn_subscribe_trade
                    .ok_or(Mt5Error::UnsupportedFeature("SubscribeTrade"))?;
                let ret = unsafe { fn_sub() };
                if ret != 1 {
                    return Err(Mt5Error::Other(format!(
                        "SubscribeTrade failed (status={ret})"
                    )));
                }
            }
        }
        self.register_trade_subscription();
        Ok(crate::stream::TradeSubscription::new(
            self.event_bus.subscribe_trade(),
        ))
    }

    /// Unsubscribe from asynchronous broker trade transaction events (protocol v5+).
    pub fn unsubscribe_trade(&self) -> Result<()> {
        match &self.transport {
            ClientTransport::Direct(direct) => {
                direct.control_empty_cmd(ProtocolCmd::UnsubscribeTrade, "UnsubscribeTrade")?;
            }
            ClientTransport::Dll(dll) => {
                let fn_unsub = dll
                    .fn_unsubscribe_trade
                    .ok_or(Mt5Error::UnsupportedFeature("UnsubscribeTrade"))?;
                let ret = unsafe { fn_unsub() };
                if ret != 1 {
                    return Err(Mt5Error::Other(format!(
                        "UnsubscribeTrade failed (status={ret})"
                    )));
                }
            }
        }
        self.unregister_trade_subscription();
        Ok(())
    }

    /// Subscribe to depth-of-market book events for a symbol (protocol v5+).
    pub fn subscribe_book(&self, symbol: &str) -> Result<crate::stream::BookSubscription> {
        let symbol = symbol.trim();
        match &self.transport {
            ClientTransport::Direct(direct) => {
                direct.control_symbol_cmd(
                    ProtocolCmd::SubscribeBook,
                    "SubscribeBook",
                    symbol,
                    None,
                )?;
            }
            ClientTransport::Dll(dll) => {
                let fn_sub = dll
                    .fn_subscribe_book
                    .ok_or(Mt5Error::UnsupportedFeature("SubscribeBook"))?;
                let sym_c = CString::new(symbol)?;
                let ret = unsafe { fn_sub(sym_c.as_ptr()) };
                if ret != 1 {
                    return Err(Mt5Error::Other(format!(
                        "SubscribeBook failed for {symbol} (status={ret})"
                    )));
                }
            }
        }
        self.register_book_subscription(symbol);
        let rx = self.event_bus.subscribe_book(symbol);
        Ok(crate::stream::BookSubscription::with_bus(
            symbol,
            rx,
            Arc::clone(&self.event_bus),
        ))
    }

    /// Unsubscribe from depth-of-market book events for a symbol (protocol v5+).
    pub fn unsubscribe_book(&self, symbol: &str) -> Result<()> {
        let symbol = symbol.trim();
        match &self.transport {
            ClientTransport::Direct(direct) => {
                direct.control_symbol_cmd(
                    ProtocolCmd::UnsubscribeBook,
                    "UnsubscribeBook",
                    symbol,
                    None,
                )?;
            }
            ClientTransport::Dll(dll) => {
                let fn_unsub = dll
                    .fn_unsubscribe_book
                    .ok_or(Mt5Error::UnsupportedFeature("UnsubscribeBook"))?;
                let sym_c = CString::new(symbol)?;
                let ret = unsafe { fn_unsub(sym_c.as_ptr()) };
                if ret != 1 {
                    return Err(Mt5Error::Other(format!(
                        "UnsubscribeBook failed for {symbol} (status={ret})"
                    )));
                }
            }
        }
        self.unregister_book_subscription(symbol);
        self.event_bus.prune_book(symbol);
        Ok(())
    }

    /// Subscribe to real-time pushed OHLCV bars for a symbol and timeframe (protocol v7+).
    pub fn subscribe_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
    ) -> Result<tokio::sync::broadcast::Receiver<Bar>> {
        let tf_raw = timeframe.to_mt5_const();
        let symbol = symbol.trim();
        match &self.transport {
            ClientTransport::Direct(direct) => {
                direct.control_symbol_cmd(
                    ProtocolCmd::SubscribeBars,
                    "SubscribeBars",
                    symbol,
                    Some(tf_raw),
                )?;
            }
            ClientTransport::Dll(dll) => {
                let fn_sub = dll
                    .fn_subscribe_bars
                    .ok_or(Mt5Error::UnsupportedFeature("SubscribeBars"))?;
                let sym_c = CString::new(symbol)?;
                let ret = unsafe { fn_sub(sym_c.as_ptr(), tf_raw) };
                if ret != 1 {
                    return Err(Mt5Error::Other(format!(
                        "SubscribeBars failed for {symbol} tf={tf_raw} (status={ret})"
                    )));
                }
            }
        }
        self.register_bars_subscription(symbol, timeframe);
        Ok(self.event_bus.subscribe_bars(symbol, tf_raw))
    }

    /// Unsubscribe from real-time pushed OHLCV bars for a symbol and timeframe (protocol v7+).
    pub fn unsubscribe_bars(&self, symbol: &str, timeframe: Timeframe) -> Result<()> {
        let tf_raw = timeframe.to_mt5_const();
        let symbol = symbol.trim();
        match &self.transport {
            ClientTransport::Direct(direct) => {
                direct.control_symbol_cmd(
                    ProtocolCmd::UnsubscribeBars,
                    "UnsubscribeBars",
                    symbol,
                    Some(tf_raw),
                )?;
            }
            ClientTransport::Dll(dll) => {
                let fn_unsub = dll
                    .fn_unsubscribe_bars
                    .ok_or(Mt5Error::UnsupportedFeature("UnsubscribeBars"))?;
                let sym_c = CString::new(symbol)?;
                let ret = unsafe { fn_unsub(sym_c.as_ptr(), tf_raw) };
                if ret != 1 {
                    return Err(Mt5Error::Other(format!(
                        "UnsubscribeBars failed for {symbol} tf={tf_raw} (status={ret})"
                    )));
                }
            }
        }
        self.unregister_bars_subscription(symbol, timeframe);
        Ok(())
    }

    /// Access the underlying [`EventBus`](crate::stream::EventBus) directly.
    pub fn event_bus(&self) -> Arc<crate::stream::EventBus> {
        Arc::clone(&self.event_bus)
    }

    /// Returns the symbols currently tracked in the active book subscription table.
    pub fn active_book_symbols(&self) -> Vec<String> {
        self.event_bus.active_book_symbols()
    }

    /// Total events dropped by the native C++ DLL buffer queue due to overflow.
    pub fn events_dropped_total(&self) -> u64 {
        match &self.transport {
            ClientTransport::Direct(direct) => direct.events_dropped_total(),
            ClientTransport::Dll(dll) => {
                if let Some(f) = dll.fn_events_dropped_total {
                    unsafe { f() }
                } else {
                    0
                }
            }
        }
    }

    /// Total orphaned events currently held by the DLL's event queue.
    pub fn get_orphan_count(&self) -> u64 {
        match &self.transport {
            ClientTransport::Direct(direct) => direct.orphan_count(),
            ClientTransport::Dll(dll) => {
                if let Some(f) = dll.fn_get_orphan_count {
                    unsafe { f() }
                } else {
                    0
                }
            }
        }
    }

    /// Register a C callback invoked by the DLL whenever an event arrives.
    ///
    /// The callback receives `(event_type: u16, payload: &[u8])`. Only one
    /// callback may be registered at a time; registering a new one replaces
    /// the previous. Returns `1` on success, a negative error code otherwise.
    #[cfg(feature = "async")]
    pub fn register_event_callback(&self, cb: Mt5EventCallback) -> Result<c_int> {
        let dll = match &self.transport {
            ClientTransport::Direct(_) => {
                return Err(Mt5Error::UnsupportedFeature("RegisterEventCallback"));
            }
            ClientTransport::Dll(dll) => dll,
        };
        let f = dll
            .fn_register_event_callback
            .ok_or(Mt5Error::UnsupportedFeature("RegisterEventCallback"))?;
        let ret = unsafe { f(cb) };
        if ret < 0 {
            return Err(Mt5Error::Other(format!(
                "RegisterEventCallback failed (rc={ret})"
            )));
        }
        Ok(ret)
    }

    /// Poll the DLL for the next available event.
    ///
    /// Returns `Ok(Some((event_type, payload)))` when an event is available,
    /// `Ok(None)` on timeout (no event), or an error on failure.
    /// The buffer is grown automatically if the DLL reports
    /// `MT5_ERR_BUFFER_TOO_SMALL`.
    #[cfg(feature = "async")]
    pub fn poll_event(&self, timeout_ms: u32) -> Result<Option<(u16, Vec<u8>)>> {
        let dll = match &self.transport {
            ClientTransport::Direct(_) => {
                return Err(Mt5Error::UnsupportedFeature("PollEvent"));
            }
            ClientTransport::Dll(dll) => dll,
        };
        let f = dll
            .fn_poll_event
            .ok_or(Mt5Error::UnsupportedFeature("PollEvent"))?;

        const INITIAL_CAP: u32 = 1024;
        let mut buf = vec![0u8; INITIAL_CAP as usize];
        let mut event_type: u16 = 0;
        let mut out_len: u32 = 0;

        loop {
            let ret = unsafe {
                f(
                    &mut event_type,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut out_len,
                    timeout_ms,
                )
            };

            match ret {
                1 if out_len > 0 => {
                    let payload = buf[..out_len as usize].to_vec();
                    return Ok(Some((event_type, payload)));
                }
                0 => return Ok(None),
                MT5_ERR_BUFFER_TOO_SMALL => {
                    let required = out_len.max(1) as usize;
                    if required > buf.len() {
                        buf.resize(required, 0);
                    }
                    continue;
                }
                ret if ret < 0 => {
                    return Err(Mt5Error::Other(format!("PollEvent failed (rc={ret})")));
                }
                _ => return Ok(None),
            }
        }
    }
}
