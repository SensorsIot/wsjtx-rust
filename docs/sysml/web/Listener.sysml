package WstxListener {
    private import WstxTerms::DebugLog;
    private import ScalarValues::*;
    private import WstxWebPart::WebAdapter;
    private import WstxWebControl::Listen;
    private import WstxWebControl::Listening;
    private import WstxWebControl::ListenRefused;
    private import WstxWebControl::ListenFailed;
    private import WstxWebControl::BrowserPresence;
    private import WstxStationCommands::StationReady;
    private import WstxStationCommands::StationRunEnds;
    private import WstxStationLink::SpectrumDetail;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::NotStated;
    private import WstxModelNotes::LeftOpen;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* web's own functions: the listener, the page and its files, the carrying of the
         station boundary, the sockets, whether a browser is present, and the link byte
         log. */

    requirement <'CL-003-07'> 'The listener' {
        subject web : WebAdapter;
        in ref backend : WstxShack::Backend;
        doc /* When the supervisor gives Listen at the station's start, web MUST listen on the
             station's endpoint, with TLS where the environment names its files, under the
             station's origin, take a request only while the station serves (Listener), and
             end every connection at StationRunEnds.
             The listener belongs to the StationRun in which the supervisor gave its Listen:
             it serves from that StationRun's StationReady with ready true to its StationReady
             with ready false,
             and ends at that StationRun's StationRunEnds. The link byte log counts the
             connections of this listener from its Listening to that StationRunEnds
             ('CL-003-05').
             On Listen web listens on the address and port of WebContext::endpoint, with TLS
             only when the environment names both TLS files (ListenEnvironment). A TLS
             variable that is empty names a file that cannot be read; a relative path is
             taken from the process's current folder.
             A listener on an address other than loopback needs TLS and a saved origin.
             Loopback is 127.0.0.0/8 and ::1.
             Web asks no credential of a request: whoever reaches the listener is taken by the
             rules of the station link, and a listener beyond loopback relies on its network
             to keep others out.
             The station's origin is the saved origin (ListenEndpoint::origin), whose scheme is
             the listener's, else the scheme, address and port of the listener.
             Stations that run side by side on one PC are reached under one host name and with
             one certificate: each listens on a port of its own (ListenEndpoint::bind), their
             saved origins differ in the port only, and the TLS files of each are the same
             certificate chain and private key.
             The refusals of Listen (ListenRefused, checks 1 to 3) and its failures
             (ListenFailed, checks 4 and 5), in this order; the first that applies answers,
             and the order counts:
             1. One of the two TLS files without the other: invalidRuntimeConfiguration.
             2. A listener beyond loopback without TLS or without a saved origin:
             invalidRuntimeConfiguration.
             3. A saved origin of the other scheme: invalidRuntimeConfiguration.
             4. A TLS file that cannot be read, or that contains no certificate chain in PEM and a
             private key in PEM that belong together: resourceUnavailable; the certificate
             file contains the chain as PEM certificates, the file of the private key exactly one.
             5. The port another process listens on: endpointInUse; a listener that cannot be
             opened otherwise: resourceUnavailable.
             Every two neighbouring checks can both apply, and the first decides.
             The listener speaks HTTP/1.1, and over TLS offers HTTP/2 and HTTP/1.1 by ALPN;
             TLS is 1.3 or 1.2.
             Listening: web writes to the standard output the line 'WSTX address ' followed by
             the listener's scheme, :// and its address and port, then the line 'WSTX
             listening ' followed by the station's origin.
             Every answer of the listener carries AnswerHeaders.
             A request that comes before the station serves waits: the product sets it no
             bound, and the requester's own timeout ends it.
             From StationReady false on, a request waits as before serving; at StationRunEnds
             every request that waits or that the supervisor has not answered, every socket
             and every connection end without an answer and without a close message. A socket
             open at StationReady false keeps its protocol until StationRunEnds: the heartbeat and
             the ping, the answers to its messages, and the events of what still comes to web;
             only a new request or opening waits.
             A start web cannot carry out it answers with ListenRefused or ListenFailed; the
             StationRun ends the start. Of the connections it holds web repairs
             what its rules say (a socket closed, a request refused) and reports nothing
             more. */
        require 'CL-003-05' { in :>> web = web; in :>> backend = backend; }
        @FollowsSource {
            reference = "RFC 9110; RFC 9112 (HTTP/1.1); RFC 9113 (HTTP/2); RFC 7301 (ALPN); "
                + "RFC 8446 (TLS 1.3); RFC 5246 (TLS 1.2); RFC 7468 (PEM); RFC 5280 (X.509 "
                + "certificates); RFC 5958, RFC 8017 and RFC 5915 (private keys: PKCS#8, PKCS#1, "
                + "SEC1)";
        }
        @LeftOpen {
            what = "HTTP/2 over plain TCP, and the largest request target and header section "
                + "the listener takes, as the HTTP library gives them";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def Listener {
        doc /* The listener from Listen to the end of the StationRun. Web is ready on control
             from waiting on, and on client in serving. In closed no request is taken; in
             waiting a new request or opening waits, and a socket opened in serving keeps its
             protocol ('CL-003-07'); in serving every request and socket is answered as
             'CL-003-02', 'CL-003-08', 'CL-003-16', 'CL-003-17' and
             WstxLogbookUpload::'CL-003-13' say; in
             ended none is taken. WebContext and the views are kept in every state
             ('CL-003-08'). Listen comes once, in closed: the supervisor gives one at each
             start (WstxWebControl::WebControlPort). Any other event in a state with no
             transition for it changes no state; the machine itself sends only what its
             transitions say. */
        ref part web : WebAdapter;
        attribute listenAllowed : Boolean {
            doc /* True when the TLS files and the origin are as 'CL-003-07' asks: none of its
                 refusals applies. */ }
        attribute listenOpens : Boolean {
            doc /* True when the TLS files can be used and the listener opens: none of the
                 failures of 'CL-003-07' applies. */ }

        entry; then open;
        state open {
            doc /* Groups closed, waiting and serving; it has no meaning of its own. */
            entry; then closed;
            state closed;
            state waiting;
            state serving;

            transition listened first closed accept Listen via web.control
                if listenAllowed and listenOpens
                do send new Listening() via web.control then waiting {
                doc /* Listening carries the station's origin. */ }
            transition refused first closed accept Listen via web.control if not listenAllowed
                do send new ListenRefused() via web.control then closed {
                doc /* ListenRefused carries its reason ('CL-003-07'). */ }
            transition failed first closed accept Listen via web.control
                if listenAllowed and not listenOpens
                do send new ListenFailed() via web.control then closed {
                doc /* ListenFailed carries its reason ('CL-003-07'). */ }
            transition ready first waiting accept sr : StationReady via web.supervisor
                if sr.ready then serving;
            transition unready first serving accept sr : StationReady via web.supervisor
                if not sr.ready then waiting;
        }
        state ended { doc /* It has no way out: the StationRun ends. */ }

        transition stationRunEnded first open accept StationRunEnds via web.control then ended {
            doc /* Every socket and every connection ends ('CL-003-07'). */ }
    }

    attribute def AnswerHeaders {
        doc /* The headers every answer carries. */
        attribute cacheControl : String = "no-store" { doc /* Cache-Control. */ }
        attribute contentTypeOptions : String = "nosniff" { doc /* X-Content-Type-Options. */ }
        attribute contentSecurityPolicy : String =
            "default-src 'self'; connect-src 'self'; script-src 'self'; style-src 'self'; "
                + "frame-ancestors 'none'; base-uri 'none'; form-action 'self'" {
            doc /* Content-Security-Policy. */ }
    }

    verification <'TC-003-002'> 'The listener and its refusals' {
        subject web : WebAdapter;
        @CaseLevel { level = 1; }
        enum def ListenSetup {
            enum plain { doc /* Loopback, no TLS, no saved origin. */ }
            enum tls { doc /* Loopback with both TLS files. */ }
            enum named { doc /* Loopback with a saved origin. */ }
            enum remote {
                doc /* An address beyond loopback with both TLS files and a saved origin of
                     https. */ }
        }
        enum def EndMoment {
            enum 'none';
            enum unready {
                doc /* StationReady false: a new request waits, an open socket keeps its
                     protocol. */ }
            enum runEnds {
                doc /* StationRunEnds: every request that waits or is not answered, every
                     socket and every connection end without an answer. */ }
        }
        in setup : ListenSetup default ListenSetup::remote {
            ref varies :> web.context.endpoint; ref variesToo :> web.environment; }
        in before : Boolean default false { ref varies :> web.client.http; }
        in ended : EndMoment default EndMoment::'none' {
            ref varies :> web.supervisor.stationReady;
            ref variesToo :> web.control.stationRunEnds; }
        objective { verify 'CL-003-07'; }
    }

    requirement <'CL-003-08'> 'Every feature of the station boundary carried' {
        subject web : WebAdapter;
        in ref backend : WstxShack::Backend;
        doc /* While the station serves, web MUST carry every command, read, answer and view of
             StationOperations between the browsers and the supervisor in the form of the
             station link (WstxStationLink::WireRule), and refuse a request that is not of that
             form.
             Web takes what a part of the product gives it (the supervisor's views, answers
             and StationReady, mcp's answers, Rx control's rows, StationTime, its context and
             Listen) as it comes and checks nothing of it; it checks every HTTP request and
             every socket message that reaches the listener against the station link's form,
             once, where it enters, but a request at WstxMcpEndpoint::MCPEndpoint::path
             ('CL-003-17'). A request at the listener is taken alike whichever port it comes
             on, client or programs: a program may do what a browser may.
             Web checks each request in this order; the first check that fails answers, with
             ErrorBody and the status of StatusRule, and the order counts:
             1. The route: the path matched exactly, letters in their case, without a slash at
             the end; a segment that names no collection names no route: notFound. A method
             the route does not have: 405 with Allow and no body (UpdateEntry of the wanted
             list among them).
             2. Origin: a request other than a GET or HEAD without exactly one Origin field
             equal to the station's origin, or a GET or HEAD with another: forbiddenOrigin.
             3. The media type where a body is due: exactly one Content-Type field,
             application/json or application/json;charset=utf-8 with letters in any case and
             white space around its parts ignored, and no Content-Encoding; else
             unsupportedMediaType.
             4. The size: a body above its WebLimits: requestTooLarge.
             5. The form: a member's key in the route that is not percent-encoded UTF-8, a
             query not of its form, a GET with a body, and a body not of JSONValues, taken in
             its order of faults: invalidRequest, or unsupportedVersion for a v that is an
             integer other than 1. For the draft of an evaluate
             (WstxRankingControl::EvaluateRequest::draft), and for no other OperatingStrategy
             in a body, the form is WstxStrategies::OperatingStrategyForm, checks 1 to 23 in
             their order; they are the form of the draft's value and stand at the draft's
             place in JSONValues' order of faults; the first that fails is invalidRequest, and
             its field is the draft's path in the body (JSONValues): draft for the whole, else
             draft, a full stop and the field the check names
             (draft.auto_operation.cq_wait_periods, draft.ranking.dxcc_entities.included[2]).
             Check 24 applies to a saved OperatingStrategy only: a draft is evaluated and never
             saved, so it may carry a built-in's name. The member of a CreateEntry or an
             UpdateEntry of operatingStrategies is checked here by JSONValues as every value,
             and the profile checks it against OperatingStrategyForm
             (WstxSettingsCollections::'CL-039-01').
             ContestSelection
             (WstxStrategies::SelectOperatingStrategy::contest) is checked against its features'
             rules like every value: start and end of their form, end after start and at most
             contestTimesDaysMax days after it: invalidRequest with the field contest.start or
             contest.end.
             6. Web's own: a view that has not come since station start is notFound; then the
             checks of WstxLogbookUpload::'CL-003-13'. The two cannot both apply: one is a GET
             of a view, the other a request of an upload.
             7. Then the supervisor.
             Steps 6 and 7 cannot both apply: a GET of a view and a request of an upload's own
             checks are not given to the supervisor. Every other two neighbouring steps can
             both apply, and the first decides.
             A socket's opening is checked by step 1 and then as 'CL-003-02' says, each answer
             without a body.
             A refused request changes nothing and leaves the station and the socket as they
             are.
             Every command and read that passes goes to the supervisor as WireRule says; every
             command taken while the station serves is answered, but one open when the end is
             asked ('CL-003-07').
             Each command or read web takes goes on its port supervisor as that one request
             (WstxStationAuthority::'CL-006-07'), and the answer that comes back on that port
             and names it is its answer, whether the supervisor gave it or the function the
             supervisor passed the request to; each view that comes on that port takes the
             place of the last of its kind, which web gives on each GET of it.
             A view, and the answer to every read but history, is given whole, whatever its
             size.
             The coding of each answer (WstxContentCoding::'CL-003-09') and the message of each
             Refusal or Failure ('CL-003-12') are those of the answer to that request.
             For history web gives ReadLogbook with first_index and count
             (WstxStationLink::Transfers), and answers LogbookRecordsAnswer with as many of its
             records, from the first, as keep the JSON body within HistoryPage::bytesMax, and
             at least one when one is left. A count outside its range is outOfRange with the
             field count, at step 5 after the form of the query; a first_index above
             LogbookRecordsAnswer::total is outOfRange with the field first_index, when the
             log's LogbookRecordsAnswer to that ReadLogbook has come (step 7). */
        require WstxStationAuthority::'CL-006-07' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        require WstxContentCoding::'CL-003-09' { in :>> web = web; }
        require 'CL-003-12' { in :>> web = web; }
        @FollowsSource {
            reference = "RFC 3986 sections 2.1 and 3.3; RFC 9110 sections 8.3 and 15.5.6";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-003-001'> 'Every feature carried' {
        subject web : WebAdapter;
        @CaseLevel { level = 1; }
        enum def LinkFeature {
            enum command; enum 'read'; enum 'view'; enum setting; enum 'entry'; enum history;
            enum export;
            enum head { doc /* The HEAD of a GET route: answered as its GET, without a body. */ }
            enum historyFull {
                doc /* history whose records do not all fit HistoryPage::bytesMax: as many as
                     fit go, at least one. */ }
        }
        in feature : LinkFeature default LinkFeature::command {
            ref varies :> web.client.commands; ref variesToo :> web.client.reads;
            ref variesAlso :> web.client.views; ref variesFurther :> web.programs.request;
            ref variesMore :> web.client.http.path; }
        in outcome : Boolean default false {
            doc /* true: the supervisor answers with a Refusal or a Failure. */
            ref varies :> web.supervisor.answers; }
        objective { verify 'CL-003-08'; }
    }

    requirement <'CL-003-16'> 'The station page served' {
        subject web : WebAdapter;
        doc /* While the station serves, web MUST serve the station's page, its files and its
             manifest, so that a browser loads the page from the station's address and installs
             it as an app, with nothing else to install.
             The GET of / gives the page; the GET of the file name of each of its scripts and
             styles gives that file; each is checked as 'CL-003-08' checks every request. The
             page and its files are built into the station; they contain no status of the
             station.
             The page carries the build it was served with as data-build of its body
             (ClientBuild); station.status carries the station's
             (WstxStationLink::SocketProtocol); equal builds mean the page in the browser is the
             one the station serves.
             Every answer to the GET of / carries exactly one header x-wstx-source-commit
             (SourceCommit).
             Web serves the web app manifest of the page, built into the station as the page
             is, with WebContext::displayName as its name, the station's origin as start and
             scope and the display standalone (WstxOperatingScreen::'CL-103-01').
             The coding of a file of the page is that of WstxContentCoding::'CL-003-09'. */
        require WstxContentCoding::'CL-003-09' { in :>> web = web; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def ClientBuild {
        doc /* The build of the browser client: hexDigits lower-case hexadecimal digits of a
             SHA-256 over the page and its files as built into the station; it changes with
             every change of one of them. */
        @FollowsSource { reference = "FIPS 180-4 (SHA-256)"; }
        attribute hexDigits : Integer = 16;
    }
    attribute def SourceCommit {
        doc /* The 40 lower-case hexadecimal digits of the commit the station was built from
             (WSTX_SOURCE_COMMIT when it was built), or unknown when the build had none or one
             of another form. */
    }

    verification <'TC-003-007'> 'The page, its files and their build' {
        subject web : WebAdapter;
        @CaseLevel { level = 1; }
        enum def PageItem { enum page; enum file; enum manifest; }
        in served : PageItem default PageItem::page { ref varies :> web.client.http.path; }
        in commitKnown : Boolean default true {
            doc /* false needs served page. */
            ref varies : SourceCommit; }
        objective { verify 'CL-003-16'; }
    }

    requirement <'CL-003-17'> 'Agent requests carried to mcp' {
        subject web : WebAdapter;
        in ref backend : WstxShack::Backend;
        doc /* While the station serves, web MUST carry every request at the MCP endpoint to
             mcp and its answer back, unchanged.
             Every request whose path is exactly WstxMcpEndpoint::MCPEndpoint::path, from a
             browser or a program, goes to mcp as a CarriedRequest: the LinkRequest as it
             came, with the station's origin (Listening::origin). Mcp's answer is given back
             with its status, fields and body as they came, and AnswerHeaders added. Web reads
             a body at that path up to WstxMcpEndpoint::MCPEndpoint::bodyBytesMax and one byte
             more and hands on what it read; it checks and refuses nothing of the request, and
             counts it ('CL-003-05'). A path with anything after it is web's own
             ('CL-003-08'). */
        require WstxMcpEndpoint::'CL-012-01' {
            in :>> mcp = backend.mcp; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-003-008'> 'An agent request carried' {
        subject web : WebAdapter;
        @CaseLevel { level = 1; }
        in fromBrowser : Boolean default false {
            doc /* true: the request comes from a browser of the station. */
            ref varies :> web.client.http; ref variesToo :> web.programs.request; }
        in oversize : Boolean default false {
            doc /* true: a body above MCPEndpoint::bodyBytesMax: that many bytes and one more
                 go to mcp. */
            ref varies :> web.programs.request.body; }
        objective { verify 'CL-003-17'; }
    }

    requirement <'CL-003-12'> 'Every refusal and failure names its cause and the next step' {
        subject web : WebAdapter;
        doc /* While the station serves, web MUST give with every Refusal and Failure its
             message: one fixed text per code, and per reason where the code has one, that
             names the cause and the operator's next step, stated once in the model; the
             browser shows it and MCP passes it to the agent unchanged. */
        @NotStated {
            what = "the fixed text of each code and reason, to stand with the literal that "
                + "names it in the part that owns it, web's own WireRefusalReason, "
                + "UploadFailureReason and RequestRefusalReason among them; one is stated "
                + "(WstxStationCommands::RefusalMessages::swrFault); meanwhile every other "
                + "code is given without a message (ErrorBody::message absent)";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    requirement <'CL-003-02'> 'One socket for each browser' {
        subject web : WebAdapter;
        in ref backend : WstxShack::Backend;
        doc /* From the first moment the station serves until StationRunEnds ('CL-003-07'), web
             MUST hold one socket for each browser that opens one, carry the views, reads and
             rows on it as SocketProtocol says, and close a socket that is silent or does not
             take its output, without delaying another.
             Each browser's socket follows SocketProtocol and DisplayRows.
             The sockets of several browsers are independent: one that is slow or silent
             delays no other.
             The checks of a socket's opening, in this order: the Origin (403), the
             subprotocol (400), the number, one beyond SocketBounds::socketsMax (503); each
             with no body; any two neighbouring ones can both apply, and the first decides.
             A text message on a socket is checked in this order, not in the order of faults
             of JSONValues; the first check that fails is answered with SocketRefused, and the
             order counts:
             1. Text that is not JSON: invalidJSON.
             2. A value that is not an object of exactly v, type and id, an id that is not an
             integer from 0 to 9007199254740991, or a type that is not a string:
             invalidRequest.
             3. v other than 1: unsupportedVersion.
             4. A type the socket does not take: unknownCommand.
             Checks 1 and 2 cannot both apply: 2 is about a JSON value. Every other two
             neighbouring checks can both apply, and the first decides.
             A socket that does not take a message within SocketBounds::outputMs is closed.
             A socket closed for its silence or for an output not taken ends without a close
             message.
             Web ends no socket and no connection for its age: a socket whose browser answers
             its pings and takes its output stays open until StationRunEnds, through an evening
             of operation and longer.
             Each read web makes for the sockets (receiveStatus, clock, readOtherStationHearing)
             goes on its port supervisor (WstxStationAuthority::'CL-006-07'), and the answer
             that comes back on that port and names it is what web compares and sends; each
             view that comes on that port goes to each subscribed socket as its event; each
             SpectrumRow and DetailedSpectrumRow Rx control gives on display, of the receive
             stream of this StationRun, goes to the sockets as DisplayRows says. */
        require WstxStationAuthority::'CL-006-07' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxSpectrum::'CL-006-03' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def SocketBounds {
        doc /* The limits of the sockets: how many, and how long one may take for a message. */
        attribute socketsMax : Integer = 16 {
            doc /* The most sockets open at once; one more is refused. */ }
        attribute outputMs : Integer = 2000 {
            doc /* The longest a socket may take to take a message; then it is closed. */ }
    }

    verification <'TC-007-005'> 'The sockets, their events and their bounds' {
        subject web : WebAdapter;
        @CaseLevel { level = 1; }
        enum def SocketTrigger { enum 'view'; enum 'read'; enum stationGet; }
        enum def ViewChange {
            enum ordinary; enum countdownOnly { doc /* Needs a socket at thin. */ }
            enum factDatesOnly;
            enum logAttempts { doc /* Two LogAttempts within eventDelayMs. */ }
            enum fast { doc /* Two changes of one view within eventDelayMs. */ }
            enum transmittingChange {
                doc /* TransmitStatus::transmitting changes: a station.tick at once. */ }
        }
        in spectrumDetail : SpectrumDetail default SpectrumDetail::detail {
            doc /* off shows its effect with a change of freeSlotStatus too. */
            ref varies :> web.client.subscribe.spectrumDetail; }
        in trigger : SocketTrigger default SocketTrigger::'view' {
            ref varies :> web.supervisor.views; ref variesToo :> web.supervisor.answers;
            ref variesAlso :> web.client.stationGet; }
        in change : ViewChange default ViewChange::ordinary {
            ref varies :> web.supervisor.transmit.tuneRemainingSeconds;
            ref variesToo :> web.supervisor.radio.facts;
            ref variesAlso :> web.supervisor.logAttempt;
            ref variesFurther :> web.supervisor.transmit.transmitting; }
        in slowSocket : Boolean default false {
            doc /* true: a socket at detail that takes its output late but within
                 SocketBounds::outputMs, beside a second socket: its detailed rows wait up to
                 detailRecentRows, then the oldest go; the second socket's events go on. */
            ref varies :> web.client.http; }
        in txRow : Boolean default false {
            doc /* true: a row of a transmitted period, which carries the JSON key tx. */
            ref varies :> web.display.detailedSpectrum.tx;
            ref variesToo :> web.display.spectrum.tx; }
        objective { verify 'CL-003-02'; }
    }

    requirement <'CL-003-14'> 'Whether a browser is present' {
        subject web : WebAdapter;
        in ref backend : WstxShack::Backend;
        doc /* From the first moment the station serves until StationRunEnds ('CL-003-07'), web
             MUST tell the supervisor whether a browser is present: while one of its sockets
             is open or one ended less than presenceGraceMs ago (Presence).
             A browser is present while one of its sockets is open or one ended less than
             PresenceGrace::presenceGraceMs ago, however it ended (closed by the browser,
             closed with 1003 for a binary message, or closed for an output not taken), but
             one that web closed for its silence (SocketProtocol::silentMs), which stops
             counting when it is closed.
             Web gives BrowserPresence when presence changes; before the first, the supervisor
             takes no browser as present.
             Presence follows the openings and the ends of the sockets of this listener
             ('CL-003-02'). */
        assume 'CL-003-02' { in :>> web = web; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def PresenceGrace {
        doc /* How long a browser counts as present after its last socket ended. */
        attribute presenceGraceMs : Integer = 15000 {
            doc /* How long a socket counts as present after it ended, but one web closed for
                 its silence. */ }
    }

    state def Presence {
        doc /* Whether a browser is present, as BrowserPresence reports it. A socket's opening
             and end are answered by 'CL-003-02' in every state; this machine sends only
             BrowserPresence. Any other event changes no state. */
        ref part web : WebAdapter;
        attribute browserPresent : Boolean {
            doc /* True while a browser is present by 'CL-003-14', false otherwise. */ }

        entry; then running;
        state running {
            doc /* Groups absent and present; it has no meaning of its own. */
            entry; then absent;
            state absent;
            state present;

            transition came first absent accept when browserPresent
                do send new BrowserPresence(present = true) via web.control then present;
            transition gone first present accept when not browserPresent
                do send new BrowserPresence(present = false) via web.control then absent;
        }
        state ended { doc /* It has no way out: the StationRun ends. */ }

        transition stationRunEnded first running accept StationRunEnds via web.control then ended;
    }

    verification <'TC-003-006'> 'The presence of a browser' {
        subject web : WebAdapter;
        @CaseLevel { level = 1; }
        enum def SocketEnd {
            enum ended;
            enum closedForSilence { doc /* Web closes it for its silence. */ }
        }
        in 'end' : SocketEnd default SocketEnd::ended { ref varies :> web.client.http; }
        in back : Boolean default false { ref varies :> web.client.http; }
        objective { verify 'CL-003-14'; }
    }

    requirement <'CL-003-05'> 'The link byte log' {
        subject web : WebAdapter;
        in ref backend : WstxShack::Backend;
        doc /* From the listener's Listening to StationRunEnds, web MUST log the bytes of the link
             (LinkTrafficDebugLog).
             Web counts the bytes between each requester and itself and writes them to
             fileName in the profile's folder (WebContext::folder): at the end of each period
             one LinkTrafficLine for each requester that had traffic; at rotateBytes the file moves
             to link-traffic.1.log in the place of the older one. Nothing of the link byte log
             goes on a socket or into an answer; counting never makes a request wait. A line
             that cannot be written is lost; nothing else changes.
             The period of a line is that of the OperatingMode of the latest SelectionStatus
             the supervisor gave web, which a selection changes
             (WstxOperatingSelection::'CL-008-07'); one with another OperatingMode ends the
             open period. Before the first SelectionStatus the periods are those of FT8 and a
             line names no OperatingMode. Periods are aligned to the starts of the periods in
             StationTime; after a change of the OperatingMode the next runs to the next start
             of the new OperatingMode. The period open at StationRunEnds is not written.
             A requester is the kind of its traffic with its remote IP address
             (LinkTrafficLine::requester): link for the page, the routes and the sockets, and
             mcp for the requests at WstxMcpEndpoint::MCPEndpoint::path, whether a browser or
             a program sends them. */
        assume WstxOperatingSelection::'CL-008-07' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: its diagnostic log (TraceFile.cpp) is "
                + "written only while its file can be written, and nothing is shown otherwise";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def LinkTrafficDebugLog :> DebugLog {
        doc /* The values of the link byte log ('CL-003-05'). */
        attribute fileName : String = "link-traffic.log";
        attribute rotateBytes : Integer = 4194304;
    }
    attribute def LinkTrafficLine {
        doc /* One line of the link byte log: one JSON object per line, its JSON keys by
             WstxStationLink::WireNames. */
        attribute utcMs : Integer { doc /* The period's start. */ }
        attribute periodMs : Integer { doc /* The period's length. */ }
        attribute operatingMode : OperatingMode[0..1] {
            doc /* The OperatingMode of the period; absent before the first SelectionStatus. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute requester : String {
            doc /* link: or mcp:, without a space, and the remote IP address as text:
                 192.168.0.5, an IPv6 address as RFC 5952 writes it, without brackets. */ }
        attribute display : SpectrumDetail[0..*] ordered {
            doc /* Of each of the requester's sockets at the period's end; none without one. */ }
        attribute toRequester : LinkDirection;
        attribute fromRequester : LinkDirection;
    }
    attribute def LinkDirection {
        doc /* The bytes of one direction between a requester and web in a period. */
        attribute bytes : Integer {
            doc /* The bytes written or read on the requester's connections below TLS. */ }
        attribute other : Integer { doc /* bytes less the sum of the types. */ }
        attribute estimate : Integer {
            doc /* bytes and an estimate of what the TLS records, the TCP and IP headers of this
                 direction's segments and the acknowledgements of the other direction add on
                 the link: the figure WstxStationLink::ThinLinkBudget is judged by. */ }
        attribute types : WstxStationLink::JSONValue {
            doc /* One JSON object: each type a JSON key, its value the array [count, bytes]; an
                 exception to WstxStationLink::JSONValues. A type is ws and the message's type
                 for station.get, spectrum.off, spectrum.thin and spectrum.detail from the
                 browser and for each event to it, ws other for any other text message, ws
                 binary, ws ping, ws pong, ws close, and the method, one space and the route's
                 template (OTHER for another method, unrouted without a route). A route's
                 template is the route as WireRule names it, a variable segment written {and
                 its name}: PUT /log/update_from_file/{id}. */ }
    }

    verification <'TC-080-001'> 'The bytes of the link logged' {
        subject web : WebAdapter;
        @CaseLevel { level = 1; }
        enum def LogRequester {
            enum link { doc /* The page, a route or a socket. */ }
            enum mcp {
                doc /* A request at WstxMcpEndpoint::MCPEndpoint::path, from a browser or a
                     program. */ }
        }
        enum def SelectionMoment {
            enum steady;
            enum changed { doc /* A SelectionStatus with another OperatingMode. */ }
            enum beforeFirst {
                doc /* Traffic before the first SelectionStatus: a request that comes before
                     the station serves. */ }
        }
        in requester : LogRequester default LogRequester::link {
            ref varies :> web.client.http; ref variesToo :> web.programs.request; }
        in selection : SelectionMoment default SelectionMoment::steady {
            ref varies :> web.supervisor.selection; }
        in tls : Boolean default true { ref varies :> web.environment; }
        in rotate : Boolean default false { ref varies : LinkTrafficDebugLog { :>> rotateBytes; } }
        objective { verify 'CL-003-05'; }
    }
}
