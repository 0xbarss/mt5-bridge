# Performance & Latency Benchmarks

This folder documents all benchmark suites for **mt5-bridge**: Rust microbenchmarks, the Rust named-pipe benchmark, and the Python head-to-head comparison against the official `MetaTrader5` package.

All numbers below were measured on the development host (Linux + Wine) in release profile. Actual values vary by CPU, clock speed, turbo behavior, and Wine overhead; treat them as representative orders of magnitude.

## Layout

```
docs/benchmarks/
├── README.md        # this file — overview & how to run
├── rust.md          # Rust microbenchmarks (native Linux + Wine)
├── pipe.md          # Rust named-pipe benchmark (offline duplex + live Wine MT5)
├── comparison.md    # Python comparison vs official MetaTrader5 (Wine)
├── environment.md   # Benchmark environment specs
└── named_pipe_baseline.md  # Consolidated named-pipe performance baseline report
```

## Benchmark Suites

| Suite | What it measures | Where to run |
|-------|-----------------|--------------|
| **Rust microbenchmarks** (`rust.md`) | Per-op latency & throughput for hot-path components (encoding, decoding, event bus, order manager) | Native Linux (`cargo bench`) or Wine (Windows exe) |
| **Rust pipe benchmark** (`pipe.md`) | Named-pipe RTT, multi-terminal scaling, live MT5 ping/account/tick/bars | Native Linux (offline duplex) or Wine (`--live` against MT5 EA) |
| **Python comparison** (`comparison.md`) | `mt5_bridge_py` vs official `MetaTrader5`, scenarios s01–s12 | Wine Python against live MT5 terminal |
| **Named-pipe baseline** (`named_pipe_baseline.md`) | Consolidated named-pipe performance baseline: latency percentiles, throughput, drops, command responsiveness, CPU, allocations | Native Linux (`cargo bench`) or Wine (`--live` against MT5 EA) |

## Run Rust Benchmarks Locally

```bash
# All Rust benchmarks (native Linux host)
cargo bench --all-features

# Individual suites
cargo bench --bench benchmarks --all-features
cargo bench --bench latency_harness --all-features
cargo bench --bench push_probe --all-features
cargo bench --bench mt5_extensive_benchmark --all-features
cargo bench --bench pipe_benchmark --all-features
```

## Run Rust Benchmarks Under Wine (Windows exes)

The Windows cross-compiled exes live in the release package. Run under Wine:

```bash
# Microbenchmarks
wine benchmarks.exe
wine latency_harness.exe
wine push_probe.exe
wine mt5_extensive_benchmark.exe

# Live named-pipe benchmark against a running MT5 EA
MT5_PIPE_SECRET=<secret> wine pipe_benchmark.exe --live
```

## Run Python Comparison Benchmarks

Requires Wine with a running MT5 terminal (demo account), `MT5_PIPE_SECRET` set, and both `MetaTrader5` + `mt5_bridge_py` importable under Wine Python.

```bash
cd benches/compare
export MT5_PIPE_SECRET=<secret> MT5_DEMO_ACCOUNT=1 MT5_REQUIRE_LIVE=1

# All scenarios, 3 ABBA rounds
python run.py --scenario all --rounds 3 --n 2000 --warmup 200 --symbol EURUSD --out results/session

# Analyze raw results into markdown
python analyze.py results/session/raw.jsonl results/session/results.md
```

## Related Documents

- [Architecture](../concepts/architecture.md) — concurrency model, latency expectations
- [API Reference](../reference/rust-api.md) — `Mt5Client`, streaming, data structures
- [Protocol Specification](../reference/protocol.md) — wire framing, command table, struct layouts
