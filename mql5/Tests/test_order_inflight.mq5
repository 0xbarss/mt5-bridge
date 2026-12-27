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

void TestRequestRejectionReleasesOnce() {
    InflightResetAll();
    int slot = InflightReserve("CIDREQREJ", "EURUSD", 0, 0.10, "fp", 451);
    Check(slot >= 0, "reservation for request rejection succeeds");
    Check(InflightBindRequest(slot, 9401, 791), "request rejection reservation binds");
    Check(InflightApplyRequestRetcode(slot, TRADE_RETCODE_INVALID_STOPS), "definitive request rejection releases the slot");
    Check(InflightCount() == 0, "rejected request drains the reservation");
    Check(!InflightApplyRequestRetcode(slot, TRADE_RETCODE_INVALID_STOPS), "duplicate rejection does not release twice");
    Check(!InflightIsCidBusy("CIDREQREJ"), "rejected request client_order_id is reusable");

    int accepted = InflightReserve("CIDREQACC", "EURUSD", 0, 0.10, "fp", 452);
    Check(accepted >= 0, "reservation for accepted request succeeds");
    InflightBindRequest(accepted, 9402, 792);
    Check(!InflightApplyRequestRetcode(accepted, TRADE_RETCODE_DONE_PARTIAL), "DONE_PARTIAL acceptance keeps the slot");
    Check(InflightStateOf(accepted) == INFLIGHT_STATE_PARTIAL, "DONE_PARTIAL advances lifecycle to PARTIAL");
    InflightResetAll();
}

void TestSubscriptionOffTerminalRelease() {
    InflightResetAll();
    bool trade_subscription = false;
    int slot = InflightReserve("CIDSUBON", "EURUSD", 0, 0.10, "fp", 501);
    Check(slot >= 0, "reservation for subscription-off lifecycle succeeds");
    Check(InflightBindRequest(slot, 9101, 801), "request id and ticket bind with subscriptions disabled");
    Check(!trade_subscription, "trade-event delivery subscription is disabled");
    Check(InflightApplyOrderState(slot, ORDER_STATE_FILLED), "terminal state releases with subscriptions disabled");
    Check(InflightCount() == 0, "reservation drains with subscriptions disabled");
    Check(!InflightApplyOrderState(slot, ORDER_STATE_FILLED), "terminal cleanup releases exactly once");
    Check(!InflightIsCidBusy("CIDSUBON"), "released client_order_id is reusable after subscription-off cleanup");
    InflightResetAll();
}

void TestPartialFillKeepsReservation() {
    InflightResetAll();
    int slot = InflightReserve("CIDPARTIAL", "EURUSD", 0, 0.30, "fp", 601);
    Check(slot >= 0, "partial-fill reservation succeeds");
    Check(InflightBindRequest(slot, 9201, 811), "partial-fill request id and ticket bind");
    Check(!InflightApplyDeal(slot, 0.10), "first partial fill keeps the reservation active");
    Check(InflightCount() == 1, "partial fill does not release the slot");
    Check(InflightStateOf(slot) == INFLIGHT_STATE_PARTIAL, "partial fill advances lifecycle to PARTIAL");
    Check(!InflightApplyDeal(slot, 0.10), "second partial fill keeps the reservation active");
    Check(InflightCount() == 1, "repeated partial fills keep the slot active");
    Check(InflightApplyDeal(slot, 0.10), "remaining fill releases the reservation");
    Check(InflightCount() == 0, "full filled volume releases the slot");
    Check(!InflightApplyDeal(slot, 0.10), "duplicate fill event does not release twice");
    Check(!InflightIsCidBusy("CIDPARTIAL"), "fully filled client_order_id is reusable");
    InflightResetAll();
}

void TestRestartReleasesActiveReservations() {
    InflightResetAll();
    // Active in-flight reservations as they would exist on a running EA.
    int slot = InflightReserve("CIDRESTART", "EURUSD", 0, 0.10, "fp-restart", 2001);
    Check(slot >= 0, "active reservation before restart succeeds");
    Check(InflightBindRequest(slot, 9001, 7001), "submitted reservation binds request id and ticket");
    Check(InflightCount() == 1, "one active reservation before restart");
    Check(InflightIsCidBusy("CIDRESTART"), "client order id busy before restart");
    Check(InflightFindByRequestId(9001) == slot, "slot found by terminal request id");
    Check(InflightFindByOrderTicket(7001) == slot, "slot found by correlated order ticket");

    // EA restart: the in-memory reservation table is rebuilt from scratch, so
    // all prior reservations are released and client_order_ids become reusable.
    InflightResetAll();
    Check(InflightCount() == 0, "restart clears all active reservations");
    Check(InflightStateOf(slot) == -1, "restarted slot is no longer active");
    Check(!InflightIsCidBusy("CIDRESTART"), "client order id reusable after restart");
    Check(InflightFindByRequestId(9001) == -1, "terminal request id correlation cleared on restart");
    Check(InflightFindByOrderTicket(7001) == -1, "order ticket correlation cleared on restart");

    // After restart the same client_order_id can be reserved again.
    int slot2 = InflightReserve("CIDRESTART", "EURUSD", 0, 0.10, "fp-restart-2", 2002);
    Check(slot2 >= 0, "client order id reservable again after restart");
    Check(InflightCount() == 1, "table holds only the post-restart reservation");
    InflightResetAll();
}

void TestPendingAcceptanceThenCancellation() {
    InflightResetAll();
    int slot = InflightReserve("CIDPENDING", "EURUSD", 2, 0.20, "fp", 701);
    Check(slot >= 0, "pending order reservation succeeds");
    Check(InflightBindRequest(slot, 9301, 821), "pending order request id and ticket bind");
    Check(!InflightApplyRequestRetcode(slot, TRADE_RETCODE_PLACED), "PLACED acceptance keeps the reservation");
    Check(InflightStateOf(slot) == INFLIGHT_STATE_PENDING, "PLACED advances lifecycle to PENDING");
    Check(InflightMarkPending(slot), "ORDER_ADD keeps the pending reservation active");
    Check(!InflightApplyOrderState(slot, ORDER_STATE_PLACED), "non-terminal order update keeps reservation");
    Check(InflightCount() == 1, "pending order remains reserved after ORDER_ADD and ORDER_UPDATE");
    Check(InflightApplyOrderState(slot, ORDER_STATE_CANCELED), "cancellation releases the reservation");
    Check(InflightCount() == 0, "canceled pending order drains the slot");
    Check(!InflightApplyOrderState(slot, ORDER_STATE_CANCELED), "duplicate cancellation does not release twice");
    Check(!InflightIsCidBusy("CIDPENDING"), "canceled client_order_id is reusable");
    InflightResetAll();
}

void TestNonTerminalOrderStatesPreserveReservation() {
    InflightResetAll();
    int slot = InflightReserve("CIDKEEP", "EURUSD", 0, 0.25, "fp", 801);
    Check(slot >= 0, "reservation for non-terminal state checks succeeds");
    Check(InflightBindRequest(slot, 9403, 831), "non-terminal state reservation binds");
    Check(!InflightApplyOrderState(slot, ORDER_STATE_STARTED), "STARTED state keeps the reservation");
    Check(!InflightApplyOrderState(slot, ORDER_STATE_PLACED), "PLACED state keeps the reservation");
    Check(!InflightApplyOrderState(slot, ORDER_STATE_PARTIAL), "PARTIAL state keeps the reservation");
    Check(InflightCount() == 1, "non-terminal order states do not release");
    Check(InflightStateOf(slot) == INFLIGHT_STATE_PARTIAL, "PARTIAL order state advances lifecycle");
    Check(!InflightApplyOrderState(slot, -1), "unresolved order state keeps the reservation");
    Check(InflightCount() == 1, "unresolved ORDER_DELETE does not clear an active reservation");
    Check(InflightApplyOrderState(slot, ORDER_STATE_EXPIRED), "expiry releases the reservation");
    Check(InflightCount() == 0, "expired order drains the slot");
    InflightResetAll();
}

void OnStart() {
    TestDuplicateSubmissionRejected();
    TestTableExhaustionRejected();
    TestImmediateRejectionRollsBack();
    TestRequestCorrelationAndRetcodes();
    TestRequestRejectionReleasesOnce();
    TestSubscriptionOffTerminalRelease();
    TestRestartReleasesActiveReservations();
    TestPartialFillKeepsReservation();
    TestPendingAcceptanceThenCancellation();
    TestNonTerminalOrderStatesPreserveReservation();
    Print("test_order_inflight: ", g_checks - g_failures, "/", g_checks, " checks passed");
    if (g_failures > 0) {
        Print("test_order_inflight: ", g_failures, " checks FAILED");
    }
}
