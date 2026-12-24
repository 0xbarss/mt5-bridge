use serde::{Deserialize, Serialize};

/// Classification of a close operation's executed volume.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloseOutcome {
    /// Ticket of the position or pending order targeted by the close request.
    pub ticket: u64,
    /// Volume requested to be closed (0 for pending-order cancellation).
    pub requested_volume: f64,
    /// Volume confirmed closed by the broker.
    pub closed_volume: f64,
    /// Volume still open after the close.
    pub remaining_volume: f64,
}

impl CloseOutcome {
    /// Returns `true` when some, but not all, of the requested volume was closed.
    pub fn is_partial(&self) -> bool {
        self.closed_volume > 0.0
            && self.remaining_volume > 0.0
            && self.closed_volume + 1e-6 < self.requested_volume
    }

    /// Returns `true` when the targeted position/order was fully closed or cancelled.
    pub fn is_complete(&self) -> bool {
        self.remaining_volume <= 1e-6
    }
}
