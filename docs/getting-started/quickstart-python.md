# Quick Start — Python

Connect to MetaTrader 5 from Python in 3 steps.

## 1. Install the EA

Follow [Install the Expert Advisor](install-ea.md) to compile `mt5_bridge.mq5` in MetaEditor and attach it to a chart.

## 2. Install the Python package

```bash
pip install mt5-bridge-py
```

PyPI currently provides Windows wheels only; it does not provide a native Linux wheel. Under Wine on Linux, build from source with maturin (see the [Python crate README](../../crates/mt5-bridge-py/README.md) for cross-compile instructions).

## 3. Connect

```python
import os
import mt5_bridge_py as mb

# Connect using only the pipe secret token (recommended).
# Read the secret from the environment, never hardcode it:
client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])

# Account overview
acct = client.account_info()
print(f"Account: {acct.login} ({acct.name}) on {acct.server}")
print(f"Balance: {acct.balance:.2f} {acct.currency}")

# Latest tick
tick = client.symbol_tick("EURUSD")
print(f"EURUSD: {tick.bid:.5f} / {tick.ask:.5f} (spread {tick.spread():.5f})")

client.shutdown()
```

> **Pipe authentication, not broker login:** The Expert Advisor attaches to an already logged-in MT5 terminal. Never pass your live broker account password — pass the shared `InpPipeSecret` token instead, or use `connect_with_secret(secret)`.

## Next Steps

- [Rust Quick Start](quickstart-rust.md) — if you prefer Rust
- [Python API](../reference/python-api.md) — full `Client` / `AsyncClient` reference
- [Placing Orders](../guides/placing-orders.md) — market orders, pending orders, modify, close
- [MetaTrader5 Migration](../migration/from-metatrader5.md) — migrating from the official `MetaTrader5` package
