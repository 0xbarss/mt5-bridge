//+------------------------------------------------------------------+
//| Auth.mqh                                                         |
//| MT5 Bridge — authentication state machine.                       |
//+------------------------------------------------------------------+
// Authentication state machine (replaces bare boolean g_authenticated).
// States flow: Unauthenticated -> Authenticating -> Authenticated -> Stopped.
enum AuthState { Unauthenticated, Authenticating, Authenticated, Stopped };
AuthState g_auth_state = Unauthenticated;
string g_pipe_path = "";

bool IsAuthenticated() { return g_auth_state == Authenticated; }
void HandleInit(long h, const uchar &payload[], uint len) {
    int off = 0;
    long req_login = 0;
    string req_password = "";
    string req_server = "";

    if (!SafeUnpackI64(payload, off, len, req_login) ||
        !SafeUnpackStr(payload, off, len, req_password) ||
        !SafeUnpackStr(payload, off, len, req_server)) {
        g_auth_state = Unauthenticated;
        SendError(h);
        return;
    }

    // Verify wire protocol version (mandatory)
    uint proto_ver = 0;
    if (!SafeUnpackU32(payload, off, len, proto_ver) || proto_ver != PROTOCOL_VERSION) {
        Print("MT5Bridge: auth failed — protocol version mismatch or missing (client=", proto_ver,
              ", server=", PROTOCOL_VERSION, ")");
        g_auth_state = Unauthenticated;
        SendError(h);
        return;
    }

    long actual_login = AccountInfoInteger(ACCOUNT_LOGIN);
    string actual_server = AccountInfoString(ACCOUNT_SERVER);

    // Fail closed while a required pipe secret has not been received yet.
    if (InpRequireSecret && StringLen(InpPipeSecret) == 0) {
        Print("MT5Bridge: auth failed — shared pipe secret is not available yet");
        g_auth_state = Unauthenticated;
        SendError(h);
        return;
    }

    // If a shared pipe secret is configured on the EA/service, verify client supplied exact match
    if (StringLen(InpPipeSecret) > 0 && req_password != InpPipeSecret) {
        Print("MT5Bridge: auth failed — invalid shared secret / pipe token");
        g_auth_state = Unauthenticated;
        SendError(h);
        return;
    }

    // If client supplied a login (> 0), verify it matches the active MT5 terminal account
    if (req_login > 0 && req_login != actual_login) {
        Print("MT5Bridge: auth failed — requested login ", req_login,
              " does not match terminal login ", actual_login);
        g_auth_state = Unauthenticated;
        SendError(h);
        return;
    }

    // If client supplied a server, verify server name matches (case-insensitive exact comparison)
    if (StringLen(req_server) > 0) {
        string s1 = req_server;
        string s2 = actual_server;
        StringToUpper(s1);
        StringToUpper(s2);
        if (s1 != s2) {
            Print("MT5Bridge: auth failed — requested server '", req_server,
                  "' does not match terminal server '", actual_server, "'");
            g_auth_state = Unauthenticated;
            SendError(h);
            return;
        }
    }

    g_auth_state = Authenticated;
    // Advertise supported capabilities and protocol version on the CMD_INIT response.
    uint caps = AdvertisedCapabilities();
    uchar cap_data[];
    PackU32(cap_data, caps);
    PackU32(cap_data, PROTOCOL_VERSION);
    SendOkData(h, cap_data, (uint)ArraySize(cap_data));
    Print("MT5Bridge: client authenticated (account: ", actual_login, ", server: ", actual_server,
          ", capabilities=", (int)caps, ")");
}

void HandleShutdown(long h) {
    SendOk(h);
    g_auth_state = Unauthenticated;
    g_closing = true;
    g_closing_deadline_us = GetMicrosecondCount() + 100000;
    Print("MT5Bridge: client requested shutdown (closing)");
    // Client disconnect is deferred until the client closes or the deadline expires.
}
