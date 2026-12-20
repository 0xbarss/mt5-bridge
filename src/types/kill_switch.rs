use serde::{Deserialize, Serialize};

/// Runtime kill switch state for the EA order flow.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KillSwitchState {
    Disabled = 0,
    Enabled = 1,
    Tripped = 2,
}

impl KillSwitchState {
    /// Iteration order matches the MT5/EA wire semantics.
    pub const VARIANTS: [KillSwitchState; 3] = [
        KillSwitchState::Disabled,
        KillSwitchState::Enabled,
        KillSwitchState::Tripped,
    ];

    pub fn is_blocking(self) -> bool {
        self == KillSwitchState::Tripped
    }
}

/// Snapshot returned by the runtime kill switch command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KillSwitchStatus {
    pub state: KillSwitchState,
    /// Number of orders rejected by the kill switch since the EA started.
    pub orders_blocked: u64,
    /// Human-readable reason for the latest trip/state change.
    pub reason: String,
}

impl Default for KillSwitchStatus {
    fn default() -> Self {
        Self {
            state: KillSwitchState::Disabled,
            orders_blocked: 0,
            reason: String::new(),
        }
    }
}
