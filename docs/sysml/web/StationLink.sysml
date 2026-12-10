package WstxStationLink {
    private import WstxTerms::Limits;
    private import WstxTerms::Status;
    private import WstxTerms::Directive;
    private import WstxTerms::Refusal;
    private import WstxTerms::Failure;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import WstxTerms::Command;
    private import WstxTerms::Request;
    private import ScalarValues::*;
    private import WstxStationCommands::StationOperations;
    private import WstxDisplayData::SpectrumRow;
    private import WstxDisplayData::DetailedSpectrumRow;
    private import WstxLogControl::UpdateResult;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::LeftOpen;
    private import WstxModelNotes::DesignGoal;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;

    doc /* How the features of the station boundary (WstxStationCommands::StationOperations)
         travel between a station's browser clients and its web function, by HTTP and on
         the one WebSocket of each browser, with the display rows and what the connection
         holds of its own. */

    port def BrowserOperations :> StationOperations {
        doc /* Written from the browser's side; web uses the conjugate. Every feature travels
             as one LinkExchange of LinkRequest and LinkResponse as WireRule says; the rows and
             the tick travel on the socket (SocketProtocol). */
        in item spectrum : SpectrumRow;
        in item detailedSpectrum : DetailedSpectrumRow {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item tick : StationTick;
        in item :>> stationReady[0] {
            doc /* The station's readiness does not travel to the browsers: it gates the
                 listener (WstxListener::Listener). */ }
        out item http : LinkRequest;
        in item httpAnswer : LinkResponse;
        out item uploadReservation : UploadReservation;
        out item uploadChunk : UploadChunk;
        in item uploadAnswer : UploadAnswer;
        in item uploadFailed : UploadFailed;
        in item socketOpened : SocketOpened;
        in item socketClosed : SocketClosed;
        out item stationGet : StationGet;
        in item stationStatus : StationGetAnswer;
        out item subscribe : SubscribeSpectrum;
        in item subscriptionAnswer : SubscriptionAnswer;
        in item socketError : SocketRefused;
        in item heartbeat : Heartbeat;
    }
    interface def StationLink {
        doc /* A browser client and the web function of its station. */
        end client : BrowserOperations;
        end web : ~BrowserOperations;
    }
    port def ProgramPort {
        doc /* Written from the program's side; web uses the conjugate. Each request is one
             LinkExchange at the listener and is answered on it. */
        out item request : LinkRequest;
        in item answer : LinkResponse;
    }
    interface def ProgramLink {
        doc /* A program other than a browser of the station, and the station's web
             function. */
        end program : ProgramPort;
        end web : ~ProgramPort;
    }

    attribute def HeaderField {
        doc /* One header field of an HTTP message. */
        attribute name : String { doc /* Its name. */ }
        attribute value : String { doc /* Its value. */ }
    }
    attribute def BodyBytes {
        doc /* The bytes of an HTTP body: any byte values, with no text encoding. */
    }
    item def LinkRequest :> Request {
        doc /* One HTTP request at the listener as it came, for every LinkExchange: a browser's
             request or socket opening, or a program's request. */
        attribute httpMethod : String { doc /* The request's method. */ }
        attribute path : String { doc /* The path of the request's target. */ }
        attribute query : String[0..1] {
            doc /* The query of the target, from the character after ? on; absent when the
                 target has no ?. */ }
        attribute fields : HeaderField[0..*] ordered {
            doc /* Every header field, in its order, as it came; none when it has none. */ }
        attribute body : BodyBytes {
            doc /* The body as it came; empty when it has none; at
                 WstxMcpEndpoint::MCPEndpoint::path at most bodyBytesMax and one byte
                 (WstxListener::'CL-003-17'). */ }
    }
    item def LinkResponse :> Answer {
        doc /* The answer to one LinkRequest, on its LinkExchange. */
        ref item request : LinkRequest { doc /* The request it answers. */ }
        attribute status : Integer { doc /* The HTTP status. */ }
        attribute fields : HeaderField[0..*] ordered {
            doc /* Every header field, in its order; none when it has none. */ }
        attribute body : BodyBytes[0..1] { doc /* Its body; absent when it has none. */ }
    }

    attribute def WireNames {
        doc /* Every name on the wire and in the station's JSON files is a model name in
             snake case: each capital letter becomes an underscore and its small letter,
             digits stay with the word before them (setTx1Skip: set_tx1_skip). A run of
             capitals, an abbreviation, is one word: an underscore and its letters small; where
             a small letter follows the run, its last capital begins the next word
             (invalidJSON: invalid_json; logQSO: log_qso; startCQ: start_cq). Three names
             give their number a word of its own: treat73AsCQ, onePlusPer3000Km and
             onePlusPer500KmUp (treat_73_as_cq, one_plus_per_3000_km,
             one_plus_per_500_km_up). This applies to the JSON keys of objects, the literals
             of enumerations, the codes of refusals (also mcp's,
             WstxMcpEndpoint::EndpointRefusalReason), the route segments, the query
             parameters, the event types and the names of mcp's tools
             (WstxMcpTools::'CL-012-02'); outside formats and data ids stay as their source
             writes them.
             The function of a feature of StationOperations is the part that takes its
             command or read or gives its answer or view: the part the supervisor passes it
             to or has it from (WstxStationAuthority::'CL-006-07'), the profile for a change
             of a setting, and the supervisor for what it carries out or gives itself (the
             items of WstxStationCommands). For a command it is the part whose control
             interface defines the command's item. Its wire name is the name of that part in
             WstxShack::Backend or in WstxOperatingPart::OperatingService, in snake case
             (radioControl: radio_control). The functions stand in the order in which
             StationOperations first names them. */
    }

    attribute def JSONValue {
        doc /* Any JSON value (RFC 8259). */
    }
    attribute def JSONValues {
        doc /* A value travels as JSON (RFC 8259) in UTF-8: an Integer as a JSON integer from
             -9007199254740991 to 9007199254740991; a Real as a JSON number; a Boolean as true
             or false; a String as a JSON string; an enumeration literal as its name
             (WireNames); FileBytes as base64 text with padding (RFC 4648 section 4); an
             attribute or item typed by a definition as an object of its features (attributes
             and items); a multiplicity above one as an array, in the order of the feature
             when it is ordered; an absent optional value as null. A reference to another item
             (ref) is no JSON key, and a feature whose value the port fixes
             (StationRequest::kind on each command feature) is no JSON key.
             A body is one object that has exactly the JSON keys of its item. A JSON key given
             twice counts once, with its last value. A JSON key that is missing or unknown,
             and a value not of its feature's type, multiplicity, enumeration or a constraint
             its item states, make the request invalidRequest with that JSON key as field; v an
             integer other than 1 makes it unsupportedVersion with the field v. The field of a
             fault inside the body is its path: the wire names from the top joined by dots, an
             element of an array by its index in brackets (config.powers[2]).
             Of several faults the field names an unknown JSON key first (the first in the
             order of the names' characters), then a missing one, then a value of the wrong
             form; they are taken in the order of the item: profile_id and boot_id, v,
             command_id, then the item's features in their order, each nested object's at its
             place. Every two neighbouring checks of this order can both apply, and the first
             decides.
             The bytes of a JSON body are those of its UTF-8 text as the link writes it:
             compact, without white space outside strings, each string escaped as RFC 8259
             section 7 requires and no more; they are counted before a content coding. */
        @FollowsSource {
            reference = "RFC 8259 (JSON) sections 6 and 7; UTF-8 (RFC 3629); RFC 4648 "
                + "section 4 (base64)";
        }
    }

    attribute def WireRule {
        doc /* The route of a feature is /, its function, / and the feature's name; a
             feature named as its function has the route / and its function (the read udp:
             /udp; the view qso: /qso).
             A command is the POST of its route. Its body is one JSON object: v (1),
             profile_id, boot_id and command_id of the StationRequest, and the features of
             the command's item. Web gives it to the supervisor on its port supervisor, which
             takes it as the operator's (WstxStationAuthority::'CL-006-07').
             A read is the GET of its route. Its query parameters are the features of the
             read's item, a feature typed by a definition by its own features (Rx control's
             ReadDecodedMessages::source as source_id); an absent one is left out. A query is
             name=value parts joined by &; an empty part is skipped and no value is
             percent-decoded. An integer is 1 to 16 decimal digits; a Boolean true or false;
             a literal its wire name; a String as it stands. The query is checked in this
             order: a name the read does not have is invalidRequest without a field; a name
             given twice is invalidRequest with that name; then each attribute of the read in
             its order: a required one that is missing, or a value not of its form, is
             invalidRequest with its name; every two neighbouring checks of this order can both
             apply, and the first decides. history's first_index, when absent, is 0.
             ListAudioEndpoints::radio is none: the supervisor gives it
             (WstxStationAuthority::'CL-006-07').
             A view is the GET of its route; it is answered with the view as the supervisor
             last gave it, and the supervisor is not asked. On the socket a view or a read is
             the event of type function, a dot and the feature's name, or function and .state
             for a view or a read named as its function (the read clock: clock.state;
             SocketProtocol).
             The HEAD of a GET route is answered as RFC 9110 section 9.3.2 says.
             An answer is 200 with one JSON object: v, profile_id, boot_id, command_id for a
             command, and the answer's features; a JSON key stands once, and where the answer has
             a feature of that name (HaltReceipt::commandId, SelectionAdmitted::commandId) it
             is that feature. A view is answered alike, without command_id. profile_id and
             boot_id of every answer, view and event are those of WebContext. A reference of
             an answer to its request is no JSON key: the answer belongs to the LinkExchange of
             its request.
             A Refusal or a Failure (WstxTerms), and an answer whose attribute refusal is
             present (CommandAnswer, QSOAnswer), is answered with ErrorBody and the status of
             StatusRule.
             The settings take the methods of HTTP for documents: saveConfig is the PUT of
             /profile/config and saveShack the PUT of /profile/shack, each with the body of a
             command; createEntry is the POST of /profile/ and the collection's name
             (WstxProfileAccess::SettingsCollection), updateEntry its PUT and deleteEntry its
             DELETE, each with a slash and the member's key after it, coded as a path
             segment. On the link the collection and the member's key stand in the route and not in
             the body; in a body that has no route (an agent's, WstxMcpTools) they stand as
             the item's features, as every other feature does.
             The transfers of a file follow Transfers; the page follows
             WstxListener::'CL-003-16'; the socket follows SocketProtocol; the requests at
             WstxMcpEndpoint::MCPEndpoint::path are mcp's (WstxListener::'CL-003-17'). */
        @FollowsSource { reference = "RFC 9110 (HTTP semantics); RFC 3986 (URI)"; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def Transfers {
        doc /* updateFromFile is the upload of WstxLogbookUpload::'CL-003-13': the POST of
             /log/update_from_file reserves it (UploadReservation), the PUT of
             /log/update_from_file/ and the upload's id carries each part (UploadChunk), the
             GET of the same route reads its view (UploadAnswer). A part is the bytes of the
             file with exactly one Content-Range of the form bytes start-end/total. UploadAnswer
             is answered as every answer is (WireRule); its error is the object inside the
             ErrorBody of the Refusal or Failure.
             export is the GET of /log/export: ExportLogbookAnswer::text in UTF-8 as
             application/octet-stream, as the attachment contacts.adi.
             history is the GET of /log/history with first_index and count; count is from 1
             to HistoryPage::countMax, and absent is countMax (WstxListener::'CL-003-08'). */
        @FollowsSource {
            reference = "RFC 9110 section 14.4 (Content-Range); RFC 6266 "
                + "(Content-Disposition); ADIF 3";
        }
    }
    attribute def HistoryPage {
        doc /* The pages of the logbook's records on the link. */
        attribute countMax : Integer = 10 { doc /* The most records a page has. */ }
        attribute bytesMax : Integer = 16384 {
            doc /* The largest JSON body of a page that has more than one record. */ }
    }
    item def UploadReservation :> Command {
        doc /* The reservation of an upload: one JSON object of v and these attributes. */
        attribute profileId : String { doc /* The profile it is meant for. */ }
        attribute bootId : String { doc /* The start of the StationRun it is meant for. */ }
        attribute id : String { doc /* The upload's id. */ }
        attribute totalBytes : Integer { doc /* The bytes of the file. */ }
        attribute sha256 : String { doc /* The SHA-256 of the file. */ }
    }
    item def UploadChunk :> Command {
        doc /* One part of an upload. */
        attribute id : String { doc /* The upload's id, from the route. */ }
        attribute firstByte : Integer { doc /* The start of its Content-Range. */ }
        attribute lastByte : Integer { doc /* The end of its Content-Range. */ }
        attribute totalBytes : Integer { doc /* The total of its Content-Range. */ }
        attribute bytes : BodyBytes { doc /* The bytes of the part. */ }
    }
    item def UploadAnswer :> Answer {
        doc /* The answer to a reservation, a part or a read of the view of the upload: the
             upload as the browser shows it. */
        @BuildStatus { build = ImplementationStatus::partial; }
        ref item request : Request {
            doc /* The UploadReservation, the UploadChunk or the GET of the view it
                 answers. */ }
        attribute id : String { doc /* The upload's id. */ }
        attribute condition : UploadCondition;
        attribute uploadedBytes : Integer { doc /* The bytes taken so far. */ }
        attribute totalBytes : Integer { doc /* The bytes of the file. */ }
        item result : UpdateResult[0..1] { doc /* With completed; absent otherwise. */ }
        attribute error : ErrorBody[0..1] {
            doc /* With failed: the code, field and message of the Refusal or Failure, as
                 they stand inside its ErrorBody; absent otherwise. */ }
    }
    enum def UploadFailureReason {
        doc /* Why an upload whose parts web has all taken fails at web.
             integrityMismatch: the file's SHA-256 is not the one reserved. */
        enum integrityMismatch;
    }
    item def UploadFailed :> Failure {
        doc /* The answer to the last part of an upload that web took and cannot hand on. */
        ref item request : UploadChunk { doc /* The last part it answers. */ }
        attribute reason : UploadFailureReason;
    }
    enum def UploadCondition {
        doc /* Each literal is the name of one state of WstxLogbookUpload::Upload; a read of
             the view while the supervisor takes the file is answered as
             WstxLogbookUpload::'CL-003-13' says. */
        enum uploading;
        enum completed;
        enum failed;
    }

    enum def WireRefusalReason {
        doc /* The refusals of the link itself, before the supervisor sees the request.
             forbiddenOrigin: a request other than a GET or HEAD without exactly one Origin
             field equal to the station's origin; a GET or HEAD with another.
             requestTooLarge: a body above its limit (WebLimits), or an upload above
             WebLimits::uploadBytesMax.
             unsupportedMediaType: a body of another type than its own.
             invalidRequest: a request not of the form of its item (JSONValues), its query or
             its part.
             unsupportedVersion: v an integer other than 1.
             notFound: no route, no upload of the id, or a view that has not come since
             station start.
             outOfRange: a count or an index of history outside its range, an upload of 0
             bytes.
             busy: another upload is in uploading.
             stateConflict: an upload's id given again with another size or SHA-256, a part of
             an upload not in uploading, a part of another total or not at the bytes taken,
             or a reservation of another StationRun.
             wrongProfile: a reservation for another profile. */
        enum forbiddenOrigin;
        enum requestTooLarge;
        enum unsupportedMediaType;
        enum invalidRequest;
        enum unsupportedVersion;
        enum notFound;
        enum outOfRange;
        enum busy;
        enum stateConflict;
        enum wrongProfile;
    }
    attribute def ErrorBody {
        doc /* The body of every Refusal and Failure: exactly {"error": {code, field, message,
             and the answer's other attributes, not its items}}. code is the wire name of the
             literal that names why (the attribute reason, error or refusal of the answering
             item; cursor_expired for CursorExpired; the literal of WireRefusalReason for web's
             own); field is the wire name of the value the answer is about, where the
             answering item or the rule names one, else null; message is the code's fixed text
             (WstxListener::'CL-003-12'). No text of the request is returned. */
        attribute code : String;
        attribute 'field' : String[0..1];
        attribute 'message' : String[0..1] {
            doc /* Absent while its code has no text (WstxListener::'CL-003-12'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    attribute def StatusRule {
        doc /* The HTTP status of a Refusal or a Failure, by its code: 400 for invalidRequest,
             unsupportedVersion, outOfRange and every code that begins with invalid; 403 for
             forbiddenOrigin and wrongProfile; 404 for notFound and entryUnknown; 410 for
             cursorExpired; 413 for requestTooLarge; 415 for unsupportedMediaType; 422 for
             fileFaulty and integrityMismatch; 502 for downloadFailed; 503 for
             storageUnavailable; 409 for every other code. */
        @FollowsSource { reference = "RFC 9110 section 15 (status codes)"; }
    }

    attribute def WebLimits :> Limits {
        doc /* The largest body web takes, and the largest station config it answers, in bytes. */
        attribute controlBytes : Integer = 1024 {
            doc /* Every command, read and reservation not named below, and a socket
                 message. */ }
        attribute settingsBytes : Integer = 32768 {
            doc /* saveConfig, saveShack, createEntry, updateEntry, and evaluate, whose draft
                 is a whole OperatingStrategy (WstxRankingControl::EvaluateRequest::draft). */ }
        attribute uploadChunkBytes : Integer = 16384 { doc /* A part of an upload. */ }
        attribute uploadBytesMax : Integer = 67108864 { doc /* The file of an upload. */ }
        attribute stationConfigAnswerBytes : Integer = 8192 {
            doc /* The answer of a station config read or save, written as compact JSON with
                 the station's origin as its endpoint. */ }
    }

    item def StationTick :> Status {
        doc /* The tick of a socket: StationTime and the station's live values as web last
             had them. */
        attribute utcMs : Integer { doc /* StationTime::utcMs of a ReadTime. */ }
        attribute periodMs : Integer {
            doc /* The period of the selection's OperatingMode
                 (WstxModeProcessing::OperatingModeFigures). */ }
        attribute transmitting : Boolean {
            doc /* TransmitStatus::transmitting of the last view transmit. */ }
        attribute rxLevelDb : Integer[0..1] {
            doc /* LiveReceiveValues::rxLevelDb of the last receiveStatus; absent when it has
                 none. */ }
    }

    item def SocketOpened :> Answer {
        doc /* Web has taken the socket's opening. */
        ref item request : LinkRequest { doc /* The socket's opening it answers. */ }
    }
    item def SocketClosed :> Status { doc /* The socket has ended. */ }
    item def StationGet :> Read {
        doc /* station.get. */
        attribute id : Integer;
    }
    item def StationGetAnswer :> Answer {
        doc /* station.status, the answer to a StationGet. */
        ref item request : StationGet { doc /* The StationGet it answers. */ }
        attribute version : String { doc /* The product's version, its package version. */ }
        attribute build : String { doc /* WstxListener::ClientBuild. */ }
    }
    item def SubscribeSpectrum :> Command {
        doc /* spectrum.off, spectrum.thin or spectrum.detail. */
        attribute id : Integer;
        attribute spectrumDetail : SpectrumDetail;
    }
    item def SubscriptionAnswer :> Answer {
        doc /* spectrum.subscription, the answer to a SubscribeSpectrum. */
        ref item request : SubscribeSpectrum { doc /* The SubscribeSpectrum it answers. */ }
        attribute spectrumDetail : SpectrumDetail;
    }
    item def SocketRefused :> Refusal {
        doc /* error, the answer to a refused message. */
        ref item request : Request {
            doc /* The message it answers: a StationGet, a SubscribeSpectrum, or a text of
                 another form. */ }
        attribute id : Integer[0..1] { doc /* Absent when none could be read. */ }
        attribute code : RequestRefusalReason;
    }
    item def Heartbeat :> Directive {
        doc /* heartbeat: web is there; the browser counts its link as alive anew
             (WstxOperatingScreen::Link). */ }

    enum def RequestRefusalReason {
        doc /* The refusals of a message on the socket.
             invalidJSON: not JSON. invalidRequest: not an object of the form of its type.
             unsupportedVersion: v other than 1. unknownCommand: a type the socket does
             not take. */
        enum invalidJSON;
        enum invalidRequest;
        enum unsupportedVersion;
        enum unknownCommand;
    }
    enum def SpectrumDetail {
        doc /* What a socket is sent of the display. off: no rows. thin: the thin rows.
             detail: the detailed rows. */
        enum off;
        enum thin;
        enum detail;
    }
    attribute def SocketProtocol {
        doc /* Each browser has one WebSocket to its station: the GET of /ws with exactly the
             station's origin and the subprotocol wstx.v1. Its messages are text, each one
             JSON object of at most WebLimits::controlBytes from the browser; a message above it
             ends the socket as RFC 6455 section 7.4.1 lets the endpoint, and a binary message
             closes the socket with 1003.
             The browser sends exactly {v, type, id}, id a JSON integer from 0 to
             9007199254740991 chosen by the browser: station.get, answered by station.status
             {v, type, id, data {version, build}} with the station's version and the
             build of the page's files (WstxListener::ClientBuild); spectrum.off, spectrum.thin and
             spectrum.detail, answered by spectrum.subscription {v, type, id, data
             {spectrum_detail}} with the SpectrumDetail. version is the product's version as the
             station was built, its package version (CARGO_PKG_VERSION). A refused message is
             answered by error {v, type, id, data {code}} with a RequestRefusalReason, id null
             when none could be read; the socket stays open. An answer goes on the socket its
             message came on, in the order of the messages.
             The station sends heartbeat {v, type} and a ping every heartbeatMs. A socket
             whose browser has answered no ping for silentMs is closed at the next heartbeat.
             A socket starts at off. At its first subscription it gets every view, and every
             read web polls (receiveStatus, clock and readOtherStationHearing), that has come,
             whole; after that each change: {v, type, data {profile_id, boot_id, changed}},
             changed the features whose values differ from the last event of that view or
             read on this socket. An event follows a change within eventDelayMs; a view that
             changes faster goes at most once per eventDelayMs, with its latest values.
             The view logAttempt is the exception: each of its changes goes as an event of its
             own, in the order of the changes, so that every QSO a LogAttempt names reaches the
             browser.
             freeSlotStatus goes to thin and detail only.
             To a socket at thin or off, a change of transmit whose only changed attribute is
             TransmitStatus::tuneRemainingSeconds goes at most once per countdownThinMs. A
             change of radio whose only changes are the querySequence and observedAtMs of
             RadioStatus::facts (WstxRadioControl::RadioReading) goes at most once per factsDetailMs
             to a socket at detail and once per factsThinMs to one at thin or off.
             While a socket is subscribed web reads receiveStatus, clock and
             readOtherStationHearing of StationOperations at least once every readEventMs, and
             sends each answer that differs from the last it sent there as the event of the
             read, as it sends a view.
             Each subscribed socket gets station.tick {v, type, data} with StationTick once
             per tickDetailMs at detail and once per tickThinMs at thin and off, and at each
             change of StationTick::transmitting.
             The rows go as DisplayRows says. */
        @FollowsSource { reference = "RFC 6455 (WebSocket)"; }
        @BuildStatus { build = ImplementationStatus::partial; }
        @LeftOpen {
            what = "the close code of a socket ended for a message above WebLimits::controlBytes, "
                + "as the WebSocket library sends it within RFC 6455 section 7.4.1";
        }
        attribute heartbeatMs : Integer = 5000;
        attribute silentMs : Integer = 15000;
        attribute eventDelayMs : Integer = 1000;
        attribute readEventMs : Integer = 2000;
        attribute countdownThinMs : Integer = 5000;
        attribute factsDetailMs : Integer = 2000;
        attribute factsThinMs : Integer = 30000;
        attribute tickDetailMs : Integer = 1000;
        attribute tickThinMs : Integer = 5000;
    }
    attribute def DisplayRows {
        doc /* Web sends a socket at thin the newest thin row as spectrum.frame at most once per
             thinRowMs, and one at detail each detailed row as spectrum.detail.frame: {v,
             type, data} with boot_id and the attributes of the row (its identity as
             source_id); the levels of a detailed row under the JSON key levels, the 1024
             levels as bytes in standard base64 with padding (1368 characters); the JSON key tx
             only when the row is of a transmitted period. A detailed row waits for a slow
             socket up to detailRecentRows rows; a socket that falls further behind loses the
             oldest. A new subscription begins at the newest row. */
        @FollowsSource { reference = "RFC 4648 section 4 (base64)"; }
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute thinRowMs : Integer = 2000;
        attribute detailRecentRows : Integer = 25;
    }

    requirement <'CL-003-10'> 'The link stays within its budget' {
        subject ownStation : WstxShack::OwnStation;
        doc /* The link between the station and its browsers MUST stay within
             ThinLinkBudget. */
        @DesignGoal;
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def ThinLinkBudget {
        doc /* The link the station is built for: two browsers share one link of
             bitsPerSecond in each direction with roundTripMs. Targets of normal operation,
             judged by the estimate of the link byte log
             (WstxListener::LinkDirection::estimate), each over measurementSeconds and per
             direction with the heartbeat: two browsers at thin
             during live receive on a busy band and one QSO, at most thinBytesPerSecond;
             at off with the operator idle, at most idleBytesPerSecond; the station's status
             shown within statusShownMs of a refresh. The page and its files, a reconnection,
             a selection and an upload carry no target, nor does detail. */
        attribute bitsPerSecond : Integer = 32000;
        attribute roundTripMs : Integer = 300;
        attribute measurementSeconds : Integer = 60;
        attribute thinBytesPerSecond : Integer = 3000;
        attribute idleBytesPerSecond : Integer = 1000;
        attribute statusShownMs : Integer = 2000;
    }
}
