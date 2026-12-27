# Secret Lifecycle and Pipe ACL

`mt5-bridge` authenticates clients to the MT5 Expert Advisor and optional command-pipe service using a shared pipe secret token (`InpPipeSecret` on the EA, served automatically to the service over a protected named pipe, and `MT5_PIPE_SECRET` or `MT5_PIPE_SECRET_FILE` on the client). This document covers the full secret lifecycle: generation, storage, rotation, revocation, logging safety, and pipe access control (ACL).

## Audience

MT5 operators deploying the EA, and Rust/Python developers integrating the client. Assumes the EA is attached to a chart in MT5 with `InpRequireSecret = true` (default).

## Prerequisites

- MetaTrader 5 terminal running with `mt5_bridge.mq5` attached to a chart.
- `InpRequireSecret = true` on the EA (production default).
- `InpPipeSecret` set to a non-empty value on the EA; the optional command-pipe service receives it automatically over the protected handoff pipe.

## 1. Secret Generation

The pipe secret is a shared authentication token between the client and the EA. Generate it with a cryptographically secure random source:

### Recommended methods

**OpenSSL** (any platform):

```bash
openssl rand -base64 32
```

**Python** (client or operator workstation):

```bash
python -c "import secrets; print(secrets.token_urlsafe(32))"
```

**Rust** (server-side tooling):

```rust
use rand::RngCore;
let mut buf = [0u8; 32];
rand::thread_rng().fill_bytes(&mut buf);
let secret = base64::encode(&buf);
```

### Requirements

- At least 32 bytes (256 bits) of entropy.
- Never reuse a secret across different terminals, accounts, or environments.
- Never derive the secret from predictable data (hostnames, dates, account numbers).
- Treat the secret as equivalent to a trading credential: anyone who knows it can send trade requests through the pipe.

## 2. Secret Storage

### EA side

Set `InpPipeSecret` in the EA inputs (or in the autostart preset). The EA holds it in terminal memory. If the preset is rendered to disk, the secret is plaintext in `MQL5/Presets/mt5_bridge.set` — keep that file owner-readable only (autostart `render_config.sh` uses mode `600`).

### Service side

The optional command-pipe service has no input dialog and needs no config file for the secret. The EA serves the secret on a dedicated owner-only named pipe (`\\.\pipe\<InpPipeName>_secret`) protected by `InpPipeSDDL` (owner, Local System, Administrators). The service fetches it at startup, or retries until the EA starts; both hold it in memory only and never log it. `MQL5/Files/mt5_bridge_service.ini` is only an optional non-secret settings file, and an `InpPipeSecret` entry in it is rejected so the secret is not copied to disk there.

Older builds passed the secret through terminal global variable names (`MT5_BRIDGE_PIPE_SECRET_<secret>`). That mechanism is removed: MT5 global variable names are limited to 63 characters (the 23-character prefix left only 40 characters, shorter than a 44-character 256-bit token), variables are persisted to `gvariables.dat`, are readable by other MQL5 programs, and were not deleted on rotation. EA and service startup delete any leftover variables with the legacy prefix; rotate any secret that was ever used with that mechanism.

### Client side

Read the secret from the environment at runtime — never hardcode it:

```rust
let secret = std::env::var("MT5_PIPE_SECRET")?;
let client = Mt5Client::connect_with_secret(&secret)?;
```

```python
import os
client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
```

If an explicit secret is empty, the Rust/Python client resolves sources in this order: `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE` (a file path whose content is trimmed to a single token). Empty or shorter-than-32-character secrets log a warning that does not echo the value.

### Loading sources and precedence

| Component | Supported sources (in precedence order) | Notes |
|-----------|------------------------------------------|-------|
| EA | `InpPipeSecret` input | Required when `InpRequireSecret=true` (default); startup rejects an empty required secret and logs a warning for an empty opted-out or shorter-than-32-character secret. Autostart renders `InpPipeSecret` into the EA preset from the operator's `MT5_PIPE_SECRET`. |
| Command-pipe service | Protected `\\.\pipe\<InpPipeName>_secret` handoff from the EA | No INI or environment secret is required; `InpPipeSecret` in `mt5_bridge_service.ini` is rejected. The service retries the handoff if the EA is not running yet and logs only handoff status, never the secret. |
| Rust/Python client | Explicit `connect_with_secret()`/`password` argument, then `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE` | File must contain a single token; trailing whitespace/newline is trimmed. Warnings and errors never echo secret material. |

### Storage options

| Method | Suitable for | Notes |
|--------|--------------|-------|
| `MT5_PIPE_SECRET` env var | Development, scripts, systemd services | Set in the service unit or shell profile before launching the client. |
| `MT5_PIPE_SECRET_FILE` protected file | Production clients preferring file-based secret injection | One token per file (trailing newline allowed). Restrict with `chmod 600` or `icacls`. |
| Windows Credential Manager | Production Windows clients | Store and retrieve via `CredRead`/`CredWrite`; never write to disk as plain text. |
| Secrets manager (HashiCorp Vault, AWS Secrets Manager, etc.) | Containerized or cloud deployments | Fetch at startup and pass explicitly in memory, or materialize into an owner-protected `MT5_PIPE_SECRET_FILE` for the client process. |
| `.env` file (not committed) | Local development only | Add to `.gitignore`; never commit to version control. |

### Prohibited

- Never hardcode the secret in Rust or Python source code.
- Never commit the secret to git (any branch, any history).
- Never send the secret over email, chat, or issue trackers.
- Never write the secret to log files, crash reports, or exported configuration.

## 3. Rotation Procedures

Rotate the pipe secret on a regular schedule or immediately after any suspected compromise.

### Rotation steps

1. **Generate a new secret** (see §1).
2. **Update the EA**: Set `InpPipeSecret` to the new value in the EA inputs and set `InpRequireSecret = true`.
3. **Reload the EA**: Remove and re-add `mt5_bridge.mq5` on the chart, or restart the MT5 terminal. The EA reads `InpPipeSecret` in `OnInit()` and refuses to start if `InpRequireSecret` is true and the secret is empty.
4. **Restart the service**: Restart the optional command-pipe service so it fetches the rotated secret from the reloaded EA over the protected handoff pipe. There is no service INI entry to update. If the old secret ever passed through terminal global variables, EA and service startup delete `MT5_BRIDGE_PIPE_SECRET_*` variables, and any secret previously stored in `gvariables.dat` must be treated as exposed and rotated.
5. **Update the client**: Set `MT5_PIPE_SECRET` (or update `MT5_PIPE_SECRET_FILE`) to the new value.
6. **Reconnect the client**: Call `connect_with_secret()` again with the new secret. The old secret is no longer accepted by the EA or service.
7. **Verify**: Confirm the new client can authenticate and place queries. Confirm that a client using the old secret receives an authentication failure and that no `MT5_BRIDGE_PIPE_SECRET_*` terminal global variables remain.

### Rotation cadence

- **Recommended**: Every 90 days, or per organizational policy.
- **Immediate**: After any suspected secret exposure, after a developer/contractor leaves the project, or after any client machine is decommissioned.

## 4. Revocation Procedures

Revocation invalidates all existing client secrets so they can no longer authenticate.

### Revocation steps

1. **Change `InpPipeSecret`** on the EA to a new value (or empty string if `InpRequireSecret = false`, though this is not recommended for production).
2. **Reload/restart the EA** and restart the service so the new secret is handed over and takes effect immediately.
3. **All existing clients** using the old secret will fail `CMD_INIT` authentication with `MT5_ERR_SERVER_AUTH_FAILED` (status -4) and must reconnect with the new secret.
4. **Optionally** remove the EA from the chart or stop the MT5 terminal for complete access revocation.

### Emergency revocation

- Detach `mt5_bridge.mq5` from the chart, or stop the MT5 terminal. No new pipe connections can be accepted until the EA is restarted.
- On Windows, adjust the pipe ACL (SDDL) to remove the client user's access, then restart the EA.

## 5. Secrets Are Never Logged or Exported

### Verified controls

| Control | Implementation |
|---------|---------------|
| Secret not in EA/service logs | `Auth.mqh` `HandleInit()` prints "auth failed — invalid shared secret / pipe token" without including the secret value. Successful auth prints account and server only. `Secret.mqh` warnings name only whether the secret is empty or shorter than 32 characters. `SecretHandoff.mqh` logs only handoff success/failure, never the secret. |
| Secret not in Rust logs | `src/client/secret.rs` warnings include only the source and length guidance, never the secret value. File-read errors include the path/error, never file contents. |
| Secret not in Python logs | No Python logging emits `MT5_PIPE_SECRET` or the secret string. |
| Legacy handoff removed | No code writes the secret into a terminal global variable name; EA/service startup deletes leftover `MT5_BRIDGE_PIPE_SECRET_*` variables. Service handoff uses the owner-protected `<InpPipeName>_secret` pipe and rejects `InpPipeSecret` in its optional settings file. |
| Secret not in exported config | Configuration export (if any) omits `MT5_PIPE_SECRET`. The `.pyi` stubs and docs reference the env var name only, never a value. |
| Error messages safe | `Mt5Error` variants for auth failure state "authentication failed" or "invalid secret" without echoing the supplied value. |

### What to check before release

- Grep for `InpPipeSecret` / `MT5_PIPE_SECRET` / `MT5_PIPE_SECRET_FILE` / `pipe_secret` in all `Print()`, `tracing!`, `log!`, `print()`, and logging calls — none should emit the secret value.
- Grep for `GlobalVariableSet` with the legacy `MT5_BRIDGE_PIPE_SECRET_` prefix and for `GlobalVariablesTotal(` in EA/service sources — only the legacy cleanup helper may touch the legacy prefix.
- Grep for `env::var("MT5_PIPE_SECRET")` / `os.environ["MT5_PIPE_SECRET"]` — the read is fine, but the value must not be passed to any logging or output API.

## 6. Pipe ACL (SDDL)

The EA creates the named pipe with a Security Descriptor Definition Language (SDDL) string that restricts which Windows users can open the pipe:

```
D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)
```

### SDDL breakdown

| Component | Meaning |
|-----------|---------|
| `D:` | Discretionary ACL (access control). |
| `P` | Protected — the DACL cannot be inherited or modified by parent objects. |
| `(A;;GA;;;SY)` | Allow **Generic All** access to **Local System** (`SY`). |
| `(A;;GA;;;BA)` | Allow **Generic All** access to **Built-in Administrators** (`BA`). |
| `(A;;GA;;;OW)` | Allow **Generic All** access to the **Owner** (`OW`) — the user who created the pipe (the EA process user). |

### What this means

- **Only** the pipe owner (the user running MT5), Local System, and Administrators can connect to the pipe.
- Standard/limited users, other interactive users, and service accounts running under different identities are **denied** access by default.
- This is a **Windows-only** control. Under Wine on Linux, named pipes are mapped to Unix domain sockets and the Windows SDDL is not enforced — ACL testing requires a real Windows host.

## 7. Exact Permissions Required

### EA (MT5 side)

| Permission | Purpose |
|------------|---------|
| **Allow algorithmic trading** | Required for the EA to send orders to the broker. MT5 → Tools → Options → Expert Advisors → "Allow algorithmic trading". |
| **Allow DLL imports** | Required for the EA to call Win32 named-pipe APIs (`CreateNamedPipeW`, `ConvertStringSecurityDescriptorToSecurityDescriptorW`, etc.). MT5 → Tools → Options → Expert Advisors → "Allow DLL imports". |
| **Read `InpPipeSecret` input** | The EA reads the secret from its own input parameters at `OnInit()`. |
| **Serve protected handoff pipe** | The EA serves `InpPipeSecret` to the optional service on `\\.\pipe\<InpPipeName>_secret` using the configured `InpPipeSDDL`; the service holds it in memory only. |
| **Create named pipe** | The EA creates `\\.\pipe\<InpPipeName>` with the configured SDDL. |
| **Account info read** | `ACCOUNT_LOGIN` and `ACCOUNT_SERVER` are read during `CMD_INIT` for terminal cross-check. |

### Client (Rust/Python side)

| Permission | Purpose |
|------------|---------|
| **Read `MT5_PIPE_SECRET` / `MT5_PIPE_SECRET_FILE`** | The client reads the secret from the environment or a protected file. |
| **Open named pipe** | The client opens `\\.\pipe\<InpPipeName>` (Windows) or the Wine-mapped socket (Linux). |
| **Same user as EA (or SYSTEM/admin)** | Due to the pipe SDDL, the client process must run as the same Windows user as the EA, or as Local System / Administrator. |
| **No broker credentials needed** | The client never needs the broker account password — only the pipe secret. |

## 8. Windows User and Service Context

The pipe ACL ties access to the Windows user identity:

- **Interactive user**: If MT5 runs under an interactive user (e.g., `DOMAIN\trader`), the client must run under the same user to open the pipe.
- **Windows service**: If MT5 runs as a service (e.g., Local System), the client must also run as Local System or as an Administrator to be granted access by the SDDL.
- **Different users**: A client running as a different standard user will receive `ERROR_ACCESS_DENIED` when opening the pipe. This is expected behavior — adjust the SDDL (`InpPipeSDDL`) only if you understand the security implications.
- **Under Wine/Linux**: The SDDL is not enforced. ACL behavior can only be validated on a real Windows host with multiple user accounts.

## 9. Related Documents

- [Security Model](security-model.md) — full threat model and security layers (1-11)
- [Authentication](authentication.md) — pipe secret vs broker password, connection methods
- [Configuration Reference](../reference/configuration.md) — EA inputs (`InpPipeSecret`, `InpRequireSecret`, `InpPipeSDDL`) and client env vars (`MT5_PIPE_SECRET`, `MT5_PIPE_SECRET_FILE`, `MT5_PASSWORD`, etc.)
- [Protocol Specification](../reference/protocol.md) — `CMD_INIT` handshake, `MT5_ERR_SERVER_AUTH_FAILED` status -4
- [Going-Live Checklist](../guides/going-live-checklist.md) — production deployment checklist including pipe secret and ACL review