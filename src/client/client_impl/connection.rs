#[cfg(windows)]
use crate::client::pipe::validate_pipe_name;
#[cfg(not(windows))]
use crate::error::Mt5Error;
use crate::error::Result;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::client::Mt5Client;
use super::direct::{DirectAuth, DirectClient};
use crate::transport::ConnectionConfig;
use tokio::io::{AsyncRead, AsyncWrite};

fn new_connecting_session() -> Arc<Mutex<crate::session::Mt5Session>> {
    let mut session = crate::session::Mt5Session::new(crate::session::SessionConfig::default());
    session.set_state(crate::reconciliation::LifecycleState::Connecting);
    Arc::new(Mutex::new(session))
}

fn mark_session_ready(session: &Arc<Mutex<crate::session::Mt5Session>>) {
    let mut guard = session.lock().unwrap_or_else(|p| p.into_inner());
    guard.on_connected();
    guard.on_synced();
    guard.on_reconciled();
}

impl Mt5Client {
    /// Connect to MetaTrader 5 over the Windows Named Pipe (`MT5_PIPE_NAME` or `"mt5bridge"`).
    ///
    /// # Security Note
    /// In MetaTrader 5, the terminal session is already authenticated with the broker.
    /// The `password` parameter is matched by the EA against the bridge's shared `InpPipeSecret`
    /// token. You do NOT need to pass your live broker account password over the local IPC pipe;
    /// provide your configured `InpPipeSecret` token instead (or use [`connect_with_secret`](Self::connect_with_secret)).
    /// A non-zero `login` or non-empty `server` is only cross-checked against the account and
    /// broker server already attached to the running terminal; it does not log the terminal in.
    pub fn connect(login: i64, password: &str, server: &str) -> Result<Self> {
        #[cfg(windows)]
        {
            Self::connect_direct(login, password, server)
        }
        #[cfg(not(windows))]
        {
            let _ = (login, password, server);
            Err(Mt5Error::Other(
                "Direct named pipe transport is only supported on Windows; use Mt5Client::from_stream on Unix"
                    .to_string(),
            ))
        }
    }

    /// Connect directly to the MetaTrader 5 Expert Advisor over a Windows Named Pipe.
    ///
    /// Uses `MT5_PIPE_NAME` (or `"mt5bridge"` when unset) and supports multiple
    /// concurrent direct clients in the same process.
    #[cfg(windows)]
    pub fn connect_direct(login: i64, password: &str, server: &str) -> Result<Self> {
        let config = ConnectionConfig::default();
        Self::connect_direct_with_config(config, login, password, server)
    }

    /// Connect directly to a specific named pipe (e.g. `"mt5bridge_account1"`).
    ///
    /// `password` is the shared pipe secret (`InpPipeSecret`), not a broker account password.
    /// A non-zero `login` or non-empty `server` is cross-checked against the running terminal.
    /// Supports multiple concurrent connections to different MT5 terminals in
    /// the same process without mutating `MT5_PIPE_NAME`.
    #[cfg(windows)]
    pub fn connect_with_pipe(
        pipe_name: &str,
        login: i64,
        password: &str,
        server: &str,
    ) -> Result<Self> {
        let config = ConnectionConfig {
            pipe_name: pipe_name.to_string(),
            ..ConnectionConfig::default()
        };
        Self::connect_direct_with_config(config, login, password, server)
    }

    /// Connect directly to the MetaTrader 5 Expert Advisor using an explicit
    /// [`ConnectionConfig`].
    #[cfg(windows)]
    pub fn connect_direct_with_config(
        config: ConnectionConfig,
        login: i64,
        password: &str,
        server: &str,
    ) -> Result<Self> {
        validate_pipe_name(&config.pipe_name)?;

        #[cfg(feature = "async")]
        let event_bus = Arc::new(crate::stream::EventBus::new(2048));
        #[cfg(feature = "async")]
        let (disconnect_tx, _) = tokio::sync::broadcast::channel(16);
        let session = new_connecting_session();

        let direct = DirectClient::connect_pipe(
            config,
            DirectAuth {
                login,
                password,
                server,
            },
            Arc::clone(&session),
            #[cfg(feature = "async")]
            Arc::clone(&event_bus),
            #[cfg(feature = "async")]
            disconnect_tx.clone(),
        )?;
        mark_session_ready(&session);

        Ok(Mt5Client {
            direct: Box::new(direct),
            symbol_cache: Arc::new(Mutex::new(HashMap::new())),
            symbol_cache_ttl_ns: std::sync::atomic::AtomicU64::new(
                super::cache::DEFAULT_SYMBOL_CACHE_TTL
                    .as_nanos()
                    .min(u64::MAX as u128) as u64,
            ),
            #[cfg(feature = "async")]
            event_bus,
            is_shutdown: std::sync::atomic::AtomicBool::new(false),
            session,
            #[cfg(feature = "async")]
            disconnect_tx,
        })
    }

    /// Connect an `Mt5Client` over an arbitrary async stream (e.g. `tokio::io::duplex`
    /// in tests or a custom transport stream).
    pub fn from_stream<S>(
        stream: S,
        config: ConnectionConfig,
        login: i64,
        password: &str,
        server: &str,
        run_handshake: bool,
    ) -> Result<Self>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        #[cfg(feature = "async")]
        let event_bus = Arc::new(crate::stream::EventBus::new(2048));
        #[cfg(feature = "async")]
        let (disconnect_tx, _) = tokio::sync::broadcast::channel(16);
        let session = new_connecting_session();

        let direct = DirectClient::from_stream(
            stream,
            config,
            run_handshake.then_some(DirectAuth {
                login,
                password,
                server,
            }),
            Arc::clone(&session),
            #[cfg(feature = "async")]
            Arc::clone(&event_bus),
            #[cfg(feature = "async")]
            disconnect_tx.clone(),
        )?;
        mark_session_ready(&session);

        Ok(Mt5Client {
            direct: Box::new(direct),
            symbol_cache: Arc::new(Mutex::new(HashMap::new())),
            symbol_cache_ttl_ns: std::sync::atomic::AtomicU64::new(
                super::cache::DEFAULT_SYMBOL_CACHE_TTL
                    .as_nanos()
                    .min(u64::MAX as u128) as u64,
            ),
            #[cfg(feature = "async")]
            event_bus,
            is_shutdown: std::sync::atomic::AtomicBool::new(false),
            session,
            #[cfg(feature = "async")]
            disconnect_tx,
        })
    }

    /// Connect to MetaTrader 5 using only a pipe authentication secret token (`InpPipeSecret`).
    ///
    /// This avoids passing broker account credentials (login/password/server) over the local IPC pipe,
    /// relying entirely on the application-level secret token configured on the Expert Advisor.
    pub fn connect_with_secret(secret: &str) -> Result<Self> {
        Self::connect(0, secret, "")
    }
}
