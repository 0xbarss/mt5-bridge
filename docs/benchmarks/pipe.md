# Rust Named-Pipe Benchmark

Live 2-layer Windows Named Pipe → MT5 EA benchmark, measured against a running MT5 terminal with `mt5_bridge.ex5` loaded on `\\.\pipe\mt5bridge`. Offline duplex benchmarks run in-process without MT5.

Test environments are defined in `environment.md`: **Wine** (Linux + Wine) and **Windows** (native Windows 11).

## Run

```bash
# Live against MT5 EA (Wine only — Windows live not measured in this round)
MT5_PIPE_SECRET=<secret> wine pipe_benchmark.exe --live

# Offline duplex (no MT5 required)
wine pipe_benchmark.exe          # under Wine
pipe_benchmark.exe               # native Windows (Windows)
```

## Live MT5 Results (p50 µs) — Wine

| Benchmark | Wine |
|-----------|------|
| live ping | 105 |
| live account_info | 85 |
| live symbol_tick (EURUSD) | 107 |
| live positions | 107 |
| live copy_bars 1000xM1 (EURUSD) | 877 |
| live ping concurrent (8 threads) | 403 |
| live reconnect + auth + ping (10x) | 215,684 |

### Wine detail

| Benchmark | N | P50 (µs) | P95 (µs) | P99 (µs) | Max (µs) | Req/s |
|-----------|---|----------|----------|----------|----------|-------|
| live ping | 200 | 105 | 130 | 221 | 921 | 9,001 |
| live account_info | 200 | 85 | 126 | 749 | 921 | 9,529 |
| live symbol_tick (EURUSD) | 200 | 107 | 144 | 920 | 975 | 8,271 |
| live positions | 200 | 107 | 146 | 584 | 940 | 8,235 |
| live copy_bars 1000xM1 (EURUSD) | 50 | 877 | 1,712 | 1,830 | 1,830 | 1,015 |
| live ping concurrent (8 threads) | 400 | 403 | 487 | 550 | 556 | 18,631 |
| live reconnect + auth + ping (10x) | 10 | 215,684 | 220,118 | 220,118 | 220,118 | 4.7 |

### Windows offline detail (in-process duplex, no MT5)

| Benchmark | N | P50 (µs) | P95 (µs) | P99 (µs) | Max (µs) | Req/s |
|-----------|---|----------|----------|----------|----------|-------|
| ping | 2,000 | 12 | 14 | 17 | 412 | 78,372 |
| account_info | 2,000 | 12 | 17 | 3,356 | 34,559 | 9,288 |
| symbol_tick (EURUSD) | 2,000 | 12 | 13 | 17 | 127 | 78,862 |
| positions | 2,000 | 12 | 14 | 16 | 1,510 | 73,607 |
| order_send | 2,000 | 12 | 13 | 16 | 72 | 79,924 |
| ping concurrent (32 threads) | 16,000 | 155 | 2,365 | 7,271 | 9,275 | 66,730 |
| reconnect + auth + ping (50x) | 50 | 183 | 221 | 440 | 440 | 3,265 |

> **Note:** `live reconnect + auth + ping` is ~215 ms because the MQL5 EA must tear down and recreate the named pipe instance on each disconnect — this is EA-side pipe recreation overhead, not client transport overhead.

> **Note:** Offline duplex on Windows (~12 µs p50) is ~8–9x faster than live Wine pipe (~85–107 µs p50). The Win32 named-pipe syscall + MQL5 EA boundary dominates end-to-end latency.

> **Note:** `reconnect + auth + ping` offline (~183 µs) is ~1,000x faster than live (~215 ms), confirming the bottleneck is MQL5 EA named-pipe recreation, not client transport.
