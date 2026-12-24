# Secret Lifecycle and Pipe ACL

`mt5-bridge` authenticates clients to the MT5 Expert Advisor using a shared pipe secret token (`InpPipeSecret` on the EA, `MT5_PIPE_SECRET` on the client). This document covers the full secret lifecycle: generation, storage, rotation, revocation, logging safety, and pipe access control (ACL).

## Audience

MT5 operators deploying the EA, and Rust/Python developers integrating the client. Assumes the EA is attached to a chart in MT5 with `InpRequireSecret = true` (default).

## Prerequisites

- MetaTrader 5 terminal running with `mt5_bridge.mq5` attached to a chart.
- `InpRequireSecret = true` on the EA (production default).
- `InpPipeSecret` set to a non-empty value on the EA.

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

### Storage options

| Method | Suitable for | Notes |
|--------|--------------|-------|
| `MT5_PIPE_SECRET` env var | Development, scripts, systemd services | Set in the service unit or shell profile before launching the client. |
| Windows Credential Manager | Production Windows clients | Store and retrieve via `CredRead`/`CredWrite`; never write to disk as plain text. |
| Secrets manager (HashiCorp Vault, AWS Secrets Manager, etc.) | Containerized or cloud deployments | Fetch at startup, hold in memory only. |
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
2. **Update the EA**: Set `InpPipeSecret` to the new value in the EA inputs. Set `InpRequireSecret = true`.
3. **Reload the EA**: Remove and re-add `mt5_bridge.mq5` on the chart, or restart the MT5 terminal. The EA reads `InpPipeSecret` in `OnInit()` and refuses to start if `InpRequireSecret` is true and the secret is empty.
4. **Update the client**: Set `MT5_PIPE_SECRET` to the new value in the client environment.
5. **Reconnect the client**: Call `connect_with_secret()` again with the new secret. The old secret is no longer accepted by the EA.
6. **Verify**: Confirm the new client can authenticate and place queries. Confirm that a client using the old secret receives an authentication failure.

### Rotation cadence

- **Recommended**: Every 90 days, or per organizational policy.
- **Immediate**: After any suspected secret exposure, after a developer/contractor leaves the project, or after any client machine is decommissioned.

## 4. Revocation Procedures

Revocation invalidates all existing client secrets so they can no longer authenticate.

### Revocation steps

1. **Change `InpPipeSecret`** on the EA to a new value (or empty string if `InpRequireSecret = false`, though this is not recommended for production).
2. **Reload/restart the EA** so the new secret takes effect immediately.
3. **All existing clients** using the old secret will fail `CMD_INIT` authentication with `MT5_ERR_SERVER_AUTH_FAILED` (status -4) and must reconnect with the new secret.
4. **Optionally** remove the EA from the chart or stop the MT5 terminal for complete access revocation.

### Emergency revocation

- Detach `mt5_bridge.mq5` from the chart, or stop the MT5 terminal. No new pipe connections can be accepted until the EA is restarted.
- On Windows, adjust the pipe ACL (SDDL) to remove the client user's access, then restart the EA.

## 5. Secrets Are Never Logged or Exported

### Verified controls

| Control | Implementation |
|---------|---------------|
| Secret not in EA logs | `Auth.mqh` `HandleInit()` prints "auth failed — invalid shared secret / pipe token" without including the secret value. Successful auth prints account and server only, never the secret. |
| Secret not in Rust logs | No `tracing!`/`log!` call includes the pipe secret. Error messages reference "secret" or "authentication" without revealing the value. |
| Secret not in Python logs | No Python logging emits `MT5_PIPE_SECRET` or the secret string. |
| Secret not in exported config | Configuration export (if any) omits `MT5_PIPE_SECRET`. The `.pyi` stubs and docs reference the env var name only, never a value. |
| Error messages safe | `Mt5Error` variants for auth failure state "authentication failed" or "invalid secret" without echoing the supplied value. |

### What to check before release

- Grep for `InpPipeSecret` / `MT5_PIPE_SECRET` / `pipe_secret` in all `Print()`, `tracing!`, `log!`, `print()`, and logging calls — none should emit the secret value.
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
| **Create named pipe** | The EA creates `\\.\pipe\<InpPipeName>` with the configured SDDL. |
| **Account info read** | `ACCOUNT_LOGIN` and `ACCOUNT_SERVER` are read during `CMD_INIT` for terminal cross-check. |

### Client (Rust/Python side)

| Permission | Purpose |
|------------|---------|
| **Read `MT5_PIPE_SECRET`** | The client reads the secret from the environment to authenticate. |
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
- [Configuration Reference](../reference/configuration.md) — EA inputs (`InpPipeSecret`, `InpRequireSecret`, `InpPipeSDDL`) and client env vars (`MT5_PIPE_SECRET`, `MT5_PASSWORD`, etc.)
- [Protocol Specification](../reference/protocol.md) — `CMD_INIT` handshake, `MT5_ERR_SERVER_AUTH_FAILED` status -4
- [Going-Live Checklist](../guides/going-live-checklist.md) — production deployment checklist including pipe secret and ACL review