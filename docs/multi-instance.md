# Multi-Instance / Multi-Account Support

To connect to multiple MT5 terminals simultaneously on the same machine:

1. In MT5 Terminal #1:
   - When attaching `mt5_bridge` to the chart, set input parameter `InpPipeName = "mt5bridge_account1"`.
2. In MT5 Terminal #2:
   - Attach `mt5_bridge` with `InpPipeName = "mt5bridge_account2"`.
3. In Rust or Python, either connect to each pipe from a single process using `Mt5Manager` (or `Mt5Client::connect_with_pipe`), or run separate processes with `MT5_PIPE_NAME`:

```rust,no_run
# #[cfg(windows)]
# #[allow(dead_code)]
# fn demo() -> Result<(), mt5_bridge::Mt5Error> {
use mt5_bridge::{Mt5Manager, TerminalConfig};

let manager = Mt5Manager::new();
let acct1 = manager.connect(
    TerminalConfig::new("acct1", "mt5bridge_account1").with_credentials(0, "secret1", ""),
)?;
let acct2 = manager.connect(
    TerminalConfig::new("acct2", "mt5bridge_account2").with_credentials(0, "secret2", ""),
)?;

assert_eq!(manager.len(), 2);
let info1 = acct1.account_info()?;
let info2 = acct2.account_info()?;
println!("Account 1 balance: {}, Account 2 balance: {}", info1.balance, info2.balance);

manager.disconnect_all()?;
# Ok(())
# }
# fn main() {}
```

And in Python (both `asyncio.gather` and `ThreadPoolExecutor` run concurrently):

```python
import asyncio
import mt5_bridge_py as mb

async def main():
    mgr = mb.Mt5Manager()
    acct1, acct2 = await asyncio.gather(
        mgr.connect_async("acct1", pipe_name="mt5bridge_account1", secret="secret1"),
        mgr.connect_async("acct2", pipe_name="mt5bridge_account2", secret="secret2"),
    )
    info1, info2 = await asyncio.gather(acct1.account_info(), acct2.account_info())
    print(f"Account 1: {info1.balance} {info1.currency}, Account 2: {info2.balance} {info2.currency}")
    await mgr.disconnect_all_async()

asyncio.run(main())
```

Each `Mt5Client` and `TerminalHandle` owns an isolated Windows Named Pipe connection and per-instance event bus with no process-global connection state. `MT5_PIPE_NAME` is read at connect time when using `Mt5Client::connect` or `Mt5Client::connect_with_secret`.
