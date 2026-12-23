# mt5-bridge Documentation Index

Entry point to all `mt5-bridge` documentation. Choose the path that matches what you want to do:

## I want to install and connect

| Goal | Page |
| :--- | :--- |
| Install the EA in MT5 and connect from Rust | [Getting Started](getting-started/install-ea.md) |
| Install the Python package and connect | [Python API](reference/python-api.md) → Quick Start |
| Run under Wine on Linux | [Getting Started](getting-started/install-ea.md) → Step 2 |
| Attach the EA to multiple terminals / accounts | [Multi-Instance](guides/multi-terminal.md) |

## I want to trade from Python

| Goal | Page |
| :--- | :--- |
| First connect, tick, bar, order | [Python API](reference/python-api.md) → Quick Start |
| Place, modify, close orders | [Python API](reference/python-api.md) → Trading |
| Migrate from the official `MetaTrader5` package | [MetaTrader5 Migration Guide](migration/from-metatrader5.md) |
| Async streaming and events | [Python API](reference/python-api.md) → Async Client → Event System |
| Multi-terminal dispatch | [Python API](reference/python-api.md) → Multi-Terminal Manager |
| Go live on a real account | [Going-Live Checklist](guides/going-live-checklist.md) (planned) |

## I want to trade from Rust

| Goal | Page |
| :--- | :--- |
| Connect and place a market order | [Trading](guides/placing-orders.md) → Placing Market Orders |
| Place pending orders with expiration | [Trading](guides/placing-orders.md) → Pending Orders |
| Modify SL/TP on pending orders | [Trading](guides/placing-orders.md) → Placing Market Orders |
| Reconciliation and idempotency | [Trading](guides/placing-orders.md) → Order Idempotency & Reconciliation |
| Integer tick pricing (SL/TP math) | [Trading](guides/placing-orders.md) → Integer Tick Pricing |
| Full method reference | [API Reference](reference/rust-api.md) |

## I want real-time data streaming

| Goal | Page |
| :--- | :--- |
| Push ticks / bars / trade / book from MT5 | [Streaming](guides/streaming.md) → Real-Time Push Streaming |
| Polling streams as fallback | [Streaming](guides/streaming.md) → Polling-Based Streams |
| Backpressure and loss semantics | [Streaming](guides/streaming.md) → Stream Backpressure |
| Python event streaming | [Streaming](guides/streaming.md) → Python Event Streaming |
| Session lifecycle streams | [Streaming](guides/streaming.md) → Session Lifecycle Streams |

## I want to understand how it works

| Goal | Page |
| :--- | :--- |
| IPC architecture, security, state machine | [Architecture](concepts/architecture.md) |
| Pipe secret lifecycle, rotation, ACL | [Secret Lifecycle and Pipe ACL](concepts/secret-lifecycle.md) |
| Binary wire protocol, command table, struct layouts | [Protocol Specification](reference/protocol.md) |
| Protocol version evolution and migration | [Protocol & API Migration Guide](migration/upgrading.md) |
| Performance benchmarks and latency | [Benchmarks](benchmarks/README.md) |

## I have a problem

| Symptom | Page |
| :--- | :--- |
| Pipe connection fails, order rejected, DLL imports | [Troubleshooting](troubleshooting.md) |
| Python wheel build, `AlreadyConnected`, stop-loss rejection | [Troubleshooting](troubleshooting.md) |
| Python import / DLL load failures | [Python crate README](../crates/mt5-bridge-py/README.md) → Troubleshooting |

## Reference (task-oriented)

| Document | Contents |
| :--- | :--- |
| [Getting Started](getting-started/install-ea.md) | EA installation, Wine setup, crate features |
| [Python API](reference/python-api.md) | Sync `Client`, async `AsyncClient`, data classes, event streaming, test suites |
| [API Reference](reference/rust-api.md) | Full Rust `Mt5Client` reference, streaming APIs, data structures, error handling |
| [Architecture](concepts/architecture.md) | IPC architecture, security model, trade execution state machine |
| [Trading](guides/placing-orders.md) | Market orders, pending orders, error handling, `OrderManager` reconciliation |
| [Streaming](guides/streaming.md) | Push vs polling streams, backpressure policies, Python event streaming |
| [Benchmarks](benchmarks/README.md) | Latency, throughput, fanout, jitter stats |
| [Multi-Instance](guides/multi-terminal.md) | Running multiple MT5 terminals/accounts concurrently |
| [Troubleshooting](troubleshooting.md) | Common issues & fixes |
| [Examples](examples.md) | Consolidated code examples (1–15 + Python) |
| [Protocol Specification](reference/protocol.md) | Binary wire protocol, packet framing, command table, packed struct layouts |
| [Protocol & API Migration Guide](migration/upgrading.md) | Protocol evolution and version-to-version migration |
| [MetaTrader5 Migration Guide](migration/from-metatrader5.md) | Migrating from the official `MetaTrader5` Python package |
| [CHANGELOG.md](../CHANGELOG.md) | Release notes and upgrade notes |
| [EA Autostart](../mql5/autostart/README.md) | Unattended terminal and Expert Advisor launch scripts |
| [Python crate README](../crates/mt5-bridge-py/README.md) | Python build, install, and API reference |

---
*Documentation for `mt5-bridge` — an unofficial native API bridge for MetaTrader 5. Not affiliated with MetaQuotes Ltd.*
