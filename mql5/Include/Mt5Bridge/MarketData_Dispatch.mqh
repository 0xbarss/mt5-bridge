//+------------------------------------------------------------------+
//| MarketData_Dispatch.mqh                                          |
//| MT5 Bridge — request dispatch router.                            |
//+------------------------------------------------------------------+

bool DispatchRequest(long h) {
    // Read 16-byte request header: [uint32 length][uint8 kind][uint8 _pad][uint16 id][int32 status][uint32 request_id]
    uchar hdr[];
    if (!PipeReadExact(h, hdr, 16)) return false;

    uint pay_len = UnpackU32(hdr, 0);
    uchar kind   = hdr[4];
    uint cmd     = (uint)hdr[6] | ((uint)hdr[7] << 8);
    uint req_id  = UnpackU32(hdr, 12);

    g_current_cmd    = cmd;
    g_current_req_id = req_id;
    g_current_req_flags = UnpackU32(hdr, 8);
    TraceStamp(4, req_id);

    if (pay_len > MAX_PAYLOAD_SIZE) {
        Print("MT5Bridge: request payload length ", pay_len, " exceeds limit (", MAX_PAYLOAD_SIZE, ") for cmd=", cmd, " req_id=", g_current_req_id);
        return false;
    }

    uchar payload[];
    if (pay_len > 0) {
        if (!PipeReadExact(h, payload, pay_len)) return false;
    }

    // Enforce authentication on all commands except CMD_INIT
    if (!IsAuthenticated() && cmd != CMD_INIT) {
        Print("MT5Bridge: unauthenticated request rejected (cmd=", cmd, ", req_id=", g_current_req_id, "). Client must authenticate via CMD_INIT.");
        SendError(h);
        return true;
    }

    switch (cmd) {
        case CMD_INIT:              HandleInit(h, payload, pay_len);              break;
        case CMD_SHUTDOWN:          HandleShutdown(h); return true;   /* deferred disconnect */
        case CMD_RATES:             HandleCopyRates(h, payload, pay_len);         break;
        case CMD_ACCOUNT:           HandleAccount(h);                             break;
        case CMD_ORDER_SEND:        HandleOrderSend(h, payload, pay_len, (g_current_req_flags & PIPE_FLAG_ORDER_ASYNC) != 0); break;
        case CMD_ORDER_SEND_BATCH:  HandleOrderSendBatch(h, payload, pay_len);    break;
        case CMD_ORDER_CLOSE:       HandleOrderClose(h, payload, pay_len);        break;
        case CMD_ORDER_MODIFY:      HandleOrderModify(h, payload, pay_len);       break;
        case CMD_SYM_TICK:          HandleSymbolInfoTick(h, payload, pay_len);    break;
        case CMD_SYM_INFO:          HandleSymbolInfoFull(h, payload, pay_len);    break;
        case CMD_POSITIONS_GET:     HandlePositionsGet(h, payload, pay_len);     break;
        case CMD_ORDERS_GET:        HandleOrdersGet(h, payload, pay_len);        break;
        case CMD_DEALS_GET:         HandleDealsGet(h, payload, pay_len);         break;
        case CMD_HISTORY_ORDERS_TOTAL: HandleHistoryOrdersTotal(h, payload, pay_len); break;
        case CMD_HISTORY_ORDERS_GET: HandleHistoryOrdersGet(h, payload, pay_len);   break;
#ifndef MT5BRIDGE_SERVICE
        case CMD_SUBSCRIBE_TICKS:   HandleSubscribeTicks(h, payload, pay_len);   break;
        case CMD_UNSUBSCRIBE_TICKS: HandleUnsubscribeTicks(h, payload, pay_len); break;
        case CMD_SUBSCRIBE_TRADE:   HandleSubscribeTrade(h);                     break;
        case CMD_UNSUBSCRIBE_TRADE: HandleUnsubscribeTrade(h);                   break;
        case CMD_SUBSCRIBE_BOOK:    HandleSubscribeBook(h, payload, pay_len);    break;
        case CMD_UNSUBSCRIBE_BOOK:  HandleUnsubscribeBook(h, payload, pay_len);  break;
        case CMD_SUBSCRIBE_BARS:    HandleSubscribeBars(h, payload, pay_len);    break;
        case CMD_UNSUBSCRIBE_BARS:  HandleUnsubscribeBars(h, payload, pay_len);  break;
#endif
        case CMD_PING:              HandlePing(h);                               break;
        case CMD_SYMBOLS_TOTAL:     HandleSymbolsTotal(h);                       break;
        case CMD_SYMBOLS_GET:       HandleSymbolsGet(h, payload, pay_len);       break;
        case CMD_SYMBOL_SELECT:     HandleSymbolSelect(h, payload, pay_len);     break;
        case CMD_CALENDAR_EVENTS:   HandleCalendarEvents(h, payload, pay_len);   break;
        case CMD_CALENDAR_COUNTRIES: HandleCalendarCountries(h);                break;
        case CMD_STATS:              HandleStats(h);                             break;
        case CMD_TERMINAL_INFO:      HandleTerminalInfo(h);                      break;
        case CMD_VERSION:            HandleVersion(h);                           break;
        case CMD_ORDER_CALC_MARGIN:  HandleOrderCalcMargin(h, payload, pay_len); break;
        case CMD_ORDER_CALC_PROFIT:  HandleOrderCalcProfit(h, payload, pay_len); break;
        case CMD_ORDER_CHECK:        HandleOrderCheck(h, payload, pay_len);      break;
        case CMD_BOOK_GET:           HandleBookGet(h, payload, pay_len);         break;
        case CMD_KILL_SWITCH:        HandleKillSwitch(h, payload, pay_len);      break;
        case CMD_RATES_FROM:         HandleCopyRatesFrom(h, payload, pay_len);   break;
        case CMD_RATES_FROM_POS:     HandleCopyRatesFromPos(h, payload, pay_len); break;
        case CMD_TICKS_FROM:         HandleCopyTicksFrom(h, payload, pay_len);    break;
        case CMD_TICKS_RANGE:        HandleCopyTicksRange(h, payload, pay_len);   break;
        default:
            Print("MT5Bridge: unknown cmd=", cmd, " req_id=", g_current_req_id);
            SendError(h);
            break;
    }
    TraceStamp(7, req_id);
    return true;
}
