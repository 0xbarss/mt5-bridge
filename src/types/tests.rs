//! Tests for `mt5_bridge::types`.

#![allow(clippy::disallowed_methods)]

use super::*;
use crate::constants::{EA_DEFAULT_MAGIC, EA_DEFAULT_MAGIC_TYPED};
use crate::error::Mt5Error;
use crate::ffi::PROTOCOL_VERSION;
use crate::types::order_enums::OrderType;

/// Minimal `SymbolInfo` fixture with a conventional FX configuration.
fn make_symbol(name: &str) -> SymbolInfo {
    SymbolInfo {
        name: name.to_string(),
        point: 0.00001,
        trade_tick_value: 1.0,
        trade_tick_size: 0.00001,
        volume_step: 0.01,
        volume_min: 0.01,
        volume_max: 100.0,
        spread: 1,
        digits: 5,
        ..Default::default()
    }
}

#[test]
fn test_timeframe_constants() {
    assert_eq!(Timeframe::M1.to_mt5_const(), 1);
    assert_eq!(Timeframe::M4.to_mt5_const(), 4);
    assert_eq!(Timeframe::M15.to_mt5_const(), 15);
    assert_eq!(Timeframe::H1.to_mt5_const(), 16385);
    assert_eq!(Timeframe::D1.to_mt5_const(), 16408);
    assert_eq!(Timeframe::M1.seconds(), 60);
    assert_eq!(Timeframe::M4.seconds(), 240);
    assert_eq!(Timeframe::H1.seconds(), 3600);
}

#[test]
fn test_timeframe_parsing() {
    assert_eq!("m15".parse::<Timeframe>().unwrap(), Timeframe::M15);
    assert_eq!("m4".parse::<Timeframe>().unwrap(), Timeframe::M4);
    assert_eq!("1h".parse::<Timeframe>().unwrap(), Timeframe::H1);
    assert_eq!("D1".parse::<Timeframe>().unwrap(), Timeframe::D1);
}

#[test]
fn test_lot_rounding() {
    let sym = make_symbol("EURUSD");

    assert_eq!(sym.round_lot(0.004), 0.0);
    assert_eq!(sym.round_lot(0.126), 0.13);
    assert_eq!(sym.round_lot(150.0), 100.0);
    assert!(sym.is_valid_lot(0.12));
    assert!(!sym.is_valid_lot(0.004));

    // Float noise elimination (0.29 / 0.01)
    assert_eq!(sym.round_lot(0.29), 0.29);
    assert_eq!(sym.round_lot(0.07), 0.07);

    // Tolerance for floating-point underflow slightly below min_lot
    assert_eq!(sym.round_lot(0.009999999999999998), 0.01);
    assert!(sym.is_valid_lot(0.009999999999999998));

    // Floor lot (essential for risk management so risk is not exceeded)
    assert_eq!(sym.floor_lot(0.129), 0.12);
    assert_eq!(sym.floor_lot(0.009), 0.0);

    // Ceil lot
    assert_eq!(sym.ceil_lot(0.121), 0.13);
    assert_eq!(sym.ceil_lot(0.001), 0.01);
}

#[test]
fn test_lot_rounding_min_offset_pairs() {
    // Many CFD/crypto/index pairs have min_lot that is NOT a multiple of lot_step
    // E.g., min_lot = 0.05, lot_step = 0.02 -> allowed: 0.05, 0.07, 0.09, 0.11...
    let sym = SymbolInfo {
        name: "CFD_INDEX".to_string(),
        point: 0.01,
        trade_tick_value: 1.0,
        trade_tick_size: 0.01,
        volume_step: 0.02,
        volume_min: 0.05,
        volume_max: 50.0,
        spread: 2,
        digits: 2,
        ..Default::default()
    };

    assert!(!sym.is_min_lot_zero_aligned());
    assert_eq!(sym.lot_digits(), 2);

    // Minimum lot itself MUST be valid and round to itself
    assert!(sym.is_valid_lot(0.05));
    assert_eq!(sym.round_lot(0.05), 0.05);

    // Step increments from min_lot (0.05 + 0.02 = 0.07)
    assert!(sym.is_valid_lot(0.07));
    assert_eq!(sym.round_lot(0.07), 0.07);

    assert!(sym.is_valid_lot(0.09));
    assert_eq!(sym.round_lot(0.09), 0.09);

    // Rounding nearest to min_lot grid
    assert_eq!(sym.round_lot(0.06), 0.07);
    assert_eq!(sym.floor_lot(0.06), 0.05);
    assert_eq!(sym.ceil_lot(0.06), 0.07);

    // Invalid lot not on step grid
    assert!(!sym.is_valid_lot(0.065));

    // Sub-min lot returns 0.0
    assert_eq!(sym.round_lot(0.02), 0.0);
    assert_eq!(sym.floor_lot(0.04), 0.0);
}

#[test]
fn test_calculate_lot_size_basic_fx() {
    // EURUSD: point=0.00001, tick_value=1.0, tick_size=0.00001, lot_step=0.01, min=0.01, max=100.0
    let sym = make_symbol("EURUSD");

    // risk_amount = 10000 * 1% = 100; stop_distance_points = 0.0050 / 0.00001 = 500;
    // point_value_per_lot = 1.0; lot_raw = 100 / (500 * 1.0) = 0.2
    let lot = sym.calculate_lot_size(1.0, 0.0050, 10_000.0);
    assert!((lot - 0.20).abs() < 1e-9);

    // Double the risk -> double the lot
    let lot2 = sym.calculate_lot_size(2.0, 0.0050, 10_000.0);
    assert!((lot2 - 0.40).abs() < 1e-9);

    // Double the stop distance -> half the lot
    let lot3 = sym.calculate_lot_size(1.0, 0.0100, 10_000.0);
    assert!((lot3 - 0.10).abs() < 1e-9);

    // Double the balance -> double the lot
    let lot4 = sym.calculate_lot_size(1.0, 0.0050, 20_000.0);
    assert!((lot4 - 0.40).abs() < 1e-9);
}

#[test]
fn test_calculate_lot_size_index_tick_size_scaling() {
    // US500: point=0.01, tick_value=12.50, tick_size=0.25, lot_step=0.1, min=0.1, max=100.0
    // point_value(1.0) = (0.01/0.25) * 12.50 = 0.50 per point per lot
    let sym = SymbolInfo {
        name: "US500".to_string(),
        point: 0.01,
        trade_tick_value: 12.50,
        trade_tick_size: 0.25,
        volume_step: 0.1,
        volume_min: 0.1,
        volume_max: 100.0,
        spread: 2,
        digits: 2,
        ..Default::default()
    };

    // risk_amount = 100; stop_distance_points = 0.25 / 0.01 = 25;
    // lot_raw = 100 / (25 * 0.50) = 100 / 12.5 = 8.0
    let lot = sym.calculate_lot_size(1.0, 0.25, 10_000.0);
    assert!((lot - 8.0).abs() < 1e-9);
}

#[test]
fn test_calculate_lot_size_invalid_inputs() {
    let sym = make_symbol("EURUSD");

    assert_eq!(sym.calculate_lot_size(0.0, 0.0050, 10_000.0), 0.0);
    assert_eq!(sym.calculate_lot_size(-1.0, 0.0050, 10_000.0), 0.0);
    assert_eq!(sym.calculate_lot_size(1.0, 0.0, 10_000.0), 0.0);
    assert_eq!(sym.calculate_lot_size(1.0, -0.0050, 10_000.0), 0.0);
    assert_eq!(sym.calculate_lot_size(1.0, 0.0050, 0.0), 0.0);
    assert_eq!(sym.calculate_lot_size(1.0, 0.0050, -100.0), 0.0);

    // Non-finite inputs
    assert_eq!(sym.calculate_lot_size(f64::NAN, 0.0050, 10_000.0), 0.0);
    assert_eq!(sym.calculate_lot_size(1.0, f64::NAN, 10_000.0), 0.0);
    assert_eq!(sym.calculate_lot_size(1.0, 0.0050, f64::NAN), 0.0);
    assert_eq!(sym.calculate_lot_size(f64::INFINITY, 0.0050, 10_000.0), 0.0);
    assert_eq!(sym.calculate_lot_size(1.0, f64::INFINITY, 10_000.0), 0.0);
    assert_eq!(sym.calculate_lot_size(1.0, 0.0050, f64::INFINITY), 0.0);
}

#[test]
fn test_calculate_lot_size_zero_point() {
    let mut sym = make_symbol("EURUSD");
    sym.point = 0.0;
    assert_eq!(sym.calculate_lot_size(1.0, 0.0050, 10_000.0), 0.0);
}

#[test]
fn test_calculate_lot_size_zero_point_value() {
    let mut sym = make_symbol("EURUSD");
    sym.trade_tick_value = 0.0;
    assert_eq!(sym.calculate_lot_size(1.0, 0.0050, 10_000.0), 0.0);
}

#[test]
fn test_calculate_lot_size_below_min_lot() {
    // Very small risk -> lot_raw below volume_min (0.01) -> floor_lot returns 0.0
    let sym = make_symbol("EURUSD");
    let lot = sym.calculate_lot_size(0.0001, 0.0050, 10_000.0);
    assert_eq!(lot, 0.0);
}

#[test]
fn test_calculate_lot_size_above_max_lot() {
    // Huge risk -> clamped to volume_max (100.0)
    let sym = make_symbol("EURUSD");
    let lot = sym.calculate_lot_size(100.0, 0.00001, 10_000.0);
    assert_eq!(lot, 100.0);
}

#[test]
fn test_calculate_lot_size_floors_never_rounds_up() {
    // floor_lot never rounds up: risk is never exceeded
    let sym = make_symbol("EURUSD");
    // lot_raw = 0.125 -> floor to 0.12 (not 0.13)
    let lot = sym.calculate_lot_size(1.25, 0.0050, 10_000.0);
    // risk_amount = 125; stop_distance_points = 500; point_value_per_lot = 1.0;
    // lot_raw = 125 / 500 = 0.25 -> floor_lot(0.25) = 0.25
    assert!((lot - 0.25).abs() < 1e-9);
    // Verify floor_lot behavior directly: 0.129 -> 0.12
    assert_eq!(sym.floor_lot(0.129), 0.12);
}

#[test]
fn test_bar_calculations() {
    let bar = Bar::new(1700000000, 1.1000, 1.1050, 1.0950, 1.1020, 500.0);
    assert!((bar.mid() - 1.1000).abs() < 1e-6);
    assert!((bar.typical_price() - ((1.1050 + 1.0950 + 1.1020) / 3.0)).abs() < 1e-6);
    assert!((bar.range() - 0.0100).abs() < 1e-6);
    assert!(bar.is_bullish());
    assert!(!bar.is_bearish());
}

#[test]
fn test_account_info_fields() {
    let acct = AccountInfo {
        balance: 10000.0,
        equity: 10500.0,
        margin: 2000.0,
        margin_free: 8500.0,
        profit: 500.0,
        margin_level: 525.0,
        leverage: 100.0,
        ..Default::default()
    };
    assert_eq!(acct.profit, 500.0);
    assert_eq!(acct.margin_level, 525.0);
    assert_eq!(acct.equity - acct.balance, acct.profit);
}

#[test]
fn test_account_info_decodes_wire_payload() {
    let mut writer = crate::protocol::PayloadWriter::new();
    writer.push_i64(123456);
    writer.push_i32(2);
    writer.push_f64(100.0);
    writer.push_i32(50);
    writer.push_i32(1);
    writer.push_u8(1);
    writer.push_u8(0);
    writer.push_i32(2);
    writer.push_i32(2);
    writer.push_u8(1);
    writer.push_f64(10_000.5);
    writer.push_f64(250.0);
    writer.push_f64(75.25);
    writer.push_f64(10_325.75);
    writer.push_f64(500.0);
    writer.push_f64(9_825.75);
    writer.push_f64(2065.15);
    writer.push_f64(50.0);
    writer.push_f64(30.0);
    writer.push_f64(100.0);
    writer.push_f64(50.0);
    writer.push_f64(11_000.0);
    writer.push_f64(1_000.0);
    writer.push_f64(12.5);
    writer.push_str("Jane Doe");
    writer.push_str("Broker-Demo");
    writer.push_str("USD");
    writer.push_str("Example Broker Ltd.");

    let payload = writer.into_bytes();
    assert_eq!(
        payload.len(),
        151 + 4 * 4
            + "Jane Doe".len()
            + "Broker-Demo".len()
            + "USD".len()
            + "Example Broker Ltd.".len()
    );
    let acct = AccountInfo::from_wire_payload(&payload).unwrap();
    assert_eq!(acct.login, 123456);
    assert_eq!(acct.trade_mode, 2);
    assert_eq!(acct.leverage, 100.0);
    assert_eq!(acct.limit_orders, 50);
    assert_eq!(acct.margin_so_mode, 1);
    assert!(acct.trade_allowed);
    assert!(!acct.trade_expert);
    assert_eq!(acct.margin_mode, 2);
    assert_eq!(acct.currency_digits, 2);
    assert!(acct.fifo_close);
    assert_eq!(acct.balance, 10_000.5);
    assert_eq!(acct.credit, 250.0);
    assert_eq!(acct.profit, 75.25);
    assert_eq!(acct.equity, 10_325.75);
    assert_eq!(acct.margin, 500.0);
    assert_eq!(acct.margin_free, 9_825.75);
    assert_eq!(acct.margin_level, 2065.15);
    assert_eq!(acct.margin_so_call, 50.0);
    assert_eq!(acct.margin_so_so, 30.0);
    assert_eq!(acct.margin_initial, 100.0);
    assert_eq!(acct.margin_maintenance, 50.0);
    assert_eq!(acct.assets, 11_000.0);
    assert_eq!(acct.liabilities, 1_000.0);
    assert_eq!(acct.commission_blocked, 12.5);
    assert_eq!(acct.name, "Jane Doe");
    assert_eq!(acct.server, "Broker-Demo");
    assert_eq!(acct.currency, "USD");
    assert_eq!(acct.company, "Example Broker Ltd.");

    for cut in 0..payload.len() {
        assert!(
            AccountInfo::from_wire_payload(&payload[..cut]).is_err(),
            "truncation at byte {cut} must fail"
        );
    }
    let mut with_trailing = payload.clone();
    with_trailing.push(0);
    assert!(AccountInfo::from_wire_payload(&with_trailing).is_err());
}

fn make_symbol_payload(info: &crate::ffi::Mt5SymInfo, name: &str) -> Vec<u8> {
    let bytes = unsafe {
        std::slice::from_raw_parts(
            (info as *const crate::ffi::Mt5SymInfo) as *const u8,
            std::mem::size_of::<crate::ffi::Mt5SymInfo>(),
        )
    };
    let mut payload = bytes.to_vec();
    for value in ["", "", "", "", "", "", "", "", "", name, "", ""] {
        payload.extend_from_slice(&(value.len() as u32).to_le_bytes());
        payload.extend_from_slice(value.as_bytes());
    }
    payload
}

#[test]
fn test_symbols_page_decodes_framed_payloads() {
    let eurusd = crate::ffi::Mt5SymInfo {
        point: 0.00001,
        digits: 5,
        spread: 2,
        ..Default::default()
    };
    let gbpusd = crate::ffi::Mt5SymInfo {
        point: 0.0001,
        digits: 4,
        spread: 3,
        ..Default::default()
    };
    let p1 = make_symbol_payload(&eurusd, "EURUSD");
    let p2 = make_symbol_payload(&gbpusd, "GBPUSD");

    let mut page = Vec::new();
    for entry in [&p1, &p2] {
        page.extend_from_slice(&(entry.len() as u32).to_le_bytes());
        page.extend_from_slice(entry);
    }

    let symbols = SymbolInfo::decode_symbols_page(&page).unwrap();
    assert_eq!(symbols.len(), 2);
    assert_eq!(symbols[0].name, "EURUSD");
    assert_eq!(symbols[0].point, 0.00001);
    assert_eq!(symbols[0].digits, 5);
    assert_eq!(symbols[0].spread, 2);
    assert_eq!(symbols[1].name, "GBPUSD");
    assert_eq!(symbols[1].point, 0.0001);
    assert_eq!(symbols[1].digits, 4);
    assert_eq!(symbols[1].spread, 3);

    assert!(SymbolInfo::decode_symbols_page(&[]).unwrap().is_empty());
}

#[test]
fn test_symbols_page_rejects_malformed_framing() {
    let payload = make_symbol_payload(&crate::ffi::Mt5SymInfo::default(), "EURUSD");

    let err = |page: &[u8]| {
        assert!(matches!(
            SymbolInfo::decode_symbols_page(page),
            Err(Mt5Error::SymbolsGetFailed(-1))
        ));
    };

    // Truncated length prefix.
    for cut in 1..4 {
        err(&vec![0u8; cut]);
    }

    // Declared entry length exceeds remaining payload.
    let mut overlong = ((payload.len() + 1) as u32).to_le_bytes().to_vec();
    overlong.extend_from_slice(&payload);
    err(&overlong);

    // Valid frame length, but inner symbol payload is truncated by one byte.
    let mut short_entry = ((payload.len() - 1) as u32).to_le_bytes().to_vec();
    short_entry.extend_from_slice(&payload[..payload.len() - 1]);
    err(&short_entry);

    // Trailing partial frame after a valid entry.
    let mut trailing_frame = (payload.len() as u32).to_le_bytes().to_vec();
    trailing_frame.extend_from_slice(&payload);
    trailing_frame.extend_from_slice(&[1, 2, 3]);
    err(&trailing_frame);

    // Trailing bytes inside an entry payload are rejected.
    let mut extended = payload.clone();
    extended.push(0);
    let mut trailing_inner = (extended.len() as u32).to_le_bytes().to_vec();
    trailing_inner.extend_from_slice(&extended);
    err(&trailing_inner);

    // Zero-length entry cannot contain a symbol payload.
    err(&[0, 0, 0, 0]);
}

#[test]
fn test_symbol_info_decodes_wire_payload() {
    let mut writer = crate::protocol::PayloadWriter::new();
    writer.push_u8(1); // custom
    writer.push_i32(1001); // chart_mode
    writer.push_u8(0); // select
    writer.push_u8(1); // visible
    writer.push_i64(2000000004); // session_deals
    writer.push_i64(2000000005); // session_buy_orders
    writer.push_i64(2000000006); // session_sell_orders
    writer.push_i64(2000000007); // volume
    writer.push_i64(2000000008); // volumehigh
    writer.push_i64(2000000009); // volumelow
    writer.push_i64(2000000010); // time
    writer.push_i32(1011); // digits
    writer.push_i32(1012); // spread
    writer.push_u8(0); // spread_float
    writer.push_i32(1014); // ticks_bookdepth
    writer.push_i32(1015); // trade_calc_mode
    writer.push_i32(1016); // trade_mode
    writer.push_i64(2000000017); // start_time
    writer.push_i64(2000000018); // expiration_time
    writer.push_i32(1019); // trade_stops_level
    writer.push_i32(1020); // trade_freeze_level
    writer.push_i32(1021); // trade_exemode
    writer.push_i32(1022); // swap_mode
    writer.push_i32(1023); // swap_rollover3days
    writer.push_u8(1); // margin_hedged_use_leg
    writer.push_i32(1025); // expiration_mode
    writer.push_i32(1026); // filling_mode
    writer.push_i32(1027); // order_mode
    writer.push_i32(1028); // order_gtc_mode
    writer.push_i32(1029); // option_mode
    writer.push_i32(1030); // option_right
    writer.push_f64(3031.5); // bid
    writer.push_f64(3032.5); // bidhigh
    writer.push_f64(3033.5); // bidlow
    writer.push_f64(3034.5); // ask
    writer.push_f64(3035.5); // askhigh
    writer.push_f64(3036.5); // asklow
    writer.push_f64(3037.5); // last
    writer.push_f64(3038.5); // lasthigh
    writer.push_f64(3039.5); // lastlow
    writer.push_f64(3040.5); // volume_real
    writer.push_f64(3041.5); // volumehigh_real
    writer.push_f64(3042.5); // volumelow_real
    writer.push_f64(3043.5); // option_strike
    writer.push_f64(3044.5); // point
    writer.push_f64(3045.5); // trade_tick_value
    writer.push_f64(3046.5); // trade_tick_value_profit
    writer.push_f64(3047.5); // trade_tick_value_loss
    writer.push_f64(3048.5); // trade_tick_size
    writer.push_f64(3049.5); // trade_contract_size
    writer.push_f64(3050.5); // trade_accrued_interest
    writer.push_f64(3051.5); // trade_face_value
    writer.push_f64(3052.5); // trade_liquidity_rate
    writer.push_f64(3053.5); // volume_min
    writer.push_f64(3054.5); // volume_max
    writer.push_f64(3055.5); // volume_step
    writer.push_f64(3056.5); // volume_limit
    writer.push_f64(3057.5); // swap_long
    writer.push_f64(3058.5); // swap_short
    writer.push_f64(3059.5); // margin_initial
    writer.push_f64(3060.5); // margin_maintenance
    writer.push_f64(3061.5); // session_volume
    writer.push_f64(3062.5); // session_turnover
    writer.push_f64(3063.5); // session_interest
    writer.push_f64(3064.5); // session_buy_orders_volume
    writer.push_f64(3065.5); // session_sell_orders_volume
    writer.push_f64(3066.5); // session_open
    writer.push_f64(3067.5); // session_close
    writer.push_f64(3068.5); // session_aw
    writer.push_f64(3069.5); // session_price_settlement
    writer.push_f64(3070.5); // session_price_limit_min
    writer.push_f64(3071.5); // session_price_limit_max
    writer.push_f64(3072.5); // margin_hedged
    writer.push_f64(3073.5); // price_change
    writer.push_f64(3074.5); // price_volatility
    writer.push_f64(3075.5); // price_theoretical
    writer.push_f64(3076.5); // price_greeks_delta
    writer.push_f64(3077.5); // price_greeks_theta
    writer.push_f64(3078.5); // price_greeks_gamma
    writer.push_f64(3079.5); // price_greeks_vega
    writer.push_f64(3080.5); // price_greeks_rho
    writer.push_f64(3081.5); // price_greeks_omega
    writer.push_f64(3082.5); // price_sensitivity
    writer.push_f64(3083.5); // basis
    writer.push_str("category-value"); // category
    writer.push_str("currency_base-value"); // currency_base
    writer.push_str("currency_profit-value"); // currency_profit
    writer.push_str("currency_margin-value"); // currency_margin
    writer.push_str("bank-value"); // bank
    writer.push_str("description-value"); // description
    writer.push_str("exchange-value"); // exchange
    writer.push_str("formula-value"); // formula
    writer.push_str("isin-value"); // isin
    writer.push_str("name-value"); // name
    writer.push_str("page-value"); // page
    writer.push_str("path-value"); // path

    let payload = writer.into_bytes();
    assert_eq!(payload.len(), 569 + 12 * 4 + 169);
    let info = SymbolInfo::from_wire_payload(&payload).unwrap();
    assert_eq!(
        info,
        SymbolInfo {
            custom: true,
            chart_mode: 1001,
            select: false,
            visible: true,
            session_deals: 2000000004,
            session_buy_orders: 2000000005,
            session_sell_orders: 2000000006,
            volume: 2000000007,
            volumehigh: 2000000008,
            volumelow: 2000000009,
            time: 2000000010,
            digits: 1011,
            spread: 1012,
            spread_float: false,
            ticks_bookdepth: 1014,
            trade_calc_mode: 1015,
            trade_mode: 1016,
            start_time: 2000000017,
            expiration_time: 2000000018,
            trade_stops_level: 1019,
            trade_freeze_level: 1020,
            trade_exemode: 1021,
            swap_mode: 1022,
            swap_rollover3days: 1023,
            margin_hedged_use_leg: true,
            expiration_mode: 1025,
            filling_mode: 1026,
            order_mode: 1027,
            order_gtc_mode: 1028,
            option_mode: 1029,
            option_right: 1030,
            bid: 3031.5,
            bidhigh: 3032.5,
            bidlow: 3033.5,
            ask: 3034.5,
            askhigh: 3035.5,
            asklow: 3036.5,
            last: 3037.5,
            lasthigh: 3038.5,
            lastlow: 3039.5,
            volume_real: 3040.5,
            volumehigh_real: 3041.5,
            volumelow_real: 3042.5,
            option_strike: 3043.5,
            point: 3044.5,
            trade_tick_value: 3045.5,
            trade_tick_value_profit: 3046.5,
            trade_tick_value_loss: 3047.5,
            trade_tick_size: 3048.5,
            trade_contract_size: 3049.5,
            trade_accrued_interest: 3050.5,
            trade_face_value: 3051.5,
            trade_liquidity_rate: 3052.5,
            volume_min: 3053.5,
            volume_max: 3054.5,
            volume_step: 3055.5,
            volume_limit: 3056.5,
            swap_long: 3057.5,
            swap_short: 3058.5,
            margin_initial: 3059.5,
            margin_maintenance: 3060.5,
            session_volume: 3061.5,
            session_turnover: 3062.5,
            session_interest: 3063.5,
            session_buy_orders_volume: 3064.5,
            session_sell_orders_volume: 3065.5,
            session_open: 3066.5,
            session_close: 3067.5,
            session_aw: 3068.5,
            session_price_settlement: 3069.5,
            session_price_limit_min: 3070.5,
            session_price_limit_max: 3071.5,
            margin_hedged: 3072.5,
            price_change: 3073.5,
            price_volatility: 3074.5,
            price_theoretical: 3075.5,
            price_greeks_delta: 3076.5,
            price_greeks_theta: 3077.5,
            price_greeks_gamma: 3078.5,
            price_greeks_vega: 3079.5,
            price_greeks_rho: 3080.5,
            price_greeks_omega: 3081.5,
            price_sensitivity: 3082.5,
            basis: 3083.5,
            category: "category-value".to_string(),
            currency_base: "currency_base-value".to_string(),
            currency_profit: "currency_profit-value".to_string(),
            currency_margin: "currency_margin-value".to_string(),
            bank: "bank-value".to_string(),
            description: "description-value".to_string(),
            exchange: "exchange-value".to_string(),
            formula: "formula-value".to_string(),
            isin: "isin-value".to_string(),
            name: "name-value".to_string(),
            page: "page-value".to_string(),
            path: "path-value".to_string(),
        }
    );

    for cut in 0..payload.len() {
        assert!(
            SymbolInfo::from_wire_payload(&payload[..cut]).is_err(),
            "truncation at byte {cut} must fail"
        );
    }
    let mut with_trailing = payload.clone();
    with_trailing.push(0);
    assert!(SymbolInfo::from_wire_payload(&with_trailing).is_err());
}

#[test]
fn test_protocol_version() {
    assert_eq!(PROTOCOL_VERSION, 10);
}

#[test]
fn test_order_request_builder() {
    let req = OrderRequest::buy("EURUSD", 0.5)
        .stop_loss(1.0850)
        .take_profit(1.0950)
        .comment("test_buy")
        .deviation(20)
        .expiration(1800000000)
        .magic(123456);

    assert_eq!(req.symbol, "EURUSD");
    assert_eq!(req.order_type, OrderType::Buy);
    assert_eq!(req.volume, 0.5);
    assert_eq!(req.stop_loss, 1.0850);
    assert_eq!(req.take_profit, 1.0950);
    assert_eq!(req.comment, "test_buy");
    assert_eq!(req.deviation, Some(20));
    assert_eq!(req.expiration, Some(1800000000));
    assert_eq!(req.magic, Some(123456));
}

#[test]
fn test_point_value_scaling() {
    // Forex: point == trade_tick_size == 0.00001
    let forex = make_symbol("EURUSD");
    assert!((forex.point_value(1.0) - 1.0).abs() < 1e-6);

    // Index / CFD: point is 0.01, but trade_tick_size is 0.25, trade_tick_value is 12.50
    let index = SymbolInfo {
        name: "US500".to_string(),
        point: 0.01,
        trade_tick_value: 12.50,
        trade_tick_size: 0.25,
        volume_step: 0.1,
        volume_min: 0.1,
        volume_max: 100.0,
        spread: 2,
        digits: 2,
        ..Default::default()
    };
    // 1 point (0.01) is 0.01 / 0.25 = 0.04 ticks. 0.04 * 12.50 = 0.50 per lot.
    assert!((index.point_value(1.0) - 0.50).abs() < 1e-6);
    assert!((index.point_value(2.0) - 1.00).abs() < 1e-6);
}

#[test]
fn test_price_rounding() {
    let sym = make_symbol("US500");
    let sym = SymbolInfo {
        point: 0.01,
        trade_tick_value: 12.50,
        trade_tick_size: 0.25,
        volume_step: 0.1,
        volume_min: 0.1,
        volume_max: 100.0,
        spread: 2,
        digits: 2,
        ..sym
    };
    assert_eq!(sym.round_price(5000.12), 5000.0);
    assert_eq!(sym.round_price(5000.13), 5000.25);
    assert_eq!(sym.round_price(5000.37), 5000.25);
    assert_eq!(sym.round_price(5000.38), 5000.50);
}

#[test]
fn test_order_request_builder_market_buy() {
    let req = OrderRequest::market_buy("EURUSD", Volume::lots(0.10))
        .stop_loss(Price(1.0800))
        .take_profit(Price(1.0900))
        .deviation(20)
        .comment("breakout")
        .client_order_id("eurusd-breakout-001")
        .build()
        .expect("valid order request");

    assert_eq!(req.symbol, "EURUSD");
    assert_eq!(req.order_type, OrderType::Buy);
    assert_eq!(req.volume, 0.10);
    assert_eq!(req.price, 0.0);
    assert_eq!(req.stop_loss, 1.0800);
    assert_eq!(req.take_profit, 1.0900);
    assert_eq!(req.comment, "breakout");
    assert_eq!(req.deviation, Some(20));
    assert_eq!(req.expiration, None);
    assert_eq!(req.magic, None);
    assert_eq!(req.client_order_id.as_deref(), Some("eurusd-breakout-001"));
}

#[test]
fn test_order_request_builder_market_sell() {
    let req = OrderRequest::market_sell("GBPUSD", Volume::lots(0.25))
        .stop_loss(Price(1.2700))
        .take_profit(Price(1.2600))
        .magic(EA_DEFAULT_MAGIC_TYPED)
        .build()
        .expect("valid order request");

    assert_eq!(req.symbol, "GBPUSD");
    assert_eq!(req.order_type, OrderType::Sell);
    assert_eq!(req.volume, 0.25);
    assert_eq!(req.stop_loss, 1.2700);
    assert_eq!(req.take_profit, 1.2600);
    assert_eq!(req.magic, Some(EA_DEFAULT_MAGIC));
}

#[test]
fn test_order_request_builder_pending() {
    let req = OrderRequestBuilder::pending(
        "EURUSD",
        OrderType::BuyLimit,
        Volume::lots(0.10),
        Price(1.0800),
    )
    .stop_loss(Price(1.0750))
    .take_profit(Price(1.0900))
    .expiration(1800000000)
    .build()
    .expect("valid pending order");

    assert_eq!(req.symbol, "EURUSD");
    assert_eq!(req.order_type, OrderType::BuyLimit);
    assert_eq!(req.volume, 0.10);
    assert_eq!(req.price, 1.0800);
    assert_eq!(req.stop_loss, 1.0750);
    assert_eq!(req.take_profit, 1.0900);
    assert_eq!(req.expiration, Some(1800000000));
}

#[test]
fn test_order_request_builder_validation_empty_symbol() {
    let err = OrderRequest::market_buy("", Volume::lots(0.10))
        .stop_loss(Price(1.0800))
        .build()
        .unwrap_err();
    assert!(err.to_string().contains("symbol cannot be empty"));
}

#[test]
fn test_order_request_builder_validation_zero_volume() {
    let err = OrderRequest::market_buy("EURUSD", Volume::lots(0.0))
        .stop_loss(Price(1.0800))
        .build()
        .unwrap_err();
    assert!(err.to_string().contains("volume"));
}

#[test]
fn test_order_request_builder_validation_nan_price() {
    let err = OrderRequest::market_buy("EURUSD", Volume::lots(0.10))
        .stop_loss(Price(f64::NAN))
        .build()
        .unwrap_err();
    assert!(err.to_string().contains("stop loss"));
}

#[test]
fn test_order_request_builder_defaults() {
    let req = OrderRequest::market_buy("EURUSD", Volume::lots(0.10))
        .build()
        .expect("valid order request");

    assert_eq!(req.price, 0.0);
    assert_eq!(req.stop_loss, 0.0);
    assert_eq!(req.take_profit, 0.0);
    assert_eq!(req.comment, "");
    assert_eq!(req.deviation, None);
    assert_eq!(req.expiration, None);
    assert_eq!(req.magic, None);
    assert_eq!(req.client_order_id, None);
}

#[test]
fn test_volume_lots_constructor() {
    let v = Volume::lots(0.50);
    assert_eq!(v.into_inner(), 0.50);
    assert_eq!(v, Volume(0.50));
}

#[test]
fn test_terminal_info_from_wire_payload_roundtrip_and_trailing_bytes() {
    let mut payload = Vec::new();
    payload.extend_from_slice(&[1, 0, 1, 1, 1, 0, 1, 0, 1, 1]);
    payload.extend_from_slice(&4620i32.to_le_bytes());
    payload.extend_from_slice(&250_000i32.to_le_bytes());
    payload.extend_from_slice(&65001i32.to_le_bytes());
    payload.extend_from_slice(&12_345i64.to_le_bytes());
    payload.extend_from_slice(&15.75f64.to_le_bytes());
    payload.extend_from_slice(&0.5f64.to_le_bytes());
    for s in [
        "MetaQuotes",
        "MetaTrader 5",
        "English",
        "C:\\MT5",
        "C:\\MT5\\Data",
        "C:\\MT5\\Common",
    ] {
        payload.extend_from_slice(&(s.len() as u32).to_le_bytes());
        payload.extend_from_slice(s.as_bytes());
    }
    payload.extend_from_slice(&(b"new_york_dst".len() as u32).to_le_bytes());
    payload.extend_from_slice(b"new_york_dst");
    payload.extend_from_slice(&(3 * 3600i32).to_le_bytes()); // server_utc_offset_seconds
    payload.extend_from_slice(&[1]); // convert_to_utc

    let info = TerminalInfo::from_wire_payload(&payload).expect("valid terminal_info payload");
    assert!(info.community_account);
    assert!(!info.community_connection);
    assert!(info.connected);
    assert!(info.dlls_allowed);
    assert!(info.trade_allowed);
    assert!(!info.tradeapi_disabled);
    assert!(info.email_enabled);
    assert!(!info.ftp_enabled);
    assert!(info.notifications_enabled);
    assert!(info.mqid);
    assert_eq!(info.build, 4620);
    assert_eq!(info.maxbars, 250_000);
    assert_eq!(info.codepage, 65001);
    assert_eq!(info.ping_last, 12_345);
    assert_eq!(info.community_balance, 15.75);
    assert_eq!(info.retransmission, 0.5);
    assert_eq!(info.company, "MetaQuotes");
    assert_eq!(info.name, "MetaTrader 5");
    assert_eq!(info.language, "English");
    assert_eq!(info.path, "C:\\MT5");
    assert_eq!(info.data_path, "C:\\MT5\\Data");
    assert_eq!(info.commondata_path, "C:\\MT5\\Common");
    assert_eq!(info.server_time_convention, "new_york_dst");
    assert_eq!(info.server_utc_offset_seconds, 3 * 3600);
    assert!(info.convert_to_utc);

    let mut with_trailing = payload.clone();
    with_trailing.push(0x99);
    let err = TerminalInfo::from_wire_payload(&with_trailing).unwrap_err();
    assert!(err.to_string().contains("trailing bytes"));
}

#[test]
fn test_version_info_from_wire_payload_roundtrip_and_trailing_bytes() {
    let mut payload = Vec::new();
    payload.extend_from_slice(&4620i32.to_le_bytes()); // build
    payload.extend_from_slice(&4620i32.to_le_bytes()); // mql_build
    let date = b"Dec 19 2026";
    payload.extend_from_slice(&(date.len() as u32).to_le_bytes());
    payload.extend_from_slice(date);

    let info = VersionInfo::from_wire_payload(&payload).expect("valid version payload");
    assert_eq!(info.build, 4620);
    assert_eq!(info.mql_build, 4620);
    assert_eq!(info.release_date, "Dec 19 2026");

    let mut with_trailing = payload.clone();
    with_trailing.push(0x99);
    let err = VersionInfo::from_wire_payload(&with_trailing).unwrap_err();
    assert!(err.to_string().contains("trailing bytes"));
}

#[test]
fn test_stop_limit_order_type_and_request_validation() {
    assert!(OrderType::BuyStopLimit.is_pending());
    assert!(OrderType::SellStopLimit.is_pending());
    assert_eq!(OrderType::BuyStopLimit.wire_code(), 6);
    assert_eq!(OrderType::from_wire_code(7), Some(OrderType::SellStopLimit));

    let mut req = OrderRequest::pending("EURUSD", OrderType::BuyStopLimit, 0.1, 1.0850);
    assert!(req.validate().is_err());
    req.stop_limit = 1.0840;
    assert!(req.validate().is_ok());

    let mut req = OrderRequest::buy("EURUSD", 0.1).type_time(OrderTypeTime::Specified);
    assert!(req.validate().is_err());
    req.expiration = Some(1_700_000_000_000);
    assert!(req.validate().is_ok());
}

#[test]
fn test_filling_and_time_wire_roundtrips() {
    for mode in [FillingMode::Fok, FillingMode::Ioc, FillingMode::Return] {
        assert_eq!(FillingMode::from_mt5(mode.to_mt5()), Some(mode));
        assert_eq!(FillingMode::from_wire_code(mode.wire_code()), Some(mode));
    }
    for mode in [
        OrderTypeTime::Gtc,
        OrderTypeTime::Day,
        OrderTypeTime::Specified,
        OrderTypeTime::SpecifiedDay,
    ] {
        assert_eq!(OrderTypeTime::from_mt5(mode.to_mt5()), Some(mode));
        assert_eq!(OrderTypeTime::from_wire_code(mode.wire_code()), Some(mode));
    }
}

#[test]
fn test_canonical_fingerprint_covers_material_fields() {
    let base = OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0800);
    let same = OrderRequest::buy("eurusd", 0.1).stop_loss(1.0800);
    assert_eq!(base.canonical_fingerprint(), same.canonical_fingerprint());
    assert_ne!(
        base.canonical_fingerprint(),
        base.clone().stop_loss(1.0790).canonical_fingerprint()
    );
    assert_ne!(
        base.canonical_fingerprint(),
        base.clone()
            .type_filling(FillingMode::Ioc)
            .canonical_fingerprint()
    );
    assert_ne!(
        base.canonical_fingerprint(),
        base.clone().stop_limit(1.0790).canonical_fingerprint()
    );
    assert_ne!(
        base.canonical_fingerprint(),
        base.clone()
            .type_time(OrderTypeTime::Day)
            .canonical_fingerprint()
    );
    assert_ne!(
        base.canonical_fingerprint(),
        base.clone().position(10).canonical_fingerprint()
    );
    assert_ne!(
        base.canonical_fingerprint(),
        base.clone().position_by(20).canonical_fingerprint()
    );
    assert_ne!(
        base.canonical_fingerprint(),
        base.clone()
            .trade_action(TradeAction::CloseBy)
            .canonical_fingerprint()
    );
}

#[test]
fn test_validate_with_symbol_checks_stop_limit_tick_alignment() {
    let info = make_symbol("EURUSD");

    let aligned =
        OrderRequest::pending("EURUSD", OrderType::BuyStopLimit, 0.1, 1.08500).stop_limit(1.08400);
    assert!(aligned.validate_with_symbol(&info).is_ok());

    let unaligned =
        OrderRequest::pending("EURUSD", OrderType::BuyStopLimit, 0.1, 1.08500).stop_limit(1.084003);
    let err = unaligned.validate_with_symbol(&info).unwrap_err();
    assert!(err.to_string().contains("Stop limit"));
}

#[test]
fn test_submit_policy_can_allow_missing_stop_loss() {
    let req = OrderRequest::buy("EURUSD", 0.1);
    assert!(req.validate_for_submit().is_err());
    assert!(req.validate_for_submit_with_policy(false).is_ok());
}
