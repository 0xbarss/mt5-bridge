# Contributing to mt5-bridge

Thank you for your interest in contributing to **mt5-bridge**! Whether you are reporting a bug, improving the documentation, submitting a pull request, or adding language bindings, your help is greatly appreciated.

---

## Table of Contents

- [Code of Conduct](#code-of-conduct)
- [How Can I Contribute?](#how-can-i-contribute)
  - [Reporting Bugs](#reporting-bugs)
  - [Suggesting Features](#suggesting-features)
  - [Submitting Pull Requests](#submitting-pull-requests)
- [Development Setup](#development-setup)
  - [Prerequisites](#prerequisites)
  - [Cloning & Building](#cloning--building)
  - [Testing](#testing)
- [Commit Message Conventions](#commit-message-conventions)
- [Code Style Guidelines](#code-style-guidelines)
  - [Rust](#rust)
  - [MQL5](#mql5)
- [Pull Request Process](#pull-request-process)

---

## Code of Conduct

We aim to foster an open, welcoming, and respectful community. Please be considerate and constructive in all issues, pull requests, and discussions.

---

## How Can I Contribute?

### Reporting Bugs

If you find a bug or unexpected behavior:
1. Search existing [GitHub Issues](https://github.com/0xbarss/mt5-bridge/issues) to verify it hasn't already been reported.
2. If not found, open a new issue with:
   - A clear, descriptive title.
   - Steps to reproduce the issue.
   - Expected vs. actual behavior.
   - Your environment details: OS version, MT5 build/version, Rust version, broker name (if relevant).
   - Any relevant logs from the MT5 Experts tab or Rust tracing output.

### Suggesting Features

Feature requests are welcome! When opening an issue for a feature idea, please describe:
- The problem you are trying to solve or the motivation behind the feature.
- Proposed solution or API design.
- Any trade-offs, edge cases, or backwards-compatibility considerations.

### Submitting Pull Requests

1. Fork the repository on GitHub.
2. Create a feature or bugfix branch off `main`.
3. Implement your changes with corresponding tests and documentation updates.
4. Ensure all tests pass (`cargo test && cargo check --examples`).
5. Commit your changes using our [Commit Message Conventions](#commit-message-conventions).
6. Push to your fork and open a Pull Request against `main`.

---

## Development Setup

### Prerequisites

- **Rust**: 1.81 or newer (via `rustup`).
- **MetaTrader 5**: Windows desktop terminal or running under Wine on Linux.

### Cloning & Building

```bash
git clone git@github.com:0xbarss/mt5-bridge.git
cd mt5-bridge

# Build the Rust crate
cargo build

# Check all example programs
cargo check --examples
```

### Testing

Run the full test suite (all features, all crates):

```bash
cargo test --all-features
```

Run only the core crate tests:

```bash
cargo test --all-features -p mt5-bridge
```

Format and lint (both must pass clean before commit):

```bash
cargo fmt --all -- --check
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Production code (`src/`) must not use `.unwrap()` or `.expect()` — only test modules may.

#### Live Wine Tests (Authoritative)

Linux-native `cargo test` is only a smoke check. The authoritative verification is the Windows `.exe` test binaries executed under Wine against a running MetaTrader 5 terminal:

```bash
# Cross-compile the live integration test binary
cargo test --all-features -p mt5-bridge --test live_integration --target x86_64-pc-windows-gnu --no-run

# Run under Wine against live MT5 demo
MT5_PIPE_SECRET=test MT5_DEMO_ACCOUNT=1 MT5_REQUIRE_LIVE=1 \
  wine target/x86_64-pc-windows-gnu/debug/live_integration.exe
```

Before running live tests, confirm:
1. MetaTrader 5 terminal is running under Wine.
2. The compiled EA has been reloaded in the terminal.
3. `MT5_PIPE_SECRET`, `MT5_DEMO_ACCOUNT`, `MT5_REQUIRE_LIVE` are set.

#### Python Tests

Run under Wine Python against live MT5:

```bash
# Async streaming suite
MT5_PIPE_SECRET=test wine python.exe crates/mt5-bridge-py/tests/test_streaming_async.py

# Compatibility layer suite
MT5_PIPE_SECRET=test wine python.exe crates/mt5-bridge-py/tests/test_compat.py

# Module import smoke test
wine python.exe -c "import mt5_bridge_py; print(mt5_bridge_py.__version__)"
```

#### MSRV

MSRV is pinned at Rust 1.81 for CI. `clap` is pinned to 4.4.18 (clap_lex 0.6.0) for MSRV compatibility:

```bash
cargo +1.81.0 check --all-features
```

#### Fuzz Targets

Fuzz targets are defined in `fuzz/Cargo.toml` under `fuzz/fuzz_targets/`. Run from the repo root:

```bash
cargo fuzz
```

#### Benchmarks

```bash
cargo bench --bench benchmarks
cargo bench --bench latency_harness
cargo bench --bench push_probe
cargo bench --bench mt5_extensive_benchmark
cargo bench --bench pipe_benchmark
```

#### Cross-Compile Examples for Wine

```bash
cargo build --all-features --examples --target x86_64-pc-windows-gnu
```

Run any example under Wine:

```bash
wine target/x86_64-pc-windows-gnu/debug/examples/01_account_info.exe
```

#### CI Checks

The following jobs run on every push and pull request to `main` (see `.github/workflows/ci.yml`):

| Job | Runs on | Description |
|---|---|---|
| `rust-check` | ubuntu-latest | `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features --verbose`, `cargo doc --all-features --no-deps` |
| `feature-matrix` | ubuntu-latest | `cargo check` and `cargo clippy -D warnings` for each feature combination: `--no-default-features`, `json-audit`, `wal`, `testing`, `--all-features` |
| `dependency-audit` | ubuntu-latest | `cargo deny check` and `cargo audit` |
| `coverage` | ubuntu-latest | `cargo llvm-cov --all-features` (uploaded to Codecov) |
| `msrv` | ubuntu-latest | `cargo check --all-features` on Rust 1.81.0 |
| `fuzz` | ubuntu-latest | `cargo fmt --check`, `cargo clippy -D warnings`, `cargo fuzz build` (nightly) |
| `python-package` | windows-latest | Build wheel with maturin, `pip install`, `pytest tests/test_compat.py tests/test_streaming_async.py` (Python 3.12) |
| `python-fake-pipe` | ubuntu-latest | Same Python tests on Linux |
| `windows-build` | windows-latest | `cargo test --all-features` on Windows natively |

Before opening a PR, run locally:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --all-features
```


## Commit Message Conventions

This repository strictly follows the **Conventional Commits** specification. Please ensure all commit messages adhere to this standard.

### Format

```text
<type>: <lowercase description in imperative mood>
```

### Allowed Types

| Type | Description |
| :--- | :--- |
| `feat:` | A new feature or capability |
| `fix:` | A bug fix |
| `docs:` | Documentation changes or additions |
| `test:` | Adding or updating tests and examples |
| `refactor:` | Code changes that neither fix a bug nor add a feature |
| `perf:` | Performance improvements |
| `chore:` | Maintenance, build scripts, dependency updates |

### Examples

```text
feat: add pending order cancellation helper
fix: handle partial fill retcode in TradeResult and add buffer limits to CopyRates
docs: add comprehensive contribution guide and update setup instructions
test: add unit tests for stop loss calculation
refactor: simplify pipe reconnect polling logic
```

- Use lowercase for the prefix and description.
- Use the imperative mood ("add", "fix", "implement", not "added" or "fixing").
- Do not end the commit title with a period.

---

## Code Style Guidelines

### Rust

- Run `cargo fmt` before submitting your changes.
- Ensure `cargo clippy` runs without warnings:
  ```bash
  cargo clippy --all-targets --all-features
  ```
- **Error Handling**: Avoid `unwrap()` or `expect()` in library code (`src/`). Return `Result<T, Mt5Error>`.
- **Wire Safety**: Never modify the field layouts of structs in `src/ffi.rs` without updating `mql5/Experts/mt5_bridge.mq5` and `mql5/Include/Mt5Bridge/*.mqh` correspondingly.

### MQL5

- Keep code compatible with `#property strict`.
- Ensure named-pipe operations remain non-blocking in `OnTimer` to avoid freezing MT5 terminal chart threads.
- Test in the MT5 MetaEditor to verify `0 errors, 0 warnings`.

The `windows-build` CI job runs Rust tests only; it does not install MetaTrader 5 or compile the EA. Compile MQL5 changes locally in MetaEditor.

---

## Pull Request Process

1. **Keep PRs Focused**: A pull request should ideally address one feature or one bug. Avoid bundling unrelated changes.
2. **Update Documentation**: If your PR modifies public APIs, CLI parameters, or setup instructions, update [`README.md`](README.md) and related docstrings accordingly.
3. **Maintain Test Coverage**: Add unit tests or integration examples for new functionality.
4. **CI Verification**: Make sure all checks pass before requesting review.

Thank you for contributing to **mt5-bridge**!
