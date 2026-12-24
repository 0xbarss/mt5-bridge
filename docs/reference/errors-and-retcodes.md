# Errors & Return Codes

All `mt5-bridge` client methods return `Result<T, Mt5Error>`. Errors are grouped below by how they should be handled, matching the project's core invariant: **never retry an ambiguous outcome without reconciling first**.

## Safe to Retry

These errors indicate a transmission or configuration problem that did not reach the broker. Retrying is safe.

| Variant | Description | Action |
| :--- | :--- | :--- |
| `TransmissionFailed(description)` | Order transmission to the IPC pipe failed prior to broker submission. | Retry immediately or after a short backoff. |
| `PipeDisconnected` | Named pipe disconnected or communication broken. | Reconnect, then reconcile before retrying any in-flight orders. |
| `InvalidRequest(message)` | Invalid request parameters. | Fix the request parameters, then resubmit. |
| `ConfigError(message)` | Configuration error. | Fix configuration, then reconnect. |
| `ChannelDisconnected` | Async stream receiver/sender disconnected. | Recreate the stream subscription. |
| `InitFailed(status)` | Bridge handshake or named pipe connection failed. | Verify MT5 terminal is running, EA is attached, pipe name/secret match. |

## Ambiguous — Reconcile First

These errors mean the order may or may not have reached the broker. **Never blindly retry.** Call `OrderManager::reconcile(&client)` or `reconcile_until_settled()` first to determine the actual state.

| Variant | Description | Action |
| :--- | :--- | :--- |
| `UnknownExecutionState { symbol, client_order_id, description }` | Communication lost after order transmitted; order state is ambiguous. | Reconcile against live MT5 positions and deal history before deciding to retry or cancel. |
| `UnresolvedUnknownOrders { symbol, client_order_ids }` | Submission blocked by unresolved `Unknown` orders. | Resolve all unknown orders first via reconciliation. |
| `PositionsTruncated { returned, total }` | Positions snapshot truncated. | Page through results or use `positions_filtered()`. |
| `OrdersTruncated { returned, total }` | Working orders snapshot truncated. | Page through results or use `pending_orders_filtered()`. |
| `HistoryOrdersTruncated { returned, capacity }` | Historical orders snapshot truncated. | Paging is automatic; no action needed. |

## Do Not Retry

These errors indicate a definitive rejection or configuration problem. Retrying without changes will fail again.

| Variant | Description | Action |
| :--- | :--- | :--- |
| `OrderSendFailed { symbol, retcode, description }` | Order rejected by MT5 terminal/trade server. | Inspect `retcode` with `mt5_retcode_description()`; fix stops/volume/price before resubmitting. |
| `OrderCloseFailed { ticket, retcode, description }` | Position closure/cancellation rejected. | Inspect `retcode`; verify the ticket is valid and the position is still open. |
| `OrderModifyFailed { ticket, retcode, description }` | SL/TP modification rejected. | Inspect `retcode`; verify stops are outside broker freeze levels. |
| `OwnershipMismatch { ticket, expected_magic, actual_magic }` | Magic number does not match strategy ownership. | Use the correct magic number or disable `InpEnforceMagicNumber` on the EA. |
| `AlreadyConnected` | Another client already holds this named pipe. | Use `connect_with_pipe` with a distinct pipe name, or `Mt5Manager` for multiple terminals. |
| `ClientOrderIdConflict { client_order_id, reason }` | Client order ID conflicts with an existing tracked order. | Use a different `client_order_id` or short-circuit to the existing order. |
| `RetryNotAllowed { client_order_id, reason }` | Retry not allowed — original order not definitively rejected/cancelled. | Resolve the original order first. |
| `PersistenceError(message)` | Order state persistence (write-ahead journal) error. | Check disk space and journal path permissions. |
| `PreflightRejected(message)` | Order rejected by preflight validation or EA risk gate before transmission. | Fix order parameters (SL, volume, stops) and resubmit. |
| `RiskRejected { rule, detail }` | Order rejected by a pre-trade risk rule. | Review risk policy before resubmitting. |
| `ServerAuthFailed` | Server authentication or pipe peer verification failed. | Verify pipe secret matches EA `InpPipeSecret`. |
| `UnsupportedFeature(name)` | Requested feature or command unsupported by connected peer. | Upgrade EA and client to matching protocol versions. |
| `DealHistoryTruncated { returned, capacity }` | Retained for compatibility; deal history is paged automatically. | No action needed. |
| `InvalidTimeRange { start, end }` | Query start timestamp > end timestamp. | Swap start/end timestamps. |
| `Other(message)` | General internal bridge error. | Inspect the message; check logs. |

## Not an Error — Count Responses

For count-response commands, a non-negative `status` is the returned count (not an error):

- `CMD_SYMBOLS_TOTAL`, `CMD_HISTORY_ORDERS_TOTAL`: status = number of matching items.
- `CMD_RATES`: status = number of returned bars (`0` = no bars).

## Return Code Translator

Look up any MT5 trade retcode:

```rust
use mt5_bridge::mt5_retcode_description;

let msg = mt5_retcode_description(10016);
// "TRADE_RETCODE_INVALID_STOPS: Invalid stops (SL/TP) in the request"
```

Common retcodes:

| Retcode | Constant | Meaning |
| :---: | :--- | :--- |
| `10009` | `TRADE_RETCODE_DONE` | Order executed successfully. |
| `10008` | `TRADE_RETCODE_PLACED` | Pending order placed. |
| `10013` | `TRADE_RETCODE_INVALID_VOLUME` | Invalid volume. |
| `10014` | `TRADE_RETCODE_INVALID_STOPS` | Invalid stops (SL/TP). |
| `10018` | `TRADE_RETCODE_MARKET_CLOSED` | Market is closed. |
| `10019` | `TRADE_RETCODE_NO_MONEY` | Insufficient funds. |
| `10027` | `TRADE_RETCODE_TRADE_DISABLED` | Algorithmic trading disabled. |

## Related Documents

- [API Reference](../reference/rust-api.md) — full `Mt5Error` variant reference and method signatures
- [Order Lifecycle](../concepts/order-lifecycle.md) — deterministic execution state machine, reconciliation
- [Safe Order Management](../guides/safe-order-management.md) — `OrderManager`, `SafetyPolicy`, `UnknownBlockScope`
