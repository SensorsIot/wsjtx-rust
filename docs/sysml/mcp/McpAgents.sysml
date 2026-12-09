package WstxMcpAgents {
    private import WstxTerms::Request;
    private import ScalarValues::*;
    private import WstxModelNotes::FollowsSource;

    doc /* The interface between an agent and the MCP endpoint of one station. */

    attribute def MCPRequestFields {
        doc /* Mcp's reading of a carried LinkRequest (WstxStationLink::LinkRequest): each
             header feature from the fields of its name, the name matched in any case
             (RFC 9110 section 5.1); each body feature from the body when it is one JSON
             object, absent otherwise, and metaVersionGiven then false. */
        @FollowsSource {
            reference = "Model Context Protocol 2026-07-28, 2025-11-25 and 2025-06-18: "
                + "Streamable HTTP transport; JSON-RPC 2.0";
        }
        attribute origins : String[0..*] ordered {
            doc /* The values of the Origin fields, in their order. */ }
        attribute contentType : String[0..1] {
            doc /* The value of the first Content-Type field; absent when there is none or
                 its value is not printable ASCII. */ }
        attribute protocolVersionHeader : String[0..1] {
            doc /* The MCP-Protocol-Version header: its first field, absent when there is
                 none or when it is not printable ASCII. */ }
        attribute methodHeader : String[0..1] {
            doc /* The Mcp-Method header: its first field, absent when there is none or when
                 it is not printable ASCII. */ }
        attribute nameHeader : String[0..1] {
            doc /* The Mcp-Name header: its first field, decoded when it has the protocol's
                 base64 form (=?base64? ... ?=); absent when there is none, when it is not
                 printable ASCII or when it cannot be decoded. */ }
        attribute rpcMethod : String[0..1] {
            doc /* In the body: method, when it is a string. */ }
        attribute metaVersionGiven : Boolean {
            doc /* In the body: whether params._meta is an object with the key
                 io.modelcontextprotocol/protocolVersion. */ }
        attribute metaVersion : String[0..1] {
            doc /* In the body: the value of that key, when it is a string. */ }
        attribute rpcName : String[0..1] {
            doc /* In the body: params.name, when it is a string. */ }
    }
    port def MCPPort {
        doc /* Written from the station's side; an agent uses the conjugate. Each request is
             one LinkExchange and is answered on it, so an answer belongs to the request of
             its LinkExchange. Requests of one or several agents may be open at once; each is
             answered by itself. */
        in item request : WstxStationLink::LinkRequest;
        out item response : WstxStationLink::LinkResponse;
    }
    interface def MCP {
        doc /* An agent and the MCP endpoint of one station: a logical interface. Its wire is
             the agent's HTTP to the web (WstxContext::ShackEnvironment::agentHttp), which carries
             each request at WstxMcpEndpoint::MCPEndpoint::path to mcp over MCPCarriage. */
        end mcp : MCPPort;
        end agent : ~MCPPort;
    }
    item def CarriedRequest :> Request {
        doc /* One request at WstxMcpEndpoint::MCPEndpoint::path, from a browser or a
             program, as the web's listener carries it. */
        ref item request : WstxStationLink::LinkRequest;
        attribute stationOrigin : String {
            doc /* The station's origin as the web holds it
                 (WstxWebControl::Listening::origin). */ }
    }
    port def MCPCarriagePort {
        doc /* Written from the web's side; mcp uses the conjugate. Each CarriedRequest is
             answered on its LinkExchange by one LinkResponse that names its request. */
        out item carried : CarriedRequest;
        in item response : WstxStationLink::LinkResponse;
    }
    interface def MCPCarriage {
        doc /* The web's listener and mcp: every request at WstxMcpEndpoint::MCPEndpoint::path
             carried in, its answer out. */
        end web : MCPCarriagePort;
        end mcp : ~MCPCarriagePort;
    }
}
