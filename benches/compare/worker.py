"""Worker: run one scenario for one library in a single process.

Usage::

    python worker.py --lib official|bridge --scenario s02|s03|s06|s10 \
        [--n N] [--warmup W] [--symbol SYM]

Writes one JSON object to stdout with keys: lib, scenario, env, result.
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
    p = argparse.ArgumentParser(description="Run one benchmark scenario for one library")
    p.add_argument("--lib", choices=["official", "bridge"], required=True)
    p.add_argument("--scenario", choices=sorted(SCENARIOS), required=True)
    p.add_argument("--n", type=int, default=10_000)
    p.add_argument("--warmup", type=int, default=1_000)
    p.add_argument("--symbol", default="EURUSD")
    a = p.parse_args()

    cls = ADAPTERS[a.lib]
    lib = cls()
    scenario_cls = SCENARIOS[a.scenario]
    # Scenarios that accept a symbol constructor arg.
    symbol_scenarios = ("s02", "s03", "s04", "s06", "s07", "s08", "s10", "s11", "s12")
    if a.scenario in symbol_scenarios:
        scenario = scenario_cls(symbol=a.symbol)
    else:
        scenario = scenario_cls()

    # s01 manages its own connect() inside run() (cold-start measurement);
    # all other scenarios expect the adapter to be pre-connected.
    if a.scenario != "s01":
        lib.connect()
    try:
        result = scenario.run(lib, n=a.n, warmup=a.warmup)
    finally:
        if a.scenario != "s01":
            lib.shutdown()
        else:
            # s01 calls shutdown() inside run() after measuring.
            pass

    out = {
        "lib": a.lib,
        "scenario": a.scenario,
        "env": env_snapshot(),
        "result": result,
    }
    json.dump(out, sys.stdout)
    print()  # newline
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
