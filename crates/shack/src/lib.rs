//! WsjtRustShack: the shack, its stations, the operator link and the agent link.
//!
//! `Shack` and `OwnStation` are the two parts with a life of their own; each is driven through its
//! calls, and the parts it holds stand behind its CodeSeams. `threads` says which thread drives
//! what, and `ShackProgram` puts the program together.

#![deny(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod agent_link;
mod convert;
mod data_directory;
mod limits;
mod log_import;
#[allow(
    unsafe_code,
    reason = "Windows tells the end of its session, shuts a file to other processes and reaches the windows of Edge by its own calls"
)]
mod operating_system;
mod operator_link;
mod program;
mod shack;
mod socket;
mod station;
mod threads;

pub use agent_link::{AgentAnswer, AgentLink, AgentRequest};
pub use data_directory::{FileMoveSeam, OperatingSystemFileMove};
pub use limits::{
    answer_headers, app_window_limits, client_build, link_limits, link_traffic_log, mcp_endpoint,
    protocol_versions, shack_end_limits, socket_protocol, tool_catalog, tool_result, upload_limits,
};
pub use log_import::{
    LogImportAnswer, LogImportAnswered, LogImportPart, LogImportRefusal, LogImportRequest,
    LogImportTaken, LogUpload,
};
pub use operating_system::{
    OperatingSystemAppWindow, OperatingSystemOtherShack, OperatingSystemPassedTime,
    OperatingSystemPcSession, OperatingSystemStartProgram, RadioLinkLogFolder, TrafficLogFolder,
};
pub use operator_link::{
    source_commit, Answered, AppWindowId, AppWindowSeam, AppWindowsThere, ListenRefusal,
    ListenRefusalCode, Listening, MainWindow, OperatorLink, OperatorLinkSeams, PageOpening,
    ShackTimeSeam, StartProgramSeam, TrafficLine, TrafficLogSeam, UiAct, UiChange, UisSeam,
    WindowPlace,
};
pub use program::{
    data_directory, program_directory, run, AnsweringFiller, Filler, ProgramSeams, ShackProgram,
};
pub use shack::{
    OtherShackSeam, PassedTimeMs, PassedTimeSeam, PcSeams, PcSessionSeam, RadioControllerSeam,
    SettingsSeam, Shack, ShackLife, ShackLogSeam, ShackSeams, ShackStartRefusal, ShackValue,
    ShackWindows, StartErrorSeam, StationsSeam,
};
pub use socket::{ClientMessage, ClientRequest, ServerMessage, SettingsSection, SpectrumDetail};
pub use station::{
    OwnStation, ReceiveSeam, StationLife, StationQsoSeam, StationReadersSeam, StationSeams,
    StationSettingsSeam, StationValue, TransmitSeam,
};
pub use threads::{
    LogEvent, OperatingSystemThreadPace, Published, RadioEvent, Rest, ShackEvent, ShackThread,
    StationEvent, ThreadPaceSeam, TransmitEvent, TransmitValues,
};
