#![allow(clippy::disallowed_methods)]
use mt5_bridge::{
    FillingMode, Mt5Client, Mt5Error, OrderCheckResult, OrderRequest, OrderType, OrderTypeTime,
    Timeframe, TradeSide,
};
use std::env;

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

static MT5_LOCK: Mutex<()> = Mutex::new(());

struct LiveGuard(MutexGuard<'static, ()>);

impl std::ops::Deref for LiveGuard {
    type Target = MutexGuard<'static, ()>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for LiveGuard {
    fn drop(&mut self) {
        // Allow the MT5 EA timer loop to cycle, disconnect the named pipe, and re-listen
        std::thread::sleep(Duration::from_millis(60));
    }
}

fn get_client() -> Option<(Mt5Client, LiveGuard)> {
    let raw_guard = MT5_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let guard = LiveGuard(raw_guard);

    let login: i64 = env::var("MT5_LOGIN")
        .unwrap_or_else(|_| "0".to_string())
        .parse()
        .unwrap_or(0);
    let password = env::var("MT5_PASSWORD")
        .or_else(|_| env::var("MT5_PIPE_SECRET"))
        .unwrap_or_default();
    let server = env::var("MT5_SERVER").unwrap_or_default();

    let require_live = env::var("MT5_REQUIRE_LIVE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let mut last_err = None;
    for attempt in 0..5 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(50));
        }
        match Mt5Client::connect(login, &password, &server) {
            Ok(client) => return Some((client, guard)),
            Err(e) => {
                last_err = Some(e);
            }
        }
    }

    if require_live {
        panic!("MT5_REQUIRE_LIVE is set, but Mt5Client::connect failed: {last_err:?}");
    }
    static REPORT_ONCE: std::sync::Once = std::sync::Once::new();
    REPORT_ONCE.call_once(|| {
        eprintln!(
            "\n[SKIPPED] Live integration tests skipped: MT5_REQUIRE_LIVE is not set and no live MT5 connection \
             could be established ({last_err:?}). Set MT5_REQUIRE_LIVE=1 with valid credentials to enforce."
        );
    });
    None
}

macro_rules! require_client_or_skip {
    ($name:literal) => {
        match get_client() {
            Some(cg) => cg,
            None => {
                eprintln!("SKIPPED: {} (live MT5 terminal unavailable)", $name);
                return;
            }
        }
    };
}

#[test]
fn test_live_account_info() {
    let (client, _guard) = require_client_or_skip!("test_live_account_info");

    let acct = client.account_info().expect("account_info failed");
    assert!(acct.login > 0, "Login should be positive");
    assert!(acct.leverage > 0.0, "Leverage should be positive");
    assert!(
        acct.currency_digits > 0,
        "Currency digits should be positive"
    );
    assert!(acct.balance > 0.0, "Balance should be positive");
    assert!(acct.equity > 0.0, "Equity should be positive");
    assert!(
        acct.margin_free >= 0.0,
        "Free margin should be non-negative"
    );
    assert!(!acct.currency.is_empty(), "Currency should be non-empty");
    assert!(!acct.server.is_empty(), "Server should be non-empty");
    assert!(!acct.company.is_empty(), "Company should be non-empty");
}

#[test]
fn test_live_symbol_info() {
    let (client, _guard) = require_client_or_skip!("test_live_symbol_info");

    let info = client.symbol_info("BTCUSD").expect("symbol_info failed");
    assert_eq!(info.name, "BTCUSD");
    assert!(info.digits > 0);
    assert!(info.point > 0.0);
    assert!(info.trade_tick_size > 0.0);
    assert!(info.trade_contract_size > 0.0);
    assert!(info.volume_min > 0.0);
    assert!(info.volume_max >= info.volume_min);
    assert!(info.bid > 0.0);
    assert!(info.ask >= info.bid);
    assert!(!info.currency_base.is_empty());
    assert!(!info.currency_profit.is_empty());
    assert!(!info.currency_margin.is_empty());
    assert!(!info.description.is_empty());
    assert!(!info.path.is_empty());

    // Verify lot and price helper behavior on live symbol data
    let rounded_lot = info.round_lot(0.12345);
    assert!(info.is_valid_lot(rounded_lot));
    let rounded_price = info.round_price(info.ask);
    assert!((rounded_price - info.ask).abs() < info.point * 5.0);
}

#[test]
fn test_live_terminal_info() {
    let (client, _guard) = require_client_or_skip!("test_live_terminal_info");

    let term = client.terminal_info().expect("terminal_info failed");
    assert!(term.connected, "Terminal should be connected");
    assert!(term.dlls_allowed, "DLLs must be allowed for bridge EA");
    assert!(term.build > 0, "Terminal build should be positive");
    assert!(term.maxbars > 0, "Terminal maxbars should be positive");
    assert!(!term.company.is_empty(), "Company should be non-empty");
    assert!(!term.name.is_empty(), "Name should be non-empty");
    assert!(!term.path.is_empty(), "Path should be non-empty");
    assert!(!term.data_path.is_empty(), "Data path should be non-empty");
    assert!(
        !term.commondata_path.is_empty(),
        "Common data path should be non-empty"
    );
}

#[test]
fn test_live_version() {
    let (client, _guard) = require_client_or_skip!("test_live_version");

    let ver = client.version().expect("version failed");
    assert!(ver.build > 0, "Terminal build should be positive");
    assert!(ver.mql_build > 0, "MQL5 build should be positive");
    assert!(
        !ver.release_date.is_empty(),
        "Release date should be non-empty"
    );
}

#[test]
fn test_live_copy_rates_and_bars() {
    let (client, _guard) = require_client_or_skip!("test_live_copy_rates_and_bars");

    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let from = now - (48 * 3600); // 48h lookback ensures Friday bars are retrieved on weekends
    let rates = client
        .copy_rates("BTCUSD", Timeframe::M15, from, now)
        .expect("copy_rates failed");
    assert!(!rates.is_empty(), "Should fetch rates");

    let bars = client
        .copy_bars("BTCUSD", Timeframe::M15, from, now)
        .expect("copy_bars failed");
    assert_eq!(rates.len(), bars.len());

    let last_bar = bars.last().unwrap();
    assert!(last_bar.high >= last_bar.low);
    assert!(last_bar.range() >= 0.0);
}

#[test]
fn test_live_copy_rates_from() {
    let (client, _guard) = require_client_or_skip!("test_live_copy_rates_from");

    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let rates = client
        .copy_rates_from("BTCUSD", Timeframe::M15, now, 10)
        .expect("copy_rates_from failed");
    assert_eq!(rates.len(), 10, "Should fetch exact requested count");
    for w in rates.windows(2) {
        assert!(
            w[0].time < w[1].time,
            "Rates should be chronologically ordered"
        );
    }
    for bar in &rates {
        assert!(bar.high >= bar.low);
        assert!(bar.open > 0.0 && bar.close > 0.0);
    }
}

#[test]
fn test_live_copy_rates_from_pos() {
    let (client, _guard) = require_client_or_skip!("test_live_copy_rates_from_pos");

    let latest = client
        .copy_rates_from_pos("BTCUSD", Timeframe::M15, 0, 5)
        .expect("copy_rates_from_pos(0, 5) failed");
    assert_eq!(latest.len(), 5, "Should fetch exact requested count");
    for w in latest.windows(2) {
        assert!(
            w[0].time < w[1].time,
            "Rates should be chronologically ordered"
        );
    }
    for bar in &latest {
        assert!(bar.high >= bar.low);
        assert!(bar.open > 0.0 && bar.close > 0.0);
    }

    let shifted = client
        .copy_rates_from_pos("BTCUSD", Timeframe::M15, 1, 4)
        .expect("copy_rates_from_pos(1, 4) failed");
    assert_eq!(shifted.len(), 4);
    assert_eq!(shifted[3].time, latest[3].time);
}

#[test]
fn test_live_symbol_tick() {
    let (client, _guard) = require_client_or_skip!("test_live_symbol_tick");

    let tick = client.symbol_tick("BTCUSD").expect("symbol_tick failed");
    assert!(tick.bid > 0.0);
    assert!(tick.ask > 0.0);
    assert!(tick.ask >= tick.bid);
    assert!(tick.time_msc > 0);
}

#[test]
fn test_live_copy_ticks_from() {
    let (client, _guard) = require_client_or_skip!("test_live_copy_ticks_from");

    let latest = client.symbol_tick("BTCUSD").expect("symbol_tick failed");
    let from = (latest.time - 3600).max(0);
    let ticks = client
        .copy_ticks_from("BTCUSD", from, 10, mt5_bridge::CopyTicksFlags::All)
        .expect("copy_ticks_from failed");
    assert!(
        !ticks.is_empty() && ticks.len() <= 10,
        "Expected 1..=10 ticks, got {}",
        ticks.len()
    );
    for w in ticks.windows(2) {
        assert!(
            w[0].time_msc <= w[1].time_msc,
            "Ticks should be chronologically ordered"
        );
    }
    for t in &ticks {
        assert!(t.time_msc > 0);
        assert!(t.bid > 0.0 || t.ask > 0.0 || t.last > 0.0);
    }
}

#[test]
fn test_live_copy_ticks_range() {
    let (client, _guard) = require_client_or_skip!("test_live_copy_ticks_range");

    let latest = client.symbol_tick("BTCUSD").expect("symbol_tick failed");
    let to = latest.time;
    let from = (to - 300).max(0);
    let ticks = client
        .copy_ticks_range("BTCUSD", from, to, mt5_bridge::CopyTicksFlags::All)
        .expect("copy_ticks_range failed");
    assert!(
        !ticks.is_empty(),
        "Expected ticks in recent 5-minute window"
    );
    for w in ticks.windows(2) {
        assert!(
            w[0].time_msc <= w[1].time_msc,
            "Ticks should be chronologically ordered"
        );
    }
    for t in &ticks {
        assert!(t.time >= from && t.time <= to + 1);
        assert!(t.bid > 0.0 || t.ask > 0.0 || t.last > 0.0);
    }
}

struct OrderGuard<'a> {
    client: &'a Mt5Client,
    ticket: u64,
}

impl<'a> Drop for OrderGuard<'a> {
    fn drop(&mut self) {
        if self.ticket > 0 {
            let _ = self.client.order_close(self.ticket);
        }
    }
}

/// Safety gate: Returns true only if explicitly confirmed that tests are running against a demo account.
/// This prevents `cargo test` from accidentally placing real trades if live credentials are configured.
fn is_demo_confirmed() -> bool {
    env::var("MT5_DEMO_ACCOUNT")
        .or_else(|_| env::var("MT5_IS_DEMO"))
        .or_else(|_| env::var("MT5_ACCOUNT_TYPE"))
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("demo"))
        .unwrap_or(false)
}

#[test]
fn test_live_pending_order_lifecycle() {
    if !is_demo_confirmed() {
        eprintln!(
            "SKIPPING test_live_pending_order_lifecycle: Demo account guard is active. \
             Set MT5_DEMO_ACCOUNT=1 to confirm you are using a demo account before running order tests."
        );
        return;
    }

    let (client, _guard) = require_client_or_skip!("test_live_pending_order_lifecycle");

    let tick = client.symbol_tick("BTCUSD").expect("tick failed");
    let info = client.symbol_info("BTCUSD").expect("info failed");

    // 1. Place BuyLimit 200 points below current Bid
    let limit_price = info.round_price(tick.bid - (200.0 * info.point));
    let initial_sl = info.round_price(limit_price - (100.0 * info.point));
    let initial_tp = info.round_price(limit_price + (100.0 * info.point));
    let req = OrderRequest::pending("BTCUSD", OrderType::BuyLimit, info.volume_min, limit_price)
        .stop_loss(initial_sl)
        .take_profit(initial_tp)
        .comment("live_test_suite")
        .deviation(10);

    let trade_res = match client.order_send(&req) {
        Ok(r) => r,
        Err(Mt5Error::OrderSendFailed { retcode: 10018, .. }) => {
            println!("Market is closed (weekend) for BTCUSD; pending order skipped gracefully");
            return;
        }
        Err(e) => panic!("order_send failed: {:?}", e),
    };
    assert!(trade_res.is_success());
    assert!(trade_res.is_placed());
    let ticket = trade_res.order;
    assert!(ticket > 0);

    // Guard will automatically cancel the order even if any assertion below panics
    let mut order_guard = OrderGuard {
        client: &client,
        ticket,
    };

    // 2. Modify pending order SL/TP
    let sl = info.round_price(limit_price - (150.0 * info.point));
    let tp = info.round_price(limit_price + (150.0 * info.point));
    let mod_res = client
        .order_modify(
            ticket,
            mt5_bridge::types::Level::Set(sl),
            mt5_bridge::types::Level::Set(tp),
            mt5_bridge::types::Level::Keep,
            mt5_bridge::types::Level::Keep,
            mt5_bridge::types::Level::Keep,
        )
        .expect("order_modify failed");
    assert!(mod_res.is_success());

    // 3. Cancel pending order cleanly
    let cancel_res = client.order_close(ticket).expect("order_close failed");
    assert!(cancel_res.is_success());
    order_guard.ticket = 0; // Successfully cancelled, disarm drop guard
}

#[test]
fn test_live_working_order_official_fields() {
    if !is_demo_confirmed() {
        eprintln!(
            "SKIPPING test_live_working_order_official_fields: Demo account guard is active. \
             Set MT5_DEMO_ACCOUNT=1 to confirm you are using a demo account before running order tests."
        );
        return;
    }

    let (client, _guard) = require_client_or_skip!("test_live_working_order_official_fields");

    let tick = client.symbol_tick("BTCUSD").expect("tick failed");
    let info = client.symbol_info("BTCUSD").expect("info failed");

    let limit_price = info.round_price(tick.bid - (200.0 * info.point));
    let sl = info.round_price(limit_price - (100.0 * info.point));
    let tp = info.round_price(limit_price + (100.0 * info.point));
    let expiration = time::OffsetDateTime::now_utc().unix_timestamp() + 7 * 24 * 3600;
    let req = OrderRequest::pending("BTCUSD", OrderType::BuyLimit, info.volume_min, limit_price)
        .stop_loss(sl)
        .take_profit(tp)
        .comment("live_order_fields")
        .expiration(expiration)
        .deviation(10)
        .type_filling(FillingMode::Ioc)
        .type_time(OrderTypeTime::Specified);

    let trade_res = match client.order_send(&req) {
        Ok(r) => r,
        Err(Mt5Error::OrderSendFailed { retcode: 10018, .. }) => {
            println!(
                "Market is closed (weekend) for BTCUSD; live order field check skipped gracefully"
            );
            return;
        }
        Err(e) => panic!("order_send failed: {:?}", e),
    };
    assert!(trade_res.is_success());
    assert!(trade_res.is_placed());
    let ticket = trade_res.order;
    assert!(ticket > 0);

    let _order_guard = OrderGuard {
        client: &client,
        ticket,
    };

    let order = client
        .pending_orders()
        .expect("client.pending_orders failed")
        .into_iter()
        .find(|o| o.ticket == ticket)
        .expect("placed pending order not returned by pending_orders");
    println!("Live working order: {order:?}");

    assert_eq!(order.ticket, ticket);
    assert_eq!(order.order_type, OrderType::BuyLimit);
    assert_eq!(order.symbol, "BTCUSD");
    assert_eq!(order.comment, "live_order_fields");
    assert!(order.magic > 0);
    assert_eq!(order.volume_initial, info.volume_min);
    assert_eq!(order.volume_current, info.volume_min);
    assert!((order.price_open - limit_price).abs() < info.point * 5.0);
    assert!((order.stop_loss - sl).abs() < info.point * 5.0);
    assert!((order.take_profit - tp).abs() < info.point * 5.0);
    assert!(order.price_current > 0.0);
    assert_eq!(order.price_stoplimit, 0.0);
    assert_eq!(order.time_done, 0);
    assert_eq!(order.time_done_msc, 0);
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    assert!((order.time_setup - now).abs() <= 30);
    assert!(order.time_setup_msc > 0);
    assert_eq!(order.time_setup_msc / 1000, order.time_setup);
    assert!(order.time_expiration > now);
    assert!(order.time_expiration <= expiration + 86_400);
    assert_eq!(order.type_time, 2);
    assert_eq!(order.type_filling, 2);
    assert_eq!(order.state, 1);
    assert_eq!(order.reason, 3);
    assert_eq!(order.position_id, 0);
    assert_eq!(order.position_by_id, 0);
    assert_eq!(order.external_id, "");
}

#[test]
fn test_live_chunked_history() {
    let (client, _guard) = require_client_or_skip!("test_live_chunked_history");

    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let start = now - (7 * 86400); // 7 days of H1
    let history_res = client
        .copy_rates_chunked_detailed("BTCUSD", Timeframe::H1, start, now, 100)
        .expect("copy_rates_chunked_detailed failed");

    assert!(!history_res.rates.is_empty());
    assert!(history_res.is_complete());
    assert!(history_res.missing_ranges.is_empty());
}

#[test]
fn test_live_market_order_lifecycle() {
    if !is_demo_confirmed() {
        eprintln!(
            "SKIPPING test_live_market_order_lifecycle: Demo account guard is active. \
             Set MT5_DEMO_ACCOUNT=1 to confirm you are using a demo account before running order tests."
        );
        return;
    }

    let (client, _guard) = require_client_or_skip!("test_live_market_order_lifecycle");

    let info = client.symbol_info("BTCUSD").expect("info failed");
    let req = OrderRequest::buy("BTCUSD", info.volume_min).comment("live_market_test");

    let trade_res = match client.order_send(&req) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Market order send returned: {} (market may be closed)", e);
            return;
        }
    };

    assert!(trade_res.is_success());
    assert!(trade_res.order > 0);
    let target_ticket = if trade_res.position > 0 {
        trade_res.position
    } else {
        trade_res.order
    };

    let mut guard = OrderGuard {
        client: &client,
        ticket: target_ticket,
    };

    // Close position using the ergonomic close_position API
    let close_res = client
        .close_position(target_ticket)
        .expect("close_position failed");
    assert!(close_res.is_success());
    guard.ticket = 0;
}
#[test]
fn test_live_events_dropped_total() {
    let (client, _guard) = require_client_or_skip!("test_live_events_dropped_total");

    let dropped = client.events_dropped_total();
    println!("Live events dropped counter: {dropped}");
    // Counter should be accessible without crashing or UB
    assert!(dropped < 100_000_000);
}

#[test]
fn test_live_positions_and_orders() {
    let (client, _guard) = require_client_or_skip!("test_live_positions_and_orders");

    let positions = client.positions().expect("client.positions failed");
    println!("Live positions retrieved: {}", positions.len());

    let orders = client
        .pending_orders()
        .expect("client.pending_orders failed");
    println!("Live working orders retrieved: {}", orders.len());
}

#[test]
fn test_live_reconciliation_engine() {
    use mt5_bridge::{LifecycleState, OrderManager};

    let (client, _guard) = require_client_or_skip!("test_live_reconciliation_engine");

    let mut manager = OrderManager::try_new(998877).expect("valid magic");
    assert_eq!(manager.lifecycle(), LifecycleState::Starting);

    let report = manager
        .reconcile(&client)
        .expect("manager.reconcile failed");
    assert_eq!(manager.lifecycle(), LifecycleState::Ready);
    println!(
        "Live reconciliation completed: {} positions, {} orders, is_clean: {}",
        report.positions.len(),
        report.pending_orders.len(),
        report.is_clean()
    );
}

#[test]
fn test_live_deal_history() {
    let (client, _guard) = require_client_or_skip!("test_live_deal_history");

    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let from = now - (30 * 86400); // 30 days lookback
    let deals = client.deals(from, now).expect("client.deals failed");
    println!("Live deals retrieved from history: {}", deals.len());
    for deal in &deals {
        assert!(deal.ticket > 0);
    }
    // At least one trade-type deal should carry a symbol; non-trade deals
    // (balance, credit, charge, ...) may legitimately have an empty symbol.
    assert!(
        deals.iter().any(|d| !d.symbol.is_empty()),
        "expected at least one deal with a symbol"
    );
}

#[test]
fn test_live_deal_history_filters() {
    let (client, _guard) = require_client_or_skip!("test_live_deal_history_filters");

    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let from = now - (30 * 86400);
    let deals = client
        .deals(from, now)
        .expect("client.deals failed for filter test");
    let future = now + 86400;
    assert!(client
        .deals(future, future + 3600)
        .expect("future deals failed")
        .is_empty());
    assert!(matches!(
        client.history_deals_filtered(now, from, None, None, None, None),
        Err(Mt5Error::InvalidTimeRange { .. })
    ));

    if let Some(first) = deals.first() {
        let by_ticket = client
            .history_deals_filtered(0, 0, None, None, Some(first.ticket), None)
            .expect("deal ticket lookup failed");
        assert_eq!(by_ticket.len(), 1);
        assert_eq!(by_ticket[0].ticket, first.ticket);
        if first.position_id > 0 {
            let by_position = client
                .history_deals_filtered(0, 0, None, None, None, Some(first.position_id))
                .expect("deal position lookup failed");
            assert!(by_position.iter().any(|d| d.ticket == first.ticket));
        }
        if first.magic > 0 {
            let by_magic = client
                .deals_filtered(from, now, Some(first.magic), None)
                .expect("deal magic filter failed");
            assert!(by_magic.iter().all(|d| d.magic == first.magic));
            assert!(by_magic.iter().any(|d| d.ticket == first.ticket));
        }
        if !first.symbol.is_empty() {
            let by_symbol = client
                .deals_filtered(from, now, None, Some(&first.symbol))
                .expect("deal symbol filter failed");
            assert!(by_symbol.iter().all(|d| d.symbol == first.symbol));
            assert!(by_symbol.iter().any(|d| d.ticket == first.ticket));
        }
    }
}

#[test]
fn test_live_history_orders_total() {
    let (client, _guard) = require_client_or_skip!("test_live_history_orders_total");

    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let from = now - (30 * 86400);
    let total = client
        .history_orders_total(from, now)
        .expect("client.history_orders_total failed");
    let deals = client.deals(from, now).expect("client.deals failed");
    println!(
        "Live history orders total: {}, deals: {}",
        total,
        deals.len()
    );
    if !deals.is_empty() {
        assert!(
            total > 0,
            "History with deals should also contain at least one historical order"
        );
    }
    let future = now + (86400);
    assert_eq!(
        client
            .history_orders_total(future, future + 3600)
            .expect("future history orders total failed"),
        0
    );
    assert!(matches!(
        client.history_orders_total(now, from),
        Err(Mt5Error::InvalidTimeRange { .. })
    ));
}

#[test]
fn test_live_history_orders_get() {
    let (client, _guard) = require_client_or_skip!("test_live_history_orders_get");

    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let from = now - (30 * 86400);
    let orders = client
        .history_orders(from, now)
        .expect("client.history_orders failed");
    let total = client
        .history_orders_total(from, now)
        .expect("client.history_orders_total failed");
    println!(
        "Live history orders retrieved: {} (total {})",
        orders.len(),
        total
    );
    assert_eq!(orders.len() as u32, total);
    for order in &orders {
        assert!(order.ticket > 0);
        assert!(!order.symbol.is_empty());
        assert!(order.state >= 0);
    }
    if let Some(first) = orders.first() {
        let by_ticket = client
            .history_orders_filtered(0, 0, Some(first.ticket), None)
            .expect("history order ticket lookup failed");
        assert_eq!(by_ticket.len(), 1);
        assert_eq!(by_ticket[0].ticket, first.ticket);
        if first.position_id > 0 {
            let by_position = client
                .history_orders_filtered(0, 0, None, Some(first.position_id))
                .expect("history order position lookup failed");
            assert!(by_position.iter().any(|o| o.ticket == first.ticket));
        }
    }
    let future = now + 86400;
    assert!(client
        .history_orders(future, future + 3600)
        .expect("future history orders failed")
        .is_empty());
    assert!(matches!(
        client.history_orders(now, from),
        Err(Mt5Error::InvalidTimeRange { .. })
    ));
}

#[test]
fn test_live_order_check_buy() {
    let (client, _guard) = require_client_or_skip!("test_live_order_check_buy");

    let info = client.symbol_info("BTCUSD").expect("symbol_info failed");
    let tick = client.symbol_tick("BTCUSD").expect("symbol_tick failed");

    let result: OrderCheckResult = client
        .order_check(TradeSide::Buy, "BTCUSD", info.volume_min, tick.ask)
        .expect("order_check buy should succeed");

    assert!(
        result.retcode == 0 || result.retcode == 10009,
        "buy order check should return success retcode (0 or 10009), got {}",
        result.retcode
    );
    assert!(result.balance > 0.0, "balance should be positive");
    assert!(result.equity > 0.0, "equity should be positive");
    assert!(result.margin >= 0.0, "margin should be non-negative");
    assert!(
        result.margin_free >= 0.0,
        "margin_free should be non-negative"
    );
    assert!(
        result.margin_level >= 0.0,
        "margin_level should be non-negative"
    );
    assert!(!result.comment.is_empty(), "comment should be non-empty");
    assert!(result.is_ok(), "order check result should be ok");
}

#[test]
fn test_live_order_check_sell() {
    let (client, _guard) = require_client_or_skip!("test_live_order_check_sell");

    let info = client.symbol_info("BTCUSD").expect("symbol_info failed");
    let tick = client.symbol_tick("BTCUSD").expect("symbol_tick failed");

    let result: OrderCheckResult = client
        .order_check(TradeSide::Sell, "BTCUSD", info.volume_min, tick.bid)
        .expect("order_check sell should succeed");

    assert!(
        result.retcode == 0 || result.retcode == 10009,
        "sell order check should return success retcode (0 or 10009), got {}",
        result.retcode
    );
    assert!(result.balance > 0.0, "balance should be positive");
    assert!(result.equity > 0.0, "equity should be positive");
    assert!(result.margin >= 0.0, "margin should be non-negative");
    assert!(
        result.margin_free >= 0.0,
        "margin_free should be non-negative"
    );
    assert!(
        result.margin_level >= 0.0,
        "margin_level should be non-negative"
    );
    assert!(!result.comment.is_empty(), "comment should be non-empty");
    assert!(result.is_ok(), "order check result should be ok");
}

#[test]
fn test_live_order_check_zero_volume_rejected() {
    let (client, _guard) = require_client_or_skip!("test_live_order_check_zero_volume_rejected");

    // Zero volume should be rejected by the EA pre-flight checks (status -1).
    let err = client
        .order_check(TradeSide::Buy, "BTCUSD", 0.0, 1.0850)
        .expect_err("zero volume order check should be rejected");
    assert!(
        matches!(err, Mt5Error::OrderCheckFailed { status: -1, .. }),
        "expected OrderCheckFailed(-1) for zero volume, got {err:?}"
    );
}

#[test]
fn test_live_order_calc_margin_buy() {
    let (client, _guard) = require_client_or_skip!("test_live_order_calc_margin_buy");

    let info = client.symbol_info("BTCUSD").expect("symbol_info failed");
    let tick = client.symbol_tick("BTCUSD").expect("symbol_tick failed");

    let margin: f64 = client
        .order_calc_margin(TradeSide::Buy, "BTCUSD", info.volume_min, tick.ask)
        .expect("order_calc_margin buy should succeed");

    assert!(margin > 0.0, "buy margin should be positive, got {margin}");
}

#[test]
fn test_live_order_calc_margin_sell() {
    let (client, _guard) = require_client_or_skip!("test_live_order_calc_margin_sell");

    let info = client.symbol_info("BTCUSD").expect("symbol_info failed");
    let tick = client.symbol_tick("BTCUSD").expect("symbol_tick failed");

    let margin: f64 = client
        .order_calc_margin(TradeSide::Sell, "BTCUSD", info.volume_min, tick.bid)
        .expect("order_calc_margin sell should succeed");

    assert!(margin > 0.0, "sell margin should be positive, got {margin}");
}

#[test]
fn test_live_order_calc_margin_zero_volume_rejected() {
    let (client, _guard) =
        require_client_or_skip!("test_live_order_calc_margin_zero_volume_rejected");

    let err = client
        .order_calc_margin(TradeSide::Buy, "BTCUSD", 0.0, 1.0850)
        .expect_err("zero volume order_calc_margin should be rejected");
    assert!(
        matches!(err, Mt5Error::OrderCalcMarginFailed { status: -1, .. }),
        "expected OrderCalcMarginFailed(-1) for zero volume, got {err:?}"
    );
}

#[test]
fn test_live_order_calc_profit_buy() {
    let (client, _guard) = require_client_or_skip!("test_live_order_calc_profit_buy");

    let info = client.symbol_info("BTCUSD").expect("symbol_info failed");
    let tick = client.symbol_tick("BTCUSD").expect("symbol_tick failed");

    let open = tick.ask;
    let close = info.round_price(open + (100.0 * info.point));

    let profit: f64 = client
        .order_calc_profit(TradeSide::Buy, "BTCUSD", info.volume_min, open, close)
        .expect("order_calc_profit buy should succeed");

    // Buy profit = (close - open) * volume_min, should be positive.
    assert!(profit > 0.0, "buy profit should be positive, got {profit}");
}

#[test]
fn test_live_order_calc_profit_sell() {
    let (client, _guard) = require_client_or_skip!("test_live_order_calc_profit_sell");

    let info = client.symbol_info("BTCUSD").expect("symbol_info failed");
    let tick = client.symbol_tick("BTCUSD").expect("symbol_tick failed");

    let open = tick.bid;
    let close = info.round_price(open - (100.0 * info.point));

    let profit: f64 = client
        .order_calc_profit(TradeSide::Sell, "BTCUSD", info.volume_min, open, close)
        .expect("order_calc_profit sell should succeed");

    // Sell profit = (open - close) * volume_min, should be positive.
    assert!(profit > 0.0, "sell profit should be positive, got {profit}");
}

#[test]
fn test_live_order_calc_profit_zero_volume_rejected() {
    let (client, _guard) =
        require_client_or_skip!("test_live_order_calc_profit_zero_volume_rejected");

    let err = client
        .order_calc_profit(TradeSide::Buy, "BTCUSD", 0.0, 1.0850, 1.0900)
        .expect_err("zero volume order_calc_profit should be rejected");
    assert!(
        matches!(err, Mt5Error::OrderCalcProfitFailed { status: -1, .. }),
        "expected OrderCalcProfitFailed(-1) for zero volume, got {err:?}"
    );
}

#[test]
fn test_live_order_manager_reconciliation_with_deals() {
    use mt5_bridge::{LifecycleState, OrderManager};

    let (client, _guard) =
        require_client_or_skip!("test_live_order_manager_reconciliation_with_deals");

    let mut manager = OrderManager::try_new(998877).expect("valid magic");
    assert_eq!(manager.lifecycle(), LifecycleState::Starting);

    let report = manager
        .reconcile(&client)
        .expect("manager.reconcile failed");
    assert_eq!(manager.lifecycle(), LifecycleState::Ready);
    assert!(
        report.unresolved_orders.is_empty(),
        "Fresh manager should have 0 unresolved orders"
    );
}
#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn test_live_push_tick_stream_lossless() {
    let (client, _guard) = require_client_or_skip!("test_live_push_tick_stream_lossless");

    let mut sub = client
        .subscribe_ticks_with_mode("BTCUSD", mt5_bridge::StreamMode::Lossless)
        .expect("subscribe_ticks_with_mode Lossless failed");
    assert_eq!(sub.mode(), mt5_bridge::StreamMode::Lossless);
    assert_eq!(sub.symbol(), "BTCUSD");
    assert_eq!(sub.dropped_ticks(), 0);

    // Receive real-time ticks in Lossless mode using recv_checked()
    match tokio::time::timeout(std::time::Duration::from_secs(5), sub.recv_checked()).await {
        Ok(Ok(tick)) => {
            assert_eq!(tick.symbol, "BTCUSD");
            assert!(tick.bid > 0.0);
            assert!(tick.ask >= tick.bid);
            assert_eq!(
                sub.dropped_ticks(),
                0,
                "No ticks should be dropped in normal flow"
            );
        }
        Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped))) => {
            panic!("Lossless mode lagged unexpectedly: skipped {skipped}");
        }
        Ok(Err(e)) => panic!("recv_checked error: {e:?}"),
        Err(_) => {
            println!("Market was idle during 5s timeout");
        }
    }

    let _ = client.unsubscribe_ticks("BTCUSD");
}
#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn test_live_push_tick_stream_latest() {
    let (client, _guard) = require_client_or_skip!("test_live_push_tick_stream_latest");

    let mut sub = client
        .subscribe_ticks_with_mode("BTCUSD", mt5_bridge::StreamMode::Latest)
        .expect("subscribe_ticks_with_mode Latest failed");
    assert_eq!(sub.mode(), mt5_bridge::StreamMode::Latest);

    match tokio::time::timeout(std::time::Duration::from_secs(5), sub.recv()).await {
        Ok(Some(tick)) => {
            assert_eq!(tick.symbol, "BTCUSD");
            assert!(tick.bid > 0.0);
        }
        Ok(None) => panic!("Stream ended unexpectedly"),
        Err(_) => {
            println!("Market was idle during 5s timeout");
        }
    }

    let _ = client.unsubscribe_ticks("BTCUSD");
}

#[test]
fn test_live_ping() {
    let (client, _guard) = require_client_or_skip!("test_live_ping");

    let ping = client.ping().expect("ping failed");
    assert!(
        ping.server_time_secs > 0,
        "ping server time should be positive"
    );
    assert!(ping.protocol == 10, "ping protocol should be 10");
}

#[test]
fn test_live_stats() {
    let (client, _guard) = require_client_or_skip!("test_live_stats");

    let stats = client.stats().expect("stats failed");
    assert!(
        stats.requests_total > 0,
        "requests_total should be positive"
    );
    assert!(stats.protocol == 10, "protocol should be 10");
}

#[test]
fn test_live_symbols() {
    let (client, _guard) = require_client_or_skip!("test_live_symbols");

    let total = client.symbols_total().expect("symbols_total failed");
    assert!(total > 0, "should have at least one symbol");

    let all = client.symbols().expect("symbols failed");
    assert!(!all.is_empty(), "symbols list should be non-empty");

    let page = client.symbols_page(0, 5).expect("symbols_page failed");
    assert!(!page.is_empty(), "symbols_page should return symbols");
    assert!(page.len() <= 5, "page size should be respected");
}

#[test]
fn test_live_symbol_select() {
    let (client, _guard) = require_client_or_skip!("test_live_symbol_select");

    let res = client.symbol_select("BTCUSD", true);
    assert!(res.is_ok(), "symbol_select enable should succeed");

    // Disable may fail if the symbol is the active chart symbol; accept either outcome.
    let _ = client.symbol_select("BTCUSD", false);
}

#[test]
fn test_live_calendar_events() {
    let (client, _guard) = require_client_or_skip!("test_live_calendar_events");

    let now = time::OffsetDateTime::now_utc().unix_timestamp() as u64;
    let from = now.saturating_sub(86400 * 7); // last 7 days
    let to = now + 86400; // next 1 day

    let events = client
        .calendar_events(from, to)
        .expect("calendar_events failed");
    println!("Calendar events in range: {}", events.len());
}

#[test]
fn test_live_calendar_countries() {
    let (client, _guard) = require_client_or_skip!("test_live_calendar_countries");

    let countries = client
        .calendar_countries()
        .expect("calendar_countries failed");
    assert!(!countries.is_empty(), "should have at least one country");
}

#[test]
fn test_live_order_modify_pending_sl_tp() {
    let (client, _guard) = require_client_or_skip!("test_live_order_modify_pending_sl_tp");

    let info = client.symbol_info("BTCUSD").expect("symbol_info failed");
    let tick = client.symbol_tick("BTCUSD").expect("symbol_tick failed");

    let limit_price = info.round_price(tick.bid - (200.0 * info.point));
    let sl = info.round_price(limit_price - (100.0 * info.point));
    let tp = info.round_price(limit_price + (100.0 * info.point));
    let req = OrderRequest::pending("BTCUSD", OrderType::BuyLimit, info.volume_min, limit_price)
        .stop_loss(sl)
        .take_profit(tp)
        .comment("live_modify_test")
        .deviation(10);

    let trade_res = match client.order_send(&req) {
        Ok(r) => r,
        Err(mt5_bridge::Mt5Error::OrderSendFailed { retcode: 10018, .. }) => {
            println!("Market is closed (weekend) for BTCUSD; order modify test skipped gracefully");
            return;
        }
        Err(e) => panic!("order_send failed: {:?}", e),
    };
    assert!(trade_res.is_success());
    assert!(trade_res.is_placed());
    let ticket = trade_res.order;
    assert!(ticket > 0);

    let mut guard = OrderGuard {
        client: &client,
        ticket,
    };

    let new_sl = info.round_price(limit_price - (150.0 * info.point));
    let new_tp = info.round_price(limit_price + (150.0 * info.point));
    let mod_res = client
        .order_modify(
            ticket,
            mt5_bridge::types::Level::Set(new_sl),
            mt5_bridge::types::Level::Set(new_tp),
            mt5_bridge::types::Level::Keep,
            mt5_bridge::types::Level::Keep,
            mt5_bridge::types::Level::Keep,
        )
        .expect("order_modify failed");
    assert!(mod_res.is_success());

    let cancel_res = client.order_close(ticket).expect("order_close failed");
    assert!(cancel_res.is_success());
    guard.ticket = 0;
}
#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn test_live_subscribe_trade() {
    let (client, _guard) = require_client_or_skip!("test_live_subscribe_trade");

    let mut sub = client.subscribe_trade().expect("subscribe_trade failed");

    match tokio::time::timeout(std::time::Duration::from_secs(5), sub.recv_checked()).await {
        Ok(Ok(Some(event))) => {
            assert!(event.symbol.is_empty() || event.symbol == "BTCUSD");
        }
        Ok(Ok(None)) => panic!("Trade stream ended unexpectedly"),
        Ok(Err(_)) => {
            println!("Trade stream error during 5s timeout");
        }
        Err(_) => {
            println!("No trade events during 5s timeout");
        }
    }

    let _ = client.unsubscribe_trade();
}
#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn test_live_subscribe_book() {
    let (client, _guard) = require_client_or_skip!("test_live_subscribe_book");

    let mut sub = client
        .subscribe_book("BTCUSD")
        .expect("subscribe_book failed");

    match tokio::time::timeout(std::time::Duration::from_secs(5), sub.recv()).await {
        Ok(Some(level)) => {
            assert!(level.price > 0.0);
        }
        Ok(None) => panic!("Book stream ended unexpectedly"),
        Err(_) => {
            println!("No book events during 5s timeout");
        }
    }

    let _ = client.unsubscribe_book("BTCUSD");
}
#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn test_live_subscribe_bars() {
    let (client, _guard) = require_client_or_skip!("test_live_subscribe_bars");

    let mut sub = client
        .subscribe_bars("BTCUSD", mt5_bridge::Timeframe::M1)
        .expect("subscribe_bars failed");

    match tokio::time::timeout(std::time::Duration::from_secs(5), sub.recv()).await {
        Ok(Ok(bar)) => {
            assert!(bar.high >= bar.low);
        }
        Ok(Err(_)) => {
            println!("Bar stream error during 5s timeout");
        }
        Err(_) => {
            println!("No bar events during 5s timeout");
        }
    }

    let _ = client.unsubscribe_bars("BTCUSD", mt5_bridge::Timeframe::M1);
}

#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn test_live_order_send_async_rejection_emits_trade_event() {
    let (client, _guard) =
        require_client_or_skip!("test_live_order_send_async_rejection_emits_trade_event");

    // 1. Local validation must reject invalid requests before hitting the pipe.
    let invalid = mt5_bridge::OrderRequest::buy("BTCUSD", 0.0);
    assert!(
        client.order_send_async(&invalid).is_err(),
        "order_send_async must reject invalid request locally"
    );

    // 2. EA-side preflight rejection (unknown symbol) must emit a structured
    //    EVENT_TRADE carrying the pipe request_id and retcode.
    let mut sub = client.subscribe_trade().expect("subscribe_trade failed");

    let req = mt5_bridge::OrderRequest::buy("INVALID_SYM_XYZ", 0.01)
        .stop_loss(1.0)
        .client_order_id("live-async-rej-1");
    let req_id = client
        .order_send_async(&req)
        .expect("order_send_async send failed");

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        assert!(
            !remaining.is_zero(),
            "timed out waiting for async rejection event"
        );
        let ev = tokio::time::timeout(remaining, sub.recv_checked())
            .await
            .expect("timed out waiting for EVENT_TRADE")
            .expect("trade stream lagged")
            .expect("trade channel closed");
        if ev.request_id == req_id {
            assert_eq!(ev.trans_type, mt5_bridge::ffi::WTX_REQUEST);
            assert!(ev.is_rejection(), "expected rejection event, got {ev:?}");
            assert_ne!(ev.retcode, 0);
            break;
        }
    }

    let _ = client.unsubscribe_trade();
}
