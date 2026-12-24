"""S5 — positions_get latency vs open position count.

Runs positions() N times and reports latency plus the open position
count. Position count is whatever is open on the demo account
(typically 0).
"""

from __future__ import annotations

import time
from typing import Any


class S5Positions:
    name = "s05"
    description = "positions_get latency vs open position count"

    def run(self, adapter: Any, n: int = 200, warmup: int = 20) -> dict:
        samples = adapter.measure(adapter.positions, warmup, n)

        count = 0
        try:
            count = len(adapter.positions())
        except Exception:
            count = -1

        return {
            "scenario": self.name,
            "description": self.description,
            "n": n,
            "warmup": warmup,
            "position_count": count,
            "latency_ns": samples,
        }
