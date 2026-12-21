//! MetaTrader 5 constants, Python `IntEnum` definitions, and argument parsers.

use std::str::FromStr;

use mt5_bridge::{
    CopyTicksFlags, FillingMode, OrderType, OrderTypeTime, Timeframe, TradeAction, EA_DEFAULT_MAGIC,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};

const TIMEFRAME_VARIANTS: &[(&str, i32)] = &[
    ("M1", 1),
    ("M2", 2),
    ("M3", 3),
    ("M4", 4),
    ("M5", 5),
    ("M6", 6),
    ("M10", 10),
    ("M12", 12),
    ("M15", 15),
    ("M20", 20),
    ("M30", 30),
    ("H1", 16385),
    ("H2", 16386),
    ("H3", 16387),
    ("H4", 16388),
    ("H6", 16390),
    ("H8", 16392),
    ("H12", 16396),
    ("D1", 16408),
    ("W1", 32769),
    ("MN1", 49153),
];

const ORDER_TYPE_VARIANTS: &[(&str, i32)] = &[
    ("BUY", 0),
    ("SELL", 1),
    ("BUY_LIMIT", 2),
    ("SELL_LIMIT", 3),
    ("BUY_STOP", 4),
    ("SELL_STOP", 5),
    ("BUY_STOP_LIMIT", 6),
    ("SELL_STOP_LIMIT", 7),
];

const FILLING_MODE_VARIANTS: &[(&str, i32)] = &[("FOK", 0), ("IOC", 1), ("RETURN", 2)];

const ORDER_TYPE_TIME_VARIANTS: &[(&str, i32)] = &[
    ("GTC", 0),
    ("DAY", 1),
    ("SPECIFIED", 2),
    ("SPECIFIED_DAY", 3),
];

const TRADE_ACTION_VARIANTS: &[(&str, i32)] = &[("DEAL", 1), ("CLOSE_BY", 7)];

const DEAL_ENTRY_VARIANTS: &[(&str, i32)] = &[("IN", 0), ("OUT", 1), ("INOUT", 2), ("OUT_BY", 3)];

const COPY_TICKS_VARIANTS: &[(&str, i32)] = &[("INFO", 1), ("TRADE", 2), ("ALL", 3)];

const TICK_FLAG_VARIANTS: &[(&str, i32)] = &[
    ("BID", 2),
    ("ASK", 4),
    ("LAST", 8),
    ("VOLUME", 16),
    ("BUY", 32),
    ("SELL", 64),
];

const TRADE_RETCODE_VARIANTS: &[(&str, i32)] = &[
    ("REQUOTE", 10004),
    ("REJECT", 10006),
    ("CANCEL", 10007),
    ("PLACED", 10008),
    ("DONE", 10009),
    ("DONE_PARTIAL", 10010),
    ("ERROR", 10011),
    ("TIMEOUT", 10012),
    ("INVALID", 10013),
    ("INVALID_VOLUME", 10014),
    ("INVALID_PRICE", 10015),
    ("INVALID_STOPS", 10016),
    ("TRADE_DISABLED", 10017),
    ("MARKET_CLOSED", 10018),
    ("NO_MONEY", 10019),
    ("PRICE_CHANGED", 10020),
    ("PRICE_OFF", 10021),
    ("INVALID_EXPIRATION", 10022),
    ("ORDER_CHANGED", 10023),
    ("TOO_MANY_REQUESTS", 10024),
    ("NO_CHANGES", 10025),
    ("SERVER_DISABLES_AT", 10026),
    ("CLIENT_DISABLES_AT", 10027),
    ("LOCKED", 10028),
    ("FROZEN", 10029),
    ("INVALID_FILL", 10030),
    ("CONNECTION", 10031),
    ("ONLY_REAL", 10032),
    ("LIMIT_ORDERS", 10033),
    ("LIMIT_VOLUME", 10034),
    ("INVALID_ORDER", 10035),
    ("POSITION_CLOSED", 10036),
    ("INVALID_CLOSE_VOLUME", 10038),
    ("CLOSE_ORDER_EXIST", 10039),
    ("LIMIT_POSITIONS", 10040),
];

/// Input argument accepting either a timeframe string (e.g. `"H1"`) or `Timeframe`/`TIMEFRAME_*` int.
#[derive(Clone, Debug, FromPyObject)]
pub(crate) enum PyTimeframeArg {
    Str(String),
    Int(i32),
}

/// Input argument accepting either an order-type string (e.g. `"buy"`) or `OrderType`/`ORDER_TYPE_*` int.
#[derive(Clone, Debug, FromPyObject)]
pub(crate) enum PyOrderTypeArg {
    Str(String),
    Int(i32),
}

/// Parse a timeframe from a string name or MT5 `ENUM_TIMEFRAMES` integer constant.
pub(crate) fn parse_timeframe(arg: PyTimeframeArg) -> PyResult<Timeframe> {
    match arg {
        PyTimeframeArg::Str(s) => Timeframe::from_str(&s).map_err(PyValueError::new_err),
        PyTimeframeArg::Int(v) => match v {
            1 => Ok(Timeframe::M1),
            2 => Ok(Timeframe::M2),
            3 => Ok(Timeframe::M3),
            4 => Ok(Timeframe::M4),
            5 => Ok(Timeframe::M5),
            6 => Ok(Timeframe::M6),
            10 => Ok(Timeframe::M10),
            12 => Ok(Timeframe::M12),
            15 => Ok(Timeframe::M15),
            20 => Ok(Timeframe::M20),
            30 => Ok(Timeframe::M30),
            16385 => Ok(Timeframe::H1),
            16386 => Ok(Timeframe::H2),
            16387 => Ok(Timeframe::H3),
            16388 => Ok(Timeframe::H4),
            16390 => Ok(Timeframe::H6),
            16392 => Ok(Timeframe::H8),
            16396 => Ok(Timeframe::H12),
            16408 => Ok(Timeframe::D1),
            32769 => Ok(Timeframe::W1),
            49153 => Ok(Timeframe::MN1),
            _ => Err(PyValueError::new_err(format!(
                "unknown timeframe constant: {v}"
            ))),
        },
    }
}

/// Canonical lower-case name for an [`OrderType`].
pub(crate) fn order_type_name(ot: OrderType) -> &'static str {
    match ot {
        OrderType::Buy => "buy",
        OrderType::Sell => "sell",
        OrderType::BuyLimit => "buy_limit",
        OrderType::SellLimit => "sell_limit",
        OrderType::BuyStop => "buy_stop",
        OrderType::SellStop => "sell_stop",
        OrderType::BuyStopLimit => "buy_stop_limit",
        OrderType::SellStopLimit => "sell_stop_limit",
    }
}

/// Parse an order type from a string name or MT5 `ENUM_ORDER_TYPE` integer constant.
pub(crate) fn parse_order_type(arg: PyOrderTypeArg) -> PyResult<OrderType> {
    match arg {
        PyOrderTypeArg::Str(s) => match s.to_ascii_lowercase().as_str() {
            "buy" => Ok(OrderType::Buy),
            "sell" => Ok(OrderType::Sell),
            "buy_limit" => Ok(OrderType::BuyLimit),
            "sell_limit" => Ok(OrderType::SellLimit),
            "buy_stop" => Ok(OrderType::BuyStop),
            "sell_stop" => Ok(OrderType::SellStop),
            "buy_stop_limit" => Ok(OrderType::BuyStopLimit),
            "sell_stop_limit" => Ok(OrderType::SellStopLimit),
            _ => Err(PyValueError::new_err(format!("unknown order type: {s}"))),
        },
        PyOrderTypeArg::Int(v) => match v {
            0 => Ok(OrderType::Buy),
            1 => Ok(OrderType::Sell),
            2 => Ok(OrderType::BuyLimit),
            3 => Ok(OrderType::SellLimit),
            4 => Ok(OrderType::BuyStop),
            5 => Ok(OrderType::SellStop),
            6 => Ok(OrderType::BuyStopLimit),
            7 => Ok(OrderType::SellStopLimit),
            _ => Err(PyValueError::new_err(format!(
                "unknown order type constant: {v}"
            ))),
        },
    }
}

/// Input argument accepting either a filling-mode string (e.g. `"fok"`) or MT5
/// `ENUM_ORDER_TYPE_FILLING` integer constant (`0`=FOK, `1`=IOC, `2`=RETURN).
#[derive(Clone, Debug, FromPyObject)]
pub(crate) enum PyFillingModeArg {
    Str(String),
    Int(i32),
}

/// Parse a filling mode from a string name or MT5 `ENUM_ORDER_TYPE_FILLING` integer constant.
pub(crate) fn parse_filling_mode(arg: PyFillingModeArg) -> PyResult<FillingMode> {
    match arg {
        PyFillingModeArg::Str(s) => match s.to_ascii_lowercase().as_str() {
            "fok" => Ok(FillingMode::Fok),
            "ioc" => Ok(FillingMode::Ioc),
            "return" => Ok(FillingMode::Return),
            _ => Err(PyValueError::new_err(format!("unknown filling mode: {s}"))),
        },
        PyFillingModeArg::Int(v) => match v {
            0 => Ok(FillingMode::Fok),
            1 => Ok(FillingMode::Ioc),
            2 => Ok(FillingMode::Return),
            _ => Err(PyValueError::new_err(format!(
                "unknown filling mode constant: {v}"
            ))),
        },
    }
}

/// Input argument accepting either a lifetime-policy string (e.g. `"day"`) or MT5
/// `ENUM_ORDER_TYPE_TIME` integer constant (`0`=GTC, `1`=DAY, `2`=SPECIFIED,
/// `3`=SPECIFIED_DAY).
#[derive(Clone, Debug, FromPyObject)]
pub(crate) enum PyOrderTypeTimeArg {
    Str(String),
    Int(i32),
}

/// Parse an order lifetime policy from a string name or MT5 `ENUM_ORDER_TYPE_TIME`
/// integer constant.
pub(crate) fn parse_type_time(arg: PyOrderTypeTimeArg) -> PyResult<OrderTypeTime> {
    match arg {
        PyOrderTypeTimeArg::Str(s) => match s.to_ascii_lowercase().as_str() {
            "gtc" => Ok(OrderTypeTime::Gtc),
            "day" => Ok(OrderTypeTime::Day),
            "specified" => Ok(OrderTypeTime::Specified),
            "specified_day" => Ok(OrderTypeTime::SpecifiedDay),
            _ => Err(PyValueError::new_err(format!(
                "unknown order time policy: {s}"
            ))),
        },
        PyOrderTypeTimeArg::Int(v) => match v {
            0 => Ok(OrderTypeTime::Gtc),
            1 => Ok(OrderTypeTime::Day),
            2 => Ok(OrderTypeTime::Specified),
            3 => Ok(OrderTypeTime::SpecifiedDay),
            _ => Err(PyValueError::new_err(format!(
                "unknown order time constant: {v}"
            ))),
        },
    }
}

/// Input argument accepting either a trade-action string (e.g. `"close_by"`) or MT5
/// `ENUM_TRADE_REQUEST_ACTIONS` integer constant (`1`=DEAL, `10`=CLOSE_BY).
#[derive(Clone, Debug, FromPyObject)]
pub(crate) enum PyTradeActionArg {
    Str(String),
    Int(i32),
}

/// Parse a trade request action from a string name or MT5 `ENUM_TRADE_REQUEST_ACTIONS`
/// integer constant.
pub(crate) fn parse_trade_action(arg: PyTradeActionArg) -> PyResult<TradeAction> {
    match arg {
        PyTradeActionArg::Str(s) => match s.to_ascii_lowercase().as_str() {
            "deal" => Ok(TradeAction::Deal),
            "close_by" => Ok(TradeAction::CloseBy),
            _ => Err(PyValueError::new_err(format!("unknown trade action: {s}"))),
        },
        PyTradeActionArg::Int(v) => match v {
            1 => Ok(TradeAction::Deal),
            7 => Ok(TradeAction::CloseBy),
            _ => Err(PyValueError::new_err(format!(
                "unknown trade action constant: {v}"
            ))),
        },
    }
}

fn build_int_enum<'py>(
    py: Python<'py>,
    int_enum_cls: &Bound<'py, PyAny>,
    name: &str,
    variants: &[(&str, i32)],
) -> PyResult<Bound<'py, PyAny>> {
    let pairs = PyList::empty(py);
    for (member_name, value) in variants {
        let pair = PyTuple::new(
            py,
            [
                member_name.into_pyobject(py)?.into_any(),
                value.into_pyobject(py)?.into_any(),
            ],
        )?;
        pairs.append(pair)?;
    }
    let enum_cls = int_enum_cls.call1((name, pairs))?;
    enum_cls.setattr("__module__", "mt5_bridge_py")?;
    Ok(enum_cls)
}

fn register_enum_and_constants<'py>(
    py: Python<'py>,
    root: &Bound<'py, PyModule>,
    submod: &Bound<'py, PyModule>,
    int_enum_cls: &Bound<'py, PyAny>,
    enum_name: &str,
    const_prefix: &str,
    variants: &[(&str, i32)],
) -> PyResult<()> {
    let enum_cls = build_int_enum(py, int_enum_cls, enum_name, variants)?;
    root.add(enum_name, &enum_cls)?;
    submod.add(enum_name, &enum_cls)?;

    for (member_name, _) in variants {
        let member = enum_cls.getattr(*member_name)?;
        let const_name = format!("{const_prefix}{member_name}");
        root.add(const_name.as_str(), &member)?;
        submod.add(const_name.as_str(), &member)?;
    }
    Ok(())
}

/// Register `IntEnum` classes and MT5 constants on the root module and `constants` submodule.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    let int_enum_cls = py.import("enum")?.getattr("IntEnum")?;
    let constants_mod = PyModule::new(py, "constants")?;

    register_enum_and_constants(
        py,
        m,
        &constants_mod,
        &int_enum_cls,
        "Timeframe",
        "TIMEFRAME_",
        TIMEFRAME_VARIANTS,
    )?;
    register_enum_and_constants(
        py,
        m,
        &constants_mod,
        &int_enum_cls,
        "OrderType",
        "ORDER_TYPE_",
        ORDER_TYPE_VARIANTS,
    )?;
    register_enum_and_constants(
        py,
        m,
        &constants_mod,
        &int_enum_cls,
        "FillingMode",
        "FILLING_MODE_",
        FILLING_MODE_VARIANTS,
    )?;
    register_enum_and_constants(
        py,
        m,
        &constants_mod,
        &int_enum_cls,
        "OrderTypeTime",
        "ORDER_TIME_",
        ORDER_TYPE_TIME_VARIANTS,
    )?;
    register_enum_and_constants(
        py,
        m,
        &constants_mod,
        &int_enum_cls,
        "TradeAction",
        "TRADE_ACTION_",
        TRADE_ACTION_VARIANTS,
    )?;
    register_enum_and_constants(
        py,
        m,
        &constants_mod,
        &int_enum_cls,
        "DealEntry",
        "DEAL_ENTRY_",
        DEAL_ENTRY_VARIANTS,
    )?;
    register_enum_and_constants(
        py,
        m,
        &constants_mod,
        &int_enum_cls,
        "CopyTicks",
        "COPY_TICKS_",
        COPY_TICKS_VARIANTS,
    )?;
    register_enum_and_constants(
        py,
        m,
        &constants_mod,
        &int_enum_cls,
        "TickFlag",
        "TICK_FLAG_",
        TICK_FLAG_VARIANTS,
    )?;
    register_enum_and_constants(
        py,
        m,
        &constants_mod,
        &int_enum_cls,
        "TradeRetcode",
        "TRADE_RETCODE_",
        TRADE_RETCODE_VARIANTS,
    )?;

    m.add("EA_DEFAULT_MAGIC", EA_DEFAULT_MAGIC)?;
    constants_mod.add("EA_DEFAULT_MAGIC", EA_DEFAULT_MAGIC)?;

    m.add_submodule(&constants_mod)?;
    Ok(())
}

/// Parse an integer or `CopyTicks` enum into [`CopyTicksFlags`].
pub(crate) fn parse_copy_ticks_flags(flags: u32) -> PyResult<CopyTicksFlags> {
    CopyTicksFlags::from_u32(flags).ok_or_else(|| {
        PyValueError::new_err(format!(
            "invalid copy_ticks flags {flags}; expected COPY_TICKS_INFO (1), COPY_TICKS_TRADE (2), or COPY_TICKS_ALL (3)"
        ))
    })
}
