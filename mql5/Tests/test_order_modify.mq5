//+------------------------------------------------------------------+
//| test_order_modify.mq5                                            |
//| Deterministic regression tests for order modify stop-loss policy.|
//+------------------------------------------------------------------+
#property strict

#include "../Include/Mt5Bridge/Protocol.mqh"
#include "../Include/Mt5Bridge/Inputs.mqh"
#include "../Include/Mt5Bridge/Orders_Modify.mqh"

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

void TestRequireStopLossDefault() {
    Check(InpRequireStopLoss == true, "InpRequireStopLoss defaults to true");
}

void TestModifyClearSlTicketFoundFirst() {
    // With InpRequireStopLoss=true and a non-existent ticket, ticket-not-found
    // (10036) must be returned before the SL-policy check (10016). This proves
    // ticket-existence is validated before InpRequireStopLoss is consulted.
    //
    // Full SL-clear rejection (10016) with an existing position/pending order
    // requires a live terminal; this test compiles and exercises the non-ticket
    // path to confirm the check ordering is correct.
    InpRequireStopLoss = true;

    g_tx_len = 0;
    g_tx_off = 0;

    uchar payload[];
    PackU64(payload, 999999);           // non-existent ticket
    PackU8(payload, WIRE_LEVEL_CLEAR);  // sl_mode = CLEAR
    PackF64(payload, 0.0);              // sl = 0
    PackU8(payload, WIRE_LEVEL_KEEP);   // tp_mode = KEEP
    PackF64(payload, 0.0);              // tp = 0

    uint prev_cmd = g_current_cmd;
    uint prev_req_id = g_current_req_id;
    g_current_cmd = CMD_ORDER_MODIFY;
    g_current_req_id = 777;

    HandleOrderModify(INVALID_HANDLE, payload, (uint)ArraySize(payload));

    g_current_cmd = prev_cmd;
    g_current_req_id = prev_req_id;

    Check(g_tx_len > 0, "modify response enqueued for non-existent ticket");

    if (g_tx_len >= 4) {
        uchar retcode_bytes[4];
        ArrayCopy(retcode_bytes, g_tx_active, 0, 0, 4);
        uint retcode = (uint)retcode_bytes[0] | ((uint)retcode_bytes[1] << 8) |
                       ((uint)retcode_bytes[2] << 16) | ((uint)retcode_bytes[3] << 24);
        Check(retcode == 10036, "non-existent ticket returns 10036 before SL-policy check");
    }

    InpRequireStopLoss = true; // reset for other tests
}

void OnStart() {
    TestRequireStopLossDefault();
    TestModifyClearSlTicketFoundFirst();
    Print("test_order_modify: ", g_checks - g_failures, "/", g_checks, " checks passed");
    if (g_failures > 0) {
        Print("test_order_modify: ", g_failures, " checks FAILED");
    }
}
