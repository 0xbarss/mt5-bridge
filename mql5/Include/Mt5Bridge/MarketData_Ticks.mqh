//+------------------------------------------------------------------+
//| MarketData_Ticks.mqh                                             |
//| MT5 Bridge — ticks response builders.                            |
//+------------------------------------------------------------------+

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
