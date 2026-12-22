# Placing Orders

Market orders, pending orders, error handling, querying positions, and tick-aligned pricing. Rust and Python examples side by side.

## Prerequisites

- EA installed and attached to a chart ([Install the Expert Advisor](../getting-started/install-ea.md)).
- Client connected ([Quick Start — Rust](../getting-started/quickstart-rust.md) or [Quick Start — Python](../getting-started/quickstart-python.md)).

---

## Placing Market Orders

### Rust

```rust,no_run
use mt5_bridge::{Level, Mt5Client, OrderRequest, EA_DEFAULT_MAGIC};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Mt5Client::connect_with_secret(&std::env::var("MT5_PIPE_SECRET")?)?;
    let symbol = "EURUSD";

    let tick = client.symbol_tick(symbol)?;
    let info = client.symbol_info(symbol)?;

    // Calculate tick-aligned SL and TP relative to Bid
    let sl = info.round_price(tick.bid - (200.0 * info.point));
    let tp = info.round_price(tick.bid + (400.0 * info.point));

    // Submit Market Buy order with slippage deviation and custom magic number
    let order_req = OrderRequest::buy(symbol, info.min_lot)
        .stop_loss(sl)
        .take_profit(tp)
        .deviation(15)
        .magic(EA_DEFAULT_MAGIC)
        .comment("bot_trade_1");

    let result = client.order_send(&order_req)?;
    println!(
        "Order opened! Order: {}, Deal: {}, Position: {}, Fill: {:.5}, Status: {:?} ({})",
        result.order, result.deal, result.position, result.price, result.status(), result.description()
    );
    assert!(result.is_filled());

    // In MT5, modifying or closing an executed position uses its position ticket:
    let target_ticket = if result.position > 0 {
        result.position
    } else {
        result.order
    };

    // Modify Stop Loss (move SL closer to market with tick alignment)
    let new_sl = info.round_price(tick.bid - (150.0 * info.point));
    let mod_res = client.order_modify(target_ticket, Level::Set(new_sl), Level::Set(tp))?;
    println!("Stop loss modified! Retcode: {} ({})", mod_res.retcode, mod_res.description());

    // Close the position by position ticket ID
    let close_result = client.close_position(target_ticket)?;
    println!(
        "Position closed at {:.5} (Deal: {}, Retcode: {})",
        close_result.price, close_result.deal, close_result.retcode
    );

    Ok(())
}
```

### Python

```python
import os
import mt5_bridge_py as mb

client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
tick = client.symbol_tick("EURUSD")
info = client.symbol_info("EURUSD")

# Market buy with SL/TP (SL is mandatory)
result = client.order_send(
    symbol="EURUSD",
    order_type="buy",
    volume=info.min_lot,
    price=tick.ask,
    sl=info.round_price(tick.bid - 200 * info.point),
    tp=info.round_price(tick.bid + 400 * info.point),
    deviation=15,
    magic=mb.EA_DEFAULT_MAGIC,
    comment="bot_trade_1",
)
print(result.retcode, result.order, result.deal, result.position)

# Modify SL/TP (modes: "keep", "clear", "set")
ticket = result.position or result.order
client.order_modify(ticket, sl_mode="set", sl=info.round_price(tick.bid - 150 * info.point))

# Close position
client.order_close(ticket)

client.shutdown()
```

---

## Close-By (Hedging Close)

Close a position by an opposite one — this is MT5's hedging close-by operation where a new order closes an existing position by opening an opposite position at the same volume, netting both out.

### Rust

```rust,no_run
use mt5_bridge::{OrderRequest, OrderType, TradeAction, EA_DEFAULT_MAGIC};

// position_ticket is the ticket of the existing position to close
// opposite_position_ticket is the ticket of the opposite position to close against
let close_req = OrderRequest::buy("EURUSD", 0.1)
    .position(position_ticket)
    .position_by(opposite_position_ticket)
    .trade_action(TradeAction::CloseBy)
    .magic(EA_DEFAULT_MAGIC)
    .comment("close_by_hedge");

let result = client.order_send(&close_req)?;
println!("Close-By result: retcode={} deal={} order={}", result.retcode, result.deal, result.order);
```

### Python

```python
# position_ticket: ticket of the existing position to close
# opposite_position_ticket: ticket of the opposite position
result = client.order_send(
    symbol="EURUSD",
    order_type="buy",           # buy closes a sell position; sell closes a buy position
    volume=0.1,
    position=position_ticket,
    position_by=opposite_position_ticket,
    trade_action="close_by",    # or mb.TradeAction.CLOSE_BY / mb.TRADE_ACTION_CLOSE_BY
    magic=mb.EA_DEFAULT_MAGIC,
    comment="close_by_hedge",
)
print(result.retcode, result.order, result.deal, result.position)
```

Notes:
- `trade_action="close_by"` requires both `position` and `position_by` to be set (>0).
- `order_type` must be `buy` (closing a sell position) or `sell` (closing a buy position).
- `price` is derived from the current market (ask for buy, bid for sell) — do not supply it explicitly.
- `stop_loss`/`take_profit` and stops-level checks are not applied to Close-By operations.

---

## Pending Orders with Expiration & Cancellation

### Rust

```rust,no_run
use time::OffsetDateTime;
use mt5_bridge::{Mt5Client, OrderRequest, OrderType};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Mt5Client::connect_with_secret(&std::env::var("MT5_PIPE_SECRET")?)?;
    let symbol = "EURUSD";

    let tick = client.symbol_tick(symbol)?;
    let info = client.symbol_info(symbol)?;

    // Place BuyLimit 200 points below market, expiring in 1 hour
    let limit_price = info.round_price(tick.bid - (200.0 * info.point));
    let expiration = OffsetDateTime::now_utc().unix_timestamp() + 3600;

    let req = OrderRequest::pending(symbol, OrderType::BuyLimit, info.min_lot, limit_price)
        .expiration(expiration)
        .comment("pending_order_1");

    let trade_res = client.order_send(&req)?;
    println!(
        "BuyLimit placed! Ticket: {}, Status: {:?}, Retcode: {}",
        trade_res.order, trade_res.status(), trade_res.retcode
    );
    assert!(trade_res.is_placed());

    // Cancel pending order by ticket ID
    let cancel_res = client.order_close(trade_res.order)?;
    println!("Pending order cancelled! Retcode: {}", cancel_res.retcode);

    Ok(())
}
```

### Python

```python
import os
import mt5_bridge_py as mb
import time

client = mb.Client.connect_with_secret(os.environ["MT5_PIPE_SECRET"])
tick = client.symbol_tick("EURUSD")
info = client.symbol_info("EURUSD")

# Pending BuyLimit expiring in 1 hour
limit_price = info.round_price(tick.bid - 200 * info.point)
expiration = int(time.time()) + 3600
req = client.order_send(
    symbol="EURUSD",
    order_type="buy_limit",
    volume=info.min_lot,
    price=limit_price,
    sl=info.round_price(tick.bid - 300 * info.point),
    expiration=expiration,
    comment="pending_order_1",
)
print(req.order, req.status(), req.retcode)

client.shutdown()
```

---

## Error Handling & Return Code Inspection

All bridge operations return typed `Result<T, Mt5Error>`:

### Rust

```rust,no_run
use mt5_bridge::{mt5_retcode_description, Mt5Client, Mt5Error, OrderRequest};

fn place_trade(client: &Mt5Client, req: &OrderRequest) {
    match client.order_send(req) {
        Ok(trade) => {
            println!("Order executed successfully! Ticket: {}", trade.order);
        }
        Err(Mt5Error::OrderSendFailed { symbol, retcode, description }) => {
            eprintln!("Order rejected for {symbol}: retcode {retcode} ({description})");
        }
        Err(Mt5Error::SymbolInfoFailed(sym)) => {
            eprintln!("Symbol {sym} not found or not selected in Market Watch");
        }
        Err(Mt5Error::Other(msg)) => {
            eprintln!("Bridge error: {msg}");
        }
        Err(e) => {
            eprintln!("Other error: {e}");
        }
    }

    // Direct lookup of any MT5 retcode:
    let msg = mt5_retcode_description(10016);
    println!("Retcode 10016: {msg}");
}
```

---

## Querying Live Positions & Working Orders

### Rust

```rust,no_run
use mt5_bridge::Mt5Client;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Mt5Client::connect_with_secret(&std::env::var("MT5_PIPE_SECRET")?)?;

    // Query all open positions (optionally filtered by magic number or symbol)
    let positions = client.positions_filtered(Some(998877), Some("EURUSD"))?;
    for pos in positions {
        println!(
            "Position #{} on {} | Volume: {:.2} | Open: {:.5} | Profit: ${:.2}",
            pos.ticket, pos.symbol, pos.volume, pos.price_open, pos.profit
        );
    }

    // Query all working pending orders
    let orders = client.pending_orders()?;
    for ord in orders {
        println!(
            "Working Order #{} | Type: {:?} | Volume: {:.2}/{:.2} | Price: {:.5}",
            ord.ticket, ord.order_type, ord.volume_initial, ord.volume_current, ord.price_open
        );
    }

    Ok(())
}
```

---

## Integer Tick Pricing Utilities

Eliminate floating-point rounding drift by performing arithmetic in integer price ticks:

```rust,no_run
use mt5_bridge::{calculate_sl_ticks, calculate_tp_ticks, price_to_ticks, ticks_to_price};

let entry_price = 1.08500;
let tick_size = 0.00001;
let digits = 5;

// Convert to integer ticks: 108500
let entry_ticks = price_to_ticks(entry_price, tick_size);

// Calculate exact Stop Loss 50 ticks below entry (1.08450)
let sl_price = calculate_sl_ticks(entry_price, 50, true, tick_size, digits);

// Calculate exact Take Profit 100 ticks above entry (1.08600)
let tp_price = calculate_tp_ticks(entry_price, 100, true, tick_size, digits);
```

## Raw `order_send` vs `OrderManager`

| | Raw `order_send` / `client.order_send` | `OrderManager::submit_order` |
|---|---|---|
| **Best for** | Simple one-off trades, scripts | Production strategies, mission-critical trading |
| **Idempotency** | No — every call sends a new order to the broker | Yes — `client_order_id` deduplication prevents duplicates |
| **Uncertain execution** | You handle `UnknownExecutionState` manually | Automatically flags as `Unknown`, blocks retries until reconciled |
| **Durability** | None | Write-ahead journal before wire transmission |
| **Reconciliation** | Manual | Automatic on startup and reconnect |
| **Thread safety** | `Mt5Client` is thread-safe | `SharedOrderManager` for multi-threaded access |
| **Retry safety** | Caller decides | `retry_order()` requires definitive rejection/cancellation first |

Use raw `order_send` for simple scripts. Use `OrderManager` for production trading where duplicate orders or uncertain executions could cause financial loss.

---

## Next Steps

- [Safe Order Management](safe-order-management.md) — `OrderManager` idempotency, reconciliation, durability
- [Streaming](streaming.md) — push ticks/bars/trade/book, backpressure
- [API Reference](../reference/rust-api.md) — full `Mt5Client` reference
- [Python API](../reference/python-api.md) — full Python `Client` / `AsyncClient` reference
