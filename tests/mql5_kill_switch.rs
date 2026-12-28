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
fn kill_switch_day_baseline_rolls_over_and_persists_across_restarts() {
    let logic = read_mql5("mql5/Include/Mt5Bridge/KillSwitch_Logic.mqh");
    assert!(logic.contains("enum KillSwitchDayBaselineAction"));
    assert!(logic.contains("int KillSwitchServerDate("));
    assert!(logic.contains("KillSwitchDayBaselineAction KillSwitchResolveDayBaseline("));
    assert!(logic.contains("KS_BASELINE_REUSED"));
    assert!(logic.contains("KS_BASELINE_RESET"));
    assert!(logic.contains("KillSwitchSanitizeKeyPart("));

    let kill_switch = read_mql5("mql5/Include/Mt5Bridge/KillSwitch.mqh");
    assert!(
        !kill_switch.contains("g_kill_switch_day_start_initialized"),
        "the baseline lifecycle must be date-keyed rather than a one-shot boolean"
    );
    assert!(kill_switch.contains("g_kill_switch_baseline_date"));
    assert!(kill_switch.contains("TimeTradeServer()"));
    assert!(kill_switch.contains("KillSwitchServerDate("));
    assert!(kill_switch.contains("KillSwitchResolveDayBaseline("));
    assert!(kill_switch.contains("KillSwitchBaselineDateVarName()"));
    assert!(kill_switch.contains("KillSwitchBaselineEquityVarName()"));
    assert!(kill_switch.contains("GlobalVariableCheck("));
    assert!(kill_switch.contains("GlobalVariableGet("));
    assert!(kill_switch.contains("GlobalVariableSet("));

    let ensure_pos = kill_switch
        .find("KillSwitchEnsureDayBaseline(")
        .expect("runtime check must resolve the day baseline");
    let auto_trip_pos = kill_switch
        .find("bool KillSwitchAutoTripCheck()")
        .expect("auto-trip check must exist");
    let auto_trip = &kill_switch[auto_trip_pos..];
    assert!(
        auto_trip.contains("KillSwitchEnsureDayBaseline(current_date, equity);"),
        "auto-trip check must resolve the server-date baseline"
    );
    let ensure_in_auto_trip = auto_trip
        .find("KillSwitchEnsureDayBaseline(current_date, equity);")
        .expect("auto-trip must call baseline resolution");
    let block_pos = auto_trip
        .find("if (KillSwitchIsBlocking()) return false;")
        .expect("auto-trip must gate threshold evaluation on order-allowed state");
    assert!(
        ensure_in_auto_trip < block_pos,
        "day rollover must still advance the baseline while a block is active"
    );
    assert!(ensure_pos > 0);

    let equity_write = kill_switch
        .find("GlobalVariableSet(equity_var, resolved_equity)")
        .expect("persisted baseline equity must be written");
    let date_write = kill_switch
        .find("GlobalVariableSet(date_var, (double)resolved_date)")
        .expect("persisted baseline date must be written");
    assert!(
        equity_write < date_write,
        "the date write must be the commit marker after the equity write"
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
        "TestDrawdownFractionValidation",
        "TestServerDate",
        "TestDayBaselineRolloverResets",
        "TestDayBaselineRestartReusesPersisted",
        "TestDayBaselineInvalidRecovery",
    ] {
        assert!(
            tests.contains(test_name),
            "MQL5 kill switch test script must cover {test_name}"
        );
    }
    assert!(tests.contains("KillSwitchStateBlocksOrders("));
    assert!(tests.contains("KillSwitchEvaluateAutoTrip("));
    assert!(tests.contains("KillSwitchResolveDayBaseline("));
}

#[test]
fn kill_switch_drawdown_input_uses_fraction_units_and_validates_range() {
    let inputs = read_mql5("mql5/Include/Mt5Bridge/Inputs.mqh");
    assert!(inputs.contains("InpKillSwitchMaxDrawdownFraction"));
    assert!(
        !inputs.contains("InpKillSwitchMaxDrawdownPct"),
        "the drawdown input name must not imply percentage units"
    );
    assert!(
        inputs.contains("fraction of day-start equity"),
        "the drawdown input comment must document fraction units"
    );

    let logic = read_mql5("mql5/Include/Mt5Bridge/KillSwitch_Logic.mqh");
    assert!(logic.contains("bool KillSwitchIsValidMaxDrawdownFraction("));
    assert!(logic.contains("fraction >= 0.0 && fraction <= 1.0"));

    let kill_switch = read_mql5("mql5/Include/Mt5Bridge/KillSwitch.mqh");
    assert!(kill_switch.contains("InpKillSwitchMaxDrawdownFraction"));
    assert!(!kill_switch.contains("InpKillSwitchMaxDrawdownPct"));

    let ea = read_mql5("mql5/Experts/mt5_bridge.mq5");
    assert!(
        ea.contains("!KillSwitchIsValidMaxDrawdownFraction(InpKillSwitchMaxDrawdownFraction)"),
        "EA initialization must reject out-of-range drawdown fractions"
    );
    assert!(ea.contains("INIT_FAILED — InpKillSwitchMaxDrawdownFraction"));

    let service = read_mql5("mql5/Services/mt5_bridge_service.mq5");
    assert!(service.contains("key == \"InpKillSwitchMaxDrawdownFraction\""));
    assert!(
        !service.contains("InpKillSwitchMaxDrawdownPct"),
        "service configuration must not accept the misleading legacy key"
    );
    assert!(service.contains("KillSwitchIsValidMaxDrawdownFraction(dv)"));
    assert!(service.contains("expected fraction between 0 and 1"));
    assert!(service.contains("INIT_FAILED — InpKillSwitchMaxDrawdownFraction"));

    let tests = read_mql5("mql5/Tests/test_kill_switch.mq5");
    assert!(tests.contains("TestDrawdownFractionValidation"));
    assert!(tests.contains("KillSwitchIsValidMaxDrawdownFraction(1.01)"));
}
