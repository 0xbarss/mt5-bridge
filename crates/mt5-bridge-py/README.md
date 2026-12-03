# mt5-bridge-py

[![PyPI](https://img.shields.io/pypi/v/mt5-bridge-py.svg)](https://pypi.org/project/mt5-bridge-py/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Python bindings (PyO3) for **mt5-bridge** — a fast, lightweight, unofficial native API bridge for MetaTrader 5.

`mt5-bridge-py` exposes the Rust `mt5-bridge` client to Python through a synchronous `Client`, an asynchronous `AsyncClient` (Tokio-backed), and a multi-terminal `Mt5Manager`. It communicates directly with the `mt5_bridge.mq5` Expert Advisor inside MT5 over Windows Named Pipes — no `mt5_bridge.dll` required.

---

## Table of Contents

- [Installation](#installation)
- [Prerequisites](#prerequisites)
- [Quick Start](#quick-start)
- **API Reference**
  - [Data classes](#data-classes)
  - [Sync Client](#sync-client)
  - [Async Client](#async-client)
  - [Multi-Terminal Manager](#multi-terminal-manager)
- [Examples](#examples)
- [Building from Source](#building-from-source)
- [Running the Test Suite](#running-the-test-suite)
- [License](#license)

---

## Installation

### From PyPI

```bash
pip install mt5-bridge-py
```

### From source (maturin)

```bash
# Requires Rust 1.81+ and maturin
pip install maturin
maturin develop --release
```

---

## Prerequisites

1. **MetaTrader 5 terminal** running (Windows natively, or under Wine on Linux).
2. The **`mt5_bridge.mq5` Expert Advisor** compiled and attached to a chart in MT5:
   - Copy `mql5/Experts/mt5_bridge.mq5` to MT5's `MQL5/Experts/` folder.
   - Compile in MetaEditor (F7) — expect `0 errors, 0 warnings`.
   - Enable **"Allow algorithmic trading"** and **"Allow DLL imports"** (Tools → Options → Expert Advisors).
   - Click the green **"Algo Trading"** button in the MT5 toolbar.
   - Drag `mt5_bridge` from the Navigator onto any active chart.
   - The **Experts** tab should show: `MT5Bridge: pipe server ready — waiting for Rust client`.
3. Set the EA input `InpPipeSecret` to match the secret you pass from Python (default used in examples: `"test"`).

> **Linux/Wine:** Wine implements Windows Named Pipes through Unix domain sockets (`\\.\pipe\mt5bridge`), so the Python client runs natively under Wine Python against the Wine MT5 terminal.

---

## Quick Start

```python
import mt5_bridge_py as mb

# Connect using only the pipe secret token (recommended)
client = mb.Client.connect_with_secret("test")

# Account overview
acct = client.account_info()
print(f"Balance: {acct.balance:.2f} {acct.currency}")
print(f"Equity:  {acct.equity:.2f}")
print(f"Free margin: {acct.free_margin:.2f}")

# Latest tick
tick = client.symbol_tick("EURUSD")
print(f"EURUSD: {tick.bid:.5f} / {tick.ask:.5f} (spread {tick.spread():.5f})")

# Historical bars (last 24h, M15)
from_time = int(__import__("time").time()) - 86400
bars = client.copy_bars("EURUSD", "M15", from_time, int(__import__("time").time()))
print(f"Fetched {len(bars)} bars")

client.shutdown()
```

---

## Data classes

All data classes are constructible directly and also returned by the client.

| Class | Key fields |
|-------|------------|
| `PyAccountInfo` | `balance`, `equity`, `margin`, `free_margin`, `leverage`, `currency` |
| `PySymbolInfo` | `symbol`, `point`, `tick_value`, `tick_size`, `lot_step`, `min_lot`, `max_lot`, `spread`, `digits`, `bid`, `ask` |
| `PyTick` | `symbol`, `time_msc`, `time`, `bid`, `ask`, `last`, `volume`, `flags`, `event_seq` |
| `PyBar` | `time`, `open`, `high`, `low`, `close`, `volume` |
| `PyPingResult` | `server_time_secs`, `protocol`, `monotonic_microseconds`, `rtt_us` |
| `PyBridgeStats` | `uptime_secs`, `requests_total`, `tick_drops`, `trade_drops`, `book_drops`, `bar_drops`, `tick_queue_depth`, `trade_queue_depth`, `last_error`, `protocol`, `latency_p50_us`, `latency_p95_us`, `latency_p99_us` |
| `PyTradeResult` | `retcode`, `deal`, `order`, `position`, `volume`, `price` |
| `PyPosition` | `ticket`, `time`, `position_type`, `magic`, `volume`, `price_open`, `stop_loss`, `take_profit`, `price_current`, `profit`, `swap`, `symbol`, `comment` |
| `PyWorkingOrder` | `ticket`, `time_setup`, `order_type`, `magic`, `volume_initial`, `volume_current`, `price_open`, `stop_loss`, `take_profit`, `price_current`, `symbol`, `comment` |
| `PyDeal` | `ticket`, `order`, `position_id`, `time`, `direction`, `entry`, `magic`, `volume`, `price`, `commission`, `swap`, `profit`, `symbol`, `comment` |
| `PyCalendarEvent` | `id`, `time`, `country`, `currency`, `importance`, `title`, `actual`, `forecast`, `previous` |
| `PyEvent` | `event_type`, `payload` |

### Helper methods

- `PyAccountInfo.profit()` → `equity - balance`
- `PyAccountInfo.margin_level()` → `(equity / margin) * 100` or `None` if no margin
- `PyTick.spread()` → `ask - bid`
- `PyTick.mid()` → `(ask + bid) / 2`
- `PyBar.mid()` → `(high + low) / 2`
- `PyBar.typical_price()` → `(high + low + close) / 3`
- `PyBar.range()` → `high - low`
- `PyBar.is_bullish()` → `close > open`
- `PyTradeResult.is_success()` / `.is_filled()` / `.is_placed()` → `bool`
- `PyTradeResult.description()` → human-readable retcode string
- `PyCalendarEvent.is_released()` → `True` if `actual` is set

---

## Sync Client

### Connection

```python
client = mb.Client.connect_with_secret("test")
client = mb.Client.connect(login=12345678, password="test", server="")
client = mb.Client.connect_with_pipe("mt5bridge", secret="test")
```

| Method | Description |
|--------|-------------|
| `client.is_alive()` | `True` if connected and not shut down |
| `client.pipe_name()` | The named pipe name in use |
| `client.shutdown()` | Disconnect from MT5 |

### Market data

```python
ping = client.ping()                    # PyPingResult
stats = client.stats()                  # PyBridgeStats
acct = client.account_info()            # PyAccountInfo
info = client.symbol_info("EURUSD")     # PySymbolInfo
tick = client.symbol_tick("EURUSD")     # PyTick
bars = client.copy_bars("EURUSD", "M15", from_ts, to_ts)  # list[PyBar]
total = client.symbols_total()          # int
page = client.symbols_page(0, 100)      # list[PySymbolInfo]
```

### History & calendar

```python
positions = client.positions()          # list[PyPosition]
orders = client.pending_orders()        # list[PyWorkingOrder]
deals = client.deals(from_ts, to_ts)    # list[PyDeal]
events = client.calendar_events(from_ts, to_ts)  # list[PyCalendarEvent]
countries = client.calendar_countries() # list[str]
```

### Symbol selection

```python
client.symbol_select("EURUSD", True)   # add to Market Watch
client.symbol_select("EURUSD", False)  # remove from Market Watch
```

### Trading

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
    magic=20240101,
)
print(result.retcode, result.order, result.deal, result.position)

# Close position by ticket
client.order_close(ticket)

# Close with magic verification
client.order_close_with_magic(ticket, magic=20240101)

# Modify SL/TP (modes: "keep", "clear", "set")
client.order_modify(ticket, sl_mode="set", sl=1.07800, tp_mode="set", tp=1.08600)
client.order_modify_with_magic(ticket, magic=20240101, sl_level="set:1.07800", tp_level="clear")
```

> **Note:** The EA requires a stop loss on every order (`stop_loss > 0`). Sending `sl=0.0` raises an error.

### Subscriptions (async feature; available on sync `Client` too)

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

---

## Async Client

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

### Event system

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
```

---

## Multi-Terminal Manager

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

### Async manager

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
```

---

## Examples

The full end-to-end test suite lives in `tests/`:

- `test_all_features.py` — sync client: all data classes, connection, market data, history, subscriptions, trading, multi-terminal manager
- `test_async_only.py` — async client: connection, market data, trading, event system, async manager

Run under Wine Python against live MT5:

```bash
# From crates/mt5-bridge-py/
cp tests/test_all_features.py ~/.wine/drive_c/Python314/
wine ~/.wine/drive_c/Python314/python.exe test_all_features.py
```

Expected output: all checks `PASS`.

---

## Building from Source

```bash
cd crates/mt5-bridge-py

# Build the Windows cdylib for Wine
PYO3_CROSS_PYTHON_VERSION=3.14 \
PYO3_CROSS_PYTHON_IMPLEMENTATION=CPython \
cargo build --release --target x86_64-pc-windows-gnu --features async

# Install the .pyd into your Wine Python
cp target/x86_64-pc-windows-gnu/release/mt5_bridge_py.dll \
   ~/.wine/drive_c/Python314/mt5_bridge_py.pyd
```

Or use `maturin` with a native Windows Python interpreter.

---

## License

MIT. See [LICENSE](../LICENSE).

> **Disclaimer:** This is an unofficial open-source project and is not affiliated with MetaQuotes Ltd. or MetaTrader 5. Trading carries risk — always test on a Demo account before running live strategies.
