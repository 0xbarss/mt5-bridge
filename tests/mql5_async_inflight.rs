#![allow(clippy::disallowed_methods)]
//! MQL5 async in-flight reservation contract checks.
//!
//! MetaEditor is not available in CI, so these tests parse the MQL5 sources and
//! enforce the submission ordering and reservation invariants that the runtime
//! behavior depends on. `mql5/Tests/test_order_inflight.mq5` holds the
//! deterministic table-behavior tests for a local MetaEditor run.

use std::fs;

fn read_mql5(rel: &str) -> String {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    fs::read_to_string(format!("{manifest_dir}/{rel}"))
        .unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
        .replace("\r\n", "\n")
}

#[test]
fn async_reservation_precedes_broker_submission() {
    let src = read_mql5("mql5/Include/Mt5Bridge/Orders_Send.mqh");
    let async_start = src
        .find("    if (is_async) {")
        .expect("async branch must exist");
    let async_tail = &src[async_start..];
    let async_end = async_tail
        .find("\n    MqlTradeResult res = {};\n    TraceStamp(5, g_current_req_id);\n    bool ok = OrderSend(req, res);")
        .expect("sync branch must follow the async branch");
    let block = &async_tail[..async_end];

    let reserve_pos = block
        .find("InflightReserve(")
        .expect("async branch must reserve an in-flight slot");
    let send_pos = block
        .find("OrderSendAsync(")
        .expect("async branch must submit via OrderSendAsync");
    assert!(
        reserve_pos < send_pos,
        "async reservation must happen before OrderSendAsync"
    );

    let before_send = &block[..send_pos];
    assert!(
        before_send.contains("INFLIGHT_RESERVE_DUPLICATE"),
        "duplicate client_order_id must be checked before submission"
    );
    assert!(
        before_send.contains("inflight_slot < 0"),
        "capacity failure must be checked before submission"
    );

    assert!(
        block.contains("bool accepted = OrderSendAsync(req, res);"),
        "OrderSendAsync result must be stored as a boolean acceptance flag"
    );
    assert!(
        !block.contains("ulong ticket = OrderSendAsync"),
        "OrderSendAsync must not be treated as an order ticket"
    );
    assert!(
        !block.contains("InflightAdd("),
        "legacy ticket-keyed InflightAdd must not be used"
    );

    let after_send = &block[send_pos..];
    let accepted_pos = after_send
        .find("if (!accepted)")
        .expect("immediate rejection branch must exist");
    let rollback_pos = after_send
        .find("InflightClearSlot(inflight_slot)")
        .expect("immediate rejection must roll back the reservation");
    assert!(
        accepted_pos < rollback_pos,
        "rollback must be conditional on definitive immediate rejection"
    );
    assert!(
        after_send.contains("InflightBindRequest(inflight_slot, res.request_id, res.order)"),
        "accepted requests must bind their terminal request id"
    );
}

#[test]
fn inflight_table_has_explicit_reservation_and_request_keys() {
    let table = read_mql5("mql5/Include/Mt5Bridge/Orders_Inflight.mqh");

    assert!(table.contains("#define ORDER_INFLIGHT_CAPACITY 128"));
    assert!(table.contains("bool     used;"));
    assert!(table.contains("ulong    request_id;"));
    assert!(table.contains("uint     pipe_req_id;"));
    assert!(table.contains("ulong    order_ticket;"));
    assert!(
        !table.contains("order_ticket; // MT5 order ticket; 0 == empty slot"),
        "empty slots must use an explicit used flag, not ticket zero"
    );
    assert!(table.contains(
        "if (StringLen(cid) > 0 && InflightIsCidBusy(cid)) return INFLIGHT_RESERVE_DUPLICATE;"
    ));
    assert!(table.contains("int slot = InflightFindFreeSlot();"));
    assert!(table.contains("if (slot < 0) return INFLIGHT_RESERVE_FULL;"));
    assert!(table.contains("bool InflightIsDefinitiveRejectionRetcode(const uint retcode)"));
    assert!(
        table.contains("retcode == TRADE_RETCODE_TIMEOUT || retcode == TRADE_RETCODE_CONNECTION")
    );
    assert!(table.contains("enum OrderInflightState"));
    assert!(table.contains("int      state;"));
    assert!(table.contains("double   filled_volume;"));
    assert!(table.contains("bool InflightReleaseSlot(const int slot)"));
    assert!(table.contains("bool InflightIsTerminalOrderState(const long order_state)"));
    assert!(table.contains("bool InflightApplyOrderState(const int slot, const long order_state)"));
    assert!(table.contains("bool InflightApplyDeal(const int slot, const double deal_volume)"));
    assert!(table.contains("bool InflightApplyRequestRetcode(const int slot, const uint retcode)"));
    assert!(table.contains("ORDER_STATE_FILLED"));
    assert!(table.contains("ORDER_STATE_CANCELED"));
    assert!(table.contains("ORDER_STATE_REJECTED"));
    assert!(table.contains("ORDER_STATE_EXPIRED"));
    assert!(
        !table.contains("InflightRemoveByOrderTicket"),
        "non-terminal ticket removal helper must not remain"
    );
    assert!(
        !table.contains("InflightRemoveByRequestId"),
        "blanket request removal helper must not remain"
    );
}

#[test]
fn trade_transaction_correlates_request_results() {
    let src = read_mql5("mql5/Experts/mt5_bridge.mq5");
    assert!(
        src.contains("if (trans.type == TRADE_TRANSACTION_REQUEST)"),
        "trade transaction tracking must handle TRADE_TRANSACTION_REQUEST"
    );
    assert!(
        src.contains("InflightCorrelateRequest(result.request_id, inflight_ticket, inflight_cid)"),
        "request results must correlate by request id"
    );
    assert!(
        src.contains("InflightIsDefinitiveRejectionRetcode(result.retcode)"),
        "request rejection must use the definitive-rejection helper"
    );
    assert!(
        src.contains("InflightApplyRequestRetcode(inflight_slot, result.retcode)"),
        "definitive request rejection must release the reservation through the lifecycle helper"
    );
}

#[test]
fn inflight_lifecycle_runs_without_trade_subscription() {
    let src = read_mql5("mql5/Experts/mt5_bridge.mq5");
    assert!(
        !src.contains("if (!g_running || !g_trade_subscription)"),
        "internal lifecycle tracking must not return early when trade events are unsubscribed"
    );
    let fn_start = src
        .find("void OnTradeTransaction(")
        .expect("OnTradeTransaction must exist");
    let fn_src = &src[fn_start..];
    let track_pos = fn_src
        .find("TrackInflightLifecycle(trans, result, has_deal, cmt,")
        .expect("OnTradeTransaction must invoke internal lifecycle tracking");
    let gate_pos = fn_src
        .find("if (!g_trade_subscription && !emit_async_rejection) return;")
        .expect("trade-event delivery must be gated after internal tracking");
    assert!(
        track_pos < gate_pos,
        "internal tracking must run before the trade-event subscription gate"
    );
    assert!(
        !fn_src.contains("InflightRemoveByOrderTicket"),
        "trade transaction handler must not clear slots through non-terminal ticket removal"
    );
}

#[test]
fn inflight_releases_only_on_confirmed_terminal_events() {
    let src = read_mql5("mql5/Experts/mt5_bridge.mq5");
    let track_start = src
        .find("void TrackInflightLifecycle(")
        .expect("TrackInflightLifecycle must exist");
    let track_tail = &src[track_start..];
    let track_end = track_tail
        .find("\n// Low-latency event-driven trade handler")
        .expect("trade handler marker must follow TrackInflightLifecycle");
    let track = &track_tail[..track_end];

    assert!(track.contains("if (trans.type == TRADE_TRANSACTION_ORDER_ADD)"));
    assert!(track.contains("InflightMarkPending(inflight_slot)"));
    assert!(track.contains("if (trans.type == TRADE_TRANSACTION_DEAL_ADD)"));
    assert!(track.contains("InflightApplyDeal(inflight_slot, deal_volume)"));
    assert!(track.contains("trans.type == TRADE_TRANSACTION_ORDER_DELETE"));
    assert!(
        track.contains("ResolveOrderLifecycleState(trans.order, order_state)"),
        "ORDER_UPDATE/ORDER_DELETE must resolve a confirmed order state"
    );
    assert!(track.contains("InflightApplyOrderState(inflight_slot, order_state)"));
    assert!(!track.contains("InflightRemoveByOrderTicket"));
    assert!(
        !track.contains("InflightClearSlot"),
        "lifecycle tracking must release only through terminal lifecycle helpers"
    );
}

#[test]
fn lifecycle_regression_script_covers_required_scenarios() {
    let tests = read_mql5("mql5/Tests/test_order_inflight.mq5");
    for test_name in [
        "TestSubscriptionOffTerminalRelease",
        "TestPartialFillKeepsReservation",
        "TestPendingAcceptanceThenCancellation",
        "TestNonTerminalOrderStatesPreserveReservation",
    ] {
        assert!(
            tests.contains(test_name),
            "MQL5 lifecycle test script must cover {test_name}"
        );
    }
}

#[test]
fn async_rejections_emit_structured_trade_event_with_request_id_and_retcode() {
    let orders_send = read_mql5("mql5/Include/Mt5Bridge/Orders_Send.mqh");
    assert!(orders_send.contains("void SetOrderReject("));
    assert!(orders_send.contains("void EmitAsyncOrderRejection("));
    assert!(orders_send.contains("SendEvent(h, EVENT_TRADE, payload, 176, g_current_req_id)"));
    assert!(orders_send.contains("else if (status < 0) {\n        EmitAsyncOrderRejection("));
    assert!(orders_send.contains(
        "SetOrderReject(out_status, out_data, out_retcode, TRADE_RETCODE_TRADE_DISABLED)"
    ));
    assert!(orders_send.contains(
        "SetOrderReject(out_status, out_data, out_retcode, TRADE_RETCODE_TOO_MANY_REQUESTS)"
    ));

    let protocol = read_mql5("mql5/Include/Mt5Bridge/Protocol.mqh");
    assert!(protocol.contains("void PackTradeEventPayload("));
    assert!(protocol
        .contains("bool TxEnqueueTrade(const uchar &data[], uint data_len, uint req_id = 0)"));
    assert!(protocol.contains("bool SendEvent(long h, uint event_type, const uchar &data[], uint data_len, uint req_id = 0)"));

    let ea = read_mql5("mql5/Experts/mt5_bridge.mq5");
    assert!(ea.contains("out_pipe_req_id = g_order_inflight[inflight_slot].pipe_req_id;"));
    assert!(ea.contains(
        "int req_retcode = (trans.type == TRADE_TRANSACTION_REQUEST) ? (int)result.retcode : 0;"
    ));
    assert!(ea.contains("req_retcode, inflight_pipe_req_id"));
}
