"""End-to-end Python tests backed by the deterministic in-memory FakeEaServer."""

import asyncio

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
    assert [s.symbol for s in syms] == ["EURUSD", "GBPUSD"]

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

    assert len(client.positions(magic=101)) == 1
    assert len(client.positions(symbol="GBPUSD")) == 1
    assert len(client.positions(group="*USD*,!*EUR*")) == 1
    assert len(client.positions(ticket=r1.order)) == 1
    assert len(client.deals(0, 2_000_000_000, magic=202)) == 1
    assert len(client.deals(0, 2_000_000_000, symbol="EURUSD")) == 1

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
    async def run():
        client = testing.connect_fake_async(balance=15_000.0)
        assert client.is_alive()

        acct = await client.account_info()
        assert acct.balance == 15_000.0

        client.set_symbol_cache_ttl(10.0)
        info = await client.symbol_info_fresh("EURUSD")
        assert info.digits == 5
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
        assert len(await client.positions(magic=77, symbol="EURUSD")) == 1
        assert len(await client.pending_orders(magic=77)) == 0
        assert len(await client.deals(0, 2_000_000_000, magic=77)) == 1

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


def test_fake_pipe_numpy_and_namedtuples():
    import sys
    import numpy as np

    client = testing.connect_fake()
    bars = client.copy_bars("EURUSD", "H1", 1_700_000_000, 1_700_010_000)
    bars_np = client.copy_bars_np("EURUSD", mb.Timeframe.H1, 1_700_000_000, 1_700_010_000)
    assert isinstance(bars_np, np.ndarray)
    assert bars_np.dtype.names == ("time", "open", "high", "low", "close", "volume")
    assert bars_np.dtype.itemsize == 48
    assert bars_np.flags.writeable is True
    assert len(bars_np) == len(bars) >= 1
    assert int(bars_np["time"][0]) == bars[0].time
    assert float(bars_np["close"][0]) == bars[0].close

    rates = client.copy_rates("EURUSD", "M5", 1_700_000_000, 1_700_010_000)
    rates_np = client.copy_rates_np("EURUSD", mb.TIMEFRAME_M5, 1_700_000_000, 1_700_010_000)
    assert isinstance(rates_np, np.ndarray)
    assert rates_np.dtype.names == (
        "time",
        "open",
        "high",
        "low",
        "close",
        "tick_volume",
        "spread",
        "real_volume",
    )
    assert rates_np.dtype.itemsize == 60
    assert len(rates_np) == len(rates) >= 1
    assert int(rates_np["tick_volume"][0]) == rates[0].tick_volume
    assert int(rates_np["spread"][0]) == rates[0].spread

    chunked_np = client.copy_rates_chunked_np("EURUSD", "M5", 1_700_000_000, 1_700_010_000, chunk_bars=100)
    assert isinstance(chunked_np, np.ndarray)
    assert len(chunked_np) == len(rates)

    detailed = client.copy_rates_chunked_detailed("EURUSD", "M5", 1_700_000_000, 1_700_010_000)
    assert len(detailed.to_numpy()) == len(detailed.rates)
    cols = detailed.to_columns()
    assert cols._fields == ("time", "open", "high", "low", "close", "tick_volume", "spread", "real_volume")
    assert len(cols.time) == len(detailed.rates)
    assert cols.close[0] == detailed.rates[0].close

    # Per-record namedtuple conversions.
    bar_nt = bars[0].as_namedtuple()
    assert bar_nt._fields == ("time", "open", "high", "low", "close", "volume")
    assert bar_nt.close == bars[0].close

    rate_nt = rates[0].as_namedtuple()
    assert rate_nt._fields == ("time", "open", "high", "low", "close", "tick_volume", "spread", "real_volume")
    assert rate_nt.tick_volume == rates[0].tick_volume

    tick = client.symbol_tick("EURUSD")
    tick_nt = tick.as_namedtuple()
    assert tick_nt.symbol == tick.symbol and tick_nt.bid == tick.bid

    # Verify fallback to columnar namedtuples when numpy cannot be imported.
    saved_numpy = sys.modules.get("numpy")
    sys.modules["numpy"] = None
    try:
        bars_fb = client.copy_bars_np("EURUSD", "H1", 1_700_000_000, 1_700_010_000)
        assert not isinstance(bars_fb, np.ndarray)
        assert bars_fb._fields == ("time", "open", "high", "low", "close", "volume")
        assert len(bars_fb.time) == len(bars)
        assert bars_fb.close[0] == bars[0].close

        rates_fb = client.copy_rates_np("EURUSD", "M5", 1_700_000_000, 1_700_010_000)
        assert rates_fb._fields == ("time", "open", "high", "low", "close", "tick_volume", "spread", "real_volume")
        assert len(rates_fb.tick_volume) == len(rates)
    finally:
        if saved_numpy is not None:
            sys.modules["numpy"] = saved_numpy
        else:
            sys.modules.pop("numpy", None)

    client.shutdown()

    async def run_async():
        aclient = testing.connect_fake_async()
        abars_np = await aclient.copy_bars_np("EURUSD", mb.Timeframe.H1, 1_700_000_000, 1_700_010_000)
        assert isinstance(abars_np, np.ndarray) and len(abars_np) >= 1
        arates_np = await aclient.copy_rates_np("EURUSD", mb.Timeframe.M5, 1_700_000_000, 1_700_010_000)
        assert isinstance(arates_np, np.ndarray) and len(arates_np) >= 1
        achunked_np = await aclient.copy_rates_chunked_np("EURUSD", "M5", 1_700_000_000, 1_700_010_000)
        assert isinstance(achunked_np, np.ndarray) and len(achunked_np) == len(arates_np)
        await aclient.shutdown()

    asyncio.run(run_async())
