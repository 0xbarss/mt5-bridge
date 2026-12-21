# Safe Order Management

`OrderManager` wraps `Mt5Client` with production-grade execution and recovery guarantees: idempotency, uncertain-execution protection, broker reconciliation, durable write-ahead journaling, submission gates, and thread-safe concurrent access.

## Prerequisites

- Read [Placing Orders](placing-orders.md) first for basic order placement.
- Read [Configuration Reference](../reference/configuration.md) for EA inputs and client features.

---

## OrderManager Overview

`OrderManager` wraps `Mt5Client` with production-grade execution and recovery guarantees:

- **Client Order ID Deduplication**: Replays of existing orders are returned from local memory without sending duplicate orders to the broker. Each tracked order carries a canonical request fingerprint covering every execution-relevant field (symbol, type, volume, price, SL, TP, stop_limit, comment, deviation, expiration, magic, filling mode, type_time, position, position_by, trade_action); reusing the same `client_order_id` with a different fingerprint is rejected with `ClientOrderIdConflict` instead of silently returning the earlier execution.
- **Uncertain Execution Protection**: Disconnects after order submission are flagged as `OrderState::Unknown` rather than triggering dangerous blind retries.
- **Broker State Reconciliation**: Automatically syncs local in-memory orders with live broker state after reconnects or startup.
- **Durable Write-Ahead Journaling**: Persists order intents to disk before transmission.

### Basic Usage (Rust)

```rust,no_run
use mt5_bridge::{JsonFileStore, LifecycleState, Mt5Client, OrderManager, OrderRequest, SafetyPolicy};
use std::path::PathBuf;

fn example(client: &Mt5Client) -> Result<(), Box<dyn std::error::Error>> {
    let mut manager = OrderManager::try_new(998877)?; // Strategy Magic 998877

    // Reconcile against live MT5 state on startup
    let report = manager.reconcile(client)?;
    println!(
        "Reconciliation complete (clean: {}). Active positions: {}, working orders: {}",
        report.is_clean(),
        report.positions.len(),
        report.pending_orders.len()
    );

    // Configure write-ahead durable journal
    let store = JsonFileStore::new("orders_journal.json");
    let mut manager = OrderManager::with_store(998877, Box::new(store))?;
    manager.set_policy(SafetyPolicy::default());

    // Reconcile against live MT5 state on startup
    let report = manager.reconcile(client)?;

    // Submit order with deterministic client order ID and write-ahead journaling
    let req = OrderRequest::buy("EURUSD", 0.1)
        .client_order_id("strategy-alpha-001")
        .comment("breakout");

    let tracked = manager.submit_order(client, req)?;
    println!("Order status: {:?}, filled: {:.2}", tracked.state, tracked.filled_volume);

    Ok(())
}
```

---

## Durability & Crash Safety (`OrderStore` / `JsonFileStore`)

Before any packet is transmitted to the broker, the order is recorded in `Submitting` state and atomically flushed/fsynced to disk.

- If the application crashes during network transit, upon restart `restore_orders()` immediately transitions any `Submitting` records to `OrderState::Unknown`, ensuring unconfirmed orders are safely flagged for reconciliation rather than silently forgotten.

### Configure WAL

```rust,no_run
use mt5_bridge::{JsonFileStore, OrderManager};

let store = JsonFileStore::new("orders_journal.json");
let mut manager = OrderManager::with_store(998877, Box::new(store))?;
manager.set_policy(SafetyPolicy::default());
```

---

## Multi-Pass Reconciliation Grace Period (`SafetyPolicy`)

To prevent prematurely marking asynchronously visible broker orders as rejected on a single snapshot:

- `SafetyPolicy::default()` requires at least **3 consecutive absent observations** spanning at least **30 seconds** before transitioning an unresolved `Unknown` order to `OrderState::Rejected`.
- Deal history from MT5 (`CMD_DEALS_GET`) is queried automatically during reconciliation to verify whether any executions occurred before an order is declared unplaced.
- Call `reconcile_until_settled` (or `reconcile_until_settled_async` in async runtimes) to poll until all in-flight orders are resolved.

---

## Full Attribute Verification & Mismatch Detection

When a live position or working order matches on ticket or wire identity token, `OrderManager` verifies all critical attributes:

- Direction (Buy vs Sell), Symbol, Volume, Stop Loss, and Take Profit.
- Discrepancies are flagged as `OrderState::Mismatched` with specific `AttributeMismatch` categories (e.g. `VolumeMismatch`, `ProtectionMismatch`) rather than silently accepted as clean executions.
- Operators can acknowledge verified mismatches using `acknowledge_mismatch()`.

---

## Submission Gates & Retry Safety (`retry_order`)

- When an order enters `Unknown` state, new submissions for the strategy are automatically blocked under default `UnknownBlockScope::Strategy` (configurable to `Symbol` or `Disabled`) to prevent cascading duplicate exposure.
- Calling `submit_order` with the same `client_order_id` safely short-circuits to the existing tracked order.
- To re-attempt an intent after a definitive failure, callers must use `retry_order`, which strictly enforces that the original order is definitively `Rejected` or `Cancelled` before issuing a traceable retry (`<id>-r1`).

---

## Concurrency Contract & Thread Safety (`SharedOrderManager`)

`OrderManager` is designed with single-ownership semantics (`&mut self`) for maximum single-threaded efficiency.

For multi-threaded applications, use `SharedOrderManager`:

```rust,no_run
use mt5_bridge::{Mt5Client, OrderManager, OrderRequest, SharedOrderManager};

fn example(client: Mt5Client, req: OrderRequest) -> Result<(), Box<dyn std::error::Error>> {
    let manager = OrderManager::try_new(998877)?;
    let shared = SharedOrderManager::new(manager);

    let handle = shared.clone();
    std::thread::spawn(move || {
        let _ = handle.submit_order(&client, req);
    });

    Ok(())
}
```

### Lock-free reads

Writes are serialized, but reads are not. After every mutation the manager publishes an `OrderSnapshot` through `arc-swap`, so `get_order`, `export_orders`, `lifecycle`, and `snapshot()` never wait behind an in-flight broker call:

```rust,no_run
use mt5_bridge::{OrderManager, SharedOrderManager};

let shared = SharedOrderManager::new(OrderManager::try_new(998877)?);

// Non-blocking, consistent view as of the last completed mutation.
let snapshot = shared.snapshot();
let state = snapshot.lifecycle;

// Authoritative read that never waits: None means "unknown or manager busy".
let latest = shared.try_get_order("ord-1");
```

The snapshot is slightly behind a mutation that is still in flight; use `try_get_order` (or retry) when the authoritative latest state is required.

---

## Incremental Event Processing (`apply_trade_event`)

`OrderManager` and `SharedOrderManager` directly consume live push trade notifications via `apply_trade_event`:

```rust,no_run
use mt5_bridge::{Mt5Client, OrderManager};
#[cfg(feature = "async")]
async fn example(client: &Mt5Client, mut manager: OrderManager) -> Result<(), Box<dyn std::error::Error>> {
    let mut trade_sub = client.subscribe_trade()?;
    tokio::spawn(async move {
        while let Ok(Some(event)) = trade_sub.recv_checked().await {
            manager.apply_trade_event(&event);
        }
    });
    Ok(())
}
```

This enables sub-millisecond local state transitions for fills and closes while reserving full snapshot reconciliation (`manager.reconcile(&client)`) for startup, reconnects, or periodic drift verification.

---

## Python Multi-Terminal Manager

Python `Mt5Manager` for multi-terminal dispatch:

```python
import asyncio
import os
import mt5_bridge_py as mb

async def main():
    mgr = mb.Mt5Manager()
    handle = await mgr.connect_async("main", pipe_name="mt5bridge", secret=os.environ["MT5_PIPE_SECRET"])
    acct = await handle.account_info()
    print(f"Balance: {acct.balance} {acct.currency}")
    await mgr.disconnect_all_async()

asyncio.run(main())
```

---

## Related Documents

- [Placing Orders](placing-orders.md) — market orders, pending orders, modify, close
- [API Reference](../reference/rust-api.md) — `Mt5Client` method signatures
- [Python API](../reference/python-api.md) — Python `Client` / `AsyncClient` / `Mt5Manager`
- [Streaming](streaming.md) — push trade events for `apply_trade_event`
