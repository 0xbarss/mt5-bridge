# Protocol & API Migration Guide — `mt5-bridge`

This document details protocol evolution across versions and provides migration guidance for integrators updating across `mt5-bridge` releases. For migrating Python code from the official MetaQuotes `MetaTrader5` package, see the [MetaTrader5 Migration Guide](from-metatrader5.md).
- [CHANGELOG.md](../../CHANGELOG.md) — release notes and upgrade notes for each version.

---

## 1. Protocol Version Evolution

| Version | Protocol ID | Highlights & Breaking Wire Changes |
| :---: | :---: | :--- |
| **v4** | `4` | Introduced historical deal history querying (`CMD_DEALS_GET`, `Mt5Deal` 152 bytes). |
| **v5** | `5` | Added push event streaming (`OnTick`, `OnTradeTransaction`, `OnBookEvent`). Added wire ID tokenization in order comments (`w:<token>`). |
| **v6** | `6` | Expanded `PacketHdr` from 12 bytes to 16 bytes with `request_id`. Added `event_seq` to `Mt5TickEvent` (88 B), `Mt5TradeEvent` (176 B), `Mt5BookEvent` (72 B). |
| **v7** | `7` | Expanded `Mt5SymInfo` from 60 bytes to 76 bytes (added `bid` and `ask`). Added closed bar streaming (`CMD_SUBSCRIBE_BARS`, `CMD_UNSUBSCRIBE_BARS`, `Mt5BarEvent` 96 bytes). |
| **v8** | `8` | Python event streaming exports (`RegisterEventCallback`, `PollEvent`, `EventsDroppedTotal`, `GetOrphanCount`). |
| **v9** | `9` | Widened `CMD_ACCOUNT` to all 28 official account fields (151-byte prefix + 4 strings), widened `CMD_SYM_INFO` and `CMD_SYMBOLS_GET` to all 96 official symbol fields (569-byte `Mt5SymInfo` numeric prefix + 12 strings; minimum payload 617 bytes), and widened `Mt5Order`/`CMD_ORDERS_GET` entries to all 24 official order fields (244 bytes). |
| **v10** | `10` *(Current)* | Pre-trade checks and trade parity for v0.10.0: `CMD_ORDER_CHECK` (36), `CMD_ORDER_CALC_MARGIN` (37), `CMD_ORDER_CALC_PROFIT` (38), `CMD_KILL_SWITCH` (41); `CMD_ORDER_SEND` extended with `type_filling`, `stop_limit`, `type_time`, `position`, `position_by`; `order_modify` price/expiration/stoplimit levels; optional stop-loss policy (`InpRequireStopLoss`); `calculate_lot_size` position sizing; Python `mt5_bridge_py.compat` compatibility module. Backward-compatible parsing maintained. |

---

## 1. Migrating to Protocol v8 (Crate 0.5.0+)

### Wire Protocol Updates
1. **`PacketHdr` is 16 bytes:**
   - Previous versions used a 12-byte header. Protocol v6+ requires a 16-byte header with a 4-byte `request_id` field.
2. **`Mt5SymInfo` is 76 bytes:**
   - Two `f64` fields (`bid` and `ask`) were appended to `Mt5SymInfo`. Clients reading raw bytes must account for the 76-byte layout.
3. **Event Struct Sizes:**
   - `Mt5TickEvent`: 88 bytes.
   - `Mt5TradeEvent`: 176 bytes.
   - `Mt5BookEvent`: 72 bytes.
   - `Mt5BarEvent`: 96 bytes.

### Rust API Renames & Adjustments
1. **Streaming Method Names:**
   - `subscribe_trades()` → [`Mt5Client::subscribe_trade()`](../../src/client/client_impl/streaming.rs)
   - `unsubscribe_trades()` → [`Mt5Client::unsubscribe_trade()`](../../src/client/client_impl/streaming.rs)
   - `subscribe_depth()` → [`Mt5Client::subscribe_book()`](../../src/client/client_impl/streaming.rs)
   - `unsubscribe_depth()` → [`Mt5Client::unsubscribe_book()`](../../src/client/client_impl/streaming.rs)
   - Added: [`Mt5Client::subscribe_bars()`](../../src/client/client_impl/streaming.rs) / [`unsubscribe_bars()`](../../src/client/client_impl/streaming.rs)
2. **Channel Types:**
   - `subscribe_book` returns `BookSubscription` (with `recv_checked()` sequence gap detection and drop pruning).
   - `subscribe_trade` returns `TradeSubscription` (see [API Reference](../reference/rust-api.md) for current signatures).
   - `subscribe_ticks` returns `TickSubscription` with configurable mode (`StreamMode::Latest` or `StreamMode::Lossless`).
3. **Magic Number Default Invariant:**
   - Introduced `EA_DEFAULT_MAGIC` (`20240101`) matching the MQL5 EA `InpMagicNumber` parameter. Deprecated `DEFAULT_MAGIC` (`424242`).
   - The MQL5 EA parameter `InpEnforceMagicNumber` defaults to `true`.
   - `OrderManager::submit_order` populates `req.magic` with `strategy_magic` when `req.magic` is `None` (never silently defaulting to legacy `DEFAULT_MAGIC`).
   - When submitting orders, ensure the client magic number matches the EA's `InpMagicNumber` (or set `InpEnforceMagicNumber = false` in the EA parameters if multiple strategies share the terminal).
4. **Session Supervision:**
   - `Mt5Session` manages connection lifecycle states (`Starting`, `Connecting`, `Syncing`, `Reconciling`, `Ready`, `Degraded`, `Stopped`). In Protocol v8 an intermediate `Authenticating` state existed; it has been folded into `Connecting`/`Syncing` in Protocol v9.

---

## 2. Migrating to Protocol v9

### Wire Protocol Updates
- **`PROTOCOL_VERSION` bumped:** Rust and MQL5 report protocol version `9`; clients and EAs that enforce handshake version equality must be updated together.
- **`CMD_SYM_INFO` response widened:** starts with a packed 569-byte `Mt5SymInfo` numeric prefix covering 84 official numeric symbol fields, followed by twelve length-prefixed UTF-8 strings in this order: `category`, `currency_base`, `currency_profit`, `currency_margin`, `bank`, `description`, `exchange`, `formula`, `isin`, `name`, `page`, `path`. The minimum payload is 617 bytes. The previous v8 payload was a 76-byte `Mt5SymInfo` struct.
- **`CMD_SYMBOLS_GET` response re-framed:** entries are now `[u32 payload_len][wide symbol payload]`, where each payload is identical to a `CMD_SYM_INFO` response. The previous framing was `[u32 name_len][name][76-byte Mt5SymInfo]`. Clients must reject truncated entries and payloads with trailing bytes.

### Rust API Renames & Additions
- `SymbolInfo` now follows the official MT5 `symbol_info()` field names:
  - `symbol` → `name`
  - `tick_value` → `trade_tick_value`
  - `tick_size` → `trade_tick_size`
  - `lot_step` → `volume_step`
  - `min_lot` → `volume_min`
  - `max_lot` → `volume_max`
- `SymbolInfo.spread` is now `i32` points (was `f64`), and `SymbolInfo.digits` is now `i32` (was `u32`).
- All remaining official numeric fields (`custom`, `chart_mode`, `select`, `visible`, `session_*`, `volume*`, `time`, `trade_mode`, `trade_exemode`, `trade_stops_level`, `trade_freeze_level`, `margin_*`, `swap_*`, `filling_mode`, `order_mode`, `price_*`, option/Greeks fields, `basis`, and the complete `bid`/`ask`/`last`/`volume_real` quote set) and all twelve string fields are now exposed directly on `SymbolInfo`.
- Helper methods (`round_lot`, `floor_lot`, `ceil_lot`, `is_valid_lot`, `lot_digits`, `point_value`, `round_price`, `price_multiplier`) keep their behavior and now operate on the official field names.

### Python API Updates
- `PySymbolInfo` exposes all 96 official fields with the same official names, plus legacy read/write aliases `symbol`, `tick_value`, `tick_size`, `lot_step`, `min_lot`, and `max_lot`.
- Existing Python code that reads or writes the legacy aliases continues to work; new code should use `name`, `trade_tick_value`, `trade_tick_size`, `volume_step`, `volume_min`, and `volume_max`.

### Order Info Updates (Protocol v9)
- **`CMD_ORDERS_GET` entries widened:** each working order is now a 244-byte packed `Mt5Order` with the official field order: `ticket`, `time_setup`, `time_setup_msc`, `time_done`, `time_done_msc`, `time_expiration`, `order_type`, `type_time`, `type_filling`, `state`, `magic`, `position_id`, `position_by_id`, `reason`, `volume_initial`, `volume_current`, `price_open`, `sl`, `tp`, `price_current`, `price_stoplimit`, `symbol`, `comment`, and `external_id`. The previous v8 entry was 140 bytes.
- **Rust `WorkingOrder`:** exposes all 24 official fields as `time_setup_msc`, `time_done`, `time_done_msc`, `time_expiration`, `type_time`, `type_filling`, `state`, `position_id`, `position_by_id`, `reason`, `price_stoplimit`, and `external_id`, in addition to the existing fields.
- **Python `PyWorkingOrder`:** exposes the same official fields; `order_type` returns the full order type name (`buy`, `sell`, `buy_limit`, `sell_limit`, `buy_stop`, `sell_stop`).

### Account Info Updates (Protocol v9)
- **`CMD_ACCOUNT` response widened:** starts with a 151-byte fixed numeric prefix covering account login, trade mode, leverage, limits, margin settings, balances, equity, credit, profit, margin values, assets, liabilities, and blocked commission. Four length-prefixed UTF-8 strings (`name`, `server`, `currency`, `company`) follow. Minimum payload size is 167 bytes; the previous v8 payload was 72 bytes.
- **Rust `AccountInfo`:** exposes the corresponding official fields. The previous `free_margin` field is now `margin_free` (matching MT5 `ACCOUNT_MARGIN_FREE`); the derived `profit()` and `margin_level()` helper methods are replaced by broker-reported `profit` and `margin_level` fields.
- **Python `PyAccountInfo`:** exposes all account fields as attributes. `profit()` and `margin_level()` methods are replaced by broker-reported `profit` and `margin_level` float fields. `free_margin` remains available as a property alias for `margin_free`. The first six constructor arguments keep their positional order; the remaining fields are keyword-only optional arguments.

---
## 3. Migrating to Protocol v10

### Wire Protocol Updates
- **`PROTOCOL_VERSION` bumped:** Rust and MQL5 report protocol version `10`; clients and EAs that enforce handshake version equality must be updated together.
- **New wire commands added:** `CMD_ORDER_CHECK` (36), `CMD_ORDER_CALC_MARGIN` (37), `CMD_ORDER_CALC_PROFIT` (38), `CMD_KILL_SWITCH` (41). These wrap MT5 `OrderCheck`, `OrderCalcMargin`, `OrderCalcProfit`, and runtime kill switch control respectively.
- **`CMD_ORDER_SEND` extended:** optional trailing fields `type_filling` (u8), `stop_limit` (f64), `type_time` (u8), `position` (u64), `position_by` (u64) appended after `magic`. Older clients may omit any trailing suffix; absent fields keep their defaults.
- **`CMD_INIT` capability handshake:** the EA advertises a capability bitmask in the success payload; `CAP_KILL_SWITCH` (`1 << 4`) is verified by the Rust client during handshake.
- Backward-compatible parsing is maintained.

### Pre-Trade Checks
- **`order_calc_margin`** (`CMD_ORDER_CALC_MARGIN`, 37): margin required for a hypothetical market order. Rust `Mt5Client::order_calc_margin`/`AsyncMt5Client::order_calc_margin`, Python `Client.order_calc_margin`/`AsyncClient.order_calc_margin`.
- **`order_calc_profit`** (`CMD_ORDER_CALC_PROFIT`, 38): profit of a hypothetical market order. Rust `Mt5Client::order_calc_profit`/`AsyncMt5Client::order_calc_profit`, Python `Client.order_calc_profit`/`AsyncClient.order_calc_profit` (param `open_price`, not `open`).
- **`order_check`** (`CMD_ORDER_CHECK`, 36): dry-run pre-trade check returning retcode, balance, equity, profit, margin, margin_free, margin_level, comment. Rust `Mt5Client::order_check`/`AsyncMt5Client::order_check`, Python `Client.order_check`/`AsyncClient.order_check`.
- **`calculate_lot_size`**: client-side position sizing that risks `risk_percent` of `balance` against a stop `stop_distance` price units away, using the symbol's `point_value`, `tick_value`, `lot_step`, `volume_min`, `volume_max`. Result is `floor_lot`-rounded (never exceeds intended risk). Rust `Mt5Client::calculate_lot_size`/`AsyncMt5Client::calculate_lot_size`/`TradingBackend::calculate_lot_size`, Python `Client.calculate_lot_size`/`AsyncClient.calculate_lot_size`/`PySymbolInfo.calculate_lot_size`/`compat.calculate_lot_size`.

### Market Depth / DOM Snapshot (`CMD_BOOK_GET`, 40)
- **`book_get`**: one-shot depth-of-market snapshot via MT5 `MarketBookGet`. Request wire layout is `[str symbol]`; success response is `[u32 count][level x count]` where each level is `[i32 book_type][f64 price][f64 volume][f64 volume_real]` (28 bytes). `book_type` `1` = buy/bid side, `2` = sell/ask side. Rust `Mt5Client::book_get`/`AsyncMt5Client::book_get`, Python `Client.book_get`/`AsyncClient.book_get`/`compat.book_get`. Types: `OrderBookSnapshot`, `OrderBookLevel`.
- MQL5 EA: `HandleBookGet()` in `BookGet.mqh` handles `CMD_BOOK_GET` (40), calls `MarketBookGet(symbol)` and packs all returned `MqlBookInfo` levels into the response.

### Runtime Kill Switch (`CMD_KILL_SWITCH`, 41)
- EA `KillSwitch.mqh` initializes state from `InpEnableKillSwitch`, tracks an `orders_blocked` counter, and blocks order sends when active. `Enabled` is an explicit manual block; `Tripped` is the automatic/fault block (threshold breach or explicit `Trip` action).
- Wire actions: `0`=Query, `1`=Disable, `2`=Enable, `3`=Trip. Response: `[u8 state][u64 orders_blocked][str reason]`.
- **Auto-trip on risk breach:** EA inputs `InpKillSwitchAutoTrip` (default `false`), `InpKillSwitchMaxDailyLoss` (default `0.0` = disabled), `InpKillSwitchMaxDrawdownFraction` (default `0.0` = disabled; fraction in `0..1`, `0.05` = 5%). `InpKillSwitchMaxDrawdownPct` was renamed to `InpKillSwitchMaxDrawdownFraction` in both EA inputs and `mt5_bridge_service.ini`; out-of-range values fail initialization. While orders are allowed (`Disabled`), `KillSwitchAutoTripCheck()` compares current equity against the day-start baseline on timer ticks and before order submission, transitioning `Disabled` → `Tripped` if max daily loss or max drawdown is exceeded. Manual `Enabled` blocks are not reclassified by auto-trip evaluation. `Disable` clears either block back to `Disabled`; if the threshold remains breached, the next evaluation trips again. The day-start baseline is keyed by the server trading date and persisted in terminal-global variables scoped by pipe name and account login, so same-day EA or service restarts reuse the original baseline and server trading-day rollover resets it to current equity.
- Rust `Mt5Client::kill_switch_status`/`kill_switch_set`, `AsyncMt5Client` wrappers, `TradingBackend` trait methods, `KillSwitchState`/`KillSwitchStatus` types, `Mt5Error::KillSwitchRejected`.
- Rust `KillSwitchAutoTripConfig` + `kill_switch_auto_trip_check()` helper for client-side auto-trip decision logic (pure function, no wire protocol change).
- Python `Client.kill_switch_status`/`kill_switch_set`/`AsyncClient` wrappers, `KillSwitchState` IntEnum plus `KILL_SWITCH_STATE_DISABLED/ENABLED/TRIPPED` constants, `PyKillSwitchStatus` type.

### Trading Parity Fields
- **`type_filling` caller-selectable:** `FOK`, `IOC`, `RETURN` override the EA's symbol-default `GetSymbolFillingMode`.
- **Remaining `order_send` request fields:** `stop_limit`, `type_time` (`GTC`/`DAY`/`SPECIFIED`/`SPECIFIED_DAY`), `position`, `position_by`.
- **Pending order modify:** `price`, `expiration`, `stoplimit` levels via `order_modify`/`order_modify_with_magic` with `Level` modes (`Keep`/`Clear`/`Set`).
- **Optional stop-loss policy:** EA input `InpRequireStopLoss` (default `true`) permits orders without SL when disabled.

### Pipe Secret Handoff and Loading (v0.10.0)
- **Terminal-global secret handoff removed:** The EA no longer writes `MT5_BRIDGE_PIPE_SECRET_<secret>` into MT5 terminal global variables. MT5 limits variable names to 63 characters (truncating 44-character 256-bit tokens), persists them in `gvariables.dat`, exposes them to other MQL5 programs, and did not remove old names on rotation.
- **Service handoff:** The optional command-pipe service no longer needs a config file for `InpPipeSecret` and rejects that key in `MQL5/Files/mt5_bridge_service.ini`. The EA serves the secret to the service over the owner-protected named pipe `\\.\pipe\<InpPipeName>_secret` (same `InpPipeSDDL`); the service retries if it starts before the EA.
- **Legacy cleanup and rotation:** EA and service startup delete leftover `MT5_BRIDGE_PIPE_SECRET_*` terminal global variables. Rotate any secret that was ever passed through the old mechanism because it was stored in `gvariables.dat` and may have been truncated to 40 characters. Restart the service after rotating so it receives the new secret.
- **Client loading:** When the explicit secret argument is empty, the Rust/Python client resolves `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE` (trimmed single-token file). Empty or shorter-than-32-character secrets emit a warning without revealing the value.

### Python Bindings & Compatibility
- **Python `mt5_bridge_py.compat` module:** pure-Python compatibility layer mirroring the official MetaQuotes `MetaTrader5` package API (namedtuple returns, dict-based `order_send`/`order_check`, NumPy variants, `TRADE_ACTION_*` constants). Exposes `initialize`/`shutdown`, `symbol_info`/`symbols_get`/`symbol_select`, `copy_rates_from_pos/from/range`, `copy_ticks_from/range`, `positions_get`/`positions_total`, `orders_get`/`orders_total`, `history_deals_get`/`history_orders_get`, `order_send(dict)`/`order_check(dict)`, `order_calc_margin`, `order_calc_profit` (param `open_price`), `calculate_lot_size`, `account_info`, `terminal_info`, `version`, `last_error`, `copy_rates_chunked`, `copy_rates_np`/`copy_rates_from_pos_np`. Accepts an optional pre-connected `client` for offline/fake-pipe testing. Stubs (`compat.pyi`) and `__init__.py`/`__init__.pyi` exports added; 14 fake-pipe tests; stubtest clean (5 modules).
- Stubs updated for all new methods; `mypy.stubtest` clean (5 modules).

---

## 4. Migrating to Protocol v11

### Wire Protocol Updates
- **`PROTOCOL_VERSION` bumped:** Rust and MQL5 report protocol version `11`. No wire-frame or command-table changes from v10; only the handshake version number changes. Clients and EAs must agree on `11`.

---
