package WstxRequirements {
    private import ScalarValues::*;
    private import WstxShack::Shack;
    private import WstxShack::OwnStation;
    private import WstxShack::Backend;
    private import WstxProfileAccess::ConnectionType;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;

    doc /* What the shack is required to do where no single part keeps the promise: roots of
         its processes and processes of the StationRun. Each names the part that acts as its
         subject, and the processes it requires or assumes, with what joins them. */

    attribute def BehaviorBaseline {
        doc /* The WSJT-X release the product follows wherever it copies WSJT-X: the decoder,
             the protocol, the ReceptionReports to PSK Reporter and every other behaviour that a
             mark of the model names at it. */
        attribute suite : String = "WSJT-X";
        attribute release : String = "v3.3.0-beta4";
        attribute sourceCommit : String = "0f7d5928449ec747c3d1f6da1306f8c94404c3a9";
    }

    requirement <'FR-022'> 'Stations side by side on one PC' {
        subject shack : Shack;
        doc /* When the program of a station is started with its profile, the shack MUST run
             that station beside the others on one PC, up to six independent stations, each a
             slice of the shack's one FlexRadio, with its own origin
             (WstxWebControl::Listening), browser window, name and profile, and all sharing the
             settings and files of the shack's folder (WstxProfileDocument::ShackFolder), until
             that station's program ends.
             The stations are reached under one host name and with one certificate, each on a
             port of its own (WstxListener::'CL-003-07').
             A station of a radio through a SoundDevice
             (WstxProfileAccess::ConnectionType::'standard') runs alone on its PC: its start
             while another station runs there, and the start of any station while it runs,
             are refused (WstxStartup::'CL-005-09', WstxStartup::StartupOutcome::pcInUse). So
             the shack's stations are one station of a radio through a SoundDevice, or slices
             of one FlexRadio.
             The start of a station's program starts that station's StationRun
             (WstxStartup::'CL-005-09') with its own profile, and the StationRun ends when that
             station's program ends.
             A station that ends, however it ends, leaves the other stations serving; from its
             end on it holds no lock of the shack's folder, no lock of its profile and no
             device of its radio, and it can be started again.
             Nothing counts the stations of a PC: a seventh slice starts as the others do. */
        require WstxStartup::'CL-005-09' {
            in :>> supervisor = shack.ownStations.backend.supervisor;
            in :>> ownStation = shack.ownStations; }
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: main.cpp, --rig-name: every instance with a "
                + "rig name of its own starts, and nothing counts the instances";
        }
        @DiffersFromSource {
            what = "WSJT-X at BehaviorBaseline starts every instance with a rig name of its own, "
                + "whatever radio it uses (main.cpp, --rig-name); the shack runs several "
                + "stations only as slices of a FlexRadio, and a station of a radio through a "
                + "SoundDevice runs alone on its PC ('FR-022')";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-000-003'> 'Up to six stations side by side' {
        subject shack : Shack;
        @CaseLevel { level = 4; }
        enum def SecondStation {
            enum slice {
                doc /* Two profiles of ConnectionType::nativeFlex on one FlexRadio with two
                     free slices. The failure it shows: one station's session taking the
                     slice or the DAX channel of the other (WstxFlexSession::'CL-013-01'). */ }
            enum soundDevice {
                doc /* A profile of ConnectionType::'standard' started while a slice's station
                     runs. The failure it shows: it starts beside the slice instead of ending
                     with WstxStartup::StartupOutcome::pcInUse. */ }
        }
        enum def StationEnd {
            enum none;
            enum oneEnds {
                doc /* The failure it shows: the station that ended still holding a lock of
                     the shack's folder, of its profile or a device of its radio, so that
                     another station waits on it or it cannot be started again. */ }
        }
        in second : SecondStation default SecondStation::slice {
            ref varies
                :> shack.ownStations.backend.supervisor.profile.saved.document.config.native; }
        in stationEnd : StationEnd default StationEnd::none {
            ref varies :> shack.ownStations.backend.supervisor.txControl.stationRunEnds; }
        objective { verify 'FR-022'; }
    }

    requirement <'FR-029'> 'The station monitored' {
        subject ownStation : OwnStation;
        doc /* The station MUST show the operator each problem that a thing it needs to serve
             (its radio, the access of whoever operates it, the time) reports and cannot
             repair, until the problem is gone, and meanwhile release the radio when the radio
             is lost and transmit nothing while the radio is not as set.
             It applies from the first moment of serving to the last
             (WstxStartup::StationRun::serving).
             It shows each status as the process that gives it for this station last gave it.
             The radio: on a profile that controls it by CAT, radio control's RadioReadiness
             (WstxCatControl::'CL-009-09') and its RadioStatus while the link is quarantined
             (WstxCatControl::'CL-008-04'); on a profile of a radio's native connection, the
             Flex adapter's SessionStatus (WstxFlexSession::'CL-013-01'); the AudioStatus of
             the capture (WstxInputAudioEndpoint::'CL-008-08'); the level of its receive audio
             (WstxReceiveLevel::'CL-006-09') while it lies outside WstxLowerPanel::LevelMarks;
             the TransmitStatus and an SWR fault (WstxTransmitState::'CL-111-01',
             WstxTxLevel::'CL-044-14'). The access: the page's link, from its loss until the
             page has a link again (WstxOperatingScreen::'CL-003-04'). The time: the
             ClockReadiness of StationTime (WstxStationClock::'CL-043-01'), the warning of the
             latest ClockQuality (WstxStationClock::'CL-009-05') and the DecodedMessages of a
             period that came too late to act on in the next period, from a view so marked until
             the view of the next period decoded in time (WstxLiveReceive::'CL-007-14').
             Each problem is an entry of the error field (WstxLowerPanel::'CL-037-02') while
             its status applies.
             Meanwhile Tx control stops a transmission under way and releases the radio when
             radio control's RadioReadiness does not report ready, and keys nothing while it
             does not, the radio not as set (settingsNotAsSet) among its reasons
             (WstxTransmitState::'CL-111-01').
             The connection to the radio, its CAT link and its two AudioEndpoints or the
             session of the Flex adapter, recovers by itself or halts the station. A link, an
             AudioEndpoint or a session that goes missing is tried again by its part with a
             growing wait and without end, and halts nothing: meanwhile nothing is transmitted
             and the reason shows, and the station carries on by itself when it is back
             (WstxCatControl::'CL-008-04', WstxInputAudioEndpoint::'CL-008-08',
             WstxPlayback::'CL-009-14', WstxFlexSession::'CL-013-01'). An error that trying
             again cannot cure halts the station: a key or a release the radio does not
             confirm, a held setting not set back or a port that did not close, on a profile
             that keys the radio over CAT (WstxCatControl::'CL-009-09'), an AudioEndpoint that
             refuses the format or gives samples that are no numbers, a FlexRadio of another API
             version, an antenna it does not have, or lines it sends that the station cannot
             read (WstxFlexSession::'CL-013-01'). A fault of the transmitter, an SWR at the fault
             level (WstxTxLevel::'CL-044-14'), halts the station too.
             The halt (TransmitStatus::faultMode, WstxTransmitState::'CL-111-01') stops the
             transmission under way and keys nothing but the Tune tone that tries to end it,
             switches AutoOperation off (WstxAutoMode::'CL-081-01'), and shows its reason; receiving
             goes on where its input is not the cause. It lasts while one of its causes applies, and
             each cause ends by its own act: an error of radio control, of an AudioEndpoint or of
             the Flex adapter's session by a Tune or a save of a COM, radio or sound setting, each
             of which tries again (WstxStationAuthority::'CL-006-07'); a port that did not close,
             the one exception to these, only by a new start of the program
             (WstxCatControl::'CL-009-09'); an SWR fault, which is not gone by itself, only by a
             Tune tone that runs clean (WstxTxLevel::'CL-044-21'). No output AudioEndpoint named is
             no fault and no halt. A loss of the access or of the time ends no transmission under
             way. */
        assume WstxCatControl::'CL-009-09' {
            in :>> radioControl = ownStation.backend.radioControl;
            in :>> backend = ownStation.backend; }
        assume WstxCatControl::'CL-008-04' {
            in :>> radioControl = ownStation.backend.radioControl;
            in :>> backend = ownStation.backend; }
        assume WstxFlexSession::'CL-013-01' { in :>> adapter = ownStation.backend.flexAdapter; }
        assume WstxInputAudioEndpoint::'CL-008-08' {
            in :>> capture = ownStation.backend.audio.capture;
            in :>> backend = ownStation.backend; }
        assume WstxPlayback::'CL-009-14' {
            in :>> output = ownStation.backend.audio.output;
            in :>> backend = ownStation.backend; }
        assume WstxAutoMode::'CL-081-01' {
            in :>> auto = ownStation.backend.operating.auto;
            in :>> backend = ownStation.backend; }
        assume WstxOperatingScreen::'CL-003-04' {
            in :>> browser = ownStation.frontend.browsers; in :>> ownStation = ownStation; }
        assume WstxStationClock::'CL-009-05' { in :>> clock = ownStation.backend.clock; }
        assume WstxReceiveLevel::'CL-006-09' {
            in :>> rxControl = ownStation.backend.rxControl; in :>> backend = ownStation.backend; }
        assume WstxLiveReceive::'CL-007-14' {
            in :>> rxControl = ownStation.backend.rxControl; in :>> backend = ownStation.backend; }
        assume WstxTransmitState::'CL-111-01' {
            in :>> txControl = ownStation.backend.txControl; in :>> backend = ownStation.backend; }
        assume WstxTxLevel::'CL-044-14' {
            in :>> txControl = ownStation.backend.txControl; in :>> backend = ownStation.backend; }
        assume WstxTxLevel::'CL-044-21' {
            in :>> txControl = ownStation.backend.txControl; in :>> backend = ownStation.backend; }
        assume WstxStationClock::'CL-043-01' {
            in :>> clock = ownStation.backend.clock; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-000-004'> 'A problem of what the station needs shown until it is gone' {
        subject ownStation : OwnStation;
        @CaseLevel { level = 3; }
        enum def LostAt {
            enum receiving;
            enum transmitting {
                doc /* Needs a QSO on the air and a loss of the access or of the time. */ }
        }
        in lostAt : LostAt default LostAt::receiving {
            ref varies :> ownStation.backend.txControl.qso; }
        objective { verify 'FR-029'; }
    }

    requirement <'FR-030'> 'The radio connected' {
        subject backend : Backend;
        doc /* The backend MUST keep the station's radio connected and set as the station asks
             while it runs, by CAT with its SoundDevice or as a FlexRadio, report at every
             moment whether it is ready, and connect again by itself after a loss; when the
             radio's serial port did not close, it makes no further attempt and reports that
             the station must be started again.
             On a profile of the connection through a SoundDevice radio control controls the radio
             by CAT:
             its connection (WstxCatControl::'CL-008-04'), its readiness for Tx control
             (WstxCatControl::'CL-009-09') and the settings it keeps on it
             (WstxRadioSetup::'CL-044-10') start with the ControlAssignment of station start
             and end with the StationRun's StationRunEnds.
             Its SoundDevice is the capture and the output of audio, which keep the input and
             the output AudioEndpoint of the AudioContext the station gives open while it runs, and
             take up a changed one (WstxInputAudioEndpoint::'CL-008-08', WstxPlayback::'CL-009-14').
             On a profile of a radio's native connection the Flex adapter's session
             (WstxFlexSession::'CL-013-01') controls the radio: the NativeAssignment of station
             start starts it, the StationRunEnds of the StationRun ends it.
             Each of them takes the ControlAssignment and the AudioContext that the supervisor
             gives for this station at each change (WstxStationAuthority::'CL-005-08'), and
             radio control the WantedDial (WstxOperatingSelection::'CL-005-15'). */
        require WstxCatControl::'CL-008-04' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxCatControl::'CL-009-09' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxRadioSetup::'CL-044-10' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxInputAudioEndpoint::'CL-008-08' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        require WstxPlayback::'CL-009-14' {
            in :>> output = backend.audio.output; in :>> backend = backend; }
        require WstxFlexSession::'CL-013-01' { in :>> adapter = backend.flexAdapter; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-000-005'> 'The radio connected, lost and connected again' {
        subject backend : Backend;
        @CaseLevel { level = 3; }
        in connectionType : ConnectionType default ConnectionType::'standard' {
            ref varies :> backend.supervisor.profile.saved.document.config.native; }
        objective { verify 'FR-030'; }
    }

    requirement <'FR-031'> 'The access held' {
        subject ownStation : OwnStation;
        doc /* The station MUST keep the link of whoever operates it, the browser's or MCP in
             its place, report whether one is present, and take a new link by itself after a
             loss.
             It applies from the first moment of serving to the last
             (WstxStartup::StationRun::serving).
             The browser's link is a socket of this station's listener
             (WstxListener::'CL-003-02'), which the browser window's link opens, and opens
             again by itself after a loss (WstxOperatingScreen::'CL-003-04'); no socket ends for
             its age, so the browser stays linked through an evening of operation; an agent's link
             is each request of the agent that the MCP endpoint answers
             (WstxMcpEndpoint::'CL-012-01').
             Whether one is present is web's BrowserPresence of the sockets of this station's
             listener (WstxListener::'CL-003-14'), which each socket opened or lost changes,
             and the supervisor's AutoContext::present (WstxStationAuthority::'CL-005-12'),
             which counts an active agent too. */
        require WstxListener::'CL-003-14' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        assume WstxStationAuthority::'CL-005-12' {
            in :>> supervisor = ownStation.backend.supervisor;
            in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-000-006'> 'Whoever operates the station linked' {
        subject ownStation : OwnStation;
        @CaseLevel { level = 3; }
        enum def Operator { enum browser; enum agent; }
        in who : Operator default Operator::browser {
            ref varies :> ownStation.backend.supervisor.web.presence;
            ref variesToo :> ownStation.backend.supervisor.mcpOperations.agentActive; }
        objective { verify 'FR-031'; }
    }

    requirement <'FR-019'> 'The station presented to whoever operates it' {
        subject ownStation : OwnStation;
        doc /* The station MUST present itself to the operator in a browser, and to an agent
             through MCP in his place, and take their requests.
             It applies while the station serves. To the operator it is presented on the page's
             link, and after a loss it comes back when the page has a link again
             (WstxOperatingScreen::'CL-003-04'); an agent's link is each of its requests.
             Web serves the page (WstxListener::'CL-003-16'). Each request of the page goes by
             web's carriage (WstxListener::'CL-003-08'), each request of an agent by web's
             carriage to mcp (WstxListener::'CL-003-17') and mcp's tools
             (WstxMcpTools::'CL-012-02'), and the supervisor, which checks commands one after
             the other (WstxStationAuthority::'CL-006-07'), answers each on the link it came by.
             WstxOperatingScreen::'CL-103-01' is the window the page runs in, a root of its own;
             the page's processes, from a window's load to its close, are
             WstxOperatingScreen::'CL-010-16' and what it starts. */
        assume WstxOperatingScreen::'CL-003-04' {
            in :>> browser = ownStation.frontend.browsers; in :>> ownStation = ownStation; }
        require WstxListener::'CL-003-08' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        require WstxListener::'CL-003-16' { in :>> web = ownStation.backend.web; }
        require WstxListener::'CL-003-17' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-000-002'> 'The station presented to the operator and to an agent' {
        subject ownStation : OwnStation;
        @CaseLevel { level = 3; }
        enum def Operator {
            enum browser;
            enum agent {
                doc /* Needs an agent's QSO command (a CallStation through mcp's tools). The
                     failure it shows: an agent's request that does not reach the supervisor
                     through mcp's tools, or whose answer does not come back on the agent's
                     link. */ }
        }
        in who : Operator default Operator::browser {
            ref varies :> ownStation.backend.supervisor.webOperations;
            ref variesToo :> ownStation.backend.supervisor.mcpOperations; }
        objective { verify 'FR-019'; }
    }

    requirement <'FR-028'> 'QSOs operated' {
        subject backend : Backend;
        doc /* When whoever operates the station gives a QSO's commands, the backend MUST
             carry the QSO on, message by message, until it is QSOCompleted
             (WstxQsoControl::QSOCompleted) and the log has answered it.
             Whoever operates is the operator at the page, an agent through MCP or AutoOperation,
             one at a time (WstxStationAuthority::'CL-119-09'); all three operate the same QSO
             with the operator's commands, of which AutoOperation gives a part and no Tune
             (WstxTargetChoice::'CL-119-08').
             Each command of a QSO is handed to qso's entry
             (WstxStandardQso::'CL-010-27'), which answers it with the answer that names it:
             the page's and an agent's through the supervisor, which checks commands one after
             the other (WstxStationAuthority::'CL-006-07'), AutoOperation's straight from
             AutoOperation.
             qso hands the log its completed QSO and waits for the log's answer to that
             QSO (WstxStandardQso::'CL-085-02', WstxLogbook::'CL-010-04'); that answer ends
             the QSO's course.
             The QSO's messages and its LogRecord are of that QSO (its qsoId). */
        require WstxStandardQso::'CL-010-27' {
            in :>> qso = backend.operating.qso;
            in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-000-001'> 'A QSO carried on and logged' {
        subject backend : Backend;
        @CaseLevel { level = 3; }
        enum def Operator {
            enum throughTheSupervisor {
                doc /* The operator at the page or an agent through MCP: both give their
                     commands through the supervisor, which checks them one after the other
                     (WstxStationAuthority::'CL-006-07') and hands the same command to the
                     QSO. */ }
            enum autoOperation {
                doc /* Needs AutoOperation switched on under the active OperatingStrategy (a
                     SwitchAutoOperation of the kind switchOn through the supervisor) and a
                     station it can call. */ }
        }
        in who : Operator default Operator::throughTheSupervisor {
            ref varies :> backend.supervisor.webOperations;
            ref variesToo :> backend.supervisor.mcpOperations;
            ref variesAlso :> backend.operating.auto.qso; }
        objective { verify 'FR-028'; }
    }

    requirement <'FR-032'> 'AutoOperation operates the station' {
        subject backend : Backend;
        doc /* When the operator or an agent switches AutoOperation on under any
             OperatingStrategy, the backend MUST call the stations ranking puts first, or
             transmit CQ, one QSO after another, and leave a station by the OperatingStrategy's
             rules, until AutoOperation goes off with its reason.
             The operator's or an agent's SwitchAutoOperation of the kind switchOn reaches
             AutoOperation through the supervisor, which checks commands one after the other
             (WstxStationAuthority::'CL-006-07'), hands it to WstxAutoMode::'CL-039-22', which
             carries it out, and answers it with the AutoActivity that names that switch.
             This run of AutoOperation ends at the first AutoActivity after that switchOn that
             says stopped, with its OffReason (WstxAutoMode::'CL-081-01').
             The processes of AutoOperation it requires run from the switchOn that turned
             AutoOperation on to the off that ends this run of AutoOperation.
             AutoOperation gives the QSO the commands whoever operates the station gives, each
             against the QSO's revision (WstxTargetChoice::'CL-119-08'), and reads the
             QSO's status (WstxStandardQso::'CL-010-26'). */
        require WstxAutoMode::'CL-039-22' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        assume WstxAutoMode::'CL-081-01' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxTargetChoice::'CL-039-05' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxTargetChoice::'CL-098-08' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxCqWhenIdle::'CL-097-08' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxCqWhenIdle::'CL-097-11' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxLeave::'CL-097-04' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxLeave::'CL-097-06' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxAutoTxOffset::'CL-097-05' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxAutoTxOffset::'CL-097-13' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-000-007'> 'AutoOperation works stations one after another' {
        subject backend : Backend;
        @CaseLevel { level = 3; }
        enum def AutoOperationCourse {
            enum callRanked;
            enum startCQ {
                doc /* Needs the OperatingStrategy's CQ when idle on and AutoKeys::cqWaitPeriods
                     lists with nothing to call. The failure it shows: AutoOperation's CQ
                     stopped by the QSO's repetition limit (WstxQsoTransmit::'CL-039-06') before
                     AutoKeys::cqCalls CQs without an answer, or an OtherStation that calls
                     OwnStation, which AutoOperation replies to from the CQ that qso does not
                     prepare. */ }

        }
        enum def OperatingStrategyClass {
            enum noContest;
            enum contest {
                doc /* Needs a contest in force. The failure it shows: AutoOperation operating
                     under the contest on a list ranking did not rank for it, or a QSO without
                     the contest's QSOExchange: the shares of one selection taken at different
                     moments (WstxStrategySelection::'CL-097-10'). */ }
        }
        in course : AutoOperationCourse default AutoOperationCourse::callRanked {
            ref varies :> backend.operating.auto.rules; }
        in operatingStrategyClass : OperatingStrategyClass
            default OperatingStrategyClass::noContest {
            ref varies :> backend.operating.auto.rules; }
        objective { verify 'FR-032'; }
    }

    requirement <'FR-033'> 'A setting changed and taking effect' {
        subject ownStation : OwnStation;
        in ref shack : Shack;
        doc /* When the operator or an agent saves a setting, selects a band, an OperatingMode,
             an OperatingStrategy or a contest, or asks for a file a setting loads, and when
             the station takes its radio's dial as the selection, the station MUST have every
             part work with it, at every station of the shack for a shared one, and save the
             setting and the file; a selection of an OperatingStrategy or a contest is held
             until the station stops and is not saved (WstxStrategySelection::'CL-063-03').
             A selection of the band or the OperatingMode, and the dial of this station's radio
             taken as the selection while no band is selected
             (WstxOperatingSelection::'CL-008-18'), are settings changed: the latest of them is
             saved and taken up at the next start (WstxStartup::'CL-045-01').
             Finding the audio drive of the band with the Tune tone (the operator's Set level)
             saves a setting: the level found.
             Each save, selection, request for a file and Set level of the operator or an agent
             reaches the part that carries it out through the supervisor, which checks
             commands one after the other (WstxStationAuthority::'CL-006-07') and answers each
             with that part's answer to that request.
             A shared setting saved at this station reaches each other station of the shack as
             its profile's snapshot of the new revision (WstxProfileDocument::'CL-005-07').
             At each station the change reaches, every part works with it from the item the
             supervisor gives it after the change (WstxStationAuthority::'CL-005-08'), the log
             with the contest in force from its LogContext among them; ranking,
             auto and qso work with a selected OperatingStrategy or contest, and with a
             changed value of the active OperatingStrategy, from the share of it that the
             strategies give each of them after the change (WstxStrategySelection::'CL-097-10'). */
        require WstxStationAuthority::'CL-006-07' {
            in :>> supervisor = ownStation.backend.supervisor;
            in :>> backend = ownStation.backend; }
        assume WstxOperatingSelection::'CL-008-18' {
            in :>> supervisor = ownStation.backend.supervisor;
            in :>> backend = ownStation.backend; }
        assume WstxProfileDocument::'CL-005-07' {
            in :>> profile = shack.ownStations.backend.profile; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = shack.ownStations.backend.supervisor;
            in :>> backend = shack.ownStations.backend; }
        assume WstxStrategySelection::'CL-097-10' {
            in :>> operatingStrategies = shack.ownStations.backend.operating.operatingStrategies;
            in :>> backend = shack.ownStations.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-000-008'> 'A setting taking effect at a station' {
        subject ownStation : OwnStation;
        @CaseLevel { level = 3; }
        enum def Change {
            enum bandOrOperatingMode {
                doc /* Stands for a SelectBand and a SelectOperatingMode, which the supervisor
                     carries out alike (WstxOperatingSelection::'CL-008-07'). */ }
            enum dialTaken {
                doc /* Needs no band selected. The failure it shows: a part left on the band
                     before the dial was taken, or radio control set anew by the WantedDial the
                     dial taken brings. */ }
            enum stationSetting {
                doc /* Stands for a save of the station's own settings and for the level a Set
                     level finds, which take effect alike: each is a save of the profile that
                     the SavedProfile naming it ends; the Set level's finding is
                     WstxTxLevel::'CL-044-23''s, its saving WstxStationAuthority::'CL-005-14''s.
                     The failure it shows: a part that works on with the value from before
                     that snapshot after it has come. */ }
            enum operatingStrategyOrContest {
                doc /* The failure it shows: ranking, auto, qso or the log working on
                     under the selection before: a share (WstxStrategySelection::'CL-097-10')
                     or the log's LogContext::contestDuplicateQSORule not given anew after the
                     selection carried out. */ }
            enum fileLoaded {
                doc /* Stands for an UpdateCountryFile and an UpdateMostWanted, which bring a
                     file from outside alike; needs the file's source to answer. The failure it
                     shows: a part that works on with the file from before the update after
                     the SavedSharedFiles that answers it has come. */ }
        }
        in change : Change default Change::bandOrOperatingMode {
            ref varies :> ownStation.backend.supervisor.webOperations.selectBand;
            ref variesToo :> ownStation.backend.supervisor.control.status;
            ref variesAlso :> ownStation.backend.supervisor.webOperations.saveConfig;
            ref variesAsWell :> ownStation.backend.supervisor.operatingStrategies.selection;
            ref variesFurther :> ownStation.backend.supervisor.countryFile; }
        objective { verify 'FR-033'; }
    }

    verification <'TC-000-012'> 'A shared setting taking effect at every station' {
        subject shack : Shack;
        @CaseLevel { level = 4; }
        objective { verify 'FR-033'; }
    }

    requirement <'FR-034'> 'The logbook updated from a file' {
        subject backend : Backend;
        doc /* When the operator uploads another logging program's ADIF file, the backend MUST
             take each of its QSOs into the logbook once, so that it is QSOLogged
             (WstxLogControl::QSOLogged).
             The file comes to web in parts and goes to the logbook whole, once, as the
             UpdateFromFile of that upload (WstxLogbookUpload::'CL-003-13'). */
        require WstxLogbookUpload::'CL-003-13' {
            in :>> web = backend.web; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-000-009'> 'An ADIF file taken into the logbook' {
        subject backend : Backend;
        @CaseLevel { level = 3; }
        objective { verify 'FR-034'; }
    }

    requirement <'FR-035'> 'The logbook given out' {
        subject backend : Backend;
        doc /* When the operator asks, the backend MUST give him the logbook as an ADIF file,
             or the QSOs of a contest's ContestTimes as a Cabrillo file.
             The operator's ExportLogbook is a read that the supervisor passes to the log
             unchecked (WstxStationAuthority::'CL-006-07') and gives back the log's
             ExportLogbookAnswer for that request; the operator's ExportCabrillo is a read
             that it passes to ranking the same way and gives back ranking's CabrilloFile,
             RankingRefused or CabrilloFailed for that request
             (WstxCabrilloExport::'CL-010-21'). */
        require WstxStationAuthority::'CL-006-07' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-000-010'> 'The logbook given out as a file' {
        subject backend : Backend;
        @CaseLevel { level = 3; }
        enum def ExportForm {
            enum adif;
            enum cabrillo {
                doc /* Needs a contest's ContestTimes with QSOs. */ }
        }
        in form : ExportForm default ExportForm::adif {
            ref varies :> backend.supervisor.webOperations.export; }
        objective { verify 'FR-035'; }
    }

}
