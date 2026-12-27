use crate::error::Result;
use crate::types::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Safe client interface to the MetaTrader 5 EA named-pipe server.
///
/// `Mt5Client` manages direct Windows Named Pipe communication,
/// account querying, symbol specifications, historical data downloading,
/// and live trading.
///
/// Under the hood, all requests are sent over a Windows Named Pipe
/// (`\\.\pipe\mt5bridge` or the name configured in `MT5_PIPE_NAME`) to the
/// `mt5_bridge.mq5` Expert Advisor running inside MetaTrader 5.
///
/// Multiple concurrent `Mt5Client` instances may exist in the same process
/// (for example, via `Mt5Client::connect_with_pipe` or [`crate::Mt5Manager`]).
pub struct Mt5Client {
    pub(crate) direct: Box<super::direct::DirectClient>,
    pub(crate) symbol_cache: Arc<Mutex<HashMap<String, (SymbolInfo, Instant)>>>,
    pub(crate) symbol_cache_ttl_ns: std::sync::atomic::AtomicU64,
    pub(crate) event_bus: Arc<crate::stream::EventBus>,
    pub(crate) is_shutdown: std::sync::atomic::AtomicBool,
    pub(crate) session: Arc<Mutex<crate::session::Mt5Session>>,
    pub(crate) disconnect_tx: tokio::sync::broadcast::Sender<()>,
}

impl Mt5Client {
    /// Returns the number of legacy process-wide connection slots held (`0`).
    ///
    /// Direct named-pipe clients do not share a process-wide connection slot and
    /// support multiple concurrent connections per process.
    ///
    /// ```
    /// use mt5_bridge::Mt5Client;
    ///
    /// assert_eq!(Mt5Client::process_connection_count(), 0);
    /// ```
    pub fn process_connection_count() -> usize {
        0
    }

    /// Session tracking connectivity, subscriptions, and reconciliation state.
    pub fn session(&self) -> Arc<Mutex<crate::session::Mt5Session>> {
        Arc::clone(&self.session)
    }

    /// Register a symbol tick subscription to be preserved across reconnects.
    pub fn register_tick_subscription(&self, symbol: &str) {
        self.session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .register_tick_subscription(symbol);
    }

    /// Unregister a symbol tick subscription.
    pub fn unregister_tick_subscription(&self, symbol: &str) {
        self.session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .unregister_tick_subscription(symbol);
    }

    /// Register trade event subscription to be preserved across reconnects.
    pub fn register_trade_subscription(&self) {
        self.session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .register_trade_subscription();
    }

    /// Unregister trade event subscription.
    pub fn unregister_trade_subscription(&self) {
        self.session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .unregister_trade_subscription();
    }

    /// Register depth-of-market book subscription.
    pub fn register_book_subscription(&self, symbol: &str) {
        self.session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .register_book_subscription(symbol);
    }

    /// Unregister depth-of-market book subscription.
    pub fn unregister_book_subscription(&self, symbol: &str) {
        self.session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .unregister_book_subscription(symbol);
    }

    /// Register closed-bar subscription.
    pub fn register_bars_subscription(&self, symbol: &str, timeframe: Timeframe) {
        self.session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .register_bars_subscription(symbol, timeframe);
    }

    /// Unregister closed-bar subscription.
    pub fn unregister_bars_subscription(&self, symbol: &str, timeframe: Timeframe) {
        self.session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .unregister_bars_subscription(symbol, timeframe);
    }

    /// Send a heartbeat ping to MT5 and return the server timestamp, negotiated protocol,
    /// the EA's monotonic microsecond counter, and the measured round-trip time.
    pub fn ping(&self) -> Result<PingResult> {
        self.direct.ping()
    }

    /// Query MetaTrader 5 terminal and EA version information.
    ///
    /// Returns the terminal build number, the MQL5 / EA build number, and the
    /// EA compilation date. Useful for compatibility checks and bug reports.
    pub fn version(&self) -> Result<VersionInfo> {
        self.direct.version()
    }

    /// Query client-side bridge statistics (queue depths, drop counts, uptime, protocol version).
    ///
    /// These are local client-side metrics; they are not queried from the EA via `CMD_STATS`.
    pub fn stats(&self) -> Result<crate::types::BridgeStats> {
        Ok(self.direct.stats())
    }

    /// Subscribe to connection disconnect notifications.
    pub fn subscribe_disconnect(&self) -> tokio::sync::broadcast::Receiver<()> {
        self.disconnect_tx.subscribe()
    }

    /// Returns `true` if the client has not been shut down and its underlying
    /// transport reports an active connection.
    pub fn is_alive(&self) -> bool {
        if self.is_shutdown.load(std::sync::atomic::Ordering::SeqCst) {
            return false;
        }
        self.direct.is_alive()
    }

    /// Returns the configured pipe name for this client.
    pub fn pipe_name(&self) -> Option<&str> {
        Some(self.direct.pipe_name())
    }
}
