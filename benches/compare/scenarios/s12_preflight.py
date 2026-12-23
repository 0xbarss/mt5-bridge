"""S12 — Preflight rejection: invalid volume, invalid stops.

Send order_send requests with invalid parameters and measure the time
to rejection plus error quality (retcode). Tests that both libraries
reject invalid orders quickly without reaching the broker.

Runs on demo account only.
"""

from __future__ import annotations

from typing import Any


class S12Preflight:
    name = "s12"
    description = "Preflight rejection: invalid volume, invalid stops"

    def __init__(self, symbol: str = "EURUSD") -> None:
        self.symbol = symbol

    def run(self, adapter: Any, n: int = 50, warmup: int = 5) -> dict:
        import time

        # Invalid requests to test: (label, request_mutator)
        cases = [
            ("invalid_volume", lambda tick: {
                "symbol": self.symbol,
                "order_type": 0,  # ORDER_TYPE_BUY
                "volume": 0.0,
                "price": tick.ask,
            }),
            ("invalid_stops", lambda tick: {
                "symbol": self.symbol,
                "order_type": 0,  # ORDER_TYPE_BUY
                "volume": 0.01,
                "price": tick.ask,
                "sl": tick.ask,  # SL at entry price = invalid stops
                "tp": tick.ask,
            }),
        ]

        results = []
        for label, mutator in cases:
            for _ in range(warmup):
                try:
                    tick = adapter.tick(self.symbol)
                    adapter.order_send(mutator(tick))
                except Exception:
                    pass

            case_results = []
            for _ in range(n):
                try:
                    tick = adapter.tick(self.symbol)
                    t0 = time.perf_counter_ns()
                    try:
                        adapter.order_send(mutator(tick))
                        rejected = False
                        retcode = None
                    except Exception as exc:
                        rejected = True
                        retcode = self._extract_retcode(exc)
                    elapsed_ns = time.perf_counter_ns() - t0
                    case_results.append(
                        {
                            "label": label,
                            "rejected": rejected,
                            "retcode": retcode,
                            "latency_ns": elapsed_ns,
                        }
                    )
                except Exception:
                    case_results.append(
                        {
                            "label": label,
                            "rejected": False,
                            "retcode": None,
                            "latency_ns": -1,
                        }
                    )

            results.extend(case_results)

        rejected_count = sum(1 for r in results if r["rejected"])
        latencies = [r["latency_ns"] for r in results if r["latency_ns"] >= 0]
        return {
            "scenario": self.name,
            "description": self.description,
            "symbol": self.symbol,
            "n": n,
            "warmup": warmup,
            "cases": [c["label"] for c in cases],
            "rejected_count": rejected_count,
            "total_count": len(results),
            "latency_ns": latencies,
        }

    @staticmethod
    def _extract_retcode(exc: Any) -> int | None:
        """Extract trade retcode from a raised exception."""
        try:
            retcode = getattr(exc, "retcode", None)
            if retcode is not None:
                return int(retcode)
        except Exception:
            pass
        try:
            # Mt5Error may wrap a result dict with retcode.
            result = getattr(exc, "result", None)
            if isinstance(result, dict):
                return int(result.get("retcode", 0) or 0)
        except Exception:
            pass
        return None
