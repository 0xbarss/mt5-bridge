use crate::error::{mt5_retcode_description, Mt5Error, Result};
use crate::ffi::*;
use crate::market::calendar::parse_calendar_events;
use crate::protocol::{PayloadReader, PayloadWriter};
use crate::transport::{ConnectionConfig, PipeConnection, RequestOutcome, TransportRuntime};
use crate::transport::{
    TransportEvent, DEFAULT_EVENT_QUEUE_CAPACITY, DEFAULT_PRIORITY_EVENT_QUEUE_CAPACITY,
};
use crate::types::*;
use crate::CalendarEvent;
use std::mem::size_of;
use std::os::raw::c_int;
use std::ptr::read_unaligned;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{broadcast, mpsc, watch};
use tracing::debug;

const QUERY_LIST_CAPACITY: usize = 4096;
/// Max deals per page — keeps each response frame under Wine's ~64KB pipe buffer
/// (~280 deals @ 204 B/deal).
const DEAL_LIST_CAPACITY: usize = 280;
const CONTROL_TIMEOUT: Duration = Duration::from_secs(5);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);

/// Authentication credentials for the `CMD_INIT` handshake.
pub(crate) struct DirectAuth<'a> {
    pub(crate) login: i64,
    pub(crate) password: &'a str,
    pub(crate) server: &'a str,
}

/// Direct Named Pipe transport backend for [`super::client::Mt5Client`].
pub(crate) struct DirectClient {
    runtime: TransportRuntime,
    conn: Arc<PipeConnection>,
    /// Optional service command-pipe connection negotiated during the handshake.
    cmd_conn: Option<Arc<PipeConnection>>,
    #[cfg(windows)]
    event_tx: mpsc::Sender<TransportEvent>,
    #[cfg(windows)]
    priority_tx: mpsc::Sender<TransportEvent>,
    capabilities: AtomicU32,
    event_callback: Arc<Mutex<Option<Mt5EventCallback>>>,
    raw_event_rx: Arc<tokio::sync::Mutex<mpsc::Receiver<TransportEvent>>>,
    raw_priority_rx: Arc<tokio::sync::Mutex<mpsc::Receiver<TransportEvent>>>,
    raw_drops: Arc<AtomicU64>,
}

enum TradeOp<'a> {
    Send {
        symbol: &'a str,
        client_order_id: Option<&'a str>,
    },
    Close {
        ticket: u64,
    },
    Modify {
        ticket: u64,
    },
}

fn note_raw_drop(raw_drops: &AtomicU64) {
    raw_drops.fetch_add(1, Ordering::Relaxed);
    #[cfg(feature = "metrics")]
    crate::telemetry::inc_drops_total();
}

fn command_pipe_handles(cmd: ProtocolCmd) -> bool {
    !matches!(
        cmd,
        ProtocolCmd::Init
            | ProtocolCmd::Shutdown
            | ProtocolCmd::SubscribeTicks
            | ProtocolCmd::UnsubscribeTicks
            | ProtocolCmd::SubscribeTrade
            | ProtocolCmd::UnsubscribeTrade
            | ProtocolCmd::SubscribeBook
            | ProtocolCmd::UnsubscribeBook
            | ProtocolCmd::SubscribeBars
            | ProtocolCmd::UnsubscribeBars
            | ProtocolCmd::Stats
            | ProtocolCmd::TerminalInfo
            | ProtocolCmd::Version
    )
}

fn perform_handshake(
    conn: &Arc<PipeConnection>,
    auth: &DirectAuth<'_>,
    auth_token: &str,
    runtime: &TransportRuntime,
) -> Result<u32> {
    let mut writer = PayloadWriter::new();
    writer.push_i64(auth.login);
    writer.push_str(auth_token);
    writer.push_str(auth.server);
    writer.push_u32(PROTOCOL_VERSION);
    let payload = writer.into_bytes();

    let conn = Arc::clone(conn);
    let outcome = runtime
        .block_on(async move {
            conn.request(ProtocolCmd::Init, &payload, CONTROL_TIMEOUT)
                .await
        })
        .unwrap_or(RequestOutcome::UnknownExecution);
    match outcome {
        RequestOutcome::Responded { status: 1, payload } => {
            if payload.len() < 8 {
                return Err(Mt5Error::InitFailed(-1));
            }
            let capabilities = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
            let server_protocol =
                u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]);
            if server_protocol != PROTOCOL_VERSION {
                return Err(Mt5Error::InitFailed(-1));
            }
            if (capabilities & CAP_KILL_SWITCH) == 0 {
                return Err(Mt5Error::InitFailed(-1));
            }
            Ok(capabilities)
        }
        RequestOutcome::Responded { status, .. } => Err(Mt5Error::InitFailed(status)),
        _ => Err(Mt5Error::InitFailed(0)),
    }
}

impl DirectClient {
    #[cfg(windows)]
    pub(crate) fn connect_pipe(
        config: ConnectionConfig,
        auth: DirectAuth<'_>,
        _session: Arc<Mutex<crate::session::Mt5Session>>,
        event_bus: Arc<crate::stream::EventBus>,
        disconnect_tx: broadcast::Sender<()>,
    ) -> Result<Self> {
        let runtime = TransportRuntime::new()?;
        let (event_tx, event_rx) = mpsc::channel(DEFAULT_EVENT_QUEUE_CAPACITY);
        let (priority_tx, priority_rx) = mpsc::channel(DEFAULT_PRIORITY_EVENT_QUEUE_CAPACITY);
        let conn_event_tx = Some(event_tx.clone());
        let conn_priority_tx = Some(priority_tx.clone());

        let conn = runtime.block_on(async move {
            PipeConnection::connect_with_priority(config, conn_event_tx, conn_priority_tx).await
        })??;
        let conn = Arc::new(conn);
        let (event_callback, raw_event_rx, raw_priority_rx, raw_drops) = {
            let event_callback = Arc::new(Mutex::new(None));
            let (raw_event_tx, raw_event_rx) = mpsc::channel(DEFAULT_EVENT_QUEUE_CAPACITY);
            let (raw_priority_tx, raw_priority_rx) =
                mpsc::channel(DEFAULT_PRIORITY_EVENT_QUEUE_CAPACITY);
            let raw_drops = Arc::new(AtomicU64::new(0));
            Self::spawn_event_pump(
                &runtime,
                event_rx,
                priority_rx,
                event_bus,
                disconnect_tx,
                conn.closed_signal(),
                Arc::clone(&_session),
                Arc::clone(&event_callback),
                raw_event_tx,
                raw_priority_tx,
                Arc::clone(&raw_drops),
            );
            (
                event_callback,
                Arc::new(tokio::sync::Mutex::new(raw_event_rx)),
                Arc::new(tokio::sync::Mutex::new(raw_priority_rx)),
                raw_drops,
            )
        };

        let mut client = Self {
            runtime,
            conn,
            cmd_conn: None,
            #[cfg(windows)]
            event_tx,
            #[cfg(windows)]
            priority_tx,
            capabilities: AtomicU32::new(0),
            event_callback,
            raw_event_rx,
            raw_priority_rx,
            raw_drops,
        };
        client.handshake(auth)?;
        Ok(client)
    }

    pub(crate) fn from_stream<S>(
        stream: S,
        config: ConnectionConfig,
        auth: Option<DirectAuth<'_>>,
        _session: Arc<Mutex<crate::session::Mt5Session>>,
        event_bus: Arc<crate::stream::EventBus>,
        disconnect_tx: broadcast::Sender<()>,
    ) -> Result<Self>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let runtime = TransportRuntime::new()?;
        let (event_tx, event_rx) = mpsc::channel(DEFAULT_EVENT_QUEUE_CAPACITY);
        let (priority_tx, priority_rx) = mpsc::channel(DEFAULT_PRIORITY_EVENT_QUEUE_CAPACITY);
        let conn_event_tx = Some(event_tx.clone());
        let conn_priority_tx = Some(priority_tx.clone());

        let conn = runtime.block_on(async move {
            PipeConnection::from_stream_with_priority(
                stream,
                config,
                conn_event_tx,
                conn_priority_tx,
            )
        })?;
        let conn = Arc::new(conn);
        let (event_callback, raw_event_rx, raw_priority_rx, raw_drops) = {
            let event_callback = Arc::new(Mutex::new(None));
            let (raw_event_tx, raw_event_rx) = mpsc::channel(DEFAULT_EVENT_QUEUE_CAPACITY);
            let (raw_priority_tx, raw_priority_rx) =
                mpsc::channel(DEFAULT_PRIORITY_EVENT_QUEUE_CAPACITY);
            let raw_drops = Arc::new(AtomicU64::new(0));
            Self::spawn_event_pump(
                &runtime,
                event_rx,
                priority_rx,
                event_bus,
                disconnect_tx,
                conn.closed_signal(),
                Arc::clone(&_session),
                Arc::clone(&event_callback),
                raw_event_tx,
                raw_priority_tx,
                Arc::clone(&raw_drops),
            );
            (
                event_callback,
                Arc::new(tokio::sync::Mutex::new(raw_event_rx)),
                Arc::new(tokio::sync::Mutex::new(raw_priority_rx)),
                raw_drops,
            )
        };

        let mut client = Self {
            runtime,
            conn,
            cmd_conn: None,
            #[cfg(windows)]
            event_tx,
            #[cfg(windows)]
            priority_tx,
            capabilities: AtomicU32::new(0),
            event_callback,
            raw_event_rx,
            raw_priority_rx,
            raw_drops,
        };
        if let Some(auth) = auth {
            client.handshake(auth)?;
        }
        Ok(client)
    }
    #[allow(clippy::too_many_arguments)]
    fn spawn_event_pump(
        runtime: &TransportRuntime,
        mut event_rx: mpsc::Receiver<TransportEvent>,
        mut priority_rx: mpsc::Receiver<TransportEvent>,
        event_bus: Arc<crate::stream::EventBus>,
        disconnect_tx: broadcast::Sender<()>,
        mut closed_rx: watch::Receiver<bool>,
        session: Arc<Mutex<crate::session::Mt5Session>>,
        event_callback: Arc<Mutex<Option<Mt5EventCallback>>>,
        raw_event_tx: mpsc::Sender<TransportEvent>,
        raw_priority_tx: mpsc::Sender<TransportEvent>,
        raw_drops: Arc<AtomicU64>,
    ) {
        let (cb_tx, cb_rx) =
            std::sync::mpsc::sync_channel::<(Mt5EventCallback, u16, Vec<u8>)>(4096);
        let _ = std::thread::Builder::new()
            .name("mt5-event-cb".to_string())
            .spawn(move || {
                while let Ok((cb, event_type, payload)) = cb_rx.recv() {
                    unsafe {
                        cb(event_type, payload.as_ptr(), payload.len() as u32);
                    }
                }
            });

        runtime.handle().spawn(async move {
            loop {
                // Always drain the priority lane first so trade/bar events are
                // never starved by a tick flood on the bulk lane.
                let ev = tokio::select! {
                    biased;
                    Some(ev) = priority_rx.recv() => ev,
                    Some(ev) = event_rx.recv() => ev,
                    _ = Self::wait_closed(&mut closed_rx) => break,
                    else => break,
                };
                let cb = event_callback
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .as_ref()
                    .copied();
                if let Some(cb) = cb {
                    if cb_tx
                        .try_send((cb, ev.event_type, ev.payload.clone()))
                        .is_err()
                    {
                        note_raw_drop(&raw_drops);
                    }
                }
                Self::dispatch_event(&event_bus, &ev);
                let is_priority = ev.event_type == EventType::Trade as u16
                    || ev.event_type == EventType::Bar as u16;
                let tx = if is_priority {
                    &raw_priority_tx
                } else {
                    &raw_event_tx
                };
                if tx.try_send(ev).is_err() {
                    note_raw_drop(&raw_drops);
                }
            }
            let should_notify = {
                let mut session = session.lock().unwrap_or_else(|p| p.into_inner());
                if session.state() != crate::reconciliation::LifecycleState::Stopped {
                    session.on_disconnect("pipe disconnected");
                    true
                } else {
                    false
                }
            };
            if should_notify {
                let _ = disconnect_tx.send(());
            }
        });
    }
    async fn wait_closed(rx: &mut watch::Receiver<bool>) {
        if *rx.borrow() {
            return;
        }
        while rx.changed().await.is_ok() {
            if *rx.borrow() {
                return;
            }
        }
    }
    fn dispatch_event(event_bus: &crate::stream::EventBus, ev: &TransportEvent) {
        match ev.event_type {
            1 if ev.payload.len() >= size_of::<Mt5TickEvent>() => {
                let raw: Mt5TickEvent = unsafe { read_unaligned(ev.payload.as_ptr() as *const _) };
                event_bus.dispatch_tick(Tick::from_event(raw));
            }
            2 if ev.payload.len() >= size_of::<Mt5TradeEvent>() => {
                let raw: Mt5TradeEvent = unsafe { read_unaligned(ev.payload.as_ptr() as *const _) };
                let mut trade_ev = TradeEvent::from_raw(raw);
                if trade_ev.request_id == 0 && ev.request_id != 0 {
                    trade_ev.request_id = u64::from(ev.request_id);
                }
                event_bus.dispatch_trade(trade_ev);
            }
            3 if ev.payload.len() >= size_of::<Mt5BookEvent>() => {
                let raw: Mt5BookEvent = unsafe { read_unaligned(ev.payload.as_ptr() as *const _) };
                event_bus.dispatch_book(BookEvent::from_raw(raw));
            }
            4 if ev.payload.len() >= size_of::<Mt5BarEvent>() => {
                let raw: Mt5BarEvent = unsafe { read_unaligned(ev.payload.as_ptr() as *const _) };
                let (sym, tf, bar) = Bar::from_event(&raw);
                event_bus.dispatch_bar(&sym, tf, bar);
            }
            _ => {}
        }
    }

    fn request_on_conn(
        &self,
        conn: &Arc<PipeConnection>,
        cmd: ProtocolCmd,
        payload: Vec<u8>,
        timeout: Duration,
    ) -> RequestOutcome {
        let conn = Arc::clone(conn);
        self.runtime
            .block_on(async move { conn.request(cmd, &payload, timeout).await })
            .unwrap_or(RequestOutcome::UnknownExecution)
    }

    fn request(&self, cmd: ProtocolCmd, payload: Vec<u8>, timeout: Duration) -> RequestOutcome {
        let conn = self.connection_for(cmd);
        self.request_on_conn(&conn, cmd, payload, timeout)
    }

    fn connection_for(&self, cmd: ProtocolCmd) -> Arc<PipeConnection> {
        if let Some(cmd_conn) = &self.cmd_conn {
            if command_pipe_handles(cmd) {
                return Arc::clone(cmd_conn);
            }
        }
        Arc::clone(&self.conn)
    }

    fn handshake(&mut self, auth: DirectAuth<'_>) -> Result<()> {
        let env_secret = std::env::var(crate::client::secret::PIPE_SECRET_ENV).ok();
        let env_file = std::env::var(crate::client::secret::PIPE_SECRET_FILE_ENV).ok();
        let resolved = crate::client::secret::resolve_pipe_secret(
            auth.password,
            env_secret.as_deref(),
            env_file.as_deref(),
        )?;
        let auth_token = resolved.value.as_str();

        match perform_handshake(&self.conn, &auth, auth_token, &self.runtime) {
            Ok(capabilities) => self.capabilities.store(capabilities, Ordering::Release),
            Err(err) => {
                self.kill_connection();
                return Err(err);
            }
        }

        #[cfg(windows)]
        if self.conn.config().split_pipe
            && (self.capabilities.load(Ordering::Acquire) & CAP_SPLIT_PIPE) != 0
        {
            if let Err(err) = self.connect_command_pipe(&auth, auth_token) {
                return Err(Mt5Error::ConfigError(format!(
                    "split-pipe mode is enabled but the command pipe is unavailable ({err}); \
                     refusing to fall back to the main EA pipe to avoid routing commands \
                     to a pipe with independent kill-switch/risk state"
                )));
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    fn connect_command_pipe(&mut self, auth: &DirectAuth<'_>, auth_token: &str) -> Result<()> {
        let base_name = self.conn.config().pipe_name.clone();
        let cmd_name = crate::transport::command_pipe_name(&base_name)?;
        let wake_name = crate::transport::wake_event_name(&base_name);
        let cmd_config = ConnectionConfig {
            pipe_name: cmd_name,
            connect_retries: 2,
            connect_retry_delay: Duration::from_millis(50),
            ..self.conn.config().clone()
        };
        let cmd_event_tx = Some(self.event_tx.clone());
        let cmd_priority_tx = Some(self.priority_tx.clone());
        let cmd_conn = self.runtime.block_on(async move {
            PipeConnection::connect_with_priority_and_wake(
                cmd_config,
                cmd_event_tx,
                cmd_priority_tx,
                Some(&wake_name),
            )
            .await
        })??;
        let cmd_conn = Arc::new(cmd_conn);
        if let Err(err) = perform_handshake(&cmd_conn, auth, auth_token, &self.runtime) {
            let conn = Arc::clone(&cmd_conn);
            let _ = self.runtime.block_on(async move { conn.kill().await });
            return Err(err);
        }
        self.cmd_conn = Some(cmd_conn);
        tracing::debug!(pipe = %base_name, "connected split command pipe");
        Ok(())
    }

    fn kill_connection(&self) {
        let conn = Arc::clone(&self.conn);
        let _ = self.runtime.block_on(async move { conn.kill().await });
        if let Some(cmd_conn) = &self.cmd_conn {
            let cmd_conn = Arc::clone(cmd_conn);
            let _ = self.runtime.block_on(async move { cmd_conn.kill().await });
        }
    }

    pub(crate) fn shutdown(&self) -> Result<()> {
        if self.conn.is_alive() {
            let _ = self.request(ProtocolCmd::Shutdown, Vec::new(), SHUTDOWN_TIMEOUT);
        }
        if let Some(cmd_conn) = &self.cmd_conn {
            if cmd_conn.is_alive() {
                let _ = self.request_on_conn(
                    cmd_conn,
                    ProtocolCmd::Shutdown,
                    Vec::new(),
                    SHUTDOWN_TIMEOUT,
                );
            }
        }
        self.kill_connection();
        Ok(())
    }

    pub(crate) fn account_info(&self) -> Result<AccountInfo> {
        let timeout = self.conn.config().query_timeout;
        let (status, payload) = match self.request(ProtocolCmd::Account, Vec::new(), timeout) {
            RequestOutcome::Responded { status, payload } => (status, payload),
            _ => return Err(Mt5Error::AccountInfoFailed(0)),
        };
        if status != 1 {
            return Err(Mt5Error::AccountInfoFailed(status));
        }
        AccountInfo::from_wire_payload(&payload).map_err(|_| Mt5Error::AccountInfoFailed(0))
    }

    pub(crate) fn terminal_info(&self) -> Result<TerminalInfo> {
        let timeout = self.conn.config().query_timeout;
        let (status, payload) = match self.request(ProtocolCmd::TerminalInfo, Vec::new(), timeout) {
            RequestOutcome::Responded { status, payload } => (status, payload),
            _ => return Err(Mt5Error::TerminalInfoFailed(0)),
        };
        if status != 1 {
            return Err(Mt5Error::TerminalInfoFailed(status));
        }
        TerminalInfo::from_wire_payload(&payload).map_err(|_| Mt5Error::TerminalInfoFailed(0))
    }

    pub(crate) fn version(&self) -> Result<VersionInfo> {
        let timeout = self.conn.config().query_timeout;
        let (status, payload) = match self.request(ProtocolCmd::Version, Vec::new(), timeout) {
            RequestOutcome::Responded { status, payload } => (status, payload),
            _ => return Err(Mt5Error::VersionFailed(0)),
        };
        if status != 1 {
            return Err(Mt5Error::VersionFailed(status));
        }
        VersionInfo::from_wire_payload(&payload).map_err(|_| Mt5Error::VersionFailed(0))
    }

    pub(crate) fn symbol_tick(&self, symbol: &str) -> Result<Tick> {
        let mut writer = PayloadWriter::new();
        writer.push_str(symbol);
        let timeout = self.conn.config().query_timeout;
        match self.request(ProtocolCmd::SymTick, writer.into_bytes(), timeout) {
            RequestOutcome::Responded { status: 1, payload }
                if payload.len() >= size_of::<Mt5Tick>() =>
            {
                let raw: Mt5Tick = unsafe { read_unaligned(payload.as_ptr() as *const _) };
                Ok(Tick::from_raw(symbol, raw))
            }
            _ => Err(Mt5Error::SymbolTickFailed(symbol.to_string())),
        }
    }

    pub(crate) fn symbol_info(&self, symbol: &str) -> Result<SymbolInfo> {
        let mut writer = PayloadWriter::new();
        writer.push_str(symbol);
        let timeout = self.conn.config().query_timeout;
        match self.request(ProtocolCmd::SymInfo, writer.into_bytes(), timeout) {
            RequestOutcome::Responded { status: 1, payload } => {
                SymbolInfo::from_wire_payload(&payload)
                    .map_err(|_| Mt5Error::SymbolInfoFailed(symbol.to_string()))
            }
            _ => Err(Mt5Error::SymbolInfoFailed(symbol.to_string())),
        }
    }

    pub(crate) fn fetch_rates_raw(
        &self,
        symbol: &str,
        tf_const: i32,
        from: i64,
        to: i64,
        capacity: usize,
    ) -> std::result::Result<Vec<Rate>, i32> {
        let cap_i32 = i32::try_from(capacity).unwrap_or(i32::MAX);
        let mut writer = PayloadWriter::new();
        writer.push_str(symbol);
        writer.push_i32(tf_const);
        writer.push_i64(from);
        writer.push_i64(to);
        writer.push_i32(cap_i32);

        let timeout = self.conn.config().rates_timeout;
        self.decode_rates_outcome(
            self.request(ProtocolCmd::Rates, writer.into_bytes(), timeout),
            capacity,
        )
    }

    pub(crate) fn fetch_rates_from_raw(
        &self,
        symbol: &str,
        tf_const: i32,
        date_from: i64,
        count: i32,
    ) -> std::result::Result<Vec<Rate>, i32> {
        let mut writer = PayloadWriter::new();
        writer.push_str(symbol);
        writer.push_i32(tf_const);
        writer.push_i64(date_from);
        writer.push_i32(count);

        let timeout = self.conn.config().rates_timeout;
        let capacity = count.max(0) as usize;
        self.decode_rates_outcome(
            self.request(ProtocolCmd::RatesFrom, writer.into_bytes(), timeout),
            capacity,
        )
    }

    pub(crate) fn fetch_rates_from_pos_raw(
        &self,
        symbol: &str,
        tf_const: i32,
        start_pos: i32,
        count: i32,
    ) -> std::result::Result<Vec<Rate>, i32> {
        let mut writer = PayloadWriter::new();
        writer.push_str(symbol);
        writer.push_i32(tf_const);
        writer.push_i32(start_pos);
        writer.push_i32(count);

        let timeout = self.conn.config().rates_timeout;
        let capacity = count.max(0) as usize;
        self.decode_rates_outcome(
            self.request(ProtocolCmd::RatesFromPos, writer.into_bytes(), timeout),
            capacity,
        )
    }

    pub(crate) fn fetch_ticks_from_raw(
        &self,
        symbol: &str,
        date_from: i64,
        count: i32,
        flags: u32,
    ) -> std::result::Result<Vec<Tick>, i32> {
        let mut writer = PayloadWriter::new();
        writer.push_str(symbol);
        writer.push_i64(date_from);
        writer.push_i32(count);
        writer.push_u32(flags);

        let timeout = self.conn.config().rates_timeout;
        let capacity = count.max(0) as usize;
        let outcome = self.request(ProtocolCmd::TicksFrom, writer.into_bytes(), timeout);
        self.decode_ticks_outcome(symbol, outcome, Some(capacity))
    }

    pub(crate) fn fetch_ticks_range_raw(
        &self,
        symbol: &str,
        date_from: i64,
        date_to: i64,
        flags: u32,
    ) -> std::result::Result<Vec<Tick>, i32> {
        let mut writer = PayloadWriter::new();
        writer.push_str(symbol);
        writer.push_i64(date_from);
        writer.push_i64(date_to);
        writer.push_u32(flags);

        let timeout = self.conn.config().rates_timeout;
        let outcome = self.request(ProtocolCmd::TicksRange, writer.into_bytes(), timeout);
        self.decode_ticks_outcome(symbol, outcome, None)
    }

    fn decode_ticks_outcome(
        &self,
        symbol: &str,
        outcome: RequestOutcome,
        capacity: Option<usize>,
    ) -> std::result::Result<Vec<Tick>, i32> {
        match outcome {
            RequestOutcome::Responded { status, payload } if status >= 0 => {
                let limit = capacity.map_or(status as usize, |cap| (status as usize).min(cap));
                let ticks = Self::decode_structs::<Mt5Tick>(&payload, limit)
                    .into_iter()
                    .map(|raw| Tick::from_raw(symbol, raw))
                    .collect();
                Ok(ticks)
            }
            RequestOutcome::Responded { status, .. } => Err(status),
            _ => Err(-1),
        }
    }

    fn decode_rates_outcome(
        &self,
        outcome: RequestOutcome,
        capacity: usize,
    ) -> std::result::Result<Vec<Rate>, i32> {
        match outcome {
            RequestOutcome::Responded { status, payload } if status >= 0 => {
                let limit = (status as usize).min(capacity);
                let rates = Self::decode_structs::<Mt5Rate>(&payload, limit)
                    .into_iter()
                    .map(Rate::from)
                    .collect();
                Ok(rates)
            }
            RequestOutcome::Responded { status, .. } => Err(status),
            _ => Err(-1),
        }
    }

    fn encode_order_send_payload(req: &OrderRequest) -> Vec<u8> {
        let effective_cmt = req.effective_comment();
        let mut writer = PayloadWriter::new();
        writer.push_str(&req.symbol);
        writer.push_i32(req.order_type as i32);
        writer.push_f64(req.volume);
        writer.push_f64(req.price);
        writer.push_f64(req.stop_loss);
        writer.push_f64(req.take_profit);
        writer.push_str(&effective_cmt);
        writer.push_u32(req.deviation.unwrap_or(10));
        writer.push_i64(req.expiration.unwrap_or(0));
        writer.push_u64(req.magic.unwrap_or(0));
        // Optional trailing filling policy: 0 = auto (EA picks via GetSymbolFillingMode),
        // 1 = FOK, 2 = IOC, 3 = RETURN. Old terminals ignore the trailing byte.
        writer.push_u8(req.type_filling.map_or(0, |m| m.wire_code()));
        // Optional trailing order fields: stop_limit (f64), type_time (u8; 0 = auto),
        // position (u64), position_by (u64), trade_action (u8; 0 = Deal, 1 = CloseBy).
        // Older EAs ignore bytes past the filling byte.
        writer.push_f64(req.stop_limit);
        writer.push_u8(req.type_time.map_or(0, |m| m.wire_code()));
        writer.push_u64(req.position.unwrap_or(0));
        writer.push_u64(req.position_by.unwrap_or(0));
        writer.push_u8(req.trade_action.map_or(0, |m| m.wire_code()));
        writer.into_bytes()
    }

    pub(crate) fn order_send(&self, req: &OrderRequest) -> Result<TradeResult> {
        crate::latency_trace::record(crate::latency_trace::TracePoint::T0OrderSendStart, 0, 0);
        req.validate()?;
        let payload = Self::encode_order_send_payload(req);

        let timeout = self.conn.config().order_timeout;
        let outcome = self.request(ProtocolCmd::OrderSend, payload, timeout);
        let trade_result = Self::map_trade_outcome(
            outcome,
            TradeOp::Send {
                symbol: &req.symbol,
                client_order_id: req.client_order_id.as_deref(),
            },
        )?;

        debug!(
            symbol = %req.symbol,
            order_type = ?req.order_type,
            volume = req.volume,
            ticket = trade_result.order,
            deal = trade_result.deal,
            price = trade_result.price,
            status = ?trade_result.status(),
            client_order_id = ?req.client_order_id,
            "Order executed successfully"
        );
        Ok(trade_result)
    }

    /// Fire-and-forget order submission.
    ///
    /// Sends [`CMD_ORDER_SEND`] with [`PIPE_FLAG_ORDER_ASYNC`] and returns the
    /// pipe `request_id` immediately, without waiting for the broker fill. The
    /// EA submits via `OrderSendAsync` so the EA thread is not blocked while
    /// the broker processes the request; the outcome is reported through the
    /// trade-event stream and must be correlated out of band (for example by
    /// `client_order_id`).
    pub(crate) fn order_send_async(&self, req: &OrderRequest) -> Result<u64> {
        req.validate()?;
        crate::latency_trace::record(crate::latency_trace::TracePoint::T0OrderSendStart, 0, 0);
        let payload = Self::encode_order_send_payload(req);

        let conn = self.connection_for(ProtocolCmd::OrderSend);
        let req_id = match self.runtime.block_on(async move {
            conn.send_request_nowait(ProtocolCmd::OrderSend, PIPE_FLAG_ORDER_ASYNC, &payload)
                .await
        }) {
            Ok(Ok(req_id)) => req_id,
            Ok(Err(Mt5Error::Timeout { operation })) => {
                return Err(Mt5Error::UnknownExecutionState {
                    symbol: req.symbol.clone(),
                    client_order_id: req.client_order_id.clone(),
                    description: format!(
                        "Async order write timed out ({operation}); execution outcome is unknown. Reconcile broker state before retrying."
                    ),
                });
            }
            Ok(Err(err)) => return Err(err),
            Err(err) => return Err(err),
        };

        Ok(req_id as u64)
    }

    pub(crate) fn order_send_batch(&self, requests: &[OrderRequest]) -> Result<Vec<TradeResult>> {
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        if requests.len() > MAX_BATCH_ORDERS {
            return Err(Mt5Error::Other(format!(
                "Batch size {} exceeds maximum of {}",
                requests.len(),
                MAX_BATCH_ORDERS
            )));
        }
        for req in requests {
            req.validate()?;
        }

        // Fall back to sequential order_send when the EA does not advertise CAP_BATCH.
        if (self.capabilities.load(Ordering::Acquire) & CAP_BATCH) == 0 {
            let mut results = Vec::with_capacity(requests.len());
            for req in requests {
                match self.order_send(req) {
                    Ok(res) => results.push(res),
                    Err(Mt5Error::OrderSendFailed {
                        retcode,
                        description,
                        ..
                    }) => results.push(TradeResult {
                        retcode,
                        deal: 0,
                        order: 0,
                        position: 0,
                        volume: 0.0,
                        price: 0.0,
                        bid: 0.0,
                        ask: 0.0,
                        comment: description.to_string(),
                        request_id: 0,
                        retcode_external: 0,
                    }),
                    Err(e) => return Err(e),
                }
            }
            return Ok(results);
        }

        let mut writer = PayloadWriter::new();
        writer.push_u32(requests.len() as u32);
        for req in requests {
            let entry = Self::encode_order_send_payload(req);
            let entry_len = u16::try_from(entry.len()).map_err(|_| {
                Mt5Error::Other(format!(
                    "Batch entry payload size {} exceeds u16::MAX",
                    entry.len()
                ))
            })?;
            writer.push_u16(entry_len);
            writer.push_bytes(&entry);
        }

        let timeout = self.conn.config().order_timeout;
        match self.request(ProtocolCmd::OrderSendBatch, writer.into_bytes(), timeout) {
            RequestOutcome::NotConnected => Err(Mt5Error::TransmissionFailed(
                "Bridge pipe is disconnected".to_string(),
            )),
            RequestOutcome::SendFailed => Err(Mt5Error::TransmissionFailed(
                "Failed to transmit OrderSendBatch packet to MT5 bridge".to_string(),
            )),
            RequestOutcome::UnknownExecution => Err(Mt5Error::UnknownExecutionState {
                symbol: requests[0].symbol.clone(),
                client_order_id: requests[0].client_order_id.clone(),
                description: "Batch order request sent, but pipe response was lost or timed out. Reconcile broker state before retrying.".to_string(),
            }),
            RequestOutcome::Responded { status: 1, payload } => {
                let mut reader = PayloadReader::new(&payload);
                let count = reader.read_u32()? as usize;
                if count != requests.len() {
                    return Err(Mt5Error::Other(format!(
                        "OrderSendBatch response count {count} does not match request count {}",
                        requests.len()
                    )));
                }
                let mut results = Vec::with_capacity(count);
                for _ in 0..count {
                    let entry_len = reader.read_u16()? as usize;
                    let entry_bytes = reader.read_bytes(entry_len)?;
                    if entry_bytes.len() >= size_of::<Mt5TradeResult>() {
                        let raw = unsafe {
                            read_unaligned(entry_bytes.as_ptr() as *const Mt5TradeResult)
                        };
                        results.push(TradeResult::from_raw(raw));
                    } else {
                        results.push(TradeResult {
                            retcode: 0,
                            deal: 0,
                            order: 0,
                            position: 0,
                            volume: 0.0,
                            price: 0.0,
                            bid: 0.0,
                            ask: 0.0,
                            comment: "Rejected by EA preflight".to_string(),
                            request_id: 0,
                            retcode_external: 0,
                        });
                    }
                }
                Ok(results)
            }
            RequestOutcome::Responded { status, .. } => Err(Mt5Error::Other(format!(
                "OrderSendBatch failed with status {status}"
            ))),
        }
    }

    pub(crate) fn order_close_with_magic(&self, ticket: u64, magic: u64) -> Result<TradeResult> {
        let mut writer = PayloadWriter::new();
        writer.push_u64(ticket);
        writer.push_u64(magic);

        let timeout = self.conn.config().order_timeout;
        let outcome = self.request(ProtocolCmd::OrderClose, writer.into_bytes(), timeout);
        let trade_result = Self::map_trade_outcome(outcome, TradeOp::Close { ticket })?;

        debug!(
            ticket = ticket,
            deal = trade_result.deal,
            price = trade_result.price,
            status = ?trade_result.status(),
            "Position closed successfully"
        );
        Ok(trade_result)
    }

    pub(crate) fn order_close_with_deviation(
        &self,
        ticket: u64,
        magic: u64,
        deviation: u32,
        volume: f64,
    ) -> Result<TradeResult> {
        let mut writer = PayloadWriter::new();
        writer.push_u64(ticket);
        writer.push_u64(magic);
        writer.push_u32(deviation);
        writer.push_f64(volume);

        let timeout = self.conn.config().order_timeout;
        let outcome = self.request(ProtocolCmd::OrderClose, writer.into_bytes(), timeout);
        let trade_result = Self::map_trade_outcome(outcome, TradeOp::Close { ticket })?;

        debug!(
            ticket = ticket,
            deal = trade_result.deal,
            price = trade_result.price,
            status = ?trade_result.status(),
            "Position closed successfully with deviation"
        );
        Ok(trade_result)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn order_modify_with_magic(
        &self,
        ticket: u64,
        magic: u64,
        stop_loss: Level,
        take_profit: Level,
        price: Level,
        expiration: Level,
        stoplimit: Level,
    ) -> Result<TradeResult> {
        let (sl_mode, sl_val) = stop_loss.to_wire();
        let (tp_mode, tp_val) = take_profit.to_wire();
        let (price_mode, price_val) = price.to_wire();
        let (exp_mode, exp_val) = expiration.to_wire();
        let (sl_limit_mode, sl_limit_val) = stoplimit.to_wire();

        let mut writer = PayloadWriter::new();
        writer.push_u64(ticket);
        writer.push_u8(sl_mode);
        writer.push_f64(sl_val);
        writer.push_u8(tp_mode);
        writer.push_f64(tp_val);
        writer.push_u64(magic);
        writer.push_u8(price_mode);
        writer.push_f64(price_val);
        writer.push_u8(exp_mode);
        writer.push_i64(exp_val as i64);
        writer.push_u8(sl_limit_mode);
        writer.push_f64(sl_limit_val);

        let timeout = self.conn.config().order_timeout;
        let outcome = self.request(ProtocolCmd::OrderModify, writer.into_bytes(), timeout);
        let trade_result = Self::map_trade_outcome(outcome, TradeOp::Modify { ticket })?;

        debug!(
            ticket = ticket,
            sl = ?stop_loss,
            tp = ?take_profit,
            price = ?price,
            expiration = ?expiration,
            stoplimit = ?stoplimit,
            retcode = trade_result.retcode,
            "Order modified successfully"
        );
        Ok(trade_result)
    }

    /// Calculate the margin required for a hypothetical market order.
    ///
    /// Wraps MT5 `OrderCalcMargin`. Request wire layout is
    /// `[u8 side][str symbol][f64 volume][f64 price]`; the success response
    /// is `[f64 margin]` with status `1`.
    pub(crate) fn order_calc_margin(
        &self,
        side: TradeSide,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> Result<f64> {
        let mut writer = PayloadWriter::new();
        writer.push_u8(side.wire_code() as u8);
        writer.push_str(symbol);
        writer.push_f64(volume);
        writer.push_f64(price);

        let timeout = self.conn.config().query_timeout;
        let (status, payload) =
            match self.request(ProtocolCmd::OrderCalcMargin, writer.into_bytes(), timeout) {
                RequestOutcome::Responded { status, payload } => (status, payload),
                _ => {
                    return Err(Mt5Error::OrderCalcMarginFailed {
                        symbol: symbol.to_string(),
                        status: 0,
                    })
                }
            };
        if status != 1 {
            return Err(Mt5Error::OrderCalcMarginFailed {
                symbol: symbol.to_string(),
                status,
            });
        }
        if payload.len() < 8 {
            return Err(Mt5Error::OrderCalcMarginFailed {
                symbol: symbol.to_string(),
                status: 0,
            });
        }
        let mut margin_bytes = [0u8; 8];
        margin_bytes.copy_from_slice(&payload[..8]);
        Ok(f64::from_le_bytes(margin_bytes))
    }

    /// Calculate the profit of a hypothetical market order (`OrderCalcProfit`).
    ///
    /// Wraps MT5 `OrderCalcProfit`. Request wire layout is
    /// `[u8 side][str symbol][f64 volume][f64 open][f64 close]`; the success response
    /// is `[f64 profit]` with status `1`.
    pub(crate) fn order_calc_profit(
        &self,
        side: TradeSide,
        symbol: &str,
        volume: f64,
        open: f64,
        close: f64,
    ) -> Result<f64> {
        let mut writer = PayloadWriter::new();
        writer.push_u8(side.wire_code() as u8);
        writer.push_str(symbol);
        writer.push_f64(volume);
        writer.push_f64(open);
        writer.push_f64(close);

        let timeout = self.conn.config().query_timeout;
        let (status, payload) =
            match self.request(ProtocolCmd::OrderCalcProfit, writer.into_bytes(), timeout) {
                RequestOutcome::Responded { status, payload } => (status, payload),
                _ => {
                    return Err(Mt5Error::OrderCalcProfitFailed {
                        symbol: symbol.to_string(),
                        status: 0,
                    })
                }
            };
        if status != 1 {
            return Err(Mt5Error::OrderCalcProfitFailed {
                symbol: symbol.to_string(),
                status,
            });
        }
        if payload.len() < 8 {
            return Err(Mt5Error::OrderCalcProfitFailed {
                symbol: symbol.to_string(),
                status: 0,
            });
        }
        let mut profit_bytes = [0u8; 8];
        profit_bytes.copy_from_slice(&payload[..8]);
        Ok(f64::from_le_bytes(profit_bytes))
    }

    /// Dry-run a hypothetical market order against the terminal's pre-trade checks.
    ///
    /// Wraps MT5 `OrderCheck`. Request wire layout is
    /// `[u8 side][str symbol][f64 volume][f64 price]`; the success response
    /// is an 84-byte `Mt5OrderCheckResult` with status `1`.
    pub(crate) fn order_check(
        &self,
        side: TradeSide,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> Result<OrderCheckResult> {
        let mut writer = PayloadWriter::new();
        writer.push_u8(side.wire_code() as u8);
        writer.push_str(symbol);
        writer.push_f64(volume);
        writer.push_f64(price);

        let timeout = self.conn.config().query_timeout;
        let (status, payload) =
            match self.request(ProtocolCmd::OrderCheck, writer.into_bytes(), timeout) {
                RequestOutcome::Responded { status, payload } => (status, payload),
                _ => {
                    return Err(Mt5Error::OrderCheckFailed {
                        symbol: symbol.to_string(),
                        status: 0,
                    })
                }
            };
        if status != 1 {
            return Err(Mt5Error::OrderCheckFailed {
                symbol: symbol.to_string(),
                status,
            });
        }
        if payload.len() < std::mem::size_of::<Mt5OrderCheckResult>() {
            return Err(Mt5Error::OrderCheckFailed {
                symbol: symbol.to_string(),
                status: 0,
            });
        }
        let off = 0;
        let mut retcode_bytes = [0u8; 4];
        retcode_bytes.copy_from_slice(&payload[off..off + 4]);
        let retcode = u32::from_le_bytes(retcode_bytes);
        let off = off + 4;
        let mut balance_bytes = [0u8; 8];
        balance_bytes.copy_from_slice(&payload[off..off + 8]);
        let balance = f64::from_le_bytes(balance_bytes);
        let off = off + 8;
        let mut equity_bytes = [0u8; 8];
        equity_bytes.copy_from_slice(&payload[off..off + 8]);
        let equity = f64::from_le_bytes(equity_bytes);
        let off = off + 8;
        let mut profit_bytes = [0u8; 8];
        profit_bytes.copy_from_slice(&payload[off..off + 8]);
        let profit = f64::from_le_bytes(profit_bytes);
        let off = off + 8;
        let mut margin_bytes = [0u8; 8];
        margin_bytes.copy_from_slice(&payload[off..off + 8]);
        let margin = f64::from_le_bytes(margin_bytes);
        let off = off + 8;
        let mut margin_free_bytes = [0u8; 8];
        margin_free_bytes.copy_from_slice(&payload[off..off + 8]);
        let margin_free = f64::from_le_bytes(margin_free_bytes);
        let off = off + 8;
        let mut margin_level_bytes = [0u8; 8];
        margin_level_bytes.copy_from_slice(&payload[off..off + 8]);
        let margin_level = f64::from_le_bytes(margin_level_bytes);
        let off = off + 8;
        let mut comment_bytes = [0u8; 32];
        comment_bytes.copy_from_slice(&payload[off..off + 32]);
        let len = comment_bytes
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(comment_bytes.len());
        let comment = String::from_utf8_lossy(&comment_bytes[..len])
            .trim()
            .to_string();

        Ok(OrderCheckResult {
            retcode,
            balance,
            equity,
            profit,
            margin,
            margin_free,
            margin_level,
            comment,
        })
    }

    /// Query a one-shot DOM snapshot for a symbol.
    ///
    /// Wraps MT5 `MarketBookGet` via `CMD_BOOK_GET`. Request wire layout is
    /// `[str symbol]`; the success response is `[u32 count][level x count]` where
    /// each level is `[i32 book_type][f64 price][f64 volume][f64 volume_real]` (28 bytes).
    /// `book_type` `1` = buy/bid side, `2` = sell/ask side.
    pub(crate) fn book_get(&self, symbol: &str) -> Result<OrderBookSnapshot> {
        let mut writer = PayloadWriter::new();
        writer.push_str(symbol);

        let timeout = self.conn.config().query_timeout;
        let (status, payload) =
            match self.request(ProtocolCmd::BookGet, writer.into_bytes(), timeout) {
                RequestOutcome::Responded { status, payload } => (status, payload),
                _ => {
                    return Err(Mt5Error::Other(format!(
                        "book snapshot query failed: no response for symbol {symbol}"
                    )))
                }
            };
        if status != 1 {
            return Err(Mt5Error::Other(format!(
                "book snapshot query failed with status {status} for symbol {symbol}"
            )));
        }

        let mut off = 0;
        if payload.len() < 4 {
            return Err(Mt5Error::Other(format!(
                "book snapshot payload too short: {} bytes for symbol {symbol}",
                payload.len()
            )));
        }
        let mut count_bytes = [0u8; 4];
        count_bytes.copy_from_slice(&payload[off..off + 4]);
        let count = u32::from_le_bytes(count_bytes) as usize;
        off += 4;

        let level_size = std::mem::size_of::<Mt5BookLevel>();
        let remaining = payload.len().saturating_sub(off);
        if count > remaining / level_size {
            return Err(Mt5Error::Other(format!(
                "book snapshot payload too short: need {} levels, {} bytes remaining for symbol {symbol}",
                count, remaining
            )));
        }

        let mut levels = Vec::with_capacity(count);
        for _ in 0..count {
            let raw: Mt5BookLevel = unsafe {
                let slice = payload.get(off..off + level_size).ok_or_else(|| {
                    Mt5Error::Other(format!("book snapshot truncated level for symbol {symbol}"))
                })?;
                std::ptr::read_unaligned(slice.as_ptr() as *const Mt5BookLevel)
            };
            off += level_size;
            levels.push(OrderBookLevel::from(raw));
        }

        Ok(OrderBookSnapshot {
            symbol: symbol.to_string(),
            time_msc: 0, // one-shot snapshot; EA does not embed a timestamp
            levels,
        })
    }

    /// Query the runtime kill switch status from the EA.
    ///
    /// Sends `CMD_KILL_SWITCH` with action `0` (Query) and returns the current
    /// kill switch state, the number of orders blocked since the EA started,
    /// and the latest reason string.
    ///
    /// Wire request: `[u8 action=0]`
    /// Wire response: `[u8 state][u64 orders_blocked][str reason]` with status `1`.
    pub(crate) fn kill_switch_status(&self) -> Result<KillSwitchStatus> {
        let mut writer = PayloadWriter::new();
        writer.push_u8(0); // action: Query

        let timeout = self.conn.config().query_timeout;
        let (status, payload) =
            match self.request(ProtocolCmd::KillSwitch, writer.into_bytes(), timeout) {
                RequestOutcome::Responded { status, payload } => (status, payload),
                _ => {
                    return Err(Mt5Error::Other(
                        "kill switch status query failed: no response".to_string(),
                    ))
                }
            };
        if status != 1 {
            return Err(Mt5Error::Other(format!(
                "kill switch status query failed with status {status}"
            )));
        }
        if payload.len() < 1 + 8 + 4 {
            return Err(Mt5Error::Other(format!(
                "kill switch status payload too short: {} bytes",
                payload.len()
            )));
        }
        let mut off = 0;
        let state_byte = payload[off];
        off += 1;
        let state = match state_byte {
            0 => KillSwitchState::Disabled,
            1 => KillSwitchState::Enabled,
            2 => KillSwitchState::Tripped,
            _ => {
                return Err(Mt5Error::Other(format!(
                    "invalid kill switch state byte {state_byte}"
                )))
            }
        };
        let mut orders_blocked_bytes = [0u8; 8];
        orders_blocked_bytes.copy_from_slice(&payload[off..off + 8]);
        let orders_blocked = u64::from_le_bytes(orders_blocked_bytes);
        off += 8;
        let mut reason_len_bytes = [0u8; 4];
        reason_len_bytes.copy_from_slice(&payload[off..off + 4]);
        let reason_len = u32::from_le_bytes(reason_len_bytes) as usize;
        off += 4;
        if off + reason_len > payload.len() {
            return Err(Mt5Error::Other(format!(
                "kill switch status reason exceeds payload: need {reason_len} bytes, {} remaining",
                payload.len() - off
            )));
        }
        let reason = String::from_utf8_lossy(&payload[off..off + reason_len])
            .trim()
            .to_string();

        Ok(KillSwitchStatus {
            state,
            orders_blocked,
            reason,
        })
    }

    /// Set the runtime kill switch state on the EA.
    ///
    /// Sends `CMD_KILL_SWITCH` with the given action and optional reason.
    ///
    /// Action codes: `0` = Query, `1` = Disable, `2` = Enable, `3` = Trip.
    ///
    /// Wire request: `[u8 action][optional str reason]`
    /// Wire response: status `1` on success, or status `-1` on rejection.
    pub(crate) fn kill_switch_set(&self, state: KillSwitchState, reason: &str) -> Result<()> {
        let action = match state {
            KillSwitchState::Disabled => 1u8,
            KillSwitchState::Enabled => 2u8,
            KillSwitchState::Tripped => 3u8,
        };

        let mut writer = PayloadWriter::new();
        writer.push_u8(action);
        if !reason.is_empty() {
            writer.push_str(reason);
        }

        let timeout = self.conn.config().query_timeout;
        let (status, _payload) =
            match self.request(ProtocolCmd::KillSwitch, writer.into_bytes(), timeout) {
                RequestOutcome::Responded { status, payload } => (status, payload),
                _ => {
                    return Err(Mt5Error::Other(
                        "kill switch set failed: no response".to_string(),
                    ))
                }
            };
        if status != 1 {
            return Err(Mt5Error::KillSwitchRejected(format!(
                "kill switch set rejected with status {status}"
            )));
        }
        Ok(())
    }

    fn map_trade_outcome(outcome: RequestOutcome, op: TradeOp<'_>) -> Result<TradeResult> {
        match outcome {
            RequestOutcome::NotConnected => Err(Mt5Error::TransmissionFailed(
                "Bridge pipe is disconnected".to_string(),
            )),
            RequestOutcome::SendFailed => {
                let msg = match op {
                    TradeOp::Send { symbol, .. } => {
                        format!(
                            "Failed to transmit OrderSend packet to MT5 bridge for symbol {symbol}"
                        )
                    }
                    TradeOp::Close { ticket } => {
                        format!("Failed to transmit OrderClose packet for ticket {ticket}")
                    }
                    TradeOp::Modify { ticket } => {
                        format!("Failed to transmit OrderModify packet for ticket {ticket}")
                    }
                };
                Err(Mt5Error::TransmissionFailed(msg))
            }
            RequestOutcome::UnknownExecution => {
                let (symbol, client_order_id, description) = match op {
                    TradeOp::Send {
                        symbol,
                        client_order_id,
                    } => (
                        symbol.to_string(),
                        client_order_id.map(str::to_string),
                        "Order request sent, but pipe response was lost or timed out. Reconcile broker state before retrying.".to_string(),
                    ),
                    TradeOp::Close { ticket } => (
                        String::new(),
                        None,
                        format!("OrderClose sent for ticket {ticket}, but pipe response was lost. Reconcile broker state before retrying."),
                    ),
                    TradeOp::Modify { ticket } => (
                        String::new(),
                        None,
                        format!("OrderModify sent for ticket {ticket}, but pipe response was lost. Reconcile broker state before retrying."),
                    ),
                };
                Err(Mt5Error::UnknownExecutionState {
                    symbol,
                    client_order_id,
                    description,
                })
            }
            RequestOutcome::Responded { status, payload } => {
                let raw = if payload.len() >= size_of::<Mt5TradeResult>() {
                    unsafe { read_unaligned(payload.as_ptr() as *const Mt5TradeResult) }
                } else {
                    Mt5TradeResult::default()
                };
                let trade_result = TradeResult::from_raw(raw);
                if status == 1 && trade_result.is_success() {
                    return Ok(trade_result);
                }
                let description = mt5_retcode_description(trade_result.retcode);
                match op {
                    TradeOp::Send { symbol, .. } => Err(Mt5Error::OrderSendFailed {
                        symbol: symbol.to_string(),
                        retcode: trade_result.retcode,
                        description,
                    }),
                    TradeOp::Close { ticket } => Err(Mt5Error::OrderCloseFailed {
                        ticket,
                        retcode: trade_result.retcode,
                        description,
                    }),
                    TradeOp::Modify { ticket } => Err(Mt5Error::OrderModifyFailed {
                        ticket,
                        retcode: trade_result.retcode,
                        description,
                    }),
                }
            }
        }
    }

    pub(crate) fn positions_filtered(
        &self,
        magic: Option<u64>,
        symbol: Option<&str>,
    ) -> Result<Vec<Position>> {
        let mut writer = PayloadWriter::new();
        writer.push_u64(magic.unwrap_or(0));
        writer.push_str(symbol.unwrap_or(""));
        writer.push_i32(QUERY_LIST_CAPACITY as i32);

        let timeout = self.conn.config().query_timeout;
        let (status, payload) =
            match self.request(ProtocolCmd::PositionsGet, writer.into_bytes(), timeout) {
                RequestOutcome::Responded { status, payload } if status >= 0 => (status, payload),
                RequestOutcome::Responded { status, .. } => {
                    return Err(Mt5Error::PositionsFailed(status))
                }
                _ => return Err(Mt5Error::PositionsFailed(-1)),
            };

        if status as usize > QUERY_LIST_CAPACITY {
            return Err(Mt5Error::PositionsTruncated {
                returned: QUERY_LIST_CAPACITY,
                total: status as usize,
            });
        }

        Ok(
            Self::decode_structs::<Mt5Position>(&payload, QUERY_LIST_CAPACITY)
                .into_iter()
                .map(Position::from_raw)
                .collect(),
        )
    }

    pub(crate) fn pending_orders_filtered(
        &self,
        magic: Option<u64>,
        symbol: Option<&str>,
    ) -> Result<Vec<WorkingOrder>> {
        let mut writer = PayloadWriter::new();
        writer.push_u64(magic.unwrap_or(0));
        writer.push_str(symbol.unwrap_or(""));
        writer.push_i32(QUERY_LIST_CAPACITY as i32);

        let timeout = self.conn.config().query_timeout;
        let (status, payload) =
            match self.request(ProtocolCmd::OrdersGet, writer.into_bytes(), timeout) {
                RequestOutcome::Responded { status, payload } if status >= 0 => (status, payload),
                RequestOutcome::Responded { status, .. } => {
                    return Err(Mt5Error::OrdersFailed(status))
                }
                _ => return Err(Mt5Error::OrdersFailed(-1)),
            };

        if status as usize > QUERY_LIST_CAPACITY {
            return Err(Mt5Error::OrdersTruncated {
                returned: QUERY_LIST_CAPACITY,
                total: status as usize,
            });
        }

        Ok(
            Self::decode_structs::<Mt5Order>(&payload, QUERY_LIST_CAPACITY)
                .into_iter()
                .map(WorkingOrder::from_raw)
                .collect(),
        )
    }

    pub(crate) fn history_deals_filtered(
        &self,
        from: i64,
        to: i64,
        magic: Option<u64>,
        symbol: Option<&str>,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> std::result::Result<Vec<Deal>, i32> {
        let timeout = self.conn.config().query_timeout;
        let mut deals = Vec::new();
        let mut offset = 0usize;

        loop {
            let mut writer = PayloadWriter::new();
            writer.push_i64(from);
            writer.push_i64(to);
            writer.push_u64(magic.unwrap_or(0));
            writer.push_str(symbol.unwrap_or(""));
            writer.push_u64(ticket.unwrap_or(0));
            writer.push_u64(position.unwrap_or(0));
            writer.push_i32(i32::try_from(offset).map_err(|_| -1)?);
            writer.push_i32(DEAL_LIST_CAPACITY as i32);

            let (status, payload) =
                match self.request(ProtocolCmd::DealsGet, writer.into_bytes(), timeout) {
                    RequestOutcome::Responded { status, payload } if status >= 0 => {
                        (status, payload)
                    }
                    RequestOutcome::Responded { status, .. } => return Err(status),
                    _ => return Err(-1),
                };

            let total = status as usize;
            let page: Vec<Deal> = Self::decode_structs::<Mt5Deal>(&payload, DEAL_LIST_CAPACITY)
                .into_iter()
                .map(Deal::from_raw)
                .collect();

            if page.is_empty() && deals.len() < total {
                return Err(-1);
            }

            deals.extend(page);
            if deals.len() >= total {
                break;
            }
            offset = deals.len();
        }

        Ok(deals)
    }

    pub(crate) fn history_orders_total(&self, from: i64, to: i64) -> Result<u32> {
        let mut writer = PayloadWriter::new();
        writer.push_i64(from);
        writer.push_i64(to);

        let timeout = self.conn.config().query_timeout;
        match self.request(
            ProtocolCmd::HistoryOrdersTotal,
            writer.into_bytes(),
            timeout,
        ) {
            RequestOutcome::Responded { status, .. } if status >= 0 => Ok(status as u32),
            RequestOutcome::Responded { status, .. } => {
                Err(Mt5Error::HistoryOrdersTotalFailed(status))
            }
            _ => Err(Mt5Error::HistoryOrdersTotalFailed(-1)),
        }
    }

    pub(crate) fn history_orders_filtered(
        &self,
        from: i64,
        to: i64,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> Result<Vec<HistoryOrder>> {
        let timeout = self.conn.config().query_timeout;
        let mut all_orders = Vec::new();
        let mut offset = 0usize;

        loop {
            let mut writer = PayloadWriter::new();
            writer.push_i64(from);
            writer.push_i64(to);
            writer.push_u64(ticket.unwrap_or(0));
            writer.push_u64(position.unwrap_or(0));
            let offset_i32: i32 =
                i32::try_from(offset).map_err(|_| Mt5Error::HistoryOrdersFailed(-1))?;
            writer.push_i32(offset_i32);
            writer.push_i32(QUERY_LIST_CAPACITY as i32);

            let (status, payload) =
                match self.request(ProtocolCmd::HistoryOrdersGet, writer.into_bytes(), timeout) {
                    RequestOutcome::Responded { status, payload } if status >= 0 => {
                        (status, payload)
                    }
                    RequestOutcome::Responded { status, .. } => {
                        return Err(Mt5Error::HistoryOrdersFailed(status))
                    }
                    _ => return Err(Mt5Error::HistoryOrdersFailed(-1)),
                };

            let total = status as usize;
            if total > QUERY_LIST_CAPACITY {
                return Err(Mt5Error::HistoryOrdersTruncated {
                    returned: QUERY_LIST_CAPACITY,
                    capacity: QUERY_LIST_CAPACITY,
                });
            }

            let page: Vec<HistoryOrder> =
                Self::decode_structs::<Mt5Order>(&payload, QUERY_LIST_CAPACITY)
                    .into_iter()
                    .map(HistoryOrder::from_raw)
                    .collect();

            if page.is_empty() && all_orders.len() < total {
                return Err(Mt5Error::HistoryOrdersFailed(-1));
            }

            all_orders.extend(page);
            if all_orders.len() >= total {
                break;
            }
            offset = all_orders.len();
        }

        Ok(all_orders)
    }

    pub(crate) fn symbols_total(&self) -> Result<u32> {
        let timeout = self.conn.config().query_timeout;
        match self.request(ProtocolCmd::SymbolsTotal, Vec::new(), timeout) {
            RequestOutcome::Responded { status, .. } if status >= 0 => Ok(status as u32),
            RequestOutcome::Responded { status, .. } => Err(Mt5Error::SymbolsTotalFailed(status)),
            _ => Err(Mt5Error::SymbolsTotalFailed(-1)),
        }
    }

    pub(crate) fn symbols_page(&self, page: u32, page_size: u32) -> Result<Vec<SymbolInfo>> {
        let page_size = page_size.max(1);
        let mut writer = PayloadWriter::new();
        writer.push_u32(page);
        writer.push_u32(page_size);

        let timeout = self.conn.config().query_timeout;
        let payload = match self.request(ProtocolCmd::SymbolsGet, writer.into_bytes(), timeout) {
            RequestOutcome::Responded { status, payload } if status >= 0 => payload,
            RequestOutcome::Responded { status, .. } => {
                return Err(Mt5Error::SymbolsGetFailed(status));
            }
            _ => return Err(Mt5Error::SymbolsGetFailed(-1)),
        };
        SymbolInfo::decode_symbols_page(&payload)
    }

    pub(crate) fn symbol_select(&self, symbol: &str, enable: bool) -> Result<()> {
        let mut writer = PayloadWriter::new();
        writer.push_str(symbol);
        writer.push_i32(i32::from(enable));

        let timeout = self.conn.config().query_timeout;
        match self.request(ProtocolCmd::SymbolSelect, writer.into_bytes(), timeout) {
            RequestOutcome::Responded { status: 1, .. } => Ok(()),
            _ => Err(Mt5Error::SymbolSelectFailed(symbol.to_string())),
        }
    }

    pub(crate) fn calendar_events(&self, from: u64, to: u64) -> Result<Vec<CalendarEvent>> {
        let mut writer = PayloadWriter::new();
        writer.push_u64(from);
        writer.push_u64(to);

        let timeout = self.conn.config().query_timeout;
        let payload = match self.request(ProtocolCmd::CalendarEvents, writer.into_bytes(), timeout)
        {
            RequestOutcome::Responded { status, payload } if status >= 0 => payload,
            RequestOutcome::Responded { status, .. } => {
                return Err(Mt5Error::CalendarEventsFailed(status));
            }
            _ => return Err(Mt5Error::CalendarEventsFailed(-1)),
        };

        parse_calendar_events(&payload).map_err(Mt5Error::Other)
    }

    pub(crate) fn calendar_countries(&self) -> Result<Vec<String>> {
        let timeout = self.conn.config().query_timeout;
        let payload = match self.request(ProtocolCmd::CalendarCountries, Vec::new(), timeout) {
            RequestOutcome::Responded { status, payload } if status >= 0 => payload,
            RequestOutcome::Responded { status, .. } => {
                return Err(Mt5Error::CalendarCountriesFailed(status));
            }
            _ => return Err(Mt5Error::CalendarCountriesFailed(-1)),
        };

        let mut countries = Vec::new();
        let mut off = 0usize;
        while off + 4 <= payload.len() {
            let mut len_bytes = [0u8; 4];
            len_bytes.copy_from_slice(&payload[off..off + 4]);
            let len = u32::from_le_bytes(len_bytes) as usize;
            if len == 0 || off + 4 + len > payload.len() {
                break;
            }
            countries.push(
                String::from_utf8_lossy(&payload[off + 4..off + 4 + len])
                    .trim_end_matches('\0')
                    .to_string(),
            );
            off += 4 + len;
        }
        Ok(countries)
    }

    pub(crate) fn ping(&self) -> Result<PingResult> {
        let span = tracing::debug_span!(
            "mt5_bridge.request",
            command = "PING",
            rtt_us = tracing::field::Empty,
        );
        let _enter = span.enter();
        let start = Instant::now();
        let timeout = self.conn.config().query_timeout;
        let outcome = self.request(ProtocolCmd::Ping, Vec::new(), timeout);
        let rtt_us = start.elapsed().as_micros() as u64;
        span.record("rtt_us", rtt_us);

        match outcome {
            RequestOutcome::Responded { status: 1, payload } if payload.len() >= 20 => {
                let mut server_time_bytes = [0u8; 8];
                server_time_bytes.copy_from_slice(&payload[0..8]);
                let server_time_secs = i64::from_le_bytes(server_time_bytes);
                let mut mono_bytes = [0u8; 8];
                mono_bytes.copy_from_slice(&payload[8..16]);
                let monotonic_microseconds = u64::from_le_bytes(mono_bytes);
                let mut proto_bytes = [0u8; 4];
                proto_bytes.copy_from_slice(&payload[16..20]);
                let protocol = u32::from_le_bytes(proto_bytes);
                Ok(PingResult {
                    server_time_secs,
                    protocol,
                    monotonic_microseconds,
                    rtt_us,
                })
            }
            _ => Err(Mt5Error::PipeDisconnected),
        }
    }

    pub(crate) fn stats(&self) -> BridgeStats {
        let raw = self.conn.stats();
        #[cfg(feature = "metrics")]
        {
            let mut s = BridgeStats::from_raw(raw);
            let (p50, p95, p99) = crate::telemetry::latency_percentiles();
            s.latency_p50_us = p50;
            s.latency_p95_us = p95;
            s.latency_p99_us = p99;
            s
        }
        #[cfg(not(feature = "metrics"))]
        {
            BridgeStats::from_raw(raw)
        }
    }
    pub(crate) fn control_symbol_cmd(
        &self,
        cmd: ProtocolCmd,
        label: &str,
        symbol: &str,
        extra_i32: Option<i32>,
    ) -> Result<()> {
        let mut writer = PayloadWriter::new();
        writer.push_str(symbol);
        if let Some(val) = extra_i32 {
            writer.push_i32(val);
        }
        match self.request(cmd, writer.into_bytes(), CONTROL_TIMEOUT) {
            RequestOutcome::Responded { status: 1, .. } => Ok(()),
            RequestOutcome::Responded { status, .. } => Err(Mt5Error::Other(format!(
                "{label} failed for {symbol} (status={status})"
            ))),
            _ => Err(Mt5Error::Other(format!(
                "{label} failed for {symbol} (status=0)"
            ))),
        }
    }
    pub(crate) fn control_empty_cmd(&self, cmd: ProtocolCmd, label: &str) -> Result<()> {
        match self.request(cmd, Vec::new(), CONTROL_TIMEOUT) {
            RequestOutcome::Responded { status: 1, .. } => Ok(()),
            RequestOutcome::Responded { status, .. } => {
                Err(Mt5Error::Other(format!("{label} failed (status={status})")))
            }
            _ => Err(Mt5Error::Other(format!("{label} failed (status=0)"))),
        }
    }
    pub(crate) fn register_event_callback(&self, cb: Mt5EventCallback) -> Result<c_int> {
        let mut guard = self
            .event_callback
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        *guard = Some(cb);
        Ok(1)
    }
    pub(crate) fn poll_event(&self, timeout_ms: u32) -> Result<Option<(u16, Vec<u8>)>> {
        let rx = Arc::clone(&self.raw_event_rx);
        let priority_rx = Arc::clone(&self.raw_priority_rx);
        self.runtime.block_on(async move {
            let mut guard = rx.lock().await;
            let mut priority_guard = priority_rx.lock().await;
            match tokio::time::timeout(Duration::from_millis(u64::from(timeout_ms)), async {
                tokio::select! {
                    biased;
                    Some(ev) = priority_guard.recv() => Some(ev),
                    Some(ev) = guard.recv() => Some(ev),
                    else => None,
                }
            })
            .await
            {
                Ok(Some(ev)) => Some((ev.event_type, ev.payload)),
                Ok(None) | Err(_) => None,
            }
        })
    }
    pub(crate) fn events_dropped_total(&self) -> u64 {
        let s = self.conn.stats();
        s.tick_drops
            + s.trade_drops
            + s.book_drops
            + s.bar_drops
            + self.raw_drops.load(Ordering::Relaxed)
    }
    pub(crate) fn orphan_count(&self) -> u64 {
        self.conn.orphan_count()
    }

    pub(crate) fn is_alive(&self) -> bool {
        self.conn.is_alive()
    }

    pub(crate) fn pipe_name(&self) -> &str {
        &self.conn.config().pipe_name
    }

    fn decode_structs<T: Copy>(payload: &[u8], max_items: usize) -> Vec<T> {
        let item_size = size_of::<T>();
        if item_size == 0 {
            return Vec::new();
        }
        let count = (payload.len() / item_size).min(max_items);
        let mut out = Vec::with_capacity(count);
        for idx in 0..count {
            let ptr = payload[idx * item_size..].as_ptr() as *const T;
            out.push(unsafe { read_unaligned(ptr) });
        }
        out
    }
}

#[cfg(test)]
#[cfg(feature = "testing")]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;
    use crate::backend::TradingBackend;
    use crate::client::Mt5Client;
    use crate::protocol::{read_frame, write_frame, PayloadReader};

    fn as_bytes<T: Copy>(val: &T) -> &[u8] {
        unsafe { std::slice::from_raw_parts((val as *const T) as *const u8, size_of::<T>()) }
    }

    fn write_fixed_cstr(dst: &mut [u8], s: &str) {
        let bytes = s.as_bytes();
        let n = bytes.len().min(dst.len().saturating_sub(1));
        dst[..n].copy_from_slice(&bytes[..n]);
    }

    fn read_wire_str(reader: &mut PayloadReader<'_>) -> String {
        let len = reader.read_u32().unwrap() as usize;
        let bytes = reader.read_bytes(len).unwrap();
        String::from_utf8_lossy(bytes).to_string()
    }

    fn push_wire_str(out: &mut Vec<u8>, value: &str) {
        out.extend_from_slice(&(value.len() as u32).to_le_bytes());
        out.extend_from_slice(value.as_bytes());
    }

    fn symbol_payload(info: &Mt5SymInfo, name: &str) -> Vec<u8> {
        let mut out = as_bytes(info).to_vec();
        for value in ["", "", "", "", "", "", "", "", "", name, "", ""] {
            push_wire_str(&mut out, value);
        }
        out
    }

    #[cfg(feature = "metrics")]
    #[test]
    fn note_raw_drop_updates_local_counter_and_global_drops_total() {
        let raw_drops = AtomicU64::new(0);
        let before = crate::telemetry::drops_total().unwrap().get();
        note_raw_drop(&raw_drops);
        assert_eq!(raw_drops.load(Ordering::Relaxed), 1);
        assert!(crate::telemetry::drops_total().unwrap().get() > before);
    }

    #[test]
    fn direct_client_full_command_parity_and_error_mapping() {
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);

        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                loop {
                    let frame = match read_frame(&mut server_stream).await {
                        Ok(f) => f,
                        Err(_) => break,
                    };
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    let mut reader = PayloadReader::new(&frame.payload);

                    match cmd_id {
                        x if x == ProtocolCmd::Init as u16 => {
                            let login = reader.read_i64().unwrap();
                            let secret = read_wire_str(&mut reader);
                            let server = read_wire_str(&mut reader);
                            let proto = reader.read_u32().unwrap();
                            assert_eq!(login, 12345);
                            assert_eq!(secret, "my-secret");
                            assert_eq!(server, "Demo-Server");
                            assert_eq!(proto, PROTOCOL_VERSION);
                            let mut init_payload = [0u8; 8];
                            init_payload[0..4]
                                .copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                            init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &init_payload,
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::Account as u16 => {
                            let mut p = Vec::new();
                            p.extend_from_slice(&12345i64.to_le_bytes());
                            p.extend_from_slice(&2i32.to_le_bytes());
                            p.extend_from_slice(&100.0f64.to_le_bytes());
                            p.extend_from_slice(&50i32.to_le_bytes());
                            p.extend_from_slice(&1i32.to_le_bytes());
                            p.push(1);
                            p.push(1);
                            p.extend_from_slice(&2i32.to_le_bytes());
                            p.extend_from_slice(&2i32.to_le_bytes());
                            p.push(1);
                            p.extend_from_slice(&10_000.5f64.to_le_bytes());
                            p.extend_from_slice(&100.0f64.to_le_bytes());
                            p.extend_from_slice(&250.25f64.to_le_bytes());
                            p.extend_from_slice(&10_250.25f64.to_le_bytes());
                            p.extend_from_slice(&500.0f64.to_le_bytes());
                            p.extend_from_slice(&9_750.25f64.to_le_bytes());
                            p.extend_from_slice(&2050.05f64.to_le_bytes());
                            p.extend_from_slice(&50.0f64.to_le_bytes());
                            p.extend_from_slice(&30.0f64.to_le_bytes());
                            p.extend_from_slice(&100.0f64.to_le_bytes());
                            p.extend_from_slice(&50.0f64.to_le_bytes());
                            p.extend_from_slice(&10_350.5f64.to_le_bytes());
                            p.extend_from_slice(&100.0f64.to_le_bytes());
                            p.extend_from_slice(&5.0f64.to_le_bytes());
                            for s in ["Test Account", "Demo-Server", "USD", "Test Broker"] {
                                p.extend_from_slice(&(s.len() as u32).to_le_bytes());
                                p.extend_from_slice(s.as_bytes());
                            }
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &p,
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::Ping as u16 => {
                            let mut p = Vec::new();
                            p.extend_from_slice(&1_700_000_000i64.to_le_bytes());
                            p.extend_from_slice(&42_000u64.to_le_bytes());
                            p.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &p,
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::SymTick as u16 => {
                            let sym = read_wire_str(&mut reader);
                            assert_eq!(sym, "EURUSD");
                            let tick = Mt5Tick {
                                time: 1_700_000_123,
                                bid: 1.0850,
                                ask: 1.0852,
                                last: 1.0851,
                                volume: 10,
                                flags: 0,
                                volume_real: 0.0,
                            };
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                as_bytes(&tick),
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::SymInfo as u16 => {
                            let sym = read_wire_str(&mut reader);
                            assert_eq!(sym, "EURUSD");
                            let info = Mt5SymInfo {
                                point: 0.00001,
                                digits: 5,
                                spread: 2,
                                bid: 1.0850,
                                ask: 1.0852,
                                ..Default::default()
                            };
                            let payload = symbol_payload(&info, "EURUSD");
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &payload,
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::Rates as u16 => {
                            let _sym = read_wire_str(&mut reader);
                            let _tf = reader.read_i32().unwrap();
                            let from = reader.read_i64().unwrap();
                            let _to = reader.read_i64().unwrap();
                            let _cap = reader.read_i32().unwrap();
                            let rate = Mt5Rate {
                                time: from,
                                open: 1.0800,
                                high: 1.0850,
                                low: 1.0790,
                                close: 1.0840,
                                volume: 120,
                                spread: 2,
                                _rv: 0,
                            };
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                as_bytes(&rate),
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::OrderSend as u16 => {
                            let _sym = read_wire_str(&mut reader);
                            let _otype = reader.read_i32().unwrap();
                            let vol = reader.read_f64().unwrap();
                            let res = if (vol - 0.1).abs() < 1e-9 {
                                (
                                    1,
                                    Mt5TradeResult {
                                        retcode: 10009,
                                        deal: 777,
                                        order: 888,
                                        volume: 0.1,
                                        price: 1.0852,
                                        ..Default::default()
                                    },
                                )
                            } else {
                                (
                                    0,
                                    Mt5TradeResult {
                                        retcode: 10019,
                                        ..Default::default()
                                    },
                                )
                            };
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                res.0,
                                req_id,
                                as_bytes(&res.1),
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::OrderClose as u16 => {
                            let ticket = reader.read_u64().unwrap();
                            let res = Mt5TradeResult {
                                retcode: 10009,
                                deal: 778,
                                order: ticket,
                                volume: 0.1,
                                price: 1.0860,
                                ..Default::default()
                            };
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                as_bytes(&res),
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::OrderModify as u16 => {
                            let ticket = reader.read_u64().unwrap();
                            let res = Mt5TradeResult {
                                retcode: 10009,
                                order: ticket,
                                ..Default::default()
                            };
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                as_bytes(&res),
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::PositionsGet as u16 => {
                            let mut pos = Mt5Position {
                                ticket: 888,
                                magic: 42,
                                volume: 0.1,
                                ..Default::default()
                            };
                            write_fixed_cstr(&mut pos.symbol, "EURUSD");
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                as_bytes(&pos),
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::OrdersGet as u16 => {
                            let mut ord = Mt5Order {
                                ticket: 999,
                                time_setup: 1_700_000_300,
                                time_setup_msc: 1_700_000_300_250,
                                time_expiration: 1_700_003_600,
                                order_type: 2,
                                type_time: 2,
                                type_filling: 1,
                                state: 4,
                                magic: 42,
                                position_id: 1001,
                                position_by_id: 2002,
                                reason: 3,
                                volume_initial: 0.2,
                                volume_current: 0.2,
                                price_open: 1.2500,
                                sl: 1.2400,
                                tp: 1.2600,
                                price_current: 1.2505,
                                price_stoplimit: 1.2495,
                                ..Default::default()
                            };
                            write_fixed_cstr(&mut ord.symbol, "GBPUSD");
                            write_fixed_cstr(&mut ord.comment, "cid:ord-1");
                            write_fixed_cstr(&mut ord.external_id, "EXT-999");
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                as_bytes(&ord),
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::DealsGet as u16 => {
                            let from = reader.read_i64().unwrap();
                            let to = reader.read_i64().unwrap();
                            let magic = reader.read_u64().unwrap();
                            let symbol = read_wire_str(&mut reader);
                            let ticket = reader.read_u64().unwrap();
                            let position = reader.read_u64().unwrap();
                            let offset = reader.read_i32().unwrap();
                            let max_items = reader.read_i32().unwrap();
                            assert_eq!(
                                (
                                    from,
                                    to,
                                    magic,
                                    symbol.as_str(),
                                    ticket,
                                    position,
                                    offset,
                                    max_items
                                ),
                                (
                                    1_699_999_000,
                                    1_700_001_000,
                                    0,
                                    "",
                                    0,
                                    0,
                                    0,
                                    DEAL_LIST_CAPACITY as i32
                                )
                            );
                            let mut deal = Mt5Deal {
                                ticket: 777,
                                order: 888,
                                position_id: 888,
                                magic: 42,
                                volume: 0.1,
                                ..Default::default()
                            };
                            write_fixed_cstr(&mut deal.symbol, "EURUSD");
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                as_bytes(&deal),
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::HistoryOrdersTotal as u16 => {
                            let from = reader.read_i64().unwrap();
                            let to = reader.read_i64().unwrap();
                            let status = if from < 0 {
                                -5
                            } else {
                                assert_eq!((from, to), (1_699_999_000, 1_700_001_000));
                                3
                            };
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                status,
                                req_id,
                                &[],
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::HistoryOrdersGet as u16 => {
                            let from = reader.read_i64().unwrap();
                            let to = reader.read_i64().unwrap();
                            let ticket = reader.read_u64().unwrap();
                            let position = reader.read_u64().unwrap();
                            let item_offset = reader.read_i32().unwrap();
                            let max_items = reader.read_i32().unwrap();
                            if from < 0 {
                                write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    -7,
                                    req_id,
                                    &[],
                                )
                                .await
                                .unwrap();
                            } else if ticket == 4097 {
                                write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    4097,
                                    req_id,
                                    &[],
                                )
                                .await
                                .unwrap();
                            } else {
                                assert_eq!((from, to), (1_699_999_000, 1_700_001_000));
                                assert_eq!(
                                    (ticket, position, item_offset, max_items),
                                    (0, 0, 0, 4096)
                                );
                                let mut ord = Mt5Order {
                                    ticket: 1001,
                                    time_setup: 1_700_000_300,
                                    time_setup_msc: 1_700_000_300_250,
                                    time_done: 1_700_000_400,
                                    time_done_msc: 1_700_000_400_750,
                                    time_expiration: 1_700_003_600,
                                    order_type: 2,
                                    type_time: 2,
                                    type_filling: 1,
                                    state: 4,
                                    magic: 42,
                                    position_id: 1001,
                                    position_by_id: 2002,
                                    reason: 3,
                                    volume_initial: 0.2,
                                    volume_current: 0.0,
                                    price_open: 1.2500,
                                    sl: 1.2400,
                                    tp: 1.2600,
                                    price_current: 1.2505,
                                    price_stoplimit: 1.2495,
                                    ..Default::default()
                                };
                                write_fixed_cstr(&mut ord.symbol, "GBPUSD");
                                write_fixed_cstr(&mut ord.comment, "history");
                                write_fixed_cstr(&mut ord.external_id, "EXT-1001");
                                write_frame(
                                    &mut server_stream,
                                    PacketKind::Response,
                                    cmd_id,
                                    1,
                                    req_id,
                                    as_bytes(&ord),
                                )
                                .await
                                .unwrap();
                            }
                        }
                        x if x == ProtocolCmd::SymbolsTotal as u16 => {
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                2,
                                req_id,
                                &[],
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::SymbolsGet as u16 => {
                            let _page = reader.read_u32().unwrap();
                            let _page_size = reader.read_u32().unwrap();
                            let info = Mt5SymInfo {
                                digits: 5,
                                ..Default::default()
                            };
                            let entry = symbol_payload(&info, "EURUSD");
                            let mut p = Vec::with_capacity(4 + entry.len());
                            p.extend_from_slice(&(entry.len() as u32).to_le_bytes());
                            p.extend_from_slice(&entry);
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &p,
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::SymbolSelect as u16 => {
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::CalendarEvents as u16 => {
                            let mut w = PayloadWriter::new();
                            w.push_u64(101);
                            w.push_i64(1_700_000_500);
                            w.push_str("US");
                            w.push_str("USD");
                            w.push_u8(3);
                            w.push_str("NFP");
                            w.push_f64(200.0);
                            w.push_u8(1);
                            w.push_f64(180.0);
                            w.push_u8(1);
                            w.push_f64(175.0);
                            w.push_u8(1);
                            w.push_u64(0);
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &w.into_bytes(),
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::CalendarCountries as u16 => {
                            let mut w = PayloadWriter::new();
                            w.push_str("US");
                            w.push_str("EU");
                            w.push_u32(0);
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &w.into_bytes(),
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::Shutdown as u16 => {
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await
                            .unwrap();
                            break;
                        }
                        _ => {
                            write_frame(
                                &mut server_stream,
                                PacketKind::Response,
                                cmd_id,
                                0,
                                req_id,
                                &[],
                            )
                            .await
                            .unwrap();
                        }
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "my-secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        let acct = TradingBackend::account_info(&client).unwrap();
        assert!((acct.balance - 10_000.5).abs() < 1e-6);
        assert_eq!(acct.currency, "USD");
        assert_eq!(acct.login, 12345);
        assert_eq!(acct.trade_mode, 2);
        assert_eq!(acct.leverage, 100.0);
        assert_eq!(acct.limit_orders, 50);
        assert_eq!(acct.margin_so_mode, 1);
        assert!(acct.trade_allowed);
        assert!(acct.trade_expert);
        assert_eq!(acct.margin_mode, 2);
        assert_eq!(acct.currency_digits, 2);
        assert!(acct.fifo_close);
        assert_eq!(acct.credit, 100.0);
        assert_eq!(acct.profit, 250.25);
        assert_eq!(acct.margin_free, 9_750.25);
        assert_eq!(acct.margin_level, 2050.05);
        assert_eq!(acct.margin_so_call, 50.0);
        assert_eq!(acct.margin_so_so, 30.0);
        assert_eq!(acct.margin_initial, 100.0);
        assert_eq!(acct.margin_maintenance, 50.0);
        assert_eq!(acct.assets, 10_350.5);
        assert_eq!(acct.liabilities, 100.0);
        assert_eq!(acct.commission_blocked, 5.0);
        assert_eq!(acct.name, "Test Account");
        assert_eq!(acct.server, "Demo-Server");
        assert_eq!(acct.company, "Test Broker");

        let ping = client.ping().unwrap();
        assert_eq!(ping.server_time_secs, 1_700_000_000);
        assert_eq!(ping.protocol, PROTOCOL_VERSION);

        let tick = client.symbol_tick("EURUSD").unwrap();
        assert!((tick.bid - 1.0850).abs() < 1e-6);

        let info = client.symbol_info("EURUSD").unwrap();
        assert_eq!(info.name, "EURUSD");
        assert_eq!(info.digits, 5);
        assert_eq!(info.spread, 2);

        let bars = client
            .copy_bars("EURUSD", Timeframe::M1, 1_700_000_000, 1_700_000_060)
            .unwrap();
        assert_eq!(bars.len(), 1);

        let ok_order = OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0800);
        let trade_res = TradingBackend::order_send(&client, &ok_order).unwrap();
        assert_eq!(trade_res.order, 888);

        let rej_order = OrderRequest::buy("EURUSD", 99.0).stop_loss(1.0800);
        let rej_err = client.order_send(&rej_order).unwrap_err();
        assert!(matches!(
            rej_err,
            Mt5Error::OrderSendFailed { retcode: 10019, .. }
        ));

        assert_eq!(client.order_close_with_magic(888, 42).unwrap().deal, 778);
        assert_eq!(
            client
                .order_close_with_deviation(888, 42, 10, 0.1)
                .unwrap()
                .deal,
            778
        );
        assert_eq!(
            client
                .order_modify_with_magic(
                    888,
                    42,
                    Level::Set(1.0810),
                    Level::Keep,
                    Level::Keep,
                    Level::Keep,
                    Level::Keep,
                )
                .unwrap()
                .order,
            888
        );

        assert_eq!(
            TradingBackend::positions_filtered(&client, None, None)
                .unwrap()
                .len(),
            1
        );
        let pending = client.pending_orders().unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].ticket, 999);
        assert_eq!(pending[0].time_setup_msc, 1_700_000_300_250);
        assert_eq!(pending[0].time_expiration, 1_700_003_600);
        assert_eq!(pending[0].order_type, OrderType::BuyLimit);
        assert_eq!(pending[0].type_time, 2);
        assert_eq!(pending[0].type_filling, 1);
        assert_eq!(pending[0].state, 4);
        assert_eq!(pending[0].position_id, 1001);
        assert_eq!(pending[0].position_by_id, 2002);
        assert_eq!(pending[0].reason, 3);
        assert_eq!(pending[0].price_stoplimit, 1.2495);
        assert_eq!(pending[0].external_id, "EXT-999");
        assert_eq!(client.deals(1_699_999_000, 1_700_001_000).unwrap().len(), 1);
        assert_eq!(
            client
                .history_orders_total(1_699_999_000, 1_700_001_000)
                .unwrap(),
            3
        );
        assert!(matches!(
            client.history_orders_total(-5, -1),
            Err(Mt5Error::HistoryOrdersTotalFailed(-5))
        ));
        let history_orders = client.history_orders(1_699_999_000, 1_700_001_000).unwrap();
        assert_eq!(history_orders.len(), 1);
        let ho = &history_orders[0];
        assert_eq!(ho.ticket, 1001);
        assert_eq!(ho.time_setup, 1_700_000_300);
        assert_eq!(ho.time_setup_msc, 1_700_000_300_250);
        assert_eq!(ho.time_done, 1_700_000_400);
        assert_eq!(ho.time_done_msc, 1_700_000_400_750);
        assert_eq!(ho.time_expiration, 1_700_003_600);
        assert_eq!(ho.order_type, OrderType::BuyLimit);
        assert_eq!(ho.type_time, 2);
        assert_eq!(ho.type_filling, 1);
        assert_eq!(ho.state, 4);
        assert_eq!(ho.magic, 42);
        assert_eq!(ho.position_id, 1001);
        assert_eq!(ho.position_by_id, 2002);
        assert_eq!(ho.reason, 3);
        assert_eq!(ho.volume_initial, 0.2);
        assert_eq!(ho.volume_current, 0.0);
        assert_eq!(ho.price_open, 1.2500);
        assert_eq!(ho.stop_loss, 1.2400);
        assert_eq!(ho.take_profit, 1.2600);
        assert_eq!(ho.price_current, 1.2505);
        assert_eq!(ho.price_stoplimit, 1.2495);
        assert_eq!(ho.symbol, "GBPUSD");
        assert_eq!(ho.comment, "history");
        assert_eq!(ho.external_id, "EXT-1001");
        assert!(matches!(
            client.history_orders_filtered(-5, -1, None, None),
            Err(Mt5Error::HistoryOrdersFailed(-7))
        ));
        assert!(matches!(
            client.history_orders_filtered(0, 0, Some(4097), Some(2002)),
            Err(Mt5Error::HistoryOrdersTruncated {
                returned: 4096,
                capacity: 4096
            })
        ));
        assert_eq!(client.symbols_total().unwrap(), 2);
        assert_eq!(client.symbols_page(0, 10).unwrap()[0].name, "EURUSD");
        client.symbol_select("EURUSD", true).unwrap();
        assert_eq!(client.calendar_events(0, 2_000_000_000).unwrap().len(), 1);
        assert_eq!(client.calendar_countries().unwrap(), vec!["US", "EU"]);
        assert_eq!(client.stats().unwrap().protocol, PROTOCOL_VERSION);

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn order_modify_pending_price_expiration_stoplimit() {
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        // Modify pending order ticket 999 with price, expiration, and stoplimit.
        let mod_res = client
            .order_modify_with_magic(
                999,
                42,
                Level::Keep,
                Level::Keep,
                Level::Set(1.0850),
                Level::Set(1_700_003_600.0),
                Level::Set(1.0830),
            )
            .unwrap();
        assert_eq!(mod_res.order, 999);
        assert_eq!(mod_res.price, 1.0850);

        // Client-side validation rejects a zero ticket before sending to the wire.
        let err = client
            .order_modify_with_magic(
                0,
                42,
                Level::Keep,
                Level::Keep,
                Level::Keep,
                Level::Keep,
                Level::Keep,
            )
            .unwrap_err();
        let is_expected = matches!(&err, Mt5Error::Other(msg) if msg == "Order ticket cannot be 0");
        assert!(
            is_expected,
            "expected 'Order ticket cannot be 0', got {err:?}"
        );

        client.shutdown().unwrap();
    }

    #[test]
    fn order_modify_fake_ea_rejects_invalid_input() {
        // Build a raw connection that returns status -1 for OrderModify, to verify the
        // error mapping.
        use crate::client::Mt5Client;
        use crate::protocol::{read_frame, write_frame};
        use crate::types::Level;
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        break;
                    } else if cmd_id == ProtocolCmd::OrderModify as u16 {
                        // Reject with status -1.
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            -1,
                            req_id,
                            &[],
                        )
                        .await;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        let err = client
            .order_modify_with_magic(
                999,
                42,
                Level::Keep,
                Level::Keep,
                Level::Keep,
                Level::Keep,
                Level::Keep,
            )
            .unwrap_err();
        let is_expected = matches!(&err, Mt5Error::OrderModifyFailed { ticket: 999, .. });
        assert!(
            is_expected,
            "expected OrderModifyFailed for ticket 999, got {err:?}"
        );

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }
    #[test]
    fn time_semantics_ping_returns_raw_server_time() {
        // M51 "Different by design": ping returns raw broker server time
        // (TimeTradeServer()), while terminal_info exposes the UTC conversion
        // settings so clients can verify how timestamps are interpreted.
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        // Ping returns raw broker server time, NOT UTC-converted.
        let ping = client.ping().unwrap();
        assert_eq!(ping.server_time_secs, 1_700_000_000);

        // Terminal info exposes the active time semantics.
        let term = client.terminal_info().unwrap();
        assert!(term.convert_to_utc);
        assert_eq!(term.server_time_convention, "new_york_dst");
        assert_eq!(term.server_utc_offset_seconds, 3 * 3600);

        client.shutdown().unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sync_client_inside_tokio_runtime_and_unknown_execution_and_events() {
        let (client_stream, mut server_stream) = tokio::io::duplex(32 * 1024);

        let server_task = tokio::spawn(async move {
            loop {
                let frame = match read_frame(&mut server_stream).await {
                    Ok(f) => f,
                    Err(_) => break,
                };
                let cmd_id = frame.header.id;
                let req_id = frame.header.request_id;
                if cmd_id == ProtocolCmd::SubscribeTicks as u16 {
                    write_frame(
                        &mut server_stream,
                        PacketKind::Response,
                        cmd_id,
                        1,
                        req_id,
                        &[],
                    )
                    .await
                    .unwrap();
                    let mut ev = Mt5TickEvent {
                        symbol: [0; 32],
                        time_msc: 1_700_000_000_000,
                        bid: 1.09,
                        ask: 1.0902,
                        last: 1.0901,
                        volume: 5,
                        flags: 0,
                        _pad: 0,
                        event_seq: 1,
                    };
                    write_fixed_cstr(&mut ev.symbol, "EURUSD");
                    write_frame(
                        &mut server_stream,
                        PacketKind::Event,
                        EventType::Tick as u16,
                        0,
                        0,
                        as_bytes(&ev),
                    )
                    .await
                    .unwrap();
                } else if cmd_id == ProtocolCmd::OrderSend as u16 {
                    // Simulate abrupt pipe drop after order was transmitted.
                    drop(server_stream);
                    break;
                }
            }
        });

        let client =
            Mt5Client::from_stream(client_stream, ConnectionConfig::default(), 0, "", "", false)
                .unwrap();
        {
            let mut sub = client.subscribe_ticks("EURUSD").unwrap();
            let tick = tokio::time::timeout(Duration::from_secs(2), sub.recv())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(tick.symbol, "EURUSD");
            assert!((tick.bid - 1.09).abs() < 1e-6);
            extern "C" fn noop_cb(_event_type: u16, _payload: *const u8, _payload_len: u32) {}
            assert_eq!(client.register_event_callback(noop_cb).unwrap(), 1);
            assert!(matches!(client.poll_event(10).unwrap(), Some((1, _))));
            assert!(client.poll_event(10).unwrap().is_none());
        }

        // Calling synchronous order_send directly inside #[tokio::test] must not panic
        // and must surface UnknownExecutionState on abrupt disconnect.
        let req = OrderRequest::buy("EURUSD", 0.1).stop_loss(1.08);
        let err = client.order_send(&req).unwrap_err();
        assert!(matches!(err, Mt5Error::UnknownExecutionState { .. }));

        server_task.await.unwrap();
    }

    #[test]
    fn handshake_rejects_bad_auth_and_disconnect() {
        for status_code in [-10, -1, 0] {
            let (client_stream, mut server_stream) = tokio::io::duplex(8 * 1024);
            let server_thread = std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                rt.block_on(async move {
                    let frame = read_frame(&mut server_stream).await.unwrap();
                    let cmd_id = frame.header.id;
                    assert_eq!(cmd_id, ProtocolCmd::Init as u16);
                    write_frame(
                        &mut server_stream,
                        PacketKind::Response,
                        frame.header.id,
                        status_code,
                        frame.header.request_id,
                        &[],
                    )
                    .await
                    .unwrap();
                });
            });

            let err = match Mt5Client::from_stream(
                client_stream,
                ConnectionConfig::default(),
                999_999,
                "wrong-secret",
                "Wrong-Server",
                true,
            ) {
                Ok(_) => panic!("expected handshake failure"),
                Err(e) => e,
            };
            assert!(
                matches!(err, Mt5Error::InitFailed(code) if code == status_code),
                "unexpected error: {err:?}"
            );
            server_thread.join().unwrap();
        }

        // Disconnection mid-handshake must fail closed with InitFailed(0).
        let (client_stream, mut server_stream) = tokio::io::duplex(8 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                let _ = read_frame(&mut server_stream).await;
                drop(server_stream);
            });
        });

        let err = match Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        ) {
            Ok(_) => panic!("expected disconnect failure"),
            Err(e) => e,
        };
        assert!(
            matches!(err, Mt5Error::InitFailed(0)),
            "unexpected error: {err:?}"
        );
        server_thread.join().unwrap();
    }

    #[test]
    fn order_send_disconnect_returns_unknown_execution_state_without_retry() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_srv = Arc::clone(&attempts);
        let (client_stream, mut server_stream) = tokio::io::duplex(16 * 1024);

        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await
                        .unwrap();
                    } else if cmd_id == ProtocolCmd::OrderSend as u16 {
                        attempts_srv.fetch_add(1, Ordering::SeqCst);
                        drop(server_stream);
                        break;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        let err = client
            .order_send(&OrderRequest::buy("EURUSD", 0.01).stop_loss(1.08))
            .unwrap_err();
        assert!(
            matches!(err, Mt5Error::UnknownExecutionState { .. }),
            "expected UnknownExecutionState, got {err:?}"
        );
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        assert!(!client.is_alive());
        server_thread.join().unwrap();
    }

    #[test]
    fn order_calc_margin_fake_ea_parity() {
        // Successful buy and sell calculations return the margin.
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        let buy_margin = client
            .order_calc_margin(TradeSide::Buy, "EURUSD", 0.1, 1.0850)
            .unwrap();
        let expected_buy = 0.1 * 1.0850 * 100_000.0 / 100.0;
        assert!((buy_margin - expected_buy).abs() < 1e-6);

        let sell_margin = client
            .order_calc_margin(TradeSide::Sell, "GBPUSD", 0.2, 1.2500)
            .unwrap();
        let expected_sell = 0.2 * 1.2500 * 100_000.0 / 100.0;
        assert!((sell_margin - expected_sell).abs() < 1e-6);

        client.shutdown().unwrap();
    }

    #[test]
    fn order_calc_profit_fake_ea_parity() {
        // Successful buy and sell profit calculations return the profit.
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        // Buy profit = (close - open) * volume * 100000.
        let buy_profit = client
            .order_calc_profit(TradeSide::Buy, "EURUSD", 0.1, 1.0850, 1.0900)
            .unwrap();
        let expected_buy = (1.0900 - 1.0850) * 0.1 * 100_000.0;
        assert!((buy_profit - expected_buy).abs() < 1e-6);

        // Sell profit = -(close - open) * volume * 100000.
        let sell_profit = client
            .order_calc_profit(TradeSide::Sell, "GBPUSD", 0.2, 1.2500, 1.2450)
            .unwrap();
        let expected_sell = -(1.2450 - 1.2500) * 0.2 * 100_000.0;
        assert!((sell_profit - expected_sell).abs() < 1e-6);

        client.shutdown().unwrap();
    }

    #[test]
    fn order_calc_profit_fake_ea_rejects_invalid_input() {
        // Build a raw connection that returns status -1 for OrderCalcProfit, to verify the
        // error mapping.
        use crate::client::Mt5Client;
        use crate::protocol::{read_frame, write_frame};
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        break;
                    } else if cmd_id == ProtocolCmd::OrderCalcProfit as u16 {
                        // Reject with status -1.
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            -1,
                            req_id,
                            &[],
                        )
                        .await;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        let err = client
            .order_calc_profit(TradeSide::Buy, "EURUSD", 0.1, 1.0850, 1.0900)
            .unwrap_err();
        assert!(
            matches!(err, Mt5Error::OrderCalcProfitFailed { status: -1, .. }),
            "expected OrderCalcProfitFailed(-1), got {err:?}"
        );

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn order_calc_margin_fake_ea_rejects_invalid_input() {
        // Build a raw connection that returns status -1 for OrderCalcMargin, to verify the
        // error mapping. (TradeSide only admits 0/1, so an invalid side can't be reached via
        // the safe API; a -1 status exercises the failure path instead.)
        use crate::client::Mt5Client;
        use crate::protocol::{read_frame, write_frame, PayloadReader};
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        break;
                    } else if cmd_id == ProtocolCmd::OrderCalcMargin as u16 {
                        let mut reader = PayloadReader::new(&frame.payload);
                        let _side = reader.read_u8().unwrap_or(0);
                        let _sym = read_wire_str(&mut reader);
                        let _vol = reader.read_f64().unwrap_or(0.0);
                        let _px = reader.read_f64().unwrap_or(0.0);
                        // Reject with status -1.
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            -1,
                            req_id,
                            &[],
                        )
                        .await;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        // Manually craft an invalid-side payload through the direct client path is not possible
        // via the safe API (TradeSide only allows 0/1), so instead verify that a -1 status maps
        // to OrderCalcMarginFailed by having the server return -1 for any request.
        let err = client
            .order_calc_margin(TradeSide::Buy, "EURUSD", 0.1, 1.0850)
            .unwrap_err();
        assert!(
            matches!(err, Mt5Error::OrderCalcMarginFailed { status: -1, .. }),
            "expected OrderCalcMarginFailed(-1), got {err:?}"
        );

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn order_check_fake_ea_parity() {
        // Successful buy and sell checks return OrderCheckResult.
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        let buy_check = client
            .order_check(TradeSide::Buy, "EURUSD", 0.1, 1.0850)
            .unwrap();
        assert_eq!(buy_check.retcode, 10009);
        assert_eq!(buy_check.balance, 10_000.0);
        assert_eq!(buy_check.equity, 10_000.0);
        assert_eq!(buy_check.profit, 0.0);
        let expected_margin = 0.1 * 1.0850 * 100_000.0 / 100.0;
        assert!((buy_check.margin - expected_margin).abs() < 1e-6);
        assert!((buy_check.margin_free - (10_000.0 - expected_margin)).abs() < 1e-6);
        assert_eq!(buy_check.comment, "OK");
        assert!(buy_check.is_ok());

        let sell_check = client
            .order_check(TradeSide::Sell, "GBPUSD", 0.2, 1.2500)
            .unwrap();
        assert_eq!(sell_check.retcode, 10009);
        let expected_margin_sell = 0.2 * 1.2500 * 100_000.0 / 100.0;
        assert!((sell_check.margin - expected_margin_sell).abs() < 1e-6);
        assert!(sell_check.is_ok());

        client.shutdown().unwrap();
    }

    #[test]
    fn order_check_fake_ea_rejects_invalid_input() {
        // Build a raw connection that returns status -1 for OrderCheck, to verify the
        // error mapping. (TradeSide only admits 0/1, so an invalid side can't be reached via
        // the safe API; a -1 status exercises the failure path instead.)
        use crate::client::Mt5Client;
        use crate::protocol::{read_frame, write_frame};
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        break;
                    } else if cmd_id == ProtocolCmd::OrderCheck as u16 {
                        // Reject with status -1.
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            -1,
                            req_id,
                            &[],
                        )
                        .await;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        // The server returns -1 for any OrderCheck request; verify error mapping.
        let err = client
            .order_check(TradeSide::Buy, "EURUSD", 0.1, 1.0850)
            .unwrap_err();
        assert!(
            matches!(err, Mt5Error::OrderCheckFailed { status: -1, .. }),
            "expected OrderCheckFailed(-1), got {err:?}"
        );

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn book_get_fake_ea_parity() {
        // Successful DOM snapshot returns typed OrderBookSnapshot with levels.
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        let snap = client.book_get("EURUSD").unwrap();
        assert_eq!(snap.symbol, "EURUSD");
        assert_eq!(snap.levels.len(), 4);

        // Bid levels: book_type=1, highest price first.
        assert_eq!(snap.levels[0].book_type, 1);
        assert!((snap.levels[0].price - 1.08490).abs() < 1e-6);
        assert!((snap.levels[0].volume - 10.0).abs() < 1e-6);
        assert!((snap.levels[0].volume_real - 10.0).abs() < 1e-6);
        assert_eq!(snap.levels[1].book_type, 1);
        assert!((snap.levels[1].price - 1.08480).abs() < 1e-6);
        assert!((snap.levels[1].volume - 20.0).abs() < 1e-6);

        // Ask levels: book_type=2, lowest price first.
        assert_eq!(snap.levels[2].book_type, 2);
        assert!((snap.levels[2].price - 1.08510).abs() < 1e-6);
        assert!((snap.levels[2].volume - 15.0).abs() < 1e-6);
        assert_eq!(snap.levels[3].book_type, 2);
        assert!((snap.levels[3].price - 1.08520).abs() < 1e-6);
        assert!((snap.levels[3].volume - 25.0).abs() < 1e-6);

        client.shutdown().unwrap();
    }

    #[test]
    fn book_get_fake_ea_rejects_empty_symbol() {
        // Build a raw connection where the fake EA rejects empty symbol for BookGet.
        use crate::client::Mt5Client;
        use crate::protocol::{read_frame, write_frame};
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        break;
                    } else if cmd_id == ProtocolCmd::BookGet as u16 {
                        // Reject with status -1 (empty symbol).
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            -1,
                            req_id,
                            &[],
                        )
                        .await;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        let err = client.book_get("").unwrap_err();
        assert!(
            matches!(err, Mt5Error::Other { .. }),
            "expected Mt5Error::Other, got {err:?}"
        );

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn book_get_rejects_count_exceeding_remaining_payload() {
        use crate::client::Mt5Client;
        use crate::protocol::{read_frame, write_frame};
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        break;
                    } else if cmd_id == ProtocolCmd::BookGet as u16 {
                        let payload = u32::MAX.to_le_bytes();
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &payload,
                        )
                        .await;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        let err = client.book_get("EURUSD").unwrap_err();
        assert!(
            matches!(&err, Mt5Error::Other(msg) if msg.contains("book snapshot payload too short")),
            "expected book snapshot payload error, got {err:?}"
        );

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn order_send_async_write_timeout_maps_to_unknown_execution_state() {
        use crate::client::Mt5Client;
        use crate::protocol::{read_frame, write_frame};
        let (client_stream, mut server_stream) = tokio::io::duplex(32);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                let init = read_frame(&mut server_stream).await.unwrap();
                let mut init_payload = [0u8; 8];
                init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                write_frame(
                    &mut server_stream,
                    PacketKind::Response,
                    init.header.id,
                    1,
                    init.header.request_id,
                    &init_payload,
                )
                .await
                .unwrap();
                // Stop reading so the client's async order write stalls.
                tokio::time::sleep(Duration::from_millis(250)).await;
            });
        });

        let config = ConnectionConfig {
            order_timeout: Duration::from_millis(50),
            ..ConnectionConfig::default()
        };
        let client =
            Mt5Client::from_stream(client_stream, config, 12345, "secret", "Demo-Server", true)
                .unwrap();

        let mut req = OrderRequest::buy("EURUSD", 0.01);
        req.client_order_id = Some("cid-timeout".to_string());
        let err = client.order_send_async(&req).unwrap_err();
        assert!(
            matches!(
                &err,
                Mt5Error::UnknownExecutionState {
                    symbol,
                    client_order_id: Some(client_order_id),
                    ..
                } if symbol == "EURUSD" && client_order_id == "cid-timeout"
            ),
            "expected UnknownExecutionState with order identity, got {err:?}"
        );
        assert!(!client.is_alive());
        server_thread.join().unwrap();
    }

    #[test]
    fn order_send_uses_basic_validation_only_not_stop_loss() {
        // Mt5Client::order_send uses plain validate(), so an order without SL
        // passes client-side validation; the EA's InpRequireStopLoss decides.
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();
        let unprotected = OrderRequest::buy("EURUSD", 0.1); // stop_loss = 0.0
                                                            // Client-side validation passes; wire round-trip to FakeEaServer succeeds.
        let trade_res = client.order_send(&unprotected).unwrap();
        assert_eq!(trade_res.order, 1000);
        client.shutdown().unwrap();
    }

    #[test]
    fn order_send_with_stop_loss_still_works() {
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();
        let protected = OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0800);
        let trade_res = client.order_send(&protected).unwrap();
        assert_eq!(trade_res.order, 1000);
        client.shutdown().unwrap();
    }

    #[test]
    fn order_send_wire_encodes_optional_request_fields() {
        use crate::types::{OrderTypeTime, TradeAction};
        use std::sync::mpsc;

        let (tx, rx) = mpsc::channel::<(u8, f64, u8, u64, u64, u8)>();
        let (client_stream, mut server_stream) = tokio::io::duplex(16 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        break;
                    } else if cmd_id == ProtocolCmd::OrderSend as u16 {
                        let mut reader = PayloadReader::new(&frame.payload);
                        let _sym = read_wire_str(&mut reader);
                        let _otype = reader.read_i32().unwrap();
                        let _vol = reader.read_f64().unwrap();
                        let _price = reader.read_f64().unwrap();
                        let _sl = reader.read_f64().unwrap();
                        let _tp = reader.read_f64().unwrap();
                        let _comment = read_wire_str(&mut reader);
                        let _dev = reader.read_u32().unwrap();
                        let _exp = reader.read_i64().unwrap();
                        let _magic = reader.read_u64().unwrap();
                        let filling = reader.read_u8().unwrap();
                        let stop_limit = reader.read_f64().unwrap();
                        let type_time = reader.read_u8().unwrap();
                        let position = reader.read_u64().unwrap();
                        let position_by = reader.read_u64().unwrap();
                        let trade_action = reader.read_u8().unwrap();
                        assert_eq!(reader.remaining(), 0);
                        tx.send((
                            filling,
                            stop_limit,
                            type_time,
                            position,
                            position_by,
                            trade_action,
                        ))
                        .unwrap();

                        let res = Mt5TradeResult {
                            retcode: 10009,
                            ..Default::default()
                        };
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            as_bytes(&res),
                        )
                        .await;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        let req = OrderRequest::buy("EURUSD", 0.1)
            .stop_loss(1.0800)
            .stop_limit(1.0790)
            .type_filling(FillingMode::Ioc)
            .type_time(OrderTypeTime::SpecifiedDay)
            .expiration(1_800_000_000)
            .position(555)
            .position_by(666)
            .trade_action(TradeAction::CloseBy);
        let res = client.order_send(&req).unwrap();
        assert_eq!(res.retcode, 10009);

        let (filling, stop_limit, type_time, position, position_by, trade_action) =
            rx.recv().unwrap();
        assert_eq!(filling, FillingMode::Ioc.wire_code());
        assert!((stop_limit - 1.0790).abs() < 1e-9);
        assert_eq!(type_time, OrderTypeTime::SpecifiedDay.wire_code());
        assert_eq!(position, 555);
        assert_eq!(position_by, 666);
        assert_eq!(trade_action, TradeAction::CloseBy.wire_code());

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn order_send_wire_encodes_stop_limit_order_types() {
        use crate::types::OrderType;

        let (tx, rx) = std::sync::mpsc::channel::<(i32, f64)>();
        let (client_stream, mut server_stream) = tokio::io::duplex(16 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        break;
                    } else if cmd_id == ProtocolCmd::OrderSend as u16 {
                        let mut reader = PayloadReader::new(&frame.payload);
                        let _sym = read_wire_str(&mut reader);
                        let otype = reader.read_i32().unwrap();
                        let _vol = reader.read_f64().unwrap();
                        let _price = reader.read_f64().unwrap();
                        let _sl = reader.read_f64().unwrap();
                        let _tp = reader.read_f64().unwrap();
                        let _comment = read_wire_str(&mut reader);
                        let _dev = reader.read_u32().unwrap();
                        let _exp = reader.read_i64().unwrap();
                        let _magic = reader.read_u64().unwrap();
                        let _filling = reader.read_u8().unwrap();
                        let stop_limit = reader.read_f64().unwrap();
                        let _type_time = reader.read_u8().unwrap();
                        let _position = reader.read_u64().unwrap();
                        let _position_by = reader.read_u64().unwrap();
                        let _trade_action = reader.read_u8().unwrap();
                        assert_eq!(reader.remaining(), 0);
                        tx.send((otype, stop_limit)).unwrap();

                        let res = Mt5TradeResult {
                            retcode: 10008,
                            order: 777,
                            ..Default::default()
                        };
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            as_bytes(&res),
                        )
                        .await;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        // Buy Stop Limit: pending order with a stop limit (trigger) price below the entry price.
        let buy_req = OrderRequest::pending("EURUSD", OrderType::BuyStopLimit, 0.1, 1.0850)
            .stop_limit(1.0840);
        let buy_res = client.order_send(&buy_req).unwrap();
        assert_eq!(buy_res.retcode, 10008);
        assert_eq!(buy_res.order, 777);

        let (otype, sl) = rx.recv().unwrap();
        assert_eq!(otype, OrderType::BuyStopLimit as i32);
        assert!((sl - 1.0840).abs() < 1e-9);

        // Sell Stop Limit: pending order with a stop limit (trigger) price above the entry price.
        let sell_req = OrderRequest::pending("EURUSD", OrderType::SellStopLimit, 0.1, 1.0820)
            .stop_limit(1.0830);
        let sell_res = client.order_send(&sell_req).unwrap();
        assert_eq!(sell_res.retcode, 10008);
        assert_eq!(sell_res.order, 777);

        let (otype, sl) = rx.recv().unwrap();
        assert_eq!(otype, OrderType::SellStopLimit as i32);
        assert!((sl - 1.0830).abs() < 1e-9);

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn kill_switch_status_fake_ea_parity() {
        // Fresh FakeEaServer starts with kill switch Disabled and zero blocked orders.
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        let status = client.kill_switch_status().unwrap();
        assert_eq!(status.state, KillSwitchState::Disabled);
        assert_eq!(status.orders_blocked, 0);
        assert_eq!(status.reason, "");

        client.shutdown().unwrap();
    }

    #[test]
    fn kill_switch_set_enable_then_status() {
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        // Enable the kill switch.
        client
            .kill_switch_set(KillSwitchState::Enabled, "risk limit breached")
            .unwrap();

        // Status should reflect Enabled state.
        let status = client.kill_switch_status().unwrap();
        assert_eq!(status.state, KillSwitchState::Enabled);
        assert_eq!(status.reason, "risk limit breached");

        // Disable again.
        client
            .kill_switch_set(KillSwitchState::Disabled, "cleared")
            .unwrap();
        let status = client.kill_switch_status().unwrap();
        assert_eq!(status.state, KillSwitchState::Disabled);
        assert_eq!(status.reason, "cleared");

        client.shutdown().unwrap();
    }

    #[test]
    fn kill_switch_blocks_order_send() {
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        // Enable kill switch before sending an order.
        client
            .kill_switch_set(KillSwitchState::Enabled, "testing block")
            .unwrap();

        // Order send should be rejected by the fake EA's kill switch.
        let err = client
            .order_send(&OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0800))
            .unwrap_err();
        assert!(
            matches!(err, Mt5Error::OrderSendFailed { .. }),
            "expected OrderSendFailed when kill switch blocks, got {err:?}"
        );

        // Status should show one blocked order.
        let status = client.kill_switch_status().unwrap();
        assert_eq!(status.state, KillSwitchState::Enabled);
        assert_eq!(status.orders_blocked, 1);
        assert_eq!(status.reason, "testing block");

        client.shutdown().unwrap();
    }

    #[test]
    fn kill_switch_trip_then_status() {
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        client
            .kill_switch_set(KillSwitchState::Tripped, "auto-trip on risk breach")
            .unwrap();

        let status = client.kill_switch_status().unwrap();
        assert_eq!(status.state, KillSwitchState::Tripped);
        assert_eq!(status.reason, "auto-trip on risk breach");
        assert!(status.state.is_blocking());

        client.shutdown().unwrap();
    }

    #[test]
    fn kill_switch_rejects_invalid_status() {
        // Build a raw connection that returns status -1 for KillSwitch, to verify error mapping.
        use crate::client::Mt5Client;
        use crate::protocol::{read_frame, write_frame};
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        // Advertise capabilities including CAP_KILL_SWITCH and protocol version.
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4]
                            .copy_from_slice(&crate::ffi::CAP_KILL_SWITCH.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        break;
                    } else if cmd_id == ProtocolCmd::KillSwitch as u16 {
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            -1,
                            req_id,
                            &[],
                        )
                        .await;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        let err = client
            .kill_switch_set(KillSwitchState::Enabled, "test")
            .unwrap_err();
        assert!(
            matches!(err, Mt5Error::KillSwitchRejected { .. }),
            "expected KillSwitchRejected, got {err:?}"
        );

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn order_send_batch_fake_ea_parity() {
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();

        // Empty batch is a no-op returning an empty Vec.
        assert!(client.order_send_batch(&[]).unwrap().is_empty());

        let requests = vec![
            OrderRequest::buy("EURUSD", 0.1)
                .stop_loss(1.0800)
                .magic(101),
            OrderRequest::sell("GBPUSD", 0.2)
                .stop_loss(1.2900)
                .magic(102),
            OrderRequest::pending("EURUSD", OrderType::BuyLimit, 0.15, 1.0750).magic(103),
        ];
        let results = client.order_send_batch(&requests).unwrap();
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].retcode, 10009);
        assert_eq!(results[1].retcode, 10009);
        assert_eq!(results[2].retcode, 10008);
        assert_ne!(results[0].order, results[1].order);

        let positions = client.positions().unwrap();
        assert_eq!(positions.len(), 2);
        let pending = client.pending_orders().unwrap();
        assert_eq!(pending.len(), 1);

        client.shutdown().unwrap();
    }

    #[test]
    fn order_send_batch_rejects_over_cap() {
        let client = crate::testing::FakeEaServer::connect(Default::default()).unwrap();
        let requests = vec![OrderRequest::buy("EURUSD", 0.01); MAX_BATCH_ORDERS + 1];
        let err = client.order_send_batch(&requests).unwrap_err();
        assert!(err.to_string().contains("exceeds maximum"));
        client.shutdown().unwrap();
    }

    #[test]
    fn order_send_batch_partial_failure_returns_per_entry_retcodes() {
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                while let Ok(frame) = read_frame(&mut server_stream).await {
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    let payload = frame.payload;
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &[],
                        )
                        .await;
                        break;
                    } else if cmd_id == ProtocolCmd::OrderSendBatch as u16 {
                        let mut reader = PayloadReader::new(&payload);
                        let count = reader.read_u32().unwrap();
                        assert_eq!(count, 3);

                        let mut resp = Vec::new();
                        resp.extend_from_slice(&count.to_le_bytes());

                        // Entry 0: filled (10009)
                        let ok = Mt5TradeResult {
                            retcode: 10009,
                            deal: 10,
                            order: 11,
                            position: 11,
                            volume: 0.1,
                            price: 1.1,
                            ..Default::default()
                        };
                        let ok_bytes = unsafe {
                            std::slice::from_raw_parts(
                                (&ok as *const Mt5TradeResult) as *const u8,
                                std::mem::size_of::<Mt5TradeResult>(),
                            )
                        };
                        resp.extend_from_slice(&(ok_bytes.len() as u16).to_le_bytes());
                        resp.extend_from_slice(ok_bytes);

                        // Entry 1: broker rejection (10019 NO_MONEY)
                        let rej = Mt5TradeResult {
                            retcode: 10019,
                            ..Default::default()
                        };
                        let rej_bytes = unsafe {
                            std::slice::from_raw_parts(
                                (&rej as *const Mt5TradeResult) as *const u8,
                                std::mem::size_of::<Mt5TradeResult>(),
                            )
                        };
                        resp.extend_from_slice(&(rej_bytes.len() as u16).to_le_bytes());
                        resp.extend_from_slice(rej_bytes);

                        // Entry 2: EA preflight rejection (0-byte entry)
                        resp.extend_from_slice(&0u16.to_le_bytes());

                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &resp,
                        )
                        .await;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            true,
        )
        .unwrap();

        let requests = vec![
            OrderRequest::buy("EURUSD", 0.1),
            OrderRequest::buy("EURUSD", 100.0),
            OrderRequest::buy("INVALID", 0.1),
        ];
        let results = client.order_send_batch(&requests).unwrap();
        assert_eq!(results.len(), 3);
        assert!(results[0].is_success());
        assert_eq!(results[0].retcode, 10009);
        assert!(!results[1].is_success());
        assert_eq!(results[1].retcode, 10019);
        assert!(!results[2].is_success());
        assert_eq!(results[2].retcode, 0);

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn order_send_batch_falls_back_when_cap_batch_absent() {
        let cfg = crate::testing::FakeEaConfig {
            capabilities: SUPPORTED_CAPABILITIES & !CAP_BATCH,
            ..Default::default()
        };
        let client = crate::testing::FakeEaServer::connect(cfg).unwrap();

        let requests = vec![
            OrderRequest::buy("EURUSD", 0.1).stop_loss(1.0800),
            OrderRequest::sell("GBPUSD", 0.2).stop_loss(1.2900),
        ];
        let results = client.order_send_batch(&requests).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].retcode, 10009);
        assert_eq!(results[1].retcode, 10009);
        assert_eq!(client.positions().unwrap().len(), 2);

        client.shutdown().unwrap();
    }

    #[test]
    fn command_pipe_routing_matrix() {
        for cmd in [
            ProtocolCmd::Init,
            ProtocolCmd::Shutdown,
            ProtocolCmd::SubscribeTicks,
            ProtocolCmd::UnsubscribeTicks,
            ProtocolCmd::SubscribeTrade,
            ProtocolCmd::UnsubscribeTrade,
            ProtocolCmd::SubscribeBook,
            ProtocolCmd::UnsubscribeBook,
            ProtocolCmd::SubscribeBars,
            ProtocolCmd::UnsubscribeBars,
            ProtocolCmd::Stats,
            ProtocolCmd::TerminalInfo,
            ProtocolCmd::Version,
        ] {
            assert!(
                !command_pipe_handles(cmd),
                "{cmd:?} must stay on the EA event pipe"
            );
        }
        for cmd in [
            ProtocolCmd::Ping,
            ProtocolCmd::Account,
            ProtocolCmd::OrderSend,
            ProtocolCmd::OrderSendBatch,
            ProtocolCmd::OrderClose,
            ProtocolCmd::OrderCloseBy,
            ProtocolCmd::OrderModify,
            ProtocolCmd::OrderCheck,
            ProtocolCmd::OrderCalcMargin,
            ProtocolCmd::OrderCalcProfit,
            ProtocolCmd::Rates,
            ProtocolCmd::RatesFrom,
            ProtocolCmd::RatesFromPos,
            ProtocolCmd::SymTick,
            ProtocolCmd::SymInfo,
            ProtocolCmd::PositionsGet,
            ProtocolCmd::OrdersGet,
            ProtocolCmd::DealsGet,
            ProtocolCmd::SymbolsTotal,
            ProtocolCmd::SymbolsGet,
            ProtocolCmd::SymbolSelect,
            ProtocolCmd::CalendarEvents,
            ProtocolCmd::CalendarCountries,
            ProtocolCmd::HistoryOrdersTotal,
            ProtocolCmd::HistoryOrdersGet,
            ProtocolCmd::BookGet,
            ProtocolCmd::KillSwitch,
            ProtocolCmd::TicksFrom,
            ProtocolCmd::TicksRange,
        ] {
            assert!(
                command_pipe_handles(cmd),
                "{cmd:?} must use the service command pipe"
            );
        }
    }

    #[test]
    fn split_pipe_routes_queries_and_shutdown_across_both_pipes() {
        let (main_client, mut main_server) = tokio::io::duplex(64 * 1024);
        let (cmd_client, mut cmd_server) = tokio::io::duplex(64 * 1024);
        let main_seen = Arc::new(Mutex::new(Vec::new()));
        let cmd_seen = Arc::new(Mutex::new(Vec::new()));

        // split_pipe must be false so handshake() does not try to open a real
        // named pipe (\\\\.\\pipe\\mt5bridge_cmd) on Windows; the test wires
        // cmd_conn manually below, and connection_for() routes cmd pipe
        // commands to it regardless of the split_pipe flag.
        let config = ConnectionConfig::default();
        #[cfg(windows)]
        let config = {
            let mut config = config;
            config.split_pipe = false;
            config
        };

        let main_seen_srv = Arc::clone(&main_seen);
        let main_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                loop {
                    let frame = match read_frame(&mut main_server).await {
                        Ok(f) => f,
                        Err(_) => break,
                    };
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    main_seen_srv.lock().unwrap().push(cmd_id);
                    match cmd_id {
                        x if x == ProtocolCmd::Init as u16 => {
                            let mut init_payload = [0u8; 8];
                            init_payload[0..4].copy_from_slice(
                                &(SUPPORTED_CAPABILITIES | CAP_SPLIT_PIPE).to_le_bytes(),
                            );
                            init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                            write_frame(
                                &mut main_server,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &init_payload,
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::Version as u16 => {
                            let mut payload = Vec::new();
                            payload.extend_from_slice(&1234i32.to_le_bytes());
                            payload.extend_from_slice(&5678i32.to_le_bytes());
                            let date = b"Dec 23 2026";
                            payload.extend_from_slice(&(date.len() as u32).to_le_bytes());
                            payload.extend_from_slice(date);
                            write_frame(
                                &mut main_server,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &payload,
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::Shutdown as u16 => {
                            write_frame(
                                &mut main_server,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await
                            .unwrap();
                            break;
                        }
                        _ => {
                            write_frame(
                                &mut main_server,
                                PacketKind::Response,
                                cmd_id,
                                -1,
                                req_id,
                                &[],
                            )
                            .await
                            .unwrap();
                        }
                    }
                }
            });
        });

        let cmd_seen_srv = Arc::clone(&cmd_seen);
        let cmd_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                loop {
                    let frame = match read_frame(&mut cmd_server).await {
                        Ok(f) => f,
                        Err(_) => break,
                    };
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    cmd_seen_srv.lock().unwrap().push(cmd_id);
                    match cmd_id {
                        x if x == ProtocolCmd::Init as u16 => {
                            let mut init_payload = [0u8; 8];
                            init_payload[0..4]
                                .copy_from_slice(&SUPPORTED_CAPABILITIES.to_le_bytes());
                            init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                            write_frame(
                                &mut cmd_server,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &init_payload,
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::Ping as u16 => {
                            let mut payload = Vec::new();
                            payload.extend_from_slice(&1_700_000_000i64.to_le_bytes());
                            payload.extend_from_slice(&42_000u64.to_le_bytes());
                            payload.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                            write_frame(
                                &mut cmd_server,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &payload,
                            )
                            .await
                            .unwrap();
                        }
                        x if x == ProtocolCmd::Shutdown as u16 => {
                            write_frame(
                                &mut cmd_server,
                                PacketKind::Response,
                                cmd_id,
                                1,
                                req_id,
                                &[],
                            )
                            .await
                            .unwrap();
                            break;
                        }
                        _ => {
                            write_frame(
                                &mut cmd_server,
                                PacketKind::Response,
                                cmd_id,
                                -1,
                                req_id,
                                &[],
                            )
                            .await
                            .unwrap();
                        }
                    }
                }
            });
        });

        let mut client =
            Mt5Client::from_stream(main_client, config, 12345, "secret", "Demo-Server", true)
                .unwrap();

        let cmd_conn = Arc::new(
            client
                .direct
                .runtime
                .block_on(async move {
                    PipeConnection::from_stream_with_priority(
                        cmd_client,
                        ConnectionConfig::default(),
                        None,
                        None,
                    )
                })
                .unwrap(),
        );
        perform_handshake(
            &cmd_conn,
            &DirectAuth {
                login: 12345,
                password: "secret",
                server: "Demo-Server",
            },
            "secret",
            &client.direct.runtime,
        )
        .unwrap();
        client.direct.cmd_conn = Some(cmd_conn);

        let ping = client.ping().unwrap();
        assert_eq!(ping.protocol, PROTOCOL_VERSION);
        let version = client.version().unwrap();
        assert_eq!(version.build, 1234);
        assert_eq!(version.mql_build, 5678);
        assert_eq!(version.release_date, "Dec 23 2026");

        client.shutdown().unwrap();
        main_thread.join().unwrap();
        cmd_thread.join().unwrap();

        assert_eq!(
            *main_seen.lock().unwrap(),
            vec![
                ProtocolCmd::Init as u16,
                ProtocolCmd::Version as u16,
                ProtocolCmd::Shutdown as u16,
            ]
        );
        assert_eq!(
            *cmd_seen.lock().unwrap(),
            vec![
                ProtocolCmd::Init as u16,
                ProtocolCmd::Ping as u16,
                ProtocolCmd::Shutdown as u16,
            ]
        );
    }

    #[cfg(windows)]
    #[test]
    fn split_pipe_command_pipe_unavailable_fails_closed() {
        use crate::testing::{FakeEaConfig, FakeEaServer};

        let config = FakeEaConfig {
            capabilities: SUPPORTED_CAPABILITIES | CAP_SPLIT_PIPE,
            ..Default::default()
        };

        let err = match FakeEaServer::connect(config) {
            Err(e) => e,
            Ok(_) => panic!("expected ConfigError about split-pipe command pipe unavailable"),
        };
        assert!(
            matches!(&err, Mt5Error::ConfigError(msg) if msg.contains("split-pipe mode is enabled")),
            "expected ConfigError about split-pipe command pipe unavailable, got {err:?}"
        );
    }

    #[test]
    fn order_send_async_validates_locally_and_receives_structured_rejection_event() {
        let (client_stream, mut server_stream) = tokio::io::duplex(64 * 1024);
        let seen_cmds = Arc::new(std::sync::Mutex::new(Vec::<u16>::new()));
        let seen_cmds_srv = Arc::clone(&seen_cmds);

        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                loop {
                    let frame = match read_frame(&mut server_stream).await {
                        Ok(f) => f,
                        Err(_) => break,
                    };
                    let cmd_id = frame.header.id;
                    let req_id = frame.header.request_id;
                    seen_cmds_srv.lock().unwrap().push(cmd_id);
                    if cmd_id == ProtocolCmd::Init as u16 {
                        let mut init_payload = [0u8; 8];
                        init_payload[0..4].copy_from_slice(&0u32.to_le_bytes());
                        init_payload[4..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &init_payload,
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::SubscribeTrade as u16 {
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &[],
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::OrderSend as u16 {
                        // Simulate EA rejecting an async order with structured EVENT_TRADE
                        let mut raw = Mt5TradeEvent {
                            trans_type: WTX_REQUEST,
                            order_type: 0,
                            volume: 0.1,
                            _pad: 10016, // TRADE_RETCODE_INVALID_STOPS
                            event_seq: 1,
                            ..Default::default()
                        };
                        write_fixed_cstr(&mut raw.symbol, "EURUSD");
                        write_fixed_cstr(&mut raw.comment, "[cid123]");
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Event,
                            EventType::Trade as u16,
                            0,
                            req_id,
                            as_bytes(&raw),
                        )
                        .await;
                    } else if cmd_id == ProtocolCmd::Shutdown as u16 {
                        let _ = write_frame(
                            &mut server_stream,
                            PacketKind::Response,
                            cmd_id,
                            1,
                            req_id,
                            &[],
                        )
                        .await;
                        break;
                    }
                }
            });
        });

        let client = Mt5Client::from_stream(
            client_stream,
            ConnectionConfig::default(),
            12345,
            "secret",
            "Demo-Server",
            false,
        )
        .unwrap();

        let mut rx = client.subscribe_trade().unwrap();

        // 1. Invalid request (zero volume) must fail locally without hitting the pipe.
        let invalid_req = OrderRequest {
            symbol: "EURUSD".to_string(),
            order_type: OrderType::Buy,
            volume: 0.0,
            price: 0.0,
            stop_loss: 1.0800,
            take_profit: 1.0900,
            deviation: Some(10),
            comment: String::new(),
            magic: None,
            client_order_id: Some("bad-async".to_string()),
            expiration: None,
            type_filling: None,
            stop_limit: 0.0,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        };
        assert!(client.order_send_async(&invalid_req).is_err());
        assert!(
            !seen_cmds
                .lock()
                .unwrap()
                .contains(&(ProtocolCmd::OrderSend as u16)),
            "invalid async request must not be transmitted"
        );

        // 2. Valid request that EA rejects emits a structured TradeEvent with request_id & retcode.
        let valid_req = OrderRequest {
            symbol: "EURUSD".to_string(),
            order_type: OrderType::Buy,
            volume: 0.1,
            price: 0.0,
            stop_loss: 1.0800,
            take_profit: 1.0900,
            deviation: Some(10),
            comment: String::new(),
            magic: None,
            client_order_id: Some("cid123".to_string()),
            expiration: None,
            type_filling: None,
            stop_limit: 0.0,
            type_time: None,
            position: None,
            position_by: None,
            trade_action: None,
        };
        let req_id = client.order_send_async(&valid_req).unwrap();
        let ev = client
            .direct
            .runtime
            .block_on(async move {
                tokio::time::timeout(Duration::from_secs(2), rx.recv_checked()).await
            })
            .expect("rejection event must arrive before timeout")
            .expect("trade stream must not lag")
            .expect("trade channel must remain open")
            .expect("trade event must be present");

        assert_eq!(ev.request_id, req_id);
        assert_eq!(ev.retcode, 10016);
        assert_eq!(ev.trans_type, WTX_REQUEST);
        assert!(ev.is_rejection());
        assert_eq!(ev.symbol, "EURUSD");
        assert_eq!(ev.comment, "[cid123]");

        client.shutdown().unwrap();
        server_thread.join().unwrap();
    }
}
