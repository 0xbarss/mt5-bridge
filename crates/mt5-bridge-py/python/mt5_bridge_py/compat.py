"""Drop-in compatibility layer for the official ``MetaTrader5`` Python package.

This module mirrors the official ``mt5`` module's function signatures and
return types (namedtuples, NumPy optional) while delegating to the
``mt5_bridge_py`` ``Client`` / ``AsyncClient`` bindings under the hood.

Usage::

    import mt5_bridge_py as mt5
    from mt5_bridge_py import compat

    compat.initialize(secret="test")
    info = compat.symbol_info("EURUSD")
    rates = compat.copy_rates_from_pos("EURUSD", mt5.TIMEFRAME_H1, 0, 100)
    positions = compat.positions_get(symbol="EURUSD")
    result = compat.order_send({
        "action": mt5.TRADE_ACTION_DEAL,
        "type": mt5.ORDER_TYPE_BUY,
        "symbol": "EURUSD",
        "volume": 0.1,
        "price": 1.0850,
        "sl": 1.0800,
        "tp": 1.0900,
    })
    compat.shutdown()
"""

from __future__ import annotations

from collections import namedtuple
from typing import Any, Callable, Optional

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

# ---------------------------------------------------------------------------
# Official MetaTrader5 action / type constants (mirrors of mt5_bridge_py.constants)
# ---------------------------------------------------------------------------
TRADE_ACTION_DEAL = 1
TRADE_ACTION_PENDING = 2
TRADE_ACTION_SLTP = 3
TRADE_ACTION_MODIFY = 4
TRADE_ACTION_REMOVE = 5
TRADE_ACTION_CLOSE_BY = 6

# ---------------------------------------------------------------------------
# Module-level connection state (mirrors official mt5 module behaviour)
# ---------------------------------------------------------------------------
_client: Optional[Client] = None
_async_client: Optional[AsyncClient] = None
_async_mode: bool = False


def _get_client() -> Client:
    if _client is None:
        raise RuntimeError("not initialized; call compat.initialize() first")
    return _client


def _get_async_client() -> AsyncClient:
    if _async_client is None:
        raise RuntimeError("not initialized; call compat.initialize() first")
    return _async_client


# ---------------------------------------------------------------------------
# Namedtuple result types (mirror official MetaTrader5 namedtuples)
# ---------------------------------------------------------------------------

_TradeResult = namedtuple(  # type: ignore[name-match]
    "TradeResult",
    [
        "retcode",
        "deal",
        "order",
        "volume",
        "price",
        "bid",
        "ask",
        "comment",
        "request_id",
        "retcode_external",
    ],
)

_Position = namedtuple(  # type: ignore[name-match]
    "Position",
    [
        "ticket",
        "time",
        "type",
        "magic",
        "identifier",
        "reason",
        "volume",
        "price_open",
        "sl",
        "tp",
        "price_current",
        "profit",
        "swap",
        "symbol",
        "comment",
        "external_id",
        "time_msc",
        "time_update",
        "time_update_msc",
    ],
)

_SymbolInfo = namedtuple(  # type: ignore[name-match]
    "SymbolInfo",
    [
        "name",
        "custom",
        "chart_mode",
        "select",
        "visible",
        "session_deals",
        "session_buy_orders",
        "session_sell_orders",
        "volume",
        "volumehigh",
        "volumelow",
        "time",
        "digits",
        "spread",
        "spread_float",
        "ticks_bookdepth",
        "trade_calc_mode",
        "trade_mode",
        "start_time",
        "expiration_time",
        "trade_stops_level",
        "trade_freeze_level",
        "trade_exemode",
        "swap_mode",
        "swap_rollover3days",
        "margin_hedged_use_leg",
        "expiration_mode",
        "filling_mode",
        "order_mode",
        "order_gtc_mode",
        "option_mode",
        "option_right",
        "bid",
        "bidhigh",
        "bidlow",
        "ask",
        "askhigh",
        "asklow",
        "last",
        "lasthigh",
        "lastlow",
        "volume_real",
        "volumehigh_real",
        "volumelow_real",
        "option_strike",
        "point",
        "trade_tick_value",
        "trade_tick_value_profit",
        "trade_tick_value_loss",
        "trade_tick_size",
        "trade_contract_size",
        "trade_accrued_interest",
        "trade_face_value",
        "trade_liquidity_rate",
        "volume_min",
        "volume_max",
        "volume_step",
        "volume_limit",
        "swap_long",
        "swap_short",
        "margin_initial",
        "margin_maintenance",
        "session_volume",
        "session_turnover",
        "session_interest",
        "session_buy_orders_volume",
        "session_sell_orders_volume",
        "session_open",
        "session_close",
        "session_aw",
        "session_price_settlement",
        "session_price_limit_min",
        "session_price_limit_max",
        "margin_hedged",
        "price_change",
        "price_volatility",
        "price_theoretical",
        "price_greeks_delta",
        "price_greeks_theta",
        "price_greeks_gamma",
        "price_greeks_vega",
        "price_greeks_rho",
        "price_greeks_omega",
        "price_sensitivity",
        "basis",
        "category",
        "currency_base",
        "currency_profit",
        "currency_margin",
        "bank",
        "description",
        "exchange",
        "formula",
        "isin",
        "path",
        "symbol",
        "tick_value",
        "tick_size",
        "lot_step",
        "min_lot",
        "max_lot",
    ],
)

_AccountInfo = namedtuple(  # type: ignore[name-match]
    "AccountInfo",
    [
        "login",
        "trade_mode",
        "leverage",
        "limit_orders",
        "margin_so_mode",
        "trade_allowed",
        "trade_expert",
        "margin_mode",
        "currency_digits",
        "fifo_close",
        "balance",
        "credit",
        "profit",
        "equity",
        "margin",
        "margin_free",
        "free_margin",
        "margin_level",
        "margin_so_call",
        "margin_so_so",
        "margin_initial",
        "margin_maintenance",
        "assets",
        "liabilities",
        "commission_blocked",
        "name",
        "server",
        "currency",
        "company",
    ],
)

_TerminalInfo = namedtuple(  # type: ignore[name-match]
    "TerminalInfo",
    [
        "community_account",
        "community_connection",
        "connected",
        "dlls_allowed",
        "trade_allowed",
        "tradeapi_disabled",
        "email_enabled",
        "ftp_enabled",
        "notifications_enabled",
        "mqid",
        "build",
        "maxbars",
        "codepage",
        "ping_last",
        "community_balance",
        "retransmission",
        "company",
        "name",
        "language",
        "path",
        "data_path",
        "commondata_path",
        "server_time_convention",
        "server_utc_offset_seconds",
        "convert_to_utc",
    ],
)

_VersionInfo = namedtuple("VersionInfo", ["build", "mql_build", "release_date"])  # type: ignore[name-match]

_Rate = namedtuple("Rate", ["time", "open", "high", "low", "close", "tick_volume", "spread", "real_volume"])  # type: ignore[name-match]

_Tick = namedtuple(  # type: ignore[name-match]
    "Tick",
    ["symbol", "time_msc", "time", "bid", "ask", "last", "volume", "flags", "volume_real"],
)

_Order = namedtuple(  # type: ignore[name-match]
    "Order",
    [
        "ticket",
        "time_setup",
        "time_setup_msc",
        "time_done",
        "time_done_msc",
        "time_expiration",
        "type",
        "type_time",
        "type_filling",
        "state",
        "magic",
        "position_id",
        "position_by_id",
        "reason",
        "volume_initial",
        "volume_current",
        "price_open",
        "sl",
        "tp",
        "price_current",
        "price_stoplimit",
        "symbol",
        "comment",
        "external_id",
    ],
)

_Deal = namedtuple(  # type: ignore[name-match]
    "Deal",
    [
        "ticket",
        "order",
        "position_id",
        "time",
        "time_msc",
        "type",
        "entry",
        "magic",
        "volume",
        "price",
        "commission",
        "swap",
        "profit",
        "fee",
        "reason",
        "symbol",
        "comment",
        "external_id",
    ],
)

_HistoryOrder = namedtuple(  # type: ignore[name-match]
    "HistoryOrder",
    [
        "ticket",
        "time_setup",
        "time_setup_msc",
        "time_done",
        "time_done_msc",
        "time_expiration",
        "type",
        "type_time",
        "type_filling",
        "state",
        "magic",
        "position_id",
        "position_by_id",
        "reason",
        "volume_initial",
        "volume_current",
        "price_open",
        "sl",
        "tp",
        "price_current",
        "price_stoplimit",
        "symbol",
        "comment",
        "external_id",
    ],
)


# ---------------------------------------------------------------------------
# Connection management
# ---------------------------------------------------------------------------

def initialize(
    login: int = 0,
    password: str = "",
    server: str = "",
    path: Optional[str] = None,
    timeout: int = 60000,
    portable: bool = False,
    secret: Optional[str] = None,
    client: Optional[Client] = None,
) -> bool:
    """Initialize the connection to MetaTrader 5.

    Wraps :meth:`Client.connect_with_secret` / :meth:`Client.connect`
    / :meth:`Client.connect_with_pipe`. After a successful call the module
    holds a module-level :class:`Client` that all other functions use.

    If ``client`` is supplied (e.g. from :func:`mt5_bridge_py.testing.connect_fake`)
    it is used directly, which is useful for offline/fake-pipe testing.

    Returns ``True`` on success, raises :class:`mt5_bridge_py.Mt5Error` on
    failure.
    """
    global _client
    from . import Mt5Error

    if _client is not None:
        return True

    if client is not None:
        _client = client
        return True

    try:
        if secret is not None:
            _client = Client.connect_with_secret(secret)
        elif login != 0 or password or server:
            _client = Client.connect(login, password, server)
        else:
            _client = Client.connect_with_secret("")
        return True
    except Mt5Error:
        _client = None
        raise


def initialize_async(
    login: int = 0,
    password: str = "",
    server: str = "",
    secret: Optional[str] = None,
) -> None:
    """Initialize an async :class:`AsyncClient` for use with the async API."""
    global _async_client, _async_mode
    from . import Mt5Error

    if _async_client is not None:
        return

    try:
        if secret is not None:
            _async_client = AsyncClient.connect_with_secret(secret)  # type: ignore[assignment]
        elif login != 0 or password or server:
            _async_client = AsyncClient.connect(login, password, server)  # type: ignore[assignment]
        else:
            _async_client = AsyncClient.connect_with_secret("")  # type: ignore[assignment]
        _async_mode = True
    except Mt5Error:
        _async_client = None
        raise


def shutdown() -> None:
    """Shutdown the module-level connection."""
    global _client, _async_client, _async_mode
    if _client is not None:
        _client.shutdown()
        _client = None
    if _async_client is not None:
        import asyncio

        asyncio.run(_async_client.shutdown())
        _async_client = None
    _async_mode = False


# ---------------------------------------------------------------------------
# Market data
# ---------------------------------------------------------------------------

def symbol_info(symbol: str) -> _SymbolInfo:
    """Return symbol properties as a namedtuple (official ``mt5.symbol_info``)."""
    info = _get_client().symbol_info(symbol)
    return _SymbolInfo(
        name=info.name,
        custom=info.custom,
        chart_mode=info.chart_mode,
        select=info.select,
        visible=info.visible,
        session_deals=info.session_deals,
        session_buy_orders=info.session_buy_orders,
        session_sell_orders=info.session_sell_orders,
        volume=info.volume,
        volumehigh=info.volumehigh,
        volumelow=info.volumelow,
        time=info.time,
        digits=info.digits,
        spread=info.spread,
        spread_float=info.spread_float,
        ticks_bookdepth=info.ticks_bookdepth,
        trade_calc_mode=info.trade_calc_mode,
        trade_mode=info.trade_mode,
        start_time=info.start_time,
        expiration_time=info.expiration_time,
        trade_stops_level=info.trade_stops_level,
        trade_freeze_level=info.trade_freeze_level,
        trade_exemode=info.trade_exemode,
        swap_mode=info.swap_mode,
        swap_rollover3days=info.swap_rollover3days,
        margin_hedged_use_leg=info.margin_hedged_use_leg,
        expiration_mode=info.expiration_mode,
        filling_mode=info.filling_mode,
        order_mode=info.order_mode,
        order_gtc_mode=info.order_gtc_mode,
        option_mode=info.option_mode,
        option_right=info.option_right,
        bid=info.bid,
        bidhigh=info.bidhigh,
        bidlow=info.bidlow,
        ask=info.ask,
        askhigh=info.askhigh,
        asklow=info.asklow,
        last=info.last,
        lasthigh=info.lasthigh,
        lastlow=info.lastlow,
        volume_real=info.volume_real,
        volumehigh_real=info.volumehigh_real,
        volumelow_real=info.volumelow_real,
        option_strike=info.option_strike,
        point=info.point,
        trade_tick_value=info.trade_tick_value,
        trade_tick_value_profit=info.trade_tick_value_profit,
        trade_tick_value_loss=info.trade_tick_value_loss,
        trade_tick_size=info.trade_tick_size,
        trade_contract_size=info.trade_contract_size,
        trade_accrued_interest=info.trade_accrued_interest,
        trade_face_value=info.trade_face_value,
        trade_liquidity_rate=info.trade_liquidity_rate,
        volume_min=info.volume_min,
        volume_max=info.volume_max,
        volume_step=info.volume_step,
        volume_limit=info.volume_limit,
        swap_long=info.swap_long,
        swap_short=info.swap_short,
        margin_initial=info.margin_initial,
        margin_maintenance=info.margin_maintenance,
        session_volume=info.session_volume,
        session_turnover=info.session_turnover,
        session_interest=info.session_interest,
        session_buy_orders_volume=info.session_buy_orders_volume,
        session_sell_orders_volume=info.session_sell_orders_volume,
        session_open=info.session_open,
        session_close=info.session_close,
        session_aw=info.session_aw,
        session_price_settlement=info.session_price_settlement,
        session_price_limit_min=info.session_price_limit_min,
        session_price_limit_max=info.session_price_limit_max,
        margin_hedged=info.margin_hedged,
        price_change=info.price_change,
        price_volatility=info.price_volatility,
        price_theoretical=info.price_theoretical,
        price_greeks_delta=info.price_greeks_delta,
        price_greeks_theta=info.price_greeks_theta,
        price_greeks_gamma=info.price_greeks_gamma,
        price_greeks_vega=info.price_greeks_vega,
        price_greeks_rho=info.price_greeks_rho,
        price_greeks_omega=info.price_greeks_omega,
        price_sensitivity=info.price_sensitivity,
        basis=info.basis,
        category=info.category,
        currency_base=info.currency_base,
        currency_profit=info.currency_profit,
        currency_margin=info.currency_margin,
        bank=info.bank,
        description=info.description,
        exchange=info.exchange,
        formula=info.formula,
        isin=info.isin,
        path=info.path,
        symbol=info.symbol,
        tick_value=info.tick_value,
        tick_size=info.tick_size,
        lot_step=info.lot_step,
        min_lot=info.min_lot,
        max_lot=info.max_lot,
    )


def symbols_get(group: Optional[str] = None) -> list[_SymbolInfo]:
    """Return all symbols, optionally filtered by a group mask."""
    infos = _get_client().symbols_get(group)
    return [symbol_info_from_py(info) for info in infos]


def symbol_info_from_py(info: Any) -> _SymbolInfo:
    """Convert a :class:`PySymbolInfo` to a :class:`_SymbolInfo` namedtuple."""
    return _SymbolInfo(
        info.name,
        info.custom,
        info.chart_mode,
        info.select,
        info.visible,
        info.session_deals,
        info.session_buy_orders,
        info.session_sell_orders,
        info.volume,
        info.volumehigh,
        info.volumelow,
        info.time,
        info.digits,
        info.spread,
        info.spread_float,
        info.ticks_bookdepth,
        info.trade_calc_mode,
        info.trade_mode,
        info.start_time,
        info.expiration_time,
        info.trade_stops_level,
        info.trade_freeze_level,
        info.trade_exemode,
        info.swap_mode,
        info.swap_rollover3days,
        info.margin_hedged_use_leg,
        info.expiration_mode,
        info.filling_mode,
        info.order_mode,
        info.order_gtc_mode,
        info.option_mode,
        info.option_right,
        info.bid,
        info.bidhigh,
        info.bidlow,
        info.ask,
        info.askhigh,
        info.asklow,
        info.last,
        info.lasthigh,
        info.lastlow,
        info.volume_real,
        info.volumehigh_real,
        info.volumelow_real,
        info.option_strike,
        info.point,
        info.trade_tick_value,
        info.trade_tick_value_profit,
        info.trade_tick_value_loss,
        info.trade_tick_size,
        info.trade_contract_size,
        info.trade_accrued_interest,
        info.trade_face_value,
        info.trade_liquidity_rate,
        info.volume_min,
        info.volume_max,
        info.volume_step,
        info.volume_limit,
        info.swap_long,
        info.swap_short,
        info.margin_initial,
        info.margin_maintenance,
        info.session_volume,
        info.session_turnover,
        info.session_interest,
        info.session_buy_orders_volume,
        info.session_sell_orders_volume,
        info.session_open,
        info.session_close,
        info.session_aw,
        info.session_price_settlement,
        info.session_price_limit_min,
        info.session_price_limit_max,
        info.margin_hedged,
        info.price_change,
        info.price_volatility,
        info.price_theoretical,
        info.price_greeks_delta,
        info.price_greeks_theta,
        info.price_greeks_gamma,
        info.price_greeks_vega,
        info.price_greeks_rho,
        info.price_greeks_omega,
        info.price_sensitivity,
        info.basis,
        info.category,
        info.currency_base,
        info.currency_profit,
        info.currency_margin,
        info.bank,
        info.description,
        info.exchange,
        info.formula,
        info.isin,
        info.path,
        info.symbol,
        info.tick_value,
        info.tick_size,
        info.lot_step,
        info.min_lot,
        info.max_lot,
    )


def symbol_select(symbol: str, enable: bool) -> None:
    """Enable or disable a symbol in the Market Watch."""
    _get_client().symbol_select(symbol, enable)


def copy_rates_from_pos(
    symbol: str, timeframe: Any, start_pos: int, count: int
) -> list[_Rate]:
    """Return up to ``count`` rates starting at bar index ``start_pos``."""
    rates = _get_client().copy_rates_from_pos(symbol, timeframe, start_pos, count)
    return [_rate_from_py(r) for r in rates]


def copy_rates_from(
    symbol: str, timeframe: Any, date_from: int, count: int
) -> list[_Rate]:
    """Return up to ``count`` rates ending at or before ``date_from``."""
    rates = _get_client().copy_rates_from(symbol, timeframe, date_from, count)
    return [_rate_from_py(r) for r in rates]


def copy_rates_range(
    symbol: str, timeframe: Any, date_from: int, date_to: int
) -> list[_Rate]:
    """Return rates within ``[date_from, date_to]`` (UTC seconds)."""
    rates = _get_client().copy_rates_range(symbol, timeframe, date_from, date_to)
    return [_rate_from_py(r) for r in rates]


def copy_rates(
    symbol: str, timeframe: Any, date_from: int, date_to: int
) -> list[_Rate]:
    """Alias for :func:`copy_rates_range`."""
    return copy_rates_range(symbol, timeframe, date_from, date_to)


def copy_ticks_from(
    symbol: str, date_from: int, count: int, flags: int = 3
) -> list[_Tick]:
    """Return up to ``count`` ticks starting from ``date_from`` (UTC seconds) as ``Tick`` namedtuples."""
    return [_tick_from_py(t) for t in _get_client().copy_ticks_from(symbol, date_from, count, flags)]


def copy_ticks_range(
    symbol: str, date_from: int, date_to: int, flags: int = 3
) -> list[_Tick]:
    """Return ticks within ``[date_from, date_to]`` (UTC seconds) as ``Tick`` namedtuples."""
    return [_tick_from_py(t) for t in _get_client().copy_ticks_range(symbol, date_from, date_to, flags)]


def _rate_from_py(rate: Any) -> _Rate:
    return _Rate(
        time=rate.time,
        open=rate.open,
        high=rate.high,
        low=rate.low,
        close=rate.close,
        tick_volume=rate.tick_volume,
        spread=rate.spread,
        real_volume=rate.real_volume,
    )


# ---------------------------------------------------------------------------
# Trading
# ---------------------------------------------------------------------------

def positions_get(
    symbol: Optional[str] = None, group: Optional[str] = None, ticket: Optional[int] = None
) -> list[_Position]:
    """Return open positions, optionally filtered by symbol/group/ticket."""
    positions = _get_client().positions(magic=None, symbol=symbol, group=group, ticket=ticket)
    return [_position_from_py(p) for p in positions]


def positions_total() -> int:
    """Return the number of open positions."""
    return _get_client().positions_total()


def orders_get(
    symbol: Optional[str] = None, group: Optional[str] = None, ticket: Optional[int] = None
) -> list[_Order]:
    """Return pending orders, optionally filtered, as a list of ``Order`` namedtuples."""
    orders = _get_client().pending_orders(magic=None, symbol=symbol, group=group, ticket=ticket)
    return [_order_from_py(o) for o in orders]


def orders_total() -> int:
    """Return the number of active pending orders."""
    return _get_client().orders_total()


def history_deals_get(
    date_from: int,
    date_to: int,
    symbol: Optional[str] = None,
    group: Optional[str] = None,
    ticket: Optional[int] = None,
    position: Optional[int] = None,
) -> list[_Deal]:
    """Return completed deals in ``[date_from, date_to]`` as a list of ``Deal`` namedtuples."""
    deals = _get_client().deals(
        date_from, date_to, magic=None, symbol=symbol, group=group, ticket=ticket, position=position
    )
    return [_deal_from_py(d) for d in deals]


def history_orders_get(
    date_from: int,
    date_to: int,
    group: Optional[str] = None,
    ticket: Optional[int] = None,
    position: Optional[int] = None,
) -> list[_HistoryOrder]:
    """Return historical orders in ``[date_from, date_to]`` as a list of ``HistoryOrder`` namedtuples."""
    orders = _get_client().history_orders(
        date_from, date_to, group=group, ticket=ticket, position=position
    )
    return [_history_order_from_py(o) for o in orders]


def _position_from_py(pos: Any) -> _Position:
    return _Position(
        ticket=pos.ticket,
        time=pos.time,
        type=pos.position_type,
        magic=pos.magic,
        identifier=pos.identifier,
        reason=pos.reason,
        volume=pos.volume,
        price_open=pos.price_open,
        sl=pos.stop_loss,
        tp=pos.take_profit,
        price_current=pos.price_current,
        profit=pos.profit,
        swap=pos.swap,
        symbol=pos.symbol,
        comment=pos.comment,
        external_id=pos.external_id,
        time_msc=pos.time_msc,
        time_update=pos.time_update,
        time_update_msc=pos.time_update_msc,
    )


def _trade_result_from_py(tr: Any) -> _TradeResult:
    return _TradeResult(
        retcode=tr.retcode,
        deal=tr.deal,
        order=tr.order,
        volume=tr.volume,
        price=tr.price,
        bid=tr.bid,
        ask=tr.ask,
        comment=tr.comment,
        request_id=tr.request_id,
        retcode_external=tr.retcode_external,
    )


def _tick_from_py(t: Any) -> _Tick:
    return _Tick(
        symbol=t.symbol,
        time_msc=t.time_msc,
        time=t.time,
        bid=t.bid,
        ask=t.ask,
        last=t.last,
        volume=t.volume,
        flags=t.flags,
        volume_real=t.volume_real,
    )


def _order_from_py(o: Any) -> _Order:
    return _Order(
        ticket=o.ticket,
        time_setup=o.time_setup,
        time_setup_msc=o.time_setup_msc,
        time_done=o.time_done,
        time_done_msc=o.time_done_msc,
        time_expiration=o.time_expiration,
        type=o.order_type,
        type_time=o.type_time,
        type_filling=o.type_filling,
        state=o.state,
        magic=o.magic,
        position_id=o.position_id,
        position_by_id=o.position_by_id,
        reason=o.reason,
        volume_initial=o.volume_initial,
        volume_current=o.volume_current,
        price_open=o.price_open,
        sl=o.stop_loss,
        tp=o.take_profit,
        price_current=o.price_current,
        price_stoplimit=o.price_stoplimit,
        symbol=o.symbol,
        comment=o.comment,
        external_id=o.external_id,
    )


def _deal_from_py(d: Any) -> _Deal:
    return _Deal(
        ticket=d.ticket,
        order=d.order,
        position_id=d.position_id,
        time=d.time,
        time_msc=d.time_msc,
        type=d.direction,
        entry=d.entry,
        magic=d.magic,
        volume=d.volume,
        price=d.price,
        commission=d.commission,
        swap=d.swap,
        profit=d.profit,
        fee=d.fee,
        reason=d.reason,
        symbol=d.symbol,
        comment=d.comment,
        external_id=d.external_id,
    )


def _history_order_from_py(o: Any) -> _HistoryOrder:
    return _HistoryOrder(
        ticket=o.ticket,
        time_setup=o.time_setup,
        time_setup_msc=o.time_setup_msc,
        time_done=o.time_done,
        time_done_msc=o.time_done_msc,
        time_expiration=o.time_expiration,
        type=o.order_type,
        type_time=o.type_time,
        type_filling=o.type_filling,
        state=o.state,
        magic=o.magic,
        position_id=o.position_id,
        position_by_id=o.position_by_id,
        reason=o.reason,
        volume_initial=o.volume_initial,
        volume_current=o.volume_current,
        price_open=o.price_open,
        sl=o.stop_loss,
        tp=o.take_profit,
        price_current=o.price_current,
        price_stoplimit=o.price_stoplimit,
        symbol=o.symbol,
        comment=o.comment,
        external_id=o.external_id,
    )


def _parse_order_request(request: dict[str, Any]) -> dict[str, Any]:
    """Translate an official-MetaTrader5-style request dict into kwargs for
    :meth:`Client.order_send`.

    Recognised keys (official names)::

        action, symbol, volume, price, type, sl, tp, deviation, magic,
        comment, type_time, type_filling, expiration, position, position_by,
        stop_limit

    ``action`` is accepted for API compatibility; the underlying bridge
    infers market vs pending from ``type``.
    """
    action = request.get("action", TRADE_ACTION_DEAL)
    order_type = request.get("type")
    if order_type is None:
        raise ValueError("request missing required key 'type'")

    # Map official MT5 order type ints to bridge order type names.
    ot_map = {
        0: "buy",
        1: "sell",
        2: "buy_limit",
        3: "sell_limit",
        4: "buy_stop",
        5: "sell_stop",
        6: "buy_stop_limit",
        7: "sell_stop_limit",
    }
    ot: str | None
    if isinstance(order_type, str):
        ot = order_type.lower()
    elif isinstance(order_type, int):
        ot = ot_map.get(order_type)
        if ot is None:
            raise ValueError(f"unknown order type: {order_type}")
    else:
        # constants.OrderType IntEnum → str via name
        ot = order_type.name.lower()
    assert ot is not None

    return {
        "symbol": request["symbol"],
        "order_type": ot,
        "volume": float(request["volume"]),
        "price": float(request.get("price", 0.0)),
        "sl": float(request.get("sl", 0.0)),
        "tp": float(request.get("tp", 0.0)),
        "comment": str(request.get("comment", "")),
        "deviation": request.get("deviation"),
        "expiration": request.get("expiration"),
        "magic": request.get("magic"),
        "client_order_id": request.get("client_order_id"),
        "type_filling": request.get("type_filling"),
        "stop_limit": float(request.get("stop_limit", 0.0)),
        "type_time": request.get("type_time"),
        "position": request.get("position"),
        "position_by": request.get("position_by"),
    }


def order_send(request: dict[str, Any]) -> _TradeResult:
    """Send an order from an official-MetaTrader5-style request dict.

    Example::

        result = compat.order_send({
            "action": mt5.TRADE_ACTION_DEAL,
            "type": mt5.ORDER_TYPE_BUY,
            "symbol": "EURUSD",
            "volume": 0.1,
            "price": 1.0850,
            "sl": 1.0800,
            "tp": 1.0900,
        })
    """
    kwargs = _parse_order_request(request)
    result = _get_client().order_send(**kwargs)
    return _trade_result_from_py(result)


def order_check(request: dict[str, Any]) -> Any:
    """Dry-run pre-trade check from an official-MetaTrader5-style request dict."""
    kwargs = _parse_order_request(request)
    # order_check requires a market order type (buy/sell); translate dict.
    ot = kwargs.pop("order_type")
    if ot == "buy":
        side = "buy"
    elif ot == "sell":
        side = "sell"
    else:
        raise ValueError(f"order_check requires a market order type (buy/sell), got {ot}")
    return _get_client().order_check(side, kwargs["symbol"], kwargs["volume"], kwargs["price"])


def order_calc_margin(action: Any, symbol: str, volume: float, price: float) -> float:
    """Return margin required for a hypothetical market order."""
    return _get_client().order_calc_margin(action, symbol, volume, price)


def order_calc_profit(
    action: Any, symbol: str, volume: float, open_price: float, close: float
) -> float:
    """Return profit for a hypothetical market order."""
    return _get_client().order_calc_profit(action, symbol, volume, open_price, close)


def book_get(symbol: str) -> list[dict[str, Any]]:
    """Return a one-shot DOM snapshot for ``symbol``.

    Returns a list of dicts, each with keys ``book_type`` (1=bid/buy, 2=ask/sell),
    ``price``, ``volume``, and ``volume_real``.
    """
    client = _get_client()
    levels = client.book_get(symbol)
    return [
        {
            "book_type": l.book_type,
            "price": l.price,
            "volume": l.volume,
            "volume_real": l.volume_real,
        }
        for l in levels
    ]


def calculate_lot_size(
    symbol: str,
    risk_percent: float,
    stop_distance: float,
    balance: float,
) -> float:
    """Calculate lot size for a given risk percentage and stop distance.

    `risk_percent` is the percentage of `balance` to risk (e.g. ``1.0`` = 1%).
    `stop_distance` is the price distance from entry to stop loss (price units).
    `balance` is the account balance in the account currency.

    Returns the lot size rounded down to the nearest valid lot step
    (never exceeding the intended risk) and clamped to ``[min_lot, max_lot]``.

    Example::

        lot = compat.calculate_lot_size("EURUSD", 1.0, 0.0050, 10_000.0)
    """
    client = _get_client()
    info = client.symbol_info(symbol)
    return info.calculate_lot_size(risk_percent, stop_distance, balance)


# ---------------------------------------------------------------------------
# Account / terminal
# ---------------------------------------------------------------------------

def account_info() -> _AccountInfo:
    """Return account information as a namedtuple."""
    info = _get_client().account_info()
    return _AccountInfo(
        login=info.login,
        trade_mode=info.trade_mode,
        leverage=info.leverage,
        limit_orders=info.limit_orders,
        margin_so_mode=info.margin_so_mode,
        trade_allowed=info.trade_allowed,
        trade_expert=info.trade_expert,
        margin_mode=info.margin_mode,
        currency_digits=info.currency_digits,
        fifo_close=info.fifo_close,
        balance=info.balance,
        credit=info.credit,
        profit=info.profit,
        equity=info.equity,
        margin=info.margin,
        margin_free=info.margin_free,
        free_margin=info.free_margin,
        margin_level=info.margin_level,
        margin_so_call=info.margin_so_call,
        margin_so_so=info.margin_so_so,
        margin_initial=info.margin_initial,
        margin_maintenance=info.margin_maintenance,
        assets=info.assets,
        liabilities=info.liabilities,
        commission_blocked=info.commission_blocked,
        name=info.name,
        server=info.server,
        currency=info.currency,
        company=info.company,
    )


def terminal_info() -> _TerminalInfo:
    """Return terminal status as a namedtuple."""
    info = _get_client().terminal_info()
    return _TerminalInfo(
        community_account=info.community_account,
        community_connection=info.community_connection,
        connected=info.connected,
        dlls_allowed=info.dlls_allowed,
        trade_allowed=info.trade_allowed,
        tradeapi_disabled=info.tradeapi_disabled,
        email_enabled=info.email_enabled,
        ftp_enabled=info.ftp_enabled,
        notifications_enabled=info.notifications_enabled,
        mqid=info.mqid,
        build=info.build,
        maxbars=info.maxbars,
        codepage=info.codepage,
        ping_last=info.ping_last,
        community_balance=info.community_balance,
        retransmission=info.retransmission,
        company=info.company,
        name=info.name,
        language=info.language,
        path=info.path,
        data_path=info.data_path,
        commondata_path=info.commondata_path,
        server_time_convention=info.server_time_convention,
        server_utc_offset_seconds=info.server_utc_offset_seconds,
        convert_to_utc=info.convert_to_utc,
    )


def version() -> _VersionInfo:
    """Return terminal and EA version information."""
    info = _get_client().version()
    return _VersionInfo(
        build=info.build,
        mql_build=info.mql_build,
        release_date=info.release_date,
    )


def last_error() -> tuple[int, str]:
    """Return ``(code, description)`` of the most recent bridge error."""
    return _get_client().last_error()


# ---------------------------------------------------------------------------
# Historical data (chunked)
# ---------------------------------------------------------------------------

def copy_rates_chunked(
    symbol: str,
    timeframe: Any,
    start: int,
    end: int,
    chunk_bars: int = 2000,
) -> list[_Rate]:
    """Fetch rates in chunks, bypassing the single-call bar limit."""
    rates = _get_client().copy_rates_chunked(symbol, timeframe, start, end, chunk_bars)
    return [_rate_from_py(r) for r in rates]


# ---------------------------------------------------------------------------
# NumPy variants
# ---------------------------------------------------------------------------

def copy_rates_np(symbol: str, timeframe: Any, date_from: int, date_to: int) -> Any:
    """Return rates as a NumPy structured array (or column arrays without NumPy)."""
    return _get_client().copy_rates_np(symbol, timeframe, date_from, date_to)


def copy_rates_from_pos_np(
    symbol: str, timeframe: Any, start_pos: int, count: int
) -> Any:
    """Return rates-from-pos as a NumPy structured array."""
    rates = _get_client().copy_rates_from_pos(symbol, timeframe, start_pos, count)
    return _rates_list_to_numpy(rates)


def _rates_list_to_numpy(rates: list[Any]) -> Any:
    """Convert a list of :class:`_Rate` namedtuples to a NumPy structured array,
    or fall back to plain column arrays when NumPy is unavailable."""
    try:
        import numpy as np  # type: ignore

        dtype = [
            ("time", "<i8"),
            ("open", "<f8"),
            ("high", "<f8"),
            ("low", "<f8"),
            ("close", "<f8"),
            ("tick_volume", "<i8"),
            ("spread", "<i4"),
            ("real_volume", "<i8"),
        ]
        arr = np.array(
            [(r.time, r.open, r.high, r.low, r.close, r.tick_volume, r.spread, r.real_volume) for r in rates],
            dtype=dtype,
        )
        return arr
    except ImportError:
        # Fallback: return columns as plain lists.
        return {
            "time": [r.time for r in rates],
            "open": [r.open for r in rates],
            "high": [r.high for r in rates],
            "low": [r.low for r in rates],
            "close": [r.close for r in rates],
            "tick_volume": [r.tick_volume for r in rates],
            "spread": [r.spread for r in rates],
            "real_volume": [r.real_volume for r in rates],
        }
