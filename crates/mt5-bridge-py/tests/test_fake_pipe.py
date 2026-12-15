"""End-to-end Python tests backed by the deterministic in-memory FakeEaServer."""

import mt5_bridge_py as mb
from mt5_bridge_py import testing


def test_fake_pipe_account_market_and_ping():
    client = testing.connect_fake(balance=25_000.0, equity=24_500.0, currency="EUR")
    assert client.is_alive()

    acct = client.account_info()
    assert acct.balance == 25_000.0
    assert acct.equity == 24_500.0
    assert acct.currency == "EUR"

    ping = client.ping()
    assert ping.protocol >= 1

    tick = client.symbol_tick("EURUSD")
    assert tick.bid < tick.ask

    info = client.symbol_info("EURUSD")
    assert info.digits == 5

    bars = client.copy_bars("EURUSD", "M1", 1_700_000_000, 1_700_000_600)
    assert len(bars) >= 1

    assert client.symbols_total() == 2
    syms = client.symbols_page(0, 10)
    assert [s.symbol for s in syms] == ["EURUSD"]

    client.shutdown()


def test_fake_pipe_rejected_order_raises_typed_error_with_retcode():
    client = testing.connect_fake(reject_retcode=10019)
    try:
        client.order_send(
            "EURUSD", "buy", 0.1, 0.0, sl=1.0800, magic=42, client_order_id="rej-1"
        )
        raise AssertionError("expected Rejected")
    except mb.Rejected as err:
        assert isinstance(err, mb.Mt5Error)
        assert err.retcode == 10019
        assert err.symbol == "EURUSD"
        assert mb.classify_retcode(err.retcode) == mb.RetcodeClass.DefinitivelyNotExecuted
    finally:
        client.shutdown()


def test_fake_pipe_disconnect_raises_execution_unknown_and_blocks_until_reconcile():
    client = testing.connect_fake(
        disconnect_on_order_send=True,
        execute_before_disconnect=True,
    )
    om = mb.OrderManager(42)

    # Default SafetyPolicy requires a stop loss.
    try:
        om.submit_order(client, "EURUSD", "buy", 0.1, client_order_id="no-sl")
        raise AssertionError("expected Mt5Error for missing stop loss")
    except mb.Mt5Error as err:
        assert "stop loss" in str(err).lower()

    # Disconnect mid-order_send yields ExecutionUnknown and places order in Unknown state.
    try:
        om.submit_order(
            client,
            "EURUSD",
            "buy",
            0.1,
            sl=1.0800,
            client_order_id="unk-1",
        )
        raise AssertionError("expected ExecutionUnknown")
    except mb.ExecutionUnknown as err:
        assert err.symbol == "EURUSD"
        assert err.client_order_id == "unk-1"

    tracked = om.get_order("unk-1")
    assert tracked is not None
    assert tracked.state == mb.OrderState.Unknown

    # Subsequent submission is blocked while Unknown order is unresolved.
    try:
        om.submit_order(
            client,
            "EURUSD",
            "buy",
            0.1,
            sl=1.0800,
            client_order_id="unk-2",
        )
        raise AssertionError("expected ExecutionUnknown for unresolved block")
    except mb.ExecutionUnknown as err:
        assert "unk-1" in err.client_order_ids


def test_fake_pipe_order_manager_submit_idempotency_and_reconcile():
    client = testing.connect_fake()
    om = mb.OrderManager(42)
    om.set_lifecycle(mb.LifecycleState.Ready)

    t1 = om.submit_order(
        client,
        "EURUSD",
        "buy",
        0.1,
        sl=1.0800,
        tp=1.0950,
        client_order_id="ord-1",
    )
    assert t1.state == mb.OrderState.Filled
    assert t1.magic == 42
    assert t1.order_ticket > 0
    assert t1.deal_ticket > 0

    # Submitting the same client_order_id again returns the existing tracked order without a new position.
    t2 = om.submit_order(
        client,
        "EURUSD",
        "buy",
        0.1,
        sl=1.0800,
        tp=1.0950,
        client_order_id="ord-1",
    )
    assert t2.order_ticket == t1.order_ticket
    assert len(client.positions()) == 1

    report = om.reconcile(client)
    assert report.is_settled()
    assert len(report.positions) == 1

    close_res = om.close_position(client, report.positions[0].ticket)
    assert close_res.retcode == 10009
    assert len(client.positions()) == 0

    client.shutdown()
