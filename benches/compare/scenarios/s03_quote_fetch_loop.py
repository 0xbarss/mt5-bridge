"""S3 — Quote fetch loop, 1 thread.

Measure latency percentiles and calls/s for symbol_tick queries against a
single symbol (EURUSD) in one thread.
"""

from __future__ import annotations

from typing import Any


class S3QuoteFetchLoop:
    name = "s03"
    description = "Quote fetch loop, 1 thread"

    def __init__(self, symbol: str = "EURUSD") -> None:
        self.symbol = symbol

    def run(self, adapter: Any, n: int = 10_000, warmup: int = 1_000) -> dict:
        samples = adapter.measure(lambda: adapter.tick(self.symbol), warmup, n)
        return {
            "scenario": self.name,
            "description": self.description,
            "symbol": self.symbol,
            "n": n,
            "warmup": warmup,
            "latency_ns": samples,
        }
