//! Python bindings for mt5-bridge via PyO3.
//!
//! Exposes the MetaTrader 5 bridge clients (`Client`, `AsyncClient`, and
//! multi-terminal `Mt5Manager`) to Python through PyO3.
//! Communicates directly with the `mt5_bridge.mq5` Expert Advisor running
//! inside MetaTrader 5 over Windows Named Pipes (no `mt5_bridge.dll` required).
//!
//! ```python
//! import mt5_bridge_py
//! client = mt5_bridge_py.Client.connect_with_secret("pipe-secret")
//! account = client.account_info()
//! print(account.balance, account.equity)
//! ```

mod arrow_out;
mod backend;
mod constants;
mod errors;
mod numpy_out;
mod order_manager;
mod runtime;
mod session_gateway;
mod streaming;
#[cfg(feature = "wal")]
mod wal;
use constants::{
    order_type_name, parse_copy_ticks_flags, parse_filling_mode, parse_order_type, parse_timeframe,
    parse_trade_action, parse_type_time, PyFillingModeArg, PyOrderTypeArg, PyOrderTypeTimeArg,
    PyTimeframeArg, PyTradeActionArg,
};
use errors::{stream_err_to_py, to_py_err};
use numpy_out::{
    bar_to_namedtuple, bars_to_numpy_or_columns, rate_to_namedtuple, rates_to_columns,
    rates_to_numpy_or_columns, tick_to_namedtuple, ticks_to_numpy_or_columns,
};

use std::time::Duration;

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use pyo3::types::{PyList, PyType};
use pyo3::Py;

use crate::runtime::SafeRuntime;
use mt5_bridge::analytics::{DailyPnL, Drawdown, PortfolioAnalytics, SymbolExposure, WinRate};
use mt5_bridge::client::{Mt5Client, Mt5Manager, TerminalConfig, TerminalHandle, TerminalStatus};
use mt5_bridge::error::Mt5Error;
use mt5_bridge::types::{
    AccountInfo, Bar, BridgeStats, DealEntry, HistoryResult, HistoryState, KillSwitchState,
    KillSwitchStatus, Level, OrderBookLevel, OrderBookSnapshot, OrderCheckResult, OrderRequest,
    PingResult, Rate, SymbolInfo, TerminalInfo, Tick, TradeResult, TradeSide, VersionInfo,
};
use mt5_bridge::{CalendarEvent, Deal, HistoryOrder, Position, StreamError, WorkingOrder};
use std::os::raw::c_int;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::runtime::Runtime;
use tokio::sync::broadcast;

#[pyclass]
#[derive(Clone)]
pub struct PyAccountInfo {
    #[pyo3(get, set)]
    pub login: i64,
    #[pyo3(get, set)]
    pub trade_mode: i32,
    #[pyo3(get, set)]
    pub leverage: f64,
    #[pyo3(get, set)]
    pub limit_orders: i32,
    #[pyo3(get, set)]
    pub margin_so_mode: i32,
    #[pyo3(get, set)]
    pub trade_allowed: bool,
    #[pyo3(get, set)]
    pub trade_expert: bool,
    #[pyo3(get, set)]
    pub margin_mode: i32,
    #[pyo3(get, set)]
    pub currency_digits: i32,
    #[pyo3(get, set)]
    pub fifo_close: bool,
    #[pyo3(get, set)]
    pub balance: f64,
    #[pyo3(get, set)]
    pub credit: f64,
    #[pyo3(get, set)]
    pub profit: f64,
    #[pyo3(get, set)]
    pub equity: f64,
    #[pyo3(get, set)]
    pub margin: f64,
    #[pyo3(get, set)]
    pub margin_free: f64,
    #[pyo3(get, set)]
    pub margin_level: f64,
    #[pyo3(get, set)]
    pub margin_so_call: f64,
    #[pyo3(get, set)]
    pub margin_so_so: f64,
    #[pyo3(get, set)]
    pub margin_initial: f64,
    #[pyo3(get, set)]
    pub margin_maintenance: f64,
    #[pyo3(get, set)]
    pub assets: f64,
    #[pyo3(get, set)]
    pub liabilities: f64,
    #[pyo3(get, set)]
    pub commission_blocked: f64,
    #[pyo3(get, set)]
    pub name: String,
    #[pyo3(get, set)]
    pub server: String,
    #[pyo3(get, set)]
    pub currency: String,
    #[pyo3(get, set)]
    pub company: String,
}

impl Default for PyAccountInfo {
    fn default() -> Self {
        Self {
            login: 0,
            trade_mode: 0,
            leverage: 0.0,
            limit_orders: 0,
            margin_so_mode: 0,
            trade_allowed: false,
            trade_expert: false,
            margin_mode: 0,
            currency_digits: 0,
            fifo_close: false,
            balance: 0.0,
            credit: 0.0,
            profit: 0.0,
            equity: 0.0,
            margin: 0.0,
            margin_free: 0.0,
            margin_level: 0.0,
            margin_so_call: 0.0,
            margin_so_so: 0.0,
            margin_initial: 0.0,
            margin_maintenance: 0.0,
            assets: 0.0,
            liabilities: 0.0,
            commission_blocked: 0.0,
            name: String::new(),
            server: String::new(),
            currency: String::new(),
            company: String::new(),
        }
    }
}

#[pymethods]
impl PyAccountInfo {
    #[new]
    #[pyo3(signature = (
        balance=0.0,
        equity=0.0,
        margin=0.0,
        margin_free=0.0,
        leverage=0.0,
        currency="",
        *,
        login=0,
        trade_mode=0,
        limit_orders=0,
        margin_so_mode=0,
        trade_allowed=false,
        trade_expert=false,
        margin_mode=0,
        currency_digits=0,
        fifo_close=false,
        credit=0.0,
        profit=0.0,
        margin_level=0.0,
        margin_so_call=0.0,
        margin_so_so=0.0,
        margin_initial=0.0,
        margin_maintenance=0.0,
        assets=0.0,
        liabilities=0.0,
        commission_blocked=0.0,
        name="",
        server="",
        company="",
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        balance: f64,
        equity: f64,
        margin: f64,
        margin_free: f64,
        leverage: f64,
        currency: &str,
        login: i64,
        trade_mode: i32,
        limit_orders: i32,
        margin_so_mode: i32,
        trade_allowed: bool,
        trade_expert: bool,
        margin_mode: i32,
        currency_digits: i32,
        fifo_close: bool,
        credit: f64,
        profit: f64,
        margin_level: f64,
        margin_so_call: f64,
        margin_so_so: f64,
        margin_initial: f64,
        margin_maintenance: f64,
        assets: f64,
        liabilities: f64,
        commission_blocked: f64,
        name: &str,
        server: &str,
        company: &str,
    ) -> Self {
        Self {
            login,
            trade_mode,
            leverage,
            limit_orders,
            margin_so_mode,
            trade_allowed,
            trade_expert,
            margin_mode,
            currency_digits,
            fifo_close,
            balance,
            credit,
            profit,
            equity,
            margin,
            margin_free,
            margin_level,
            margin_so_call,
            margin_so_so,
            margin_initial,
            margin_maintenance,
            assets,
            liabilities,
            commission_blocked,
            name: name.to_string(),
            server: server.to_string(),
            currency: currency.to_string(),
            company: company.to_string(),
        }
    }

    #[getter]
    fn free_margin(&self) -> f64 {
        self.margin_free
    }

    #[setter]
    fn set_free_margin(&mut self, value: f64) {
        self.margin_free = value;
    }

    fn __repr__(&self) -> String {
        format!(
            "AccountInfo(login={}, name={}, server={}, balance={}, equity={}, margin={}, margin_free={}, leverage={}, currency={})",
            self.login,
            self.name,
            self.server,
            self.balance,
            self.equity,
            self.margin,
            self.margin_free,
            self.leverage,
            self.currency
        )
    }
}

impl From<AccountInfo> for PyAccountInfo {
    fn from(a: AccountInfo) -> Self {
        Self {
            login: a.login,
            trade_mode: a.trade_mode,
            leverage: a.leverage,
            limit_orders: a.limit_orders,
            margin_so_mode: a.margin_so_mode,
            trade_allowed: a.trade_allowed,
            trade_expert: a.trade_expert,
            margin_mode: a.margin_mode,
            currency_digits: a.currency_digits,
            fifo_close: a.fifo_close,
            balance: a.balance,
            credit: a.credit,
            profit: a.profit,
            equity: a.equity,
            margin: a.margin,
            margin_free: a.margin_free,
            margin_level: a.margin_level,
            margin_so_call: a.margin_so_call,
            margin_so_so: a.margin_so_so,
            margin_initial: a.margin_initial,
            margin_maintenance: a.margin_maintenance,
            assets: a.assets,
            liabilities: a.liabilities,
            commission_blocked: a.commission_blocked,
            name: a.name,
            server: a.server,
            currency: a.currency,
            company: a.company,
        }
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct PyTerminalInfo {
    #[pyo3(get, set)]
    pub community_account: bool,
    #[pyo3(get, set)]
    pub community_connection: bool,
    #[pyo3(get, set)]
    pub connected: bool,
    #[pyo3(get, set)]
    pub dlls_allowed: bool,
    #[pyo3(get, set)]
    pub trade_allowed: bool,
    #[pyo3(get, set)]
    pub tradeapi_disabled: bool,
    #[pyo3(get, set)]
    pub email_enabled: bool,
    #[pyo3(get, set)]
    pub ftp_enabled: bool,
    #[pyo3(get, set)]
    pub notifications_enabled: bool,
    #[pyo3(get, set)]
    pub mqid: bool,
    #[pyo3(get, set)]
    pub build: i32,
    #[pyo3(get, set)]
    pub maxbars: i32,
    #[pyo3(get, set)]
    pub codepage: i32,
    #[pyo3(get, set)]
    pub ping_last: i64,
    #[pyo3(get, set)]
    pub community_balance: f64,
    #[pyo3(get, set)]
    pub retransmission: f64,
    #[pyo3(get, set)]
    pub company: String,
    #[pyo3(get, set)]
    pub name: String,
    #[pyo3(get, set)]
    pub language: String,
    #[pyo3(get, set)]
    pub path: String,
    #[pyo3(get, set)]
    pub data_path: String,
    #[pyo3(get, set)]
    pub commondata_path: String,
    #[pyo3(get, set)]
    pub server_time_convention: String,
    #[pyo3(get, set)]
    pub server_utc_offset_seconds: i32,
    #[pyo3(get, set)]
    pub convert_to_utc: bool,
}

#[pymethods]
impl PyTerminalInfo {
    #[new]
    #[pyo3(signature = (
        *,
        community_account=false,
        community_connection=false,
        connected=false,
        dlls_allowed=false,
        trade_allowed=false,
        tradeapi_disabled=false,
        email_enabled=false,
        ftp_enabled=false,
        notifications_enabled=false,
        mqid=false,
        build=0,
        maxbars=0,
        codepage=0,
        ping_last=0,
        community_balance=0.0,
        retransmission=0.0,
        company="",
        name="",
        language="",
        path="",
        data_path="",
        commondata_path="",
        server_time_convention="",
        server_utc_offset_seconds=0,
        convert_to_utc=false,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        community_account: bool,
        community_connection: bool,
        connected: bool,
        dlls_allowed: bool,
        trade_allowed: bool,
        tradeapi_disabled: bool,
        email_enabled: bool,
        ftp_enabled: bool,
        notifications_enabled: bool,
        mqid: bool,
        build: i32,
        maxbars: i32,
        codepage: i32,
        ping_last: i64,
        community_balance: f64,
        retransmission: f64,
        company: &str,
        name: &str,
        language: &str,
        path: &str,
        data_path: &str,
        commondata_path: &str,
        server_time_convention: &str,
        server_utc_offset_seconds: i32,
        convert_to_utc: bool,
    ) -> Self {
        Self {
            community_account,
            community_connection,
            connected,
            dlls_allowed,
            trade_allowed,
            tradeapi_disabled,
            email_enabled,
            ftp_enabled,
            notifications_enabled,
            mqid,
            build,
            maxbars,
            codepage,
            ping_last,
            community_balance,
            retransmission,
            company: company.to_string(),
            name: name.to_string(),
            language: language.to_string(),
            path: path.to_string(),
            data_path: data_path.to_string(),
            commondata_path: commondata_path.to_string(),
            server_time_convention: server_time_convention.to_string(),
            server_utc_offset_seconds,
            convert_to_utc,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "TerminalInfo(build={}, connected={}, trade_allowed={}, company={}, name={})",
            self.build, self.connected, self.trade_allowed, self.company, self.name
        )
    }
}

impl From<TerminalInfo> for PyTerminalInfo {
    fn from(t: TerminalInfo) -> Self {
        Self {
            community_account: t.community_account,
            community_connection: t.community_connection,
            connected: t.connected,
            dlls_allowed: t.dlls_allowed,
            trade_allowed: t.trade_allowed,
            tradeapi_disabled: t.tradeapi_disabled,
            email_enabled: t.email_enabled,
            ftp_enabled: t.ftp_enabled,
            notifications_enabled: t.notifications_enabled,
            mqid: t.mqid,
            build: t.build,
            maxbars: t.maxbars,
            codepage: t.codepage,
            ping_last: t.ping_last,
            community_balance: t.community_balance,
            retransmission: t.retransmission,
            company: t.company,
            name: t.name,
            language: t.language,
            path: t.path,
            data_path: t.data_path,
            commondata_path: t.commondata_path,
            server_time_convention: t.server_time_convention,
            server_utc_offset_seconds: t.server_utc_offset_seconds,
            convert_to_utc: t.convert_to_utc,
        }
    }
}

#[pyclass]
#[derive(Clone, PartialEq, Eq)]
pub struct PyVersionInfo {
    #[pyo3(get, set)]
    pub build: i32,
    #[pyo3(get, set)]
    pub mql_build: i32,
    #[pyo3(get, set)]
    pub release_date: String,
}

#[pymethods]
impl PyVersionInfo {
    #[new]
    #[pyo3(signature = (*, build=0, mql_build=0, release_date=""))]
    fn new(build: i32, mql_build: i32, release_date: &str) -> Self {
        Self {
            build,
            mql_build,
            release_date: release_date.to_string(),
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "VersionInfo(build={}, mql_build={}, release_date={})",
            self.build, self.mql_build, self.release_date
        )
    }
}

impl From<VersionInfo> for PyVersionInfo {
    fn from(v: VersionInfo) -> Self {
        Self {
            build: v.build,
            mql_build: v.mql_build,
            release_date: v.release_date,
        }
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct PySymbolInfo {
    #[pyo3(get, set)]
    pub custom: bool,
    #[pyo3(get, set)]
    pub chart_mode: i32,
    #[pyo3(get, set)]
    pub select: bool,
    #[pyo3(get, set)]
    pub visible: bool,
    #[pyo3(get, set)]
    pub session_deals: i64,
    #[pyo3(get, set)]
    pub session_buy_orders: i64,
    #[pyo3(get, set)]
    pub session_sell_orders: i64,
    #[pyo3(get, set)]
    pub volume: i64,
    #[pyo3(get, set)]
    pub volumehigh: i64,
    #[pyo3(get, set)]
    pub volumelow: i64,
    #[pyo3(get, set)]
    pub time: i64,
    #[pyo3(get, set)]
    pub digits: i32,
    #[pyo3(get, set)]
    pub spread: i32,
    #[pyo3(get, set)]
    pub spread_float: bool,
    #[pyo3(get, set)]
    pub ticks_bookdepth: i32,
    #[pyo3(get, set)]
    pub trade_calc_mode: i32,
    #[pyo3(get, set)]
    pub trade_mode: i32,
    #[pyo3(get, set)]
    pub start_time: i64,
    #[pyo3(get, set)]
    pub expiration_time: i64,
    #[pyo3(get, set)]
    pub trade_stops_level: i32,
    #[pyo3(get, set)]
    pub trade_freeze_level: i32,
    #[pyo3(get, set)]
    pub trade_exemode: i32,
    #[pyo3(get, set)]
    pub swap_mode: i32,
    #[pyo3(get, set)]
    pub swap_rollover3days: i32,
    #[pyo3(get, set)]
    pub margin_hedged_use_leg: bool,
    #[pyo3(get, set)]
    pub expiration_mode: i32,
    #[pyo3(get, set)]
    pub filling_mode: i32,
    #[pyo3(get, set)]
    pub order_mode: i32,
    #[pyo3(get, set)]
    pub order_gtc_mode: i32,
    #[pyo3(get, set)]
    pub option_mode: i32,
    #[pyo3(get, set)]
    pub option_right: i32,
    #[pyo3(get, set)]
    pub bid: f64,
    #[pyo3(get, set)]
    pub bidhigh: f64,
    #[pyo3(get, set)]
    pub bidlow: f64,
    #[pyo3(get, set)]
    pub ask: f64,
    #[pyo3(get, set)]
    pub askhigh: f64,
    #[pyo3(get, set)]
    pub asklow: f64,
    #[pyo3(get, set)]
    pub last: f64,
    #[pyo3(get, set)]
    pub lasthigh: f64,
    #[pyo3(get, set)]
    pub lastlow: f64,
    #[pyo3(get, set)]
    pub volume_real: f64,
    #[pyo3(get, set)]
    pub volumehigh_real: f64,
    #[pyo3(get, set)]
    pub volumelow_real: f64,
    #[pyo3(get, set)]
    pub option_strike: f64,
    #[pyo3(get, set)]
    pub point: f64,
    #[pyo3(get, set)]
    pub trade_tick_value: f64,
    #[pyo3(get, set)]
    pub trade_tick_value_profit: f64,
    #[pyo3(get, set)]
    pub trade_tick_value_loss: f64,
    #[pyo3(get, set)]
    pub trade_tick_size: f64,
    #[pyo3(get, set)]
    pub trade_contract_size: f64,
    #[pyo3(get, set)]
    pub trade_accrued_interest: f64,
    #[pyo3(get, set)]
    pub trade_face_value: f64,
    #[pyo3(get, set)]
    pub trade_liquidity_rate: f64,
    #[pyo3(get, set)]
    pub volume_min: f64,
    #[pyo3(get, set)]
    pub volume_max: f64,
    #[pyo3(get, set)]
    pub volume_step: f64,
    #[pyo3(get, set)]
    pub volume_limit: f64,
    #[pyo3(get, set)]
    pub swap_long: f64,
    #[pyo3(get, set)]
    pub swap_short: f64,
    #[pyo3(get, set)]
    pub margin_initial: f64,
    #[pyo3(get, set)]
    pub margin_maintenance: f64,
    #[pyo3(get, set)]
    pub session_volume: f64,
    #[pyo3(get, set)]
    pub session_turnover: f64,
    #[pyo3(get, set)]
    pub session_interest: f64,
    #[pyo3(get, set)]
    pub session_buy_orders_volume: f64,
    #[pyo3(get, set)]
    pub session_sell_orders_volume: f64,
    #[pyo3(get, set)]
    pub session_open: f64,
    #[pyo3(get, set)]
    pub session_close: f64,
    #[pyo3(get, set)]
    pub session_aw: f64,
    #[pyo3(get, set)]
    pub session_price_settlement: f64,
    #[pyo3(get, set)]
    pub session_price_limit_min: f64,
    #[pyo3(get, set)]
    pub session_price_limit_max: f64,
    #[pyo3(get, set)]
    pub margin_hedged: f64,
    #[pyo3(get, set)]
    pub price_change: f64,
    #[pyo3(get, set)]
    pub price_volatility: f64,
    #[pyo3(get, set)]
    pub price_theoretical: f64,
    #[pyo3(get, set)]
    pub price_greeks_delta: f64,
    #[pyo3(get, set)]
    pub price_greeks_theta: f64,
    #[pyo3(get, set)]
    pub price_greeks_gamma: f64,
    #[pyo3(get, set)]
    pub price_greeks_vega: f64,
    #[pyo3(get, set)]
    pub price_greeks_rho: f64,
    #[pyo3(get, set)]
    pub price_greeks_omega: f64,
    #[pyo3(get, set)]
    pub price_sensitivity: f64,
    #[pyo3(get, set)]
    pub basis: f64,
    #[pyo3(get, set)]
    pub category: String,
    #[pyo3(get, set)]
    pub currency_base: String,
    #[pyo3(get, set)]
    pub currency_profit: String,
    #[pyo3(get, set)]
    pub currency_margin: String,
    #[pyo3(get, set)]
    pub bank: String,
    #[pyo3(get, set)]
    pub description: String,
    #[pyo3(get, set)]
    pub exchange: String,
    #[pyo3(get, set)]
    pub formula: String,
    #[pyo3(get, set)]
    pub isin: String,
    #[pyo3(get, set)]
    pub name: String,
    #[pyo3(get, set)]
    pub page: String,
    #[pyo3(get, set)]
    pub path: String,
}

#[pymethods]
impl PySymbolInfo {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    #[getter]
    fn symbol(&self) -> String {
        self.name.clone()
    }

    #[setter]
    fn set_symbol(&mut self, value: String) {
        self.name = value;
    }

    #[getter]
    fn tick_value(&self) -> f64 {
        self.trade_tick_value
    }

    #[setter]
    fn set_tick_value(&mut self, value: f64) {
        self.trade_tick_value = value;
    }

    #[getter]
    fn tick_size(&self) -> f64 {
        self.trade_tick_size
    }

    #[setter]
    fn set_tick_size(&mut self, value: f64) {
        self.trade_tick_size = value;
    }

    #[getter]
    fn lot_step(&self) -> f64 {
        self.volume_step
    }

    #[setter]
    fn set_lot_step(&mut self, value: f64) {
        self.volume_step = value;
    }

    #[getter]
    fn min_lot(&self) -> f64 {
        self.volume_min
    }

    #[setter]
    fn set_min_lot(&mut self, value: f64) {
        self.volume_min = value;
    }

    #[getter]
    fn max_lot(&self) -> f64 {
        self.volume_max
    }

    #[setter]
    fn set_max_lot(&mut self, value: f64) {
        self.volume_max = value;
    }

    /// Rounds `lot` to the nearest valid lot step clamped to `[volume_min, volume_max]`, or `0.0` if below `volume_min`.
    fn round_lot(&self, lot: f64) -> f64 {
        self.to_rust().round_lot(lot)
    }

    /// Floors `lot` down to the nearest valid lot step without exceeding it, or `0.0` if below `volume_min`.
    fn floor_lot(&self, lot: f64) -> f64 {
        self.to_rust().floor_lot(lot)
    }

    /// Ceils `lot` up to the nearest valid lot step clamped to `[volume_min, volume_max]`.
    fn ceil_lot(&self, lot: f64) -> f64 {
        self.to_rust().ceil_lot(lot)
    }

    /// Returns `True` if `lot` satisfies `volume_min`, `volume_max`, and `volume_step` constraints.
    fn is_valid_lot(&self, lot: f64) -> bool {
        self.to_rust().is_valid_lot(lot)
    }

    /// Number of decimal digits for trade volumes on this symbol based on `volume_step`.
    fn lot_digits(&self) -> u32 {
        self.to_rust().lot_digits()
    }

    /// Monetary value of a 1-point price move for `volume` lots.
    fn point_value(&self, volume: f64) -> f64 {
        self.to_rust().point_value(volume)
    }

    /// Calculate the lot size for a given risk percentage and stop distance.
    ///
    /// `risk_percent` is the percentage of `balance` to risk (e.g. `1.0` = 1%).
    /// `stop_distance` is the price distance from entry to stop loss (price units).
    /// `balance` is the account balance in the account currency.
    ///
    /// Returns the lot size rounded down to the nearest valid lot step
    /// (never exceeding the intended risk) and clamped to `[min_lot, max_lot]`.
    fn calculate_lot_size(&self, risk_percent: f64, stop_distance: f64, balance: f64) -> f64 {
        self.to_rust()
            .calculate_lot_size(risk_percent, stop_distance, balance)
    }

    /// Normalizes `price` according to `trade_tick_size` and `digits`.
    fn round_price(&self, price: f64) -> f64 {
        self.to_rust().round_price(price)
    }

    /// Price-move to account-currency multiplier per unit volume (`trade_tick_value / trade_tick_size`).
    fn price_multiplier(&self) -> f64 {
        self.to_rust().price_multiplier()
    }

    fn __repr__(&self) -> String {
        format!(
            "SymbolInfo(name={}, bid={}, ask={}, digits={})",
            self.name, self.bid, self.ask, self.digits
        )
    }
}

impl PySymbolInfo {
    fn to_rust(&self) -> SymbolInfo {
        SymbolInfo {
            custom: self.custom,
            chart_mode: self.chart_mode,
            select: self.select,
            visible: self.visible,
            session_deals: self.session_deals,
            session_buy_orders: self.session_buy_orders,
            session_sell_orders: self.session_sell_orders,
            volume: self.volume,
            volumehigh: self.volumehigh,
            volumelow: self.volumelow,
            time: self.time,
            digits: self.digits,
            spread: self.spread,
            spread_float: self.spread_float,
            ticks_bookdepth: self.ticks_bookdepth,
            trade_calc_mode: self.trade_calc_mode,
            trade_mode: self.trade_mode,
            start_time: self.start_time,
            expiration_time: self.expiration_time,
            trade_stops_level: self.trade_stops_level,
            trade_freeze_level: self.trade_freeze_level,
            trade_exemode: self.trade_exemode,
            swap_mode: self.swap_mode,
            swap_rollover3days: self.swap_rollover3days,
            margin_hedged_use_leg: self.margin_hedged_use_leg,
            expiration_mode: self.expiration_mode,
            filling_mode: self.filling_mode,
            order_mode: self.order_mode,
            order_gtc_mode: self.order_gtc_mode,
            option_mode: self.option_mode,
            option_right: self.option_right,
            bid: self.bid,
            bidhigh: self.bidhigh,
            bidlow: self.bidlow,
            ask: self.ask,
            askhigh: self.askhigh,
            asklow: self.asklow,
            last: self.last,
            lasthigh: self.lasthigh,
            lastlow: self.lastlow,
            volume_real: self.volume_real,
            volumehigh_real: self.volumehigh_real,
            volumelow_real: self.volumelow_real,
            option_strike: self.option_strike,
            point: self.point,
            trade_tick_value: self.trade_tick_value,
            trade_tick_value_profit: self.trade_tick_value_profit,
            trade_tick_value_loss: self.trade_tick_value_loss,
            trade_tick_size: self.trade_tick_size,
            trade_contract_size: self.trade_contract_size,
            trade_accrued_interest: self.trade_accrued_interest,
            trade_face_value: self.trade_face_value,
            trade_liquidity_rate: self.trade_liquidity_rate,
            volume_min: self.volume_min,
            volume_max: self.volume_max,
            volume_step: self.volume_step,
            volume_limit: self.volume_limit,
            swap_long: self.swap_long,
            swap_short: self.swap_short,
            margin_initial: self.margin_initial,
            margin_maintenance: self.margin_maintenance,
            session_volume: self.session_volume,
            session_turnover: self.session_turnover,
            session_interest: self.session_interest,
            session_buy_orders_volume: self.session_buy_orders_volume,
            session_sell_orders_volume: self.session_sell_orders_volume,
            session_open: self.session_open,
            session_close: self.session_close,
            session_aw: self.session_aw,
            session_price_settlement: self.session_price_settlement,
            session_price_limit_min: self.session_price_limit_min,
            session_price_limit_max: self.session_price_limit_max,
            margin_hedged: self.margin_hedged,
            price_change: self.price_change,
            price_volatility: self.price_volatility,
            price_theoretical: self.price_theoretical,
            price_greeks_delta: self.price_greeks_delta,
            price_greeks_theta: self.price_greeks_theta,
            price_greeks_gamma: self.price_greeks_gamma,
            price_greeks_vega: self.price_greeks_vega,
            price_greeks_rho: self.price_greeks_rho,
            price_greeks_omega: self.price_greeks_omega,
            price_sensitivity: self.price_sensitivity,
            basis: self.basis,
            category: self.category.clone(),
            currency_base: self.currency_base.clone(),
            currency_profit: self.currency_profit.clone(),
            currency_margin: self.currency_margin.clone(),
            bank: self.bank.clone(),
            description: self.description.clone(),
            exchange: self.exchange.clone(),
            formula: self.formula.clone(),
            isin: self.isin.clone(),
            name: self.name.clone(),
            page: self.page.clone(),
            path: self.path.clone(),
        }
    }
}

impl From<SymbolInfo> for PySymbolInfo {
    fn from(s: SymbolInfo) -> Self {
        Self {
            custom: s.custom,
            chart_mode: s.chart_mode,
            select: s.select,
            visible: s.visible,
            session_deals: s.session_deals,
            session_buy_orders: s.session_buy_orders,
            session_sell_orders: s.session_sell_orders,
            volume: s.volume,
            volumehigh: s.volumehigh,
            volumelow: s.volumelow,
            time: s.time,
            digits: s.digits,
            spread: s.spread,
            spread_float: s.spread_float,
            ticks_bookdepth: s.ticks_bookdepth,
            trade_calc_mode: s.trade_calc_mode,
            trade_mode: s.trade_mode,
            start_time: s.start_time,
            expiration_time: s.expiration_time,
            trade_stops_level: s.trade_stops_level,
            trade_freeze_level: s.trade_freeze_level,
            trade_exemode: s.trade_exemode,
            swap_mode: s.swap_mode,
            swap_rollover3days: s.swap_rollover3days,
            margin_hedged_use_leg: s.margin_hedged_use_leg,
            expiration_mode: s.expiration_mode,
            filling_mode: s.filling_mode,
            order_mode: s.order_mode,
            order_gtc_mode: s.order_gtc_mode,
            option_mode: s.option_mode,
            option_right: s.option_right,
            bid: s.bid,
            bidhigh: s.bidhigh,
            bidlow: s.bidlow,
            ask: s.ask,
            askhigh: s.askhigh,
            asklow: s.asklow,
            last: s.last,
            lasthigh: s.lasthigh,
            lastlow: s.lastlow,
            volume_real: s.volume_real,
            volumehigh_real: s.volumehigh_real,
            volumelow_real: s.volumelow_real,
            option_strike: s.option_strike,
            point: s.point,
            trade_tick_value: s.trade_tick_value,
            trade_tick_value_profit: s.trade_tick_value_profit,
            trade_tick_value_loss: s.trade_tick_value_loss,
            trade_tick_size: s.trade_tick_size,
            trade_contract_size: s.trade_contract_size,
            trade_accrued_interest: s.trade_accrued_interest,
            trade_face_value: s.trade_face_value,
            trade_liquidity_rate: s.trade_liquidity_rate,
            volume_min: s.volume_min,
            volume_max: s.volume_max,
            volume_step: s.volume_step,
            volume_limit: s.volume_limit,
            swap_long: s.swap_long,
            swap_short: s.swap_short,
            margin_initial: s.margin_initial,
            margin_maintenance: s.margin_maintenance,
            session_volume: s.session_volume,
            session_turnover: s.session_turnover,
            session_interest: s.session_interest,
            session_buy_orders_volume: s.session_buy_orders_volume,
            session_sell_orders_volume: s.session_sell_orders_volume,
            session_open: s.session_open,
            session_close: s.session_close,
            session_aw: s.session_aw,
            session_price_settlement: s.session_price_settlement,
            session_price_limit_min: s.session_price_limit_min,
            session_price_limit_max: s.session_price_limit_max,
            margin_hedged: s.margin_hedged,
            price_change: s.price_change,
            price_volatility: s.price_volatility,
            price_theoretical: s.price_theoretical,
            price_greeks_delta: s.price_greeks_delta,
            price_greeks_theta: s.price_greeks_theta,
            price_greeks_gamma: s.price_greeks_gamma,
            price_greeks_vega: s.price_greeks_vega,
            price_greeks_rho: s.price_greeks_rho,
            price_greeks_omega: s.price_greeks_omega,
            price_sensitivity: s.price_sensitivity,
            basis: s.basis,
            category: s.category,
            currency_base: s.currency_base,
            currency_profit: s.currency_profit,
            currency_margin: s.currency_margin,
            bank: s.bank,
            description: s.description,
            exchange: s.exchange,
            formula: s.formula,
            isin: s.isin,
            name: s.name,
            page: s.page,
            path: s.path,
        }
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct PyTick {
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
    pub volume_real: f64,
    #[pyo3(get, set)]
    pub event_seq: u64,
}

#[pymethods]
impl PyTick {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn spread(&self) -> f64 {
        self.ask - self.bid
    }

    fn mid(&self) -> f64 {
        (self.ask + self.bid) / 2.0
    }

    fn as_namedtuple(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        tick_to_namedtuple(py, self)
    }

    fn __repr__(&self) -> String {
        format!(
            "Tick(symbol={}, bid={}, ask={}, time_msc={})",
            self.symbol, self.bid, self.ask, self.time_msc
        )
    }
}

impl From<Tick> for PyTick {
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
            volume_real: t.volume_real,
            event_seq: t.event_seq,
        }
    }
}

#[pyclass]
#[derive(Clone)]
pub struct PyBar {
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
}

#[pymethods]
impl PyBar {
    #[new]
    fn new(time: i64, open: f64, high: f64, low: f64, close: f64, volume: f64) -> Self {
        Self {
            time,
            open,
            high,
            low,
            close,
            volume,
        }
    }

    fn mid(&self) -> f64 {
        (self.high + self.low) / 2.0
    }

    fn typical_price(&self) -> f64 {
        (self.high + self.low + self.close) / 3.0
    }

    fn range(&self) -> f64 {
        self.high - self.low
    }

    fn is_bullish(&self) -> bool {
        self.close > self.open
    }

    fn as_namedtuple(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        bar_to_namedtuple(py, self)
    }

    fn __repr__(&self) -> String {
        format!(
            "Bar(time={}, open={}, high={}, low={}, close={}, volume={})",
            self.time, self.open, self.high, self.low, self.close, self.volume
        )
    }
}

impl From<Bar> for PyBar {
    fn from(b: Bar) -> Self {
        Self {
            time: b.time,
            open: b.open,
            high: b.high,
            low: b.low,
            close: b.close,
            volume: b.volume,
        }
    }
}

/// Raw rate bar returned by `copy_rates*`, including `spread` and `real_volume`.
#[pyclass(name = "Rate")]
#[derive(Clone, Copy)]
pub struct PyRate {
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
    pub volume: i64,
    #[pyo3(get, set)]
    pub spread: i32,
    #[pyo3(get, set)]
    pub real_volume: i64,
}

#[pymethods]
impl PyRate {
    #[new]
    #[pyo3(signature = (time, open, high, low, close, volume, spread=0, real_volume=0))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        time: i64,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
        volume: i64,
        spread: i32,
        real_volume: i64,
    ) -> Self {
        Self {
            time,
            open,
            high,
            low,
            close,
            volume,
            spread,
            real_volume,
        }
    }

    /// Alias for `volume` matching the MetaTrader5 `tick_volume` field name.
    #[getter]
    fn tick_volume(&self) -> i64 {
        self.volume
    }

    fn mid(&self) -> f64 {
        (self.high + self.low) / 2.0
    }

    fn typical_price(&self) -> f64 {
        (self.high + self.low + self.close) / 3.0
    }

    fn range(&self) -> f64 {
        self.high - self.low
    }

    fn is_bullish(&self) -> bool {
        self.close > self.open
    }

    fn as_namedtuple(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        rate_to_namedtuple(py, self)
    }

    fn __repr__(&self) -> String {
        format!(
            "Rate(time={}, open={}, high={}, low={}, close={}, volume={}, spread={}, real_volume={})",
            self.time,
            self.open,
            self.high,
            self.low,
            self.close,
            self.volume,
            self.spread,
            self.real_volume
        )
    }
}

impl From<Rate> for PyRate {
    fn from(r: Rate) -> Self {
        Self {
            time: r.time,
            open: r.open,
            high: r.high,
            low: r.low,
            close: r.close,
            volume: r.volume,
            spread: r.spread,
            real_volume: r.real_volume,
        }
    }
}

/// Cooperative cancellation token for `copy_rates_chunked_cancellable`.
#[pyclass(name = "CancelToken", from_py_object)]
#[derive(Clone, Default)]
pub struct PyCancelToken {
    flag: Arc<AtomicBool>,
}

#[pymethods]
impl PyCancelToken {
    #[new]
    fn new() -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(false)),
        }
    }

    fn cancel(&self) {
        self.flag.store(true, Ordering::Release);
    }

    fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }

    fn reset(&self) {
        self.flag.store(false, Ordering::Release);
    }

    fn __repr__(&self) -> String {
        format!("CancelToken(cancelled={})", self.is_cancelled())
    }
}

/// Detailed historical rate download result with lifecycle `state` and `missing_ranges`.
#[pyclass(name = "HistoryResult")]
#[derive(Clone)]
pub struct PyHistoryResult {
    #[pyo3(get)]
    pub rates: Vec<PyRate>,
    #[pyo3(get)]
    pub state: String,
    #[pyo3(get)]
    pub missing_ranges: Vec<(i64, i64)>,
}

#[pymethods]
impl PyHistoryResult {
    fn is_complete(&self) -> bool {
        self.state == "complete"
    }

    fn is_cancelled(&self) -> bool {
        self.state == "cancelled"
    }

    fn is_terminal(&self) -> bool {
        self.state == "complete" || self.state == "cancelled"
    }

    /// Convert rates to a NumPy structured array, or typed column arrays if NumPy is unavailable.
    fn to_numpy(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        rates_to_numpy_or_columns(py, &self.rates)
    }

    /// Convert rates to a dict of typed arrays.
    fn to_columns(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        rates_to_columns(py, &self.rates)
    }

    /// Convert rates to a PyArrow `Table`. Requires `pyarrow` to be installed.
    fn to_arrow(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        arrow_out::rates_to_arrow_table(py, &self.rates)
    }

    /// Convert rates to a pandas `DataFrame`. Requires `pyarrow` and `pandas`.
    fn to_pandas(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let table = self.to_arrow(py)?;
        table.call_method0(py, "to_pandas")
    }

    fn __len__(&self) -> usize {
        self.rates.len()
    }

    fn __repr__(&self) -> String {
        format!(
            "HistoryResult(rates={}, state='{}', missing_ranges={})",
            self.rates.len(),
            self.state,
            self.missing_ranges.len()
        )
    }
}

impl From<HistoryResult> for PyHistoryResult {
    fn from(res: HistoryResult) -> Self {
        let state = match res.state {
            HistoryState::Pending => "pending",
            HistoryState::Partial => "partial",
            HistoryState::Complete => "complete",
            HistoryState::Cancelled => "cancelled",
        }
        .to_string();
        Self {
            rates: res.rates.into_iter().map(PyRate::from).collect(),
            state,
            missing_ranges: res.missing_ranges,
        }
    }
}

#[pyclass]
#[derive(Clone, Copy)]
pub struct PyPingResult {
    #[pyo3(get, set)]
    pub server_time_secs: i64,
    #[pyo3(get, set)]
    pub protocol: u32,
    #[pyo3(get, set)]
    pub monotonic_microseconds: u64,
    #[pyo3(get, set)]
    pub rtt_us: u64,
}

#[pymethods]
impl PyPingResult {
    #[new]
    fn new(server_time_secs: i64, protocol: u32, monotonic_microseconds: u64, rtt_us: u64) -> Self {
        Self {
            server_time_secs,
            protocol,
            monotonic_microseconds,
            rtt_us,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "PingResult(server_time_secs={}, protocol={}, rtt_us={})",
            self.server_time_secs, self.protocol, self.rtt_us
        )
    }
}

impl From<PingResult> for PyPingResult {
    fn from(p: PingResult) -> Self {
        Self {
            server_time_secs: p.server_time_secs,
            protocol: p.protocol,
            monotonic_microseconds: p.monotonic_microseconds,
            rtt_us: p.rtt_us,
        }
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct PyBridgeStats {
    #[pyo3(get, set)]
    pub uptime_secs: u64,
    #[pyo3(get, set)]
    pub requests_total: u64,
    #[pyo3(get, set)]
    pub tick_drops: u64,
    #[pyo3(get, set)]
    pub trade_drops: u64,
    #[pyo3(get, set)]
    pub book_drops: u64,
    #[pyo3(get, set)]
    pub bar_drops: u64,
    #[pyo3(get, set)]
    pub tick_queue_depth: u32,
    #[pyo3(get, set)]
    pub trade_queue_depth: u32,
    #[pyo3(get, set)]
    pub last_error: i32,
    #[pyo3(get, set)]
    pub protocol: u32,
    #[pyo3(get, set)]
    pub latency_p50_us: u64,
    #[pyo3(get, set)]
    pub latency_p95_us: u64,
    #[pyo3(get, set)]
    pub latency_p99_us: u64,
}

#[pymethods]
impl PyBridgeStats {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __repr__(&self) -> String {
        format!(
            "BridgeStats(uptime_secs={}, requests_total={}, protocol={})",
            self.uptime_secs, self.requests_total, self.protocol
        )
    }
}

impl From<BridgeStats> for PyBridgeStats {
    fn from(s: BridgeStats) -> Self {
        Self {
            uptime_secs: s.uptime_secs,
            requests_total: s.requests_total,
            tick_drops: s.tick_drops,
            trade_drops: s.trade_drops,
            book_drops: s.book_drops,
            bar_drops: s.bar_drops,
            tick_queue_depth: s.tick_queue_depth,
            trade_queue_depth: s.trade_queue_depth,
            last_error: s.last_error,
            protocol: s.protocol,
            latency_p50_us: s.latency_p50_us,
            latency_p95_us: s.latency_p95_us,
            latency_p99_us: s.latency_p99_us,
        }
    }
}

#[pyclass]
#[derive(Clone)]
pub struct PyTradeResult {
    #[pyo3(get, set)]
    pub retcode: u32,
    #[pyo3(get, set)]
    pub deal: u64,
    #[pyo3(get, set)]
    pub order: u64,
    #[pyo3(get, set)]
    pub position: u64,
    #[pyo3(get, set)]
    pub volume: f64,
    #[pyo3(get, set)]
    pub price: f64,
    #[pyo3(get, set)]
    pub bid: f64,
    #[pyo3(get, set)]
    pub ask: f64,
    #[pyo3(get, set)]
    pub comment: String,
    #[pyo3(get, set)]
    pub request_id: u64,
    #[pyo3(get, set)]
    pub retcode_external: u32,
}

#[pymethods]
impl PyTradeResult {
    #[allow(clippy::too_many_arguments)]
    #[new]
    fn new(
        retcode: u32,
        deal: u64,
        order: u64,
        position: u64,
        volume: f64,
        price: f64,
        bid: f64,
        ask: f64,
        comment: String,
        request_id: u64,
        retcode_external: u32,
    ) -> Self {
        Self {
            retcode,
            deal,
            order,
            position,
            volume,
            price,
            bid,
            ask,
            comment,
            request_id,
            retcode_external,
        }
    }

    fn is_success(&self) -> bool {
        TradeResult {
            retcode: self.retcode,
            deal: self.deal,
            order: self.order,
            position: self.position,
            volume: self.volume,
            price: self.price,
            bid: self.bid,
            ask: self.ask,
            comment: self.comment.clone(),
            request_id: self.request_id,
            retcode_external: self.retcode_external,
        }
        .is_success()
    }

    fn is_filled(&self) -> bool {
        TradeResult {
            retcode: self.retcode,
            deal: self.deal,
            order: self.order,
            position: self.position,
            volume: self.volume,
            price: self.price,
            bid: self.bid,
            ask: self.ask,
            comment: self.comment.clone(),
            request_id: self.request_id,
            retcode_external: self.retcode_external,
        }
        .is_filled()
    }

    fn is_placed(&self) -> bool {
        TradeResult {
            retcode: self.retcode,
            deal: self.deal,
            order: self.order,
            position: self.position,
            volume: self.volume,
            price: self.price,
            bid: self.bid,
            ask: self.ask,
            comment: self.comment.clone(),
            request_id: self.request_id,
            retcode_external: self.retcode_external,
        }
        .is_placed()
    }

    fn description(&self) -> String {
        TradeResult {
            retcode: self.retcode,
            deal: self.deal,
            order: self.order,
            position: self.position,
            volume: self.volume,
            price: self.price,
            bid: self.bid,
            ask: self.ask,
            comment: self.comment.clone(),
            request_id: self.request_id,
            retcode_external: self.retcode_external,
        }
        .description()
        .to_string()
    }

    fn __repr__(&self) -> String {
        format!(
            "TradeResult(retcode={}, deal={}, order={}, position={}, volume={}, price={}, bid={}, ask={}, comment={:?}, request_id={}, retcode_external={})",
            self.retcode, self.deal, self.order, self.position, self.volume, self.price, self.bid, self.ask, self.comment, self.request_id, self.retcode_external
        )
    }
}

impl From<TradeResult> for PyTradeResult {
    fn from(t: TradeResult) -> Self {
        Self {
            retcode: t.retcode,
            deal: t.deal,
            order: t.order,
            position: t.position,
            volume: t.volume,
            price: t.price,
            bid: t.bid,
            ask: t.ask,
            comment: t.comment,
            request_id: t.request_id,
            retcode_external: t.retcode_external,
        }
    }
}

/// Python-visible result of a dry-run pre-trade check (`order_check`).
#[pyclass]
#[derive(Clone)]
pub struct PyOrderCheckResult {
    #[pyo3(get, set)]
    pub retcode: u32,
    #[pyo3(get, set)]
    pub balance: f64,
    #[pyo3(get, set)]
    pub equity: f64,
    #[pyo3(get, set)]
    pub profit: f64,
    #[pyo3(get, set)]
    pub margin: f64,
    #[pyo3(get, set)]
    pub margin_free: f64,
    #[pyo3(get, set)]
    pub margin_level: f64,
    #[pyo3(get, set)]
    pub comment: String,
}

#[pymethods]
impl PyOrderCheckResult {
    #[allow(clippy::too_many_arguments)]
    #[new]
    fn new(
        retcode: u32,
        balance: f64,
        equity: f64,
        profit: f64,
        margin: f64,
        margin_free: f64,
        margin_level: f64,
        comment: String,
    ) -> Self {
        Self {
            retcode,
            balance,
            equity,
            profit,
            margin,
            margin_free,
            margin_level,
            comment,
        }
    }

    /// True when the terminal reports no error (0) or a success retcode.
    fn is_ok(&self) -> bool {
        self.retcode == 0 || self.retcode == 10008 || self.retcode == 10009
    }

    fn __repr__(&self) -> String {
        format!(
            "OrderCheckResult(retcode={}, balance={}, equity={}, profit={}, margin={}, margin_free={}, margin_level={}, comment={:?})",
            self.retcode, self.balance, self.equity, self.profit, self.margin, self.margin_free, self.margin_level, self.comment
        )
    }
}

impl From<OrderCheckResult> for PyOrderCheckResult {
    fn from(r: OrderCheckResult) -> Self {
        Self {
            retcode: r.retcode,
            balance: r.balance,
            equity: r.equity,
            profit: r.profit,
            margin: r.margin,
            margin_free: r.margin_free,
            margin_level: r.margin_level,
            comment: r.comment,
        }
    }
}

/// Python-visible result of a kill switch status query (`kill_switch_status`).
#[pyclass(name = "KillSwitchStatus")]
#[derive(Clone)]
pub struct PyKillSwitchStatus {
    #[pyo3(get)]
    pub state: PyKillSwitchState,
    #[pyo3(get, set)]
    pub orders_blocked: u64,
    #[pyo3(get, set)]
    pub reason: String,
}

#[pymethods]
impl PyKillSwitchStatus {
    #[new]
    fn new(
        state: Py<PyKillSwitchState>,
        py: Python<'_>,
        orders_blocked: u64,
        reason: String,
    ) -> Self {
        let state_ref = state.borrow(py);
        Self {
            state: *state_ref,
            orders_blocked,
            reason,
        }
    }

    /// True when the kill switch is actively blocking orders (Enabled or Tripped).
    fn is_blocking(&self) -> bool {
        self.state.is_blocking()
    }

    fn __repr__(&self) -> String {
        format!(
            "KillSwitchStatus(state={:?}, orders_blocked={}, reason={:?})",
            self.state, self.orders_blocked, self.reason
        )
    }
}

impl From<KillSwitchStatus> for PyKillSwitchStatus {
    fn from(s: KillSwitchStatus) -> Self {
        Self {
            state: PyKillSwitchState::from(s.state),
            orders_blocked: s.orders_blocked,
            reason: s.reason,
        }
    }
}

/// Python-visible DOM book level from a one-shot snapshot.
#[pyclass(name = "OrderBookLevel")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PyOrderBookLevel {
    #[pyo3(get)]
    pub book_type: i32,
    #[pyo3(get)]
    pub price: f64,
    #[pyo3(get)]
    pub volume: f64,
    #[pyo3(get)]
    pub volume_real: f64,
}

impl From<OrderBookLevel> for PyOrderBookLevel {
    fn from(l: OrderBookLevel) -> Self {
        Self {
            book_type: l.book_type,
            price: l.price,
            volume: l.volume,
            volume_real: l.volume_real,
        }
    }
}

#[pymethods]
impl PyOrderBookLevel {
    fn __repr__(&self) -> String {
        format!(
            "OrderBookLevel(book_type={}, price={}, volume={}, volume_real={})",
            self.book_type, self.price, self.volume, self.volume_real
        )
    }
}

/// Python-visible kill switch state enum.
#[pyclass(name = "KillSwitchState", eq, eq_int)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyKillSwitchState {
    Disabled = 0,
    Enabled = 1,
    Tripped = 2,
}

impl From<KillSwitchState> for PyKillSwitchState {
    fn from(s: KillSwitchState) -> Self {
        match s {
            KillSwitchState::Disabled => Self::Disabled,
            KillSwitchState::Enabled => Self::Enabled,
            KillSwitchState::Tripped => Self::Tripped,
        }
    }
}

impl From<PyKillSwitchState> for KillSwitchState {
    fn from(s: PyKillSwitchState) -> Self {
        match s {
            PyKillSwitchState::Disabled => Self::Disabled,
            PyKillSwitchState::Enabled => Self::Enabled,
            PyKillSwitchState::Tripped => Self::Tripped,
        }
    }
}

#[pymethods]
impl PyKillSwitchState {
    /// True when this kill switch state actively blocks orders.
    fn is_blocking(&self) -> bool {
        matches!(self, Self::Enabled | Self::Tripped)
    }

    fn __repr__(&self) -> &'static str {
        match self {
            Self::Disabled => "KillSwitchState.DISABLED",
            Self::Enabled => "KillSwitchState.ENABLED",
            Self::Tripped => "KillSwitchState.TRIPPED",
        }
    }
}

/// A streamed event from MT5: `(event_type, payload_bytes)`.
#[pyclass]
#[derive(Clone)]
pub struct PyEvent {
    #[pyo3(get, set)]
    pub event_type: u16,
    #[pyo3(get, set)]
    pub payload: Vec<u8>,
}

#[pymethods]
impl PyEvent {
    #[new]
    fn new(event_type: u16, payload: Vec<u8>) -> Self {
        Self {
            event_type,
            payload,
        }
    }

    fn decode(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        streaming::decode_event_bytes(py, self.event_type, &self.payload)
    }

    fn __repr__(&self) -> String {
        format!(
            "PyEvent(event_type={}, payload_len={})",
            self.event_type,
            self.payload.len()
        )
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct PyPosition {
    #[pyo3(get, set)]
    pub ticket: u64,
    #[pyo3(get, set)]
    pub time: i64,
    #[pyo3(get, set)]
    pub position_type: String,
    #[pyo3(get, set)]
    pub magic: u64,
    #[pyo3(get, set)]
    pub volume: f64,
    #[pyo3(get, set)]
    pub price_open: f64,
    #[pyo3(get, set)]
    pub stop_loss: f64,
    #[pyo3(get, set)]
    pub take_profit: f64,
    #[pyo3(get, set)]
    pub price_current: f64,
    #[pyo3(get, set)]
    pub profit: f64,
    #[pyo3(get, set)]
    pub swap: f64,
    #[pyo3(get, set)]
    pub symbol: String,
    #[pyo3(get, set)]
    pub comment: String,
    #[pyo3(get, set)]
    pub identifier: u64,
    #[pyo3(get, set)]
    pub reason: i32,
    #[pyo3(get, set)]
    pub time_msc: i64,
    #[pyo3(get, set)]
    pub time_update: i64,
    #[pyo3(get, set)]
    pub time_update_msc: i64,
}

#[pymethods]
impl PyPosition {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __repr__(&self) -> String {
        format!(
            "Position(ticket={}, symbol={}, type={}, volume={}, profit={})",
            self.ticket, self.symbol, self.position_type, self.volume, self.profit
        )
    }
}

impl From<Position> for PyPosition {
    fn from(p: Position) -> Self {
        Self {
            ticket: p.ticket,
            time: p.time,
            position_type: if p.position_type.is_buy() {
                "buy".to_string()
            } else {
                "sell".to_string()
            },
            magic: p.magic,
            volume: p.volume,
            price_open: p.price_open,
            stop_loss: p.stop_loss,
            take_profit: p.take_profit,
            price_current: p.price_current,
            profit: p.profit,
            swap: p.swap,
            symbol: p.symbol,
            comment: p.comment,
            identifier: p.identifier,
            reason: p.reason,
            time_msc: p.time_msc,
            time_update: p.time_update,
            time_update_msc: p.time_update_msc,
        }
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct PyWorkingOrder {
    #[pyo3(get, set)]
    pub ticket: u64,
    #[pyo3(get, set)]
    pub time_setup: i64,
    #[pyo3(get, set)]
    pub time_setup_msc: i64,
    #[pyo3(get, set)]
    pub time_done: i64,
    #[pyo3(get, set)]
    pub time_done_msc: i64,
    #[pyo3(get, set)]
    pub time_expiration: i64,
    #[pyo3(get, set)]
    pub order_type: String,
    #[pyo3(get, set)]
    pub type_time: i32,
    #[pyo3(get, set)]
    pub type_filling: i32,
    #[pyo3(get, set)]
    pub state: i32,
    #[pyo3(get, set)]
    pub magic: u64,
    #[pyo3(get, set)]
    pub position_id: u64,
    #[pyo3(get, set)]
    pub position_by_id: u64,
    #[pyo3(get, set)]
    pub reason: i32,
    #[pyo3(get, set)]
    pub volume_initial: f64,
    #[pyo3(get, set)]
    pub volume_current: f64,
    #[pyo3(get, set)]
    pub price_open: f64,
    #[pyo3(get, set)]
    pub stop_loss: f64,
    #[pyo3(get, set)]
    pub take_profit: f64,
    #[pyo3(get, set)]
    pub price_current: f64,
    #[pyo3(get, set)]
    pub price_stoplimit: f64,
    #[pyo3(get, set)]
    pub symbol: String,
    #[pyo3(get, set)]
    pub comment: String,
    #[pyo3(get, set)]
    pub external_id: String,
}

#[pymethods]
impl PyWorkingOrder {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __repr__(&self) -> String {
        format!(
            "WorkingOrder(ticket={}, symbol={}, type={}, price_open={})",
            self.ticket, self.symbol, self.order_type, self.price_open
        )
    }
}

impl From<WorkingOrder> for PyWorkingOrder {
    fn from(w: WorkingOrder) -> Self {
        Self {
            ticket: w.ticket,
            time_setup: w.time_setup,
            time_setup_msc: w.time_setup_msc,
            time_done: w.time_done,
            time_done_msc: w.time_done_msc,
            time_expiration: w.time_expiration,
            order_type: order_type_name(w.order_type).to_string(),
            type_time: w.type_time,
            type_filling: w.type_filling,
            state: w.state,
            magic: w.magic,
            position_id: w.position_id,
            position_by_id: w.position_by_id,
            reason: w.reason,
            volume_initial: w.volume_initial,
            volume_current: w.volume_current,
            price_open: w.price_open,
            stop_loss: w.stop_loss,
            take_profit: w.take_profit,
            price_current: w.price_current,
            price_stoplimit: w.price_stoplimit,
            symbol: w.symbol,
            comment: w.comment,
            external_id: w.external_id,
        }
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct PyHistoryOrder {
    #[pyo3(get, set)]
    pub ticket: u64,
    #[pyo3(get, set)]
    pub time_setup: i64,
    #[pyo3(get, set)]
    pub time_setup_msc: i64,
    #[pyo3(get, set)]
    pub time_done: i64,
    #[pyo3(get, set)]
    pub time_done_msc: i64,
    #[pyo3(get, set)]
    pub time_expiration: i64,
    #[pyo3(get, set)]
    pub order_type: String,
    #[pyo3(get, set)]
    pub type_time: i32,
    #[pyo3(get, set)]
    pub type_filling: i32,
    #[pyo3(get, set)]
    pub state: i32,
    #[pyo3(get, set)]
    pub magic: u64,
    #[pyo3(get, set)]
    pub position_id: u64,
    #[pyo3(get, set)]
    pub position_by_id: u64,
    #[pyo3(get, set)]
    pub reason: i32,
    #[pyo3(get, set)]
    pub volume_initial: f64,
    #[pyo3(get, set)]
    pub volume_current: f64,
    #[pyo3(get, set)]
    pub price_open: f64,
    #[pyo3(get, set)]
    pub stop_loss: f64,
    #[pyo3(get, set)]
    pub take_profit: f64,
    #[pyo3(get, set)]
    pub price_current: f64,
    #[pyo3(get, set)]
    pub price_stoplimit: f64,
    #[pyo3(get, set)]
    pub symbol: String,
    #[pyo3(get, set)]
    pub comment: String,
    #[pyo3(get, set)]
    pub external_id: String,
}

#[pymethods]
impl PyHistoryOrder {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __repr__(&self) -> String {
        format!(
            "HistoryOrder(ticket={}, symbol={}, type={}, state={})",
            self.ticket, self.symbol, self.order_type, self.state
        )
    }
}

impl From<HistoryOrder> for PyHistoryOrder {
    fn from(h: HistoryOrder) -> Self {
        Self {
            ticket: h.ticket,
            time_setup: h.time_setup,
            time_setup_msc: h.time_setup_msc,
            time_done: h.time_done,
            time_done_msc: h.time_done_msc,
            time_expiration: h.time_expiration,
            order_type: order_type_name(h.order_type).to_string(),
            type_time: h.type_time,
            type_filling: h.type_filling,
            state: h.state,
            magic: h.magic,
            position_id: h.position_id,
            position_by_id: h.position_by_id,
            reason: h.reason,
            volume_initial: h.volume_initial,
            volume_current: h.volume_current,
            price_open: h.price_open,
            stop_loss: h.stop_loss,
            take_profit: h.take_profit,
            price_current: h.price_current,
            price_stoplimit: h.price_stoplimit,
            symbol: h.symbol,
            comment: h.comment,
            external_id: h.external_id,
        }
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct PyDeal {
    #[pyo3(get, set)]
    pub ticket: u64,
    #[pyo3(get, set)]
    pub order: u64,
    #[pyo3(get, set)]
    pub position_id: u64,
    #[pyo3(get, set)]
    pub time: i64,
    #[pyo3(get, set)]
    pub time_msc: i64,
    #[pyo3(get, set)]
    pub direction: String,
    #[pyo3(get, set)]
    pub entry: String,
    #[pyo3(get, set)]
    pub magic: u64,
    #[pyo3(get, set)]
    pub volume: f64,
    #[pyo3(get, set)]
    pub price: f64,
    #[pyo3(get, set)]
    pub commission: f64,
    #[pyo3(get, set)]
    pub swap: f64,
    #[pyo3(get, set)]
    pub profit: f64,
    #[pyo3(get, set)]
    pub fee: f64,
    #[pyo3(get, set)]
    pub reason: i32,
    #[pyo3(get, set)]
    pub symbol: String,
    #[pyo3(get, set)]
    pub comment: String,
    #[pyo3(get, set)]
    pub external_id: String,
}

#[pymethods]
impl PyDeal {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __repr__(&self) -> String {
        format!(
            "Deal(ticket={}, symbol={}, direction={}, volume={}, profit={})",
            self.ticket, self.symbol, self.direction, self.volume, self.profit
        )
    }
}

impl From<Deal> for PyDeal {
    fn from(d: Deal) -> Self {
        Self {
            ticket: d.ticket,
            order: d.order,
            position_id: d.position_id,
            time: d.time,
            time_msc: d.time_msc,
            direction: if d.direction.is_buy() {
                "buy".to_string()
            } else {
                "sell".to_string()
            },
            entry: match d.entry {
                DealEntry::In => "in".to_string(),
                DealEntry::Out => "out".to_string(),
                DealEntry::InOut => "in_out".to_string(),
                DealEntry::OutBy => "out_by".to_string(),
                DealEntry::Other => "other".to_string(),
            },
            magic: d.magic,
            volume: d.volume,
            price: d.price,
            commission: d.commission,
            swap: d.swap,
            profit: d.profit,
            fee: d.fee,
            reason: d.reason,
            symbol: d.symbol,
            comment: d.comment,
            external_id: d.external_id,
        }
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct PyCalendarEvent {
    #[pyo3(get, set)]
    pub id: u64,
    #[pyo3(get, set)]
    pub time: i64,
    #[pyo3(get, set)]
    pub country: String,
    #[pyo3(get, set)]
    pub currency: String,
    #[pyo3(get, set)]
    pub importance: u8,
    #[pyo3(get, set)]
    pub title: String,
    #[pyo3(get, set)]
    pub actual: Option<f64>,
    #[pyo3(get, set)]
    pub forecast: Option<f64>,
    #[pyo3(get, set)]
    pub previous: Option<f64>,
}

#[pymethods]
impl PyCalendarEvent {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn is_released(&self) -> bool {
        self.actual.is_some()
    }

    fn __repr__(&self) -> String {
        format!(
            "CalendarEvent(id={}, time={}, title={}, importance={})",
            self.id, self.time, self.title, self.importance
        )
    }
}

impl From<CalendarEvent> for PyCalendarEvent {
    fn from(c: CalendarEvent) -> Self {
        Self {
            id: c.id,
            time: c.time,
            country: c.country,
            currency: c.currency,
            importance: c.importance,
            title: c.title,
            actual: c.actual,
            forecast: c.forecast,
            previous: c.previous,
        }
    }
}

fn dict_get_opt<'py>(
    dict: &Bound<'py, pyo3::types::PyDict>,
    key: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    match dict.get_item(key)? {
        Some(val) if !val.is_none() => Ok(Some(val)),
        _ => Ok(None),
    }
}

fn parse_order_request_dict(item: &Bound<'_, PyAny>) -> PyResult<OrderRequest> {
    let dict = item
        .cast::<pyo3::types::PyDict>()
        .map_err(|_| pyo3::exceptions::PyTypeError::new_err("each batch request must be a dict"))?;
    let symbol: String = dict_get_opt(dict, "symbol")?
        .ok_or_else(|| {
            pyo3::exceptions::PyKeyError::new_err("batch request missing required key 'symbol'")
        })?
        .extract()?;
    let order_type_arg: PyOrderTypeArg = dict_get_opt(dict, "order_type")?
        .ok_or_else(|| {
            pyo3::exceptions::PyKeyError::new_err("batch request missing required key 'order_type'")
        })?
        .extract()?;
    let volume: f64 = dict_get_opt(dict, "volume")?
        .ok_or_else(|| {
            pyo3::exceptions::PyKeyError::new_err("batch request missing required key 'volume'")
        })?
        .extract()?;
    let price: f64 = dict_get_opt(dict, "price")?
        .map(|v| v.extract())
        .transpose()?
        .unwrap_or(0.0);
    let sl: f64 = dict_get_opt(dict, "sl")?
        .map(|v| v.extract())
        .transpose()?
        .unwrap_or(0.0);
    let tp: f64 = dict_get_opt(dict, "tp")?
        .map(|v| v.extract())
        .transpose()?
        .unwrap_or(0.0);
    let comment: String = dict_get_opt(dict, "comment")?
        .map(|v| v.extract())
        .transpose()?
        .unwrap_or_default();
    let deviation: Option<u32> = dict_get_opt(dict, "deviation")?
        .map(|v| v.extract())
        .transpose()?;
    let expiration: Option<i64> = dict_get_opt(dict, "expiration")?
        .map(|v| v.extract())
        .transpose()?;
    let magic: Option<u64> = dict_get_opt(dict, "magic")?
        .map(|v| v.extract())
        .transpose()?;
    let client_order_id: Option<String> = dict_get_opt(dict, "client_order_id")?
        .map(|v| v.extract())
        .transpose()?;
    let type_filling: Option<PyFillingModeArg> = dict_get_opt(dict, "type_filling")?
        .map(|v| v.extract())
        .transpose()?;
    let stop_limit: f64 = dict_get_opt(dict, "stop_limit")?
        .map(|v| v.extract())
        .transpose()?
        .unwrap_or(0.0);
    let type_time: Option<PyOrderTypeTimeArg> = dict_get_opt(dict, "type_time")?
        .map(|v| v.extract())
        .transpose()?;
    let position: Option<u64> = dict_get_opt(dict, "position")?
        .map(|v| v.extract())
        .transpose()?;
    let position_by: Option<u64> = dict_get_opt(dict, "position_by")?
        .map(|v| v.extract())
        .transpose()?;
    let trade_action: Option<PyTradeActionArg> = dict_get_opt(dict, "trade_action")?
        .map(|v| v.extract())
        .transpose()?;

    Ok(OrderRequest {
        symbol,
        order_type: parse_order_type(order_type_arg)?,
        volume,
        price,
        stop_loss: sl,
        take_profit: tp,
        comment,
        deviation,
        expiration,
        magic,
        client_order_id,
        stop_limit,
        type_filling: type_filling.map(parse_filling_mode).transpose()?,
        type_time: type_time.map(parse_type_time).transpose()?,
        position,
        position_by,
        trade_action: trade_action.map(parse_trade_action).transpose()?,
    })
}

fn parse_order_requests_list(requests: &[Bound<'_, PyAny>]) -> PyResult<Vec<OrderRequest>> {
    requests.iter().map(parse_order_request_dict).collect()
}

/// Net exposure for a single symbol.
#[pyclass(name = "SymbolExposure")]
#[derive(Clone, Default)]
pub struct PySymbolExposure {
    #[pyo3(get, set)]
    pub symbol: String,
    #[pyo3(get, set)]
    pub buy_volume: f64,
    #[pyo3(get, set)]
    pub sell_volume: f64,
    #[pyo3(get, set)]
    pub net_volume: f64,
}

#[pymethods]
impl PySymbolExposure {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __repr__(&self) -> String {
        format!(
            "SymbolExposure(symbol={}, buy_volume={}, sell_volume={}, net_volume={})",
            self.symbol, self.buy_volume, self.sell_volume, self.net_volume
        )
    }
}

impl From<SymbolExposure> for PySymbolExposure {
    fn from(s: SymbolExposure) -> Self {
        Self {
            symbol: s.symbol,
            buy_volume: s.buy_volume,
            sell_volume: s.sell_volume,
            net_volume: s.net_volume,
        }
    }
}

/// Daily P&L breakdown for a single calendar day.
#[pyclass(name = "DailyPnL")]
#[derive(Clone, Default)]
pub struct PyDailyPnL {
    #[pyo3(get, set)]
    pub day: i64,
    #[pyo3(get, set)]
    pub realized: f64,
    #[pyo3(get, set)]
    pub unrealized: f64,
    #[pyo3(get, set)]
    pub total: f64,
}

#[pymethods]
impl PyDailyPnL {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __repr__(&self) -> String {
        format!(
            "DailyPnL(day={}, realized={}, unrealized={}, total={})",
            self.day, self.realized, self.unrealized, self.total
        )
    }
}

impl From<DailyPnL> for PyDailyPnL {
    fn from(d: DailyPnL) -> Self {
        Self {
            day: d.day,
            realized: d.realized,
            unrealized: d.unrealized,
            total: d.total,
        }
    }
}

/// Drawdown statistics from an equity curve.
#[pyclass(name = "Drawdown")]
#[derive(Clone, Default)]
pub struct PyDrawdown {
    #[pyo3(get, set)]
    pub peak_equity: f64,
    #[pyo3(get, set)]
    pub trough_equity: f64,
    #[pyo3(get, set)]
    pub max_drawdown: f64,
    #[pyo3(get, set)]
    pub max_drawdown_pct: f64,
}

#[pymethods]
impl PyDrawdown {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __repr__(&self) -> String {
        format!(
            "Drawdown(peak_equity={}, trough_equity={}, max_drawdown={}, max_drawdown_pct={})",
            self.peak_equity, self.trough_equity, self.max_drawdown, self.max_drawdown_pct
        )
    }
}

impl From<Drawdown> for PyDrawdown {
    fn from(d: Drawdown) -> Self {
        Self {
            peak_equity: d.peak_equity,
            trough_equity: d.trough_equity,
            max_drawdown: d.max_drawdown,
            max_drawdown_pct: d.max_drawdown_pct,
        }
    }
}

/// Win rate statistics from deals with determinate P&L.
#[pyclass(name = "WinRate")]
#[derive(Clone, Default)]
pub struct PyWinRate {
    #[pyo3(get, set)]
    pub total_trades: u64,
    #[pyo3(get, set)]
    pub winning_trades: u64,
    #[pyo3(get, set)]
    pub losing_trades: u64,
    #[pyo3(get, set)]
    pub win_rate: f64,
}

#[pymethods]
impl PyWinRate {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __repr__(&self) -> String {
        format!(
            "WinRate(total_trades={}, winning_trades={}, losing_trades={}, win_rate={})",
            self.total_trades, self.winning_trades, self.losing_trades, self.win_rate
        )
    }
}

impl From<WinRate> for PyWinRate {
    fn from(w: WinRate) -> Self {
        Self {
            total_trades: w.total_trades,
            winning_trades: w.winning_trades,
            losing_trades: w.losing_trades,
            win_rate: w.win_rate,
        }
    }
}

/// Combined portfolio analytics report.
#[pyclass(name = "PortfolioAnalyticsReport")]
pub struct PyPortfolioAnalyticsReport {
    #[pyo3(get, set)]
    pub exposure_by_symbol: Vec<Py<PySymbolExposure>>,
    #[pyo3(get, set)]
    pub daily_pnl: Vec<Py<PyDailyPnL>>,
    #[pyo3(get, set)]
    pub drawdown: Py<PyDrawdown>,
    #[pyo3(get, set)]
    pub realized_pnl: f64,
    #[pyo3(get, set)]
    pub unrealized_pnl: f64,
    #[pyo3(get, set)]
    pub total_pnl: f64,
    #[pyo3(get, set)]
    pub win_rate: Py<PyWinRate>,
}

#[pymethods]
impl PyPortfolioAnalyticsReport {
    #[new]
    fn new(py: Python<'_>) -> PyResult<Self> {
        Ok(Self {
            exposure_by_symbol: Vec::new(),
            daily_pnl: Vec::new(),
            drawdown: Py::new(py, PyDrawdown::new())?,
            realized_pnl: 0.0,
            unrealized_pnl: 0.0,
            total_pnl: 0.0,
            win_rate: Py::new(py, PyWinRate::new())?,
        })
    }

    fn __repr__(&self, py: Python<'_>) -> String {
        let wr = self.win_rate.borrow(py);
        format!(
            "PortfolioAnalyticsReport(exposure_by_symbol={}, daily_pnl={}, realized_pnl={}, unrealized_pnl={}, total_pnl={}, win_rate={})",
            self.exposure_by_symbol.len(),
            self.daily_pnl.len(),
            self.realized_pnl,
            self.unrealized_pnl,
            self.total_pnl,
            wr.win_rate
        )
    }
}

#[pyclass]
#[derive(Clone)]
pub(crate) struct Client {
    pub(crate) inner: Arc<Mt5Client>,
}

#[pymethods]
impl Client {
    #[new]
    fn new(py: Python<'_>) -> PyResult<Self> {
        let client = py
            .detach(|| Mt5Client::connect_with_secret(""))
            .map_err(to_py_err)?;
        Ok(Client {
            inner: Arc::new(client),
        })
    }

    #[classmethod]
    fn connect_with_secret(cls: &Bound<'_, PyType>, secret: &str) -> PyResult<Self> {
        let client = cls
            .py()
            .detach(|| Mt5Client::connect_with_secret(secret))
            .map_err(to_py_err)?;
        Ok(Client {
            inner: Arc::new(client),
        })
    }

    #[classmethod]
    fn connect(
        cls: &Bound<'_, PyType>,
        login: i64,
        password: &str,
        server: &str,
    ) -> PyResult<Self> {
        let client = cls
            .py()
            .detach(|| Mt5Client::connect(login, password, server))
            .map_err(to_py_err)?;
        Ok(Client {
            inner: Arc::new(client),
        })
    }

    #[classmethod]
    #[pyo3(signature = (pipe_name, secret=None, login=0, password="", server=""))]
    fn connect_with_pipe(
        cls: &Bound<'_, PyType>,
        pipe_name: &str,
        secret: Option<&str>,
        login: i64,
        password: &str,
        server: &str,
    ) -> PyResult<Self> {
        let effective_password = secret.unwrap_or(password);
        let client = cls
            .py()
            .detach(|| connect_direct_pipe(pipe_name, login, effective_password, server))?;
        Ok(Client {
            inner: Arc::new(client),
        })
    }

    fn is_alive(&self) -> bool {
        self.inner.is_alive()
    }

    fn pipe_name(&self) -> Option<String> {
        self.inner.pipe_name().map(str::to_string)
    }

    fn shutdown(&mut self, py: Python<'_>) -> PyResult<()> {
        let inner = &self.inner;
        py.detach(|| inner.shutdown()).map_err(to_py_err)
    }

    fn account_info<'py>(&self, py: Python<'py>) -> PyResult<Py<PyAccountInfo>> {
        let info = py.detach(|| self.inner.account_info()).map_err(to_py_err)?;
        Ok(PyAccountInfo::from(info).into_pyobject(py)?.unbind())
    }

    fn terminal_info<'py>(&self, py: Python<'py>) -> PyResult<Py<PyTerminalInfo>> {
        let info = py
            .detach(|| self.inner.terminal_info())
            .map_err(to_py_err)?;
        Ok(PyTerminalInfo::from(info).into_pyobject(py)?.unbind())
    }

    fn version<'py>(&self, py: Python<'py>) -> PyResult<Py<PyVersionInfo>> {
        let info = py.detach(|| self.inner.version()).map_err(to_py_err)?;
        Ok(PyVersionInfo::from(info).into_pyobject(py)?.unbind())
    }

    fn symbol_info<'py>(&self, py: Python<'py>, symbol: &str) -> PyResult<Py<PySymbolInfo>> {
        let info = py
            .detach(|| self.inner.symbol_info(symbol))
            .map_err(to_py_err)?;
        Ok(PySymbolInfo::from(info).into_pyobject(py)?.unbind())
    }

    /// Query symbol specifications directly from MT5, bypassing the in-memory cache.
    fn symbol_info_fresh<'py>(&self, py: Python<'py>, symbol: &str) -> PyResult<Py<PySymbolInfo>> {
        let info = py
            .detach(|| self.inner.symbol_info_fresh(symbol))
            .map_err(to_py_err)?;
        Ok(PySymbolInfo::from(info).into_pyobject(py)?.unbind())
    }

    /// Clear all cached symbol specifications.
    fn clear_symbol_cache(&self) {
        self.inner.clear_symbol_cache();
    }

    /// Set the in-memory symbol cache TTL in seconds.
    fn set_symbol_cache_ttl(&self, ttl_secs: f64) -> PyResult<()> {
        let ttl = parse_ttl_secs(ttl_secs)?;
        self.inner.set_symbol_cache_ttl(ttl);
        Ok(())
    }

    fn symbol_tick<'py>(&self, py: Python<'py>, symbol: &str) -> PyResult<Py<PyTick>> {
        let tick = py
            .detach(|| self.inner.symbol_tick(symbol))
            .map_err(to_py_err)?;
        Ok(PyTick::from(tick).into_pyobject(py)?.unbind())
    }

    fn copy_bars<'py>(
        &self,
        py: Python<'py>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from: i64,
        to: i64,
    ) -> PyResult<Py<PyAny>> {
        let tf = parse_timeframe(timeframe)?;
        let bars = py
            .detach(|| self.inner.copy_bars(symbol, tf, from, to))
            .map_err(to_py_err)?;
        let py_list = PyList::empty(py);
        for b in bars {
            py_list.append(PyBar::from(b))?;
        }
        Ok(py_list.into_any().unbind())
    }

    /// Fetch raw historical rates (including `spread` and `real_volume`) within `[from, to]` (UTC seconds).
    fn copy_rates(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from: i64,
        to: i64,
    ) -> PyResult<Vec<PyRate>> {
        let tf = parse_timeframe(timeframe)?;
        let rates = py
            .detach(|| self.inner.copy_rates(symbol, tf, from, to))
            .map_err(to_py_err)?;
        Ok(rates.into_iter().map(PyRate::from).collect())
    }

    /// Fetch raw historical rates (including `spread` and `real_volume`) within `[from, to]` (UTC seconds).
    ///
    /// Alias matching the official MetaTrader 5 `copy_rates_range` name.
    fn copy_rates_range(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from: i64,
        to: i64,
    ) -> PyResult<Vec<PyRate>> {
        let tf = parse_timeframe(timeframe)?;
        let rates = py
            .detach(|| self.inner.copy_rates_range(symbol, tf, from, to))
            .map_err(to_py_err)?;
        Ok(rates.into_iter().map(PyRate::from).collect())
    }

    /// Fetch up to `count` historical rates ending at or before `date_from` (UTC seconds).
    fn copy_rates_from(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        date_from: i64,
        count: usize,
    ) -> PyResult<Vec<PyRate>> {
        let tf = parse_timeframe(timeframe)?;
        let rates = py
            .detach(|| self.inner.copy_rates_from(symbol, tf, date_from, count))
            .map_err(to_py_err)?;
        Ok(rates.into_iter().map(PyRate::from).collect())
    }

    /// Fetch up to `count` historical rates starting at bar index `start_pos` (`0` = current bar).
    fn copy_rates_from_pos(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        start_pos: usize,
        count: usize,
    ) -> PyResult<Py<PyAny>> {
        let tf = parse_timeframe(timeframe)?;
        let rates = py
            .detach(|| self.inner.copy_rates_from_pos(symbol, tf, start_pos, count))
            .map_err(to_py_err)?;
        rates_to_numpy_or_columns(py, &rates)
    }

    /// Fetch up to `count` historical ticks starting from `date_from` (UTC seconds).
    #[pyo3(signature = (symbol, date_from, count, flags=3))]
    fn copy_ticks_from(
        &self,
        py: Python<'_>,
        symbol: &str,
        date_from: i64,
        count: usize,
        flags: u32,
    ) -> PyResult<Py<PyAny>> {
        let parsed_flags = parse_copy_ticks_flags(flags)?;
        let ticks = py
            .detach(|| {
                self.inner
                    .copy_ticks_from(symbol, date_from, count, parsed_flags)
            })
            .map_err(to_py_err)?;
        ticks_to_numpy_or_columns(py, &ticks)
    }

    /// Fetch historical ticks within `[date_from, date_to]` (UTC seconds).
    #[pyo3(signature = (symbol, date_from, date_to, flags=3))]
    fn copy_ticks_range(
        &self,
        py: Python<'_>,
        symbol: &str,
        date_from: i64,
        date_to: i64,
        flags: u32,
    ) -> PyResult<Py<PyAny>> {
        let parsed_flags = parse_copy_ticks_flags(flags)?;
        let ticks = py
            .detach(|| {
                self.inner
                    .copy_ticks_range(symbol, date_from, date_to, parsed_flags)
            })
            .map_err(to_py_err)?;
        ticks_to_numpy_or_columns(py, &ticks)
    }

    /// Fetch historical rates in chunks, bypassing the 1M-bar single-call limit.
    #[pyo3(signature = (symbol, timeframe, start, end, chunk_bars=2000))]
    fn copy_rates_chunked(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        start: i64,
        end: i64,
        chunk_bars: usize,
    ) -> PyResult<Vec<PyRate>> {
        let tf = parse_timeframe(timeframe)?;
        let rates = py
            .detach(|| {
                self.inner
                    .copy_rates_chunked(symbol, tf, start, end, chunk_bars)
            })
            .map_err(to_py_err)?;
        Ok(rates.into_iter().map(PyRate::from).collect())
    }

    /// Fetch OHLCV bars as a NumPy structured array, or typed column arrays without NumPy.
    fn copy_bars_np(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from: i64,
        to: i64,
    ) -> PyResult<Py<PyAny>> {
        let tf = parse_timeframe(timeframe)?;
        let bars = py
            .detach(|| self.inner.copy_bars(symbol, tf, from, to))
            .map_err(to_py_err)?;
        bars_to_numpy_or_columns(py, &bars)
    }

    /// Fetch rates as a NumPy structured array, or typed column arrays without NumPy.
    fn copy_rates_np(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from: i64,
        to: i64,
    ) -> PyResult<Py<PyAny>> {
        let tf = parse_timeframe(timeframe)?;
        let rates = py
            .detach(|| self.inner.copy_rates(symbol, tf, from, to))
            .map_err(to_py_err)?;
        rates_to_numpy_or_columns(py, &rates)
    }

    /// Fetch chunked rates as a NumPy structured array, or typed column arrays without NumPy.
    #[pyo3(signature = (symbol, timeframe, start, end, chunk_bars=2000))]
    fn copy_rates_chunked_np(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        start: i64,
        end: i64,
        chunk_bars: usize,
    ) -> PyResult<Py<PyAny>> {
        let tf = parse_timeframe(timeframe)?;
        let rates = py
            .detach(|| {
                self.inner
                    .copy_rates_chunked(symbol, tf, start, end, chunk_bars)
            })
            .map_err(to_py_err)?;
        rates_to_numpy_or_columns(py, &rates)
    }

    /// Fetch historical rates in chunks and return a `HistoryResult` with state and missing ranges.
    #[pyo3(signature = (symbol, timeframe, start, end, chunk_bars=2000))]
    fn copy_rates_chunked_detailed(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        start: i64,
        end: i64,
        chunk_bars: usize,
    ) -> PyResult<PyHistoryResult> {
        let tf = parse_timeframe(timeframe)?;
        let res = py
            .detach(|| {
                self.inner
                    .copy_rates_chunked_detailed(symbol, tf, start, end, chunk_bars)
            })
            .map_err(to_py_err)?;
        Ok(PyHistoryResult::from(res))
    }

    /// Fetch historical rates in chunks with optional cooperative `CancelToken`.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (symbol, timeframe, start, end, chunk_bars=2000, cancel=None))]
    fn copy_rates_chunked_cancellable(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
        start: i64,
        end: i64,
        chunk_bars: usize,
        cancel: Option<&PyCancelToken>,
    ) -> PyResult<PyHistoryResult> {
        let tf = parse_timeframe(timeframe)?;
        let cancel_flag = cancel.map(|c| Arc::clone(&c.flag));
        let res = py
            .detach(|| {
                self.inner.copy_rates_chunked_cancellable(
                    symbol,
                    tf,
                    start,
                    end,
                    chunk_bars,
                    cancel_flag.as_deref(),
                )
            })
            .map_err(to_py_err)?;
        Ok(PyHistoryResult::from(res))
    }

    fn ping<'py>(&self, py: Python<'py>) -> PyResult<Py<PyPingResult>> {
        let result = py.detach(|| self.inner.ping()).map_err(to_py_err)?;
        Ok(PyPingResult::from(result).into_pyobject(py)?.unbind())
    }

    fn stats<'py>(&self, py: Python<'py>) -> PyResult<Py<PyBridgeStats>> {
        let stats = py.detach(|| self.inner.stats()).map_err(to_py_err)?;
        Ok(PyBridgeStats::from(stats).into_pyobject(py)?.unbind())
    }

    /// Raw, unguarded order send directly to the MT5 terminal.
    ///
    /// Bypasses `OrderManager` idempotency/unknown-state gating and `RiskEngine`
    /// portfolio limits. Prefer `OrderManager.submit_order` for managed trading.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (symbol, order_type, volume, price, sl=0.0, tp=0.0, comment="", deviation=None, expiration=None, magic=None, client_order_id=None, type_filling=None, stop_limit=0.0, type_time=None, position=None, position_by=None, trade_action=None))]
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
        deviation: Option<u32>,
        expiration: Option<i64>,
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
            deviation,
            expiration,
            magic,
            client_order_id,
            stop_limit,
            type_filling: filling,
            type_time: time_policy,
            position,
            position_by,
            trade_action: action_policy,
        };
        let result = py
            .detach(|| self.inner.order_send(&req))
            .map_err(to_py_err)?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    /// Submit a batch of orders in a single named-pipe round-trip.
    ///
    /// Each entry in `requests` must be a dict with keys matching `order_send`
    /// (`symbol`, `order_type`, `volume`, and optional `price`, `sl`, `tp`, etc.).
    fn order_send_batch<'py>(
        &self,
        py: Python<'py>,
        requests: Vec<Bound<'py, PyAny>>,
    ) -> PyResult<Vec<Py<PyTradeResult>>> {
        let parsed = parse_order_requests_list(&requests)?;
        let results = py
            .detach(|| self.inner.order_send_batch(&parsed))
            .map_err(to_py_err)?;
        results
            .into_iter()
            .map(|r| Ok(PyTradeResult::from(r).into_pyobject(py)?.unbind()))
            .collect()
    }

    #[pyo3(signature = (ticket, volume=None, deviation=None, magic=None))]
    fn order_close<'py>(
        &self,
        py: Python<'py>,
        ticket: u64,
        volume: Option<f64>,
        deviation: Option<u32>,
        magic: Option<u64>,
    ) -> PyResult<Py<PyTradeResult>> {
        let result = py
            .detach(|| close_order_sync(&self.inner, ticket, volume, deviation, magic))
            .map_err(to_py_err)?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    fn order_close_with_magic<'py>(
        &self,
        py: Python<'py>,
        ticket: u64,
        magic: u64,
    ) -> PyResult<Py<PyTradeResult>> {
        let result = py
            .detach(|| self.inner.order_close_with_magic(ticket, magic))
            .map_err(to_py_err)?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    /// Cancel an active pending order by ticket.
    fn order_cancel<'py>(&self, py: Python<'py>, ticket: u64) -> PyResult<Py<PyTradeResult>> {
        let result = py
            .detach(|| self.inner.order_cancel(ticket))
            .map_err(to_py_err)?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    /// Close an open market position by ticket (optionally specifying volume, deviation, magic).
    #[pyo3(signature = (ticket, volume=None, deviation=None, magic=None))]
    fn close_position<'py>(
        &self,
        py: Python<'py>,
        ticket: u64,
        volume: Option<f64>,
        deviation: Option<u32>,
        magic: Option<u64>,
    ) -> PyResult<Py<PyTradeResult>> {
        self.order_close(py, ticket, volume, deviation, magic)
    }

    /// Close an open market position by ticket, verifying strategy magic ownership.
    fn close_position_with_magic<'py>(
        &self,
        py: Python<'py>,
        ticket: u64,
        magic: u64,
    ) -> PyResult<Py<PyTradeResult>> {
        let result = py
            .detach(|| self.inner.close_position_with_magic(ticket, magic))
            .map_err(to_py_err)?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    /// Modify an open position or pending order.
    ///
    /// For pending orders, `price`, `expiration`, and `stoplimit` can also be changed.
    /// Each level uses a mode (`"keep"`, `"clear"`, `"set"`) plus a value.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (ticket, sl_mode, sl, tp_mode, tp, price_mode="keep", price=0.0, expiration_mode="keep", expiration=0.0, stoplimit_mode="keep", stoplimit=0.0))]
    fn order_modify<'py>(
        &self,
        py: Python<'py>,
        ticket: u64,
        sl_mode: &str,
        sl: f64,
        tp_mode: &str,
        tp: f64,
        price_mode: &str,
        price: f64,
        expiration_mode: &str,
        expiration: f64,
        stoplimit_mode: &str,
        stoplimit: f64,
    ) -> PyResult<Py<PyTradeResult>> {
        let stop_loss = parse_level(sl_mode, sl)?;
        let take_profit = parse_level(tp_mode, tp)?;
        let price_level = parse_level(price_mode, price)?;
        let expiration_level = parse_level(expiration_mode, expiration)?;
        let stoplimit_level = parse_level(stoplimit_mode, stoplimit)?;
        let result = py
            .detach(|| {
                self.inner.order_modify(
                    ticket,
                    stop_loss,
                    take_profit,
                    price_level,
                    expiration_level,
                    stoplimit_level,
                )
            })
            .map_err(to_py_err)?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    /// Modify an open position or pending order, verifying strategy magic ownership.
    ///
    /// For pending orders, `price`, `expiration`, and `stoplimit` can also be changed.
    /// Each level is a string: `"keep"`, `"clear"`, or `"set:<value>"`.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (ticket, magic, sl_level="keep", tp_level="keep", price_level="keep", expiration_level="keep", stoplimit_level="keep"))]
    fn order_modify_with_magic<'py>(
        &self,
        py: Python<'py>,
        ticket: u64,
        magic: u64,
        sl_level: &str,
        tp_level: &str,
        price_level: &str,
        expiration_level: &str,
        stoplimit_level: &str,
    ) -> PyResult<Py<PyTradeResult>> {
        let stop_loss = parse_level_str(sl_level)?;
        let take_profit = parse_level_str(tp_level)?;
        let price = parse_level_str(price_level)?;
        let expiration = parse_level_str(expiration_level)?;
        let stoplimit = parse_level_str(stoplimit_level)?;
        let result = py
            .detach(|| {
                self.inner.order_modify_with_magic(
                    ticket,
                    magic,
                    stop_loss,
                    take_profit,
                    price,
                    expiration,
                    stoplimit,
                )
            })
            .map_err(to_py_err)?;
        Ok(PyTradeResult::from(result).into_pyobject(py)?.unbind())
    }

    /// Calculate the margin required for a hypothetical market order.
    ///
    /// `action` accepts `"buy"`, `"sell"`, an [`OrderType`](mt5_bridge::OrderType)
    /// / `ORDER_TYPE_*` int, or an `mt5_bridge_py.constants.OrderType` value.
    /// Non-market order types (limits, stops, stop-limits) are rejected.
    fn order_calc_margin(
        &self,
        py: Python<'_>,
        action: PyOrderTypeArg,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> PyResult<f64> {
        let ot = parse_order_type(action)?;
        let side = TradeSide::from_order_type(ot).ok_or_else(|| {
            PyValueError::new_err(format!(
                "order_calc_margin requires a market order type (buy/sell), got {ot:?}"
            ))
        })?;
        let margin = py
            .detach(|| self.inner.order_calc_margin(side, symbol, volume, price))
            .map_err(to_py_err)?;
        Ok(margin)
    }

    /// Calculate the profit of a hypothetical market order (`OrderCalcProfit`).
    ///
    /// `action` accepts `"buy"`, `"sell"`, an [`OrderType`](mt5_bridge::OrderType)
    /// / `ORDER_TYPE_*` int, or an `mt5_bridge_py.constants.OrderType` value.
    /// Non-market order types (limits, stops, stop-limits) are rejected.
    fn order_calc_profit(
        &self,
        py: Python<'_>,
        action: PyOrderTypeArg,
        symbol: &str,
        volume: f64,
        open_price: f64,
        close: f64,
    ) -> PyResult<f64> {
        let ot = parse_order_type(action)?;
        let side = TradeSide::from_order_type(ot).ok_or_else(|| {
            PyValueError::new_err(format!(
                "order_calc_profit requires a market order type (buy/sell), got {ot:?}"
            ))
        })?;
        let profit = py
            .detach(|| {
                self.inner
                    .order_calc_profit(side, symbol, volume, open_price, close)
            })
            .map_err(to_py_err)?;
        Ok(profit)
    }

    /// Dry-run a hypothetical market order against the terminal's pre-trade checks.
    ///
    /// `action` accepts `"buy"`, `"sell"`, an [`OrderType`](mt5_bridge::OrderType)
    /// / `ORDER_TYPE_*` int, or an `mt5_bridge_py.constants.OrderType` value.
    /// Non-market order types (limits, stops, stop-limits) are rejected.
    fn order_check(
        &self,
        py: Python<'_>,
        action: PyOrderTypeArg,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> PyResult<PyOrderCheckResult> {
        let ot = parse_order_type(action)?;
        let side = TradeSide::from_order_type(ot).ok_or_else(|| {
            PyValueError::new_err(format!(
                "order_check requires a market order type (buy/sell), got {ot:?}"
            ))
        })?;
        let result = py
            .detach(|| self.inner.order_check(side, symbol, volume, price))
            .map_err(to_py_err)?;
        Ok(PyOrderCheckResult::from(result))
    }

    /// Calculate the lot size for a given risk percentage and stop distance.
    ///
    /// Pure client-side position sizing: risks `risk_percent` of `balance`
    /// against a stop `stop_distance` price units away on `symbol`. Returns
    /// the lot size rounded down to the nearest valid lot step (never
    /// exceeding the intended risk) and clamped to `[min_lot, max_lot]`.
    fn calculate_lot_size(
        &self,
        py: Python<'_>,
        symbol: &str,
        risk_percent: f64,
        stop_distance: f64,
        balance: f64,
    ) -> PyResult<f64> {
        let lot = py
            .detach(|| {
                self.inner
                    .calculate_lot_size(symbol, risk_percent, stop_distance, balance)
            })
            .map_err(to_py_err)?;
        Ok(lot)
    }

    /// Query the runtime kill switch status from the EA.
    ///
    /// Returns a `KillSwitchStatus` with the current state, the number of
    /// orders blocked since the EA started, and the latest reason string.
    fn kill_switch_status<'py>(&self, py: Python<'py>) -> PyResult<Py<PyKillSwitchStatus>> {
        let status = py
            .detach(|| self.inner.kill_switch_status())
            .map_err(to_py_err)?;
        Ok(PyKillSwitchStatus::from(status).into_pyobject(py)?.unbind())
    }

    /// Set the runtime kill switch state on the EA.
    ///
    /// `state` accepts a `KillSwitchState` value (`Disabled`, `Enabled`,
    /// `Tripped`). An optional `reason` string is recorded by the EA for auditing.
    #[pyo3(signature = (state, reason=""))]
    fn kill_switch_set(
        &self,
        py: Python<'_>,
        state: Py<PyKillSwitchState>,
        reason: &str,
    ) -> PyResult<()> {
        let state_ref = state.borrow(py);
        let ks = match *state_ref {
            PyKillSwitchState::Disabled => KillSwitchState::Disabled,
            PyKillSwitchState::Enabled => KillSwitchState::Enabled,
            PyKillSwitchState::Tripped => KillSwitchState::Tripped,
        };
        py.detach(|| self.inner.kill_switch_set(ks, reason))
            .map_err(to_py_err)
    }

    /// Query a one-shot DOM snapshot for a symbol.
    ///
    /// Returns a list of book levels, each with `book_type`, `price`, `volume`,
    /// and `volume_real`. `book_type` `1` = buy/bid side, `2` = sell/ask side.
    fn book_get(&self, py: Python<'_>, symbol: &str) -> PyResult<Vec<PyOrderBookLevel>> {
        let snapshot: OrderBookSnapshot = py
            .detach(|| self.inner.book_get(symbol))
            .map_err(to_py_err)?;
        Ok(snapshot
            .levels
            .into_iter()
            .map(|l: OrderBookLevel| PyOrderBookLevel::from(l))
            .collect())
    }

    #[pyo3(signature = (magic=None, symbol=None, group=None, ticket=None))]
    fn positions<'py>(
        &self,
        py: Python<'py>,
        magic: Option<u64>,
        symbol: Option<&str>,
        group: Option<&str>,
        ticket: Option<u64>,
    ) -> PyResult<Py<PyAny>> {
        let list = py
            .detach(|| query_positions_filtered(&self.inner, magic, symbol, group, ticket))
            .map_err(to_py_err)?;
        let py_list = PyList::empty(py);
        for p in list {
            py_list.append(PyPosition::from(p))?;
        }
        Ok(py_list.into_any().unbind())
    }

    #[pyo3(signature = (magic=None, symbol=None, group=None, ticket=None))]
    fn pending_orders<'py>(
        &self,
        py: Python<'py>,
        magic: Option<u64>,
        symbol: Option<&str>,
        group: Option<&str>,
        ticket: Option<u64>,
    ) -> PyResult<Py<PyAny>> {
        let list = py
            .detach(|| query_orders_filtered(&self.inner, magic, symbol, group, ticket))
            .map_err(to_py_err)?;
        let py_list = PyList::empty(py);
        for w in list {
            py_list.append(PyWorkingOrder::from(w))?;
        }
        Ok(py_list.into_any().unbind())
    }

    /// Query completed deals (MT5 trade history) in `[from, to]` (UTC seconds), optionally
    /// filtered by magic, symbol, symbol group mask, deal ticket, or position id.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (from, to, magic=None, symbol=None, group=None, ticket=None, position=None))]
    fn deals<'py>(
        &self,
        py: Python<'py>,
        from: i64,
        to: i64,
        magic: Option<u64>,
        symbol: Option<&str>,
        group: Option<&str>,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> PyResult<Py<PyAny>> {
        let list = py
            .detach(|| {
                query_deals_filtered(
                    &self.inner,
                    from,
                    to,
                    magic,
                    symbol,
                    group,
                    ticket,
                    position,
                )
            })
            .map_err(to_py_err)?;
        let py_list = PyList::empty(py);
        for d in list {
            py_list.append(PyDeal::from(d))?;
        }
        Ok(py_list.into_any().unbind())
    }

    /// Query historical orders (filled, canceled, expired, or rejected) in `[from, to]`
    /// (UTC seconds), optionally filtered by symbol group mask, order ticket, or position id.
    #[pyo3(signature = (from, to, group=None, ticket=None, position=None))]
    fn history_orders<'py>(
        &self,
        py: Python<'py>,
        from: i64,
        to: i64,
        group: Option<&str>,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> PyResult<Py<PyAny>> {
        let list = py
            .detach(|| {
                query_history_orders_filtered(&self.inner, from, to, group, ticket, position)
            })
            .map_err(to_py_err)?;
        let py_list = PyList::empty(py);
        for h in list {
            py_list.append(PyHistoryOrder::from(h))?;
        }
        Ok(py_list.into_any().unbind())
    }

    /// Compute portfolio analytics (exposure, P&L, drawdown, win rate) from
    /// open positions and deal history in `[from, to]` (UTC seconds).
    ///
    /// Analytics use open positions plus completed deals including balance
    /// operations (deposits, withdrawals, commissions, swaps, fees).
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (from, to, magic=None, symbol=None, group=None, ticket=None, position=None))]
    fn portfolio_analytics<'py>(
        &self,
        py: Python<'py>,
        from: i64,
        to: i64,
        magic: Option<u64>,
        symbol: Option<&str>,
        group: Option<&str>,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> PyResult<Py<PyPortfolioAnalyticsReport>> {
        let positions = py
            .detach(|| query_positions_filtered(&self.inner, magic, symbol, group, ticket))
            .map_err(to_py_err)?;
        let deals = py
            .detach(|| {
                query_deals_filtered(
                    &self.inner,
                    from,
                    to,
                    magic,
                    symbol,
                    group,
                    ticket,
                    position,
                )
            })
            .map_err(to_py_err)?;
        let account = py.detach(|| self.inner.account_info()).map_err(to_py_err)?;

        let analytics = PortfolioAnalytics::new(positions, deals, account);
        let report = analytics.report();

        let exposure_by_symbol: PyResult<Vec<Py<PySymbolExposure>>> = report
            .exposure_by_symbol
            .into_iter()
            .map(|s| Py::new(py, PySymbolExposure::from(s)))
            .collect();
        let daily_pnl: PyResult<Vec<Py<PyDailyPnL>>> = report
            .daily_pnl
            .into_iter()
            .map(|d| Py::new(py, PyDailyPnL::from(d)))
            .collect();
        let drawdown = Py::new(py, PyDrawdown::from(report.drawdown))?;
        let win_rate = Py::new(py, PyWinRate::from(report.win_rate))?;

        let py_report = PyPortfolioAnalyticsReport {
            exposure_by_symbol: exposure_by_symbol?,
            daily_pnl: daily_pnl?,
            drawdown,
            realized_pnl: report.realized_pnl,
            unrealized_pnl: report.unrealized_pnl,
            total_pnl: report.total_pnl,
            win_rate,
        };
        Py::new(py, py_report)
    }

    /// Return the number of active pending orders.
    fn orders_total(&self, py: Python<'_>) -> PyResult<usize> {
        let list = py
            .detach(|| self.inner.pending_orders())
            .map_err(to_py_err)?;
        Ok(list.len())
    }

    /// Return the number of open positions.
    fn positions_total(&self, py: Python<'_>) -> PyResult<usize> {
        let list = py.detach(|| self.inner.positions()).map_err(to_py_err)?;
        Ok(list.len())
    }

    /// Return the number of completed deals in `[from, to]`.
    fn history_deals_total(&self, py: Python<'_>, from: i64, to: i64) -> PyResult<usize> {
        let list = py
            .detach(|| self.inner.deals(from, to))
            .map_err(to_py_err)?;
        Ok(list.len())
    }

    /// Return the number of historical orders in `[from, to]` (UTC seconds).
    fn history_orders_total(&self, py: Python<'_>, from: i64, to: i64) -> PyResult<u32> {
        py.detach(|| self.inner.history_orders_total(from, to))
            .map_err(to_py_err)
    }

    fn symbols_total(&self, py: Python<'_>) -> PyResult<u32> {
        py.detach(|| self.inner.symbols_total()).map_err(to_py_err)
    }

    fn symbols_page<'py>(&self, py: Python<'py>, page: u32, page_size: u32) -> PyResult<Py<PyAny>> {
        let list = py
            .detach(|| self.inner.symbols_page(page, page_size))
            .map_err(to_py_err)?;
        let py_list = PyList::empty(py);
        for s in list {
            py_list.append(PySymbolInfo::from(s))?;
        }
        Ok(py_list.into_any().unbind())
    }

    /// Query all symbols, optionally filtered by an MT5 group mask (e.g. `"*USD*,!*EUR*"`).
    #[pyo3(signature = (group=None))]
    fn symbols<'py>(&self, py: Python<'py>, group: Option<&str>) -> PyResult<Py<PyAny>> {
        let list = py
            .detach(|| query_symbols_filtered(&self.inner, group))
            .map_err(to_py_err)?;
        let py_list = PyList::empty(py);
        for s in list {
            py_list.append(PySymbolInfo::from(s))?;
        }
        Ok(py_list.into_any().unbind())
    }

    /// Alias for `symbols(group=...)`.
    #[pyo3(signature = (group=None))]
    fn symbols_get<'py>(&self, py: Python<'py>, group: Option<&str>) -> PyResult<Py<PyAny>> {
        self.symbols(py, group)
    }

    /// Return `(code, description)` of the most recent bridge error.
    fn last_error(&self) -> (i32, String) {
        errors::last_error()
    }

    fn symbol_select(&self, py: Python<'_>, symbol: &str, enable: bool) -> PyResult<()> {
        py.detach(|| self.inner.symbol_select(symbol, enable))
            .map_err(to_py_err)
    }

    fn calendar_events<'py>(&self, py: Python<'py>, from: u64, to: u64) -> PyResult<Py<PyAny>> {
        let list = py
            .detach(|| self.inner.calendar_events(from, to))
            .map_err(to_py_err)?;
        let py_list = PyList::empty(py);
        for c in list {
            py_list.append(PyCalendarEvent::from(c))?;
        }
        Ok(py_list.into_any().unbind())
    }

    fn calendar_countries<'py>(&self, py: Python<'py>) -> PyResult<Py<PyAny>> {
        let list = py
            .detach(|| self.inner.calendar_countries())
            .map_err(to_py_err)?;
        let py_list = PyList::empty(py);
        for c in list {
            py_list.append(c.as_str())?;
        }
        Ok(py_list.into_any().unbind())
    }
    fn subscribe_ticks(&self, py: Python<'_>, symbol: &str) -> PyResult<bool> {
        py.detach(|| self.inner.subscribe_ticks(symbol))
            .map_err(to_py_err)?;
        Ok(true)
    }
    fn unsubscribe_ticks(&self, py: Python<'_>, symbol: &str) -> PyResult<()> {
        py.detach(|| self.inner.unsubscribe_ticks(symbol))
            .map_err(to_py_err)
    }
    fn subscribe_trade(&self, py: Python<'_>) -> PyResult<bool> {
        py.detach(|| self.inner.subscribe_trade())
            .map_err(to_py_err)?;
        Ok(true)
    }
    fn unsubscribe_trade(&self, py: Python<'_>) -> PyResult<()> {
        py.detach(|| self.inner.unsubscribe_trade())
            .map_err(to_py_err)
    }
    fn subscribe_book(&self, py: Python<'_>, symbol: &str) -> PyResult<bool> {
        py.detach(|| self.inner.subscribe_book(symbol))
            .map_err(to_py_err)?;
        Ok(true)
    }
    fn unsubscribe_book(&self, py: Python<'_>, symbol: &str) -> PyResult<()> {
        py.detach(|| self.inner.unsubscribe_book(symbol))
            .map_err(to_py_err)
    }
    fn subscribe_bars(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
    ) -> PyResult<bool> {
        let tf = parse_timeframe(timeframe)?;
        py.detach(|| self.inner.subscribe_bars(symbol, tf))
            .map_err(to_py_err)?;
        Ok(true)
    }
    fn unsubscribe_bars(
        &self,
        py: Python<'_>,
        symbol: &str,
        timeframe: PyTimeframeArg,
    ) -> PyResult<()> {
        let tf = parse_timeframe(timeframe)?;
        py.detach(|| self.inner.unsubscribe_bars(symbol, tf))
            .map_err(to_py_err)
    }

    /// Subscribe to pushed ticks with a typed `TickSubscription` (`StreamMode.Latest` or `StreamMode.Lossless`).
    #[pyo3(signature = (symbol, mode=None))]
    fn tick_subscription(
        &self,
        py: Python<'_>,
        symbol: &str,
        mode: Option<streaming::StreamModeArg>,
    ) -> PyResult<streaming::PyTickSubscription> {
        let stream_mode = streaming::parse_stream_mode(mode)?;
        let sub = py
            .detach(|| self.inner.subscribe_ticks_with_mode(symbol, stream_mode))
            .map_err(to_py_err)?;
        Ok(streaming::PyTickSubscription {
            inner: Arc::new(tokio::sync::Mutex::new(sub)),
            symbol: symbol.trim().to_string(),
            mode: stream_mode.into(),
        })
    }

    /// Subscribe to pushed depth-of-market book events with a typed `BookSubscription`.
    fn book_subscription(
        &self,
        py: Python<'_>,
        symbol: &str,
    ) -> PyResult<streaming::PyBookSubscription> {
        let sub = py
            .detach(|| self.inner.subscribe_book(symbol))
            .map_err(to_py_err)?;
        Ok(streaming::PyBookSubscription {
            inner: Arc::new(tokio::sync::Mutex::new(sub)),
            symbol: symbol.trim().to_string(),
        })
    }

    /// Subscribe to pushed broker trade events with a typed `TradeSubscription`.
    fn trade_subscription(&self, py: Python<'_>) -> PyResult<streaming::PyTradeSubscription> {
        let sub = py
            .detach(|| self.inner.subscribe_trade())
            .map_err(to_py_err)?;
        Ok(streaming::PyTradeSubscription {
            inner: Arc::new(tokio::sync::Mutex::new(sub)),
        })
    }

    /// Start a polling `TickStream` with configurable interval, buffer size, and backpressure policy.
    #[pyo3(signature = (symbol, poll_interval_ms=50, buffer_size=1024, backpressure=None))]
    fn stream_ticks(
        &self,
        symbol: &str,
        poll_interval_ms: u64,
        buffer_size: usize,
        backpressure: Option<streaming::BackpressurePolicyArg>,
    ) -> PyResult<streaming::PyTickStream> {
        let policy = streaming::parse_backpressure_policy(backpressure)?;
        let rt = streaming::stream_runtime()?;
        let _guard = rt.enter();
        let cfg = mt5_bridge::StreamConfig {
            buffer_size: buffer_size.max(1),
            poll_interval: Duration::from_millis(poll_interval_ms.max(1)),
            backpressure: policy,
        };
        let rx = mt5_bridge::stream_ticks_with_config(Arc::clone(&self.inner), symbol, cfg);
        Ok(streaming::PyTickStream {
            rx: Arc::new(tokio::sync::Mutex::new(rx)),
        })
    }

    /// Start a polling `BarStream` for closed (and optionally incomplete) OHLCV bars.
    #[pyo3(signature = (symbol, timeframe, poll_interval_ms=1000, include_incomplete=false))]
    fn stream_bars(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        poll_interval_ms: u64,
        include_incomplete: bool,
    ) -> PyResult<streaming::PyBarStream> {
        let tf = parse_timeframe(timeframe)?;
        let rt = streaming::stream_runtime()?;
        let _guard = rt.enter();
        let rx = mt5_bridge::stream_bars(
            Arc::clone(&self.inner),
            symbol,
            tf,
            Duration::from_millis(poll_interval_ms.max(1)),
            include_incomplete,
        );
        Ok(streaming::PyBarStream {
            rx: Arc::new(tokio::sync::Mutex::new(rx)),
        })
    }
}
#[pyclass]
#[derive(Clone)]
pub struct AsyncClient {
    inner: Arc<Mt5Client>,
    runtime: Arc<SafeRuntime>,
    events_tx: broadcast::Sender<PyEvent>,
    /// Per-client Python callback slot. Keeping this on the client (instead of a
    /// process-global static) preserves callback isolation across terminals.
    event_callback: Arc<std::sync::Mutex<Option<Py<PyAny>>>>,
}
#[pymethods]
impl AsyncClient {
    /// Connect to MetaTrader 5 using the pipe authentication secret from
    /// `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE`, on a Tokio worker thread.
    #[new]
    fn new() -> PyResult<Self> {
        Self::connect_blocking(|| Mt5Client::connect_with_secret("").map_err(to_py_err))
    }

    /// Connect to MetaTrader 5 using a pipe authentication secret token.
    /// An empty token falls back to `MT5_PIPE_SECRET`, then `MT5_PIPE_SECRET_FILE`.
    #[classmethod]
    fn connect_with_secret(_cls: &Bound<'_, PyType>, secret: &str) -> PyResult<Self> {
        let secret = secret.to_string();
        Self::connect_blocking(move || Mt5Client::connect_with_secret(&secret).map_err(to_py_err))
    }

    /// Connect to MetaTrader 5 using account login, password/secret, and broker server.
    #[classmethod]
    fn connect(
        _cls: &Bound<'_, PyType>,
        login: i64,
        password: &str,
        server: &str,
    ) -> PyResult<Self> {
        let password = password.to_string();
        let server = server.to_string();
        Self::connect_blocking(move || {
            Mt5Client::connect(login, &password, &server).map_err(to_py_err)
        })
    }

    /// Connect directly to a specific Named Pipe on Windows.
    #[classmethod]
    #[pyo3(signature = (pipe_name, secret=None, login=0, password="", server=""))]
    fn connect_with_pipe(
        _cls: &Bound<'_, PyType>,
        pipe_name: &str,
        secret: Option<&str>,
        login: i64,
        password: &str,
        server: &str,
    ) -> PyResult<Self> {
        let pipe_name = pipe_name.to_string();
        let effective_password = secret.unwrap_or(password).to_string();
        let server = server.to_string();
        Self::connect_blocking(move || {
            connect_direct_pipe(&pipe_name, login, &effective_password, &server)
        })
    }

    fn is_alive(&self) -> bool {
        self.inner.is_alive()
    }

    fn pipe_name(&self) -> Option<String> {
        self.inner.pipe_name().map(str::to_string)
    }

    /// Query current account balance, equity, and margin information.
    async fn account_info(&self) -> PyResult<PyAccountInfo> {
        let inner = Arc::clone(&self.inner);
        let info = self.run_blocking(move || inner.account_info()).await?;
        Ok(PyAccountInfo::from(info))
    }

    /// Query MetaTrader 5 terminal status, capabilities, connectivity, and paths.
    async fn terminal_info(&self) -> PyResult<PyTerminalInfo> {
        let inner = Arc::clone(&self.inner);
        let info = self.run_blocking(move || inner.terminal_info()).await?;
        Ok(PyTerminalInfo::from(info))
    }

    /// Query MetaTrader 5 terminal and EA version information.
    async fn version(&self) -> PyResult<PyVersionInfo> {
        let inner = Arc::clone(&self.inner);
        let info = self.run_blocking(move || inner.version()).await?;
        Ok(PyVersionInfo::from(info))
    }

    /// Symbol properties (point size, tick value, tick size, lot limits, digits).
    async fn symbol_info(&self, symbol: &str) -> PyResult<PySymbolInfo> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let info = self
            .run_blocking(move || inner.symbol_info(&symbol))
            .await?;
        Ok(PySymbolInfo::from(info))
    }

    /// Query symbol specifications directly from MT5, bypassing the in-memory cache.
    async fn symbol_info_fresh(&self, symbol: &str) -> PyResult<PySymbolInfo> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let info = self
            .run_blocking(move || inner.symbol_info_fresh(&symbol))
            .await?;
        Ok(PySymbolInfo::from(info))
    }

    /// Clear all cached symbol specifications.
    fn clear_symbol_cache(&self) {
        self.inner.clear_symbol_cache();
    }

    /// Set the in-memory symbol cache TTL in seconds.
    fn set_symbol_cache_ttl(&self, ttl_secs: f64) -> PyResult<()> {
        let ttl = parse_ttl_secs(ttl_secs)?;
        self.inner.set_symbol_cache_ttl(ttl);
        Ok(())
    }

    /// Latest tick for a symbol.
    async fn symbol_tick(&self, symbol: &str) -> PyResult<PyTick> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tick = self
            .run_blocking(move || inner.symbol_tick(&symbol))
            .await?;
        Ok(PyTick::from(tick))
    }

    /// Fetch historical OHLCV bars for `symbol` on `timeframe` between `from` and `to` (UTC seconds).
    async fn copy_bars(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from: i64,
        to: i64,
    ) -> PyResult<Vec<PyBar>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let bars = self
            .run_blocking(move || inner.copy_bars(&symbol, tf, from, to))
            .await?;
        Ok(bars.into_iter().map(PyBar::from).collect())
    }

    /// Fetch raw historical rates (including `spread` and `real_volume`) within `[from, to]` (UTC seconds).
    async fn copy_rates(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from: i64,
        to: i64,
    ) -> PyResult<Vec<PyRate>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let rates = self
            .run_blocking(move || inner.copy_rates(&symbol, tf, from, to))
            .await?;
        Ok(rates.into_iter().map(PyRate::from).collect())
    }

    /// Fetch raw historical rates (including `spread` and `real_volume`) within `[from, to]` (UTC seconds).
    ///
    /// Alias matching the official MetaTrader 5 `copy_rates_range` name.
    async fn copy_rates_range(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from: i64,
        to: i64,
    ) -> PyResult<Vec<PyRate>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let rates = self
            .run_blocking(move || inner.copy_rates_range(&symbol, tf, from, to))
            .await?;
        Ok(rates.into_iter().map(PyRate::from).collect())
    }

    /// Fetch up to `count` historical rates ending at or before `date_from` (UTC seconds).
    async fn copy_rates_from(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        date_from: i64,
        count: usize,
    ) -> PyResult<Vec<PyRate>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let rates = self
            .run_blocking(move || inner.copy_rates_from(&symbol, tf, date_from, count))
            .await?;
        Ok(rates.into_iter().map(PyRate::from).collect())
    }

    /// Fetch up to `count` historical rates starting at bar index `start_pos` (`0` = current bar).
    async fn copy_rates_from_pos(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        start_pos: usize,
        count: usize,
    ) -> PyResult<Py<PyAny>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let rates = self
            .run_blocking(move || inner.copy_rates_from_pos(&symbol, tf, start_pos, count))
            .await?;
        Python::attach(|py| rates_to_numpy_or_columns(py, &rates))
    }

    /// Fetch up to `count` historical ticks starting from `date_from` (UTC seconds).
    #[pyo3(signature = (symbol, date_from, count, flags=3))]
    async fn copy_ticks_from(
        &self,
        symbol: &str,
        date_from: i64,
        count: usize,
        flags: u32,
    ) -> PyResult<Py<PyAny>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let parsed_flags = parse_copy_ticks_flags(flags)?;
        let ticks = self
            .run_blocking(move || inner.copy_ticks_from(&symbol, date_from, count, parsed_flags))
            .await?;
        Python::attach(|py| ticks_to_numpy_or_columns(py, &ticks))
    }

    /// Fetch historical ticks within `[date_from, date_to]` (UTC seconds).
    #[pyo3(signature = (symbol, date_from, date_to, flags=3))]
    async fn copy_ticks_range(
        &self,
        symbol: &str,
        date_from: i64,
        date_to: i64,
        flags: u32,
    ) -> PyResult<Py<PyAny>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let parsed_flags = parse_copy_ticks_flags(flags)?;
        let ticks = self
            .run_blocking(move || inner.copy_ticks_range(&symbol, date_from, date_to, parsed_flags))
            .await?;
        Python::attach(|py| ticks_to_numpy_or_columns(py, &ticks))
    }

    /// Fetch historical rates in chunks, bypassing the 1M-bar single-call limit.
    #[pyo3(signature = (symbol, timeframe, start, end, chunk_bars=2000))]
    async fn copy_rates_chunked(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        start: i64,
        end: i64,
        chunk_bars: usize,
    ) -> PyResult<Vec<PyRate>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let rates = self
            .run_blocking(move || inner.copy_rates_chunked(&symbol, tf, start, end, chunk_bars))
            .await?;
        Ok(rates.into_iter().map(PyRate::from).collect())
    }

    /// Fetch OHLCV bars as a NumPy structured array, or typed column arrays without NumPy.
    async fn copy_bars_np(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from: i64,
        to: i64,
    ) -> PyResult<Py<PyAny>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let bars = self
            .run_blocking(move || inner.copy_bars(&symbol, tf, from, to))
            .await?;
        Python::attach(|py| bars_to_numpy_or_columns(py, &bars))
    }

    /// Fetch rates as a NumPy structured array, or typed column arrays without NumPy.
    async fn copy_rates_np(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        from: i64,
        to: i64,
    ) -> PyResult<Py<PyAny>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let rates = self
            .run_blocking(move || inner.copy_rates(&symbol, tf, from, to))
            .await?;
        Python::attach(|py| rates_to_numpy_or_columns(py, &rates))
    }

    /// Fetch chunked rates as a NumPy structured array, or typed column arrays without NumPy.
    #[pyo3(signature = (symbol, timeframe, start, end, chunk_bars=2000))]
    async fn copy_rates_chunked_np(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        start: i64,
        end: i64,
        chunk_bars: usize,
    ) -> PyResult<Py<PyAny>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let rates = self
            .run_blocking(move || inner.copy_rates_chunked(&symbol, tf, start, end, chunk_bars))
            .await?;
        Python::attach(|py| rates_to_numpy_or_columns(py, &rates))
    }

    /// Fetch historical rates in chunks and return a `HistoryResult` with state and missing ranges.
    #[pyo3(signature = (symbol, timeframe, start, end, chunk_bars=2000))]
    async fn copy_rates_chunked_detailed(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        start: i64,
        end: i64,
        chunk_bars: usize,
    ) -> PyResult<PyHistoryResult> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let res = self
            .run_blocking(move || {
                inner.copy_rates_chunked_detailed(&symbol, tf, start, end, chunk_bars)
            })
            .await?;
        Ok(PyHistoryResult::from(res))
    }

    /// Fetch historical rates in chunks with optional cooperative `CancelToken`.
    #[pyo3(signature = (symbol, timeframe, start, end, chunk_bars=2000, cancel=None))]
    async fn copy_rates_chunked_cancellable(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        start: i64,
        end: i64,
        chunk_bars: usize,
        cancel: Option<PyCancelToken>,
    ) -> PyResult<PyHistoryResult> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let tf = parse_timeframe(timeframe)?;
        let cancel_flag = cancel.map(|c| c.flag);
        let res = self
            .run_blocking(move || {
                inner.copy_rates_chunked_cancellable(
                    &symbol,
                    tf,
                    start,
                    end,
                    chunk_bars,
                    cancel_flag.as_deref(),
                )
            })
            .await?;
        Ok(PyHistoryResult::from(res))
    }

    /// Heartbeat ping returning MT5 server time, monotonic microsecond counter, and protocol version.
    async fn ping(&self) -> PyResult<PyPingResult> {
        let inner = Arc::clone(&self.inner);
        let result = self.run_blocking(move || inner.ping()).await?;
        Ok(PyPingResult::from(result))
    }

    /// Bridge statistics snapshot.
    async fn stats(&self) -> PyResult<PyBridgeStats> {
        let inner = Arc::clone(&self.inner);
        let stats = self.run_blocking(move || inner.stats()).await?;
        Ok(PyBridgeStats::from(stats))
    }

    /// Raw, unguarded async order send directly to the MT5 terminal.
    ///
    /// Bypasses `OrderManager` idempotency/unknown-state gating and `RiskEngine`
    /// portfolio limits. Prefer `OrderManager.submit_order` for managed trading.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (symbol, order_type, volume, price, sl=0.0, tp=0.0, comment="", deviation=None, expiration=None, magic=None, client_order_id=None, type_filling=None, stop_limit=0.0, type_time=None, position=None, position_by=None, trade_action=None))]
    async fn order_send(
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
        magic: Option<u64>,
        client_order_id: Option<String>,
        type_filling: Option<PyFillingModeArg>,
        stop_limit: f64,
        type_time: Option<PyOrderTypeTimeArg>,
        position: Option<u64>,
        position_by: Option<u64>,
        trade_action: Option<PyTradeActionArg>,
    ) -> PyResult<PyTradeResult> {
        let inner = Arc::clone(&self.inner);
        let ot = parse_order_type(order_type)?;
        let filling = type_filling.map(parse_filling_mode).transpose()?;
        let time_policy = type_time.map(parse_type_time).transpose()?;
        let action_policy = trade_action.map(parse_trade_action).transpose()?;
        let symbol = symbol.to_string();
        let comment = comment.to_string();
        let result = self
            .run_blocking(move || {
                let req = OrderRequest {
                    symbol,
                    order_type: ot,
                    volume,
                    price,
                    stop_loss: sl,
                    take_profit: tp,
                    comment,
                    deviation,
                    expiration,
                    magic,
                    client_order_id,
                    stop_limit,
                    type_filling: filling,
                    type_time: time_policy,
                    position,
                    position_by,
                    trade_action: action_policy,
                };
                inner.order_send(&req)
            })
            .await?;
        Ok(PyTradeResult::from(result))
    }

    /// Submit a batch of orders in a single named-pipe round-trip.
    async fn order_send_batch(&self, requests: Vec<Py<PyAny>>) -> PyResult<Vec<PyTradeResult>> {
        let parsed = Python::attach(|py| {
            let bound: Vec<Bound<'_, PyAny>> =
                requests.iter().map(|r| r.bind(py).clone()).collect();
            parse_order_requests_list(&bound)
        })?;
        let inner = Arc::clone(&self.inner);
        let results = self
            .run_blocking(move || inner.order_send_batch(&parsed))
            .await?;
        Ok(results.into_iter().map(PyTradeResult::from).collect())
    }

    /// Close or partially close a position, or cancel a pending order, by ticket.
    #[pyo3(signature = (ticket, volume=None, deviation=None, magic=None))]
    async fn order_close(
        &self,
        ticket: u64,
        volume: Option<f64>,
        deviation: Option<u32>,
        magic: Option<u64>,
    ) -> PyResult<PyTradeResult> {
        let inner = Arc::clone(&self.inner);
        let result = self
            .run_blocking(move || close_order_sync(&inner, ticket, volume, deviation, magic))
            .await?;
        Ok(PyTradeResult::from(result))
    }

    /// Close position by ticket, verifying strategy magic ownership.
    async fn order_close_with_magic(&self, ticket: u64, magic: u64) -> PyResult<PyTradeResult> {
        let inner = Arc::clone(&self.inner);
        let result = self
            .run_blocking(move || inner.order_close_with_magic(ticket, magic))
            .await?;
        Ok(PyTradeResult::from(result))
    }

    /// Cancel an active pending order by ticket.
    async fn order_cancel(&self, ticket: u64) -> PyResult<PyTradeResult> {
        let inner = Arc::clone(&self.inner);
        let result = self
            .run_blocking(move || inner.order_cancel(ticket))
            .await?;
        Ok(PyTradeResult::from(result))
    }

    /// Close an open market position by ticket (optionally specifying volume, deviation, magic).
    #[pyo3(signature = (ticket, volume=None, deviation=None, magic=None))]
    async fn close_position(
        &self,
        ticket: u64,
        volume: Option<f64>,
        deviation: Option<u32>,
        magic: Option<u64>,
    ) -> PyResult<PyTradeResult> {
        self.order_close(ticket, volume, deviation, magic).await
    }

    /// Close an open market position by ticket, verifying strategy magic ownership.
    async fn close_position_with_magic(&self, ticket: u64, magic: u64) -> PyResult<PyTradeResult> {
        let inner = Arc::clone(&self.inner);
        let result = self
            .run_blocking(move || inner.close_position_with_magic(ticket, magic))
            .await?;
        Ok(PyTradeResult::from(result))
    }

    /// Modify Stop Loss and/or Take Profit of an open position or pending order.
    ///
    /// For pending orders, `price`, `expiration`, and `stoplimit` can also be changed.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (ticket, sl_mode, sl, tp_mode, tp, price_mode="keep", price=0.0, expiration_mode="keep", expiration=0.0, stoplimit_mode="keep", stoplimit=0.0))]
    async fn order_modify(
        &self,
        ticket: u64,
        sl_mode: &str,
        sl: f64,
        tp_mode: &str,
        tp: f64,
        price_mode: &str,
        price: f64,
        expiration_mode: &str,
        expiration: f64,
        stoplimit_mode: &str,
        stoplimit: f64,
    ) -> PyResult<PyTradeResult> {
        let stop_loss = parse_level(sl_mode, sl)?;
        let take_profit = parse_level(tp_mode, tp)?;
        let price_level = parse_level(price_mode, price)?;
        let expiration_level = parse_level(expiration_mode, expiration)?;
        let stoplimit_level = parse_level(stoplimit_mode, stoplimit)?;
        let inner = Arc::clone(&self.inner);
        let result = self
            .run_blocking(move || {
                inner.order_modify(
                    ticket,
                    stop_loss,
                    take_profit,
                    price_level,
                    expiration_level,
                    stoplimit_level,
                )
            })
            .await?;
        Ok(PyTradeResult::from(result))
    }

    /// Modify Stop Loss and/or Take Profit, verifying strategy magic ownership.
    ///
    /// For pending orders, `price`, `expiration`, and `stoplimit` can also be changed.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (ticket, magic, sl_level="keep", tp_level="keep", price_level="keep", expiration_level="keep", stoplimit_level="keep"))]
    async fn order_modify_with_magic(
        &self,
        ticket: u64,
        magic: u64,
        sl_level: &str,
        tp_level: &str,
        price_level: &str,
        expiration_level: &str,
        stoplimit_level: &str,
    ) -> PyResult<PyTradeResult> {
        let stop_loss = parse_level_str(sl_level)?;
        let take_profit = parse_level_str(tp_level)?;
        let price = parse_level_str(price_level)?;
        let expiration = parse_level_str(expiration_level)?;
        let stoplimit = parse_level_str(stoplimit_level)?;
        let inner = Arc::clone(&self.inner);
        let result = self
            .run_blocking(move || {
                inner.order_modify_with_magic(
                    ticket,
                    magic,
                    stop_loss,
                    take_profit,
                    price,
                    expiration,
                    stoplimit,
                )
            })
            .await?;
        Ok(PyTradeResult::from(result))
    }

    /// Calculate the margin required for a hypothetical market order.
    ///
    /// `action` accepts `"buy"`, `"sell"`, an [`OrderType`](mt5_bridge::OrderType)
    /// / `ORDER_TYPE_*` int, or an `mt5_bridge_py.constants.OrderType` value.
    /// Non-market order types (limits, stops, stop-limits) are rejected.
    async fn order_calc_margin(
        &self,
        action: PyOrderTypeArg,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> PyResult<f64> {
        let ot = parse_order_type(action)?;
        let side = TradeSide::from_order_type(ot).ok_or_else(|| {
            PyValueError::new_err(format!(
                "order_calc_margin requires a market order type (buy/sell), got {ot:?}"
            ))
        })?;
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let margin = self
            .run_blocking(move || inner.order_calc_margin(side, &symbol, volume, price))
            .await?;
        Ok(margin)
    }

    /// Calculate the profit of a hypothetical market order (`OrderCalcProfit`).
    ///
    /// `action` accepts `"buy"`, `"sell"`, an [`OrderType`](mt5_bridge::OrderType)
    /// / `ORDER_TYPE_*` int, or an `mt5_bridge_py.constants.OrderType` value.
    /// Non-market order types (limits, stops, stop-limits) are rejected.
    async fn order_calc_profit(
        &self,
        action: PyOrderTypeArg,
        symbol: &str,
        volume: f64,
        open_price: f64,
        close: f64,
    ) -> PyResult<f64> {
        let ot = parse_order_type(action)?;
        let side = TradeSide::from_order_type(ot).ok_or_else(|| {
            PyValueError::new_err(format!(
                "order_calc_profit requires a market order type (buy/sell), got {ot:?}"
            ))
        })?;
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let profit = self
            .run_blocking(move || inner.order_calc_profit(side, &symbol, volume, open_price, close))
            .await?;
        Ok(profit)
    }

    /// Dry-run a hypothetical market order against the terminal's pre-trade checks.
    ///
    /// `action` accepts `"buy"`, `"sell"`, an [`OrderType`](mt5_bridge::OrderType)
    /// / `ORDER_TYPE_*` int, or an `mt5_bridge_py.constants.OrderType` value.
    /// Non-market order types (limits, stops, stop-limits) are rejected.
    async fn order_check(
        &self,
        action: PyOrderTypeArg,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> PyResult<PyOrderCheckResult> {
        let ot = parse_order_type(action)?;
        let side = TradeSide::from_order_type(ot).ok_or_else(|| {
            PyValueError::new_err(format!(
                "order_check requires a market order type (buy/sell), got {ot:?}"
            ))
        })?;
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let result = self
            .run_blocking(move || inner.order_check(side, &symbol, volume, price))
            .await?;
        Ok(PyOrderCheckResult::from(result))
    }

    /// Calculate the lot size for a given risk percentage and stop distance.
    ///
    /// Pure client-side position sizing: risks `risk_percent` of `balance`
    /// against a stop `stop_distance` price units away on `symbol`. Returns
    /// the lot size rounded down to the nearest valid lot step (never
    /// exceeding the intended risk) and clamped to `[min_lot, max_lot]`.
    async fn calculate_lot_size(
        &self,
        symbol: &str,
        risk_percent: f64,
        stop_distance: f64,
        balance: f64,
    ) -> PyResult<f64> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let lot = self
            .run_blocking(move || {
                inner.calculate_lot_size(&symbol, risk_percent, stop_distance, balance)
            })
            .await?;
        Ok(lot)
    }

    /// Query the runtime kill switch status from the EA.
    ///
    /// Returns a `KillSwitchStatus` with the current state, the number of
    /// orders blocked since the EA started, and the latest reason string.
    async fn kill_switch_status(&self) -> PyResult<PyKillSwitchStatus> {
        let inner = Arc::clone(&self.inner);
        let status = self
            .run_blocking(move || inner.kill_switch_status())
            .await?;
        Ok(PyKillSwitchStatus::from(status))
    }

    /// Set the runtime kill switch state on the EA.
    ///
    /// `state` accepts a `KillSwitchState` value (`Disabled`, `Enabled`,
    /// `Tripped`). An optional `reason` string is recorded by the EA for auditing.
    async fn kill_switch_set(&self, state: Py<PyKillSwitchState>, reason: &str) -> PyResult<()> {
        let inner = Arc::clone(&self.inner);
        let reason = reason.to_string();
        self.run_blocking(move || {
            Python::attach(|py| {
                let state_ref = state.borrow(py);
                let ks = match *state_ref {
                    PyKillSwitchState::Disabled => KillSwitchState::Disabled,
                    PyKillSwitchState::Enabled => KillSwitchState::Enabled,
                    PyKillSwitchState::Tripped => KillSwitchState::Tripped,
                };
                inner.kill_switch_set(ks, &reason)
            })
        })
        .await
    }

    /// Query a one-shot DOM snapshot for a symbol.
    async fn book_get(&self, symbol: &str) -> PyResult<Vec<PyOrderBookLevel>> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        let snapshot: OrderBookSnapshot =
            self.run_blocking(move || inner.book_get(&symbol)).await?;
        let levels = snapshot
            .levels
            .into_iter()
            .map(|l: OrderBookLevel| PyOrderBookLevel::from(l))
            .collect();
        Ok(levels)
    }

    /// Query open positions, optionally filtered by magic, symbol, group mask, or ticket.
    #[pyo3(signature = (magic=None, symbol=None, group=None, ticket=None))]
    async fn positions(
        &self,
        magic: Option<u64>,
        symbol: Option<String>,
        group: Option<String>,
        ticket: Option<u64>,
    ) -> PyResult<Vec<PyPosition>> {
        let inner = Arc::clone(&self.inner);
        let list = self
            .run_blocking(move || {
                query_positions_filtered(&inner, magic, symbol.as_deref(), group.as_deref(), ticket)
            })
            .await?;
        Ok(list.into_iter().map(PyPosition::from).collect())
    }

    /// Query active pending orders, optionally filtered by magic, symbol, group mask, or ticket.
    #[pyo3(signature = (magic=None, symbol=None, group=None, ticket=None))]
    async fn pending_orders(
        &self,
        magic: Option<u64>,
        symbol: Option<String>,
        group: Option<String>,
        ticket: Option<u64>,
    ) -> PyResult<Vec<PyWorkingOrder>> {
        let inner = Arc::clone(&self.inner);
        let list = self
            .run_blocking(move || {
                query_orders_filtered(&inner, magic, symbol.as_deref(), group.as_deref(), ticket)
            })
            .await?;
        Ok(list.into_iter().map(PyWorkingOrder::from).collect())
    }

    /// Query completed deals (MT5 trade history) in `[from, to]` (UTC seconds), optionally
    /// filtered by magic, symbol, symbol group mask, deal ticket, or position id.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (from, to, magic=None, symbol=None, group=None, ticket=None, position=None))]
    async fn deals(
        &self,
        from: i64,
        to: i64,
        magic: Option<u64>,
        symbol: Option<String>,
        group: Option<String>,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> PyResult<Vec<PyDeal>> {
        let inner = Arc::clone(&self.inner);
        let list = self
            .run_blocking(move || {
                query_deals_filtered(
                    &inner,
                    from,
                    to,
                    magic,
                    symbol.as_deref(),
                    group.as_deref(),
                    ticket,
                    position,
                )
            })
            .await?;
        Ok(list.into_iter().map(PyDeal::from).collect())
    }

    /// Query historical orders (filled, canceled, expired, or rejected) in `[from, to]`
    /// (UTC seconds), optionally filtered by symbol group mask, order ticket, or position id.
    #[pyo3(signature = (from, to, group=None, ticket=None, position=None))]
    async fn history_orders(
        &self,
        from: i64,
        to: i64,
        group: Option<String>,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> PyResult<Vec<PyHistoryOrder>> {
        let inner = Arc::clone(&self.inner);
        let list = self
            .run_blocking(move || {
                query_history_orders_filtered(&inner, from, to, group.as_deref(), ticket, position)
            })
            .await?;
        Ok(list.into_iter().map(PyHistoryOrder::from).collect())
    }

    /// Return the number of active pending orders.
    async fn orders_total(&self) -> PyResult<usize> {
        let inner = Arc::clone(&self.inner);
        let list = self.run_blocking(move || inner.pending_orders()).await?;
        Ok(list.len())
    }

    /// Return the number of open positions.
    async fn positions_total(&self) -> PyResult<usize> {
        let inner = Arc::clone(&self.inner);
        let list = self.run_blocking(move || inner.positions()).await?;
        Ok(list.len())
    }

    /// Return the number of completed deals in `[from, to]`.
    async fn history_deals_total(&self, from: i64, to: i64) -> PyResult<usize> {
        let inner = Arc::clone(&self.inner);
        let list = self.run_blocking(move || inner.deals(from, to)).await?;
        Ok(list.len())
    }

    /// Return the number of historical orders in `[from, to]` (UTC seconds).
    async fn history_orders_total(&self, from: i64, to: i64) -> PyResult<u32> {
        let inner = Arc::clone(&self.inner);
        self.run_blocking(move || inner.history_orders_total(from, to))
            .await
    }

    /// Query the total number of symbols in MT5 Market Watch.
    async fn symbols_total(&self) -> PyResult<u32> {
        let inner = Arc::clone(&self.inner);
        self.run_blocking(move || inner.symbols_total()).await
    }

    /// Query a page of symbols from MT5 Market Watch.
    async fn symbols_page(&self, page: u32, page_size: u32) -> PyResult<Vec<PySymbolInfo>> {
        let inner = Arc::clone(&self.inner);
        let list = self
            .run_blocking(move || inner.symbols_page(page, page_size))
            .await?;
        Ok(list.into_iter().map(PySymbolInfo::from).collect())
    }

    /// Query all symbols, optionally filtered by an MT5 group mask (e.g. `"*USD*,!*EUR*"`).
    #[pyo3(signature = (group=None))]
    async fn symbols(&self, group: Option<String>) -> PyResult<Vec<PySymbolInfo>> {
        let inner = Arc::clone(&self.inner);
        let list = self
            .run_blocking(move || query_symbols_filtered(&inner, group.as_deref()))
            .await?;
        Ok(list.into_iter().map(PySymbolInfo::from).collect())
    }

    /// Alias for `symbols(group=...)`.
    #[pyo3(signature = (group=None))]
    async fn symbols_get(&self, group: Option<String>) -> PyResult<Vec<PySymbolInfo>> {
        self.symbols(group).await
    }

    /// Select or deselect a symbol in MT5 Market Watch.
    async fn symbol_select(&self, symbol: &str, enable: bool) -> PyResult<()> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.run_blocking(move || inner.symbol_select(&symbol, enable))
            .await
    }

    /// Query economic calendar events in `[from, to)` (UTC seconds).
    async fn calendar_events(&self, from: u64, to: u64) -> PyResult<Vec<PyCalendarEvent>> {
        let inner = Arc::clone(&self.inner);
        let list = self
            .run_blocking(move || inner.calendar_events(from, to))
            .await?;
        Ok(list.into_iter().map(PyCalendarEvent::from).collect())
    }

    /// Query countries that have economic calendar events.
    async fn calendar_countries(&self) -> PyResult<Vec<String>> {
        let inner = Arc::clone(&self.inner);
        self.run_blocking(move || inner.calendar_countries()).await
    }

    /// Subscribe to live tick events for `symbol`.
    async fn subscribe_ticks(&self, symbol: &str) -> PyResult<bool> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.run_blocking(move || inner.subscribe_ticks(&symbol).map(|_| true))
            .await
    }

    /// Unsubscribe from live tick events for `symbol`.
    async fn unsubscribe_ticks(&self, symbol: &str) -> PyResult<()> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.run_blocking(move || inner.unsubscribe_ticks(&symbol))
            .await
    }

    /// Subscribe to live trade events.
    async fn subscribe_trade(&self) -> PyResult<bool> {
        let inner = Arc::clone(&self.inner);
        self.run_blocking(move || inner.subscribe_trade().map(|_| true))
            .await
    }

    /// Unsubscribe from live trade events.
    async fn unsubscribe_trade(&self) -> PyResult<()> {
        let inner = Arc::clone(&self.inner);
        self.run_blocking(move || inner.unsubscribe_trade()).await
    }

    /// Subscribe to order book events for `symbol`.
    async fn subscribe_book(&self, symbol: &str) -> PyResult<bool> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.run_blocking(move || inner.subscribe_book(&symbol).map(|_| true))
            .await
    }

    /// Unsubscribe from order book events for `symbol`.
    async fn unsubscribe_book(&self, symbol: &str) -> PyResult<()> {
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.run_blocking(move || inner.unsubscribe_book(&symbol))
            .await
    }

    /// Subscribe to bar close events for `symbol` and `timeframe`.
    async fn subscribe_bars(&self, symbol: &str, timeframe: PyTimeframeArg) -> PyResult<bool> {
        let tf = parse_timeframe(timeframe)?;
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.run_blocking(move || inner.subscribe_bars(&symbol, tf).map(|_| true))
            .await
    }

    /// Unsubscribe from bar close events for `symbol` and `timeframe`.
    async fn unsubscribe_bars(&self, symbol: &str, timeframe: PyTimeframeArg) -> PyResult<()> {
        let tf = parse_timeframe(timeframe)?;
        let inner = Arc::clone(&self.inner);
        let symbol = symbol.to_string();
        self.run_blocking(move || inner.unsubscribe_bars(&symbol, tf))
            .await
    }

    /// Subscribe to pushed ticks with an `AsyncTickSubscription` (`StreamMode.Latest` or `StreamMode.Lossless`).
    #[pyo3(signature = (symbol, mode=None))]
    async fn tick_subscription(
        &self,
        symbol: &str,
        mode: Option<streaming::StreamModeArg>,
    ) -> PyResult<streaming::PyAsyncTickSubscription> {
        let stream_mode = streaming::parse_stream_mode(mode)?;
        let inner = Arc::clone(&self.inner);
        let sym = symbol.trim().to_string();
        let sym_ret = sym.clone();
        let sub = self
            .run_blocking(move || inner.subscribe_ticks_with_mode(&sym, stream_mode))
            .await?;
        Ok(streaming::PyAsyncTickSubscription {
            inner: Arc::new(tokio::sync::Mutex::new(sub)),
            runtime: Arc::clone(&self.runtime),
            symbol: sym_ret,
            mode: stream_mode.into(),
        })
    }

    /// Subscribe to pushed depth-of-market book events with an `AsyncBookSubscription`.
    async fn book_subscription(
        &self,
        symbol: &str,
    ) -> PyResult<streaming::PyAsyncBookSubscription> {
        let inner = Arc::clone(&self.inner);
        let sym = symbol.trim().to_string();
        let sym_ret = sym.clone();
        let sub = self
            .run_blocking(move || inner.subscribe_book(&sym))
            .await?;
        Ok(streaming::PyAsyncBookSubscription {
            inner: Arc::new(tokio::sync::Mutex::new(sub)),
            runtime: Arc::clone(&self.runtime),
            symbol: sym_ret,
        })
    }

    /// Subscribe to pushed broker trade events with an `AsyncTradeSubscription`.
    async fn trade_subscription(&self) -> PyResult<streaming::PyAsyncTradeSubscription> {
        let inner = Arc::clone(&self.inner);
        let sub = self.run_blocking(move || inner.subscribe_trade()).await?;
        Ok(streaming::PyAsyncTradeSubscription {
            inner: Arc::new(tokio::sync::Mutex::new(sub)),
            runtime: Arc::clone(&self.runtime),
        })
    }

    /// Start an async polling `AsyncTickStream`.
    #[pyo3(signature = (symbol, poll_interval_ms=50, buffer_size=1024, backpressure=None))]
    fn stream_ticks(
        &self,
        symbol: &str,
        poll_interval_ms: u64,
        buffer_size: usize,
        backpressure: Option<streaming::BackpressurePolicyArg>,
    ) -> PyResult<streaming::PyAsyncTickStream> {
        let policy = streaming::parse_backpressure_policy(backpressure)?;
        let _guard = self.runtime.enter();
        let cfg = mt5_bridge::StreamConfig {
            buffer_size: buffer_size.max(1),
            poll_interval: Duration::from_millis(poll_interval_ms.max(1)),
            backpressure: policy,
        };
        let rx = mt5_bridge::stream_ticks_with_config(Arc::clone(&self.inner), symbol, cfg);
        Ok(streaming::PyAsyncTickStream {
            rx: Arc::new(tokio::sync::Mutex::new(rx)),
            runtime: Arc::clone(&self.runtime),
        })
    }

    /// Start an async polling `AsyncBarStream`.
    #[pyo3(signature = (symbol, timeframe, poll_interval_ms=1000, include_incomplete=false))]
    fn stream_bars(
        &self,
        symbol: &str,
        timeframe: PyTimeframeArg,
        poll_interval_ms: u64,
        include_incomplete: bool,
    ) -> PyResult<streaming::PyAsyncBarStream> {
        let tf = parse_timeframe(timeframe)?;
        let _guard = self.runtime.enter();
        let rx = mt5_bridge::stream_bars(
            Arc::clone(&self.inner),
            symbol,
            tf,
            Duration::from_millis(poll_interval_ms.max(1)),
            include_incomplete,
        );
        Ok(streaming::PyAsyncBarStream {
            rx: Arc::new(tokio::sync::Mutex::new(rx)),
            runtime: Arc::clone(&self.runtime),
        })
    }

    /// Return `(code, description)` of the most recent bridge error.
    fn last_error(&self) -> (i32, String) {
        errors::last_error()
    }

    /// Disconnect and clean up.
    async fn shutdown(&mut self) -> PyResult<()> {
        let inner = Arc::clone(&self.inner);
        self.run_blocking(move || inner.shutdown()).await
    }

    /// Return an async event stream: `async for event in client.events(): ...`.
    /// Yields `PyEvent(event_type, payload)` for each streamed tick/bar/trade
    /// event delivered by the client's event pump.
    fn events(&self) -> PyResult<PyEventStream> {
        let rx = self.events_tx.subscribe();
        Ok(PyEventStream {
            rx: Arc::new(tokio::sync::Mutex::new(rx)),
        })
    }

    /// Register a Python callable `(event_type: int, payload: bytes) -> None`
    /// invoked by this client's event pump whenever a streamed event arrives.
    fn register_event_callback(&self, callback: Py<PyAny>) -> PyResult<c_int> {
        let Ok(mut guard) = self.event_callback.lock() else {
            return Err(PyRuntimeError::new_err("event callback lock poisoned"));
        };
        *guard = Some(callback);
        Ok(1)
    }

    /// Poll the client event queue for the next available event.
    ///
    /// Returns `(event_type, payload)` or `None` on timeout.
    fn poll_event(&self, py: Python<'_>, timeout_ms: u32) -> PyResult<Option<Py<PyEvent>>> {
        match self.inner.poll_event(timeout_ms).map_err(to_py_err)? {
            Some((event_type, payload)) => Ok(Some(
                PyEvent::new(event_type, payload)
                    .into_pyobject(py)?
                    .unbind(),
            )),
            None => Ok(None),
        }
    }

    /// Total events dropped by the bounded transport event queue due to overflow.
    fn events_dropped_total(&self) -> PyResult<u64> {
        Ok(self.inner.events_dropped_total())
    }

    /// Total orphaned events currently held by the client event queue.
    fn get_orphan_count(&self) -> PyResult<u64> {
        Ok(self.inner.get_orphan_count())
    }
}
impl AsyncClient {
    fn connect_blocking(
        f: impl FnOnce() -> Result<Mt5Client, PyErr> + Send + 'static,
    ) -> PyResult<Self> {
        let runtime = SafeRuntime::new(Runtime::new().map_err(|e| {
            PyRuntimeError::new_err(format!("failed to create Tokio runtime: {e}"))
        })?);
        let client = runtime
            .block_on(async { tokio::task::spawn_blocking(f).await })
            .map_err(|e| PyRuntimeError::new_err(format!("async task join error: {e}")))??;
        Ok(Self::from_arc(Arc::new(client), runtime))
    }

    fn from_arc(inner: Arc<Mt5Client>, runtime: Arc<SafeRuntime>) -> Self {
        let (events_tx, _) = broadcast::channel(1024);
        let event_callback: Arc<std::sync::Mutex<Option<Py<PyAny>>>> =
            Arc::new(std::sync::Mutex::new(None));
        // The pump only holds a weak reference to the callback slot so the
        // `Py<PyAny>` is dropped on a Python thread (with the GIL held) when the
        // `AsyncClient` is released, never on a Tokio worker.
        let callback_slot = Arc::downgrade(&event_callback);
        let client_arc = Arc::clone(&inner);
        let tx = events_tx.clone();
        runtime.spawn(async move {
            loop {
                let inner_poll = Arc::clone(&client_arc);
                let tx = tx.clone();
                if let Ok(Ok(Some((event_type, payload)))) =
                    tokio::task::spawn_blocking(move || inner_poll.poll_event(100)).await
                {
                    if let Some(slot) = callback_slot.upgrade() {
                        let callback = pyo3::Python::try_attach(|py| {
                            slot.lock()
                                .ok()
                                .and_then(|guard| guard.as_ref().map(|cb| cb.clone_ref(py)))
                        })
                        .flatten();
                        if let Some(cb) = callback {
                            let _ = pyo3::Python::try_attach(|py| {
                                let args = (event_type, PyBytes::new(py, &payload));
                                let _ = cb.call1(py, args);
                            });
                        }
                    }
                    let _ = tx.send(PyEvent::new(event_type, payload));
                }
                if !client_arc.is_alive() {
                    break;
                }
            }
        });
        Self {
            inner,
            runtime,
            events_tx,
            event_callback,
        }
    }

    /// Run a blocking `Mt5Client` call on Tokio's `spawn_blocking` pool and
    /// await completion without blocking the Python asyncio event loop.
    async fn run_blocking<T: Send + 'static>(
        &self,
        f: impl FnOnce() -> Result<T, Mt5Error> + Send + 'static,
    ) -> Result<T, PyErr> {
        run_on_runtime(&self.runtime, move || f().map_err(to_py_err)).await
    }
}
async fn run_on_runtime<T: Send + 'static>(
    runtime: &Runtime,
    f: impl FnOnce() -> Result<T, PyErr> + Send + 'static,
) -> Result<T, PyErr> {
    runtime
        .spawn_blocking(f)
        .await
        .map_err(|e| PyRuntimeError::new_err(format!("async task join error: {e}")))?
}

/// Async event stream returned by [`AsyncClient::events`]. Supports
/// `async for event in client.events(): ...`.
#[pyclass]
pub struct PyEventStream {
    rx: Arc<tokio::sync::Mutex<broadcast::Receiver<PyEvent>>>,
}
#[pymethods]
impl PyEventStream {
    fn __aiter__(slf: PyRef<'_, Self>) -> PyResult<PyRef<'_, Self>> {
        Ok(slf)
    }

    fn __anext__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let rx = Arc::clone(&self.rx);
        let coroutine = pyo3::impl_::coroutine::new_coroutine(
            pyo3::intern!(py, "__anext__"),
            None,
            None,
            async move {
                let assume_attached =
                    unsafe { pyo3::impl_::coroutine::AssumeAttachedInCoroutine::new() };
                let event = {
                    let mut guard = rx.lock().await;
                    match guard.recv().await {
                        Ok(event) => Some(event),
                        Err(broadcast::error::RecvError::Lagged(skipped)) => {
                            return Err(stream_err_to_py(StreamError::Lagged { skipped }));
                        }
                        Err(broadcast::error::RecvError::Closed) => None,
                    }
                };
                let py = assume_attached.py();
                match event {
                    Some(event) => Ok(Py::new(py, event)?.into_any()),
                    None => Err(pyo3::exceptions::PyStopAsyncIteration::new_err(())),
                }
            },
        );
        Ok(Py::new(py, coroutine)?.into_any())
    }
}

fn parse_ttl_secs(ttl_secs: f64) -> PyResult<Duration> {
    if !ttl_secs.is_finite() || ttl_secs < 0.0 {
        return Err(PyValueError::new_err(format!(
            "invalid cache TTL {ttl_secs}: must be finite and >= 0"
        )));
    }
    Ok(Duration::from_secs_f64(ttl_secs))
}

fn close_order_sync(
    inner: &Mt5Client,
    ticket: u64,
    volume: Option<f64>,
    deviation: Option<u32>,
    magic: Option<u64>,
) -> mt5_bridge::error::Result<TradeResult> {
    // Resolve magic: when not specified for a partial close (volume/deviation),
    // look up the position's magic instead of defaulting to 0, which could
    // mismatch the position's strategy magic and cause ownership rejection.
    let resolved_magic = if let Some(m) = magic {
        m
    } else if volume.is_some() || deviation.is_some() {
        let positions = inner.positions()?;
        positions
            .iter()
            .find(|p| p.ticket == ticket)
            .map(|p| p.magic)
            .unwrap_or(0)
    } else {
        0 // unused when neither volume nor deviation (order_close below ignores magic)
    };
    if let Some(vol) = volume {
        if !vol.is_finite() || vol <= 0.0 {
            return Err(Mt5Error::Other(format!(
                "Invalid close volume {vol}: volume must be finite and > 0"
            )));
        }
        return inner.order_close_with_deviation(
            ticket,
            resolved_magic,
            deviation.unwrap_or(20),
            vol,
        );
    }
    if let Some(dev) = deviation {
        return inner.order_close_with_deviation(ticket, resolved_magic, dev, 0.0);
    }
    match magic {
        Some(m) => inner.order_close_with_magic(ticket, m),
        None => inner.order_close(ticket),
    }
}

fn query_positions_filtered(
    inner: &Mt5Client,
    magic: Option<u64>,
    symbol: Option<&str>,
    group: Option<&str>,
    ticket: Option<u64>,
) -> mt5_bridge::error::Result<Vec<mt5_bridge::types::Position>> {
    let mut list = inner.positions_filtered(magic, symbol)?;
    if let Some(t) = ticket {
        list.retain(|p| p.ticket == t);
    }
    if let Some(mask) = group {
        list.retain(|p| matches_group_mask(&p.symbol, mask));
    }
    Ok(list)
}

fn query_orders_filtered(
    inner: &Mt5Client,
    magic: Option<u64>,
    symbol: Option<&str>,
    group: Option<&str>,
    ticket: Option<u64>,
) -> mt5_bridge::error::Result<Vec<mt5_bridge::types::WorkingOrder>> {
    let mut list = inner.pending_orders_filtered(magic, symbol)?;
    if let Some(t) = ticket {
        list.retain(|w| w.ticket == t);
    }
    if let Some(mask) = group {
        list.retain(|w| matches_group_mask(&w.symbol, mask));
    }
    Ok(list)
}

#[allow(clippy::too_many_arguments)]
fn query_deals_filtered(
    inner: &Mt5Client,
    from: i64,
    to: i64,
    magic: Option<u64>,
    symbol: Option<&str>,
    group: Option<&str>,
    ticket: Option<u64>,
    position: Option<u64>,
) -> mt5_bridge::error::Result<Vec<Deal>> {
    let mut list = inner.history_deals_filtered(from, to, magic, symbol, ticket, position)?;
    if let Some(mask) = group {
        list.retain(|d| matches_group_mask(&d.symbol, mask));
    }
    Ok(list)
}

fn query_history_orders_filtered(
    inner: &Mt5Client,
    from: i64,
    to: i64,
    group: Option<&str>,
    ticket: Option<u64>,
    position: Option<u64>,
) -> mt5_bridge::error::Result<Vec<HistoryOrder>> {
    let mut list = inner.history_orders_filtered(from, to, ticket, position)?;
    if let Some(mask) = group {
        list.retain(|h| matches_group_mask(&h.symbol, mask));
    }
    Ok(list)
}

fn query_symbols_filtered(
    inner: &Mt5Client,
    group: Option<&str>,
) -> mt5_bridge::error::Result<Vec<SymbolInfo>> {
    match group {
        Some(mask) => inner.symbols_filtered(|s| matches_group_mask(&s.name, mask)),
        None => inner.symbols(),
    }
}

/// Match an MT5 comma-separated group mask such as `"*USD*,!*EUR*"`.
fn matches_group_mask(value: &str, mask: &str) -> bool {
    let mut has_positive = false;
    let mut matched_positive = false;

    for raw in mask.split(',') {
        let pat = raw.trim();
        if pat.is_empty() {
            continue;
        }
        if let Some(neg) = pat.strip_prefix('!') {
            if wildcard_match(neg.trim(), value) {
                return false;
            }
        } else {
            has_positive = true;
            if wildcard_match(pat, value) {
                matched_positive = true;
            }
        }
    }

    !has_positive || matched_positive
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<u8> = pattern.bytes().map(|b| b.to_ascii_uppercase()).collect();
    let t: Vec<u8> = text.bytes().map(|b| b.to_ascii_uppercase()).collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

pub(crate) fn parse_level(mode: &str, price: f64) -> PyResult<Level> {
    match mode {
        "keep" => Ok(Level::Keep),
        "clear" => Ok(Level::Clear),
        "set" => Ok(Level::Set(price)),
        _ => Err(PyValueError::new_err(format!(
            "unknown level mode: {mode} (expected 'keep', 'clear', or 'set')"
        ))),
    }
}

fn parse_level_str(s: &str) -> PyResult<Level> {
    match s {
        "keep" => Ok(Level::Keep),
        "clear" => Ok(Level::Clear),
        s if s.starts_with("set:") => {
            let v: f64 = s[4..]
                .parse()
                .map_err(|_| PyValueError::new_err(format!("invalid level value: {s}")))?;
            Ok(Level::Set(v))
        }
        _ => Err(PyValueError::new_err(format!(
            "invalid level: {s} (expected 'keep', 'clear', or 'set:<price>')"
        ))),
    }
}

fn connect_direct_pipe(
    pipe_name: &str,
    login: i64,
    password: &str,
    server: &str,
) -> PyResult<Mt5Client> {
    #[cfg(windows)]
    {
        Mt5Client::connect_with_pipe(pipe_name, login, password, server).map_err(to_py_err)
    }
    #[cfg(not(windows))]
    {
        let _ = (pipe_name, login, password, server);
        Err(PyRuntimeError::new_err(
            "Named Pipe transport is only supported on Windows",
        ))
    }
}

#[pyclass(name = "TerminalConfig")]
#[derive(Clone)]
pub struct PyTerminalConfig {
    inner: TerminalConfig,
}

#[pymethods]
impl PyTerminalConfig {
    #[new]
    #[pyo3(signature = (id, pipe_name="mt5bridge", secret=None, login=0, password="", server=""))]
    fn new(
        id: &str,
        pipe_name: &str,
        secret: Option<&str>,
        login: i64,
        password: &str,
        server: &str,
    ) -> Self {
        let mut config =
            TerminalConfig::new(id, pipe_name).with_credentials(login, password, server);
        if let Some(s) = secret {
            config = config.with_secret(s);
        }
        Self { inner: config }
    }

    #[getter]
    fn id(&self) -> &str {
        &self.inner.id
    }

    #[getter]
    fn pipe_name(&self) -> &str {
        &self.inner.pipe_name
    }

    #[getter]
    fn login(&self) -> i64 {
        self.inner.login
    }

    #[getter]
    fn server(&self) -> &str {
        &self.inner.server
    }

    fn __repr__(&self) -> String {
        format!(
            "TerminalConfig(id={:?}, pipe_name={:?}, login={}, server={:?})",
            self.inner.id, self.inner.pipe_name, self.inner.login, self.inner.server
        )
    }
}

#[pyclass(name = "TerminalStatus")]
#[derive(Clone)]
pub struct PyTerminalStatus {
    #[pyo3(get)]
    pub id: String,
    #[pyo3(get)]
    pub pipe_name: String,
    #[pyo3(get)]
    pub alive: bool,
    #[pyo3(get)]
    pub connected_at_unix: i64,
}

impl From<TerminalStatus> for PyTerminalStatus {
    fn from(s: TerminalStatus) -> Self {
        Self {
            id: s.id,
            pipe_name: s.pipe_name,
            alive: s.alive,
            connected_at_unix: s.connected_at_unix,
        }
    }
}

#[pymethods]
impl PyTerminalStatus {
    fn __repr__(&self) -> String {
        format!(
            "TerminalStatus(id={:?}, pipe_name={:?}, alive={}, connected_at_unix={})",
            self.id, self.pipe_name, self.alive, self.connected_at_unix
        )
    }
}

#[pyclass(name = "TerminalHandle")]
#[derive(Clone)]
pub struct PyTerminalHandle {
    inner: TerminalHandle,
}

#[pymethods]
impl PyTerminalHandle {
    #[getter]
    fn id(&self) -> &str {
        self.inner.id()
    }

    #[getter]
    fn pipe_name(&self) -> &str {
        self.inner.pipe_name()
    }

    #[getter]
    fn connected_at_unix(&self) -> i64 {
        self.inner.connected_at_unix()
    }

    fn is_alive(&self) -> bool {
        self.inner.is_alive()
    }

    fn status(&self) -> PyTerminalStatus {
        PyTerminalStatus::from(self.inner.status())
    }

    fn client(&self) -> Client {
        Client {
            inner: Arc::clone(self.inner.client()),
        }
    }

    fn __getattr__(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        let client_obj = self.client().into_pyobject(py)?;
        Ok(client_obj.getattr(name)?.unbind())
    }

    fn __dir__(&self, py: Python<'_>) -> PyResult<Vec<String>> {
        let mut names: Vec<String> = vec![
            "id".to_string(),
            "pipe_name".to_string(),
            "connected_at_unix".to_string(),
            "is_alive".to_string(),
            "status".to_string(),
            "client".to_string(),
        ];
        let client_dir = self.client().into_pyobject(py)?.dir()?;
        for item in client_dir.iter() {
            let s: String = item.extract()?;
            if !s.starts_with("__") && !names.contains(&s) {
                names.push(s);
            }
        }
        names.sort();
        Ok(names)
    }

    fn __repr__(&self) -> String {
        format!(
            "TerminalHandle(id={:?}, pipe_name={:?}, alive={})",
            self.inner.id(),
            self.inner.pipe_name(),
            self.inner.is_alive()
        )
    }
}
#[pyclass(name = "AsyncTerminalHandle")]
#[derive(Clone)]
pub struct PyAsyncTerminalHandle {
    inner: TerminalHandle,
    async_client: AsyncClient,
}
#[pymethods]
impl PyAsyncTerminalHandle {
    #[getter]
    fn id(&self) -> &str {
        self.inner.id()
    }

    #[getter]
    fn pipe_name(&self) -> &str {
        self.inner.pipe_name()
    }

    #[getter]
    fn connected_at_unix(&self) -> i64 {
        self.inner.connected_at_unix()
    }

    fn is_alive(&self) -> bool {
        self.inner.is_alive()
    }

    fn status(&self) -> PyTerminalStatus {
        PyTerminalStatus::from(self.inner.status())
    }

    fn client(&self) -> AsyncClient {
        self.async_client.clone()
    }

    fn __getattr__(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        let client_obj = self.async_client.clone().into_pyobject(py)?;
        Ok(client_obj.getattr(name)?.unbind())
    }

    fn __dir__(&self, py: Python<'_>) -> PyResult<Vec<String>> {
        let mut names: Vec<String> = vec![
            "id".to_string(),
            "pipe_name".to_string(),
            "connected_at_unix".to_string(),
            "is_alive".to_string(),
            "status".to_string(),
            "client".to_string(),
        ];
        let client_dir = self.async_client.clone().into_pyobject(py)?.dir()?;
        for item in client_dir.iter() {
            let s: String = item.extract()?;
            if !s.starts_with("__") && !names.contains(&s) {
                names.push(s);
            }
        }
        names.sort();
        Ok(names)
    }

    fn __repr__(&self) -> String {
        format!(
            "AsyncTerminalHandle(id={:?}, pipe_name={:?}, alive={})",
            self.inner.id(),
            self.inner.pipe_name(),
            self.inner.is_alive()
        )
    }
}

#[pyclass(name = "Mt5Manager")]
#[derive(Clone)]
pub struct PyMt5Manager {
    inner: Arc<Mt5Manager>,
    runtime: Arc<SafeRuntime>,
}

fn build_terminal_config(
    id: &str,
    pipe_name: &str,
    secret: Option<&str>,
    login: i64,
    password: &str,
    server: &str,
) -> TerminalConfig {
    let mut config = TerminalConfig::new(id, pipe_name).with_credentials(login, password, server);
    if let Some(s) = secret {
        config = config.with_secret(s);
    }
    config
}

fn connect_manager_sync(manager: &Mt5Manager, config: TerminalConfig) -> PyResult<TerminalHandle> {
    #[cfg(windows)]
    {
        manager.connect(config).map_err(to_py_err)
    }
    #[cfg(not(windows))]
    {
        let _ = (manager, config);
        Err(PyRuntimeError::new_err(
            "Named Pipe transport is only supported on Windows",
        ))
    }
}

#[pymethods]
impl PyMt5Manager {
    #[new]
    fn new() -> PyResult<Self> {
        let runtime = SafeRuntime::new(Runtime::new().map_err(|e| {
            PyRuntimeError::new_err(format!("failed to create Tokio runtime: {e}"))
        })?);
        Ok(Self {
            inner: Arc::new(Mt5Manager::new()),
            runtime,
        })
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (id, pipe_name="mt5bridge", secret=None, login=0, password="", server=""))]
    fn connect(
        &self,
        py: Python<'_>,
        id: &str,
        pipe_name: &str,
        secret: Option<&str>,
        login: i64,
        password: &str,
        server: &str,
    ) -> PyResult<PyTerminalHandle> {
        let config = build_terminal_config(id, pipe_name, secret, login, password, server);
        let handle = py.detach(|| connect_manager_sync(&self.inner, config))?;
        Ok(PyTerminalHandle { inner: handle })
    }

    /// Connect a terminal using a [`TerminalConfig`].
    ///
    /// Alias of `connect_with_config`; matches the Rust `Mt5Manager::connect`
    /// naming.
    fn connect_config(
        &self,
        py: Python<'_>,
        config: &PyTerminalConfig,
    ) -> PyResult<PyTerminalHandle> {
        self.connect_with_config(py, config)
    }

    fn connect_with_config(
        &self,
        py: Python<'_>,
        config: &PyTerminalConfig,
    ) -> PyResult<PyTerminalHandle> {
        let cfg = config.inner.clone();
        let handle = py.detach(|| connect_manager_sync(&self.inner, cfg))?;
        Ok(PyTerminalHandle { inner: handle })
    }

    fn get(&self, id: &str) -> Option<PyTerminalHandle> {
        self.inner.get(id).map(|inner| PyTerminalHandle { inner })
    }

    fn list(&self) -> Vec<String> {
        self.inner.list()
    }

    fn statuses(&self) -> Vec<PyTerminalStatus> {
        self.inner
            .statuses()
            .into_iter()
            .map(PyTerminalStatus::from)
            .collect()
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }

    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    fn disconnect(&self, py: Python<'_>, id: &str) -> PyResult<bool> {
        py.detach(|| self.inner.disconnect(id)).map_err(to_py_err)
    }

    fn disconnect_all(&self, py: Python<'_>) -> PyResult<usize> {
        py.detach(|| self.inner.disconnect_all()).map_err(to_py_err)
    }

    fn __repr__(&self) -> String {
        format!("Mt5Manager(terminals={})", self.inner.len())
    }
}
#[pymethods]
impl PyMt5Manager {
    #[pyo3(signature = (id, pipe_name="mt5bridge", secret=None, login=0, password="", server=""))]
    async fn connect_async(
        &self,
        id: &str,
        pipe_name: &str,
        secret: Option<&str>,
        login: i64,
        password: &str,
        server: &str,
    ) -> PyResult<PyAsyncTerminalHandle> {
        let config = build_terminal_config(id, pipe_name, secret, login, password, server);
        self.connect_config_async_impl(config).await
    }

    /// Async alias of `connect_with_config_async`; matches the Rust
    /// `Mt5Manager::connect_async` naming.
    async fn connect_config_async(
        &self,
        config: &PyTerminalConfig,
    ) -> PyResult<PyAsyncTerminalHandle> {
        self.connect_with_config_async(config).await
    }

    async fn connect_with_config_async(
        &self,
        config: &PyTerminalConfig,
    ) -> PyResult<PyAsyncTerminalHandle> {
        self.connect_config_async_impl(config.inner.clone()).await
    }

    fn get_async(&self, id: &str) -> Option<PyAsyncTerminalHandle> {
        self.inner.get(id).map(|inner| {
            let async_client =
                AsyncClient::from_arc(Arc::clone(inner.client()), Arc::clone(&self.runtime));
            PyAsyncTerminalHandle {
                inner,
                async_client,
            }
        })
    }

    async fn disconnect_async(&self, id: &str) -> PyResult<bool> {
        let inner = Arc::clone(&self.inner);
        let id = id.to_string();
        run_on_runtime(&self.runtime, move || {
            inner.disconnect(&id).map_err(to_py_err)
        })
        .await
    }

    async fn disconnect_all_async(&self) -> PyResult<usize> {
        let inner = Arc::clone(&self.inner);
        run_on_runtime(&self.runtime, move || {
            inner.disconnect_all().map_err(to_py_err)
        })
        .await
    }
}
impl PyMt5Manager {
    async fn connect_config_async_impl(
        &self,
        config: TerminalConfig,
    ) -> PyResult<PyAsyncTerminalHandle> {
        let inner = Arc::clone(&self.inner);
        let handle =
            run_on_runtime(&self.runtime, move || connect_manager_sync(&inner, config)).await?;
        let async_client =
            AsyncClient::from_arc(Arc::clone(handle.client()), Arc::clone(&self.runtime));
        Ok(PyAsyncTerminalHandle {
            inner: handle,
            async_client,
        })
    }
}
#[cfg(feature = "testing")]
fn build_fake_config(
    balance: f64,
    equity: f64,
    currency: &str,
    reject_retcode: Option<u32>,
    disconnect_on_order_send: bool,
    execute_before_disconnect: bool,
    order_delay_ms: u64,
) -> mt5_bridge::testing::FakeEaConfig {
    mt5_bridge::testing::FakeEaConfig {
        balance,
        equity,
        currency: currency.to_string(),
        reject_retcode,
        disconnect_on_order_send,
        execute_before_disconnect,
        order_delay_ms,
        ..Default::default()
    }
}
#[cfg(feature = "testing")]
#[pyfunction]
#[pyo3(signature = (
    balance=10000.0,
    equity=10000.0,
    currency="USD",
    reject_retcode=None,
    disconnect_on_order_send=false,
    execute_before_disconnect=false,
    order_delay_ms=0
))]
#[allow(clippy::too_many_arguments)]
fn connect_fake(
    py: Python<'_>,
    balance: f64,
    equity: f64,
    currency: &str,
    reject_retcode: Option<u32>,
    disconnect_on_order_send: bool,
    execute_before_disconnect: bool,
    order_delay_ms: u64,
) -> PyResult<Client> {
    let cfg = build_fake_config(
        balance,
        equity,
        currency,
        reject_retcode,
        disconnect_on_order_send,
        execute_before_disconnect,
        order_delay_ms,
    );
    let client = py
        .detach(|| mt5_bridge::testing::FakeEaServer::connect(cfg))
        .map_err(to_py_err)?;
    Ok(Client {
        inner: Arc::new(client),
    })
}
#[cfg(feature = "testing")]
#[pyfunction]
#[pyo3(signature = (
    balance=10000.0,
    equity=10000.0,
    currency="USD",
    reject_retcode=None,
    disconnect_on_order_send=false,
    execute_before_disconnect=false,
    order_delay_ms=0
))]
fn connect_fake_async(
    balance: f64,
    equity: f64,
    currency: &str,
    reject_retcode: Option<u32>,
    disconnect_on_order_send: bool,
    execute_before_disconnect: bool,
    order_delay_ms: u64,
) -> PyResult<AsyncClient> {
    let cfg = build_fake_config(
        balance,
        equity,
        currency,
        reject_retcode,
        disconnect_on_order_send,
        execute_before_disconnect,
        order_delay_ms,
    );
    AsyncClient::connect_blocking(move || {
        mt5_bridge::testing::FakeEaServer::connect(cfg).map_err(to_py_err)
    })
}
#[cfg(feature = "testing")]
#[pyfunction]
#[pyo3(signature = (
    *,
    balance=10000.0,
    equity=10000.0,
    currency="USD",
    reject_retcode=None,
    disconnect_on_order_send=false,
    execute_before_disconnect=false,
    order_delay_ms=0,
    strategy_magic=mt5_bridge::EA_DEFAULT_MAGIC,
    initial_backoff_ms=100,
    max_backoff_ms=10000,
    backoff_factor=2.0,
    max_reconnect_attempts=None,
    config=None,
))]
#[allow(clippy::too_many_arguments)]
fn connect_fake_reconnecting(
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
    config: Option<session_gateway::PySessionConfig>,
) -> PyResult<session_gateway::PyReconnectingClient> {
    session_gateway::PyReconnectingClient::connect_fake_with_config(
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

/// Convert a list of [`PyRate`] objects into a PyArrow `Table`.
#[pyfunction]
fn rates_to_arrow(py: Python<'_>, rates: Bound<'_, PyList>) -> PyResult<Py<PyAny>> {
    let items: PyResult<Vec<PyRate>> = rates
        .iter()
        .map(|item| {
            let item = item.extract::<Py<PyRate>>()?;
            let borrowed = item.borrow(py);
            Ok(*borrowed)
        })
        .collect();
    arrow_out::rates_to_arrow_table(py, &items?)
}

/// Register the `testing` submodule (`connect_fake`, `connect_fake_async`,
/// `connect_fake_reconnecting`). Only compiled with the `testing` feature.
#[cfg(feature = "testing")]
fn register_testing_mod(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let testing_mod = PyModule::new(m.py(), "testing")?;
    testing_mod.add_function(wrap_pyfunction!(connect_fake, &testing_mod)?)?;
    testing_mod.add_function(wrap_pyfunction!(connect_fake_async, &testing_mod)?)?;
    testing_mod.add_function(wrap_pyfunction!(connect_fake_reconnecting, &testing_mod)?)?;
    m.add_submodule(&testing_mod)?;
    Ok(())
}

/// Convert a list of [`PyTick`] objects into a PyArrow `Table`.
#[pyfunction]
fn ticks_to_arrow(py: Python<'_>, ticks: Bound<'_, PyList>) -> PyResult<Py<PyAny>> {
    let items: PyResult<Vec<PyTick>> = ticks
        .iter()
        .map(|item| {
            let item = item.extract::<Py<PyTick>>()?;
            let borrowed = item.borrow(py);
            Ok(borrowed.clone())
        })
        .collect();
    arrow_out::ticks_to_arrow_table(py, &items?)
}

#[pymodule]
fn _mt5_bridge_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
    constants::register(m)?;
    errors::register(m)?;
    order_manager::register(m)?;
    backend::register(m)?;
    #[cfg(feature = "wal")]
    wal::register(m)?;
    session_gateway::register(m)?;
    #[cfg(feature = "testing")]
    {
        register_testing_mod(m)?;
    }
    m.add_class::<Client>()?;
    m.add_class::<AsyncClient>()?;
    m.add_class::<PyEventStream>()?;
    m.add_class::<PyMt5Manager>()?;
    m.add_class::<PyTerminalConfig>()?;
    m.add_class::<PyTerminalStatus>()?;
    m.add_class::<PyTerminalHandle>()?;
    m.add_class::<PyAsyncTerminalHandle>()?;
    m.add_class::<PyAccountInfo>()?;
    m.add_class::<PyTerminalInfo>()?;
    m.add_class::<PyVersionInfo>()?;
    m.add_class::<PySymbolInfo>()?;
    m.add_class::<PyTick>()?;
    m.add_class::<PyBar>()?;
    m.add_class::<PyRate>()?;
    m.add_class::<PyCancelToken>()?;
    m.add_class::<PyHistoryResult>()?;
    m.add_class::<PyEvent>()?;
    m.add_class::<PyPingResult>()?;
    m.add_class::<PyBridgeStats>()?;
    m.add_class::<PyTradeResult>()?;
    m.add_class::<PyOrderCheckResult>()?;
    m.add_class::<PyKillSwitchStatus>()?;
    m.add_class::<PyKillSwitchState>()?;
    m.add_class::<PyOrderBookLevel>()?;
    m.add_class::<PyPosition>()?;
    m.add_class::<PyWorkingOrder>()?;
    m.add_class::<PyHistoryOrder>()?;
    m.add_class::<PyDeal>()?;
    m.add_class::<PyCalendarEvent>()?;
    m.add_class::<PySymbolExposure>()?;
    m.add_class::<PyDailyPnL>()?;
    m.add_class::<PyDrawdown>()?;
    m.add_class::<PyWinRate>()?;
    m.add_class::<PyPortfolioAnalyticsReport>()?;
    streaming::register(m)?;
    m.add_function(wrap_pyfunction!(rates_to_arrow, m)?)?;
    m.add_function(wrap_pyfunction!(ticks_to_arrow, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
