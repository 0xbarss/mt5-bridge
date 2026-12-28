# Going-Live Checklist

Use this checklist before running `mt5-bridge` against a live (non-demo) account. Every item should be verified on a **demo account first**.

## 1. Account & Environment

- [ ] Tested on a **demo account** first — never go live without demo validation
- [ ] `MT5_DEMO_ACCOUNT=1` is understood: it only confirms demo eligibility for live-order integration tests; it does not restrict which account you trade
- [ ] The MT5 terminal is logged in to the intended broker/server
- [ ] `InpConvertToUTC` is set as desired (`true` = UTC timestamps, `false` = raw broker server time)
- [ ] Server time convention understood: check `terminal_info().server_time_convention`, `server_utc_offset_seconds`, `convert_to_utc`

## 2. Security & Authentication

- [ ] `InpRequireSecret = true` on the EA (default)
- [ ] `InpPipeSecret` set to a strong, unique 32+ character token — never `"test"` in production
- [ ] Command-pipe service receives `InpPipeSecret` from the EA over the protected handoff pipe (no secret stored in `mt5_bridge_service.ini`)
- [ ] Client pipe secret read from environment (`MT5_PIPE_SECRET` / `MT5_PIPE_SECRET_FILE`) or secrets manager — **never hardcoded**
- [ ] Pipe secret never logged or leaked to stdout/files
- [ ] Any secret previously passed through legacy `MT5_BRIDGE_PIPE_SECRET_*` terminal global variables has been rotated and the variables removed
- [ ] `InpEnforceMagicNumber = true` and client magic matches `InpMagicNumber` (`EA_DEFAULT_MAGIC = 20240101`)
- [ ] `InpRequireStopLoss = true` on the EA (default) — rejects orders without a stop loss; set `false` only if the strategy manages its own protection externally
- [ ] `InpPipeSDDL` restricts pipe access to owner/SYSTEM/admins (Windows)
- [ ] Broker account password **never** passed to `connect()` or `connect_with_pipe()` — `password` is the pipe secret

## 3. Trade Safety

- [ ] `SafetyPolicy.require_stop_loss = true` (default) — every order must have `sl > 0`
- [ ] If your strategy intentionally submits orders without SL, set `require_stop_loss = false` deliberately and document the risk
- [ ] Stop losses placed outside broker freeze/stops level — use `symbol_info().round_price()` and check `trade_stops_level`
- [ ] Volume normalized with `symbol_info().round_lot()` before sending
- [ ] Order comments within 31-byte MT5 limit (truncated at UTF-8 character boundary)
- [ ] Magic number policy documented — which strategy uses which `InpMagicNumber`

## 4. Connection & Reconciliation

- [ ] `OrderManager.reconcile(client)` called on startup and after reconnects
- [ ] `reconcile_until_settled()` used to wait for in-flight orders to resolve
- [ ] `OrderState::Unknown` handled — never blindly retry; reconcile first
- [ ] `SafetyPolicy` multi-pass grace period understood (default: 3 absent observations over 30s before `Unknown` → `Rejected`)
- [ ] `UnknownBlockScope` configured appropriately (`Strategy` default prevents cascading duplicates)

## 5. Durability

- [ ] `JsonFileStore` (snapshot journal) or `WalOrderStore` (WAL) configured for production order persistence
- [ ] WAL journal path on durable storage with adequate disk space
- [ ] WAL integrity is checked read-only (`WalOrderStore.verify_file()`, `WalOrderStore.verify()`, or `mt5-bridge doctor --wal <path>`) periodically to detect corruption
- [ ] Crash recovery tested: kill process mid-submission, restart, confirm `Submitting` orders → `Unknown` → reconciled

## 6. Observability

- [ ] `metrics` feature enabled and `stats()` monitored (uptime, requests, drops, latency percentiles)
- [ ] `events_dropped_total()` and `get_orphan_count()` monitored — sustained drops indicate consumer lag
- [ ] `session_state_stream()` monitored for `Degraded` / `Stopped` transitions
- [ ] Pipe disconnect handled — `subscribe_disconnect()` or `session_state_stream()` subscribed

## 7. MT5 Terminal

- [ ] "Allow algorithmic trading" checked (Algo Trading button green)
- [ ] "Allow DLL imports" checked (required for named-pipe APIs)
- [ ] "Max bars in chart" set to Unlimited (≥ 1,000,000)
- [ ] EA compiled with `0 errors, 0 warnings` under MetaEditor
- [ ] EA attached to chart and Experts tab shows `pipe server ready`
- [ ] EA reloaded after any `.mqh` change (copying `.ex5` to disk does not update the running instance)

## 8. Network / Pipe

- [ ] Named pipe name matches between EA (`InpPipeName`) and client (`MT5_PIPE_NAME` or `connect_with_pipe`)
- [ ] Only one client holds a given pipe at a time (pipe access is exclusive) — use `Mt5Manager` / distinct pipe names for multiple terminals
- [ ] Wine Named Pipe latency understood if running under Wine (first connect can take up to 30s)

## 9. Pre-Flight

- [ ] All integration tests pass under Wine against live MT5 demo with `MT5_PIPE_SECRET=test MT5_DEMO_ACCOUNT=1 MT5_REQUIRE_LIVE=1`
- [ ] `cargo fmt --all -- --check` clean
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings` clean
- [ ] `cargo test --all-features -p mt5-bridge` all suites pass
- [ ] No `.unwrap()`/`.expect()` in production code (tests only)

> **Risk disclaimer:** Trading foreign exchange, CFDs, and cryptocurrencies carries a high level of risk. `mt5-bridge` is an unofficial open-source project not affiliated with MetaQuotes Ltd. Always test on a Demo account before running live strategies.
