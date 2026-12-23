"""S6 — History bars: 1 / 100 / 1k / 10k / 100k M1 bars.

Measure copy_rates_from_pos latency for increasing bar counts.
Reports latency per scenario and derived bars/s.
"""

from __future__ import annotations

from typing import Any

# (count, label) pairs in M1 bars.
COUNTS = [1, 100, 1_000, 10_000, 100_000]


class S6HistoryBars:
    name = "s06"
    description = "History bars: 1 / 100 / 1k / 10k / 100k M1 bars"

    def __init__(self, symbol: str = "EURUSD", timeframe: int = 16385) -> None:
        self.symbol = symbol
        self.timeframe = timeframe  # TIMEFRAME_H1 == TIMEFRAME_M1 numerically equal per migration guide

    def run(self, adapter: Any, n: int = 100, warmup: int = 5) -> dict:
        results = []
        for count in COUNTS:

            def _fn(count=count):
                return adapter.rates_pos(self.symbol, self.timeframe, 0, count)

            samples = adapter.measure(_fn, warmup, n)
            results.append(
                {
                    "count": count,
                    "n": n,
                    "latency_ns": samples,
                }
            )
        return {
            "scenario": self.name,
            "description": self.description,
            "symbol": self.symbol,
            "timeframe": self.timeframe,
            "results": results,
        }
