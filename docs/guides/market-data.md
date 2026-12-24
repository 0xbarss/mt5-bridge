# Market Data

Fetching symbols, ticks, bars, rates, ticks, calendar events, and account/terminal information from MetaTrader 5.

## Prerequisites

- EA installed and attached ([Install the Expert Advisor](../getting-started/install-ea.md)).
- Client connected ([Quick Start — Rust](../getting-started/quickstart-rust.md) or [Quick Start — Python](../getting-started/quickstart-python.md)).

---

## Symbols

### List All Symbols

```rust,no_run
use mt5_bridge::Mt5Client;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Mt5Client::connect_with_secret(&std::env::var("MT5_PIPE_SECRET")?)?;

    let symbols = client.symbols()?;
    println!("{} symbols available", symbols.len());

    let eurusd = client.symbol_info("EURUSD")?;
    println!("EURUSD: bid={:.5} ask={:.5} point={}", eurusd.bid, eurusd.ask, eurusd.point);

    Ok(())
}
```

```python
import os
import mt5_bridge_py as mb

client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
symbols = client.symbols()
print(f"{len(symbols)} symbols available")

info = client.symbol_info("EURUSD")
print(f"EURUSD: {info.bid:.5f} / {info.ask:.5f} point={info.point}")

client.shutdown()
```

### Symbol Selection (Market Watch)

```rust,no_run
client.symbol_select("EURUSD", true)?;   // add to Market Watch
client.symbol_select("EURUSD", false)?;  // remove from Market Watch
```

```python
client.symbol_select("EURUSD", True)   # add to Market Watch
client.symbol_select("EURUSD", False)  # remove from Market Watch
```

---

## Symbol Specifications

`symbol_info()` returns all 96 official MT5 symbol fields (pricing, trading modes, limits, swaps, margins, sessions, quote fields, descriptive strings).

```rust,no_run
let info = client.symbol_info("EURUSD")?;

println!("Point:       {}", info.point);
println!("Digits:      {}", info.digits);
println!("Spread:      {} points", info.spread);
println!("Min lot:     {}", info.volume_min);
println!("Max lot:     {}", info.volume_max);
println!("Lot step:    {}", info.volume_step);
println!("Tick value:  {}", info.trade_tick_value);
println!("Tick size:   {}", info.trade_tick_size);

// Risk helpers
let valid_lot = info.round_lot(0.1287);
let valid_price = info.round_price(1.0854321);
let p_val = info.point_value(valid_lot);
println!("Valid lot:   {}", valid_lot);
println!("Valid price: {}", valid_price);
println!("1-point:     ${:.5}", p_val);
```

### Volume Normalization

Always normalize volume before sending orders:

```rust,no_run
let requested = 0.1287;
let valid_lot = info.round_lot(requested);  // clamps to [min, max], rounds to step
assert!(info.is_valid_lot(valid_lot));
```

---

## Ticks

### Latest Tick

```rust,no_run
let tick = client.symbol_tick("EURUSD")?;
println!("Bid: {:.5} Ask: {:.5} Spread: {:.5}", tick.bid, tick.ask, tick.spread());
```

```python
tick = client.symbol_tick("EURUSD")
print(f"Bid: {tick.bid:.5f} Ask: {tick.ask:.5f} Spread: {tick.spread():.5f}")
```

### Historical Ticks

```rust,no_run
use mt5_bridge::CopyTicksFlags;

let ticks = client.copy_ticks_from("EURUSD", 1700000000, 1000, CopyTicksFlags::All)?;
println!("{} ticks", ticks.len());

let range_ticks = client.copy_ticks_range("EURUSD", 1700000000, 1700086400, CopyTicksFlags::All)?;
```

```python
ticks = client.copy_ticks_from("EURUSD", 1700000000, 1000)
print(f"{len(ticks)} ticks")

range_ticks = client.copy_ticks_range("EURUSD", 1700000000, 1700086400)
```

---

## Bars / OHLCV

### Copy Bars

```rust,no_run
use time::OffsetDateTime;
use mt5_bridge::Timeframe;

let now = OffsetDateTime::now_utc().unix_timestamp();
let one_day_ago = now - 86400;

let bars = client.copy_bars("EURUSD", Timeframe::M15, one_day_ago, now)?;
for bar in bars.iter().take(5) {
    println!("{} O={:.5} H={:.5} L={:.5} C={:.5} Vol={:.0}",
        bar.time, bar.open, bar.high, bar.low, bar.close, bar.volume);
}
```

```python
import time
now = int(time.time())
bars = client.copy_bars("EURUSD", "M15", now - 86400, now)
print(f"{len(bars)} bars")
```

### Raw Rates

```rust,no_run
let rates = client.copy_rates("EURUSD", Timeframe::M15, one_day_ago, now)?;
if let Some(first) = rates.first() {
    println!("Spread: {} points | Volume: {}", first.spread, first.volume);
}
```

### Deep History with Chunking

```rust,no_run
let start = now - (30 * 86400); // 30 days ago

let history = client.copy_rates_chunked_detailed("EURUSD", Timeframe::H1, start, now, 200)?;
println!("{} bars (complete: {})", history.rates.len(), history.is_complete());

if !history.is_complete() {
    for (gap_start, gap_end) in &history.missing_ranges {
        eprintln!("Missing history between {} and {}", gap_start, gap_end);
    }
}
```

---

## NumPy / Arrow Outputs (Python)

```python
bars_np = client.copy_bars_np("EURUSD", "M15", from_ts, to_ts)  # NumPy array or dict of arrays
rates_np = client.copy_rates_np("EURUSD", "M15", from_ts, to_ts)

# Arrow / pandas
arrow_table = client.copy_rates_chunked_detailed("EURUSD", "M15", start, end).to_arrow()
df = arrow_table.to_pandas()
```

---

## Account & Terminal

```rust,no_run
let acct = client.account_info()?;
println!("Balance: ${:.2}  Equity: ${:.2}  Free Margin: ${:.2}",
    acct.balance, acct.equity, acct.margin_free);
println!("Margin Level: {:.2}%  Leverage: 1:{:.0}", acct.margin_level, acct.leverage);

let terminal = client.terminal_info()?;
println!("Build: {}  Connected: {}  Trade Allowed: {}",
    terminal.build, terminal.connected, terminal.trade_allowed);

let ping = client.ping()?;
println!("RTT: {} µs  Protocol: {}", ping.rtt_us, ping.protocol);
```

```python
acct = client.account_info()
print(f"Balance: {acct.balance:.2f}  Equity: {acct.equity:.2f}")
print(f"Margin Level: {acct.margin_level:.2f}%  Leverage: 1:{acct.leverage:.0f}")

terminal = client.terminal_info()
print(f"Build: {terminal.build}  Connected: {terminal.connected}")

ping = client.ping()
print(f"RTT: {ping.rtt_us} µs  Protocol: {ping.protocol}")
```

---

## Calendar Events

```rust,no_run
let events = client.calendar_events(1700000000, 1700086400)?;
for ev in events {
    println!("{}: {} (actual={:?} forecast={:?})", ev.time, ev.title, ev.actual, ev.forecast);
}

let countries = client.calendar_countries()?;
println!("{} countries", countries.len());
```

```python
events = client.calendar_events(1700000000, 1700086400)
for ev in events:
    print(f"{ev.time}: {ev.title} (actual={ev.actual} forecast={ev.forecast})")

countries = client.calendar_countries()
print(f"{len(countries)} countries")
```

---

## Timestamp Convention

By default (`InpConvertToUTC = true`), timestamps are converted from broker server time to UTC. Use `terminal_info()` to read `server_time_convention`, `server_utc_offset_seconds`, and `convert_to_utc`. See [Time & Timezones](../concepts/time-and-timezones.md).

## Related Documents

- [API Reference](../reference/rust-api.md) — `Mt5Client` market data method signatures
- [Python API](../reference/python-api.md) — Python `Client` market data methods
- [Streaming](streaming.md) — real-time push ticks/bars/trade/book
- [Time & Timezones](../concepts/time-and-timezones.md) — UTC conversion and DST
