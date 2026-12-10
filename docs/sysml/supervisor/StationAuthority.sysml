package WstxStationAuthority {
    private import ScalarValues::*;
    private import WstxSupervisorPart::Supervisor;
    private import WstxShack::Backend;
    private import WstxStationCommands::StationRequest;
    private import WstxStationCommands::Requester;
    private import WstxStationCommands::CommandKind;
    private import WstxTransmitControl::TxLevelStatus;
    private import WstxTransmitControl::LevelWarning;
    private import WstxTerms::Limits;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* Which commands the supervisor passes on and which it refuses, and how every
         function learns what it needs. */

    requirement <'CL-005-08'> 'Every function given its configuration and context' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* While the station runs, the supervisor MUST keep every function given the
             configuration, records and context items its control interface names, and mcp
             its context on mcpOperations (MCPContext), as the profile and the other functions
             give them.
             The supervisor gives each item at station start, before the function is first
             used, and again whenever one of its values changes.
             The configuration comes from the profile's snapshots (SavedProfile,
             SavedShackSettings, SavedSharedFiles), the records from SavedMemory, and the
             context from the supervisor's own status (the selection, the OperatingMode, the
             station's band of CL-008-11) and from what the other functions report. A
             feature that is another part's fact is that fact as the supervisor last had it.
             Each item is given anew when one of these that it is made of changes: the
             SavedProfile, SavedShackSettings, SavedSharedFiles or SavedMemory the profile
             last gave (WstxProfileDocument::'CL-005-02', 'CL-005-07', 'CL-005-06',
             WstxSettingsCollections::'CL-039-01', 'CL-005-18', WstxMostWantedFetch::'CL-039-30':
             the SavedSharedFiles that answers an UpdateMostWanted); the selection, as a
             selection
             (WstxOperatingSelection::'CL-008-07'), a dial taken (WstxOperatingSelection::
             'CL-008-18') or the saved selection taken up or let go (WstxStartup::'CL-045-01')
             last set it; the station's band (WstxOperatingSelection::'CL-008-11'); the dial
             radio control confirms, from each RadioStatus whose facts name it
             (WstxRadioFacts::'CL-008-05'); the TransmitStatus Tx control last gave
             (WstxTransmitState::'CL-111-01'); the AudioStatus the capture last gave
             (WstxInputAudioEndpoint::'CL-008-08'); the QSOStatus qso last gave
             (WstxStandardQso::'CL-010-26'); and the OperatingStrategiesStatus operatingStrategies
             last gave, with its contest and its built-ins (WstxStrategySelection::'CL-063-03').
             A change of a setting reaches the functions only from the snapshot the profile
             answers with (CL-006-07). Radio control's WantedDial is no such item: it is given
             and answered as WstxOperatingSelection::'CL-005-15' says. The Flex adapter's
             NativeAssignment is no such item either: it is given once, at station start
             (WstxStartup::'CL-005-09'): its intent, StationConfig::native, is not taken from a
             SaveProfile (WstxProfileDocument::'CL-005-02'), and a SaveShack that changes
             ShackSettings::flex reaches it at the next StationRun.
             ReceiveConfiguration carries the profile's folder and LogContext the shack's
             folder, both of the open (ProfileFolder).
             OwnCallsign is the shack's callsign (ShackConfig::callsign), empty while it has none.
             LogContext::contestDuplicateQSORule is the Contest::duplicateQSORule of the
             contest OperatingStrategiesStatus::contest names (ContestSelection::contestId), absent
             while it names none. The profile's StationContest::contestId is that
             ContestSelection::contestId, absent while it names none.
             FeedContext::otherCallsign is the callsign of the OtherStation of the QSO in
             progress, made by hand or by AutoOperation, and is absent while none is in
             progress. FeedContext::bootId is the start's bootId (WstxStartup::'CL-005-09').
             OnAir::onAir is TransmitStatus::onAir and OnAir::lastPeriodStartMs is
             TransmitStatus::lastPeriodUTCMs, as Tx control last gave them.
             TransmitSetup::inputFault is true while the capture's last AudioStatus gives the
             error unsupportedFormat or invalidBlock, and while the Flex adapter's last
             SessionStatus is halted (WstxFlexControl::SessionCondition::halted).
             UDPStationContext::txMessage is "TUNE" from the start of a tune
             (TransmitStatus::tune) until the audio of the next transmission starts, else
             TransmitStatus::lastText; absent before both.
             DecoderQSOContext::context is QSOStatus::aPriori, as qso last gave it.
             MCPContext carries the profile's id and its
             WstxProfileAccess::ProfileConfig::displayName as the latest SavedProfile gives
             them, and the start's bootId (WstxStartup::'CL-005-09'). */
        assume WstxProfileDocument::'CL-005-02' { in :>> profile = backend.profile; }
        assume WstxProfileDocument::'CL-005-06' { in :>> profile = backend.profile; }
        assume WstxProfileDocument::'CL-005-07' { in :>> profile = backend.profile; }
        assume WstxSettingsCollections::'CL-039-01' { in :>> profile = backend.profile; }
        assume WstxSettingsCollections::'CL-005-18' { in :>> profile = backend.profile; }
        assume WstxMostWantedFetch::'CL-039-30' { in :>> profile = backend.profile; }
        assume WstxOperatingSelection::'CL-008-07' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxOperatingSelection::'CL-008-18' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxStartup::'CL-045-01' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxOperatingSelection::'CL-008-11' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxRadioFacts::'CL-008-05' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume WstxTransmitState::'CL-111-01' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        assume WstxInputAudioEndpoint::'CL-008-08' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso;
            in :>> backend = backend; }
        assume WstxStrategySelection::'CL-063-03' {
            in :>> operatingStrategies = backend.operating.operatingStrategies;
            in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-005-003'> 'The configuration and context of every function' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def ContextTrigger { enum factChanged; enum stationStart; enum settingSaved; }
        in trigger : ContextTrigger default ContextTrigger::factChanged {
            ref varies :> supervisor.profile.saved;
            ref variesToo :> supervisor.profile.shackSettings;
            ref variesAlso :> supervisor.txControl.status; }
        in contest : Boolean default false {
            ref varies :> supervisor.operatingStrategies.operatingStrategies.contest; }
        in qsoInProgress : Boolean default false { ref varies :> supervisor.qso.status; }
        in tune : Boolean default false { ref varies :> supervisor.txControl.status.tune; }
        in callsign : Boolean default true {
            ref varies :> supervisor.profile.shackSettings.document.settings.shack.callsign; }
        objective { verify 'CL-005-08'; }
    }

    requirement <'CL-005-13'> 'A record saved in the profile' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* When a function hands back a record (SaveRadioMemory, SaveAudioMemory), or the
             supervisor changes one of its own (a saved selection), the
             supervisor MUST save it in the profile and answer with the records as the
             profile then keeps them.
             The record goes to the profile as SaveMemory, with the supervisor's other
             records as they are; the SavedMemory that answers it gives the function its
             records: the changed ones when the profile saved them, the ones before when it
             could not.
             The answer to a SaveAudioMemory of the endpoint list is the AudioMemory that
             names it (WstxAudioControl::AudioMemory::request), and the answer to a
             SaveRadioMemory of radio control the RadioMemory that names it
             (WstxRadioControl::RadioMemory::request). For the SavedMemory that
             answers its SaveMemory, a function that handed back a record is given that answer
             and no other item of its records. A function hands back one record at a time and
             gives the next only after the answer to the one before.
             The supervisor builds each SaveMemory, also that of a saved selection
             (WstxStartup::'CL-045-01'), from the latest snapshot the profile has given, with
             the changes that came since,
             and gives the next one only after the profile's answer to the one before; a
             change that comes meanwhile goes into the next. The answer that counts is the
             SavedMemory that answers that SaveMemory. */
        require WstxProfileDocument::'CL-005-06' { in :>> profile = backend.profile; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-005-011'> 'A record handed back and answered' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def SaveMoment { enum nothingOpen; enum whileSaving; }
        in moment : SaveMoment default SaveMoment::nothingOpen {
            ref varies :> supervisor.control.recordsToSave;
            ref variesToo :> supervisor.audioEndpoints.recordsToSave; }
        objective { verify 'CL-005-13'; }
    }

    requirement <'CL-005-14'> 'A found level saved' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* When Tx control gives a level it has found (LevelFound), the supervisor MUST save it
             in the profile and answer Tx control with the level the profile then keeps.
             A LevelFound goes to the profile as SaveProfile with that level as the band's
             entry of TransmitConfig::levels, among the saves in the order CL-006-07 states,
             and the SavedProfile that names that save, or its SaveRefused or SaveFailed,
             ends it; Tx control is answered with a TransmitSetup that names it, with that level
             when the profile saved it and with the level before when it could not. */
        require WstxProfileDocument::'CL-005-02' { in :>> profile = backend.profile; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-005-012'> 'A found level saved and answered' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def SaveMoment { enum nothingOpen; enum whileSaving; }
        in moment : SaveMoment default SaveMoment::nothingOpen {
            ref varies :> supervisor.txControl.levelFound;
            ref variesToo :> supervisor.webOperations.saveConfig; }
        objective { verify 'CL-005-14'; }
    }

    requirement <'CL-005-12'> 'Whether whoever operates the station is present' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* While the station runs, the supervisor MUST tell AutoOperation whether a browser
             or an agent is there to operate the station (AutoContext::present,
             PresenceRule).
             A browser is there while web reports one present: present follows each
             BrowserPresence web gives (WstxListener::'CL-003-14'). An agent is there for
             PresenceRule::presenceSeconds after each AgentActive mcp gives
             (WstxMcpEndpoint::'CL-012-01'). A command the supervisor passes that switches
             AutoOperation on (SwitchAutoOperation of the kind switchOn) or selects an
             OperatingStrategy (SelectOperatingStrategy) counts as presence for presenceSeconds
             as well. Before the
             first BrowserPresence no browser counts as present.
             AutoContext is given whenever present changes; when an AgentActive or a command
             makes it true, it is given before the next command is passed. */
        assume WstxListener::'CL-003-14' { in :>> web = backend.web; in :>> backend = backend; }
        assume WstxMcpEndpoint::'CL-012-01' { in :>> mcp = backend.mcp; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def PresenceRule {
        doc /* How long an agent counts as present after its last request. */
        attribute presenceSeconds : Integer = 60 {
            doc /* How long a requester counts as present after its last AgentActive, or
                 after its last command passed that switches AutoOperation on or selects an
                 OperatingStrategy. */ }
    }

    verification <'TC-005-010'> 'Whoever operates present for AutoOperation' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def PresenceTrigger {
            enum browserPresent; enum browserGone; enum agentActive; enum autoOperationCommand;
            enum presenceExpired;
        }
        in trigger : PresenceTrigger default PresenceTrigger::browserPresent {
            ref varies :> supervisor.web.presence;
            ref variesToo :> supervisor.mcpOperations.agentActive;
            ref variesAlso :> supervisor.webOperations.switchAutoOperation;
            ref variesAsWell :> supervisor.webOperations.selectOperatingStrategy; }
        objective { verify 'CL-005-12'; }
    }

    requirement <'CL-006-07'> 'Every command and read reaches its function' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* While the station serves, the supervisor MUST pass every command and read of the
             operator and the agents to the function it belongs to and give back its answer,
             refuse beforehand only what its rules name (StationRefusalReason), and pass every view
             of the station on to web and mcp as its giver gives it.
             The operator's commands and reads come through web, the agents' through mcp. The
             operator and an agent give the same commands with the same rights, but an agent
             gives none of the commands AgentBarredCommand names. Apart from these only the
             barrier after an SWR fault (CL-044-17) tells them apart.
             The supervisor makes the checks of one command after the other, in the order the
             commands come, and passes a command on as soon as it has passed them, without
             waiting for the answers of the commands before it.
             Where a function's port has one request of a kind open at a time, the supervisor
             gives the next of that kind after the answer to the one before, in the order
             they came: ListAudioEndpoints (the endpoint list), its own among them, and FindLevel
             (Tx control). Before a command goes on, these checks are made in this order; a refusal
             is StationRefused and changes nothing. A command whose commandId is that of an open
             command of its part waits for that command's answer and gets it too, when its
             content is the same; with other content it is refused with requestConflict. It is
             not carried out. A command whose commandId is that of one of the latest
             SupervisorLimits::receiptsKept answered commands of its part, with the same
             content, is given that answer again and has no other effect; with other content
             it is refused with requestConflict. A command that names another profile:
             wrongProfile. One that names another StationRun:
             requestConflict, but a Halt, which passes for the station's profile whatever start
             it names. Then the rules of CL-119-09, then the barrier after an SWR fault
             (CL-044-17). A function checks nothing of this again. A command cannot be both
             open and answered, so the first two of these checks cannot both apply; every other
             pair of neighbours can.
             A command sent again after SupervisorLimits::receiptsKept later commands of its part
             were answered is carried out as a new one. The requester sends a command again
             only to learn its answer.
             Every command and every read gets exactly one answer, on the port it came on. The
             answer names it: a function's answer by its own request reference (which is the
             command or the read itself), the supervisor's own answers by
             request. So several commands and reads may be open at once on one port, from
             several browsers or agents.
             A command of a function's control interface goes to that function over its port,
             and the function's answer is the outcome. SelectOperatingMode and SelectBand
             (WstxOperatingSelection::'CL-008-07') the supervisor carries out itself.
             A change of a setting (SaveProfile, SaveShack, CreateEntry, UpdateEntry,
             DeleteEntry, ResetFrequencies, ReplaceContestFile, UseShippedContests,
             UpdateMostWanted, UpdateCountryFile) goes to the profile. The answer to a change
             of a setting is the profile's: the snapshot that names the command by request
             (SavedProfile, SavedShackSettings, SavedSharedFiles), SaveRefused or
             SaveFailed. A snapshot goes as its view to web
             and to mcp; on the port the command came on it is that command's answer. A
             SaveRefused or a SaveFailed goes on that port only.
             The supervisor gives the profile one SaveProfile at a time, in the order they
             come: those of web, a found level (CL-005-14) and a discovery
             (WstxStartup::'CL-005-09'); it builds its own from the latest snapshot the
             profile has given. Of a SaveProfile of web it gives the profile
             TransmitConfig::levels as the latest snapshot contains them, but for the entry of
             the station's band while the level is manual (TxLevelStatus::levelMode), which that
             save sets.
             A Halt, the emergency stop, stops everything the station does with the radio, and
             nothing else: a band or OperatingMode selection that waits is cancelled
             (WstxOperatingSelection::'CL-008-07'), and a change already carried out at the
             radio goes on to its end. It goes to three functions, in this order. To Tx control with
             the commandId of its StationRequest: the transmission and a Tune tone stop at once
             (WstxTransmitState::'CL-009-16', 'CL-111-06'). To auto as HaltAutoOperation:
             AutoOperation goes off (WstxAutoMode::'CL-081-01'). To qso as a StopQSO with halt
             true and the qsoRevision of the QSOStatus qso last gave, so that it is never
             stale: the QSO in progress, the OwnCQ and a start that waits end
             (WstxStandardQso::'CL-011-04', WstxQsoTransmit::'CL-111-02').
             Tx control's HaltReceipt for that Halt is the answer; qso's answer to that StopQSO
             goes on no port.
             Only a command of the kind keys that passes these checks makes the station key the
             radio: a CQ, a call or the next message of a QSO, a Tune, a FindLevel, which keys
             with the Tune tone, and AutoOperation switched on, which makes its own CQs and
             QSOs. Nothing else the supervisor gives keys it: not at station start, after a
             ControlAssignment, a reconnect or the return of the radio, or a page loaded
             again.
             Before it passes a SwitchAutoOperation of the kind switchOn or a
             SelectOperatingStrategy, the supervisor waits until the AutoContext that this command
             makes present is given (CL-005-12).
             A FindLevel goes to Tx control; its CommandAnswer is the answer.
             Each command goes to the process that carries it out, and the answer that names
             that command ends the step: the QSO's commands (QSOCommand) to qso's
             entry (WstxStandardQso::'CL-010-27'), answered by the QSOAnswer that names it; a
             SwitchAutoOperation of the kind switchOn to WstxAutoMode::'CL-039-22' and of the kind
             switchOff to WstxAutoMode::'CL-081-01', answered by the AutoActivity that names
             it; an EvaluateRequest to
             WstxValueOrder::'CL-097-14', answered by the EvaluateAnswer or RankingRefused that
             names it; an IgnoreCommand and
             a ClearIgnoreList to WstxIgnoreLists::'CL-042-02', answered by the RankingStatus
             or RankingRefused that names it; a ClearOperatorAlerts to WstxAlert::'CL-042-04',
             answered by the OperatorAlertHistory that names it; a SelectOperatingStrategy to
             WstxStrategySelection::'CL-063-03', answered by the OperatingStrategiesStatus or
             OperatingStrategiesRefused that names it; an UpdateFromFile to
             WstxLogbook::'CL-010-18', answered by its UpdateResult, LogRefused or LogFailed;
             an ApplyRecommended to
             WstxRadioSetup::'CL-044-04', answered by its SettingsOutcome, SettingsRefused or
             SettingsFailed; a SaveProfile to WstxProfileDocument::'CL-005-02', a SaveShack
             to WstxProfileDocument::'CL-005-07', a CreateEntry, UpdateEntry, DeleteEntry and
             ResetFrequencies to WstxSettingsCollections::'CL-039-01', a ReplaceContestFile and
             a UseShippedContests to WstxSettingsCollections::'CL-005-18', an UpdateMostWanted to
             WstxMostWantedFetch::'CL-039-30' and an UpdateCountryFile to
             WstxCountryFile::'CL-055-06', each answered by the snapshot that names it or its
             SaveRefused or SaveFailed. A WantedWorked of ranking (WstxWantedList::'CL-124-03')
             goes to WstxSettingsCollections::'CL-039-01' as a DeleteEntry of wantedList, with
             the entry as its key and the wantedRevision of the latest SavedSharedFiles; a
             SaveRefused or a SaveFailed that names it goes nowhere, so that a WantedWorked of
             an entry that is not listed changes nothing. A ResendNewestLogRecord goes to
             WstxUdpMessages::'CL-112-05', answered by the LogRecordResent or ResendFailed
             that names it. A change of a built-in and its Factory reset are a
             CreateEntry, an UpdateEntry and a DeleteEntry of the saved OperatingStrategies
             (WstxStrategySelection::'CL-216-01'), and go as these do. An ExportCabrillo is a
             read of ranking (WstxCabrilloExport::'CL-010-21'), answered by its CabrilloFile,
             RankingRefused or CabrilloFailed.
             After each SavedProfile that answers a SaveProfile of web that changes the radio's
             configuration (WstxProfileAccess::StationConfig::radio, among them the COM port)
             or the sound's (StationConfig::audio), and after each SavedShackSettings that
             answers a SaveShack of web that changes WstxProfileAccess::ShackSettings::radio,
             the supervisor gives radio control, the capture, the output and, on a profile of
             a radio's native connection, the Flex adapter NewAttempt; no other save gives
             one. When a SaveProfile changes StationConfig::radio (its
             control, its AGC or its powers), it gives radio control DiscoverRadio after the
             ControlAssignment the save brings and before the NewAttempt. When a SaveShack
             switches WstxRadioControl::RadioShackConfig::radioDiscovery on, it gives radio
             control DiscoverRadio after the ControlAssignment the save brings and before the
             NewAttempt.
             Before it passes a Tune that switches the tone on
             (WstxQsoControl::Tune), it gives the capture, the output and, on a profile of a
             radio's native connection, the Flex adapter NewAttempt, and, while
             radio control has no connection whose radio has answered (RadioStatus::link off,
             connecting, closing, retryWaiting or quarantined), radio control DiscoverRadio;
             it passes the Tune when the RadioKept or the RadioDiscovered that answers that
             DiscoverRadio has come, after a RadioDiscovered once the ControlAssignment of the
             profile's answer to its save is given. A RadioDiscovered is taken as at station
             start (WstxStartup::'CL-005-09'). So a halt of the station by an error that trying
             again cannot cure ends at a Tune or a save of a COM, radio or sound setting, each
             of which tries again (WstxRequirements::'FR-029'), but the halt by a port that did
             not close (WstxKeying::RadioReason::notClosed), which only a new start of the
             station ends (WstxCatControl::'CL-009-09'); a Tune whose check ends before the
             output has opened again fails as for an output that is not ready
             (WstxTransmitState::'CL-111-06').
             A read goes to the part it names, unchecked, and that part's answer goes back.
             A ListAudioEndpoints is a Command, since the endpoint list renews its records with
             it (WstxEndpoints::'CL-044-07'), and goes unchecked, as a read goes: the supervisor
             reads the radio's place (ReadPlace), sets its ListAudioEndpoints::radio to
             PlaceAnswer::place, and passes it; its AudioEndpointList or ListFailed names it.
             The ListAudioEndpoints of a discovery, with RadioDiscovered::place
             (WstxStartup::'CL-005-09'), are the supervisor's own; their answers stay with the
             supervisor.
             An item a function reports that StationOperations names as a view goes to web and
             to mcp, unchanged, when it comes. Each view is the item of its giver, as the giver
             gives it: qso each QSOStatus (WstxStandardQso::'CL-010-26'); freeSlotStatus each
             FreeSlotStatus (WstxHoldTx::'CL-065-01'); auto each AutoActivity
             (WstxAutoMode::'CL-039-34'); ranked each RankedList (WstxValueOrder::'CL-039-02');
             decodedFacts each DecodedMessageAnnotation (WstxValueOrder::'CL-055-02');
             rankingStatus each RankingStatus given unasked (WstxValueOrder::'CL-039-33',
             WstxIgnoreLists::'CL-042-02');
             operatorAlertHistory each OperatorAlertHistory (WstxAlert::'CL-042-04');
             operatingStrategiesStatus each OperatingStrategiesStatus
             (WstxStrategySelection::'CL-063-03'); transmit each TransmitStatus
             (WstxTransmitState::'CL-111-01'); txLevel each TxLevelStatus
             (WstxTxLevel::'CL-044-12'); logAttempt each LogAttempt and logSaving each
             LogSaving (WstxLogbook::'CL-010-04'), and logReadiness each LogReadiness
             (WstxLogbook::'CL-010-23'); radio each RadioStatus (WstxCatControl::'CL-008-04')
             and radioReadiness each RadioReadiness (WstxCatControl::'CL-009-09');
             nativeSession each SessionStatus of the adapter (WstxFlexSession::'CL-013-01');
             audio each AudioStatus
             (WstxInputAudioEndpoint::'CL-008-08'); pskSpots each FeedStatus that pskSpots gives on
             a change of FeedValues (WstxFeedSession::'CL-039-27'); udpReadiness each UDPReadiness
             (WstxUdpSender::'CL-040-01'); clockReadiness each ClockReadiness the clock gives
             on status (WstxStationClock::'CL-043-01'); countryFile each CountryFileStatus
             (WstxCountryFile::'CL-055-03'); config, shack and savedSharedFiles each snapshot of
             the profile (WstxProfileDocument::'CL-005-02', 'CL-005-07',
             WstxSettingsCollections::'CL-039-01').
             The supervisor's own views go when the station begins to serve, as they stand,
             and with every change after:
             SelectionStatus at each change of the selection or of its SelectionOperation, by
             a selection, its wait and its end (WstxOperatingSelection::'CL-008-07'), a dial taken
             (WstxOperatingSelection::'CL-008-18') or the saved selection taken up or let go
             (WstxStartup::'CL-045-01'); StationReady as WstxStartup::StationRun says.
             The supervisor changes nothing of a view or of the answer to a read and decides
             nothing about them. A read changes nothing at its part: the part answers it from
             what it holds when the read comes. */
        require WstxRadioSetup::'CL-044-24' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxEndpoints::'CL-044-07' {
            in :>> endpoints = backend.audio.endpoints; in :>> backend = backend; }
        require 'CL-119-09' { in :>> supervisor = supervisor; }
        require 'CL-044-17' { in :>> supervisor = supervisor; in :>> backend = backend; }
        require 'CL-005-12' { in :>> supervisor = supervisor; in :>> backend = backend; }
        require WstxOperatingSelection::'CL-008-07' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxOperatingSelection::'CL-008-18' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxStartup::'CL-045-01' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        require WstxStandardQso::'CL-010-27' {
            in :>> qso = backend.operating.qso;
            in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso;
            in :>> backend = backend; }
        assume WstxHoldTx::'CL-065-01' {
            in :>> qso = backend.operating.qso;
            in :>> backend = backend; }
        require WstxAutoMode::'CL-039-22' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxAutoMode::'CL-081-01' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        assume WstxAutoMode::'CL-039-34' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxValueOrder::'CL-097-14' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        require WstxIgnoreLists::'CL-042-02' { in :>> ranking = backend.operating.ranking; }
        require WstxAlert::'CL-042-04' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        assume WstxValueOrder::'CL-039-02' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        assume WstxValueOrder::'CL-055-02' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        assume WstxValueOrder::'CL-039-33' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        assume WstxWantedList::'CL-124-03' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        require WstxStrategySelection::'CL-063-03' {
            in :>> operatingStrategies = backend.operating.operatingStrategies;
            in :>> backend = backend; }
        require WstxTransmitState::'CL-009-16' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        require WstxTransmitState::'CL-111-06' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        require WstxTxLevel::'CL-044-23' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        assume WstxTransmitState::'CL-111-01' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        assume WstxTxLevel::'CL-044-12' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        require WstxLogbook::'CL-010-18' { in :>> log = backend.log; in :>> backend = backend; }
        assume WstxLogbook::'CL-010-04' { in :>> log = backend.log; in :>> backend = backend; }
        assume WstxLogbook::'CL-010-23' { in :>> log = backend.log; in :>> backend = backend; }
        require WstxRadioSetup::'CL-044-15' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxCatControl::'CL-009-11' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxRadioSetup::'CL-044-04' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume WstxCatControl::'CL-008-04' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume WstxCatControl::'CL-009-09' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume WstxFlexSession::'CL-013-01' { in :>> adapter = backend.flexAdapter; }
        assume WstxInputAudioEndpoint::'CL-008-08' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        assume WstxFeedSession::'CL-039-27' {
            in :>> pskSpots = backend.pskSpots; in :>> backend = backend; }
        assume WstxUdpSender::'CL-040-01' { in :>> udp = backend.udp; in :>> backend = backend; }
        assume WstxStationClock::'CL-043-01' {
            in :>> clock = backend.clock; in :>> backend = backend; }
        assume WstxCountryFile::'CL-055-03' { in :>> profile = backend.profile; }
        require WstxProfileDocument::'CL-005-02' { in :>> profile = backend.profile; }
        require WstxProfileDocument::'CL-005-07' { in :>> profile = backend.profile; }
        require WstxSettingsCollections::'CL-039-01' { in :>> profile = backend.profile; }
        require WstxSettingsCollections::'CL-005-18' { in :>> profile = backend.profile; }
        require WstxMostWantedFetch::'CL-039-30' { in :>> profile = backend.profile; }
        require WstxCountryFile::'CL-055-06' { in :>> profile = backend.profile; }
        require WstxCabrilloExport::'CL-010-21' { in :>> ranking = backend.operating.ranking; }
        require WstxUdpMessages::'CL-112-05' { in :>> udp = backend.udp; in :>> backend = backend; }
        @DiffersFromSource {
            what = "WSJT-X at the behaviour baseline: Halt Tx stops the transmission and the tune "
                + "and switches Auto Tx off, and keeps the DX call and the messages "
                + "(MainWindow::requestTxStop); a Halt also ends the QSO in progress and the "
                + "OwnCQ ('CL-006-07').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def SupervisorLimits :> Limits {
        doc /* How many answered commands of a part are kept, so that a command given again has no
             second effect. */
        attribute receiptsKept : Integer = 16 {
            doc /* How many of the latest answered commands of each part the supervisor keeps
                 the answer of. */ }
    }

    verification <'TC-006-004'> 'Every command and read passed to its function' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def RequestGroup {
            enum functionCommand; enum setting; enum 'read'; enum audioEndpoints;
            enum tuneWithoutRadio {
                doc /* A Tune that switches the tone on while radio control has no connection
                     whose radio has answered. */ }
            enum halt; enum 'view';
        }
        enum def OpenMoment {
            enum noneOpen;
            enum sameKindOpen { doc /* Needs a ListAudioEndpoints or a FindLevel. */ }
        }
        enum def StartNamed { enum thisStart; enum otherStart { doc /* Needs a Halt. */ } }
        enum def LevelMode {
            enum automatic;
            enum manual { doc /* Needs a SaveProfile of web. */ }
        }
        enum def Repetition { enum none; enum whileOpen; enum recent; enum beyondKept; }
        in requester : Requester default Requester::operator {
            ref varies :> supervisor.webOperations.commands;
            ref variesToo :> supervisor.mcpOperations.commands; }
        in request : RequestGroup default RequestGroup::functionCommand {
            ref varies :> supervisor.webOperations.commands;
            ref variesToo :> supervisor.webOperations.reads;
            ref variesAlso :> supervisor.rxControl.status; }
        in repeated : Repetition default Repetition::none {
            ref varies :> supervisor.webOperations.commands; }
        in overlapping : Boolean default false {
            ref varies :> supervisor.webOperations.commands; }
        in openMoment : OpenMoment default OpenMoment::noneOpen {
            ref varies :> supervisor.audioEndpoints.audioEndpointList;
            ref variesToo :> supervisor.txControl.findLevel; }
        in startNamed : StartNamed default StartNamed::thisStart {
            ref varies :> supervisor.webOperations.halt; }
        in levelMode : LevelMode default LevelMode::automatic {
            ref varies :> supervisor.txControl.level; }
        objective { verify 'CL-006-07'; }
    }

    requirement <'CL-119-09'>
        'Commands refused while AutoOperation is on, and Tune while a QSO is active' {
        subject supervisor : Supervisor;
        doc /* The supervisor MUST refuse a command of the operator and the agents that
             PassesWhileAutoOn does not pass while AutoOperation is on, and their Tune while a
             QSO is active.
             AutoOperation is on while AutoActivity::condition is not stopped
             (WstxAutoControl::AutoActivity), as the supervisor last had it when the command
             comes. Such a command is refused with autoOn and changes nothing.
             A Tune that switches the tone on is refused with qsoActive while a QSO is
             active (QSOStatus::sequence calling, replying, signalReport, rogerSignalReport,
             rogers or signoff, from the start of a CQ or of a call to its end, as
             the supervisor last had it when the command comes), and changes nothing. Under
             AutoOperation on, autoOn is checked first.
             One operator at a time: to take a started QSO over, the operator switches
             AutoOperation off, and the QSO stays; the OwnCQ and a QSO that is not started end
             then (WstxAutoMode::'CL-081-01').
             AutoOperation's own commands reach qso's command port over the interface
             autoQSO (WstxOperatingPart::OperatingService) and do not pass the
             supervisor. */
        @BuildStatus { build = ImplementationStatus::target; }
    }

    constraint def PassesWhileAutoOn {
        doc /* A command of the operator or an agent that passes the supervisor while
             AutoOperation is on (CL-119-09). */
        in kind : CommandKind;
        kind == CommandKind::stops
    }

    verification <'TC-005-006'> 'Commands while AutoOperation is on' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def RequestGroup {
            enum otherKind;
            enum stops { doc /* Needs AutoOperation on. */ }
            enum 'read' { doc /* Needs AutoOperation on. */ }
        }
        in request : RequestGroup default RequestGroup::otherKind {
            ref varies :> supervisor.webOperations.commands;
            ref variesToo :> supervisor.webOperations.reads; }
        objective { verify 'CL-119-09'; }
    }

    requirement <'CL-044-17'> 'No start of an agent after an SWR fault until the operator acts' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* The supervisor MUST keep an agent from starting a transmission after an SWR
             fault until the operator has acted (SWRBarrier).
             The barrier begins when Tx control's TxLevelStatus shows LevelWarning::swrFault
             after one that did not, and lasts until the next command of the operator that
             the supervisor passes.
             While the barrier lasts, an agent's command of the kind keys (CommandKind) is
             refused with swrFault and changes nothing. Every other command of an agent, every
             command of the operator and every read pass.
             It is the one barrier of its kind; it ends with the StationRun.
             The barrier acts on each TxLevelStatus Tx control gives; a swrFault among its
             warnings is the SWR fault of WstxTxLevel::'CL-044-14'. */
        assume WstxTxLevel::'CL-044-14' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def SWRBarrier {
        doc /* The barrier after an SWR fault. In holding the supervisor refuses an agent's
             command of the kind keys with swrFault (CL-044-17's rule); the transitions send
             nothing. Every other event in a state with no transition for it leaves the state
             as it is. */
        ref part supervisor : Supervisor;
        attribute warnedBefore : Boolean {
            doc /* Whether the TxLevelStatus before the one accepted contained
                 LevelWarning::swrFault; false before the first. */ }
        attribute passedOn : Boolean {
            doc /* Whether the command accepted passed the checks of CL-006-07 and went on:
                 false for a command the supervisor refused, and for a resend that waits for an
                 open command's answer or is given an answer again. */ }

        entry; then open;
        state open;
        state holding;

        transition faulted first open accept level : TxLevelStatus via supervisor.txControl
            if SequenceFunctions::includes(level.warnings, LevelWarning::swrFault)
                and not warnedBefore
            then holding;
        transition cleared first holding accept StationRequest via supervisor.webOperations
            if passedOn then open;
    }

    verification <'TC-005-005'> 'An agent\'s start after an SWR fault' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def CommandGroup {
            enum keys;
            enum other { doc /* Needs an agent and an SWR fault. */ }
        }
        enum def OperatorBetween {
            enum none;
            enum passed { doc /* Needs an agent and an SWR fault. */ }
            enum refused { doc /* Needs an agent and an SWR fault. */ }
        }
        in command : CommandGroup default CommandGroup::keys {
            ref varies :> supervisor.mcpOperations.commands; }
        in operatorBetween : OperatorBetween default OperatorBetween::none {
            ref varies :> supervisor.webOperations.commands; }
        objective { verify 'CL-044-17'; }
    }
}
