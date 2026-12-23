//! Low-level wire protocol constants and packed struct layouts matching `mt5_bridge.mq5`.
//!
//! All structs are marked `#[repr(C, packed)]` to match the wire layout
//! in the MQL5 serialiser. When the `schema` feature is enabled, they
//! additionally derive `schemars::JsonSchema` for JSON Schema export.
#![allow(clippy::disallowed_methods)]

use static_assertions::{assert_eq_size, const_assert_eq};

/// Wire format for the numeric prefix of a symbol specification (569 bytes).
///
/// Carries the 84 official MT5 symbol numeric fields in declaration order.
/// The `CMD_SYM_INFO` / `CMD_SYMBOLS_GET` payload appends twelve
/// length-prefixed UTF-8 strings (`category`, `currency_base`,
/// `currency_profit`, `currency_margin`, `bank`, `description`, `exchange`,
/// `formula`, `isin`, `name`, `page`, `path`) after this prefix.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mt5SymInfo {
    pub custom: u8,
    pub chart_mode: i32,
    pub select: u8,
    pub visible: u8,
    pub session_deals: i64,
    pub session_buy_orders: i64,
    pub session_sell_orders: i64,
    pub volume: i64,
    pub volumehigh: i64,
    pub volumelow: i64,
    pub time: i64,
    pub digits: i32,
    pub spread: i32,
    pub spread_float: u8,
    pub ticks_bookdepth: i32,
    pub trade_calc_mode: i32,
    pub trade_mode: i32,
    pub start_time: i64,
    pub expiration_time: i64,
    pub trade_stops_level: i32,
    pub trade_freeze_level: i32,
    pub trade_exemode: i32,
    pub swap_mode: i32,
    pub swap_rollover3days: i32,
    pub margin_hedged_use_leg: u8,
    pub expiration_mode: i32,
    pub filling_mode: i32,
    pub order_mode: i32,
    pub order_gtc_mode: i32,
    pub option_mode: i32,
    pub option_right: i32,
    pub bid: f64,
    pub bidhigh: f64,
    pub bidlow: f64,
    pub ask: f64,
    pub askhigh: f64,
    pub asklow: f64,
    pub last: f64,
    pub lasthigh: f64,
    pub lastlow: f64,
    pub volume_real: f64,
    pub volumehigh_real: f64,
    pub volumelow_real: f64,
    pub option_strike: f64,
    pub point: f64,
    pub trade_tick_value: f64,
    pub trade_tick_value_profit: f64,
    pub trade_tick_value_loss: f64,
    pub trade_tick_size: f64,
    pub trade_contract_size: f64,
    pub trade_accrued_interest: f64,
    pub trade_face_value: f64,
    pub trade_liquidity_rate: f64,
    pub volume_min: f64,
    pub volume_max: f64,
    pub volume_step: f64,
    pub volume_limit: f64,
    pub swap_long: f64,
    pub swap_short: f64,
    pub margin_initial: f64,
    pub margin_maintenance: f64,
    pub session_volume: f64,
    pub session_turnover: f64,
    pub session_interest: f64,
    pub session_buy_orders_volume: f64,
    pub session_sell_orders_volume: f64,
    pub session_open: f64,
    pub session_close: f64,
    pub session_aw: f64,
    pub session_price_settlement: f64,
    pub session_price_limit_min: f64,
    pub session_price_limit_max: f64,
    pub margin_hedged: f64,
    pub price_change: f64,
    pub price_volatility: f64,
    pub price_theoretical: f64,
    pub price_greeks_delta: f64,
    pub price_greeks_theta: f64,
    pub price_greeks_gamma: f64,
    pub price_greeks_vega: f64,
    pub price_greeks_rho: f64,
    pub price_greeks_omega: f64,
    pub price_sensitivity: f64,
    pub basis: f64,
}

/// Wire format for OHLCV bar rate (60 bytes).
/// Corresponds directly to MT5 `MqlRates`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mt5Rate {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: i64,
    pub spread: i32,
    pub _rv: i64, // real_volume
}

/// Wire format for price tick (52 bytes).
/// Corresponds directly to MT5 `MqlTick`.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mt5Tick {
    pub time: i64,
    pub bid: f64,
    pub ask: f64,
    pub last: f64,
    pub volume: u64,
    pub flags: u32,
    pub volume_real: f64,
}

/// Wire format for order execution results (104 bytes).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mt5TradeResult {
    pub retcode: u32,
    pub deal: u64,
    pub order: u64,
    pub position: u64,
    pub volume: f64,
    pub price: f64,
    pub bid: f64,
    pub ask: f64,
    pub comment: [u8; 32],
    pub request_id: u64,
    pub retcode_external: u32,
}

/// Wire format for a dry-run order check result (84 bytes).
///
/// `comment` is a fixed 32-byte NUL-padded buffer.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mt5OrderCheckResult {
    pub retcode: u32,
    pub balance: f64,
    pub equity: f64,
    pub profit: f64,
    pub margin: f64,
    pub margin_free: f64,
    pub margin_level: f64,
    pub comment: [u8; 32],
}

/// Wire format for a single DOM snapshot level (28 bytes).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mt5BookLevel {
    pub book_type: i32,
    pub price: f64,
    pub volume: f64,
    pub volume_real: f64,
}

/// Wire format for open position (184 bytes).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mt5Position {
    pub ticket: u64,
    pub time: i64,
    pub position_type: i32, // 0 = Buy, 1 = Sell
    pub magic: u64,
    pub volume: f64,
    pub price_open: f64,
    pub sl: f64,
    pub tp: f64,
    pub price_current: f64,
    pub profit: f64,
    pub swap: f64,
    pub symbol: [u8; 32],
    pub comment: [u8; 32],
    pub identifier: u64,
    pub reason: i32,
    pub time_msc: i64,
    pub time_update: i64,
    pub time_update_msc: i64,
}

impl Default for Mt5Position {
    fn default() -> Self {
        Self {
            ticket: 0,
            time: 0,
            position_type: 0,
            magic: 0,
            volume: 0.0,
            price_open: 0.0,
            sl: 0.0,
            tp: 0.0,
            price_current: 0.0,
            profit: 0.0,
            swap: 0.0,
            symbol: [0u8; 32],
            comment: [0u8; 32],
            identifier: 0,
            reason: 0,
            time_msc: 0,
            time_update: 0,
            time_update_msc: 0,
        }
    }
}

/// Wire format for working pending order (244 bytes).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mt5Order {
    pub ticket: u64,
    pub time_setup: i64,
    pub time_setup_msc: i64,
    pub time_done: i64,
    pub time_done_msc: i64,
    pub time_expiration: i64,
    pub order_type: i32, // 2 = BuyLimit, 3 = SellLimit, 4 = BuyStop, 5 = SellStop
    pub type_time: i32,
    pub type_filling: i32,
    pub state: i32,
    pub magic: u64,
    pub position_id: u64,
    pub position_by_id: u64,
    pub reason: i32,
    pub volume_initial: f64,
    pub volume_current: f64,
    pub price_open: f64,
    pub sl: f64,
    pub tp: f64,
    pub price_current: f64,
    pub price_stoplimit: f64,
    pub symbol: [u8; 32],
    pub comment: [u8; 32],
    pub external_id: [u8; 32],
}

impl Default for Mt5Order {
    fn default() -> Self {
        Self {
            ticket: 0,
            time_setup: 0,
            time_setup_msc: 0,
            time_done: 0,
            time_done_msc: 0,
            time_expiration: 0,
            order_type: 0,
            type_time: 0,
            type_filling: 0,
            state: 0,
            magic: 0,
            position_id: 0,
            position_by_id: 0,
            reason: 0,
            volume_initial: 0.0,
            volume_current: 0.0,
            price_open: 0.0,
            sl: 0.0,
            tp: 0.0,
            price_current: 0.0,
            price_stoplimit: 0.0,
            symbol: [0u8; 32],
            comment: [0u8; 32],
            external_id: [0u8; 32],
        }
    }
}

/// Wire format for a completed deal from MT5 history (204 bytes).
///
/// Fields beyond `profit` (fee, reason, external_id) apply to all deal types,
/// including non-trade deals (balance, credit, charge, correction, bonus,
/// commission, interest, tax, ...).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mt5Deal {
    pub ticket: u64,
    pub order: u64,
    pub position_id: u64,
    pub time: i64,
    pub time_msc: i64,
    pub deal_type: i32, // MT5 ENUM_DEAL_TYPE (0=BUY, 1=SELL, plus non-trade types)
    pub entry: i32,     // 0 = In, 1 = Out, 2 = InOut, 3 = OutBy
    pub magic: u64,
    pub volume: f64,
    pub price: f64,
    pub commission: f64,
    pub swap: f64,
    pub profit: f64,
    pub fee: f64,
    pub reason: i32, // MT5 ENUM_DEAL_REASON
    pub symbol: [u8; 32],
    pub comment: [u8; 32],
    pub external_id: [u8; 32], // DEAL_EXTERNAL_ID (fixed 32-byte buffer)
}

impl Default for Mt5Deal {
    fn default() -> Self {
        Self {
            ticket: 0,
            order: 0,
            position_id: 0,
            time: 0,
            time_msc: 0,
            deal_type: 0,
            entry: 0,
            magic: 0,
            volume: 0.0,
            price: 0.0,
            commission: 0.0,
            swap: 0.0,
            profit: 0.0,
            fee: 0.0,
            reason: 0,
            symbol: [0u8; 32],
            comment: [0u8; 32],
            external_id: [0u8; 32],
        }
    }
}

/// Wire format for packet header (16 bytes, protocol v6+).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHdr {
    pub length: u32,
    pub kind: u8,
    pub _pad: u8,
    pub id: u16,
    pub status: i32,
    pub request_id: u32,
}

/// Asynchronous market data tick event pushed by the EA (88 bytes, protocol v6+).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mt5TickEvent {
    pub symbol: [u8; 32],
    pub time_msc: i64,
    pub bid: f64,
    pub ask: f64,
    pub last: f64,
    pub volume: u64,
    pub flags: u32,
    pub _pad: i32,
    pub event_seq: u64,
}

impl Default for Mt5TickEvent {
    fn default() -> Self {
        Self {
            symbol: [0u8; 32],
            time_msc: 0,
            bid: 0.0,
            ask: 0.0,
            last: 0.0,
            volume: 0,
            flags: 0,
            _pad: 0,
            event_seq: 0,
        }
    }
}

/// Asynchronous trade transaction event pushed by the EA (176 bytes, protocol v6+).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mt5TradeEvent {
    pub deal: u64,
    pub order: u64,
    pub position: u64,
    pub time: i64,
    pub trans_type: i32,
    pub order_type: i32,
    pub price: f64,
    pub volume: f64,
    pub sl: f64,
    pub tp: f64,
    pub symbol: [u8; 32],
    pub comment: [u8; 32],
    pub deal_entry: i32,
    pub deal_type: i32,
    pub deal_magic: u64,
    pub deal_position_id: u64,
    pub deal_reason: i32,
    pub _pad: i32,
    pub event_seq: u64,
}

impl Default for Mt5TradeEvent {
    fn default() -> Self {
        Self {
            deal: 0,
            order: 0,
            position: 0,
            time: 0,
            trans_type: 0,
            order_type: 0,
            price: 0.0,
            volume: 0.0,
            sl: 0.0,
            tp: 0.0,
            symbol: [0u8; 32],
            comment: [0u8; 32],
            deal_entry: 0,
            deal_type: 0,
            deal_magic: 0,
            deal_position_id: 0,
            deal_reason: 0,
            _pad: 0,
            event_seq: 0,
        }
    }
}

/// Asynchronous depth-of-market book event pushed by the EA (72 bytes, protocol v6+).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mt5BookEvent {
    pub symbol: [u8; 32],
    pub time_msc: i64,
    pub book_type: i32,
    pub _pad: i32,
    pub price: f64,
    pub volume: f64,
    pub event_seq: u64,
}

impl Default for Mt5BookEvent {
    fn default() -> Self {
        Self {
            symbol: [0u8; 32],
            time_msc: 0,
            book_type: 0,
            _pad: 0,
            price: 0.0,
            volume: 0.0,
            event_seq: 0,
        }
    }
}

/// Asynchronous bar event pushed by the EA upon bar close (96 bytes, protocol v7+).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mt5BarEvent {
    pub symbol: [u8; 32],
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: i64,
    pub timeframe: i32,
    pub spread: i32,
    pub event_seq: u64,
}

impl Default for Mt5BarEvent {
    fn default() -> Self {
        Self {
            symbol: [0u8; 32],
            time: 0,
            open: 0.0,
            high: 0.0,
            low: 0.0,
            close: 0.0,
            volume: 0,
            timeframe: 0,
            spread: 0,
            event_seq: 0,
        }
    }
}

/// Bridge-wide statistics snapshot (64 bytes, packed).
///
/// Returned by `CMD_STATS` (27).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mt5Stats {
    pub uptime_secs: u64,
    pub requests_total: u64,
    pub tick_drops: u64,
    pub trade_drops: u64,
    pub book_drops: u64,
    pub bar_drops: u64,
    pub tick_queue_depth: u32,
    pub trade_queue_depth: u32,
    pub last_error: i32,
    pub protocol: u32,
}

/// Packet kind on the wire (protocol v5+).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketKind {
    Request = 0,
    Response = 1,
    Event = 2,
}

/// Event kind on the wire (protocol v5+).
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    Tick = 1,
    Trade = 2,
    Book = 3,
    Bar = 4,
}

/// Wire transaction kinds (WTX_*) matching the MQL5 EA
pub const WTX_OTHER: i32 = 0;
pub const WTX_DEAL_ADD: i32 = 1;
pub const WTX_ORDER_ADD: i32 = 2;
pub const WTX_ORDER_DELETE: i32 = 3;
pub const WTX_ORDER_UPDATE: i32 = 4;
pub const WTX_POSITION: i32 = 5;
pub const WTX_REQUEST: i32 = 6;

/// Frame and query caps
pub const MT5_MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;
pub const MT5_MAX_BARS_PER_FETCH: usize =
    (MT5_MAX_FRAME_BYTES - 64) / std::mem::size_of::<Mt5Rate>();

// Wire protocol handshake version matching mt5_bridge.mq5.
pub const PROTOCOL_VERSION: u32 = 10;

pub const MT5_OK: i32 = 1;
pub const MT5_ERR_GENERAL: i32 = 0;
pub const MT5_ERR_SEND_FAILED: i32 = -1;
pub const MT5_ERR_UNKNOWN_EXECUTION: i32 = -2;
pub const MT5_ERR_PIPE_DISCONNECTED: i32 = -3;
pub const MT5_ERR_SERVER_AUTH_FAILED: i32 = -4;
pub const MT5_ERR_EA_REJECTED: i32 = -5;
pub const MT5_ERR_ALREADY_INITIALIZED: i32 = -6;
pub const MT5_ERR_BUFFER_TOO_SMALL: i32 = -7;

/// Largest of four sizes, usable in const contexts (MSRV-compatible; `Ord::max`
/// is not yet const-stable).
const fn max_event_size(a: usize, b: usize, c: usize, d: usize) -> usize {
    let m = if a > b { a } else { b };
    let m = if m > c { m } else { c };
    if m > d {
        m
    } else {
        d
    }
}

/// Maximum wire payload size of any asynchronous event pushed by the EA.
///
/// Sized from the largest event struct at compile time so the Rust event pump
/// can allocate a buffer that fits every event type (`Mt5TradeEvent` = 176 bytes
/// today) and never has to parse a truncated payload. Kept in sync with the
/// packed-struct size assertions below.
pub const MAX_EVENT_SIZE: usize = max_event_size(
    std::mem::size_of::<Mt5TradeEvent>(),
    std::mem::size_of::<Mt5TickEvent>(),
    std::mem::size_of::<Mt5BookEvent>(),
    std::mem::size_of::<Mt5BarEvent>(),
);

// Ensure struct memory layouts match C header at compile-time.
const_assert_eq!(std::mem::size_of::<Mt5SymInfo>(), 569);
const_assert_eq!(std::mem::size_of::<Mt5Rate>(), 60);
const_assert_eq!(std::mem::size_of::<Mt5Tick>(), 52);
const_assert_eq!(std::mem::size_of::<Mt5TradeResult>(), 104);
const_assert_eq!(std::mem::size_of::<Mt5OrderCheckResult>(), 84);
const_assert_eq!(std::mem::size_of::<Mt5BookLevel>(), 28);
const_assert_eq!(std::mem::size_of::<Mt5Position>(), 184);
const_assert_eq!(std::mem::size_of::<Mt5Order>(), 244);
const_assert_eq!(std::mem::size_of::<Mt5Deal>(), 204);
const_assert_eq!(std::mem::size_of::<PacketHdr>(), 16);
const_assert_eq!(std::mem::size_of::<Mt5TickEvent>(), 88);
const_assert_eq!(std::mem::size_of::<Mt5TradeEvent>(), 176);
const_assert_eq!(std::mem::size_of::<Mt5BookEvent>(), 72);
const_assert_eq!(std::mem::size_of::<Mt5BarEvent>(), 96);
const_assert_eq!(std::mem::size_of::<Mt5Stats>(), 64);

// The pump buffer is allocated from MAX_EVENT_SIZE; this pins the documented
// 176-byte value so any future event layout change is noticed here.
const_assert_eq!(MAX_EVENT_SIZE, 176);

// Ensure field offsets match expected layout (validates packing).
assert_eq_size!(Mt5SymInfo, [u8; 569]);
assert_eq_size!(Mt5Rate, [u8; 60]);
assert_eq_size!(Mt5Tick, [u8; 52]);
assert_eq_size!(Mt5TradeResult, [u8; 104]);
assert_eq_size!(Mt5OrderCheckResult, [u8; 84]);
assert_eq_size!(Mt5BookLevel, [u8; 28]);
assert_eq_size!(Mt5Position, [u8; 184]);
assert_eq_size!(Mt5Order, [u8; 244]);
assert_eq_size!(Mt5Deal, [u8; 204]);
assert_eq_size!(PacketHdr, [u8; 16]);
assert_eq_size!(Mt5TickEvent, [u8; 88]);
assert_eq_size!(Mt5TradeEvent, [u8; 176]);
assert_eq_size!(Mt5BookEvent, [u8; 72]);
assert_eq_size!(Mt5BarEvent, [u8; 96]);
assert_eq_size!(Mt5Stats, [u8; 64]);

/// Callback signature invoked when an asynchronous bridge event arrives.
pub type Mt5EventCallback = unsafe extern "C" fn(u16, *const u8, u32);

// ── Capability bitmask (CMD_INIT success payload trailing u32) ───────────────

/// EA supports `CMD_ORDER_CHECK`.
pub const CAP_ORDER_CHECK: u32 = 1 << 0;
/// EA supports hypothetical margin/profit calculation commands.
pub const CAP_ORDER_CALC: u32 = 1 << 1;
/// EA supports `CMD_ORDER_SEND_BATCH`.
pub const CAP_BATCH: u32 = 1 << 2;
/// EA supports one-shot `CMD_BOOK_GET` snapshots.
pub const CAP_BOOK_GET: u32 = 1 << 3;
/// EA supports runtime kill switch commands.
pub const CAP_KILL_SWITCH: u32 = 1 << 4;
/// EA supports `TRADE_ACTION_CLOSE_BY` / `position_by`.
pub const CAP_CLOSE_BY: u32 = 1 << 5;
/// EA supports the extended optional trade request fields.
pub const CAP_TRADE_FIELDS_V2: u32 = 1 << 6;
/// EA validates the canonical full-request fingerprint on cached idempotent resends.
pub const CAP_EXTENDED_IDEMPOTENCY: u32 = 1 << 7;
/// EA advertises an optional MQL5 Service command pipe at `<pipe>_cmd`.
pub const CAP_SPLIT_PIPE: u32 = 1 << 8;

/// Bitmask of capabilities this bridge build can advertise.
pub const SUPPORTED_CAPABILITIES: u32 = CAP_ORDER_CHECK
    | CAP_ORDER_CALC
    | CAP_BATCH
    | CAP_BOOK_GET
    | CAP_KILL_SWITCH
    | CAP_CLOSE_BY
    | CAP_TRADE_FIELDS_V2
    | CAP_EXTENDED_IDEMPOTENCY;

/// Request-header status flag: the order is fire-and-forget
/// (`Mt5Client::order_send_async`). The EA replies through the
/// trade-event stream instead of on the pipe, so the caller must
/// correlate the fill out of band (for example by `client_order_id`).
pub const PIPE_FLAG_ORDER_ASYNC: i32 = 1 << 0;

/// Hard cap on entries accepted by a single `CMD_ORDER_SEND_BATCH` request.
pub const MAX_BATCH_ORDERS: usize = 64;

/// Protocol command IDs defined in `mt5_bridge.mq5`.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolCmd {
    Init = 1,
    Shutdown = 2,
    Rates = 3,
    Account = 4,
    OrderSend = 5,
    OrderClose = 6,
    OrderModify = 7,
    SymTick = 8,
    SymInfo = 9,
    PositionsGet = 10,
    OrdersGet = 11,
    DealsGet = 12,
    SubscribeTicks = 13,
    UnsubscribeTicks = 14,
    SubscribeTrade = 15,
    UnsubscribeTrade = 16,
    SubscribeBook = 17,
    UnsubscribeBook = 18,
    SubscribeBars = 19,
    UnsubscribeBars = 20,
    Ping = 21,
    SymbolsTotal = 22,
    SymbolsGet = 23,
    SymbolSelect = 24,
    CalendarEvents = 25,
    CalendarCountries = 26,
    Stats = 27,
    TerminalInfo = 28,
    RatesFrom = 29,
    RatesFromPos = 30,
    TicksFrom = 31,
    TicksRange = 32,
    HistoryOrdersTotal = 33,
    HistoryOrdersGet = 34,
    Version = 35,
    OrderCheck = 36,
    OrderCalcMargin = 37,
    OrderCalcProfit = 38,
    OrderSendBatch = 39,
    BookGet = 40,
    KillSwitch = 41,
    OrderCloseBy = 42,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;

    #[test]
    fn max_event_size_covers_every_event_payload() {
        let sizes = [
            std::mem::size_of::<Mt5TickEvent>(),
            std::mem::size_of::<Mt5TradeEvent>(),
            std::mem::size_of::<Mt5BookEvent>(),
            std::mem::size_of::<Mt5BarEvent>(),
        ];
        assert_eq!(MAX_EVENT_SIZE, 176);
        assert_eq!(MAX_EVENT_SIZE, *sizes.iter().max().unwrap());
        assert!(sizes.iter().all(|&size| size <= MAX_EVENT_SIZE));
    }

    #[test]
    fn mt5_err_buffer_too_small_is_a_distinct_negative_code() {
        assert_eq!(MT5_ERR_BUFFER_TOO_SMALL, -7);
        assert_ne!(MT5_ERR_BUFFER_TOO_SMALL, MT5_OK);
        assert_ne!(MT5_ERR_BUFFER_TOO_SMALL, MT5_ERR_GENERAL);
        assert_ne!(MT5_ERR_BUFFER_TOO_SMALL, MT5_ERR_SEND_FAILED);
        assert_ne!(MT5_ERR_BUFFER_TOO_SMALL, MT5_ERR_UNKNOWN_EXECUTION);
        assert_ne!(MT5_ERR_BUFFER_TOO_SMALL, MT5_ERR_PIPE_DISCONNECTED);
        assert_ne!(MT5_ERR_BUFFER_TOO_SMALL, MT5_ERR_SERVER_AUTH_FAILED);
        assert_ne!(MT5_ERR_BUFFER_TOO_SMALL, MT5_ERR_EA_REJECTED);
        assert_ne!(MT5_ERR_BUFFER_TOO_SMALL, MT5_ERR_ALREADY_INITIALIZED);
    }
}
