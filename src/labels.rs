//! Names for the enum values of the device API. Values come from the
//! reflection descriptors; an unlisted value is reported as `CODE_<n>` so a
//! firmware update never turns into a silently wrong label.

fn code(n: i32) -> String {
    format!("CODE_{n}")
}

macro_rules! enum_names {
    ($fn:ident { $($n:literal => $s:literal),* $(,)? }) => {
        pub fn $fn(v: i32) -> String {
            match v { $($n => $s.to_owned(),)* other => code(other) }
        }
    };
}

enum_names!(outage_cause {
    0 => "UNKNOWN", 1 => "BOOTING", 2 => "STOWED", 3 => "THERMAL_SHUTDOWN", 4 => "NO_SCHEDULE",
    5 => "NO_SATS", 6 => "OBSTRUCTED", 7 => "NO_DOWNLINK", 8 => "NO_PINGS",
    9 => "ACTUATOR_ACTIVITY", 10 => "CABLE_TEST", 11 => "SLEEPING", 13 => "SKY_SEARCH",
    14 => "INHIBIT_RF",
});

enum_names!(event_severity {
    0 => "UNKNOWN", 1 => "WARNING", 2 => "CAUTION", 3 => "ADVISORY",
});

enum_names!(event_reason {
    0 => "UNKNOWN", 1 => "OUTAGE_UNKNOWN", 2 => "OUTAGE_BOOTING", 3 => "OUTAGE_STOWED",
    4 => "OUTAGE_THERMAL_SHUTDOWN", 5 => "OUTAGE_NO_SCHEDULE", 6 => "OUTAGE_NO_SATS",
    7 => "OUTAGE_OBSTRUCTED", 8 => "OUTAGE_NO_DOWNLINK", 9 => "OUTAGE_NO_PINGS",
    10 => "OUTAGE_SLEEPING", 11 => "OUTAGE_MOVING_WHILE_NOT_ALLOWED",
    12 => "HIGH_DOWNLINK_PACKET_LOSS", 13 => "ROUTER_FACTORY_RESET", 14 => "ROUTER_REBOOT",
    15 => "ROUTER_POWER_CYCLE", 16 => "ROUTER_CONFIG_UPDATE", 17 => "ROUTER_SOFTWARE_UPDATE",
    18 => "ROUTER_THERMAL_THROTTLED", 19 => "OUTAGE_SKY_SEARCH",
    20 => "ROUTER_REBOOT_CONFIG_UPDATE", 21 => "ROUTER_PUBLIC_IPV4_CHANGE",
    22 => "UT_ALERT_RAIN_SNR_PERSISTENTLY_LOW", 23 => "UT_ALERT_ETH_NO_LINK",
    24 => "UT_ALERT_ETH_SLOW_LINK", 25 => "UT_ALERT_ETH_SLOW_LINK_100",
    26 => "ROUTER_POP_IPV4_PING_DROP", 27 => "ROUTER_POP_IPV6_PING_DROP",
    28 => "ROUTER_LAN_ETH_HIGH_PACKET_LOSS", 29 => "ROUTER_WAN_ETH_HIGH_PACKET_LOSS",
    30 => "ROUTER_DHCP_SERVER_FAIL_TO_START", 31 => "ROUTER_DHCP_SERVER_EXHAUSTED",
    32 => "ROUTER_DNS_IPV4_SERVER_FAIL_TO_START", 33 => "ROUTER_DNS_IPV6_SERVER_FAIL_TO_START",
    34 => "ROUTER_SET_CUSTOM_DNS_DISALLOWED", 35 => "ROUTER_SET_CUSTOM_DNS_ALLOWED",
    36 => "ROUTER_MAX_WIRELESS_CLIENTS", 37 => "ROUTER_MAX_5GHIGH_WIRELESS_CLIENTS",
    38 => "ROUTER_MESH_TOPOLOGY_CHANGING_OFTEN", 39 => "ROUTER_CONNTRACK_FULL",
    40 => "ROUTER_DISH_PING_DROP", 41 => "ROUTER_UT_CONNECTED_TO_LAN",
    42 => "CLIENT_RECONNECTING_OFTEN", 43 => "CLIENT_SWITCHING_BAND",
    44 => "CLIENT_SWITCHING_UPSTREAM_MAC", 45 => "ROUTER_MESH_CONNECTION_CHANGING",
    46 => "MESH_BACKHAUL_LOW_PHY", 47 => "ROUTER_HIGH_OVERLAPPING_BSS",
    48 => "CLIENT_EXCESSIVE_NETWORK_CONNECTIONS", 49 => "ROUTER_LAN_ETH_LOW_SPEED",
    50 => "OUTAGE_INHIBIT_RF", 51 => "ROUTER_MESH_BACKHAUL_FLAPPING",
    52 => "UT_ALERT_USER_REPORTED_ISSUE", 53 => "ROUTER_WAN_ETH_DOWN_FDIR",
    54 => "UT_ALERT_BATTERY_NEAR_TEMP_SHUTDOWN", 55 => "UT_ALERT_BATTERY_TEMP_CHARGING_DISABLED",
    56 => "UT_ALERT_BATTERY_TEMP_CHARGING_CAPPED", 57 => "UT_ALERT_USBC_ATTACHED_MOISTURE_FAULT",
    58 => "UT_ALERT_USBC_UNATTACHED_MOISTURE_FAULT",
});

enum_names!(disablement_code {
    0 => "UNKNOWN_STATE", 1 => "OKAY", 2 => "NO_ACTIVE_ACCOUNT", 3 => "TOO_FAR_FROM_SERVICE_ADDRESS",
    4 => "IN_OCEAN", 6 => "BLOCKED_COUNTRY", 7 => "DATA_OVERAGE_SANDBOX_POLICY",
    8 => "CELL_IS_DISABLED", 10 => "ROAM_RESTRICTED", 11 => "UNKNOWN_LOCATION",
    12 => "ACCOUNT_DISABLED", 13 => "UNSUPPORTED_VERSION", 14 => "MOVING_TOO_FAST_FOR_POLICY",
    15 => "UNDER_AVIATION_FLYOVER_LIMITS", 16 => "BLOCKED_AREA", 17 => "OUTSIDE_HOME_REGION",
});

enum_names!(software_update_state {
    0 => "UNKNOWN", 1 => "IDLE", 2 => "FETCHING", 3 => "PRE_CHECK", 4 => "WRITING",
    5 => "POST_CHECK", 6 => "REBOOT_REQUIRED", 7 => "DISABLED", 8 => "FAULTED",
});

enum_names!(attitude_state {
    0 => "FILTER_RESET", 1 => "FILTER_UNCONVERGED", 2 => "FILTER_CONVERGED",
    3 => "FILTER_FAULTED", 4 => "FILTER_INVALID",
});

enum_names!(class_of_service {
    0 => "UNKNOWN", 1 => "CONSUMER", 2 => "BUSINESS", 3 => "BUSINESS_PLUS",
    4 => "COMMERCIAL_AVIATION",
});

enum_names!(mobility_class { 0 => "STATIONARY", 1 => "NOMADIC", 2 => "MOBILE" });

enum_names!(rate_limit_reason {
    0 => "UNKNOWN", 1 => "NO_LIMIT", 2 => "POLICY_LIMIT", 3 => "USER_CUSTOM_LIMIT",
    5 => "OVERAGE_LIMIT", 6 => "LOW_SPEED_POLICY_LIMIT",
});

enum_names!(map_frame { 0 => "UNKNOWN", 1 => "EARTH", 2 => "UT" });

enum_names!(snow_melt_mode { 0 => "AUTO", 1 => "ALWAYS_ON", 2 => "ALWAYS_OFF" });

enum_names!(level_dish_mode { 0 => "TILT_LIKE_NORMAL", 1 => "FORCE_LEVEL" });

enum_names!(power_source { 0 => "UNKNOWN", 1 => "USBC", 2 => "BATTERY", 3 => "USBC_AND_BATTERY" });

enum_names!(poe_state {
    0 => "DISABLED", 1 => "NEGOTIATING", 2 => "ON_RAMPUP", 3 => "ON",
    4 => "WATER_DETECT_RAMPUP", 5 => "WATER_DETECT",
});

enum_names!(wifi_iface { 0 => "UNKNOWN", 1 => "ETH", 2 => "2.4 GHz", 3 => "5 GHz", 4 => "5 GHz high" });
enum_names!(radio_band { 0 => "UNKNOWN", 2 => "2.4 GHz", 5 => "5 GHz", 6 => "5 GHz high" });

/// Router client roles. `CONTROLLER` is the router itself.
pub const ROLE_CONTROLLER: i32 = 3;
enum_names!(wifi_role { 0 => "UNKNOWN", 1 => "CLIENT", 2 => "REPEATER", 3 => "CONTROLLER" });
