# Rust API Reference

Comprehensive reference for public structs, enums, methods, and functions in `mt5-bridge` (version 0.10.0).

## Getting Started

For step-by-step installation and connection, see:

| Task | Page |
| :--- | :--- |
| Install the EA in MT5 | [Install the Expert Advisor](../getting-started/install-ea.md) |
| Connect from Rust | [Quick Start — Rust](../getting-started/quickstart-rust.md) |
| Configuration (EA inputs, env vars, features) | [Configuration Reference](configuration.md) |

---

## `Mt5Client`

`Mt5Client` is the primary thread-safe client managing direct named pipe IPC, market data queries, and trade execution.

### Connection & Lifecycle

| Method | Signature | Description |
| :--- | :--- | :--- |
| `connect` | `pub fn connect(login: i64, password: &str, server: &str) -> Result<Self>` | Connects directly over the configured named pipe (`MT5_PIPE_NAME` or `"mt5bridge"`). `password` is matched against `InpPipeSecret`, not the broker account password; when empty it resolves `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE`. A non-zero `login` or non-empty `server` is only cross-checked against the attached terminal account. |
| `connect_with_pipe` | `pub fn connect_with_pipe(pipe_name: &str, login: i64, password: &str, server: &str) -> Result<Self>` | Connects directly to an explicit named pipe (supports multiple concurrent clients per process). Uses the same pipe-secret and terminal cross-check semantics as `connect`. |
| `connect_with_secret` | `pub fn connect_with_secret(secret: &str) -> Result<Self>` | Connects using only the pipe secret token (`InpPipeSecret`); recommended because it avoids exposing login/server fields over IPC. An empty token resolves `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE`. |
| `set_symbol_cache_ttl` | `pub fn set_symbol_cache_ttl(&mut self, ttl: Duration)` | Overrides in-memory cache TTL for `symbol_info` lookups (default: 60 seconds). |
| `shutdown` | `pub fn shutdown(&self) -> Result<()>` | Gracefully disconnects from the MT5 pipe server. Automatically called on `Drop`. |

### Bridge Diagnostics & Observability

| Method | Signature | Description |
| :--- | :--- | :--- |
| `ping` | `pub fn ping(&self) -> Result<PingResult>` | Heartbeat returning raw broker server time, protocol version, and RTT. |
| `version` | `pub fn version(&self) -> Result<VersionInfo>` | Terminal build number, MQL5 / EA build number, and EA compilation date (`CMD_VERSION`). Useful for compatibility checks and bug reports. |
| `stats` | `pub fn stats(&self) -> Result<BridgeStats>` | Bridge uptime, request/drop counters, queue depths, request latency percentiles (`latency_p50_us`, `latency_p95_us`, `latency_p99_us`, populated with the `metrics` feature), last error, protocol version. |
| `process_connection_count` | `pub fn process_connection_count() -> usize` | Legacy compatibility shim; always returns `0` because direct-pipe clients are not tracked in a process-wide slot. |

With the `metrics` feature enabled, production paths update the process-wide Prometheus registry (`mt5_bridge::telemetry`) in addition to the per-connection `stats()` snapshot:

- `mt5_bridge_requests_total` increments for every request frame written successfully (including fire-and-forget async order writes and the `CMD_INIT` handshake).
- `mt5_bridge_drops_total` increments whenever a pushed event is dropped by a full transport lane or client raw/callback queue.
- `mt5_bridge_queue_depth` is updated by `stats()` to the combined bulk and priority event queue depth of that connection.
- `mt5_bridge_request_latency_us` observes every completed request/response round trip (not only `ping()`); fire-and-forget writes are excluded. Latency fields in `BridgeStats` report the process-wide percentiles from this histogram.

Counters aggregate across clients in the same process because the registry is process-global; per-connection request/drop counters and queue depths remain available from `stats()`.

### Account & Symbol Data

| Method | Signature | Description |
| :--- | :--- | :--- |
| `account_info` | `pub fn account_info(&self) -> Result<AccountInfo>` | Full real-time account info: login, trade/margin modes, leverage, limits, balances, credit, profit, equity, margin fields, assets/liabilities, blocked commission, plus name, server, currency, and company. |
| `terminal_info` | `pub fn terminal_info(&self) -> Result<TerminalInfo>` | Terminal status, capabilities, connectivity flags, build/codepage/maxbars, ping, community balance, retransmission, and terminal paths (`CMD_TERMINAL_INFO`). |
| `symbol_info` | `pub fn symbol_info(&self, symbol: &str) -> Result<SymbolInfo>` | Full 96-field official symbol specification (pricing, trading modes, limits, swaps, margins, sessions, quote fields, and descriptive strings) with thread-safe caching. |
| `symbol_tick` | `pub fn symbol_tick(&self, symbol: &str) -> Result<Tick>` | Latest quote tick (bid, ask, last, volume, volume_real, flags); timestamp follows `InpConvertToUTC`. |
| `symbols_total` | `pub fn symbols_total(&self) -> Result<u32>` | Total number of symbols available in the terminal (`CMD_SYMBOLS_TOTAL`). |
| `symbols_page` | `pub fn symbols_page(&self, page: u32, page_size: u32) -> Result<Vec<SymbolInfo>>` | Paged wide symbol list (`CMD_SYMBOLS_GET`). |
| `symbols` | `pub fn symbols(&self) -> Result<Vec<SymbolInfo>>` | Full symbol list, paging internally. |
| `symbols_filtered` | `pub fn symbols_filtered(&self, f: impl Fn(&SymbolInfo) -> bool) -> Result<Vec<SymbolInfo>>` | Symbol list filtered by the predicate `f`. |
| `symbol_select` | `pub fn symbol_select(&self, symbol: &str, enable: bool) -> Result<()>` | Select/deselect a symbol in Market Watch (`CMD_SYMBOL_SELECT`). |
| `calendar_events` | `pub fn calendar_events(&self, from: u64, to: u64) -> Result<Vec<CalendarEvent>>` | Economic calendar events in a UTC time window (`CMD_CALENDAR_EVENTS`). |
| `calendar_countries` | `pub fn calendar_countries(&self) -> Result<Vec<String>>` | Countries that have calendar events (`CMD_CALENDAR_COUNTRIES`). |

### Historical Market Data

| Method | Signature | Description |
| :--- | :--- | :--- |
| `copy_rates_range` | `pub fn copy_rates_range(&self, symbol: &str, timeframe: Timeframe, from: i64, to: i64) -> Result<Vec<Rate>>` | Alias for `copy_rates` using the official MT5 name. Returns raw `Rate` structs (including `spread` and `real_volume`) within UTC timestamp range `[from, to]`. |
| `copy_rates_from` | `pub fn copy_rates_from(&self, symbol: &str, timeframe: Timeframe, date_from: i64, count: usize) -> Result<Vec<Rate>>` | Count-based historical query returning up to `count` raw `Rate` structs ending at or before `date_from` (UTC seconds), in chronological order. |
| `copy_rates_from_pos` | `pub fn copy_rates_from_pos(&self, symbol: &str, timeframe: Timeframe, start_pos: usize, count: usize) -> Result<Vec<Rate>>` | Index-based historical query returning up to `count` raw `Rate` structs starting at bar index `start_pos` (`0` = current bar), in chronological order. |
| `copy_ticks_from` | `pub fn copy_ticks_from(&self, symbol: &str, date_from: i64, count: usize, flags: CopyTicksFlags) -> Result<Vec<Tick>>` | Historical tick query returning up to `count` `Tick` structs starting from `date_from` (UTC seconds), filtered by `flags` (`All`, `Info`, `Trade`), in chronological order. |
| `copy_ticks_range` | `pub fn copy_ticks_range(&self, symbol: &str, date_from: i64, date_to: i64, flags: CopyTicksFlags) -> Result<Vec<Tick>>` | Historical tick range query within `[date_from, date_to]` (UTC seconds), filtered by `flags`, automatically bisecting and deduplicating oversized ranges. |
| `copy_rates` | `pub fn copy_rates(&self, symbol: &str, timeframe: Timeframe, from: i64, to: i64) -> Result<Vec<Rate>>` | Raw `Rate` structs within UTC timestamp range `[from, to]`. Rejects requests exceeding 1M bars. |
| `copy_bars` | `pub fn copy_bars(&self, symbol: &str, timeframe: Timeframe, from: i64, to: i64) -> Result<Vec<Bar>>` | Convenience wrapper around `copy_rates` returning clean `Bar` records. |
| `copy_rates_chunked` | `pub fn copy_rates_chunked(&self, symbol: &str, timeframe: Timeframe, start: i64, end: i64, chunk_bars: usize) -> Result<Vec<Rate>>` | Deep history downloader with stabilization retries. |
| `copy_rates_chunked_detailed` | `pub fn copy_rates_chunked_detailed(&self, symbol: &str, timeframe: Timeframe, start: i64, end: i64, chunk_bars: usize) -> Result<HistoryResult>` | Detailed downloader returning `HistoryResult` with completeness tracking. |

### Order & Position Management

| Method | Signature | Description |
| :--- | :--- | :--- |
| `order_send` | `pub fn order_send(&self, req: &OrderRequest) -> Result<TradeResult>` | Submits a market order (Buy/Sell) or pending order (Limit/Stop). |
| `order_send_batch` | `pub fn order_send_batch(&self, requests: &[OrderRequest]) -> Result<Vec<TradeResult>>` | Submits up to 64 orders in a single pipe round-trip (falls back to sequential `order_send` if `CAP_BATCH` is absent). |
| `order_close` | `pub fn order_close(&self, ticket: u64) -> Result<TradeResult>` | Closes an open position or cancels a pending order by ticket ID. |
| `close_position` | `pub fn close_position(&self, ticket: u64) -> Result<TradeResult>` | Semantic alias for closing an open market position by ticket ID. |
| `order_close_with_magic` | `pub fn order_close_with_magic(&self, ticket: u64, magic: u64) -> Result<TradeResult>` | Closes position with strategy magic-number ownership verification. |
| `close_position_with_magic` | `pub fn close_position_with_magic(&self, ticket: u64, magic: u64) -> Result<TradeResult>` | Same as `order_close_with_magic`. |
| `order_modify` | `pub fn order_modify(&self, ticket: u64, stop_loss: Level, take_profit: Level) -> Result<TradeResult>` | Modifies SL and TP levels on an existing ticket. |
| `order_modify_with_magic` | `pub fn order_modify_with_magic(&self, ticket: u64, magic: u64, stop_loss: Level, take_profit: Level) -> Result<TradeResult>` | Modifies stops with magic-number ownership verification. |
| `order_calc_margin` | `pub fn order_calc_margin(&self, side: TradeSide, symbol: &str, volume: f64, price: f64) -> Result<f64>` | Margin required for a hypothetical market order via `CMD_ORDER_CALC_MARGIN` (`TradeSide::Buy`/`TradeSide::Sell`). |
| `order_check` | `pub fn order_check(&self, side: TradeSide, symbol: &str, volume: f64, price: f64) -> Result<OrderCheckResult>` | Dry-run pre-trade check via `CMD_ORDER_CHECK` (`TradeSide::Buy`/`TradeSide::Sell`). Returns `OrderCheckResult` with retcode, balance, equity, profit, margin, margin_free, margin_level, comment. |
| `calculate_lot_size` | `pub fn calculate_lot_size(&self, symbol: &str, risk_percent: f64, stop_distance: f64, balance: f64) -> Result<f64>` | Position size for a given risk percentage and stop distance. Fetches `SymbolInfo` for `symbol` and computes the lot size that risks `risk_percent` of `balance` against a stop `stop_distance` price units away; result is rounded down to the nearest valid lot step (never exceeding intended risk) and clamped to `[volume_min, volume_max]`. Returns `0.0` for invalid inputs. No trade wire command is sent (only the symbol info query). |
| `book_get` | `pub fn book_get(&self, symbol: &str) -> Result<OrderBookSnapshot>` | One-shot DOM snapshot via `CMD_BOOK_GET`. Returns `OrderBookSnapshot` with `symbol`, `time_msc`, and `levels` (each `OrderBookLevel` with `book_type`, `price`, `volume`, `volume_real`). `book_type` `1` = buy/bid side, `2` = sell/ask side. |
| `kill_switch_status` | `pub fn kill_switch_status(&self) -> Result<KillSwitchStatus>` | Query the runtime kill switch status via `CMD_KILL_SWITCH`. Returns `KillSwitchStatus` with state, orders_blocked, and reason. |
| `kill_switch_set` | `pub fn kill_switch_set(&self, state: KillSwitchState, reason: &str) -> Result<()>` | Set the runtime kill switch state via `CMD_KILL_SWITCH` (Disable/Enable/Trip). |
| `positions` | `pub fn positions(&self) -> Result<Vec<Position>>` | Queries all active open positions in the terminal. |
| `positions_filtered` | `pub fn positions_filtered(&self, magic: Option<u64>, symbol: Option<&str>) -> Result<Vec<Position>>` | Queries open positions matching optional magic and/or symbol filters. |
| `pending_orders` | `pub fn pending_orders(&self) -> Result<Vec<WorkingOrder>>` | Queries all active working pending orders. |
| `pending_orders_filtered` | `pub fn pending_orders_filtered(&self, magic: Option<u64>, symbol: Option<&str>) -> Result<Vec<WorkingOrder>>` | Queries working pending orders with optional filters. |
| `deals` | `pub fn deals(&self, from: i64, to: i64) -> Result<Vec<Deal>>` | Queries completed trade execution history within UTC range `[from, to]`. |
| `deals_filtered` | `pub fn deals_filtered(&self, from: i64, to: i64, magic: Option<u64>, symbol: Option<&str>) -> Result<Vec<Deal>>` | Deal history with optional magic and/or symbol filters. Results above `DEALS_CAPACITY` (4096) are fetched automatically in pages. |
| `history_deals_filtered` | `pub fn history_deals_filtered(&self, from: i64, to: i64, magic: Option<u64>, symbol: Option<&str>, ticket: Option<u64>, position: Option<u64>) -> Result<Vec<Deal>>` | Deal history filtered by magic, symbol, deal ticket, and/or position id (`CMD_DEALS_GET`). A ticket or position filter searches the complete available deal history and ignores the date range; results above `DEALS_CAPACITY` are paged automatically. |
| `history_orders_total` | `pub fn history_orders_total(&self, from: i64, to: i64) -> Result<u32>` | Number of historical orders within UTC range `[from, to]` (`CMD_HISTORY_ORDERS_TOTAL`). |
| `history_orders` | `pub fn history_orders(&self, from: i64, to: i64) -> Result<Vec<HistoryOrder>>` | Historical orders (filled, canceled, expired, or rejected) within UTC range `[from, to]`. |
| `history_orders_filtered` | `pub fn history_orders_filtered(&self, from: i64, to: i64, ticket: Option<u64>, position: Option<u64>) -> Result<Vec<HistoryOrder>>` | Historical orders filtered by ticket and/or position id (`CMD_HISTORY_ORDERS_GET`). A ticket or position filter searches the complete available order history and ignores the date range. |
| `events_dropped_total` | `pub fn events_dropped_total(&self) -> u64` | Total dropped push-streaming events across the bounded transport and client event queues. |

---

## Streaming APIs

Real-time streaming built on Tokio async broadcast & mpsc channels (always enabled).

### Real-Time Push Streaming

Event-driven streaming directly fed from MT5's `OnTick()`, `OnBookEvent()`, `OnTradeTransaction()`, and bar closing events:

| Method | Signature | Description |
| :--- | :--- | :--- |
| `subscribe_ticks` | `pub fn subscribe_ticks(&self, symbol: &str) -> Result<TickSubscription>` | Subscribes to push tick events using default `StreamMode::Latest`. |
| `subscribe_ticks_with_mode` | `pub fn subscribe_ticks_with_mode(&self, symbol: &str, mode: StreamMode) -> Result<TickSubscription>` | Subscribe with explicit mode: `Lossless` (backpressure/lag detection) or `Latest` (lowest latency). |
| `unsubscribe_ticks` | `pub fn unsubscribe_ticks(&self, symbol: &str) -> Result<()>` | Unsubscribe from push tick quotes. |
| `subscribe_book` | `pub fn subscribe_book(&self, symbol: &str) -> Result<BookSubscription>` | Subscribe to real-time Level II Market Depth updates. |
| `unsubscribe_book` | `pub fn unsubscribe_book(&self, symbol: &str) -> Result<()>` | Unsubscribe from Level II depth stream. |
| `subscribe_trade` | `pub fn subscribe_trade(&self) -> Result<TradeSubscription>` | Subscribe to real-time broker trade transactions with order comment attribution. |
| `unsubscribe_trade` | `pub fn unsubscribe_trade(&self) -> Result<()>` | Unsubscribe from broker trade transactions stream. |
| `subscribe_bars` | `pub fn subscribe_bars(&self, symbol: &str, timeframe: Timeframe) -> Result<tokio::sync::broadcast::Receiver<Bar>>` | Subscribe to real-time closed-bar notifications. |
| `unsubscribe_bars` | `pub fn unsubscribe_bars(&self, symbol: &str, timeframe: Timeframe) -> Result<()>` | Unsubscribe from closed-bar stream. |

### Polling-Based Streams (Fallback & Candle Aggregation)

| Function | Signature | Description |
| :--- | :--- | :--- |
| `stream_ticks` | `pub fn stream_ticks(client: Arc<Mt5Client>, symbol: &str, poll_interval: Duration) -> mpsc::Receiver<Result<Tick, StreamError>>` | Spawns background task polling `symbol_tick()`, deduplicates identical ticks. |
| `stream_ticks_with_config` | `pub fn stream_ticks_with_config(client: Arc<Mt5Client>, symbol: &str, config: StreamConfig) -> mpsc::Receiver<Result<Tick, StreamError>>` | Tick streaming with explicit buffer size, interval, and backpressure policy. |
| `stream_bars` | `pub fn stream_bars(client, symbol, timeframe, poll_interval, include_incomplete) -> mpsc::Receiver<Result<Bar, StreamError>>` | Emits completed `Bar` on candle close. Extended lookback for calendar intervals (W1, MN1). |

### Stream Backpressure & Loss Semantics

- **`BackpressurePolicy::DropLatest`** (default): When the receiver buffer is full, the newest incoming quote is discarded while the buffered backlog is retained. The poller never blocks, but a lagging consumer sees stale quotes first and then a gap — it does **not** guarantee “latest value wins”.
- **`BackpressurePolicy::Block`**: When the buffer is full, the background poller awaits channel capacity. No polled quote is discarded, but quotes arriving while the poller is stalled are skipped rather than queued.

---

## Data Structures & Models

### `AccountInfo`

```rust
pub struct AccountInfo {
    pub login: i64,                 // Account login number
    pub trade_mode: i32,            // ENUM_ACCOUNT_TRADE_MODE
    pub leverage: f64,              // Account leverage
    pub limit_orders: i32,          // Max active pending orders (0 = unlimited)
    pub margin_so_mode: i32,        // ENUM_ACCOUNT_STOPOUT_MODE
    pub trade_allowed: bool,        // Trading allowed on the account
    pub trade_expert: bool,         // Expert advisors allowed to trade
    pub margin_mode: i32,           // ENUM_ACCOUNT_MARGIN_MODE
    pub currency_digits: i32,       // Deposit currency decimal digits
    pub fifo_close: bool,           // FIFO close enforced
    pub balance: f64,               // Balance in deposit currency
    pub credit: f64,                // Credit in deposit currency
    pub profit: f64,                // Broker-reported floating P/L
    pub equity: f64,                // Current equity
    pub margin: f64,                // Reserved margin
    pub margin_free: f64,           // Available free margin for trading
    pub margin_level: f64,          // Broker-reported margin level %
    pub margin_so_call: f64,        // Margin call level %
    pub margin_so_so: f64,          // Stop-out level %
    pub margin_initial: f64,        // Initial margin requirement
    pub margin_maintenance: f64,    // Maintenance margin requirement
    pub assets: f64,                // Current account assets
    pub liabilities: f64,           // Current account liabilities
    pub commission_blocked: f64,    // Blocked commission
    pub name: String,               // Account holder name
    pub server: String,             // Trade server name
    pub currency: String,           // Deposit currency (e.g. "USD")
    pub company: String,            // Broker company name
}
```

- `profit` and `margin_level` are the direct broker/terminal values (not derived from other fields).
- `AccountInfo` implements `Default`, `Serialize`, and `Deserialize`.
- The previous `free_margin` field was renamed to `margin_free` for official MT5 parity.

### `KillSwitchState`

```rust
#[repr(u8)]
pub enum KillSwitchState {
    Disabled = 0,
    Enabled  = 1,
    Tripped  = 2,
}
```

- `Disabled` — kill switch off, orders flow normally.
- `Enabled` — kill switch on, all outgoing orders are blocked.
- `Tripped` — kill switch auto-tripped on risk breach; all outgoing orders are blocked until manually reset.
- `KillSwitchState::is_blocking()` returns `true` for both `Enabled` and `Tripped`.

### `KillSwitchStatus`

```rust
pub struct KillSwitchStatus {
    pub state: KillSwitchState,      // Current kill switch state
    pub orders_blocked: u64,         // Orders rejected since EA start
    pub reason: String,              // Reason for latest trip/state change
}
```

### `KillSwitchAutoTripConfig`

```rust
pub struct KillSwitchAutoTripConfig {
    pub enabled: bool,               // Auto-trip on/off (default false)
    pub max_daily_loss: f64,         // Max daily loss in deposit currency (0.0 = disabled)
    pub max_drawdown_pct: f64,       // Max drawdown as fraction of day-start equity (0.0 = disabled)
}
```

- All fields default to disabled. When `enabled` is `true`, the EA checks `max_daily_loss` and `max_drawdown_pct` against the current account equity on every order send. A breach transitions the kill switch from `Enabled` to `Tripped`.

### `kill_switch_auto_trip_check()`

```rust
pub fn kill_switch_auto_trip_check(
    config: &KillSwitchAutoTripConfig,
    account: &AccountInfo,
    day_start_equity: f64,
) -> Option<String>
```

- Pure helper that evaluates auto-trip conditions against the current account state.
- Returns `Some(reason)` when a risk breach is detected (daily loss or drawdown threshold exceeded), or `None` when no breach is found or auto-trip is disabled.
- `day_start_equity` is the baseline from which daily loss and drawdown are measured; callers track and update it (for example, resetting at the start of each trading day).

### `OrderBookLevel`

```rust
pub struct OrderBookLevel {
    /// MT5 `SYMBOL_BOOK_TYPE`: `1` bid/buy side, `2` ask/sell side.
    pub book_type: i32,
    pub price: f64,
    pub volume: f64,
    pub volume_real: f64,
}
```

- Mirrors `Mt5BookLevel` wire layout (28 bytes, packed).
- Implements `From<Mt5BookLevel>`.

### `OrderBookSnapshot`

```rust
pub struct OrderBookSnapshot {
    pub symbol: String,
    pub time_msc: i64,
    pub levels: Vec<OrderBookLevel>,
}
```

- Point-in-time depth-of-market snapshot returned by `Mt5Client::book_get` / `AsyncMt5Client::book_get`.
- `time_msc` is set to `0` by the one-shot `CMD_BOOK_GET` (the EA does not embed a timestamp in the snapshot response).

### `SymbolRegistry`

In-memory, thread-safe symbol cache constructed with a refresh callback:

```rust
let registry = SymbolRegistry::new(|| client.symbols());
registry.refresh()?;
let all = registry.symbols();
let majors = registry.symbols_filtered(|s| s.name.ends_with("USD"));
let eurusd = registry.find("EURUSD");
```

- `refresh(&self) -> Result<usize>`: Replaces the cached snapshot and returns the number of cached symbols.
- `symbols(&self) -> Vec<SymbolInfo>`: Returns a cloned snapshot of all cached symbols.
- `symbols_filtered(&self, f: impl Fn(&SymbolInfo) -> bool) -> Vec<SymbolInfo>`: Returns cached symbols matching `f`.
- `find(&self, symbol: &str) -> Option<SymbolInfo>`: Finds a cached symbol by exact `SymbolInfo.name`.
- `len(&self) -> usize` / `is_empty(&self) -> bool`: Cache size checks.

### `SymbolInfo`

Full specification and trading parameters for a symbol, using official MetaTrader 5
`symbol_info()` field names. Booleans are `bool`; integer and floating-point fields use
their natural widths; descriptive fields are UTF-8 `String`s.

```rust
pub struct SymbolInfo {
    pub custom: bool,
    pub chart_mode: i32,
    pub select: bool,
    pub visible: bool,
    pub session_deals: i64,
    pub session_buy_orders: i64,
    pub session_sell_orders: i64,
    pub volume: i64,
    pub volumehigh: i64,
    pub volumelow: i64,
    pub time: i64,
    pub digits: i32,
    pub spread: i32,
    pub spread_float: bool,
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
    pub margin_hedged_use_leg: bool,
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
    pub category: String,
    pub currency_base: String,
    pub currency_profit: String,
    pub currency_margin: String,
    pub bank: String,
    pub description: String,
    pub exchange: String,
    pub formula: String,
    pub isin: String,
    pub name: String,
    pub page: String,
    pub path: String,
}
```

- `calculate_lot_digits(lot_step: f64) -> u32`: Static helper returning decimal digits for a volume step.
- `round_lot(&self, lot: f64) -> f64`: Rounds lot to the nearest valid `volume_step`, clamped to `[volume_min, volume_max]`. Returns `0.0` for non-finite, `<= 0`, or sub-minimum lots.
- `floor_lot(&self, lot: f64) -> f64`: Floors lot down to `volume_step` without exceeding the requested value; `0.0` when below `volume_min`.
- `ceil_lot(&self, lot: f64) -> f64`: Ceils lot up to `volume_step`, clamped to `[volume_min, volume_max]`.
- `is_valid_lot(&self, lot: f64) -> bool`: Verifies `volume_min`/`volume_max`/`volume_step` constraints (rejects NaN/Infinity).
- `lot_digits(&self) -> u32`: Number of decimal digits for trade volumes based on `volume_step`.
- `is_min_lot_zero_aligned(&self) -> bool`: True when `volume_min` is a multiple of `volume_step`.
- `point_value(&self, volume: f64) -> f64`: Monetary value of a 1-point move, scaled by `(point / trade_tick_size) * trade_tick_value * volume`.
- `round_price(&self, price: f64) -> f64`: Rounds price to the nearest `trade_tick_size`, normalized to `digits`.
- `price_multiplier(&self) -> f64`: `trade_tick_value / trade_tick_size` fallback multiplier.
- `SymbolInfo` implements `Default`, `Serialize`, and `Deserialize`.

### `Tick`

```rust
pub struct Tick {
    pub symbol: String,
    pub time_msc: i64,     // milliseconds (UTC)
    pub time: i64,         // seconds (UTC)
    pub bid: f64,
    pub ask: f64,
    pub last: f64,
    pub volume: u64,
    pub flags: u32,
    pub event_seq: u64,
}
```

- `spread(&self) -> f64`: `ask - bid`.
- `mid(&self) -> f64`: `(ask + bid) / 2.0`.

### `Bar`

```rust
pub struct Bar {
    pub time: i64,         // seconds (UTC)
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}
```

- `mid(&self) -> f64`: `(high + low) / 2.0`
- `typical_price(&self) -> f64`: `(high + low + close) / 3.0`
- `range(&self) -> f64`: `high - low`
- `true_range(&self, prev_close: f64) -> f64`: Max of `high - low`, `\|high - prev_close\|`, `\|low - prev_close\|`.
- `is_bullish(&self) -> bool`: `close > open`.
- `is_bearish(&self) -> bool`: `close < open`.

### `Rate`

Raw 1-to-1 binary equivalent of MT5 `MqlRates`:
```rust
pub struct Rate {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: i64,
    pub spread: i32,
    pub real_volume: i64,
}
```

### `HistoryResult`

Returned from `copy_rates_chunked_detailed`:
```rust
use mt5_bridge::{HistoryState, Rate};
pub struct HistoryResult {
    pub rates: Vec<Rate>,
    pub state: HistoryState,
    pub missing_ranges: Vec<(i64, i64)>,
}
```

- `is_complete(&self) -> bool`: True when `state == HistoryState::Complete`.
- `is_cancelled(&self) -> bool`: True when the download was cancelled.
- `is_terminal(&self) -> bool`: True when the download reached a terminal state.

`HistoryState` is one of `Pending`, `Partial`, `Complete`, or `Cancelled`.

### `Timeframe`

Standard chart intervals: M1, M2, M3, M4, M5, M6, M10, M12, M15, M20, M30, H1, H2, H3, H4, H6, H8, H12, D1, W1, MN1.
- `to_mt5_const(self) -> i32`: MT5 `ENUM_TIMEFRAMES` constant.
- `seconds(self) -> i64`: Bar duration in seconds.
- `is_calendar_interval(self) -> bool`: True for W1, MN1.
- `as_str(self) -> &'static str`: Standard code (e.g. `"M15"`).
- `FromStr`: Parses `"m15"`, `"15m"`, `"h1"`, `"1h"`, `"d1"`.

### `OrderRequest`

Fluent builder for trades:
```rust
use mt5_bridge::{OrderRequest, OrderType, EA_DEFAULT_MAGIC};
let req = OrderRequest::buy("EURUSD", 0.1)
    .stop_loss(1.0800)
    .take_profit(1.0950)
    .deviation(10)
    .magic(EA_DEFAULT_MAGIC)
    .comment("my_bot_buy")
    .client_order_id("cid-123");

let req = OrderRequest::pending("EURUSD", OrderType::BuyLimit, 0.1, 1.0820)
    .expiration(1750000000)
    .stop_limit(1.0815)
    .type_filling(FillingMode::Ioc)
    .type_time(OrderTypeTime::Specified)
    .position(101)
    .position_by(202)
    .trade_action(TradeAction::CloseBy);
```

### `OrderType`

Corresponds to MT5 `ENUM_ORDER_TYPE`: Buy, Sell, BuyLimit, SellLimit, BuyStop, SellStop, BuyStopLimit, SellStopLimit.
- `is_buy(self) -> bool`: True for Buy, BuyLimit, BuyStop, BuyStopLimit.
- `is_sell(self) -> bool`: True for Sell, SellLimit, SellStop, SellStopLimit.
- `is_pending(self) -> bool`: True for all pending order types.
- `wire_code(self) -> i32` / `from_wire_code(code: i32) -> Option<Self>`: Wire conversion.

### `FillingMode`

MT5 `ENUM_ORDER_TYPE_FILLING`: `Fok`, `Ioc`, `Return`.
- `to_mt5(self) -> i32` / `from_mt5(value: i32) -> Option<Self>`: MT5 enum conversion (`0`=FOK, `1`=IOC, `2`=RETURN).
- `wire_code(self) -> u8` / `from_wire_code(code: u8) -> Option<Self>`: Optional trailing wire code (`1`=FOK, `2`=IOC, `3`=RETURN; `0` means auto).

### `OrderTypeTime`

MT5 `ENUM_ORDER_TYPE_TIME`: `Gtc`, `Day`, `Specified`, `SpecifiedDay`.
- `to_mt5(self) -> i32` / `from_mt5(value: i32) -> Option<Self>`: MT5 enum conversion (`0`=GTC, `1`=DAY, `2`=SPECIFIED, `3`=SPECIFIED_DAY).
- `wire_code(self) -> u8` / `from_wire_code(code: u8) -> Option<Self>`: Optional trailing wire code (`1`=GTC, `2`=DAY, `3`=SPECIFIED, `4`=SPECIFIED_DAY; `0` means auto).

### `TradeAction`

MT5 `ENUM_TRADE_REQUEST_ACTIONS`: `Deal`, `CloseBy`.
- `wire_code(self) -> u8` / `from_wire_code(code: u8) -> Option<Self>`: Optional trailing wire code (`0`=DEAL, `1`=CLOSE_BY; `0` means DEAL).

### `TradeStatus`

Granular classification: Filled, Placed, PartiallyFilled, Rejected.

### `TradeResult`

Returned from order operations:
```rust
pub struct TradeResult {
    pub retcode: u32,          // MT5 return code (10009 = TRADE_RETCODE_DONE)
    pub deal: u64,             // Deal ticket
    pub order: u64,            // Order ticket
    pub position: u64,         // Position ticket
    pub volume: f64,           // Executed volume
    pub price: f64,            // Execution price
    pub bid: f64,              // Bid price at execution time
    pub ask: f64,              // Ask price at execution time
    pub comment: String,       // Execution comment from broker
    pub request_id: u64,       // Request ID echoed from trade request
    pub retcode_external: u32, // External return code from broker/server
}
```

- `status(&self) -> TradeStatus`: High-level classification.
- `is_success(&self) -> bool`: True if Filled, Placed, or PartiallyFilled.
- `is_filled(&self) -> bool`: True if executed in full as immediate deal.
- `is_placed(&self) -> bool`: True if placed as working pending order.
- `is_partially_filled(&self) -> bool`: True if partially filled.
- `is_deal(&self) -> bool`: True if a deal was executed (`deal > 0`).
- `is_working_order(&self) -> bool`: True if placed without immediate execution.
- `has_position(&self) -> bool`: True if valid non-zero position ticket.
- `description(&self) -> &'static str`: Human-readable explanation of retcode.

### `Position`

```rust
use mt5_bridge::OrderType;
pub struct Position {
    pub ticket: u64,
    pub time: i64,
    pub position_type: OrderType,
    pub magic: u64,
    pub volume: f64,
    pub price_open: f64,
    pub stop_loss: f64,
    pub take_profit: f64,
    pub price_current: f64,
    pub profit: f64,
    pub swap: f64,
    pub symbol: String,
    pub comment: String,
    pub identifier: u64,
    pub reason: i32,
    pub time_msc: i64,
    pub time_update: i64,
    pub time_update_msc: i64,
}
```

- `is_buy(&self) -> bool`, `is_sell(&self) -> bool`, `matches_magic(&self, magic: u64) -> bool`.

### `WorkingOrder`

```rust
use mt5_bridge::OrderType;
pub struct WorkingOrder {
    pub ticket: u64,
    pub time_setup: i64,
    pub time_setup_msc: i64,
    pub time_done: i64,
    pub time_done_msc: i64,
    pub time_expiration: i64,
    pub order_type: OrderType,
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
    pub stop_loss: f64,
    pub take_profit: f64,
    pub price_current: f64,
    pub price_stoplimit: f64,
    pub symbol: String,
    pub comment: String,
    pub external_id: String,
}
```

### `HistoryOrder`

Historical order (filled, canceled, expired, or rejected) from MT5 trade history. Inspect `state` (`ENUM_ORDER_STATE`) for the terminal outcome. Shares the 244-byte `Mt5Order` wire layout:

```rust
use mt5_bridge::OrderType;
pub struct HistoryOrder {
    pub ticket: u64,
    pub time_setup: i64,
    pub time_setup_msc: i64,
    pub time_done: i64,
    pub time_done_msc: i64,
    pub time_expiration: i64,
    pub order_type: OrderType,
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
    pub stop_loss: f64,
    pub take_profit: f64,
    pub price_current: f64,
    pub price_stoplimit: f64,
    pub symbol: String,
    pub comment: String,
    pub external_id: String,
}
```

### `Deal`

Completed trade execution from MT5 trade history:
```rust
use mt5_bridge::{DealEntry, OrderType};
pub struct Deal {
    pub ticket: u64, pub order: u64, pub position_id: u64, pub time: i64,
    pub time_msc: i64, pub direction: OrderType, pub entry: DealEntry, pub magic: u64,
    pub volume: f64, pub price: f64, pub commission: f64, pub swap: f64,
    pub profit: f64, pub fee: f64, pub reason: i32, pub symbol: String,
    pub comment: String, pub external_id: String,
}
```

`DealEntry` is one of `In`, `Out`, `InOut`, `OutBy`, or `Other`.

- `DealEntry::is_entry(self) -> bool`: True for `In` and `InOut` (position opening/adding).
- `DealEntry::is_exit(self) -> bool`: True for `Out`, `OutBy`, and other closing entries.

---

## `OrderManager` & Reconciliation Engine

`OrderManager` wraps `Mt5Client` with production-grade execution and recovery guarantees:

- **Order Idempotency**: Maps `client_order_id` to deterministic wire tokens; short-circuits duplicates. A canonical request fingerprint covering every execution-relevant field is compared on replay — reusing an ID with changed risk parameters (stop loss, take profit, deviation, etc.) is rejected with `ClientOrderIdConflict`.
- **Durable Write-Ahead Journaling**: `OrderStore` trait (`JsonFileStore` for JSON, `WalOrderStore` for the binary WAL) persists intents to disk before wire transmission. `JsonFileStore` supports `record_intent`, `record_update`, and `prune` through atomic snapshot rewrites and propagates backup-copy failures; `OrderStore` default write methods return `UnsupportedFeature` instead of silently discarding records. `WalOrderStore` validates per-frame CRC32 checksums, repairs torn tails, and compacts via atomic snapshots that record a WAL sequence watermark and persisted trade-management rules; replay skips WAL frames already captured in the snapshot, retaining orders, position states, lifecycle operations, and trade rules across crashes without duplicate replay. Close and modify operations (`close_position`, `close_position_volume`, `modify_order`) journal an `OperationRecord` before transmission; `recover_operations()` reconciles journaled operations against broker state on restart.
- **Health Diagnostics**: `health::doctor` reports the supplied client's actual transport state, warns when bridge stats report drops or a non-zero `last_error`, and verifies WAL files read-only through `WalOrderStore::verify_file` so torn tails are reported without being truncated. `health::check_wal` never creates, migrates, or modifies the WAL.
- **Retry Policy**: `RetryPolicy::run` returns `Mt5Error::ConfigError` without invoking the operation when `max_attempts` is 0; backoff jitter mixes the clock with a per-call sequence counter.
- **Close Lifecycle**: Close results are classified via `CloseOutcome` — full close → `Closed`, partial close → `PartiallyClosed` with tracked `remaining_volume`, pending-order cancellation → `Cancelled`. `Cancelled` is never used for position closes.
- **Uncertain Execution Handling**: Disconnects after submission map to `OrderState::Unknown`, not blind retries.
- **Broker Reconciliation**: Syncs in-memory orders with live MT5 positions, working orders, deal history.
- **Multi-Pass Grace Period**: `SafetyPolicy` requires multiple absent passes over time (default: 3 passes / 30s) before `Unknown` → `Rejected`.
- **Full Attribute Verification**: Compares symbol, direction, volume, SL, TP; flags discrepancies as `OrderState::Mismatched`.
- **Submission Gates**: `UnknownBlockScope` prevents cascading duplicate exposure.
- **Traceable Retries**: `retry_order()` requires original order to be definitively `Rejected` or `Cancelled`.
- **Multi-Threaded**: `SharedOrderManager` provides atomic locking across check-journal-transmit-record cycle.

See [Trading](../guides/placing-orders.md) for usage examples.

---

## Error Handling

All client methods return `Result<T, Mt5Error>`.

For a complete listing of `Mt5Error` variants organized by retry-safety (safe to retry / reconcile first / do not retry), see [Errors & Return Codes](errors-and-retcodes.md).

### Return Code Translator

```rust
use mt5_bridge::mt5_retcode_description;

let msg = mt5_retcode_description(10016);
// "TRADE_RETCODE_INVALID_STOPS: Invalid stops (SL/TP) in the request"
```
