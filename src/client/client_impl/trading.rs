use crate::error::{Mt5Error, Result};
use crate::types::*;

use super::client::Mt5Client;

impl Mt5Client {
    /// Send a trading order (Market Buy/Sell or Limit/Stop orders).
    pub fn order_send(&self, req: &OrderRequest) -> Result<TradeResult> {
        // Basic request validation only; stop-loss enforcement is delegated to
        // the EA's InpRequireStopLoss input (and to OrderManager::submit_order's
        // SafetyPolicy for managed orders). Direct clients do not add a second,
        // redundant SL gate.
        req.validate()?;
        self.direct.order_send(req)
    }

    /// Submit a trading order asynchronously.
    ///
    /// Returns the pipe `request_id` immediately once the request is transmitted
    /// to the MT5 bridge, without waiting for the broker fill. The EA submits
    /// via `OrderSendAsync`, so the EA thread is not blocked while the broker
    /// processes the request. Correlate the resulting fill out of band through
    /// the trade-event stream (for example by `client_order_id`).
    pub fn order_send_async(&self, req: &OrderRequest) -> Result<u64> {
        req.validate()?;
        self.direct.order_send_async(req)
    }

    /// Submit multiple trading orders in a single pipe round-trip.
    ///
    /// Returns one [`TradeResult`] per request in positional order. When the
    /// connected EA does not advertise `CAP_BATCH`, falls back to sequential
    /// [`order_send`](Self::order_send) calls.
    pub fn order_send_batch(&self, requests: &[OrderRequest]) -> Result<Vec<TradeResult>> {
        self.direct.order_send_batch(requests)
    }

    /// Close an existing position by its ticket number.
    pub fn order_close(&self, ticket: u64) -> Result<TradeResult> {
        self.order_close_with_magic(ticket, 0)
    }

    /// Close an existing position by ticket number, verifying that it belongs to the given magic number.
    pub fn order_close_with_magic(&self, ticket: u64, magic: u64) -> Result<TradeResult> {
        if ticket == 0 {
            return Err(Mt5Error::Other("Order ticket cannot be 0".to_string()));
        }
        self.direct.order_close_with_magic(ticket, magic)
    }

    /// Close an existing position by ticket number, specifying custom deviation and volume limits.
    pub fn order_close_with_deviation(
        &self,
        ticket: u64,
        magic: u64,
        deviation: u32,
        volume: f64,
    ) -> Result<TradeResult> {
        if ticket == 0 {
            return Err(Mt5Error::Other("Order ticket cannot be 0".to_string()));
        }
        self.direct
            .order_close_with_deviation(ticket, magic, deviation, volume)
    }

    /// Cancel an active pending order (Buy/Sell Limit or Buy/Sell Stop) by its ticket number.
    ///
    /// This is an ergonomic alias for [`order_close`](Self::order_close) specifically intended
    /// for pending orders. Under the hood, the EA detects that the ticket represents a pending order
    /// and issues an MT5 `TRADE_ACTION_REMOVE` order request.
    pub fn order_cancel(&self, ticket: u64) -> Result<TradeResult> {
        self.order_close(ticket)
    }

    /// Close an open market position by its position ticket number.
    ///
    /// This is an ergonomic counterpart to [`order_cancel`](Self::order_cancel) specifically intended
    /// for market positions. Under the hood, the EA detects that the ticket represents an open
    /// position and executes an opposing market deal (`TRADE_ACTION_DEAL`) to close it.
    pub fn close_position(&self, ticket: u64) -> Result<TradeResult> {
        self.order_close(ticket)
    }

    /// Close an open market position by its position ticket number, verifying strategy magic number ownership.
    pub fn close_position_with_magic(&self, ticket: u64, magic: u64) -> Result<TradeResult> {
        self.order_close_with_magic(ticket, magic)
    }

    /// Modify the Stop Loss and/or Take Profit of an open position or pending order.
    ///
    /// For pending orders, `price`, `expiration`, and `stoplimit` can also be changed.
    pub fn order_modify(
        &self,
        ticket: u64,
        stop_loss: Level,
        take_profit: Level,
        price: Level,
        expiration: Level,
        stoplimit: Level,
    ) -> Result<TradeResult> {
        self.order_modify_with_magic(
            ticket,
            0,
            stop_loss,
            take_profit,
            price,
            expiration,
            stoplimit,
        )
    }

    /// Modify the Stop Loss and/or Take Profit of an open position or pending order,
    /// verifying that it belongs to the given magic number.
    ///
    /// For pending orders, `price`, `expiration`, and `stoplimit` can also be changed.
    #[allow(clippy::too_many_arguments)]
    pub fn order_modify_with_magic(
        &self,
        ticket: u64,
        magic: u64,
        stop_loss: Level,
        take_profit: Level,
        price: Level,
        expiration: Level,
        stoplimit: Level,
    ) -> Result<TradeResult> {
        if ticket == 0 {
            return Err(Mt5Error::Other("Order ticket cannot be 0".to_string()));
        }
        if let Level::Set(sl) = stop_loss {
            if sl < 0.0 || sl.is_nan() || sl.is_infinite() {
                return Err(Mt5Error::Other(format!(
                    "Invalid stop loss {sl}: stop loss cannot be negative or NaN"
                )));
            }
        }
        if let Level::Set(tp) = take_profit {
            if tp < 0.0 || tp.is_nan() || tp.is_infinite() {
                return Err(Mt5Error::Other(format!(
                    "Invalid take profit {tp}: take profit cannot be negative or NaN"
                )));
            }
        }
        self.direct.order_modify_with_magic(
            ticket,
            magic,
            stop_loss,
            take_profit,
            price,
            expiration,
            stoplimit,
        )
    }

    /// Calculate the margin required for a hypothetical market order.
    ///
    /// Wraps MT5 `OrderCalcMargin` via [`DirectClient::order_calc_margin`].
    pub fn order_calc_margin(
        &self,
        side: TradeSide,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> Result<f64> {
        self.direct.order_calc_margin(side, symbol, volume, price)
    }

    /// Calculate the profit of a hypothetical market order.
    ///
    /// Wraps MT5 `OrderCalcProfit` via [`DirectClient::order_calc_profit`].
    pub fn order_calc_profit(
        &self,
        side: TradeSide,
        symbol: &str,
        volume: f64,
        open: f64,
        close: f64,
    ) -> Result<f64> {
        self.direct
            .order_calc_profit(side, symbol, volume, open, close)
    }

    /// Dry-run a hypothetical market order against the terminal's pre-trade checks.
    ///
    /// Wraps MT5 `OrderCheck` via [`DirectClient::order_check`].
    pub fn order_check(
        &self,
        side: TradeSide,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> Result<OrderCheckResult> {
        self.direct.order_check(side, symbol, volume, price)
    }

    /// Calculate the lot size for a given risk percentage and stop distance.
    ///
    /// Pure client-side position sizing: fetches [`SymbolInfo`] for `symbol`,
    /// then computes the lot size that risks `risk_percent` of `balance`
    /// against a stop `stop_distance` price units away. No trade wire command
    /// is sent (only the symbol info query).
    pub fn calculate_lot_size(
        &self,
        symbol: &str,
        risk_percent: f64,
        stop_distance: f64,
        balance: f64,
    ) -> Result<f64> {
        let info = self.direct.symbol_info(symbol)?;
        Ok(info.calculate_lot_size(risk_percent, stop_distance, balance))
    }

    /// Query the runtime kill switch status from the EA.
    ///
    /// Returns the current kill switch state, the number of orders blocked
    /// since the EA started, and the latest reason string.
    pub fn kill_switch_status(&self) -> Result<KillSwitchStatus> {
        self.direct.kill_switch_status()
    }

    /// Set the runtime kill switch state on the EA.
    ///
    /// `state` must be `KillSwitchState::Disabled`, `KillSwitchState::Enabled`,
    /// or `KillSwitchState::Tripped`. An optional `reason` string is recorded
    /// by the EA for auditing.
    pub fn kill_switch_set(&self, state: KillSwitchState, reason: &str) -> Result<()> {
        self.direct.kill_switch_set(state, reason)
    }
}
