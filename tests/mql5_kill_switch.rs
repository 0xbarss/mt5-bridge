#![allow(clippy::disallowed_methods)]
//! MQL5 kill switch contract checks.
//!
//! MetaEditor is not available in CI, so these tests parse the MQL5 sources and
//! enforce the state semantics and evaluation points that the EA and Service
//! runtime behavior depends on. `mql5/Tests/test_kill_switch.mq5` holds the
//! deterministic threshold tests for a local MetaEditor run.

use std::fs;

fn read_mql5(rel: &str) -> String {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    fs::read_to_string(format!("{manifest_dir}/{rel}"))
        .unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
        .replace("\r\n", "\n")
}

#[test]
fn kill_switch_auto_trip_evaluates_while_orders_are_allowed() {
    let logic = read_mql5("mql5/Include/Mt5Bridge/KillSwitch_Logic.mqh");

    assert!(logic.contains("enum KillSwitchStateEnum"));
    assert!(logic.contains("bool KillSwitchStateBlocksOrders("));
    assert!(logic.contains("bool KillSwitchStateIsManualBlock("));
    assert!(logic.contains("bool KillSwitchStateIsAutoTripped("));
    assert!(logic.contains("KillSwitchAutoTripReason KillSwitchEvaluateAutoTrip("));
    assert!(
        logic.contains("if (state != KS_Disabled) return KS_AUTO_NONE;"),
        "auto-trip must evaluate while orders are allowed"
    );
    assert!(
        !logic.contains("state != KS_Enabled"),
        "auto-trip must not require the already-blocking manual state"
    );
    assert!(logic.contains("KS_AUTO_DAILY_LOSS"));
    assert!(logic.contains("KS_AUTO_DRAWDOWN"));
}

#[test]
fn kill_switch_auto_trip_uses_explicit_state_semantics() {
    let kill_switch = read_mql5("mql5/Include/Mt5Bridge/KillSwitch.mqh");

    assert!(kill_switch.contains("return KillSwitchStateBlocksOrders(g_kill_switch_state);"));
    assert!(
        kill_switch.contains("KillSwitchEvaluateAutoTrip("),
        "runtime auto-trip check must use the pure threshold evaluator"
    );
    assert!(
        !kill_switch.contains("g_kill_switch_state != KillSwitchStateEnum::KS_Enabled"),
        "auto-trip runtime check must not require KS_Enabled"
    );
    assert!(
        kill_switch.contains("g_kill_switch_state = KillSwitchStateEnum::KS_Tripped;"),
        "threshold breach must transition to the auto-tripped state"
    );
}

#[test]
fn kill_switch_auto_trip_runs_on_timer_and_before_order_submission() {
    let ea = read_mql5("mql5/Experts/mt5_bridge.mq5");
    let timer_start = ea.find("void OnTimer()").expect("OnTimer must exist");
    let timer_tail = &ea[timer_start..];
    let timer_end = timer_tail
        .find("\n// Low-latency event-driven trade handler")
        .expect("OnTick marker must follow OnTimer");
    let timer = &timer_tail[..timer_end];
    let running_pos = timer
        .find("if (!g_running || g_server == INVALID_HANDLE) return;")
        .expect("OnTimer must gate on running server state");
    let check_pos = timer
        .find("KillSwitchAutoTripCheck();")
        .expect("OnTimer must evaluate kill switch thresholds");
    let no_client_pos = timer
        .find("if (g_client == INVALID_HANDLE) {")
        .expect("OnTimer must handle a missing client");
    assert!(
        running_pos < check_pos && check_pos < no_client_pos,
        "OnTimer must evaluate thresholds before returning for a missing client"
    );

    let service = read_mql5("mql5/Services/mt5_bridge_service.mq5");
    let loop_start = service
        .find("while (!IsStopped()) {")
        .expect("Service main loop must exist");
    let service_loop = &service[loop_start..];
    assert!(
        service_loop.contains("KillSwitchAutoTripCheck();"),
        "Service loop must evaluate kill switch thresholds while running"
    );

    let send = read_mql5("mql5/Include/Mt5Bridge/Orders_Send.mqh");
    let send_pos = send
        .find("if (KillSwitchCheckBlock(sym))")
        .expect("order send must check the kill switch before submission");
    assert!(send_pos > 0);

    let kill_switch = read_mql5("mql5/Include/Mt5Bridge/KillSwitch.mqh");
    let check_block = kill_switch
        .find("bool KillSwitchCheckBlock(")
        .expect("KillSwitchCheckBlock must exist");
    let check_block_src = &kill_switch[check_block..];
    assert!(
        check_block_src.contains("KillSwitchAutoTripCheck();"),
        "pre-trade blocking must evaluate thresholds before rejecting or allowing"
    );
}

#[test]
fn kill_switch_tests_cover_thresholds_and_subsequent_rejection() {
    let tests = read_mql5("mql5/Tests/test_kill_switch.mq5");
    for test_name in [
        "TestStateSemantics",
        "TestAutoTripDailyLossBlocksOrders",
        "TestAutoTripDrawdownBlocksOrders",
        "TestManualBlockStaysManual",
    ] {
        assert!(
            tests.contains(test_name),
            "MQL5 kill switch test script must cover {test_name}"
        );
    }
    assert!(tests.contains("KillSwitchStateBlocksOrders("));
    assert!(tests.contains("KillSwitchEvaluateAutoTrip("));
}
