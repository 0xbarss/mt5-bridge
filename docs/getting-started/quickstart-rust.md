# Quick Start — Rust

Connect to MetaTrader 5 from Rust in 3 steps.

## 1. Install the EA

Follow [Install the Expert Advisor](install-ea.md) to compile `mt5_bridge.mq5` in MetaEditor and attach it to a chart.

## 2. Add the crate

```bash
cargo add mt5-bridge
```

```toml
[dependencies]
mt5-bridge = "0.8"
tokio = { version = "1.0", features = ["full"] }
```

Enable features as needed:

```toml
mt5-bridge = { version = "0.8", features = ["async", "serde_json", "wal"] }
```

See [Configuration Reference](../reference/configuration.md) for the full feature table.

## 3. Connect

```rust,no_run
use mt5_bridge::Mt5Client;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Connect using only the pipe secret token (recommended; keeps broker
    // credentials off IPC). Read the secret from the environment, never hardcode it:
    let secret = std::env::var("MT5_PIPE_SECRET")?;
    let mut client = Mt5Client::connect_with_secret(&secret)?;

    println!("Connected to MT5!");
    client.shutdown()?;
    Ok(())
}
```

> **Multiple terminals per process.** Each `Mt5Client` owns an independent Windows Named Pipe connection. Use `Mt5Client::connect_with_pipe` or `Mt5Manager` to manage multiple MT5 terminals concurrently (see [Multi-Terminal](../guides/multi-terminal.md)).

## Next Steps

- [Python Quick Start](quickstart-python.md) — if you prefer Python
- [Placing Orders](../guides/placing-orders.md) — market orders, pending orders, modify, close
- [API Reference](../reference/rust-api.md) — full `Mt5Client` reference
- [Troubleshooting](../troubleshooting.md) — common issues & fixes
