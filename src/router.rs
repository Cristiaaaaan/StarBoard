//! Starlink Wi-Fi router polling (WAN, pings, PoE, connected clients).

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::time::{MissedTickBehavior, interval};
use tracing::{info, warn};

use crate::grpc::DeviceClient;
use crate::labels;
use crate::proto;
use crate::state::{AppState, now_ms};

const EVERY: Duration = Duration::from_secs(3);

#[derive(Serialize, Clone)]
pub struct RouterStatus {
    pub id: String,
    pub hardware_version: String,
    pub software_version: String,
    pub uptime_s: u64,
    pub wan_ipv4: String,
    pub public_ipv4: String,
    pub wan_ipv6: Vec<String>,
    pub secs_since_ipv4_change: f32,
    /// Router → internet ping.
    pub ping_latency_ms: f32,
    pub ping_drop_rate: f32,
    pub dish_ping_latency_ms: f32,
    pub dish_ping_drop_rate: f32,
    pub pop_ping_latency_ms: f32,
    pub pop_ping_drop_rate: f32,
    pub pop_ipv6_ping_latency_ms: f32,
    pub poe: Option<Poe>,
    /// `None` when the client list request failed.
    pub clients: Option<Vec<Client>>,
    /// `None` when the radio stats request failed.
    pub radios: Option<Vec<Radio>>,
}

#[derive(Serialize, Clone)]
pub struct Radio {
    pub band: String,
    /// °C; `None` when the router reports no reading (0).
    pub temp_c: Option<f64>,
    /// Thermal duty cycle in %; below 100 the radio is being throttled.
    pub duty_cycle: u32,
    pub power_reduction: u32,
}

fn radio_list(stats: Vec<proto::RadioStats>) -> Vec<Radio> {
    stats
        .into_iter()
        .map(|r| {
            let th = r.thermal_status.unwrap_or_default();
            Radio {
                band: labels::radio_band(r.band),
                temp_c: (th.temp2 != 0.0).then_some(th.temp2),
                duty_cycle: th.duty_cycle,
                power_reduction: th.power_reduction,
            }
        })
        .collect()
}

#[derive(Serialize, Clone)]
pub struct Poe {
    pub state: String,
    pub power_w: f32,
    pub input_v: f32,
}

#[derive(Serialize, Clone)]
pub struct Client {
    pub name: String,
    pub ip: String,
    pub mac: String,
    pub iface: String,
    pub role: String,
    /// dBm; `None` for wired clients.
    pub signal_dbm: Option<f32>,
    pub snr_db: Option<f32>,
    pub channel_width_mhz: u32,
    /// PHY link rate router → client.
    pub link_down_mbps: u32,
    /// PHY link rate client → router.
    pub link_up_mbps: u32,
    /// Measured traffic, 15 s average.
    pub down_mbps: f32,
    pub up_mbps: f32,
    pub download_mb: u32,
    pub upload_mb: u32,
    pub connected_s: u32,
}

fn client_view(c: proto::WifiClient) -> Client {
    let rx = c.rx_stats.unwrap_or_default();
    let tx = c.tx_stats.unwrap_or_default();
    let wireless = c.signal_strength != 0.0;
    Client {
        name: if c.given_name.is_empty() { c.name } else { c.given_name },
        ip: c.ip_address,
        mac: c.mac_address,
        iface: labels::wifi_iface(c.iface),
        role: labels::wifi_role(c.role),
        signal_dbm: wireless.then_some(c.signal_strength),
        // The router reports -1 when it has no SNR for a client.
        snr_db: (wireless && c.snr > 0.0).then_some(c.snr),
        channel_width_mhz: c.channel_width,
        link_down_mbps: tx.rate_mbps,
        link_up_mbps: rx.rate_mbps,
        // The router occasionally reports tiny negative averages for idle clients.
        down_mbps: tx.throughput_mbps_last_15s_avg.max(0.0),
        up_mbps: rx.throughput_mbps_last_15s_avg.max(0.0),
        download_mb: c.download_mb,
        upload_mb: c.upload_mb,
        connected_s: c.associated_time_s,
    }
}

fn client_list(clients: Vec<proto::WifiClient>) -> Vec<Client> {
    let mut out: Vec<Client> = clients
        .into_iter()
        .filter(|c| c.role != labels::ROLE_CONTROLLER)
        .map(client_view)
        .collect();
    out.sort_by(|a, b| (b.down_mbps + b.up_mbps).total_cmp(&(a.down_mbps + a.up_mbps)));
    out
}

fn status_view(
    s: proto::WifiGetStatusResponse,
    clients: Option<Vec<Client>>,
    radios: Option<Vec<Radio>>,
) -> RouterStatus {
    let info = s.device_info.unwrap_or_default();
    RouterStatus {
        id: info.id,
        hardware_version: info.hardware_version,
        software_version: info.software_version,
        uptime_s: s.device_state.map_or(0, |d| d.uptime_s),
        wan_ipv4: s.ipv4_wan_address,
        public_ipv4: s.public_ipv4,
        wan_ipv6: s.ipv6_wan_addresses,
        secs_since_ipv4_change: s.secs_since_last_public_ipv4_change,
        ping_latency_ms: s.ping_latency_ms,
        ping_drop_rate: s.ping_drop_rate,
        dish_ping_latency_ms: s.dish_ping_latency_ms,
        dish_ping_drop_rate: s.dish_ping_drop_rate,
        pop_ping_latency_ms: s.pop_ping_latency_ms,
        pop_ping_drop_rate: s.pop_ping_drop_rate,
        pop_ipv6_ping_latency_ms: s.pop_ipv6_ping_latency_ms,
        poe: s.poe_stats.map(|p| Poe {
            state: labels::poe_state(p.poe_state),
            power_w: p.poe_power,
            input_v: p.vsns_vin,
        }),
        clients,
        radios,
    }
}

pub async fn poll(state: Arc<AppState>, client: DeviceClient) {
    let mut tick = interval(EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut was_ok = None;
    loop {
        tick.tick().await;
        let (status, clients, radios) =
            tokio::join!(client.wifi_status(), client.wifi_clients(), client.wifi_radio_stats());
        let clients = clients.ok().map(|c| client_list(c.clients));
        let radios = radios.ok().map(|r| radio_list(r.radio_stats));
        let result = status.map(|s| status_view(s, clients, radios));
        if was_ok != Some(result.is_ok()) {
            match &result {
                Ok(_) => info!("router reachable"),
                Err(e) => warn!("router unreachable: {e:#}"),
            }
            was_ok = Some(result.is_ok());
        }
        let mut router = state.router.write().unwrap();
        match result {
            Ok(r) => {
                router.status = Some(r);
                router.last_ok_ms = now_ms();
                router.error = None;
            }
            Err(e) => {
                router.status = None;
                router.error = Some(format!("{e:#}"));
            }
        }
    }
}
