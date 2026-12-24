"""S8 — Tick history: copy_ticks_range for 1h and 4h windows.

Measures wall time and tick count. Completeness is reported as tick
count received; a custom-symbol injector would be needed for ground
truth (proposal §3, S8 note).
"""

from __future__ import annotations

from datetime import datetime, timedelta, timezone
from typing import Any


class S8TickHistory:
    name = "s08"
    description = "Tick history: copy_ticks_range 1h/4h"

    def __init__(self, symbol: str = "EURUSD") -> None:
        self.symbol = symbol

    # (label, lookback hours) pairs.
    WINDOWS = [
        ("1h", 1),
        ("4h", 4),
    ]

    def run(self, adapter: Any, n: int = 2, warmup: int = 1) -> dict:
        import time

        results = []
        now = datetime.now(timezone.utc)
        for label, hours in self.WINDOWS:
            date_from = now - timedelta(hours=hours)
            date_to = now

            def _fn(df=date_from, dt=date_to):
                return adapter.ticks_range(self.symbol, df, dt)

            # Warm-up.
            for _ in range(warmup):
                _fn()

            wall_ns: list[int] = []
            tick_counts: list[int] = []
            for _ in range(n):
                t0 = time.perf_counter_ns()
                ticks = _fn()
                wall_ns.append(time.perf_counter_ns() - t0)
                tick_counts.append(len(ticks) if ticks is not None else 0)

            results.append(
                {
                    "label": label,
                    "hours": hours,
                    "n": n,
                    "wall_ns": wall_ns,
                    "tick_counts": tick_counts,
                }
            )

        return {
            "scenario": self.name,
            "description": self.description,
            "symbol": self.symbol,
            "results": results,
        }
