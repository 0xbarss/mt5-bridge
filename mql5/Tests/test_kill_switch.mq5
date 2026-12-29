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

void TestDrawdownFractionValidation() {
    Check(KillSwitchIsValidMaxDrawdownFraction(0.0), "zero drawdown fraction is valid (disabled)");
    Check(KillSwitchIsValidMaxDrawdownFraction(0.05), "small drawdown fraction is valid");
    Check(KillSwitchIsValidMaxDrawdownFraction(1.0), "fully drawn-down fraction is valid");
    Check(!KillSwitchIsValidMaxDrawdownFraction(-0.01), "negative drawdown fraction is rejected");
    Check(!KillSwitchIsValidMaxDrawdownFraction(1.01), "drawdown fraction above 1.0 is rejected");
    double nan_fraction = MathSqrt(-1.0);
    Check(!KillSwitchIsValidMaxDrawdownFraction(nan_fraction), "non-finite drawdown fraction is rejected");
}

void TestServerDate() {
    Check(KillSwitchServerDate(D'2026.12.25 00:00') == 20261225,
          "server date formats as YYYYMMDD");
    Check(KillSwitchServerDate(D'2026.03.01 23:59') == 20260301,
          "server date includes month and day");
    Check(KillSwitchServerDate(0) == 0, "zero server time has no trading date");
    Check(KillSwitchSanitizeKeyPart("my pipe/a-b_1", 24) == "my_pipe_a_b_1",
          "global variable key parts are sanitized");
    Check(KillSwitchSanitizeKeyPart("abcdef", 3) == "abc",
          "global variable key parts respect the length limit");
}

void TestDayBaselineRolloverResets() {
    int resolved_date = 0;
    double resolved_equity = 0.0;
    KillSwitchDayBaselineAction action = KillSwitchResolveDayBaseline(
        20261226, 20261225, 10000.0, 9700.0, resolved_date, resolved_equity);
    Check(action == KS_BASELINE_RESET, "new server date resets the day baseline");
    Check(resolved_date == 20261226, "reset baseline uses the current server date");
    Check(resolved_equity == 9700.0, "reset baseline uses current equity");

    KillSwitchAutoTripReason below = KillSwitchEvaluateAutoTrip(
        KS_Disabled, true, 100.0, 0.0, resolved_equity, 9600.0);
    Check(below == KS_AUTO_NONE,
          "post-rollover loss below threshold ignores the previous day baseline");
    KillSwitchAutoTripReason breach = KillSwitchEvaluateAutoTrip(
        KS_Disabled, true, 100.0, 0.0, resolved_equity, 9599.0);
    Check(breach == KS_AUTO_DAILY_LOSS,
          "post-rollover loss beyond threshold trips from the new baseline");
}

void TestDayBaselineRestartReusesPersisted() {
    int resolved_date = 0;
    double resolved_equity = 0.0;
    KillSwitchDayBaselineAction action = KillSwitchResolveDayBaseline(
        20261225, 20261225, 10000.0, 9800.0, resolved_date, resolved_equity);
    Check(action == KS_BASELINE_REUSED, "same-day persisted baseline is reused after restart");
    Check(resolved_date == 20261225, "reused baseline keeps the persisted date");
    Check(resolved_equity == 10000.0,
          "reused baseline keeps persisted equity instead of current equity");

    KillSwitchAutoTripReason breach = KillSwitchEvaluateAutoTrip(
        KS_Disabled, true, 150.0, 0.0, resolved_equity, 9800.0);
    Check(breach == KS_AUTO_DAILY_LOSS,
          "daily loss calculation uses the persisted restart baseline");
}

void TestDayBaselineInvalidRecovery() {
    int resolved_date = 0;
    double resolved_equity = 0.0;
    KillSwitchDayBaselineAction missing = KillSwitchResolveDayBaseline(
        20261225, 0, 0.0, 10000.0, resolved_date, resolved_equity);
    Check(missing == KS_BASELINE_RESET, "missing persisted baseline initializes a new one");
    Check(resolved_date == 20261225 && resolved_equity == 10000.0,
          "missing baseline resolves to current date and equity");

    KillSwitchDayBaselineAction corrupt = KillSwitchResolveDayBaseline(
        20261225, 20261225, 0.0, 10000.0, resolved_date, resolved_equity);
    Check(corrupt == KS_BASELINE_RESET, "corrupt persisted equity resets the baseline");

    KillSwitchDayBaselineAction bad_date = KillSwitchResolveDayBaseline(
        0, 20261225, 10000.0, 10000.0, resolved_date, resolved_equity);
    Check(bad_date == KS_BASELINE_NONE, "invalid server date cannot resolve a baseline");

    KillSwitchDayBaselineAction bad_equity = KillSwitchResolveDayBaseline(
        20261225, 20261225, 10000.0, 0.0, resolved_date, resolved_equity);
    Check(bad_equity == KS_BASELINE_NONE, "invalid current equity cannot resolve a baseline");
}

void OnStart() {
    TestStateSemantics();
    TestAutoTripDisabledAndNoBreach();
    TestAutoTripDailyLossBlocksOrders();
    TestAutoTripDrawdownBlocksOrders();
    TestManualBlockStaysManual();
    TestInvalidEquityAndBaseline();
    TestDrawdownFractionValidation();
    TestServerDate();
    TestDayBaselineRolloverResets();
    TestDayBaselineRestartReusesPersisted();
    TestDayBaselineInvalidRecovery();
    Print("test_kill_switch: ", g_checks - g_failures, "/", g_checks, " checks passed");
    if (g_failures > 0) {
        Print("test_kill_switch: ", g_failures, " checks FAILED");
    }
}
