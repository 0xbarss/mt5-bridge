use crate::types::order_enums::OrderState;
use serde::{Deserialize, Serialize};

/// Kind of position/order lifecycle operation recorded for crash recovery.
///
/// Distinct operation types let recovery distinguish a close from a modify,
/// a partial close from a full close, and a pending-order cancellation from
/// a position close — so a crash mid-operation can be reconciled correctly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum OperationKind {
    Send = 0,
    Close = 1,
    PartialClose = 2,
    ModifySl = 3,
    ModifyTp = 4,
    CancelPending = 5,
    CloseBy = 6,
}

/// Outcome of a lifecycle operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum OperationStatus {
    Pending = 0,
    Succeeded = 1,
    Failed = 2,
    Unknown = 3,
}

/// Durable record of an operation intent and its resolution.
///
/// Every field is serialisable so an [`OperationRecord`] can survive a process
/// crash and be reconciled on restart. The `request_fingerprint` lets recovery
/// verify the operation still matches the original intent; `before_state` and
/// `intended_after_state` describe the lifecycle transition; `reconciled`
/// records whether broker-side state has been checked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OperationRecord {
    pub id: String,
    pub ticket: u64,
    pub kind: OperationKind,
    pub status: OperationStatus,
    /// Canonical fingerprint of the request that triggered this operation,
    /// so recovery can detect intent drift between crash and restart.
    #[serde(default)]
    pub request_fingerprint: String,
    /// Lifecycle state of the targeted order before this operation was attempted.
    #[serde(default)]
    pub before_state: OrderState,
    /// Lifecycle state the operation intends to reach.
    #[serde(default)]
    pub intended_after_state: OrderState,
    /// Whether this operation has been reconciled against broker-side
    /// orders, deals, and positions.
    #[serde(default)]
    pub reconciled: bool,
    pub detail: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl OperationRecord {
    pub fn new(
        id: impl Into<String>,
        ticket: u64,
        kind: OperationKind,
        before_state: OrderState,
        intended_after_state: OrderState,
        created_at: i64,
    ) -> Self {
        Self {
            id: id.into(),
            ticket,
            kind,
            status: OperationStatus::Pending,
            request_fingerprint: String::new(),
            before_state,
            intended_after_state,
            reconciled: false,
            detail: String::new(),
            created_at,
            updated_at: created_at,
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(
            self.status,
            OperationStatus::Succeeded | OperationStatus::Failed
        )
    }
}
