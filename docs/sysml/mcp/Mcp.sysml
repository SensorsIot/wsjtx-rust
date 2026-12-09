package WstxMcpPart {
    private import WstxTerms::Adapter;
    private import WstxStationCommands::AgentOperations;
    private import WstxMcpAgents::MCPPort;
    private import WstxMcpAgents::MCPCarriagePort;
    private import WstxModelBindings::ImplementedIn;

    doc /* The part mcp and its ports. */

    part def MCPAdapter :> Adapter {
        doc /* It lets an agent read the station and give it the operator's commands, through
             the Model Context Protocol. It passes each read and command to the supervisor and
             gives the answer back, each of its features as it came
             (WstxMcpTools::ToolResult); it decides nothing of the station's status.
             It has no state machine: each request of an agent is answered by itself; it keeps
             the last view of each kind the supervisor gave.
             Mcp has no readiness of its own: it answers every request the web's listener
             carries (WstxListener::'CL-003-17'); a StationReady changes nothing in mcp. */
        @ImplementedIn {
            module = "server/src/mcp/endpoint.rs";
        }
        port agent : MCPPort { doc /* The agents: each request of an agent, and its answer. */ }
        port listener : ~MCPCarriagePort {
            doc /* The web's listener: each HTTP request at
                 WstxMcpEndpoint::MCPEndpoint::path, with the station's origin, in, as
                 WstxListener::'CL-003-17' carries it; its answer out. */ }
        port supervisor : AgentOperations {
            doc /* The supervisor: each AgentActive and the agents' commands and reads in; the
                 answers, the views and mcp's context (WstxStationCommands::MCPContext)
                 back. */ }
    }
}
