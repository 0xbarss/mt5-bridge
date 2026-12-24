# Troubleshooting & FAQ

## 1. "CreateNamedPipe failed — check DLL imports are enabled"

- **Cause**: MT5 blocked the EA's use of `kernel32.dll` / `advapi32.dll` to create and serve the Windows named pipe.
- **Fix**: Open MT5 → **Tools** → **Options** → **Expert Advisors** → check **"Allow DLL imports"**. Recompile and reattach the EA. This setting is required for the Windows pipe APIs and is unrelated to the removed C++ bridge DLL.

## 2. "OrderSend failed (retcode 10027)"

- **Cause**: Algorithmic trading is disabled.
- **Fix**: Click the **"Algo Trading"** button in the main MT5 toolbar (it should turn green), and ensure "Allow algorithmic trading" is checked in the EA inputs.

## 3. Pipe connection fails or times out

- **Cause**: The EA is not attached to an active chart or `MT5_PIPE_NAME` does not match the EA's `InpPipeName`.
- **Fix**: Verify the EA is running in MT5 and check `MT5_PIPE_NAME` (defaults to `mt5bridge`).

## 4. "Retcode 10014: Invalid volume in the request"

- **Cause**: The lot volume requested does not conform to the broker's minimum or lot step size.
- **Fix**: Use `info.round_lot(requested_volume)` to automatically normalize volume.

## 5. "Retcode 10016: Invalid stops (SL/TP)"

- **Cause**: Stop loss or take profit is placed too close to the current price (within broker freeze levels or stops level).
- **Fix**: Check `SymbolInfoDouble(sym, SYMBOL_TRADE_STOPS_LEVEL)` and place stops outside that distance using `info.round_price()`.

## 6. "Historical data is truncated or `copy_rates` returns fewer bars than requested"

- **Cause**: MetaTrader 5 limits the maximum number of bars saved and cached per chart by default (often 100,000 or fewer).
- **Fix**: Open MT5 → **Tools** → **Options** → **Charts** tab. Set **"Max bars in chart"** to **"Unlimited"** (or at least `1000000` / `1_000_000`), click **OK**, and restart the MT5 terminal.

## 7. Multiple terminals in the same process

- **Cause**: Each `Mt5Client` connects to one named pipe (`MT5_PIPE_NAME`, defaulting to `mt5bridge`).
- **Fix**: Use `Mt5Client::connect_with_pipe` or `Mt5Manager` to connect to multiple MT5 terminals concurrently in the same process.

## 8. Python `order_send` rejected: "a stop loss is required for every order"

- **Cause**: Stop-loss enforcement happens at the EA level via `InpRequireStopLoss` (default `true`), which rejects orders without SL. For `OrderManager`-managed orders, `SafetyPolicy.require_stop_loss` (default `true`) adds a client-side gate before the request reaches the EA.
- **Fix**: Always pass a non-zero `sl` (stop loss) when calling `order_send`, or set `InpRequireStopLoss = false` on the EA to allow orders without a stop loss. For `OrderManager`, set `SafetyPolicy { require_stop_loss: false, .. }` if your strategy intentionally submits orders without a stop loss.

## 9. Wheel build fails with `maturin build`

- **Cause**: `maturin.toml` is not a valid maturin config; maturin reads `pyproject.toml`.
- **Fix**: Use `crates/mt5-bridge-py/pyproject.toml` (with `[tool.maturin] module-name = "mt5_bridge_py"`), not `maturin.toml`.

## 10. MSRV check fails on `clap_lex` edition2024

- **Cause**: `--all-features` enables `cli` → `clap` → `clap_lex 1.1.2`, which requires edition2024 unavailable in Cargo 1.81.
- **Fix**: `clap` is pinned to 4.4.18 (clap_lex 0.6.0) in `Cargo.lock` for MSRV compatibility. CI uses `cargo +1.81.0 check --all-features`.

## 11. Fuzz targets not discoverable

- **Cause**: `fuzz/fuzz_targets/` exists with `[[bin]]` entries and `[package.metadata] cargo-fuzz = true`, but `cargo fuzz` was run from the wrong directory or the fuzz crate is not a workspace member.
- **Fix**: Run `cargo fuzz` from the repo root (not `fuzz/`). Targets are defined in `fuzz/Cargo.toml` under `fuzz/fuzz_targets/`.

---

## FAQ

### Why does `connect` ask for a password if it isn't my broker password?

**Cause:** `connect(login, password, server)` uses `password` as the **pipe secret** (`InpPipeSecret`), not the broker account password. The EA is already attached to a logged-in MT5 terminal; `login`/`server` only cross-check that the client is talking to the expected terminal session.

**Fix:** Pass the bridge pipe secret as `password`, or use `connect_with_secret(secret)` / `connect_with_pipe(pipe, secret=...)` which avoids the login/server fields entirely. Never pass your live broker account password.

### Why was my order rejected without a stop loss?

**Cause:** Bridge safety policy (`SafetyPolicy`) defaults to `require_stop_loss=true`, and the EA gate also requires `sl > 0` on every order.

**Fix:** Always pass a non-zero `sl` when calling `order_send`, or set `SafetyPolicy(require_stop_loss=False)` on the `OrderManager` if your strategy intentionally submits orders without a stop loss.

### Why are my history timestamps off by 2–3 hours?

**Cause:** By default (`InpConvertToUTC = true`), the EA converts history and event timestamps from broker server time to UTC Unix seconds. `client.ping()` returns raw broker server time (not UTC-converted), which can differ by your broker's UTC offset (often +2/+3 with DST).

**Fix:** Use `client.terminal_info()` to read `server_time_convention`, `server_utc_offset_seconds`, and `convert_to_utc`. Set `InpConvertToUTC = false` on the EA if you need raw broker server timestamps.

### Can I run this on macOS?

**Cause:** `mt5-bridge` uses Windows Named Pipes for IPC and the EA runs inside Windows MetaTrader 5. There is no native macOS MT5 terminal or named-pipe transport.

**Fix:** Run MT5 under Windows, or run MT5 under Wine on Linux and run the Rust/Python client under Wine against the Wine MT5 terminal. macOS is not supported natively.

---

## Related Documents

- [Getting Started](getting-started/install-ea.md) — installation prerequisites and setup
- [Architecture](concepts/architecture.md) — security model, IPC, state machine
- [API Reference](reference/rust-api.md) — error variants and method signatures
