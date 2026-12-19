use crate::ffi::{Mt5Tick, Mt5TickEvent};
pub use crate::types::trade_event::BookEvent;
use serde::{Deserialize, Serialize};

/// Real-time quote tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tick {
    pub symbol: String,
    /// Time of the last quote in milliseconds (UTC unix timestamp).
    pub time_msc: i64,
    /// Time of the last quote in seconds (UTC unix timestamp).
    pub time: i64,
    pub bid: f64,
    pub ask: f64,
    pub last: f64,
    pub volume: u64,
    pub flags: u32,
    /// Real volume of the last quote.
    pub volume_real: f64,
    #[serde(default)]
    pub event_seq: u64,
}

impl Tick {
    pub(crate) fn from_raw(symbol: &str, raw: Mt5Tick) -> Self {
        Self {
            symbol: symbol.to_string(),
            time_msc: raw.time,
            time: raw.time / 1000,
            bid: raw.bid,
            ask: raw.ask,
            last: raw.last,
            volume: raw.volume,
            flags: raw.flags,
            volume_real: raw.volume_real,
            event_seq: 0,
        }
    }

    pub fn from_event(raw: Mt5TickEvent) -> Self {
        let sym_len = raw
            .symbol
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(raw.symbol.len());
        let symbol = String::from_utf8_lossy(&raw.symbol[..sym_len])
            .trim()
            .to_string();
        Self {
            symbol,
            time_msc: raw.time_msc,
            time: raw.time_msc / 1000,
            bid: raw.bid,
            ask: raw.ask,
            last: raw.last,
            volume: raw.volume,
            flags: raw.flags,
            volume_real: 0.0,
            event_seq: raw.event_seq,
        }
    }

    /// Spread in quote currency (`ask - bid`).
    pub fn spread(&self) -> f64 {
        self.ask - self.bid
    }

    /// Mid-price (`(ask + bid) / 2.0`).
    pub fn mid(&self) -> f64 {
        (self.ask + self.bid) / 2.0
    }
}

/// Filter flags for historical tick queries (`copy_ticks_from`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[repr(u32)]
pub enum CopyTicksFlags {
    /// Ticks containing Bid and/or Ask price changes (`COPY_TICKS_INFO = 1`).
    Info = 1,
    /// Ticks containing Last price and/or Volume changes (`COPY_TICKS_TRADE = 2`).
    Trade = 2,
    /// All ticks (`COPY_TICKS_ALL = 3`).
    #[default]
    All = 3,
}

impl CopyTicksFlags {
    /// Convert to the MQL5 `ENUM_COPY_TICKS` wire constant.
    pub const fn to_mt5_const(self) -> u32 {
        self as u32
    }

    /// Parse a raw wire/integer flag into [`CopyTicksFlags`].
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            1 => Some(Self::Info),
            2 => Some(Self::Trade),
            3 => Some(Self::All),
            _ => None,
        }
    }
}
