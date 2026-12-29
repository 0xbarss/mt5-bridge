# Python Comparison Benchmark

Head-to-head comparison of **`mt5_bridge_py`** vs the official **`MetaTrader5`** Python package, scenarios s01–s11. Measured under Wine (Linux dev host) and native Windows against a running MT5 terminal (build 6410) with `mt5_bridge.ex5` loaded on `\\.\pipe\mt5bridge`.

Test environments are defined in `environment.md`: **Wine** (Linux + Wine Python 3.14) and **Windows** (native Windows 11, Python 3.14).

## Run

```bash
cd benches/compare
export MT5_PIPE_SECRET=<secret> MT5_DEMO_ACCOUNT=1 MT5_REQUIRE_LIVE=1

# Wine
python run.py --scenario all --rounds 3 --n 2000 --warmup 200 --symbol EURUSD --out results/wine-session
python analyze.py results/wine-session/raw.jsonl results/wine-session/results.md

# Windows (native)
python run.py --scenario all --rounds 3 --n 2000 --warmup 200 --symbol EURUSD --out results/vm-session
python analyze.py results/vm-session/raw.jsonl results/vm-session/results.md
```

## Results (p50 µs)

Primary (Windows) comparison — Wine detail below:

| Scenario | Official | Bridge | Bridge vs Official |
|----------|----------|--------|--------------------|
| s01 cold start | 10.3 | 29.6 | ~2.9x slower |
| s02 account_info loop | 8.4 | 25.8 | ~3.1x slower |
| s03 quote fetch loop | 9.1 | 23.4 | ~2.6x slower |
| s04 symbol spec | 13.1 | 30.9 | ~2.4x slower |
| s05 positions | 8.0 | 21.7 | ~2.7x slower |
| s06 history bars | 15.8 | 250.4 | ~15.8x slower |
| s07 history range | 13.9 | 35.6 | ~2.6x slower |
| s08 tick history | 11.1 | 37.8 | ~3.4x slower |
| s09 thread scaling | 9.0 | 27.5 | ~3.1x slower |
| s10 order roundtrip | 34.7 | 38.4 | ~1.1x slower |
| s11 preflight | 12.7 | 6.5 | **~2.0x faster** |

### Full Windows table (native Windows)

| Scenario | Lib | Rounds | p50 (µs) | p95 (µs) | p99 (µs) | p99.9 (µs) | max (µs) | calls/s |
|----------|-----|--------|----------|----------|----------|------------|----------|---------|
| s01 cold start | official | 3 | 10.3 | 13.2 | 19.9 | 188.0 | 388.8 | 88,198 |
| s01 cold start | bridge | 3 | 29.6 | 36.1 | 49.7 | 76.6 | 92.4 | 32,589 |
| s02 account_info loop | official | 3 | 8.4 | 11.4 | 14.2 | 42.1 | 802.1 | 110,970 |
| s02 account_info loop | bridge | 3 | 25.8 | 30.0 | 36.8 | 506.1 | 6,651.3 | 33,918 |
| s03 quote fetch loop | official | 3 | 9.1 | 10.3 | 12.7 | 25.2 | 23,073.7 | 81,243 |
| s03 quote fetch loop | bridge | 3 | 23.4 | 28.3 | 38.9 | 708.1 | 6,299.7 | 34,819 |
| s04 symbol spec | official | 3 | 13.1 | 17.3 | 23.1 | 195.0 | 616.9 | 69,823 |
| s04 symbol spec | bridge | 3 | 30.9 | 65.3 | 80.2 | 4,270.2 | 34,562.7 | 15,135 |
| s05 positions | official | 3 | 8.0 | 9.0 | 12.9 | 30.2 | 47.6 | 121,325 |
| s05 positions | bridge | 3 | 21.7 | 25.6 | 32.5 | 74.4 | 128.2 | 43,445 |
| s06 history bars | official | 3 | 15.8 | 307.4 | 313.9 | 322.6 | 323.9 | 13,308 |
| s06 history bars | bridge | 3 | 250.4 | 3,603.1 | 7,778.1 | 19,982.7 | 23,387.7 | 879 |
| s07 history range | official | 3 | 13.9 | 30.8 | 41.1 | 43.8 | 44.1 | 57,878 |
| s07 history range | bridge | 3 | 35.6 | 61.6 | 64.2 | 64.5 | 64.5 | 23,772 |
| s08 tick history | official | 3 | 11.1 | 16.8 | 35.2 | 39.3 | 39.8 | 78,603 |
| s08 tick history | bridge | 3 | 37.8 | 42.3 | 43.4 | 43.7 | 43.7 | 26,297 |
| s09 thread scaling | official | 3 | 9.0 | 10.3 | 14.0 | 40.9 | 195.1 | 107,105 |
| s09 thread scaling | bridge | 3 | 27.5 | 60.3 | 82.0 | 1,632.4 | 17,288.2 | 24,099 |
| s10 order roundtrip | official | 3 | 34.7 | 38.6 | 40.6 | 41.3 | 41.4 | 29,847 |
| s10 order roundtrip | bridge | 3 | 38.4 | 47.1 | 56.2 | 57.6 | 57.7 | 25,438 |
| s11 preflight | official | 3 | 12.7 | 16.6 | 70.3 | 226.3 | 245.5 | 67,772 |
| s11 preflight | bridge | 3 | 6.5 | 8.1 | 13.0 | 14.0 | 14.1 | 147,420 |

### Full Wine table

| Scenario | Lib | Rounds | p50 (µs) | p95 (µs) | p99 (µs) | p99.9 (µs) | max (µs) | calls/s |
|----------|-----|--------|----------|----------|----------|------------|----------|---------|
| s01 cold start | official | 1 | 67.8 | 75.1 | 82.2 | 83.6 | 83.8 | 15,078 |
| s01 cold start | bridge | 1 | 86.6 | 101.1 | 119.5 | 166.8 | 172.0 | 11,116 |
| s02 account_info loop | official | 1 | 63.8 | 75.0 | 90.3 | 103.9 | 105.4 | 15,167 |
| s02 account_info loop | bridge | 1 | 89.8 | 104.1 | 167.2 | 227.0 | 233.7 | 10,752 |
| s03 quote fetch loop | official | 1 | 67.5 | 85.9 | 106.5 | 152.6 | 157.7 | 14,348 |
| s03 quote fetch loop | bridge | 1 | 93.3 | 107.9 | 134.9 | 177.4 | 182.1 | 10,391 |
| s04 symbol spec | official | 1 | 77.6 | 81.9 | 94.9 | 125.9 | 126.2 | 13,387 |
| s04 symbol spec | bridge | 1 | 66.2 | 171.6 | 186.5 | 200.9 | 204.4 | 13,061 |
| s05 positions | official | 1 | 71.5 | 81.9 | 91.5 | 125.7 | 129.5 | 13,956 |
| s05 positions | bridge | 1 | 93.8 | 113.5 | 190.3 | 806.3 | 874.7 | 9,432 |
| s06 history bars | official | 1 | 81.8 | 727.2 | 792.1 | 793.2 | 793.3 | 4,229 |
| s06 history bars | bridge | 1 | 880.4 | 10,993.4 | 11,535.4 | 11,823.2 | 11,855.2 | 335 |
| s07 history range | official | 1 | 75.6 | 80.0 | 81.6 | 82.0 | 82.0 | 13,068 |
| s07 history range | bridge | 1 | 119.9 | 196.3 | 200.9 | 202.0 | 202.1 | 7,282 |
| s08 tick history | official | 1 | 964.8 | 1,673.2 | 1,679.6 | 1,681.0 | 1,681.2 | 1,047 |
| s08 tick history | bridge | 1 | 8,184.7 | 15,584.6 | 15,720.7 | 15,751.3 | 15,754.7 | 116 |
| s09 thread scaling | official | 1 | 69.7 | 80.1 | 135.1 | 9,083.4 | 10,550.5 | 10,682 |
| s09 thread scaling | bridge | 1 | 355.6 | 634.6 | 1,010.9 | 1,064.9 | 1,066.1 | 3,061 |
| s10 order roundtrip | official | 1 | 187.3 | 196.3 | 217.1 | 222.9 | 223.6 | 5,327 |
| s10 order roundtrip | bridge | 1 | 120.5 | 134.1 | 181.5 | 194.8 | 196.3 | 8,015 |
| s11 preflight | official | 1 | 63.1 | 68.5 | 78.3 | 83.8 | 84.4 | 15,974 |
| s11 preflight | bridge | 1 | 5.7 | 9.9 | 11.1 | 11.7 | 11.8 | 158,831 |

## Scenario Legend

| ID | Description |
|----|-------------|
| s01 | Cold start: time to first `account_info` (warm pipe) |
| s02 | `account_info` loop, 1 thread |
| s03 | Quote fetch loop (`symbol_tick`), 1 thread |
| s04 | Symbol spec (`symbol_info`) |
| s05 | `positions_get` |
| s06 | History bars: `copy_rates_from_pos` 1 / 100 / 1k / 10k M1 bars |
| s07 | History range: `copy_rates_range` 1h / 1d / 1w M1 bars |
| s08 | Tick history: `copy_ticks_range` |
| s09 | Thread scaling: 1 / 2 / 4 / 8 threads on `symbol_tick` |
| s10 | Order roundtrip (pending order place + cancel far from market) |
| s11 | Preflight: invalid SL/TP rejected client-side vs broker round-trip |

## Key Takeaways

- **s11 preflight:** Bridge wins decisively on both Wine (5.7 vs 63.1 µs) and Windows (6.5 vs 12.7 µs) — invalid stops rejected client-side ~6 µs vs broker round-trip (~2x faster on Windows).
- **s10 order roundtrip:** Bridge ~parity on Windows (38.4 vs 34.7 µs); on Wine bridge is faster (120.5 vs 187.3 µs).
- **s06 history bars:** Bridge ~15.8x slower — large bar history exceeds 64KB pipe buffer, requiring chunked reads.
- **s08 tick history:** Bridge ~8.5x slower on Wine, ~3.4x slower on Windows — tick history exceeds pipe buffer, requiring multiple round-trips.
- **s04 symbol spec:** Bridge combined p50 appears faster on Wine due to cached `symbol_info()` path (~1.3 µs via 60s TTL client cache) dominating the percentile; fresh `symbol_info_fresh()` path alone is slower than official (~150 µs vs ~70 µs). On Windows both fresh (~13 µs) and cached (~13 µs) paths are similar.
- **Wine overhead:** Wine adds ~2–4x overhead vs native Windows across all scenarios.
- **s09 thread scaling:** Bridge p50 (27.5 µs Windows) ~3x slower than official (9.0 µs Windows); p99.9 spike (1,632.4 µs) indicates pipe contention under concurrent thread load.
