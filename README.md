<div align="center">

# mt5-bridge

[![Crates.io](https://img.shields.io/crates/v/mt5-bridge.svg)](https://crates.io/crates/mt5-bridge)
[![PyPI](https://img.shields.io/pypi/v/mt5-bridge-py.svg)](https://pypi.org/project/mt5-bridge-py/)
[![Docs.rs](https://docs.rs/mt5-bridge/badge.svg)](https://docs.rs/mt5-bridge)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.81%2B-orange.svg)](https://www.rust-lang.org)
[![Platform: Windows \| Wine](https://img.shields.io/badge/platform-Windows%20%7C%20Wine-lightgrey.svg)]()



**Native, Rust-powered MetaTrader 5 bridge for direct local connection with Rust and Python APIs.**

`mt5-bridge` connects your application directly to MetaTrader 5 through a local pipe. No web sockets, no REST gateways, no network exposure. Just a direct local connection between your Rust or Python code and a native MQL5 Expert Advisor running inside MT5.

</div>

---

## Highlights

| Feature | Description |
| :--- | :--- |
| Direct local connection | Fast, direct connection to MT5 with no network stack. |
| Rust & Python | First-class Rust crate plus Python bindings built on the same core. |
| Real-time Market Data | Live streaming of prices, market depth, trades, and closed bars. |
| Trading & Execution | Place and manage orders, including pending orders and batch submission. |
| Multi-Terminal | Run multiple MT5 terminals and accounts at the same time. |
| Durable State | Crash-safe state recovery and automatic order tracking. |

---

## What You Can Build

- **Algorithmic trading systems**: place, modify, and close orders.
- **Multi-account trading applications**: manage several MT5 terminals from a single process.
- **Real-time market-data collectors**: stream prices, quotes, and market depth with low latency.
- **Automated execution systems**: route trading signals directly to MT5 with safe retries.
- **Quantitative research tools**: fetch historical bars, ticks, and deal history for analysis.
- **Trading monitoring systems**: observe positions, orders, and account state in real time.

### Is mt5-bridge right for you?

mt5-bridge is built for developers who want to integrate MetaTrader 5 into their own applications without being limited to the official Python integration.

- **Rust developers**: Build high-performance trading applications with native Rust APIs.
- **Python developers**: Integrate MT5 into Python workflows with Rust-powered bindings.
- **Quantitative researchers**: Access market data and trading capabilities from your own research infrastructure.
- **Algo traders**: Build automated execution systems, manage positions, and consume real-time market events.
- **Infrastructure engineers**: Connect multiple MT5 terminals and build custom trading infrastructure.
- **Multi-account operators**: Run several MT5 terminals concurrently with independent pipe names.
- **Risk-aware teams**: Use built-in safety features like order retry protection, kill switch, and idempotent request handling.
- **Data collectors**: Stream live prices, market depth, trades, and closed bars with minimal overhead.
- **Historical analysts**: Fetch historical bars, ticks, and deal history for backtesting and research.

### When mt5-bridge might not be the right fit

- You want a ready-to-use trading bot or strategy rather than an integration library.
- You need a fully cross-platform solution without Windows dependencies.
- You only need basic MT5 access and the official Python package already meets your requirements.
- You don't want to run and maintain a MetaTrader 5 terminal and its Expert Advisor.
- You need sub-millisecond execution for high-frequency trading - the local pipe inside MT5 adds delay compared to talking directly to the broker.

---

## Architecture

```mermaid
flowchart TD
    subgraph app["Your Application"]
        PY["Python Application"]
        RS["Rust Application"]
        CORE["mt5-bridge Rust Core"]
        PY -->|PyO3| CORE
        RS --> CORE
    end

    EA["EA Pipe Server"]
    TERM["MetaTrader 5 Terminal"]
    BROKER["Broker Server"]

    CORE -->|"Requests"| EA
    EA -->|"Responses"| CORE
    EA -.->|"Push Events"| CORE
    EA <--> TERM
    TERM <--> BROKER
```

Rust applications interact directly with the Rust core. Python applications use the Python bindings. The Rust core communicates with the MT5 Expert Advisor through a local pipe, and the Expert Advisor interacts with the MetaTrader 5 terminal. See the [architecture documentation](docs/concepts/architecture.md) for details.

---

## Quick Start

### 1. Install the Expert Advisor

Copy [`mql5/Experts/mt5_bridge.mq5`](mql5/Experts/mt5_bridge.mq5) into MT5's `MQL5/Experts/` folder, compile with **F7**, enable **"Allow algorithmic trading"** and **"Allow DLL imports"**, and attach it to a chart. Full setup: [Getting Started](docs/getting-started/install-ea.md).

### 2. Connect from Rust

```toml
[dependencies]
mt5-bridge = "0.10"
```

```rust,no_run
use mt5_bridge::Mt5Client;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Mt5Client::connect_with_secret("my_pipe_secret")?;
    let account = client.account_info()?;
    println!("Balance: {:.2} {}", account.balance, account.currency);
    client.shutdown()?;
    Ok(())
}
```

### 3. Connect from Python

```bash
pip install mt5-bridge-py
```

```python
import os
import mt5_bridge_py as mb

client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
account = client.account_info()
print(f"Balance: {account.balance:.2f} {account.currency}")
client.shutdown()
```

---

## Documentation

| Topic | Documentation |
| :--- | :--- |
| Documentation Index | [Full documentation index](docs/README.md) |
| Getting Started | [Install the EA](docs/getting-started/install-ea.md) |
| Rust API | [API Reference](docs/reference/rust-api.md) |
| Python API | [API Reference](docs/reference/python-api.md) |
| Architecture | [Architecture](docs/concepts/architecture.md) |
| Trading | [Placing Orders](docs/guides/placing-orders.md) |
| Streaming | [Streaming](docs/guides/streaming.md) |
| Benchmarks | [Benchmarks](docs/benchmarks/README.md) |
| Multi-Terminal | [Multi-Terminal](docs/guides/multi-terminal.md) |
| Examples | [Examples](docs/examples.md) |

---

## License & Contributing

Licensed under the [MIT License](LICENSE).

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines. Report issues at [github.com/0xbarss/mt5-bridge/issues](https://github.com/0xbarss/mt5-bridge/issues).

Build trading infrastructure that talks directly to MetaTrader 5.