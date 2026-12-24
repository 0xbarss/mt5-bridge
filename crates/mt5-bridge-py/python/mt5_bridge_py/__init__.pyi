"""Type stubs for `mt5_bridge_py`."""

from enum import IntEnum
from typing import Any, AsyncIterator, Callable, Iterator, List, Self, TypeAlias, final

from . import constants as constants
from . import testing as testing
from . import compat as compat
from .constants import (
    COPY_TICKS_ALL as COPY_TICKS_ALL,
    COPY_TICKS_INFO as COPY_TICKS_INFO,
    COPY_TICKS_TRADE as COPY_TICKS_TRADE,
    DEAL_ENTRY_IN as DEAL_ENTRY_IN,
    DEAL_ENTRY_INOUT as DEAL_ENTRY_INOUT,
    DEAL_ENTRY_OUT as DEAL_ENTRY_OUT,
    DEAL_ENTRY_OUT_BY as DEAL_ENTRY_OUT_BY,
    EA_DEFAULT_MAGIC as EA_DEFAULT_MAGIC,
    ORDER_TYPE_BUY as ORDER_TYPE_BUY,
    ORDER_TYPE_BUY_LIMIT as ORDER_TYPE_BUY_LIMIT,
    ORDER_TYPE_BUY_STOP as ORDER_TYPE_BUY_STOP,
    ORDER_TYPE_BUY_STOP_LIMIT as ORDER_TYPE_BUY_STOP_LIMIT,
    ORDER_TYPE_SELL as ORDER_TYPE_SELL,
    ORDER_TYPE_SELL_LIMIT as ORDER_TYPE_SELL_LIMIT,
    ORDER_TYPE_SELL_STOP as ORDER_TYPE_SELL_STOP,
    ORDER_TYPE_SELL_STOP_LIMIT as ORDER_TYPE_SELL_STOP_LIMIT,
    ORDER_TIME_DAY as ORDER_TIME_DAY,
    ORDER_TIME_GTC as ORDER_TIME_GTC,
    ORDER_TIME_SPECIFIED as ORDER_TIME_SPECIFIED,
    ORDER_TIME_SPECIFIED_DAY as ORDER_TIME_SPECIFIED_DAY,
    TIMEFRAME_D1 as TIMEFRAME_D1,
    TIMEFRAME_H1 as TIMEFRAME_H1,
    TIMEFRAME_H2 as TIMEFRAME_H2,
    TIMEFRAME_H3 as TIMEFRAME_H3,
    TIMEFRAME_H4 as TIMEFRAME_H4,
    TIMEFRAME_H6 as TIMEFRAME_H6,
    TIMEFRAME_H8 as TIMEFRAME_H8,
    TIMEFRAME_H12 as TIMEFRAME_H12,
    TIMEFRAME_M1 as TIMEFRAME_M1,
    TIMEFRAME_M2 as TIMEFRAME_M2,
    TIMEFRAME_M3 as TIMEFRAME_M3,
    TIMEFRAME_M4 as TIMEFRAME_M4,
    TIMEFRAME_M5 as TIMEFRAME_M5,
    TIMEFRAME_M6 as TIMEFRAME_M6,
    TIMEFRAME_M10 as TIMEFRAME_M10,
    TIMEFRAME_M12 as TIMEFRAME_M12,
    TIMEFRAME_M15 as TIMEFRAME_M15,
    TIMEFRAME_M20 as TIMEFRAME_M20,
    TIMEFRAME_M30 as TIMEFRAME_M30,
    TIMEFRAME_MN1 as TIMEFRAME_MN1,
    TIMEFRAME_W1 as TIMEFRAME_W1,
    TRADE_RETCODE_CANCEL as TRADE_RETCODE_CANCEL,
    TRADE_RETCODE_CLIENT_DISABLES_AT as TRADE_RETCODE_CLIENT_DISABLES_AT,
    TRADE_RETCODE_CLOSE_ORDER_EXIST as TRADE_RETCODE_CLOSE_ORDER_EXIST,
    TRADE_RETCODE_CONNECTION as TRADE_RETCODE_CONNECTION,
    TRADE_RETCODE_DONE as TRADE_RETCODE_DONE,
    TRADE_RETCODE_DONE_PARTIAL as TRADE_RETCODE_DONE_PARTIAL,
    TRADE_RETCODE_ERROR as TRADE_RETCODE_ERROR,
    TRADE_RETCODE_FROZEN as TRADE_RETCODE_FROZEN,
    TRADE_RETCODE_INVALID as TRADE_RETCODE_INVALID,
    TRADE_RETCODE_INVALID_CLOSE_VOLUME as TRADE_RETCODE_INVALID_CLOSE_VOLUME,
    TRADE_RETCODE_INVALID_EXPIRATION as TRADE_RETCODE_INVALID_EXPIRATION,
    TRADE_RETCODE_INVALID_FILL as TRADE_RETCODE_INVALID_FILL,
    TRADE_RETCODE_INVALID_ORDER as TRADE_RETCODE_INVALID_ORDER,
    TRADE_RETCODE_INVALID_PRICE as TRADE_RETCODE_INVALID_PRICE,
    TRADE_RETCODE_INVALID_STOPS as TRADE_RETCODE_INVALID_STOPS,
    TRADE_RETCODE_INVALID_VOLUME as TRADE_RETCODE_INVALID_VOLUME,
    TRADE_RETCODE_LIMIT_ORDERS as TRADE_RETCODE_LIMIT_ORDERS,
    TRADE_RETCODE_LIMIT_POSITIONS as TRADE_RETCODE_LIMIT_POSITIONS,
    TRADE_RETCODE_LIMIT_VOLUME as TRADE_RETCODE_LIMIT_VOLUME,
    TRADE_RETCODE_LOCKED as TRADE_RETCODE_LOCKED,
    TRADE_RETCODE_MARKET_CLOSED as TRADE_RETCODE_MARKET_CLOSED,
    TRADE_RETCODE_NO_CHANGES as TRADE_RETCODE_NO_CHANGES,
    TRADE_RETCODE_NO_MONEY as TRADE_RETCODE_NO_MONEY,
    TRADE_RETCODE_ONLY_REAL as TRADE_RETCODE_ONLY_REAL,
    TRADE_RETCODE_ORDER_CHANGED as TRADE_RETCODE_ORDER_CHANGED,
    TRADE_RETCODE_PLACED as TRADE_RETCODE_PLACED,
    TRADE_RETCODE_POSITION_CLOSED as TRADE_RETCODE_POSITION_CLOSED,
    TRADE_RETCODE_PRICE_CHANGED as TRADE_RETCODE_PRICE_CHANGED,
    TRADE_RETCODE_PRICE_OFF as TRADE_RETCODE_PRICE_OFF,
    TRADE_RETCODE_REJECT as TRADE_RETCODE_REJECT,
    TRADE_RETCODE_REQUOTE as TRADE_RETCODE_REQUOTE,
    TRADE_RETCODE_SERVER_DISABLES_AT as TRADE_RETCODE_SERVER_DISABLES_AT,
    TRADE_RETCODE_TIMEOUT as TRADE_RETCODE_TIMEOUT,
    TRADE_RETCODE_TOO_MANY_REQUESTS as TRADE_RETCODE_TOO_MANY_REQUESTS,
    TRADE_RETCODE_TRADE_DISABLED as TRADE_RETCODE_TRADE_DISABLED,
    TICK_FLAG_ASK as TICK_FLAG_ASK,
    TICK_FLAG_BID as TICK_FLAG_BID,
    TICK_FLAG_BUY as TICK_FLAG_BUY,
    TICK_FLAG_LAST as TICK_FLAG_LAST,
    TICK_FLAG_SELL as TICK_FLAG_SELL,
    TICK_FLAG_VOLUME as TICK_FLAG_VOLUME,
    CopyTicks as CopyTicks,
    DealEntry as DealEntry,
    FILLING_MODE_FOK as FILLING_MODE_FOK,
    FILLING_MODE_IOC as FILLING_MODE_IOC,
    FILLING_MODE_RETURN as FILLING_MODE_RETURN,
    FillingMode as FillingMode,
    OrderType as OrderType,
    OrderTypeTime as OrderTypeTime,
    TickFlag as TickFlag,
    Timeframe as Timeframe,
    TradeAction as TradeAction,
    TRADE_ACTION_CLOSE_BY as TRADE_ACTION_CLOSE_BY,
    TRADE_ACTION_DEAL as TRADE_ACTION_DEAL,
    TradeRetcode as TradeRetcode,
)

__version__: str

TimeframeArg: TypeAlias = str | int | Timeframe
OrderTypeArg: TypeAlias = str | int | OrderType
FillingModeArg: TypeAlias = str | int | FillingMode
OrderTypeTimeArg: TypeAlias = str | int | OrderTypeTime
TradeActionArg: TypeAlias = str | int | TradeAction

# ---------------------------------------------------------------------------
# Exceptions & retcode helpers
# ---------------------------------------------------------------------------

class Mt5Error(RuntimeError):
    retcode: int | None
    symbol: str | None
    ticket: int | None
    client_order_id: str | None
    status: int | None
    start: int | None
    end: int | None

class ExecutionUnknown(Mt5Error): ...
class RiskRejected(Mt5Error): ...
class PreflightRejected(Mt5Error): ...
class Transmission(Mt5Error): ...
class Rejected(Mt5Error): ...
class StreamError(Mt5Error): ...
class StreamLaggedError(StreamError): ...
class StreamGapError(StreamError): ...

@final
class RetcodeClass(IntEnum):
    Accepted = 0
    Filled = 1
    PartiallyFilled = 2
    DefinitivelyNotExecuted = 3
    Ambiguous = 4

def classify_retcode(retcode: int) -> RetcodeClass: ...
def mt5_retcode_description(retcode: int) -> str: ...
def last_error() -> tuple[int, str]: ...

# ---------------------------------------------------------------------------
# Core market & account data types
# ---------------------------------------------------------------------------

@final
class PyTerminalInfo:
    community_account: bool
    community_connection: bool
    connected: bool
    dlls_allowed: bool
    trade_allowed: bool
    tradeapi_disabled: bool
    email_enabled: bool
    ftp_enabled: bool
    notifications_enabled: bool
    mqid: bool
    build: int
    maxbars: int
    codepage: int
    ping_last: int
    community_balance: float
    retransmission: float
    company: str
    name: str
    language: str
    path: str
    data_path: str
    commondata_path: str
    server_time_convention: str
    server_utc_offset_seconds: int
    convert_to_utc: bool
    def __new__(
        cls,
        *,
        community_account: bool = False,
        community_connection: bool = False,
        connected: bool = False,
        dlls_allowed: bool = False,
        trade_allowed: bool = False,
        tradeapi_disabled: bool = False,
        email_enabled: bool = False,
        ftp_enabled: bool = False,
        notifications_enabled: bool = False,
        mqid: bool = False,
        build: int = 0,
        maxbars: int = 0,
        codepage: int = 0,
        ping_last: int = 0,
        community_balance: float = 0.0,
        retransmission: float = 0.0,
        company: str = "",
        name: str = "",
        language: str = "",
        path: str = "",
        data_path: str = "",
        commondata_path: str = "",
        server_time_convention: str = "",
        server_utc_offset_seconds: int = 0,
        convert_to_utc: bool = False,
    ) -> Self: ...
    def __repr__(self) -> str: ...

@final
class PyVersionInfo:
    build: int
    mql_build: int
    release_date: str
    def __new__(
        cls,
        *,
        build: int = 0,
        mql_build: int = 0,
        release_date: str = "",
    ) -> Self: ...
    def __repr__(self) -> str: ...

@final
class PyAccountInfo:
    login: int
    trade_mode: int
    leverage: float
    limit_orders: int
    margin_so_mode: int
    trade_allowed: bool
    trade_expert: bool
    margin_mode: int
    currency_digits: int
    fifo_close: bool
    balance: float
    credit: float
    profit: float
    equity: float
    margin: float
    margin_free: float
    free_margin: float
    margin_level: float
    margin_so_call: float
    margin_so_so: float
    margin_initial: float
    margin_maintenance: float
    assets: float
    liabilities: float
    commission_blocked: float
    name: str
    server: str
    currency: str
    company: str
    def __new__(
        cls,
        balance: float = 0.0,
        equity: float = 0.0,
        margin: float = 0.0,
        margin_free: float = 0.0,
        leverage: float = 0.0,
        currency: str = "",
        *,
        login: int = 0,
        trade_mode: int = 0,
        limit_orders: int = 0,
        margin_so_mode: int = 0,
        trade_allowed: bool = False,
        trade_expert: bool = False,
        margin_mode: int = 0,
        currency_digits: int = 0,
        fifo_close: bool = False,
        credit: float = 0.0,
        profit: float = 0.0,
        margin_level: float = 0.0,
        margin_so_call: float = 0.0,
        margin_so_so: float = 0.0,
        margin_initial: float = 0.0,
        margin_maintenance: float = 0.0,
        assets: float = 0.0,
        liabilities: float = 0.0,
        commission_blocked: float = 0.0,
        name: str = "",
        server: str = "",
        company: str = "",
    ) -> Self: ...

@final
class PySymbolInfo:
    custom: bool
    chart_mode: int
    select: bool
    visible: bool
    session_deals: int
    session_buy_orders: int
    session_sell_orders: int
    volume: int
    volumehigh: int
    volumelow: int
    time: int
    digits: int
    spread: int
    spread_float: bool
    ticks_bookdepth: int
    trade_calc_mode: int
    trade_mode: int
    start_time: int
    expiration_time: int
    trade_stops_level: int
    trade_freeze_level: int
    trade_exemode: int
    swap_mode: int
    swap_rollover3days: int
    margin_hedged_use_leg: bool
    expiration_mode: int
    filling_mode: int
    order_mode: int
    order_gtc_mode: int
    option_mode: int
    option_right: int
    bid: float
    bidhigh: float
    bidlow: float
    ask: float
    askhigh: float
    asklow: float
    last: float
    lasthigh: float
    lastlow: float
    volume_real: float
    volumehigh_real: float
    volumelow_real: float
    option_strike: float
    point: float
    trade_tick_value: float
    trade_tick_value_profit: float
    trade_tick_value_loss: float
    trade_tick_size: float
    trade_contract_size: float
    trade_accrued_interest: float
    trade_face_value: float
    trade_liquidity_rate: float
    volume_min: float
    volume_max: float
    volume_step: float
    volume_limit: float
    swap_long: float
    swap_short: float
    margin_initial: float
    margin_maintenance: float
    session_volume: float
    session_turnover: float
    session_interest: float
    session_buy_orders_volume: float
    session_sell_orders_volume: float
    session_open: float
    session_close: float
    session_aw: float
    session_price_settlement: float
    session_price_limit_min: float
    session_price_limit_max: float
    margin_hedged: float
    price_change: float
    price_volatility: float
    price_theoretical: float
    price_greeks_delta: float
    price_greeks_theta: float
    price_greeks_gamma: float
    price_greeks_vega: float
    price_greeks_rho: float
    price_greeks_omega: float
    price_sensitivity: float
    basis: float
    category: str
    currency_base: str
    currency_profit: str
    currency_margin: str
    bank: str
    description: str
    exchange: str
    formula: str
    isin: str
    name: str
    page: str
    path: str
    @property
    def symbol(self) -> str: ...
    @symbol.setter
    def symbol(self, value: str) -> None: ...
    @property
    def tick_value(self) -> float: ...
    @tick_value.setter
    def tick_value(self, value: float) -> None: ...
    @property
    def tick_size(self) -> float: ...
    @tick_size.setter
    def tick_size(self, value: float) -> None: ...
    @property
    def lot_step(self) -> float: ...
    @lot_step.setter
    def lot_step(self, value: float) -> None: ...
    @property
    def min_lot(self) -> float: ...
    @min_lot.setter
    def min_lot(self, value: float) -> None: ...
    @property
    def max_lot(self) -> float: ...
    @max_lot.setter
    def max_lot(self, value: float) -> None: ...
    def __init__(self) -> None: ...
    def round_lot(self, lot: float) -> float: ...
    def floor_lot(self, lot: float) -> float: ...
    def ceil_lot(self, lot: float) -> float: ...
    def is_valid_lot(self, lot: float) -> bool: ...
    def lot_digits(self) -> int: ...
    def point_value(self, volume: float) -> float: ...
    def calculate_lot_size(self, risk_percent: float, stop_distance: float, balance: float) -> float: ...
    def round_price(self, price: float) -> float: ...
    def price_multiplier(self) -> float: ...
    def __repr__(self) -> str: ...

@final
class PyTick:
    symbol: str
    time_msc: int
    time: int
    bid: float
    ask: float
    last: float
    volume: int
    flags: int
    volume_real: float
    event_seq: int
    def __init__(self) -> None: ...
    def spread(self) -> float: ...
    def mid(self) -> float: ...
    def as_namedtuple(self) -> Any: ...

@final
class PyBar:
    time: int
    open: float
    high: float
    low: float
    close: float
    volume: float
    def __new__(
        cls,
        time: int,
        open: float,
        high: float,
        low: float,
        close: float,
        volume: float,
    ) -> Self: ...
    def mid(self) -> float: ...
    def typical_price(self) -> float: ...
    def range(self) -> float: ...
    def is_bullish(self) -> bool: ...
    def as_namedtuple(self) -> Any: ...

@final
class Rate:
    time: int
    open: float
    high: float
    low: float
    close: float
    volume: int
    spread: int
    real_volume: int
    def __new__(
        cls,
        time: int,
        open: float,
        high: float,
        low: float,
        close: float,
        volume: int,
        spread: int = 0,
        real_volume: int = 0,
    ) -> Self: ...
    @property
    def tick_volume(self) -> int: ...
    def mid(self) -> float: ...
    def typical_price(self) -> float: ...
    def range(self) -> float: ...
    def is_bullish(self) -> bool: ...
    def as_namedtuple(self) -> Any: ...

@final
class CancelToken:
    def __init__(self) -> None: ...
    def cancel(self) -> None: ...
    def is_cancelled(self) -> bool: ...
    def reset(self) -> None: ...

@final
class HistoryResult:
    @property
    def rates(self) -> list[Rate]: ...
    @property
    def state(self) -> str: ...
    @property
    def missing_ranges(self) -> list[tuple[int, int]]: ...
    def is_complete(self) -> bool: ...
    def is_cancelled(self) -> bool: ...
    def is_terminal(self) -> bool: ...
    def to_numpy(self) -> Any: ...
    def to_columns(self) -> Any: ...
    def to_arrow(self) -> Any: ...
    def to_pandas(self) -> Any: ...
    def __len__(self) -> int: ...

@final
class PyPingResult:
    server_time_secs: int
    protocol: int
    monotonic_microseconds: int
    rtt_us: int
    def __new__(
        cls,
        server_time_secs: int,
        protocol: int,
        monotonic_microseconds: int,
        rtt_us: int,
    ) -> Self: ...

@final
class PyBridgeStats:
    uptime_secs: int
    requests_total: int
    tick_drops: int
    trade_drops: int
    book_drops: int
    bar_drops: int
    tick_queue_depth: int
    trade_queue_depth: int
    last_error: int
    protocol: int
    latency_p50_us: int
    latency_p95_us: int
    latency_p99_us: int
    def __init__(self) -> None: ...

@final
class PyTradeResult:
    retcode: int
    deal: int
    order: int
    position: int
    volume: float
    price: float
    bid: float
    ask: float
    comment: str
    request_id: int
    retcode_external: int
    def __new__(
        cls,
        retcode: int,
        deal: int,
        order: int,
        position: int,
        volume: float,
        price: float,
        bid: float,
        ask: float,
        comment: str,
        request_id: int,
        retcode_external: int,
    ) -> Self: ...
    def is_success(self) -> bool: ...
    def is_filled(self) -> bool: ...
    def is_placed(self) -> bool: ...
    def description(self) -> str: ...

@final
class PyOrderCheckResult:
    retcode: int
    balance: float
    equity: float
    profit: float
    margin: float
    margin_free: float
    margin_level: float
    comment: str
    def __new__(
        cls,
        retcode: int,
        balance: float,
        equity: float,
        profit: float,
        margin: float,
        margin_free: float,
        margin_level: float,
        comment: str,
    ) -> Self: ...
    def is_ok(self) -> bool: ...

@final
class KillSwitchState(IntEnum):
    Disabled = 0
    Enabled = 1
    Tripped = 2
    def is_blocking(self) -> bool: ...

@final
class KillSwitchStatus:
    state: KillSwitchState
    orders_blocked: int
    reason: str
    def __new__(
        cls,
        state: KillSwitchState,
        orders_blocked: int,
        reason: str,
    ) -> Self: ...
    def is_blocking(self) -> bool: ...

@final
class OrderBookLevel:
    book_type: int
    price: float
    volume: float
    volume_real: float
    def __new__(
        cls,
        book_type: int,
        price: float,
        volume: float,
        volume_real: float,
    ) -> Self: ...

@final
class PyEvent:
    event_type: int
    payload: bytes
    def __new__(cls, event_type: int, payload: bytes) -> Self: ...
    def decode(self) -> Any: ...

@final
class PyEventStream:
    def __aiter__(self) -> PyEventStream: ...
    async def __anext__(self) -> PyEvent: ...

@final
class PyPosition:
    ticket: int
    time: int
    position_type: str
    magic: int
    volume: float
    price_open: float
    stop_loss: float
    take_profit: float
    price_current: float
    profit: float
    swap: float
    symbol: str
    comment: str
    identifier: int
    reason: int
    time_msc: int
    time_update: int
    time_update_msc: int
    def __init__(self) -> None: ...

@final
class PyWorkingOrder:
    ticket: int
    time_setup: int
    time_setup_msc: int
    time_done: int
    time_done_msc: int
    time_expiration: int
    order_type: str
    type_time: int
    type_filling: int
    state: int
    magic: int
    position_id: int
    position_by_id: int
    reason: int
    volume_initial: float
    volume_current: float
    price_open: float
    stop_loss: float
    take_profit: float
    price_current: float
    price_stoplimit: float
    symbol: str
    comment: str
    external_id: str
    def __init__(self) -> None: ...

@final
class PyHistoryOrder:
    ticket: int
    time_setup: int
    time_setup_msc: int
    time_done: int
    time_done_msc: int
    time_expiration: int
    order_type: str
    type_time: int
    type_filling: int
    state: int
    magic: int
    position_id: int
    position_by_id: int
    reason: int
    volume_initial: float
    volume_current: float
    price_open: float
    stop_loss: float
    take_profit: float
    price_current: float
    price_stoplimit: float
    symbol: str
    comment: str
    external_id: str
    def __init__(self) -> None: ...

@final
class PyDeal:
    ticket: int
    order: int
    position_id: int
    time: int
    time_msc: int
    direction: str
    entry: str
    magic: int
    volume: float
    price: float
    commission: float
    swap: float
    profit: float
    fee: float
    reason: int
    symbol: str
    comment: str
    external_id: str
    def __init__(self) -> None: ...

@final
class PyCalendarEvent:
    id: int
    time: int
    country: str
    currency: str
    importance: int
    title: str
    actual: float | None
    forecast: float | None
    previous: float | None
    def __init__(self) -> None: ...
    def is_released(self) -> bool: ...

# ---------------------------------------------------------------------------
# Streaming types
# ---------------------------------------------------------------------------

@final
class TickEvent:
    symbol: str
    time_msc: int
    time: int
    bid: float
    ask: float
    last: float
    volume: int
    flags: int
    event_seq: int
    def __new__(
        cls,
        symbol: str = "",
        time_msc: int = 0,
        time: int = 0,
        bid: float = 0.0,
        ask: float = 0.0,
        last: float = 0.0,
        volume: int = 0,
        flags: int = 0,
        event_seq: int = 0,
    ) -> Self: ...
    @staticmethod
    def from_bytes(payload: bytes) -> TickEvent: ...
    def spread(self) -> float: ...
    def mid(self) -> float: ...
    def as_namedtuple(self) -> Any: ...

@final
class TradeEvent:
    deal: int
    order: int
    position: int
    time: int
    trans_type: int
    order_type: str
    price: float
    volume: float
    sl: float
    tp: float
    symbol: str
    comment: str
    deal_entry: int
    deal_type: int
    deal_magic: int
    deal_position_id: int
    deal_reason: int
    event_seq: int
    @staticmethod
    def from_bytes(payload: bytes) -> TradeEvent: ...

@final
class BookEvent:
    symbol: str
    time_msc: int
    is_buy: bool
    price: float
    volume: float
    event_seq: int
    def __new__(
        cls,
        symbol: str = "",
        time_msc: int = 0,
        is_buy: bool = False,
        price: float = 0.0,
        volume: float = 0.0,
        event_seq: int = 0,
    ) -> Self: ...
    @staticmethod
    def from_bytes(payload: bytes) -> BookEvent: ...

@final
class BookLevel:
    price: float
    volume: float
    def __new__(
        cls,
        price: float = 0.0,
        volume: float = 0.0,
    ) -> Self: ...

@final
class BookSnapshot:
    symbol: str
    time_msc: int
    bids: list[BookLevel]
    asks: list[BookLevel]
    def __new__(
        cls,
        symbol: str = "",
        time_msc: int = 0,
        bids: list[BookLevel] | None = None,
        asks: list[BookLevel] | None = None,
    ) -> Self: ...
    def imbalance(self, levels: int) -> float: ...
    def weighted_mid(self) -> float: ...

@final
class BookStream:
    def __new__(cls, symbol: str, throttle_ms: int = 100) -> Self: ...
    def on_event(self, event: BookEvent) -> None: ...
    def snapshot(self, time_msc: int) -> BookSnapshot: ...
    def maybe_emit(self, time_msc: int) -> BookSnapshot | None: ...
    def reset(self) -> None: ...
    @property
    def bid_levels(self) -> int: ...
    @property
    def ask_levels(self) -> int: ...

@final
class BarEvent:
    symbol: str
    timeframe: str
    timeframe_raw: int
    time: int
    open: float
    high: float
    low: float
    close: float
    volume: float
    spread: int
    event_seq: int
    @staticmethod
    def from_bytes(payload: bytes) -> BarEvent: ...
    @property
    def bar(self) -> PyBar: ...

@final
class StreamMode(IntEnum):
    Latest = 0
    Lossless = 1

@final
class BackpressurePolicy(IntEnum):
    DropLatest = 0
    Block = 1

@final
class StreamConfig:
    buffer_size: int
    poll_interval_ms: int
    backpressure: BackpressurePolicy
    def __new__(
        cls,
        buffer_size: int = 1024,
        poll_interval_ms: int = 50,
        backpressure: BackpressurePolicy = ...,
    ) -> Self: ...

@final
class SequenceTracker:
    def __init__(self) -> None: ...
    def observe(self, seq: int) -> tuple[int, int] | None: ...
    @property
    def gaps(self) -> int: ...
    @property
    def reordered(self) -> int: ...
    @property
    def last_seq(self) -> int | None: ...

@final
class TickSubscription:
    @property
    def symbol(self) -> str: ...
    @property
    def mode(self) -> StreamMode: ...
    @property
    def dropped_ticks(self) -> int: ...
    @property
    def gaps(self) -> int: ...
    @property
    def last_seq(self) -> int | None: ...
    def recv(self, timeout_ms: int | None = None) -> TickEvent | None: ...
    def recv_checked(self, timeout_ms: int | None = None) -> TickEvent | None: ...
    def try_recv(self) -> TickEvent | None: ...
    def resubscribe(self) -> TickSubscription: ...
    def __iter__(self) -> Iterator[TickEvent]: ...
    def __next__(self) -> TickEvent: ...

@final
class AsyncTickSubscription:
    @property
    def symbol(self) -> str: ...
    @property
    def mode(self) -> StreamMode: ...
    @property
    def dropped_ticks(self) -> int: ...
    @property
    def gaps(self) -> int: ...
    @property
    def last_seq(self) -> int | None: ...
    async def recv(self, timeout_ms: int | None = None) -> TickEvent | None: ...
    async def recv_checked(self, timeout_ms: int | None = None) -> TickEvent | None: ...
    def try_recv(self) -> TickEvent | None: ...
    def resubscribe(self) -> AsyncTickSubscription: ...
    def __aiter__(self) -> AsyncIterator[TickEvent]: ...
    async def __anext__(self) -> TickEvent: ...

@final
class BookSubscription:
    @property
    def symbol(self) -> str: ...
    @property
    def dropped(self) -> int: ...
    @property
    def gaps(self) -> int: ...
    @property
    def reordered(self) -> int: ...
    @property
    def last_seq(self) -> int | None: ...
    def recv(self, timeout_ms: int | None = None) -> BookEvent | None: ...
    def recv_checked(self, timeout_ms: int | None = None) -> BookEvent | None: ...
    def __iter__(self) -> Iterator[BookEvent]: ...
    def __next__(self) -> BookEvent: ...

@final
class AsyncBookSubscription:
    @property
    def symbol(self) -> str: ...
    @property
    def dropped(self) -> int: ...
    @property
    def gaps(self) -> int: ...
    @property
    def reordered(self) -> int: ...
    @property
    def last_seq(self) -> int | None: ...
    async def recv(self, timeout_ms: int | None = None) -> BookEvent | None: ...
    async def recv_checked(self, timeout_ms: int | None = None) -> BookEvent | None: ...
    def __aiter__(self) -> AsyncIterator[BookEvent]: ...
    async def __anext__(self) -> BookEvent: ...

@final
class TradeSubscription:
    @property
    def lagged(self) -> int: ...
    def recv_checked(self, timeout_ms: int | None = None) -> TradeEvent | None: ...
    def resubscribe(self) -> TradeSubscription: ...
    def __iter__(self) -> Iterator[TradeEvent]: ...
    def __next__(self) -> TradeEvent: ...

@final
class AsyncTradeSubscription:
    @property
    def lagged(self) -> int: ...
    async def recv_checked(self, timeout_ms: int | None = None) -> TradeEvent | None: ...
    def resubscribe(self) -> AsyncTradeSubscription: ...
    def __aiter__(self) -> AsyncIterator[TradeEvent]: ...
    async def __anext__(self) -> TradeEvent: ...

@final
class TickStream:
    def recv(self, timeout_ms: int | None = None) -> TickEvent | None: ...
    def __iter__(self) -> Iterator[TickEvent]: ...
    def __next__(self) -> TickEvent: ...

@final
class AsyncTickStream:
    async def recv(self, timeout_ms: int | None = None) -> TickEvent | None: ...
    def __aiter__(self) -> AsyncIterator[TickEvent]: ...
    async def __anext__(self) -> TickEvent: ...

@final
class BarStream:
    def recv(self, timeout_ms: int | None = None) -> PyBar | None: ...
    def __iter__(self) -> Iterator[PyBar]: ...
    def __next__(self) -> PyBar: ...

@final
class AsyncBarStream:
    async def recv(self, timeout_ms: int | None = None) -> PyBar | None: ...
    def __aiter__(self) -> AsyncIterator[PyBar]: ...
    async def __anext__(self) -> PyBar: ...

# ---------------------------------------------------------------------------
# Session lifecycle, disconnect notifications & supervised gateway
# ---------------------------------------------------------------------------

@final
class SessionConfig:
    initial_backoff_ms: int
    max_backoff_ms: int
    backoff_factor: float
    max_reconnect_attempts: int | None
    def __new__(
        cls,
        initial_backoff_ms: int = 100,
        max_backoff_ms: int = 10000,
        backoff_factor: float = 2.0,
        max_reconnect_attempts: int | None = None,
    ) -> Self: ...

@final
class SessionStateStream:
    @property
    def current(self) -> LifecycleState: ...
    def latest(self) -> LifecycleState: ...
    def recv(self, timeout_ms: int | None = None) -> LifecycleState | None: ...
    def try_recv(self) -> LifecycleState | None: ...
    def wait_ready(self, timeout_ms: int | None = 5000) -> None: ...
    def __iter__(self) -> Iterator[LifecycleState]: ...
    def __next__(self) -> LifecycleState: ...

@final
class AsyncSessionStateStream:
    @property
    def current(self) -> LifecycleState: ...
    def latest(self) -> LifecycleState: ...
    async def recv(self, timeout_ms: int | None = None) -> LifecycleState | None: ...
    def try_recv(self) -> LifecycleState | None: ...
    async def wait_ready(self, timeout_ms: int | None = 5000) -> None: ...
    def __aiter__(self) -> AsyncIterator[LifecycleState]: ...
    async def __anext__(self) -> LifecycleState: ...

@final
class DisconnectSubscription:
    def recv(self, timeout_ms: int | None = None) -> bool: ...
    def try_recv(self) -> bool: ...

@final
class AsyncDisconnectSubscription:
    async def recv(self, timeout_ms: int | None = None) -> bool: ...
    def try_recv(self) -> bool: ...

@final
class ConflatedTickSubscription:
    @property
    def symbol(self) -> str: ...
    def latest(self) -> PyTick | None: ...
    async def recv(self, timeout_ms: int | None = None) -> PyTick | None: ...
    def try_recv(self) -> PyTick | None: ...
    def __aiter__(self) -> AsyncIterator[PyTick]: ...
    async def __anext__(self) -> PyTick: ...

@final
class BookDeal:
    deal_ticket: int
    order_ticket: int
    position_ticket: int
    time: int
    entry: str
    direction: str
    volume: float
    price: float
    reason: str
    comment: str

@final
class BookPosition:
    position_ticket: int
    magic: int
    symbol: str
    direction: str
    volume: float
    initial_volume: float
    entry_price: float
    average_entry_price: float
    entry_time: int
    stop_loss: float
    take_profit: float
    state: str
    deals: list[BookDeal]
    exit_price: float | None
    exit_time: int | None
    exit_reason: str | None
    last_deal_ticket: int
    last_updated: int
    realized_profit: float

@final
class PositionBook:
    open_positions: list[BookPosition]
    closed_positions: list[BookPosition]
    has_unknown: bool
    def get(self, ticket: int) -> BookPosition | None: ...

@final
class ReconnectingClient:
    @classmethod
    def connect_with_secret(
        cls,
        secret: str,
        *,
        strategy_magic: int = ...,
        initial_backoff_ms: int = 100,
        max_backoff_ms: int = 10000,
        backoff_factor: float = 2.0,
        max_reconnect_attempts: int | None = None,
        config: SessionConfig | None = None,
    ) -> ReconnectingClient: ...
    @classmethod
    def connect(
        cls,
        login: int,
        password: str,
        server: str,
        *,
        strategy_magic: int = ...,
        initial_backoff_ms: int = 100,
        max_backoff_ms: int = 10000,
        backoff_factor: float = 2.0,
        max_reconnect_attempts: int | None = None,
        config: SessionConfig | None = None,
    ) -> ReconnectingClient: ...
    @classmethod
    def connect_with_pipe(
        cls,
        pipe_name: str,
        secret: str | None = None,
        login: int = 0,
        password: str = "",
        server: str = "",
        *,
        strategy_magic: int = ...,
        initial_backoff_ms: int = 100,
        max_backoff_ms: int = 10000,
        backoff_factor: float = 2.0,
        max_reconnect_attempts: int | None = None,
        config: SessionConfig | None = None,
    ) -> ReconnectingClient: ...
    @classmethod
    def connect_fake(
        cls,
        *,
        balance: float = 10000.0,
        equity: float = 10000.0,
        currency: str = "USD",
        reject_retcode: int | None = None,
        disconnect_on_order_send: bool = False,
        execute_before_disconnect: bool = False,
        order_delay_ms: int = 0,
        strategy_magic: int = ...,
        initial_backoff_ms: int = 100,
        max_backoff_ms: int = 10000,
        backoff_factor: float = 2.0,
        max_reconnect_attempts: int | None = None,
        config: SessionConfig | None = None,
    ) -> ReconnectingClient: ...
    @property
    def strategy_magic(self) -> int: ...
    def state(self) -> LifecycleState: ...
    def lifecycle_state(self) -> LifecycleState: ...
    def session_state(self) -> LifecycleState: ...
    def is_ready(self) -> bool: ...
    def is_session_ready(self) -> bool: ...
    def state_stream(self) -> AsyncSessionStateStream: ...
    def session_state_stream(self) -> AsyncSessionStateStream: ...
    async def wait_ready(self, timeout_ms: int | None = None) -> None: ...
    async def account_info(self) -> PyAccountInfo: ...
    async def terminal_info(self) -> PyTerminalInfo: ...
    async def version(self) -> PyVersionInfo: ...
    async def ping(self) -> None: ...
    async def positions(
        self, magic: int | None = None, symbol: str | None = None
    ) -> list[PyPosition]: ...
    async def pending_orders(
        self, magic: int | None = None, symbol: str | None = None
    ) -> list[PyWorkingOrder]: ...
    async def deals(
        self,
        from_: int,
        to: int,
        magic: int | None = None,
        symbol: str | None = None,
    ) -> list[PyDeal]: ...
    async def reconcile(self) -> ReconciliationReport: ...
    async def get_order(self, client_order_id: str) -> TrackedOrder | None: ...
    async def export_orders(self) -> list[TrackedOrder]: ...
    async def position_book(self) -> PositionBook: ...
    async def copy_rates(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> list[Rate]: ...
    async def submit_order(
        self,
        symbol: str,
        order_type: OrderTypeArg,
        volume: float,
        price: float = 0.0,
        sl: float = 0.0,
        tp: float = 0.0,
        comment: str = "",
        deviation: int | None = None,
        expiration: int | None = None,
        client_order_id: str | None = None,
        type_filling: FillingModeArg | None = None,
        stop_limit: float = 0.0,
        type_time: OrderTypeTimeArg | None = None,
        position: int | None = None,
        position_by: int | None = None,
        trade_action: TradeActionArg | None = None,
    ) -> TrackedOrder: ...
    async def close_position(
        self, ticket: int, magic: int = 0
    ) -> PyTradeResult: ...
    async def modify_order(
        self,
        ticket: int,
        magic: int,
        sl_mode: str,
        sl_price: float,
        tp_mode: str,
        tp_price: float,
        price_mode: str = "keep",
        price: float = 0.0,
        expiration_mode: str = "keep",
        expiration: float = 0.0,
        stoplimit_mode: str = "keep",
        stoplimit: float = 0.0,
    ) -> PyTradeResult: ...
    async def order_modify(
        self,
        ticket: int,
        sl_mode: str,
        sl_price: float,
        tp_mode: str,
        tp_price: float,
        price_mode: str = "keep",
        price: float = 0.0,
        expiration_mode: str = "keep",
        expiration: float = 0.0,
        stoplimit_mode: str = "keep",
        stoplimit: float = 0.0,
    ) -> PyTradeResult: ...
    def register_tick_subscription(self, symbol: str) -> None: ...
    def unregister_tick_subscription(self, symbol: str) -> None: ...
    def register_trade_subscription(self) -> None: ...
    def unregister_trade_subscription(self) -> None: ...
    def register_book_subscription(self, symbol: str) -> None: ...
    def unregister_book_subscription(self, symbol: str) -> None: ...
    def register_bars_subscription(
        self, symbol: str, timeframe: TimeframeArg
    ) -> None: ...
    def unregister_bars_subscription(
        self, symbol: str, timeframe: TimeframeArg
    ) -> None: ...
    def dispatch_tick(self, tick: PyTick) -> None: ...
    def subscribe_ticks(self, symbol: str) -> ConflatedTickSubscription: ...
    def subscribe_conflated_ticks(
        self, symbol: str
    ) -> ConflatedTickSubscription: ...
    async def shutdown(self) -> None: ...

# ---------------------------------------------------------------------------
# Client & TerminalHandle (sync + async)
# ---------------------------------------------------------------------------

class _SyncClientApi:
    def is_alive(self) -> bool: ...
    def pipe_name(self) -> str | None: ...
    def shutdown(self) -> None: ...
    def session_state(self) -> LifecycleState: ...
    def is_ready(self) -> bool: ...
    def is_session_ready(self) -> bool: ...
    def session_state_stream(self) -> SessionStateStream: ...
    def wait_ready(self, timeout_ms: int | None = 5000) -> None: ...
    def subscribe_disconnect(self) -> DisconnectSubscription: ...
    def account_info(self) -> PyAccountInfo: ...
    def terminal_info(self) -> PyTerminalInfo: ...
    def version(self) -> PyVersionInfo: ...
    def symbol_info(self, symbol: str) -> PySymbolInfo: ...
    def symbol_info_fresh(self, symbol: str) -> PySymbolInfo: ...
    def clear_symbol_cache(self) -> None: ...
    def set_symbol_cache_ttl(self, ttl_secs: float) -> None: ...
    def symbol_tick(self, symbol: str) -> PyTick: ...
    def copy_bars(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> list[PyBar]: ...
    def copy_rates(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> list[Rate]: ...
    def copy_rates_range(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> list[Rate]: ...
    def copy_rates_from(
        self, symbol: str, timeframe: TimeframeArg, date_from: int, count: int
    ) -> list[Rate]: ...
    def copy_rates_from_pos(
        self, symbol: str, timeframe: TimeframeArg, start_pos: int, count: int
    ) -> list[Rate]: ...
    def copy_rates_chunked(
        self,
        symbol: str,
        timeframe: TimeframeArg,
        start: int,
        end: int,
        chunk_bars: int = 2000,
    ) -> list[Rate]: ...
    def copy_ticks_from(
        self, symbol: str, date_from: int, count: int, flags: int = 3
    ) -> list[PyTick]: ...
    def copy_ticks_range(
        self, symbol: str, date_from: int, date_to: int, flags: int = 3
    ) -> list[PyTick]: ...
    def copy_bars_np(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> Any: ...
    def copy_rates_np(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> Any: ...
    def copy_rates_chunked_np(
        self,
        symbol: str,
        timeframe: TimeframeArg,
        start: int,
        end: int,
        chunk_bars: int = 2000,
    ) -> Any: ...
    def copy_rates_chunked_detailed(
        self,
        symbol: str,
        timeframe: TimeframeArg,
        start: int,
        end: int,
        chunk_bars: int = 2000,
    ) -> HistoryResult: ...
    def copy_rates_chunked_cancellable(
        self,
        symbol: str,
        timeframe: TimeframeArg,
        start: int,
        end: int,
        chunk_bars: int = 2000,
        cancel: CancelToken | None = None,
    ) -> HistoryResult: ...
    def ping(self) -> PyPingResult: ...
    def stats(self) -> PyBridgeStats: ...
    def order_send(
        self,
        symbol: str,
        order_type: OrderTypeArg,
        volume: float,
        price: float,
        sl: float = 0.0,
        tp: float = 0.0,
        comment: str = "",
        deviation: int | None = None,
        expiration: int | None = None,
        magic: int | None = None,
        client_order_id: str | None = None,
        type_filling: FillingModeArg | None = None,
        stop_limit: float = 0.0,
        type_time: OrderTypeTimeArg | None = None,
        position: int | None = None,
        position_by: int | None = None,
        trade_action: TradeActionArg | None = None,
    ) -> PyTradeResult: ...
    def order_send_batch(self, requests: list[dict[str, Any]]) -> list[PyTradeResult]: ...
    def order_close(
        self,
        ticket: int,
        volume: float | None = None,
        deviation: int | None = None,
        magic: int | None = None,
    ) -> PyTradeResult: ...
    def order_close_with_magic(self, ticket: int, magic: int) -> PyTradeResult: ...
    def order_cancel(self, ticket: int) -> PyTradeResult: ...
    def close_position(
        self,
        ticket: int,
        volume: float | None = None,
        deviation: int | None = None,
        magic: int | None = None,
    ) -> PyTradeResult: ...
    def close_position_with_magic(self, ticket: int, magic: int) -> PyTradeResult: ...
    def order_modify(
        self,
        ticket: int,
        sl_mode: str,
        sl: float,
        tp_mode: str,
        tp: float,
        price_mode: str = "keep",
        price: float = 0.0,
        expiration_mode: str = "keep",
        expiration: float = 0.0,
        stoplimit_mode: str = "keep",
        stoplimit: float = 0.0,
    ) -> PyTradeResult: ...
    def order_modify_with_magic(
        self,
        ticket: int,
        magic: int,
        sl_level: str = "keep",
        tp_level: str = "keep",
        price_level: str = "keep",
        expiration_level: str = "keep",
        stoplimit_level: str = "keep",
    ) -> PyTradeResult: ...
    def order_calc_margin(
        self,
        action: OrderTypeArg,
        symbol: str,
        volume: float,
        price: float,
    ) -> float: ...
    def order_calc_profit(
        self,
        action: OrderTypeArg,
        symbol: str,
        volume: float,
        open_price: float,
        close: float,
    ) -> float: ...
    def order_check(
        self,
        action: OrderTypeArg,
        symbol: str,
        volume: float,
        price: float,
    ) -> PyOrderCheckResult: ...
    def calculate_lot_size(
        self, symbol: str, risk_percent: float, stop_distance: float, balance: float
    ) -> float: ...
    def kill_switch_status(self) -> KillSwitchStatus: ...
    def kill_switch_set(self, state: KillSwitchState, reason: str) -> None: ...
    def book_get(self, symbol: str) -> list[OrderBookLevel]: ...
    def positions(
        self,
        magic: int | None = None,
        symbol: str | None = None,
        group: str | None = None,
        ticket: int | None = None,
    ) -> list[PyPosition]: ...
    def pending_orders(
        self,
        magic: int | None = None,
        symbol: str | None = None,
        group: str | None = None,
        ticket: int | None = None,
    ) -> list[PyWorkingOrder]: ...
    def deals(
        self,
        from_: int,
        to: int,
        magic: int | None = None,
        symbol: str | None = None,
        group: str | None = None,
        ticket: int | None = None,
        position: int | None = None,
    ) -> list[PyDeal]: ...
    def history_orders(
        self,
        from_: int,
        to: int,
        group: str | None = None,
        ticket: int | None = None,
        position: int | None = None,
    ) -> list[PyHistoryOrder]: ...
    def orders_total(self) -> int: ...
    def positions_total(self) -> int: ...
    def history_deals_total(self, from_: int, to: int) -> int: ...
    def history_orders_total(self, from_: int, to: int) -> int: ...
    def symbols_total(self) -> int: ...
    def symbols_page(self, page: int, page_size: int) -> list[PySymbolInfo]: ...
    def symbols(self, group: str | None = None) -> list[PySymbolInfo]: ...
    def symbols_get(self, group: str | None = None) -> list[PySymbolInfo]: ...
    def symbol_select(self, symbol: str, enable: bool) -> None: ...
    def calendar_events(self, from_: int, to: int) -> list[PyCalendarEvent]: ...
    def calendar_countries(self) -> list[str]: ...
    def subscribe_ticks(self, symbol: str) -> bool: ...
    def unsubscribe_ticks(self, symbol: str) -> None: ...
    def subscribe_trade(self) -> bool: ...
    def unsubscribe_trade(self) -> None: ...
    def subscribe_book(self, symbol: str) -> bool: ...
    def unsubscribe_book(self, symbol: str) -> None: ...
    def subscribe_bars(self, symbol: str, timeframe: TimeframeArg) -> bool: ...
    def unsubscribe_bars(self, symbol: str, timeframe: TimeframeArg) -> None: ...
    def tick_subscription(
        self, symbol: str, mode: StreamMode | str | None = None
    ) -> TickSubscription: ...
    def book_subscription(self, symbol: str) -> BookSubscription: ...
    def trade_subscription(self) -> TradeSubscription: ...
    def stream_ticks(
        self,
        symbol: str,
        poll_interval_ms: int = 50,
        buffer_size: int = 1024,
        backpressure: BackpressurePolicy | str | None = None,
    ) -> TickStream: ...
    def stream_bars(
        self,
        symbol: str,
        timeframe: TimeframeArg,
        poll_interval_ms: int = 1000,
        include_incomplete: bool = False,
    ) -> BarStream: ...
    def last_error(self) -> tuple[int, str]: ...

@final
class Client(_SyncClientApi):
    def __init__(self) -> None: ...
    @classmethod
    def connect_with_secret(cls, secret: str) -> Client: ...
    @classmethod
    def connect(cls, login: int, password: str, server: str) -> Client: ...
    @classmethod
    def connect_with_pipe(
        cls,
        pipe_name: str,
        secret: str | None = None,
        login: int = 0,
        password: str = "",
        server: str = "",
    ) -> Client: ...

class _AsyncClientApi:
    def is_alive(self) -> bool: ...
    def pipe_name(self) -> str | None: ...
    def clear_symbol_cache(self) -> None: ...
    def set_symbol_cache_ttl(self, ttl_secs: float) -> None: ...
    def last_error(self) -> tuple[int, str]: ...
    def session_state(self) -> LifecycleState: ...
    def is_ready(self) -> bool: ...
    def is_session_ready(self) -> bool: ...
    def session_state_stream(self) -> AsyncSessionStateStream: ...
    async def wait_ready(self, timeout_ms: int | None = 5000) -> None: ...
    def subscribe_disconnect(self) -> AsyncDisconnectSubscription: ...
    async def shutdown(self) -> None: ...
    async def account_info(self) -> PyAccountInfo: ...
    async def terminal_info(self) -> PyTerminalInfo: ...
    async def version(self) -> PyVersionInfo: ...
    async def symbol_info(self, symbol: str) -> PySymbolInfo: ...
    async def symbol_info_fresh(self, symbol: str) -> PySymbolInfo: ...
    async def symbol_tick(self, symbol: str) -> PyTick: ...
    async def copy_bars(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> list[PyBar]: ...
    async def copy_rates(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> list[Rate]: ...
    async def copy_rates_range(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> list[Rate]: ...
    async def copy_rates_from(
        self, symbol: str, timeframe: TimeframeArg, date_from: int, count: int
    ) -> list[Rate]: ...
    async def copy_rates_from_pos(
        self, symbol: str, timeframe: TimeframeArg, start_pos: int, count: int
    ) -> list[Rate]: ...
    async def copy_rates_chunked(
        self,
        symbol: str,
        timeframe: TimeframeArg,
        start: int,
        end: int,
        chunk_bars: int = 2000,
    ) -> list[Rate]: ...
    async def copy_ticks_from(
        self, symbol: str, date_from: int, count: int, flags: int = 3
    ) -> list[PyTick]: ...
    async def copy_ticks_range(
        self, symbol: str, date_from: int, date_to: int, flags: int = 3
    ) -> list[PyTick]: ...
    async def copy_bars_np(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> Any: ...
    async def copy_rates_np(
        self, symbol: str, timeframe: TimeframeArg, from_: int, to: int
    ) -> Any: ...
    async def copy_rates_chunked_np(
        self,
        symbol: str,
        timeframe: TimeframeArg,
        start: int,
        end: int,
        chunk_bars: int = 2000,
    ) -> Any: ...
    async def copy_rates_chunked_detailed(
        self,
        symbol: str,
        timeframe: TimeframeArg,
        start: int,
        end: int,
        chunk_bars: int = 2000,
    ) -> HistoryResult: ...
    async def copy_rates_chunked_cancellable(
        self,
        symbol: str,
        timeframe: TimeframeArg,
        start: int,
        end: int,
        chunk_bars: int = 2000,
        cancel: CancelToken | None = None,
    ) -> HistoryResult: ...
    async def ping(self) -> PyPingResult: ...
    async def stats(self) -> PyBridgeStats: ...
    async def order_send(
        self,
        symbol: str,
        order_type: OrderTypeArg,
        volume: float,
        price: float,
        sl: float = 0.0,
        tp: float = 0.0,
        comment: str = "",
        deviation: int | None = None,
        expiration: int | None = None,
        magic: int | None = None,
        client_order_id: str | None = None,
        type_filling: FillingModeArg | None = None,
        stop_limit: float = 0.0,
        type_time: OrderTypeTimeArg | None = None,
        position: int | None = None,
        position_by: int | None = None,
        trade_action: TradeActionArg | None = None,
    ) -> PyTradeResult: ...
    async def order_send_batch(self, requests: list[dict[str, Any]]) -> list[PyTradeResult]: ...
    async def order_close(
        self,
        ticket: int,
        volume: float | None = None,
        deviation: int | None = None,
        magic: int | None = None,
    ) -> PyTradeResult: ...
    async def order_close_with_magic(
        self, ticket: int, magic: int
    ) -> PyTradeResult: ...
    async def order_cancel(self, ticket: int) -> PyTradeResult: ...
    async def close_position(
        self,
        ticket: int,
        volume: float | None = None,
        deviation: int | None = None,
        magic: int | None = None,
    ) -> PyTradeResult: ...
    async def close_position_with_magic(
        self, ticket: int, magic: int
    ) -> PyTradeResult: ...
    async def order_modify(
        self,
        ticket: int,
        sl_mode: str,
        sl: float,
        tp_mode: str,
        tp: float,
        price_mode: str = "keep",
        price: float = 0.0,
        expiration_mode: str = "keep",
        expiration: float = 0.0,
        stoplimit_mode: str = "keep",
        stoplimit: float = 0.0,
    ) -> PyTradeResult: ...
    async def order_modify_with_magic(
        self,
        ticket: int,
        magic: int,
        sl_level: str = "keep",
        tp_level: str = "keep",
        price_level: str = "keep",
        expiration_level: str = "keep",
        stoplimit_level: str = "keep",
    ) -> PyTradeResult: ...
    async def order_calc_margin(
        self,
        action: OrderTypeArg,
        symbol: str,
        volume: float,
        price: float,
    ) -> float: ...
    async def order_calc_profit(
        self,
        action: OrderTypeArg,
        symbol: str,
        volume: float,
        open_price: float,
        close: float,
    ) -> float: ...
    async def order_check(
        self,
        action: OrderTypeArg,
        symbol: str,
        volume: float,
        price: float,
    ) -> PyOrderCheckResult: ...
    async def calculate_lot_size(
        self, symbol: str, risk_percent: float, stop_distance: float, balance: float
    ) -> float: ...
    async def kill_switch_status(self) -> KillSwitchStatus: ...
    async def kill_switch_set(self, state: KillSwitchState, reason: str) -> None: ...
    async def book_get(self, symbol: str) -> list[OrderBookLevel]: ...
    async def positions(
        self,
        magic: int | None = None,
        symbol: str | None = None,
        group: str | None = None,
        ticket: int | None = None,
    ) -> list[PyPosition]: ...
    async def pending_orders(
        self,
        magic: int | None = None,
        symbol: str | None = None,
        group: str | None = None,
        ticket: int | None = None,
    ) -> list[PyWorkingOrder]: ...
    async def deals(
        self,
        from_: int,
        to: int,
        magic: int | None = None,
        symbol: str | None = None,
        group: str | None = None,
        ticket: int | None = None,
        position: int | None = None,
    ) -> list[PyDeal]: ...
    async def history_orders(
        self,
        from_: int,
        to: int,
        group: str | None = None,
        ticket: int | None = None,
        position: int | None = None,
    ) -> list[PyHistoryOrder]: ...
    async def orders_total(self) -> int: ...
    async def positions_total(self) -> int: ...
    async def history_deals_total(self, from_: int, to: int) -> int: ...
    async def history_orders_total(self, from_: int, to: int) -> int: ...
    async def symbols_total(self) -> int: ...
    async def symbols_page(self, page: int, page_size: int) -> list[PySymbolInfo]: ...
    async def symbols(self, group: str | None = None) -> list[PySymbolInfo]: ...
    async def symbols_get(self, group: str | None = None) -> list[PySymbolInfo]: ...
    async def symbol_select(self, symbol: str, enable: bool) -> None: ...
    async def calendar_events(self, from_: int, to: int) -> list[PyCalendarEvent]: ...
    async def calendar_countries(self) -> list[str]: ...
    async def subscribe_ticks(self, symbol: str) -> bool: ...
    async def unsubscribe_ticks(self, symbol: str) -> None: ...
    async def subscribe_trade(self) -> bool: ...
    async def unsubscribe_trade(self) -> None: ...
    async def subscribe_book(self, symbol: str) -> bool: ...
    async def unsubscribe_book(self, symbol: str) -> None: ...
    async def subscribe_bars(self, symbol: str, timeframe: TimeframeArg) -> bool: ...
    async def unsubscribe_bars(self, symbol: str, timeframe: TimeframeArg) -> None: ...
    async def tick_subscription(
        self, symbol: str, mode: StreamMode | str | None = None
    ) -> AsyncTickSubscription: ...
    async def book_subscription(self, symbol: str) -> AsyncBookSubscription: ...
    async def trade_subscription(self) -> AsyncTradeSubscription: ...
    def stream_ticks(
        self,
        symbol: str,
        poll_interval_ms: int = 50,
        buffer_size: int = 1024,
        backpressure: BackpressurePolicy | str | None = None,
    ) -> AsyncTickStream: ...
    def stream_bars(
        self,
        symbol: str,
        timeframe: TimeframeArg,
        poll_interval_ms: int = 1000,
        include_incomplete: bool = False,
    ) -> AsyncBarStream: ...
    def events(self) -> PyEventStream: ...
    def register_event_callback(self, callback: Callable[..., Any]) -> int: ...
    async def poll_event(self, timeout_ms: int) -> PyEvent | None: ...
    async def events_dropped_total(self) -> int: ...
    async def get_orphan_count(self) -> int: ...

@final
class AsyncClient(_AsyncClientApi):
    def __init__(self) -> None: ...
    @classmethod
    def connect_with_secret(cls, secret: str) -> AsyncClient: ...
    @classmethod
    def connect(cls, login: int, password: str, server: str) -> AsyncClient: ...
    @classmethod
    def connect_with_pipe(
        cls,
        pipe_name: str,
        secret: str | None = None,
        login: int = 0,
        password: str = "",
        server: str = "",
    ) -> AsyncClient: ...

@final
class TerminalConfig:
    def __new__(
        cls,
        id: str,
        pipe_name: str = "mt5bridge",
        secret: str | None = None,
        login: int = 0,
        password: str = "",
        server: str = "",
    ) -> Self: ...
    @property
    def id(self) -> str: ...
    @property
    def pipe_name(self) -> str: ...
    @property
    def login(self) -> int: ...
    @property
    def server(self) -> str: ...

@final
class TerminalStatus:
    id: str
    pipe_name: str
    alive: bool
    connected_at_unix: int

@final
class TerminalHandle(_SyncClientApi):
    @property
    def id(self) -> str: ...
    @property
    def pipe_name(self) -> str: ...  # type: ignore[override]
    @property
    def connected_at_unix(self) -> int: ...
    def is_alive(self) -> bool: ...
    def status(self) -> TerminalStatus: ...
    def client(self) -> Client: ...
    def __dir__(self) -> list[str]: ...

@final
class AsyncTerminalHandle(_AsyncClientApi):
    @property
    def id(self) -> str: ...
    @property
    def pipe_name(self) -> str: ...  # type: ignore[override]
    @property
    def connected_at_unix(self) -> int: ...
    def is_alive(self) -> bool: ...
    def status(self) -> TerminalStatus: ...
    def client(self) -> AsyncClient: ...
    def __dir__(self) -> list[str]: ...

@final
class Mt5Manager:
    def __init__(self) -> None: ...
    def connect(
        self,
        id: str,
        pipe_name: str = "mt5bridge",
        secret: str | None = None,
        login: int = 0,
        password: str = "",
        server: str = "",
    ) -> TerminalHandle: ...
    def connect_config(self, config: TerminalConfig) -> TerminalHandle: ...
    def connect_with_config(self, config: TerminalConfig) -> TerminalHandle: ...
    def get(self, id: str) -> TerminalHandle | None: ...
    def list(self) -> List[str]: ...
    def statuses(self) -> List[TerminalStatus]: ...
    def __len__(self) -> int: ...
    def is_empty(self) -> bool: ...
    def disconnect(self, id: str) -> bool: ...
    def disconnect_all(self) -> int: ...
    async def connect_async(
        self,
        id: str,
        pipe_name: str = "mt5bridge",
        secret: str | None = None,
        login: int = 0,
        password: str = "",
        server: str = "",
    ) -> AsyncTerminalHandle: ...
    async def connect_config_async(
        self, config: TerminalConfig
    ) -> AsyncTerminalHandle: ...
    async def connect_with_config_async(
        self, config: TerminalConfig
    ) -> AsyncTerminalHandle: ...
    def get_async(self, id: str) -> AsyncTerminalHandle | None: ...
    async def disconnect_async(self, id: str) -> bool: ...
    async def disconnect_all_async(self) -> int: ...

# ---------------------------------------------------------------------------
# Order manager & safety types
# ---------------------------------------------------------------------------

@final
class UnknownBlockScope(IntEnum):
    Strategy = 0
    Symbol = 1
    Disabled = 2

@final
class LifecycleState(IntEnum):
    Starting = 0
    Connecting = 1
    Authenticating = 2
    Syncing = 3
    Reconciling = 4
    Ready = 5
    Degraded = 6
    Stopped = 7

@final
class OrderState(IntEnum):
    Created = 0
    Submitting = 1
    Accepted = 2
    PartiallyFilled = 3
    Filled = 4
    Cancelled = 5
    Rejected = 6
    Unknown = 7
    Reconciled = 8
    Mismatched = 9
    PartiallyClosed = 10
    Closed = 11

@final
class SafetyPolicy:
    min_absent_observations: int
    min_absent_secs: int
    require_deal_history: bool
    unknown_block_scope: UnknownBlockScope
    require_stop_loss: bool
    idempotency_retention_seconds: int
    max_tracked_orders: int
    def __new__(
        cls,
        min_absent_observations: int = 3,
        min_absent_secs: int = 30,
        require_deal_history: bool = True,
        unknown_block_scope: UnknownBlockScope = ...,
        require_stop_loss: bool = True,
        idempotency_retention_seconds: int = 86400,
        max_tracked_orders: int = 512,
    ) -> Self: ...

@final
class RetryPolicy:
    max_attempts: int
    initial_ms: int
    max_ms: int
    jitter: float
    def __new__(
        cls,
        max_attempts: int = 3,
        initial_ms: int = 100,
        max_ms: int = 5000,
        jitter: float = 0.2,
    ) -> Self: ...
    def should_retry(self, err: BaseException) -> bool: ...
    def backoff_delay_ms(self, retry_no: int) -> int: ...
    def __repr__(self) -> str: ...

@final
class TrackedOrder:
    client_order_id: str
    wire_id: str
    symbol: str
    order_type: str
    requested_volume: float
    requested_price: float
    requested_stop_loss: float
    requested_take_profit: float
    filled_volume: float
    remaining_volume: float
    average_price: float
    order_ticket: int
    deal_ticket: int
    deal_tickets: list[int]
    position_ticket: int
    state: OrderState
    magic: int
    created_at: int
    updated_at: int
    error_message: str | None
    absent_observations: int
    first_absent_at: int | None
    canonical_fingerprint: str
    closed_volume: float

@final
class ReconciliationReport:
    positions: list[PyPosition]
    pending_orders: list[PyWorkingOrder]
    reconciled_orders: list[TrackedOrder]
    absent_orders: list[TrackedOrder]
    foreign_positions: list[PyPosition]
    timestamp: int
    unresolved_orders: list[TrackedOrder]
    mismatched_orders: list[TrackedOrder]
    deal_history_available: bool
    def is_clean(self) -> bool: ...
    def is_settled(self) -> bool: ...

@final
class OrderManager:
    def __new__(
        cls, strategy_magic: int, policy: SafetyPolicy | None = None
    ) -> Self: ...
    @property
    def strategy_magic(self) -> int: ...
    def lifecycle(self) -> LifecycleState: ...
    def set_lifecycle(self, state: LifecycleState) -> None: ...
    @staticmethod
    def generate_client_order_id() -> str: ...
    def submit_order(
        self,
        client: Client,
        symbol: str,
        order_type: OrderTypeArg,
        volume: float,
        price: float = 0.0,
        sl: float = 0.0,
        tp: float = 0.0,
        comment: str = "",
        deviation: int | None = None,
        expiration: int | None = None,
        client_order_id: str | None = None,
        type_filling: FillingModeArg | None = None,
        stop_limit: float = 0.0,
        type_time: OrderTypeTimeArg | None = None,
        position: int | None = None,
        position_by: int | None = None,
        trade_action: TradeActionArg | None = None,
    ) -> TrackedOrder: ...
    def retry_order(
        self,
        client: Client,
        previous_client_order_id: str,
        symbol: str,
        order_type: OrderTypeArg,
        volume: float,
        price: float = 0.0,
        sl: float = 0.0,
        tp: float = 0.0,
        comment: str = "",
        deviation: int | None = None,
        expiration: int | None = None,
        client_order_id: str | None = None,
        type_filling: FillingModeArg | None = None,
        stop_limit: float = 0.0,
        type_time: OrderTypeTimeArg | None = None,
        position: int | None = None,
        position_by: int | None = None,
        trade_action: TradeActionArg | None = None,
    ) -> TrackedOrder: ...
    def reconcile(self, client: Client) -> ReconciliationReport: ...
    def reconcile_until_settled(
        self, client: Client, interval_ms: int = 500, timeout_ms: int = 30000
    ) -> ReconciliationReport: ...
    def close_position(self, client: Client, ticket: int) -> PyTradeResult: ...
    def modify_order(
        self,
        client: Client,
        ticket: int,
        sl_mode: str = "keep",
        sl_price: float = 0.0,
        tp_mode: str = "keep",
        tp_price: float = 0.0,
        price_mode: str = "keep",
        price: float = 0.0,
        expiration_mode: str = "keep",
        expiration: float = 0.0,
        stoplimit_mode: str = "keep",
        stoplimit: float = 0.0,
    ) -> PyTradeResult: ...
    def acknowledge_mismatch(self, client_order_id: str) -> TrackedOrder: ...
    def get_order(self, client_order_id: str) -> TrackedOrder | None: ...
    def export_orders(self) -> list[TrackedOrder]: ...
    def prune_settled_orders(self, max_age_seconds: int) -> int: ...

def wire_id(client_order_id: str) -> str: ...
def parse_wire_id(comment: str) -> str | None: ...
def comment_matches_client_order_id(comment: str, client_order_id: str) -> bool: ...

@final
class WalVerifyReport:
    valid: bool
    valid_end: int
    file_len: int
    discarded_bytes: int
    entries_count: int
    def __repr__(self) -> str: ...

@final
class WalConfig:
    def __init__(self) -> None: ...
    @property
    def max_wal_entries(self) -> int: ...
    @max_wal_entries.setter
    def max_wal_entries(self, value: int) -> None: ...
    @property
    def max_wal_bytes(self) -> int: ...
    @max_wal_bytes.setter
    def max_wal_bytes(self, value: int) -> None: ...
    @property
    def sync_intent(self) -> bool: ...
    @sync_intent.setter
    def sync_intent(self, value: bool) -> None: ...
    @property
    def migrate_legacy_json(self) -> bool: ...
    @migrate_legacy_json.setter
    def migrate_legacy_json(self, value: bool) -> None: ...
    def with_max_entries(self, max: int) -> WalConfig: ...
    def with_max_bytes(self, bytes: int) -> WalConfig: ...
    def with_sync_intent(self, sync: bool) -> WalConfig: ...
    def with_migrate_legacy_json(self, migrate: bool) -> WalConfig: ...
    def __repr__(self) -> str: ...

@final
class WalOrderStore:
    def __new__(cls, path: str, config: WalConfig | None = None) -> Self: ...
    def path(self) -> str: ...
    def save(self, orders: list[TrackedOrder]) -> None: ...
    def load(self) -> list[TrackedOrder]: ...
    def record_intent(self, order: TrackedOrder) -> None: ...
    def record_update(self, order: TrackedOrder) -> None: ...
    def prune(self, keep_client_order_ids: list[str]) -> None: ...
    def flush(self) -> None: ...
    def verify(self) -> WalVerifyReport: ...
    def __repr__(self) -> str: ...

@final
class FillModel:
    Immediate: FillModel
    NextTick: FillModel
    BarClose: FillModel
    def __repr__(self) -> str: ...

@final
class DryRunConfig:
    fill_model: FillModel
    initial_balance: float
    slippage_bps: float
    default_fill_price: float
    def __new__(
        cls,
        fill_model: FillModel = ...,
        initial_balance: float = 10_000.0,
        slippage_bps: float = 0.0,
        default_fill_price: float = 1.0,
    ) -> Self: ...
    def __repr__(self) -> str: ...

@final
class DryRunBackend:
    def __new__(cls, config: DryRunConfig | None = None) -> Self: ...
    def tick(self, symbol: str, bid: float, ask: float) -> None: ...
    def bar(self, symbol: str, close: float) -> None: ...
    def price(self, symbol: str) -> tuple[float, float] | None: ...
    def account(self) -> PyAccountInfo: ...
    def positions(self) -> tuple[PyPosition, ...]: ...
    def pending_orders(self) -> tuple[PyWorkingOrder, ...]: ...
    def deals(self) -> tuple[PyDeal, ...]: ...
    def order_send(
        self,
        symbol: str,
        order_type: OrderTypeArg,
        volume: float,
        price: float = 0.0,
        sl: float = 0.0,
        tp: float = 0.0,
        comment: str = "",
        magic: int | None = None,
        client_order_id: str | None = None,
        type_filling: FillingModeArg | None = None,
        stop_limit: float = 0.0,
        type_time: OrderTypeTimeArg | None = None,
        position: int | None = None,
        position_by: int | None = None,
        trade_action: TradeActionArg | None = None,
    ) -> PyTradeResult: ...
    def order_close_with_magic(self, ticket: int, magic: int) -> PyTradeResult: ...
    def order_modify_with_magic(
        self,
        ticket: int,
        magic: int,
        sl_mode: str = "keep",
        sl_price: float = 0.0,
        tp_mode: str = "keep",
        tp_price: float = 0.0,
        price_mode: str = "keep",
        price: float = 0.0,
        expiration_mode: str = "keep",
        expiration: float = 0.0,
        stoplimit_mode: str = "keep",
        stoplimit: float = 0.0,
    ) -> PyTradeResult: ...
    def __repr__(self) -> str: ...

@final
class ReplayOrder:
    client_order_id: str
    symbol: str
    order_type: str
    volume: float
    price: float
    stop_loss: float
    take_profit: float
    filled: bool
    fill_price: float
    fill_time: int
    def __new__(
        cls,
        client_order_id: str = "",
        symbol: str = "",
        order_type: str = "buy",
        volume: float = 0.0,
        price: float = 0.0,
        stop_loss: float = 0.0,
        take_profit: float = 0.0,
        filled: bool = False,
        fill_price: float = 0.0,
        fill_time: int = 0,
    ) -> Self: ...
    def __repr__(self) -> str: ...

@final
class ReplayInput:
    def __new__(cls, orders: list[ReplayOrder] | None = None) -> Self: ...
    def add(self, order: ReplayOrder) -> None: ...
    def len(self) -> int: ...
    def is_empty(self) -> bool: ...
    def __repr__(self) -> str: ...

@final
class ReplayBackend:
    def __new__(cls, input: ReplayInput) -> Self: ...
    def next(self) -> ReplayOrder | None: ...
    def remaining(self) -> int: ...
    def is_finished(self) -> bool: ...
    def account(self) -> PyAccountInfo: ...
    def positions(self) -> tuple[PyPosition, ...]: ...
    def pending_orders(self) -> tuple[PyWorkingOrder, ...]: ...
    def deals(self) -> tuple[PyDeal, ...]: ...
    def order_send(
        self,
        symbol: str,
        order_type: OrderTypeArg,
        volume: float,
        price: float = 0.0,
        sl: float = 0.0,
        tp: float = 0.0,
        comment: str = "",
        magic: int | None = None,
        client_order_id: str | None = None,
        type_filling: FillingModeArg | None = None,
        stop_limit: float = 0.0,
        type_time: OrderTypeTimeArg | None = None,
        position: int | None = None,
        position_by: int | None = None,
        trade_action: TradeActionArg | None = None,
    ) -> PyTradeResult: ...
    def order_close_with_magic(self, ticket: int, magic: int) -> PyTradeResult: ...
    def order_modify_with_magic(
        self,
        ticket: int,
        magic: int,
        sl_mode: str = "keep",
        sl_price: float = 0.0,
        tp_mode: str = "keep",
        tp_price: float = 0.0,
        price_mode: str = "keep",
        price: float = 0.0,
        expiration_mode: str = "keep",
        expiration: float = 0.0,
        stoplimit_mode: str = "keep",
        stoplimit: float = 0.0,
    ) -> PyTradeResult: ...
    def __repr__(self) -> str: ...

def migrate_json_to_wal(json_path: str, wal_path: str) -> int: ...
def wal_to_json(wal_path: str, json_path: str) -> int: ...

def rates_to_arrow(rates: list[Rate]) -> Any: ...
def ticks_to_arrow(ticks: list[PyTick]) -> Any: ...
