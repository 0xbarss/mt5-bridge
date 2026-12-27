#![allow(clippy::disallowed_methods)]
//! Cross-language drift checks.
//!
//! The wire protocol is implemented twice: Rust (`src/ffi.rs`) and the MQL5 EA
//! (`mql5/Experts/mt5_bridge.mq5`). The EA can only be compiled inside MetaEditor,
//! so these tests parse the MQL5 sources as text and fail loudly if the constants
//! that must agree ever diverge — protocol version, command IDs, packed struct
//! layouts, and the client-order-id wire token format.

use mt5_bridge::ffi::*;
use mt5_bridge::{wire_id, BookEvent, WIRE_ID_LEN};
use std::fs;

/// Full EA source as the MQL5 preprocessor sees it: the main `.mq5` plus every
/// `Include/Mt5Bridge/*.mqh` it pulls in, concatenated in a deterministic order.
///
/// The EA was split into modules in `fuzz/cargo-fuzz-targets` (commit
/// `feat(mql5): split EA into modules`), so the wire `#define`s and several
/// handlers now live under `mql5/Include/Mt5Bridge/` rather than in the main file.
fn ea_source() -> String {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let mut out = fs::read_to_string(format!("{manifest_dir}/mql5/Experts/mt5_bridge.mq5"))
        .unwrap_or_else(|e| panic!("cannot read EA: {e}"))
        .replace("\r\n", "\n");
    let mut includes: Vec<std::path::PathBuf> =
        fs::read_dir(format!("{manifest_dir}/mql5/Include/Mt5Bridge"))
            .expect("read Mt5Bridge include dir")
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "mqh"))
            .collect();
    includes.sort();
    for inc in includes {
        out.push('\n');
        out.push_str(
            &fs::read_to_string(&inc)
                .unwrap_or_else(|e| panic!("cannot read {}: {e}", inc.display()))
                .replace("\r\n", "\n"),
        );
    }
    out
}

/// Value of `#define NAME <int>` (first token after the name; trailing comments ignored).
fn define(src: &str, name: &str) -> u64 {
    for line in src.lines() {
        let mut it = line.split_whitespace();
        if it.next() == Some("#define") && it.next() == Some(name) {
            let v = it
                .next()
                .unwrap_or_else(|| panic!("#define {name} has no value"));
            return v
                .trim_end_matches(|c: char| !c.is_ascii_digit())
                .parse()
                .unwrap();
        }
    }
    panic!("#define {name} not found");
}

#[test]
fn protocol_version_agrees_across_rust_and_ea() {
    let ea = ea_source();
    assert_eq!(
        define(&ea, "PROTOCOL_VERSION"),
        PROTOCOL_VERSION as u64,
        "EA"
    );
}

#[test]
fn command_ids_agree_across_rust_and_ea() {
    let ea = ea_source();
    let table = [
        ("CMD_INIT", ProtocolCmd::Init),
        ("CMD_SHUTDOWN", ProtocolCmd::Shutdown),
        ("CMD_RATES", ProtocolCmd::Rates),
        ("CMD_ACCOUNT", ProtocolCmd::Account),
        ("CMD_ORDER_SEND", ProtocolCmd::OrderSend),
        ("CMD_ORDER_CLOSE", ProtocolCmd::OrderClose),
        ("CMD_ORDER_MODIFY", ProtocolCmd::OrderModify),
        ("CMD_SYM_TICK", ProtocolCmd::SymTick),
        ("CMD_SYM_INFO", ProtocolCmd::SymInfo),
        ("CMD_POSITIONS_GET", ProtocolCmd::PositionsGet),
        ("CMD_ORDERS_GET", ProtocolCmd::OrdersGet),
        ("CMD_DEALS_GET", ProtocolCmd::DealsGet),
        ("CMD_SUBSCRIBE_TICKS", ProtocolCmd::SubscribeTicks),
        ("CMD_UNSUBSCRIBE_TICKS", ProtocolCmd::UnsubscribeTicks),
        ("CMD_SUBSCRIBE_TRADE", ProtocolCmd::SubscribeTrade),
        ("CMD_UNSUBSCRIBE_TRADE", ProtocolCmd::UnsubscribeTrade),
        ("CMD_SUBSCRIBE_BOOK", ProtocolCmd::SubscribeBook),
        ("CMD_UNSUBSCRIBE_BOOK", ProtocolCmd::UnsubscribeBook),
        ("CMD_SUBSCRIBE_BARS", ProtocolCmd::SubscribeBars),
        ("CMD_UNSUBSCRIBE_BARS", ProtocolCmd::UnsubscribeBars),
        ("CMD_PING", ProtocolCmd::Ping),
        ("CMD_SYMBOLS_TOTAL", ProtocolCmd::SymbolsTotal),
        ("CMD_SYMBOLS_GET", ProtocolCmd::SymbolsGet),
        ("CMD_SYMBOL_SELECT", ProtocolCmd::SymbolSelect),
        ("CMD_CALENDAR_EVENTS", ProtocolCmd::CalendarEvents),
        ("CMD_CALENDAR_COUNTRIES", ProtocolCmd::CalendarCountries),
        ("CMD_STATS", ProtocolCmd::Stats),
        ("CMD_TERMINAL_INFO", ProtocolCmd::TerminalInfo),
        ("CMD_RATES_FROM", ProtocolCmd::RatesFrom),
        ("CMD_RATES_FROM_POS", ProtocolCmd::RatesFromPos),
        ("CMD_TICKS_FROM", ProtocolCmd::TicksFrom),
        ("CMD_TICKS_RANGE", ProtocolCmd::TicksRange),
        ("CMD_HISTORY_ORDERS_TOTAL", ProtocolCmd::HistoryOrdersTotal),
        ("CMD_HISTORY_ORDERS_GET", ProtocolCmd::HistoryOrdersGet),
        ("CMD_VERSION", ProtocolCmd::Version),
        ("CMD_ORDER_CHECK", ProtocolCmd::OrderCheck),
        ("CMD_ORDER_CALC_MARGIN", ProtocolCmd::OrderCalcMargin),
        ("CMD_ORDER_CALC_PROFIT", ProtocolCmd::OrderCalcProfit),
        ("CMD_ORDER_SEND_BATCH", ProtocolCmd::OrderSendBatch),
        ("CMD_BOOK_GET", ProtocolCmd::BookGet),
        ("CMD_KILL_SWITCH", ProtocolCmd::KillSwitch),
        ("CMD_ORDER_CLOSE_BY", ProtocolCmd::OrderCloseBy),
    ];
    for (name, cmd) in table {
        assert_eq!(define(&ea, name), cmd as u64, "EA {name}");
    }
    // …and the EA actually dispatches the commands.
    assert!(ea.contains("case CMD_SYMBOLS_TOTAL:") && ea.contains("void HandleSymbolsTotal("));
    assert!(ea.contains("case CMD_SYMBOLS_GET:") && ea.contains("void HandleSymbolsGet("));
    assert!(ea.contains("case CMD_SYMBOL_SELECT:") && ea.contains("void HandleSymbolSelect("));
    assert!(ea.contains("case CMD_CALENDAR_EVENTS:") && ea.contains("void HandleCalendarEvents("));
    assert!(
        ea.contains("case CMD_CALENDAR_COUNTRIES:") && ea.contains("void HandleCalendarCountries(")
    );
    assert!(ea.contains("case CMD_STATS:") && ea.contains("void HandleStats("));
    assert!(ea.contains("case CMD_TERMINAL_INFO:") && ea.contains("void HandleTerminalInfo("));
    assert!(ea.contains("case CMD_RATES_FROM:") && ea.contains("void HandleCopyRatesFrom("));
    assert!(ea.contains("case CMD_RATES_FROM_POS:") && ea.contains("void HandleCopyRatesFromPos("));
    assert!(ea.contains("case CMD_TICKS_FROM:") && ea.contains("void HandleCopyTicksFrom("));
    assert!(ea.contains("case CMD_TICKS_RANGE:") && ea.contains("void HandleCopyTicksRange("));
    assert!(ea.contains("case CMD_DEALS_GET:") && ea.contains("void HandleDealsGet("));
    assert!(
        ea.contains("case CMD_HISTORY_ORDERS_TOTAL:")
            && ea.contains("void HandleHistoryOrdersTotal(")
    );
    assert!(
        ea.contains("case CMD_HISTORY_ORDERS_GET:") && ea.contains("void HandleHistoryOrdersGet(")
    );
    assert!(ea.contains("case CMD_VERSION:") && ea.contains("void HandleVersion("));
    assert!(
        ea.contains("case CMD_ORDER_CALC_MARGIN:") && ea.contains("void HandleOrderCalcMargin(")
    );
    assert!(
        ea.contains("case CMD_ORDER_CALC_PROFIT:") && ea.contains("void HandleOrderCalcProfit(")
    );
    assert!(ea.contains("case CMD_ORDER_CHECK:") && ea.contains("void HandleOrderCheck("));
    assert!(ea.contains("case CMD_ORDER_SEND_BATCH:") && ea.contains("void HandleOrderSendBatch("));
    assert!(ea.contains("case CMD_BOOK_GET:") && ea.contains("void HandleBookGet("));
    assert!(ea.contains("case CMD_KILL_SWITCH:") && ea.contains("void HandleKillSwitch("));
    assert!(ea.contains("case CMD_SUBSCRIBE_TICKS:") && ea.contains("void HandleSubscribeTicks("));
    assert!(ea.contains("case CMD_SUBSCRIBE_TRADE:") && ea.contains("void HandleSubscribeTrade("));
    assert!(ea.contains("case CMD_SUBSCRIBE_BARS:") && ea.contains("void HandleSubscribeBars("));
}

#[test]
fn ea_history_orders_response_layout_matches_rust_wire_order() {
    let ea = ea_source();
    let body = &ea[ea
        .find("void HandleHistoryOrdersGet(")
        .expect("HandleHistoryOrdersGet")..];
    let body = &body[..body.find("\n}\n").unwrap()];
    let sources = [
        "HistoryOrderGetInteger(ticket, ORDER_TIME_SETUP)",
        "HistoryOrderGetInteger(ticket, ORDER_TIME_SETUP_MSC)",
        "HistoryOrderGetInteger(ticket, ORDER_TIME_DONE)",
        "HistoryOrderGetInteger(ticket, ORDER_TIME_DONE_MSC)",
        "HistoryOrderGetInteger(ticket, ORDER_TIME_EXPIRATION)",
        "HistoryOrderGetInteger(ticket, ORDER_TYPE)",
        "HistoryOrderGetInteger(ticket, ORDER_TYPE_TIME)",
        "HistoryOrderGetInteger(ticket, ORDER_TYPE_FILLING)",
        "HistoryOrderGetInteger(ticket, ORDER_STATE)",
        "HistoryOrderGetInteger(ticket, ORDER_MAGIC)",
        "HistoryOrderGetInteger(ticket, ORDER_POSITION_ID)",
        "HistoryOrderGetInteger(ticket, ORDER_POSITION_BY_ID)",
        "HistoryOrderGetInteger(ticket, ORDER_REASON)",
        "HistoryOrderGetDouble(ticket, ORDER_VOLUME_INITIAL)",
        "HistoryOrderGetDouble(ticket, ORDER_VOLUME_CURRENT)",
        "HistoryOrderGetDouble(ticket, ORDER_PRICE_OPEN)",
        "HistoryOrderGetDouble(ticket, ORDER_SL)",
        "HistoryOrderGetDouble(ticket, ORDER_TP)",
        "HistoryOrderGetDouble(ticket, ORDER_PRICE_CURRENT)",
        "HistoryOrderGetDouble(ticket, ORDER_PRICE_STOPLIMIT)",
        "HistoryOrderGetString(ticket, ORDER_SYMBOL)",
        "HistoryOrderGetString(ticket, ORDER_COMMENT)",
        "HistoryOrderGetString(ticket, ORDER_EXTERNAL_ID)",
    ];
    for source in sources {
        assert!(
            body.contains(source),
            "EA HandleHistoryOrdersGet missing {source}"
        );
    }

    let packs = [
        "PackU64(data, ticket)",
        "PackI64(data, ord_time_setup)",
        "PackI64(data, ord_time_setup_msc)",
        "PackI64(data, ord_time_done)",
        "PackI64(data, ord_time_done_msc)",
        "PackI64(data, ord_time_exp)",
        "PackI32(data, ord_type)",
        "PackI32(data, ord_type_time)",
        "PackI32(data, ord_type_filling)",
        "PackI32(data, ord_state)",
        "PackU64(data, ord_magic)",
        "PackU64(data, ord_position_id)",
        "PackU64(data, ord_position_by)",
        "PackI32(data, ord_reason)",
        "PackF64(data, vol_init)",
        "PackF64(data, vol_curr)",
        "PackF64(data, price_open)",
        "PackF64(data, sl)",
        "PackF64(data, tp)",
        "PackF64(data, price_curr)",
        "PackF64(data, price_stoplimit)",
        "PackFixedString32(data, sym)",
        "PackFixedString32(data, comment)",
        "PackFixedString32(data, external_id)",
    ];
    let positions: Vec<usize> = packs
        .iter()
        .map(|k| {
            body.find(k)
                .unwrap_or_else(|| panic!("EA HandleHistoryOrdersGet missing {k}"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|w| w[0] < w[1]),
        "EA packs history order fields in the wrong order: {positions:?}"
    );
}

#[test]
fn deal_struct_field_order_is_identical_on_wire() {
    // Sizes alone would miss two same-size fields being swapped, so verify the byte-level layout.
    let d = Mt5Deal {
        ticket: 1,
        order: 2,
        position_id: 3,
        time: 4,
        time_msc: 4000,
        deal_type: 5,
        entry: 6,
        magic: 7,
        volume: 8.0,
        price: 9.0,
        commission: 10.0,
        swap: 11.0,
        profit: 12.0,
        fee: 13.0,
        reason: 14,
        ..Default::default()
    };
    let bytes: [u8; 204] = unsafe { std::mem::transmute(d) };
    let u64_at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let i32_at = |o: usize| i32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let f64_at = |o: usize| f64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    assert_eq!((u64_at(0), u64_at(8), u64_at(16), u64_at(24)), (1, 2, 3, 4));
    assert_eq!(u64_at(32), 4000);
    assert_eq!((i32_at(40), i32_at(44), u64_at(48)), (5, 6, 7));
    assert_eq!(
        (
            f64_at(56),
            f64_at(64),
            f64_at(72),
            f64_at(80),
            f64_at(88),
            f64_at(96)
        ),
        (8.0, 9.0, 10.0, 11.0, 12.0, 13.0)
    );
    assert_eq!(i32_at(104), 14);
}

#[test]
fn order_struct_field_order_is_identical_on_wire() {
    let mut raw = Mt5Order {
        ticket: 1,
        time_setup: 2,
        time_setup_msc: 3,
        time_done: 4,
        time_done_msc: 5,
        time_expiration: 6,
        order_type: 7,
        type_time: 8,
        type_filling: 9,
        state: 10,
        magic: 11,
        position_id: 12,
        position_by_id: 13,
        reason: 14,
        volume_initial: 15.0,
        volume_current: 16.0,
        price_open: 17.0,
        sl: 18.0,
        tp: 19.0,
        price_current: 20.0,
        price_stoplimit: 21.0,
        ..Default::default()
    };
    raw.symbol[0] = b'S';
    raw.comment[0] = b'C';
    raw.external_id[0] = b'E';

    let bytes: [u8; 244] = unsafe { std::mem::transmute(raw) };
    let u64_at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let i64_at = |o: usize| i64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let i32_at = |o: usize| i32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let f64_at = |o: usize| f64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());

    assert_eq!(u64_at(0), 1);
    assert_eq!(
        (i64_at(8), i64_at(16), i64_at(24), i64_at(32), i64_at(40)),
        (2, 3, 4, 5, 6)
    );
    assert_eq!(
        (i32_at(48), i32_at(52), i32_at(56), i32_at(60)),
        (7, 8, 9, 10)
    );
    assert_eq!((u64_at(64), u64_at(72), u64_at(80)), (11, 12, 13));
    assert_eq!(i32_at(88), 14);
    assert_eq!(
        (
            f64_at(92),
            f64_at(100),
            f64_at(108),
            f64_at(116),
            f64_at(124),
            f64_at(132),
            f64_at(140)
        ),
        (15.0, 16.0, 17.0, 18.0, 19.0, 20.0, 21.0)
    );
    assert_eq!((bytes[148], bytes[180], bytes[212]), (b'S', b'C', b'E'));
}

#[test]
fn ea_orders_response_layout_matches_rust_wire_order() {
    let ea = ea_source();
    let body = &ea[ea.find("void HandleOrdersGet(").expect("HandleOrdersGet")..];
    let body = &body[..body.find("\n}\n").unwrap()];
    let sources = [
        "OrderGetInteger(ORDER_TIME_SETUP)",
        "OrderGetInteger(ORDER_TIME_SETUP_MSC)",
        "OrderGetInteger(ORDER_TIME_DONE)",
        "OrderGetInteger(ORDER_TIME_DONE_MSC)",
        "OrderGetInteger(ORDER_TIME_EXPIRATION)",
        "OrderGetInteger(ORDER_TYPE)",
        "OrderGetInteger(ORDER_TYPE_TIME)",
        "OrderGetInteger(ORDER_TYPE_FILLING)",
        "OrderGetInteger(ORDER_STATE)",
        "OrderGetInteger(ORDER_MAGIC)",
        "OrderGetInteger(ORDER_POSITION_ID)",
        "OrderGetInteger(ORDER_POSITION_BY_ID)",
        "OrderGetInteger(ORDER_REASON)",
        "OrderGetDouble(ORDER_VOLUME_INITIAL)",
        "OrderGetDouble(ORDER_VOLUME_CURRENT)",
        "OrderGetDouble(ORDER_PRICE_OPEN)",
        "OrderGetDouble(ORDER_SL)",
        "OrderGetDouble(ORDER_TP)",
        "OrderGetDouble(ORDER_PRICE_CURRENT)",
        "OrderGetDouble(ORDER_PRICE_STOPLIMIT)",
        "OrderGetString(ORDER_SYMBOL)",
        "OrderGetString(ORDER_COMMENT)",
        "OrderGetString(ORDER_EXTERNAL_ID)",
    ];
    for source in sources {
        assert!(body.contains(source), "EA HandleOrdersGet missing {source}");
    }

    let packs = [
        "PackU64(data, ticket)",
        "PackI64(data, ord_time_setup)",
        "PackI64(data, ord_time_setup_msc)",
        "PackI64(data, ord_time_done)",
        "PackI64(data, ord_time_done_msc)",
        "PackI64(data, ord_time_exp)",
        "PackI32(data, ord_type)",
        "PackI32(data, ord_type_time)",
        "PackI32(data, ord_type_filling)",
        "PackI32(data, ord_state)",
        "PackU64(data, ord_magic)",
        "PackU64(data, ord_position_id)",
        "PackU64(data, ord_position_by)",
        "PackI32(data, ord_reason)",
        "PackF64(data, vol_init)",
        "PackF64(data, vol_curr)",
        "PackF64(data, price_open)",
        "PackF64(data, sl)",
        "PackF64(data, tp)",
        "PackF64(data, price_curr)",
        "PackF64(data, price_stoplimit)",
        "PackFixedString32(data, sym)",
        "PackFixedString32(data, comment)",
        "PackFixedString32(data, external_id)",
    ];
    let positions: Vec<usize> = packs
        .iter()
        .map(|k| {
            body.find(k)
                .unwrap_or_else(|| panic!("EA HandleOrdersGet missing {k}"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|w| w[0] < w[1]),
        "EA packs Mt5Order fields in the wrong order: {positions:?}"
    );
}

#[test]
fn ea_token_format_matches_the_rust_wire_id() {
    let ea = ea_source();
    assert_eq!(define(&ea, "WIRE_ID_LEN"), WIRE_ID_LEN as u64);

    // The EA's IsWireTokenChar must accept exactly the Crockford alphabet the Rust side emits:
    // 0-9 and A-Z minus I, L, O, U.
    let body = &ea[ea.find("bool IsWireTokenChar").expect("IsWireTokenChar")..];
    let body = &body[..body.find("\n}\n").unwrap()];
    for excluded in ["'I'", "'L'", "'O'", "'U'"] {
        assert!(
            body.contains(&format!("c != {excluded}")),
            "EA must exclude {excluded}"
        );
    }
    let sample = wire_id("anything at all");
    assert_eq!(sample.len(), WIRE_ID_LEN);
    assert!(sample
        .bytes()
        .all(|b| b.is_ascii_digit() || (b.is_ascii_uppercase() && !b"ILOU".contains(&b))));

    // The EA must not fall back to treating arbitrary comments as keys (the old bug).
    let extract = &ea[ea.find("string ExtractClientOrderId").unwrap()..];
    let extract = &extract[..extract.find("\n}\n").unwrap()];
    assert!(
        !extract.contains("return cmt;"),
        "ExtractClientOrderId must not return the raw comment"
    );
    assert!(extract.contains("return \"\";"));
}

#[cfg(feature = "schema")]
#[test]
fn ea_symbol_payload_layout_matches_rust_wire_order() {
    let ea = ea_source();
    let start = ea
        .find("bool AppendSymbolPayload(")
        .expect("EA AppendSymbolPayload must be present");
    let body = &ea[start..];
    let body = &body[..body
        .find("\n}\n")
        .expect("end of EA AppendSymbolPayload body")];

    let mut fields: Vec<(String, String, String)> = Vec::new();
    for line in body.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Pack") {
            let (pack_type, call) = rest
                .split_once("(data, ")
                .unwrap_or_else(|| panic!("malformed pack call: {line}"));
            if call == "sym);" {
                fields.push((
                    pack_type.to_string(),
                    "SYMBOL_NAME".to_string(),
                    call.to_string(),
                ));
                continue;
            }
            let symbol_const = call
                .split("SYMBOL_")
                .nth(1)
                .unwrap_or_else(|| panic!("missing SYMBOL_ constant: {line}"));
            let suffix = symbol_const
                .split(|c: char| !c.is_ascii_uppercase() && !c.is_ascii_digit() && c != '_')
                .next()
                .unwrap();
            fields.push((
                pack_type.to_string(),
                format!("SYMBOL_{suffix}"),
                call.to_string(),
            ));
        }
    }
    assert_eq!(
        fields.len(),
        96,
        "EA AppendSymbolPayload must serialize 96 fields"
    );

    let layouts = mt5_bridge::schema::wire_layouts();
    let layout = layouts
        .iter()
        .find(|l| l.name == "Mt5SymInfo")
        .expect("Mt5SymInfo layout");
    assert_eq!(layout.size, 569);
    assert_eq!(layout.fields.len(), 84);

    let bools = [
        "CUSTOM",
        "SELECT",
        "VISIBLE",
        "SPREAD_FLOAT",
        "MARGIN_HEDGED_USE_LEG",
    ];
    let wide_ints = [
        "SESSION_DEALS",
        "SESSION_BUY_ORDERS",
        "SESSION_SELL_ORDERS",
        "VOLUME",
        "VOLUMEHIGH",
        "VOLUMELOW",
        "TIME",
        "START_TIME",
        "EXPIRATION_TIME",
    ];

    for (idx, field) in layout.fields.iter().enumerate() {
        let (pack_type, ea_const, call) = &fields[idx];
        let suffix = field.name.to_ascii_uppercase();
        let expected_ea_const = if let Some(greek) = suffix.strip_prefix("PRICE_GREEKS_") {
            format!("SYMBOL_PRICE_{greek}")
        } else {
            format!("SYMBOL_{suffix}")
        };
        assert_eq!(
            ea_const, &expected_ea_const,
            "EA symbol field {idx} does not match Rust {}",
            field.name
        );
        if bools.contains(&suffix.as_str()) {
            assert_eq!(pack_type, "U8", "pack width for {ea_const}");
            assert!(call.contains("SymbolInfoInteger"), "source for {ea_const}");
        } else if wide_ints.contains(&suffix.as_str()) {
            assert_eq!(pack_type, "I64", "pack width for {ea_const}");
            assert!(call.contains("SymbolInfoInteger"), "source for {ea_const}");
        } else if suffix == "BASIS" {
            assert_eq!(pack_type, "F64", "pack width for {ea_const}");
            assert!(
                call.contains("StringToDouble(SymbolInfoString"),
                "source for {ea_const}"
            );
        } else if idx >= 31 {
            assert_eq!(pack_type, "F64", "pack width for {ea_const}");
            assert!(call.contains("SymbolInfoDouble"), "source for {ea_const}");
        } else {
            assert_eq!(pack_type, "I32", "pack width for {ea_const}");
            assert!(call.contains("SymbolInfoInteger"), "source for {ea_const}");
        }
    }

    let strings = [
        "SYMBOL_CATEGORY",
        "SYMBOL_CURRENCY_BASE",
        "SYMBOL_CURRENCY_PROFIT",
        "SYMBOL_CURRENCY_MARGIN",
        "SYMBOL_BANK",
        "SYMBOL_DESCRIPTION",
        "SYMBOL_EXCHANGE",
        "SYMBOL_FORMULA",
        "SYMBOL_ISIN",
        "SYMBOL_NAME",
        "SYMBOL_PAGE",
        "SYMBOL_PATH",
    ];
    for (offset, expected) in strings.iter().enumerate() {
        let (pack_type, ea_const, call) = &fields[84 + offset];
        assert_eq!(ea_const, expected, "EA symbol string field {offset}");
        assert_eq!(pack_type, "Str", "pack type for {expected}");
        if *expected == "SYMBOL_NAME" {
            assert_eq!(call, "sym);", "source for {expected}");
        } else {
            assert!(call.contains("SymbolInfoString"), "source for {expected}");
        }
    }
}

#[test]
fn ea_account_response_layout_matches_rust_wire_order() {
    let ea = ea_source();
    let body = &ea[ea.find("void HandleAccount(").expect("HandleAccount")..];
    let body = &body[..body.find("\n}\n").unwrap()];
    let packs = [
        "PackI64(data, AccountInfoInteger(ACCOUNT_LOGIN))",
        "PackI32(data, (int)AccountInfoInteger(ACCOUNT_TRADE_MODE))",
        "PackF64(data, (double)AccountInfoInteger(ACCOUNT_LEVERAGE))",
        "PackI32(data, (int)AccountInfoInteger(ACCOUNT_LIMIT_ORDERS))",
        "PackI32(data, (int)AccountInfoInteger(ACCOUNT_MARGIN_SO_MODE))",
        "PackU8(data, (uchar)(AccountInfoInteger(ACCOUNT_TRADE_ALLOWED) != 0 ? 1 : 0))",
        "PackU8(data, (uchar)(AccountInfoInteger(ACCOUNT_TRADE_EXPERT) != 0 ? 1 : 0))",
        "PackI32(data, (int)AccountInfoInteger(ACCOUNT_MARGIN_MODE))",
        "PackI32(data, (int)AccountInfoInteger(ACCOUNT_CURRENCY_DIGITS))",
        "PackU8(data, (uchar)(AccountInfoInteger(ACCOUNT_FIFO_CLOSE) != 0 ? 1 : 0))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_BALANCE))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_CREDIT))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_PROFIT))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_EQUITY))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_FREE))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_LEVEL))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_SO_CALL))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_SO_SO))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_INITIAL))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_MARGIN_MAINTENANCE))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_ASSETS))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_LIABILITIES))",
        "PackF64(data, AccountInfoDouble(ACCOUNT_COMMISSION_BLOCKED))",
        "PackStr(data, AccountInfoString(ACCOUNT_NAME))",
        "PackStr(data, AccountInfoString(ACCOUNT_SERVER))",
        "PackStr(data, AccountInfoString(ACCOUNT_CURRENCY))",
        "PackStr(data, AccountInfoString(ACCOUNT_COMPANY))",
    ];
    let positions: Vec<usize> = packs
        .iter()
        .map(|k| {
            body.find(k)
                .unwrap_or_else(|| panic!("EA HandleAccount missing {k}"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|w| w[0] < w[1]),
        "EA packs AccountInfo fields in the wrong order: {positions:?}"
    );
    assert!(!body.contains("PackFixedString32"));
}

#[test]
fn ea_terminal_info_layout_matches_rust_wire_order() {
    let ea = ea_source();
    let body = &ea[ea
        .find("void HandleTerminalInfo(")
        .expect("HandleTerminalInfo")..];
    let body = &body[..body.find("\n}\n").unwrap()];
    let packs = [
        "PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_COMMUNITY_ACCOUNT) != 0 ? 1 : 0))",
        "PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_COMMUNITY_CONNECTION) != 0 ? 1 : 0))",
        "PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_CONNECTED) != 0 ? 1 : 0))",
        "PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_DLLS_ALLOWED) != 0 ? 1 : 0))",
        "PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_TRADE_ALLOWED) != 0 ? 1 : 0))",
        "PackU8(data, (uchar)(MQLInfoInteger(MQL_TRADE_ALLOWED) == 0 ? 1 : 0))",
        "PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_EMAIL_ENABLED) != 0 ? 1 : 0))",
        "PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_FTP_ENABLED) != 0 ? 1 : 0))",
        "PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_NOTIFICATIONS_ENABLED) != 0 ? 1 : 0))",
        "PackU8(data, (uchar)(TerminalInfoInteger(TERMINAL_MQID) != 0 ? 1 : 0))",
        "PackI32(data, (int)TerminalInfoInteger(TERMINAL_BUILD))",
        "PackI32(data, (int)TerminalInfoInteger(TERMINAL_MAXBARS))",
        "PackI32(data, (int)TerminalInfoInteger(TERMINAL_CODEPAGE))",
        "PackI64(data, TerminalInfoInteger(TERMINAL_PING_LAST))",
        "PackF64(data, TerminalInfoDouble(TERMINAL_COMMUNITY_BALANCE))",
        "PackF64(data, TerminalInfoDouble(TERMINAL_RETRANSMISSION))",
        "PackStr(data, TerminalInfoString(TERMINAL_COMPANY))",
        "PackStr(data, TerminalInfoString(TERMINAL_NAME))",
        "PackStr(data, TerminalInfoString(TERMINAL_LANGUAGE))",
        "PackStr(data, TerminalInfoString(TERMINAL_PATH))",
        "PackStr(data, TerminalInfoString(TERMINAL_DATA_PATH))",
        "PackStr(data, TerminalInfoString(TERMINAL_COMMONDATA_PATH))",
    ];
    let positions: Vec<usize> = packs
        .iter()
        .map(|k| {
            body.find(k)
                .unwrap_or_else(|| panic!("EA HandleTerminalInfo missing {k}"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|w| w[0] < w[1]),
        "EA packs TerminalInfo fields in the wrong order: {positions:?}"
    );
}

#[test]
fn ea_positions_response_layout_matches_rust_wire_order() {
    let ea = ea_source();
    let body = &ea[ea
        .find("void HandlePositionsGet(")
        .expect("HandlePositionsGet")..];
    let body = &body[..body.find("\n}\n").unwrap()];
    let packs = [
        "PackU64(data, ticket)",
        "PackI64(data, pos_time)",
        "PackI32(data, pos_type)",
        "PackU64(data, pos_magic)",
        "PackF64(data, volume)",
        "PackF64(data, price_open)",
        "PackF64(data, sl)",
        "PackF64(data, tp)",
        "PackF64(data, price_curr)",
        "PackF64(data, profit)",
        "PackF64(data, swap)",
        "PackFixedString32(data, sym)",
        "PackFixedString32(data, comment)",
        "PackU64(data, pos_id)",
        "PackI32(data, pos_reason)",
        "PackI64(data, pos_time_msc)",
        "PackI64(data, pos_time_upd)",
        "PackI64(data, pos_time_upd_msc)",
    ];
    let positions: Vec<usize> = packs
        .iter()
        .map(|k| {
            body.find(k)
                .unwrap_or_else(|| panic!("EA HandlePositionsGet missing {k}"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|w| w[0] < w[1]),
        "EA packs Mt5Position fields in the wrong order: {positions:?}"
    );
}

#[test]
fn ea_deals_request_layout_matches_rust_wire_order() {
    // Request order is from, to, magic, symbol, ticket, position, offset, max_items.
    let ea = ea_source();

    let h = &ea[ea.find("void HandleDealsGet(").unwrap()..];
    let h = &h[..h.find("\n}\n").unwrap()];
    let order: Vec<usize> = [
        "SafeUnpackI64(payload, off, len, from_utc)",
        "SafeUnpackI64(payload, off, len, to_utc)",
        "SafeUnpackU64(payload, off, len, magic_filter)",
        "SafeUnpackStr(payload, off, len, symbol_filter)",
        "SafeUnpackU64(payload, off, len, ticket_filter)",
        "SafeUnpackU64(payload, off, len, position_filter)",
        "SafeUnpackI32(payload, off, len, item_offset)",
        "SafeUnpackI32(payload, off, len, max_items)",
    ]
    .iter()
    .map(|k| h.find(k).unwrap_or_else(|| panic!("EA missing {k}")))
    .collect();
    assert!(
        order.windows(2).all(|w| w[0] < w[1]),
        "EA unpacks in the wrong order"
    );

    // EA response field order == Mt5Deal field order.
    // HandleDealsGet uses inline byte packing (no Pack* helpers) to avoid O(n^2)
    // ArrayResize; verify field order matches Rust Mt5Deal layout.
    let packs: Vec<usize> = [
        "// Pack U64 ticket",
        "// Pack U64 order",
        "// Pack U64 position_id",
        "long v = deal_time;",
        "v = deal_time_msc;",
        "// Pack I32 deal_type",
        "// Pack I32 deal_entry",
        "// Pack U64 magic",
        "// Pack F64 volume",
        "// Pack F64 price",
        "// Pack F64 commission",
        "// Pack F64 swap",
        "// Pack F64 profit",
        "// Pack F64 fee",
        "// Pack I32 deal_reason",
        "StringToCharArray(sym, data, str_offset, 31);",
        "StringToCharArray(comment, data, str_offset + 32, 31);",
        "StringToCharArray(external_id, data, str_offset + 64, 31);",
    ]
    .iter()
    .map(|k| h.rfind(k).unwrap_or_else(|| panic!("EA missing {k}")))
    .collect();
    assert!(
        packs.windows(2).all(|w| w[0] < w[1]),
        "EA packs Mt5Deal fields in the wrong order: {packs:?}"
    );
}

#[test]
fn book_event_timestamp_uses_server_time_msc_not_uptime() {
    let ea = ea_source();
    let book_fn = ea
        .split("void OnBookEvent(")
        .nth(1)
        .expect("void OnBookEvent must be present in EA");
    let book_body = book_fn
        .split("\n}\n")
        .next()
        .expect("end of OnBookEvent function body");

    assert!(
        book_body.contains("ServerTimeMsc()"),
        "OnBookEvent must use ServerTimeMsc() for timestamp"
    );
    assert!(
        !book_body.contains("GetMicrosecondCount"),
        "OnBookEvent must not use GetMicrosecondCount uptime for timestamp"
    );
}

#[test]
fn synthetic_book_event_with_epoch_ms_round_trips() {
    let mut sym = [0u8; 32];
    sym[..6].copy_from_slice(b"EURUSD");
    let raw = Mt5BookEvent {
        symbol: sym,
        time_msc: 1_710_000_200_789,
        book_type: 1,
        _pad: 0,
        price: 1.08530,
        volume: 100.0,
        event_seq: 42,
    };
    let event = BookEvent::from_raw(raw);
    assert_eq!(event.symbol, "EURUSD");
    assert_eq!(event.time_msc, 1_710_000_200_789);
    assert!(event.is_buy);
    assert_eq!(event.price, 1.08530);
    assert_eq!(event.volume, 100.0);
}

#[test]
fn rust_ea_default_magic_matches_ea_input() {
    let ea = ea_source();
    let value = ea
        .lines()
        .find(|l| {
            l.contains("InpMagicNumber")
                && (l.trim_start().starts_with("input") || l.trim_start().starts_with("MT5_INPUT"))
        })
        .and_then(|l| l.split('=').nth(1))
        .and_then(|s| s.split(';').next())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .expect("failed to extract InpMagicNumber default from shared MQL5 inputs");
    assert_eq!(value, mt5_bridge::constants::EA_DEFAULT_MAGIC);
}

#[test]
fn rust_ea_enforce_magic_defaults_to_true() {
    let ea = ea_source();
    let value = ea
        .lines()
        .find(|l| {
            l.contains("InpEnforceMagicNumber")
                && (l.trim_start().starts_with("input") || l.trim_start().starts_with("MT5_INPUT"))
        })
        .and_then(|l| l.split('=').nth(1))
        .and_then(|s| s.split(';').next())
        .map(|s| s.trim())
        .expect("failed to extract InpEnforceMagicNumber default from shared MQL5 inputs");
    assert_eq!(value, "true");
}

#[test]
fn ea_stats_response_layout_matches_rust_wire_order() {
    // EA HandleStats must pack the full Mt5Stats wire layout (64 bytes) in the
    // same field order as src/ffi.rs::Mt5Stats:
    //   u64 uptime_secs; u64 requests_total; u64 tick_drops; u64 trade_drops;
    //   u64 book_drops; u64 bar_drops; u32 tick_queue_depth; u32 trade_queue_depth;
    //   i32 last_error; u32 protocol.
    let ea = ea_source();
    let body = &ea[ea
        .find("void HandleStats(")
        .expect("EA HandleStats must be present")..];
    let body = &body[..body.find("\n}\n").expect("end of EA HandleStats body")];

    let packs = [
        "PackU64(data, 0)",                         // uptime_secs
        "PackU64(data, 0)",                         // requests_total
        "PackU64(data, g_ticks_dropped_total)",     // tick_drops
        "PackU64(data, g_trades_dropped_total)",    // trade_drops
        "PackU64(data, 0)",                         // book_drops
        "PackU64(data, 0)",                         // bar_drops
        "PackU32(data, (uint)g_tick_queue_count)",  // tick_queue_depth
        "PackU32(data, (uint)g_trade_queue_count)", // trade_queue_depth
        "PackI32(data, 0)",                         // last_error
        "PackU32(data, PROTOCOL_VERSION)",          // protocol
    ];
    let mut pos = 0;
    for pack in &packs {
        let found = body[pos..]
            .find(pack)
            .unwrap_or_else(|| panic!("EA HandleStats missing {pack}"));
        pos += found + pack.len();
    }
    assert_eq!(
        body.matches("PackU64").count(),
        6,
        "EA HandleStats must pack 6 x u64 counters"
    );
    assert_eq!(
        body.matches("PackU32").count(),
        3,
        "EA HandleStats must pack 3 x u32 fields"
    );
    assert_eq!(
        body.matches("PackI32").count(),
        1,
        "EA HandleStats must pack 1 x i32 field"
    );
    // 6 x 8 + 4 x 4 = 64 bytes
    assert_eq!(std::mem::size_of::<Mt5Stats>(), 64);
}

#[test]
fn service_stats_handler_matches_ea() {
    // The command-pipe service shares MarketData_Terminal.mqh / MarketData_Dispatch.mqh
    // with the EA, so its CMD_STATS handling and queue-depth globals must mirror the EA.
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let svc = fs::read_to_string(format!(
        "{manifest_dir}/mql5/Services/mt5_bridge_service.mq5"
    ))
    .unwrap_or_else(|e| panic!("cannot read service: {e}"));
    assert!(
        svc.contains("MarketData_Terminal.mqh"),
        "service must include MarketData_Terminal.mqh (HandleStats)"
    );
    assert!(
        svc.contains("MarketData_Dispatch.mqh"),
        "service must include MarketData_Dispatch.mqh (CMD_STATS dispatch)"
    );
    assert!(
        svc.contains("g_tick_queue_count"),
        "service must mirror tick queue depth"
    );
    assert!(
        svc.contains("g_trade_queue_count"),
        "service must mirror trade queue depth"
    );
}
