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

void TestConversionRespectsConfig() {
    const datetime server_time = (datetime)1700000000;
    const long server_msc = 1700000000123;
    const long offset_seconds = 7200;

    Check(ConvertServerTimeToUTCWithConfig(server_time, false, offset_seconds) == server_time,
          "calendar timestamp stays raw server time when conversion is disabled");
    Check(ConvertServerTimeToUTCWithConfig(server_time, true, offset_seconds) ==
          (datetime)((long)server_time - offset_seconds),
          "calendar timestamp is normalized when conversion is enabled");

    Check(ConvertTickTimeMscToUTCWithConfig(server_time, server_msc, false, offset_seconds) == server_msc,
          "tick timestamp is not shifted when conversion is disabled");
    Check(ConvertTickTimeMscToUTCWithConfig(server_time, server_msc, true, offset_seconds) ==
          server_msc - offset_seconds * 1000,
          "tick timestamp is normalized when conversion is enabled");

    Check(ConvertTickTimeMscToUTCWithConfig(server_time, 0, false, offset_seconds) ==
          (long)server_time * 1000,
          "tick timestamp falls back to raw seconds when conversion is disabled");
    Check(ConvertTickTimeMscToUTCWithConfig(server_time, 0, true, offset_seconds) ==
          (long)server_time * 1000 - offset_seconds * 1000,
          "tick timestamp fallback is normalized when conversion is enabled");
}

void OnStart() {
    TestGetServerUtcOffsetRange();
    TestConvertServerTimeToUTCValid();
    TestConversionRespectsConfig();
    Print("test_market_data_utc: ", g_checks - g_failures, "/", g_checks, " checks passed");
    if (g_failures > 0) {
        Print("test_market_data_utc: ", g_failures, " checks FAILED");
    }
}
