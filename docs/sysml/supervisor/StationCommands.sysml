package WstxStationCommands {
    private import WstxTerms::Records;
    private import WstxTerms::Status;
    private import WstxTerms::Refusal;
    private import WstxTerms::Failure;
    private import WstxTerms::Directive;
    private import WstxTerms::Answer;
    private import WstxTerms::Command;
    private import WstxTerms::Request;
    private import WstxTerms::Context;
    private import ScalarValues::*;
    private import WstxModeProcessing::OperatingMode;
    private import WstxRadioControl::ControlFailureReason;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    doc /* The supervisor's control interface: the commands and reads the operator (through
         web) and the agents (through mcp) give the station, the same for both but those
         AgentBarredCommand names, the answers, the views, and the supervisor's own data: the
         operating selection and its records. */

    enum def Requester {
        doc /* Who gave a command. operator: through the browser. agent: through MCP. */
        enum operator;
        enum agent;
    }
    enum def CommandKind {
        doc /* What a command does, for the supervisor's barriers.
             keys: it can make Tx control key the radio (a CQ, a call or the next message of a
             QSO, Tune on, FindLevel, which keys with the Tune tone, AutoOperation on).
             stops: it stops a transmission, a tone, the QSO or AutoOperation (Halt, StopQSO,
             Tune off, AutoOperation off).
             other: it neither keys nor stops: it chooses or changes the QSO (its OtherStation,
             its messages, its SignalReport, its frequencies, its sequence), changes a setting,
             a list, the selection or a record of the station, or asks a function for work. */
        enum keys;
        enum stops;
        enum other;
    }
    item def StationRequest :> Request {
        doc /* What every command the supervisor checks carries, so that its checks can read
             it (WstxStationAuthority::'CL-006-07'). */
        attribute profileId : String { doc /* The profile of the station it is meant for. */ }
        attribute bootId : String {
            doc /* The start of the StationRun it was made in. */ }
        attribute commandId : String {
            doc /* Names the command: a UUID of version 4 in lower case, chosen by the
                 requester (WstxStationAuthority::'CL-006-07'). */ }
        attribute kind : CommandKind default CommandKind::keys {
            doc /* The kind of the command; each command feature of StationOperations gives
                 it. A command that gives none is of the kind keys. */ }
    }
    item def StationOutcome :> Answer {
        doc /* The supervisor's own answer to one StationRequest: its answer to one of the
             commands it carries out itself, or StationRefused. The answer of a function keeps
             the function's item. */
    }
    enum def StationRefusalReason {
        doc /* Why the supervisor refuses a command before it reaches a function.
             wrongProfile: the command names another profile.
             requestConflict: it names another StationRun, or it carries
             the commandId of an open or an answered command with other content.
             autoOn: the refusal while AutoOperation is on (WstxStationAuthority::'CL-119-09').
             qsoActive: the refusal of a Tune while a QSO is active
             (WstxStationAuthority::'CL-119-09').
             swrFault: an agent's command of the kind keys while the SWR barrier lasts
             (WstxStationAuthority::'CL-044-17'); its message is RefusalMessages::swrFault. */
        enum wrongProfile;
        enum requestConflict {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum autoOn;
        enum qsoActive;
        enum swrFault;
    }
    attribute def RefusalMessages {
        doc /* The texts of the refusals that the operator reads. */
        attribute swrFault : String =
            "SWR fault: check the antenna and feed line, then press Tune to check." {
            doc /* The message of StationRefusalReason::swrFault, as web's ErrorBody gives it. */ }
    }
    enum def RequestField {
        doc /* A value of a StationRequest. */
        enum profileId;
        enum bootId;
        enum commandId;
    }
    item def StationRefused :> StationOutcome, Refusal {
        doc /* A command refused by the supervisor. Nothing has changed. */
        ref item request : StationRequest { doc /* The command it answers. */ }
        attribute reason : StationRefusalReason;
        attribute field : RequestField[0..1] {
            doc /* The value the refusal is about: profileId with wrongProfile; bootId for
                 another start and commandId for a command sent again with other content, with
                 requestConflict; absent with autoOn, qsoActive and swrFault. */ }
    }

    enum def Band {
        doc /* is: An amateur band, such as 20 m: the bands OwnStation operates on, in this
                   order.
               limits: It has one DialFrequency for each OperatingMode. "The stations on the
                   band" is said as "on the DialFrequency".
               source: the band plans */
        @BuildStatus { build = ImplementationStatus::partial; }
        enum '160m';
        enum '80m';
        enum '60m';
        enum '40m';
        enum '30m';
        enum '20m';
        enum '17m';
        enum '15m';
        enum '12m';
        enum '10m';
        enum '6m';
        enum '4m';
        enum '2m';
        enum '1.25m';
        enum '70cm';
        enum '23cm';
    }
    enum def IARURegion {
        doc /* An IARU region; 'all' stands for every region. */
        enum 'all';
        enum r1;
        enum r2 { @BuildStatus { build = ImplementationStatus::partial; } }
        enum r3 { @BuildStatus { build = ImplementationStatus::partial; } }
    }
    attribute def OperatingSelection {
        doc /* The OperatingMode, band and dial frequency the station operates on. Band and dial
             frequency are both absent or both present. */
        attribute operatingMode : OperatingMode;
        attribute band : Band[0..1];
        attribute nominalHz : Integer[0..1] { doc /* The dial frequency. */ }
    }
    item def SelectionRequest :> StationRequest, Command {
        doc /* A change of the OperatingMode or band. It names the operating revision it
             was made from. */
        attribute operatingRevision : Integer;
    }
    item def SelectOperatingMode :> SelectionRequest {
        doc /* Select this OperatingMode. */
        attribute operatingMode : OperatingMode; }
    item def SelectBand :> SelectionRequest {
        doc /* Select this band, at this frequency of it. */
        attribute band : Band;
        attribute nominalHz : Integer[0..1] {
            doc /* A working frequency of the OperatingMode on the band; absent: the first
                 (WstxOperatingSelection::BandFrequency). */ }
    }
    attribute def WorkingFrequency {
        doc /* A dial frequency the band selector offers. */
        attribute operatingMode : OperatingMode;
        attribute band : Band;
        attribute nominalHz : Integer {
            doc /* Within the band's limits as ADIF gives them. An OperatingMode, band and
                 frequency stand once in the list. */ }
        attribute region : IARURegion { doc /* The region the frequency is used in. */ }
    }
    attribute def WorkingFrequencies {
        doc /* The supervisor's part of the shack's settings
             (WstxProfileAccess::ShackSettings). */
        attribute entries : WorkingFrequency[0..200] ordered {
            doc /* At first, and after ResetFrequencies, WSJT-X's default list
                 (WstxOperatingSelection::BandFrequency). */ }
        attribute region : IARURegion = IARURegion::'all' {
            doc /* The station's IARU region, as the operator sets it: the station uses the
                 entries of this region and of the region 'all'; with 'all', every entry. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    enum def SelectionPhase {
        doc /* Where the latest selection stands.
             waiting: it waits until the station has stopped transmitting.
             cancelled: AutoOperation went on while it waited; it was not carried out.
             pending: radio control, or the adapter of a native connection, sets the radio.
             applied: done.
             failed: the radio was not set. */
        enum waiting;
        enum cancelled;
        enum pending;
        enum applied;
        enum failed;
    }
    attribute def SelectionOperation {
        doc /* The latest selection admitted since station start. */
        attribute commandId : String;
        attribute revision : Integer { doc /* The operating revision it was admitted at. */ }
        attribute asked : OperatingSelection {
            doc /* The OperatingMode, band and dial frequency it asks for. */ }
        attribute phase : SelectionPhase;
        attribute error : ControlFailureReason[0..1] {
            doc /* With failed: the error of radio control's DialFailed, invalidRequest after
                 its DialRefused, or the error of the adapter's TuneFailed, by its own name;
                 unavailable after the adapter's TuneRefused. */ }
    }
    enum def SelectionRefusalReason {
        doc /* Why a selection is refused.
             revisionConflict: it names another operating revision than the station's.
             busy: another selection waits or is pending.
             selectBandFirst: no band is known for an OperatingMode.
             selectionUnavailable: the band has no working frequency for the OperatingMode,
             nominalHz is no working frequency of the OperatingMode on the band, or the
             frequency is outside the transmit ranges of the profile's radio.
             radioUnavailable: the radio connection the profile names is not ready. */
        enum revisionConflict {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum busy;
        enum selectBandFirst;
        enum selectionUnavailable;
        enum radioUnavailable;
    }
    item def SelectionAdmitted :> StationOutcome {
        doc /* The answer to an admitted SelectOperatingMode or SelectBand. */
        ref item request : StationRequest { doc /* The command it answers. */ }
        attribute commandId : String;
        attribute operatingRevision : Integer;
        attribute phase : SelectionPhase;
    }
    item def SelectionRefused :> StationOutcome, Refusal {
        doc /* A selection that was not admitted. Nothing has changed. */
        ref item request : StationRequest { doc /* The command it answers. */ }
        attribute error : SelectionRefusalReason;
    }
    item def SelectionStatus :> Status {
        doc /* The selection as the supervisor holds it. */
        attribute operatingRevision : Integer {
            doc /* Counts the admitted selections since station start, from 0. */ }
        attribute selection : OperatingSelection;
        attribute availableBands : Band[0..*] ordered {
            doc /* The bands with a working frequency for the OperatingMode of the selection
                 (WstxOperatingSelection::BandFrequency). */ }
        attribute operation : SelectionOperation[0..1];
    }

    attribute def RememberedSelection {
        doc /* A selection saved for the next station start: its OperatingMode, band and dial
             frequency. */
        attribute operatingMode : OperatingMode;
        attribute band : Band;
        attribute nominalHz : Integer[0..1] {
            doc /* The dial frequency; absent in a record taken over from an older file
                 (WstxProfileDocument::'CL-005-17'). */ }
    }
    attribute def SupervisorRecords :> Records {
        doc /* What the supervisor wants saved across the StationRuns.
             lastSelection is shown nowhere. */
        attribute lastSelection : RememberedSelection[0..1] {
            doc /* The latest selection carried out or taken from the radio's dial
                 (WstxStartup::'CL-045-01'); absent before the first. */ }
    }
    item def StationReady :> Status {
        doc /* Whether the station takes commands and reads: true while the supervisor
             serves (WstxStartup::StationRun::serving). The supervisor gives it when the
             station serves and when the StationRun ends; before the first one, web takes the
             station as not ready. */
        attribute ready : Boolean;
    }
    item def StationRunEnds :> Directive {
        doc /* The StationRun ends. */
    }
    item def NewAttempt :> Directive {
        doc /* Try again what has failed with an error after which a part tries nothing by
             itself, so that a halt of the station ends at a Tune or a save of a COM, radio or
             sound setting (WstxRequirements::'FR-029'), but for the halt by a port that did
             not close, which it does not end (WstxCatControl::'CL-009-09'). The supervisor
             gives it to radio control, the capture, the output and the Flex adapter after a
             save that changes the radio's or the sound's configuration, and to the capture, the
             output and the Flex adapter before a Tune (WstxStationAuthority::'CL-006-07'). */
    }

    port def StationOperations {
        doc /* The station boundary: every command and read the operator and the agents give
             the station, every answer and every view the station gives back, and its
             readiness, each typed by the item of the function it belongs to. Web gives every
             feature (WstxStationLink::WireRule), mcp every one but the commands
             AgentBarredCommand names (AgentOperations). Written from the requester's side; the
             supervisor uses the conjugate. A view that names a command by request is that
             command's answer on the port the command came on.
             commands and reads are told apart by the supervisor's checks, not by the kind of
             the item: evaluate, a Read, is among commands, and audioEndpoints, a Command,
             among reads. */
        out abstract item commands[0..*] : StationRequest {
            doc /* A request the supervisor checks (WstxStationAuthority::'CL-006-07'): its
                 function's item, which is also a StationRequest, answered by one answer that
                 names it. */ }
        out abstract item reads[0..*] {
            doc /* A request the supervisor passes unchecked: it carries only its own
                 attributes and is answered by its function's answer. */ }
        in abstract item answers[0..*] {
            doc /* The one answer to one command or read; it names it by its request
                 reference. */ }
        in abstract item views[0..*] {
            doc /* What a function or the supervisor reports, given as
                 WstxStationAuthority::'CL-006-07' says. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }

        out item selectOperatingMode : SelectOperatingMode :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item selectBand : SelectBand :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item selectRow : WstxQsoControl::SelectRow :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item enterCallsign : WstxQsoControl::EnterCallsign :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item callStation : WstxQsoControl::CallStation :> commands {
            attribute :>> kind = CommandKind::keys;
        }
        out item startCQ : WstxQsoControl::StartCQ :> commands {
            attribute :>> kind = CommandKind::keys;
        }
        out item callEnteredStation : WstxQsoControl::CallEnteredStation :> commands {
            attribute :>> kind = CommandKind::keys;
        }
        out item transmitNext : WstxQsoControl::TransmitNext :> commands {
            attribute :>> kind = CommandKind::keys;
        }
        out item resetRepetitions : WstxQsoControl::ResetRepetitions :> commands {
            attribute :>> kind = CommandKind::keys;
        }
        out item stopQSO : WstxQsoControl::StopQSO :> commands {
            attribute :>> kind = CommandKind::stops;
            attribute :>> halt = false;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item chooseNext : WstxQsoControl::ChooseNext :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item editMessage : WstxQsoControl::EditMessage :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item setSignalReport : WstxQsoControl::SetSignalReport :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item setTx1Skip : WstxQsoControl::SetTx1Skip :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item setTx4 : WstxQsoControl::SetTx4 :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item setFrequency : WstxQsoControl::SetAudioOffset :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item setHoldTx : WstxQsoControl::SetHoldTx :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item setCallFirst : WstxQsoControl::SetCallFirst :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item setParity : WstxQsoControl::SetPeriodParity :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item tune : WstxQsoControl::Tune :> commands {
            attribute :>> kind = if enabled ? CommandKind::keys else CommandKind::stops {
                doc /* keys with enabled true, stops with enabled false. */ }
        }
        out item logQSO : WstxQsoControl::LogQSO :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item discardQSO : WstxQsoControl::DiscardQSO :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item resendNewestLogRecord : WstxUdpControl::ResendNewestLogRecord :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item switchAutoOperation : WstxAutoControl::SwitchAutoOperation :> commands {
            attribute commandKind :>> StationRequest::kind =
                if kind == WstxAutoControl::SwitchKind::switchOn ? CommandKind::keys
                else CommandKind::stops {
                doc /* StationRequest::kind, named apart from SwitchAutoOperation::kind: keys with
                     the kind switchOn, stops with switchOff. */ }
        }
        out item evaluate : WstxRankingControl::EvaluateRequest :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item ignore : WstxRankingControl::IgnoreCommand :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item clearIgnore : WstxRankingControl::ClearIgnoreList :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item clearOperatorAlerts : WstxRankingControl::ClearOperatorAlerts :> commands {
            attribute :>> kind = CommandKind::other;
        }
        out item selectOperatingStrategy : WstxStrategies::SelectOperatingStrategy :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item halt : WstxTransmitControl::SystemHalt :> commands {
            attribute commandId :>> WstxTransmitControl::SystemHalt::commandId,
                StationRequest::commandId {
                doc /* One commandId: Tx control's SystemHalt::commandId is that of the
                     StationRequest. */ }
            attribute :>> kind = CommandKind::stops;
        }
        out item findLevel : WstxTransmitControl::FindLevel :> commands {
            attribute :>> kind = CommandKind::keys;
        }
        out item updateFromFile : WstxLogControl::UpdateFromFile :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item applyRecommended : WstxRadioControl::ApplyRecommended :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item saveConfig : WstxProfileAccess::SaveProfile[0..1] :> commands {
            doc /* AgentOperations carries none. */
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item saveShack : WstxProfileAccess::SaveShack[0..1] :> commands {
            doc /* AgentOperations carries none. */
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item createEntry : WstxProfileAccess::CreateEntry :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item updateEntry : WstxProfileAccess::UpdateEntry :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item deleteEntry : WstxProfileAccess::DeleteEntry :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item resetFrequencies : WstxProfileAccess::ResetFrequencies :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item replaceContestFile : WstxProfileAccess::ReplaceContestFile :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item useShippedContests : WstxProfileAccess::UseShippedContests :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item updateMostWanted : WstxProfileAccess::UpdateMostWanted :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item updateCountryFile : WstxProfileAccess::UpdateCountryFile :> commands {
            attribute :>> kind = CommandKind::other;
            @BuildStatus { build = ImplementationStatus::partial; }
        }

        out item readDecodedMessages : WstxReceiveControl::ReadDecodedMessages :> reads;
        out item diagnostics : WstxReceiveControl::ReadDiagnostics :> reads;
        out item receiveStatus : WstxReceiveControl::ReadReceive :> reads;
        out item history : WstxLogControl::ReadLogbook :> reads;
        out item export : WstxLogControl::ExportLogbook :> reads;
        out item exportCabrillo : WstxRankingControl::ExportCabrillo :> reads {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item ranking : WstxRankingControl::ReadRankingLists :> reads;
        out item contests : WstxStrategies::ReadContests :> reads;
        out item audioEndpoints : WstxAudioControl::ListAudioEndpoints :> reads;
        out item udp : WstxUdpControl::ReadUDP :> reads;
        out item clock : WstxStationTime::ReadQuality :> reads;
        out item readOtherStationHearing : WstxHearing::ReadOtherStationHearing :> reads;
        out item dxccEntity : WstxCountryFileControl::DXCCEntityRequest :> reads;

        in item stationRefused : StationRefused :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item selectionAdmitted : SelectionAdmitted :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item selectionRefused : SelectionRefused :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item qsoAnswer : WstxQsoControl::QSOAnswer :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item evaluateAnswer : WstxRankingControl::EvaluateAnswer :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item rankingRefused : WstxRankingControl::RankingRefused :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item contestList : WstxStrategies::ContestList :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item operatingStrategiesRefused : WstxStrategies::OperatingStrategiesRefused :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item receiveRefused : WstxReceiveControl::Refused :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item decodedMessagesPage : WstxReceiveControl::DecodedMessagesPage :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item cursorExpired : WstxReceiveControl::CursorExpired :> answers;
        in item diagnosticsAnswer : WstxReceiveControl::DiagnosticsAnswer :> answers;
        in item receiveReading : WstxReceiveControl::ReceiveReading :> answers;
        in item haltReceipt : WstxTransmitControl::HaltReceipt :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item transmitAnswer : WstxTransmitControl::CommandAnswer :> answers;
        in item updateResult : WstxLogControl::UpdateResult :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item exportedLogbook : WstxLogControl::ExportLogbookAnswer :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item historyPage : WstxLogControl::LogbookRecordsAnswer :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item logRefused : WstxLogControl::LogRefused :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item logFailed : WstxLogControl::LogFailed :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item settingsOutcome : WstxRadioControl::SettingsOutcome :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item settingsRefused : WstxRadioControl::SettingsRefused :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item settingsFailed : WstxRadioControl::SettingsFailed :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item audioEndpointList : WstxAudioControl::AudioEndpointList :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item listRefused : WstxAudioControl::ListFailed :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item saveRefused : WstxProfileAccess::SaveRefused :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item saveFailed : WstxProfileAccess::SaveFailed :> answers {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item udpReading : WstxUdpControl::UDPReading :> answers;
        in item logRecordResent : WstxUdpControl::LogRecordResent :> answers;
        in item resendFailed : WstxUdpControl::ResendFailed :> answers;
        in item cabrilloFile : WstxRankingControl::CabrilloFile :> answers;
        in item cabrilloFailed : WstxRankingControl::CabrilloFailed :> answers;
        in item clockQuality : WstxStationTime::ClockQuality :> answers;
        in item otherStationHearingAnswer : WstxHearing::OtherStationHearingAnswer :> answers;
        in item dxccEntityAnswer : WstxCountryFileControl::DXCCEntityAnswer :> answers;

        in item selection : SelectionStatus :> views;
        in item qso : WstxQsoControl::QSOStatus :> views;
        in item freeSlotStatus : WstxQsoControl::FreeSlotStatus :> views;
        in item auto : WstxAutoControl::AutoActivity :> views;
        in item ranked : WstxRankingControl::RankedList :> views;
        in item decodedFacts : WstxRankingControl::DecodedMessageAnnotation :> views {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item rankingStatus : WstxRankingControl::RankingStatus :> views {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item operatorAlertHistory : WstxRankingControl::OperatorAlertHistory :> views;
        in item operatingStrategiesStatus : WstxStrategies::OperatingStrategiesStatus :> views {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item transmit : WstxTransmitControl::TransmitStatus :> views;
        in item txLevel : WstxTransmitControl::TxLevelStatus :> views;
        in item logAttempt : WstxLogControl::LogAttempt :> views {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item logReadiness : WstxLogControl::LogReadiness :> views;
        in item logSaving : WstxLogControl::LogSaving :> views {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item radio : WstxRadioControl::RadioStatus :> views;
        in item radioReadiness : WstxKeying::RadioReadiness :> views;
        in item nativeSession : WstxFlexControl::SessionStatus :> views;
        in item audio : WstxAudioControl::AudioStatus :> views;
        in item pskSpots : WstxHearing::FeedStatus :> views;
        in item udpReadiness : WstxUdpControl::UDPReadiness :> views;
        in item clockReadiness : WstxStationTime::ClockReadiness :> views;
        in item countryFile : WstxCountryFileControl::CountryFileStatus :> views;
        in item config : WstxProfileAccess::SavedProfile :> views;
        in item shack : WstxProfileAccess::SavedShackSettings :> views {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item savedSharedFiles : WstxProfileAccess::SavedSharedFiles :> views {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item stationReady : StationReady[0..1] {
            doc /* Given to web and to mcp as StationRun says; the browsers' link carries none
                 (WstxStationLink::BrowserOperations). */ }
    }
    interface def StationCommands {
        doc /* The operator's commands and reads, given to the supervisor, and the
             station's answers and views. */
        end requester : StationOperations;
        end station : ~StationOperations;
    }
    enum def AgentBarredCommand {
        doc /* The commands an agent does not give.
             saveConfig: the station config, with the profile, the radio, CAT and PTT, the
             connection, the AudioEndpoints and the receive settings.
             saveShack: the shack's settings, with the callsign, the grid, the UDPTargets
             and the switches of PSK Reporter.
             udpTargets: the collection of the UDPTargets, whose CreateEntry,
             UpdateEntry and DeleteEntry an agent does not give. */
        enum saveConfig;
        enum saveShack;
        enum udpTargets;
    }
    attribute def AgentCollection :> WstxProfileAccess::SettingsCollection {
        doc /* The collections whose members an agent creates, changes and deletes: those
             of SettingsCollection that AgentBarredCommand does not name. */
        assert constraint agentCollections {
            self == WstxProfileAccess::SettingsCollection::operatingStrategies
                or self == WstxProfileAccess::SettingsCollection::wantedList
                or self == WstxProfileAccess::SettingsCollection::txMacros
                or self == WstxProfileAccess::SettingsCollection::workingFrequencies
        }
    }
    item def AgentActive :> Directive {
        doc /* An agent's request is the legacy handshake or has passed every check of the
             MCP endpoint (WstxMcpEndpoint::'CL-012-01'). Mcp gives one for each such request,
             before it answers it or hands it on. */
        @WstxModelBindings::BuildStatus {
            build = WstxModelBindings::ImplementationStatus::target;
        }
    }
    item def MCPContext :> Context {
        doc /* Mcp's context: the station's profile and start, which mcp names to an agent
             (WstxMcpEndpoint::'CL-012-01') and gives in its answers
             (WstxMcpTools::ToolResult). */
        attribute profileId : String { doc /* The profile of the station. */ }
        attribute bootId : String { doc /* The start of the StationRun. */ }
        attribute displayName : String {
            doc /* The station's name (WstxProfileAccess::ProfileConfig::displayName). */ }
    }
    port def AgentOperations :> StationOperations {
        doc /* The station boundary as an agent has it: StationOperations without the
             commands AgentBarredCommand names, its entry commands on the collections of
             AgentCollection only. Written from the agent's side; the supervisor uses the
             conjugate. AgentActive and MCPContext have no answer. */
        out item :>> saveConfig[0];
        out item :>> saveShack[0];
        out item :>> createEntry { attribute :>> collection : AgentCollection; }
        out item :>> updateEntry { attribute :>> collection : AgentCollection; }
        out item :>> deleteEntry { attribute :>> collection : AgentCollection; }
        out item agentActive : AgentActive;
        in item context : MCPContext;
    }
    interface def AgentCommands {
        doc /* An agent's commands and reads, given to the supervisor, and the station's
             answers and views. */
        end requester : AgentOperations;
        end station : ~AgentOperations;
    }
}
