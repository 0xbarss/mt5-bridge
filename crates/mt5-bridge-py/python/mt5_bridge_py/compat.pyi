"""Type stubs for `mt5_bridge_py.compat`."""

from __future__ import annotations

from typing import Any, Optional

from . import AsyncClient, Client, constants

__all__ = [
    "initialize",
    "initialize_async",
    "shutdown",
    "symbol_info",
    "symbols_get",
    "symbol_select",
    "copy_rates_from_pos",
    "copy_rates_from",
    "copy_rates_range",
    "copy_rates",
    "copy_ticks_from",
    "copy_ticks_range",
    "positions_get",
    "positions_total",
    "orders_get",
    "orders_total",
    "history_deals_get",
    "history_orders_get",
    "order_send",
    "order_check",
    "order_calc_margin",
    "order_calc_profit",
    "book_get",
    "calculate_lot_size",
    "account_info",
    "terminal_info",
    "version",
    "last_error",
    "copy_rates_chunked",
    "copy_rates_np",
    "copy_rates_from_pos_np",
    "TRADE_ACTION_DEAL",
    "TRADE_ACTION_PENDING",
    "TRADE_ACTION_SLTP",
    "TRADE_ACTION_MODIFY",
    "TRADE_ACTION_REMOVE",
    "TRADE_ACTION_CLOSE_BY",
]

TRADE_ACTION_DEAL: int
TRADE_ACTION_PENDING: int
TRADE_ACTION_SLTP: int
TRADE_ACTION_MODIFY: int
TRADE_ACTION_REMOVE: int
TRADE_ACTION_CLOSE_BY: int

def initialize(
    login: int = 0,
    password: str = "",
    server: str = "",
    path: Optional[str] = None,
    timeout: int = 60000,
    portable: bool = False,
    secret: Optional[str] = None,
    client: Optional[Client] = None,
) -> bool: ...

def initialize_async(
    login: int = 0,
    password: str = "",
    server: str = "",
    secret: Optional[str] = None,
) -> None: ...

def shutdown() -> None: ...

def symbol_info(symbol: str) -> Any: ...

def symbols_get(group: Optional[str] = None) -> list[Any]: ...

def symbol_select(symbol: str, enable: bool) -> None: ...

def copy_rates_from_pos(
    symbol: str, timeframe: Any, start_pos: int, count: int
) -> list[Any]: ...

def copy_rates_from(
    symbol: str, timeframe: Any, date_from: int, count: int
) -> list[Any]: ...

def copy_rates_range(
    symbol: str, timeframe: Any, date_from: int, date_to: int
) -> list[Any]: ...

def copy_rates(
    symbol: str, timeframe: Any, date_from: int, date_to: int
) -> list[Any]: ...

def copy_ticks_from(
    symbol: str, date_from: int, count: int, flags: int = 3
) -> list[Any]: ...

def copy_ticks_range(
    symbol: str, date_from: int, date_to: int, flags: int = 3
) -> list[Any]: ...

def positions_get(
    symbol: Optional[str] = None,
    group: Optional[str] = None,
    ticket: Optional[int] = None,
) -> list[Any]: ...

def positions_total() -> int: ...

def orders_get(
    symbol: Optional[str] = None,
    group: Optional[str] = None,
    ticket: Optional[int] = None,
) -> list[Any]: ...

def orders_total() -> int: ...

def history_deals_get(
    date_from: int,
    date_to: int,
    symbol: Optional[str] = None,
    group: Optional[str] = None,
    ticket: Optional[int] = None,
    position: Optional[int] = None,
) -> list[Any]: ...

def history_orders_get(
    date_from: int,
    date_to: int,
    group: Optional[str] = None,
    ticket: Optional[int] = None,
    position: Optional[int] = None,
) -> list[Any]: ...

def order_send(request: dict[str, Any]) -> Any: ...

def order_check(request: dict[str, Any]) -> Any: ...

def order_calc_margin(action: Any, symbol: str, volume: float, price: float) -> float: ...

def order_calc_profit(
    action: Any, symbol: str, volume: float, open_price: float, close: float
) -> float: ...

def book_get(symbol: str) -> list[dict[str, Any]]: ...

def calculate_lot_size(
    symbol: str,
    risk_percent: float,
    stop_distance: float,
    balance: float,
) -> float: ...

def account_info() -> Any: ...

def terminal_info() -> Any: ...

def version() -> Any: ...

def last_error() -> tuple[int, str]: ...

def copy_rates_chunked(
    symbol: str,
    timeframe: Any,
    start: int,
    end: int,
    chunk_bars: int = 2000,
) -> list[Any]: ...

def copy_rates_np(
    symbol: str, timeframe: Any, date_from: int, date_to: int
) -> Any: ...

def copy_rates_from_pos_np(
    symbol: str, timeframe: Any, start_pos: int, count: int
) -> Any: ...
