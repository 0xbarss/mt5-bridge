use crate::error::Result;

use super::client::Mt5Client;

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
        #[cfg(feature = "async")]
        {
            let _ = self.disconnect_tx.send(());
        }
        self.direct.shutdown()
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
            let _ = self.direct.shutdown();
        }
    }
}
