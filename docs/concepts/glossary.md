# Glossary

Plain-language definitions of `mt5-bridge` and MetaTrader 5 terms used across the documentation.

## A

**Account Info**  
Broker-reported snapshot of login, balance, equity, margin, free margin, leverage, and trading modes. Returned by `account_info()`.

**Algo Trading**  
MT5 toolbar setting that enables automated trading. Must be green (enabled) for the EA to send orders.

**API**  
Application Programming Interface. `mt5-bridge` provides a Rust crate and Python bindings over Windows Named Pipes.

## B

**Bar / OHLCV**  
Open-High-Low-Close-Volume candlestick for a timeframe (M1, H1, D1, etc.).

**Bid / Ask**  
Bid = price at which you can sell; Ask = price at which you can buy. Spread = Ask − Bid.

**Book / DOM**  
Depth of Market (Level II) — the ladder of bid and ask prices and volumes at each level.

## C

**Client Order ID**  
A caller-supplied identifier (`client_order_id`) used by `OrderManager` for idempotency — replaying the same ID returns the existing tracked order instead of sending a duplicate.

**Close By**  
MT5 trade operation that closes a position by opening an opposite position of the same volume (`TRADE_ACTION_CLOSE_BY`, `position_by`).

**Close Outcome**  
Classification of a close operation's executed volume: `requested_volume`, `closed_volume`, `remaining_volume`. `is_complete()` is true when remaining volume is zero (fully closed); `is_partial()` is true when some but not all requested volume was closed.

**Conflation**  
Delivery policy where slow consumers receive only the newest message instead of a backlog. Used for tick streaming.

## D

**Deal**  
A completed trade execution (buy/sell) recorded in MT5 history. Deals are linked to orders and positions.

**DLL Imports**  
MT5 Expert Advisor setting that permits the EA to call Windows APIs (`kernel32.dll`, `advapi32.dll`) for named pipes. Required for `mt5_bridge.mq5`.

**Drop**  
An event discarded because a consumer's queue was full. Tracked via `events_dropped_total()` / `tick_drops` / `trade_drops`.

## E

**EA (Expert Advisor)**  
MQL5 program (`mt5_bridge.mq5`) running inside MT5 as a named-pipe server. Compiled to `.ex5` in MetaEditor.

**Event**  
Push notification from MT5 (tick, trade transaction, book update, closed bar). Carried as `PyEvent` in Python.

**Expiration**  
Time at which a pending order is cancelled if not filled. Set via `OrderRequest.expiration()`.

## F

**Fill**  
Execution of an order (partial or full). `TradeResult.is_filled()` indicates full immediate execution.

**Fill Model**  
Strategy for how a simulated order is filled in DryRun/Replay backends (Immediate, NextTick, BarClose).

## H

**History**  
Past bars, ticks, deals, or orders queried from MT5. Range queries use UTC timestamps.

## I

**Idempotency**  
Property that submitting the same `client_order_id` twice has the same effect as submitting once — no duplicate orders sent to the broker. Each tracked order carries a canonical fingerprint of all execution-relevant fields; reusing an ID with changed risk parameters is rejected rather than replaying the original execution.

**Idempotency retention**  
Bounded window during which a `client_order_id` is remembered for replay detection. Terminal orders older than `idempotency_retention_seconds` (default 86400s / 24 h) are pruned, and when tracked orders exceed `max_tracked_orders` (default 512), the oldest terminal orders are pruned first. After pruning, a retry with the same ID is treated as a new request. Non-terminal orders are never pruned by retention.

**Init**  
First handshake between client and EA (`CMD_INIT`), exchanging login, pipe secret, server, and protocol version.

## L

**Level (Keep / Clear / Set)**  
`Level` enum used by `order_modify`: `Keep` = leave current value unchanged, `Clear` = remove the level, `Set(v)` = set to price `v`. Used for SL, TP, price, expiration, stoplimit.

**Lossless**  
Stream mode where no sampled quote is discarded; a lagging consumer may see a backlog and a lag gap.

**Latest**  
Stream mode where only the freshest quote is delivered after lag; stale backlog is skipped.

## M

**Magic Number**  
Identifier (`InpMagicNumber` on EA, `magic` on client) used to tag orders so multiple strategies can share a terminal. `EA_DEFAULT_MAGIC = 20240101`.

**Margin**  
Funds reserved to maintain open positions. `margin_free` is available for new trades. `margin_level` = equity / margin × 100%.

**MQL5**  
MetaQuotes Language 5 — the language in which `mt5_bridge.mq5` is written.

**MT5**  
MetaTrader 5 trading terminal.

## N

**Named Pipe**  
Windows IPC mechanism (`\\.\pipe\mt5bridge`) used by `mt5-bridge`. Implemented over Unix domain sockets under Wine on Linux.

## O

**Order**  
A request to buy/sell a symbol. Can be market (Buy/Sell) or pending (BuyLimit, SellLimit, BuyStop, SellStop).

**Order Manager**  
`OrderManager` wraps `Mt5Client` with idempotency, write-ahead journaling, uncertain-execution protection, and broker reconciliation.

**Order State**  
Lifecycle state of a tracked order: Submitting, Filled, Placed, PartiallyFilled, PartiallyClosed, Rejected, Cancelled, Unknown, Mismatched, Reconciled. `Cancelled` is reserved for pending-order cancellation; position closes transition to `Closed` (full) or `PartiallyClosed` (remaining volume).

**Operation Record**  
Durable record of a lifecycle operation intent (`OperationKind`: Send, Close, PartialClose, ModifySl, ModifyTp, CancelPending, CloseBy) and its resolution (`OperationStatus`: Pending, Succeeded, Failed, Unknown). Includes `request_fingerprint`, `before_state`, `intended_after_state`, and `reconciled` so a crash mid-operation can be reconciled against broker state on restart via `recover_operations()`.

## P

**Pending Order**  
BuyLimit, SellLimit, BuyStop, SellStop — an order that activates when price reaches a level.

**Pipe Secret**  
Shared authentication token (`InpPipeSecret` on EA, handed to the optional service over a protected pipe, `MT5_PIPE_SECRET` or `MT5_PIPE_SECRET_FILE` on the client). Not your broker password.

**Position**  
An open market exposure (Buy or Sell) with volume, open price, stop loss, take profit, and floating profit/loss.

**Protocol Version**  
`PROTOCOL_VERSION` (currently `11`) negotiated during handshake. Client and EA must agree.

**Pull vs Push**  
Pull = client polls MT5 (`symbol_tick()`, `copy_bars()`). Push = MT5 streams events to client (`OnTick`, `OnTradeTransaction`).

## R

**Rate**  
Raw MT5 bar record (`MqlRates`): time, open, high, low, close, volume, spread, real_volume.

**Reconciliation**  
Syncing local tracked orders/positions with live broker state after startup or reconnect.

**Replay / DryRun**  
Offline backends for testing without a live MT5 terminal. DryRun simulates fills; Replay replays recorded orders.

**Retcode**  
MT5 trade return code (e.g. `10009` = DONE, `10016` = invalid stops). Look up with `mt5_retcode_description()`.

## S

**SDDL**  
Security Descriptor Definition Language string controlling who can access the named pipe.

**Slippage / Deviation**  
Maximum allowed price slippage for a market order, in points.

**Stop Loss (SL)**  
Price at which a losing position is automatically closed. Required on every order by default (`require_stop_loss`).

**Stoplimit**  
Price that activates a Buy Stop Limit / Sell Stop Limit pending order.

**Stream Mode**  
`Latest` (lowest latency, skips stale) or `Lossless` (no loss, possible backlog).

## T

**Take Profit (TP)**  
Price at which a profitable position is automatically closed.

**Terminal Info**  
MT5 terminal status: build, connected, trade allowed, DLLs allowed, ping, paths. Returned by `terminal_info()`.

**Timeframe**  
Chart interval: M1, M5, M15, H1, H4, D1, W1, MN1.

**Trade Event**  
Push notification from `OnTradeTransaction()` — order/position state changes.

**Trade Side**  
Buy or Sell. Used by `order_calc_margin` and `order_check`.

**Trade Transaction**  
MT5 notification (`OnTradeTransaction`) that an order/position/deal changed state.

**Tick**  
Latest quote: bid, ask, last, volume, timestamp.

**Trade Mode**  
Account setting: full trading, close only, or disabled.

## U

**UTC**  
Coordinated Universal Time. `mt5-bridge` timestamps are UTC by default (`InpConvertToUTC = true`).

## W

**WAL (Write-Ahead Log)**  
Durable journal that records order intents before wire transmission, enabling crash recovery. Binary frames are CRC-validated with torn-tail repair; compaction writes atomic snapshots containing a WAL sequence watermark and trade-management rules, so recovery restores acknowledged state without duplicate replay across snapshot replacement and WAL truncation.

**Wire**  
Binary protocol over the named pipe. `PROTOCOL_VERSION = 11`.

**Working Order**  
An active pending order (not yet filled or cancelled).

## Z

**Zero Config**  
Client reads `MT5_PIPE_SECRET`, `MT5_LOGIN`, `MT5_SERVER`, `MT5_PIPE_NAME` from environment automatically.
