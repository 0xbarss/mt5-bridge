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

    /// Returns `true` when the kill switch actively blocks outgoing orders.
    ///
    /// Both `Enabled` (manually activated) and `Tripped` (auto-tripped) block
    /// order flow; `Disabled` does not.
    pub fn is_blocking(self) -> bool {
        matches!(self, KillSwitchState::Enabled | KillSwitchState::Tripped)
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

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;

    #[test]
    fn kill_switch_state_is_blocking_enabled_and_tripped() {
        assert!(!KillSwitchState::Disabled.is_blocking());
        assert!(KillSwitchState::Enabled.is_blocking());
        assert!(KillSwitchState::Tripped.is_blocking());
    }

    #[test]
    fn kill_switch_state_variants_match_wire_codes() {
        assert_eq!(KillSwitchState::Disabled as u8, 0);
        assert_eq!(KillSwitchState::Enabled as u8, 1);
        assert_eq!(KillSwitchState::Tripped as u8, 2);
        assert_eq!(
            KillSwitchState::VARIANTS,
            [
                KillSwitchState::Disabled,
                KillSwitchState::Enabled,
                KillSwitchState::Tripped
            ]
        );
    }

    #[test]
    fn kill_switch_status_default() {
        let status = KillSwitchStatus::default();
        assert_eq!(status.state, KillSwitchState::Disabled);
        assert_eq!(status.orders_blocked, 0);
        assert_eq!(status.reason, "");
    }
}
