#![allow(clippy::disallowed_methods)]
use mt5_bridge::Mt5Client;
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

    const MAGIC: u64 = 20240101;
    const SYMBOL: &str = "EURUSD";

    // ---- Positions filtered by magic + symbol ----
    let positions = client.positions_filtered(Some(MAGIC), Some(SYMBOL))?;
    println!("=== Filtered Queries ===");
    println!(
        "  positions (magic={}, symbol={}): {}",
        MAGIC,
        SYMBOL,
        positions.len()
    );
    for p in &positions {
        println!(
            "    ticket={} type={:?} volume={} price_open={} sl={} tp={} symbol={}",
            p.ticket, p.position_type, p.volume, p.price_open, p.stop_loss, p.take_profit, p.symbol
        );
    }

    // ---- Pending orders filtered by magic + symbol ----
    let orders = client.pending_orders_filtered(Some(MAGIC), Some(SYMBOL))?;
    println!(
        "  pending orders (magic={}, symbol={}): {}",
        MAGIC,
        SYMBOL,
        orders.len()
    );
    for o in &orders {
        println!(
            "    ticket={} type={:?} volume_initial={} price_open={} symbol={}",
            o.ticket, o.order_type, o.volume_initial, o.price_open, o.symbol
        );
    }

    // ---- Deals filtered by magic + symbol (last 30 days) ----
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let from = now - 30 * 86400;
    let deals = client.deals_filtered(from, now, Some(MAGIC), Some(SYMBOL))?;
    println!(
        "  deals (magic={}, symbol={}, last 30d): {}",
        MAGIC,
        SYMBOL,
        deals.len()
    );
    for d in &deals {
        println!(
            "    ticket={} order={} position={} entry={:?} volume={} price={} symbol={}",
            d.ticket, d.order, d.position_id, d.entry, d.volume, d.price, d.symbol
        );
    }

    // ---- Unfiltered convenience wrappers ----
    let all_positions = client.positions()?;
    let all_orders = client.pending_orders()?;
    let all_deals = client.deals(from, now)?;
    println!("\n--- unfiltered wrappers ---");
    println!("  positions(): {} entries", all_positions.len());
    println!("  pending_orders(): {} entries", all_orders.len());
    println!("  deals(from,to): {} entries", all_deals.len());

    println!("\n✓ Filtered queries (positions/orders/deals by magic+symbol) tested successfully");
    Ok(())
}
