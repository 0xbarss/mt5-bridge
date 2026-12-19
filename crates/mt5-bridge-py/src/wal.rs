//! Python bindings for the WAL order store (`WalOrderStore`, `WalConfig`,
//! `wal verify`, and JSON migration).
//!
//! Requires the `wal` feature; JSON migration functions additionally require
//! the `json-journal` feature.

use mt5_bridge::journal::OrderStore;
use mt5_bridge::wal::{WalConfig, WalOrderStore, WalVerifyReport};
use mt5_bridge::TrackedOrder;
use pyo3::prelude::*;

use crate::errors::to_py_err;
use crate::order_manager::PyTrackedOrder;

/// Verification report for a WAL store file.
#[pyclass(name = "WalVerifyReport")]
#[derive(Clone, Debug)]
pub struct PyWalVerifyReport {
    #[pyo3(get)]
    pub valid: bool,
    #[pyo3(get)]
    pub valid_end: u64,
    #[pyo3(get)]
    pub file_len: u64,
    #[pyo3(get)]
    pub discarded_bytes: u64,
    #[pyo3(get)]
    pub entries_count: usize,
}

impl From<WalVerifyReport> for PyWalVerifyReport {
    fn from(r: WalVerifyReport) -> Self {
        Self {
            valid: r.valid,
            valid_end: r.valid_end,
            file_len: r.file_len,
            discarded_bytes: r.discarded_bytes,
            entries_count: r.entries_count,
        }
    }
}

#[pymethods]
impl PyWalVerifyReport {
    fn __repr__(&self) -> String {
        format!(
            "WalVerifyReport(valid={}, valid_end={}, file_len={}, discarded_bytes={}, entries_count={})",
            self.valid, self.valid_end, self.file_len, self.discarded_bytes, self.entries_count
        )
    }
}

/// Configuration for a [`WalOrderStore`].
#[pyclass(name = "WalConfig")]
#[derive(Clone, Debug)]
pub struct PyWalConfig {
    inner: WalConfig,
}

#[pymethods]
impl PyWalConfig {
    #[new]
    fn new() -> Self {
        Self {
            inner: WalConfig::default(),
        }
    }

    #[getter]
    fn max_wal_entries(&self) -> usize {
        self.inner.max_wal_entries
    }

    #[setter]
    fn set_max_wal_entries(&mut self, value: usize) {
        self.inner.max_wal_entries = value;
    }

    #[getter]
    fn max_wal_bytes(&self) -> u64 {
        self.inner.max_wal_bytes
    }

    #[setter]
    fn set_max_wal_bytes(&mut self, value: u64) {
        self.inner.max_wal_bytes = value;
    }

    #[getter]
    fn sync_intent(&self) -> bool {
        self.inner.sync_intent
    }

    #[setter]
    fn set_sync_intent(&mut self, value: bool) {
        self.inner.sync_intent = value;
    }

    #[getter]
    fn migrate_legacy_json(&self) -> bool {
        self.inner.migrate_legacy_json
    }

    #[setter]
    fn set_migrate_legacy_json(&mut self, value: bool) {
        self.inner.migrate_legacy_json = value;
    }

    /// Set maximum WAL entries before snapshot (builder).
    #[pyo3(signature = (max))]
    fn with_max_entries(&mut self, max: usize) {
        self.inner = self.inner.clone().with_max_entries(max);
    }

    /// Set maximum WAL bytes before snapshot (builder).
    #[pyo3(signature = (bytes))]
    fn with_max_bytes(&mut self, bytes: u64) {
        self.inner = self.inner.clone().with_max_bytes(bytes);
    }

    /// Set synchronous fsync on order intent (builder).
    #[pyo3(signature = (sync))]
    fn with_sync_intent(&mut self, sync: bool) {
        self.inner = self.inner.clone().with_sync_intent(sync);
    }

    /// Set legacy JSON auto-migration (builder).
    #[pyo3(signature = (migrate))]
    fn with_migrate_legacy_json(&mut self, migrate: bool) {
        self.inner = self.inner.clone().with_migrate_legacy_json(migrate);
    }

    fn __repr__(&self) -> String {
        format!(
            "WalConfig(max_wal_entries={}, max_wal_bytes={}, sync_intent={}, migrate_legacy_json={})",
            self.inner.max_wal_entries,
            self.inner.max_wal_bytes,
            self.inner.sync_intent,
            self.inner.migrate_legacy_json,
        )
    }
}

/// Persistent write-ahead-log (WAL) order store for restart-safe reconciliation.
///
/// Orders are journaled as small binary-framed entries with synchronous `fsync`
/// on intents. Periodic atomic snapshots and pruning keep WAL files bounded.
#[pyclass(name = "WalOrderStore")]
#[derive(Clone)]
pub struct PyWalOrderStore {
    inner: WalOrderStore,
}

#[pymethods]
impl PyWalOrderStore {
    /// Open (or create) a WAL store at `path`.
    ///
    /// If `config` is omitted, defaults are used. When `migrate_legacy_json` is
    /// enabled and a legacy `orders.json` exists alongside the WAL path, it is
    /// automatically migrated on first open.
    #[new]
    #[pyo3(signature = (path, config=None))]
    fn new(path: &str, config: Option<&PyWalConfig>) -> PyResult<Self> {
        let cfg = config.map(|c| c.inner.clone()).unwrap_or_default();
        let store = WalOrderStore::open_with_config(path, cfg).map_err(to_py_err)?;
        Ok(Self { inner: store })
    }

    /// Return the WAL file path.
    fn path(&self) -> String {
        self.inner.path().to_string_lossy().to_string()
    }

    /// Atomically replace the stored state with `orders` (snapshot + truncate).
    fn save(&self, py: Python<'_>, orders: Vec<Py<PyTrackedOrder>>) -> PyResult<()> {
        let rust_orders: Vec<TrackedOrder> = orders
            .iter()
            .map(|o| {
                let borrow = o.borrow(py);
                borrow.clone().into()
            })
            .collect();
        self.inner.save(&rust_orders).map_err(to_py_err)
    }

    /// Load all stored orders from disk (snapshot + WAL replay).
    fn load(&self) -> PyResult<Vec<PyTrackedOrder>> {
        let orders = self.inner.load().map_err(to_py_err)?;
        Ok(orders.into_iter().map(PyTrackedOrder::from).collect())
    }

    /// Journal a pre-send order intent (write-ahead record).
    fn record_intent(&self, py: Python<'_>, order: Py<PyTrackedOrder>) -> PyResult<()> {
        let borrow = order.borrow(py);
        let rust_order: TrackedOrder = borrow.clone().into();
        self.inner.record_intent(&rust_order).map_err(to_py_err)
    }

    /// Journal an incremental order state update (fill, modify, close, reject).
    fn record_update(&self, py: Python<'_>, order: Py<PyTrackedOrder>) -> PyResult<()> {
        let borrow = order.borrow(py);
        let rust_order: TrackedOrder = borrow.clone().into();
        self.inner.record_update(&rust_order).map_err(to_py_err)
    }

    /// Prune settled / terminal orders, keeping `keep_client_order_ids`.
    fn prune(&self, keep_client_order_ids: Vec<String>) -> PyResult<()> {
        self.inner.prune(&keep_client_order_ids).map_err(to_py_err)
    }

    /// Flush any pending buffered records to disk.
    fn flush(&self) -> PyResult<()> {
        self.inner.flush().map_err(to_py_err)
    }

    /// Verify the integrity of the WAL file on disk.
    ///
    /// Returns a [`WalVerifyReport`] describing whether the file is intact and
    /// how many bytes, if any, would be discarded as a torn tail on the next open.
    fn verify(&self) -> PyResult<PyWalVerifyReport> {
        let report = self.inner.verify().map_err(to_py_err)?;
        Ok(PyWalVerifyReport::from(report))
    }

    fn __repr__(&self) -> String {
        format!("WalOrderStore(path={:?})", self.inner.path())
    }
}

/// Migrate a legacy `orders.json` file into an append-only WAL store.
///
/// Creates `orders.snap` (snapshot) and `orders.wal`, then renames
/// `orders.json` to `orders.json.bak`. Returns the number of orders migrated.
#[cfg(all(feature = "wal", feature = "json-journal"))]
#[pyfunction]
#[pyo3(signature = (json_path, wal_path))]
pub fn migrate_json_to_wal(json_path: &str, wal_path: &str) -> PyResult<usize> {
    mt5_bridge::wal::migrate_json_to_wal(json_path.as_ref(), wal_path.as_ref()).map_err(to_py_err)
}

/// Convert a WAL store back to a standalone legacy JSON file.
#[cfg(all(feature = "wal", feature = "json-journal"))]
#[pyfunction]
#[pyo3(signature = (wal_path, json_path))]
pub fn wal_to_json(wal_path: &str, json_path: &str) -> PyResult<usize> {
    mt5_bridge::wal::wal_to_json(wal_path.as_ref(), json_path.as_ref()).map_err(to_py_err)
}

/// Register WAL types and functions on the Python module.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyWalConfig>()?;
    m.add_class::<PyWalOrderStore>()?;
    m.add_class::<PyWalVerifyReport>()?;

    #[cfg(all(feature = "wal", feature = "json-journal"))]
    {
        m.add_function(wrap_pyfunction!(migrate_json_to_wal, m)?)?;
        m.add_function(wrap_pyfunction!(wal_to_json, m)?)?;
    }

    Ok(())
}
