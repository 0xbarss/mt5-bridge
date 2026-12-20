# Order Lifecycle State Machine

A primary vulnerability in automated trading bridges is treating a transport failure (named pipe disconnection, socket timeout, process restart) as an order rejection. If a client blindly retries an order that was actually executed by the broker, catastrophic duplicate exposure occurs.

To prevent this, `mt5-bridge` formally models execution via a deterministic state machine:

```text
                      ┌───────────────┐
                      │    Created    │
                      └───────┬───────┘
                              │
                              ▼
                      ┌───────────────┐
                      │  Submitting   │
                      └───────┬───────┘
                              │
        ┌─────────────────────┼─────────────────────┐
        │                     │                     │
        ▼                     ▼                     ▼
 ┌─────────────┐     ┌─────────────┐     ┌─────────────┐
 │  Accepted   │     │   Unknown   │     │  Rejected   │
 └──────┬──────┘     └──────┬──────┘     └─────────────┘
        │                   │
        │                   ▼
        │             ┌─────────────┐
        │             │  Reconcile  │
        │             └──────┬──────┘
        │                    │
        │          ┌─────────┴─────────┐
        │          │                   │
        │          ▼                   ▼
        │   ┌───────────┐     ┌───────────────┐
        │   │ Confirmed │     │   Still Unknown │
        │   └─────┬─────┘     └───────┬───────┘
        │         │                   │ (grace expired)
        │         │                   ▼
        │         │           ┌───────────────┐
        │         │           │   Rejected    │
        │         │           └───────────────┘
        │         │
        ▼         ▼
 ┌───────────────────┐
 │ Partially Filled  │
 └─────────┬─────────┘
           │
           ▼
 ┌───────────────────┐
 │      Filled       │
 └─────────┬─────────┘
           │
           ▼
 ┌───────────────────┐
 │      Closed       │
 └───────────────────┘
```

## Core Invariant: `Transport failure ≠ order rejection`

An order whose confirmation was lost over the wire is never assumed dead. It enters `OrderState::Unknown`, blocks further submissions under `UnknownBlockScope::Strategy`, and initiates multi-pass verification against MT5 live positions and deal history via `manager.reconcile(&client)`. Only when definitive absence is confirmed across consecutive observations spanning the grace period (default: 3 passes and 30 seconds) is the order marked `Rejected`.

## States

| State | Meaning |
| :--- | :--- |
| `Created` | Order intent created locally, not yet transmitted. |
| `Submitting` | Order transmitted to MT5, awaiting confirmation. |
| `Accepted` | Broker accepted the order (deal/position confirmed). |
| `Unknown` | Transport failure after submission; execution status ambiguous. Do **not** blindly retry — reconcile first. |
| `Rejected` | Definitively rejected by broker or confirmed absent after grace period. |
| `Partially Filled` | Order partially filled; remaining volume still working. |
| `Filled` | Order executed in full. |
| `Closed` | Position closed. |

## OrderState Values (Rust)

| Value | When set |
| :--- | :--- |
| `Submitting` | Before/while waiting for broker confirmation. |
| `Filled` | Executed in full as immediate deal. |
| `Placed` | Placed as working pending order. |
| `PartiallyFilled` | Partially filled. |
| `Rejected` | Definitively rejected or absent after grace period. |
| `Cancelled` | Order cancelled by client or broker. |
| `Unknown` | Confirmation lost; reconciliation required. |
| `Mismatched` | Live attributes (symbol, volume, SL, TP) disagree with intent. |

## Reconciliation

`OrderManager::reconcile(&client)` queries active positions (`CMD_POSITIONS_GET`), pending orders (`CMD_ORDERS_GET`), and historical deals (`CMD_DEALS_GET`), establishing an exact baseline of current broker exposure. Call it on startup and after reconnects.

Use `reconcile_until_settled` (or `reconcile_until_settled_async`) to poll until all in-flight orders are resolved.

## Related Documents

- [Architecture](architecture.md) — event processing model, queue overflow
- [Safe Order Management](../guides/safe-order-management.md) — `OrderManager` usage, `SafetyPolicy`, `UnknownBlockScope`
