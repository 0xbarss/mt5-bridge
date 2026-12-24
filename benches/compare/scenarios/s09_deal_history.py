"""S9 — Deal history: deals(from, to) for 1k / 10k deal windows.

Measures wall time and deal count. Lookback windows are chosen to
capture roughly 1k and 10k deals respectively on a typical demo account.
"""

from __future__ import annotations

from datetime import datetime, timedelta, timezone
from typing import Any


class S9DealHistory:
    name = "s09"
    description = "Deal history: deals() 1k/10k deal windows"

    # (label, lookback days) pairs.
    WINDOWS = [
        ("1k", 3),   # ~3 days should capture roughly 1k deals
        ("10k", 14),  # ~14 days lookback for larger deal history
    ]

    def run(self, adapter: Any, n: int = 3, warmup: int = 1) -> dict:
        import time

        results = []
        now = datetime.now(timezone.utc)
        for label, days in self.WINDOWS:
            date_from = now - timedelta(days=days)
            date_to = now

            def _fn(df=date_from, dt=date_to):
                return adapter.deals(df, dt)

            # Warm-up.
            for _ in range(warmup):
                _fn()

            wall_ns: list[int] = []
            deal_counts: list[int] = []
            for _ in range(n):
                t0 = time.perf_counter_ns()
                deals = _fn()
                wall_ns.append(time.perf_counter_ns() - t0)
                deal_counts.append(len(deals) if deals is not None else 0)

            results.append(
                {
                    "label": label,
                    "days": days,
                    "n": n,
                    "wall_ns": wall_ns,
                    "deal_counts": deal_counts,
                }
            )

        return {
            "scenario": self.name,
            "description": self.description,
            "results": results,
        }
