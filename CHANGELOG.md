# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.10.0] - 2026-12-29

### Added

- **Portfolio analytics:** New `PortfolioAnalytics` Rust API and Python `Client.portfolio_analytics(from, to, ...)` method computing exposure by symbol, daily P&L (realized + unrealized), drawdown from the deal-history equity curve, realized/unrealized/total P&L split, and win rate from open positions and completed deals including balance operations (deposits, withdrawals, commissions, swaps, fees). Rust types: `PortfolioAnalytics`, `PortfolioAnalyticsReport`, `SymbolExposure`, `DailyPnL`, `Drawdown`, `WinRate`. Python types: `SymbolExposure`, `DailyPnL`, `Drawdown`, `WinRate`, `PortfolioAnalyticsReport`. Daily P&L uses both realized and unrealized P&L consistent with total-equity-loss risk semantics.

### Security

- **Pipe secret handoff and secret loading:** The EA no longer writes the pipe secret into MT5 terminal-global variable names. The optional command-pipe service receives `InpPipeSecret` automatically from the EA over the owner-protected named pipe `<InpPipeName>_secret` (same SDDL as the main pipe); no service INI secret is required and `InpPipeSecret` is rejected in `mt5_bridge_service.ini`. The service retries if it starts before the EA. EA/service startup deletes leftover legacy `MT5_BRIDGE_PIPE_SECRET_*` variables. EA and service reject an empty required secret and warn when the secret is empty (authentication opted out) or shorter than 32 characters without printing the value. The Rust/Python client resolves an explicit secret first, then `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE` (single-token file, trimmed), and warns on empty/weak secrets without echoing them. Rotate any secret previously passed through terminal global variables because it was persisted in `gvariables.dat` and truncated by the 63-character variable-name limit.

### Fixed

- **Python async runtime shutdown, retry deduplication, and crash recovery:** Python async wrappers now hold the Tokio runtime through a `SafeRuntime` that calls `Runtime::shutdown_background()` on final drop, so deallocating a pyclass while holding the GIL no longer blocks waiting for blocking-pool tasks (including tasks that need the GIL to schedule callbacks). `OrderManager::retry_order` now refuses to derive another retry when an existing `<client_order_id>-rN` attempt is not `Rejected`/`Cancelled`, preventing repeated retries from placing duplicate exposure, and numbers attempts from the highest existing suffix rather than the count. Restart recovery now attaches the store before `recover_operations`, marks interrupted close/modify operations and their target orders `Unknown` (persisting both the operation status and order state and degrading the lifecycle) instead of marking them `Failed` as reconciled, and resolves recovered close operations against live broker positions/deals so a completed close becomes `Closed`.
- **Telemetry wiring, latency reporting, and M4 timeframe naming:** With the `metrics` feature enabled, `mt5_bridge_requests_total` now increments for every successfully written request frame (including async order writes and the handshake), `mt5_bridge_drops_total` increments for drops in the transport lanes and client raw/callback queues, and `mt5_bridge_queue_depth` is refreshed from `stats()`. `mt5_bridge_request_latency_us` now records every completed request/response round trip instead of only `ping()`, `BridgeStats`/`PyBridgeStats` latency percentiles reflect that histogram, and the CLI `stats` command prints `latency_p50_us`, `latency_p95_us`, and `latency_p99_us`. Python `BarEvent.timeframe` now formats MT5 timeframe `4` as `M4` instead of `TF(4)`. Protocol comments and example banners now state protocol v11, and `docs/reference/configuration.md` documents all cargo features including `json-journal` and `latency-trace`.
- **Retry zero-attempt handling, explicit journal persistence, and read-only health checks:** `RetryPolicy::run` now performs no attempts and returns `Mt5Error::ConfigError` when `max_attempts` is 0, and jitter mixes a per-call sequence counter with the clock so sequential retries cannot share a deterministic delay. `OrderStore` default write methods now return `Mt5Error::UnsupportedFeature` instead of silently discarding records; `JsonFileStore` implements `record_intent`, `record_update`, and `prune` via atomic snapshots and propagates `.bak` copy failures. `health::check_wal` verifies WAL files read-only with `WalOrderStore::verify_file` without truncating torn tails, `doctor` checks the client's actual `is_alive()` state instead of assuming a supplied client is connected, and `check_stats` warns when drops or `last_error` are non-zero.
- **Kill-switch drawdown input units and validation:** Renamed the EA/service drawdown input from `InpKillSwitchMaxDrawdownPct` to `InpKillSwitchMaxDrawdownFraction` so its name and comment match its fraction semantics (`0.05` = 5%). Initialization now rejects values outside `0..1` with a clear error instead of accepting out-of-range thresholds; update presets and `mt5_bridge_service.ini` keys to the new name.
- **Python package documentation URL:** The `mt5-bridge-py` package metadata now links to `docs/reference/python-api.md` instead of the removed `docs/python-api.md` path.
- **`InpConvertToUTC` for calendar and symbol tick timestamps:** Calendar event timestamps and one-shot `symbol_tick()` snapshots now apply broker-server-to-UTC normalization only when `InpConvertToUTC` is enabled. With the setting disabled they return raw broker server timestamps instead of shifted values; with it enabled both use the shared server-offset conversion helper.
- **Transport write timeouts, book snapshot bounds, and protocol version handshake:** `PipeConnection::send_request_nowait` now bounds both writer-lock acquisition and pipe writes by `order_timeout` instead of waiting indefinitely; a stalled write kills the connection and `order_send_async` reports `UnknownExecutionState` with the order identity so callers reconcile before retrying. `book_get` validates the wire level count against the remaining payload bytes before allocation, rejecting impossible counts without large allocations. The `CMD_INIT` response carries and validates the negotiated protocol version alongside the capability bitmask, and mismatched or missing versions fail the handshake.
- **History recovery stop-loss/take-profit snapping:** When the EA recovers an idempotent execution from terminal order history after its in-memory cache is lost, incoming raw SL/TP values are now snapped to the symbol tick grid with the same protective rounding direction used for order submission before comparison against broker-stored stops. Active pending orders use the same match rules, and the request fingerprint remains based on the raw request values.
- **Async order validation and structured rejection events:** `Mt5Client::order_send_async` now validates requests locally with `OrderRequest::validate()` before transmitting. EA-side async rejections (preflight validation, kill-switch/risk checks, duplicate or full in-flight table, immediate `OrderSendAsync` failure, and terminal `TRADE_TRANSACTION_REQUEST` rejections) emit a structured `EVENT_TRADE` (`WTX_REQUEST`) carrying the pipe `request_id` in the event header and the MT5 `retcode` in the 176-byte payload, and `TrackedOrder`/`OrderManager` transition rejected orders to `OrderState::Rejected` (`OrderEvent::Rejected`) instead of timing out or marking them accepted.

- **Async order in-flight reservation:** The EA now checks `client_order_id` uniqueness and bounded in-flight capacity and reserves a slot before calling `OrderSendAsync`. Slots are keyed by request ID and correlated through `TRADE_TRANSACTION_REQUEST` instead of storing the `OrderSendAsync` boolean result as an order ticket. Reservations are rolled back only on definitive immediate rejection; accepted or uncertain outcomes remain tracked.
- **Async in-flight lifecycle tracking:** The EA tracks in-flight reservations independently of trade-event subscriptions and releases them only once a terminal outcome is confirmed (rejection, cancellation, expiry, or full fill). `ORDER_ADD`, partial `DEAL_ADD` fills, and `ORDER_DELETE` events without a confirmed terminal state no longer clear active reservations, preventing premature `client_order_id` reuse and table exhaustion.
- **Kill-switch auto-trip reachability:** Kill-switch daily-loss and drawdown thresholds are now evaluated on timer ticks and before order submission while orders are allowed (`Disabled`), transitioning to `Tripped` on breach instead of requiring the already-blocking `Enabled` state. Manual blocking (`Enabled`) and auto-trip blocking (`Tripped`) remain distinct states, both reject outgoing orders until explicitly cleared, and `Disable` returns either to the order-allowed state.
- **Kill-switch daily baseline rollover and persistence:** The kill-switch day-start equity baseline is now keyed by the server trading date and persisted in terminal-global variables scoped by pipe name and account login. Same-day EA/service restarts reuse the persisted baseline for daily-loss and drawdown calculations, server trading-day rollover resets it to current equity, and missing or malformed persisted pairs reinitialize safely.
- **Order modify stop-loss requirement:** When `InpRequireStopLoss` is enabled (default true), modify requests that clear the stop loss (`WIRE_LEVEL_CLEAR`) on both positions and pending orders are rejected with retcode `10016` (`TRADE_RETCODE_INVALID_STOPS`). TP clearing is unaffected. Clearing SL remains allowed when `InpRequireStopLoss` is disabled.
- **Chunked history downloads (`copy_rates_chunked`):** The effective chunk size is capped at 1,000 bars (matching the EA's `BAR_LIST_CAPACITY`) and oversized windows are bisected before fetching, so healthy ranges larger than 1,000 bars download completely with no false missing ranges. Each page is fetched exactly once, and EA status `-2` (frame too large) responses are bisected and retried instead of being reported as missing.
- **Python async stream iteration:** Async subscriptions (`AsyncTickSubscription`, `AsyncBookSubscription`, `AsyncTradeSubscription`) and polling streams (`AsyncTickStream`, `AsyncBarStream`) now implement genuine asynchronous `__anext__` coroutines that raise `StopAsyncIteration` on stream end instead of blocking the GIL with `rt.block_on()` and returning `None`. Sync getters (`dropped_ticks`, `gaps`, `last_seq`, `lagged`, `dropped`, `reordered`, `try_recv`) on `Async*` types release the GIL via `py.detach()` instead of holding it during blocking Tokio runtime calls.

- **Audit log atomic append:** `AuditLog::append` now holds the chain-tip lock across the full read-tip → compute-hash → file-write → update-tip cycle and calls `File::sync_data()` before releasing the lock, so concurrent appends cannot interleave and corrupt the SHA-256 hash chain. `AuditLog::verify()` remains valid under concurrent writers.

- **WAL verification and append recovery:** `WalOrderStore::verify()` rejects WAL files with invalid magic or unsupported version (`version > WAL_VERSION`) in `validated_wal_end()`. A failed `append_entry` now truncates to `pre_write_offset` and seeks the file cursor back, so the next append cannot create a zero-filled hole. Snapshot envelope decoding validates the format string and version and bounds string/vector allocations against remaining payload to prevent out-of-memory from untrusted lengths.
- **Read-only `wal verify` CLI:** The `wal verify` command now verifies through the read-only `WalOrderStore::verify_file()` entry point — it never creates, truncates, migrates, or writes to the WAL — and exits non-zero with a diagnostic when the WAL is invalid (missing file, corrupt magic/version, or torn tail). Valid WALs report the byte count and exit zero.
- **MQL5 `HandleStats` payload aligned to `Mt5Stats`:** `CMD_STATS` now packs the full 64-byte `Mt5Stats` wire layout (uptime, request totals, tick/trade/book/bar drops, tick/trade queue depths, last error, protocol version) in `src/ffi.rs::Mt5Stats` field order instead of a 20-byte prefix. Client `stats()` remains client-side local and is documented as such; it is not queried from the EA via `CMD_STATS`.

- **Trade-manager rule persistence, journaling, and SL monotonicity:** Removed trade-management rules are now deleted durably (`OrderStore::delete_trade_rule`) instead of being re-persisted, so they stay removed after restart. Rule-driven break-even/trailing modifications are routed through `OrderManager::modify_order` so each SL change is journaled as a durable `ModifySl` operation before reaching the backend. Break-even and trailing stop-losses only move in the favorable direction (up for buys, down for sells); a stop-loss never moves backwards. Trailing with a missing or zero distance is skipped rather than defaulting to trailing at the current price.

- **PositionBook reconciliation and reversal deal handling:** `DEAL_ENTRY_INOUT` (reversal) now closes the existing position fully and opens a new reversed position with correct volume and entry price; `DEAL_ENTRY_OUT_BY` (closed by opposite position) is handled explicitly as an exit. Magic filter no longer passes `deal_magic == 0` when a strategy magic is configured. Direction is validated on `In` adds to existing positions. Missing positions are closed (not left in `Unknown`) when absent from a broker snapshot. `TrackedOrder` treats `InOut`/`OutBy` as exit deals, not entry fills.

- **Gateway risk serialization, reconciler lifecycle, and subscription backpressure:** Pre-trade risk evaluation is serialized with order submission via a `risk_submission_lock` held across the risk check and `OrderManager::submit_order` in `P1Command::SubmitOrder`, so concurrent submissions cannot exceed configured risk limits (`max_open_positions`, `max_total_volume`, per-symbol volume, rate limits). The background reconciler is spawned only after successful symbol sync and initial reconciliation, so a failed sync leaves no leaked reconciler task. `Mt5GatewayHandle` subscription methods (`register_tick_subscription`, `unregister_tick_subscription`, `register_trade_subscription`, `unregister_trade_subscription`, `register_book_subscription`, `unregister_book_subscription`, `register_bars_subscription`, `unregister_bars_subscription`) now return `Result<(), Mt5Error>` instead of silently dropping `try_send` failures; channel-full or closed-channel errors surface as `Mt5Error::ChannelDisconnected`.
- **Historical tick fetching (`copy_ticks_from` / `copy_ticks_range`):** `HandleCopyTicksFrom` now calls `CopyTicksRange(sym, ticks, flags, from_msc, 0)` server-side (converting UTC `date_from` via `GetServerUtcOffset`) instead of requesting all history from `0` and filtering client-side, and truncates to `count` honoring the requested count; the Wine ~64KB named-pipe frame limit now applies to `send_ticks` (what is sent) rather than `filled` (what is available), returning status `-2` so the client bisects. `HandleCopyTicksRange` primes the terminal's local tick cache from the broker server when `filled <= 0`, then retries. Client-side `copy_ticks_range` bisection halves now share the `mid` boundary (halves previously started at `mid + 1`, dropping every tick between `mid.001` and `mid.999`), right-half chunks skip the boundary instant already returned by the left half, and the post-fetch `dedup()` safety net was removed so distinct ticks sharing a millisecond are preserved. Verified duplicate-free and chronological against the official MetaTrader5 Python package.

## [Unreleased]

### Added
- (none yet)

### Changed
- (none yet)

### Fixed
- (none yet)

## [0.9.0] - 2026-12-24

### Added

- **Asynchronous order submission (`order_send_async`):** New `Mt5Client::order_send_async` / `AsyncMt5Client::order_send_async` and Python `Client.order_send_async` / `AsyncClient.order_send_async` submit [`CMD_ORDER_SEND`] with the `PIPE_FLAG_ORDER_ASYNC` (bit 0) header flag and return the pipe `request_id` immediately, without awaiting the broker fill. The EA submits via MQL5 `OrderSendAsync`, so the EA thread is not blocked while the broker processes the request; the outcome is reported through the trade-event stream (`TRADE_TRANSACTION_REQUEST` / `TRADE_TRANSACTION_DEAL_ADD` / `TRADE_TRANSACTION_ORDER_ADD`) and correlated out of band by `Mt5TradeResult.request_id` or `client_order_id`. A bounded in-flight table (`ORDER_INFLIGHT_CAPACITY = 128`, keyed by MT5 order ticket) records the client order id as busy at send time to prevent duplicates, rejects definitely when full, and clears entries once the terminal reaches a terminal state; a missing result times out into `UnknownExecutionState` and the caller reconciles broker state before retrying. Batch stays synchronous. No protocol version bump (`PROTOCOL_VERSION = 10`), pipe frame formats unchanged.

- **Protocol compatibility regression coverage:** Golden binary fixtures (`tests/fixtures/protocol/`) shared by Rust tests covering byte-exact handshake (`CMD_INIT` request/response with capability bitmask), `CMD_PING`, `CMD_ORDER_SEND` with all optional trailing fields, and packed structs (`PacketHdr`, `Mt5TradeResult`, `Mt5Order`, `Mt5Deal`, `Mt5Position`, `Mt5Tick`, `Mt5Rate`, `Mt5OrderCheckResult`, `Mt5BookLevel`, `Mt5Stats`). Explicit little-endian encoding assertions and packed size/alignment checks for every wire type. Handshake compatibility tests: current protocol version accepted, older/mismatched versions rejected. Frame fuzzing tests for malformed, truncated, oversized, and inconsistent frames (header decode round-trip, truncated header rejection, oversized length rejection without allocation, inconsistent length-vs-payload rejection, zero-length frames, trailing bytes after payload). Cross-language command table extended for command IDs 39–42 (`CMD_ORDER_SEND_BATCH`, `CMD_BOOK_GET`, `CMD_KILL_SWITCH`, `CMD_ORDER_CLOSE_BY`) with EA dispatch assertions.

- **WAL compaction crash-injection tests:** Process-level tests terminate a subprocess at each compaction boundary (before snapshot write, after temporary snapshot sync, after snapshot rename, before WAL truncation, and after truncation) for automatic compaction, pruning, and full snapshot saves, then verify recovery preserves orders, position states, operations, and trade rules without loss or duplication.
- **Pre-trade margin calculation (`order_calc_margin`):** New `CMD_ORDER_CALC_MARGIN` (37) command wrapping MT5 `OrderCalcMargin`, with EA handler `HandleOrderCalcMargin`, Rust `Mt5Client::order_calc_margin`/`AsyncMt5Client::order_calc_margin`, and Python `Client.order_calc_margin`/`AsyncClient.order_calc_margin`. Accepts market action ("buy"/"sell") and rejects non-market order types. Wire request `[u8 side][str symbol][f64 volume][f64 price]`; success response `[f64 margin]` with status `1`. Adds `TradeSide` (`Buy=0`, `Sell=1`) and `Mt5Error::OrderCalcMarginFailed`.
- **Pre-trade check (`order_check`):** New `CMD_ORDER_CHECK` (36) command wrapping MT5 `OrderCheck`, with EA handler `HandleOrderCheck`, Rust `Mt5Client::order_check`/`AsyncMt5Client::order_check`, and Python `Client.order_check`/`AsyncClient.order_check`. Accepts market action ("buy"/"sell") and rejects non-market order types. Wire request `[u8 side][str symbol][f64 volume][f64 price]`; success response is an 84-byte `Mt5OrderCheckResult` with status `1`. Adds `OrderCheckResult` and `Mt5Error::OrderCheckFailed`.
- **Full `order_send` request fields:** `OrderRequest` and `CMD_ORDER_SEND` now carry optional `stop_limit` (stop-limit trigger price), `type_time` (`GTC`, `DAY`, `SPECIFIED`, `SPECIFIED_DAY`), `position`, and `position_by` fields alongside `type_filling`. The wire payload appends `[u8 type_filling][f64 stop_limit][u8 type_time][u64 position][u64 position_by]` after `magic`; older clients may omit any trailing suffix and absent fields keep their defaults. The EA forwards all fields to `MqlTradeRequest`, validates filling/time wire codes, snaps and aligns `stop_limit` to the symbol tick grid, and `OrderRequest::validate_with_symbol` checks `stop_limit` tick alignment. Python `Client.order_send`, `AsyncClient.order_send`, `OrderManager.submit_order`/`retry_order`, `ReconnectingClient.submit_order`, `DryRunBackend.order_send`, and `ReplayBackend.order_send` accept `stop_limit`, `type_time`, `position`, and `position_by`; Python adds `OrderTypeTime` plus `ORDER_TIME_GTC/DAY/SPECIFIED/SPECIFIED_DAY` constants. No protocol version bump (`PROTOCOL_VERSION = 10`).
- **Caller-selectable filling policy (`type_filling`):** `order_send` now accepts an optional caller-selected filling policy (`FOK`, `IOC`, `RETURN`) that overrides the EA's symbol-default `GetSymbolFillingMode`. `OrderRequest::type_filling` (`Option<FillingMode>`) is wired as an optional trailing `u8` byte (`0`=auto, `1`=FOK, `2`=IOC, `3`=RETURN) on `CMD_ORDER_SEND`; old clients omit it and the EA keeps auto-selecting. Python `Client.order_send`, `AsyncClient.order_send`, `OrderManager.submit_order`/`retry_order`, `DryRunBackend.order_send`, and `ReplayBackend.order_send` all gain a `type_filling` parameter; Python constants `FILLING_MODE_FOK/IOC/RETURN` added. No wire protocol changes (`PROTOCOL_VERSION = 10`).
- **Runtime kill switch (`kill_switch_status`/`kill_switch_set`):** New `CMD_KILL_SWITCH` (41) command for runtime kill switch control and status. Request: `[u8 action][optional str reason]` (action `0`=Query, `1`=Disable, `2`=Enable, `3`=Trip); response: `[u8 state][u64 orders_blocked][str reason]` with status `1` (state `0`=Disabled, `1`=Enabled, `2`=Tripped). EA `KillSwitch.mqh` initializes state from `InpEnableKillSwitch`, tracks an `orders_blocked` counter, and `Orders_Send.mqh` blocks order sends when the kill switch is active (`Enabled` or `Tripped`), incrementing the counter. The EA advertises `CAP_KILL_SWITCH` (`1 << 4`) in the `CMD_INIT` capability handshake; the Rust client verifies it during handshake. Rust `Mt5Client::kill_switch_status`/`kill_switch_set` and `AsyncMt5Client` wrappers, `TradingBackend` trait methods, `KillSwitchState`/`KillSwitchStatus` types, `Mt5Error::KillSwitchRejected`, Python `Client.kill_switch_status`/`kill_switch_set`/`AsyncClient` wrappers, `KillSwitchState` IntEnum plus `KILL_SWITCH_STATE_DISABLED/ENABLED/TRIPPED` constants, and `PyKillSwitchStatus` type added. No protocol version bump (`PROTOCOL_VERSION = 10`).
- **Python `mt5_bridge_py.compat` compatibility module:** New pure-Python `compat` module mirroring the official MetaQuotes `MetaTrader5` package API (namedtuple returns, dict-based `order_send`/`order_check`, NumPy variants, `TRADE_ACTION_*` constants). Exposes `initialize`/`shutdown`, `symbol_info`/`symbols_get`/`symbol_select`, `copy_rates_from_pos`/`from`/`range`/`copy_rates`/`copy_ticks_from`/`copy_ticks_range`, `positions_get`/`positions_total`, `orders_get`/`orders_total`, `history_deals_get`/`history_orders_get`, `order_send(dict)`/`order_check(dict)`, `order_calc_margin`, `order_calc_profit` (param `open_price`), `account_info`, `terminal_info`, `version`, `last_error`, `copy_rates_chunked`, `copy_rates_np`/`copy_rates_from_pos_np`, plus `TRADE_ACTION_*` constants. Accepts an optional pre-connected `client` (e.g. from `mt5_bridge_py.testing.connect_fake()`) for offline/fake-pipe testing. Stubs (`compat.pyi`) and `__init__.py`/`__init__.pyi` exports added; 14 fake-pipe tests; stubtest clean (5 modules). No wire protocol changes (`PROTOCOL_VERSION = 10`).
- **Position sizing (`calculate_lot_size`):** New `Mt5Client::calculate_lot_size`/`AsyncMt5Client::calculate_lot_size` and Python `Client.calculate_lot_size`/`AsyncClient.calculate_lot_size`/`PySymbolInfo.calculate_lot_size`/`compat.calculate_lot_size` for client-side position sizing. Risks `risk_percent` of `balance` against a stop `stop_distance` price units away using the symbol's `point_value`, `tick_value`, `lot_step`, `volume_min`, and `volume_max`. Result is `floor_lot`-rounded so the lot never exceeds the intended dollar risk and is clamped to `[volume_min, volume_max]`; returns `0.0` for invalid inputs. Fetches `SymbolInfo` via the symbol info query only — no trade wire command is sent. `TradingBackend` trait method added with `UnsupportedFeature` default for non-terminal backends. No wire protocol changes (`PROTOCOL_VERSION = 10`).
- **Close-By (`TRADE_ACTION_CLOSE_BY` / `position_by`):** `OrderRequest` gains a `trade_action: Option<TradeAction>` field and `.trade_action()` builder method, wired as an optional trailing `u8` byte (`0`=DEAL default, `1`=CLOSE_BY) on `CMD_ORDER_SEND` after `position_by`. `CloseBy` requires both `position` and `position_by` to be set (>0), enforced by `OrderRequest::validate`. The MQL5 EA reads the `trade_action` wire byte, maps it to `TRADE_ACTION_CLOSE_BY` (action `10`) with `ORDER_TYPE_BUY`/`ORDER_TYPE_SELL`, skips stops-level/SL checks for Close-By, and forwards `position`/`position_by` to `MqlTradeRequest`. Python `Client.order_send`, `AsyncClient.order_send`, `OrderManager.submit_order`/`retry_order`, `SessionGateway.submit_order`, `DryRunBackend.order_send`, and `ReplayBackend.order_send` accept a `trade_action` parameter (enum, int code, or case-insensitive string `"deal"`/`"close_by"`); Python adds `TradeAction` enum plus `TRADE_ACTION_DEAL` (`1`) / `TRADE_ACTION_CLOSE_BY` (`6`) constants. `canonical_fingerprint` includes `trade_action`. No protocol version bump (`PROTOCOL_VERSION = 10`).
- **Batch order submission (`order_send_batch`):** New `CMD_ORDER_SEND_BATCH` (39) command (capped at 64 entries per batch) submits multiple `OrderRequest` payloads in a single named-pipe frame and returns positional `TradeResult` entries. Wire request `[u32 count]([u16 entry_len][CMD_ORDER_SEND payload])×count`; response `[u32 count]([u16 result_len][104-byte Mt5TradeResult or empty on preflight rejection])×count` with status `1`. Advertised via `CAP_BATCH` (`1 << 2`) in the `CMD_INIT` capability bitmask; when absent, `Mt5Client::order_send_batch` falls back to sequential `order_send` calls. Added `Mt5Client::order_send_batch`, `AsyncMt5Client::order_send_batch`, `TradingBackend::order_send_batch`, `FakeEaServer` batch support, EA `HandleOrderSendBatch`, and Python `Client.order_send_batch`/`AsyncClient.order_send_batch` accepting a list of order dicts.
- **Full-field canonical fingerprint for idempotency:** `OrderManager::check_idempotency_and_magic()` now rejects reuse of a `client_order_id` when the canonical request fingerprint differs. The fingerprint (`OrderRequest::canonical_fingerprint()`) covers every execution-relevant field — symbol, order type, volume, price, SL, TP, stop_limit, comment, deviation, expiration, magic, filling mode, type_time, position, position_by, and trade_action — so changing stop loss, take profit, deviation, or any other execution parameter under the same ID is refused with `ClientOrderIdConflict` instead of silently returning the earlier execution. `TrackedOrder` persists the fingerprint, and the MQL5 EA (`BuildOrderFingerprint` in `Orders_Cache.mqh`, `FindHistoricalExecution` validating SL/TP) mirrors the same canonical form for cache and history-based replay. Advertised via `CAP_EXTENDED_IDEMPOTENCY` (`1 << 7`).
- **Idempotency retention guarantees:** `SafetyPolicy` gains `idempotency_retention_seconds` (default 86400s / 24 h) and `max_tracked_orders` (default 512). `OrderManager::enforce_retention()` prunes terminal orders past the retention window, then oldest terminal orders when over capacity — non-terminal orders are never pruned. Retention is enforced automatically at the start of every `submit_order` call, bounding the idempotency key space so memory and durable storage do not grow without limit. After pruning, a retry with the same `client_order_id` is treated as a new request, not a replay. Matches the EA-side order cache capacity and cutoff.
- **Partial close lifecycle and remaining-volume accounting:** Close results are classified explicitly via `CloseOutcome` (full close vs partial close vs pending-cancel), distinguishing fully closed positions from partially closed ones with remaining volume. `Cancelled` is reserved for pending-order cancellation only, never for position closes. The `DONE_PARTIAL` edge case is handled: remaining volume of 0 transitions to `Closed`, remaining greater than 0 transitions to `PartiallyClosed`. Tracked remaining volume is updated from broker-confirmed execution.
- **Durable operation intent tracking for close/modify operations:** `OperationKind` extended with `Send`, `Close`, `PartialClose`, `ModifySl`, `ModifyTp`, `CancelPending`, `CloseBy`; `OperationRecord` extended with `request_fingerprint`, `before_state`, `intended_after_state`, `reconciled`. Write-ahead intent recording wired into `close_position`, `close_position_volume`, and `modify_order` before the backend call. Added `recover_operations()` for restart reconciliation against broker-side orders, deals, and positions. WAL serialization format updated for operation records.

### Changed

### Fixed

- **Python async cancellation, callback, and shutdown behavior:** Defined cancellation and interpreter-shutdown semantics for async operations so cancelling an await is never treated as cancelling the broker request. Added `ReconnectingClient.get_order()` and `ReconnectingClient.export_orders()` to inspect locally tracked orders after a cancelled gateway await, isolated event callbacks so exceptions and reentrant callback registration do not stop the event pump, fixed `AsyncClient.events()` to work as an async iterator, and added deterministic tests covering trading-request cancellation, interpreter shutdown with outstanding operations, concurrent shared `OrderManager` use, callback exceptions, and reconnect with active subscriptions.
- **WAL snapshot crash consistency:** Snapshots now record the highest WAL sequence they include, and WAL replay skips frames already reflected in the snapshot so stale records cannot resurrect after a crash between snapshot rename and WAL truncation. Snapshots also persist trade-management rules so compaction and full saves retain them across restart.

## [0.8.0] - 2026-12-19

### Added

- **Wide symbol info (protocol v9):** `symbol_info()`, `symbols_page()`, `SymbolInfo`, and `PySymbolInfo` now expose all 96 official MetaTrader 5 `symbol_info()` fields (trading modes, stops/freeze levels, volume limits, swaps, margins, sessions, quotes, descriptive strings, and more). `CMD_SYM_INFO` returns a 569-byte packed `Mt5SymInfo` numeric prefix followed by 12 length-prefixed UTF-8 strings (minimum payload 617 bytes); `CMD_SYMBOLS_GET` entries use `[u32 payload_len][wide symbol payload]` framing.
- **Wide working order info (protocol v9):** `pending_orders()` / `WorkingOrder` / `PyWorkingOrder` now expose all 24 official MT5 order fields, adding setup/completion timestamps in milliseconds, expiration, `type_time`, `type_filling`, `state`, `position_id`, `position_by_id`, `reason`, `price_stoplimit`, and `external_id`. Each `CMD_ORDERS_GET` entry is now a 244-byte packed `Mt5Order` (previously 140 bytes).
- **Wide account info (protocol v9):** `account_info()` / `AccountInfo` / `PyAccountInfo` now expose the full official MT5 account data set (login, trade mode, leverage, limit orders, margin modes, trade permissions, FIFO/currency digits, balances, credit, broker-reported `profit` and `margin_level`, margin levels, assets/liabilities, blocked commission, and `name`/`server`/`currency`/`company`). The `CMD_ACCOUNT` response is now a 151-byte packed numeric prefix followed by four length-prefixed UTF-8 strings; the minimum payload is 167 bytes.
- **Protocol consistency coverage:** Added tests verifying the EA account response pack order matches the Rust field layout, plus full account payload decode, truncation, and trailing-byte tests.
- **Expanded deal history (protocol v9):** `Mt5Deal` now includes `time_msc` (execution time in milliseconds), `fee` (deal fee), `reason` (`ENUM_DEAL_REASON`), and `external_id` (external deal reference, 32-byte fixed buffer). All deal types are returned (BUY/SELL plus balance, credit, charge, correction, bonus, commission, interest, tax, ...); the EA no longer filters out non-trade deals. Wire record size grows from 152 to 204 bytes (`CMD_DEALS_GET` on protocol v9). `PyDeal`, `Deal`, and `Mt5Deal` expose the new fields.
- **Expanded trade result (protocol v9):** `Mt5TradeResult` now includes `bid` (bid price at execution), `ask` (ask price at execution), `comment` (broker execution comment, 32-byte fixed buffer), `request_id` (echoed trade request ID), and `retcode_external` (external broker/server return code). Wire record size grows from 44 to 104 bytes (`CMD_TRADE_RESULT` / `CMD_ORDER_SEND` / `CMD_ORDER_CLOSE` / `CMD_ORDER_MODIFY` on protocol v9). `PyTradeResult`, `TradeResult`, and `Mt5TradeResult` expose the new fields.
- **Time semantics documentation:** Clarified that `ping()` returns raw broker server time (`TimeTradeServer()`), not UTC-converted; `terminal_info()` exposes `server_time_convention`, `server_utc_offset_seconds`, and `convert_to_utc` so clients can verify how history and event timestamps are interpreted. This is a documented design difference from official MT5's raw server time.
- **Depth of book snapshots:** Exposed `BookLevel`, `BookSnapshot`, and `BookStream` to Python. `BookStream` assembles pushed `BookEvent`s into a `BookSnapshot` with `imbalance(levels)` and `weighted_mid()` metrics; `BookSnapshot` carries per-side `bids`/`asks` level lists. No wire protocol changes (`PROTOCOL_VERSION = 10`).
- **Position book read-only views:** `BookPosition` now exposes `average_entry_price` (volume-weighted average entry price / weighted-average fill) and `realized_profit` (price-units x volume computed from the position's deal history via first-in first-out lot matching; `0.0` with no exit deals). No wire protocol changes (`PROTOCOL_VERSION = 10`).
- **Persistent WAL order store (Python bindings):** Exposed `WalConfig`, `WalOrderStore`, and `WalVerifyReport` to Python (requires the `wal` feature). `WalOrderStore` provides restart-safe reconciliation via append-only write-ahead logging with `fsync`'d intents, atomic snapshots, pruning, and integrity verification. Also exposed `migrate_json_to_wal` and `wal_to_json` for legacy `orders.json` migration (requires `json-journal`). No wire protocol changes (`PROTOCOL_VERSION = 10`).
- **Bounded jittered backoff retry policy (Python bindings):** Exposed `RetryPolicy` to Python. `RetryPolicy.should_retry(err)` classifies errors as retryable only for transmission failures and retcodes classified as definitively not executed; unknown execution outcomes (`ExecutionUnknown`), unresolved unknown orders, risk rejections (`RiskRejected`), and preflight rejections (`PreflightRejected`) are never retried. `RetryPolicy.backoff_delay_ms(retry_no)` returns a deterministic capped exponential backoff delay. No wire protocol changes (`PROTOCOL_VERSION = 10`).
- **Paper trading and replay backends (Python bindings):** Exposed `DryRunBackend`, `DryRunConfig`, `FillModel`, `ReplayBackend`, `ReplayInput`, and `ReplayOrder` to Python. `DryRunBackend` runs an in-memory order book with synthetic fills for paper trading without touching MT5. `ReplayBackend` replays recorded orders through the same `TradingBackend` trait for offline incident reproduction. Both expose `order_send`, `order_close_with_magic`, `order_modify_with_magic`, `positions`, `pending_orders`, `deals`, and `account`. No wire protocol changes (`PROTOCOL_VERSION = 10`).
- **Arrow / pandas export (Python bindings):** Exposed `HistoryResult.to_arrow()` and `HistoryResult.to_pandas()`, plus module-level `rates_to_arrow()` and `ticks_to_arrow()`, to convert historical rates and ticks into Apache Arrow tables and pandas DataFrames via PyArrow. Requires `pyarrow` (and `pandas` for `to_pandas()`). No wire protocol changes (`PROTOCOL_VERSION = 10`).
- **Last-tick real volume (protocol v9):** `symbol_tick()` / `SymbolInfoTick` now returns `volume_real` (the last tick's real volume) in addition to `time`, `time_msc`, `bid`, `ask`, `last`, `volume`, and `flags`. The `Mt5Tick` wire record grows from 44 to 52 bytes (`CMD_SYM_TICK` on protocol v9). `Tick`, `PyTick`, the Arrow/pandas tick converter, and the namedtuple output expose `volume_real`. No other wire protocol changes (`PROTOCOL_VERSION = 9`).

### Changed

- **Breaking (Rust):** `SymbolInfo` uses official MT5 field names (`symbol` → `name`, `tick_value` → `trade_tick_value`, `tick_size` → `trade_tick_size`, `lot_step` → `volume_step`, `min_lot` → `volume_min`, `max_lot` → `volume_max`); `spread` and `digits` are now `i32`, and all remaining official numeric and string fields are exposed.
- **Breaking (Python):** `PyWorkingOrder.order_type` now returns the full order type name (`buy_limit`, `sell_limit`, `buy_stop`, `sell_stop`) instead of collapsing pending orders to `buy`/`sell`.
- **Breaking (Python):** `PySymbolInfo` exposes all 96 official fields; legacy read/write aliases `symbol`, `tick_value`, `tick_size`, `lot_step`, `min_lot`, and `max_lot` are retained.
- **Breaking:** `PROTOCOL_VERSION` bumped from `8` to `9` across Rust and MQL5 for the widened `CMD_ACCOUNT`, `CMD_SYM_INFO`, `CMD_ORDERS_GET`, and re-framed `CMD_SYMBOLS_GET` payloads.
- **Breaking (Rust):** `AccountInfo.free_margin` renamed to `margin_free`; the derived `profit()` and `margin_level()` helper methods were replaced by broker-reported `profit` and `margin_level` fields. `AccountInfo` now implements `Default`.
- **Breaking (Python):** `PyAccountInfo.profit()` and `PyAccountInfo.margin_level()` methods were replaced by broker-reported `profit` and `margin_level` fields. `free_margin` remains a read/write alias for `margin_free`. The first six constructor arguments keep their positional order, with the remaining account fields accepted as keyword-only arguments.
- **Version bump:** Bumped crate version from `0.7.0` to `0.8.0` across `Cargo.toml`, `Cargo.lock`, `crates/mt5-bridge-py/{Cargo.toml,Cargo.lock,pyproject.toml}`, `fuzz/{Cargo.toml,Cargo.lock}`, and `docs/api-reference.md`.

### Changed

- **Magic number constants:** `EA_DEFAULT_MAGIC` (`20240101`) is now the single canonical definition for the default EA magic number across Rust source, Python bindings, and documentation; hardcoded `20240101` literals have been replaced everywhere else.
- **EA authentication state:** Replaced the bare boolean `g_authenticated` with an explicit authentication state enum across MQL5 files.
- **MQL5 file organization:** `Orders.mqh` split into send, close, modify, and cache modules; `MarketData.mqh` split into terminal, ticks, rates, account, symbols, positions, orders, history, calendar, and dispatch modules.

### Fixed

- **`copy_ticks` volume_real packing:** The tick wire record now correctly packs `volume_real` in `copy_ticks*` responses (record grows from 44 to 52 bytes).
- **EA Experts tab prints:** Added structural context to EA diagnostic prints on the Experts tab.
- **Code reference:** Updated remaining `MarketData.mqh` reference to `MarketData_Terminal.mqh`.

## [0.7.0] - 2026-12-16

### Added

- **Python API parity:** Exposed managed order submission and client order IDs, typed MT5 errors and retcode helpers, filtered queries, partial closes, symbol-cache controls, chunked history results, and synchronous/asynchronous client parity.
- **Python data and streaming APIs:** Added MT5 enums and constants, typed event and tick conversions, streaming helpers, optional NumPy structured arrays and namedtuples, and typed column-array fallbacks when NumPy is unavailable.
- Added PEP 561 type stubs and Python/Rust parity for the M4 timeframe and `copy_rates_range`.

### Changed

- Enabled the intended Rust feature set in the Python extension, including async and WAL support.

### Fixed

- Kept the Python type stubs compatible with Python 3.11.

## [0.6.0] - 2026-12-03

### Added

- **Two-layer Rust transport**: Migrated from a 3-layer architecture (Rust/Python -> C++ DLL -> MQL5 EA) to a 2-layer architecture (Rust Multi-Terminal Client -> Windows Named Pipe -> MQL5 EA), preserving PyO3 Python support, trading safety (`UnknownExecutionState`), and protocol v8 compatibility.
- **Direct Rust Named Pipe transport**: Implemented direct Windows Named Pipe connectivity with framing, asynchronous reading and writing, timeouts, request correlation, and connection shutdown. Server identity verification uses `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` flags and fail-closed SID checks.
- **Single-terminal feature parity**: All market data, positions, orders, deals, calendar, subscriptions, and trading operations work over the direct pipe transport. A dedicated Tokio runtime thread backs synchronous callers.
- **Multi-terminal support**: `Mt5Manager` connects multiple MT5 terminals concurrently in one process. Each terminal has independent pipe handles, reader tasks, pending requests, event queues, subscriptions, and drop counters. The process-global single-client restriction is removed.
- **Python migration**: Python bindings depend only on the Rust implementation and MQL5 EA — no C++ DLL required. Exposes direct pipe helpers and multi-terminal manager on `Client`, `AsyncClient`, and `Mt5Manager`.
- **Security & reliability tests**: Frame bounds and overflow tests, invalid pipe name handling, fail-closed SID checks, timeout and cleanup orphan counting, event queue overflow drop metrics, handshake rejection, and single-attempt `UnknownExecutionState` on order-send disconnect.
- **Performance benchmarks**: Added benchmark suite measuring offline duplex latency, concurrent throughput, multi-terminal scaling and isolation, and live Wine Named Pipe to MT5 EA end-to-end benchmarks.
- **New examples**: Five examples covering ping/stats, symbols paging/filtering/select, calendar events/countries, subscriptions, and filtered queries.
- **Python crate README**: Added production README for the Python crate.

### Changed

- **Publish CI**: Removed the step that copied the root README into the Python crate; the Python crate now has its own README.
- **Version bump**: Bumped crate version from `0.5.0` to `0.6.0`.
- **Async concurrency**: `AsyncClient` and `Mt5Manager` async methods no longer serialize under `asyncio.gather`; GIL is released on blocking sync I/O methods.

### Removed

- **C++ bridge DLL**: Removed the C++ DLL, dynamic loader, DLL build scripts, DLL hash verification, CI C++ build jobs, and DLL documentation references. No C++ DLL is required to run Rust clients or Python bindings.

### Fixed

- **Pending order example**: The pending order example now includes mandatory stop loss and take profit, which the EA requires for every order.
- **Python test**: Filled market orders are now closed by position ticket instead of order ticket.
- **Doc links**: Resolved intra-doc link warnings for `WalOrderStore` and other public items.

## [0.5.0] - 2026-11-24

### Added

- **Python async test suite**: Added `crates/mt5-bridge-py/tests/test_async_only.py`, a dedicated async `AsyncClient` test suite run in a separate Wine Python process (one client per process limit). Covers event streaming, queue observability, and async connection lifecycle.
- **Windows wheel publishing**: `.github/workflows/publish.yml` now builds Windows wheels for Python 3.11–3.14; Linux wheel builds dropped.

### Changed

- **`HistoryResult` is now an explicit state machine**: Replaced the implicit `complete: bool` + `cancelled: bool` flags with a single `state: HistoryState` field (`Pending`, `Partial`, `Complete`, `Cancelled`). Added `HistoryState::transition()` pure transition method, `HistoryState::max()` priority-ordered resolution, and `is_cancelled()` / `is_terminal()` query methods. `is_complete()` semantics preserved.
- **`src/wal.rs` split into focused modules**: `src/wal.rs` (1746 lines) split into `src/wal/mod.rs`, `format.rs`, `store.rs`, and `migration.rs` by responsibility (binary format/CRC, store/snapshot/compaction, JSON migration). Public paths (`WalConfig`, `WalOrderStore`, `crc32`, `migrate_json_to_wal`, `wal_to_json`) preserved via re-exports; no consumer impact.
- **Version bump**: Bumped crate version from `0.4.0` to `0.5.0` across `Cargo.toml`, `Cargo.lock`, `crates/mt5-bridge-py/{Cargo.toml,Cargo.lock,pyproject.toml}`, `fuzz/{Cargo.toml,Cargo.lock}`, `docs/api-reference.md`, `docs/benchmarks.md`, `docs/getting-started.md`.
- **CI cleanup**: Removed unused `scripts/` directory (`scripts/ci/install-mt5.ps1`) and its README reference.
- **README restructure**: Removed sections now covered by dedicated docs under `docs/` (packed struct sizes, repository structure, testing & QA); rewrote Key Features cleanly without code references; fixed packed struct size table columns and dropped a stale async test reference.
- **Publish CI**: `.github/workflows/publish.yml` now copies the root `README.md` into `crates/mt5-bridge-py/` before `maturin build` so the `readme` field resolves and wheel builds no longer fail on a missing README.

### Removed

- **Test cleanup**: Removed `tests/protocol_docs.rs` README sync test (120 lines).
- **Docs hygiene**: Resolved cross-document inconsistencies (protocol v8, command table, MSRV, changelog ordering).

## [0.4.0] - 2026-11-23

### Added

- **C++ DLL test harness and MQL5 compile in CI**:
  - New `bridge_dll/tests/` CMake/ctest suite covering `PacketHdr` framing,
    `Packer` payload serialization, `PollEvent` buffer-too-small / whole-event
    delivery, event ring-buffer overflow with per-type drop counters, and
    socketpair-backed request/response multiplexing with orphan counting.
  - New `bridge_dll/tests/wine_dll_test.cpp` smoke test that loads `mt5_bridge.dll`
    under Wine and verifies exports resolve and calls do not crash.
  - New `.github/workflows/ci.yml` jobs: `cpp-tests` (Linux, builds + runs the C++
    suite with `g++`/cmake/ctest) and MQL5 EA compile in `windows-build`
    (`metaeditor64.exe /compile`, idempotent MT5 install).
  - New `scripts/ci/install-mt5.ps1` installs MetaTrader 5 and skips when already
    present.

- **Builder API and prelude**:
  - New `OrderRequestBuilder` with `build()` validation, constructible via `OrderRequest::buy` / `OrderRequest::pending` (returning an `OrderRequest` directly) or `OrderRequestBuilder::market_buy` / `market_sell` / `pending` (returning a builder to chain).
  - Builder methods accept typed units (`Price`, `Volume`, `Magic`) and chain to produce a validated `OrderRequest`.
  - New `src/prelude.rs` re-exporting common types (`OrderRequest`, `Price`,
    `Volume`, `Magic`, `Symbol`, `Ticket`, `OrderType`, `Mt5Error`, `Result`,
    `EA_DEFAULT_MAGIC_TYPED`) for `use mt5_bridge::prelude::*;`.
  - `Volume::lots(f64)` convenience constructor added.

- **Async client facade**:
  - New `AsyncMt5Client` wrapping `Mt5Client` with `async` methods
    (`connect_with_secret`, `account_info`, `copy_bars`).
  - Each call is offloaded via `spawn_blocking` through `BlockingExecutor`, so the
    Tokio runtime is never blocked by synchronous DLL pipe I/O.
  - New `src/client/async_client.rs` module, gated on the `async` feature and
    re-exported from the crate root.

- **Retry policy abstraction**:
  - New `RetryPolicy` with bounded, jittered exponential backoff.
  - Only retries `TransmissionFailed` and retcodes classified as
    `DefinitivelyNotExecuted`; never retries `UnknownExecutionState`,
    `UnresolvedUnknownOrders`, `RiskRejected`, or `PreflightRejected`.
  - New `src/retry.rs` module; `RetryPolicy` re-exported from the crate root.
  - Async `run` method offloads retries via `tokio::time::sleep` (requires the
    `async` feature).

- **Model schema export**:
  - New `schema` feature with `schemars`-generated JSON Schema for every packed
    wire-protocol type.
  - New `src/schema.rs` module printing wire sizes and per-field byte offsets using
    `std::mem::size_of!` and an MSRV-safe offset helper.
  - New `mt5-bridge schema` CLI command printing the layout report and JSON Schema
    (requires the `cli` and `schema` features).
  - `tests/protocol_docs.rs` snapshot test validates generated sizes and offsets
    against the documented wire layout (requires the `schema` feature).

- **Mandatory DLL hash pinning in release builds**:
  - `MT5_DLL_REQUIRE_HASH` defaults to `true` in release builds
    (`cfg!(not(debug_assertions))`) unless explicitly set to `false`; debug builds
    default to `false`.
  - `verify_dll_hash` reads the expected hash from `MT5_DLL_SHA256`, falling back
    to a `<dll_name>.sha256` manifest file next to the DLL.
  - New `MT5_DLL_ALLOW_UNPINNED` environment variable skips hash verification
    entirely (development escape hatch).
  - New `allow-unpinned-dll` Cargo feature gates the `--allow-unpinned-dll`
    escape-hatch flag on the `mt5-bridge doctor` CLI subcommand.

- **Structured audit log with hash chaining**:
  - New `src/audit::AuditLog` append-only JSON Lines log whose entries are chained by
    `SHA256(prev_hash || canonical_json(event))`, seeded with a genesis hash.
  - `AuditLog::append` writes one chained entry per call; `AuditLog::verify` replays the
    file and detects tampering (modified hash or payload) and truncation (a truncated or
    unparseable final line).
  - `AuditLog` implements `OrderObserver`, so it can be attached to an `OrderManager` via
    `with_observer` to audit every order-lifecycle decision (submit, send outcome,
    reconciliation, acknowledgement) plus explicit risk-reject and config-change records.
  - `AuditEvent`, `AuditLog`, and `VerifyError` are re-exported from the crate root
    (requires the `json-audit` feature).

- **One-client-per-process diagnostics**:
  - `Mt5Client::process_connection_count()` reports the number of live clients in the
    current process (`0` or `1`).
  - Rustdoc and README now state that only one client may be live per process, that
    multi-terminal setups require one process per terminal, and that `MT5_PIPE_NAME` is
    read at connect time.
- **Lock-free reconciliation reads**:
  - `SharedOrderManager` publishes an `OrderSnapshot` through `arc-swap` after every mutation.
  - `get_order`, `export_orders`, `lifecycle`, and the new `snapshot()` read the published
    snapshot without acquiring the manager mutex, so they never wait behind a slow broker call.
  - `try_get_order` performs a non-blocking authoritative read (`None` when the order is
    unknown or the manager is busy).
  - `OrderSnapshot` is re-exported from the crate root.
- `tests/failure_injection.rs`: added a slow-backend test proving reads return immediately
  while a reconciliation pass holds the manager lock.
- **Subscription race fix and sender-map pruning**:
  - `subscribe_ticks` subscribes the `EventBus` before the EA so a tick pushed between
    bus registration and EA acknowledgment cannot be lost; a failed EA subscribe removes
    the tick sender again.
  - `unsubscribe_ticks` removes the tick sender after the EA acknowledges so the sender
    map does not grow unboundedly.
  - `EventBus::remove_tick_sender()` drops an idle tick sender and `EventBus::prune()`
    sweeps idle senders from the tick, book, and bar maps for periodic maintenance.
- **Event pump buffer overflow status**:
  - `PollEvent` returns `MT5_ERR_BUFFER_TOO_SMALL` (-7) with the required size in
    `out_len` when the caller's buffer cannot hold the whole event; nothing is copied
    and the event stays queued, so a larger buffer picks it up on the next call and no
    truncated event is ever parsed as a valid struct.
  - `src/ffi.rs`: new `MT5_ERR_BUFFER_TOO_SMALL` error code and `MAX_EVENT_SIZE`
    constant, sized from the largest event struct at compile time (176 bytes today).
  - The Rust event pump allocates its heap buffer from `MAX_EVENT_SIZE` and grows it
    on `MT5_ERR_BUFFER_TOO_SMALL`.
  - `bridge_dll/mt5_bridge.h` / `bridge_dll/mt5_bridge.cpp`: `MT5_ERR_BUFFER_TOO_SMALL`
    defined and `PollEvent` no longer truncates payloads.
- **Stop-loss policy at the manager layer**:
  - `SafetyPolicy` gains `require_stop_loss` (default `true`).
  - `OrderManager::submit_order` rejects any request without a stop loss before it ever
    reaches the backend, so no custom backend can receive an unprotected order by default.
  - Opt out with `require_stop_loss = false` for strategies that manage protection
    externally (not recommended).
- **Trade stream delivery guarantee clarified**:
  - `Mt5Client::subscribe_trade()` now returns a `TradeSubscription` wrapping the broadcast
    receiver with consumer-side lag detection via `recv_checked()`, which returns
    `StreamError::Lagged { skipped }` when the broadcast buffer overflows.
  - The trade event stream is documented as bounded, ordered fan-out with lag detection;
    it is not lossless. Slow subscribers skip events and must handle lag explicitly.
  - `TradeSubscription` tracks the total number of skipped events (`lagged()`).
  - `Mt5Gateway` logs when trade event fan-out lags behind subscribers.
- **Pre-trade risk engine**:
  - New `src/risk` module with `RiskEngine` and `RiskLimits` for portfolio-level
    pre-trade checks (open positions, per-symbol and total volume, daily loss,
    drawdown, symbol allow/block list, orders-per-minute sliding window).
  - `Mt5Error::RiskRejected` returned when a limit is violated; the rejection is
    raised before any request reaches the MT5 backend.
  - `GatewayConfig::risk_engine` wires an optional `RiskEngine` into the gateway;
    `submit_order` runs `pre_trade` against live account, position, and working-order
    snapshots before submission.
  - `RiskEngine` is `Send + Sync`, takes `&self`, and keeps portfolio state current
    through `on_account_info`, `on_positions`, and `on_working_orders`.
- **Automatic reconciliation scheduler**:
  - New `src/reconciliation/scheduler.rs` with `spawn_reconciler`, `ReconcilerHandle`,
    `ReconcilerConfig`, and `AutoAckPolicy`.
  - A `tokio::time::interval` drives scheduled passes plus a trigger channel for
    immediate passes (wired to `Unknown` orders and trade `event_seq` gaps).
  - Each pass runs `SharedOrderManager::reconcile` via `tokio::task::spawn_blocking`
    so synchronous backend calls never block the Tokio executor.
  - Reports are emitted on a broadcast channel; mismatches can be auto-acknowledged
    per policy (`Never`, `ProtectionOnly`, `All`).
  - `GatewayConfig::reconciler_config` wires a reconciler into the gateway; `event_seq`
    gaps and `Unknown` order events trigger immediate passes.

- **Market-data bar aggregation and cache**:
  - New `src/market` module with `BarAggregator` and `BarCache`.
  - `BarAggregator` folds [`Tick`]s into [`Bar`]s for time-based, tick-count, volume,
    and range bar kinds (`BarKind::Time`, `TickCount`, `Volume`, `Range`).
  - `BarCache` is a bounded, TTL-backed cache keyed by `(symbol, timeframe)` for serving
    repeated `copy_bars` calls from memory, with per-key size bounds and expiry.
- **Market-data symbol universe discovery**:
  - New `CMD_SYMBOLS_TOTAL` (22), `CMD_SYMBOLS_GET` (23), `CMD_SYMBOL_SELECT` (24)
    protocol commands; `ProtocolCmd` enum extended; wire-protocol consistency tests added.
  - C++ DLL exports `SymbolsTotal`, `SymbolsGet` (paged `[u32 name_len][name][Mt5SymInfo]`
    entries), and `SymbolSelect`; MQL5 EA dispatches them via `HandleSymbolsTotal`,
    `HandleSymbolsGet`, `HandleSymbolSelect`.
  - Rust: `Mt5Client::symbols_total()`, `symbols_page()`, `symbols()`,
    `symbols_filtered()`, and `symbol_select()`; new `src/market/symbols.rs` module with
    `SymbolRegistry` (refreshable in-memory symbol cache with refresh-on-reconnect hook);
    `SymbolRegistry` re-exported from crate root.
- **Economic calendar and news filter**:
  - Wire commands `CMD_CALENDAR_EVENTS` (25) and `CMD_CALENDAR_COUNTRIES` (26) added to
    the Rust `ProtocolCmd`, the C++ DLL enum, and the MQL5 EA (verified by
    `tests/protocol_consistency.rs`); DLL exports `CalendarEvents` and
    `CalendarCountries`; EA dispatches them via `HandleCalendarEvents` and
    `HandleCalendarCountries`.
  - New `src/market/calendar.rs` module: `CalendarEvent` (`id`, `time`, `country`,
    `currency`, `importance`, `title`, `actual`/`forecast`/`previous` as `Option<f64>`)
    and `NewsFilter` (windowed gating by symbol, currency, minimum importance, and
    before/after minutes), both re-exported from the crate root.
  - `Mt5Client::calendar_events(from, to)` and `Mt5Client::calendar_countries()`;
    new `CalendarEventsFailed` and `CalendarCountriesFailed` error variants.

  - **Bridge statistics via `CMD_STATS` (27)**:
    - New `ProtocolCmd::Stats` command ID, `Mt5Stats` wire struct (64 bytes, packed),
      `BridgeStats` high-level snapshot, `Mt5Client::stats()`, and `StatsFailed` error.
    - DLL exports `Stats()` returning `Mt5Stats` (uptime, requests, per-type drops,
      queue depths, last error, protocol version); tracked across request handling
      and the event queue.
    - MQL5 EA dispatches `CMD_STATS` via `HandleStats()`; protocol consistency test
      verifies command ID agreement across Rust, DLL, and EA sources plus dispatch.
    - New `metrics` feature backed by `prometheus`: process-wide registry with
      `requests_total`, `drops_total`, and `queue_depth` metrics, plus
      `prometheus::encode()` text-format export (`src/telemetry/`).
    - Verified in `tests/protocol_consistency.rs`.

- **Health/readiness endpoint and doctor CLI**:
  - New `src/health` module with `HealthReport`, per-check `HealthStatus`, and
    `doctor()` aggregating DLL, pipe auth, protocol, account, reconciliation,
    WAL, and bridge statistics checks. The library remains free of CLI
    dependencies.
  - New `src/bin/mt5-bridge` binary (behind the `cli` feature) with `doctor`,
    `stats`, `tail`, `replay`, and `wal verify` subcommands, built with clap.
  - New `cli` feature and optional `clap` dependency; `assert_cmd` integration
    tests cover argument parsing and `--help`.

- **Python event streaming**:
  - Wrapped DLL exports `RegisterEventCallback`, `PollEvent`, `EventsDroppedTotal`, `GetOrphanCount` in PyO3 bindings.
  - `AsyncClient.register_event_callback(cb)` — Python callable invoked by the DLL on each streamed event.
  - `AsyncClient.poll_event(timeout_ms)` — poll for next event; `None` on timeout.
  - `AsyncClient.events_dropped_total()` and `AsyncClient.get_orphan_count()` — queue observability.
  - `async for event in client.events(): ...` — async event stream yielding `PyEvent`.
  - `PyEvent` data class with `event_type` and `payload` fields.

- **Modular documentation**: Split README into focused docs under `docs/` (`getting-started.md`, `python-api.md`, `api-reference.md`, `architecture.md`, `trading.md`, `streaming.md`, `benchmarks.md`, `examples.md`, `multi-instance.md`, `troubleshooting.md`).

- **Benchmarks**: Updated `docs/benchmarks.md` with real release-mode measurements from all four benchmark suites.

### Changed

- `Mt5Error::AlreadyConnected` now reads "a client is already connected in this process;
  use one process per terminal or the router (planned)".
- `SharedOrderManager::strategy_magic` and `magic` no longer acquire the manager lock; the
  strategy magic is immutable after construction.

- **WAL feature split**: the `wal` feature now enables the binary WAL without
  `json-audit`. `JsonFileStore`, `migrate_json_to_wal`, and `wal_to_json` moved to the new
  `json-journal` feature (`json-audit` remains the top-level feature). Use
  `--no-default-features --features wal` for WAL without JSON.

- **Retcode classification split**: `RetcodeClass::Executed` replaced by `Accepted`
  (`TRADE_RETCODE_PLACED` = 10008), `Filled` (`TRADE_RETCODE_DONE` = 10009), and
  `PartiallyFilled` (`TRADE_RETCODE_DONE_PARTIAL` = 10010). Pending-order placement is
  no longer counted as a fill. `classify_retcode` now maps each retcode to its own
  variant; `DefinitivelyNotExecuted` and `Ambiguous` are unchanged.

- Bumped crate version from `0.3.0` to `0.4.0` (`Cargo.toml`, `crates/mt5-bridge-py/Cargo.toml`, `fuzz/Cargo.toml`, `pyproject.toml`).

## [0.3.0] - 2026-11-20

### Added

- **Wire Protocol v7**:
  - `Mt5SymInfo` layout expanded to 76 bytes; `Mt5BarEvent` layout is 96 bytes.
  - `bid` and `ask` fields added to `Mt5SymInfo` and surfaced in `SymbolInfo`.
  - Compile-time `static_assert` / `const _: ()` ABI assertions updated across C++, MQL5, and Rust.
- **Bar Push Streaming**:
  - `Mt5Client::subscribe_bars` / `unsubscribe_bars` for real-time closed-bar event delivery.
  - `stream_bars` async stream with configurable lag-draining and backpressure.
  - Typed `StreamError` with `LagDropped`, `ChannelClosed`, and `ParseError` variants.
  - `bar_end_time` utility deriving bar boundary timestamps from `Timeframe`.
- **Durable Write-Ahead Log**:
  - `WalOrderStore` with binary `MT5WAL01` frame format, per-frame CRC32 checksums, and tail recovery.
  - `WalConfig` with `sync_intent` write-discipline tuning and configurable `max_frame_bytes`.
  - Snapshot compaction to prune resolved frames and bound journal growth.
  - JSON migration path from legacy `JsonFileStore` intent records.
- **Position Book**:
  - `PositionBook` deal-level order attribution with magic-number filtering.
  - `apply_trade_event` ingestion, weighted-average fill tracking, partial/full close handling.
  - `net_quantity(symbol, direction)` and `broker_snapshot` reconciliation via `apply_snapshot`.
  - `PositionTransition` enum with named struct variants for open, modify, partial-close, and full-close events.
- **Session Supervisor & Gateway Actor**:
  - `Mt5Session` with exponential backoff reconnection and configurable retry policy.
  - `Mt5Gateway` with 3-tier priority scheduling (critical / normal / low) and tick conflation.
- **Modular Source Layout**:
  - `src/types.rs` split into 20 submodules under `src/types/`.
  - `src/client.rs` split into 13 files under `src/client/`.
  - `src/reconciliation/` modular subsystem with hardened `OrderManager`.
- **Security Hardening**:
  - Absolute DLL path validation and SHA-256 hash verification at load time.
  - Pipe name regex enforcement preventing path-traversal pipe names.
- **Headless Autostart Scripts**:
  - `mql5/autostart/` — shell and PowerShell scripts for running the EA in headless mode.
  - Config templates for unattended terminal launch.
- **Examples & Benchmarks**:
  - `examples/09_stream_bars_push.rs` — Protocol v7 real-time bar push subscription demo.
  - `examples/10_wal_order_store.rs` — WAL intent, update, recovery, and compaction demo.
  - `benches/latency_harness.rs` — p50/p90/p99/p99.9 latency distribution harness.
  - `benches/mt5_extensive_benchmark.rs` — throughput and scalability benchmark.
  - `benches/push_probe.rs` — push event latency, jitter, and fanout benchmark.
- **New Integration Test Suites**:
  - `tests/position_book_tests.rs` — 7 tests covering attribution, partial close, snapshot reconciliation, and state recovery.
  - `tests/wal_journal_tests.rs` — 6 tests covering full lifecycle, crash recovery, compaction, and corruption rejection.
  - `tests/pipe_mb1_concurrency.rs` — 3 tests covering pipe name validation, mutual exclusion, and high-concurrency stress.

### Changed

- `SymbolInfo` now exposes `bid` and `ask` from Protocol v7 `Mt5SymInfo`.
- `PROTOCOL_VERSION` bumped to `7` across Rust (`src/constants.rs`), C++ (`mt5_bridge.h`), and MQL5 (`mt5_bridge.mq5`).
- Examples `01`–`08` updated to display Protocol v7 fields where applicable.

## [0.2.0] - 2026-10-01

### Added

- **Protocol v6 IPC Engine**:
  - Ring buffer architecture in C++ DLL (`PollEvent`, `EventsDroppedTotal`) enabling push event streaming.
  - Push event feeds for real-time ticks, order/deal transactions, and DOM depth-of-market book updates.
  - Multi-client pipe connection handshake with optional secret authentication (`MT5_PIPE_SECRET`).
- **Live Integration Test Suite**:
  - Comprehensive live test suite (`tests/live_integration.rs`) covering market and pending order lifecycles, deal reconciliation, chunked history fetching, and tick streaming against live MetaTrader 5 instances.
  - Safe client connection pooling and teardown management for rapid sequential sessions.

### Changed

- **MQL5 Expert Advisor**:
  - Upgraded order modification handling with `ORDER_TYPE_TIME` alignment.
  - Refined timer dispatch and event emission loop for lower latency tick distribution.

### Fixed

- Eliminated all dead code warnings and unused struct field allocations across client, tests, and mock backends.

## [0.1.0] - 2026-09-21

### Added

- **Rust Client Crate (`mt5-bridge`)**:
  - `Mt5Client` for high-performance communication with MetaTrader 5 via Windows Named Pipes.
  - Asynchronous and synchronous trading backends (`LiveMt5Backend`, `TradingBackend` trait).
  - Strongly typed data models for account info, symbol specifications, OHLCV candles (`Bar`), ticks (`Tick`), positions, and orders.
  - Streaming abstractions for live real-time tick feeds (`Lossless` and `Latest` lag-dropping modes) and bar feeds over Tokio channels.
  - Deep historical rates fetcher with chunking and retry loop (`fetch_chunked_rates`).
  - Fixed-point tick arithmetic helpers (`price_to_ticks`, `ticks_to_price`, lot rounding) to prevent floating-point precision drift.
- **Durable Order Safety & Multi-Pass Reconciliation**:
  - Write-ahead journaling (`OrderStore`, `JsonFileStore`) preserving tracked order state across crashes.
  - Client order ID deduplication and idempotency keys ensuring at-most-once submission.
  - Disconnect/crash recovery preserving orders in `UnknownExecutionState` until definitively verified.
  - Multi-pass reconciliation engine (`OrderManager`, `SharedOrderManager`) supporting both netting and hedging accounts with historical deal attribution.
- **C++ Named Pipe Client DLL (`mt5_bridge.dll`)**:
  - Lightweight C++17 IPC layer wrapping Windows Named Pipes (`CreateFileW`, `TransactNamedPipe`, `WaitNamedPipeW`).
  - Binary protocol v5 with packed ABI struct layouts (`Mt5Position`, `Mt5Deal`, `Mt5Rate`, `Mt5Tick`, `Mt5SymInfo`, `Mt5TradeResult`, `PacketHdr`).
  - Compile-time `static_assert` ABI assertions matching Rust `const _: ()` assertions.
  - MinGW-w64 Linux cross-compilation script (`build.sh`) and CMake configuration.
- **MQL5 Expert Advisor (`mt5_bridge.mq5`)**:
  - Fast named pipe server running directly inside MetaTrader 5 terminal with high-resolution timer polling.
  - Built-in replay cache for client order IDs preventing duplicate execution across reconnects.
  - Native MQL5 trade operations (`OrderSend`, `PositionClose`, `OrderModify`) with standard retcode mapping.
- **Test Suite & Tooling**:
  - 133 automated tests covering unit tests, 55-scenario failure injection matrix, protocol fuzzing, cross-language ABI consistency, and tick arithmetic.
  - 8 standalone runnable examples demonstrating account queries, streaming, order execution, and deep history downloads.
