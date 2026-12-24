use crate::ffi::Mt5OrderCheckResult;
use serde::{Deserialize, Serialize};

/// Result returned by a dry-run pre-trade check (`order_check`).
///
/// `retcode == 0` (or a success retcode such as `10009`) indicates the request
/// passed the terminal's pre-trade validation. The account snapshot fields are
/// populated by the terminal even when the check fails.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct OrderCheckResult {
    pub retcode: u32,
    pub balance: f64,
    pub equity: f64,
    pub profit: f64,
    pub margin: f64,
    pub margin_free: f64,
    pub margin_level: f64,
    pub comment: String,
}

impl OrderCheckResult {
    pub fn from_raw(raw: Mt5OrderCheckResult) -> Self {
        let len = raw
            .comment
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(raw.comment.len());
        Self {
            retcode: raw.retcode,
            balance: raw.balance,
            equity: raw.equity,
            profit: raw.profit,
            margin: raw.margin,
            margin_free: raw.margin_free,
            margin_level: raw.margin_level,
            comment: String::from_utf8_lossy(&raw.comment[..len])
                .trim()
                .to_string(),
        }
    }

    /// The check passed when the terminal reports no error (0) or a success retcode.
    pub fn is_ok(&self) -> bool {
        self.retcode == 0 || self.retcode == 10008 || self.retcode == 10009
    }
}
