//! WAL order store implementation: [`WalConfig`], [`WalOrderStore`],
//! snapshot/compaction, load-from-disk, and the [`OrderStore`] trait impl.

use crate::error::{Mt5Error, Result};
use crate::journal::OrderStore;
use crate::position_book::{PositionRef, PositionState};
use crate::sync::LockExt;
use crate::types::{OperationRecord, TrackedOrder, TradeRule};
use crate::wal::format::{
    crc32, crc_poly_for_version, decode_operation, decode_position_record, decode_string_vec,
    decode_tracked_order, decode_tracked_orders, decode_trade_rule, encode_operation,
    encode_position_record, encode_string_vec, encode_tracked_order, encode_trade_rule, io_err,
    le_u32, le_u64, read_i64, read_string_from_slice, read_u32, read_u64, read_u8,
    read_vec_from_slice, write_string, write_u32, write_u8, FRAME_HEADER_SIZE, REC_INTENT,
    REC_OPERATION, REC_POSITION, REC_PRUNE, REC_SNAPSHOT, REC_TRADE_RULE, REC_TRADE_RULE_DELETE,
    REC_UPDATE, WAL_HEADER_SIZE, WAL_MAGIC, WAL_VERSION,
};
use crate::wal::format::{LoadResult, WalConfig};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const FLAG_SYNC: u8 = 0x01;
const SNAPSHOT_VERSION: u32 = 3;

#[cfg(test)]
const CRASH_EXIT_CODE: i32 = 86;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompactionCrashPoint {
    BeforeSnapshotWrite,
    AfterSnapshotTempSynced,
    AfterSnapshotRename,
    BeforeWalTruncate,
    AfterWalTruncate,
}

#[cfg(test)]
mod crash_injection {
    use super::{CompactionCrashPoint, CRASH_EXIT_CODE};
    use std::sync::atomic::{AtomicU8, Ordering};

    static POINT: AtomicU8 = AtomicU8::new(0);

    fn code(point: CompactionCrashPoint) -> u8 {
        match point {
            CompactionCrashPoint::BeforeSnapshotWrite => 1,
            CompactionCrashPoint::AfterSnapshotTempSynced => 2,
            CompactionCrashPoint::AfterSnapshotRename => 3,
            CompactionCrashPoint::BeforeWalTruncate => 4,
            CompactionCrashPoint::AfterWalTruncate => 5,
        }
    }

    pub(super) fn arm(point: CompactionCrashPoint) {
        POINT.store(code(point), Ordering::SeqCst);
    }

    pub(super) fn hit(point: CompactionCrashPoint) {
        if POINT.load(Ordering::SeqCst) == code(point) {
            std::process::exit(CRASH_EXIT_CODE);
        }
    }
}

#[cfg(test)]
fn crash_point(point: CompactionCrashPoint) {
    crash_injection::hit(point);
}

#[cfg(not(test))]
fn crash_point(_point: CompactionCrashPoint) {}

struct SnapshotEnvelope {
    format: String,
    version: u32,
    generation: u64,
    saved_at: i64,
    orders: Vec<TrackedOrder>,
    positions: HashMap<u64, (PositionRef, PositionState)>,
    operations: Vec<OperationRecord>,
    trade_rules: Vec<TradeRule>,
    wal_seq: u64,
}

impl SnapshotEnvelope {
    fn to_bytes(&self) -> std::io::Result<Vec<u8>> {
        let mut buf = Vec::new();
        write_string(&mut buf, &self.format)?;
        buf.write_all(&self.version.to_le_bytes())?;
        buf.write_all(&self.generation.to_le_bytes())?;
        buf.write_all(&self.saved_at.to_le_bytes())?;
        write_u32(&mut buf, self.orders.len() as u32)?;
        for o in &self.orders {
            o.to_bytes(&mut buf)?;
        }
        write_u32(&mut buf, self.positions.len() as u32)?;
        for (pos_ref, state) in self.positions.values() {
            pos_ref.to_bytes(&mut buf)?;
            write_u8(&mut buf, state.to_byte())?;
        }
        write_u32(&mut buf, self.operations.len() as u32)?;
        for op in &self.operations {
            op.to_bytes(&mut buf)?;
        }
        write_u32(&mut buf, self.trade_rules.len() as u32)?;
        for rule in &self.trade_rules {
            rule.to_bytes(&mut buf)?;
        }
        buf.write_all(&self.wal_seq.to_le_bytes())?;
        Ok(buf)
    }

    fn from_bytes(bytes: &[u8]) -> std::io::Result<Self> {
        let mut rd = bytes;
        let format = read_string_from_slice(&mut rd)?;
        let version = read_u32(&mut rd)?;
        // Validate the envelope format and version before trusting any
        // subsequent length-prefixed allocations.
        if format != "mt5-bridge/snapshot" {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("invalid snapshot format: {format:?}"),
            ));
        }
        if version > SNAPSHOT_VERSION {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("unsupported snapshot version {version}"),
            ));
        }
        let generation = read_u64(&mut rd)?;
        let saved_at = read_i64(&mut rd)?;
        let orders = if version >= 2 {
            read_vec_from_slice(&mut rd, |r| TrackedOrder::from_bytes(r))?
        } else {
            read_vec_from_slice(&mut rd, |r| TrackedOrder::from_bytes_legacy(r))?
        };
        let mut positions: HashMap<u64, (PositionRef, PositionState)> = HashMap::new();
        let pos_count = read_u32(&mut rd)? as usize;
        if pos_count > rd.len() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "position count {pos_count} exceeds remaining {} bytes",
                    rd.len()
                ),
            ));
        }
        for _ in 0..pos_count {
            let pos_ref = PositionRef::from_bytes(&mut rd)?;
            let state = PositionState::from_byte(read_u8(&mut rd)?)?;
            positions.insert(pos_ref.position_id, (pos_ref, state));
        }
        let operations = if version >= 2 {
            let op_count = read_u32(&mut rd)? as usize;
            if op_count > rd.len() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!(
                        "operation count {op_count} exceeds remaining {} bytes",
                        rd.len()
                    ),
                ));
            }
            let mut operations = Vec::with_capacity(op_count);
            for _ in 0..op_count {
                operations.push(OperationRecord::from_bytes(&mut rd)?);
            }
            operations
        } else {
            Vec::new()
        };
        let trade_rules = if version >= 3 {
            let rule_count = read_u32(&mut rd)? as usize;
            if rule_count > rd.len() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!(
                        "trade rule count {rule_count} exceeds remaining {} bytes",
                        rd.len()
                    ),
                ));
            }
            let mut rules = Vec::with_capacity(rule_count);
            for _ in 0..rule_count {
                rules.push(TradeRule::from_bytes(&mut rd)?);
            }
            rules
        } else {
            Vec::new()
        };
        let wal_seq = if version >= 3 { read_u64(&mut rd)? } else { 0 };
        Ok(Self {
            format,
            version,
            generation,
            saved_at,
            orders,
            positions,
            operations,
            trade_rules,
            wal_seq,
        })
    }

    fn read_wal_seq(snap_path: &Path) -> Result<u64> {
        if !snap_path.exists() {
            return Ok(0);
        }
        let bytes = fs::read(snap_path).map_err(|e| io_err("read snapshot", snap_path, e))?;
        let envelope = Self::from_bytes(&bytes).map_err(|e| {
            Mt5Error::PersistenceError(format!(
                "Snapshot '{}' is corrupt: {e}. Refusing to start with corrupt state.",
                snap_path.display()
            ))
        })?;
        Ok(envelope.wal_seq)
    }
}

struct WalInner {
    file: File,
    path: PathBuf,
    snap_path: PathBuf,
    seq: u64,
    entries_count: usize,
    config: WalConfig,
    crc_poly: u32,
}

/// Append-only write-ahead log (WAL) order store implementing [`OrderStore`].
#[derive(Clone)]
pub struct WalOrderStore {
    inner: Arc<Mutex<WalInner>>,
    path: PathBuf,
}

/// Report returned by [`WalOrderStore::verify`] describing the integrity of a WAL file.
#[derive(Debug, Clone)]
pub struct WalVerifyReport {
    /// Whether the WAL's valid end matches the file length (no torn/corrupt tail).
    pub valid: bool,
    /// Offset of the last valid frame end (equals header end for an empty WAL).
    pub valid_end: u64,
    /// Total file length in bytes.
    pub file_len: u64,
    /// Bytes after `valid_end` that would be discarded on open (torn tail).
    pub discarded_bytes: u64,
    /// Number of frames currently journaled in memory.
    pub entries_count: usize,
}

impl WalOrderStore {
    fn validated_wal_end(path: &Path, file_len: u64) -> Result<u64> {
        let mut file = File::open(path).map_err(|e| io_err("open wal", path, e))?;
        let mut offset = WAL_HEADER_SIZE as u64;

        let mut header = [0u8; WAL_HEADER_SIZE];
        file.seek(SeekFrom::Start(0))
            .map_err(|e| io_err("seek header", path, e))?;
        file.read_exact(&mut header)
            .map_err(|e| io_err("read header", path, e))?;
        if &header[..8] != WAL_MAGIC {
            return Err(Mt5Error::PersistenceError(format!(
                "'{}' has invalid WAL magic header",
                path.display()
            )));
        }
        let version = le_u32(&header[8..]).ok_or_else(|| {
            Mt5Error::PersistenceError(format!(
                "'{}' has a truncated WAL version field",
                path.display()
            ))
        })?;
        if version > WAL_VERSION {
            return Err(Mt5Error::PersistenceError(format!(
                "'{}' has unsupported WAL version {version}",
                path.display()
            )));
        }
        let crc_poly = crc_poly_for_version(version);

        while offset < file_len {
            if offset + FRAME_HEADER_SIZE as u64 > file_len {
                tracing::warn!(
                    wal = %path.display(),
                    offset,
                    "WAL ends with an incomplete frame header"
                );
                break;
            }

            file.seek(SeekFrom::Start(offset))
                .map_err(|e| io_err("seek frame", path, e))?;
            let mut frame_hdr = [0u8; FRAME_HEADER_SIZE];
            file.read_exact(&mut frame_hdr)
                .map_err(|e| io_err("read frame header", path, e))?;

            let (Some(len), Some(expected_crc)) =
                (le_u32(&frame_hdr[10..]), le_u32(&frame_hdr[14..]))
            else {
                tracing::warn!(
                    wal = %path.display(),
                    offset,
                    "WAL frame header ends before its length and CRC"
                );
                break;
            };
            let len = len as u64;
            let payload_start = offset + FRAME_HEADER_SIZE as u64;
            let frame_end = payload_start + len;
            if frame_end > file_len {
                tracing::warn!(
                    wal = %path.display(),
                    offset,
                    "WAL ends with a truncated frame payload"
                );
                break;
            }

            let mut payload = vec![0u8; len as usize];
            file.read_exact(&mut payload)
                .map_err(|e| io_err("read payload", path, e))?;
            let actual_crc = crc32(&payload, crc_poly);
            if actual_crc != expected_crc {
                if frame_end == file_len {
                    tracing::warn!(
                        wal = %path.display(),
                        offset,
                        "WAL ends with a frame whose CRC does not match"
                    );
                    break;
                }
                return Err(Mt5Error::PersistenceError(format!(
                    "WAL '{}' has a corrupt frame at offset {offset} followed by more data",
                    path.display()
                )));
            }

            offset = frame_end;
        }

        Ok(offset)
    }

    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        Self::open_with_config(path, WalConfig::default())
    }

    pub fn open_with_config(path: impl Into<PathBuf>, config: WalConfig) -> Result<Self> {
        let path = path.into();
        let snap_path = path.with_extension("snap");

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                fs::create_dir_all(parent).map_err(|e| io_err("create dir", parent, e))?;
            }
        }

        #[cfg(feature = "json-journal")]
        {
            let json_path = path.with_extension("json");
            if config.migrate_legacy_json && !path.exists() && json_path.exists() {
                tracing::info!(
                    legacy_json = %json_path.display(),
                    wal_path = %path.display(),
                    "Found legacy orders.json; initiating migration to WAL journal"
                );
                crate::wal::migration::migrate_json_to_wal(&json_path, &path)?;
            }
        }

        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| io_err("open wal", &path, e))?;

        let file_len = file
            .metadata()
            .map_err(|e| io_err("metadata", &path, e))?
            .len();
        let mut seq = 0u64;

        let crc_poly = if file_len == 0 {
            crc_poly_for_version(WAL_VERSION)
        } else {
            if file_len < WAL_HEADER_SIZE as u64 {
                return Err(Mt5Error::PersistenceError(format!(
                    "'{}' is truncated or corrupt (size < 16 bytes)",
                    path.display()
                )));
            }
            let mut header = [0u8; WAL_HEADER_SIZE];
            file.seek(SeekFrom::Start(0))
                .map_err(|e| io_err("seek header", &path, e))?;
            file.read_exact(&mut header)
                .map_err(|e| io_err("read header", &path, e))?;
            if &header[..8] != WAL_MAGIC {
                return Err(Mt5Error::PersistenceError(format!(
                    "'{}' has invalid WAL magic header",
                    path.display()
                )));
            }
            let Some(version) = le_u32(&header[8..]) else {
                return Err(Mt5Error::PersistenceError(format!(
                    "'{}' has a truncated WAL version field",
                    path.display()
                )));
            };
            if version > WAL_VERSION {
                return Err(Mt5Error::PersistenceError(format!(
                    "'{}' has unsupported WAL version {version}",
                    path.display()
                )));
            }
            crc_poly_for_version(version)
        };

        if file_len == 0 {
            let mut header = [0u8; WAL_HEADER_SIZE];
            header[..8].copy_from_slice(WAL_MAGIC);
            header[8..12].copy_from_slice(&WAL_VERSION.to_le_bytes());
            header[12..16].copy_from_slice(&1u32.to_le_bytes());
            file.write_all(&header)
                .map_err(|e| io_err("write header", &path, e))?;
            file.sync_all()
                .map_err(|e| io_err("fsync header", &path, e))?;
        } else {
            let valid_end = Self::validated_wal_end(&path, file_len)?;
            if valid_end < file_len {
                tracing::warn!(
                    wal = %path.display(),
                    discarded_bytes = file_len - valid_end,
                    "discarding torn tail of WAL"
                );
                file.set_len(valid_end)
                    .map_err(|e| io_err("truncate torn tail", &path, e))?;
                file.sync_all()
                    .map_err(|e| io_err("fsync truncated wal", &path, e))?;
            }

            let mut offset = WAL_HEADER_SIZE as u64;
            while offset + FRAME_HEADER_SIZE as u64 <= valid_end {
                file.seek(SeekFrom::Start(offset))
                    .map_err(|e| io_err("seek frame", &path, e))?;
                let mut frame_hdr = [0u8; FRAME_HEADER_SIZE];
                file.read_exact(&mut frame_hdr)
                    .map_err(|e| io_err("read frame header", &path, e))?;
                let (Some(frame_seq), Some(frame_len)) =
                    (le_u64(&frame_hdr[2..]), le_u32(&frame_hdr[10..]))
                else {
                    tracing::warn!(
                        wal = %path.display(),
                        offset,
                        "stopping the WAL sequence scan at a torn frame header"
                    );
                    break;
                };
                let frame_len = frame_len as u64;
                if frame_seq > seq {
                    seq = frame_seq;
                }
                offset += FRAME_HEADER_SIZE as u64 + frame_len;
            }
        }

        let snapshot_seq = SnapshotEnvelope::read_wal_seq(&snap_path)?;
        if snapshot_seq > seq {
            seq = snapshot_seq;
        }

        file.seek(SeekFrom::End(0))
            .map_err(|e| io_err("seek end", &path, e))?;

        let inner = WalInner {
            file,
            path: path.clone(),
            snap_path,
            seq,
            entries_count: 0,
            config,
            crc_poly,
        };

        Ok(Self {
            inner: Arc::new(Mutex::new(inner)),
            path,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Verify the integrity of the WAL file on disk.
    ///
    /// Replays every frame, checking magic, version, CRC, and truncation. Returns a
    /// [`WalVerifyReport`] describing whether the file is intact and how many bytes,
    /// if any, would be discarded as a torn tail on the next open.
    pub fn verify(&self) -> Result<WalVerifyReport> {
        let inner = self.inner.lock_recover();
        let file_len = inner
            .file
            .metadata()
            .map_err(|e| io_err("metadata", &inner.path, e))?
            .len();
        let valid_end = Self::validated_wal_end(&inner.path, file_len)?;
        Ok(WalVerifyReport {
            valid: valid_end == file_len,
            valid_end,
            file_len,
            discarded_bytes: file_len.saturating_sub(valid_end),
            entries_count: inner.entries_count,
        })
    }

    /// Verify the integrity of a WAL file on disk **without creating,
    /// truncating, migrating, or otherwise mutating any files**.
    ///
    /// Opens the file read-only and replays every frame, checking magic,
    /// version, CRC, and truncation. Returns a [`WalVerifyReport`] describing
    /// whether the file is intact and how many bytes, if any, would be
    /// discarded as a torn tail on the next mutating `open`.
    pub fn verify_file(path: &Path) -> Result<WalVerifyReport> {
        let file = File::open(path).map_err(|e| io_err("open wal", path, e))?;
        let file_len = file
            .metadata()
            .map_err(|e| io_err("metadata", path, e))?
            .len();
        let valid_end = Self::validated_wal_end(path, file_len)?;
        Ok(WalVerifyReport {
            valid: valid_end == file_len,
            valid_end,
            file_len,
            discarded_bytes: file_len.saturating_sub(valid_end),
            entries_count: 0,
        })
    }

    fn append_entry(
        inner: &mut WalInner,
        record_type: u8,
        payload: &[u8],
        sync_requested: bool,
    ) -> Result<()> {
        let pre_write_seq = inner.seq;
        let pre_write_entries = inner.entries_count;
        let pre_write_offset = inner
            .file
            .stream_position()
            .map_err(|e| io_err("stream position", &inner.path, e))?;

        inner.seq += 1;
        inner.entries_count += 1;
        let seq = inner.seq;
        let len = payload.len() as u32;
        let crc = crc32(payload, inner.crc_poly);

        let mut frame_hdr = [0u8; FRAME_HEADER_SIZE];
        frame_hdr[0] = record_type;
        frame_hdr[1] = if sync_requested { FLAG_SYNC } else { 0 };
        frame_hdr[2..10].copy_from_slice(&seq.to_le_bytes());
        frame_hdr[10..14].copy_from_slice(&len.to_le_bytes());
        frame_hdr[14..18].copy_from_slice(&crc.to_le_bytes());

        let mut frame = Vec::with_capacity(FRAME_HEADER_SIZE + payload.len());
        frame.extend_from_slice(&frame_hdr);
        frame.extend_from_slice(payload);

        let write_result = inner
            .file
            .write_all(&frame)
            .map_err(|e| io_err("write frame", &inner.path, e));

        if write_result.is_err() {
            inner
                .file
                .set_len(pre_write_offset)
                .map_err(|e| io_err("truncate on write failure", &inner.path, e))?;
            // Restore the file cursor to pre_write_offset so the next append
            // cannot create a zero-filled hole past EOF.
            inner
                .file
                .seek(SeekFrom::Start(pre_write_offset))
                .map_err(|e| io_err("seek back after write failure", &inner.path, e))?;
            inner.seq = pre_write_seq;
            inner.entries_count = pre_write_entries;
            return write_result;
        }

        if sync_requested {
            inner
                .file
                .sync_data()
                .map_err(|e| io_err("fsync wal", &inner.path, e))?;
        }

        let file_len = inner
            .file
            .metadata()
            .map_err(|e| io_err("metadata", &inner.path, e))?
            .len();

        if inner.entries_count >= inner.config.max_wal_entries
            || file_len >= inner.config.max_wal_bytes
        {
            if let Err(e) = Self::compact_inner(inner) {
                tracing::warn!(
                    wal = %inner.path.display(),
                    error = %e,
                    "compaction failed after durable append; will retry on next append"
                );
            }
        }

        Ok(())
    }

    pub(crate) fn write_snapshot_file(
        snap_path: &Path,
        orders: &[TrackedOrder],
        positions: &HashMap<u64, (PositionRef, PositionState)>,
        operations: &[OperationRecord],
        trade_rules: &[TradeRule],
        wal_seq: u64,
    ) -> Result<()> {
        crash_point(CompactionCrashPoint::BeforeSnapshotWrite);
        let envelope = SnapshotEnvelope {
            format: "mt5-bridge/snapshot".to_string(),
            version: SNAPSHOT_VERSION,
            generation: 1,
            saved_at: time::OffsetDateTime::now_utc().unix_timestamp(),
            orders: orders.to_vec(),
            positions: positions.clone(),
            operations: operations.to_vec(),
            trade_rules: trade_rules.to_vec(),
            wal_seq,
        };
        let bytes = envelope
            .to_bytes()
            .map_err(|e| io_err("serialize snapshot", snap_path, e))?;

        let tmp_snap = snap_path.with_extension("snap.tmp");
        {
            let mut f = File::create(&tmp_snap).map_err(|e| io_err("create", &tmp_snap, e))?;
            f.write_all(&bytes)
                .map_err(|e| io_err("write", &tmp_snap, e))?;
            f.sync_all().map_err(|e| io_err("fsync", &tmp_snap, e))?;
        }
        crash_point(CompactionCrashPoint::AfterSnapshotTempSynced);

        fs::rename(&tmp_snap, snap_path).map_err(|e| io_err("rename snapshot", snap_path, e))?;
        crash_point(CompactionCrashPoint::AfterSnapshotRename);

        #[cfg(unix)]
        {
            let dir = match snap_path.parent() {
                Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
                _ => PathBuf::from("."),
            };
            let dir_file =
                File::open(&dir).map_err(|e| io_err("open snapshot directory", &dir, e))?;
            dir_file
                .sync_all()
                .map_err(|e| io_err("fsync snapshot directory", &dir, e))?;
        }

        Ok(())
    }

    fn reset_wal_after_snapshot(inner: &mut WalInner) -> Result<()> {
        crash_point(CompactionCrashPoint::BeforeWalTruncate);
        inner
            .file
            .set_len(WAL_HEADER_SIZE as u64)
            .map_err(|e| io_err("truncate wal", &inner.path, e))?;
        crash_point(CompactionCrashPoint::AfterWalTruncate);
        inner
            .file
            .seek(SeekFrom::Start(WAL_HEADER_SIZE as u64))
            .map_err(|e| io_err("seek wal header", &inner.path, e))?;
        inner
            .file
            .sync_all()
            .map_err(|e| io_err("fsync truncated wal", &inner.path, e))?;
        Ok(())
    }

    fn compact_inner(inner: &mut WalInner) -> Result<()> {
        let (orders, position_states, trade_rules, operations) =
            Self::load_from_disk(&inner.path, &inner.snap_path)?;

        Self::write_snapshot_file(
            &inner.snap_path,
            &orders,
            &position_states,
            &operations,
            &trade_rules,
            inner.seq,
        )?;
        Self::reset_wal_after_snapshot(inner)?;

        inner.entries_count = 0;
        tracing::debug!(
            wal = %inner.path.display(),
            retained_orders = orders.len(),
            "WAL successfully compacted into snapshot"
        );
        Ok(())
    }

    pub(crate) fn load_from_disk(wal_path: &Path, snap_path: &Path) -> Result<LoadResult> {
        let mut orders_map: HashMap<String, TrackedOrder> = HashMap::new();
        let mut position_states: HashMap<u64, (PositionRef, PositionState)> = HashMap::new();
        let mut trade_rules: Vec<TradeRule> = Vec::new();
        let mut operations: Vec<OperationRecord> = Vec::new();
        let mut snapshot_seq = 0u64;

        if snap_path.exists() {
            let bytes = fs::read(snap_path).map_err(|e| io_err("read snapshot", snap_path, e))?;
            let envelope = SnapshotEnvelope::from_bytes(&bytes).map_err(|e| {
                Mt5Error::PersistenceError(format!(
                    "Snapshot '{}' is corrupt: {e}. Refusing to start with corrupt state.",
                    snap_path.display()
                ))
            })?;
            for order in envelope.orders {
                orders_map.insert(order.client_order_id.clone(), order);
            }
            for (position_id, state) in envelope.positions {
                position_states.insert(position_id, state);
            }
            operations = envelope.operations;
            trade_rules = envelope.trade_rules;
            snapshot_seq = envelope.wal_seq;
        }

        if wal_path.exists() {
            let mut file = File::open(wal_path).map_err(|e| io_err("open wal", wal_path, e))?;
            let file_len = file
                .metadata()
                .map_err(|e| io_err("metadata", wal_path, e))?
                .len();

            if file_len > 0 {
                if file_len < WAL_HEADER_SIZE as u64 {
                    return Err(Mt5Error::PersistenceError(format!(
                        "WAL '{}' is corrupt (file size < 16 bytes)",
                        wal_path.display()
                    )));
                }

                let mut header = [0u8; WAL_HEADER_SIZE];
                file.read_exact(&mut header)
                    .map_err(|e| io_err("read header", wal_path, e))?;
                if &header[..8] != WAL_MAGIC {
                    return Err(Mt5Error::PersistenceError(format!(
                        "WAL '{}' has invalid magic header",
                        wal_path.display()
                    )));
                }
                let crc_poly = crc_poly_for_version(le_u32(&header[8..]).ok_or_else(|| {
                    Mt5Error::PersistenceError(format!(
                        "WAL '{}' has a truncated WAL version field",
                        wal_path.display()
                    ))
                })?);

                let mut offset = WAL_HEADER_SIZE as u64;
                while offset < file_len {
                    if offset + FRAME_HEADER_SIZE as u64 > file_len {
                        tracing::warn!(
                            wal = %wal_path.display(),
                            offset,
                            "ignoring incomplete final WAL frame header"
                        );
                        break;
                    }

                    let mut frame_hdr = [0u8; FRAME_HEADER_SIZE];
                    file.read_exact(&mut frame_hdr)
                        .map_err(|e| io_err("read frame header", wal_path, e))?;

                    let rec_type = frame_hdr[0];
                    let (Some(frame_seq), Some(len), Some(expected_crc)) = (
                        le_u64(&frame_hdr[2..]),
                        le_u32(&frame_hdr[10..]),
                        le_u32(&frame_hdr[14..]),
                    ) else {
                        tracing::warn!(
                            wal = %wal_path.display(),
                            offset,
                            "ignoring a torn final WAL frame header"
                        );
                        break;
                    };
                    let len = len as usize;

                    offset += FRAME_HEADER_SIZE as u64;
                    if offset + len as u64 > file_len {
                        tracing::warn!(
                            wal = %wal_path.display(),
                            offset,
                            "ignoring truncated final WAL frame payload"
                        );
                        break;
                    }

                    let mut payload = vec![0u8; len];
                    file.read_exact(&mut payload)
                        .map_err(|e| io_err("read payload", wal_path, e))?;
                    offset += len as u64;

                    let actual_crc = crc32(&payload, crc_poly);
                    if actual_crc != expected_crc {
                        if offset == file_len {
                            tracing::warn!(
                                wal = %wal_path.display(),
                                offset,
                                "ignoring final WAL frame with mismatched CRC"
                            );
                            break;
                        }
                        return Err(Mt5Error::PersistenceError(format!(
                            "WAL '{}' frame CRC mismatch at offset {}: expected {expected_crc:08x}, got {actual_crc:08x}",
                            wal_path.display(),
                            offset - len as u64
                        )));
                    }

                    if frame_seq <= snapshot_seq {
                        continue;
                    }

                    match rec_type {
                        REC_INTENT | REC_UPDATE => {
                            let order = decode_tracked_order(&payload).map_err(|e| {
                                Mt5Error::PersistenceError(format!(
                                    "Failed to deserialize order in WAL '{}': {e}",
                                    wal_path.display()
                                ))
                            })?;
                            orders_map.insert(order.client_order_id.clone(), order);
                        }
                        REC_SNAPSHOT => {
                            let orders = decode_tracked_orders(&payload).map_err(|e| {
                                Mt5Error::PersistenceError(format!(
                                    "Failed to deserialize snapshot in WAL '{}': {e}",
                                    wal_path.display()
                                ))
                            })?;
                            orders_map.clear();
                            for o in orders {
                                orders_map.insert(o.client_order_id.clone(), o);
                            }
                        }
                        REC_PRUNE => {
                            let retain_ids = decode_string_vec(&payload).map_err(|e| {
                                Mt5Error::PersistenceError(format!(
                                    "Failed to deserialize prune list in WAL '{}': {e}",
                                    wal_path.display()
                                ))
                            })?;
                            orders_map.retain(|k, _| retain_ids.contains(k));
                        }
                        REC_POSITION => {
                            let record = decode_position_record(&payload).map_err(|e| {
                                Mt5Error::PersistenceError(format!(
                                    "Failed to deserialize position state in WAL '{}': {e}",
                                    wal_path.display()
                                ))
                            })?;
                            position_states.insert(record.0.position_id, record);
                        }
                        REC_TRADE_RULE => {
                            let rule = decode_trade_rule(&payload).map_err(|e| {
                                Mt5Error::PersistenceError(format!(
                                    "Failed to deserialize trade rule in WAL '{}': {e}",
                                    wal_path.display()
                                ))
                            })?;
                            trade_rules.retain(|r| r.client_order_id != rule.client_order_id);
                            trade_rules.push(rule);
                        }
                        REC_TRADE_RULE_DELETE => {
                            let client_order_id = read_string_from_slice(&mut &payload[..])
                                .map_err(|e| {
                                    Mt5Error::PersistenceError(format!(
                                        "Failed to deserialize trade-rule deletion in WAL '{}': {e}",
                                        wal_path.display()
                                    ))
                                })?;
                            trade_rules.retain(|r| r.client_order_id != client_order_id);
                        }
                        REC_OPERATION => {
                            let op = decode_operation(&payload).map_err(|e| {
                                Mt5Error::PersistenceError(format!(
                                    "Failed to deserialize operation in WAL '{}': {e}",
                                    wal_path.display()
                                ))
                            })?;
                            if let Some(existing) = operations.iter_mut().find(|o| o.id == op.id) {
                                *existing = op;
                            } else {
                                operations.push(op);
                            }
                        }
                        other => {
                            return Err(Mt5Error::PersistenceError(format!(
                                "Unknown record type {other} in WAL '{}'",
                                wal_path.display()
                            )));
                        }
                    }
                }
            }
        }

        Ok((
            orders_map.into_values().collect(),
            position_states,
            trade_rules,
            operations,
        ))
    }
}

impl OrderStore for WalOrderStore {
    fn is_incremental(&self) -> bool {
        true
    }

    fn save(&self, orders: &[TrackedOrder]) -> Result<()> {
        let mut inner = self.inner.lock_recover();
        let (_, current_positions, current_trade_rules, current_operations) =
            Self::load_from_disk(&inner.path, &inner.snap_path)?;
        Self::write_snapshot_file(
            &inner.snap_path,
            orders,
            &current_positions,
            &current_operations,
            &current_trade_rules,
            inner.seq,
        )?;
        Self::reset_wal_after_snapshot(&mut inner)?;

        inner.entries_count = 0;
        Ok(())
    }

    fn load(&self) -> Result<Vec<TrackedOrder>> {
        let inner = self.inner.lock_recover();
        let (orders, _, _, _) = Self::load_from_disk(&inner.path, &inner.snap_path)?;
        Ok(orders)
    }

    fn record_intent(&self, order: &TrackedOrder) -> Result<()> {
        let bytes = encode_tracked_order(order).map_err(|e| Mt5Error::Other(e.to_string()))?;
        let mut inner = self.inner.lock_recover();
        let sync = inner.config.sync_intent;
        Self::append_entry(&mut inner, REC_INTENT, &bytes, sync)
    }

    fn record_update(&self, order: &TrackedOrder) -> Result<()> {
        let bytes = encode_tracked_order(order).map_err(|e| Mt5Error::Other(e.to_string()))?;
        let mut inner = self.inner.lock_recover();
        Self::append_entry(&mut inner, REC_UPDATE, &bytes, false)
    }

    fn prune(&self, keep_client_order_ids: &[String]) -> Result<()> {
        let bytes =
            encode_string_vec(keep_client_order_ids).map_err(|e| Mt5Error::Other(e.to_string()))?;
        let mut inner = self.inner.lock_recover();
        Self::append_entry(&mut inner, REC_PRUNE, &bytes, true)?;
        Self::compact_inner(&mut inner)?;
        Ok(())
    }

    fn record_operation(&self, op: &OperationRecord) -> Result<()> {
        let bytes = encode_operation(op).map_err(|e| Mt5Error::Other(e.to_string()))?;
        let mut inner = self.inner.lock_recover();
        let sync = inner.config.sync_intent;
        Self::append_entry(&mut inner, REC_OPERATION, &bytes, sync)
    }

    fn update_operation(&self, op: &OperationRecord) -> Result<()> {
        let bytes = encode_operation(op).map_err(|e| Mt5Error::Other(e.to_string()))?;
        let mut inner = self.inner.lock_recover();
        Self::append_entry(&mut inner, REC_OPERATION, &bytes, false)
    }

    fn load_operations(&self) -> Result<Vec<OperationRecord>> {
        let inner = self.inner.lock_recover();
        let (_, _, _, operations) = Self::load_from_disk(&inner.path, &inner.snap_path)?;
        Ok(operations)
    }

    fn flush(&self) -> Result<()> {
        let inner = self.inner.lock_recover();
        inner
            .file
            .sync_data()
            .map_err(|e| io_err("flush wal", &inner.path, e))
    }
}

impl WalOrderStore {
    pub fn load_position_states(&self) -> Result<HashMap<u64, (PositionRef, PositionState)>> {
        let inner = self.inner.lock_recover();
        let (_, position_states, _, _) = Self::load_from_disk(&inner.path, &inner.snap_path)?;
        Ok(position_states)
    }

    pub fn max_position_id(&self) -> Result<Option<u64>> {
        let inner = self.inner.lock_recover();
        let (_, position_states, _, _) = Self::load_from_disk(&inner.path, &inner.snap_path)?;
        Ok(position_states.keys().copied().max())
    }

    pub fn record_position(&self, pos: &PositionRef, state: PositionState) -> Result<()> {
        let bytes =
            encode_position_record(pos, &state).map_err(|e| Mt5Error::Other(e.to_string()))?;
        let mut inner = self.inner.lock_recover();
        Self::append_entry(&mut inner, REC_POSITION, &bytes, false)
    }

    pub fn record_trade_rule(&self, _symbol: &str, rule: &TradeRule) -> Result<()> {
        let bytes = encode_trade_rule(rule).map_err(|e| Mt5Error::Other(e.to_string()))?;
        let mut inner = self.inner.lock_recover();
        Self::append_entry(&mut inner, REC_TRADE_RULE, &bytes, false)
    }

    /// Journal a deletion marker for `client_order_id` so the rule does not
    /// reappear on restart.
    pub fn delete_trade_rule(&self, _symbol: &str, client_order_id: &str) -> Result<()> {
        let mut buf = Vec::new();
        write_string(&mut buf, client_order_id).map_err(|e| Mt5Error::Other(e.to_string()))?;
        let mut inner = self.inner.lock_recover();
        Self::append_entry(&mut inner, REC_TRADE_RULE_DELETE, &buf, false)
    }

    pub fn load_trade_rules(&self, symbol: &str) -> Result<Vec<TradeRule>> {
        let inner = self.inner.lock_recover();
        let (_orders, _position_states, trade_rules, _operations) =
            Self::load_from_disk(&inner.path, &inner.snap_path)?;
        Ok(trade_rules
            .into_iter()
            .filter(|r| r.symbol == symbol)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;
    use crate::types::{OrderRequest, OrderState, OrderType};
    use std::env::temp_dir;

    fn test_order(client_order_id: &str, symbol: &str) -> TrackedOrder {
        let req = OrderRequest {
            symbol: symbol.to_string(),
            order_type: OrderType::Buy,
            volume: 0.5,
            price: 1.0850,
            stop_loss: 1.0800,
            take_profit: 1.0900,
            comment: "test".to_string(),
            deviation: None,
            expiration: None,
            magic: Some(12345),
            client_order_id: Some(client_order_id.to_string()),
            stop_limit: 0.0,
            type_filling: None,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        };
        TrackedOrder::new(&req, client_order_id)
    }

    fn temp_wal_path(name: &str) -> PathBuf {
        temp_dir().join(format!("mt5_wal_test_{}_{}.wal", name, std::process::id()))
    }

    #[test]
    fn test_wal_config_defaults() {
        let cfg = WalConfig::default();
        assert_eq!(cfg.max_wal_entries, 2000);
        assert_eq!(cfg.max_wal_bytes, 5 * 1024 * 1024);
        assert!(cfg.sync_intent);
        assert!(cfg.migrate_legacy_json);
    }

    #[test]
    fn test_wal_config_builders() {
        let cfg = WalConfig::default()
            .with_max_entries(100)
            .with_max_bytes(1024)
            .with_sync_intent(false)
            .with_migrate_legacy_json(false);
        assert_eq!(cfg.max_wal_entries, 100);
        assert_eq!(cfg.max_wal_bytes, 1024);
        assert!(!cfg.sync_intent);
        assert!(!cfg.migrate_legacy_json);
    }

    #[test]
    fn test_wal_open_verify_and_load_empty() {
        let path = temp_wal_path("empty");
        let store = WalOrderStore::open(&path).unwrap();

        // Fresh WAL should verify cleanly
        let report = store.verify().unwrap();
        assert!(report.valid);
        assert_eq!(report.discarded_bytes, 0);
        assert_eq!(report.entries_count, 0);

        // Load on empty store returns no orders
        let orders = store.load().unwrap();
        assert!(orders.is_empty());

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("snap"));
    }

    #[test]
    fn test_wal_record_intent_update_load_roundtrip() {
        let path = temp_wal_path("roundtrip");
        let store = WalOrderStore::open(&path).unwrap();

        let mut order = test_order("cid-1", "EURUSD");
        store.record_intent(&order).unwrap();

        order.state = OrderState::Filled;
        order.position_ticket = 98765;
        order.deal_ticket = 54321;
        order.order_ticket = 112233;
        order.filled_volume = 0.5;
        order.average_price = 1.08502;
        store.record_update(&order).unwrap();

        store.flush().unwrap();

        // Verify before reopen: entries_count tracks appends since open
        let report_before = store.verify().unwrap();
        assert!(report_before.valid);
        assert_eq!(report_before.entries_count, 2);

        // Reopen to simulate restart recovery
        let recovered = WalOrderStore::open(&path).unwrap();
        let loaded = recovered.load().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].client_order_id, "cid-1");
        assert_eq!(loaded[0].state, OrderState::Filled);
        assert_eq!(loaded[0].position_ticket, 98765);
        assert_eq!(loaded[0].deal_ticket, 54321);
        assert_eq!(loaded[0].order_ticket, 112233);
        assert!((loaded[0].average_price - 1.08502).abs() < 1e-9);

        let report = recovered.verify().unwrap();
        assert!(report.valid);
        // entries_count is 0 after reopen (no new appends yet); valid_end/file_len still consistent
        assert_eq!(report.valid_end, report.file_len);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("snap"));
    }

    #[test]
    fn test_wal_open_repairs_torn_tail() {
        let path = temp_wal_path("torn");
        let file_len_before;
        {
            let store = WalOrderStore::open(&path).unwrap();
            let order = test_order("cid-1", "EURUSD");
            store.record_intent(&order).unwrap();
            store.flush().unwrap();
            file_len_before = store.inner.lock_recover().file.metadata().unwrap().len();
        }
        assert!(file_len_before > 0);

        // Corrupt the file by truncating the last bytes (simulating a torn write)
        {
            let file = OpenOptions::new().write(true).open(&path).unwrap();
            file.set_len(file_len_before - 5).unwrap();
            file.sync_all().unwrap();
        }

        // Reopening should detect and discard the torn tail
        let recovered = WalOrderStore::open(&path).unwrap();
        let report = recovered.verify().unwrap();
        assert!(report.valid);
        assert_eq!(report.valid_end, report.file_len);
        assert!(report.file_len < file_len_before);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("snap"));
    }

    #[test]
    fn test_wal_save_and_load_snapshot() {
        let path = temp_wal_path("snapshot");
        let store = WalOrderStore::open(&path).unwrap();

        let order1 = test_order("cid-1", "EURUSD");
        let order2 = test_order("cid-2", "GBPUSD");
        store.save(&[order1, order2]).unwrap();

        let recovered = WalOrderStore::open(&path).unwrap();
        let loaded = recovered.load().unwrap();
        assert_eq!(loaded.len(), 2);
        let cids: Vec<&str> = loaded.iter().map(|o| o.client_order_id.as_str()).collect();
        assert!(cids.contains(&"cid-1"));
        assert!(cids.contains(&"cid-2"));

        let report = recovered.verify().unwrap();
        assert!(report.valid);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("snap"));
    }

    #[test]
    fn test_wal_loads_legacy_version_two_snapshot() {
        let path = temp_wal_path("legacy_v2_snap");
        let snap_path = path.with_extension("snap");
        let legacy_order = test_order("cid-legacy-snap", "EURUSD");
        let mut buf = Vec::new();
        write_string(&mut buf, "mt5-bridge/snapshot").unwrap();
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&1u64.to_le_bytes());
        buf.extend_from_slice(&0i64.to_le_bytes());
        write_u32(&mut buf, 1).unwrap();
        legacy_order.to_bytes(&mut buf).unwrap();
        write_u32(&mut buf, 0).unwrap();
        write_u32(&mut buf, 0).unwrap();
        fs::write(&snap_path, buf).unwrap();

        let store = WalOrderStore::open(&path).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].client_order_id, "cid-legacy-snap");
        assert_eq!(loaded[0].symbol, "EURUSD");
        assert!(store.load_operations().unwrap().is_empty());

        let new_order = test_order("cid-after-v2", "GBPUSD");
        store.record_intent(&new_order).unwrap();
        store.flush().unwrap();

        let reopened = WalOrderStore::open(&path).unwrap();
        let loaded_after = reopened.load().unwrap();
        assert_eq!(loaded_after.len(), 2);
        assert!(loaded_after
            .iter()
            .any(|o| o.client_order_id == "cid-after-v2"));

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&snap_path);
    }

    #[test]
    fn test_verify_rejects_invalid_magic() {
        let path = temp_wal_path("bad_magic");
        let store = WalOrderStore::open(&path).unwrap();

        // Corrupt the magic bytes on disk while the store handle is open.
        {
            let mut file = OpenOptions::new().write(true).open(&path).unwrap();
            file.seek(SeekFrom::Start(0)).unwrap();
            file.write_all(b"BADMAGIC!").unwrap();
            file.sync_all().unwrap();
        }

        let report = store.verify();
        assert!(report.is_err(), "verify should reject invalid WAL magic");

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("snap"));
    }

    #[test]
    fn test_verify_rejects_unsupported_version() {
        let path = temp_wal_path("bad_version");
        let store = WalOrderStore::open(&path).unwrap();

        // Corrupt the version field on disk (offset 8, u32).
        {
            let mut file = OpenOptions::new().write(true).open(&path).unwrap();
            file.seek(SeekFrom::Start(8)).unwrap();
            file.write_all(&(WAL_VERSION + 1).to_le_bytes()).unwrap();
            file.sync_all().unwrap();
        }

        let report = store.verify();
        assert!(
            report.is_err(),
            "verify should reject unsupported WAL version"
        );

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("snap"));
    }

    #[test]
    fn test_append_after_torn_tail_no_hole() {
        let path = temp_wal_path("torn_no_hole");
        let file_len_before;
        {
            let store = WalOrderStore::open(&path).unwrap();
            let order = test_order("cid-1", "EURUSD");
            store.record_intent(&order).unwrap();
            store.flush().unwrap();
            file_len_before = store.inner.lock_recover().file.metadata().unwrap().len();
        }
        assert!(file_len_before > WAL_HEADER_SIZE as u64);

        // Truncate the last few bytes to simulate a torn/partial write.
        let torn_len = file_len_before - 3;
        {
            let file = OpenOptions::new().write(true).open(&path).unwrap();
            file.set_len(torn_len).unwrap();
            file.sync_all().unwrap();
        }

        // Reopening should discard the torn tail and allow new appends.
        let store = WalOrderStore::open(&path).unwrap();
        let report = store.verify().unwrap();
        assert!(report.valid);
        assert_eq!(report.valid_end, report.file_len);
        assert!(report.file_len <= torn_len);

        // Append a new entry; it must start at the truncated offset (no hole).
        let order2 = test_order("cid-2", "GBPUSD");
        store.record_intent(&order2).unwrap();
        store.flush().unwrap();

        let report = store.verify().unwrap();
        assert!(report.valid);
        assert_eq!(report.valid_end, report.file_len);

        let loaded = store.load().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].client_order_id, "cid-2");

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("snap"));
    }

    #[test]
    fn test_snapshot_rejects_invalid_format() {
        let path = temp_wal_path("snap_bad_format");
        let snap_path = path.with_extension("snap");

        // Write a valid WAL first so the store opens, then add a corrupt
        // snapshot with an invalid format string.
        {
            let store = WalOrderStore::open(&path).unwrap();
            let order = test_order("cid-1", "EURUSD");
            store.record_intent(&order).unwrap();
            store.flush().unwrap();
            drop(store);
        }

        // Corrupt snapshot: bad format string.
        let mut buf = Vec::new();
        write_string(&mut buf, "not-a-valid-format").unwrap();
        buf.extend_from_slice(&SNAPSHOT_VERSION.to_le_bytes());
        buf.extend_from_slice(&1u64.to_le_bytes());
        buf.extend_from_slice(&0i64.to_le_bytes());
        write_u32(&mut buf, 0).unwrap();
        write_u32(&mut buf, 0).unwrap();
        write_u32(&mut buf, 0).unwrap();
        fs::write(&snap_path, buf).unwrap();

        let result = WalOrderStore::open(&path);
        assert!(
            result.is_err(),
            "open should reject snapshot with invalid format"
        );

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&snap_path);
    }

    #[test]
    fn test_snapshot_rejects_unsupported_version() {
        let path = temp_wal_path("snap_bad_version");
        let snap_path = path.with_extension("snap");

        {
            let store = WalOrderStore::open(&path).unwrap();
            let order = test_order("cid-1", "EURUSD");
            store.record_intent(&order).unwrap();
            store.flush().unwrap();
            drop(store);
        }

        // Corrupt snapshot: unsupported version.
        let mut buf = Vec::new();
        write_string(&mut buf, "mt5-bridge/snapshot").unwrap();
        buf.extend_from_slice(&(SNAPSHOT_VERSION + 1).to_le_bytes());
        buf.extend_from_slice(&1u64.to_le_bytes());
        buf.extend_from_slice(&0i64.to_le_bytes());
        write_u32(&mut buf, 0).unwrap();
        write_u32(&mut buf, 0).unwrap();
        write_u32(&mut buf, 0).unwrap();
        fs::write(&snap_path, buf).unwrap();

        let result = WalOrderStore::open(&path);
        assert!(
            result.is_err(),
            "open should reject snapshot with unsupported version"
        );

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&snap_path);
    }
}

#[cfg(test)]
mod operation_journal_tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;
    use crate::types::{OperationKind, OperationRecord, OperationStatus};
    use std::env::temp_dir;

    #[test]
    fn test_wal_operation_journal_roundtrip_and_compaction() {
        let path = temp_dir().join(format!("mt5_wal_ops_test_{}.wal", std::process::id()));
        let store = WalOrderStore::open(&path).unwrap();

        let mut op = OperationRecord::new(
            "op-1",
            42,
            OperationKind::Close,
            crate::types::order_enums::OrderState::Created,
            crate::types::order_enums::OrderState::Closed,
            1_700_000_000,
        );
        store.record_operation(&op).unwrap();
        op.status = OperationStatus::Succeeded;
        op.detail = "closed".to_string();
        op.request_fingerprint = "fp-abc123".to_string();
        op.reconciled = true;
        op.updated_at = 1_700_000_005;
        store.update_operation(&op).unwrap();
        store.save(&[]).unwrap();

        let recovered = WalOrderStore::open(&path).unwrap();
        let ops = recovered.load_operations().unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].id, "op-1");
        assert_eq!(ops[0].ticket, 42);
        assert_eq!(ops[0].kind, OperationKind::Close);
        assert_eq!(ops[0].status, OperationStatus::Succeeded);
        assert_eq!(ops[0].request_fingerprint, "fp-abc123");
        assert_eq!(
            ops[0].before_state,
            crate::types::order_enums::OrderState::Created
        );
        assert_eq!(
            ops[0].intended_after_state,
            crate::types::order_enums::OrderState::Closed
        );
        assert!(ops[0].reconciled);
        assert_eq!(ops[0].detail, "closed");
        assert_eq!(ops[0].updated_at, 1_700_000_005);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("snap"));
    }
}

#[cfg(test)]
mod compaction_crash_tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;
    use crate::types::{OperationKind, OperationStatus, OrderRequest, OrderState, OrderType};
    use std::env;
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    const MODES: [&str; 3] = ["auto_compact", "prune", "save"];
    const PHASES: [(&str, CompactionCrashPoint); 5] = [
        (
            "before_snapshot_write",
            CompactionCrashPoint::BeforeSnapshotWrite,
        ),
        (
            "after_snapshot_temp_synced",
            CompactionCrashPoint::AfterSnapshotTempSynced,
        ),
        (
            "after_snapshot_rename",
            CompactionCrashPoint::AfterSnapshotRename,
        ),
        (
            "before_wal_truncate",
            CompactionCrashPoint::BeforeWalTruncate,
        ),
        ("after_wal_truncate", CompactionCrashPoint::AfterWalTruncate),
    ];

    fn phase_by_name(name: &str) -> CompactionCrashPoint {
        PHASES
            .iter()
            .find(|(phase, _)| *phase == name)
            .map(|(_, point)| *point)
            .unwrap_or_else(|| panic!("unknown crash phase {name}"))
    }

    fn no_compact_config() -> WalConfig {
        WalConfig::default()
            .with_max_entries(usize::MAX)
            .with_max_bytes(u64::MAX)
            .with_migrate_legacy_json(false)
    }

    fn temp_wal_dir(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "mt5_wal_crash_{}_{}_{}_{}",
            name,
            std::process::id(),
            now,
            seq
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn wal_path(dir: &Path) -> PathBuf {
        dir.join("orders.wal")
    }

    fn sample_rule(
        client_order_id: &str,
        symbol: &str,
        ticket: u64,
        order_type: OrderType,
    ) -> TradeRule {
        TradeRule {
            client_order_id: client_order_id.to_string(),
            symbol: symbol.to_string(),
            ticket,
            order_type,
            entry_price: 1.0850,
            volume: 0.50,
            stop_loss: 1.0800,
            take_profit: 1.0900,
            break_even_at_r: Some(1.0),
            trailing_distance: Some(0.0010),
            trailing_step: Some(0.0002),
            trailing_activation: Some(1.5),
            risk: 0.0050,
            stops_level: 0.0,
            last_modify_secs: 0,
            break_even_activated: false,
            trailing_activated: false,
        }
    }

    fn seed_wal(path: &Path) {
        let store = WalOrderStore::open_with_config(path, no_compact_config()).unwrap();

        let req1 = OrderRequest::buy("EURUSD", 0.50)
            .price(1.0850)
            .stop_loss(1.0800)
            .take_profit(1.0900);
        let mut order1 = TrackedOrder::new(&req1, "cid-1");
        store.record_intent(&order1).unwrap();
        order1.state = OrderState::Filled;
        order1.filled_volume = 0.50;
        order1.remaining_volume = 0.0;
        order1.order_ticket = 1001;
        order1.deal_ticket = 2001;
        order1.position_ticket = 3001;
        order1.average_price = 1.08505;
        store.record_update(&order1).unwrap();

        let req2 = OrderRequest::sell("GBPUSD", 1.00).price(1.2700);
        let mut order2 = TrackedOrder::new(&req2, "cid-2");
        store.record_intent(&order2).unwrap();
        order2.state = OrderState::Rejected;
        order2.error_message = Some("Margin exceeded".to_string());
        store.record_update(&order2).unwrap();

        let req3 = OrderRequest::pending("USDJPY", OrderType::BuyLimit, 0.25, 150.0);
        let order3 = TrackedOrder::new(&req3, "cid-3");
        store.record_intent(&order3).unwrap();

        let pos1 = PositionRef::new(9001, "EURUSD", OrderType::Buy, 0.50, 1.0850);
        store.record_position(&pos1, PositionState::Open).unwrap();
        store
            .record_position(&pos1, PositionState::Closing)
            .unwrap();
        let pos2 = PositionRef::new(9002, "GBPUSD", OrderType::Sell, 1.00, 1.2700);
        store.record_position(&pos2, PositionState::Open).unwrap();

        let mut op1 = OperationRecord::new(
            "op-1",
            3001,
            OperationKind::PartialClose,
            OrderState::Filled,
            OrderState::Closed,
            1_700_000_000,
        );
        store.record_operation(&op1).unwrap();
        op1.status = OperationStatus::Succeeded;
        op1.request_fingerprint = "fp-op-1".to_string();
        op1.reconciled = true;
        op1.detail = "closed".to_string();
        op1.updated_at = 1_700_000_005;
        store.update_operation(&op1).unwrap();

        let op2 = OperationRecord::new(
            "op-2",
            9002,
            OperationKind::ModifySl,
            OrderState::Filled,
            OrderState::Filled,
            1_700_000_010,
        );
        store.record_operation(&op2).unwrap();

        let rule1 = sample_rule("cid-1", "EURUSD", 3001, OrderType::Buy);
        store.record_trade_rule("EURUSD", &rule1).unwrap();
        let mut rule1_updated = rule1;
        rule1_updated.stop_loss = 1.0820;
        rule1_updated.trailing_activated = true;
        store.record_trade_rule("EURUSD", &rule1_updated).unwrap();

        let mut rule2 = sample_rule("cid-3", "USDJPY", 4002, OrderType::BuyLimit);
        rule2.entry_price = 150.0;
        rule2.volume = 0.25;
        rule2.stop_loss = 149.5;
        rule2.take_profit = 151.0;
        rule2.risk = 0.5;
        store.record_trade_rule("USDJPY", &rule2).unwrap();

        store.flush().unwrap();
    }

    fn find_order<'a>(orders: &'a [TrackedOrder], id: &str) -> &'a TrackedOrder {
        orders
            .iter()
            .find(|order| order.client_order_id == id)
            .unwrap_or_else(|| panic!("expected order {id}"))
    }

    fn assert_seed_order(order: &TrackedOrder, id: &str) {
        match id {
            "cid-1" => {
                assert_eq!(order.state, OrderState::Filled);
                assert_eq!(order.symbol, "EURUSD");
                assert_eq!(order.order_ticket, 1001);
                assert_eq!(order.deal_ticket, 2001);
                assert_eq!(order.position_ticket, 3001);
                assert!((order.filled_volume - 0.50).abs() < 1e-12);
                assert!((order.average_price - 1.08505).abs() < 1e-12);
            }
            "cid-2" => {
                assert_eq!(order.state, OrderState::Rejected);
                assert_eq!(order.symbol, "GBPUSD");
                assert_eq!(order.error_message.as_deref(), Some("Margin exceeded"));
            }
            "cid-3" => {
                assert_eq!(order.state, OrderState::Created);
                assert_eq!(order.symbol, "USDJPY");
                assert_eq!(order.order_type, OrderType::BuyLimit);
                assert!((order.requested_volume - 0.25).abs() < 1e-12);
            }
            other => panic!("unexpected seed order {other}"),
        }
    }

    fn verify_artifacts(path: &Path, phase: CompactionCrashPoint) {
        let snap = path.with_extension("snap");
        let tmp = snap.with_extension("snap.tmp");
        let wal_len = fs::metadata(path).unwrap().len();
        match phase {
            CompactionCrashPoint::BeforeSnapshotWrite => {
                assert!(!snap.exists());
                assert!(!tmp.exists());
                assert!(wal_len > WAL_HEADER_SIZE as u64);
            }
            CompactionCrashPoint::AfterSnapshotTempSynced => {
                assert!(!snap.exists());
                assert!(tmp.exists());
                assert!(wal_len > WAL_HEADER_SIZE as u64);
            }
            CompactionCrashPoint::AfterSnapshotRename => {
                assert!(snap.exists());
                assert!(!tmp.exists());
                assert!(wal_len > WAL_HEADER_SIZE as u64);
            }
            CompactionCrashPoint::BeforeWalTruncate => {
                assert!(snap.exists());
                assert!(!tmp.exists());
                assert!(wal_len > WAL_HEADER_SIZE as u64);
            }
            CompactionCrashPoint::AfterWalTruncate => {
                assert!(snap.exists());
                assert!(!tmp.exists());
                assert_eq!(wal_len, WAL_HEADER_SIZE as u64);
            }
        }
    }

    fn verify_recovered_state(path: &Path, mode: &str, phase: CompactionCrashPoint) {
        let recovered = WalOrderStore::open_with_config(path, no_compact_config()).unwrap();
        let report = recovered.verify().unwrap();
        assert!(report.valid);
        assert_eq!(report.discarded_bytes, 0);

        let orders = recovered.load().unwrap();
        match mode {
            "auto_compact" => {
                assert_eq!(orders.len(), 4);
                assert_seed_order(find_order(&orders, "cid-1"), "cid-1");
                assert_seed_order(find_order(&orders, "cid-2"), "cid-2");
                assert_seed_order(find_order(&orders, "cid-3"), "cid-3");
                let triggered = find_order(&orders, "cid-trigger");
                assert_eq!(triggered.state, OrderState::Created);
                assert_eq!(triggered.symbol, "EURUSD");
                assert!((triggered.requested_volume - 0.75).abs() < 1e-12);
            }
            "prune" => {
                assert_eq!(orders.len(), 2);
                assert_seed_order(find_order(&orders, "cid-1"), "cid-1");
                assert_seed_order(find_order(&orders, "cid-3"), "cid-3");
                assert!(orders.iter().all(|order| order.client_order_id != "cid-2"));
            }
            "save" => {
                let snapshot_visible = matches!(
                    phase,
                    CompactionCrashPoint::AfterSnapshotRename
                        | CompactionCrashPoint::BeforeWalTruncate
                        | CompactionCrashPoint::AfterWalTruncate
                );
                if snapshot_visible {
                    assert_eq!(orders.len(), 2);
                    let saved1 = find_order(&orders, "cid-saved-1");
                    assert_eq!(saved1.state, OrderState::Filled);
                    assert_eq!(saved1.order_ticket, 8001);
                    assert_eq!(saved1.deal_ticket, 8002);
                    assert_eq!(saved1.position_ticket, 8003);
                    assert!((saved1.filled_volume - 0.75).abs() < 1e-12);
                    assert!((saved1.average_price - 1.0895).abs() < 1e-12);
                    let saved2 = find_order(&orders, "cid-saved-2");
                    assert_eq!(saved2.state, OrderState::Created);
                    assert_eq!(saved2.symbol, "GBPUSD");
                    assert_eq!(saved2.order_type, OrderType::SellLimit);
                    assert!(orders.iter().all(|order| order.client_order_id != "cid-1"));
                } else {
                    assert_eq!(orders.len(), 3);
                    assert_seed_order(find_order(&orders, "cid-1"), "cid-1");
                    assert_seed_order(find_order(&orders, "cid-2"), "cid-2");
                    assert_seed_order(find_order(&orders, "cid-3"), "cid-3");
                    assert!(orders
                        .iter()
                        .all(|order| !order.client_order_id.starts_with("cid-saved-")));
                }
            }
            other => panic!("unknown mode {other}"),
        }

        let positions = recovered.load_position_states().unwrap();
        assert_eq!(positions.len(), 2);
        assert_eq!(positions[&9001].0.symbol, "EURUSD");
        assert!((positions[&9001].0.volume - 0.50).abs() < 1e-12);
        assert_eq!(positions[&9001].1, PositionState::Closing);
        assert_eq!(positions[&9002].0.symbol, "GBPUSD");
        assert_eq!(positions[&9002].1, PositionState::Open);

        let operations = recovered.load_operations().unwrap();
        assert_eq!(
            operations.len(),
            2,
            "operations must be recovered exactly once"
        );
        let op1 = operations.iter().find(|op| op.id == "op-1").unwrap();
        assert_eq!(op1.ticket, 3001);
        assert_eq!(op1.kind, OperationKind::PartialClose);
        assert_eq!(op1.status, OperationStatus::Succeeded);
        assert_eq!(op1.request_fingerprint, "fp-op-1");
        assert_eq!(op1.before_state, OrderState::Filled);
        assert_eq!(op1.intended_after_state, OrderState::Closed);
        assert!(op1.reconciled);
        assert_eq!(op1.detail, "closed");
        assert_eq!(op1.updated_at, 1_700_000_005);
        let op2 = operations.iter().find(|op| op.id == "op-2").unwrap();
        assert_eq!(op2.ticket, 9002);
        assert_eq!(op2.kind, OperationKind::ModifySl);
        assert_eq!(op2.status, OperationStatus::Pending);

        let eur_rules = recovered.load_trade_rules("EURUSD").unwrap();
        assert_eq!(eur_rules.len(), 1);
        let rule1 = &eur_rules[0];
        assert_eq!(rule1.client_order_id, "cid-1");
        assert_eq!(rule1.ticket, 3001);
        assert!((rule1.stop_loss - 1.0820).abs() < 1e-12);
        assert!((rule1.take_profit - 1.0900).abs() < 1e-12);
        assert!(rule1.trailing_activated);
        assert_eq!(rule1.break_even_at_r, Some(1.0));
        assert_eq!(rule1.trailing_distance, Some(0.0010));
        assert_eq!(rule1.trailing_step, Some(0.0002));
        assert_eq!(rule1.trailing_activation, Some(1.5));
        let jpy_rules = recovered.load_trade_rules("USDJPY").unwrap();
        assert_eq!(jpy_rules.len(), 1);
        assert_eq!(jpy_rules[0].client_order_id, "cid-3");
        assert_eq!(jpy_rules[0].ticket, 4002);

        let mut expected_ids: Vec<String> = orders
            .iter()
            .map(|order| order.client_order_id.clone())
            .collect();
        expected_ids.sort();
        recovered.prune(&expected_ids).unwrap();
        drop(recovered);

        let reopened = WalOrderStore::open_with_config(path, no_compact_config()).unwrap();
        let mut recovered_ids: Vec<String> = reopened
            .load()
            .unwrap()
            .into_iter()
            .map(|order| order.client_order_id)
            .collect();
        recovered_ids.sort();
        assert_eq!(recovered_ids, expected_ids);
        assert_eq!(reopened.load_position_states().unwrap().len(), 2);
        assert_eq!(reopened.load_operations().unwrap().len(), 2);
        let rules_after = reopened.load_trade_rules("EURUSD").unwrap();
        assert_eq!(rules_after.len(), 1);
        assert!((rules_after[0].stop_loss - 1.0820).abs() < 1e-12);
        assert!(rules_after[0].trailing_activated);
        assert_eq!(reopened.load_trade_rules("USDJPY").unwrap().len(), 1);
    }

    #[test]
    fn wal_compaction_crash_child() {
        let Ok(dir) = env::var("MT5_WAL_CRASH_DIR") else {
            return;
        };
        let mode = env::var("MT5_WAL_CRASH_MODE").unwrap();
        let phase = env::var("MT5_WAL_CRASH_PHASE").unwrap();
        let point = phase_by_name(&phase);
        let path = wal_path(Path::new(&dir));

        seed_wal(&path);
        crash_injection::arm(point);

        match mode.as_str() {
            "auto_compact" => {
                let store = WalOrderStore::open_with_config(
                    &path,
                    WalConfig::default()
                        .with_max_entries(1)
                        .with_migrate_legacy_json(false),
                )
                .unwrap();
                let req = OrderRequest::buy("EURUSD", 0.75).price(1.0860);
                let order = TrackedOrder::new(&req, "cid-trigger");
                store.record_intent(&order).unwrap();
            }
            "prune" => {
                let store = WalOrderStore::open_with_config(&path, no_compact_config()).unwrap();
                store
                    .prune(&["cid-1".to_string(), "cid-3".to_string()])
                    .unwrap();
            }
            "save" => {
                let store = WalOrderStore::open_with_config(&path, no_compact_config()).unwrap();
                let req_a = OrderRequest::sell("EURUSD", 0.75).price(1.0900);
                let mut saved1 = TrackedOrder::new(&req_a, "cid-saved-1");
                saved1.state = OrderState::Filled;
                saved1.filled_volume = 0.75;
                saved1.remaining_volume = 0.0;
                saved1.order_ticket = 8001;
                saved1.deal_ticket = 8002;
                saved1.position_ticket = 8003;
                saved1.average_price = 1.0895;
                let req_b = OrderRequest::pending("GBPUSD", OrderType::SellLimit, 0.25, 1.2800);
                let saved2 = TrackedOrder::new(&req_b, "cid-saved-2");
                store.save(&[saved1, saved2]).unwrap();
            }
            other => panic!("unknown crash mode {other}"),
        }

        panic!("crash point {phase} in mode {mode} was not reached");
    }

    #[test]
    fn wal_compaction_crash_injection_recovers_at_every_boundary() {
        let exe = env::current_exe().unwrap();
        for mode in MODES {
            for (phase_name, phase) in PHASES {
                let dir = temp_wal_dir(&format!("{mode}_{phase_name}"));
                let path = wal_path(&dir);
                let output = Command::new(&exe)
                    .arg("--test-threads=1")
                    .arg("wal_compaction_crash_child")
                    .env("MT5_WAL_CRASH_DIR", &dir)
                    .env("MT5_WAL_CRASH_MODE", mode)
                    .env("MT5_WAL_CRASH_PHASE", phase_name)
                    .output()
                    .unwrap();
                assert_eq!(
                    output.status.code(),
                    Some(CRASH_EXIT_CODE),
                    "mode={mode} phase={phase_name} did not stop at failpoint\nstdout: {}\nstderr: {}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
                verify_artifacts(&path, phase);
                verify_recovered_state(&path, mode, phase);
                let _ = fs::remove_dir_all(&dir);
            }
        }
    }
}
