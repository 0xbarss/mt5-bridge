use crate::client::pipe::validate_pipe_name;
use crate::error::Result;
use std::time::Duration;

#[cfg(not(windows))]
use crate::error::Mt5Error;

#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
#[cfg(windows)]
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_PIPE_BUSY, HANDLE, INVALID_HANDLE_VALUE,
};
#[cfg(windows)]
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, TokenUser, PSID, TOKEN_QUERY, TOKEN_USER,
};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT};
#[cfg(windows)]
use windows_sys::Win32::System::Pipes::{
    GetNamedPipeServerProcessId, SetNamedPipeHandleState, PIPE_READMODE_BYTE,
};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Validate `name` and build the local `\\.\pipe\<name>` Windows pipe path.
pub fn pipe_path_from_name(name: &str) -> Result<String> {
    validate_pipe_name(name)?;
    Ok(format!(r"\\.\pipe\{name}"))
}

/// Derive the optional command-pipe name (`<pipe>_cmd`) from the main pipe name.
pub fn command_pipe_name(pipe_name: &str) -> Result<String> {
    validate_pipe_name(pipe_name)?;
    let name = format!("{pipe_name}_cmd");
    if name.len() > 64 {
        return Err(crate::error::Mt5Error::Other(format!(
            "command pipe name must be at most 64 characters (got {})",
            name.len()
        )));
    }
    Ok(name)
}

/// Derive the name of the auto-reset wake event used by the command-pipe service.
pub fn wake_event_name(pipe_name: &str) -> String {
    format!("mt5bridge_cmd_event_{pipe_name}")
}

#[cfg(windows)]
struct HandleGuard(HANDLE);

#[cfg(windows)]
impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn process_user_sid(process: HANDLE) -> Option<Vec<u8>> {
    let mut token: HANDLE = std::ptr::null_mut();
    let ok = unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) };
    if ok == 0 {
        return None;
    }
    let _token_guard = HandleGuard(token);

    let mut needed: u32 = 0;
    unsafe {
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut needed);
    }
    if needed == 0 {
        return None;
    }

    let mut buf = vec![0u8; needed as usize];
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    };
    if ok == 0 {
        return None;
    }
    Some(buf)
}

#[cfg(windows)]
fn verify_pipe_server_same_user(pipe_handle: HANDLE, allow_same_process: bool) -> Result<()> {
    let mut server_pid: u32 = 0;
    let ok = unsafe { GetNamedPipeServerProcessId(pipe_handle, &mut server_pid) };
    if ok == 0 || server_pid == 0 {
        return Err(crate::error::Mt5Error::Other(
            "failed to query named pipe server process id".into(),
        ));
    }

    if !allow_same_process && server_pid == unsafe { GetCurrentProcessId() } {
        return Err(crate::error::Mt5Error::Other(
            "named pipe server PID matches client PID".into(),
        ));
    }

    let server_proc = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, server_pid) };
    if server_proc.is_null() {
        return Err(crate::error::Mt5Error::Other(
            "failed to open named pipe server process for SID verification".into(),
        ));
    }
    let _proc_guard = HandleGuard(server_proc);

    let server_buf = process_user_sid(server_proc).ok_or_else(|| {
        crate::error::Mt5Error::Other("failed to query named pipe server user SID".into())
    })?;
    let self_buf = process_user_sid(unsafe { GetCurrentProcess() }).ok_or_else(|| {
        crate::error::Mt5Error::Other("failed to query current process user SID".into())
    })?;

    let server_sid: PSID = unsafe { (*server_buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    let self_sid: PSID = unsafe { (*self_buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    if unsafe { EqualSid(server_sid, self_sid) } == 0 {
        return Err(crate::error::Mt5Error::Other(
            "named pipe server user SID does not match current user".into(),
        ));
    }

    Ok(())
}

#[cfg(windows)]
pub(crate) async fn connect_named_pipe_inner(
    pipe_name: &str,
    max_retries: usize,
    retry_delay: Duration,
    allow_same_process: bool,
) -> Result<NamedPipeClient> {
    let path = pipe_path_from_name(pipe_name)?;
    let attempts = max_retries.max(1);
    let mut last_err: Option<std::io::Error> = None;

    for attempt in 0..attempts {
        let mut opts = ClientOptions::new();
        opts.security_qos_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION);

        match opts.open(&path) {
            Ok(client) => {
                let raw_handle = client.as_raw_handle() as HANDLE;
                let mode = PIPE_READMODE_BYTE;
                let state_ok = unsafe {
                    SetNamedPipeHandleState(raw_handle, &mode, std::ptr::null(), std::ptr::null())
                };
                if state_ok == 0 {
                    let code = unsafe { GetLastError() };
                    return Err(crate::error::Mt5Error::Other(format!(
                        "SetNamedPipeHandleState failed with Win32 error {code}"
                    )));
                }
                verify_pipe_server_same_user(raw_handle, allow_same_process)?;
                return Ok(client);
            }
            Err(err) => {
                let is_busy = err.raw_os_error() == Some(ERROR_PIPE_BUSY as i32);
                last_err = Some(err);
                if attempt + 1 < attempts {
                    tracing::debug!(attempt, is_busy, "retrying named pipe connection");
                    tokio::time::sleep(retry_delay).await;
                }
            }
        }
    }

    let err = last_err.unwrap_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "named pipe open failed")
    });
    Err(crate::error::Mt5Error::Other(format!(
        "failed to open named pipe '{path}': {err}"
    )))
}

/// Open a Windows Named Pipe client with impersonation protection and same-user SID verification.
#[cfg(windows)]
pub async fn connect_named_pipe(
    pipe_name: &str,
    max_retries: usize,
    retry_delay: Duration,
) -> Result<NamedPipeClient> {
    connect_named_pipe_inner(pipe_name, max_retries, retry_delay, false).await
}

/// Non-Windows stub returning a clear platform error.
#[cfg(not(windows))]
pub async fn connect_named_pipe(
    pipe_name: &str,
    _max_retries: usize,
    _retry_delay: Duration,
) -> Result<()> {
    let _ = pipe_path_from_name(pipe_name)?;
    Err(Mt5Error::Other(
        "Windows Named Pipes are only supported on Windows".into(),
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;

    #[test]
    fn pipe_path_formats_valid_name() {
        assert_eq!(
            pipe_path_from_name("mt5bridge").unwrap(),
            r"\\.\pipe\mt5bridge"
        );
    }

    #[test]
    fn pipe_path_rejects_traversal() {
        assert!(pipe_path_from_name(r"..\evil").is_err());
        assert!(pipe_path_from_name("").is_err());
    }

    #[test]
    fn command_pipe_and_wake_event_names_are_derived_from_main_pipe() {
        assert_eq!(command_pipe_name("mt5bridge").unwrap(), "mt5bridge_cmd");
        assert_eq!(
            wake_event_name("mt5bridge"),
            "mt5bridge_cmd_event_mt5bridge"
        );
        assert!(command_pipe_name("").is_err());
        assert!(command_pipe_name(&"a".repeat(61)).is_err());
        assert!(command_pipe_name(&"a".repeat(60)).is_ok());
    }

    #[test]
    fn pipe_path_rejects_all_invalid_names() {
        let max_len = "a".repeat(64);
        assert_eq!(
            pipe_path_from_name(&max_len).unwrap(),
            format!(r"\\.\pipe\{max_len}")
        );

        let too_long = "a".repeat(65);
        for bad in [
            "", ".", "..", ".hidden", "foo/bar", r"foo\bar", "my pipe", "foo\0bar", "café",
            &too_long,
        ] {
            assert!(
                pipe_path_from_name(bad).is_err(),
                "expected invalid pipe name error for {bad:?}"
            );
        }
    }

    #[cfg(windows)]
    mod windows_iocp_tests {
        use super::*;
        use crate::ffi::{EventType, PacketKind, ProtocolCmd};
        use crate::protocol::{read_frame, write_frame};
        use crate::transport::connection::{
            ConnectionConfig, PipeConnection, RequestOutcome, DEFAULT_EVENT_QUEUE_CAPACITY,
        };
        use std::sync::atomic::{AtomicU64, Ordering};
        use tokio::net::windows::named_pipe::ServerOptions;
        use tokio::sync::mpsc;

        static PIPE_SEQ: AtomicU64 = AtomicU64::new(1);

        fn unique_pipe_name(prefix: &str) -> String {
            let n = PIPE_SEQ.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            format!("{prefix}_{pid}_{n}")
        }

        #[tokio::test]
        async fn wine_iocp_client_open_set_handle_state_sid_and_ping_roundtrip() {
            let name = unique_pipe_name("mt5_iocp_rt");
            let path = pipe_path_from_name(&name).unwrap();
            let mut server = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&path)
                .unwrap();

            let server_task = tokio::spawn(async move {
                server.connect().await.unwrap();
                let req = read_frame(&mut server).await.unwrap();
                let req_id = req.header.request_id;
                let cmd_id = req.header.id;

                write_frame(
                    &mut server,
                    PacketKind::Event,
                    EventType::Tick as u16,
                    0,
                    0,
                    b"wine_tick",
                )
                .await
                .unwrap();

                write_frame(&mut server, PacketKind::Response, cmd_id, 1, req_id, b"ok")
                    .await
                    .unwrap();
            });

            let client = connect_named_pipe_inner(&name, 5, Duration::from_millis(25), true)
                .await
                .unwrap();
            let (ev_tx, mut ev_rx) = mpsc::channel(DEFAULT_EVENT_QUEUE_CAPACITY);
            let conn =
                PipeConnection::from_stream(client, ConnectionConfig::default(), Some(ev_tx));

            let out = conn
                .request(ProtocolCmd::Ping, &[], Duration::from_secs(2))
                .await;
            assert_eq!(
                out,
                RequestOutcome::Responded {
                    status: 1,
                    payload: b"ok".to_vec(),
                }
            );

            let ev = ev_rx.recv().await.unwrap();
            assert_eq!(ev.event_type, EventType::Tick as u16);
            assert_eq!(ev.payload, b"wine_tick");

            server_task.await.unwrap();
            conn.kill().await;
        }

        #[tokio::test]
        async fn wine_iocp_error_pipe_busy_retry_succeeds() {
            let name = unique_pipe_name("mt5_iocp_busy");
            let path = pipe_path_from_name(&name).unwrap();

            // Hold the single pipe instance open with a connected client so the next
            // open hits ERROR_PIPE_BUSY until a second instance is created.
            let first_server = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&path)
                .unwrap();
            let _first_client = connect_named_pipe_inner(&name, 2, Duration::from_millis(10), true)
                .await
                .unwrap();
            first_server.connect().await.unwrap();

            let path_clone = path.clone();
            let second_server_task = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(60)).await;
                let mut second = ServerOptions::new().create(&path_clone).unwrap();
                second.connect().await.unwrap();
                let req = read_frame(&mut second).await.unwrap();
                let req_id = req.header.request_id;
                let cmd_id = req.header.id;
                write_frame(
                    &mut second,
                    PacketKind::Response,
                    cmd_id,
                    1,
                    req_id,
                    b"after_busy",
                )
                .await
                .unwrap();
            });

            let second_client =
                connect_named_pipe_inner(&name, 10, Duration::from_millis(25), true)
                    .await
                    .unwrap();
            let conn =
                PipeConnection::from_stream(second_client, ConnectionConfig::default(), None);
            let out = conn
                .request(ProtocolCmd::Ping, &[], Duration::from_secs(2))
                .await;
            assert_eq!(
                out,
                RequestOutcome::Responded {
                    status: 1,
                    payload: b"after_busy".to_vec(),
                }
            );

            second_server_task.await.unwrap();
            conn.kill().await;
        }

        #[tokio::test]
        async fn wine_iocp_abrupt_disconnect_returns_unknown_execution() {
            let name = unique_pipe_name("mt5_iocp_drop");
            let path = pipe_path_from_name(&name).unwrap();
            let mut server = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&path)
                .unwrap();

            let server_task = tokio::spawn(async move {
                server.connect().await.unwrap();
                let _req = read_frame(&mut server).await.unwrap();
                drop(server);
            });

            let client = connect_named_pipe_inner(&name, 5, Duration::from_millis(25), true)
                .await
                .unwrap();
            let conn = PipeConnection::from_stream(client, ConnectionConfig::default(), None);
            let out = conn
                .request(ProtocolCmd::OrderSend, b"order", Duration::from_secs(2))
                .await;
            assert_eq!(out, RequestOutcome::UnknownExecution);

            server_task.await.unwrap();
            conn.kill().await;
        }

        #[tokio::test]
        async fn wine_iocp_rejects_same_process_pid_when_disallowed() {
            let name = unique_pipe_name("mt5_iocp_pid");
            let path = pipe_path_from_name(&name).unwrap();
            let server = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&path)
                .unwrap();

            let server_task = tokio::spawn(async move {
                let _ = server.connect().await;
            });

            let err = connect_named_pipe(&name, 2, Duration::from_millis(20))
                .await
                .unwrap_err();
            assert!(
                err.to_string().contains("matches client PID"),
                "unexpected error: {err}"
            );
            server_task.await.unwrap();
        }

        #[test]
        fn wine_iocp_verify_pipe_server_fails_closed_on_invalid_handle() {
            assert!(verify_pipe_server_same_user(INVALID_HANDLE_VALUE, false).is_err());
            assert!(verify_pipe_server_same_user(std::ptr::null_mut(), false).is_err());
        }
    }
}
