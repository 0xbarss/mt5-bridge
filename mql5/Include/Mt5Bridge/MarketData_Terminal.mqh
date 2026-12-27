//+------------------------------------------------------------------+
//| MarketData_Terminal.mqh                                          |
//| MT5 Bridge — terminal info handler.                              |
//+------------------------------------------------------------------+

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
void HandleStats(long h) {
    uchar data[];
    // Pack the full Mt5Stats wire layout (64 bytes, little-endian) to match
    // src/ffi.rs::Mt5Stats field order:
    //   u64 uptime_secs; u64 requests_total; u64 tick_drops; u64 trade_drops;
    //   u64 book_drops; u64 bar_drops; u32 tick_queue_depth; u32 trade_queue_depth;
    //   i32 last_error; u32 protocol.
    // Client-connection uptime, request totals, book/bar drops and last error are
    // client-side Rust metrics and are not tracked by the EA, so they are zero here.
    PackU64(data, 0);                              // uptime_secs
    PackU64(data, 0);                              // requests_total
    PackU64(data, g_ticks_dropped_total);          // tick_drops
    PackU64(data, g_trades_dropped_total);         // trade_drops
    PackU64(data, 0);                              // book_drops
    PackU64(data, 0);                              // bar_drops
    PackU32(data, (uint)g_tick_queue_count);       // tick_queue_depth
    PackU32(data, (uint)g_trade_queue_count);      // trade_queue_depth
    PackI32(data, 0);                              // last_error
    PackU32(data, PROTOCOL_VERSION);               // protocol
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
void HandleVersion(long h) {
    uchar data[];
    int build = (int)TerminalInfoInteger(TERMINAL_BUILD);
    PackI32(data, build);          // build (TERMINAL_BUILD)
    PackI32(data, build);          // mql_build (same as terminal build)
    string release_date = TimeToString(__DATE__);  // release date (__DATE__)
    PackStr(data, release_date);   // release date (__DATE__)
    SendOkData(h, data, (uint)ArraySize(data));
}
