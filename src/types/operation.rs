use serde::{Deserialize, Serialize};

/// Kind of position/order lifecycle operation recorded for crash recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum OperationKind {
    Close = 0,
    Modify = 1,
    Cancel = 2,
    CloseBy = 3,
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OperationRecord {
    pub id: String,
    pub ticket: u64,
    pub kind: OperationKind,
    pub status: OperationStatus,
    pub detail: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl OperationRecord {
    pub fn new(id: impl Into<String>, ticket: u64, kind: OperationKind, created_at: i64) -> Self {
        Self {
            id: id.into(),
            ticket,
            kind,
            status: OperationStatus::Pending,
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
