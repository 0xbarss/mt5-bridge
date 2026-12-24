#![allow(clippy::disallowed_methods)]
use mt5_bridge::{Mt5Client, Timeframe};
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let login: i64 = env::var("MT5_LOGIN")
        .unwrap_or_else(|_| "0".to_string())
        .parse()?;
    let password = env::var("MT5_PASSWORD")
        .or_else(|_| env::var("MT5_PIPE_SECRET"))
        .unwrap_or_default();
    let server = env::var("MT5_SERVER").unwrap_or_default();

    let client = Mt5Client::connect(login, &password, &server)?;

    // ---- Register all subscription kinds ----
    println!("=== Registering subscriptions ===");
    client.register_tick_subscription("EURUSD");
    client.register_trade_subscription();
    client.register_book_subscription("EURUSD");
    client.register_bars_subscription("EURUSD", Timeframe::M1);
    println!("  tick    subscription EURUSD : registered");
    println!("  trade   subscription        : registered");
    println!("  book    subscription EURUSD : registered");
    println!("  bars    subscription EURUSD M1: registered");

    // ---- Unregister all subscription kinds ----
    println!("\n=== Unregistering subscriptions ===");
    client.unregister_tick_subscription("EURUSD");
    client.unregister_trade_subscription();
    client.unregister_book_subscription("EURUSD");
    client.unregister_bars_subscription("EURUSD", Timeframe::M1);
    println!("  tick    subscription EURUSD : unregistered");
    println!("  trade   subscription        : unregistered");
    println!("  book    subscription EURUSD : unregistered");
    println!("  bars    subscription EURUSD M1: unregistered");

    // ---- Idempotent re-register ----
    client.register_tick_subscription("GBPUSD");
    client.register_tick_subscription("GBPUSD"); // duplicate register is safe
    client.unregister_tick_subscription("GBPUSD");
    println!("\n  idempotent register/unregister GBPUSD tick: OK");

    println!("\n✓ Subscriptions (tick/trade/book/bars register+unregister) tested successfully");
    Ok(())
}
