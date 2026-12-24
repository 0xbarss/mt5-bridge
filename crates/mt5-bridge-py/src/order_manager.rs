//! Managed order execution, idempotency, and broker reconciliation for Python.

use std::time::Duration;

use pyo3::prelude::*;

use mt5_bridge::reconciliation::{
    LifecycleState, OrderManager, ReconciliationReport, SafetyPolicy, SharedOrderManager,
    StrategyMagic, UnknownBlockScope,
};
use mt5_bridge::types::{
    comment_matches_client_order_id as rust_comment_matches_client_order_id,
    parse_wire_id as rust_parse_wire_id, wire_id as rust_wire_id, OrderRequest, OrderState,
    OrderType, TrackedOrder,
};

use crate::constants::{
    order_type_name, parse_filling_mode, parse_order_type, parse_trade_action, parse_type_time,
    PyFillingModeArg, PyOrderTypeArg, PyOrderTypeTimeArg, PyTradeActionArg,
};
use crate::errors::{
    classify_retcode, to_py_err, ExecutionUnknown, PreflightRejected, PyRetcodeClass, Rejected,
    RiskRejected, Transmission,
};
use crate::{parse_level, Client, PyPosition, PyTradeResult, PyWorkingOrder};
use mt5_bridge::RetryPolicy;

/// Scope of the unknown-execution submission gate.
#[pyclass(name = "UnknownBlockScope", eq, eq_int, from_py_object)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyUnknownBlockScope {
    Strategy = 0,
    Symbol = 1,
    Disabled = 2,
}

impl From<PyUnknownBlockScope> for UnknownBlockScope {
    fn from(s: PyUnknownBlockScope) -> Self {
        match s {
            PyUnknownBlockScope::Strategy => Self::Strategy,
            PyUnknownBlockScope::Symbol => Self::Symbol,
            PyUnknownBlockScope::Disabled => Self::Disabled,
        }
    }
}

impl From<UnknownBlockScope> for PyUnknownBlockScope {
    fn from(s: UnknownBlockScope) -> Self {
        match s {
            UnknownBlockScope::Strategy => Self::Strategy,
            UnknownBlockScope::Symbol => Self::Symbol,
            UnknownBlockScope::Disabled => Self::Disabled,
        }
    }
}

/// Operational lifecycle state of an `OrderManager`.
#[pyclass(name = "LifecycleState", eq, eq_int, from_py_object)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyLifecycleState {
    Starting = 0,
    Connecting = 1,
    Authenticating = 2,
    Syncing = 3,
    Reconciling = 4,
    Ready = 5,
    Degraded = 6,
    Stopped = 7,
}

impl From<PyLifecycleState> for LifecycleState {
    fn from(s: PyLifecycleState) -> Self {
        match s {
            PyLifecycleState::Starting => Self::Starting,
            PyLifecycleState::Connecting => Self::Connecting,
            PyLifecycleState::Authenticating => Self::Authenticating,
            PyLifecycleState::Syncing => Self::Syncing,
            PyLifecycleState::Reconciling => Self::Reconciling,
            PyLifecycleState::Ready => Self::Ready,
            PyLifecycleState::Degraded => Self::Degraded,
            PyLifecycleState::Stopped => Self::Stopped,
        }
    }
}

impl From<LifecycleState> for PyLifecycleState {
    fn from(s: LifecycleState) -> Self {
        match s {
            LifecycleState::Starting => Self::Starting,
            LifecycleState::Connecting => Self::Connecting,
            LifecycleState::Authenticating => Self::Authenticating,
            LifecycleState::Syncing => Self::Syncing,
            LifecycleState::Reconciling => Self::Reconciling,
            LifecycleState::Ready => Self::Ready,
            LifecycleState::Degraded => Self::Degraded,
            LifecycleState::Stopped => Self::Stopped,
        }
    }
}

/// Execution state of a tracked order.
#[pyclass(name = "OrderState", eq, eq_int, from_py_object)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyOrderState {
    Created = 0,
    Submitting = 1,
    Accepted = 2,
    PartiallyFilled = 3,
    Filled = 4,
    Cancelled = 5,
    Rejected = 6,
    Unknown = 7,
    Reconciled = 8,
    Mismatched = 9,
    PartiallyClosed = 10,
    Closed = 11,
}

impl From<OrderState> for PyOrderState {
    fn from(s: OrderState) -> Self {
        match s {
            OrderState::Created => Self::Created,
            OrderState::Submitting => Self::Submitting,
            OrderState::Accepted => Self::Accepted,
            OrderState::PartiallyFilled => Self::PartiallyFilled,
            OrderState::Filled => Self::Filled,
            OrderState::Cancelled => Self::Cancelled,
            OrderState::Rejected => Self::Rejected,
            OrderState::Unknown => Self::Unknown,
            OrderState::Reconciled => Self::Reconciled,
            OrderState::Mismatched => Self::Mismatched,
            OrderState::PartiallyClosed => Self::PartiallyClosed,
            OrderState::Closed => Self::Closed,
        }
    }
}

/// Safety configuration governing reconciliation and unknown-order blocking.
#[pyclass(name = "SafetyPolicy", from_py_object)]
#[derive(Debug, Clone)]
pub struct PySafetyPolicy {
    #[pyo3(get, set)]
    pub min_absent_observations: u32,
    #[pyo3(get, set)]
    pub min_absent_secs: i64,
    #[pyo3(get, set)]
    pub require_deal_history: bool,
    #[pyo3(get, set)]
    pub unknown_block_scope: PyUnknownBlockScope,
    #[pyo3(get, set)]
    pub require_stop_loss: bool,
    #[pyo3(get, set)]
    pub idempotency_retention_seconds: i64,
    #[pyo3(get, set)]
    pub max_tracked_orders: usize,
}

impl From<PySafetyPolicy> for SafetyPolicy {
    fn from(p: PySafetyPolicy) -> Self {
        Self {
            min_absent_observations: p.min_absent_observations,
            min_absent_secs: p.min_absent_secs,
            require_deal_history: p.require_deal_history,
            unknown_block_scope: p.unknown_block_scope.into(),
            require_stop_loss: p.require_stop_loss,
            idempotency_retention_seconds: p.idempotency_retention_seconds,
            max_tracked_orders: p.max_tracked_orders,
        }
    }
}

impl From<SafetyPolicy> for PySafetyPolicy {
    fn from(p: SafetyPolicy) -> Self {
        Self {
            min_absent_observations: p.min_absent_observations,
            min_absent_secs: p.min_absent_secs,
            require_deal_history: p.require_deal_history,
            unknown_block_scope: p.unknown_block_scope.into(),
            require_stop_loss: p.require_stop_loss,
            idempotency_retention_seconds: p.idempotency_retention_seconds,
            max_tracked_orders: p.max_tracked_orders,
        }
    }
}

#[pymethods]
impl PySafetyPolicy {
    #[new]
    #[pyo3(signature = (
        min_absent_observations=3,
        min_absent_secs=30,
        require_deal_history=true,
        unknown_block_scope=PyUnknownBlockScope::Strategy,
        require_stop_loss=true,
        idempotency_retention_seconds=86400,
        max_tracked_orders=512,
    ))]
    fn new(
        min_absent_observations: u32,
        min_absent_secs: i64,
        require_deal_history: bool,
        unknown_block_scope: PyUnknownBlockScope,
        require_stop_loss: bool,
        idempotency_retention_seconds: i64,
        max_tracked_orders: usize,
    ) -> Self {
        Self {
            min_absent_observations,
            min_absent_secs,
            require_deal_history,
            unknown_block_scope,
            require_stop_loss,
            idempotency_retention_seconds,
            max_tracked_orders,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "SafetyPolicy(min_absent_observations={}, min_absent_secs={}, require_deal_history={}, unknown_block_scope={:?}, require_stop_loss={}, idempotency_retention_seconds={}, max_tracked_orders={})",
            self.min_absent_observations,
            self.min_absent_secs,
            self.require_deal_history,
            self.unknown_block_scope,
            self.require_stop_loss,
            self.idempotency_retention_seconds,
            self.max_tracked_orders,
        )
    }
}

/// Bounded jittered backoff retry policy for fallible MT5 operations.
///
/// Only transmission failures and retcodes classified as definitively not
/// executed are retried. Unknown execution outcomes (lost responses) must
/// never be retried blindly, because the order may already have reached the
/// broker; reconcile instead.
#[pyclass(name = "RetryPolicy")]
#[derive(Debug, Clone)]
pub struct PyRetryPolicy {
    /// Maximum total number of attempts (including the first one).
    #[pyo3(get, set)]
    pub max_attempts: u32,
    /// Initial backoff delay in milliseconds.
    #[pyo3(get, set)]
    pub initial_ms: u64,
    /// Upper bound on any single backoff delay in milliseconds.
    #[pyo3(get, set)]
    pub max_ms: u64,
    /// Jitter factor applied to each delay: a random value in `0..jitter * delay`
    /// is added. Set to `0.0` for deterministic backoff.
    #[pyo3(get, set)]
    pub jitter: f64,
}

impl Default for PyRetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            initial_ms: 100,
            max_ms: 5000,
            jitter: 0.2,
        }
    }
}

impl From<PyRetryPolicy> for RetryPolicy {
    fn from(p: PyRetryPolicy) -> Self {
        Self {
            max_attempts: p.max_attempts,
            initial: Duration::from_millis(p.initial_ms),
            max: Duration::from_millis(p.max_ms),
            jitter: p.jitter,
        }
    }
}

impl From<RetryPolicy> for PyRetryPolicy {
    fn from(p: RetryPolicy) -> Self {
        Self {
            max_attempts: p.max_attempts,
            initial_ms: p.initial.as_millis() as u64,
            max_ms: p.max.as_millis() as u64,
            jitter: p.jitter,
        }
    }
}

#[pymethods]
impl PyRetryPolicy {
    #[new]
    #[pyo3(signature = (max_attempts=3, initial_ms=100, max_ms=5000, jitter=0.2))]
    fn new(max_attempts: u32, initial_ms: u64, max_ms: u64, jitter: f64) -> Self {
        Self {
            max_attempts,
            initial_ms,
            max_ms,
            jitter,
        }
    }

    /// Return `True` when `err` is safe to retry.
    ///
    /// Transmission failures and retcodes classified as definitively not
    /// executed are retryable. Unknown execution outcomes, unresolved unknown
    /// orders, risk rejections, and preflight rejections are never retried.
    fn should_retry(&self, err: &Bound<'_, PyAny>) -> PyResult<bool> {
        if err.is_instance_of::<ExecutionUnknown>() {
            return Ok(false);
        }
        if err.is_instance_of::<RiskRejected>() {
            return Ok(false);
        }
        if err.is_instance_of::<PreflightRejected>() {
            return Ok(false);
        }
        if err.is_instance_of::<Transmission>() {
            return Ok(true);
        }
        if err.is_instance_of::<Rejected>() {
            let retcode: Option<u32> = err
                .getattr("retcode")
                .ok()
                .and_then(|v| v.extract::<u32>().ok());
            return Ok(match retcode {
                Some(rc) => classify_retcode(rc) == PyRetcodeClass::DefinitivelyNotExecuted,
                None => false,
            });
        }
        Ok(false)
    }

    /// Deterministic exponential backoff delay (milliseconds) for `retry_no`
    /// (1-indexed: 1 = first retry after the first failed attempt), capped at
    /// `max_ms`. Jitter is applied at runtime and is not included here.
    fn backoff_delay_ms(&self, retry_no: u32) -> u64 {
        let power = retry_no.saturating_sub(1);
        let mut delay_ms = self.initial_ms as u128;
        for _ in 0..power {
            delay_ms = delay_ms.saturating_mul(2);
        }
        delay_ms.min(self.max_ms as u128) as u64
    }

    fn __repr__(&self) -> String {
        format!(
            "RetryPolicy(max_attempts={}, initial_ms={}, max_ms={}, jitter={})",
            self.max_attempts, self.initial_ms, self.max_ms, self.jitter
        )
    }
}

/// Snapshot of an order tracked by `OrderManager`.
#[pyclass(name = "TrackedOrder")]
#[derive(Clone)]
pub struct PyTrackedOrder {
    #[pyo3(get)]
    pub client_order_id: String,
    #[pyo3(get)]
    pub wire_id: String,
    #[pyo3(get)]
    pub symbol: String,
    #[pyo3(get)]
    pub order_type: String,
    #[pyo3(get)]
    pub requested_volume: f64,
    #[pyo3(get)]
    pub requested_price: f64,
    #[pyo3(get)]
    pub requested_stop_loss: f64,
    #[pyo3(get)]
    pub requested_take_profit: f64,
    #[pyo3(get)]
    pub filled_volume: f64,
    #[pyo3(get)]
    pub remaining_volume: f64,
    #[pyo3(get)]
    pub average_price: f64,
    #[pyo3(get)]
    pub order_ticket: u64,
    #[pyo3(get)]
    pub deal_ticket: u64,
    #[pyo3(get)]
    pub deal_tickets: Vec<u64>,
    #[pyo3(get)]
    pub position_ticket: u64,
    #[pyo3(get)]
    pub state: PyOrderState,
    #[pyo3(get)]
    pub magic: u64,
    #[pyo3(get)]
    pub created_at: i64,
    #[pyo3(get)]
    pub updated_at: i64,
    #[pyo3(get)]
    pub error_message: Option<String>,
    #[pyo3(get)]
    pub absent_observations: u32,
    #[pyo3(get)]
    pub first_absent_at: Option<i64>,
    #[pyo3(get)]
    pub canonical_fingerprint: String,
    #[pyo3(get)]
    pub closed_volume: f64,
}

impl From<TrackedOrder> for PyTrackedOrder {
    fn from(o: TrackedOrder) -> Self {
        Self {
            client_order_id: o.client_order_id,
            wire_id: o.wire_id,
            symbol: o.symbol,
            order_type: order_type_name(o.order_type).to_string(),
            requested_volume: o.requested_volume,
            requested_price: o.requested_price,
            requested_stop_loss: o.requested_stop_loss,
            requested_take_profit: o.requested_take_profit,
            filled_volume: o.filled_volume,
            remaining_volume: o.remaining_volume,
            average_price: o.average_price,
            order_ticket: o.order_ticket,
            deal_ticket: o.deal_ticket,
            deal_tickets: o.deal_tickets,
            position_ticket: o.position_ticket,
            state: o.state.into(),
            magic: o.magic,
            created_at: o.created_at,
            updated_at: o.updated_at,
            error_message: o.error_message,
            absent_observations: o.absent_observations,
            first_absent_at: o.first_absent_at,
            canonical_fingerprint: o.canonical_fingerprint,
            closed_volume: o.closed_volume,
        }
    }
}

/// Rebuild a Rust [`TrackedOrder`] from a `PyTrackedOrder` for WAL persistence.
///
/// Fields that have no Python counterpart (`mismatches`, `rejection`, `fills`)
/// are defaulted to empty; they are not exposed through the Python bindings.
impl From<PyTrackedOrder> for TrackedOrder {
    fn from(p: PyTrackedOrder) -> Self {
        let order_type = match p.order_type.to_ascii_lowercase().as_str() {
            "buy" => OrderType::Buy,
            "sell" => OrderType::Sell,
            "buy_limit" => OrderType::BuyLimit,
            "sell_limit" => OrderType::SellLimit,
            "buy_stop" => OrderType::BuyStop,
            "sell_stop" => OrderType::SellStop,
            "buy_stop_limit" => OrderType::BuyStopLimit,
            "sell_stop_limit" => OrderType::SellStopLimit,
            _other => OrderType::Buy, // defensive default; callers should use valid names
        };
        let state = match p.state {
            PyOrderState::Created => OrderState::Created,
            PyOrderState::Submitting => OrderState::Submitting,
            PyOrderState::Accepted => OrderState::Accepted,
            PyOrderState::PartiallyFilled => OrderState::PartiallyFilled,
            PyOrderState::Filled => OrderState::Filled,
            PyOrderState::Cancelled => OrderState::Cancelled,
            PyOrderState::Rejected => OrderState::Rejected,
            PyOrderState::Unknown => OrderState::Unknown,
            PyOrderState::Reconciled => OrderState::Reconciled,
            PyOrderState::Mismatched => OrderState::Mismatched,
            PyOrderState::PartiallyClosed => OrderState::PartiallyClosed,
            PyOrderState::Closed => OrderState::Closed,
        };
        Self {
            client_order_id: p.client_order_id,
            wire_id: p.wire_id,
            symbol: p.symbol,
            order_type,
            requested_volume: p.requested_volume,
            requested_price: p.requested_price,
            requested_stop_loss: p.requested_stop_loss,
            requested_take_profit: p.requested_take_profit,
            filled_volume: p.filled_volume,
            remaining_volume: p.remaining_volume,
            average_price: p.average_price,
            order_ticket: p.order_ticket,
            deal_ticket: p.deal_ticket,
            deal_tickets: p.deal_tickets,
            position_ticket: p.position_ticket,
            state,
            magic: p.magic,
            created_at: p.created_at,
            updated_at: p.updated_at,
            error_message: p.error_message,
            absent_observations: p.absent_observations,
            first_absent_at: p.first_absent_at,
            mismatches: Vec::new(),
            rejection: None,
            fills: Default::default(),
            canonical_fingerprint: p.canonical_fingerprint,
            closed_volume: p.closed_volume,
        }
    }
}

#[pymethods]
impl PyTrackedOrder {
    fn __repr__(&self) -> String {
        format!(
            "TrackedOrder(client_order_id={:?}, symbol={:?}, state={:?}, requested_volume={}, filled_volume={})",
            self.client_order_id, self.symbol, self.state, self.requested_volume, self.filled_volume
        )
    }
}

/// Report returned by `OrderManager.reconcile` and `OrderManager.reconcile_until_settled`.
#[pyclass(name = "ReconciliationReport")]
#[derive(Clone)]
pub struct PyReconciliationReport {
    #[pyo3(get)]
    pub positions: Vec<PyPosition>,
    #[pyo3(get)]
    pub pending_orders: Vec<PyWorkingOrder>,
    #[pyo3(get)]
    pub reconciled_orders: Vec<PyTrackedOrder>,
    #[pyo3(get)]
    pub absent_orders: Vec<PyTrackedOrder>,
    #[pyo3(get)]
    pub foreign_positions: Vec<PyPosition>,
    #[pyo3(get)]
    pub timestamp: i64,
    #[pyo3(get)]
    pub unresolved_orders: Vec<PyTrackedOrder>,
    #[pyo3(get)]
    pub mismatched_orders: Vec<PyTrackedOrder>,
    #[pyo3(get)]
    pub deal_history_available: bool,
}

impl From<ReconciliationReport> for PyReconciliationReport {
    fn from(r: ReconciliationReport) -> Self {
        Self {
            positions: r.positions.into_iter().map(PyPosition::from).collect(),
            pending_orders: r
                .pending_orders
                .into_iter()
                .map(PyWorkingOrder::from)
                .collect(),
            reconciled_orders: r
                .reconciled_orders
                .into_iter()
                .map(PyTrackedOrder::from)
                .collect(),
            absent_orders: r
                .absent_orders
                .into_iter()
                .map(PyTrackedOrder::from)
                .collect(),
            foreign_positions: r
                .foreign_positions
                .into_iter()
                .map(PyPosition::from)
                .collect(),
            timestamp: r.timestamp,
            unresolved_orders: r
                .unresolved_orders
                .into_iter()
                .map(PyTrackedOrder::from)
                .collect(),
            mismatched_orders: r
                .mismatched_orders
                .into_iter()
                .map(PyTrackedOrder::from)
                .collect(),
            deal_history_available: r.deal_history_available,
        }
    }
}

#[pymethods]
impl PyReconciliationReport {
    fn is_clean(&self) -> bool {
        self.absent_orders.is_empty()
            && self.foreign_positions.is_empty()
            && self.unresolved_orders.is_empty()
            && self.mismatched_orders.is_empty()
    }

    fn is_settled(&self) -> bool {
        self.unresolved_orders.is_empty()
    }

    fn __repr__(&self) -> String {
        format!(
            "ReconciliationReport(positions={}, reconciled={}, unresolved={}, absent={}, mismatched={}, clean={})",
            self.positions.len(),
            self.reconciled_orders.len(),
            self.unresolved_orders.len(),
            self.absent_orders.len(),
            self.mismatched_orders.len(),
            self.is_clean(),
        )
    }
}

/// Thread-safe order lifecycle and reconciliation manager for Python.
///
/// Wraps `SharedOrderManager` to provide idempotent order submission via
/// `client_order_id`, unknown-execution gating, strategy magic isolation,
/// and broker state reconciliation.
#[pyclass(name = "OrderManager")]
#[derive(Clone)]
pub struct PyOrderManager {
    inner: SharedOrderManager,
}

#[pymethods]
impl PyOrderManager {
    #[new]
    #[pyo3(signature = (strategy_magic, policy=None))]
    fn new(strategy_magic: u64, policy: Option<PySafetyPolicy>) -> PyResult<Self> {
        let magic = StrategyMagic::new(strategy_magic).map_err(to_py_err)?;
        let manager = match policy {
            Some(p) => OrderManager::with_policy(magic, p.into()),
            None => OrderManager::new(magic),
        };
        Ok(Self {
            inner: SharedOrderManager::new(manager),
        })
    }

    #[getter]
    fn strategy_magic(&self) -> u64 {
        self.inner.strategy_magic()
    }

    fn lifecycle(&self) -> PyLifecycleState {
        self.inner.lifecycle().into()
    }

    fn set_lifecycle(&self, state: PyLifecycleState) {
        self.inner.set_lifecycle(state.into());
    }

    #[staticmethod]
    fn generate_client_order_id() -> String {
        OrderManager::generate_client_order_id()
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (client, symbol, order_type, volume, price=0.0, sl=0.0, tp=0.0, comment="", deviation=None, expiration=None, client_order_id=None, type_filling=None, stop_limit=0.0, type_time=None, position=None, position_by=None, trade_action=None))]
    fn submit_order(
        &self,
        py: Python<'_>,
        client: &Client,
        symbol: &str,
        order_type: PyOrderTypeArg,
        volume: f64,
        price: f64,
        sl: f64,
        tp: f64,
        comment: &str,
        deviation: Option<u32>,
        expiration: Option<i64>,
        client_order_id: Option<String>,
        type_filling: Option<PyFillingModeArg>,
        stop_limit: f64,
        type_time: Option<PyOrderTypeTimeArg>,
        position: Option<u64>,
        position_by: Option<u64>,
        trade_action: Option<PyTradeActionArg>,
    ) -> PyResult<PyTrackedOrder> {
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
            deviation,
            expiration,
            magic: Some(self.inner.strategy_magic()),
            client_order_id,
            stop_limit,
            type_filling: filling,
            type_time: time_policy,
            position,
            position_by,
            trade_action: action_policy,
        };
        let backend = &*client.inner;
        let tracked = py
            .detach(|| self.inner.submit_order(backend, req))
            .map_err(to_py_err)?;
        Ok(PyTrackedOrder::from(tracked))
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (client, previous_client_order_id, symbol, order_type, volume, price=0.0, sl=0.0, tp=0.0, comment="", deviation=None, expiration=None, client_order_id=None, type_filling=None, stop_limit=0.0, type_time=None, position=None, position_by=None, trade_action=None))]
    fn retry_order(
        &self,
        py: Python<'_>,
        client: &Client,
        previous_client_order_id: &str,
        symbol: &str,
        order_type: PyOrderTypeArg,
        volume: f64,
        price: f64,
        sl: f64,
        tp: f64,
        comment: &str,
        deviation: Option<u32>,
        expiration: Option<i64>,
        client_order_id: Option<String>,
        type_filling: Option<PyFillingModeArg>,
        stop_limit: f64,
        type_time: Option<PyOrderTypeTimeArg>,
        position: Option<u64>,
        position_by: Option<u64>,
        trade_action: Option<PyTradeActionArg>,
    ) -> PyResult<PyTrackedOrder> {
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
            deviation,
            expiration,
            magic: Some(self.inner.strategy_magic()),
            client_order_id,
            stop_limit,
            type_filling: filling,
            type_time: time_policy,
            position,
            position_by,
            trade_action: action_policy,
        };
        let backend = &*client.inner;
        let tracked = py
            .detach(|| {
                self.inner
                    .retry_order(backend, previous_client_order_id, req)
            })
            .map_err(to_py_err)?;
        Ok(PyTrackedOrder::from(tracked))
    }

    fn reconcile(&self, py: Python<'_>, client: &Client) -> PyResult<PyReconciliationReport> {
        let backend = &*client.inner;
        let report = py
            .detach(|| self.inner.reconcile(backend))
            .map_err(to_py_err)?;
        Ok(PyReconciliationReport::from(report))
    }

    #[pyo3(signature = (client, interval_ms=500, timeout_ms=30000))]
    fn reconcile_until_settled(
        &self,
        py: Python<'_>,
        client: &Client,
        interval_ms: u64,
        timeout_ms: u64,
    ) -> PyResult<PyReconciliationReport> {
        let backend = &*client.inner;
        let interval = Duration::from_millis(interval_ms);
        let timeout = Duration::from_millis(timeout_ms);
        let report = py
            .detach(|| {
                self.inner
                    .reconcile_until_settled(backend, interval, timeout)
            })
            .map_err(to_py_err)?;
        Ok(PyReconciliationReport::from(report))
    }

    fn close_position(
        &self,
        py: Python<'_>,
        client: &Client,
        ticket: u64,
    ) -> PyResult<PyTradeResult> {
        let backend = &*client.inner;
        let res = py
            .detach(|| self.inner.close_position(backend, ticket))
            .map_err(to_py_err)?;
        Ok(PyTradeResult::from(res))
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (client, ticket, sl_mode="keep", sl_price=0.0, tp_mode="keep", tp_price=0.0, price_mode="keep", price=0.0, expiration_mode="keep", expiration=0.0, stoplimit_mode="keep", stoplimit=0.0))]
    fn modify_order(
        &self,
        py: Python<'_>,
        client: &Client,
        ticket: u64,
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
    ) -> PyResult<PyTradeResult> {
        let sl = parse_level(sl_mode, sl_price)?;
        let tp = parse_level(tp_mode, tp_price)?;
        let price_level = parse_level(price_mode, price)?;
        let expiration_level = parse_level(expiration_mode, expiration)?;
        let stoplimit_level = parse_level(stoplimit_mode, stoplimit)?;
        let backend = &*client.inner;
        let res = py
            .detach(|| {
                self.inner.modify_order(
                    backend,
                    ticket,
                    sl,
                    tp,
                    price_level,
                    expiration_level,
                    stoplimit_level,
                )
            })
            .map_err(to_py_err)?;
        Ok(PyTradeResult::from(res))
    }

    fn acknowledge_mismatch(&self, client_order_id: &str) -> PyResult<PyTrackedOrder> {
        self.inner
            .acknowledge_mismatch(client_order_id)
            .map(PyTrackedOrder::from)
            .map_err(to_py_err)
    }

    fn get_order(&self, client_order_id: &str) -> Option<PyTrackedOrder> {
        self.inner
            .get_order(client_order_id)
            .map(PyTrackedOrder::from)
    }

    fn export_orders(&self) -> Vec<PyTrackedOrder> {
        self.inner
            .export_orders()
            .into_iter()
            .map(PyTrackedOrder::from)
            .collect()
    }

    fn prune_settled_orders(&self, max_age_seconds: i64) -> usize {
        self.inner.prune_settled_orders(max_age_seconds)
    }
}

/// Derive the 13-character Crockford-base32 wire token for a `client_order_id`.
#[pyfunction]
pub fn wire_id(client_order_id: &str) -> String {
    rust_wire_id(client_order_id)
}

/// Extract the wire token from an MT5 `cid:<token>` order/position comment, if present.
#[pyfunction]
pub fn parse_wire_id(comment: &str) -> Option<&str> {
    rust_parse_wire_id(comment)
}

/// Return `True` if `comment` carries the wire token for `client_order_id`.
#[pyfunction]
pub fn comment_matches_client_order_id(comment: &str, client_order_id: &str) -> bool {
    rust_comment_matches_client_order_id(comment, client_order_id)
}

/// Register `OrderManager`, safety types, and wire-ID helpers on the Python module.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyUnknownBlockScope>()?;
    m.add_class::<PyLifecycleState>()?;
    m.add_class::<PyOrderState>()?;
    m.add_class::<PySafetyPolicy>()?;
    m.add_class::<PyRetryPolicy>()?;
    m.add_class::<PyTrackedOrder>()?;
    m.add_class::<PyReconciliationReport>()?;
    m.add_class::<PyOrderManager>()?;
    m.add_function(wrap_pyfunction!(wire_id, m)?)?;
    m.add_function(wrap_pyfunction!(parse_wire_id, m)?)?;
    m.add_function(wrap_pyfunction!(comment_matches_client_order_id, m)?)?;
    Ok(())
}
