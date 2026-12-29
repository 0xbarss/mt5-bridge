#![allow(clippy::disallowed_methods)]
//! MQL5 UTC-conversion contract checks.
//!
//! MetaEditor is not available in CI, so these tests parse the MQL5 sources and
//! enforce the timestamp normalization invariants that calendar and symbol-tick
//! responses depend on. `mql5/Tests/test_market_data_utc.mq5` holds the
//! deterministic conversion checks for a local MetaEditor run.

use std::fs;

fn read_mql5(rel: &str) -> String {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    fs::read_to_string(format!("{manifest_dir}/{rel}"))
        .unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
        .replace("\r\n", "\n")
}

#[test]
fn calendar_handler_normalizes_event_timestamps_through_shared_helper() {
    let calendar = read_mql5("mql5/Include/Mt5Bridge/MarketData_Calendar.mqh");

    assert!(
        calendar.contains("PackI64(data, (long)ConvertServerTimeToUTC(values[i].time));"),
        "calendar events must use the shared UTC conversion helper"
    );
    assert!(
        !calendar.contains("PackI64(data, (long)values[i].time);"),
        "calendar events must not pack raw server timestamps unconditionally"
    );
}

#[test]
fn symbol_tick_handler_normalizes_through_shared_helper() {
    let symbols = read_mql5("mql5/Include/Mt5Bridge/MarketData_Symbols.mqh");
    let tick_start = symbols
        .find("void HandleSymbolInfoTick(")
        .expect("HandleSymbolInfoTick must exist");
    let tick_tail = &symbols[tick_start..];
    let tick_end = tick_tail
        .find("\nvoid HandleSymbolsTotal(")
        .expect("HandleSymbolsTotal must follow HandleSymbolInfoTick");
    let tick_handler = &tick_tail[..tick_end];

    assert!(
        tick_handler.contains("ConvertTickTimeMscToUTC((datetime)tick.time, (long)tick.time_msc)"),
        "symbol tick snapshots must use the shared tick UTC conversion helper"
    );
    assert!(
        !tick_handler.contains("GetServerUtcOffset"),
        "symbol tick handler must not subtract server offset unconditionally"
    );
}

#[test]
fn conversion_helpers_gate_on_convert_to_utc() {
    let protocol = read_mql5("mql5/Include/Mt5Bridge/Protocol.mqh");

    assert!(protocol.contains(
        "datetime ConvertServerTimeToUTCWithConfig(datetime t, bool convert_to_utc, long offset_seconds)"
    ));
    assert!(protocol.contains("if (!convert_to_utc) return t;"));
    assert!(protocol.contains(
        "return ConvertServerTimeToUTCWithConfig(t, InpConvertToUTC, GetServerUtcOffset(t));"
    ));

    assert!(protocol.contains(
        "long ConvertTickTimeMscToUTCWithConfig(datetime tick_time, long tick_time_msc,"
    ));
    assert!(protocol.contains("if (!convert_to_utc) return tick_ms;"));
    assert!(protocol.contains("InpConvertToUTC, GetServerUtcOffset(tick_time));"));
}

#[test]
fn mql5_test_script_covers_enabled_and_disabled_conversion() {
    let tests = read_mql5("mql5/Tests/test_market_data_utc.mq5");

    assert!(tests.contains("ConvertServerTimeToUTCWithConfig(server_time, false, offset_seconds)"));
    assert!(tests.contains("ConvertServerTimeToUTCWithConfig(server_time, true, offset_seconds)"));
    assert!(tests.contains(
        "ConvertTickTimeMscToUTCWithConfig(server_time, server_msc, false, offset_seconds)"
    ));
    assert!(tests.contains(
        "ConvertTickTimeMscToUTCWithConfig(server_time, server_msc, true, offset_seconds)"
    ));
}
