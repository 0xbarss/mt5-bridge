# Authentication

`mt5-bridge` authenticates clients to the MT5 Expert Advisor using a shared pipe secret token — **not** your broker account password.

## Pipe Secret vs Broker Password

The EA runs inside an MT5 terminal that is **already logged in** to a broker account. The client does not log in to the broker; it attaches to the EA's named pipe. Therefore:

| Concept | What it is | Where it's configured |
| :--- | :--- | :--- |
| **Pipe secret** (`InpPipeSecret`) | Shared token authenticating the client to the EA/service | EA input `InpPipeSecret` (served automatically to the service over a protected named pipe); client explicit secret, `MT5_PIPE_SECRET`, or `MT5_PIPE_SECRET_FILE` |
| **Broker password** | Your MetaTrader broker account password | Entered once in the MT5 terminal login dialog; **never** sent over IPC |

## Connection Methods

### `connect_with_secret(secret)` — Recommended

Pass only the pipe secret token. No login/server fields are sent over IPC:

```rust
let secret = std::env::var("MT5_PIPE_SECRET")?;
let client = Mt5Client::connect_with_secret(&secret)?;
```

```python
import os
client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
```

### `connect(login, password, server)` — Terminal Cross-Check

`password` is the pipe secret (`InpPipeSecret`), not the broker password. Non-zero `login` and non-empty `server` are cross-checked against the account/server already attached to the terminal:

```rust
let client = Mt5Client::connect(12345678, &std::env::var("MT5_PIPE_SECRET")?, "Broker-Demo")?;
```

```python
import os
client = mb.Client.connect(login=12345678, password=os.environ["MT5_PIPE_SECRET"], server="Broker-Demo")
```

### `connect_with_pipe(pipe_name, secret=...)` — Multi-Terminal

Connect directly to a named pipe for multi-instance deployments:

```rust
let client = Mt5Client::connect_with_pipe("mt5bridge_account1", 0, "secret1", "")?;
```

```python
client = mb.Client.connect_with_pipe("mt5bridge_account1", secret="secret1")
```

## Requirements

- `InpRequireSecret = true` on the EA (default) — the EA refuses unauthenticated connections.
- `InpPipeSecret` must match the secret passed from the client; when the command-pipe service is used, the EA hands the same secret to it automatically over the protected `<InpPipeName>_secret` pipe (no service INI secret needed).
- `login`/`server` cross-check (when provided) must match the terminal's active account.
- Client secret resolution uses an explicit argument first, then `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE`.

## Related Documents

- [Security Model](security-model.md) — full threat model and security layers
- [Secret Lifecycle and Pipe ACL](secret-lifecycle.md) — secret generation, storage, rotation, revocation, logging safety, pipe ACL (SDDL)
- [Architecture](architecture.md) — IPC architecture overview
- [Configuration Reference](../reference/configuration.md) — EA inputs and env vars
