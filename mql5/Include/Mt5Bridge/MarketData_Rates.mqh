//+------------------------------------------------------------------+
//| MarketData_Rates.mqh                                             |
//| MT5 Bridge — rates response builders.                            |
//+------------------------------------------------------------------+

// Cap single-frame response below Wine's ~64KB named pipe write buffer limit
// (~1000 bars @ 60 B/bar). status -2 signals the client to bisect into smaller chunks.
#define BAR_LIST_CAPACITY  1000

void SendRatesResponse(long h, MqlRates &rates[], int send_bars) {
    if (send_bars <= 0) {
        uchar e[1];
        SendResponse(h, 0, e, 0);
        return;
    }

    // Serialise MqlRates[] into Mt5Rate bytes (layouts match — 60 bytes each).
    uchar data[];
    ArrayResize(data, send_bars * 60);
    for (int i = 0; i < send_bars; i++) {
        if (InpConvertToUTC) {
            rates[i].time = ConvertServerTimeToUTC(rates[i].time);
        }
        uchar tmp[];
        StructToCharArray(rates[i], tmp);
        ArrayCopy(data, tmp, i * 60, 0, 60);
    }
    SendResponse(h, send_bars, data, (uint)(send_bars * 60));
}

void HandleCopyRates(long h, const uchar &payload[], uint len) {
    int off = 0;
    string sym = "";
    int tf = 0;
    long from = 0;
    long to = 0;

    if (!SafeUnpackStr(payload, off, len, sym) ||
        !SafeUnpackI32(payload, off, len, tf) ||
        !SafeUnpackI64(payload, off, len, from) ||
        !SafeUnpackI64(payload, off, len, to)) {
        SendError(h);
        return;
    }

    // Optional max buffer capacity requested by client (avoids over-allocating MQL5 payload)
    int max_bars = 0;
    SafeUnpackI32(payload, off, len, max_bars);

    if (!EnsureSymbolAvailable(sym)) {
        uchar e[1]; SendResponse(h, 0, e, 0); return;
    }

    ENUM_TIMEFRAMES mtf     = (ENUM_TIMEFRAMES)tf;
    datetime        dt_from = (datetime)(from + GetServerUtcOffset((datetime)from));
    datetime        dt_to   = (datetime)(to + GetServerUtcOffset((datetime)to));

    MqlRates rates[];
    ArraySetAsSeries(rates, false);

    // Try reading directly from MT5 local cache first to avoid hammering broker history server
    ResetLastError();
    int filled = CopyRates(sym, mtf, dt_from, dt_to, rates);

    // If local cache does not have the required range yet, request terminal to sync from server
    if (filled <= 0) {
        datetime now = TimeTradeServer();
        if (dt_from < now) {
            int required_bars = (int)((now - dt_from) / PeriodSeconds(mtf)) + 100;
            if (required_bars > 0) {
                MqlRates dummy[];
                CopyRates(sym, mtf, 0, required_bars, dummy);
            }
        }
        ResetLastError();
        filled = CopyRates(sym, mtf, dt_from, dt_to, rates);
    }

    if (filled <= 0) { uchar e[1]; SendResponse(h, 0, e, 0); return; }

    int send_bars = filled;
    if (max_bars > 0 && send_bars > max_bars) {
        send_bars = max_bars;
    }

    // Cap single-frame response below Wine's ~64KB pipe buffer limit.
    // status -2 signals the client to bisect the time range into smaller chunks.
    if (filled > BAR_LIST_CAPACITY) {
        uchar e[1];
        SendResponse(h, -2, e, 0);
        return;
    }

    SendRatesResponse(h, rates, send_bars);
}
void HandleCopyRatesFrom(long h, const uchar &payload[], uint len) {
    int off = 0;
    string sym = "";
    int tf = 0;
    long date_from = 0;
    int count = 0;

    if (!SafeUnpackStr(payload, off, len, sym) ||
        !SafeUnpackI32(payload, off, len, tf) ||
        !SafeUnpackI64(payload, off, len, date_from) ||
        !SafeUnpackI32(payload, off, len, count) ||
        count < 0) {
        SendError(h);
        return;
    }

    if (count == 0 || !EnsureSymbolAvailable(sym)) {
        uchar e[1]; SendResponse(h, 0, e, 0); return;
    }

    ENUM_TIMEFRAMES mtf     = (ENUM_TIMEFRAMES)tf;
    datetime        dt_from = (datetime)(date_from + GetServerUtcOffset((datetime)date_from));

    MqlRates rates[];
    ArraySetAsSeries(rates, false);

    ResetLastError();
    int filled = CopyRates(sym, mtf, dt_from, count, rates);

    // If local cache does not have enough bars yet, request terminal to sync from server
    if (filled < count) {
        datetime now = TimeTradeServer();
        int period_secs = PeriodSeconds(mtf);
        if (period_secs > 0) {
            datetime anchor = (dt_from < now ? dt_from : now);
            long lookback_secs = (long)count * (long)period_secs;
            datetime est_start = (datetime)((long)anchor - lookback_secs);
            if (est_start < now) {
                int required_bars = (int)(((long)now - (long)est_start) / period_secs) + 100;
                if (required_bars > 0) {
                    MqlRates dummy[];
                    CopyRates(sym, mtf, 0, required_bars, dummy);
                }
            }
        }
        ResetLastError();
        filled = CopyRates(sym, mtf, dt_from, count, rates);
    }

    int send_bars = filled;
    if (send_bars > count) {
        send_bars = count;
    }

    // Cap single-frame response below Wine's ~64KB pipe buffer limit.
    // status -2 signals the client to bisect into smaller chunks.
    if (filled > BAR_LIST_CAPACITY) {
        uchar e[1];
        SendResponse(h, -2, e, 0);
        return;
    }

    SendRatesResponse(h, rates, send_bars);
}
void HandleCopyRatesFromPos(long h, const uchar &payload[], uint len) {
    int off = 0;
    string sym = "";
    int tf = 0;
    int start_pos = 0;
    int count = 0;

    if (!SafeUnpackStr(payload, off, len, sym) ||
        !SafeUnpackI32(payload, off, len, tf) ||
        !SafeUnpackI32(payload, off, len, start_pos) ||
        !SafeUnpackI32(payload, off, len, count) ||
        start_pos < 0 ||
        count < 0) {
        SendError(h);
        return;
    }

    if (count == 0 || !EnsureSymbolAvailable(sym)) {
        uchar e[1]; SendResponse(h, 0, e, 0); return;
    }

    ENUM_TIMEFRAMES mtf = (ENUM_TIMEFRAMES)tf;

    MqlRates rates[];
    ArraySetAsSeries(rates, false);

    ResetLastError();
    int filled = CopyRates(sym, mtf, start_pos, count, rates);

    int send_bars = filled;
    if (send_bars > count) {
        send_bars = count;
    }

    // Cap single-frame response below Wine's ~64KB pipe buffer limit.
    // status -2 signals the client to bisect into smaller chunks.
    if (filled > BAR_LIST_CAPACITY) {
        uchar e[1];
        SendResponse(h, -2, e, 0);
        return;
    }

    SendRatesResponse(h, rates, send_bars);
}
