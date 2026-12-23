"""S1 — Cold start: process start → first successful account_info.

Each worker run is a fresh process, so this measures real cold-start
latency: connect + first account_info, plus steady-state samples.
"""

from __future__ import annotations

import time
from typing import Any


class S1ColdStart:
    name = "s01"
    description = "Cold start: process start -> first account_info"

    def run(self, adapter: Any, n: int = 200, warmup: int = 20) -> dict:
        t0 = time.perf_counter_ns()
        adapter.connect()
        connect_ns = time.perf_counter_ns() - t0

        t0 = time.perf_counter_ns()
        info = adapter.account_info()
        first_info_ns = time.perf_counter_ns() - t0

        samples = adapter.measure(adapter.account_info, warmup, n)
        adapter.shutdown()

        return {
            "scenario": self.name,
            "description": self.description,
            "connect_ns": connect_ns,
            "first_info_ns": first_info_ns,
            "info_is_none": info is None,
            "n": n,
            "warmup": warmup,
            "latency_ns": samples,
        }
