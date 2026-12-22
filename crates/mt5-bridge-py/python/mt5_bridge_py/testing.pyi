"""Type stubs for `mt5_bridge_py.testing`."""

from . import AsyncClient, Client, ReconnectingClient, SessionConfig

__all__ = [
    "connect_fake",
    "connect_fake_async",
    "connect_fake_reconnecting",
]

def connect_fake(
    balance: float = 10000.0,
    equity: float = 10000.0,
    currency: str = "USD",
    reject_retcode: int | None = None,
    disconnect_on_order_send: bool = False,
    execute_before_disconnect: bool = False,
    order_delay_ms: int = 0,
) -> Client: ...
def connect_fake_async(
    balance: float = 10000.0,
    equity: float = 10000.0,
    currency: str = "USD",
    reject_retcode: int | None = None,
    disconnect_on_order_send: bool = False,
    execute_before_disconnect: bool = False,
    order_delay_ms: int = 0,
) -> AsyncClient: ...
def connect_fake_reconnecting(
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
