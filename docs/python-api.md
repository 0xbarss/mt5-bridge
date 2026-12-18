# Python API Reference

`mt5-bridge-py` provides PyO3 bindings for `mt5-bridge`, exposing a synchronous `Client`, an asynchronous `AsyncClient` (Tokio-backed), and a multi-terminal `Mt5Manager` to Python. All connect directly over Windows Named Pipes to the `mt5_bridge.mq5` Expert Advisor running inside MetaTrader 5.

Install under Wine Python 3.11+:

```bash
# Build the module (maturin) or use the prebuilt .pyd
# Then:
wine python.exe -m mt5_bridge_py
```

---

## Quick Start

```python
import mt5_bridge_py as mb

# Connect using the pipe secret token
client = mb.Client.connect_with_secret("test")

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
| `PyTick` | `PyTick()` | `symbol`, `time_msc`, `time`, `bid`, `ask`, `last`, `volume`, `flags`, `event_seq` |
| `PyBar` | `PyBar(time, open, high, low, close, volume)` | `time`, `open`, `high`, `low`, `close`, `volume` |
| `PyPingResult` | `PyPingResult(server_time_secs, protocol, monotonic_microseconds, rtt_us)` | `server_time_secs`, `protocol`, `monotonic_microseconds`, `rtt_us` |
| `PyBridgeStats` | `PyBridgeStats()` | `uptime_secs`, `requests_total`, `tick_drops`, `trade_drops`, `book_drops`, `bar_drops`, `tick_queue_depth`, `trade_queue_depth`, `last_error`, `protocol`, `latency_p50_us`, `latency_p95_us`, `latency_p99_us` |
| `PyTradeResult` | `PyTradeResult(retcode, deal, order, position, volume, price)` | `retcode`, `deal`, `order`, `position`, `volume`, `price` |
| `PyPosition` | `PyPosition()` | `ticket`, `time`, `position_type`, `magic`, `volume`, `price_open`, `stop_loss`, `take_profit`, `price_current`, `profit`, `swap`, `symbol`, `comment` |
| `PyWorkingOrder` | `PyWorkingOrder()` | `ticket`, `time_setup`, `time_setup_msc`, `time_done`, `time_done_msc`, `time_expiration`, `order_type`, `type_time`, `type_filling`, `state`, `magic`, `position_id`, `position_by_id`, `reason`, `volume_initial`, `volume_current`, `price_open`, `stop_loss`, `take_profit`, `price_current`, `price_stoplimit`, `symbol`, `comment`, `external_id` |
| `PyHistoryOrder` | `PyHistoryOrder()` | Same 24 order fields as `PyWorkingOrder`, with `state` identifying filled, canceled, expired, or rejected historical orders |
| `PyDeal` | `PyDeal()` | `ticket`, `order`, `position_id`, `time`, `time_msc`, `direction`, `entry`, `magic`, `volume`, `price`, `commission`, `swap`, `profit`, `fee`, `reason`, `symbol`, `comment`, `external_id` |
| `PyCalendarEvent` | `PyCalendarEvent()` | `id`, `time`, `country`, `currency`, `importance`, `title`, `actual`, `forecast`, `previous` |
| `PyEvent` | `PyEvent(event_type, payload)` | `event_type` (u16), `payload` (bytes) |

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

---

## Sync Client

`Client` is the synchronous Python client. Each `Client` owns an independent Windows Named Pipe connection directly in Rust (use `Client.connect_with_pipe` or `Mt5Manager` for multiple terminals).

### Connection

| Method | Description |
| :--- | :--- |
| `Client()` | Connect with empty secret (requires `InpRequireSecret = false` on the EA; default EA has `InpRequireSecret = true`) |
| `Client.connect_with_secret(secret: str)` | Class method — connect with pipe secret token (recommended) |
| `Client.connect(login, password, server)` | Class method — connect with terminal cross-checks; `password` is the pipe secret (`InpPipeSecret`), and non-zero `login` / non-empty `server` must match the account/server already attached to the terminal |
| `Client.connect_with_pipe(pipe_name, secret=None, login=0, password="", server="")` | Class method — connect directly to a named pipe (`secret` takes precedence over `password`; both are pipe secrets) |
| `client.is_alive()` | Returns `True` if the transport pipe is connected |
| `client.pipe_name()` | Returns the active named pipe name (or `None`) |
| `client.shutdown()` | Gracefully disconnect |

> **Pipe authentication, not broker login:** The Expert Advisor attaches to an already logged-in MT5 terminal. Never pass your live broker account password to `connect` or `connect_with_pipe`; pass the shared `InpPipeSecret` token instead, or use `connect_with_secret(secret)`. Setting `login`/`server` only validates that the client is talking to the expected terminal account and broker.

### Market Data

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.ping()` | `PyPingResult` | Server time, protocol, RTT |
| `client.stats()` | `PyBridgeStats` | Bridge uptime, requests, drops, latency (percentiles populated by the `metrics` feature) |
| `client.account_info()` | `PyAccountInfo` | Full account info (settings, balances, margin, broker details) |
| `client.terminal_info()` | `PyTerminalInfo` | Terminal status, capabilities, connectivity, build, ping, and paths |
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
| `client.copy_rates_chunked_detailed(symbol, timeframe, start, end, chunk_bars=2000)` | `HistoryResult` | Chunked raw rates with completeness state, `.to_numpy()`, and `.to_columns()` |

### Account & History

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.positions()` | `list[PyPosition]` | Open positions |
| `client.pending_orders()` | `list[PyWorkingOrder]` | Working pending orders |
| `client.deals(from_, to, magic=None, symbol=None, group=None, ticket=None, position=None)` | `list[PyDeal]` | Completed trade deals in a time range, optionally filtered by magic, symbol, symbol group mask, deal ticket, or position id; a ticket or position filter searches all available history, and results are paged automatically |
| `client.history_deals_total(from_, to)` | `int` | Number of completed trade deals in a UTC time range |
| `client.history_orders(from_, to, group=None, ticket=None, position=None)` | `list[PyHistoryOrder]` | Historical orders (filled, canceled, expired, rejected), optionally filtered by group mask, ticket, or position id |
| `client.history_orders_total(from_, to)` | `int` | Number of historical orders in a UTC time range |
| `client.calendar_events(from, to)` | `list[PyCalendarEvent]` | Economic calendar events |
| `client.calendar_countries()` | `list[str]` | Calendar countries |

### Subscriptions (async feature required)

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

### Symbol Selection

| Method | Description |
| :--- | :--- |
| `client.symbol_select(symbol, enable)` | Select/deselect symbol in Market Watch |

### Trading

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.order_send(symbol, order_type, volume, price, sl=0.0, tp=0.0, comment="", deviation=None, expiration=None, magic=None)` | `PyTradeResult` | Market or pending order. order_type in {buy, sell, buy_limit, sell_limit, buy_stop, sell_stop} |
| `client.order_close(ticket)` | `PyTradeResult` | Close position / cancel pending order |
| `client.order_close_with_magic(ticket, magic)` | `PyTradeResult` | Close with magic-number ownership check |
| `client.order_modify(ticket, sl_mode, sl, tp_mode, tp)` | `PyTradeResult` | Modify SL/TP (modes: keep, clear, set) |
| `client.order_modify_with_magic(ticket, magic, sl_level, tp_level)` | `PyTradeResult` | Modify with magic check (keep, clear, set:<price>) |

MT5 order comments are limited to 31 bytes. Comments longer than the limit are truncated at a UTF-8 character boundary.

> Bridge safety policy: `order_send` requires `sl > 0` (a stop loss is mandatory). Orders without SL are rejected with "a stop loss is required for every order".

---

## Async AsyncClient (feature async)

`AsyncClient` wraps `Mt5Client` in an Arc with a Tokio runtime, running blocking calls on `spawn_blocking`. All market-data and trading methods are async.

### Connection

| Method | Description |
| :--- | :--- |
| `AsyncClient()` | Connect with empty secret (requires `InpRequireSecret = false` on the EA; default EA has `InpRequireSecret = true`) |
| `AsyncClient.connect_with_secret(secret)` | Class method — connect with pipe secret token (recommended) |
| `AsyncClient.connect(login, password, server)` | Class method — connect using the pipe secret in `password` and optional terminal cross-checks in `login`/`server` |
| `await client.shutdown()` | Disconnect |

### Async Market Data & Trading

| Method | Returns | Description |
| :--- | :--- | :--- |
| `await client.ping()` | `PyPingResult` | Server time, RTT |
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
| `await client.copy_rates_chunked_detailed(symbol, timeframe, start, end, chunk_bars=2000)` | `HistoryResult` | Chunked raw rates with completeness state, `.to_numpy()`, and `.to_columns()` |
| `await client.deals(from_, to, magic=None, symbol=None, group=None, ticket=None, position=None)` | `list[PyDeal]` | Completed trade deals with optional magic, symbol, group, ticket, or position filters |
| `await client.history_deals_total(from_, to)` | `int` | Number of completed trade deals in a UTC time range |
| `await client.history_orders(from_, to, group=None, ticket=None, position=None)` | `list[PyHistoryOrder]` | Historical orders with optional group, ticket, or position filters |
| `await client.history_orders_total(from_, to)` | `int` | Number of historical orders in a UTC time range |
| `await client.order_send(...)` | `PyTradeResult` | Place order (same params as sync) |
| `await client.order_close(ticket)` | `PyTradeResult` | Close position |
| `await client.order_modify(ticket, sl_mode, sl, tp_mode, tp)` | `PyTradeResult` | Modify SL/TP |

### NumPy & namedtuple outputs

- `copy_bars_np`, `copy_rates_np`, and `copy_rates_chunked_np` return writable NumPy structured arrays when `numpy` is installed. Bars use six fields in 48 bytes; rates use eight fields in 60 bytes (`time`, `open`, `high`, `low`, `close`, `tick_volume`, `spread`, `real_volume`).
- If `numpy` is unavailable, these methods and `HistoryResult.to_numpy()` return a dict mapping field names to native typed `array.array` columns. Bars use `q` for `time` and `d` for prices/volume; rates use `q` for timestamps/volumes, `d` for prices, and `i` for `spread`. `HistoryResult.to_columns()` always returns this columnar dict, regardless of NumPy availability.
- `PyTick`, `PyBar`, `Rate`, and `TickEvent` expose `.as_namedtuple()` for per-record namedtuple compatibility.

### Event System

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.register_event_callback(cb)` | `int` | Register Python callable (event_type: int, payload: bytes) -> None invoked on each streamed event |
| `client.poll_event(timeout_ms)` | `Optional[PyEvent]` | Poll for next event; None on timeout |
| `client.events_dropped_total()` | `int` | Client event queue dropped-event count |
| `client.get_orphan_count()` | `int` | Orphaned events held in the client queue |
| `async for event in client.events(): ...` | `PyEvent` | Async event stream (yields PyEvent) |

### Example: Async Event Streaming

```python
import asyncio
import mt5_bridge_py as mb

async def main():
    client = mb.AsyncClient.connect_with_secret("test")

    # Register a callback invoked on each event
    def on_event(event_type: int, payload: bytes):
        print(f"Event type={event_type}, payload_len={len(payload)}")

    client.register_event_callback(on_event)

    # Consume events via async iterator
    count = 0
    async for event in client.events():
        print(f"PyEvent: type={event.event_type}, payload={event.payload[:20]}")
        count += 1
        if count >= 5:
            break

    # Queue observability
    print(f"Dropped: {client.events_dropped_total()}")
    print(f"Orphans: {client.get_orphan_count()}")

    # Single poll
    ev = client.poll_event(100)
    if ev is not None:
        print(f"Polled: type={ev.event_type}")

    await client.shutdown()

asyncio.run(main())
```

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
        mgr.connect_async("term1", pipe_name="mt5bridge", secret="test"),
        mgr.connect_async("term2", pipe_name="mt5bridge_2", secret="test"),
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
    h1 = mgr.connect("term1", pipe_name="mt5bridge", secret="test")
    h2 = mgr.connect("term2", pipe_name="mt5bridge_2", secret="test")
    with ThreadPoolExecutor(max_workers=2) as pool:
        f1 = pool.submit(h1.account_info)
        f2 = pool.submit(h2.account_info)
        print(f1.result(), f2.result())
    mgr.disconnect_all()
```

---

## Test Suites

Offline smoke and fake-pipe tests (no live MT5 terminal required, run in CI):
- `crates/mt5-bridge-py/tests/test_import.py` (8 tests: exports, exceptions, retcodes, `OrderManager`, `.pyi` stubs)
- `crates/mt5-bridge-py/tests/test_fake_pipe.py` (13 tests: market data, filters, chunked history, NumPy/namedtuple/typed-column output, `OrderManager`, streaming, `AsyncClient`, latency metrics)

Live-terminal integration suites (run against a running MT5 terminal under Windows or Wine Python 3.11+):
- `crates/mt5-bridge-py/tests/test_all_features.py` (9 integration test functions)
- `crates/mt5-bridge-py/tests/test_async_only.py` (6 async integration test functions)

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

Run under Wine:

```bash
# Sync + multi-terminal + async tests
MT5_PIPE_SECRET=test wine python.exe crates/mt5-bridge-py/tests/test_all_features.py

# Async-only test suite
MT5_PIPE_SECRET=test wine python.exe crates/mt5-bridge-py/tests/test_async_only.py
```

- [MetaTrader5 Migration Guide](metatrader5-migration.md) — migrating from the official `MetaTrader5` package
- [Getting Started](getting-started.md) — installation, EA setup, Wine setup
- [Benchmarks](benchmarks.md) — Python streaming performance stats
- [Protocol Specification](protocol.md) — binary wire protocol used by the Python bindings
