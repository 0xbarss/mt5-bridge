"""S10 — Thread scaling: 1, 2, 4, 8 threads on symbol_tick.

Measure aggregate calls/s and p99 under load for each thread count.
"""

from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor, as_completed
from typing import Any


class S10ThreadScaling:
    name = "s10"
    description = "Thread scaling: 1, 2, 4, 8 threads on symbol_tick"

    def __init__(self, symbol: str = "EURUSD") -> None:
        self.symbol = symbol

    def run(self, adapter: Any, n: int = 1_000, warmup: int = 100) -> dict:
        thread_counts = [1, 2, 4, 8]
        results = []

        for threads in thread_counts:
            total = threads * n

            def _worker():
                # Each thread warms up then measures its own slice.
                for _ in range(warmup):
                    adapter.tick(self.symbol)
                latencies = []
                for _ in range(n):
                    t0 = __import__("time").perf_counter_ns()
                    adapter.tick(self.symbol)
                    latencies.append(__import__("time").perf_counter_ns() - t0)
                return latencies

            # Warm up once across all threads.
            with ThreadPoolExecutor(max_workers=threads) as ex:
                futs = [ex.submit(_worker) for _ in range(threads)]
                for f in as_completed(futs):
                    f.result()

            # Measured run across all threads.
            t_start = __import__("time").perf_counter_ns()
            all_latencies: list[int] = []
            with ThreadPoolExecutor(max_workers=threads) as ex:
                futs = [ex.submit(_worker) for _ in range(threads)]
                for f in as_completed(futs):
                    all_latencies.extend(f.result())
            t_end = __import__("time").perf_counter_ns()

            wall_ns = t_end - t_start
            results.append(
                {
                    "threads": threads,
                    "n_per_thread": n,
                    "total": total,
                    "wall_ns": wall_ns,
                    "calls_per_s": (total * 1_000_000_000) / wall_ns if wall_ns > 0 else 0.0,
                    "latency_ns": all_latencies,
                }
            )

        return {
            "scenario": self.name,
            "description": self.description,
            "symbol": self.symbol,
            "results": results,
        }
