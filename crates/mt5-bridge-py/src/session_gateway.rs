//! Session lifecycle streams, disconnect notifications, and supervised reconnecting client.

use std::future::Future;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyType;
use pyo3::IntoPyObjectExt;
use tokio::runtime::Runtime;
use tokio::sync::{broadcast, watch};

use mt5_bridge::gateway::{GatewayConfig, Mt5Gateway, Mt5GatewayHandle};
use mt5_bridge::position_book::{
    BookPosition, DealReason, PositionBook, PositionDeal, PositionState,
};
use mt5_bridge::reconciliation::{LifecycleState, OrderManager, StrategyMagic};
use mt5_bridge::session::SessionConfig;
use mt5_bridge::types::{OrderRequest, Tick};
use mt5_bridge::{Mt5Client, Mt5Error};

use crate::constants::{
    order_type_name, parse_filling_mode, parse_order_type, parse_timeframe, parse_trade_action,
    parse_type_time, PyFillingModeArg, PyOrderTypeArg, PyOrderTypeTimeArg, PyTimeframeArg,
    PyTradeActionArg,
};
use crate::errors::to_py_err;
use crate::order_manager::{PyLifecycleState, PyReconciliationReport, PyTrackedOrder};
use crate::runtime::SafeRuntime;
use crate::streaming::stream_runtime;
use crate::{parse_level, Client, PyDeal, PyPosition, PyRate, PyTick, PyTradeResult};

/// Reconnection and backoff settings for a supervised session.
#[pyclass(name = "SessionConfig", from_py_object)]
#[derive(Debug, Clone)]
pub struct PySessionConfig {
    #[pyo3(get, set)]
    pub initial_backoff_ms: u64,
    #[pyo3(get, set)]
    pub max_backoff_ms: u64,
    #[pyo3(get, set)]
    pub backoff_factor: f64,
    #[pyo3(get, set)]
    pub max_reconnect_attempts: Option<u32>,
}

impl Default for PySessionConfig {
    fn default() -> Self {
        Self {
            initial_backoff_ms: 100,
            max_backoff_ms: 10_000,
            backoff_factor: 2.0,
            max_reconnect_attempts: None,
        }
    }
}

impl PySessionConfig {
    fn validate(&self) -> pyo3::PyResult<()> {
        if self.initial_backoff_ms == 0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "initial_backoff_ms must be greater than 0",
            ));
        }
        if self.max_backoff_ms < self.initial_backoff_ms {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "max_backoff_ms must be greater than or equal to initial_backoff_ms",
            ));
        }
        if !self.backoff_factor.is_finite() || self.backoff_factor < 1.0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "backoff_factor must be a finite number greater than or equal to 1.0",
            ));
        }
        Ok(())
    }
}

impl TryFrom<PySessionConfig> for SessionConfig {
    type Error = pyo3::PyErr;

    fn try_from(c: PySessionConfig) -> pyo3::PyResult<Self> {
        c.validate()?;
        Ok(SessionConfig {
            initial_backoff: Duration::from_millis(c.initial_backoff_ms),
            max_backoff: Duration::from_millis(c.max_backoff_ms),
            backoff_factor: c.backoff_factor,
            max_reconnect_attempts: c.max_reconnect_attempts,
        })
    }
}

impl From<SessionConfig> for PySessionConfig {
    fn from(c: SessionConfig) -> Self {
        Self {
            initial_backoff_ms: c.initial_backoff.as_millis().min(u64::MAX as u128) as u64,
            max_backoff_ms: c.max_backoff.as_millis().min(u64::MAX as u128) as u64,
            backoff_factor: c.backoff_factor,
            max_reconnect_attempts: c.max_reconnect_attempts,
        }
    }
}

#[pymethods]
impl PySessionConfig {
    #[new]
    #[pyo3(signature = (
        initial_backoff_ms=100,
        max_backoff_ms=10_000,
        backoff_factor=2.0,
        max_reconnect_attempts=None,
    ))]
    fn new(
        initial_backoff_ms: u64,
        max_backoff_ms: u64,
        backoff_factor: f64,
        max_reconnect_attempts: Option<u32>,
    ) -> PyResult<Self> {
        let config = Self {
            initial_backoff_ms,
            max_backoff_ms,
            backoff_factor,
            max_reconnect_attempts,
        };
        config.validate()?;
        Ok(config)
    }

    fn __repr__(&self) -> String {
        format!(
            "SessionConfig(initial_backoff_ms={}, max_backoff_ms={}, backoff_factor={}, max_reconnect_attempts={:?})",
            self.initial_backoff_ms,
            self.max_backoff_ms,
            self.backoff_factor,
            self.max_reconnect_attempts
        )
    }
}

fn to_opt_duration(timeout_ms: Option<u64>) -> Option<Duration> {
    timeout_ms.map(Duration::from_millis)
}

async fn wait_ready_rx(
    mut rx: watch::Receiver<LifecycleState>,
    timeout: Option<Duration>,
) -> mt5_bridge::Result<()> {
    let wait = async {
        loop {
            if *rx.borrow_and_update() == LifecycleState::Ready {
                return Ok(());
            }
            rx.changed()
                .await
                .map_err(|_| Mt5Error::ChannelDisconnected)?;
        }
    };
    match timeout {
        Some(d) => tokio::time::timeout(d, wait)
            .await
            .map_err(|_| Mt5Error::Timeout {
                operation: "wait_ready".to_string(),
            })?,
        None => wait.await,
    }
}

fn state_lock(
    rx: &StdMutex<watch::Receiver<LifecycleState>>,
) -> std::sync::MutexGuard<'_, watch::Receiver<LifecycleState>> {
    rx.lock().unwrap_or_else(|p| p.into_inner())
}

fn clone_state_rx(
    rx: &Arc<StdMutex<watch::Receiver<LifecycleState>>>,
) -> watch::Receiver<LifecycleState> {
    state_lock(rx).clone()
}

fn current_state(rx: &StdMutex<watch::Receiver<LifecycleState>>) -> LifecycleState {
    *state_lock(rx).borrow()
}

fn try_recv_state(rx: &StdMutex<watch::Receiver<LifecycleState>>) -> Option<LifecycleState> {
    let mut guard = state_lock(rx);
    if guard.has_changed().unwrap_or(false) {
        Some(*guard.borrow_and_update())
    } else {
        None
    }
}

async fn recv_state(
    rx: Arc<StdMutex<watch::Receiver<LifecycleState>>>,
    timeout: Option<Duration>,
) -> Option<LifecycleState> {
    let mut waiter = {
        let mut guard = state_lock(&rx);
        if guard.has_changed().unwrap_or(false) {
            return Some(*guard.borrow_and_update());
        }
        guard.clone()
    };
    let fut = async {
        waiter.changed().await.ok()?;
        let mut guard = state_lock(&rx);
        let state = *guard.borrow_and_update();
        Some(state)
    };
    match timeout {
        Some(d) => tokio::time::timeout(d, fut).await.ok().flatten(),
        None => fut.await,
    }
}

/// Blocking stream of session lifecycle state changes.
#[pyclass(name = "SessionStateStream")]
pub struct PySessionStateStream {
    rx: Arc<StdMutex<watch::Receiver<LifecycleState>>>,
}

impl PySessionStateStream {
    fn from_receiver(mut rx: watch::Receiver<LifecycleState>) -> Self {
        rx.borrow_and_update();
        Self {
            rx: Arc::new(StdMutex::new(rx)),
        }
    }

    fn recv_sync(
        &self,
        py: Python<'_>,
        timeout_ms: Option<u64>,
    ) -> PyResult<Option<PyLifecycleState>> {
        let rt = stream_runtime()?;
        let rx = Arc::clone(&self.rx);
        let timeout = to_opt_duration(timeout_ms);
        let state = py.detach(|| rt.block_on(recv_state(rx, timeout)));
        Ok(state.map(PyLifecycleState::from))
    }
}

#[pymethods]
impl PySessionStateStream {
    /// Current lifecycle state without consuming a change event.
    #[getter]
    fn current(&self) -> PyLifecycleState {
        current_state(&self.rx).into()
    }

    fn latest(&self) -> PyLifecycleState {
        self.current()
    }

    /// Receive the next state change, or `None` on timeout/channel close.
    #[pyo3(signature = (timeout_ms=None))]
    fn recv(&self, py: Python<'_>, timeout_ms: Option<u64>) -> PyResult<Option<PyLifecycleState>> {
        self.recv_sync(py, timeout_ms)
    }

    /// Non-blocking check for a state change.
    fn try_recv(&self) -> Option<PyLifecycleState> {
        try_recv_state(&self.rx).map(PyLifecycleState::from)
    }

    /// Wait until the session reaches `LifecycleState.Ready`.
    #[pyo3(signature = (timeout_ms=5000))]
    fn wait_ready(&self, py: Python<'_>, timeout_ms: Option<u64>) -> PyResult<()> {
        let rt = stream_runtime()?;
        let rx = clone_state_rx(&self.rx);
        let timeout = to_opt_duration(timeout_ms);
        let wait = py.detach(|| rt.block_on(wait_ready_rx(rx, timeout)));
        wait.map_err(to_py_err)
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&self, py: Python<'_>) -> PyResult<Option<PyLifecycleState>> {
        self.recv_sync(py, None)
    }

    fn __repr__(&self) -> String {
        "SessionStateStream()".to_string()
    }
}

/// Asyncio stream of session lifecycle state changes.
#[pyclass(name = "AsyncSessionStateStream")]
pub struct PyAsyncSessionStateStream {
    rx: Arc<StdMutex<watch::Receiver<LifecycleState>>>,
    runtime: Arc<SafeRuntime>,
}

impl PyAsyncSessionStateStream {
    fn from_receiver(mut rx: watch::Receiver<LifecycleState>, runtime: Arc<SafeRuntime>) -> Self {
        rx.borrow_and_update();
        Self {
            rx: Arc::new(StdMutex::new(rx)),
            runtime,
        }
    }
}

#[pymethods]
impl PyAsyncSessionStateStream {
    #[getter]
    fn current(&self) -> PyLifecycleState {
        current_state(&self.rx).into()
    }

    fn latest(&self) -> PyLifecycleState {
        self.current()
    }

    #[pyo3(signature = (timeout_ms=None))]
    async fn recv(&self, timeout_ms: Option<u64>) -> PyResult<Option<PyLifecycleState>> {
        let rx = Arc::clone(&self.rx);
        let timeout = to_opt_duration(timeout_ms);
        let state = self
            .runtime
            .spawn(recv_state(rx, timeout))
            .await
            .map_err(|e| PyRuntimeError::new_err(format!("join error: {e}")))?;
        Ok(state.map(PyLifecycleState::from))
    }

    fn try_recv(&self) -> Option<PyLifecycleState> {
        try_recv_state(&self.rx).map(PyLifecycleState::from)
    }

    #[pyo3(signature = (timeout_ms=5000))]
    async fn wait_ready(&self, timeout_ms: Option<u64>) -> PyResult<()> {
        let rx = clone_state_rx(&self.rx);
        let timeout = to_opt_duration(timeout_ms);
        let wait = self
            .runtime
            .spawn(wait_ready_rx(rx, timeout))
            .await
            .map_err(|e| PyRuntimeError::new_err(format!("join error: {e}")))?;
        wait.map_err(to_py_err)
    }

    fn __aiter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __anext__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let rx = Arc::clone(&self.rx);
        let runtime = Arc::clone(&self.runtime);
        let coroutine = pyo3::impl_::coroutine::new_coroutine(
            pyo3::intern!(py, "__anext__"),
            None,
            None,
            async move {
                let assume_attached =
                    unsafe { pyo3::impl_::coroutine::AssumeAttachedInCoroutine::new() };
                let state = runtime
                    .spawn(recv_state(rx, None))
                    .await
                    .map_err(|e| PyRuntimeError::new_err(format!("join error: {e}")))?;
                let py = assume_attached.py();
                match state {
                    Some(state) => PyLifecycleState::from(state).into_py_any(py),
                    None => Err(pyo3::exceptions::PyStopAsyncIteration::new_err(())),
                }
            },
        );
        Ok(Py::new(py, coroutine)?.into_any())
    }

    fn __repr__(&self) -> String {
        "AsyncSessionStateStream()".to_string()
    }
}

struct DisconnectReceiverGuard {
    slot: Arc<StdMutex<Option<broadcast::Receiver<()>>>>,
    receiver: Option<broadcast::Receiver<()>>,
}

impl DisconnectReceiverGuard {
    fn take(slot: Arc<StdMutex<Option<broadcast::Receiver<()>>>>) -> Option<Self> {
        let receiver = slot.lock().unwrap_or_else(|p| p.into_inner()).take()?;
        Some(Self {
            slot,
            receiver: Some(receiver),
        })
    }

    fn receiver_mut(&mut self) -> Option<&mut broadcast::Receiver<()>> {
        self.receiver.as_mut()
    }
}

impl Drop for DisconnectReceiverGuard {
    fn drop(&mut self) {
        if let Some(receiver) = self.receiver.take() {
            let mut slot = self.slot.lock().unwrap_or_else(|p| p.into_inner());
            if slot.is_none() {
                *slot = Some(receiver);
            }
        }
    }
}

async fn recv_disconnect(
    slot: Arc<StdMutex<Option<broadcast::Receiver<()>>>>,
    timeout: Option<Duration>,
) -> bool {
    let Some(mut guard) = DisconnectReceiverGuard::take(slot) else {
        return false;
    };
    let Some(receiver) = guard.receiver_mut() else {
        return false;
    };
    let fut = async {
        match receiver.recv().await {
            Ok(()) | Err(broadcast::error::RecvError::Lagged(_)) => true,
            Err(broadcast::error::RecvError::Closed) => false,
        }
    };
    match timeout {
        Some(d) => tokio::time::timeout(d, fut).await.unwrap_or(false),
        None => fut.await,
    }
}

fn try_recv_disconnect(slot: &StdMutex<Option<broadcast::Receiver<()>>>) -> bool {
    let mut guard = slot.lock().unwrap_or_else(|p| p.into_inner());
    match guard.as_mut() {
        Some(receiver) => match receiver.try_recv() {
            Ok(()) | Err(broadcast::error::TryRecvError::Lagged(_)) => true,
            Err(broadcast::error::TryRecvError::Empty | broadcast::error::TryRecvError::Closed) => {
                false
            }
        },
        None => false,
    }
}

/// Blocking disconnect-notification subscription. `recv` returns `True` when a
/// disconnect notification arrives and `False` on timeout or channel close.
#[pyclass(name = "DisconnectSubscription")]
pub struct PyDisconnectSubscription {
    slot: Arc<StdMutex<Option<broadcast::Receiver<()>>>>,
}

impl PyDisconnectSubscription {
    fn from_receiver(rx: broadcast::Receiver<()>) -> Self {
        Self {
            slot: Arc::new(StdMutex::new(Some(rx))),
        }
    }
}

#[pymethods]
impl PyDisconnectSubscription {
    #[pyo3(signature = (timeout_ms=None))]
    fn recv(&self, py: Python<'_>, timeout_ms: Option<u64>) -> PyResult<bool> {
        let rt = stream_runtime()?;
        let slot = Arc::clone(&self.slot);
        let timeout = to_opt_duration(timeout_ms);
        Ok(py.detach(|| rt.block_on(recv_disconnect(slot, timeout))))
    }

    fn try_recv(&self) -> bool {
        try_recv_disconnect(&self.slot)
    }

    fn __repr__(&self) -> String {
        "DisconnectSubscription()".to_string()
    }
}

/// Asyncio disconnect-notification subscription.
#[pyclass(name = "AsyncDisconnectSubscription")]
pub struct PyAsyncDisconnectSubscription {
    slot: Arc<StdMutex<Option<broadcast::Receiver<()>>>>,
    runtime: Arc<SafeRuntime>,
}

impl PyAsyncDisconnectSubscription {
    fn from_receiver(rx: broadcast::Receiver<()>, runtime: Arc<SafeRuntime>) -> Self {
        Self {
            slot: Arc::new(StdMutex::new(Some(rx))),
            runtime,
        }
    }
}

#[pymethods]
impl PyAsyncDisconnectSubscription {
    #[pyo3(signature = (timeout_ms=None))]
    async fn recv(&self, timeout_ms: Option<u64>) -> PyResult<bool> {
        let slot = Arc::clone(&self.slot);
        let timeout = to_opt_duration(timeout_ms);
        self.runtime
            .spawn(recv_disconnect(slot, timeout))
            .await
            .map_err(|e| PyRuntimeError::new_err(format!("join error: {e}")))
    }

    fn try_recv(&self) -> bool {
        try_recv_disconnect(&self.slot)
    }

    fn __repr__(&self) -> String {
        "AsyncDisconnectSubscription()".to_string()
    }
}

impl From<PyTick> for Tick {
    fn from(t: PyTick) -> Self {
        Self {
            symbol: t.symbol,
            time_msc: t.time_msc,
            time: t.time,
            bid: t.bid,
            ask: t.ask,
            last: t.last,
            volume: t.volume,
            flags: t.flags,
            volume_real: t.volume_real,
            event_seq: t.event_seq,
        }
    }
}

#[pymethods]
impl Client {
    /// Current session lifecycle state.
    fn session_state(&self) -> PyLifecycleState {
        let session = self.inner.session();
        let state = session.lock().unwrap_or_else(|p| p.into_inner()).state();
        state.into()
    }

    /// Whether the session is reconciled and ready for trading.
    fn is_ready(&self) -> bool {
        let session = self.inner.session();
        let ready = session.lock().unwrap_or_else(|p| p.into_inner()).is_ready();
        ready
    }

    fn is_session_ready(&self) -> bool {
        self.is_ready()
    }

    /// Subscribe to lifecycle state changes.
    fn session_state_stream(&self) -> PySessionStateStream {
        let session = self.inner.session();
        let rx = session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .state_stream();
        PySessionStateStream::from_receiver(rx)
    }

    /// Block until the session reaches `LifecycleState.Ready`.
    #[pyo3(signature = (timeout_ms=5000))]
    fn wait_ready(&self, py: Python<'_>, timeout_ms: Option<u64>) -> PyResult<()> {
        let session = self.inner.session();
        let rx = session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .state_stream();
        let rt = stream_runtime()?;
        let timeout = to_opt_duration(timeout_ms);
        let res = py.detach(|| rt.block_on(wait_ready_rx(rx, timeout)));
        res.map_err(to_py_err)
    }

    /// Subscribe to pipe disconnect notifications.
    fn subscribe_disconnect(&self) -> PyDisconnectSubscription {
        PyDisconnectSubscription::from_receiver(self.inner.subscribe_disconnect())
    }
}

#[pymethods]
impl crate::AsyncClient {
    fn session_state(&self) -> PyLifecycleState {
        let session = self.inner.session();
        let state = session.lock().unwrap_or_else(|p| p.into_inner()).state();
        state.into()
    }

    fn is_ready(&self) -> bool {
        let session = self.inner.session();
        let ready = session.lock().unwrap_or_else(|p| p.into_inner()).is_ready();
        ready
    }

    fn is_session_ready(&self) -> bool {
        self.is_ready()
    }

    fn session_state_stream(&self) -> PyAsyncSessionStateStream {
        let session = self.inner.session();
        let rx = session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .state_stream();
        PyAsyncSessionStateStream::from_receiver(rx, Arc::clone(&self.runtime))
    }

    #[pyo3(signature = (timeout_ms=5000))]
    async fn wait_ready(&self, timeout_ms: Option<u64>) -> PyResult<()> {
        let session = self.inner.session();
        let rx = session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .state_stream();
        let timeout = to_opt_duration(timeout_ms);
        let res = self
            .runtime
            .spawn(wait_ready_rx(rx, timeout))
            .await
            .map_err(|e| PyRuntimeError::new_err(format!("join error: {e}")))?;
        res.map_err(to_py_err)
    }

    fn subscribe_disconnect(&self) -> PyAsyncDisconnectSubscription {
        PyAsyncDisconnectSubscription::from_receiver(
            self.inner.subscribe_disconnect(),
            Arc::clone(&self.runtime),
        )
    }
}

fn tick_lock(
    rx: &StdMutex<watch::Receiver<Option<Tick>>>,
) -> std::sync::MutexGuard<'_, watch::Receiver<Option<Tick>>> {
    rx.lock().unwrap_or_else(|p| p.into_inner())
}

fn current_conflated_tick(rx: &StdMutex<watch::Receiver<Option<Tick>>>) -> Option<Tick> {
    tick_lock(rx).borrow().clone()
}

fn try_recv_conflated_tick(rx: &StdMutex<watch::Receiver<Option<Tick>>>) -> Option<Tick> {
    let mut guard = tick_lock(rx);
    if guard.has_changed().unwrap_or(false) {
        guard.borrow_and_update().clone()
    } else {
        None
    }
}

async fn recv_conflated_tick(
    rx: Arc<StdMutex<watch::Receiver<Option<Tick>>>>,
    timeout: Option<Duration>,
) -> Option<Tick> {
    let mut waiter = {
        let mut guard = tick_lock(&rx);
        if guard.has_changed().unwrap_or(false) {
            return guard.borrow_and_update().clone();
        }
        guard.clone()
    };
    let fut = async {
        waiter.changed().await.ok()?;
        let mut guard = tick_lock(&rx);
        let tick = guard.borrow_and_update().clone();
        tick
    };
    match timeout {
        Some(d) => tokio::time::timeout(d, fut).await.ok().flatten(),
        None => fut.await,
    }
}

/// Conflated latest-tick subscription backed by a watch channel. Slow consumers
/// receive only the newest quote instead of a backlog.
#[pyclass(name = "ConflatedTickSubscription")]
pub struct PyConflatedTickSubscription {
    rx: Arc<StdMutex<watch::Receiver<Option<Tick>>>>,
    runtime: Arc<SafeRuntime>,
    symbol: String,
}

#[pymethods]
impl PyConflatedTickSubscription {
    #[getter]
    fn symbol(&self) -> &str {
        &self.symbol
    }

    /// Latest conflated tick, if one has been dispatched.
    fn latest(&self) -> Option<PyTick> {
        current_conflated_tick(&self.rx).map(PyTick::from)
    }

    /// Wait for the next conflated tick update, or `None` on timeout/close.
    #[pyo3(signature = (timeout_ms=None))]
    async fn recv(&self, timeout_ms: Option<u64>) -> PyResult<Option<PyTick>> {
        let rx = Arc::clone(&self.rx);
        let timeout = to_opt_duration(timeout_ms);
        let tick = self
            .runtime
            .spawn(recv_conflated_tick(rx, timeout))
            .await
            .map_err(|e| PyRuntimeError::new_err(format!("join error: {e}")))?;
        Ok(tick.map(PyTick::from))
    }

    fn try_recv(&self) -> Option<PyTick> {
        try_recv_conflated_tick(&self.rx).map(PyTick::from)
    }

    fn __aiter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __anext__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let rx = Arc::clone(&self.rx);
        let runtime = Arc::clone(&self.runtime);
        let coroutine = pyo3::impl_::coroutine::new_coroutine(
            pyo3::intern!(py, "__anext__"),
            None,
            None,
            async move {
                let assume_attached =
                    unsafe { pyo3::impl_::coroutine::AssumeAttachedInCoroutine::new() };
                let tick = runtime
                    .spawn(recv_conflated_tick(rx, None))
                    .await
                    .map_err(|e| PyRuntimeError::new_err(format!("join error: {e}")))?;
                let py = assume_attached.py();
                match tick {
                    Some(tick) => PyTick::from(tick).into_py_any(py),
                    None => Err(pyo3::exceptions::PyStopAsyncIteration::new_err(())),
                }
            },
        );
        Ok(Py::new(py, coroutine)?.into_any())
    }

    fn __repr__(&self) -> String {
        format!("ConflatedTickSubscription(symbol={})", self.symbol)
    }
}

fn position_state_name(state: PositionState) -> &'static str {
    match state {
        PositionState::Pending => "pending",
        PositionState::Open => "open",
        PositionState::Closing => "closing",
        PositionState::Closed => "closed",
        PositionState::Unknown => "unknown",
    }
}

fn deal_reason_name(reason: DealReason) -> String {
    match reason {
        DealReason::Client => "client".to_string(),
        DealReason::Mobile => "mobile".to_string(),
        DealReason::Web => "web".to_string(),
        DealReason::Expert => "expert".to_string(),
        DealReason::StopLoss => "stop_loss".to_string(),
        DealReason::TakeProfit => "take_profit".to_string(),
        DealReason::StopOut => "stop_out".to_string(),
        DealReason::Rollover => "rollover".to_string(),
        DealReason::VMargin => "v_margin".to_string(),
        DealReason::Split => "split".to_string(),
        DealReason::CorporateAction => "corporate_action".to_string(),
        DealReason::Unknown(code) => format!("unknown({code})"),
    }
}

fn deal_entry_name(entry: mt5_bridge::types::DealEntry) -> &'static str {
    match entry {
        mt5_bridge::types::DealEntry::In => "in",
        mt5_bridge::types::DealEntry::Out => "out",
        mt5_bridge::types::DealEntry::InOut => "inout",
        mt5_bridge::types::DealEntry::OutBy => "out_by",
        mt5_bridge::types::DealEntry::Other => "other",
    }
}

/// Deal recorded against a position in the gateway position book.
#[pyclass(name = "BookDeal", from_py_object)]
#[derive(Debug, Clone)]
pub struct PyBookDeal {
    #[pyo3(get)]
    pub deal_ticket: u64,
    #[pyo3(get)]
    pub order_ticket: u64,
    #[pyo3(get)]
    pub position_ticket: u64,
    #[pyo3(get)]
    pub time: i64,
    #[pyo3(get)]
    pub entry: String,
    #[pyo3(get)]
    pub direction: String,
    #[pyo3(get)]
    pub volume: f64,
    #[pyo3(get)]
    pub price: f64,
    #[pyo3(get)]
    pub reason: String,
    #[pyo3(get)]
    pub comment: String,
}

impl From<PositionDeal> for PyBookDeal {
    fn from(d: PositionDeal) -> Self {
        Self {
            deal_ticket: d.deal_ticket,
            order_ticket: d.order_ticket,
            position_ticket: d.position_ticket,
            time: d.time,
            entry: deal_entry_name(d.entry).to_string(),
            direction: order_type_name(d.direction).to_string(),
            volume: d.volume,
            price: d.price,
            reason: deal_reason_name(d.reason),
            comment: d.comment,
        }
    }
}

/// Snapshot of a position tracked by the gateway position book.
#[pyclass(name = "BookPosition", from_py_object)]
#[derive(Debug, Clone)]
pub struct PyBookPosition {
    #[pyo3(get)]
    pub position_ticket: u64,
    #[pyo3(get)]
    pub magic: u64,
    #[pyo3(get)]
    pub symbol: String,
    #[pyo3(get)]
    pub direction: String,
    #[pyo3(get)]
    pub volume: f64,
    #[pyo3(get)]
    pub initial_volume: f64,
    #[pyo3(get)]
    pub entry_price: f64,
    #[pyo3(get)]
    pub average_entry_price: f64,
    #[pyo3(get)]
    pub entry_time: i64,
    #[pyo3(get)]
    pub stop_loss: f64,
    #[pyo3(get)]
    pub take_profit: f64,
    #[pyo3(get)]
    pub state: String,
    #[pyo3(get)]
    pub deals: Vec<PyBookDeal>,
    #[pyo3(get)]
    pub exit_price: Option<f64>,
    #[pyo3(get)]
    pub exit_time: Option<i64>,
    #[pyo3(get)]
    pub exit_reason: Option<String>,
    #[pyo3(get)]
    pub last_deal_ticket: u64,
    #[pyo3(get)]
    pub last_updated: i64,
    #[pyo3(get)]
    pub realized_profit: f64,
}

impl From<&BookPosition> for PyBookPosition {
    fn from(p: &BookPosition) -> Self {
        Self {
            position_ticket: p.position_ticket,
            magic: p.magic,
            symbol: p.symbol.clone(),
            direction: order_type_name(p.direction).to_string(),
            volume: p.volume,
            initial_volume: p.initial_volume,
            entry_price: p.entry_price,
            average_entry_price: p.average_entry_price(),
            entry_time: p.entry_time,
            stop_loss: p.stop_loss,
            take_profit: p.take_profit,
            state: position_state_name(p.state).to_string(),
            deals: p.deals.iter().cloned().map(PyBookDeal::from).collect(),
            exit_price: p.exit_price,
            exit_time: p.exit_time,
            exit_reason: p.exit_reason.map(deal_reason_name),
            last_deal_ticket: p.last_deal_ticket,
            last_updated: p.last_updated,
            realized_profit: p.realized_profit(),
        }
    }
}

#[pymethods]
impl PyBookPosition {
    fn __repr__(&self) -> String {
        format!(
            "BookPosition(ticket={}, symbol={}, direction={}, volume={}, state={})",
            self.position_ticket, self.symbol, self.direction, self.volume, self.state
        )
    }
}

/// Authoritative gateway position book snapshot.
#[pyclass(name = "PositionBook")]
#[derive(Debug, Clone, Default)]
pub struct PyPositionBook {
    #[pyo3(get)]
    pub open_positions: Vec<PyBookPosition>,
    #[pyo3(get)]
    pub closed_positions: Vec<PyBookPosition>,
    #[pyo3(get)]
    pub has_unknown: bool,
}

impl From<PositionBook> for PyPositionBook {
    fn from(book: PositionBook) -> Self {
        let mut open: Vec<PyBookPosition> = book
            .open_positions()
            .into_iter()
            .map(PyBookPosition::from)
            .collect();
        open.sort_by_key(|p| p.position_ticket);
        let mut closed: Vec<PyBookPosition> = book
            .closed_positions()
            .values()
            .map(PyBookPosition::from)
            .collect();
        closed.sort_by_key(|p| p.position_ticket);
        Self {
            open_positions: open,
            closed_positions: closed,
            has_unknown: book.has_unknown(),
        }
    }
}

#[pymethods]
impl PyPositionBook {
    fn get(&self, ticket: u64) -> Option<PyBookPosition> {
        self.open_positions
            .iter()
            .chain(self.closed_positions.iter())
            .find(|p| p.position_ticket == ticket)
            .cloned()
    }

    fn __repr__(&self) -> String {
        format!(
            "PositionBook(open={}, closed={}, has_unknown={})",
            self.open_positions.len(),
            self.closed_positions.len(),
            self.has_unknown
        )
    }
}

/// Supervised reconnecting client backed by `Mt5Gateway`. Reconnects automatically
/// with exponential backoff, serializes commands by priority, and conflates ticks.
#[pyclass(name = "ReconnectingClient")]
#[derive(Clone)]
pub struct PyReconnectingClient {
    handle: Mt5GatewayHandle,
    runtime: Arc<SafeRuntime>,
    join_handle: Arc<StdMutex<Option<tokio::task::JoinHandle<()>>>>,
    strategy_magic: u64,
}

impl PyReconnectingClient {
    fn spawn_with_connector<C>(
        connector: C,
        strategy_magic: u64,
        session_config: SessionConfig,
        runtime: Arc<SafeRuntime>,
    ) -> PyResult<Self>
    where
        C: mt5_bridge::Connector<Mt5Client> + 'static,
    {
        let magic = StrategyMagic::new(strategy_magic).map_err(to_py_err)?;
        let manager = OrderManager::new(magic);
        let config = GatewayConfig {
            session: session_config,
            ..Default::default()
        };
        let (handle, join_handle) = {
            let _guard = runtime.enter();
            Mt5Gateway::spawn_supervised_with_config(connector, manager, config)
        };
        Ok(Self {
            handle,
            runtime,
            join_handle: Arc::new(StdMutex::new(Some(join_handle))),
            strategy_magic,
        })
    }

    #[cfg(feature = "testing")]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn connect_fake_with_config(
        balance: f64,
        equity: f64,
        currency: &str,
        reject_retcode: Option<u32>,
        disconnect_on_order_send: bool,
        execute_before_disconnect: bool,
        order_delay_ms: u64,
        strategy_magic: u64,
        initial_backoff_ms: u64,
        max_backoff_ms: u64,
        backoff_factor: f64,
        max_reconnect_attempts: Option<u32>,
        config: Option<PySessionConfig>,
    ) -> PyResult<Self> {
        let fake_cfg = mt5_bridge::testing::FakeEaConfig {
            balance,
            equity,
            currency: currency.to_string(),
            reject_retcode,
            disconnect_on_order_send,
            execute_before_disconnect,
            order_delay_ms,
            ..Default::default()
        };
        let connector = move || mt5_bridge::testing::FakeEaServer::connect(fake_cfg.clone());
        let cfg = session_config_from_args(
            initial_backoff_ms,
            max_backoff_ms,
            backoff_factor,
            max_reconnect_attempts,
            config,
        )?;
        Self::from_connector(connector, strategy_magic, cfg)
    }

    fn from_connector<C>(connector: C, strategy_magic: u64, config: SessionConfig) -> PyResult<Self>
    where
        C: mt5_bridge::Connector<Mt5Client> + 'static,
    {
        let runtime = SafeRuntime::new(Runtime::new().map_err(|e| {
            PyRuntimeError::new_err(format!("failed to create Tokio runtime: {e}"))
        })?);
        Self::spawn_with_connector(connector, strategy_magic, config, runtime)
    }

    async fn run_gateway<F, T>(&self, future: F) -> PyResult<T>
    where
        F: Future<Output = mt5_bridge::Result<T>> + Send + 'static,
        T: Send + 'static,
    {
        let res = self
            .runtime
            .spawn(future)
            .await
            .map_err(|e| PyRuntimeError::new_err(format!("join error: {e}")))?;
        res.map_err(to_py_err)
    }
}

fn session_config_from_args(
    initial_backoff_ms: u64,
    max_backoff_ms: u64,
    backoff_factor: f64,
    max_reconnect_attempts: Option<u32>,
    config: Option<PySessionConfig>,
) -> PyResult<SessionConfig> {
    match config {
        Some(c) => c.try_into(),
        None => PySessionConfig {
            initial_backoff_ms,
            max_backoff_ms,
            backoff_factor,
            max_reconnect_attempts,
        }
        .try_into(),
    }
}

#[cfg(windows)]
fn connect_pipe_result(
    pipe_name: &str,
    login: i64,
    password: &str,
    server: &str,
) -> mt5_bridge::Result<Mt5Client> {
    Mt5Client::connect_with_pipe(pipe_name, login, password, server)
}

#[cfg(not(windows))]
fn connect_pipe_result(
    _pipe_name: &str,
    _login: i64,
    _password: &str,
    _server: &str,
) -> mt5_bridge::Result<Mt5Client> {
    Err(Mt5Error::Other(
        "Named Pipe transport is only supported on Windows".to_string(),
    ))
}

#[pymethods]
impl PyReconnectingClient {
    #[classmethod]
    #[pyo3(signature = (
        secret,
        *,
        strategy_magic=mt5_bridge::EA_DEFAULT_MAGIC,
        initial_backoff_ms=100,
        max_backoff_ms=10_000,
        backoff_factor=2.0,
        max_reconnect_attempts=None,
        config=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn connect_with_secret(
        _cls: &Bound<'_, PyType>,
        secret: &str,
        strategy_magic: u64,
        initial_backoff_ms: u64,
        max_backoff_ms: u64,
        backoff_factor: f64,
        max_reconnect_attempts: Option<u32>,
        config: Option<PySessionConfig>,
    ) -> PyResult<Self> {
        let secret = secret.to_string();
        let connector = move || Mt5Client::connect_with_secret(&secret);
        let cfg = session_config_from_args(
            initial_backoff_ms,
            max_backoff_ms,
            backoff_factor,
            max_reconnect_attempts,
            config,
        )?;
        Self::from_connector(connector, strategy_magic, cfg)
    }

    #[classmethod]
    #[pyo3(signature = (
        login,
        password,
        server,
        *,
        strategy_magic=mt5_bridge::EA_DEFAULT_MAGIC,
        initial_backoff_ms=100,
        max_backoff_ms=10_000,
        backoff_factor=2.0,
        max_reconnect_attempts=None,
        config=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn connect(
        _cls: &Bound<'_, PyType>,
        login: i64,
        password: &str,
        server: &str,
        strategy_magic: u64,
        initial_backoff_ms: u64,
        max_backoff_ms: u64,
        backoff_factor: f64,
        max_reconnect_attempts: Option<u32>,
        config: Option<PySessionConfig>,
    ) -> PyResult<Self> {
        let password = password.to_string();
        let server = server.to_string();
        let connector = move || Mt5Client::connect(login, &password, &server);
        let cfg = session_config_from_args(
            initial_backoff_ms,
            max_backoff_ms,
            backoff_factor,
            max_reconnect_attempts,
            config,
        )?;
        Self::from_connector(connector, strategy_magic, cfg)
    }

    #[classmethod]
    #[pyo3(signature = (
        pipe_name,
        secret=None,
        login=0,
        password="",
        server="",
        *,
        strategy_magic=mt5_bridge::EA_DEFAULT_MAGIC,
        initial_backoff_ms=100,
        max_backoff_ms=10_000,
        backoff_factor=2.0,
        max_reconnect_attempts=None,
        config=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn connect_with_pipe(
        _cls: &Bound<'_, PyType>,
        pipe_name: &str,
        secret: Option<&str>,
        login: i64,
        password: &str,
        server: &str,
        strategy_magic: u64,
        initial_backoff_ms: u64,
        max_backoff_ms: u64,
        backoff_factor: f64,
        max_reconnect_attempts: Option<u32>,
        config: Option<PySessionConfig>,
    ) -> PyResult<Self> {
        let pipe_name = pipe_name.to_string();
        let effective_password = secret.unwrap_or(password).to_string();
        let server = server.to_string();
        let connector =
            move || connect_pipe_result(&pipe_name, login, &effective_password, &server);
        let cfg = session_config_from_args(
            initial_backoff_ms,
            max_backoff_ms,
            backoff_factor,
            max_reconnect_attempts,
            config,
        )?;
        Self::from_connector(connector, strategy_magic, cfg)
    }

    #[classmethod]
    #[pyo3(signature = (
        *,
        balance=10_000.0,
        equity=10_000.0,
        currency="USD",
        reject_retcode=None,
        disconnect_on_order_send=false,
        execute_before_disconnect=false,
        order_delay_ms=0,
        strategy_magic=mt5_bridge::EA_DEFAULT_MAGIC,
        initial_backoff_ms=100,
        max_backoff_ms=10_000,
        backoff_factor=2.0,
        max_reconnect_attempts=None,
        config=None,
    ))]
    #[cfg(feature = "testing")]
    #[allow(clippy::too_many_arguments)]
    fn connect_fake(
        _cls: &Bound<'_, PyType>,
        balance: f64,
        equity: f64,
        currency: &str,
        reject_retcode: Option<u32>,
        disconnect_on_order_send: bool,
        execute_before_disconnect: bool,
        order_delay_ms: u64,
        strategy_magic: u64,
        initial_backoff_ms: u64,
        max_backoff_ms: u64,
        backoff_factor: f64,
        max_reconnect_attempts: Option<u32>,
        config: Option<PySessionConfig>,
    ) -> PyResult<Self> {
        Self::connect_fake_with_config(
            balance,
            equity,
            currency,
            reject_retcode,
            disconnect_on_order_send,
            execute_before_disconnect,
            order_delay_ms,
            strategy_magic,
            initial_backoff_ms,
            max_backoff_ms,
            backoff_factor,
            max_reconnect_attempts,
            config,
        )
    }

    #[getter]
    fn strategy_magic(&self) -> u64 {
        self.strategy_magic
    }

    fn state(&self) -> PyLifecycleState {
        self.handle.state().into()
    }

    fn lifecycle_state(&self) -> PyLifecycleState {
        self.handle.state().into()
    }

    fn is_ready(&self) -> bool {
        self.handle.is_ready()
    }

    fn session_state(&self) -> PyLifecycleState {
        self.handle.state().into()
    }

    fn state_stream(&self) -> PyAsyncSessionStateStream {
        PyAsyncSessionStateStream::from_receiver(
            self.handle.state_stream(),
            Arc::clone(&self.runtime),
        )
    }

    fn session_state_stream(&self) -> PyAsyncSessionStateStream {
        self.state_stream()
    }

    fn is_session_ready(&self) -> bool {
        self.handle.is_ready()
    }

    #[pyo3(signature = (timeout_ms=None))]
    async fn wait_ready(&self, timeout_ms: Option<u64>) -> PyResult<()> {
        let rx = self.handle.state_stream();
        let timeout = to_opt_duration(timeout_ms);
        self.run_gateway(wait_ready_rx(rx, timeout)).await
    }

    async fn account_info(&self) -> PyResult<crate::PyAccountInfo> {
        let handle = self.handle.clone();
        let info = self
            .run_gateway(async move { handle.account_info().await })
            .await?;
        Ok(crate::PyAccountInfo::from(info))
    }

    async fn terminal_info(&self) -> PyResult<crate::PyTerminalInfo> {
        let handle = self.handle.clone();
        let info = self
            .run_gateway(async move { handle.terminal_info().await })
            .await?;
        Ok(crate::PyTerminalInfo::from(info))
    }

    async fn version(&self) -> PyResult<crate::PyVersionInfo> {
        let handle = self.handle.clone();
        let info = self
            .run_gateway(async move { handle.version().await })
            .await?;
        Ok(crate::PyVersionInfo::from(info))
    }

    async fn ping(&self) -> PyResult<()> {
        let handle = self.handle.clone();
        self.run_gateway(async move { handle.ping().await }).await
    }

    #[pyo3(signature = (magic=None, symbol=None))]
    async fn positions(
        &self,
        magic: Option<u64>,
        symbol: Option<&str>,
    ) -> PyResult<Vec<PyPosition>> {
        let handle = self.handle.clone();
        let symbol = symbol.map(str::to_string);
        let positions = self
            .run_gateway(async move { handle.positions_filtered(magic, symbol.as_deref()).await })
            .await?;
        Ok(positions.into_iter().map(PyPosition::from).collect())
    }

    #[pyo3(signature = (magic=None, symbol=None))]
    async fn pending_orders(
        &self,
        magic: Option<u64>,
        symbol: Option<&str>,
    ) -> PyResult<Vec<crate::PyWorkingOrder>> {
        let handle = self.handle.clone();
        let symbol = symbol.map(str::to_string);
        let orders = self
            .run_gateway(async move {
                handle
                    .pending_orders_filtered(magic, symbol.as_deref())
                    .await
            })
            .await?;
        Ok(orders
            .into_iter()
            .map(crate::PyWorkingOrder::from)
            .collect())
    }

    #[pyo3(signature = (from_, to, magic=None, symbol=None))]
    async fn deals(
        &self,
        from_: i64,
        to: i64,
        magic: Option<u64>,
        symbol: Option<&str>,
    ) -> PyResult<Vec<PyDeal>> {
        let handle = self.handle.clone();
        let symbol = symbol.map(str::to_string);
        let deals = self
            .run_gateway(async move {
                handle
                    .deals_filtered(from_, to, magic, symbol.as_deref())
                    .await
            })
            .await?;
        Ok(deals.into_iter().map(PyDeal::from).collect())
    }

    async fn reconcile(&self) -> PyResult<PyReconciliationReport> {
        let handle = self.handle.clone();
        let report = self
            .run_gateway(async move { handle.reconcile().await })
            .await?;
        Ok(PyReconciliationReport::from(report))
    }

    /// Look up a locally tracked order by client order ID without querying the broker.
    async fn get_order(&self, client_order_id: String) -> PyResult<Option<PyTrackedOrder>> {
        let handle = self.handle.clone();
        let tracked = self
            .run_gateway(async move { handle.get_order(&client_order_id).await })
            .await?;
        Ok(tracked.map(PyTrackedOrder::from))
    }

    /// Export all locally tracked orders without querying the broker.
    async fn export_orders(&self) -> PyResult<Vec<PyTrackedOrder>> {
        let handle = self.handle.clone();
        let tracked = self
            .run_gateway(async move { handle.export_orders().await })
            .await?;
        Ok(tracked.into_iter().map(PyTrackedOrder::from).collect())
    }

    async fn position_book(&self) -> PyResult<PyPositionBook> {
        let handle = self.handle.clone();
        let book = self
            .run_gateway(async move { handle.position_book().await })
            .await?;
        Ok(PyPositionBook::from(book))
    }

    async fn copy_rates(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from_: i64,
        to: i64,
    ) -> PyResult<Vec<PyRate>> {
        let tf = parse_timeframe(timeframe)?;
        let symbol = symbol.to_string();
        let handle = self.handle.clone();
        let result = self
            .run_gateway(async move { handle.copy_rates(&symbol, tf, from_, to).await })
            .await?;
        Ok(result.rates.into_iter().map(PyRate::from).collect())
    }

    #[pyo3(signature = (
        symbol,
        order_type,
        volume,
        price=0.0,
        sl=0.0,
        tp=0.0,
        comment="",
        deviation=None,
        expiration=None,
        client_order_id=None,
        type_filling=None,
        stop_limit=0.0,
        type_time=None,
        position=None,
        position_by=None,
        trade_action=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    async fn submit_order(
        &self,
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
        let order_type = parse_order_type(order_type)?;
        let filling = type_filling.map(parse_filling_mode).transpose()?;
        let time_policy = type_time.map(parse_type_time).transpose()?;
        let action_policy = trade_action.map(parse_trade_action).transpose()?;
        let req = OrderRequest {
            symbol: symbol.to_string(),
            order_type,
            volume,
            price,
            stop_loss: sl,
            take_profit: tp,
            comment: comment.to_string(),
            deviation,
            expiration,
            magic: Some(self.strategy_magic),
            client_order_id,
            stop_limit,
            type_filling: filling,
            type_time: time_policy,
            position,
            position_by,
            trade_action: action_policy,
        };
        let handle = self.handle.clone();
        let tracked = self
            .run_gateway(async move { handle.submit_order(req).await })
            .await?;
        Ok(PyTrackedOrder::from(tracked))
    }

    #[pyo3(signature = (ticket, magic=0))]
    async fn close_position(&self, ticket: u64, magic: u64) -> PyResult<PyTradeResult> {
        let handle = self.handle.clone();
        let res = self
            .run_gateway(async move { handle.close_position(ticket, magic).await })
            .await?;
        Ok(PyTradeResult::from(res))
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (ticket, magic, sl_mode, sl_price, tp_mode, tp_price, price_mode="keep", price=0.0, expiration_mode="keep", expiration=0.0, stoplimit_mode="keep", stoplimit=0.0))]
    async fn modify_order(
        &self,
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
    ) -> PyResult<PyTradeResult> {
        let stop_loss = parse_level(sl_mode, sl_price)?;
        let take_profit = parse_level(tp_mode, tp_price)?;
        let price_level = parse_level(price_mode, price)?;
        let expiration_level = parse_level(expiration_mode, expiration)?;
        let stoplimit_level = parse_level(stoplimit_mode, stoplimit)?;
        let handle = self.handle.clone();
        let res = self
            .run_gateway(async move {
                handle
                    .modify_order(
                        ticket,
                        magic,
                        stop_loss,
                        take_profit,
                        price_level,
                        expiration_level,
                        stoplimit_level,
                    )
                    .await
            })
            .await?;
        Ok(PyTradeResult::from(res))
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (ticket, sl_mode, sl_price, tp_mode, tp_price, price_mode="keep", price=0.0, expiration_mode="keep", expiration=0.0, stoplimit_mode="keep", stoplimit=0.0))]
    async fn order_modify(
        &self,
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
        self.modify_order(
            ticket,
            self.strategy_magic,
            sl_mode,
            sl_price,
            tp_mode,
            tp_price,
            price_mode,
            price,
            expiration_mode,
            expiration,
            stoplimit_mode,
            stoplimit,
        )
        .await
    }

    /// Register a symbol tick subscription to replay after reconnect.
    fn register_tick_subscription(&self, symbol: &str) -> PyResult<()> {
        self.handle
            .register_tick_subscription(symbol)
            .map_err(to_py_err)
    }

    fn unregister_tick_subscription(&self, symbol: &str) -> PyResult<()> {
        self.handle
            .unregister_tick_subscription(symbol)
            .map_err(to_py_err)
    }

    fn register_trade_subscription(&self) -> PyResult<()> {
        self.handle.register_trade_subscription().map_err(to_py_err)
    }

    fn unregister_trade_subscription(&self) -> PyResult<()> {
        self.handle
            .unregister_trade_subscription()
            .map_err(to_py_err)
    }

    fn register_book_subscription(&self, symbol: &str) -> PyResult<()> {
        self.handle
            .register_book_subscription(symbol)
            .map_err(to_py_err)
    }

    fn unregister_book_subscription(&self, symbol: &str) -> PyResult<()> {
        self.handle
            .unregister_book_subscription(symbol)
            .map_err(to_py_err)
    }

    fn register_bars_subscription(&self, symbol: &str, timeframe: PyTimeframeArg) -> PyResult<()> {
        let tf = parse_timeframe(timeframe)?;
        self.handle
            .register_bars_subscription(symbol, tf)
            .map_err(to_py_err)
    }

    fn unregister_bars_subscription(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
    ) -> PyResult<()> {
        let tf = parse_timeframe(timeframe)?;
        self.handle
            .unregister_bars_subscription(symbol, tf)
            .map_err(to_py_err)
    }

    /// Ingest a tick into the gateway's conflated per-symbol watch channels.
    fn dispatch_tick(&self, tick: PyRef<'_, PyTick>) {
        let tick = Tick {
            symbol: tick.symbol.clone(),
            time_msc: tick.time_msc,
            time: tick.time,
            bid: tick.bid,
            ask: tick.ask,
            last: tick.last,
            volume: tick.volume,
            flags: tick.flags,
            volume_real: tick.volume_real,
            event_seq: tick.event_seq,
        };
        self.handle.dispatch_tick(tick);
    }

    /// Subscribe to conflated latest-tick updates for a symbol.
    fn subscribe_ticks(&self, symbol: &str) -> PyConflatedTickSubscription {
        PyConflatedTickSubscription {
            rx: Arc::new(StdMutex::new(self.handle.subscribe_ticks(symbol))),
            runtime: Arc::clone(&self.runtime),
            symbol: symbol.to_string(),
        }
    }

    fn subscribe_conflated_ticks(&self, symbol: &str) -> PyConflatedTickSubscription {
        self.subscribe_ticks(symbol)
    }

    /// Shut down the supervisor and wait for the actor task to exit.
    async fn shutdown(&self) -> PyResult<()> {
        self.handle.shutdown();
        let join = self
            .join_handle
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        if let Some(join) = join {
            let rt = Arc::clone(&self.runtime);
            self.runtime
                .spawn_blocking(move || rt.block_on(join))
                .await
                .map_err(|e| PyRuntimeError::new_err(format!("join error: {e}")))?
                .map_err(|e| PyRuntimeError::new_err(format!("gateway task error: {e}")))?;
        }
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!(
            "ReconnectingClient(state={:?}, ready={}, strategy_magic={})",
            self.handle.state(),
            self.handle.is_ready(),
            self.strategy_magic
        )
    }
}

/// Register session/gateway classes and helpers on the module.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySessionConfig>()?;
    m.add_class::<PySessionStateStream>()?;
    m.add_class::<PyAsyncSessionStateStream>()?;
    m.add_class::<PyDisconnectSubscription>()?;
    m.add_class::<PyAsyncDisconnectSubscription>()?;
    m.add_class::<PyConflatedTickSubscription>()?;
    m.add_class::<PyBookDeal>()?;
    m.add_class::<PyBookPosition>()?;
    m.add_class::<PyPositionBook>()?;
    m.add_class::<PyReconnectingClient>()?;
    Ok(())
}
