use crate::error::{Mt5Error, Result};
use crate::types::order_enums::{FillingMode, OrderType, OrderTypeTime, TradeAction};
use crate::types::symbol::SymbolInfo;
use crate::types::wire_id::{
    truncate_utf8, wire_id, MAX_CLIENT_ORDER_ID_BYTES, MT5_COMMENT_MAX_BYTES, WIRE_COMMENT_PREFIX,
};
use crate::types::{Magic, Price, Symbol, Volume};
use serde::{Deserialize, Serialize};

/// Parameters for placing an order via `order_send`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrderRequest {
    pub symbol: String,
    pub order_type: OrderType,
    pub volume: f64,
    pub price: f64,
    pub stop_loss: f64,
    pub take_profit: f64,
    pub comment: String,
    pub deviation: Option<u32>,
    pub expiration: Option<i64>,
    pub magic: Option<u64>,
    pub client_order_id: Option<String>,
    /// Trigger price for stop-limit orders (0 for all other order types).
    #[serde(default)]
    pub stop_limit: f64,
    /// Caller-selected filling policy; `None` lets the EA choose per symbol.
    #[serde(default)]
    pub type_filling: Option<FillingMode>,
    /// Caller-selected lifetime policy; `None` lets the EA choose.
    #[serde(default)]
    pub type_time: Option<OrderTypeTime>,
    /// Position ticket for close-by operations.
    #[serde(default)]
    pub position: Option<u64>,
    /// Opposite position ticket for close-by operations.
    #[serde(default)]
    pub position_by: Option<u64>,
    /// Trade request action; `None` defaults to `Deal`. `CloseBy` requires
    /// both `position` and `position_by` to be set.
    #[serde(default)]
    pub trade_action: Option<TradeAction>,
}

impl OrderRequest {
    /// Create a new market Buy order request.
    pub fn buy(symbol: impl Into<String>, volume: f64) -> Self {
        Self {
            symbol: symbol.into(),
            order_type: OrderType::Buy,
            volume,
            price: 0.0,
            stop_loss: 0.0,
            take_profit: 0.0,
            comment: String::new(),
            deviation: None,
            expiration: None,
            magic: None,
            client_order_id: None,
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        }
    }

    /// Create a new market Sell order request.
    pub fn sell(symbol: impl Into<String>, volume: f64) -> Self {
        Self {
            symbol: symbol.into(),
            order_type: OrderType::Sell,
            volume,
            price: 0.0,
            stop_loss: 0.0,
            take_profit: 0.0,
            comment: String::new(),
            deviation: None,
            expiration: None,
            magic: None,
            client_order_id: None,
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        }
    }

    /// Create a new limit or pending order request.
    pub fn pending(
        symbol: impl Into<String>,
        order_type: OrderType,
        volume: f64,
        price: f64,
    ) -> Self {
        Self {
            symbol: symbol.into(),
            order_type,
            volume,
            price,
            stop_loss: 0.0,
            take_profit: 0.0,
            comment: String::new(),
            deviation: None,
            expiration: None,
            magic: None,
            client_order_id: None,
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        }
    }

    pub fn stop_loss(mut self, sl: f64) -> Self {
        self.stop_loss = sl;
        self
    }

    pub fn take_profit(mut self, tp: f64) -> Self {
        self.take_profit = tp;
        self
    }

    pub fn price(mut self, price: f64) -> Self {
        self.price = price;
        self
    }

    pub fn comment(mut self, comment: impl Into<String>) -> Self {
        self.comment = comment.into();
        self
    }

    pub fn deviation(mut self, deviation: u32) -> Self {
        self.deviation = Some(deviation);
        self
    }

    pub fn expiration(mut self, expiration: i64) -> Self {
        self.expiration = Some(expiration);
        self
    }

    pub fn magic(mut self, magic: u64) -> Self {
        self.magic = Some(magic);
        self
    }

    pub fn client_order_id(mut self, id: impl Into<String>) -> Self {
        self.client_order_id = Some(id.into());
        self
    }

    pub fn stop_limit(mut self, stop_limit: f64) -> Self {
        self.stop_limit = stop_limit;
        self
    }

    pub fn type_filling(mut self, mode: FillingMode) -> Self {
        self.type_filling = Some(mode);
        self
    }

    pub fn type_time(mut self, mode: OrderTypeTime) -> Self {
        self.type_time = Some(mode);
        self
    }

    pub fn position(mut self, position: u64) -> Self {
        self.position = Some(position);
        self
    }

    pub fn position_by(mut self, position_by: u64) -> Self {
        self.position_by = Some(position_by);
        self
    }

    pub fn trade_action(mut self, action: TradeAction) -> Self {
        self.trade_action = Some(action);
        self
    }

    // ---- Typed constructors (alongside the primitive API) ----

    /// Create a new market Buy order request with typed units.
    pub fn buy_typed(symbol: impl Into<Symbol>, volume: Volume) -> Self {
        Self {
            symbol: symbol.into().into_inner(),
            order_type: OrderType::Buy,
            volume: volume.into_inner(),
            price: 0.0,
            stop_loss: 0.0,
            take_profit: 0.0,
            comment: String::new(),
            deviation: None,
            expiration: None,
            magic: None,
            client_order_id: None,
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        }
    }

    /// Create a new market Sell order request with typed units.
    pub fn sell_typed(symbol: impl Into<Symbol>, volume: Volume) -> Self {
        Self {
            symbol: symbol.into().into_inner(),
            order_type: OrderType::Sell,
            volume: volume.into_inner(),
            price: 0.0,
            stop_loss: 0.0,
            take_profit: 0.0,
            comment: String::new(),
            deviation: None,
            expiration: None,
            magic: None,
            client_order_id: None,
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        }
    }

    /// Create a new limit or pending order request with typed units.
    pub fn pending_typed(
        symbol: impl Into<Symbol>,
        order_type: OrderType,
        volume: Volume,
        price: Price,
    ) -> Self {
        Self {
            symbol: symbol.into().into_inner(),
            order_type,
            volume: volume.into_inner(),
            price: price.into_inner(),
            stop_loss: 0.0,
            take_profit: 0.0,
            comment: String::new(),
            deviation: None,
            expiration: None,
            magic: None,
            client_order_id: None,
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        }
    }

    // ---- Typed field mutators (alongside the primitive API) ----

    pub fn symbol_typed(mut self, symbol: Symbol) -> Self {
        self.symbol = symbol.into_inner();
        self
    }

    pub fn volume_typed(mut self, volume: Volume) -> Self {
        self.volume = volume.into_inner();
        self
    }

    pub fn price_typed(mut self, price: Price) -> Self {
        self.price = price.into_inner();
        self
    }

    pub fn stop_loss_typed(mut self, stop_loss: Price) -> Self {
        self.stop_loss = stop_loss.into_inner();
        self
    }

    pub fn take_profit_typed(mut self, take_profit: Price) -> Self {
        self.take_profit = take_profit.into_inner();
        self
    }

    pub fn magic_typed(mut self, magic: Magic) -> Self {
        self.magic = Some(magic.into_inner());
        self
    }

    // ---- Typed field accessors (alongside the public primitive fields) ----

    pub fn symbol_typed_get(&self) -> Symbol {
        Symbol::from(self.symbol.clone())
    }

    pub fn volume_typed_get(&self) -> Volume {
        Volume(self.volume)
    }

    pub fn price_typed_get(&self) -> Price {
        Price(self.price)
    }

    pub fn stop_loss_typed_get(&self) -> Price {
        Price(self.stop_loss)
    }

    pub fn take_profit_typed_get(&self) -> Price {
        Price(self.take_profit)
    }

    pub fn magic_typed_get(&self) -> Option<Magic> {
        self.magic.map(Magic)
    }

    // ---- Builder API ----

    /// Create a builder for a new market Buy order request.
    ///
    /// Chain configuration methods and call [`build`](OrderRequestBuilder::build)
    /// to produce a validated [`OrderRequest`].
    pub fn market_buy(symbol: impl Into<String>, volume: Volume) -> OrderRequestBuilder {
        OrderRequestBuilder {
            symbol: symbol.into(),
            order_type: OrderType::Buy,
            volume: volume.into_inner(),
            price: 0.0,
            stop_loss: 0.0,
            take_profit: 0.0,
            comment: String::new(),
            deviation: None,
            expiration: None,
            magic: None,
            client_order_id: None,
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        }
    }

    /// Create a builder for a new market Sell order request.
    ///
    /// Chain configuration methods and call [`build`](OrderRequestBuilder::build)
    /// to produce a validated [`OrderRequest`].
    pub fn market_sell(symbol: impl Into<String>, volume: Volume) -> OrderRequestBuilder {
        OrderRequestBuilder {
            symbol: symbol.into(),
            order_type: OrderType::Sell,
            volume: volume.into_inner(),
            price: 0.0,
            stop_loss: 0.0,
            take_profit: 0.0,
            comment: String::new(),
            deviation: None,
            expiration: None,
            magic: None,
            client_order_id: None,
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        }
    }
}

/// Builder for constructing an [`OrderRequest`] with validation on `build()`.
///
/// Start with [`OrderRequest::market_buy`] or [`OrderRequest::market_sell`],
/// chain configuration methods, then call [`build`](Self::build) which runs
/// [`OrderRequest::validate`] before returning the request.
///
/// ```rust
/// use mt5_bridge::{OrderRequest, Price, Volume};
///
/// let req = OrderRequest::market_buy("EURUSD", Volume::lots(0.10))
///     .stop_loss(Price(1.0800))
///     .take_profit(Price(1.0900))
///     .deviation(20)
///     .comment("breakout")
///     .client_order_id("eurusd-breakout-001")
///     .build()
///     .expect("valid order request");
/// assert_eq!(req.symbol, "EURUSD");
/// assert_eq!(req.volume, 0.10);
/// assert_eq!(req.stop_loss, 1.0800);
/// assert_eq!(req.take_profit, 1.0900);
/// assert_eq!(req.deviation, Some(20));
/// assert_eq!(req.comment, "breakout");
/// assert_eq!(req.client_order_id.as_deref(), Some("eurusd-breakout-001"));
/// ```
#[derive(Debug, Clone)]
pub struct OrderRequestBuilder {
    symbol: String,
    order_type: OrderType,
    volume: f64,
    price: f64,
    stop_loss: f64,
    take_profit: f64,
    comment: String,
    deviation: Option<u32>,
    expiration: Option<i64>,
    magic: Option<u64>,
    client_order_id: Option<String>,
    stop_limit: f64,
    type_filling: Option<FillingMode>,
    type_time: Option<OrderTypeTime>,
    position: Option<u64>,
    position_by: Option<u64>,
    trade_action: Option<TradeAction>,
}

impl OrderRequestBuilder {
    /// Create a builder for a pending (limit/stop) order request.
    pub fn pending(
        symbol: impl Into<String>,
        order_type: OrderType,
        volume: Volume,
        price: Price,
    ) -> Self {
        Self {
            symbol: symbol.into(),
            order_type,
            volume: volume.into_inner(),
            price: price.into_inner(),
            stop_loss: 0.0,
            take_profit: 0.0,
            comment: String::new(),
            deviation: None,
            expiration: None,
            magic: None,
            client_order_id: None,
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        }
    }

    /// Set the stop loss price.
    pub fn stop_loss(mut self, sl: Price) -> Self {
        self.stop_loss = sl.into_inner();
        self
    }

    /// Set the take profit price.
    pub fn take_profit(mut self, tp: Price) -> Self {
        self.take_profit = tp.into_inner();
        self
    }

    /// Set the order price (for pending orders).
    pub fn price(mut self, price: Price) -> Self {
        self.price = price.into_inner();
        self
    }

    /// Set the maximum deviation in points.
    pub fn deviation(mut self, deviation: u32) -> Self {
        self.deviation = Some(deviation);
        self
    }

    /// Set the order expiration (epoch milliseconds).
    pub fn expiration(mut self, expiration: i64) -> Self {
        self.expiration = Some(expiration);
        self
    }

    /// Set the EA magic number.
    pub fn magic(mut self, magic: Magic) -> Self {
        self.magic = Some(magic.into_inner());
        self
    }

    /// Set the order comment.
    pub fn comment(mut self, comment: impl Into<String>) -> Self {
        self.comment = comment.into();
        self
    }

    /// Set the client order ID.
    pub fn client_order_id(mut self, id: impl Into<String>) -> Self {
        self.client_order_id = Some(id.into());
        self
    }

    pub fn stop_limit(mut self, stop_limit: f64) -> Self {
        self.stop_limit = stop_limit;
        self
    }

    pub fn type_filling(mut self, mode: FillingMode) -> Self {
        self.type_filling = Some(mode);
        self
    }

    pub fn type_time(mut self, mode: OrderTypeTime) -> Self {
        self.type_time = Some(mode);
        self
    }

    pub fn position(mut self, position: u64) -> Self {
        self.position = Some(position);
        self
    }

    pub fn position_by(mut self, position_by: u64) -> Self {
        self.position_by = Some(position_by);
        self
    }

    pub fn trade_action(mut self, action: TradeAction) -> Self {
        self.trade_action = Some(action);
        self
    }

    /// Build the [`OrderRequest`], running validation first.
    ///
    /// Returns an error if the request fails [`OrderRequest::validate`]
    /// (e.g. empty symbol, invalid volume, non-finite prices).
    pub fn build(self) -> Result<OrderRequest, Mt5Error> {
        let req = OrderRequest {
            symbol: self.symbol,
            order_type: self.order_type,
            volume: self.volume,
            price: self.price,
            stop_loss: self.stop_loss,
            take_profit: self.take_profit,
            comment: self.comment,
            deviation: self.deviation,
            expiration: self.expiration,
            magic: self.magic,
            client_order_id: self.client_order_id,
            stop_limit: self.stop_limit,
            type_filling: self.type_filling,
            type_time: self.type_time,
            position: self.position,
            position_by: self.position_by,
            trade_action: self.trade_action,
        };
        req.validate()?;
        Ok(req)
    }
}
impl OrderRequest {
    /// Formats the effective MT5 wire comment, embedding the order's identity if present.
    ///
    /// With a `client_order_id` the result is `cid:<wire_id>` or `cid:<wire_id>:<comment>`,
    /// where `<wire_id>` is the fixed-width hash from [`wire_id`] — **not** a prefix of the
    /// raw ID — so two different client order IDs can never be truncated into the same wire
    /// identity. The whole string is capped at [`MT5_COMMENT_MAX_BYTES`] bytes; only the
    /// free-text `comment` part is ever shortened, and always on a UTF-8 character boundary,
    /// so this function cannot panic on non-ASCII input.
    pub fn effective_comment(&self) -> String {
        let full = match &self.client_order_id {
            Some(cid) if !cid.is_empty() => {
                let token = wire_id(cid);
                if self.comment.is_empty() {
                    format!("{WIRE_COMMENT_PREFIX}{token}")
                } else {
                    format!("{WIRE_COMMENT_PREFIX}{token}:{}", self.comment)
                }
            }
            _ => self.comment.clone(),
        };
        truncate_utf8(&full, MT5_COMMENT_MAX_BYTES).to_string()
    }

    /// Validates the order request parameters before submitting to the MT5 bridge.
    pub fn validate(&self) -> Result<(), Mt5Error> {
        if let Some(cid) = &self.client_order_id {
            if cid.trim().is_empty() {
                return Err(Mt5Error::Other(
                    "client_order_id must not be empty or whitespace-only".to_string(),
                ));
            }
            if cid.len() > MAX_CLIENT_ORDER_ID_BYTES {
                return Err(Mt5Error::Other(format!(
                    "client_order_id is {} bytes; maximum is {MAX_CLIENT_ORDER_ID_BYTES}",
                    cid.len()
                )));
            }
            if cid.chars().any(char::is_control) {
                return Err(Mt5Error::Other(
                    "client_order_id must not contain control characters".to_string(),
                ));
            }
        }
        if self.comment.chars().any(char::is_control) {
            return Err(Mt5Error::Other(
                "order comment must not contain control characters".to_string(),
            ));
        }
        if self.client_order_id.is_none() && self.comment.starts_with(WIRE_COMMENT_PREFIX) {
            return Err(Mt5Error::Other(format!(
                "comment prefix '{WIRE_COMMENT_PREFIX}' is reserved for client order ID tracking"
            )));
        }
        if self.symbol.trim().is_empty() {
            return Err(Mt5Error::Other(
                "OrderRequest symbol cannot be empty".to_string(),
            ));
        }
        if self.volume <= 0.0 || self.volume.is_nan() || self.volume.is_infinite() {
            return Err(Mt5Error::Other(format!(
                "Invalid order volume {}: volume must be a positive finite number",
                self.volume
            )));
        }
        if self.price < 0.0 || self.price.is_nan() || self.price.is_infinite() {
            return Err(Mt5Error::Other(format!(
                "Invalid order price {}: price cannot be negative or NaN",
                self.price
            )));
        }
        if self.stop_loss < 0.0 || self.stop_loss.is_nan() || self.stop_loss.is_infinite() {
            return Err(Mt5Error::Other(format!(
                "Invalid stop loss {}: stop loss cannot be negative or NaN",
                self.stop_loss
            )));
        }
        if self.take_profit < 0.0 || self.take_profit.is_nan() || self.take_profit.is_infinite() {
            return Err(Mt5Error::Other(format!(
                "Invalid take profit {}: take profit cannot be negative or NaN",
                self.take_profit
            )));
        }
        if self.stop_limit < 0.0 || self.stop_limit.is_nan() || self.stop_limit.is_infinite() {
            return Err(Mt5Error::Other(format!(
                "Invalid stop limit {}: stop limit cannot be negative or NaN",
                self.stop_limit
            )));
        }
        if self.price > 0.0 && !self.order_type.is_pending() {
            match self.order_type {
                OrderType::Buy => {
                    if self.stop_loss > 0.0 && self.stop_loss >= self.price {
                        return Err(Mt5Error::Other(format!(
                            "Invalid stop loss {}: for a Buy order SL must be below entry price {}",
                            self.stop_loss, self.price
                        )));
                    }
                    if self.take_profit > 0.0 && self.take_profit <= self.price {
                        return Err(Mt5Error::Other(format!(
                            "Invalid take profit {}: for a Buy order TP must be above entry price {}",
                            self.take_profit, self.price
                        )));
                    }
                }
                OrderType::Sell => {
                    if self.stop_loss > 0.0 && self.stop_loss <= self.price {
                        return Err(Mt5Error::Other(format!(
                            "Invalid stop loss {}: for a Sell order SL must be above entry price {}",
                            self.stop_loss, self.price
                        )));
                    }
                    if self.take_profit > 0.0 && self.take_profit >= self.price {
                        return Err(Mt5Error::Other(format!(
                            "Invalid take profit {}: for a Sell order TP must be below entry price {}",
                            self.take_profit, self.price
                        )));
                    }
                }
                _ => {}
            }
        }
        if matches!(
            self.order_type,
            OrderType::BuyStopLimit | OrderType::SellStopLimit
        ) && self.stop_limit <= 0.0
        {
            return Err(Mt5Error::Other(format!(
                "Stop-limit order requires a positive stop limit price (got {})",
                self.stop_limit
            )));
        }
        if matches!(
            self.type_time,
            Some(OrderTypeTime::Specified | OrderTypeTime::SpecifiedDay)
        ) {
            match self.expiration {
                Some(exp) if exp > 0 => {}
                _ => {
                    return Err(Mt5Error::Other(
                        "Specified order expiration requires a positive expiration timestamp"
                            .to_string(),
                    ))
                }
            }
        }
        if matches!(self.trade_action, Some(TradeAction::CloseBy)) {
            match (self.position, self.position_by) {
                (Some(p), Some(pb)) if p > 0 && pb > 0 => {}
                _ => {
                    return Err(Mt5Error::Other(
                        "Close-By order requires both position and position_by to be set"
                            .to_string(),
                    ))
                }
            }
        }
        Ok(())
    }

    /// Additional checks that apply to an order **on its way to the venue**, used by
    /// [`crate::OrderManager::submit_order`] when [`crate::SafetyPolicy::require_stop_loss`] is set.
    ///
    /// A stop loss is mandatory: `0.0` is the "no stop" sentinel the terminal
    /// understands, so an order with it would be placed unprotected. The
    /// Expert Advisor rejects such orders too (`InpRequireStopLoss`), but the check
    /// belongs here as well — one layer before the wire.
    pub fn validate_for_submit(&self) -> Result<(), Mt5Error> {
        self.validate_for_submit_with_policy(true)
    }

    /// Submit-time validation with a configurable stop-loss requirement.
    ///
    /// `require_stop_loss = false` permits protective-stop-free orders when the
    /// EA policy allows it; all other request validation still applies.
    pub fn validate_for_submit_with_policy(&self, require_stop_loss: bool) -> Result<(), Mt5Error> {
        self.validate()?;
        if require_stop_loss && self.stop_loss <= 0.0 {
            return Err(Mt5Error::Other(format!(
                "Invalid stop loss {}: a stop loss is required for every order",
                self.stop_loss
            )));
        }
        Ok(())
    }

    /// Deterministic canonical fingerprint of every execution-relevant field.
    ///
    /// Two requests with the same fingerprint are equivalent for idempotency
    /// and reconciliation comparisons. The decimal formatting is fixed so the
    /// same string can be reproduced by the EA-side cache validation.
    ///
    /// The fingerprint uses the raw `comment` field rather than [`Self::effective_comment`]
    /// because `client_order_id` is the idempotency lookup key (compared separately
    /// before the fingerprint check) and must not influence the fingerprint itself.
    pub fn canonical_fingerprint(&self) -> String {
        format!(
            "v1|symbol={}|type={}|volume={:.8}|price={:.8}|sl={:.8}|tp={:.8}|stop_limit={:.8}|comment={}|deviation={}|expiration={}|magic={}|filling={}|time={}|position={}|position_by={}|trade_action={}",
            self.symbol.to_ascii_uppercase(),
            self.order_type as i32,
            self.volume,
            self.price,
            self.stop_loss,
            self.take_profit,
            self.stop_limit,
            self.comment,
            self.deviation.unwrap_or(10),
            self.expiration.unwrap_or(0),
            self.magic.unwrap_or(0),
            self.type_filling.map_or(0, |m| m.wire_code()),
            self.type_time.map_or(0, |m| m.wire_code()),
            self.position.unwrap_or(0),
            self.position_by.unwrap_or(0),
            self.trade_action.map_or(0, |a| a.wire_code()),
        )
    }

    /// Validates the order request against live symbol specifications:
    /// minimum/maximum lot sizes, lot step alignment, and tick size alignment.
    pub fn validate_with_symbol(&self, info: &SymbolInfo) -> Result<(), Mt5Error> {
        self.validate()?;
        if !info.is_valid_lot(self.volume) {
            return Err(Mt5Error::Other(format!(
                "Order volume {} does not satisfy symbol {} lot constraints (min={}, max={}, step={})",
                self.volume, self.symbol, info.volume_min, info.volume_max, info.volume_step
            )));
        }
        if info.trade_tick_size > 0.0 {
            if self.price > 0.0 {
                let steps = self.price / info.trade_tick_size;
                if (steps - steps.round()).abs() > 1e-4 {
                    return Err(Mt5Error::Other(format!(
                        "Order price {} is not aligned to tick size {}",
                        self.price, info.trade_tick_size
                    )));
                }
            }
            if self.stop_loss > 0.0 {
                let steps = self.stop_loss / info.trade_tick_size;
                if (steps - steps.round()).abs() > 1e-4 {
                    return Err(Mt5Error::Other(format!(
                        "Stop loss {} is not aligned to tick size {}",
                        self.stop_loss, info.trade_tick_size
                    )));
                }
            }
            if self.take_profit > 0.0 {
                let steps = self.take_profit / info.trade_tick_size;
                if (steps - steps.round()).abs() > 1e-4 {
                    return Err(Mt5Error::Other(format!(
                        "Take profit {} is not aligned to tick size {}",
                        self.take_profit, info.trade_tick_size
                    )));
                }
            }
            if self.stop_limit > 0.0 {
                let steps = self.stop_limit / info.trade_tick_size;
                if (steps - steps.round()).abs() > 1e-4 {
                    return Err(Mt5Error::Other(format!(
                        "Stop limit {} is not aligned to tick size {}",
                        self.stop_limit, info.trade_tick_size
                    )));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_for_submit_with_policy_allows_no_sl_when_opted_out() {
        let req = OrderRequest::buy("EURUSD", 0.1); // stop_loss = 0.0
        assert!(req.validate_for_submit_with_policy(false).is_ok());
    }

    #[test]
    fn validate_for_submit_with_policy_rejects_no_sl_when_required() {
        let req = OrderRequest::buy("EURUSD", 0.1); // stop_loss = 0.0
        let err = req.validate_for_submit_with_policy(true).unwrap_err();
        assert!(
            err.to_string().contains("stop loss is required"),
            "error should mention stop loss: {err}"
        );
    }

    #[test]
    fn validate_for_submit_with_policy_accepts_sl_when_required() {
        let req = OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0800);
        assert!(req.validate_for_submit_with_policy(true).is_ok());
    }

    #[test]
    fn validate_for_submit_rejects_no_sl_by_default() {
        let req = OrderRequest::buy("EURUSD", 0.1); // stop_loss = 0.0
        let err = req.validate_for_submit().unwrap_err();
        assert!(
            err.to_string().contains("stop loss is required"),
            "error should mention stop loss: {err}"
        );
    }

    // --- Stop loss / take profit must be on the correct side of entry price ---

    #[test]
    fn validate_rejects_buy_sl_at_or_above_price() {
        let req = OrderRequest::buy("EURUSD", 0.1)
            .price(1.0800)
            .stop_loss(1.0800);
        let err = req.validate().unwrap_err();
        assert!(
            err.to_string().contains("SL must be below entry price"),
            "error should mention SL below price: {err}"
        );
    }

    #[test]
    fn validate_rejects_buy_sl_above_price() {
        let req = OrderRequest::buy("EURUSD", 0.1)
            .price(1.0800)
            .stop_loss(1.0850);
        let err = req.validate().unwrap_err();
        assert!(
            err.to_string().contains("SL must be below entry price"),
            "error should mention SL below price: {err}"
        );
    }

    #[test]
    fn validate_accepts_buy_sl_below_price() {
        let req = OrderRequest::buy("EURUSD", 0.1)
            .price(1.0800)
            .stop_loss(1.0750);
        assert!(req.validate().is_ok());
    }

    #[test]
    fn validate_rejects_buy_tp_at_or_below_price() {
        let req = OrderRequest::buy("EURUSD", 0.1)
            .price(1.0800)
            .take_profit(1.0800);
        let err = req.validate().unwrap_err();
        assert!(
            err.to_string().contains("TP must be above entry price"),
            "error should mention TP above price: {err}"
        );
    }

    #[test]
    fn validate_accepts_buy_tp_above_price() {
        let req = OrderRequest::buy("EURUSD", 0.1)
            .price(1.0800)
            .take_profit(1.0850);
        assert!(req.validate().is_ok());
    }

    #[test]
    fn validate_rejects_sell_sl_at_or_below_price() {
        let req = OrderRequest::sell("EURUSD", 0.1)
            .price(1.0800)
            .stop_loss(1.0800);
        let err = req.validate().unwrap_err();
        assert!(
            err.to_string().contains("SL must be above entry price"),
            "error should mention SL above price: {err}"
        );
    }

    #[test]
    fn validate_rejects_sell_sl_below_price() {
        let req = OrderRequest::sell("EURUSD", 0.1)
            .price(1.0800)
            .stop_loss(1.0750);
        let err = req.validate().unwrap_err();
        assert!(
            err.to_string().contains("SL must be above entry price"),
            "error should mention SL above price: {err}"
        );
    }

    #[test]
    fn validate_accepts_sell_sl_above_price() {
        let req = OrderRequest::sell("EURUSD", 0.1)
            .price(1.0800)
            .stop_loss(1.0850);
        assert!(req.validate().is_ok());
    }

    #[test]
    fn validate_rejects_sell_tp_at_or_above_price() {
        let req = OrderRequest::sell("EURUSD", 0.1)
            .price(1.0800)
            .take_profit(1.0800);
        let err = req.validate().unwrap_err();
        assert!(
            err.to_string().contains("TP must be below entry price"),
            "error should mention TP below price: {err}"
        );
    }

    #[test]
    fn validate_accepts_sell_tp_below_price() {
        let req = OrderRequest::sell("EURUSD", 0.1)
            .price(1.0800)
            .take_profit(1.0750);
        assert!(req.validate().is_ok());
    }

    #[test]
    fn validate_skips_sl_tp_side_check_for_pending_orders() {
        // BuyLimit: SL/TP side checks don't apply to pending orders.
        // OrderType is set in constructor, so we construct directly:
        let req = OrderRequest {
            symbol: "EURUSD".into(),
            order_type: OrderType::BuyLimit,
            volume: 0.1,
            price: 1.0800,
            stop_loss: 1.0800,
            take_profit: 1.0800,
            comment: String::new(),
            deviation: None,
            expiration: None,
            magic: None,
            client_order_id: None,
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        };
        assert!(req.validate().is_ok());
    }

    #[test]
    fn validate_skips_sl_tp_side_check_when_price_zero() {
        // price = 0 means no side check (e.g. market order where EA sets price)
        let req = OrderRequest::buy("EURUSD", 0.1)
            .stop_loss(1.0800)
            .take_profit(1.0800);
        assert!(req.validate().is_ok());
    }

    #[test]
    fn validate_ignores_sl_zero_for_side_check() {
        // sl = 0 means "no stop" — side check is skipped
        let req = OrderRequest::buy("EURUSD", 0.1)
            .price(1.0800)
            .stop_loss(0.0);
        assert!(req.validate().is_ok());
    }

    #[test]
    fn validate_ignores_tp_zero_for_side_check() {
        // tp = 0 means "no take profit" — side check is skipped
        let req = OrderRequest::buy("EURUSD", 0.1)
            .price(1.0800)
            .take_profit(0.0);
        assert!(req.validate().is_ok());
    }
}
