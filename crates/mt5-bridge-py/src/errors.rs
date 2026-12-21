//! Python exception hierarchy and MT5 retcode helpers.
#![allow(clippy::disallowed_methods)]

use std::sync::Mutex;

use pyo3::create_exception;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

use mt5_bridge::error::{
    classify_retcode as rust_classify_retcode, mt5_retcode_description as rust_retcode_description,
    Mt5Error as RustMt5Error, RetcodeClass as RustRetcodeClass,
};

create_exception!(
    mt5_bridge_py,
    Mt5Error,
    PyRuntimeError,
    "Base exception for all MT5 bridge errors."
);
create_exception!(
    mt5_bridge_py,
    ExecutionUnknown,
    Mt5Error,
    "Order outcome is unknown; reconciliation is required before retrying."
);
create_exception!(
    mt5_bridge_py,
    RiskRejected,
    Mt5Error,
    "Order rejected by pre-trade risk engine."
);
create_exception!(
    mt5_bridge_py,
    PreflightRejected,
    Mt5Error,
    "Order rejected by preflight validation before broker transmission."
);
create_exception!(
    mt5_bridge_py,
    Transmission,
    Mt5Error,
    "Transport, pipe, timeout, or connection failure."
);
create_exception!(
    mt5_bridge_py,
    Rejected,
    Mt5Error,
    "Order or operation definitively rejected by MT5 or idempotency/ownership guard."
);
create_exception!(
    mt5_bridge_py,
    StreamError,
    Mt5Error,
    "Base exception for market data and event streaming errors."
);
create_exception!(
    mt5_bridge_py,
    StreamLaggedError,
    StreamError,
    "Stream consumer fell behind broadcast buffer and skipped events."
);
create_exception!(
    mt5_bridge_py,
    StreamGapError,
    StreamError,
    "Upstream event sequence gap detected."
);

/// Classification of MT5 trade return codes according to execution certainty.
#[pyclass(name = "RetcodeClass", eq, eq_int)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyRetcodeClass {
    Accepted = 0,
    Filled = 1,
    PartiallyFilled = 2,
    DefinitivelyNotExecuted = 3,
    Ambiguous = 4,
}

impl From<RustRetcodeClass> for PyRetcodeClass {
    fn from(c: RustRetcodeClass) -> Self {
        match c {
            RustRetcodeClass::Accepted => Self::Accepted,
            RustRetcodeClass::Filled => Self::Filled,
            RustRetcodeClass::PartiallyFilled => Self::PartiallyFilled,
            RustRetcodeClass::DefinitivelyNotExecuted => Self::DefinitivelyNotExecuted,
            RustRetcodeClass::Ambiguous => Self::Ambiguous,
        }
    }
}

#[pymethods]
impl PyRetcodeClass {
    fn __repr__(&self) -> &'static str {
        match self {
            Self::Accepted => "RetcodeClass.Accepted",
            Self::Filled => "RetcodeClass.Filled",
            Self::PartiallyFilled => "RetcodeClass.PartiallyFilled",
            Self::DefinitivelyNotExecuted => "RetcodeClass.DefinitivelyNotExecuted",
            Self::Ambiguous => "RetcodeClass.Ambiguous",
        }
    }
}

/// Classify an MT5 trade retcode into a [`PyRetcodeClass`].
#[pyfunction]
pub fn classify_retcode(retcode: u32) -> PyRetcodeClass {
    rust_classify_retcode(retcode).into()
}

/// Return a human-readable description for a standard MT5 trade retcode.
#[pyfunction]
pub fn mt5_retcode_description(retcode: u32) -> &'static str {
    rust_retcode_description(retcode)
}

fn set_attr<V: for<'py> IntoPyObject<'py>>(py: Python<'_>, err: &PyErr, name: &str, value: V) {
    let _ = err.value(py).setattr(name, value);
}

fn make_err<T: pyo3::type_object::PyTypeInfo>(
    msg: String,
    configure: impl FnOnce(Python<'_>, &PyErr),
) -> PyErr {
    let py_err = PyErr::new::<T, _>(msg);
    Python::attach(|py| {
        configure(py, &py_err);
    });
    py_err
}

static LAST_ERROR: Mutex<(i32, String)> = Mutex::new((0, String::new()));

fn record_last_error(code: i32, msg: &str) {
    if let Ok(mut guard) = LAST_ERROR.lock() {
        *guard = (code, msg.to_string());
    }
}

fn error_code(err: &RustMt5Error) -> i32 {
    match err {
        RustMt5Error::OrderSendFailed { retcode, .. }
        | RustMt5Error::OrderCloseFailed { retcode, .. }
        | RustMt5Error::OrderModifyFailed { retcode, .. } => *retcode as i32,
        RustMt5Error::InitFailed(status)
        | RustMt5Error::CopyRatesFailed { status, .. }
        | RustMt5Error::CopyTicksFailed { status, .. }
        | RustMt5Error::AccountInfoFailed(status)
        | RustMt5Error::SymbolsTotalFailed(status)
        | RustMt5Error::SymbolsGetFailed(status)
        | RustMt5Error::CalendarEventsFailed(status)
        | RustMt5Error::CalendarCountriesFailed(status)
        | RustMt5Error::StatsFailed(status)
        | RustMt5Error::TerminalInfoFailed(status)
        | RustMt5Error::VersionFailed(status)
        | RustMt5Error::PositionsFailed(status)
        | RustMt5Error::OrdersFailed(status)
        | RustMt5Error::DealsFailed(status)
        | RustMt5Error::HistoryOrdersTotalFailed(status)
        | RustMt5Error::HistoryOrdersFailed(status)
        | RustMt5Error::OrderCalcMarginFailed { status, .. }
        | RustMt5Error::OrderCalcProfitFailed { status, .. }
        | RustMt5Error::OrderCheckFailed { status, .. } => *status,
        _ => -1,
    }
}

/// Return `(code, description)` of the most recent bridge error (or `(0, "")` if none).
#[pyfunction]
pub(crate) fn last_error() -> (i32, String) {
    match LAST_ERROR.lock() {
        Ok(guard) => guard.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    }
}

/// Convert a Rust [`RustMt5Error`] into a typed Python [`Mt5Error`] subclass with structured attributes.
pub(crate) fn to_py_err(err: RustMt5Error) -> PyErr {
    let msg = err.to_string();
    record_last_error(error_code(&err), &msg);
    match err {
        RustMt5Error::UnknownExecutionState {
            symbol,
            client_order_id,
            description,
        } => make_err::<ExecutionUnknown>(msg, |py, e| {
            set_attr(py, e, "symbol", symbol);
            set_attr(py, e, "client_order_id", client_order_id);
            set_attr(py, e, "description", description);
        }),
        RustMt5Error::UnresolvedUnknownOrders {
            symbol,
            client_order_ids,
        } => make_err::<ExecutionUnknown>(msg, |py, e| {
            set_attr(py, e, "symbol", symbol);
            set_attr(py, e, "client_order_ids", client_order_ids);
        }),
        RustMt5Error::RiskRejected { rule, detail } => make_err::<RiskRejected>(msg, |py, e| {
            set_attr(py, e, "rule", rule);
            set_attr(py, e, "detail", detail);
        }),
        RustMt5Error::PreflightRejected(reason) => make_err::<PreflightRejected>(msg, |py, e| {
            set_attr(py, e, "reason", reason);
        }),
        RustMt5Error::TransmissionFailed(_)
        | RustMt5Error::PipeDisconnected
        | RustMt5Error::ChannelDisconnected
        | RustMt5Error::ServerAuthFailed
        | RustMt5Error::AlreadyConnected => make_err::<Transmission>(msg, |_, _| {}),
        RustMt5Error::Timeout { operation } => make_err::<Transmission>(msg, |py, e| {
            set_attr(py, e, "operation", operation);
        }),
        RustMt5Error::InitFailed(status) => make_err::<Transmission>(msg, |py, e| {
            set_attr(py, e, "status", status);
        }),
        RustMt5Error::OrderSendFailed {
            symbol,
            retcode,
            description,
        } => make_err::<Rejected>(msg, |py, e| {
            set_attr(py, e, "symbol", symbol);
            set_attr(py, e, "retcode", retcode);
            set_attr(py, e, "description", description);
        }),
        RustMt5Error::OrderCloseFailed {
            ticket,
            retcode,
            description,
        }
        | RustMt5Error::OrderModifyFailed {
            ticket,
            retcode,
            description,
        } => make_err::<Rejected>(msg, |py, e| {
            set_attr(py, e, "ticket", ticket);
            set_attr(py, e, "retcode", retcode);
            set_attr(py, e, "description", description);
        }),
        RustMt5Error::RetryNotAllowed {
            client_order_id,
            reason,
        }
        | RustMt5Error::ClientOrderIdConflict {
            client_order_id,
            reason,
        } => make_err::<Rejected>(msg, |py, e| {
            set_attr(py, e, "client_order_id", client_order_id);
            set_attr(py, e, "reason", reason);
        }),
        RustMt5Error::OwnershipMismatch {
            ticket,
            expected_magic,
            actual_magic,
        } => make_err::<Rejected>(msg, |py, e| {
            set_attr(py, e, "ticket", ticket);
            set_attr(py, e, "expected_magic", expected_magic);
            set_attr(py, e, "actual_magic", actual_magic);
        }),
        RustMt5Error::CopyRatesFailed { symbol, status }
        | RustMt5Error::CopyTicksFailed { symbol, status } => make_err::<Mt5Error>(msg, |py, e| {
            set_attr(py, e, "symbol", symbol);
            set_attr(py, e, "status", status);
        }),
        RustMt5Error::AccountInfoFailed(status)
        | RustMt5Error::SymbolsTotalFailed(status)
        | RustMt5Error::SymbolsGetFailed(status)
        | RustMt5Error::CalendarEventsFailed(status)
        | RustMt5Error::CalendarCountriesFailed(status)
        | RustMt5Error::StatsFailed(status)
        | RustMt5Error::TerminalInfoFailed(status)
        | RustMt5Error::VersionFailed(status)
        | RustMt5Error::PositionsFailed(status)
        | RustMt5Error::OrdersFailed(status)
        | RustMt5Error::DealsFailed(status)
        | RustMt5Error::HistoryOrdersTotalFailed(status)
        | RustMt5Error::HistoryOrdersFailed(status) => make_err::<Mt5Error>(msg, |py, e| {
            set_attr(py, e, "status", status);
        }),
        RustMt5Error::OrderCalcMarginFailed { symbol, status } => {
            make_err::<Mt5Error>(msg, |py, e| {
                set_attr(py, e, "symbol", symbol);
                set_attr(py, e, "status", status);
            })
        }
        RustMt5Error::OrderCalcProfitFailed { symbol, status } => {
            make_err::<Mt5Error>(msg, |py, e| {
                set_attr(py, e, "symbol", symbol);
                set_attr(py, e, "status", status);
            })
        }
        RustMt5Error::OrderCheckFailed { symbol, status } => make_err::<Mt5Error>(msg, |py, e| {
            set_attr(py, e, "symbol", symbol);
            set_attr(py, e, "status", status);
        }),
        RustMt5Error::KillSwitchRejected(reason) => make_err::<Mt5Error>(msg, |py, e| {
            set_attr(py, e, "reason", reason);
        }),
        RustMt5Error::SymbolInfoFailed(symbol)
        | RustMt5Error::SymbolTickFailed(symbol)
        | RustMt5Error::SymbolSelectFailed(symbol) => make_err::<Mt5Error>(msg, |py, e| {
            set_attr(py, e, "symbol", symbol);
        }),
        RustMt5Error::PositionsTruncated { returned, total }
        | RustMt5Error::OrdersTruncated { returned, total } => {
            make_err::<Mt5Error>(msg, |py, e| {
                set_attr(py, e, "returned", returned);
                set_attr(py, e, "total", total);
            })
        }
        RustMt5Error::DealHistoryTruncated { returned, capacity }
        | RustMt5Error::HistoryOrdersTruncated { returned, capacity } => {
            make_err::<Mt5Error>(msg, |py, e| {
                set_attr(py, e, "returned", returned);
                set_attr(py, e, "capacity", capacity);
            })
        }
        RustMt5Error::InvalidTimeRange { start, end } => make_err::<Mt5Error>(msg, |py, e| {
            set_attr(py, e, "start", start);
            set_attr(py, e, "end", end);
        }),
        RustMt5Error::ReconciliationError(_)
        | RustMt5Error::PersistenceError(_)
        | RustMt5Error::UnsupportedFeature(_)
        | RustMt5Error::InteriorNullByte(_)
        | RustMt5Error::JoinError(_)
        | RustMt5Error::InvalidRequest(_)
        | RustMt5Error::ConfigError(_)
        | RustMt5Error::Other(_) => make_err::<Mt5Error>(msg, |_, _| {}),
    }
}

/// Convert a Rust [`mt5_bridge::StreamError`] into a Python [`StreamError`] subclass.
#[cfg(feature = "async")]
pub(crate) fn stream_err_to_py(err: mt5_bridge::StreamError) -> PyErr {
    let msg = err.to_string();
    match err {
        mt5_bridge::StreamError::Lagged { skipped } => {
            record_last_error(-1, &msg);
            make_err::<StreamLaggedError>(msg, |py, e| {
                set_attr(py, e, "skipped", skipped);
            })
        }
        mt5_bridge::StreamError::Gap { expected, got } => {
            record_last_error(-1, &msg);
            make_err::<StreamGapError>(msg, |py, e| {
                set_attr(py, e, "expected", expected);
                set_attr(py, e, "got", got);
            })
        }
        other => {
            record_last_error(-1, &msg);
            let _ = other;
            make_err::<StreamError>(msg, |_, _| {})
        }
    }
}

/// Register the exception hierarchy and retcode helpers on the Python module.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    let base = py.get_type::<Mt5Error>();
    base.setattr("retcode", py.None())?;
    base.setattr("symbol", py.None())?;
    base.setattr("ticket", py.None())?;
    base.setattr("client_order_id", py.None())?;
    base.setattr("status", py.None())?;

    m.add("Mt5Error", base)?;
    m.add("ExecutionUnknown", py.get_type::<ExecutionUnknown>())?;
    m.add("RiskRejected", py.get_type::<RiskRejected>())?;
    m.add("PreflightRejected", py.get_type::<PreflightRejected>())?;
    m.add("Transmission", py.get_type::<Transmission>())?;
    m.add("Rejected", py.get_type::<Rejected>())?;
    m.add("StreamError", py.get_type::<StreamError>())?;
    m.add("StreamLaggedError", py.get_type::<StreamLaggedError>())?;
    m.add("StreamGapError", py.get_type::<StreamGapError>())?;
    m.add_class::<PyRetcodeClass>()?;
    m.add_function(wrap_pyfunction!(classify_retcode, m)?)?;
    m.add_function(wrap_pyfunction!(mt5_retcode_description, m)?)?;
    m.add_function(wrap_pyfunction!(last_error, m)?)?;
    Ok(())
}
