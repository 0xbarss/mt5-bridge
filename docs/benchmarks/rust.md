# Rust Benchmarks (Wine + Windows VM)

Pure-Rust microbenchmarks and latency distributions. Measured on two hosts:

- **Wine** — Linux development host, Windows exes running under Wine (adds ~2–4x overhead, ~100 ns timer granularity)
- **Windows 11 VM** — native Windows 11, lower latency

## Microbenchmarks (`benchmarks.exe`)

| Benchmark | Wine (ns) | Windows VM (ns) | Notes |
|-----------|-----------|-----------------|-------|
| `tick_arithmetic` (price_to_ticks) | 4.8 | 3.2 | Fast integer rounding with float-division bias |
| `tick_arithmetic` (ticks_to_price) | 26.8 | 16.4 | Monotonic decimal scaling |
| `wire_id` (Crockford-base32 hash token) | 66.6 | 53.5 | 64-bit non-cryptographic wire token hashing |
| `order_request_validate` | 22.9 | 19.9 | Preflight bounds and character set validation |
| `deal_from_raw` (204-byte wire decoding) | 203.4 | 111.2 | Zero-copy ABI deserialization (protocol v10 deal record) |
| `position_from_raw` (184-byte wire decoding) | 174.4 | 109.8 | Zero-copy ABI deserialization |
| `tick_from_event` (88-byte push tick decoding) | 70.4 | 43.8 | Protocol v10 push tick event decoding |
| `trade_event_from_raw` (176-byte push trade decoding) | 143.1 | 96.6 | Protocol v10 trade transaction decoding |
| `book_event_from_raw` (72-byte push DOM decoding) | 57.7 | 43.3 | Protocol v10 DOM depth event decoding |
| `event_bus_dispatch_tick` (broadcast fanout) | 175.2 | 126.0 | Tokio broadcast fanout to symbol subscribers |
| `event_bus_dispatch_trade` (broadcast fanout) | 283.7 | 182.5 | Tokio broadcast trade event distribution |
| `tick_subscription_try_recv` (StreamMode::Latest) | 226.9 | 137.0 | Low-latency execution stream retrieval |
| `tick_subscription_try_recv` (StreamMode::Lossless) | 213.3 | 149.6 | Lossless recording stream retrieval |
| `order_manager_submit_order` (single-owner) | 68,137.3 | 58,605.1 | Order validation + dispatch (with valid SL) |
| `reconcile_snapshot` (50 orders evaluated) | 19,698.8 | 18,813.6 | Multi-attribute snapshot & deal matching |

## Latency Distribution Harness (`latency_harness.exe`)

Percentile distribution over 100k samples. Wine `Instant` granularity is ~100 ns, so percentile values round to 100 ns steps.

| Operation | Wine p50 (ns) | VM p50 (ns) | Wine p99 (ns) | VM p99 (ns) |
|-----------|---------------|-------------|---------------|-------------|
| `tick_arithmetic` (price_to_ticks) | 100 | 0 | 200 | 100 |
| `wire_id` (Crockford base32) | 200 | 100 | 300 | 100 |
| `order_request` (build + validate) | 200 | 100 | 400 | 200 |
| `trade_event_from_raw` (decode) | 300 | 100 | 400 | 200 |
| `position_book` (apply_trade_event) | 700 | 400 | 2,400 | 500 |
| `wal` (record_intent buffer) | 38,000 | 9,500 | 89,400 | 15,500 |

## Push Probe (`push_probe.exe`)

| Metric | Wine | Windows VM |
|--------|------|------------|
| Tick push dispatch — p50 | 400 ns | 100 ns |
| Tick push dispatch — p99 | 400 ns | 200 ns |
| Tick push dispatch — avg | 421.8 ns | 147.0 ns |
| 1→8 Bar fanout throughput | 25,913,449 ops/s | 38,268,357 ops/s |
| 1→8 Bar fanout — ns/delivery | 38.6 ns | 26.1 ns |

## Extensive Throughput Benchmark (`mt5_extensive_benchmark.exe`)

| Benchmark | Wine (ns) | VM (ns) | Notes |
|-----------|-----------|---------|-------|
| `rates_to_bars` conversion (10k chunks) | 175,992.0 | 13,268.0 | Raw `Mt5Rate` → clean `Bar` conversion |
| `position_book` (1,000 pos snapshot) | 142,708.0 | 64,637.0 | `PositionBook::apply_snapshot` with 1,000 positions |
| `wal` (10,000 updates batch) | 51,727.8 | 23,680.3 | `WalOrderStore::record_update` batch ingest |
| `wal` (compaction prune 10k orders) | 11,889,220.0 | 25,856,370.0 | Prune + compact 10k client order IDs |
| `shared_mgr` concurrent (8 threads) | 1,189.7 | 520.8 | `SharedOrderManager` multi-threaded submission |
