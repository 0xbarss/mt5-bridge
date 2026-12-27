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

//---- Incremental client_order_id history index (avoids 25h HistorySelect on every new order)
#define CID_INDEX_CAP 4096
#define CID_INDEX_MAX_LOAD 2048

struct CidIndexEntry {
    string cid;
    ulong  ticket;
    bool   used;
};

CidIndexEntry g_cid_index[CID_INDEX_CAP];
int      g_cid_index_count = 0;
datetime g_cid_watermark   = 0;
bool     g_cid_index_valid = false;

uint CidHash(const string s) {
    uint h = 2166136261;
    int len = StringLen(s);
    for (int i = 0; i < len; i++) {
        h ^= (uint)StringGetCharacter(s, i);
        h *= 16777619;
    }
    return h;
}

bool CidIndexPut(const string cid, const ulong ticket) {
    if (StringLen(cid) == 0 || ticket == 0) return true;
    uint mask = (uint)(CID_INDEX_CAP - 1);
    uint idx = CidHash(cid) & mask;
    for (int probe = 0; probe < CID_INDEX_CAP; probe++) {
        uint slot = (idx + (uint)probe) & mask;
        if (!g_cid_index[slot].used) {
            if (g_cid_index_count >= CID_INDEX_MAX_LOAD) return false;
            g_cid_index[slot].cid    = cid;
            g_cid_index[slot].ticket = ticket;
            g_cid_index[slot].used   = true;
            g_cid_index_count++;
            return true;
        }
        if (g_cid_index[slot].cid == cid) {
            // Keep the latest ticket for this cid (ignores already-indexed tickets).
            if (ticket > g_cid_index[slot].ticket) {
                g_cid_index[slot].ticket = ticket;
            }
            return true;
        }
    }
    return false;
}

ulong CidIndexGet(const string cid) {
    if (StringLen(cid) == 0) return 0;
    uint mask = (uint)(CID_INDEX_CAP - 1);
    uint idx = CidHash(cid) & mask;
    for (int probe = 0; probe < CID_INDEX_CAP; probe++) {
        uint slot = (idx + (uint)probe) & mask;
        if (!g_cid_index[slot].used) return 0;
        if (g_cid_index[slot].cid == cid) return g_cid_index[slot].ticket;
    }
    return 0;
}

void RefreshCidIndex() {
    if (!g_cid_index_valid) return;
    datetime now = TimeCurrent();
    datetime to = now + 60;
    datetime from = (g_cid_watermark > 3600) ? (g_cid_watermark - 3600) : 0;
    if (!HistorySelect(from, to)) {
        g_cid_index_valid = false;
        return;
    }
    int total = HistoryOrdersTotal();
    for (int i = 0; i < total; i++) {
        ulong t = HistoryOrderGetTicket(i);
        if (t == 0) continue;
        string cid = ExtractClientOrderId(HistoryOrderGetString(t, ORDER_COMMENT));
        if (StringLen(cid) > 0) {
            if (!CidIndexPut(cid, t)) {
                g_cid_index_valid = false;
                return;
            }
        }
    }
    g_cid_watermark = now;
}

void InitCidIndex() {
    for (int i = 0; i < CID_INDEX_CAP; i++) {
        g_cid_index[i].used   = false;
        g_cid_index[i].ticket = 0;
    }
    g_cid_index_count = 0;
    datetime now = TimeCurrent();
    g_cid_watermark   = (now > 86400) ? (now - 86400) : 0;
    g_cid_index_valid = true;
    RefreshCidIndex();
}

// Snap an incoming stop-loss or take-profit to the same tick-aligned value
// that order submission stores on the broker order. Buy-side stops round
// protectively down for SL and up for TP; sell-side stops reverse that.
double SnapHistoricalStopValue(const double value, const double tick_size, const int digits,
                               const int req_otype, const bool is_sl) {
    const bool buy_side = IsBuySideOrder((ENUM_ORDER_TYPE)req_otype);
    SnapDirection direction;
    if (is_sl)
        direction = buy_side ? SNAP_DOWN : SNAP_UP;
    else
        direction = buy_side ? SNAP_UP : SNAP_DOWN;
    return SnapToTick(value, tick_size, digits, direction);
}

// Compare broker-stored SL/TP against incoming raw values after the same tick
// snapping applied before submission. The request fingerprint keeps raw values.
bool HistoricalStopsMatch(const double hist_sl, const double hist_tp,
                          const double req_sl, const double req_tp,
                          const double tick_size, const int digits,
                          const int req_otype) {
    const double snapped_sl = SnapHistoricalStopValue(req_sl, tick_size, digits, req_otype, true);
    if (MathAbs(hist_sl - snapped_sl) > 1e-8) return false;
    const double snapped_tp = SnapHistoricalStopValue(req_tp, tick_size, digits, req_otype, false);
    if (MathAbs(hist_tp - snapped_tp) > 1e-8) return false;
    return true;
}

void GetHistoricalStopGrid(const string sym, double &tick_size, int &digits) {
    double point = SymbolInfoDouble(sym, SYMBOL_POINT);
    tick_size = SymbolInfoDouble(sym, SYMBOL_TRADE_TICK_SIZE);
    if (tick_size <= 0.0) tick_size = point;
    digits = (int)SymbolInfoInteger(sym, SYMBOL_DIGITS);
}

bool MatchHistoricalTicket(const ulong ticket, const string cid, const string req_symbol, int req_otype,
                           double req_volume, double req_sl, double req_tp,
                           uint &retcode, ulong &deal, ulong &order,
                           ulong &position, double &vol, double &price) {
    if (ticket == 0) return false;

    string cmt = HistoryOrderGetString(ticket, ORDER_COMMENT);
    if (ExtractClientOrderId(cmt) != cid) return false;
    if (HistoryOrderGetString(ticket, ORDER_SYMBOL) != req_symbol) return false;
    if ((int)HistoryOrderGetInteger(ticket, ORDER_TYPE) != req_otype) return false;

    double requested = HistoryOrderGetDouble(ticket, ORDER_VOLUME_INITIAL);
    if (MathAbs(requested - req_volume) > 1e-9) return false;
    double tick_size = 0.0;
    int digits = 0;
    GetHistoricalStopGrid(req_symbol, tick_size, digits);
    double hist_sl = HistoryOrderGetDouble(ticket, ORDER_SL);
    double hist_tp = HistoryOrderGetDouble(ticket, ORDER_TP);
    if (!HistoricalStopsMatch(hist_sl, hist_tp, req_sl, req_tp, tick_size, digits, req_otype))
        return false;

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
    if (state != ORDER_STATE_FILLED && state != ORDER_STATE_PARTIAL) return false;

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
    if (filled <= 0.0 || last_deal == 0) return false;

    retcode = TRADE_RETCODE_DONE;
    deal = last_deal;
    order = ticket;
    position = (pos_id > 0) ? pos_id : ticket;
    vol = filled;
    price = notional / filled;
    return true;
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

    // 1. Check active pending orders (still in OrdersTotal, not yet in history).
    int active_total = OrdersTotal();
    for (int i = active_total - 1; i >= 0; i--) {
        ulong ticket = OrderGetTicket(i);
        if (ticket == 0) continue;
        if (ExtractClientOrderId(OrderGetString(ORDER_COMMENT)) != cid) continue;
        if (OrderGetString(ORDER_SYMBOL) != req_symbol) continue;
        if ((int)OrderGetInteger(ORDER_TYPE) != req_otype) continue;
        if (MathAbs(OrderGetDouble(ORDER_VOLUME_INITIAL) - req_volume) > 1e-9) continue;
        double tick_size = 0.0;
        int digits = 0;
        GetHistoricalStopGrid(req_symbol, tick_size, digits);
        if (!HistoricalStopsMatch(OrderGetDouble(ORDER_SL), OrderGetDouble(ORDER_TP),
                                  req_sl, req_tp, tick_size, digits, req_otype)) continue;

        retcode = TRADE_RETCODE_PLACED;
        deal = 0;
        order = ticket;
        position = ticket;
        vol = 0.0;
        price = 0.0;
        return true;
    }

    // 2. Fast incremental history index lookup.
    datetime to = TimeCurrent() + 60;
    datetime from = to - 86400 - 3600;
    if (g_cid_index_valid) {
        RefreshCidIndex();
        if (g_cid_index_valid) {
            ulong indexed_ticket = CidIndexGet(cid);
            if (indexed_ticket == 0) {
                return false;
            }
            if (HistorySelect(from, to) &&
                MatchHistoricalTicket(indexed_ticket, cid, req_symbol, req_otype, req_volume,
                                      req_sl, req_tp, retcode, deal, order, position, vol, price)) {
                return true;
            }
        }
    }

    // 3. Fallback full scan when the incremental index is invalid or a hit changed state.
    if (!HistorySelect(from, to)) return false;

    int total = HistoryOrdersTotal();
    for (int i = total - 1; i >= 0; i--) {
        ulong ticket = HistoryOrderGetTicket(i);
        if (MatchHistoricalTicket(ticket, cid, req_symbol, req_otype, req_volume,
                                  req_sl, req_tp, retcode, deal, order, position, vol, price)) {
            return true;
        }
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
