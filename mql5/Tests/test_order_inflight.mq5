//+------------------------------------------------------------------+
//| test_order_inflight.mq5                                          |
//| Deterministic regression tests for async in-flight reservations. |
//+------------------------------------------------------------------+
#property strict

#include "../Include/Mt5Bridge/Orders_Inflight.mqh"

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

void TestDuplicateSubmissionRejected() {
    InflightResetAll();
    int first = InflightReserve("CIDDUPLICATE1", "EURUSD", 0, 0.10, "fp", 101);
    Check(first >= 0, "first reservation succeeds");
    int duplicate = InflightReserve("CIDDUPLICATE1", "EURUSD", 0, 0.10, "fp", 102);
    Check(duplicate == INFLIGHT_RESERVE_DUPLICATE, "duplicate client_order_id is rejected");
    Check(InflightCount() == 1, "duplicate does not consume another slot");

    // An empty client_order_id has no duplicate key and can use another slot.
    int no_cid = InflightReserve("", "EURUSD", 0, 0.10, "", 103);
    Check(no_cid >= 0 && no_cid != first, "reservation without client_order_id succeeds");
    Check(InflightCount() == 2, "distinct reservations occupy distinct slots");
    InflightResetAll();
}

void TestTableExhaustionRejected() {
    InflightResetAll();
    int reserved = 0;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        string cid = "CIDCAP" + IntegerToString(i);
        if (InflightReserve(cid, "EURUSD", 0, 0.10, "fp", (uint)(200 + i)) >= 0) {
            reserved++;
        }
    }
    Check(reserved == ORDER_INFLIGHT_CAPACITY, "table accepts exactly its capacity");
    int overflow = InflightReserve("CIDOVERFLOW", "EURUSD", 0, 0.10, "fp", 999);
    Check(overflow == INFLIGHT_RESERVE_FULL, "full table rejects a new reservation");
    Check(InflightCount() == ORDER_INFLIGHT_CAPACITY, "full table rejection preserves existing slots");

    int duplicate = InflightReserve("CIDCAP0", "EURUSD", 0, 0.10, "fp", 1000);
    Check(duplicate == INFLIGHT_RESERVE_DUPLICATE, "duplicate is reported before capacity");
    InflightResetAll();
}

void TestImmediateRejectionRollsBack() {
    InflightResetAll();
    int slot = InflightReserve("CIDREJECT", "EURUSD", 0, 0.10, "fp", 301);
    Check(slot >= 0, "reservation before submission succeeds");
    InflightClearSlot(slot);
    Check(InflightCount() == 0, "immediate rejection rolls back the reservation");
    Check(!InflightIsCidBusy("CIDREJECT"), "rolled-back client_order_id is reusable");

    int retried = InflightReserve("CIDREJECT", "EURUSD", 0, 0.10, "fp", 302);
    Check(retried >= 0, "client_order_id can be reserved again after rollback");
    InflightResetAll();
}

void TestRequestCorrelationAndRetcodes() {
    InflightResetAll();
    int slot = InflightReserve("CIDCORRELATE", "EURUSD", 0, 0.10, "fp", 401);
    Check(slot >= 0, "reservation for correlation succeeds");
    Check(InflightBindRequest(slot, 9001, 777), "terminal request id and order ticket bind");
    Check(InflightFindByRequestId(9001) == slot, "slot is found by terminal request id");
    Check(InflightFindByPipeRequestId(401) == slot, "slot is found by pipe request id");
    Check(InflightFindByOrderTicket(777) == slot, "slot is found by correlated order ticket");

    int wrong_request = InflightCorrelateRequest(9002, 888, "CIDCORRELATE");
    Check(wrong_request == -1, "mismatched request id does not correlate another request");
    Check(InflightFindByRequestId(9001) == slot, "mismatched request id preserves original reservation");
    Check(InflightFindByOrderTicket(777) == slot, "mismatched request id preserves correlated ticket");

    Check(!InflightIsDefinitiveRejectionRetcode(TRADE_RETCODE_DONE), "DONE keeps the slot");
    Check(!InflightIsDefinitiveRejectionRetcode(TRADE_RETCODE_PLACED), "PLACED keeps the slot");
    Check(!InflightIsDefinitiveRejectionRetcode(TRADE_RETCODE_DONE_PARTIAL), "DONE_PARTIAL keeps the slot");
    Check(!InflightIsDefinitiveRejectionRetcode(TRADE_RETCODE_TIMEOUT), "TIMEOUT remains tracked");
    Check(!InflightIsDefinitiveRejectionRetcode(TRADE_RETCODE_CONNECTION), "CONNECTION remains tracked");
    Check(InflightIsDefinitiveRejectionRetcode(TRADE_RETCODE_INVALID_STOPS), "INVALID_STOPS is a definitive rejection");
    InflightResetAll();
}

void OnStart() {
    TestDuplicateSubmissionRejected();
    TestTableExhaustionRejected();
    TestImmediateRejectionRollsBack();
    TestRequestCorrelationAndRetcodes();
    Print("test_order_inflight: ", g_checks - g_failures, "/", g_checks, " checks passed");
    if (g_failures > 0) {
        Print("test_order_inflight: ", g_failures, " checks FAILED");
    }
}
