# `benches/compare` — Official `MetaTrader5` vs `mt5_bridge_py` benchmark

Reproducible, fair head-to-head benchmark harness per
`docs/design/tasks/v0.9.0/benchmark-proposal-vs-official.md`.

## Layout

```
benches/compare/
├── README.md         # this file
├── requirements.txt  # numpy, pandas, MetaTrader5, mt5-bridge-py
├── adapters.py       # one adapter per library, same interface
├── scenarios/        # s01–s12
│   ├── __init__.py
│   ├── s01_cold_start.py
│   ├── s02_account_info_loop.py
│   ├── s03_quote_fetch_loop.py
│   ├── s04_symbol_spec.py
│   ├── s05_positions.py
│   ├── s06_history_bars.py
│   ├── s07_history_range.py
│   ├── s08_tick_history.py
│   ├── s09_deal_history.py
│   ├── s10_thread_scaling.py
│   ├── s11_order_roundtrip.py
│   └── s12_preflight.py
├── worker.py         # runs one scenario for one library, writes JSON
├── run.py            # orchestrator: ABBA interleaving, env.json manifest
├── analyze.py        # percentiles, ratio, markdown report
└── results/<date>-<host>/
    ├── env.json      # environment manifest
    ├── index.json    # run index
    └── raw.jsonl     # one JSON line per worker run
```

## Prerequisites

- Wine with a running MetaTrader 5 terminal (demo account).
- `MT5_PIPE_SECRET` set to the pipe secret used by the bridge EA/Service.
- Both `MetaTrader5` (official) and `mt5_bridge_py` importable under Wine Python.

## Run

```bash
cd benches/compare

# All scenarios (s01–s12), 3 ABBA rounds — one connection per lib per round
python run.py --scenario all --rounds 3 --n 2000 --warmup 200 --symbol EURUSD --out results/session2

# Phase 1 scenarios only (s02, s03, s06, s10)
python run.py --scenario s02,s03,s06,s10 --rounds 3 --n 2000 --warmup 200 --symbol EURUSD

# Phase 2 scenarios only (s01, s04, s05, s07, s08, s09, s11, s12)
python run.py --scenario s01,s04,s05,s07,s08,s09,s11,s12 --rounds 3 --n 200 --warmup 20 --symbol EURUSD

# Single library, all scenarios (quick smoke — one connection)
python worker.py --lib bridge --scenario s02 --n 1000 --warmup 100

# Analyze raw results (pass output path as positional arg under Wine)
python analyze.py results/<date>-<host>/raw.jsonl results/<date>-<host>/results.md
```

## Fairness rules (from the proposal)

1. Same machine, same terminal, same account.
2. Each library runs in its **own process** (worker.py spawns a fresh process per run).
3. ABBA interleaving across rounds to cancel clock drift / thermal throttling.
4. Warm-up before measuring; symbols primed in Market Watch.
5. `time.perf_counter_ns()` for latency; report p50/p95/p99/p99.9/max.
6. No secrets in scripts — `MT5_PIPE_SECRET` read from environment.
