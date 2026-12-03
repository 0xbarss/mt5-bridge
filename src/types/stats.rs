use crate::ffi::Mt5Stats;

/// High-level bridge statistics snapshot returned by [`crate::Mt5Client::stats`].
///
/// Mirrors the wire-packed [`Mt5Stats`] struct returned by
/// `CMD_STATS` (27). All counters are monotonic since the client connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BridgeStats {
    /// Seconds since the client connected.
    pub uptime_secs: u64,
    /// Total number of requests sent to the MT5 EA.
    pub requests_total: u64,
    /// Tick events dropped due to a full event queue.
    pub tick_drops: u64,
    /// Trade events dropped due to a full event queue.
    pub trade_drops: u64,
    /// Book events dropped due to a full event queue.
    pub book_drops: u64,
    /// Bar events dropped due to a full event queue.
    pub bar_drops: u64,
    /// Current number of queued bulk-lane events (ticks and book updates) awaiting dispatch.
    pub tick_queue_depth: u32,
    /// Current number of queued priority-lane events (trades and bars) awaiting dispatch.
    pub trade_queue_depth: u32,
    /// Last error status code reported by the bridge (0 when no error).
    pub last_error: i32,
    /// Wire protocol version negotiated with the EA.
    pub protocol: u32,
    /// 50th percentile request round-trip latency in microseconds (Rust side).
    pub latency_p50_us: u64,
    /// 95th percentile request round-trip latency in microseconds (Rust side).
    pub latency_p95_us: u64,
    /// 99th percentile request round-trip latency in microseconds (Rust side).
    pub latency_p99_us: u64,
}

impl BridgeStats {
    /// Decodes a wire-packed [`crate::ffi::Mt5Stats`] into [`BridgeStats`].
    pub fn from_raw(raw: Mt5Stats) -> Self {
        Self {
            uptime_secs: raw.uptime_secs,
            requests_total: raw.requests_total,
            tick_drops: raw.tick_drops,
            trade_drops: raw.trade_drops,
            book_drops: raw.book_drops,
            bar_drops: raw.bar_drops,
            tick_queue_depth: raw.tick_queue_depth,
            trade_queue_depth: raw.trade_queue_depth,
            last_error: raw.last_error,
            protocol: raw.protocol,
            latency_p50_us: 0,
            latency_p95_us: 0,
            latency_p99_us: 0,
        }
    }
}

impl Default for BridgeStats {
    fn default() -> Self {
        Self {
            uptime_secs: 0,
            requests_total: 0,
            tick_drops: 0,
            trade_drops: 0,
            book_drops: 0,
            bar_drops: 0,
            tick_queue_depth: 0,
            trade_queue_depth: 0,
            last_error: 0,
            protocol: crate::ffi::PROTOCOL_VERSION,
            latency_p50_us: 0,
            latency_p95_us: 0,
            latency_p99_us: 0,
        }
    }
}
