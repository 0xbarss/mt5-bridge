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
}

#[test]
fn trade_transaction_correlates_request_results() {
    let src = read_mql5("mql5/Experts/mt5_bridge.mq5");
    assert!(
        src.contains("if (trans.type == TRADE_TRANSACTION_REQUEST)"),
        "OnTradeTransaction must handle TRADE_TRANSACTION_REQUEST"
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
        src.contains("InflightClearSlot(inflight_slot)"),
        "definitive request rejection must release the reservation"
    );
}
