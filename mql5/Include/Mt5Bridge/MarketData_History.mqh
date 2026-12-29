//+------------------------------------------------------------------+
//| MarketData_History.mqh                                           |
//| MT5 Bridge — history orders/deals handlers.                      |
//+------------------------------------------------------------------+

// Packed deal record size (matches Rust Mt5Deal: 204 bytes).
#define DEAL_PACKED_SIZE  204
// Cap single-frame response below Wine's ~64KB named pipe write buffer limit
// (~280 deals @ 204 B/deal). status -2 signals the client to bisect the time
// range into smaller chunks.
#define DEAL_LIST_CAPACITY   280

// Order records are 244 bytes packed; keep a single frame under the ~64KB
// pipe write buffer (~250 orders @ 244 B/order). Large result sets are
// paginated via item_offset/max_items instead of being rejected outright.
#define HISTORY_ORDER_LIST_CAPACITY  250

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
    if (max_items <= 0) max_items = DEAL_LIST_CAPACITY;
    if (max_items > DEAL_LIST_CAPACITY) max_items = DEAL_LIST_CAPACITY;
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

    // For unfiltered range queries, signal the client to bisect the time range when
    // a single frame would exceed the pipe buffer. Filtered lookups (ticket/position)
    // must NOT be rejected here — they proceed below and return only matching deals.
    if (!by_filter && total > DEAL_LIST_CAPACITY) {
        uchar e[1];
        SendResponse(h, -2, e, 0);
        return;
    }

    // Filter first: ticket/position/magic/symbol lookups must succeed on accounts
    // with more than DEAL_LIST_CAPACITY historical deals. Only after filtering do we
    // apply the single-frame capacity cap (status -2 tells the client to bisect the
    // time range into smaller chunks for unfiltered range queries).
    int data_offset = 0;
    int count = 0;
    int total_matching = 0;

    // Compute UTC offset once (constant within a single batch).
    long offset_ms = 0;
    if (InpConvertToUTC) {
        offset_ms = GetServerUtcOffset((datetime)from_utc) * 1000;
    }

    // Pre-size a generous upper bound buffer; we trim to data_offset before sending.
    // This avoids O(n^2) ArrayResize copying from per-field Pack* calls.
    uchar data[];
    ArrayResize(data, total * DEAL_PACKED_SIZE);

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
            deal_time -= offset_ms / 1000;
            deal_time_msc -= offset_ms;
        }

        long deal_type = HistoryDealGetInteger(ticket, DEAL_TYPE);
        long deal_entry = HistoryDealGetInteger(ticket, DEAL_ENTRY);
        long deal_reason = HistoryDealGetInteger(ticket, DEAL_REASON);

        // Pack U64 ticket (8 bytes, little-endian)
        data[data_offset]     = (uchar)( ticket        & 0xFF);
        data[data_offset + 1] = (uchar)((ticket >> 8)  & 0xFF);
        data[data_offset + 2] = (uchar)((ticket >> 16) & 0xFF);
        data[data_offset + 3] = (uchar)((ticket >> 24) & 0xFF);
        data[data_offset + 4] = (uchar)((ticket >> 32) & 0xFF);
        data[data_offset + 5] = (uchar)((ticket >> 40) & 0xFF);
        data[data_offset + 6] = (uchar)((ticket >> 48) & 0xFF);
        data[data_offset + 7] = (uchar)((ticket >> 56) & 0xFF);
        data_offset += 8;

        // Pack U64 order
        ulong order = (ulong)HistoryDealGetInteger(ticket, DEAL_ORDER);
        data[data_offset]     = (uchar)( order        & 0xFF);
        data[data_offset + 1] = (uchar)((order >> 8)  & 0xFF);
        data[data_offset + 2] = (uchar)((order >> 16) & 0xFF);
        data[data_offset + 3] = (uchar)((order >> 24) & 0xFF);
        data[data_offset + 4] = (uchar)((order >> 32) & 0xFF);
        data[data_offset + 5] = (uchar)((order >> 40) & 0xFF);
        data[data_offset + 6] = (uchar)((order >> 48) & 0xFF);
        data[data_offset + 7] = (uchar)((order >> 56) & 0xFF);
        data_offset += 8;

        // Pack U64 position_id
        ulong position_id = (ulong)HistoryDealGetInteger(ticket, DEAL_POSITION_ID);
        data[data_offset]     = (uchar)( position_id        & 0xFF);
        data[data_offset + 1] = (uchar)((position_id >> 8)  & 0xFF);
        data[data_offset + 2] = (uchar)((position_id >> 16) & 0xFF);
        data[data_offset + 3] = (uchar)((position_id >> 24) & 0xFF);
        data[data_offset + 4] = (uchar)((position_id >> 32) & 0xFF);
        data[data_offset + 5] = (uchar)((position_id >> 40) & 0xFF);
        data[data_offset + 6] = (uchar)((position_id >> 48) & 0xFF);
        data[data_offset + 7] = (uchar)((position_id >> 56) & 0xFF);
        data_offset += 8;

        // Pack I64 deal_time
        long v = deal_time;
        data[data_offset]     = (uchar)( v        & 0xFF);
        data[data_offset + 1] = (uchar)((v >> 8)  & 0xFF);
        data[data_offset + 2] = (uchar)((v >> 16) & 0xFF);
        data[data_offset + 3] = (uchar)((v >> 24) & 0xFF);
        data[data_offset + 4] = (uchar)((v >> 32) & 0xFF);
        data[data_offset + 5] = (uchar)((v >> 40) & 0xFF);
        data[data_offset + 6] = (uchar)((v >> 48) & 0xFF);
        data[data_offset + 7] = (uchar)((v >> 56) & 0xFF);
        data_offset += 8;

        // Pack I64 deal_time_msc
        v = deal_time_msc;
        data[data_offset]     = (uchar)( v        & 0xFF);
        data[data_offset + 1] = (uchar)((v >> 8)  & 0xFF);
        data[data_offset + 2] = (uchar)((v >> 16) & 0xFF);
        data[data_offset + 3] = (uchar)((v >> 24) & 0xFF);
        data[data_offset + 4] = (uchar)((v >> 32) & 0xFF);
        data[data_offset + 5] = (uchar)((v >> 40) & 0xFF);
        data[data_offset + 6] = (uchar)((v >> 48) & 0xFF);
        data[data_offset + 7] = (uchar)((v >> 56) & 0xFF);
        data_offset += 8;

        // Pack I32 deal_type
        int iv = (int)deal_type;
        data[data_offset]   = (uchar)( iv       & 0xFF);
        data[data_offset+1] = (uchar)((iv >> 8)  & 0xFF);
        data[data_offset+2] = (uchar)((iv >> 16) & 0xFF);
        data[data_offset+3] = (uchar)((iv >> 24) & 0xFF);
        data_offset += 4;

        // Pack I32 deal_entry
        iv = (int)deal_entry;
        data[data_offset]   = (uchar)( iv       & 0xFF);
        data[data_offset+1] = (uchar)((iv >> 8)  & 0xFF);
        data[data_offset+2] = (uchar)((iv >> 16) & 0xFF);
        data[data_offset+3] = (uchar)((iv >> 24) & 0xFF);
        data_offset += 4;

        // Pack U64 magic
        data[data_offset]     = (uchar)( deal_magic        & 0xFF);
        data[data_offset + 1] = (uchar)((deal_magic >> 8)  & 0xFF);
        data[data_offset + 2] = (uchar)((deal_magic >> 16) & 0xFF);
        data[data_offset + 3] = (uchar)((deal_magic >> 24) & 0xFF);
        data[data_offset + 4] = (uchar)((deal_magic >> 32) & 0xFF);
        data[data_offset + 5] = (uchar)((deal_magic >> 40) & 0xFF);
        data[data_offset + 6] = (uchar)((deal_magic >> 48) & 0xFF);
        data[data_offset + 7] = (uchar)((deal_magic >> 56) & 0xFF);
        data_offset += 8;

        // Pack F64 volume
        DoubleBytes db; db.v = HistoryDealGetDouble(ticket, DEAL_VOLUME);
        uchar tmp[8];
        StructToCharArray(db, tmp);
        ArrayCopy(data, tmp, data_offset, 0, 8);
        data_offset += 8;

        // Pack F64 price
        db.v = HistoryDealGetDouble(ticket, DEAL_PRICE);
        StructToCharArray(db, tmp);
        ArrayCopy(data, tmp, data_offset, 0, 8);
        data_offset += 8;

        // Pack F64 commission
        db.v = HistoryDealGetDouble(ticket, DEAL_COMMISSION);
        StructToCharArray(db, tmp);
        ArrayCopy(data, tmp, data_offset, 0, 8);
        data_offset += 8;

        // Pack F64 swap
        db.v = HistoryDealGetDouble(ticket, DEAL_SWAP);
        StructToCharArray(db, tmp);
        ArrayCopy(data, tmp, data_offset, 0, 8);
        data_offset += 8;

        // Pack F64 profit
        db.v = HistoryDealGetDouble(ticket, DEAL_PROFIT);
        StructToCharArray(db, tmp);
        ArrayCopy(data, tmp, data_offset, 0, 8);
        data_offset += 8;

        // Pack F64 fee
        db.v = HistoryDealGetDouble(ticket, DEAL_FEE);
        StructToCharArray(db, tmp);
        ArrayCopy(data, tmp, data_offset, 0, 8);
        data_offset += 8;

        // Pack I32 deal_reason
        iv = (int)deal_reason;
        data[data_offset]   = (uchar)( iv       & 0xFF);
        data[data_offset+1] = (uchar)((iv >> 8)  & 0xFF);
        data[data_offset+2] = (uchar)((iv >> 16) & 0xFF);
        data[data_offset+3] = (uchar)((iv >> 24) & 0xFF);
        data_offset += 4;

        // Pack fixed 32-byte strings (symbol, comment, external_id)
        int str_offset = data_offset;
        ArrayFill(data, str_offset, 96, 0);
        StringToCharArray(sym, data, str_offset, 31);
        string comment = HistoryDealGetString(ticket, DEAL_COMMENT);
        StringToCharArray(comment, data, str_offset + 32, 31);
        string external_id = HistoryDealGetString(ticket, DEAL_EXTERNAL_ID);
        StringToCharArray(external_id, data, str_offset + 64, 31);
        data_offset += 96;

        count++;
    }

    // Trim any pre-allocated but unused tail, then send exactly the packed bytes.
    ArrayResize(data, data_offset);
    SendResponse(h, total_matching, data, (uint)data_offset);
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
    int item_offset = 0, max_items = 0;
    if (!SafeUnpackI64(payload, off, len, from_utc) ||
        !SafeUnpackI64(payload, off, len, to_utc) ||
        !SafeUnpackU64(payload, off, len, ticket_filter) ||
        !SafeUnpackU64(payload, off, len, position_filter) ||
        !SafeUnpackI32(payload, off, len, item_offset) ||
        !SafeUnpackI32(payload, off, len, max_items) ||
        to_utc < from_utc) {
        SendError(h);
        return;
    }
    if (max_items <= 0) max_items = HISTORY_ORDER_LIST_CAPACITY;
    if (max_items > HISTORY_ORDER_LIST_CAPACITY) max_items = HISTORY_ORDER_LIST_CAPACITY;
    if (item_offset < 0) { SendError(h); return; }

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

        int match_index = total_matching;
        total_matching++;
        if (match_index < item_offset) continue;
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
