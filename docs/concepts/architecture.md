# Architecture & Design

## IPC Architecture

```text
┌─────────────────────────────────────────────────────────┐
│                    Rust Application                     │
│                (mt5-bridge client crate)                │
└────────────────────────────┬────────────────────────────┘
                             │
            Windows Named Pipe (\\.\pipe\mt5bridge)
                     Binary IPC Protocol
                             │
┌────────────────────────────▼────────────────────────────┐
│                    mt5_bridge.mq5                       │
│          (MQL5 Expert Advisor Pipe Server)              │
└────────────────────────────┬────────────────────────────┘
                             │
                    Internal Terminal API
                             │
┌────────────────────────────▼────────────────────────────┐
│               MetaTrader 5 Client Terminal              │
│                  (Broker Trade Server)                  │
└─────────────────────────────────────────────────────────┘
```

- **IPC via Windows Named Pipes**: Operates locally via kernel memory with microsecond latency.
- **Thread-safe & Resilient I/O**: `Mt5Client` serializes outbound requests through its dedicated Tokio named-pipe transport actor, preventing packet interleaving. When pipe I/O breaks or the terminal closes, the transport tears down and invalidates the pipe handle to fail fast and allow clean reconnection.
- **Bounded High-Throughput EA Timer Loop**: The MQL5 EA non-blockingly polls client connections on an optimized 1ms timer loop (`InpTimerIntervalMs = 1`), draining queued requests with strict execution bounds (`InpMaxRequestsPerTimer = 64` and `InpMaxTimerBudgetUs = 5000 µs`). This prevents request floods from starving MT5's single-threaded event loop or freezing the terminal UI.

### Split-Pipe Mode (optional command-pipe service)

- When `MT5_SPLIT_PIPE` is enabled and the EA advertises `CAP_SPLIT_PIPE`, the client opens a second named pipe (`<pipe>_cmd`) to the optional MQL5 command-pipe service. Trade and kill-switch commands route through the command pipe; queries and subscriptions use the main pipe.
- **Fail closed:** If `MT5_SPLIT_PIPE` is enabled, `CAP_SPLIT_PIPE` is advertised, but `<pipe>_cmd` cannot be reached, the client returns an explicit error instead of silently falling back to the main EA pipe. This prevents routing trade/kill-switch commands to a pipe whose EA and service maintain independent kill-switch, order-cache, and risk state. Set `MT5_SPLIT_PIPE=0` to use a single pipe only.

---

## Event Processing Model

A production-grade algorithmic trading architecture strictly separates **transport**, **events**, **in-memory state**, and **broker reconciliation**:

```text
                 ┌───────────────────┐
                 │ Initial Snapshot  │
                 └─────────┬─────────┘
                           │
                           ▼
                 ┌───────────────────┐
                 │    Local State    │
                 └─────────▲─────────┘
                           │
              ┌────────────┴────────────┐
              │                         │
              ▼                         ▼
     ┌───────────────────┐     ┌───────────────────┐
     │ Trade/Book Events │     │ Periodic Snapshot │
     └─────────┬─────────┘     └─────────┬─────────┘
               │                         │
               ▼                         ▼
     ┌───────────────────┐     ┌───────────────────┐
     │    Apply Event    │     │     Reconcile     │
     └─────────┬─────────┘     └─────────┬─────────┘
               │                         │
               └────────────┬────────────┘
                            │
                            ▼
                   ┌───────────────────┐
                   │ Consistent State  │
                   └───────────────────┘
```

### Event-Snapshot Lifecycle

1. **Initial Snapshot**: Upon startup or reconnect, `OrderManager::reconcile(&client)` queries active positions (`CMD_POSITIONS_GET`), pending orders (`CMD_ORDERS_GET`), and historical deals (`CMD_DEALS_GET`), establishing an exact baseline of current broker exposure.
2. **Incremental Push Stream**: The MQL5 EA monitors `OnTradeTransaction()` and pushes structured `Mt5TradeEvent` payloads into the named pipe. The EA automatically propagates trade comments, enabling `OrderManager::apply_trade_event(&event)` to instantly attribute fills, partial executions, and closes to tracked client order IDs without polling overhead.
3. **Periodic Reconcile Pass**: A lightweight background snapshot reconciles all tracked open positions against MT5 state, detecting any discrepancies (e.g., manual broker intervention, slippage, off-bridge closes) and resolving any in-flight orders.
4. **Consistent State Guarantee**: If event delivery lags or drops under severe load, the periodic reconciliation engine corrects any drift, guaranteeing eventual consistency without risking out-of-order corruption.

---

## Queue Overflow & Observability

In high-volatility market conditions (e.g. major news releases), quote or transaction generation can outpace consumer processing. `mt5-bridge` ensures pipeline backpressure and event loss are strictly observable:

- **Bounded Event Queues with Priority Lane**: Each `Mt5Client` uses a bounded bulk queue (ticks and book updates) and a separate bounded priority queue (trades and bars), both defaulting to 8,192 slots. Trade/bar events are drained first so a tick flood cannot evict them. When a consumer falls behind, new events are dropped (never overwritten in place) and the atomic `events_dropped_total` counter is incremented.
- **Client Drop Counter Inspection**: Call `Mt5Client::events_dropped_total(&self) -> u64` at any time to monitor dropped events across all active subscriptions.
- **MQL5 EA Drops Alerting**: The EA maintains independent queue counters (`g_ticks_dropped_total`, `g_trades_dropped_total`) and emits periodic warning alerts to the MT5 Experts log whenever queue capacity thresholds are exceeded.
- **Dual Stream Modes**:
  - `StreamMode::Lossless`: Backpressure detection via `recv_checked()` which returns `Err(RecvError::Lagged(skipped))` whenever a consumer falls behind, so recording and auditing engines can detect data gaps explicitly.
  - `StreamMode::Latest`: Broadcast channel that drops lagged quotes in favor of the newest tick, ensuring execution algorithms never execute on a stale backlog.
- **Upstream Sequence Gap Detection**: Both `TickSubscription` and `BookSubscription` embed monotonic sequence tracking. `BookSubscription::recv_checked()` returns `Err(StreamError::Gap { expected, got })` when an upstream drop occurs, buffering the out-of-sequence event to prevent silent quote loss. Trackers also expose `.gaps()`, `.reordered()`, and `.last_seq()`.

---

## Trade Ownership & Magic Number Scope

- **Bridge Magic Number**: The EA attaches `InpMagicNumber` (default `20240101`, exposed as `EA_DEFAULT_MAGIC`) to all orders placed through the bridge unless a custom magic number is specified.
- **Multi-Strategy & Magic Management**:
  - By default (`InpEnforceMagicNumber = true`), the EA strictly enforces `InpMagicNumber` across `OrderSend`, `OrderClose`, and `OrderModify`, rejecting any operation where the magic number does not match.
  - To allow multi-strategy magic routing or custom magic numbers across multiple strategies sharing the same bridge connection, set `InpEnforceMagicNumber = false`. When disabled, orders placed with custom magic numbers can be freely closed and modified by ticket. When closing or modifying positions, the bridge preserves the position's original magic number in the trade record.
- **Custom Order Magic**: Callers can specify custom magic numbers per-request using `OrderRequest::buy(...).magic(my_magic)` or using `EA_DEFAULT_MAGIC`.

---

## Concurrency, Latency & Serialization

- **Single-Channel Serialization**: Requests on a single `Mt5Client` are serialized through its dedicated named-pipe transport actor and handled sequentially by the MQL5 EA on a timer loop.
- **Bounded Timer Draining**: The EA runs an optimized 1ms timer (`InpTimerIntervalMs = 1`) and drains buffered pipe requests up to `InpMaxRequestsPerTimer` (64) or `InpMaxTimerBudgetUs` (5000 µs) per tick. This yields ultra-low latency while preserving MT5 terminal UI responsiveness.
- **Broken Pipe Invalidation**: On pipe I/O failure (`ERROR_BROKEN_PIPE`, broken socket/pipe, or client crash), the Rust transport closes and invalidates the pipe handle, allowing downstream callers to handle the error immediately without deadlocking.
- **Multi-Symbol Throughput Guidelines**: For multi-symbol streaming, configure balanced polling intervals (e.g. 50ms–100ms across 10+ symbols) to prevent pipe queue serialization backpressure, or run separate dedicated MT5 terminal instances with independent pipe names (`InpPipeName`).
- **Latency Expectations**:
  - Live order execution (`order_send`, `order_close`) takes typical local pipe turn-around plus broker execution round-trip latency.
  - Large historical data requests (`copy_rates` or `copy_rates_chunked`) can take seconds as MT5 queries the broker history server.
  - For high-frequency trading where bulk history downloads must not delay trade execution, run separate dedicated MT5 terminal instances with independent pipe names (`InpPipeName`).

## Related Documents

- [Security Model](security-model.md) — threat model, pipe secret, ACL, pre-flight validation
- [Authentication](authentication.md) — pipe secret vs broker password, login/server cross-check
- [Order Lifecycle](order-lifecycle.md) — deterministic execution state machine, reconciliation
- [Time & Timezones](time-and-timezones.md) — UTC conversion, DST, calendar timeframes
- [Configuration Reference](../reference/configuration.md) — EA inputs, env vars, crate features
