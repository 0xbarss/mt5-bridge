# Getting Started

`mt5-bridge` is a fast, lightweight, unofficial native API bridge and client for **MetaTrader 5**, enabling high-performance algorithmic trading and data extraction in **Rust** and **Python**. (A C ABI was available in versions `<= 0.5.0`.)

It connects a client process to MetaTrader 5 through a local Windows Named Pipe:

1. An **MQL5 Expert Advisor** (`mt5_bridge.mq5`) runs inside MT5 as a named-pipe server.
2. A **safe, idiomatic Rust crate** (`mt5-bridge`) connects directly to the named pipe (`\\.\pipe\mt5bridge`) and provides typed models, async Tokio streams, multi-terminal management, retry stabilization, and full trade management.
3. Optional **Python bindings** (`mt5-bridge-py`) expose a sync `Client`, async `AsyncClient`, and `Mt5Manager` to Python.

---

## Prerequisites

1. **MetaTrader 5 Terminal** (installed on Windows, or running via Wine on Linux).
2. **Rust toolchain** 1.81 or newer:

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

---

## Step 1: Install the Expert Advisor in MT5

1. Open MetaTrader 5.
2. Click **File → Open Data Folder**.
3. Navigate to `MQL5/Experts/` inside the opened folder.
4. Copy [`mql5/Experts/mt5_bridge.mq5`](../mql5/Experts/mt5_bridge.mq5) into that folder.
5. Copy the [`mql5/Include/Mt5Bridge/`](../mql5/Include/Mt5Bridge/) directory into MT5's `MQL5/Include/` folder (the EA includes headers such as `Orders_Modify.mqh` from there).
6. In MT5, press **F4** to open **MetaEditor** (or double-click `mt5_bridge.mq5`).
7. Press **F7** (Compile). Ensure `0 errors, 0 warnings`. This produces `mt5_bridge.ex5`.
8. In the main MT5 terminal:
   - **Tools → Options → Expert Advisors**: check **"Allow algorithmic trading"** and **"Allow DLL imports"** (essential — the EA imports `kernel32.dll` and `advapi32.dll` for its Windows named-pipe APIs; this is unrelated to the removed C++ bridge DLL).
   - **Charts tab**: set **"Max bars in chart"** to **"Unlimited"** (or `1000000`) so deep OHLCV queries are not truncated.
   - Click **OK**.
9. Ensure the **"Algo Trading"** button in the top toolbar is **Green** (enabled).
10. From the **Navigator** (Ctrl+N), expand **Expert Advisors**, find `mt5_bridge`, and drag it onto any active chart (e.g. EURUSD).
11. Check the **Experts** tab. You should see:

    ```text
    MT5Bridge: pipe server ready — waiting for Rust client
    ```

### Expert Advisor Input Parameters

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `InpMagicNumber` | `int` | `20240101` | Magic number assigned to bridge trades |
| `InpPipeName` | `string` | `"mt5bridge"` | Named pipe name (override for multi-terminal setups) |
| `InpPipeSecret` | `string` | `""` | Shared secret token for client authentication |
| `InpRequireSecret` | `bool` | `true` | Require non-empty secret before allowing init (set `false` to opt out) |
| `InpEnforceMagicNumber` | `bool` | `true` | Restrict send/modify/close to `InpMagicNumber` |
| `InpPipeSDDL` | `string` | `"D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)"` | SDDL restricting pipe access to owner, SYSTEM, admins |
| `InpConvertToUTC` | `bool` | `true` | Convert broker history/tick timestamps to UTC |
| `InpTimerIntervalMs` | `int` | `1` | EA timer / pipe-drain loop frequency (ms) |
| `InpMaxRequestsPerTimer` | `int` | `64` | Max requests serviced per timer tick |
| `InpMaxTimerBudgetUs` | `uint` | `5000` | Max execution budget per timer tick (µs) |
| `InpAutoSelectSymbols` | `bool` | `true` | Auto-select queried symbols into Market Watch |

---

## Step 2: Running on Linux via Wine (optional)

MetaTrader 5 runs under Wine on Linux:

1. Install and run MT5 inside your Wine prefix (`wine terminal64.exe`).
2. Attach `mt5_bridge.mq5` to a chart inside MT5.
3. Wine implements Windows Named Pipes through Unix domain sockets (`\\.\pipe\mt5bridge`).
4. To run Rust examples against Wine MT5:

   ```bash
   rustup target add x86_64-pc-windows-gnu
   cargo build --target x86_64-pc-windows-gnu --example 01_account_info
   wine target/x86_64-pc-windows-gnu/debug/examples/01_account_info.exe
   ```

For Python, build `mt5_bridge_py` (`crates/mt5-bridge-py`) for `x86_64-pc-windows-gnu` and run it under Wine Python 3.11+. The extension enables the library's `async`, `serde_json`, `wal`, and `metrics` features.

---

## Step 3: Add the Rust Crate to Your Project

```bash
cargo add mt5-bridge
```

Or in `Cargo.toml`:

```toml
[dependencies]
mt5-bridge = "0.8"
tokio = { version = "1.0", features = ["full"] }
```

Enable features as needed:

```toml
mt5-bridge = { version = "0.8", features = ["async", "serde_json", "wal", "cli", "schema"] }
```

| Feature | Default? | Description |
| :--- | :--- | :--- |
| `async` | ✅ | Tokio runtime, async streams, `AsyncClient` (Python) |
| `serde_json` | ✅ | JSON serialization, `JsonFileStore` |
| `wal` | ✅ | Write-ahead log (`WalOrderStore`) |
| `cli` | ❌ | CLI binary (`mt5-bridge schema`, etc.) |
| `schema` | ❌ | JSON Schema export |
| `metrics` | ❌ | Prometheus metrics |

---

## Step 4: Connect (Rust example)

```rust,no_run
use mt5_bridge::Mt5Client;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Connect using only the pipe secret token (recommended):
    let mut client = Mt5Client::connect_with_secret("my_pipe_secret")?;

    // Alternatively: account cross-check login + pipe secret + server
    // (the password argument is the pipe secret, not the broker account password)
    // let mut client = Mt5Client::connect(12345678, "my_pipe_secret", "Broker-Demo")?;

    println!("Connected to MT5!");
    client.shutdown()?;
    Ok(())
}
```

> **Multiple terminals per process.** Each `Mt5Client` owns an independent Windows Named Pipe connection directly in Rust. Use `Mt5Client::connect_with_pipe` or `Mt5Manager` to manage multiple MT5 terminals concurrently in the same process (see [Multi-Instance](multi-instance.md)).

---

## Next Steps

- [Python API](python-api.md) — sync `Client`, async `AsyncClient`, event streaming
- [API Reference](api-reference.md) — full Rust `Mt5Client` reference
- [Architecture](architecture.md) — IPC, security, state machine, event model
- [Trading](trading.md) — order execution, positions, reconciliation, `OrderManager`
- [Streaming](streaming.md) — push ticks/bars/trade/book, backpressure
- [Benchmarks](benchmarks.md) — latency, throughput, fanout stats
- [Troubleshooting](troubleshooting.md) — common issues & fixes
