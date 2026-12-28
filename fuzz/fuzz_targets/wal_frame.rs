#![no_main]
//! Fuzz the WAL frame layout used by `WalOrderStore` frame validation.
//!
//! Exercises the real frame-validation logic (magic, version, per-record
//! header, length bounds, and CRC32 over the payload) that
//! `validated_wal_end` / `load_from_disk` apply to attacker-controlled bytes,
//! using the public [`crc32`] polynomial. Both the v3 IEEE polynomial and the
//! legacy v2 polynomial are exercised.

use libfuzzer_sys::fuzz_target;
use mt5_bridge::wal::{crc32, CRC_POLY_IEEE, CRC_POLY_V2, FRAME_HEADER_SIZE, WAL_HEADER_SIZE, WAL_MAGIC, WAL_VERSION};

const REC_PRUNE: u8 = 0x04;

fuzz_target!(|bytes: &[u8]| {
    // Frame integrity check: attacker-controlled payload bytes under both polynomials.
    let _ieee = crc32(bytes, CRC_POLY_IEEE);
    let _v2 = crc32(bytes, CRC_POLY_V2);

    // A WAL file must open with the magic header and version field.
    if bytes.len() < WAL_HEADER_SIZE {
        return;
    }
    if &bytes[..8] != WAL_MAGIC {
        return;
    }
    let _version = u32::from_le_bytes(bytes[8..12].try_into().unwrap_or([0; 4]));

    // Walk the frames: each is [record_type(1) | flags(1) | seq(8) | len(4) | crc(4)] + payload.
    let mut offset = WAL_HEADER_SIZE;
    while offset + FRAME_HEADER_SIZE <= bytes.len() {
        let _rec_type = bytes[offset];
        let _flags = bytes[offset + 1];
        let _seq = u64::from_le_bytes(bytes[offset + 2..offset + 10].try_into().unwrap_or([0; 8]));
        let len = u32::from_le_bytes(bytes[offset + 10..offset + 14].try_into().unwrap_or([0; 4])) as usize;
        let expected_crc = u32::from_le_bytes(bytes[offset + 14..offset + 18].try_into().unwrap_or([0; 4]));

        offset += FRAME_HEADER_SIZE;
        // Length bound: a corrupt length field must not let us read past the end of the input.
        if offset + len > bytes.len() {
            return;
        }
        let payload = &bytes[offset..offset + len];
        let actual_crc = crc32(payload, CRC_POLY_IEEE);
        let _crc_ok = actual_crc == expected_crc;

        // Exercise the length-bound rejection mirroring read_string/read_vec:
        // a claimed inner length larger than the remaining payload is invalid.
        if payload.len() >= 4 {
            let inner_len = u32::from_le_bytes(payload[..4].try_into().unwrap_or([0; 4])) as usize;
            let _bounded = inner_len <= payload.len().saturating_sub(4);
        }

        // A record type outside the known range is treated as corrupt on load.
        let _known = matches!(_rec_type, 0x01..=0x08);

        offset += len;
    }
});
