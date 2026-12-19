use crate::error::{Mt5Error, Result};
use crate::protocol::PayloadReader;
use serde::{Deserialize, Serialize};

/// MetaTrader 5 terminal and EA version information.
///
/// Returned by `CMD_VERSION` / `version()`. Useful for compatibility checks
/// and bug reports: the terminal build number, the MQL5 / EA build number
/// reported by the compiler, and the EA compilation date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionInfo {
    /// MT5 client terminal build number (`TERMINAL_BUILD`).
    pub build: i32,
    /// MQL5 / EA build number reported by the compiler (`MQL_BUILD_NUMBER`).
    pub mql_build: i32,
    /// EA compilation date (`__DATE__`, e.g. "Dec 19 2026").
    pub release_date: String,
}

impl VersionInfo {
    /// Decode the packed `CMD_VERSION` response payload.
    ///
    /// Payload layout (must match the EA in `mql5/Include/Mt5Bridge/MarketData_Terminal.mqh`):
    ///   [i32 build][i32 mql_build][u32 release_date_len][release_date bytes]
    pub(crate) fn from_wire_payload(payload: &[u8]) -> Result<Self> {
        let mut reader = PayloadReader::new(payload);
        let info = Self {
            build: reader.read_i32()?,
            mql_build: reader.read_i32()?,
            release_date: reader.read_str()?,
        };
        if reader.remaining() != 0 {
            return Err(Mt5Error::Other(format!(
                "version payload has {} trailing bytes",
                reader.remaining()
            )));
        }
        Ok(info)
    }
}
