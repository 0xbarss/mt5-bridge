"""S1 — Cold start: first account_info on an already-connected client.

Runs as part of a shared-connection worker: the client is already
connected, so this measures time-to-first-result from a warm pipe rather
than a true process-cold start. connect_ns is reported as 0 since the
connection was established by the worker before scenario execution.
"""

from __future__ import annotations

import time
from typing import Any


class S1ColdStart:
    name = "s01"
    description = "Cold start: time to first account_info (warm pipe)"

    def run(self, adapter: Any, n: int = 200, warmup: int = 20) -> dict:
        # Client is already connected by the worker.
        t0 = time.perf_counter_ns()
        info = adapter.account_info()
        first_info_ns = time.perf_counter_ns() - t0

        samples = adapter.measure(adapter.account_info, warmup, n)

        return {
            "scenario": self.name,
            "description": self.description,
            "connect_ns": 0,
            "first_info_ns": first_info_ns,
            "info_is_none": info is None,
            "n": n,
            "warmup": warmup,
            "latency_ns": samples,
        }
