//! The values of WsjtRustShack, each named after its feature.

pub mod shack_end_limits {
    pub const CLOSE_WAIT_MS: i64 = 2000;
}

pub mod link_limits {
    pub const CONTROL_BYTES: usize = 1024;
    pub const SETTINGS_BYTES: usize = 32_768;
    pub const UPLOAD_CHUNK_BYTES: usize = 16_384;
    pub const UPLOAD_BYTES_MAX: u64 = 67_108_864;
    pub const MAX_COUNT: u64 = (1 << 53) - 1;
}

pub mod upload_limits {
    pub const IDLE_SECONDS: i64 = 60;
}

pub mod socket_protocol {
    /// The path of the GET that opens a socket.
    pub const PATH: &str = "/ws";
    /// The subprotocol.
    pub const SUBPROTOCOL: &str = "wsjt-rust.v1";
    pub const SOCKETS_MAX: usize = 16;
    pub const OUTPUT_MS: i64 = 2000;
    pub const HEARTBEAT_MS: i64 = 5000;
    pub const SILENT_MS: i64 = 15_000;
    pub const EVENT_DELAY_MS: i64 = 1000;
    pub const COUNTDOWN_THIN_MS: i64 = 5000;
    pub const TICK_DETAIL_MS: i64 = 1000;
    pub const TICK_THIN_MS: i64 = 5000;
    pub const THIN_ROW_MS: i64 = 2000;
    pub const DETAIL_RECENT_ROWS: usize = 25;
}

pub mod thin_link_budget {
    pub const BITS_PER_SECOND: i64 = 32_000;
    pub const ROUND_TRIP_MS: i64 = 300;
    pub const MEASUREMENT_SECONDS: i64 = 60;
    pub const THIN_BYTES_PER_SECOND: i64 = 3000;
    pub const IDLE_BYTES_PER_SECOND: i64 = 1000;
    pub const STATUS_SHOWN_MS: i64 = 2000;
}

pub mod app_window_limits {
    pub const RETURN_MS: i64 = 12_000;
    pub const OPENS_MS: i64 = 10_000;
    pub const CLOSES_MS: i64 = 2000;
}

pub mod link_traffic_log {
    pub const FILE_NAME: &str = "link-traffic.log";
    pub const ROTATE_BYTES: u64 = 4_194_304;
}

pub mod client_build {
    pub const HEX_DIGITS: usize = 16;
}

pub mod answer_headers {
    pub const CACHE_CONTROL: &str = "no-store";
    pub const CONTENT_TYPE_OPTIONS: &str = "nosniff";
    pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; connect-src 'self'; script-src 'self'; style-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";
}

pub mod mcp_endpoint {
    pub const PATH: &str = "/mcp";
    pub const BODY_BYTES_MAX: usize = 65_536;
    pub const SERVER_NAME: &str = "wsjt-rust";
    pub const TTL_MS: i64 = 0;
    pub const CACHE_SCOPE: &str = "private";
}

pub mod protocol_versions {
    pub const MODERN: &str = "2026-07-28";
    /// The feature of the same name, in its order.
    pub const HANDSHAKE: [&str; 2] = ["2025-11-25", "2025-06-18"];
}

pub mod tool_catalog {
    pub const READ_TOOL: &str = "wsjt_rust_read";
    pub const SHACK_TOOL: &str = "wsjt_rust_shack";
    pub const STATION_TOOL: &str = "wsjt_rust_station";
    pub const VIEW_ARGUMENT: &str = "view";
    pub const STATION_ARGUMENT: &str = "station";
    pub const REQUEST_ARGUMENT: &str = "request";
    pub const BODY_ARGUMENT: &str = "body";
}

pub mod tool_result {
    pub const V: i64 = 1;
}
