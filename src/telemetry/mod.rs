//! Telemetry / metrics export for bridge observability.
//!
//! Gated on the `metrics` feature. Backed by the `prometheus` crate.
//! Metrics are registered against a global process-wide registry and can be
//! exported in prometheus text format via [`crate::telemetry::prometheus::encode`].
//!
//! Production wiring and scope:
//! - `requests_total` increments for every request frame written to a pipe
//!   connection, including fire-and-forget async order writes.
//! - `drops_total` increments whenever a pushed event is dropped because a
//!   bounded transport lane or client raw/callback queue is full.
//! - `queue_depth` tracks the combined bulk and priority event queue depth of
//!   the most recently refreshed connection.
//! - `request_latency_us` observes completed request/response round trips
//!   (fire-and-forget writes have no response and are excluded).
//!
//! The counters aggregate across clients in a multi-terminal process, while
//! the queue-depth gauge reflects the latest connection update.

use crate::error::Mt5Error;
use ::prometheus::{exponential_buckets, Histogram, HistogramOpts, IntCounter, IntGauge, Registry};
use std::sync::OnceLock;

pub mod prometheus;

static REGISTRY: OnceLock<Registry> = OnceLock::new();

/// Global prometheus registry shared by all metric handles.
pub fn registry() -> &'static Registry {
    REGISTRY.get_or_init(Registry::new)
}

/// Pre-registered counter for total bridge requests sent to the MT5 EA.
pub fn requests_total() -> Result<&'static IntCounter, Mt5Error> {
    static HANDLE: OnceLock<Result<IntCounter, Mt5Error>> = OnceLock::new();
    let init = HANDLE.get_or_init(|| {
        let c = IntCounter::new(
            "mt5_bridge_requests_total",
            "Total requests sent to the MT5 EA",
        )
        .map_err(|e| Mt5Error::Other(e.to_string()))?;
        registry()
            .register(Box::new(c.clone()))
            .map_err(|e| Mt5Error::Other(e.to_string()))?;
        Ok(c)
    });
    match init {
        Ok(c) => Ok(c),
        Err(e) => Err(e.clone()),
    }
}

/// Pre-registered counter for total events dropped by the bridge (all types).
pub fn drops_total() -> Result<&'static IntCounter, Mt5Error> {
    static HANDLE: OnceLock<Result<IntCounter, Mt5Error>> = OnceLock::new();
    let init = HANDLE.get_or_init(|| {
        let c = IntCounter::new(
            "mt5_bridge_drops_total",
            "Total events dropped by the bridge",
        )
        .map_err(|e| Mt5Error::Other(e.to_string()))?;
        registry()
            .register(Box::new(c.clone()))
            .map_err(|e| Mt5Error::Other(e.to_string()))?;
        Ok(c)
    });
    match init {
        Ok(c) => Ok(c),
        Err(e) => Err(e.clone()),
    }
}

/// Pre-registered gauge for current event queue depth.
pub fn queue_depth() -> Result<&'static IntGauge, Mt5Error> {
    static HANDLE: OnceLock<Result<IntGauge, Mt5Error>> = OnceLock::new();
    let init = HANDLE.get_or_init(|| {
        let g = IntGauge::new("mt5_bridge_queue_depth", "Current event queue depth")
            .map_err(|e| Mt5Error::Other(e.to_string()))?;
        registry()
            .register(Box::new(g.clone()))
            .map_err(|e| Mt5Error::Other(e.to_string()))?;
        Ok(g)
    });
    match init {
        Ok(g) => Ok(g),
        Err(e) => Err(e.clone()),
    }
}

/// Pre-registered histogram for request round-trip latency in microseconds.
pub fn request_latency_histogram() -> Result<&'static Histogram, Mt5Error> {
    static HANDLE: OnceLock<Result<Histogram, Mt5Error>> = OnceLock::new();
    let init = HANDLE.get_or_init(|| {
        let buckets =
            exponential_buckets(100.0, 2.0, 25).map_err(|e| Mt5Error::Other(e.to_string()))?;
        let h = Histogram::with_opts(
            HistogramOpts::new(
                "mt5_bridge_request_latency_us",
                "Request round-trip latency in microseconds",
            )
            .buckets(buckets),
        )
        .map_err(|e| Mt5Error::Other(e.to_string()))?;
        registry()
            .register(Box::new(h.clone()))
            .map_err(|e| Mt5Error::Other(e.to_string()))?;
        Ok(h)
    });
    match init {
        Ok(h) => Ok(h),
        Err(e) => Err(e.clone()),
    }
}

/// Record a request latency observation (microseconds).
pub fn record_request_latency_us(us: u64) {
    if let Ok(h) = request_latency_histogram() {
        h.observe(us as f64);
    }
}

/// Increment `requests_total` if the metric can be registered.
pub(crate) fn inc_requests_total() {
    if let Ok(c) = requests_total() {
        c.inc();
    }
}

/// Increment `drops_total` if the metric can be registered.
pub(crate) fn inc_drops_total() {
    if let Ok(c) = drops_total() {
        c.inc();
    }
}

/// Update `queue_depth` to the supplied combined depth if the metric can be registered.
pub(crate) fn set_queue_depth(depth: u64) {
    if let Ok(g) = queue_depth() {
        g.set(depth.min(i64::MAX as u64) as i64);
    }
}

pub fn latency_percentiles() -> (u64, u64, u64) {
    let families = registry().gather();
    let payload = families
        .iter()
        .find(|f| f.name() == "mt5_bridge_request_latency_us")
        .and_then(|f| f.metric.first())
        .map(|m| (*m.histogram).clone());
    let Some(payload) = payload else {
        return (0, 0, 0);
    };
    let total = payload.sample_count();
    if total == 0 {
        return (0, 0, 0);
    }
    let buckets = &payload.bucket;
    if buckets.is_empty() {
        return (0, 0, 0);
    }

    // Compute p50, p95, p99 in a single pass through the buckets.
    let targets = [50.0, 95.0, 99.0];
    let mut results = [0u64; 3];
    let mut target_idx = 0usize;
    let mut prev_upper = 0.0f64;
    let mut prev_count = 0u64;

    for bucket in buckets {
        let count = bucket.cumulative_count();
        while target_idx < 3 && count as f64 >= (targets[target_idx] / 100.0) * total as f64 {
            let upper = bucket.upper_bound();
            let target_val = (targets[target_idx] / 100.0) * total as f64;
            if upper.is_infinite() {
                results[target_idx] = prev_upper.max(0.0) as u64;
            } else {
                let span = upper - prev_upper;
                let count_span = count - prev_count;
                let frac = if count_span > 0 && span > 0.0 {
                    ((target_val - prev_count as f64) / count_span as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                results[target_idx] = (prev_upper + frac * span).max(0.0) as u64;
            }
            target_idx += 1;
        }
        if target_idx >= 3 {
            break;
        }
        prev_upper = bucket.upper_bound();
        prev_count = count;
    }

    (results[0], results[1], results[2])
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;

    #[test]
    fn registry_is_shared() {
        assert!(std::ptr::eq(registry(), registry()));
    }

    #[test]
    fn requests_total_increments_and_persists() {
        let c = requests_total().unwrap();
        // Global counters are shared with production paths and other tests, so
        // assert a monotonic delta rather than an absolute value.
        let before = c.get();
        c.inc();
        c.inc();
        c.inc();
        assert!(c.get() >= before + 3);
        // The same handle is returned on subsequent calls.
        assert!(std::ptr::eq(c, requests_total().unwrap()));
    }

    #[test]
    fn queue_depth_gauge_is_registered() {
        let g = queue_depth().unwrap();
        assert!(std::ptr::eq(g, queue_depth().unwrap()));
        assert!(registry()
            .gather()
            .iter()
            .any(|f| f.name() == "mt5_bridge_queue_depth"));
    }

    #[test]
    fn latency_percentiles_are_ordered_when_empty() {
        let (p50, p95, p99) = latency_percentiles();
        assert!(p50 <= p95 && p95 <= p99);
    }

    #[test]
    fn latency_percentiles_record_and_compute() {
        let histogram = request_latency_histogram().unwrap();
        let before = histogram.get_sample_count();
        record_request_latency_us(100);
        record_request_latency_us(200);
        record_request_latency_us(300);
        record_request_latency_us(400);
        record_request_latency_us(500);
        assert!(histogram.get_sample_count() >= before + 5);
        let (p50, p95, p99) = latency_percentiles();
        assert!(p50 <= p95, "p50 should be <= p95");
        assert!(p95 <= p99, "p95 should be <= p99");
        assert!(p99 > 0, "p99 should be positive with observations");
    }

    #[test]
    fn request_latency_histogram_is_shared() {
        assert!(std::ptr::eq(
            request_latency_histogram().unwrap(),
            request_latency_histogram().unwrap()
        ));
    }
}
