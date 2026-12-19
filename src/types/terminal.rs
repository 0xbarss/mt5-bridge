use crate::error::{Mt5Error, Result};
use crate::protocol::PayloadReader;
use serde::{Deserialize, Serialize};

/// MetaTrader 5 terminal status, capabilities, connectivity, and paths.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TerminalInfo {
    /// Whether MQL5.community authorization credentials are present.
    pub community_account: bool,
    /// Whether the terminal is connected to MQL5.community.
    pub community_connection: bool,
    /// Whether the terminal is connected to a trade server.
    pub connected: bool,
    /// Whether DLL imports are allowed in terminal settings.
    pub dlls_allowed: bool,
    /// Whether automated trading is allowed in terminal settings.
    pub trade_allowed: bool,
    /// Whether the external Trade API is disabled in terminal settings.
    pub tradeapi_disabled: bool,
    /// Whether SMTP email notifications are enabled.
    pub email_enabled: bool,
    /// Whether FTP report publishing is enabled.
    pub ftp_enabled: bool,
    /// Whether mobile push notifications are enabled.
    pub notifications_enabled: bool,
    /// Whether a MetaQuotes ID is configured for push notifications.
    pub mqid: bool,
    /// Client terminal build number.
    pub build: i32,
    /// Maximum number of bars displayed on a chart.
    pub maxbars: i32,
    /// Terminal interface language codepage.
    pub codepage: i32,
    /// Last measured ping to the trade server in microseconds.
    pub ping_last: i64,
    /// MQL5.community account balance.
    pub community_balance: f64,
    /// Percentage of retransmitted network packets.
    pub retransmission: f64,
    /// Broker or vendor company name.
    pub company: String,
    /// Terminal application name.
    pub name: String,
    /// Terminal interface language name.
    pub language: String,
    /// Terminal installation directory path.
    pub path: String,
    /// Terminal data directory path.
    pub data_path: String,
    /// Shared terminal common data directory path.
    pub commondata_path: String,
    /// Active server-time convention ("fixed", "new_york_dst", "europe_dst").
    pub server_time_convention: String,
    /// Active server-to-UTC offset in seconds (0 when UTC conversion is disabled).
    pub server_utc_offset_seconds: i32,
    /// Whether history timestamps are converted to UTC (`InpConvertToUTC` on the EA).
    pub convert_to_utc: bool,
}

impl TerminalInfo {
    /// Decode the packed `CMD_TERMINAL_INFO` response payload.
    pub(crate) fn from_wire_payload(payload: &[u8]) -> Result<Self> {
        let mut reader = PayloadReader::new(payload);
        let info = Self {
            community_account: reader.read_u8()? != 0,
            community_connection: reader.read_u8()? != 0,
            connected: reader.read_u8()? != 0,
            dlls_allowed: reader.read_u8()? != 0,
            trade_allowed: reader.read_u8()? != 0,
            tradeapi_disabled: reader.read_u8()? != 0,
            email_enabled: reader.read_u8()? != 0,
            ftp_enabled: reader.read_u8()? != 0,
            notifications_enabled: reader.read_u8()? != 0,
            mqid: reader.read_u8()? != 0,
            build: reader.read_i32()?,
            maxbars: reader.read_i32()?,
            codepage: reader.read_i32()?,
            ping_last: reader.read_i64()?,
            community_balance: reader.read_f64()?,
            retransmission: reader.read_f64()?,
            company: reader.read_str()?,
            name: reader.read_str()?,
            language: reader.read_str()?,
            path: reader.read_str()?,
            data_path: reader.read_str()?,
            commondata_path: reader.read_str()?,
            server_time_convention: reader.read_str()?,
            server_utc_offset_seconds: reader.read_i32()?,
            convert_to_utc: reader.read_u8()? != 0,
        };
        if reader.remaining() != 0 {
            return Err(Mt5Error::Other(format!(
                "terminal_info payload has {} trailing bytes",
                reader.remaining()
            )));
        }
        Ok(info)
    }
}
