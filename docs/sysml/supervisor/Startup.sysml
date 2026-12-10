package WstxStartup {
    private import ScalarValues::*;
    private import SI::s;
    private import WstxTerms::Command;
    private import WstxTerms::Answer;
    private import WstxTerms::Failure;
    private import WstxSupervisorPart::Supervisor;
    private import WstxShack::OwnStation;
    private import WstxShack::Backend;
    private import WstxStationCommands::StationReady;
    private import WstxStationCommands::StationRunEnds;
    private import WstxStationCommands::SelectionStatus;
    private import WstxProfileAccess::ConnectionType;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* The start and the end of the StationRun, and the last selection taken up at the
         next start. */

    requirement <'CL-005-09'> 'The StationRun started and ended' {
        subject supervisor : Supervisor;
        in ref ownStation : OwnStation;
        doc /* When the StationRun is started with a profile, the supervisor MUST start
             every function of the station from it before it takes a command, keep each
             available while the StationRun lasts, and end every function in order when the
             process is asked to end; a start it cannot carry out ends with its
             StartupOutcome (StationRun, ProcessCodes).
             Each process the StationRun requires belongs to this StationRun: it is started
             by this start (the first items this start gives, WstxStationAuthority::'CL-005-08',
             or the request of this start named below) and ends with this StationRun
             (StationRunEnds where named, else the end of the StationRun). The table of hashed
             callsigns (WstxMessagePayload::'CL-024-01') starts empty with the StationRun and
             takes no item from this start. The first AutoContext, with its presence
             (WstxStationAuthority::'CL-005-12'), and the
             WantedDial of station start (WstxOperatingSelection::'CL-005-15') are given at
             station start. The coarse setting of StationTime from the rhythm of the band
             (WstxStationClock::'CL-043-04') is started with StationTime. The contests from the
             contest file (WstxStrategySelection::'CL-098-02') are known from this start.
             Each function repairs what it can and reports what it cannot to the supervisor;
             where the next step must act differently, it also marks it on what it gives. The
             supervisor shows each problem a function reports and decides what happens meanwhile:
             for the station's radio, the access of whoever operates it and the time as the
             station monitored says (WstxRequirements::'FR-029'), for the others by their
             views (WstxStationAuthority::'CL-006-07') and the rules below.
             A function the operator may leave unused is started with the others and runs
             until the end. The links to the logging programs run whatever their UDPTargets,
             and a setting that changes the UDPTargets takes effect in them
             (WstxUdpSender::'CL-040-01'). pskSpots runs whatever its switches: a setting that
             switches its feed of who hears the station on or off begins or ends the feed's
             session with the broker (WstxFeedSession::'CL-039-27'), the switches decide
             whether what the feed tells is used (WstxHearingFeed::'CL-039-20'), and its
             ReceptionReports are sent while their switch is on
             (WstxReceptionReports::'CL-039-28').
             The steps of the start follow in their order, and the order counts. A step a
             failure ends takes no later step, so no two of the start's failures meet.
             The arguments are --profile <folder>, followed, in any order, by --shack
             <folder> and --app-window, each at most once, or the arguments of a creation
             (CL-005-11). Any other list of arguments, also none, ends the start with
             invalidRuntimeConfiguration.
             A start makes the start's bootId, a UUID of version 4 in lower case, and asks
             the profile to open the profile (OpenRequest with the folder and the shack's
             folder named); OpenRefused or OpenFailed ends the start with its reason. The
             profile follows
             the shack's folder named by the ProfileFolder that answers the StationRun's
             OpenRequest (WstxProfileDocument::'CL-005-07'), from that answer until the
             StationRun ends.
             When the profile's SavedMemory has come at the open, and before any function
             is given an item, the saved selection is taken up (CL-045-01).
             After the open, the standard output gets the line 'WSTX profile ' followed by the
             profile's id, one space and its display name.
             Then a start of a profile of ConnectionType::'standard' while another station
             runs on the PC, and a start of any profile while a station of a profile of
             ConnectionType::'standard' runs on it, ends with pcInUse
             (WstxRequirements::'FR-022'). A station runs on the PC from the open of its
             profile to the end of its StationRun.
             Web is given its context (WebContext) and Listen; ListenRefused or ListenFailed
             ends the start with its reason.
             Then every function is given its configuration and its records
             (WstxStationAuthority::'CL-005-08'). On a profile of a radio's native connection
             the adapter of that connection is one of them: it is given the profile's intent
             and the shack's FlexShackConfig (NativeAssignment), which has no answer. A
             profile of ConnectionType::'standard' starts no such adapter.
             After the first ControlAssignment the supervisor gives radio control
             DiscoverRadio, with profileSaved the configSaved of the profile's SavedProfile
             (WstxProfileAccess::Profile::configSaved). The start waits for radio control's
             answer to DiscoverRadio (RadioDiscovered or RadioKept) before it serves.
             After a RadioDiscovered the supervisor asks the endpoint list at
             RadioDiscovered::place (ListAudioEndpoints with that place) and saves the control
             (SaveProfile): with the input and the output AudioEndpoint the list names there
             when it
             names exactly one of each, none otherwise and none after a ListFailed, and
             without audio drives (TransmitConfig::levels empty).
             The snapshot the profile answers with gives radio control its next
             ControlAssignment: the discovered control when the profile saved it, the
             control as it was after a SaveRefused or a SaveFailed (the same assignment
             again). Radio control's first attempt waits for that assignment
             (RadioLink::searched).
             After a discovery the profile saved, the error output gets the line 'radio
             discovery: COM<n> (<model>) is this station's radio', with the number of the
             port and RigModel::name of the radio, or 'unknown'. No line is written
             after a SaveRefused or a SaveFailed.
             A RadioKept changes nothing; radio control's first attempt follows without
             another assignment.
             Before the station serves, the supervisor waits until the log has left reading
             (LogReadiness); a log that reports unavailable ends the start with
             logbookUnavailable.
             The station serves (StationRun::served) when these have come: the profile's
             ProfileReadiness, ProfileFolder and its four snapshots, the CountryFileStatus on
             countryFile, Tx control's TransmitStatus and TxLevelStatus, radio control's
             RadioReadiness and RadioStatus, the answer to DiscoverRadio (and, after a
             RadioDiscovered, the profile's answer to its save), the log's LogReadiness with
             ready true, the clock's ClockReadiness, udp's UDPReadiness with ready true,
             pskSpots' FeedStatus, web's Listening, qso's QSOStatus, auto's AutoActivity and
             operatingStrategies' OperatingStrategiesStatus; and the saved selection is taken up.
             With --app-window and an origin on loopback (Listening::origin), the supervisor then
             opens one app window on that origin: it gives the PC's browsers OpenAppWindow
             with AppWindowBrowser::edge, and after the AppWindowFailed that names it,
             OpenAppWindow with defaultBrowser. The browser client in that window is
             WstxOperatingScreen::'CL-103-01', a root of its own, which the window starts as a
             shortcut does. An AppWindowFailed of defaultBrowser gets one line on the error
             output and changes nothing else.
             An outcome other than ready and created ends the process with exit code
             ProcessCodes::refused; the error output gets its line: the outcome's wire name,
             ': selected profile ' and the folder as it was named, its control characters left
             out and cut to its first 240 characters. Without a folder named the line is
             'invalid_runtime_configuration: expected --profile <directory>, --create-profile
             <directory> or --create-native-flex-profile <directory> <rx antenna>'. For
             logbookUnavailable the wire name is followed by ': ', the path of the logbook
             file, ', line ' and LogReadiness::faultLine when the log gives it, and then
             ', selected profile ' and the folder.
             When the process is asked to end, and when a start of a station ends with an
             outcome after web's Listening, the supervisor gives Tx control and radio control
             StationRunEnds, and on a profile of ConnectionType::nativeFlex the adapter of its
             native connection too. Tx control then stops any transmission at once
             (WstxTransmitState::'CL-111-01'), so the waits that follow hold up no stop of the
             transmitter, and nothing is keyed while they last. A start that ends before
             web's Listening gives no function StationRunEnds: none has its configuration
             yet.
             The supervisor then waits for both of these, and the StationRun does not end
             before they have come:
             radio control reports its connection closed (RadioStatus::link off or
             quarantined), or StationRun::closeWaitMs has passed since that StationRunEnds;
             while radio control's link is off already, or before its first RadioStatus,
             nothing is waited for; the release of the radio before its close keeps its own
             bound (WstxCatControl::KeyingRules::closingUnkeyMaxMs), within that wait;
             the log has saved or given up every completed QSO it was handed
             (WstxLogControl::LogSaving::waiting 0, WstxLogbook::'CL-010-04'), and the
             profile has answered every save of a setting or a record the supervisor has
             given it or holds for it: SaveProfile, SaveShack, CreateEntry, UpdateEntry,
             DeleteEntry, ResetFrequencies, ReplaceContestFile, UseShippedContests and
             SaveMemory, the ones it holds given one after another as in serving
             (WstxStationAuthority::'CL-006-07', 'CL-005-13'); before the log's first
             LogSaving nothing is waited for the log, and an UpdateMostWanted or an
             UpdateCountryFile open with the profile is not waited for.
             The supervisor sets these waits no bound of its own. While they last it gives
             web and mcp every view as in serving, LogSaving among them, so that the page
             shows that the log is still saving.
             Then it gives udp and web StationRunEnds, and the StationRun ends.
             An end asked, while the station starts or serves, writes nothing; the process
             then ends with the code Windows's default handler gives it for that event.
             While the station serves, a log that becomes unavailable does not end the
             StationRun; its readiness is given as the view logReadiness. */
        require WstxRequirements::'FR-029' { in :>> ownStation = ownStation; }
        require WstxRequirements::'FR-030' { in :>> backend = ownStation.backend; }
        require WstxRequirements::'FR-031' { in :>> ownStation = ownStation; }
        require WstxReceiveLevel::'CL-006-09' {
            in :>> rxControl = ownStation.backend.rxControl; in :>> backend = ownStation.backend; }
        require WstxLiveReceive::'CL-007-14' {
            in :>> rxControl = ownStation.backend.rxControl; in :>> backend = ownStation.backend; }
        require WstxAlert::'CL-042-04' {
            in :>> ranking = ownStation.backend.operating.ranking;
            in :>> backend = ownStation.backend; }
        require WstxStationClock::'CL-043-01' {
            in :>> clock = ownStation.backend.clock; in :>> backend = ownStation.backend; }
        require WstxStationClock::'CL-043-04' {
            in :>> clock = ownStation.backend.clock; in :>> backend = ownStation.backend; }
        require WstxStationClock::'CL-043-02' {
            in :>> clock = ownStation.backend.clock; in :>> backend = ownStation.backend; }
        require WstxStationClock::'CL-009-05' { in :>> clock = ownStation.backend.clock; }
        require WstxBackendReceive::'CL-003-11' { in :>> backend = ownStation.backend; }
        require WstxMessagePayload::'CL-024-01' {
            in :>> operatingModes = ownStation.backend.operatingModes;
            in :>> backend = ownStation.backend; }
        require WstxHoldTx::'CL-065-01' {
            in :>> qso = ownStation.backend.operating.qso;
            in :>> backend = ownStation.backend; }
        require WstxHoldTx::'CL-010-11' {
            in :>> qso = ownStation.backend.operating.qso;
            in :>> backend = ownStation.backend; }
        require WstxStandardQso::'CL-010-26' {
            in :>> qso = ownStation.backend.operating.qso;
            in :>> backend = ownStation.backend; }
        require WstxSpecialActivities::'CL-024-06' {
            in :>> qso = ownStation.backend.operating.qso;
            in :>> backend = ownStation.backend; }
        require WstxSpecialActivities::'CL-085-03' {
            in :>> qso = ownStation.backend.operating.qso;
            in :>> backend = ownStation.backend; }
        require WstxProfileDocument::'CL-005-01' { in :>> profile = ownStation.backend.profile; }
        require WstxProfileDocument::'CL-005-02' { in :>> profile = ownStation.backend.profile; }
        require WstxProfileDocument::'CL-005-07' { in :>> profile = ownStation.backend.profile; }
        require WstxListener::'CL-003-07' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        require WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = ownStation.backend.supervisor;
            in :>> backend = ownStation.backend; }
        require WstxOperatingSelection::'CL-008-11' {
            in :>> supervisor = ownStation.backend.supervisor;
            in :>> backend = ownStation.backend; }
        require WstxOperatingSelection::'CL-008-18' {
            in :>> supervisor = ownStation.backend.supervisor;
            in :>> backend = ownStation.backend; }
        require WstxOperatingSelection::'CL-008-20' {
            in :>> supervisor = ownStation.backend.supervisor;
            in :>> backend = ownStation.backend; }
        require WstxRadioSetup::'CL-044-15' {
            in :>> radioControl = ownStation.backend.radioControl;
            in :>> backend = ownStation.backend; }
        require WstxEndpoints::'CL-044-07' {
            in :>> endpoints = ownStation.backend.audio.endpoints;
            in :>> backend = ownStation.backend; }
        require 'CL-045-01' {
            in :>> supervisor = ownStation.backend.supervisor;
            in :>> backend = ownStation.backend; }
        require WstxRequirements::'FR-019' { in :>> ownStation = ownStation; }
        require WstxValueOrder::'CL-055-02' {
            in :>> ranking = ownStation.backend.operating.ranking;
            in :>> backend = ownStation.backend; }
        require WstxValueOrder::'CL-039-33' {
            in :>> ranking = ownStation.backend.operating.ranking;
            in :>> backend = ownStation.backend; }
        require WstxTxLevel::'CL-044-12' {
            in :>> txControl = ownStation.backend.txControl; in :>> backend = ownStation.backend; }
        require WstxTransmitState::'CL-111-01' {
            in :>> txControl = ownStation.backend.txControl; in :>> backend = ownStation.backend; }
        require WstxTxLevel::'CL-044-14' {
            in :>> txControl = ownStation.backend.txControl; in :>> backend = ownStation.backend; }
        require WstxLogbook::'CL-010-23' {
            in :>> log = ownStation.backend.log; in :>> backend = ownStation.backend; }
        assume WstxLogbook::'CL-010-04' {
            in :>> log = ownStation.backend.log; in :>> backend = ownStation.backend; }
        require WstxCountryFile::'CL-055-03' { in :>> profile = ownStation.backend.profile; }
        require WstxAutoMode::'CL-039-34' {
            in :>> auto = ownStation.backend.operating.auto; in :>> backend = ownStation.backend; }
        require WstxStrategySelection::'CL-063-03' {
            in :>> operatingStrategies = ownStation.backend.operating.operatingStrategies;
            in :>> backend = ownStation.backend; }
        require WstxStrategySelection::'CL-097-10' {
            in :>> operatingStrategies = ownStation.backend.operating.operatingStrategies;
            in :>> backend = ownStation.backend; }
        require WstxStrategySelection::'CL-098-02' {
            in :>> operatingStrategies = ownStation.backend.operating.operatingStrategies;
            in :>> backend = ownStation.backend; }
        require WstxUdpSender::'CL-040-01' {
            in :>> udp = ownStation.backend.udp; in :>> backend = ownStation.backend; }
        require WstxFeedSession::'CL-039-27' {
            in :>> pskSpots = ownStation.backend.pskSpots; in :>> backend = ownStation.backend; }
        require WstxHearingFeed::'CL-039-20' {
            in :>> pskSpots = ownStation.backend.pskSpots; in :>> backend = ownStation.backend; }
        require WstxReceptionReports::'CL-039-28' {
            in :>> pskSpots = ownStation.backend.pskSpots; in :>> backend = ownStation.backend; }
        require WstxStationAuthority::'CL-005-12' {
            in :>> supervisor = ownStation.backend.supervisor;
            in :>> backend = ownStation.backend; }
        require WstxOperatingSelection::'CL-005-15' {
            in :>> supervisor = ownStation.backend.supervisor;
            in :>> backend = ownStation.backend; }
        require WstxWantedList::'CL-124-03' {
            in :>> ranking = ownStation.backend.operating.ranking;
            in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
        @ImplementedIn { module = "server/src/main.rs"; }
    }

    state def StationRun {
        doc /* is: One run of the station from its start to its end.
               limits: The supervisor is ready on webOperations and mcpOperations in serving
                   (StationReady); there it passes commands, reads, answers and views as
                   CL-006-07 says, whatever else happens. A command or a read reaches it only
                   in serving. In ending it gives web and mcp every view as in serving, and
                   the profile the saves it holds (CL-005-09). A save open when the end is asked
                   is answered before the end; any other command or read open then gets no
                   answer;
                   web ends it at StationRunEnds (WstxListener::'CL-003-07'). A Halt that comes
                   in ending is no exception: Tx control stopped the transmission at the
                   StationRunEnds that began ending (WstxTransmitState::'CL-111-01'). What the start
                   gives the functions on the way, and what it writes, are rules of
                   CL-005-09. Every other event in a state with no transition for it leaves
                   the state as it is. */
        @BuildStatus { build = ImplementationStatus::partial; }
        ref part supervisor : Supervisor;
        attribute startDone : Boolean := false {
            doc /* True when everything CL-005-09 names before the station serves has come.
                 It becomes true once and stays true. */ }
        attribute startRefused : Boolean := false {
            doc /* True when a step of a start of a station ends it with an outcome other than
                 ready. It becomes true once and stays true. */ }
        attribute creating : Boolean := false {
            doc /* True for the StationRun of a creation: --create-profile or
                 --create-native-flex-profile. */ }
        attribute creationEnded : Boolean := false {
            doc /* True when a creation has ended: the profile has answered it (ProfileCreated,
                 or OpenRefused or OpenFailed to a CreateRequest), its arguments ended it with
                 invalidRuntimeConfiguration, or the end is asked during one. It becomes true
                 once and stays true. */ }
        attribute endIsAsked : Boolean := false {
            doc /* True from the moment the process is asked to end: an interrupt or the
                 close of its console, a logoff or a shutdown of Windows. It becomes true once
                 and stays true. */ }
        attribute listening : Boolean := false {
            doc /* True from web's Listening in a start (CL-005-09), after which every
                 function is given its configuration. It becomes true once and stays
                 true. */ }
        attribute nativeProfile : Boolean {
            doc /* True on a profile of ConnectionType::nativeFlex, whose start gives the
                 adapter of its native connection NativeAssignment. */ }
        attribute radioClosed : Boolean := false {
            doc /* False until StationRunEnds is given to radio control; true from then while
                 radio control's link is off or quarantined, or no RadioStatus has come, and
                 from the first RadioStatus after it whose link is off or quarantined. */ }
        attribute closeWaitMs : Integer = 2000 {
            doc /* The longest wait in ending for radio control's close (CL-005-09), counted
                 from the StationRunEnds given to it. */ }
        attribute logSaved : Boolean {
            doc /* True while the log's last LogSaving gives waiting 0, and before its first
                 LogSaving. */ }
        attribute savesAnswered : Boolean {
            doc /* True while the profile has answered every save of a setting or a record the
                 supervisor has given it, and the supervisor holds none to give
                 (CL-005-09). */ }

        entry; then running;
        state running {
            doc /* Groups starting and serving; it has no meaning of its own. */
            entry; then starting;
            state starting;
            state serving;

            transition served first starting accept when startDone
                do action {
                    send new StationReady(ready = true) via supervisor.webOperations;
                    send new StationReady(ready = true) via supervisor.mcpOperations;
                    send new SelectionStatus() via supervisor.webOperations;
                    send new SelectionStatus() via supervisor.mcpOperations;
                }
                then serving;
        }
        state ending {
            doc /* Groups closingRadio and saving; it has no meaning of its own. */
            entry; then closingRadio;
            state closingRadio {
                doc /* Until radio control reports its connection closed, off after
                     RadioClosed and quarantined after CloseFailed, or closeWaitMs has
                     passed. */ }
            state saving {
                doc /* Until the log has saved or given up every completed QSO and the
                     profile has answered every save (CL-005-09). */ }

            transition closed first closingRadio accept when radioClosed then saving;
            transition closeWaitEnded first closingRadio accept after (closeWaitMs / 1000) [s]
                then saving {
                doc /* Radio control has not reported its connection closed; the end goes on
                     all the same. */
                @BuildStatus { build = ImplementationStatus::target; }
                }
        }
        state ended { doc /* It has no way out: the StationRun ends. */ }

        transition startEndedEarly first running.starting
            accept when startRefused and not listening then ended {
            doc /* No function has an item of this start: none is given StationRunEnds. */ }
        transition startEnded first running.starting accept when startRefused and listening
            do action {
                send new StationRunEnds() via supervisor.txControl;
                send new StationRunEnds() via supervisor.control;
                if nativeProfile { send new StationRunEnds() via supervisor.native; }
            }
            then ending;
        transition created first running.starting accept when creationEnded then ended {
            doc /* A creation starts no function, so it gives no StationRunEnds. */ }
        transition endAskedEarly first running
            accept when endIsAsked and not creating and not listening then ended {
            doc /* No function has an item of this start: none is given StationRunEnds. */ }
        transition endAsked first running accept when endIsAsked and not creating and listening
            do action {
                send new StationReady(ready = false) via supervisor.webOperations;
                send new StationReady(ready = false) via supervisor.mcpOperations;
                send new StationRunEnds() via supervisor.txControl;
                send new StationRunEnds() via supervisor.control;
                if nativeProfile { send new StationRunEnds() via supervisor.native; }
            }
            then ending;
        transition saved first ending.saving accept when logSaved and savesAnswered
            do action {
                send new StationRunEnds() via supervisor.udp;
                send new StationRunEnds() via supervisor.web;
            }
            then ended {
            @BuildStatus { build = ImplementationStatus::partial; }
            }
    }

    item def OpenAppWindow :> Command {
        doc /* Open one window of a browser of the PC on the station's origin (CL-005-09).
             Answered by AppWindowOpened or AppWindowFailed. */
        attribute origin : String { doc /* WstxWebControl::Listening::origin. */ }
        attribute browser : AppWindowBrowser;
        @BuildStatus { build = ImplementationStatus::target; }
    }
    enum def AppWindowBrowser {
        doc /* The browser of the PC that opens the window.
             edge: Microsoft Edge, started as msedge --app=<origin>: a window of its own
             without tabs, address bar or toolbars.
             defaultBrowser: the PC's default browser, given the origin to open. */
        enum edge;
        enum defaultBrowser;
    }
    item def AppWindowOpened :> Answer {
        doc /* The browser was started on the origin. */
        ref item request : OpenAppWindow { doc /* The OpenAppWindow it answers. */ }
        @BuildStatus { build = ImplementationStatus::target; }
    }
    item def AppWindowFailed :> Failure {
        doc /* The browser could not be started. Nothing has opened. */
        ref item request : OpenAppWindow { doc /* The OpenAppWindow it answers. */ }
        @BuildStatus { build = ImplementationStatus::target; }
    }
    port def AppWindowPort {
        doc /* Written from the supervisor's side; the PC's browsers use the conjugate. One
             OpenAppWindow is open at a time. */
        out item open : OpenAppWindow;
        in item opened : AppWindowOpened;
        in item failed : AppWindowFailed;
    }
    interface def AppWindowLink {
        doc /* The supervisor and the browsers of the PC it runs on. */
        end supervisor : AppWindowPort;
        end browsers : ~AppWindowPort;
    }

    attribute def ProcessCodes {
        doc /* The exit codes of the station's process. */
        attribute created : Integer = 0;
        attribute refused : Integer = 1 {
            doc /* The exit code of every outcome other than ready and created. */ }
    }

    enum def StartupOutcome {
        doc /* How a start or a creation ends.
             ready: the station runs with the profile.
             created: the profile is made.
             invalidRuntimeConfiguration: the arguments of the process are not ones the
             station takes; also the profile's and web's refusal of the same name.
             resourceUnavailable, invalidProfile, unsupportedSchema,
             unsupportedConnectionType, profileInUse: the profile's refusal or failure
             (OpenRefusalReason, OpenFailureReason); resourceUnavailable also web's.
             endpointInUse: another process listens where the profile says.
             pcInUse: another station runs on the PC, and its profile or the one started is of
             ConnectionType::'standard' (WstxRequirements::'FR-022').
             logbookUnavailable: WstxLogControl::LogReadiness reports unavailable: the logbook
             file is not as the log writes it, or the log cannot read it at station start
             after its tries (WstxLogbook::'CL-010-23'). The program does not start, and no
             kind of fault is told apart. */
        enum ready;
        enum created;
        enum invalidRuntimeConfiguration;
        enum resourceUnavailable;
        enum invalidProfile;
        enum unsupportedSchema;
        enum unsupportedConnectionType;
        enum profileInUse;
        enum endpointInUse;
        enum pcInUse;
        enum logbookUnavailable;
    }

    verification <'TC-005-004'> 'The start and the end of the StationRun' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def DiscoveryAnswer { enum kept; enum discoveredOne; enum discoveredNotOne; }
        enum def AppWindow { enum none; enum loopback { doc /* Needs --app-window. */ } }
        in connectionType : ConnectionType default ConnectionType::'standard' {
            ref varies :> supervisor.profile.saved.document.config.native; }
        in discovery : DiscoveryAnswer default DiscoveryAnswer::kept {
            ref varies :> supervisor.control.discovered;
            ref variesToo :> supervisor.audioEndpoints.audioEndpointList; }
        in radioLinked : Boolean default true {
            ref varies :> supervisor.control.status.link; }
        in shack : Boolean default false {
            ref varies :> supervisor.profile.open.shackFolder; }
        in appWindow : AppWindow default AppWindow::none {
            ref varies :> supervisor.web.listening.origin; }
        in configSaved : Boolean default true {
            ref varies :> supervisor.profile.saved.document.configSaved; }
        in logWaiting : Boolean default false {
            doc /* true: the log has a completed QSO to save when the end is asked. */
            ref varies :> supervisor.log.saving.waiting; }
        in saveOpen : Boolean default false {
            doc /* true: a save of a setting is open with the profile when the end is
                 asked. */
            ref varies :> supervisor.profile.save; }
        objective { verify 'CL-005-09'; }
    }

    requirement <'CL-005-11'> 'A profile created' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* The supervisor MUST make a new profile when it is started to create one, and end
             with created or with the profile's refusal or failure (StationRun, StartupOutcome,
             ProcessCodes).
             A creation, --create-profile <folder> or --create-native-flex-profile <folder>
             <receive antenna>, asks the profile to make the profile (CreateRequest) and ends
             with created, or with the profile's refusal or failure (OpenRefused::reason,
             OpenFailed::reason). An antenna that is not valid Unicode ends it with
             invalidRuntimeConfiguration. A creation starts no function.
             created ends the process with exit code ProcessCodes::created; a refused
             creation ends as a refused start does (CL-005-09: ProcessCodes::refused and its
             line on the error output). */
        require WstxProfileDocument::'CL-005-05' { in :>> profile = backend.profile; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-005-009'> 'A profile made by the StationRun of a creation' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def CreationKind { enum createProfile; enum createNativeProfile; }
        in launch : CreationKind default CreationKind::createProfile {
            ref varies :> supervisor.profile.make; }
        objective { verify 'CL-005-11'; }
    }

    verification <'TC-005-008'>
        'Every real function up before the station serves and closed before it ends' {
        subject ownStation : OwnStation;
        @CaseLevel { level = 3; }
        in connectionType : ConnectionType default ConnectionType::'standard' {
            ref varies :> ownStation.backend.supervisor.profile.saved.document.config.native; }
        objective { verify 'CL-005-09'; }
    }

    requirement <'CL-045-01'> 'The last selection taken up at the next start' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* The supervisor MUST save every selection it carries out and every dial it takes
             as the selection, and take the latest one up at the next station start, as WSJT-X
             starts on the band, OperatingMode and dial frequency of its last session.
             Every selection carried out (WstxOperatingSelection::'CL-008-07') and every dial
             taken as the selection (WstxOperatingSelection::'CL-008-18') becomes
             SupervisorRecords::lastSelection, its OperatingMode, band and dial frequency, and
             goes to the profile as SaveMemory (WstxStationAuthority::'CL-005-13').
             A SaveMemory the profile could not save leaves the record as it was; the
             selection stands.
             At the open, when the profile's SavedMemory has come and before any function
             is given an item, the OperatingMode is that of the saved selection, and its
             band is selected at its saved dial frequency when that is a working frequency of
             the OperatingMode on the band, else at its first working frequency for that
             OperatingMode (WstxOperatingSelection::BandFrequency). Without a saved selection,
             or with a band that has no working frequency for the OperatingMode, the
             OperatingMode is StartSelection::defaultOperatingMode and no band is selected.
             A saved band is let go when the first RadioStatus radio control gives
             (WstxCatControl::'CL-008-04') names transmit ranges that contain no frequency of it;
             until then it stands.
             Taking it up counts no operating revision and is no SelectOperatingMode or
             SelectBand; nothing is keyed. The WantedDial of station start (WstxOperatingSelection::
             'CL-005-15') takes it to the radio, on a profile of a radio's native connection a
             TuneRadio once the adapter first reports it ready in the StationRun
             (WstxFlexControl::SessionStatus::ready, as WstxFlexSession::'CL-013-01' gives it).
             The selection is pending until that request is answered: the DialHeld,
             DialFailed or DialRefused that names that WantedDial, or the RadioTuned,
             TuneRefused or TuneFailed that names that TuneRadio
             (WstxOperatingSelection::Selection).
             Saving and taking up are one course over two StationRuns; the selection does not
             wait for the saving. */
        require WstxStationAuthority::'CL-005-13' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxOperatingSelection::'CL-008-07' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxOperatingSelection::'CL-008-18' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxOperatingSelection::'CL-005-15' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        require WstxFlexSession::'CL-013-07' { in :>> adapter = backend.flexAdapter; }
        assume WstxCatControl::'CL-008-04' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume WstxFlexSession::'CL-013-01' { in :>> adapter = backend.flexAdapter; }
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: the band and OperatingMode of the last "
                + "session at the start, also where the radio's dial gave them "
                + "(OperatingFrequency.cpp, DialFreq in widgets/mainwindow_settings.cpp)";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def StartSelection {
        doc /* What is selected at the first start: the default OperatingMode. */
        attribute defaultOperatingMode : OperatingMode = OperatingMode::ft8 {
            doc /* The OperatingMode without a saved selection. */ }
    }

    verification <'TC-045-001'> 'The last selection saved and taken up' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def RememberTrigger {
            enum stationStart;
            enum selectionCarriedOut;
            enum dialTaken { doc /* Needs no saved selection, so that no band is selected. */ }
        }
        in saved : Boolean default true {
            ref varies :> supervisor.profile.memory.memory.station.lastSelection; }
        in connectionType : ConnectionType default ConnectionType::'standard' {
            ref varies :> supervisor.profile.saved.document.config.native; }
        in trigger : RememberTrigger default RememberTrigger::stationStart {
            ref varies :> supervisor.webOperations.selectBand;
            ref variesToo :> supervisor.control.status.facts; }
        in savedOutsideRanges : Boolean default false {
            ref varies :> supervisor.control.status.txRanges; }
        objective { verify 'CL-045-01'; }
    }
}
