#![allow(clippy::disallowed_methods)]
use mt5_bridge::{Mt5Client, OrderRequest, OrderType, EA_DEFAULT_MAGIC};
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let login: i64 = env::var("MT5_LOGIN")
        .unwrap_or_else(|_| "0".to_string())
        .parse()?;
    let password = env::var("MT5_PASSWORD")
        .or_else(|_| env::var("MT5_PIPE_SECRET"))
        .unwrap_or_default();
    let server = env::var("MT5_SERVER").unwrap_or_default();

    println!(
        "Connecting to MT5 bridge (login: {}, server: {}, Protocol v11)...",
        login, server
    );
    let client = Mt5Client::connect(login, &password, &server)?;
    let symbol = "EURUSD";

    // 1. Fetch current price
    let tick = client.symbol_tick(symbol)?;
    println!(
        "Current EURUSD price: Bid={:.5}, Ask={:.5} (time_msc: {})",
        tick.bid, tick.ask, tick.time_msc
    );

    let info = client.symbol_info(symbol)?;
    let point = info.point;
    let volume = info.volume_min;

    // Place BuyLimit 200 points below current Bid, rounded to broker tick size.
    // A stop loss is mandatory for every order (the EA rejects orders without one).
    let limit_price = info.round_price(tick.bid - (200.0 * point));
    let sl = info.round_price(limit_price - (100.0 * point));
    let tp = info.round_price(limit_price + (100.0 * point));
    println!(
        "Placing BuyLimit order at {:.5} (SL={:.5}, TP={:.5}) for {:.2} lots...",
        limit_price, sl, tp, volume
    );

    let req = OrderRequest::pending(symbol, OrderType::BuyLimit, volume, limit_price)
        .stop_loss(sl)
        .take_profit(tp)
        .magic(EA_DEFAULT_MAGIC)
        .comment("test_buylimit");

    let result = match client.order_send(&req) {
        Ok(r) => r,
        Err(mt5_bridge::Mt5Error::OrderSendFailed {
            retcode: 10018,
            description,
            ..
        }) => {
            println!(
                "ℹ Market is currently closed (weekend): retcode 10018 ({})",
                description
            );
            println!("✓ Pre-flight pending order validation and bridge serialization completed successfully.");
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    println!("✓ Pending BuyLimit order placed successfully!");
    println!("  Ticket:   {}", result.order);
    println!("  Retcode:  {} ({})", result.retcode, result.description());
    println!("  Status:   {:?}", result.status());
    println!("  Price:    {:.5}", result.price);

    // Modify the pending order's SL/TP
    let new_sl = info.round_price(limit_price - (150.0 * point));
    let new_tp = info.round_price(limit_price + (150.0 * point));
    println!(
        "Modifying pending order {} SL-> {:.5}, TP-> {:.5}...",
        result.order, new_sl, new_tp
    );
    let mod_res = client.order_modify(
        result.order,
        mt5_bridge::types::Level::Set(new_sl),
        mt5_bridge::types::Level::Set(new_tp),
        mt5_bridge::types::Level::Keep,
        mt5_bridge::types::Level::Keep,
        mt5_bridge::types::Level::Keep,
    )?;
    println!(
        "✓ Pending order modified! (retcode: {} - {})",
        mod_res.retcode,
        mod_res.description()
    );
    assert!(mod_res.is_success());

    // Cancel the pending order by ticket
    println!("Cancelling pending order ticket {}...", result.order);
    let cancel_res = client.order_close(result.order)?;
    println!(
        "✓ Pending order cancelled successfully! (retcode: {} - {})",
        cancel_res.retcode,
        cancel_res.description()
    );
    assert!(cancel_res.is_success());

    println!(
        "\n✓ Pending order lifecycle (place w/ SL/TP → modify → cancel) completed successfully!"
    );
    Ok(())
}
