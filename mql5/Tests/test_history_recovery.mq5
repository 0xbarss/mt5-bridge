//+------------------------------------------------------------------+
//| test_history_recovery.mq5                                        |
//| Deterministic regression tests for snapped SL/TP history lookup. |
//+------------------------------------------------------------------+
#property strict

#include "../Include/Mt5Bridge/Protocol.mqh"
#include "../Include/Mt5Bridge/Inputs.mqh"
#include "../Include/Mt5Bridge/Orders_Cache.mqh"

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

void TestUnalignedStopsMatchAfterCacheReset() {
    const string sym = "XAUUSD";
    const string cid = "7K3M2P9Q4R2XZ";
    const string comment = "cid:" + cid;
    const int otype = 0;
    const double tick_size = 0.25;
    const int digits = 2;
    const double raw_sl = 100.10;
    const double raw_tp = 105.10;

    const double stored_sl = SnapHistoricalStopValue(raw_sl, tick_size, digits, otype, true);
    const double stored_tp = SnapHistoricalStopValue(raw_tp, tick_size, digits, otype, false);
    Check(MathAbs(stored_sl - 100.00) < 1e-8, "buy SL snaps down to the tick grid");
    Check(MathAbs(stored_tp - 105.25) < 1e-8, "buy TP snaps up to the tick grid");
    Check(MathAbs(stored_sl - raw_sl) > 1e-8 && MathAbs(stored_tp - raw_tp) > 1e-8,
          "regression values are unaligned with the tick grid");

    const string raw_fp = BuildOrderFingerprint(
        sym, otype, 0.10, 0.0, raw_sl, raw_tp, 0.0, comment,
        10, 0, 20240101, 0, 0, 0, 0, 0);
    CacheOrderExecution(cid, sym, otype, 0.10, raw_fp, TRADE_RETCODE_DONE,
                        11, 22, 33, 0.10, 100.0);
    Check(FindCachedOrderIndex(cid) >= 0, "cached execution is present before restart");

    // Simulate an EA restart that loses the in-memory order cache.
    g_order_cache_count = 0;
    g_order_cache_head = 0;
    Check(FindCachedOrderIndex(cid) < 0, "in-memory order cache is empty after restart");
    Check(ExtractClientOrderId(comment) == cid, "client order id survives in the order comment");
    Check(HistoricalStopsMatch(stored_sl, stored_tp, raw_sl, raw_tp, tick_size, digits, otype),
          "history recovery matches stored snapped SL/TP after restart");

    const string retry_fp = BuildOrderFingerprint(
        sym, otype, 0.10, 0.0, raw_sl, raw_tp, 0.0, comment,
        10, 0, 20240101, 0, 0, 0, 0, 0);
    const string snapped_fp = BuildOrderFingerprint(
        sym, otype, 0.10, 0.0, stored_sl, stored_tp, 0.0, comment,
        10, 0, 20240101, 0, 0, 0, 0, 0);
    Check(raw_fp == retry_fp, "raw retry reproduces the original request fingerprint");
    Check(raw_fp != snapped_fp, "request fingerprint uses raw values rather than snapped stops");
}

void TestSnapDirectionsAndMismatches() {
    const double tick_size = 0.25;
    const int digits = 2;
    const double raw_sl = 100.10;
    const double raw_tp = 105.10;

    const double sell_sl = SnapHistoricalStopValue(raw_sl, tick_size, digits, 1, true);
    const double sell_tp = SnapHistoricalStopValue(raw_tp, tick_size, digits, 1, false);
    Check(MathAbs(sell_sl - 100.25) < 1e-8, "sell SL snaps up to the tick grid");
    Check(MathAbs(sell_tp - 105.00) < 1e-8, "sell TP snaps down to the tick grid");

    const double pending_sl = SnapHistoricalStopValue(raw_sl, tick_size, digits, 2, true);
    const double pending_tp = SnapHistoricalStopValue(raw_tp, tick_size, digits, 2, false);
    Check(MathAbs(pending_sl - 100.00) < 1e-8, "buy-limit SL uses buy-side snapping");
    Check(MathAbs(pending_tp - 105.25) < 1e-8, "buy-limit TP uses buy-side snapping");

    Check(!HistoricalStopsMatch(100.25, 105.25, raw_sl, raw_tp, tick_size, digits, 0),
          "mismatched stored SL rejects history recovery");
    Check(!HistoricalStopsMatch(100.00, 105.00, raw_sl, raw_tp, tick_size, digits, 0),
          "mismatched stored TP rejects history recovery");
}

void TestZeroStopsMatch() {
    Check(HistoricalStopsMatch(0.0, 0.0, 0.0, 0.0, 0.25, 2, 0),
          "empty stops match after snapping");
    Check(HistoricalStopsMatch(0.0, 0.0, 0.0, 0.0, 0.0, 5, 1),
          "empty stops match when the symbol has no tick size");
}

void OnStart() {
    TestUnalignedStopsMatchAfterCacheReset();
    TestSnapDirectionsAndMismatches();
    TestZeroStopsMatch();
    Print("test_history_recovery: ", g_checks - g_failures, "/", g_checks, " checks passed");
    if (g_failures > 0) {
        Print("test_history_recovery: ", g_failures, " checks FAILED");
    }
}
