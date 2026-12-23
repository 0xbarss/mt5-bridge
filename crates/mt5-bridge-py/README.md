# mt5-bridge-py

[![PyPI](https://img.shields.io/pypi/v/mt5-bridge-py.svg)](https://pypi.org/project/mt5-bridge-py/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](../../LICENSE)
[![Author](https://img.shields.io/badge/author-0xbarss-purple.svg)](https://github.com/0xbarss)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Wine-lightgrey.svg)]()
[![Python](https://img.shields.io/badge/python-3.11%2B-blue.svg)](https://www.python.org)
[![Rust](https://img.shields.io/badge/rust-1.81%2B-orange.svg)](https://www.rust-lang.org)
[![MetaTrader 5](https://img.shields.io/badge/MetaTrader-5-green.svg)](https://www.metatrader5.com)

Python bindings (PyO3) for **mt5-bridge** — a fast, lightweight, unofficial native API bridge for MetaTrader 5.

`mt5-bridge-py` exposes the Rust `mt5-bridge` client to Python through a synchronous `Client`, an asynchronous `AsyncClient` (Tokio-backed), and a multi-terminal `Mt5Manager`. It communicates directly with the `mt5_bridge.mq5` Expert Advisor inside MT5 over Windows Named Pipes — no `mt5_bridge.dll` required.

---

## Prerequisites

1. **MetaTrader 5 Terminal** running (Windows natively, or under Wine on Linux).
2. The **`mt5_bridge.mq5` Expert Advisor** compiled and attached to a chart in MT5:
   - Copy `mql5/Experts/mt5_bridge.mq5` to MT5's `MQL5/Experts/` folder.
   - Copy `mql5/Include/Mt5Bridge/` to MT5's `MQL5/Include/` folder.
   - Compile in MetaEditor (F7) — expect `0 errors, 0 warnings`.
   - Enable **"Allow algorithmic trading"** and **"Allow DLL imports"** (Tools → Options → Expert Advisors).
   - Click the green **"Algo Trading"** button in the MT5 toolbar.
   - Drag `mt5_bridge` from the Navigator onto any active chart.
   - The **Experts** tab should show: `MT5Bridge: pipe server ready — waiting for Rust client`.
3. Set the EA input `InpPipeSecret` to match the secret you pass from Python (default used in examples: `"test"`).

## Installation

### From PyPI

```bash
pip install mt5-bridge-py
```

PyPI currently provides Windows wheels only; it does not provide a native Linux wheel.

### From source (maturin)

```bash
pip install maturin
maturin develop --release
```

### From source (cross-compile for Wine on Linux)

```bash
cd crates/mt5-bridge-py

PYO3_CROSS_PYTHON_VERSION=3.14 \
PYO3_CROSS_PYTHON_IMPLEMENTATION=CPython \
cargo build --release --target x86_64-pc-windows-gnu --features async,json-audit,wal,json-journal,metrics,testing

cp target/x86_64-pc-windows-gnu/release/mt5_bridge_py.dll \
   ~/.wine/drive_c/Python314/mt5_bridge_py.pyd
```

Or use `maturin` with a native Windows Python interpreter.

---

## Quick Start

```python
import os
import mt5_bridge_py as mb

# Connect using only the pipe secret token (recommended).
# Read the secret from the environment — never hardcode it:
client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])

# Account overview
acct = client.account_info()
print(f"Account: {acct.login} ({acct.name}) on {acct.server} — {acct.company}")
print(f"Balance: {acct.balance:.2f} {acct.currency}")

# Latest tick
tick = client.symbol_tick("EURUSD")
print(f"EURUSD: {tick.bid:.5f} / {tick.ask:.5f} (spread {tick.spread():.5f})")

# Historical bars (last 24h, M15)
import time
now = int(time.time())
bars = client.copy_bars("EURUSD", "M15", now - 86400, now)
print(f"Fetched {len(bars)} bars")

client.shutdown()
```

> **Pipe authentication, not broker login:** The Expert Advisor attaches to an already logged-in MT5 terminal. Never pass your live broker account password — pass the shared `InpPipeSecret` token instead, or use `connect_with_secret(secret)`.

---

## Documentation

Full API reference and guides live in [`docs/`](../../docs):

| Document | Contents |
| :--- | :--- |
| [Python API](docs/reference/python-api.md) | Sync `Client`, async `AsyncClient`, data classes, event streaming, full test suite |
| [Quick Start — Python](docs/getting-started/quickstart-python.md) | First connect, tick, bar, order from Python |
| [Market Data](docs/guides/market-data.md) | Symbols, ticks, bars, rates, calendar |
| [Placing Orders](docs/guides/placing-orders.md) | Market orders, pending orders, modify, close |
| [Streaming](docs/guides/streaming.md) | Push vs polling, backpressure, Python event streaming |
| [MetaTrader5 Migration](docs/migration/from-metatrader5.md) | Migrating from the official `MetaTrader5` package |
| [Errors & Return Codes](docs/reference/errors-and-retcodes.md) | `Mt5Error` variants, retry guidance, retcode table |
| [CHANGELOG](CHANGELOG.md) | Release notes and upgrade notes |

---

## Testing

Run under Wine Python against live MT5:

```bash
# Sync client end-to-end suite
MT5_PIPE_SECRET=test wine python.exe crates/mt5-bridge-py/tests/test_all_features.py

# Async-only test suite
MT5_PIPE_SECRET=test wine python.exe crates/mt5-bridge-py/tests/test_async_only.py

# Module import smoke test
wine python.exe crates/mt5-bridge-py/tests/test_import.py
```

Rust-side quality gates:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --all-features -p mt5-bridge
```

---

## Author & Contributions

Created and maintained by [**0xbarss**](https://github.com/0xbarss).

Contributions, bug reports, and feature suggestions are welcome! Please check out [**CONTRIBUTING.md**](../../CONTRIBUTING.md) for development guidelines, testing instructions, and commit conventions before submitting pull requests. Feel free to open an issue or pull request at [**github.com/0xbarss/mt5-bridge**](https://github.com/0xbarss/mt5-bridge).

---

## License & Disclaimer

This project is licensed under the **[MIT License](../../LICENSE)**.

> **Disclaimer**: This is an **unofficial** open-source project and is not affiliated, associated, authorized, endorsed by, or in any way officially connected with MetaQuotes Ltd. or MetaTrader 5. Trading foreign exchange, CFDs, and cryptocurrencies carries a high level of risk. Always test your code on a Demo account before running live strategies.
