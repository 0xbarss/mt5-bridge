//! Python bindings for [`DryRunBackend`] and [`ReplayBackend`] — paper trading
//! and replay backends that implement [`TradingBackend`] without touching MT5.

use mt5_bridge::backend::{
    DryRunBackend, DryRunConfig, FillModel, ReplayBackend, ReplayInput, ReplayOrder, TradingBackend,
};
use mt5_bridge::types::{
    AccountInfo, Deal, Level, OrderRequest, OrderType, Position, TradeResult, WorkingOrder,
};
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::constants::{
    order_type_name, parse_filling_mode, parse_order_type, parse_trade_action, parse_type_time,
    PyFillingModeArg, PyOrderTypeArg, PyOrderTypeTimeArg, PyTradeActionArg,
};
use crate::errors::to_py_err;
use crate::{parse_level, PyAccountInfo, PyDeal, PyPosition, PyTradeResult, PyWorkingOrder};

// ---------------------------------------------------------------------------
// FillModel
// ---------------------------------------------------------------------------

/// Fill model used by [`DryRunBackend`] to decide when an order fills.
#[pyclass(name = "FillModel", eq, eq_int, from_py_object)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PyFillModel {
    /// Fill immediately on submission at the configured fill price.
    #[default]
    Immediate = 0,
    /// Fill at the next tick/bar that moves the price through the stop level.
    NextTick = 1,
    /// Fill when a bar closes at or beyond the stop level.
    BarClose = 2,
}

impl From<PyFillModel> for FillModel {
    fn from(p: PyFillModel) -> Self {
        match p {
            PyFillModel::Immediate => FillModel::Immediate,
            PyFillModel::NextTick => FillModel::NextTick,
            PyFillModel::BarClose => FillModel::BarClose,
        }
    }
}

impl From<FillModel> for PyFillModel {
    fn from(f: FillModel) -> Self {
        match f {
            FillModel::Immediate => PyFillModel::Immediate,
            FillModel::NextTick => PyFillModel::NextTick,
            FillModel::BarClose => PyFillModel::BarClose,
        }
    }
}

impl std::fmt::Display for PyFillModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PyFillModel::Immediate => write!(f, "Immediate"),
            PyFillModel::NextTick => write!(f, "NextTick"),
            PyFillModel::BarClose => write!(f, "BarClose"),
        }
    }
}

#[pymethods]
impl PyFillModel {
    fn __repr__(&self) -> String {
        format!("FillModel.{}", self)
    }
}

// ---------------------------------------------------------------------------
// DryRunConfig
// ---------------------------------------------------------------------------

/// Configuration for [`DryRunBackend`].
#[pyclass(name = "DryRunConfig", from_py_object)]
#[derive(Debug, Clone)]
pub struct PyDryRunConfig {
    /// How synthetic fills are triggered.
    #[pyo3(get, set)]
    pub fill_model: PyFillModel,
    /// Starting account balance (deposit currency).
    #[pyo3(get, set)]
    pub initial_balance: f64,
    /// Price slippage applied to fills (price units), default 0.
    #[pyo3(get, set)]
    pub slippage_bps: f64,
    /// Price used to fill market orders when `fill_model` is `Immediate`.
    #[pyo3(get, set)]
    pub default_fill_price: f64,
}

impl Default for PyDryRunConfig {
    fn default() -> Self {
        Self {
            fill_model: PyFillModel::Immediate,
            initial_balance: 10_000.0,
            slippage_bps: 0.0,
            default_fill_price: 1.0,
        }
    }
}

impl From<PyDryRunConfig> for DryRunConfig {
    fn from(p: PyDryRunConfig) -> Self {
        Self {
            fill_model: p.fill_model.into(),
            initial_balance: p.initial_balance,
            slippage_bps: p.slippage_bps,
            default_fill_price: p.default_fill_price,
        }
    }
}

#[pymethods]
impl PyDryRunConfig {
    #[new]
    #[pyo3(signature = (
        fill_model=PyFillModel::Immediate,
        initial_balance=10_000.0,
        slippage_bps=0.0,
        default_fill_price=1.0,
    ))]
    fn new(
        fill_model: PyFillModel,
        initial_balance: f64,
        slippage_bps: f64,
        default_fill_price: f64,
    ) -> Self {
        Self {
            fill_model,
            initial_balance,
            slippage_bps,
            default_fill_price,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "DryRunConfig(fill_model={}, initial_balance={}, slippage_bps={}, default_fill_price={})",
            self.fill_model, self.initial_balance, self.slippage_bps, self.default_fill_price
        )
    }
}

// ---------------------------------------------------------------------------
// DryRunBackend
// ---------------------------------------------------------------------------

/// Synthetic (dry-run) backend: in-memory positions, working orders, and deals.
///
/// Submits are journaled locally, never transmitted to MT5. Market orders fill
/// immediately (or per `fill_model`) against a synthetic price stream you drive
/// via `tick` / `bar` updates. Never places real orders.
#[pyclass(name = "DryRunBackend")]
pub struct PyDryRunBackend {
    inner: DryRunBackend,
}

#[pymethods]
impl PyDryRunBackend {
    #[new]
    #[pyo3(signature = (config=None))]
    fn new(config: Option<PyDryRunConfig>) -> Self {
        Self {
            inner: DryRunBackend::new(config.unwrap_or_default().into()),
        }
    }

    /// Inject a synthetic tick (bid/ask) for `symbol`, which may trigger
    /// pending-order fills under the `NextTick` fill model.
    fn tick(&self, symbol: &str, bid: f64, ask: f64) {
        self.inner.tick(symbol, bid, ask);
    }

    /// Inject a synthetic closed bar for `symbol`; fills pending orders whose
    /// stop level was touched at bar close under the `BarClose` fill model.
    fn bar(&self, symbol: &str, close: f64) {
        self.inner.bar(symbol, close);
    }

    /// Latest synthetic price for `symbol`, if a tick or bar has been injected.
    /// Returns `(bid, ask)` or `None`.
    fn price(&self, symbol: &str) -> Option<(f64, f64)> {
        self.inner.price(symbol)
    }

    /// Synthetic account snapshot.
    fn account(&self, py: Python<'_>) -> PyResult<Py<PyAccountInfo>> {
        let info: AccountInfo = py.detach(|| self.inner.account_info().map_err(to_py_err))?;
        Ok(PyAccountInfo::from(info).into_pyobject(py)?.unbind())
    }

    /// All synthetic positions.
    fn positions(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        let positions: Vec<Position> =
            py.detach(|| self.inner.positions_filtered(None, None).map_err(to_py_err))?;
        let items: Vec<Py<PyPosition>> = positions
            .into_iter()
            .map(|p| PyPosition::from(p).into_pyobject(py).map(|o| o.unbind()))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, items)?.unbind())
    }

    /// All synthetic working (pending) orders.
    fn pending_orders(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        let orders: Vec<WorkingOrder> = py.detach(|| {
            self.inner
                .pending_orders_filtered(None, None)
                .map_err(to_py_err)
        })?;
        let items: Vec<Py<PyWorkingOrder>> = orders
            .into_iter()
            .map(|o| {
                PyWorkingOrder::from(o)
                    .into_pyobject(py)
                    .map(|o| o.unbind())
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, items)?.unbind())
    }

    /// All synthetic completed deals.
    fn deals(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        let deals: Vec<Deal> = py.detach(|| {
            self.inner
                .deals_filtered(0, 0, None, None)
                .map_err(to_py_err)
        })?;
        let items: Vec<Py<PyDeal>> = deals
            .into_iter()
            .map(|d| PyDeal::from(d).into_pyobject(py).map(|o| o.unbind()))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, items)?.unbind())
    }

    /// Raw order send directly to the dry-run backend (no broker).
    ///
    /// Market orders fill immediately at the configured price. Pending orders
    /// stay working until a tick/bar drives the price through the level.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (symbol, order_type, volume, price=0.0, sl=0.0, tp=0.0, comment="", magic=None, client_order_id=None, type_filling=None, stop_limit=0.0, type_time=None, position=None, position_by=None, trade_action=None))]
    fn order_send<'py>(
        &self,
        py: Python<'py>,
        symbol: &str,
        order_type: PyOrderTypeArg,
        volume: f64,
        price: f64,
        sl: f64,
        tp: f64,
        comment: &str,
        magic: Option<u64>,
        client_order_id: Option<String>,
        type_filling: Option<PyFillingModeArg>,
        stop_limit: f64,
        type_time: Option<PyOrderTypeTimeArg>,
        position: Option<u64>,
        position_by: Option<u64>,
        trade_action: Option<PyTradeActionArg>,
    ) -> PyResult<Py<PyTradeResult>> {
        let ot = parse_order_type(order_type)?;
        let filling = type_filling.map(parse_filling_mode).transpose()?;
        let time_policy = type_time.map(parse_type_time).transpose()?;
        let action_policy = trade_action.map(parse_trade_action).transpose()?;
        let req = OrderRequest {
            symbol: symbol.to_string(),
            order_type: ot,
            volume,
            price,
            stop_loss: sl,
            take_profit: tp,
            comment: comment.to_string(),
            deviation: None,
            expiration: None,
            magic,
            client_order_id,
            stop_limit,
            type_filling: filling,
            type_time: time_policy,
            position,
            position_by,
            trade_action: action_policy,
        };
        let result: TradeResult = py.detach(|| self.inner.order_send(&req).map_err(to_py_err))?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    /// Close an open synthetic position by ticket.
    fn order_close_with_magic<'py>(
        &self,
        py: Python<'py>,
        ticket: u64,
        magic: u64,
    ) -> PyResult<Py<PyTradeResult>> {
        let result: TradeResult = py.detach(|| {
            self.inner
                .order_close_with_magic(ticket, magic)
                .map_err(to_py_err)
        })?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    /// Modify SL/TP of a synthetic position or pending order by ticket.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (ticket, magic, sl_mode="keep", sl_price=0.0, tp_mode="keep", tp_price=0.0, price_mode="keep", price=0.0, expiration_mode="keep", expiration=0.0, stoplimit_mode="keep", stoplimit=0.0))]
    fn order_modify_with_magic<'py>(
        &self,
        py: Python<'py>,
        ticket: u64,
        magic: u64,
        sl_mode: &str,
        sl_price: f64,
        tp_mode: &str,
        tp_price: f64,
        price_mode: &str,
        price: f64,
        expiration_mode: &str,
        expiration: f64,
        stoplimit_mode: &str,
        stoplimit: f64,
    ) -> PyResult<Py<PyTradeResult>> {
        let stop_loss: Level = parse_level(sl_mode, sl_price)?;
        let take_profit: Level = parse_level(tp_mode, tp_price)?;
        let price_level: Level = parse_level(price_mode, price)?;
        let expiration_level: Level = parse_level(expiration_mode, expiration)?;
        let stoplimit_level: Level = parse_level(stoplimit_mode, stoplimit)?;
        let result: TradeResult = py.detach(|| {
            self.inner
                .order_modify_with_magic(
                    ticket,
                    magic,
                    stop_loss,
                    take_profit,
                    price_level,
                    expiration_level,
                    stoplimit_level,
                )
                .map_err(to_py_err)
        })?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    fn __repr__(&self) -> String {
        "DryRunBackend()".to_string()
    }
}

// ---------------------------------------------------------------------------
// ReplayOrder
// ---------------------------------------------------------------------------

/// A replayable record of an executed order, produced by capturing a live session.
///
/// Unknown order type strings are rejected at construction time instead of being
/// silently coerced to `OrderType::Buy`.
#[pyclass(name = "ReplayOrder", from_py_object)]
#[derive(Debug, Clone)]
pub struct PyReplayOrder {
    /// Client order ID assigned when the order was recorded.
    #[pyo3(get, set)]
    pub client_order_id: String,
    /// Symbol the order was placed on.
    #[pyo3(get, set)]
    pub symbol: String,
    /// Order type (buy, sell, buy_limit, sell_limit, buy_stop, sell_stop).
    #[pyo3(get, set)]
    pub order_type: String,
    /// Requested volume in lots.
    #[pyo3(get, set)]
    pub volume: f64,
    /// Requested open price.
    #[pyo3(get, set)]
    pub price: f64,
    /// Requested stop loss.
    #[pyo3(get, set)]
    pub stop_loss: f64,
    /// Requested take profit.
    #[pyo3(get, set)]
    pub take_profit: f64,
    /// Whether the order was filled.
    #[pyo3(get, set)]
    pub filled: bool,
    /// Fill price (when filled).
    #[pyo3(get, set)]
    pub fill_price: f64,
    /// Fill time (UTC seconds, when filled).
    #[pyo3(get, set)]
    pub fill_time: i64,
}

impl From<PyReplayOrder> for ReplayOrder {
    fn from(p: PyReplayOrder) -> Self {
        // `PyReplayOrder::new` validates `order_type` at construction time and
        // rejects unknown strings with `PyValueError`, so for any value created
        // through Python the parse always succeeds. The catch-all arm is only a
        // defensive fallback for direct Rust struct construction.
        let order_type = match parse_replay_order_type(&p.order_type) {
            Some(ot) => ot,
            None => OrderType::Buy,
        };
        Self {
            client_order_id: p.client_order_id,
            symbol: p.symbol,
            order_type,
            volume: p.volume,
            price: p.price,
            stop_loss: p.stop_loss,
            take_profit: p.take_profit,
            filled: p.filled,
            fill_price: p.fill_price,
            fill_time: p.fill_time,
        }
    }
}

/// Parse a replay order-type string into an [`OrderType`].
///
/// Returns `None` for unknown strings; callers must validate before construction.
fn parse_replay_order_type(s: &str) -> Option<OrderType> {
    match s.to_ascii_lowercase().as_str() {
        "buy" => Some(OrderType::Buy),
        "sell" => Some(OrderType::Sell),
        "buy_limit" => Some(OrderType::BuyLimit),
        "sell_limit" => Some(OrderType::SellLimit),
        "buy_stop" => Some(OrderType::BuyStop),
        "sell_stop" => Some(OrderType::SellStop),
        "buy_stop_limit" => Some(OrderType::BuyStopLimit),
        "sell_stop_limit" => Some(OrderType::SellStopLimit),
        _ => None,
    }
}

#[pymethods]
impl PyReplayOrder {
    #[allow(clippy::too_many_arguments)]
    #[new]
    #[pyo3(signature = (
        client_order_id="",
        symbol="",
        order_type="buy",
        volume=0.0,
        price=0.0,
        stop_loss=0.0,
        take_profit=0.0,
        filled=false,
        fill_price=0.0,
        fill_time=0,
    ))]
    fn new(
        client_order_id: &str,
        symbol: &str,
        order_type: &str,
        volume: f64,
        price: f64,
        stop_loss: f64,
        take_profit: f64,
        filled: bool,
        fill_price: f64,
        fill_time: i64,
    ) -> PyResult<Self> {
        if parse_replay_order_type(order_type).is_none() {
            return Err(pyo3::exceptions::PyValueError::new_err(format!(
                "unknown replay order type: {order_type}"
            )));
        }
        Ok(Self {
            client_order_id: client_order_id.to_string(),
            symbol: symbol.to_string(),
            order_type: order_type.to_string(),
            volume,
            price,
            stop_loss,
            take_profit,
            filled,
            fill_price,
            fill_time,
        })
    }

    /// Set the order type, rejecting unknown values.
    #[setter]
    fn set_order_type(&mut self, value: &str) -> PyResult<()> {
        if parse_replay_order_type(value).is_none() {
            return Err(pyo3::exceptions::PyValueError::new_err(format!(
                "unknown replay order type: {value}"
            )));
        }
        self.order_type = value.to_string();
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!(
            "ReplayOrder(symbol={}, type={}, volume={}, price={}, filled={})",
            self.symbol, self.order_type, self.volume, self.price, self.filled
        )
    }
}

// ---------------------------------------------------------------------------
// ReplayInput
// ---------------------------------------------------------------------------

/// Replay input: a sequence of recorded orders to replay against the backend.
#[pyclass(name = "ReplayInput", from_py_object)]
#[derive(Debug, Clone, Default)]
pub struct PyReplayInput {
    orders: Vec<PyReplayOrder>,
}

#[pymethods]
impl PyReplayInput {
    #[new]
    #[pyo3(signature = (orders=None))]
    fn new(orders: Option<Vec<PyReplayOrder>>) -> Self {
        Self {
            orders: orders.unwrap_or_default(),
        }
    }

    /// Add a recorded order to the replay input.
    fn add(&mut self, order: PyReplayOrder) {
        self.orders.push(order);
    }

    /// Number of recorded orders.
    fn len(&self) -> usize {
        self.orders.len()
    }

    fn is_empty(&self) -> bool {
        self.orders.is_empty()
    }

    fn __repr__(&self) -> String {
        format!("ReplayInput(orders={})", self.orders.len())
    }
}

impl From<PyReplayInput> for ReplayInput {
    fn from(p: PyReplayInput) -> Self {
        Self {
            orders: p.orders.into_iter().map(ReplayOrder::from).collect(),
        }
    }
}

// ---------------------------------------------------------------------------
// ReplayBackend
// ---------------------------------------------------------------------------

/// Replay backend: replays a recorded session through [`TradingBackend`].
///
/// Orders are replayed in sequence; each submit is answered from the recorded
/// fill. No real orders are placed.
#[pyclass(name = "ReplayBackend")]
pub struct PyReplayBackend {
    inner: ReplayBackend,
}

#[pymethods]
impl PyReplayBackend {
    #[new]
    fn new(input: PyReplayInput) -> Self {
        Self {
            inner: ReplayBackend::new(input.into()),
        }
    }

    /// Advance one recorded order: return the order and whether it was filled.
    /// Returns `None` when all orders have been replayed.
    fn next(&self) -> Option<PyReplayOrder> {
        self.inner.next().map(|o| PyReplayOrder {
            client_order_id: o.client_order_id,
            symbol: o.symbol,
            order_type: order_type_name(o.order_type).to_string(),
            volume: o.volume,
            price: o.price,
            stop_loss: o.stop_loss,
            take_profit: o.take_profit,
            filled: o.filled,
            fill_price: o.fill_price,
            fill_time: o.fill_time,
        })
    }

    /// Number of orders remaining to replay.
    fn remaining(&self) -> usize {
        self.inner.remaining()
    }

    /// Whether all recorded orders have been replayed.
    fn is_finished(&self) -> bool {
        self.inner.is_finished()
    }

    /// Synthetic account snapshot.
    fn account(&self, py: Python<'_>) -> PyResult<Py<PyAccountInfo>> {
        let info: AccountInfo = py.detach(|| self.inner.account_info().map_err(to_py_err))?;
        Ok(PyAccountInfo::from(info).into_pyobject(py)?.unbind())
    }

    /// All replay positions.
    fn positions(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        let positions: Vec<Position> =
            py.detach(|| self.inner.positions_filtered(None, None).map_err(to_py_err))?;
        let items: Vec<Py<PyPosition>> = positions
            .into_iter()
            .map(|p| PyPosition::from(p).into_pyobject(py).map(|o| o.unbind()))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, items)?.unbind())
    }

    /// All replay working (pending) orders.
    fn pending_orders(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        let orders: Vec<WorkingOrder> = py.detach(|| {
            self.inner
                .pending_orders_filtered(None, None)
                .map_err(to_py_err)
        })?;
        let items: Vec<Py<PyWorkingOrder>> = orders
            .into_iter()
            .map(|o| {
                PyWorkingOrder::from(o)
                    .into_pyobject(py)
                    .map(|o| o.unbind())
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, items)?.unbind())
    }

    /// All replay completed deals.
    fn deals(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        let deals: Vec<Deal> = py.detach(|| {
            self.inner
                .deals_filtered(0, 0, None, None)
                .map_err(to_py_err)
        })?;
        let items: Vec<Py<PyDeal>> = deals
            .into_iter()
            .map(|d| PyDeal::from(d).into_pyobject(py).map(|o| o.unbind()))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, items)?.unbind())
    }

    /// Raw order send that replays the next recorded order.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (symbol, order_type, volume, price=0.0, sl=0.0, tp=0.0, comment="", magic=None, client_order_id=None, type_filling=None, stop_limit=0.0, type_time=None, position=None, position_by=None, trade_action=None))]
    fn order_send<'py>(
        &self,
        py: Python<'py>,
        symbol: &str,
        order_type: PyOrderTypeArg,
        volume: f64,
        price: f64,
        sl: f64,
        tp: f64,
        comment: &str,
        magic: Option<u64>,
        client_order_id: Option<String>,
        type_filling: Option<PyFillingModeArg>,
        stop_limit: f64,
        type_time: Option<PyOrderTypeTimeArg>,
        position: Option<u64>,
        position_by: Option<u64>,
        trade_action: Option<PyTradeActionArg>,
    ) -> PyResult<Py<PyTradeResult>> {
        let ot = parse_order_type(order_type)?;
        let filling = type_filling.map(parse_filling_mode).transpose()?;
        let time_policy = type_time.map(parse_type_time).transpose()?;
        let action_policy = trade_action.map(parse_trade_action).transpose()?;
        let req = OrderRequest {
            symbol: symbol.to_string(),
            order_type: ot,
            volume,
            price,
            stop_loss: sl,
            take_profit: tp,
            comment: comment.to_string(),
            deviation: None,
            expiration: None,
            magic,
            client_order_id,
            stop_limit,
            type_filling: filling,
            type_time: time_policy,
            position,
            position_by,
            trade_action: action_policy,
        };
        let result: TradeResult = py.detach(|| self.inner.order_send(&req).map_err(to_py_err))?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    /// Close an open position by ticket (replay-backed).
    fn order_close_with_magic<'py>(
        &self,
        py: Python<'py>,
        ticket: u64,
        magic: u64,
    ) -> PyResult<Py<PyTradeResult>> {
        let result: TradeResult = py.detach(|| {
            self.inner
                .order_close_with_magic(ticket, magic)
                .map_err(to_py_err)
        })?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    /// Modify SL/TP of a replayed position or pending order by ticket.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (ticket, magic, sl_mode="keep", sl_price=0.0, tp_mode="keep", tp_price=0.0, price_mode="keep", price=0.0, expiration_mode="keep", expiration=0.0, stoplimit_mode="keep", stoplimit=0.0))]
    fn order_modify_with_magic<'py>(
        &self,
        py: Python<'py>,
        ticket: u64,
        magic: u64,
        sl_mode: &str,
        sl_price: f64,
        tp_mode: &str,
        tp_price: f64,
        price_mode: &str,
        price: f64,
        expiration_mode: &str,
        expiration: f64,
        stoplimit_mode: &str,
        stoplimit: f64,
    ) -> PyResult<Py<PyTradeResult>> {
        let stop_loss: Level = parse_level(sl_mode, sl_price)?;
        let take_profit: Level = parse_level(tp_mode, tp_price)?;
        let price_level: Level = parse_level(price_mode, price)?;
        let expiration_level: Level = parse_level(expiration_mode, expiration)?;
        let stoplimit_level: Level = parse_level(stoplimit_mode, stoplimit)?;
        let result: TradeResult = py.detach(|| {
            self.inner
                .order_modify_with_magic(
                    ticket,
                    magic,
                    stop_loss,
                    take_profit,
                    price_level,
                    expiration_level,
                    stoplimit_level,
                )
                .map_err(to_py_err)
        })?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    fn __repr__(&self) -> String {
        format!(
            "ReplayBackend(remaining={}, finished={})",
            self.inner.remaining(),
            self.inner.is_finished()
        )
    }
}

/// Register dry-run/replay backend classes with the Python module.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyFillModel>()?;
    m.add_class::<PyDryRunConfig>()?;
    m.add_class::<PyDryRunBackend>()?;
    m.add_class::<PyReplayOrder>()?;
    m.add_class::<PyReplayInput>()?;
    m.add_class::<PyReplayBackend>()?;
    Ok(())
}
