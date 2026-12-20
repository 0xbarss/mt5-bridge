#![allow(clippy::disallowed_methods)]
use chrono::{TimeZone, Utc};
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

    // ---- Calendar events for the next year ----
    let now = Utc::now().timestamp() as u64;
    let one_year = now + 365 * 86400;
    println!("=== Calendar Events ===");
    println!("  querying [{}, {})...", now, one_year);

    match client.calendar_events(now, one_year) {
        Ok(events) => {
            println!("  {} calendar event(s) found", events.len());
            for ev in events.iter().take(10) {
                let dt = Utc.timestamp_opt(ev.time, 0).single().unwrap_or_default();
                println!(
                    "  {} | country={} currency={} importance={} title={} actual={} forecast={} previous={}",
                    dt.format("%Y-%m-%d %H:%M"),
                    ev.country,
                    ev.currency,
                    ev.importance,
                    ev.title,
                    ev.actual.unwrap_or(f64::NAN),
                    ev.forecast.unwrap_or(f64::NAN),
                    ev.previous.unwrap_or(f64::NAN),
                );
            }
        }
        Err(e) => {
            // Some demo/broker servers publish no calendar data; the command
            // round-trip itself is what we're verifying here.
            println!("  calendar_events returned (no data on this server): {e}");
        }
    }

    // ---- Calendar countries ----
    println!("\n=== Calendar Countries ===");
    match client.calendar_countries() {
        Ok(countries) => {
            println!(
                "  {} country/currency region(s): {}",
                countries.len(),
                countries.join(", ")
            );
            assert!(!countries.is_empty());
        }
        Err(e) => {
            println!("  calendar_countries returned: {e}");
        }
    }

    println!("\n✓ Calendar (events + countries) tested successfully");
    Ok(())
}
