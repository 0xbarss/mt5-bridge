//+------------------------------------------------------------------+
//| Orders_Modify.mqh                                                |
//| MT5 Bridge — order modify handler.                               |
//+------------------------------------------------------------------+

void SendModifyError(long h, uint retcode, ulong ticket, bool is_position) {
    uchar data[];
    PackU32(data, retcode);
    PackU64(data, 0);
    PackU64(data, (is_position ? 0 : ticket));
    PackU64(data, (is_position ? ticket : 0));
    PackF64(data, 0.0);
    PackF64(data, 0.0);
    PackF64(data, 0.0);
    PackF64(data, 0.0);
    PackFixedString32(data, "");
    PackU64(data, 0);
    PackU32(data, 0);
    SendResponse(h, -1, data, (uint)ArraySize(data));
}

void HandleOrderModify(long h, const uchar &payload[], uint len) {
    int off = 0;
    ulong ticket = 0;
    uchar sl_mode = WIRE_LEVEL_KEEP;
    double sl = 0.0;
    uchar tp_mode = WIRE_LEVEL_KEEP;
    double tp = 0.0;
    uchar price_mode = WIRE_LEVEL_KEEP;
    double price = 0.0;
    uchar exp_mode = WIRE_LEVEL_KEEP;
    datetime expiration = 0;
    uchar stoplimit_mode = WIRE_LEVEL_KEEP;
    double stoplimit = 0.0;

    if (!SafeUnpackU64(payload, off, len, ticket)) {
        SendError(h);
        return;
    }
    if (!SafeUnpackU8(payload, off, len, sl_mode)) {
        SendError(h);
        return;
    }
    if (!SafeUnpackF64(payload, off, len, sl)) {
        SendError(h);
        return;
    }
    if (!SafeUnpackU8(payload, off, len, tp_mode)) {
        SendError(h);
        return;
    }
    if (!SafeUnpackF64(payload, off, len, tp)) {
        SendError(h);
        return;
    }

    ulong req_magic = 0;
    if ((uint)off + 8 <= len) {
        SafeUnpackU64(payload, off, len, req_magic);
    }
    if ((uint)off + 1 <= len) {
        SafeUnpackU8(payload, off, len, price_mode);
    }
    if ((uint)off + 8 <= len) {
        SafeUnpackF64(payload, off, len, price);
    }
    if ((uint)off + 1 <= len) {
        SafeUnpackU8(payload, off, len, exp_mode);
    }
    if ((uint)off + 8 <= len) {
        SafeUnpackI64(payload, off, len, expiration);
    }
    if ((uint)off + 1 <= len) {
        SafeUnpackU8(payload, off, len, stoplimit_mode);
    }
    if ((uint)off + 8 <= len) {
        SafeUnpackF64(payload, off, len, stoplimit);
    }

    MqlTradeRequest req = {};
    MqlTradeResult res = {};
    bool ok = false;
    bool is_position = false;

    if (PositionSelectByTicket(ticket)) {
        is_position = true;
        long pos_magic = PositionGetInteger(POSITION_MAGIC);
        if (req_magic > 0 && pos_magic != (long)req_magic) {
            Print("MT5Bridge: rejected modify — position ticket ", ticket, " magic (", pos_magic,
                  ") does not match requested magic (", req_magic, ")");
            SendModifyError(h, 10013, ticket, true);
            return;
        } else if (InpEnforceMagicNumber && InpMagicNumber > 0 && pos_magic != InpMagicNumber) {
            Print("MT5Bridge: rejected modify — position ticket ", ticket, " magic (", pos_magic,
                  ") does not match EA magic (", InpMagicNumber, ")");
            SendModifyError(h, 10013, ticket, true);
            return;
        } else if (InpMagicNumber > 0 && pos_magic != InpMagicNumber) {
            Print("MT5Bridge: warning — modifying position ticket ", ticket, " magic (", pos_magic,
                  ") does not match EA magic (", InpMagicNumber, ")");
        }

        string sym   = PositionGetString(POSITION_SYMBOL);
        ENUM_POSITION_TYPE ptype = (ENUM_POSITION_TYPE)PositionGetInteger(POSITION_TYPE);
        double bid = SymbolInfoDouble(sym, SYMBOL_BID);
        double ask = SymbolInfoDouble(sym, SYMBOL_ASK);
        double point = SymbolInfoDouble(sym, SYMBOL_POINT);
        double tick_size = SymbolInfoDouble(sym, SYMBOL_TRADE_TICK_SIZE);
        if (tick_size <= 0.0) tick_size = point;
        long stops_lvl = SymbolInfoInteger(sym, SYMBOL_TRADE_STOPS_LEVEL);
        double min_dist = (stops_lvl > 0 && point > 0.0) ? (stops_lvl * point) : 0.0;

        int sym_digits = (int)SymbolInfoInteger(sym, SYMBOL_DIGITS);
        double cur_sl = PositionGetDouble(POSITION_SL);
        double cur_tp = PositionGetDouble(POSITION_TP);
        const bool buy_side = (ptype == POSITION_TYPE_BUY);

        double target_sl = cur_sl;
        if (sl_mode == WIRE_LEVEL_CLEAR) {
            if (InpRequireStopLoss) {
                Print("MT5Bridge: rejected modify — clearing SL requires stop loss — ticket=", ticket);
                SendModifyError(h, 10016, ticket, true); // TRADE_RETCODE_INVALID_STOPS
                return;
            }
            target_sl = 0.0;
        } else if (sl_mode == WIRE_LEVEL_SET) {
            target_sl = (sl > 0.0)
                ? SnapToTick(sl, tick_size, sym_digits, buy_side ? SNAP_DOWN : SNAP_UP)
                : 0.0;
            if (target_sl != sl) {
                Print("MT5Bridge: modify SL ", DoubleToString(sl, sym_digits),
                      " snapped to ", DoubleToString(target_sl, sym_digits),
                      " (tick size ", DoubleToString(tick_size, sym_digits), ") for sym=", sym);
            }
        }

        double target_tp = cur_tp;
        if (tp_mode == WIRE_LEVEL_CLEAR) {
            target_tp = 0.0;
        } else if (tp_mode == WIRE_LEVEL_SET) {
            target_tp = (tp > 0.0)
                ? SnapToTick(tp, tick_size, sym_digits, buy_side ? SNAP_UP : SNAP_DOWN)
                : 0.0;
            if (target_tp != tp) {
                Print("MT5Bridge: modify TP ", DoubleToString(tp, sym_digits),
                      " snapped to ", DoubleToString(target_tp, sym_digits),
                      " (tick size ", DoubleToString(tick_size, sym_digits), ") for sym=", sym);
            }
        }

        if (ptype == POSITION_TYPE_BUY) {
            if (target_sl > 0.0 && (bid - target_sl) < min_dist - 1e-8) {
                Print("MT5Bridge: modify Buy SL ", DoubleToString(target_sl, 5), " violates stops level from bid ", DoubleToString(bid, 5), " for sym=", sym);
                SendModifyError(h, 10016, ticket, true); // TRADE_RETCODE_INVALID_STOPS
                return;
            }
            if (target_tp > 0.0 && (target_tp - bid) < min_dist - 1e-8) {
                Print("MT5Bridge: modify Buy TP ", DoubleToString(target_tp, 5), " violates stops level from bid ", DoubleToString(bid, 5), " for sym=", sym);
                SendModifyError(h, 10016, ticket, true); // TRADE_RETCODE_INVALID_STOPS
                return;
            }
        } else if (ptype == POSITION_TYPE_SELL) {
            if (target_sl > 0.0 && (target_sl - ask) < min_dist - 1e-8) {
                Print("MT5Bridge: modify Sell SL ", DoubleToString(target_sl, 5), " violates stops level from ask ", DoubleToString(ask, 5), " for sym=", sym);
                SendModifyError(h, 10016, ticket, true); // TRADE_RETCODE_INVALID_STOPS
                return;
            }
            if (target_tp > 0.0 && (ask - target_tp) < min_dist - 1e-8) {
                Print("MT5Bridge: modify Sell TP ", DoubleToString(target_tp, 5), " violates stops level from ask ", DoubleToString(ask, 5), " for sym=", sym);
                SendModifyError(h, 10016, ticket, true); // TRADE_RETCODE_INVALID_STOPS
                return;
            }
        }

        req.action   = TRADE_ACTION_SLTP;
        req.position = ticket;
        req.symbol   = sym;
        req.sl       = target_sl;
        req.tp       = target_tp;
        req.magic    = (pos_magic > 0) ? pos_magic : InpMagicNumber;
        ok = OrderSend(req, res);
    } else if (OrderSelect(ticket)) {
        long ord_magic = OrderGetInteger(ORDER_MAGIC);
        if (req_magic > 0 && ord_magic != (long)req_magic) {
            Print("MT5Bridge: rejected modify — pending order ticket ", ticket, " magic (", ord_magic,
                  ") does not match requested magic (", req_magic, ")");
            SendModifyError(h, 10013, ticket, false);
            return;
        } else if (InpEnforceMagicNumber && InpMagicNumber > 0 && ord_magic != InpMagicNumber) {
            Print("MT5Bridge: rejected modify — pending order ticket ", ticket, " magic (", ord_magic,
                  ") does not match EA magic (", InpMagicNumber, ")");
            SendModifyError(h, 10013, ticket, false);
            return;
        } else if (InpMagicNumber > 0 && ord_magic != InpMagicNumber) {
            Print("MT5Bridge: warning — modifying pending order ticket ", ticket, " magic (", ord_magic,
                  ") does not match EA magic (", InpMagicNumber, ")");
        }

        string sym   = OrderGetString(ORDER_SYMBOL);
        ENUM_ORDER_TYPE otype = (ENUM_ORDER_TYPE)OrderGetInteger(ORDER_TYPE);
        double ord_price = OrderGetDouble(ORDER_PRICE_OPEN);
        double point = SymbolInfoDouble(sym, SYMBOL_POINT);
        double tick_size = SymbolInfoDouble(sym, SYMBOL_TRADE_TICK_SIZE);
        if (tick_size <= 0.0) tick_size = point;
        long stops_lvl = SymbolInfoInteger(sym, SYMBOL_TRADE_STOPS_LEVEL);
        double min_dist = (stops_lvl > 0 && point > 0.0) ? (stops_lvl * point) : 0.0;

        int sym_digits = (int)SymbolInfoInteger(sym, SYMBOL_DIGITS);
        double cur_sl = OrderGetDouble(ORDER_SL);
        double cur_tp = OrderGetDouble(ORDER_TP);
        const bool buy_side = IsBuySideOrder(otype);

        double target_sl = cur_sl;
        if (sl_mode == WIRE_LEVEL_CLEAR) {
            if (InpRequireStopLoss) {
                Print("MT5Bridge: rejected modify — clearing SL requires stop loss — ticket=", ticket);
                SendModifyError(h, 10016, ticket, false); // TRADE_RETCODE_INVALID_STOPS
                return;
            }
            target_sl = 0.0;
        } else if (sl_mode == WIRE_LEVEL_SET) {
            target_sl = (sl > 0.0)
                ? SnapToTick(sl, tick_size, sym_digits, buy_side ? SNAP_DOWN : SNAP_UP)
                : 0.0;
            if (target_sl != sl) {
                Print("MT5Bridge: modify pending SL ", DoubleToString(sl, sym_digits),
                      " snapped to ", DoubleToString(target_sl, sym_digits),
                      " (tick size ", DoubleToString(tick_size, sym_digits), ") for sym=", sym);
            }
        }

        double target_tp = cur_tp;
        if (tp_mode == WIRE_LEVEL_CLEAR) {
            target_tp = 0.0;
        } else if (tp_mode == WIRE_LEVEL_SET) {
            target_tp = (tp > 0.0)
                ? SnapToTick(tp, tick_size, sym_digits, buy_side ? SNAP_UP : SNAP_DOWN)
                : 0.0;
            if (target_tp != tp) {
                Print("MT5Bridge: modify pending TP ", DoubleToString(tp, sym_digits),
                      " snapped to ", DoubleToString(target_tp, sym_digits),
                      " (tick size ", DoubleToString(tick_size, sym_digits), ") for sym=", sym);
            }
        }

        if (tick_size > 0.0) {
            if (target_sl > 0.0 && MathAbs(target_sl / tick_size - MathRound(target_sl / tick_size)) > 1e-4) {
                Print("MT5Bridge: modify pending SL ", DoubleToString(target_sl, 5), " not aligned to tick size ", DoubleToString(tick_size, 5), " for sym=", sym);
                SendModifyError(h, 10015, ticket, false); // TRADE_RETCODE_INVALID_PRICE
                return;
            }
            if (target_tp > 0.0 && MathAbs(target_tp / tick_size - MathRound(target_tp / tick_size)) > 1e-4) {
                Print("MT5Bridge: modify pending TP ", DoubleToString(target_tp, 5), " not aligned to tick size ", DoubleToString(tick_size, 5), " for sym=", sym);
                SendModifyError(h, 10015, ticket, false); // TRADE_RETCODE_INVALID_PRICE
                return;
            }
        }

        // Pending order price modification.
        double target_price = ord_price;
        if (price_mode == WIRE_LEVEL_CLEAR) {
            target_price = 0.0;
        } else if (price_mode == WIRE_LEVEL_SET) {
            target_price = (price > 0.0)
                ? SnapToTick(price, tick_size, sym_digits)
                : 0.0;
            if (target_price != price) {
                Print("MT5Bridge: modify pending price ", DoubleToString(price, sym_digits),
                      " snapped to ", DoubleToString(target_price, sym_digits),
                      " (tick size ", DoubleToString(tick_size, sym_digits), ") for sym=", sym);
            }
        }

        // Pending order expiration modification.
        datetime target_expiration = (datetime)OrderGetInteger(ORDER_TIME_EXPIRATION);
        if (exp_mode == WIRE_LEVEL_CLEAR) {
            target_expiration = 0;
        } else if (exp_mode == WIRE_LEVEL_SET) {
            target_expiration = expiration;
        }

        // Pending order stoplimit modification.
        double target_stoplimit = OrderGetDouble(ORDER_PRICE_STOPLIMIT);
        if (stoplimit_mode == WIRE_LEVEL_CLEAR) {
            target_stoplimit = 0.0;
        } else if (stoplimit_mode == WIRE_LEVEL_SET) {
            target_stoplimit = (stoplimit > 0.0)
                ? SnapToTick(stoplimit, tick_size, sym_digits)
                : 0.0;
        }

        if (otype == ORDER_TYPE_BUY_LIMIT || otype == ORDER_TYPE_BUY_STOP) {
            if (target_sl > 0.0 && (ord_price - target_sl) < min_dist - 1e-8) {
                Print("MT5Bridge: modify pending Buy SL violates stops level relative to price for sym=", sym);
                SendModifyError(h, 10016, ticket, false); // TRADE_RETCODE_INVALID_STOPS
                return;
            }
            if (target_tp > 0.0 && (target_tp - ord_price) < min_dist - 1e-8) {
                Print("MT5Bridge: modify pending Buy TP violates stops level relative to price for sym=", sym);
                SendModifyError(h, 10016, ticket, false); // TRADE_RETCODE_INVALID_STOPS
                return;
            }
        } else if (otype == ORDER_TYPE_SELL_LIMIT || otype == ORDER_TYPE_SELL_STOP) {
            if (target_sl > 0.0 && (target_sl - ord_price) < min_dist - 1e-8) {
                Print("MT5Bridge: modify pending Sell SL violates stops level relative to price for sym=", sym);
                SendModifyError(h, 10016, ticket, false); // TRADE_RETCODE_INVALID_STOPS
                return;
            }
            if (target_tp > 0.0 && (ord_price - target_tp) < min_dist - 1e-8) {
                Print("MT5Bridge: modify pending Sell TP violates stops level relative to price for sym=", sym);
                SendModifyError(h, 10016, ticket, false); // TRADE_RETCODE_INVALID_STOPS
                return;
            }
        }

        req.action      = TRADE_ACTION_MODIFY;
        req.order       = ticket;
        req.symbol      = sym;
        req.price       = target_price;
        req.sl          = target_sl;
        req.tp          = target_tp;
        req.type_time   = (ENUM_ORDER_TYPE_TIME)OrderGetInteger(ORDER_TYPE_TIME);
        req.expiration  = target_expiration;
        req.stoplimit   = target_stoplimit;
        req.magic       = (ord_magic > 0) ? ord_magic : InpMagicNumber;
        ok = OrderSend(req, res);
    } else {
        Print("MT5Bridge: ticket ", ticket, " not found for modify");
        SendModifyError(h, 10036, ticket, false); // TRADE_RETCODE_POSITION_CLOSED
        return;
    }

    uchar data[];
    PackU32(data, res.retcode);
    PackU64(data, res.deal);
    PackU64(data, res.order);
    PackU64(data, (is_position ? ticket : 0));
    PackF64(data, res.volume);
    PackF64(data, res.price);
    PackF64(data, res.bid);
    PackF64(data, res.ask);
    PackFixedString32(data, res.comment);
    PackU64(data, res.request_id);
    PackU32(data, res.retcode_external);

    if (ok && (res.retcode == TRADE_RETCODE_DONE ||
               res.retcode == TRADE_RETCODE_PLACED ||
               res.retcode == TRADE_RETCODE_DONE_PARTIAL)) {
        SendOkData(h, data, (uint)ArraySize(data));
    } else {
        Print("MT5Bridge: OrderModify failed — ticket=", ticket, " retcode=", res.retcode);
        SendResponse(h, -1, data, (uint)ArraySize(data));
    }
}
