use crate::error::Result;
use crate::ffi::{Mt5EventCallback, ProtocolCmd};
use crate::types::*;
use std::os::raw::c_int;
use std::sync::Arc;

use super::client::Mt5Client;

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
        let res = self.direct.control_symbol_cmd(
            ProtocolCmd::SubscribeTicks,
            "SubscribeTicks",
            symbol,
            None,
        );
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
        self.direct.control_symbol_cmd(
            ProtocolCmd::UnsubscribeTicks,
            "UnsubscribeTicks",
            symbol,
            None,
        )?;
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
        self.direct
            .control_empty_cmd(ProtocolCmd::SubscribeTrade, "SubscribeTrade")?;
        self.register_trade_subscription();
        Ok(crate::stream::TradeSubscription::new(
            self.event_bus.subscribe_trade(),
        ))
    }

    /// Unsubscribe from asynchronous broker trade transaction events (protocol v5+).
    pub fn unsubscribe_trade(&self) -> Result<()> {
        self.direct
            .control_empty_cmd(ProtocolCmd::UnsubscribeTrade, "UnsubscribeTrade")?;
        self.unregister_trade_subscription();
        Ok(())
    }

    /// Subscribe to depth-of-market book events for a symbol (protocol v5+).
    pub fn subscribe_book(&self, symbol: &str) -> Result<crate::stream::BookSubscription> {
        let symbol = symbol.trim();
        self.direct.control_symbol_cmd(
            ProtocolCmd::SubscribeBook,
            "SubscribeBook",
            symbol,
            None,
        )?;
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
        self.direct.control_symbol_cmd(
            ProtocolCmd::UnsubscribeBook,
            "UnsubscribeBook",
            symbol,
            None,
        )?;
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
        self.direct.control_symbol_cmd(
            ProtocolCmd::SubscribeBars,
            "SubscribeBars",
            symbol,
            Some(tf_raw),
        )?;
        self.register_bars_subscription(symbol, timeframe);
        Ok(self.event_bus.subscribe_bars(symbol, tf_raw))
    }

    /// Unsubscribe from real-time pushed OHLCV bars for a symbol and timeframe (protocol v7+).
    pub fn unsubscribe_bars(&self, symbol: &str, timeframe: Timeframe) -> Result<()> {
        let tf_raw = timeframe.to_mt5_const();
        let symbol = symbol.trim();
        self.direct.control_symbol_cmd(
            ProtocolCmd::UnsubscribeBars,
            "UnsubscribeBars",
            symbol,
            Some(tf_raw),
        )?;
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

    /// Total events dropped by the client event buffer due to overflow.
    pub fn events_dropped_total(&self) -> u64 {
        self.direct.events_dropped_total()
    }

    /// Total orphaned events currently held by the client event queue.
    pub fn get_orphan_count(&self) -> u64 {
        self.direct.orphan_count()
    }

    /// Register a callback invoked whenever an event arrives.
    ///
    /// The callback receives `(event_type: u16, payload: *const u8, len: u32)`.
    /// Only one callback may be registered at a time; registering a new one replaces
    /// the previous. Returns `1` on success.
    #[cfg(feature = "async")]
    pub fn register_event_callback(&self, cb: Mt5EventCallback) -> Result<c_int> {
        self.direct.register_event_callback(cb)
    }

    /// Poll for the next available event.
    ///
    /// Returns `Ok(Some((event_type, payload)))` when an event is available,
    /// `Ok(None)` on timeout (no event), or an error on failure.
    #[cfg(feature = "async")]
    pub fn poll_event(&self, timeout_ms: u32) -> Result<Option<(u16, Vec<u8>)>> {
        self.direct.poll_event(timeout_ms)
    }
}
