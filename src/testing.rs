//! Deterministic in-memory fake EA pipe server for tests without a live MT5 terminal.

use std::collections::HashMap;
use std::mem::size_of;

use crate::client::Mt5Client;
use crate::error::Result;
use crate::ffi::{
    Mt5BarEvent, Mt5BookEvent, Mt5Deal, Mt5Order, Mt5Position, Mt5Rate, Mt5SymInfo, Mt5Tick,
    Mt5TickEvent, Mt5TradeEvent, Mt5TradeResult, PacketKind, ProtocolCmd, PROTOCOL_VERSION,
};
use crate::protocol::{read_frame, write_frame, PayloadReader};
use crate::transport::ConnectionConfig;
use crate::types::parse_wire_id;

fn copy_fixed_str<const N: usize>(dst: &mut [u8; N], src: &str) {
    let bytes = src.as_bytes();
    let len = bytes.len().min(N.saturating_sub(1));
    dst[..len].copy_from_slice(&bytes[..len]);
}

/// Configuration for [`FakeEaServer`].
#[derive(Debug, Clone)]
pub struct FakeEaConfig {
    pub balance: f64,
    pub equity: f64,
    pub currency: String,
    pub reject_retcode: Option<u32>,
    pub disconnect_on_order_send: bool,
    pub execute_before_disconnect: bool,
    pub capabilities: u32,
    /// Artificial delay applied before handling `OrderSend` requests.
    pub order_delay_ms: u64,
    /// When set, the `Rates` handler replies with status -2 (range too large) whenever
    /// the uncapped number of bars in the requested window exceeds this threshold.
    /// Exercises the client's `-2` bisect path without a live terminal.
    pub rates_minus2_threshold: Option<usize>,
    /// When set, the `RatesFrom` and `RatesFromPos` handlers reply with status -2 whenever
    /// the requested bar count exceeds this threshold. Exercises the client's `-2`
    /// page-retry path without a live terminal.
    pub rates_from_minus2_threshold: Option<usize>,
}

impl Default for FakeEaConfig {
    fn default() -> Self {
        Self {
            balance: 10_000.0,
            equity: 10_000.0,
            currency: "USD".to_string(),
            reject_retcode: None,
            disconnect_on_order_send: false,
            execute_before_disconnect: false,
            capabilities: crate::ffi::SUPPORTED_CAPABILITIES,
            order_delay_ms: 0,
            rates_minus2_threshold: None,
            rates_from_minus2_threshold: None,
        }
    }
}

struct ServerState {
    next_ticket: u64,
    positions: Vec<Mt5Position>,
    pending_orders: Vec<Mt5Order>,
    deals: Vec<Mt5Deal>,
    history_orders: Vec<Mt5Order>,
    ea_cache: HashMap<String, Mt5TradeResult>,
    disconnected_once: bool,
    kill_switch_state: u8, // 0=Disabled, 1=Enabled, 2=Tripped
    kill_switch_orders_blocked: u64,
    kill_switch_reason: String,
    /// When `Some`, the `Rates` handler replies with status -2 when the uncapped bar
    /// count in the requested window exceeds this value.
    rates_minus2_threshold: Option<usize>,
    /// When `Some`, the `RatesFrom`/`RatesFromPos` handlers reply with status -2 when
    /// the requested bar count exceeds this value.
    rates_from_minus2_threshold: Option<usize>,
}

impl ServerState {
    fn new() -> Self {
        Self {
            next_ticket: 1000,
            positions: Vec::new(),
            pending_orders: Vec::new(),
            deals: Vec::new(),
            history_orders: Vec::new(),
            ea_cache: HashMap::new(),
            disconnected_once: false,
            kill_switch_state: 0,
            kill_switch_orders_blocked: 0,
            kill_switch_reason: String::new(),
            rates_minus2_threshold: None,
            rates_from_minus2_threshold: None,
        }
    }
}

fn as_bytes<T: Copy>(val: &T) -> &[u8] {
    // Safety: all FFI wire structs are #[repr(C, packed)] POD types with no padding invariants.
    unsafe { std::slice::from_raw_parts((val as *const T) as *const u8, size_of::<T>()) }
}

fn push_wire_str(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(&(value.len() as u32).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}

fn fake_symbol_info() -> Mt5SymInfo {
    Mt5SymInfo {
        custom: 0,
        chart_mode: 1,
        select: 1,
        visible: 1,
        session_deals: 42,
        session_buy_orders: 3,
        session_sell_orders: 4,
        volume: 100,
        volumehigh: 200,
        volumelow: 50,
        time: 1_700_000_000,
        digits: 5,
        spread: 2,
        spread_float: 1,
        ticks_bookdepth: 10,
        trade_calc_mode: 0,
        trade_mode: 4,
        start_time: 0,
        expiration_time: 0,
        trade_stops_level: 10,
        trade_freeze_level: 5,
        trade_exemode: 2,
        swap_mode: 1,
        swap_rollover3days: 3,
        margin_hedged_use_leg: 1,
        expiration_mode: 1,
        filling_mode: 1,
        order_mode: 127,
        order_gtc_mode: 0,
        option_mode: 0,
        option_right: 0,
        bid: 1.0850,
        bidhigh: 1.0900,
        bidlow: 1.0800,
        ask: 1.0852,
        askhigh: 1.0900,
        asklow: 1.0800,
        last: 1.0851,
        lasthigh: 1.0900,
        lastlow: 1.0800,
        volume_real: 100.25,
        volumehigh_real: 200.5,
        volumelow_real: 50.25,
        option_strike: 1.1,
        point: 0.00001,
        trade_tick_value: 1.0,
        trade_tick_value_profit: 1.1,
        trade_tick_value_loss: 0.9,
        trade_tick_size: 0.00001,
        trade_contract_size: 100_000.0,
        trade_accrued_interest: 0.01,
        trade_face_value: 1_000.0,
        trade_liquidity_rate: 0.02,
        volume_min: 0.01,
        volume_max: 100.0,
        volume_step: 0.01,
        volume_limit: 200.0,
        swap_long: -0.5,
        swap_short: -0.3,
        margin_initial: 1.0,
        margin_maintenance: 0.5,
        session_volume: 100.0,
        session_turnover: 1000.0,
        session_interest: 0.5,
        session_buy_orders_volume: 60.0,
        session_sell_orders_volume: 40.0,
        session_open: 1.0840,
        session_close: 1.0845,
        session_aw: 1.0851,
        session_price_settlement: 1.0850,
        session_price_limit_min: 1.0700,
        session_price_limit_max: 1.1000,
        margin_hedged: 1.0,
        price_change: 0.0010,
        price_volatility: 0.0020,
        price_theoretical: 0.0,
        price_greeks_delta: 0.0,
        price_greeks_theta: 0.0,
        price_greeks_gamma: 0.0,
        price_greeks_vega: 0.0,
        price_greeks_rho: 0.0,
        price_greeks_omega: 0.0,
        price_sensitivity: 0.0,
        basis: 0.0,
    }
}

fn push_symbol_payload(out: &mut Vec<u8>, info: &Mt5SymInfo, name: &str) {
    out.extend_from_slice(as_bytes(info));
    for value in [
        "Forex",
        "EUR",
        "USD",
        "EUR",
        "Fake Bank",
        "Euro vs US Dollar",
        "FX",
        name,
        "US0000000000",
        name,
        "overview",
        "Forex\\Majors",
    ] {
        push_wire_str(out, value);
    }
}

fn write_fixed_cstr(dst: &mut [u8], s: &str) {
    let bytes = s.as_bytes();
    let n = bytes.len().min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&bytes[..n]);
}

fn fake_tf_step_secs(tf_const: i32) -> i64 {
    match tf_const {
        1 => 60,
        2 => 120,
        3 => 180,
        4 => 240,
        5 => 300,
        6 => 360,
        10 => 600,
        12 => 720,
        15 => 900,
        20 => 1200,
        30 => 1800,
        16385 => 3600,
        16386 => 7200,
        16387 => 10800,
        16388 => 14400,
        16390 => 21600,
        16392 => 28800,
        16396 => 43200,
        16408 => 86400,
        32769 => 604800,
        49153 => 2592000,
        _ => 60,
    }
}

fn make_fake_rate(time: i64, idx: i64) -> Mt5Rate {
    let base = 1.0850 + (idx % 10) as f64 * 0.0001;
    Mt5Rate {
        time,
        open: base,
        high: base + 0.0010,
        low: base - 0.0005,
        close: base + 0.0005,
        volume: 100 + idx,
        spread: 12,
        _rv: 500 + idx * 10,
    }
}

fn read_wire_str(reader: &mut PayloadReader<'_>) -> Option<String> {
    let len = reader.read_u32().ok()? as usize;
    let bytes = reader.read_bytes(len).ok()?;
    Some(String::from_utf8_lossy(bytes).to_string())
}

fn matches_cstr_filter(raw: &[u8], sym: &str) -> bool {
    if sym.is_empty() {
        return true;
    }
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    std::str::from_utf8(&raw[..end]).unwrap_or("") == sym
}

fn push_list_bytes<T: Copy>(items: &[T]) -> Vec<u8> {
    let mut out = Vec::with_capacity(std::mem::size_of_val(items));
    for item in items {
        out.extend_from_slice(as_bytes(item));
    }
    out
}

/// Deterministic in-memory fake EA server speaking the MT5 binary pipe protocol over `tokio::io::duplex`.
pub struct FakeEaServer;

impl FakeEaServer {
    /// Spawn a fake EA server on a background thread and return a connected [`Mt5Client`].
    pub fn connect(config: FakeEaConfig) -> Result<Mt5Client> {
        Self::connect_seeded(config, |_| {})
    }

    fn connect_seeded<F>(config: FakeEaConfig, seed: F) -> Result<Mt5Client>
    where
        F: FnOnce(&mut ServerState) + Send + 'static,
    {
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);

        std::thread::spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(_) => return,
            };

            rt.block_on(async move {
                let mut state = ServerState::new();
                state.rates_minus2_threshold = config.rates_minus2_threshold;
                state.rates_from_minus2_threshold = config.rates_from_minus2_threshold;
                seed(&mut state);
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    let mut reader = PayloadReader::new(&frame.payload);

                    let should_close = match cmd_id {
                        x if x == ProtocolCmd::Init as u16 => {
                            let mut init_payload = [0u8; 8];
                            init_payload[0..4].copy_from_slice(&config.capabilities.to_le_bytes());
                            init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &init_payload,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::Shutdown as u16 => {
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await;
                            true
                        }
                        x if x == ProtocolCmd::Ping as u16 => {
                            let mut p = Vec::with_capacity(20);
                            p.extend_from_slice(&1_700_000_000i64.to_le_bytes());
                            p.extend_from_slice(&42_000u64.to_le_bytes());
                            p.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &p,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::Account as u16 => {
                            let mut p = Vec::new();
                            p.extend_from_slice(&101i64.to_le_bytes());
                            p.extend_from_slice(&2i32.to_le_bytes());
                            p.extend_from_slice(&100.0f64.to_le_bytes());
                            p.extend_from_slice(&50i32.to_le_bytes());
                            p.extend_from_slice(&1i32.to_le_bytes());
                            p.push(1);
                            p.push(1);
                            p.extend_from_slice(&2i32.to_le_bytes());
                            p.extend_from_slice(&2i32.to_le_bytes());
                            p.push(1);
                            p.extend_from_slice(&config.balance.to_le_bytes());
                            p.extend_from_slice(&0.0f64.to_le_bytes());
                            p.extend_from_slice(&(config.equity - config.balance).to_le_bytes());
                            p.extend_from_slice(&config.equity.to_le_bytes());
                            p.extend_from_slice(&0.0f64.to_le_bytes());
                            p.extend_from_slice(&config.equity.to_le_bytes());
                            p.extend_from_slice(&0.0f64.to_le_bytes());
                            p.extend_from_slice(&50.0f64.to_le_bytes());
                            p.extend_from_slice(&30.0f64.to_le_bytes());
                            p.extend_from_slice(&100.0f64.to_le_bytes());
                            p.extend_from_slice(&50.0f64.to_le_bytes());
                            p.extend_from_slice(&(config.balance + 200.0).to_le_bytes());
                            p.extend_from_slice(&200.0f64.to_le_bytes());
                            p.extend_from_slice(&0.0f64.to_le_bytes());
                            for s in [
                                "Fake Account",
                                "Demo-Server",
                                config.currency.as_str(),
                                "Fake Broker",
                            ] {
                                p.extend_from_slice(&(s.len() as u32).to_le_bytes());
                                p.extend_from_slice(s.as_bytes());
                            }
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &p,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::TerminalInfo as u16 => {
                            let mut p = Vec::new();
                            p.extend_from_slice(&[
                                1, // community_account
                                1, // community_connection
                                1, // connected
                                0, // dlls_allowed
                                1, // trade_allowed
                                0, // tradeapi_disabled
                                0, // email_enabled
                                0, // ftp_enabled
                                1, // notifications_enabled
                                1, // mqid
                            ]);
                            p.extend_from_slice(&4620i32.to_le_bytes()); // build
                            p.extend_from_slice(&100_000i32.to_le_bytes()); // maxbars
                            p.extend_from_slice(&1252i32.to_le_bytes()); // codepage
                            p.extend_from_slice(&15_250i64.to_le_bytes()); // ping_last
                            p.extend_from_slice(&42.5f64.to_le_bytes()); // community_balance
                            p.extend_from_slice(&0.25f64.to_le_bytes()); // retransmission
                            for s in [
                                "Fake Broker",
                                "MetaTrader 5 Fake Terminal",
                                "English",
                                r"C:\Program Files\MetaTrader 5",
                                r"C:\Users\Trader\AppData\Roaming\MetaQuotes\Terminal\FAKE",
                                r"C:\Users\Trader\AppData\Roaming\MetaQuotes\Terminal\Common",
                            ] {
                                p.extend_from_slice(&(s.len() as u32).to_le_bytes());
                                p.extend_from_slice(s.as_bytes());
                            }
                            p.extend_from_slice(&(b"new_york_dst".len() as u32).to_le_bytes());
                            p.extend_from_slice(b"new_york_dst");
                            p.extend_from_slice(&(3 * 3600i32).to_le_bytes()); // server_utc_offset_seconds
                            p.extend_from_slice(&[1]); // convert_to_utc
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &p,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::Version as u16 => {
                            let mut p = Vec::new();
                            p.extend_from_slice(&4620i32.to_le_bytes()); // build
                            p.extend_from_slice(&4620i32.to_le_bytes()); // mql_build
                            let date = b"Dec 19 2026";
                            p.extend_from_slice(&(date.len() as u32).to_le_bytes());
                            p.extend_from_slice(date);
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &p,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::SymTick as u16 => {
                            let _sym = read_wire_str(&mut reader);
                            let tick = Mt5Tick {
                                time: 1_700_000_123,
                                bid: 1.0850,
                                ask: 1.0852,
                                last: 1.0851,
                                volume: 10,
                                flags: 0,
                                volume_real: 0.0,
                            };
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                as_bytes(&tick),
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::SymInfo as u16 => {
                            let _sym = read_wire_str(&mut reader);
                            let info = fake_symbol_info();
                            let mut p = Vec::new();
                            push_symbol_payload(&mut p, &info, "EURUSD");
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &p,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::Rates as u16 => {
                            let _symbol = read_wire_str(&mut reader).unwrap_or_default();
                            let tf_const = reader.read_i32().unwrap_or(1);
                            let from = reader.read_i64().unwrap_or(0);
                            let to = reader.read_i64().unwrap_or(0);
                            let cap = reader.read_i32().unwrap_or(1000).max(0) as usize;
                            let step_secs = fake_tf_step_secs(tf_const);

                            // Align the window start to the timeframe step, the same way
                            // the rates below are generated, so `total_bars` matches what
                            // the real EA's CopyRates would observe in the window.
                            let aligned_from = if from % step_secs == 0 {
                                from
                            } else {
                                from + (step_secs - from.rem_euclid(step_secs))
                            };
                            let total_bars = if to >= aligned_from && step_secs > 0 {
                                ((to - aligned_from) / step_secs + 1).max(0) as usize
                            } else {
                                0
                            };

                            // Mirror the EA: status -2 (range too large) when the uncapped
                            // bar count in the window exceeds the frame capacity.
                            let respond_minus2 = state
                                .rates_minus2_threshold
                                .is_some_and(|threshold| total_bars > threshold);
                            if respond_minus2 {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -2,
                                    req_id,
                                    &[],
                                )
                                .await;
                                false
                            } else {
                                let mut rates = Vec::new();
                                let mut t = aligned_from;
                                let mut idx = 0i64;
                                while t <= to && rates.len() < cap {
                                    rates.push(make_fake_rate(t, idx));
                                    t += step_secs;
                                    idx += 1;
                                }
                                let p = push_list_bytes(&rates);
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    rates.len() as i32,
                                    req_id,
                                    &p,
                                )
                                .await;
                                false
                            }
                        }
                        x if x == ProtocolCmd::TicksFrom as u16 => {
                            let _symbol = read_wire_str(&mut reader).unwrap_or_default();
                            let date_from = reader.read_i64().unwrap_or(1_700_000_000);
                            let count = reader.read_i32().unwrap_or(0).max(0) as usize;
                            let flags = reader.read_u32().unwrap_or(3);
                            let base_msc = if date_from > 0 {
                                date_from * 1000
                            } else {
                                1_700_000_000_000
                            };
                            let tick_flags = if flags == 2 { 8 | 16 } else { 2 | 4 };
                            let mut ticks = Vec::with_capacity(count);
                            for idx in 0..count {
                                let bid = 1.0950 + idx as f64 * 0.0001;
                                ticks.push(Mt5Tick {
                                    time: base_msc + idx as i64 * 1000,
                                    bid,
                                    ask: bid + 0.0002,
                                    last: bid,
                                    volume: 10 + idx as u64,
                                    flags: tick_flags,
                                    volume_real: (10 + idx as u64) as f64,
                                });
                            }
                            let p = push_list_bytes(&ticks);
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                ticks.len() as i32,
                                req_id,
                                &p,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::TicksRange as u16 => {
                            let _symbol = read_wire_str(&mut reader).unwrap_or_default();
                            let date_from = reader.read_i64().unwrap_or(1_700_000_000);
                            let date_to = reader.read_i64().unwrap_or(date_from);
                            let flags = reader.read_u32().unwrap_or(3);
                            if date_from < 0 || date_to < 0 || date_from > date_to {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -1,
                                    req_id,
                                    &[],
                                )
                                .await;
                            } else if date_to - date_from > 3_600 {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -2,
                                    req_id,
                                    &[],
                                )
                                .await;
                            } else {
                                let tick_flags = if flags == 2 { 8 | 16 } else { 2 | 4 };
                                let count = (date_to - date_from + 1) as usize;
                                let mut ticks = Vec::with_capacity(count);
                                for idx in 0..count {
                                    let sec = date_from + idx as i64;
                                    let bid = 1.0950 + (idx % 100) as f64 * 0.0001;
                                    ticks.push(Mt5Tick {
                                        time: sec * 1000,
                                        bid,
                                        ask: bid + 0.0002,
                                        last: bid,
                                        volume: 10 + idx as u64,
                                        flags: tick_flags,
                                        volume_real: (10 + idx as u64) as f64,
                                    });
                                }
                                let p = push_list_bytes(&ticks);
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    ticks.len() as i32,
                                    req_id,
                                    &p,
                                )
                                .await;
                            }
                            false
                        }
                        x if x == ProtocolCmd::RatesFrom as u16 => {
                            let _symbol = read_wire_str(&mut reader).unwrap_or_default();
                            let tf_const = reader.read_i32().unwrap_or(1);
                            let date_from = reader.read_i64().unwrap_or(0);
                            let count = reader.read_i32().unwrap_or(0).max(0) as usize;
                            // Mirror the EA: status -2 when requested count exceeds threshold.
                            if state
                                .rates_from_minus2_threshold
                                .is_some_and(|threshold| count > threshold)
                            {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -2,
                                    req_id,
                                    &[],
                                )
                                .await;
                                false
                            } else {
                                let step_secs = fake_tf_step_secs(tf_const);
                                let end_t = date_from - date_from.rem_euclid(step_secs);
                                let mut rates = Vec::with_capacity(count);
                                for idx in 0..count {
                                    let offset = (count - 1 - idx) as i64;
                                    let t = end_t - offset * step_secs;
                                    rates.push(make_fake_rate(t, idx as i64));
                                }
                                let p = push_list_bytes(&rates);
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    rates.len() as i32,
                                    req_id,
                                    &p,
                                )
                                .await;
                                false
                            }
                        }
                        x if x == ProtocolCmd::TicksFrom as u16 => {
                            let _symbol = read_wire_str(&mut reader).unwrap_or_default();
                            let date_from = reader.read_i64().unwrap_or(1_700_000_000);
                            let count = reader.read_i32().unwrap_or(0).max(0) as usize;
                            let flags = reader.read_u32().unwrap_or(3);
                            let base_msc = if date_from > 0 {
                                date_from * 1000
                            } else {
                                1_700_000_000_000
                            };
                            let tick_flags = if flags == 2 { 8 | 16 } else { 2 | 4 };
                            let mut ticks = Vec::with_capacity(count);
                            for idx in 0..count {
                                let bid = 1.0950 + idx as f64 * 0.0001;
                                ticks.push(Mt5Tick {
                                    time: base_msc + idx as i64 * 1000,
                                    bid,
                                    ask: bid + 0.0002,
                                    last: bid,
                                    volume: 10 + idx as u64,
                                    flags: tick_flags,
                                    volume_real: (10 + idx as u64) as f64,
                                });
                            }
                            let p = push_list_bytes(&ticks);
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                ticks.len() as i32,
                                req_id,
                                &p,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::RatesFromPos as u16 => {
                            let _symbol = read_wire_str(&mut reader).unwrap_or_default();
                            let tf_const = reader.read_i32().unwrap_or(1);
                            let start_pos = reader.read_i32().unwrap_or(0).max(0) as i64;
                            let count = reader.read_i32().unwrap_or(0).max(0) as usize;
                            // Mirror the EA: status -2 when requested count exceeds threshold.
                            if state
                                .rates_from_minus2_threshold
                                .is_some_and(|threshold| count > threshold)
                            {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -2,
                                    req_id,
                                    &[],
                                )
                                .await;
                                false
                            } else {
                                let step_secs = fake_tf_step_secs(tf_const);
                                let end_t = 1_700_000_000 - start_pos * step_secs;
                                let mut rates = Vec::with_capacity(count);
                                for idx in 0..count {
                                    let offset = (count - 1 - idx) as i64;
                                    let t = end_t - offset * step_secs;
                                    rates.push(make_fake_rate(t, idx as i64));
                                }
                                let p = push_list_bytes(&rates);
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    rates.len() as i32,
                                    req_id,
                                    &p,
                                )
                                .await;
                                false
                            }
                        }
                        x if x == ProtocolCmd::TicksFrom as u16 => {
                            let _symbol = read_wire_str(&mut reader).unwrap_or_default();
                            let date_from = reader.read_i64().unwrap_or(1_700_000_000);
                            let count = reader.read_i32().unwrap_or(0).max(0) as usize;
                            let flags = reader.read_u32().unwrap_or(3);
                            let base_msc = if date_from > 0 {
                                date_from * 1000
                            } else {
                                1_700_000_000_000
                            };
                            let tick_flags = if flags == 2 { 8 | 16 } else { 2 | 4 };
                            let mut ticks = Vec::with_capacity(count);
                            for idx in 0..count {
                                let bid = 1.0950 + idx as f64 * 0.0001;
                                ticks.push(Mt5Tick {
                                    time: base_msc + idx as i64 * 1000,
                                    bid,
                                    ask: bid + 0.0002,
                                    last: bid,
                                    volume: 10 + idx as u64,
                                    flags: tick_flags,
                                    volume_real: (10 + idx as u64) as f64,
                                });
                            }
                            let p = push_list_bytes(&ticks);
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                ticks.len() as i32,
                                req_id,
                                &p,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::OrderSend as u16 => {
                            if config.order_delay_ms > 0 {
                                tokio::time::sleep(std::time::Duration::from_millis(
                                    config.order_delay_ms,
                                ))
                                .await;
                            }
                            match execute_fake_order_send(&mut state, &config, &mut reader) {
                                FakeOrderSendResult::Disconnect => break,
                                FakeOrderSendResult::KillBlocked => {
                                    let _ = write_frame(
                                        &mut server_stream,
                                        PacketKind::Response,
                                        cmd_id,
                                        -1,
                                        req_id,
                                        &[],
                                    )
                                    .await;
                                    false
                                }
                                FakeOrderSendResult::Done(status, res) => {
                                    let _ = write_frame(
                                        &mut server_stream,
                                        PacketKind::Response,
                                        cmd_id,
                                        status,
                                        req_id,
                                        as_bytes(&res),
                                    )
                                    .await;
                                    false
                                }
                            }
                        }
                        x if x == ProtocolCmd::OrderSendBatch as u16 => {
                            let count = reader.read_u32().unwrap_or(0) as usize;
                            if count > crate::ffi::MAX_BATCH_ORDERS {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -1,
                                    req_id,
                                    &[],
                                )
                                .await;
                                false
                            } else {
                                let mut resp = Vec::new();
                                resp.extend_from_slice(&(count as u32).to_le_bytes());
                                let mut should_break = false;
                                for _ in 0..count {
                                    let entry_len = reader.read_u16().unwrap_or(0) as usize;
                                    let entry_bytes = reader.read_bytes(entry_len).unwrap_or(&[]);
                                    let mut entry_reader = PayloadReader::new(entry_bytes);
                                    match execute_fake_order_send(
                                        &mut state,
                                        &config,
                                        &mut entry_reader,
                                    ) {
                                        FakeOrderSendResult::Disconnect => {
                                            should_break = true;
                                            break;
                                        }
                                        FakeOrderSendResult::KillBlocked => {
                                            resp.extend_from_slice(&0u16.to_le_bytes());
                                        }
                                        FakeOrderSendResult::Done(_status, res) => {
                                            let bytes = as_bytes(&res);
                                            resp.extend_from_slice(
                                                &(bytes.len() as u16).to_le_bytes(),
                                            );
                                            resp.extend_from_slice(bytes);
                                        }
                                    }
                                }
                                if should_break {
                                    break;
                                }
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    1,
                                    req_id,
                                    &resp,
                                )
                                .await;
                                false
                            }
                        }
                        x if x == ProtocolCmd::OrderClose as u16 => {
                            let ticket = reader.read_u64().unwrap_or(0);
                            let _magic = reader.read_u64().unwrap_or(0);
                            let _deviation = reader.read_u32().unwrap_or(20);
                            let close_vol = reader.read_f64().unwrap_or(0.0);
                            let mut closed_vol = 0.1;
                            if close_vol > 0.0 {
                                if let Some(pos) =
                                    state.positions.iter_mut().find(|p| p.ticket == ticket)
                                {
                                    if pos.volume > close_vol + 1e-9 {
                                        pos.volume -= close_vol;
                                        closed_vol = close_vol;
                                    } else {
                                        closed_vol = pos.volume;
                                        state.positions.retain(|p| p.ticket != ticket);
                                    }
                                } else {
                                    closed_vol = close_vol;
                                    state.positions.retain(|p| p.ticket != ticket);
                                }
                            } else {
                                if let Some(pos) =
                                    state.positions.iter().find(|p| p.ticket == ticket)
                                {
                                    closed_vol = pos.volume;
                                }
                                state.positions.retain(|p| p.ticket != ticket);
                            }
                            let res = Mt5TradeResult {
                                retcode: 10009,
                                deal: state.next_ticket,
                                order: ticket,
                                volume: closed_vol,
                                price: 1.0860,
                                ..Default::default()
                            };
                            state.next_ticket += 1;
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                as_bytes(&res),
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::OrderModify as u16 => {
                            let ticket = reader.read_u64().unwrap_or(0);
                            let sl_mode = reader.read_u8().unwrap_or(0);
                            let _sl = reader.read_f64().unwrap_or(0.0);
                            let tp_mode = reader.read_u8().unwrap_or(0);
                            let _tp = reader.read_f64().unwrap_or(0.0);
                            let _magic = reader.read_u64().unwrap_or(0);
                            let price_mode = reader.read_u8().unwrap_or(0);
                            let price = reader.read_f64().unwrap_or(0.0);
                            let exp_mode = reader.read_u8().unwrap_or(0);
                            let _expiration = reader.read_i64().unwrap_or(0);
                            let stoplimit_mode = reader.read_u8().unwrap_or(0);
                            let stoplimit = reader.read_f64().unwrap_or(0.0);

                            // Validate: ticket must be non-zero, price/expiration/stoplimit
                            // must be finite when explicitly set.
                            let valid = ticket > 0
                                && matches!(sl_mode, 0..=2)
                                && matches!(tp_mode, 0..=2)
                                && matches!(price_mode, 0..=2)
                                && matches!(exp_mode, 0..=2)
                                && matches!(stoplimit_mode, 0..=2)
                                && (price_mode != 2 || price.is_finite())
                                && (stoplimit_mode != 2 || stoplimit.is_finite());

                            if !valid {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -1,
                                    req_id,
                                    &[],
                                )
                                .await;
                                false
                            } else {
                                let mut res = Mt5TradeResult {
                                    retcode: 10009,
                                    order: ticket,
                                    ..Default::default()
                                };
                                // Synthetic: reflect the requested price when explicitly set.
                                if price_mode == 2 {
                                    res.price = price;
                                }
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    1,
                                    req_id,
                                    as_bytes(&res),
                                )
                                .await;
                                false
                            }
                        }
                        x if x == ProtocolCmd::OrderCalcMargin as u16 => {
                            let side = reader.read_u8().unwrap_or(0);
                            let sym = read_wire_str(&mut reader).unwrap_or_default();
                            let volume = reader.read_f64().unwrap_or(0.0);
                            let price = reader.read_f64().unwrap_or(0.0);

                            let valid_side = matches!(side, 0 | 1);
                            let valid = valid_side
                                && !sym.is_empty()
                                && volume.is_finite()
                                && volume > 0.0
                                && price.is_finite()
                                && price > 0.0;

                            if !valid {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -1,
                                    req_id,
                                    &[],
                                )
                                .await;
                                false
                            } else {
                                // Deterministic synthetic margin: notional * contract_size / leverage.
                                let contract_size = 100_000.0;
                                let leverage = 100.0;
                                let margin = volume * price * contract_size / leverage;
                                let mut p = Vec::new();
                                p.extend_from_slice(&margin.to_le_bytes());
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    1,
                                    req_id,
                                    &p,
                                )
                                .await;
                                false
                            }
                        }
                        x if x == ProtocolCmd::OrderCalcProfit as u16 => {
                            let side = reader.read_u8().unwrap_or(0);
                            let sym = read_wire_str(&mut reader).unwrap_or_default();
                            let volume = reader.read_f64().unwrap_or(0.0);
                            let open = reader.read_f64().unwrap_or(0.0);
                            let close = reader.read_f64().unwrap_or(0.0);

                            let valid_side = matches!(side, 0 | 1);
                            let valid = valid_side
                                && !sym.is_empty()
                                && volume.is_finite()
                                && volume > 0.0
                                && open.is_finite()
                                && open > 0.0
                                && close.is_finite()
                                && close > 0.0;

                            if !valid {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -1,
                                    req_id,
                                    &[],
                                )
                                .await;
                                false
                            } else {
                                // Deterministic synthetic profit: (close - open) * volume * contract_size.
                                let contract_size = 100_000.0;
                                let points = close - open;
                                let profit = match side {
                                    0 => points * volume * contract_size,  // Buy
                                    _ => -points * volume * contract_size, // Sell
                                };
                                let mut p = Vec::new();
                                p.extend_from_slice(&profit.to_le_bytes());
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    1,
                                    req_id,
                                    &p,
                                )
                                .await;
                                false
                            }
                        }
                        x if x == ProtocolCmd::OrderCheck as u16 => {
                            let side = reader.read_u8().unwrap_or(0);
                            let sym = read_wire_str(&mut reader).unwrap_or_default();
                            let volume = reader.read_f64().unwrap_or(0.0);
                            let price = reader.read_f64().unwrap_or(0.0);

                            let valid_side = matches!(side, 0 | 1);
                            let valid = valid_side
                                && !sym.is_empty()
                                && volume.is_finite()
                                && volume > 0.0
                                && price.is_finite()
                                && price > 0.0;

                            if !valid {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -1,
                                    req_id,
                                    &[],
                                )
                                .await;
                                false
                            } else {
                                // Deterministic synthetic check result.
                                let contract_size = 100_000.0;
                                let leverage = 100.0;
                                let margin = volume * price * contract_size / leverage;
                                let mut p = Vec::new();
                                p.extend_from_slice(&10009u32.to_le_bytes()); // retcode
                                p.extend_from_slice(&10_000.0f64.to_le_bytes()); // balance
                                p.extend_from_slice(&10_000.0f64.to_le_bytes()); // equity
                                p.extend_from_slice(&0.0f64.to_le_bytes()); // profit
                                p.extend_from_slice(&margin.to_le_bytes()); // margin
                                p.extend_from_slice(&(10_000.0 - margin).to_le_bytes()); // margin_free
                                p.extend_from_slice(&0.0f64.to_le_bytes()); // margin_level
                                let comment = b"OK";
                                let mut cbuf = [0u8; 32];
                                cbuf[..comment.len()].copy_from_slice(comment);
                                p.extend_from_slice(&cbuf); // comment (32 bytes)
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    1,
                                    req_id,
                                    &p,
                                )
                                .await;
                                false
                            }
                        }
                        x if x == ProtocolCmd::BookGet as u16 => {
                            let sym = read_wire_str(&mut reader).unwrap_or_default();
                            if sym.is_empty() {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -1,
                                    req_id,
                                    &[],
                                )
                                .await;
                                false
                            } else {
                                // Deterministic synthetic DOM snapshot: two bid levels, two ask levels.
                                let mut p = Vec::new();
                                let count: u32 = 4;
                                p.extend_from_slice(&count.to_le_bytes());
                                // Levels: [i32 book_type][f64 price][f64 volume][f64 volume_real] (28 bytes each)
                                // Buy/bid side (book_type=1), highest first.
                                p.extend_from_slice(&1i32.to_le_bytes()); // book_type=1 (buy/bid)
                                p.extend_from_slice(&1.08490f64.to_le_bytes()); // price
                                p.extend_from_slice(&10.0f64.to_le_bytes()); // volume
                                p.extend_from_slice(&10.0f64.to_le_bytes()); // volume_real
                                p.extend_from_slice(&1i32.to_le_bytes()); // book_type=1
                                p.extend_from_slice(&1.08480f64.to_le_bytes()); // price
                                p.extend_from_slice(&20.0f64.to_le_bytes()); // volume
                                p.extend_from_slice(&20.0f64.to_le_bytes()); // volume_real
                                                                             // Sell/ask side (book_type=2), lowest first.
                                p.extend_from_slice(&2i32.to_le_bytes()); // book_type=2 (sell/ask)
                                p.extend_from_slice(&1.08510f64.to_le_bytes()); // price
                                p.extend_from_slice(&15.0f64.to_le_bytes()); // volume
                                p.extend_from_slice(&15.0f64.to_le_bytes()); // volume_real
                                p.extend_from_slice(&2i32.to_le_bytes()); // book_type=2
                                p.extend_from_slice(&1.08520f64.to_le_bytes()); // price
                                p.extend_from_slice(&25.0f64.to_le_bytes()); // volume
                                p.extend_from_slice(&25.0f64.to_le_bytes()); // volume_real
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    1,
                                    req_id,
                                    &p,
                                )
                                .await;
                                false
                            }
                        }
                        x if x == ProtocolCmd::KillSwitch as u16 => {
                            let action = reader.read_u8().unwrap_or(0);
                            let reason = read_wire_str(&mut reader).unwrap_or_default();

                            // Reject invalid actions.
                            if action > 3 {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -1,
                                    req_id,
                                    &[],
                                )
                                .await;
                                false
                            } else {
                                let new_state = match action {
                                    0 => state.kill_switch_state, // Query: no change
                                    1 => 0,                       // Disable
                                    2 => 1,                       // Enable
                                    3 => 2,                       // Trip
                                    _ => state.kill_switch_state, // unreachable: action > 3 rejected above
                                };

                                state.kill_switch_state = new_state;
                                if action == 0 {
                                    // Query: keep existing reason unchanged.
                                } else if !reason.is_empty() {
                                    state.kill_switch_reason = reason;
                                } else {
                                    state.kill_switch_reason = match action {
                                        1 => "Manually disabled".to_string(),
                                        2 => "Manually enabled".to_string(),
                                        3 => "Manually tripped".to_string(),
                                        _ => String::new(),
                                    };
                                }

                                let mut p = Vec::new();
                                p.push(state.kill_switch_state);
                                p.extend_from_slice(
                                    &state.kill_switch_orders_blocked.to_le_bytes(),
                                );
                                p.extend_from_slice(
                                    &(state.kill_switch_reason.len() as u32).to_le_bytes(),
                                );
                                p.extend_from_slice(state.kill_switch_reason.as_bytes());
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    1,
                                    req_id,
                                    &p,
                                )
                                .await;
                                false
                            }
                        }
                        x if x == ProtocolCmd::PositionsGet as u16 => {
                            let magic = reader.read_u64().unwrap_or(0);
                            let sym = read_wire_str(&mut reader).unwrap_or_default();
                            let filtered: Vec<Mt5Position> = state
                                .positions
                                .iter()
                                .copied()
                                .filter(|p| {
                                    (magic == 0 || p.magic == magic)
                                        && matches_cstr_filter(&p.symbol, &sym)
                                })
                                .collect();
                            let payload = push_list_bytes(&filtered);
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &payload,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::OrdersGet as u16 => {
                            let magic = reader.read_u64().unwrap_or(0);
                            let sym = read_wire_str(&mut reader).unwrap_or_default();
                            let filtered: Vec<Mt5Order> = state
                                .pending_orders
                                .iter()
                                .copied()
                                .filter(|o| {
                                    (magic == 0 || o.magic == magic)
                                        && matches_cstr_filter(&o.symbol, &sym)
                                })
                                .collect();
                            let payload = push_list_bytes(&filtered);
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &payload,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::DealsGet as u16 => {
                            let from = reader.read_i64().unwrap_or(i64::MIN);
                            let to = reader.read_i64().unwrap_or(i64::MAX);
                            let magic = reader.read_u64().unwrap_or(0);
                            let sym = read_wire_str(&mut reader).unwrap_or_default();
                            let ticket = reader.read_u64().unwrap_or(0);
                            let position = reader.read_u64().unwrap_or(0);
                            let offset = reader.read_i32().unwrap_or(0);
                            let max_items = reader.read_i32().unwrap_or(0);
                            let (status, payload) = if from > to || offset < 0 {
                                (-1, Vec::new())
                            } else {
                                let by_filter = ticket > 0 || position > 0;
                                let filtered: Vec<Mt5Deal> = state
                                    .deals
                                    .iter()
                                    .copied()
                                    .filter(|d| {
                                        let deal_time = d.time;
                                        let deal_ticket = d.ticket;
                                        let position_id = d.position_id;
                                        (by_filter || (deal_time >= from && deal_time <= to))
                                            && (magic == 0 || d.magic == magic)
                                            && matches_cstr_filter(&d.symbol, &sym)
                                            && (ticket == 0 || deal_ticket == ticket)
                                            && (position == 0 || position_id == position)
                                    })
                                    .collect();
                                let total = i32::try_from(filtered.len()).unwrap_or(i32::MAX);
                                let limit = if max_items <= 0 {
                                    1000usize
                                } else {
                                    max_items as usize
                                };
                                let start = (offset as usize).min(filtered.len());
                                let end = start.saturating_add(limit).min(filtered.len());
                                (total, push_list_bytes(&filtered[start..end]))
                            };
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                status,
                                req_id,
                                &payload,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::HistoryOrdersTotal as u16 => {
                            let from = reader.read_i64().unwrap_or(i64::MIN);
                            let to = reader.read_i64().unwrap_or(i64::MAX);
                            let status = if from > to {
                                -1
                            } else {
                                state
                                    .history_orders
                                    .iter()
                                    .filter(|o| {
                                        let time_setup = o.time_setup;
                                        time_setup >= from && time_setup <= to
                                    })
                                    .count() as i32
                            };
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                status,
                                req_id,
                                &[],
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::HistoryOrdersGet as u16 => {
                            let from = reader.read_i64().unwrap_or(i64::MIN);
                            let to = reader.read_i64().unwrap_or(i64::MAX);
                            let ticket = reader.read_u64().unwrap_or(0);
                            let position = reader.read_u64().unwrap_or(0);
                            let item_offset = reader.read_i32().unwrap_or(0);
                            let max_items = reader.read_i32().unwrap_or(0);
                            if from > to {
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -1,
                                    req_id,
                                    &[],
                                )
                                .await;
                            } else {
                                let by_filter = ticket > 0 || position > 0;
                                let filtered: Vec<Mt5Order> = state
                                    .history_orders
                                    .iter()
                                    .copied()
                                    .filter(|o| {
                                        let time_setup = o.time_setup;
                                        let order_ticket = o.ticket;
                                        let position_id = o.position_id;
                                        (by_filter || (time_setup >= from && time_setup <= to))
                                            && (ticket == 0 || order_ticket == ticket)
                                            && (position == 0 || position_id == position)
                                    })
                                    .collect();
                                let total = filtered.len() as i32;
                                let limit = if max_items <= 0 {
                                    1000usize
                                } else {
                                    max_items as usize
                                };
                                let start = (item_offset as usize).min(filtered.len());
                                let end = start.saturating_add(limit).min(filtered.len());
                                let payload = push_list_bytes(&filtered[start..end]);
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    total,
                                    req_id,
                                    &payload,
                                )
                                .await;
                            }
                            false
                        }
                        x if x == ProtocolCmd::SymbolsTotal as u16 => {
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                2,
                                req_id,
                                &[],
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::SymbolsGet as u16 => {
                            let info = fake_symbol_info();
                            let mut p = Vec::new();
                            for sym in ["EURUSD", "GBPUSD"] {
                                let mut entry = Vec::new();
                                push_symbol_payload(&mut entry, &info, sym);
                                p.extend_from_slice(&(entry.len() as u32).to_le_bytes());
                                p.extend_from_slice(&entry);
                            }
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                2,
                                req_id,
                                &p,
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::SymbolSelect as u16 => {
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::SubscribeTicks as u16 => {
                            let sym = read_wire_str(&mut reader).unwrap_or_else(|| "EURUSD".into());
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await;
                            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                            for seq in 1u64..=2 {
                                let mut ev = Mt5TickEvent {
                                    time_msc: 1_700_000_123_000 + (seq as i64) * 100,
                                    bid: 1.0850 + (seq as f64) * 0.0001,
                                    ask: 1.0852 + (seq as f64) * 0.0001,
                                    last: 1.0851 + (seq as f64) * 0.0001,
                                    volume: 10 * seq,
                                    flags: 0,
                                    event_seq: seq,
                                    ..Default::default()
                                };
                                copy_fixed_str(&mut ev.symbol, &sym);
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Event,
                                    1,
                                    0,
                                    0,
                                    as_bytes(&ev),
                                )
                                .await;
                            }
                            false
                        }
                        x if x == ProtocolCmd::SubscribeTrade as u16 => {
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await;
                            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                            let mut ev = Mt5TradeEvent {
                                deal: 7001,
                                order: 8001,
                                position: 9001,
                                time: 1_700_000_200,
                                trans_type: 1,
                                order_type: 0,
                                price: 1.0855,
                                volume: 0.10,
                                sl: 1.0800,
                                tp: 1.0900,
                                deal_entry: 0,
                                deal_type: 0,
                                deal_magic: 123,
                                deal_position_id: 9001,
                                deal_reason: 0,
                                event_seq: 1,
                                ..Default::default()
                            };
                            copy_fixed_str(&mut ev.symbol, "EURUSD");
                            copy_fixed_str(&mut ev.comment, "fake-fill");
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Event,
                                2,
                                0,
                                0,
                                as_bytes(&ev),
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::SubscribeBook as u16 => {
                            let sym = read_wire_str(&mut reader).unwrap_or_else(|| "EURUSD".into());
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await;
                            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                            // Emit seq 1 then seq 3 so recv_checked() detects a sequence gap.
                            for (seq, is_buy, price) in [(1u64, 1i32, 1.0850), (3u64, 0i32, 1.0852)]
                            {
                                let mut ev = Mt5BookEvent {
                                    time_msc: 1_700_000_300_000 + (seq as i64) * 10,
                                    book_type: is_buy,
                                    price,
                                    volume: 5.0,
                                    event_seq: seq,
                                    ..Default::default()
                                };
                                copy_fixed_str(&mut ev.symbol, &sym);
                                let _ = write_frame(
                                    &mut server_stream,
                                    PacketKind::Event,
                                    3,
                                    0,
                                    0,
                                    as_bytes(&ev),
                                )
                                .await;
                            }
                            false
                        }
                        x if x == ProtocolCmd::SubscribeBars as u16 => {
                            let sym = read_wire_str(&mut reader).unwrap_or_else(|| "EURUSD".into());
                            let tf_const = reader.read_i32().unwrap_or(1);
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await;
                            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                            let mut ev = Mt5BarEvent {
                                time: 1_700_000_000,
                                open: 1.0850,
                                high: 1.0860,
                                low: 1.0840,
                                close: 1.0855,
                                volume: 120,
                                timeframe: tf_const,
                                spread: 12,
                                event_seq: 1,
                                ..Default::default()
                            };
                            copy_fixed_str(&mut ev.symbol, &sym);
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Event,
                                4,
                                0,
                                0,
                                as_bytes(&ev),
                            )
                            .await;
                            false
                        }
                        x if x == ProtocolCmd::UnsubscribeTicks as u16
                            || x == ProtocolCmd::UnsubscribeTrade as u16
                            || x == ProtocolCmd::UnsubscribeBook as u16
                            || x == ProtocolCmd::UnsubscribeBars as u16 =>
                        {
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await;
                            false
                        }
                        _ => {
                            let _ = write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                -1,
                                req_id,
                                &[],
                            )
                            .await;
                            false
                        }
                    };

                    if should_close {
                        break;
                    }
                }
            });
        });

        Mt5Client::from_stream(client_stream, ConnectionConfig::default(), 0, "", "", true)
    }
}

#[allow(clippy::too_many_arguments)]
enum FakeOrderSendResult {
    Disconnect,
    KillBlocked,
    Done(i32, Mt5TradeResult),
}

fn execute_fake_order_send(
    state: &mut ServerState,
    config: &FakeEaConfig,
    reader: &mut PayloadReader<'_>,
) -> FakeOrderSendResult {
    let sym = read_wire_str(reader).unwrap_or_default();
    let otype = reader.read_i32().unwrap_or(0);
    let vol = reader.read_f64().unwrap_or(0.0);
    let price = reader.read_f64().unwrap_or(0.0);
    let sl = reader.read_f64().unwrap_or(0.0);
    let tp = reader.read_f64().unwrap_or(0.0);
    let comment = read_wire_str(reader).unwrap_or_default();
    let _dev = reader.read_u32().unwrap_or(10);
    let exp = reader.read_i64().unwrap_or(0);
    let magic = reader.read_u64().unwrap_or(0);
    let filling = reader.read_u8().unwrap_or(0);
    let stop_limit = reader.read_f64().unwrap_or(0.0);
    let type_time = reader.read_u8().unwrap_or(0);
    let position = reader.read_u64().unwrap_or(0);
    let position_by = reader.read_u64().unwrap_or(0);

    let kill_switch_active = state.kill_switch_state == 1 || state.kill_switch_state == 2;
    if kill_switch_active {
        state.kill_switch_orders_blocked += 1;
        return FakeOrderSendResult::KillBlocked;
    }

    if config.disconnect_on_order_send && !state.disconnected_once {
        state.disconnected_once = true;
        if config.execute_before_disconnect {
            record_order(
                state,
                &sym,
                otype,
                vol,
                price,
                sl,
                tp,
                &comment,
                magic,
                exp,
                filling,
                stop_limit,
                type_time,
                position,
                position_by,
            );
        }
        return FakeOrderSendResult::Disconnect;
    }

    if let Some(retcode) = config.reject_retcode {
        let res = Mt5TradeResult {
            retcode,
            ..Default::default()
        };
        return FakeOrderSendResult::Done(0, res);
    }

    let wire_key = parse_wire_id(&comment).map(str::to_string);
    let res = if let Some(cached) = wire_key.as_ref().and_then(|k| state.ea_cache.get(k)) {
        *cached
    } else {
        let executed = record_order(
            state,
            &sym,
            otype,
            vol,
            price,
            sl,
            tp,
            &comment,
            magic,
            exp,
            filling,
            stop_limit,
            type_time,
            position,
            position_by,
        );
        if let Some(k) = wire_key {
            state.ea_cache.insert(k, executed);
        }
        executed
    };
    FakeOrderSendResult::Done(1, res)
}

#[allow(clippy::too_many_arguments)]
fn record_order(
    state: &mut ServerState,
    sym: &str,
    otype: i32,
    vol: f64,
    price: f64,
    sl: f64,
    tp: f64,
    comment: &str,
    magic: u64,
    expiration: i64,
    filling_wire: u8,
    stop_limit: f64,
    type_time_wire: u8,
    position: u64,
    position_by: u64,
) -> Mt5TradeResult {
    let filling = if filling_wire > 0 {
        filling_wire as i32 - 1
    } else {
        2
    };
    let type_time = if type_time_wire > 0 {
        type_time_wire as i32 - 1
    } else if expiration > 0 {
        2
    } else {
        0
    };
    if (2..=5).contains(&otype) {
        return record_pending_order(
            state,
            sym,
            otype,
            vol,
            price,
            sl,
            tp,
            comment,
            magic,
            expiration,
            filling,
            type_time,
            stop_limit,
            position,
            position_by,
        );
    }
    record_execution(
        state,
        sym,
        otype,
        vol,
        price,
        sl,
        tp,
        comment,
        magic,
        filling,
        stop_limit,
        type_time,
        position_by,
    )
}

#[allow(clippy::too_many_arguments)]
fn record_pending_order(
    state: &mut ServerState,
    sym: &str,
    otype: i32,
    vol: f64,
    price: f64,
    sl: f64,
    tp: f64,
    comment: &str,
    magic: u64,
    expiration: i64,
    filling: i32,
    type_time: i32,
    stop_limit: f64,
    position: u64,
    position_by: u64,
) -> Mt5TradeResult {
    let order_ticket = state.next_ticket;
    state.next_ticket += 1;
    let time_setup = 1_700_000_200i64;
    let mut ord = Mt5Order {
        ticket: order_ticket,
        time_setup,
        time_setup_msc: time_setup * 1000,
        time_expiration: expiration,
        order_type: otype,
        type_time,
        type_filling: filling,
        state: 1,
        magic,
        position_id: position,
        position_by_id: position_by,
        reason: 3,
        volume_initial: vol,
        volume_current: vol,
        price_open: if price > 0.0 { price } else { 1.0850 },
        sl,
        tp,
        price_current: 1.0852,
        price_stoplimit: stop_limit,
        ..Default::default()
    };
    write_fixed_cstr(&mut ord.symbol, sym);
    write_fixed_cstr(&mut ord.comment, comment);
    state.pending_orders.push(ord);
    state.history_orders.push(ord);
    Mt5TradeResult {
        retcode: 10008,
        order: order_ticket,
        price,
        ..Default::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn record_execution(
    state: &mut ServerState,
    sym: &str,
    otype: i32,
    vol: f64,
    price: f64,
    sl: f64,
    tp: f64,
    comment: &str,
    magic: u64,
    filling: i32,
    stop_limit: f64,
    type_time: i32,
    position_by: u64,
) -> Mt5TradeResult {
    let order_ticket = state.next_ticket;
    let deal_ticket = state.next_ticket + 1;
    state.next_ticket += 2;
    let exec_price = if price > 0.0 { price } else { 1.0852 };

    let mut pos = Mt5Position {
        ticket: order_ticket,
        time: 1_700_000_200,
        position_type: otype,
        volume: vol,
        price_open: exec_price,
        price_current: exec_price,
        sl,
        tp,
        magic,
        ..Default::default()
    };
    write_fixed_cstr(&mut pos.symbol, sym);
    write_fixed_cstr(&mut pos.comment, comment);
    state.positions.push(pos);

    let mut deal = Mt5Deal {
        ticket: deal_ticket,
        order: order_ticket,
        position_id: order_ticket,
        time: 1_700_000_200,
        time_msc: 1_700_000_200_000,
        deal_type: otype,
        entry: 0,
        volume: vol,
        price: exec_price,
        magic,
        fee: 0.0,
        reason: 0,
        ..Default::default()
    };
    write_fixed_cstr(&mut deal.symbol, sym);
    write_fixed_cstr(&mut deal.comment, comment);
    state.deals.push(deal);
    let mut history_order = Mt5Order {
        ticket: order_ticket,
        time_setup: 1_700_000_200,
        time_setup_msc: 1_700_000_200_000,
        time_done: 1_700_000_200,
        time_done_msc: 1_700_000_200_000,
        order_type: otype,
        type_time,
        type_filling: filling,
        state: 3,
        magic,
        position_id: order_ticket,
        position_by_id: position_by,
        reason: 3,
        volume_initial: vol,
        volume_current: 0.0,
        price_open: exec_price,
        sl,
        tp,
        price_current: exec_price,
        price_stoplimit: stop_limit,
        ..Default::default()
    };
    write_fixed_cstr(&mut history_order.symbol, sym);
    write_fixed_cstr(&mut history_order.comment, comment);
    state.history_orders.push(history_order);

    Mt5TradeResult {
        retcode: 10009,
        deal: deal_ticket,
        order: order_ticket,
        volume: vol,
        price: exec_price,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;
    use crate::OrderRequest;

    #[test]
    fn fake_ea_server_copy_rates_range_returns_full_rates() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let from = 1_700_000_040;
        let to = from + 4 * 60;
        let rates = client
            .copy_rates_range("EURUSD", crate::Timeframe::M1, from, to)
            .unwrap();
        assert_eq!(rates.len(), 5);
        assert_eq!(rates[0].spread, 12);
        assert_eq!(rates[0].real_volume, 500);
        assert_eq!(rates[0].volume, 100);
        assert_eq!(
            rates,
            client
                .copy_rates("EURUSD", crate::Timeframe::M1, from, to)
                .unwrap()
        );
    }

    #[test]
    fn fake_ea_server_copy_rates_from_returns_count_bars() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let date_from = 1_700_000_280;
        let rates = client
            .copy_rates_from("EURUSD", crate::Timeframe::M1, date_from, 5)
            .unwrap();
        assert_eq!(rates.len(), 5);
        assert_eq!(rates[0].time, date_from - 4 * 60);
        assert_eq!(rates[4].time, date_from);
        assert_eq!(rates[0].spread, 12);
        assert_eq!(rates[0].real_volume, 500);
        assert!(client
            .copy_rates_from("EURUSD", crate::Timeframe::M1, date_from, 0)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn fake_ea_server_copy_rates_from_pos_returns_count_bars() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let rates = client
            .copy_rates_from_pos("EURUSD", crate::Timeframe::M1, 2, 5)
            .unwrap();
        assert_eq!(rates.len(), 5);
        assert_eq!(rates[4].time, 1_700_000_000 - 2 * 60);
        assert_eq!(rates[0].time, 1_700_000_000 - 6 * 60);
        assert_eq!(rates[0].spread, 12);
        assert_eq!(rates[0].real_volume, 500);
        assert!(client
            .copy_rates_from_pos("EURUSD", crate::Timeframe::M1, 0, 0)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn fake_ea_server_copy_ticks_from_returns_count_ticks() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let date_from = 1_700_000_100;
        let ticks = client
            .copy_ticks_from("EURUSD", date_from, 5, crate::CopyTicksFlags::All)
            .unwrap();
        assert_eq!(ticks.len(), 5);
        assert_eq!(ticks[0].symbol, "EURUSD");
        assert_eq!(ticks[0].time, date_from);
        assert_eq!(ticks[0].time_msc, date_from * 1000);
        assert_eq!(ticks[4].time, date_from + 4);
        assert_eq!(ticks[4].time_msc, (date_from + 4) * 1000);
        assert_eq!(ticks[0].flags, 2 | 4);
        let trade_ticks = client
            .copy_ticks_from("EURUSD", date_from, 2, crate::CopyTicksFlags::Trade)
            .unwrap();
        assert_eq!(trade_ticks.len(), 2);
        assert_eq!(trade_ticks[0].flags, 8 | 16);
        assert!(client
            .copy_ticks_from("EURUSD", date_from, 0, crate::CopyTicksFlags::All)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn fake_ea_server_copy_ticks_range_returns_ticks_and_chunks() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let date_from = 1_700_000_100;
        let date_to = date_from + 4;
        let ticks = client
            .copy_ticks_range("EURUSD", date_from, date_to, crate::CopyTicksFlags::All)
            .unwrap();
        assert_eq!(ticks.len(), 5);
        assert_eq!(ticks[0].symbol, "EURUSD");
        assert_eq!(ticks[0].time, date_from);
        assert_eq!(ticks[0].time_msc, date_from * 1000);
        assert_eq!(ticks[4].time, date_to);
        assert_eq!(ticks[4].time_msc, date_to * 1000);
        assert_eq!(ticks[0].flags, 2 | 4);

        let trade_ticks = client
            .copy_ticks_range(
                "EURUSD",
                date_from,
                date_from + 1,
                crate::CopyTicksFlags::Trade,
            )
            .unwrap();
        assert_eq!(trade_ticks.len(), 2);
        assert_eq!(trade_ticks[0].flags, 8 | 16);

        // Trigger adaptive bisection (> 3600s) and verify boundary dedup.
        let chunked_end = date_from + 4_000;
        let chunked = client
            .copy_ticks_range("EURUSD", date_from, chunked_end, crate::CopyTicksFlags::All)
            .unwrap();
        assert_eq!(chunked.len(), 4_001);
        assert_eq!(chunked.first().unwrap().time, date_from);
        assert_eq!(chunked.last().unwrap().time, chunked_end);
        assert!(chunked.windows(2).all(|w| w[0].time_msc < w[1].time_msc));

        assert!(matches!(
            client.copy_ticks_range("EURUSD", date_to, date_from, crate::CopyTicksFlags::All),
            Err(crate::Mt5Error::InvalidTimeRange { .. })
        ));
    }

    #[test]
    fn fake_ea_server_copy_rates_chunked_over_capacity_is_complete() {
        // A range larger than BAR_LIST_CAPACITY must download completely with no false
        // missing ranges even when the caller asks for an oversized chunk (2000 > 1000).
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let symbol = "EURUSD";
        let tf = crate::Timeframe::M1;
        let from = 1_699_999_980; // M1-aligned
        let num_bars = 1500;
        let end = from + (num_bars as i64 - 1) * tf.seconds();

        let res = client
            .copy_rates_chunked_detailed(symbol, tf, from, end, 2000)
            .unwrap();
        assert_eq!(res.state, crate::HistoryState::Complete);
        assert!(res.missing_ranges.is_empty());
        assert!(res.rates.len() >= num_bars);
        let times: std::collections::HashSet<i64> = res.rates.iter().map(|r| r.time).collect();
        assert_eq!(times.len(), res.rates.len(), "no duplicate bars");
        assert!(res.rates.iter().all(|r| r.time >= from && r.time <= end));
        assert_eq!(res.rates.first().unwrap().time, from);
        assert_eq!(res.rates.last().unwrap().time, end);
    }

    #[test]
    fn fake_ea_server_copy_rates_chunked_at_capacity_is_complete() {
        // Exactly BAR_LIST_CAPACITY bars must not trigger status -2.
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let symbol = "EURUSD";
        let tf = crate::Timeframe::M1;
        let from = 1_699_999_980;
        let num_bars = 1000; // == BAR_LIST_CAPACITY
        let end = from + (num_bars as i64 - 1) * tf.seconds();

        let res = client
            .copy_rates_chunked_detailed(symbol, tf, from, end, 1000)
            .unwrap();
        assert_eq!(res.state, crate::HistoryState::Complete);
        assert!(res.missing_ranges.is_empty());
        assert_eq!(res.rates.len(), num_bars);
    }

    #[test]
    fn fake_ea_server_copy_rates_chunked_small_range_is_complete() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let symbol = "EURUSD";
        let tf = crate::Timeframe::M1;
        let from = 1_699_999_980; // M1-aligned
        let end = from + 4 * tf.seconds();

        let res = client
            .copy_rates_chunked_detailed(symbol, tf, from, end, 100)
            .unwrap();
        assert_eq!(res.state, crate::HistoryState::Complete);
        assert!(res.missing_ranges.is_empty());
        assert_eq!(res.rates.len(), 5);
    }

    #[test]
    fn fake_ea_server_copy_rates_chunked_cancelled() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let symbol = "EURUSD";
        let tf = crate::Timeframe::M1;
        let from = 1_699_999_980;
        let end = from + 1000 * tf.seconds();
        let cancel = std::sync::atomic::AtomicBool::new(true);

        let res = client
            .copy_rates_chunked_cancellable(symbol, tf, from, end, 1000, Some(&cancel))
            .unwrap();
        assert_eq!(res.state, crate::HistoryState::Cancelled);
    }

    #[test]
    fn fake_ea_server_copy_rates_chunked_handles_minus2_by_bisection() {
        // Windows larger than the threshold provoke status -2; the client must bisect
        // them until each page fits, then reassemble the full range with no gaps.
        let client = FakeEaServer::connect(FakeEaConfig {
            rates_minus2_threshold: Some(100),
            ..Default::default()
        })
        .unwrap();
        let symbol = "EURUSD";
        let tf = crate::Timeframe::M1;
        let from = 1_699_999_980;
        let num_bars = 300;
        let end = from + (num_bars as i64 - 1) * tf.seconds();

        let res = client
            .copy_rates_chunked_detailed(symbol, tf, from, end, 1000)
            .unwrap();
        assert_eq!(res.state, crate::HistoryState::Complete);
        assert!(res.missing_ranges.is_empty());
        assert_eq!(res.rates.len(), num_bars);
        let times: std::collections::HashSet<i64> = res.rates.iter().map(|r| r.time).collect();
        assert_eq!(times.len(), res.rates.len(), "no duplicate bars");
    }

    #[test]
    fn fake_ea_server_history_orders_total_filters_range() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        assert_eq!(client.history_orders_total(0, 2_000_000_000).unwrap(), 0);

        let res = client
            .order_send(&OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0800).magic(42))
            .unwrap();
        assert_eq!(res.retcode, 10009);
        let pending = client
            .order_send(
                &OrderRequest::pending("EURUSD", crate::OrderType::BuyLimit, 0.1, 1.0800)
                    .stop_loss(1.0700)
                    .magic(42),
            )
            .unwrap();
        assert_eq!(pending.retcode, 10008);
        assert_eq!(client.history_orders_total(0, 2_000_000_000).unwrap(), 2);
        assert_eq!(
            client
                .history_orders_total(1_700_000_200, 1_700_000_200)
                .unwrap(),
            2
        );
        assert_eq!(
            client
                .history_orders_total(1_700_000_201, 2_000_000_000)
                .unwrap(),
            0
        );
        assert!(matches!(
            client.history_orders_total(2_000_000_000, 1_700_000_000),
            Err(crate::Mt5Error::InvalidTimeRange { .. })
        ));
    }

    #[test]
    fn fake_ea_server_history_orders_get_returns_full_records_and_filters() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        assert!(client.history_orders(0, 2_000_000_000).unwrap().is_empty());

        let filled = client
            .order_send(&OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0800).magic(42))
            .unwrap();
        let pending = client
            .order_send(
                &OrderRequest::pending("GBPUSD", crate::OrderType::BuyLimit, 0.2, 1.2500)
                    .stop_loss(1.0700)
                    .take_profit(1.2600)
                    .magic(43),
            )
            .unwrap();
        assert_eq!(filled.retcode, 10009);
        assert_eq!(pending.retcode, 10008);

        let orders = client.history_orders(0, 2_000_000_000).unwrap();
        assert_eq!(orders.len(), 2);
        let filled_history = orders
            .iter()
            .find(|o| o.ticket == filled.order)
            .expect("filled order in history");
        assert_eq!(filled_history.state, 3);
        assert_eq!(filled_history.magic, 42);
        assert_eq!(filled_history.position_id, filled.order);
        assert_eq!(filled_history.time_setup, 1_700_000_200);
        assert_eq!(filled_history.time_setup_msc, 1_700_000_200_000);
        assert_eq!(filled_history.time_done, 1_700_000_200);
        assert_eq!(filled_history.time_done_msc, 1_700_000_200_000);
        assert_eq!(filled_history.volume_initial, 0.1);
        assert_eq!(filled_history.volume_current, 0.0);
        assert_eq!(filled_history.price_open, 1.0852);
        assert_eq!(filled_history.symbol, "EURUSD");

        let pending_history = orders
            .iter()
            .find(|o| o.ticket == pending.order)
            .expect("pending order in history");
        assert_eq!(pending_history.state, 1);
        assert_eq!(pending_history.magic, 43);
        assert_eq!(pending_history.order_type, crate::OrderType::BuyLimit);
        assert_eq!(pending_history.take_profit, 1.2600);
        assert_eq!(pending_history.symbol, "GBPUSD");

        assert_eq!(
            client
                .history_orders_filtered(0, 0, Some(filled.order), None)
                .unwrap()
                .len(),
            1
        );
        let by_position = client
            .history_orders_filtered(0, 0, None, Some(filled.order))
            .unwrap();
        assert_eq!(by_position.len(), 1);
        assert_eq!(by_position[0].ticket, filled.order);
        assert_eq!(
            client
                .history_orders_filtered(1_700_000_201, 2_000_000_000, None, None)
                .unwrap()
                .len(),
            0
        );
        assert!(matches!(
            client.history_orders(2_000_000_000, 1_700_000_000),
            Err(crate::Mt5Error::InvalidTimeRange { .. })
        ));
    }

    #[test]
    fn fake_ea_server_deals_get_filters_and_ignores_range_for_identity_filters() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        assert!(client.deals(0, 2_000_000_000).unwrap().is_empty());

        let first = client
            .order_send(
                &OrderRequest::buy("EURUSD", 0.1)
                    .stop_loss(1.0800)
                    .magic(101),
            )
            .unwrap();
        let second = client
            .order_send(
                &OrderRequest::buy("GBPUSD", 0.2)
                    .stop_loss(1.2500)
                    .magic(202),
            )
            .unwrap();
        assert_eq!(first.retcode, 10009);
        assert_eq!(second.retcode, 10009);

        let all = client.deals(0, 2_000_000_000).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(
            client
                .deals_filtered(0, 2_000_000_000, Some(202), None)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            client
                .deals_filtered(0, 2_000_000_000, None, Some("EURUSD"))
                .unwrap()
                .len(),
            1
        );
        assert!(client
            .deals_filtered(0, 1_700_000_199, None, None)
            .unwrap()
            .is_empty());

        let by_ticket = client
            .history_deals_filtered(0, 0, None, None, Some(first.deal), None)
            .unwrap();
        assert_eq!(by_ticket.len(), 1);
        assert_eq!(by_ticket[0].ticket, first.deal);
        assert_eq!(by_ticket[0].symbol, "EURUSD");
        assert_eq!(by_ticket[0].magic, 101);

        let by_position = client
            .history_deals_filtered(0, 0, None, None, None, Some(second.order))
            .unwrap();
        assert_eq!(by_position.len(), 1);
        assert_eq!(by_position[0].ticket, second.deal);
        assert_eq!(by_position[0].position_id, second.order);
        assert_eq!(by_position[0].symbol, "GBPUSD");

        assert!(client
            .history_deals_filtered(0, 0, None, None, Some(first.order), None)
            .unwrap()
            .is_empty());
        assert_eq!(
            client
                .history_deals_filtered(0, 0, Some(101), Some("EURUSD"), None, Some(first.order))
                .unwrap()
                .len(),
            1
        );
        assert!(matches!(
            client.history_deals_filtered(2_000_000_000, 0, None, None, None, None),
            Err(crate::Mt5Error::InvalidTimeRange { .. })
        ));
    }

    #[test]
    fn fake_ea_server_deals_get_pages_histories_above_capacity() {
        let client = FakeEaServer::connect_seeded(FakeEaConfig::default(), |state| {
            for i in 1..=4100u64 {
                let mut deal = Mt5Deal {
                    ticket: i,
                    order: i + 10_000,
                    position_id: i + 20_000,
                    time: 1_700_000_000 + i as i64,
                    time_msc: (1_700_000_000 + i as i64) * 1000,
                    deal_type: if i % 2 == 0 { 1 } else { 0 },
                    entry: 0,
                    magic: if i % 2 == 0 { 777 } else { 888 },
                    volume: 0.1,
                    price: 1.0850,
                    fee: 0.0,
                    reason: 0,
                    ..Default::default()
                };
                write_fixed_cstr(
                    &mut deal.symbol,
                    if i % 2 == 0 { "EURUSD" } else { "GBPUSD" },
                );
                state.deals.push(deal);
            }
        })
        .unwrap();

        let all = client.deals(0, 2_000_000_000).unwrap();
        assert_eq!(all.len(), 4100);
        assert_eq!(all.first().unwrap().ticket, 1);
        assert_eq!(all[4095].ticket, 4096);
        assert_eq!(all[4096].ticket, 4097);
        assert_eq!(all.last().unwrap().ticket, 4100);

        let filtered = client
            .deals_filtered(0, 2_000_000_000, Some(777), Some("EURUSD"))
            .unwrap();
        assert_eq!(filtered.len(), 2050);
        assert!(filtered
            .iter()
            .all(|d| d.ticket % 2 == 0 && d.symbol == "EURUSD"));
        assert_eq!(filtered.last().unwrap().ticket, 4100);

        let by_ticket = client
            .history_deals_filtered(0, 0, None, None, Some(4100), None)
            .unwrap();
        assert_eq!(by_ticket.len(), 1);
        assert_eq!(by_ticket[0].ticket, 4100);
        let by_position = client
            .history_deals_filtered(0, 0, None, None, None, Some(20_001))
            .unwrap();
        assert_eq!(by_position.len(), 1);
        assert_eq!(by_position[0].ticket, 1);
    }

    #[test]
    fn fake_ea_server_deals_same_second_not_deduped_by_time() {
        // Multiple deals in the same second must all be returned; deduplication is by
        // deal ticket, not by whole-second timestamp (A-17).
        let client = FakeEaServer::connect_seeded(FakeEaConfig::default(), |state| {
            for i in 1..=5u64 {
                let mut deal = Mt5Deal {
                    ticket: 1000 + i,
                    order: i,
                    position_id: i,
                    time: 1_700_000_000, // same second for all five deals
                    time_msc: 1_700_000_000_000 + i as i64,
                    deal_type: if i % 2 == 0 { 1 } else { 0 },
                    entry: 0,
                    magic: 777,
                    volume: 0.1,
                    price: 1.0850,
                    fee: 0.0,
                    reason: 0,
                    ..Default::default()
                };
                write_fixed_cstr(&mut deal.symbol, "EURUSD");
                state.deals.push(deal);
            }
        })
        .unwrap();

        let all = client.deals(1_700_000_000, 1_700_000_000).unwrap();
        assert_eq!(all.len(), 5, "all 5 same-second deals must be returned");
        let tickets: Vec<u64> = all.iter().map(|d| d.ticket).collect();
        for i in 1..=5u64 {
            assert!(tickets.contains(&(1000 + i)), "deal ticket {i} missing");
        }
    }

    #[test]
    fn fake_ea_server_copy_rates_from_pos_minus2_retry_pagination() {
        // Same -2 page-retry behavior for copy_rates_from_pos (A-17).
        let client = FakeEaServer::connect_seeded(
            FakeEaConfig {
                rates_from_minus2_threshold: Some(100),
                ..Default::default()
            },
            |_| {},
        )
        .unwrap();

        let rates = client
            .copy_rates_from_pos("EURUSD", crate::Timeframe::M1, 0, 101)
            .unwrap();
        assert_eq!(
            rates.len(),
            101,
            "all 101 bars must be returned after -2 retries"
        );

        // Rates are returned in chronological order.
        let times: Vec<i64> = rates.iter().map(|r| r.time).collect();
        assert!(times.windows(2).all(|w| w[1] > w[0]));
        assert_eq!(times.len(), 101);
    }

    #[test]
    fn fake_ea_server_symbols_and_filtered_list() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let symbols = client.symbols().unwrap();
        assert_eq!(
            symbols.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            vec!["EURUSD", "GBPUSD"]
        );
        let filtered = client
            .symbols_filtered(|s| s.name.starts_with("EUR"))
            .unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "EURUSD");
    }

    #[test]
    fn fake_ea_server_handles_account_ping_and_order_send() {
        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();
        let acct = client.account_info().unwrap();
        assert_eq!(acct.balance, 10_000.0);
        assert_eq!(acct.currency, "USD");
        assert_eq!(acct.login, 101);
        assert_eq!(acct.name, "Fake Account");
        assert_eq!(acct.server, "Demo-Server");
        assert_eq!(acct.company, "Fake Broker");
        assert_eq!(acct.profit, 0.0);
        assert_eq!(acct.margin_free, 10_000.0);
        assert!(acct.trade_allowed);
        assert!(acct.fifo_close);

        let term = client.terminal_info().unwrap();
        assert!(term.community_account);
        assert!(term.community_connection);
        assert!(term.connected);
        assert!(!term.dlls_allowed);
        assert!(term.trade_allowed);
        assert!(!term.tradeapi_disabled);
        assert_eq!(term.build, 4620);
        assert_eq!(term.maxbars, 100_000);
        assert_eq!(term.codepage, 1252);
        assert_eq!(term.ping_last, 15_250);
        assert_eq!(term.community_balance, 42.5);
        assert_eq!(term.retransmission, 0.25);
        assert_eq!(term.company, "Fake Broker");
        assert_eq!(term.name, "MetaTrader 5 Fake Terminal");
        assert_eq!(term.language, "English");

        let ping = client.ping().unwrap();
        assert_eq!(ping.protocol, PROTOCOL_VERSION);

        let res = client
            .order_send(&OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0800).magic(42))
            .unwrap();
        assert_eq!(res.retcode, 10009);
        assert_eq!(client.positions().unwrap().len(), 1);
    }

    #[test]
    fn fake_ea_server_order_send_with_type_filling() {
        use crate::types::FillingMode;

        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();

        // Caller-selected FOK filling mode is accepted on the wire.
        let fok = client
            .order_send(
                &OrderRequest::buy("EURUSD", 0.1)
                    .stop_loss(1.0800)
                    .magic(42)
                    .type_filling(FillingMode::Fok),
            )
            .unwrap();
        assert_eq!(fok.retcode, 10009);

        // Caller-selected IOC filling mode is accepted on the wire.
        let ioc = client
            .order_send(
                &OrderRequest::buy("EURUSD", 0.1)
                    .stop_loss(1.0800)
                    .magic(42)
                    .type_filling(FillingMode::Ioc),
            )
            .unwrap();
        assert_eq!(ioc.retcode, 10009);

        // Caller-selected RETURN filling mode is accepted on the wire.
        let ret = client
            .order_send(
                &OrderRequest::buy("EURUSD", 0.1)
                    .stop_loss(1.0800)
                    .magic(42)
                    .type_filling(FillingMode::Return),
            )
            .unwrap();
        assert_eq!(ret.retcode, 10009);

        // Default (None) still works: EA auto-selects via GetSymbolFillingMode.
        let auto = client
            .order_send(&OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0800).magic(42))
            .unwrap();
        assert_eq!(auto.retcode, 10009);

        assert_eq!(client.positions().unwrap().len(), 4);
    }

    #[test]
    fn fake_ea_server_order_send_optional_request_fields() {
        use crate::types::{FillingMode, OrderType, OrderTypeTime};

        let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();

        let res = client
            .order_send(
                &OrderRequest::pending("EURUSD", OrderType::BuyLimit, 0.1, 1.0800)
                    .stop_loss(1.0700)
                    .magic(42)
                    .stop_limit(1.0790)
                    .type_filling(FillingMode::Ioc)
                    .type_time(OrderTypeTime::Day)
                    .position(555)
                    .position_by(666),
            )
            .unwrap();
        assert_eq!(res.retcode, 10008);

        let orders = client.pending_orders().unwrap();
        let order = orders.iter().find(|o| o.ticket == res.order).unwrap();
        assert_eq!(order.type_filling, 1);
        assert_eq!(order.type_time, 1);
        assert!((order.price_stoplimit - 1.0790).abs() < 1e-9);
        assert_eq!(order.position_id, 555);
        assert_eq!(order.position_by_id, 666);

        // Omitted optional fields fall back to the previous defaults.
        let res2 = client
            .order_send(
                &OrderRequest::pending("EURUSD", OrderType::BuyLimit, 0.1, 1.0800)
                    .stop_loss(1.0700)
                    .magic(42),
            )
            .unwrap();
        let orders = client.pending_orders().unwrap();
        let order2 = orders.iter().find(|o| o.ticket == res2.order).unwrap();
        assert_eq!(order2.type_time, 0);
        assert_eq!(order2.type_filling, 2);
        assert_eq!(order2.price_stoplimit, 0.0);
        assert_eq!(order2.position_id, 0);
        assert_eq!(order2.position_by_id, 0);

        client.shutdown().unwrap();
    }
}
