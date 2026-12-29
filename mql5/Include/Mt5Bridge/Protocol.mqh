//+------------------------------------------------------------------+
//| Protocol.mqh                                                     |
//| MT5 Bridge — Protocol                                            |
//+------------------------------------------------------------------+

struct SECURITY_ATTRIBUTES {
    uint   nLength;
    uint   _padding;
    long   lpSecurityDescriptor;
    int    bInheritHandle;
    int    _padding2;
};

//---- Require DLL imports (advapi32, kernel32) to be enabled in MT5 settings.
#import "advapi32.dll"
bool ConvertStringSecurityDescriptorToSecurityDescriptorW(
    string  StringSecurityDescriptor,
    uint    StringSDRevision,
    long   &SecurityDescriptor,
    uint   &SecurityDescriptorSize
);
#import

#import "winmm.dll"
uint  timeBeginPeriod(uint uPeriod);
uint  timeEndPeriod(uint uPeriod);
#import

#import "kernel32.dll"
long  CreateFileW(string lpFileName,
                  uint   dwDesiredAccess,
                  uint   dwShareMode,
                  long   lpSecurityAttributes,
                  uint   dwCreationDisposition,
                  uint   dwFlagsAndAttributes,
                  long   hTemplateFile);
long  CreateNamedPipeW(string name,
                       uint   dwOpenMode,
                       uint   dwPipeMode,
                       uint   nMaxInstances,
                       uint   nOutBufferSize,
                       uint   nInBufferSize,
                       uint   nDefaultTimeOut,
                       SECURITY_ATTRIBUTES &lpSecurityAttributes);
bool  ConnectNamedPipe(long hPipe, long lpOverlapped);
bool  DisconnectNamedPipe(long hPipe);
bool  ReadFile(long hFile, uchar &buf[], uint toRead,
               uint &bytesRead, long lpOverlapped);
bool  WriteFile(long hFile, const uchar &buf[], uint toWrite,
                uint &bytesWritten, long lpOverlapped);
bool  CloseHandle(long hObject);
bool  FlushFileBuffers(long hFile);
bool  PeekNamedPipe(long hPipe, uchar &buf[], uint bufSize,
                    uint &bytesRead, uint &totalAvail,
                    uint &bytesLeft);
// NOTE: GetLastError() is intentionally NOT imported — MQL5's built-in function
// of the same name shadows any kernel32 import, always returning MQL5 error
// codes (0 = no error) instead of Windows system error codes.
bool  SetNamedPipeHandleState(long hPipe, uint &lpMode,
                              long lpMaxCollectionCount,
                              long lpCollectDataTimeout);
long  LocalFree(long hMem);
// Named event used to ask an already-running bridge instance to release the
// pipe so a freshly started instance (e.g. from the headless startup config)
// can take over with its new inputs.
long  CreateEventW(SECURITY_ATTRIBUTES &lpEventAttributes, int bManualReset,
                   int bInitialState, string lpName);
long  OpenEventW(uint dwDesiredAccess, int bInheritHandle, string lpName);
bool  SetEvent(long hEvent);
bool  ResetEvent(long hEvent);
uint  WaitForSingleObject(long hHandle, uint dwMilliseconds);
int   QueryPerformanceCounter(long &lpPerformanceCount);
int   QueryPerformanceFrequency(long &lpFrequency);
#import

//---- Constants
#define PIPE_ACCESS_DUPLEX      3
#define PIPE_TYPE_BYTE          0
#define PIPE_READMODE_BYTE      0
#define PIPE_WAIT               0
#define PIPE_NOWAIT             1
#define PIPE_UNLIMITED_INSTANCES 255
#define PIPE_REJECT_REMOTE_CLIENTS 0x00000008
// INVALID_HANDLE is a built-in MQL5 constant (-1); no redefinition needed.
#define ERROR_BROKEN_PIPE       109
#define WAIT_OBJECT_0           0
#define TIMER_INTERVAL_MS       50
#define MAX_PAYLOAD_SIZE        16777216 // 16 MB payload upper bound
// Wire protocol handshake version.
#define PROTOCOL_VERSION        11
#define WIRE_ID_LEN             13       // length of the hashed client-order-id token in comments

//---- Packet kinds (protocol v5+)
#define PKT_REQUEST       0
#define PKT_RESPONSE      1
#define PKT_EVENT         2

//---- Event kinds (protocol v5+)
#define EVENT_TICK        1
#define EVENT_TRADE       2
#define EVENT_BOOK        3
#define EVENT_BAR         4

//---- Wire transaction types (protocol v6+)
#define WTX_OTHER         0
#define WTX_DEAL_ADD      1
#define WTX_ORDER_ADD     2
#define WTX_ORDER_DELETE  3
#define WTX_ORDER_UPDATE  4
#define WTX_POSITION      5
#define WTX_REQUEST       6

//---- Wire level modification modes
#define WIRE_LEVEL_KEEP   0
#define WIRE_LEVEL_CLEAR  1
#define WIRE_LEVEL_SET    2

//---- Protocol commands
#define CMD_INIT              1
#define CMD_SHUTDOWN          2
#define CMD_RATES             3
#define CMD_ACCOUNT           4
#define CMD_ORDER_SEND        5
#define CMD_ORDER_CLOSE       6
#define CMD_ORDER_MODIFY      7
#define CMD_SYM_TICK          8
#define CMD_SYM_INFO          9
#define CMD_POSITIONS_GET     10
#define CMD_ORDERS_GET        11
#define CMD_DEALS_GET         12
#define CMD_SUBSCRIBE_TICKS   13
#define CMD_UNSUBSCRIBE_TICKS 14
#define CMD_SUBSCRIBE_TRADE   15
#define CMD_UNSUBSCRIBE_TRADE 16
#define CMD_SUBSCRIBE_BOOK    17
#define CMD_UNSUBSCRIBE_BOOK  18
#define CMD_SUBSCRIBE_BARS    19
#define CMD_UNSUBSCRIBE_BARS  20
#define CMD_PING              21
#define CMD_SYMBOLS_TOTAL     22
#define CMD_SYMBOLS_GET       23
#define CMD_SYMBOL_SELECT     24
#define CMD_CALENDAR_EVENTS   25
#define CMD_CALENDAR_COUNTRIES 26
#define CMD_STATS             27
#define CMD_TERMINAL_INFO     28
#define CMD_RATES_FROM        29
#define CMD_RATES_FROM_POS    30
#define CMD_TICKS_FROM        31
#define CMD_TICKS_RANGE       32
#define CMD_HISTORY_ORDERS_TOTAL 33
#define CMD_HISTORY_ORDERS_GET 34
#define CMD_VERSION              35
#define CMD_ORDER_CHECK          36
#define CMD_ORDER_CALC_MARGIN    37
#define CMD_ORDER_CALC_PROFIT    38
#define CMD_ORDER_SEND_BATCH     39
#define CMD_BOOK_GET             40
#define CMD_KILL_SWITCH          41
#define CMD_ORDER_CLOSE_BY       42

// Capability bitmask advertised by the EA in the CMD_INIT success response.
// Each bit indicates support for an optional protocol feature.
#define CAP_ORDER_CHECK          1  // CMD_ORDER_CHECK (36)
#define CAP_ORDER_CALC           2  // CMD_ORDER_CALC_MARGIN (37), CMD_ORDER_CALC_PROFIT (38)
#define CAP_BATCH                4  // CMD_ORDER_SEND_BATCH (39)
#define CAP_BOOK_GET             8  // CMD_BOOK_GET (40)
#define CAP_KILL_SWITCH         16  // CMD_KILL_SWITCH (41) runtime kill switch
#define CAP_CLOSE_BY            32  // CMD_ORDER_CLOSE_BY (42) / position_by
#define CAP_TRADE_FIELDS_V2     64  // Extended order_send trailing fields
#define CAP_EXTENDED_IDEMPOTENCY 128 // Canonical full-request fingerprint on idempotent resends
#define CAP_SPLIT_PIPE          256  // Optional MQL5 Service command pipe on <pipe>_cmd

// Request-header status flag (header bytes 8-11): order_send_async is
// fire-and-forget; the EA replies through the trade-event stream instead of
// on the pipe and the caller correlates the fill out of band.
#define PIPE_FLAG_ORDER_ASYNC   1

#define SUPPORTED_CAPABILITIES  (CAP_ORDER_CHECK | CAP_ORDER_CALC | CAP_BATCH | CAP_BOOK_GET | CAP_KILL_SWITCH | CAP_CLOSE_BY | CAP_TRADE_FIELDS_V2 | CAP_EXTENDED_IDEMPOTENCY)

#define EVENT_OPEN_SYNC        0x00100000 // SYNCHRONIZE access for OpenEventW

string CommandPipeName() { return InpPipeName + "_cmd"; }
string WakeEventName()   { return "mt5bridge_cmd_event_" + InpPipeName; }

// Create a named Win32 event, optionally protected by an SDDL descriptor.
long CreateNamedEvent(const bool manual_reset, const bool initial_state,
                      const string name, const string sddl) {
    SECURITY_ATTRIBUTES sa;
    sa.nLength = sizeof(SECURITY_ATTRIBUTES);
    sa._padding = 0;
    sa.lpSecurityDescriptor = 0;
    sa.bInheritHandle = 0;
    sa._padding2 = 0;

    long pSD = 0;
    uint sdSize = 0;
    if (StringLen(sddl) > 0) {
        if (!ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl, 1 /* SDDL_REVISION_1 */, pSD, sdSize) || pSD == 0) {
            Print("MT5Bridge: FATAL — ConvertStringSecurityDescriptor failed for event; failing closed");
            return 0;
        }
        sa.lpSecurityDescriptor = pSD;
    }

    long h = CreateEventW(sa, manual_reset ? 1 : 0, initial_state ? 1 : 0, name);
    if (pSD != 0) LocalFree(pSD);
    return h;
}

// The split command pipe is available when the service has created its wake event.
bool SplitPipeAvailable() {
    long h = OpenEventW(EVENT_OPEN_SYNC, 0, WakeEventName());
    if (h == 0) return false;
    CloseHandle(h);
    return true;
}

uint AdvertisedCapabilities() {
    uint caps = SUPPORTED_CAPABILITIES;
#ifndef MT5BRIDGE_SERVICE
    if (SplitPipeAvailable()) caps |= CAP_SPLIT_PIPE;
#endif
    return caps;
}

enum ENUM_SERVER_TIME_CONVENTION {
    SERVER_TIME_FIXED = 0,
    SERVER_TIME_NEW_YORK_DST = 1,
    SERVER_TIME_EUROPE_DST = 2
};


// Ensure symbol is available in Market Watch, respecting InpAutoSelectSymbols
bool EnsureSymbolAvailable(string sym) {
    if (SymbolInfoInteger(sym, SYMBOL_SELECT) != 0)
        return true;
    if (InpAutoSelectSymbols)
        return SymbolSelect(sym, true);
    Print("MT5Bridge: symbol '", sym, "' is not in Market Watch and InpAutoSelectSymbols is disabled");
    return false;
}

// Automatically select the broker-supported order filling mode for a symbol
ENUM_ORDER_TYPE_FILLING GetSymbolFillingMode(string sym) {
    uint filling = (uint)SymbolInfoInteger(sym, SYMBOL_FILLING_MODE);
    if ((filling & SYMBOL_FILLING_FOK) != 0)
        return ORDER_FILLING_FOK;
    if ((filling & SYMBOL_FILLING_IOC) != 0)
        return ORDER_FILLING_IOC;
    // Fallback based on trade execution mode when SYMBOL_FILLING_MODE reports 0
    long exec = SymbolInfoInteger(sym, SYMBOL_TRADE_EXEMODE);
    if (exec == SYMBOL_TRADE_EXECUTION_MARKET || exec == SYMBOL_TRADE_EXECUTION_INSTANT) {
        return ORDER_FILLING_IOC;
    }
    return ORDER_FILLING_RETURN;
}

// Rounding direction for SnapToTick. Stops are snapped in the protective
// direction so they are never closer to the market than requested.
enum SnapDirection {
    SNAP_NEAREST = 0,
    SNAP_DOWN    = -1,
    SNAP_UP      = 1,
};

// Snap a price level to the broker's tick grid.
//
// Rounding table (market below/above is implied by the level):
//   buy  stop-loss   -> down   (a lower SL is never closer to the market)
//   sell stop-loss   -> up     (a higher SL is never closer)
//   sell take-profit -> down   (a lower TP is never closer)
//   buy  take-profit -> up     (a higher TP is never closer)
//   entry/limit price -> nearest (unchanged legacy behaviour)
//
// Computed stops (ATR trails, R-multiple ladders, breakout levels) are pure
// floating-point values that frequently do not land exactly on a tick multiple.
// Rejecting them outright can leave positions without a valid SL/TP, so levels
// are snapped before tick-size validation and stops-level checks.
double SnapToTick(const double value, const double tick_size, const int digits,
                  const SnapDirection direction = SNAP_NEAREST) {
    if (value <= 0.0) return value;
    double snapped = value;
    if (tick_size > 0.0) {
        const double steps = value / tick_size;
        if (direction == SNAP_DOWN)
            snapped = MathFloor(steps) * tick_size;
        else if (direction == SNAP_UP)
            snapped = MathCeil(steps) * tick_size;
        else
            snapped = MathRound(steps) * tick_size;
    }
    return NormalizeDouble(snapped, digits);
}

// True for the order types whose stop-loss sits below the market.
bool IsBuySideOrder(const ENUM_ORDER_TYPE type) {
    return type == ORDER_TYPE_BUY || type == ORDER_TYPE_BUY_LIMIT || type == ORDER_TYPE_BUY_STOP || type == ORDER_TYPE_BUY_STOP_LIMIT;
}
// ── I/O helpers ─────────────────────────────────────────────────────────────

bool PipeReadExact(long h, uchar &out[], uint need) {
    ArrayResize(out, need);
    uint offset = 0;
    while (offset < need) {
        uchar chunk[];
        ArrayResize(chunk, need - offset);
        uint got = 0;
        if (!ReadFile(h, chunk, need - offset, got, 0) || got == 0) return false;
        ArrayCopy(out, chunk, offset, 0, got);
        offset += got;
    }
    return true;
}

uchar g_pipe_write_chunk[];
uchar g_tx_frame[];

bool PipeWriteExact(long h, const uchar &data[], uint len) {
    uint offset = 0;
    ulong start_us = GetMicrosecondCount();
    while (offset < len) {
        uint written = 0;
        bool ok = false;
        if (offset == 0) {
            ok = WriteFile(h, data, len, written, 0);
        } else {
            uint chunk_len = len - offset;
            if (ArraySize(g_pipe_write_chunk) < (int)chunk_len) {
                ArrayResize(g_pipe_write_chunk, (int)chunk_len);
            }
            ArrayCopy(g_pipe_write_chunk, data, 0, offset, chunk_len);
            ok = WriteFile(h, g_pipe_write_chunk, chunk_len, written, 0);
        }
        if (ok && written > 0) {
            offset += written;
        } else {
            // Buffer full or client not reading: time out after 1000ms (1,000,000 us) to avoid freezing chart thread
            if (GetMicrosecondCount() - start_us > 1000000) {
                Print("MT5Bridge: PipeWriteExact timed out (1000ms) on pipe=", h, ", pipe congested or client unresponsive");
                return false;
            }
            Sleep(1);
        }
    }
    return true;
}

// ── Binary unpack helpers (bounds-checked) ───────────────────────────────────

uint UnpackU32(const uchar &b[], int off) {
    return (uint)b[off]
         | ((uint)b[off+1] << 8)
         | ((uint)b[off+2] << 16)
         | ((uint)b[off+3] << 24);
}

int UnpackI32(const uchar &b[], int off) { return (int)UnpackU32(b, off); }

long UnpackI64(const uchar &b[], int off) {
    ulong lo = (ulong)UnpackU32(b, off);
    ulong hi = (ulong)UnpackU32(b, off + 4);
    return (long)(lo | (hi << 32));
}

ulong UnpackU64(const uchar &b[], int off) {
    ulong lo = (ulong)UnpackU32(b, off);
    ulong hi = (ulong)UnpackU32(b, off + 4);
    return lo | (hi << 32);
}

// Reinterpret 8 bytes as IEEE-754 double via a struct.
struct DoubleBytes { double v; };
double UnpackF64(const uchar &b[], int off) {
    uchar tmp[8];
    ArrayCopy(tmp, b, 0, off, 8);
    DoubleBytes db;
    CharArrayToStruct(db, tmp);
    return db.v;
}

bool SafeUnpackU32(const uchar &b[], int &off, uint total_len, uint &val) {
    if ((uint)off + 4 > total_len || (uint)off + 4 > (uint)ArraySize(b)) return false;
    val = UnpackU32(b, off);
    off += 4;
    return true;
}

bool SafeUnpackI32(const uchar &b[], int &off, uint total_len, int &val) {
    uint u = 0;
    if (!SafeUnpackU32(b, off, total_len, u)) return false;
    val = (int)u;
    return true;
}

bool SafeUnpackI64(const uchar &b[], int &off, uint total_len, long &val) {
    if ((uint)off + 8 > total_len || (uint)off + 8 > (uint)ArraySize(b)) return false;
    val = UnpackI64(b, off);
    off += 8;
    return true;
}

bool SafeUnpackU64(const uchar &b[], int &off, uint total_len, ulong &val) {
    long l = 0;
    if (!SafeUnpackI64(b, off, total_len, l)) return false;
    val = (ulong)l;
    return true;
}

bool SafeUnpackF64(const uchar &b[], int &off, uint total_len, double &val) {
    if ((uint)off + 8 > total_len || (uint)off + 8 > (uint)ArraySize(b)) return false;
    val = UnpackF64(b, off);
    off += 8;
    return true;
}

bool SafeUnpackU8(const uchar &b[], int &off, uint total_len, uchar &val) {
    if ((uint)off + 1 > total_len || (uint)off + 1 > (uint)ArraySize(b)) return false;
    val = b[off];
    off += 1;
    return true;
}

bool SafeUnpackU16(const uchar &b[], int &off, uint total_len, ushort &val) {
    if ((uint)off + 2 > total_len || (uint)off + 2 > (uint)ArraySize(b)) return false;
    val = (ushort)((uint)b[off] | ((uint)b[off + 1] << 8));
    off += 2;
    return true;
}

// Unpack length-prefixed UTF-8 string with strict bounds verification.
bool SafeUnpackStr(const uchar &b[], int &off, uint total_len, string &s) {
    uint str_len = 0;
    if (!SafeUnpackU32(b, off, total_len, str_len)) return false;
    if (str_len == 0) {
        s = "";
        return true;
    }
    if ((uint)off + str_len > total_len || (uint)off + str_len > (uint)ArraySize(b)) return false;
    s = CharArrayToString(b, off, (int)str_len, CP_UTF8);
    off += (int)str_len;
    return true;
}

// ── Binary pack helpers ──────────────────────────────────────────────────────

void PackU8(uchar &b[], uchar v) {
    int n = ArraySize(b); ArrayResize(b, n + 1);
    b[n] = v;
}

void PackU16(uchar &b[], ushort v) {
    int n = ArraySize(b); ArrayResize(b, n + 2);
    b[n]     = (uchar)(v & 0xFF);
    b[n + 1] = (uchar)((v >> 8) & 0xFF);
}

void PackI32(uchar &b[], int v) {
    int n = ArraySize(b); ArrayResize(b, n + 4);
    b[n]   = (uchar)(v & 0xFF);
    b[n+1] = (uchar)((v >> 8)  & 0xFF);
    b[n+2] = (uchar)((v >> 16) & 0xFF);
    b[n+3] = (uchar)((v >> 24) & 0xFF);
}

void PackU32(uchar &b[], uint v) {
    int n = ArraySize(b); ArrayResize(b, n + 4);
    b[n]   = (uchar)(v & 0xFF);
    b[n+1] = (uchar)((v >> 8)  & 0xFF);
    b[n+2] = (uchar)((v >> 16) & 0xFF);
    b[n+3] = (uchar)((v >> 24) & 0xFF);
}

void PackI64(uchar &b[], long v) {
    PackI32(b, (int)(v & 0xFFFFFFFF));
    PackI32(b, (int)((ulong)v >> 32));
}

void PackU64(uchar &b[], ulong v) { PackI64(b, (long)v); }

// Pack a NUL-padded, fixed-size (32 byte) string field.
void PackFixedString32(uchar &data[], const string s) {
    int cur_len = ArraySize(data);
    ArrayResize(data, cur_len + 32);
    ArrayFill(data, cur_len, 32, 0);
    StringToCharArray(s, data, cur_len, 31);
}

void PackF64(uchar &b[], double v) {
    DoubleBytes db; db.v = v;
    uchar tmp[8];
    StructToCharArray(db, tmp);
    int n = ArraySize(b); ArrayResize(b, n + 8);
    ArrayCopy(b, tmp, n, 0, 8);
}

// Pack a length-prefixed UTF-8 string: [u32 name_len][name bytes].
// MT5 symbol names are ASCII, so StringToCharArray/CharArrayToString with CP_UTF8 agree.
void PackStr(uchar &b[], const string s) {
    uchar bytes[256];
    ArrayInitialize(bytes, 0);
    int len = StringToCharArray(s, bytes, 0, 255);
    PackU32(b, (uint)len);
    int n = ArraySize(b);
    ArrayResize(b, n + len);
    ArrayCopy(b, bytes, n, 0, len);
}

// Append raw bytes to a payload buffer.
void PackBytes(uchar &b[], const uchar &src[], int count) {
    if (count <= 0) return;
    int n = ArraySize(b);
    ArrayResize(b, n + count);
    ArrayCopy(b, src, n, 0, count);
}

// ── Response senders (protocol v6+) ─────────────────────────────────────────

uint  g_current_cmd    = 0;
uint  g_current_req_id = 0;
uint  g_current_req_flags = 0;
bool  g_tx_failed      = false;
uint  g_write_stall_us = 1000000;
uint  g_tx_pump_budget_us = 5000;
ulong g_tick_seq       = 0;
ulong g_trade_seq      = 0;
ulong g_book_seq       = 0;
ulong g_bar_seq        = 0;

//---- Non-blocking outbound frame queue (TxPump)
#define TX_RESP_CAP       64
#define TX_RESP_MAX_BYTES 16777216
#define TX_TRADE_CAP      256
#define TX_BAR_CAP        256
#define TX_BOOK_SLOTS     64
#define TX_TICK_SLOTS     128

struct TxFrame {
    uchar data[];
    int   len;
    uint  req_id;
    bool  is_response;
};

struct TxSlot {
    string symbol;
    uchar  data[];
    int    len;
    bool   used;
};

TxFrame g_tx_resp_q[TX_RESP_CAP];
int     g_tx_resp_head  = 0;
int     g_tx_resp_tail  = 0;
int     g_tx_resp_count = 0;
uint    g_tx_resp_bytes = 0;

TxFrame g_tx_trade_q[TX_TRADE_CAP];
int     g_tx_trade_head  = 0;
int     g_tx_trade_tail  = 0;
int     g_tx_trade_count = 0;

TxFrame g_tx_bar_q[TX_BAR_CAP];
int     g_tx_bar_head  = 0;
int     g_tx_bar_tail  = 0;
int     g_tx_bar_count = 0;

TxSlot  g_tx_book_slots[TX_BOOK_SLOTS];
int     g_tx_book_rr = 0;

TxSlot  g_tx_tick_slots[TX_TICK_SLOTS];
int     g_tx_tick_rr = 0;

uchar   g_tx_active[];
uchar   g_tx_chunk[];
int     g_tx_len = 0;
int     g_tx_off = 0;
ulong   g_tx_progress_us = 0;
uint    g_tx_active_req_id = 0;
bool    g_tx_active_is_resp = false;

ulong   g_tx_bar_drops      = 0;
ulong   g_tx_book_conflated = 0;
ulong   g_tx_book_drops     = 0;
ulong   g_tx_tick_conflated = 0;
ulong   g_tx_tick_drops     = 0;

void TxReset(const bool clear_trades) {
    g_tx_len = 0;
    g_tx_off = 0;
    g_tx_progress_us = 0;
    g_tx_active_req_id = 0;
    g_tx_active_is_resp = false;

    g_tx_resp_head  = 0;
    g_tx_resp_tail  = 0;
    g_tx_resp_count = 0;
    g_tx_resp_bytes = 0;

    if (clear_trades) {
        g_tx_trade_head  = 0;
        g_tx_trade_tail  = 0;
        g_tx_trade_count = 0;
    }

    g_tx_bar_head  = 0;
    g_tx_bar_tail  = 0;
    g_tx_bar_count = 0;

    for (int i = 0; i < TX_BOOK_SLOTS; i++) {
        g_tx_book_slots[i].used = false;
        g_tx_book_slots[i].len = 0;
    }
    for (int i = 0; i < TX_TICK_SLOTS; i++) {
        g_tx_tick_slots[i].used = false;
        g_tx_tick_slots[i].len = 0;
    }
}

void TxPackFrame(uchar &dst[], uchar kind, ushort id, int status, uint req_id, const uchar &data[], uint data_len) {
    uint total_len = 16 + data_len;
    if (ArraySize(dst) < (int)total_len) {
        ArrayResize(dst, (int)total_len);
    }
    dst[0]  = (uchar)(data_len & 0xFF);
    dst[1]  = (uchar)((data_len >> 8)  & 0xFF);
    dst[2]  = (uchar)((data_len >> 16) & 0xFF);
    dst[3]  = (uchar)((data_len >> 24) & 0xFF);
    dst[4]  = kind;
    dst[5]  = 0;
    dst[6]  = (uchar)(id & 0xFF);
    dst[7]  = (uchar)((id >> 8) & 0xFF);
    uint st = (uint)status;
    dst[8]  = (uchar)(st & 0xFF);
    dst[9]  = (uchar)((st >> 8)  & 0xFF);
    dst[10] = (uchar)((st >> 16) & 0xFF);
    dst[11] = (uchar)((st >> 24) & 0xFF);
    dst[12] = (uchar)(req_id & 0xFF);
    dst[13] = (uchar)((req_id >> 8)  & 0xFF);
    dst[14] = (uchar)((req_id >> 16) & 0xFF);
    dst[15] = (uchar)((req_id >> 24) & 0xFF);
    if (data_len > 0) {
        ArrayCopy(dst, data, 16, 0, data_len);
    }
}

string TxExtractSymbol32(const uchar &data[]) {
    int n = 0;
    int lim = MathMin(32, ArraySize(data));
    while (n < lim && data[n] != 0) n++;
    if (n <= 0) return "";
    return CharArrayToString(data, 0, n, CP_ACP);
}

bool TxEnqueueResponse(uchar kind, ushort id, int status, uint req_id, const uchar &data[], uint data_len) {
    uint total_len = 16 + data_len;
    if (g_tx_resp_count >= TX_RESP_CAP || (g_tx_resp_bytes + total_len) > TX_RESP_MAX_BYTES) {
        g_tx_failed = true;
        return false;
    }
    TxPackFrame(g_tx_resp_q[g_tx_resp_head].data, kind, id, status, req_id, data, data_len);
    g_tx_resp_q[g_tx_resp_head].len         = (int)total_len;
    g_tx_resp_q[g_tx_resp_head].req_id      = req_id;
    g_tx_resp_q[g_tx_resp_head].is_response = (kind == (uchar)PKT_RESPONSE);
    g_tx_resp_head = (g_tx_resp_head + 1) % TX_RESP_CAP;
    g_tx_resp_count++;
    g_tx_resp_bytes += total_len;
    return true;
}

bool TxEnqueueTrade(const uchar &data[], uint data_len, uint req_id = 0) {
    if (g_tx_trade_count >= TX_TRADE_CAP) {
        g_tx_failed = true;
        return false;
    }
    TxPackFrame(g_tx_trade_q[g_tx_trade_head].data, (uchar)PKT_EVENT, (ushort)EVENT_TRADE, 0, req_id, data, data_len);
    g_tx_trade_q[g_tx_trade_head].len         = (int)(16 + data_len);
    g_tx_trade_q[g_tx_trade_head].req_id      = req_id;
    g_tx_trade_q[g_tx_trade_head].is_response = false;
    g_tx_trade_head = (g_tx_trade_head + 1) % TX_TRADE_CAP;
    g_tx_trade_count++;
    return true;
}

bool TxEnqueueBar(const uchar &data[], uint data_len) {
    if (g_tx_bar_count >= TX_BAR_CAP) {
        g_tx_bar_drops++;
        return true;
    }
    TxPackFrame(g_tx_bar_q[g_tx_bar_head].data, (uchar)PKT_EVENT, (ushort)EVENT_BAR, 0, 0, data, data_len);
    g_tx_bar_q[g_tx_bar_head].len         = (int)(16 + data_len);
    g_tx_bar_q[g_tx_bar_head].req_id      = 0;
    g_tx_bar_q[g_tx_bar_head].is_response = false;
    g_tx_bar_head = (g_tx_bar_head + 1) % TX_BAR_CAP;
    g_tx_bar_count++;
    return true;
}

bool TxEnqueueSlot(TxSlot &slots[], const int cap, const string symbol, const uchar &buf[], int total_bytes, ulong &conflated_cnt, ulong &drop_cnt) {
    int free_idx = -1;
    for (int i = 0; i < cap; i++) {
        if (slots[i].used) {
            if (slots[i].symbol == symbol) {
                if (ArraySize(slots[i].data) < total_bytes) {
                    ArrayResize(slots[i].data, total_bytes);
                }
                ArrayCopy(slots[i].data, buf, 0, 0, total_bytes);
                slots[i].len = total_bytes;
                conflated_cnt++;
                return true;
            }
        } else if (free_idx < 0) {
            free_idx = i;
        }
    }
    if (free_idx >= 0) {
        slots[free_idx].symbol = symbol;
        if (ArraySize(slots[free_idx].data) < total_bytes) {
            ArrayResize(slots[free_idx].data, total_bytes);
        }
        ArrayCopy(slots[free_idx].data, buf, 0, 0, total_bytes);
        slots[free_idx].len  = total_bytes;
        slots[free_idx].used = true;
        return true;
    }
    drop_cnt++;
    return true;
}

bool TxEnqueueBookBatch(const string symbol, const uchar &batch_buf[], int total_bytes) {
    return TxEnqueueSlot(g_tx_book_slots, TX_BOOK_SLOTS, symbol, batch_buf, total_bytes, g_tx_book_conflated, g_tx_book_drops);
}

bool TxEnqueueTick(const string symbol, const uchar &data[], uint data_len) {
    uchar tmp[];
    TxPackFrame(tmp, (uchar)PKT_EVENT, (ushort)EVENT_TICK, 0, 0, data, data_len);
    return TxEnqueueSlot(g_tx_tick_slots, TX_TICK_SLOTS, symbol, tmp, (int)(16 + data_len), g_tx_tick_conflated, g_tx_tick_drops);
}

bool TxLoadSlot(TxSlot &slots[], const int cap, int &rr_idx) {
    for (int n = 0; n < cap; n++) {
        int idx = (rr_idx + n) % cap;
        if (slots[idx].used) {
            int len = slots[idx].len;
            ArraySwap(g_tx_active, slots[idx].data);
            g_tx_len = len;
            g_tx_off = 0;
            g_tx_active_req_id  = 0;
            g_tx_active_is_resp = false;
            g_tx_progress_us    = GetMicrosecondCount();
            slots[idx].used = false;
            slots[idx].len  = 0;
            rr_idx = (idx + 1) % cap;
            return true;
        }
    }
    return false;
}

bool TxLoadNextByPriority() {
    if (g_tx_resp_count > 0) {
        int len = g_tx_resp_q[g_tx_resp_tail].len;
        ArraySwap(g_tx_active, g_tx_resp_q[g_tx_resp_tail].data);
        g_tx_len = len;
        g_tx_off = 0;
        g_tx_active_req_id  = g_tx_resp_q[g_tx_resp_tail].req_id;
        g_tx_active_is_resp = g_tx_resp_q[g_tx_resp_tail].is_response;
        g_tx_progress_us    = GetMicrosecondCount();
        g_tx_resp_tail = (g_tx_resp_tail + 1) % TX_RESP_CAP;
        g_tx_resp_count--;
        g_tx_resp_bytes -= (uint)len;
        return true;
    }
    if (g_tx_trade_count > 0) {
        int len = g_tx_trade_q[g_tx_trade_tail].len;
        ArraySwap(g_tx_active, g_tx_trade_q[g_tx_trade_tail].data);
        g_tx_len = len;
        g_tx_off = 0;
        g_tx_active_req_id  = 0;
        g_tx_active_is_resp = false;
        g_tx_progress_us    = GetMicrosecondCount();
        g_tx_trade_tail = (g_tx_trade_tail + 1) % TX_TRADE_CAP;
        g_tx_trade_count--;
        return true;
    }
    if (g_tx_bar_count > 0) {
        int len = g_tx_bar_q[g_tx_bar_tail].len;
        ArraySwap(g_tx_active, g_tx_bar_q[g_tx_bar_tail].data);
        g_tx_len = len;
        g_tx_off = 0;
        g_tx_active_req_id  = 0;
        g_tx_active_is_resp = false;
        g_tx_progress_us    = GetMicrosecondCount();
        g_tx_bar_tail = (g_tx_bar_tail + 1) % TX_BAR_CAP;
        g_tx_bar_count--;
        return true;
    }
    if (TxLoadSlot(g_tx_book_slots, TX_BOOK_SLOTS, g_tx_book_rr)) return true;
    if (TxLoadSlot(g_tx_tick_slots, TX_TICK_SLOTS, g_tx_tick_rr)) return true;
    return false;
}

bool TxPump(const long h, const uint budget_us) {
    if (h == INVALID_HANDLE) return true;
    ulong start = GetMicrosecondCount();
    while (true) {
        if (g_tx_off >= g_tx_len) {
            if (!TxLoadNextByPriority()) return true;
        }
        int remain = g_tx_len - g_tx_off;
        int want   = (remain > 65536) ? 65536 : remain;
        uint wr = 0;
        bool ok = false;
        if (g_tx_off == 0 && want == g_tx_len) {
            ok = WriteFile(h, g_tx_active, (uint)want, wr, 0);
        } else {
            if (ArraySize(g_tx_chunk) < want) {
                ArrayResize(g_tx_chunk, want, 65536);
            }
            ArrayCopy(g_tx_chunk, g_tx_active, 0, g_tx_off, want);
            ok = WriteFile(h, g_tx_chunk, (uint)want, wr, 0);
        }
        if (!ok) {
            g_tx_failed = true;
            return false;
        }
        if (wr == 0) {
            if (GetMicrosecondCount() - g_tx_progress_us >= g_write_stall_us) {
                g_tx_failed = true;
                Print("MT5Bridge: TxPump write stalled on pipe=", h, ", pipe congested or client unresponsive");
                return false;
            }
            return true;
        }
        g_tx_off += (int)wr;
        g_tx_progress_us = GetMicrosecondCount();
        if (g_tx_off >= g_tx_len && g_tx_active_is_resp) {
            TraceStamp(8, g_tx_active_req_id);
            g_tx_active_is_resp = false;
        }
        if (GetMicrosecondCount() - start >= budget_us) break;
    }
    return true;
}

//---- Preallocated QPC latency trace ring (flushed in OnDeinit, zero Print in hot path)
#define TRACE_RING_CAP 16384
bool g_trace_enabled = false;
long g_trace_freq = 0;
int  g_trace_point[];
uint g_trace_req_id[];
long g_trace_qpc[];
int  g_trace_head = 0;
int  g_trace_count = 0;

void TraceInit(bool enabled) {
    g_trace_enabled = enabled;
    g_trace_head = 0;
    g_trace_count = 0;
    if (!enabled) return;
    long freq = 0;
    if (QueryPerformanceFrequency(freq) == 0 || freq <= 0) freq = 10000000;
    g_trace_freq = freq;
    ArrayResize(g_trace_point, TRACE_RING_CAP);
    ArrayResize(g_trace_req_id, TRACE_RING_CAP);
    ArrayResize(g_trace_qpc, TRACE_RING_CAP);
}

void TraceStamp(int point, uint req_id) {
    if (!g_trace_enabled) return;
    long qpc = 0;
    QueryPerformanceCounter(qpc);
    g_trace_point[g_trace_head] = point;
    g_trace_req_id[g_trace_head] = req_id;
    g_trace_qpc[g_trace_head] = qpc;
    g_trace_head = (g_trace_head + 1) % TRACE_RING_CAP;
    if (g_trace_count < TRACE_RING_CAP) g_trace_count++;
}

void TraceFlushToFile() {
    if (!g_trace_enabled || g_trace_count <= 0) return;
    int fh = FileOpen("mt5_bridge_qpc_trace.csv", FILE_WRITE | FILE_CSV | FILE_ANSI, ',');
    if (fh == INVALID_HANDLE) return;
    FileWrite(fh, "freq_hz", "point", "request_id", "qpc");
    int start = (g_trace_count < TRACE_RING_CAP) ? 0 : g_trace_head;
    for (int i = 0; i < g_trace_count; i++) {
        int idx = (start + i) % TRACE_RING_CAP;
        FileWrite(fh, g_trace_freq, g_trace_point[idx], g_trace_req_id[idx], g_trace_qpc[idx]);
    }
    FileClose(fh);
    g_trace_count = 0;
    g_trace_head = 0;
}

bool SendFrame(long h, uchar kind, ushort id, int status, uint req_id, const uchar &data[], uint data_len) {
    if (!TxEnqueueResponse(kind, id, status, req_id, data, data_len)) {
        return false;
    }
    return TxPump(h, g_tx_pump_budget_us);
}

bool SendResponse(long h, int status, const uchar &data[], uint data_len) {
    TraceStamp(7, g_current_req_id);
    if (!TxEnqueueResponse((uchar)PKT_RESPONSE, (ushort)g_current_cmd, status, g_current_req_id, data, data_len)) {
        return false;
    }
    return TxPump(h, g_tx_pump_budget_us);
}

void PackTradeEventPayload(uchar &payload[],
                            ulong deal, ulong order, ulong pos, long time,
                            int trans_type, int order_type, double price, double volume,
                            double sl, double tp, const string sym, const string cmt,
                            int deal_entry, int deal_type, ulong deal_magic,
                            ulong deal_position_id, int deal_reason,
                            int retcode, ulong event_seq) {
    ArrayResize(payload, 0);
    PackU64(payload, deal);
    PackU64(payload, order);
    PackU64(payload, pos);
    PackI64(payload, time);
    PackI32(payload, trans_type);
    PackI32(payload, order_type);
    PackF64(payload, price);
    PackF64(payload, volume);
    PackF64(payload, sl);
    PackF64(payload, tp);
    PackFixedString32(payload, sym);
    PackFixedString32(payload, cmt);
    PackI32(payload, deal_entry);
    PackI32(payload, deal_type);
    PackU64(payload, deal_magic);
    PackU64(payload, deal_position_id);
    PackI32(payload, deal_reason);
    PackI32(payload, retcode);
    PackU64(payload, event_seq);
}

bool SendEvent(long h, uint event_type, const uchar &data[], uint data_len, uint req_id = 0) {
    bool queued = false;
    if (event_type == EVENT_TRADE) {
        queued = TxEnqueueTrade(data, data_len, req_id);
    } else if (event_type == EVENT_BAR) {
        queued = TxEnqueueBar(data, data_len);
    } else if (event_type == EVENT_TICK) {
        queued = TxEnqueueTick(TxExtractSymbol32(data), data, data_len);
    } else {
        queued = TxEnqueueResponse((uchar)PKT_EVENT, (ushort)event_type, 0, 0, data, data_len);
    }
    if (!queued) return false;
    return TxPump(h, g_tx_pump_budget_us);
}

bool SendOk(long h) {
    uchar empty[1]; // unused
    return SendResponse(h, 1, empty, 0);
}

bool SendOkData(long h, const uchar &data[], uint len) {
    return SendResponse(h, 1, data, len);
}

bool SendError(long h) {
    uchar empty[1];
    return SendResponse(h, -1, empty, 0);
}

bool g_server_time_warning_printed = false;

bool IsNewYorkDst(datetime t) {
    MqlDateTime dt;
    TimeToStruct(t, dt);

    bool is_dst = false;
    if (dt.mon > 3 && dt.mon < 11) {
        is_dst = true;
    } else if (dt.mon == 3) {
        int day_of_week_of_1st = (dt.day_of_week - (dt.day - 1) % 7 + 7) % 7;
        int first_sun = (day_of_week_of_1st == 0) ? 1 : (8 - day_of_week_of_1st);
        int second_sun = first_sun + 7;
        if (dt.day > second_sun || (dt.day == second_sun && dt.hour >= 2)) {
            is_dst = true;
        }
    } else if (dt.mon == 11) {
        int day_of_week_of_1st = (dt.day_of_week - (dt.day - 1) % 7 + 7) % 7;
        int first_sun = (day_of_week_of_1st == 0) ? 1 : (8 - day_of_week_of_1st);
        if (dt.day < first_sun || (dt.day == first_sun && dt.hour < 2)) {
            is_dst = true;
        }
    }
    return is_dst;
}

int LastSunday(int year, int month) {
    // First day of the next month; the last day of the current month is one
    // day (86400 seconds) before it. This handles every month length and
    // leap years without a days-in-month table.
    int next_month = month + 1;
    int next_year = year;
    if (next_month > 12) {
        next_month = 1;
        next_year = year + 1;
    }

    MqlDateTime dt;
    dt.year = next_year;
    dt.mon = next_month;
    dt.day = 1;
    dt.hour = 0;
    dt.min = 0;
    dt.sec = 0;
    datetime first_of_next = StructToTime(dt);
    datetime last_of_current = first_of_next - 86400;

    MqlDateTime last_dt;
    TimeToStruct(last_of_current, last_dt);

    // Go back to the previous Sunday (day_of_week: 0=Sunday, ..., 6=Saturday).
    return last_dt.day - last_dt.day_of_week;
}

bool IsEuropeDst(datetime t) {
    MqlDateTime dt;
    TimeToStruct(t, dt);
    if (dt.mon > 3 && dt.mon < 10) {
        return true;
    }
    if (dt.mon < 3 || dt.mon > 10) {
        return false;
    }

    int last_sunday = LastSunday(dt.year, dt.mon);
    if (dt.mon == 3) {
        return dt.day > last_sunday || (dt.day == last_sunday && dt.hour >= 2);
    }
    return dt.day < last_sunday || (dt.day == last_sunday && dt.hour < 3);
}

bool TryObservedServerUtcOffset(long &offset) {
    offset = (long)TimeTradeServer() - (long)TimeGMT();
    if (offset < -14 * 3600 || offset > 14 * 3600) {
        return false;
    }
    long remainder = offset % 60;
    if (remainder >= 30) offset += 60 - remainder;
    else if (remainder <= -30) offset -= 60 + remainder;
    else offset -= remainder;
    return true;
}

long ExpectedServerUtcOffset(datetime t) {
    if (InpServerTimeConvention == SERVER_TIME_FIXED) {
        return (long)InpServerUtcOffsetHours * 3600;
    }
    if (InpServerTimeConvention == SERVER_TIME_EUROPE_DST) {
        return (IsEuropeDst(t) ? 3 : 2) * 3600;
    }
    return (IsNewYorkDst(t) ? 3 : 2) * 3600;
}

string ServerTimeConventionName() {
    if (InpServerTimeConvention == SERVER_TIME_FIXED) return "fixed";
    if (InpServerTimeConvention == SERVER_TIME_EUROPE_DST) return "europe_dst";
    return "new_york_dst";
}

// Computes server-to-UTC offset for a given timestamp and checks the configured
// convention against the terminal's current observed server offset.
long GetServerUtcOffset(datetime t) {
    if (!InpConvertToUTC) return 0;

    long observed = 0;
    if (!TryObservedServerUtcOffset(observed)) {
        if (!g_server_time_warning_printed) {
            Print("MT5Bridge: unable to observe a valid server-to-UTC offset; UTC conversion is disabled for this value");
            g_server_time_warning_printed = true;
        }
        return 0;
    }

    long expected_now = ExpectedServerUtcOffset(TimeTradeServer());
    if (observed != expected_now) {
        if (!g_server_time_warning_printed) {
            Print("MT5Bridge: configured server-time convention disagrees with observed offset (expected ",
                  expected_now, "s, observed ", observed,
                  "s); using the observed offset until the EA is configured correctly");
            g_server_time_warning_printed = true;
        }
        return observed;
    }

    return ExpectedServerUtcOffset(t);
}

// Applies a server-to-UTC offset only when UTC conversion is enabled.
datetime ConvertServerTimeToUTCWithConfig(datetime t, bool convert_to_utc, long offset_seconds) {
    if (!convert_to_utc) return t;
    return (datetime)((long)t - offset_seconds);
}

datetime ConvertServerTimeToUTC(datetime t) {
    return ConvertServerTimeToUTCWithConfig(t, InpConvertToUTC, GetServerUtcOffset(t));
}

// Normalizes a broker-server tick timestamp to UTC milliseconds when conversion is enabled.
long ConvertTickTimeMscToUTCWithConfig(datetime tick_time, long tick_time_msc,
                                       bool convert_to_utc, long offset_seconds) {
    long tick_ms = tick_time_msc > 0 ? tick_time_msc : (long)tick_time * 1000;
    if (!convert_to_utc) return tick_ms;
    return tick_ms - offset_seconds * 1000;
}

long ConvertTickTimeMscToUTC(datetime tick_time, long tick_time_msc) {
    return ConvertTickTimeMscToUTCWithConfig(tick_time, tick_time_msc,
                                             InpConvertToUTC, GetServerUtcOffset(tick_time));
}

// Current server time in epoch milliseconds, normalized to UTC when InpConvertToUTC is enabled.
long ServerTimeMsc() {
    long sec = (long)TimeTradeServer();
    if (InpConvertToUTC) {
        long diff = (long)TimeTradeServer() - (long)TimeGMT();
        if (diff >= -14 * 3600 && diff <= 14 * 3600) {
            long rem = diff % 60;
            if (rem >= 30) diff += (60 - rem);
            else if (rem <= -30) diff -= (60 + rem);
            else diff -= rem;
            sec -= diff;
        }
    }
    return sec * 1000;
}
