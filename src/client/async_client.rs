//! Async facade for [`Mt5Client`].
//!
//! Wraps each blocking sync call in [`tokio::task::spawn_blocking`] via the bounded
//! [`BlockingExecutor`], so callers can use `client.account_info().await` without
//! blocking the Tokio runtime.
//!
//! # Serialized pipe
//!
//! The underlying pipe is serialized per connection: even though this facade is
//! async, concurrent async calls are offloaded to the blocking pool and still
//! serialize on the transport's per-connection request lock. This facade improves
//! responsiveness, not throughput.

use crate::client::Mt5Client;
use crate::error::Result;
use crate::gateway::executor::BlockingExecutor;
use crate::types::{
    AccountInfo, Bar, CopyTicksFlags, Deal, HistoryOrder, KillSwitchState, KillSwitchStatus,
    OrderBookSnapshot, OrderCheckResult, OrderRequest, Rate, TerminalInfo, Tick, Timeframe,
    TradeResult, TradeSide, VersionInfo,
};
use std::sync::Arc;
use std::time::Duration;

/// Async wrapper around [`Mt5Client`] for users who want `async` APIs.
///
/// Each synchronous method is wrapped in [`tokio::task::spawn_blocking`] via a
/// bounded [`BlockingExecutor`], so calling [`AsyncMt5Client::account_info`] or
/// [`AsyncMt5Client::copy_bars`] never blocks the Tokio runtime.
///
/// # Serialized pipe
///
/// The pipe itself remains serialized per connection: all async calls serialize
/// on the transport's per-connection request lock. This facade improves
/// responsiveness, not throughput.
pub struct AsyncMt5Client {
    inner: Arc<Mt5Client>,
    pool: BlockingExecutor,
}

impl AsyncMt5Client {
    /// Connect to MetaTrader 5 using only a pipe authentication secret token
    /// (`InpPipeSecret`), wrapping [`Mt5Client::connect_with_secret`] in a
    /// blocking task.
    ///
    /// # Errors
    ///
    /// Returns an error from [`Mt5Client::connect_with_secret`] when the named pipe
    /// is unavailable or authentication fails.
    pub async fn connect_with_secret(secret: &str) -> Result<Self> {
        let pool = BlockingExecutor::default();
        let secret = secret.to_string();
        let client = pool
            .run(Duration::from_secs(30), "connect_with_secret", move || {
                Mt5Client::connect_with_secret(&secret)
            })
            .await?;
        Ok(Self {
            inner: Arc::new(client),
            pool,
        })
    }

    /// Query all completed trade deals (MT5 trade history) within `from <= time <= to`
    /// (UTC seconds).
    ///
    /// Wraps [`Mt5Client::deals`] in a blocking task.
    pub async fn deals(&self, from: i64, to: i64) -> Result<Vec<Deal>> {
        self.deals_filtered(from, to, None, None).await
    }

    /// Query completed trade deals (MT5 trade history) optionally filtered by magic number
    /// and/or symbol.
    ///
    /// Wraps [`Mt5Client::deals_filtered`] in a blocking task.
    pub async fn deals_filtered(
        &self,
        from: i64,
        to: i64,
        magic: Option<u64>,
        symbol: Option<&str>,
    ) -> Result<Vec<Deal>> {
        self.history_deals_filtered(from, to, magic, symbol, None, None)
            .await
    }

    /// Query completed trade deals optionally filtered by magic number, symbol, deal ticket,
    /// and/or position identifier.
    ///
    /// Wraps [`Mt5Client::history_deals_filtered`] in a blocking task.
    pub async fn history_deals_filtered(
        &self,
        from: i64,
        to: i64,
        magic: Option<u64>,
        symbol: Option<&str>,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> Result<Vec<Deal>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.map(str::to_string);
        self.pool
            .run(
                Duration::from_secs(120),
                "history_deals_filtered",
                move || {
                    inner.history_deals_filtered(
                        from,
                        to,
                        magic,
                        symbol.as_deref(),
                        ticket,
                        position,
                    )
                },
            )
            .await
    }

    /// Query the number of historical orders in `[from, to]` (UTC seconds).
    ///
    /// Wraps [`Mt5Client::history_orders_total`] in a blocking task.
    pub async fn history_orders_total(&self, from: i64, to: i64) -> Result<u32> {
        let inner = Arc::clone(&self.inner);
        self.pool
            .run(Duration::from_secs(10), "history_orders_total", move || {
                inner.history_orders_total(from, to)
            })
            .await
    }

    /// Query historical orders (filled, canceled, expired, or rejected) in `[from, to]`
    /// (UTC seconds).
    ///
    /// Wraps [`Mt5Client::history_orders`] in a blocking task.
    pub async fn history_orders(&self, from: i64, to: i64) -> Result<Vec<HistoryOrder>> {
        self.history_orders_filtered(from, to, None, None).await
    }

    /// Query historical orders optionally filtered by ticket and/or position identifier.
    ///
    /// Wraps [`Mt5Client::history_orders_filtered`] in a blocking task.
    pub async fn history_orders_filtered(
        &self,
        from: i64,
        to: i64,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> Result<Vec<HistoryOrder>> {
        let inner = Arc::clone(&self.inner);
        self.pool
            .run(
                Duration::from_secs(10),
                "history_orders_filtered",
                move || inner.history_orders_filtered(from, to, ticket, position),
            )
            .await
    }

    /// Query current account balance, equity, and margin information.
    ///
    /// Wraps [`Mt5Client::account_info`] in a blocking task.
    pub async fn account_info(&self) -> Result<AccountInfo> {
        let inner = Arc::clone(&self.inner);
        self.pool
            .run(Duration::from_secs(10), "account_info", move || {
                inner.account_info()
            })
            .await
    }

    /// Query MetaTrader 5 terminal status, capabilities, connectivity, and paths.
    ///
    /// Wraps [`Mt5Client::terminal_info`] in a blocking task.
    pub async fn terminal_info(&self) -> Result<TerminalInfo> {
        let inner = Arc::clone(&self.inner);
        self.pool
            .run(Duration::from_secs(10), "terminal_info", move || {
                inner.terminal_info()
            })
            .await
    }

    /// Query MetaTrader 5 terminal and EA version information.
    ///
    /// Wraps [`Mt5Client::version`] in a blocking task.
    pub async fn version(&self) -> Result<VersionInfo> {
        let inner = Arc::clone(&self.inner);
        self.pool
            .run(Duration::from_secs(10), "version", move || inner.version())
            .await
    }

    /// Fetch historical OHLCV bars for `symbol` on `timeframe` between `from` and `to`
    /// (UTC seconds).
    ///
    /// Wraps [`Mt5Client::copy_bars`] in a blocking task.
    pub async fn copy_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        from: i64,
        to: i64,
    ) -> Result<Vec<Bar>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.pool
            .run(Duration::from_secs(120), "copy_bars", move || {
                inner.copy_bars(&symbol, timeframe, from, to)
            })
            .await
    }

    /// Fetch up to `count` historical rates ending at or before `date_from`
    /// (UTC seconds), in chronological order.
    ///
    /// Wraps [`Mt5Client::copy_rates_from`] in a blocking task.
    pub async fn copy_rates_from(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        date_from: i64,
        count: usize,
    ) -> Result<Vec<Rate>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.pool
            .run(Duration::from_secs(120), "copy_rates_from", move || {
                inner.copy_rates_from(&symbol, timeframe, date_from, count)
            })
            .await
    }

    /// Fetch up to `count` historical rates starting at bar index `start_pos`
    /// (`0` = current bar, counting backwards), in chronological order.
    ///
    /// Wraps [`Mt5Client::copy_rates_from_pos`] in a blocking task.
    pub async fn copy_rates_from_pos(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        start_pos: usize,
        count: usize,
    ) -> Result<Vec<Rate>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.pool
            .run(Duration::from_secs(120), "copy_rates_from_pos", move || {
                inner.copy_rates_from_pos(&symbol, timeframe, start_pos, count)
            })
            .await
    }

    /// Fetch up to `count` historical ticks starting from `date_from` (UTC seconds),
    /// filtered by `flags`, in chronological order.
    ///
    /// Wraps [`Mt5Client::copy_ticks_from`] in a blocking task.
    pub async fn copy_ticks_from(
        &self,
        symbol: &str,
        date_from: i64,
        count: usize,
        flags: CopyTicksFlags,
    ) -> Result<Vec<Tick>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.pool
            .run(Duration::from_secs(120), "copy_ticks_from", move || {
                inner.copy_ticks_from(&symbol, date_from, count, flags)
            })
            .await
    }

    /// Fetch historical ticks within `[date_from, date_to]` (UTC seconds),
    /// filtered by `flags`, in chronological order.
    ///
    /// Wraps [`Mt5Client::copy_ticks_range`] in a blocking task.
    pub async fn copy_ticks_range(
        &self,
        symbol: &str,
        date_from: i64,
        date_to: i64,
        flags: CopyTicksFlags,
    ) -> Result<Vec<Tick>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.pool
            .run(Duration::from_secs(120), "copy_ticks_range", move || {
                inner.copy_ticks_range(&symbol, date_from, date_to, flags)
            })
            .await
    }

    /// Calculate the margin required for a hypothetical market order.
    ///
    /// Wraps [`Mt5Client::order_calc_margin`] in a blocking task.
    pub async fn order_calc_margin(
        &self,
        side: TradeSide,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> Result<f64> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.pool
            .run(Duration::from_secs(10), "order_calc_margin", move || {
                inner.order_calc_margin(side, &symbol, volume, price)
            })
            .await
    }

    /// Calculate the profit of a hypothetical market order.
    ///
    /// Wraps [`Mt5Client::order_calc_profit`] in a blocking task.
    pub async fn order_calc_profit(
        &self,
        side: TradeSide,
        symbol: &str,
        volume: f64,
        open: f64,
        close: f64,
    ) -> Result<f64> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.pool
            .run(Duration::from_secs(10), "order_calc_profit", move || {
                inner.order_calc_profit(side, &symbol, volume, open, close)
            })
            .await
    }

    /// Dry-run a hypothetical market order against the terminal's pre-trade checks.
    ///
    /// Wraps [`Mt5Client::order_check`] in a blocking task.
    pub async fn order_check(
        &self,
        side: TradeSide,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> Result<OrderCheckResult> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.pool
            .run(Duration::from_secs(10), "order_check", move || {
                inner.order_check(side, &symbol, volume, price)
            })
            .await
    }

    /// Calculate the lot size for a given risk percentage and stop distance.
    ///
    /// Wraps [`Mt5Client::calculate_lot_size`] in a blocking task.
    pub async fn calculate_lot_size(
        &self,
        symbol: &str,
        risk_percent: f64,
        stop_distance: f64,
        balance: f64,
    ) -> Result<f64> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.pool
            .run(Duration::from_secs(10), "calculate_lot_size", move || {
                inner.calculate_lot_size(&symbol, risk_percent, stop_distance, balance)
            })
            .await
    }

    /// Query the runtime kill switch status from the EA.
    ///
    /// Wraps [`Mt5Client::kill_switch_status`] in a blocking task.
    pub async fn kill_switch_status(&self) -> Result<KillSwitchStatus> {
        let inner = Arc::clone(&self.inner);
        self.pool
            .run(Duration::from_secs(10), "kill_switch_status", move || {
                inner.kill_switch_status()
            })
            .await
    }

    /// Set the runtime kill switch state on the EA.
    ///
    /// Wraps [`Mt5Client::kill_switch_set`] in a blocking task.
    pub async fn kill_switch_set(&self, state: KillSwitchState, reason: &str) -> Result<()> {
        let inner = Arc::clone(&self.inner);
        let reason = reason.to_string();
        self.pool
            .run(Duration::from_secs(10), "kill_switch_set", move || {
                inner.kill_switch_set(state, &reason)
            })
            .await
    }

    /// Query a one-shot DOM snapshot for a symbol.
    ///
    /// Wraps [`Mt5Client::book_get`] in a blocking task.
    pub async fn book_get(&self, symbol: &str) -> Result<OrderBookSnapshot> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.pool
            .run(Duration::from_secs(10), "book_get", move || {
                inner.book_get(&symbol)
            })
            .await
    }

    /// Submit multiple trading orders in a single pipe round-trip.
    ///
    /// Wraps [`Mt5Client::order_send_batch`] in a blocking task.
    pub async fn order_send_batch(&self, requests: Vec<OrderRequest>) -> Result<Vec<TradeResult>> {
        let inner = Arc::clone(&self.inner);
        self.pool
            .run(Duration::from_secs(30), "order_send_batch", move || {
                inner.order_send_batch(&requests)
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;

    #[tokio::test]
    async fn connect_with_secret_fails_without_pipe() {
        assert!(
            AsyncMt5Client::connect_with_secret("test-secret")
                .await
                .is_err(),
            "connect_with_secret must fail without a live pipe"
        );
    }
}
