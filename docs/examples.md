# Code Examples

This page maps each Rust example in `examples/01…16.rs` to the capability it demonstrates and the `cargo run` command to try it.

## Example Index

| # | File | Demonstrates | `cargo run` command |
|---|------|-------------|---------------------|
| 1 | [`examples/01_account_info.rs`](../examples/01_account_info.rs) | Connect to MT5 and query account info (balance, equity, margin, leverage) | `cargo run --example 01_account_info` |
| 2 | [`examples/02_symbol_info.rs`](../examples/02_symbol_info.rs) | Query symbol specifications (point, tick size, lot limits, digits) | `cargo run --example 02_symbol_info` |
| 3 | [`examples/03_fetch_rates.rs`](../examples/03_fetch_rates.rs) | Fetch raw OHLCV rates with spread and real volume | `cargo run --example 03_fetch_rates` |
| 4 | [`examples/04_stream_ticks.rs`](../examples/04_stream_ticks.rs) | Real-time push tick streaming with `StreamMode` | `cargo run --example 04_stream_ticks` |
| 5 | [`examples/05_order_send.rs`](../examples/05_order_send.rs) | Place a market order with SL/TP and magic number | `cargo run --example 05_order_send` |
| 6 | [`examples/06_pending_order.rs`](../examples/06_pending_order.rs) | Place a pending BuyLimit order with expiration | `cargo run --example 06_pending_order` |
| 7 | [`examples/07_stream_bars.rs`](../examples/07_stream_bars.rs) | Closed-bar push streaming on candle boundary | `cargo run --example 07_stream_bars` |
| 8 | [`examples/08_chunked_history.rs`](../examples/08_chunked_history.rs) | Deep chunked history with completeness tracking | `cargo run --example 08_chunked_history` |
| 9 | [`examples/09_stream_bars_push.rs`](../examples/09_stream_bars_push.rs) | Push-based closed-bar streaming | `cargo run --example 09_stream_bars_push` |
| 10 | [`examples/10_wal_order_store.rs`](../examples/10_wal_order_store.rs) | Write-ahead log order persistence and crash safety | `cargo run --example 10_wal_order_store` |
| 11 | [`examples/11_ping_stats.rs`](../examples/11_ping_stats.rs) | Bridge ping, protocol version, and statistics | `cargo run --example 11_ping_stats` |
| 12 | [`examples/12_symbols.rs`](../examples/12_symbols.rs) | List all symbols and page through symbol info | `cargo run --example 12_symbols` |
| 13 | [`examples/13_calendar.rs`](../examples/13_calendar.rs) | Economic calendar events and country list | `cargo run --example 13_calendar` |
| 14 | [`examples/14_subscriptions.rs`](../examples/14_subscriptions.rs) | Register and unregister tick/trade/book/bar subscriptions | `cargo run --example 14_subscriptions` |
| 15 | [`examples/15_filtered_queries.rs`](../examples/15_filtered_queries.rs) | Query positions/orders/deals filtered by magic + symbol | `cargo run --example 15_filtered_queries` |
| 16 | [`examples/16_order_send_async.rs`](../examples/16_order_send_async.rs) | Fire-and-forget async order submission via `order_send_async` (live Wine smoke test) | `cargo run --example 16_order_send_async` |

## Python Examples

Python examples live in the [Python API reference](reference/python-api.md) and the [Python crate README](../crates/mt5-bridge-py/README.md).

## Related Documents

- [Placing Orders](guides/placing-orders.md) — order execution, modify, close
- [Safe Order Management](guides/safe-order-management.md) — `OrderManager`, reconciliation
- [Market Data](guides/market-data.md) — symbols, ticks, bars, calendar
- [Streaming](guides/streaming.md) — push vs polling, backpressure
- [API Reference](reference/rust-api.md) — full `Mt5Client` reference
- [Python API](reference/python-api.md) — full Python `Client` / `AsyncClient` reference
