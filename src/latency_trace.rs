//! High-resolution QPC latency tracing for hot-path request instrumentation.
//!
//! When the `latency-trace` feature is disabled, all recording functions compile
//! down to inline no-ops with zero runtime overhead.

use std::path::Path;

/// Instrumentation point in the Rust request/response path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TracePoint {
    /// T0: `direct.rs::order_send` entry.
    T0OrderSendStart = 0,
    /// T1: `frame.rs::write_frame` after `encode_frame_bytes`.
    T1FrameEncoded = 1,
    /// T2: `connection.rs::request` after `write_frame` returns.
    T2PipeWriteDone = 2,
    /// T9: `connection.rs` reader task after `read_frame` returns.
    T9FrameRead = 9,
    /// T10: `connection.rs::request` caller resumed before return.
    T10CallerResumed = 10,
}

/// Single timestamped trace event stored in the preallocated ring buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceRecord {
    pub point: TracePoint,
    pub session_id: u64,
    pub request_id: u32,
    pub qpc: u64,
}

#[cfg(feature = "latency-trace")]
mod imp {
    use super::{TracePoint, TraceRecord};
    use std::io::Write;
    use std::path::Path;
    use std::sync::{Mutex, OnceLock};

    const RING_CAPACITY: usize = 65_536;

    struct TraceRing {
        buf: Vec<TraceRecord>,
        head: usize,
        full: bool,
    }

    impl TraceRing {
        fn new() -> Self {
            Self {
                buf: Vec::with_capacity(RING_CAPACITY),
                head: 0,
                full: false,
            }
        }

        fn push(&mut self, rec: TraceRecord) {
            if self.buf.len() < RING_CAPACITY {
                self.buf.push(rec);
                if self.buf.len() == RING_CAPACITY {
                    self.head = 0;
                    self.full = true;
                }
            } else {
                self.buf[self.head] = rec;
                self.head = (self.head + 1) % RING_CAPACITY;
                self.full = true;
            }
        }

        fn drain(&mut self) -> Vec<TraceRecord> {
            let mut out = Vec::with_capacity(self.buf.len());
            if self.full {
                out.extend_from_slice(&self.buf[self.head..]);
                out.extend_from_slice(&self.buf[..self.head]);
            } else {
                out.extend_from_slice(&self.buf);
            }
            self.buf.clear();
            self.head = 0;
            self.full = false;
            out
        }

        fn clear(&mut self) {
            self.buf.clear();
            self.head = 0;
            self.full = false;
        }
    }

    fn ring() -> &'static Mutex<TraceRing> {
        static RING: OnceLock<Mutex<TraceRing>> = OnceLock::new();
        RING.get_or_init(|| Mutex::new(TraceRing::new()))
    }

    #[cfg(windows)]
    pub fn qpc_frequency() -> u64 {
        static FREQ: OnceLock<u64> = OnceLock::new();
        *FREQ.get_or_init(|| {
            let mut freq: i64 = 0;
            // SAFETY: `freq` is a valid aligned `i64` out-pointer.
            let ok = unsafe {
                windows_sys::Win32::System::Performance::QueryPerformanceFrequency(&mut freq)
            };
            if ok != 0 && freq > 0 {
                freq as u64
            } else {
                10_000_000
            }
        })
    }

    #[cfg(windows)]
    pub fn qpc_now() -> u64 {
        let mut count: i64 = 0;
        // SAFETY: `count` is a valid aligned `i64` out-pointer.
        unsafe {
            windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut count);
        }
        count.max(0) as u64
    }

    #[cfg(not(windows))]
    pub fn qpc_frequency() -> u64 {
        1_000_000_000
    }

    #[cfg(not(windows))]
    pub fn qpc_now() -> u64 {
        static EPOCH: OnceLock<std::time::Instant> = OnceLock::new();
        let epoch = EPOCH.get_or_init(std::time::Instant::now);
        epoch.elapsed().as_nanos().min(u64::MAX as u128) as u64
    }

    pub fn record(point: TracePoint, session_id: u64, request_id: u32) {
        let qpc = qpc_now();
        if let Ok(mut guard) = ring().lock() {
            guard.push(TraceRecord {
                point,
                session_id,
                request_id,
                qpc,
            });
        }
    }

    pub fn drain_records() -> Vec<TraceRecord> {
        match ring().lock() {
            Ok(mut guard) => guard.drain(),
            Err(_) => Vec::new(),
        }
    }

    pub fn clear() {
        if let Ok(mut guard) = ring().lock() {
            guard.clear();
        }
    }

    pub fn flush_to_path(path: &Path) -> std::io::Result<usize> {
        let records = drain_records();
        let freq = qpc_frequency();
        let mut file = std::fs::File::create(path)?;
        writeln!(file, "freq_hz,point,session_id,request_id,qpc")?;
        for rec in &records {
            writeln!(
                file,
                "{},{},{},{},{}",
                freq, rec.point as u8, rec.session_id, rec.request_id, rec.qpc
            )?;
        }
        file.flush()?;
        Ok(records.len())
    }
}

#[cfg(not(feature = "latency-trace"))]
mod imp {
    use super::{TracePoint, TraceRecord};
    use std::path::Path;

    #[inline]
    pub fn qpc_frequency() -> u64 {
        0
    }

    #[inline]
    pub fn qpc_now() -> u64 {
        0
    }

    #[inline]
    pub fn record(_point: TracePoint, _session_id: u64, _request_id: u32) {}

    #[inline]
    pub fn drain_records() -> Vec<TraceRecord> {
        Vec::new()
    }

    #[inline]
    pub fn clear() {}

    #[inline]
    pub fn flush_to_path(_path: &Path) -> std::io::Result<usize> {
        Ok(0)
    }
}

/// Return the QPC tick frequency in Hz (0 when `latency-trace` is disabled).
#[inline]
pub fn qpc_frequency() -> u64 {
    imp::qpc_frequency()
}

/// Read the current QPC timestamp (0 when `latency-trace` is disabled).
#[inline]
pub fn qpc_now() -> u64 {
    imp::qpc_now()
}

/// Record a trace timestamp into the preallocated ring buffer.
#[inline]
pub fn record(point: TracePoint, session_id: u64, request_id: u32) {
    imp::record(point, session_id, request_id);
}

/// Drain all buffered trace records in chronological order.
#[inline]
pub fn drain_records() -> Vec<TraceRecord> {
    imp::drain_records()
}

/// Clear all buffered trace records.
#[inline]
pub fn clear() {
    imp::clear();
}

/// Flush all buffered trace records to a CSV file.
#[inline]
pub fn flush_to_path(path: &Path) -> std::io::Result<usize> {
    imp::flush_to_path(path)
}

/// Flush buffered trace records if `MT5_LATENCY_TRACE_RUST` is set.
pub fn flush_from_env() -> std::io::Result<usize> {
    match std::env::var_os("MT5_LATENCY_TRACE_RUST") {
        Some(path) if !path.is_empty() => flush_to_path(Path::new(&path)),
        _ => Ok(0),
    }
}

#[cfg(all(test, feature = "latency-trace"))]
mod tests {
    use super::*;

    #[test]
    fn qpc_frequency_and_monotonic_now() {
        assert!(qpc_frequency() > 0);
        let a = qpc_now();
        let b = qpc_now();
        assert!(b >= a);
    }

    #[test]
    fn record_drain_and_flush_csv() {
        clear();
        record(TracePoint::T0OrderSendStart, 7, 101);
        record(TracePoint::T1FrameEncoded, 7, 101);
        record(TracePoint::T2PipeWriteDone, 7, 101);
        record(TracePoint::T9FrameRead, 7, 101);
        record(TracePoint::T10CallerResumed, 7, 101);

        let dir = std::env::temp_dir();
        let path = dir.join(format!("mt5_latency_trace_test_{}.csv", std::process::id()));
        let Ok(count) = flush_to_path(&path) else {
            panic!("flush_to_path failed");
        };
        assert!(count >= 5);
        let Ok(content) = std::fs::read_to_string(&path) else {
            panic!("read_to_string failed");
        };
        assert!(content.starts_with("freq_hz,point,session_id,request_id,qpc\n"));
        assert!(content.contains(",0,7,101,"));
        assert!(content.contains(",10,7,101,"));
        let _ = std::fs::remove_file(&path);
    }
}
