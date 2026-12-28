use crate::error::{Mt5Error, Result};
use crate::ffi::{PacketHdr, PacketKind, MT5_MAX_FRAME_BYTES};
use std::mem::size_of;
use std::ptr::read_unaligned;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const HEADER_SIZE: usize = size_of::<PacketHdr>();

/// A decoded wire-protocol v10 frame consisting of a 16-byte header and raw payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub header: PacketHdr,
    pub payload: Vec<u8>,
}

/// Encode a 16-byte `PacketHdr` and payload into a contiguous wire buffer.
pub fn encode_frame_bytes(
    kind: PacketKind,
    id: u16,
    status: i32,
    request_id: u32,
    payload: &[u8],
) -> Result<Vec<u8>> {
    if payload.len() > MT5_MAX_FRAME_BYTES {
        return Err(Mt5Error::Other(format!(
            "frame payload length {} exceeds MT5_MAX_FRAME_BYTES ({MT5_MAX_FRAME_BYTES})",
            payload.len()
        )));
    }
    let mut buf = Vec::with_capacity(HEADER_SIZE + payload.len());
    buf.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    buf.push(kind as u8);
    buf.push(0);
    buf.extend_from_slice(&id.to_le_bytes());
    buf.extend_from_slice(&status.to_le_bytes());
    buf.extend_from_slice(&request_id.to_le_bytes());
    buf.extend_from_slice(payload);
    Ok(buf)
}

/// Decode a 16-byte little-endian buffer into a `PacketHdr`.
pub fn decode_header(buf: &[u8; HEADER_SIZE]) -> PacketHdr {
    PacketHdr {
        length: u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]),
        kind: buf[4],
        _pad: buf[5],
        id: u16::from_le_bytes([buf[6], buf[7]]),
        status: i32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]),
        request_id: u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]),
    }
}

/// Write a complete protocol v10 frame to an async stream and flush it.
pub async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    kind: PacketKind,
    id: u16,
    status: i32,
    request_id: u32,
    payload: &[u8],
) -> Result<()> {
    let bytes = encode_frame_bytes(kind, id, status, request_id, payload)?;
    crate::latency_trace::record(
        crate::latency_trace::TracePoint::T1FrameEncoded,
        0,
        request_id,
    );
    writer
        .write_all(&bytes)
        .await
        .map_err(|e| Mt5Error::Other(format!("pipe write failed: {e}")))?;
    writer
        .flush()
        .await
        .map_err(|e| Mt5Error::Other(format!("pipe flush failed: {e}")))?;
    Ok(())
}

/// Read a complete protocol v10 frame from an async stream, enforcing `MT5_MAX_FRAME_BYTES`.
pub async fn read_frame<R: AsyncRead + Unpin>(reader: &mut R) -> Result<Frame> {
    let mut hdr_buf = [0u8; HEADER_SIZE];
    reader
        .read_exact(&mut hdr_buf)
        .await
        .map_err(|e| Mt5Error::Other(format!("pipe header read failed: {e}")))?;
    let header = decode_header(&hdr_buf);

    let len = header.length as usize;
    if len > MT5_MAX_FRAME_BYTES {
        return Err(Mt5Error::Other(format!(
            "incoming frame length {len} exceeds MT5_MAX_FRAME_BYTES ({MT5_MAX_FRAME_BYTES})"
        )));
    }

    let mut payload = vec![0u8; len];
    if len > 0 {
        reader
            .read_exact(&mut payload)
            .await
            .map_err(|e| Mt5Error::Other(format!("pipe payload read failed: {e}")))?;
    }

    Ok(Frame { header, payload })
}

/// Little-endian binary payload builder matching the EA and C++ `Packer` layout.
#[derive(Debug, Default, Clone)]
pub struct PayloadWriter {
    buf: Vec<u8>,
}

impl PayloadWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn push_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn push_bytes(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub fn push_i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn push_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn push_i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn push_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn push_f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    /// Append a length-prefixed string (`[u32 len][bytes]`, no NUL terminator).
    pub fn push_str(&mut self, s: &str) {
        let bytes = s.as_bytes();
        self.push_u32(bytes.len() as u32);
        self.buf.extend_from_slice(bytes);
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

/// Little-endian binary payload reader for responses and packed structs.
#[derive(Debug, Clone, Copy)]
pub struct PayloadReader<'a> {
    buf: &'a [u8],
    offset: usize,
}

impl<'a> PayloadReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, offset: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.offset)
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self
            .offset
            .checked_add(len)
            .ok_or_else(|| Mt5Error::Other("payload offset overflow".into()))?;
        if end > self.buf.len() {
            return Err(Mt5Error::Other(format!(
                "truncated payload: needed {len} bytes, only {} remaining",
                self.remaining()
            )));
        }
        let slice = &self.buf[self.offset..end];
        self.offset = end;
        Ok(slice)
    }

    pub fn read_u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn read_u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn read_i32(&mut self) -> Result<i32> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_i64(&mut self) -> Result<i64> {
        let b = self.take(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_u64(&mut self) -> Result<u64> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_f64(&mut self) -> Result<f64> {
        let b = self.take(8)?;
        Ok(f64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_bytes(&mut self, len: usize) -> Result<&'a [u8]> {
        self.take(len)
    }

    /// Read a length-prefixed UTF-8 string (`[u32 len][bytes]`).
    ///
    /// Trailing NUL bytes are stripped and invalid UTF-8 is decoded lossily.
    pub fn read_str(&mut self) -> Result<String> {
        let len = self.read_u32()? as usize;
        let bytes = self.read_bytes(len)?;
        Ok(String::from_utf8_lossy(bytes)
            .trim_end_matches('\0')
            .to_string())
    }

    /// Read a packed `#[repr(C, packed)]` wire struct using unaligned copy.
    ///
    /// # Safety
    /// Caller must ensure `T` is a plain-old-data packed wire struct where any bit
    /// pattern of `size_of::<T>()` bytes is valid.
    pub unsafe fn read_struct<T: Copy>(&mut self) -> Result<T> {
        let slice = self.take(size_of::<T>())?;
        Ok(read_unaligned(slice.as_ptr() as *const T))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;
    use crate::ffi::{Mt5Tick, ProtocolCmd};

    #[test]
    fn frame_round_trip_in_memory() {
        let mut pw = PayloadWriter::new();
        pw.push_i64(12345);
        pw.push_str("secret");
        pw.push_u32(8);
        let payload = pw.into_bytes();

        let encoded = encode_frame_bytes(
            PacketKind::Request,
            ProtocolCmd::Init as u16,
            0,
            42,
            &payload,
        )
        .unwrap();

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

        let mut pr = PayloadReader::new(&encoded[16..]);
        assert_eq!(pr.read_i64().unwrap(), 12345);
        let str_len = pr.read_u32().unwrap() as usize;
        assert_eq!(pr.read_bytes(str_len).unwrap(), b"secret");
        assert_eq!(pr.read_u32().unwrap(), 8);
        assert_eq!(pr.remaining(), 0);
    }

    #[test]
    fn payload_writer_and_reader_primitives() {
        let mut pw = PayloadWriter::new();
        pw.push_u8(7);
        pw.push_i32(-99);
        pw.push_u32(101);
        pw.push_i64(-5000);
        pw.push_u64(9000);
        pw.push_f64(1.23456);
        let bytes = pw.into_bytes();

        let mut pr = PayloadReader::new(&bytes);
        assert_eq!(pr.read_u8().unwrap(), 7);
        assert_eq!(pr.read_i32().unwrap(), -99);
        assert_eq!(pr.read_u32().unwrap(), 101);
        assert_eq!(pr.read_i64().unwrap(), -5000);
        assert_eq!(pr.read_u64().unwrap(), 9000);
        assert!((pr.read_f64().unwrap() - 1.23456).abs() < 1e-12);
    }

    #[test]
    fn payload_reader_reads_packed_struct() {
        let tick = Mt5Tick {
            time: 1_700_000_000,
            bid: 1.1,
            ask: 1.1002,
            last: 1.1001,
            volume: 50,
            flags: 3,
            volume_real: 0.0,
        };
        let raw = unsafe {
            std::slice::from_raw_parts((&tick as *const Mt5Tick).cast::<u8>(), size_of::<Mt5Tick>())
        };
        let mut pr = PayloadReader::new(raw);
        let decoded: Mt5Tick = unsafe { pr.read_struct().unwrap() };
        assert_eq!(decoded, tick);
    }

    #[tokio::test]
    async fn async_write_and_read_frame_over_duplex() {
        let (mut client_stream, mut server_stream) = tokio::io::duplex(4096);
        write_frame(
            &mut client_stream,
            PacketKind::Request,
            ProtocolCmd::Ping as u16,
            0,
            99,
            b"hello",
        )
        .await
        .unwrap();

        let frame = read_frame(&mut server_stream).await.unwrap();
        let kind = frame.header.kind;
        let id = frame.header.id;
        let req_id = frame.header.request_id;
        assert_eq!(kind, PacketKind::Request as u8);
        assert_eq!(id, ProtocolCmd::Ping as u16);
        assert_eq!(req_id, 99);
        assert_eq!(frame.payload, b"hello");
    }

    #[test]
    fn encode_frame_bytes_rejects_oversized_payload() {
        let oversized = vec![0u8; MT5_MAX_FRAME_BYTES + 1];
        let err = encode_frame_bytes(
            PacketKind::Request,
            ProtocolCmd::Ping as u16,
            0,
            1,
            &oversized,
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("MT5_MAX_FRAME_BYTES"),
            "unexpected error: {err}"
        );
    }

    #[tokio::test]
    async fn read_frame_rejects_oversized_header_without_allocating() {
        for bad_len in [(MT5_MAX_FRAME_BYTES as u32) + 1, u32::MAX] {
            let mut hdr = [0u8; HEADER_SIZE];
            hdr[0..4].copy_from_slice(&bad_len.to_le_bytes());
            hdr[4] = PacketKind::Response as u8;
            let mut cursor = std::io::Cursor::new(hdr.to_vec());
            let err = read_frame(&mut cursor).await.unwrap_err();
            assert!(
                err.to_string().contains("MT5_MAX_FRAME_BYTES"),
                "unexpected error for len {bad_len}: {err}"
            );
        }
    }

    #[tokio::test]
    async fn read_frame_rejects_partial_header_and_partial_payload() {
        let mut partial_hdr = std::io::Cursor::new(vec![1u8, 2, 3, 4, 5]);
        assert!(read_frame(&mut partial_hdr).await.is_err());

        let mut hdr_and_short_payload = Vec::new();
        hdr_and_short_payload.extend_from_slice(&16u32.to_le_bytes());
        hdr_and_short_payload.push(PacketKind::Response as u8);
        hdr_and_short_payload.extend_from_slice(&[0u8; 11]);
        hdr_and_short_payload.extend_from_slice(&[0xAA; 5]);
        let mut partial_payload = std::io::Cursor::new(hdr_and_short_payload);
        assert!(read_frame(&mut partial_payload).await.is_err());
    }

    #[test]
    fn payload_reader_rejects_underflow() {
        let mut pr = PayloadReader::new(&[1u8, 2]);
        assert!(pr.read_i32().is_err());
        assert!(pr.read_i64().is_err());
        assert!(pr.read_f64().is_err());
        assert!(pr.read_bytes(3).is_err());
        let res: Result<Mt5Tick> = unsafe { pr.read_struct() };
        assert!(res.is_err());
        assert_eq!(pr.read_u8().unwrap(), 1);
        assert_eq!(pr.read_u8().unwrap(), 2);
        assert!(pr.read_u8().is_err());
    }
}
