# Order Lifecycle State Machine

A primary vulnerability in automated trading bridges is treating a transport failure (named pipe disconnection, socket timeout, process restart) as an order rejection. If a client blindly retries an order that was actually executed by the broker, catastrophic duplicate exposure occurs.

To prevent this, `mt5-bridge` formally models execution via a deterministic state machine:

```text
                          ┌────────────┐
                          │  Created   │
                          └─────┬──────┘
                                │
                                ▼
                          ┌────────────┐
                          │ Submitting │
                          └─────┬──────┘
                                │
         ┌──────────────────────┼───────────────────────┐
         │                      │                       │
         ▼                      ▼                       ▼
  ┌─────────────┐        ┌─────────────┐         ┌─────────────┐
  │   Accepted  │        │   Unknown   │         │  Rejected   │
  └──────┬──────┘        └──────┬──────┘         └─────────────┘
         │                      │
         │                      ▼
         │               ┌─────────────┐
         │               │  Reconcile  │
         │               └──────┬──────┘
         │                      │
         │            ┌─────────┴──────────┐
         │            │                    │
         │            ▼                    ▼
         │     ┌─────────────┐     ┌───────────────┐
         │     │  Confirmed  │     │ Still Unknown │
         │     └──────┬──────┘     └───────┬───────┘
         │            │                    │ (grace expired)
         │            │                    ▼
         │            │            ┌───────────────┐
         │            │            │   Rejected    │
         │            │            └───────────────┘
         │            │
         ▼            ▼
  ┌───────────────────────┐
  │   Partially Filled    │
  └──────────┬────────────┘
             │
             ▼
  ┌───────────────────────┐
  │        Filled         │
  └──────────┬────────────┘
             │
             ▼
  ┌───────────────────────┐
  │        Closed         │
  └───────────────────────┘
             ▲
             │
   Partial   │   Second close completes
   fill      │   of remaining volume
             ▼
  ┌───────────────────────┐
  │   PartiallyClosed     │
  │  (remaining volume)   │
  └───────────────────────┘
```

## Submission Lifecycle

| State | Meaning |
|-------|---------|
| `Created` | Order request validated, not yet submitted |
| `Submitting` | Request journaled to durable WAL, in transit to MT5 |
| `Accepted` | Broker accepted the request (pending order placed) |
| `Confirmed` | Deal confirmed for market order |
| `Partially Filled` | Only part of the requested volume executed |
| `Filled` | Full volume executed |
| `Unknown` | Response lost — flagged for reconciliation, never blindly retried |
| `Rejected` | Broker definitively rejected after multi-pass grace period |
| `Mismatched` | Live broker attributes differ from tracked intent |

## Close Lifecycle (`CloseOutcome`)

When closing a position or pending order, `mt5-bridge` records a durable `CloseOutcome` before transmission and classifies the broker's response:

| Outcome | Condition | Next State |
|---------|-----------|------------|
| Full close | `closed_volume >= requested_volume` | `Closed` |
| Partial close | `0 < closed_volume < requested_volume` | `PartiallyClosed` |
| Pending cancel | `requested_volume == 0` (pending order) | `Cancelled` |
| No fill yet | `closed_volume == 0` | Unchanged, await reconciliation |

- `Cancelled` is **reserved for pending-order cancellation only** — never used for position closes.
- A position that receives a partial close remains open with `remaining_volume` tracked from the broker-confirmed execution.
- A subsequent close on the same position can complete the remaining volume, transitioning `PartiallyClosed` → `Closed`.

## Durable Operation Intent Tracking

Close and modify operations use the same write-ahead intent journal as submissions. Before any close or modify request is transmitted, an `OperationRecord` is durably journaled with:

- **`OperationKind`**: `Send`, `Close`, `PartialClose`, `ModifySl`, `ModifyTp`, `CancelPending`, `CloseBy`
- **`before_state` / `intended_after_state`**: The lifecycle transition the operation intends
- **`request_fingerprint`**: Canonical fingerprint of the request to detect intent drift
- **`reconciled`**: Whether broker-side state has been verified after the operation

On restart, `recover_operations()` checks each journaled operation against the restored order state. An operation whose target has reached a changing `intended_after_state` is marked `Succeeded`. Otherwise the operation and its target order are marked `Unknown`, the updated state is persisted, and the lifecycle degrades so reconciliation against live broker orders, deals, and positions must resolve the outcome before another close or modify can run — so a crash mid-close never results in a blind duplicate close.

## See Also

- [Safe Order Management](../guides/safe-order-management.md) — `enforce_retention()`, `recover_operations()`, idempotency guarantees
- [Placing Orders](../guides/placing-orders.md) — client-level close/modify usage examples
- [API Reference](../reference/rust-api.md) — `OrderManager::close_position`, `close_position_volume`, `modify_order`, `recover_operations`
