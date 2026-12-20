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

- **Cause**: Bridge safety policy requires `sl > 0` on every order submission. The EA gate (`InpRequireSecret`/risk checks) and the client `SafetyPolicy` both enforce this; `SafetyPolicy` defaults to `require_stop_loss=True` but can be set to `require_stop_loss=False` to allow orders without a stop loss.
- **Fix**: Always pass a non-zero `sl` (stop loss) when calling `order_send`, or set `SafetyPolicy(require_stop_loss=False)` on the `OrderManager` if your strategy intentionally submits orders without a stop loss.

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

## Related Documents

- [Getting Started](getting-started.md) — installation prerequisites and setup
- [Architecture](architecture.md) — security model, IPC, state machine
- [API Reference](api-reference.md) — error variants and method signatures
