//! Optional NumPy structured-array and pure-Python namedtuple/columnar
//! conversions for market history bars, rates, and ticks.

use mt5_bridge::{Bar, Rate};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBytes, PyDict, PyList};

use crate::streaming::PyTickEvent;
use crate::{PyBar, PyRate, PyTick};

static BARS_COLUMNS_CLS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static RATES_COLUMNS_CLS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static BAR_TUPLE_CLS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static RATE_TUPLE_CLS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static TICK_TUPLE_CLS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

const BAR_FIELDS: [&str; 6] = ["time", "open", "high", "low", "close", "volume"];
const RATE_FIELDS: [&str; 8] = [
    "time",
    "open",
    "high",
    "low",
    "close",
    "tick_volume",
    "spread",
    "real_volume",
];
const TICK_FIELDS: [&str; 9] = [
    "symbol",
    "time_msc",
    "time",
    "bid",
    "ask",
    "last",
    "volume",
    "flags",
    "event_seq",
];

/// Common field accessor for `mt5_bridge::Rate` and `PyRate`.
pub trait RateView {
    fn time(&self) -> i64;
    fn open(&self) -> f64;
    fn high(&self) -> f64;
    fn low(&self) -> f64;
    fn close(&self) -> f64;
    fn volume(&self) -> i64;
    fn spread(&self) -> i32;
    fn real_volume(&self) -> i64;
}

impl RateView for Rate {
    fn time(&self) -> i64 {
        self.time
    }
    fn open(&self) -> f64 {
        self.open
    }
    fn high(&self) -> f64 {
        self.high
    }
    fn low(&self) -> f64 {
        self.low
    }
    fn close(&self) -> f64 {
        self.close
    }
    fn volume(&self) -> i64 {
        self.volume
    }
    fn spread(&self) -> i32 {
        self.spread
    }
    fn real_volume(&self) -> i64 {
        self.real_volume
    }
}

impl RateView for PyRate {
    fn time(&self) -> i64 {
        self.time
    }
    fn open(&self) -> f64 {
        self.open
    }
    fn high(&self) -> f64 {
        self.high
    }
    fn low(&self) -> f64 {
        self.low
    }
    fn close(&self) -> f64 {
        self.close
    }
    fn volume(&self) -> i64 {
        self.volume
    }
    fn spread(&self) -> i32 {
        self.spread
    }
    fn real_volume(&self) -> i64 {
        self.real_volume
    }
}

/// Common field accessor for `PyTick` and `PyTickEvent`.
pub trait TickView {
    fn symbol(&self) -> &str;
    fn time_msc(&self) -> i64;
    fn time(&self) -> i64;
    fn bid(&self) -> f64;
    fn ask(&self) -> f64;
    fn last(&self) -> f64;
    fn volume(&self) -> u64;
    fn flags(&self) -> u32;
    fn event_seq(&self) -> u64;
}

impl TickView for PyTick {
    fn symbol(&self) -> &str {
        &self.symbol
    }
    fn time_msc(&self) -> i64 {
        self.time_msc
    }
    fn time(&self) -> i64 {
        self.time
    }
    fn bid(&self) -> f64 {
        self.bid
    }
    fn ask(&self) -> f64 {
        self.ask
    }
    fn last(&self) -> f64 {
        self.last
    }
    fn volume(&self) -> u64 {
        self.volume
    }
    fn flags(&self) -> u32 {
        self.flags
    }
    fn event_seq(&self) -> u64 {
        self.event_seq
    }
}

impl TickView for PyTickEvent {
    fn symbol(&self) -> &str {
        &self.symbol
    }
    fn time_msc(&self) -> i64 {
        self.time_msc
    }
    fn time(&self) -> i64 {
        self.time
    }
    fn bid(&self) -> f64 {
        self.bid
    }
    fn ask(&self) -> f64 {
        self.ask
    }
    fn last(&self) -> f64 {
        self.last
    }
    fn volume(&self) -> u64 {
        self.volume
    }
    fn flags(&self) -> u32 {
        self.flags
    }
    fn event_seq(&self) -> u64 {
        self.event_seq
    }
}

fn namedtuple_class<'py>(
    py: Python<'py>,
    cache: &PyOnceLock<Py<PyAny>>,
    type_name: &str,
    fields: &[&str],
) -> PyResult<Bound<'py, PyAny>> {
    if let Some(cls) = cache.get(py) {
        return Ok(cls.bind(py).clone());
    }
    let collections = py.import("collections")?;
    let field_list = PyList::new(py, fields)?;
    let cls = collections.call_method1("namedtuple", (type_name, field_list))?;
    let _ = cache.set(py, cls.clone().unbind());
    Ok(cls)
}

fn build_structured_array<'py>(
    py: Python<'py>,
    np: &Bound<'py, PyModule>,
    dtype_spec: &[(&str, &str)],
    buf: &[u8],
) -> PyResult<Py<PyAny>> {
    let spec_list = PyList::new(py, dtype_spec)?;
    let kwargs = PyDict::new(py);
    kwargs.set_item("align", false)?;
    let dtype = np.getattr("dtype")?.call((spec_list,), Some(&kwargs))?;
    let py_bytes = PyBytes::new(py, buf);
    let arr = np
        .call_method1("frombuffer", (py_bytes, dtype))?
        .call_method0("copy")?;
    Ok(arr.unbind())
}

/// Convert a slice of `Bar` into a NumPy structured array when `numpy` is
/// available, or fall back to a `BarsColumns` namedtuple of Python lists.
pub fn bars_to_numpy_or_columns(py: Python<'_>, bars: &[Bar]) -> PyResult<Py<PyAny>> {
    if let Ok(np) = py.import("numpy") {
        // 48-byte packed record: time(i64) + 5 * f64.
        let mut buf = Vec::with_capacity(bars.len() * 48);
        for b in bars {
            buf.extend_from_slice(&b.time.to_le_bytes());
            buf.extend_from_slice(&b.open.to_le_bytes());
            buf.extend_from_slice(&b.high.to_le_bytes());
            buf.extend_from_slice(&b.low.to_le_bytes());
            buf.extend_from_slice(&b.close.to_le_bytes());
            buf.extend_from_slice(&b.volume.to_le_bytes());
        }
        let spec = [
            ("time", "<i8"),
            ("open", "<f8"),
            ("high", "<f8"),
            ("low", "<f8"),
            ("close", "<f8"),
            ("volume", "<f8"),
        ];
        return build_structured_array(py, &np, &spec, &buf);
    }

    bars_to_columns(py, bars)
}

/// Convert a slice of `Bar` into a `BarsColumns` namedtuple of Python lists.
pub fn bars_to_columns(py: Python<'_>, bars: &[Bar]) -> PyResult<Py<PyAny>> {
    let cls = namedtuple_class(py, &BARS_COLUMNS_CLS, "BarsColumns", &BAR_FIELDS)?;
    let time = PyList::new(py, bars.iter().map(|b| b.time))?;
    let open = PyList::new(py, bars.iter().map(|b| b.open))?;
    let high = PyList::new(py, bars.iter().map(|b| b.high))?;
    let low = PyList::new(py, bars.iter().map(|b| b.low))?;
    let close = PyList::new(py, bars.iter().map(|b| b.close))?;
    let volume = PyList::new(py, bars.iter().map(|b| b.volume))?;
    let obj = cls.call1((time, open, high, low, close, volume))?;
    Ok(obj.unbind())
}

/// Convert a slice of `Rate` or `PyRate` into a NumPy structured array when
/// `numpy` is available, or fall back to a `RatesColumns` namedtuple of lists.
pub fn rates_to_numpy_or_columns<R: RateView>(py: Python<'_>, rates: &[R]) -> PyResult<Py<PyAny>> {
    if let Ok(np) = py.import("numpy") {
        // 60-byte packed record matching Mt5Rate wire layout.
        let mut buf = Vec::with_capacity(rates.len() * 60);
        for r in rates {
            buf.extend_from_slice(&r.time().to_le_bytes());
            buf.extend_from_slice(&r.open().to_le_bytes());
            buf.extend_from_slice(&r.high().to_le_bytes());
            buf.extend_from_slice(&r.low().to_le_bytes());
            buf.extend_from_slice(&r.close().to_le_bytes());
            buf.extend_from_slice(&r.volume().to_le_bytes());
            buf.extend_from_slice(&r.spread().to_le_bytes());
            buf.extend_from_slice(&r.real_volume().to_le_bytes());
        }
        let spec = [
            ("time", "<i8"),
            ("open", "<f8"),
            ("high", "<f8"),
            ("low", "<f8"),
            ("close", "<f8"),
            ("tick_volume", "<i8"),
            ("spread", "<i4"),
            ("real_volume", "<i8"),
        ];
        return build_structured_array(py, &np, &spec, &buf);
    }

    rates_to_columns(py, rates)
}

/// Convert a slice of `Rate` or `PyRate` into a `RatesColumns` namedtuple of lists.
pub fn rates_to_columns<R: RateView>(py: Python<'_>, rates: &[R]) -> PyResult<Py<PyAny>> {
    let cls = namedtuple_class(py, &RATES_COLUMNS_CLS, "RatesColumns", &RATE_FIELDS)?;
    let time = PyList::new(py, rates.iter().map(RateView::time))?;
    let open = PyList::new(py, rates.iter().map(RateView::open))?;
    let high = PyList::new(py, rates.iter().map(RateView::high))?;
    let low = PyList::new(py, rates.iter().map(RateView::low))?;
    let close = PyList::new(py, rates.iter().map(RateView::close))?;
    let tick_volume = PyList::new(py, rates.iter().map(RateView::volume))?;
    let spread = PyList::new(py, rates.iter().map(RateView::spread))?;
    let real_volume = PyList::new(py, rates.iter().map(RateView::real_volume))?;
    let obj = cls.call1((
        time,
        open,
        high,
        low,
        close,
        tick_volume,
        spread,
        real_volume,
    ))?;
    Ok(obj.unbind())
}

/// Convert a `PyBar` to a `BarTuple` namedtuple.
pub fn bar_to_namedtuple(py: Python<'_>, bar: &PyBar) -> PyResult<Py<PyAny>> {
    let cls = namedtuple_class(py, &BAR_TUPLE_CLS, "BarTuple", &BAR_FIELDS)?;
    let obj = cls.call1((bar.time, bar.open, bar.high, bar.low, bar.close, bar.volume))?;
    Ok(obj.unbind())
}

/// Convert a `PyRate` to a `RateTuple` namedtuple.
pub fn rate_to_namedtuple(py: Python<'_>, rate: &PyRate) -> PyResult<Py<PyAny>> {
    let cls = namedtuple_class(py, &RATE_TUPLE_CLS, "RateTuple", &RATE_FIELDS)?;
    let obj = cls.call1((
        rate.time,
        rate.open,
        rate.high,
        rate.low,
        rate.close,
        rate.volume,
        rate.spread,
        rate.real_volume,
    ))?;
    Ok(obj.unbind())
}

/// Convert a `PyTick` or `PyTickEvent` to a `TickTuple` namedtuple.
pub fn tick_to_namedtuple<T: TickView>(py: Python<'_>, tick: &T) -> PyResult<Py<PyAny>> {
    let cls = namedtuple_class(py, &TICK_TUPLE_CLS, "TickTuple", &TICK_FIELDS)?;
    let obj = cls.call1((
        tick.symbol(),
        tick.time_msc(),
        tick.time(),
        tick.bid(),
        tick.ask(),
        tick.last(),
        tick.volume(),
        tick.flags(),
        tick.event_seq(),
    ))?;
    Ok(obj.unbind())
}
