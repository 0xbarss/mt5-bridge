//+------------------------------------------------------------------+
//| mt5_bridge_service.mq5                                           |
//| MT5 Bridge — command-pipe service.                               |
//|                                                                  |
//| Runs in its own terminal thread and services the optional        |
//| <pipe>_cmd channel: orders, queries, idempotency cache, and the  |
//| kill switch. The EA keeps the event pipe (ticks, book, bars,     |
//| trade transactions, subscriptions).                              |
//|                                                                  |
//| Deploy: copy to MQL5/Services/mt5_bridge_service.mq5, compile,   |
//| then add and start the service from the terminal Navigator.       |
//| Optional non-secret service settings are read from              |
//| MQL5/Files/<service config>; the pipe secret is received from   |
//| the EA over a protected named pipe.                             |
//+------------------------------------------------------------------+
#property strict
#property service
#property version   "1.0"
#property description "MT5 Bridge — command-pipe service"

#define MT5BRIDGE_SERVICE

long   g_cmd_server          = INVALID_HANDLE;
long   g_client              = INVALID_HANDLE; // aliases g_cmd_server while connected
long   g_request_event       = 0;              // auto-reset wake event
bool   g_closing             = false;
ulong  g_closing_deadline_us = 0;
bool   g_servicing_pipe      = false;
ulong  g_ticks_dropped_total = 0;
ulong  g_trades_dropped_total = 0;
// Queue-depth counters mirrored here so the shared HandleStats (MarketData_Terminal.mqh)
// compiles identically in the EA and the service. The service carries no tick/trade
// queues, so these stay at zero for the command-pipe service.
int    g_tick_queue_count   = 0;
int    g_trade_queue_count  = 0;

#include "../Include/Mt5Bridge/Protocol.mqh"
#include "../Include/Mt5Bridge/Inputs.mqh"
#include "../Include/Mt5Bridge/Secret.mqh"
#include "../Include/Mt5Bridge/SecretHandoff.mqh"
#include "../Include/Mt5Bridge/Auth.mqh"
#include "../Include/Mt5Bridge/KillSwitch_Logic.mqh"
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

#define SERVICE_CONFIG_FILE "mt5_bridge_service.ini"
#define SERVICE_INT_MIN -2147483647
#define SERVICE_INT_MAX 2147483647
#define SERVICE_LONG_MIN -9223372036854775807
#define SERVICE_LONG_MAX 9223372036854775807
#define SERVICE_UINT_MAX 4294967295

bool ParseServiceBool(const string val, bool &out) {
    string s = val;
    StringToLower(s);
    if (s == "true" || s == "1") {
        out = true;
        return true;
    }
    if (s == "false" || s == "0") {
        out = false;
        return true;
    }
    return false;
}

bool ParseServiceInteger(const string val, const long min_val, const long max_val, long &out) {
    int n = StringLen(val);
    if (n == 0) return false;
    int i = 0;
    ushort first = StringGetCharacter(val, 0);
    if (first == '+' || first == '-') i = 1;
    if (i >= n) return false;
    for (; i < n; i++) {
        ushort c = StringGetCharacter(val, i);
        if (c < '0' || c > '9') return false;
    }
    long v = StringToInteger(val);
    if (v < min_val || v > max_val) return false;
    out = v;
    return true;
}

bool ParseServiceDouble(const string val, double &out) {
    int n = StringLen(val);
    if (n == 0) return false;
    int i = 0;
    ushort first = StringGetCharacter(val, 0);
    if (first == '+' || first == '-') i = 1;
    bool has_digit = false;
    bool has_dot = false;
    for (; i < n; i++) {
        ushort c = StringGetCharacter(val, i);
        if (c >= '0' && c <= '9') {
            has_digit = true;
            continue;
        }
        if (c == '.' && !has_dot) {
            has_dot = true;
            continue;
        }
        return false;
    }
    if (!has_digit) return false;
    out = StringToDouble(val);
    return true;
}

bool ServiceConfigValueError(string &err, const string key, const string reason) {
    err = key + ": " + reason;
    return false;
}

bool ApplyServiceConfigValue(const string key, const string val, string &err) {
    long iv = 0;
    bool bv = false;
    double dv = 0.0;

    if (key == "InpPipeName") {
        InpPipeName = val;
        return true;
    }
    if (key == "InpPipeSecret") {
        err = key + " is supplied by the bridge EA over the protected handoff pipe and must not be stored in " + SERVICE_CONFIG_FILE;
        return false;
    }
    if (key == "InpPipeSDDL") {
        InpPipeSDDL = val;
        return true;
    }
    if (key == "InpMagicNumber") {
        if (!ParseServiceInteger(val, SERVICE_INT_MIN, SERVICE_INT_MAX, iv))
            return ServiceConfigValueError(err, key, "expected integer in range");
        InpMagicNumber = (int)iv;
        return true;
    }
    if (key == "InpServerTimeConvention") {
        if (!ParseServiceInteger(val, 0, 2, iv))
            return ServiceConfigValueError(err, key, "expected 0, 1, or 2");
        InpServerTimeConvention = (ENUM_SERVER_TIME_CONVENTION)(int)iv;
        return true;
    }
    if (key == "InpServerUtcOffsetHours") {
        if (!ParseServiceInteger(val, -14, 14, iv))
            return ServiceConfigValueError(err, key, "expected integer between -14 and 14");
        InpServerUtcOffsetHours = (int)iv;
        return true;
    }
    if (key == "InpTimerIntervalMs") {
        if (!ParseServiceInteger(val, 1, SERVICE_INT_MAX, iv))
            return ServiceConfigValueError(err, key, "expected positive integer");
        InpTimerIntervalMs = (int)iv;
        return true;
    }
    if (key == "InpMaxRequestsPerTimer") {
        if (!ParseServiceInteger(val, 1, SERVICE_INT_MAX, iv))
            return ServiceConfigValueError(err, key, "expected positive integer");
        InpMaxRequestsPerTimer = (int)iv;
        return true;
    }
    if (key == "InpMaxTimerBudgetUs") {
        if (!ParseServiceInteger(val, 1, SERVICE_UINT_MAX, iv))
            return ServiceConfigValueError(err, key, "expected positive integer");
        InpMaxTimerBudgetUs = (uint)iv;
        return true;
    }
    if (key == "InpConfigGeneration") {
        if (!ParseServiceInteger(val, SERVICE_LONG_MIN, SERVICE_LONG_MAX, iv))
            return ServiceConfigValueError(err, key, "expected integer");
        InpConfigGeneration = iv;
        return true;
    }
    if (key == "InpTakeoverTimeoutMs") {
        if (!ParseServiceInteger(val, 0, SERVICE_INT_MAX, iv))
            return ServiceConfigValueError(err, key, "expected non-negative integer");
        InpTakeoverTimeoutMs = (int)iv;
        return true;
    }
    if (key == "InpMaxDeviation") {
        if (!ParseServiceInteger(val, 0, SERVICE_UINT_MAX, iv))
            return ServiceConfigValueError(err, key, "expected non-negative integer");
        InpMaxDeviation = (uint)iv;
        return true;
    }
    if (key == "InpHotPollUs") {
        if (!ParseServiceInteger(val, 0, SERVICE_UINT_MAX, iv))
            return ServiceConfigValueError(err, key, "expected non-negative integer");
        InpHotPollUs = (uint)iv;
        return true;
    }
    if (key == "InpWriteStallUs") {
        if (!ParseServiceInteger(val, 0, SERVICE_UINT_MAX, iv))
            return ServiceConfigValueError(err, key, "expected non-negative integer");
        InpWriteStallUs = (uint)iv;
        return true;
    }
    if (key == "InpKillSwitchMaxDailyLoss") {
        if (!ParseServiceDouble(val, dv))
            return ServiceConfigValueError(err, key, "expected number");
        InpKillSwitchMaxDailyLoss = dv;
        return true;
    }
    if (key == "InpKillSwitchMaxDrawdownFraction") {
        if (!ParseServiceDouble(val, dv))
            return ServiceConfigValueError(err, key, "expected number");
        if (!KillSwitchIsValidMaxDrawdownFraction(dv))
            return ServiceConfigValueError(err, key, "expected fraction between 0 and 1 (0.05 = 5%)");
        InpKillSwitchMaxDrawdownFraction = dv;
        return true;
    }
    if (key == "InpMaxVolumePerOrder") {
        if (!ParseServiceDouble(val, dv))
            return ServiceConfigValueError(err, key, "expected number");
        InpMaxVolumePerOrder = dv;
        return true;
    }

    if (key == "InpRequireSecret") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpRequireSecret = bv;
        return true;
    }
    if (key == "InpEnforceMagicNumber") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpEnforceMagicNumber = bv;
        return true;
    }
    if (key == "InpConvertToUTC") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpConvertToUTC = bv;
        return true;
    }
    if (key == "InpAutoSelectSymbols") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpAutoSelectSymbols = bv;
        return true;
    }
    if (key == "InpCloseStaleCharts") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpCloseStaleCharts = bv;
        return true;
    }
    if (key == "InpEnableKillSwitch") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpEnableKillSwitch = bv;
        return true;
    }
    if (key == "InpKillSwitchAutoTrip") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpKillSwitchAutoTrip = bv;
        return true;
    }
    if (key == "InpRequireStopLoss") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpRequireStopLoss = bv;
        return true;
    }
    if (key == "InpRequireLiveAck") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpRequireLiveAck = bv;
        return true;
    }
    if (key == "InpLiveAckAcknowledged") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpLiveAckAcknowledged = bv;
        return true;
    }
    if (key == "InpLatencyTrace") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpLatencyTrace = bv;
        return true;
    }
    if (key == "InpUseTimeBeginPeriod") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpUseTimeBeginPeriod = bv;
        return true;
    }
    if (key == "InpServicePipeInEvents") {
        if (!ParseServiceBool(val, bv)) return ServiceConfigValueError(err, key, "expected true or false");
        InpServicePipeInEvents = bv;
        return true;
    }

    err = "unknown setting '" + key + "'";
    return false;
}

bool LoadServiceConfig(string &err) {
    ResetLastError();
    int fh = FileOpen(SERVICE_CONFIG_FILE, FILE_READ | FILE_TXT | FILE_ANSI);
    if (fh == INVALID_HANDLE) {
        Print("MT5Bridge Service: no ", SERVICE_CONFIG_FILE, "; using compiled defaults");
        return true;
    }

    int line_no = 0;
    bool ok = true;
    while (!FileIsEnding(fh)) {
        string line = FileReadString(fh);
        line_no++;
        StringTrimLeft(line);
        StringTrimRight(line);
        if (StringLen(line) == 0) continue;

        ushort first = StringGetCharacter(line, 0);
        if (first == '#' || first == ';') continue;

        int eq = StringFind(line, "=");
        if (eq <= 0) {
            err = SERVICE_CONFIG_FILE + ":" + IntegerToString(line_no) + ": expected key=value";
            ok = false;
            break;
        }

        string key = StringSubstr(line, 0, eq);
        string val = StringSubstr(line, eq + 1);
        StringTrimLeft(key);
        StringTrimRight(key);
        StringTrimLeft(val);
        StringTrimRight(val);
        if (StringLen(key) == 0) {
            err = SERVICE_CONFIG_FILE + ":" + IntegerToString(line_no) + ": empty key";
            ok = false;
            break;
        }
        if (!ApplyServiceConfigValue(key, val, err)) {
            err = SERVICE_CONFIG_FILE + ":" + IntegerToString(line_no) + ": " + err;
            ok = false;
            break;
        }
    }
    FileClose(fh);
    if (!ok) return false;

    Print("MT5Bridge Service: loaded settings from ", SERVICE_CONFIG_FILE);
    return true;
}

long CreateCommandPipeHandle() {
    SECURITY_ATTRIBUTES sa;
    sa.nLength = sizeof(SECURITY_ATTRIBUTES);
    sa._padding = 0;
    sa.lpSecurityDescriptor = 0;
    sa.bInheritHandle = 0;
    sa._padding2 = 0;

    long pSD = 0;
    uint sdSize = 0;
    if (StringLen(InpPipeSDDL) > 0) {
        if (!ConvertStringSecurityDescriptorToSecurityDescriptorW(InpPipeSDDL, 1 /* SDDL_REVISION_1 */, pSD, sdSize) || pSD == 0) {
            Print("MT5Bridge Service: FATAL — ConvertStringSecurityDescriptor failed; failing closed for security");
            return INVALID_HANDLE;
        }
        sa.lpSecurityDescriptor = pSD;
    }

    long h = CreateNamedPipeW(
        g_pipe_path,
        // Legacy polled mode matches the EA pipe; overlapped I/O from MQL5 is
        // deliberately deferred by optimization guide §6.2.
        PIPE_ACCESS_DUPLEX | 0x00080000 /* FILE_FLAG_FIRST_PIPE_INSTANCE */,
        PIPE_TYPE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
        1,
        65536,
        65536,
        0,
        sa
    );

    if (pSD != 0) {
        LocalFree(pSD);
    }
    return h;
}

void ResetCmdPipeServer(const string reason) {
    g_auth_state = Unauthenticated;
    g_closing = false;
    g_closing_deadline_us = 0;
    g_tx_failed = false;
    TxReset(false);
    g_tick_seq = 0;
    g_book_seq = 0;
    g_bar_seq = 0;

    if (g_cmd_server != INVALID_HANDLE) {
        DisconnectNamedPipe(g_cmd_server);
        g_client = INVALID_HANDLE;
        Print("MT5Bridge Service: reset command pipe (", reason, ")");
    } else {
        g_cmd_server = CreateCommandPipeHandle();
        g_client = INVALID_HANDLE;
        if (g_cmd_server == INVALID_HANDLE)
            Print("MT5Bridge Service: failed to recreate command pipe (", reason, ")");
        else
            Print("MT5Bridge Service: re-listening command pipe (", reason, ")");
    }
}

int ServiceCommandPipe(const uint budget_us, const int max_requests) {
    if (g_servicing_pipe || g_client == INVALID_HANDLE) return 0;
    g_servicing_pipe = true;

    ulong start_us = GetMicrosecondCount();
    ulong last_req_us = start_us;
    int processed = 0;

    while (processed < max_requests) {
        ulong now_us = GetMicrosecondCount();
        if (now_us - start_us >= budget_us) break;

        uchar peek_hdr[16];
        uint peek_read = 0, peek_avail = 0, peek_left = 0;
        bool has_data = PeekNamedPipe(g_client, peek_hdr, 16,
                                      peek_read, peek_avail, peek_left);
        if (!has_data) {
            ResetCmdPipeServer("client disconnected abruptly or pipe broken");
            g_servicing_pipe = false;
            return -1;
        }

        if (peek_avail < 16) {
            if (processed > 0 && InpHotPollUs > 0 &&
                (now_us - last_req_us) < InpHotPollUs) {
                continue;
            }
            break;
        }

        uint expected_pay_len = UnpackU32(peek_hdr, 0);
        if (expected_pay_len > MAX_PAYLOAD_SIZE) {
            Print("MT5Bridge Service: payload length ", expected_pay_len, " exceeds MAX_PAYLOAD_SIZE; dropping client");
            ResetCmdPipeServer("exceeded MAX_PAYLOAD_SIZE");
            g_servicing_pipe = false;
            return -1;
        }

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
            ResetCmdPipeServer(g_tx_failed ? "response write failed" : "client disconnected");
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

bool TryFetchSecretFromEa() {
    if (StringLen(InpPipeSecret) > 0) return true;
    string fetched = "";
    if (!SecretHandoffFetch(InpPipeName, fetched)) return false;
    InpPipeSecret = fetched;
    Print("MT5Bridge Service: pipe secret received from bridge EA over protected pipe");
    SecretLogStrengthWarning("MT5Bridge Service", InpPipeSecret);
    return true;
}

bool ServiceInit() {
    string config_err = "";
    if (!LoadServiceConfig(config_err)) {
        Print("MT5Bridge Service: INIT_FAILED — ", config_err);
        return false;
    }
    CleanupLegacySecretGlobalsWithLog("MT5Bridge Service");
    TryFetchSecretFromEa();
    if (StringLen(InpPipeSecret) == 0) {
        if (InpRequireSecret) {
            Print("MT5Bridge Service: waiting for pipe secret from bridge EA over protected pipe; start the EA to complete handoff");
        } else {
            SecretLogStrengthWarning("MT5Bridge Service", InpPipeSecret);
        }
    }
    if (InpServerTimeConvention < SERVER_TIME_FIXED ||
        InpServerTimeConvention > SERVER_TIME_EUROPE_DST) {
        Print("MT5Bridge Service: INIT_FAILED — invalid InpServerTimeConvention");
        return false;
    }
    if (InpServerTimeConvention == SERVER_TIME_FIXED &&
        (InpServerUtcOffsetHours < -14 || InpServerUtcOffsetHours > 14)) {
        Print("MT5Bridge Service: INIT_FAILED — InpServerUtcOffsetHours must be between -14 and 14");
        return false;
    }
    if (!KillSwitchIsValidMaxDrawdownFraction(InpKillSwitchMaxDrawdownFraction)) {
        Print("MT5Bridge Service: INIT_FAILED — InpKillSwitchMaxDrawdownFraction must be between 0.0 and 1.0 as a fraction (0 = disabled, 0.05 = 5%)");
        return false;
    }

    long account_type = AccountInfoInteger(ACCOUNT_TRADE_MODE);
    if (account_type == ACCOUNT_TRADE_MODE_REAL && InpRequireLiveAck && !InpLiveAckAcknowledged) {
        Print("MT5Bridge Service: INIT_FAILED — live trading account detected but InpLiveAckAcknowledged is false");
        return false;
    }

    g_write_stall_us    = (InpWriteStallUs > 0) ? InpWriteStallUs : 1000000;
    g_tx_pump_budget_us = (InpMaxTimerBudgetUs > 0) ? InpMaxTimerBudgetUs : 5000;
    KillSwitchInit();
    InitCidIndex();
    TraceInit(InpLatencyTrace);
    if (InpUseTimeBeginPeriod) {
        timeBeginPeriod(1);
    }

    g_pipe_path = "\\\\.\\pipe\\" + CommandPipeName();
    g_request_event = CreateNamedEvent(false, false, WakeEventName(), InpPipeSDDL);
    if (g_request_event == 0) {
        Print("MT5Bridge Service: failed to create wake event '", WakeEventName(), "'");
        return false;
    }

    g_cmd_server = CreateCommandPipeHandle();
    if (g_cmd_server == INVALID_HANDLE) {
        Print("MT5Bridge Service: failed to create command pipe at ", g_pipe_path);
        return false;
    }

    g_client = INVALID_HANDLE;
    g_auth_state = Unauthenticated;
    g_closing = false;
    g_closing_deadline_us = 0;
    Print("MT5Bridge Service: command pipe ready at ", g_pipe_path);
    return true;
}

void ServiceCleanup() {
    g_auth_state = Stopped;
    g_closing = false;
    g_closing_deadline_us = 0;
    if (g_cmd_server != INVALID_HANDLE) {
        if (g_client != INVALID_HANDLE) DisconnectNamedPipe(g_cmd_server);
        CloseHandle(g_cmd_server);
    }
    g_client = INVALID_HANDLE;
    g_cmd_server = INVALID_HANDLE;
    TraceFlushToFile();
    if (InpUseTimeBeginPeriod) {
        timeEndPeriod(1);
    }
    if (g_request_event != 0) {
        CloseHandle(g_request_event);
        g_request_event = 0;
    }
    Print("MT5Bridge Service: stopped");
}

void OnStart() {
    if (!ServiceInit()) {
        ServiceCleanup();
        return;
    }

    while (!IsStopped()) {
        WaitForSingleObject(g_request_event, 50);
        if (IsStopped()) break;

        KillSwitchAutoTripCheck();

        if (StringLen(InpPipeSecret) == 0) {
            TryFetchSecretFromEa();
        }

        if (g_client == INVALID_HANDLE &&
            (!InpRequireSecret || StringLen(InpPipeSecret) > 0)) {
            ConnectNamedPipe(g_cmd_server, 0);
            uchar peek_conn[1];
            uint peek_rd = 0, peek_av = 0, peek_lf = 0;
            if (PeekNamedPipe(g_cmd_server, peek_conn, 0, peek_rd, peek_av, peek_lf)) {
                g_client = g_cmd_server;
                uint mode = PIPE_READMODE_BYTE | PIPE_NOWAIT;
                SetNamedPipeHandleState(g_client, mode, 0, 0);
                g_auth_state = Unauthenticated;
                Print("MT5Bridge Service: Rust client connected (unauthenticated) on command pipe=", g_client);
            }
        }

        if (g_client == INVALID_HANDLE) continue;

        if (g_closing) {
            uchar close_hdr[16];
            uint close_read = 0, close_avail = 0, close_left = 0;
            if (!PeekNamedPipe(g_client, close_hdr, 16, close_read, close_avail, close_left) ||
                GetMicrosecondCount() >= g_closing_deadline_us) {
                ResetCmdPipeServer("client shutdown complete");
            }
            continue;
        }

        ServiceCommandPipe(InpMaxTimerBudgetUs, InpMaxRequestsPerTimer);

        if (g_client != INVALID_HANDLE && !TxPump(g_client, InpMaxTimerBudgetUs)) {
            ResetCmdPipeServer("outbound pump failed");
        }
    }

    ServiceCleanup();
}
