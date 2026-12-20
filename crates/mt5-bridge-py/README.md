# mt5-bridge-py

[![PyPI](https://img.shields.io/pypi/v/mt5-bridge-py.svg)](https://pypi.org/project/mt5-bridge-py/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Author](https://img.shields.io/badge/author-0xbarss-purple.svg)](https://github.com/0xbarss)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Wine-lightgrey.svg)]()
[![Python](https://img.shields.io/badge/python-3.11%2B-blue.svg)](https://www.python.org)
[![Rust](https://img.shields.io/badge/rust-1.81%2B-orange.svg)](https://www.rust-lang.org)
[![MetaTrader 5](https://img.shields.io/badge/MetaTrader-5-green.svg)](https://www.metatrader5.com)

Python bindings (PyO3) for **mt5-bridge** — a fast, lightweight, unofficial native API bridge for MetaTrader 5.

`mt5-bridge-py` exposes the Rust `mt5-bridge` client to Python through a synchronous `Client`, an asynchronous `AsyncClient` (Tokio-backed), and a multi-terminal `Mt5Manager`. It communicates directly with the `mt5_bridge.mq5` Expert Advisor inside MT5 over Windows Named Pipes — no `mt5_bridge.dll` required.

---

## Table of Contents

- [Why mt5-bridge-py?](#why-mt5-bridge-py)
- [Architecture & Design](#architecture--design)
- [Key Features](#key-features)
- [Repository Structure](#repository-structure)
- [Prerequisites & Installation](#prerequisites--installation)
- [Usage & Code Examples](#usage--code-examples)
- [API Reference](#api-reference)
- [Testing & Quality Assurance](#testing--quality-assurance)
- [Troubleshooting & FAQ](#troubleshooting--faq)
- [Author & Contributions](#author--contributions)
- [License & Disclaimer](#license--disclaimer)

---

## Why mt5-bridge-py?

MetaQuotes provides an official Python integration (`MetaTrader5`), but:

- It is **closed-source** with no public repository.
- It is **Windows-only** and depends on precompiled C extensions.
- It offers **no async client**, no multi-terminal manager, and no event streaming model suitable for production bots.

`mt5-bridge-py` solves this by binding the Rust `mt5-bridge` client directly to Python via PyO3:

1. A **synchronous `Client`** for simple scripts and blocking workflows.
2. An **asynchronous `AsyncClient`** (Tokio-backed) that never blocks the Python asyncio event loop.
3. A **multi-terminal `Mt5Manager`** for running multiple MT5 terminals/accounts concurrently in one process.
4. Direct Named Pipe IPC to the MQL5 Expert Advisor — no bridge DLL, no web-sockets, no paid gateway.

---

## Architecture & Design

```text
+---------------------+      Windows Named Pipe      +----------------------+
|   Python Process    | <==========================> |  mt5_bridge.mq5 EA   |
|                     |   (\\.\pipe\mt5bridge)       |   (inside MT5)       |
|                     |                              |                      |
|  mt5_bridge_py.so   |                              |  OnTick()            |
|                     |                              |  OnTradeTransaction()|
|  +---------------+  |                              |  OnBookEvent()       |
|  |   Client      |  |                              |  Bar close events    |
|  |   AsyncClient |  |                              |                      |
|  |   Mt5Manager  |  |                              +----------+-----------+
|  +---------------+  |                                         |
+---------+-----------+                                         |
        |                                                       v
        |                                                 +-----+------+
        |                                                 |MT5 Terminal|
        |                                                 |(live data) |
        +-------------------------------------------------+------------+
```

- **IPC**: Windows Named Pipes (`\\.\pipe\mt5bridge`), implemented over Unix domain sockets under Wine on Linux.
- **Transport**: PyO3 extension module (`mt5_bridge_py`) calling into Rust `mt5-bridge` over FFI.
- **Threading**: Blocking pipe I/O runs under `py.detach` so the Python GIL is released during native calls; async methods offload to Tokio's `spawn_blocking`.
- **Security**: Pipe secret token authentication; pipe name validation; no broker credentials transmitted over IPC when using `connect_with_secret`.

---

## Key Features

| Domain | Capability |
|--------|------------|
| **Connection** | Sync `Client`, async `AsyncClient`, multi-terminal `Mt5Manager`; secret-token or login/password/server auth |
| **Market Data** | `account_info`, `symbol_info`, `symbol_tick`, `copy_bars`, `copy_bars_np`, `copy_rates_np`, `ping`, `stats`, symbol page/total |
| **History & Calendar** | `positions`, `pending_orders`, `deals`, `history_orders`, `history_orders_total`, `calendar_events`, `calendar_countries` |
| **Trading** | `order_send` (market/pending), `order_close`, `order_close_with_magic`, `order_modify`, `order_modify_with_magic` |
| **Subscriptions** | `subscribe_ticks`, `subscribe_trade`, `subscribe_book`, `subscribe_bars` and unsubscribe counterparts |
| **Event Streaming** | `register_event_callback`, `poll_event`, `events_dropped_total`, `get_orphan_count`, `async for event in client.events()` |
| **Data Classes** | `PyAccountInfo`, `PyTerminalInfo`, `PySymbolInfo`, `PyTick`, `PyBar`, `PyTradeResult`, `PyPosition`, `PyWorkingOrder`, `PyHistoryOrder`, `PyDeal`, `PyCalendarEvent`, `PyPingResult`, `PyBridgeStats`, `PyEvent` |
| **Platforms** | Windows natively; Wine on Linux with the Windows extension (no native Linux wheels are published) |

---

## Repository Structure

```
crates/mt5-bridge-py/
├── Cargo.toml              # Rust package manifest (PyO3 cdylib)
├── pyproject.toml          # Python project metadata (maturin build)
├── README.md               # This file
├── LICENSE                 # MIT License
├── src/
│   └── lib.rs              # PyO3 bindings: Client, AsyncClient, Mt5Manager, data classes
└── tests/
    ├── test_all_features.py   # Sync client end-to-end suite (live MT5)
    ├── test_async_only.py     # Async client suite (live MT5)
    └── test_import.py         # Module import smoke test
```

---

## Prerequisites & Installation

### Prerequisites

1. **MetaTrader 5 Terminal** running (Windows natively, or under Wine on Linux).
2. The **`mt5_bridge.mq5` Expert Advisor** compiled and attached to a chart in MT5:
   - Copy `mql5/Experts/mt5_bridge.mq5` to MT5's `MQL5/Experts/` folder.
   - Compile in MetaEditor (F7) — expect `0 errors, 0 warnings`.
   - Enable **"Allow algorithmic trading"** and **"Allow DLL imports"** (Tools → Options → Expert Advisors). The EA needs DLL imports for its Windows named-pipe APIs (`kernel32.dll` and `advapi32.dll`), not for the removed C++ bridge DLL.
   - Click the green **"Algo Trading"** button in the MT5 toolbar.
   - Drag `mt5_bridge` from the Navigator onto any active chart.
   - The **Experts** tab should show: `MT5Bridge: pipe server ready — waiting for Rust client`.
3. Set the EA input `InpPipeSecret` to match the secret you pass from Python (default used in examples: `"test"`).

> **Linux/Wine:** Wine implements Windows Named Pipes through Unix domain sockets (`\\.\pipe\mt5bridge`), so the Python client runs natively under Wine Python against the Wine MT5 terminal.

### Installation

#### From PyPI

```bash
pip install mt5-bridge-py
```

PyPI currently provides Windows wheels only; it does not provide a native Linux wheel.

#### From source (maturin)

```bash
# Requires Rust 1.81+ and maturin
pip install maturin
maturin develop --release
```

#### From source (cross-compile for Wine on Linux)

```bash
cd crates/mt5-bridge-py

# Build the Windows cdylib for Wine Python
PYO3_CROSS_PYTHON_VERSION=3.14 \
PYO3_CROSS_PYTHON_IMPLEMENTATION=CPython \
cargo build --release --target x86_64-pc-windows-gnu --features async

# Install the .pyd into your Wine Python
cp target/x86_64-pc-windows-gnu/release/mt5_bridge_py.dll \
   ~/.wine/drive_c/Python314/mt5_bridge_py.pyd
```

Or use `maturin` with a native Windows Python interpreter.

---

## Usage & Code Examples

### Quick Start

```python
import mt5_bridge_py as mb

# Connect using only the pipe secret token (recommended)
client = mb.Client.connect_with_secret("test")

# Account overview
acct = client.account_info()
print(f"Account: {acct.login} ({acct.name}) on {acct.server} — {acct.company}")
print(f"Balance: {acct.balance:.2f} {acct.currency}")
print(f"Equity:  {acct.equity:.2f}")
print(f"Free margin: {acct.margin_free:.2f}")
print(f"Profit: {acct.profit:.2f}, Margin level: {acct.margin_level:.2f}%")

# Latest tick
tick = client.symbol_tick("EURUSD")
print(f"EURUSD: {tick.bid:.5f} / {tick.ask:.5f} (spread {tick.spread():.5f})")

# Historical bars (last 24h, M15)
from_time = int(__import__("time").time()) - 86400
bars = client.copy_bars("EURUSD", "M15", from_time, int(__import__("time").time()))
print(f"Fetched {len(bars)} bars")

client.shutdown()
```

### Sync Client

**Connection**

```python
client = mb.Client.connect_with_secret("test")  # recommended: pipe secret only
client = mb.Client.connect(login=12345678, password="test", server="")  # password is the pipe secret; login/server cross-check the attached terminal
client = mb.Client.connect_with_pipe("mt5bridge", secret="test")
```

| Method | Description |
|--------|-------------|
| `client.is_alive()` | `True` if connected and not shut down |
| `client.pipe_name()` | The named pipe name in use |
| `client.shutdown()` | Disconnect from MT5 |

**Market data**

```python
ping = client.ping()                    # PyPingResult
stats = client.stats()                  # PyBridgeStats
acct = client.account_info()            # PyAccountInfo
info = client.symbol_info("EURUSD")     # PySymbolInfo
tick = client.symbol_tick("EURUSD")     # PyTick
bars = client.copy_bars("EURUSD", "M15", from_ts, to_ts)  # list[PyBar]
bars_np = client.copy_bars_np("EURUSD", "M15", from_ts, to_ts)  # NumPy array or dict of arrays
rates_np = client.copy_rates_np("EURUSD", "M15", from_ts, to_ts)  # NumPy array or dict of arrays
total = client.symbols_total()          # int
page = client.symbols_page(0, 100)      # list[PySymbolInfo]
symbols = client.symbols(group="*USD*,!*EUR*")  # list[PySymbolInfo]
```

NumPy structured arrays are optional: `copy_bars_np` returns packed 48-byte bar records, while `copy_rates_np` / `copy_rates_chunked_np` return packed 60-byte rate records. If `numpy` is unavailable, these methods and `HistoryResult.to_numpy()` return a dict of typed `array.array` columns; `HistoryResult.to_columns()` always returns this columnar dict. `PyTick`, `PyBar`, `Rate`, and `TickEvent` also provide `.as_namedtuple()`.

**History & calendar**

```python
positions = client.positions()          # list[PyPosition]
orders = client.pending_orders()        # list[PyWorkingOrder]
deals = client.deals(from_ts, to_ts, group="*USD*")  # list[PyDeal]; paged automatically
historical_orders = client.history_orders(from_ts, to_ts, group="*USD*")  # list[PyHistoryOrder]
history_orders_total = client.history_orders_total(from_ts, to_ts)  # int
events = client.calendar_events(from_ts, to_ts)  # list[PyCalendarEvent]
countries = client.calendar_countries() # list[str]
```

**Symbol selection**

```python
client.symbol_select("EURUSD", True)   # add to Market Watch
client.symbol_select("EURUSD", False)  # remove from Market Watch
```

**Trading**

Order types: `"buy"`, `"sell"`, `"buy_limit"`, `"sell_limit"`, `"buy_stop"`, `"sell_stop"`

```python
# Market buy with SL/TP (SL is mandatory)
result = client.order_send(
    symbol="EURUSD",
    order_type="buy",
    volume=0.01,
    price=1.08200,
    sl=1.07900,
    tp=1.08500,
    comment="python-test",
    deviation=10,
    magic=mb.EA_DEFAULT_MAGIC,
)
print(result.retcode, result.order, result.deal, result.position)

# Close position by ticket
client.order_close(ticket)

# Close with magic verification
client.order_close_with_magic(ticket, magic=mb.EA_DEFAULT_MAGIC)

# Modify SL/TP (modes: "keep", "clear", "set")
client.order_modify(ticket, sl_mode="set", sl=1.07800, tp_mode="set", tp=1.08600)
client.order_modify_with_magic(ticket, magic=mb.EA_DEFAULT_MAGIC, sl_level="set:1.07800", tp_level="clear")
```

> **Note:** The EA requires a stop loss on every order (`stop_loss > 0`). Sending `sl=0.0` raises an error.

**Subscriptions** (available on sync `Client` too)

```python
ok = client.subscribe_ticks("EURUSD")      # True
ok = client.subscribe_trade()              # True
ok = client.subscribe_book("EURUSD")       # True
ok = client.subscribe_bars("EURUSD", "M5") # True

client.unsubscribe_ticks("EURUSD")
client.unsubscribe_trade()
client.unsubscribe_book("EURUSD")
client.unsubscribe_bars("EURUSD", "M5")
```

### Async Client

`AsyncClient` wraps every blocking call in Tokio `spawn_blocking`, so it never blocks the Python asyncio event loop. The underlying pipe is still serialized (one request at a time).

```python
import asyncio
import mt5_bridge_py as mb

async def main():
    client = mb.AsyncClient.connect_with_secret("test")

    acct = await client.account_info()
    print(acct.balance, acct.equity)

    tick = await client.symbol_tick("EURUSD")
    print(tick.bid, tick.ask)

    bars = await client.copy_bars("EURUSD", "M5", from_ts, to_ts)
    print(len(bars))

    await client.shutdown()

asyncio.run(main())
```

| Async method | Sync equivalent |
|--------------|-----------------|
| `await client.account_info()` | `client.account_info()` |
| `await client.symbol_info(symbol)` | `client.symbol_info(symbol)` |
| `await client.symbol_tick(symbol)` | `client.symbol_tick(symbol)` |
| `await client.copy_bars(symbol, tf, from, to)` | `client.copy_bars(...)` |
| `await client.ping()` | `client.ping()` |
| `await client.stats()` | `client.stats()` |
| `await client.order_send(...)` | `client.order_send(...)` |
| `await client.order_close(ticket)` | `client.order_close(ticket)` |
| `await client.shutdown()` | `client.shutdown()` |

**Event system**

```python
async def main():
    client = mb.AsyncClient.connect_with_secret("test")

    # Register a Python callback invoked on every streamed event
    def on_event(event_type: int, payload: bytes):
        print(f"event {event_type}, {len(payload)} bytes")
    client.register_event_callback(on_event)

    # Poll for the next event (blocking, ms timeout)
    ev = client.poll_event(100)   # Optional[PyEvent]

    # Async iterator over streamed events
    async for event in client.events():
        print(event.event_type, len(event.payload))
        break

    print("dropped:", client.events_dropped_total())
    print("orphans:", client.get_orphan_count())

    await client.shutdown()

asyncio.run(main())
```

### Multi-Terminal Manager

Manage multiple MT5 terminals/accounts concurrently in the same process. Each terminal owns an independent named-pipe connection.

```python
mgr = mb.Mt5Manager()

# Sync connection
cfg = mb.TerminalConfig("main", "mt5bridge", secret="test")
handle = mgr.connect_with_config(cfg)
print(handle.id, handle.pipe_name, handle.is_alive())

acct = handle.account_info()
print(acct.balance)

mgr.disconnect("main")
print(mgr.is_empty())   # True

# Direct pipe client (bypasses manager)
direct = mb.Client.connect_with_pipe("mt5bridge", secret="test")
print(direct.is_alive())
direct.shutdown()
```

| Method | Description |
|--------|-------------|
| `mgr.connect(id, pipe_name, secret, login, password, server)` | Connect and return `TerminalHandle` |
| `mgr.connect_with_config(config)` | Connect using a `TerminalConfig` |
| `mgr.get(id)` | `Optional[TerminalHandle]` |
| `mgr.list()` | `list[str]` of terminal ids |
| `mgr.statuses()` | `list[TerminalStatus]` |
| `len(mgr)` / `mgr.is_empty()` | Connection count / empty check |
| `mgr.disconnect(id)` | Disconnect one terminal → `bool` |
| `mgr.disconnect_all()` | Disconnect all → `int` count |

**Async manager**

```python
async def main():
    mgr = mb.Mt5Manager()
    handle = await mgr.connect_async("main", "mt5bridge", secret="test")
    acct = await handle.account_info()   # AsyncTerminalHandle.client() is AsyncClient
    await mgr.disconnect_async("main")
    await mgr.disconnect_all_async()
    assert mgr.is_empty()

    # Async direct client
    ac = mb.AsyncClient.connect_with_pipe("mt5bridge", secret="test")
    await ac.shutdown()

asyncio.run(main())
```

---

## API Reference

### Data Classes

All data classes are constructible directly and also returned by the client.

| Class | Constructor | Key Fields |
|-------|-------------|------------|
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
| `PyDeal` | `PyDeal()` | `ticket`, `order`, `position_id`, `time`, `direction`, `entry`, `magic`, `volume`, `price`, `commission`, `swap`, `profit`, `symbol`, `comment` |
| `PyCalendarEvent` | `PyCalendarEvent()` | `id`, `time`, `country`, `currency`, `importance`, `title`, `actual`, `forecast`, `previous` |
| `PyEvent` | `PyEvent(event_type, payload)` | `event_type` (u16), `payload` (bytes) |

**Data class methods**

- `PyWorkingOrder` exposes all 24 official MT5 order fields; `order_type` is one of `buy`, `sell`, `buy_limit`, `sell_limit`, `buy_stop`, or `sell_stop`.
- `PyHistoryOrder` exposes the same 24 official MT5 order fields for historical orders; `state` carries the MT5 order state (for example filled, canceled, expired, or rejected).
- `PyAccountInfo` fields follow the official MT5 account fields. `profit` and `margin_level` are broker-reported float attributes (replacing the earlier derived `profit()` and `margin_level()` methods). `free_margin` remains a read/write property alias for `margin_free`.
- `PyTick.spread()` → float (`ask - bid`)
- `PyTick.mid()` → float (`(ask + bid) / 2`)
- `PyBar.mid()` → float (`(high + low) / 2`)
- `PyBar.typical_price()` → float (`(high + low + close) / 3`)
- `PyBar.range()` → float (`high - low`)
- `PyBar.is_bullish()` → bool (`close > open`)
- `PyTradeResult.is_success()` → bool
- `PyTradeResult.is_filled()` → bool
- `PyTradeResult.is_placed()` → bool
- `PyTradeResult.description()` → str (human-readable retcode string)
- `PyCalendarEvent.is_released()` → bool (`True` if `actual` is set)
- `PyEvent.__repr__` → str

### Sync Client

| Method | Returns | Description |
|--------|---------|-------------|
| `Client.connect_with_secret(secret)` | `Client` | Class method — connect with pipe secret token (recommended) |
| `Client.connect(login, password, server)` | `Client` | Class method — connect with terminal cross-checks; `password` is the pipe secret (`InpPipeSecret`), and `login`/`server` must match the already-attached terminal |
| `Client.connect_with_pipe(pipe_name, secret=None, login=0, password="", server="")` | `Client` | Class method — connect directly to a named pipe (`secret` takes precedence over `password`; both are pipe secrets) |
| `client.is_alive()` | bool | True if the transport pipe is connected |
| `client.pipe_name()` | Optional[str] | The named pipe name in use |
| `client.shutdown()` | None | Gracefully disconnect |
| `client.ping()` | `PyPingResult` | Server time, protocol, RTT |
| `client.stats()` | `PyBridgeStats` | Bridge uptime, requests, drops, latency |
| `client.account_info()` | `PyAccountInfo` | Full account info (settings, balances, margin, broker details) |
| `client.symbol_info(symbol)` | `PySymbolInfo` | Contract specs |
| `client.symbol_tick(symbol)` | `PyTick` | Latest quote |
| `client.symbols_total()` | int | Total symbols |
| `client.symbols_page(page, page_size)` | list[PySymbolInfo] | Paged symbol list |
| `client.symbols(group=None)` | list[PySymbolInfo] | Full symbol list with optional group glob mask |
| `client.symbols_get(group=None)` | list[PySymbolInfo] | Alias for `symbols(group=...)` |
| `client.copy_bars(symbol, timeframe, from, to)` | list[PyBar] | OHLCV bars |
| `client.copy_rates_range(symbol, timeframe, from, to)` | list[Rate] | Raw rates with `spread` and `real_volume` (alias `copy_rates`) |
| `client.copy_rates_from(symbol, timeframe, date_from, count)` | list[Rate] | Up to `count` raw rates ending at or before `date_from` (UTC seconds) |
| `client.copy_rates_from_pos(symbol, timeframe, start_pos, count)` | list[Rate] | Up to `count` raw rates starting at bar index `start_pos` (`0` = current bar) |
| `client.copy_ticks_from(symbol, date_from, count, flags=COPY_TICKS_ALL)` | list[PyTick] | Up to `count` historical ticks starting from `date_from` (UTC seconds) |
| `client.copy_ticks_range(symbol, date_from, date_to, flags=COPY_TICKS_ALL)` | list[PyTick] | Historical ticks within `[date_from, date_to]` (UTC seconds), auto-chunked |
| `client.copy_bars_np(symbol, timeframe, from, to)` | Any | 48-byte NumPy structured array (dict of typed arrays fallback) |
| `client.copy_rates_np(symbol, timeframe, from, to)` | Any | 60-byte NumPy structured array (dict of typed arrays fallback) |
| `client.copy_rates_chunked_np(symbol, timeframe, start, end, chunk_bars=2000)` | Any | Chunked rates in the same NumPy/columnar format |
| `client.copy_rates_chunked_detailed(symbol, timeframe, start, end, chunk_bars=2000)` | HistoryResult | Chunked rates with `.to_numpy()` / `.to_columns()` |
| `client.positions()` | list[PyPosition] | Open positions |
| `client.pending_orders()` | list[PyWorkingOrder] | Working pending orders |
| `client.deals(from_, to, magic=None, symbol=None, group=None, ticket=None, position=None)` | list[PyDeal] | Deal history with optional magic, symbol, group, ticket, or position filters; results are paged automatically |
| `client.history_deals_total(from_, to)` | int | Number of completed deals in a UTC time range |
| `client.history_orders(from_, to, group=None, ticket=None, position=None)` | list[PyHistoryOrder] | Historical orders with optional group, ticket, or position filters |
| `client.history_orders_total(from_, to)` | int | Number of historical orders in a UTC time range |
| `client.calendar_events(from, to)` | list[PyCalendarEvent] | Economic calendar events |
| `client.calendar_countries()` | list[str] | Calendar countries |
| `client.symbol_select(symbol, enable)` | None | Select/deselect symbol in Market Watch |
| `client.order_send(symbol, order_type, volume, price, sl=0.0, tp=0.0, comment="", deviation=None, expiration=None, magic=None)` | `PyTradeResult` | Market or pending order |
| `client.order_close(ticket)` | `PyTradeResult` | Close position / cancel pending order |
| `client.order_close_with_magic(ticket, magic)` | `PyTradeResult` | Close with magic-number ownership check |
| `client.order_modify(ticket, sl_mode, sl, tp_mode, tp)` | `PyTradeResult` | Modify SL/TP (modes: keep, clear, set) |
| `client.order_modify_with_magic(ticket, magic, sl_level, tp_level)` | `PyTradeResult` | Modify with magic check (keep, clear, set:<price>) |
| `client.subscribe_ticks(symbol)` | bool | Subscribe to push ticks |
| `client.unsubscribe_ticks(symbol)` | None | Unsubscribe ticks |
| `client.subscribe_trade()` | bool | Subscribe to trade transactions |
| `client.unsubscribe_trade()` | None | Unsubscribe trades |
| `client.subscribe_book(symbol)` | bool | Subscribe to Level II depth |
| `client.unsubscribe_book(symbol)` | None | Unsubscribe book |
| `client.subscribe_bars(symbol, timeframe)` | bool | Subscribe to closed-bar push |
| `client.unsubscribe_bars(symbol, timeframe)` | None | Unsubscribe bars |

### Async Client

| Method | Returns | Description |
|--------|---------|-------------|
| `AsyncClient.connect_with_secret(secret)` | `AsyncClient` | Class method — connect with pipe secret token (recommended) |
| `AsyncClient.connect(login, password, server)` | `AsyncClient` | Class method — connect using the pipe secret in `password` and optional terminal cross-checks in `login`/`server` |
| `AsyncClient.connect_with_pipe(pipe_name, secret=None, login=0, password="", server="")` | `AsyncClient` | Class method — connect directly to a named pipe (`secret` takes precedence over `password`; both are pipe secrets) |
| `await client.account_info()` | `PyAccountInfo` | Account info |
| `await client.symbol_info(symbol)` | `PySymbolInfo` | Contract specs |
| `await client.symbol_tick(symbol)` | `PyTick` | Latest quote |
| `await client.symbols(group=None)` | list[PySymbolInfo] | Full symbol list with optional group glob mask |
| `await client.symbols_get(group=None)` | list[PySymbolInfo] | Alias for `symbols(group=...)` |
| `await client.copy_bars(symbol, timeframe, from, to)` | list[PyBar] | OHLCV bars |
| `await client.copy_rates_range(symbol, timeframe, from, to)` | list[Rate] | Raw rates with `spread` and `real_volume` (alias `copy_rates`) |
| `await client.copy_rates_from(symbol, timeframe, date_from, count)` | list[Rate] | Up to `count` raw rates ending at or before `date_from` (UTC seconds) |
| `await client.copy_rates_from_pos(symbol, timeframe, start_pos, count)` | list[Rate] | Up to `count` raw rates starting at bar index `start_pos` (`0` = current bar) |
| `await client.copy_ticks_from(symbol, date_from, count, flags=COPY_TICKS_ALL)` | list[PyTick] | Up to `count` historical ticks starting from `date_from` (UTC seconds) |
| `await client.copy_ticks_range(symbol, date_from, date_to, flags=COPY_TICKS_ALL)` | list[PyTick] | Historical ticks within `[date_from, date_to]` (UTC seconds), auto-chunked |
| `await client.copy_bars_np(symbol, timeframe, from, to)` | Any | 48-byte NumPy structured array (dict of typed arrays fallback) |
| `await client.copy_rates_np(symbol, timeframe, from, to)` | Any | 60-byte NumPy structured array (dict of typed arrays fallback) |
| `await client.copy_rates_chunked_np(symbol, timeframe, start, end, chunk_bars=2000)` | Any | Chunked rates in the same NumPy/columnar format |
| `await client.copy_rates_chunked_detailed(symbol, timeframe, start, end, chunk_bars=2000)` | HistoryResult | Chunked rates with `.to_numpy()` / `.to_columns()` |
| `await client.ping()` | `PyPingResult` | Server time, RTT |
| `await client.stats()` | `PyBridgeStats` | Bridge stats |
| `await client.deals(from_, to, magic=None, symbol=None, group=None, ticket=None, position=None)` | list[PyDeal] | Deal history with optional magic, symbol, group, ticket, or position filters; results are paged automatically |
| `await client.history_deals_total(from_, to)` | int | Number of completed deals in a UTC time range |
| `await client.history_orders(from_, to, group=None, ticket=None, position=None)` | list[PyHistoryOrder] | Historical orders with optional group, ticket, or position filters |
| `await client.history_orders_total(from_, to)` | int | Number of historical orders in a UTC time range |
| `await client.order_send(...)` | `PyTradeResult` | Place order (same params as sync) |
| `await client.order_close(ticket)` | `PyTradeResult` | Close position |
| `await client.shutdown()` | None | Disconnect |
| `client.register_event_callback(cb)` | int | Register Python callable `(event_type, payload) -> None` |
| `client.poll_event(timeout_ms)` | Optional[PyEvent] | Poll for next event; None on timeout |
| `client.events_dropped_total()` | int | Client event queue dropped-event count |
| `client.get_orphan_count()` | int | Orphaned events held in the client queue |
| `async for event in client.events():` | `PyEvent` | Async event stream yielding PyEvent |

### Multi-Terminal Manager

| Method | Returns | Description |
|--------|---------|-------------|
| `Mt5Manager()` | `Mt5Manager` | Create an empty multi-terminal manager |
| `mgr.connect(id, pipe_name="mt5bridge", secret=None, login=0, password="", server="")` | `TerminalHandle` | Connect to a terminal synchronously |
| `mgr.connect_with_config(TerminalConfig(id, pipe_name, secret=None, ...))` | `TerminalHandle` | Connect using a `TerminalConfig` |
| `await mgr.connect_async(id, pipe_name="mt5bridge", secret=None, ...)` | `AsyncTerminalHandle` | Connect asynchronously (async feature) |
| `await mgr.connect_with_config_async(TerminalConfig(...))` | `AsyncTerminalHandle` | Async `TerminalConfig` connect |
| `mgr.get(id)` / `mgr.get_async(id)` | Optional[Handle] | Look up a connected terminal handle |
| `mgr.list()` | list[str] | Connected terminal ids |
| `mgr.statuses()` | list[TerminalStatus] | Live terminal statuses |
| `mgr.disconnect(id)` / `mgr.disconnect_all()` | bool / int | Disconnect one or all terminals |
| `mgr.disconnect_async(id)` / `mgr.disconnect_all_async()` | bool / int | Async disconnect one or all terminals |
| `len(mgr)` / `mgr.is_empty()` | int / bool | Connection count / empty check |

### TerminalConfig

`TerminalConfig(id, pipe_name="mt5bridge", secret=None, login=0, password="", server="")`

Fields: `id`, `pipe_name`, `secret`, `login`, `password`, `server`.

The Python extension enables the `mt5-bridge` library features `serde_json` (JSON journal and audit log), `wal` (write-ahead log store), `metrics` (request-latency percentiles in `stats()`), and `async` (the `AsyncClient` and streaming APIs). The `cli` and `schema` features are not included in the extension.

---

## Testing & Quality Assurance

A comprehensive Python test suite is committed at `crates/mt5-bridge-py/tests/`:

- `test_all_features.py` — sync client: all data classes, connection, market data, history, subscriptions, trading, multi-terminal manager
- `test_async_only.py` — async client: connection, market data, trading, event system, async manager
- `test_import.py` — module import smoke test

Run under Wine Python against live MT5:

```bash
# From crates/mt5-bridge-py/
cp tests/test_all_features.py ~/.wine/drive_c/Python314/
wine ~/.wine/drive_c/Python314/python.exe test_all_features.py

# Async-only test suite
wine ~/.wine/drive_c/Python314/python.exe test_async_only.py
```

Expected output: all checks `PASS`.

### Rust-side quality gates

The parent `mt5-bridge` crate enforces:

- `cargo fmt --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo test --all-features`
- `cargo doc --all-features --no-deps`

---

## Troubleshooting & FAQ

**1. `ImportError: DLL load failed` when importing `mt5_bridge_py`**

- Cause: The `.pyd` was built for a different Python version than your Wine Python.
- Fix: Rebuild with `PYO3_CROSS_PYTHON_VERSION` matching your Wine Python (e.g. `3.14`) and copy the new `.pyd` into the Wine Python directory.

**2. `InitFailed` / pipe not found**

- Cause: MT5 is not running, the EA is not attached to a chart, or `InpPipeSecret` does not match the secret passed from Python.
- Fix: Confirm MT5 shows `MT5Bridge: pipe server ready — waiting for Rust client` in the Experts tab, and that the secret matches.

**3. `AlreadyConnected`**

- Cause: Another client already holds the named pipe.
- Fix: Shut down the existing client before connecting a new one, or use `Mt5Manager` / `connect_with_pipe` with a distinct pipe name for multiple terminals.

**4. Order rejected: "a stop loss is required for every order"**

- Cause: The EA requires `sl > 0` on every order.
- Fix: Always supply a positive stop loss in `order_send`.

**5. Connection hangs under Wine**

- Cause: Wine Named Pipe implementation over Unix domain sockets can be slow on first connect.
- Fix: Allow up to 30 seconds for the handshake; verify the EA is running and the pipe name matches.

---

## Author & Contributions

Created and maintained by [**0xbarss**](https://github.com/0xbarss).

Contributions, bug reports, and feature suggestions are welcome! Please check out [**CONTRIBUTING.md**](../../CONTRIBUTING.md) for development guidelines, testing instructions, and commit conventions before submitting pull requests. Feel free to open an issue or pull request at [**github.com/0xbarss/mt5-bridge**](https://github.com/0xbarss/mt5-bridge).

---

## License & Disclaimer

This project is licensed under the **[MIT License](../../LICENSE)**.

> **Disclaimer**: This is an **unofficial** open-source project and is not affiliated, associated, authorized, endorsed by, or in any way officially connected with MetaQuotes Ltd. or MetaTrader 5. Trading foreign exchange, CFDs, and cryptocurrencies carries a high level of risk. Always test your code on a Demo account before running live strategies.
