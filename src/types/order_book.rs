use crate::ffi::Mt5BookLevel;
use serde::{Deserialize, Serialize};

/// A single DOM level returned by a one-shot order book snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OrderBookLevel {
    /// MT5 `SYMBOL_BOOK_TYPE`: `1` bid, `2` ask, `3` sell, `4` buy.
    pub book_type: i32,
    pub price: f64,
    pub volume: f64,
    pub volume_real: f64,
}

impl From<Mt5BookLevel> for OrderBookLevel {
    fn from(raw: Mt5BookLevel) -> Self {
        Self {
            book_type: raw.book_type,
            price: raw.price,
            volume: raw.volume,
            volume_real: raw.volume_real,
        }
    }
}

/// Point-in-time depth-of-market snapshot for a symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrderBookSnapshot {
    pub symbol: String,
    pub time_msc: i64,
    pub levels: Vec<OrderBookLevel>,
}
