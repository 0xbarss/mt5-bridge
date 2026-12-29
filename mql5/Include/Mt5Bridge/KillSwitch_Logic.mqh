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

enum KillSwitchDayBaselineAction {
    KS_BASELINE_NONE = 0,
    KS_BASELINE_REUSED = 1,
    KS_BASELINE_RESET = 2
};

// Drawdown thresholds are fractions of day-start equity: 0.05 = 5%, 0 disables.
// Values outside [0, 1] or non-finite values are invalid configuration.
bool KillSwitchIsValidMaxDrawdownFraction(const double fraction) {
    return MathIsValidNumber(fraction) && fraction >= 0.0 && fraction <= 1.0;
}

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

// Server trading date as YYYYMMDD. Returns 0 when the timestamp is unavailable.
int KillSwitchServerDate(const datetime server_time) {
    if (server_time <= 0) return 0;
    MqlDateTime dt;
    TimeToStruct(server_time, dt);
    if (dt.year < 1970 || dt.mon < 1 || dt.mon > 12 || dt.day < 1 || dt.day > 31)
        return 0;
    return dt.year * 10000 + dt.mon * 100 + dt.day;
}

// Sanitize a component for a terminal global-variable name. MQL5 allows only
// [A-Za-z0-9_] in global-variable names and limits the full name to 63 chars.
string KillSwitchSanitizeKeyPart(const string value, const int max_len) {
    string out = "";
    int n = StringLen(value);
    for (int i = 0; i < n && i < max_len; i++) {
        ushort c = StringGetCharacter(value, i);
        if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
            (c >= '0' && c <= '9') || c == '_')
            out += ShortToString(c);
        else
            out += "_";
    }
    return out;
}

// Resolve the day-start baseline for current_date. A valid persisted baseline
// for the same server date is reused after a restart; a new or corrupt baseline
// resets to current equity. Callers validate that current_date and current_equity
// are usable before evaluating thresholds.
KillSwitchDayBaselineAction KillSwitchResolveDayBaseline(
    const int current_date,
    const int persisted_date,
    const double persisted_equity,
    const double current_equity,
    int &out_date,
    double &out_equity) {
    out_date = 0;
    out_equity = 0.0;
    if (current_date <= 0) return KS_BASELINE_NONE;
    if (!MathIsValidNumber(current_equity) || current_equity <= 0.0)
        return KS_BASELINE_NONE;

    if (persisted_date == current_date &&
        MathIsValidNumber(persisted_equity) && persisted_equity > 0.0) {
        out_date = persisted_date;
        out_equity = persisted_equity;
        return KS_BASELINE_REUSED;
    }

    out_date = current_date;
    out_equity = current_equity;
    return KS_BASELINE_RESET;
}
