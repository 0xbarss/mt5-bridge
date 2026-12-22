# Streaming APIs

`mt5-bridge` provides two categories of real-time streaming:

1. **Push Streaming** — event-driven, fed directly from MT5's `OnTick()`, `OnBookEvent()`, `OnTradeTransaction()`, and bar closing events:
2. **Polling Streams** — background tasks that poll `symbol_tick()` / `copy_bars()` at a configurable interval, with deduplication and backpressure.

Both are built on Tokio async broadcast & mpsc channels (enabled via the default `async` feature).

### Push vs Polling Streams

| | Push Streaming | Polling Streams |
|---|---|---|
| **Source** | MT5 `OnTick()`, `OnBookEvent()`, `OnTradeTransaction()`, bar close | Background task polls `symbol_tick()` / `copy_bars()` |
| **Latency** | Lowest — event arrives as soon as MT5 emits it | Higher — bounded by poll interval |
| **Backpressure** | `StreamMode::Latest` (drops stale) or `Lossless` (lag detection) | `DropLatest` (default) or `Block` |
| **Best for** | Execution algorithms, real-time trading, dashboards | Fallback when push unavailable, data recording |
| **Methods** | `subscribe_ticks`, `subscribe_book`, `subscribe_trade`, `subscribe_bars` | `stream_ticks`, `stream_bars` |

### `StreamMode::Latest` vs `StreamMode::Lossless`

| | `StreamMode::Latest` | `StreamMode::Lossless` |
|---|---|---|
| **Behavior on lag** | Drops stale backlog, delivers freshest quote | Retains all quotes, consumer may fall behind |
| **Lag detection** | None | `RecvError::Lagged(skipped)` via `recv_checked()` |
| **Best for** | Execution algorithms that need the freshest price | Recording, auditing, telemetry where completeness matters |
| **Risk** | May miss intermediate quotes | Unbounded memory if consumer is very slow |

---

## Real-Time Push Streaming

Subscribe once, receive events as they arrive from MT5:

```rust,no_run
use mt5_bridge::{Mt5Client, StreamMode};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Mt5Client::connect_with_secret(&std::env::var("MT5_PIPE_SECRET")?)?;

    // Option A: Real-time event push subscription directly from MT5 OnTick()
    // StreamMode::Latest (default): Execution stream, drops stale quotes if consumer lags
    // StreamMode::Lossless: Recorder stream, surfaces RecvError::Lagged if consumer falls behind
    let mut sub = client.subscribe_ticks_with_mode("EURUSD", StreamMode::Latest)?;

    let mut count = 0;
    while let Some(tick) = sub.recv().await {
        println!(
            "Push Tick -> Time: {} | Bid: {:.5} | Ask: {:.5} | Spread: {:.5} (dropped: {})",
            tick.time, tick.bid, tick.ask, tick.spread(), sub.dropped_ticks()
        );
        count += 1;
        if count >= 10 {
            client.unsubscribe_ticks("EURUSD")?;
            break;
        }
    }

    Ok(())
}
```

### Push Stream Methods

| Method | Signature | Description |
| :--- | :--- | :--- |
| `subscribe_ticks` | `pub fn subscribe_ticks(&self, symbol: &str) -> Result<TickSubscription>` | Subscribe to push tick events using default `StreamMode::Latest`. |
| `subscribe_ticks_with_mode` | `pub fn subscribe_ticks_with_mode(&self, symbol: &str, mode: StreamMode) -> Result<TickSubscription>` | Subscribe with explicit mode: `Lossless` or `Latest`. |
| `unsubscribe_ticks` | `pub fn unsubscribe_ticks(&self, symbol: &str) -> Result<()>` | Unsubscribe from push tick quotes. |
| `subscribe_book` | `pub fn subscribe_book(&self, symbol: &str) -> Result<BookSubscription>` | Subscribe to real-time Level II Market Depth updates. |
| `unsubscribe_book` | `pub fn unsubscribe_book(&self, symbol: &str) -> Result<()>` | Unsubscribe from Level II depth stream. |
| `subscribe_trade` | `pub fn subscribe_trade(&self) -> Result<TradeSubscription>` | Subscribe to real-time broker trade transactions with order comment attribution. |
| `unsubscribe_trade` | `pub fn unsubscribe_trade(&self) -> Result<()>` | Unsubscribe from broker trade transactions stream. |
| `subscribe_bars` | `pub fn subscribe_bars(&self, symbol: &str, timeframe: Timeframe) -> Result<tokio::sync::broadcast::Receiver<Bar>>` | Subscribe to real-time closed-bar notifications. |
| `unsubscribe_bars` | `pub fn unsubscribe_bars(&self, symbol: &str, timeframe: Timeframe) -> Result<()>` | Unsubscribe from closed-bar stream. |

---

## Polling-Based Streams (Fallback & Candle Aggregation)

```rust,no_run
use mt5_bridge::{stream_bars, Mt5Client, Timeframe};
use std::sync::Arc;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Arc::new(Mt5Client::connect_with_secret(&std::env::var("MT5_PIPE_SECRET")?)?);

    // Listen for newly closed 1-minute bars
    let mut rx = stream_bars(client, "EURUSD", Timeframe::M1, Duration::from_millis(500), false);

    while let Some(Ok(bar)) = rx.recv().await {
        println!(
            "Closed Candle -> Time: {} | Open: {:.5} | Close: {:.5} | Range: {:.5} | Vol: {:.0}",
            bar.time, bar.open, bar.close, bar.range(), bar.volume
        );
    }

    Ok(())
}
```

### Polling Stream Functions

The polling stream functions (`stream_ticks`, `stream_ticks_with_config`, `stream_bars`) are fully documented in the [API Reference](../reference/rust-api.md) → Polling-Based Streams.

---

## Stream Backpressure & Loss Semantics

### `BackpressurePolicy::DropLatest` (default)

When the receiver channel buffer is full, newly arrived quotes are discarded (`try_send` fails). This prevents the poller from blocking and bounds memory, but it is **not** “latest value wins”: the buffer retains previously queued quotes and discards the newest incoming quote, so a lagging consumer processes a stale backlog first and then sees a gap. Use `StreamMode::Latest` on the push path when you want the freshest quote after lag.

### `BackpressurePolicy::Block`

When the receiver buffer is full, the background poller asynchronously awaits channel capacity. This guarantees zero message loss (every sampled quote is delivered), suitable for telemetry, logging, and data-recording pipelines where completeness is prioritized over execution latency.

---

## Python Event Streaming

The Python `AsyncClient` wraps the same event delivery system:

```python
import asyncio
import os
import mt5_bridge_py as mb

async def main():
    client = mb.AsyncClient.connect_with_secret(os.environ["MT5_PIPE_SECRET"])

    # Register a callback invoked on each streamed event
    def on_event(event_type: int, payload: bytes):
        print(f"Event type={event_type}, payload_len={len(payload)}")

    client.register_event_callback(on_event)

    # Consume events via async iterator
    count = 0
    async for event in client.events():
        print(f"PyEvent: type={event.event_type}, payload={event.payload[:20]}")
        count += 1
        if count >= 5:
            break

    # Queue observability
    print(f"Dropped: {client.events_dropped_total()}")
    print(f"Orphans: {client.get_orphan_count()}")

    # Single poll with timeout
    ev = client.poll_event(100)
    if ev is not None:
        print(f"Polled: type={ev.event_type}")

    await client.shutdown()

asyncio.run(main())
```

| Python Method | Description |
| :--- | :--- |
| `register_event_callback(cb)` | Register Python callable `(event_type: int, payload: bytes) -> None` invoked on each event |
| `poll_event(timeout_ms)` | Poll for next event; `None` on timeout |
| `events_dropped_total()` | Client event queue dropped-event count (`int`) |
| `get_orphan_count()` | Orphaned events held in the client queue (`int`) |
| `async for event in client.events():` | Async event stream yielding `PyEvent` |

### Callback Failures, Cancellation, and Shutdown

- A callback that raises an exception is isolated from the event pump: the exception is not re-raised into the event loop, subsequent events are still broadcast to `client.events()` and other subscribers, and later callbacks continue to run. Re-registering a callback from inside a callback is safe; the new callback takes effect for subsequent events.
- Cancelling an `asyncio` task awaiting an async method cancels only the Python await. The Rust operation or broker request may still complete. Keep the client alive, reconcile final state, and use explicit `client_order_id` values for idempotent retry. See [Cancellation and Interpreter Shutdown Semantics](../reference/python-api.md#cancellation-and-interpreter-shutdown-semantics).
- Subscriptions and event buffers remain valid across reconnects on `ReconnectingClient`; registered tick/trade/book/bars subscriptions are replayed after the session returns to `Ready`.
- Do not rely on object finalization to cancel broker operations. Await `client.shutdown()` / `await rc.shutdown()` during orderly teardown; interpreter exit lets in-flight Tokio blocking work unwind without panicking, but it is not a cancellation boundary.

---

## Session Lifecycle Streams (Python)

Both `Client` (sync) and `AsyncClient` (async) expose session lifecycle state streams:

### Sync Client

```python
import os
client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
client.wait_ready(2000)

stream = client.session_state_stream()
print(stream.current)        # LifecycleState.Ready
state = stream.recv(1000)    # blocks until next change or None on timeout
assert stream.try_recv() is None  # no new change since last recv

disc = client.subscribe_disconnect()
assert disc.try_recv() is False
client.shutdown()
assert disc.recv(1000) is True    # disconnect notification
assert stream.recv(1000) == mb.LifecycleState.Stopped
```

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.session_state()` | `LifecycleState` | Current lifecycle state |
| `client.is_ready()` / `is_session_ready()` | `bool` | `True` when `Ready` |
| `client.session_state_stream()` | `SessionStateStream` | `current`, `latest()`, `recv(timeout_ms=None)`, `try_recv()`, `wait_ready(timeout_ms=None)` |
| `client.wait_ready(timeout_ms=5000)` | `None` | Block until `Ready`; pass `timeout_ms=None` for no timeout |
| `client.subscribe_disconnect()` | `DisconnectSubscription` | `recv(timeout_ms=None)`, `try_recv()` |

### Async Client

```python
import os
client = mb.AsyncClient.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
await client.wait_ready(2000)

stream = client.session_state_stream()
assert stream.current == mb.LifecycleState.Ready
state = await stream.recv(1000)   # blocks until next change
async for state in stream:        # async iteration over state changes
    print(state)
    break

disc = client.subscribe_disconnect()
assert await disc.recv(10) is False
await client.shutdown()
assert await disc.recv(1000) is True
```

| Method | Returns | Description |
| :--- | :--- | :--- |
| `client.session_state()` | `LifecycleState` | Current lifecycle state |
| `client.is_ready()` / `is_session_ready()` | `bool` | `True` when `Ready` |
| `client.session_state_stream()` | `AsyncSessionStateStream` | `current`, `latest()`, `recv(timeout_ms=None)`, `try_recv()`, `wait_ready(timeout_ms=None)`, `async for` |
| `await client.wait_ready(timeout_ms=5000)` | `None` | Block until `Ready`; pass `timeout_ms=None` for no timeout |
| `client.subscribe_disconnect()` | `AsyncDisconnectSubscription` | `recv(timeout_ms=None)`, `try_recv()`, `async for` |

Lifecycle transitions: `Starting` → `Connecting` → `Syncing` → `Reconciling` → `Ready`. Pipe disconnect transitions to `Degraded`; `shutdown()` transitions to `Stopped`.

---

## Conflated Tick Subscription (Python)

`ConflatedTickSubscription` is backed by a per-symbol watch channel: slow consumers receive only the newest quote instead of a backlog. Available on `ReconnectingClient`:

```python
sub = rc.subscribe_conflated_ticks("EURUSD")
assert sub.symbol == "EURUSD"
assert sub.latest() is None     # no tick dispatched yet

for i in range(1, 51):
    t = mb.PyTick()
    t.symbol = "EURUSD"; t.time = i; t.time_msc = i * 1000
    t.bid = 1.08 + i * 0.0001; t.ask = t.bid + 0.0002
    rc.dispatch_tick(t)

latest = sub.latest()           # returns freshest tick without waiting
assert latest.time == 50

tick = await sub.recv(1000)     # waits for next update
assert tick.time == 50
assert sub.try_recv() is None   # no new update since last recv

async for tick in sub:          # async iteration
    assert tick.time == 51
    break
```

| Method | Returns | Description |
| :--- | :--- | :--- |
| `sub.symbol` | `str` | Subscribed symbol |
| `sub.latest()` | `Optional[PyTick]` | Most recent tick without waiting |
| `sub.recv(timeout_ms=None)` | `Optional[PyTick]` | Wait for next update; `None` on timeout/close |
| `sub.try_recv()` | `Optional[PyTick]` | Non-blocking check for a new tick |
| `async for tick in sub:` | `PyTick` | Async iteration over conflated ticks |

---

## Related Documents

- [API Reference](../reference/rust-api.md) — `Mt5Client` streaming method signatures
- [Benchmarks](../benchmarks.md) — push dispatch latency, fanout, jitter stats
- [Architecture](../concepts/architecture.md) — event processing model, queue overflow & observability
- [Protocol Specification](../reference/protocol.md) — wire framing for tick/trade/book/bar events
