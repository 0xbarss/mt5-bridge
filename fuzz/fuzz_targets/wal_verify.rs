#![no_main]
//! Fuzz WAL verification and open with attacker-controlled bytes. Exercises
//! `validated_wal_end` (magic, version, CRC, truncation checks) and snapshot
//! envelope format/version validation through the public `WalOrderStore` API.

use libfuzzer_sys::fuzz_target;
use mt5_bridge::WalOrderStore;

fn fuzz_wal_path() -> std::path::PathBuf {
    std::env::temp_dir().join("mt5_bridge_fuzz_wal_verify.wal")
}

fuzz_target!(|bytes: &[u8]| {
    let path = fuzz_wal_path();
    // Overwrite the temp WAL with arbitrary input on every run.
    let _ = std::fs::write(&path, bytes);

    // `open` must return an error on corrupt input, never panic.
    if let Ok(store) = WalOrderStore::open(&path) {
        // If the file opened successfully, `verify` must also not panic.
        let _ = store.verify();
    }

    // Best-effort cleanup; ignore failures (the file is overwritten next run).
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("snap"));
});
