package WstxSpecialActivities {
    private import WstxTerms::Limits;
    private import ScalarValues::*;
    private import WstxQsoPart::QSOService;
    private import WstxQsoControl::Activity;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* The special activities of WSJT-X in a QSO: the activity in force, the Hound,
         and the contest serial. */

    attribute def ActivityInForce {
        doc /* The special activity a QSO runs under; its rules stand in CL-024-06. */
        attribute activity : Activity { doc /* The activity in force. */ }
        attribute qsoExchange : String[0..1] {
            doc /* QSOConfig::qsoExchange under fieldDay and rtty, whichever gives the
                 activity; absent for every other activity. */ }
    }

    requirement <'CL-024-06'> 'The activity in force' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, qso MUST keep the activity in force (ActivityInForce) as
             the contest in force or QSOConfig::activity gives it.
             While a contest is in force the activity in force is the contest's activity
             (WstxStrategies::ContestActivity::activity), and none for a contest without one;
             otherwise it is QSOConfig::activity of the latest QSOContext. Under fieldDay and
             rtty the QSOExchange is
             always QSOConfig::qsoExchange, also under a contest. qso takes the contest's
             (WstxStrategies::ContestActivity: inForce, activity) over ActivitySharePort at
             station start and with each change, as operatingStrategies last gave it. The change
             comes as settings and has no refusal of its own. When hound becomes the activity
             in force the Hound starts, and it ends when another activity takes its place
             (CL-024-04).
             hound with the OperatingMode FT4 is none.
             The station never operates as WSJT-X's Fox, and never as its Q65 pileup, since Q65
             is no OperatingMode of the station: Activity has no such activity. */
        require 'CL-024-04' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxStrategySelection::'CL-097-10' {
            in :>> operatingStrategies = backend.operating.operatingStrategies;
            in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-024-015'> 'The activity in force kept' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def ActivitySource {
            enum configActivity;
            enum contestActivity {
                doc /* A contest in force whose activity differs from QSOConfig::activity. */ }
            enum contestWithoutActivity;
        }
        enum def HoundOperatingMode {
            enum ft8;
            enum ft4 { doc /* Needs QSOConfig::activity hound: the activity in force is none. */ }
        }
        in source : ActivitySource default ActivitySource::configActivity {
            ref varies :> qso.activity.activity; }
        in houndMode : HoundOperatingMode default HoundOperatingMode::ft8 {
            ref varies :> qso.operations.context.operatingMode; }
        objective { verify 'CL-024-06'; }
    }

    requirement <'CL-024-04'> 'The Hound' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* While the Hound is the activity in force, qso MUST run each QSO as WSJT-X's
             Hound does (ActivityInForce, CL-024-06); it starts when hound becomes the activity
             in force and ends when another activity, or FT4, takes its place.
             The Hound of WSJT-X, without automation: FT8 only (a change to FT4 ends it,
             CL-024-06); it
             transmits in the second period with Hold Tx on and transmits only Tx1 and Tx3; it
             transmits no CQ (noQSO).
             A Hound sets the own parity to odd and Hold Tx on when it becomes the activity in
             force, and a QSO in progress goes to Tx1 unless Tx3 is due.
             A CallStation is refused stateConflict when its DecodedMessage is not FT8, its period
             starts at :15 or :45, or it is another Hound's R and SignalReport; a multi-message
             DecodedMessage names no OtherStation (rowNotStandard).
             ChooseNext and TransmitNext of another MessageSlot than Tx1 and Tx3 are stateConflict;
             the Hound's parity is WstxHoldTx::'CL-010-11''s.
             Its Tx follows its own rules. When a
             request for a new period is planned, TransmitStatus::tune is false, Tx1 is due
             and Tx is below 999 Hz, Tx goes to a random whole offset from 1000 Hz to
             2998 Hz, as WSJT-X's Hound draws it. After the Fox's SignalReport, standard or inside
             a multi-message, Tx3 carries
             the SNR of the Fox's DecodedMessage and goes on the Fox's frequency, a repeat 300 Hz
             above it (Fox at or below 600 Hz) or below it, a repeated SignalReport back on it.
             While TransmitStatus::tune is true only the Fox's frequency is noted.
             The Fox's RR73 to the profile's callsign, standard or inside a multi-message,
             completes the QSO, which is then QSOCompleted (WstxStandardQso::Sequence).
             The Hound's limits (CL-111-10) apply from when hound becomes the activity in force
             until the Hound ends, for each QSO the Hound runs: the calling limit while
             its Tx1 is due, the reply limit from each SignalReport of the Fox the Hound counts
             for that QSO. While the Hound runs, each Fox's code it decodes is checked
             (CL-024-07). */
        require 'CL-111-10' { in :>> qso = qso; in :>> backend = backend; }
        require 'CL-024-07' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: HoundTransmissionPolicy.cpp "
                + "(planClassicTxStart, planFoxReportReply); widgets/mainwindow.cpp, "
                + "hound_reply and the Hound's Tx frequency (bounded from 1000 to 2999)";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-024-011'> 'A Hound works the Fox' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def FoxMessage {
            enum signalReport { doc /* Stands for the SignalReport inside a multi-message. */ }
            enum rr73 { doc /* Stands for the RR73 inside a multi-message. */ }
            enum otherStationsRr73;
        }
        enum def TxLow {
            enum atOrAbove999;
            enum below999 { doc /* Needs Tx1 due: before the Fox's SignalReport. */ }
        }
        enum def FoxRepeat { enum none; enum signalReportAgain; }
        enum def FoxHz {
            enum above600;
            enum atOrBelow600 { doc /* Needs a repeated SignalReport. */ }
        }
        enum def HoundStart {
            enum inForceBefore;
            enum becomesActive {
                doc /* During a QSO in progress without Tx3 due: Tx1 due. */ }
            enum becomesActiveTx3Due {
                doc /* During a QSO in progress with Tx3 due: Tx3 stays due. */ }
        }
        in fox : FoxMessage default FoxMessage::signalReport {
            ref varies :> qso.decodedMessages.decodedMessage;
        }
        in tune : Boolean default false { ref varies :> qso.txControl.status; }
        in txLow : TxLow default TxLow::atOrAbove999 {
            ref varies :> qso.operations.setAudioOffset.txOffsetHz; }
        in repeat : FoxRepeat default FoxRepeat::none {
            ref varies :> qso.decodedMessages.decodedMessage;
        }
        in foxHz : FoxHz default FoxHz::above600 {
            ref varies :> qso.decodedMessages.decodedMessage;
        }
        in houndStart : HoundStart default HoundStart::inForceBefore {
            ref varies :> qso.operations.context.config.activity;
            ref variesToo :> qso.activity.activity; }
        objective { verify 'CL-024-04'; }
    }

    requirement <'CL-111-10'> 'The Hound\'s limits' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* qso MUST switch a Hound's transmission off at its limits (HoundLimits;
             WstxQsoTransmit::TransmissionSwitch).
             While the Hound calls with Tx1, transmission goes off with txWatchdog when the
             calling limit ends: it runs from the last start other than ResetRepetitions while
             Tx1 is due, HoundLimits::callingMs long.
             After the Fox's SignalReport Tx3 stays due, and transmission goes off with
             txWatchdog when the reply limit ends without the Fox's RR73: it runs from the moment
             the Fox's SignalReport is counted, HoundLimits::replyPeriods periods of the
             OperatingMode long; a start (ResetRepetitions too) ends it, and the next
             SignalReport of the Fox starts it again.
             A start is one that WstxQsoTransmit::'CL-111-02' accepts for the Hound's QSO
             while that QSO can transmit (WstxQsoTransmit::TransmissionSwitch::canStart).
             The Hound's limits do not set expired.
             When the repetition limit stops the Hound's transmission (txWatchdog with
             expired, WstxQsoTransmit::'CL-039-06'), the Hound's QSO in progress gets Tx1
             due at that stop. */
        assume WstxQsoTransmit::'CL-111-02' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxQsoTransmit::'CL-039-06' { in :>> qso = qso; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def HoundLimits :> Limits {
        doc /* The limits of a Hound at which the stop rule is judged. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Hound's reply timeout and its "
                + "calling limit";
        }
        attribute callingMs : Integer = 300000 {
            doc /* How long after the last start other than ResetRepetitions the Hound calls
                 with Tx1. */ }
        attribute replyPeriods : Integer = 11 {
            doc /* How many periods Tx3 waits for the Fox's RR73 after his SignalReport. */ }
    }

    verification <'TC-111-016'> 'The Hound stopped at a limit' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def HoundTrigger {
            enum callingLimit; enum replyLimit; enum startDuringWait; enum resetDuringCalling;
            enum repetitionLimit;
        }
        in trigger : HoundTrigger default HoundTrigger::callingLimit {
            ref varies :> qso.time; ref variesToo :> qso.operations.callEnteredStation;
            ref variesAlso :> qso.operations.resetRepetitions;
            ref variesAsWell :> qso.operations.context.shared.repetitionLimit; }
        objective { verify 'CL-111-10'; }
    }

    requirement <'CL-024-07'> 'A Fox\'s code checked' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* While the Hound is the activity in force, qso MUST ask the service at
             QSOShared::foxVerificationURL for each Fox's code it decodes whether the code is
             valid, and report what the service says (FoxVerificationLimits,
             QSOStatus::foxVerification, QSOStatus::houndVerified).
             Each query names the station, not WSJT-X, in its User-Agent, as the station's
             other requests to a service do (FoxVerificationQuery), and qso checks the
             service's certificate: a query whose certificate fails the check gives the Fox as
             not verified, as one whose service cannot be reached.
             A code is in a DecodedMessage that Rx control publishes: a free text of a Fox, its
             callsign of 2 to 6 letters and digits, a full stop and six digits ('K8R.920749'),
             or the verification of a SuperFox, '$VERIFY$', its callsign of 2 to 13 letters,
             digits and slashes and six digits (WstxDecode::'CL-007-16'). A code 000000 is
             asked nothing. For each other code qso gives one FoxVerificationQuery, at once;
             nothing else goes to the service, and nothing goes there while another activity
             is in force.
             An answer with a status from 200 to 299 whose body ends with ' VERIFIED' gives
             verified, one whose body ends with ' INVALID' gives invalid, and
             QSOStatus::foxVerification names the Fox, the period, the offset and the result. Every
             other answer, an error of the connection, a certificate that fails the check and
             no answer within FoxVerificationLimits::answerMaxMs change nothing and are shown
             nowhere.
             QSOStatus::houndVerified is true from a verified answer until the first whole
             UTC minute of StationTime before which no verified answer came in the minute; it
             is false at station start and when the Hound ends (CL-024-04).
             The DecodedMessages that carry a code are given as all others; the page hides
             them unless QSOShared::showFoxCodes is on, and always those with the code
             000000. */
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp "
                + "processSFoxVerification, handleVerifyMsg, on_the_minute and "
                + "updateHoundVerificationStyle (m_houndVerified); Network/FoxVerifier.cpp "
                + "(formatDecodeMessage, httpFinished, the transfer timeout)";
        }
        @DiffersFromSource {
            what = "WSJT-X writes the verified or invalid line into its decoded text and into "
                + "ALL.TXT; the station reports the answer in QSOStatus, which the page shows "
                + "(CL-024-07).";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def FoxVerificationLimits :> Limits {
        doc /* The bound of a query to the service that checks a Fox's code (CL-024-07). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: FOXVERIFIER_DEFAULT_TIMEOUT_MSEC of "
                + "Network/FoxVerifier.hpp";
        }
        attribute answerMaxMs : Integer = 5000 {
            doc /* A query whose answer has not come within this gets none. */ }
    }

    verification <'TC-024-016'> 'A Fox\'s code checked by the service' {
        subject qso : QSOService;
        @CaseLevel { level = 3; }
        enum def CodeForm {
            enum superFox;
            enum foxFreeText;
            enum zeroCode { doc /* The code 000000: no query. */ }
        }
        enum def ServiceAnswer {
            enum verified;
            enum invalid;
            enum nothingShown {
                doc /* Stands for another body, a status outside 200 to 299, an error, a
                     certificate that fails the check and no answer within
                     FoxVerificationLimits::answerMaxMs, which change nothing alike. */ }
        }
        enum def CheckActivity {
            enum hound;
            enum other { doc /* No query. */ }
        }
        enum def SinceVerified {
            enum withinMinute;
            enum minutePassed {
                doc /* Needs verified: a whole minute passes without one, houndVerified
                     false. */ }
        }
        in form : CodeForm default CodeForm::superFox {
            ref varies :> qso.decodedMessages.decodedMessage; }
        in answer : ServiceAnswer default ServiceAnswer::verified {
            ref varies :> qso.foxVerification.answer; }
        in activity : CheckActivity default CheckActivity::hound {
            ref varies :> qso.operations.context.config.activity; }
        in since : SinceVerified default SinceVerified::withinMinute { ref varies :> qso.time; }
        objective { verify 'CL-024-07'; }
    }

    requirement <'CL-085-03'> 'The contest serial' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, qso MUST keep the contest serial transmitted next
             (QSOStatus::serial) and count it up once for each QSO the log takes under a
             contest activity.
             The serial transmitted next counts up by one at the first hand-over of a QSO under a
             contest activity (every activity but none and hound) when the log takes it
             (WstxStandardQso::'CL-085-02'): a LogAnswer or a CompletedQSOFailed; a QSO it
             refuses (CompletedQSORefused) leaves the serial, and the next OtherStation gets
             the same. The serial counts up when that answer, naming that QSO's CompletedQSO,
             comes; messages made before it keep the serial they were made with.
             Without a contest it starts at 1 at station start.
             While a contest is in force the serial transmitted next is 1 plus the highest serial
             transmitted (stx) of the QSOs of the ContestTimes in the logbook, also of those handed
             over and not yet saved, and 1 when there is none; a restart goes on from
             there.
             A QSO that waits to be logged (WstxStandardQso::'CL-085-02') counts nothing until
             the log takes it: meanwhile the next QSO transmits the same serial. */
        assume WstxLogbook::'CL-010-04' { in :>> log = backend.log; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-085-007'> 'The contest serial counted' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def SerialActivity {
            enum none { doc /* Stands for hound, which counts no serial alike. */ }
            enum contest;
        }
        enum def SerialAnswer {
            enum accepted {
                doc /* A LogAnswer; stands for a CompletedQSOFailed, which counts alike. */ }
            enum refused { doc /* Needs a contest activity. */ }
        }
        in answer : SerialAnswer default SerialAnswer::accepted {
            ref varies :> qso.completed.answer; ref variesToo :> qso.completed.refused; }
        in activity : SerialActivity default SerialActivity::none {
            ref varies :> qso.operations.context.config.activity; }
        objective { verify 'CL-085-03'; }
    }
}
