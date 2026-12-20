//+------------------------------------------------------------------+
//| MarketData_History.mqh                                           |
//| MT5 Bridge — history orders/deals handlers.                      |
//+------------------------------------------------------------------+

void HandleDealsGet(long h, const uchar &payload[], uint len) {
    int off = 0;
    long from_utc = 0, to_utc = 0;
    ulong magic_filter = 0, ticket_filter = 0, position_filter = 0;
    string symbol_filter = "";
    int item_offset = 0, max_items = 0;

    if (!SafeUnpackI64(payload, off, len, from_utc) ||
        !SafeUnpackI64(payload, off, len, to_utc) ||
        !SafeUnpackU64(payload, off, len, magic_filter) ||
        !SafeUnpackStr(payload, off, len, symbol_filter) ||
        !SafeUnpackU64(payload, off, len, ticket_filter) ||
        !SafeUnpackU64(payload, off, len, position_filter) ||
        !SafeUnpackI32(payload, off, len, item_offset) ||
        !SafeUnpackI32(payload, off, len, max_items)) {
        SendError(h);
        return;
    }
    if (max_items <= 0) max_items = 1000;
    if (to_utc < from_utc || item_offset < 0) { SendError(h); return; }

    bool by_filter = (ticket_filter > 0 || position_filter > 0);
    bool selected = false;
    if (by_filter) {
        selected = HistorySelect(0, TimeCurrent() + 86400);
    } else {
        long from_offset = GetServerUtcOffset((datetime)from_utc);
        long to_offset   = GetServerUtcOffset((datetime)to_utc);
        selected = HistorySelect(
            (datetime)(from_utc + from_offset),
            (datetime)(to_utc + to_offset)
        );
    }
    if (!selected) {
        Print("MT5Bridge: HistorySelect failed for deals query, from=", from_utc, " to=", to_utc, " error=", GetLastError());
        SendError(h);
        return;
    }

    int total = HistoryDealsTotal();
    uchar data[];
    int count = 0;
    int total_matching = 0;

    for (int i = 0; i < total; i++) {
        ulong ticket = HistoryDealGetTicket(i);
        if (ticket == 0) continue;

        if (ticket_filter > 0 && ticket != ticket_filter) continue;
        if (position_filter > 0 &&
            (ulong)HistoryDealGetInteger(ticket, DEAL_POSITION_ID) != position_filter) continue;

        ulong deal_magic = (ulong)HistoryDealGetInteger(ticket, DEAL_MAGIC);
        if (magic_filter > 0 && deal_magic != magic_filter) continue;

        string sym = HistoryDealGetString(ticket, DEAL_SYMBOL);
        if (StringLen(symbol_filter) > 0 && sym != symbol_filter) continue;

        int match_index = total_matching;
        total_matching++;
        if (match_index < item_offset) continue;
        if (count >= max_items) continue;

        long deal_time = HistoryDealGetInteger(ticket, DEAL_TIME);
        long deal_time_msc = HistoryDealGetInteger(ticket, DEAL_TIME_MSC);
        if (InpConvertToUTC) {
            deal_time -= GetServerUtcOffset((datetime)deal_time);
            deal_time_msc -= GetServerUtcOffset((datetime)deal_time) * 1000;
        }

        long deal_type = HistoryDealGetInteger(ticket, DEAL_TYPE);
        long deal_entry = HistoryDealGetInteger(ticket, DEAL_ENTRY);
        long deal_reason = HistoryDealGetInteger(ticket, DEAL_REASON);

        PackU64(data, ticket);
        PackU64(data, (ulong)HistoryDealGetInteger(ticket, DEAL_ORDER));
        PackU64(data, (ulong)HistoryDealGetInteger(ticket, DEAL_POSITION_ID));
        PackI64(data, deal_time);
        PackI64(data, deal_time_msc);
        PackI32(data, (int)deal_type);
        PackI32(data, (int)deal_entry);
        PackU64(data, deal_magic);
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_VOLUME));
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_PRICE));
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_COMMISSION));
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_SWAP));
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_PROFIT));
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_FEE));
        PackI32(data, (int)deal_reason);
        PackFixedString32(data, sym);
        PackFixedString32(data, HistoryDealGetString(ticket, DEAL_COMMENT));
        PackFixedString32(data, HistoryDealGetString(ticket, DEAL_EXTERNAL_ID));

        count++;
    }

    SendResponse(h, total_matching, data, (uint)ArraySize(data));
}
void HandleHistoryOrdersTotal(long h, const uchar &payload[], uint len) {
    int off = 0;
    long from_utc = 0, to_utc = 0;
    if (!SafeUnpackI64(payload, off, len, from_utc) ||
        !SafeUnpackI64(payload, off, len, to_utc) ||
        to_utc < from_utc) {
        SendError(h);
        return;
    }

    long from_offset = GetServerUtcOffset((datetime)from_utc);
    long to_offset   = GetServerUtcOffset((datetime)to_utc);

    if (!HistorySelect((datetime)(from_utc + from_offset), (datetime)(to_utc + to_offset))) {
        Print("MT5Bridge: HistorySelect failed for orders total query, from=", from_utc, " to=", to_utc, " error=", GetLastError());
        SendError(h);
        return;
    }

    int total = HistoryOrdersTotal();
    uchar empty[1];
    SendResponse(h, total, empty, 0);
}
void HandleHistoryOrdersGet(long h, const uchar &payload[], uint len) {
    int off = 0;
    long from_utc = 0, to_utc = 0;
    ulong ticket_filter = 0, position_filter = 0;
    int max_items = 0;
    if (!SafeUnpackI64(payload, off, len, from_utc) ||
        !SafeUnpackI64(payload, off, len, to_utc) ||
        !SafeUnpackU64(payload, off, len, ticket_filter) ||
        !SafeUnpackU64(payload, off, len, position_filter) ||
        !SafeUnpackI32(payload, off, len, max_items) ||
        to_utc < from_utc) {
        SendError(h);
        return;
    }
    if (max_items <= 0) max_items = 1000;

    bool by_filter = (ticket_filter > 0 || position_filter > 0);
    bool selected = false;
    if (by_filter) {
        selected = HistorySelect(0, TimeCurrent() + 86400);
    } else {
        long from_offset = GetServerUtcOffset((datetime)from_utc);
        long to_offset   = GetServerUtcOffset((datetime)to_utc);
        selected = HistorySelect((datetime)(from_utc + from_offset), (datetime)(to_utc + to_offset));
    }
    if (!selected) {
        Print("MT5Bridge: HistorySelect failed for orders query, from=", from_utc, " to=", to_utc, " error=", GetLastError());
        SendError(h);
        return;
    }

    int total = HistoryOrdersTotal();
    uchar data[];
    int count = 0;
    int total_matching = 0;

    for (int i = 0; i < total; i++) {
        ulong ticket = HistoryOrderGetTicket(i);
        if (ticket == 0) continue;
        if (ticket_filter > 0 && ticket != ticket_filter) continue;
        if (position_filter > 0 &&
            (ulong)HistoryOrderGetInteger(ticket, ORDER_POSITION_ID) != position_filter) continue;

        total_matching++;
        if (count >= max_items) continue;

        long ord_time_setup     = HistoryOrderGetInteger(ticket, ORDER_TIME_SETUP);
        long ord_time_setup_msc = HistoryOrderGetInteger(ticket, ORDER_TIME_SETUP_MSC);
        long ord_time_done      = HistoryOrderGetInteger(ticket, ORDER_TIME_DONE);
        long ord_time_done_msc  = HistoryOrderGetInteger(ticket, ORDER_TIME_DONE_MSC);
        long ord_time_exp       = HistoryOrderGetInteger(ticket, ORDER_TIME_EXPIRATION);
        if (InpConvertToUTC) {
            if (ord_time_setup > 0)
                ord_time_setup -= GetServerUtcOffset((datetime)ord_time_setup);
            if (ord_time_setup_msc > 0)
                ord_time_setup_msc -= GetServerUtcOffset((datetime)(ord_time_setup_msc / 1000)) * 1000;
            if (ord_time_done > 0)
                ord_time_done -= GetServerUtcOffset((datetime)ord_time_done);
            if (ord_time_done_msc > 0)
                ord_time_done_msc -= GetServerUtcOffset((datetime)(ord_time_done_msc / 1000)) * 1000;
            if (ord_time_exp > 0)
                ord_time_exp -= GetServerUtcOffset((datetime)ord_time_exp);
        }

        int ord_type            = (int)HistoryOrderGetInteger(ticket, ORDER_TYPE);
        int ord_type_time       = (int)HistoryOrderGetInteger(ticket, ORDER_TYPE_TIME);
        int ord_type_filling    = (int)HistoryOrderGetInteger(ticket, ORDER_TYPE_FILLING);
        int ord_state           = (int)HistoryOrderGetInteger(ticket, ORDER_STATE);
        ulong ord_magic         = (ulong)HistoryOrderGetInteger(ticket, ORDER_MAGIC);
        ulong ord_position_id   = (ulong)HistoryOrderGetInteger(ticket, ORDER_POSITION_ID);
        ulong ord_position_by   = (ulong)HistoryOrderGetInteger(ticket, ORDER_POSITION_BY_ID);
        int ord_reason          = (int)HistoryOrderGetInteger(ticket, ORDER_REASON);
        double vol_init         = HistoryOrderGetDouble(ticket, ORDER_VOLUME_INITIAL);
        double vol_curr         = HistoryOrderGetDouble(ticket, ORDER_VOLUME_CURRENT);
        double price_open       = HistoryOrderGetDouble(ticket, ORDER_PRICE_OPEN);
        double sl               = HistoryOrderGetDouble(ticket, ORDER_SL);
        double tp               = HistoryOrderGetDouble(ticket, ORDER_TP);
        double price_curr       = HistoryOrderGetDouble(ticket, ORDER_PRICE_CURRENT);
        double price_stoplimit  = HistoryOrderGetDouble(ticket, ORDER_PRICE_STOPLIMIT);
        string sym              = HistoryOrderGetString(ticket, ORDER_SYMBOL);
        string comment          = HistoryOrderGetString(ticket, ORDER_COMMENT);
        string external_id      = HistoryOrderGetString(ticket, ORDER_EXTERNAL_ID);

        PackU64(data, ticket);
        PackI64(data, ord_time_setup);
        PackI64(data, ord_time_setup_msc);
        PackI64(data, ord_time_done);
        PackI64(data, ord_time_done_msc);
        PackI64(data, ord_time_exp);
        PackI32(data, ord_type);
        PackI32(data, ord_type_time);
        PackI32(data, ord_type_filling);
        PackI32(data, ord_state);
        PackU64(data, ord_magic);
        PackU64(data, ord_position_id);
        PackU64(data, ord_position_by);
        PackI32(data, ord_reason);
        PackF64(data, vol_init);
        PackF64(data, vol_curr);
        PackF64(data, price_open);
        PackF64(data, sl);
        PackF64(data, tp);
        PackF64(data, price_curr);
        PackF64(data, price_stoplimit);
        PackFixedString32(data, sym);
        PackFixedString32(data, comment);
        PackFixedString32(data, external_id);

        count++;
    }

    SendResponse(h, total_matching, data, (uint)ArraySize(data));
}
