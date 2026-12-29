# Testing & Quality Assurance

`mt5-bridge` enforces strict quality gates before any commit. This page documents the full test tooling.

## Rust Test Suites

Run the full test suite (all features, all crates):

```bash
cargo test --all-features
```

Run only the core crate tests:

```bash
cargo test --all-features -p mt5-bridge
```

## Format & Lint

```bash
cargo fmt --all -- --check
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Both must pass clean before commit. Production code (`src/`) must not use `.unwrap()` or `.expect()` — only test modules may.

## Live Wine Tests (Authoritative)

Linux-native `cargo test` is only a smoke check. The authoritative verification is the Windows `.exe` test binaries executed under Wine against a running MetaTrader 5 terminal:

```bash
# Cross-compile
cargo test --all-features -p mt5-bridge --test live_integration --target x86_64-pc-windows-gnu --no-run

# Run under Wine against live MT5 demo
MT5_PIPE_SECRET=test MT5_DEMO_ACCOUNT=1 MT5_REQUIRE_LIVE=1 \
  wine target/x86_64-pc-windows-gnu/debug/live_integration.exe
```

Before running live tests, confirm:
1. MetaTrader 5 terminal is running under Wine.
2. The compiled EA has been reloaded in the terminal.
3. `MT5_PIPE_SECRET`, `MT5_DEMO_ACCOUNT`, `MT5_REQUIRE_LIVE` are set.

## MQL5 Tests (MetaEditor via Wine)

CI does not install MetaTrader 5 or compile the EA, so MQL5 test EAs must be compiled locally with MetaEditor64 under Wine and require `0 errors, 0 warnings`. The MQL5 test scripts live in `mql5/Tests/` and include `../Include/Mt5Bridge/...`, so they must be synced to the MetaTrader `MQL5/Tests/` directory (one level below `MQL5/`) for MetaEditor64 to resolve includes.

```bash
# Sync MQL5 includes and test scripts into the Wine MetaTrader tree
MQL5_DIR="$HOME/.wine/drive_c/Program Files/MetaTrader 5"
mkdir -p "$MQL5_DIR/MQL5/Tests"
cp mql5/Include/Mt5Bridge/*.mqh "$MQL5_DIR/MQL5/Include/Mt5Bridge/"
cp mql5/Tests/*.mq5 "$MQL5_DIR/MQL5/Tests/"

# Run MetaEditor64 from the install directory with relative Windows paths.
cd "$MQL5_DIR"
wine MetaEditor64.exe /compile:"MQL5\\Experts\\mt5_bridge.mq5"
wine MetaEditor64.exe /compile:"MQL5\\Services\\mt5_bridge_service.mq5"
wine MetaEditor64.exe /compile:"MQL5\\Tests\\test_market_data_utc.mq5"

# Confirm the result in the UTF-16 compiler log; MetaEditor's exit status is unreliable.
iconv -f UTF-16LE -t UTF-8 logs/metaeditor.log | tail -20
```

Run MetaEditor from the MetaTrader install directory with relative `MQL5\...` paths; absolute `/compile:` paths containing spaces can be silently ignored. Do not rely on MetaEditor's exit code (it may be non-zero even after a successful compile); verify each log line reports `0 errors, 0 warnings`.

The test EAs are self-contained deterministic regression suites (they run `OnStart` and `Print` PASS/FAIL checks) and do not require a live broker connection or terminal login to compile and execute.

## Python Tests

Run under Wine Python against live MT5:

```bash
# Async streaming suite
MT5_PIPE_SECRET=test wine python.exe crates/mt5-bridge-py/tests/test_streaming_async.py

# Compatibility layer suite
MT5_PIPE_SECRET=test wine python.exe crates/mt5-bridge-py/tests/test_compat.py

# Module import smoke test
wine python.exe -c "import mt5_bridge_py; print(mt5_bridge_py.__version__)"
```

## MSRV

MSRV is pinned at Rust 1.81 for CI. `clap` is pinned to 4.4.18 (clap_lex 0.6.0) for MSRV compatibility:

```bash
cargo +1.81.0 check --all-features
```

## Fuzz Targets

Fuzz targets are defined in `fuzz/Cargo.toml` under `fuzz/fuzz_targets/`. Run from the repo root:

```bash
cargo fuzz
```

## Benchmarks

```bash
cargo bench --bench benchmarks
cargo bench --bench latency_harness
cargo bench --bench push_probe
cargo bench --bench mt5_extensive_benchmark
cargo bench --bench pipe_benchmark
```

## Cross-Compile Examples for Wine

```bash
cargo build --all-features --examples --target x86_64-pc-windows-gnu
```

Run any example under Wine:

```bash
wine target/x86_64-pc-windows-gnu/debug/examples/01_account_info.exe
```

## Related Documents

- [CONTRIBUTING.md](../../CONTRIBUTING.md) — contributing guidelines, commit conventions, PR process
- [Going-Live Checklist](../guides/going-live-checklist.md) — pre-production verification checklist
