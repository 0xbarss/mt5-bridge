"""S2 — account_info loop, 1 thread.

Measure latency percentiles and calls/s for a single threaded account_info
query loop. Warm-up then N measured samples.
"""

from __future__ import annotations

from typing import Any


class S2AccountInfoLoop:
    name = "s02"
    description = "account_info loop, 1 thread"

    def __init__(self, symbol: str | None = None) -> None:
        self.symbol = symbol

    def run(self, adapter: Any, n: int = 10_000, warmup: int = 1_000) -> dict:
        samples = adapter.measure(adapter.account_info, warmup, n)
        return {
            "scenario": self.name,
            "description": self.description,
            "n": n,
            "warmup": warmup,
            "latency_ns": samples,
        }
