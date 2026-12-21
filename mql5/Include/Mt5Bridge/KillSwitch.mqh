//+------------------------------------------------------------------+
//| KillSwitch.mqh                                                   |
//| MT5 Bridge — runtime kill switch handler.                        |
//+------------------------------------------------------------------+

// Kill switch state (mirrors Rust KillSwitchState).
enum KillSwitchStateEnum { KS_Disabled = 0, KS_Enabled = 1, KS_Tripped = 2 };

// Global kill switch state, initialized from InpEnableKillSwitch on EA start.
KillSwitchStateEnum g_kill_switch_state = KillSwitchStateEnum::KS_Disabled;
ulong   g_kill_switch_orders_blocked = 0;   // Number of orders rejected since EA start.
string  g_kill_switch_reason = "";           // Latest reason for state change/trip.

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
// Both KS_Enabled (manually activated) and KS_Tripped (auto-tripped) block.
bool KillSwitchIsBlocking() {
    return (g_kill_switch_state == KillSwitchStateEnum::KS_Enabled ||
            g_kill_switch_state == KillSwitchStateEnum::KS_Tripped);
}

// Handle CMD_KILL_SWITCH (41):
//   Request : [uchar action][optional str reason]
//     action: 0=Query, 1=Disable, 2=Enable, 3=Trip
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
        case 1: // Disable.
            g_kill_switch_state = KillSwitchStateEnum::KS_Disabled;
            g_kill_switch_reason = (StringLen(reason) > 0) ? reason : "Manually disabled";
            break;
        case 2: // Enable.
            g_kill_switch_state = KillSwitchStateEnum::KS_Enabled;
            g_kill_switch_reason = (StringLen(reason) > 0) ? reason : "Manually enabled";
            break;
        case 3: // Trip.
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
    if (KillSwitchIsBlocking()) {
        g_kill_switch_orders_blocked++;
        Print("MT5Bridge: order rejected — sym=", sym,
              " kill switch is active (state=", (int)g_kill_switch_state,
              ", reason=", g_kill_switch_reason, ")");
        return true;
    }
    return false;
}
