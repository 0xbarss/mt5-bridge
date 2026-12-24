//+------------------------------------------------------------------+
//| MarketData_Positions.mqh                                         |
//| MT5 Bridge — positions handler.                                  |
//+------------------------------------------------------------------+

void HandlePositionsGet(long h, const uchar &payload[], uint len) {
    int off = 0;
    ulong magic_filter = 0;
    string symbol_filter = "";
    int max_items = 0;

    SafeUnpackU64(payload, off, len, magic_filter);
    SafeUnpackStr(payload, off, len, symbol_filter);
    SafeUnpackI32(payload, off, len, max_items);
    if (max_items <= 0) max_items = 1000;

    int total = PositionsTotal();
    uchar data[];
    int count = 0;
    int total_matching = 0;

    for (int i = 0; i < total; i++) {
        ulong ticket = PositionGetTicket(i);
        if (ticket == 0) continue;

        ulong pos_magic = (ulong)PositionGetInteger(POSITION_MAGIC);
        if (magic_filter > 0 && pos_magic != magic_filter) continue;

        string sym = PositionGetString(POSITION_SYMBOL);
        if (StringLen(symbol_filter) > 0 && sym != symbol_filter) continue;

        total_matching++;
        if (count >= max_items) continue;

        long pos_time     = PositionGetInteger(POSITION_TIME);
        if (InpConvertToUTC) pos_time -= GetServerUtcOffset((datetime)pos_time);
        int pos_type      = (int)PositionGetInteger(POSITION_TYPE);
        double volume     = PositionGetDouble(POSITION_VOLUME);
        double price_open = PositionGetDouble(POSITION_PRICE_OPEN);
        double sl         = PositionGetDouble(POSITION_SL);
        double tp         = PositionGetDouble(POSITION_TP);
        double price_curr = PositionGetDouble(POSITION_PRICE_CURRENT);
        double profit     = PositionGetDouble(POSITION_PROFIT);
        double swap       = PositionGetDouble(POSITION_SWAP);
        string comment    = PositionGetString(POSITION_COMMENT);
        ulong pos_id      = (ulong)PositionGetInteger(POSITION_IDENTIFIER);
        int pos_reason    = (int)PositionGetInteger(POSITION_REASON);
        long pos_time_msc   = PositionGetInteger(POSITION_TIME_MSC);
        long pos_time_upd   = PositionGetInteger(POSITION_TIME_UPDATE);
        long pos_time_upd_msc = PositionGetInteger(POSITION_TIME_UPDATE_MSC);
        if (InpConvertToUTC) {
            pos_time_msc   -= GetServerUtcOffset((datetime)(pos_time_msc / 1000)) * 1000;
            pos_time_upd   -= GetServerUtcOffset((datetime)pos_time_upd);
            pos_time_upd_msc -= GetServerUtcOffset((datetime)(pos_time_upd_msc / 1000)) * 1000;
        }

        PackU64(data, ticket);
        PackI64(data, pos_time);
        PackI32(data, pos_type);
        PackU64(data, pos_magic);
        PackF64(data, volume);
        PackF64(data, price_open);
        PackF64(data, sl);
        PackF64(data, tp);
        PackF64(data, price_curr);
        PackF64(data, profit);
        PackF64(data, swap);
        PackFixedString32(data, sym);
        PackFixedString32(data, comment);
        PackU64(data, pos_id);
        PackI32(data, pos_reason);
        PackI64(data, pos_time_msc);
        PackI64(data, pos_time_upd);
        PackI64(data, pos_time_upd_msc);

        count++;
    }

    SendResponse(h, total_matching, data, (uint)ArraySize(data));
}
