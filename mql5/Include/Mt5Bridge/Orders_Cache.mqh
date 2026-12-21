//+------------------------------------------------------------------+
//| Orders_Cache.mqh                                                 |
//| MT5 Bridge — order cache structures.                             |
//+------------------------------------------------------------------+

struct BridgeTradeResult {
    uint   retcode;
    ulong  deal;
    ulong  order;
    ulong  position;
    double volume;
    double price;
};

//---- Order idempotency cache (stores recent executions to prevent duplicate fills on retry)
struct OrderExecutionRecord {
    string client_order_id;   // 13-char wire token (see ExtractClientOrderId), NOT the raw client ID
    string symbol;            // request fingerprint: a replay is only valid for the SAME request
    int    otype;
    double req_volume;
    string fingerprint;       // canonical request fingerprint covering all execution-relevant fields
    uint   retcode;
    ulong  deal;
    ulong  order;
    ulong  position;
    double volume;
    double price;
    datetime timestamp;
};

#define ORDER_CACHE_CAPACITY 512
OrderExecutionRecord g_order_cache[ORDER_CACHE_CAPACITY];
int g_order_cache_count = 0;
int g_order_cache_head  = 0;

string BuildOrderFingerprint(
    const string sym,
    int otype,
    double volume,
    double price,
    double sl,
    double tp,
    double stop_limit,
    const string comment,
    uint deviation,
    long expiration,
    ulong magic,
    uchar filling_wire,
    uchar type_time_wire,
    ulong position,
    ulong position_by,
    uchar trade_action_wire
) {
    string sym_upper = sym;
    StringToUpper(sym_upper);
    uint eff_dev = (deviation == 0) ? 10 : deviation;
    return "v1|symbol=" + sym_upper +
           "|type=" + IntegerToString(otype) +
           "|volume=" + DoubleToString(volume, 8) +
           "|price=" + DoubleToString(price, 8) +
           "|sl=" + DoubleToString(sl, 8) +
           "|tp=" + DoubleToString(tp, 8) +
           "|stop_limit=" + DoubleToString(stop_limit, 8) +
           "|comment=" + comment +
           "|deviation=" + IntegerToString((long)eff_dev) +
           "|expiration=" + IntegerToString(expiration) +
           "|magic=" + IntegerToString((long)magic) +
           "|filling=" + IntegerToString((long)filling_wire) +
           "|time=" + IntegerToString((long)type_time_wire) +
           "|position=" + IntegerToString((long)position) +
           "|position_by=" + IntegerToString((long)position_by) +
           "|trade_action=" + IntegerToString((long)trade_action_wire);
}

void CacheOrderExecution(const string cid, const string req_symbol, int req_otype, double req_volume,
                         const string fingerprint,
                         uint retcode, ulong deal, ulong order, ulong pos, double vol, double price) {
    if (StringLen(cid) == 0) return;
    g_order_cache[g_order_cache_head].client_order_id = cid;
    g_order_cache[g_order_cache_head].symbol          = req_symbol;
    g_order_cache[g_order_cache_head].otype           = req_otype;
    g_order_cache[g_order_cache_head].req_volume      = req_volume;
    g_order_cache[g_order_cache_head].fingerprint     = fingerprint;
    g_order_cache[g_order_cache_head].retcode         = retcode;
    g_order_cache[g_order_cache_head].deal            = deal;
    g_order_cache[g_order_cache_head].order           = order;
    g_order_cache[g_order_cache_head].position        = pos;
    g_order_cache[g_order_cache_head].volume          = vol;
    g_order_cache[g_order_cache_head].price           = price;
    g_order_cache[g_order_cache_head].timestamp       = TimeCurrent();
    g_order_cache_head = (g_order_cache_head + 1) % ORDER_CACHE_CAPACITY;
    if (g_order_cache_count < ORDER_CACHE_CAPACITY) g_order_cache_count++;
}

// Returns the ring-buffer index of a live (within 24 h) cached execution for this token, or -1.
int FindCachedOrderIndex(const string cid) {
    if (StringLen(cid) == 0) return -1;
    datetime cutoff = TimeCurrent() - 86400; // 24-hour cache TTL
    for (int i = 0; i < g_order_cache_count; i++) {
        if (g_order_cache[i].client_order_id == cid && g_order_cache[i].timestamp >= cutoff) {
            return i;
        }
    }
    return -1;
}

// Recover an execution from terminal history when the in-memory cache was lost
// (for example, the terminal restarted between the send and the client's retry).
// The cid token is part of the order comment, which persists in account history,
// so it still identifies the original execution after a restart.
bool FindHistoricalExecution(const string cid, const string req_symbol, int req_otype,
                             double req_volume, double req_sl, double req_tp,
                             uint &retcode, ulong &deal, ulong &order,
                             ulong &position, double &vol, double &price) {
    if (StringLen(cid) == 0 || StringLen(req_symbol) == 0) return false;

    datetime to = TimeCurrent() + 60;
    datetime from = to - 86400 - 3600;
    if (!HistorySelect(from, to)) return false;

    int total = HistoryOrdersTotal();
    for (int i = total - 1; i >= 0; i--) {
        ulong ticket = HistoryOrderGetTicket(i);
        if (ticket == 0) continue;

        string cmt = HistoryOrderGetString(ticket, ORDER_COMMENT);
        if (ExtractClientOrderId(cmt) != cid) continue;
        if (HistoryOrderGetString(ticket, ORDER_SYMBOL) != req_symbol) continue;
        if ((int)HistoryOrderGetInteger(ticket, ORDER_TYPE) != req_otype) continue;

        double requested = HistoryOrderGetDouble(ticket, ORDER_VOLUME_INITIAL);
        if (MathAbs(requested - req_volume) > 1e-9) continue;
        double hist_sl = HistoryOrderGetDouble(ticket, ORDER_SL);
        if (MathAbs(hist_sl - req_sl) > 1e-8) continue;
        double hist_tp = HistoryOrderGetDouble(ticket, ORDER_TP);
        if (MathAbs(hist_tp - req_tp) > 1e-8) continue;

        int state = (int)HistoryOrderGetInteger(ticket, ORDER_STATE);
        if (state == ORDER_STATE_PLACED) {
            // The original pending order is still live. Returning its ticket is
            // safer than placing a second order with the same idempotency key.
            retcode = TRADE_RETCODE_PLACED;
            deal = 0;
            order = ticket;
            position = ticket;
            vol = 0.0;
            price = 0.0;
            return true;
        }
        if (state != ORDER_STATE_FILLED && state != ORDER_STATE_PARTIAL) continue;

        double filled = 0.0;
        double notional = 0.0;
        ulong last_deal = 0;
        ulong pos_id = 0;
        int deals = HistoryDealsTotal();
        for (int j = 0; j < deals; j++) {
            ulong dticket = HistoryDealGetTicket(j);
            if (dticket == 0) continue;
            if ((ulong)HistoryDealGetInteger(dticket, DEAL_ORDER) != ticket) continue;

            double dv = HistoryDealGetDouble(dticket, DEAL_VOLUME);
            if (dv <= 0.0) continue;
            filled += dv;
            notional += dv * HistoryDealGetDouble(dticket, DEAL_PRICE);
            last_deal = dticket;

            ulong pid = (ulong)HistoryDealGetInteger(dticket, DEAL_POSITION_ID);
            if (pid > 0) pos_id = pid;
        }
        if (filled <= 0.0 || last_deal == 0) continue;

        retcode = TRADE_RETCODE_DONE;
        deal = last_deal;
        order = ticket;
        position = (pos_id > 0) ? pos_id : ticket;
        vol = filled;
        price = notional / filled;
        return true;
    }
    return false;
}

// Crockford base32 alphabet used by the Rust client's wire_id(): 0-9 and A-Z without I, L, O, U.
bool IsWireTokenChar(const ushort c) {
    if (c >= '0' && c <= '9') return true;
    if (c < 'A' || c > 'Z') return false;
    return (c != 'I' && c != 'L' && c != 'O' && c != 'U');
}

// Extract the idempotency key from an order comment.
//
// Returns the 13-character wire token ONLY for a well-formed identity prefix
//     cid:<13 Crockford-base32 chars>            or
//     cid:<13 Crockford-base32 chars>:<free text>
// and "" for everything else. In particular a plain free-text comment (e.g. "scalp") is NEVER an
// idempotency key: earlier versions returned the whole comment, so two unrelated orders sharing a
// comment were treated as duplicates and the second silently received the first one's execution.
// The token is a hash of the FULL client_order_id computed by the client, so distinct IDs that
// merely share a long prefix can no longer collide (the old scheme truncated the raw ID).
string ExtractClientOrderId(const string cmt) {
    if (StringFind(cmt, "cid:") != 0) return "";
    int n = StringLen(cmt);
    if (n < 4 + WIRE_ID_LEN) return "";
    for (int i = 4; i < 4 + WIRE_ID_LEN; i++) {
        if (!IsWireTokenChar(StringGetCharacter(cmt, i))) return "";
    }
    if (n > 4 + WIRE_ID_LEN && StringGetCharacter(cmt, 4 + WIRE_ID_LEN) != ':') return "";
    return StringSubstr(cmt, 4, WIRE_ID_LEN);
}
