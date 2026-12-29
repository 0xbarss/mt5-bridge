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

    // Pre-allocate exact buffer: 52 bytes per tick (i64 + 3*f64 + u64 + u32 + f64).
    // Avoids O(n^2) ArrayResize copying from per-tick Pack* calls.
    int data_size = send_ticks * 52;
    uchar data[];
    ArrayResize(data, data_size);

    // Compute UTC offset once (constant within a single batch).
    long offset_ms = 0;
    if (InpConvertToUTC && send_ticks > 0) {
        offset_ms = GetServerUtcOffset((datetime)ticks[0].time) * 1000;
    }

    int offset = 0;
    for (int i = 0; i < send_ticks; i++) {
        long tick_ms = (long)ticks[i].time_msc;
        if (tick_ms <= 0) {
            tick_ms = (long)ticks[i].time * 1000;
        }
        long utc_ms = tick_ms - offset_ms;

        // Pack i64 time_msc (8 bytes, little-endian)
        data[offset]     = (uchar)( utc_ms        & 0xFF);
        data[offset + 1] = (uchar)((utc_ms >> 8)  & 0xFF);
        data[offset + 2] = (uchar)((utc_ms >> 16) & 0xFF);
        data[offset + 3] = (uchar)((utc_ms >> 24) & 0xFF);
        data[offset + 4] = (uchar)((utc_ms >> 32) & 0xFF);
        data[offset + 5] = (uchar)((utc_ms >> 40) & 0xFF);
        data[offset + 6] = (uchar)((utc_ms >> 48) & 0xFF);
        data[offset + 7] = (uchar)((utc_ms >> 56) & 0xFF);
        offset += 8;

        // Pack f64 bid
        DoubleBytes db; db.v = ticks[i].bid;
        uchar tmp[8];
        StructToCharArray(db, tmp);
        ArrayCopy(data, tmp, offset, 0, 8);
        offset += 8;

        // Pack f64 ask
        db.v = ticks[i].ask;
        StructToCharArray(db, tmp);
        ArrayCopy(data, tmp, offset, 0, 8);
        offset += 8;

        // Pack f64 last
        db.v = ticks[i].last;
        StructToCharArray(db, tmp);
        ArrayCopy(data, tmp, offset, 0, 8);
        offset += 8;

        // Pack u64 volume (8 bytes, little-endian)
        ulong vol = ticks[i].volume;
        data[offset]     = (uchar)( vol        & 0xFF);
        data[offset + 1] = (uchar)((vol >> 8)  & 0xFF);
        data[offset + 2] = (uchar)((vol >> 16) & 0xFF);
        data[offset + 3] = (uchar)((vol >> 24) & 0xFF);
        data[offset + 4] = (uchar)((vol >> 32) & 0xFF);
        data[offset + 5] = (uchar)((vol >> 40) & 0xFF);
        data[offset + 6] = (uchar)((vol >> 48) & 0xFF);
        data[offset + 7] = (uchar)((vol >> 56) & 0xFF);
        offset += 8;

        // Pack u32 flags (4 bytes, little-endian)
        uint flags = ticks[i].flags;
        data[offset]   = (uchar)( flags       & 0xFF);
        data[offset+1] = (uchar)((flags >> 8)  & 0xFF);
        data[offset+2] = (uchar)((flags >> 16) & 0xFF);
        data[offset+3] = (uchar)((flags >> 24) & 0xFF);
        offset += 4;

        // Pack f64 volume_real
        db.v = ticks[i].volume_real;
        StructToCharArray(db, tmp);
        ArrayCopy(data, tmp, offset, 0, 8);
        offset += 8;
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
// Copies at most max_ticks starting at from_msc, so memory use does not grow with
// the size of the history. Retries while the terminal is still loading ticks.
int CopyTicksBounded(const string sym, MqlTick &ticks[], uint mql_flags,
                     ulong from_msc, uint max_ticks) {
    // from = 0 would make CopyTicks return the latest ticks instead of the oldest.
    ulong start_msc = (from_msc > 0) ? from_msc : 1;
    int filled = -1;
    for (int attempt = 0; attempt < 3; attempt++) {
        ResetLastError();
        filled = CopyTicks(sym, ticks, mql_flags, start_msc, max_ticks);
        if (filled >= 0) return filled;
        Sleep(500);
    }
    Print("MT5Bridge: CopyTicks failed for ", sym, ", error ", GetLastError());
    return filled;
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

    // CopyTicksRange takes milliseconds; to_msc = 0 means up to the last tick.
    ulong from_msc = 0;
    if (date_from > 0) {
        from_msc = (ulong)(date_from + GetServerUtcOffset((datetime)date_from)) * 1000;
    }

    MqlTick ticks[];
    ArraySetAsSeries(ticks, false);

    // One more than the frame limit is enough to detect an oversized request.
    uint max_ticks = (uint)MathMin(count, 1201);
    int filled = CopyTicksBounded(sym, ticks, mql_flags, from_msc, max_ticks);

    if (filled < 0) {
        SendError(h);
        return;
    }



    // Truncate to requested count (copy_ticks_from semantics)
    int send_ticks = (filled > count) ? count : filled;

    // The frame limit applies to what is sent, not to what is available.
    if (send_ticks > 1200) {
        uchar e[1];
        SendResponse(h, -2, e, 0);
        return;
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

    int filled = CopyTicksBounded(sym, ticks, mql_flags, from_msc, 1201);
    // Drop ticks past the end of the range (to_msc = 0 means no upper bound).
    while (to_msc > 0 && filled > 0 && (ulong)ticks[filled - 1].time_msc > to_msc) {
        filled--;
    }

    if (filled < 0) {
        SendError(h);
        return;
    }

    // Cap single-frame response below Wine's ~64KB named pipe write buffer limit
    // (~1260 ticks @ 52 B/tick). status -2 signals the client to bisect the time
    // range into smaller chunks (client-side copy_ticks_range bisection).
    if (filled > 1200) {
        uchar e[1];
        SendResponse(h, -2, e, 0);
        return;
    }

    SendTicksResponse(h, ticks, filled);
}
