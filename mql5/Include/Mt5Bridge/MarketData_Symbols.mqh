//+------------------------------------------------------------------+
//| MarketData_Symbols.mqh                                           |
//| MT5 Bridge — symbol payload builder.                             |
//+------------------------------------------------------------------+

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
void HandleSymbolsTotal(long h) {
    int total = SymbolsTotal(false);
    uchar empty[1];
    SendResponse(h, total, empty, 0);
}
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
