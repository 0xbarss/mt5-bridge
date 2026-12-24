# Migrating from the Official `MetaTrader5` Python Package

This guide helps Python users migrate from the official MetaQuotes `MetaTrader5` package to `mt5_bridge_py`.

Unlike the official package (which embeds an in-process IPC client tied to a single Windows terminal), `mt5_bridge_py` connects over Windows Named Pipes to the `mt5_bridge.mq5` Expert Advisor. That enables both synchronous (`Client`) and native `asyncio` (`AsyncClient`) clients, multi-terminal management (`Mt5Manager`), push event streaming, and typed safety/reconciliation primitives (`OrderManager`).

---

## 1. Connection & Lifecycle

| Official `MetaTrader5` | `mt5_bridge_py` | Notes |
| :--- | :--- | :--- |
| `mt5.initialize(login=..., password=..., server=...)` | `Client.connect_with_secret(secret)` or `Client.connect(login, password, server)` | The EA defaults to `InpRequireSecret = true`, so `connect_with_secret(...)` (or `connect_with_pipe(pipe, secret=...)`) is the standard entry point. `Client()` connects with an empty secret and requires `InpRequireSecret = false` on the EA. In `connect`, `password` is the bridge pipe secret (`InpPipeSecret`), not the broker account password; `login`/`server` only cross-check the terminal already logged in to MT5. |
| `mt5.login(login, password, server)` | `Client.connect(login, password, server)` | The EA must already be attached to a logged-in MT5 terminal; this validates the pipe secret and optional login/server against that session and does not start a new broker login. |
| `mt5.shutdown()` | `client.shutdown()` | Closes the pipe connection (or `await client.shutdown()` on `AsyncClient`). |
| `mt5.last_error()` | `client.last_error()` / `mt5_bridge_py.last_error()` | Returns `(code, message)`. In `mt5_bridge_py`, failures raise typed `Mt5Error` subclasses (`ExecutionUnknown`, `Rejected`, `PreflightRejected`, `RiskRejected`, `Transmission`, `StreamError`). |
| *(single terminal only)* | `Mt5Manager()` | Manage multiple named terminals concurrently (`mgr.connect(...)` / `await mgr.connect_async(...)`). |

### Terminal Startup and `initialize()`

`mt5_bridge_py` does not expose `initialize()` and does not launch, configure, or shut down MetaTrader 5 terminals. There are no `path`, `portable`, `login`, `server`, or `timeout` startup options: the terminal must already be running and logged in, with `mt5_bridge.mq5` attached to a chart (see [Getting Started](../getting-started/install-ea.md)). Client `connect_*` calls then attach to the EA's named pipe only; their `login`/`server` arguments cross-check the already active terminal session rather than starting one.

To automate terminal login and EA attachment on Windows or Wine, use the scripts in [`mql5/autostart/`](../../mql5/autostart/README.md).

---

## 2. Function Mapping

### Account, Symbols & Quotes

| Official `MetaTrader5` | `mt5_bridge_py` | Notes |
| :--- | :--- | :--- |
| `mt5.account_info()` | `client.account_info()` | Returns `PyAccountInfo` with official account fields (`login`, `balance`, `equity`, `margin_free`, broker-reported `profit` and `margin_level`, `name`, `server`, `currency`, `company`, etc.). |
| `mt5.terminal_info()` | `client.terminal_info()` | Returns `PyTerminalInfo` with official terminal fields (`build`, `connected`, `trade_allowed`, `dlls_allowed`, `ping_last`, `company`, `name`, `language`, `path`, `data_path`, `commondata_path`, etc.). |
| `mt5.symbols_total()` | `client.symbols_total()` | Returns `int`. |
| `mt5.symbols_get(group=...)` | `client.symbols(group=...)` or `client.symbols_get(group=...)` | Both accept an optional `group` glob filter (e.g. `"*USD*"`). |
| `mt5.symbol_info(symbol)` | `client.symbol_info(symbol)` | Cached by default; use `symbol_info_fresh(symbol)` to bypass cache. |
| `mt5.symbol_info_tick(symbol)` | `client.symbol_tick(symbol)` | Returns `PyTick` (also has `.spread()`, `.mid()`, `.as_namedtuple()`). |
| `mt5.symbol_select(symbol, enable)` | `client.symbol_select(symbol, enable)` | Adds/removes symbol from Market Watch. |

### Historical Bars & Rates

| Official `MetaTrader5` | `mt5_bridge_py` | Notes |
| :--- | :--- | :--- |
| `mt5.copy_rates_range(symbol, tf, date_from, date_to)` | `client.copy_rates_range(symbol, tf, from_, to)` / `client.copy_rates_np(...)` | `copy_rates_range` (alias `copy_rates`) returns `list[Rate]` with `volume` (also `tick_volume`), `spread`, and `real_volume`; `copy_rates_np` returns a 60-byte NumPy structured array (or dict of typed arrays if NumPy is not installed). |
| `mt5.copy_rates_from(symbol, tf, date_from, count)` | `client.copy_rates_from(symbol, tf, date_from, count)` | Returns up to `count` `Rate` objects ending at or before `date_from` (UTC seconds), in chronological order. |
| `mt5.copy_rates_from_pos(symbol, tf, start_pos, count)` | `client.copy_rates_from_pos(symbol, tf, start_pos, count)` | Returns up to `count` `Rate` objects starting at bar index `start_pos` (`0` = current bar), in chronological order. |
| `mt5.copy_ticks_from(symbol, date_from, count, flags)` | `client.copy_ticks_from(symbol, date_from, count, flags)` | Returns up to `count` `Tick` objects starting from `date_from` (UTC seconds), filtered by `COPY_TICKS_ALL`/`INFO`/`TRADE`. |
| `mt5.copy_ticks_range(symbol, date_from, date_to, flags)` | `client.copy_ticks_range(symbol, date_from, date_to, flags)` | Returns `Tick` objects within `[date_from, date_to]` (UTC seconds), filtered by `COPY_TICKS_ALL`/`INFO`/`TRADE`, auto-chunked for large ranges. |
| *(large ranges)* | `client.copy_rates_chunked(...)` / `copy_rates_chunked_np(...)` | Automatically splits large ranges into chunks. `copy_rates_chunked_cancellable` accepts a `CancelToken`. |
| *(OHLCV bars)* | `client.copy_bars(symbol, tf, from_, to)` / `client.copy_bars_np(...)` | Returns `list[PyBar]` or 48-byte NumPy structured array (dict of typed arrays as the fallback). |

### Trading, Orders, Positions & Deals

| Official `MetaTrader5` | `mt5_bridge_py` | Notes |
| :--- | :--- | :--- |
| `mt5.order_send(request)` | `client.order_send(symbol, order_type, volume, price, sl=0.0, tp=0.0, ...)` | Keyword/positional parameters instead of a dict. Use `OrderManager.submit_order(...)` for idempotent `client_order_id` tracking and automatic reconciliation. |
| `mt5.positions_total()` | `client.positions_total()` | Returns `int`. |
| `mt5.positions_get(symbol=..., group=..., ticket=...)` | `client.positions(magic=None, symbol=None, group=None, ticket=None)` | Supports filtering by `magic`, `symbol`, `group`, or `ticket`. |
| `mt5.orders_total()` | `client.orders_total()` | Returns `int`. |
| `mt5.orders_get(symbol=..., group=..., ticket=...)` | `client.pending_orders(magic=None, symbol=None, group=None, ticket=None)` | Supports filtering by `magic`, `symbol`, `group`, or `ticket`. |
| `mt5.history_deals_total(date_from, date_to)` | `client.history_deals_total(from_, to)` | Returns `int`. |
| `mt5.history_orders_total(date_from, date_to)` | `client.history_orders_total(from_, to)` | Returns `int`. |
| `mt5.history_orders_get(date_from, date_to, group=..., ticket=..., position=...)` | `client.history_orders(from_, to, group=None, ticket=None, position=None)` | Supports filtering by symbol group mask, ticket, or position id; a ticket or position filter searches all available history. |
| `mt5.history_deals_get(date_from, date_to, ...)` | `client.deals(from_, to, magic=None, symbol=None, group=None, ticket=None, position=None)` | Supports filtering by `magic`, `symbol`, symbol group mask, deal ticket, or position id; a ticket or position filter searches all available history, and results are paged automatically. |
| *(close by opposite/partial)* | `client.close_position(ticket, volume=None, deviation=None, magic=None)` | `volume` enables partial close. |
| *(modify SL/TP)* | `client.order_modify(ticket, sl_mode, sl, tp_mode, tp)` | Modes are `"keep"`, `"clear"`, or `"set"`. |

---

## 3. Constants & Enums

All standard MT5 constants are exposed at both the package root (`mt5_bridge_py`) and `mt5_bridge_py.constants`, backed by `enum.IntEnum` classes:

- **Timeframes:** `TIMEFRAME_M1` .. `TIMEFRAME_MN1` and `Timeframe.M1` .. `Timeframe.MN1` (numeric values match MT5 `ENUM_TIMEFRAMES`, e.g. `TIMEFRAME_H1 == 16385`). Methods accepting a timeframe take either the `Timeframe`/`int` constant or a string like `"H1"`.
- **Order types:** `ORDER_TYPE_BUY`, `ORDER_TYPE_SELL`, `ORDER_TYPE_BUY_LIMIT`, `ORDER_TYPE_SELL_LIMIT`, `ORDER_TYPE_BUY_STOP`, `ORDER_TYPE_SELL_STOP` and `OrderType.*`. Methods accepting `order_type` take either the `OrderType`/`int` constant or a string like `"buy"`.
- **Filling modes:** `FILLING_MODE_FOK`, `FILLING_MODE_IOC`, `FILLING_MODE_RETURN` and `FillingMode.*`. Methods accepting `type_filling` take the enum, its int code, or a string like `"ioc"`.
- **Order lifetime:** `ORDER_TIME_GTC`, `ORDER_TIME_DAY`, `ORDER_TIME_SPECIFIED`, `ORDER_TIME_SPECIFIED_DAY` and `OrderTypeTime.*`. Methods accepting `type_time` take the enum, its int code, or a string like `"day"`.
- **Deal entry:** `DEAL_ENTRY_IN`, `DEAL_ENTRY_OUT`, `DEAL_ENTRY_INOUT`, `DEAL_ENTRY_OUT_BY` and `DealEntry.*`.
- **Trade retcodes:** `TRADE_RETCODE_DONE` (`10009`), `TRADE_RETCODE_PLACED` (`10008`), `TRADE_RETCODE_NO_MONEY` (`10019`), etc., plus `TradeRetcode.*`, `classify_retcode(retcode)`, and `mt5_retcode_description(retcode)`.
- **Default magic:** `EA_DEFAULT_MAGIC` (`20240101`), matching `InpMagicNumber` in `mt5_bridge.mq5`.

---

## 4. Return Types & NumPy Compatibility

- The official `MetaTrader5` package returns `namedtuple` objects for single-record queries and `numpy.ndarray` structured arrays for `copy_rates_*`.
- `mt5_bridge_py` returns typed Rust-backed classes (`PyAccountInfo`, `PySymbolInfo`, `PyTick`, `PyBar`, `Rate`, `PyPosition`, `PyWorkingOrder`, `PyHistoryOrder`, `PyDeal`, `PyTradeResult`) with property access and helper methods.
- For drop-in `namedtuple` compatibility on quotes/bars/rates, call `.as_namedtuple()` on `PyTick`, `TickEvent`, `PyBar`, or `Rate`.
- For NumPy structured arrays, use `copy_bars_np`, `copy_rates_np`, `copy_rates_chunked_np`, or `HistoryResult.to_numpy()`. When `numpy` is not installed, these methods return a dict of typed `array.array` columns; `HistoryResult.to_columns()` always returns the same columnar dict.

### Drop-in `compat` module

`mt5_bridge_py.compat` is a thin compatibility layer that mirrors the official `MetaTrader5` package's function signatures and return types (namedtuples, NumPy optional) while delegating to `mt5_bridge_py`'s `Client`/`AsyncClient` bindings under the hood. It is the fastest path for porting existing MT5 Python automation:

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
lot = compat.calculate_lot_size("EURUSD", 1.0, 0.0050, 10_000.0)
compat.shutdown()
```

Key differences from the official package:

- There is **no terminal launch/shutdown**: the MT5 terminal must already be running with `mt5_bridge.mq5` attached; `compat.initialize()` only attaches to the EA's named pipe.
- For offline/fake-pipe testing, pass a pre-connected client: `compat.initialize(client=testing.connect_fake())`.
- `order_send`/`order_check` take an official-MT5-style **request dict** (`action`, `type`, `symbol`, `volume`, `price`, `sl`, `tp`, ...); `order_calc_profit` uses `open_price` (not `open`); `calculate_lot_size(symbol, risk_percent, stop_distance, balance)` returns the risk-based lot size floored to the nearest valid lot step.
- Returns namedtuples (`SymbolInfo`, `Position`, `TradeResult`, `AccountInfo`, `TerminalInfo`, ...) matching official field names (`price_open`, `tick_volume`, `real_volume`, ...).
- NumPy variants `copy_rates_np`/`copy_rates_from_pos_np` return a structured array when `numpy` is installed, falling back to a dict of typed columns otherwise.

---

## 5. Time Semantics

- **`MetaTrader5`:** `copy_rates_*` and tick/deal timestamps are returned in **broker server time** (often UTC+2/UTC+3 with DST), and functions accept Python `datetime` objects or Unix seconds.
- **`mt5_bridge_py`:**
  - Range parameters (`from_`, `to`, `start`, `end`) are **integer Unix timestamps in seconds** (`int`).
  - By default (`InpConvertToUTC = true` in `mt5_bridge.mq5`), the EA converts history and event timestamps from broker server time to **UTC Unix seconds** (and `time_msc` in **UTC Unix milliseconds**). Set `InpConvertToUTC = false` on the EA if you need raw broker server timestamps.
  - `client.ping()` returns **raw broker server time** (`TimeTradeServer()`), not UTC-converted. Use `client.terminal_info()` to read the active `server_time_convention`, `server_utc_offset_seconds`, and `convert_to_utc` settings and determine how timestamps are interpreted.

---

## 6. Trading Safety Differences

- **Secret & magic enforcement:** `mt5_bridge.mq5` defaults to `InpRequireSecret = true` and `InpEnforceMagicNumber = true` (`EA_DEFAULT_MAGIC = 20240101`).
- **Ambiguous execution (`ExecutionUnknown`):** If the pipe disconnects or times out after sending an order, `mt5_bridge_py` raises `ExecutionUnknown` instead of silently retrying. Use `OrderManager.reconcile(client)` / `reconcile_until_settled(client)` to resolve unknown orders safely before retrying.
- **Stop-loss policy:** `SafetyPolicy` defaults to `require_stop_loss=True`; set `SafetyPolicy(require_stop_loss=False)` if your strategy intentionally submits orders without a stop loss.
