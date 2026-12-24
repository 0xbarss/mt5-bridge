# Python Comparison Benchmark (Wine + Windows VM)

Head-to-head comparison of **`mt5_bridge_py`** vs the official **`MetaTrader5`** Python package, scenarios s01–s12.

## Run (Wine)

```bash
cd benches/compare
export MT5_PIPE_SECRET=<secret> MT5_DEMO_ACCOUNT=1 MT5_REQUIRE_LIVE=1
python run.py --scenario all --rounds 3 --n 2000 --warmup 200 --symbol EURUSD --out results/session
python analyze.py results/session/raw.jsonl results/session/results.md
```

## Results: Wine vs Windows VM (p50 µs)

| Scenario | Official Wine | Bridge Wine | Official | Bridge | Bridge vs Official |
|----------|--------------|-------------|-------------|-----------|------------------------|
| s01 cold start | 69.8 | 91.9 | 10.2 | 50.3 | ~4.9x slower |
| s02 account_info loop | 67.6 | 97.8 | 7.4 | 23.8 | ~3.2x slower |
| s03 quote fetch loop | 67.2 | 107.2 | 6.5 | 21.1 | ~3.2x slower |
| s04 symbol spec | 64.3 | 66.6 | 13.2 | 30.5 | ~2.3x slower |
| s05 positions | 61.8 | 95.0 | 8.0 | 19.4 | ~2.4x slower |
| s06 history bars | 92.0 | 562.7 | 20.5 | 166.7 | ~8.1x slower |
| s07 history range | 75.8 | 126.2 | 20.3 | 34.4 | ~1.7x slower |
| s08 tick history | 531.5 | 3,315.3 | 11.1 | 26.1 | ~2.4x slower |
| s09 deal history | 0.8 | 11,476.8 | 0.5 | 1,526.0 | ~3,052x slower |
| s10 thread scaling | 65.9 | 358.4 | 9.0 | 25.2 | ~2.8x slower |
| s11 order roundtrip | 188.4 | 112.3 | 35.3 | 36.6 | ~1.0x (tie) |
| s12 preflight | 65.0 | 5.8 | 12.9 | 6.4 | **~2.0x faster** |

### Full Wine table

| Scenario | Lib | Rounds | p50 (µs) | p95 (µs) | p99 (µs) | p99.9 (µs) | max (µs) | calls/s |
|----------|-----|--------|----------|----------|----------|------------|----------|---------|
| s01 cold start | official | 6 | 69.8 | 81.7 | 99.3 | 196.9 | 261.0 | 14,391 |
| s01 cold start | bridge | 6 | 91.9 | 111.9 | 140.4 | 819.8 | 1,001.5 | 10,369 |
| s02 account_info loop | official | 6 | 67.6 | 78.2 | 115.2 | 565.6 | 1,464.5 | 14,517 |
| s02 account_info loop | bridge | 6 | 97.8 | 114.8 | 132.2 | 292.3 | 824.4 | 10,073 |
| s03 quote fetch loop | official | 6 | 67.2 | 76.6 | 91.1 | 209.3 | 929.2 | 14,837 |
| s03 quote fetch loop | bridge | 6 | 107.2 | 116.5 | 128.4 | 174.2 | 527.0 | 9,556 |
| s04 symbol spec | official | 6 | 64.3 | 75.6 | 89.6 | 202.0 | 671.8 | 15,302 |
| s04 symbol spec | bridge | 6 | 66.6 | 156.2 | 167.0 | 183.9 | 227.7 | 14,150 |
| s05 positions | official | 6 | 61.8 | 74.6 | 81.2 | 160.5 | 168.5 | 15,417 |
| s05 positions | bridge | 6 | 95.0 | 108.6 | 130.1 | 175.9 | 197.9 | 10,222 |
| s06 history bars | official | 6 | 92.0 | 749.4 | 828.2 | 974.3 | 1,092.7 | 4,103 |
| s06 history bars | bridge | 6 | 562.7 | 11,498.3 | 11,913.4 | 12,296.2 | 12,519.3 | 323 |
| s07 history range | official | 6 | 75.8 | 85.6 | 91.6 | 95.5 | 95.9 | 13,154 |
| s07 history range | bridge | 6 | 126.2 | 203.1 | 209.2 | 211.2 | 211.4 | 6,926 |
| s08 tick history | official | 6 | 531.5 | 1,382.9 | 1,892.9 | 2,003.8 | 2,016.1 | 1,780 |
| s08 tick history | bridge | 6 | 3,315.3 | 6,517.1 | 6,615.3 | 6,643.6 | 6,646.7 | 286 |
| s09 deal history | official | 6 | 0.8 | 2.8 | 3.9 | 3.9 | 3.9 | 916,031 |
| s09 deal history | bridge | 6 | 11,476.8 | 11,981.5 | 14,097.0 | 15,056.0 | 15,162.6 | 114 |
| s10 thread scaling | official | 6 | 65.9 | 78.2 | 494.1 | 25,433.3 | 55,981.1 | 4,954 |
| s10 thread scaling | bridge | 6 | 358.4 | 450.3 | 496.6 | 823.0 | 1,105.4 | 3,349 |
| s11 order roundtrip | official | 6 | 188.4 | 231.8 | 247.3 | 291.5 | 298.6 | 5,149 |
| s11 order roundtrip | bridge | 6 | 112.3 | 135.9 | 149.1 | 150.0 | 150.0 | 8,644 |
| s12 preflight | official | 6 | 65.0 | 77.0 | 92.6 | 427.7 | 558.3 | 14,632 |
| s12 preflight | bridge | 6 | 5.8 | 9.8 | 13.3 | 16.8 | 18.0 | 144,370 |

### Full Windows VM table

| Scenario | Lib | Rounds | p50 (µs) | p95 (µs) | p99 (µs) | p99.9 (µs) | max (µs) | calls/s |
|----------|-----|--------|----------|----------|----------|------------|----------|---------|
| s01 cold start | official | 3 | 10.2 | 11.5 | 17.6 | 19.0 | 19.4 | 95,711 |
| s01 cold start | bridge | 3 | 50.3 | 111.0 | 135.6 | 149.1 | 151.9 | 16,732 |
| s02 account_info loop | official | 3 | 7.4 | 10.2 | 12.8 | 25.4 | 92.2 | 120,503 |
| s02 account_info loop | bridge | 3 | 23.8 | 28.6 | 37.9 | 138.1 | 24,085.7 | 33,743 |
| s03 quote fetch loop | official | 3 | 6.5 | 10.2 | 11.5 | 24.0 | 588.0 | 131,921 |
| s03 quote fetch loop | bridge | 3 | 21.1 | 24.6 | 32.5 | 73.9 | 23,768.8 | 37,835 |
| s04 symbol spec | official | 3 | 13.2 | 15.5 | 22.9 | 76.1 | 341.6 | 75,430 |
| s04 symbol spec | bridge | 3 | 30.5 | 61.7 | 76.4 | 318.6 | 706.0 | 33,911 |
| s05 positions | official | 3 | 8.0 | 8.9 | 11.3 | 16.7 | 16.8 | 131,761 |
| s05 positions | bridge | 3 | 19.4 | 22.5 | 31.7 | 425.2 | 986.0 | 45,969 |
| s06 history bars | official | 3 | 20.5 | 318.4 | 382.7 | 826.0 | 838.3 | 11,759 |
| s06 history bars | bridge | 3 | 166.7 | 3,801.5 | 4,006.8 | 19,912.6 | 26,434.4 | 917 |
| s07 history range | official | 3 | 20.3 | 35.8 | 45.2 | 47.0 | 47.2 | 45,105 |
| s07 history range | bridge | 3 | 34.4 | 55.3 | 55.3 | 55.3 | 55.3 | 24,599 |
| s08 tick history | official | 3 | 11.1 | 21.8 | 34.9 | 37.9 | 38.2 | 76,825 |
| s08 tick history | bridge | 3 | 26.1 | 32.5 | 33.0 | 33.1 | 33.1 | 36,660 |
| s09 deal history | official | 3 | 0.5 | 1.2 | 1.4 | 1.5 | 1.5 | 1,651,376 |
| s09 deal history | bridge | 3 | 1,526.0 | 2,445.2 | 2,472.2 | 2,478.3 | 2,479.0 | 642 |
| s10 thread scaling | official | 3 | 9.0 | 10.4 | 14.2 | 29.3 | 22,848.7 | 95,887 |
| s10 thread scaling | bridge | 3 | 25.2 | 48.7 | 55.4 | 149.9 | 2,625.3 | 33,419 |
| s11 order roundtrip | official | 3 | 35.3 | 40.8 | 52.7 | 71.2 | 73.2 | 28,983 |
| s11 order roundtrip | bridge | 3 | 36.6 | 46.1 | 64.9 | 71.3 | 72.0 | 25,714 |
| s12 preflight | official | 3 | 12.9 | 15.9 | 27.9 | 97.8 | 109.5 | 74,538 |
| s12 preflight | bridge | 3 | 6.4 | 9.6 | 12.8 | 15.4 | 15.5 | 149,135 |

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
| s09 | Deal history: `history_deals_get` |
| s10 | Thread scaling: 1 / 2 / 4 / 8 threads on `symbol_tick` |
| s11 | Order roundtrip (requires trading-state approval) |
| s12 | Preflight: invalid SL/TP rejected client-side vs broker round-trip |

## Key Takeaways

- **s12 preflight:** Bridge wins decisively on both Wine (5.8 vs 65.0 µs) and VM (6.4 vs 12.9 µs) — invalid stops rejected client-side ~6 µs vs broker round-trip.
- **s11 order roundtrip:** Bridge ties official on VM (36.6 vs 35.3 µs) — excellent parity for live order submission.
- **Windows VM vs Wine:** VM is ~3–10x faster across all pipe benchmarks. Wine overhead is the dominant factor for pipe RTT.
- **s09 deal history:** Bridge slower due to bisection — large deal history exceeds 64KB pipe buffer, requiring multiple round-trips.
- **s06/s07 history:** Bridge slower due to bisection — large bar history exceeds 64KB pipe buffer, requiring chunked reads.
