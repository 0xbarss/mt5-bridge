use crate::error::{Mt5Error, Result};
use crate::protocol::PayloadReader;
use serde::{Deserialize, Serialize};

/// MetaTrader 5 account settings, balances, margin, and broker details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AccountInfo {
    /// Account login number.
    pub login: i64,
    /// Account trade mode (`ENUM_ACCOUNT_TRADE_MODE`).
    pub trade_mode: i32,
    /// Account leverage ratio.
    pub leverage: f64,
    /// Maximum number of active pending orders (`0` = unlimited).
    pub limit_orders: i32,
    /// Margin call/stop-out calculation mode (`ENUM_ACCOUNT_STOPOUT_MODE`).
    pub margin_so_mode: i32,
    /// Whether trading is allowed on the account.
    pub trade_allowed: bool,
    /// Whether expert advisors are allowed to trade on the account.
    pub trade_expert: bool,
    /// Margin calculation mode (`ENUM_ACCOUNT_MARGIN_MODE`).
    pub margin_mode: i32,
    /// Number of decimal digits in the deposit currency.
    pub currency_digits: i32,
    /// Whether FIFO closing order is enforced on the account.
    pub fifo_close: bool,
    /// Account balance in deposit currency.
    pub balance: f64,
    /// Account credit in deposit currency.
    pub credit: f64,
    /// Broker-reported floating profit or loss in deposit currency.
    pub profit: f64,
    /// Account equity in deposit currency.
    pub equity: f64,
    /// Currently reserved margin.
    pub margin: f64,
    /// Free margin available for opening new positions.
    pub margin_free: f64,
    /// Broker-reported margin level percentage.
    pub margin_level: f64,
    /// Margin call level percentage.
    pub margin_so_call: f64,
    /// Stop-out level percentage.
    pub margin_so_so: f64,
    /// Initial margin requirement.
    pub margin_initial: f64,
    /// Maintenance margin requirement.
    pub margin_maintenance: f64,
    /// Current account assets.
    pub assets: f64,
    /// Current account liabilities.
    pub liabilities: f64,
    /// Blocked commission amount.
    pub commission_blocked: f64,
    /// Account holder name reported by the terminal.
    pub name: String,
    /// Trade server name reported by the terminal.
    pub server: String,
    /// Deposit currency code (for example `"USD"`).
    pub currency: String,
    /// Broker company name reported by the terminal.
    pub company: String,
}

impl AccountInfo {
    /// Decode the packed `CMD_ACCOUNT` response payload.
    pub(crate) fn from_wire_payload(payload: &[u8]) -> Result<Self> {
        let mut reader = PayloadReader::new(payload);
        let info = Self {
            login: reader.read_i64()?,
            trade_mode: reader.read_i32()?,
            leverage: reader.read_f64()?,
            limit_orders: reader.read_i32()?,
            margin_so_mode: reader.read_i32()?,
            trade_allowed: reader.read_u8()? != 0,
            trade_expert: reader.read_u8()? != 0,
            margin_mode: reader.read_i32()?,
            currency_digits: reader.read_i32()?,
            fifo_close: reader.read_u8()? != 0,
            balance: reader.read_f64()?,
            credit: reader.read_f64()?,
            profit: reader.read_f64()?,
            equity: reader.read_f64()?,
            margin: reader.read_f64()?,
            margin_free: reader.read_f64()?,
            margin_level: reader.read_f64()?,
            margin_so_call: reader.read_f64()?,
            margin_so_so: reader.read_f64()?,
            margin_initial: reader.read_f64()?,
            margin_maintenance: reader.read_f64()?,
            assets: reader.read_f64()?,
            liabilities: reader.read_f64()?,
            commission_blocked: reader.read_f64()?,
            name: reader.read_str()?,
            server: reader.read_str()?,
            currency: reader.read_str()?,
            company: reader.read_str()?,
        };
        if reader.remaining() != 0 {
            return Err(Mt5Error::Other(format!(
                "account payload has {} trailing bytes",
                reader.remaining()
            )));
        }
        Ok(info)
    }
}

/// Result of a heartbeat ping to MT5 EA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingResult {
    /// Current broker server time reported by MT5 terminal (raw, not UTC-converted).
    /// The EA may convert history/event timestamps to UTC based on `InpConvertToUTC`;
    /// use `terminal_info().server_time_convention` / `server_utc_offset_seconds` /
    /// `convert_to_utc` to determine the active time semantics.
    pub server_time_secs: i64,
    /// Wire protocol version negotiated with the EA.
    pub protocol: u32,
    /// Monotonic microsecond counter reported by the EA (`CMD_PING`).
    pub monotonic_microseconds: u64,
    /// Round-trip time measured on the Rust side, in microseconds.
    pub rtt_us: u64,
}
