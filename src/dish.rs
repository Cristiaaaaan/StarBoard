//! Dish polling and the JSON views built from its responses.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::time::{MissedTickBehavior, interval};
use tracing::{info, warn};

use crate::grpc::DeviceClient;
use crate::labels;
use crate::proto;
use crate::state::{AppState, now_ms};

const STATUS_EVERY: Duration = Duration::from_secs(1);
const MAP_EVERY: Duration = Duration::from_secs(30);

#[derive(Serialize, Clone)]
pub struct DishStatus {
    pub id: String,
    pub hardware_version: String,
    pub software_version: String,
    pub manufactured_version: String,
    pub build_id: String,
    pub country_code: String,
    pub utc_offset_s: i32,
    pub bootcount: i32,
    pub uptime_s: u64,
    /// Present only while the dish reports an ongoing outage.
    pub outage: Option<Outage>,
    /// `None` when every ping in the last second was dropped.
    pub latency_ms: Option<f32>,
    pub drop_rate: f32,
    pub downlink_bps: f32,
    pub uplink_bps: f32,
    pub signal_quality: f32,
    pub snr_above_noise_floor: bool,
    pub snr_persistently_low: bool,
    pub obstruction: Obstruction,
    pub alerts: Vec<&'static str>,
    pub ready_states: Vec<(&'static str, bool)>,
    pub gps_valid: bool,
    pub gps_sats: u32,
    pub alignment: Alignment,
    pub eth_speed_mbps: i32,
    pub class_of_service: String,
    pub mobility_class: String,
    pub disablement_code: String,
    pub dl_restriction: String,
    pub ul_restriction: String,
    pub software_update: SoftwareUpdate,
    pub init_durations: Vec<(&'static str, i32)>,
    pub connected_routers: Vec<String>,
    pub stow_requested: bool,
    pub config: Option<Config>,
    pub power_source: Option<String>,
    pub battery: Option<Battery>,
}

#[derive(Serialize, Clone)]
pub struct Outage {
    pub cause: String,
    pub duration_s: f64,
    pub did_switch: bool,
}

#[derive(Serialize, Clone)]
pub struct Obstruction {
    pub currently_obstructed: bool,
    pub fraction_obstructed: f32,
    pub time_obstructed: f32,
    pub valid_s: f32,
    pub patches_valid: u32,
    pub map_valid: bool,
    /// `None` until the dish has enough data (it reports NaN / invalid).
    pub avg_prolonged_duration_s: Option<f32>,
    pub avg_prolonged_interval_s: Option<f32>,
}

#[derive(Serialize, Clone)]
pub struct Alignment {
    pub tilt_deg: f32,
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub desired_azimuth_deg: f32,
    pub desired_elevation_deg: f32,
    pub attitude_state: String,
    pub attitude_uncertainty_deg: f32,
}

#[derive(Serialize, Clone)]
pub struct SoftwareUpdate {
    pub state: String,
    pub progress: f32,
    pub requires_reboot: bool,
    pub reboot_ready: bool,
}

#[derive(Serialize, Clone)]
pub struct Config {
    pub snow_melt_mode: String,
    pub level_dish_mode: String,
    pub power_save_mode: bool,
    pub power_save_start_minutes: u32,
    pub power_save_duration_minutes: u32,
    pub swupdate_reboot_hour: u32,
}

#[derive(Serialize, Clone)]
pub struct Battery {
    pub state_of_charge: u32,
    pub is_charging: bool,
    pub power_w: f32,
    pub time_to_charge_minutes: u32,
    pub time_to_empty_minutes: u32,
    pub temperature_c: f32,
}

/// The dish's 1 Hz ring buffers, unrolled oldest → newest.
#[derive(Serialize)]
pub struct DishHistory {
    /// Sequence number of the sample after the newest one.
    pub current: u64,
    pub fetched_ms: i64,
    pub latency_ms: Vec<Option<f32>>,
    pub drop_rate: Vec<f32>,
    pub downlink_bps: Vec<f32>,
    pub uplink_bps: Vec<f32>,
    /// Empty when the firmware reports no power samples.
    pub power_w: Vec<f32>,
    pub events: Vec<Event>,
    pub log_start_ms: i64,
}

#[derive(Serialize, Clone)]
pub struct Event {
    pub severity: String,
    pub reason: String,
    pub start_ms: i64,
    pub duration_s: f64,
    pub device_id: String,
}

/// One history sample, pushed to browsers every second.
#[derive(Serialize, Clone)]
pub struct Sample {
    pub seq: u64,
    pub latency_ms: Option<f32>,
    pub drop_rate: f32,
    pub downlink_bps: f32,
    pub uplink_bps: f32,
    pub power_w: Option<f32>,
}

#[derive(Serialize)]
pub struct ObstructionMap {
    pub rows: u32,
    pub cols: u32,
    /// Row-major, -1 = no data, otherwise 0..1 signal quality per sky patch.
    pub snr: Vec<f32>,
    pub min_elevation_deg: f32,
    pub max_theta_deg: f32,
    pub frame: String,
    pub fetched_ms: i64,
}

fn finite(v: f32) -> Option<f32> {
    v.is_finite().then_some(v)
}

fn latency(latency_ms: f32, drop_rate: f32) -> Option<f32> {
    (drop_rate < 1.0 && latency_ms > 0.0).then_some(latency_ms)
}

fn status_view(s: proto::DishGetStatusResponse) -> DishStatus {
    let info = s.device_info.unwrap_or_default();
    let obs = s.obstruction_stats.unwrap_or_default();
    let al = s.alignment_stats.unwrap_or_default();
    let gps = s.gps_stats.unwrap_or_default();
    let upd = s.software_update_stats.unwrap_or_default();
    let power = s.power_source_stats.unwrap_or_default();
    DishStatus {
        id: info.id,
        hardware_version: info.hardware_version,
        software_version: info.software_version,
        manufactured_version: info.manufactured_version,
        build_id: info.build_id,
        country_code: info.country_code,
        utc_offset_s: info.utc_offset_s,
        bootcount: info.bootcount,
        uptime_s: s.device_state.map_or(0, |d| d.uptime_s),
        outage: s.outage.map(|o| Outage {
            cause: labels::outage_cause(o.cause),
            duration_s: o.duration_ns as f64 / 1e9,
            did_switch: o.did_switch,
        }),
        latency_ms: latency(s.pop_ping_latency_ms, s.pop_ping_drop_rate),
        drop_rate: s.pop_ping_drop_rate,
        downlink_bps: s.downlink_throughput_bps,
        uplink_bps: s.uplink_throughput_bps,
        signal_quality: s.signal_quality,
        snr_above_noise_floor: s.is_snr_above_noise_floor,
        snr_persistently_low: s.is_snr_persistently_low,
        obstruction: Obstruction {
            currently_obstructed: obs.currently_obstructed,
            fraction_obstructed: obs.fraction_obstructed,
            time_obstructed: obs.time_obstructed,
            valid_s: obs.valid_s,
            patches_valid: obs.patches_valid,
            map_valid: obs.map_valid,
            avg_prolonged_duration_s: obs
                .avg_prolonged_obstruction_valid
                .then_some(obs.avg_prolonged_obstruction_duration_s)
                .and_then(finite),
            avg_prolonged_interval_s: obs
                .avg_prolonged_obstruction_valid
                .then_some(obs.avg_prolonged_obstruction_interval_s)
                .and_then(finite),
        },
        alerts: s.alerts.unwrap_or_default().active(),
        ready_states: s.ready_states.unwrap_or_default().all(),
        gps_valid: gps.gps_valid,
        gps_sats: gps.gps_sats,
        alignment: Alignment {
            tilt_deg: al.tilt_angle_deg,
            azimuth_deg: al.boresight_azimuth_deg,
            elevation_deg: al.boresight_elevation_deg,
            desired_azimuth_deg: al.desired_boresight_azimuth_deg,
            desired_elevation_deg: al.desired_boresight_elevation_deg,
            attitude_state: labels::attitude_state(al.attitude_estimation_state),
            attitude_uncertainty_deg: al.attitude_uncertainty_deg,
        },
        eth_speed_mbps: s.eth_speed_mbps,
        class_of_service: labels::class_of_service(s.class_of_service),
        mobility_class: labels::mobility_class(s.mobility_class),
        disablement_code: labels::disablement_code(s.disablement_code),
        dl_restriction: labels::rate_limit_reason(s.dl_bandwidth_restricted_reason),
        ul_restriction: labels::rate_limit_reason(s.ul_bandwidth_restricted_reason),
        software_update: SoftwareUpdate {
            state: labels::software_update_state(s.software_update_state),
            progress: upd.software_update_progress,
            requires_reboot: upd.update_requires_reboot,
            reboot_ready: s.swupdate_reboot_ready,
        },
        init_durations: s.initialization_duration_seconds.unwrap_or_default().pairs(),
        connected_routers: s.connected_routers,
        stow_requested: s.stow_requested,
        config: s.config.map(|c| Config {
            snow_melt_mode: labels::snow_melt_mode(c.snow_melt_mode),
            level_dish_mode: labels::level_dish_mode(c.level_dish_mode),
            power_save_mode: c.power_save_mode,
            power_save_start_minutes: c.power_save_start_minutes,
            power_save_duration_minutes: c.power_save_duration_minutes,
            swupdate_reboot_hour: c.swupdate_reboot_hour,
        }),
        power_source: (power.power_source != 0).then(|| labels::power_source(power.power_source)),
        battery: power.battery_stats.filter(|b| b.battery_attached).map(|b| Battery {
            state_of_charge: b.state_of_charge,
            is_charging: b.is_charging,
            power_w: b.power_w,
            time_to_charge_minutes: b.time_to_charge_minutes,
            time_to_empty_minutes: b.time_to_empty_minutes,
            temperature_c: b.temperature_c,
        }),
    }
}

/// Unrolls a ring buffer whose newest sample has sequence `current - 1`,
/// returning the last `count` samples oldest → newest.
fn unroll(buf: &[f32], current: u64, count: u64) -> Vec<f32> {
    let n = buf.len() as u64;
    if n < count {
        return Vec::new();
    }
    (current - count..current).map(|seq| buf[(seq % n) as usize]).collect()
}

fn history_view(h: proto::DishGetHistoryResponse, fetched_ms: i64) -> DishHistory {
    let lens = [
        h.pop_ping_latency_ms.len(),
        h.pop_ping_drop_rate.len(),
        h.downlink_throughput_bps.len(),
        h.uplink_throughput_bps.len(),
    ];
    let count = (*lens.iter().min().unwrap_or(&0) as u64).min(h.current);
    let drop_rate = unroll(&h.pop_ping_drop_rate, h.current, count);
    let latency_ms = unroll(&h.pop_ping_latency_ms, h.current, count)
        .into_iter()
        .zip(&drop_rate)
        .map(|(l, &d)| latency(l, d))
        .collect();
    let power = if h.power_consumption_w.is_empty() { &h.power_in } else { &h.power_consumption_w };
    let log = h.event_log.unwrap_or_default();
    let mut events: Vec<Event> = log
        .events
        .into_iter()
        .map(|e| Event {
            severity: labels::event_severity(e.severity),
            reason: labels::event_reason(e.reason),
            start_ms: e.start_timestamp_ns / 1_000_000,
            duration_s: e.duration_ns as f64 / 1e9,
            device_id: e.device_id,
        })
        .collect();
    events.sort_by_key(|e| e.start_ms);
    DishHistory {
        current: h.current,
        fetched_ms,
        latency_ms,
        drop_rate,
        downlink_bps: unroll(&h.downlink_throughput_bps, h.current, count),
        uplink_bps: unroll(&h.uplink_throughput_bps, h.current, count),
        power_w: unroll(power, h.current, count),
        events,
        log_start_ms: log.start_timestamp_ns / 1_000_000,
    }
}

impl DishHistory {
    /// The newest `n` samples.
    pub fn tail(&self, n: usize) -> Vec<Sample> {
        let len = self.drop_rate.len();
        let first_seq = self.current - len as u64;
        (len.saturating_sub(n)..len)
            .map(|i| Sample {
                seq: first_seq + i as u64,
                latency_ms: self.latency_ms[i],
                drop_rate: self.drop_rate[i],
                downlink_bps: self.downlink_bps[i],
                uplink_bps: self.uplink_bps[i],
                power_w: self.power_w.get(i).copied(),
            })
            .collect()
    }
}

fn map_view(m: proto::DishGetObstructionMapResponse, fetched_ms: i64) -> ObstructionMap {
    ObstructionMap {
        rows: m.num_rows,
        cols: m.num_cols,
        snr: m.snr,
        min_elevation_deg: m.min_elevation_deg,
        max_theta_deg: m.max_theta_deg,
        frame: labels::map_frame(m.map_reference_frame),
        fetched_ms,
    }
}

pub async fn poll(state: Arc<AppState>, client: DeviceClient) {
    let mut tick = interval(STATUS_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut map_due = Instant::now();
    let mut was_ok = None;
    loop {
        tick.tick().await;
        let (status, history) = tokio::join!(client.dish_status(), client.dish_history());
        let now = now_ms();
        let ok = status.is_ok();
        if was_ok != Some(ok) {
            match &status {
                Ok(_) => info!("dish reachable"),
                Err(e) => warn!("dish unreachable: {e:#}"),
            }
            was_ok = Some(ok);
        }
        let history = history.ok().map(|h| Arc::new(history_view(h, now)));
        if let Some(h) = &history {
            state.metrics.lock().unwrap().ingest(h, now / 1000);
        }
        {
            let mut dish = state.dish.write().unwrap();
            match status {
                Ok(s) => {
                    dish.status = Some(status_view(s));
                    dish.last_ok_ms = now;
                    dish.error = None;
                }
                Err(e) => {
                    dish.status = None;
                    dish.error = Some(format!("{e:#}"));
                }
            }
            if history.is_some() {
                dish.history = history;
            }
        }
        if ok && Instant::now() >= map_due {
            map_due = Instant::now() + MAP_EVERY;
            match client.dish_obstruction_map().await {
                Ok(m) => state.dish.write().unwrap().map = Some(Arc::new(map_view(m, now_ms()))),
                Err(e) => warn!("obstruction map: {e:#}"),
            }
        }
        state.publish();
    }
}

#[cfg(test)]
mod tests {
    use super::unroll;

    #[test]
    fn unroll_orders_a_wrapped_ring_oldest_first() {
        // Ring of 4 after 6 writes (seq 0..=5): slots hold seq 4, 5, 2, 3.
        let ring = [4.0, 5.0, 2.0, 3.0];
        assert_eq!(unroll(&ring, 6, 4), vec![2.0, 3.0, 4.0, 5.0]);
        assert_eq!(unroll(&ring, 6, 2), vec![4.0, 5.0]);
    }
}
