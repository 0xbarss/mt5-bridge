//! Tests for `mt5_bridge::client`.

#![allow(clippy::disallowed_methods)]

use crate::client::client_impl::client::Mt5Client;
use crate::client::pipe::validate_pipe_name;
use crate::error::Mt5Error;

#[test]
fn process_connection_count_is_zero() {
    assert_eq!(Mt5Client::process_connection_count(), 0);
}

#[test]
fn already_connected_error_names_the_workaround() {
    let message = Mt5Error::AlreadyConnected.to_string();
    assert!(
        message.contains("distinct pipe name"),
        "error message must name the supported workaround, got: {message}"
    );
    assert!(
        message.contains("Mt5Manager"),
        "error message must point multi-terminal users at Mt5Manager, got: {message}"
    );
}

#[test]
fn pipe_name_validation_accepts_only_plain_names() {
    for valid in ["mt5bridge", "mt5bridge_fx", "a", "A-1.2_3", &"x".repeat(64)] {
        assert!(
            validate_pipe_name(valid).is_ok(),
            "{valid:?} should be accepted"
        );
    }

    for invalid in [
        "",
        "mt5bridge\\evil",
        "..\\..\\pipe\\x",
        "pipe/name",
        "name with space",
        "nul\0byte",
        &"x".repeat(65),
    ] {
        assert!(
            validate_pipe_name(invalid).is_err(),
            "{invalid:?} should be rejected"
        );
    }
}

#[test]
fn pipe_secret_resolution_prefers_explicit_then_env_then_file() {
    let path = unique_temp_path("secret_resolution.txt");
    std::fs::write(&path, "file-secret-0123456789abcdefghijklmnop\n").unwrap();
    let path_str = path.to_string_lossy().to_string();

    let explicit = crate::client::secret::resolve_pipe_secret(
        "explicit-secret",
        Some("env-secret"),
        Some(&path_str),
    )
    .unwrap();
    assert_eq!(explicit.value, "explicit-secret");
    assert_eq!(
        explicit.source,
        crate::client::secret::SecretSource::Explicit
    );
    let debug = format!("{explicit:?}");
    assert!(debug.contains("<redacted>"));
    assert!(
        !debug.contains("explicit-secret"),
        "Debug output must not reveal the secret value"
    );

    let env = crate::client::secret::resolve_pipe_secret("", Some("env-secret"), Some(&path_str))
        .unwrap();
    assert_eq!(env.value, "env-secret");
    assert_eq!(env.source, crate::client::secret::SecretSource::Environment);

    let file = crate::client::secret::resolve_pipe_secret("", None, Some(&path_str)).unwrap();
    assert_eq!(file.value, "file-secret-0123456789abcdefghijklmnop");
    assert_eq!(file.source, crate::client::secret::SecretSource::File);

    let empty_env_falls_back_to_file =
        crate::client::secret::resolve_pipe_secret("", Some(""), Some(&path_str)).unwrap();
    assert_eq!(
        empty_env_falls_back_to_file.value,
        "file-secret-0123456789abcdefghijklmnop"
    );
    assert_eq!(
        empty_env_falls_back_to_file.source,
        crate::client::secret::SecretSource::File
    );

    let missing = crate::client::secret::resolve_pipe_secret("", None, None).unwrap();
    assert!(missing.value.is_empty());
    assert_eq!(missing.source, crate::client::secret::SecretSource::Missing);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn pipe_secret_warnings_never_echo_the_secret_value() {
    let weak = "short-secret";
    let warning = crate::client::secret::secret_warning(
        crate::client::secret::SecretSource::Environment,
        weak,
    )
    .expect("weak secret must produce a warning");
    assert!(warning.contains("shorter"));
    assert!(warning.contains("MT5_PIPE_SECRET"));
    assert!(
        !warning.contains(weak),
        "warning must not contain the secret value"
    );

    let missing =
        crate::client::secret::secret_warning(crate::client::secret::SecretSource::Missing, "")
            .expect("missing secret must produce a warning");
    assert!(missing.contains("no pipe secret configured"));
    assert!(missing.contains("MT5_PIPE_SECRET_FILE"));

    let strong = "01234567890123456789012345678901234567890123";
    assert_eq!(
        crate::client::secret::secret_warning(crate::client::secret::SecretSource::File, strong),
        None
    );
}

#[test]
fn pipe_secret_file_rejects_missing_and_multiline_files() {
    let missing_path = unique_temp_path("missing_secret.txt");
    let missing_str = missing_path.to_string_lossy().to_string();
    let err = crate::client::secret::resolve_pipe_secret("", None, Some(&missing_str))
        .expect_err("unreadable secret file must fail");
    assert!(matches!(err, Mt5Error::ConfigError(_)));

    let multiline_path = unique_temp_path("multiline_secret.txt");
    std::fs::write(&multiline_path, "line-one\nline-two\n").unwrap();
    let multiline_str = multiline_path.to_string_lossy().to_string();
    let err = crate::client::secret::resolve_pipe_secret("", None, Some(&multiline_str))
        .expect_err("multiline secret file must fail");
    assert!(matches!(err, Mt5Error::ConfigError(_)));
    assert!(
        !err.to_string().contains("line-one"),
        "secret file errors must not echo file contents"
    );
    assert!(
        !err.to_string().contains("line-two"),
        "secret file errors must not echo file contents"
    );

    std::fs::remove_file(&multiline_path).unwrap();
}

#[test]
fn terminal_config_debug_redacts_pipe_secret() {
    let config = crate::client::TerminalConfig::new("terminal-a", "mt5bridge")
        .with_secret("super-secret-value-that-must-not-leak");
    let debug = format!("{config:?}");
    assert!(debug.contains("<redacted>"));
    assert!(
        !debug.contains("super-secret-value-that-must-not-leak"),
        "TerminalConfig Debug output must not reveal the pipe secret"
    );
}

fn unique_temp_path(name: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "mt5_bridge_test_{}_{}_{}",
        std::process::id(),
        n,
        name
    ))
}
