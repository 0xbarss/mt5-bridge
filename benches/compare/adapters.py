"""Common adapter interface for `MetaTrader5` (official) and `mt5_bridge_py` (bridge).

Each adapter exposes the same synchronous methods so scenarios can be run
against both libraries without knowing which one is under test.
"""

from __future__ import annotations

import os
import time
from abc import ABC, abstractmethod
from datetime import datetime
from typing import Any, Optional


class Adapter(ABC):
    name: str

    @abstractmethod
    def connect(self) -> None:
        ...

    @abstractmethod
    def account_info(self) -> Any:
        ...

    @abstractmethod
    def tick(self, symbol: str) -> Any:
        ...

    @abstractmethod
    def rates_pos(self, symbol: str, timeframe: int, start_pos: int, count: int) -> Any:
        ...

    @abstractmethod
    def positions(self) -> Any:
        ...

    @abstractmethod
    def shutdown(self) -> None:
        ...

    def symbol_info(self, symbol: str) -> Any:
        """Symbol spec (cached where supported)."""
        raise NotImplementedError

    def symbol_info_fresh(self, symbol: str) -> Any:
        """Symbol spec, always fetched fresh from the terminal."""
        raise NotImplementedError

    def rates_range(
        self, symbol: str, timeframe: int, date_from: datetime, date_to: datetime
    ) -> Any:
        """History bars in a date range (copy_rates_range)."""
        raise NotImplementedError

    def ticks_range(
        self, symbol: str, date_from: datetime, date_to: datetime, flags: int = 3
    ) -> Any:
        """Tick history in a date range (copy_ticks_range)."""
        raise NotImplementedError

    def deals(
        self, date_from: datetime, date_to: datetime
    ) -> Any:
        """Deal history in a date range."""
        raise NotImplementedError

    def version(self) -> Any:
        """Terminal / library version info."""
        raise NotImplementedError

    def order_send(self, request: dict[str, Any]) -> Any:
        """Send a trading order request."""
        raise NotImplementedError

    def order_close(
        self, ticket: int, volume: float | None = None
    ) -> Any:
        """Close an open position by ticket."""
        raise NotImplementedError

    def order_cancel(self, ticket: int) -> Any:
        """Cancel a pending order by ticket."""
        raise NotImplementedError

    def measure(self, fn, warmup: int, n: int) -> list[int]:
        """Run `fn` `warmup` times, then collect `n` latency samples in nanoseconds."""
        for _ in range(warmup):
            fn()
        out: list[int] = []
        for _ in range(n):
            t0 = time.perf_counter_ns()
            fn()
            out.append(time.perf_counter_ns() - t0)
        return out


class Official(Adapter):
    """MetaQuotes' official ``MetaTrader5`` Python package."""

    name = "MetaTrader5"

    def __init__(self) -> None:
        self.m: Optional[Any] = None

    def connect(self) -> None:
        import MetaTrader5 as mt5  # type: ignore[import-not-found]

        self.m = mt5
        if not self.m.initialize():
            raise RuntimeError(f"mt5.initialize() failed: {self.m.last_error()}")

    def account_info(self) -> Any:
        return self.m.account_info()  # type: ignore[no-any-return]

    def tick(self, symbol: str) -> Any:
        return self.m.symbol_info_tick(symbol)  # type: ignore[no-any-return]

    def rates_pos(self, symbol: str, timeframe: int, start_pos: int, count: int) -> Any:
        return self.m.copy_rates_from_pos(symbol, timeframe, start_pos, count)  # type: ignore[no-any-return]

    def positions(self) -> Any:
        return self.m.positions_get()  # type: ignore[no-any-return]

    def symbol_info(self, symbol: str) -> Any:
        return self.m.symbol_info(symbol)  # type: ignore[no-any-return]

    def symbol_info_fresh(self, symbol: str) -> Any:
        # The official package has no client-side cache; every call hits the terminal.
        return self.m.symbol_info(symbol)  # type: ignore[no-any-return]

    def rates_range(
        self, symbol: str, timeframe: int, date_from: datetime, date_to: datetime
    ) -> Any:
        return self.m.copy_rates_range(  # type: ignore[no-any-return]
            symbol, timeframe, date_from, date_to
        )

    def ticks_range(
        self, symbol: str, date_from: datetime, date_to: datetime, flags: int = 3
    ) -> Any:
        return self.m.copy_ticks_range(  # type: ignore[no-any-return]
            symbol, date_from, date_to, flags
        )

    def deals(
        self, date_from: datetime, date_to: datetime
    ) -> Any:
        return self.m.history_deals_get(  # type: ignore[no-any-return]
            date_from=date_from, date_to=date_to
        )

    def version(self) -> Any:
        return self.m.version()  # type: ignore[no-any-return]

    def order_send(self, request: dict[str, Any]) -> Any:
        return self.m.order_send(request)  # type: ignore[no-any-return]

    def order_close(
        self, ticket: int, volume: float | None = None
    ) -> Any:
        return self.m.order_close(ticket, volume)  # type: ignore[no-any-return]

    def order_cancel(self, ticket: int) -> Any:
        return self.m.order_send(  # type: ignore[no-any-return]
            {
                "action": self.m.TRADE_ACTION_REMOVE,  # type: ignore[attr-defined]
                "order": ticket,
            }
        )

    def shutdown(self) -> None:
        if self.m is not None:
            self.m.shutdown()


class Bridge(Adapter):
    """mt5-bridge PyO3 bindings (``mt5_bridge_py``)."""

    name = "mt5_bridge_py"

    def __init__(self) -> None:
        self.c: Optional[Any] = None

    def connect(self) -> None:
        import mt5_bridge_py as mb  # type: ignore[import-not-found]

        secret = os.environ.get("MT5_PIPE_SECRET")
        if not secret:
            raise RuntimeError("MT5_PIPE_SECRET environment variable is required")
        # Retry on "Pipe busy" — the MQL5 EA needs time to recreate the
        # named pipe instance after a previous client disconnects. Under
        # Wine this can take tens of seconds, so be patient.
        time.sleep(3.0)
        last_err: str | None = None
        for _ in range(60):
            try:
                self.c = mb.Client.connect_with_secret(secret)
                return
            except mb.Mt5Error as exc:
                last_err = str(exc)
                if "Pipe busy" not in last_err:
                    raise
                time.sleep(1.0)
        raise RuntimeError(f"failed to connect to bridge pipe: {last_err}")

    def account_info(self) -> Any:
        return self.c.account_info()  # type: ignore[no-any-return]

    def tick(self, symbol: str) -> Any:
        return self.c.symbol_tick(symbol)  # type: ignore[no-any-return]

    def rates_pos(self, symbol: str, timeframe: int, start_pos: int, count: int) -> Any:
        return self.c.copy_rates_from_pos(symbol, timeframe, start_pos, count)  # type: ignore[no-any-return]

    def positions(self) -> Any:
        return self.c.positions()  # type: ignore[no-any-return]

    def symbol_info(self, symbol: str) -> Any:
        return self.c.symbol_info(symbol)  # type: ignore[no-any-return]

    def symbol_info_fresh(self, symbol: str) -> Any:
        return self.c.symbol_info_fresh(symbol)  # type: ignore[no-any-return]

    def rates_range(
        self, symbol: str, timeframe: int, date_from: datetime, date_to: datetime
    ) -> Any:
        return self.c.copy_rates_range(  # type: ignore[no-any-return]
            symbol,
            timeframe,
            int(date_from.timestamp()),
            int(date_to.timestamp()),
        )

    def ticks_range(
        self, symbol: str, date_from: datetime, date_to: datetime, flags: int = 3
    ) -> Any:
        return self.c.copy_ticks_range(  # type: ignore[no-any-return]
            symbol,
            int(date_from.timestamp()),
            int(date_to.timestamp()),
            flags,
        )

    def deals(
        self, date_from: datetime, date_to: datetime
    ) -> Any:
        return self.c.deals(  # type: ignore[no-any-return]
            int(date_from.timestamp()), int(date_to.timestamp())
        )

    def version(self) -> Any:
        return self.c.version()  # type: ignore[no-any-return]

    def order_send(self, request: dict[str, Any]) -> Any:
        return self.c.order_send(  # type: ignore[no-any-return]
            symbol=request["symbol"],
            order_type=request["order_type"],
            volume=request["volume"],
            price=request["price"],
            sl=request.get("sl", 0.0),
            tp=request.get("tp", 0.0),
            comment=request.get("comment", ""),
            deviation=request.get("deviation"),
            magic=request.get("magic"),
            type_filling=request.get("type_filling"),
            type_time=request.get("type_time"),
            trade_action=request.get("trade_action"),
        )

    def order_close(
        self, ticket: int, volume: float | None = None
    ) -> Any:
        return self.c.order_close(ticket, volume)  # type: ignore[no-any-return]

    def order_cancel(self, ticket: int) -> Any:
        return self.c.order_cancel(ticket)  # type: ignore[no-any-return]

    def shutdown(self) -> None:
        if self.c is not None:
            self.c.shutdown()
            # Give the MQL5 EA time to detect disconnect and recreate the pipe.
            time.sleep(1.0)
            self.c = None


ADAPTERS = {"official": Official, "bridge": Bridge}

