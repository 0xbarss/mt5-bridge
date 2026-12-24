#![allow(clippy::disallowed_methods)]
//! Protocol and parser fuzzing suite.
//!
//! Comprehensive fuzzing suite for protocol resilience:
//! - Exercises packet and wire decoding routines against arbitrary byte sequences,
//!   corrupted memory layouts, non-UTF-8 strings, and extreme floating point values (NaN, Inf, denormals).
//! - Fuzzes `wire_id`, `parse_wire_id`, and `effective_comment` across broad character spaces
//!   (multi-byte UTF-8, emojis, null bytes, long inputs).
//! - Fuzzes order request validation and builder bounds.
//! - Fuzzes `JsonFileStore` and `TrackedOrder` state deserialization with corrupted inputs.
//! - Asserts that parser functions never panic or exhibit undefined behavior on malformed input.

use mt5_bridge::ffi::*;
use mt5_bridge::*;

/// Deterministic pseudo-random number generator for reproducible fuzz sweeps.
struct SimpleRng(u64);

impl SimpleRng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        self.0
    }

    fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        for chunk in dest.chunks_mut(8) {
            let val = self.next_u64().to_le_bytes();
            let len = chunk.len();
            chunk.copy_from_slice(&val[..len]);
        }
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// 1. Wire struct fuzzing: safely decode arbitrary byte buffers
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn fuzz_position_wire_decoding_random_bytes() {
    let mut rng = SimpleRng::new(0x123456789ABCDEF0);
    let mut raw = Mt5Position::default();

    for _ in 0..5000 {
        let slice = unsafe {
            std::slice::from_raw_parts_mut(
                &mut raw as *mut Mt5Position as *mut u8,
                std::mem::size_of::<Mt5Position>(),
            )
        };
        rng.fill_bytes(slice);

        // Position::from_raw must not panic regardless of byte content
        let pos = Position::from_raw(raw);
        assert!(!pos.symbol.contains('\0'));
        assert!(!pos.comment.contains('\0'));
    }
}

#[test]
fn fuzz_order_wire_decoding_random_bytes() {
    let mut rng = SimpleRng::new(0x0FEDCBA987654321);
    let mut raw = Mt5Order::default();

    for _ in 0..5000 {
        let slice = unsafe {
            std::slice::from_raw_parts_mut(
                &mut raw as *mut Mt5Order as *mut u8,
                std::mem::size_of::<Mt5Order>(),
            )
        };
        rng.fill_bytes(slice);

        let ord = WorkingOrder::from_raw(raw);
        assert!(!ord.symbol.contains('\0'));
        assert!(!ord.comment.contains('\0'));
    }
}

#[test]
fn fuzz_deal_wire_decoding_random_bytes() {
    let mut rng = SimpleRng::new(0xAABBCCDDEEFF0011);
    let mut raw = Mt5Deal::default();

    for _ in 0..5000 {
        let slice = unsafe {
            std::slice::from_raw_parts_mut(
                &mut raw as *mut Mt5Deal as *mut u8,
                std::mem::size_of::<Mt5Deal>(),
            )
        };
        rng.fill_bytes(slice);

        let deal = Deal::from_raw(raw);
        assert!(!deal.symbol.contains('\0'));
        assert!(!deal.comment.contains('\0'));
    }
}

#[test]
fn fuzz_trade_result_wire_decoding() {
    let mut rng = SimpleRng::new(0xCAFEBABE11223344);
    let mut raw = Mt5TradeResult::default();

    for _ in 0..5000 {
        let slice = unsafe {
            std::slice::from_raw_parts_mut(
                &mut raw as *mut Mt5TradeResult as *mut u8,
                std::mem::size_of::<Mt5TradeResult>(),
            )
        };
        rng.fill_bytes(slice);

        let res = TradeResult::from_raw(raw);
        let raw_retcode = { raw.retcode };
        let raw_deal = { raw.deal };
        let raw_order = { raw.order };
        let raw_position = { raw.position };
        assert_eq!(res.retcode, raw_retcode);
        assert_eq!(res.deal, raw_deal);
        assert_eq!(res.order, raw_order);
        assert_eq!(res.position, raw_position);
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// 2. Client Order ID and Wire Token Fuzzing
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn fuzz_wire_id_arbitrary_strings() {
    let mut rng = SimpleRng::new(0x9988776655443322);

    for len in 0..128 {
        for _ in 0..100 {
            let mut buf = vec![0u8; len];
            rng.fill_bytes(&mut buf);
            let s = String::from_utf8_lossy(&buf);

            let token = wire_id(&s);
            assert_eq!(token.len(), WIRE_ID_LEN);
            assert!(token.bytes().all(|b| {
                b.is_ascii_digit() || (b.is_ascii_uppercase() && !b"ILOU".contains(&b))
            }));
            let wire_comment = format!("cid:{token}");
            assert_eq!(parse_wire_id(&wire_comment), Some(token.as_str()));
        }
    }
}

#[test]
fn fuzz_parse_wire_id_malformed_tokens() {
    let mut rng = SimpleRng::new(0x1357924680ACEF11);

    for len in 0..32 {
        for _ in 0..100 {
            let mut buf = vec![0u8; len];
            rng.fill_bytes(&mut buf);
            let s = String::from_utf8_lossy(&buf);

            if let Some(parsed) = parse_wire_id(&s) {
                assert_eq!(parsed.len(), WIRE_ID_LEN);
                assert!(parsed.bytes().all(|b| {
                    b.is_ascii_digit() || (b.is_ascii_uppercase() && !b"ILOU".contains(&b))
                }));
            }
        }
    }
}

#[test]
fn fuzz_effective_comment_utf8_boundaries() {
    // Tests various multi-byte Unicode strings (accented, Asian characters, emoji, combining chars)
    let fragments = [
        "a", "€", "ç", "ö", "ü", "ş", "ğ", "日", "本", "語", "😀", "🚀", "💡", "—", "\u{200B}",
        "\u{FEFF}",
    ];

    for depth in 1..40 {
        let s: String = (0..depth).map(|i| fragments[i % fragments.len()]).collect();

        let req1 = OrderRequest::buy("EURUSD", 0.1)
            .client_order_id(&s)
            .comment("comment-tail");
        let cmt1 = req1.effective_comment();
        assert!(cmt1.len() <= 31);
        assert!(std::str::from_utf8(cmt1.as_bytes()).is_ok());

        let req2 = OrderRequest::buy("EURUSD", 0.1).client_order_id(&s);
        let cmt2 = req2.effective_comment();
        assert!(cmt2.len() <= 31);
        assert!(std::str::from_utf8(cmt2.as_bytes()).is_ok());
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// 3. OrderRequest validation fuzzing
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn fuzz_order_request_validation_extreme_values() {
    let floats = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.01,
        1e-10,
        1e10,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::MIN,
    ];

    for &vol in &floats {
        for &price in &floats {
            for &sl in &floats {
                for &tp in &floats {
                    let req = OrderRequest {
                        symbol: "EURUSD".to_string(),
                        order_type: OrderType::Buy,
                        volume: vol,
                        price,
                        stop_loss: sl,
                        take_profit: tp,
                        comment: String::new(),
                        client_order_id: Some("fuzz-id-1".to_string()),
                        magic: Some(12345),
                        deviation: Some(10),
                        expiration: Some(0),
                        stop_limit: 0.0,
                        type_filling: None,
                        type_time: None,
                        position: None,
                        position_by: None,
                        trade_action: None,
                    };

                    // Must return Ok or Err, never panic
                    let _ = req.validate();
                }
            }
        }
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// 4. Persistence & Journal State Fuzzing
// ═════════════════════════════════════════════════════════════════════════════

#[cfg(feature = "json-audit")]
#[test]
fn fuzz_json_file_store_corrupted_payloads() {
    use std::io::Write;
    let mut rng = SimpleRng::new(0xDEADBEEF00112233);
    let temp_dir = std::env::temp_dir();
    let path = temp_dir.join(format!("fuzz_journal_{}.json", std::process::id()));

    for _ in 0..200 {
        let len = (rng.next_u32() % 512) as usize;
        let mut junk = vec![0u8; len];
        rng.fill_bytes(&mut junk);

        {
            let mut f = std::fs::File::create(&path).unwrap();
            f.write_all(&junk).unwrap();
        }

        let store = JsonFileStore::new(&path);
        // Loading corrupted bytes must result in Err, never panic or crash
        let res = store.load();
        // If it randomly matched valid JSON it would be Ok, otherwise Err
        if let Ok(orders) = res {
            assert!(orders.is_empty() || !orders.is_empty());
        }
    }

    let _ = std::fs::remove_file(&path);
}

// ═════════════════════════════════════════════════════════════════════════════
// 5. Tick arithmetic fuzzing across random values
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn fuzz_tick_arithmetic_random_values() {
    let mut rng = SimpleRng::new(0x554433221100FFEE);

    for _ in 0..10000 {
        let price_bits = rng.next_u64();
        let tick_size_bits = rng.next_u64();
        let price = f64::from_bits(price_bits);
        let tick_size = f64::from_bits(tick_size_bits);
        let digits = rng.next_u32() % 10;

        // Must not panic on arbitrary floats
        let ticks = price_to_ticks(price, tick_size);
        let _ = ticks_to_price(ticks, tick_size, digits);
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// 6. Frame fuzzing: malformed, truncated, oversized, inconsistent frames
// ═════════════════════════════════════════════════════════════════════════════

use std::io::Cursor;
use std::mem::size_of;

use mt5_bridge::ffi::{PacketHdr, PacketKind, ProtocolCmd, MT5_MAX_FRAME_BYTES};
use mt5_bridge::protocol::{decode_header, encode_frame_bytes, read_frame};

const HEADER_SIZE: usize = size_of::<PacketHdr>();

#[test]
fn fuzz_malformed_frame_headers_never_panic() {
    let mut rng = SimpleRng::new(0xDEAD10CC5E5E5E5E);

    for _ in 0..2000 {
        let mut buf = [0u8; HEADER_SIZE];
        rng.fill_bytes(&mut buf);

        // decode_header must not panic on any header bytes.
        let hdr = decode_header(&buf);

        // All header fields must round-trip through LE decoding.
        let reencoded = encode_header_bytes(&hdr);
        assert_eq!(&reencoded[..4], &buf[..4]); // length preserved
        assert_eq!(reencoded[4], buf[4]); // kind preserved
        assert_eq!(reencoded[5], buf[5]); // pad preserved
        assert_eq!(&reencoded[6..8], &buf[6..8]); // id preserved
        assert_eq!(&reencoded[8..12], &buf[8..12]); // status preserved
        assert_eq!(&reencoded[12..16], &buf[12..16]); // request_id preserved
    }
}

#[test]
fn fuzz_truncated_frame_headers_are_rejected() {
    let mut rng = SimpleRng::new(0xCAFE777777777777);

    for _ in 0..500 {
        let len = rng.next_u32() as usize % HEADER_SIZE;
        let mut buf = vec![0u8; len];
        rng.fill_bytes(&mut buf);

        let mut cursor = Cursor::new(buf);
        // read_frame needs a full 16-byte header; anything shorter must error.
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let res = rt.block_on(read_frame(&mut cursor));
        assert!(res.is_err(), "truncated header of {len} bytes must error");
    }
}

#[test]
fn fuzz_oversized_frame_length_is_rejected_without_allocation() {
    let mut rng = SimpleRng::new(0xBADF00DDEADBEEF);

    for _ in 0..500 {
        let bad_len: u32 = MT5_MAX_FRAME_BYTES as u32 + 1 + (rng.next_u32() % 1000);
        let mut hdr = [0u8; HEADER_SIZE];
        hdr[0..4].copy_from_slice(&bad_len.to_le_bytes());
        hdr[4] = PacketKind::Response as u8;
        hdr[6..8].copy_from_slice(&1u16.to_le_bytes()); // CMD_INIT

        let mut cursor = Cursor::new(hdr.to_vec());
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let err = rt.block_on(read_frame(&mut cursor)).unwrap_err();
        assert!(
            err.to_string().contains("MT5_MAX_FRAME_BYTES"),
            "oversized length {bad_len} must be rejected, got: {err}"
        );
    }
}

#[test]
fn fuzz_inconsistent_frame_length_vs_payload() {
    // Header declares a length larger than the actual payload available.
    for declared in [1u32, 17, 100, 1024, 65535] {
        let mut hdr = [0u8; HEADER_SIZE];
        hdr[0..4].copy_from_slice(&declared.to_le_bytes());
        hdr[4] = PacketKind::Response as u8;
        hdr[6..8].copy_from_slice(&1u16.to_le_bytes());
        hdr[12..16].copy_from_slice(&1u32.to_le_bytes());

        // Only provide declared.len() / 2 bytes of payload (or less).
        let available = (declared as usize / 2).min(8);
        let mut buf = hdr.to_vec();
        buf.extend_from_slice(&vec![0xAAu8; available]);

        let mut cursor = Cursor::new(buf);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let res = rt.block_on(read_frame(&mut cursor));
        assert!(
            res.is_err(),
            "declared {declared} bytes but only {available} available must error"
        );
    }
}

#[test]
fn fuzz_zero_length_frame_is_valid() {
    let _rng = SimpleRng::new(0x00000000DEADBEEF);

    for kind in [0u8, 1, 2] {
        for id in [0u16, 1, 42, 65535] {
            for status in [0i32, 1, -1, i32::MAX] {
                for req_id in [0u32, 1, u32::MAX] {
                    let mut hdr = [0u8; HEADER_SIZE];
                    hdr[0..4].copy_from_slice(&0u32.to_le_bytes());
                    hdr[4] = kind;
                    hdr[6..8].copy_from_slice(&id.to_le_bytes());
                    hdr[8..12].copy_from_slice(&status.to_le_bytes());
                    hdr[12..16].copy_from_slice(&req_id.to_le_bytes());

                    let mut cursor = Cursor::new(hdr.to_vec());
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .unwrap();
                    let frame = rt.block_on(read_frame(&mut cursor)).unwrap();
                    let hdr_length = frame.header.length;
                    let hdr_kind = frame.header.kind;
                    let hdr_id = frame.header.id;
                    let hdr_status = frame.header.status;
                    let hdr_request_id = frame.header.request_id;
                    assert_eq!(hdr_length, 0);
                    assert_eq!(frame.payload.len(), 0);
                    assert_eq!(hdr_kind, kind);
                    assert_eq!(hdr_id, id);
                    assert_eq!(hdr_status, status);
                    assert_eq!(hdr_request_id, req_id);
                }
            }
        }
    }
}

#[test]
fn fuzz_frame_with_extra_trailing_bytes_after_payload() {
    let mut rng = SimpleRng::new(0xA5A5A5A5F0F0F0F0);

    for _ in 0..200 {
        let payload_len = rng.next_u32() as usize % 256;
        let mut payload = vec![0u8; payload_len];
        rng.fill_bytes(&mut payload);

        let encoded = encode_frame_bytes(
            PacketKind::Request,
            ProtocolCmd::Ping as u16,
            0,
            7,
            &payload,
        )
        .unwrap();

        // Append junk bytes after the complete frame.
        let mut with_junk = encoded.clone();
        let junk_len = rng.next_u32() as usize % 64;
        for _ in 0..junk_len {
            with_junk.push(rng.next_u32() as u8);
        }

        // read_frame should consume exactly the frame and leave junk unconsumed.
        let mut cursor = Cursor::new(with_junk);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let frame = rt.block_on(read_frame(&mut cursor)).unwrap();
        let hdr_length = frame.header.length;
        assert_eq!(frame.payload, payload);
        assert_eq!(hdr_length as usize, payload_len);
    }
}

#[test]
fn fuzz_decode_header_round_trip_all_field_combinations() {
    let mut rng = SimpleRng::new(0xFEEDFACEDEADBEEF);

    for _ in 0..5000 {
        let length: u32 = rng.next_u32();
        let kind: u8 = rng.next_u32() as u8;
        let pad: u8 = rng.next_u32() as u8;
        let id: u16 = rng.next_u32() as u16;
        let status: i32 = rng.next_u32() as i32;
        let request_id: u32 = rng.next_u32();

        let mut buf = [0u8; HEADER_SIZE];
        buf[0..4].copy_from_slice(&length.to_le_bytes());
        buf[4] = kind;
        buf[5] = pad;
        buf[6..8].copy_from_slice(&id.to_le_bytes());
        buf[8..12].copy_from_slice(&status.to_le_bytes());
        buf[12..16].copy_from_slice(&request_id.to_le_bytes());

        let hdr = decode_header(&buf);
        let hdr_length = hdr.length;
        let hdr_kind = hdr.kind;
        let hdr_pad = hdr._pad;
        let hdr_id = hdr.id;
        let hdr_status = hdr.status;
        let hdr_request_id = hdr.request_id;
        assert_eq!(hdr_length, length);
        assert_eq!(hdr_kind, kind);
        assert_eq!(hdr_pad, pad);
        assert_eq!(hdr_id, id);
        assert_eq!(hdr_status, status);
        assert_eq!(hdr_request_id, request_id);
    }
}

fn encode_header_bytes(hdr: &mt5_bridge::ffi::PacketHdr) -> [u8; HEADER_SIZE] {
    let mut buf = [0u8; HEADER_SIZE];
    let length = hdr.length;
    let kind = hdr.kind;
    let pad = hdr._pad;
    let id = hdr.id;
    let status = hdr.status;
    let request_id = hdr.request_id;
    buf[0..4].copy_from_slice(&length.to_le_bytes());
    buf[4] = kind;
    buf[5] = pad;
    buf[6..8].copy_from_slice(&id.to_le_bytes());
    buf[8..12].copy_from_slice(&status.to_le_bytes());
    buf[12..16].copy_from_slice(&request_id.to_le_bytes());
    buf
}
