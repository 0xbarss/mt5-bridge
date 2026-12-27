"""Async stream iteration tests for mt5-bridge-py.

Covers ``__anext__`` / ``async for`` over tick, book, trade, and bar
async subscriptions and polling streams, plus non-blocking getter
behavior on ``Async*`` types.

The ``FakeEaServer`` actively pushes ticks and events, so ``async for``
on a live subscription receives events rather than timing out.
``__anext__`` returns a genuine coroutine (not a blocking ``block_on``)
and raises ``StopAsyncIteration`` once the underlying channel closes.
"""

import asyncio
import time

import pytest

import mt5_bridge_py as mb


async def _async_client():
    return mb.testing.connect_fake_async()


@pytest.mark.asyncio
async def test_async_tick_subscription_aiter_is_self():
    client = await _async_client()
    try:
        sub = await client.tick_subscription("EURUSD")
        assert sub.__aiter__() is sub
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_book_subscription_aiter_is_self():
    client = await _async_client()
    try:
        sub = await client.book_subscription("EURUSD")
        assert sub.__aiter__() is sub
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_trade_subscription_aiter_is_self():
    client = await _async_client()
    try:
        sub = await client.trade_subscription()
        assert sub.__aiter__() is sub
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_tick_stream_aiter_is_self():
    client = await _async_client()
    try:
        stream = client.stream_ticks("EURUSD", poll_interval_ms=50)
        assert stream.__aiter__() is stream
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_bar_stream_aiter_is_self():
    client = await _async_client()
    try:
        stream = client.stream_bars("EURUSD", mb.Timeframe.M1, poll_interval_ms=100)
        assert stream.__aiter__() is stream
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_tick_subscription_anext_returns_coroutine():
    client = await _async_client()
    try:
        sub = await client.tick_subscription("EURUSD")
        coro = sub.__anext__()
        assert asyncio.iscoroutine(coro)
        coro.close()
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_book_subscription_anext_returns_coroutine():
    client = await _async_client()
    try:
        sub = await client.book_subscription("EURUSD")
        coro = sub.__anext__()
        assert asyncio.iscoroutine(coro)
        coro.close()
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_trade_subscription_anext_returns_coroutine():
    client = await _async_client()
    try:
        sub = await client.trade_subscription()
        coro = sub.__anext__()
        assert asyncio.iscoroutine(coro)
        coro.close()
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_tick_stream_anext_returns_coroutine():
    client = await _async_client()
    try:
        stream = client.stream_ticks("EURUSD", poll_interval_ms=50)
        coro = stream.__anext__()
        assert asyncio.iscoroutine(coro)
        coro.close()
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_bar_stream_anext_returns_coroutine():
    client = await _async_client()
    try:
        stream = client.stream_bars("EURUSD", mb.Timeframe.M1, poll_interval_ms=100)
        coro = stream.__anext__()
        assert asyncio.iscoroutine(coro)
        coro.close()
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_for_receives_tick_from_fake_server():
    """``async for`` on a live tick subscription receives events."""
    client = await _async_client()
    try:
        sub = await client.tick_subscription("EURUSD")

        async def _first():
            async for tick in sub:
                return tick
            return None

        tick = await asyncio.wait_for(_first(), timeout=5.0)
        assert tick is not None
        assert tick.symbol == "EURUSD"
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_for_receives_tick_from_stream():
    """``async for`` on a live tick stream receives events."""
    client = await _async_client()
    try:
        stream = client.stream_ticks("EURUSD", poll_interval_ms=50)

        async def _first():
            async for tick in stream:
                return tick
            return None

        tick = await asyncio.wait_for(_first(), timeout=5.0)
        assert tick is not None
        assert tick.symbol == "EURUSD"
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_getters_do_not_block_event_loop():
    """Getters on Async* types release the GIL and return promptly."""
    client = await _async_client()
    try:
        sub = await client.tick_subscription("EURUSD")

        start = time.monotonic()
        _ = sub.dropped_ticks
        _ = sub.gaps
        _ = sub.last_seq
        elapsed = time.monotonic() - start

        assert elapsed < 1.0
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_book_getters_do_not_block_event_loop():
    client = await _async_client()
    try:
        sub = await client.book_subscription("EURUSD")
        start = time.monotonic()
        _ = sub.dropped
        _ = sub.gaps
        _ = sub.reordered
        _ = sub.last_seq
        elapsed = time.monotonic() - start
        assert elapsed < 1.0
    finally:
        await client.shutdown()


@pytest.mark.asyncio
async def test_async_trade_getters_do_not_block_event_loop():
    client = await _async_client()
    try:
        sub = await client.trade_subscription()
        start = time.monotonic()
        _ = sub.lagged
        elapsed = time.monotonic() - start
        assert elapsed < 1.0
    finally:
        await client.shutdown()
