# MetaTrader 5 Binary IPC Protocol Specification

**Current Protocol Version:** `10` (`PROTOCOL_VERSION`)

This document defines the authoritative binary wire protocol, packet framing, command table, and packed struct memory layouts for `mt5-bridge`.

---

## 1. Transport & Architecture Overview

Communication between the Rust client and the MetaTrader 5 Expert Advisor (`mt5_bridge.mq5`) operates directly over a local **Windows Named Pipe** (`\\.\pipe\<name>`, default `\\.\pipe\mt5bridge`).

- **Framing:** Little-endian packed binary frames. Every packet begins with a fixed 16-byte `PacketHdr`.
- **Request Serialization:** The Rust transport actor serializes outbound requests per pipe connection, ensuring one request/response exchange is matched by `request_id` on each pipe handle.
- **Asynchronous Event Pump:** High-frequency pushed events (ticks, book updates, trade transactions, closed bars) are dispatched by the EA into the pipe and received by the Rust background reader into bounded event queues (default 8,192 slots per lane). Trade and bar events use a priority lane so tick floods cannot evict them.
- **Multi-Terminal Support:** Each `Mt5Client` owns an independent pipe connection with no process-global state. Multi-account or multi-terminal deployments can run in a single process via `Mt5Manager` / `Mt5Client::connect_with_pipe` or across separate processes.

---

## 2. Packet Header (`PacketHdr`)

Every binary packet across the pipe starts with a 16-byte header (`#pragma pack(push, 1)`):

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                            length                             |  (4 bytes, uint32)
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|     kind      |     _pad      |              id               |  (1+1+2 bytes)
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                            status                             |  (4 bytes, int32)
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                          request_id                           |  (4 bytes, uint32)
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                           payload...                          |
```

### Fields

| Field | Type | Size | Description |
| :--- | :--- | :---: | :--- |
| `length` | `uint32_t` | 4 B | Payload length in bytes (excludes the 16-byte header). |
| `kind` | `uint8_t` | 1 B | Packet class: `PKT_REQUEST = 0`, `PKT_RESPONSE = 1`, `PKT_EVENT = 2`. |
| `_pad` | `uint8_t` | 1 B | Explicit byte alignment padding (must be 0). |
| `id` | `uint16_t` | 2 B | Command ID for requests/responses, or Event Type for events. |
| `status` | `int32_t` | 4 B | Execution status. `< 0` = error, `0` = success with empty payload, `1` = success with payload, `> 1` = `CMD_RATES` bar count. |
| `request_id` | `uint32_t` | 4 B | Unique monotonic correlation identifier for request-response matching. |

### Status Codes

The `status` field is command-specific:

| Code | Meaning |
| :---: | :--- |
| `< 0` | Error; see the error-code table below. |
| `0` | Success with an empty payload (for example, no rates or no data). |
| `1` | Success with a payload (`SendOk` / `SendOkData`). |
| `> 1` | `CMD_RATES` bar count, list-return record counts, or count-response command totals (`CMD_SYMBOLS_TOTAL`, `CMD_HISTORY_ORDERS_TOTAL`, `CMD_HISTORY_ORDERS_GET`, `CMD_DEALS_GET`). |

> **Note:** For `CMD_RATES`, any non-negative `status` is the number of returned bars, so `0` means “no bars” and `1` means “one bar”. For count-response commands (`CMD_SYMBOLS_TOTAL`, `CMD_HISTORY_ORDERS_TOTAL`), any non-negative `status` is the returned count, so `0` means no matching items. For list-return queries such as `CMD_HISTORY_ORDERS_GET` and `CMD_DEALS_GET`, `status` is the total number of matching records while the payload contains up to the requested item limit (starting at the requested offset for `CMD_DEALS_GET`). For every other command, `1` is the generic success value and `0` means success with no data.

Error codes (`status < 0`):

| Code | Constant | Meaning |
| :---: | :--- | :--- |
| `-1` | `MT5_ERR_SEND_FAILED` | Transmission over pipe failed or timed out. |
| `-2` | `MT5_ERR_UNKNOWN_EXECUTION` | Network/pipe dropped after send; order state is ambiguous. For `CMD_TICKS_RANGE`, `-2` also indicates the request is over the single-frame payload cap and the client should bisect the range. |
| `-3` | `MT5_ERR_PIPE_DISCONNECTED` | Named pipe disconnected or handle broken. |
| `-4` | `MT5_ERR_SERVER_AUTH_FAILED` | Account credentials or secret token rejected. |
| `-5` | `MT5_ERR_EA_REJECTED` | MQL5 preflight validation rejected request (e.g. invalid lot/stops). |
| `-6` | `MT5_ERR_ALREADY_INITIALIZED` | Handshake already performed on this connection. |
| `-7` | `MT5_ERR_BUFFER_TOO_SMALL` | Caller's buffer too small for the whole event; nothing copied, event stays queued. |

---

## 3. Command Table

| ID | Constant | Direction | Payload Description |
| :---: | :--- | :---: | :--- |
| `1` | `CMD_INIT` | Req → Resp | Handshake: request is login (`int64`), secret (`string`), server (`string`), protocol version (`u32 = 10`); success response is capabilities (`u32` bitmask) plus negotiated protocol version (`u32`). Both sides reject protocol version mismatches. |
| `2` | `CMD_SHUTDOWN` | Req → Resp | Clean disconnect and pipe teardown. |
| `3` | `CMD_RATES` | Req → Resp | Historical OHLCV query: symbol, timeframe, from UTC, to UTC, max bars. |
| `4` | `CMD_ACCOUNT` | Req → Resp | Query full account info: settings, balances, margin, and broker details (151-byte fixed prefix + 4 length-prefixed strings). |
| `5` | `CMD_ORDER_SEND` | Req → Resp | Send market or pending trade order with idempotency cache. Payload: `[str symbol][i32 type][f64 volume][f64 price][f64 sl][f64 tp][str comment][u32 deviation][i64 expiration][u64 magic]` followed by optional trailing fields `[u8 type_filling][f64 stop_limit][u8 type_time][u64 position][u64 position_by][u8 trade_action]`. `type_filling` is `0`=auto/EA default, `1`=FOK, `2`=IOC, `3`=RETURN. `type_time` is `0`=auto (GTC, or SPECIFIED when `expiration > 0`), `1`=GTC, `2`=DAY, `3`=SPECIFIED, `4`=SPECIFIED_DAY. `trade_action` is `0`=DEAL (default), `1`=CLOSE_BY (requires `position` and `position_by`). Older clients may omit any trailing suffix; absent fields keep their defaults. Header status bit `0x1` (`PIPE_FLAG_ORDER_ASYNC`) marks a fire-and-forget submission: the EA replies through the trade-event stream instead of on the pipe, and the caller correlates the fill out of band (for example by `client_order_id`). |
| `6` | `CMD_ORDER_CLOSE` | Req → Resp | Close position or delete pending order by ticket ID. |
| `7` | `CMD_ORDER_MODIFY` | Req → Resp | Modify SL and TP levels on an open ticket. |
| `8` | `CMD_SYM_TICK` | Req → Resp | Query current bid/ask quote tick for a symbol. |
| `9` | `CMD_SYM_INFO` | Req → Resp | Query full contract specifications: 84-field `Mt5SymInfo` numeric prefix (569 bytes) + 12 length-prefixed UTF-8 strings (minimum 617 bytes). |
| `10` | `CMD_POSITIONS_GET` | Req → Resp | Query all active open positions matching optional magic filter. |
| `11` | `CMD_ORDERS_GET` | Req → Resp | Query all working pending orders matching optional magic filter. |
| `12` | `CMD_DEALS_GET` | Req → Resp | Completed deal history (all types): `from` (`int64`), `to` (`int64`), `magic_filter` (`uint64`, `0` = unset), `symbol_filter` (`string`), `ticket_filter` (`uint64`, `0` = unset), `position_filter` (`uint64`, `0` = unset), `offset` (`int32`), `max_items` (`int32`). A non-zero ticket or position filter searches all available deal history and ignores the date range. Response status is the total matching count and payload contains up to `max_items` 204-byte `Mt5Deal` records starting at `offset`; all deal types are returned (BUY/SELL plus balance, credit, charge, correction, bonus, commission, interest, tax, ...). |
| `13` | `CMD_SUBSCRIBE_TICKS` | Req → Resp | Subscribe to real-time pushed price quotes for symbol. |
| `14` | `CMD_UNSUBSCRIBE_TICKS`| Req → Resp | Unsubscribe from price quotes for symbol. |
| `15` | `CMD_SUBSCRIBE_TRADE` | Req → Resp | Subscribe to real-time broker trade transaction events (`OnTradeTransaction`). |
| `16` | `CMD_UNSUBSCRIBE_TRADE`| Req → Resp | Unsubscribe from trade transaction events. |
| `17` | `CMD_SUBSCRIBE_BOOK` | Req → Resp | Subscribe to Level II Market Depth DOM updates (`OnBookEvent`). |
| `18` | `CMD_UNSUBSCRIBE_BOOK` | Req → Resp | Unsubscribe from Level II Market Depth DOM updates. |
| `19` | `CMD_SUBSCRIBE_BARS` | Req → Resp | Subscribe to closed-bar notifications for symbol and timeframe. |
| `20` | `CMD_UNSUBSCRIBE_BARS`| Req → Resp | Unsubscribe from closed-bar notifications. |
| `21` | `CMD_PING` | Req → Resp | Heartbeat ping returning raw broker server time (`server_time_secs`, `int64`) and protocol (`uint32`). |
| `22` | `CMD_SYMBOLS_TOTAL` | Req → Resp | Return total number of symbols available. |
| `23` | `CMD_SYMBOLS_GET` | Req → Resp | Paged symbol list: repeated `[u32 payload_len][wide symbol payload]` entries, where each payload matches the `CMD_SYM_INFO` response. |
| `24` | `CMD_SYMBOL_SELECT` | Req → Resp | Select/deselect a symbol in Market Watch. |
| `25` | `CMD_CALENDAR_EVENTS` | Req → Resp | Economic calendar events in a UTC time window; event timestamps are UTC when `InpConvertToUTC` is enabled and raw server time when disabled. |
| `26` | `CMD_CALENDAR_COUNTRIES` | Req → Resp | Countries that have calendar events. |
| `27` | `CMD_STATS` | Req → Resp | Bridge statistics snapshot (`Mt5Stats`, 64 bytes packed). |
| `28` | `CMD_TERMINAL_INFO` | Req → Resp | Query terminal status, capabilities, connectivity, and paths (46-byte fixed prefix + 6 length-prefixed strings). |
| `29` | `CMD_RATES_FROM` | Req → Resp | Count-based historical OHLCV query: symbol, timeframe, `date_from` UTC, `count` bars. |
| `30` | `CMD_RATES_FROM_POS` | Req → Resp | Index-based historical OHLCV query: symbol, timeframe, `start_pos` bar index (`0` = current), `count` bars. |
| `31` | `CMD_TICKS_FROM` | Req → Resp | Historical tick query: symbol, `date_from` (UTC seconds), `count` ticks, `flags` (`COPY_TICKS_INFO=1`, `COPY_TICKS_TRADE=2`, `COPY_TICKS_ALL=3`). |
| `32` | `CMD_TICKS_RANGE` | Req → Resp | Historical tick range query: symbol, `date_from` (UTC seconds), `date_to` (UTC seconds), `flags`; returns status `-2` when over single-frame cap (client bisects). |
| `33` | `CMD_HISTORY_ORDERS_TOTAL` | Req → Resp | Historical order count in a UTC range: `from` (`int64`), `to` (`int64`); response status is the number of historical orders and has no payload. |
| `34` | `CMD_HISTORY_ORDERS_GET` | Req → Resp | Historical orders (filled, canceled, expired, rejected): `from` (`int64`), `to` (`int64`), `ticket_filter` (`uint64`, `0` = unset), `position_filter` (`uint64`, `0` = unset), `max_items` (`int32`). A non-zero ticket or position filter searches all available history and ignores the date range. Response status is the total matching count and payload contains up to `max_items` 244-byte `Mt5Order` records. |
| `35` | `CMD_VERSION` | Req → Resp | Terminal and EA version: `build` (`int32`, `TERMINAL_BUILD`), `mql_build` (`int32`, `MQL_BUILD_NUMBER`), `release_date` (length-prefixed string, `__DATE__`). |
| `36` | `CMD_ORDER_CHECK` | Req → Resp | Dry-run pre-trade check: request `[u8 side][str symbol][f64 volume][f64 price]` (side `0`=Buy, `1`=Sell); success response is an 84-byte `Mt5OrderCheckResult` (`retcode`, `balance`, `equity`, `profit`, `margin`, `margin_free`, `margin_level`, `comment`) with status `1`, or status `-1` on rejection. |
| `37` | `CMD_ORDER_CALC_MARGIN` | Req → Resp | Margin required for a hypothetical market order: request `[u8 side][str symbol][f64 volume][f64 price]` (side `0`=Buy, `1`=Sell); success response `[f64 margin]` with status `1`, or status `-1` on rejection. |
| `39` | `CMD_ORDER_SEND_BATCH` | Req → Resp | Batch order submission (cap 64): request `[u32 count]([u16 entry_len][CMD_ORDER_SEND payload])×count`; success response `[u32 count]([u16 result_len][104-byte Mt5TradeResult or empty on preflight rejection])×count` with status `1`, or status `-1` on batch framing/cap error. |
| `40` | `CMD_BOOK_GET` | Req → Resp | One-shot DOM snapshot: request `[str symbol]`; success response `[u32 count][level x count]` where each level is `[i32 book_type][f64 price][f64 volume][f64 volume_real]` (28 bytes), `book_type` `1` = buy/bid side, `2` = sell/ask side. Status `1` on success, `-1` on rejection. |
| `41` | `CMD_KILL_SWITCH` | Req → Resp | Runtime kill switch control and status query. Request: `[u8 action][optional str reason]` where action `0`=Query, `1`=Disable, `2`=Enable, `3`=Trip. Success response: `[u8 state][u64 orders_blocked][str reason]` with status `1`, where state `0`=Disabled, `1`=Enabled, `2`=Tripped. Status `-1` on rejection. |

---

## 4. Capability Bitmask

The EA advertises supported optional features as a `uint32` capability bitmask followed by a `uint32` protocol version in the `CMD_INIT` success response. The Rust client reads both during the handshake, rejects missing or mismatched protocol versions, and verifies required capabilities are present.

| Bit | Value | Constant | Feature |
| :-: | :---: | :--- | :--- |
| 0 | `1` | `CAP_ORDER_CHECK` | `CMD_ORDER_CHECK` (36) |
| 1 | `2` | `CAP_ORDER_CALC` | `CMD_ORDER_CALC_MARGIN` (37), `CMD_ORDER_CALC_PROFIT` (38) |
| 2 | `4` | `CAP_BATCH` | `CMD_ORDER_SEND_BATCH` (39) |
| 3 | `8` | `CAP_BOOK_GET` | `CMD_BOOK_GET` (40) |
| 4 | `16` | `CAP_KILL_SWITCH` | `CMD_KILL_SWITCH` (41) runtime kill switch |
| 5 | `32` | `CAP_CLOSE_BY` | `CMD_ORDER_CLOSE_BY` (42) / `position_by` |
| 6 | `64` | `CAP_TRADE_FIELDS_V2` | Extended `CMD_ORDER_SEND` trailing fields |
| 7 | `128` | `CAP_EXTENDED_IDEMPOTENCY` | Canonical full-request fingerprint on idempotent resends |
| 8 | `256` | `CAP_SPLIT_PIPE` | Optional MQL5 Service command pipe on `<pipe>_cmd`; base supported mask remains `255` |

---

### Async order submission (`order_send_async`)

`CMD_ORDER_SEND` supports fire-and-forget submission by setting header status bit `0x1` (`PIPE_FLAG_ORDER_ASYNC`). The EA submits via MQL5 `OrderSendAsync` and returns the pipe `request_id` immediately, without awaiting the broker fill. The EA thread is not blocked while the broker processes the request.

The broker outcome is reported through the trade-event stream (`TRADE_TRANSACTION_REQUEST` / `TRADE_TRANSACTION_DEAL_ADD` / `TRADE_TRANSACTION_ORDER_ADD`) and correlated out of band — by `PacketHdr.request_id` echoed on `EVENT_TRADE`, by `Mt5TradeResult.request_id`, or by `client_order_id`. `Mt5Client::order_send_async` validates `OrderRequest::validate()` locally before transmitting. Before calling `OrderSendAsync`, the EA atomically checks the `client_order_id` against the bounded in-flight table and reserves a slot keyed by the pipe `request_id`, rebinding it to `res.request_id` after submission. A duplicate `client_order_id` or full table is rejected definitively before any broker request is sent. The reservation is rolled back only on definitive immediate rejection (`OrderSendAsync` returning `false`), while accepted or uncertain outcomes remain tracked for correlation via `TRADE_TRANSACTION_REQUEST`. Every EA-side async rejection (preflight validation, kill-switch/risk block, duplicate/full in-flight table, immediate `OrderSendAsync` failure, or terminal `TRADE_TRANSACTION_REQUEST` rejection) emits an `EVENT_TRADE` (`WTX_REQUEST`) carrying `PacketHdr.request_id` and the MT5 `retcode` so callers do not hang until timeout.

Internal in-flight lifecycle tracking runs independently of the trade-event delivery subscription and pipe connectivity: unsubscribing from trade events does not disable reservation cleanup. A reservation is released exactly once on a confirmed terminal outcome — definitive request rejection, order-state completion, cancellation, rejection, or expiry, or cumulative `DEAL_ADD` volume reaching the requested volume (full fill). Intermediate events such as `ORDER_ADD`, partial `DEAL_ADD` fills, and `ORDER_DELETE` without an observable terminal state keep the reservation active. A missing result times out into `UnknownExecutionState` and the caller must reconcile broker state before retrying.

This does **not** make the broker faster; it frees the EA thread. Pipe frame formats are unchanged and `PROTOCOL_VERSION = 10` is preserved.

---

## 5. Push Event Types (`kind = PKT_EVENT`)

| Event Type ID | Constant | Packed Struct | Size | Description |
| :---: | :--- | :--- | :---: | :--- |
| `1` | `EVENT_TICK` | `Mt5TickEvent` | 88 B | Real-time price quote emitted from `OnTick()`. |
| `2` | `EVENT_TRADE` | `Mt5TradeEvent` | 176 B | Trade transaction emitted from `OnTradeTransaction()`. |
| `3` | `EVENT_BOOK` | `Mt5BookEvent` | 72 B | Market Depth update emitted from `OnBookEvent()`. |
| `4` | `EVENT_BAR` | `Mt5BarEvent` | 96 B | Closed bar notification emitted on candle boundary. |

---

## 6. Authoritative Packed Struct Layouts (`#pragma pack(push, 1)`)

All structs are packed with 1-byte alignment. Struct sizes are compile-time asserted in Rust and matched by the MQL5 wire helpers.

### Fixed-width strings

The fixed `char[32]` symbol and comment fields in wire structs are 32-byte arrays, not
32-character strings. The EA zero-fills each field and copies at most 31 bytes, leaving room
for a NUL terminator; values longer than that are truncated. Rust decoders read through the
first NUL, decode invalid UTF-8 lossily, and trim surrounding whitespace.

Order comments sent by the Rust client are limited to 31 UTF-8 bytes and truncated at a
character boundary. When a `client_order_id` is present, the comment begins with
`cid:<13 Crockford-base32 characters>`; when free text is also present, it follows a colon
and is truncated to fit within the 31-byte limit.

### `PacketHdr` (16 bytes)
```c
typedef struct {
    uint32_t length;      // [0..3] Payload length in bytes (excludes this header)
    uint8_t  kind;        // [4]    0=Request, 1=Response, 2=Event
    uint8_t  _pad;        // [5]    Reserved padding
    uint16_t id;          // [6..7] Command ID or Event Type
    int32_t  status;      // [8..11] <0 error, 0 empty success, 1 success, >1 rates count
    uint32_t request_id;  // [12..15] Request correlation ID
} PacketHdr;
```

### `CMD_ACCOUNT` response payload (protocol v10+, minimum 167 bytes)

The account response starts with a packed 151-byte numeric prefix, followed by
four length-prefixed UTF-8 strings (`[u32 len][bytes]`, no NUL terminator):
`name`, `server`, `currency`, `company`. Booleans are one byte (`0` or `1`).
All offsets are byte offsets from the start of the payload; multi-byte values
are little-endian and unaligned.

```text
offset  size  field                type
  0      8    login                int64
  8      4    trade_mode           int32   ENUM_ACCOUNT_TRADE_MODE
 12      8    leverage             double  ACCOUNT_LEVERAGE
 20      4    limit_orders         int32
 24      4    margin_so_mode       int32   ENUM_ACCOUNT_STOPOUT_MODE
 28      1    trade_allowed        uint8
 29      1    trade_expert         uint8
 30      4    margin_mode          int32   ENUM_ACCOUNT_MARGIN_MODE
 34      4    currency_digits      int32
 38      1    fifo_close           uint8
 39      8    balance              double
 47      8    credit               double
 55      8    profit               double  broker-reported floating P/L
 63      8    equity               double
 71      8    margin               double
 79      8    margin_free          double
 87      8    margin_level         double  broker-reported margin level %
 95      8    margin_so_call       double
103      8    margin_so_so          double
111      8    margin_initial        double
119      8    margin_maintenance    double
127      8    assets               double
135      8    liabilities          double
143      8    commission_blocked   double
151     ...  name                 string  [u32 len][UTF-8 bytes]
 ...    ...  server               string  [u32 len][UTF-8 bytes]
 ...    ...  currency             string  [u32 len][UTF-8 bytes]
 ...    ...  company              string  [u32 len][UTF-8 bytes]
```

The minimum payload size is 167 bytes (151-byte prefix + four 4-byte string
lengths); clients must reject truncated payloads and payloads with trailing
bytes. `profit` and `margin_level` are the direct broker/terminal values and
may be zero when the broker does not report a value.

### `CMD_SYM_INFO` response payload (protocol v10+, minimum 617 bytes)

The symbol response starts with the packed 569-byte `Mt5SymInfo` numeric prefix
(84 official MT5 symbol fields in declaration order), followed by twelve
length-prefixed UTF-8 strings (`[u32 len][bytes]`, no NUL terminator) in this
order: `category`, `currency_base`, `currency_profit`, `currency_margin`,
`bank`, `description`, `exchange`, `formula`, `isin`, `name`, `page`, `path`.
Booleans are one byte (`0` or `1`); all multi-byte values are little-endian and
unaligned. The minimum payload size is 617 bytes (569-byte prefix + twelve
4-byte string lengths). Clients must reject truncated payloads and payloads
with trailing bytes.

### `CMD_SYMBOLS_GET` response payload (protocol v10+)

The request payload is `u32 page`, `u32 page_size`; the response `status` is
the total symbol count. The response payload is a sequence of entries:

```text
repeat until payload exhausted:
    u32 payload_len              // 617 <= payload_len
    byte payload[payload_len]    // identical layout to CMD_SYM_INFO response
```

Each entry payload must itself be a complete wide symbol payload; truncated
frames and trailing bytes are rejected.

### `Mt5SymInfo` (569-byte numeric prefix, protocol v10+)

The numeric prefix is followed by the twelve length-prefixed strings described
above. It replaces the 76-byte v7 layout; all 84 official symbol numeric
properties are packed in official MetaTrader 5 `symbol_info()` order:

```text
offset  size  field                             type
  0   1   custom                           uint8
  1   4   chart_mode                       int32
  5   1   select                           uint8
  6   1   visible                          uint8
  7   8   session_deals                    int64
 15   8   session_buy_orders               int64
 23   8   session_sell_orders              int64
 31   8   volume                           int64
 39   8   volumehigh                       int64
 47   8   volumelow                        int64
 55   8   time                             int64
 63   4   digits                           int32
 67   4   spread                           int32
 71   1   spread_float                     uint8
 72   4   ticks_bookdepth                  int32
 76   4   trade_calc_mode                  int32
 80   4   trade_mode                       int32
 84   8   start_time                       int64
 92   8   expiration_time                  int64
100   4   trade_stops_level                int32
104   4   trade_freeze_level               int32
108   4   trade_exemode                    int32
112   4   swap_mode                        int32
116   4   swap_rollover3days               int32
120   1   margin_hedged_use_leg            uint8
121   4   expiration_mode                  int32
125   4   filling_mode                     int32
129   4   order_mode                       int32
133   4   order_gtc_mode                   int32
137   4   option_mode                      int32
141   4   option_right                     int32
145   8   bid                              double
153   8   bidhigh                          double
161   8   bidlow                           double
169   8   ask                              double
177   8   askhigh                          double
185   8   asklow                           double
193   8   last                             double
201   8   lasthigh                         double
209   8   lastlow                          double
217   8   volume_real                      double
225   8   volumehigh_real                  double
233   8   volumelow_real                   double
241   8   option_strike                    double
249   8   point                            double
257   8   trade_tick_value                 double
265   8   trade_tick_value_profit          double
273   8   trade_tick_value_loss            double
281   8   trade_tick_size                  double
289   8   trade_contract_size              double
297   8   trade_accrued_interest           double
305   8   trade_face_value                 double
313   8   trade_liquidity_rate             double
321   8   volume_min                       double
329   8   volume_max                       double
337   8   volume_step                      double
345   8   volume_limit                     double
353   8   swap_long                        double
361   8   swap_short                       double
369   8   margin_initial                   double
377   8   margin_maintenance               double
385   8   session_volume                   double
393   8   session_turnover                 double
401   8   session_interest                 double
409   8   session_buy_orders_volume        double
417   8   session_sell_orders_volume       double
425   8   session_open                     double
433   8   session_close                    double
441   8   session_aw                       double
449   8   session_price_settlement         double
457   8   session_price_limit_min          double
465   8   session_price_limit_max          double
473   8   margin_hedged                    double
481   8   price_change                     double
489   8   price_volatility                 double
497   8   price_theoretical                double
505   8   price_greeks_delta               double
513   8   price_greeks_theta               double
521   8   price_greeks_gamma               double
529   8   price_greeks_vega                double
537   8   price_greeks_rho                 double
545   8   price_greeks_omega               double
553   8   price_sensitivity                double
561   8   basis                            double
569+      strings (12 x [u32 len][UTF-8 bytes]): category, currency_base,
          currency_profit, currency_margin, bank, description, exchange,
          formula, isin, name, page, path
```

### `Mt5TickEvent` (88 bytes)
```c
typedef struct {
    char     symbol[32];  // [0..31]  Null-terminated symbol name
    int64_t  time_msc;    // [32..39] Timestamp in milliseconds (UTC)
    double   bid;         // [40..47] Current bid price
    double   ask;         // [48..55] Current ask price
    double   last;        // [56..63] Last trade price
    uint64_t volume;      // [64..71] Volume of last trade
    uint32_t flags;       // [72..75] Tick flags (TICK_FLAG_*)
    int32_t  _pad;        // [76..79] Alignment padding
    uint64_t event_seq;   // [80..87] Per-stream monotonic event sequence (assigned at enqueue, 1-based per session)
} Mt5TickEvent;
```

### `Mt5TradeEvent` (176 bytes)
```c
typedef struct {
    uint64_t deal;             // [0..7]   Deal ticket (0 if not a deal)
    uint64_t order;            // [8..15]  Order ticket
    uint64_t position;         // [16..23] Position ticket
    int64_t  time;             // [24..31] Execution timestamp in seconds (UTC)
    int32_t  trans_type;       // [32..35] MT5 ENUM_TRADE_TRANSACTION_TYPE
    int32_t  order_type;       // [36..39] MT5 ENUM_ORDER_TYPE
    double   price;            // [40..47] Execution price
    double   volume;           // [48..55] Executed volume
    double   sl;               // [56..63] Stop loss price
    double   tp;               // [64..71] Take profit price
    char     symbol[32];       // [72..103] Symbol name
    char     comment[32];      // [104..135] Trade comment
    int32_t  deal_entry;       // [136..139] MT5 ENUM_DEAL_ENTRY (0=In, 1=Out, etc.)
    int32_t  deal_type;        // [140..143] MT5 ENUM_DEAL_TYPE (0=Buy, 1=Sell)
    uint64_t deal_magic;       // [144..151] Magic number
    uint64_t deal_position_id; // [152..159] Position identifier
    int32_t  deal_reason;      // [160..163] MT5 ENUM_DEAL_REASON
    int32_t  retcode;          // [164..167] MT5 TRADE_RETCODE_* on WTX_REQUEST (0 otherwise)
    uint64_t event_seq;        // [168..175] Per-stream monotonic event sequence (assigned at enqueue, 1-based per session)
} Mt5TradeEvent;
```

### `Mt5BookEvent` (72 bytes)
```c
typedef struct {
    char     symbol[32];  // [0..31]  Symbol name
    int64_t  time_msc;    // [32..39] Millisecond timestamp
    int32_t  book_type;   // [40..43] 1 = Buy (Bid), 2 = Sell (Ask)
    int32_t  _pad;        // [44..47] Alignment padding
    double   price;       // [48..55] Price level
    double   volume;      // [56..63] Volume at price level
    uint64_t event_seq;   // [64..71] Per-stream monotonic event sequence (1-based per session)
} Mt5BookEvent;
```

### `Mt5BarEvent` (96 bytes)
```c
typedef struct {
    char     symbol[32];  // [0..31]  Symbol name
    int64_t  time;        // [32..39] Bar open timestamp in seconds (UTC)
    double   open;        // [40..47] Open price
    double   high;        // [48..55] High price
    double   low;         // [56..63] Low price
    double   close;       // [64..71] Close price
    int64_t  volume;      // [72..79] Bar volume
    int32_t  timeframe;   // [80..83] MT5 ENUM_TIMEFRAMES
    int32_t  spread;      // [84..87] Spread in points
    uint64_t event_seq;   // [88..95] Per-stream monotonic event sequence (1-based per session)
} Mt5BarEvent;
```

### `Mt5Rate` (60 bytes)
```c
typedef struct {
    int64_t time;         // [0..7]   Bar open timestamp (UTC seconds)
    double  open;         // [8..15]  Open price
    double  high;         // [16..23] High price
    double  low;          // [24..31] Low price
    double  close;        // [32..39] Close price
    int64_t volume;       // [40..47] Tick volume
    int32_t spread;       // [48..51] Spread in points
    int64_t real_volume;  // [52..59] Real trade volume
} Mt5Rate;
```

### `Mt5Tick` (52 bytes)
```c
typedef struct {
    int64_t   time;     // [0..7]   Timestamp in seconds (UTC)
    int64_t   time_msc; // [8..15]  Timestamp in milliseconds (UTC)
    double    bid;      // [16..23] Bid price
    double    ask;      // [24..31] Ask price
    double    last;     // [32..39] Last deal price
    uint64_t  volume;   // [40..47] Last deal volume
    uint32_t  flags;    // [48..51] Tick flags
    double    volume_real; // [52..59] Last tick real volume
} Mt5Tick;
```

### `Mt5TradeResult` (104 bytes)
```c
typedef struct {
    uint32_t retcode;          // [0..3]    MT5 trade retcode (e.g. 10009 = TRADE_RETCODE_DONE)
    uint64_t deal;             // [4..11]   Deal ticket (0 if pending)
    uint64_t order;            // [12..19]  Order ticket
    uint64_t position;         // [20..27]  Position ticket (resolved via DEAL_POSITION_ID)
    double   volume;           // [28..35]  Executed volume
    double   price;            // [36..43]  Execution price
    double   bid;              // [44..51]  Bid price at execution time
    double   ask;              // [52..59]  Ask price at execution time
    char     comment[32];      // [60..91]  Execution comment from broker (NUL-padded)
    uint64_t request_id;       // [92..99]  Request ID echoed from trade request
    uint32_t retcode_external; // [100..103] External return code from broker/server
} Mt5TradeResult;
```

### `Mt5Position` (184 bytes)
```c
typedef struct {
    uint64_t ticket;         // [0..7]   Position ticket
    int64_t  time;           // [8..15]  Position open time (UTC seconds)
    int32_t  position_type;  // [16..19] 0 = Buy, 1 = Sell
    uint64_t magic;          // [20..27] Magic number
    double   volume;         // [28..35] Current volume
    double   price_open;     // [36..43] Open price
    double   sl;             // [44..51] Stop Loss price
    double   tp;             // [52..59] Take Profit price
    double   price_current;  // [60..67] Current market price
    double   profit;         // [68..75] Current floating profit
    double   swap;           // [76..83] Cumulative swap
    char     symbol[32];     // [84..115] Symbol name
    char     comment[32];    // [116..147] Position comment
} Mt5Position;
```

### `Mt5Order` (244 bytes)
```c
typedef struct {
    uint64_t ticket;          // [0..7]     Order ticket
    int64_t  time_setup;      // [8..15]    Setup time (UTC seconds)
    int64_t  time_setup_msc;  // [16..23]   Setup time (UTC milliseconds)
    int64_t  time_done;       // [24..31]   Completion time (UTC seconds, 0 while working)
    int64_t  time_done_msc;   // [32..39]   Completion time (UTC milliseconds)
    int64_t  time_expiration; // [40..47]   Expiration time (UTC seconds, 0 for GTC)
    int32_t  order_type;      // [48..51]   ENUM_ORDER_TYPE (BuyLimit, etc.)
    int32_t  type_time;       // [52..55]   ENUM_ORDER_TYPE_TIME
    int32_t  type_filling;    // [56..59]   ENUM_ORDER_TYPE_FILLING
    int32_t  state;           // [60..63]   ENUM_ORDER_STATE
    uint64_t magic;           // [64..71]   Magic number
    uint64_t position_id;     // [72..79]   Linked position identifier
    uint64_t position_by_id;  // [80..87]   Opposite position identifier
    int32_t  reason;          // [88..91]   ENUM_ORDER_REASON
    double   volume_initial;  // [92..99]   Requested initial volume
    double   volume_current;  // [100..107] Remaining active volume
    double   price_open;      // [108..115] Desired trigger price
    double   sl;              // [116..123] Stop Loss price
    double   tp;              // [124..131] Take Profit price
    double   price_current;   // [132..139] Current market price
    double   price_stoplimit; // [140..147] Stop-limit trigger price
    char     symbol[32];      // [148..179] Symbol name
    char     comment[32];     // [180..211] Order comment
    char     external_id[32]; // [212..243] External system identifier
} Mt5Order;
```

### `Mt5Deal` (204 bytes)
```c
typedef struct {
    uint64_t ticket;       // [0..7]   Deal ticket
    uint64_t order;        // [8..15]  Order ticket that generated this deal
    uint64_t position_id;  // [16..23] Position identifier
    int64_t  time;         // [24..31] Deal execution timestamp (UTC seconds)
    int64_t  time_msc;     // [32..39] Deal execution timestamp (UTC milliseconds)
    int32_t  deal_type;    // [40..43] 0 = Buy, 1 = Sell
    int32_t  entry;        // [44..47] 0 = In, 1 = Out, 2 = InOut, 3 = OutBy
    uint64_t magic;        // [48..55] Magic number
    double   volume;       // [56..63] Deal volume
    double   price;        // [64..71] Execution price
    double   commission;   // [72..79] Broker commission
    double   swap;         // [80..87] Overnight swap
    double   profit;       // [88..95] Closed trade profit
    double   fee;          // [96..103] Deal fee
    int32_t  reason;       // [104..107] ENUM_DEAL_REASON
    char     symbol[32];   // [108..139] Symbol name
    char     comment[32];  // [140..171] Deal comment
    char     external_id[32]; // [172..203] External deal reference
} Mt5Deal;
```

---

## 7. Client Order ID & Wire Tokens

To achieve idempotent order submissions without exceeding MT5's 31-byte order-comment limit:

- **Token Format:** `cid:<13 Crockford-base32 characters>`.
- **Character Set:** `0-9` and uppercase `A-Z` excluding `I`, `L`, `O`, `U`.
- **Comment Capacity:** The `cid:` prefix and 13-character token use 17 bytes. If free text is appended, a colon uses one more byte, leaving at most 13 bytes for that text.
- **Attribution:** The EA embeds the wire token into the order comment. On fills, partial executions, and closes, the token propagates to MT5 deal history and `OnTradeTransaction()`, allowing attribution of broker events to the client order manager.

### Canonical Request Fingerprint

A `client_order_id` is an idempotency *lookup key*, not part of the execution identity. To prevent a caller from reusing the same ID with different risk parameters and silently receiving the original execution, every tracked order carries a canonical request fingerprint:

```
v1|symbol=<SYMBOL>|type=<TYPE>|volume=<VOL>|price=<PRICE>|sl=<SL>|tp=<TP>|
stop_limit=<STOP_LIMIT>|comment=<COMMENT>|deviation=<DEV>|expiration=<EXP>|
magic=<MAGIC>|filling=<FILLING>|time=<TYPE_TIME>|position=<POSITION>|
position_by=<POSITION_BY>|trade_action=<TRADE_ACTION>
```

- Decimal fields are fixed at 8 digits (`{:.8}`) so Rust and MQL5 reproduce identical strings.
- Symbol is uppercased before formatting.
- `deviation` defaults to `10` when unset; `expiration`, `magic`, `position`, `position_by` default to `0`.
- Optional fields (`type_filling`, `type_time`, `trade_action`) use their wire code when set, `0` when absent.
- `comment` is the raw free-text comment — the `client_order_id` wire token is **not** included, since the ID is already the lookup key.

The fingerprint is persisted in `TrackedOrder` and compared in `OrderManager::check_idempotency_and_magic()`. On the EA side, `BuildOrderFingerprint()` in `Orders_Cache.mqh` produces the identical string and is stored with each cached execution; `FindHistoricalExecution()` additionally validates stop loss and take profit against broker history before accepting a replay. Incoming raw SL/TP values are snapped to the symbol tick grid with the same rounding direction used on submission before comparison with broker-stored stops, while the request fingerprint remains based on the raw request values. When a cached fingerprint differs from the incoming request, the bridge returns `ClientOrderIdConflict` and refuses to replay — matching MT5 semantics where each order is independently accepted or rejected.

---

## 8. Buffer Limits & Constraints

| Parameter | Value | Location | Description |
| :--- | :---: | :--- | :--- |
| `MAX_FRAME_BYTES` | 1,048,576 B (1 MB) | Rust & EA | Upper bound on single framed packet size. |
| `MAX_EVENT_QUEUE` | 8,192 | Rust client | Per-lane bounded queue capacity (bulk: ticks/book; priority: trades/bars). New events are dropped when a lane is full. |
| `TICK_QUEUE_CAPACITY` | 2,048 | EA | Internal tick queue capacity. |
| `TRADE_QUEUE_CAPACITY` | 512 | EA | Internal trade transaction queue capacity. |
| `InpTimerIntervalMs` | 1 ms | EA default | EA timer loop polling frequency. |
| `InpMaxRequestsPerTimer` | 64 | EA default | Maximum requests drained per timer tick. |
| `InpMaxTimerBudgetUs` | 5,000 µs | EA default | Execution time cap per timer tick to prevent UI starvation. |
| `InpEnforceMagicNumber` | `true` | EA default | Rejects trades where magic does not match EA configuration. |
| `InpRequireStopLoss` | `true` | EA default | Rejects orders without a stop loss (`sl = 0`) unless disabled. |
