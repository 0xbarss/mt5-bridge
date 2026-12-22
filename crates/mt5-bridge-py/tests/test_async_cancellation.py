"""Cancellation, shutdown, concurrency, callback, and reconnect coverage."""

import asyncio
import subprocess
import sys
import textwrap
from concurrent.futures import ThreadPoolExecutor

import pytest

import mt5_bridge_py as mb
from mt5_bridge_py import testing


def test_async_order_send_cancellation_preserves_operation_and_reconciles():
    async def run():
        client = testing.connect_fake_async(order_delay_ms=250)
        try:
            task = asyncio.create_task(
                client.order_send(
                    "EURUSD",
                    "buy",
                    0.1,
                    0.0,
                    sl=1.0800,
                    client_order_id="cancel-async-1",
                )
            )
            await asyncio.sleep(0.05)
            task.cancel()
            with pytest.raises(asyncio.CancelledError):
                await task

            # Cancelling the Python await does not cancel the broker operation.
            positions = await client.positions()
            assert len(positions) == 1
            assert positions[0].symbol == "EURUSD"

            history = await client.history_orders(0, 2_000_000_000)
            assert len(history) == 1
            assert await client.history_deals_total(0, 2_000_000_000) == 1

            # Resubmitting the same client_order_id is an idempotent replay.
            replay = await client.order_send(
                "EURUSD",
                "buy",
                0.1,
                0.0,
                sl=1.0800,
                client_order_id="cancel-async-1",
            )
            assert replay.order == history[0].ticket
            assert len(await client.positions()) == 1
            assert await client.history_deals_total(0, 2_000_000_000) == 1
        finally:
            await client.shutdown()

    asyncio.run(run())


def test_reconnecting_submit_order_cancellation_preserves_tracked_order():
    async def run():
        rc = testing.connect_fake_reconnecting(
            strategy_magic=66,
            order_delay_ms=250,
            initial_backoff_ms=20,
            max_backoff_ms=80,
            backoff_factor=2.0,
        )
        try:
            await rc.wait_ready(timeout_ms=2000)
            task = asyncio.create_task(
                rc.submit_order(
                    "EURUSD",
                    "buy",
                    0.1,
                    sl=1.0800,
                    client_order_id="cancel-rc-1",
                )
            )
            await asyncio.sleep(0.05)
            task.cancel()
            with pytest.raises(asyncio.CancelledError):
                await task

            loop = asyncio.get_running_loop()
            deadline = loop.time() + 3.0
            tracked = None
            while tracked is None:
                tracked = await rc.get_order("cancel-rc-1")
                if tracked is None:
                    if loop.time() >= deadline:
                        raise AssertionError("cancelled submission was not tracked")
                    await asyncio.sleep(0.02)
            assert tracked.state == mb.OrderState.Filled
            assert tracked.order_ticket > 0
            exported = await rc.export_orders()
            assert [o.client_order_id for o in exported] == ["cancel-rc-1"]

            replay = await rc.submit_order(
                "EURUSD",
                "buy",
                0.1,
                sl=1.0800,
                client_order_id="cancel-rc-1",
            )
            assert replay.order_ticket == tracked.order_ticket
            assert len(await rc.positions()) == 1
            report = await rc.reconcile()
            assert len(report.positions) == 1
        finally:
            await rc.shutdown()

    asyncio.run(run())


def _run_shutdown_script(script: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-c", textwrap.dedent(script)],
        capture_output=True,
        text=True,
        timeout=10,
    )


def test_interpreter_shutdown_with_outstanding_async_operations():
    result = _run_shutdown_script(
        """
        import asyncio
        from mt5_bridge_py import testing

        async def main():
            client = testing.connect_fake_async(order_delay_ms=250)
            asyncio.create_task(
                client.order_send(
                    "EURUSD",
                    "buy",
                    0.1,
                    0.0,
                    sl=1.0800,
                    client_order_id="shutdown-async-1",
                )
            )
            await asyncio.sleep(0.05)

        asyncio.run(main())
        """
    )
    assert result.returncode == 0, result.stderr
    assert "panicked" not in result.stderr.lower()

    result = _run_shutdown_script(
        """
        import asyncio
        from mt5_bridge_py import testing

        async def main():
            rc = testing.connect_fake_reconnecting(
                strategy_magic=67,
                order_delay_ms=250,
                initial_backoff_ms=20,
                max_backoff_ms=80,
                backoff_factor=2.0,
            )
            await rc.wait_ready(timeout_ms=2000)
            asyncio.create_task(
                rc.submit_order(
                    "EURUSD",
                    "buy",
                    0.1,
                    sl=1.0800,
                    client_order_id="shutdown-rc-1",
                )
            )
            await asyncio.sleep(0.05)

        asyncio.run(main())
        """
    )
    assert result.returncode == 0, result.stderr
    assert "panicked" not in result.stderr.lower()


def test_shared_order_manager_concurrent_submissions_single_operation():
    client = testing.connect_fake()
    try:
        manager = mb.OrderManager(42)
        manager.set_lifecycle(mb.LifecycleState.Ready)

        def submit(_index: int) -> mb.TrackedOrder:
            return manager.submit_order(
                client,
                "EURUSD",
                "buy",
                0.1,
                sl=1.0800,
                client_order_id="concurrent-1",
            )

        with ThreadPoolExecutor(max_workers=8) as pool:
            results = list(pool.map(submit, range(16)))

        assert len({order.order_ticket for order in results}) == 1
        assert all(order.state == mb.OrderState.Filled for order in results)
        assert len(client.positions()) == 1
        assert len(manager.export_orders()) == 1
        assert manager.get_order("concurrent-1") is not None
    finally:
        client.shutdown()


def test_event_callback_exception_and_reentrant_registration_keep_pump_alive():
    async def run():
        client = testing.connect_fake_async()
        try:
            calls: list[tuple[str, int]] = []
            stream = client.events()

            def after_switch(event_type: int, _payload: bytes) -> None:
                calls.append(("after", event_type))

            def first_callback(event_type: int, _payload: bytes) -> None:
                calls.append(("first", event_type))
                # Re-registering from inside the callback must not deadlock.
                client.register_event_callback(after_switch)
                raise RuntimeError("simulated callback failure")

            assert client.register_event_callback(first_callback) == 1
            assert await client.subscribe_ticks("EURUSD") is True

            received = []

            async def collect_events() -> None:
                async for event in stream:
                    received.append(event.event_type)
                    if len(received) >= 2:
                        return

            await asyncio.wait_for(collect_events(), 3.0)

            loop = asyncio.get_running_loop()
            deadline = loop.time() + 3.0
            while not any(name == "after" for name, _ in calls):
                if loop.time() >= deadline:
                    raise AssertionError(
                        f"callback pump stopped after exception: {calls}"
                    )
                await asyncio.sleep(0.02)

            assert [name for name, _ in calls] == ["first", "after"]
            assert calls[0][1] == 1
            assert calls[1][1] == 1
            assert received == [1, 1]
            assert client.is_alive()
        finally:
            await client.shutdown()

    asyncio.run(run())


def test_reconnect_with_active_subscriptions_and_streams():
    async def run():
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
            rc.register_tick_subscription("EURUSD")
            rc.register_trade_subscription()
            rc.register_book_subscription("EURUSD")
            rc.register_bars_subscription("EURUSD", "M1")
            await rc.ping()

            stream = rc.state_stream()
            tick_stream = rc.subscribe_conflated_ticks("EURUSD")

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
            with pytest.raises(mb.ExecutionUnknown):
                await rc.submit_order(
                    "EURUSD",
                    "buy",
                    0.1,
                    sl=1.0800,
                    client_order_id="rc-active-streams",
                )

            seen = await asyncio.wait_for(collector, 6.0)
            assert mb.LifecycleState.Degraded in seen
            assert seen[-1] == mb.LifecycleState.Ready
            assert rc.is_ready()

            tick = mb.PyTick()
            tick.symbol = "EURUSD"
            tick.time = 1700000500
            tick.time_msc = 1_700_000_500_000
            tick.bid = 1.0860
            tick.ask = 1.0862
            tick.last = 1.0861
            rc.dispatch_tick(tick)
            got = await tick_stream.recv(timeout_ms=1000)
            assert got is not None
            assert got.time == 1_700_000_500
            assert await tick_stream.recv(timeout_ms=10) is None

            await rc.ping()
            assert await rc.positions() == []
        finally:
            await rc.shutdown()

    asyncio.run(run())
