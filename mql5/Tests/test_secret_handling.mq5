//+------------------------------------------------------------------+
//| test_secret_handling.mq5                                         |
//| Deterministic tests for pipe-secret validation and handoff.      |
//+------------------------------------------------------------------+
#property strict

#include "../Include/Mt5Bridge/Protocol.mqh"
#include "../Include/Mt5Bridge/Inputs.mqh"
#include "../Include/Mt5Bridge/Secret.mqh"
#include "../Include/Mt5Bridge/SecretHandoff.mqh"

int g_checks = 0;
int g_failures = 0;

void Check(const bool condition, const string name) {
    g_checks++;
    if (!condition) {
        g_failures++;
        Print("FAIL: ", name);
    } else {
        Print("PASS: ", name);
    }
}

void TestSecretStrength() {
    const string secret44 = "01234567890123456789012345678901234567890123";
    const string weak = "short-secret";

    Check(StringLen(secret44) == 44, "44-character secret fixture has the expected length");
    Check(!SecretIsEmpty(secret44), "44-character secret is not empty");
    Check(!SecretIsWeak(secret44), "44-character secret is not flagged as weak");
    Check(SecretStrengthWarning(secret44) == "", "44-character secret produces no warning");

    Check(!SecretIsEmpty(weak), "short secret is not empty");
    Check(SecretIsWeak(weak), "short secret is flagged as weak");
    Check(StringLen(SecretStrengthWarning(weak)) > 0, "short secret produces a warning");
}

void TestSecretWarningDoesNotEchoValue() {
    const string weak = "short-secret";
    const string warning = SecretStrengthWarning(weak);
    Check(StringFind(warning, weak) < 0, "weak-secret warning does not echo the secret value");
    Check(StringFind(warning, "32") >= 0, "weak-secret warning names the recommended length");

    const string empty_warning = SecretStrengthWarning("");
    Check(SecretIsEmpty(""), "empty secret is detected");
    Check(StringLen(empty_warning) > 0, "empty secret produces a warning");
    Check(StringFind(empty_warning, "empty") >= 0, "empty-secret warning is explicit");
}

void TestSecretHandoffPipeName() {
    const string expected = "\\\\.\\pipe\\mt5bridge_secret";
    const string actual = SecretHandoffPipeName("mt5bridge");
    Check(actual == expected, "handoff pipe name uses the terminal namespace and _secret suffix");
    Check(StringFind(actual, "mt5bridge") >= 0, "handoff pipe is scoped to InpPipeName");
    Check(StringLen(actual) > StringLen("mt5bridge_secret"),
          "handoff pipe includes the Windows pipe namespace prefix");
}

bool HandoffReceive(long client, string &secret_out) {
    secret_out = "";
    uchar hdr[];
    if (!PipeReadExact(client, hdr, 4)) return false;
    uint len = UnpackU32(hdr, 0);
    if (len == 0 || len > SECRET_HANDOFF_MAX_BYTES) return false;
    uchar body[];
    if (!PipeReadExact(client, body, len)) return false;

    uchar frame[];
    ArrayResize(frame, 4 + (int)len);
    ArrayCopy(frame, hdr, 0, 0, 4);
    ArrayCopy(frame, body, 4, 0, (int)len);
    int off = 0;
    return SafeUnpackStr(frame, off, (uint)ArraySize(frame), secret_out) &&
           StringLen(secret_out) > 0;
}

bool HandoffRoundTrip(const string pipe_name, const string secret, string &received) {
    received = "";
    if (!SecretHandoffStartServer(pipe_name, "")) return false;
    long client = CreateFileW(
        SecretHandoffPipeName(pipe_name),
        SECRET_HANDOFF_GENERIC_READ,
        0, 0, SECRET_HANDOFF_OPEN_EXISTING, 0, 0
    );
    if (client == INVALID_HANDLE) {
        SecretHandoffStopServer();
        return false;
    }

    SecretHandoffPollServer(secret);
    bool ok = HandoffReceive(client, received);
    CloseHandle(client);
    SecretHandoffPollServer(secret);
    SecretHandoffStopServer();
    return ok;
}

void TestSecretHandoffRoundTripAndRotation() {
    const string secret44 = "01234567890123456789012345678901234567890123";
    const string rotated44 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqr";

    uchar encoded[];
    Check(!SecretHandoffEncode("", encoded), "empty secret is not encoded for handoff");
    Check(SecretHandoffEncode(secret44, encoded) && ArraySize(encoded) == 4 + 44,
          "handoff encoding keeps the full 44-character secret");

    string received = "";
    bool ok = HandoffRoundTrip("mt5bridge_selftest", secret44, received);
    Check(ok, "protected handoff round-trips a 44-character secret");
    Check(received == secret44,
          "44-character secret arrives intact without 63-character variable-name truncation");

    string rotated_received = "";
    ok = HandoffRoundTrip("mt5bridge_selftest_rot", rotated44, rotated_received);
    Check(ok, "protected handoff round-trips a rotated secret");
    Check(rotated_received == rotated44, "rotated 44-character secret arrives intact");
    Check(rotated_received != received, "rotation replaces the previous secret without stale values");
}

void TestLegacyGlobalNamesAndRotation() {
    const string old_name = "MT5_BRIDGE_PIPE_SECRET_" + "old-rotated-secret";
    const string new_name = "MT5_BRIDGE_PIPE_SECRET_" + "new-rotated-secret";
    const string truncated = "MT5_BRIDGE_PIPE_SECRET_0123456789012345678901234567890123456789";

    Check(SecretIsLegacyGlobalName(old_name), "legacy secret variable is recognized for cleanup");
    Check(SecretIsLegacyGlobalName(new_name), "renamed secret variable is recognized for cleanup");
    Check(SecretIsLegacyGlobalName(truncated), "63-character truncated legacy variable is recognized");
    Check(!SecretIsLegacyGlobalName("MT5Bridge_KS_baseline_date"),
          "unrelated terminal global variables are not deleted");
    Check(!SecretIsLegacyGlobalName("mt5_bridge_pipe_secret_lowercase"),
          "cleanup matches the legacy prefix case-sensitively");

    const string old_var = LEGACY_SECRET_GLOBAL_PREFIX + "rotation_test_old";
    const string new_var = LEGACY_SECRET_GLOBAL_PREFIX + "rotation_test_new";
    const string keep_var = "MT5Bridge_SecretTest_Keep";
    GlobalVariableSet(old_var, 1.0);
    GlobalVariableSet(new_var, 1.0);
    GlobalVariableSet(keep_var, 1.0);
    int removed = CleanupLegacySecretGlobals();
    Check(removed >= 2, "cleanup reports removed legacy variables");
    Check(!GlobalVariableCheck(old_var) && !GlobalVariableCheck(new_var),
          "cleanup removes old and rotated legacy secret variables");
    Check(GlobalVariableCheck(keep_var), "cleanup preserves unrelated terminal variables");
    GlobalVariableDel(keep_var);
}

void OnStart() {
    TestSecretStrength();
    TestSecretWarningDoesNotEchoValue();
    TestSecretHandoffPipeName();
    TestSecretHandoffRoundTripAndRotation();
    TestLegacyGlobalNamesAndRotation();
    Print("test_secret_handling: ", g_checks - g_failures, "/", g_checks, " checks passed");
    if (g_failures > 0) {
        Print("test_secret_handling: ", g_failures, " checks FAILED");
    }
}
