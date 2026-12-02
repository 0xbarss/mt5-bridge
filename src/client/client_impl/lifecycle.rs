use crate::error::{Mt5Error, Result};

use super::client::{ClientTransport, Mt5Client};

impl Mt5Client {
    /// Gracefully shutdown the named pipe connection to MetaTrader 5.
    pub fn shutdown(&self) -> Result<()> {
        if self
            .is_shutdown
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::SeqCst,
            )
            .is_err()
        {
            return Ok(());
        }
        if self.tracks_active_slot {
            super::client::CLIENT_ACTIVE.store(false, std::sync::atomic::Ordering::SeqCst);
        }
        match &self.transport {
            ClientTransport::Dll(dll) => {
                #[cfg(feature = "async")]
                {
                    dll.event_loop_running
                        .store(false, std::sync::atomic::Ordering::SeqCst);
                    let _ = self.disconnect_tx.send(());
                }
                let ret = unsafe { (dll.fn_shut)() };
                if ret != 1 {
                    return Err(Mt5Error::Other(format!(
                        "Shutdown returned non-1 status code: {ret}"
                    )));
                }
                Ok(())
            }
            ClientTransport::Direct(direct) => {
                #[cfg(feature = "async")]
                {
                    let _ = self.disconnect_tx.send(());
                }
                direct.shutdown()
            }
        }
    }
}

impl Drop for Mt5Client {
    fn drop(&mut self) {
        if self
            .is_shutdown
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::SeqCst,
            )
            .is_ok()
        {
            if self.tracks_active_slot {
                super::client::CLIENT_ACTIVE.store(false, std::sync::atomic::Ordering::SeqCst);
            }
            match &self.transport {
                ClientTransport::Dll(dll) => {
                    #[cfg(feature = "async")]
                    dll.event_loop_running
                        .store(false, std::sync::atomic::Ordering::SeqCst);
                    // Shutdown is intentionally idempotent in the DLL (returns 1 if already disconnected).
                    // This sets g_running to false and signals g_event_cv in the DLL, waking up poll_fn.
                    unsafe {
                        let _ = (dll.fn_shut)();
                    }
                }
                ClientTransport::Direct(direct) => {
                    let _ = direct.shutdown();
                }
            }
        }

        #[cfg(feature = "async")]
        if let ClientTransport::Dll(dll) = &mut self.transport {
            if let Some(handle) = dll.event_pump_handle.take() {
                let _ = handle.join();
            }
        }
    }
}
