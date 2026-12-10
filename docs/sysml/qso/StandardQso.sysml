package WstxStandardQso {
    private import WstxTerms::Limits;
    private import ScalarValues::*;
    private import WstxQsoPart::QSOService;
    private import WstxQsoControl::SequenceCondition;
    private import WstxOperatingChain::CompletedQSO;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* The standard QSO: how it is prepared, how it goes on message by message, how
         it ends and how it reaches the log. */

    requirement <'CL-010-01'> 'A QSO prepared from a DecodedMessage or a callsign' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* qso MUST prepare a QSO from a DecodedMessage or an entered callsign when a
             command asks for it, or from the first OtherStation that calls OwnStation on the
             OwnCQ while Call 1st is on, and switch transmission neither on nor off for a
             preparation by EnterCallsign.
             EnterCallsign prepares; CallStation and CallEnteredStation prepare as part of their
             start (WstxQsoTransmit::'CL-111-02'); Call 1st prepares from an OtherStation that
             calls OwnStation. A preparation from a DecodedMessage, by CallStation or Call 1st,
             is a selection. A DecodedMessage qso does not hold, or of another source than the
             current one, is refused rowUnavailable; qso holds at least the DecodedMessages Rx
             control keeps (WstxKeptDecodedMessages::DecodedMessageLimits::keptMinDecodedMessages).
             A DecodedMessage whose message names no OtherStation (no standard, nonstandard, Field
             Day, RTTY Roundup or EU VHF message with a callsign as OtherStation; an OtherStation
             that is an unresolved hash; a DXpedition message) is refused rowNotStandard. Without
             the profile's callsign or a grid of at least 4 characters the preparation is refused
             profileIncomplete. An OtherStation's callsign that LogRecord::call does not allow is
             refused invalidCallsign. An entered callsign is taken without blanks at its ends and in
             capitals; it must have 1 to 13 characters, no "<" or ">", and give a message set with
             the profile's callsign (WstxMessageChoice::'CL-010-12'), otherwise invalidCallsign. An
             entered grid is a Maidenhead locator of 4 or 6 characters, otherwise invalidGrid.
             The QSO gets: a new identity (WstxLogControl::UUID); the OtherStation's callsign;
             his grid (from a DecodedMessage: its grid when it carries a valid one, else the grid
             of the QSO in progress with the same OtherStation; from an entry: exactly the grid
             entered); the SignalReport (from a DecodedMessage its SNR brought into
             WstxMessageChoice::SignalReportRange; from an entry the SignalReport set); the Tx4
             form (WstxMessageChoice::TxFourDefault); the activity in force; the six messages
             (WstxMessageChoice::'CL-010-12'); the message due by its first MessageSlot, and the
             state of that message (CL-010-02).
             The first MessageSlot, by the classing of CL-010-02: a DecodedMessage not to the
             profile's callsign gives Tx1, and Tx2 while Tx1 is skipped
             (WstxMessageChoice::'CL-010-12'); a DecodedMessage to the profile's callsign gives
             Tx2 for his grid or a message without QSOExchange, Tx3 for his SignalReport, Tx4 for
             his R and SignalReport, Tx5 for his RRR, RR73 or 73; an entry gives Tx1, and Tx2
             while Tx1 is skipped.
             A selection moves Rx and sets the own parity (WstxHoldTx::'CL-010-11'); the
             DecodedMessage itself is never counted again as an OtherStation message; a
             DecodedMessage to the profile's callsign is the first entry of the new QSO's
             dialogue, which else starts empty, and gives its SignalReport as signalReportRcvd
             and its QSOExchange as qsoExchangeRcvd.
             A preparation of the OtherStation of the QSO in progress keeps the QSO: its identity,
             dialogue, Tx4 form, busyWith, each text already transmitted, and, once a Tx2 or Tx3
             was transmitted, the SignalReport; from a DecodedMessage its state and message due
             come from that DecodedMessage, from an entry they stay.
             While a QSO is in progress, which only the ends of CL-011-04 end, EnterCallsign of
             another OtherStation is refused qsoActive, and a CallStation or CallEnteredStation
             of another OtherStation waits until it ends (WstxQsoTransmit::'CL-111-02').
             A preparation while the OwnCQ runs ends the OwnCQ, and the QSO takes its place; with
             transmission on, the QSO's message due goes in the CQ's next own period, whichever of
             EnterCallsign, CallStation, CallEnteredStation and Call 1st prepared it.
             A station that cannot transmit prepares QSOs as any other.
             A CQ not for the station is refused unless the command confirms it: for a
             CallStation, qso asks ranking ReadCQDirective with the DecodedMessage's sequence
             (WstxRankingControl::CQDirectivePort), after the DecodedMessage is found and before
             every other check, and takes the CQDirectiveAnswer that names that ReadCQDirective.
             A CQDirectiveAnswer with notForStation refuses it cqDirectiveNotAnswerable, with its
             why as QSOAnswer::notForStation, unless cqDirectiveConfirmed is true; nothing is
             prepared. An answer without notForStation, also for a DecodedMessage ranking does
             not keep, lets the preparation go on. Whether a CQ is for the station is
             WstxValueOrder::'CL-039-03''s. Call 1st asks nothing.
             Call 1st: while Call 1st (QSOStatus::callFirst, WstxHoldTx::'CL-010-11') and
             Auto Seq are on and the OwnCQ is calling with transmission on, the first of the
             DecodedMessages Rx control publishes, in their order (DecodedMessage::sequence), that
             is in the station's OperatingMode, to the profile's callsign exactly (not as a
             hash), from a callsign, in the other parity, not counted, whose message is a grid or
             a SignalReport, is prepared from that DecodedMessage with the refusals of a
             CallStation, and transmission stays on: the QSO begins in signalReport or
             rogerSignalReport.
             A refused preparation passes to the next OtherStation that calls OwnStation. A
             message that continues a QSO (R and SignalReport, RRR, RR73, 73), a hashed or
             nonstandard OtherStation that calls OwnStation and later OtherStations that call it
             change nothing; Call 1st off leaves the CQ calling until a start.
             The refusals, each list in this order; the first that applies is the answer.
             CallStation and Call 1st: rowUnavailable; cqDirectiveNotAnswerable; rowNotStandard;
             stateConflict of a Hound (WstxSpecialActivities::'CL-024-04'); profileIncomplete
             (no callsign, then no grid of 4 characters); profileIncomplete, invalidCallsign and
             outOfRange of euVHF (WstxMessageChoice::'CL-010-12'; outOfRange for a serial beyond
             2047); invalidCallsign (no message set, or a callsign LogRecord does not allow).
             EnterCallsign: invalidCallsign (its form); invalidGrid; profileIncomplete (no
             callsign); invalidCallsign (no message set, or a callsign LogRecord does not allow);
             profileIncomplete (no grid); the refusals of euVHF; qsoActive. CallEnteredStation:
             the list of EnterCallsign but qsoActive. Of neighbours, rowUnavailable and
             cqDirectiveNotAnswerable cannot both apply: ranking is asked only of a
             DecodedMessage that is found. Every other pair of neighbours can both apply. */
        require WstxMessageChoice::'CL-010-12' { in :>> qso = qso; in :>> backend = backend; }
        require WstxValueOrder::'CL-039-03' { in :>> ranking = backend.operating.ranking; }
        require 'CL-010-02' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Call 1st (the auto-respond period "
                + "and the direct auto-respond candidate of widgets/mainwindow.cpp)";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-007-001'> 'A QSO prepared' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def PrepareTrigger {
            enum callStation;
            enum enterCallsign;
            enum callEnteredStation {
                doc /* Needs the same OtherStation in progress: the QSO kept, its message due
                     unchanged. */ }
            enum callFirst {
                doc /* Needs the OwnCQ calling with transmission on and the grid or SignalReport
                     of an OtherStation that calls OwnStation, to the profile's callsign. */ }
            enum callFirstNoAnswer {
                doc /* Stands for Call 1st or Auto Seq off, a message that continues a QSO and a
                     hashed or nonstandard OtherStation that calls OwnStation, which prepare
                     nothing alike. */ }
            enum callFirstOfTwo {
                doc /* Needs two OtherStations that call OwnStation: the first in the
                     DecodedMessages' order is prepared. */ }
        }
        enum def QSOBefore {
            enum noQSOInProgress {
                doc /* Stands for no QSO since station start, a completed or cancelled
                     QSO and the idle OwnCQ, which the rules treat alike. */ }
            enum anotherInProgress {
                doc /* Needs EnterCallsign: refused qsoActive, the QSO in progress kept. */ }
            enum sameOtherStationInProgress;
            enum ownCQCalling {
                doc /* Needs transmission on: the QSO takes the CQ's next own period. */ }
        }
        enum def Addressee {
            enum toOther; enum toMeGrid; enum toMeSignalReport; enum toMeRogerSignalReport;
            enum toMeRr73 {
                doc /* Stands for RRR, RR73 and 73, which the classing treats alike. */ }
        }
        enum def TransmissionBefore {
            enum off;
            enum on {
                doc /* Needs the OwnCQ calling or the same OtherStation in progress: transmission
                     stays on. */ }
        }
        enum def CQDirectiveOutcome {
            enum notLeftToOthers {
                doc /* Stands for a CQ for the station, a DecodedMessage ranking does not keep
                     and a DecodedMessage that is no CQ, which the rule treats alike. */ }
            enum leftToOthersConfirmed {
                doc /* A CQ that ranking leaves to others, with cqDirectiveConfirmed. */ }
        }
        enum def DecodedMessageGrid {
            enum valid;
            enum noValidGrid {
                doc /* Needs the same OtherStation in progress: his grid is kept. */ }
            enum noValidGridNewOtherStation {
                doc /* A DecodedMessage without a valid grid of an OtherStation not in progress:
                     otherGrid absent. */ }
        }
        in trigger : PrepareTrigger default PrepareTrigger::callStation {
            ref varies :> qso.operations.callStation; ref variesToo :> qso.operations.enterCallsign;
            ref variesAlso :> qso.operations.callEnteredStation;
            ref variesAsWell :> qso.decodedMessages.decodedMessage;
            ref variesFurther :> qso.operations.context.shared.callFirst; }
        in before : QSOBefore default QSOBefore::noQSOInProgress {
            ref varies :> qso.operations.enterCallsign; ref variesToo :> qso.operations.callStation;
            ref variesAlso :> qso.operations.startCQ; }
        in addressee : Addressee default Addressee::toOther {
            ref varies :> qso.decodedMessages.decodedMessage;
        }
        in tx1Skip : Boolean default false { ref varies :> qso.operations.setTx1Skip.enabled; }
        in operatingMode : OperatingMode :> qso.operations.context.operatingMode
            default OperatingMode::ft8;
        in transmission : TransmissionBefore default TransmissionBefore::off {
            ref varies :> qso.operations.callStation; ref variesToo :> qso.operations.startCQ; }
        in cqDirective : CQDirectiveOutcome default CQDirectiveOutcome::notLeftToOthers {
            ref varies :> qso.cqDirective.answer;
            ref variesToo :> qso.operations.callStation.cqDirectiveConfirmed; }
        in decodedMessageGrid : DecodedMessageGrid default DecodedMessageGrid::valid {
            ref varies :> qso.decodedMessages.decodedMessage;
        }
        objective { verify 'CL-010-01'; }
    }

    requirement <'CL-010-02'> 'The QSO goes on message by message' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* qso MUST take a QSO on with each counted message of the OtherStation, and
             complete it, as Sequence says.
             An OtherStation message counts when it is a DecodedMessage in the station's
             OperatingMode, from the
             OtherStation's callsign (a hashed callsign filled with it counts), to the profile's
             callsign, decoded in a period of the parity other than the own (a DecodedMessage Rx
             control publishes for that period), not counted before (one DecodedMessage once; a
             second DecodedMessage of the same period and text is the same message), while the QSO
             is in progress. Messages of other stations, of the own parity, of another
             OperatingMode, and anything while no QSO is in progress change no sequence. While the
             QSO is in progress it shows whether its OtherStation is in another QSO (CL-010-28): it
             starts that with the QSO in progress and ends it with the QSO, for the OtherStation of
             this QSO, from the DecodedMessages Rx control publishes for each period. The classing
             of his messages, taken alike by the first MessageSlot and Call 1st (CL-010-01) and the
             counting: his grid is a grid, his SignalReport a SignalReport, his R and SignalReport
             an R and SignalReport, his RRR or RR73 a roger, his 73 a 73. Under naVHF, wwDigi and
             arrlDigi his grid counts as a SignalReport and his R and grid as an R and SignalReport;
             under fieldDay his Field Day QSOExchange counts as a SignalReport, with R as an R and
             SignalReport, and under rtty his RTTY Roundup QSOExchange likewise; under euVHF his EU
             VHF message likewise, which counts only from the OtherStation's hash to the profile's
             callsign's
             hash. Every other message counts as without an activity. His RRR, RR73 and 73 count as
             a roger and a
             73 under every activity. A Field Day, RTTY Roundup or EU VHF QSOExchange under
             another activity than its own counts as no message.
             The state of a QSO that is not completed or cancelled is the state of its
             message due: Tx1 replying, Tx2 signalReport, Tx3 rogerSignalReport, Tx4 rogers, Tx5
             signoff.
             The OwnCQ is no QSO: its state is calling while it runs, whatever its message due,
             and idle once it has ended (CL-011-04).
             The message due is set by the rules of the requirements: a preparation, its
             first MessageSlot and Call 1st (CL-010-01), a choice (WstxMessageChoice::'CL-010-12':
             ChooseNext and TransmitNext), a CQ start (WstxQsoTransmit::'CL-111-02': Tx6), Tx1
             skipped (WstxMessageChoice::'CL-010-12'), the Hound's rules
             (WstxSpecialActivities::'CL-024-04'), the Hound's Tx1 at the repetition limit
             (WstxSpecialActivities::'CL-111-10'), and the reply rule. The state follows
             the message due of the same QSO (QSO::nextMessageSlot) at the event that sets
             it, whichever of these rules sets it.
             The reply rule: while Auto Seq (QSOShared::autoSeq) and transmission are on,
             a counted message sets the message due in every state of a QSO in progress
             (replying, signalReport, rogerSignalReport, rogers and signoff): his grid gives
             Tx2, his SignalReport Tx3, his R and SignalReport Tx4 and his roger
             Tx5; in rogerSignalReport
             his 73 gives Tx5, and in rogers his 73 completes the QSO. So an earlier message he
             repeats late in the QSO steps the message due back to the one that answers it.
             Every other pair of state and message changes nothing.
             While Auto Seq is off a counted message changes no state and no message due; the
             message the sequence would choose is offered (QSO::suggestedMessageSlot) until a
             message is chosen, except a step to completed or to the message already due.
             While transmission is off a counted message changes no state and no message due.
             Every counted message enters the dialogue (CL-050-06); its SignalReport becomes
             signalReportRcvd, brought into WstxMessageChoice::SignalReportRange (a
             DecodedMessage carries a SignalReport of up to 231), and its contest QSOExchange
             qsoExchangeRcvd, whatever Auto Seq and transmission are.
             A message due that changes before the audio of the next transmission starts is
             the one transmitted; one counted after that start is transmitted in the next own
             period.
             The QSO completes at the outcome started (the TransmitOutcome that names
             that request) of a Tx5 transmitted in signoff or of a Tx4 RR73 transmitted in
             rogers, or at his 73 in rogers by the reply rule; the QSO is then QSOCompleted.
             Then transmission goes off (qsoCompleted) and the QSO is
             handed over (CL-085-02). A transmission withdrawn or refused, or halted or failed
             before its audio started, completes nothing. When a completion and a
             new message due come at one event, the QSO completes. */
        require 'CL-085-02' { in :>> qso = qso; in :>> backend = backend; }
        require 'CL-050-06' { in :>> qso = qso; in :>> backend = backend; }
        require 'CL-010-28' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume WstxTransmitState::'CL-009-03' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        assume WstxMessageChoice::'CL-010-12' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxQsoTransmit::'CL-111-02' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxSpecialActivities::'CL-024-04' {
            in :>> qso = qso; in :>> backend = backend; }
        assume WstxSpecialActivities::'CL-111-10' {
            in :>> qso = qso; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: DecodedMessageReaction.cpp, "
                + "planProcessMessage and the plan of the auto sequence; for the classing its "
                + "branch for a "
                + "grid in the fourth word and its EU VHF, RTTY and Field Day branches";
        }
        @DiffersFromSource {
            what = "WSJT-X answers his 73 in rogerSignalReport (its RogerReport) with Tx3 "
                + "again until its Tx watchdog stops it (DecodedMessageReaction.cpp, "
                + "planProcessMessage); the station answers it with one 73 and completes, by "
                + "the reply rule of CL-010-02 (in rogerSignalReport his 73 gives Tx5).";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp, the start "
                + "of a transmission: its first 73 or RR73 (m_sentFirst73) logs the QSO "
                + "(scheduleLogQso) and switches Tx off (auto_tx_mode)";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def Sequence {
        doc /* What qso works on: none before the first QSO or OwnCQ, the OwnCQ calling or
             idle, a QSO in progress, completed or cancelled. A state is reported as the
             literal of SequenceCondition of its name (QSOStatus::sequence). wholeQSO,
             notInProgress and inProgress only group: wholeQSO every state, notInProgress none,
             idle, calling, completed and cancelled, inProgress replying, signalReport,
             rogerSignalReport, rogers and signoff; each exists so that one transition leaves
             all its inner states. inProgress is left for notInProgress only by the completion
             and by qsoCancelled (CL-011-04); stepReplying to stepSignoff lead from inProgress to
             one of its inner states. A new QSO or the OwnCQ starts only from notInProgress.
             dueCondition, completionDue, handOverDue, callingEnd and qsoEnd apply for one event:
             from the event the rule they name finds until that event is taken; none applies at
             station start.
             An event in a state that has no transition for it changes no state. What qso
             gives whatever the state stands on no transition: the QSOStatus after every
             change (CL-010-26), the answer to every command
             (QSOCommandPort), the refusals of the commands, the dialogue, signalReportRcvd and
             qsoExchangeRcvd, the offer of Auto Seq off, the messages made anew, the Rx and Tx
             offsets, the DX call, FreeSlotStatus, PackRequest, and the CompletedQSO of a QSO
             that waited, given by LogQSO, by the next completion or at StationRunEnds
             (CL-010-01, CL-010-02,
             WstxMessageChoice::'CL-010-12', WstxHoldTx::'CL-010-11', CL-050-06, CL-085-02,
             WstxQsoTransmit::'CL-111-02', WstxHoldTx::'CL-065-01'). */
        ref part qso : QSOService;
        attribute dueCondition : SequenceCondition[0..1] {
            doc /* For an event at which a rule of CL-010-02's state rule sets the message due
                 and the state follows it, the state of that message; absent for every other
                 event, for ChooseNext on a cancelled QSO, of Tx6 on a completed QSO or of Tx5
                 on the OwnCQ, and for an event with completionDue. */ }
        attribute completionDue : Boolean := false {
            doc /* True for an event that completes the QSO: the outcome started of its
                 Tx5 in signoff or of its Tx4 RR73 in rogers, his 73 in rogers by the reply
                 rule (CL-010-02); the Fox's RR73 to the profile's callsign
                 (WstxSpecialActivities::'CL-024-04'). False for every other event. */ }
        attribute handOverDue : Boolean := false {
            doc /* True with completionDue when the QSO was not handed over before, and
                 QSOShared::logQSOAtCompletion is on, AutoOperation started it or StationRunEnds
                 has come (CL-085-02); false otherwise. */ }
        attribute callingEnd : Boolean := false {
            doc /* True for an event that ends the OwnCQ: StopQSO (CL-011-04) and the outcome
                 started of its free-text Tx5 (WstxMessageChoice::'CL-010-12'). False for
                 every other event. */ }
        attribute qsoEnd : Boolean := false {
            doc /* True for an event that cancels a QSO in progress: StopQSO (CL-011-04).
                 False for every other event. */ }

        entry; then wholeQSO;
        state wholeQSO {
            doc /* Groups every state; it has no meaning of its own. */
            entry; then notInProgress;
            state notInProgress {
                doc /* Groups none, idle, calling, completed and cancelled; it has no meaning of
                     its own. */
                entry; then none;
                state none;
                state idle;
                state calling;
                state completed;
                state cancelled;

                transition callingEnded first calling accept when callingEnd then idle;
            }
            state inProgress {
                doc /* Groups replying, signalReport, rogerSignalReport, rogers and signoff; it
                     has no meaning of its own. */
                state replying;
                state signalReport;
                state rogerSignalReport;
                state rogers;
                state signoff;
            }

            transition completedHandedOver first inProgress
                accept when completionDue and handOverDue
                do send new CompletedQSO() via qso.completed then notInProgress.completed;
            transition completedQuietly first inProgress
                accept when completionDue and not handOverDue then notInProgress.completed {
                doc /* A QSO already handed over, and a QSO that waits to be logged
                     (CL-085-02). */ }
            transition qsoCancelled first inProgress accept when qsoEnd
                then notInProgress.cancelled;
            transition dueCalling first notInProgress
                accept when dueCondition == SequenceCondition::calling then notInProgress.calling;
            transition stepReplying first inProgress
                accept when dueCondition == SequenceCondition::replying then inProgress.replying;
            transition stepSignalReport first inProgress
                accept when dueCondition == SequenceCondition::signalReport
                then inProgress.signalReport;
            transition stepRogerSignalReport first inProgress
                accept when dueCondition == SequenceCondition::rogerSignalReport
                then inProgress.rogerSignalReport;
            transition stepRogers first inProgress
                accept when dueCondition == SequenceCondition::rogers then inProgress.rogers;
            transition stepSignoff first inProgress
                accept when dueCondition == SequenceCondition::signoff then inProgress.signoff;
            transition dueReplying first notInProgress
                accept when dueCondition == SequenceCondition::replying then inProgress.replying;
            transition dueSignalReport first notInProgress
                accept when dueCondition == SequenceCondition::signalReport
                then inProgress.signalReport;
            transition dueRogerSignalReport first notInProgress
                accept when dueCondition == SequenceCondition::rogerSignalReport
                then inProgress.rogerSignalReport;
            transition dueRogers first notInProgress
                accept when dueCondition == SequenceCondition::rogers then inProgress.rogers;
            transition dueSignoff first notInProgress
                accept when dueCondition == SequenceCondition::signoff then inProgress.signoff;
        }
    }

    verification <'TC-007-010'> 'The QSO goes on' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def GoOnTrigger {
            enum otherStationMessage;
            enum transmissionStarted {
                doc /* The outcome started of a Tx5 in signoff or of a Tx4 RR73 in rogers:
                     the QSO completes, whatever outcome follows. */ }
            enum transmissionNotStarted {
                doc /* Stands for the outcomes withdrawn and refused, and halted and failed
                     before the audio started, which complete nothing alike. */ }
        }
        enum def GoOnState {
            enum rogers; enum replying; enum signalReport; enum rogerSignalReport; enum signoff;
        }
        enum def MessageKind {
            enum seventyThree; enum grid; enum signalReport; enum rogerSignalReport;
            enum roger { doc /* Stands for RRR and RR73, which the classing treats alike. */ }
            enum other {
                doc /* Stands for a free text and a QSOExchange of another activity's family,
                     which count as no message alike. */ }
        }
        enum def ClassingActivity {
            enum none;
            enum gridQSOExchange {
                doc /* Stands for naVHF, wwDigi and arrlDigi; needs his grid: a SignalReport. */ }
            enum qsoExchangeFamily {
                doc /* Stands for fieldDay and rtty; needs his QSOExchange: a SignalReport. */ }
            enum euVHF { doc /* Needs his EU VHF message from his hash: a SignalReport. */ }
            enum euVHFOtherHash {
                doc /* An EU VHF message from another hash: not counted. */ }
        }
        enum def CountedMessage {
            enum otherStation;
            enum notCounted {
                doc /* Stands for another station, the own parity, another OperatingMode, the
                     same DecodedMessage again and his message while the QSO is completed or
                     calling,
                     which change no sequence alike. */ }
        }
        enum def CountedMoment { enum beforeAudio; enum afterAudio; }
        enum def Tx4Sent {
            enum rrr;
            enum rr73 {
                doc /* Needs the trigger transmissionStarted: a Tx4 RR73 in rogers completes
                     the QSO at its start. */ }
        }
        in trigger : GoOnTrigger default GoOnTrigger::otherStationMessage {
            ref varies :> qso.decodedMessages.decodedMessage;
            ref variesToo :> qso.txControl.outcome; }
        in qsoState : GoOnState default GoOnState::rogers {
            ref varies :> qso.operations.callStation;
            ref variesToo :> qso.decodedMessages.decodedMessage; }
        in messageKind : MessageKind default MessageKind::seventyThree {
            ref varies :> qso.decodedMessages.decodedMessage; }
        in tx4 : Tx4Sent default Tx4Sent::rrr { ref varies :> qso.operations.setTx4.form; }
        in autoSeq : Boolean :> qso.operations.context.shared.autoSeq default true;
        in startBefore : Boolean default true { ref varies :> qso.operations.callStation; }
        in otherStation : CountedMessage default CountedMessage::otherStation {
            ref varies :> qso.decodedMessages.decodedMessage;
        }
        in moment : CountedMoment default CountedMoment::beforeAudio {
            ref varies :> qso.decodedMessages.decodedMessage; }
        in activity : ClassingActivity default ClassingActivity::none {
            ref varies :> qso.operations.context.config.activity; ref variesToo :> qso.activity; }
        objective { verify 'CL-010-02'; }
    }

    requirement <'CL-010-26'> 'The QSO\'s status given' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, qso MUST give its status (QSOStatus) at station start,
             before it takes any command, and again after each change of one of its values,
             with the decoder's context in QSOStatus::aPriori as the QSO, the offsets and
             the activity in force stand, and take a SelectRow as the DX call only. Each of its
             readers reads it alike: the page, an agent and AutoOperation.
             Each value is given as the process that keeps it last set it: the QSO, the OwnCQ
             and the sequence (CL-010-01, CL-010-02, CL-011-04, WstxMessageChoice::'CL-010-12'),
             transmission (WstxQsoTransmit::'CL-010-03'), the pending start
             (WstxQsoTransmit::'CL-111-02'), the repetitions
             (WstxQsoTransmit::'CL-039-06'), the OtherStation's other QSO (CL-010-28), the
             offsets, Hold Tx, Call 1st and the parity (WstxHoldTx::'CL-010-11'),
             the activity in force (WstxSpecialActivities::'CL-024-06'), the serial
             (WstxSpecialActivities::'CL-085-03'), the dialogue (CL-050-06), the Hound's own
             parity, Hold Tx and Tx (WstxSpecialActivities::'CL-024-04'), the QSO that
             waits (CL-085-02) and the
             revision (CL-010-27); the profile's callsign as the latest QSOContext gives it.
             Whether the OtherStation answered, and whether an own transmission of the QSO
             started, the dialogue shows (QSO::dialogue, WstxStandardQso::'CL-050-06');
             why transmission went off, QSOStatus::stopCause with stopRefusal or stopFailure.
             The DX call (QSOStatus::dxCall and dxGrid), which udp gives the logging programs as
             theirs, is the callsign of the latest SelectRow's DecodedMessage with the grid that
             message carries, or the OtherStation of the latest preparation with his grid,
             whichever came last; a StartCQ when it starts or goes on with an OwnCQ, at once or
             as the pending start (WstxQsoTransmit::'CL-111-02'), and an end that cancels a QSO
             in progress (CL-011-04) clear both, and a grid not carried is absent. SelectRow
             changes nothing else: no QSO, no OwnCQ, no pending start, no offset, no parity and
             no transmission, whether the station transmits or receives. It is refused, in this
             order, rowUnavailable and rowNotStandard, as a preparation is (CL-010-01); the two
             cannot both apply.
             QSOStatus::aPriori carries the profile's callsign and the OtherStation's (absent
             without a QSO), his grid, the step by the sequence (replying, signalReport,
             rogerSignalReport and rogers as their names; signoff and completed signoff; every
             other state calling), rxOffsetHz and txOffsetHz, ft8APEnabled as the shack's
             setting Enable AP gives it (QSOShared::ft8APEnabled of the latest QSOContext),
             decodeDepth and superFoxToleranceHz as the shack's settings Decode depth and F Tol
             give them (QSOShared::decodeDepth and superFoxToleranceHz),
             the activity in force, and cqOnly true when more than CQOnlyRule::afterS have
             passed since transmission was last on or Tx control transmitted or tuned
             (TransmitStatus::transmitting, TransmitStatus::tune), or none of these happened
             since station start, by the TransmitStatus values Tx control gave. It names the
             OtherStation as WstxModeProcessing::StationCallsigns::otherCallsign. */
        assume 'CL-010-01' { in :>> qso = qso; in :>> backend = backend; }
        assume 'CL-010-02' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxQsoTransmit::'CL-010-03' { in :>> qso = qso; in :>> backend = backend; }
        assume 'CL-011-04' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxHoldTx::'CL-010-11' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxMessageChoice::'CL-010-12' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxSpecialActivities::'CL-024-06' {
            in :>> qso = qso; in :>> backend = backend; }
        assume WstxQsoTransmit::'CL-039-06' { in :>> qso = qso; in :>> backend = backend; }
        assume 'CL-085-02' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxSpecialActivities::'CL-085-03' {
            in :>> qso = qso; in :>> backend = backend; }
        assume 'CL-010-28' { in :>> qso = qso; in :>> backend = backend; }
        assume 'CL-050-06' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxSpecialActivities::'CL-024-04' {
            in :>> qso = qso; in :>> backend = backend; }
        assume 'CL-010-27' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxTransmitState::'CL-111-01' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp, "
                + "m_dateTimeLastTX while m_transmitting, m_auto or m_tune, and lapcqonly";
        }
        @DiffersFromSource {
            what = "WSJT-X's single click on a decoded message changes nothing, and its DX call "
                + "is that of the QSO; the station's click gives the logging programs the "
                + "clicked callsign as the DX call ('CL-010-26').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def CQOnlyRule {
        doc /* The time since transmission was last on after which cqOnly is true. */
        attribute afterS : Integer = 300;
    }

    verification <'TC-010-012'> 'The status given' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def Step {
            enum calling {
                doc /* Stands for no QSO, the OwnCQ, an idle CQ and a cancelled QSO,
                     which give the step calling alike. */ }
            enum replying; enum signalReport; enum rogerSignalReport; enum rogers;
            enum signoff { doc /* Stands for a completed QSO, which gives signoff alike. */ }
        }
        enum def SinceTransmission {
            enum within {
                doc /* Stands for transmission on, a transmission and a tune within
                     CQOnlyRule::afterS, which give cqOnly false alike. */ }
            enum beyond {
                doc /* Stands for more than CQOnlyRule::afterS and for nothing since station
                     start, which give cqOnly alike. */ }
        }
        in step : Step default Step::calling {
            ref varies :> qso.operations.startCQ; ref variesToo :> qso.operations.callStation;
            ref variesAlso :> qso.decodedMessages.decodedMessage; }
        enum def DXCallSource {
            enum selectRow {
                doc /* Stands for a SelectRow with and without a QSO in progress, with
                     transmission on and off, which change nothing else alike. */ }
            enum preparation;
            enum cleared { doc /* Needs StartCQ or a QSO cancelled: both absent. */ }
        }
        in sinceTransmission : SinceTransmission default SinceTransmission::within {
            ref varies :> qso.txControl.status; ref variesToo :> qso.time; }
        in dxCall : DXCallSource default DXCallSource::selectRow {
            ref varies :> qso.operations.selectRow; ref variesToo :> qso.operations.callStation;
            ref variesAlso :> qso.operations.stopQSO; }
        objective { verify 'CL-010-26'; }
    }

    requirement <'CL-010-27'> 'A QSO command taken against its revision' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* When the QSO is given a command (QSOCommand), qso MUST
             hand it to the process it is for and answer it with that process's answer only
             while it names the present revision of the QSO, and refuse it as stale
             otherwise; the course ends with the answer (QSOAnswer).
             The revision (QSOStatus::qsoRevision) is 0 at station start and goes up by one
             for each accepted command, also one that changes nothing, and by one for each
             other event that changes a value of QSOStatus other than aPriori: a counted
             message, a TransmitOutcome or TransmitStatus, the repetition limit, a QSOContext
             (CL-010-26). It goes up once per command or event, however many values it
             changes; the revision itself is no such value. So a command given on a QSOStatus
             that is not the present one is refused as stale.
             A command names the revision it was issued against (QSOCommand::qsoRevision).
             One that names another revision than the present is refused staleRevision, with
             the field qsoRevision, and changes nothing; StopQSO, SelectRow and a Tune off are
             refused so only when they name a later revision than the present. This check
             comes before every other refusal of the command, and the first that applies is the
             answer; it can apply with each of them. The answer to an accepted
             command names the revision after it (QSOAnswer::qsoRevision).
             The commands go to: SelectRow CL-010-26; EnterCallsign CL-010-01; CallStation, StartCQ,
             CallEnteredStation and TransmitNext WstxQsoTransmit::'CL-111-02'; ResetRepetitions
             WstxQsoTransmit::'CL-039-06'; StopQSO CL-011-04; ChooseNext,
             EditMessage, SetSignalReport, SetTx1Skip and SetTx4 WstxMessageChoice::'CL-010-12';
             SetAudioOffset, SetHoldTx, SetCallFirst and SetPeriodParity WstxHoldTx::'CL-010-11';
             Tune WstxQsoTransmit::'CL-111-11'; LogQSO and DiscardQSO
             CL-085-02. Each is answered by the answer of that process to that command. */
        require 'CL-010-01' { in :>> qso = qso; in :>> backend = backend; }
        require 'CL-010-26' { in :>> qso = qso; in :>> backend = backend; }
        require WstxQsoTransmit::'CL-111-02' { in :>> qso = qso; in :>> backend = backend; }
        require WstxQsoTransmit::'CL-039-06' { in :>> qso = qso; in :>> backend = backend; }
        require 'CL-011-04' { in :>> qso = qso; in :>> backend = backend; }
        require WstxMessageChoice::'CL-010-12' { in :>> qso = qso; in :>> backend = backend; }
        require WstxHoldTx::'CL-010-11' { in :>> qso = qso; in :>> backend = backend; }
        require WstxQsoTransmit::'CL-111-11' { in :>> qso = qso; in :>> backend = backend; }
        require 'CL-085-02' { in :>> qso = qso; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-010-013'> 'A command against a changed QSO' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def RevisionNamed {
            enum present;
            enum exemptEarlier {
                doc /* StopQSO, SelectRow or a Tune off against an earlier revision, which the
                     rule treats alike: accepted. */ }
            enum exemptLater {
                doc /* StopQSO, SelectRow or a Tune off against a later revision: refused
                     staleRevision. */ }
        }
        enum def RevisionTrigger {
            enum acceptedCommand {
                doc /* Stands for an accepted command that changes values of QSOStatus and one
                     that changes nothing, which raise the revision by one alike. */ }
            enum refusedCommand {
                doc /* A command the process it is for refuses: the revision stays. */ }
            enum statusEvent {
                doc /* An event that changes values of QSOStatus other than aPriori: a counted
                     message, a TransmitOutcome or TransmitStatus, the repetition limit or a
                     QSOContext; stands for one that changes one value and one that changes
                     several, which raise the revision by one alike. */ }
            enum aPrioriOnly {
                doc /* Needs cqOnly to turn true when CQOnlyRule::afterS have passed: only
                     aPriori changes, and the revision stays. */ }
        }
        in revision : RevisionNamed default RevisionNamed::present {
            ref varies :> qso.operations.stopQSO.qsoRevision;
            ref variesToo :> qso.operations.tune.qsoRevision;
            ref variesAlso :> qso.operations.selectRow.qsoRevision; }
        in trigger : RevisionTrigger default RevisionTrigger::acceptedCommand {
            ref varies :> qso.operations.chooseNext;
            ref variesToo :> qso.decodedMessages.decodedMessage;
            ref variesAlso :> qso.txControl.outcome; ref variesAsWell :> qso.txControl.status;
            ref variesFurther :> qso.operations.context; ref variesMore :> qso.time; }
        objective { verify 'CL-010-27'; }
    }

    requirement <'CL-050-06'> 'The dialogue of the QSO' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* qso MUST enter each counted message of the OtherStation and each own transmission
             of the QSO whose audio started in the dialogue of the QSO
             (QSO::dialogue), and each own transmission of the OwnCQ in its dialogue
             (OwnCQ::dialogue).
             An own transmission enters it at its outcome started (the TransmitOutcome
             started of a request of that QSO or OwnCQ); the entries stand oldest first.
             A message equal to the newest entry of its direction counts that entry up, unless
             a new count closed that entry (WstxQsoTransmit::'CL-039-06'); it keeps its first
             period and takes the latest SNR that is not absent.
             Only the newest DialogueLimits::maxEntries entries are kept; the oldest goes. */
        assume WstxTransmitState::'CL-009-03' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    attribute def DialogueLimits :> Limits {
        doc /* The bound of the entries of the dialogue of a QSO that a QSOStatus carries
             (QSO::dialogue). */
        attribute maxEntries : Integer = 16 {
            doc /* How many of the newest entries the dialogue of a QSO keeps (CL-050-06). */ }
    }

    verification <'TC-050-006'> 'The dialogue' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def DialogueTrigger { enum otherStationMessage; enum ownTransmissionStarted; }
        enum def Repeat {
            enum 'new' {
                doc /* Stands for a message equal to the newest entry of the other direction,
                     which the rule treats alike. */ }
            enum equalToNewest;
        }
        in dialogueEntry : DialogueTrigger default DialogueTrigger::otherStationMessage {
            ref varies :> qso.decodedMessages.decodedMessage;
            ref variesToo :> qso.txControl.outcome; }
        in repeat : Repeat default Repeat::'new' {
            ref varies :> qso.decodedMessages.decodedMessage;
        }
        objective { verify 'CL-050-06'; }
    }

    requirement <'CL-011-04'> 'The QSO ended' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* qso MUST end a QSO in progress only by its completion (CL-010-02) or by StopQSO,
             put the OwnCQ to idle at StopQSO, and stop the transmission of what StopQSO ends.
             Nothing else ends a QSO in progress: no other command (no SelectRow, EnterCallsign,
             CallStation, CallEnteredStation, StartCQ, TransmitNext or choice of a message), no
             message of the OtherStation or of another station, no stop of its transmission, no
             setting and no change of the OperatingStrategy or of the activity in force.
             StopQSO cancels a QSO in progress (OtherStation and Tx1 to Tx5 cleared, Tx6 due, the
             dialogue empty) and puts the OwnCQ to idle, its Tx5 cleared, Tx6 due, its dialogue
             empty. A completed QSO keeps its fields and gets Tx6 due on StopQSO; a cancelled QSO
             and an idle one stay as they are. Transmission goes off by the stop rule of
             WstxQsoTransmit::'CL-010-03'. StopQSO itself ends no transmission on the air, which
             runs to its end unless a Halt ends it (WstxTransmitState::'CL-009-16'); nothing
             more is keyed for the QSO or the OwnCQ that StopQSO ended (a pending start is a
             start of its own, WstxQsoTransmit::'CL-111-02'), and it does not touch the Tune
             tone. StopQSO without a QSO is accepted and changes nothing.
             A stop of transmission by the stop rule of WstxQsoTransmit::'CL-010-03' that no
             StopQSO and no completion brings (halt, also at a fault, TransmitStatus::faultMode;
             radioOrOutputLost; refused; txWatchdog, whose cause WstxQsoTransmit::'CL-039-06'
             judges) ends nothing: a QSO in progress is kept as it stands, its OtherStation,
             messages, dialogue and message due, and an OwnCQ stays calling with transmission
             off, its fields kept. The operator goes on by a start or ends it by StopQSO. A Halt
             ends a QSO in progress and the OwnCQ only by the StopQSO that comes with it
             (StopQSO::halt). */
        assume WstxQsoTransmit::'CL-010-03' { in :>> qso = qso; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-007-008'> 'A QSO ended' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def EndTrigger {
            enum stop {
                doc /* Stands for the StopQSO that comes with a Halt too, which ends alike. */ }
            enum stopTone { doc /* Needs the Tune tone on: the tone goes on. */ }
            enum noEnd {
                doc /* Stands for the stop halt at a fault, a failure, a loss, a refusal and the
                     stop by the repetition limit, which end nothing alike; needs a QSO in
                     progress or an OwnCQ: the QSO kept, an OwnCQ calling. */ }
            enum otherCommand {
                doc /* Stands for EnterCallsign, CallStation, CallEnteredStation and StartCQ of
                     another OtherStation or a CQ, an OtherStation's message to another callsign,
                     a setting and a change of the OperatingStrategy, which end nothing alike;
                     needs a QSO in progress: it is kept. */ }
        }
        enum def EndState {
            enum notActive {
                doc /* Stands for a cancelled QSO and the idle OwnCQ, which stay as they
                     are alike. */ }
            enum completed {
                doc /* Needs StopQSO: the fields kept and Tx6 due. */ }
            enum inProgress; enum calling;
        }
        enum def TransmissionBefore {
            enum off;
            enum on { doc /* Needs a QSO in progress or the OwnCQ calling. */ }
            enum onAir {
                doc /* Needs a transmission of the QSO or the OwnCQ on the air: it runs to its
                     end, but at the StopQSO that comes with a Halt, where Tx control has ended it
                     (WstxTransmitState::'CL-009-16'). */ }
        }
        in trigger : EndTrigger default EndTrigger::stop {
            ref varies :> qso.operations.stopQSO;
            ref variesToo :> qso.txControl.status;
            ref variesAlso :> qso.operations.callStation; }
        in qsoState : EndState default EndState::notActive {
            ref varies :> qso.operations.callStation; ref variesToo :> qso.operations.startCQ; }
        in transmission : TransmissionBefore default TransmissionBefore::off {
            ref varies :> qso.operations.callStation; ref variesToo :> qso.operations.startCQ;
            ref variesAlso :> qso.txControl.outcome; }
        objective { verify 'CL-011-04'; }
    }

    requirement <'CL-010-28'> 'The OtherStation\'s other QSO shown' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* While a QSO is in progress, qso MUST give whether its OtherStation is in another
             QSO, and with whom (QSOStatus::busyWith), as his decoded messages show it; it
             starts with the QSO and ends with it.
             The OtherStation is busy from a decoded standard message from him to another
             callsign (a hashed callsign not filled with the profile's callsign is another; an
             unresolved hash too) that carries a grid, a SignalReport, an R and SignalReport or a
             contest
             QSOExchange. He stays
             busy, however long he is not decoded and also with a further station, until his
             RR73, RRR or 73 to another callsign, his CQ, QRZ or DE, his free text, or any message
             of his to the profile's callsign. A free text counts as his when it is decoded in a
             period of his parity within BusyOtherStationLimits::freeTextHz of his last
             DecodedMessage. A
             new QSO or the end of the QSO clears it. The other callsign is given as decoded,
             at most 13 characters, "<...>" for an unresolved hash. A Hound has none.
             The messages are the DecodedMessages Rx control publishes for each period. */
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def BusyOtherStationLimits :> Limits {
        doc /* How near to his last DecodedMessage a free text must be to count as the
             OtherStation's. */
        attribute freeTextHz : Integer = 10 {
            doc /* A free text near the OtherStation's last DecodedMessage counts as his within
                 this many Hz (CL-010-28). */ }
    }
    attribute def StopPoint {
        doc /* The moment of a period, after its start, at which the stop rule is judged. */
        attribute afterPeriodStartMs : Integer = 1200 {
            doc /* How long into a period the DecodedMessages come that can still change the message
                 due of that period: the repetition limit judges a transmission then. */ }
    }

    verification <'TC-010-014'> 'The OtherStation\'s other QSO' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def Ender {
            enum stillBusy {
                doc /* Stands for no ending message and a free text farther than
                     BusyOtherStationLimits::freeTextHz from his last DecodedMessage, which leave
                     him busy alike. */ }
            enum ended {
                doc /* Stands for his RR73, RRR or 73 to another callsign, his CQ, QRZ or DE, his
                     free text near his last DecodedMessage, a message to the profile's callsign
                     and a new QSO, which end it alike. */ }
        }
        enum def OtherCallsign { enum callsign; enum unresolvedHash; }
        enum def OtherStationActivity {
            enum notHound;
            enum hound { doc /* A Hound has no busy OtherStation: busyWith stays absent. */ }
        }
        in ender : Ender default Ender::stillBusy {
            ref varies :> qso.decodedMessages.decodedMessage;
            ref variesToo :> qso.operations.callStation; }
        in otherCallsign : OtherCallsign default OtherCallsign::callsign {
            ref varies :> qso.decodedMessages.decodedMessage;
        }
        in activity : OtherStationActivity default OtherStationActivity::notHound {
            ref varies :> qso.operations.context.config.activity; }
        objective { verify 'CL-010-28'; }
    }

    requirement <'CL-085-02'> 'A completed QSO handed to the log once' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* qso MUST hand each QSO that is QSOCompleted to the log once, as a
             CompletedQSO with a complete LogRecord, but one the operator drops while it waits
             (Sequence).
             At its first completion a QSO is given as a CompletedQSO, once; the OwnCQ is no
             QSO and is never given. The log answers each (LogAnswer,
             CompletedQSORefused or CompletedQSOFailed); a refusal changes nothing else in the
             QSO; the serial counts only for a QSO the log takes
             (WstxSpecialActivities::'CL-085-03').
             The record (WstxLogControl::LogRecord): 'app_wstxrust_contact_id' the QSO's
             id; call; gridsquare the OtherStation's grid; mode FT8, or MFSK with submode FT4;
             'rst_sent' the SignalReport of the last transmitted Tx2 or Tx3 (RTTY Roundup: the 5n9
             transmitted; EU VHF: the RS transmitted), 'rst_rcvd' likewise of the received;
             'qso_date' and
             'time_on' from the start, 'qso_date_off' and 'time_off' from the end, each on the
             PCClock (LogRecord), the milliseconds cut off; freq the dial
             (QSOContext::dialFrequencyHz) plus QSOStatus::txOffsetHz at the hand-over, and band the
             dial's band (both absent without a dial);
             'station_callsign' and 'my_gridsquare' from the profile (QSOContext callsign and
             grid, in capitals); the contest fields.
             The contest fields: under every special activity but hound, 'stx_string' is the
             QSOExchange as it was transmitted (QSO::qsoExchangeSent) and 'srx_string' as it was
             received (QSO::qsoExchangeRcvd), each absent while the QSO has none; besides, a
             QSOExchange of a word and a serial gives stx or srx; fieldDay gives for the
             received QSOExchange 'contest_id' ARRL-FIELD-DAY, 'class' and 'arrl_sect'; rtty
             gives the 5n9 as 'rst_sent' and 'rst_rcvd', and 'state' of a received state or
             province; euVHF gives the four serial digits as stx and srx and the RS as
             'rst_sent' and 'rst_rcvd'; naVHF, wwDigi and arrlDigi hand the QSO over with the
             grid and without SignalReports.
             The times: the start is the period of the first transmitted Tx2, else one period
             before the first transmitted Tx3, else the period of the first transmitted message,
             else the preparation; the end is the moment the QSO completes, and not before the
             start.
             qso prepares no QSO without the callsign (CL-010-01).
             While QSOShared::logQSOAtCompletion is off, a QSO that completes and that
             AutoOperation did not start is not given to the log: it waits as
             QSOStatus::logQSOPending, the CompletedQSO made at its completion; LogQSO gives it
             to the log unchanged, DiscardQSO drops it and nothing is logged. A QSO that
             completes and waits while another waits gives the one that waited to the log
             unchanged and takes its place. At the end of the StationRun (StationRunEnds) qso
             gives the QSO that waits to the log unchanged, and from then gives every QSO that
             completes to the log at its completion, whatever the setting: no completed QSO is
             lost. A QSO given to the log or dropped leaves the wait. AutoOperation
             started a QSO when its last start that qso accepted (WstxQsoTransmit::'CL-111-02'),
             or for a QSO Call 1st prepared that of the OwnCQ it came from, came on
             AutoOperation's connection (WstxOperatingPart::OperatingService::autoQSO); such a
             QSO is given to the log at its completion whatever the setting. At most one QSO
             waits: a start on another connection while one waits is refused logQSOPending,
             after staleRevision and before every other refusal of the start, with each of
             which it can apply; a start on AutoOperation's connection is not refused so.
             LogQSO and DiscardQSO while none waits are refused noQSO. */
        require WstxLogbook::'CL-010-04' { in :>> log = backend.log; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp, the "
                + "transmission of a message, m_sentFirst73 and logQSOTimer; "
                + "widgets/mainwindow_slots.cpp, on_logQSOButton_clicked (the end at the "
                + "time of logging, not before the start)";
        }
        @DiffersFromSource {
            what = "WSJT-X's record carries an exchange in STX_STRING and SRX_STRING only where "
                + "no other contest field takes it (to_adif in logbook/AdifQso.cpp); the "
                + "station's carries both exchanges there under every special activity with a "
                + "QSOExchange, as transmitted and received, so that the logging programs get "
                + "them as WSJT-X sends them ('CL-085-02').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-085-008'> 'A completed QSO handed over' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def Completion {
            enum completed {
                doc /* Stands for the start of a Tx5 in signoff or of a Tx4 RR73 in rogers,
                     his 73 in rogers and the Fox's RR73, which hand over alike. */ }
            enum callWaitsDuringSignoff {
                doc /* Needs a CallStation of another OtherStation while the Tx5 is keyed: the
                     QSO completes at its outcome started and is handed over; the call waits
                     for it (WstxQsoTransmit::'CL-111-02'). */ }
            enum completedAgain {
                doc /* Needs a QSO handed over, taken up again by ChooseNext and completed
                     again: nothing is handed over. */ }
        }
        enum def HandOverOtherStation { enum present; enum ownCQFreeText; }
        enum def LogActivity {
            enum none; enum fieldDay; enum rttyState; enum rttySerial; enum euVHF;
            enum gridQSOExchange {
                doc /* Stands for naVHF, wwDigi and arrlDigi, which hand over alike. */ }
        }
        enum def Waiting {
            enum handedOver;
            enum waits {
                doc /* Needs logQSOAtCompletion off and a QSO AutoOperation did not start. */ }
            enum secondCompletes {
                doc /* Needs one QSO waiting: it is given to the log, the new one waits. */ }
            enum stationRunEnds {
                doc /* Needs one QSO waiting: it is given to the log at StationRunEnds. */ }
        }
        enum def LogStart {
            enum firstTx3;
            enum firstTx2 {
                doc /* Needs a transmitted Tx2: a QSO from the OwnCQ or with Tx1 skipped. */ }
            enum otherFirst { doc /* Needs a QSO that transmitted neither Tx2 nor Tx3. */ }
        }
        in completion : Completion default Completion::completed {
            ref varies :> qso.txControl.outcome;
            ref variesToo :> qso.decodedMessages.decodedMessage;
            ref variesAlso :> qso.operations.callStation;
            ref variesAsWell :> qso.operations.chooseNext; }
        in otherStation : HandOverOtherStation default HandOverOtherStation::present {
            ref varies :> qso.operations.startCQ; ref variesToo :> qso.operations.editMessage; }
        in dial : Boolean default true { ref varies :> qso.operations.context.dialFrequencyHz; }
        in activity : LogActivity default LogActivity::none {
            ref varies :> qso.operations.context.config.activity;
            ref variesToo :> qso.operations.context.config.qsoExchange; }
        in logStart : LogStart default LogStart::firstTx3 { ref varies :> qso.txControl.outcome; }
        in waiting : Waiting default Waiting::handedOver {
            ref varies :> qso.operations.context.shared.logQSOAtCompletion;
            ref variesToo :> qso.operations.stationRunEnds; }
        objective { verify 'CL-085-02'; }
    }
}
