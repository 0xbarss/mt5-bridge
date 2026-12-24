# Rust Named-Pipe Benchmark (Wine + Windows VM)

Live 2-layer Windows Named Pipe → MT5 EA benchmark, measured against a running MT5 terminal with `mt5_bridge.ex5` loaded on `\\.\pipe\mt5bridge`.

## Run

```bash
MT5_PIPE_SECRET=<secret> MT5_BENCH_LIVE=1 wine pipe_benchmark.exe --live
```

## Live MT5 Results (p50 µs)

| Benchmark | Wine | Windows VM |
|-----------|------|------------|
| live ping | 156 | 23 |
| live account_info | 133 | 28 |
| live symbol_tick (EURUSD) | 127 | 25 |
| live positions | 133 | 23 |
| live copy_bars 1000xM1 (EURUSD) | 1,116 | 93 |
| live ping concurrent (8 threads) | 522 | 23 |
| live reconnect + auth + ping (10x) | 208,339 | 228,929 |

### Wine detail

| Benchmark | N | P50 (µs) | P95 (µs) | P99 (µs) | Max (µs) | Req/s |
|-----------|---|----------|----------|----------|----------|-------|
| live ping | 200 | 156 | 229 | 1,069 | 1,330 | 5,484 |
| live account_info | 200 | 133 | 222 | 352 | 1,081 | 6,644 |
| live symbol_tick (EURUSD) | 200 | 127 | 174 | 245 | 937 | 7,248 |
| live positions | 200 | 133 | 189 | 395 | 601 | 7,013 |
| live copy_bars 1000xM1 (EURUSD) | 50 | 1,116 | 1,295 | 1,350 | 1,350 | 895 |
| live ping concurrent (8 threads) | 400 | 522 | 732 | 1,176 | 1,336 | 14,190 |
| live reconnect + auth + ping (10x) | 10 | 208,339 | 220,765 | 220,765 | 220,765 | 4.7 |

### Windows VM detail

| Benchmark | N | P50 (µs) | P95 (µs) | P99 (µs) | Max (µs) | Req/s |
|-----------|---|----------|----------|----------|----------|-------|
| live ping | 200 | 23 | 25 | 32 | 46 | 41,484 |
| live account_info | 200 | 28 | 32 | 44 | 1,020 | 29,290 |
| live symbol_tick (EURUSD) | 200 | 25 | 33 | 44 | 52 | 37,704 |
| live positions | 200 | 23 | 30 | 54 | 141 | 39,190 |
| live copy_bars 1000xM1 (EURUSD) | 50 | 93 | 114 | 128 | 128 | 10,348 |
| live ping concurrent (8 threads) | 400 | 23 | 29 | 75 | 2,920 | 28,221 |
| live reconnect + auth + ping (10x) | 10 | 228,929 | 292,401 | 292,401 | 292,401 | 4.2 |

> **Note:** `live reconnect + auth + ping` is ~208–229 ms because the MQL5 EA must tear down and recreate the named pipe instance on each disconnect — this is EA/Wine pipe recreation overhead, not client transport overhead.

> **Note:** Windows VM is ~5–7x faster than Wine on live pipe benchmarks. Wine overhead is the dominant factor for pipe RTT.
