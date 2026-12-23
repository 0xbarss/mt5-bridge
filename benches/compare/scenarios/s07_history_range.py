"""S7 — History range: copy_rates_range for increasing M1 windows.

Measures wall time and completeness (bars returned vs expected) for
1 hour, 1 day, and 1 week of M1 bars. Market hours only, so expected
counts are approximate.
"""

from __future__ import annotations

from datetime import datetime, timedelta, timezone
from typing import Any


class S7HistoryRange:
    name = "s07"
    description = "History range: copy_rates_range 1h/1d/1w M1 bars"

    def __init__(self, symbol: str = "EURUSD", timeframe: int = 16385) -> None:
        self.symbol = symbol
        self.timeframe = timeframe

    # (label, lookback days) pairs; fractions allowed (1/24 = 1 hour).
    WINDOWS = [
        ("1h", 1 / 24),
        ("1d", 1),
        ("1w", 7),
    ]

    def run(self, adapter: Any, n: int = 2, warmup: int = 1) -> dict:
        import time

        results = []
        now = datetime.now(timezone.utc)
        for label, lookback in self.WINDOWS:
            date_from = now - timedelta(days=lookback)
            date_to = now

            def _fn(df=date_from, dt=date_to):
                return adapter.rates_range(self.symbol, self.timeframe, df, dt)

            # Warm-up.
            for _ in range(warmup):
                _fn()

            wall_ns: list[int] = []
            bar_counts: list[int] = []
            for _ in range(n):
                t0 = time.perf_counter_ns()
                bars = _fn()
                wall_ns.append(time.perf_counter_ns() - t0)
                bar_counts.append(len(bars) if bars is not None else 0)

            expected_bars = lookback * 24 * 60  # M1 bars per calendar day (approx)
            results.append(
                {
                    "label": label,
                    "lookback": lookback,
                    "n": n,
                    "expected_bars_approx": expected_bars,
                    "wall_ns": wall_ns,
                    "bar_counts": bar_counts,
                    "completeness": [
                        (c / expected_bars) if expected_bars > 0 else 0.0
                        for c in bar_counts
                    ],
                }
            )

        return {
            "scenario": self.name,
            "description": self.description,
            "symbol": self.symbol,
            "timeframe": self.timeframe,
            "results": results,
        }
