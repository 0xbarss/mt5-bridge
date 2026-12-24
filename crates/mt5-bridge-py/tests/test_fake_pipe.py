"""End-to-end Python tests backed by the deterministic in-memory FakeEaServer."""

import asyncio
import pytest

import mt5_bridge_py as mb
from mt5_bridge_py import testing


def test_fake_pipe_account_market_and_ping():
    client = testing.connect_fake(balance=25_000.0, equity=24_500.0, currency="EUR")
    assert client.is_alive()

    acct = client.account_info()
    assert acct.balance == 25_000.0
    assert acct.equity == 24_500.0
    assert acct.currency == "EUR"
    assert acct.login == 101
    assert acct.trade_mode == 2
    assert acct.leverage == 100.0
    assert acct.limit_orders == 50
    assert acct.margin_so_mode == 1
    assert acct.trade_allowed is True
    assert acct.trade_expert is True
    assert acct.margin_mode == 2
    assert acct.currency_digits == 2
    assert acct.fifo_close is True
    assert acct.profit == -500.0
    assert acct.margin_free == 24_500.0
    assert acct.margin_so_call == 50.0
    assert acct.margin_so_so == 30.0
    assert acct.margin_initial == 100.0
    assert acct.margin_maintenance == 50.0
    assert acct.assets == 25_200.0
    assert acct.liabilities == 200.0
    assert acct.commission_blocked == 0.0
    assert acct.name == "Fake Account"
    assert acct.server == "Demo-Server"
    assert acct.company == "Fake Broker"
    assert acct.free_margin == 24_500.0

    term = client.terminal_info()
    assert isinstance(term, mb.PyTerminalInfo)
    assert term.community_account is True
    assert term.community_connection is True
    assert term.connected is True
    assert term.dlls_allowed is False
    assert term.trade_allowed is True
    assert term.tradeapi_disabled is False
    assert term.email_enabled is False
    assert term.ftp_enabled is False
    assert term.notifications_enabled is True
    assert term.mqid is True
    assert term.build == 4620
    assert term.maxbars == 100_000
    assert term.codepage == 1252
    assert term.ping_last == 15_250
    assert term.community_balance == 42.5
    assert term.retransmission == 0.25
    assert term.company == "Fake Broker"
    assert term.name == "MetaTrader 5 Fake Terminal"
    assert term.language == "English"
    assert term.path == r"C:\Program Files\MetaTrader 5"
    assert term.data_path == r"C:\Users\Trader\AppData\Roaming\MetaQuotes\Terminal\FAKE"
    assert term.commondata_path == r"C:\Users\Trader\AppData\Roaming\MetaQuotes\Terminal\Common"
    assert term.server_time_convention == "new_york_dst"
    assert term.server_utc_offset_seconds == 10800
    assert term.convert_to_utc is True
    assert "TerminalInfo(build=4620" in repr(term)

    term_kw = mb.PyTerminalInfo(build=4700, connected=True, trade_allowed=True, name="Custom")
    assert term_kw.build == 4700
    assert term_kw.connected is True
    assert term_kw.trade_allowed is True
    assert term_kw.name == "Custom"

    ver = client.version()
    assert isinstance(ver, mb.PyVersionInfo)
    assert ver.build == 4620
    assert ver.mql_build == 4620
    assert ver.release_date == "Dec 19 2026"
    assert "VersionInfo(build=4620" in repr(ver)

    ver_kw = mb.PyVersionInfo(build=4700, mql_build=4700, release_date="Jan 1 2027")
    assert ver_kw.build == 4700
    assert ver_kw.mql_build == 4700
    assert ver_kw.release_date == "Jan 1 2027"

    ping = client.ping()
    assert ping.protocol >= 1

    tick = client.symbol_tick("EURUSD")
    assert tick.bid < tick.ask
    assert isinstance(tick.volume_real, float)

    info = client.symbol_info("EURUSD")
    assert info.name == "EURUSD"
    assert info.symbol == "EURUSD"
    assert info.custom is False
    assert info.chart_mode == 1
    assert info.select is True
    assert info.visible is True
    assert info.session_deals == 42
    assert info.session_buy_orders == 3
    assert info.session_sell_orders == 4
    assert info.volume == 100
    assert info.volumehigh == 200
    assert info.volumelow == 50
    assert info.time == 1_700_000_000
    assert info.digits == 5
    assert info.spread == 2
    assert info.spread_float is True
    assert info.ticks_bookdepth == 10
    assert info.trade_calc_mode == 0
    assert info.trade_mode == 4
    assert info.start_time == 0
    assert info.expiration_time == 0
    assert info.trade_stops_level == 10
    assert info.trade_freeze_level == 5
    assert info.trade_exemode == 2
    assert info.swap_mode == 1
    assert info.swap_rollover3days == 3
    assert info.margin_hedged_use_leg is True
    assert info.expiration_mode == 1
    assert info.filling_mode == 1
    assert info.order_mode == 127
    assert info.order_gtc_mode == 0
    assert info.option_mode == 0
    assert info.option_right == 0
    assert info.bid == 1.0850
    assert info.bidhigh == 1.0900
    assert info.bidlow == 1.0800
    assert info.ask == 1.0852
    assert info.askhigh == 1.0900
    assert info.asklow == 1.0800
    assert info.last == 1.0851
    assert info.lasthigh == 1.0900
    assert info.lastlow == 1.0800
    assert info.volume_real == 100.25
    assert info.volumehigh_real == 200.5
    assert info.volumelow_real == 50.25
    assert info.option_strike == 1.1
    assert info.point == 0.00001
    assert info.trade_tick_value == 1.0
    assert info.trade_tick_value_profit == 1.1
    assert info.trade_tick_value_loss == 0.9
    assert info.trade_tick_size == 0.00001
    assert info.trade_contract_size == 100_000.0
    assert info.trade_accrued_interest == 0.01
    assert info.trade_face_value == 1_000.0
    assert info.trade_liquidity_rate == 0.02
    assert info.volume_min == 0.01
    assert info.volume_max == 100.0
    assert info.volume_step == 0.01
    assert info.volume_limit == 200.0
    assert info.swap_long == -0.5
    assert info.swap_short == -0.3
    assert info.margin_initial == 1.0
    assert info.margin_maintenance == 0.5
    assert info.session_volume == 100.0
    assert info.session_turnover == 1000.0
    assert info.session_interest == 0.5
    assert info.session_buy_orders_volume == 60.0
    assert info.session_sell_orders_volume == 40.0
    assert info.session_open == 1.0840
    assert info.session_close == 1.0845
    assert info.session_aw == 1.0851
    assert info.session_price_settlement == 1.0850
    assert info.session_price_limit_min == 1.0700
    assert info.session_price_limit_max == 1.1000
    assert info.margin_hedged == 1.0
    assert info.price_change == 0.0010
    assert info.price_volatility == 0.0020
    assert info.price_theoretical == 0.0
    assert info.price_greeks_delta == 0.0
    assert info.price_greeks_theta == 0.0
    assert info.price_greeks_gamma == 0.0
    assert info.price_greeks_vega == 0.0
    assert info.price_greeks_rho == 0.0
    assert info.price_greeks_omega == 0.0
    assert info.price_sensitivity == 0.0
    assert info.basis == 0.0
    assert info.category == "Forex"
    assert info.currency_base == "EUR"
    assert info.currency_profit == "USD"
    assert info.currency_margin == "EUR"
    assert info.bank == "Fake Bank"
    assert info.description == "Euro vs US Dollar"
    assert info.exchange == "FX"
    assert info.formula == "EURUSD"
    assert info.isin == "US0000000000"
    assert info.name == "EURUSD"
    assert info.page == "overview"
    assert info.path == "Forex\\Majors"
    # Legacy aliases remain readable and writable.
    assert info.tick_value == 1.0
    assert info.tick_size == 0.00001
    assert info.lot_step == 0.01
    assert info.min_lot == 0.01
    assert info.max_lot == 100.0

    bars = client.copy_bars("EURUSD", "M1", 1_700_000_000, 1_700_000_600)
    assert len(bars) >= 1

    assert client.symbols_total() == 2
    syms = client.symbols_page(0, 10)
    assert [s.symbol for s in syms] == ["EURUSD", "GBPUSD"]
    assert [s.name for s in syms] == ["EURUSD", "GBPUSD"]
    assert syms[0].trade_mode == 4
    assert syms[0].filling_mode == 1
    assert syms[0].currency_base == "EUR"
    assert syms[0].description == "Euro vs US Dollar"
    assert syms[1].currency_base == "EUR"
    assert syms[1].name == "GBPUSD"

    client.shutdown()


def test_fake_pipe_stats_include_latency_metrics():
    client = testing.connect_fake()
    try:
        for _ in range(3):
            client.ping()
        stats = client.stats()
        assert stats.latency_p50_us > 0
        assert stats.latency_p50_us <= stats.latency_p95_us <= stats.latency_p99_us
    finally:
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


def test_fake_pipe_order_send_type_filling():
    for filling in (mb.FILLING_MODE_FOK, mb.FILLING_MODE_IOC, mb.FILLING_MODE_RETURN):
        client = testing.connect_fake()
        try:
            res = client.order_send(
                "EURUSD", "buy", 0.1, 0.0, sl=1.0800, magic=42, type_filling=filling
            )
            assert res.retcode == 10009
        finally:
            client.shutdown()

    # Default (no type_filling) still works.
    client = testing.connect_fake()
    try:
        res = client.order_send("EURUSD", "buy", 0.1, 0.0, sl=1.0800, magic=42)
        assert res.retcode == 10009
    finally:
        client.shutdown()


def test_fake_pipe_order_send_optional_request_fields():
    assert mb.ORDER_TIME_GTC == mb.OrderTypeTime.GTC == 0
    assert mb.ORDER_TIME_DAY == mb.OrderTypeTime.DAY == 1
    assert mb.ORDER_TIME_SPECIFIED == mb.OrderTypeTime.SPECIFIED == 2
    assert mb.ORDER_TIME_SPECIFIED_DAY == mb.OrderTypeTime.SPECIFIED_DAY == 3
    assert mb.constants.OrderTypeTime is mb.OrderTypeTime

    client = testing.connect_fake()
    try:
        res = client.order_send(
            "EURUSD",
            "buy_limit",
            0.25,
            1.0800,
            sl=1.0700,
            tp=1.1000,
            expiration=2_000_000_000,
            magic=99,
            client_order_id="fields-1",
            stop_limit=1.0790,
            type_filling=mb.FILLING_MODE_IOC,
            type_time=mb.ORDER_TIME_DAY,
            position=555,
            position_by=666,
        )
        assert res.retcode == 10008
        order = client.pending_orders(magic=99, symbol="EURUSD")[0]
        assert abs(order.price_stoplimit - 1.0790) < 1e-9
        assert order.type_filling == 1
        assert order.type_time == 1
        assert order.position_id == 555
        assert order.position_by_id == 666

        # String and enum arguments are accepted for the optional enums.
        res2 = client.order_send(
            "EURUSD",
            mb.OrderType.BUY_LIMIT,
            0.25,
            1.0800,
            sl=1.0700,
            magic=99,
            stop_limit=1.0795,
            type_filling="return",
            type_time="specified_day",
            expiration=2_000_000_000,
            position=1,
            position_by=2,
        )
        assert res2.retcode == 10008
        orders = client.pending_orders(magic=99, symbol="EURUSD")
        order2 = next(o for o in orders if o.ticket == res2.order)
        assert abs(order2.price_stoplimit - 1.0795) < 1e-9
        assert order2.type_filling == 2
        assert order2.type_time == 3
        assert order2.position_id == 1
        assert order2.position_by_id == 2

        try:
            client.order_send(
                "EURUSD", "buy_limit", 0.25, 1.0800, sl=1.0700,
                expiration=2_000_000_000, type_time="bogus",
            )
            raise AssertionError("expected ValueError for invalid type_time")
        except ValueError:
            pass
        try:
            client.order_send(
                "EURUSD", "buy_limit", 0.25, 1.0800, sl=1.0700,
                type_time="specified",
            )
            raise AssertionError("expected error for specified time without expiration")
        except mb.Mt5Error:
            pass
    finally:
        client.shutdown()


def test_fake_pipe_async_order_send_optional_request_fields():
    async def run() -> None:
        client = testing.connect_fake_async()
        try:
            res = await client.order_send(
                "EURUSD",
                "buy_limit",
                0.2,
                1.0800,
                sl=1.0700,
                expiration=2_000_000_000,
                magic=55,
                client_order_id="async-fields",
                stop_limit=1.0790,
                type_filling="ioc",
                type_time="day",
                position=11,
                position_by=22,
            )
            assert res.retcode == 10008
            orders = await client.pending_orders(magic=55)
            assert len(orders) == 1
            order = orders[0]
            assert abs(order.price_stoplimit - 1.0790) < 1e-9
            assert order.type_filling == 1
            assert order.type_time == 1
            assert order.position_id == 11
            assert order.position_by_id == 22
        finally:
            await client.shutdown()

    asyncio.run(run())


def test_fake_pipe_order_manager_and_reconnecting_forward_request_fields():
    client = testing.connect_fake()
    try:
        om = mb.OrderManager(42)
        om.set_lifecycle(mb.LifecycleState.Ready)
        tracked = om.submit_order(
            client,
            "EURUSD",
            "buy_limit",
            0.1,
            1.0800,
            sl=1.0700,
            expiration=2_000_000_000,
            client_order_id="om-fields",
            stop_limit=1.0790,
            type_filling="ioc",
            type_time="day",
            position=111,
            position_by=222,
        )
        assert tracked.state == mb.OrderState.Accepted
        order = client.pending_orders(magic=42, symbol="EURUSD")[0]
        assert abs(order.price_stoplimit - 1.0790) < 1e-9
        assert order.type_filling == 1
        assert order.type_time == 1
        assert order.position_id == 111
        assert order.position_by_id == 222
    finally:
        client.shutdown()

    async def run() -> None:
        rc = mb.ReconnectingClient.connect_fake(strategy_magic=77)
        try:
            await rc.wait_ready(timeout_ms=2000)
            tracked = await rc.submit_order(
                "EURUSD",
                "buy_limit",
                0.1,
                1.0800,
                sl=1.0700,
                expiration=2_000_000_000,
                client_order_id="rc-fields",
                stop_limit=1.0795,
                type_filling=mb.FillingMode.IOC,
                type_time=mb.OrderTypeTime.DAY,
                position=333,
                position_by=444,
            )
            assert tracked.state == mb.OrderState.Accepted
            orders = await rc.pending_orders()
            assert len(orders) == 1
            order = orders[0]
            assert abs(order.price_stoplimit - 1.0795) < 1e-9
            assert order.type_filling == 1
            assert order.type_time == 1
            assert order.position_id == 333
            assert order.position_by_id == 444
        finally:
            await rc.shutdown()

    asyncio.run(run())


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


def test_fake_pipe_filters_counts_symbols_cache_and_partial_close():
    client = testing.connect_fake()

    # Symbols & group mask filtering
    all_syms = client.symbols()
    assert [s.symbol for s in all_syms] == ["EURUSD", "GBPUSD"]
    filtered_syms = client.symbols_get(group="*USD*,!*EUR*")
    assert [s.symbol for s in filtered_syms] == ["GBPUSD"]
    assert [s.symbol for s in client.symbols(group="*usd*")] == ["EURUSD", "GBPUSD"]
    assert [s.symbol for s in client.symbols(group="EUR*,!*USD*")] == []
    assert [s.symbol for s in client.symbols_get()] == ["EURUSD", "GBPUSD"]

    # Symbol cache controls
    client.set_symbol_cache_ttl(30.0)
    fresh = client.symbol_info_fresh("EURUSD")
    assert fresh.digits == 5
    client.clear_symbol_cache()

    # Open two positions with different symbols & magics
    r1 = client.order_send("EURUSD", "buy", 0.30, 0.0, sl=1.0800, magic=101, client_order_id="f1")
    r2 = client.order_send("GBPUSD", "buy", 0.20, 0.0, sl=1.2500, magic=202, client_order_id="f2")
    assert client.positions_total() == 2
    assert client.orders_total() == 0
    assert client.history_deals_total(0, 2_000_000_000) == 2
    assert client.history_orders_total(0, 2_000_000_000) == 2
    assert client.history_orders_total(1_700_000_200, 1_700_000_200) == 2
    assert client.history_orders_total(1_700_000_201, 2_000_000_000) == 0
    try:
        client.history_orders_total(2_000_000_000, 1_700_000_000)
        raise AssertionError("expected InvalidTimeRange error")
    except mb.Mt5Error as err:
        assert err.start == 2_000_000_000
        assert err.end == 1_700_000_000

    assert len(client.positions(magic=101)) == 1
    assert len(client.positions(symbol="GBPUSD")) == 1
    assert len(client.positions(group="*USD*,!*EUR*")) == 1
    assert len(client.positions(ticket=r1.order)) == 1
    assert len(client.deals(0, 2_000_000_000, magic=202)) == 1
    assert len(client.deals(0, 2_000_000_000, symbol="EURUSD")) == 1
    assert client.deals(0, 2_000_000_000, symbol="EURUSD")[0].symbol == "EURUSD"
    group_deals = client.deals(0, 2_000_000_000, group="*USD*,!*EUR*")
    assert len(group_deals) == 1
    assert group_deals[0].symbol == "GBPUSD"
    by_ticket = client.deals(0, 0, ticket=r1.deal)
    assert len(by_ticket) == 1
    assert by_ticket[0].ticket == r1.deal
    assert by_ticket[0].magic == 101
    by_position = client.deals(0, 0, position=r2.order)
    assert len(by_position) == 1
    assert by_position[0].position_id == r2.order
    assert by_position[0].symbol == "GBPUSD"
    assert client.deals(0, 0, ticket=r1.order) == []
    assert client.deals(1_700_000_201, 2_000_000_000) == []
    try:
        client.deals(2_000_000_000, 1_700_000_000)
        raise AssertionError("expected InvalidTimeRange error")
    except mb.Mt5Error as err:
        assert err.start == 2_000_000_000
        assert err.end == 1_700_000_000

    history_orders = client.history_orders(0, 2_000_000_000)
    assert len(history_orders) == 2
    assert {h.ticket for h in history_orders} == {r1.order, r2.order}
    hist1 = next(h for h in history_orders if h.ticket == r1.order)
    assert isinstance(hist1, mb.PyHistoryOrder)
    assert hist1.state == 3
    assert hist1.magic == 101
    assert hist1.position_id == r1.order
    assert hist1.symbol == "EURUSD"
    assert hist1.comment.startswith("cid:")
    assert hist1.time_setup == 1_700_000_200
    assert hist1.time_done == 1_700_000_200
    assert abs(hist1.volume_initial - 0.30) < 1e-6
    assert hist1.volume_current == 0.0
    assert len(client.history_orders(0, 2_000_000_000, group="*USD*,!*EUR*")) == 1
    assert client.history_orders(0, 2_000_000_000, group="*USD*,!*EUR*")[0].ticket == r2.order
    assert len(client.history_orders(0, 0, ticket=r1.order)) == 1
    assert client.history_orders(0, 0, ticket=r1.order)[0].magic == 101
    assert len(client.history_orders(0, 0, position=r2.order)) == 1
    assert client.history_orders(1_700_000_201, 2_000_000_000) == []
    try:
        client.history_orders(2_000_000_000, 1_700_000_000)
        raise AssertionError("expected InvalidTimeRange error")
    except mb.Mt5Error as err:
        assert err.start == 2_000_000_000
        assert err.end == 1_700_000_000

    # Partial close
    partial = client.order_close(r1.order, volume=0.10, deviation=15, magic=101)
    assert partial.retcode == 10009
    assert abs(partial.volume - 0.10) < 1e-6
    remaining = client.positions(ticket=r1.order)
    assert len(remaining) == 1
    assert abs(remaining[0].volume - 0.20) < 1e-6

    # Full close via close_position / close_position_with_magic
    client.close_position_with_magic(r1.order, 101)
    client.close_position(r2.order)
    assert client.positions_total() == 0

    # last_error captures latest bridge error
    try:
        client.order_close(0)
        raise AssertionError("expected error on ticket 0")
    except mb.Mt5Error:
        code, msg = mb.last_error()
        assert code == -1
        assert "0" in msg
        assert client.last_error() == (code, msg)

    client.shutdown()


def test_fake_pipe_async_client_parity():
    async def run() -> None:
        client = testing.connect_fake_async(balance=15_000.0)
        assert client.is_alive()

        acct = await client.account_info()
        assert acct.balance == 15_000.0

        client.set_symbol_cache_ttl(10.0)
        info = await client.symbol_info_fresh("EURUSD")
        assert info.name == "EURUSD"
        assert info.symbol == "EURUSD"
        assert info.digits == 5
        assert info.trade_mode == 4
        assert info.volume_min == 0.01
        assert info.currency_base == "EUR"
        client.clear_symbol_cache()

        assert await client.symbols_total() == 2
        assert [s.symbol for s in await client.symbols()] == ["EURUSD", "GBPUSD"]
        assert [s.symbol for s in await client.symbols_get(group="*USD*,!*EUR*")] == ["GBPUSD"]
        assert [s.symbol for s in await client.symbols(group="*usd*,!*eur*")] == ["GBPUSD"]
        await client.symbol_select("EURUSD", True)

        res = await client.order_send("EURUSD", "buy", 0.20, 0.0, sl=1.0800, magic=77, client_order_id="a1")
        assert await client.positions_total() == 1
        assert await client.orders_total() == 0
        assert await client.history_deals_total(0, 2_000_000_000) == 1
        assert await client.history_orders_total(0, 2_000_000_000) == 1
        assert await client.history_orders_total(1_700_000_201, 2_000_000_000) == 0
        assert len(await client.positions(magic=77, symbol="EURUSD")) == 1
        assert len(await client.pending_orders(magic=77)) == 0
        assert len(await client.deals(0, 2_000_000_000, magic=77)) == 1
        assert len(await client.deals(0, 2_000_000_000, symbol="EURUSD")) == 1
        assert await client.deals(0, 2_000_000_000, group="*USD*,!*EUR*") == []
        assert len(await client.deals(0, 2_000_000_000, group="*USD*")) == 1
        by_ticket = await client.deals(0, 0, ticket=res.deal)
        assert len(by_ticket) == 1
        assert by_ticket[0].ticket == res.deal
        by_position = await client.deals(0, 0, position=res.order)
        assert len(by_position) == 1
        assert by_position[0].position_id == res.order
        try:
            await client.deals(2_000_000_000, 1_700_000_000)
            raise AssertionError("expected InvalidTimeRange error")
        except mb.Mt5Error as err:
            assert err.start == 2_000_000_000
            assert err.end == 1_700_000_000
        history_orders = await client.history_orders(0, 2_000_000_000)
        assert len(history_orders) == 1
        assert isinstance(history_orders[0], mb.PyHistoryOrder)
        assert history_orders[0].ticket == res.order
        assert history_orders[0].state == 3
        assert history_orders[0].magic == 77
        assert len(await client.history_orders(0, 0, ticket=res.order)) == 1
        assert len(await client.history_orders(0, 2_000_000_000, group="*USD*,!*EUR*")) == 0

        mod = await client.order_modify(res.order, "set", 1.0750, "keep", 0.0)
        assert mod.retcode == 10009
        mod_m = await client.order_modify_with_magic(res.order, 77, "keep", "set:1.0950")
        assert mod_m.retcode == 10009

        part = await client.order_close(res.order, volume=0.05, deviation=10, magic=77)
        assert abs(part.volume - 0.05) < 1e-6
        assert abs((await client.positions(ticket=res.order))[0].volume - 0.15) < 1e-6

        await client.close_position_with_magic(res.order, 77)
        assert await client.positions_total() == 0

        await client.shutdown()

    asyncio.run(run())


def test_py_working_order_official_fields():
    wo = mb.PyWorkingOrder()
    assert wo.ticket == 0
    assert wo.time_setup == 0
    assert wo.time_setup_msc == 0
    assert wo.time_done == 0
    assert wo.time_done_msc == 0
    assert wo.time_expiration == 0
    assert wo.order_type == ""
    assert wo.type_time == 0
    assert wo.type_filling == 0
    assert wo.state == 0
    assert wo.magic == 0
    assert wo.position_id == 0
    assert wo.position_by_id == 0
    assert wo.reason == 0
    assert wo.volume_initial == 0.0
    assert wo.volume_current == 0.0
    assert wo.price_open == 0.0
    assert wo.stop_loss == 0.0
    assert wo.take_profit == 0.0
    assert wo.price_current == 0.0
    assert wo.price_stoplimit == 0.0
    assert wo.symbol == ""
    assert wo.comment == ""
    assert wo.external_id == ""
    assert "WorkingOrder(ticket=0" in repr(wo)

    wo.time_expiration = 1_800_000_000
    wo.state = 4
    wo.position_id = 55
    wo.price_stoplimit = 1.0795
    wo.external_id = "EXT-1"
    assert wo.time_expiration == 1_800_000_000
    assert wo.state == 4
    assert wo.position_id == 55
    assert wo.price_stoplimit == 1.0795
    assert wo.external_id == "EXT-1"


def test_fake_pipe_pending_order_exposes_wide_fields():
    client = testing.connect_fake()
    try:
        res = client.order_send(
            "EURUSD",
            "buy_limit",
            0.25,
            1.0800,
            sl=1.0700,
            tp=1.1000,
            expiration=2_000_000_000,
            magic=88,
            client_order_id="pending-wide-1",
        )
        assert res.retcode == 10008
        assert res.deal == 0

        orders = client.pending_orders(magic=88, symbol="EURUSD")
        assert len(orders) == 1
        order = orders[0]
        assert order.ticket == res.order
        assert order.time_setup == 1_700_000_200
        assert order.time_setup_msc == 1_700_000_200_000
        assert order.time_done == 0
        assert order.time_done_msc == 0
        assert order.time_expiration == 2_000_000_000
        assert order.order_type == "buy_limit"
        assert order.type_time == 2
        assert order.type_filling == 2
        assert order.state == 1
        assert order.magic == 88
        assert order.position_id == 0
        assert order.position_by_id == 0
        assert order.reason == 3
        assert order.volume_initial == 0.25
        assert order.volume_current == 0.25
        assert order.price_open == 1.0800
        assert order.stop_loss == 1.0700
        assert order.take_profit == 1.1000
        assert order.price_current == 1.0852
        assert order.price_stoplimit == 0.0
        assert order.symbol == "EURUSD"
        assert order.comment.startswith("cid:")
        assert order.external_id == ""
        assert len(client.pending_orders(symbol="GBPUSD")) == 0
        assert client.history_orders_total(0, 2_000_000_000) == 1
        assert client.history_orders_total(1_700_000_200, 1_700_000_200) == 1
        history_orders = client.history_orders(0, 2_000_000_000)
        assert len(history_orders) == 1
        hist_order = history_orders[0]
        assert isinstance(hist_order, mb.PyHistoryOrder)
        assert hist_order.ticket == res.order
        assert hist_order.state == 1
        assert hist_order.order_type == "buy_limit"
        assert hist_order.time_expiration == 2_000_000_000
        assert hist_order.volume_initial == 0.25
        assert hist_order.volume_current == 0.25
        assert hist_order.symbol == "EURUSD"
        assert hist_order.comment.startswith("cid:")

        empty = mb.PyHistoryOrder()
        assert empty.ticket == 0
        assert empty.state == 0
        assert empty.symbol == ""
    finally:
        client.shutdown()


def test_fake_pipe_symbol_helpers():
    client = testing.connect_fake()
    sym = client.symbol_info("EURUSD")
    assert sym.lot_digits() == 2
    assert sym.is_valid_lot(0.05)
    assert not sym.is_valid_lot(0.005)
    assert abs(sym.round_lot(0.126) - 0.13) < 1e-9
    assert abs(sym.floor_lot(0.129) - 0.12) < 1e-9
    assert abs(sym.ceil_lot(0.121) - 0.13) < 1e-9
    assert abs(sym.round_price(1.085046) - 1.08505) < 1e-9
    assert sym.point_value(1.0) > 0.0
    assert sym.price_multiplier() > 0.0
    client.shutdown()


def test_py_symbol_info_official_fields_and_legacy_aliases():
    sym = mb.PySymbolInfo()
    assert sym.name == ""
    assert sym.symbol == ""
    assert sym.trade_tick_value == 0.0
    assert sym.trade_tick_size == 0.0
    assert sym.volume_step == 0.0
    assert sym.volume_min == 0.0
    assert sym.volume_max == 0.0

    sym.name = "EURUSD"
    sym.point = 0.00001
    sym.digits = 5
    sym.spread = 2
    sym.volume_min = 0.01
    sym.volume_max = 100.0
    sym.volume_step = 0.01
    sym.trade_tick_value = 1.0
    sym.trade_tick_size = 0.00001
    assert sym.symbol == "EURUSD"
    assert sym.tick_value == 1.0
    assert sym.tick_size == 0.00001
    assert sym.lot_step == 0.01
    assert sym.min_lot == 0.01
    assert sym.max_lot == 100.0

    # Setting legacy aliases updates the official fields.
    sym.symbol = "GBPUSD"
    sym.tick_value = 2.0
    sym.tick_size = 0.0001
    sym.lot_step = 0.1
    sym.min_lot = 0.1
    sym.max_lot = 50.0
    assert sym.name == "GBPUSD"
    assert sym.trade_tick_value == 2.0
    assert sym.trade_tick_size == 0.0001
    assert sym.volume_step == 0.1
    assert sym.volume_min == 0.1
    assert sym.volume_max == 50.0

    sym.trade_mode = 4
    sym.filling_mode = 1
    sym.currency_base = "GBP"
    assert sym.trade_mode == 4
    assert sym.filling_mode == 1
    assert sym.currency_base == "GBP"
    assert "SymbolInfo(name=GBPUSD" in repr(sym)

    assert sym.lot_digits() == 1
    assert abs(sym.round_lot(0.26) - 0.3) < 1e-9
    assert sym.is_valid_lot(0.3)


def test_fake_pipe_rates_and_chunked_history():
    client = testing.connect_fake()
    # 5 M1 bars: 1700000040 .. 1700000280 (multiples of 60)
    t0 = 1_700_000_040
    t1 = t0 + 4 * 60
    rates = client.copy_rates("EURUSD", "M1", t0, t1)
    assert len(rates) == 5
    assert isinstance(rates[0], mb.Rate)
    assert rates[0].time == t0
    assert rates[0].spread == 12
    assert rates[0].real_volume == 500
    assert rates[0].tick_volume == rates[0].volume
    assert rates[0].is_bullish()
    assert rates[0].range() > 0.0

    range_rates = client.copy_rates_range("EURUSD", "M1", t0, t1)
    assert len(range_rates) == 5
    assert isinstance(range_rates[0], mb.Rate)
    assert range_rates[0].spread == 12
    assert range_rates[0].real_volume == 500
    assert range_rates[0].volume == 100

    from_rates = client.copy_rates_from("EURUSD", "M1", t1, 5)
    assert len(from_rates) == 5
    assert isinstance(from_rates[0], mb.Rate)
    assert from_rates[0].time == t0
    assert from_rates[-1].time == t1
    assert client.copy_rates_from("EURUSD", "M1", t1, 0) == []

    pos_rates = client.copy_rates_from_pos("EURUSD", "M1", 2, 5)
    assert len(pos_rates) == 5
    assert isinstance(pos_rates[0], mb.Rate)
    assert pos_rates[-1].time == 1_700_000_000 - 2 * 60
    assert pos_rates[0].time == 1_700_000_000 - 6 * 60
    assert client.copy_rates_from_pos("EURUSD", "M1", 0, 0) == []

    ticks = client.copy_ticks_from("EURUSD", t0, 5, mb.COPY_TICKS_ALL)
    assert len(ticks) == 5
    assert isinstance(ticks[0], mb.PyTick)
    assert ticks[0].symbol == "EURUSD"
    assert ticks[0].time == t0
    assert ticks[0].time_msc == t0 * 1000
    assert ticks[-1].time == t0 + 4
    assert ticks[0].flags == (mb.TICK_FLAG_BID | mb.TICK_FLAG_ASK)
    trade_ticks = client.copy_ticks_from("EURUSD", t0, 2, mb.COPY_TICKS_TRADE)
    assert len(trade_ticks) == 2
    assert trade_ticks[0].flags == (mb.TICK_FLAG_LAST | mb.TICK_FLAG_VOLUME)
    assert client.copy_ticks_from("EURUSD", t0, 0) == []

    trange = client.copy_ticks_range("EURUSD", t0, t0 + 4, mb.COPY_TICKS_ALL)
    assert len(trange) == 5
    assert isinstance(trange[0], mb.PyTick)
    assert trange[0].time == t0
    assert trange[-1].time == t0 + 4
    chunked_ticks = client.copy_ticks_range("EURUSD", t0, t0 + 4000, mb.COPY_TICKS_ALL)
    assert len(chunked_ticks) == 4001
    assert chunked_ticks[0].time == t0
    assert chunked_ticks[-1].time == t0 + 4000

    chunked = client.copy_rates_chunked("EURUSD", "M1", t0, t1, chunk_bars=2)
    assert len(chunked) == 5

    detailed = client.copy_rates_chunked_detailed("EURUSD", "M1", t0, t1, chunk_bars=2)
    assert isinstance(detailed, mb.HistoryResult)
    assert detailed.is_complete()
    assert detailed.is_terminal()
    assert not detailed.is_cancelled()
    assert detailed.state == "complete"
    assert len(detailed) == 5
    assert detailed.missing_ranges == []

    token = mb.CancelToken()
    assert not token.is_cancelled()
    token.cancel()
    assert token.is_cancelled()
    cancelled = client.copy_rates_chunked_cancellable("EURUSD", "M1", t0, t1, chunk_bars=2, cancel=token)
    assert cancelled.is_cancelled()
    assert cancelled.is_terminal()
    assert cancelled.state == "cancelled"
    token.reset()
    assert not token.is_cancelled()
    client.shutdown()

    async def run_async():
        aclient = testing.connect_fake_async()
        arates = await aclient.copy_rates("EURUSD", "M1", t0, t1)
        assert len(arates) == 5
        arange = await aclient.copy_rates_range("EURUSD", "M1", t0, t1)
        assert len(arange) == 5
        assert arange[0].spread == 12
        assert arange[0].real_volume == 500
        afrom = await aclient.copy_rates_from("EURUSD", "M1", t1, 5)
        assert len(afrom) == 5
        assert afrom[0].time == t0
        assert afrom[-1].time == t1
        apos = await aclient.copy_rates_from_pos("EURUSD", "M1", 2, 5)
        assert len(apos) == 5
        assert apos[-1].time == 1_700_000_000 - 2 * 60
        assert apos[0].time == 1_700_000_000 - 6 * 60
        aticks = await aclient.copy_ticks_from("EURUSD", t0, 5, mb.COPY_TICKS_INFO)
        assert len(aticks) == 5
        assert aticks[0].time == t0
        assert aticks[-1].time == t0 + 4
        aticks_range = await aclient.copy_ticks_range("EURUSD", t0, t0 + 4, mb.COPY_TICKS_ALL)
        assert len(aticks_range) == 5
        assert aticks_range[0].time == t0
        assert aticks_range[-1].time == t0 + 4
        achunked = await aclient.copy_rates_chunked("EURUSD", "M1", t0, t1, chunk_bars=2)
        assert len(achunked) == 5
        adetailed = await aclient.copy_rates_chunked_detailed("EURUSD", "M1", t0, t1, chunk_bars=2)
        assert adetailed.is_complete()
        atoken = mb.CancelToken()
        atoken.cancel()
        acancelled = await aclient.copy_rates_chunked_cancellable(
            "EURUSD", "M1", t0, t1, chunk_bars=2, cancel=atoken
        )
        assert acancelled.is_cancelled()
        await aclient.shutdown()

    asyncio.run(run_async())


def test_fake_pipe_typed_events_and_sequence_tracker():
    import struct

    tracker = mb.SequenceTracker()
    assert tracker.last_seq is None
    assert tracker.gaps == 0
    assert tracker.reordered == 0
    assert tracker.observe(0) is None
    assert tracker.observe(1) is None
    assert tracker.observe(2) is None
    assert tracker.observe(5) == (3, 4)
    assert tracker.gaps == 1
    assert tracker.observe(4) is None
    assert tracker.reordered == 1
    assert tracker.last_seq == 5

    cfg = mb.StreamConfig(buffer_size=256, poll_interval_ms=25, backpressure=mb.BackpressurePolicy.Block)
    assert cfg.buffer_size == 256
    assert cfg.poll_interval_ms == 25
    assert cfg.backpressure == mb.BackpressurePolicy.Block

    # 88-byte Mt5TickEvent: symbol[32], time_msc(q), bid(d), ask(d), last(d), volume(Q), flags(I), pad(i), seq(Q)
    tick_bytes = struct.pack("<32sqdddQIiQ", b"EURUSD", 1700000123456, 1.0850, 1.0852, 1.0851, 15, 2, 0, 7)
    te = mb.PyEvent(1, tick_bytes).decode()
    assert isinstance(te, mb.TickEvent)
    assert te.symbol == "EURUSD"
    assert abs(te.spread() - 0.0002) < 1e-9
    assert abs(te.mid() - 1.0851) < 1e-9
    assert te.event_seq == 7

    # 72-byte Mt5BookEvent: symbol[32], time_msc(q), book_type(i), pad(i), price(d), volume(d), seq(Q)
    book_bytes = struct.pack("<32sqiiddQ", b"EURUSD", 1700000200000, 1, 0, 1.0850, 10.0, 3)
    be = mb.PyEvent(3, book_bytes).decode()
    assert isinstance(be, mb.BookEvent)
    assert be.is_buy is True
    assert abs(be.price - 1.0850) < 1e-9

    # 96-byte Mt5BarEvent: symbol[32], time(q), o,h,l,c(4d), volume(q), tf(i), spread(i), seq(Q)
    bar_bytes = struct.pack("<32sqddddqiiQ", b"EURUSD", 1700000000, 1.0850, 1.0860, 1.0840, 1.0855, 250, 5, 10, 9)
    bare = mb.PyEvent(4, bar_bytes).decode()
    assert isinstance(bare, mb.BarEvent)
    assert bare.timeframe == "M5"
    assert abs(bare.bar.close - 1.0855) < 1e-9


def test_fake_pipe_typed_subscriptions_and_streams():
    client = testing.connect_fake()

    tick_sub = client.tick_subscription("EURUSD", mb.StreamMode.Lossless)
    assert tick_sub.symbol == "EURUSD"
    assert tick_sub.mode == mb.StreamMode.Lossless
    t1 = tick_sub.recv(timeout_ms=1000)
    t2 = tick_sub.recv_checked(timeout_ms=1000)
    assert isinstance(t1, mb.TickEvent) and t1.event_seq == 1
    assert isinstance(t2, mb.TickEvent) and t2.event_seq == 2
    assert tick_sub.last_seq == 2
    assert tick_sub.gaps == 0

    book_sub = client.book_subscription("EURUSD")
    b1 = book_sub.recv_checked(timeout_ms=1000)
    assert isinstance(b1, mb.BookEvent) and b1.event_seq == 1 and b1.is_buy is True
    try:
        book_sub.recv_checked(timeout_ms=1000)
        raise AssertionError("expected StreamGapError on seq 1 -> 3")
    except mb.StreamGapError as exc:
        assert isinstance(exc, mb.StreamError)
        assert isinstance(exc, mb.Mt5Error)
        assert exc.expected == 2
        assert exc.got == 3
    b3 = book_sub.recv_checked(timeout_ms=1000)
    assert isinstance(b3, mb.BookEvent) and b3.event_seq == 3 and b3.is_buy is False
    assert book_sub.gaps == 1

    trade_sub = client.trade_subscription()
    tr1 = trade_sub.recv_checked(timeout_ms=1000)
    assert isinstance(tr1, mb.TradeEvent)
    assert tr1.deal == 7001
    assert tr1.order == 8001
    assert tr1.symbol == "EURUSD"

    tstream = client.stream_ticks(
        "EURUSD",
        poll_interval_ms=10,
        buffer_size=16,
        backpressure=mb.BackpressurePolicy.DropLatest,
    )
    st1 = tstream.recv(timeout_ms=1000)
    assert isinstance(st1, mb.TickEvent)
    assert st1.bid > 1.08

    bstream = client.stream_bars("EURUSD", "M1", poll_interval_ms=10, include_incomplete=True)
    sb1 = bstream.recv(timeout_ms=1000)
    assert isinstance(sb1, mb.PyBar)
    client.shutdown()

    async def run_async():
        aclient = testing.connect_fake_async()
        atick_sub = await aclient.tick_subscription("EURUSD", mb.StreamMode.Latest)
        at1 = await atick_sub.recv(timeout_ms=1000)
        assert isinstance(at1, mb.TickEvent) and at1.event_seq == 1

        abook_sub = await aclient.book_subscription("EURUSD")
        ab1 = await abook_sub.recv_checked(timeout_ms=1000)
        assert isinstance(ab1, mb.BookEvent) and ab1.event_seq == 1
        try:
            await abook_sub.recv_checked(timeout_ms=1000)
            raise AssertionError("expected async StreamGapError on seq 1 -> 3")
        except mb.StreamGapError as exc:
            assert exc.expected == 2
            assert exc.got == 3
        ab3 = await abook_sub.recv_checked(timeout_ms=1000)
        assert isinstance(ab3, mb.BookEvent) and ab3.event_seq == 3

        atrade_sub = await aclient.trade_subscription()
        atr1 = await atrade_sub.recv_checked(timeout_ms=1000)
        assert isinstance(atr1, mb.TradeEvent) and atr1.deal == 7001

        atstream = aclient.stream_ticks("EURUSD", poll_interval_ms=10, buffer_size=16)
        ast1 = await atstream.recv(timeout_ms=1000)
        assert isinstance(ast1, mb.TickEvent)

        abstream = aclient.stream_bars("EURUSD", "M1", poll_interval_ms=10, include_incomplete=True)
        asb1 = await abstream.recv(timeout_ms=1000)
        assert isinstance(asb1, mb.PyBar)
        await aclient.shutdown()

    asyncio.run(run_async())


def test_book_snapshot_imbalance_and_weighted_mid():
    import mt5_bridge_py as mb

    # Direct construction of levels and a snapshot.
    lvl = mb.BookLevel(price=1.08500, volume=10.0)
    assert abs(lvl.price - 1.08500) < 1e-9
    assert abs(lvl.volume - 10.0) < 1e-9

    snap = mb.BookSnapshot(
        symbol="EURUSD",
        time_msc=1_710_000_500_000,
        bids=[mb.BookLevel(1.08500, 10.0), mb.BookLevel(1.08490, 20.0)],
        asks=[mb.BookLevel(1.08510, 15.0), mb.BookLevel(1.08520, 25.0)],
    )
    assert snap.symbol == "EURUSD"
    assert snap.time_msc == 1_710_000_500_000
    assert [l.price for l in snap.bids] == [1.08500, 1.08490]
    assert [l.price for l in snap.asks] == [1.08510, 1.08520]

    # imbalance across all levels: (10 + 20 - 15 - 25) / (10 + 20 + 15 + 25)
    assert abs(snap.imbalance(4) - (-10.0 / 70.0)) < 1e-9
    # top-N limiting: first 2 levels give the same volumes here
    assert abs(snap.imbalance(2) - (-10.0 / 70.0)) < 1e-9
    # empty book -> 0.0
    assert mb.BookSnapshot().imbalance(5) == 0.0

    # weighted_mid: bid 1.08500 @ 10, ask 1.08510 @ 15
    expected = (1.08500 * 15.0 + 1.08510 * 10.0) / 25.0
    assert abs(snap.weighted_mid() - expected) < 1e-9
    # single side -> 0.0
    assert mb.BookSnapshot(bids=[mb.BookLevel(1.08500, 10.0)]).weighted_mid() == 0.0
    assert mb.BookSnapshot(asks=[mb.BookLevel(1.08510, 10.0)]).weighted_mid() == 0.0

    # Build a snapshot incrementally from BookEvents via BookStream.
    stream = mb.BookStream("EURUSD", throttle_ms=0)
    stream.on_event(mb.BookEvent("EURUSD", 1_710_000_500_000, True, 1.08500, 10.0, 1))
    stream.on_event(mb.BookEvent("EURUSD", 1_710_000_500_000, True, 1.08490, 20.0, 2))
    stream.on_event(mb.BookEvent("EURUSD", 1_710_000_500_000, False, 1.08510, 15.0, 3))
    stream.on_event(mb.BookEvent("EURUSD", 1_710_000_500_000, False, 1.08520, 25.0, 4))

    assert stream.bid_levels == 2
    assert stream.ask_levels == 2

    snap = stream.snapshot(1_710_000_500_000)
    assert [l.volume for l in snap.bids] == [10.0, 20.0]
    assert [l.volume for l in snap.asks] == [15.0, 25.0]
    assert abs(snap.imbalance(4) - (-10.0 / 70.0)) < 1e-9
    assert abs(snap.weighted_mid() - expected) < 1e-9

    # Update an existing level.
    stream.on_event(mb.BookEvent("EURUSD", 1_710_000_500_000, True, 1.08500, 99.0, 5))
    snap = stream.snapshot(0)
    assert abs(snap.bids[0].volume - 99.0) < 1e-9

    # Remove a level (volume 0).
    stream.on_event(mb.BookEvent("EURUSD", 1_710_000_500_000, True, 1.08490, 0.0, 6))
    snap = stream.snapshot(0)
    assert len(snap.bids) == 1
    assert abs(snap.bids[0].price - 1.08500) < 1e-9

    # maybe_emit throttling: first call emits, immediate repeat is throttled.
    stream2 = mb.BookStream("EURUSD", throttle_ms=500)
    assert stream2.maybe_emit(0) is not None
    assert stream2.maybe_emit(0) is None

    # reset clears all levels.
    stream.reset()
    snap = stream.snapshot(0)
    assert snap.bids == []
    assert snap.asks == []
    assert stream.bid_levels == 0
    assert stream.ask_levels == 0


def test_fake_pipe_constants_and_enums():
    import asyncio
    import enum

    import mt5_bridge_py as mb
    from mt5_bridge_py import testing

    assert issubclass(mb.Timeframe, enum.IntEnum)
    assert issubclass(mb.OrderType, enum.IntEnum)
    assert issubclass(mb.DealEntry, enum.IntEnum)
    assert issubclass(mb.TradeRetcode, enum.IntEnum)

    assert mb.Timeframe.M5 == 5 and mb.TIMEFRAME_M5 == mb.Timeframe.M5
    assert mb.Timeframe.M4 == 4 and mb.TIMEFRAME_M4 == mb.Timeframe.M4
    assert mb.Timeframe.H1 == 16385 and mb.TIMEFRAME_H1 == 16385
    assert mb.OrderType.BUY == 0 and mb.ORDER_TYPE_BUY == mb.OrderType.BUY
    assert mb.OrderType.SELL_STOP == 5 and mb.ORDER_TYPE_SELL_STOP == 5
    assert mb.DealEntry.IN == 0 and mb.DEAL_ENTRY_IN == 0
    assert mb.DealEntry.OUT_BY == 3 and mb.DEAL_ENTRY_OUT_BY == 3
    assert mb.TradeRetcode.DONE == 10009 and mb.TRADE_RETCODE_DONE == 10009
    assert mb.EA_DEFAULT_MAGIC == 20240101
    assert mb.constants.TIMEFRAME_H1 == 16385
    assert mb.constants.EA_DEFAULT_MAGIC == 20240101

    client = testing.connect_fake()
    bars = client.copy_bars("EURUSD", mb.Timeframe.H1, 1_700_000_000, 1_700_010_000)
    assert len(bars) >= 1
    rates = client.copy_rates("EURUSD", mb.TIMEFRAME_M5, 1_700_000_000, 1_700_010_000)
    assert len(rates) >= 1

    res = client.order_send("EURUSD", mb.OrderType.BUY, 0.10, 1.10, sl=1.09)
    assert res.retcode == mb.TRADE_RETCODE_DONE

    mgr = mb.OrderManager(strategy_magic=mb.EA_DEFAULT_MAGIC)
    tracked = mgr.submit_order(client, "EURUSD", mb.ORDER_TYPE_SELL, 0.05, 1.10, sl=1.11)
    assert tracked.symbol == "EURUSD"

    bstream = client.stream_bars("EURUSD", mb.Timeframe.M1, poll_interval_ms=10, include_incomplete=True)
    assert isinstance(bstream.recv(timeout_ms=1000), mb.PyBar)
    client.shutdown()

    async def run_async():
        aclient = testing.connect_fake_async()
        abars = await aclient.copy_bars("EURUSD", mb.TIMEFRAME_H1, 1_700_000_000, 1_700_010_000)
        assert len(abars) >= 1
        ares = await aclient.order_send("EURUSD", mb.OrderType.SELL, 0.10, 1.10, sl=1.11)
        assert ares.retcode == mb.TradeRetcode.DONE
        await aclient.shutdown()

    asyncio.run(run_async())


def test_fake_pipe_order_calc_margin():
    client = testing.connect_fake()

    # Sync client: buy and sell market orders return deterministic margin.
    buy_margin = client.order_calc_margin("buy", "EURUSD", 0.1, 1.0850)
    assert abs(buy_margin - 0.1 * 1.0850 * 1000.0) < 1e-6

    sell_margin = client.order_calc_margin("sell", "GBPUSD", 0.2, 1.2500)
    assert abs(sell_margin - 0.2 * 1.2500 * 1000.0) < 1e-6

    # OrderType enum and int constants are accepted.
    assert abs(
        client.order_calc_margin(mb.OrderType.BUY, "EURUSD", 0.1, 1.0850) - buy_margin
    ) < 1e-6
    assert abs(client.order_calc_margin(0, "EURUSD", 0.1, 1.0850) - buy_margin) < 1e-6
    assert abs(client.order_calc_margin(1, "GBPUSD", 0.2, 1.2500) - sell_margin) < 1e-6

    # Non-market order types are rejected.
    for bad in [
        mb.OrderType.BUY_LIMIT,
        mb.OrderType.SELL_LIMIT,
        mb.OrderType.BUY_STOP,
        mb.OrderType.SELL_STOP,
        mb.OrderType.BUY_STOP_LIMIT,
        mb.OrderType.SELL_STOP_LIMIT,
        "buy_limit",
        2,
    ]:
        with pytest.raises((ValueError, mb.Mt5Error)):
            client.order_calc_margin(bad, "EURUSD", 0.1, 1.0850)

    client.shutdown()


def test_fake_pipe_order_calc_margin_async():
    async def run() -> None:
        aclient = testing.connect_fake_async()

        buy_margin = await aclient.order_calc_margin("buy", "EURUSD", 0.1, 1.0850)
        assert abs(buy_margin - 0.1 * 1.0850 * 1000.0) < 1e-6

        sell_margin = await aclient.order_calc_margin("sell", "GBPUSD", 0.2, 1.2500)
        assert abs(sell_margin - 0.2 * 1.2500 * 1000.0) < 1e-6

        bad_values: list[str | int] = ["buy_limit", 2]
        for bad in bad_values:
            with pytest.raises((ValueError, mb.Mt5Error)):
                await aclient.order_calc_margin(bad, "EURUSD", 0.1, 1.0850)

        await aclient.shutdown()

    asyncio.run(run())


def test_fake_pipe_order_calc_profit():
    client = testing.connect_fake()

    # Sync client: buy and sell market orders return deterministic profit.
    # Buy profit = (close - open) * volume * 100_000.
    buy_profit = client.order_calc_profit("buy", "EURUSD", 0.1, 1.0850, 1.0900)
    assert abs(buy_profit - (1.0900 - 1.0850) * 0.1 * 100_000.0) < 1e-6

    # Sell profit = -(close - open) * volume * 100_000.
    sell_profit = client.order_calc_profit("sell", "GBPUSD", 0.2, 1.2500, 1.2450)
    assert abs(sell_profit - (-(1.2450 - 1.2500) * 0.2 * 100_000.0)) < 1e-6

    # OrderType enum and int constants are accepted.
    assert abs(
        client.order_calc_profit(mb.OrderType.BUY, "EURUSD", 0.1, 1.0850, 1.0900)
        - buy_profit
    ) < 1e-6
    assert abs(
        client.order_calc_profit(0, "EURUSD", 0.1, 1.0850, 1.0900) - buy_profit
    ) < 1e-6
    assert abs(
        client.order_calc_profit(1, "GBPUSD", 0.2, 1.2500, 1.2450) - sell_profit
    ) < 1e-6

    # Non-market order types are rejected.
    for bad in [
        mb.OrderType.BUY_LIMIT,
        mb.OrderType.SELL_LIMIT,
        mb.OrderType.BUY_STOP,
        mb.OrderType.SELL_STOP,
        mb.OrderType.BUY_STOP_LIMIT,
        mb.OrderType.SELL_STOP_LIMIT,
        "buy_limit",
        2,
    ]:
        with pytest.raises((ValueError, mb.Mt5Error)):
            client.order_calc_profit(bad, "EURUSD", 0.1, 1.0850, 1.0900)

    client.shutdown()


def test_fake_pipe_order_calc_profit_async():
    async def run() -> None:
        aclient = testing.connect_fake_async()

        buy_profit = await aclient.order_calc_profit("buy", "EURUSD", 0.1, 1.0850, 1.0900)
        assert abs(buy_profit - (1.0900 - 1.0850) * 0.1 * 100_000.0) < 1e-6

        sell_profit = await aclient.order_calc_profit(
            "sell", "GBPUSD", 0.2, 1.2500, 1.2450
        )
        assert abs(sell_profit - (-(1.2450 - 1.2500) * 0.2 * 100_000.0)) < 1e-6

        bad_values: list[str | int] = ["buy_limit", 2]
        for bad in bad_values:
            with pytest.raises((ValueError, mb.Mt5Error)):
                await aclient.order_calc_profit(bad, "EURUSD", 0.1, 1.0850, 1.0900)

        await aclient.shutdown()

    asyncio.run(run())


def test_fake_pipe_order_check():
    client = testing.connect_fake()

    # Sync client: buy and sell market orders return deterministic check results.
    buy_check = client.order_check("buy", "EURUSD", 0.1, 1.0850)
    assert buy_check.retcode == 10009
    assert buy_check.balance == 10000.0
    assert buy_check.equity == 10000.0
    assert buy_check.profit == 0.0
    assert abs(buy_check.margin - 0.1 * 1.0850 * 1000.0) < 1e-6
    assert abs(buy_check.margin_free - (10000.0 - 0.1 * 1.0850 * 1000.0)) < 1e-6
    assert buy_check.comment == "OK"
    assert buy_check.is_ok()

    sell_check = client.order_check("sell", "GBPUSD", 0.2, 1.2500)
    assert sell_check.retcode == 10009
    assert abs(sell_check.margin - 0.2 * 1.2500 * 1000.0) < 1e-6
    assert sell_check.is_ok()

    # OrderType enum and int constants are accepted.
    assert client.order_check(mb.OrderType.BUY, "EURUSD", 0.1, 1.0850).retcode == 10009
    assert client.order_check(0, "EURUSD", 0.1, 1.0850).retcode == 10009
    assert client.order_check(1, "GBPUSD", 0.2, 1.2500).retcode == 10009

    # Non-market order types are rejected.
    for bad in [
        mb.OrderType.BUY_LIMIT,
        mb.OrderType.SELL_LIMIT,
        mb.OrderType.BUY_STOP,
        mb.OrderType.SELL_STOP,
        mb.OrderType.BUY_STOP_LIMIT,
        mb.OrderType.SELL_STOP_LIMIT,
        "buy_limit",
        2,
    ]:
        with pytest.raises((ValueError, mb.Mt5Error)):
            client.order_check(bad, "EURUSD", 0.1, 1.0850)

    client.shutdown()


def test_fake_pipe_order_check_async():
    async def run() -> None:
        aclient = testing.connect_fake_async()

        buy_check = await aclient.order_check("buy", "EURUSD", 0.1, 1.0850)
        assert buy_check.retcode == 10009
        assert abs(buy_check.margin - 0.1 * 1.0850 * 1000.0) < 1e-6
        assert buy_check.is_ok()

        sell_check = await aclient.order_check("sell", "GBPUSD", 0.2, 1.2500)
        assert sell_check.retcode == 10009
        assert abs(sell_check.margin - 0.2 * 1.2500 * 1000.0) < 1e-6
        assert sell_check.is_ok()

        bad_values: list[str | int] = ["buy_limit", 2]
        for bad in bad_values:
            with pytest.raises((ValueError, mb.Mt5Error)):
                await aclient.order_check(bad, "EURUSD", 0.1, 1.0850)

        await aclient.shutdown()

    asyncio.run(run())


def test_fake_pipe_book_get():
    client = testing.connect_fake()

    levels = client.book_get("EURUSD")
    assert isinstance(levels, list)
    assert len(levels) == 4

    # Bid levels: book_type=1, highest price first.
    assert levels[0].book_type == 1
    assert abs(levels[0].price - 1.08490) < 1e-6
    assert levels[0].volume == 10.0
    assert levels[0].volume_real == 10.0
    assert levels[1].book_type == 1
    assert abs(levels[1].price - 1.08480) < 1e-6
    assert levels[1].volume == 20.0

    # Ask levels: book_type=2, lowest price first.
    assert levels[2].book_type == 2
    assert abs(levels[2].price - 1.08510) < 1e-6
    assert levels[2].volume == 15.0
    assert levels[3].book_type == 2
    assert abs(levels[3].price - 1.08520) < 1e-6
    assert levels[3].volume == 25.0

    client.shutdown()


def test_fake_pipe_book_get_async():
    async def run() -> None:
        aclient = testing.connect_fake_async()

        levels = await aclient.book_get("EURUSD")
        assert isinstance(levels, list)
        assert len(levels) == 4
        assert levels[0].book_type == 1
        assert abs(levels[0].price - 1.08490) < 1e-6
        assert levels[0].volume == 10.0

        await aclient.shutdown()

    asyncio.run(run())


def test_fake_pipe_kill_switch_status_disabled_by_default():
    client = testing.connect_fake()

    status = client.kill_switch_status()
    assert isinstance(status, mb.KillSwitchStatus)
    assert status.state == mb.KillSwitchState.Disabled
    assert status.orders_blocked == 0
    assert status.reason == ""
    assert not status.is_blocking()

    client.shutdown()


def test_fake_pipe_kill_switch_enable_and_block():
    client = testing.connect_fake()

    # Enable the kill switch.
    client.kill_switch_set(mb.KillSwitchState.Enabled, "manual test")

    status = client.kill_switch_status()
    assert status.state == mb.KillSwitchState.Enabled
    assert status.reason == "manual test"
    assert status.is_blocking()

    # Order send should be blocked by the kill switch.
    with pytest.raises(mb.Mt5Error):
        client.order_send("EURUSD", "buy", 0.1, 0.0, sl=1.0800)

    # Blocked order count should be 1.
    status = client.kill_switch_status()
    assert status.orders_blocked == 1

    # Disable again.
    client.kill_switch_set(mb.KillSwitchState.Disabled, "cleared")
    status = client.kill_switch_status()
    assert status.state == mb.KillSwitchState.Disabled
    assert status.orders_blocked == 1  # counter is cumulative
    assert not status.is_blocking()

    client.shutdown()


def test_fake_pipe_kill_switch_trip_blocks():
    client = testing.connect_fake()

    client.kill_switch_set(mb.KillSwitchState.Tripped, "risk breach")

    status = client.kill_switch_status()
    assert status.state == mb.KillSwitchState.Tripped
    assert status.reason == "risk breach"
    assert status.is_blocking()

    with pytest.raises(mb.Mt5Error):
        client.order_send("EURUSD", "buy", 0.1, 0.0, sl=1.0800)

    status = client.kill_switch_status()
    assert status.orders_blocked == 1

    client.shutdown()


def test_fake_pipe_kill_switch_status_async():
    async def run() -> None:
        aclient = testing.connect_fake_async()

        status = await aclient.kill_switch_status()
        assert status.state == mb.KillSwitchState.Disabled
        assert status.orders_blocked == 0

        await aclient.kill_switch_set(mb.KillSwitchState.Enabled, "async test")
        status = await aclient.kill_switch_status()
        assert status.state == mb.KillSwitchState.Enabled
        assert status.reason == "async test"
        assert status.is_blocking()

        await aclient.kill_switch_set(mb.KillSwitchState.Disabled, "")
        status = await aclient.kill_switch_status()
        assert status.state == mb.KillSwitchState.Disabled

        await aclient.shutdown()

    asyncio.run(run())


def test_fake_pipe_kill_switch_state_enum():
    # KillSwitchState enum values (pyclass enum).
    assert mb.KillSwitchState.Disabled == 0
    assert mb.KillSwitchState.Enabled == 1
    assert mb.KillSwitchState.Tripped == 2
    assert int(mb.KillSwitchState.Disabled) == 0
    assert int(mb.KillSwitchState.Enabled) == 1
    assert int(mb.KillSwitchState.Tripped) == 2


def test_fake_pipe_compat_initialize_and_shutdown():
    import mt5_bridge_py as mb
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    assert compat._client is not None  # noqa: SLF001
    compat.shutdown()
    assert compat._client is None  # noqa: SLF001


def test_fake_pipe_compat_symbol_info():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    info = compat.symbol_info("EURUSD")
    assert info.name == "EURUSD"
    assert info.bid > 0
    assert info.ask > 0
    compat.shutdown()


def test_fake_pipe_compat_symbols_get():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    symbols = compat.symbols_get("*USD*")
    assert len(symbols) > 0
    assert any(s.name == "EURUSD" for s in symbols)
    compat.shutdown()


def test_fake_pipe_compat_copy_rates_from_pos():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    rates = compat.copy_rates_from_pos("EURUSD", mb.TIMEFRAME_H1, 0, 10)
    assert len(rates) == 10
    assert rates[0].time > 0
    assert rates[0].open > 0
    compat.shutdown()


def test_fake_pipe_compat_positions_get():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    positions = compat.positions_get(symbol="EURUSD")
    assert isinstance(positions, list)
    compat.shutdown()


def test_fake_pipe_compat_order_send_dict():
    import mt5_bridge_py as mb
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    result = compat.order_send(
        {
            "action": compat.TRADE_ACTION_DEAL,
            "type": mb.ORDER_TYPE_BUY,
            "symbol": "EURUSD",
            "volume": 0.1,
            "price": 1.0850,
            "sl": 1.0800,
            "tp": 1.0900,
            "comment": "compat test",
        }
    )
    assert result.retcode == 10009  # TRADE_RETCODE_DONE
    compat.shutdown()


def test_fake_pipe_compat_order_check_dict():
    import mt5_bridge_py as mb
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    check = compat.order_check(
        {
            "action": compat.TRADE_ACTION_DEAL,
            "type": mb.ORDER_TYPE_BUY,
            "symbol": "EURUSD",
            "volume": 0.1,
            "price": 1.0850,
        }
    )
    assert check.is_ok()
    compat.shutdown()


def test_fake_pipe_compat_account_info():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    info = compat.account_info()
    assert info.login > 0
    assert info.balance > 0
    compat.shutdown()


def test_fake_pipe_compat_terminal_info():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    info = compat.terminal_info()
    assert info.connected
    compat.shutdown()


def test_fake_pipe_compat_version():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    ver = compat.version()
    assert ver.build > 0
    compat.shutdown()


def test_fake_pipe_compat_order_calc_margin_profit():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    margin = compat.order_calc_margin(mb.ORDER_TYPE_BUY, "EURUSD", 0.1, 1.0850)
    assert margin > 0
    profit = compat.order_calc_profit(mb.ORDER_TYPE_BUY, "EURUSD", 0.1, 1.0850, 1.0950)
    assert profit > 0
    compat.shutdown()


def test_fake_pipe_compat_calculate_lot_size():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)

    # EURUSD fake symbol: point=0.00001, tick_value=1.0, tick_size=0.00001,
    # lot_step=0.01, min=0.01, max=100.0
    # risk_amount = 10000 * 1% = 100; stop_distance_points = 0.0050 / 0.00001 = 500;
    # point_value_per_lot = 1.0; lot_raw = 100 / (500 * 1.0) = 0.2
    lot = compat.calculate_lot_size("EURUSD", 1.0, 0.0050, 10_000.0)
    assert abs(lot - 0.2) < 1e-9

    # Double the risk -> double the lot
    lot2 = compat.calculate_lot_size("EURUSD", 2.0, 0.0050, 10_000.0)
    assert abs(lot2 - 0.4) < 1e-9

    # Double the stop distance -> half the lot
    lot3 = compat.calculate_lot_size("EURUSD", 1.0, 0.0100, 10_000.0)
    assert abs(lot3 - 0.1) < 1e-9

    # Invalid inputs return 0.0
    assert compat.calculate_lot_size("EURUSD", 0.0, 0.0050, 10_000.0) == 0.0
    assert compat.calculate_lot_size("EURUSD", 1.0, 0.0, 10_000.0) == 0.0
    assert compat.calculate_lot_size("EURUSD", 1.0, 0.0050, 0.0) == 0.0

    compat.shutdown()


def test_fake_pipe_compat_book_get():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)

    levels = compat.book_get("EURUSD")
    assert isinstance(levels, list)
    assert len(levels) == 4
    assert levels[0]["book_type"] == 1
    assert abs(levels[0]["price"] - 1.08490) < 1e-6
    assert levels[0]["volume"] == 10.0
    assert levels[0]["volume_real"] == 10.0

    compat.shutdown()


def test_fake_pipe_compat_copy_rates_np():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    arr = compat.copy_rates_np("EURUSD", mb.TIMEFRAME_H1, 0, 10)
    assert arr is not None
    compat.shutdown()


def test_fake_pipe_compat_copy_rates_from_pos_np():
    from mt5_bridge_py import compat
    from mt5_bridge_py import testing

    client = testing.connect_fake()
    compat.initialize(client=client)
    arr = compat.copy_rates_from_pos_np("EURUSD", mb.TIMEFRAME_H1, 0, 10)
    assert arr is not None
    compat.shutdown()


def test_fake_pipe_compat_not_initialized():
    from mt5_bridge_py import compat

    # Ensure we're not initialized
    compat.shutdown()
    try:
        compat.symbol_info("EURUSD")
        assert False, "should have raised RuntimeError"
    except RuntimeError:
        pass


def test_fake_pipe_numpy_and_namedtuples():
    import array
    import sys

    import numpy as np

    bar_fields = ("time", "open", "high", "low", "close", "volume")
    rate_fields = (
        "time",
        "open",
        "high",
        "low",
        "close",
        "tick_volume",
        "spread",
        "real_volume",
    )
    tick_fields = (
        "symbol",
        "time_msc",
        "time",
        "bid",
        "ask",
        "last",
        "volume",
        "volume_real",
        "flags",
        "event_seq",
    )

    client = testing.connect_fake()
    bars = client.copy_bars("EURUSD", "H1", 1_700_000_000, 1_700_010_000)
    bars_np = client.copy_bars_np("EURUSD", mb.Timeframe.H1, 1_700_000_000, 1_700_010_000)
    assert isinstance(bars_np, np.ndarray)
    assert bars_np.dtype.names == bar_fields
    assert bars_np.dtype.itemsize == 48
    assert bars_np.dtype.fields["time"][1] == 0
    assert bars_np.dtype.fields["volume"][1] == 40
    assert bars_np.flags.writeable is True
    assert len(bars_np) == len(bars) >= 1
    for row, bar in zip(bars_np, bars):
        assert int(row["time"]) == bar.time
        for field in ("open", "high", "low", "close", "volume"):
            assert float(row[field]) == getattr(bar, field)

    rates = client.copy_rates("EURUSD", "M5", 1_700_000_000, 1_700_010_000)
    rates_np = client.copy_rates_np("EURUSD", mb.TIMEFRAME_M5, 1_700_000_000, 1_700_010_000)
    assert isinstance(rates_np, np.ndarray)
    assert rates_np.dtype.names == rate_fields
    assert rates_np.dtype.itemsize == 60
    for field, offset in {
        "time": 0,
        "open": 8,
        "high": 16,
        "low": 24,
        "close": 32,
        "tick_volume": 40,
        "spread": 48,
        "real_volume": 52,
    }.items():
        assert rates_np.dtype.fields[field][1] == offset
    assert len(rates_np) == len(rates) >= 1
    for row, rate in zip(rates_np, rates):
        assert int(row["time"]) == rate.time
        for field in ("open", "high", "low", "close"):
            assert float(row[field]) == getattr(rate, field)
        assert int(row["tick_volume"]) == rate.tick_volume
        assert int(row["spread"]) == rate.spread
        assert int(row["real_volume"]) == rate.real_volume

    chunked_np = client.copy_rates_chunked_np("EURUSD", "M5", 1_700_000_000, 1_700_010_000, chunk_bars=100)
    assert isinstance(chunked_np, np.ndarray)
    assert chunked_np.dtype == rates_np.dtype
    assert len(chunked_np) == len(rates)
    assert np.array_equal(chunked_np, rates_np)

    detailed = client.copy_rates_chunked_detailed("EURUSD", "M5", 1_700_000_000, 1_700_010_000)
    detailed_np = detailed.to_numpy()
    assert isinstance(detailed_np, np.ndarray)
    assert detailed_np.dtype == rates_np.dtype
    assert np.array_equal(detailed_np, rates_np)
    cols = detailed.to_columns()
    assert isinstance(cols, dict)
    assert tuple(cols) == rate_fields
    assert all(isinstance(column, array.array) for column in cols.values())
    assert len(cols["time"]) == len(detailed.rates)
    for field in rate_fields:
        assert list(cols[field]) == [getattr(r, field) for r in detailed.rates]

    # Arrow / pandas export.
    pa = pytest.importorskip("pyarrow")
    pandas = pytest.importorskip("pandas")

    tbl = detailed.to_arrow()
    assert isinstance(tbl, pa.Table)
    assert tbl.num_rows == len(detailed.rates)
    assert tuple(tbl.column_names) == rate_fields
    assert tbl.schema.field("time").type == pa.int64()
    assert tbl.schema.field("spread").type == pa.int32()
    assert tbl.column("close").to_pylist() == [r.close for r in detailed.rates]

    df = detailed.to_pandas()
    assert isinstance(df, pandas.DataFrame)
    assert len(df) == len(detailed.rates)
    assert tuple(df.columns) == rate_fields
    assert df["spread"].dtype == "int32"

    # Module-level converters.
    rates = detailed.rates
    tbl_rates = mb.rates_to_arrow(rates)
    assert isinstance(tbl_rates, pa.Table)
    assert tbl_rates.num_rows == len(rates)

    empty_rates = mb.rates_to_arrow([])
    assert empty_rates.num_rows == 0

    ticks = client.copy_ticks_from("EURUSD", 1_700_000_000, 5, mb.COPY_TICKS_ALL)
    tbl_ticks = mb.ticks_to_arrow(ticks)
    assert isinstance(tbl_ticks, pa.Table)
    assert tbl_ticks.num_rows == len(ticks)
    assert tbl_ticks.column_names == [
        "symbol",
        "time_msc",
        "time",
        "bid",
        "ask",
        "last",
        "volume",
        "volume_real",
        "flags",
        "event_seq",
    ]
    assert tbl_ticks.column("symbol").to_pylist() == [t.symbol for t in ticks]
    assert tbl_ticks.column("volume_real").to_pylist() == [t.volume_real for t in ticks]

    empty_ticks = mb.ticks_to_arrow([])
    assert empty_ticks.num_rows == 0

    # Per-record namedtuple conversions.
    bar = bars[0]
    bar_nt = bar.as_namedtuple()
    assert bar_nt._fields == bar_fields
    assert tuple(bar_nt) == (
        bar.time,
        bar.open,
        bar.high,
        bar.low,
        bar.close,
        bar.volume,
    )

    rate = rates[0]
    rate_nt = rate.as_namedtuple()
    assert rate_nt._fields == rate_fields
    assert tuple(rate_nt) == (
        rate.time,
        rate.open,
        rate.high,
        rate.low,
        rate.close,
        rate.tick_volume,
        rate.spread,
        rate.real_volume,
    )

    tick = client.symbol_tick("EURUSD")
    tick_nt = tick.as_namedtuple()
    assert tick_nt._fields == tick_fields
    assert tuple(tick_nt) == (
        tick.symbol,
        tick.time_msc,
        tick.time,
        tick.bid,
        tick.ask,
        tick.last,
        tick.volume,
        tick.volume_real,
        tick.flags,
        tick.event_seq,
    )

    tick_event = mb.TickEvent(
        symbol="EURUSD",
        time_msc=1_700_000_000_123,
        time=1_700_000_000,
        bid=1.08,
        ask=1.0802,
        last=1.0801,
        volume=7,
        flags=2,
        event_seq=9,
    )
    tick_event_nt = tick_event.as_namedtuple()
    assert tick_event_nt._fields == tick_fields
    assert tuple(tick_event_nt) == (
        "EURUSD",
        1_700_000_000_123,
        1_700_000_000,
        1.08,
        1.0802,
        1.0801,
        7,
        0.0,
        2,
        9,
    )

    # Verify fallback to typed column arrays when numpy cannot be imported.
    saved_numpy = sys.modules.get("numpy")
    sys.modules["numpy"] = None
    try:
        bars_fb = client.copy_bars_np("EURUSD", "H1", 1_700_000_000, 1_700_010_000)
        assert isinstance(bars_fb, dict)
        assert tuple(bars_fb) == bar_fields
        assert all(isinstance(column, array.array) for column in bars_fb.values())
        assert bars_fb["time"].typecode == "q"
        assert bars_fb["open"].typecode == "d"
        assert bars_fb["volume"].typecode == "d"
        for field in bar_fields:
            assert list(bars_fb[field]) == [getattr(bar, field) for bar in bars]

        rates_fb = client.copy_rates_np("EURUSD", "M5", 1_700_000_000, 1_700_010_000)
        assert isinstance(rates_fb, dict)
        assert tuple(rates_fb) == rate_fields
        assert all(isinstance(column, array.array) for column in rates_fb.values())
        assert rates_fb["time"].typecode == "q"
        assert rates_fb["open"].typecode == "d"
        assert rates_fb["tick_volume"].typecode == "q"
        assert rates_fb["spread"].typecode == "i"
        for field in rate_fields:
            assert list(rates_fb[field]) == [getattr(rate, field) for rate in rates]

        chunked_fb = client.copy_rates_chunked_np(
            "EURUSD", "M5", 1_700_000_000, 1_700_010_000, chunk_bars=100
        )
        assert isinstance(chunked_fb, dict)
        assert tuple(chunked_fb) == rate_fields
        assert len(chunked_fb["time"]) == len(rates)
        assert list(chunked_fb["real_volume"]) == [r.real_volume for r in rates]

        detailed_fb = detailed.to_numpy()
        assert isinstance(detailed_fb, dict)
        assert tuple(detailed_fb) == rate_fields
        assert list(detailed_fb["close"]) == [r.close for r in detailed.rates]

        cols_fallback = detailed.to_columns()
        assert isinstance(cols_fallback, dict)
        assert tuple(cols_fallback) == rate_fields
        assert all(isinstance(column, array.array) for column in cols_fallback.values())
        assert list(cols_fallback["time"]) == [r.time for r in detailed.rates]

        assert bars[0].as_namedtuple()._fields == bar_fields
        assert rates[0].as_namedtuple()._fields == rate_fields
        assert tick.as_namedtuple()._fields == tick_fields
        assert tick_event.as_namedtuple()._fields == tick_fields
    finally:
        if saved_numpy is not None:
            sys.modules["numpy"] = saved_numpy
        else:
            sys.modules.pop("numpy", None)

    client.shutdown()

    async def run_async():
        aclient = testing.connect_fake_async()
        abars = await aclient.copy_bars("EURUSD", mb.Timeframe.H1, 1_700_000_000, 1_700_010_000)
        abars_np = await aclient.copy_bars_np("EURUSD", mb.Timeframe.H1, 1_700_000_000, 1_700_010_000)
        assert isinstance(abars_np, np.ndarray)
        assert abars_np.dtype.names == bar_fields
        assert np.array_equal(abars_np, bars_np)

        arates = await aclient.copy_rates("EURUSD", mb.Timeframe.M5, 1_700_000_000, 1_700_010_000)
        arates_np = await aclient.copy_rates_np("EURUSD", mb.Timeframe.M5, 1_700_000_000, 1_700_010_000)
        assert isinstance(arates_np, np.ndarray)
        assert arates_np.dtype.names == rate_fields
        assert len(arates_np) == len(arates)
        assert np.array_equal(arates_np, rates_np)

        achunked_np = await aclient.copy_rates_chunked_np(
            "EURUSD", "M5", 1_700_000_000, 1_700_010_000
        )
        assert isinstance(achunked_np, np.ndarray)
        assert np.array_equal(achunked_np, arates_np)

        adetailed = await aclient.copy_rates_chunked_detailed(
            "EURUSD", "M5", 1_700_000_000, 1_700_010_000
        )
        adetailed_np = adetailed.to_numpy()
        assert isinstance(adetailed_np, np.ndarray)
        assert np.array_equal(adetailed_np, arates_np)
        adetailed_columns = adetailed.to_columns()
        assert isinstance(adetailed_columns, dict)
        assert tuple(adetailed_columns) == rate_fields

        saved_numpy = sys.modules.get("numpy")
        sys.modules["numpy"] = None
        try:
            abars_fb = await aclient.copy_bars_np(
                "EURUSD", mb.Timeframe.H1, 1_700_000_000, 1_700_010_000
            )
            assert isinstance(abars_fb, dict)
            assert tuple(abars_fb) == bar_fields
            assert len(abars_fb["time"]) == len(abars)

            arates_fb = await aclient.copy_rates_np(
                "EURUSD", mb.Timeframe.M5, 1_700_000_000, 1_700_010_000
            )
            assert isinstance(arates_fb, dict)
            assert tuple(arates_fb) == rate_fields
            assert len(arates_fb["time"]) == len(arates)

            achunked_fb = await aclient.copy_rates_chunked_np(
                "EURUSD", "M5", 1_700_000_000, 1_700_010_000
            )
            assert isinstance(achunked_fb, dict)
            assert tuple(achunked_fb) == rate_fields
            assert len(achunked_fb["time"]) == len(arates)

            adetailed_fb = adetailed.to_numpy()
            assert isinstance(adetailed_fb, dict)
            assert tuple(adetailed_fb) == rate_fields
            assert len(adetailed_fb["time"]) == len(adetailed.rates)
        finally:
            if saved_numpy is not None:
                sys.modules["numpy"] = saved_numpy
            else:
                sys.modules.pop("numpy", None)
        await aclient.shutdown()

    asyncio.run(run_async())


def test_session_state_stream_disconnect_and_async_client():
    client = testing.connect_fake()
    try:
        assert client.session_state() == mb.LifecycleState.Ready
        assert client.is_ready() is True
        assert client.is_session_ready() is True

        stream = client.session_state_stream()
        assert stream.current == mb.LifecycleState.Ready
        assert stream.latest() == mb.LifecycleState.Ready
        assert stream.try_recv() is None

        client.wait_ready(timeout_ms=1000)
        stream.wait_ready(timeout_ms=1000)

        disc = client.subscribe_disconnect()
        assert disc.try_recv() is False
        assert disc.recv(timeout_ms=10) is False
        assert "DisconnectSubscription" in repr(disc)
        assert "SessionStateStream" in repr(stream)

        client.shutdown()
        assert client.session_state() == mb.LifecycleState.Stopped
        assert client.is_ready() is False
        assert client.is_session_ready() is False
        assert stream.current == mb.LifecycleState.Stopped
        assert stream.recv(timeout_ms=1000) == mb.LifecycleState.Stopped
        assert stream.try_recv() is None
        assert disc.recv(timeout_ms=1000) is True
        assert disc.try_recv() is False
    finally:
        client.shutdown()

    # Pipe-side disconnect transitions the session to Degraded and notifies subscribers.
    client2 = testing.connect_fake(disconnect_on_order_send=True)
    try:
        disc2 = client2.subscribe_disconnect()
        state2 = client2.session_state_stream()
        try:
            client2.order_send("EURUSD", "buy", 0.1, 0.0, sl=1.0800, magic=42)
        except mb.ExecutionUnknown:
            pass
        else:
            raise AssertionError("expected ExecutionUnknown on pipe disconnect")
        assert client2.session_state() == mb.LifecycleState.Degraded
        assert client2.is_ready() is False
        assert state2.current == mb.LifecycleState.Degraded
        assert state2.recv(timeout_ms=1000) == mb.LifecycleState.Degraded
        assert disc2.recv(timeout_ms=1000) is True
    finally:
        client2.shutdown()
    assert client2.session_state() == mb.LifecycleState.Stopped

    async def run_async():
        aclient = testing.connect_fake_async()
        try:
            assert aclient.session_state() == mb.LifecycleState.Ready
            assert aclient.is_session_ready() is True
            astream = aclient.session_state_stream()
            assert astream.current == mb.LifecycleState.Ready
            assert astream.latest() == mb.LifecycleState.Ready
            assert astream.try_recv() is None
            await aclient.wait_ready(timeout_ms=1000)
            await astream.wait_ready(timeout_ms=1000)
            assert await astream.recv(timeout_ms=10) is None

            adisc = aclient.subscribe_disconnect()
            assert adisc.try_recv() is False
            assert await adisc.recv(timeout_ms=10) is False
            assert "AsyncDisconnectSubscription" in repr(adisc)
            assert "AsyncSessionStateStream" in repr(astream)

            await aclient.shutdown()
            assert aclient.session_state() == mb.LifecycleState.Stopped
            assert aclient.is_ready() is False
            assert await astream.recv(timeout_ms=1000) == mb.LifecycleState.Stopped
            assert await adisc.recv(timeout_ms=1000) is True
            assert adisc.try_recv() is False
        finally:
            await aclient.shutdown()

    asyncio.run(run_async())


def test_session_config_validation_and_reconnecting_client_operations():
    cfg = mb.SessionConfig()
    assert cfg.initial_backoff_ms == 100
    assert cfg.max_backoff_ms == 10_000
    assert cfg.backoff_factor == 2.0
    assert cfg.max_reconnect_attempts is None
    assert "SessionConfig(initial_backoff_ms=100" in repr(cfg)

    custom = mb.SessionConfig(
        initial_backoff_ms=25,
        max_backoff_ms=250,
        backoff_factor=1.5,
        max_reconnect_attempts=4,
    )
    assert custom.initial_backoff_ms == 25
    assert custom.max_reconnect_attempts == 4

    for kwargs in (
        {"initial_backoff_ms": 0},
        {"initial_backoff_ms": 100, "max_backoff_ms": 50},
        {"backoff_factor": 0.5},
        {"backoff_factor": float("nan")},
    ):
        try:
            mb.SessionConfig(**kwargs)
        except ValueError:
            pass
        else:
            raise AssertionError(f"expected ValueError for {kwargs}")

    try:
        mb.ReconnectingClient.connect_fake(initial_backoff_ms=0)
    except ValueError:
        pass
    else:
        raise AssertionError("expected ValueError for invalid reconnect config")

    async def run_async():
        rc = mb.ReconnectingClient.connect_fake(
            strategy_magic=77,
            config=mb.SessionConfig(
                initial_backoff_ms=20,
                max_backoff_ms=100,
                backoff_factor=2.0,
            ),
        )
        try:
            assert rc.strategy_magic == 77
            await rc.wait_ready(timeout_ms=2000)
            assert rc.state() == mb.LifecycleState.Ready
            assert rc.lifecycle_state() == mb.LifecycleState.Ready
            assert rc.session_state() == mb.LifecycleState.Ready
            assert rc.is_ready() is True
            assert rc.is_session_ready() is True
            assert "ReconnectingClient(" in repr(rc)

            stream = rc.session_state_stream()
            assert "AsyncSessionStateStream" in repr(stream)
            assert stream.current == mb.LifecycleState.Ready
            assert stream.latest() == mb.LifecycleState.Ready
            assert stream.try_recv() is None
            await stream.wait_ready(timeout_ms=1000)
            assert rc.state_stream().current == mb.LifecycleState.Ready

            await rc.ping()
            acct = await rc.account_info()
            assert acct.balance == 10_000.0
            term = await rc.terminal_info()
            assert term.build == 4620
            assert term.server_time_convention == "new_york_dst"
            assert term.server_utc_offset_seconds == 10800
            assert term.convert_to_utc is True

            ver = await rc.version()
            assert ver.build == 4620
            assert ver.mql_build == 4620
            assert ver.release_date == "Dec 19 2026"

            assert await rc.positions() == []
            assert await rc.pending_orders() == []
            assert await rc.deals(0, 2_000_000_000) == []

            rates = await rc.copy_rates("EURUSD", "M1", 1_700_000_040, 1_700_000_280)
            assert len(rates) == 5
            assert rates[0].time == 1_700_000_040

            tracked = await rc.submit_order(
                "EURUSD", "buy", 0.1, sl=1.0800, client_order_id="rc-1"
            )
            assert tracked.state == mb.OrderState.Filled
            assert tracked.magic == 77
            assert tracked.order_ticket > 0
            positions = await rc.positions()
            assert len(positions) == 1
            assert positions[0].magic == 77

            report = await rc.reconcile()
            assert len(report.positions) == 1
            book = await rc.position_book()
            assert "PositionBook(open=1" in repr(book)
            assert len(book.open_positions) == 1
            assert len(book.closed_positions) == 0
            assert book.has_unknown is False
            bp = book.open_positions[0]
            ticket = bp.position_ticket
            assert ticket == tracked.order_ticket
            assert bp.magic == 77
            assert bp.symbol == "EURUSD"
            assert bp.direction == "buy"
            assert abs(bp.volume - 0.1) < 1e-9
            assert bp.state == "open"
            assert abs(bp.stop_loss - 1.0800) < 1e-9
            assert bp.deals == []
            assert abs(bp.average_entry_price - bp.entry_price) < 1e-9
            assert bp.realized_profit == 0.0
            assert "BookPosition(ticket=" in repr(bp)
            assert book.get(ticket) is not None
            assert book.get(ticket).position_ticket == ticket
            assert book.get(999_999) is None

            mod = await rc.modify_order(ticket, 77, "set", 1.0750, "set", 1.0950)
            assert mod.retcode == 10009
            book = await rc.position_book()
            assert abs(book.get(ticket).stop_loss - 1.0750) < 1e-9
            assert abs(book.get(ticket).take_profit - 1.0950) < 1e-9
            mod2 = await rc.order_modify(ticket, "set", 1.0760, "keep", 0.0)
            assert mod2.retcode == 10009
            book = await rc.position_book()
            assert abs(book.get(ticket).stop_loss - 1.0760) < 1e-9
            assert abs(book.get(ticket).take_profit - 1.0950) < 1e-9

            close = await rc.close_position(ticket)
            assert close.retcode == 10009
            book = await rc.position_book()
            assert book.get(ticket).state == "closing"

            rc.register_tick_subscription("EURUSD")
            rc.register_trade_subscription()
            rc.register_book_subscription("EURUSD")
            rc.register_bars_subscription("EURUSD", "M1")
            rc.unregister_tick_subscription("EURUSD")
            rc.unregister_trade_subscription()
            rc.unregister_book_subscription("EURUSD")
            rc.unregister_bars_subscription("EURUSD", "M1")

            sub = rc.subscribe_conflated_ticks("EURUSD")
            assert sub.symbol == "EURUSD"
            assert "ConflatedTickSubscription(symbol=EURUSD)" in repr(sub)
            assert sub.latest() is None
            assert sub.try_recv() is None

            def make_tick(seq: int, bid: float) -> mb.PyTick:
                t = mb.PyTick()
                t.symbol = "EURUSD"
                t.time = seq
                t.time_msc = seq * 1000
                t.bid = bid
                t.ask = bid + 0.0002
                t.last = bid
                t.volume = 10
                return t

            for seq in range(1, 51):
                rc.dispatch_tick(make_tick(seq, 1.0800 + seq * 0.0001))
            latest = sub.latest()
            assert latest is not None
            assert latest.time == 50
            assert abs(latest.bid - (1.0800 + 50 * 0.0001)) < 1e-9
            # The next receive returns only the freshest conflated tick, not a backlog.
            tick = await sub.recv(timeout_ms=1000)
            assert tick is not None and tick.time == 50
            assert sub.try_recv() is None
            assert await sub.recv(timeout_ms=10) is None

            rc.dispatch_tick(make_tick(51, 1.0851))
            async for tick in sub:
                assert tick.time == 51
                break
        finally:
            await rc.shutdown()
        assert rc.state() == mb.LifecycleState.Stopped
        await rc.shutdown()

    asyncio.run(run_async())


def test_reconnecting_client_recovers_after_pipe_disconnect():
    async def run_async():
        rc = testing.connect_fake_reconnecting(
            strategy_magic=55,
            disconnect_on_order_send=True,
            execute_before_disconnect=True,
            initial_backoff_ms=20,
            max_backoff_ms=80,
            backoff_factor=2.0,
        )
        try:
            await rc.wait_ready(timeout_ms=2000)
            stream = rc.state_stream()
            assert stream.current == mb.LifecycleState.Ready

            async def collect_until_reconnected():
                seen = []
                loop = asyncio.get_running_loop()
                deadline = loop.time() + 5.0
                while loop.time() < deadline:
                    remaining = deadline - loop.time()
                    state = await stream.recv(timeout_ms=max(1, int(remaining * 1000)))
                    if state is None:
                        break
                    seen.append(state)
                    if (
                        mb.LifecycleState.Degraded in seen
                        and seen[-1] == mb.LifecycleState.Ready
                    ):
                        return seen
                raise AssertionError(f"did not observe reconnect, saw {seen}")

            collector = asyncio.create_task(collect_until_reconnected())
            await asyncio.sleep(0)
            try:
                await rc.submit_order(
                    "EURUSD", "buy", 0.1, sl=1.0800, client_order_id="rc-dc"
                )
            except mb.ExecutionUnknown:
                pass
            else:
                raise AssertionError("expected ExecutionUnknown on pipe disconnect")

            seen = await asyncio.wait_for(collector, 6.0)
            assert mb.LifecycleState.Degraded in seen
            assert seen[-1] == mb.LifecycleState.Ready
            assert rc.is_ready() is True
            acct = await rc.account_info()
            assert acct.balance == 10_000.0
            # Reconnected fake server starts with fresh state.
            assert await rc.positions() == []
        finally:
            await rc.shutdown()
        assert rc.state() == mb.LifecycleState.Stopped

    asyncio.run(run_async())


def test_wal_store_roundtrip_and_verify():
    import tempfile
    import os

    with tempfile.NamedTemporaryFile(suffix=".wal", delete=False) as f:
        wal_path = f.name
    try:
        config = mb.WalConfig()
        assert config.max_wal_entries == 2000
        assert config.max_wal_bytes == 5 * 1024 * 1024
        assert config.sync_intent is True
        assert config.migrate_legacy_json is True

        # Builder-style mutation via setters
        config.max_wal_entries = 100
        config.sync_intent = False
        assert config.max_wal_entries == 100
        assert config.sync_intent is False

        store = mb.WalOrderStore(wal_path, config)

        # Empty store verifies cleanly and loads nothing
        report = store.verify()
        assert report.valid is True
        assert report.discarded_bytes == 0
        assert store.load() == []

        # Create an order via OrderManager, then journal it to WAL
        client = testing.connect_fake(balance=10_000.0, equity=10_000.0, currency="USD")
        om = mb.OrderManager(77)
        created = om.submit_order(
            client, "EURUSD", "buy", 0.5, 1.0850, sl=1.0800, tp=1.0900,
            client_order_id="wal-cid-1",
        )
        assert created.client_order_id == "wal-cid-1"
        assert created.state == mb.OrderState.Filled

        store.record_intent(created)
        store.flush()

        loaded = store.load()
        assert len(loaded) == 1
        assert loaded[0].client_order_id == "wal-cid-1"
        assert loaded[0].symbol == "EURUSD"
        assert loaded[0].state == mb.OrderState.Filled
        assert loaded[0].magic == 77

        report = store.verify()
        assert report.valid is True
        assert report.entries_count == 1

        # Save/load snapshot with two orders
        created2 = om.submit_order(
            client, "GBPUSD", "sell", 0.2, 1.2500, sl=1.2550, tp=1.2450,
            client_order_id="wal-cid-2",
        )
        store.save([created, created2])

        loaded = store.load()
        assert len(loaded) == 2
        cids = {o.client_order_id for o in loaded}
        assert cids == {"wal-cid-1", "wal-cid-2"}

        # Prune wal-cid-1, keep wal-cid-2
        store.prune(["wal-cid-2"])
        loaded = store.load()
        assert len(loaded) == 1
        assert loaded[0].client_order_id == "wal-cid-2"

        client.shutdown()
    finally:
        os.unlink(wal_path)
        snap_path = wal_path.replace(".wal", ".snap")
        if os.path.exists(snap_path):
            os.unlink(snap_path)


def test_wal_verify_report_fields():
    import tempfile
    import os

    with tempfile.NamedTemporaryFile(suffix=".wal", delete=False) as f:
        wal_path = f.name
    try:
        store = mb.WalOrderStore(wal_path)
        report = store.verify()
        assert isinstance(report.valid, bool)
        assert isinstance(report.valid_end, int)
        assert isinstance(report.file_len, int)
        assert isinstance(report.discarded_bytes, int)
        assert isinstance(report.entries_count, int)
        assert report.valid is True
        assert report.valid_end == report.file_len
    finally:
        os.unlink(wal_path)
        snap_path = wal_path.replace(".wal", ".snap")
        if os.path.exists(snap_path):
            os.unlink(snap_path)


def test_reconnecting_client_priority_queues_accept_concurrent_operations():
    async def run_async():
        rc = testing.connect_fake_reconnecting(strategy_magic=88)
        try:
            await rc.wait_ready(timeout_ms=2000)
            results = await asyncio.gather(
                rc.account_info(),
                rc.terminal_info(),
                rc.copy_rates("EURUSD", "M1", 1_700_000_040, 1_700_000_280),
                rc.submit_order(
                    "EURUSD", "buy", 0.1, sl=1.0800, client_order_id="prio-1"
                ),
                rc.submit_order(
                    "GBPUSD", "buy", 0.2, sl=1.2500, client_order_id="prio-2"
                ),
                rc.reconcile(),
            )
            acct, term, rates, created1, created2, report = results
            assert acct.balance == 10_000.0
            assert term.build == 4620
            assert len(rates) == 5
            assert created1.state == mb.OrderState.Filled
            assert created2.state == mb.OrderState.Filled
            assert len(await rc.positions()) == 2
            assert len(await rc.pending_orders()) == 0
            assert report is not None

            await rc.reconcile()
            book = await rc.position_book()
            assert "PositionBook(open=2" in repr(book)
            assert {p.symbol for p in book.open_positions} == {"EURUSD", "GBPUSD"}
            assert {p.magic for p in book.open_positions} == {88}
        finally:
            await rc.shutdown()
        assert rc.state() == mb.LifecycleState.Stopped

    asyncio.run(run_async())


def test_retry_policy_defaults():
    p = mb.RetryPolicy()
    assert p.max_attempts == 3
    assert p.initial_ms == 100
    assert p.max_ms == 5000
    assert p.jitter == 0.2

    # setters work
    p.max_attempts = 5
    p.initial_ms = 250
    p.max_ms = 2000
    p.jitter = 0.5
    assert p.max_attempts == 5
    assert p.initial_ms == 250
    assert p.max_ms == 2000
    assert p.jitter == 0.5


def test_retry_policy_constructor_args():
    p = mb.RetryPolicy(max_attempts=1, initial_ms=10, max_ms=100, jitter=0.0)
    assert p.max_attempts == 1
    assert p.initial_ms == 10
    assert p.max_ms == 100
    assert p.jitter == 0.0


def test_retry_policy_should_retry():
    p = mb.RetryPolicy()

    # Transmission failures are retryable.
    assert p.should_retry(mb.Transmission("pipe write failed")) is True

    # Unknown execution outcomes are never retried blindly.
    assert p.should_retry(mb.ExecutionUnknown("lost response")) is False

    # Risk and preflight rejections are never retried.
    assert p.should_retry(mb.RiskRejected("max volume")) is False
    assert p.should_retry(mb.PreflightRejected("bad volume")) is False

    # Rejected orders: retryable only when retcode is definitively not executed.
    err = mb.Rejected("requote")
    err.retcode = 10004  # Requote
    assert p.should_retry(err) is True

    err = mb.Rejected("invalid stops")
    err.retcode = 10013  # Invalid stops
    assert p.should_retry(err) is True

    err = mb.Rejected("placed")
    err.retcode = 10008  # Placed (executed)
    assert p.should_retry(err) is False

    err = mb.Rejected("done")
    err.retcode = 10009  # Done (executed)
    assert p.should_retry(err) is False

    err = mb.Rejected("error")
    err.retcode = 10011  # Error (ambiguous)
    assert p.should_retry(err) is False

    err = mb.Rejected("timeout")
    err.retcode = 10012  # Timeout (ambiguous)
    assert p.should_retry(err) is False

    # Base Mt5Error without a classifiable retcode is not retryable.
    assert p.should_retry(mb.Mt5Error("other failure")) is False


def test_retry_policy_backoff_delay_ms():
    p = mb.RetryPolicy(initial_ms=100, max_ms=1000, jitter=0.0)
    assert p.backoff_delay_ms(1) == 100
    assert p.backoff_delay_ms(2) == 200
    assert p.backoff_delay_ms(3) == 400
    assert p.backoff_delay_ms(4) == 800
    assert p.backoff_delay_ms(5) == 1000  # capped at max_ms
    assert p.backoff_delay_ms(100) == 1000  # capped

    p2 = mb.RetryPolicy(initial_ms=50, max_ms=1000)
    assert p2.backoff_delay_ms(0) == 50  # retry_no 0 treated as first retry


def test_dry_run_backend_market_order_fills_immediately():
    backend = mb.DryRunBackend()
    result = backend.order_send("EURUSD", "buy", 0.5, sl=1.0800, tp=1.0900)
    assert result.retcode == 10009
    assert result.volume == 0.5
    assert result.order == 1
    assert result.position == 1
    assert result.deal == 2

    positions = backend.positions()
    assert len(positions) == 1
    assert positions[0].symbol == "EURUSD"
    assert positions[0].volume == 0.5
    assert positions[0].magic == 0


def test_dry_run_backend_pending_order_fills_on_tick():
    backend = mb.DryRunBackend()
    result = backend.order_send("EURUSD", "buy_limit", 0.5, price=1.0800)
    assert result.retcode == 10008
    assert result.order == 1

    pending = backend.pending_orders()
    assert len(pending) == 1

    # Tick below the limit price should fill the buy limit
    backend.tick("EURUSD", 1.0799, 1.0800)
    pending = backend.pending_orders()
    assert len(pending) == 0

    positions = backend.positions()
    assert len(positions) == 1
    assert positions[0].symbol == "EURUSD"


def test_dry_run_backend_position_close():
    backend = mb.DryRunBackend()
    backend.order_send("EURUSD", "buy", 0.5)
    result = backend.order_close_with_magic(1, 0)
    assert result.retcode == 10009
    assert result.position == 1

    positions = backend.positions()
    assert len(positions) == 0

    deals = backend.deals()
    assert len(deals) == 2  # open + close


def test_dry_run_backend_price_injection():
    backend = mb.DryRunBackend()
    assert backend.price("EURUSD") is None

    backend.tick("EURUSD", 1.0800, 1.0802)
    bid, ask = backend.price("EURUSD")
    assert bid == 1.0800
    assert ask == 1.0802


def test_dry_run_backend_account():
    backend = mb.DryRunBackend()
    acct = backend.account()
    assert acct.balance == 10_000.0
    assert acct.equity == 10_000.0


def test_dry_run_config_defaults():
    config = mb.DryRunConfig()
    assert config.initial_balance == 10_000.0
    assert config.slippage_bps == 0.0
    assert config.default_fill_price == 1.0

    config.initial_balance = 50_000.0
    assert config.initial_balance == 50_000.0


def test_replay_backend_orders():
    input = mb.ReplayInput()
    input.add(mb.ReplayOrder(symbol="EURUSD", order_type="buy", volume=0.5, filled=True, fill_price=1.0800, fill_time=1_700_000_000))
    input.add(mb.ReplayOrder(symbol="GBPUSD", order_type="sell_limit", volume=0.3, price=1.2500, filled=False))

    backend = mb.ReplayBackend(input)
    assert backend.remaining() == 2
    assert not backend.is_finished()

    order1 = backend.next()
    assert order1 is not None
    assert order1.symbol == "EURUSD"
    assert order1.filled is True

    order2 = backend.next()
    assert order2 is not None
    assert order2.symbol == "GBPUSD"
    assert order2.filled is False

    assert backend.remaining() == 0
    assert backend.is_finished()
    assert backend.next() is None


def test_replay_backend_order_send():
    input = mb.ReplayInput()
    input.add(mb.ReplayOrder(symbol="EURUSD", order_type="buy", volume=0.5, filled=True, fill_price=1.0800, fill_time=1_700_000_000))
    backend = mb.ReplayBackend(input)

    result = backend.order_send("EURUSD", "buy", 0.5)
    assert result.retcode == 10009
    assert result.volume == 0.5
    assert result.price == 1.0800

    positions = backend.positions()
    assert len(positions) == 1
    assert backend.is_finished()


def test_replay_backend_order_send_optional_request_fields():
    input = mb.ReplayInput()
    input.add(
        mb.ReplayOrder(
            symbol="EURUSD",
            order_type="buy_limit",
            volume=0.5,
            price=1.0800,
            filled=False,
        )
    )
    backend = mb.ReplayBackend(input)
    result = backend.order_send(
        "EURUSD",
        "buy_limit",
        0.5,
        price=1.0800,
        stop_limit=1.0790,
        type_filling=mb.FillingMode.IOC,
        type_time=mb.OrderTypeTime.DAY,
        position=11,
        position_by=22,
        magic=7,
    )
    assert result.retcode == 10008
    pending = backend.pending_orders()
    assert len(pending) == 1
    order = pending[0]
    assert abs(order.price_stoplimit - 1.0790) < 1e-9
    assert order.type_filling == 1
    assert order.type_time == 1
    assert order.position_id == 11
    assert order.position_by_id == 22
    assert order.magic == 7


def test_fill_model_enum():
    assert mb.FillModel.Immediate is not None
    assert mb.FillModel.NextTick is not None
    assert mb.FillModel.BarClose is not None
    assert repr(mb.FillModel.Immediate) == "FillModel.Immediate"
    assert repr(mb.FillModel.NextTick) == "FillModel.NextTick"
    assert repr(mb.FillModel.BarClose) == "FillModel.BarClose"


def test_dry_run_backend_order_send_optional_request_fields():
    backend = mb.DryRunBackend()
    result = backend.order_send(
        "EURUSD",
        "buy_limit",
        0.5,
        price=1.0800,
        sl=1.0700,
        stop_limit=1.0790,
        type_filling="ioc",
        type_time="day",
        position=111,
        position_by=222,
    )
    assert result.retcode == 10008
    pending = backend.pending_orders()
    assert len(pending) == 1
    order = pending[0]
    assert abs(order.price_stoplimit - 1.0790) < 1e-9
    assert order.type_filling == 1
    assert order.type_time == 1
    assert order.position_id == 111
    assert order.position_by_id == 222


def test_dry_run_backend_next_tick_fill_model():
    config = mb.DryRunConfig(fill_model=mb.FillModel.NextTick)
    backend = mb.DryRunBackend(config)
    result = backend.order_send("EURUSD", "buy_limit", 0.5, price=1.0800)
    assert result.retcode == 10008

    pending = backend.pending_orders()
    assert len(pending) == 1

    backend.tick("EURUSD", 1.0799, 1.0800)
    pending = backend.pending_orders()
    assert len(pending) == 0

    positions = backend.positions()
    assert len(positions) == 1


def test_replay_order_roundtrip():
    order = mb.ReplayOrder(
        client_order_id="cid-1",
        symbol="EURUSD",
        order_type="sell_stop",
        volume=0.25,
        price=1.0750,
        stop_loss=1.0800,
        take_profit=1.0700,
        filled=True,
        fill_price=1.0748,
        fill_time=1_700_000_123,
    )
    assert order.client_order_id == "cid-1"
    assert order.symbol == "EURUSD"
    assert order.order_type == "sell_stop"
    assert order.volume == 0.25
    assert order.price == 1.0750
    assert order.stop_loss == 1.0800
    assert order.take_profit == 1.0700
    assert order.filled is True
    assert order.fill_price == 1.0748
    assert order.fill_time == 1_700_000_123

    # Repr works
    r = repr(order)
    assert "EURUSD" in r
    assert "sell_stop" in r


def test_fake_pipe_order_send_batch_sync():
    client = testing.connect_fake()
    try:
        assert client.order_send_batch([]) == []
        results = client.order_send_batch([
            {"symbol": "EURUSD", "order_type": "buy", "volume": 0.1, "sl": 1.08},
            {"symbol": "GBPUSD", "order_type": "sell", "volume": 0.2, "sl": 1.29},
            {"symbol": "EURUSD", "order_type": "buy_limit", "volume": 0.15, "price": 1.075},
        ])
        assert len(results) == 3
        assert results[0].retcode == 10009
        assert results[1].retcode == 10009
        assert results[2].retcode == 10008
        assert len(client.positions()) == 2
        assert len(client.pending_orders()) == 1
    finally:
        client.shutdown()


def test_fake_pipe_order_send_batch_validation_errors():
    client = testing.connect_fake()
    try:
        with pytest.raises(TypeError):
            client.order_send_batch(["not-a-dict"])  # type: ignore[list-item]
        with pytest.raises(KeyError):
            client.order_send_batch([{"symbol": "EURUSD"}])
        over_cap = [{"symbol": "EURUSD", "order_type": "buy", "volume": 0.01}] * 65
        with pytest.raises(mb.Mt5Error):
            client.order_send_batch(over_cap)
    finally:
        client.shutdown()


@pytest.mark.asyncio
async def test_fake_pipe_order_send_batch_async():
    client = testing.connect_fake_async()
    try:
        results = await client.order_send_batch([
            {"symbol": "EURUSD", "order_type": "buy", "volume": 0.1, "sl": 1.08},
            {"symbol": "GBPUSD", "order_type": "sell", "volume": 0.2, "sl": 1.29},
        ])
        assert len(results) == 2
        assert results[0].retcode == 10009
        assert results[1].retcode == 10009
    finally:
        await client.shutdown()
