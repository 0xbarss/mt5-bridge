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

## Optional: Command Pipe Service

The optional MQL5 Service runs order and query commands on a second pipe (`<pipe>_cmd`) so they do not wait for the EA timer or event pump. The EA continues to serve events, subscriptions, and handshakes.

1. Copy [`mql5/Services/mt5_bridge_service.mq5`](../../mql5/Services/mt5_bridge_service.mq5) into MT5's `MQL5/Services/` folder and compile it in MetaEditor (`0 errors, 0 warnings`).
2. Service instances have no input properties window. Create `MQL5/Files/mt5_bridge_service.ini` with `key=value` lines using the shared input names:

    ```ini
    InpPipeName=mt5bridge
    InpPipeSecret=your_pipe_secret
    ```

3. In the Navigator, right-click **Services → Add Service**, choose `mt5_bridge_service`, then right-click the new service instance and choose **Start**.
4. Check the **Experts** log for:

    ```text
    MT5Bridge Service: command pipe ready at \\.\pipe\mt5bridge_cmd
    ```

The Rust client uses the command pipe automatically when the EA advertises `CAP_SPLIT_PIPE`; set `MT5_SPLIT_PIPE=0` to keep the client on a single pipe. Malformed or unknown settings in the config file fail service startup.

## Expert Advisor Input Parameters

Set these in the EA inputs when attaching to a chart:

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `InpMagicNumber` | `int` | `20240101` | Magic number assigned to bridge trades |
| `InpPipeName` | `string` | `"mt5bridge"` | Named pipe name (override for multi-terminal setups) |
| `InpPipeSecret` | `string` | `""` | Shared secret token for client authentication |
| `InpRequireSecret` | `bool` | `true` | Require non-empty secret before allowing init (set `false` to opt out) |
| `InpEnforceMagicNumber` | `bool` | `true` | Restrict send/modify/close to `InpMagicNumber` |
| `InpRequireStopLoss` | `bool` | `true` | Reject orders without a stop loss (`sl = 0`) |
| `InpPipeSDDL` | `string` | `"D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)"` | SDDL restricting pipe access to owner, SYSTEM, admins |
| `InpConvertToUTC` | `bool` | `true` | Convert broker history/tick timestamps to UTC |
| `InpTimerIntervalMs` | `int` | `1` | EA timer / pipe-drain loop frequency (ms) |
| `InpMaxRequestsPerTimer` | `int` | `64` | Max requests serviced per timer tick |
| `InpMaxTimerBudgetUs` | `uint` | `5000` | Max execution budget per timer tick (µs) |
| `InpAutoSelectSymbols` | `bool` | `true` | Auto-select queried symbols into Market Watch |

> **Security:** `InpPipeSecret` is the bridge authentication token, not your broker account password. Read it from `MT5_PIPE_SECRET` at runtime — never hardcode it. See [Configuration Reference](../reference/configuration.md).

## Next Steps

- [Quick Start — Rust](quickstart-rust.md) — connect from Rust
- [Quick Start — Python](quickstart-python.md) — connect from Python
- [Multi-Terminal](../guides/multi-terminal.md) — run multiple MT5 terminals/accounts
- [Configuration Reference](../reference/configuration.md) — EA inputs, env vars, crate features
