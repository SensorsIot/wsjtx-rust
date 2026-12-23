//! The values of WsjtRustShack, each named after its feature.

/// WsjtRustShack::ShackEndLimits.
pub mod shack_end_limits {
    /// closeWaitMs.
    pub const CLOSE_WAIT_MS: i64 = 2000;
}

/// WsjtRustShack::LinkLimits.
pub mod link_limits {
    /// controlBytes.
    pub const CONTROL_BYTES: usize = 1024;
    /// settingsBytes.
    pub const SETTINGS_BYTES: usize = 32_768;
    /// uploadChunkBytes.
    pub const UPLOAD_CHUNK_BYTES: usize = 16_384;
    /// uploadBytesMax.
    pub const UPLOAD_BYTES_MAX: u64 = 67_108_864;
    /// maxCount.
    pub const MAX_COUNT: u64 = (1 << 53) - 1;
}

/// WsjtRustShack::UploadLimits.
pub mod upload_limits {
    /// idleSeconds.
    pub const IDLE_SECONDS: i64 = 60;
}

/// WsjtRustShack::SocketProtocol.
pub mod socket_protocol {
    /// The path of the GET that opens a socket.
    pub const PATH: &str = "/ws";
    /// The subprotocol.
    pub const SUBPROTOCOL: &str = "wsjt-rust.v1";
    /// socketsMax.
    pub const SOCKETS_MAX: usize = 16;
    /// outputMs.
    pub const OUTPUT_MS: i64 = 2000;
    /// heartbeatMs.
    pub const HEARTBEAT_MS: i64 = 5000;
    /// silentMs.
    pub const SILENT_MS: i64 = 15_000;
    /// eventDelayMs.
    pub const EVENT_DELAY_MS: i64 = 1000;
    /// countdownThinMs.
    pub const COUNTDOWN_THIN_MS: i64 = 5000;
    /// tickDetailMs.
    pub const TICK_DETAIL_MS: i64 = 1000;
    /// tickThinMs.
    pub const TICK_THIN_MS: i64 = 5000;
    /// thinRowMs.
    pub const THIN_ROW_MS: i64 = 2000;
    /// detailRecentRows.
    pub const DETAIL_RECENT_ROWS: usize = 25;
}

/// WsjtRustShack::ThinLinkBudget.
pub mod thin_link_budget {
    /// bitsPerSecond.
    pub const BITS_PER_SECOND: i64 = 32_000;
    /// roundTripMs.
    pub const ROUND_TRIP_MS: i64 = 300;
    /// measurementSeconds.
    pub const MEASUREMENT_SECONDS: i64 = 60;
    /// thinBytesPerSecond.
    pub const THIN_BYTES_PER_SECOND: i64 = 3000;
    /// idleBytesPerSecond.
    pub const IDLE_BYTES_PER_SECOND: i64 = 1000;
    /// statusShownMs.
    pub const STATUS_SHOWN_MS: i64 = 2000;
}

/// WsjtRustShack::LinkTrafficLog.
pub mod link_traffic_log {
    /// fileName.
    pub const FILE_NAME: &str = "link-traffic.log";
    /// rotateBytes.
    pub const ROTATE_BYTES: u64 = 4_194_304;
}

/// WsjtRustShack::ClientBuild.
pub mod client_build {
    /// hexDigits.
    pub const HEX_DIGITS: usize = 16;
}

/// WsjtRustShack::AnswerHeaders.
pub mod answer_headers {
    /// cacheControl.
    pub const CACHE_CONTROL: &str = "no-store";
    /// contentTypeOptions.
    pub const CONTENT_TYPE_OPTIONS: &str = "nosniff";
    /// contentSecurityPolicy.
    pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; connect-src 'self'; script-src 'self'; style-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";
}

/// WsjtRustShack::MCPEndpoint.
pub mod mcp_endpoint {
    /// path.
    pub const PATH: &str = "/mcp";
    /// bodyBytesMax.
    pub const BODY_BYTES_MAX: usize = 65_536;
    /// serverName.
    pub const SERVER_NAME: &str = "wsjt-rust";
    /// ttlMs.
    pub const TTL_MS: i64 = 0;
    /// cacheScope.
    pub const CACHE_SCOPE: &str = "private";
}

/// WsjtRustShack::ProtocolVersions.
pub mod protocol_versions {
    /// modern.
    pub const MODERN: &str = "2026-07-28";
    /// The feature of the same name, in its order.
    pub const HANDSHAKE: [&str; 2] = ["2025-11-25", "2025-06-18"];
}

/// WsjtRustShack::ToolCatalog.
pub mod tool_catalog {
    /// readTool.
    pub const READ_TOOL: &str = "wsjt_rust_read";
    /// shackTool.
    pub const SHACK_TOOL: &str = "wsjt_rust_shack";
    /// stationTool.
    pub const STATION_TOOL: &str = "wsjt_rust_station";
    /// viewArgument.
    pub const VIEW_ARGUMENT: &str = "view";
    /// stationArgument.
    pub const STATION_ARGUMENT: &str = "station";
    /// requestArgument.
    pub const REQUEST_ARGUMENT: &str = "request";
    /// bodyArgument.
    pub const BODY_ARGUMENT: &str = "body";
}

/// WsjtRustShack::ToolResult.
pub mod tool_result {
    /// v.
    pub const V: i64 = 1;
}
