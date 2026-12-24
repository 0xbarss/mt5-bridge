# Running on Linux via Wine

MetaTrader 5 runs under Wine on Linux. `mt5-bridge` uses Windows Named Pipes for IPC, which Wine implements through Unix domain sockets (`\\.\pipe\mt5bridge`).

## 1. Run MT5 under Wine

1. Install MT5 inside your Wine prefix:
   ```bash
   wine terminal64.exe
   ```
2. Attach `mt5_bridge.mq5` to a chart inside MT5 (see [Install the Expert Advisor](install-ea.md)).
3. Confirm the EA shows `pipe server ready` in the Experts tab.

## 2. Build the Rust client for Windows

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --target x86_64-pc-windows-gnu --example 01_account_info
wine target/x86_64-pc-windows-gnu/debug/examples/01_account_info.exe
```

Cross-compile all examples:

```bash
cargo build --all-features --examples --target x86_64-pc-windows-gnu
```

## 3. Build the Python client for Wine Python

Build `mt5_bridge_py` (`crates/mt5-bridge-py`) for `x86_64-pc-windows-gnu` and run it under Wine Python 3.11+:

```bash
cd crates/mt5-bridge-py

PYO3_CROSS_PYTHON_VERSION=3.14 \
PYO3_CROSS_PYTHON_IMPLEMENTATION=CPython \
cargo build --release --target x86_64-pc-windows-gnu --features async,json-audit,wal,json-journal,metrics,testing

cp target/x86_64-pc-windows-gnu/release/mt5_bridge_py.dll \
   ~/.wine/drive_c/Python314/mt5_bridge_py.pyd
```

The extension enables the `json-audit`, `wal`, and `metrics` features.

## 4. Run tests under Wine

```bash
MT5_PIPE_SECRET=test MT5_DEMO_ACCOUNT=1 MT5_REQUIRE_LIVE=1 \
  wine target/x86_64-pc-windows-gnu/debug/tests/live_integration.exe
```

## Next Steps

- [Rust Quick Start](quickstart-rust.md)
- [Python Quick Start](quickstart-python.md)
