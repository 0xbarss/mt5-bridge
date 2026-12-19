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
    SendRatesResponse(h, rates, send_bars);
}

void SendTicksResponse(long h, const MqlTick &ticks[], int send_ticks) {
    if (send_ticks <= 0) {
        uchar e[1];
        SendResponse(h, 0, e, 0);
        return;
    }

    // Serialise as packed wire format: i64 (time_msc UTC) + 3*f64 + u64 + u32 + f64 = 52 bytes
    // (matches Mt5Tick in src/ffi.rs).
    uchar data[];
    for (int i = 0; i < send_ticks; i++) {
        long offset_ms = InpConvertToUTC ? GetServerUtcOffset((datetime)ticks[i].time) * 1000 : 0;
        long tick_ms = (long)ticks[i].time_msc;
        if (tick_ms <= 0) {
            tick_ms = (long)ticks[i].time * 1000;
        }
        PackI64(data, tick_ms - offset_ms);
        PackF64(data, ticks[i].bid);
        PackF64(data, ticks[i].ask);
        PackF64(data, ticks[i].last);
        PackU64(data, ticks[i].volume);
        PackU32(data, ticks[i].flags);
        PackF64(data, ticks[i].volume_real);
    }
    SendResponse(h, send_ticks, data, (uint)ArraySize(data));
}

bool MapCopyTicksFlags(uint flags, uint &mql_flags) {
    if (flags == 1) {
        mql_flags = COPY_TICKS_INFO;
        return true;
    }
    if (flags == 2) {
        mql_flags = COPY_TICKS_TRADE;
        return true;
    }
    if (flags == 0 || flags == 3) {
        mql_flags = COPY_TICKS_ALL;
        return true;
    }
    return false;
}

void HandleCopyTicksFrom(long h, const uchar &payload[], uint len) {
    int off = 0;
    string sym = "";
    long date_from = 0;
    int count = 0;
    uint flags = 0;

    if (!SafeUnpackStr(payload, off, len, sym) ||
        !SafeUnpackI64(payload, off, len, date_from) ||
        !SafeUnpackI32(payload, off, len, count) ||
        !SafeUnpackU32(payload, off, len, flags) ||
        count < 0) {
        SendError(h);
        return;
    }

    if (count == 0 || !EnsureSymbolAvailable(sym)) {
        uchar e[1]; SendResponse(h, 0, e, 0); return;
    }

    uint mql_flags = COPY_TICKS_ALL;
    if (!MapCopyTicksFlags(flags, mql_flags)) {
        SendError(h);
        return;
    }

    ulong from_msc = 0;
    if (date_from > 0) {
        from_msc = (ulong)(date_from + GetServerUtcOffset((datetime)date_from)) * 1000;
    }

    MqlTick ticks[];
    ArraySetAsSeries(ticks, false);

    ResetLastError();
    int filled = CopyTicks(sym, ticks, mql_flags, from_msc, (uint)count);
    if (filled < 0) {
        SendError(h);
        return;
    }

    int send_ticks = filled;
    if (send_ticks > count) {
        send_ticks = count;
    }
    SendTicksResponse(h, ticks, send_ticks);
}

void HandleCopyTicksRange(long h, const uchar &payload[], uint len) {
    int off = 0;
    string sym = "";
    long date_from = 0;
    long date_to = 0;
    uint flags = 0;

    if (!SafeUnpackStr(payload, off, len, sym) ||
        !SafeUnpackI64(payload, off, len, date_from) ||
        !SafeUnpackI64(payload, off, len, date_to) ||
        !SafeUnpackU32(payload, off, len, flags) ||
        date_from < 0 ||
        date_to < 0 ||
        date_from > date_to) {
        SendError(h);
        return;
    }

    if (!EnsureSymbolAvailable(sym)) {
        uchar e[1]; SendResponse(h, 0, e, 0); return;
    }

    uint mql_flags = COPY_TICKS_ALL;
    if (!MapCopyTicksFlags(flags, mql_flags)) {
        SendError(h);
        return;
    }

    ulong from_msc = 0;
    if (date_from > 0) {
        from_msc = (ulong)(date_from + GetServerUtcOffset((datetime)date_from)) * 1000;
    }
    ulong to_msc = 0;
    if (date_to > 0) {
        to_msc = (ulong)(date_to + GetServerUtcOffset((datetime)date_to)) * 1000;
    }

    MqlTick ticks[];
    ArraySetAsSeries(ticks, false);

    ResetLastError();
    int filled = CopyTicksRange(sym, ticks, mql_flags, from_msc, to_msc);
    if (filled < 0) {
        SendError(h);
        return;
    }

    // Cap single-frame response below MAX_PAYLOAD_SIZE (16 MiB / 52 B ~= 319k ticks);
    // status -2 signals the client to bisect the time range into smaller chunks.
    if (filled > 350000) {
        uchar e[1];
        SendResponse(h, -2, e, 0);
        return;
    }

    SendTicksResponse(h, ticks, filled);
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
    SendRatesResponse(h, rates, send_bars);
}

void HandleAccount(long h) {
    uchar data[];
    PackI64(data, AccountInfoInteger(ACCOUNT_LOGIN));
    PackI32(data, (int)AccountInfoInteger(ACCOUNT_TRADE_MODE));
    PackF64(data, (double)AccountInfoInteger(ACCOUNT_LEVERAGE));
    PackI32(data, (int)AccountInfoInteger(ACCOUNT_LIMIT_ORDERS));
    PackI32(data, (int)AccountInfoInteger(ACCOUNT_MARGIN_SO_MODE));
    PackU8(data, (uchar)(AccountInfoInteger(ACCOUNT_TRADE_ALLOWED) != 0 ? 1 : 0));
    PackU8(data, (uchar)(AccountInfoInteger(ACCOUNT_TRADE_EXPERT) != 0 ? 1 : 0));
    PackI32(data, (int)AccountInfoInteger(ACCOUNT_MARGIN_MODE));
    PackI32(data, (int)AccountInfoInteger(ACCOUNT_CURRENCY_DIGITS));
    PackU8(data, (uchar)(AccountInfoInteger(ACCOUNT_FIFO_CLOSE) != 0 ? 1 : 0));
    PackF64(data, AccountInfoDouble(ACCOUNT_BALANCE));
    PackF64(data, AccountInfoDouble(ACCOUNT_CREDIT));
    PackF64(data, AccountInfoDouble(ACCOUNT_PROFIT));
    PackF64(data, AccountInfoDouble(ACCOUNT_EQUITY));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_FREE));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_LEVEL));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_SO_CALL));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_SO_SO));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_INITIAL));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_MAINTENANCE));
    PackF64(data, AccountInfoDouble(ACCOUNT_ASSETS));
    PackF64(data, AccountInfoDouble(ACCOUNT_LIABILITIES));
    PackF64(data, AccountInfoDouble(ACCOUNT_COMMISSION_BLOCKED));
    PackStr(data, AccountInfoString(ACCOUNT_NAME));
    PackStr(data, AccountInfoString(ACCOUNT_SERVER));
    PackStr(data, AccountInfoString(ACCOUNT_CURRENCY));
    PackStr(data, AccountInfoString(ACCOUNT_COMPANY));
    SendOkData(h, data, (uint)ArraySize(data));
}
// Append the complete wide symbol payload for `sym`:
//   packed Mt5SymInfo numeric prefix (84 fields, 569 bytes)
//   + 12 length-prefixed UTF-8 strings (category .. path).
bool AppendSymbolPayload(uchar &data[], const string sym) {
    double point = SymbolInfoDouble(sym, SYMBOL_POINT);
    if (point <= 0.0) return false;
    PackU8(data, (uchar)(SymbolInfoInteger(sym, SYMBOL_CUSTOM) != 0 ? 1 : 0));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_CHART_MODE));
    PackU8(data, (uchar)(SymbolInfoInteger(sym, SYMBOL_SELECT) != 0 ? 1 : 0));
    PackU8(data, (uchar)(SymbolInfoInteger(sym, SYMBOL_VISIBLE) != 0 ? 1 : 0));
    PackI64(data, SymbolInfoInteger(sym, SYMBOL_SESSION_DEALS));
    PackI64(data, SymbolInfoInteger(sym, SYMBOL_SESSION_BUY_ORDERS));
    PackI64(data, SymbolInfoInteger(sym, SYMBOL_SESSION_SELL_ORDERS));
    PackI64(data, SymbolInfoInteger(sym, SYMBOL_VOLUME));
    PackI64(data, SymbolInfoInteger(sym, SYMBOL_VOLUMEHIGH));
    PackI64(data, SymbolInfoInteger(sym, SYMBOL_VOLUMELOW));
    PackI64(data, SymbolInfoInteger(sym, SYMBOL_TIME));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_DIGITS));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_SPREAD));
    PackU8(data, (uchar)(SymbolInfoInteger(sym, SYMBOL_SPREAD_FLOAT) != 0 ? 1 : 0));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_TICKS_BOOKDEPTH));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_TRADE_CALC_MODE));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_TRADE_MODE));
    PackI64(data, SymbolInfoInteger(sym, SYMBOL_START_TIME));
    PackI64(data, SymbolInfoInteger(sym, SYMBOL_EXPIRATION_TIME));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_TRADE_STOPS_LEVEL));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_TRADE_FREEZE_LEVEL));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_TRADE_EXEMODE));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_SWAP_MODE));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_SWAP_ROLLOVER3DAYS));
    PackU8(data, (uchar)(SymbolInfoInteger(sym, SYMBOL_MARGIN_HEDGED_USE_LEG) != 0 ? 1 : 0));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_EXPIRATION_MODE));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_FILLING_MODE));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_ORDER_MODE));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_ORDER_GTC_MODE));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_OPTION_MODE));
    PackI32(data, (int)SymbolInfoInteger(sym, SYMBOL_OPTION_RIGHT));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_BID));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_BIDHIGH));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_BIDLOW));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_ASK));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_ASKHIGH));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_ASKLOW));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_LAST));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_LASTHIGH));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_LASTLOW));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_VOLUME_REAL));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_VOLUMEHIGH_REAL));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_VOLUMELOW_REAL));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_OPTION_STRIKE));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_POINT));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_TRADE_TICK_VALUE));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_TRADE_TICK_VALUE_PROFIT));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_TRADE_TICK_VALUE_LOSS));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_TRADE_TICK_SIZE));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_TRADE_CONTRACT_SIZE));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_TRADE_ACCRUED_INTEREST));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_TRADE_FACE_VALUE));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_TRADE_LIQUIDITY_RATE));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_VOLUME_MIN));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_VOLUME_MAX));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_VOLUME_STEP));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_VOLUME_LIMIT));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SWAP_LONG));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SWAP_SHORT));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_MARGIN_INITIAL));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_MARGIN_MAINTENANCE));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_VOLUME));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_TURNOVER));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_INTEREST));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_BUY_ORDERS_VOLUME));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_SELL_ORDERS_VOLUME));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_OPEN));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_CLOSE));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_AW));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_PRICE_SETTLEMENT));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_PRICE_LIMIT_MIN));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_SESSION_PRICE_LIMIT_MAX));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_MARGIN_HEDGED));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_PRICE_CHANGE));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_PRICE_VOLATILITY));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_PRICE_THEORETICAL));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_PRICE_DELTA));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_PRICE_THETA));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_PRICE_GAMMA));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_PRICE_VEGA));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_PRICE_RHO));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_PRICE_OMEGA));
    PackF64(data, SymbolInfoDouble(sym, SYMBOL_PRICE_SENSITIVITY));
    PackF64(data, StringToDouble(SymbolInfoString(sym, SYMBOL_BASIS)));
    PackStr(data, SymbolInfoString(sym, SYMBOL_CATEGORY));
    PackStr(data, SymbolInfoString(sym, SYMBOL_CURRENCY_BASE));
    PackStr(data, SymbolInfoString(sym, SYMBOL_CURRENCY_PROFIT));
    PackStr(data, SymbolInfoString(sym, SYMBOL_CURRENCY_MARGIN));
    PackStr(data, SymbolInfoString(sym, SYMBOL_BANK));
    PackStr(data, SymbolInfoString(sym, SYMBOL_DESCRIPTION));
    PackStr(data, SymbolInfoString(sym, SYMBOL_EXCHANGE));
    PackStr(data, SymbolInfoString(sym, SYMBOL_FORMULA));
    PackStr(data, SymbolInfoString(sym, SYMBOL_ISIN));
    PackStr(data, sym);
    PackStr(data, SymbolInfoString(sym, SYMBOL_PAGE));
    PackStr(data, SymbolInfoString(sym, SYMBOL_PATH));
    return true;
}

void HandleSymbolInfoFull(long h, const uchar &payload[], uint len) {
    int off = 0;
    string sym = "";
    if (!SafeUnpackStr(payload, off, len, sym)) { SendError(h); return; }

    if (!EnsureSymbolAvailable(sym)) {
        Print("MT5Bridge: symbol '", sym, "' not available in Market Watch");
        SendError(h);
        return;
    }

    uchar data[];
    if (!AppendSymbolPayload(data, sym)) {
        Print("MT5Bridge: invalid symbol properties for '", sym, "'");
        SendError(h);
        return;
    }
    SendOkData(h, data, (uint)ArraySize(data));
}

void HandleSymbolInfoTick(long h, const uchar &payload[], uint len) {
    int off = 0;
    string sym = "";
    if (!SafeUnpackStr(payload, off, len, sym)) { SendError(h); return; }

    if (!EnsureSymbolAvailable(sym)) {
        Print("MT5Bridge: symbol '", sym, "' not available in Market Watch");
        SendError(h);
        return;
    }

    MqlTick tick;
    if (!SymbolInfoTick(sym, tick)) { SendError(h); return; }

    long offset_ms = GetServerUtcOffset((datetime)tick.time) * 1000;
    long tick_ms = (long)tick.time_msc;
    if (tick_ms <= 0) {
        tick_ms = (long)tick.time * 1000;
    }

    // Serialise as packed wire format: i64 (time_msc UTC) + 3×f64 + u64 + u32 + f64 = 52 bytes
    // (matches Mt5Tick in src/ffi.rs).
    uchar data[];
    PackI64(data, tick_ms - offset_ms);
    PackF64(data, tick.bid);
    PackF64(data, tick.ask);
    PackF64(data, tick.last);
    PackU64(data, tick.volume);
    PackU32(data, tick.flags);
    PackF64(data, tick.volume_real);
    SendOkData(h, data, (uint)ArraySize(data));
}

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

// Completed trade deals (MT5 history) in [from, to] (UTC seconds), optionally filtered by
// magic, symbol, deal ticket, or position id.
// Request layout (must match Rust client in src/client/client_impl/direct.rs):
//     i64 from, i64 to, u64 magic_filter, str symbol_filter,
//     u64 ticket_filter, u64 position_filter, i32 offset, i32 max_items
// Response: status = total matching count, payload = up to max_items 204-byte Mt5Deal records
// (layout in src/ffi.rs) starting at match index offset.
// All deal types are returned (BUY/SELL plus balance, credit, charge, correction,
// bonus, commission, interest, tax, ...). A non-zero ticket or position filter searches
// complete available deal history and ignores [from, to].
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
    if (max_items <= 0) max_items = 1000;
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
    uchar data[];
    int count = 0;
    int total_matching = 0;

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
            deal_time -= GetServerUtcOffset((datetime)deal_time);
            deal_time_msc -= GetServerUtcOffset((datetime)deal_time) * 1000;
        }

        long deal_type = HistoryDealGetInteger(ticket, DEAL_TYPE);
        long deal_entry = HistoryDealGetInteger(ticket, DEAL_ENTRY);
        long deal_reason = HistoryDealGetInteger(ticket, DEAL_REASON);

        PackU64(data, ticket);
        PackU64(data, (ulong)HistoryDealGetInteger(ticket, DEAL_ORDER));
        PackU64(data, (ulong)HistoryDealGetInteger(ticket, DEAL_POSITION_ID));
        PackI64(data, deal_time);
        PackI64(data, deal_time_msc);
        PackI32(data, (int)deal_type);
        PackI32(data, (int)deal_entry);
        PackU64(data, deal_magic);
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_VOLUME));
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_PRICE));
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_COMMISSION));
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_SWAP));
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_PROFIT));
        PackF64(data, HistoryDealGetDouble(ticket, DEAL_FEE));
        PackI32(data, (int)deal_reason);
        PackFixedString32(data, sym);
        PackFixedString32(data, HistoryDealGetString(ticket, DEAL_COMMENT));
        PackFixedString32(data, HistoryDealGetString(ticket, DEAL_EXTERNAL_ID));

        count++;
    }

    SendResponse(h, total_matching, data, (uint)ArraySize(data));
}

// Historical orders count in [from, to] (UTC seconds).
// Request layout (must match Rust client in src/client/client_impl/direct.rs):
//     i64 from_utc, i64 to_utc
// Response: status = HistoryOrdersTotal() count, no payload.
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

// Historical orders (filled, canceled, expired, rejected) in [from, to] (UTC seconds),
// optionally filtered by order ticket or position identifier.
// Request layout (must match Rust client in src/client/client_impl/direct.rs):
//     i64 from, i64 to, u64 ticket_filter, u64 position_filter, i32 max_items
// When ticket_filter or position_filter is non-zero the complete order history is searched
// and the date range is ignored.
// Response: count + count * 244-byte Mt5Order records (layout in src/ffi.rs).
void HandleHistoryOrdersGet(long h, const uchar &payload[], uint len) {
    int off = 0;
    long from_utc = 0, to_utc = 0;
    ulong ticket_filter = 0, position_filter = 0;
    int max_items = 0;
    if (!SafeUnpackI64(payload, off, len, from_utc) ||
        !SafeUnpackI64(payload, off, len, to_utc) ||
        !SafeUnpackU64(payload, off, len, ticket_filter) ||
        !SafeUnpackU64(payload, off, len, position_filter) ||
        !SafeUnpackI32(payload, off, len, max_items) ||
        to_utc < from_utc) {
        SendError(h);
        return;
    }
    if (max_items <= 0) max_items = 1000;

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

        total_matching++;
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

// ── Subscription management (protocol v5+) ──────────────────────────────────

void HandlePing(long h) {
    long server_time = (long)TimeTradeServer();
    ulong monotonic_us = GetMicrosecondCount();
    uint proto = PROTOCOL_VERSION;
    uchar data[];
    PackI64(data, server_time);
    PackU64(data, monotonic_us);
    PackU32(data, proto);
    SendOkData(h, data, (uint)ArraySize(data));
}

// ── Symbol universe discovery handlers (protocol v8+) ───────────────────────

// Returns the total number of symbols available in Market Watch.
// Response: status = total count, no payload.
void HandleSymbolsTotal(long h) {
    int total = SymbolsTotal(false);
    uchar empty[1];
    SendResponse(h, total, empty, 0);
}

// Returns a page of symbols as packed entries:
//   [u32 payload_len][wide symbol payload] repeated
// where each payload matches the CMD_SYM_INFO response (84-field Mt5SymInfo
// numeric prefix + 12 length-prefixed strings).
// Request layout (must match Rust client in src/client/client_impl/direct.rs):
//     u32 page, u32 page_size
// Response: status = total count, payload = packed entries for this page.
void HandleSymbolsGet(long h, const uchar &payload[], uint len) {
    int off = 0;
    uint page = 0, page_size = 0;
    if (!SafeUnpackU32(payload, off, len, page) ||
        !SafeUnpackU32(payload, off, len, page_size)) {
        SendError(h);
        return;
    }
    if (page_size == 0) page_size = 1000;

    int total = SymbolsTotal(false);
    uchar data[];
    int start = (int)page * (int)page_size;
    int end = MathMin(start + (int)page_size, total);
    if (start >= total) {
        uchar empty[1];
        SendResponse(h, total, empty, 0);
        return;
    }

    for (int i = start; i < end; i++) {
        string sym = SymbolName(i, false);
        if (StringLen(sym) == 0) continue;

        if (!EnsureSymbolAvailable(sym)) continue;

        uchar entry[];
        if (!AppendSymbolPayload(entry, sym)) continue;
        PackU32(data, (uint)ArraySize(entry));
        PackBytes(data, entry, ArraySize(entry));
    }

    SendResponse(h, total, data, (uint)ArraySize(data));
}

// Selects or deselects a symbol in Market Watch.
// Request layout (must match Rust client in src/client/client_impl/direct.rs):
//     str symbol, i32 enable (0 or 1)
// Response: status = 1 on success, -1 on failure.
void HandleSymbolSelect(long h, const uchar &payload[], uint len) {
    int off = 0;
    string sym = "";
    int enable = 0;
    if (!SafeUnpackStr(payload, off, len, sym) ||
        !SafeUnpackI32(payload, off, len, enable)) {
        SendError(h);
        return;
    }

    bool ok = SymbolSelect(sym, enable != 0);
    uchar empty[1];
    SendResponse(h, ok ? 1 : -1, empty, 0);
}

// ── Economic calendar handlers (protocol v9+) ────────────────────────────────

// Request layout (must match Rust client in src/client/client_impl/direct.rs):
//   u64 from, u64 to (UTC seconds)
// Response: status = total event count, payload = packed records:
//   [u64 id][i64 time][u32 country_len][country][u32 currency_len][currency]
//   [u8 importance][u32 title_len][title][f64 actual][u8 actual_present]
//   [f64 forecast][u8 forecast_present][f64 previous][u8 previous_present]
// The stream is terminated by a record with id == 0.
// NOTE (build 6283): CalendarValueHistory() signature is
//   (MqlCalendarValue&[], datetime, datetime, const string, const string)
// MqlCalendarValue exposes id/time/event_id/actual_value/forecast_value/
// prev_value on 6283. Each event is enriched via CalendarEventById() for
// name/importance/country_id, and country name/currency are resolved from
// CalendarCountries() by matching country_id.
void HandleCalendarEvents(long h, const uchar &payload[], uint len) {
    int off = 0;
    ulong from = 0, to = 0;
    if (!SafeUnpackU64(payload, off, len, from) ||
        !SafeUnpackU64(payload, off, len, to)) {
        SendError(h);
        return;
    }

    // Event values in the requested time window: id, time, actual_value,
    // forecast_value, prev_value (MqlCalendarValue exposes these on build 6283).
    MqlCalendarValue values[];
    int total = CalendarValueHistory(values, (datetime)from, (datetime)to, "", "");
    if (total < 0) {
        SendError(h);
        return;
    }

    // Country lookup table: country_id -> {name, code, currency}.
    MqlCalendarCountry countries[];
    int ctotal = CalendarCountries(countries);

    uchar data[];
    for (int i = 0; i < total; i++) {
        // Enrich each event value with metadata: name (title), importance,
        // country_id (MqlCalendarEvent exposes these on build 6283).
        MqlCalendarEvent event;
        bool have_event = CalendarEventById(values[i].event_id, event);

        // Resolve country name and currency from the country lookup table.
        string country = "";
        string currency = "";
        for (int k = 0; k < ctotal; k++) {
            if (countries[k].id == event.country_id) {
                country = countries[k].name;
                currency = countries[k].currency;
                break;
            }
        }

        PackU64(data, (ulong)values[i].id);
        PackI64(data, (long)values[i].time);
        PackStr(data, country);
        PackStr(data, currency);
        PackU8(data, (uchar)(have_event ? event.importance : 0));
        PackStr(data, have_event ? event.name : "");
        PackF64(data, values[i].HasActualValue() ? values[i].GetActualValue() : 0.0);
        PackU8(data, (uchar)(values[i].HasActualValue() ? 1 : 0));
        PackF64(data, values[i].HasForecastValue() ? values[i].GetForecastValue() : 0.0);
        PackU8(data, (uchar)(values[i].HasForecastValue() ? 1 : 0));
        PackF64(data, values[i].HasPreviousValue() ? values[i].GetPreviousValue() : 0.0);
        PackU8(data, (uchar)(values[i].HasPreviousValue() ? 1 : 0));
    }
    // End-of-stream terminator: id == 0.
    PackU64(data, 0);
    SendResponse(h, total, data, (uint)ArraySize(data));
}

// Returns the countries that have calendar events. build 6283 exposes
// CalendarCountries() which returns MqlCalendarCountry[] with real name/code/
// currency/currency_symbol/url_name fields.
// Response: status = country count, payload = per country:
//   [u32 name_len][name][u32 code_len][code][u32 currency_len][currency]
//   [u32 currency_symbol_len][currency_symbol][u32 url_name_len][url_name],
// terminated by name_len == 0.
void HandleCalendarCountries(long h) {
    MqlCalendarCountry countries[];
    int total = CalendarCountries(countries);
    if (total < 0) {
        SendError(h);
        return;
    }

    uchar data[];
    for (int i = 0; i < total; i++) {
        PackStr(data, countries[i].name);
        PackStr(data, countries[i].code);
        PackStr(data, countries[i].currency);
        PackStr(data, countries[i].currency_symbol);
        PackStr(data, countries[i].url_name);
    }
    PackU32(data, 0); // end-of-stream terminator (empty name)
    SendResponse(h, total, data, (uint)ArraySize(data));
}

// Returns bridge-side statistics. The DLL tracks the actual counters
// (uptime, requests, drops, queue depth) and packs an Mt5Stats struct;
// this EA handler exists for protocol completeness and returns the
// negotiated protocol version as status.
void HandleStats(long h) {
    uchar data[];
    PackU32(data, PROTOCOL_VERSION);
    SendOkData(h, data, (uint)ArraySize(data));
}

void HandleTerminalInfo(long h) {
    uchar data[];
    PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_COMMUNITY_ACCOUNT) != 0 ? 1 : 0));
    PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_COMMUNITY_CONNECTION) != 0 ? 1 : 0));
    PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_CONNECTED) != 0 ? 1 : 0));
    PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_DLLS_ALLOWED) != 0 ? 1 : 0));
    PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_TRADE_ALLOWED) != 0 ? 1 : 0));
    PackU8(data, (uchar)(MQLInfoInteger(MQL_TRADE_ALLOWED) == 0 ? 1 : 0));
    PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_EMAIL_ENABLED) != 0 ? 1 : 0));
    PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_FTP_ENABLED) != 0 ? 1 : 0));
    PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_NOTIFICATIONS_ENABLED) != 0 ? 1 : 0));
    PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_MQID) != 0 ? 1 : 0));
    PackI32(data, (int)TerminalInfoInteger(TERMINAL_BUILD));
    PackI32(data, (int)TerminalInfoInteger(TERMINAL_MAXBARS));
    PackI32(data, (int)TerminalInfoInteger(TERMINAL_CODEPAGE));
    PackI64(data, TerminalInfoInteger(TERMINAL_PING_LAST));
    PackF64(data, TerminalInfoDouble(TERMINAL_COMMUNITY_BALANCE));
    PackF64(data, TerminalInfoDouble(TERMINAL_RETRANSMISSION));
    PackStr(data, TerminalInfoString(TERMINAL_COMPANY));
    PackStr(data, TerminalInfoString(TERMINAL_NAME));
    PackStr(data, TerminalInfoString(TERMINAL_LANGUAGE));
    PackStr(data, TerminalInfoString(TERMINAL_PATH));
    PackStr(data, TerminalInfoString(TERMINAL_DATA_PATH));
    PackStr(data, TerminalInfoString(TERMINAL_COMMONDATA_PATH));
    PackStr(data, ServerTimeConventionName());
    PackI32(data, (int)GetServerUtcOffset(TimeTradeServer()));
    PackU8(data, (uchar)(InpConvertToUTC ? 1 : 0));
    SendOkData(h, data, (uint)ArraySize(data));
}

// ── Version (protocol v9) ─────────────────────────────────────────────────────

// Returns terminal version, build number, and release date.
// Response payload (matches Rust client in src/client/client_impl/direct.rs):
//   [i32 build][i32 mql_build][u32 release_date_len][release_date bytes]
void HandleVersion(long h) {
    uchar data[];
    int build = (int)TerminalInfoInteger(TERMINAL_BUILD);
    PackI32(data, build);          // build (TERMINAL_BUILD)
    PackI32(data, build);          // mql_build (same as terminal build)
    string release_date = TimeToString(__DATE__);  // release date (__DATE__)
    PackStr(data, release_date);   // release date (__DATE__)
    SendOkData(h, data, (uint)ArraySize(data));
}

// ── Request dispatcher ────────────────────────────────────────────────────────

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
        case CMD_SHUTDOWN:          HandleShutdown(h); return false;  /* disconnect */
        case CMD_RATES:             HandleCopyRates(h, payload, pay_len);         break;
        case CMD_ACCOUNT:           HandleAccount(h);                             break;
        case CMD_ORDER_SEND:        HandleOrderSend(h, payload, pay_len);         break;
        case CMD_ORDER_CLOSE:       HandleOrderClose(h, payload, pay_len);        break;
        case CMD_ORDER_MODIFY:      HandleOrderModify(h, payload, pay_len);       break;
        case CMD_SYM_TICK:          HandleSymbolInfoTick(h, payload, pay_len);    break;
        case CMD_SYM_INFO:          HandleSymbolInfoFull(h, payload, pay_len);    break;
        case CMD_POSITIONS_GET:     HandlePositionsGet(h, payload, pay_len);     break;
        case CMD_ORDERS_GET:        HandleOrdersGet(h, payload, pay_len);        break;
        case CMD_DEALS_GET:         HandleDealsGet(h, payload, pay_len);         break;
        case CMD_HISTORY_ORDERS_TOTAL: HandleHistoryOrdersTotal(h, payload, pay_len); break;
        case CMD_HISTORY_ORDERS_GET: HandleHistoryOrdersGet(h, payload, pay_len);   break;
        case CMD_SUBSCRIBE_TICKS:   HandleSubscribeTicks(h, payload, pay_len);   break;
        case CMD_UNSUBSCRIBE_TICKS: HandleUnsubscribeTicks(h, payload, pay_len); break;
        case CMD_SUBSCRIBE_TRADE:   HandleSubscribeTrade(h);                     break;
        case CMD_UNSUBSCRIBE_TRADE: HandleUnsubscribeTrade(h);                   break;
        case CMD_SUBSCRIBE_BOOK:    HandleSubscribeBook(h, payload, pay_len);    break;
        case CMD_UNSUBSCRIBE_BOOK:  HandleUnsubscribeBook(h, payload, pay_len);  break;
        case CMD_SUBSCRIBE_BARS:    HandleSubscribeBars(h, payload, pay_len);    break;
        case CMD_UNSUBSCRIBE_BARS:  HandleUnsubscribeBars(h, payload, pay_len);  break;
        case CMD_PING:              HandlePing(h);                               break;
        case CMD_SYMBOLS_TOTAL:     HandleSymbolsTotal(h);                       break;
        case CMD_SYMBOLS_GET:       HandleSymbolsGet(h, payload, pay_len);       break;
        case CMD_SYMBOL_SELECT:     HandleSymbolSelect(h, payload, pay_len);     break;
        case CMD_CALENDAR_EVENTS:   HandleCalendarEvents(h, payload, pay_len);   break;
        case CMD_CALENDAR_COUNTRIES: HandleCalendarCountries(h);                break;
        case CMD_STATS:              HandleStats(h);                             break;
        case CMD_TERMINAL_INFO:      HandleTerminalInfo(h);                      break;
        case CMD_VERSION:            HandleVersion(h);                           break;
        case CMD_RATES_FROM:         HandleCopyRatesFrom(h, payload, pay_len);   break;
        case CMD_RATES_FROM_POS:     HandleCopyRatesFromPos(h, payload, pay_len); break;
        case CMD_TICKS_FROM:         HandleCopyTicksFrom(h, payload, pay_len);    break;
        case CMD_TICKS_RANGE:        HandleCopyTicksRange(h, payload, pay_len);   break;
        default:
            Print("MT5Bridge: unknown cmd=", cmd, " req_id=", g_current_req_id);
            SendError(h);
            break;
    }
    return true;
}

// Helper to create the named pipe server with an explicit Win32 Security Descriptor.
// Fails closed if SDDL conversion is enabled but fails.
