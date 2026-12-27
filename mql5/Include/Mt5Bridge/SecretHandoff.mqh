//+------------------------------------------------------------------+
//| SecretHandoff.mqh                                               |
//| MT5 Bridge — protected EA-to-service pipe secret handoff.       |
//+------------------------------------------------------------------+
// The EA serves the pipe secret on an owner-only named pipe scoped to
// InpPipeName. The optional command-pipe service fetches it at startup
// (or retries later if the EA starts after the service). Nothing is
// written to disk and the secret is never logged.
#ifdef MT5BRIDGE_SERVICE

// Fetch the pipe secret from the running EA's protected handoff pipe.
// Returns false when the EA is not running or the handoff is incomplete.
bool SecretHandoffFetch(const string pipe_name, string &secret_out) {
    secret_out = "";
    long h = CreateFileW(
        SecretHandoffPipeName(pipe_name),
        SECRET_HANDOFF_GENERIC_READ,
        0,
        0,
        SECRET_HANDOFF_OPEN_EXISTING,
        0,
        0
    );
    if (h == INVALID_HANDLE) return false;

    uchar hdr[];
    bool ok = PipeReadExact(h, hdr, 4);
    uint len = 0;
    if (ok) {
        len = UnpackU32(hdr, 0);
        if (len == 0 || len > SECRET_HANDOFF_MAX_BYTES) ok = false;
    }

    uchar body[];
    if (ok) ok = PipeReadExact(h, body, len);
    CloseHandle(h);
    if (!ok) return false;

    uchar frame[];
    ArrayResize(frame, 4 + (int)len);
    ArrayCopy(frame, hdr, 0, 0, 4);
    ArrayCopy(frame, body, 4, 0, (int)len);

    int off = 0;
    string secret = "";
    if (!SafeUnpackStr(frame, off, (uint)ArraySize(frame), secret)) return false;
    if (StringLen(secret) == 0) return false;
    secret_out = secret;
    return true;
}

#else

long   g_secret_handoff_pipe = INVALID_HANDLE;
bool   g_secret_handoff_sent = false;

void SecretHandoffStopServer();

// Encode [u32 byte_len][UTF-8 bytes] for the handoff pipe. Mirrors PackStr's
// wire shape but keeps the full secret instead of truncating at 255 bytes.
bool SecretHandoffEncode(const string secret, uchar &payload[]) {
    int chars = StringLen(secret);
    if (chars <= 0 || chars > SECRET_HANDOFF_MAX_BYTES) return false;
    uchar bytes[];
    int copied = StringToCharArray(secret, bytes, 0, -1, CP_UTF8);
    if (copied <= 1) return false;
    int str_len = copied - 1; // drop the terminating NUL
    if (str_len <= 0 || str_len > SECRET_HANDOFF_MAX_BYTES) return false;
    ArrayResize(payload, 4 + str_len);
    payload[0] = (uchar)(str_len & 0xFF);
    payload[1] = (uchar)((str_len >> 8) & 0xFF);
    payload[2] = (uchar)((str_len >> 16) & 0xFF);
    payload[3] = (uchar)((str_len >> 24) & 0xFF);
    ArrayCopy(payload, bytes, 4, 0, str_len);
    return true;
}

bool SecretHandoffStartServer(const string pipe_name, const string sddl) {
    SecretHandoffStopServer();

    SECURITY_ATTRIBUTES sa;
    sa.nLength = sizeof(SECURITY_ATTRIBUTES);
    sa._padding = 0;
    sa.lpSecurityDescriptor = 0;
    sa.bInheritHandle = 0;
    sa._padding2 = 0;

    long pSD = 0;
    uint sdSize = 0;
    if (StringLen(sddl) > 0) {
        if (!ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl, 1 /* SDDL_REVISION_1 */, pSD, sdSize) || pSD == 0) {
            Print("MT5Bridge: FATAL — ConvertStringSecurityDescriptor failed for secret handoff; failing closed");
            return false;
        }
        sa.lpSecurityDescriptor = pSD;
    }

    g_secret_handoff_pipe = CreateNamedPipeW(
        SecretHandoffPipeName(pipe_name),
        PIPE_ACCESS_DUPLEX | 0x00080000 /* FILE_FLAG_FIRST_PIPE_INSTANCE */,
        PIPE_TYPE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
        1,
        4096,
        4096,
        0,
        sa
    );
    if (pSD != 0) LocalFree(pSD);
    g_secret_handoff_sent = false;
    return g_secret_handoff_pipe != INVALID_HANDLE;
}

void SecretHandoffStopServer() {
    if (g_secret_handoff_pipe != INVALID_HANDLE) {
        DisconnectNamedPipe(g_secret_handoff_pipe);
        CloseHandle(g_secret_handoff_pipe);
        g_secret_handoff_pipe = INVALID_HANDLE;
    }
    g_secret_handoff_sent = false;
}

// Non-blocking timer poll: accept one service request and deliver the secret.
void SecretHandoffPollServer(const string secret) {
    if (g_secret_handoff_pipe == INVALID_HANDLE) return;
    if (StringLen(secret) == 0) return;

    uchar probe[1];
    uint probe_read = 0, probe_avail = 0, probe_left = 0;

    if (g_secret_handoff_sent) {
        // Wait for the service to close its end, then reset for a future fetch.
        if (!PeekNamedPipe(g_secret_handoff_pipe, probe, 0,
                           probe_read, probe_avail, probe_left)) {
            DisconnectNamedPipe(g_secret_handoff_pipe);
            g_secret_handoff_sent = false;
        }
        return;
    }

    ConnectNamedPipe(g_secret_handoff_pipe, 0);
    if (!PeekNamedPipe(g_secret_handoff_pipe, probe, 0,
                       probe_read, probe_avail, probe_left)) {
        return;
    }

    uchar payload[];
    if (!SecretHandoffEncode(secret, payload)) {
        Print("MT5Bridge: WARNING — pipe secret exceeds the protected handoff limit of ",
              SECRET_HANDOFF_MAX_BYTES, " bytes");
        DisconnectNamedPipe(g_secret_handoff_pipe);
        return;
    }
    uint len = (uint)ArraySize(payload);

    uint written = 0;
    if (!WriteFile(g_secret_handoff_pipe, payload, len, written, 0) || written != len) {
        DisconnectNamedPipe(g_secret_handoff_pipe);
        return;
    }
    g_secret_handoff_sent = true;
    Print("MT5Bridge: pipe secret handed to service over protected pipe");
}

#endif
