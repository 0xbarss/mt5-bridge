//+------------------------------------------------------------------+
//| MarketData_Account.mqh                                           |
//| MT5 Bridge — account info handler.                               |
//+------------------------------------------------------------------+
void HandleAccount(long h) {
    uchar data[];
    PackI64(data, AccountInfoInteger(ACCOUNT_LOGIN));
    PackI32(data, (int)AccountInfoInteger(ACCOUNT_TRADE_MODE));
    PackF64(data, (double)AccountInfoInteger(ACCOUNT_LEVERAGE));
    PackI32(data, (int)AccountInfoInteger(ACCOUNT_LIMIT_ORDERS));
    PackI32(data, (int)AccountInfoInteger(ACCOUNT_MARGIN_SO_MODE));
    PackU8(data, (uchar)(AccountInfoInteger(ACCOUNT_TRADE_ALLOWED) != 0 ? 1 : 0));
    PackU8(data, (uchar)(AccountInfoInteger(ACCOUNT_TRADE_EXPERT) != 0 ? 1 : 0));
    PackI32(data, (int)AccountInfoInteger(ACCOUNT_MARGIN_MODE));
    PackI32(data, (int)AccountInfoInteger(ACCOUNT_CURRENCY_DIGITS));
    PackU8(data, (uchar)(AccountInfoInteger(ACCOUNT_FIFO_CLOSE) != 0 ? 1 : 0));
    PackF64(data, AccountInfoDouble(ACCOUNT_BALANCE));
    PackF64(data, AccountInfoDouble(ACCOUNT_CREDIT));
    PackF64(data, AccountInfoDouble(ACCOUNT_PROFIT));
    PackF64(data, AccountInfoDouble(ACCOUNT_EQUITY));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_FREE));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_LEVEL));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_SO_CALL));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_SO_SO));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_INITIAL));
    PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_MAINTENANCE));
    PackF64(data, AccountInfoDouble(ACCOUNT_ASSETS));
    PackF64(data, AccountInfoDouble(ACCOUNT_LIABILITIES));
    PackF64(data, AccountInfoDouble(ACCOUNT_COMMISSION_BLOCKED));
    PackStr(data, AccountInfoString(ACCOUNT_NAME));
    PackStr(data, AccountInfoString(ACCOUNT_SERVER));
    PackStr(data, AccountInfoString(ACCOUNT_CURRENCY));
    PackStr(data, AccountInfoString(ACCOUNT_COMPANY));
    SendOkData(h, data, (uint)ArraySize(data));
}
