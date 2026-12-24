//+------------------------------------------------------------------+
//| Orders_Close.mqh                                                 |
//| MT5 Bridge — order close handler.                                |
//+------------------------------------------------------------------+

void HandleOrderClose(long h, const uchar &payload[], uint len) {
    if (len < 8) { SendError(h); return; }
    int off = 0;
    ulong ticket = 0;
    if (!SafeUnpackU64(payload, off, len, ticket)) { SendError(h); return; }

    ulong req_magic = 0;
    if ((uint)off + 8 <= len) {
        SafeUnpackU64(payload, off, len, req_magic);
    }

    uint req_deviation = 10;
    if ((uint)off + 4 <= len) {
        SafeUnpackU32(payload, off, len, req_deviation);
    }

    double req_volume = 0.0;
    if ((uint)off + 8 <= len) {
        SafeUnpackF64(payload, off, len, req_volume);
    }

    // Find position by ticket, or pending order to remove
    if (!PositionSelectByTicket(ticket)) {
        if (OrderSelect(ticket)) {
            long ord_magic = OrderGetInteger(ORDER_MAGIC);
            if (req_magic > 0 && ord_magic != (long)req_magic) {
                Print("MT5Bridge: rejected remove — pending order ticket ", ticket, " magic (", ord_magic,
                      ") does not match requested magic (", req_magic, ")");
                SendError(h);
                return;
            } else if (InpEnforceMagicNumber && InpMagicNumber > 0 && ord_magic != InpMagicNumber) {
                Print("MT5Bridge: rejected remove — pending order ticket ", ticket, " magic (", ord_magic,
                      ") does not match EA magic (", InpMagicNumber, ")");
                SendError(h);
                return;
            } else if (InpMagicNumber > 0 && ord_magic != InpMagicNumber) {
                Print("MT5Bridge: warning — removing pending order ticket ", ticket, " magic (", ord_magic,
                      ") does not match EA magic (", InpMagicNumber, ")");
            }

            MqlTradeRequest pend_req = {};
            pend_req.action = TRADE_ACTION_REMOVE;
            pend_req.order  = ticket;
            pend_req.magic  = (ord_magic > 0) ? ord_magic : InpMagicNumber;

            MqlTradeResult pend_res = {};
            bool pend_ok = OrderSend(pend_req, pend_res);

            uchar pend_data[];
            PackU32(pend_data, pend_res.retcode);
            PackU64(pend_data, 0);
            PackU64(pend_data, pend_res.order);
            PackU64(pend_data, 0);
            PackF64(pend_data, 0.0);
            PackF64(pend_data, 0.0);
            PackF64(pend_data, 0.0);
            PackF64(pend_data, 0.0);
            PackFixedString32(pend_data, "");
            PackU64(pend_data, 0);
            PackU32(pend_data, 0);

            if (pend_ok && (pend_res.retcode == TRADE_RETCODE_DONE ||
                            pend_res.retcode == TRADE_RETCODE_PLACED ||
                            pend_res.retcode == TRADE_RETCODE_DONE_PARTIAL)) {
                SendOkData(h, pend_data, (uint)ArraySize(pend_data));
            } else {
                Print("MT5Bridge: OrderRemove failed — ticket=", ticket, " retcode=", pend_res.retcode);
                SendResponse(h, -1, pend_data, (uint)ArraySize(pend_data));
            }
            return;
        }

        Print("MT5Bridge: position or order not found for ticket=", ticket);
        uchar not_found_data[];
        PackU32(not_found_data, 10036); // TRADE_RETCODE_POSITION_CLOSED
        PackU64(not_found_data, 0);
        PackU64(not_found_data, 0);
        PackU64(not_found_data, ticket);
        PackF64(not_found_data, 0.0);
        PackF64(not_found_data, 0.0);
        PackF64(not_found_data, 0.0);
        PackF64(not_found_data, 0.0);
        PackFixedString32(not_found_data, "");
        PackU64(not_found_data, 0);
        PackU32(not_found_data, 0);
        SendResponse(h, -1, not_found_data, (uint)ArraySize(not_found_data));
        return;
    }

    long pos_magic = PositionGetInteger(POSITION_MAGIC);
    if (req_magic > 0 && pos_magic != (long)req_magic) {
        Print("MT5Bridge: rejected close — position ticket ", ticket, " magic (", pos_magic,
              ") does not match requested magic (", req_magic, ")");
        SendError(h);
        return;
    } else if (InpEnforceMagicNumber && InpMagicNumber > 0 && pos_magic != InpMagicNumber) {
        Print("MT5Bridge: rejected close — position ticket ", ticket, " magic (", pos_magic,
              ") does not match EA magic (", InpMagicNumber, ")");
        SendError(h);
        return;
    } else if (InpMagicNumber > 0 && pos_magic != InpMagicNumber) {
        Print("MT5Bridge: warning — closing position ticket ", ticket, " magic (", pos_magic,
              ") does not match EA magic (", InpMagicNumber, ")");
    }

    string  sym   = PositionGetString(POSITION_SYMBOL);
    double  vol   = PositionGetDouble(POSITION_VOLUME);
    if (req_volume > 0.0 && req_volume <= vol) {
        vol = req_volume;
    }
    ENUM_POSITION_TYPE ptype = (ENUM_POSITION_TYPE)PositionGetInteger(POSITION_TYPE);
    ENUM_ORDER_TYPE close_type = (ptype == POSITION_TYPE_BUY)
                                  ? ORDER_TYPE_SELL : ORDER_TYPE_BUY;

    MqlTradeRequest req = {};
    req.action   = TRADE_ACTION_DEAL;
    req.symbol   = sym;
    req.volume   = vol;
    req.type     = close_type;
    req.price    = SymbolInfoDouble(sym, (close_type == ORDER_TYPE_BUY)
                                        ? SYMBOL_ASK : SYMBOL_BID);
    req.deviation= (req_deviation > 0) ? req_deviation : 10;
    req.position = ticket;
    req.magic    = (pos_magic > 0) ? pos_magic : InpMagicNumber;
    req.comment  = "bridge_close";
    req.type_filling = GetSymbolFillingMode(sym);

    MqlTradeResult res = {};
    bool ok = OrderSend(req, res);

    double exec_price = res.price;
    if (exec_price <= 0.0) {
        if (res.deal > 0 && HistoryDealSelect(res.deal)) {
            exec_price = HistoryDealGetDouble(res.deal, DEAL_PRICE);
        }
        // Do not substitute the requested close quote for a missing fill price.
        // The Rust executor will reconcile the closing deal or keep the
        // position unresolved.
    }

    uchar data[];
    PackU32(data, res.retcode);
    PackU64(data, res.deal);
    PackU64(data, res.order);
    PackU64(data, ticket);
    PackF64(data, res.volume);
    PackF64(data, exec_price);
    PackF64(data, res.bid);
    PackF64(data, res.ask);
    PackFixedString32(data, res.comment);
    PackU64(data, res.request_id);
    PackU32(data, res.retcode_external);

    if (ok && (res.retcode == TRADE_RETCODE_DONE ||
               res.retcode == TRADE_RETCODE_PLACED ||
               res.retcode == TRADE_RETCODE_DONE_PARTIAL)) {
        SendOkData(h, data, (uint)ArraySize(data));
    } else {
        Print("MT5Bridge: OrderClose failed — ticket=", ticket, " retcode=", res.retcode);
        SendResponse(h, -1, data, (uint)ArraySize(data));
    }
}
