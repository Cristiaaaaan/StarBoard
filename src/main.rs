//! StarBoard: real-time Starlink dashboard. Polls the dish (and optionally
//! the Starlink router) over the local gRPC API and shows the UI in its own
//! window. `--server` runs headless and serves the UI to browsers instead.

// No console window behind the app in release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod desktop;
mod dish;
mod grpc;
mod labels;
mod metrics;
mod proto;
mod router;
mod speedtest;
mod state;
mod web;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::grpc::DeviceClient;
use crate::metrics::MetricsStore;
use crate::speedtest::SpeedTest;
use crate::state::{AppState, now_ms};

struct Config {
    server: bool,
    dish: String,
    router: Option<String>,
    bind: String,
    data_dir: PathBuf,
    speedtest_every_min: u32,
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| default.to_owned())
}

impl Config {
    fn load() -> Result<Self> {
        let mut server = false;
        for arg in std::env::args().skip(1) {
            match arg.as_str() {
                "--server" => server = true,
                other => bail!("unknown argument {other:?} (only --server is supported)"),
            }
        }
        let router = env_or("STARBOARD_ROUTER", "192.168.1.1:9000");
        let every = env_or("STARBOARD_SPEEDTEST_EVERY_MIN", "0");
        let speedtest_every_min: u32 =
            every.parse().with_context(|| format!("STARBOARD_SPEEDTEST_EVERY_MIN={every:?} is not a number"))?;
        if speedtest_every_min > 24 * 60 {
            bail!("STARBOARD_SPEEDTEST_EVERY_MIN must be 0..=1440");
        }
        let data_dir = match std::env::var_os("STARBOARD_DATA").filter(|v| !v.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => dirs::data_dir().context("no per-user data folder; set STARBOARD_DATA")?.join("StarBoard"),
        };
        Ok(Self {
            server,
            dish: env_or("STARBOARD_DISH", "192.168.100.1:9200"),
            router: (!router.eq_ignore_ascii_case("off")).then_some(router),
            bind: env_or("STARBOARD_BIND", "0.0.0.0:5000"),
            data_dir,
            speedtest_every_min,
        })
    }
}

/// Logs go to the terminal, or to `starboard.log` in the data folder when
/// the app runs without a console.
fn init_logging(cfg: &Config) -> Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    if cfg!(all(windows, not(debug_assertions))) && !cfg.server {
        let file = std::fs::File::create(cfg.data_dir.join("starboard.log"))?;
        tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false).with_writer(std::sync::Mutex::new(file)).init();
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }
    Ok(())
}

fn start_pollers(cfg: &Config) -> Result<Arc<AppState>> {
    let metrics = MetricsStore::load(cfg.data_dir.join("metrics.jsonl"), now_ms() / 1000);
    let speed = SpeedTest::new(cfg.data_dir.join("speedtests.jsonl"), cfg.speedtest_every_min)?;
    let state = AppState::new(cfg.dish.clone(), cfg.router.clone(), metrics, speed.clone());
    tokio::spawn(dish::poll(state.clone(), DeviceClient::new(&cfg.dish)?));
    if let Some(addr) = &cfg.router {
        tokio::spawn(router::poll(state.clone(), DeviceClient::new(addr)?));
    }
    tokio::spawn(speed.schedule());
    Ok(state)
}

fn run() -> Result<()> {
    let cfg = Config::load()?;
    std::fs::create_dir_all(&cfg.data_dir)
        .with_context(|| format!("cannot create data folder {}", cfg.data_dir.display()))?;
    init_logging(&cfg)?;
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    let _guard = rt.enter();
    let state = start_pollers(&cfg)?;
    let devices = format!("dish {}, router {}", cfg.dish, cfg.router.as_deref().unwrap_or("off"));

    if cfg.server {
        let listener = rt
            .block_on(tokio::net::TcpListener::bind(&cfg.bind))
            .with_context(|| format!("cannot listen on {}", cfg.bind))?;
        info!("StarBoard on http://{} ({devices})", listener.local_addr()?);
        rt.block_on(async { axum::serve(listener, web::router(state)).await })?;
        return Ok(());
    }

    // The window talks to the same HTTP API on a private loopback port.
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let url = format!("http://{}/", listener.local_addr()?);
    info!("StarBoard window on {url} ({devices}), data in {}", cfg.data_dir.display());
    rt.spawn(async move { axum::serve(listener, web::router(state)).await });
    desktop::run(&url, &cfg.data_dir)
}

fn main() {
    if let Err(e) = run() {
        tracing::error!("{e:#}");
        desktop::fatal(&format!("{e:#}"));
        std::process::exit(1);
    }
}
