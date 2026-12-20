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
 │       Closed          │
 └───────────────────────┘
```
