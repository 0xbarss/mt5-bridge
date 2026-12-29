# Rust Benchmarks (Wine + Windows)

Pure-Rust microbenchmarks and latency distributions. Measured on two hosts defined in `environment.md`:

- **Wine** — Linux development host, Windows exes running under Wine (adds ~2–4x overhead, ~100 ns timer granularity)
- **Windows** — native Windows 11, lower latency

## Microbenchmarks (`benchmarks.exe`)

| Benchmark | Wine (ns) | Windows (ns) | Notes |
|-----------|-----------|---------|-------|
| `tick_arithmetic` (price_to_ticks) | 4.3 | 3.4 | Fast integer rounding with float-division bias |
| `tick_arithmetic` (ticks_to_price) | 26.8 | 16.8 | Monotonic decimal scaling |
| `wire_id` (Crockford-base32 hash token) | 67.2 | 57.5 | 64-bit non-cryptographic wire token hashing |
| `order_request_validate` | 23.1 | 20.4 | Preflight bounds and character set validation |
| `deal_from_raw` (204-byte wire decoding) | 123.2 | 110.7 | Zero-copy ABI deserialization (protocol v10 deal record) |
| `position_from_raw` (184-byte wire decoding) | 107.3 | 105.5 | Zero-copy ABI deserialization |
| `tick_from_event` (88-byte push tick decoding) | 48.8 | 44.5 | Protocol v10 push tick event decoding |
| `trade_event_from_raw` (176-byte push trade decoding) | 106.7 | 107.0 | Protocol v10 trade transaction decoding |
| `book_event_from_raw` (72-byte push DOM decoding) | 48.5 | 44.5 | Protocol v10 DOM depth event decoding |
| `event_bus_dispatch_tick` (broadcast fanout) | 161.0 | 130.5 | Tokio broadcast fanout to symbol subscribers |
| `event_bus_dispatch_trade` (broadcast fanout) | 236.6 | 218.8 | Tokio broadcast trade event distribution |
| `tick_subscription_try_recv` (StreamMode::Latest) | 167.5 | 135.8 | Low-latency execution stream retrieval |
| `tick_subscription_try_recv` (StreamMode::Lossless) | 167.1 | 135.9 | Lossless recording stream retrieval |
| `order_manager_submit_order` (single-owner) | 65,467.2 | 57,775.7 | Order validation + dispatch (with valid SL) |
| `reconcile_snapshot` (50 orders evaluated) | 21,625.2 | 24,910.6 | Multi-attribute snapshot & deal matching |
| `shared_order_manager` (4 threads concurrent) | 1,070.5 | 956.2 ns/op | Multi-threaded order manager submission |

## Latency Distribution Harness (`latency_harness.exe`)

Percentile distribution over 100k samples. Wine `Instant` granularity is ~100 ns, so percentile values round to 100 ns steps.

| Operation | Wine p50 (ns) | Windows p50 (ns) | Wine p99 (ns) | Windows p99 (ns) |
|-----------|---------------|-------------|---------------|-------------|
| `tick_arithmetic` (price_to_ticks) | 100 | 0 | 200 | 100 |
| `wire_id` (Crockford base32) | 100 | 100 | 200 | 100 |
| `order_request` (build + validate) | 200 | 100 | 500 | 200 |
| `trade_event_from_raw` (decode) | 200 | 100 | 500 | 200 |
| `position_book` (apply_trade_event) | 600 | 400 | 2,600 | 500 |
| `wal` (record_intent buffer) | 103,500 | 9,600 | 348,500 | 18,600 |

## Push Probe (`push_probe.exe`)

| Metric | Wine | Windows |
|--------|------|-----|
| Tick push dispatch — p50 | 200 ns | 100 ns |
| Tick push dispatch — p99 | 300 ns | 200 ns |
| Tick push dispatch — avg | 258.4 ns | 149.1 ns |
| Tick push dispatch — max | 109,200 ns | 72,500 ns |
| Tick push dispatch — jitter (SD) | 911.6 ns | 331.6 ns |
| 1→8 Bar fanout throughput | 25,422,652 ops/s | 37,762,568 ops/s |
| 1→8 Bar fanout — ns/delivery | 39.3 ns | 26.5 ns |
| StreamMode::Latest lag drain (4,999 stale ticks) | Recovered freshest quote | Recovered freshest quote |

## Extensive Throughput Benchmark (`mt5_extensive_benchmark.exe`)

| Benchmark | Wine (ns) | Windows (ns) | Notes |
|-----------|-----------|---------|-------|
| `rates_to_bars` conversion (10k chunks) | 110,436.0 | 16,148.0 | Raw `Mt5Rate` → clean `Bar` conversion |
| `position_book` (1,000 pos snapshot) | 75,387.0 | 69,206.0 | `PositionBook::apply_snapshot` with 1,000 positions |
| `wal` (10,000 updates batch) | 113,994.2 | 24,216.1 | `WalOrderStore::record_update` batch ingest |
| `wal` (compaction prune 10k orders) | 11,219,750.0 | 32,389,450.0 | Prune + compact 10k client order IDs |
| `shared_mgr` concurrent (8 threads) | 1,068.7 | 534.0 | `SharedOrderManager` multi-threaded submission |
