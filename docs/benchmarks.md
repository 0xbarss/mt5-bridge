# Performance & Latency Benchmarks

All benchmarks below were measured on this system in release profile (`cargo bench` / `cargo run --release --bench <name>`). Actual numbers vary by CPU, clock speed, and turbo behavior; treat them as representative orders of magnitude.

Run any benchmark locally:

```bash
cargo bench --bench benchmarks
cargo bench --bench latency_harness
cargo bench --bench push_probe
cargo bench --bench mt5_extensive_benchmark
cargo bench --bench pipe_benchmark
```

> **Stop-loss requirement:** The bridge safety policy (`require_stop_loss`) rejects `order_send` / `submit_order` with `sl = 0`. Benchmarks that submit orders include `.stop_loss(1.0800)` to satisfy the safety policy.

---

## 1. Microbenchmarks (`benches/benchmarks.rs`)

Single-operation latency and throughput for the hot path components (500k iterations each unless noted):

| Benchmark Component | Avg Latency | Throughput | Notes |
| :--- | :---: | :---: | :--- |
| `price_to_ticks` | **3.8 ns** | ~264,352,350 ops/sec | Fast integer rounding with float-division bias |
| `ticks_to_price` | **4.5 ns** | ~224,146,093 ops/sec | Monotonic decimal scaling |
| `wire_id` (Crockford base32) | **29.7 ns** | ~33,633,535 ops/sec | 64-bit non-cryptographic wire token hashing |
| `OrderRequest::validate` | **18.4 ns** | ~54,495,809 ops/sec | Preflight bounds and character set validation |
| `deal_from_raw` (204-byte decoding) | **59.8 ns** | ~16,728,089 ops/sec | Zero-copy ABI deserialization (protocol v9 deal record) |
| `position_from_raw` (184-byte decoding) | **48.3 ns** | ~20,707,673 ops/sec | Zero-copy ABI deserialization |
| `tick_from_event` (88-byte push tick) | **20.2 ns** | ~49,616,273 ops/sec | Protocol v9 push tick event decoding |
| `trade_event_from_raw` (176B) | **50.3 ns** | ~19,893,058 ops/sec | Protocol v9 trade transaction decoding |
| `book_event_from_raw` (72B) | **21.1 ns** | ~47,453,678 ops/sec | Protocol v9 DOM depth event decoding |
| `event_bus_dispatch_tick` | **93.3 ns** | ~10,717,845 ops/sec | Tokio broadcast fanout to symbol subscribers |
| `event_bus_dispatch_trade` | **87.4 ns** | ~11,438,467 ops/sec | Tokio broadcast trade event distribution |
| `tick_sub.try_recv` (`Latest`) | **93.8 ns** | ~10,655,540 ops/sec | Low-latency execution stream retrieval |
| `tick_sub.try_recv` (`Lossless`) | **94.6 ns** | ~10,575,927 ops/sec | Lossless recording stream retrieval |
| `submit_order` (single-owner) | **55,319.9 ns** | ~18,077 ops/sec | Order validation + dispatch (with valid SL) |
| `reconcile_snapshot` (50 orders) | **14,096.4 ns** | ~70,940 ops/sec | Multi-attribute snapshot & deal matching |
| `SharedOrderManager` (4 threads) | **623.6 ns** | ~1,603,695 ops/sec | Multi-threaded lock & journal throughput |

---

## 2. Latency Distribution Harness (`benches/latency_harness.rs`)

Percentile latency distribution over 100k samples (min / avg / p50 / p90 / p99 / p99.9 / max):

| Operation | Min (ns) | Avg (ns) | p50 (ns) | p90 (ns) | p99 (ns) | p99.9 (ns) | Max (ns) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `tick_arithmetic` (price_to_ticks) | 20 | 27.7 | 25 | 28 | 31 | 36 | 85,684 |
| `wire_id` (Crockford base32) | 49 | 63.4 | 55 | 62 | 94 | 240 | 138,107 |
| `order_request` (build + validate) | 54 | 113.9 | 84 | 111 | 152 | 292 | 780,565 |
| `trade_event_from_raw` (decode) | 53 | 97.1 | 96 | 110 | 125 | 275 | 262,983 |
| `position_book` (`apply_trade_event`) | 154 | 395.9 | 277 | 374 | 1,450 | 4,292 | 2,282,980 |
| `wal` (`record_intent` buffer) | 2,588 | 7,697.9 | 3,317 | 3,569 | 5,089 | 24,486 | 11,237,722 |

---

## 3. Push Probe — Event Latency, Jitter & Fanout (`benches/push_probe.rs`)

### Tick push dispatch latency distribution (50,000 samples)

| Metric | Value |
| :--- | :--- |
| Samples | 50,000 |
| Min latency | 104 ns |
| Avg latency | 113.2 ns |
| p50 (median) | 109 ns |
| p95 | 128 ns |
| p99 | 157 ns |
| Max latency | 38,599 ns |
| Jitter (std dev) | 176.6 ns |

### 1→8 Bar push fanout

| Metric | Value |
| :--- | :--- |
| Fanout cycles | 10,000 |
| Subscribers | 8 |
| Total delivery ops | 80,000 |
| Throughput | 38,173,512 delivery ops/sec |
| ns per delivery | 26.2 ns |

### Lag draining (`StreamMode::Latest`)

| Scenario | Result |
| :--- | :--- |
| 5,000 ticks dispatched while consumer is idle | Consumer's first `try_recv()` returns the freshest tick, skipping all stale quotes |
| Dropped (skipped) ticks | 4,999 reported via `dropped_ticks()` |
| Recovery | Single `try_recv()` drains backlog to latest quote |

---

## 4. Extensive Throughput Benchmark (`benches/mt5_extensive_benchmark.rs`)

| Benchmark | Iterations | Latency | Throughput | Notes |
| :--- | :---: | :---: | :---: | :--- |
| `rates_to_bars` conversion (10k chunks) | 100 | 19,032.5 ns | ~52,542 ops/sec | Raw `Mt5Rate` → clean `Bar` conversion |
| `position_book` (1,000 pos snapshot) | 100 | 79,255.6 ns | ~12,617 ops/sec | `PositionBook::apply_snapshot` with 1,000 positions |
| `wal` (10,000 updates batch) | 10,000 | 4,659.8 ns | ~214,601 ops/sec | `WalOrderStore::record_update` batch ingest |
| `wal` (compaction prune 10k orders) | 10 | 16,440.5 ns | ~60,825 ops/sec | Prune + compact 10k client order IDs |
| `shared_mgr` concurrent (8 threads, 5k ops each) | 40,000 total | 998.5 ns | ~1,001,532 ops/sec | `SharedOrderManager` multi-threaded submission |

---

## 5. Direct Named Pipe & Multi-Terminal (`benches/pipe_benchmark.rs`)

Measured in release profile across in-process duplex transport and live Wine Named Pipe → MQL5 EA (`\\.\pipe\mt5bridge`):

| Scenario | P50 Latency | P99 / Throughput | Notes |
| :--- | :---: | :---: | :--- |
| Offline duplex `ping` | **13 µs** | P99 **43 µs** / **63.8k req/s** | Single-client multiplexed round-trip |
| Offline duplex `account_info` | **13 µs** | P99 **23 µs** / **69.4k req/s** | Transport + frame serialization |
| Offline duplex `symbol_tick` | **18 µs** | P99 **69 µs** / **41.9k req/s** | Transport + frame serialization |
| Offline duplex `positions` | **13 µs** | P99 **35 µs** / **68.4k req/s** | Transport + frame serialization |
| Offline duplex `order_send` | **12 µs** | P99 **29 µs** / **72.5k req/s** | Transport + frame serialization |
| Offline 32-thread `ping` | **70 µs** | P99 **200 µs** / **406.3k req/s** | Multi-threaded client contention |
| Offline `Mt5Manager` (1 → 10 terminals) | **10 → 25 µs** | **82.9k → 316.1k req/s** | Linear multi-terminal scaling |
| Offline 10-terminal slow-terminal isolation | **26 µs** | P99 **106 µs** / **286.0k req/s** | 9 healthy terminals unaffected while 1 stalls 101 ms |
| Live Wine MT5 `ping` | **1,226 µs** | **726.9 req/s** | Single-client Named Pipe → EA (`mt5_bridge.ex5`) |
| Live Wine MT5 `account_info` / `symbol_tick` / `positions` | **1,196–1,254 µs** | **644.1–679.8 req/s** | End-to-end live terminal queries |
| Live Wine MT5 `copy_bars(1000×M1)` | **2,668 µs** | **374.2 req/s** (~374k bars/s) | Bulk OHLCV frame transfer |
| Live Wine MT5 8-thread `ping` | **796 µs** | **7,397.8 req/s** | Concurrent Rust threads against live EA |

---

## 6. Python Bindings & Live Multi-Terminal Dispatch

Measured under Wine Python 3.14.10 (`mt5_bridge_py`) against two live MT5 terminals (`mt5bridge` and `mt5bridge_2`, `secret=os.environ['MT5_PIPE_SECRET']`):

| Metric | Value | Notes |
| :--- | :--- | :--- |
| `ping.rtt_us` (live MT5) | **236–1,224 µs** | Sub-millisecond local Named Pipe RTT |
| `asyncio.gather` 2-terminal `order_send` | **0.05–0.12 ms** dispatch skew | Non-blocking `spawn_blocking` `.await`; wall = `max(t1, t2)` (~212–236 ms broker execution) |
| `ThreadPoolExecutor` 2-terminal `order_send` | **0.09–0.56 ms** dispatch skew | Sync `py.detach` GIL release; wall = `max(t1, t2)` (~209–222 ms broker execution) |
| `register_event_callback(cb)` / `poll_event(ms)` | Live `PyEvent(event_type=1, payload_len=88)` | Streamed ticks delivered via per-client event bus |
| `events_dropped_total()` / `get_orphan_count()` | `u64` counters | Event queue drop & orphan telemetry |
| `async for event in client.events(): ...` | `PyEvent(event_type, payload)` | Async broadcast channel iterator |
| Python test suites | All passing (`test_all_features.py`, `test_async_only.py`) | Zero failures against live MT5 |

---

## 7. Benchmark Environment

- **Rust**: stable (release profile, `--all-features`)
- **Target**: `x86_64-unknown-linux-gnu`
- **MSRV pinned at 1.81** for CI; `clap` pinned to 4.4.18 (clap_lex 0.6.0) for MSRV compatibility
- **Transport**: Direct Rust Windows Named Pipe transport (`tokio::net::windows::named_pipe`)
- **MQL5 EA**: compiled under Wine MetaEditor, 0 errors / 0 warnings
- **Python**: 3.14.10 under Wine, `mt5_bridge_py`

---

## Related Documents

- [Architecture](concepts/architecture.md) — concurrency model, latency expectations
- [API Reference](reference/rust-api.md) — `Mt5Client`, streaming, data structures
- [Streaming](guides/streaming.md) — push vs polling, backpressure policies
- [Protocol Specification](reference/protocol.md) — wire framing, command table, struct layouts
