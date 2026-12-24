use std::future::Future;
use std::sync::mpsc as std_mpsc;
use std::thread::{self, JoinHandle};
use tokio::runtime::{Builder, Handle};
use tokio::sync::oneshot;

use crate::error::{Mt5Error, Result};

/// Dedicated single-threaded Tokio runtime for synchronous transport callers.
///
/// Runs a `current_thread` Tokio runtime on a background OS thread (`mt5-pipe-rt`)
/// so synchronous `Mt5Client` and `TradingBackend` methods can execute async
/// `PipeConnection` futures and block on a `std::sync::mpsc` channel without
/// touching the caller thread's Tokio context.
pub struct TransportRuntime {
    handle: Handle,
    thread_id: thread::ThreadId,
    shutdown_tx: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl TransportRuntime {
    /// Start a new dedicated transport runtime thread.
    pub fn new() -> Result<Self> {
        let (init_tx, init_rx) = std_mpsc::sync_channel::<
            std::result::Result<(Handle, thread::ThreadId, oneshot::Sender<()>), String>,
        >(1);

        let thread = thread::Builder::new()
            .name("mt5-pipe-rt".to_string())
            .spawn(move || {
                let rt = match Builder::new_current_thread().enable_all().build() {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = init_tx.send(Err(format!("failed to build Tokio runtime: {e}")));
                        return;
                    }
                };
                let handle = rt.handle().clone();
                let tid = thread::current().id();
                let (shutdown_tx, shutdown_rx) = oneshot::channel();
                if init_tx.send(Ok((handle, tid, shutdown_tx))).is_err() {
                    return;
                }
                rt.block_on(async move {
                    let _ = shutdown_rx.await;
                });
            })
            .map_err(|e| Mt5Error::Other(format!("failed to spawn mt5-pipe-rt thread: {e}")))?;

        let (handle, thread_id, shutdown_tx) = init_rx
            .recv()
            .map_err(|_| Mt5Error::Other("mt5-pipe-rt thread terminated during startup".into()))?
            .map_err(Mt5Error::Other)?;

        Ok(Self {
            handle,
            thread_id,
            shutdown_tx: Some(shutdown_tx),
            thread: Some(thread),
        })
    }

    /// Borrow the underlying Tokio runtime handle for spawning background tasks.
    pub fn handle(&self) -> &Handle {
        &self.handle
    }

    /// Execute an async future on the dedicated runtime thread and block until completion.
    pub fn block_on<F, T>(&self, fut: F) -> Result<T>
    where
        F: Future<Output = T> + Send + 'static,
        T: Send + 'static,
    {
        if thread::current().id() == self.thread_id {
            return Err(Mt5Error::Other(
                "re-entrant TransportRuntime::block_on from mt5-pipe-rt would deadlock".into(),
            ));
        }
        let (tx, rx) = std_mpsc::sync_channel(1);
        self.handle.spawn(async move {
            let res = fut.await;
            let _ = tx.send(res);
        });
        rx.recv()
            .map_err(|_| Mt5Error::Other("transport runtime task dropped without a result".into()))
    }
}

impl Drop for TransportRuntime {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn reentrant_block_on_from_runtime_thread_errors_instead_of_deadlocking() {
        let Ok(rt) = TransportRuntime::new() else {
            panic!("runtime creation failed");
        };
        let rt = Arc::new(rt);
        let rt_clone = Arc::clone(&rt);
        let Ok(res) = rt.block_on(async move { rt_clone.block_on(async { 42usize }) }) else {
            panic!("outer block_on failed");
        };
        assert!(res.is_err());
    }
}
