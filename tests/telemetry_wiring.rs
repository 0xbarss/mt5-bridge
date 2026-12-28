#![cfg(all(feature = "metrics", feature = "testing"))]
#![allow(clippy::disallowed_methods)]
//! End-to-end checks that production request paths update Prometheus telemetry
//! and that `BridgeStats` reports the same latency and queue-depth values.

use mt5_bridge::telemetry;
use mt5_bridge::testing::{FakeEaConfig, FakeEaServer};

#[test]
fn production_requests_update_telemetry_counters_and_latency() {
    let client = FakeEaServer::connect(FakeEaConfig::default()).unwrap();

    let requests_before = telemetry::requests_total().unwrap().get();
    let samples_before = telemetry::request_latency_histogram()
        .unwrap()
        .get_sample_count();

    for _ in 0..3 {
        client.ping().unwrap();
    }

    let stats = client.stats().unwrap();
    let requests_after = telemetry::requests_total().unwrap().get();
    let samples_after = telemetry::request_latency_histogram()
        .unwrap()
        .get_sample_count();

    assert_eq!(requests_after - requests_before, 3);
    assert_eq!(samples_after - samples_before, 3);
    assert_eq!(stats.requests_total, requests_after);

    let (p50, p95, p99) = telemetry::latency_percentiles();
    assert_eq!(stats.latency_p50_us, p50);
    assert_eq!(stats.latency_p95_us, p95);
    assert_eq!(stats.latency_p99_us, p99);

    let combined_depth = i64::from(stats.tick_queue_depth) + i64::from(stats.trade_queue_depth);
    assert_eq!(telemetry::queue_depth().unwrap().get(), combined_depth);
}
