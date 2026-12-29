# Security Model

`mt5-bridge` secures the IPC boundary between the Rust/Python client and the MetaTrader 5 Expert Advisor through multiple independent layers.

## Threat Assumptions

- All communication is strictly **local** to the machine running the MT5 terminal (Windows Named Pipes, `\\.\pipe\...`).
- The EA runs inside the MT5 terminal process and has direct access to the broker trade server.
- A compromised client process could send arbitrary trade requests; the EA must validate every command independently.

## Security Layers

| # | Layer | Mechanism | Purpose |
|---|-------|-----------|---------|
| 1 | **Local IPC Boundary** | Windows Named Pipes (`\\.\pipe\mt5bridge`) | All communication is local to the host; no network exposure. |
| 2 | **Persistent Authentication** | `CMD_INIT` handshake required | All commands rejected unless preceded by a valid authenticated handshake. |
| 3 | **Wire Protocol Versioning** | `PROTOCOL_VERSION = 11` negotiated in `CMD_INIT` | Version mismatches between client and EA are rejected immediately, guaranteeing ABI compatibility for packed structs. |
| 4 | **Shared Secret Token** | `InpPipeSecret` + `InpRequireSecret = true` | Application-level authentication. EA refuses to start without a secret; the service requires the secret handed over by the EA on the owner-protected handoff pipe. Client uses explicit secret, `MT5_PIPE_SECRET`, or `MT5_PIPE_SECRET_FILE`. |
| 5 | **Pipe Security Descriptor (ACL)** | Win32 SDDL `D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)` | Restricts pipe access to owner user, Local System, and Administrators only. |
| 6 | **Terminal Account Verification** | `ACCOUNT_LOGIN` / `ACCOUNT_SERVER` cross-check | Verifies requested account/login match the active MT5 terminal connection, preventing execution against the wrong account. |
| 7 | **Memory & Bounds Safety** | `SafeUnpack*` strict bounds checks | Rejects truncated or malformed payloads without crashing the EA event loop. |
| 8 | **Pre-Flight Validation** | Symbol trade mode, lot min/max/step, stops/freeze levels, tick size alignment | EA validates symbol enabled for trading, valid lot sizes, stop distances, price alignment before submission. |
| 9 | **Deterministic Position Resolution** | `DEAL_POSITION_ID` / `PositionSelectByTicket` | Avoids ambiguous symbol-only lookups in hedging accounts; returns `position = 0` if tracking cannot be verified. |
| 10 | **Market Watch Control** | `InpAutoSelectSymbols` | Configurable whether queries auto-select symbols into Market Watch or require them to already exist. |
| 11 | **Non-Blocking Pipe Peeking** | Buffer length check before read | Stalled/crashed client cannot freeze MT5 UI or chart timer thread. |

## Secret Handling

`InpPipeSecret` is the **bridge authentication token**, not your broker account password:

- EA reads it from its input parameters; the optional service receives it automatically from the EA over the owner-protected named pipe `\\.\pipe\<InpPipeName>_secret` (no service INI secret).
- Client reads an explicit connection secret, then `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE` (protected file path). Empty or short (<32 characters) secrets log a warning without echoing the value.
- Never hardcode the secret in client code.
- Never log or leak the secret to stdout/files; an EA preset or client secret file written to disk must be owner-readable only.
- Set `InpRequireSecret = true` on the EA and service (default) to enforce secret-based authentication.
- Legacy terminal-global handoff (`MT5_BRIDGE_PIPE_SECRET_*` names in `gvariables.dat`) is removed; startup deletes leftover variables and any secret previously used that way must be rotated.

## Authentication vs Broker Login

`connect(login, password, server)` uses `password` as the **pipe secret**, not the broker account password. The EA is already attached to a logged-in MT5 terminal; `login`/`server` only cross-check that the client is talking to the expected terminal session. Use `connect_with_secret(secret)` to avoid passing login/server fields over IPC.

## Related Documents

- [Authentication](authentication.md) — pipe secret vs broker password, login/server cross-check
- [Secret Lifecycle and Pipe ACL](secret-lifecycle.md) — secret generation, storage, rotation, revocation, logging safety, pipe ACL (SDDL)
- [Architecture](architecture.md) — IPC architecture, event processing model, queue overflow
- [Protocol Specification](../reference/protocol.md) — wire protocol, command table, struct layouts
