//! Arrow / pandas export helpers for historical rates and ticks.
//!
//! Converts [`PyRate`] and [`PyTick`] sequences into Apache Arrow tables via
//! PyArrow, with a [`to_pandas`](crate::PyHistoryResult::to_pandas) convenience
//! on [`PyHistoryResult`]. PyArrow is imported lazily at call time so the
//! extension remains usable without it installed.

use pyo3::exceptions::PyImportError;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};

use crate::{PyRate, PyTick};

const RATE_NAMES: [&str; 8] = [
    "time",
    "open",
    "high",
    "low",
    "close",
    "tick_volume",
    "spread",
    "real_volume",
];

const TICK_NAMES: [&str; 10] = [
    "symbol",
    "time_msc",
    "time",
    "bid",
    "ask",
    "last",
    "volume",
    "volume_real",
    "flags",
    "event_seq",
];

fn import_pyarrow(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    py.import("pyarrow").map_err(|_| {
        PyImportError::new_err(
            "pyarrow is required for to_arrow() / to_pandas(); install it with `pip install pyarrow`",
        )
    })
}

fn i64_list(py: Python<'_>, values: impl IntoIterator<Item = i64>) -> PyResult<Bound<'_, PyList>> {
    PyList::new(py, values.into_iter().collect::<Vec<_>>())
}

fn f64_list(py: Python<'_>, values: impl IntoIterator<Item = f64>) -> PyResult<Bound<'_, PyList>> {
    PyList::new(py, values.into_iter().collect::<Vec<_>>())
}

fn str_list(
    py: Python<'_>,
    values: impl IntoIterator<Item = String>,
) -> PyResult<Bound<'_, PyList>> {
    PyList::new(py, values.into_iter().collect::<Vec<_>>())
}

/// Build an array from a Python list, using `null` type for empty input so the
/// type can still be inferred.
fn array_from_list<'py>(
    py: Python<'py>,
    pa: &Bound<'py, PyModule>,
    list: Bound<'py, PyList>,
    r#type: Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    if list.is_empty() {
        return pa.call_method1("array", (PyList::empty(py), r#type));
    }
    pa.call_method1("array", (list, r#type))
}

/// Convert a slice of [`PyRate`] into a PyArrow `Table`.
pub fn rates_to_arrow_table(py: Python<'_>, rates: &[PyRate]) -> PyResult<Py<PyAny>> {
    let pa = import_pyarrow(py)?;
    let int64 = pa.getattr("int64")?.call0()?;
    let float64 = pa.getattr("float64")?.call0()?;
    let int32 = pa.getattr("int32")?.call0()?;

    let times = i64_list(py, rates.iter().map(|r| r.time))?;
    let opens = f64_list(py, rates.iter().map(|r| r.open))?;
    let highs = f64_list(py, rates.iter().map(|r| r.high))?;
    let lows = f64_list(py, rates.iter().map(|r| r.low))?;
    let closes = f64_list(py, rates.iter().map(|r| r.close))?;
    let volumes = i64_list(py, rates.iter().map(|r| r.volume))?;
    let spreads = i64_list(py, rates.iter().map(|r| r.spread as i64))?;
    let real_volumes = i64_list(py, rates.iter().map(|r| r.real_volume))?;

    let columns: Vec<Py<PyAny>> = vec![
        array_from_list(py, &pa, times, int64.clone())?.into(),
        array_from_list(py, &pa, opens, float64.clone())?.into(),
        array_from_list(py, &pa, highs, float64.clone())?.into(),
        array_from_list(py, &pa, lows, float64.clone())?.into(),
        array_from_list(py, &pa, closes, float64.clone())?.into(),
        array_from_list(py, &pa, volumes, int64.clone())?.into(),
        array_from_list(py, &pa, spreads, int32)?.into(),
        array_from_list(py, &pa, real_volumes, int64)?.into(),
    ];
    let names_tuple = PyTuple::new(py, RATE_NAMES)?;
    let table_class = pa.getattr("Table")?;
    let table = table_class.call_method1("from_arrays", (columns, names_tuple))?;
    Ok(table.into())
}

/// Convert a slice of [`PyTick`] into a PyArrow `Table`.
pub fn ticks_to_arrow_table(py: Python<'_>, ticks: &[PyTick]) -> PyResult<Py<PyAny>> {
    let pa = import_pyarrow(py)?;
    let utf8 = pa.getattr("string")?.call0()?;
    let int64 = pa.getattr("int64")?.call0()?;
    let float64 = pa.getattr("float64")?.call0()?;
    let uint64 = pa.getattr("uint64")?.call0()?;
    let uint32 = pa.getattr("uint32")?.call0()?;

    let symbols = str_list(py, ticks.iter().map(|t| t.symbol.clone()))?;
    let time_mscs = i64_list(py, ticks.iter().map(|t| t.time_msc))?;
    let times = i64_list(py, ticks.iter().map(|t| t.time))?;
    let bids = f64_list(py, ticks.iter().map(|t| t.bid))?;
    let asks = f64_list(py, ticks.iter().map(|t| t.ask))?;
    let lasts = f64_list(py, ticks.iter().map(|t| t.last))?;
    let volumes = i64_list(py, ticks.iter().map(|t| t.volume as i64))?;
    let volume_reals = f64_list(py, ticks.iter().map(|t| t.volume_real))?;
    let flags = i64_list(py, ticks.iter().map(|t| t.flags as i64))?;
    let event_seqs = i64_list(py, ticks.iter().map(|t| t.event_seq as i64))?;

    let columns: Vec<Py<PyAny>> = vec![
        array_from_list(py, &pa, symbols, utf8.clone())?.into(),
        array_from_list(py, &pa, time_mscs, int64.clone())?.into(),
        array_from_list(py, &pa, times, int64.clone())?.into(),
        array_from_list(py, &pa, bids, float64.clone())?.into(),
        array_from_list(py, &pa, asks, float64.clone())?.into(),
        array_from_list(py, &pa, lasts, float64.clone())?.into(),
        array_from_list(py, &pa, volumes, uint64.clone())?.into(),
        array_from_list(py, &pa, volume_reals, float64.clone())?.into(),
        array_from_list(py, &pa, flags, uint32.clone())?.into(),
        array_from_list(py, &pa, event_seqs, uint64)?.into(),
    ];
    let names_tuple = PyTuple::new(py, TICK_NAMES)?;
    let table_class = pa.getattr("Table")?;
    let table = table_class.call_method1("from_arrays", (columns, names_tuple))?;
    Ok(table.into())
}
