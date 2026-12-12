//! Hand-written subset of the `SpaceX.API.Device` protobuf schema.
//!
//! Field numbers come from the descriptors served by the dish/router gRPC
//! reflection endpoint (dish firmware 2026.11.18, API 45; router API 137).
//! Only the fields StarBoard displays are declared; prost skips the rest.
//! Enum fields are kept as raw `i32` and named in `labels.rs`.

use prost::Message;

/// Empty request payloads (`GetStatusRequest`, `GetHistoryRequest`, ...).
#[derive(Clone, PartialEq, Message)]
pub struct Empty {}

#[derive(Clone, PartialEq, Message)]
pub struct Request {
    #[prost(uint64, tag = "1")]
    pub id: u64,
    #[prost(oneof = "request::Kind", tags = "1004, 1007, 1036, 2008, 3002")]
    pub kind: Option<request::Kind>,
}

pub mod request {
    #[derive(Clone, PartialEq, prost::Oneof)]
    pub enum Kind {
        #[prost(message, tag = "1004")]
        GetStatus(super::Empty),
        #[prost(message, tag = "1007")]
        GetHistory(super::Empty),
        #[prost(message, tag = "1036")]
        GetRadioStats(super::Empty),
        #[prost(message, tag = "2008")]
        DishGetObstructionMap(super::Empty),
        #[prost(message, tag = "3002")]
        WifiGetClients(super::Empty),
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct Response {
    #[prost(uint64, tag = "3")]
    pub api_version: u64,
    #[prost(oneof = "response::Kind", tags = "1035, 2004, 2006, 2008, 3002, 3004")]
    pub kind: Option<response::Kind>,
}

pub mod response {
    #[derive(Clone, PartialEq, prost::Oneof)]
    pub enum Kind {
        #[prost(message, tag = "1035")]
        GetRadioStats(super::GetRadioStatsResponse),
        #[prost(message, tag = "2004")]
        DishGetStatus(super::DishGetStatusResponse),
        #[prost(message, tag = "2006")]
        DishGetHistory(super::DishGetHistoryResponse),
        #[prost(message, tag = "2008")]
        DishGetObstructionMap(super::DishGetObstructionMapResponse),
        #[prost(message, tag = "3002")]
        WifiGetClients(super::WifiGetClientsResponse),
        #[prost(message, tag = "3004")]
        WifiGetStatus(super::WifiGetStatusResponse),
    }
}

/// Declares a message made only of bool flags plus `active()`, which lists
/// the names of the flags that are set.
macro_rules! flags {
    ($name:ident { $($field:ident = $tag:tt),* $(,)? }) => {
        #[derive(Clone, PartialEq, Message)]
        pub struct $name {
            $( #[prost(bool, tag = $tag)] pub $field: bool, )*
        }
        impl $name {
            #[allow(dead_code)]
            pub fn active(&self) -> Vec<&'static str> {
                let mut out = Vec::new();
                $( if self.$field { out.push(stringify!($field)); } )*
                out
            }
            #[allow(dead_code)]
            pub fn all(&self) -> Vec<(&'static str, bool)> {
                vec![$( (stringify!($field), self.$field), )*]
            }
        }
    };
}

// ---------------------------------------------------------------- common

#[derive(Clone, PartialEq, Message)]
pub struct DeviceInfo {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub hardware_version: String,
    #[prost(string, tag = "3")]
    pub software_version: String,
    #[prost(string, tag = "4")]
    pub country_code: String,
    #[prost(int32, tag = "5")]
    pub utc_offset_s: i32,
    #[prost(int32, tag = "8")]
    pub bootcount: i32,
    #[prost(string, tag = "11")]
    pub manufactured_version: String,
    #[prost(string, tag = "15")]
    pub build_id: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct DeviceState {
    #[prost(uint64, tag = "1")]
    pub uptime_s: u64,
}

// ---------------------------------------------------------------- dish status

#[derive(Clone, PartialEq, Message)]
pub struct DishGetStatusResponse {
    #[prost(message, optional, tag = "1")]
    pub device_info: Option<DeviceInfo>,
    #[prost(message, optional, tag = "2")]
    pub device_state: Option<DeviceState>,
    #[prost(float, tag = "1003")]
    pub pop_ping_drop_rate: f32,
    #[prost(message, optional, tag = "1004")]
    pub obstruction_stats: Option<DishObstructionStats>,
    #[prost(message, optional, tag = "1005")]
    pub alerts: Option<DishAlerts>,
    #[prost(float, tag = "1007")]
    pub downlink_throughput_bps: f32,
    #[prost(float, tag = "1008")]
    pub uplink_throughput_bps: f32,
    #[prost(float, tag = "1009")]
    pub pop_ping_latency_ms: f32,
    #[prost(bool, tag = "1010")]
    pub stow_requested: bool,
    #[prost(float, tag = "1011")]
    pub boresight_azimuth_deg: f32,
    #[prost(float, tag = "1012")]
    pub boresight_elevation_deg: f32,
    #[prost(message, optional, tag = "1014")]
    pub outage: Option<DishOutage>,
    #[prost(message, optional, tag = "1015")]
    pub gps_stats: Option<DishGpsStats>,
    #[prost(int32, tag = "1016")]
    pub eth_speed_mbps: i32,
    #[prost(int32, tag = "1017")]
    pub mobility_class: i32,
    #[prost(bool, tag = "1018")]
    pub is_snr_above_noise_floor: bool,
    #[prost(message, optional, tag = "1019")]
    pub ready_states: Option<DishReadyStates>,
    #[prost(int32, tag = "1020")]
    pub class_of_service: i32,
    #[prost(int32, tag = "1021")]
    pub software_update_state: i32,
    #[prost(bool, tag = "1022")]
    pub is_snr_persistently_low: bool,
    #[prost(int32, tag = "1024")]
    pub disablement_code: i32,
    #[prost(message, optional, tag = "1026")]
    pub software_update_stats: Option<SoftwareUpdateStats>,
    #[prost(message, optional, tag = "1027")]
    pub alignment_stats: Option<AlignmentStats>,
    #[prost(message, optional, tag = "1028")]
    pub initialization_duration_seconds: Option<InitializationDurationSeconds>,
    #[prost(bool, tag = "1030")]
    pub swupdate_reboot_ready: bool,
    #[prost(string, repeated, tag = "1040")]
    pub connected_routers: Vec<String>,
    #[prost(int32, tag = "1044")]
    pub dl_bandwidth_restricted_reason: i32,
    #[prost(int32, tag = "1045")]
    pub ul_bandwidth_restricted_reason: i32,
    #[prost(float, tag = "1057")]
    pub signal_quality: f32,
    #[prost(message, optional, tag = "1059")]
    pub power_source_stats: Option<PowerSourceStats>,
    #[prost(message, optional, tag = "2000")]
    pub config: Option<DishConfig>,
}

#[derive(Clone, PartialEq, Message)]
pub struct DishObstructionStats {
    #[prost(float, tag = "1")]
    pub fraction_obstructed: f32,
    #[prost(float, tag = "4")]
    pub valid_s: f32,
    #[prost(bool, tag = "5")]
    pub currently_obstructed: bool,
    #[prost(float, tag = "6")]
    pub avg_prolonged_obstruction_duration_s: f32,
    #[prost(float, tag = "7")]
    pub avg_prolonged_obstruction_interval_s: f32,
    #[prost(bool, tag = "8")]
    pub avg_prolonged_obstruction_valid: bool,
    #[prost(float, tag = "9")]
    pub time_obstructed: f32,
    #[prost(uint32, tag = "10")]
    pub patches_valid: u32,
    #[prost(bool, tag = "11")]
    pub map_valid: bool,
}

flags!(DishAlerts {
    motors_stuck = "1",
    thermal_shutdown = "2",
    thermal_throttle = "3",
    unexpected_location = "4",
    mast_not_near_vertical = "5",
    slow_ethernet_speeds = "6",
    install_pending = "8",
    is_heating = "9",
    power_supply_thermal_throttle = "10",
    is_power_save_idle = "11",
    dbf_telem_stale = "14",
    low_motor_current = "16",
    lower_signal_than_predicted = "17",
    slow_ethernet_speeds_100 = "18",
    obstruction_map_reset = "19",
    dish_water_detected = "20",
    router_water_detected = "21",
    upsu_router_port_slow = "22",
    no_ethernet_link = "23",
});

flags!(DishReadyStates {
    cady = "1",
    scp = "2",
    l1l2 = "3",
    xphy = "4",
    aap = "5",
    rf = "6",
});

#[derive(Clone, PartialEq, Message)]
pub struct DishOutage {
    #[prost(int32, tag = "1")]
    pub cause: i32,
    #[prost(int64, tag = "2")]
    pub start_timestamp_ns: i64,
    #[prost(uint64, tag = "3")]
    pub duration_ns: u64,
    #[prost(bool, tag = "4")]
    pub did_switch: bool,
}

#[derive(Clone, PartialEq, Message)]
pub struct DishGpsStats {
    #[prost(bool, tag = "1")]
    pub gps_valid: bool,
    #[prost(uint32, tag = "2")]
    pub gps_sats: u32,
}

#[derive(Clone, PartialEq, Message)]
pub struct SoftwareUpdateStats {
    #[prost(int32, tag = "1")]
    pub software_update_state: i32,
    #[prost(float, tag = "2")]
    pub software_update_progress: f32,
    #[prost(bool, tag = "3")]
    pub update_requires_reboot: bool,
    #[prost(int64, tag = "4")]
    pub reboot_scheduled_utc_time: i64,
}

#[derive(Clone, PartialEq, Message)]
pub struct AlignmentStats {
    #[prost(float, tag = "3")]
    pub tilt_angle_deg: f32,
    #[prost(float, tag = "4")]
    pub boresight_azimuth_deg: f32,
    #[prost(float, tag = "5")]
    pub boresight_elevation_deg: f32,
    #[prost(int32, tag = "6")]
    pub attitude_estimation_state: i32,
    #[prost(float, tag = "7")]
    pub attitude_uncertainty_deg: f32,
    #[prost(float, tag = "8")]
    pub desired_boresight_azimuth_deg: f32,
    #[prost(float, tag = "9")]
    pub desired_boresight_elevation_deg: f32,
}

#[derive(Clone, PartialEq, Message)]
pub struct InitializationDurationSeconds {
    #[prost(int32, tag = "1")]
    pub attitude_initialization: i32,
    #[prost(int32, tag = "2")]
    pub burst_detected: i32,
    #[prost(int32, tag = "3")]
    pub ekf_converged: i32,
    #[prost(int32, tag = "4")]
    pub first_cplane: i32,
    #[prost(int32, tag = "5")]
    pub first_pop_ping: i32,
    #[prost(int32, tag = "6")]
    pub gps_valid: i32,
    #[prost(int32, tag = "7")]
    pub initial_network_entry: i32,
    #[prost(int32, tag = "8")]
    pub network_schedule: i32,
    #[prost(int32, tag = "9")]
    pub rf_ready: i32,
    #[prost(int32, tag = "10")]
    pub stable_connection: i32,
}

impl InitializationDurationSeconds {
    pub fn pairs(&self) -> Vec<(&'static str, i32)> {
        vec![
            ("rf_ready", self.rf_ready),
            ("burst_detected", self.burst_detected),
            ("gps_valid", self.gps_valid),
            ("attitude_initialization", self.attitude_initialization),
            ("ekf_converged", self.ekf_converged),
            ("initial_network_entry", self.initial_network_entry),
            ("first_cplane", self.first_cplane),
            ("network_schedule", self.network_schedule),
            ("first_pop_ping", self.first_pop_ping),
            ("stable_connection", self.stable_connection),
        ]
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct PowerSourceStats {
    #[prost(message, optional, tag = "2")]
    pub battery_stats: Option<DishBatteryStats>,
    #[prost(int32, tag = "4")]
    pub power_source: i32,
}

#[derive(Clone, PartialEq, Message)]
pub struct DishBatteryStats {
    #[prost(uint32, tag = "1")]
    pub state_of_charge: u32,
    #[prost(bool, tag = "2")]
    pub is_charging: bool,
    #[prost(bool, tag = "4")]
    pub battery_attached: bool,
    #[prost(float, tag = "5")]
    pub power_w: f32,
    #[prost(uint32, tag = "6")]
    pub time_to_charge_minutes: u32,
    #[prost(uint32, tag = "7")]
    pub time_to_empty_minutes: u32,
    #[prost(float, tag = "8")]
    pub temperature_c: f32,
}

#[derive(Clone, PartialEq, Message)]
pub struct DishConfig {
    #[prost(int32, tag = "1")]
    pub snow_melt_mode: i32,
    #[prost(int32, tag = "3")]
    pub level_dish_mode: i32,
    #[prost(uint32, tag = "4")]
    pub power_save_start_minutes: u32,
    #[prost(uint32, tag = "5")]
    pub power_save_duration_minutes: u32,
    #[prost(bool, tag = "6")]
    pub power_save_mode: bool,
    #[prost(uint32, tag = "9")]
    pub swupdate_reboot_hour: u32,
}

// ---------------------------------------------------------------- dish history

#[derive(Clone, PartialEq, Message)]
pub struct DishGetHistoryResponse {
    #[prost(uint64, tag = "1")]
    pub current: u64,
    #[prost(float, repeated, tag = "1001")]
    pub pop_ping_drop_rate: Vec<f32>,
    #[prost(float, repeated, tag = "1002")]
    pub pop_ping_latency_ms: Vec<f32>,
    #[prost(float, repeated, tag = "1003")]
    pub downlink_throughput_bps: Vec<f32>,
    #[prost(float, repeated, tag = "1004")]
    pub uplink_throughput_bps: Vec<f32>,
    #[prost(float, repeated, tag = "1010")]
    pub power_in: Vec<f32>,
    #[prost(message, optional, tag = "1011")]
    pub event_log: Option<EventLog>,
    #[prost(float, repeated, tag = "1012")]
    pub power_consumption_w: Vec<f32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct EventLog {
    #[prost(message, repeated, tag = "1")]
    pub events: Vec<UxEvent>,
    #[prost(int64, tag = "2")]
    pub start_timestamp_ns: i64,
    #[prost(int64, tag = "3")]
    pub current_timestamp_ns: i64,
}

#[derive(Clone, PartialEq, Message)]
pub struct UxEvent {
    #[prost(int32, tag = "1")]
    pub severity: i32,
    #[prost(int32, tag = "2")]
    pub reason: i32,
    #[prost(int64, tag = "3")]
    pub start_timestamp_ns: i64,
    #[prost(uint64, tag = "4")]
    pub duration_ns: u64,
    #[prost(string, tag = "12")]
    pub device_id: String,
}

// ---------------------------------------------------------------- obstruction map

#[derive(Clone, PartialEq, Message)]
pub struct DishGetObstructionMapResponse {
    #[prost(uint32, tag = "1")]
    pub num_rows: u32,
    #[prost(uint32, tag = "2")]
    pub num_cols: u32,
    #[prost(float, repeated, tag = "3")]
    pub snr: Vec<f32>,
    #[prost(float, tag = "4")]
    pub min_elevation_deg: f32,
    #[prost(float, tag = "5")]
    pub max_theta_deg: f32,
    #[prost(int32, tag = "6")]
    pub map_reference_frame: i32,
}

// ---------------------------------------------------------------- router

#[derive(Clone, PartialEq, Message)]
pub struct WifiGetStatusResponse {
    #[prost(message, optional, tag = "3")]
    pub device_info: Option<DeviceInfo>,
    #[prost(message, optional, tag = "4")]
    pub device_state: Option<DeviceState>,
    #[prost(string, tag = "1003")]
    pub ipv4_wan_address: String,
    #[prost(float, tag = "1004")]
    pub ping_drop_rate: f32,
    #[prost(float, tag = "1005")]
    pub ping_latency_ms: f32,
    #[prost(float, tag = "1012")]
    pub dish_ping_drop_rate: f32,
    #[prost(float, tag = "1013")]
    pub dish_ping_latency_ms: f32,
    #[prost(float, tag = "1014")]
    pub pop_ping_drop_rate: f32,
    #[prost(float, tag = "1015")]
    pub pop_ping_latency_ms: f32,
    #[prost(string, repeated, tag = "1017")]
    pub ipv6_wan_addresses: Vec<String>,
    #[prost(message, optional, tag = "1022")]
    pub poe_stats: Option<PoeStats>,
    #[prost(float, tag = "1029")]
    pub pop_ipv6_ping_latency_ms: f32,
    #[prost(float, tag = "1030")]
    pub secs_since_last_public_ipv4_change: f32,
    #[prost(string, tag = "1036")]
    pub public_ipv4: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct PoeStats {
    #[prost(int32, tag = "1")]
    pub poe_state: i32,
    #[prost(float, tag = "2")]
    pub poe_power: f32,
    #[prost(float, tag = "7")]
    pub vsns_vin: f32,
}

#[derive(Clone, PartialEq, Message)]
pub struct WifiGetClientsResponse {
    #[prost(message, repeated, tag = "1")]
    pub clients: Vec<WifiClient>,
}

#[derive(Clone, PartialEq, Message)]
pub struct WifiClient {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(string, tag = "2")]
    pub mac_address: String,
    #[prost(string, tag = "3")]
    pub ip_address: String,
    #[prost(float, tag = "4")]
    pub signal_strength: f32,
    #[prost(message, optional, tag = "5")]
    pub rx_stats: Option<WifiRxStats>,
    #[prost(message, optional, tag = "6")]
    pub tx_stats: Option<WifiTxStats>,
    #[prost(uint32, tag = "7")]
    pub associated_time_s: u32,
    #[prost(int32, tag = "9")]
    pub iface: i32,
    #[prost(float, tag = "10")]
    pub snr: f32,
    #[prost(uint32, tag = "12")]
    pub channel_width: u32,
    #[prost(int32, tag = "14")]
    pub role: i32,
    #[prost(string, tag = "31")]
    pub given_name: String,
    #[prost(uint32, tag = "54")]
    pub upload_mb: u32,
    #[prost(uint32, tag = "55")]
    pub download_mb: u32,
}

#[derive(Clone, PartialEq, Message)]
pub struct GetRadioStatsResponse {
    #[prost(message, repeated, tag = "1")]
    pub radio_stats: Vec<RadioStats>,
}

#[derive(Clone, PartialEq, Message)]
pub struct RadioStats {
    /// `WifiConfig.Band`.
    #[prost(int32, tag = "1")]
    pub band: i32,
    #[prost(message, optional, tag = "4")]
    pub thermal_status: Option<ThermalStatus>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ThermalStatus {
    /// Radio temperature; router API 137 fills `temp2` and leaves `temp` at 0.
    #[prost(double, tag = "3")]
    pub temp2: f64,
    #[prost(uint32, tag = "4")]
    pub power_reduction: u32,
    #[prost(uint32, tag = "5")]
    pub duty_cycle: u32,
}

#[derive(Clone, PartialEq, Message)]
pub struct WifiRxStats {
    #[prost(uint32, tag = "8")]
    pub rate_mbps: u32,
    #[prost(float, tag = "18")]
    pub throughput_mbps_last_15s_avg: f32,
}

#[derive(Clone, PartialEq, Message)]
pub struct WifiTxStats {
    #[prost(uint32, tag = "8")]
    pub rate_mbps: u32,
    #[prost(float, tag = "13")]
    pub throughput_mbps_last_15s_avg: f32,
}
