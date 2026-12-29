#!/usr/bin/env python3
"""Generate golden binary protocol fixtures.

These fixtures represent exact wire bytes for protocol v11 frames and
packed structs. They are checked into the repo as golden references that
both the Rust encoder and the MQL5 EA must match.
"""

import json
import struct
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "tests" / "fixtures" / "protocol"
OUT.mkdir(parents=True, exist_ok=True)

PROTOCOL_VERSION = 11
HEADER_SIZE = 16

# ---- PacketKind ----
PKT_REQUEST = 0
PKT_RESPONSE = 1
PKT_EVENT = 2

# ---- ProtocolCmd ----
CMD_INIT = 1
CMD_SHUTDOWN = 2
CMD_PING = 21
CMD_ORDER_SEND = 5

# ---- Capability bits ----
CAP_ORDER_CHECK = 1 << 0
CAP_ORDER_CALC = 1 << 1
CAP_BATCH = 1 << 2
CAP_BOOK_GET = 1 << 3
CAP_KILL_SWITCH = 1 << 4
CAP_CLOSE_BY = 1 << 5
CAP_TRADE_FIELDS_V2 = 1 << 6
CAP_EXTENDED_IDEMPOTENCY = 1 << 7
SUPPORTED_CAPABILITIES = (
    CAP_ORDER_CHECK
    | CAP_ORDER_CALC
    | CAP_BATCH
    | CAP_BOOK_GET
    | CAP_KILL_SWITCH
    | CAP_CLOSE_BY
    | CAP_TRADE_FIELDS_V2
    | CAP_EXTENDED_IDEMPOTENCY
)


def header(length: int, kind: int, cmd_id: int, status: int, request_id: int) -> bytes:
    return struct.pack("<IBBHII", length, kind, 0, cmd_id, status, request_id)


def frame(kind: int, cmd_id: int, status: int, request_id: int, payload: bytes) -> bytes:
    return header(len(payload), kind, cmd_id, status, request_id) + payload


def wire_str(s: str) -> bytes:
    b = s.encode("utf-8")
    return struct.pack("<I", len(b)) + b


def fixed32(s: str) -> bytes:
    b = s.encode("utf-8")
    buf = bytearray(32)
    n = min(len(b), 31)
    buf[:n] = b[:n]
    return bytes(buf)


# ═════════════════════════════════════════════════════════════════════════════
# 1. Handshake: CMD_INIT request (client → EA)
# Payload: [i64 login][str secret][str server][u32 proto_ver]
# ═════════════════════════════════════════════════════════════════════════════
init_login = 12345
init_secret = "my-secret"
init_server = "Demo-Server"
init_request_id = 42

init_payload = (
    struct.pack("<q", init_login)
    + wire_str(init_secret)
    + wire_str(init_server)
    + struct.pack("<I", PROTOCOL_VERSION)
)
init_request_frame = frame(PKT_REQUEST, CMD_INIT, 0, init_request_id, init_payload)
(OUT / "v11_handshake_init_request.bin").write_bytes(init_request_frame)

# ═════════════════════════════════════════════════════════════════════════════
# 2. Handshake: CMD_INIT response (EA → client)
# Payload: [u32 capabilities][u32 protocol_version]
# ═════════════════════════════════════════════════════════════════════════════
init_response_payload = struct.pack("<II", SUPPORTED_CAPABILITIES, PROTOCOL_VERSION)
init_response_frame = frame(
    PKT_RESPONSE, CMD_INIT, 1, init_request_id, init_response_payload
)
(OUT / "v11_handshake_init_response.bin").write_bytes(init_response_frame)

# ═════════════════════════════════════════════════════════════════════════════
# 3. CMD_PING request (client → EA) — empty payload
# ═════════════════════════════════════════════════════════════════════════════
ping_request_id = 99
ping_request_frame = frame(PKT_REQUEST, CMD_PING, 0, ping_request_id, b"")
(OUT / "v11_ping_request.bin").write_bytes(ping_request_frame)

# ═════════════════════════════════════════════════════════════════════════════
# 4. CMD_PING response (EA → client)
# Payload: [i64 server_time][u64 monotonic_us][u32 proto]
# ═════════════════════════════════════════════════════════════════════════════
ping_response_payload = (
    struct.pack("<q", 1_700_000_000)
    + struct.pack("<Q", 42_000)
    + struct.pack("<I", PROTOCOL_VERSION)
)
ping_response_frame = frame(
    PKT_RESPONSE, CMD_PING, 1, ping_request_id, ping_response_payload
)
(OUT / "v11_ping_response.bin").write_bytes(ping_response_frame)

# ═════════════════════════════════════════════════════════════════════════════
# 5. CMD_ORDER_SEND request with all optional trailing fields
# Payload: [str symbol][i32 type][f64 volume][f64 price][f64 sl][f64 tp]
#          [str comment][u32 deviation][i64 expiration][u64 magic]
#          [u8 type_filling][f64 stop_limit][u8 type_time][u64 position]
#          [u64 position_by][u8 trade_action]
# ═════════════════════════════════════════════════════════════════════════════
os_request_id = 101
os_payload = (
    wire_str("EURUSD")
    + struct.pack("<i", 0)  # Buy
    + struct.pack("<d", 0.1)
    + struct.pack("<d", 1.0850)
    + struct.pack("<d", 1.0800)
    + struct.pack("<d", 1.0900)
    + wire_str("cid:ABC123DEF4567:scalp")
    + struct.pack("<I", 10)
    + struct.pack("<q", 0)
    + struct.pack("<Q", 20240101)
    + struct.pack("<B", 2)  # IOC
    + struct.pack("<d", 1.0790)
    + struct.pack("<B", 4)  # SPECIFIED_DAY
    + struct.pack("<Q", 555)
    + struct.pack("<Q", 666)
    + struct.pack("<B", 0)  # DEAL
)
os_request_frame = frame(PKT_REQUEST, CMD_ORDER_SEND, 0, os_request_id, os_payload)
(OUT / "v11_order_send_full_request.bin").write_bytes(os_request_frame)

# ═════════════════════════════════════════════════════════════════════════════
# 6. Packed struct fixtures (raw in-memory layout, little-endian)
# ═════════════════════════════════════════════════════════════════════════════

# PacketHdr (16 bytes)
pkt_hdr = header(100, PKT_RESPONSE, CMD_PING, 1, 777)
(OUT / "packed_PacketHdr.bin").write_bytes(pkt_hdr)

# Mt5TradeResult (104 bytes)
mt5_trade_result = (
    struct.pack("<I", 10009)   # retcode
    + struct.pack("<Q", 50001)  # deal
    + struct.pack("<Q", 50002)  # order
    + struct.pack("<Q", 50003)  # position
    + struct.pack("<d", 0.1)    # volume
    + struct.pack("<d", 1.0850) # price
    + struct.pack("<d", 1.0848) # bid
    + struct.pack("<d", 1.0852) # ask
    + fixed32("cid:ABC123DEF4567")  # comment [32]
    + struct.pack("<Q", 42)     # request_id
    + struct.pack("<I", 0)      # retcode_external
)
assert len(mt5_trade_result) == 104, f"Mt5TradeResult size {len(mt5_trade_result)} != 104"
(OUT / "packed_Mt5TradeResult.bin").write_bytes(mt5_trade_result)

# Mt5Order (244 bytes)
mt5_order = (
    struct.pack("<Q", 1)   # ticket
    + struct.pack("<q", 2)  # time_setup
    + struct.pack("<q", 3)  # time_setup_msc
    + struct.pack("<q", 4)  # time_done
    + struct.pack("<q", 5)  # time_done_msc
    + struct.pack("<q", 6)  # time_expiration
    + struct.pack("<i", 7)  # order_type
    + struct.pack("<i", 8)  # type_time
    + struct.pack("<i", 9)  # type_filling
    + struct.pack("<i", 10) # state
    + struct.pack("<Q", 11) # magic
    + struct.pack("<Q", 12) # position_id
    + struct.pack("<Q", 13) # position_by_id
    + struct.pack("<i", 14) # reason
    + struct.pack("<d", 15.0)   # volume_initial
    + struct.pack("<d", 16.0)   # volume_current
    + struct.pack("<d", 17.0)   # price_open
    + struct.pack("<d", 18.0)   # sl
    + struct.pack("<d", 19.0)   # tp
    + struct.pack("<d", 20.0)   # price_current
    + struct.pack("<d", 21.0)   # price_stoplimit
    + fixed32("SYM")            # symbol [32]
    + fixed32("CMT")            # comment [32]
    + fixed32("EXT")            # external_id [32]
)
assert len(mt5_order) == 244, f"Mt5Order size {len(mt5_order)} != 244"
(OUT / "packed_Mt5Order.bin").write_bytes(mt5_order)

# Mt5Deal (204 bytes)
mt5_deal = (
    struct.pack("<Q", 1)   # ticket
    + struct.pack("<Q", 2)  # order
    + struct.pack("<Q", 3)  # position_id
    + struct.pack("<q", 4)  # time
    + struct.pack("<q", 4000)  # time_msc
    + struct.pack("<i", 5)   # deal_type
    + struct.pack("<i", 6)   # entry
    + struct.pack("<Q", 7)   # magic
    + struct.pack("<d", 8.0)    # volume
    + struct.pack("<d", 9.0)    # price
    + struct.pack("<d", 10.0)   # commission
    + struct.pack("<d", 11.0)   # swap
    + struct.pack("<d", 12.0)   # profit
    + struct.pack("<d", 13.0)   # fee
    + struct.pack("<i", 14)     # reason
    + fixed32("SYM")            # symbol [32]
    + fixed32("CMT")            # comment [32]
    + fixed32("EXT")            # external_id [32]
)
assert len(mt5_deal) == 204, f"Mt5Deal size {len(mt5_deal)} != 204"
(OUT / "packed_Mt5Deal.bin").write_bytes(mt5_deal)

# Mt5Position (184 bytes)
mt5_position = (
    struct.pack("<Q", 1)    # ticket
    + struct.pack("<q", 2)  # time
    + struct.pack("<i", 0)  # position_type (Buy)
    + struct.pack("<Q", 11) # magic
    + struct.pack("<d", 0.1)    # volume
    + struct.pack("<d", 1.0850) # price_open
    + struct.pack("<d", 1.0800) # sl
    + struct.pack("<d", 1.0900) # tp
    + struct.pack("<d", 1.0852) # price_current
    + struct.pack("<d", 50.0)   # profit
    + struct.pack("<d", -0.5)   # swap
    + fixed32("EURUSD")         # symbol [32]
    + fixed32("comment")        # comment [32]
    + struct.pack("<Q", 100)    # identifier
    + struct.pack("<i", 0)      # reason
    + struct.pack("<q", 2000)   # time_msc
    + struct.pack("<q", 3000)   # time_update
    + struct.pack("<q", 4000)   # time_update_msc
)
assert len(mt5_position) == 184, f"Mt5Position size {len(mt5_position)} != 184"
(OUT / "packed_Mt5Position.bin").write_bytes(mt5_position)

# Mt5Tick (52 bytes)
mt5_tick = (
    struct.pack("<q", 1_700_000_000)  # time
    + struct.pack("<d", 1.1)   # bid
    + struct.pack("<d", 1.1002) # ask
    + struct.pack("<d", 1.1001) # last
    + struct.pack("<Q", 50)    # volume
    + struct.pack("<I", 3)     # flags
    + struct.pack("<d", 0.0)   # volume_real
)
assert len(mt5_tick) == 52, f"Mt5Tick size {len(mt5_tick)} != 52"
(OUT / "packed_Mt5Tick.bin").write_bytes(mt5_tick)

# Mt5Rate (60 bytes)
mt5_rate = (
    struct.pack("<q", 1_700_000_000)  # time
    + struct.pack("<d", 1.0850)   # open
    + struct.pack("<d", 1.0860)   # high
    + struct.pack("<d", 1.0840)   # low
    + struct.pack("<d", 1.0855)   # close
    + struct.pack("<q", 100)      # volume
    + struct.pack("<i", 12)       # spread
    + struct.pack("<q", 500)      # real_volume
)
assert len(mt5_rate) == 60, f"Mt5Rate size {len(mt5_rate)} != 60"
(OUT / "packed_Mt5Rate.bin").write_bytes(mt5_rate)

# Mt5OrderCheckResult (84 bytes)
mt5_order_check_result = (
    struct.pack("<I", 10009)   # retcode
    + struct.pack("<d", 10000.0)   # balance
    + struct.pack("<d", 10000.0)   # equity
    + struct.pack("<d", 0.0)       # profit
    + struct.pack("<d", 500.0)     # margin
    + struct.pack("<d", 9500.0)    # margin_free
    + struct.pack("<d", 2000.0)    # margin_level
    + fixed32("OK")              # comment [32]
)
assert len(mt5_order_check_result) == 84, f"Mt5OrderCheckResult size {len(mt5_order_check_result)} != 84"
(OUT / "packed_Mt5OrderCheckResult.bin").write_bytes(mt5_order_check_result)

# Mt5BookLevel (28 bytes)
mt5_book_level = (
    struct.pack("<i", 1)   # book_type (buy/bid)
    + struct.pack("<d", 1.0848)  # price
    + struct.pack("<d", 10.0)    # volume
    + struct.pack("<d", 10.0)    # volume_real
)
assert len(mt5_book_level) == 28, f"Mt5BookLevel size {len(mt5_book_level)} != 28"
(OUT / "packed_Mt5BookLevel.bin").write_bytes(mt5_book_level)

# Mt5Stats (64 bytes)
mt5_stats = (
    struct.pack("<Q", 100)   # uptime_secs
    + struct.pack("<Q", 500) # requests_total
    + struct.pack("<Q", 0)   # tick_drops
    + struct.pack("<Q", 0)   # trade_drops
    + struct.pack("<Q", 0)   # book_drops
    + struct.pack("<Q", 0)   # bar_drops
    + struct.pack("<I", 0)   # tick_queue_depth
    + struct.pack("<I", 0)   # trade_queue_depth
    + struct.pack("<i", 0)   # last_error
    + struct.pack("<I", PROTOCOL_VERSION)  # protocol
)
assert len(mt5_stats) == 64, f"Mt5Stats size {len(mt5_stats)} != 64"
(OUT / "packed_Mt5Stats.bin").write_bytes(mt5_stats)

# ═════════════════════════════════════════════════════════════════════════════
# Manifest: describes each fixture for Rust and MQL5 consumers
# ═════════════════════════════════════════════════════════════════════════════
manifest = {
    "protocol_version": PROTOCOL_VERSION,
    "header_size": HEADER_SIZE,
    "endianness": "little",
    "fixtures": [
        {
            "file": "v11_handshake_init_request.bin",
            "description": "CMD_INIT handshake request frame",
            "kind": "request",
            "cmd": CMD_INIT,
            "cmd_name": "CMD_INIT",
            "request_id": init_request_id,
            "payload_fields": [
                {"name": "login", "type": "i64", "value": init_login},
                {"name": "secret", "type": "str", "value": init_secret},
                {"name": "server", "type": "str", "value": init_server},
                {"name": "proto_ver", "type": "u32", "value": PROTOCOL_VERSION},
            ],
            "total_size": len(init_request_frame),
        },
        {
            "file": "v11_handshake_init_response.bin",
            "description": "CMD_INIT handshake response frame with capability bitmask and protocol version",
            "kind": "response",
            "cmd": CMD_INIT,
            "cmd_name": "CMD_INIT",
            "status": 1,
            "request_id": init_request_id,
            "payload_fields": [
                {"name": "capabilities", "type": "u32", "value": SUPPORTED_CAPABILITIES},
                {"name": "proto_ver", "type": "u32", "value": PROTOCOL_VERSION},
            ],
            "total_size": len(init_response_frame),
        },
        {
            "file": "v11_ping_request.bin",
            "description": "CMD_PING request frame (empty payload)",
            "kind": "request",
            "cmd": CMD_PING,
            "cmd_name": "CMD_PING",
            "request_id": ping_request_id,
            "payload_fields": [],
            "total_size": len(ping_request_frame),
        },
        {
            "file": "v11_ping_response.bin",
            "description": "CMD_PING response frame",
            "kind": "response",
            "cmd": CMD_PING,
            "cmd_name": "CMD_PING",
            "status": 1,
            "request_id": ping_request_id,
            "payload_fields": [
                {"name": "server_time", "type": "i64", "value": 1_700_000_000},
                {"name": "monotonic_us", "type": "u64", "value": 42_000},
                {"name": "proto", "type": "u32", "value": PROTOCOL_VERSION},
            ],
            "total_size": len(ping_response_frame),
        },
        {
            "file": "v11_order_send_full_request.bin",
            "description": "CMD_ORDER_SEND request with all optional trailing fields",
            "kind": "request",
            "cmd": CMD_ORDER_SEND,
            "cmd_name": "CMD_ORDER_SEND",
            "request_id": os_request_id,
            "payload_fields": [
                {"name": "symbol", "type": "str", "value": "EURUSD"},
                {"name": "order_type", "type": "i32", "value": 0},
                {"name": "volume", "type": "f64", "value": 0.1},
                {"name": "price", "type": "f64", "value": 1.0850},
                {"name": "stop_loss", "type": "f64", "value": 1.0800},
                {"name": "take_profit", "type": "f64", "value": 1.0900},
                {"name": "comment", "type": "str", "value": "cid:ABC123DEF4567:scalp"},
                {"name": "deviation", "type": "u32", "value": 10},
                {"name": "expiration", "type": "i64", "value": 0},
                {"name": "magic", "type": "u64", "value": 20240101},
                {"name": "type_filling", "type": "u8", "value": 2},
                {"name": "stop_limit", "type": "f64", "value": 1.0790},
                {"name": "type_time", "type": "u8", "value": 4},
                {"name": "position", "type": "u64", "value": 555},
                {"name": "position_by", "type": "u64", "value": 666},
                {"name": "trade_action", "type": "u8", "value": 0},
            ],
            "total_size": len(os_request_frame),
        },
        {
            "file": "packed_PacketHdr.bin",
            "description": "Packed PacketHdr (16 bytes)",
            "kind": "struct",
            "struct_name": "PacketHdr",
            "size": 16,
            "fields": [
                {"name": "length", "type": "u32", "offset": 0, "value": 100},
                {"name": "kind", "type": "u8", "offset": 4, "value": PKT_RESPONSE},
                {"name": "_pad", "type": "u8", "offset": 5, "value": 0},
                {"name": "id", "type": "u16", "offset": 6, "value": CMD_PING},
                {"name": "status", "type": "i32", "offset": 8, "value": 1},
                {"name": "request_id", "type": "u32", "offset": 12, "value": 777},
            ],
        },
        {
            "file": "packed_Mt5TradeResult.bin",
            "description": "Packed Mt5TradeResult (104 bytes)",
            "kind": "struct",
            "struct_name": "Mt5TradeResult",
            "size": 104,
        },
        {
            "file": "packed_Mt5Order.bin",
            "description": "Packed Mt5Order (244 bytes)",
            "kind": "struct",
            "struct_name": "Mt5Order",
            "size": 244,
        },
        {
            "file": "packed_Mt5Deal.bin",
            "description": "Packed Mt5Deal (204 bytes)",
            "kind": "struct",
            "struct_name": "Mt5Deal",
            "size": 204,
        },
        {
            "file": "packed_Mt5Position.bin",
            "description": "Packed Mt5Position (184 bytes)",
            "kind": "struct",
            "struct_name": "Mt5Position",
            "size": 184,
        },
        {
            "file": "packed_Mt5Tick.bin",
            "description": "Packed Mt5Tick (52 bytes)",
            "kind": "struct",
            "struct_name": "Mt5Tick",
            "size": 52,
        },
        {
            "file": "packed_Mt5Rate.bin",
            "description": "Packed Mt5Rate (60 bytes)",
            "kind": "struct",
            "struct_name": "Mt5Rate",
            "size": 60,
        },
        {
            "file": "packed_Mt5OrderCheckResult.bin",
            "description": "Packed Mt5OrderCheckResult (84 bytes)",
            "kind": "struct",
            "struct_name": "Mt5OrderCheckResult",
            "size": 84,
        },
        {
            "file": "packed_Mt5BookLevel.bin",
            "description": "Packed Mt5BookLevel (28 bytes)",
            "kind": "struct",
            "struct_name": "Mt5BookLevel",
            "size": 28,
        },
        {
            "file": "packed_Mt5Stats.bin",
            "description": "Packed Mt5Stats (64 bytes)",
            "kind": "struct",
            "struct_name": "Mt5Stats",
            "size": 64,
        },
    ],
}

(OUT / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")

print(f"Generated {len(manifest['fixtures'])} fixtures in {OUT}")
for f in manifest["fixtures"]:
    print(f"  {f['file']} ({f.get('total_size', f.get('size', '?'))} bytes)")
