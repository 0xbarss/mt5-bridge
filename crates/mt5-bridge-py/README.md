<div align="center">

# mt5-bridge-py

[![PyPI](https://img.shields.io/pypi/v/mt5-bridge-py.svg)](https://pypi.org/project/mt5-bridge-py/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](../../LICENSE)
[![Python](https://img.shields.io/badge/python-3.11%2B-blue.svg)](https://www.python.org)
[![Platform: Windows \| Wine](https://img.shields.io/badge/platform-Windows%20%7C%20Wine-lightgrey.svg)]()

</div>

**Python bindings for mt5-bridge - control MetaTrader 5 directly from Python.**

`mt5-bridge-py` gives you synchronous and asynchronous Python clients that talk to MetaTrader 5 over a local Windows Named Pipe. No web sockets, no REST gateways, no network exposure. Just a direct local connection to the `mt5_bridge.mq5` Expert Advisor running inside MT5.

---

## Highlights

| Feature | Description |
| :--- | :--- |
| Sync & Async Client | Synchronous `Client` and Tokio-backed `AsyncClient` from the same code. |
| Multi-Terminal | `Mt5Manager` connects to several MT5 terminals at once. |
| Market Data | Live ticks, market depth, trades, closed bars, and historical bars/ticks. |
| Trading | Place, modify, and close orders with safe retries and idempotent requests. |
| Safety | Built-in kill switch, order retry protection, and pipe secret authentication. |

---

## What You Can Build

- **Algorithmic trading systems**: place, modify, and close orders from Python.
- **Multi-account trading**: manage several MT5 terminals from one process.
- **Market-data collectors**: stream live prices, quotes, and market depth.
- **Automated execution**: route trading signals directly to MT5 with safe retries.
- **Quantitative research**: fetch historical bars, ticks, and deal history for analysis.
- **Trading monitors**: observe positions, orders, and account state in real time.

### Is mt5-bridge-py right for you?

mt5-bridge-py is for developers who want to integrate MetaTrader 5 into Python without being limited to the official Python package.

- **Python developers**: Integrate MT5 into Python workflows with Rust-powered bindings.
- **Quantitative researchers**: Access market data and trading from your own research infrastructure.
- **Algo traders**: Build automated execution systems and consume real-time market events.
- **Infrastructure engineers**: Connect multiple MT5 terminals and build custom trading infrastructure.
- **Data collectors**: Stream live prices, market depth, trades, and closed bars.
- **Historical analysts**: Fetch historical bars, ticks, and deal history for backtesting.

### When mt5-bridge-py might not be the right fit

- You want a ready-to-use trading bot or strategy rather than an integration library.
- You need a fully cross-platform solution without Windows dependencies.
- You only need basic MT5 access and the official Python package already meets your requirements.
- You don't want to run and maintain a MetaTrader 5 terminal and its Expert Advisor.
- You need sub-millisecond execution for high-frequency trading - the local pipe inside MT5 adds delay compared to talking directly to the broker.

---

## Quick Start

### 1. Install

```bash
pip install mt5-bridge-py
```

PyPI provides Windows wheels. For Linux, use Wine or cross-compile from source - see [Installation](../../docs/getting-started/wine-linux.md) for details.

### 2. Connect

```python
import os
import mt5_bridge_py as mb

client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
account = client.account_info()
print(f"Balance: {account.balance:.2f} {account.currency}")
client.shutdown()
```

Before connecting, make sure the Expert Advisor is compiled and attached to a chart in MT5. Full setup: [Getting Started](../../docs/getting-started/install-ea.md).

---

## Documentation

| Topic | Documentation |
| :--- | :--- |
| Python API | [API Reference](../../docs/reference/python-api.md) |
| Quick Start | [Quick Start - Python](../../docs/getting-started/quickstart-python.md) |
| Market Data | [Market Data](../../docs/guides/market-data.md) |
| Placing Orders | [Placing Orders](../../docs/guides/placing-orders.md) |
| Streaming | [Streaming](../../docs/guides/streaming.md) |
| MetaTrader5 Migration | [Migration Guide](../../docs/migration/from-metatrader5.md) |
| Errors & Return Codes | [Errors & Return Codes](../../docs/reference/errors-and-retcodes.md) |
| Changelog | [CHANGELOG](../../CHANGELOG.md) |

---

## License & Contributing

Licensed under the [MIT License](../../LICENSE).

Contributions are welcome. See [CONTRIBUTING.md](../../CONTRIBUTING.md) for guidelines. Report issues at [github.com/0xbarss/mt5-bridge/issues](https://github.com/0xbarss/mt5-bridge/issues).

Build trading infrastructure that talks directly to MetaTrader 5.