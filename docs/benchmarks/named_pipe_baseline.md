# Named-Pipe Performance Baseline

This document records the named-pipe performance baseline for `mt5-bridge` v0.10.0, established before any transport replacement is considered. The objective is to measure the actual performance of the existing named-pipe implementation under controlled workloads so that later transport work can compare against the same scenarios.

## Methodology

All benchmarks run in release profile. Offline benchmarks use in-process tokio duplex streams with a mock EA server that responds to protocol commands with fixed synthetic payloads (no MT5 required). Live benchmarks run the Windows cross-compiled `pipe_benchmark.exe` under Wine against a running MT5 terminal (`terminal64.exe`, build 6410) with the `mt5_bridge.ex5` EA loaded on `\\.\pipe\mt5bridge`.

Measurements cover named-pipe market-data streaming under normal and high tick volumes, command/order submission latency under idle and concurrent workloads, historical-data downloads, event backpressure, and multi-terminal scaling.

### Repeatable procedure

```bash
# 1. Build all benchmarks in release (native Linux)
cargo bench --all-features

# 2. Run each suite individually (native Linux, no MT5 required)
cargo bench --bench benchmarks --all-features
cargo bench --bench latency_harness --all-features
cargo bench --bench mt5_extensive_benchmark --all-features
cargo bench --bench push_probe --all-features
cargo bench --bench pipe_benchmark --all-features

# 3. Cross-compile the pipe benchmark for Windows and run live under Wine
cargo build --release --bench pipe_benchmark --target x86_64-pc-windows-gnu --all-features
MT5_PIPE_SECRET=<secret> MT5_BENCH_LIVE=1 wine \
  target/x86_64-pc-windows-gnu/release/build/mt5-bridge/*/out/pipe_benchmark-*.exe --live
```

## Environment

| Component | Value |
|-----------|-------|
| OS | Linux (development host) |
| CPU | 11th Gen Intel Core i7-1165G7 @ 2.80 GHz, 4 cores / 8 threads |
| Memory | 16 GiB RAM |
| Rust toolchain | stable (edition 2021, MSRV 1.81) |
| Build targets | `x86_64-unknown-linux-gnu` (native), `x86_64-pc-windows-gnu` (cross) |
| Wine | wine-11.23 |
| MT5 terminal | build 6410, release_date 2026.12.23 |
| MT5 EA | `mt5_bridge.ex5` on `\\.\pipe\mt5bridge` |
| MT5 account | Demo, demo account enabled, live mode disabled |
| Pipe secret | Set via `MT5_PIPE_SECRET` env var |
| Symbol | EURUSD in Market Watch |
| Protocol version | 11 |

Notes:
- Wine adds ~2–4x overhead on Rust microbenchmarks and ~100 ns timer granularity; Windows-native values will be lower.
- All MT5-requiring benchmarks (pipe live) need a running MT5 terminal with the bridge EA loaded.
- The `live reconnect + auth + ping` measurement is dominated by MQL5 EA named-pipe recreation on disconnect (~200 ms), not client transport overhead.

## Results

### A. Offline Direct Transport (in-process duplex, release profile)

These measure client↔server round-trip latency over tokio duplex streams with a mock EA server responding instantly.

| Benchmark | N | P50 (µs) | P95 (µs) | P99 (µs) | Max (µs) | Req/s |
|-----------|---|----------|----------|----------|----------|-------|
| ping | 2,000 | 12 | 14 | 16 | 384 | 76,455 |
| account_info | 2,000 | 12 | 14 | 20 | 436 | 73,916 |
| symbol_tick (EURUSD) | 2,000 | 11 | 13 | 20 | 458 | 79,461 |
| positions | 2,000 | 11 | 13 | 20 | 498 | 77,055 |
| order_send | 2,000 | 12 | 14 | 18 | 472 | 74,093 |
| ping concurrent (32 threads) | 16,000 | 80 | 108 | 155 | 600 | 366,454 |
| reconnect + auth + ping (50x) | 50 | 83 | 172 | 381 | 381 | 7,127 |

### B. Event Backpressure & Drop Observability

Flooding 6,000 tick events into the bounded event queue while no consumer drains:

| Measurement | Value |
|-------------|-------|
| ping_ok (control plane unblocked during flood) | true |
| ping latency during flood | 205 µs |
| events_dropped_total | 0 |

### C. Multi-Terminal Mt5Manager Scaling

| Terminals | Pings per terminal | P50 (µs) | P99 (µs) | Req/s (aggregate) |
|-----------|-------------------|----------|----------|-------------------|
| 1 | 500 | 12 | 46 | 67,877 |
| 2 | 500 | 12 | 19 | 140,821 |
| 5 | 500 | 19 | 46 | 207,335 |
| 10 | 500 | 28 | 115 | 284,032 |

### D. Multi-Terminal Isolation (1 slow terminal + 9 healthy)

| Scenario | P50 (µs) | P99 (µs) | Req/s |
|----------|----------|----------|-------|
| 9 healthy terminals (isolated from slow) | 27 | 93 | 275,620 |
| 1 slow terminal (100 ms stall) | 101,524 | 101,575 | 9.9 |

### E. Live Named Pipe (Wine, MT5 build 6410, `\\.\pipe\mt5bridge`)

| Benchmark | N | P50 (µs) | P95 (µs) | P99 (µs) | Max (µs) | Req/s |
|-----------|---|----------|----------|----------|----------|-------|
| live ping | 200 | 105 | 130 | 221 | 921 | 9,001 |
| live account_info | 200 | 85 | 126 | 749 | 921 | 9,529 |
| live symbol_tick (EURUSD) | 200 | 107 | 144 | 920 | 975 | 8,271 |
| live positions | 200 | 107 | 146 | 584 | 940 | 8,235 |
| live copy_bars 1000xM1 (EURUSD) | 50 | 877 | 1,712 | 1,830 | 1,830 | 1,015 |
| live ping concurrent (8 threads) | 400 | 403 | 487 | 550 | 556 | 18,631 |
| live reconnect + auth + ping (10x) | 10 | 215,684 | 220,118 | 220,118 | 220,118 | 4.7 |

### F. Windows Offline Duplex (in-process, no MT5)

| Benchmark | N | P50 (µs) | P95 (µs) | P99 (µs) | Max (µs) | Req/s |
|-----------|---|----------|----------|----------|----------|-------|
| ping | 2,000 | 12 | 14 | 17 | 412 | 78,372 |
| account_info | 2,000 | 12 | 17 | 3,356 | 34,559 | 9,288 |
| symbol_tick (EURUSD) | 2,000 | 12 | 13 | 17 | 127 | 78,862 |
| positions | 2,000 | 12 | 14 | 16 | 1,510 | 73,607 |
| order_send | 2,000 | 12 | 13 | 16 | 72 | 79,924 |
| ping concurrent (32 threads) | 16,000 | 155 | 2,365 | 7,271 | 9,275 | 66,730 |
| reconnect + auth + ping (50x) | 50 | 183 | 221 | 440 | 440 | 3,265 |

### F. Microbenchmarks (pure-Rust, hot-path components)

| Benchmark | Latency | Throughput |
|-----------|---------|------------|
| tick_arithmetic (price_to_ticks) | 3.9 ns/op | 259,146,713 ops/s |
| tick_arithmetic (ticks_to_price) | 4.4 ns/op | 225,926,922 ops/s |
| wire_id (Crockford-base32 hash token) | 29.7 ns/op | 33,616,598 ops/s |
| order_request_validate | 21.1 ns/op | 47,293,365 ops/s |
| deal_from_raw (204-byte wire decoding) | 54.0 ns/op | 18,529,005 ops/s |
| position_from_raw (184-byte wire decoding) | 42.6 ns/op | 23,482,926 ops/s |
| tick_from_event (88-byte push tick decoding) | 20.0 ns/op | 49,992,126 ops/s |
| trade_event_from_raw (176-byte push trade decoding) | 41.8 ns/op | 23,947,520 ops/s |
| book_event_from_raw (72-byte push DOM decoding) | 20.1 ns/op | 49,710,649 ops/s |
| event_bus_dispatch_tick (broadcast fanout) | 91.0 ns/op | 10,990,196 ops/s |
| event_bus_dispatch_trade (broadcast fanout) | 80.5 ns/op | 12,428,415 ops/s |
| tick_subscription_try_recv (StreamMode::Latest) | 93.8 ns/op | 10,655,719 ops/s |
| tick_subscription_try_recv (StreamMode::Lossless) | 89.4 ns/op | 11,188,418 ops/s |
| order_manager_submit_order (single-owner) | 34,135.5 ns/op | 29,295 ops/s |
| reconcile_snapshot (50 orders evaluated) | 14,152.7 ns/op | 70,658 ops/s |
| shared_order_manager (4 threads concurrent) | 561.0 ns/op | 1,782,552 ops/s |

### H. Latency Distribution Harness (percentiles, 100k samples)

| Operation | p50 (ns) | p99 (ns) | p99.9 (ns) |
|-----------|----------|----------|------------|
| tick_arithmetic (price_to_ticks) | 25 | 29 | 73 |
| wire_id (Crockford base32) | 53 | 63 | 178 |
| order_request (build + validate) | 71 | 106 | 150 |
| trade_event_from_raw (decode) | 62 | 112 | 288 |
| position_book (apply_trade_event) | 180 | 1,004 | 2,882 |
| wal (record_intent buffer) | 5,482 | 8,360 | 36,964 |

### I. Extensive Throughput Benchmark

| Benchmark | Latency | Throughput |
|-----------|---------|------------|
| rates_to_bars conversion (10k chunks) | 19,928.8 ns/op | 50,179 ops/s |
| position_book (1,000 pos snapshot) | 101,304.6 ns/op | 9,871 ops/s |
| wal (10,000 updates batch) | 7,596.7 ns/op | 131,637 ops/s |
| wal (compaction prune 10k orders) | 14,443.7 ns/op | 69,234 ops/s |
| shared_mgr concurrent (8 threads) | 634.2 ns/op | 1,576,781 ops/s |

### J. Push Probe (EventBus dispatch latency & jitter)

| Metric | Value |
|--------|-------|
| Samples | 50,000 |
| Min latency | 103 ns |
| Avg latency | 111.0 ns |
| p50 (median) | 109 ns |
| p95 | 119 ns |
| p99 | 131 ns |
| Max latency | 13,349 ns |
| Jitter (SD) | 68.1 ns |
| 1→8 fanout throughput | 35,905,096 delivery ops/s (27.9 ns/delivery) |
| StreamMode::Latest lag drain (4,999 stale ticks) | Successfully recovered freshest quote |

### K. EA Process Utilization (under Wine, idle)

| Metric | Value |
|--------|-------|
| terminal64.exe CPU | ~4.8% |
| terminal64.exe memory | ~1.9% |

## Identified Bottlenecks

1. **Live pipe RTT (~85–107 µs p50) is ~7–9x slower than offline duplex (~12 µs p50 on Windows)** — the dominant factor is Wine named-pipe overhead plus MQL5 EA processing, not the Rust client transport.

2. **`live reconnect + auth + ping` (~210 ms p50)** is dominated by MQL5 EA named-pipe teardown and recreation on each client disconnect. This is EA-side pipe recreation overhead, not client transport overhead. Connection churn should be minimized.

3. **`order_manager_submit_order` (~34 µs per order, single-owner)** is the most expensive Rust hot-path operation (~34,000 ns), driven by order validation and dispatch. This is ~800x slower than wire decoding (~42–54 ns) and ~370x slower than tick event dispatch (~91 ns).

4. **WAL `record_intent` (~5.5 µs p50, ~37 µs p99.9)** is the most expensive persistence operation. Compaction pruning 10k orders takes ~14.4 ms.

5. **Single slow terminal stalls the shared `Mt5Manager` command path** (100 ms stall → p50 101 ms for that terminal), but healthy terminals remain isolated (p50 27 µs). Command processing is per-terminal isolated within `Mt5Manager`.

6. **Push dispatch is very fast** (~109 ns p50, 68 ns jitter SD), and fanout to 8 subscribers achieves ~35.9M deliveries/s. EventBus is not a bottleneck.

## Conclusions

- The live Wine pipe RTT (~89–108 µs) is the transport-cost target; offline duplex is already ~11–12 µs, so the Win32 named-pipe syscall/EAPI boundary dominates.
- Connection churn is expensive (~210 ms reconnect); transport design should avoid requiring full teardown/recreation on client reconnect.
- Order submission (~34 µs) and WAL persistence (~5.5 µs) are Rust-side application-logic costs that a transport change would not directly reduce.
- EventBus push dispatch (~109 ns) and fanout (~35.9M ops/s) are already not bottlenecks; any replacement transport should not regress these.
- Multi-terminal command processing is already terminal-isolated; any market-data transport change should preserve command isolation.

## Related Documents

- `docs/benchmarks/README.md` — benchmark suite overview and how to run
- `docs/benchmarks/pipe.md` — live named-pipe benchmark results (Wine vs Windows)
- `docs/benchmarks/rust.md` — Rust microbenchmark results
- `docs/benchmarks/environment.md` — benchmark environment specs
- `benches/pipe_benchmark.rs` — live named-pipe benchmark source
- `benches/benchmarks.rs`, `benches/latency_harness.rs`, `benches/mt5_extensive_benchmark.rs`, `benches/push_probe.rs` — microbenchmark sources
