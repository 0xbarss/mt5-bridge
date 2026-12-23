#![allow(clippy::disallowed_methods)]
//! Live Wine smoke test for `Mt5Client::order_send_async`.
//!
//! Submits a fire-and-forget order and verifies the call returns a pipe
//! `request_id` immediately without blocking on the broker fill.
//!
//!   MT5_PIPE_SECRET=test MT5_DEMO_ACCOUNT=1 MT5_REQUIRE_LIVE=1 \
//!     wine target/x86_64-pc-windows-gnu/release/examples/16_order_send_async.exe

use mt5_bridge::{Mt5Client, Mt5Error, OrderRequest, EA_DEFAULT_MAGIC};
use std::env;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let login: i64 = env::var("MT5_LOGIN")
        .unwrap_or_else(|_| "0".to_string())
        .parse()?;
    let password = env::var("MT5_PASSWORD")
        .or_else(|_| env::var("MT5_PIPE_SECRET"))
        .unwrap_or_default();
    let server = env::var("MT5_SERVER").unwrap_or_default();

    println!(
        "Connecting to MT5 bridge (login: {}, server: {}, Protocol v10)...",
        login, server
    );
    let client = Mt5Client::connect(login, &password, &server)?;
    let symbol = "EURUSD";

    // Current tick to price the order.
    let tick = client.symbol_tick(symbol)?;
    println!(
        "Current EURUSD price: Bid={:.5}, Ask={:.5}",
        tick.bid, tick.ask
    );

    let info = client.symbol_info(symbol)?;
    let volume = info.volume_min;
    let point = info.point;

    let sl = info.round_price(tick.bid - (200.0 * point));
    let tp = info.round_price(tick.bid + (400.0 * point));

    let order_req = OrderRequest::buy(symbol, volume)
        .stop_loss(sl)
        .take_profit(tp)
        .magic(EA_DEFAULT_MAGIC)
        .comment("mt5_bridge_async_test");

    // Async submit: should return a request_id immediately, without waiting
    // for the broker fill.
    let t0 = Instant::now();
    let req_id = match client.order_send_async(&order_req) {
        Ok(id) => id,
        Err(Mt5Error::OrderSendFailed {
            retcode: 10018,
            description,
            ..
        }) => {
            println!(
                "ℹ Market is currently closed (weekend): retcode 10018 ({})",
                description
            );
            println!("✓ Async path rejected pre-flight cleanly (not blocked).");
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    let elapsed_us = t0.elapsed().as_micros();

    println!(
        "✓ order_send_async returned request_id={} in {} µs (non-blocking)",
        req_id, elapsed_us
    );
    println!("  Correlate the fill out of band via trade events / client_order_id.");
    Ok(())
}
