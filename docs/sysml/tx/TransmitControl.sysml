package WstxTransmitControl {
    private import WstxTerms::OperatorAlert;
    private import WstxTerms::Config;
    private import WstxTerms::Status;
    private import WstxTerms::Answer;
    private import WstxTerms::Command;
    private import WstxTerms::Context;
    private import WstxTerms::ADIFBand;
    private import ScalarValues::*;
    private import WstxModeProcessing::OperatingMode;
    private import WstxStationCommands::StationRunEnds;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;

    doc /* The configuration of Tx control, its commands, their answers, and
         what Tx control reports: the transmitter state with its reason, the outcome of
         every request, and the audio drive. The supervisor gives the configuration, Halt
         and the station's facts over TransmitControlPort. SetTune and WithdrawRequest come
         from qso alone, over the operating chain (MessageToSend); the
         operator's starts and Tune reach Tx control that way too. FindLevel comes from the
         supervisor.
         Tx control takes an item when it acts on it at its port, whatever the result. It admits
         a request or a command that none of its refusals refuses, and a TransmitRequest only
         once its Waveform has come (WstxTransmitState::'CL-009-03'). accepted is the answer
         to a request or a command admitted; for a SetTune that switches on it waits for the
         tone (CommandAnswer::accepted). */

    attribute def TransmitConfig :> Config {
        doc /* The configuration of Tx control: what the operator sets of
             transmitting. */
        attribute levels : BandLevel[0..*] {
            doc /* The audio drive of each band, at most one entry for a band. A band has
                 none until the operator has set one or Tx control has found one. */ }
        attribute split : WstxKeying::SplitOperation = WstxKeying::SplitOperation::none {
            doc /* Split operation (WstxTransmitState::SplitRule). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    attribute def TransmitShackConfig :> Config {
        doc /* Tx control's part of the shack's settings (WstxProfileAccess::ShackSettings). */
        attribute tuneSeconds : Integer = 90 {
            doc /* The Tune limit: how long a Tune tone may last. From 1 to 300. */
            @FollowsSource {
                reference = "WSJT-X at BehaviorBaseline: Configuration.cpp, "
                    + "TuneWatchdogTime with its default";
            }
        }
    }
    enum def LevelMode {
        doc /* How the audio drive is set; it follows from the radio.
             manual: the radio gives no ALC reading, or the station does not manage it:
             the operator sets the level.
             automatic: Tx control finds it (FindLevel) and corrects it; the operator sets
             none. */
        enum manual;
        enum automatic;
    }
    attribute def BandLevel {
        doc /* The audio drive of one band. */
        attribute band : ADIFBand;
        attribute levelDb : Integer {
            doc /* The gain Tx control gives its audio, in whole dB, within the range of
                 the audio drive (WstxTxLevel::TxLevel): a lower value turns the audio
                 further down. */ }
    }

    enum def TransmitterCondition {
        doc /* The transmitter state of the station.
             off: the station is not set up to transmit. Nothing is wrong, and it stays
             so until the setup changes.
             notReady: it is set up and cannot transmit now; it names its reason.
             idle: it can transmit, and holds nothing.
             waiting: a request waits for its period.
             keying: Tx control has asked radio control to key the radio, and the audio has not
             started.
             playing: the audio of a transmission runs, or the Tune tone is on.
             checking: a tune waits for the end of radio control's check (CheckDone).
             halting: a Halt waits, at most HaltLimit::haltBoundMs, for radio control's
             Released of its release. */
        enum off;
        enum notReady;
        enum idle;
        enum waiting;
        enum keying;
        enum playing;
        enum checking;
        enum halting;
    }
    enum def NotReadyReason {
        doc /* Why the transmitter is notReady; CL-111-01 says when each applies and which is
             named.
             radioNotReady: radio control does not report ready.
             outputNotReady: the output of audio is not ready, does not open a changed output
             AudioEndpoint and is not failed with unsupportedFormat
             (WstxAudioStreams::OutputFailureReason).
             outputChanged: the output of audio opens the output AudioEndpoint that a change
             named (WstxAudioStreams::OutputStatus::audioEndpointChanged).
             audioFault: the audio failed with an error that trying again cannot cure: the
             output with WstxAudioStreams::OutputFailureReason::unsupportedFormat, or the
             input (TransmitSetup::inputFault). The radio's audio has no status of its own
             for transmitting: such an error shows as this reason alone.
             swrFault: a reading with an SWR at the fault level
             (WstxTxLevel::LevelFinding::swrFaultX10).
             clockNotSynchronized: StationTime is not synchronized.
             Radio control's reasons behind radioNotReady (WstxKeying::RadioReason: a link
             lost, settings not as set, a PTT fault among them), swrFault and audioFault are
             together the reasons why the radio is not usable; TransmitStatus::faultMode says
             whether one of them is a fault. */
        enum radioNotReady;
        enum outputNotReady;
        enum outputChanged;
        enum audioFault;
        enum swrFault;
        enum clockNotSynchronized;
    }
    enum def HaltResult {
        doc /* The result of a Halt.
             stopped: radio control confirmed the release (Released).
             pending: the release is not confirmed. */
        enum pending;
        enum stopped;
    }

    enum def TransmitRefusalReason {
        doc /* Why Tx control refuses a request or a command.
             transmitUnsupported: the transmitter is off.
             notReady: the transmitter is notReady, and TransmitStatus::reason says why.
             busy: a tune is under way or the transmitter is halting; a SetTune or
             FindLevel while a request is held.
             staleRequest: another OperatingMode than the station's.
             clockNotSynchronized, misalignedPeriod, stalePeriod: the start cannot be
             planned (StartWindow).
             packRefused: operatingModes refuses to pack the message (EncodeRefusal).
             frequencyOutOfRange: the TxOffset a SetTune chooses (SetTune::txOffsetHz) lies
             outside the range of WstxTransmitState::TuneTone.
             duplicateSequence: a sequence that is not higher than every one before.
             audioStarted: the audio of the request for the same period and OperatingMode
             has started.
             notAutomatic: a FindLevel while the level is manual (TxLevelStatus::levelMode).
             bandUnknown: a FindLevel while the station's band is unknown (StationBand::band
             absent). */
        enum transmitUnsupported;
        enum audioStarted;
        enum duplicateSequence;
        enum staleRequest;
        enum clockNotSynchronized;
        enum misalignedPeriod;
        enum stalePeriod;
        enum packRefused;
        enum frequencyOutOfRange;
        enum busy;
        enum notReady;
        enum notAutomatic;
        enum bandUnknown;
    }
    enum def TransmitFailureReason {
        doc /* Why a request or a tune that passed Tx control's refusals has failed.
             radioLost: radio control stopped reporting ready, or the station is not set up
             to transmit any more; radio control's RadioReadiness names why.
             audioUnavailable: the output AudioEndpoint did not take the TransmissionAudio.
             outputAudioEndpointLost: the output AudioEndpoint failed.
             audioStalled: the output AudioEndpoint did not report the end in time.
             outputChanged: the output AudioEndpoint changed (WstxPlayback::'CL-009-14'); no
             fault remains after it.
             frequencyOutOfRange: operatingModes packed the message and made no Waveform,
             since its lowest tone lies outside the range of the OperatingMode
             (EncodeFailure); the request was not admitted (WstxTransmitState::'CL-009-03').
             transmitUnsupported, notReady, clockNotSynchronized, staleRequest, stalePeriod:
             after it passed the refusals, the condition of the TransmitRefusalReason of that name
             held: for a request transmitUnsupported, notReady and staleRequest before its
             key, clockNotSynchronized and stalePeriod before its audio started
             (WstxTransmitState::'CL-009-03'); for a tune transmitUnsupported and notReady
             when its check ended (WstxTransmitState::'CL-111-06').
             notReady also when a fault of the capture (TransmitSetup::inputFault) ends a
             request that was keyed or played; and for a tune, when radio control, the output
             or the setup is lost after its key and before its tone plays, and when an SWR
             fault, or a reading that cannot judge the SWR while one lasts, ends it
             (WstxTransmitState::'CL-111-06', WstxTxLevel::'CL-044-21'). */
        enum radioLost;
        enum audioUnavailable;
        enum outputAudioEndpointLost;
        enum audioStalled;
        enum outputChanged;
        enum frequencyOutOfRange;
        enum transmitUnsupported;
        enum notReady;
        enum clockNotSynchronized;
        enum staleRequest;
        enum stalePeriod;
    }
    enum def OutcomeKind {
        doc /* accepted: the request waits for its period.
             replaced: a request admitted after it took its place.
             started: its audio has started.
             completed: its last sample was played, or it had none left
             (WstxTransmitState::'CL-009-03'), and the release asked.
             halted: the station stopped it at once, not at qso's word: a Halt, an SWR fault or
             the end of the StationRun ended it.
             withdrawn: a WithdrawRequest dropped it while it waited.
             refused: one of its refusals held, and nothing has changed
             (WstxTransmitState::'CL-009-03').
             failed: it ended without completing, with a TransmitFailureReason: it passed every
             refusal and its encoding failed, so that it was not admitted
             (frequencyOutOfRange), or it ended after it was admitted, before or after its
             audio started (TransmitOutcome::audioStartUTCMs). */
        @BuildStatus { build = ImplementationStatus::partial; }
        enum accepted;
        enum replaced;
        enum started;
        enum completed;
        enum halted;
        enum refused;
        enum failed;
        enum withdrawn;
    }
    item def TransmitOutcome :> Answer, Status {
        doc /* One step in the life of a request. The first outcome of a request answers it:
             accepted, refused, or failed with frequencyOutOfRange; every later one is given
             unasked, at a step of the request. It names its request by the sequence the
             request carried. */
        ref item request : WstxOperatingChain::TransmitRequest {
            doc /* The request whose step it is. */ }
        attribute outcomeSequence : Integer {
            doc /* Counts the outcomes since station start, from 1. */ }
        attribute requestSequence : Integer {
            doc /* The TransmitRequest::requestSequence of the request. */ }
        attribute kind : OutcomeKind;
        attribute refusal : TransmitRefusalReason[0..1] { doc /* Present for refused. */ }
        attribute failure : TransmitFailureReason[0..1] { doc /* Present for failed. */ }
        attribute audioStartUTCMs : Integer[0..1] {
            doc /* The StationTime at which the audio started. Present for started and
                 completed, and for failed when the audio had started. */ }
    }
    attribute def StartWindow {
        doc /* When a transmission of a period may start. The next period of a parity is
             the earliest period of that parity whose window is open. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: Modulator.cpp (delay_ms), "
                + "TxStartPolicy.hpp (TxStartLatestPeriodFraction)";
        }
        attribute ft8AudioDelayMs : Integer = 500 {
            doc /* The audio delay of FT8: the audio of a transmission that starts on
                 time begins this long after the period start. */ }
        attribute ft4AudioDelayMs : Integer = 300 {
            doc /* The audio delay of FT4, counted to the ramp symbol that leads the
                 waveform. */ }
        attribute latestStartPct : Integer = 75 {
            doc /* The window of a period is open until this share of the period has
                 passed. */ }
    }

    abstract item def TransmitCommand :> Command {
        doc /* A command that Tx control answers with a CommandAnswer. */
    }
    item def SystemHalt :> Command {
        doc /* is: The emergency stop: the station stops at once what it does with the radio
             (WstxStationAuthority::'CL-006-07'); Tx control stops the transmission and a Tune
             tone (WstxTransmitState::'CL-009-16'). The operator issues it with the HALT
             button, the supervisor on a change of the radio's frequency or RadioMode
             (WstxOperatingSelection::'CL-008-20').
             limits: There is one. StopQSO is none. After it nothing transmits by itself
             (WstxTransmitState::'CL-009-16'): the operator starts a QSO, a CQ or AutoOperation
             as usual, in the running program. It ends no fault: a fault halts the station on
             its own (TransmitStatus::faultMode, WstxRequirements::'FR-029'), and each of its
             causes ends by its own act - an error of radio control, of an AudioEndpoint or of
             the Flex adapter's session by a Tune or a save of a COM, radio or sound setting
             (WstxStationAuthority::'CL-006-07'), a port that did not close only by a new start
             of the program (WstxCatControl::'CL-009-09'), an SWR fault only by a Tune tone that
             runs clean (WstxTxLevel::'CL-044-21'). It is best effort: within a bound its
             HaltReceipt says whether the release is confirmed (stopped) or not confirmed yet
             (pending) (WstxTransmitState::'CL-009-16').
             not: [StopQSO]
             source: ours */
        attribute commandId : String {
            doc /* Names the Halt: the commandId of the station's command it comes from
                 (WstxStationCommands::StationRequest), or the one the supervisor makes for a
                 Halt of its own (WstxOperatingSelection::'CL-008-20'). */ }
    }
    item def HaltReceipt :> Answer {
        doc /* The answer to Halt. */
        ref item request : SystemHalt { doc /* The Halt it answers. */ }
        attribute commandId : String { doc /* The SystemHalt::commandId of that Halt. */ }
        attribute haltResult : HaltResult;
    }
    item def SetTune :> TransmitCommand {
        doc /* Switch the Tune tone on or off. Its first aim is to key the transmitter;
             clearing a fault is its second. The tone it switches on is unmodulated and plays
             only after radio control has checked the connection and the transmitter
             (CheckRequest); a check that passes always gives the tone
             (WstxTransmitState::'CL-111-06'). */
        attribute enabled : Boolean;
        attribute txOffsetHz : Integer[0..1] {
            doc /* The TxOffset of the tone; absent: TuneTone::toneHz. */ }
    }
    item def FindLevel :> TransmitCommand {
        doc /* Find the audio drive of the station's band with the Tune tone. It has no part
             in ending an SWR fault: only a Tune tone that runs clean ends one
             (WstxTxLevel::'CL-044-21'), and while one lasts a FindLevel is refused. */ }
    item def WithdrawRequest :> TransmitCommand {
        @BuildStatus { build = ImplementationStatus::target; }
        doc /* Drop a request of the QSO that waits. */
        attribute requestSequence : Integer {
            doc /* The TransmitRequest::requestSequence of the request to drop. */ }
    }
    item def StationOperatingMode :> Context {
        doc /* The station's OperatingMode (WstxOperatingSelection::'CL-008-07'),
             given at station start and at every change. */
        attribute operatingMode : OperatingMode;
    }
    item def StationBand :> Context {
        doc /* The station's band (WstxOperatingSelection::'CL-008-11'), given at
             station start and at every change. */
        attribute band : ADIFBand[0..1] { doc /* Absent while the band is unknown. */ }
    }
    item def TransmitSetup :> Context, Answer {
        doc /* The configuration of Tx control, what the configurations of radio control and
             audio mean for transmitting, and the capture's fault. The supervisor gives it at
             station start, whenever the station config or the shack's settings change and
             whenever inputFault changes, unasked, and as the answer to each LevelFound
             (WstxStationAuthority::'CL-005-14'). */
        ref item levelFound : LevelFound[0..1] {
            doc /* The LevelFound it answers. Absent when it is given at station start or
                 for a changed setting. */ }
        attribute config : TransmitConfig;
        attribute shared : TransmitShackConfig {
            doc /* Tx control's part of the shack's settings. */ }
        attribute configured : Boolean {
            doc /* True when the station is set up to transmit: the profile keys the
                 radio over CAT and names an output AudioEndpoint, or it is a profile of a
                 radio's native network connection (WstxCatControl::'CL-009-12',
                 WstxFlexSession::'CL-013-09'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute inputFault : Boolean {
            doc /* True while the capture reports an error of its input AudioEndpoint that
                 trying again cannot cure (WstxAudioControl::AudioStatus::error
                 unsupportedFormat or invalidBlock), and while the Flex adapter's session is
                 halted (WstxFlexControl::SessionCondition::halted), as the supervisor last had
                 them (WstxInputAudioEndpoint::'CL-008-08', WstxFlexSession::'CL-013-01'). It
                 turns false when the input AudioEndpoint is open again and the session has
                 left halted, each on the NewAttempt of a Tune or of a save of a COM, radio or
                 sound setting (WstxStationAuthority::'CL-006-07'). */ }
        attribute managed : Boolean {
            doc /* True when the radio of the profile is one the station manages. */ }
        attribute powerPct : Integer[0..1] {
            doc /* The output power of the station's band
                 (WstxRadioControl::RadioConfig::powers); absent without one. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def LevelFound :> Command {
        @BuildStatus { build = ImplementationStatus::target; }
        doc /* An audio drive Tx control has found, to be saved as the band's entry of
             TransmitConfig::levels. The supervisor answers with a
             TransmitSetup: with that level when the profile has saved it, with the
             level before when it could not. */
        attribute level : BandLevel;
    }
    item def CommandAnswer :> Answer {
        doc /* The answer to SetTune, WithdrawRequest and FindLevel: one Answer that
             gives the result, the refusal or the failure (WstxTerms::Answer). */
        ref item request : TransmitCommand { doc /* The command it answers. */ }
        attribute accepted : Boolean {
            doc /* True when Tx control admitted the command and, for a SetTune that switches
                 on, once its tone plays. */ }
        attribute refusal : TransmitRefusalReason[0..1] {
            doc /* Present when Tx control refused it. */ }
        attribute failure : TransmitFailureReason[0..1] {
            doc /* Present when Tx control admitted a SetTune that switches on and its tune failed
                 before its tone played (WstxTransmitState::'CL-111-06'). */ }
    }

    item def TransmitStatus :> Status {
        doc /* The status of Tx control at the moment it is given. */
        attribute condition : TransmitterCondition;
        attribute ready : Boolean = condition != TransmitterCondition::off
            and condition != TransmitterCondition::notReady {
            doc /* Whether Tx control is ready: the same on qso's port and on the
                 supervisor's. */ }
        attribute reason : NotReadyReason[0..1] {
            doc /* Present in the state notReady. */ }
        attribute faultMode : Boolean {
            doc /* True while a fault lasts that keys nothing but the Tune tone that tries to
                 end it (WstxRequirements::'FR-029'): an SWR fault or an audio fault applies,
                 or radio control reports blocked (WstxKeying::RadioReadiness::condition). In
                 every state. A Halt and the end of the StationRun leave it as it is.
                 While it is true the station is halted, by an error that trying again cannot
                 cure or by an SWR fault: transmission stops, AutoOperation goes off and the
                 reason is shown; receiving goes on. */ }
        attribute tune : Boolean {
            doc /* True from a SetTune that switches on, or a FindLevel, that is admitted, to
                 the end of its tune: also while radio control checks the radio for it
                 (checking). */ }
        attribute pendingSequence : Integer[0..1] {
            doc /* The request that waits: the next one, else the current one while its
                 audio has not started. Absent without one. */ }
        attribute lastText : String[0..1] {
            doc /* The message last put on the air, as a receiver shows it: that of the
                 transmission whose audio started last. Absent before the first one. */ }
        attribute lastTxOffsetHz : Integer[0..1] {
            doc /* The TxOffset at which lastText went out (WstxTransmitState::'CL-009-07');
                 absent with it. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute lastPeriodUTCMs : Integer[0..1] {
            doc /* The start, in StationTime, of the period of the transmission whose
                 audio started last. Absent before the first one. */ }
        attribute haltResult : HaltResult[0..1] {
            doc /* What the HaltReceipt of the last Halt gave, and stopped after a pending
                 one once the Released of that Halt's release comes
                 (WstxTransmitState::'CL-009-16'); absent before the first Halt of a
                 StationRun. */ }
        attribute refusal : TransmitRefusalReason[0..1] {
            doc /* The latest refusal. Absent after a request or a tone was accepted. */ }
        attribute transmitting : Boolean = condition == TransmitterCondition::playing {
            doc /* True while the audio of a transmission runs or the tone is on. */ }
        attribute onAir : Boolean = condition == TransmitterCondition::keying
            or condition == TransmitterCondition::playing {
            doc /* True from the key asked for a transmission or a tone to the release asked:
                 in keying and playing. */ }
        attribute tuneRemainingSeconds : Integer {
            doc /* What is left of the running tone before its limit, rounded up, counted
                 from the PlayTaken of the tone (WstxTransmitState::'CL-111-06'); 0 without
                 one, also while a tune's check runs. */ }
        item outcomes : TransmitOutcome[0..*] ordered {
            doc /* The latest outcomes, the oldest first. */ }
    }

    enum def ALCKnown {
        doc /* Whether the radio gives its ALC, by the last reading of the meters.
             unknown: no meter has been read.
             available: the last reading held an ALC value.
             unavailable: the last reading held none: the radio refused the ALC reading. */
        enum unknown;
        enum available;
        enum unavailable;
    }
    enum def LevelResult {
        doc /* How the last finding of the level with the Tune tone ended.
             saved: the ALC rose; the level one step below is saved.
             maxWithoutALC: the highest level was reached without it; it is saved.
             noALC: the reading held no ALC value: the radio refused it.
             highSWR: the SWR reached the fault value.
             interrupted: a change of the station's band, or an end of the finding's tone that
             the finding did not make, a Halt among them
             (WstxTxLevel::'CL-044-23').
             metersNotRead: radio control did not read the meters: it refused the reading
             (MeterReadingRefused) or the reading failed (MetersFailed), whose reason
             TxLevelStatus::radioFailure names.
             storageUnavailable: the level found did not come back as saved
             (LevelFound). */
        @BuildStatus { build = ImplementationStatus::partial; }
        enum saved;
        enum maxWithoutALC;
        enum noALC;
        enum highSWR;
        enum interrupted;
        enum metersNotRead;
        enum storageUnavailable;
    }
    enum def LevelWarning :> OperatorAlert {
        doc /* Trouble of the Tx signal that lasts.
             alcHigh: the ALC is high.
             poLow: the output power is far below the output power of the band.
             swrHigh: the SWR is high.
             swrFault: an SWR fault applies: the transmitter is notReady with swrFault
             (WstxTxLevel::'CL-044-14'). */
        enum alcHigh;
        enum poLow;
        enum swrHigh;
        enum swrFault;
    }
    item def TxLevelStatus :> Status {
        doc /* The audio drive and its supervision, given at station start and with every
             change (WstxTxLevel::'CL-044-12'). */
        attribute managed : Boolean { doc /* TransmitSetup::managed. */ }
        attribute levelMode : LevelMode {
            doc /* manual while managed is false or alc is unavailable; automatic
                 otherwise. */ }
        attribute levelDb : Integer {
            doc /* The audio drive that counts; while the level is found or a tone steps up
                 under an SWR fault, the level of the tone. */ }
        attribute saved : Boolean {
            doc /* True when the station's band has an entry in TransmitConfig::levels. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute alc : ALCKnown;
        attribute finding : Boolean {
            doc /* True while the level is found (WstxTxLevel::LevelFinding). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute result : LevelResult[0..1] {
            doc /* Absent before the first finding, while the level is found, while a
                 level a finding found waits for its TransmitSetup, and after a level the
                 operator has set (WstxTxLevel::'CL-044-12'). */ }
        attribute radioFailure : WstxKeying::KeyFailureReason[0..1] {
            doc /* The reason of the last MetersFailed; absent before the first, and after a
                 reading that succeeded or that radio control refused
                 (MeterReadingRefused). */ }
        attribute meters : WstxKeying::MeterReadings[0..1] {
            doc /* The meters as last read; absent before the first reading. */ }
        attribute powerPct : Integer[0..1] {
            doc /* TransmitSetup::powerPct. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute warnings : LevelWarning[0..*] {
            doc /* Every warning that applies; none while there is no trouble. */ }
    }

    port def TransmitControlPort {
        doc /* Written from the supervisor's side; Tx control uses the conjugate.
             Halt is answered by HaltReceipt, which carries the commandId of its Halt; a
             LevelFound of Tx control by a TransmitSetup. StationOperatingMode, StationBand,
             TransmitSetup and StationRunEnds have no answer. TransmitStatus and
             TxLevelStatus are given by Tx control, not asked for. A FindLevel is answered
             at once by one CommandAnswer; one FindLevel is open at a time. */
        out item halt : SystemHalt;
        out item findLevel : FindLevel;
        out item stationOperatingMode : StationOperatingMode;
        out item stationBand : StationBand;
        out item transmitSetup : TransmitSetup;
        out item stationRunEnds : StationRunEnds {
            @BuildStatus { build = ImplementationStatus::target; }
        }
        in item receipt : HaltReceipt;
        in item answer : CommandAnswer;
        in item status : TransmitStatus {
            doc /* The transmitter state, and whether Tx control is ready here. */ }
        in item level : TxLevelStatus;
        in item levelFound : LevelFound {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    interface def TransmitControl {
        doc /* The supervisor commands Tx control, and Tx control reports its
             status. */
        end station : TransmitControlPort;
        end txControl : ~TransmitControlPort;
    }
}
