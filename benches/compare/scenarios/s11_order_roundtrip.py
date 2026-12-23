"""S11 — Order round trip: place pending order far from market, cancel it.

Place a Buy Limit far below the current bid, then cancel it via
order_cancel(ticket). Measures round-trip latency for the place +
cancel pair. Pending orders far from market never fill, so this is
repeatable and carries no market risk.

Runs on demo account only.
"""

from __future__ import annotations

from typing import Any


class S11OrderRoundtrip:
    name = "s11"
    description = "Order round trip: pending order place + cancel far from market"

    def __init__(self, symbol: str = "EURUSD") -> None:
        self.symbol = symbol

    def run(self, adapter: Any, n: int = 50, warmup: int = 5) -> dict:
        import time

        results = []

        for _ in range(warmup):
            self._roundtrip(adapter)

        for _ in range(n):
            t0 = time.perf_counter_ns()
            ok = self._roundtrip(adapter)
            elapsed_ns = time.perf_counter_ns() - t0
            results.append(
                {
                    "ok": ok,
                    "latency_ns": elapsed_ns,
                }
            )

        ok_count = sum(1 for r in results if r["ok"])
        return {
            "scenario": self.name,
            "description": self.description,
            "symbol": self.symbol,
            "n": n,
            "warmup": warmup,
            "ok_count": ok_count,
            "fail_count": n - ok_count,
            "latency_ns": [r["latency_ns"] for r in results],
        }

    def _roundtrip(self, adapter: Any) -> bool:
        """Place a pending buy limit far below market, then cancel it."""
        try:
            tick = adapter.tick(self.symbol)
            bid = tick.bid
        except Exception:
            return False

        # Place a buy limit 500 points below bid (guaranteed far from market).
        # Point size varies by symbol; for EURUSD 500 points = 0.00500.
        limit_price = bid - 0.00500

        try:
            result = adapter.order_send(
                {
                    "symbol": self.symbol,
                    "order_type": 2,  # ORDER_TYPE_BUY_LIMIT
                    "volume": 0.01,
                    "price": limit_price,
                    "sl": 0.0,
                    "tp": 0.0,
                    "comment": "bench-s11",
                    "deviation": 10,
                    "magic": 123456,
                    "type_filling": 0,  # FILLING_MODE_FOK
                    "type_time": 0,  # ORDER_TIME_GTC
                    "trade_action": 0,  # TRADE_ACTION_DEAL (MQL5 maps order_type→PENDING)
                }
            )
        except Exception:
            return False

        # Extract ticket from result (bridge PyTradeResult or official dict).
        ticket = self._extract_ticket(result)
        if ticket is None:
            return False

        # Cancel the pending order.
        try:
            adapter.order_cancel(ticket)
        except Exception:
            return False

        return True

    @staticmethod
    def _extract_ticket(result: Any) -> int | None:
        """Extract order ticket from a PyTradeResult or official dict."""
        try:
            # Bridge PyTradeResult has .ticket / .order
            ticket = getattr(result, "ticket", None)
            if ticket is not None:
                return int(ticket)
            ticket = getattr(result, "order", None)
            if ticket is not None:
                return int(ticket)
        except Exception:
            pass
        try:
            # Official MetaTrader5 returns a dict-like object.
            if isinstance(result, dict):
                return int(result.get("order") or result.get("ticket") or 0)
        except Exception:
            pass
        return None
