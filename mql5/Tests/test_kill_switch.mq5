//+------------------------------------------------------------------+
//| test_kill_switch.mq5                                             |
//| Deterministic regression tests for kill switch state and trip.   |
//+------------------------------------------------------------------+
#property strict

#include "../Include/Mt5Bridge/KillSwitch_Logic.mqh"

int g_checks = 0;
int g_failures = 0;

void Check(const bool condition, const string name) {
    g_checks++;
    if (!condition) {
        g_failures++;
        Print("FAIL: ", name);
    } else {
        Print("PASS: ", name);
    }
}

KillSwitchStateEnum StateAfterAutoTrip(const KillSwitchStateEnum current,
                                       const KillSwitchAutoTripReason reason) {
    if (reason == KS_AUTO_NONE) return current;
    return KS_Tripped;
}

void TestStateSemantics() {
    Check(!KillSwitchStateBlocksOrders(KS_Disabled), "disabled state allows orders");
    Check(KillSwitchStateBlocksOrders(KS_Enabled), "manual block state rejects orders");
    Check(KillSwitchStateBlocksOrders(KS_Tripped), "auto-trip state rejects orders");
    Check(KillSwitchStateIsManualBlock(KS_Enabled), "enabled state is the manual block");
    Check(!KillSwitchStateIsManualBlock(KS_Tripped), "tripped state is not a manual block");
    Check(KillSwitchStateIsAutoTripped(KS_Tripped), "tripped state is the auto-trip block");
    Check(!KillSwitchStateIsAutoTripped(KS_Enabled), "enabled state is not an auto-trip block");
}

void TestAutoTripDisabledAndNoBreach() {
    KillSwitchAutoTripReason disabled = KillSwitchEvaluateAutoTrip(
        KS_Disabled, false, 100.0, 0.05, 10000.0, 5000.0);
    Check(disabled == KS_AUTO_NONE, "disabled auto-trip never trips");

    KillSwitchAutoTripReason safe = KillSwitchEvaluateAutoTrip(
        KS_Disabled, true, 100.0, 0.05, 10000.0, 9900.0);
    Check(safe == KS_AUTO_NONE, "equity within both thresholds does not trip");
    Check(!KillSwitchStateBlocksOrders(StateAfterAutoTrip(KS_Disabled, safe)),
          "no breach leaves orders allowed");

    KillSwitchAutoTripReason daily_equal = KillSwitchEvaluateAutoTrip(
        KS_Disabled, true, 100.0, 0.0, 10000.0, 9900.0);
    Check(daily_equal == KS_AUTO_NONE, "daily loss equal to threshold does not trip");

    KillSwitchAutoTripReason drawdown_equal = KillSwitchEvaluateAutoTrip(
        KS_Disabled, true, 0.0, 0.05, 10000.0, 9500.0);
    Check(drawdown_equal == KS_AUTO_NONE, "drawdown equal to threshold does not trip");
}

void TestAutoTripDailyLossBlocksOrders() {
    KillSwitchStateEnum state = KS_Disabled;
    Check(!KillSwitchStateBlocksOrders(state), "orders start allowed");
    KillSwitchAutoTripReason reason = KillSwitchEvaluateAutoTrip(
        state, true, 100.0, 0.0, 10000.0, 9850.0);
    Check(reason == KS_AUTO_DAILY_LOSS, "daily loss beyond threshold trips");
    state = StateAfterAutoTrip(state, reason);
    Check(state == KS_Tripped, "daily-loss trip transitions to the auto-trip state");
    Check(KillSwitchStateBlocksOrders(state), "subsequent order is rejected after daily-loss trip");
}

void TestAutoTripDrawdownBlocksOrders() {
    KillSwitchStateEnum state = KS_Disabled;
    Check(!KillSwitchStateBlocksOrders(state), "orders start allowed");
    KillSwitchAutoTripReason reason = KillSwitchEvaluateAutoTrip(
        state, true, 0.0, 0.05, 10000.0, 9400.0);
    Check(reason == KS_AUTO_DRAWDOWN, "drawdown beyond threshold trips");
    state = StateAfterAutoTrip(state, reason);
    Check(state == KS_Tripped, "drawdown trip transitions to the auto-trip state");
    Check(KillSwitchStateBlocksOrders(state), "subsequent order is rejected after drawdown trip");
    Check(KillSwitchStateIsAutoTripped(state), "drawdown block has auto-trip semantics");
}

void TestManualBlockStaysManual() {
    KillSwitchAutoTripReason manual = KillSwitchEvaluateAutoTrip(
        KS_Enabled, true, 100.0, 0.05, 10000.0, 5000.0);
    Check(manual == KS_AUTO_NONE, "manual block state is not reclassified by auto-trip");

    KillSwitchAutoTripReason tripped = KillSwitchEvaluateAutoTrip(
        KS_Tripped, true, 100.0, 0.05, 10000.0, 5000.0);
    Check(tripped == KS_AUTO_NONE, "already tripped state does not report another transition");
}

void TestInvalidEquityAndBaseline() {
    KillSwitchAutoTripReason zero_equity = KillSwitchEvaluateAutoTrip(
        KS_Disabled, true, 100.0, 0.05, 10000.0, 0.0);
    Check(zero_equity == KS_AUTO_NONE, "zero equity does not trip");

    KillSwitchAutoTripReason negative_equity = KillSwitchEvaluateAutoTrip(
        KS_Disabled, true, 100.0, 0.05, 10000.0, -1.0);
    Check(negative_equity == KS_AUTO_NONE, "negative equity does not trip");

    KillSwitchAutoTripReason zero_baseline = KillSwitchEvaluateAutoTrip(
        KS_Disabled, true, 100.0, 0.05, 0.0, 5000.0);
    Check(zero_baseline == KS_AUTO_NONE, "missing day-start baseline does not trip");

    double nan_equity = MathSqrt(-1.0);
    KillSwitchAutoTripReason non_finite = KillSwitchEvaluateAutoTrip(
        KS_Disabled, true, 100.0, 0.05, 10000.0, nan_equity);
    Check(non_finite == KS_AUTO_NONE, "non-finite equity does not trip");
}

void OnStart() {
    TestStateSemantics();
    TestAutoTripDisabledAndNoBreach();
    TestAutoTripDailyLossBlocksOrders();
    TestAutoTripDrawdownBlocksOrders();
    TestManualBlockStaysManual();
    TestInvalidEquityAndBaseline();
    Print("test_kill_switch: ", g_checks - g_failures, "/", g_checks, " checks passed");
    if (g_failures > 0) {
        Print("test_kill_switch: ", g_failures, " checks FAILED");
    }
}
