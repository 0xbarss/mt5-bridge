//+------------------------------------------------------------------+
//| Orders_Inflight.mqh                                              |
//| MT5 Bridge — bounded async in-flight reservation table.          |
//+------------------------------------------------------------------+

#define ORDER_INFLIGHT_CAPACITY 128
#define INFLIGHT_RESERVE_FULL      -1
#define INFLIGHT_RESERVE_DUPLICATE -2

struct OrderInFlightEntry {
    bool     used;          // Reservation is active
    ulong    request_id;    // Terminal/broker request id (res.request_id)
    uint     pipe_req_id;   // Pipe request id that submitted the order
    ulong    order_ticket;  // MT5 order ticket once correlated; 0 until known
    string   cid;           // client order id wire token (empty if none)
    string   symbol;
    int      otype;
    double   volume;
    string   fingerprint;
    datetime send_time;
};

OrderInFlightEntry g_order_inflight[ORDER_INFLIGHT_CAPACITY];

void InflightClearSlot(const int slot) {
    if (slot < 0 || slot >= ORDER_INFLIGHT_CAPACITY) return;
    g_order_inflight[slot].used = false;
    g_order_inflight[slot].request_id = 0;
    g_order_inflight[slot].pipe_req_id = 0;
    g_order_inflight[slot].order_ticket = 0;
    g_order_inflight[slot].cid = "";
    g_order_inflight[slot].symbol = "";
    g_order_inflight[slot].otype = 0;
    g_order_inflight[slot].volume = 0.0;
    g_order_inflight[slot].fingerprint = "";
    g_order_inflight[slot].send_time = 0;
}

void InflightResetAll() {
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        InflightClearSlot(i);
    }
}

int InflightFindFreeSlot() {
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (!g_order_inflight[i].used) return i;
    }
    return -1;
}

int InflightFindByCid(const string cid) {
    if (StringLen(cid) == 0) return -1;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (g_order_inflight[i].used && g_order_inflight[i].cid == cid) return i;
    }
    return -1;
}

bool InflightIsCidBusy(const string cid) {
    return InflightFindByCid(cid) >= 0;
}

int InflightFindByRequestId(const ulong request_id) {
    if (request_id == 0) return -1;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (g_order_inflight[i].used && g_order_inflight[i].request_id == request_id) return i;
    }
    return -1;
}

int InflightFindByPipeRequestId(const uint pipe_req_id) {
    if (pipe_req_id == 0) return -1;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (g_order_inflight[i].used && g_order_inflight[i].pipe_req_id == pipe_req_id) return i;
    }
    return -1;
}

int InflightFindByOrderTicket(const ulong order_ticket) {
    if (order_ticket == 0) return -1;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (g_order_inflight[i].used && g_order_inflight[i].order_ticket == order_ticket) return i;
    }
    return -1;
}

// Atomically checks client_order_id uniqueness and capacity, then reserves a slot.
// Returns slot >= 0 on success, INFLIGHT_RESERVE_DUPLICATE or INFLIGHT_RESERVE_FULL otherwise.
int InflightReserve(const string cid, const string symbol, int otype, double volume,
                    const string fingerprint, uint pipe_req_id) {
    if (StringLen(cid) > 0 && InflightIsCidBusy(cid)) return INFLIGHT_RESERVE_DUPLICATE;
    int slot = InflightFindFreeSlot();
    if (slot < 0) return INFLIGHT_RESERVE_FULL;
    g_order_inflight[slot].used = true;
    g_order_inflight[slot].request_id = 0;
    g_order_inflight[slot].pipe_req_id = pipe_req_id;
    g_order_inflight[slot].order_ticket = 0;
    g_order_inflight[slot].cid = cid;
    g_order_inflight[slot].symbol = symbol;
    g_order_inflight[slot].otype = otype;
    g_order_inflight[slot].volume = volume;
    g_order_inflight[slot].fingerprint = fingerprint;
    g_order_inflight[slot].send_time = TimeCurrent();
    return slot;
}

bool InflightBindRequest(const int slot, const ulong request_id, const ulong order_ticket) {
    if (slot < 0 || slot >= ORDER_INFLIGHT_CAPACITY) return false;
    if (!g_order_inflight[slot].used) return false;
    if (request_id > 0) g_order_inflight[slot].request_id = request_id;
    if (order_ticket > 0) g_order_inflight[slot].order_ticket = order_ticket;
    return true;
}

int InflightCorrelateRequest(const ulong request_id, const ulong order_ticket, const string cid) {
    int slot = InflightFindByRequestId(request_id);
    if (slot < 0 && StringLen(cid) > 0) {
        slot = InflightFindByCid(cid);
        // A client_order_id fallback must not let a different terminal request
        // overwrite an already bound reservation.
        if (slot >= 0 && request_id > 0 &&
            g_order_inflight[slot].request_id > 0 &&
            g_order_inflight[slot].request_id != request_id) {
            return -1;
        }
    }
    if (slot < 0) return -1;
    InflightBindRequest(slot, request_id, order_ticket);
    return slot;
}

bool InflightRemoveByRequestId(const ulong request_id) {
    int slot = InflightFindByRequestId(request_id);
    if (slot < 0) return false;
    InflightClearSlot(slot);
    return true;
}

bool InflightRemoveByOrderTicket(const ulong order_ticket) {
    int slot = InflightFindByOrderTicket(order_ticket);
    if (slot < 0) return false;
    InflightClearSlot(slot);
    return true;
}

bool InflightIsAcceptedRetcode(const uint retcode) {
    return (retcode == TRADE_RETCODE_DONE ||
            retcode == TRADE_RETCODE_PLACED ||
            retcode == TRADE_RETCODE_DONE_PARTIAL);
}

bool InflightIsDefinitiveRejectionRetcode(const uint retcode) {
    if (retcode == 0 || InflightIsAcceptedRetcode(retcode)) return false;
    if (retcode == TRADE_RETCODE_TIMEOUT || retcode == TRADE_RETCODE_CONNECTION) return false;
    return true;
}

int InflightCount() {
    int count = 0;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (g_order_inflight[i].used) count++;
    }
    return count;
}
