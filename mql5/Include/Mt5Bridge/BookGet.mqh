//+------------------------------------------------------------------+
//| BookGet.mqh                                                      |
//| MT5 Bridge — one-shot DOM snapshot handler (CMD_BOOK_GET, 40).   |
//+------------------------------------------------------------------+

// Handles CMD_BOOK_GET (40):
//   Request : [str symbol]  (length-prefixed UTF-8 symbol name)
//   Response: [u32 count][level x count] where each level is
//             [i32 book_type][f64 price][f64 volume][f64 volume_real] (28 bytes)
//             book_type: 1 = buy/bid side, 2 = sell/ask side (matches OnBookEvent encoding).
void HandleBookGet(long h, const uchar &payload[], uint len) {
   int   off   = 0;
   string sym  = "";

   if (!SafeUnpackStr(payload, off, len, sym) || StringLen(sym) == 0) {
      Print("MT5Bridge: BookGet — malformed request (cmd=", g_current_cmd, ")");
      SendError(h);
      return;
   }

   // Ensure the symbol is available and present in the terminal's market book.
   if (!EnsureSymbolAvailable(sym)) {
      SendError(h);
      return;
   }
   MarketBookAdd(sym);

   MqlBookInfo book[];
   if (!MarketBookGet(sym, book)) {
      Print("MT5Bridge: BookGet failed for symbol=", sym, " error=", GetLastError());
      SendError(h);
      return;
   }

   int     count  = ArraySize(book);
   uchar   data[];
   PackU32(data, (uint)count);
   for (int i = 0; i < count; i++) {
      // book_type: 1 = buy/bid side, 2 = sell/ask side (matches OnBookEvent encoding).
      int bt = (book[i].type == BOOK_TYPE_BUY) ? 1 : 2;
      PackI32(data, bt);
      PackF64(data, book[i].price);
      PackF64(data, (double)book[i].volume);
      PackF64(data, book[i].volume_real);
   }

   SendOkData(h, data, (uint)ArraySize(data));
}
