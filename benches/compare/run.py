"""Orchestrator: run all scenarios for both libraries in ABBA order.

Each worker.py invocation connects once, runs every scenario for one
library with a single client connection, then disconnects. This avoids
named-pipe reconnect churn ("Pipe busy" under Wine).

Usage::

    python run.py [--scenario s02|s03|s06|s10|all] [--rounds R] [--n N] \
        [--warmup W] [--symbol SYM] [--out results/<dir>]

Launches `worker.py` as separate processes (process isolation per fairness
rule #3), interleaves official/bridge in ABBA order for R rounds, saves
each worker's JSON plus an `env.json` manifest.
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import subprocess
import sys
import time
from pathlib import Path

SCENARIOS_ALL = [
    "s01", "s02", "s03", "s04", "s05", "s06", "s07", "s08", "s09", "s10", "s11", "s12",
]
WORKER = str(Path(__file__).resolve().parent / "worker.py")


def env_manifest() -> dict:
    wine = None
    try:
        out = subprocess.run(["wine", "--version"], capture_output=True, text=True)
        wine = out.stdout.strip() or None
    except FileNotFoundError:
        wine = None

    return {
        "os": platform.platform(),
        "machine": platform.machine(),
        "python": platform.python_version(),
        "wine": wine,
        "mt5_pipe_secret": bool(os.environ.get("MT5_PIPE_SECRET")),
        "mt5_demo_account": bool(os.environ.get("MT5_DEMO_ACCOUNT")),
        "mt5_require_live": bool(os.environ.get("MT5_REQUIRE_LIVE")),
        "ts_ns": time.time_ns(),
    }


def run_worker(lib: str, scenarios: list[str], n: int, warmup: int, symbol: str) -> list[dict]:
    cmd = [
        sys.executable, WORKER,
        "--lib", lib,
        "--scenarios", ",".join(scenarios),
        "--n", str(n),
        "--warmup", str(warmup),
        "--symbol", symbol,
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(
            f"worker failed ({lib}): {proc.stderr.strip()}"
        )
    records = []
    for line in proc.stdout.splitlines():
        line = line.strip()
        if line:
            records.append(json.loads(line))
    return records


def main() -> int:
    p = argparse.ArgumentParser(description="Official vs bridge benchmark orchestrator")
    p.add_argument("--scenario", default="all",
                   help=f"Comma-separated scenario ids from {SCENARIOS_ALL}, or 'all'")
    p.add_argument("--rounds", type=int, default=3,
                   help="Number of ABBA rounds")
    p.add_argument("--n", type=int, default=10_000,
                   help="Samples per scenario for tight loops (capped for heavy/history scenarios)")
    p.add_argument("--warmup", type=int, default=1_000,
                   help="Warm-up samples")
    p.add_argument("--symbol", default="EURUSD",
                   help="Symbol for quote scenarios")
    p.add_argument("--out", default=None,
                   help="Output directory (default: results/<date>-<host>)")
    a = p.parse_args()

    if a.scenario == "all":
        scenarios = SCENARIOS_ALL
    else:
        scenarios = [s.strip() for s in a.scenario.split(",")]
        bad = [s for s in scenarios if s not in SCENARIOS_ALL]
        if bad:
            raise SystemExit(f"unknown scenarios: {bad}")

    # Output directory.
    host = platform.node().replace(".", "-")
    stamp = time.strftime("%Y%m%d-%H%M%S")
    out_dir = Path(a.out) if a.out else Path("results") / f"{stamp}-{host}"
    out_dir.mkdir(parents=True, exist_ok=True)

    # Write env manifest.
    env = env_manifest()
    env["scenarios"] = scenarios
    env["rounds"] = a.rounds
    env["n"] = a.n
    env["warmup"] = a.warmup
    env["symbol"] = a.symbol
    (out_dir / "env.json").write_text(json.dumps(env, indent=2))

    # ABBA interleaving at round level: each worker runs all scenarios for
    # one lib with one connection. Round 0: official then bridge; round 1:
    # bridge then official; alternating to cancel clock drift.
    records = []
    for r in range(a.rounds):
        order = ["official", "bridge"] if (r % 2 == 0) else ["bridge", "official"]
        for lib in order:
            recs = run_worker(lib, scenarios, a.n, a.warmup, a.symbol)
            for rec in recs:
                rec["round"] = r
                rec["order_index"] = len(records)
                records.append(rec)

    # Write raw results as JSONL (one line per run).
    # Append mode so multiple `run.py` invocations (e.g. per-scenario) accumulate.
    raw_path = out_dir / "raw.jsonl"
    with raw_path.open("a") as f:
        for rec in records:
            f.write(json.dumps(rec) + "\n")

    # Summary index.
    index = {
        "out_dir": str(out_dir),
        "env": env,
        "rounds": a.rounds,
        "scenarios": scenarios,
        "total_runs": len(records),
        "raw": str(raw_path),
    }
    (out_dir / "index.json").write_text(json.dumps(index, indent=2))

    print(f"Done: {len(records)} runs -> {out_dir}")
    print(f"  raw: {raw_path}")
    print(f"  index: {out_dir / 'index.json'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
