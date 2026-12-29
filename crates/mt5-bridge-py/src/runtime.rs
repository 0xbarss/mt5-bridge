//! Shared Tokio runtime wrapper for Python objects.

use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::sync::Arc;

use tokio::runtime::Runtime;

/// A Tokio runtime that shuts down without blocking when its last owner is dropped.
///
/// `Runtime`'s default destructor waits for blocking-pool tasks to finish. When a
/// Python `#[pyclass]` holding the last reference is deallocated, that wait happens
/// while the GIL is held; a blocking task that needs the GIL (for example to call
/// `call_soon_threadsafe`) then deadlocks with the deallocator.
///
/// Using `Runtime::shutdown_background` on the final drop signals shutdown and returns
/// immediately, so dropping a Python wrapper can never block the GIL holder.
pub(crate) struct SafeRuntime {
    // `ManuallyDrop` lets `Drop` move the runtime out and consume it with `shutdown_background`.
    inner: ManuallyDrop<Runtime>,
}

impl SafeRuntime {
    pub(crate) fn new(runtime: Runtime) -> Arc<Self> {
        Arc::new(Self {
            inner: ManuallyDrop::new(runtime),
        })
    }
}

impl Deref for SafeRuntime {
    type Target = Runtime;

    fn deref(&self) -> &Self::Target {
        self.inner.deref()
    }
}

impl Drop for SafeRuntime {
    fn drop(&mut self) {
        // SAFETY: `Self` is being dropped, so `inner` is never used or dropped again.
        let runtime = unsafe { ManuallyDrop::take(&mut self.inner) };
        runtime.shutdown_background();
    }
}
