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
double  g_kill_switch_day_start_equity = 0.0; // Day-start equity baseline for drawdown/daily-loss checks.
bool    g_kill_switch_day_start_initialized = false; // Whether the day-start baseline has been set.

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

// Auto-trip the kill switch when risk thresholds are breached while orders are
// allowed. Checks max daily loss and max drawdown from day-start equity.
// Returns true if the state transitioned to Tripped on this call.
bool KillSwitchAutoTripCheck() {
    if (!InpKillSwitchAutoTrip) return false;
    if (KillSwitchIsBlocking()) return false;

    double equity = AccountInfoDouble(ACCOUNT_EQUITY);
    if (!MathIsValidNumber(equity) || equity <= 0.0) return false;

    // Initialize day-start baseline on first call.
    if (!g_kill_switch_day_start_initialized) {
        g_kill_switch_day_start_equity = equity;
        g_kill_switch_day_start_initialized = true;
        return false;
    }

    KillSwitchAutoTripReason reason = KillSwitchEvaluateAutoTrip(
        g_kill_switch_state, InpKillSwitchAutoTrip,
        InpKillSwitchMaxDailyLoss, InpKillSwitchMaxDrawdownPct,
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
              "% exceeds limit ", DoubleToString(InpKillSwitchMaxDrawdownPct * 100.0, 2), "%");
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
