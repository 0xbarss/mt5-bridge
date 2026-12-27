#![allow(clippy::disallowed_methods)]
//! MQL5 history recovery contract checks.
//!
//! MetaEditor is not available in CI, so these tests parse the MQL5 sources and
//! enforce the stop-loss/take-profit snapping and raw-fingerprint invariants that
//! history recovery depends on. `mql5/Tests/test_history_recovery.mq5` holds the
//! deterministic matching tests for a local MetaEditor run.

use std::fs;

fn read_mql5(rel: &str) -> String {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    fs::read_to_string(format!("{manifest_dir}/{rel}"))
        .unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
        .replace("\r\n", "\n")
}

#[test]
fn history_recovery_snaps_incoming_stops_before_comparison() {
    let cache = read_mql5("mql5/Include/Mt5Bridge/Orders_Cache.mqh");

    assert!(cache.contains("double SnapHistoricalStopValue("));
    assert!(cache.contains("bool HistoricalStopsMatch("));
    assert!(
        cache.contains("SnapToTick(value, tick_size, digits, direction)"),
        "history recovery must reuse the submission tick-snapping helper"
    );
    assert!(
        cache.contains("direction = buy_side ? SNAP_DOWN : SNAP_UP;"),
        "buy-side stop loss must snap down like order submission"
    );
    assert!(
        cache.contains("direction = buy_side ? SNAP_UP : SNAP_DOWN;"),
        "buy-side take profit must snap up like order submission"
    );

    let send = read_mql5("mql5/Include/Mt5Bridge/Orders_Send.mqh");
    assert!(send.contains(
        "double snapped_sl = SnapToTick(sl, tick_size, sym_digits, buy_side ? SNAP_DOWN : SNAP_UP);"
    ));
    assert!(send.contains(
        "double snapped_tp = SnapToTick(tp, tick_size, sym_digits, buy_side ? SNAP_UP : SNAP_DOWN);"
    ));

    let match_start = cache
        .find("bool MatchHistoricalTicket(")
        .expect("MatchHistoricalTicket must exist");
    let match_end = cache[match_start..]
        .find("\n// Recover an execution from terminal history")
        .expect("history recovery helper must follow MatchHistoricalTicket")
        + match_start;
    let match_fn = &cache[match_start..match_end];
    assert!(
        match_fn.contains("HistoricalStopsMatch("),
        "MatchHistoricalTicket must compare register stops through the snapping helper"
    );
    assert!(
        !match_fn.contains("MathAbs(hist_sl - req_sl) > 1e-8"),
        "MatchHistoricalTicket must not compare raw incoming SL against snapped history"
    );
    assert!(
        !match_fn.contains("MathAbs(hist_tp - req_tp) > 1e-8"),
        "MatchHistoricalTicket must not compare raw incoming TP against snapped history"
    );

    let find_start = cache
        .find("bool FindHistoricalExecution(")
        .expect("FindHistoricalExecution must exist");
    let find_end = cache[find_start..]
        .find("// Crockford base32 alphabet")
        .expect("client-order-id helper must follow FindHistoricalExecution")
        + find_start;
    let find_fn = &cache[find_start..find_end];
    let active_end = find_fn
        .find("// 2. Fast incremental history index lookup.")
        .expect("history index lookup marker must exist");
    assert!(
        find_fn[..active_end].contains("HistoricalStopsMatch("),
        "active pending-order recovery must also snap incoming SL/TP before comparing"
    );
    assert!(
        !find_fn[..active_end].contains("MathAbs(OrderGetDouble(ORDER_SL) - req_sl) > 1e-8"),
        "active pending-order recovery must not compare raw SL against snapped order values"
    );
}

#[test]
fn history_recovery_keeps_raw_request_fingerprint() {
    let send = read_mql5("mql5/Include/Mt5Bridge/Orders_Send.mqh");

    let fingerprint_pos = send
        .find("req_fp = BuildOrderFingerprint(")
        .expect("request fingerprint must be built");
    let history_pos = send
        .find("FindHistoricalExecution(cid, sym, otype, volume, sl, tp,")
        .expect("history recovery must receive the incoming stops");
    let snap_pos = send
        .find("double snapped_sl = SnapToTick(")
        .expect("submission must snap stops before broker transmission");
    assert!(
        fingerprint_pos < history_pos && history_pos < snap_pos,
        "fingerprint must be built from raw request values before recovery snapping"
    );
}

#[test]
fn history_recovery_regression_script_covers_restart_snap_path() {
    let tests = read_mql5("mql5/Tests/test_history_recovery.mq5");
    for test_name in [
        "TestUnalignedStopsMatchAfterCacheReset",
        "TestSnapDirectionsAndMismatches",
        "TestZeroStopsMatch",
    ] {
        assert!(
            tests.contains(test_name),
            "MQL5 history recovery test script must cover {test_name}"
        );
    }
    assert!(tests.contains("BuildOrderFingerprint("));
    assert!(tests.contains("g_order_cache_count = 0;"));
}
