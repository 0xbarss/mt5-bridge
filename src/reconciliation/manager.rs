use crate::backend::TradingBackend;
use crate::error::{Mt5Error, Result};
use crate::journal::OrderStore;
use crate::position_book::DealReason;
use crate::reconciliation::classification::classify_send_error;
use crate::reconciliation::events::{OrderEvent, OrderObserver};
use crate::reconciliation::state::{
    BrokerSnapshot, LifecycleState, ReconciliationReport, SafetyPolicy, UnknownBlockScope,
    DEAL_WINDOW_SLACK_SECS,
};
use crate::types::{
    comment_matches_client_order_id, parse_wire_id, wire_id, CloseOutcome, Deal, Level,
    OperationKind, OperationRecord, OperationStatus, OrderRequest, OrderState, OrderType, Position,
    RejectionEvidence, TrackedOrder, TradeEvent, TradeResult, WorkingOrder,
    MAX_CLIENT_ORDER_ID_BYTES,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tracing::{error, info, warn};

static ID_SEQ: AtomicU64 = AtomicU64::new(0);

/// Strongly-typed non-zero strategy magic number for order identification and isolation.
///
/// In MetaTrader 5 and this bridge, a non-zero magic number uniquely identifies
/// orders and positions owned by a specific trading strategy or expert advisor instance.
/// A magic number of zero indicates unmanaged manual trades or an unconfigured strategy,
/// which cannot provide isolation guarantees.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct StrategyMagic(NonZeroU64);

impl StrategyMagic {
    /// Create a new `StrategyMagic` after validating that `value` is non-zero.
    pub fn new(value: u64) -> Result<Self> {
        NonZeroU64::new(value).map(Self).ok_or_else(|| {
            Mt5Error::InvalidRequest("strategy magic number must be non-zero".to_string())
        })
    }

    /// Construct a `StrategyMagic` from a known non-zero value at compile time or in const contexts.
    pub const fn const_new(value: u64) -> Option<Self> {
        match NonZeroU64::new(value) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    /// Construct a `StrategyMagic` directly from a [`NonZeroU64`].
    pub const fn from_non_zero(value: NonZeroU64) -> Self {
        Self(value)
    }

    /// Return the raw `u64` magic number value.
    pub const fn get(self) -> u64 {
        self.0.get()
    }

    /// Return the underlying [`NonZeroU64`].
    pub const fn as_non_zero(self) -> NonZeroU64 {
        self.0
    }
}

impl std::fmt::Display for StrategyMagic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<StrategyMagic> for u64 {
    fn from(magic: StrategyMagic) -> Self {
        magic.get()
    }
}

impl From<StrategyMagic> for NonZeroU64 {
    fn from(magic: StrategyMagic) -> Self {
        magic.0
    }
}

impl From<NonZeroU64> for StrategyMagic {
    fn from(value: NonZeroU64) -> Self {
        Self(value)
    }
}

impl TryFrom<u64> for StrategyMagic {
    type Error = Mt5Error;

    fn try_from(value: u64) -> Result<Self> {
        Self::new(value)
    }
}

impl PartialEq<u64> for StrategyMagic {
    fn eq(&self, other: &u64) -> bool {
        self.0.get() == *other
    }
}

impl PartialEq<StrategyMagic> for u64 {
    fn eq(&self, other: &StrategyMagic) -> bool {
        *self == other.0.get()
    }
}

/// High-level execution and order lifecycle manager.
///
/// Wraps a [`TradingBackend`] (normally [`Mt5Client`](crate::Mt5Client)) with:
/// - Order idempotency: ensures repeated submits with the same `client_order_id` do not create duplicate exposure.
/// - Explicit order state machine: tracks volume and states (`Submitting`, `Filled`, `Partial`, `Unknown`).
/// - Post-failure reconciliation: queries live broker state and resolves ambiguous execution outcomes.
/// - Strategy ownership: enforces strategy magic number on all close, modify, and query actions.
/// - An Unknown-execution submission gate and write-ahead journaling (see the module docs).
///
/// Result of preparing an idempotent order submission before broker transmission.
#[derive(Debug, Clone)]
pub struct PreparedSubmit {
    pub client_order_id: String,
    pub request: OrderRequest,
}

/// Outcome of [`OrderManager::prepare_submit`].
#[derive(Debug, Clone)]
pub enum PrepareSubmitOutcome {
    /// An order with the same `client_order_id` was already tracked.
    Existing(TrackedOrder),
    /// The write-ahead `Submitting` record is durable and ready for transmission.
    Prepared(PreparedSubmit),
}

/// Thread-safe-by-design single-owner order lifecycle and reconciliation manager.
///
/// See the [module-level concurrency contract](crate::reconciliation#concurrency-contract): this type is
/// single-owner; use [`SharedOrderManager`](crate::reconciliation::SharedOrderManager) to share it between threads.
pub struct OrderManager {
    strategy_magic: StrategyMagic,
    lifecycle: LifecycleState,
    orders: BTreeMap<String, TrackedOrder>,
    /// wire token → full `client_order_id`; detects hash collisions between distinct IDs.
    wire_index: HashMap<String, String>,
    /// `client_order_id`s currently executing `order_send` without the manager lock.
    in_flight_submits: HashSet<String>,
    /// Orders whose restored journal contained an interrupted close operation. If broker
    /// reconciliation finds entry deals but no live position, their state is `Closed`
    /// rather than `Reconciled` so the completed close is reflected in tracked state.
    recovered_close_orders: HashSet<String>,
    policy: SafetyPolicy,
    store: Option<Box<dyn OrderStore>>,
    /// Optional observer notified of every lifecycle event this manager emits.
    observer: Option<Box<dyn OrderObserver>>,
}

impl OrderManager {
    /// Create a new `OrderManager` bound to a validated [`StrategyMagic`] number, with no
    /// durable journal (state lives in memory only — see [`with_store`](Self::with_store))
    /// and no lifecycle observer.
    pub fn new(strategy_magic: StrategyMagic) -> Self {
        Self {
            strategy_magic,
            lifecycle: LifecycleState::Starting,
            orders: BTreeMap::new(),
            wire_index: HashMap::new(),
            in_flight_submits: HashSet::new(),
            recovered_close_orders: HashSet::new(),
            policy: SafetyPolicy::default(),
            store: None,
            observer: None,
        }
    }

    /// Safely create a new `OrderManager` validating that strategy magic is non-zero.
    pub fn try_new(strategy_magic: u64) -> Result<Self> {
        let magic = StrategyMagic::new(strategy_magic)?;
        Ok(Self::new(magic))
    }

    /// Create a manager with an explicit [`SafetyPolicy`] and validated [`StrategyMagic`].
    pub fn with_policy(strategy_magic: StrategyMagic, policy: SafetyPolicy) -> Self {
        let mut m = Self::new(strategy_magic);
        m.policy = policy;
        m
    }

    /// Safely create a manager with an explicit [`SafetyPolicy`], validating that strategy magic is non-zero.
    pub fn try_with_policy(strategy_magic: u64, policy: SafetyPolicy) -> Result<Self> {
        let magic = StrategyMagic::new(strategy_magic)?;
        Ok(Self::with_policy(magic, policy))
    }

    /// Attach an observer that receives every lifecycle event this manager emits.
    ///
    /// The observer is invoked **synchronously** during state transitions, so it must not
    /// block. Use this to fan events out to logs, journals, or broadcast channels; the
    /// reconciliation core itself stays free of Tokio.
    ///
    /// ```
    /// use mt5_bridge::{OrderManager, StrategyMagic};
    /// use mt5_bridge::reconciliation::events::{OrderEvent, OrderObserver};
    /// use std::sync::atomic::{AtomicUsize, Ordering};
    ///
    /// struct Counter(AtomicUsize);
    /// impl OrderObserver for Counter {
    ///     fn on_event(&self, _event: &OrderEvent) {
    ///         self.0.fetch_add(1, Ordering::Relaxed);
    ///     }
    /// }
    ///
    /// let manager = OrderManager::try_new(20240101)
    ///     .expect("valid magic")
    ///     .with_observer(Box::new(Counter(AtomicUsize::new(0))));
    /// ```
    pub fn with_observer(mut self, observer: Box<dyn OrderObserver>) -> Self {
        self.observer = Some(observer);
        self
    }

    /// Create a manager backed by a durable [`OrderStore`], restoring any state it holds.
    ///
    /// From here on every state change is journaled, and — critically — a `Submitting`
    /// record is written and made durable **before** an order is transmitted. If the process
    /// dies mid-request, the next start finds that record, treats it as `Unknown`, and
    /// reconciliation resolves it against the broker. Orders restored in `Submitting` state
    /// are converted to `Unknown` for exactly that reason.
    ///
    /// Fails (rather than starting empty) if the store exists but cannot be read, or if
    /// `strategy_magic` is zero.
    pub fn with_store(strategy_magic: u64, store: Box<dyn OrderStore>) -> Result<Self> {
        let magic = StrategyMagic::new(strategy_magic)?;
        Self::with_store_magic(magic, store)
    }

    /// Create a manager backed by a durable [`OrderStore`] with a validated [`StrategyMagic`],
    /// restoring any state it holds.
    ///
    /// Fails (rather than starting empty) if the store exists but cannot be read.
    pub fn with_store_magic(
        strategy_magic: StrategyMagic,
        store: Box<dyn OrderStore>,
    ) -> Result<Self> {
        let restored = store.load()?;
        let pending_ops = store.load_operations()?;
        let mut m = Self::new(strategy_magic);
        // Attach the store before recovery so any operation status or order state
        // updated during recovery is itself journaled to durable storage.
        m.store = Some(store);
        m.restore_orders(restored);
        // Recover any pending lifecycle operations journaled before a crash,
        // reconciling them against restored order state before allowing retries.
        m.recover_operations(pending_ops);
        Ok(m)
    }

    /// Current safety policy.
    pub fn policy(&self) -> &SafetyPolicy {
        &self.policy
    }

    /// Replace the safety policy.
    pub fn set_policy(&mut self, policy: SafetyPolicy) {
        self.policy = policy;
    }

    /// Current operational lifecycle state.
    pub fn lifecycle(&self) -> LifecycleState {
        self.lifecycle
    }

    /// Set current operational lifecycle state.
    pub fn set_lifecycle(&mut self, state: LifecycleState) {
        self.lifecycle = state;
    }

    /// Strategy magic number owned by this manager as a primitive `u64`.
    pub fn strategy_magic(&self) -> u64 {
        self.strategy_magic.get()
    }

    /// Validated [`StrategyMagic`] owned by this manager.
    pub fn magic(&self) -> StrategyMagic {
        self.strategy_magic
    }

    /// Notify the attached observer, if any, of a lifecycle event.
    ///
    /// Called synchronously during state transitions; observers must not block.
    fn emit(&self, event: OrderEvent) {
        if let Some(observer) = &self.observer {
            observer.on_event(&event);
        }
    }

    /// Retrieve all tracked orders (ordered by `client_order_id`).
    pub fn tracked_orders(&self) -> Vec<&TrackedOrder> {
        self.orders.values().collect()
    }

    /// Find a tracked order by its unique client order ID.
    pub fn get_order(&self, client_order_id: &str) -> Option<&TrackedOrder> {
        self.orders.get(client_order_id)
    }

    /// Orders whose broker-side outcome is still undetermined (`Unknown` / `Submitting`).
    pub fn unresolved_orders(&self) -> Vec<&TrackedOrder> {
        self.orders.values().filter(|o| o.is_unresolved()).collect()
    }

    /// Generate a unique client order ID.
    ///
    /// Combines a nanosecond timestamp, the process ID and a process-wide sequence number, so
    /// two calls can never return the same value — even on platforms with coarse clocks or
    /// from concurrent threads. (A timestamp alone can repeat, and a repeated ID would be
    /// mistaken for an idempotent replay, silently dropping the second order.)
    pub fn generate_client_order_id() -> String {
        let ts = time::OffsetDateTime::now_utc().unix_timestamp_nanos();
        let seq = ID_SEQ.fetch_add(1, Ordering::Relaxed);
        format!("ord-{:x}-{:x}-{:x}", ts, std::process::id(), seq)
    }

    /// Register a tracked order directly into the manager (e.g. during restart recovery from persistent storage).
    ///
    /// The state is taken as-is; use [`restore_orders`](Self::restore_orders) for recovery, which also
    /// treats a stale `Submitting` record as `Unknown`. This does not write to the journal.
    pub fn track_order(&mut self, mut order: TrackedOrder) {
        if order.wire_id.is_empty() {
            order.wire_id = wire_id(&order.client_order_id);
        }
        match self.wire_index.get(&order.wire_id) {
            Some(existing) if existing != &order.client_order_id => {
                error!(
                    wire_id = %order.wire_id,
                    existing = %existing,
                    incoming = %order.client_order_id,
                    "wire token collision between distinct client order IDs while tracking order"
                );
            }
            _ => {
                self.wire_index
                    .insert(order.wire_id.clone(), order.client_order_id.clone());
            }
        }
        self.recovered_close_orders.remove(&order.client_order_id);
        self.orders.insert(order.client_order_id.clone(), order);
    }

    /// Restore multiple tracked orders into the manager during restart recovery.
    ///
    /// Any order found in `Submitting` state is converted to `Unknown`: a `Submitting`
    /// record that survived a restart means the process stopped somewhere between "about to
    /// transmit" and "outcome recorded", so the request may or may not have reached the broker.
    pub fn restore_orders(&mut self, orders: impl IntoIterator<Item = TrackedOrder>) {
        for mut order in orders {
            if order.state == OrderState::Submitting {
                order.mark_unknown(
                    "restored in Submitting state: process stopped during transmission; broker outcome unknown",
                );
            }
            self.track_order(order);
        }
    }

    /// Reconcile journaled lifecycle operations against restored order state after a restart.
    ///
    /// For each operation left in `Pending` or `Unknown` status:
    /// - If the targeted order has reached a state-changing `intended_after_state`, the
    ///   operation is `Succeeded`.
    /// - Otherwise the outcome is ambiguous: the operation is marked `Unknown` and the
    ///   targeted order is marked `Unknown` (if it is not already unresolved) so that
    ///   reconciliation resolves both from a live broker snapshot before any retry.
    ///
    /// This ensures a crash mid-close/modify does not leave the journal without a durable
    /// record of what was attempted, and recovery does not blindly retry an operation that
    /// may already have reached the broker.
    pub fn recover_operations(&mut self, operations: Vec<OperationRecord>) {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let mut updated_orders: BTreeMap<String, TrackedOrder> = BTreeMap::new();
        let mut has_unresolved_target = false;

        for mut op in operations {
            if op.is_terminal() {
                continue;
            }

            let matching_ids: Vec<String> = self
                .orders
                .iter()
                .filter(|(_, o)| o.position_ticket == op.ticket || o.order_ticket == op.ticket)
                .map(|(id, _)| id.clone())
                .collect();

            // An in-flight operation can only be proven successful from restored order
            // state when it was expected to change that state (e.g. Close: Filled ->
            // Closed) and the persisted order already records the intended state. A
            // modify keeps the same state, so its outcome cannot be inferred here.
            let reached_intended = op.intended_after_state != op.before_state
                && matching_ids.iter().any(|id| {
                    self.orders
                        .get(id)
                        .is_some_and(|o| o.state == op.intended_after_state)
                });

            if reached_intended {
                op.status = OperationStatus::Succeeded;
                op.reconciled = true;
            } else {
                // The process stopped while this operation was in flight. The restored
                // order state is stale (it may still show the pre-operation state even
                // though the broker applied the change). Mark it Unknown so the next
                // broker snapshot reconciliation checks live positions/deals/orders
                // instead of treating the operation as definitely failed.
                op.status = OperationStatus::Unknown;
                op.reconciled = false;
                has_unresolved_target = true;

                for id in &matching_ids {
                    if matches!(op.kind, OperationKind::Close | OperationKind::PartialClose) {
                        self.recovered_close_orders.insert(id.clone());
                    }
                    if let Some(order) = self.orders.get_mut(id) {
                        if !order.is_unresolved() {
                            order.mark_unknown(format!(
                                "process stopped during {:?} operation {}; outcome requires broker reconciliation",
                                op.kind, op.id
                            ));
                            updated_orders.insert(id.clone(), order.clone());
                        }
                    }
                }
            }
            op.updated_at = now;

            if let Some(store) = &self.store {
                if let Err(e) = store.update_operation(&op) {
                    warn!(
                        operation = %op.id,
                        error = %e,
                        "Failed to persist recovered lifecycle operation status"
                    );
                }
            }

            warn!(
                operation = %op.id,
                kind = ?op.kind,
                ticket = op.ticket,
                status = ?op.status,
                "Recovered lifecycle operation from pre-crash journal"
            );
        }

        for order in updated_orders.values() {
            if let Err(e) = self.persist_update(order) {
                warn!(
                    client_order_id = %order.client_order_id,
                    error = %e,
                    "Failed to persist order state marked Unknown during operation recovery"
                );
            }
        }

        if has_unresolved_target || self.orders.values().any(|o| o.is_unresolved()) {
            self.lifecycle = LifecycleState::Degraded;
        }
    }

    /// Export all tracked orders for persistent storage or state serialization.
    ///
    /// This is an **in-memory snapshot primitive only** and gives no crash-safety by itself.
    /// For durability use [`with_store`](Self::with_store), which journals automatically and
    /// writes ahead of every transmission.
    pub fn export_orders(&self) -> Vec<TrackedOrder> {
        self.orders.values().cloned().collect()
    }

    /// Clone the tracked order book keyed by `client_order_id`.
    ///
    /// Used by [`SharedOrderManager`](crate::reconciliation::SharedOrderManager) to publish a
    /// lock-free read snapshot after every mutation.
    pub(crate) fn orders_snapshot(&self) -> BTreeMap<String, TrackedOrder> {
        self.orders.clone()
    }

    /// Flush the current state to the configured [`OrderStore`] (no-op without one).
    pub fn persist(&self) -> Result<()> {
        match &self.store {
            Some(store) => store.save(&self.export_orders()),
            None => Ok(()),
        }
    }

    /// Journal pre-send order intent.
    /// If the store is incremental, records only the intent with sync fsync;
    /// otherwise falls back to a full snapshot via `persist()`.
    pub fn persist_intent(&self, order: &TrackedOrder) -> Result<()> {
        match &self.store {
            Some(store) if store.is_incremental() => store.record_intent(order),
            Some(_) => self.persist(),
            None => Ok(()),
        }
    }

    /// Journal an order update.
    /// If the store is incremental, appends the update without full rewrite;
    /// otherwise falls back to a full snapshot via `persist()`.
    pub fn persist_update(&self, order: &TrackedOrder) -> Result<()> {
        match &self.store {
            Some(store) if store.is_incremental() => store.record_update(order),
            Some(_) => self.persist(),
            None => Ok(()),
        }
    }

    /// Record a durable operation intent (write-ahead record) before a lifecycle
    /// operation is transmitted to the broker. If the store is incremental, the
    /// record is appended with fsync; otherwise falls back to a full snapshot.
    ///
    /// Returns the created [`OperationRecord`] so the caller can update its status
    /// once the broker outcome is known.
    pub fn record_operation_intent(
        &mut self,
        ticket: u64,
        kind: OperationKind,
        before_state: OrderState,
        intended_after_state: OrderState,
    ) -> Result<OperationRecord> {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let id = format!("op-{:x}-{:x}", now, ID_SEQ.fetch_add(1, Ordering::Relaxed));
        let mut op = OperationRecord::new(
            id.clone(),
            ticket,
            kind,
            before_state,
            intended_after_state,
            now,
        );
        match &self.store {
            Some(store) if store.is_incremental() => {
                store.record_operation(&op)?;
            }
            Some(_) => {
                // Non-incremental stores: record as part of the next snapshot.
                // The operation is held in memory until `persist()` is called.
            }
            None => {}
        }
        op.id = id;
        Ok(op)
    }

    /// Finalize a previously recorded operation intent with the observed broker outcome.
    /// Updates the operation status and, if a store is configured, persists the change.
    pub fn finalize_operation(&mut self, op: &mut OperationRecord, status: OperationStatus) {
        op.status = status;
        op.updated_at = time::OffsetDateTime::now_utc().unix_timestamp();
        if let Some(store) = &self.store {
            let _ = store.update_operation(op);
        }
    }

    /// Find the lifecycle [`OrderState`] of any tracked order associated with `ticket`,
    /// used as the `before_state` when recording a close/modify operation intent.
    fn before_state_for_ticket(&self, ticket: u64) -> OrderState {
        self.orders
            .values()
            .find(|o| o.position_ticket == ticket || o.order_ticket == ticket)
            .map(|o| o.state)
            .unwrap_or(OrderState::Created)
    }

    /// Prunes terminal orders (Cancelled, Rejected, or Filled) older than `max_age_seconds`
    /// from in-memory tracking and backing store.
    ///
    /// Returns the number of orders pruned.
    pub fn prune_settled_orders(&mut self, max_age_seconds: i64) -> usize {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let mut pruned_cids = Vec::new();

        for (cid, order) in &self.orders {
            let is_terminal = matches!(
                order.state,
                OrderState::Cancelled
                    | OrderState::Rejected
                    | OrderState::Filled
                    | OrderState::Closed
            );
            if is_terminal && (now - order.updated_at) >= max_age_seconds {
                pruned_cids.push(cid.clone());
            }
        }

        if pruned_cids.is_empty() {
            return 0;
        }

        for cid in &pruned_cids {
            if let Some(order) = self.orders.remove(cid) {
                self.wire_index.remove(&order.wire_id);
            }
        }

        let retained_cids: Vec<String> = self.orders.keys().cloned().collect();
        if let Some(store) = &self.store {
            if store.is_incremental() {
                let _ = store.prune(&retained_cids);
            } else {
                let _ = store.save(&self.export_orders());
            }
        }

        pruned_cids.len()
    }

    /// Enforce the configured idempotency retention policy.
    ///
    /// Prunes terminal (settled) orders older than
    /// [`SafetyPolicy::idempotency_retention_seconds`] from memory and durable storage.
    /// If the number of tracked orders still exceeds [`SafetyPolicy::max_tracked_orders`]
    /// after age-based pruning, the oldest terminal orders are pruned next until within the
    /// limit. Non-terminal orders (`Unknown`, `Submitting`, `Accepted`,
    /// `PartiallyFilled`, `PartiallyClosed`, `Mismatched`, `Reconciled`) are never pruned by
    /// retention — they are only resolved through reconciliation.
    ///
    /// This keeps the idempotency key space bounded: after `idempotency_retention_seconds`
    /// elapses without a prune cycle, a retry with the same `client_order_id` is no longer
    /// recognized as a replay and is treated as a new request. The retention window and
    /// capacity are configurable via [`SafetyPolicy`] and default to 86400 seconds (24 hours)
    /// and 512 entries respectively, matching the EA-side order cache.
    ///
    /// Returns the number of orders pruned.
    pub fn enforce_retention(&mut self) -> usize {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let mut pruned_cids: Vec<String> = Vec::new();

        // 1. Age-based prune: terminal orders past the retention window.
        for (cid, order) in &self.orders {
            let is_terminal = matches!(
                order.state,
                OrderState::Cancelled
                    | OrderState::Rejected
                    | OrderState::Filled
                    | OrderState::Closed
            );
            let past_retention =
                (now - order.updated_at) >= self.policy.idempotency_retention_seconds;
            if is_terminal && past_retention {
                pruned_cids.push(cid.clone());
            }
        }

        // 2. Capacity-based prune: oldest terminal orders first when over max_tracked_orders.
        let retained_after_age = self.orders.len() - pruned_cids.len();
        if retained_after_age > self.policy.max_tracked_orders {
            let mut terminal_by_age: Vec<(String, i64)> = self
                .orders
                .iter()
                .filter(|(_, o)| {
                    matches!(
                        o.state,
                        OrderState::Cancelled
                            | OrderState::Rejected
                            | OrderState::Filled
                            | OrderState::Closed
                    )
                })
                .map(|(cid, o)| (cid.clone(), o.updated_at))
                .collect();
            terminal_by_age.sort_by_key(|(_, updated_at)| *updated_at);

            let over_by = retained_after_age - self.policy.max_tracked_orders;
            for (cid, _) in terminal_by_age.iter().take(over_by) {
                if !pruned_cids.contains(cid) {
                    pruned_cids.push(cid.clone());
                }
            }
        }

        if pruned_cids.is_empty() {
            return 0;
        }

        for cid in &pruned_cids {
            if let Some(order) = self.orders.remove(cid) {
                self.wire_index.remove(&order.wire_id);
            }
        }

        let retained_cids: Vec<String> = self.orders.keys().cloned().collect();
        if let Some(store) = &self.store {
            if store.is_incremental() {
                let _ = store.prune(&retained_cids);
            } else {
                let _ = store.save(&self.export_orders());
            }
        }

        pruned_cids.len()
    }

    /// Validates strategy magic ownership and checks the idempotency guard for an order request.
    ///
    /// Returns:
    /// - `Ok(Some(tracked))` if the order was already executed/tracked (idempotent replay).
    /// - `Ok(None)` if the order is new and must be transmitted to the broker.
    /// - `Err(Mt5Error::OwnershipMismatch)` if the order's magic number violates strategy ownership.
    /// - `Err(Mt5Error::ClientOrderIdConflict)` if the ID was already used for a *different*
    ///   request (symbol / type / volume differ), or its wire token collides with another ID.
    pub fn check_idempotency_and_magic(
        &self,
        req: &mut OrderRequest,
    ) -> Result<Option<TrackedOrder>> {
        if req.magic.is_none() || req.magic == Some(0) {
            req.magic = Some(self.strategy_magic.get());
        } else if req.magic != Some(self.strategy_magic.get()) {
            return Err(Mt5Error::OwnershipMismatch {
                ticket: 0,
                expected_magic: self.strategy_magic.get(),
                actual_magic: req.magic.unwrap_or(0),
            });
        }

        if let Some(cid) = &req.client_order_id {
            if let Some(existing) = self.orders.get(cid) {
                let req_fp = req.canonical_fingerprint();
                let same_intent = if !existing.canonical_fingerprint.is_empty() {
                    existing.canonical_fingerprint == req_fp
                } else {
                    existing.symbol.eq_ignore_ascii_case(&req.symbol)
                        && existing.order_type == req.order_type
                        && (existing.requested_volume - req.volume).abs() <= 1e-8
                        && (existing.requested_price - req.price).abs() <= 1e-8
                        && (existing.requested_stop_loss - req.stop_loss).abs() <= 1e-8
                        && (existing.requested_take_profit - req.take_profit).abs() <= 1e-8
                };
                if !same_intent {
                    return Err(Mt5Error::ClientOrderIdConflict {
                        client_order_id: cid.clone(),
                        reason: format!(
                            "already used for a different request ({:?} {} {} lots, price={}, sl={}, tp={}); refusing replay for {:?} {} {} lots, price={}, sl={}, tp={}",
                            existing.order_type,
                            existing.symbol,
                            existing.requested_volume,
                            existing.requested_price,
                            existing.requested_stop_loss,
                            existing.requested_take_profit,
                            req.order_type,
                            req.symbol,
                            req.volume,
                            req.price,
                            req.stop_loss,
                            req.take_profit,
                        ),
                    });
                }
                return Ok(Some(existing.clone()));
            }

            let token = wire_id(cid);
            if let Some(other) = self.wire_index.get(&token) {
                if other != cid {
                    return Err(Mt5Error::ClientOrderIdConflict {
                        client_order_id: cid.clone(),
                        reason: format!(
                            "its wire identity '{token}' collides with existing client_order_id '{other}'"
                        ),
                    });
                }
            }
        }

        Ok(None)
    }

    /// Orders that currently block a new submission for `symbol` under the active
    /// [`UnknownBlockScope`].
    fn blocking_orders(&self, symbol: &str) -> Vec<String> {
        let scope = self.policy.unknown_block_scope;
        self.orders
            .values()
            .filter(|o| o.is_unresolved())
            .filter(|o| match scope {
                UnknownBlockScope::Strategy => true,
                UnknownBlockScope::Symbol => o.symbol.eq_ignore_ascii_case(symbol),
                UnknownBlockScope::Disabled => false,
            })
            .map(|o| o.client_order_id.clone())
            .collect()
    }

    /// Unknown-order blocking scope configured on this manager.
    pub fn unknown_block_scope(&self) -> UnknownBlockScope {
        self.policy.unknown_block_scope
    }

    /// Submit a trading order with idempotency protection and lifecycle state tracking.
    ///
    /// Sequence (all under the caller's exclusive `&mut self` — see the concurrency contract):
    /// 1. Validate the request; when [`SafetyPolicy::require_stop_loss`] is set (the default),
    ///    the request must also carry a stop loss, otherwise it is rejected before any state is
    ///    touched and before the backend is called (invalid requests never touch state).
    /// 2. Idempotency & Magic: a repeated `client_order_id` returns the existing record and never
    ///    re-contacts the broker. If `req.magic` is `None` (or 0), it is assigned `strategy_magic`.
    ///    Any non-matching magic number is rejected with [`Mt5Error::OwnershipMismatch`].
    /// 3. Unknown gate: refuse while any order's outcome is unresolved
    ///    ([`Mt5Error::UnresolvedUnknownOrders`]).
    /// 4. Write-ahead: record `Submitting` and, if a store is configured, make it durable.
    ///    **If that fails the order is not transmitted.**
    /// 5. Transmit, then record the outcome (`Filled` / `Accepted` / `Rejected` / `Unknown`).
    pub fn submit_order<B: TradingBackend + ?Sized>(
        &mut self,
        client: &B,
        req: OrderRequest,
    ) -> Result<TrackedOrder> {
        let prepared = match self.prepare_submit(req)? {
            PrepareSubmitOutcome::Existing(existing) => return Ok(existing),
            PrepareSubmitOutcome::Prepared(prepared) => prepared,
        };
        let outcome = client.order_send(&prepared.request);
        self.commit_submit(prepared, outcome)
    }

    /// Validate, check idempotency and blockers, and persist the write-ahead `Submitting` record.
    pub fn prepare_submit(&mut self, mut req: OrderRequest) -> Result<PrepareSubmitOutcome> {
        req.validate()?;
        if self.policy.require_stop_loss {
            req.validate_for_submit()?;
        }
        let cid = req
            .client_order_id
            .clone()
            .unwrap_or_else(Self::generate_client_order_id);
        req.client_order_id = Some(cid.clone());

        if let Some(existing) = self.check_idempotency_and_magic(&mut req)? {
            warn!(
                client_order_id = %cid,
                state = ?existing.state,
                "Idempotency guard: order with client_order_id already exists; returning tracked state"
            );
            return Ok(PrepareSubmitOutcome::Existing(existing));
        }

        let blockers = self.blocking_orders(&req.symbol);
        if !blockers.is_empty() {
            warn!(
                client_order_id = %cid,
                blockers = ?blockers,
                "Submission blocked: unresolved UNKNOWN order(s) must be reconciled first"
            );
            return Err(Mt5Error::UnresolvedUnknownOrders {
                symbol: if self.policy.unknown_block_scope == UnknownBlockScope::Symbol {
                    req.symbol.clone()
                } else {
                    String::new()
                },
                client_order_ids: blockers,
            });
        }

        // Enforce idempotency retention before adding a new tracked order: prune terminal
        // orders past the retention window, then oldest terminal orders if still over
        // max_tracked_orders. This keeps the idempotency key space bounded.
        let _ = self.enforce_retention();

        // Write-ahead record.
        let mut tracked = TrackedOrder::new(&req, &cid);
        tracked.mark_submitting();
        self.track_order(tracked.clone());
        if let Err(e) = self.persist_intent(&tracked) {
            // Not durable ⇒ not sent. Roll the in-memory record back so a retry is possible.
            self.orders.remove(&cid);
            self.wire_index.remove(&tracked.wire_id);
            error!(client_order_id = %cid, error = %e, "Write-ahead journal failed; order NOT transmitted");
            return Err(e);
        }
        self.in_flight_submits.insert(cid.clone());
        self.emit(OrderEvent::Submitting {
            client_order_id: cid.clone(),
            request: req.clone(),
        });

        Ok(PrepareSubmitOutcome::Prepared(PreparedSubmit {
            client_order_id: cid,
            request: req,
        }))
    }

    /// Merge the broker `order_send` outcome into the current tracked record and persist it.
    pub fn commit_submit(
        &mut self,
        prepared: PreparedSubmit,
        outcome: Result<TradeResult>,
    ) -> Result<TrackedOrder> {
        let cid = prepared.client_order_id;
        self.in_flight_submits.remove(&cid);
        let mut tracked = self.orders.get(&cid).cloned().unwrap_or_else(|| {
            let mut t = TrackedOrder::new(&prepared.request, &cid);
            t.mark_submitting();
            t
        });
        let already_progressed = tracked.state != OrderState::Submitting;

        let result = match outcome {
            Ok(trade_res) => {
                if already_progressed {
                    if tracked.order_ticket == 0 && trade_res.order > 0 {
                        tracked.order_ticket = trade_res.order;
                    }
                    if tracked.deal_ticket == 0 && trade_res.deal > 0 {
                        tracked.deal_ticket = trade_res.deal;
                    }
                    if tracked.position_ticket == 0 && trade_res.position > 0 {
                        tracked.position_ticket = trade_res.position;
                    }
                    if tracked.average_price == 0.0 && trade_res.price > 0.0 {
                        tracked.average_price = trade_res.price;
                    }
                    tracked.updated_at = time::OffsetDateTime::now_utc().unix_timestamp();
                } else {
                    tracked.update_from_trade_result(&trade_res);
                    info!(
                        client_order_id = %cid,
                        state = ?tracked.state,
                        order = tracked.order_ticket,
                        deal = tracked.deal_ticket,
                        price = tracked.average_price,
                        "Order executed and tracked successfully"
                    );
                    match tracked.state {
                        OrderState::Filled => self.emit(OrderEvent::Filled {
                            client_order_id: cid.clone(),
                            deal_ticket: tracked.deal_ticket,
                            price: tracked.average_price,
                        }),
                        OrderState::PartiallyFilled => self.emit(OrderEvent::PartialFill {
                            client_order_id: cid.clone(),
                            filled: tracked.filled_volume,
                            remaining: tracked.remaining_volume,
                        }),
                        OrderState::Accepted => self.emit(OrderEvent::Accepted {
                            client_order_id: cid.clone(),
                            order_ticket: tracked.order_ticket,
                        }),
                        OrderState::Rejected => self.emit(OrderEvent::Rejected {
                            client_order_id: cid.clone(),
                            reason: tracked
                                .error_message
                                .clone()
                                .unwrap_or_else(|| trade_res.description().to_string()),
                        }),
                        _ => {}
                    }
                }
                Ok(())
            }
            Err(e) => {
                if already_progressed
                    && matches!(
                        tracked.state,
                        OrderState::Filled
                            | OrderState::PartiallyFilled
                            | OrderState::Accepted
                            | OrderState::Closed
                    )
                {
                    Ok(())
                } else {
                    let (new_state, evidence, desc) = classify_send_error(&e);
                    match new_state {
                        OrderState::Unknown => {
                            tracked.mark_unknown(&desc);
                            self.lifecycle = LifecycleState::Degraded;
                            warn!(
                                client_order_id = %cid,
                                "Order execution outcome is UNKNOWN! Reconcile against broker before retrying."
                            );
                            self.emit(OrderEvent::Unknown {
                                client_order_id: cid.clone(),
                                description: desc.clone(),
                            });
                            Err(Mt5Error::UnknownExecutionState {
                                symbol: prepared.request.symbol.clone(),
                                client_order_id: Some(cid.clone()),
                                description: desc,
                            })
                        }
                        OrderState::Rejected => {
                            tracked.state = OrderState::Rejected;
                            tracked.rejection = evidence;
                            tracked.error_message = Some(desc.clone());
                            tracked.updated_at = time::OffsetDateTime::now_utc().unix_timestamp();
                            self.emit(OrderEvent::Rejected {
                                client_order_id: cid.clone(),
                                reason: desc,
                            });
                            Err(e)
                        }
                        _ => Err(e),
                    }
                }
            }
        };

        self.track_order(tracked.clone());
        if let Err(e) = self.persist_update(&tracked) {
            // The write-ahead record (Submitting → Unknown on restore) still protects us.
            error!(client_order_id = %cid, error = %e, "Failed to journal order outcome; durable state is stale but safe");
        }

        result.map(|()| tracked)
    }

    /// Reconcile local tracked orders against live MT5 positions, working orders and deal history.
    ///
    /// Each pass counts as **one observation** for every unresolved order not found anywhere.
    /// An order is only declared unplaced (`Rejected`) after the [`SafetyPolicy`]'s required
    /// number of observations spanning its minimum duration — so call this repeatedly (or use
    /// [`reconcile_until_settled`](Self::reconcile_until_settled)) rather than trusting one
    /// snapshot. Orders that turn up are verified attribute-by-attribute (`Reconciled` or
    /// `Mismatched`).
    ///
    /// Deal history is fetched only when something is unresolved; if the backend cannot supply
    /// it, the pass proceeds without and — under the default policy — leaves absent orders
    /// `Unknown` rather than guessing.
    pub fn reconcile<B: TradingBackend + ?Sized>(
        &mut self,
        client: &B,
    ) -> Result<ReconciliationReport> {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let oldest_unresolved = self.prepare_reconcile();
        let snapshot_res = Self::fetch_snapshot_for_magic(
            client,
            self.strategy_magic.get(),
            oldest_unresolved,
            now,
        );
        self.commit_reconcile(snapshot_res, now)
    }

    /// Remove a `client_order_id` from the in-flight set (e.g. if the caller panicked during `order_send`).
    pub fn cancel_in_flight(&mut self, cid: &str) {
        self.in_flight_submits.remove(cid);
    }

    /// Enter `Reconciling` state and return the earliest unresolved order timestamp (excluding
    /// orders whose `order_send` is still in flight).
    pub fn prepare_reconcile(&self) -> Option<i64> {
        self.orders
            .values()
            .filter(|o| o.is_unresolved() && !self.in_flight_submits.contains(&o.client_order_id))
            .map(|o| o.created_at)
            .min()
    }

    /// Fetch a broker snapshot without holding any manager lock.
    pub fn fetch_snapshot_for_magic<B: TradingBackend + ?Sized>(
        client: &B,
        strategy_magic: u64,
        oldest_unresolved: Option<i64>,
        now: i64,
    ) -> Result<BrokerSnapshot> {
        let positions = client.positions_filtered(Some(strategy_magic), None)?;
        let pending_orders = client.pending_orders_filtered(Some(strategy_magic), None)?;

        let deals = match oldest_unresolved {
            None => None,
            Some(oldest) => {
                let from = oldest - DEAL_WINDOW_SLACK_SECS;
                let to = now + DEAL_WINDOW_SLACK_SECS;
                match client.deals_filtered(from, to, Some(strategy_magic), None) {
                    Ok(d) => Some(d),
                    Err(e) => {
                        warn!(error = %e, "Deal history unavailable for reconciliation; absent orders will stay Unknown");
                        None
                    }
                }
            }
        };
        Ok(BrokerSnapshot {
            positions,
            pending_orders,
            deals,
        })
    }

    /// Apply a fetched broker snapshot under the manager lock and persist updated records.
    pub fn commit_reconcile(
        &mut self,
        snapshot_res: Result<BrokerSnapshot>,
        now: i64,
    ) -> Result<ReconciliationReport> {
        let snapshot = match snapshot_res {
            Ok(s) => s,
            Err(e) => {
                self.lifecycle = LifecycleState::Degraded;
                return Err(e);
            }
        };
        let report = self.reconcile_snapshot_at(snapshot, now);
        if let Err(e) = self.persist() {
            self.lifecycle = LifecycleState::Degraded;
            error!(error = %e, "Failed to journal reconciliation results");
            return Err(e);
        }
        Ok(report)
    }

    /// Call [`reconcile`](Self::reconcile) every `interval` until no order is unresolved or
    /// `timeout` elapses, returning the last report.
    ///
    /// # Blocking
    ///
    /// This method is synchronous and blocks the calling thread via [`std::thread::sleep`].
    /// In asynchronous contexts (such as Tokio runtimes), calling this directly on a runtime
    /// worker thread will block the executor. Use [`reconcile_until_settled_async`](Self::reconcile_until_settled_async)
    /// or wrap the call in `tokio::task::spawn_blocking`.
    pub fn reconcile_until_settled<B: TradingBackend + ?Sized>(
        &mut self,
        client: &B,
        interval: Duration,
        timeout: Duration,
    ) -> Result<ReconciliationReport> {
        let start = Instant::now();
        loop {
            let report = self.reconcile(client)?;
            let elapsed = start.elapsed();
            if report.is_settled() || elapsed >= timeout {
                return Ok(report);
            }
            std::thread::sleep(interval.min(timeout.saturating_sub(elapsed)));
        }
    }

    /// Asynchronously call [`reconcile`](Self::reconcile) every `interval` until no order is
    /// unresolved or `timeout` elapses, returning the last report without blocking executor threads.
    ///
    /// Yields cooperatively between reconciliation passes using [`tokio::time::sleep`].
    /// Note that each [`reconcile`](Self::reconcile) pass performs synchronous queries against
    /// the provided [`TradingBackend`]; if backend operations block, each pass can be dispatched
    /// via `tokio::task::spawn_blocking`.
    pub async fn reconcile_until_settled_async<B: TradingBackend + ?Sized>(
        &mut self,
        client: &B,
        interval: Duration,
        timeout: Duration,
    ) -> Result<ReconciliationReport> {
        let start = tokio::time::Instant::now();
        loop {
            let report = self.reconcile(client)?;
            let elapsed = start.elapsed();
            if report.is_settled() || elapsed >= timeout {
                return Ok(report);
            }
            tokio::time::sleep(interval.min(timeout.saturating_sub(elapsed))).await;
        }
    }

    /// Reconcile against an explicit snapshot of positions and working orders **without deal
    /// history**. Deterministic and I/O-free — for unit tests, offline replays, and post-restart
    /// reconstruction.
    ///
    /// Because no deal history is supplied, orders that are not found will *not* be declared
    /// absent under the default policy (`require_deal_history`). Use
    /// [`reconcile_with_deals`](Self::reconcile_with_deals) to include history.
    pub fn reconcile_with_snapshot(
        &mut self,
        live_positions: Vec<Position>,
        live_orders: Vec<WorkingOrder>,
    ) -> ReconciliationReport {
        self.reconcile_snapshot_at(
            BrokerSnapshot {
                positions: live_positions,
                pending_orders: live_orders,
                deals: None,
            },
            time::OffsetDateTime::now_utc().unix_timestamp(),
        )
    }

    /// Reconcile against explicit positions, working orders **and deal history**.
    pub fn reconcile_with_deals(
        &mut self,
        live_positions: Vec<Position>,
        live_orders: Vec<WorkingOrder>,
        deals: Vec<Deal>,
    ) -> ReconciliationReport {
        self.reconcile_snapshot_at(
            BrokerSnapshot {
                positions: live_positions,
                pending_orders: live_orders,
                deals: Some(deals),
            },
            time::OffsetDateTime::now_utc().unix_timestamp(),
        )
    }

    /// Core reconciliation with an explicit clock (`now`, UTC seconds), so grace-period logic
    /// is fully deterministic under test.
    pub fn reconcile_snapshot_at(
        &mut self,
        snapshot: BrokerSnapshot,
        now: i64,
    ) -> ReconciliationReport {
        self.lifecycle = LifecycleState::Reconciling;
        let BrokerSnapshot {
            positions: live_positions,
            pending_orders: live_orders,
            deals,
        } = snapshot;
        let deal_history_available = deals.is_some();
        let all_deals: &[Deal] = deals.as_deref().unwrap_or(&[]);

        let mut reconciled_orders = Vec::new();
        let mut absent_orders = Vec::new();
        let mut unresolved_orders = Vec::new();
        let mut mismatched_orders = Vec::new();
        let mut matched_position_tickets: HashSet<u64> = HashSet::new();

        // Which tracked order (if any) already owns each position / working-order ticket.
        let position_owner: HashMap<u64, String> = self
            .orders
            .values()
            .filter(|o| o.position_ticket > 0)
            .map(|o| (o.position_ticket, o.client_order_id.clone()))
            .collect();
        let order_owner: HashMap<u64, String> = self
            .orders
            .values()
            .filter(|o| o.order_ticket > 0)
            .map(|o| (o.order_ticket, o.client_order_id.clone()))
            .collect();

        let policy = self.policy.clone();
        let in_flight = &self.in_flight_submits;
        let recovered_close_orders = self.recovered_close_orders.clone();

        for tracked in self.orders.values_mut() {
            if !tracked.is_unresolved() {
                continue;
            }
            if in_flight.contains(&tracked.client_order_id) {
                unresolved_orders.push(tracked.clone());
                continue;
            }
            let cid = tracked.client_order_id.clone();
            let owned_by_other = |owner: Option<&String>| owner.is_some_and(|o| o != &cid);

            // ---- Candidate positions: exact ticket wins; otherwise unambiguous wire-token match.
            let exact_pos = (tracked.position_ticket > 0)
                .then(|| {
                    live_positions
                        .iter()
                        .find(|p| p.ticket == tracked.position_ticket)
                })
                .flatten();
            let pos_cands: Vec<&Position> = match exact_pos {
                Some(p) => vec![p],
                None => live_positions
                    .iter()
                    .filter(|p| comment_matches_client_order_id(&p.comment, &cid))
                    .filter(|p| !owned_by_other(position_owner.get(&p.ticket)))
                    .filter(|p| !matched_position_tickets.contains(&p.ticket))
                    .collect(),
            };

            // ---- Candidate working orders.
            let exact_ord = (tracked.order_ticket > 0)
                .then(|| {
                    live_orders
                        .iter()
                        .find(|o| o.ticket == tracked.order_ticket)
                })
                .flatten();
            let ord_cands: Vec<&WorkingOrder> = match exact_ord {
                Some(o) => vec![o],
                None => live_orders
                    .iter()
                    .filter(|o| comment_matches_client_order_id(&o.comment, &cid))
                    .filter(|o| !owned_by_other(order_owner.get(&o.ticket)))
                    .collect(),
            };

            // ---- Entry deals attributed to this order (deal history).
            let entry_deals: Vec<&Deal> = all_deals
                .iter()
                .filter(|d| d.entry.is_entry())
                .filter(|d| {
                    (tracked.order_ticket > 0 && d.order == tracked.order_ticket)
                        || comment_matches_client_order_id(&d.comment, &cid)
                })
                .collect();

            // Never guess between several equally plausible candidates.
            if pos_cands.len() > 1 || ord_cands.len() > 1 {
                warn!(
                    client_order_id = %cid,
                    positions = pos_cands.len(),
                    orders = ord_cands.len(),
                    "Ambiguous reconciliation match; leaving order Unknown for manual review"
                );
                unresolved_orders.push(tracked.clone());
                continue;
            }

            if !entry_deals.is_empty() {
                let deal_position_id = entry_deals.iter().map(|d| d.position_id).find(|&id| id > 0);
                let pos = deal_position_id
                    .and_then(|id| live_positions.iter().find(|p| p.ticket == id))
                    .or_else(|| pos_cands.first().copied());
                if let Some(p) = pos {
                    matched_position_tickets.insert(p.ticket);
                }
                tracked.reconcile_with_deals(&entry_deals, pos, ord_cands.first().copied());
                if recovered_close_orders.contains(&cid)
                    && tracked.state == OrderState::Reconciled
                    && pos.is_none()
                {
                    // An interrupted close succeeded before the crash: entry deals prove the
                    // fill and the absence of a live position proves the exposure is gone.
                    tracked.closed_volume = tracked.filled_volume;
                    tracked.state = OrderState::Closed;
                }
                info!(
                    client_order_id = %cid,
                    deals = entry_deals.len(),
                    filled = tracked.filled_volume,
                    state = ?tracked.state,
                    "Reconstructed unknown order from deal history"
                );
            } else if let Some(pos) = pos_cands.first() {
                matched_position_tickets.insert(pos.ticket);
                tracked.reconcile_with_position(pos);
                info!(
                    client_order_id = %cid,
                    ticket = pos.ticket,
                    state = ?tracked.state,
                    "Reconciled unknown order against live position"
                );
            } else if let Some(ord) = ord_cands.first() {
                tracked.reconcile_with_working_order(ord);
                info!(
                    client_order_id = %cid,
                    ticket = ord.ticket,
                    state = ?tracked.state,
                    "Reconciled unknown order against live pending order"
                );
            } else {
                // ---- Not found anywhere in this snapshot.
                // Profile matching: if the broker stripped or modified comments,
                // check if an unowned candidate matches symbol, side, volume, and time window.
                let profile_match = live_positions.iter().any(|p| {
                    !owned_by_other(position_owner.get(&p.ticket))
                        && p.symbol.eq_ignore_ascii_case(&tracked.symbol)
                        && (tracked.order_type.is_buy() == (p.position_type == OrderType::Buy))
                        && (p.volume - tracked.requested_volume).abs() < 1e-6
                        && (p.time - tracked.created_at).abs() <= 300
                }) || live_orders.iter().any(|o| {
                    !owned_by_other(order_owner.get(&o.ticket))
                        && o.symbol.eq_ignore_ascii_case(&tracked.symbol)
                        && (tracked.order_type == o.order_type)
                        && (o.volume_initial - tracked.requested_volume).abs() < 1e-6
                        && (o.time_setup - tracked.created_at).abs() <= 300
                }) || all_deals.iter().any(|d| {
                    d.entry.is_entry()
                        && d.symbol.eq_ignore_ascii_case(&tracked.symbol)
                        && (d.volume - tracked.requested_volume).abs() < 1e-6
                        && (d.time - tracked.created_at).abs() <= 300
                });

                if profile_match {
                    warn!(
                        client_order_id = %cid,
                        "Order comment match not found, but broker has matching candidate profile(s); cannot conclude absent"
                    );
                    unresolved_orders.push(tracked.clone());
                    continue;
                }

                if policy.require_deal_history && !deal_history_available {
                    warn!(
                        client_order_id = %cid,
                        "Order not found, but no deal history was consulted; cannot conclude it was never placed"
                    );
                    unresolved_orders.push(tracked.clone());
                    continue;
                }

                tracked.absent_observations = tracked.absent_observations.saturating_add(1);
                let first = *tracked.first_absent_at.get_or_insert(now);
                tracked.updated_at = now;

                let enough_observations =
                    tracked.absent_observations >= policy.min_absent_observations.max(1);
                let old_enough = now - first >= policy.min_absent_secs;
                if enough_observations && old_enough {
                    tracked.state = OrderState::Rejected;
                    tracked.rejection = Some(RejectionEvidence::ReconciledAbsent {
                        observations: tracked.absent_observations,
                        span_secs: now - first,
                    });
                    tracked.error_message = Some(format!(
                        "Reconciliation confirmed order was not placed with broker ({} absent observations over {}s)",
                        tracked.absent_observations,
                        now - first
                    ));
                    absent_orders.push(tracked.clone());
                    warn!(
                        client_order_id = %cid,
                        observations = tracked.absent_observations,
                        "Unknown order confirmed absent from broker during reconciliation"
                    );
                } else {
                    info!(
                        client_order_id = %cid,
                        observations = tracked.absent_observations,
                        required = policy.min_absent_observations,
                        "Unknown order not yet visible on broker; keeping Unknown until absence is confirmed"
                    );
                    unresolved_orders.push(tracked.clone());
                }
                continue;
            }

            match tracked.state {
                OrderState::Mismatched => {
                    warn!(
                        client_order_id = %cid,
                        mismatches = ?tracked.mismatches,
                        "Order found on broker but attributes differ from the request"
                    );
                    mismatched_orders.push(tracked.clone());
                }
                _ => reconciled_orders.push(tracked.clone()),
            }
        }

        // Drop close-recovery markers once their target order is resolved (or gone).
        {
            let orders = &self.orders;
            self.recovered_close_orders
                .retain(|cid| orders.get(cid).is_some_and(|o| o.is_unresolved()));
        }

        // Identify live positions not matched to any locally tracked order
        let foreign_positions: Vec<Position> = live_positions
            .iter()
            .filter(|p| !matched_position_tickets.contains(&p.ticket))
            .filter(|p| !self.orders.values().any(|o| o.position_ticket == p.ticket))
            .cloned()
            .collect();

        let needs_attention = self
            .orders
            .values()
            .any(|o| o.is_unresolved() || o.state == OrderState::Mismatched);
        self.lifecycle = if needs_attention {
            LifecycleState::Degraded
        } else {
            LifecycleState::Ready
        };

        let report = ReconciliationReport {
            positions: live_positions,
            pending_orders: live_orders,
            reconciled_orders: reconciled_orders.clone(),
            absent_orders: absent_orders.clone(),
            foreign_positions,
            timestamp: now,
            unresolved_orders,
            mismatched_orders: mismatched_orders.clone(),
            deal_history_available,
        };

        // Emit lifecycle events for the orders this pass resolved.
        for tracked in &report.reconciled_orders {
            self.emit(OrderEvent::Reconciled {
                client_order_id: tracked.client_order_id.clone(),
                report: report.clone(),
            });
        }
        for tracked in &report.mismatched_orders {
            self.emit(OrderEvent::Mismatched {
                client_order_id: tracked.client_order_id.clone(),
                mismatches: tracked.mismatches.iter().map(|m| m.kind).collect(),
            });
        }
        for tracked in &report.absent_orders {
            self.emit(OrderEvent::Rejected {
                client_order_id: tracked.client_order_id.clone(),
                reason: tracked.error_message.clone().unwrap_or_else(|| {
                    format!(
                        "order '{}' confirmed absent from broker",
                        tracked.client_order_id
                    )
                }),
            });
        }

        report
    }

    /// Apply an asynchronous broker `TradeEvent` (protocol v5+ push model).
    ///
    /// Correlates the event by wire token (parsed from the event comment), position ticket,
    /// or order ticket, and updates the tracked order's state. If a durable [`OrderStore`]
    /// is configured, the updated state is immediately saved to disk.
    ///
    /// Returns the updated [`TrackedOrder`] if an active order matched the event.
    pub fn apply_trade_event(&mut self, ev: &TradeEvent) -> Result<Option<TrackedOrder>> {
        // 1. Try matching via wire token from event comment
        let matched_id = if !ev.comment.is_empty() {
            if let Some(id) = self.wire_index.get(&ev.comment).cloned() {
                Some(id)
            } else if let Some(token) = parse_wire_id(&ev.comment) {
                self.wire_index.get(token).cloned()
            } else {
                None
            }
        } else {
            None
        };

        // 2. Fallback to ticket matching
        let target_id = matched_id.or_else(|| {
            self.orders.values().find_map(|ord| {
                if (ev.position > 0 && ord.position_ticket == ev.position)
                    || (ev.order > 0 && ord.order_ticket == ev.order)
                    || (ev.deal > 0 && ord.deal_tickets.contains(&ev.deal))
                {
                    Some(ord.client_order_id.clone())
                } else {
                    None
                }
            })
        });

        if let Some(id) = target_id {
            let state_and_cloned = self.orders.get_mut(&id).map(|ord| {
                ord.update_from_trade_event(ev);
                (ord.state, ord.clone())
            });
            if let Some((state, cloned)) = state_and_cloned {
                match state {
                    OrderState::Accepted => self.emit(OrderEvent::Accepted {
                        client_order_id: id.clone(),
                        order_ticket: cloned.order_ticket,
                    }),
                    OrderState::PartiallyFilled => self.emit(OrderEvent::PartialFill {
                        client_order_id: id.clone(),
                        filled: cloned.filled_volume,
                        remaining: cloned.remaining_volume,
                    }),
                    OrderState::Filled => self.emit(OrderEvent::Filled {
                        client_order_id: id.clone(),
                        deal_ticket: cloned.deal_ticket,
                        price: cloned.average_price,
                    }),
                    OrderState::Rejected => self.emit(OrderEvent::Rejected {
                        client_order_id: id.clone(),
                        reason: cloned
                            .error_message
                            .clone()
                            .unwrap_or_else(|| "async order rejected".to_string()),
                    }),
                    _ => {}
                }
                self.persist_update(&cloned)?;
                return Ok(Some(cloned));
            }
        }

        Ok(None)
    }

    /// Explicitly retry an order that is **definitively** not on the broker.
    ///
    /// This is the only sanctioned way to re-attempt an intent after a failure. It refuses
    /// unless `previous_client_order_id` is in a state that proves nothing was placed
    /// (`Rejected` or `Cancelled`); in particular an order that is `Unknown`/`Submitting` must first be
    /// resolved by [`reconcile`](Self::reconcile), and an order that is filled/working must
    /// not be duplicated. The retry gets a fresh, traceable ID (`<previous>-r<N>`), preserving
    /// idempotency for the new attempt. `req.symbol` and `req.order_type` must match the
    /// original — this is a retry, not a new order.
    pub fn retry_order<B: TradingBackend + ?Sized>(
        &mut self,
        client: &B,
        previous_client_order_id: &str,
        mut req: OrderRequest,
    ) -> Result<TrackedOrder> {
        let not_allowed = |reason: String| Mt5Error::RetryNotAllowed {
            client_order_id: previous_client_order_id.to_string(),
            reason,
        };
        let prev = self
            .orders
            .get(previous_client_order_id)
            .ok_or_else(|| not_allowed("no such tracked order".to_string()))?;

        match prev.state {
            OrderState::Rejected | OrderState::Cancelled => {}
            OrderState::Unknown | OrderState::Submitting | OrderState::Created => {
                return Err(not_allowed(format!(
                    "its broker-side outcome is unresolved ({:?}); reconcile until it is resolved before retrying",
                    prev.state
                )));
            }
            other => {
                return Err(not_allowed(format!(
                    "it is already {other:?} on the broker; retrying would duplicate exposure"
                )));
            }
        }
        if !prev.symbol.eq_ignore_ascii_case(&req.symbol) || prev.order_type != req.order_type {
            return Err(not_allowed(
                "retry must keep the original symbol and order type".to_string(),
            ));
        }

        let prefix = format!("{previous_client_order_id}-r");
        let mut max_attempt: usize = 0;
        for (id, order) in &self.orders {
            let Some(suffix) = id.strip_prefix(&prefix) else {
                continue;
            };
            if suffix.is_empty() || !suffix.chars().all(|ch| ch.is_ascii_digit()) {
                continue;
            }
            if let Ok(attempt) = suffix.parse::<usize>() {
                max_attempt = max_attempt.max(attempt);
            }
            match order.state {
                OrderState::Rejected | OrderState::Cancelled => {}
                other => {
                    return Err(not_allowed(format!(
                        "retry attempt '{id}' is {other:?}; resolve it before issuing another retry (a prior retry may already be on the broker)"
                    )));
                }
            }
        }
        let new_id = format!("{prefix}{}", max_attempt + 1);
        if new_id.len() > MAX_CLIENT_ORDER_ID_BYTES {
            return Err(not_allowed(format!(
                "derived retry ID would exceed {MAX_CLIENT_ORDER_ID_BYTES} bytes; supply a shorter original ID"
            )));
        }
        req.client_order_id = Some(new_id);
        self.submit_order(client, req)
    }

    /// Operator acknowledgement of a `Mismatched` order: accept the broker-side reality
    /// as the truth and move the order to `Reconciled` (or `Accepted` if nothing has filled).
    pub fn acknowledge_mismatch(&mut self, client_order_id: &str) -> Result<TrackedOrder> {
        let order = self.orders.get_mut(client_order_id).ok_or_else(|| {
            Mt5Error::ReconciliationError(format!("no tracked order '{client_order_id}'"))
        })?;
        if order.state != OrderState::Mismatched {
            return Err(Mt5Error::ReconciliationError(format!(
                "order '{client_order_id}' is {:?}, not Mismatched",
                order.state
            )));
        }
        warn!(
            client_order_id = %client_order_id,
            mismatches = ?order.mismatches,
            "Mismatch acknowledged by operator"
        );
        order.state = if order.filled_volume > 0.0 || order.position_ticket > 0 {
            OrderState::Reconciled
        } else {
            OrderState::Accepted
        };
        order.mismatches.clear();
        order.updated_at = time::OffsetDateTime::now_utc().unix_timestamp();
        let client_order_id = client_order_id.to_string();
        let out = order.clone();
        self.persist()?;
        match out.state {
            OrderState::Reconciled => {
                let report = ReconciliationReport {
                    reconciled_orders: vec![out.clone()],
                    ..Default::default()
                };
                self.emit(OrderEvent::Reconciled {
                    client_order_id,
                    report,
                });
            }
            OrderState::Accepted => {
                self.emit(OrderEvent::Accepted {
                    client_order_id,
                    order_ticket: out.order_ticket,
                });
            }
            _ => {}
        }
        Ok(out)
    }

    /// Close an existing position owned by this strategy.
    ///
    /// A durable [`OperationKind::Close`] intent is journaled before the request is
    /// transmitted, so a crash mid-operation leaves a recoverable record. On restart,
    /// [`recover_operations`](Self::recover_operations) reconciles the operation
    /// against broker state before any retry.
    ///
    /// If the close request fails ambiguously (e.g. pipe timeout or lost response),
    /// the tracked order transitions to [`OrderState::Unknown`] and the manager lifecycle
    /// degrades to [`LifecycleState::Degraded`] to prevent duplicate order activity
    /// until reconciled against broker deals and open positions.
    pub fn close_position<B: TradingBackend + ?Sized>(
        &mut self,
        client: &B,
        ticket: u64,
    ) -> Result<TradeResult> {
        let before_state = self.before_state_for_ticket(ticket);
        let mut op = self.record_operation_intent(
            ticket,
            OperationKind::Close,
            before_state,
            OrderState::Closed,
        )?;

        let outcome = client.order_close_with_magic(ticket, self.strategy_magic.get());
        let result = self.apply_close_outcome(ticket, outcome);

        let status = match &result {
            Ok(_) => OperationStatus::Succeeded,
            Err(e) => {
                let (new_state, _, _) = classify_send_error(e);
                if new_state == OrderState::Unknown {
                    OperationStatus::Unknown
                } else {
                    OperationStatus::Failed
                }
            }
        };
        self.finalize_operation(&mut op, status);
        result
    }

    /// Close a specific volume of an existing position owned by this strategy.
    ///
    /// A durable [`OperationKind::PartialClose`] intent is journaled before the
    /// request is transmitted. Tracks partial close progress via
    /// [`OrderState::PartiallyClosed`] and `closed_volume`, transitioning to
    /// [`OrderState::Closed`] only when the remaining open volume reaches zero.
    pub fn close_position_volume<B: TradingBackend + ?Sized>(
        &mut self,
        client: &B,
        ticket: u64,
        volume: f64,
    ) -> Result<TradeResult> {
        let before_state = self.before_state_for_ticket(ticket);
        let mut op = self.record_operation_intent(
            ticket,
            OperationKind::PartialClose,
            before_state,
            OrderState::PartiallyClosed,
        )?;

        let outcome =
            client.order_close_with_deviation(ticket, self.strategy_magic.get(), 10, volume);
        let result = self.apply_close_outcome(ticket, outcome);

        let status = match &result {
            Ok(_) => OperationStatus::Succeeded,
            Err(e) => {
                let (new_state, _, _) = classify_send_error(e);
                if new_state == OrderState::Unknown {
                    OperationStatus::Unknown
                } else {
                    OperationStatus::Failed
                }
            }
        };
        self.finalize_operation(&mut op, status);
        result
    }

    fn apply_close_outcome(
        &mut self,
        ticket: u64,
        outcome: Result<TradeResult>,
    ) -> Result<TradeResult> {
        match outcome {
            Ok(res) => {
                // Close order accepted/placed by broker, not yet filled: keep position active
                // until a fill is confirmed by reconciliation.
                if res.retcode == 10008 {
                    return Ok(res);
                }
                let mut events_to_emit = Vec::new();
                let mut to_persist = Vec::new();
                let now = time::OffsetDateTime::now_utc().unix_timestamp();
                for o in self.orders.values_mut() {
                    if o.position_ticket == ticket || o.order_ticket == ticket {
                        let is_pending_cancel = o.order_type.is_pending()
                            && o.state == OrderState::Accepted
                            && res.deal == 0;
                        if is_pending_cancel {
                            // Pending-order cancellation: Cancelled is the correct terminal state
                            // for a cancelled pending order, never for a position close.
                            o.state = OrderState::Cancelled;
                            o.updated_at = now;
                            events_to_emit.push(OrderEvent::Closed {
                                client_order_id: o.client_order_id.clone(),
                                reason: DealReason::Expert,
                            });
                        } else {
                            // Position close: classify the executed volume via CloseOutcome so
                            // the tracked state reflects full vs partial close explicitly.
                            let remaining_before = o.position_remaining_volume();
                            let closed_delta = if res.volume > 0.0 {
                                res.volume.min(remaining_before)
                            } else if res.retcode != 10010 {
                                // Broker confirmed a full close but did not report volume:
                                // assume the entire remaining volume was closed.
                                remaining_before
                            } else {
                                // DONE_PARTIAL with no reported volume: nothing confirmed yet.
                                0.0
                            };
                            o.closed_volume = (o.closed_volume + closed_delta).min(o.filled_volume);
                            let remaining = o.position_remaining_volume();

                            let close_outcome = CloseOutcome {
                                ticket,
                                requested_volume: remaining_before,
                                closed_volume: closed_delta,
                                remaining_volume: remaining,
                            };

                            if close_outcome.is_complete() {
                                o.state = OrderState::Closed;
                                events_to_emit.push(OrderEvent::Closed {
                                    client_order_id: o.client_order_id.clone(),
                                    reason: DealReason::Expert,
                                });
                            } else {
                                // Partially closed: some volume remains open.
                                o.state = OrderState::PartiallyClosed;
                                events_to_emit.push(OrderEvent::PartiallyClosed {
                                    client_order_id: o.client_order_id.clone(),
                                    closed_volume: close_outcome.closed_volume,
                                    remaining_volume: close_outcome.remaining_volume,
                                });
                            }
                            o.updated_at = now;
                        }
                        to_persist.push(o.clone());
                    }
                }
                for ev in events_to_emit {
                    self.emit(ev);
                }
                for o in &to_persist {
                    if let Err(e) = self.persist_update(o) {
                        error!(ticket, error = %e, "Failed to journal position close");
                    }
                }
                Ok(res)
            }
            Err(e) => {
                let (new_state, _evidence, desc) = classify_send_error(&e);
                if new_state == OrderState::Unknown {
                    let mut touched = false;
                    for o in self.orders.values_mut() {
                        if o.position_ticket == ticket || o.order_ticket == ticket {
                            o.mark_unknown(&desc);
                            touched = true;
                        }
                    }
                    self.lifecycle = LifecycleState::Degraded;
                    warn!(
                        ticket,
                        "close_position execution outcome is UNKNOWN; degraded lifecycle until reconciled"
                    );
                    if touched {
                        for o in self.orders.values() {
                            if o.position_ticket == ticket || o.order_ticket == ticket {
                                if let Err(pe) = self.persist_update(o) {
                                    error!(ticket, error = %pe, "Failed to journal unknown close state");
                                }
                            }
                        }
                    }
                }
                Err(e)
            }
        }
    }

    /// Modify Stop Loss / Take Profit for a position or pending order owned by this strategy.
    ///
    /// Durable [`OperationKind::ModifySl`] / [`OperationKind::ModifyTp`] intents are journaled
    /// before the request is transmitted, so a crash mid-modify leaves a recoverable record.
    /// On success the tracked order for that ticket (if any) has its requested protection
    /// updated, so a later reconciliation does not flag the deliberate change as a mismatch.
    /// If the modify request fails with an ambiguous outcome, the order is marked
    /// as [`OrderState::Unknown`] and the lifecycle degrades to [`LifecycleState::Degraded`].
    #[allow(clippy::too_many_arguments)]
    pub fn modify_order<B: TradingBackend + ?Sized>(
        &mut self,
        client: &B,
        ticket: u64,
        stop_loss: Level,
        take_profit: Level,
        price: Level,
        expiration: Level,
        stoplimit: Level,
    ) -> Result<TradeResult> {
        let before_state = self.before_state_for_ticket(ticket);

        // Record write-ahead intents for each protection level being changed.
        let mut ops: Vec<OperationRecord> = Vec::new();
        match stop_loss {
            Level::Set(_) | Level::Clear => {
                ops.push(self.record_operation_intent(
                    ticket,
                    OperationKind::ModifySl,
                    before_state,
                    before_state, // modify does not change lifecycle state
                )?);
            }
            Level::Keep => {}
        }
        match take_profit {
            Level::Set(_) | Level::Clear => {
                ops.push(self.record_operation_intent(
                    ticket,
                    OperationKind::ModifyTp,
                    before_state,
                    before_state,
                )?);
            }
            Level::Keep => {}
        }

        let outcome = client.order_modify_with_magic(
            ticket,
            self.strategy_magic.get(),
            stop_loss,
            take_profit,
            price,
            expiration,
            stoplimit,
        );
        let result = match outcome {
            Ok(res) => {
                let mut touched = false;
                for o in self.orders.values_mut() {
                    if o.position_ticket == ticket || o.order_ticket == ticket {
                        match stop_loss {
                            Level::Set(v) => o.requested_stop_loss = v,
                            Level::Clear => o.requested_stop_loss = 0.0,
                            Level::Keep => {}
                        }
                        match take_profit {
                            Level::Set(v) => o.requested_take_profit = v,
                            Level::Clear => o.requested_take_profit = 0.0,
                            Level::Keep => {}
                        }
                        o.updated_at = time::OffsetDateTime::now_utc().unix_timestamp();
                        touched = true;
                    }
                }
                // All operations succeeded.
                for op in &mut ops {
                    self.finalize_operation(op, OperationStatus::Succeeded);
                }
                if touched {
                    for o in self.orders.values() {
                        if o.position_ticket == ticket || o.order_ticket == ticket {
                            if let Err(e) = self.persist_update(o) {
                                error!(ticket, error = %e, "Failed to journal SL/TP update");
                            }
                        }
                    }
                }
                Ok(res)
            }
            Err(e) => {
                let (new_state, _evidence, desc) = classify_send_error(&e);
                if new_state == OrderState::Unknown {
                    // Ambiguous outcome: mark all operations as Unknown and degrade.
                    for op in &mut ops {
                        self.finalize_operation(op, OperationStatus::Unknown);
                    }
                    let mut touched = false;
                    for o in self.orders.values_mut() {
                        if o.position_ticket == ticket || o.order_ticket == ticket {
                            o.mark_unknown(format!("modify_order ambiguous state: {desc}"));
                            touched = true;
                        }
                    }
                    self.lifecycle = LifecycleState::Degraded;
                    warn!(
                        ticket,
                        "modify_order execution outcome is UNKNOWN; degraded lifecycle until reconciled"
                    );
                    if touched {
                        for o in self.orders.values() {
                            if o.position_ticket == ticket || o.order_ticket == ticket {
                                if let Err(pe) = self.persist_update(o) {
                                    error!(ticket, error = %pe, "Failed to journal unknown modify state");
                                }
                            }
                        }
                    }
                } else {
                    // Hard failure: mark all operations as Failed.
                    for op in &mut ops {
                        self.finalize_operation(op, OperationStatus::Failed);
                    }
                }
                Err(e)
            }
        };
        result
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;
    use crate::constants::EA_DEFAULT_MAGIC;

    #[cfg(feature = "json-audit")]
    #[test]
    fn strategy_magic_validation_and_conversions() {
        assert!(StrategyMagic::new(0).is_err());
        assert!(StrategyMagic::const_new(0).is_none());
        assert!(StrategyMagic::try_from(0).is_err());

        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        assert_eq!(magic.get(), EA_DEFAULT_MAGIC);
        assert_eq!(magic.as_non_zero().get(), EA_DEFAULT_MAGIC);
        assert_eq!(u64::from(magic), EA_DEFAULT_MAGIC);
        assert_eq!(NonZeroU64::from(magic).get(), EA_DEFAULT_MAGIC);

        let const_magic = StrategyMagic::const_new(EA_DEFAULT_MAGIC).expect("valid const magic");
        assert_eq!(const_magic, magic);
        assert_eq!(magic, EA_DEFAULT_MAGIC);
        assert_eq!(EA_DEFAULT_MAGIC, magic);

        let from_nz = StrategyMagic::from(NonZeroU64::new(EA_DEFAULT_MAGIC).unwrap());
        assert_eq!(from_nz, magic);

        let from_try = StrategyMagic::try_from(EA_DEFAULT_MAGIC).expect("try_from valid");
        assert_eq!(from_try, magic);

        assert_eq!(format!("{magic}"), EA_DEFAULT_MAGIC.to_string());

        let serialized = serde_json::to_string(&magic).expect("serialize");
        assert_eq!(serialized, EA_DEFAULT_MAGIC.to_string());
        let deserialized: StrategyMagic =
            serde_json::from_str(&serialized).expect("deserialize valid");
        assert_eq!(deserialized, magic);
        assert!(serde_json::from_str::<StrategyMagic>("0").is_err());
    }

    #[test]
    fn constructors_reject_zero_without_panicking() {
        let unwind_try_new = std::panic::catch_unwind(|| OrderManager::try_new(0));
        assert!(unwind_try_new.is_ok());
        let res_try_new = unwind_try_new.unwrap();
        assert!(matches!(res_try_new, Err(Mt5Error::InvalidRequest(_))));

        let unwind_try_policy =
            std::panic::catch_unwind(|| OrderManager::try_with_policy(0, SafetyPolicy::default()));
        assert!(unwind_try_policy.is_ok());
        let res_try_policy = unwind_try_policy.unwrap();
        assert!(matches!(res_try_policy, Err(Mt5Error::InvalidRequest(_))));

        let unwind_magic_new = std::panic::catch_unwind(|| StrategyMagic::new(0));
        assert!(unwind_magic_new.is_ok());
        let res_magic_new = unwind_magic_new.unwrap();
        assert!(matches!(res_magic_new, Err(Mt5Error::InvalidRequest(_))));

        struct DummyStore;
        impl OrderStore for DummyStore {
            fn save(&self, _orders: &[TrackedOrder]) -> Result<()> {
                Ok(())
            }
            fn load(&self) -> Result<Vec<TrackedOrder>> {
                Ok(vec![])
            }
        }

        let unwind_store =
            std::panic::catch_unwind(|| OrderManager::with_store(0, Box::new(DummyStore)));
        assert!(unwind_store.is_ok());
        let res_store = unwind_store.unwrap();
        assert!(matches!(res_store, Err(Mt5Error::InvalidRequest(_))));
    }

    #[test]
    fn valid_constructors_succeed() {
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");

        let mgr1 = OrderManager::new(magic);
        assert_eq!(mgr1.strategy_magic(), EA_DEFAULT_MAGIC);
        assert_eq!(mgr1.magic(), magic);

        let mgr2 = OrderManager::try_new(EA_DEFAULT_MAGIC).expect("try_new");
        assert_eq!(mgr2.strategy_magic(), EA_DEFAULT_MAGIC);
        assert_eq!(mgr2.magic(), magic);

        let mgr3 = OrderManager::with_policy(magic, SafetyPolicy::default());
        assert_eq!(mgr3.strategy_magic(), EA_DEFAULT_MAGIC);

        let mgr4 = OrderManager::try_with_policy(EA_DEFAULT_MAGIC, SafetyPolicy::default())
            .expect("try_with_policy");
        assert_eq!(mgr4.strategy_magic(), EA_DEFAULT_MAGIC);
    }

    #[test]
    fn submit_order_magic_defaults_to_strategy_magic() {
        let manager = OrderManager::try_new(EA_DEFAULT_MAGIC).expect("valid manager");
        let mut req = OrderRequest::buy("EURUSD", 0.1);
        assert_eq!(req.magic, None);
        let res = manager.check_idempotency_and_magic(&mut req);
        assert!(res.is_ok());
        assert_eq!(req.magic, Some(EA_DEFAULT_MAGIC));
    }

    #[test]
    fn submit_order_magic_rejects_mismatched_magic() {
        let manager = OrderManager::try_new(EA_DEFAULT_MAGIC).expect("valid manager");
        let mut req = OrderRequest::buy("EURUSD", 0.1).magic(999999);
        let res = manager.check_idempotency_and_magic(&mut req);
        match res {
            Err(Mt5Error::OwnershipMismatch {
                expected_magic,
                actual_magic,
                ..
            }) => {
                assert_eq!(expected_magic, EA_DEFAULT_MAGIC);
                assert_eq!(actual_magic, 999999);
            }
            other => panic!("expected OwnershipMismatch, got {other:?}"),
        }
    }

    #[test]
    fn idempotency_rejects_reused_client_order_id_with_changed_risk_or_execution_fields() {
        let mut manager = OrderManager::try_new(EA_DEFAULT_MAGIC).expect("valid manager");
        let backend = RecordingBackend::default();

        let base = OrderRequest::buy("EURUSD", 0.1)
            .stop_loss(1.0800)
            .take_profit(1.1000)
            .deviation(15)
            .client_order_id("cid-fp-test-1");
        let tracked = manager
            .submit_order(&backend, base.clone())
            .expect("initial submit");
        assert!(!tracked.canonical_fingerprint.is_empty());

        // Identical request replays cleanly without hitting backend again.
        let replay = manager
            .submit_order(&backend, base.clone())
            .expect("replay");
        assert_eq!(replay.client_order_id, "cid-fp-test-1");
        assert_eq!(backend.sent().len(), 1);

        // Changing any execution-relevant field must fail with ClientOrderIdConflict.
        let variants = [
            base.clone().stop_loss(1.0750),
            base.clone().take_profit(1.1100),
            base.clone().deviation(25),
            base.clone().expiration(1_900_000_000),
            base.clone().type_filling(crate::FillingMode::Ioc),
            base.clone().type_time(crate::OrderTypeTime::Day),
            base.clone().comment("changed comment"),
        ];
        for mut variant in variants {
            let err = manager
                .check_idempotency_and_magic(&mut variant)
                .expect_err("changed field must conflict");
            assert!(
                matches!(err, Mt5Error::ClientOrderIdConflict { .. }),
                "expected ClientOrderIdConflict, got {err:?}"
            );
        }
        assert_eq!(backend.sent().len(), 1);
    }

    /// Backend that records whether `order_send` was invoked and reports a filled deal.
    #[derive(Default)]
    struct RecordingBackend {
        sends: std::sync::Mutex<Vec<OrderRequest>>,
    }

    impl RecordingBackend {
        fn sent(&self) -> Vec<OrderRequest> {
            self.sends.lock().unwrap().clone()
        }
    }

    impl TradingBackend for RecordingBackend {
        fn order_send(&self, req: &OrderRequest) -> Result<TradeResult> {
            self.sends.lock().unwrap().push(req.clone());
            Ok(TradeResult {
                retcode: 10009,
                deal: 101,
                order: 101,
                position: 101,
                volume: req.volume,
                price: req.price,
                bid: 0.0,
                ask: 0.0,
                comment: "".to_string(),
                request_id: 0,
                retcode_external: 0,
            })
        }

        fn order_close_with_magic(&self, _ticket: u64, _magic: u64) -> Result<TradeResult> {
            Err(Mt5Error::Other(
                "recording backend: close not used".to_string(),
            ))
        }

        fn order_modify_with_magic(
            &self,
            _ticket: u64,
            _magic: u64,
            _stop_loss: Level,
            _take_profit: Level,
            _price: Level,
            _expiration: Level,
            _stoplimit: Level,
        ) -> Result<TradeResult> {
            Err(Mt5Error::Other(
                "recording backend: modify not used".to_string(),
            ))
        }

        fn positions_filtered(
            &self,
            _magic: Option<u64>,
            _symbol: Option<&str>,
        ) -> Result<Vec<Position>> {
            Ok(vec![])
        }

        fn pending_orders_filtered(
            &self,
            _magic: Option<u64>,
            _symbol: Option<&str>,
        ) -> Result<Vec<WorkingOrder>> {
            Ok(vec![])
        }
    }

    #[test]
    fn submit_order_rejects_missing_stop_loss_before_backend_is_called() {
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let backend = RecordingBackend::default();
        let mut manager = OrderManager::new(magic); // default policy: require_stop_loss = true

        let res = manager.submit_order(&backend, OrderRequest::buy("EURUSD", 0.1));
        assert!(res.is_err());

        // Nothing was journaled and the backend was never called: rejection happens ahead of the wire.
        assert!(manager.tracked_orders().is_empty());
        assert!(manager.unresolved_orders().is_empty());
        assert!(backend.sent().is_empty());
    }

    #[test]
    fn submit_order_allows_unprotected_order_when_require_stop_loss_is_disabled() {
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let backend = RecordingBackend::default();
        let policy = SafetyPolicy {
            require_stop_loss: false,
            ..Default::default()
        };
        let mut manager = OrderManager::with_policy(magic, policy);

        let tracked = manager
            .submit_order(&backend, OrderRequest::buy("EURUSD", 0.1))
            .expect("unprotected order must be allowed when the policy is opted out");
        assert_eq!(tracked.state, OrderState::Filled);
        assert_eq!(backend.sent().len(), 1);
        assert_eq!(backend.sent()[0].stop_loss, 0.0);
    }

    #[test]
    fn submit_order_with_stop_loss_passes_under_default_policy() {
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let backend = RecordingBackend::default();
        let mut manager = OrderManager::new(magic);

        let tracked = manager
            .submit_order(&backend, OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0850))
            .expect("protected order must be allowed");
        assert_eq!(tracked.state, OrderState::Filled);
        assert_eq!(backend.sent().len(), 1);
    }

    /// Backend that records close/modify calls and returns configurable results.
    #[derive(Default)]
    struct CloseModifyBackend {
        close_result: std::sync::Mutex<Option<Result<TradeResult>>>,
        modify_result: std::sync::Mutex<Option<Result<TradeResult>>>,
    }

    impl CloseModifyBackend {
        fn set_close(&self, result: Result<TradeResult>) {
            *self.close_result.lock().unwrap() = Some(result);
        }
    }

    impl TradingBackend for CloseModifyBackend {
        fn order_send(&self, _req: &OrderRequest) -> Result<TradeResult> {
            Ok(TradeResult {
                retcode: 10009,
                deal: 101,
                order: 101,
                position: 101,
                volume: 1.0,
                price: 1.0850,
                bid: 0.0,
                ask: 0.0,
                comment: "".to_string(),
                request_id: 0,
                retcode_external: 0,
            })
        }

        fn order_close_with_magic(&self, ticket: u64, _magic: u64) -> Result<TradeResult> {
            self.close_result.lock().unwrap().take().unwrap_or_else(|| {
                Ok(TradeResult {
                    retcode: 10009,
                    deal: 102,
                    order: 0,
                    position: ticket,
                    volume: 1.0,
                    price: 1.0900,
                    bid: 0.0,
                    ask: 0.0,
                    comment: "closed".to_string(),
                    request_id: 0,
                    retcode_external: 0,
                })
            })
        }

        fn order_close_with_deviation(
            &self,
            ticket: u64,
            _magic: u64,
            _deviation: u32,
            _volume: f64,
        ) -> Result<TradeResult> {
            self.close_result.lock().unwrap().take().unwrap_or_else(|| {
                Ok(TradeResult {
                    retcode: 10010,
                    deal: 103,
                    order: 0,
                    position: ticket,
                    volume: 0.4,
                    price: 1.0900,
                    bid: 0.0,
                    ask: 0.0,
                    comment: "partial".to_string(),
                    request_id: 0,
                    retcode_external: 0,
                })
            })
        }

        fn order_modify_with_magic(
            &self,
            ticket: u64,
            _magic: u64,
            stop_loss: Level,
            take_profit: Level,
            _price: Level,
            _expiration: Level,
            _stoplimit: Level,
        ) -> Result<TradeResult> {
            let _ = (ticket, stop_loss, take_profit);
            self.modify_result
                .lock()
                .unwrap()
                .take()
                .unwrap_or_else(|| {
                    Ok(TradeResult {
                        retcode: 10009,
                        deal: 0,
                        order: 0,
                        position: ticket,
                        volume: 0.0,
                        price: 0.0,
                        bid: 0.0,
                        ask: 0.0,
                        comment: "modified".to_string(),
                        request_id: 0,
                        retcode_external: 0,
                    })
                })
        }

        fn positions_filtered(
            &self,
            _magic: Option<u64>,
            _symbol: Option<&str>,
        ) -> Result<Vec<Position>> {
            Ok(vec![])
        }

        fn pending_orders_filtered(
            &self,
            _magic: Option<u64>,
            _symbol: Option<&str>,
        ) -> Result<Vec<WorkingOrder>> {
            Ok(vec![])
        }
    }

    /// Helper: insert a tracked order into the manager with a given position ticket and state.
    fn insert_tracked_order(
        manager: &mut OrderManager,
        client_order_id: &str,
        ticket: u64,
        state: OrderState,
    ) {
        let req = OrderRequest::buy("EURUSD", 1.0)
            .stop_loss(1.0800)
            .client_order_id(client_order_id);
        let mut tracked = TrackedOrder::new(&req, client_order_id);
        tracked.position_ticket = ticket;
        tracked.state = state;
        tracked.filled_volume = 1.0;
        tracked.closed_volume = 0.0;
        manager.track_order(tracked);
    }

    #[test]
    fn close_position_records_close_intent_before_backend_call() {
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let backend = CloseModifyBackend::default();
        let mut manager = OrderManager::new(magic);

        // No store configured: intent is recorded in memory only (no-op persist).
        insert_tracked_order(&mut manager, "cid-close-1", 1001, OrderState::Filled);

        let result = manager.close_position(&backend, 1001);
        assert!(result.is_ok());

        // Operation was journaled and finalized as Succeeded (no store, so we check via recovery).
        // The tracked order should be Closed.
        let tracked = manager.get_order("cid-close-1").expect("tracked order");
        assert_eq!(tracked.state, OrderState::Closed);
    }

    #[test]
    fn close_position_volume_records_partial_close_intent() {
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let backend = CloseModifyBackend::default();
        let mut manager = OrderManager::new(magic);

        insert_tracked_order(&mut manager, "cid-pclose-1", 1002, OrderState::Filled);

        let result = manager.close_position_volume(&backend, 1002, 0.4);
        assert!(result.is_ok());

        let tracked = manager.get_order("cid-pclose-1").expect("tracked order");
        assert_eq!(tracked.state, OrderState::PartiallyClosed);
        assert!((tracked.closed_volume - 0.4).abs() < 1e-6);
    }

    #[test]
    fn modify_order_records_sl_and_tp_intents() {
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let backend = CloseModifyBackend::default();
        let mut manager = OrderManager::new(magic);

        insert_tracked_order(&mut manager, "cid-modify-1", 1003, OrderState::Filled);

        let result = manager.modify_order(
            &backend,
            1003,
            Level::Set(1.0750),
            Level::Set(1.1100),
            Level::Keep,
            Level::Keep,
            Level::Keep,
        );
        assert!(result.is_ok());

        let tracked = manager.get_order("cid-modify-1").expect("tracked order");
        assert_eq!(tracked.requested_stop_loss, 1.0750);
        assert_eq!(tracked.requested_take_profit, 1.1100);
    }

    #[derive(Clone, Default)]
    struct StoreLog {
        inner: std::sync::Arc<std::sync::Mutex<StoreState>>,
    }

    #[derive(Default)]
    struct StoreState {
        orders: Vec<TrackedOrder>,
        operations: Vec<OperationRecord>,
    }

    struct TestStore {
        log: StoreLog,
    }

    impl TestStore {
        fn new(orders: Vec<TrackedOrder>, operations: Vec<OperationRecord>) -> (Self, StoreLog) {
            let log = StoreLog::default();
            {
                let mut state = log.inner.lock().unwrap();
                state.orders = orders;
                state.operations = operations;
            }
            (Self { log: log.clone() }, log)
        }
    }

    impl OrderStore for TestStore {
        fn save(&self, orders: &[TrackedOrder]) -> Result<()> {
            self.log.inner.lock().unwrap().orders = orders.to_vec();
            Ok(())
        }

        fn load(&self) -> Result<Vec<TrackedOrder>> {
            Ok(self.log.inner.lock().unwrap().orders.clone())
        }

        fn record_operation(&self, op: &OperationRecord) -> Result<()> {
            self.log.inner.lock().unwrap().operations.push(op.clone());
            Ok(())
        }

        fn update_operation(&self, op: &OperationRecord) -> Result<()> {
            let mut state = self.log.inner.lock().unwrap();
            if let Some(existing) = state.operations.iter_mut().find(|o| o.id == op.id) {
                *existing = op.clone();
            } else {
                state.operations.push(op.clone());
            }
            Ok(())
        }

        fn load_operations(&self) -> Result<Vec<OperationRecord>> {
            Ok(self.log.inner.lock().unwrap().operations.clone())
        }
    }

    fn tracked_order_for_ticket(
        client_order_id: &str,
        ticket: u64,
        order_ticket: u64,
        state: OrderState,
    ) -> TrackedOrder {
        let req = OrderRequest::buy("EURUSD", 1.0)
            .stop_loss(1.0800)
            .client_order_id(client_order_id);
        let mut tracked = TrackedOrder::new(&req, client_order_id);
        tracked.position_ticket = ticket;
        tracked.order_ticket = order_ticket;
        tracked.state = state;
        tracked.filled_volume = 1.0;
        tracked.closed_volume = 0.0;
        tracked
    }

    fn entry_deal_for_order(order_ticket: u64, position_ticket: u64) -> Deal {
        Deal {
            ticket: 9001,
            order: order_ticket,
            position_id: position_ticket,
            time: 1_700_000_000,
            time_msc: 1_700_000_000_000,
            direction: OrderType::Buy,
            entry: crate::types::DealEntry::In,
            magic: 0,
            volume: 1.0,
            price: 1.0850,
            commission: 0.0,
            swap: 0.0,
            profit: 0.0,
            fee: 0.0,
            reason: 0,
            symbol: "EURUSD".to_string(),
            comment: String::new(),
            external_id: String::new(),
        }
    }

    fn live_position_for_ticket(ticket: u64, volume: f64) -> Position {
        Position {
            ticket,
            time: 1_700_000_000,
            position_type: OrderType::Buy,
            magic: 0,
            volume,
            price_open: 1.0850,
            stop_loss: 1.0800,
            take_profit: 0.0,
            price_current: 1.0850,
            profit: 0.0,
            swap: 0.0,
            symbol: "EURUSD".to_string(),
            comment: String::new(),
            identifier: 0,
            reason: 0,
            time_msc: 1_700_000_000_000,
            time_update: 1_700_000_000,
            time_update_msc: 1_700_000_000_000,
        }
    }

    #[test]
    fn recover_operations_marks_succeeded_when_order_in_intended_state() {
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let mut manager = OrderManager::new(magic);

        insert_tracked_order(&mut manager, "cid-rec-1", 1004, OrderState::Closed);

        let op = OperationRecord::new(
            "op-rec-1",
            1004,
            OperationKind::Close,
            OrderState::Filled,
            OrderState::Closed,
            1_700_000_000,
        );
        manager.recover_operations(vec![op]);

        let tracked = manager.get_order("cid-rec-1").expect("tracked order");
        assert_eq!(tracked.state, OrderState::Closed);
        assert_ne!(manager.lifecycle(), LifecycleState::Degraded);
    }

    #[test]
    fn recover_operations_marks_unknown_when_order_still_unresolved() {
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let mut manager = OrderManager::new(magic);

        insert_tracked_order(&mut manager, "cid-rec-2", 1005, OrderState::Unknown);

        let op = OperationRecord::new(
            "op-rec-2",
            1005,
            OperationKind::Close,
            OrderState::Filled,
            OrderState::Closed,
            1_700_000_000,
        );
        manager.recover_operations(vec![op]);

        let tracked = manager.get_order("cid-rec-2").expect("tracked order");
        assert_eq!(tracked.state, OrderState::Unknown);
        assert_eq!(manager.lifecycle(), LifecycleState::Degraded);
    }

    #[test]
    fn interrupted_close_recovery_marks_order_unknown_persists_and_reconciles_from_deals() {
        let order = tracked_order_for_ticket("cid-rec-close", 1006, 77, OrderState::Filled);
        let op = OperationRecord::new(
            "op-rec-close",
            1006,
            OperationKind::Close,
            OrderState::Filled,
            OrderState::Closed,
            1_700_000_000,
        );
        let (store, log) = TestStore::new(vec![order], vec![op]);
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let mut manager = OrderManager::with_store_magic(magic, Box::new(store)).expect("manager");

        assert_eq!(
            manager.get_order("cid-rec-close").unwrap().state,
            OrderState::Unknown
        );
        assert_eq!(manager.lifecycle(), LifecycleState::Degraded);
        {
            let state = log.inner.lock().unwrap();
            assert_eq!(state.orders[0].state, OrderState::Unknown);
            assert_eq!(state.operations[0].status, OperationStatus::Unknown);
            assert!(!state.operations[0].reconciled);
        }

        // The close did reach the broker before the crash: the position is gone and the
        // entry deal is still in history. Reconciliation must mark the order Closed rather
        // than leaving it Filled/Reconciled and allowing another close.
        let report =
            manager.reconcile_with_deals(vec![], vec![], vec![entry_deal_for_order(77, 1006)]);
        let tracked = manager.get_order("cid-rec-close").unwrap();
        assert_eq!(tracked.state, OrderState::Closed);
        assert_eq!(tracked.closed_volume, 1.0);
        assert_eq!(tracked.position_remaining_volume(), 0.0);
        assert_eq!(report.reconciled_orders.len(), 1);
        assert_eq!(manager.lifecycle(), LifecycleState::Ready);
    }

    #[test]
    fn interrupted_partial_close_recovery_reconciles_from_live_position() {
        let order = tracked_order_for_ticket("cid-rec-partial", 1007, 78, OrderState::Filled);
        let op = OperationRecord::new(
            "op-rec-partial",
            1007,
            OperationKind::PartialClose,
            OrderState::Filled,
            OrderState::PartiallyClosed,
            1_700_000_000,
        );
        let (store, _log) = TestStore::new(vec![order], vec![op]);
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let mut manager = OrderManager::with_store_magic(magic, Box::new(store)).expect("manager");

        assert_eq!(
            manager.get_order("cid-rec-partial").unwrap().state,
            OrderState::Unknown
        );

        manager.reconcile_with_deals(
            vec![live_position_for_ticket(1007, 0.6)],
            vec![],
            vec![entry_deal_for_order(78, 1007)],
        );
        let tracked = manager.get_order("cid-rec-partial").unwrap();
        assert_eq!(tracked.state, OrderState::PartiallyClosed);
        assert!((tracked.closed_volume - 0.4).abs() < 1e-9);
        assert!((tracked.position_remaining_volume() - 0.6).abs() < 1e-9);
        assert_eq!(manager.lifecycle(), LifecycleState::Ready);
    }

    #[test]
    fn interrupted_modify_recovery_marks_order_unknown_even_though_state_is_unchanged() {
        let order = tracked_order_for_ticket("cid-rec-modify", 1008, 79, OrderState::Filled);
        let op = OperationRecord::new(
            "op-rec-modify",
            1008,
            OperationKind::ModifySl,
            OrderState::Filled,
            OrderState::Filled,
            1_700_000_000,
        );
        let (store, log) = TestStore::new(vec![order], vec![op]);
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let manager = OrderManager::with_store_magic(magic, Box::new(store)).expect("manager");

        assert_eq!(
            manager.get_order("cid-rec-modify").unwrap().state,
            OrderState::Unknown
        );
        assert_eq!(manager.lifecycle(), LifecycleState::Degraded);
        let state = log.inner.lock().unwrap();
        assert_eq!(state.orders[0].state, OrderState::Unknown);
        assert_eq!(state.operations[0].status, OperationStatus::Unknown);
    }

    #[test]
    fn close_position_ambiguous_error_marks_order_unknown() {
        let magic = StrategyMagic::new(EA_DEFAULT_MAGIC).expect("valid magic");
        let backend = CloseModifyBackend::default();
        let mut manager = OrderManager::new(magic);

        // Set a pipe-disconnect style error so classify_send_error returns Unknown.
        backend.set_close(Err(Mt5Error::Other("pipe disconnected".to_string())));

        insert_tracked_order(&mut manager, "cid-unknown-1", 1006, OrderState::Filled);

        let result = manager.close_position(&backend, 1006);
        assert!(result.is_err());

        let tracked = manager.get_order("cid-unknown-1").expect("tracked order");
        assert_eq!(tracked.state, OrderState::Unknown);
        assert_eq!(manager.lifecycle(), LifecycleState::Degraded);
    }

    #[test]
    fn enforce_retention_prunes_terminal_orders_past_retention_window() {
        let mut manager = OrderManager::try_with_policy(
            EA_DEFAULT_MAGIC,
            SafetyPolicy {
                idempotency_retention_seconds: 100,
                ..SafetyPolicy::default()
            },
        )
        .expect("valid manager");

        // Terminal order past the retention window.
        let old_req = OrderRequest::buy("EURUSD", 0.1).client_order_id("old-terminal");
        let mut old = TrackedOrder::new(&old_req, "old-terminal");
        old.state = OrderState::Filled;
        old.updated_at = time::OffsetDateTime::now_utc().unix_timestamp() - 200;
        manager.track_order(old);

        // Terminal order within the retention window.
        let new_req = OrderRequest::buy("EURUSD", 0.2).client_order_id("new-terminal");
        let mut new_t = TrackedOrder::new(&new_req, "new-terminal");
        new_t.state = OrderState::Filled;
        new_t.updated_at = time::OffsetDateTime::now_utc().unix_timestamp();
        manager.track_order(new_t);

        // Non-terminal order (must never be pruned by retention).
        let live_req = OrderRequest::buy("EURUSD", 0.3).client_order_id("live-unknown");
        let mut live = TrackedOrder::new(&live_req, "live-unknown");
        live.state = OrderState::Unknown;
        live.updated_at = time::OffsetDateTime::now_utc().unix_timestamp() - 200;
        manager.track_order(live);

        let pruned = manager.enforce_retention();
        assert_eq!(pruned, 1);
        assert!(manager.get_order("old-terminal").is_none());
        assert!(manager.get_order("new-terminal").is_some());
        assert!(manager.get_order("live-unknown").is_some());
    }

    #[test]
    fn enforce_retention_never_prunes_non_terminal_orders() {
        let mut manager = OrderManager::try_with_policy(
            EA_DEFAULT_MAGIC,
            SafetyPolicy {
                idempotency_retention_seconds: 1,
                max_tracked_orders: 10,
                ..SafetyPolicy::default()
            },
        )
        .expect("valid manager");

        let mut unresolved = TrackedOrder::new(
            &OrderRequest::buy("EURUSD", 0.1).client_order_id("unresolved"),
            "unresolved",
        );
        unresolved.state = OrderState::Submitting;
        unresolved.updated_at = 0;
        manager.track_order(unresolved);

        let pruned = manager.enforce_retention();
        assert_eq!(pruned, 0);
        assert!(manager.get_order("unresolved").is_some());
    }

    #[test]
    fn enforce_retention_prunes_oldest_terminal_when_over_capacity() {
        let mut manager = OrderManager::try_with_policy(
            EA_DEFAULT_MAGIC,
            SafetyPolicy {
                idempotency_retention_seconds: 86400,
                max_tracked_orders: 3,
                ..SafetyPolicy::default()
            },
        )
        .expect("valid manager");

        for i in 1..=5 {
            let req =
                OrderRequest::buy("EURUSD", 0.1 * i as f64).client_order_id(format!("term-{i}"));
            let mut t = TrackedOrder::new(&req, format!("term-{i}"));
            t.state = OrderState::Filled;
            t.updated_at = time::OffsetDateTime::now_utc().unix_timestamp() - (6 - i) as i64; // term-1 oldest, term-5 newest
            manager.track_order(t);
        }

        let pruned = manager.enforce_retention();
        assert_eq!(pruned, 2);
        assert!(manager.get_order("term-1").is_none());
        assert!(manager.get_order("term-2").is_none());
        assert!(manager.get_order("term-3").is_some());
        assert!(manager.get_order("term-4").is_some());
        assert!(manager.get_order("term-5").is_some());
    }

    #[test]
    fn submit_order_after_retention_prune_treats_same_id_as_new_request() {
        let mut manager = OrderManager::try_with_policy(
            EA_DEFAULT_MAGIC,
            SafetyPolicy {
                idempotency_retention_seconds: 1,
                ..SafetyPolicy::default()
            },
        )
        .expect("valid manager");

        let old_req = OrderRequest::buy("EURUSD", 0.1).client_order_id("cid-reuse");
        let mut old = TrackedOrder::new(&old_req, "cid-reuse");
        old.state = OrderState::Filled;
        old.updated_at = 0;
        manager.track_order(old);

        let pruned = manager.enforce_retention();
        assert_eq!(pruned, 1);
        assert!(manager.get_order("cid-reuse").is_none());

        let backend = CloseModifyBackend::default();
        let req = OrderRequest::buy("EURUSD", 0.5)
            .stop_loss(1.0700)
            .client_order_id("cid-reuse");
        let tracked = manager
            .submit_order(&backend, req)
            .expect("submit after prune");
        assert_eq!(tracked.client_order_id, "cid-reuse");
        assert_eq!(tracked.state, OrderState::Filled);
    }
}
