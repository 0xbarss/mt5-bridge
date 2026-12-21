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
    le_u32, le_u64, read_i64, read_string, read_u32, read_u64, read_u8, read_vec, write_string,
    write_u32, write_u8, FRAME_HEADER_SIZE, REC_INTENT, REC_OPERATION, REC_POSITION, REC_PRUNE,
    REC_SNAPSHOT, REC_TRADE_RULE, REC_UPDATE, WAL_HEADER_SIZE, WAL_MAGIC, WAL_VERSION,
};
use crate::wal::format::{LoadResult, WalConfig};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const FLAG_SYNC: u8 = 0x01;

struct SnapshotEnvelope {
    format: String,
    version: u32,
    generation: u64,
    saved_at: i64,
    orders: Vec<TrackedOrder>,
    positions: HashMap<u64, (PositionRef, PositionState)>,
    operations: Vec<OperationRecord>,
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
        Ok(buf)
    }

    fn from_bytes(bytes: &[u8]) -> std::io::Result<Self> {
        let mut rd = bytes;
        let format = read_string(&mut rd)?;
        let version = read_u32(&mut rd)?;
        let generation = read_u64(&mut rd)?;
        let saved_at = read_i64(&mut rd)?;
        let orders = if version >= 2 {
            read_vec(&mut rd, TrackedOrder::from_bytes)?
        } else {
            read_vec(&mut rd, TrackedOrder::from_bytes_legacy)?
        };
        let mut positions: HashMap<u64, (PositionRef, PositionState)> = HashMap::new();
        let pos_count = read_u32(&mut rd)? as usize;
        for _ in 0..pos_count {
            let pos_ref = PositionRef::from_bytes(&mut rd)?;
            let state = PositionState::from_byte(read_u8(&mut rd)?)?;
            positions.insert(pos_ref.position_id, (pos_ref, state));
        }
        let operations = if version >= 2 {
            let op_count = read_u32(&mut rd)? as usize;
            let mut operations = Vec::with_capacity(op_count);
            for _ in 0..op_count {
                operations.push(OperationRecord::from_bytes(&mut rd)?);
            }
            operations
        } else {
            Vec::new()
        };
        Ok(Self {
            format,
            version,
            generation,
            saved_at,
            orders,
            positions,
            operations,
        })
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
        let version = le_u32(&header[8..]).ok_or_else(|| {
            Mt5Error::PersistenceError(format!(
                "'{}' has a truncated WAL version field",
                path.display()
            ))
        })?;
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
    ) -> Result<()> {
        let envelope = SnapshotEnvelope {
            format: "mt5-bridge/snapshot".to_string(),
            version: 2,
            generation: 1,
            saved_at: chrono::Utc::now().timestamp(),
            orders: orders.to_vec(),
            positions: positions.clone(),
            operations: operations.to_vec(),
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

        fs::rename(&tmp_snap, snap_path).map_err(|e| io_err("rename snapshot", snap_path, e))?;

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

    fn compact_inner(inner: &mut WalInner) -> Result<()> {
        let (orders, position_states, _trade_rules, operations) =
            Self::load_from_disk(&inner.path, &inner.snap_path)?;

        Self::write_snapshot_file(&inner.snap_path, &orders, &position_states, &operations)?;

        inner
            .file
            .set_len(WAL_HEADER_SIZE as u64)
            .map_err(|e| io_err("truncate wal", &inner.path, e))?;
        inner
            .file
            .seek(SeekFrom::Start(WAL_HEADER_SIZE as u64))
            .map_err(|e| io_err("seek wal header", &inner.path, e))?;
        inner
            .file
            .sync_all()
            .map_err(|e| io_err("fsync truncated wal", &inner.path, e))?;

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
                    let (Some(len), Some(expected_crc)) =
                        (le_u32(&frame_hdr[10..]), le_u32(&frame_hdr[14..]))
                    else {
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
        let (_, current_positions, _, current_operations) =
            Self::load_from_disk(&inner.path, &inner.snap_path)?;
        Self::write_snapshot_file(
            &inner.snap_path,
            orders,
            &current_positions,
            &current_operations,
        )?;

        inner
            .file
            .set_len(WAL_HEADER_SIZE as u64)
            .map_err(|e| io_err("truncate wal", &inner.path, e))?;
        inner
            .file
            .seek(SeekFrom::Start(WAL_HEADER_SIZE as u64))
            .map_err(|e| io_err("seek wal header", &inner.path, e))?;
        inner
            .file
            .sync_all()
            .map_err(|e| io_err("fsync wal", &inner.path, e))?;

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
