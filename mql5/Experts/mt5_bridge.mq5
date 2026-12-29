//+------------------------------------------------------------------+
//| mt5_bridge.mq5                                                   |
//| Named-pipe SERVER for the Rust trading engine.                   |
//|                                                                  |
//| Deploy:                                                          |
//|   Copy to  MQL5/Experts/mt5_bridge.mq5  and compile in MT5.     |
//|   Attach to any chart. Enable "Allow algorithmic trading".       |
//|   Settings → Options → Expert Advisors → "Allow DLL imports".   |
//|                                                                  |
//| Protocol (binary, little-endian):                                |
//|   Request  : [uint32 cmd][uint32 payload_len][payload]           |
//|   Response : [int32  status][uint32 data_len][data]              |
//|   status ≥ 0 → ok  (CopyRates: bar count; others: 1)            |
//|   status < 0 → error                                             |
//|   Strings: [uint32 len][bytes] — ASCII, no NUL                   |
//+------------------------------------------------------------------+
#property strict
#property version   "1.0"
#property description "MT5 Bridge — named pipe server for Rust trading engine"


#include "../Include/Mt5Bridge/Protocol.mqh"
#include "../Include/Mt5Bridge/Inputs.mqh"
#include "../Include/Mt5Bridge/Secret.mqh"
#include "../Include/Mt5Bridge/SecretHandoff.mqh"
#include "../Include/Mt5Bridge/Auth.mqh"
#include "../Include/Mt5Bridge/KillSwitch_Logic.mqh"
#include "../Include/Mt5Bridge/Takeover.mqh"
#include "../Include/Mt5Bridge/Orders_Cache.mqh"
#include "../Include/Mt5Bridge/Orders_Inflight.mqh"
#include "../Include/Mt5Bridge/Orders_Send.mqh"
#include "../Include/Mt5Bridge/KillSwitch.mqh"
#include "../Include/Mt5Bridge/BookGet.mqh"
#include "../Include/Mt5Bridge/Orders_Check.mqh"
#include "../Include/Mt5Bridge/Orders_Close.mqh"
#include "../Include/Mt5Bridge/Orders_Modify.mqh"
#include "../Include/Mt5Bridge/MarketData_Rates.mqh"
#include "../Include/Mt5Bridge/MarketData_Ticks.mqh"
#include "../Include/Mt5Bridge/MarketData_Account.mqh"
#include "../Include/Mt5Bridge/MarketData_Symbols.mqh"
#include "../Include/Mt5Bridge/MarketData_Positions.mqh"
#include "../Include/Mt5Bridge/MarketData_Orders.mqh"
#include "../Include/Mt5Bridge/MarketData_History.mqh"
#include "../Include/Mt5Bridge/MarketData_Terminal.mqh"
#include "../Include/Mt5Bridge/MarketData_Calendar.mqh"
#include "../Include/Mt5Bridge/MarketData_Dispatch.mqh"
#include "../Include/Mt5Bridge/Queues.mqh"

bool g_servicing_pipe = false;
uchar g_book_batch[];

int OnInit() {
    CleanupLegacySecretGlobalsWithLog("MT5Bridge");
    if (InpRequireSecret && StringLen(InpPipeSecret) == 0) {
        Print("MT5Bridge: INIT_FAILED — InpRequireSecret is enabled but InpPipeSecret is empty! Set InpPipeSecret in EA inputs or set InpRequireSecret = false to opt out.");
        return INIT_FAILED;
    }
    SecretLogStrengthWarning("MT5Bridge", InpPipeSecret);

    if (InpServerTimeConvention < SERVER_TIME_FIXED ||
        InpServerTimeConvention > SERVER_TIME_EUROPE_DST) {
        Print("MT5Bridge: INIT_FAILED — invalid InpServerTimeConvention");
        return INIT_FAILED;
    }
    if (InpServerTimeConvention == SERVER_TIME_FIXED &&
        (InpServerUtcOffsetHours < -14 || InpServerUtcOffsetHours > 14)) {
        Print("MT5Bridge: INIT_FAILED — InpServerUtcOffsetHours must be between -14 and 14");
        return INIT_FAILED;
    }
    if (!KillSwitchIsValidMaxDrawdownFraction(InpKillSwitchMaxDrawdownFraction)) {
        Print("MT5Bridge: INIT_FAILED — InpKillSwitchMaxDrawdownFraction must be between 0.0 and 1.0 as a fraction (0 = disabled, 0.05 = 5%)");
        return INIT_FAILED;
    }

    long account_type = AccountInfoInteger(ACCOUNT_TRADE_MODE);
    if (account_type == ACCOUNT_TRADE_MODE_REAL && InpRequireLiveAck && !InpLiveAckAcknowledged) {
        Print("MT5Bridge: INIT_FAILED — live trading account detected but InpLiveAckAcknowledged is false. Set InpLiveAckAcknowledged=true to permit live trading.");
        return INIT_FAILED;
    }

    // Initialize the runtime kill switch from InpEnableKillSwitch.
    g_write_stall_us    = (InpWriteStallUs > 0) ? InpWriteStallUs : 1000000;
    g_tx_pump_budget_us = (InpMaxTimerBudgetUs > 0) ? InpMaxTimerBudgetUs : 5000;
    KillSwitchInit();
    InitCidIndex();
    TraceInit(InpLatencyTrace);
    if (InpUseTimeBeginPeriod) {
        timeBeginPeriod(1);
    }

    long observed_offset = 0;
    if (TryObservedServerUtcOffset(observed_offset)) {
        long expected_offset = ExpectedServerUtcOffset(TimeTradeServer());
        Print("MT5Bridge: server-time observation convention=", ServerTimeConventionName(),
              " expected_offset=", expected_offset, "s observed_offset=", observed_offset,
              "s convert_to_utc=", (InpConvertToUTC ? "true" : "false"));
        if (InpConvertToUTC && observed_offset != expected_offset) {
            Print("MT5Bridge: WARNING — startup server-time offset differs from the configured convention");
        }
    } else {
        Print("MT5Bridge: WARNING — startup server-time offset could not be observed; UTC conversion will use the fallback guard");
    }

    g_pipe_path = "\\\\.\\pipe\\" + InpPipeName;
    g_takeover_event = CreateNamedEvent(true, false, TakeoverEventName(), "");
    if (g_takeover_event == 0)
        Print("MT5Bridge: WARNING — could not create takeover event; existing-instance refresh disabled");

    long my_gen = InpConfigGeneration;
    long prev_gen = (long)GlobalVariableGet(GenerationVarName());
    bool may_takeover = (my_gen > 0 && my_gen > prev_gen);

    g_takeover_start = GetTickCount();
    g_init_state = INIT_WAIT_TAKEOVER;

    // Try to bind the pipe once without blocking. If it is free, finish
    // initialization immediately; otherwise ask the owner to release it and let
    // the timer retry the bind so OnInit returns right away (non-blocking
    // takeover — OnInit never sleeps for the takeover timeout).
    if (BindPipe(my_gen)) {
        g_init_state = INIT_READY;
        return CompleteInitialization();
    }

    if (!may_takeover) {
        Print("MT5Bridge: CreateNamedPipe failed — another instance owns the pipe (generation ",
              prev_gen, "); this instance (generation ", my_gen,
              ") will not take over. Set InpConfigGeneration higher to refresh it.");
        return INIT_FAILED;
    }

    Print("MT5Bridge: existing instance detected (generation ", prev_gen,
          "); requesting takeover with generation ", my_gen);
    SetEvent(g_takeover_event);

    int timer_ms = (InpTimerIntervalMs > 0) ? InpTimerIntervalMs : 1;
    EventSetMillisecondTimer(timer_ms);
    Print("MT5Bridge: awaiting pipe release (timeout=", InpTakeoverTimeoutMs,
          "ms) — waiting for Rust client");
    return INIT_SUCCEEDED;
}

// Bind the named pipe once and, on success, record this instance's generation.
// Returns true when this instance now owns the pipe.
bool BindPipe(long my_gen) {
    g_server = CreatePipeHandle();
    if (g_server == INVALID_HANDLE) return false;
    // Record this instance's generation so a later start can decide whether it
    // is newer. Always write it (including 0) so a stale value cannot block a
    // legitimate refresh.
    GlobalVariableSet(GenerationVarName(), (double)my_gen);
    if (StringLen(InpPipeSecret) > 0 && !SecretHandoffStartServer(InpPipeName, InpPipeSDDL)) {
        Print("MT5Bridge: WARNING — could not create protected secret handoff pipe");
    }
    return true;
}

// Finish pipe-server initialization after the bind succeeds: mark the EA
// running, schedule optional stale-chart cleanup, and arm the timer.
void OnDeinit(const int reason) {
    EventKillTimer();
    g_running = false;
    g_auth_state = Stopped;

    // Release any book subscriptions
    int book_total = ArraySize(g_book_subscriptions);
    for (int i = 0; i < book_total; i++) {
        if (StringLen(g_book_subscriptions[i]) > 0) {
            MarketBookRelease(g_book_subscriptions[i]);
        }
    }
    ArrayResize(g_book_subscriptions, 0);
    ArrayResize(g_tick_subscriptions, 0);

    ReleasePipeServer();
    TraceFlushToFile();
    if (InpUseTimeBeginPeriod) {
        timeEndPeriod(1);
    }

    if (g_takeover_event != 0) {
        CloseHandle(g_takeover_event);
        g_takeover_event = 0;
    }
    Print("MT5Bridge: shutdown (reason=", reason, ")");
}

// Service a bounded number of requests per call to prevent starving MT5's event loop.
// Returns number of requests served, or -1 after a pipe reset.
int ServicePipe(const uint budget_us, const int max_requests) {
    if (g_servicing_pipe || !g_running || g_client == INVALID_HANDLE) return 0;
    g_servicing_pipe = true;

    if (g_closing) {
        uchar close_hdr[16];
        uint close_read = 0, close_avail = 0, close_left = 0;
        if (!PeekNamedPipe(g_client, close_hdr, 16, close_read, close_avail, close_left) ||
            GetMicrosecondCount() >= g_closing_deadline_us) {
            ResetPipeServer("client shutdown complete");
            g_servicing_pipe = false;
            return -1;
        }
        g_servicing_pipe = false;
        return 0;
    }

    ulong start_us = GetMicrosecondCount();
    ulong last_req_us = start_us;
    int processed = 0;

    while (processed < max_requests) {
        ulong now_us = GetMicrosecondCount();
        if (now_us - start_us >= budget_us) {
            break; // Time budget elapsed; yield to MT5 event loop until next tick/timer
        }

        uchar peek_hdr[16];
        uint  peek_read = 0, peek_avail = 0, peek_left = 0;
        bool has_data = PeekNamedPipe(g_client, peek_hdr, 16,
                                      peek_read, peek_avail, peek_left);
        if (!has_data) {
            // Pipe broke or client disconnected abruptly without shutdown
            ResetPipeServer("client disconnected abruptly or pipe broken");
            g_servicing_pipe = false;
            return -1;
        }

        if (peek_avail < 16) {
            if (processed > 0 && InpHotPollUs > 0 &&
                (now_us - last_req_us) < InpHotPollUs) {
                continue;
            }
            break;  // need at least complete 16-byte header
        }

        uint expected_pay_len = UnpackU32(peek_hdr, 0);
        if (expected_pay_len > MAX_PAYLOAD_SIZE) {
            Print("MT5Bridge: payload length ", expected_pay_len, " exceeds MAX_PAYLOAD_SIZE; dropping client on pipe=", g_client);
            ResetPipeServer("exceeded MAX_PAYLOAD_SIZE");
            g_servicing_pipe = false;
            return -1;
        }

        // If full payload has not arrived yet, wait for next call without blocking
        if (peek_avail < 16 + expected_pay_len) {
            if (processed > 0 && InpHotPollUs > 0 &&
                (now_us - last_req_us) < InpHotPollUs) {
                continue;
            }
            break;
        }

        TraceStamp(3, UnpackU32(peek_hdr, 12));
        g_tx_failed = false;
        bool ok = DispatchRequest(g_client);
        if (!ok || g_tx_failed) {
            ResetPipeServer(g_tx_failed ? "response write failed" : "client disconnected");
            g_servicing_pipe = false;
            return -1;
        }
        processed++;
        last_req_us = GetMicrosecondCount();
        if (g_closing) break;
    }

    g_servicing_pipe = false;
    return processed;
}

void OnTimer() {
    // A freshly started instance (normally the one launched from the headless
    // startup config) signals this event when it wants to take over. Release the
    // pipe immediately so it can bind, then unload this stale instance.
    if (g_takeover_event != 0 &&
        WaitForSingleObject(g_takeover_event, 0) == WAIT_OBJECT_0) {
        Print("MT5Bridge: takeover requested by a new instance — releasing pipe and refreshing");
        g_running = false;
        EventKillTimer();
        ReleasePipeServer();
    TraceFlushToFile();
    if (InpUseTimeBeginPeriod) {
        timeEndPeriod(1);
    }
        ExpertRemove();
        return;
    }

    // While waiting for the current owner to release the pipe, retry the bind
    // on each timer tick. OnInit never blocks for this (non-blocking takeover).
    if (g_init_state == INIT_WAIT_TAKEOVER) {
        uint elapsed = (uint)(GetTickCount() - g_takeover_start);
        uint timeout = (InpTakeoverTimeoutMs > 0) ? (uint)InpTakeoverTimeoutMs : 5000;
        if (BindPipe(InpConfigGeneration)) {
            g_init_state = INIT_READY;
            CompleteInitialization();
            Print("MT5Bridge: takeover complete");
        } else if (elapsed > timeout) {
            Print("MT5Bridge: takeover timed out after ", timeout,
                  "ms — existing instance did not release the pipe");
            if (g_takeover_event != 0) ResetEvent(g_takeover_event);
            ExpertRemove();
            return;
        }
    }

    if (!g_running || g_server == INVALID_HANDLE) return;

    // Serve the optional command-pipe service's protected secret handoff request.
    SecretHandoffPollServer(InpPipeSecret);

    // Evaluate risk thresholds even when no client is connected or no order is submitted.
    KillSwitchAutoTripCheck();

    // Once this instance owns the pipe, remove leftover charts from earlier
    // runs. The grace period lets a concurrent takeover finish first.
    if (InpCloseStaleCharts && !g_stale_charts_closed &&
        (int)(GetTickCount() - g_stale_cleanup_at) >= 0) {
        CloseStaleCharts();
    }

    // Poll for an incoming client connection without blocking the timer thread.
    if (g_client == INVALID_HANDLE) {
        ConnectNamedPipe(g_server, 0);
        uchar peek_conn[1];
        uint  peek_rd = 0, peek_av = 0, peek_lf = 0;
        if (PeekNamedPipe(g_server, peek_conn, 0, peek_rd, peek_av, peek_lf)) {
            g_client = g_server;
            uint mode = PIPE_READMODE_BYTE | PIPE_NOWAIT;
            SetNamedPipeHandleState(g_client, mode, 0, 0);
            g_auth_state = Unauthenticated;
            Print("MT5Bridge: Rust client connected (unauthenticated) on pipe=", g_client);
        }
        return;
    }

    // 1. Flush any partially written or queued outbound frames first.
    if (!TxPump(g_client, InpMaxTimerBudgetUs)) {
        ResetPipeServer("outbound pump failed");
        return;
    }

    // 2. Service a bounded number of requests per timer tick to prevent starving MT5's event loop.
    if (ServicePipe(InpMaxTimerBudgetUs, InpMaxRequestsPerTimer) < 0) return;

    if (!g_closing && IsAuthenticated()) {
        // 2. Poll and enqueue ticks for subscribed non-chart symbols
        CheckSubscribedSymbols();

        // 3. Flush queued events in priority order: trades -> bars -> ticks
        FlushTradeQueue();
        CheckSubscribedBars();
        FlushTickQueue();
    }
}

// Low-latency event-driven tick handler (protocol v5+ push model)
void OnTick() {
    if (!g_running || g_client == INVALID_HANDLE) return;

    if (!TxPump(g_client, InpMaxTimerBudgetUs)) {
        ResetPipeServer("outbound pump failed");
        return;
    }

    if (InpServicePipeInEvents) {
        if (ServicePipe(InpMaxTimerBudgetUs, InpMaxRequestsPerTimer) < 0) return;
    }

    if (!IsAuthenticated()) return;

    string sym = _Symbol;
    int total = ArraySize(g_tick_subscriptions);
    for (int i = 0; i < total; i++) {
        if (g_tick_subscriptions[i].enabled && g_tick_subscriptions[i].symbol == sym) {
            MqlTick tick;
            if (SymbolInfoTick(sym, tick)) {
                if (CheckAndUpdateTick(i, tick)) {
                    EnqueueTick(sym, tick);
                }
            }
            break;
        }
    }

    FlushTickQueue();
}

// Resolve the confirmed order state from the active order list or terminal history.
bool ResolveOrderLifecycleState(const ulong ticket, long &order_state) {
    if (ticket == 0) return false;
    if (OrderSelect(ticket)) {
        order_state = OrderGetInteger(ORDER_STATE);
        return true;
    }
    if (HistoryOrderSelect(ticket)) {
        order_state = HistoryOrderGetInteger(ticket, ORDER_STATE);
        return true;
    }
    return false;
}

// Advance async in-flight reservations through their execution lifecycle. This
// internal tracking runs independently of trade-event delivery subscriptions.
void TrackInflightLifecycle(const MqlTradeTransaction &trans,
                            const MqlTradeResult &result,
                            const bool has_deal,
                            const string cmt,
                            uint &out_pipe_req_id) {
    out_pipe_req_id = 0;
    if (trans.type == TRADE_TRANSACTION_REQUEST) {
        string inflight_cid = (StringLen(cmt) > 0) ? ExtractClientOrderId(cmt) : "";
        ulong inflight_ticket = (result.order > 0) ? result.order : trans.order;
        int inflight_slot = InflightCorrelateRequest(result.request_id, inflight_ticket, inflight_cid);
        if (inflight_slot < 0) return;
        out_pipe_req_id = g_order_inflight[inflight_slot].pipe_req_id;
        bool inflight_rejected = InflightIsDefinitiveRejectionRetcode(result.retcode);
        bool inflight_released = InflightApplyRequestRetcode(inflight_slot, result.retcode);
        if (inflight_rejected && inflight_released) {
            Print("MT5Bridge: async order rejected by terminal — request_id=", result.request_id,
                  " retcode=", result.retcode, " cid=", inflight_cid);
        }
        return;
    }

    if (trans.type == TRADE_TRANSACTION_DEAL_ADD) {
        ulong inflight_order = trans.order;
        if (inflight_order == 0 && has_deal) {
            inflight_order = (ulong)HistoryDealGetInteger(trans.deal, DEAL_ORDER);
        }
        string inflight_cid = (StringLen(cmt) > 0) ? ExtractClientOrderId(cmt) : "";
        int inflight_slot = InflightCorrelateOrder(inflight_order, inflight_cid);
        if (inflight_slot < 0) return;
        double deal_volume = trans.volume;
        if (deal_volume <= 0.0 && has_deal) {
            deal_volume = HistoryDealGetDouble(trans.deal, DEAL_VOLUME);
        }
        if (InflightApplyDeal(inflight_slot, deal_volume)) {
            Print("MT5Bridge: async order released on full fill — order=", inflight_order,
                  " volume=", DoubleToString(deal_volume, 2));
        }
        return;
    }

    if (trans.type == TRADE_TRANSACTION_ORDER_ADD) {
        string inflight_cid = (StringLen(cmt) > 0) ? ExtractClientOrderId(cmt) : "";
        int inflight_slot = InflightCorrelateOrder(trans.order, inflight_cid);
        if (inflight_slot >= 0) InflightMarkPending(inflight_slot);
        return;
    }

    if (trans.type == TRADE_TRANSACTION_ORDER_UPDATE ||
        trans.type == TRADE_TRANSACTION_ORDER_DELETE) {
        string inflight_cid = (StringLen(cmt) > 0) ? ExtractClientOrderId(cmt) : "";
        int inflight_slot = InflightCorrelateOrder(trans.order, inflight_cid);
        if (inflight_slot < 0) return;
        long order_state = -1;
        // A delete event can arrive before the terminal state is observable; keep
        // the reservation until completion, cancellation, rejection, or expiry is confirmed.
        if (!ResolveOrderLifecycleState(trans.order, order_state)) return;
        if (InflightApplyOrderState(inflight_slot, order_state)) {
            Print("MT5Bridge: async order released on terminal order state — order=", trans.order,
                  " state=", order_state);
        }
    }
}

// Low-latency event-driven trade handler (protocol v6+ push model)
void OnTradeTransaction(const MqlTradeTransaction &trans,
                        const MqlTradeRequest &request,
                        const MqlTradeResult &result) {
    if (!g_running) return;

    bool has_deal = (trans.deal > 0 && HistoryDealSelect(trans.deal));
    string cmt = request.comment;
    if (StringLen(cmt) == 0 && has_deal) {
        cmt = HistoryDealGetString(trans.deal, DEAL_COMMENT);
    }
    if (StringLen(cmt) == 0 && trans.order > 0) {
        if (HistoryOrderSelect(trans.order)) {
            cmt = HistoryOrderGetString(trans.order, ORDER_COMMENT);
        } else if (OrderSelect(trans.order)) {
            cmt = OrderGetString(ORDER_COMMENT);
        }
    }

    // Internal reservation tracking must run even when trade events are not
    // subscribed or no pipe client is connected.
    uint inflight_pipe_req_id = 0;
    TrackInflightLifecycle(trans, result, has_deal, cmt, inflight_pipe_req_id);

    bool emit_async_rejection = (trans.type == TRADE_TRANSACTION_REQUEST &&
                                 inflight_pipe_req_id > 0 &&
                                 InflightIsDefinitiveRejectionRetcode(result.retcode));
    if (!g_trade_subscription && !emit_async_rejection) return;

    if (g_client != INVALID_HANDLE && !TxPump(g_client, InpMaxTimerBudgetUs)) {
        ResetPipeServer("outbound pump failed");
    }

    int wire_trans_type = WTX_OTHER;
    switch (trans.type) {
        case TRADE_TRANSACTION_DEAL_ADD:     wire_trans_type = WTX_DEAL_ADD;     break;
        case TRADE_TRANSACTION_ORDER_ADD:    wire_trans_type = WTX_ORDER_ADD;    break;
        case TRADE_TRANSACTION_ORDER_DELETE: wire_trans_type = WTX_ORDER_DELETE; break;
        case TRADE_TRANSACTION_ORDER_UPDATE: wire_trans_type = WTX_ORDER_UPDATE; break;
        case TRADE_TRANSACTION_POSITION:     wire_trans_type = WTX_POSITION;     break;
        case TRADE_TRANSACTION_REQUEST:      wire_trans_type = WTX_REQUEST;      break;
        default:                             wire_trans_type = WTX_OTHER;        break;
    }

    int deal_entry = 0;
    int deal_type = 0;
    ulong deal_magic = 0;
    ulong deal_position_id = 0;
    int deal_reason = 0;

    if (has_deal) {
        deal_entry = (int)HistoryDealGetInteger(trans.deal, DEAL_ENTRY);
        deal_type = (int)HistoryDealGetInteger(trans.deal, DEAL_TYPE);
        deal_magic = (ulong)HistoryDealGetInteger(trans.deal, DEAL_MAGIC);
        deal_position_id = (ulong)HistoryDealGetInteger(trans.deal, DEAL_POSITION_ID);
        deal_reason = (int)HistoryDealGetInteger(trans.deal, DEAL_REASON);
    }
    if (deal_magic == 0 && request.magic > 0) {
        deal_magic = request.magic;
    }
    if (deal_position_id == 0 && trans.position > 0) {
        deal_position_id = trans.position;
    }

    long trade_time = InpConvertToUTC ? (long)TimeGMT() : (long)TimeCurrent();
    int req_retcode = (trans.type == TRADE_TRANSACTION_REQUEST) ? (int)result.retcode : 0;
    EnqueueTrade(trans.deal, trans.order, trans.position, trade_time,
                 wire_trans_type, (int)trans.order_type, trans.price,
                 trans.volume, trans.price_sl, trans.price_tp,
                 trans.symbol, cmt,
                 deal_entry, deal_type, deal_magic, deal_position_id, deal_reason,
                 req_retcode, inflight_pipe_req_id);

    if (g_client != INVALID_HANDLE && IsAuthenticated()) {
        FlushTradeQueue();
    }
    if (InpServicePipeInEvents) {
        ServicePipe(InpMaxTimerBudgetUs, InpMaxRequestsPerTimer);
    }
}

// Low-latency event-driven depth-of-market handler (protocol v6+ push model)
void OnBookEvent(const string &symbol) {
    if (!g_running || g_client == INVALID_HANDLE)
        return;

    if (!TxPump(g_client, InpMaxTimerBudgetUs)) {
        ResetPipeServer("outbound pump failed");
        return;
    }

    if (InpServicePipeInEvents) {
        if (ServicePipe(InpMaxTimerBudgetUs, InpMaxRequestsPerTimer) < 0) return;
    }

    if (!IsAuthenticated())
        return;

    // Check if symbol is in book subscriptions
    int total = ArraySize(g_book_subscriptions);
    bool subscribed = false;
    for (int i = 0; i < total; i++) {
        if (g_book_subscriptions[i] == symbol) { subscribed = true; break; }
    }
    if (!subscribed) return;

    MqlBookInfo book[];
    if (MarketBookGet(symbol, book)) {
        int book_count = ArraySize(book);
        if (book_count <= 0) return;
        long now_msc = ServerTimeMsc();
        // Each EVENT_BOOK frame is 16-byte header + 72-byte payload = 88 bytes.
        int frame_bytes = 88;
        int total_bytes = book_count * frame_bytes;
        if (ArraySize(g_book_batch) < total_bytes) {
            ArrayResize(g_book_batch, total_bytes);
        }
        uchar payload[];
        ArrayResize(payload, 0, 72);
        for (int i = 0; i < book_count; i++) {
            ArrayResize(payload, 0);
            PackFixedString32(payload, symbol);
            PackI64(payload, now_msc);
            PackI32(payload, (book[i].type == BOOK_TYPE_BUY) ? 1 : 2);
            PackI32(payload, 0); // padding
            PackF64(payload, book[i].price);
            PackF64(payload, (double)book[i].volume);
            PackU64(payload, ++g_book_seq);

            int off = i * frame_bytes;
            // 16-byte PKT_EVENT header: len=72, kind=2, pad=0, id=EVENT_BOOK, status=0, req_id=0
            g_book_batch[off + 0] = 72;
            g_book_batch[off + 1] = 0;
            g_book_batch[off + 2] = 0;
            g_book_batch[off + 3] = 0;
            g_book_batch[off + 4] = (uchar)PKT_EVENT;
            g_book_batch[off + 5] = 0;
            g_book_batch[off + 6] = (uchar)(EVENT_BOOK & 0xFF);
            g_book_batch[off + 7] = (uchar)((EVENT_BOOK >> 8) & 0xFF);
            for (int k = 8; k < 16; k++) g_book_batch[off + k] = 0;
            ArrayCopy(g_book_batch, payload, off + 16, 0, 72);
        }
        TxEnqueueBookBatch(symbol, g_book_batch, total_bytes);
        if (!TxPump(g_client, InpMaxTimerBudgetUs)) {
            ResetPipeServer("failed to write book batch to pipe");
        }
    }
}

