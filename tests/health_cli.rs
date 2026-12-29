#![allow(clippy::disallowed_methods)]
//! Integration tests for the mt5-bridge operational CLI.
//!
//! These tests assert command-line argument parsing and `--help` output using
//! [`assert_cmd`]. The library-side health checks are unit-tested in
//! [`src/health.rs`](crate::health).
//!
//! Gated on the `cli` feature because they require the `mt5-bridge` binary,
//! which is only built when that feature is enabled.
#![cfg(feature = "cli")]

use assert_cmd::Command;
use predicates::prelude::*;

#[allow(deprecated)]
fn mt5_bridge() -> Command {
    Command::cargo_bin("mt5-bridge").expect("mt5-bridge binary built with the cli feature")
}

#[test]
fn cli_help_lists_subcommands() {
    mt5_bridge()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("doctor"))
        .stdout(predicate::str::contains("stats"))
        .stdout(predicate::str::contains("tail"))
        .stdout(predicate::str::contains("wal"));
}

#[test]
fn doctor_help_lists_options() {
    mt5_bridge()
        .args(["doctor", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--connect"))
        .stdout(predicate::str::contains("--wal"));
}

#[test]
fn stats_help_has_no_required_args() {
    mt5_bridge()
        .args(["stats", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Print bridge statistics"));
}

#[test]
fn tail_help_lists_options() {
    mt5_bridge()
        .args(["tail", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--symbol"))
        .stdout(predicate::str::contains("--count"));
}

#[test]
fn wal_verify_help_requires_path() {
    mt5_bridge()
        .args(["wal", "verify", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Path to the WAL store"));
}

#[test]
fn no_subcommand_shows_help_and_errors() {
    mt5_bridge()
        .assert()
        .failure()
        .stderr(predicate::str::contains("doctor"))
        .stderr(predicate::str::contains("Usage"));
}

/// `doctor` runs offline (no `--connect`) and reports warn-level checks for
/// the unavailable connection slots plus a reconciliation check; it must not
/// panic or require a live MT5 terminal. It exits non-zero because the report
/// is unhealthy without a live connection, which is expected.
#[test]
fn doctor_offline_reports_checks_without_live_connection() {
    mt5_bridge()
        .args(["doctor"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("[WARN] pipe"))
        .stdout(predicate::str::contains("[WARN] protocol"))
        .stdout(predicate::str::contains("[WARN] account"))
        .stdout(predicate::str::contains("[WARN] stats"))
        .stdout(predicate::str::contains("[WARN] reconciliation"))
        .stdout(predicate::str::contains("overall: unhealthy"))
        .stderr(predicate::str::contains("doctor reports unhealthy status"));
}

/// `doctor --wal` verifies a WAL store read-only and reports the wal check.
/// Gated on `wal` because it exercises [`WalOrderStore`] to build a fixture.
/// Without `--connect` the overall report is unhealthy, so the command exits
/// non-zero; the wal check line itself is what is asserted.
#[cfg(feature = "wal")]
mod doctor_wal_tests {
    use predicates::prelude::*;
    use std::fs;
    use std::path::PathBuf;

    use mt5_bridge::{OrderRequest, OrderStore, TrackedOrder, WalOrderStore};

    use super::mt5_bridge;

    fn temp_wal_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "mt5_cli_doctor_wal_{}_{}.wal",
            name,
            std::process::id()
        ))
    }

    fn cleanup(path: &PathBuf) {
        let _ = fs::remove_file(path);
        let _ = fs::remove_file(path.with_extension("snap"));
    }

    fn write_valid_wal(path: &PathBuf) {
        let store = WalOrderStore::open(path).unwrap();
        let req = OrderRequest::buy("EURUSD", 0.5);
        let order = TrackedOrder::new(&req, "doctor-wal-1");
        store.record_intent(&order).unwrap();
        store.flush().unwrap();
        drop(store);
    }

    #[test]
    fn doctor_with_wal_reports_wal_check_ok() {
        let path = temp_wal_path("valid");
        write_valid_wal(&path);
        mt5_bridge()
            .args(["doctor", "--wal", path.to_str().unwrap()])
            .assert()
            .failure()
            .stdout(predicate::str::contains("[OK] wal"))
            .stdout(predicate::str::contains("overall: unhealthy"));
        cleanup(&path);
    }

    #[test]
    fn doctor_with_wal_reports_wal_check_fail_on_missing() {
        let path = temp_wal_path("missing");
        let _ = fs::remove_file(&path);
        mt5_bridge()
            .args(["doctor", "--wal", path.to_str().unwrap()])
            .assert()
            .failure()
            .stdout(predicate::str::contains("[FAIL] wal"))
            .stdout(predicate::str::contains("overall: unhealthy"));
        cleanup(&path);
    }
}

/// `wal verify` must be read-only: it never creates, truncates, migrates, or
/// writes to the WAL, and exits non-zero when the WAL is invalid.
/// Gated on `wal` because it exercises [`WalOrderStore`] to build fixtures.
#[cfg(feature = "wal")]
mod wal_verify_tests {
    use predicates::prelude::*;
    use std::fs::{self, OpenOptions};
    use std::io::{Seek, SeekFrom, Write};
    use std::path::PathBuf;

    use mt5_bridge::{OrderRequest, OrderStore, OrderType, TrackedOrder, WalOrderStore};

    use super::mt5_bridge;

    fn temp_wal_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "mt5_cli_wal_verify_{}_{}.wal",
            name,
            std::process::id()
        ))
    }

    fn cleanup(path: &PathBuf) {
        let _ = fs::remove_file(path);
        let _ = fs::remove_file(path.with_extension("snap"));
    }

    fn write_valid_wal_with_entry(path: &PathBuf) {
        let store = WalOrderStore::open(path).unwrap();
        let req = OrderRequest {
            symbol: "EURUSD".to_string(),
            order_type: OrderType::Buy,
            volume: 0.5,
            price: 1.0850,
            stop_loss: 1.0800,
            take_profit: 1.0900,
            comment: "cli verify test".to_string(),
            deviation: None,
            expiration: None,
            magic: Some(12345),
            client_order_id: Some("cli-verify-1".to_string()),
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        };
        let order = TrackedOrder::new(&req, "cli-verify-1");
        store.record_intent(&order).unwrap();
        store.flush().unwrap();
        drop(store);
    }

    #[test]
    fn wal_verify_valid_file_succeeds() {
        let path = temp_wal_path("valid");
        // `open` creates a header-only valid WAL (test fixture only).
        WalOrderStore::open(&path).unwrap();
        mt5_bridge()
            .args(["wal", "verify", path.to_str().unwrap()])
            .assert()
            .success()
            .stdout(predicate::str::contains("is valid"));
        cleanup(&path);
    }

    #[test]
    fn wal_verify_valid_file_with_entry_succeeds() {
        let path = temp_wal_path("entry");
        write_valid_wal_with_entry(&path);
        mt5_bridge()
            .args(["wal", "verify", path.to_str().unwrap()])
            .assert()
            .success()
            .stdout(predicate::str::contains("is valid"));
        cleanup(&path);
    }

    #[test]
    fn wal_verify_missing_file_fails() {
        let path = temp_wal_path("missing");
        let _ = fs::remove_file(&path); // ensure absent
        mt5_bridge()
            .args(["wal", "verify", path.to_str().unwrap()])
            .assert()
            .failure()
            .stderr(predicate::str::contains("open wal"));
        cleanup(&path);
    }

    #[test]
    fn wal_verify_corrupt_header_fails() {
        let path = temp_wal_path("corrupt");
        WalOrderStore::open(&path).unwrap();
        // Corrupt the magic bytes at offset 0.
        {
            let mut file = OpenOptions::new().write(true).open(&path).unwrap();
            file.seek(SeekFrom::Start(0)).unwrap();
            file.write_all(b"BADMAGIC!!!!!").unwrap();
            file.sync_all().unwrap();
        }
        mt5_bridge()
            .args(["wal", "verify", path.to_str().unwrap()])
            .assert()
            .failure()
            .stderr(predicate::str::contains("invalid WAL magic header"));
        cleanup(&path);
    }

    #[test]
    fn wal_verify_torn_tail_fails() {
        let path = temp_wal_path("torn");
        write_valid_wal_with_entry(&path);
        let file_len = fs::metadata(&path).unwrap().len();
        assert!(file_len > 16);
        // Truncate the last 3 bytes to simulate a torn/partial write.
        {
            let file = OpenOptions::new().write(true).open(&path).unwrap();
            file.set_len(file_len - 3).unwrap();
            file.sync_all().unwrap();
        }
        mt5_bridge()
            .args(["wal", "verify", path.to_str().unwrap()])
            .assert()
            .failure()
            .stderr(predicate::str::contains("is invalid"));
        cleanup(&path);
    }
}
