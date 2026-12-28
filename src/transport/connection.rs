use crate::ffi::{
    EventType, Mt5Stats, PacketKind, ProtocolCmd, MT5_ERR_PIPE_DISCONNECTED, PROTOCOL_VERSION,
};
use crate::protocol::{read_frame, write_frame};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{split, AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot, watch, Mutex};
use tokio::task::JoinHandle;

use crate::error::{Mt5Error, Result};
#[cfg(windows)]
use crate::transport::named_pipe::connect_named_pipe;
#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};

/// Default bounded event channel capacity for the bulk (tick/book) lane.
pub const DEFAULT_EVENT_QUEUE_CAPACITY: usize = 8192;

/// Default bounded event channel capacity for the priority (trade/bar) lane.
///
/// Trade and bar events are safety-critical, so they get a dedicated queue that
/// tick floods cannot fill. The value matches the bulk lane for simplicity.
pub const DEFAULT_PRIORITY_EVENT_QUEUE_CAPACITY: usize = 8192;

fn env_timeout_secs(name: &str, fallback: u64) -> Duration {
    let secs = std::env::var(name)
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .filter(|&v| v > 0 && v <= 3600)
        .unwrap_or(fallback);
    Duration::from_secs(secs)
}

/// Current number of queued events for a bounded channel sender.
fn queue_depth(tx: &Option<mpsc::Sender<TransportEvent>>) -> u32 {
    tx.as_ref()
        .map(|tx| tx.max_capacity().saturating_sub(tx.capacity()) as u32)
        .unwrap_or(0)
}

/// Configuration for a single-terminal Named Pipe transport connection.
#[derive(Debug, Clone)]
pub struct ConnectionConfig {
    pub pipe_name: String,
    pub connect_retries: usize,
    pub connect_retry_delay: Duration,
    pub order_timeout: Duration,
    pub query_timeout: Duration,
    pub rates_timeout: Duration,
    /// Use the optional service command pipe when the EA advertises `CAP_SPLIT_PIPE`.
    pub split_pipe: bool,
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        let pipe_name = std::env::var("MT5_PIPE_NAME")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "mt5bridge".to_string());
        let split_pipe = std::env::var("MT5_SPLIT_PIPE")
            .map(|raw| {
                !matches!(
                    raw.trim().to_ascii_lowercase().as_str(),
                    "0" | "false" | "no" | "off"
                )
            })
            .unwrap_or(true);
        Self {
            pipe_name,
            connect_retries: 10,
            connect_retry_delay: Duration::from_millis(200),
            order_timeout: env_timeout_secs("MT5_ORDER_TIMEOUT_SEC", 20),
            query_timeout: env_timeout_secs("MT5_QUERY_TIMEOUT_SEC", 5),
            rates_timeout: env_timeout_secs("MT5_RATES_TIMEOUT_SEC", 60),
            split_pipe,
        }
    }
}

/// Outcome of a single request/response round-trip over the pipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestOutcome {
    Responded { status: i32, payload: Vec<u8> },
    NotConnected,
    SendFailed,
    UnknownExecution,
}

/// Asynchronous event frame pushed by the EA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportEvent {
    pub event_type: u16,
    pub request_id: u32,
    pub payload: Vec<u8>,
}

struct PendingEntry {
    cmd: u16,
    tx: oneshot::Sender<(i32, Vec<u8>)>,
}

struct ConnectionMetrics {
    start_time: Instant,
    requests_total: AtomicU64,
    tick_drops: AtomicU64,
    trade_drops: AtomicU64,
    book_drops: AtomicU64,
    bar_drops: AtomicU64,
    last_error: AtomicI32,
    orphans: AtomicU64,
    last_request_timings: std::sync::Mutex<(u64, u64, u64)>,
}

impl ConnectionMetrics {
    fn new() -> Self {
        Self {
            start_time: Instant::now(),
            requests_total: AtomicU64::new(0),
            tick_drops: AtomicU64::new(0),
            trade_drops: AtomicU64::new(0),
            book_drops: AtomicU64::new(0),
            bar_drops: AtomicU64::new(0),
            last_error: AtomicI32::new(0),
            orphans: AtomicU64::new(0),
            last_request_timings: std::sync::Mutex::new((0, 0, 0)),
        }
    }

    fn now_us(&self) -> u64 {
        self.start_time.elapsed().as_micros() as u64
    }
}

struct ConnectionShared {
    trace_conn_id: u64,
    alive: AtomicBool,
    next_req_id: AtomicU32,
    pending: Mutex<HashMap<u32, PendingEntry>>,
    metrics: ConnectionMetrics,
}

/// Named auto-reset Win32 event signalled after each request write.
#[cfg(windows)]
struct WakeEvent {
    handle: HANDLE,
}

#[cfg(windows)]
impl WakeEvent {
    fn open(name: &str) -> Result<Self> {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let handle = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, wide.as_ptr()) };
        if handle.is_null() {
            let code = unsafe { GetLastError() };
            return Err(crate::error::Mt5Error::Other(format!(
                "failed to open wake event '{name}' (Win32 error {code})"
            )));
        }
        Ok(Self { handle })
    }

    fn signal(&self) {
        unsafe {
            SetEvent(self.handle);
        }
    }
}

#[cfg(windows)]
impl Drop for WakeEvent {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(windows)]
unsafe impl Send for WakeEvent {}
#[cfg(windows)]
unsafe impl Sync for WakeEvent {}

/// Full-duplex multiplexed Named Pipe connection for a single MT5 terminal.
pub struct PipeConnection {
    writer: Mutex<Box<dyn AsyncWrite + Send + Unpin>>,
    shared: Arc<ConnectionShared>,
    reader_task: Mutex<Option<JoinHandle<()>>>,
    config: ConnectionConfig,
    /// Optional wake event signalled after each successful request write.
    #[cfg(windows)]
    wake_event: Option<WakeEvent>,
    /// Bulk lane sender (ticks and book updates), kept for queue-depth stats.
    event_tx: Option<mpsc::Sender<TransportEvent>>,
    /// Priority lane sender (trade and bar events), kept for queue-depth stats.
    priority_tx: Option<mpsc::Sender<TransportEvent>>,
    /// Flips to `true` when the reader task or local shutdown closes the pipe.
    closed_tx: watch::Sender<bool>,
}

#[cfg(windows)]
impl PipeConnection {
    /// Connect to a Windows Named Pipe server and start the background reader task.
    ///
    /// Events are delivered over a single bulk lane. Use
    /// [`connect_with_priority`](Self::connect_with_priority) to route trade and
    /// bar events to a separate, tick-flood-proof lane.
    pub async fn connect(
        config: ConnectionConfig,
        event_tx: Option<mpsc::Sender<TransportEvent>>,
    ) -> Result<Self> {
        Self::connect_with_priority(config, event_tx, None).await
    }

    /// Connect to a Windows Named Pipe server with separate bulk and priority lanes.
    pub async fn connect_with_priority(
        config: ConnectionConfig,
        event_tx: Option<mpsc::Sender<TransportEvent>>,
        priority_tx: Option<mpsc::Sender<TransportEvent>>,
    ) -> Result<Self> {
        Self::connect_with_priority_and_wake(config, event_tx, priority_tx, None).await
    }

    /// Connect to a Windows Named Pipe server and open an optional named wake
    /// event that is signalled after every successful request write.
    pub async fn connect_with_priority_and_wake(
        config: ConnectionConfig,
        event_tx: Option<mpsc::Sender<TransportEvent>>,
        priority_tx: Option<mpsc::Sender<TransportEvent>>,
        wake_event_name: Option<&str>,
    ) -> Result<Self> {
        let client = connect_named_pipe(
            &config.pipe_name,
            config.connect_retries,
            config.connect_retry_delay,
        )
        .await?;
        let wake_event = match wake_event_name {
            Some(name) => Some(WakeEvent::open(name)?),
            None => None,
        };
        Ok(Self::from_stream_with_priority_and_wake(
            client,
            config,
            event_tx,
            priority_tx,
            wake_event,
        ))
    }
}

impl PipeConnection {
    /// Wrap an already-connected async stream and spawn its reader task.
    ///
    /// Events are delivered over a single bulk lane.
    pub fn from_stream<S: AsyncRead + AsyncWrite + Send + Unpin + 'static>(
        stream: S,
        config: ConnectionConfig,
        event_tx: Option<mpsc::Sender<TransportEvent>>,
    ) -> Self {
        Self::from_stream_with_priority(stream, config, event_tx, None)
    }

    /// Wrap an already-connected async stream with separate bulk and priority lanes.
    pub fn from_stream_with_priority<S: AsyncRead + AsyncWrite + Send + Unpin + 'static>(
        stream: S,
        config: ConnectionConfig,
        event_tx: Option<mpsc::Sender<TransportEvent>>,
        priority_tx: Option<mpsc::Sender<TransportEvent>>,
    ) -> Self {
        Self::from_stream_with_priority_and_wake(
            stream,
            config,
            event_tx,
            priority_tx,
            #[cfg(windows)]
            None,
        )
    }

    fn from_stream_with_priority_and_wake<S: AsyncRead + AsyncWrite + Send + Unpin + 'static>(
        stream: S,
        config: ConnectionConfig,
        event_tx: Option<mpsc::Sender<TransportEvent>>,
        priority_tx: Option<mpsc::Sender<TransportEvent>>,
        #[cfg(windows)] wake_event: Option<WakeEvent>,
    ) -> Self {
        let depth_event_tx = event_tx.clone();
        let depth_priority_tx = priority_tx.clone();
        let (mut reader, writer) = split(stream);
        static NEXT_CONN_ID: AtomicU64 = AtomicU64::new(1);
        let shared = Arc::new(ConnectionShared {
            trace_conn_id: NEXT_CONN_ID.fetch_add(1, Ordering::Relaxed),
            alive: AtomicBool::new(true),
            next_req_id: AtomicU32::new(1),
            pending: Mutex::new(HashMap::new()),
            metrics: ConnectionMetrics::new(),
        });

        let task_shared = Arc::clone(&shared);
        let (closed_tx, _closed_rx) = watch::channel(false);
        let task_closed_tx = closed_tx.clone();
        let reader_task = tokio::spawn(async move {
            while task_shared.alive.load(Ordering::Acquire) {
                let frame = match read_frame(&mut reader).await {
                    Ok(frame) => frame,
                    Err(_) => break,
                };
                crate::latency_trace::record(
                    crate::latency_trace::TracePoint::T9FrameRead,
                    task_shared.trace_conn_id,
                    frame.header.request_id,
                );

                let kind = frame.header.kind;
                let id = frame.header.id;
                let status = frame.header.status;
                let request_id = frame.header.request_id;
                if kind == PacketKind::Response as u8 {
                    let entry = {
                        let mut guard = task_shared.pending.lock().await;
                        match guard.get(&request_id) {
                            Some(e) if e.cmd == id => guard.remove(&request_id),
                            _ => None,
                        }
                    };
                    if let Some(entry) = entry {
                        let _ = entry.tx.send((status, frame.payload));
                    } else {
                        task_shared.metrics.orphans.fetch_add(1, Ordering::Relaxed);
                    }
                } else if kind == PacketKind::Event as u8 {
                    // Trade and bar events use the priority lane so a tick flood
                    // cannot evict them. Everything else uses the bulk lane.
                    let is_priority = id == EventType::Trade as u16 || id == EventType::Bar as u16;
                    let tx = if is_priority {
                        priority_tx.as_ref().or(event_tx.as_ref())
                    } else {
                        event_tx.as_ref()
                    };
                    if let Some(tx) = tx {
                        let ev = TransportEvent {
                            event_type: id,
                            request_id,
                            payload: frame.payload,
                        };
                        if tx.try_send(ev).is_err() {
                            #[cfg(feature = "metrics")]
                            crate::telemetry::inc_drops_total();
                            match id {
                                x if x == EventType::Tick as u16 => {
                                    task_shared
                                        .metrics
                                        .tick_drops
                                        .fetch_add(1, Ordering::Relaxed);
                                }
                                x if x == EventType::Trade as u16 => {
                                    task_shared
                                        .metrics
                                        .trade_drops
                                        .fetch_add(1, Ordering::Relaxed);
                                }
                                x if x == EventType::Book as u16 => {
                                    task_shared
                                        .metrics
                                        .book_drops
                                        .fetch_add(1, Ordering::Relaxed);
                                }
                                x if x == EventType::Bar as u16 => {
                                    task_shared
                                        .metrics
                                        .bar_drops
                                        .fetch_add(1, Ordering::Relaxed);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }

            task_shared.alive.store(false, Ordering::Release);
            {
                let mut guard = task_shared.pending.lock().await;
                guard.clear();
            }
            let _ = task_closed_tx.send(true);
        });

        Self {
            writer: Mutex::new(Box::new(writer)),
            shared,
            reader_task: Mutex::new(Some(reader_task)),
            config,
            #[cfg(windows)]
            wake_event,
            event_tx: depth_event_tx,
            priority_tx: depth_priority_tx,
            closed_tx,
        }
    }

    pub fn config(&self) -> &ConnectionConfig {
        &self.config
    }

    pub fn is_alive(&self) -> bool {
        self.shared.alive.load(Ordering::Acquire)
    }

    /// Watch receiver that becomes `true` when the connection's reader task exits
    /// (remote EOF/error) or local shutdown terminates the pipe.
    pub fn closed_signal(&self) -> watch::Receiver<bool> {
        self.closed_tx.subscribe()
    }

    #[cfg(test)]
    async fn pending_len(&self) -> usize {
        self.shared.pending.lock().await.len()
    }

    pub fn orphan_count(&self) -> u64 {
        self.shared.metrics.orphans.load(Ordering::Relaxed)
    }

    pub fn last_request_timings(&self) -> (u64, u64, u64) {
        *self
            .shared
            .metrics
            .last_request_timings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub fn stats(&self) -> Mt5Stats {
        // Bulk lane carries ticks and book updates; priority lane carries
        // trade and bar events.
        let tick_queue_depth = queue_depth(&self.event_tx);
        let trade_queue_depth = queue_depth(&self.priority_tx);
        #[cfg(feature = "metrics")]
        crate::telemetry::set_queue_depth(
            u64::from(tick_queue_depth) + u64::from(trade_queue_depth),
        );
        Mt5Stats {
            uptime_secs: self.shared.metrics.start_time.elapsed().as_secs(),
            requests_total: self.shared.metrics.requests_total.load(Ordering::Relaxed),
            tick_drops: self.shared.metrics.tick_drops.load(Ordering::Relaxed),
            trade_drops: self.shared.metrics.trade_drops.load(Ordering::Relaxed),
            book_drops: self.shared.metrics.book_drops.load(Ordering::Relaxed),
            bar_drops: self.shared.metrics.bar_drops.load(Ordering::Relaxed),
            tick_queue_depth,
            trade_queue_depth,
            last_error: self.shared.metrics.last_error.load(Ordering::Relaxed),
            protocol: PROTOCOL_VERSION,
        }
    }

    /// Terminate the connection and abort any in-flight request waiters.
    pub async fn kill(&self) {
        self.shared.alive.store(false, Ordering::Release);
        {
            let mut guard = self.shared.pending.lock().await;
            guard.clear();
        }
        if let Some(handle) = self.reader_task.lock().await.take() {
            handle.abort();
        }
        let _ = self.closed_tx.send(true);
    }

    /// Send a request frame and await its correlated response within `timeout`.
    pub async fn request(
        &self,
        cmd: ProtocolCmd,
        payload: &[u8],
        timeout: Duration,
    ) -> RequestOutcome {
        if !self.is_alive() {
            self.shared
                .metrics
                .last_error
                .store(MT5_ERR_PIPE_DISCONNECTED, Ordering::Relaxed);
            return RequestOutcome::NotConnected;
        }

        self.shared
            .metrics
            .requests_total
            .fetch_add(1, Ordering::Relaxed);

        let mut req_id = self.shared.next_req_id.fetch_add(1, Ordering::Relaxed);
        if req_id == 0 {
            req_id = self.shared.next_req_id.fetch_add(1, Ordering::Relaxed);
        }

        let (tx, rx) = oneshot::channel();
        {
            let mut guard = self.shared.pending.lock().await;
            if !self.is_alive() {
                return RequestOutcome::NotConnected;
            }
            guard.insert(
                req_id,
                PendingEntry {
                    cmd: cmd as u16,
                    tx,
                },
            );
        }

        let deadline = tokio::time::Instant::now() + timeout;

        enum WriteStatus {
            Ok,
            Error,
            TimedOut,
        }

        let (write_status, write_start_us, write_end_us) = {
            let Ok(mut writer) = tokio::time::timeout_at(deadline, self.writer.lock()).await else {
                let mut guard = self.shared.pending.lock().await;
                guard.remove(&req_id);
                return RequestOutcome::SendFailed;
            };
            if !self.is_alive() {
                let mut guard = self.shared.pending.lock().await;
                guard.remove(&req_id);
                return RequestOutcome::NotConnected;
            }
            let write_start_us = self.shared.metrics.now_us();
            let res = tokio::time::timeout_at(
                deadline,
                write_frame(
                    &mut *writer,
                    PacketKind::Request,
                    cmd as u16,
                    0,
                    req_id,
                    payload,
                ),
            )
            .await;
            let write_end_us = self.shared.metrics.now_us();
            let status = match res {
                Ok(Ok(())) => {
                    crate::latency_trace::record(
                        crate::latency_trace::TracePoint::T2PipeWriteDone,
                        self.shared.trace_conn_id,
                        req_id,
                    );
                    #[cfg(windows)]
                    if let Some(ev) = &self.wake_event {
                        ev.signal();
                    }
                    WriteStatus::Ok
                }
                Ok(Err(_)) => WriteStatus::Error,
                Err(_) => WriteStatus::TimedOut,
            };
            (status, write_start_us, write_end_us)
        };

        match write_status {
            WriteStatus::Ok => {
                #[cfg(feature = "metrics")]
                crate::telemetry::inc_requests_total();
            }
            WriteStatus::Error => {
                self.kill().await;
                let mut guard = self.shared.pending.lock().await;
                guard.remove(&req_id);
                return RequestOutcome::SendFailed;
            }
            WriteStatus::TimedOut => {
                self.kill().await;
                let mut guard = self.shared.pending.lock().await;
                guard.remove(&req_id);
                return RequestOutcome::UnknownExecution;
            }
        }

        let outcome = match tokio::time::timeout_at(deadline, rx).await {
            Ok(Ok((status, data))) => {
                let response_at_us = self.shared.metrics.now_us();
                *self
                    .shared
                    .metrics
                    .last_request_timings
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) =
                    (write_start_us, write_end_us, response_at_us);
                #[cfg(feature = "metrics")]
                crate::telemetry::record_request_latency_us(
                    response_at_us.saturating_sub(write_start_us),
                );
                if status < 0 {
                    self.shared
                        .metrics
                        .last_error
                        .store(status, Ordering::Relaxed);
                }
                RequestOutcome::Responded {
                    status,
                    payload: data,
                }
            }
            Ok(Err(_)) | Err(_) => {
                let mut guard = self.shared.pending.lock().await;
                guard.remove(&req_id);
                RequestOutcome::UnknownExecution
            }
        };

        crate::latency_trace::record(
            crate::latency_trace::TracePoint::T10CallerResumed,
            self.shared.trace_conn_id,
            req_id,
        );
        outcome
    }

    /// Send a request frame without awaiting a correlated response.
    ///
    /// Allocates a pipe `request_id`, writes the frame, and returns the id.
    /// No `PendingEntry` is recorded, so any reply from the peer is treated
    /// as an orphan by the reader task. The caller correlates the outcome
    /// out of band (for example through the trade-event stream).
    pub async fn send_request_nowait(
        &self,
        cmd: ProtocolCmd,
        status: i32,
        payload: &[u8],
    ) -> Result<u32> {
        if !self.is_alive() {
            self.shared
                .metrics
                .last_error
                .store(MT5_ERR_PIPE_DISCONNECTED, Ordering::Relaxed);
            return Err(Mt5Error::TransmissionFailed(
                "Bridge pipe is disconnected".to_string(),
            ));
        }

        self.shared
            .metrics
            .requests_total
            .fetch_add(1, Ordering::Relaxed);

        let mut req_id = self.shared.next_req_id.fetch_add(1, Ordering::Relaxed);
        if req_id == 0 {
            req_id = self.shared.next_req_id.fetch_add(1, Ordering::Relaxed);
        }

        let deadline = tokio::time::Instant::now() + self.config.order_timeout;

        let mut writer = match tokio::time::timeout_at(deadline, self.writer.lock()).await {
            Ok(guard) => guard,
            Err(_) => {
                return Err(Mt5Error::TransmissionFailed(format!(
                    "Timed out waiting for pipe writer before sending {cmd:?}"
                )))
            }
        };
        if !self.is_alive() {
            return Err(Mt5Error::TransmissionFailed(
                "Bridge pipe is disconnected".to_string(),
            ));
        }

        let write_result = match tokio::time::timeout_at(
            deadline,
            write_frame(
                &mut *writer,
                PacketKind::Request,
                cmd as u16,
                status,
                req_id,
                payload,
            ),
        )
        .await
        {
            Ok(result) => result,
            Err(_) => Err(Mt5Error::Timeout {
                operation: format!("write {cmd:?} request frame"),
            }),
        };
        drop(writer);

        if let Err(err) = write_result {
            self.kill().await;
            return Err(err);
        }

        #[cfg(feature = "metrics")]
        crate::telemetry::inc_requests_total();

        #[cfg(windows)]
        if let Some(ev) = &self.wake_event {
            ev.signal();
        }

        Ok(req_id)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;
    use crate::ffi::PIPE_FLAG_ORDER_ASYNC;
    use crate::protocol::{read_frame, write_frame};

    #[tokio::test]
    async fn request_response_and_orphan_and_event_dispatch() {
        let (client_stream, mut server_stream) = tokio::io::duplex(8192);
        let (ev_tx, mut ev_rx) = mpsc::channel(DEFAULT_EVENT_QUEUE_CAPACITY);
        let conn =
            PipeConnection::from_stream(client_stream, ConnectionConfig::default(), Some(ev_tx));

        let server_task = tokio::spawn(async move {
            let req = read_frame(&mut server_stream).await.unwrap();
            let req_id = req.header.request_id;
            let cmd_id = req.header.id;

            // Push an async event before the response
            write_frame(
                &mut server_stream,
                PacketKind::Event,
                EventType::Tick as u16,
                0,
                0,
                b"tick_payload",
            )
            .await
            .unwrap();

            // Push an orphan response with an unmatched request_id
            write_frame(
                &mut server_stream,
                PacketKind::Response,
                cmd_id,
                1,
                999_999,
                b"orphan",
            )
            .await
            .unwrap();

            // Push the matching response
            write_frame(
                &mut server_stream,
                PacketKind::Response,
                cmd_id,
                1,
                req_id,
                b"pong",
            )
            .await
            .unwrap();
        });

        #[cfg(feature = "metrics")]
        let (requests_before, samples_before) = (
            crate::telemetry::requests_total().unwrap().get(),
            crate::telemetry::request_latency_histogram()
                .unwrap()
                .get_sample_count(),
        );

        let out = conn
            .request(ProtocolCmd::Ping, &[], Duration::from_secs(2))
            .await;
        assert_eq!(
            out,
            RequestOutcome::Responded {
                status: 1,
                payload: b"pong".to_vec()
            }
        );

        #[cfg(feature = "metrics")]
        {
            assert!(crate::telemetry::requests_total().unwrap().get() > requests_before);
            assert!(
                crate::telemetry::request_latency_histogram()
                    .unwrap()
                    .get_sample_count()
                    > samples_before
            );
        }

        let ev = ev_rx.recv().await.unwrap();
        assert_eq!(ev.event_type, EventType::Tick as u16);
        assert_eq!(ev.payload, b"tick_payload");
        assert_eq!(conn.orphan_count(), 1);

        server_task.await.unwrap();
        conn.kill().await;
        assert!(!conn.is_alive());
    }

    #[tokio::test]
    async fn abrupt_disconnect_returns_unknown_execution() {
        let (client_stream, mut server_stream) = tokio::io::duplex(4096);
        let conn = PipeConnection::from_stream(client_stream, ConnectionConfig::default(), None);

        let server_task = tokio::spawn(async move {
            let _req = read_frame(&mut server_stream).await.unwrap();
            drop(server_stream);
        });

        let out = conn
            .request(ProtocolCmd::OrderSend, b"order", Duration::from_secs(2))
            .await;
        assert_eq!(out, RequestOutcome::UnknownExecution);
        server_task.await.unwrap();
    }

    #[tokio::test]
    async fn send_request_nowait_writes_frame_and_returns_id_without_pending() {
        let (client_stream, mut server_stream) = tokio::io::duplex(4096);
        let conn = PipeConnection::from_stream(client_stream, ConnectionConfig::default(), None);

        let server_task = tokio::spawn(async move {
            let req = read_frame(&mut server_stream).await.unwrap();
            assert_eq!(req.header.kind, PacketKind::Request as u8);
            let id = req.header.id;
            let status = req.header.status;
            assert_eq!(id, ProtocolCmd::OrderSend as u16);
            assert_eq!(status, PIPE_FLAG_ORDER_ASYNC);
            assert_eq!(req.payload, b"order");
            req.header.request_id
        });

        #[cfg(feature = "metrics")]
        let requests_before = crate::telemetry::requests_total().unwrap().get();

        let req_id = conn
            .send_request_nowait(ProtocolCmd::OrderSend, PIPE_FLAG_ORDER_ASYNC, b"order")
            .await
            .unwrap();
        assert_ne!(req_id, 0);

        #[cfg(feature = "metrics")]
        assert!(crate::telemetry::requests_total().unwrap().get() > requests_before);
        let server_id = server_task.await.unwrap();
        assert_eq!(server_id, req_id);
        // No PendingEntry is recorded, so nothing is awaiting a reply.
        assert_eq!(conn.orphan_count(), 0);

        conn.kill().await;
        assert!(!conn.is_alive());
    }

    #[tokio::test]
    async fn send_request_nowait_times_out_on_stalled_pipe_and_kills_connection() {
        let (client_stream, _server_stream) = tokio::io::duplex(16);
        let config = ConnectionConfig {
            order_timeout: Duration::from_millis(50),
            ..ConnectionConfig::default()
        };
        let conn = PipeConnection::from_stream(client_stream, config, None);

        let payload = vec![0xABu8; 256];
        let err = conn
            .send_request_nowait(ProtocolCmd::OrderSend, PIPE_FLAG_ORDER_ASYNC, &payload)
            .await
            .unwrap_err();
        assert!(
            matches!(err, Mt5Error::Timeout { .. }),
            "expected Timeout, got {err:?}"
        );
        assert!(!conn.is_alive());
    }

    #[tokio::test]
    async fn send_request_nowait_writer_lock_timeout_returns_transmission_failed() {
        let (client_stream, _server_stream) = tokio::io::duplex(1024);
        let config = ConnectionConfig {
            order_timeout: Duration::from_millis(30),
            ..ConnectionConfig::default()
        };
        let conn = PipeConnection::from_stream(client_stream, config, None);

        let _held_lock = conn.writer.lock().await;
        let err = conn
            .send_request_nowait(ProtocolCmd::OrderSend, PIPE_FLAG_ORDER_ASYNC, b"order")
            .await
            .unwrap_err();
        assert!(
            matches!(err, Mt5Error::TransmissionFailed(_)),
            "expected TransmissionFailed, got {err:?}"
        );
    }

    #[tokio::test]
    async fn timeout_clears_pending_entry_and_late_response_counts_as_orphan() {
        let (client_stream, mut server_stream) = tokio::io::duplex(8192);
        let conn = PipeConnection::from_stream(client_stream, ConnectionConfig::default(), None);

        let server_task = tokio::spawn(async move {
            let first = read_frame(&mut server_stream).await.unwrap();
            let first_id = first.header.request_id;
            let first_cmd = first.header.id;

            // Wait longer than the client's 25ms timeout before sending the late reply.
            tokio::time::sleep(Duration::from_millis(80)).await;
            write_frame(
                &mut server_stream,
                PacketKind::Response,
                first_cmd,
                1,
                first_id,
                b"late",
            )
            .await
            .unwrap();

            // Answer a subsequent Ping so we know the reader processed the late reply first.
            let ping = read_frame(&mut server_stream).await.unwrap();
            write_frame(
                &mut server_stream,
                PacketKind::Response,
                ping.header.id,
                1,
                ping.header.request_id,
                b"ok",
            )
            .await
            .unwrap();
        });

        let out = conn
            .request(ProtocolCmd::Ping, &[], Duration::from_millis(25))
            .await;
        assert_eq!(out, RequestOutcome::UnknownExecution);
        assert_eq!(conn.pending_len().await, 0);

        tokio::time::sleep(Duration::from_millis(100)).await;
        let ping_out = conn
            .request(ProtocolCmd::Ping, &[], Duration::from_secs(2))
            .await;
        assert_eq!(
            ping_out,
            RequestOutcome::Responded {
                status: 1,
                payload: b"ok".to_vec(),
            }
        );
        assert_eq!(conn.orphan_count(), 1);
        assert_eq!(conn.pending_len().await, 0);

        server_task.await.unwrap();
        conn.kill().await;
    }

    #[tokio::test]
    async fn event_queue_overflow_increments_drop_metrics() {
        let (client_stream, mut server_stream) = tokio::io::duplex(8192);
        let (ev_tx, mut ev_rx) = mpsc::channel(1);
        let conn =
            PipeConnection::from_stream(client_stream, ConnectionConfig::default(), Some(ev_tx));

        #[cfg(feature = "metrics")]
        let drops_before = crate::telemetry::drops_total().unwrap().get();

        let server_task = tokio::spawn(async move {
            let req = read_frame(&mut server_stream).await.unwrap();

            // 1st Tick fits in capacity-1 queue; 2nd & 3rd Ticks and Trade overflow.
            for _ in 0..3 {
                write_frame(
                    &mut server_stream,
                    PacketKind::Event,
                    EventType::Tick as u16,
                    0,
                    0,
                    b"t",
                )
                .await
                .unwrap();
            }
            write_frame(
                &mut server_stream,
                PacketKind::Event,
                EventType::Trade as u16,
                0,
                0,
                b"tr",
            )
            .await
            .unwrap();

            write_frame(
                &mut server_stream,
                PacketKind::Response,
                req.header.id,
                1,
                req.header.request_id,
                b"done",
            )
            .await
            .unwrap();
        });

        let out = conn
            .request(ProtocolCmd::Ping, &[], Duration::from_secs(2))
            .await;
        assert_eq!(
            out,
            RequestOutcome::Responded {
                status: 1,
                payload: b"done".to_vec(),
            }
        );

        let stats = conn.stats();
        let tick_drops = stats.tick_drops;
        let trade_drops = stats.trade_drops;
        assert_eq!(tick_drops, 2);
        assert_eq!(trade_drops, 1);
        #[cfg(feature = "metrics")]
        assert!(crate::telemetry::drops_total().unwrap().get() >= drops_before + 3);
        assert!(ev_rx.recv().await.is_some());

        server_task.await.unwrap();
        conn.kill().await;
    }

    #[tokio::test]
    async fn unknown_packet_kind_and_mismatched_cmd_response_are_handled_safely() {
        let (client_stream, mut server_stream) = tokio::io::duplex(8192);
        let conn = PipeConnection::from_stream(client_stream, ConnectionConfig::default(), None);
        let (done_tx, done_rx) = oneshot::channel::<()>();

        let server_task = tokio::spawn(async move {
            let req = read_frame(&mut server_stream).await.unwrap();
            let req_id = req.header.request_id;
            let cmd_id = req.header.id;

            // Unknown packet kind 0xFF must be ignored without killing the reader.
            let mut bad_frame = Vec::new();
            bad_frame.extend_from_slice(&3u32.to_le_bytes());
            bad_frame.push(0xFF);
            bad_frame.push(0);
            bad_frame.extend_from_slice(&cmd_id.to_le_bytes());
            bad_frame.extend_from_slice(&1i32.to_le_bytes());
            bad_frame.extend_from_slice(&req_id.to_le_bytes());
            bad_frame.extend_from_slice(b"bad");
            tokio::io::AsyncWriteExt::write_all(&mut server_stream, &bad_frame)
                .await
                .unwrap();

            // Matching request_id but wrong command ID must count as orphan, not resolve request.
            write_frame(
                &mut server_stream,
                PacketKind::Response,
                ProtocolCmd::Account as u16,
                1,
                req_id,
                b"wrong_cmd",
            )
            .await
            .unwrap();

            write_frame(
                &mut server_stream,
                PacketKind::Response,
                cmd_id,
                1,
                req_id,
                b"right_cmd",
            )
            .await
            .unwrap();
            let _ = done_rx.await;
        });

        let out = conn
            .request(ProtocolCmd::Ping, &[], Duration::from_secs(2))
            .await;
        assert_eq!(
            out,
            RequestOutcome::Responded {
                status: 1,
                payload: b"right_cmd".to_vec(),
            }
        );
        assert_eq!(conn.orphan_count(), 1);
        assert!(conn.is_alive());

        let _ = done_tx.send(());
        server_task.await.unwrap();
        conn.kill().await;
    }

    #[tokio::test]
    async fn concurrent_requests_correlate_out_of_order_without_interleaving() {
        let (client_stream, mut server_stream) = tokio::io::duplex(16 * 1024);
        let conn = Arc::new(PipeConnection::from_stream(
            client_stream,
            ConnectionConfig::default(),
            None,
        ));

        let server_task = tokio::spawn(async move {
            let f1 = read_frame(&mut server_stream).await.unwrap();
            let f2 = read_frame(&mut server_stream).await.unwrap();
            let id1 = f1.header.request_id;
            let id2 = f2.header.request_id;
            assert_ne!(id1, id2);

            // Reply to f2 before f1.
            write_frame(
                &mut server_stream,
                PacketKind::Response,
                f2.header.id,
                1,
                f2.header.request_id,
                &f2.payload,
            )
            .await
            .unwrap();
            write_frame(
                &mut server_stream,
                PacketKind::Response,
                f1.header.id,
                1,
                f1.header.request_id,
                &f1.payload,
            )
            .await
            .unwrap();
        });

        let c1 = Arc::clone(&conn);
        let c2 = Arc::clone(&conn);
        let (r1, r2) = tokio::join!(
            c1.request(ProtocolCmd::Ping, b"first", Duration::from_secs(2)),
            c2.request(ProtocolCmd::Ping, b"second", Duration::from_secs(2)),
        );
        assert_eq!(
            r1,
            RequestOutcome::Responded {
                status: 1,
                payload: b"first".to_vec(),
            }
        );
        assert_eq!(
            r2,
            RequestOutcome::Responded {
                status: 1,
                payload: b"second".to_vec(),
            }
        );

        server_task.await.unwrap();
        conn.kill().await;
    }

    #[tokio::test]
    async fn request_write_timeout_kills_connection_and_returns_unknown_execution() {
        // Tiny duplex buffer (16 bytes) with no reader causes write_frame to stall.
        let (client_stream, _server_stream) = tokio::io::duplex(16);
        let conn = PipeConnection::from_stream(client_stream, ConnectionConfig::default(), None);

        let payload = vec![0xABu8; 256];
        let out = conn
            .request(ProtocolCmd::OrderSend, &payload, Duration::from_millis(50))
            .await;
        assert_eq!(out, RequestOutcome::UnknownExecution);
        assert!(!conn.is_alive());
    }

    #[tokio::test]
    async fn request_writer_lock_timeout_returns_send_failed_without_killing() {
        let (client_stream, _server_stream) = tokio::io::duplex(1024);
        let conn = PipeConnection::from_stream(client_stream, ConnectionConfig::default(), None);

        let _held_lock = conn.writer.lock().await;
        let out = conn
            .request(ProtocolCmd::Ping, &[], Duration::from_millis(30))
            .await;
        assert_eq!(out, RequestOutcome::SendFailed);
        assert!(conn.is_alive());
    }
}
