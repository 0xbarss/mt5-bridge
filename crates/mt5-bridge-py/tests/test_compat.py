"""Compatibility layer tests for mt5-bridge-py `compat` module.

Covers namedtuple returns, parameter handling, order_check validation,
kill_switch_set defaults, subscription results, and shutdown error propagation.
"""

import pytest

import mt5_bridge_py as mb
from mt5_bridge_py import compat


def _fake_client():
    return mb.testing.connect_fake()


def _reset_compat():
    """Ensure compat module state is clean for each test."""
    try:
        compat.shutdown()
    except Exception:
        pass


def test_compat_initialize_async_exported():
    """initialize_async is accessible as a module attribute."""
    assert callable(compat.initialize_async)


def test_compat_orders_get_namedtuple():
    """orders_get returns a list of Order namedtuples with documented fields."""
    _reset_compat()
    client = _fake_client()
    try:
        compat.initialize(client=client)
        orders = compat.orders_get()
        assert isinstance(orders, list)
        if orders:
            o = orders[0]
            assert hasattr(o, "ticket")
            assert hasattr(o, "type")
            assert hasattr(o, "volume_initial")
            assert hasattr(o, "sl")
            assert hasattr(o, "tp")
            assert hasattr(o, "symbol")
            assert hasattr(o, "comment")
    finally:
        client.shutdown()
        _reset_compat()


def test_compat_history_deals_get_namedtuple():
    """history_deals_get returns a list of Deal namedtuples with documented fields."""
    _reset_compat()
    client = _fake_client()
    try:
        compat.initialize(client=client)
        deals = compat.history_deals_get(0, 1000)
        assert isinstance(deals, list)
        if deals:
            d = deals[0]
            assert hasattr(d, "ticket")
            assert hasattr(d, "order")
            assert hasattr(d, "type")
            assert hasattr(d, "entry")
            assert hasattr(d, "volume")
            assert hasattr(d, "price")
            assert hasattr(d, "profit")
            assert hasattr(d, "symbol")
    finally:
        client.shutdown()
        _reset_compat()


def test_compat_history_orders_get_namedtuple():
    """history_orders_get returns a list of HistoryOrder namedtuples."""
    _reset_compat()
    client = _fake_client()
    try:
        compat.initialize(client=client)
        orders = compat.history_orders_get(0, 1000)
        assert isinstance(orders, list)
        if orders:
            o = orders[0]
            assert hasattr(o, "ticket")
            assert hasattr(o, "type")
            assert hasattr(o, "state")
            assert hasattr(o, "symbol")
    finally:
        client.shutdown()
        _reset_compat()


def test_compat_copy_ticks_namedtuple():
    """copy_ticks_from and copy_ticks_range return Tick namedtuples."""
    _reset_compat()
    client = _fake_client()
    try:
        compat.initialize(client=client)
        ticks = compat.copy_ticks_from("EURUSD", 0, 5)
        assert isinstance(ticks, list)
        if ticks:
            t = ticks[0]
            assert hasattr(t, "symbol")
            assert hasattr(t, "bid")
            assert hasattr(t, "ask")
            assert hasattr(t, "time_msc")
            assert hasattr(t, "volume")
        ticks = compat.copy_ticks_range("EURUSD", 0, 1000)
        assert isinstance(ticks, list)
    finally:
        client.shutdown()
        _reset_compat()


def test_compat_order_check_non_market_raises():
    """order_check raises ValueError for non-market order types."""
    _reset_compat()
    client = _fake_client()
    try:
        compat.initialize(client=client)
        with pytest.raises(ValueError, match="market order type"):
            compat.order_check({
                "action": compat.TRADE_ACTION_PENDING,
                "type": mb.ORDER_TYPE_BUY_LIMIT,
                "symbol": "EURUSD",
                "volume": 0.1,
                "price": 1.0850,
            })
    finally:
        client.shutdown()
        _reset_compat()


def test_compat_order_check_buy_and_sell():
    """order_check accepts buy and sell market types."""
    _reset_compat()
    client = _fake_client()
    try:
        compat.initialize(client=client)
        result = compat.order_check({
            "action": compat.TRADE_ACTION_DEAL,
            "type": mb.ORDER_TYPE_BUY,
            "symbol": "EURUSD",
            "volume": 0.1,
            "price": 1.0850,
        })
        assert result is not None
        result = compat.order_check({
            "action": compat.TRADE_ACTION_DEAL,
            "type": mb.ORDER_TYPE_SELL,
            "symbol": "EURUSD",
            "volume": 0.1,
            "price": 1.0850,
        })
        assert result is not None
    finally:
        client.shutdown()
        _reset_compat()


def test_compat_subscribe_returns_bool():
    """subscribe_ticks and subscribe_trade return a bool result."""
    client = _fake_client()
    try:
        assert client.subscribe_ticks("EURUSD") is True
        assert client.subscribe_trade() is True
    finally:
        client.shutdown()


def test_compat_kill_switch_set_default_reason():
    """kill_switch_set accepts state with reason defaulting to empty string."""
    client = _fake_client()
    try:
        # reason is optional; calling with only state should work
        client.kill_switch_set(mb.KillSwitchState.Disabled)
        client.kill_switch_set(mb.KillSwitchState.Enabled, reason="test reason")
    finally:
        client.shutdown()


def test_compat_shutdown_is_safe():
    """shutdown is safe to call without prior initialization."""
    _reset_compat()
    # Should not raise when nothing is initialized.
    compat.shutdown()


def test_compat_trade_action_close_by_value():
    """TRADE_ACTION_CLOSE_BY equals the official MT5 value (6)."""
    assert mb.TRADE_ACTION_CLOSE_BY == 6
    assert compat.TRADE_ACTION_CLOSE_BY == 6
    assert mb.constants.TRADE_ACTION_CLOSE_BY == 6


def test_replay_unknown_order_type_rejected():
    """ReplayOrder rejects unknown order type strings at construction time."""
    with pytest.raises(ValueError, match="unknown replay order type"):
        mb.ReplayOrder(
            client_order_id="rep-bad",
            symbol="EURUSD",
            order_type="not_a_real_type",
            volume=0.1,
            price=1.0850,
        )

    # Setting an unknown order type after construction is also rejected.
    order = mb.ReplayOrder(
        client_order_id="rep-good",
        symbol="EURUSD",
        order_type="buy",
        volume=0.1,
        price=1.0850,
    )
    with pytest.raises(ValueError, match="unknown replay order type"):
        order.order_type = "not_a_real_type"

    # Valid order types are accepted.
    for ot in (
        "buy",
        "sell",
        "buy_limit",
        "sell_limit",
        "buy_stop",
        "sell_stop",
        "buy_stop_limit",
        "sell_stop_limit",
    ):
        mb.ReplayOrder(
            client_order_id="rep-ok",
            symbol="EURUSD",
            order_type=ot,
            volume=0.1,
            price=1.0850,
        )
