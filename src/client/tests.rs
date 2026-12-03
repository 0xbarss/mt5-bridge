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
