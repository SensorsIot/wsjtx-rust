package WsjtRustShackRequirements {
    doc /* The rules of the shack and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-008-20'> 'The emergency halt' {
        subject shack : WsjtRustShack::Shack;
        doc /* A halt or a fault MUST switch the tone off at once; a bad SWR or a button press
             creates an emergency halt, and only a manual action restarts operation after it.
             A halt is here the emergency halt or the transmitter's ('CL-008-09'); Halt QSO is none
             ('CL-011-04').
             The ShackUI and each StationUI can request the same halt. The shack orders the
             radio controller to halt the transmitter first. A twin that sees a cause has
             already halted it when the radio controller reports the cause ('CL-008-09').
             From startup until closing the shack gives each request or reported cause to
             every OwnStation at once, ahead of decoding, display and other acts. Even an OwnStation
             waiting for its slice takes the halt and shows its cause until it may transmit
             again.
             A twin reports an uncorrectable difference, an unrecoverable radio error or an
             SWRFault. A missing link, a lost slice or a corrected difference alone does not
             trigger a halt.
             Pending starts from before the halt are dropped but answered as taken, including
             the choice of an OtherStation, CQ, Auto on, Tune on or LevelFinding. Stops and later requests
             still reach their owners. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-009-015'> 'An emergency halt from each cause' {
        subject shack : WsjtRustShack::Shack;
        objective { verify 'CL-008-20'; }
    }

    verification <'TC-009-032'> 'Invented courses with faults keep the rules of the transmitter' {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify 'CL-008-20';
            verify WsjtRustRadioControllerRequirements::'CL-008-09' {
                subject :>> transmitterTwin = shack.radioController.transmitterTwin; }
            verify WsjtRustTransmitRequirements::'CL-009-16' {
                subject :>> transmit = shack.ownStations.transmit; }
            verify WsjtRustStationRequirements::'CL-081-01' {
                subject :>> ownStation = shack.ownStations; }
        }
    }

    requirement <'CL-005-09'> 'The shack started and ended' {
        subject shack : WsjtRustShack::Shack;
        doc /* The shack MUST start its parts under the PC claim of 'CL-005-22'. A failure to
             prepare the dataDirectory or open the listener ends the start with an error
             before any OwnStation starts. A readError for the shack log also ends the start with
             an error, even if OwnStations already exist, but a missing log is allowed.
             The operator is told the failed path or listener and cause on the PC without
             delaying exit.
             The listener can serve pages while the log is being read or the settings await an
             answer. The radio controller and shack log receive shackInService only when the
             settings ask nothing and the log reports recordsRead or noLogFile. Until then the
             shack neither searches for a radio nor transmits.
             The OwnStations follow the slices offered, up to six, by letter A to F. An OwnStation is
             active while its slice is live. Loss of the slice ends transmission, Tune and the
             QSO in progress at once but preserves other choices including Auto, whereas
             withdrawal of the offer ends the OwnStation and leaves its StationRecord.
             Closing a BrowserPage, even the last one, or sending a close request to the
             session window leaves operation alone. A confirmed close or the end of the PC
             session closes the shack in awaitingSettings or inService. A session end during
             startup counts on leaving startup.
             In service a callsign different from the one read at startup causes an orderly
             close and a fresh start, including a change kept before service. Confirmation or
             session end during that close cancels the restart.
             At closing the shack signals shackClosing, orders the OwnStations to shut down and
             immediately orders the transmitter halted and the RadioLink closed, with release
             before closing a link that can key the radio. It hands the end to the shack log
             only after their shutdown so final records and each CompletedQSO can reach their
             owners. The shack waits for the RadioLink to close up to ShackEndLimits and for
             pending settings saves, log work and the upload to LoTW to finish without that
             deadline. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: MainWindow::closeEvent takes the rig "
                + "offline and writes the settings before the program ends";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-004'> 'The start and the end of the shack' {
        subject shack : WsjtRustShack::Shack;
        objective { verify 'CL-005-09'; }
    }

    requirement <'CL-005-19'> 'Where the program\'s files stand' {
        subject shack : WsjtRustShack::Shack;
        doc /* The shack MUST prepare the Windows user's local application data folder wsjt-rust
             as dataDirectory independently of installation and working directory. It supplies
             the settings and relative TLS paths there, the shack log through the settings'
             runDirectory, and the journal and RadioLinkLog under Logs. Failure to create
             Logs alone does not prevent startup. */
        @FollowsSource {
            reference = "Windows Known Folders: FOLDERID_LocalAppData";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-005-25'> 'The journal' {
        subject shack : WsjtRustShack::Shack;
        doc /* The shack MUST keep a local journal of operation in the order reported, with UTC
             time and the OwnStation where applicable, retaining at least the last
             journal.keptDays days of successfully written events. Once the dataDirectory is
             ready it records program start with version and the eventual end, operating
             requests and outcomes, calls, messages sent and those heard for the shack, QSO
             endings, transmission decisions, halts and breaks in the sound with their owners'
             reasons.
             A failed write can lose a line but does not interrupt a QSO or its logging. The
             journal excludes credentials and their paths. */
        require WsjtRustAutoRequirements::'CL-039-38' { in :>> auto = shack.ownStations.auto; }
        require WsjtRustQSORequirements::'CL-010-50' { in :>> qso = shack.ownStations.qso; }
        require WsjtRustTransmitRequirements::'CL-111-12' {
            in :>> transmit = shack.ownStations.transmit; }
        require WsjtRustStationRequirements::'CL-081-02' { in :>> ownStation = shack.ownStations; }
        require WsjtRustRadioControllerRequirements::'CL-009-18' {
            in :>> transmitterTwin = shack.radioController.transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-029'> 'Each break in the sound of a transmission stands in the journal' {
        subject shack : WsjtRustShack::Shack;
        objective {
            verify 'CL-005-25';
            verify WsjtRustRadioControllerRequirements::'CL-009-18' {
                subject :>> transmitterTwin = shack.radioController.transmitterTwin; }
            verify WsjtRustRadioControllerRequirements::'CL-009-19' {
                subject :>> sliceTwin = shack.radioController.sliceTwins; }
        }
    }

    requirement <'CL-005-22'> 'A start while the shack runs' {
        subject shack : WsjtRustShack::Shack;
        doc /* One shack MUST hold the PC across Windows users and callsign restarts. A second
             start while that claim holds leaves the OwnStations, settings and shack log alone.
             It uses the running shack's current origin to bring forward or open its
             MainWindow on the caller's desktop and exits, reporting an error if it cannot get the
             origin or open the page.
             If the claim becomes available while it waits, one waiting start can take it and
             proceed normally. Windows can refuse the foreground, and a claim file error other
             than a sharing violation lets the start proceed without a lock. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-005-23'> 'No console window' {
        subject shack : WsjtRustShack::Shack;
        doc /* The shack MUST run without a console window of its own or of the programs it
             starts. Redirected standard output and error remain available to the caller. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: WIN32_EXECUTABLE ON for the target "
                + "wsjtx in CMakeLists.txt, a program without a console window";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-045-04'> 'The state kept and taken up' {
        subject shack : WsjtRustShack::Shack;
        doc /* The shack MUST give changes of kept state to the settings as they occur and
             restore the last successfully kept values at startup. These include shared
             settings, contest selection and StationUI places, the radio's saved values and
             each StationRecord ('CL-045-01'). Startup and reconnection alone key nothing, and
             a fresh start resumes neither Auto, a QSO, Tune nor a transmission. */
        require WsjtRustSettingsRequirements::'CL-005-02' { in :>> settings = shack.settings; }
        require WsjtRustSettingsRequirements::'CL-039-01' { in :>> settings = shack.settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-119-09'> 'A change refused while it would hurt what runs' {
        subject shack : WsjtRustShack::Shack;
        doc /* Each owner MUST refuse a change that would disrupt operation, naming what runs
             and leaving the value and operation intact. The operator and agent have the same
             limits, including the Auto rules of 'CL-039-35'.
             An OwnStation's active QSO blocks Tune on, band and OperatingMode changes there. A
             transmission or Tune also blocks a mode change, but blocks a band change only
             from the transmitter request. Another OwnStation cannot veto these choices.
             An active QSO at any OwnStation blocks a callsign or radio change, and transmission
             or Tune also blocks a radio change. A selected strategy cannot be renamed or
             deleted, nor the contest file exchanged during a contest.
             This rule leaves stops, closing, reads, exports, LogImport and a part's own
             saves available. It permits edits of strategy and contest keys, lists and working
             frequencies and the choice of a directory for the next start. */
        require WsjtRustAutoRequirements::'CL-039-35' { in :>> auto = shack.ownStations.auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-005-26'> 'Nothing from outside disturbs a QSO' {
        subject shack : WsjtRustShack::Shack;
        doc /* The shack MUST NOT let a fault of PSK Reporter, Club Log, country-files.com, the Fox
             verifier or an external log, or a burst of requests from a page or an agent, alone
             or together, cost, delay or change a message of the QSO in progress or end that QSO.
             This does not cover the radio, its sound and the PC clock, and an act of the
             operator or an agent still takes effect.
             What these outside things deliver or fail to deliver counts as another rule says,
             as in 'CL-010-45'. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-018'>
    'Invented courses with faults from outside leave the messages of a QSO and their times alone'
    {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify 'CL-005-26';
            verify 'CL-005-09';
        }
    }

    verification <'TC-005-008'> 'Every part up with the shack and ended before it ends' {
        subject shack : WsjtRustShack::Shack;
        objective { verify 'CL-005-09'; }
    }

    requirement <'CL-003-07'> 'The listener' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link.rs; "
                + "crates/shack/src/operator_link/listener.rs; "
                + "crates/shack/src/operator_link/accept.rs; "
                + "crates/shack/src/operator_link/connection.rs; "
                + "crates/shack/src/operator_link/http.rs; "
                + "crates/shack/src/operator_link/page_feed.rs; "
                + "crates/shack/src/operator_link/page_socket.rs; "
                + "crates/shack/src/operator_link/wire.rs; crates/shack/src/program.rs; "
                + "crates/shack/src/program/shack.rs; crates/shack/src/shack.rs";
        }
        doc /* The operator link MUST listen on webBind until the shack ends, including during
             closing. Beyond loopback it requires TLS and webOrigin. It asks for no
             credential.
             Both WSJT_RUST_TLS_CERT and WSJT_RUST_TLS_KEY must name usable files for TLS, and
             both must be absent for plain HTTP. The origin is webOrigin with the listener's
             scheme, otherwise the listener's own address, in browser form. Startup refusals
             distinguish invalidRuntimeConfiguration, resourceUnavailable and endpointInUse.
             The link reports the address and origin on standard output or the refusal code on
             standard error. At capacity the listener can drop a new connection. Before
             AppWindows close it ends outstanding requests and connections, allowing open sockets
             a bounded opportunity to report shackClosing after an orderly close. */
        @FollowsSource {
            reference = "RFC 9110; RFC 9112; RFC 8446; RFC 5246; RFC 7468; RFC 5280; RFC 5958, "
                + "RFC 8017, RFC 5915";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-08'> 'Every flow of the UI carried' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link.rs; "
                + "crates/shack/src/operator_link/connection.rs; "
                + "crates/shack/src/operator_link/requests.rs; "
                + "crates/shack/src/operator_link/answers.rs; "
                + "crates/shack/src/socket/section.rs; crates/shack/src/program/uis.rs; "
                + "crates/ui/src/flows.rs; crates/ui/src/form.rs; crates/ui/src/form/read.rs; "
                + "crates/ui/src/form/written.rs; crates/ui/src/part/shown.rs; "
                + "crates/ui/src/port.rs; crates/ui/page/link.mjs";
        }
        doc /* The operator link MUST carry the UI's acts, answers, values and events under
             their feature names in snake case. The BrowserPage sends JSON with v equal to 1
             by POST to /shack/<name> or /stations/<letter>/<name> and reads the radio list by
             GET of /shack/radio_list. Acts need exactly one matching Origin, reads may omit
             it and a different or repeated Origin is refused.
             A request outside its route, form, LinkLimits or OwnStation is refused before the
             act reaches its owner. An accepted act gives the owner's answer or v alone when
             there is none, including an act held back by the StationUI. Acceptance alone
             promises no transmission.
             The socket opens with the available UI values and retained events, then carries
             the latest changes and new events. An absent value is null, and the page receives
             no spectrum rows until it subscribes. Values specific to a tab of Settings come
             with that tab and its changes only while open, with the revision where
             applicable.
             The page gets strategyNames and contestNames, the MostWantedList date and
             countryFileStatus. StationRecords, catPlace, shackId, saved AudioDrives, Tune
             levels and OutputPowers stay private. A hidden RankedList stays marked hidden, also
             in an opening, which gives the latest one until a later RankedList comes.
             At a change of band ('CL-057-04') the event rx_frequency_emptied, which stands for
             no feature, tells an open page that the earlier rows of Rx Frequency are gone.
             Source and message number identify a decoded message across lists, with
             dxpeditionAddressee for a choice. With receive ready a choice needs the current
             source and a message still held by the band picture and StationUI. Otherwise the
             QSO refuses the start at once, with Auto off or on. The row of a waiting caller
             ('CL-010-55') can be chosen as long as it is listed, whatever the period or source
             of his message and whether or not the band picture still holds it. */
        require 'CL-003-02' { in :>> link = link; }
        require 'CL-003-13' { in :>> link = link; }
        require 'CL-003-07' { in :>> link = link; }
        require 'CL-003-09' { in :>> link = link; }
        require 'CL-003-16' { in :>> link = link; }
        require 'CL-003-12' { in :>> link = link; }
        require 'CL-003-04' { in :>> link = link; }
        require 'CL-003-18' { in :>> link = link; }
        require 'CL-051-02' { in :>> link = link; }
        require 'CL-103-01' { in :>> link = link; }
        require 'CL-103-02' { in :>> link = link; }
        require 'CL-003-17' { in :>> link = link; }
        @FollowsSource {
            reference = "RFC 3986 sections 2.1 and 3.3; RFC 9110 sections 8.3 and 15.5.6";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-09'> 'Answers coded for the thin link' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link/page_files.rs; "
                + "crates/shack/src/operator_link/http.rs";
        }
        doc /* The operator link MUST serve a BrowserPage file with gzip when the request
             selects it, preserving its content type. The page itself, manifest, acts, file
             transfers and socket messages remain uncoded. */
        @FollowsSource { reference = "RFC 9110 sections 8.4 and 12.5.3; RFC 1952"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-16'> 'The BrowserPage served' {
        subject link : WsjtRustShack::OperatorLink;
        doc /* The operator link MUST serve the BrowserPage at / with its files and installable
             manifest. The page gives its ClientBuild for comparison with the build that the first
             message of the socket gives (SocketProtocol), and the response at / gives
             x-wsjt-rust-source-commit (SourceCommit). */
        @ImplementedIn {
            module = "crates/shack/src/operator_link.rs; "
                + "crates/shack/src/operator_link/page_files.rs; crates/ui/src/page.rs; "
                + "crates/ui/page/index.html; crates/ui/page/page.css; "
                + "crates/ui/page/manifest.webmanifest; crates/ui/page/icon_192.png; "
                + "crates/ui/page/icon_512.png";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-12'> 'Every refusal and failure names its cause and the next step' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link/answers.rs; crates/shack/src/socket.rs; "
                + "crates/ui/src/form.rs; crates/ui/src/form/message.rs";
        }
        doc /* The operator link MUST give a refusal or failure of an act with its code, status
             (StatusRule), cause, field where known and any next step the operator can take. A
             download failure includes the status where available. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-02'> 'One socket for each BrowserPage' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link/page_socket.rs; "
                + "crates/shack/src/operator_link/page_feed.rs; "
                + "crates/shack/src/operator_link/websocket.rs; "
                + "crates/shack/src/operator_link/wire.rs; crates/shack/src/socket.rs; "
                + "crates/shack/src/socket/section.rs; crates/shack/src/program/uis.rs";
        }
        doc /* The operator link MUST serve each connected BrowserPage independently over one
             socket (SocketProtocol). It refuses a wrong or missing Origin, a subprotocol
             mismatch or an opening beyond capacity. A refused text command leaves the socket
             open, but silence, a binary message or lack of output progress can end it. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-13'> 'A log file uploaded in parts' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/log_import.rs; crates/shack/src/log_import/base64.rs; "
                + "crates/shack/src/operator_link/requests.rs; crates/ui/src/form.rs; "
                + "crates/ui/page/link.mjs";
        }
        doc /* The operator link MUST assemble one log_import at a time by reservation id, total
             bytes and consecutive parts within LinkLimits. Both links share the reservation.
             It refuses a conflicting size, offset or end and keeps another reservation out
             while parts are arriving unless the upload has been idle too long.
             Only the whole file goes to the ShackUI.
             Repeating the reservation with its id and size gives the accepted byte count or
             the last part's import result or refusal, waiting if the import is under way. A
             different reservation can take its place once the file has been handed over, and
             a new run remembers no reservation. */
        @FollowsSource { reference = "RFC 9562 section 5.4; RFC 4648 section 4"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-04'> 'The BrowserPage\'s link to the shack' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/ui/page/link.mjs; crates/ui/page/page.mjs; "
                + "crates/shack/src/operator_link/page_feed.rs";
        }
        doc /* The page treats a close or silence for SocketProtocol::silentMs as a loss,
             including when the first message, with version and build, is missing. After socket
             loss the BrowserPage MUST mark its values and events stale and reconnect
             automatically. It discards incomplete openings and switches to the new state only on a
             complete opening, asking again for the OwnStations' details and open tab.
             Values specific to that tab remain stale until its reply, and act answers travel
             independently of the socket. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-18'> 'An open BrowserPage shows what a freshly opened one shows' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link/page_feed.rs; crates/shack/src/socket.rs; "
                + "crates/ui/src/part.rs; crates/ui/src/part/shown.rs; crates/ui/page/link.mjs; "
                + "crates/ui/page/lists.mjs; crates/ui/page/station_ui.mjs; "
                + "crates/ui/page/page.mjs";
        }
        doc /* Once the operator link has nothing left to send, an open, connected BrowserPage MUST
             show what a BrowserPage opened at that moment shows, whatever changes came before,
             whether its connection was lost in between and whichever OwnStations came and went.
             An OwnStation that ends takes with it all that the page showed of it, and one that comes
             later under the same letter begins empty.
             What belongs to one page alone is left out: rows of Rx Frequency older than an
             opening supplies, what Erase took away, waterfall rows with their callsigns, passing
             notices, the outcomes of the page's own requests, the tab chosen and what is being
             typed or scrolled. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-003-013'>
    'An open page shows what a freshly opened one shows, in invented courses'
    {
        subject link : WsjtRustShack::OperatorLink;
        @ForRegressionTests;
        objective { verify 'CL-003-18'; }
    }

    requirement <'CL-051-02'> 'A new build of the BrowserPage taken up' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/ui/page/page.mjs; crates/shack/src/operator_link/page_files.rs; "
                + "crates/shack/src/socket.rs";
        }
        doc /* On a complete opening with a different ClientBuild the BrowserPage MUST reload
             automatically at most once per build per window. It waits through socket loss,
             active operation on a displayed OwnStation, confirmations, pending edits or requests
             and a LogImport or its unread outcome. The operator can request an immediate
             reload. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-103-01'> 'An AppWindow of its own' {
        subject link : WsjtRustShack::OperatorLink;
        doc /* The operator link MUST open the MainWindow of the local BrowserPage as an Edge
             app at the shack's origin, falling back to the default browser. Failure to open
             either is reported without stopping a running shack. The running user's window
             place and maximised state persist in the dataDirectory where possible, with a
             place on screen if the saved one is off screen. */
        @ImplementedIn {
            module = "crates/shack/src/operating_system.rs; "
                + "crates/shack/src/operating_system/app_windows.rs; "
                + "crates/shack/src/operator_link.rs; crates/shack/src/program/shack.rs; "
                + "crates/shack/src/shack.rs; crates/ui/page/page.mjs; "
                + "crates/ui/page/manifest.webmanifest; crates/ui/page/icon_192.png; "
                + "crates/ui/page/icon_512.png";
        }
        @FollowsSource { reference = "W3C Web Application Manifest (display standalone)"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-103-02'> 'One MainWindow, which closes with the program' {
        subject link : WsjtRustShack::OperatorLink;
        doc /* The shack and a second start MUST share one MainWindow per desktop and origin
             where possible. A connected window can survive startup, a late or unresponsive
             one can leave two and a window closed by the operator stays closed until
             requested. The window title identifies the origin and connection state.
             After a confirmed close the shack asks its AppWindows on its own desktop to
             close, including detached StationUIs, allowing a bounded wait before session
             release. A late or blocked window can remain and unsent changes can be lost.
             Browser tabs and other desktops are left alone, as are windows on a refused start
             or callsign restart. */
        @ImplementedIn {
            module = "crates/shack/src/shack.rs; crates/shack/src/program/shack.rs; "
                + "crates/shack/src/operating_system/app_windows.rs; "
                + "crates/shack/src/operator_link.rs; crates/ui/page/page.mjs";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-17'> 'ShackAgent requests carried to the agent link' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link.rs; "
                + "crates/shack/src/operator_link/connection.rs; crates/shack/src/agent_link.rs";
        }
        doc /* The operator link MUST route HTTP requests at exactly MCPEndpoint::path to the
             agent link with the shack's origin, subject to HTTP framing and the endpoint body
             limit. It returns the agent link's status, fields and body with AnswerHeaders. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-012-01'> 'The MCP endpoint' {
        subject link : WsjtRustShack::AgentLink;
        @ImplementedIn {
            module = "crates/shack/src/agent_link.rs; crates/shack/src/operator_link/answers.rs";
        }
        doc /* The agent link MUST serve MCP by POST at MCPEndpoint with one JSON-RPC message
             per request, without sessions, event streams or client credentials. An absent
             Origin or one matching the shack is accepted, a different or repeated Origin
             refused. A query, wrong media type or oversized body is refused.
             ProtocolVersions gives the discovery version and the versions using initialize.
             The modern request needs matching version and method headers, the tool name for a
             call and client capabilities. Both forms offer ping, tools/list and tools/call,
             and accept notifications without an act. */
        require 'CL-012-02' { in :>> link = link; }
        @FollowsSource {
            reference = "Model Context Protocol 2026-07-28, 2025-11-25 and 2025-06-18: base "
                + "protocol, versioning, Streamable HTTP transport, server/discover and "
                + "initialize, and its authorization, which it makes optional; JSON-RPC 2.0";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-012-02'> 'The operator\'s acts as tools' {
        subject link : WsjtRustShack::AgentLink;
        @ImplementedIn {
            module = "crates/shack/src/agent_link.rs; crates/shack/src/agent_link/tools.rs; "
                + "crates/shack/src/operator_link/requests.rs; crates/shack/src/log_import.rs; "
                + "crates/shack/src/program/uis.rs";
        }
        doc /* The agent link MUST offer ToolCatalog through tools/list and accept only the UI's
             acts through tools/call, with the operator's owners, checks and refusals. The
             arrangement operatorOrAgent is not enforced. An operator can still halt an OwnStation
             an agent is working.
             The agent can read one available UI value, including settings regardless of the
             open tab, the radio list or retained events. A missing OwnStation or unavailable
             value gives notFound. An event without occurrences gives an empty list.
             An unknown tool or a supplied arguments value that is not an object gives a
             JSON-RPC error. Invalid fields in an argument object give a tool error. A tool
             returns ToolResult as text and structured content, with isError for status 400 or
             above, including an owner's refusal. */
        @FollowsSource {
            reference = "Model Context Protocol 2026-07-28, 2025-11-25 and 2025-06-18: tools "
                + "(tools/list, tools/call, inputSchema, outputSchema, structuredContent, "
                + "isError, annotations); RFC 4648 section 4";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-003-011'> 'Operator and agent requests at the same OwnStation' {
        subject environment : WsjtRustShack::ShackEnvironment;
        objective {
            verify 'CL-003-08' { subject :>> link = environment.operatorStations; }
            verify 'CL-012-01' { subject :>> link = environment.agentStations; }
            verify 'CL-012-02' { subject :>> link = environment.agentStations; }
            verify 'CL-008-20' { subject :>> shack = environment.shack; }
        }
    }

    verification <'TC-003-012'> 'An interrupted log upload resumed' {
        subject link : WsjtRustShack::OperatorLink;
        objective { verify 'CL-003-13'; }
    }
}
