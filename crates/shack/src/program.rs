//! The program: the shack's parts on their threads, the links, and the PC behind the CodeSeams.

use std::process::ExitCode;

use crate::agent_link::MCPEndpoint;

/// The values of WstxShack::MCPEndpoint the agent link listens with.
pub fn mcp_endpoint() -> MCPEndpoint {
    todo!()
}

/// Runs the shack until it has ended; a refused start ends it with a failure. It reads
/// WSTX_TLS_CERT and WSTX_TLS_KEY, writes the lines of 'CL-003-07' to the standard output and the
/// code of a refused listener to the standard error.
pub fn run() -> ExitCode {
    todo!()
}
