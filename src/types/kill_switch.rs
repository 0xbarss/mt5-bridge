use crate::types::AccountInfo;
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

/// Configuration for automatic kill switch tripping on risk breach.
///
/// All thresholds default to disabled (`0.0` / `false`). When enabled, the EA
/// checks the thresholds on every order send and transitions the kill switch
/// from `Enabled` to `Tripped` if a breach is detected. A tripped kill switch
/// blocks all outgoing orders until manually reset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KillSwitchAutoTripConfig {
    /// Enable or disable auto-trip.
    pub enabled: bool,
    /// Max daily loss in deposit currency before auto-trip. `0.0` = disabled.
    /// A positive value means: if `day_start_equity - account.equity > max_daily_loss`, trip.
    pub max_daily_loss: f64,
    /// Max drawdown as a fraction of day-start equity before auto-trip. `0.0` = disabled.
    /// A positive value means: if `(day_start_equity - account.equity) / day_start_equity > max_drawdown_pct`, trip.
    pub max_drawdown_pct: f64,
}

impl Default for KillSwitchAutoTripConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_daily_loss: 0.0,
            max_drawdown_pct: 0.0,
        }
    }
}

/// Evaluate auto-trip conditions against the current account state.
///
/// Returns `Some(reason)` when a risk breach is detected and the kill switch
/// should be tripped, or `None` when no breach is found or auto-trip is disabled.
///
/// The `day_start_equity` is the baseline from which daily loss and drawdown
/// are measured. Callers are responsible for tracking and updating it (for
/// example, resetting it at the start of each trading day).
pub fn kill_switch_auto_trip_check(
    config: &KillSwitchAutoTripConfig,
    account: &AccountInfo,
    day_start_equity: f64,
) -> Option<String> {
    if !config.enabled {
        return None;
    }

    if !account.equity.is_finite() || account.equity <= 0.0 {
        return None;
    }

    if day_start_equity <= 0.0 {
        return None;
    }

    // Check max daily loss: realized loss since day start exceeds threshold.
    if config.max_daily_loss > 0.0 {
        let daily_loss = day_start_equity - account.equity; // positive = loss
        if daily_loss > config.max_daily_loss {
            return Some(format!(
                "Auto-tripped: max daily loss exceeded (loss={:.2}, limit={:.2})",
                daily_loss, config.max_daily_loss
            ));
        }
    }

    // Check max drawdown %: drawdown from day-start equity exceeds threshold.
    if config.max_drawdown_pct > 0.0 {
        let drawdown = (day_start_equity - account.equity) / day_start_equity;
        if drawdown > config.max_drawdown_pct {
            return Some(format!(
                "Auto-tripped: max drawdown exceeded (drawdown={:.2}%, limit={:.2}%)",
                drawdown * 100.0,
                config.max_drawdown_pct * 100.0
            ));
        }
    }

    None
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

    #[test]
    fn kill_switch_auto_trip_disabled_returns_none() {
        let config = KillSwitchAutoTripConfig::default();
        let account = AccountInfo {
            equity: 5_000.0,
            ..AccountInfo::default()
        };
        assert_eq!(
            kill_switch_auto_trip_check(&config, &account, 10_000.0),
            None
        );
    }

    #[test]
    fn kill_switch_auto_trip_enabled_no_breach_returns_none() {
        let config = KillSwitchAutoTripConfig {
            enabled: true,
            max_daily_loss: 500.0,
            max_drawdown_pct: 0.10,
        };
        let account = AccountInfo {
            equity: 9_800.0,
            ..AccountInfo::default()
        };
        // daily loss = 200 <= 500, drawdown = 2% <= 10% -> no breach
        assert_eq!(
            kill_switch_auto_trip_check(&config, &account, 10_000.0),
            None
        );
    }

    #[test]
    fn kill_switch_auto_trip_daily_loss_breach() {
        let config = KillSwitchAutoTripConfig {
            enabled: true,
            max_daily_loss: 100.0,
            max_drawdown_pct: 0.0,
        };
        let account = AccountInfo {
            equity: 9_850.0,
            ..AccountInfo::default()
        };
        // daily loss = 150 > 100 -> breach
        let reason = kill_switch_auto_trip_check(&config, &account, 10_000.0);
        assert!(reason.is_some());
        let reason = reason.unwrap();
        assert!(reason.contains("max daily loss exceeded"));
    }

    #[test]
    fn kill_switch_auto_trip_drawdown_breach() {
        let config = KillSwitchAutoTripConfig {
            enabled: true,
            max_daily_loss: 0.0,
            max_drawdown_pct: 0.05,
        };
        let account = AccountInfo {
            equity: 9_400.0,
            ..AccountInfo::default()
        };
        // drawdown = 6% > 5% -> breach
        let reason = kill_switch_auto_trip_check(&config, &account, 10_000.0);
        assert!(reason.is_some());
        let reason = reason.unwrap();
        assert!(reason.contains("max drawdown exceeded"));
    }

    #[test]
    fn kill_switch_auto_trip_non_finite_equity_returns_none() {
        let config = KillSwitchAutoTripConfig {
            enabled: true,
            max_daily_loss: 100.0,
            max_drawdown_pct: 0.05,
        };
        let account = AccountInfo {
            equity: f64::NAN,
            ..AccountInfo::default()
        };
        assert_eq!(
            kill_switch_auto_trip_check(&config, &account, 10_000.0),
            None
        );
    }

    #[test]
    fn kill_switch_auto_trip_zero_day_start_returns_none() {
        let config = KillSwitchAutoTripConfig {
            enabled: true,
            max_daily_loss: 100.0,
            max_drawdown_pct: 0.05,
        };
        let account = AccountInfo {
            equity: 5_000.0,
            ..AccountInfo::default()
        };
        assert_eq!(kill_switch_auto_trip_check(&config, &account, 0.0), None);
    }

    #[test]
    fn kill_switch_auto_trip_config_default() {
        let config = KillSwitchAutoTripConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.max_daily_loss, 0.0);
        assert_eq!(config.max_drawdown_pct, 0.0);
    }
}
