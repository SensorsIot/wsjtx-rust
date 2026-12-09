package WstxMcpTools {
    private import ScalarValues::*;
    private import WstxMcpPart::MCPAdapter;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::LeftOpen;
    private import WstxCaseLevel::CaseLevel;

    doc /* The tools: the station's operations as an agent has them. */

    requirement <'CL-012-02'> 'The station\'s operations as tools' {
        subject mcp : MCPAdapter;
        in ref backend : WstxShack::Backend;
        doc /* When a tools/list or a tools/call passes the checks of the MCP endpoint
             (WstxMcpEndpoint::'CL-012-01'), mcp MUST answer the tools/list with every view,
             read and command of AgentOperations as its tools (ToolCatalog), and give the
             tools/call to the supervisor as the agent's command or read and answer it with
             the supervisor's answer, each of its features as it came, as ToolResult.
             The tools: ToolCatalog::readTool for the views of AgentOperations, a tool for each
             read, and one tool for each function that has commands of AgentOperations. A
             function's tool is named ToolCatalog::toolPrefix and the function's wire name
             (WstxStationLink::WireNames: wstx_qso), a read's tool readTool, an underscore and
             the read's wire name (wstx_read_history).
             tools/list gives every tool with its input and output schemas: readTool first,
             then the other tools.
             readTool and a read's tool are marked read-only (readOnlyHint); a function's tool
             destructive and idempotent (destructiveHint, idempotentHint).
             Each tool has a title and a description that names each view, read or command it
             takes, by its wire name, and what the tool does.
             Every input and output schema is a JSON Schema object with additionalProperties
             false.
             The input schema of readTool: ToolCatalog::viewArgument, a string, an
             enumeration of the wire names of the views of AgentOperations, required.
             A read's tool takes the read's query parameters as WstxStationLink::WireRule
             names them, each value in the form WstxStationLink::JSONValues gives its feature,
             an absent one left out; an unknown or missing key and a value not of its form,
             null too, are invalidRequest with that key as field, in the order of faults of
             JSONValues.
             The input schema of a function's tool: ToolCatalog::commandArgument, a string, an
             enumeration of the wire names of the function's commands of AgentOperations, and
             ToolCatalog::bodyArgument, an object, the command's body; both required. The
             body's own form is no schema of the tool: it is the command's item as the station
             link carries it, with v, profileId, bootId and commandId of the StationRequest.
             Each tool's input schema has exactly the properties above, view and command as
             enumerations; its output schema is ToolResult: v the constant 1, tool a string,
             status an integer and result any JSON value, all four required.
             The result of a tools/call carries ToolResult as its structuredContent, the same
             JSON as its one text content, and isError true when ToolResult::status is 400 or
             more, false otherwise.
             The bytes of a file in a body are base64 text, as WstxStationLink::JSONValues
             gives FileBytes.
             A tools/call of readTool with a view answers the view as the supervisor last gave
             it. A tools/call of a function's tool gives the command its commandArgument names,
             with bodyArgument as its body, to the supervisor on AgentOperations, and a
             tools/call of a read's tool
             the read's item with its own attributes only
             (WstxStationCommands::StationOperations::reads).
             The result of that tools/call is the one answer on AgentOperations that names that
             command or read (WstxStationAuthority::'CL-006-07'): an answer
             (WstxStationCommands::StationOperations::answers) that names it by its request
             reference, or a view that names it by request, which is its answer on the port it
             came on (WstxStationCommands::StationOperations): a snapshot of the profile, an
             AutoActivity, a RankingStatus, an OperatorAlertHistory or an
             OperatingStrategiesStatus.
             The supervisor gives each view at each change; a view of readTool is the last of
             its kind that the supervisor gave, also one that answered a command.
             The checks of a tools/call, in this order; the first that fails answers, and the
             order counts; nothing that fails one reaches the supervisor:
             1. A tools/call whose rpcName (WstxMcpAgents::MCPRequestFields::rpcName) is no
             tool's is refused as the protocol refuses an unknown tool.
             2. A tools/call whose arguments are neither absent nor an object is refused as the
             protocol refuses invalid params. The refusals of checks 1 and 2 are JSON-RPC
             errors with HTTP status 400 in the modern version and 200 in a legacy one.
             Checks 3 to 6 answer with a tool error: a JSON-RPC result with HTTP status 200
             (WstxMcpEndpoint::'CL-012-01') whose ToolResult::status the check gives.
             3. The tool's form: arguments that are missing, unknown or of the wrong type, a
             view no feature names, and a command the tool's function does not give on
             AgentOperations, saveConfig and saveShack (WstxStationCommands::AgentBarredCommand)
             too, are a tool error with ToolResult::status 400, invalidRequest and the field
             (WstxStationLink::ErrorBody). Of several, the field names an unknown argument
             first (the first in the order of the names' characters), then a missing required
             one (in the schema's order), then one of the wrong type or the wrong value (in the
             schema's order).
             4. The size of what the tools/call carries: an UpdateFromFile whose file is above
             WstxStationLink::WebLimits::uploadBytesMax bytes, and any other command's body or
             a read's arguments above its limit in WebLimits (settingsBytes for the commands
             and reads WebLimits names there, controlBytes for every other) are a tool error
             with ToolResult::status 413 and requestTooLarge. The bytes of a body or of a
             read's arguments are those of its JSON text as WstxStationLink::JSONValues writes
             a body.
             5. The form of a command's body: one object of exactly the JSON keys of the
             command's item, each value of its feature's form, as WstxStationLink::JSONValues
             gives them, in JSONValues' order of faults; an entry command's collection and key
             stand in it as its attributes (WstxStationLink::WireRule); the draft of an
             evaluate (WstxRankingControl::EvaluateRequest::draft) is checked against
             WstxStrategies::OperatingStrategyForm, checks 1 to 23 in their order, at the
             draft's place in that order, and a ContestSelection
             (WstxStrategies::SelectOperatingStrategy::contest) against its features' rules.
             A fault is a tool error with ToolResult::status 400, invalidRequest, or
             unsupportedVersion for a v that is an integer other than 1, and the field of the
             fault, its path in the body (JSONValues). An entry command whose collection is
             not one of WstxStationCommands::AgentCollection (udpTargets,
             AgentBarredCommand::udpTargets) is invalidRequest with the field collection.
             6. A view of readTool that has not come since station start is a tool error with
             ToolResult::status 404 and notFound.
             7. Then the supervisor.
             Checks 2 and 3 cannot both fail: arguments that are no object have no form to
             test, and absent arguments are taken as an empty object, which check 3 tests.
             Checks 5 and 6 cannot both apply: a tools/call of readTool carries no command's
             body.
             Checks 6 and 7 cannot both apply: a view is not given to the supervisor. Every
             other two neighbouring checks can both apply, and the first decides.
             The codes of the tool errors of checks 3 to 6 are those of
             WstxStationLink::WireRefusalReason.
             An answer or a view of the supervisor is given whole, whatever its size.
             A Refusal or a Failure of the station (WstxTerms), and an answer of the station
             whose attribute refusal is present, each is a tool error, never a JSON-RPC error,
             given back as it came, with its code and its message (WstxStationLink::ErrorBody,
             its ToolResult::status by WstxStationLink::StatusRule): after an SWR fault the
             refusal swrFault (WstxStationCommands::StationRefusalReason::swrFault) with its
             fixed message. */
        require WstxStationAuthority::'CL-006-07' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @FollowsSource {
            reference = "Model Context Protocol 2026-07-28, 2025-11-25 and 2025-06-18: tools "
                + "(tools/list, tools/call, inputSchema, outputSchema, structuredContent, "
                + "isError, annotations)";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def ToolCatalog {
        doc /* The names and arguments of the tools. */
        @LeftOpen {
            what = "the words of each tool's title and description, within the rule of "
                + "CL-012-02";
        }
        attribute readTool : String = "wstx_read";
        attribute toolPrefix : String = "wstx_";
        attribute viewArgument : String = "view";
        attribute commandArgument : String = "command";
        attribute bodyArgument : String = "body";
    }
    attribute def ToolResult {
        doc /* The structuredContent of a tool's result: exactly these four, all required. */
        attribute v : Integer = 1;
        attribute tool : String { doc /* The tool's name. */ }
        attribute status : Integer {
            doc /* The HTTP status the same request has on the station link
                 (WstxStationLink::StatusRule). */ }
        attribute result : WstxStationLink::JSONValue {
            doc /* Its JSON body in the form WstxStationLink::WireRule gives an answer or a
                 view, ErrorBody for a Refusal or a Failure, with the profileId and bootId of
                 the latest MCPContext (WstxStationCommands::MCPContext) where WireRule has
                 those of WebContext. The link's transfers (WstxStationLink::Transfers) do not
                 apply: an export or a read of history is its answer's item, whole. */ }
    }

    verification <'TC-020-001'> 'The station\'s operations through the tools' {
        subject mcp : MCPAdapter;
        @CaseLevel { level = 1; }
        enum def ToolUse {
            enum viewQSO; enum commandStartCQ; enum commandUpdateFromFile; enum readDecodedMessages;
            enum list;
            enum commandSwitchAutoOn {
                doc /* Answered by the AutoActivity that names it, which the supervisor gives
                     as the view auto. */ }
        }
        in 'use' : ToolUse default ToolUse::viewQSO {
            ref varies :> mcp.agent.request; ref variesToo :> mcp.supervisor.commands;
            ref variesAlso :> mcp.supervisor.reads; ref variesAsWell :> mcp.supervisor.views; }
        objective { verify 'CL-012-02'; }
    }
}
