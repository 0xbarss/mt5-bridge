//+------------------------------------------------------------------+
//| Orders_Check.mqh                                                 |
//| MT5 Bridge — pre-trade check and calculation handlers.           |
//+------------------------------------------------------------------+

// Handles CMD_ORDER_CALC_MARGIN (37): request [uchar side][str symbol][double volume][double price],
// response [double margin] (status 1) or SendError (status -1).
void HandleOrderCalcMargin(long h, const uchar &payload[], uint len) {    int off = 0;
    uchar side = 0;
    string sym = "";
    double volume = 0.0, price = 0.0;

    if (!SafeUnpackU8(payload, off, len, side) ||
        !SafeUnpackStr(payload, off, len, sym) ||
        !SafeUnpackF64(payload, off, len, volume) ||
        !SafeUnpackF64(payload, off, len, price)) {
        Print("MT5Bridge: OrderCalcMargin — malformed request (cmd=", g_current_cmd, ")");
        SendError(h);
        return;
    }

    // Validate side: 0=Buy, 1=Sell (market order types only).
    if (side != 0 && side != 1) {
        Print("MT5Bridge: OrderCalcMargin — invalid side ", (int)side, " for symbol ", sym);
        SendError(h);
        return;
    }

    // Validate symbol non-empty.
    if (StringLen(sym) == 0) {
        Print("MT5Bridge: OrderCalcMargin — empty symbol");
        SendError(h);
        return;
    }

    // Validate volume and price.
    if (!MathIsValidNumber(volume) || volume <= 0.0) {
        Print("MT5Bridge: OrderCalcMargin — invalid volume ", volume, " for symbol ", sym);
        SendError(h);
        return;
    }
    if (!MathIsValidNumber(price) || price <= 0.0) {
        Print("MT5Bridge: OrderCalcMargin — invalid price ", price, " for symbol ", sym);
        SendError(h);
        return;
    }

    // Ensure the symbol is available for calculation.
    if (!EnsureSymbolAvailable(sym)) {
        SendError(h);
        return;
    }

    double margin = 0.0;
    if (!OrderCalcMargin((ENUM_ORDER_TYPE)side, sym, volume, price, margin)) {
        Print("MT5Bridge: OrderCalcMargin failed for symbol=", sym, " side=", (int)side,
              " volume=", volume, " price=", price, " error=", GetLastError());
        SendError(h);
        return;
    }

    if (!MathIsValidNumber(margin) || margin < 0.0) {
        Print("MT5Bridge: OrderCalcMargin returned invalid margin=", margin, " for symbol=", sym);
        SendError(h);
        return;
    }

    uchar data[];
    PackF64(data, margin);
    SendOkData(h, data, (uint)ArraySize(data));
}

// Handles CMD_ORDER_CALC_PROFIT (38): request [uchar side][str symbol][double volume][double open][double close],
// response [double profit] (status 1) or SendError (status -1).
void HandleOrderCalcProfit(long h, const uchar &payload[], uint len) {
    int off = 0;
    uchar side = 0;
    string sym = "";
    double volume = 0.0, open = 0.0, close = 0.0;

    if (!SafeUnpackU8(payload, off, len, side) ||
        !SafeUnpackStr(payload, off, len, sym) ||
        !SafeUnpackF64(payload, off, len, volume) ||
        !SafeUnpackF64(payload, off, len, open) ||
        !SafeUnpackF64(payload, off, len, close)) {
        Print("MT5Bridge: OrderCalcProfit — malformed request (cmd=", g_current_cmd, ")");
        SendError(h);
        return;
    }

    // Validate side: 0=Buy, 1=Sell (market order types only).
    if (side != 0 && side != 1) {
        Print("MT5Bridge: OrderCalcProfit — invalid side ", (int)side, " for symbol ", sym);
        SendError(h);
        return;
    }

    // Validate symbol non-empty.
    if (StringLen(sym) == 0) {
        Print("MT5Bridge: OrderCalcProfit — empty symbol");
        SendError(h);
        return;
    }

    // Validate volume, open, close.
    if (!MathIsValidNumber(volume) || volume <= 0.0) {
        Print("MT5Bridge: OrderCalcProfit — invalid volume ", volume, " for symbol ", sym);
        SendError(h);
        return;
    }
    if (!MathIsValidNumber(open) || open <= 0.0) {
        Print("MT5Bridge: OrderCalcProfit — invalid open price ", open, " for symbol ", sym);
        SendError(h);
        return;
    }
    if (!MathIsValidNumber(close) || close <= 0.0) {
        Print("MT5Bridge: OrderCalcProfit — invalid close price ", close, " for symbol ", sym);
        SendError(h);
        return;
    }

    // Ensure the symbol is available for calculation.
    if (!EnsureSymbolAvailable(sym)) {
        SendError(h);
        return;
    }

    double profit = 0.0;
    if (side == 0) {
        profit = (close - open) * volume;
    } else {
        profit = (open - close) * volume;
    }

    if (!MathIsValidNumber(profit)) {
        Print("MT5Bridge: OrderCalcProfit returned invalid profit=", profit, " for symbol=", sym);
        SendError(h);
        return;
    }

    uchar data[];
    PackF64(data, profit);
    SendOkData(h, data, (uint)ArraySize(data));
}

// Handles CMD_ORDER_CHECK (36): request [uchar side][str symbol][double volume][double price],
// response [Mt5OrderCheckResult] (84 bytes, status 1) or SendError (status -1).
// Dry-run: retcode, balance, equity, profit, margin, margin_free, margin_level, comment.
void HandleOrderCheck(long h, const uchar &payload[], uint len) {
    int off = 0;
    uchar side = 0;
    string sym = "";
    double volume = 0.0, price = 0.0;

    if (!SafeUnpackU8(payload, off, len, side) ||
        !SafeUnpackStr(payload, off, len, sym) ||
        !SafeUnpackF64(payload, off, len, volume) ||
        !SafeUnpackF64(payload, off, len, price)) {
        Print("MT5Bridge: OrderCheck — malformed request (cmd=", g_current_cmd, ")");
        SendError(h);
        return;
    }

    // Validate side: 0=Buy, 1=Sell (market order types only).
    if (side != 0 && side != 1) {
        Print("MT5Bridge: OrderCheck — invalid side ", (int)side, " for symbol ", sym);
        SendError(h);
        return;
    }

    // Validate symbol non-empty.
    if (StringLen(sym) == 0) {
        Print("MT5Bridge: OrderCheck — empty symbol");
        SendError(h);
        return;
    }

    // Validate volume and price.
    if (!MathIsValidNumber(volume) || volume <= 0.0) {
        Print("MT5Bridge: OrderCheck — invalid volume ", volume, " for symbol ", sym);
        SendError(h);
        return;
    }
    if (!MathIsValidNumber(price) || price <= 0.0) {
        Print("MT5Bridge: OrderCheck — invalid price ", price, " for symbol ", sym);
        SendError(h);
        return;
    }

    // Ensure the symbol is available for checking.
    if (!EnsureSymbolAvailable(sym)) {
        SendError(h);
        return;
    }

    // Build MqlTradeRequest and call OrderCheck (dry-run, no execution).
    MqlTradeRequest req;
    ZeroMemory(req);
    req.action = TRADE_ACTION_DEAL;
    req.type = (ENUM_ORDER_TYPE)side;
    req.symbol = sym;
    req.volume = volume;
    req.price = price;

    MqlTradeCheckResult check;
    ZeroMemory(check);
    if (!OrderCheck(req, check)) {
        Print("MT5Bridge: OrderCheck failed for symbol=", sym, " side=", (int)side,
              " volume=", volume, " price=", price, " error=", GetLastError());
        SendError(h);
        return;
    }

    uchar data[];
    PackU32(data, check.retcode);
    PackF64(data, check.balance);
    PackF64(data, check.equity);
    PackF64(data, check.profit);
    PackF64(data, check.margin);
    PackF64(data, check.margin_free);
    PackF64(data, check.margin_level);

    // comment: fixed 32-byte NUL-padded buffer
    PackFixedString32(data, check.comment);

    SendOkData(h, data, (uint)ArraySize(data));
}
