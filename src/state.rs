//! Shared state written by the pollers and read by the HTTP handlers.

use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tokio::sync::watch;

use crate::dish::{DishHistory, DishStatus, ObstructionMap, Sample};
use crate::metrics::MetricsStore;
use crate::router::RouterStatus;
use crate::speedtest::{SpeedStatus, SpeedTest};

/// Samples sent with each tick; browsers drop the ones they already have.
const TAIL: usize = 5;

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

#[derive(Default)]
pub struct DishState {
    pub status: Option<DishStatus>,
    pub history: Option<Arc<DishHistory>>,
    pub map: Option<Arc<ObstructionMap>>,
    pub last_ok_ms: i64,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct RouterState {
    pub status: Option<RouterStatus>,
    pub last_ok_ms: i64,
    pub error: Option<String>,
}

pub struct AppState {
    pub dish_addr: String,
    pub router_addr: Option<String>,
    pub dish: RwLock<DishState>,
    pub router: RwLock<RouterState>,
    pub metrics: Mutex<MetricsStore>,
    pub speed: Arc<SpeedTest>,
    ticks: watch::Sender<Arc<str>>,
}

#[derive(Serialize)]
struct DeviceView<'a, T> {
    addr: &'a str,
    status: Option<&'a T>,
    error: Option<&'a str>,
    last_ok_ms: i64,
}

#[derive(Serialize)]
struct Snapshot<'a> {
    now_ms: i64,
    dish: DeviceView<'a, DishStatus>,
    /// `None` when router polling is disabled.
    router: Option<DeviceView<'a, RouterStatus>>,
    speedtest: SpeedStatus,
    tail: Vec<Sample>,
    event_count: usize,
    map_fetched_ms: Option<i64>,
}

impl AppState {
    pub fn new(
        dish_addr: String,
        router_addr: Option<String>,
        metrics: MetricsStore,
        speed: Arc<SpeedTest>,
    ) -> Arc<Self> {
        let (ticks, _) = watch::channel(Arc::from("{}"));
        let state = Arc::new(Self {
            dish_addr,
            router_addr,
            dish: RwLock::default(),
            router: RwLock::default(),
            metrics: Mutex::new(metrics),
            speed,
            ticks,
        });
        state.publish();
        state
    }

    pub fn snapshot_json(&self) -> String {
        let dish = self.dish.read().unwrap();
        let router = self.router.read().unwrap();
        let snap = Snapshot {
            now_ms: now_ms(),
            dish: DeviceView {
                addr: &self.dish_addr,
                status: dish.status.as_ref(),
                error: dish.error.as_deref(),
                last_ok_ms: dish.last_ok_ms,
            },
            router: self.router_addr.as_deref().map(|addr| DeviceView {
                addr,
                status: router.status.as_ref(),
                error: router.error.as_deref(),
                last_ok_ms: router.last_ok_ms,
            }),
            speedtest: self.speed.status(),
            tail: dish.history.as_ref().map(|h| h.tail(TAIL)).unwrap_or_default(),
            event_count: dish.history.as_ref().map_or(0, |h| h.events.len()),
            map_fetched_ms: dish.map.as_ref().map(|m| m.fetched_ms),
        };
        serde_json::to_string(&snap).expect("serializable")
    }

    /// Pushes a fresh snapshot to every open event stream.
    pub fn publish(&self) {
        self.ticks.send_replace(Arc::from(self.snapshot_json()));
    }

    pub fn subscribe(&self) -> watch::Receiver<Arc<str>> {
        self.ticks.subscribe()
    }
}
