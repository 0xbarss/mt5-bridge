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
        self.mark_session_stopped();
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
            self.mark_session_stopped();
            #[cfg(feature = "async")]
            {
                let _ = self.disconnect_tx.send(());
            }
            let _ = self.direct.shutdown();
        }
    }
}

impl Mt5Client {
    fn mark_session_stopped(&self) {
        let mut session = self.session.lock().unwrap_or_else(|p| p.into_inner());
        if session.state() != crate::reconciliation::LifecycleState::Stopped {
            session.set_state(crate::reconciliation::LifecycleState::Stopped);
        }
    }
}
