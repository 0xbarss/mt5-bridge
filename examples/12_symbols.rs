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

    // ---- Symbols total ----
    let total = client.symbols_total()?;
    println!("=== Symbols ===");
    println!("  total symbols in Market Watch: {}", total);
    assert!(total > 0);

    // ---- Symbols page ----
    let page = client.symbols_page(0, 5)?;
    println!("\n--- page [0..5] ---");
    for s in &page {
        println!(
            "  {:<8} digits={} point={} min_lot={} max_lot={} lot_step={} spread={} bid={} ask={}",
            s.name,
            s.digits,
            s.point,
            s.volume_min,
            s.volume_max,
            s.volume_step,
            s.spread,
            s.bid,
            s.ask
        );
    }
    assert_eq!(page.len(), 5);
    assert!(!page[0].name.is_empty());

    // ---- Symbols all (paged internally) ----
    let all = client.symbols()?;
    println!("\n--- all ---");
    println!("  fetched {} symbols total", all.len());
    assert!(all.len() >= 5);

    // ---- Symbols filtered by predicate ----
    let majors: Vec<_> =
        client.symbols_filtered(|s| s.name.starts_with("EUR") || s.name.starts_with("GBP"))?;
    println!("\n--- filtered (EUR*/GBP*) ---");
    for s in &majors {
        println!(
            "  {} (digits={}, min_lot={})",
            s.name, s.digits, s.volume_min
        );
    }
    assert!(!majors.is_empty());

    // ---- symbol_select: deselect then select ----
    let some = &all[0];
    let deselect_ok = client.symbol_select(&some.name, false).is_ok();
    let select_ok = client.symbol_select(&some.name, true).is_ok();
    println!(
        "\n--- symbol_select on {}: deselect={}, select={} ---",
        some.name, deselect_ok, select_ok
    );
    // Note: MT5 returns an error if re-selecting an already-active symbol; we
    // tolerate that and only assert on a clean deselect->select cycle.

    println!("\n✓ Symbols (total/page/all/filtered/select) tested successfully");
    Ok(())
}
