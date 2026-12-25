# Configuration Reference

Single source of truth for all `mt5-bridge` configuration: EA input parameters, client environment variables, and Rust crate features.

## Audience

MT5 operators setting up the EA, and Rust/Python developers configuring the client.

## Prerequisites

- MetaTrader 5 terminal running with `mt5_bridge.mq5` attached to a chart (see [Getting Started](../getting-started/install-ea.md)).

---

## 1. EA Input Parameters (`mt5_bridge.mq5`)

Set these in the EA inputs when attaching to a chart in MT5. All values can be overridden per terminal for multi-instance setups.

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `InpMagicNumber` | `int` | `20240101` | Magic number assigned to bridge trades. Must match client magic if `InpEnforceMagicNumber` is `true`. |
| `InpPipeName` | `string` | `"mt5bridge"` | Named pipe name. Override for multi-terminal setups (one pipe per terminal). |
| `InpPipeSecret` | `string` | `""` | Shared secret token for client authentication. Set a non-empty value and use `connect_with_secret()` from the client. |
| `InpRequireSecret` | `bool` | `true` | Require non-empty secret before allowing init. Set `false` to opt out (not recommended for production). |
| `InpEnforceMagicNumber` | `bool` | `true` | Restrict send/modify/close to `InpMagicNumber`. Set `false` if multiple strategies share the terminal. |
| `InpEnableKillSwitch` | `bool` | `false` | Start in the manual kill-switch block state (`Enabled`), rejecting all outgoing orders until explicitly cleared. |
| `InpKillSwitchAutoTrip` | `bool` | `false` | Enable automatic daily-loss and drawdown monitoring while orders are allowed. |
| `InpKillSwitchMaxDailyLoss` | `double` | `0.0` | Max daily loss in deposit currency before auto-trip (`0` disables). |
| `InpKillSwitchMaxDrawdownPct` | `double` | `0.0` | Max drawdown from day-start equity as a fraction before auto-trip (`0` disables; `0.05` = 5%). |
| `InpRequireStopLoss` | `bool` | `true` | Reject orders without a stop loss (`sl = 0`). Set `false` to allow unprotected orders when the strategy manages its own protection externally. |
| `InpPipeSDDL` | `string` | `"D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)"` | SDDL restricting pipe access to owner, SYSTEM, and admins (Windows only). |
| `InpConvertToUTC` | `bool` | `true` | Convert broker history/tick timestamps to UTC. Set `false` for raw broker server timestamps. |
| `InpTimerIntervalMs` | `int` | `1` | EA timer / pipe-drain loop frequency in ms. Lower = more responsive, higher CPU. |
| `InpMaxRequestsPerTimer` | `int` | `64` | Max requests serviced per timer tick. |
| `InpMaxTimerBudgetUs` | `uint` | `5000` | Max execution budget per timer tick in µs. |

> **Security:** `InpPipeSecret` is the bridge authentication token, not your broker account password. Never hardcode it in client code — read it from `MT5_PIPE_SECRET` or a secrets manager, and pass it to the service via MT5 global variable (`GlobalVariableSet("MT5_BRIDGE_PIPE_SECRET_" + secret, 1.0)`).

### Kill switch states and auto-trip

The runtime kill switch uses the wire-compatible states `Disabled` (`0`), `Enabled` (`1`), and `Tripped` (`2`):

- `Disabled` allows outgoing orders. When `InpKillSwitchAutoTrip` is enabled, this is the armed monitoring state: thresholds are evaluated on periodic runtime ticks (EA timer and command-pipe service loop) and before every order submission. A breach transitions to `Tripped` and the triggering order is rejected.
- `Enabled` is an explicit manual block. It rejects orders until explicitly changed; auto-trip evaluation does not reclassify a manual block.
- `Tripped` is the automatic/fault block, set by a threshold breach or an explicit `Trip` action. It rejects orders until explicitly reset. A `Disable` action clears either `Enabled` or `Tripped` back to `Disabled`; if the threshold is still breached, the next evaluation trips again.
- The day-start equity baseline is keyed by the server trading date (`TimeTradeServer()`). It is stored in terminal-global variables scoped by pipe name and account login, so same-day EA or service restarts reuse the persisted starting equity and a server trading-day rollover resets the baseline to current equity. The persisted equity is written before the date as a commit marker; missing or malformed pairs reinitialize from current equity. Terminal global variables may be removed after four weeks without access, in which case the next evaluation initializes a fresh baseline.

### Optional Service settings (`MQL5/Files/mt5_bridge_service.ini`)

MQL5 Service instances do not expose an input properties window. The command-pipe service reads `key=value` lines from `MQL5/Files/mt5_bridge_service.ini` using the same names and defaults as the EA inputs above (for example `InpPipeName`, risk limits, kill switch, and logging flags). Missing file means compiled defaults; unknown keys or invalid values fail service startup.

The pipe secret (`InpPipeSecret`) does **not** need to be stored in the ini file. The EA passes it to the service via an MT5 global variable before starting the service:

```cpp
// In EA code, before starting the service:
GlobalVariableSet("MT5_BRIDGE_PIPE_SECRET_" + "your_pipe_secret", 1.0);
```

The service scans global variables matching prefix `MT5_BRIDGE_PIPE_SECRET_`, extracts the secret from the variable name suffix — the secret never touches disk.

---

## 2. Client Environment Variables

Read automatically by the Rust and Python clients. Use these instead of hardcoding secrets in trading code.

| Variable | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `MT5_PIPE_SECRET` | string | `""` | Pipe authentication secret token (`InpPipeSecret`). Read via `std::env::var("MT5_PIPE_SECRET")` / `os.environ["MT5_PIPE_SECRET"]`. |
| `MT5_PASSWORD` | string | `""` | Alias for `MT5_PIPE_SECRET` (used as the `password` argument in `connect(login, password, server)`). |
| `MT5_DEMO_ACCOUNT` | string | unset | Set to `"1"` to confirm demo account for live order placement tests. |
| `MT5_LOGIN` | i64 | `0` | Account login for terminal cross-check. `0` = use the active account attached to the terminal. |
| `MT5_SERVER` | string | `""` | Broker server name for terminal cross-check. Empty = skip cross-check. |
| `MT5_PIPE_NAME` | string | `"mt5bridge"` | Custom named pipe name for multi-instance deployments. Must match the EA's `InpPipeName`. |
| `MT5_SPLIT_PIPE` | string | enabled | Set to `0`/`false` to disable the command-pipe client path and use only the main pipe. When enabled, the client uses `<pipe>_cmd` only if the EA advertises `CAP_SPLIT_PIPE` and falls back to the main pipe otherwise. |

### Async order submission

`Mt5Client::order_send_async(req)` submits [`CMD_ORDER_SEND`] with the `PIPE_FLAG_ORDER_ASYNC` header flag and returns the pipe `request_id` immediately, without awaiting the broker fill. The EA submits via MQL5 `OrderSendAsync`, so the EA thread is not blocked while the broker processes the request.

Before submission, the EA enforces `client_order_id` uniqueness and bounded in-flight capacity, reserving a slot keyed by the pipe request ID and rebinding it to the terminal `res.request_id`. Duplicate and full-table requests are rejected before `OrderSendAsync`; the reservation is rolled back on definitive immediate rejection. Internal lifecycle tracking does not depend on the trade-event subscription: accepted reservations are released exactly once on a confirmed terminal outcome (rejection, cancellation, expiry, or full fill), while `ORDER_ADD`, partial `DEAL_ADD` fills, and unresolved `ORDER_DELETE` events keep the slot active.

Correlate the resulting fill out of band through the trade-event stream (by `Mt5TradeResult.request_id` echoed to Rust, or by `client_order_id`). A missing result times out into [`Mt5Error::UnknownExecutionState`]; reconcile broker state before retrying. This does not make the broker faster — it frees the EA thread. Pipe frame formats are unchanged and `PROTOCOL_VERSION = 10` is preserved.

> **Example (Rust):** `let req_id = client.order_send_async(&req)?;`

> **Example (Rust):** `let client = Mt5Client::connect_with_secret(&std::env::var("MT5_PIPE_SECRET")?);`
>
> **Example (Python):** `client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])`

---

## 3. Rust Crate Features (`mt5-bridge`)

Set these in your `Cargo.toml`:

```toml
[dependencies]
mt5-bridge = { version = "0.9", features = ["json-audit", "wal"] }
```

| Feature | Default? | Description |
| :--- | :--- | :--- |
| `json-audit` | ✅ | JSON serialization, `JsonFileStore` |
| `wal` | ✅ | Write-ahead log (`WalOrderStore`) |
| `testing` | ❌ | Fake EA server for offline tests (`FakeEaServer`, `FakeEaConfig`) |
| `cli` | ❌ | CLI binary (`mt5-bridge schema`, etc.) |
| `schema` | ❌ | JSON Schema export |
| `metrics` | ❌ | Prometheus metrics |

The Python extension (`mt5-bridge-py`) enables `json-audit`, `wal`, `metrics`, and `testing`. The `cli` and `schema` features are not included.

---

## 4. MT5 Terminal Settings

In MT5 → **Tools → Options**:

| Section | Setting | Value |
| :--- | :--- | :--- |
| Expert Advisors | Allow algorithmic trading | Checked |
| Expert Advisors | Allow DLL imports | Checked (required for Windows named-pipe APIs) |
| Charts tab | Max bars in chart | Unlimited (or `1000000`) |
| Toolbar | Algo Trading | Green (enabled) |

---

## 5. Related Documents

- [Getting Started](../getting-started/install-ea.md) — EA installation, Wine setup
- [Secret Lifecycle and Pipe ACL](../concepts/secret-lifecycle.md) — secret generation, storage, rotation, revocation, logging safety, pipe ACL (SDDL)
- [Python crate README](../../crates/mt5-bridge-py/README.md) — Python build and install
- [API Reference](rust-api.md) — `Mt5Client` method signatures
- [Multi-Instance](../guides/multi-terminal.md) — multiple terminals/accounts
- [CHANGELOG.md](../../CHANGELOG.md) — release notes
