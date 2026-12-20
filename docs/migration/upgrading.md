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
| **v9** | `9` *(Current)* | Widened `CMD_ACCOUNT` to all 28 official account fields (151-byte prefix + 4 strings), widened `CMD_SYM_INFO` and `CMD_SYMBOLS_GET` to all 96 official symbol fields (569-byte `Mt5SymInfo` numeric prefix + 12 strings; minimum payload 617 bytes), and widened `Mt5Order`/`CMD_ORDERS_GET` entries to all 24 official order fields (244 bytes). |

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

## 3. Migrating to Protocol v8 (Crate 0.5.0+)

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
