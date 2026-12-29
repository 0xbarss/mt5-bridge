# Install the Expert Advisor

The `mt5_bridge.mq5` Expert Advisor runs inside MetaTrader 5 as a named-pipe server. It accepts connections from Rust and Python clients over Windows Named Pipes.

## Prerequisites

1. **MetaTrader 5 Terminal** (installed on Windows, or running via Wine on Linux — see [Running on Linux via Wine](wine-linux.md)).
2. **MT5 settings** (Tools → Options):
   - **Expert Advisors**: check **"Allow algorithmic trading"** and **"Allow DLL imports"** (the EA imports `kernel32.dll` and `advapi32.dll` for its Windows named-pipe APIs; this is unrelated to the removed C++ bridge DLL).
   - **Charts tab**: set **"Max bars in chart"** to **"Unlimited"** (or `1000000`) so deep OHLCV queries are not truncated.
   - Click **OK**.
3. Enable the **"Algo Trading"** button in the top toolbar (it should turn green).

## Install Steps

1. Open MetaTrader 5.
2. Click **File → Open Data Folder**.
3. Navigate to `MQL5/Experts/` inside the opened folder.
4. Copy [`mql5/Experts/mt5_bridge.mq5`](../../mql5/Experts/mt5_bridge.mq5) into that folder.
5. Copy the [`mql5/Include/Mt5Bridge/`](../../mql5/Include/Mt5Bridge/) directory into MT5's `MQL5/Include/` folder (the EA includes headers such as `Orders_Modify.mqh` from there).
6. Press **F4** to open **MetaEditor** (or double-click `mt5_bridge.mq5`).
7. Press **F7** (Compile). Ensure `0 errors, 0 warnings`. This produces `mt5_bridge.ex5`.
8. From the **Navigator** (Ctrl+N), expand **Expert Advisors**, find `mt5_bridge`, and drag it onto any active chart (e.g. EURUSD).
9. Check the **Experts** tab. You should see:

    ```text
    MT5Bridge: pipe server ready — waiting for Rust client
    ```

## Optional: Install the Command Pipe Service

The optional MQL5 Service runs order and query commands on a second pipe (`<pipe>_cmd`) so they do not wait for the EA timer or event pump. The EA continues to serve events, subscriptions, and handshakes.

The Service has no input properties window in MT5. No service config file is needed for initialization: the running EA automatically hands the pipe secret to the service over a dedicated protected named pipe (`<InpPipeName>_secret`) restricted to the same owner/SYSTEM/admin descriptor as the main pipe. Optional non-secret service settings may still be placed in `MQL5/Files/mt5_bridge_service.ini` (`key=value` lines; storing `InpPipeSecret` there is rejected).

1. Copy [`mql5/Services/mt5_bridge_service.mq5`](../../mql5/Services/mt5_bridge_service.mq5) into MT5's `MQL5/Services/` folder and compile it as above.
2. Ensure the EA is loaded with a non-empty `InpPipeSecret` when `InpRequireSecret = true` (default). The EA serves the secret to the service while running.
3. From the **Navigator** (Ctrl+N), expand **Services**, right-click **Services → Add Service**, choose `mt5_bridge_service`, then right-click the new service instance and choose **Start**.
4. Check the **Experts** tab. You should see:

   ```text
   MT5Bridge Service: loaded settings from mt5_bridge_service.ini
   MT5Bridge Service: pipe secret received from bridge EA over protected pipe
   MT5Bridge Service: command pipe ready at \\.\pipe\mt5bridge_cmd
   ```

   The `loaded settings` line appears only when the optional non-secret settings file exists; otherwise compiled defaults are used. If the service starts before the EA, it logs that it is waiting for the pipe secret and accepts the command pipe connection once the EA hands it over. Empty or shorter-than-32-character secrets log a warning without printing the value. Older builds left `MT5_BRIDGE_PIPE_SECRET_*` terminal global variables behind; EA and service startup remove them and log how many were deleted. Rotate any secret that was ever passed through that old mechanism.

The Rust client uses the command pipe automatically when the EA advertises `CAP_SPLIT_PIPE`; set `MT5_SPLIT_PIPE=0` to keep the client on a single pipe. If `MT5_SPLIT_PIPE` is enabled and the command pipe `<pipe>_cmd` is unavailable, the client fails closed with an error instead of falling back to the main EA pipe. Malformed or unknown settings in the config file fail service startup.

## Async Order Submission (`order_send_async`)

`Mt5Client::order_send_async(req)` submits an order fire-and-forget: it returns the pipe `request_id` immediately without waiting for the broker fill. The EA submits via MQL5 `OrderSendAsync`, so the EA thread is not blocked while the broker processes the request.

- `Mt5Client::order_send_async` validates the request locally before sending. Correlate the resulting outcome out of band through the trade-event stream, by `TradeEvent.request_id` (echoing the pipe `request_id`), `Mt5TradeResult.request_id`, or `client_order_id`.
- EA-side async rejections (validation, kill-switch/risk checks, duplicate/full in-flight table, immediate `OrderSendAsync` failure, or terminal `TRADE_TRANSACTION_REQUEST` rejection) emit a structured `EVENT_TRADE` (`WTX_REQUEST`) carrying `request_id` and `retcode` so callers receive a definitive rejection instead of timing out.
- A missing result times out into [`Mt5Error::UnknownExecutionState`]; reconcile broker state before retrying.
- The EA checks the client order id and bounded in-flight capacity before submission, reserving a slot keyed by request ID and rolling it back only on definitive immediate rejection. Duplicate client order ids and full-table requests are rejected before `OrderSendAsync` is called; accepted or uncertain requests stay tracked for correlation through `TRADE_TRANSACTION_REQUEST`.
- Internal lifecycle tracking is independent of trade-event subscriptions. Reservations are released once on a confirmed terminal outcome (rejection, cancellation, expiry, or full fill); intermediate `ORDER_ADD`, partial `DEAL_ADD`, and unresolved `ORDER_DELETE` events keep them active.
- Batch submission (`order_send_batch`) stays synchronous.

See [Configuration Reference](../reference/configuration.md) for env-var details.

## Expert Advisor Input Parameters

Set these in the EA inputs when attaching to a chart:

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `InpMagicNumber` | `int` | `20240101` | Magic number assigned to bridge trades |
| `InpPipeName` | `string` | `"mt5bridge"` | Named pipe name (override for multi-terminal setups) |
| `InpPipeSecret` | `string` | `""` | Shared secret token for client authentication; automatically handed to the optional command-pipe service over a protected pipe |
| `InpRequireSecret` | `bool` | `true` | Require non-empty secret before allowing init (set `false` to opt out) |
| `InpEnforceMagicNumber` | `bool` | `true` | Restrict send/modify/close to `InpMagicNumber` |
| `InpEnableKillSwitch` | `bool` | `false` | Start in the manual kill-switch block state (`Enabled`) |
| `InpKillSwitchAutoTrip` | `bool` | `false` | Enable automatic daily-loss/drawdown monitoring while orders are allowed |
| `InpKillSwitchMaxDailyLoss` | `double` | `0.0` | Max daily loss before auto-trip (`0` disables) |
| `InpKillSwitchMaxDrawdownFraction` | `double` | `0.0` | Max drawdown fraction from day-start equity before auto-trip (`0` disables; `0.05` = 5%; valid range `0..1`) |
| `InpRequireStopLoss` | `bool` | `true` | Reject orders without a stop loss (`sl = 0`) |
| `InpPipeSDDL` | `string` | `"D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)"` | SDDL restricting pipe access to owner, SYSTEM, admins |
| `InpConvertToUTC` | `bool` | `true` | Convert broker history/tick timestamps to UTC |
| `InpTimerIntervalMs` | `int` | `1` | EA timer / pipe-drain loop frequency (ms) |
| `InpMaxRequestsPerTimer` | `int` | `64` | Max requests serviced per timer tick |
| `InpMaxTimerBudgetUs` | `uint` | `5000` | Max execution budget per timer tick (µs) |
| `InpAutoSelectSymbols` | `bool` | `true` | Auto-select queried symbols into Market Watch |

> **Kill switch:** `Enabled` is the manual block and `Tripped` is the automatic/fault block; both reject outgoing orders until explicitly cleared. With `InpKillSwitchAutoTrip` enabled, thresholds are evaluated on timer ticks and before order submission while the switch is in the order-allowed `Disabled` state. The day-start equity baseline resets on server trading-day rollover and survives same-day EA/service restarts through scoped terminal-global variables. See [Configuration Reference](../reference/configuration.md) for the state semantics.

> **Security:** `InpPipeSecret` is the bridge authentication token, not your broker account password. Set it in the EA input parameters; the EA serves it to the optional command-pipe service over the owner-protected handoff pipe, so no service INI file or separate copy is needed. Client processes load it from `MT5_PIPE_SECRET` or `MT5_PIPE_SECRET_FILE`. The EA does not write the secret to terminal global variables; legacy `MT5_BRIDGE_PIPE_SECRET_*` variables are removed at startup. See [Configuration Reference](../reference/configuration.md) and [Secret Lifecycle](../concepts/secret-lifecycle.md).

## Next Steps

- [Quick Start — Rust](quickstart-rust.md) — connect from Rust
- [Quick Start — Python](quickstart-python.md) — connect from Python
- [Multi-Terminal](../guides/multi-terminal.md) — run multiple MT5 terminals/accounts
- [Configuration Reference](../reference/configuration.md) — EA inputs, env vars, crate features
