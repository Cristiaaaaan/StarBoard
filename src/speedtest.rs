//! Speed test against Cloudflare's public speed endpoints
//! (`speed.cloudflare.com/__down`, `__up`), the same ones speed.cloudflare.com
//! uses. Results are appended to a JSONL file.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::state::now_ms;

const BASE: &str = "https://speed.cloudflare.com";
const LATENCY_PROBES: usize = 12;
const STREAMS: usize = 6;
const PHASE: Duration = Duration::from_secs(10);
/// Throughput before this point (TCP slow start) is not counted.
const WARMUP: Duration = Duration::from_secs(2);
const DOWN_REQUEST_BYTES: u64 = 50_000_000;
const UP_REQUEST_BYTES: usize = 25_000_000;
const MAX_RESULTS: usize = 1000;

static ZEROS: [u8; 64 * 1024] = [0; 64 * 1024];

#[derive(Serialize, Deserialize, Clone)]
pub struct SpeedResult {
    pub t_ms: i64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub latency_ms: f64,
    pub jitter_ms: f64,
    /// Cloudflare data centre that served the test (IATA code from `cf-ray`).
    pub colo: Option<String>,
    pub download_bytes: u64,
    pub upload_bytes: u64,
}

#[derive(Serialize, Clone)]
pub struct Progress {
    pub phase: &'static str,
    pub mbps: f64,
    pub started_ms: i64,
}

#[derive(Serialize)]
pub struct SpeedStatus {
    pub running: Option<Progress>,
    pub last_error: Option<String>,
    pub last: Option<SpeedResult>,
    pub every_min: u32,
}

struct Inner {
    running: Option<Progress>,
    last_error: Option<String>,
    results: Vec<SpeedResult>,
    every_min: u32,
}

pub struct SpeedTest {
    inner: Mutex<Inner>,
    http: reqwest::Client,
    path: PathBuf,
}

impl SpeedTest {
    pub fn new(path: PathBuf, every_min: u32) -> Result<Arc<Self>> {
        let mut results: Vec<SpeedResult> = fs::read_to_string(&path)
            .map(|t| t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
            .unwrap_or_default();
        let excess = results.len().saturating_sub(MAX_RESULTS);
        results.drain(..excess);
        let http = reqwest::Client::builder()
            .user_agent(concat!("StarBoard/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(5))
            .build()?;
        let inner = Inner { running: None, last_error: None, results, every_min };
        Ok(Arc::new(Self { inner: Mutex::new(inner), http, path }))
    }

    pub fn status(&self) -> SpeedStatus {
        let i = self.inner.lock().unwrap();
        SpeedStatus {
            running: i.running.clone(),
            last_error: i.last_error.clone(),
            last: i.results.last().cloned(),
            every_min: i.every_min,
        }
    }

    pub fn results(&self) -> Vec<SpeedResult> {
        self.inner.lock().unwrap().results.clone()
    }

    pub fn set_every(&self, minutes: u32) {
        self.inner.lock().unwrap().every_min = minutes;
    }

    fn set_progress(&self, phase: &'static str, mbps: f64) {
        if let Some(p) = self.inner.lock().unwrap().running.as_mut() {
            p.phase = phase;
            p.mbps = mbps;
        }
    }

    /// Starts a test in the background. Returns `false` if one is running.
    pub fn start(self: &Arc<Self>) -> bool {
        {
            let mut i = self.inner.lock().unwrap();
            if i.running.is_some() {
                return false;
            }
            i.running = Some(Progress { phase: "latency", mbps: 0.0, started_ms: now_ms() });
            i.last_error = None;
        }
        let this = Arc::clone(self);
        tokio::spawn(async move {
            let outcome = this.run().await;
            let mut i = this.inner.lock().unwrap();
            i.running = None;
            match outcome {
                Ok(r) => {
                    info!(
                        "speed test: {:.1} down / {:.1} up Mbps, {:.1} ms",
                        r.download_mbps, r.upload_mbps, r.latency_ms
                    );
                    this.append(&r);
                    i.results.push(r);
                    let excess = i.results.len().saturating_sub(MAX_RESULTS);
                    i.results.drain(..excess);
                }
                Err(e) => {
                    warn!("speed test failed: {e:#}");
                    i.last_error = Some(format!("{e:#}"));
                }
            }
        });
        true
    }

    fn append(&self, r: &SpeedResult) {
        let line = serde_json::to_string(r).expect("serializable") + "\n";
        let res = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut f| f.write_all(line.as_bytes()));
        if let Err(e) = res {
            warn!("cannot append to {}: {e}", self.path.display());
        }
    }

    /// Runs a test whenever the configured interval has elapsed.
    pub async fn schedule(self: Arc<Self>) {
        let mut tick = tokio::time::interval(Duration::from_secs(30));
        tick.tick().await;
        loop {
            tick.tick().await;
            let due = {
                let i = self.inner.lock().unwrap();
                let every_ms = i64::from(i.every_min) * 60_000;
                i.every_min > 0
                    && i.running.is_none()
                    && i.results.last().is_none_or(|r| now_ms() - r.t_ms >= every_ms)
            };
            if due {
                self.start();
            }
        }
    }

    async fn run(&self) -> Result<SpeedResult> {
        let t_ms = now_ms();
        let (latency_ms, jitter_ms, colo) = self.latency().await.context("latency")?;

        self.set_progress("download", 0.0);
        let http = self.http.clone();
        let (download_mbps, download_bytes) = self
            .transfer("download", move |bytes, deadline| download(http.clone(), bytes, deadline))
            .await
            .context("download")?;

        self.set_progress("upload", 0.0);
        let http = self.http.clone();
        let (upload_mbps, upload_bytes) = self
            .transfer("upload", move |bytes, deadline| upload(http.clone(), bytes, deadline))
            .await
            .context("upload")?;

        Ok(SpeedResult {
            t_ms,
            download_mbps,
            upload_mbps,
            latency_ms,
            jitter_ms,
            colo,
            download_bytes,
            upload_bytes,
        })
    }

    /// Unloaded HTTP round trip minus the server's own processing time
    /// (`server-timing: cfRequestDuration;dur=…`). The first probe opens the
    /// connection and is discarded.
    async fn latency(&self) -> Result<(f64, f64, Option<String>)> {
        let mut rtts = Vec::with_capacity(LATENCY_PROBES);
        let mut colo = None;
        for probe in 0..=LATENCY_PROBES {
            let t = Instant::now();
            let resp = self
                .http
                .get(format!("{BASE}/__down?bytes=0"))
                .timeout(Duration::from_secs(10))
                .send()
                .await?
                .error_for_status()?;
            let rtt = t.elapsed().as_secs_f64() * 1000.0;
            let h = resp.headers();
            let server_ms = h
                .get("server-timing")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split(';').find_map(|p| p.trim().strip_prefix("dur=")?.parse().ok()))
                .unwrap_or(0.0);
            if colo.is_none() {
                colo = h
                    .get("cf-ray")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.rsplit_once('-'))
                    .map(|(_, c)| c.to_owned());
            }
            resp.bytes().await?;
            if probe > 0 {
                rtts.push((rtt - server_ms).max(0.0));
            }
        }
        let jitter = rtts.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (rtts.len() - 1) as f64;
        rtts.sort_by(f64::total_cmp);
        let median = (rtts[rtts.len() / 2] + rtts[(rtts.len() - 1) / 2]) / 2.0;
        Ok((median, jitter, colo))
    }

    /// Runs `STREAMS` workers for `PHASE`, sharing one byte counter, and
    /// returns the rate after warm-up and the total bytes moved.
    async fn transfer<F, Fut>(&self, phase: &'static str, worker: F) -> Result<(f64, u64)>
    where
        F: Fn(Arc<AtomicU64>, Instant) -> Fut,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        let bytes = Arc::new(AtomicU64::new(0));
        let start = Instant::now();
        let deadline = start + PHASE;
        let workers: Vec<_> =
            (0..STREAMS).map(|_| tokio::spawn(worker(Arc::clone(&bytes), deadline))).collect();
        let mut prev = (start, 0u64);
        let mut warm = None;
        while Instant::now() < deadline && !workers.iter().all(|w| w.is_finished()) {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let (now, b) = (Instant::now(), bytes.load(Relaxed));
            if warm.is_none() && now - start >= WARMUP {
                warm = Some((now, b));
            }
            let dt = (now - prev.0).as_secs_f64();
            self.set_progress(phase, (b - prev.1) as f64 * 8.0 / dt / 1e6);
            prev = (now, b);
        }
        let end = Instant::now();
        let total = bytes.load(Relaxed);
        let mut first_error = None;
        for w in workers {
            if w.is_finished() {
                if let Ok(Err(e)) = w.await {
                    first_error.get_or_insert(e);
                }
            } else {
                w.abort();
            }
        }
        let (warm_t, warm_b) = warm.unwrap_or((start, 0));
        if total <= warm_b {
            match first_error {
                Some(e) => return Err(e),
                None => bail!("no data transferred"),
            }
        }
        let mbps = (total - warm_b) as f64 * 8.0 / (end - warm_t).as_secs_f64() / 1e6;
        Ok((mbps, total))
    }
}

async fn download(http: reqwest::Client, bytes: Arc<AtomicU64>, deadline: Instant) -> Result<()> {
    while Instant::now() < deadline {
        let mut resp = http
            .get(format!("{BASE}/__down?bytes={DOWN_REQUEST_BYTES}"))
            .send()
            .await?
            .error_for_status()?;
        while let Some(chunk) = resp.chunk().await? {
            bytes.fetch_add(chunk.len() as u64, Relaxed);
            if Instant::now() >= deadline {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// Bytes are counted as the body is handed to the connection, so the count
/// runs ahead of the wire by at most the socket send buffer.
async fn upload(http: reqwest::Client, bytes: Arc<AtomicU64>, deadline: Instant) -> Result<()> {
    while Instant::now() < deadline {
        let counter = Arc::clone(&bytes);
        let body = futures_util::stream::unfold(0usize, move |sent| {
            let counter = Arc::clone(&counter);
            async move {
                if sent >= UP_REQUEST_BYTES || Instant::now() >= deadline {
                    return None;
                }
                counter.fetch_add(ZEROS.len() as u64, Relaxed);
                Some((Ok::<_, std::io::Error>(Bytes::from_static(&ZEROS)), sent + ZEROS.len()))
            }
        });
        http.post(format!("{BASE}/__up"))
            .body(reqwest::Body::wrap_stream(body))
            .send()
            .await?
            .error_for_status()?;
    }
    Ok(())
}
