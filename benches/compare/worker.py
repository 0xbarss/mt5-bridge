"""Worker: run all scenarios for one library in a single process with one
client connection. Connects once, runs every scenario against the shared
connection, then disconnects. This avoids named-pipe reconnect churn
("Pipe busy" under Wine).

Usage::

    python worker.py --lib official|bridge --scenarios all \
        [--n N] [--warmup W] [--symbol SYM]

Writes one JSON object per scenario to stdout.
"""

from __future__ import annotations

import argparse
import json
import platform
import sys
import time

sys.path.insert(0, str(__import__("pathlib").Path(__file__).resolve().parent))

from adapters import ADAPTERS  # noqa: E402
from scenarios import SCENARIOS  # noqa: E402


def env_snapshot() -> dict:
    return {
        "python": platform.python_version(),
        "platform": platform.platform(),
        "machine": platform.machine(),
        "ts_ns": time.time_ns(),
    }


def main() -> int:
    p = argparse.ArgumentParser(
        description="Run all scenarios for one library with one client connection"
    )
    p.add_argument("--lib", choices=["official", "bridge"], required=True)
    p.add_argument(
        "--scenarios", default="all",
        help=f"Comma-separated scenario ids, or 'all'",
    )
    p.add_argument("--n", type=int, default=10_000)
    p.add_argument("--warmup", type=int, default=1_000)
    p.add_argument("--symbol", default="EURUSD")
    a = p.parse_args()

    if a.scenarios == "all":
        scenario_ids = list(SCENARIOS.keys())
    else:
        scenario_ids = [s.strip() for s in a.scenarios.split(",")]

    cls = ADAPTERS[a.lib]
    lib = cls()
    lib.connect()
    try:
        for scenario_id in scenario_ids:
            scenario_cls = SCENARIOS[scenario_id]
            symbol_scenarios = (
                "s02", "s03", "s04", "s06", "s07", "s08", "s10", "s11", "s12",
            )
            if scenario_id in symbol_scenarios:
                scenario = scenario_cls(symbol=a.symbol)
            else:
                scenario = scenario_cls()

            result = scenario.run(lib, n=a.n, warmup=a.warmup)

            out = {
                "lib": a.lib,
                "scenario": scenario_id,
                "env": env_snapshot(),
                "result": result,
            }
            json.dump(out, sys.stdout)
            print()
            sys.stdout.flush()
    finally:
        lib.shutdown()

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
