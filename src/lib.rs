//! # mt5-bridge
//!
//! Fast, unofficial MetaTrader 5 API bridge and client for Rust.
//!
//! This library provides a clean, safe, and idiomatic Rust interface to interact with
//! an active MetaTrader 5 terminal. Because MetaQuotes only provides an official
//! Windows-only Python API, `mt5-bridge` fills the gap by providing
//! high-performance native integration for Rust and other systems languages.
//!
//! ## Architecture Overview
//!
//! ```text
//! ┌────────────────────────┐
//! │   Rust Application     │
//! │  (mt5-bridge client)   │
//! └───────────┬────────────┘
//!             │ Windows Named Pipe (\\.\pipe\mt5bridge)
//! ┌───────────▼────────────┐
//! │    mt5_bridge.mq5      │  (MQL5 Expert Advisor Pipe Server)
//! └───────────┬────────────┘
//!             │ Internal API
//! ┌───────────▼────────────┐
//! │   MetaTrader 5 Client  │  (Live trading terminal)
//! └────────────────────────┘
//! ```
//!
//! ## Key Features
//!
//! - **Account Information**: Real-time balance, equity, margin, free margin, and floating PnL.
//! - **Symbol Specifications**: Point size, tick value, lot limits, spread, and price digits with in-memory caching.
//! - **Historical Data (OHLCV)**: Fetch bars across any standard timeframe (`M1` to `MN1`) with stabilization loops.
//! - **Real-time Streaming**: Non-blocking tick streaming and closed-bar streams via Tokio channels.
//! - **Live Trade Execution**: Instant market orders (`Buy`/`Sell`), pending orders (`Limit`/`Stop`), position closing, and SL/TP modification.
//! - **Zero Overhead**: Direct binary protocol over local IPC named pipe.
//!
//! ## Quick Example
//!
//! ```no_run
//! use mt5_bridge::{Mt5Client, Timeframe};
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Connect using only the shared pipe secret token (recommended).
//!     let client = Mt5Client::connect_with_secret("my_pipe_secret")?;
//!
//!     // Check balance & equity
//!     let account = client.account_info()?;
//!     println!("Balance: {:.2}, Equity: {:.2}", account.balance, account.equity);
//!
//!     // Fetch latest 100 EURUSD M15 bars
//!     let now = time::OffsetDateTime::now_utc().unix_timestamp();
//!     let bars = client.copy_bars("EURUSD", Timeframe::M15, now - 86400, now)?;
//!     println!("Fetched {} bars", bars.len());
//!
//!     Ok(())
//! }
//! ```

pub mod analytics;
pub mod backend;
pub mod client;
pub mod constants;
pub mod error;
pub mod ffi;
pub mod health;
pub mod journal;
pub mod latency_trace;
pub mod market;
pub mod position_book;
pub mod prelude;
pub mod protocol;
pub mod reconciliation;
pub mod retry;
pub mod risk;
#[cfg(feature = "schema")]
pub mod schema;
pub mod session;
pub mod sync;
pub mod trade;
pub mod types;

pub mod transport;

#[cfg(feature = "json-audit")]
pub mod audit;

#[cfg(feature = "wal")]
pub mod wal;

#[cfg(feature = "metrics")]
pub mod telemetry;

pub mod gateway;
pub mod stream;

#[cfg(feature = "testing")]
pub mod testing;

pub use analytics::{
    DailyPnL, Drawdown, PortfolioAnalytics, PortfolioAnalyticsReport, SymbolExposure, WinRate,
};
#[cfg(feature = "json-audit")]
pub use audit::{AuditEvent, AuditLog, VerifyError};
pub use backend::{
    DryRunBackend, DryRunConfig, FillModel, ReplayBackend, ReplayInput, ReplayOrder, TradingBackend,
};
pub use client::AsyncMt5Client;
pub use client::{
    Mt5Client, Mt5Manager, TerminalConfig, TerminalHandle, TerminalId, TerminalStatus,
};
pub use constants::*;
pub use error::{classify_retcode, mt5_retcode_description, Mt5Error, Result, RetcodeClass};
pub use ffi::PROTOCOL_VERSION;
pub use gateway::{
    BlockingExecutor, Connector, FixedConnector, GatewayConfig, Mt5Gateway, Mt5GatewayHandle,
    P1Command, P2Command, P3Command,
};
pub use health::{HealthCheck, HealthReport, HealthStatus};
#[cfg(feature = "json-journal")]
pub use journal::JsonFileStore;
pub use journal::OrderStore;
pub use market::{
    BarAggregator, BarCache, BarKind, BookLevel, BookSnapshot, BookStream, CalendarEvent,
    NewsFilter, SymbolRegistry,
};
pub use position_book::{
    BookPosition, DealReason, PositionBook, PositionDeal, PositionRef, PositionState,
    PositionTransition,
};
pub use prelude::*;
pub use reconciliation::{
    BrokerSnapshot, LifecycleState, OrderEvent, OrderManager, OrderObserver, OrderSnapshot,
    ReconciliationReport, SafetyPolicy, SharedOrderManager, StrategyMagic, UnknownBlockScope,
};
pub use retry::RetryPolicy;
pub use risk::{PreTradeDecision, RiskEngine, RiskLimits};
#[cfg(feature = "schema")]
pub use schema::{json_schema_report, wire_layout_report, wire_layouts, FieldLayout, TypeLayout};
pub use session::{Mt5Session, SessionConfig};
pub use sync::LockExt;
pub use trade::{Bracket, TradeManager, TrailingStop};
pub use types::{
    calculate_sl_ticks, calculate_tp_ticks, comment_matches_client_order_id, parse_wire_id,
    price_to_ticks, ticks_to_price, truncate_utf8, wire_id, AccountInfo, AttributeMismatch, Bar,
    BookEvent, BridgeStats, CopyTicksFlags, Deal, DealEntry, EventEffect, Fill, FillingMode,
    HistoryOrder, HistoryResult, HistoryState, Level, Magic, MismatchKind, OrderCheckResult,
    OrderRequest, OrderState, OrderType, OrderTypeTime, PingResult, Points, Position, Price, Rate,
    RejectionEvidence, StreamMode, Symbol, SymbolInfo, TerminalInfo, Tick, Ticket, Timeframe,
    TrackedOrder, TradeAction, TradeEvent, TradeResult, TradeRule, TradeSide, TradeStatus,
    VersionInfo, Volume, WorkingOrder, MAX_CLIENT_ORDER_ID_BYTES, MT5_COMMENT_MAX_BYTES,
    WIRE_COMMENT_PREFIX, WIRE_ID_LEN,
};
#[cfg(all(feature = "wal", feature = "json-journal"))]
pub use wal::{migrate_json_to_wal, wal_to_json};
#[cfg(feature = "wal")]
pub use wal::{WalConfig, WalOrderStore};

pub use stream::{
    bar_end_time, stream_bars, stream_ticks, stream_ticks_with_config, BackpressurePolicy,
    BookSubscription, EventBus, SequenceTracker, StreamConfig, StreamError, TickSubscription,
    TradeSubscription,
};

#[cfg(doctest)]
doc_comment::doctest!("../README.md");
