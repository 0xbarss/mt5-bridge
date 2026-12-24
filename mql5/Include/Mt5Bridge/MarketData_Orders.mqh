//+------------------------------------------------------------------+
//| MarketData_Orders.mqh                                            |
//| MT5 Bridge — working orders handler.                             |
//+------------------------------------------------------------------+

void HandleOrdersGet(long h, const uchar &payload[], uint len) {
    int off = 0;
    ulong magic_filter = 0;
    string symbol_filter = "";
    int max_items = 0;

    SafeUnpackU64(payload, off, len, magic_filter);
    SafeUnpackStr(payload, off, len, symbol_filter);
    SafeUnpackI32(payload, off, len, max_items);
    if (max_items <= 0) max_items = 1000;

    int total = OrdersTotal();
    uchar data[];
    int count = 0;
    int total_matching = 0;

    for (int i = 0; i < total; i++) {
        ulong ticket = OrderGetTicket(i);
        if (ticket == 0) continue;

        ulong ord_magic = (ulong)OrderGetInteger(ORDER_MAGIC);
        if (magic_filter > 0 && ord_magic != magic_filter) continue;

        string sym = OrderGetString(ORDER_SYMBOL);
        if (StringLen(symbol_filter) > 0 && sym != symbol_filter) continue;

        total_matching++;
        if (count >= max_items) continue;

        long ord_time_setup     = OrderGetInteger(ORDER_TIME_SETUP);
        long ord_time_setup_msc = OrderGetInteger(ORDER_TIME_SETUP_MSC);
        long ord_time_done      = OrderGetInteger(ORDER_TIME_DONE);
        long ord_time_done_msc  = OrderGetInteger(ORDER_TIME_DONE_MSC);
        long ord_time_exp       = OrderGetInteger(ORDER_TIME_EXPIRATION);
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
        int ord_type            = (int)OrderGetInteger(ORDER_TYPE);
        int ord_type_time       = (int)OrderGetInteger(ORDER_TYPE_TIME);
        int ord_type_filling    = (int)OrderGetInteger(ORDER_TYPE_FILLING);
        int ord_state           = (int)OrderGetInteger(ORDER_STATE);
        ulong ord_position_id   = (ulong)OrderGetInteger(ORDER_POSITION_ID);
        ulong ord_position_by   = (ulong)OrderGetInteger(ORDER_POSITION_BY_ID);
        int ord_reason          = (int)OrderGetInteger(ORDER_REASON);
        double vol_init         = OrderGetDouble(ORDER_VOLUME_INITIAL);
        double vol_curr         = OrderGetDouble(ORDER_VOLUME_CURRENT);
        double price_open       = OrderGetDouble(ORDER_PRICE_OPEN);
        double sl               = OrderGetDouble(ORDER_SL);
        double tp               = OrderGetDouble(ORDER_TP);
        double price_curr       = OrderGetDouble(ORDER_PRICE_CURRENT);
        double price_stoplimit  = OrderGetDouble(ORDER_PRICE_STOPLIMIT);
        string comment          = OrderGetString(ORDER_COMMENT);
        string external_id      = OrderGetString(ORDER_EXTERNAL_ID);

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
