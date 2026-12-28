#![allow(clippy::disallowed_methods)]
//! Golden binary fixture tests.
//!
//! These tests load binary fixtures from `tests/fixtures/protocol/` and verify
//! that the Rust wire encoder/decoder produces byte-exact output matching the
//! golden fixtures. The same fixtures can be consumed by MQL5 tests to ensure
//! cross-language wire compatibility.
//!
//! Fixtures cover:
//! - CMD_INIT handshake request/response (protocol v10)
//! - CMD_PING request/response
//! - CMD_ORDER_SEND request with all optional trailing fields
//! - Packed structs: PacketHdr, Mt5TradeResult, Mt5Order, Mt5Deal, Mt5Position,
//!   Mt5Tick, Mt5Rate, Mt5OrderCheckResult, Mt5BookLevel, Mt5Stats

use std::fs;
use std::mem::size_of;

use mt5_bridge::client::Mt5Client;
use mt5_bridge::error::Mt5Error;
use mt5_bridge::ffi::{
    Mt5BookLevel, Mt5Deal, Mt5Order, Mt5OrderCheckResult, Mt5Position, Mt5Rate, Mt5Stats, Mt5Tick,
    Mt5TradeResult, PacketHdr, PacketKind, ProtocolCmd, PROTOCOL_VERSION, SUPPORTED_CAPABILITIES,
};
use mt5_bridge::protocol::{
    decode_header, encode_frame_bytes, read_frame, write_frame, PayloadReader, PayloadWriter,
};
use mt5_bridge::transport::ConnectionConfig;

const FIXTURE_DIR: &str = "tests/fixtures/protocol";

fn fixture_path(name: &str) -> String {
    format!("{FIXTURE_DIR}/{name}")
}

fn read_fixture(name: &str) -> Vec<u8> {
    fs::read(fixture_path(name)).unwrap_or_else(|e| panic!("cannot read fixture {name}: {e}"))
}

#[test]
fn v10_handshake_init_request_matches_golden_fixture() {
    let expected = read_fixture("v10_handshake_init_request.bin");

    let mut pw = PayloadWriter::new();
    pw.push_i64(12345);
    pw.push_str("my-secret");
    pw.push_str("Demo-Server");
    pw.push_u32(PROTOCOL_VERSION);
    let payload = pw.into_bytes();

    let encoded = encode_frame_bytes(
        PacketKind::Request,
        ProtocolCmd::Init as u16,
        0,
        42,
        &payload,
    )
    .unwrap();

    assert_eq!(
        encoded, expected,
        "Init request frame does not match golden fixture"
    );

    // Verify header fields via decode_header. Copy fields to locals to avoid
    // taking references to packed-struct fields.
    let hdr_bytes: [u8; 16] = encoded[..16].try_into().unwrap();
    let hdr = decode_header(&hdr_bytes);
    let length = hdr.length;
    let kind = hdr.kind;
    let id = hdr.id;
    let status = hdr.status;
    let request_id = hdr.request_id;
    assert_eq!(length as usize, payload.len());
    assert_eq!(kind, PacketKind::Request as u8);
    assert_eq!(id, ProtocolCmd::Init as u16);
    assert_eq!(status, 0);
    assert_eq!(request_id, 42);

    // Verify payload fields via PayloadReader (little-endian).
    let mut pr = PayloadReader::new(&encoded[16..]);
    assert_eq!(pr.read_i64().unwrap(), 12345);
    assert_eq!(pr.read_str().unwrap(), "my-secret");
    assert_eq!(pr.read_str().unwrap(), "Demo-Server");
    assert_eq!(pr.read_u32().unwrap(), PROTOCOL_VERSION);
    assert_eq!(pr.remaining(), 0);
}

#[test]
fn v10_handshake_init_response_matches_golden_fixture() {
    let expected = read_fixture("v10_handshake_init_response.bin");

    // Capability bitmask and protocol version as advertised by the EA.
    let capabilities: u32 = SUPPORTED_CAPABILITIES;
    let mut payload = PayloadWriter::new();
    payload.push_u32(capabilities);
    payload.push_u32(PROTOCOL_VERSION);
    let payload = payload.into_bytes();

    let encoded = encode_frame_bytes(
        PacketKind::Response,
        ProtocolCmd::Init as u16,
        1,
        42,
        &payload,
    )
    .unwrap();

    assert_eq!(
        encoded, expected,
        "Init response frame does not match golden fixture"
    );

    let hdr_bytes: [u8; 16] = encoded[..16].try_into().unwrap();
    let hdr = decode_header(&hdr_bytes);
    let kind = hdr.kind;
    let id = hdr.id;
    let status = hdr.status;
    let request_id = hdr.request_id;
    assert_eq!(kind, PacketKind::Response as u8);
    assert_eq!(id, ProtocolCmd::Init as u16);
    assert_eq!(status, 1);
    assert_eq!(request_id, 42);

    let mut pr = PayloadReader::new(&encoded[16..]);
    assert_eq!(pr.read_u32().unwrap(), capabilities);
    assert_eq!(pr.read_u32().unwrap(), PROTOCOL_VERSION);
    assert_eq!(pr.remaining(), 0);
}

#[test]
fn v10_ping_request_matches_golden_fixture() {
    let expected = read_fixture("v10_ping_request.bin");

    let encoded =
        encode_frame_bytes(PacketKind::Request, ProtocolCmd::Ping as u16, 0, 99, &[]).unwrap();

    assert_eq!(
        encoded, expected,
        "Ping request frame does not match golden fixture"
    );

    let hdr_bytes: [u8; 16] = encoded[..16].try_into().unwrap();
    let hdr = decode_header(&hdr_bytes);
    let length = hdr.length;
    let kind = hdr.kind;
    let id = hdr.id;
    let status = hdr.status;
    let request_id = hdr.request_id;
    assert_eq!(length, 0);
    assert_eq!(kind, PacketKind::Request as u8);
    assert_eq!(id, ProtocolCmd::Ping as u16);
    assert_eq!(status, 0);
    assert_eq!(request_id, 99);
}

#[test]
fn v10_ping_response_matches_golden_fixture() {
    let expected = read_fixture("v10_ping_response.bin");

    let mut pw = PayloadWriter::new();
    pw.push_i64(1_700_000_000);
    pw.push_u64(42_000);
    pw.push_u32(PROTOCOL_VERSION);
    let payload = pw.into_bytes();

    let encoded = encode_frame_bytes(
        PacketKind::Response,
        ProtocolCmd::Ping as u16,
        1,
        99,
        &payload,
    )
    .unwrap();

    assert_eq!(
        encoded, expected,
        "Ping response frame does not match golden fixture"
    );

    let hdr_bytes: [u8; 16] = encoded[..16].try_into().unwrap();
    let hdr = decode_header(&hdr_bytes);
    let kind = hdr.kind;
    let id = hdr.id;
    let status = hdr.status;
    let request_id = hdr.request_id;
    assert_eq!(kind, PacketKind::Response as u8);
    assert_eq!(id, ProtocolCmd::Ping as u16);
    assert_eq!(status, 1);
    assert_eq!(request_id, 99);

    let mut pr = PayloadReader::new(&encoded[16..]);
    assert_eq!(pr.read_i64().unwrap(), 1_700_000_000);
    assert_eq!(pr.read_u64().unwrap(), 42_000);
    assert_eq!(pr.read_u32().unwrap(), PROTOCOL_VERSION);
    assert_eq!(pr.remaining(), 0);
}

#[test]
fn v10_order_send_full_request_matches_golden_fixture() {
    let expected = read_fixture("v10_order_send_full_request.bin");

    // Full OrderSend payload with all optional trailing fields.
    let effective_cmt = "cid:ABC123DEF4567:scalp";
    let mut pw = PayloadWriter::new();
    pw.push_str("EURUSD");
    pw.push_i32(0); // Buy
    pw.push_f64(0.1);
    pw.push_f64(1.0850);
    pw.push_f64(1.0800);
    pw.push_f64(1.0900);
    pw.push_str(effective_cmt);
    pw.push_u32(10);
    pw.push_i64(0);
    pw.push_u64(20240101);
    // Optional trailing fields:
    pw.push_u8(2); // type_filling = IOC
    pw.push_f64(1.0790); // stop_limit
    pw.push_u8(4); // type_time = SPECIFIED_DAY
    pw.push_u64(555); // position
    pw.push_u64(666); // position_by
    pw.push_u8(0); // trade_action = DEAL
    let payload = pw.into_bytes();

    let encoded = encode_frame_bytes(
        PacketKind::Request,
        ProtocolCmd::OrderSend as u16,
        0,
        101,
        &payload,
    )
    .unwrap();

    assert_eq!(
        encoded, expected,
        "OrderSend full request frame does not match golden fixture"
    );

    // Verify payload field-by-field via PayloadReader.
    let mut pr = PayloadReader::new(&encoded[16..]);
    assert_eq!(pr.read_str().unwrap(), "EURUSD");
    assert_eq!(pr.read_i32().unwrap(), 0);
    assert!((pr.read_f64().unwrap() - 0.1).abs() < 1e-12);
    assert!((pr.read_f64().unwrap() - 1.0850).abs() < 1e-12);
    assert!((pr.read_f64().unwrap() - 1.0800).abs() < 1e-12);
    assert!((pr.read_f64().unwrap() - 1.0900).abs() < 1e-12);
    assert_eq!(pr.read_str().unwrap(), effective_cmt);
    assert_eq!(pr.read_u32().unwrap(), 10);
    assert_eq!(pr.read_i64().unwrap(), 0);
    assert_eq!(pr.read_u64().unwrap(), 20240101);
    assert_eq!(pr.read_u8().unwrap(), 2); // type_filling
    assert!((pr.read_f64().unwrap() - 1.0790).abs() < 1e-12); // stop_limit
    assert_eq!(pr.read_u8().unwrap(), 4); // type_time
    assert_eq!(pr.read_u64().unwrap(), 555); // position
    assert_eq!(pr.read_u64().unwrap(), 666); // position_by
    assert_eq!(pr.read_u8().unwrap(), 0); // trade_action
    assert_eq!(pr.remaining(), 0);
}

#[test]
fn packed_packet_hdr_matches_golden_fixture() {
    let expected = read_fixture("packed_PacketHdr.bin");
    assert_eq!(expected.len(), size_of::<PacketHdr>());

    // Decode the golden bytes into a PacketHdr and verify fields.
    let hdr_arr: [u8; 16] = expected[..16].try_into().unwrap();
    let hdr = decode_header(&hdr_arr);
    let length = hdr.length;
    let kind = hdr.kind;
    let pad = hdr._pad;
    let id = hdr.id;
    let status = hdr.status;
    let request_id = hdr.request_id;
    assert_eq!(length, 100);
    assert_eq!(kind, PacketKind::Response as u8);
    assert_eq!(pad, 0);
    assert_eq!(id, ProtocolCmd::Ping as u16);
    assert_eq!(status, 1);
    assert_eq!(request_id, 777);

    // Re-encode must produce identical bytes.
    let reencoded = encode_frame_bytes(
        PacketKind::Response,
        ProtocolCmd::Ping as u16,
        1,
        777,
        &[0u8; 100],
    )
    .unwrap();
    assert_eq!(&reencoded[..16], expected);
}

#[test]
fn packed_mt5_trade_result_matches_golden_fixture() {
    let expected = read_fixture("packed_Mt5TradeResult.bin");
    assert_eq!(expected.len(), size_of::<Mt5TradeResult>());

    // Read fields from raw bytes using little-endian conversion (avoids unaligned
    // references to packed struct fields).
    let retcode = u32::from_le_bytes(expected[0..4].try_into().unwrap());
    let deal = u64::from_le_bytes(expected[4..12].try_into().unwrap());
    let order = u64::from_le_bytes(expected[12..20].try_into().unwrap());
    let position = u64::from_le_bytes(expected[20..28].try_into().unwrap());
    let volume = f64::from_le_bytes(expected[28..36].try_into().unwrap());
    let price = f64::from_le_bytes(expected[36..44].try_into().unwrap());
    let bid = f64::from_le_bytes(expected[44..52].try_into().unwrap());
    let ask = f64::from_le_bytes(expected[52..60].try_into().unwrap());
    let request_id = u64::from_le_bytes(expected[92..100].try_into().unwrap());
    let retcode_external = u32::from_le_bytes(expected[100..104].try_into().unwrap());

    assert_eq!(retcode, 10009);
    assert_eq!(deal, 50001);
    assert_eq!(order, 50002);
    assert_eq!(position, 50003);
    assert!((volume - 0.1).abs() < 1e-12);
    assert!((price - 1.0850).abs() < 1e-12);
    assert!((bid - 1.0848).abs() < 1e-12);
    assert!((ask - 1.0852).abs() < 1e-12);
    assert_eq!(request_id, 42);
    assert_eq!(retcode_external, 0);

    // Round-trip: deserialize and re-serialize must match golden bytes.
    let raw: Mt5TradeResult =
        unsafe { std::ptr::read_unaligned(expected.as_ptr() as *const Mt5TradeResult) };
    let reserialized =
        unsafe { std::slice::from_raw_parts(&raw as *const Mt5TradeResult as *const u8, 104) };
    assert_eq!(reserialized, expected);
}

#[test]
fn packed_mt5_order_matches_golden_fixture() {
    let expected = read_fixture("packed_Mt5Order.bin");
    assert_eq!(expected.len(), size_of::<Mt5Order>());

    let ticket = u64::from_le_bytes(expected[0..8].try_into().unwrap());
    let time_setup = i64::from_le_bytes(expected[8..16].try_into().unwrap());
    let order_type = i32::from_le_bytes(expected[48..52].try_into().unwrap());
    let type_time = i32::from_le_bytes(expected[52..56].try_into().unwrap());
    let type_filling = i32::from_le_bytes(expected[56..60].try_into().unwrap());
    let state = i32::from_le_bytes(expected[60..64].try_into().unwrap());
    let magic = u64::from_le_bytes(expected[64..72].try_into().unwrap());
    let position_id = u64::from_le_bytes(expected[72..80].try_into().unwrap());
    let position_by_id = u64::from_le_bytes(expected[80..88].try_into().unwrap());
    let reason = i32::from_le_bytes(expected[88..92].try_into().unwrap());
    let volume_initial = f64::from_le_bytes(expected[92..100].try_into().unwrap());
    let price_open = f64::from_le_bytes(expected[108..116].try_into().unwrap());
    let price_stoplimit = f64::from_le_bytes(expected[140..148].try_into().unwrap());

    assert_eq!(ticket, 1);
    assert_eq!(time_setup, 2);
    assert_eq!(order_type, 7);
    assert_eq!(type_time, 8);
    assert_eq!(type_filling, 9);
    assert_eq!(state, 10);
    assert_eq!(magic, 11);
    assert_eq!(position_id, 12);
    assert_eq!(position_by_id, 13);
    assert_eq!(reason, 14);
    assert!((volume_initial - 15.0).abs() < 1e-12);
    assert!((price_open - 17.0).abs() < 1e-12);
    assert!((price_stoplimit - 21.0).abs() < 1e-12);

    let raw: Mt5Order = unsafe { std::ptr::read_unaligned(expected.as_ptr() as *const Mt5Order) };
    let reserialized =
        unsafe { std::slice::from_raw_parts(&raw as *const Mt5Order as *const u8, 244) };
    assert_eq!(reserialized, expected);
}

#[test]
fn packed_mt5_deal_matches_golden_fixture() {
    let expected = read_fixture("packed_Mt5Deal.bin");
    assert_eq!(expected.len(), size_of::<Mt5Deal>());

    let ticket = u64::from_le_bytes(expected[0..8].try_into().unwrap());
    let order = u64::from_le_bytes(expected[8..16].try_into().unwrap());
    let position_id = u64::from_le_bytes(expected[16..24].try_into().unwrap());
    let time = i64::from_le_bytes(expected[24..32].try_into().unwrap());
    let time_msc = i64::from_le_bytes(expected[32..40].try_into().unwrap());
    let deal_type = i32::from_le_bytes(expected[40..44].try_into().unwrap());
    let entry = i32::from_le_bytes(expected[44..48].try_into().unwrap());
    let magic = u64::from_le_bytes(expected[48..56].try_into().unwrap());
    let volume = f64::from_le_bytes(expected[56..64].try_into().unwrap());
    let price = f64::from_le_bytes(expected[64..72].try_into().unwrap());

    assert_eq!(ticket, 1);
    assert_eq!(order, 2);
    assert_eq!(position_id, 3);
    assert_eq!(time, 4);
    assert_eq!(time_msc, 4000);
    assert_eq!(deal_type, 5);
    assert_eq!(entry, 6);
    assert_eq!(magic, 7);
    assert!((volume - 8.0).abs() < 1e-12);
    assert!((price - 9.0).abs() < 1e-12);

    let raw: Mt5Deal = unsafe { std::ptr::read_unaligned(expected.as_ptr() as *const Mt5Deal) };
    let reserialized =
        unsafe { std::slice::from_raw_parts(&raw as *const Mt5Deal as *const u8, 204) };
    assert_eq!(reserialized, expected);
}

#[test]
fn packed_mt5_position_matches_golden_fixture() {
    let expected = read_fixture("packed_Mt5Position.bin");
    assert_eq!(expected.len(), size_of::<Mt5Position>());

    let ticket = u64::from_le_bytes(expected[0..8].try_into().unwrap());
    let time = i64::from_le_bytes(expected[8..16].try_into().unwrap());
    let position_type = i32::from_le_bytes(expected[16..20].try_into().unwrap());
    let magic = u64::from_le_bytes(expected[20..28].try_into().unwrap());
    let volume = f64::from_le_bytes(expected[28..36].try_into().unwrap());
    let price_open = f64::from_le_bytes(expected[36..44].try_into().unwrap());

    assert_eq!(ticket, 1);
    assert_eq!(time, 2);
    assert_eq!(position_type, 0); // Buy
    assert_eq!(magic, 11);
    assert!((volume - 0.1).abs() < 1e-12);
    assert!((price_open - 1.0850).abs() < 1e-12);

    let raw: Mt5Position =
        unsafe { std::ptr::read_unaligned(expected.as_ptr() as *const Mt5Position) };
    let reserialized =
        unsafe { std::slice::from_raw_parts(&raw as *const Mt5Position as *const u8, 184) };
    assert_eq!(reserialized, expected);
}

#[test]
fn packed_mt5_tick_matches_golden_fixture() {
    let expected = read_fixture("packed_Mt5Tick.bin");
    assert_eq!(expected.len(), size_of::<Mt5Tick>());

    let time = i64::from_le_bytes(expected[0..8].try_into().unwrap());
    let bid = f64::from_le_bytes(expected[8..16].try_into().unwrap());
    let ask = f64::from_le_bytes(expected[16..24].try_into().unwrap());
    let last = f64::from_le_bytes(expected[24..32].try_into().unwrap());
    let volume = u64::from_le_bytes(expected[32..40].try_into().unwrap());
    let flags = u32::from_le_bytes(expected[40..44].try_into().unwrap());

    assert_eq!(time, 1_700_000_000);
    assert!((bid - 1.1).abs() < 1e-12);
    assert!((ask - 1.1002).abs() < 1e-12);
    assert!((last - 1.1001).abs() < 1e-12);
    assert_eq!(volume, 50);
    assert_eq!(flags, 3);

    let raw: Mt5Tick = unsafe { std::ptr::read_unaligned(expected.as_ptr() as *const Mt5Tick) };
    let reserialized =
        unsafe { std::slice::from_raw_parts(&raw as *const Mt5Tick as *const u8, 52) };
    assert_eq!(reserialized, expected);
}

#[test]
fn packed_mt5_rate_matches_golden_fixture() {
    let expected = read_fixture("packed_Mt5Rate.bin");
    assert_eq!(expected.len(), size_of::<Mt5Rate>());

    let time = i64::from_le_bytes(expected[0..8].try_into().unwrap());
    let open = f64::from_le_bytes(expected[8..16].try_into().unwrap());
    let high = f64::from_le_bytes(expected[16..24].try_into().unwrap());
    let low = f64::from_le_bytes(expected[24..32].try_into().unwrap());
    let close = f64::from_le_bytes(expected[32..40].try_into().unwrap());
    let volume = i64::from_le_bytes(expected[40..48].try_into().unwrap());
    let spread = i32::from_le_bytes(expected[48..52].try_into().unwrap());

    assert_eq!(time, 1_700_000_000);
    assert!((open - 1.0850).abs() < 1e-12);
    assert!((high - 1.0860).abs() < 1e-12);
    assert!((low - 1.0840).abs() < 1e-12);
    assert!((close - 1.0855).abs() < 1e-12);
    assert_eq!(volume, 100);
    assert_eq!(spread, 12);

    let raw: Mt5Rate = unsafe { std::ptr::read_unaligned(expected.as_ptr() as *const Mt5Rate) };
    let reserialized =
        unsafe { std::slice::from_raw_parts(&raw as *const Mt5Rate as *const u8, 60) };
    assert_eq!(reserialized, expected);
}

#[test]
fn packed_mt5_order_check_result_matches_golden_fixture() {
    let expected = read_fixture("packed_Mt5OrderCheckResult.bin");
    assert_eq!(expected.len(), size_of::<Mt5OrderCheckResult>());

    let retcode = u32::from_le_bytes(expected[0..4].try_into().unwrap());
    let balance = f64::from_le_bytes(expected[4..12].try_into().unwrap());
    let equity = f64::from_le_bytes(expected[12..20].try_into().unwrap());
    let profit = f64::from_le_bytes(expected[20..28].try_into().unwrap());
    let margin = f64::from_le_bytes(expected[28..36].try_into().unwrap());
    let margin_free = f64::from_le_bytes(expected[36..44].try_into().unwrap());
    let margin_level = f64::from_le_bytes(expected[44..52].try_into().unwrap());

    assert_eq!(retcode, 10009);
    assert!((balance - 10000.0).abs() < 1e-12);
    assert!((equity - 10000.0).abs() < 1e-12);
    assert!((profit - 0.0).abs() < 1e-12);
    assert!((margin - 500.0).abs() < 1e-12);
    assert!((margin_free - 9500.0).abs() < 1e-12);
    assert!((margin_level - 2000.0).abs() < 1e-12);

    let raw: Mt5OrderCheckResult =
        unsafe { std::ptr::read_unaligned(expected.as_ptr() as *const Mt5OrderCheckResult) };
    let reserialized =
        unsafe { std::slice::from_raw_parts(&raw as *const Mt5OrderCheckResult as *const u8, 84) };
    assert_eq!(reserialized, expected);
}

#[test]
fn packed_mt5_book_level_matches_golden_fixture() {
    let expected = read_fixture("packed_Mt5BookLevel.bin");
    assert_eq!(expected.len(), size_of::<Mt5BookLevel>());

    let book_type = i32::from_le_bytes(expected[0..4].try_into().unwrap());
    let price = f64::from_le_bytes(expected[4..12].try_into().unwrap());
    let volume = f64::from_le_bytes(expected[12..20].try_into().unwrap());

    assert_eq!(book_type, 1); // buy/bid
    assert!((price - 1.0848).abs() < 1e-12);
    assert!((volume - 10.0).abs() < 1e-12);

    let raw: Mt5BookLevel =
        unsafe { std::ptr::read_unaligned(expected.as_ptr() as *const Mt5BookLevel) };
    let reserialized =
        unsafe { std::slice::from_raw_parts(&raw as *const Mt5BookLevel as *const u8, 28) };
    assert_eq!(reserialized, expected);
}

#[test]
fn packed_mt5_stats_matches_golden_fixture() {
    let expected = read_fixture("packed_Mt5Stats.bin");
    assert_eq!(expected.len(), size_of::<Mt5Stats>());

    let uptime_secs = u64::from_le_bytes(expected[0..8].try_into().unwrap());
    let requests_total = u64::from_le_bytes(expected[8..16].try_into().unwrap());
    let protocol = u32::from_le_bytes(expected[60..64].try_into().unwrap());

    assert_eq!(uptime_secs, 100);
    assert_eq!(requests_total, 500);
    assert_eq!(protocol, PROTOCOL_VERSION);

    let raw: Mt5Stats = unsafe { std::ptr::read_unaligned(expected.as_ptr() as *const Mt5Stats) };
    let reserialized =
        unsafe { std::slice::from_raw_parts(&raw as *const Mt5Stats as *const u8, 64) };
    assert_eq!(reserialized, expected);
}

#[test]
fn little_endian_is_used_for_all_multi_byte_fields() {
    // Verify that u32, i32, u64, i64, f64 are all encoded little-endian.
    let mut pw = PayloadWriter::new();
    pw.push_u32(0x11223344);
    pw.push_i32(-1);
    pw.push_u64(0x1122334455667788);
    pw.push_i64(-1);
    pw.push_f64(1.0);
    let bytes = pw.into_bytes();

    // u32 0x11223344 LE -> 44 33 22 11
    assert_eq!(&bytes[0..4], &[0x44, 0x33, 0x22, 0x11]);
    // i32 -1 LE -> ff ff ff ff
    assert_eq!(&bytes[4..8], &[0xff, 0xff, 0xff, 0xff]);
    // u64 0x1122334455667788 LE -> 88 77 66 55 44 33 22 11
    assert_eq!(
        &bytes[8..16],
        &[0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]
    );
    // i64 -1 LE -> ff ff ff ff ff ff ff ff
    assert_eq!(&bytes[16..24], &[0xff; 8]);
    // f64 1.0 LE -> 00 00 00 00 00 00 f0 3f
    assert_eq!(
        &bytes[24..32],
        &[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xf0, 0x3f]
    );
}

#[test]
fn packed_struct_sizes_match_declared_layout() {
    assert_eq!(size_of::<PacketHdr>(), 16);
    assert_eq!(size_of::<Mt5TradeResult>(), 104);
    assert_eq!(size_of::<Mt5Order>(), 244);
    assert_eq!(size_of::<Mt5Deal>(), 204);
    assert_eq!(size_of::<Mt5Position>(), 184);
    assert_eq!(size_of::<Mt5Tick>(), 52);
    assert_eq!(size_of::<Mt5Rate>(), 60);
    assert_eq!(size_of::<Mt5OrderCheckResult>(), 84);
    assert_eq!(size_of::<Mt5BookLevel>(), 28);
    assert_eq!(size_of::<Mt5Stats>(), 64);
}

#[test]
fn manifest_describes_all_fixtures() {
    let manifest_text = fs::read_to_string(format!("{FIXTURE_DIR}/manifest.json")).unwrap();
    assert!(!manifest_text.is_empty());

    // Every fixture file referenced in the manifest must exist on disk.
    for line in manifest_text.lines() {
        if let Some(file) = line.trim().strip_prefix("\"file\": \"") {
            let file = file.strip_suffix("\",").unwrap_or(file);
            if !file.is_empty() {
                let path = fixture_path(file);
                assert!(
                    fs::metadata(&path).is_ok(),
                    "manifest references missing fixture {file}"
                );
            }
        }
    }
}
// ════════════════════════════════════════════════════════════════════════════
// Handshake compatibility: protocol version negotiation
// ════════════════════════════════════════════════════════════════════════════
// The handshake requires exact protocol-version equality. v10 clients talk to
// v10 EAs; older or mismatched versions must be rejected at handshake.

fn spawn_handshake_server(
    server_stream: tokio::io::DuplexStream,
    version: u32,
    accept: bool,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let mut server_stream = server_stream;
            let frame = read_frame(&mut server_stream).await.unwrap();
            let cmd_id = frame.header.id;
            let req_id = frame.header.request_id;
            assert_eq!(cmd_id, ProtocolCmd::Init as u16);

            // Parse the client's requested protocol version from the payload.
            let mut pr = PayloadReader::new(&frame.payload);
            let _login = pr.read_i64().unwrap();
            let _secret = pr.read_str().unwrap();
            let _server = pr.read_str().unwrap();
            let client_ver = pr.read_u32().unwrap();

            let accepted = accept && client_ver == version;
            let status = if accepted { 1 } else { -1 };
            let payload: Vec<u8> = if accepted {
                let mut pw = PayloadWriter::new();
                pw.push_u32(SUPPORTED_CAPABILITIES);
                pw.push_u32(PROTOCOL_VERSION);
                pw.into_bytes()
            } else {
                vec![]
            };

            let _ = write_frame(
                &mut server_stream,
                PacketKind::Response,
                cmd_id,
                status,
                req_id,
                &payload,
            )
            .await;
        })
    })
}

#[test]
fn handshake_accepts_current_protocol_version_v10() {
    let (client_stream, server_stream) = tokio::io::duplex(8192);
    let _server_handle = spawn_handshake_server(server_stream, PROTOCOL_VERSION, true);

    std::thread::sleep(std::time::Duration::from_millis(50));

    let client = Mt5Client::from_stream(
        client_stream,
        ConnectionConfig::default(),
        12345,
        "secret",
        "Demo-Server",
        true,
    );

    assert!(client.is_ok(), "v10 handshake must be accepted");
}

#[test]
fn handshake_rejects_older_protocol_version_v9() {
    let (client_stream, server_stream) = tokio::io::duplex(8192);
    let _server_handle = spawn_handshake_server(server_stream, PROTOCOL_VERSION - 1, true);

    std::thread::sleep(std::time::Duration::from_millis(50));

    // Client speaks v10 but the server only supports v9 → mismatch → reject.
    let client = Mt5Client::from_stream(
        client_stream,
        ConnectionConfig::default(),
        12345,
        "secret",
        "Demo-Server",
        true,
    );

    let err = client
        .err()
        .expect("v10 client vs v9 server must be rejected");
    assert!(
        matches!(err, Mt5Error::InitFailed(_)),
        "expected InitFailed, got {err:?}"
    );
}

#[test]
fn handshake_rejects_response_missing_protocol_version() {
    let (client_stream, server_stream) = tokio::io::duplex(8192);
    let server_handle = std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let mut server_stream = server_stream;
            let frame = read_frame(&mut server_stream).await.unwrap();
            let payload = SUPPORTED_CAPABILITIES.to_le_bytes();
            let _ = write_frame(
                &mut server_stream,
                PacketKind::Response,
                ProtocolCmd::Init as u16,
                1,
                frame.header.request_id,
                &payload,
            )
            .await;
        });
    });

    std::thread::sleep(std::time::Duration::from_millis(50));

    let client = Mt5Client::from_stream(
        client_stream,
        ConnectionConfig::default(),
        12345,
        "secret",
        "Demo-Server",
        true,
    );
    let err = client
        .err()
        .expect("short handshake response must be rejected");
    assert!(
        matches!(err, Mt5Error::InitFailed(-1)),
        "expected InitFailed(-1), got {err:?}"
    );
    server_handle.join().unwrap();
}

#[test]
fn handshake_rejects_newer_protocol_version_v11() {
    let (client_stream, server_stream) = tokio::io::duplex(8192);
    let _server_handle = spawn_handshake_server(server_stream, PROTOCOL_VERSION + 1, true);

    std::thread::sleep(std::time::Duration::from_millis(50));

    // Client speaks v10 but server advertises v11 → reject.
    let client = Mt5Client::from_stream(
        client_stream,
        ConnectionConfig::default(),
        12345,
        "secret",
        "Demo-Server",
        true,
    );

    let err = client
        .err()
        .expect("v10 client vs v11 server must be rejected");
    assert!(
        matches!(err, Mt5Error::InitFailed(_)),
        "expected InitFailed, got {err:?}"
    );
}

#[test]
fn handshake_permissive_server_accepts_v10_client() {
    let (client_stream, server_stream) = tokio::io::duplex(8192);

    // Server that accepts any init regardless of version payload.
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let mut server_stream = server_stream;
            let frame = read_frame(&mut server_stream).await.unwrap();
            let cmd_id = frame.header.id;
            let req_id = frame.header.request_id;
            assert_eq!(cmd_id, ProtocolCmd::Init as u16);
            // Always accept regardless of request version payload.
            let mut payload = PayloadWriter::new();
            payload.push_u32(SUPPORTED_CAPABILITIES);
            payload.push_u32(PROTOCOL_VERSION);
            let _ = write_frame(
                &mut server_stream,
                PacketKind::Response,
                cmd_id,
                1,
                req_id,
                &payload.into_bytes(),
            )
            .await;
        })
    });

    std::thread::sleep(std::time::Duration::from_millis(50));

    let client = Mt5Client::from_stream(
        client_stream,
        ConnectionConfig::default(),
        12345,
        "secret",
        "Demo-Server",
        true,
    );

    assert!(client.is_ok(), "permissive server must accept v10 client");
}
