# Python API Reference

`mt5-bridge-py` provides PyO3 bindings for `mt5-bridge`, exposing a synchronous `Client`, an asynchronous `AsyncClient` (Tokio-backed), and a multi-terminal `Mt5Manager` to Python. All connect directly over Windows Named Pipes to the `mt5_bridge.mq5` Expert Advisor running inside MetaTrader 5.

Install with pip:

```bash
pip install mt5-bridge-py
```

Before installing, make sure the `mt5_bridge.mq5` Expert Advisor is compiled and attached to a chart in MT5 — see [Install the Expert Advisor](../getting-started/install-ea.md). For full installation details including Wine setup and cross-compilation, see [Quick Start — Python](../getting-started/quickstart-python.md) → Step 2.

---

## Quick Start

```python
import os
import mt5_bridge_py as mb

# Connect using the pipe secret token
client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])

# Account information
acct = client.account_info()
print(f"Balance: {acct.balance}, Equity: {acct.equity}")

# Symbol tick
tick = client.symbol_tick("EURUSD")
print(f"Bid: {tick.bid}, Ask: {tick.ask}, Spread: {tick.spread()}")

# Historical bars (M5, last 24h)
import time
now = int(time.time())
bars = client.copy_bars("EURUSD", "M5", now - 86400, now)
print(f"{len(bars)} bars")

client.shutdown()
```

---

## Data Classes

All classes support field get/set via `pyo3(get, set)` and can be constructed from Python:

| Class | Constructor | Key Fields |
| :--- | :--- | :--- |
| `PyAccountInfo` | `PyAccountInfo(balance=0.0, equity=0.0, margin=0.0, margin_free=0.0, leverage=0.0, currency="", *, ...)` | `login`, `trade_mode`, `leverage`, `limit_orders`, `margin_so_mode`, `trade_allowed`, `trade_expert`, `margin_mode`, `currency_digits`, `fifo_close`, `balance`, `credit`, `profit`, `equity`, `margin`, `margin_free` (alias `free_margin`), `margin_level`, `margin_so_call`, `margin_so_so`, `margin_initial`, `margin_maintenance`, `assets`, `liabilities`, `commission_blocked`, `name`, `server`, `currency`, `company` |
| `PySymbolInfo` | `PySymbolInfo()` | All 96 official `symbol_info()` fields: `custom`, `chart_mode`, `select`, `visible`, `session_*`, `volume*`, `time`, `digits`, `spread`, `spread_float`, `ticks_bookdepth`, `trade_*`, `swap_*`, `margin_*`, `expiration_*`, `filling_mode`, `order_*`, `option_*`, `bid*`, `ask*`, `last*`, `volume_real`, `point`, `price_*`, `basis`, and `category`, `currency_base`, `currency_profit`, `currency_margin`, `bank`, `description`, `exchange`, `formula`, `isin`, `name`, `page`, `path`; legacy read/write aliases `symbol`, `tick_value`, `tick_size`, `lot_step`, `min_lot`, `max_lot` |
| `PyTick` | `PyTick()` | `symbol`, `time_msc`, `time`, `bid`, `ask`, `last`, `volume`, `volume_real`, `flags`, `event_seq` |
| `PyBar` | `PyBar(time, open, high, low, close, volume)` | `time`, `open`, `high`, `low`, `close`, `volume` |
| `PyPingResult` | `PyPingResult(server_time_secs, protocol, monotonic_microseconds, rtt_us)` | `server_time_secs`, `protocol`, `monotonic_microseconds`, `rtt_us` |
| `PyBridgeStats` | `PyBridgeStats()` | `uptime_secs`, `requests_total`, `tick_drops`, `trade_drops`, `book_drops`, `bar_drops`, `tick_queue_depth`, `trade_queue_depth`, `last_error`, `protocol`, `latency_p50_us`, `latency_p95_us`, `latency_p99_us` |
| `PyTradeResult` | `PyTradeResult(retcode, deal, order, position, volume, price, bid, ask, comment, request_id, retcode_external)` | `retcode`, `deal`, `order`, `position`, `volume`, `price`, `bid`, `ask`, `comment`, `request_id`, `retcode_external` |
| `PyPosition` | `PyPosition()` | `ticket`, `time`, `position_type`, `magic`, `volume`, `price_open`, `stop_loss`, `take_profit`, `price_current`, `profit`, `swap`, `symbol`, `comment`, `identifier`, `reason`, `time_msc`, `time_update`, `time_update_msc` |
| `PyWorkingOrder` | `PyWorkingOrder()` | `ticket`, `time_setup`, `time_setup_msc`, `time_done`, `time_done_msc`, `time_expiration`, `order_type`, `type_time`, `type_filling`, `state`, `magic`, `position_id`, `position_by_id`, `reason`, `volume_initial`, `volume_current`, `price_open`, `stop_loss`, `take_profit`, `price_current`, `price_stoplimit`, `symbol`, `comment`, `external_id` |
| `PyHistoryOrder` | `PyHistoryOrder()` | Same 24 order fields as `PyWorkingOrder`, with `state` identifying filled, canceled, expired, or rejected historical orders |
| `PyDeal` | `PyDeal()` | `ticket`, `order`, `position_id`, `time`, `time_msc`, `direction`, `entry`, `magic`, `volume`, `price`, `commission`, `swap`, `profit`, `fee`, `reason`, `symbol`, `comment`, `external_id` |
| `PyCalendarEvent` | `PyCalendarEvent()` | `id`, `time`, `country`, `currency`, `importance`, `title`, `actual`, `forecast`, `previous` |
| `PyEvent` | `PyEvent(event_type, payload)` | `event_type` (u16), `payload` (bytes) |
| `PyTerminalInfo` | `PyTerminalInfo()` | `community_account`, `community_connection`, `connected`, `dlls_allowed`, `trade_allowed`, `tradeapi_disabled`, `email_enabled`, `ftp_enabled`, `notifications_enabled`, `mqid`, `build`, `maxbars`, `codepage`, `ping_last`, `community_balance`, `retransmission`, `company`, `name`, `language`, `path`, `data_path`, `commondata_path`, `server_time_convention`, `server_utc_offset_seconds`, `convert_to_utc` |
| `PyVersionInfo` | `PyVersionInfo()` | `build`, `mql_build`, `release_date` |
| `SessionConfig` | `SessionConfig(initial_backoff_ms=100, max_backoff_ms=10000, backoff_factor=2.0, max_reconnect_attempts=None)` | `initial_backoff_ms`, `max_backoff_ms`, `backoff_factor`, `max_reconnect_attempts` |
| `SessionStateStream` | Returned by `client.session_state_stream()` | `current`, `latest()`, `recv(timeout_ms=None)`, `try_recv()`, `wait_ready(timeout_ms=None)` |
| `AsyncSessionStateStream` | Returned by `async_client.session_state_stream()` | `current`, `latest()`, `recv(timeout_ms=None)`, `try_recv()`, `wait_ready(timeout_ms=None)`, `async for` |
| `DisconnectSubscription` | Returned by `client.subscribe_disconnect()` | `recv(timeout_ms=None)`, `try_recv()` |
| `AsyncDisconnectSubscription` | Returned by `async_client.subscribe_disconnect()` | `recv(timeout_ms=None)`, `try_recv()`, `async for` |
| `ConflatedTickSubscription` | Returned by `reconnecting_client.subscribe_conflated_ticks(symbol)` | `symbol`, `latest()`, `recv(timeout_ms=None)`, `try_recv()`, `async for` |
| `PositionBook` | Returned by `reconnecting_client.position_book()` | `open_positions`, `closed_positions`, `has_unknown`, `get(ticket)` |
| `BookPosition` | Entry in `PositionBook.open_positions` / `closed_positions` | `position_ticket`, `magic`, `symbol`, `direction`, `volume`, `state`, `stop_loss`, `take_profit`, `entry_price`, `average_entry_price`, `realized_profit`, `deals`, `exit_price`, `exit_time`, `exit_reason` |
| `BookDeal` | Entry in `BookPosition.deals` | `deal_ticket`, `order_ticket`, `position_ticket`, `time`, `entry`, `direction`, `volume`, `price`, `reason`, `comment` |
| `BookLevel` | `BookLevel(price=0.0, volume=0.0)` | `price`, `volume` |
| `SymbolExposure` | `SymbolExposure()` | `symbol`, `buy_volume`, `sell_volume`, `net_volume` |
| `DailyPnL` | `DailyPnL()` | `day`, `realized`, `unrealized`, `total` |
| `Drawdown` | `Drawdown()` | `peak_equity`, `trough_equity`, `max_drawdown`, `max_drawdown_pct` |
| `WinRate` | `WinRate()` | `total_trades`, `winning_trades`, `losing_trades`, `win_rate` |
| `PortfolioAnalyticsReport` | `PortfolioAnalyticsReport()` | `exposure_by_symbol` (`list[SymbolExposure]`), `daily_pnl` (`list[DailyPnL]`), `drawdown` (`Drawdown`), `realized_pnl`, `unrealized_pnl`, `total_pnl`, `win_rate` (`WinRate`) |
| `BookSnapshot` | `BookSnapshot(symbol="", time_msc=0, bids=None, asks=None)` | `symbol`, `time_msc`, `bids` (`list[BookLevel]`), `asks` (`list[BookLevel]`); `imbalance(levels)`, `weighted_mid()` |
| `BookStream` | `BookStream(symbol, throttle_ms=100)` | `on_event(event)`, `snapshot(time_msc)`, `maybe_emit(time_msc)`, `reset()`, `bid_levels`, `ask_levels` |
| `WalConfig` | `WalConfig()` | `max_wal_entries`, `max_wal_bytes`, `sync_intent`, `migrate_legacy_json`; builders `with_max_entries`, `with_max_bytes`, `with_sync_intent`, `with_migrate_legacy_json` |
| `WalOrderStore` | `WalOrderStore(path, config=None)` | Durable write-ahead-log order store; `save`, `load`, `record_intent`, `record_update`, `prune`, `flush`, `verify`, `path` |
| `WalVerifyReport` | Returned by `WalOrderStore.verify()` | `valid`, `valid_end`, `file_len`, `discarded_bytes`, `entries_count` |
| `RetryPolicy` | `RetryPolicy(max_attempts=3, initial_ms=100, max_ms=5000, jitter=0.2)` | `max_attempts`, `initial_ms`, `max_ms`, `jitter`; `should_retry(err)`, `backoff_delay_ms(retry_no)` |
| `FillModel` | `FillModel.Immediate` / `FillModel.NextTick` / `FillModel.BarClose` | Fill model variants for `DryRunConfig` |
| `DryRunConfig` | `DryRunConfig(fill_model=FillModel.Immediate, initial_balance=10000.0, slippage_bps=0.0, default_fill_price=1.0)` | `fill_model`, `initial_balance`, `slippage_bps`, `default_fill_price` |
| `DryRunBackend` | `DryRunBackend(config=None)` | Synthetic paper-trading backend; `tick`, `bar`, `price`, `account`, `positions`, `pending_orders`, `deals`, `order_send`, `order_close_with_magic`, `order_modify_with_magic` |
| `ReplayOrder` | `ReplayOrder(client_order_id="", symbol="", order_type="buy", ...)` | `client_order_id`, `symbol`, `order_type`, `volume`, `price`, `stop_loss`, `take_profit`, `filled`, `fill_price`, `fill_time` |
| `ReplayInput` | `ReplayInput(orders=None)` | `orders` (`list[ReplayOrder]`); `add(order)`, `len()`, `is_empty()` |
| `ReplayBackend` | `ReplayBackend(input)` | Replays recorded orders; `next()`, `remaining()`, `is_finished()`, `account()`, `positions`, `pending_orders`, `deals`, `order_send`, `order_close_with_magic`, `order_modify_with_magic` |

### Data Class Methods

- `PyWorkingOrder` exposes all 24 official MT5 order fields; `order_type` is one of `buy`, `sell`, `buy_limit`, `sell_limit`, `buy_stop`, or `sell_stop`.
- `PyHistoryOrder` exposes the same 24 official MT5 order fields for historical orders; `state` carries the MT5 order state (for example filled, canceled, expired, or rejected).
- `PyAccountInfo` fields follow the official MT5 account fields. `profit` and `margin_level` are direct broker-reported float attributes (the old `profit()` and `margin_level()` methods were replaced by these fields). `free_margin` is a read/write property alias for `margin_free`.
- `PyTick.spread()` -> float (ask - bid)
- `PyTick.mid()` -> float ((ask + bid) / 2)
- `PyBar.mid()` -> float
- `PyBar.typical_price()` -> float
- `PyBar.range()` -> float
- `PyBar.is_bullish()` -> bool
- `PyPingResult.__repr__` -> str
- `PyTradeResult.is_success()` -> bool
- `PyTradeResult.is_filled()` -> bool
- `PyTradeResult.is_placed()` -> bool
- `PyTradeResult.description()` -> str
- `PyCalendarEvent.is_released()` -> bool (True if actual is set)
- `PyEvent.__repr__` -> str
- `PyTerminalInfo.server_time_convention` -> str: active server-time convention ("fixed", "new_york_dst", "europe_dst"); `PyTerminalInfo.server_utc_offset_seconds` -> int: active server-to-UTC offset in seconds (0 when UTC conversion is disabled); `PyTerminalInfo.convert_to_utc` -> bool: whether history timestamps are converted to UTC (`InpConvertToUTC` on the EA)
- `PyVersionInfo.__repr__` -> str
- `RetryPolicy.should_retry(err)` -> bool: `True` only for transmission failures and retcodes classified as definitively not executed (requires `RetcodeClass`). Unknown execution outcomes (`ExecutionUnknown`), unresolved unknown orders, risk rejections (`RiskRejected`), and preflight rejections (`PreflightRejected`) are never retried.
- `RetryPolicy.backoff_delay_ms(retry_no)` -> int: deterministic capped exponential backoff delay (milliseconds) for `retry_no` (1-indexed); runtime jitter is applied on top.

---

## Sync Client

`Client` is the synchronous Python client. Each `Client` owns an independent Windows Named Pipe connection directly in Rust (use `Client.connect_with_pipe` or `Mt5Manager` for multiple terminals).

### Connection

| Method | Description |
| :--- | :--- |
| `Client()` | Connect using `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE`; when neither is set the secret is empty (requires `InpRequireSecret = false` on the EA) |
| `Client.connect_with_secret(secret: str)` | Class method — connect with pipe secret token (recommended); an empty token falls back to `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE` |
| `Client.connect(login, password, server)` | Class method — connect with terminal cross-checks; `password` is the pipe secret (`InpPipeSecret`), and non-zero `login` / non-empty `server` must match the account/server already attached to the terminal |
| `Client.connect_with_pipe(pipe_name, secret=None, login=0, password="", server="")` | Class method — connect directly to a named pipe (`secret` takes precedence over `password`; both are pipe secrets) |
| `client.is_alive()` | Returns `True` if the transport pipe is connected |
| `client.pipe_name()` | Returns the active named pipe name (or `None`) |
| `client.shutdown()` | Gracefully disconnect |

> **Pipe authentication, not broker login:** The Expert Advisor attaches to an already logged-in MT5 terminal. Never pass your live broker account password to `connect` or `connect_with_pipe`; pass the shared `InpPipeSecret` token instead, or use `connect_with_secret(secret)`. Setting `login`/`server` only validates that the client is talking to the expected terminal account and broker.

### Client Types: `Client` vs `AsyncClient` vs `ReconnectingClient` vs `Mt5Manager`

| | `Client` | `AsyncClient` | `ReconnectingClient` | `Mt5Manager` |
|---|---|---|---|---|
| **Interface** | Synchronous (blocking) | Async (Tokio-backed, never blocks event loop) | Async, supervised with auto-reconnect | Multi-terminal manager |
| **Best for** | Simple scripts, blocking workflows | Asyncio apps, non-blocking I/O | Production bots needing auto-reconnect | Multiple terminals/accounts in one process |
| **Reconnect** | Manual | Manual | Automatic with exponential backoff | Manual per terminal |
| **Event streaming** | Callbacks + polling | Async iterator `client.events()` | Built-in conflated subscriptions | Per-terminal handles |
| **Priority scheduling** | No | No | Yes (P1 trading > P2 market data > P3 bulk) | No |
| **Tick conflation** | No | No | Yes (per-symbol watch channel) | No |


### Session Lifecycle

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.session_state()` | `LifecycleState` | Current lifecycle state (`Starting`, `Connecting`, `Syncing`, `Reconciling`, `Ready`, `Degraded`, `Stopped`) |
| `client.is_ready()` | `bool` | `True` when the session is `Ready` |
| `client.is_session_ready()` | `bool` | Alias for `is_ready()` |
| `client.session_state_stream()` | `SessionStateStream` | Stream of lifecycle state changes (`current`, `latest()`, `recv(timeout_ms=None)`, `try_recv()`, `wait_ready(timeout_ms=None)`) |
| `client.wait_ready(timeout_ms=5000)` | `None` | Block until `Ready`; raises `TimeoutError` on timeout. Pass `timeout_ms=None` for no timeout |
| `client.subscribe_disconnect()` | `DisconnectSubscription` | Subscribe to pipe disconnect notifications (`recv(timeout_ms=None)`, `try_recv()`) |

**Lifecycle states:** `Starting` → `Connecting` → `Syncing` → `Reconciling` → `Ready`. On pipe disconnect the session transitions to `Degraded`; on `shutdown()` it transitions to `Stopped`.

Example:

```python
import os
client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
client.wait_ready(2000)
print(client.session_state())  # LifecycleState.Ready
client.shutdown()
```

For full lifecycle streaming examples (`session_state_stream()`, `subscribe_disconnect()`, async iteration), see [Streaming](../guides/streaming.md) → Session Lifecycle Streams.

### Market Data

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.ping()` | `PyPingResult` | Raw broker server time, protocol, RTT |
| `client.stats()` | `PyBridgeStats` | Bridge uptime, requests, drops, latency percentiles over completed request/response round trips (populated by the `metrics` feature); client-side local metrics, not queried from the EA |
| `client.account_info()` | `PyAccountInfo` | Full account info (settings, balances, margin, broker details) |
| `client.terminal_info()` | `PyTerminalInfo` | Terminal status, capabilities, connectivity, build, ping, and paths |
| `client.version()` | `PyVersionInfo` | Terminal build, MQL5/EA build, and EA compilation date |
| `client.symbol_info(symbol)` | `PySymbolInfo` | Contract specs |
| `client.symbol_tick(symbol)` | `PyTick` | Latest quote |
| `client.symbols_total()` | `int` | Total symbols |
| `client.symbols_page(page, page_size)` | `list[PySymbolInfo]` | Paged symbol list |
| `client.symbols(group=None)` | `list[PySymbolInfo]` | Full symbol list, optionally filtered by a group glob mask (e.g. `"*USD*,!*EUR*"`) |
| `client.symbols_get(group=None)` | `list[PySymbolInfo]` | Official-MT5-compatible alias for `symbols(group=...)` |
| `client.copy_bars(symbol, timeframe, from, to)` | `list[PyBar]` | OHLCV bars (M1–D1, etc.) |
| `client.copy_rates_range(symbol, timeframe, from, to)` | `list[Rate]` | Raw MT5 rates with `spread` and `real_volume` (alias `copy_rates`) |
| `client.copy_rates_from(symbol, timeframe, date_from, count)` | `list[Rate]` | Up to `count` raw MT5 rates ending at or before `date_from` (UTC seconds) |
| `client.copy_rates_from_pos(symbol, timeframe, start_pos, count)` | `list[Rate]` | Up to `count` raw MT5 rates starting at bar index `start_pos` (`0` = current bar) |
| `client.copy_ticks_from(symbol, date_from, count, flags=COPY_TICKS_ALL)` | `list[PyTick]` | Up to `count` historical ticks starting from `date_from` (UTC seconds) |
| `client.copy_ticks_range(symbol, date_from, date_to, flags=COPY_TICKS_ALL)` | `list[PyTick]` | Historical ticks within `[date_from, date_to]` (UTC seconds), auto-chunked |
| `client.copy_bars_np(symbol, timeframe, from, to)` | `Any` | Bars as a 48-byte NumPy structured array, or dict of typed `array.array` columns if NumPy is unavailable |
| `client.copy_rates_np(symbol, timeframe, from, to)` | `Any` | Raw rates as a 60-byte NumPy structured array, or dict of typed `array.array` columns if NumPy is unavailable |
| `client.copy_rates_chunked_np(symbol, timeframe, start, end, chunk_bars=2000)` | `Any` | Chunked raw rates in the same NumPy/columnar format |
| `client.copy_rates_chunked_detailed(symbol, timeframe, start, end, chunk_bars=2000)` | `HistoryResult` | Chunked raw rates with completeness state, `.to_numpy()`, `.to_columns()`, `.to_arrow()`, and `.to_pandas()` |

### Account & History

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.positions()` | `list[PyPosition]` | Open positions |
| `client.pending_orders()` | `list[PyWorkingOrder]` | Working pending orders |
| `client.deals(from_, to, magic=None, symbol=None, group=None, ticket=None, position=None)` | `list[PyDeal]` | Completed trade deals in a time range, optionally filtered by magic, symbol, symbol group mask, deal ticket, or position id; a ticket or position filter searches all available history, and results are paged automatically |
| `client.portfolio_analytics(from_, to, magic=None, symbol=None, group=None, ticket=None, position=None)` | `PortfolioAnalyticsReport` | Portfolio analytics: exposure by symbol, daily P&L, drawdown, realized/unrealized/total P&L, win rate from open positions and completed deals in `[from_, to]` |
| `client.history_deals_total(from_, to)` | `int` | Number of completed trade deals in a UTC time range |
| `client.history_orders(from_, to, group=None, ticket=None, position=None)` | `list[PyHistoryOrder]` | Historical orders (filled, canceled, expired, rejected), optionally filtered by group mask, ticket, or position id |
| `client.history_orders_total(from_, to)` | `int` | Number of historical orders in a UTC time range |
| `client.calendar_events(from, to)` | `list[PyCalendarEvent]` | Economic calendar events |
| `client.calendar_countries()` | `list[str]` | Calendar countries |

### Subscriptions

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.subscribe_ticks(symbol)` | `bool` | Subscribe to push ticks |
| `client.unsubscribe_ticks(symbol)` | `None` | Unsubscribe ticks |
| `client.subscribe_trade()` | `bool` | Subscribe to trade transactions |
| `client.unsubscribe_trade()` | `None` | Unsubscribe trades |
| `client.subscribe_book(symbol)` | `bool` | Subscribe to Level II depth |
| `client.unsubscribe_book(symbol)` | `None` | Unsubscribe book |
| `client.subscribe_bars(symbol, timeframe)` | `bool` | Subscribe to closed-bar push |
| `client.unsubscribe_bars(symbol, timeframe)` | `None` | Unsubscribe bars |

### Depth of Book (Level II)

`BookStream` assembles depth-of-book levels from pushed `BookEvent`s into a
`BookSnapshot` with imbalance and weighted-mid metrics:

```python
import os
import mt5_bridge_py as mb

client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
client.subscribe_book("EURUSD")

stream = mb.BookStream("EURUSD", throttle_ms=100)
sub = client.book_subscription("EURUSD")

# Drain a few events into the stream and snap the book.
for _ in range(5):
    ev = sub.recv(timeout_ms=1000)
    if ev is not None:
        stream.on_event(ev)

snap = stream.snapshot(ev.time_msc)
print(f"imbalance(5) = {snap.imbalance(5):+.3f}")
print(f"weighted_mid = {snap.weighted_mid():.5f}")
print(f"bids = {[(l.price, l.volume) for l in snap.bids]}")
print(f"asks = {[(l.price, l.volume) for l in snap.asks]}")

client.unsubscribe_book("EURUSD")
client.shutdown()
```

- `imbalance(levels)` returns `(bid_volume - ask_volume) / (bid_volume + ask_volume)`
  across the first `levels` levels of each side (`+1.0` bid-only, `-1.0`
  ask-only, `0.0` balanced or empty).
- `weighted_mid()` returns the volume-weighted mid price across the top level
  of each side, weighting each side's price by the opposing side's volume.

### Symbol Selection

| Method | Description |
| :--- | :--- |
| `client.symbol_select(symbol, enable)` | Select/deselect symbol in Market Watch |

### Trading

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.order_send(symbol, order_type, volume, price, sl=0.0, tp=0.0, comment="", deviation=None, expiration=None, magic=None, client_order_id=None, type_filling=None, stop_limit=0.0, type_time=None, position=None, position_by=None, trade_action=None)` | `PyTradeResult` | Market or pending order. `type_filling` in {FOK, IOC, RETURN} / FillingMode / int 0-2; `None` lets the EA auto-select via `GetSymbolFillingMode`. `type_time` in {gtc, day, specified, specified_day} / OrderTypeTime / int 0-3; `None` defaults to GTC, or SPECIFIED when `expiration` is set. `stop_limit` is the trigger price for stop-limit orders; `position` and `position_by` are position tickets forwarded to `MqlTradeRequest`. `trade_action` in {"deal", "close_by"} / TradeAction / int 1 or 6; `None` defaults to DEAL. CLOSE_BY closes a position by an opposite one (hedging) and requires both `position` and `position_by`. order_type in {buy, sell, buy_limit, sell_limit, buy_stop, sell_stop, buy_stop_limit, sell_stop_limit} |
| `client.order_send_batch(requests)` | `list[PyTradeResult]` | Submit up to 64 orders in a single pipe round-trip. `requests` is a list of dicts with keys matching `order_send` (`symbol`, `order_type`, `volume`, and optional `price`, `sl`, `tp`, etc.). |
| `client.order_close(ticket)` | `PyTradeResult` | Close position / cancel pending order |
| `client.order_close_with_magic(ticket, magic)` | `PyTradeResult` | Close with magic-number ownership check |
| `client.order_modify(ticket, sl_mode, sl, tp_mode, tp)` | `PyTradeResult` | Modify SL/TP (modes: keep, clear, set) |
| `client.order_modify_with_magic(ticket, magic, sl_level, tp_level)` | `PyTradeResult` | Modify with magic check (keep, clear, set:<price>) |
| `client.order_calc_margin(action, symbol, volume, price)` | `float` | Margin required for a hypothetical market order (`action` in {"buy", "sell"} / ORDER_TYPE_BUY / ORDER_TYPE_SELL / int 0 or 1). Rejects non-market types. |
| `client.order_check(action, symbol, volume, price)` | `PyOrderCheckResult` | Dry-run pre-trade check: retcode, balance, equity, profit, margin, margin_free, margin_level, comment (`action` in {"buy", "sell"} / ORDER_TYPE_BUY / ORDER_TYPE_SELL / int 0 or 1). Rejects non-market types. |
| `client.calculate_lot_size(symbol, risk_percent, stop_distance, balance)` | `float` | Position size for a given risk percentage and stop distance. Risks `risk_percent` of `balance` against a stop `stop_distance` price units away; result is rounded down to the nearest valid lot step (never exceeding intended risk) and clamped to `[min_lot, max_lot]`. Returns `0.0` for invalid inputs. |
| `client.kill_switch_status()` | `KillSwitchStatus` | Query the runtime kill switch state, orders blocked count, and reason. |
| `client.kill_switch_set(state, reason="")` | `None` | Set the runtime kill switch state (`"disabled"`/`"enabled"`/`"tripped"` or `KillSwitchState.*`). Optional reason string. |

MT5 order comments are limited to 31 bytes. Comments longer than the limit are truncated at a UTF-8 character boundary.

> Stop-loss policy: `order_send` defers stop-loss enforcement to the EA's `InpRequireStopLoss` input (default `true`), which rejects orders without a stop loss. Strategies that manage their own protection externally can set `InpRequireStopLoss = false` on the EA.

Order enums and constants are exposed at both the package root and `mt5_bridge_py.constants`:

- `OrderType` / `ORDER_TYPE_*` — order type (`buy`, `sell`, `buy_limit`, ... or `OrderType.*` / int `0`-`5`).
- `FillingMode` / `FILLING_MODE_*` — `FOK` (`0`), `IOC` (`1`), `RETURN` (`2`).
- `OrderTypeTime` / `ORDER_TIME_*` — `GTC` (`0`), `DAY` (`1`), `SPECIFIED` (`2`), `SPECIFIED_DAY` (`3`). `order_send`/`submit_order` accept the enum, its int code, or a case-insensitive string (`"gtc"`, `"day"`, `"specified"`, `"specified_day"`).
- `TradeAction` / `TRADE_ACTION_*` — `DEAL` (`1`), `CLOSE_BY` (`6`). `order_send`/`submit_order` accept the enum, its int code, or a case-insensitive string (`"deal"`, `"close_by"`). `None` defaults to `DEAL`.

---

## Compatibility Layer (`mt5_bridge_py.compat`)

`mt5_bridge_py.compat` is a drop-in compatibility layer that mirrors the official MetaQuotes `MetaTrader5` package API. It lets existing MT5 Python automation run against `mt5_bridge_py` with minimal changes: replace `import MetaTrader5 as mt5` with `from mt5_bridge_py import compat`.

### Connection

| Function | Returns | Description |
| :--- | :--- | :--- |
| `compat.initialize(login=0, password="", server="", path=None, timeout=60000, portable=False, secret=None, client=None)` | `bool` | Connect to MT5 via a `Client`. If `client` is supplied (e.g. from `mt5_bridge_py.testing.connect_fake()`) it is used directly for offline/fake-pipe testing. Returns `True`; raises `Mt5Error` on failure. |
| `compat.initialize_async(login=0, password="", server="", secret=None)` | `None` | Initialize an `AsyncClient` for the async API. |
| `compat.shutdown()` | `None` | Close the module-level connection. |

### Market data

| Function | Returns | Description |
| :--- | :--- | :--- |
| `compat.symbol_info(symbol)` | namedtuple `SymbolInfo` | All 96 official `symbol_info()` fields as a namedtuple. |
| `compat.symbols_get(group=None)` | `list[SymbolInfo]` | All symbols, optionally filtered by a group glob mask. |
| `compat.symbol_select(symbol, enable)` | `None` | Add/remove a symbol from Market Watch. |
| `compat.copy_rates_from_pos(symbol, timeframe, start_pos, count)` | `list[Rate]` | Up to `count` rates starting at bar index `start_pos`. |
| `compat.copy_rates_from(symbol, timeframe, date_from, count)` | `list[Rate]` | Up to `count` rates ending at or before `date_from`. |
| `compat.copy_rates_range(symbol, timeframe, date_from, date_to)` | `list[Rate]` | Rates within `[date_from, date_to]` (UTC seconds). |
| `compat.copy_rates(symbol, timeframe, date_from, date_to)` | `list[Rate]` | Alias for `copy_rates_range`. |
| `compat.copy_ticks_from(symbol, date_from, count, flags=3)` | `list[Tick]` | Up to `count` ticks from `date_from`. |
| `compat.copy_ticks_range(symbol, date_from, date_to, flags=3)` | `list[Tick]` | Ticks within `[date_from, date_to]`. |

### Trading

| Function | Returns | Description |
| :--- | :--- | :--- |
| `compat.positions_get(symbol=None, group=None, ticket=None)` | `list[Position]` | Open positions as namedtuples with official field names (`price_open`, `sl`, `tp`, `price_current`, `profit`, ...). |
| `compat.positions_total()` | `int` | Number of open positions. |
| `compat.orders_get(symbol=None, group=None, ticket=None)` | `list[WorkingOrder]` | Pending orders. |
| `compat.orders_total()` | `int` | Number of active pending orders. |
| `compat.history_deals_get(date_from, date_to, symbol=None, group=None, ticket=None, position=None)` | `list[Deal]` | Completed deals in a UTC range. |
| `compat.history_orders_get(date_from, date_to, group=None, ticket=None, position=None)` | `list[HistoryOrder]` | Historical orders in a UTC range. |
| `compat.order_send(request)` | namedtuple `TradeResult` | Send an order from an official-MT5-style request dict (`action`, `type`, `symbol`, `volume`, `price`, `sl`, `tp`, ...). |
| `compat.order_check(request)` | `PyOrderCheckResult` | Dry-run pre-trade check from a request dict. |
| `compat.order_calc_margin(action, symbol, volume, price)` | `float` | Margin required for a hypothetical market order. |
| `compat.order_calc_profit(action, symbol, volume, open_price, close)` | `float` | Profit for a hypothetical market order. |
| `compat.calculate_lot_size(symbol, risk_percent, stop_distance, balance)` | `float` | Position size for a given risk percentage and stop distance. Risks `risk_percent` of `balance` against a stop `stop_distance` price units away; result is rounded down to the nearest valid lot step (never exceeding intended risk) and clamped to `[min_lot, max_lot]`. Returns `0.0` for invalid inputs. |

### Account & terminal

| Function | Returns | Description |
| :--- | :--- | :--- |
| `compat.account_info()` | namedtuple `AccountInfo` | Account info as a namedtuple (`login`, `balance`, `equity`, `margin_free`, ...). |
| `compat.terminal_info()` | namedtuple `TerminalInfo` | Terminal status (`connected`, `build`, `trade_allowed`, ...). |
| `compat.version()` | namedtuple `VersionInfo` | Terminal/EA build and release date. |
| `compat.last_error()` | `tuple[int, str]` | `(code, message)` of the most recent bridge error. |

### Large history & NumPy

| Function | Returns | Description |
| :--- | :--- | :--- |
| `compat.copy_rates_chunked(symbol, timeframe, start, end, chunk_bars=2000)` | `list[Rate]` | Rates in chunks to bypass the single-call bar limit. |
| `compat.copy_rates_np(symbol, timeframe, date_from, date_to)` | `Any` | Rates as a NumPy structured array (or column dict without NumPy). |
| `compat.copy_rates_from_pos_np(symbol, timeframe, start_pos, count)` | `Any` | Rates-from-pos as a NumPy structured array. |

### Constants

`TRADE_ACTION_DEAL`, `TRADE_ACTION_PENDING`, `TRADE_ACTION_SLTP`, `TRADE_ACTION_MODIFY`, `TRADE_ACTION_REMOVE`, `TRADE_ACTION_CLOSE_BY` mirror the official `MetaTrader5` action constants.

### Example

```python
import mt5_bridge_py as mb
from mt5_bridge_py import compat

compat.initialize(secret="test")
info = compat.symbol_info("EURUSD")
rates = compat.copy_rates_from_pos("EURUSD", mb.TIMEFRAME_H1, 0, 100)
result = compat.order_send({
    "action": compat.TRADE_ACTION_DEAL,
    "type": mb.ORDER_TYPE_BUY,
    "symbol": "EURUSD",
    "volume": 0.1,
    "price": 1.0850,
    "sl": 1.0800,
    "tp": 1.0900,
})
compat.shutdown()
```

For offline testing without a live terminal, pass a fake client:

```python
from mt5_bridge_py import compat, testing

client = testing.connect_fake()
compat.initialize(client=client)
# ... use compat functions ...
compat.shutdown()
```

> **Feature requirement:** `testing.connect_fake()`, `testing.connect_fake_async()`, and `testing.connect_fake_reconnecting()` require the `testing` feature. It is always enabled in the published `mt5-bridge-py` wheel, but if you build from source with `maturin build --features` you must include `testing` (e.g. `--features testing`). The Rust crate's `testing` module is also gated behind the `testing` feature (not in default features).

---

## AsyncClient

`AsyncClient` wraps `Mt5Client` in an Arc with a Tokio runtime, running blocking calls on `spawn_blocking`. All market-data and trading methods are async.

### Connection

| Method | Description |
| :--- | :--- |
| `AsyncClient()` | Connect using `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE`; when neither is set the secret is empty (requires `InpRequireSecret = false` on the EA) |
| `AsyncClient.connect_with_secret(secret)` | Class method — connect with pipe secret token (recommended); an empty token falls back to `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE` |
| `AsyncClient.connect(login, password, server)` | Class method — connect using the pipe secret in `password` and optional terminal cross-checks in `login`/`server` |
| `await client.shutdown()` | Disconnect |

### Async Session Lifecycle

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.session_state()` | `LifecycleState` | Current lifecycle state |
| `client.is_ready()` / `client.is_session_ready()` | `bool` | `True` when the session is `Ready` |
| `client.session_state_stream()` | `AsyncSessionStateStream` | Async stream of lifecycle state changes (`current`, `latest()`, `recv(timeout_ms=None)`, `try_recv()`, `wait_ready(timeout_ms=None)`, `async for`) |
| `await client.wait_ready(timeout_ms=5000)` | `None` | Block until `Ready`; raises `TimeoutError` on timeout. Pass `timeout_ms=None` for no timeout |
| `client.subscribe_disconnect()` | `AsyncDisconnectSubscription` | Subscribe to pipe disconnect notifications (`recv(timeout_ms=None)`, `try_recv()`, `async for`) |

### Async Market Data & Trading

| Method | Returns | Description |
| :--- | :--- | :--- |
| `await client.ping()` | `PyPingResult` | Raw broker server time, protocol, RTT |
| `await client.version()` | `PyVersionInfo` | Terminal build, MQL5/EA build, and EA compilation date |
| `await client.stats()` | `PyBridgeStats` | Bridge stats |
| `await client.account_info()` | `PyAccountInfo` | Account info |
| `await client.symbol_info(symbol)` | `PySymbolInfo` | Contract specs |
| `await client.symbol_tick(symbol)` | `PyTick` | Latest quote |
| `await client.symbols(group=None)` | `list[PySymbolInfo]` | Full symbol list with optional group glob mask |
| `await client.symbols_get(group=None)` | `list[PySymbolInfo]` | Alias for `symbols(group=...)` |
| `await client.copy_bars(symbol, timeframe, from, to)` | `list[PyBar]` | OHLCV bars |
| `await client.copy_rates_range(symbol, timeframe, from, to)` | `list[Rate]` | Raw rates with `spread` and `real_volume` (alias `copy_rates`) |
| `await client.copy_rates_from(symbol, timeframe, date_from, count)` | `list[Rate]` | Up to `count` raw rates ending at or before `date_from` (UTC seconds) |
| `await client.copy_rates_from_pos(symbol, timeframe, start_pos, count)` | `list[Rate]` | Up to `count` raw rates starting at bar index `start_pos` (`0` = current bar) |
| `await client.copy_ticks_from(symbol, date_from, count, flags=COPY_TICKS_ALL)` | `list[PyTick]` | Up to `count` historical ticks starting from `date_from` (UTC seconds) |
| `await client.copy_ticks_range(symbol, date_from, date_to, flags=COPY_TICKS_ALL)` | `list[PyTick]` | Historical ticks within `[date_from, date_to]` (UTC seconds), auto-chunked |
| `await client.copy_bars_np(symbol, timeframe, from, to)` | `Any` | Bars as a 48-byte NumPy structured array or dict of typed `array.array` columns |
| `await client.copy_rates_np(symbol, timeframe, from, to)` | `Any` | Raw rates as a 60-byte NumPy structured array or dict of typed `array.array` columns |
| `await client.copy_rates_chunked_np(symbol, timeframe, start, end, chunk_bars=2000)` | `Any` | Chunked raw rates in the same NumPy/columnar format |
| `await client.copy_rates_chunked_detailed(symbol, timeframe, start, end, chunk_bars=2000)` | `HistoryResult` | Chunked raw rates with completeness state, `.to_numpy()`, `.to_columns()`, `.to_arrow()`, and `.to_pandas()` |
| `await client.deals(from_, to, magic=None, symbol=None, group=None, ticket=None, position=None)` | `list[PyDeal]` | Completed trade deals with optional magic, symbol, group, ticket, or position filters |
| `await client.history_deals_total(from_, to)` | `int` | Number of completed trade deals in a UTC time range |
| `await client.history_orders(from_, to, group=None, ticket=None, position=None)` | `list[PyHistoryOrder]` | Historical orders with optional group, ticket, or position filters |
| `await client.history_orders_total(from_, to)` | `int` | Number of historical orders in a UTC time range |
| `await client.order_send(...)` | `PyTradeResult` | Place order (same params as sync) |
| `await client.order_send_batch(requests)` | `list[PyTradeResult]` | Submit up to 64 orders in a single pipe round-trip (same dict schema as sync) |
| `await client.order_close(ticket)` | `PyTradeResult` | Close position |
| `await client.order_modify(ticket, sl_mode, sl, tp_mode, tp)` | `PyTradeResult` | Modify SL/TP |
| `await client.order_calc_margin(action, symbol, volume, price)` | `float` | Margin required for a hypothetical market order (`action` in {"buy", "sell"} / ORDER_TYPE_BUY / ORDER_TYPE_SELL / int 0 or 1). Rejects non-market types. |
| `await client.order_check(action, symbol, volume, price)` | `PyOrderCheckResult` | Dry-run pre-trade check: retcode, balance, equity, profit, margin, margin_free, margin_level, comment (`action` in {"buy", "sell"} / ORDER_TYPE_BUY / ORDER_TYPE_SELL / int 0 or 1). Rejects non-market types. |
| `await client.calculate_lot_size(symbol, risk_percent, stop_distance, balance)` | `float` | Position size for a given risk percentage and stop distance. Risks `risk_percent` of `balance` against a stop `stop_distance` price units away; result is rounded down to the nearest valid lot step (never exceeding intended risk) and clamped to `[min_lot, max_lot]`. Returns `0.0` for invalid inputs. |
| `await client.kill_switch_status()` | `KillSwitchStatus` | Query the runtime kill switch state, orders blocked count, and reason. |
| `await client.kill_switch_set(state, reason="")` | `None` | Set the runtime kill switch state (`"disabled"`/`"enabled"`/`"tripped"` or `KillSwitchState.*`). Optional reason string. |

### NumPy & namedtuple outputs

- `copy_bars_np`, `copy_rates_np`, and `copy_rates_chunked_np` return writable NumPy structured arrays when `numpy` is installed. Bars use six fields in 48 bytes; rates use eight fields in 60 bytes (`time`, `open`, `high`, `low`, `close`, `tick_volume`, `spread`, `real_volume`).
- If `numpy` is unavailable, these methods and `HistoryResult.to_numpy()` return a dict mapping field names to native typed `array.array` columns. Bars use `q` for `time` and `d` for prices/volume; rates use `q` for timestamps/volumes, `d` for prices, and `i` for `spread`. `HistoryResult.to_columns()` always returns this columnar dict, regardless of NumPy availability.
- `PyTick`, `PyBar`, `Rate`, and `TickEvent` expose `.as_namedtuple()` for per-record namedtuple compatibility.

### Arrow / pandas outputs

- `HistoryResult.to_arrow()` returns a PyArrow `Table` with one column per rate field (`time`, `open`, `high`, `low`, `close`, `tick_volume`, `spread`, `real_volume`) using `int64`/`float64`/`int32` types.
- `HistoryResult.to_pandas()` returns a pandas `DataFrame` built from the Arrow table.
- Module-level `mb.rates_to_arrow(rates)` and `mb.ticks_to_arrow(ticks)` convert a list of `Rate` / `PyTick` objects into a PyArrow `Table` (tick schema adds `symbol`, `time_msc`, `time`, `bid`, `ask`, `last`, `volume`, `volume_real`, `flags`, `event_seq`).
- All of these require `pyarrow` (and `pandas` for `to_pandas()`); they raise `ImportError` with a clear message when unavailable.

### Event System

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.register_event_callback(cb)` | `int` | Register Python callable (event_type: int, payload: bytes) -> None invoked on each streamed event |
| `client.poll_event(timeout_ms)` | `Optional[PyEvent]` | Poll for next event; None on timeout |
| `client.events_dropped_total()` | `int` | Client event queue dropped-event count |
| `client.get_orphan_count()` | `int` | Orphaned events held in the client queue |
| `async for event in client.events(): ...` | `PyEvent` | Async event stream (yields PyEvent) |

### Example: Async Event Streaming

See [Streaming](../guides/streaming.md) → Python Event Streaming for the full async event streaming example.

### Cancellation and Interpreter Shutdown Semantics

Cancelling an `asyncio` task that is awaiting an async binding cancels only the Python await. It does **not** cancel the underlying Rust or broker operation, which may still complete after the cancelled task returns `CancelledError`.

- **`AsyncClient` trading and data operations:** blocking work runs on Tokio's blocking pool and continues if the await is cancelled. For orders, pass an explicit `client_order_id`; resubmitting the same `client_order_id` is an idempotent replay while the EA cache retains it, and the final broker state can be queried with `positions()`, `pending_orders()`, `deals()`, `history_orders()`, or `history_deals_total()`.
- **`ReconnectingClient` operations:** the gateway actor continues processing queued commands after the Python await is cancelled. Orders submitted through `submit_order` remain tracked in the internal `OrderManager`. Pass an explicit `client_order_id` and query `await rc.get_order(client_order_id)` or `await rc.export_orders()` for the recorded state, then call `await rc.reconcile()` to verify against broker state before retrying or submitting follow-up operations.
- **Stream waits:** cancelling an await on a stream receive or wait method detaches only the Python await. Subscription objects, buffered events, and session state remain owned by the client or gateway; create a fresh receive call after re-synchronizing state.
- **Synchronous calls (`Client`, `TerminalHandle`, `Mt5Manager`, `OrderManager`, `SharedOrderManager`):** these methods are not awaitables and cannot be cancelled by cancelling an `asyncio` task. They run to completion or timeout; use explicit `client_order_id` values and reconciliation when their broker outcome is uncertain.
- **Interpreter shutdown:** abandoning an `AsyncClient` or `ReconnectingClient` with outstanding operations does not guarantee the in-flight broker request was cancelled. Prefer awaiting `shutdown()` during orderly teardown. Process exit lets in-flight Tokio blocking work unwind without panicking, but it is not a cancellation boundary; broker-side completion still follows the same reconciliation rules as cancellation.

### Concurrent Multi-Terminal Dispatch (`Mt5Manager`)

- **Sync (`Client` / `TerminalHandle` / `Mt5Manager`):** Blocking Named Pipe I/O methods release the Python GIL (`py.detach`), so `concurrent.futures.ThreadPoolExecutor` calls against separate terminals execute in parallel.
- **Async (`AsyncClient` / `AsyncTerminalHandle` / `Mt5Manager.*_async`):** Async methods offload blocking Named Pipe I/O onto Tokio's `spawn_blocking` pool and `.await` completion, so `asyncio.gather(...)` dispatches across multiple terminals concurrently without blocking the Python event loop.

| Method | Returns | Description |
| :--- | :--- | :--- |
| `Mt5Manager()` | `Mt5Manager` | Create an empty multi-terminal manager |
| `mgr.connect(id, pipe_name="mt5bridge", secret=None, login=0, password="", server="")` | `TerminalHandle` | Connect to a terminal synchronously |
| `mgr.connect_with_config(TerminalConfig(id, pipe_name, secret=None, ...))` | `TerminalHandle` | Connect using a `TerminalConfig` |
| `await mgr.connect_async(id, pipe_name="mt5bridge", secret=None, ...)` | `AsyncTerminalHandle` | Connect asynchronously (with `async` feature) |
| `await mgr.connect_with_config_async(TerminalConfig(...))` | `AsyncTerminalHandle` | Async `TerminalConfig` connect |
| `mgr.get(id)` / `mgr.get_async(id)` | `Optional[Handle]` | Look up a connected terminal handle |
| `mgr.list()` / `mgr.statuses()` | `list[str]` / `list[TerminalStatus]` | Connected IDs and live statuses |
| `mgr.disconnect(id)` / `mgr.disconnect_all()` | `bool` / `int` | Disconnect one or all terminals (also `*_async`) |

```python
import asyncio
from concurrent.futures import ThreadPoolExecutor
import mt5_bridge_py as mb

# Async: concurrent multi-terminal order dispatch via asyncio.gather
async def trade_both_async():
    mgr = mb.Mt5Manager()
    h1, h2 = await asyncio.gather(
        mgr.connect_async("term1", pipe_name="mt5bridge", secret=os.environ["MT5_PIPE_SECRET"]),
        mgr.connect_async("term2", pipe_name="mt5bridge_2", secret=os.environ["MT5_PIPE_SECRET"]),
    )
    t1, t2 = await asyncio.gather(h1.symbol_tick("EURUSD"), h2.symbol_tick("EURUSD"))
    r1, r2 = await asyncio.gather(
        h1.order_send("EURUSD", "buy", 0.01, t1.ask, sl=round(t1.ask - 0.005, 5), comment="t1"),
        h2.order_send("EURUSD", "buy", 0.01, t2.ask, sl=round(t2.ask - 0.005, 5), comment="t2"),
    )
    await asyncio.gather(h1.order_close(r1.order), h2.order_close(r2.order))
    await mgr.disconnect_all_async()

# Sync: concurrent multi-terminal calls via ThreadPoolExecutor (GIL released)
def trade_both_sync():
    mgr = mb.Mt5Manager()
    h1 = mgr.connect("term1", pipe_name="mt5bridge", secret=os.environ["MT5_PIPE_SECRET"])
    h2 = mgr.connect("term2", pipe_name="mt5bridge_2", secret=os.environ["MT5_PIPE_SECRET"])
    with ThreadPoolExecutor(max_workers=2) as pool:
        f1 = pool.submit(h1.account_info)
        f2 = pool.submit(h2.account_info)
        print(f1.result(), f2.result())
    mgr.disconnect_all()
```

---

## Supervised Reconnecting Client (`ReconnectingClient`)

`ReconnectingClient` is an async-only, supervised client backed by `Mt5Gateway`. It automatically reconnects with exponential backoff on pipe disconnect, serializes commands by priority (P1 trading > P2 market data > P3 bulk history), and conflates ticks per symbol (slow consumers receive only the newest quote).

### Connection

| Class Method | Description |
| :--- | :--- |
| `ReconnectingClient.connect_with_secret(secret, *, strategy_magic=..., initial_backoff_ms=100, max_backoff_ms=10000, backoff_factor=2.0, max_reconnect_attempts=None, config=None)` | Connect with pipe secret |
| `ReconnectingClient.connect(login, password, server, *, ...)` | Connect with terminal cross-checks |
| `ReconnectingClient.connect_with_pipe(pipe_name, secret=None, login=0, password="", server="", *, ...)` | Connect directly to a named pipe |
| `ReconnectingClient.connect_fake(*, balance=10000, equity=10000, currency="USD", reject_retcode=None, disconnect_on_order_send=False, execute_before_disconnect=False, order_delay_ms=0, strategy_magic=..., initial_backoff_ms=100, max_backoff_ms=10000, backoff_factor=2.0, max_reconnect_attempts=None, config=None)` | Test-only: connect to a fake EA server |

`testing.connect_fake_reconnecting(...)` is also available as a test helper.

### SessionConfig

| Attribute | Default | Description |
| :--- | :--- | :--- |
| `initial_backoff_ms` | `100` | Initial reconnect backoff in milliseconds (must be > 0) |
| `max_backoff_ms` | `10000` | Maximum reconnect backoff in milliseconds (must be >= initial_backoff_ms) |
| `backoff_factor` | `2.0` | Exponential backoff multiplier (must be finite and >= 1.0) |
| `max_reconnect_attempts` | `None` | Maximum reconnect attempts (`None` = unlimited) |

Invalid values raise `ValueError`. A `SessionConfig` instance can be passed as `config=` to any connect classmethod.

### Lifecycle

| Method | Returns | Description |
| :--- | :--- | :--- |
| `rc.state()` / `rc.lifecycle_state()` / `rc.session_state()` | `LifecycleState` | Current lifecycle state |
| `rc.is_ready()` / `rc.is_session_ready()` | `bool` | `True` when `Ready` |
| `rc.state_stream()` / `rc.session_state_stream()` | `AsyncSessionStateStream` | Async stream of lifecycle state changes |
| `await rc.wait_ready(timeout_ms=None)` | `None` | Block until `Ready`; `None` timeout means no timeout |
| `await rc.shutdown()` | `None` | Shut down supervisor and wait for actor task to exit |

### Operations

| Method | Returns | Description |
| :--- | :--- | :--- |
| `await rc.account_info()` | `PyAccountInfo` | Account info |
| `await rc.terminal_info()` | `PyTerminalInfo` | Terminal info |
| `await rc.version()` | `PyVersionInfo` | Terminal build, MQL5/EA build, and EA compilation date |
| `await rc.ping()` | `None` | Ping |
| `await rc.positions(magic=None, symbol=None)` | `list[PyPosition]` | Open positions |
| `await rc.pending_orders(magic=None, symbol=None)` | `list[PyWorkingOrder]` | Working pending orders |
| `await rc.deals(from_, to, magic=None, symbol=None)` | `list[PyDeal]` | Completed trade deals |
| `await rc.reconcile()` | `PyReconciliationReport` | Reconcile broker state |
| `await rc.get_order(client_order_id)` | `PyTrackedOrder \| None` | Look up a locally tracked order by client order ID without querying the broker |
| `await rc.export_orders()` | `list[PyTrackedOrder]` | Export all locally tracked orders without querying the broker |
| `await rc.position_book()` | `PositionBook` | Position book snapshot |
| `await rc.copy_rates(symbol, timeframe, from_, to)` | `list[PyRate]` | OHLCV rates |
| `await rc.submit_order(symbol, order_type, volume, price=0.0, sl=0.0, tp=0.0, comment="", deviation=None, expiration=None, client_order_id=None, type_filling=None, stop_limit=0.0, type_time=None, position=None, position_by=None, trade_action=None)` | `PyTrackedOrder` | Submit order (strategy magic applied automatically) |
| `await rc.close_position(ticket, magic=0)` | `PyTradeResult` | Close position |
| `await rc.modify_order(ticket, magic, sl_mode, sl_price, tp_mode, tp_price)` | `PyTradeResult` | Modify SL/TP |
| `await rc.order_modify(ticket, sl_mode, sl_price, tp_mode, tp_price)` | `PyTradeResult` | Modify SL/TP with `rc.strategy_magic` |

### Subscription Replay

| Method | Description |
| :--- | :--- |
| `rc.register_tick_subscription(symbol)` | Register symbol for tick replay after reconnect |
| `rc.unregister_tick_subscription(symbol)` | Unregister symbol |
| `rc.register_trade_subscription()` | Register trade subscription for replay |
| `rc.unregister_trade_subscription()` | Unregister |
| `rc.register_book_subscription(symbol)` | Register book subscription for replay |
| `rc.unregister_book_subscription(symbol)` | Unregister |
| `rc.register_bars_subscription(symbol, timeframe)` | Register bars subscription for replay |
| `rc.unregister_bars_subscription(symbol, timeframe)` | Unregister |

### Tick Conflation

| Method | Returns | Description |
| :--- | :--- | :--- |
| `rc.dispatch_tick(tick)` | `None` | Ingest a `PyTick` into the per-symbol conflated watch channel |
| `rc.subscribe_ticks(symbol)` / `rc.subscribe_conflated_ticks(symbol)` | `ConflatedTickSubscription` | Conflated latest-tick subscription (`symbol`, `latest()`, `recv(timeout_ms=None)`, `try_recv()`, `async for`) |

`ConflatedTickSubscription` uses a watch channel: slow consumers receive only the newest quote instead of a backlog. `latest()` returns the most recent tick without waiting; `recv()` waits for the next update.

### Position Book

`PositionBook` is an authoritative snapshot of positions tracked by the gateway:

| Attribute | Type | Description |
| :--- | :--- | :--- |
| `open_positions` | `list[BookPosition]` | Open positions, sorted by ticket |
| `closed_positions` | `list[BookPosition]` | Closed positions, sorted by ticket |
| `has_unknown` | `bool` | `True` if any position has unknown state |
| `get(ticket)` | `Optional[BookPosition]` | Look up a position by ticket (open or closed) |

`BookPosition` fields: `position_ticket`, `magic`, `symbol`, `direction`, `volume`, `initial_volume`, `entry_price`, `average_entry_price` (volume-weighted average entry / weighted-average fill, equal to `entry_price`), `realized_profit` (price-units x volume from FIFO lot matching of the position's deal history; `0.0` with no exit deals), `entry_time`, `stop_loss`, `take_profit`, `state` ("open"/"closing"/"closed"/"unknown"/"pending"), `deals` (list of `BookDeal`), `exit_price`, `exit_time`, `exit_reason`, `last_deal_ticket`, `last_updated`.

`BookDeal` fields: `deal_ticket`, `order_ticket`, `position_ticket`, `time`, `entry`, `direction`, `volume`, `price`, `reason`, `comment`.

Example:

```python
import asyncio
import mt5_bridge_py as mb
from mt5_bridge_py import testing

async def main():
    rc = testing.connect_fake_reconnecting(strategy_magic=77)
    try:
        await rc.wait_ready(2000)
        tracked = await rc.submit_order("EURUSD", "buy", 0.1, sl=1.0800, client_order_id="rc-1")
        book = await rc.position_book()
        assert len(book.open_positions) == 1
        bp = book.open_positions[0]
        assert bp.magic == 77
        assert bp.state == "open"
        res = await rc.close_position(bp.position_ticket)
        await rc.reconcile()
        book = await rc.position_book()
        assert book.get(bp.position_ticket).state == "closing"

        # Tick conflation
        sub = rc.subscribe_conflated_ticks("EURUSD")
        for i in range(1, 51):
            t = mb.PyTick()
            t.symbol = "EURUSD"; t.time = i; t.time_msc = i * 1000
            t.bid = 1.08 + i * 0.0001; t.ask = t.bid + 0.0002
            rc.dispatch_tick(t)
        latest = sub.latest()
        assert latest.time == 50  # only the freshest tick
        tick = await sub.recv(1000)
        assert tick.time == 50
    finally:
        await rc.shutdown()

asyncio.run(main())
```

## Test Suites

Offline smoke and fake-pipe tests (no live MT5 terminal required, run in CI):
- `crates/mt5-bridge-py/tests/test_import.py` (exports, exceptions, retcodes, `OrderManager`, `.pyi` stubs)
- `crates/mt5-bridge-py/tests/test_fake_pipe.py` (market data, filters, chunked history, NumPy/namedtuple/typed-column output, `OrderManager`, streaming, `AsyncClient`, latency metrics, session lifecycle, disconnect subscription, supervised reconnect, position book, tick conflation)

Live-terminal integration suites (run against a running MT5 terminal under Windows or Wine Python 3.11+):
- `crates/mt5-bridge-py/tests/test_all_features.py` (sync client end-to-end suite)
- `crates/mt5-bridge-py/tests/test_async_only.py` (async client suite)

| Category | Tests |
| :--- | :--- |
| Data classes | Constructors, methods (spread, mid, profit, margin_level, typical_price, range, is_bullish, is_success, description, as_namedtuple), __repr__ |
| Sync Client — connection | connect_with_secret, shutdown, re-connect |
| Sync Client — market data | ping, stats, account_info, symbols_total, symbols_page, symbol_info, symbol_tick, copy_bars, copy_bars_np, copy_rates_np, copy_rates_chunked_np (NumPy and columnar fallback) |
| Sync Client — account & history | positions, pending_orders, deals, history_orders, history_orders_total, calendar_events, calendar_countries |
| Sync Client — subscriptions | symbol_select, subscribe/unsubscribe ticks/trade/book/bars |
| Sync Client — trading | order_send with valid SL/TP (retcode 10009), order_send without SL (rejected), order_close, order_modify |
| Async Client | ping, stats, account_info, symbol_info, symbol_tick, copy_bars, copy_bars_np, copy_rates_np, copy_rates_chunked_np, order_send without SL rejected, shutdown |
| Event System | register_event_callback, poll_event, events_dropped_total, get_orphan_count, async for event in client.events(): |
| Session Lifecycle | session_state, is_ready, is_session_ready, session_state_stream, wait_ready, subscribe_disconnect (sync + async) |
| ReconnectingClient | connect_fake, state, is_ready, wait_ready, account_info, positions, submit_order, close_position, modify_order, reconcile, get_order, export_orders, position_book, copy_rates, subscribe_conflated_ticks, dispatch_tick, shutdown, reconnect after disconnect |
| Position Book | open_positions, closed_positions, has_unknown, get(ticket), BookPosition fields, BookDeal fields |
| Tick Conflation | latest(), recv(), try_recv(), async for, conflation (latest-wins, no backlog) |

Run under Wine:

```bash
# Sync + multi-terminal + async tests
MT5_PIPE_SECRET=test wine python.exe crates/mt5-bridge-py/tests/test_all_features.py

# Async-only test suite
MT5_PIPE_SECRET=test wine python.exe crates/mt5-bridge-py/tests/test_async_only.py
```

## Related Documents

- [MetaTrader5 Migration Guide](../migration/from-metatrader5.md) — migrating from the official `MetaTrader5` package
- [Getting Started](../getting-started/install-ea.md) — installation, EA setup, Wine setup
- [Benchmarks](../benchmarks/README.md) — Python streaming performance stats
- [Protocol Specification](protocol.md) — binary wire protocol used by the Python bindings
