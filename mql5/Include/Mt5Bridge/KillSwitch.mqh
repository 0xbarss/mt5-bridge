//+------------------------------------------------------------------+
//| KillSwitch.mqh                                                   |
//| MT5 Bridge — runtime kill switch handler.                        |
//+------------------------------------------------------------------+

// Global kill switch state, initialized from InpEnableKillSwitch on EA start.
// KS_Disabled allows orders and runs auto-trip monitoring when enabled;
// KS_Enabled is a manual block; KS_Tripped is an automatic threshold block.
KillSwitchStateEnum g_kill_switch_state = KillSwitchStateEnum::KS_Disabled;
ulong   g_kill_switch_orders_blocked = 0;   // Number of orders rejected since EA start.
string  g_kill_switch_reason = "";           // Latest reason for state change/trip.
int     g_kill_switch_baseline_date = 0;     // Server trading date (YYYYMMDD) for the baseline.
double  g_kill_switch_day_start_equity = 0.0; // Day-start equity baseline for drawdown/daily-loss checks.

// Initialize kill switch state from EA input.
void KillSwitchInit() {
    if (InpEnableKillSwitch) {
        g_kill_switch_state = KillSwitchStateEnum::KS_Enabled;
        g_kill_switch_reason = "Initialized from InpEnableKillSwitch";
    } else {
        g_kill_switch_state = KillSwitchStateEnum::KS_Disabled;
        g_kill_switch_reason = "";
    }
}

// Returns true when the kill switch is actively blocking outgoing orders.
// Both KS_Enabled (manual block) and KS_Tripped (auto-trip block) reject orders.
bool KillSwitchIsBlocking() {
    return KillSwitchStateBlocksOrders(g_kill_switch_state);
}

// Terminal-global keys for the persisted baseline, scoped by pipe and account
// so multiple bridge instances or accounts in one terminal do not interfere.
string KillSwitchBaselineScopeName() {
    string pipe = KillSwitchSanitizeKeyPart(InpPipeName, 28);
    long login = AccountInfoInteger(ACCOUNT_LOGIN);
    string account = KillSwitchSanitizeKeyPart(IntegerToString(login), 12);
    return "mt5bridge_ks_" + pipe + "_" + account;
}

string KillSwitchBaselineDateVarName() {
    return KillSwitchBaselineScopeName() + "_date";
}

string KillSwitchBaselineEquityVarName() {
    return KillSwitchBaselineScopeName() + "_equity";
}

// Ensure the in-memory baseline matches the current server trading date.
// Same-day persisted values survive restarts; a date change resets to current
// equity. The date is written after the equity as the commit marker.
void KillSwitchEnsureDayBaseline(const int current_date, const double equity) {
    if (g_kill_switch_baseline_date == current_date &&
        MathIsValidNumber(g_kill_switch_day_start_equity) &&
        g_kill_switch_day_start_equity > 0.0) {
        return;
    }

    string date_var = KillSwitchBaselineDateVarName();
    string equity_var = KillSwitchBaselineEquityVarName();
    int persisted_date = 0;
    double persisted_equity = 0.0;
    if (GlobalVariableCheck(date_var) && GlobalVariableCheck(equity_var)) {
        persisted_date = (int)GlobalVariableGet(date_var);
        persisted_equity = GlobalVariableGet(equity_var);
    }

    int resolved_date = 0;
    double resolved_equity = 0.0;
    KillSwitchDayBaselineAction action = KillSwitchResolveDayBaseline(
        current_date, persisted_date, persisted_equity, equity,
        resolved_date, resolved_equity);
    if (action == KS_BASELINE_NONE) return;

    g_kill_switch_baseline_date = resolved_date;
    g_kill_switch_day_start_equity = resolved_equity;
    if (action == KS_BASELINE_REUSED) return;

    if (persisted_date > 0 && persisted_date != current_date) {
        Print("MT5Bridge: kill switch day baseline reset for server date ", current_date,
              " (previous date ", persisted_date, ")");
    } else if (persisted_date == 0) {
        Print("MT5Bridge: kill switch day baseline initialized for server date ", current_date);
    }

    if (GlobalVariableSet(equity_var, resolved_equity) == 0 ||
        GlobalVariableSet(date_var, (double)resolved_date) == 0) {
        Print("MT5Bridge: WARNING — failed to persist kill switch day baseline");
    }
}

// Auto-trip the kill switch when risk thresholds are breached while orders are
// allowed. Checks max daily loss and max drawdown from day-start equity.
// Returns true if the state transitioned to Tripped on this call.
bool KillSwitchAutoTripCheck() {
    if (!InpKillSwitchAutoTrip) return false;

    double equity = AccountInfoDouble(ACCOUNT_EQUITY);
    if (!MathIsValidNumber(equity) || equity <= 0.0) return false;

    int current_date = KillSwitchServerDate(TimeTradeServer());
    if (current_date <= 0) current_date = KillSwitchServerDate(TimeCurrent());
    if (current_date <= 0) return false;

    KillSwitchEnsureDayBaseline(current_date, equity);

    if (KillSwitchIsBlocking()) return false;

    KillSwitchAutoTripReason reason = KillSwitchEvaluateAutoTrip(
        g_kill_switch_state, InpKillSwitchAutoTrip,
        InpKillSwitchMaxDailyLoss, InpKillSwitchMaxDrawdownFraction,
        g_kill_switch_day_start_equity, equity);

    if (reason == KS_AUTO_DAILY_LOSS) {
        double daily_loss = g_kill_switch_day_start_equity - equity; // positive = loss
        g_kill_switch_state = KillSwitchStateEnum::KS_Tripped;
        g_kill_switch_reason = "Auto-tripped: max daily loss exceeded";
        Print("MT5Bridge: kill switch auto-tripped — daily loss ", DoubleToString(daily_loss, 2),
              " exceeds limit ", DoubleToString(InpKillSwitchMaxDailyLoss, 2));
        return true;
    }

    if (reason == KS_AUTO_DRAWDOWN) {
        double drawdown = (g_kill_switch_day_start_equity - equity) /
                          g_kill_switch_day_start_equity;
        g_kill_switch_state = KillSwitchStateEnum::KS_Tripped;
        g_kill_switch_reason = "Auto-tripped: max drawdown exceeded";
        Print("MT5Bridge: kill switch auto-tripped — drawdown ", DoubleToString(drawdown * 100.0, 2),
              "% exceeds limit ", DoubleToString(InpKillSwitchMaxDrawdownFraction * 100.0, 2), "%");
        return true;
    }

    return false;
}

// Handle CMD_KILL_SWITCH (41):
//   Request : [uchar action][optional str reason]
//     action: 0=Query, 1=Disable (clear manual or auto-trip block),
//             2=Enable (manual block), 3=Trip (auto-trip block)
//   Response: [uchar state][ulong orders_blocked][str reason] (status 1)
void HandleKillSwitch(long h, const uchar &payload[], uint len) {
    int off = 0;
    uchar action = 0;

    if (!SafeUnpackU8(payload, off, len, action)) {
        Print("MT5Bridge: KillSwitch — malformed request (cmd=", g_current_cmd, ")");
        SendError(h);
        return;
    }

    // Optional reason string: [u32 len][bytes], absent on older clients.
    string reason = "";
    if ((uint)off + 4 <= len) {
        if (!SafeUnpackStr(payload, off, len, reason)) {
            Print("MT5Bridge: KillSwitch — malformed reason string (cmd=", g_current_cmd, ")");
            SendError(h);
            return;
        }
    }

    // Process the requested action.
    switch (action) {
        case 0: // Query — no state change.
            break;
        case 1: // Disable — clear manual or auto-trip block.
            g_kill_switch_state = KillSwitchStateEnum::KS_Disabled;
            g_kill_switch_reason = (StringLen(reason) > 0) ? reason : "Manually disabled";
            break;
        case 2: // Enable — manual block.
            g_kill_switch_state = KillSwitchStateEnum::KS_Enabled;
            g_kill_switch_reason = (StringLen(reason) > 0) ? reason : "Manually enabled";
            break;
        case 3: // Trip — auto-trip block state.
            g_kill_switch_state = KillSwitchStateEnum::KS_Tripped;
            g_kill_switch_reason = (StringLen(reason) > 0) ? reason : "Manually tripped";
            break;
        default:
            Print("MT5Bridge: KillSwitch — invalid action ", (int)action);
            SendError(h);
            return;
    }

    // Build response: [uchar state][ulong orders_blocked][str reason].
    uchar data[];
    PackU8(data, (uchar)g_kill_switch_state);
    PackU64(data, g_kill_switch_orders_blocked);
    PackStr(data, g_kill_switch_reason);
    SendOkData(h, data, (uint)ArraySize(data));
}

// Check and enforce the kill switch on order send. Returns true if blocked.
// When blocked, increments g_kill_switch_orders_blocked and logs the rejection.
bool KillSwitchCheckBlock(string sym) {
    // Auto-trip on risk breach: evaluate thresholds before deciding whether to block.
    KillSwitchAutoTripCheck();

    if (KillSwitchIsBlocking()) {
        g_kill_switch_orders_blocked++;
        Print("MT5Bridge: order rejected — sym=", sym,
              " kill switch is active (state=", (int)g_kill_switch_state,
              ", reason=", g_kill_switch_reason, ")");
        return true;
    }
    return false;
}
