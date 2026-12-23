//+------------------------------------------------------------------+
//| Orders_Send.mqh                                                  |
//| MT5 Bridge — order send handler.                                 |
//+------------------------------------------------------------------+

void ProcessOrderSendPayload(const uchar &payload[], uint len, int &out_status, uchar &out_data[], bool is_async) {
    out_status = -1;
    ArrayResize(out_data, 0);
    int off = 0;
    string sym = "";
    int otype = 0;
    double volume = 0.0, price = 0.0, sl = 0.0, tp = 0.0;
    string comment = "";

    if (!SafeUnpackStr(payload, off, len, sym) ||
        !SafeUnpackI32(payload, off, len, otype) ||
        !SafeUnpackF64(payload, off, len, volume) ||
        !SafeUnpackF64(payload, off, len, price) ||
        !SafeUnpackF64(payload, off, len, sl) ||
        !SafeUnpackF64(payload, off, len, tp) ||
        !SafeUnpackStr(payload, off, len, comment)) {
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    uint deviation = 10;
    SafeUnpackU32(payload, off, len, deviation);
    if (deviation == 0) deviation = 10;
    uint raw_deviation = deviation;
    if (InpMaxDeviation > 0 && deviation > InpMaxDeviation) {
        deviation = InpMaxDeviation;
    }

    long expiration = 0;
    SafeUnpackI64(payload, off, len, expiration);

    ulong magic = 0;
    SafeUnpackU64(payload, off, len, magic);

    // Optional trailing filling policy: 0 = auto (EA picks via GetSymbolFillingMode),
    // 1 = FOK, 2 = IOC, 3 = RETURN. Absent on older clients -> auto.
    uchar filling_wire = 0;
    if ((uint)off + 1 <= len) {
        SafeUnpackU8(payload, off, len, filling_wire);
    }

    // Optional trailing order fields appended after the filling byte:
    // stop_limit (f64), type_time (u8; 0=auto, 1=GTC, 2=DAY, 3=SPECIFIED,
    // 4=SPECIFIED_DAY), position (u64), position_by (u64). Older clients omit
    // them; absent fields keep their defaults.
    double stop_limit = 0.0;
    if ((uint)off + 8 <= len) {
        SafeUnpackF64(payload, off, len, stop_limit);
    }
    uchar type_time_wire = 0;
    if ((uint)off + 1 <= len) {
        SafeUnpackU8(payload, off, len, type_time_wire);
    }
    ulong position = 0;
    if ((uint)off + 8 <= len) {
        SafeUnpackU64(payload, off, len, position);
    }
    ulong position_by = 0;
    if ((uint)off + 8 <= len) {
        SafeUnpackU64(payload, off, len, position_by);
    }

    // Optional trailing trade action: 0 = DEAL (default), 1 = CLOSE_BY.
    // Absent on older clients -> DEAL.
    uchar trade_action_wire = 0;
    if ((uint)off + 1 <= len) {
        SafeUnpackU8(payload, off, len, trade_action_wire);
    }
    if (trade_action_wire > 1) {
        Print("MT5Bridge: invalid trade_action wire code ", (int)trade_action_wire, " for sym=", sym);
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }
    bool is_close_by = (trade_action_wire == 1);

    // Close-By requires both position and position_by to be set.
    if (is_close_by && (position == 0 || position_by == 0)) {
        Print("MT5Bridge: Close-By requires both position and position_by for sym=", sym);
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    // Idempotency check: if client_order_id was passed, check cache to prevent duplicate fills
    string cid = "";
    if (StringLen(comment) > 0) {
        cid = ExtractClientOrderId(comment);
    }

    string req_fp = "";
    if (StringLen(cid) > 0) {
        req_fp = BuildOrderFingerprint(
            sym, otype, volume, price, sl, tp, stop_limit, comment,
            raw_deviation, expiration, magic, filling_wire, type_time_wire,
            position, position_by, trade_action_wire
        );
    }

    int cache_idx = (StringLen(cid) > 0) ? FindCachedOrderIndex(cid) : -1;
    if (cache_idx < 0 && StringLen(cid) > 0) {
        uint hist_retcode = 0;
        ulong hist_deal = 0, hist_order = 0, hist_position = 0;
        double hist_volume = 0.0, hist_price = 0.0;
        if (FindHistoricalExecution(cid, sym, otype, volume, sl, tp,
                                    hist_retcode, hist_deal, hist_order, hist_position,
                                    hist_volume, hist_price)) {
            Print("MT5Bridge: recovered idempotent execution for key=", cid,
                  " from terminal history (deal=", hist_deal, ", order=", hist_order, ")");
            CacheOrderExecution(cid, sym, otype, volume, req_fp, hist_retcode, hist_deal, hist_order,
                                hist_position, hist_volume, hist_price);
            cache_idx = FindCachedOrderIndex(cid);
        }
    }
    if (cache_idx >= 0) {
        // Defence in depth: only replay an execution recorded for the SAME canonical request.
        bool mismatch = false;
        if (StringLen(g_order_cache[cache_idx].fingerprint) > 0) {
            mismatch = (g_order_cache[cache_idx].fingerprint != req_fp);
        } else {
            mismatch = (g_order_cache[cache_idx].symbol != sym ||
                        g_order_cache[cache_idx].otype != otype ||
                        MathAbs(g_order_cache[cache_idx].req_volume - volume) > 1e-9);
        }
        if (mismatch) {
            Print("MT5Bridge: REJECTED order — idempotency key ", cid, " was already used for a different request (",
                  g_order_cache[cache_idx].symbol, " type=", g_order_cache[cache_idx].otype,
                  " vol=", g_order_cache[cache_idx].req_volume, "); refusing to replay it for ",
                  sym, " type=", otype, " vol=", volume);
            out_status = -1; ArrayResize(out_data, 0);
            return;
        }
        Print("MT5Bridge: idempotent order replay for key=", cid, " (returning cached deal=", g_order_cache[cache_idx].deal,
              ", order=", g_order_cache[cache_idx].order, ")");
        uchar cdata[];
        PackU32(cdata, g_order_cache[cache_idx].retcode);
        PackU64(cdata, g_order_cache[cache_idx].deal);
        PackU64(cdata, g_order_cache[cache_idx].order);
        PackU64(cdata, g_order_cache[cache_idx].position);
        PackF64(cdata, g_order_cache[cache_idx].volume);
        PackF64(cdata, g_order_cache[cache_idx].price);
        // Pad to full 104-byte TradeResult wire frame so callers expecting fixed-size replies decode cleanly.
        PackF64(cdata, 0.0);
        PackF64(cdata, 0.0);
        PackFixedString32(cdata, "");
        PackU64(cdata, 0);
        PackU32(cdata, 0);
        out_status = 1;
        ArrayCopy(out_data, cdata);
        return;
    }

    // If magic enforcement is enabled, reject any order whose custom magic does not match InpMagicNumber
    if (InpEnforceMagicNumber && InpMagicNumber > 0 && magic > 0 && (long)magic != InpMagicNumber) {
        Print("MT5Bridge: rejected order — order magic (", magic,
              ") does not match EA magic (", InpMagicNumber, ")");
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    // Emergency kill switch check (runtime state, initialized from InpEnableKillSwitch).
    if (KillSwitchCheckBlock(sym)) {
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    // Max volume limit check
    if (InpMaxVolumePerOrder > 0.0 && volume > InpMaxVolumePerOrder) {
        Print("MT5Bridge: order rejected — volume ", DoubleToString(volume, 2),
              " exceeds InpMaxVolumePerOrder (", DoubleToString(InpMaxVolumePerOrder, 2), ")");
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    // EA-side pre-flight validation
    if (!EnsureSymbolAvailable(sym)) {
        Print("MT5Bridge: symbol '", sym, "' not available in Market Watch");
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    long trade_mode = SymbolInfoInteger(sym, SYMBOL_TRADE_MODE);
    if (trade_mode == SYMBOL_TRADE_MODE_DISABLED) {
        Print("MT5Bridge: trading is disabled for symbol ", sym);
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    if (!MathIsValidNumber(volume) || volume <= 0.0) {
        Print("MT5Bridge: invalid order volume: ", volume, " for sym=", sym);
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    double min_vol = SymbolInfoDouble(sym, SYMBOL_VOLUME_MIN);
    double max_vol = SymbolInfoDouble(sym, SYMBOL_VOLUME_MAX);
    if (min_vol > 0.0 && volume < min_vol) {
        Print("MT5Bridge: volume ", volume, " below min lot ", min_vol, " for ", sym);
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }
    if (max_vol > 0.0 && volume > max_vol) {
        Print("MT5Bridge: volume ", volume, " exceeds max lot ", max_vol, " for ", sym);
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    double step_vol = SymbolInfoDouble(sym, SYMBOL_VOLUME_STEP);
    if (step_vol > 0.0) {
        double steps_zero = volume / step_vol;
        double steps_min  = (min_vol > 0.0) ? (volume - min_vol) / step_vol : steps_zero;
        bool ok_zero = MathAbs(steps_zero - MathRound(steps_zero)) <= 1e-4;
        bool ok_min  = MathAbs(steps_min  - MathRound(steps_min))  <= 1e-4;
        if (!ok_zero && !ok_min) {
            Print("MT5Bridge: volume ", DoubleToString(volume, 4),
                  " does not align with lot step ", DoubleToString(step_vol, 4),
                  " (min=", DoubleToString(min_vol, 4), ") for ", sym);
            out_status = -1; ArrayResize(out_data, 0);
            return;
        }
    }

    if (!MathIsValidNumber(price) || price < 0.0 ||
        !MathIsValidNumber(sl) || sl < 0.0 ||
        !MathIsValidNumber(tp) || tp < 0.0 ||
        !MathIsValidNumber(stop_limit) || stop_limit < 0.0) {
        Print("MT5Bridge: non-finite or negative price/SL/TP/stoplimit parameters for sym=", sym);
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    // Validate the optional filling policy wire code (0 = auto).
    if (filling_wire > 3) {
        Print("MT5Bridge: invalid type_filling wire code ", (int)filling_wire, " for sym=", sym);
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    // Validate the optional lifetime policy wire code (0 = auto).
    if (type_time_wire > 4) {
        Print("MT5Bridge: invalid type_time wire code ", (int)type_time_wire, " for sym=", sym);
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }
    if ((type_time_wire == 3 || type_time_wire == 4) && expiration <= 0) {
        Print("MT5Bridge: specified type_time requires a positive expiration for sym=", sym);
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    // Stop loss policy controlled by InpRequireStopLoss (default true).
    // sl == 0.0 is the "no stop" sentinel that MT5 understands. When
    // InpRequireStopLoss is enabled, orders without SL are rejected so a
    // malformed request from any client cannot slip through unprotected.
    // Close-By operations do not use a stop loss, so they are exempt.
    if (!is_close_by && InpRequireStopLoss && sl <= 0.0) {
        Print("MT5Bridge: refusing an order without a stop loss — sym=", sym, " (sl=", DoubleToString(sl, 8), ")");
        out_status = -1; ArrayResize(out_data, 0);
        return;
    }

    ENUM_TRADE_REQUEST_ACTIONS action = TRADE_ACTION_DEAL;
    ENUM_ORDER_TYPE order_type = ORDER_TYPE_BUY;
    double req_price = price;

    if (is_close_by) {
        // Close-By: close a position by an opposite one (hedging).
        action = TRADE_ACTION_CLOSE_BY;
        switch (otype) {
            case 0: // Market Buy closing against a Sell position
                order_type = ORDER_TYPE_BUY;
                req_price  = SymbolInfoDouble(sym, SYMBOL_ASK);
                break;
            case 1: // Market Sell closing against a Buy position
                order_type = ORDER_TYPE_SELL;
                req_price  = SymbolInfoDouble(sym, SYMBOL_BID);
                break;
            default:
                Print("MT5Bridge: unsupported order type for Close-By: ", otype, " for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
        }
    } else {
        switch (otype) {
            case 0: // Market Buy
                action     = TRADE_ACTION_DEAL;
                order_type = ORDER_TYPE_BUY;
                req_price  = SymbolInfoDouble(sym, SYMBOL_ASK);
                break;
            case 1: // Market Sell
                action     = TRADE_ACTION_DEAL;
                order_type = ORDER_TYPE_SELL;
                req_price  = SymbolInfoDouble(sym, SYMBOL_BID);
                break;
            case 2: // Buy Limit
                action     = TRADE_ACTION_PENDING;
                order_type = ORDER_TYPE_BUY_LIMIT;
                break;
            case 3: // Sell Limit
                action     = TRADE_ACTION_PENDING;
                order_type = ORDER_TYPE_SELL_LIMIT;
                break;
            case 4: // Buy Stop
                action     = TRADE_ACTION_PENDING;
                order_type = ORDER_TYPE_BUY_STOP;
                break;
            case 5: // Sell Stop
                action     = TRADE_ACTION_PENDING;
                order_type = ORDER_TYPE_SELL_STOP;
                break;
            case 6: // Buy Stop Limit
                action     = TRADE_ACTION_PENDING;
                order_type = ORDER_TYPE_BUY_STOP_LIMIT;
                break;
            case 7: // Sell Stop Limit
                action     = TRADE_ACTION_PENDING;
                order_type = ORDER_TYPE_SELL_STOP_LIMIT;
                break;
            default:
                Print("MT5Bridge: unsupported order type: ", otype, " for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
        }
    }

    // Broker constraint validation: tick size & stops level distance
    double ask = SymbolInfoDouble(sym, SYMBOL_ASK);
    double bid = SymbolInfoDouble(sym, SYMBOL_BID);
    double point = SymbolInfoDouble(sym, SYMBOL_POINT);
    double tick_size = SymbolInfoDouble(sym, SYMBOL_TRADE_TICK_SIZE);
    if (tick_size <= 0.0) tick_size = point;
    long stops_lvl = SymbolInfoInteger(sym, SYMBOL_TRADE_STOPS_LEVEL);
    double min_stop_dist = (stops_lvl > 0 && point > 0.0) ? (stops_lvl * point) : 0.0;
    int sym_digits = (int)SymbolInfoInteger(sym, SYMBOL_DIGITS);

    // Snap computed SL/TP/pending price to the broker tick grid instead of rejecting.
    // The Rust side derives stops with pure float math, so on instruments whose tick size
    // is not 10^-digits (e.g. half-pip ticks on 5-digit symbols) unaligned values would be
    // rejected and could leave positions without a stop; snapping drifts at most half a tick.
    double snapped_p = SnapToTick(req_price, tick_size, sym_digits, SNAP_NEAREST);
    if (req_price > 0.0 && MathAbs(snapped_p - req_price) > 1e-9) {
        Print("MT5Bridge: order price ", DoubleToString(req_price, sym_digits),
              " snapped to ", DoubleToString(snapped_p, sym_digits),
              " (tick size ", DoubleToString(tick_size, sym_digits), ") for sym=", sym);
        req_price = snapped_p;
    }
    const bool buy_side = IsBuySideOrder(order_type);
    double snapped_sl = SnapToTick(sl, tick_size, sym_digits, buy_side ? SNAP_DOWN : SNAP_UP);
    if (sl > 0.0 && MathAbs(snapped_sl - sl) > 1e-9) {
        Print("MT5Bridge: SL ", DoubleToString(sl, sym_digits),
              " snapped to ", DoubleToString(snapped_sl, sym_digits),
              " (tick size ", DoubleToString(tick_size, sym_digits), ") for sym=", sym);
        sl = snapped_sl;
    }
    double snapped_tp = SnapToTick(tp, tick_size, sym_digits, buy_side ? SNAP_UP : SNAP_DOWN);
    if (tp > 0.0 && MathAbs(snapped_tp - tp) > 1e-9) {
        Print("MT5Bridge: TP ", DoubleToString(tp, sym_digits),
              " snapped to ", DoubleToString(snapped_tp, sym_digits),
              " (tick size ", DoubleToString(tick_size, sym_digits), ") for sym=", sym);
        tp = snapped_tp;
    }
    double snapped_stoplimit = SnapToTick(stop_limit, tick_size, sym_digits, SNAP_NEAREST);
    if (stop_limit > 0.0 && MathAbs(snapped_stoplimit - stop_limit) > 1e-9) {
        Print("MT5Bridge: stop limit ", DoubleToString(stop_limit, sym_digits),
              " snapped to ", DoubleToString(snapped_stoplimit, sym_digits),
              " (tick size ", DoubleToString(tick_size, sym_digits), ") for sym=", sym);
        stop_limit = snapped_stoplimit;
    }

    // Check tick size alignment
    if (tick_size > 0.0) {
        if (req_price > 0.0 && action == TRADE_ACTION_PENDING) {
            double p_steps = req_price / tick_size;
            if (MathAbs(p_steps - MathRound(p_steps)) > 1e-4) {
                Print("MT5Bridge: order price ", DoubleToString(req_price, 5),
                      " not aligned to tick size ", DoubleToString(tick_size, 5),
                      " for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
        }
        if (sl > 0.0) {
            double sl_steps = sl / tick_size;
            if (MathAbs(sl_steps - MathRound(sl_steps)) > 1e-4) {
                Print("MT5Bridge: SL ", DoubleToString(sl, 5),
                      " not aligned to tick size ", DoubleToString(tick_size, 5),
                      " for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
        }
        if (tp > 0.0) {
            double tp_steps = tp / tick_size;
            if (MathAbs(tp_steps - MathRound(tp_steps)) > 1e-4) {
                Print("MT5Bridge: TP ", DoubleToString(tp, 5),
                      " not aligned to tick size ", DoubleToString(tick_size, 5),
                      " for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
        }
        if (stop_limit > 0.0) {
            double sl_limit_steps = stop_limit / tick_size;
            if (MathAbs(sl_limit_steps - MathRound(sl_limit_steps)) > 1e-4) {
                Print("MT5Bridge: stop limit ", DoubleToString(stop_limit, 5),
                      " not aligned to tick size ", DoubleToString(tick_size, 5),
                      " for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
        }
    }

    // Directional and stops level validation (not applicable to Close-By).
    if (!is_close_by) {
    if (action == TRADE_ACTION_DEAL) {
        if (order_type == ORDER_TYPE_BUY) {
            if (sl > 0.0 && (bid - sl) < min_stop_dist - 1e-8) {
                Print("MT5Bridge: Buy SL ", DoubleToString(sl, 5),
                      " violates stops level (bid=", DoubleToString(bid, 5),
                      ", min_dist=", DoubleToString(min_stop_dist, 5), ") for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
            if (tp > 0.0 && (tp - bid) < min_stop_dist - 1e-8) {
                Print("MT5Bridge: Buy TP ", DoubleToString(tp, 5),
                      " violates stops level (bid=", DoubleToString(bid, 5),
                      ", min_dist=", DoubleToString(min_stop_dist, 5), ") for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
        } else if (order_type == ORDER_TYPE_SELL) {
            if (sl > 0.0 && (sl - ask) < min_stop_dist - 1e-8) {
                Print("MT5Bridge: Sell SL ", DoubleToString(sl, 5),
                      " violates stops level (ask=", DoubleToString(ask, 5),
                      ", min_dist=", DoubleToString(min_stop_dist, 5), ") for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
            if (tp > 0.0 && (ask - tp) < min_stop_dist - 1e-8) {
                Print("MT5Bridge: Sell TP ", DoubleToString(tp, 5),
                      " violates stops level (ask=", DoubleToString(ask, 5),
                      ", min_dist=", DoubleToString(min_stop_dist, 5), ") for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
        }
    } else if (action == TRADE_ACTION_PENDING) {
        if (order_type == ORDER_TYPE_BUY_LIMIT && (ask - req_price) < min_stop_dist - 1e-8) {
            Print("MT5Bridge: Buy Limit price ", DoubleToString(req_price, 5),
                  " violates stops level from current ask ", DoubleToString(ask, 5),
                  " for sym=", sym);
            out_status = -1; ArrayResize(out_data, 0);
            return;
        }
        if (order_type == ORDER_TYPE_BUY_STOP && (req_price - ask) < min_stop_dist - 1e-8) {
            Print("MT5Bridge: Buy Stop price ", DoubleToString(req_price, 5),
                  " violates stops level from current ask ", DoubleToString(ask, 5),
                  " for sym=", sym);
            out_status = -1; ArrayResize(out_data, 0);
            return;
        }
        if (order_type == ORDER_TYPE_SELL_LIMIT && (req_price - bid) < min_stop_dist - 1e-8) {
            Print("MT5Bridge: Sell Limit price ", DoubleToString(req_price, 5),
                  " violates stops level from current bid ", DoubleToString(bid, 5),
                  " for sym=", sym);
            out_status = -1; ArrayResize(out_data, 0);
            return;
        }
        if (order_type == ORDER_TYPE_SELL_STOP && (bid - req_price) < min_stop_dist - 1e-8) {
            Print("MT5Bridge: Sell Stop price ", DoubleToString(req_price, 5),
                  " violates stops level from current bid ", DoubleToString(bid, 5),
                  " for sym=", sym);
            out_status = -1; ArrayResize(out_data, 0);
            return;
        }

        if (order_type == ORDER_TYPE_BUY_LIMIT || order_type == ORDER_TYPE_BUY_STOP) {
            if (sl > 0.0 && (req_price - sl) < min_stop_dist - 1e-8) {
                Print("MT5Bridge: Buy pending SL ", DoubleToString(sl, 5),
                      " violates stops level relative to price ", DoubleToString(req_price, 5),
                      " for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
            if (tp > 0.0 && (tp - req_price) < min_stop_dist - 1e-8) {
                Print("MT5Bridge: Buy pending TP ", DoubleToString(tp, 5),
                      " violates stops level relative to price ", DoubleToString(req_price, 5),
                      " for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
        } else if (order_type == ORDER_TYPE_SELL_LIMIT || order_type == ORDER_TYPE_SELL_STOP) {
            if (sl > 0.0 && (sl - req_price) < min_stop_dist - 1e-8) {
                Print("MT5Bridge: Sell pending SL ", DoubleToString(sl, 5),
                      " violates stops level relative to price ", DoubleToString(req_price, 5),
                      " for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
            if (tp > 0.0 && (req_price - tp) < min_stop_dist - 1e-8) {
                Print("MT5Bridge: Sell pending TP ", DoubleToString(tp, 5),
                      " violates stops level relative to price ", DoubleToString(req_price, 5),
                      " for sym=", sym);
                out_status = -1; ArrayResize(out_data, 0);
                return;
            }
        }
    }
    }

    double norm_price = NormalizeDouble(req_price, sym_digits);
    double norm_sl    = (sl > 0.0) ? NormalizeDouble(sl, sym_digits) : 0.0;
    double norm_tp    = (tp > 0.0) ? NormalizeDouble(tp, sym_digits) : 0.0;
    double norm_stoplimit = (stop_limit > 0.0) ? NormalizeDouble(stop_limit, sym_digits) : 0.0;

    double norm_vol = volume;
    if (step_vol > 0.0) {
        double s = step_vol;
        int d = 0;
        while (d < 8) {
            if (MathAbs(s - MathRound(s)) < 1e-4) break;
            s *= 10.0;
            d++;
        }
        norm_vol = NormalizeDouble(volume, d);
    }

    MqlTradeRequest req = {};
    req.action      = action;
    req.symbol      = sym;
    req.volume      = norm_vol;
    req.type        = order_type;
    req.price       = norm_price;
    req.sl          = norm_sl;
    req.tp          = norm_tp;
    req.stoplimit   = norm_stoplimit;
    req.deviation   = deviation;
    req.magic       = (magic > 0) ? (long)magic : InpMagicNumber;
    req.comment     = comment;
    req.position    = position;
    req.position_by = position_by;
    // Caller-selected filling policy takes precedence; 0 means auto (EA default).
    // Wire codes are 1-based (1=FOK, 2=IOC, 3=RETURN); MT5 enum is 0-based.
    req.type_filling = (filling_wire > 0) ? (ENUM_ORDER_TYPE_FILLING)(filling_wire - 1) : GetSymbolFillingMode(sym);

    // Caller-selected lifetime policy takes precedence; 0 means auto
    // (SPECIFIED when an expiration is provided, otherwise GTC).
    if (type_time_wire > 0) {
        req.type_time = (ENUM_ORDER_TYPE_TIME)(type_time_wire - 1);
    } else if (expiration > 0) {
        req.type_time = ORDER_TIME_SPECIFIED;
    }
    if (expiration > 0) {
        req.expiration = (datetime)expiration;
    }

    MqlTradeResult res = {};
    TraceStamp(5, g_current_req_id);
    if (is_async) {
        // OrderSendAsync returns once the request is accepted by the broker and
        // does not block the EA thread; the fill is reported via OnTradeTransaction.
        ulong ticket = OrderSendAsync(req, res);
        TraceStamp(6, g_current_req_id);

        // Record the client order id as in flight at send time so a duplicate
        // cannot be submitted while the first request is outstanding.
        string cid = "";
        if (StringLen(comment) > 0) cid = ExtractClientOrderId(comment);
        if (StringLen(cid) > 0 && InflightIsCidBusy(cid)) {
            Print("MT5Bridge: async order rejected — client order id already in flight=", cid);
            return; // fire-and-forget: no pipe response
        }

        if (ticket == 0) return; // broker rejected immediately; fire-and-forget, no result expected

        string req_fp = "";
        if (StringLen(cid) > 0) {
            req_fp = BuildOrderFingerprint(
                sym, otype, volume, price, sl, tp, stop_limit, comment,
                raw_deviation, expiration, magic, filling_wire, type_time_wire,
                position, position_by, trade_action_wire
            );
        }
        InflightAdd(ticket, cid, sym, otype, volume, req_fp, (uint)g_current_req_id);
        return; // fire-and-forget: result arrives through trade events
    }

    bool ok = OrderSend(req, res);
    TraceStamp(6, g_current_req_id);

    bool has_deal = (res.deal > 0 && HistoryDealSelect(res.deal));
    double exec_price = res.price;
    if (exec_price <= 0.0) {
        if (has_deal) {
            exec_price = HistoryDealGetDouble(res.deal, DEAL_PRICE);
        }
        if (exec_price <= 0.0 && res.order > 0 && PositionSelectByTicket(res.order)) {
            exec_price = PositionGetDouble(POSITION_PRICE_OPEN);
        }
        // A requested market quote is not evidence of an execution. Leave the
        // price unset so the Rust side can reconcile the broker deal or fail
        // closed instead of booking a fabricated fill.
    }

    ulong pos_ticket = 0;
    if (has_deal) {
        pos_ticket = HistoryDealGetInteger(res.deal, DEAL_POSITION_ID);
    }
    if (pos_ticket == 0 && res.order > 0 && PositionSelectByTicket(res.order)) {
        pos_ticket = res.order;
    }
    if (pos_ticket == 0 && res.order > 0) {
        pos_ticket = res.order;
    }
    // Deliberately do NOT fall back to PositionSelect(sym): in hedging accounts, selecting
    // by symbol returns an arbitrary position, which can cause operations on the wrong ticket.
    // Returning 0 (pending/unknown) is strictly safer than returning the wrong ticket.

    // Serialise as packed wire format: u32 retcode + u64 deal + u64 order +
    // u64 position + f64 volume + f64 price + f64 bid + f64 ask + [u8;32] comment +
    // u64 request_id + u32 retcode_external = 104 bytes (matches Mt5TradeResult in src/ffi.rs).
    uchar data[];
    PackU32(data, res.retcode);
    PackU64(data, res.deal);
    PackU64(data, res.order);
    PackU64(data, pos_ticket);
    PackF64(data, res.volume);
    PackF64(data, exec_price);
    PackF64(data, res.bid);
    PackF64(data, res.ask);
    PackFixedString32(data, res.comment);
    PackU64(data, res.request_id);
    PackU32(data, res.retcode_external);

    // Accept DONE, PLACED, and DONE_PARTIAL (10010) as successful execution
    if (ok && (res.retcode == TRADE_RETCODE_DONE ||
               res.retcode == TRADE_RETCODE_PLACED ||
               res.retcode == TRADE_RETCODE_DONE_PARTIAL)) {
        if (StringLen(cid) > 0) {
            CacheOrderExecution(cid, sym, otype, volume, req_fp, res.retcode, res.deal, res.order, pos_ticket, res.volume, exec_price);
        }
        out_status = 1;
        ArrayCopy(out_data, data);
    } else {
        Print("MT5Bridge: OrderSend failed — sym=", sym, " type=", otype, " vol=", volume, " retcode=", res.retcode);
        out_status = -1;
        ArrayCopy(out_data, data);
    }
}

void HandleOrderSend(long h, const uchar &payload[], uint len, bool is_async) {
    int status = -1;
    uchar data[];
    ProcessOrderSendPayload(payload, len, status, data, is_async);
    // Fire-and-forget async orders are not answered on the pipe: the outcome
    // is reported through the trade-event stream (OnTradeTransaction).
    if (!is_async) {
        SendResponse(h, status, data, (uint)ArraySize(data));
    }
}

void HandleOrderSendBatch(long h, const uchar &payload[], uint len) {
    int off = 0;
    uint count = 0;
    if (!SafeUnpackU32(payload, off, len, count)) {
        SendError(h);
        return;
    }
    if (count > 64) {
        Print("MT5Bridge: OrderSendBatch count ", count, " exceeds cap 64");
        SendError(h);
        return;
    }

    uchar resp[];
    PackU32(resp, count);

    for (uint i = 0; i < count; i++) {
        ushort entry_len = 0;
        if (!SafeUnpackU16(payload, off, len, entry_len)) {
            SendError(h);
            return;
        }
        if ((uint)off + (uint)entry_len > len) {
            SendError(h);
            return;
        }

        uchar entry_buf[];
        if (entry_len > 0) {
            ArrayResize(entry_buf, (int)entry_len);
            ArrayCopy(entry_buf, payload, 0, off, (int)entry_len);
        }
        off += (int)entry_len;

        int entry_status = -1;
        uchar entry_data[];
        ProcessOrderSendPayload(entry_buf, (uint)entry_len, entry_status, entry_data, false);

        // Ensure cached idempotent replay entries (40 bytes) are padded to the
        // 104-byte Mt5TradeResult wire size so the client decodes every entry uniformly.
        int data_len = ArraySize(entry_data);
        if (entry_status == 1 && data_len > 0 && data_len < 104) {
            ArrayResize(entry_data, 104);
            for (int z = data_len; z < 104; z++) entry_data[z] = 0;
            data_len = 104;
        }

        PackU16(resp, (ushort)data_len);
        if (data_len > 0) {
            PackBytes(resp, entry_data, data_len);
        }
    }

    SendOkData(h, resp, (uint)ArraySize(resp));
}

//+------------------------------------------------------------------+
//| Bounded in-flight table for asynchronous order submission.       |
//| Keys async orders by the MT5 order ticket so the EA can detect   |
//| duplicate client order ids while a request is outstanding and    |
//| clear the entry once the terminal reaches a terminal state.      |
//| Table full -> definite rejection before sending.                 |
//+------------------------------------------------------------------+
#define ORDER_INFLIGHT_CAPACITY 128

struct OrderInFlightEntry {
    ulong   order_ticket; // MT5 order ticket; 0 == empty slot
    string  cid;          // client order id wire token (empty if none)
    string  symbol;
    int     otype;
    double  volume;
    string  fingerprint;
    uint    pipe_req_id;  // pipe request id that submitted the order
    datetime send_time;
};

OrderInFlightEntry g_order_inflight[ORDER_INFLIGHT_CAPACITY];

int InflightFindByOrderTicket(ulong order_ticket) {
    if (order_ticket == 0) return -1;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (g_order_inflight[i].order_ticket == order_ticket) return i;
    }
    return -1;
}

bool InflightIsCidBusy(const string cid) {
    if (StringLen(cid) == 0) return false;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (g_order_inflight[i].order_ticket != 0 && g_order_inflight[i].cid == cid) return true;
    }
    return false;
}

int InflightAdd(ulong order_ticket, const string cid, const string symbol, int otype,
                double volume, const string fingerprint, uint pipe_req_id) {
    if (order_ticket == 0 || InflightFindByOrderTicket(order_ticket) >= 0) return -1;
    int slot = -1;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (g_order_inflight[i].order_ticket == 0) { slot = i; break; }
    }
    if (slot < 0) return -1; // table full: definite rejection before sending
    g_order_inflight[slot].order_ticket = order_ticket;
    g_order_inflight[slot].cid = cid;
    g_order_inflight[slot].symbol = symbol;
    g_order_inflight[slot].otype = otype;
    g_order_inflight[slot].volume = volume;
    g_order_inflight[slot].fingerprint = fingerprint;
    g_order_inflight[slot].pipe_req_id = pipe_req_id;
    g_order_inflight[slot].send_time = TimeCurrent();
    return slot;
}

void InflightRemoveByOrderTicket(ulong order_ticket) {
    if (order_ticket == 0) return;
    for (int i = 0; i < ORDER_INFLIGHT_CAPACITY; i++) {
        if (g_order_inflight[i].order_ticket == order_ticket) {
            g_order_inflight[i].order_ticket = 0;
            g_order_inflight[i].cid = "";
            return;
        }
    }
}
