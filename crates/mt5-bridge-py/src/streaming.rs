//! Typed streaming events, subscriptions, sequence tracking, and polling streams.

use std::mem::size_of;
use std::ptr::read_unaligned;

use pyo3::exceptions::{PyStopAsyncIteration, PyValueError};
use pyo3::impl_::coroutine::{new_coroutine, AssumeAttachedInCoroutine};
use pyo3::prelude::*;

use mt5_bridge::ffi::{Mt5BarEvent, Mt5BookEvent, Mt5TickEvent, Mt5TradeEvent};
use mt5_bridge::{
    Bar, BookEvent, BookLevel, BookSnapshot, BookStream, StreamMode, Tick, TradeEvent,
};

use crate::constants::order_type_name;
use crate::errors::stream_err_to_py;
use crate::runtime::SafeRuntime;
use crate::PyBar;
use mt5_bridge::{
    BackpressurePolicy, BookSubscription, SequenceTracker, StreamConfig, StreamError,
    TickSubscription, TradeSubscription,
};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::{broadcast, mpsc, Mutex as TokioMutex};

fn decode_raw_struct<T: Copy>(payload: &[u8], name: &str) -> PyResult<T> {
    let needed = size_of::<T>();
    if payload.len() < needed {
        return Err(PyValueError::new_err(format!(
            "{name} payload too short: expected at least {needed} bytes, got {}",
            payload.len()
        )));
    }
    // SAFETY: length was verified above and `read_unaligned` handles arbitrary alignment.
    Ok(unsafe { read_unaligned(payload.as_ptr() as *const T) })
}

/// Decoded real-time tick event pushed by MetaTrader 5.
#[pyclass(name = "TickEvent", from_py_object)]
#[derive(Clone, Default)]
pub struct PyTickEvent {
    #[pyo3(get, set)]
    pub symbol: String,
    #[pyo3(get, set)]
    pub time_msc: i64,
    #[pyo3(get, set)]
    pub time: i64,
    #[pyo3(get, set)]
    pub bid: f64,
    #[pyo3(get, set)]
    pub ask: f64,
    #[pyo3(get, set)]
    pub last: f64,
    #[pyo3(get, set)]
    pub volume: u64,
    #[pyo3(get, set)]
    pub flags: u32,
    #[pyo3(get, set)]
    pub event_seq: u64,
}

impl From<Tick> for PyTickEvent {
    fn from(t: Tick) -> Self {
        Self {
            symbol: t.symbol,
            time_msc: t.time_msc,
            time: t.time,
            bid: t.bid,
            ask: t.ask,
            last: t.last,
            volume: t.volume,
            flags: t.flags,
            event_seq: t.event_seq,
        }
    }
}

#[pymethods]
impl PyTickEvent {
    #[new]
    #[pyo3(signature = (symbol="", time_msc=0, time=0, bid=0.0, ask=0.0, last=0.0, volume=0, flags=0, event_seq=0))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        symbol: &str,
        time_msc: i64,
        time: i64,
        bid: f64,
        ask: f64,
        last: f64,
        volume: u64,
        flags: u32,
        event_seq: u64,
    ) -> Self {
        Self {
            symbol: symbol.to_string(),
            time_msc,
            time,
            bid,
            ask,
            last,
            volume,
            flags,
            event_seq,
        }
    }

    /// Decode a `TickEvent` from a raw wire `Mt5TickEvent` byte buffer.
    #[staticmethod]
    fn from_bytes(payload: &[u8]) -> PyResult<Self> {
        let raw: Mt5TickEvent = decode_raw_struct(payload, "TickEvent")?;
        Ok(Self::from(Tick::from_event(raw)))
    }

    /// Bid-ask spread in quote currency (`ask - bid`).
    fn spread(&self) -> f64 {
        self.ask - self.bid
    }

    /// Mid-price (`(ask + bid) / 2.0`).
    fn mid(&self) -> f64 {
        (self.ask + self.bid) / 2.0
    }

    /// Convert this tick event to a `TickTuple` namedtuple.
    fn as_namedtuple(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        crate::numpy_out::tick_to_namedtuple(py, self)
    }

    fn __repr__(&self) -> String {
        format!(
            "TickEvent(symbol={}, bid={}, ask={}, time_msc={}, event_seq={})",
            self.symbol, self.bid, self.ask, self.time_msc, self.event_seq
        )
    }
}

/// Decoded asynchronous trade transaction event pushed by MetaTrader 5.
#[pyclass(name = "TradeEvent", from_py_object)]
#[derive(Clone, Default)]
pub struct PyTradeEvent {
    #[pyo3(get, set)]
    pub deal: u64,
    #[pyo3(get, set)]
    pub order: u64,
    #[pyo3(get, set)]
    pub position: u64,
    #[pyo3(get, set)]
    pub time: i64,
    #[pyo3(get, set)]
    pub trans_type: i32,
    #[pyo3(get, set)]
    pub order_type: String,
    #[pyo3(get, set)]
    pub price: f64,
    #[pyo3(get, set)]
    pub volume: f64,
    #[pyo3(get, set)]
    pub sl: f64,
    #[pyo3(get, set)]
    pub tp: f64,
    #[pyo3(get, set)]
    pub symbol: String,
    #[pyo3(get, set)]
    pub comment: String,
    #[pyo3(get, set)]
    pub deal_entry: i32,
    #[pyo3(get, set)]
    pub deal_type: i32,
    #[pyo3(get, set)]
    pub deal_magic: u64,
    #[pyo3(get, set)]
    pub deal_position_id: u64,
    #[pyo3(get, set)]
    pub deal_reason: i32,
    #[pyo3(get, set)]
    pub request_id: u64,
    #[pyo3(get, set)]
    pub retcode: i32,
    #[pyo3(get, set)]
    pub event_seq: u64,
}

impl From<TradeEvent> for PyTradeEvent {
    fn from(ev: TradeEvent) -> Self {
        Self {
            deal: ev.deal,
            order: ev.order,
            position: ev.position,
            time: ev.time,
            trans_type: ev.trans_type,
            order_type: order_type_name(ev.order_type).to_string(),
            price: ev.price,
            volume: ev.volume,
            sl: ev.sl,
            tp: ev.tp,
            symbol: ev.symbol,
            comment: ev.comment,
            deal_entry: ev.deal_entry,
            deal_type: ev.deal_type,
            deal_magic: ev.deal_magic,
            deal_position_id: ev.deal_position_id,
            deal_reason: ev.deal_reason,
            request_id: ev.request_id,
            retcode: ev.retcode,
            event_seq: ev.event_seq,
        }
    }
}

#[pymethods]
impl PyTradeEvent {
    /// Decode a `TradeEvent` from a raw wire `Mt5TradeEvent` byte buffer.
    #[staticmethod]
    fn from_bytes(payload: &[u8]) -> PyResult<Self> {
        let raw: Mt5TradeEvent = decode_raw_struct(payload, "TradeEvent")?;
        Ok(Self::from(TradeEvent::from_raw(raw)))
    }

    fn __repr__(&self) -> String {
        format!(
            "TradeEvent(symbol={}, deal={}, order={}, order_type={}, volume={}, price={}, event_seq={})",
            self.symbol, self.deal, self.order, self.order_type, self.volume, self.price, self.event_seq
        )
    }
}

/// Decoded depth-of-market book event pushed by MetaTrader 5.
#[pyclass(name = "BookEvent", from_py_object)]
#[derive(Clone, Default)]
pub struct PyBookEvent {
    #[pyo3(get, set)]
    pub symbol: String,
    #[pyo3(get, set)]
    pub time_msc: i64,
    #[pyo3(get, set)]
    pub is_buy: bool,
    #[pyo3(get, set)]
    pub price: f64,
    #[pyo3(get, set)]
    pub volume: f64,
    #[pyo3(get, set)]
    pub event_seq: u64,
}

impl From<BookEvent> for PyBookEvent {
    fn from(ev: BookEvent) -> Self {
        Self {
            symbol: ev.symbol,
            time_msc: ev.time_msc,
            is_buy: ev.is_buy,
            price: ev.price,
            volume: ev.volume,
            event_seq: ev.event_seq,
        }
    }
}

#[pymethods]
impl PyBookEvent {
    #[new]
    #[pyo3(signature = (symbol="", time_msc=0, is_buy=false, price=0.0, volume=0.0, event_seq=0))]
    fn new(
        symbol: &str,
        time_msc: i64,
        is_buy: bool,
        price: f64,
        volume: f64,
        event_seq: u64,
    ) -> Self {
        Self {
            symbol: symbol.to_string(),
            time_msc,
            is_buy,
            price,
            volume,
            event_seq,
        }
    }

    /// Decode a `BookEvent` from a raw wire `Mt5BookEvent` byte buffer.
    #[staticmethod]
    fn from_bytes(payload: &[u8]) -> PyResult<Self> {
        let raw: Mt5BookEvent = decode_raw_struct(payload, "BookEvent")?;
        Ok(Self::from(BookEvent::from_raw(raw)))
    }

    fn __repr__(&self) -> String {
        format!(
            "BookEvent(symbol={}, side={}, price={}, volume={}, event_seq={})",
            self.symbol,
            if self.is_buy { "buy" } else { "sell" },
            self.price,
            self.volume,
            self.event_seq
        )
    }
}

/// A single depth-of-book level: price and resting volume.
#[pyclass(name = "BookLevel", from_py_object)]
#[derive(Clone, Default)]
pub struct PyBookLevel {
    #[pyo3(get, set)]
    pub price: f64,
    #[pyo3(get, set)]
    pub volume: f64,
}

impl From<BookLevel> for PyBookLevel {
    fn from(l: BookLevel) -> Self {
        Self {
            price: l.price,
            volume: l.volume,
        }
    }
}

#[pymethods]
impl PyBookLevel {
    #[new]
    #[pyo3(signature = (price=0.0, volume=0.0))]
    fn new(price: f64, volume: f64) -> Self {
        Self { price, volume }
    }

    fn __repr__(&self) -> String {
        format!("BookLevel(price={}, volume={})", self.price, self.volume)
    }
}

/// A point-in-time depth-of-book snapshot for a symbol, assembled from
/// [`BookEvent`]s, with imbalance and weighted-mid metrics.
#[pyclass(name = "BookSnapshot", from_py_object)]
#[derive(Clone, Default)]
pub struct PyBookSnapshot {
    #[pyo3(get, set)]
    pub symbol: String,
    #[pyo3(get, set)]
    pub time_msc: i64,
    #[pyo3(get, set)]
    pub bids: Vec<PyBookLevel>,
    #[pyo3(get, set)]
    pub asks: Vec<PyBookLevel>,
}

impl From<BookSnapshot> for PyBookSnapshot {
    fn from(snap: BookSnapshot) -> Self {
        Self {
            symbol: snap.symbol,
            time_msc: snap.time_msc,
            bids: snap.bids.into_iter().map(PyBookLevel::from).collect(),
            asks: snap.asks.into_iter().map(PyBookLevel::from).collect(),
        }
    }
}

#[pymethods]
impl PyBookSnapshot {
    #[new]
    #[pyo3(signature = (symbol="", time_msc=0, bids=None, asks=None))]
    fn new(
        symbol: &str,
        time_msc: i64,
        bids: Option<Vec<PyBookLevel>>,
        asks: Option<Vec<PyBookLevel>>,
    ) -> Self {
        Self {
            symbol: symbol.to_string(),
            time_msc,
            bids: bids.unwrap_or_default(),
            asks: asks.unwrap_or_default(),
        }
    }

    /// Top-N imbalance: `(bid_volume - ask_volume) / (bid_volume + ask_volume)`
    /// across the first `levels` levels of each side.
    ///
    /// Returns `0.0` when there is no volume on either side.
    fn imbalance(&self, levels: usize) -> f64 {
        let bid_vol: f64 = self.bids.iter().take(levels).map(|l| l.volume).sum();
        let ask_vol: f64 = self.asks.iter().take(levels).map(|l| l.volume).sum();
        let total = bid_vol + ask_vol;
        if total == 0.0 {
            0.0
        } else {
            (bid_vol - ask_vol) / total
        }
    }

    /// Volume-weighted mid price across the top level of each side.
    ///
    /// Each side's price is weighted by the opposing side's volume:
    /// `(best_bid.price * best_ask.volume + best_ask.price * best_bid.volume)
    /// / (best_bid.volume + best_ask.volume)`.
    ///
    /// Returns `0.0` when either side is empty.
    fn weighted_mid(&self) -> f64 {
        let Some(best_bid) = self.bids.first() else {
            return 0.0;
        };
        let Some(best_ask) = self.asks.first() else {
            return 0.0;
        };
        let total_vol = best_bid.volume + best_ask.volume;
        if total_vol == 0.0 {
            0.0
        } else {
            (best_bid.price * best_ask.volume + best_ask.price * best_bid.volume) / total_vol
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "BookSnapshot(symbol={}, bids={}, asks={})",
            self.symbol,
            self.bids.len(),
            self.asks.len()
        )
    }
}

/// Synchronous wrapper around [`BookStream`] that assembles depth-of-book
/// snapshots from [`BookEvent`]s.
///
/// Feed [`BookEvent`] objects with `on_event`, then call `snapshot` or
/// `maybe_emit` to obtain a [`BookSnapshot`] with imbalance and weighted-mid
/// metrics.
#[pyclass(name = "BookStream")]
pub struct PyBookStream {
    inner: BookStream,
}

#[pymethods]
impl PyBookStream {
    #[new]
    #[pyo3(signature = (symbol, throttle_ms=100))]
    fn new(symbol: &str, throttle_ms: u64) -> Self {
        Self {
            inner: BookStream::new(symbol, Duration::from_millis(throttle_ms)),
        }
    }

    /// Apply a [`BookEvent`] to the book. Volume of `0.0` removes the level
    /// at that price.
    fn on_event(&mut self, event: &PyBookEvent) {
        let ev = BookEvent {
            symbol: event.symbol.clone(),
            time_msc: event.time_msc,
            is_buy: event.is_buy,
            price: event.price,
            volume: event.volume,
            event_seq: event.event_seq,
        };
        self.inner.on_event(&ev);
    }

    /// Build a [`BookSnapshot`] from the current book state.
    fn snapshot(&self, time_msc: i64) -> PyBookSnapshot {
        PyBookSnapshot::from(self.inner.snapshot(time_msc))
    }

    /// Emit a snapshot if the throttle interval has elapsed since the last
    /// emit, returning `None` otherwise. The first call always emits.
    fn maybe_emit(&mut self, time_msc: i64) -> Option<PyBookSnapshot> {
        self.inner.maybe_emit(time_msc).map(PyBookSnapshot::from)
    }

    /// Clear all levels from the book.
    fn reset(&mut self) {
        self.inner.reset();
    }

    /// Number of bid levels.
    #[getter]
    fn bid_levels(&self) -> usize {
        self.inner.bid_levels()
    }

    /// Number of ask levels.
    #[getter]
    fn ask_levels(&self) -> usize {
        self.inner.ask_levels()
    }

    fn __repr__(&self) -> String {
        format!(
            "BookStream(bid_levels={}, ask_levels={})",
            self.inner.bid_levels(),
            self.inner.ask_levels()
        )
    }
}

/// Decoded OHLCV bar event pushed by MetaTrader 5.
#[pyclass(name = "BarEvent", from_py_object)]
#[derive(Clone, Default)]
pub struct PyBarEvent {
    #[pyo3(get, set)]
    pub symbol: String,
    #[pyo3(get, set)]
    pub timeframe: String,
    #[pyo3(get, set)]
    pub timeframe_raw: i32,
    #[pyo3(get, set)]
    pub time: i64,
    #[pyo3(get, set)]
    pub open: f64,
    #[pyo3(get, set)]
    pub high: f64,
    #[pyo3(get, set)]
    pub low: f64,
    #[pyo3(get, set)]
    pub close: f64,
    #[pyo3(get, set)]
    pub volume: f64,
    #[pyo3(get, set)]
    pub spread: i32,
    #[pyo3(get, set)]
    pub event_seq: u64,
}

fn timeframe_name_from_mt5_const(tf_raw: i32) -> String {
    match tf_raw {
        1 => "M1".to_string(),
        2 => "M2".to_string(),
        3 => "M3".to_string(),
        4 => "M4".to_string(),
        5 => "M5".to_string(),
        6 => "M6".to_string(),
        10 => "M10".to_string(),
        12 => "M12".to_string(),
        15 => "M15".to_string(),
        20 => "M20".to_string(),
        30 => "M30".to_string(),
        16385 => "H1".to_string(),
        16386 => "H2".to_string(),
        16387 => "H3".to_string(),
        16388 => "H4".to_string(),
        16390 => "H6".to_string(),
        16392 => "H8".to_string(),
        16396 => "H12".to_string(),
        16408 => "D1".to_string(),
        32769 => "W1".to_string(),
        49153 => "MN1".to_string(),
        _ => format!("TF({tf_raw})"),
    }
}

impl PyBarEvent {
    fn from_raw(raw: Mt5BarEvent) -> Self {
        let (symbol, tf_raw, bar) = Bar::from_event(&raw);
        let timeframe = timeframe_name_from_mt5_const(tf_raw);
        Self {
            symbol,
            timeframe,
            timeframe_raw: tf_raw,
            time: bar.time,
            open: bar.open,
            high: bar.high,
            low: bar.low,
            close: bar.close,
            volume: bar.volume,
            spread: raw.spread,
            event_seq: raw.event_seq,
        }
    }
}

#[pymethods]
impl PyBarEvent {
    /// Decode a `BarEvent` from a raw wire `Mt5BarEvent` byte buffer.
    #[staticmethod]
    fn from_bytes(payload: &[u8]) -> PyResult<Self> {
        let raw: Mt5BarEvent = decode_raw_struct(payload, "BarEvent")?;
        Ok(Self::from_raw(raw))
    }

    /// Return the underlying OHLCV `Bar`.
    #[getter]
    fn bar(&self) -> PyBar {
        PyBar::from(Bar::new(
            self.time,
            self.open,
            self.high,
            self.low,
            self.close,
            self.volume,
        ))
    }

    fn __repr__(&self) -> String {
        format!(
            "BarEvent(symbol={}, timeframe={}, time={}, close={}, event_seq={})",
            self.symbol, self.timeframe, self.time, self.close, self.event_seq
        )
    }
}

/// Decode a raw `(event_type, payload)` pair into its typed event object.
pub(crate) fn decode_event_bytes(
    py: Python<'_>,
    event_type: u16,
    payload: &[u8],
) -> PyResult<Py<PyAny>> {
    match event_type {
        1 => Ok(PyTickEvent::from_bytes(payload)?
            .into_pyobject(py)?
            .unbind()
            .into()),
        2 => Ok(PyTradeEvent::from_bytes(payload)?
            .into_pyobject(py)?
            .unbind()
            .into()),
        3 => Ok(PyBookEvent::from_bytes(payload)?
            .into_pyobject(py)?
            .unbind()
            .into()),
        4 => Ok(PyBarEvent::from_bytes(payload)?
            .into_pyobject(py)?
            .unbind()
            .into()),
        _ => Err(PyValueError::new_err(format!(
            "unknown event_type: {event_type}"
        ))),
    }
}

/// Delivery mode for pushed tick subscriptions.
#[pyclass(name = "StreamMode", eq, eq_int, from_py_object)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyStreamMode {
    Latest = 0,
    Lossless = 1,
}

impl From<PyStreamMode> for StreamMode {
    fn from(m: PyStreamMode) -> Self {
        match m {
            PyStreamMode::Latest => StreamMode::Latest,
            PyStreamMode::Lossless => StreamMode::Lossless,
        }
    }
}

impl From<StreamMode> for PyStreamMode {
    fn from(m: StreamMode) -> Self {
        match m {
            StreamMode::Latest => PyStreamMode::Latest,
            StreamMode::Lossless => PyStreamMode::Lossless,
        }
    }
}
#[derive(FromPyObject)]
pub(crate) enum StreamModeArg {
    Enum(PyStreamMode),
    Str(String),
}
pub(crate) fn parse_stream_mode(mode: Option<StreamModeArg>) -> PyResult<StreamMode> {
    match mode {
        None => Ok(StreamMode::Latest),
        Some(StreamModeArg::Enum(m)) => Ok(m.into()),
        Some(StreamModeArg::Str(s)) => match s.trim().to_ascii_lowercase().as_str() {
            "latest" => Ok(StreamMode::Latest),
            "lossless" => Ok(StreamMode::Lossless),
            _ => Err(PyValueError::new_err(format!(
                "unknown stream mode '{s}'; expected 'latest' or 'lossless'"
            ))),
        },
    }
}
pub(crate) fn stream_runtime() -> PyResult<&'static Runtime> {
    static RT: OnceLock<std::result::Result<Runtime, String>> = OnceLock::new();
    let res = RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("failed to create streaming runtime: {e}"))
    });
    match res {
        Ok(rt) => Ok(rt),
        Err(msg) => Err(pyo3::exceptions::PyRuntimeError::new_err(msg.clone())),
    }
}
async fn recv_with_timeout<T, F>(timeout_ms: Option<u64>, fut: F) -> Result<T, ()>
where
    F: std::future::Future<Output = T>,
{
    match timeout_ms {
        Some(ms) => tokio::time::timeout(Duration::from_millis(ms), fut)
            .await
            .map_err(|_| ()),
        None => Ok(fut.await),
    }
}

/// Backpressure policy for polling tick streams.
#[pyclass(name = "BackpressurePolicy", eq, eq_int, from_py_object)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyBackpressurePolicy {
    DropLatest = 0,
    Block = 1,
}
impl From<PyBackpressurePolicy> for BackpressurePolicy {
    fn from(p: PyBackpressurePolicy) -> Self {
        match p {
            PyBackpressurePolicy::DropLatest => BackpressurePolicy::DropLatest,
            PyBackpressurePolicy::Block => BackpressurePolicy::Block,
        }
    }
}
impl From<BackpressurePolicy> for PyBackpressurePolicy {
    fn from(p: BackpressurePolicy) -> Self {
        match p {
            BackpressurePolicy::DropLatest => PyBackpressurePolicy::DropLatest,
            BackpressurePolicy::Block => PyBackpressurePolicy::Block,
        }
    }
}
#[derive(FromPyObject)]
pub(crate) enum BackpressurePolicyArg {
    Enum(PyBackpressurePolicy),
    Str(String),
}
pub(crate) fn parse_backpressure_policy(
    policy: Option<BackpressurePolicyArg>,
) -> PyResult<BackpressurePolicy> {
    match policy {
        None => Ok(BackpressurePolicy::DropLatest),
        Some(BackpressurePolicyArg::Enum(p)) => Ok(p.into()),
        Some(BackpressurePolicyArg::Str(s)) => match s.trim().to_ascii_lowercase().as_str() {
            "drop_latest" | "droplatest" => Ok(BackpressurePolicy::DropLatest),
            "block" => Ok(BackpressurePolicy::Block),
            _ => Err(PyValueError::new_err(format!(
                "unknown backpressure policy '{s}'; expected 'drop_latest' or 'block'"
            ))),
        },
    }
}

/// Configuration for polling market data streams.
#[pyclass(name = "StreamConfig", from_py_object)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PyStreamConfig {
    #[pyo3(get, set)]
    pub buffer_size: usize,
    #[pyo3(get, set)]
    pub poll_interval_ms: u64,
    #[pyo3(get, set)]
    pub backpressure: PyBackpressurePolicy,
}
impl From<PyStreamConfig> for StreamConfig {
    fn from(cfg: PyStreamConfig) -> Self {
        Self {
            buffer_size: cfg.buffer_size,
            poll_interval: Duration::from_millis(cfg.poll_interval_ms),
            backpressure: cfg.backpressure.into(),
        }
    }
}
#[pymethods]
impl PyStreamConfig {
    #[new]
    #[pyo3(signature = (buffer_size=1024, poll_interval_ms=50, backpressure=PyBackpressurePolicy::DropLatest))]
    fn new(buffer_size: usize, poll_interval_ms: u64, backpressure: PyBackpressurePolicy) -> Self {
        Self {
            buffer_size,
            poll_interval_ms,
            backpressure,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "StreamConfig(buffer_size={}, poll_interval_ms={}, backpressure={:?})",
            self.buffer_size, self.poll_interval_ms, self.backpressure
        )
    }
}

/// Tracks monotonic per-stream sequence numbers and reports gaps or reorders.
#[pyclass(name = "SequenceTracker")]
#[derive(Default)]
pub struct PySequenceTracker {
    inner: SequenceTracker,
}
#[pymethods]
impl PySequenceTracker {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    /// Observe a sequence number; returns `(first_missing, last_missing)` if a gap occurred.
    fn observe(&mut self, seq: u64) -> Option<(u64, u64)> {
        self.inner.observe(seq)
    }

    /// Total number of gap events observed.
    #[getter]
    fn gaps(&self) -> u64 {
        self.inner.gaps()
    }

    /// Total number of out-of-order (reordered) events observed.
    #[getter]
    fn reordered(&self) -> u64 {
        self.inner.reordered()
    }

    /// Last sequence number observed, or `None` if no non-zero sequence arrived.
    #[getter]
    fn last_seq(&self) -> Option<u64> {
        self.inner.last_seq()
    }

    fn __repr__(&self) -> String {
        format!(
            "SequenceTracker(last_seq={:?}, gaps={}, reordered={})",
            self.inner.last_seq(),
            self.inner.gaps(),
            self.inner.reordered()
        )
    }
}

/// Synchronous handle to a pushed tick subscription (`StreamMode.Latest` or `StreamMode.Lossless`).
#[pyclass(name = "TickSubscription")]
pub struct PyTickSubscription {
    pub(crate) inner: Arc<TokioMutex<TickSubscription>>,
    pub(crate) symbol: String,
    pub(crate) mode: PyStreamMode,
}
#[pymethods]
impl PyTickSubscription {
    #[getter]
    fn symbol(&self) -> &str {
        &self.symbol
    }

    #[getter]
    fn mode(&self) -> PyStreamMode {
        self.mode
    }

    #[getter]
    fn dropped_ticks(&self, py: Python<'_>) -> PyResult<u64> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        Ok(py.detach(|| rt.block_on(async move { sub.lock().await.dropped_ticks() })))
    }

    #[getter]
    fn gaps(&self, py: Python<'_>) -> PyResult<u64> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        Ok(py.detach(|| rt.block_on(async move { sub.lock().await.gaps() })))
    }

    #[getter]
    fn last_seq(&self, py: Python<'_>) -> PyResult<Option<u64>> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        Ok(py.detach(|| rt.block_on(async move { sub.lock().await.last_seq() })))
    }

    /// Receive the next `TickEvent` or `None` on timeout/close.
    #[pyo3(signature = (timeout_ms=None))]
    fn recv(&self, py: Python<'_>, timeout_ms: Option<u64>) -> PyResult<Option<PyTickEvent>> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        let tick = py.detach(|| {
            rt.block_on(async move {
                let mut guard = sub.lock().await;
                recv_with_timeout(timeout_ms, guard.recv())
                    .await
                    .ok()
                    .flatten()
            })
        });
        Ok(tick.map(PyTickEvent::from))
    }

    /// Receive the next `TickEvent`, raising `StreamLaggedError` on broadcast overrun.
    #[pyo3(signature = (timeout_ms=None))]
    fn recv_checked(
        &self,
        py: Python<'_>,
        timeout_ms: Option<u64>,
    ) -> PyResult<Option<PyTickEvent>> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        let res = py.detach(|| {
            rt.block_on(async move {
                let mut guard = sub.lock().await;
                recv_with_timeout(timeout_ms, guard.recv_checked()).await
            })
        });
        match res {
            Err(()) => Ok(None),
            Ok(Ok(tick)) => Ok(Some(PyTickEvent::from(tick))),
            Ok(Err(broadcast::error::RecvError::Lagged(skipped))) => {
                Err(stream_err_to_py(StreamError::Lagged { skipped }))
            }
            Ok(Err(broadcast::error::RecvError::Closed)) => Ok(None),
        }
    }

    /// Non-blocking attempt to read the next `TickEvent`; returns `None` if empty or closed.
    fn try_recv(&self, py: Python<'_>) -> PyResult<Option<PyTickEvent>> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        let res = py.detach(|| rt.block_on(async move { sub.lock().await.try_recv() }));
        match res {
            Ok(tick) => Ok(Some(PyTickEvent::from(tick))),
            Err(broadcast::error::TryRecvError::Lagged(skipped)) => {
                Err(stream_err_to_py(StreamError::Lagged { skipped }))
            }
            Err(broadcast::error::TryRecvError::Empty | broadcast::error::TryRecvError::Closed) => {
                Ok(None)
            }
        }
    }

    /// Create a new independent subscription on the same tick broadcast channel.
    fn resubscribe(&self, py: Python<'_>) -> PyResult<Self> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        let next = py.detach(|| rt.block_on(async move { sub.lock().await.resubscribe() }));
        Ok(Self {
            inner: Arc::new(TokioMutex::new(next)),
            symbol: self.symbol.clone(),
            mode: self.mode,
        })
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&self, py: Python<'_>) -> PyResult<Option<PyTickEvent>> {
        self.recv(py, None)
    }
}

/// Asyncio handle to a pushed tick subscription.
#[pyclass(name = "AsyncTickSubscription")]
pub struct PyAsyncTickSubscription {
    pub(crate) inner: Arc<TokioMutex<TickSubscription>>,
    pub(crate) runtime: Arc<SafeRuntime>,
    pub(crate) symbol: String,
    pub(crate) mode: PyStreamMode,
}
#[pymethods]
impl PyAsyncTickSubscription {
    #[getter]
    fn symbol(&self) -> &str {
        &self.symbol
    }

    #[getter]
    fn mode(&self) -> PyStreamMode {
        self.mode
    }

    #[getter]
    fn dropped_ticks(&self, py: Python<'_>) -> u64 {
        let sub = Arc::clone(&self.inner);
        py.detach(|| {
            self.runtime
                .block_on(async move { sub.lock().await.dropped_ticks() })
        })
    }

    #[getter]
    fn gaps(&self, py: Python<'_>) -> u64 {
        let sub = Arc::clone(&self.inner);
        py.detach(|| {
            self.runtime
                .block_on(async move { sub.lock().await.gaps() })
        })
    }

    #[getter]
    fn last_seq(&self, py: Python<'_>) -> Option<u64> {
        let sub = Arc::clone(&self.inner);
        py.detach(|| {
            self.runtime
                .block_on(async move { sub.lock().await.last_seq() })
        })
    }

    /// Asynchronously receive the next `TickEvent` or `None` on timeout/close.
    #[pyo3(signature = (timeout_ms=None))]
    async fn recv(&self, timeout_ms: Option<u64>) -> PyResult<Option<PyTickEvent>> {
        let sub = Arc::clone(&self.inner);
        let rt = Arc::clone(&self.runtime);
        let tick = self
            .runtime
            .spawn_blocking(move || {
                rt.block_on(async move {
                    let mut guard = sub.lock().await;
                    recv_with_timeout(timeout_ms, guard.recv())
                        .await
                        .ok()
                        .flatten()
                })
            })
            .await
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}")))?;
        Ok(tick.map(PyTickEvent::from))
    }

    /// Asynchronously receive the next `TickEvent`, raising `StreamLaggedError` on overrun.
    #[pyo3(signature = (timeout_ms=None))]
    async fn recv_checked(&self, timeout_ms: Option<u64>) -> PyResult<Option<PyTickEvent>> {
        let sub = Arc::clone(&self.inner);
        let rt = Arc::clone(&self.runtime);
        let res = self
            .runtime
            .spawn_blocking(move || {
                rt.block_on(async move {
                    let mut guard = sub.lock().await;
                    recv_with_timeout(timeout_ms, guard.recv_checked()).await
                })
            })
            .await
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}")))?;
        match res {
            Err(()) => Ok(None),
            Ok(Ok(tick)) => Ok(Some(PyTickEvent::from(tick))),
            Ok(Err(broadcast::error::RecvError::Lagged(skipped))) => {
                Err(stream_err_to_py(StreamError::Lagged { skipped }))
            }
            Ok(Err(broadcast::error::RecvError::Closed)) => Ok(None),
        }
    }

    fn try_recv(&self, py: Python<'_>) -> PyResult<Option<PyTickEvent>> {
        let sub = Arc::clone(&self.inner);
        let res = py.detach(|| {
            self.runtime
                .block_on(async move { sub.lock().await.try_recv() })
        });
        match res {
            Ok(tick) => Ok(Some(PyTickEvent::from(tick))),
            Err(broadcast::error::TryRecvError::Lagged(skipped)) => {
                Err(stream_err_to_py(StreamError::Lagged { skipped }))
            }
            Err(broadcast::error::TryRecvError::Empty | broadcast::error::TryRecvError::Closed) => {
                Ok(None)
            }
        }
    }

    fn resubscribe(&self) -> Self {
        let sub = Arc::clone(&self.inner);
        let next = self
            .runtime
            .block_on(async move { sub.lock().await.resubscribe() });
        Self {
            inner: Arc::new(TokioMutex::new(next)),
            runtime: Arc::clone(&self.runtime),
            symbol: self.symbol.clone(),
            mode: self.mode,
        }
    }

    fn __aiter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __anext__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let sub = Arc::clone(&self.inner);
        let rt = Arc::clone(&self.runtime);
        let rt_block = Arc::clone(&rt);
        let coroutine = new_coroutine(pyo3::intern!(py, "__anext__"), None, None, async move {
            let _attached = unsafe { AssumeAttachedInCoroutine::new() };
            let tick = rt
                .spawn_blocking(move || {
                    rt_block.block_on(async move {
                        let mut guard = sub.lock().await;
                        guard.recv().await
                    })
                })
                .await
                .map_err(|e| {
                    pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}"))
                })?;
            let py = _attached.py();
            match tick {
                Some(tick) => Ok(Py::new(py, PyTickEvent::from(tick))?.into_any()),
                None => Err(PyStopAsyncIteration::new_err(())),
            }
        });
        Ok(Py::new(py, coroutine)?.into_any())
    }
}

/// Synchronous handle to a pushed depth-of-market book subscription.
#[pyclass(name = "BookSubscription")]
pub struct PyBookSubscription {
    pub(crate) inner: Arc<TokioMutex<BookSubscription>>,
    pub(crate) symbol: String,
}
#[pymethods]
impl PyBookSubscription {
    #[getter]
    fn symbol(&self) -> &str {
        &self.symbol
    }

    #[getter]
    fn dropped(&self, py: Python<'_>) -> PyResult<u64> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        Ok(py.detach(|| rt.block_on(async move { sub.lock().await.dropped() })))
    }

    #[getter]
    fn gaps(&self, py: Python<'_>) -> PyResult<u64> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        Ok(py.detach(|| rt.block_on(async move { sub.lock().await.gaps() })))
    }

    #[getter]
    fn reordered(&self, py: Python<'_>) -> PyResult<u64> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        Ok(py.detach(|| rt.block_on(async move { sub.lock().await.reordered() })))
    }

    #[getter]
    fn last_seq(&self, py: Python<'_>) -> PyResult<Option<u64>> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        Ok(py.detach(|| rt.block_on(async move { sub.lock().await.last_seq() })))
    }

    #[pyo3(signature = (timeout_ms=None))]
    fn recv(&self, py: Python<'_>, timeout_ms: Option<u64>) -> PyResult<Option<PyBookEvent>> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        let ev = py.detach(|| {
            rt.block_on(async move {
                let mut guard = sub.lock().await;
                recv_with_timeout(timeout_ms, guard.recv())
                    .await
                    .ok()
                    .flatten()
            })
        });
        Ok(ev.map(PyBookEvent::from))
    }

    /// Receive the next `BookEvent`, raising `StreamGapError` on sequence gap or `StreamLaggedError` on overrun.
    #[pyo3(signature = (timeout_ms=None))]
    fn recv_checked(
        &self,
        py: Python<'_>,
        timeout_ms: Option<u64>,
    ) -> PyResult<Option<PyBookEvent>> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        let res = py.detach(|| {
            rt.block_on(async move {
                let mut guard = sub.lock().await;
                recv_with_timeout(timeout_ms, guard.recv_checked()).await
            })
        });
        match res {
            Err(()) => Ok(None),
            Ok(Ok(opt)) => Ok(opt.map(PyBookEvent::from)),
            Ok(Err(e)) => Err(stream_err_to_py(e)),
        }
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&self, py: Python<'_>) -> PyResult<Option<PyBookEvent>> {
        self.recv(py, None)
    }
}

/// Asyncio handle to a pushed depth-of-market book subscription.
#[pyclass(name = "AsyncBookSubscription")]
pub struct PyAsyncBookSubscription {
    pub(crate) inner: Arc<TokioMutex<BookSubscription>>,
    pub(crate) runtime: Arc<SafeRuntime>,
    pub(crate) symbol: String,
}
#[pymethods]
impl PyAsyncBookSubscription {
    #[getter]
    fn symbol(&self) -> &str {
        &self.symbol
    }

    #[getter]
    fn dropped(&self, py: Python<'_>) -> u64 {
        let sub = Arc::clone(&self.inner);
        py.detach(|| {
            self.runtime
                .block_on(async move { sub.lock().await.dropped() })
        })
    }

    #[getter]
    fn gaps(&self, py: Python<'_>) -> u64 {
        let sub = Arc::clone(&self.inner);
        py.detach(|| {
            self.runtime
                .block_on(async move { sub.lock().await.gaps() })
        })
    }

    #[getter]
    fn reordered(&self, py: Python<'_>) -> u64 {
        let sub = Arc::clone(&self.inner);
        py.detach(|| {
            self.runtime
                .block_on(async move { sub.lock().await.reordered() })
        })
    }

    #[getter]
    fn last_seq(&self, py: Python<'_>) -> Option<u64> {
        let sub = Arc::clone(&self.inner);
        py.detach(|| {
            self.runtime
                .block_on(async move { sub.lock().await.last_seq() })
        })
    }

    #[pyo3(signature = (timeout_ms=None))]
    async fn recv(&self, timeout_ms: Option<u64>) -> PyResult<Option<PyBookEvent>> {
        let sub = Arc::clone(&self.inner);
        let rt = Arc::clone(&self.runtime);
        let ev = self
            .runtime
            .spawn_blocking(move || {
                rt.block_on(async move {
                    let mut guard = sub.lock().await;
                    recv_with_timeout(timeout_ms, guard.recv())
                        .await
                        .ok()
                        .flatten()
                })
            })
            .await
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}")))?;
        Ok(ev.map(PyBookEvent::from))
    }

    #[pyo3(signature = (timeout_ms=None))]
    async fn recv_checked(&self, timeout_ms: Option<u64>) -> PyResult<Option<PyBookEvent>> {
        let sub = Arc::clone(&self.inner);
        let rt = Arc::clone(&self.runtime);
        let res = self
            .runtime
            .spawn_blocking(move || {
                rt.block_on(async move {
                    let mut guard = sub.lock().await;
                    recv_with_timeout(timeout_ms, guard.recv_checked()).await
                })
            })
            .await
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}")))?;
        match res {
            Err(()) => Ok(None),
            Ok(Ok(opt)) => Ok(opt.map(PyBookEvent::from)),
            Ok(Err(e)) => Err(stream_err_to_py(e)),
        }
    }

    fn __aiter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __anext__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let sub = Arc::clone(&self.inner);
        let rt = Arc::clone(&self.runtime);
        let rt_block = Arc::clone(&rt);
        let coroutine = new_coroutine(pyo3::intern!(py, "__anext__"), None, None, async move {
            let _attached = unsafe { AssumeAttachedInCoroutine::new() };
            let ev = rt
                .spawn_blocking(move || {
                    rt_block.block_on(async move {
                        let mut guard = sub.lock().await;
                        guard.recv().await
                    })
                })
                .await
                .map_err(|e| {
                    pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}"))
                })?;
            let py = _attached.py();
            match ev {
                Some(ev) => Ok(Py::new(py, PyBookEvent::from(ev))?.into_any()),
                None => Err(PyStopAsyncIteration::new_err(())),
            }
        });
        Ok(Py::new(py, coroutine)?.into_any())
    }
}

/// Synchronous handle to a pushed trade transaction subscription.
#[pyclass(name = "TradeSubscription")]
pub struct PyTradeSubscription {
    pub(crate) inner: Arc<TokioMutex<TradeSubscription>>,
}
#[pymethods]
impl PyTradeSubscription {
    #[getter]
    fn lagged(&self, py: Python<'_>) -> PyResult<u64> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        Ok(py.detach(|| rt.block_on(async move { sub.lock().await.lagged() })))
    }

    /// Receive the next `TradeEvent`, raising `StreamLaggedError` on broadcast overrun.
    #[pyo3(signature = (timeout_ms=None))]
    fn recv_checked(
        &self,
        py: Python<'_>,
        timeout_ms: Option<u64>,
    ) -> PyResult<Option<PyTradeEvent>> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        let res = py.detach(|| {
            rt.block_on(async move {
                let mut guard = sub.lock().await;
                recv_with_timeout(timeout_ms, guard.recv_checked()).await
            })
        });
        match res {
            Err(()) => Ok(None),
            Ok(Ok(opt)) => Ok(opt.map(PyTradeEvent::from)),
            Ok(Err(e)) => Err(stream_err_to_py(e)),
        }
    }

    fn resubscribe(&self, py: Python<'_>) -> PyResult<Self> {
        let rt = stream_runtime()?;
        let sub = Arc::clone(&self.inner);
        let next = py.detach(|| rt.block_on(async move { sub.lock().await.resubscribe() }));
        Ok(Self {
            inner: Arc::new(TokioMutex::new(next)),
        })
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&self, py: Python<'_>) -> PyResult<Option<PyTradeEvent>> {
        self.recv_checked(py, None)
    }
}

/// Asyncio handle to a pushed trade transaction subscription.
#[pyclass(name = "AsyncTradeSubscription")]
pub struct PyAsyncTradeSubscription {
    pub(crate) inner: Arc<TokioMutex<TradeSubscription>>,
    pub(crate) runtime: Arc<SafeRuntime>,
}
#[pymethods]
impl PyAsyncTradeSubscription {
    #[getter]
    fn lagged(&self, py: Python<'_>) -> u64 {
        let sub = Arc::clone(&self.inner);
        py.detach(|| {
            self.runtime
                .block_on(async move { sub.lock().await.lagged() })
        })
    }

    #[pyo3(signature = (timeout_ms=None))]
    async fn recv_checked(&self, timeout_ms: Option<u64>) -> PyResult<Option<PyTradeEvent>> {
        let sub = Arc::clone(&self.inner);
        let rt = Arc::clone(&self.runtime);
        let res = self
            .runtime
            .spawn_blocking(move || {
                rt.block_on(async move {
                    let mut guard = sub.lock().await;
                    recv_with_timeout(timeout_ms, guard.recv_checked()).await
                })
            })
            .await
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}")))?;
        match res {
            Err(()) => Ok(None),
            Ok(Ok(opt)) => Ok(opt.map(PyTradeEvent::from)),
            Ok(Err(e)) => Err(stream_err_to_py(e)),
        }
    }

    fn resubscribe(&self) -> Self {
        let sub = Arc::clone(&self.inner);
        let next = self
            .runtime
            .block_on(async move { sub.lock().await.resubscribe() });
        Self {
            inner: Arc::new(TokioMutex::new(next)),
            runtime: Arc::clone(&self.runtime),
        }
    }

    fn __aiter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __anext__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let sub = Arc::clone(&self.inner);
        let rt = Arc::clone(&self.runtime);
        let rt_block = Arc::clone(&rt);
        let coroutine = new_coroutine(pyo3::intern!(py, "__anext__"), None, None, async move {
            let _attached = unsafe { AssumeAttachedInCoroutine::new() };
            let res = rt
                .spawn_blocking(move || {
                    rt_block.block_on(async move {
                        let mut guard = sub.lock().await;
                        guard.recv_checked().await
                    })
                })
                .await
                .map_err(|e| {
                    pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}"))
                })?;
            let py = _attached.py();
            match res {
                Ok(Some(ev)) => Ok(Py::new(py, PyTradeEvent::from(ev))?.into_any()),
                Ok(None) => Err(PyStopAsyncIteration::new_err(())),
                Err(e) => Err(stream_err_to_py(e)),
            }
        });
        Ok(Py::new(py, coroutine)?.into_any())
    }
}

/// Synchronous polling tick stream returned by `Client.stream_ticks`.
#[pyclass(name = "TickStream")]
pub struct PyTickStream {
    pub(crate) rx: Arc<TokioMutex<mpsc::Receiver<Result<Tick, StreamError>>>>,
}
#[pymethods]
impl PyTickStream {
    #[pyo3(signature = (timeout_ms=None))]
    fn recv(&self, py: Python<'_>, timeout_ms: Option<u64>) -> PyResult<Option<PyTickEvent>> {
        let rt = stream_runtime()?;
        let rx = Arc::clone(&self.rx);
        let res = py.detach(|| {
            rt.block_on(async move {
                let mut guard = rx.lock().await;
                recv_with_timeout(timeout_ms, guard.recv()).await
            })
        });
        match res {
            Err(()) | Ok(None) => Ok(None),
            Ok(Some(Ok(tick))) => Ok(Some(PyTickEvent::from(tick))),
            Ok(Some(Err(e))) => Err(stream_err_to_py(e)),
        }
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&self, py: Python<'_>) -> PyResult<Option<PyTickEvent>> {
        self.recv(py, None)
    }
}

/// Asyncio polling tick stream returned by `AsyncClient.stream_ticks`.
#[pyclass(name = "AsyncTickStream")]
pub struct PyAsyncTickStream {
    pub(crate) rx: Arc<TokioMutex<mpsc::Receiver<Result<Tick, StreamError>>>>,
    pub(crate) runtime: Arc<SafeRuntime>,
}
#[pymethods]
impl PyAsyncTickStream {
    #[pyo3(signature = (timeout_ms=None))]
    async fn recv(&self, timeout_ms: Option<u64>) -> PyResult<Option<PyTickEvent>> {
        let rx = Arc::clone(&self.rx);
        let rt = Arc::clone(&self.runtime);
        let res = self
            .runtime
            .spawn_blocking(move || {
                rt.block_on(async move {
                    let mut guard = rx.lock().await;
                    recv_with_timeout(timeout_ms, guard.recv()).await
                })
            })
            .await
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}")))?;
        match res {
            Err(()) | Ok(None) => Ok(None),
            Ok(Some(Ok(tick))) => Ok(Some(PyTickEvent::from(tick))),
            Ok(Some(Err(e))) => Err(stream_err_to_py(e)),
        }
    }

    fn __aiter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __anext__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let rx = Arc::clone(&self.rx);
        let rt = Arc::clone(&self.runtime);
        let rt_block = Arc::clone(&rt);
        let coroutine = new_coroutine(pyo3::intern!(py, "__anext__"), None, None, async move {
            let _attached = unsafe { AssumeAttachedInCoroutine::new() };
            let res = rt
                .spawn_blocking(move || {
                    rt_block.block_on(async move {
                        let mut guard = rx.lock().await;
                        guard.recv().await
                    })
                })
                .await
                .map_err(|e| {
                    pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}"))
                })?;
            let py = _attached.py();
            match res {
                Some(Ok(tick)) => Ok(Py::new(py, PyTickEvent::from(tick))?.into_any()),
                None => Err(PyStopAsyncIteration::new_err(())),
                Some(Err(e)) => Err(stream_err_to_py(e)),
            }
        });
        Ok(Py::new(py, coroutine)?.into_any())
    }
}

/// Synchronous polling bar stream returned by `Client.stream_bars`.
#[pyclass(name = "BarStream")]
pub struct PyBarStream {
    pub(crate) rx: Arc<TokioMutex<mpsc::Receiver<Result<Bar, StreamError>>>>,
}
#[pymethods]
impl PyBarStream {
    #[pyo3(signature = (timeout_ms=None))]
    fn recv(&self, py: Python<'_>, timeout_ms: Option<u64>) -> PyResult<Option<PyBar>> {
        let rt = stream_runtime()?;
        let rx = Arc::clone(&self.rx);
        let res = py.detach(|| {
            rt.block_on(async move {
                let mut guard = rx.lock().await;
                recv_with_timeout(timeout_ms, guard.recv()).await
            })
        });
        match res {
            Err(()) | Ok(None) => Ok(None),
            Ok(Some(Ok(bar))) => Ok(Some(PyBar::from(bar))),
            Ok(Some(Err(e))) => Err(stream_err_to_py(e)),
        }
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&self, py: Python<'_>) -> PyResult<Option<PyBar>> {
        self.recv(py, None)
    }
}

/// Asyncio polling bar stream returned by `AsyncClient.stream_bars`.
#[pyclass(name = "AsyncBarStream")]
pub struct PyAsyncBarStream {
    pub(crate) rx: Arc<TokioMutex<mpsc::Receiver<Result<Bar, StreamError>>>>,
    pub(crate) runtime: Arc<SafeRuntime>,
}
#[pymethods]
impl PyAsyncBarStream {
    #[pyo3(signature = (timeout_ms=None))]
    async fn recv(&self, timeout_ms: Option<u64>) -> PyResult<Option<PyBar>> {
        let rx = Arc::clone(&self.rx);
        let rt = Arc::clone(&self.runtime);
        let res = self
            .runtime
            .spawn_blocking(move || {
                rt.block_on(async move {
                    let mut guard = rx.lock().await;
                    recv_with_timeout(timeout_ms, guard.recv()).await
                })
            })
            .await
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}")))?;
        match res {
            Err(()) | Ok(None) => Ok(None),
            Ok(Some(Ok(bar))) => Ok(Some(PyBar::from(bar))),
            Ok(Some(Err(e))) => Err(stream_err_to_py(e)),
        }
    }

    fn __aiter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __anext__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let rx = Arc::clone(&self.rx);
        let rt = Arc::clone(&self.runtime);
        let rt_block = Arc::clone(&rt);
        let coroutine = new_coroutine(pyo3::intern!(py, "__anext__"), None, None, async move {
            let _attached = unsafe { AssumeAttachedInCoroutine::new() };
            let res = rt
                .spawn_blocking(move || {
                    rt_block.block_on(async move {
                        let mut guard = rx.lock().await;
                        guard.recv().await
                    })
                })
                .await
                .map_err(|e| {
                    pyo3::exceptions::PyRuntimeError::new_err(format!("join error: {e}"))
                })?;
            let py = _attached.py();
            match res {
                Some(Ok(bar)) => Ok(Py::new(py, PyBar::from(bar))?.into_any()),
                None => Err(PyStopAsyncIteration::new_err(())),
                Some(Err(e)) => Err(stream_err_to_py(e)),
            }
        });
        Ok(Py::new(py, coroutine)?.into_any())
    }
}

/// Register typed event and streaming classes on the Python module.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyTickEvent>()?;
    m.add_class::<PyTradeEvent>()?;
    m.add_class::<PyBookEvent>()?;
    m.add_class::<PyBookLevel>()?;
    m.add_class::<PyBookSnapshot>()?;
    m.add_class::<PyBookStream>()?;
    m.add_class::<PyBarEvent>()?;
    m.add_class::<PyStreamMode>()?;
    {
        m.add_class::<PyBackpressurePolicy>()?;
        m.add_class::<PyStreamConfig>()?;
        m.add_class::<PySequenceTracker>()?;
        m.add_class::<PyTickSubscription>()?;
        m.add_class::<PyAsyncTickSubscription>()?;
        m.add_class::<PyBookSubscription>()?;
        m.add_class::<PyAsyncBookSubscription>()?;
        m.add_class::<PyTradeSubscription>()?;
        m.add_class::<PyAsyncTradeSubscription>()?;
        m.add_class::<PyTickStream>()?;
        m.add_class::<PyAsyncTickStream>()?;
        m.add_class::<PyBarStream>()?;
        m.add_class::<PyAsyncBarStream>()?;
    }
    Ok(())
}
