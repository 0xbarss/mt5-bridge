#![allow(clippy::disallowed_methods)]
//! Benchmarks for direct two-layer Named Pipe and async duplex transport.
//!
//! Run offline duplex + multi-terminal scaling suite:
//!   cargo bench --bench pipe_benchmark --features async
//!
//! Run live Windows/Wine Named Pipe suite against a running MT5 EA:
//!   cargo build --release --bench pipe_benchmark --target x86_64-pc-windows-gnu --features async
//!   MT5_PIPE_SECRET=test wine target/x86_64-pc-windows-gnu/release/deps/pipe_benchmark-*.exe --live

use mt5_bridge::ffi::{
    EventType, Mt5Position, Mt5Tick, Mt5TickEvent, Mt5TradeResult, PacketKind, ProtocolCmd,
    PROTOCOL_VERSION, SUPPORTED_CAPABILITIES,
};
use mt5_bridge::protocol::{read_frame, write_frame, PayloadWriter};
use mt5_bridge::transport::connection::ConnectionConfig;
use mt5_bridge::{Mt5Client, Mt5Error, Mt5Manager, OrderRequest, TerminalConfig, TradingBackend};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite};

#[derive(Debug, Clone, Copy)]
struct LatencyStats {
    count: usize,
    p50_us: u64,
    p95_us: u64,
    p99_us: u64,
    max_us: u64,
    total_secs: f64,
}

impl LatencyStats {
    fn from_samples(mut samples_us: Vec<u64>, total_elapsed: Duration) -> Self {
        samples_us.sort_unstable();
        let count = samples_us.len();
        let pct = |p: f64| -> u64 {
            if count == 0 {
                return 0;
            }
            let idx = ((count as f64 - 1.0) * p).round() as usize;
            samples_us[idx.min(count - 1)]
        };
        Self {
            count,
            p50_us: pct(0.50),
            p95_us: pct(0.95),
            p99_us: pct(0.99),
            max_us: samples_us.last().copied().unwrap_or(0),
            total_secs: total_elapsed.as_secs_f64().max(1e-9),
        }
    }

    fn req_per_sec(&self) -> f64 {
        self.count as f64 / self.total_secs
    }

    fn print_row(&self, label: &str) {
        println!(
            "{:<34} | {:>6} | {:>7} | {:>7} | {:>7} | {:>7} | {:>10.1}",
            label,
            self.count,
            self.p50_us,
            self.p95_us,
            self.p99_us,
            self.max_us,
            self.req_per_sec()
        );
    }
}

fn print_header(title: &str) {
    println!("\n=== {title} ===");
    println!(
        "{:<34} | {:>6} | {:>7} | {:>7} | {:>7} | {:>7} | {:>10}",
        "Benchmark", "N", "P50(us)", "P95(us)", "P99(us)", "Max(us)", "Req/s"
    );
    println!("{}", "-".repeat(94));
}

fn as_bytes<T: Sized>(v: &T) -> &[u8] {
    unsafe { std::slice::from_raw_parts((v as *const T) as *const u8, std::mem::size_of::<T>()) }
}

fn write_fixed_cstr(dst: &mut [u8], s: &str) {
    dst.fill(0);
    let bytes = s.as_bytes();
    let n = bytes.len().min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&bytes[..n]);
}

async fn run_mock_ea_server<S>(mut stream: S, delay_per_req: Duration)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let mut next_ticket = 1000_u64;
    while let Ok(frame) = read_frame(&mut stream).await {
        if !delay_per_req.is_zero() && frame.header.id != ProtocolCmd::Init as u16 {
            tokio::time::sleep(delay_per_req).await;
        }
        let cmd_id = frame.header.id;
        let req_id = frame.header.request_id;

        if cmd_id == ProtocolCmd::Init as u16 {
            let mut p = PayloadWriter::new();
            p.push_u32(SUPPORTED_CAPABILITIES);
            p.push_u32(PROTOCOL_VERSION);
            let _ = write_frame(
                &mut stream,
                PacketKind::Response,
                cmd_id,
                1,
                req_id,
                &p.into_bytes(),
            )
            .await;
        } else if cmd_id == ProtocolCmd::Ping as u16 {
            let mut p = PayloadWriter::new();
            p.push_i64(1_700_000_000);
            p.push_u64(42_000);
            p.push_u32(PROTOCOL_VERSION);
            let _ = write_frame(
                &mut stream,
                PacketKind::Response,
                cmd_id,
                1,
                req_id,
                &p.into_bytes(),
            )
            .await;
        } else if cmd_id == ProtocolCmd::Account as u16 {
            let mut p = PayloadWriter::new();
            p.push_i64(101);
            p.push_i32(2);
            p.push_f64(100.0);
            p.push_i32(50);
            p.push_i32(1);
            p.push_u8(1);
            p.push_u8(1);
            p.push_i32(2);
            p.push_i32(2);
            p.push_u8(1);
            p.push_f64(100_000.0);
            p.push_f64(0.0);
            p.push_f64(250.0);
            p.push_f64(100_250.0);
            p.push_f64(500.0);
            p.push_f64(99_750.0);
            p.push_f64(20_050.0);
            p.push_f64(50.0);
            p.push_f64(30.0);
            p.push_f64(100.0);
            p.push_f64(50.0);
            p.push_f64(100_200.0);
            p.push_f64(200.0);
            p.push_f64(0.0);
            p.push_str("Benchmark Account");
            p.push_str("Demo-Server");
            p.push_str("USD");
            p.push_str("Benchmark Broker");
            let _ = write_frame(
                &mut stream,
                PacketKind::Response,
                cmd_id,
                1,
                req_id,
                &p.into_bytes(),
            )
            .await;
        } else if cmd_id == ProtocolCmd::SymTick as u16 {
            let tick = Mt5Tick {
                time: 1_700_000_123,
                bid: 1.08500,
                ask: 1.08515,
                last: 1.08505,
                volume: 25,
                volume_real: 0.0,
                flags: 0,
            };
            let _ = write_frame(
                &mut stream,
                PacketKind::Response,
                cmd_id,
                1,
                req_id,
                as_bytes(&tick),
            )
            .await;
        } else if cmd_id == ProtocolCmd::PositionsGet as u16 {
            let mut pos = Mt5Position {
                ticket: 888,
                magic: 42,
                volume: 0.1,
                ..Default::default()
            };
            write_fixed_cstr(&mut pos.symbol, "EURUSD");
            let _ = write_frame(
                &mut stream,
                PacketKind::Response,
                cmd_id,
                1,
                req_id,
                as_bytes(&pos),
            )
            .await;
        } else if cmd_id == ProtocolCmd::OrderSend as u16 {
            next_ticket += 1;
            let res = Mt5TradeResult {
                retcode: 10009,
                deal: next_ticket,
                order: next_ticket,
                volume: 0.1,
                price: 1.08515,
                ..Default::default()
            };
            let _ = write_frame(
                &mut stream,
                PacketKind::Response,
                cmd_id,
                1,
                req_id,
                as_bytes(&res),
            )
            .await;
        } else if cmd_id == ProtocolCmd::Shutdown as u16 {
            let _ = write_frame(&mut stream, PacketKind::Response, cmd_id, 1, req_id, &[]).await;
            break;
        } else {
            let _ = write_frame(&mut stream, PacketKind::Response, cmd_id, 1, req_id, &[]).await;
        }
    }
}

fn measure_op<F>(
    warmup: usize,
    iters: usize,
    mut op: F,
) -> Result<LatencyStats, Box<dyn std::error::Error>>
where
    F: FnMut() -> mt5_bridge::Result<()>,
{
    for _ in 0..warmup {
        op()?;
    }
    let mut samples = Vec::with_capacity(iters);
    let suite_start = Instant::now();
    for _ in 0..iters {
        let t0 = Instant::now();
        op()?;
        samples.push(t0.elapsed().as_micros() as u64);
    }
    Ok(LatencyStats::from_samples(samples, suite_start.elapsed()))
}

fn bench_duplex_single_client(
    rt: &tokio::runtime::Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    print_header("Offline Direct Transport (In-Process Duplex, Release)");

    let (client_stream, server_stream) = tokio::io::duplex(256 * 1024);
    let server_handle = rt.spawn(run_mock_ea_server(server_stream, Duration::ZERO));

    let client = Arc::new(Mt5Client::from_stream(
        client_stream,
        ConnectionConfig::default(),
        12345,
        "bench-secret",
        "Demo-Server",
        true,
    )?);

    measure_op(100, 2_000, || client.ping().map(|_| ()))?.print_row("ping");
    measure_op(100, 2_000, || client.account_info().map(|_| ()))?.print_row("account_info");
    measure_op(100, 2_000, || client.symbol_tick("EURUSD").map(|_| ()))?
        .print_row("symbol_tick (EURUSD)");
    measure_op(100, 2_000, || client.positions().map(|_| ()))?.print_row("positions");
    let order = OrderRequest::buy("EURUSD", 0.1).stop_loss(1.08000);
    measure_op(100, 2_000, || client.order_send(&order).map(|_| ()))?.print_row("order_send");

    // Concurrent multiplexed throughput (32 OS threads sharing one PipeConnection)
    let workers = 32usize;
    let iters_per_worker = 500usize;
    let total_start = Instant::now();
    let mut joins = Vec::with_capacity(workers);
    for _ in 0..workers {
        let c = Arc::clone(&client);
        joins.push(thread::spawn(move || -> mt5_bridge::Result<Vec<u64>> {
            let mut local = Vec::with_capacity(iters_per_worker);
            for _ in 0..iters_per_worker {
                let t0 = Instant::now();
                c.ping()?;
                local.push(t0.elapsed().as_micros() as u64);
            }
            Ok(local)
        }));
    }
    let mut all_samples = Vec::with_capacity(workers * iters_per_worker);
    for j in joins {
        let part = j.join().map_err(|_| "worker panicked")??;
        all_samples.extend(part);
    }
    LatencyStats::from_samples(all_samples, total_start.elapsed())
        .print_row("ping concurrent (32 threads)");

    let _ = client.shutdown();
    let _ = rt.block_on(server_handle);

    // Reconnect + auth handshake latency (50 cycles)
    let mut reconnect_samples = Vec::with_capacity(50);
    let rec_start = Instant::now();
    for _ in 0..50 {
        let (cs, ss) = tokio::io::duplex(64 * 1024);
        let srv = rt.spawn(run_mock_ea_server(ss, Duration::ZERO));
        let t0 = Instant::now();
        let c = Mt5Client::from_stream(
            cs,
            ConnectionConfig::default(),
            12345,
            "bench-secret",
            "Demo-Server",
            true,
        )?;
        c.ping()?;
        reconnect_samples.push(t0.elapsed().as_micros() as u64);
        let _ = c.shutdown();
        let _ = rt.block_on(srv);
    }
    LatencyStats::from_samples(reconnect_samples, rec_start.elapsed())
        .print_row("reconnect + auth + ping (50x)");

    Ok(())
}

fn bench_event_drop_observability(
    rt: &tokio::runtime::Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Event Backpressure & Drop Observability ===");
    let (client_stream, mut server_stream) = tokio::io::duplex(512 * 1024);
    let client =
        Mt5Client::from_stream(client_stream, ConnectionConfig::default(), 0, "", "", false)?;

    // Flood 3,000 tick events while no consumer drains the bounded queue/bus
    let flood_handle = rt.spawn(async move {
        let mut tick_ev = Mt5TickEvent {
            time_msc: 1_700_000_000_000,
            event_seq: 1,
            ..Default::default()
        };
        write_fixed_cstr(&mut tick_ev.symbol, "EURUSD");
        for i in 0..6_000_u32 {
            tick_ev.event_seq = u64::from(i) + 1;
            let _ = write_frame(
                &mut server_stream,
                PacketKind::Event,
                EventType::Tick as u16,
                0,
                i,
                as_bytes(&tick_ev),
            )
            .await;
        }
        // Keep answering one ping after the flood to prove control plane is unblocked
        if let Ok(frame) = read_frame(&mut server_stream).await {
            if frame.header.id == ProtocolCmd::Ping as u16 {
                let mut p = PayloadWriter::new();
                p.push_i64(1_700_000_000);
                p.push_u64(42_000);
                p.push_u32(PROTOCOL_VERSION);
                let _ = write_frame(
                    &mut server_stream,
                    PacketKind::Response,
                    frame.header.id,
                    1,
                    frame.header.request_id,
                    &p.into_bytes(),
                )
                .await;
            }
        }
    });

    // Give the event flood a brief moment to push through the pipe
    thread::sleep(Duration::from_millis(50));
    let t0 = Instant::now();
    let ping_res = client.ping();
    let ping_us = t0.elapsed().as_micros();
    let dropped = client.events_dropped_total();
    println!(
        "6000 events into bounded queue -> ping_ok={}, ping_latency={}us, events_dropped_total={}",
        ping_res.is_ok(),
        ping_us,
        dropped
    );
    let _ = client.shutdown();
    let _ = rt.block_on(flood_handle);
    Ok(())
}

fn bench_multi_terminal_scaling(
    rt: &tokio::runtime::Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    print_header("Multi-Terminal Mt5Manager Scaling (1, 2, 5, 10 Terminals)");
    for &n_terminals in &[1usize, 2, 5, 10] {
        let mgr = Arc::new(Mt5Manager::new());
        let mut servers = Vec::with_capacity(n_terminals);
        let mut ids = Vec::with_capacity(n_terminals);
        for i in 0..n_terminals {
            let id = format!("term_{i}");
            let (cs, ss) = tokio::io::duplex(256 * 1024);
            servers.push(rt.spawn(run_mock_ea_server(ss, Duration::ZERO)));
            let cfg = TerminalConfig::new(id.clone(), format!("pipe_{i}"));
            mgr.connect_with_stream(cfg, cs, true)?;
            ids.push(id);
        }

        let iters_per_term = 500usize;
        let t_all = Instant::now();
        let mut joins = Vec::with_capacity(n_terminals);
        for id in &ids {
            let m = Arc::clone(&mgr);
            let tid = id.clone();
            joins.push(thread::spawn(move || -> mt5_bridge::Result<Vec<u64>> {
                let handle = m
                    .get(&tid)
                    .ok_or_else(|| Mt5Error::Other(format!("missing terminal {tid}")))?;
                let mut local = Vec::with_capacity(iters_per_term);
                for _ in 0..iters_per_term {
                    let t0 = Instant::now();
                    handle.ping()?;
                    local.push(t0.elapsed().as_micros() as u64);
                }
                Ok(local)
            }));
        }

        let mut samples = Vec::with_capacity(n_terminals * iters_per_term);
        for j in joins {
            samples.extend(j.join().map_err(|_| "worker panicked")??);
        }
        LatencyStats::from_samples(samples, t_all.elapsed())
            .print_row(&format!("{n_terminals} terminals x {iters_per_term} pings"));

        let _ = mgr.disconnect_all();
        for s in servers {
            let _ = rt.block_on(s);
        }
    }

    // Fault / slow-terminal isolation: 1 slow terminal (100ms delay) + 9 fast terminals
    print_header("Multi-Terminal Isolation (1 Slow 100ms + 9 Healthy Terminals)");
    let mgr = Arc::new(Mt5Manager::new());
    let mut servers = Vec::with_capacity(10);
    for i in 0..10 {
        let delay = if i == 0 {
            Duration::from_millis(100)
        } else {
            Duration::ZERO
        };
        let (cs, ss) = tokio::io::duplex(256 * 1024);
        servers.push(rt.spawn(run_mock_ea_server(ss, delay)));
        let cfg = TerminalConfig::new(format!("iso_{i}"), format!("iso_pipe_{i}"));
        mgr.connect_with_stream(cfg, cs, true)?;
    }

    let t_iso = Instant::now();
    let mut healthy_joins = Vec::with_capacity(9);
    for i in 1..10 {
        let m = Arc::clone(&mgr);
        let tid = format!("iso_{i}");
        healthy_joins.push(thread::spawn(move || -> mt5_bridge::Result<Vec<u64>> {
            let handle = m
                .get(&tid)
                .ok_or_else(|| Mt5Error::Other(format!("missing terminal {tid}")))?;
            let mut local = Vec::with_capacity(400);
            for _ in 0..400 {
                let t0 = Instant::now();
                handle.ping()?;
                local.push(t0.elapsed().as_micros() as u64);
            }
            Ok(local)
        }));
    }

    let m_slow = Arc::clone(&mgr);
    let slow_join = thread::spawn(move || -> mt5_bridge::Result<Vec<u64>> {
        let handle = m_slow
            .get("iso_0")
            .ok_or_else(|| Mt5Error::Other("missing terminal iso_0".into()))?;
        let mut local = Vec::with_capacity(5);
        for _ in 0..5 {
            let t0 = Instant::now();
            handle.ping()?;
            local.push(t0.elapsed().as_micros() as u64);
        }
        Ok(local)
    });

    let mut healthy_samples = Vec::with_capacity(9 * 400);
    for j in healthy_joins {
        healthy_samples.extend(j.join().map_err(|_| "worker panicked")??);
    }
    let healthy_elapsed = t_iso.elapsed();
    let slow_samples = slow_join.join().map_err(|_| "slow worker panicked")??;
    let slow_elapsed = t_iso.elapsed();

    LatencyStats::from_samples(healthy_samples, healthy_elapsed)
        .print_row("9 healthy terminals (isolated)");
    LatencyStats::from_samples(slow_samples, slow_elapsed)
        .print_row("1 slow terminal (100ms stall)");

    let _ = mgr.disconnect_all();
    for s in servers {
        let _ = rt.block_on(s);
    }
    Ok(())
}

#[cfg(windows)]
fn bench_live_named_pipe() -> Result<(), Box<dyn std::error::Error>> {
    let pipe_name = std::env::var("MT5_PIPE_NAME").unwrap_or_else(|_| "mt5bridge".to_string());
    let secret = std::env::var("MT5_PIPE_SECRET").unwrap_or_else(|_| "test".to_string());

    print_header(&format!(
        "Live 2-Layer Wine Named Pipe -> MT5 EA (\\\\.\\pipe\\{pipe_name})"
    ));

    let client = Arc::new(Mt5Client::connect_with_pipe(&pipe_name, 0, &secret, "")?);
    let symbols = client.symbols_page(0, 16)?;
    let test_sym = symbols
        .iter()
        .find(|s| s.name.contains("EURUSD"))
        .or_else(|| symbols.first())
        .map(|s| s.name.trim_end_matches('\0').to_string())
        .unwrap_or_else(|| "EURUSD".to_string());

    measure_op(20, 200, || client.ping().map(|_| ()))?.print_row("live ping");
    measure_op(20, 200, || client.account_info().map(|_| ()))?.print_row("live account_info");
    measure_op(20, 200, || client.symbol_tick(&test_sym).map(|_| ()))?
        .print_row(&format!("live symbol_tick ({test_sym})"));
    measure_op(20, 200, || client.positions().map(|_| ()))?.print_row("live positions");
    let to_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs() as i64;
    let from_ts = to_ts - 1_000 * 60;
    measure_op(5, 50, || {
        client
            .copy_bars(&test_sym, mt5_bridge::Timeframe::M1, from_ts, to_ts)
            .map(|_| ())
    })?
    .print_row(&format!("live copy_bars 1000xM1 ({test_sym})"));

    // Concurrent multiplexed requests over the single Named Pipe
    let workers = 8usize;
    let iters = 50usize;
    let t_conc = Instant::now();
    let mut joins = Vec::with_capacity(workers);
    for _ in 0..workers {
        let c = Arc::clone(&client);
        joins.push(thread::spawn(move || -> mt5_bridge::Result<Vec<u64>> {
            let mut local = Vec::with_capacity(iters);
            for _ in 0..iters {
                let t0 = Instant::now();
                c.ping()?;
                local.push(t0.elapsed().as_micros() as u64);
            }
            Ok(local)
        }));
    }
    let mut conc_samples = Vec::with_capacity(workers * iters);
    for j in joins {
        conc_samples.extend(j.join().map_err(|_| "worker panicked")??);
    }
    LatencyStats::from_samples(conc_samples, t_conc.elapsed())
        .print_row("live ping concurrent (8 threads)");

    client.shutdown()?;

    // Live reconnect + auth handshake latency (10 cycles)
    let mut rec_samples = Vec::with_capacity(10);
    let t_rec = Instant::now();
    for _ in 0..10 {
        let t0 = Instant::now();
        let c = Mt5Client::connect_with_pipe(&pipe_name, 0, &secret, "")?;
        c.ping()?;
        rec_samples.push(t0.elapsed().as_micros() as u64);
        c.shutdown()?;
    }
    LatencyStats::from_samples(rec_samples, t_rec.elapsed())
        .print_row("live reconnect + auth + ping (10x)");

    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let run_live = args.iter().any(|a| a == "--live")
        || std::env::var("MT5_BENCH_LIVE")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

    if run_live {
        #[cfg(windows)]
        {
            bench_live_named_pipe()?;
            return Ok(());
        }
        #[cfg(not(windows))]
        {
            return Err("--live requires building for a Windows target (e.g. x86_64-pc-windows-gnu under Wine)".into());
        }
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    bench_duplex_single_client(&rt)?;
    bench_event_drop_observability(&rt)?;
    bench_multi_terminal_scaling(&rt)?;
    Ok(())
}
