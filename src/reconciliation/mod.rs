//! High-level Order Manager and Reconciliation Engine.
//!
//! Provides:
//! - Full order lifecycle tracking via [`OrderManager`].
//! - Explicit order idempotency guarantees via client order IDs, with collision-safe identity
//!   (see [`crate::wire_id()`]).
//! - Post-disconnect and startup broker reconciliation via [`ReconciliationReport`] that
//!   consults **positions, working orders and deal history**, compares attributes rather than
//!   mere existence, and requires *repeated* absence before declaring an order unplaced.
//! - Strict strategy ownership enforcement via magic numbers.
//! - First-class handling of uncertain execution (`OrderState::Unknown`), including a
//!   submission gate that stops naive retries while any outcome is unresolved.
//! - Optional durable write-ahead journaling ([`crate::journal::OrderStore`]).
//! - A thread-safe wrapper ([`SharedOrderManager`]) that structurally enforces the locking
//!   discipline the idempotency guarantee depends on.
//!
//! # The core invariant
//!
//! ```text
//! request outcome unknown  =>  do not retry  =>  reconcile  =>  determine broker state
//! ```
//!
//! # Concurrency contract
//!
//! [`OrderManager`] has **no internal synchronization**: every mutating method takes
//! `&mut self`. The idempotency guarantee ("a `client_order_id` reaches the broker at most
//! once") holds only if *check → mark-submitting → transmit → record-outcome* happens
//! atomically with respect to every other call on the same logical order book.
//!
//! * Single thread / single owner: nothing to do; the borrow checker enforces it.
//! * Multiple threads: use [`SharedOrderManager`], which holds one lock across the entire
//!   `submit_order` call. Do **not** hand-roll a `Mutex<OrderManager>` that is released
//!   between the idempotency check and the network call, and do **not** run several
//!   `OrderManager` instances for one logical strategy — either silently forfeits the
//!   duplicate-submission protection. (`tests/failure_injection.rs` demonstrates both
//!   failure modes.)
//!
//! # Idempotency retention guarantees
//!
//! Idempotency keys (`client_order_id`) are retained for a bounded window so that memory and
//! durable storage do not grow without limit:
//!
//! - **Retention window** (`SafetyPolicy::idempotency_retention_seconds`, default 86400s /
//!   24 h): terminal (settled) orders older than the window are pruned from memory and the
//!   backing store. After pruning, a retry with the same `client_order_id` is treated as a
//!   new request rather than a replay. This matches the EA-side cache cutoff.
//! - **Capacity** (`SafetyPolicy::max_tracked_orders`, default 512): when the tracked-order
//!   map exceeds capacity, the oldest terminal orders are pruned first. Non-terminal orders
//!   (`Unknown`, `Submitting`, `Accepted`, `PartiallyFilled`, `PartiallyClosed`,
//!   `Mismatched`, `Reconciled`) are never pruned by retention.
//!
//! Retention is enforced automatically at the start of every [`OrderManager::submit_order`]
//! call via [`OrderManager::enforce_retention`], and can also be invoked explicitly. Callers
//! that need stronger guarantees (indefinite idempotency memory) should set
//! `idempotency_retention_seconds` to a very large value or call `enforce_retention` less
//! frequently, accepting unbounded growth of the tracked-order map.
//!
//! # Recovery when history is incomplete
//!
//! If the durable store is missing or unreadable at startup, [`OrderManager::with_store_magic`]
//! fails rather than starting empty — this prevents forgetting in-flight orders. If the store
//! exists but some records are corrupt, the JSON store falls back to its `.bak` copy; the WAL
//! store uses CRC-validated frames with snapshot replacement. Lifecycle operations journaled
//! before a crash are reconciled against restored order state via
//! [`OrderManager::recover_operations`]: an operation whose target order has reached
//! `intended_after_state` is marked `Succeeded`; otherwise the operation and its target order
//! are marked `Unknown` (and the lifecycle degrades) so the next broker reconciliation checks
//! live positions, working orders and deals before another close/modify can run.

pub mod classification;
pub mod events;
pub mod manager;
pub mod scheduler;
pub mod shared;
pub mod state;

pub(crate) use classification::classify_send_error;
pub use events::{OrderEvent, OrderObserver};
pub use manager::{OrderManager, StrategyMagic};
pub use scheduler::{spawn_reconciler, AutoAckPolicy, ReconcilerConfig, ReconcilerHandle};
pub use shared::{OrderSnapshot, SharedOrderManager};
pub use state::{
    BrokerSnapshot, LifecycleState, ReconciliationReport, SafetyPolicy, UnknownBlockScope,
};
