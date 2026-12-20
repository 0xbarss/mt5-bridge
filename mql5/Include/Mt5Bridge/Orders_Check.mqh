//+------------------------------------------------------------------+
//| Orders_Check.mqh                                                 |
//| MT5 Bridge — pre-trade calculation handlers (OrderCalcMargin).   |
//+------------------------------------------------------------------+

// Handles CMD_ORDER_CALC_MARGIN (37): request [uchar side][str symbol][double volume][double price],
// response [double margin] (status 1) or SendError (status -1).
void HandleOrderCalcMargin(long h, const uchar &payload[], uint len) {
    int off = 0;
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
