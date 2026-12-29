//! mt5-bridge operational CLI.
//!
//! Commands: `doctor`, `stats`, `tail`, `wal verify`.
//!
//! This binary is built only with the `cli` feature; clap is a CLI-only
//! dependency and the library remains free of CLI dependencies.

use clap::Parser;
use mt5_bridge::{
    health::{doctor, HealthReport, HealthStatus},
    Mt5Client,
};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(name = "mt5-bridge")]
#[command(about = "mt5-bridge operational CLI")]
enum Cli {
    /// Run health and readiness checks: pipe, auth, protocol, account,
    /// reconciliation, WAL.
    Doctor(DoctorArgs),
    /// Print bridge statistics.
    Stats(StatsArgs),
    /// Stream trade/tick events (requires the `async` feature).
    Tail(TailArgs),
    /// Print the wire layout (sizes and field offsets) and JSON Schema for the
    /// MT5 wire-protocol types (requires the `schema` feature).
    Schema(SchemaArgs),
    /// Verify a WAL store (requires the `wal` feature).
    Wal(WalArgs),
}

#[derive(Parser, Debug)]
struct DoctorArgs {
    /// Attempt to connect to MT5 for protocol, account, and stats checks.
    #[arg(long)]
    connect: bool,
    /// Path to the WAL store to verify.
    #[arg(long)]
    wal: Option<PathBuf>,
}

#[derive(Parser, Debug)]
struct StatsArgs {}

#[derive(Parser, Debug)]
struct TailArgs {
    /// Symbol to tail ticks for.
    #[arg(long)]
    symbol: Option<String>,
    /// Maximum number of events to print.
    #[arg(long, short = 'n')]
    count: Option<usize>,
}

#[derive(Parser, Debug)]
struct SchemaArgs {}

#[derive(Parser, Debug)]
struct WalArgs {
    #[command(subcommand)]
    command: WalCommand,
}

#[derive(Parser, Debug)]
enum WalCommand {
    /// Verify a WAL store.
    Verify {
        /// Path to the WAL store.
        path: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli {
        Cli::Doctor(args) => run_doctor(args),
        Cli::Stats(args) => run_stats(args),
        Cli::Tail(args) => run_tail(args),
        Cli::Schema(args) => run_schema(args),
        Cli::Wal(args) => run_wal(args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn run_doctor(args: DoctorArgs) -> Result<(), Box<dyn std::error::Error>> {
    let manager = mt5_bridge::reconciliation::OrderManager::new(
        mt5_bridge::constants::EA_DEFAULT_STRATEGY_MAGIC,
    );

    let client = if args.connect {
        Some(Mt5Client::connect(0, "", "")?)
    } else {
        None
    };

    let report = doctor(client.as_ref(), &manager, args.wal.as_deref());
    print_report(&report);

    if report.is_healthy() {
        Ok(())
    } else {
        Err("doctor reports unhealthy status".into())
    }
}

fn run_stats(_args: StatsArgs) -> Result<(), Box<dyn std::error::Error>> {
    let client = Mt5Client::connect(0, "", "")?;
    let stats = client.stats()?;
    println!("uptime_secs: {}", stats.uptime_secs);
    println!("requests_total: {}", stats.requests_total);
    println!("tick_drops: {}", stats.tick_drops);
    println!("trade_drops: {}", stats.trade_drops);
    println!("book_drops: {}", stats.book_drops);
    println!("bar_drops: {}", stats.bar_drops);
    println!("tick_queue_depth: {}", stats.tick_queue_depth);
    println!("trade_queue_depth: {}", stats.trade_queue_depth);
    println!("latency_p50_us: {}", stats.latency_p50_us);
    println!("latency_p95_us: {}", stats.latency_p95_us);
    println!("latency_p99_us: {}", stats.latency_p99_us);
    println!("last_error: {}", stats.last_error);
    println!("protocol: v{}", stats.protocol);
    Ok(())
}

fn run_tail(args: TailArgs) -> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(run_tail_async(args))
}

async fn run_tail_async(args: TailArgs) -> Result<(), Box<dyn std::error::Error>> {
    let client = Mt5Client::connect(0, "", "")?;
    let max = args.count;
    let mut count = 0usize;

    if let Some(symbol) = &args.symbol {
        let mut sub = client.subscribe_ticks(symbol)?;
        while let Some(tick) = sub.recv().await {
            println!("{}", serde_json::to_string(&tick)?);
            count += 1;
            if let Some(max) = max {
                if count >= max {
                    break;
                }
            }
        }
    } else {
        let mut sub = client.subscribe_trade()?;
        while let Ok(Some(ev)) = sub.recv_checked().await {
            println!("{}", serde_json::to_string(&ev)?);
            count += 1;
            if let Some(max) = max {
                if count >= max {
                    break;
                }
            }
        }
    }

    Ok(())
}

fn run_schema(_args: SchemaArgs) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "schema")]
    {
        println!("{}", mt5_bridge::schema::wire_layout_report());
        println!("{}", mt5_bridge::schema::json_schema_report());
        Ok(())
    }
    #[cfg(not(feature = "schema"))]
    {
        let _ = _args;
        Err("schema requires the schema feature".into())
    }
}

fn run_wal(args: WalArgs) -> Result<(), Box<dyn std::error::Error>> {
    match args.command {
        WalCommand::Verify { path } => {
            #[cfg(feature = "wal")]
            {
                // `verify_file` is read-only: it never creates, truncates,
                // migrates, or writes to the WAL. It exits non-zero (via the
                // error below) when the WAL is invalid.
                let report = mt5_bridge::wal::WalOrderStore::verify_file(&path)?;
                if !report.valid {
                    return Err(format!(
                        "WAL '{}' is invalid: valid end {} / file length {} ({} discarded bytes)",
                        path.display(),
                        report.valid_end,
                        report.file_len,
                        report.discarded_bytes
                    )
                    .into());
                }
                println!(
                    "WAL at {} is valid ({} bytes)",
                    path.display(),
                    report.file_len
                );
                Ok(())
            }
            #[cfg(not(feature = "wal"))]
            {
                let _ = path;
                Err("wal verify requires the wal feature".into())
            }
        }
    }
}

fn print_report(report: &HealthReport) {
    for check in &report.checks {
        let status = match check.status {
            HealthStatus::Ok => "OK",
            HealthStatus::Warn => "WARN",
            HealthStatus::Fail => "FAIL",
        };
        println!("[{status}] {}: {}", check.name, check.detail);
    }
    let overall = if report.is_healthy() {
        "healthy"
    } else {
        "unhealthy"
    };
    println!("overall: {overall}");
}
