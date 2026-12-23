"""S4 — Symbol spec: symbol_info fresh vs cached latency.

Compares symbol_info_fresh (always hits the terminal) against the
bridge's cached symbol_info (60 s TTL). The official package has no
client-side cache, so both calls hit the terminal.
"""

from __future__ import annotations

import time
from typing import Any


class S4SymbolSpec:
    name = "s04"
    description = "Symbol spec: symbol_info fresh vs cached"

    def __init__(self, symbol: str = "EURUSD") -> None:
        self.symbol = symbol

    def run(self, adapter: Any, n: int = 200, warmup: int = 20) -> dict:
        # Fresh (uncached) path.
        fresh_samples = adapter.measure(
            lambda: adapter.symbol_info_fresh(self.symbol), warmup, n
        )

        # Cached path (bridge only; official has no cache).
        cached_samples = adapter.measure(
            lambda: adapter.symbol_info(self.symbol), warmup, n
        )

        return {
            "scenario": self.name,
            "description": self.description,
            "symbol": self.symbol,
            "n": n,
            "warmup": warmup,
            "fresh_latency_ns": fresh_samples,
            "cached_latency_ns": cached_samples,
        }
