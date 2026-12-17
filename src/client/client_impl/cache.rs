use crate::error::Result;
use crate::types::*;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::client::Mt5Client;

/// In-memory cache time-to-live for static symbol information.
pub const DEFAULT_SYMBOL_CACHE_TTL: Duration = Duration::from_secs(60);

impl Mt5Client {
    /// Set a custom cache TTL for symbol specifications.
    pub fn set_symbol_cache_ttl(&self, ttl: Duration) {
        let nanos = ttl.as_nanos().min(u64::MAX as u128) as u64;
        self.symbol_cache_ttl_ns.store(nanos, Ordering::Relaxed);
    }

    fn symbol_cache_ttl(&self) -> Duration {
        Duration::from_nanos(self.symbol_cache_ttl_ns.load(Ordering::Relaxed))
    }

    /// Query current account balance, equity, and margin information.
    pub fn account_info(&self) -> Result<AccountInfo> {
        self.direct.account_info()
    }

    /// Query MetaTrader 5 terminal status, capabilities, connectivity, and paths.
    pub fn terminal_info(&self) -> Result<TerminalInfo> {
        self.direct.terminal_info()
    }

    /// Query symbol specifications (point size, tick value, lot sizes, spread, digits).
    ///
    /// Results are cached locally in-memory for `symbol_cache_ttl` duration.
    pub fn symbol_info(&self, symbol: &str) -> Result<SymbolInfo> {
        let upper = symbol.to_uppercase();

        if let Some((info, timestamp)) = self
            .symbol_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&upper)
            .cloned()
        {
            if timestamp.elapsed() < self.symbol_cache_ttl() {
                return Ok(info);
            }
        }

        let info = self.direct.symbol_info(symbol)?;
        self.symbol_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(upper, (info.clone(), Instant::now()));

        Ok(info)
    }

    /// Query symbol specifications directly from MT5, bypassing the in-memory cache,
    /// and update the cache with fresh values.
    pub fn symbol_info_fresh(&self, symbol: &str) -> Result<SymbolInfo> {
        let upper = symbol.to_uppercase();
        let info = self.direct.symbol_info(symbol)?;
        self.symbol_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(upper, (info.clone(), Instant::now()));

        Ok(info)
    }

    /// Clear all cached symbol specifications.
    pub fn clear_symbol_cache(&self) {
        self.symbol_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
    }
}
