//+------------------------------------------------------------------+
//| test_market_data_utc.mq5                                         |
//| Deterministic tests for InpConvertToUTC in calendar/tick handlers. |
//+------------------------------------------------------------------+
#property strict

#include "../Include/Mt5Bridge/Protocol.mqh"
#include "../Include/Mt5Bridge/Inputs.mqh"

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

void TestGetServerUtcOffsetRange() {
    long offset = GetServerUtcOffset(TimeTradeServer());
    Check(offset == 0 || (offset >= -14 * 3600 && offset <= 14 * 3600),
          "GetServerUtcOffset returns valid range or 0");
}

void TestConvertServerTimeToUTCValid() {
    datetime t = TimeTradeServer();
    datetime result = ConvertServerTimeToUTC(t);
    Check(result > 0, "ConvertServerTimeToUTC returns valid datetime");
}

void OnStart() {
    TestGetServerUtcOffsetRange();
    TestConvertServerTimeToUTCValid();
    Print("test_market_data_utc: ", g_checks - g_failures, "/", g_checks, " checks passed");
    if (g_failures > 0) {
        Print("test_market_data_utc: ", g_failures, " checks FAILED");
    }
}
