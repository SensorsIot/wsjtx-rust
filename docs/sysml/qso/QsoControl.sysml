package WstxQsoControl {
    private import WstxTerms::Callsign;
    private import WstxTerms::Grid;
    private import WstxTerms::SignalReport;
    private import WstxTerms::Context;
    private import WstxTerms::Config;
    private import WstxTerms::Status;
    private import WstxTerms::Answer;
    private import WstxTerms::Command;
    private import WstxTerms::Read;
    private import WstxAudioStreams::UTCText;
    private import WstxLogControl::UUID;
    private import WstxStationCommands::Band;
    private import WstxStationCommands::StationRunEnds;
    private import ScalarValues::*;
    private import WstxTransmitControl::TransmitRefusalReason;
    private import WstxTransmitControl::TransmitFailureReason;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModeProcessing::PeriodParity;
    private import WstxModeProcessing::APrioriKnowledge;
    private import WstxModeProcessing::DecodeDepth;
    private import WstxDecodedMessages::SourceIdentity;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelNotes::FollowsSource;

    doc /* What the QSO is given (its context with its configuration from the
         supervisor, and the commands of whoever operates the station) and what qso answers
         and reports. */

    enum def TransmissionStop {
        doc /* Why transmission went off for the QSO or the CQ; the QSO gives each
             (WstxQsoTransmit::TransmissionSwitch). */
        @BuildStatus { build = ImplementationStatus::partial; }
        enum startup;
        enum halt;
        enum qsoCompleted;
        enum qsoCancelled;
        enum txWatchdog;
        enum refused;
        enum radioOrOutputLost;
    }

    port def QSOCommandPort {
        doc /* Written from the side of whoever operates the station: it gives the QSO
             its commands and reads its status; qso uses the conjugate. Every QSOCommand is
             answered by exactly one QSOAnswer that names it (QSOAnswer::request), as
             WstxStandardQso::'CL-010-27' says. Every
             QSOCommand is answered before qso takes another event, but a Tune that qso passes
             on as SetTune: it is answered when Tx control answers that SetTune (CommandAnswer),
             and qso takes other events meanwhile (WstxQsoTransmit::'CL-111-11'). qso takes
             and answers commands at all times. QSOStatus is given
             as WstxStandardQso::'CL-010-26' says. FreeSlotStatus is given at each build
             (WstxHoldTx::'CL-065-01'). */
        @BuildStatus { build = ImplementationStatus::partial; }
        out item selectRow : SelectRow;
        out item enterCallsign : EnterCallsign;
        out item callStation : CallStation;
        out item startCQ : StartCQ;
        out item callEnteredStation : CallEnteredStation;
        out item transmitNext : TransmitNext;
        out item resetRepetitions : ResetRepetitions;
        out item stopQSO : StopQSO {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item chooseNext : ChooseNext;
        out item editMessage : EditMessage;
        out item setSignalReport : SetSignalReport;
        out item setTx1Skip : SetTx1Skip;
        out item setTx4 : SetTx4;
        out item setAudioOffset : SetAudioOffset;
        out item setHoldTx : SetHoldTx;
        out item setCallFirst : SetCallFirst;
        out item setParity : SetPeriodParity;
        out item tune : Tune;
        out item logQSO : LogQSO {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item discardQSO : DiscardQSO {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item answer : QSOAnswer;
        in item status : QSOStatus;
        in item freeSlotStatus : FreeSlotStatus;
    }
    interface def QSOCommands {
        doc /* Whoever operates the station commands the QSO; qso answers each command
             and reports its status. */
        end operator : QSOCommandPort;
        end qso : ~QSOCommandPort;
    }
    port def QSOControlPort :> QSOCommandPort {
        doc /* Written from the supervisor's side; qso uses the conjugate. The supervisor
             gives the QSO the commands of the operator and the agents, the StopQSO of every
             Halt (WstxStationAuthority::'CL-006-07') and, as no other giver does, its context
             (WstxStationAuthority::'CL-005-08'). Before its first QSOContext qso takes no callsign,
             no grid, FT8, an unknown band and the defaults of QSOConfig and QSOShared. */
        out item context : QSOContext;
        out item stationRunEnds : StationRunEnds {
            doc /* The end of the StationRun: the QSO that waits to be logged is given to the
                 log (WstxStandardQso::'CL-085-02'). */ }
    }
    interface def QSOControl {
        doc /* The supervisor gives the QSO its context and the commands of the operator
             and the agents; qso answers each command and reports its status. */
        end station : QSOControlPort;
        end qso : ~QSOControlPort;
    }

    attribute def FreeSlotRange {
        doc /* The lowest and highest Tx offset of a FreeSlot of each OperatingMode: the whole
             signal of the OperatingMode lies within 300 to 2700 Hz, where the passband floor
             of the FreeSlots is fitted (WstxHoldTx::'CL-065-01'). */
        attribute ft8LowHz : Integer = 300;
        attribute ft8HighHz : Integer = 2650;
        attribute ft4LowHz : Integer = 300;
        attribute ft4HighHz : Integer = 2610;
    }

    attribute def QSOConfig :> Config {
        doc /* qso's part of the station config (WstxProfileAccess::StationConfig). */
        attribute activity : Activity = Activity::none {
            doc /* The operator's special activity (WstxSpecialActivities::ActivityInForce). */ }
        attribute qsoExchange : String[0..1] {
            doc /* The QSOExchange of fieldDay and rtty as the operator writes it, one or two
                 words (WstxMessageChoice::'CL-010-12'); absent for every other activity. */ }
        attribute rxOffsetHz : Integer = 1500 { doc /* The Rx offset at station start. */ }
        attribute txOffsetHz : Integer = 1500 { doc /* The Tx offset at station start. */ }
    }

    attribute def TxMacro {
        doc /* A free text the operator keeps for Tx5, the same in every station of the
             shack. */
        attribute text : String {
            doc /* At most FreeText::maxCharacters characters of FreeText::alphabet
                 (WstxModeProcessing::FreeText), in capitals; it stands once in the list. */ }
    }
    attribute def QSOShared {
        doc /* qso's part of the shack's settings (WstxProfileAccess::ShackSettings). */
        attribute autoSeq : Boolean = true {
            doc /* The sequence follows the OtherStation's messages
                 (WstxStandardQso::'CL-010-02'); off, it only offers the next message. */ }
        attribute callFirst : Boolean = true {
            doc /* Call 1st at station start, as the operator last saved it
                 (WstxHoldTx::'CL-010-11'). */ }
        attribute holdTx : Boolean = false {
            doc /* Hold Tx at station start, as the operator last saved it
                 (WstxHoldTx::'CL-010-11'). */ }
        attribute repetitionLimit : Integer = 6 {
            doc /* How often one message is transmitted (WstxQsoTransmit::'CL-039-06'). From 1
                 to 99. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        assert constraint limitRange { repetitionLimit >= 1 and repetitionLimit <= 99 }
        attribute macros : TxMacro[0..*] ordered {
            doc /* The free texts Tx5 offers; at first one, "TNX 73 GL". */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute logQSOAtCompletion : Boolean = true {
            doc /* A completed QSO is logged at its completion; off, one that AutoOperation
                 did not start waits for LogQSO or DiscardQSO (WstxStandardQso::'CL-085-02'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute ft8APEnabled : Boolean = false {
            doc /* The setting Enable AP: in FT8 the decoder tries a-priori decoding
                 (WstxDecode::'CL-007-10'); off until the operator switches it on. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: the Decode menu's Enable AP "
                    + "(actionEnable_AP_FT8 and lft8apon of widgets/mainwindow.cpp; FT8AP of "
                    + "widgets/mainwindow_settings.cpp, off at the first start)";
            }
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute decodeDepth : DecodeDepth = DecodeDepth::deep {
            doc /* The setting Decode depth: how deep the decoder searches. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: the Decode menu's Fast, Normal "
                    + "and Deep (m_ndepth of widgets/mainwindow.cpp; NDepth of "
                    + "widgets/mainwindow_settings.cpp, Deep at the first start)";
            }
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute superFoxToleranceHz : Integer = 50 {
            doc /* The setting F Tol of a Hound: how far from the Rx offset the decoder looks for
                 a SuperFox transmission. From 1 to 100. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: F Tol in FT8 under the Hound "
                    + "(sbFtol of widgets/mainwindow.ui; Ftol_SF of widgets/mainwindow.cpp, 50 "
                    + "at the first start)";
            }
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        assert constraint superFoxToleranceRange {
            superFoxToleranceHz >= 1 and superFoxToleranceHz <= 100 }
        attribute foxVerificationURL : String = "https://www.9dx.cc" {
            doc /* The OTP URL: the address of the service that checks a Fox's code
                 (WstxSpecialActivities::'CL-024-07'). Blank, it is the default. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: OTPUrl of Configuration.cpp, "
                    + "FOXVERIFIER_DEFAULT_BASE_URL of Network/FoxVerifier.hpp";
            }
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute showFoxCodes : Boolean = false {
            doc /* Show OTP messages: a Hound's Band Activity shows the DecodedMessages that
                 carry a Fox's code; off, it hides them (WstxSpecialActivities::'CL-024-07'). */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: ShowOTP of Configuration.cpp, "
                    + "off at the first start";
            }
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }

    item def QSOContext :> Context {
        doc /* qso's configuration and the station's facts that qso uses. The supervisor
             gives them at station start and whenever one changes. */
        attribute config : QSOConfig;
        attribute shared : QSOShared { doc /* qso's part of the shack's settings. */ }
        attribute callsign : Callsign[0..1] { doc /* The profile's callsign. */ }
        attribute grid : Grid[0..1] { doc /* The profile's grid. */ }
        attribute band : Band[0..1] {
            doc /* The station's band (WstxOperatingSelection::'CL-008-11'). */ }
        attribute dialFrequencyHz : Integer[0..1] {
            doc /* The dial frequency radio control confirms; absent without one. */ }
        attribute operatingMode : OperatingMode { doc /* The station's OperatingMode. */ }
    }

    enum def Activity {
        doc /* The special activities of WSJT-X. Each has the number WSJT-X gives it in the
             Status field Special operation: none 0, naVHF 1, euVHF 2, fieldDay 3,
             rtty 4, wwDigi 5, hound 7, arrlDigi 8. */
        @DiffersFromSource {
            what = "WSJT-X also has Fox and Q65 pileup; the station has neither: it never "
                + "operates as a Fox, and Q65 is no OperatingMode of it "
                + "(WstxSpecialActivities::'CL-024-06').";
        }
        enum none;
        enum naVHF;
        enum euVHF;
        enum wwDigi;
        enum arrlDigi;
        enum fieldDay;
        enum rtty;
        enum hound;
    }
    enum def MessageSlot {
        doc /* is: One of the six places Tx1 to Tx6 of OwnStation, each holding the message it
             transmits at one step of a QSO. The operator can edit what is in it. Tx1 holds the
             grid, Tx2 the SignalReport, Tx3 the R and SignalReport, Tx4 RRR or RR73, Tx5 the
             73, Tx6 the CQ.
             source: WSJT-X (Tx1 to Tx6) */
        enum tx1;
        enum tx2;
        enum tx3;
        enum tx4;
        enum tx5;
        enum tx6;
    }
    enum def Tx4Form {
        doc /* The text of Tx4. */
        enum rrr;
        enum rr73;
    }
    enum def SequenceCondition {
        doc /* Where the QSO or the OwnCQ stands (WstxStandardQso::Sequence). */
        enum none { doc /* Neither a QSO nor an OwnCQ since station start. */ }
        enum idle;
        enum calling;
        enum replying;
        enum signalReport;
        enum rogerSignalReport;
        enum rogers;
        enum signoff;
        enum completed;
        enum cancelled;
    }
    enum def Origin {
        doc /* How a QSO was prepared: from a DecodedMessage or from an entered callsign. */
        enum decodedRow;
        enum manualEntry;
    }

    abstract item def QSOCommand :> Command {
        doc /* A command to the QSO. The QSO does what it says and does not ask who
             gave it; only the logging of a QSO tells AutoOperation's starts from the others
             (WstxStandardQso::'CL-085-02'). */
        attribute qsoRevision : Integer {
            doc /* The QSOStatus::qsoRevision the command was issued against
                 (WstxStandardQso::'CL-010-27'). */ }
    }
    item def SelectRow :> QSOCommand {
        doc /* Give the callsign of a DecodedMessage as the DX call; it changes no QSO and no
             transmission (WstxStandardQso::'CL-010-26'). */
        attribute source : SourceIdentity { doc /* The source of the DecodedMessage. */ }
        attribute sequence : Integer {
            doc /* The DecodedMessage::sequence of the DecodedMessage. */ }
    }
    item def EnterCallsign :> QSOCommand {
        doc /* Prepare a QSO from an entered callsign (WstxStandardQso::'CL-010-01'). */
        attribute callsign : Callsign;
        attribute grid : Grid[0..1];
    }
    item def CallStation :> QSOCommand {
        doc /* Start: call the station of a DecodedMessage (WstxQsoTransmit::'CL-111-02'). */
        attribute source : SourceIdentity { doc /* The source of the DecodedMessage. */ }
        attribute sequence : Integer {
            doc /* The DecodedMessage::sequence of the DecodedMessage. */ }
        attribute cqDirectiveConfirmed : Boolean = false {
            doc /* The warning on a CQ not for the station is confirmed
                 (WstxStandardQso::'CL-010-01'). */ }
    }
    item def StartCQ :> QSOCommand {
        doc /* Start: the OwnCQ (WstxQsoTransmit::'CL-111-02'). */ }
    item def CallEnteredStation :> QSOCommand {
        doc /* Start: call an entered callsign (WstxQsoTransmit::'CL-111-02'). */
        attribute callsign : Callsign;
        attribute grid : Grid[0..1];
    }
    item def TransmitNext :> QSOCommand {
        doc /* Start: transmit this message next (WstxQsoTransmit::'CL-111-02'). */
        attribute messageSlot : MessageSlot;
    }
    item def ResetRepetitions :> QSOCommand {
        doc /* Start the repetition count anew (WstxQsoTransmit::'CL-039-06'). */ }
    item def StopQSO :> QSOCommand {
        doc /* is: The operator stops this QSO from proceeding after the current action. It is
             normal operation - the station carries on as before, by hand or with
             AutoOperation, just not with this QSO.
             limits: The supervisor gives one with every Halt (halt); after that one the
             station does not carry on by itself: AutoOperation is off
             (WstxStationAuthority::'CL-006-07').
             not: [SystemHalt]
             source: ours */
        attribute halt : Boolean default false {
            doc /* True for the StopQSO the supervisor gives with a Halt
                 (WstxStationAuthority::'CL-006-07'), false for every other StopQSO
                 (WstxQsoTransmit::'CL-010-03', WstxQsoTransmit::'CL-111-02'). */ }
    }
    item def ChooseNext :> QSOCommand {
        doc /* Make this message due (WstxMessageChoice::'CL-010-12'). */
        attribute messageSlot : MessageSlot;
    }
    item def EditMessage :> QSOCommand {
        doc /* Give a message a new text (WstxMessageChoice::'CL-010-12'). */
        attribute messageSlot : MessageSlot;
        attribute text : String;
    }
    item def SetSignalReport :> QSOCommand {
        doc /* The SignalReport transmitted to the OtherStation
             (WstxMessageChoice::'CL-010-12'). */
        attribute signalReportDb : Integer {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def SetTx1Skip :> QSOCommand {
        doc /* Skip Tx1 (WstxMessageChoice::'CL-010-12'). */
        attribute enabled : Boolean;
    }
    item def SetTx4 :> QSOCommand {
        doc /* The text of Tx4 (WstxMessageChoice::'CL-010-12'). */
        attribute form : Tx4Form;
    }
    item def SetAudioOffset :> QSOCommand {
        doc /* The Rx offset, the Tx offset or both (WstxHoldTx::'CL-010-11'). */
        attribute rxOffsetHz : Integer[0..1] { doc /* Absent: unchanged. */ }
        attribute txOffsetHz : Integer[0..1] { doc /* Absent: unchanged. */ }
    }
    item def SetHoldTx :> QSOCommand {
        doc /* Hold the Tx offset (WstxHoldTx::'CL-010-11'). */
        attribute enabled : Boolean;
    }
    item def SetCallFirst :> QSOCommand {
        doc /* Switch Call 1st on or off (WstxHoldTx::'CL-010-11'). */
        attribute enabled : Boolean;
    }
    item def SetPeriodParity :> QSOCommand {
        doc /* The own parity (WstxHoldTx::'CL-010-11'). */
        attribute parity : PeriodParity;
    }
    item def Tune :> QSOCommand {
        doc /* Switch the Tune tone of Tx control on or off (WstxQsoTransmit::'CL-111-11'). Before
             the tone plays, radio control checks the connection and the transmitter
             (WstxCatControl::'CL-009-11'). */
        attribute enabled : Boolean;
        attribute txOffsetHz : Integer[0..1] {
            doc /* The audio frequency of the tone chosen in the Expert panel; absent: Tx control's
                 own (WstxTransmitControl::SetTune::txOffsetHz). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def LogQSO :> QSOCommand {
        doc /* is: To save a QSO that is QSOCompleted in the logbook. Here it is the command that
             logs the completed QSO that waits (WstxStandardQso::'CL-085-02').
             source: WSJT-X (Log QSO) */ }
    item def DiscardQSO :> QSOCommand {
        doc /* Drop the completed QSO that waits; nothing is logged. */ }

    enum def QSORefusalReason {
        doc /* Why qso refuses a command. A refused command changes nothing.
             qsoActive: a QSO is in progress, which the command would end
             (WstxStandardQso::'CL-011-04').
             noQSO: the command needs a QSO, or a QSO with an OtherStation (EditMessage and
             ChooseNext a QSO or the OwnCQ); StartCQ of a Hound, which transmits no CQ, is
             answered so too.
             rowUnavailable: the DecodedMessage is not one of the current source that qso
             holds.
             rowNotStandard: the DecodedMessage names no OtherStation (no standard message, or an
             unresolved hashed callsign).
             invalidCallsign, invalidGrid: the entered callsign or grid cannot be transmitted.
             invalidMessage: the text cannot be transmitted (WstxMessageEncode::'CL-009-10'), or
             the MessageSlot has none.
             invalidSignalReport: a SignalReport outside SignalReportRange.
             invalidRequest: SetAudioOffset with neither offset.
             outOfRange: a value outside its range.
             profileIncomplete: the profile lacks what the messages need.
             stateConflict: the command does not fit the QSO's state.
             cqDirectiveNotAnswerable: a CQ not for the station, not confirmed.
             transmitUnavailable, busy, clockNotSynchronized: transmission is not
             possible (WstxQsoTransmit::'CL-111-02'); busy also answers a Tune on while one
             is open (WstxQsoTransmit::'CL-111-11').
             transmitRefused: Tx control refused the tone; QSOAnswer::transmitRefusal says
             why.
             logQSOPending: a completed QSO waits to be logged or discarded
             (WstxStandardQso::'CL-085-02').
             staleRevision: the command names another revision than the QSO's present one:
             a command or another event changed QSOStatus after the one it was given on
             (WstxStandardQso::'CL-010-27'). */
        enum qsoActive;
        enum noQSO;
        enum rowUnavailable;
        enum rowNotStandard;
        enum invalidCallsign;
        enum invalidGrid;
        enum invalidMessage;
        enum invalidSignalReport;
        enum invalidRequest;
        enum outOfRange;
        enum profileIncomplete;
        enum stateConflict;
        enum cqDirectiveNotAnswerable;
        enum transmitUnavailable;
        enum busy;
        enum clockNotSynchronized;
        enum transmitRefused;
        enum staleRevision;
        enum logQSOPending {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def QSOAnswer :> Answer {
        doc /* The answer to each command: accepted, refused, or, for a Tune whose tone
             failed, failed. */
        ref item request : QSOCommand { doc /* The command it answers. */ }
        attribute refusal : QSORefusalReason[0..1] {
            doc /* Absent: accepted, or failed (transmitFailure). */ }
        attribute field : String[0..1] { doc /* The value the refusal is about. */ }
        attribute notForStation : String[0..1] {
            doc /* With the refusal cqDirectiveNotAnswerable: the why of
                 WstxRankingControl::CQDirectiveAnswer::notForStation
                 (WstxStandardQso::'CL-010-01'). Absent with every other answer. */ }
        attribute qsoRevision : Integer[0..1] {
            doc /* With an accepted command: QSOStatus::qsoRevision after it
                 (WstxStandardQso::'CL-010-27'). */ }
        attribute transmitRefusal : TransmitRefusalReason[0..1] {
            doc /* With a CallStation or CallEnteredStation accepted, not to wait, while
                 transmission is off and it cannot transmit, and with a start refused by Tx
                 control's reason: the TransmitRefusalReason of that reason
                 (WstxQsoTransmit::'CL-111-02'). With a Tune refused
                 transmitRefused: CommandAnswer::refusal, absent where Tx control gives none
                 (WstxQsoTransmit::'CL-111-11', WstxTransmitState::'CL-111-06'). Absent with
                 every other answer. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute transmitFailure : TransmitFailureReason[0..1] {
            doc /* With a Tune whose SetTune Tx control took and whose tune failed before its
                 tone played: CommandAnswer::failure (WstxQsoTransmit::'CL-111-11'). Absent
                 with every other answer. */ }
    }

    attribute def DialogueEntry {
        doc /* One message of the dialogue (WstxStandardQso::'CL-050-06'). */
        attribute transmitted : Boolean { doc /* Transmitted by the station, else received. */ }
        attribute text : String;
        attribute snrDb : Integer[0..1] { doc /* A received message's SNR, rounded. */ }
        attribute periodStartMs : Integer { doc /* The period of its first time. */ }
        attribute count : Integer { doc /* How often it followed itself. */ }
    }
    constraint def QSOCompleted {
        doc /* is: Both stations have the QSOExchange and its confirmation. WSJT-X then offers to
             log it, and the QSO can then be logged. */
    }
    attribute def QSO {
        doc /* is: A two-way communication between OwnStation and one OtherStation, in which each
             receives the other's callsign and QSOExchange and confirms it. Here it is the QSO
             as qso reports it.
             source: amateur radio usage; WSJT-X; ADIF */
        attribute id : UUID { doc /* The QSO's identity. */ }
        attribute origin : Origin;
        attribute otherCallsign : Callsign[0..1] {
            doc /* The OtherStation; absent once the QSO is cancelled
                 (WstxStandardQso::'CL-011-04'). */ }
        attribute otherGrid : Grid[0..1];
        attribute nextMessageSlot : MessageSlot { doc /* The message due. */ }
        attribute suggestedMessageSlot : MessageSlot[0..1] {
            doc /* With Auto Seq off: the message the sequence would choose. */ }
        attribute tx4 : Tx4Form;
        attribute messages : String[6] ordered {
            doc /* The texts of Tx1 to Tx6; empty for a MessageSlot without text. */ }
        attribute signalReportSent : SignalReport[0..1] {
            doc /* The SignalReport in the last transmitted Tx2 or Tx3, written as
                 WstxMessageChoice::SignalReportRange writes it. */ }
        attribute signalReportRcvd : SignalReport[0..1] {
            doc /* The last SignalReport counted from him, written so. */ }
        attribute qsoExchangeSent : String[0..1] {
            doc /* The QSOExchange of the last transmitted Tx2 or Tx3 as it went on the air:
                 its words after the callsigns and the R. Absent without a special activity
                 that has one (WstxStandardQso::'CL-085-02'). */ }
        attribute qsoExchangeRcvd : String[0..1] {
            doc /* The QSOExchange of the OtherStation's last counted message that carries one,
                 as received, written as qsoExchangeSent (WstxStandardQso::'CL-010-02'). */ }
        attribute dialogue : DialogueEntry[0..*] ordered;
    }
    attribute def OwnCQ {
        doc /* is: OwnStation transmits CQ and no station has answered yet. A QSO begins when a
             station is called or answers. Here it is the OwnCQ as qso reports it.
             limits: It begins at StartCQ (WstxQsoTransmit::'CL-111-02') and is calling until
             StopQSO (WstxStandardQso::'CL-011-04') or the start of its free-text Tx5
             (WstxMessageChoice::'CL-010-12') puts it to idle. It ends when a preparation makes
             a QSO of it or when StartCQ starts a new one. It is no QSO: it is never handed to
             the log, and a QSO's rules do not count it. */
        attribute id : UUID { doc /* The OwnCQ's identity. */ }
        attribute nextMessageSlot : MessageSlot {
            doc /* The message due: Tx6, or Tx5 while the operator has chosen a free text
                 for it (WstxMessageChoice::'CL-010-12'). */ }
        attribute messages : String[6] ordered {
            doc /* The texts of Tx1 to Tx6; Tx1 to Tx4 are empty, Tx5 is empty but for a free
                 text. */ }
        attribute dialogue : DialogueEntry[0..*] ordered {
            doc /* Its own transmissions (WstxStandardQso::'CL-050-06'). */ }
    }
    item def QSOStatus :> Status {
        doc /* qso's status, given as QSOCommandPort says. */
        attribute qsoRevision : Integer {
            doc /* The QSO's revision (WstxStandardQso::'CL-010-27'). */ }
        attribute sequence : SequenceCondition {
            doc /* The state of the QSO or the OwnCQ (WstxStandardQso::Sequence); none while
                 neither was there since station start. */ }
        attribute transmissionOn : Boolean {
            doc /* Transmission is on for the QSO or the CQ
                 (WstxQsoTransmit::TransmissionSwitch): true in its state on, false in off. */ }
        attribute stopCause : TransmissionStop[0..1] {
            doc /* Why transmission went off last; absent while it is on. */ }
        attribute otherCallsign : Callsign[0..1] {
            doc /* The OtherStation's callsign while the QSO is in progress (SequenceCondition
                 replying to signoff); absent otherwise. */ }
        attribute aPriori : APrioriKnowledge {
            doc /* What the decoder is told of the QSO (WstxStandardQso::'CL-010-26'). */ }
        attribute activity : Activity { doc /* The activity in force. */ }
        attribute qsoExchange : String[0..1] {
            doc /* The QSOExchange in force (WstxSpecialActivities::ActivityInForce). */ }
        attribute serial : Integer { doc /* The contest serial transmitted next. */ }
        attribute holdTx : Boolean;
        attribute callFirst : Boolean {
            doc /* Call 1st in force (WstxHoldTx::'CL-010-11'). */ }
        attribute tx1Skip : Boolean;
        attribute parity : PeriodParity { doc /* The own parity. */ }
        attribute signalReportDb : Integer {
            doc /* The SignalReport transmitted to the next OtherStation. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute rxOffsetHz : Integer;
        attribute txOffsetHz : Integer;
        attribute qso : QSO[0..1] {
            doc /* The QSO, from its preparation until the next preparation or StartCQ
                 (WstxQsoTransmit::'CL-111-02'). Absent before the first preparation. */ }
        attribute ownCQ : OwnCQ[0..1] {
            doc /* The OwnCQ, calling or idle, from its start until it ends (OwnCQ); absent
                 otherwise. While no QSO and no OwnCQ was there since station start, both are
                 absent (sequence none). */ }
        attribute pendingStart : PendingStart[0..1] {
            doc /* The start that waits for the QSO in progress to end
                 (WstxQsoTransmit::'CL-111-02'); absent while none waits. */ }
        attribute dxCall : Callsign[0..1] {
            doc /* The DX call the logging programs show (WstxStandardQso::'CL-010-26'). */ }
        attribute dxGrid : Grid[0..1] {
            doc /* The grid that goes with dxCall; absent without one. */ }
        item logQSOPending : WstxOperatingChain::CompletedQSO[0..1] {
            doc /* A completed QSO that waits for LogQSO or DiscardQSO, until it is given to the
                 log or dropped (WstxStandardQso::'CL-085-02'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute repetitionsLeft : Integer {
            doc /* The transmissions left of the message due while transmission is on, 0 while it
                 is off (WstxQsoTransmit::'CL-039-06'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute repetitions : Integer {
            doc /* How often the message due has been transmitted
                 (WstxQsoTransmit::'CL-039-06'). */ }
        attribute stopRefusal : TransmitRefusalReason[0..1] {
            doc /* With stopCause refused: Tx control's refusal, or the TransmitRefusalReason of the
                 name of Tx control's failure (WstxQsoTransmit::'CL-010-03'). */ }
        attribute stopFailure : TransmitFailureReason[0..1] {
            doc /* With stopCause radioOrOutputLost: Tx control's failure, where one is given. */ }
        attribute expired : Boolean {
            doc /* The repetition limit stopped transmission; until the next start. */ }
        attribute busyWith : String[0..1] {
            doc /* The callsign the OtherStation is in another QSO with
                 (WstxStandardQso::'CL-010-28'). */ }
        attribute foxVerification : FoxVerification[0..1] {
            doc /* The latest answer of the service that said verified or invalid
                 (WstxSpecialActivities::'CL-024-07'); absent before the first. */ }
        attribute houndVerified : Boolean {
            doc /* A Fox's code was verified lately (WstxSpecialActivities::'CL-024-07'). */ }
    }

    enum def PendingStartKind {
        doc /* Which start waits (WstxQsoTransmit::'CL-111-02'). */
        enum callStation;
        enum callEnteredStation;
        enum startCQ { doc /* StartCQ, or TransmitNext or ChooseNext of Tx6. */ }
    }
    attribute def PendingStart {
        doc /* A start given while a QSO is in progress, as qso reports it: it waits until that
             QSO ends (WstxQsoTransmit::'CL-111-02'). */
        attribute kind : PendingStartKind;
        attribute otherCallsign : Callsign[0..1] {
            doc /* The station it calls; absent for a CQ. */ }
    }

    enum def FoxCheckResult {
        doc /* What the service said of a Fox's code (WstxSpecialActivities::'CL-024-07'). */
        enum verified;
        enum invalid;
    }
    attribute def FoxVerification {
        doc /* One answer of the service that checks a Fox's code, as qso reports it. */
        attribute callsign : Callsign { doc /* The Fox that transmitted the code. */ }
        attribute periodStartUTC : UTCText { doc /* The period of the code's DecodedMessage. */ }
        attribute offsetHz : Integer {
            doc /* 750 for a SuperFox, else the MeasuredOffset of the code's DecodedMessage,
                 rounded. */ }
        attribute result : FoxCheckResult;
    }
    item def FoxVerificationQuery :> Read {
        doc /* Ask the service whether a Fox's code is valid: one HTTP GET of
             <QSOShared::foxVerificationURL>/check/<callsign>/<time>/<code>.text, the
             callsign percent-encoded, the time the UTC date of the PCClock and the hour,
             minute and second of the period start of the code's DecodedMessage, written
             YYYY-MM-DDThh:mm:ssZ, the code its six digits; with the headers User-Agent
             "WSTX-Rust/<version> (+https://github.com/SensorsIot/wsjtx-rust)", where <version>
             is the version of the program, and Accept for any media type. A redirect is
             followed unless it leads from https to http. The service's certificate is
             checked (WstxSpecialActivities::'CL-024-07'). Nothing else is sent. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/FoxVerifier.cpp (the URL, the "
                + "headers, NoLessSafeRedirectPolicy)";
        }
        @DiffersFromSource {
            what = "WSJT-X ignores errors of the service's certificate (ignoreSslErrors in "
                + "Network/FoxVerifier.cpp); the station checks it, and a failed check gives "
                + "the Fox as not verified (WstxSpecialActivities::'CL-024-07').";
        }
        @DiffersFromSource {
            what = "WSJT-X sends its own User-Agent (http_user_agent: WSJT-X, its version and "
                + "the platform); the station sends the User-Agent of its other requests to a "
                + "service (WstxClubLog::MostWantedQuery), since it is not WSJT-X "
                + "(WstxSpecialActivities::'CL-024-07').";
        }
        attribute callsign : Callsign;
        attribute periodStartUTC : UTCText;
        attribute code : String { doc /* Six digits. */ }
    }
    item def FoxVerificationAnswer :> Answer {
        doc /* The service's answer: its HTTP status and the first 1024 bytes of its body. */
        ref item request : FoxVerificationQuery { doc /* The query it answers. */ }
        attribute status : Integer;
        attribute body : String;
    }
    port def FoxVerificationPort {
        doc /* Written from qso's side; the service uses the conjugate. Each query goes on a
             request of its own, over HTTPS, and its answer comes on it; several may be open.
             A query without an answer within WstxSpecialActivities::FoxVerificationLimits
             gets none. */
        out item query : FoxVerificationQuery;
        in item answer : FoxVerificationAnswer;
    }
    interface def FoxVerificationLink {
        doc /* qso asks the service that checks a Fox's code. */
        end qso : FoxVerificationPort;
        end service : ~FoxVerificationPort;
    }

    attribute def FreeSlot {
        doc /* is: A stretch of the audio in which no station was heard, free for OwnStation to
             transmit in.
             limits: The Tx offsets from loHz up to, and not including, hiHz.
             not: [MessageSlot, period] */
        attribute loHz : Integer;
        attribute hiHz : Integer;
    }
    item def FreeSlotStatus :> Status {
        doc /* The FreeSlots of one build (WstxHoldTx::'CL-065-01'). */
        attribute atUTCMs : Integer { doc /* The StationTime of the build. */ }
        attribute operatingMode : OperatingMode;
        attribute rxParity : PeriodParity { doc /* The judged parity. */ }
        attribute qsoOrCQ : Boolean {
            doc /* A QSO is in progress or the OwnCQ is calling. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute periods : Integer { doc /* The number of counted periods. */ }
        attribute freeSlots : FreeSlot[0..*] ordered { doc /* Ascending and disjoint. */ }
        attribute offsets : FreeSlotGridOffset[0..*] ordered {
            doc /* Every offset of the grid within FreeSlotRange of the OperatingMode, ascending, as
                 the build judged it. */ }
    }
    attribute def FreeSlotGridOffset {
        doc /* One offset of the grid of the FreeSlots as a build judged it
             (WstxHoldTx::'CL-065-01'). */
        attribute txOffsetHz : Integer;
        attribute levelDb : Integer[0..1] {
            doc /* Its level in whole dB, negative below the floor; absent without a counted
                 period. */ }
        attribute decoded : Boolean {
            doc /* Its signal overlaps a station decoded in a counted period. */ }
    }

}
