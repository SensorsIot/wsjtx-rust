//! WstxShack: the shack, its stations, the operator link and the agent link.
//!
//! `Shack` and `OwnStation` are the two parts with a life of their own; each is driven through its
//! calls, and the parts it holds stand behind its CodeSeams. `threads` says which thread drives
//! what, and `run` puts the program together.

#![deny(unsafe_code)]
// The bodies are not written yet; this line goes with the last todo!().
#![allow(unused_variables)]

mod agent_link;
mod limits;
mod log_import;
// Windows tells the end of its session, and shuts a file to other processes, by its own calls.
#[allow(unsafe_code)]
mod operating_system;
mod operator_link;
mod program;
mod shack;
mod socket;
mod station;
mod threads;

pub use agent_link::{AgentAnswer, AgentLink, AgentRequest, MCPEndpoint};
pub use limits::{
    answer_headers, client_build, link_limits, link_traffic_log, protocol_versions,
    shack_end_limits, socket_protocol, thin_link_budget, tool_catalog, tool_result, upload_limits,
};
pub use log_import::{
    LogImportAnswer, LogImportAnswered, LogImportPart, LogImportRefusal, LogImportRequest,
    LogImportTaken, LogUpload,
};
pub use operating_system::{
    OperatingSystemAppWindow, OperatingSystemOtherShack, OperatingSystemPassedTime,
    OperatingSystemPcSession, ProgramDirectoryLog,
};
pub use operator_link::{
    Answered, AppWindowSeam, ListenRefusal, ListenRefusalCode, Listening, OperatorLink,
    OperatorLinkSeams, ShackTimeSeam, TrafficLine, TrafficLogSeam, UiAct, UiChange, UisSeam,
};
pub use program::{mcp_endpoint, run};
pub use shack::{
    OtherShackSeam, PassedTimeMs, PassedTimeSeam, PcSessionSeam, RadioControllerSeam,
    ReadErrorSeam, SettingsSeam, Shack, ShackLife, ShackLogSeam, ShackSeams, ShackStartRefusal,
    ShackUISeam, ShackValue, StationsSeam,
};
pub use socket::{ClientMessage, ServerMessage, SpectrumDetail};
pub use station::{
    OwnStation, ReceiveSeam, Selection, StationLife, StationQsoSeam, StationReadersSeam,
    StationSeams, StationSettingsSeam, StationTimeSeam, StationValue, TransmitSeam,
};
pub use threads::{
    LogEvent, Published, RadioEvent, ShackEvent, StationEvent, TransmitEvent, TransmitValues,
};
