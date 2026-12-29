#![allow(clippy::disallowed_methods)]
use mt5_bridge::{ffi, Mt5Client};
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

    // ---- Ping: round-trip to MT5 bridge ----
    let ping = client.ping()?;
    println!("=== Ping ===");
    println!("  server_time_secs : {}", ping.server_time_secs);
    println!("  protocol         : v{}", ping.protocol);
    println!("  rtt_us           : {}", ping.rtt_us);
    println!("  monotonic_us     : {}", ping.monotonic_microseconds);
    assert_eq!(ping.protocol, ffi::PROTOCOL_VERSION);

    // human readable server time
    let dt = time::OffsetDateTime::from_unix_timestamp(ping.server_time_secs).unwrap();
    println!("  server time (UTC): {}", dt);
    assert!(
        ping.rtt_us < 5_000_000,
        "round trip should be well under 5s on localhost"
    );

    // ---- Stats: client-side bridge-wide counters ----
    // These are local client-side metrics (not queried from the EA via CMD_STATS).
    let stats = client.stats()?;
    println!("\n=== Stats ===");
    println!("  uptime_secs      : {}", stats.uptime_secs);
    println!("  requests_total   : {}", stats.requests_total);
    println!("  tick_drops       : {}", stats.tick_drops);
    println!("  trade_drops      : {}", stats.trade_drops);
    println!("  book_drops       : {}", stats.book_drops);
    println!("  bar_drops        : {}", stats.bar_drops);
    println!("  tick_queue_depth : {}", stats.tick_queue_depth);
    println!("  trade_queue_depth: {}", stats.trade_queue_depth);
    println!("  last_error       : {}", stats.last_error);
    println!("  protocol         : v{}", stats.protocol);

    println!("\n✓ Ping & stats tested successfully");
    Ok(())
}
