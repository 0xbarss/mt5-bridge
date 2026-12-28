use crate::client::pipe::validate_pipe_name;
use crate::client::Mt5Client;
use crate::error::{Mt5Error, Result};
use crate::transport::ConnectionConfig;
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, RwLock};
use tokio::io::{AsyncRead, AsyncWrite};

/// Logical identifier for a managed MT5 terminal connection.
pub type TerminalId = String;

/// Configuration for connecting and registering an MT5 terminal in [`Mt5Manager`].
#[derive(Clone)]
pub struct TerminalConfig {
    pub id: TerminalId,
    pub pipe_name: String,
    pub login: i64,
    pub password: String,
    pub server: String,
    pub connection: ConnectionConfig,
}

impl std::fmt::Debug for TerminalConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TerminalConfig")
            .field("id", &self.id)
            .field("pipe_name", &self.pipe_name)
            .field("login", &self.login)
            .field("password", &"<redacted>")
            .field("server", &self.server)
            .field("connection", &self.connection)
            .finish()
    }
}

impl TerminalConfig {
    /// Create a terminal configuration with an identifier and pipe name.
    pub fn new(id: impl Into<String>, pipe_name: impl Into<String>) -> Self {
        let pipe_name = pipe_name.into();
        let connection = ConnectionConfig {
            pipe_name: pipe_name.clone(),
            ..ConnectionConfig::default()
        };
        Self {
            id: id.into(),
            pipe_name,
            login: 0,
            password: String::new(),
            server: String::new(),
            connection,
        }
    }

    /// Set MT5 account login, password/pipe secret, and broker server name.
    pub fn with_credentials(
        mut self,
        login: i64,
        password: impl Into<String>,
        server: impl Into<String>,
    ) -> Self {
        self.login = login;
        self.password = password.into();
        self.server = server.into();
        self
    }

    /// Set the shared pipe secret token used during EA handshake.
    pub fn with_secret(mut self, secret: impl Into<String>) -> Self {
        self.password = secret.into();
        self
    }

    /// Override transport timeouts and retry settings while preserving `self.pipe_name`.
    pub fn with_connection_config(mut self, config: ConnectionConfig) -> Self {
        self.connection = ConnectionConfig {
            pipe_name: self.pipe_name.clone(),
            ..config
        };
        self
    }

    /// Build the effective [`ConnectionConfig`] for this terminal.
    pub fn effective_connection_config(&self) -> ConnectionConfig {
        ConnectionConfig {
            pipe_name: self.pipe_name.clone(),
            ..self.connection.clone()
        }
    }
}

/// Point-in-time status snapshot for a terminal registered in [`Mt5Manager`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalStatus {
    pub id: TerminalId,
    pub pipe_name: String,
    pub alive: bool,
    pub connected_at_unix: i64,
}

/// Handle to a managed terminal connection owned by [`Mt5Manager`].
#[derive(Clone)]
pub struct TerminalHandle {
    id: TerminalId,
    pipe_name: String,
    client: Arc<Mt5Client>,
    connected_at_unix: i64,
}

impl TerminalHandle {
    /// Returns the terminal's logical identifier.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns the terminal's configured pipe name.
    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    /// Returns the underlying shared [`Mt5Client`].
    pub fn client(&self) -> &Arc<Mt5Client> {
        &self.client
    }

    /// Returns the Unix timestamp (seconds) when the terminal was registered.
    pub fn connected_at_unix(&self) -> i64 {
        self.connected_at_unix
    }

    /// Returns a status snapshot for this terminal.
    pub fn status(&self) -> TerminalStatus {
        TerminalStatus {
            id: self.id.clone(),
            pipe_name: self.pipe_name.clone(),
            alive: self.client.is_alive(),
            connected_at_unix: self.connected_at_unix,
        }
    }
}

impl Deref for TerminalHandle {
    type Target = Mt5Client;

    fn deref(&self) -> &Self::Target {
        &self.client
    }
}

/// Multi-terminal connection manager owning independent [`Mt5Client`] instances.
///
/// Each registered terminal has its own pipe transport, request/response loop,
/// event bus, session state, and symbol cache with no shared mutable globals.
#[derive(Clone, Default)]
pub struct Mt5Manager {
    terminals: Arc<RwLock<HashMap<TerminalId, TerminalHandle>>>,
}

impl Mt5Manager {
    /// Create an empty multi-terminal manager.
    pub fn new() -> Self {
        Self::default()
    }

    fn validate_registration(&self, id: &str, pipe_name: &str) -> Result<()> {
        if id.trim().is_empty() {
            return Err(Mt5Error::Other("terminal id must not be empty".into()));
        }
        validate_pipe_name(pipe_name)?;

        let guard = self.terminals.read().unwrap_or_else(|p| p.into_inner());
        if guard.contains_key(id) {
            return Err(Mt5Error::Other(format!(
                "terminal '{id}' is already connected"
            )));
        }
        if let Some(existing) = guard
            .values()
            .find(|handle| handle.pipe_name == pipe_name && handle.client.is_alive())
        {
            return Err(Mt5Error::Other(format!(
                "pipe '{pipe_name}' is already in use by terminal '{}'",
                existing.id
            )));
        }
        Ok(())
    }

    fn insert_handle(
        &self,
        id: TerminalId,
        pipe_name: String,
        client: Arc<Mt5Client>,
    ) -> Result<TerminalHandle> {
        let handle = TerminalHandle {
            id: id.clone(),
            pipe_name: pipe_name.clone(),
            client,
            connected_at_unix: time::OffsetDateTime::now_utc().unix_timestamp(),
        };

        let mut guard = self.terminals.write().unwrap_or_else(|p| p.into_inner());
        if guard.contains_key(&id) {
            return Err(Mt5Error::Other(format!(
                "terminal '{id}' is already connected"
            )));
        }
        if let Some(existing) = guard
            .values()
            .find(|existing| existing.pipe_name == pipe_name && existing.client.is_alive())
        {
            return Err(Mt5Error::Other(format!(
                "pipe '{pipe_name}' is already in use by terminal '{}'",
                existing.id
            )));
        }
        guard.insert(id, handle.clone());
        Ok(handle)
    }

    /// Connect to a Windows Named Pipe terminal and register it under `config.id`.
    #[cfg(windows)]
    pub fn connect(&self, config: TerminalConfig) -> Result<TerminalHandle> {
        self.validate_registration(&config.id, &config.pipe_name)?;
        let effective = config.effective_connection_config();
        let client = Arc::new(Mt5Client::connect_direct_with_config(
            effective,
            config.login,
            &config.password,
            &config.server,
        )?);
        match self.insert_handle(config.id, config.pipe_name, Arc::clone(&client)) {
            Ok(handle) => Ok(handle),
            Err(err) => {
                let _ = client.shutdown();
                Err(err)
            }
        }
    }

    /// Connect to a Windows Named Pipe terminal without blocking an async executor thread.
    #[cfg(windows)]
    pub async fn connect_async(&self, config: TerminalConfig) -> Result<TerminalHandle> {
        let manager = self.clone();
        tokio::task::spawn_blocking(move || manager.connect(config))
            .await
            .map_err(|err| Mt5Error::Other(format!("terminal connect task failed: {err}")))?
    }

    /// Connect a terminal over an arbitrary async stream (e.g., `tokio::io::duplex`)
    /// and register it under `config.id`.
    pub fn connect_with_stream<S>(
        &self,
        config: TerminalConfig,
        stream: S,
        run_handshake: bool,
    ) -> Result<TerminalHandle>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        self.validate_registration(&config.id, &config.pipe_name)?;
        let effective = config.effective_connection_config();
        let client = Arc::new(Mt5Client::from_stream(
            stream,
            effective,
            config.login,
            &config.password,
            &config.server,
            run_handshake,
        )?);
        match self.insert_handle(config.id, config.pipe_name, Arc::clone(&client)) {
            Ok(handle) => Ok(handle),
            Err(err) => {
                let _ = client.shutdown();
                Err(err)
            }
        }
    }

    /// Register an already-connected [`Mt5Client`] under `id`.
    pub fn register(
        &self,
        id: impl Into<String>,
        client: Arc<Mt5Client>,
    ) -> Result<TerminalHandle> {
        let id = id.into();
        let pipe_name = client
            .pipe_name()
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("terminal-{id}"));
        self.validate_registration(&id, &pipe_name)?;
        self.insert_handle(id, pipe_name, client)
    }

    /// Retrieve a handle for `id`, if registered.
    pub fn get(&self, id: &str) -> Option<TerminalHandle> {
        let guard = self.terminals.read().unwrap_or_else(|p| p.into_inner());
        guard.get(id).cloned()
    }

    /// List all registered terminal IDs in sorted order.
    pub fn list(&self) -> Vec<TerminalId> {
        let guard = self.terminals.read().unwrap_or_else(|p| p.into_inner());
        let mut ids: Vec<TerminalId> = guard.keys().cloned().collect();
        ids.sort();
        ids
    }

    /// Return status snapshots for all registered terminals, sorted by ID.
    pub fn statuses(&self) -> Vec<TerminalStatus> {
        let guard = self.terminals.read().unwrap_or_else(|p| p.into_inner());
        let mut out: Vec<TerminalStatus> = guard.values().map(TerminalHandle::status).collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    /// Number of currently registered terminals.
    pub fn len(&self) -> usize {
        self.terminals
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .len()
    }

    /// Returns `true` when no terminals are registered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Disconnect and unregister a terminal by ID.
    ///
    /// Returns `Ok(true)` if the terminal was present and shut down, or `Ok(false)`
    /// if no terminal with `id` was registered.
    pub fn disconnect(&self, id: &str) -> Result<bool> {
        let handle = {
            let mut guard = self.terminals.write().unwrap_or_else(|p| p.into_inner());
            guard.remove(id)
        };
        let Some(handle) = handle else {
            return Ok(false);
        };
        handle.client.shutdown()?;
        Ok(true)
    }

    /// Disconnect a terminal without blocking an async executor thread.
    pub async fn disconnect_async(&self, id: &str) -> Result<bool> {
        let manager = self.clone();
        let id = id.to_string();
        tokio::task::spawn_blocking(move || manager.disconnect(&id))
            .await
            .map_err(|err| Mt5Error::Other(format!("terminal disconnect task failed: {err}")))?
    }

    /// Disconnect and unregister all terminals, returning the number removed.
    pub fn disconnect_all(&self) -> Result<usize> {
        let drained: Vec<TerminalHandle> = {
            let mut guard = self.terminals.write().unwrap_or_else(|p| p.into_inner());
            guard.drain().map(|(_, handle)| handle).collect()
        };
        let count = drained.len();
        let mut first_err: Option<Mt5Error> = None;
        for handle in drained {
            if let Err(err) = handle.client.shutdown() {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }
        match first_err {
            Some(err) => Err(err),
            None => Ok(count),
        }
    }

    /// Disconnect all terminals without blocking an async executor thread.
    pub async fn disconnect_all_async(&self) -> Result<usize> {
        let manager = self.clone();
        tokio::task::spawn_blocking(move || manager.disconnect_all())
            .await
            .map_err(|err| Mt5Error::Other(format!("terminal disconnect_all task failed: {err}")))?
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;
    use crate::ffi::{PacketKind, ProtocolCmd};
    use crate::protocol::{read_frame, write_frame};

    fn encode_account_payload(balance: f64, equity: f64, leverage: f64, currency: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(151 + 4 * 16 + currency.len());
        out.extend_from_slice(&101i64.to_le_bytes());
        out.extend_from_slice(&2i32.to_le_bytes());
        out.extend_from_slice(&leverage.to_le_bytes());
        out.extend_from_slice(&50i32.to_le_bytes());
        out.extend_from_slice(&1i32.to_le_bytes());
        out.push(1);
        out.push(1);
        out.extend_from_slice(&2i32.to_le_bytes());
        out.extend_from_slice(&2i32.to_le_bytes());
        out.push(1);
        out.extend_from_slice(&balance.to_le_bytes());
        out.extend_from_slice(&0.0f64.to_le_bytes());
        out.extend_from_slice(&(equity - balance).to_le_bytes());
        out.extend_from_slice(&equity.to_le_bytes());
        out.extend_from_slice(&100.0f64.to_le_bytes());
        out.extend_from_slice(&(equity - 100.0).to_le_bytes());
        out.extend_from_slice(&(equity / 100.0 * 100.0).to_le_bytes());
        out.extend_from_slice(&50.0f64.to_le_bytes());
        out.extend_from_slice(&30.0f64.to_le_bytes());
        out.extend_from_slice(&100.0f64.to_le_bytes());
        out.extend_from_slice(&50.0f64.to_le_bytes());
        out.extend_from_slice(&(balance + 200.0).to_le_bytes());
        out.extend_from_slice(&200.0f64.to_le_bytes());
        out.extend_from_slice(&0.0f64.to_le_bytes());
        for s in ["Manager Test", "Demo-Server", currency, "Manager Broker"] {
            out.extend_from_slice(&(s.len() as u32).to_le_bytes());
            out.extend_from_slice(s.as_bytes());
        }
        out
    }

    async fn serve_mock_terminal<S>(mut stream: S, balance: f64, currency: String)
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        loop {
            let Ok(req) = read_frame(&mut stream).await else {
                break;
            };
            let cmd_id = req.header.id;
            let req_id = req.header.request_id;
            let mut status = 1_i32;
            let mut payload = Vec::new();
            let mut should_break = false;

            match cmd_id {
                x if x == ProtocolCmd::Init as u16 => {
                    payload.extend_from_slice(&crate::ffi::SUPPORTED_CAPABILITIES.to_le_bytes());
                    payload.extend_from_slice(&crate::ffi::PROTOCOL_VERSION.to_le_bytes());
                }
                x if x == ProtocolCmd::Account as u16 => {
                    payload = encode_account_payload(balance, balance + 50.0, 100.0, &currency);
                }
                x if x == ProtocolCmd::Ping as u16 => {
                    payload.extend_from_slice(&1_700_000_000_i64.to_le_bytes());
                    payload.extend_from_slice(&42_u64.to_le_bytes());
                    payload.extend_from_slice(&crate::ffi::PROTOCOL_VERSION.to_le_bytes());
                }
                x if x == ProtocolCmd::Shutdown as u16 => {
                    should_break = true;
                }
                _ => {
                    status = 0;
                }
            }

            if write_frame(
                &mut stream,
                PacketKind::Response,
                cmd_id,
                status,
                req_id,
                &payload,
            )
            .await
            .is_err()
            {
                break;
            }
            if should_break {
                break;
            }
        }
    }

    #[test]
    fn manager_rejects_empty_id_and_invalid_pipe_name() {
        let manager = Mt5Manager::new();
        assert!(manager.is_empty());

        assert!(manager.validate_registration("", "mt5bridge_a").is_err());
        assert!(manager.validate_registration("   ", "mt5bridge_a").is_err());
        assert!(manager
            .validate_registration("account_a", "bad\\pipe")
            .is_err());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn manager_isolates_multiple_concurrent_terminals() {
        let manager = Mt5Manager::new();

        let specs = [
            ("account_a", "mt5bridge_a", 10_000.0, "USD"),
            ("account_b", "mt5bridge_b", 25_000.0, "EUR"),
            ("account_c", "mt5bridge_c", 50_000.0, "GBP"),
        ];

        let mut servers = Vec::new();
        for (id, pipe, balance, currency) in specs {
            let (client_stream, server_stream) = tokio::io::duplex(16 * 1024);
            let currency = currency.to_string();
            servers.push(tokio::spawn(serve_mock_terminal(
                server_stream,
                balance,
                currency,
            )));
            let cfg = TerminalConfig::new(id, pipe).with_credentials(1000, "secret", "Demo");
            let handle = manager
                .connect_with_stream(cfg, client_stream, true)
                .expect("terminal should connect");
            assert_eq!(handle.id(), id);
            assert_eq!(handle.pipe_name(), pipe);
            assert!(handle.is_alive());
        }

        assert_eq!(Mt5Client::process_connection_count(), 0);
        assert_eq!(manager.len(), 3);
        assert_eq!(
            manager.list(),
            vec![
                "account_a".to_string(),
                "account_b".to_string(),
                "account_c".to_string(),
            ]
        );

        let (dup_id_client, _dup_id_server) = tokio::io::duplex(1024);
        assert!(manager
            .connect_with_stream(
                TerminalConfig::new("account_a", "mt5bridge_other"),
                dup_id_client,
                false,
            )
            .is_err());

        let (dup_pipe_client, _dup_pipe_server) = tokio::io::duplex(1024);
        assert!(manager
            .connect_with_stream(
                TerminalConfig::new("account_d", "mt5bridge_b"),
                dup_pipe_client,
                false,
            )
            .is_err());

        let mut query_tasks = Vec::new();
        for (id, _, expected_balance, expected_currency) in specs {
            let mgr = manager.clone();
            let expected_currency = expected_currency.to_string();
            query_tasks.push(tokio::task::spawn_blocking(move || {
                let handle = mgr.get(id).expect("terminal must be registered");
                let acct = handle.account_info().expect("account_info must succeed");
                assert!((acct.balance - expected_balance).abs() < f64::EPSILON);
                assert_eq!(acct.currency, expected_currency);
                assert_eq!(acct.login, 101);
                assert_eq!(acct.server, "Demo-Server");
                assert_eq!(acct.company, "Manager Broker");
                let ping = handle.ping().expect("ping must succeed");
                assert_eq!(ping.protocol, crate::ffi::PROTOCOL_VERSION);
            }));
        }
        for task in query_tasks {
            task.await.expect("query task panicked");
        }

        assert!(manager
            .disconnect("account_b")
            .expect("disconnect account_b should succeed"));
        assert!(!manager
            .disconnect("account_b")
            .expect("disconnecting missing terminal returns false"));
        assert!(manager.get("account_b").is_none());
        assert_eq!(manager.len(), 2);

        let acct_a = manager
            .get("account_a")
            .unwrap()
            .account_info()
            .expect("account_a stays alive after account_b disconnect");
        assert!((acct_a.balance - 10_000.0).abs() < f64::EPSILON);

        let statuses = manager.statuses();
        assert_eq!(statuses.len(), 2);
        assert!(statuses.iter().all(|s| s.alive));

        assert_eq!(
            manager
                .disconnect_all()
                .expect("disconnect_all should succeed"),
            2
        );
        assert!(manager.is_empty());

        for srv in servers {
            let _ = srv.await;
        }
    }

    #[cfg(windows)]
    mod windows_iocp_tests {
        use super::*;
        use tokio::net::windows::named_pipe::ServerOptions;

        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn manager_connects_multiple_named_pipes_concurrently() {
            let pid = std::process::id();
            let pipe_a = format!("mt5_mgr_a_{pid}");
            let pipe_b = format!("mt5_mgr_b_{pid}");
            let full_a = crate::transport::pipe_path_from_name(&pipe_a).unwrap();
            let full_b = crate::transport::pipe_path_from_name(&pipe_b).unwrap();

            let srv_a_pipe = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&full_a)
                .expect("pipe A server creation must succeed");
            let srv_b_pipe = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&full_b)
                .expect("pipe B server creation must succeed");

            let srv_a = tokio::spawn(async move {
                srv_a_pipe.connect().await.expect("pipe A accept");
                serve_mock_terminal(srv_a_pipe, 11_111.0, "USD".to_string()).await;
            });
            let srv_b = tokio::spawn(async move {
                srv_b_pipe.connect().await.expect("pipe B accept");
                serve_mock_terminal(srv_b_pipe, 22_222.0, "EUR".to_string()).await;
            });

            // Open real IOCP NamedPipeClient handles (same-process allowed for in-proc test).
            let client_a = crate::transport::named_pipe::connect_named_pipe_inner(
                &pipe_a,
                5,
                std::time::Duration::from_millis(50),
                true,
            )
            .await
            .expect("named pipe A client connect");
            let client_b = crate::transport::named_pipe::connect_named_pipe_inner(
                &pipe_b,
                5,
                std::time::Duration::from_millis(50),
                true,
            )
            .await
            .expect("named pipe B client connect");

            let manager = Mt5Manager::new();
            let h_a = manager
                .connect_with_stream(
                    TerminalConfig::new("win_a", &pipe_a).with_credentials(101, "sec_a", "SrvA"),
                    client_a,
                    true,
                )
                .expect("register win_a");
            let h_b = manager
                .connect_with_stream(
                    TerminalConfig::new("win_b", &pipe_b).with_credentials(202, "sec_b", "SrvB"),
                    client_b,
                    true,
                )
                .expect("register win_b");

            assert_eq!(Mt5Client::process_connection_count(), 0);
            assert_eq!(manager.len(), 2);

            let acct_a = tokio::task::spawn_blocking(move || h_a.account_info())
                .await
                .unwrap()
                .expect("win_a account_info");
            let acct_b = tokio::task::spawn_blocking(move || h_b.account_info())
                .await
                .unwrap()
                .expect("win_b account_info");

            assert!((acct_a.balance - 11_111.0).abs() < f64::EPSILON);
            assert_eq!(acct_a.currency, "USD");
            assert!((acct_b.balance - 22_222.0).abs() < f64::EPSILON);
            assert_eq!(acct_b.currency, "EUR");

            assert!(manager.disconnect_async("win_a").await.unwrap());
            let acct_b_after = manager.get("win_b").unwrap().account_info().unwrap();
            assert!((acct_b_after.balance - 22_222.0).abs() < f64::EPSILON);

            assert_eq!(manager.disconnect_all_async().await.unwrap(), 1);
            assert!(manager.is_empty());

            let _ = srv_a.await;
            let _ = srv_b.await;
        }
    }
}
