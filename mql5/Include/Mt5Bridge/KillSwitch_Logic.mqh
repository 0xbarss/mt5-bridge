//+------------------------------------------------------------------+
//| KillSwitch_Logic.mqh                                             |
//| MT5 Bridge — kill switch states and threshold evaluation.        |
//+------------------------------------------------------------------+

// Wire-visible kill switch state (mirrors Rust KillSwitchState).
//   KS_Disabled: orders allowed; auto-trip monitoring runs when enabled.
//   KS_Enabled : manual block; orders rejected until explicitly changed.
//   KS_Tripped : automatic threshold block (also set by explicit Trip action);
//                orders rejected until explicitly reset while the breach persists.
enum KillSwitchStateEnum { KS_Disabled = 0, KS_Enabled = 1, KS_Tripped = 2 };

enum KillSwitchAutoTripReason {
    KS_AUTO_NONE = 0,
    KS_AUTO_DAILY_LOSS = 1,
    KS_AUTO_DRAWDOWN = 2
};

bool KillSwitchStateBlocksOrders(const KillSwitchStateEnum state) {
    return (state == KS_Enabled || state == KS_Tripped);
}

bool KillSwitchStateIsManualBlock(const KillSwitchStateEnum state) {
    return (state == KS_Enabled);
}

bool KillSwitchStateIsAutoTripped(const KillSwitchStateEnum state) {
    return (state == KS_Tripped);
}

// Evaluate risk thresholds only while orders are allowed. Manual blocks stay
// manual and an existing auto-trip block stays tripped until explicitly reset.
KillSwitchAutoTripReason KillSwitchEvaluateAutoTrip(
    const KillSwitchStateEnum state,
    const bool auto_trip_enabled,
    const double max_daily_loss,
    const double max_drawdown_fraction,
    const double day_start_equity,
    const double equity) {
    if (!auto_trip_enabled) return KS_AUTO_NONE;
    if (state != KS_Disabled) return KS_AUTO_NONE;
    if (!MathIsValidNumber(equity) || equity <= 0.0) return KS_AUTO_NONE;
    if (!MathIsValidNumber(day_start_equity) || day_start_equity <= 0.0) return KS_AUTO_NONE;

    if (MathIsValidNumber(max_daily_loss) && max_daily_loss > 0.0) {
        double daily_loss = day_start_equity - equity;
        if (daily_loss > max_daily_loss) return KS_AUTO_DAILY_LOSS;
    }

    if (MathIsValidNumber(max_drawdown_fraction) && max_drawdown_fraction > 0.0) {
        double drawdown = (day_start_equity - equity) / day_start_equity;
        if (drawdown > max_drawdown_fraction) return KS_AUTO_DRAWDOWN;
    }

    return KS_AUTO_NONE;
}
