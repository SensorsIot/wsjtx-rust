package WstxMcpEndpoint {
    private import ScalarValues::*;
    private import WstxMcpPart::MCPAdapter;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxCaseLevel::CaseLevel;

    doc /* The MCP endpoint: the protocol and its versions. */

    requirement <'CL-012-01'> 'The MCP endpoint' {
        subject mcp : MCPAdapter;
        in ref backend : WstxShack::Backend;
        doc /* When the web's listener carries an agent's request at MCPEndpoint::path
             (WstxListener::'CL-003-17'), mcp MUST answer it by the Model Context Protocol in
             the versions of ProtocolVersions, with one answer on its LinkExchange: it puts the
             request through the checks below and hands a tools/list or a tools/call to the tools.
             Mcp asks an agent for no authorization: the agent reaches the MCP endpoint with the
             station's address alone, as a browser reaches the station
             (WstxListener::'CL-003-07'), and an Authorization field is not read.
             It serves the protocol's Streamable HTTP at MCPEndpoint::path. A status in this
             requirement is the HTTP status of mcp's answer
             (WstxStationLink::LinkResponse::status). It answers a 405 and a notification's
             202 without a body and every other request with one JSON object: a JSON-RPC
             result, also one that carries a tool error (WstxMcpTools::'CL-012-02'), with
             status 200, and a refusal with the status its check gives. It opens no event
             stream, gives no session and sends the agent no request of its own. It reads
             neither the Accept header nor Mcp-Session-Id nor Last-Event-ID.
             Of the fields of its answer mcp sets these and no other: Content-Type
             application/json on every answer with a body; Allow POST on a 405.
             The checks of a request (the carried WstxStationLink::LinkRequest and mcp's
             reading of it, WstxMcpAgents::MCPRequestFields), in this order; the first that fails
             answers, and the order counts:
             1. A request whose LinkRequest::httpMethod is not POST is answered 405 with Allow
             POST.
             2. A request with no Origin field passes, and one with exactly one, equal
             character for character to the station's origin
             (WstxMcpAgents::CarriedRequest::stationOrigin, which is
             WstxWebControl::Listening::origin); any other is refused with
             EndpointRefusalReason::forbiddenOrigin.
             3. A request with a query (LinkRequest::query), also an empty one, is refused
             with invalidRequest.
             4. A request passes whose Content-Type, with letters in any case and white space
             around each part ignored, is application/json or application/json;charset=utf-8;
             any other, and one without Content-Type, is refused with unsupportedMediaType.
             5. A body (LinkRequest::body) above MCPEndpoint::bodyBytesMax bytes is refused
             with requestTooLarge.
             6. The body is one JSON-RPC 2.0 request or notification; otherwise it is refused
             as JSON-RPC 2.0 says, with the request's id where it has one of a string or an
             integer, else null. A request without id is a notification: one whose method
             begins with notifications/ is answered 202 and changes nothing, whatever its
             version and headers; any other is refused with JSON-RPC 2.0's error Invalid
             Request, with id null. Each refusal of this check has status 400.
             7. The version: when metaVersionGiven, the request is refused as invalid params
             when metaVersion is absent; as a version not offered, with the versions of
             ProtocolVersions, when metaVersion is not ProtocolVersions::modern; as headers
             that do not match when protocolVersionHeader differs from metaVersion,
             methodHeader from rpcMethod, or, for tools/call, nameHeader from rpcName (an
             absent value differs from a present one); otherwise it is of the modern version.
             When not metaVersionGiven and rpcMethod is initialize, it is the legacy
             handshake, answered whatever its headers with the version it asks for when that
             is a legacy version and with the first legacy version otherwise. When not
             metaVersionGiven and rpcMethod is another, it is refused as headers that do not
             match when protocolVersionHeader is absent or ProtocolVersions::modern, as a
             version not offered when it is no legacy version, and otherwise it is of that
             legacy version. Each of these refusals has status 400. Invalid params and a
             version not offered cannot both apply: a version that is no string is compared with
             none. Without metaVersionGiven, headers that do not match and a version not
             offered cannot both apply: MCP-Protocol-Version is absent, the modern one or
             another. With metaVersionGiven a version not offered and headers that do not
             match can both apply, and the version decides.
             8. A request of the modern version is answered for server/discover, ping,
             tools/list and tools/call, a request of a legacy version for ping, tools/list and
             tools/call; any other method is refused as a method not found, with status 404
             in the modern version and 200 in a legacy one.
             Every other two neighbouring checks can both apply, and the first decides.
             For the legacy handshake of check 7 and for each request that passes check 8, mcp
             gives the supervisor one AgentActive (WstxStationCommands::AgentActive) before it
             answers the request or hands it on; a request that a check refuses and a
             notification give none.
             A tools/list or tools/call that passes check 8 is handed to the tools
             (WstxMcpTools::'CL-012-02'), and the tool result for that request is its answer's
             result.
             server/discover lists ProtocolVersions in its order.
             The answers of server/discover and of initialize carry the capabilities: the
             tools, whose list does not change (listChanged false). Each names mcp
             MCPEndpoint::serverName with the product's version
             (WstxStationLink::StationGetAnswer::version), and names the station: its
             instructions carry the station's displayName and profileId as the latest
             MCPContext the supervisor gave carries them (WstxStationCommands::MCPContext), and
             say how to operate: read before a command, give with each command the profileId
             and bootId that a view read with the tools carries
             (WstxMcpTools::ToolResult::result) and with a QSO's command the qsoRevision of the
             latest QSOStatus read (WstxQsoControl::QSOCommand::qsoRevision), reading the
             status anew after a staleRevision, a new commandId for each intent, and the same
             commandId again only to learn the answer to a command already sent. */
        require WstxMcpTools::'CL-012-02' { in :>> mcp = mcp; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @FollowsSource {
            reference = "Model Context Protocol 2026-07-28, 2025-11-25 and 2025-06-18: base "
                + "protocol, versioning, Streamable HTTP transport, server/discover and "
                + "initialize, and its authorization, which it makes optional; JSON-RPC 2.0";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def ProtocolVersions {
        doc /* The versions mcp speaks, modern and then legacy. */
        @FollowsSource { reference = "Model Context Protocol 2026-07-28, 2025-11-25, 2025-06-18"; }
        attribute modern : String = "2026-07-28";
        attribute legacy : String[2] ordered = ("2025-11-25", "2025-06-18");
    }
    attribute def MCPEndpoint {
        doc /* The station's MCP endpoint: the route on the station's listener at which mcp
             answers the agents. */
        @FollowsSource {
            reference = "Model Context Protocol 2026-07-28, 2025-11-25 and 2025-06-18: "
                + "Streamable HTTP transport and its security warning on Origin; JSON-RPC 2.0";
        }
        attribute path : String = "/mcp" {
            doc /* The route of the MCP endpoint on the station's listener. */ }
        attribute serverName : String = "wstx-rust" {
            doc /* The name mcp gives itself to an agent. */ }
        attribute bodyBytesMax : Integer = 89511256 {
            doc /* The largest body taken: a tools/call whose command carries a file of
                 WstxStationLink::WebLimits::uploadBytesMax bytes as base64 text (89478488
                 bytes), with WebLimits::settingsBytes beside it. */
            @BuildStatus { build = ImplementationStatus::partial; } }
    }

    enum def EndpointRefusalReason {
        doc /* Why mcp refuses a request at the MCP endpoint before the protocol's checks.
             Each is a JSON-RPC error with id null, its message the literal's wire name, and
             its HTTP status and JSON-RPC code those EndpointRefusals gives under the
             literal's name. Their wire names follow WstxStationLink::WireNames. They are
             mcp's refusals of the protocol, no Refusal of the station: the fixed texts of
             WstxListener::'CL-003-12' are not theirs. */
        enum forbiddenOrigin;
        enum invalidRequest;
        enum unsupportedMediaType;
        enum requestTooLarge;
    }
    attribute def RefusalForm {
        doc /* The HTTP status and the JSON-RPC code of a refusal. */
        attribute status : Integer;
        attribute rpcCode : Integer;
    }
    attribute def EndpointRefusals {
        doc /* The form of each refusal of EndpointRefusalReason, under the literal's name. */
        attribute forbiddenOrigin : RefusalForm { :>> status = 403; :>> rpcCode = -32600; }
        attribute invalidRequest : RefusalForm { :>> status = 400; :>> rpcCode = -32600; }
        attribute unsupportedMediaType : RefusalForm { :>> status = 415; :>> rpcCode = -32600; }
        attribute requestTooLarge : RefusalForm { :>> status = 413; :>> rpcCode = -32600; }
    }

    verification <'TC-020-005'> 'The MCP endpoint, its versions and its refusals' {
        subject mcp : MCPAdapter;
        @CaseLevel { level = 3; }
        enum def RequestVersion {
            enum modern20260728;
            enum legacy {
                doc /* Needs no _meta and MCP-Protocol-Version 2025-11-25. */ }
        }
        enum def EndpointMethod {
            enum toolsCall; enum discover; enum ping; enum notification;
            enum initialize {
                doc /* Needs no _meta and a legacy version asked: answered with that
                     version. */ }
            enum initializeOther {
                doc /* Needs no _meta and a version asked that is no legacy one: answered
                     with the first legacy version. */ }
        }
        in version : RequestVersion default RequestVersion::modern20260728 {
            ref varies :> mcp.listener.carried.request.fields;
            ref variesToo :> mcp.listener.carried.request.body; }
        in method : EndpointMethod default EndpointMethod::toolsCall {
            ref varies :> mcp.listener.carried.request.body; }
        objective { verify 'CL-012-01'; }
    }
}
