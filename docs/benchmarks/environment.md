# Benchmark Environment

## Development Host (Linux + Wine)

| Component | Value |
|-----------|-------|
| OS | Linux |
| CPU | 11th Gen Intel Core i7-1165G7 @ 2.80 GHz, 4 cores / 8 threads |
| Memory | 16 GiB RAM |
| Rust toolchain | stable (edition 2021, MSRV 1.81) |
| Build target | `x86_64-unknown-linux-gnu` (native), `x86_64-pc-windows-gnu` (cross) |
| Wine | wine-11.23, MT5 terminal build 6410 |
| Wine Python | 3.14.10 (CPython, win_amd64 under Wine) |
| MT5 terminal | build 6410, release_date 2026.12.23 |
| MT5 EA | `mt5_bridge.ex5` on `\\.\pipe\mt5bridge` |
| MT5 account | Demo, demo account enabled, live mode disabled |
| Pipe secret | Set via `MT5_PIPE_SECRET` env var |
| Symbol | EURUSD in Market Watch |
| Protocol version | 11 |

## Windows 11 VM

| Component | Value |
|-----------|-------|
| OS | Windows 11 (10.0.26300) |
| CPU | 1 vCPU, Intel64 Family 6 Model 140 Stepping 1 |
| Memory | 5.93 GB RAM |
| Rust toolchain | N/A (native Windows host) |
| Build target | N/A (native Windows executable) |
| Wine | N/A (native Windows) |
| Wine Python | Python 3.14.0 (CPython, win_amd64) |
| MT5 terminal | build 6410, release_date 2026.12.23 |
| MT5 EA | `mt5_bridge.ex5` on `\\.\pipe\mt5bridge` |
| MT5 account | Demo, demo account enabled, live mode disabled |
| Pipe secret | Set via `MT5_PIPE_SECRET` env var |
| Symbol | EURUSD in Market Watch |
| Protocol version | 11 |
| mt5-bridge-py wheel | `mt5_bridge_py-0.10.0-cp314-cp314-win_amd64.whl` |

## Notes

- Wine adds ~2–4x overhead on Rust microbenchmarks and ~100 ns timer granularity; Windows-native values will be lower.
- All MT5-requiring benchmarks (pipe live, Python comparison) need a running MT5 terminal with the bridge EA loaded.
