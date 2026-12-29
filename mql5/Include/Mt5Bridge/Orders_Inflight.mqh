//+------------------------------------------------------------------+
//| Orders_Inflight.mqh                                              |
//| MT5 Bridge — bounded async in-flight reservation table.          |
//+------------------------------------------------------------------+

#define ORDER_INFLIGHT_CAPACITY 128
#define INFLIGHT_RESERVE_FULL      -1
#define INFLIGHT_RESERVE_DUPLICATE -2

enum OrderInflightState {
    INFLIGHT_STATE_RESERVED  = 0,
    INFLIGHT_STATE_SUBMITTED = 1,
    INFLIGHT_STATE_PENDING   = 2,
    INFLIGHT_STATE_PARTIAL   = 3
};

struct OrderInFlightEntry {
    bool     used;          // Reservation is active
    int      state;         // OrderInflightState
    double   filled_volume; // Accumulated deal volume for this order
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
    g_order_inflight[slot].state = INFLIGHT_STATE_RESERVED;
    g_order_inflight[slot].filled_volume = 0.0;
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

// Releases an active reservation exactly once. Duplicate terminal events find no
// active slot and return false, so they cannot clear a reused slot.
bool InflightReleaseSlot(const int slot) {
    if (slot < 0 || slot >= ORDER_INFLIGHT_CAPACITY) return false;
    if (!g_order_inflight[slot].used) return false;
    InflightClearSlot(slot);
    return true;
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

int InflightStateOf(const int slot) {
    if (slot < 0 || slot >= ORDER_INFLIGHT_CAPACITY) return -1;
    if (!g_order_inflight[slot].used) return -1;
    return g_order_inflight[slot].state;
}

bool InflightCanTransitionState(const int from_state, const int to_state) {
    if (from_state == to_state) return true;
    if (from_state == INFLIGHT_STATE_RESERVED) {
        return (to_state == INFLIGHT_STATE_SUBMITTED ||
                to_state == INFLIGHT_STATE_PENDING ||
                to_state == INFLIGHT_STATE_PARTIAL);
    }
    if (from_state == INFLIGHT_STATE_SUBMITTED) {
        return (to_state == INFLIGHT_STATE_PENDING ||
                to_state == INFLIGHT_STATE_PARTIAL);
    }
    if (from_state == INFLIGHT_STATE_PENDING) {
        return (to_state == INFLIGHT_STATE_PARTIAL);
    }
    return false;
}

bool InflightSetState(const int slot, const int new_state) {
    if (slot < 0 || slot >= ORDER_INFLIGHT_CAPACITY) return false;
    if (!g_order_inflight[slot].used) return false;
    if (!InflightCanTransitionState(g_order_inflight[slot].state, new_state)) return false;
    g_order_inflight[slot].state = new_state;
    return true;
}

bool InflightMarkPending(const int slot) {
    if (slot < 0 || slot >= ORDER_INFLIGHT_CAPACITY) return false;
    if (!g_order_inflight[slot].used) return false;
    if (g_order_inflight[slot].state == INFLIGHT_STATE_PARTIAL) return true;
    return InflightSetState(slot, INFLIGHT_STATE_PENDING);
}

// Atomically checks client_order_id uniqueness and capacity, then reserves a slot.
// Returns slot >= 0 on success, INFLIGHT_RESERVE_DUPLICATE or INFLIGHT_RESERVE_FULL otherwise.
int InflightReserve(const string cid, const string symbol, int otype, double volume,
                    const string fingerprint, uint pipe_req_id) {
    if (StringLen(cid) > 0 && InflightIsCidBusy(cid)) return INFLIGHT_RESERVE_DUPLICATE;
    int slot = InflightFindFreeSlot();
    if (slot < 0) return INFLIGHT_RESERVE_FULL;
    g_order_inflight[slot].used = true;
    g_order_inflight[slot].state = INFLIGHT_STATE_RESERVED;
    g_order_inflight[slot].filled_volume = 0.0;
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
    if (g_order_inflight[slot].state == INFLIGHT_STATE_RESERVED) {
        InflightSetState(slot, INFLIGHT_STATE_SUBMITTED);
    }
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

int InflightCorrelateOrder(const ulong order_ticket, const string cid) {
    int slot = InflightFindByOrderTicket(order_ticket);
    if (slot >= 0) return slot;
    if (StringLen(cid) == 0) return -1;
    slot = InflightFindByCid(cid);
    if (slot < 0) return -1;
    if (order_ticket > 0 &&
        g_order_inflight[slot].order_ticket > 0 &&
        g_order_inflight[slot].order_ticket != order_ticket) {
        return -1;
    }
    if (order_ticket > 0) g_order_inflight[slot].order_ticket = order_ticket;
    return slot;
}

bool InflightIsTerminalOrderState(const long order_state) {
    if (order_state == ORDER_STATE_FILLED) return true;
    if (order_state == ORDER_STATE_CANCELED) return true;
    if (order_state == ORDER_STATE_REJECTED) return true;
    if (order_state == ORDER_STATE_EXPIRED) return true;
    return false;
}

// Applies a broker order state. Returns true only when the state confirms terminal
// completion, cancellation, rejection, or expiry and the slot was released.
bool InflightApplyOrderState(const int slot, const long order_state) {
    if (slot < 0 || slot >= ORDER_INFLIGHT_CAPACITY) return false;
    if (!g_order_inflight[slot].used) return false;
    if (InflightIsTerminalOrderState(order_state)) {
        return InflightReleaseSlot(slot);
    }
    if (order_state == ORDER_STATE_PARTIAL) {
        InflightSetState(slot, INFLIGHT_STATE_PARTIAL);
    } else if (order_state == ORDER_STATE_PLACED) {
        InflightMarkPending(slot);
    }
    return false;
}

// Accumulates deal volume for the order and releases the reservation only when the
// full requested volume has been filled. Partial fills keep the slot active.
bool InflightApplyDeal(const int slot, const double deal_volume) {
    if (slot < 0 || slot >= ORDER_INFLIGHT_CAPACITY) return false;
    if (!g_order_inflight[slot].used) return false;
    if (!MathIsValidNumber(deal_volume) || deal_volume <= 0.0) return false;
    g_order_inflight[slot].filled_volume += deal_volume;
    if (g_order_inflight[slot].volume > 0.0 &&
        g_order_inflight[slot].filled_volume >= g_order_inflight[slot].volume - 1e-8) {
        return InflightReleaseSlot(slot);
    }
    InflightSetState(slot, INFLIGHT_STATE_PARTIAL);
    return false;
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

// Applies a terminal request result retcode. Returns true only when a definitive
// rejection released the reservation.
bool InflightApplyRequestRetcode(const int slot, const uint retcode) {
    if (slot < 0 || slot >= ORDER_INFLIGHT_CAPACITY) return false;
    if (!g_order_inflight[slot].used) return false;
    if (InflightIsDefinitiveRejectionRetcode(retcode)) {
        return InflightReleaseSlot(slot);
    }
    if (retcode == TRADE_RETCODE_PLACED) {
        InflightSetState(slot, INFLIGHT_STATE_PENDING);
    } else if (retcode == TRADE_RETCODE_DONE_PARTIAL) {
        InflightSetState(slot, INFLIGHT_STATE_PARTIAL);
    } else if (InflightIsAcceptedRetcode(retcode)) {
        InflightSetState(slot, INFLIGHT_STATE_SUBMITTED);
    }
    return false;
}

int InflightCount() {
    int count = 0;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (g_order_inflight[i].used) count++;
    }
    return count;
}
