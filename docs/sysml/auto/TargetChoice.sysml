package WstxTargetChoice {
    private import ScalarValues::*;
    private import WstxAutoPart::AutoService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* Which OtherStation AutoOperation calls, when it waits, and how it gives the QSO its
         commands. */

    requirement <'CL-039-05'>
        'AutoOperation calls the most valuable OtherStation that can be called' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* While AutoOperation is on, AutoOperation MUST call, at the ranked list of each
             complete period's view it takes while no QSO and no CQ is in progress, the first
             OtherStation of that list that can be called, and start nothing while a reason of
             OwnStation's context applies (WstxAutoMode::AutoOperation); it starts when
             AutoOperation goes on and ends when AutoOperation goes off.
             AutoOperation takes the RankedList of each complete PeriodSpan of the current source
             once. The current source is that of the latest DecodedMessage or PeriodSpan
             AutoOperation took; after a ReceiveReadiness not ready none is current. A list whose
             view has PeriodSpan::complete false, or whose view names another source than the
             current one, is a list AutoOperation does not take: AutoOperation decides nothing at
             it, no call, no unanswered call, no move, no count for the CQ and no command. The
             list is the RankedList ranking gives for that period's view, named by its
             PeriodSpan (WstxValueOrder::'CL-039-02'); the DecodedMessages AutoOperation reads
             at it are those of that view as Rx control gave them (WstxLiveReceive::'CL-007-01'):
             those of the view's source from PeriodSpan::firstSequence up to, not including,
             nextSequence. AutoOperation keeps the DecodedMessages of the current source until
             the list of their view comes, taken or not; a DecodedMessage of another source and
             Rx control's ReceiveReadiness not ready drop them. Each decision is taken at the list
             that brings what it needs. Whether a QSO or a CQ is in progress is the QSOStatus
             AutoOperation last took (WstxStandardQso::'CL-010-26').
             A RankingResult can be called when it has a rank and its OtherStation's callsign
             is not completed on OwnStation's band and OperatingMode since AutoOperation last
             went on or started anew, not in its retry pause on that band and OperatingMode
             (WstxLeave::'CL-097-04'), and not the OtherStation dropped at an end by another
             giver, at the first pick after the drop. Of the RankingResults of one callsign the
             first in the list counts. The callsigns completed, the retry pauses and the
             OtherStation dropped are AutoOperation's memory, which a switchOn and a change of
             the active OperatingStrategy empty (WstxAutoMode::'CL-039-22'): after such a change
             an OtherStation completed before it can be called again. Nothing of AutoOperation
             keeps it out then: ranking does, under the new OperatingStrategy, where it gives him
             no rank (its WorkedBefore line, WstxValueOrder::'CL-097-02'; a DuplicateQSO under a
             contest, WstxContestRanking::'CL-063-04'), and the log refuses a completed QSO
             with the same OtherStation on the same band and in the same ADIF mode as the QSO
             before it (WstxLogbook::'CL-010-04').
             At a list it takes while waiting without a context reason, AutoOperation calls the
             first RankingResult that can be called: it sets its Tx by the TxOffset choice
             (WstxAutoTxOffset::'CL-039-09') and gives CallStation with the source and the
             sequence of that RankingResult's DecodedMessage and cqDirectiveConfirmed false; with
             none it follows WstxCqWhenIdle::'CL-097-08'. A CallStation refused for its
             DecodedMessage (every refusal of the QSO but staleRevision) leaves that RankingResult
             out at this list, and AutoOperation goes on with the next one that can be called. The
             commands are given through CL-119-08, one at a time.
             The context reasons: noReceive while ReceiveReadiness is not ready; autoSeq while
             AutoContext::autoSeq is false; callsign while AutoContext::standardCallsign is
             false; activity while the activity in force (QSOStatus::activity) is not none and
             no contest is in force (AutoOperatingStrategy::contest absent); band from a list
             with RankedList::offBand true to one with it false; outsideContestTimes, while a
             contest is in force, from a list whose period starts before the contest's start or at
             or after its end to one inside it; qsoExchange as CL-098-08 gives it. While one
             applies AutoOperation starts nothing and counts nothing for the CQ.
             They come as ReceiveReadiness as Rx control last gave it
             (WstxLiveReceive::'CL-006-02'), as AutoContext as the supervisor last gave it
             (WstxStationAuthority::'CL-005-08') and, for the activity, as the QSOStatus
             AutoOperation last took. At a switchOn AutoOperation takes the context reasons
             from the ReceiveReadiness, the AutoContext and the QSOStatus it kept while it was
             off, at once after it answers the switch, and gives the reason that applies in the
             AutoActivity that follows; band and outsideContestTimes come with the first list
             it takes.
             While several reasons apply, AutoActivity names the first in the order of
             WaitReason, and the order counts: the context reasons in the order above, then Tx
             control's reason of CL-119-08; clock, tune and transmit apply one at a time, since only
             Tx control's reason that AutoOperation took last stands. Every other two neighbouring
             reasons can both apply, and the first decides. When the QSO in progress completes
             (QSOStatus::sequence completed: WstxQsoControl::QSOCompleted), the OtherStation's
             callsign is completed on OwnStation's band and OperatingMode, AutoOperation waits, and
             it takes as a waiting AutoOperation the list of the view that carried the
             OtherStation's completing
             message: when that list comes after the completion, at its coming; when it came
             before, at the completion. A completion by an own transmission (at the start of
             its Tx5 or Tx4 RR73) has no such view, and AutoOperation takes the next list.
             At a leaving AutoOperation ends the QSO with StopQSO (WstxLeave::'CL-097-04') and
             takes that same RankedList, at which CL-097-04 left the OtherStation, as a waiting
             AutoOperation, with that OtherStation in his retry pause from it.
             A QSO that waits to be logged (QSOStatus::logQSOPending) does not delay AutoOperation:
             a QSO that AutoOperation started is given to the log at its completion, and qso refuses
             no start of AutoOperation for a QSO of the operator that waits
             (WstxStandardQso::'CL-085-02'). An end by another giver is a QSO or a CQ that ends
             qsoCancelled (QSOStatus::stopCause) by a command that is not AutoOperation's: a StopQSO
             of the operator or an agent, which passes while AutoOperation is on
             (WstxStationAuthority::'CL-119-09').
             AutoOperation stays on. The QSO's OtherStation is left out at the next pick
             only, with no retry pause; with nothing else that can be called there, that list
             counts for the CQ wait as one with nothing to call. What an end by another giver
             does to a CQ is WstxCqWhenIdle::'CL-097-08''s. */
        assume WstxValueOrder::'CL-039-02' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-006-02' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume 'CL-098-08' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxLeave::'CL-097-04' { in :>> auto = auto; in :>> backend = backend; }
        require WstxAutoTxOffset::'CL-039-09' { in :>> auto = auto; in :>> backend = backend; }
        require 'CL-119-08' { in :>> auto = auto; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-004'> 'AutoOperation calls the most valuable OtherStation' {
        subject auto : AutoService;
        @CaseLevel { level = 1; }
        enum def PickList {
            enum firstCallable; enum firstCompletedHere; enum firstCompletedOtherBand;
            enum firstInRetryPause; enum sameCallsignTwice; enum noneCallable;
            enum firstCompletedBeforeStartAnew {
                doc /* Needs a change of the active OperatingStrategy after the completion: the
                     memory of the callsigns completed starts empty, and AutoOperation calls
                     him. */ }
            enum incompleteView {
                doc /* Stands for a list whose view has PeriodSpan::complete false and one whose
                     view names another source than the current one, which AutoOperation alike
                     does not take: it decides nothing at it. */ }
        }
        enum def PickBefore {
            enum waiting; enum completionBeforeList; enum completionAfterList;
            enum completionByOwnTransmission {
                doc /* A completion at the start of the own Tx5 or Tx4 RR73: AutoOperation
                     takes the next list. */ }
            enum endByAnotherGiverBefore;
            enum qsoWaitingToBeLogged {
                doc /* A completed QSO of the operator waits to be logged
                     (QSOStatus::logQSOPending): AutoOperation picks as without it. */ }
        }
        enum def PickReason {
            enum none {
                doc /* Stands for no reason and a special activity in force under a contest in
                     force, which bring no reason alike. */ }
            enum noReceive; enum autoSeqOff; enum callsignNotStandard; enum activitySet;
            enum offBand;
            enum outsideContestTimes { doc /* Needs a contest in force. */ }
        }
        in list : PickList default PickList::firstCallable {
            ref varies :> auto.ranked.ranked;
            ref variesToo :> auto.decodedMessages.decodedMessage;
            ref variesAlso :> auto.rules.rules; }
        in before : PickBefore default PickBefore::waiting {
            ref varies :> auto.qso.status; ref variesToo :> auto.qso.answer; }
        in reason : PickReason default PickReason::none {
            ref varies :> auto.control.context; ref variesToo :> auto.decodedMessages.readiness;
            ref variesAlso :> auto.ranked.ranked; ref variesAsWell :> auto.rules.rules;
            ref variesFurther :> auto.qso.status; }
        objective { verify 'CL-039-05'; }
    }

    requirement <'CL-119-08'> 'AutoOperation\'s commands to the QSO' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* Each time another process of AutoOperation hands it a command, AutoOperation
             MUST give qso that command against the QSO's present revision and take the
             answer to it before it takes another event (WstxAutoMode::AutoOperation); the
             process ends with the answer.
             The commands are the operator's (WstxQsoControl::QSOCommandPort): SetHoldTx and
             SetAudioOffset (WstxAutoTxOffset::'CL-039-09'), SetCallFirst
             (WstxHoldTx::'CL-010-11'), CallStation, StartCQ and TransmitNext
             (WstxQsoTransmit::'CL-111-02'), ResetRepetitions (WstxQsoTransmit::'CL-039-06')
             and StopQSO (WstxStandardQso::'CL-011-04'). AutoOperation gives no other
             command and no Tune. qso takes each as it takes every other giver's,
             with its own checks (WstxStandardQso::'CL-010-27'): the revision first, then the
             refusals of the command, one command at a time.
             Each command names the qsoRevision of the last QSOStatus AutoOperation took
             (WstxStandardQso::'CL-010-26'), or the QSOAnswer::qsoRevision of AutoOperation's
             last accepted command where that is later; its answer is the QSOAnswer whose
             request is that command.
             AutoOperation's commands reach the QSO's command port over the operating part,
             not through the supervisor, which checks the commands of the operator and the
             agents one after the other (WstxStationAuthority::'CL-006-07'); qso's checks apply to
             AutoOperation as to them.
             While a command is open AutoOperation takes no other event: every event that
             comes meanwhile waits, in its order, and is taken after the answer, in the state
             the answer leaves.
             staleRevision: the QSO changed after the QSOStatus AutoOperation gave the command
             on, by a command of the operator or an agent or by an event (a counted message, a
             TransmitOutcome or TransmitStatus, the repetition limit, a QSOContext;
             WstxStandardQso::'CL-010-27'). AutoOperation gives nothing more of that decision
             and decides again from the QSOStatus it then takes, which carries the new
             revision; so a command of the operator or an agent that came first always wins. A
             reason of Tx control (QSOAnswer::transmitRefusal of a StartCQ, TransmitNext or
             ResetRepetitions refused, or of a CallStation accepted that cannot transmit):
             clockNotSynchronized makes AutoOperation wait with clock, busy (a Tune on, or a Halt
             under way) with tune, and transmitUnsupported and notReady (transmit off, or not ready
             for the radio, the output, an SWR or an audio fault) with transmit. The same map
             applies to a reason of Tx control that stops a transmission (QSOStatus::stopRefusal:
             WstxLeave::'CL-097-04', WstxCqWhenIdle::'CL-097-08'), where Tx control gives the same
             reasons (WstxTransmitState::'CL-009-03'). With clock, tune or transmit AutoOperation
             takes each following list as without a reason (it picks, counts and transmits CQ), and
             the reason ends with the first start whose answer carries no reason of Tx control. A
             CallStation accepted with a reason of Tx control has prepared a QSO whose transmission
             is off: WstxLeave::'CL-097-04' ends it. Every other refusal is the deciding process's:
             a CallStation refused for its DecodedMessage (CL-039-05, WstxCqWhenIdle::'CL-097-08');
             a TransmitNext or ResetRepetitions refused noQSO finds the QSO ended, which the next
             QSOStatus shows; every other refusal leaves AutoOperation as it was, with no
             reason.
             The error (AutoActivity::error) ends with the first start whose answer carries
             no reason of Tx control. */
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        require WstxStandardQso::'CL-010-27' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-119-013'> 'AutoOperation\'s commands answered' {
        subject auto : AutoService;
        @CaseLevel { level = 1; }
        enum def CommandSituation {
            enum callStationFromWaiting;
            enum startCQFromWaiting;
            enum callStationFromCQ;
            enum startedQSO;
        }
        enum def Obstacle {
            enum gone {
                doc /* The answer carries no reason of Tx control: the start is taken, and no reason
                     is shown. */ }
            enum clockNotSynchronized { doc /* The answer's reason of Tx control: wait with clock.
                                             */ }
            enum busy { doc /* The answer's reason of Tx control: wait with tune. */ }
            enum offOrNotReady {
                doc /* Stands for Tx control's reasons transmitUnsupported and notReady, which
                     give the wait with transmit alike. */ }
            enum errorEnded {
                doc /* Needs AutoActivity::error: the first start whose answer carries no reason of
                     Tx control ends it. */ }
        }
        enum def CommandMoment {
            enum between;
            enum eventWhileOpen { doc /* An event comes while the command is open. */ }
            enum afterAcceptedCommand {
                doc /* A second command of one decision: it names the qsoRevision of the
                     answer to the first, which is later than the last QSOStatus. */ }
        }
        in situation : CommandSituation default CommandSituation::callStationFromWaiting {
            ref varies :> auto.ranked.ranked; ref variesToo :> auto.qso.status; }
        in obstacle : Obstacle default Obstacle::gone { ref varies :> auto.qso.answer; }
        in moment : CommandMoment default CommandMoment::between {
            ref varies :> auto.qso.answer; ref variesToo :> auto.ranked.ranked; }
        objective { verify 'CL-119-08'; }
    }

    requirement <'CL-098-08'> 'AutoOperation waits when it cannot work the contest' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* While AutoOperation is on under a contest in force, AutoOperation MUST wait, with
             the reason qsoExchange, while OwnStation cannot transmit the contest's QSOExchange
             (WstxAutoMode::AutoOperation); it starts when AutoOperation goes on and ends when
             AutoOperation goes off.
             A contest is in force while AutoOperatingStrategy::contest is present
             (AutoRules::active, as operatingStrategies last gave it). OwnStation cannot transmit
             the contest's QSOExchange while the activity in force (QSOStatus::activity) is fieldDay
             or rtty and QSOStatus::qsoExchange is absent: no message set can be made then
             (WstxMessageChoice::'CL-010-12').
             It is a context reason of CL-039-05, after outsideContestTimes: while it applies
             AutoOperation starts nothing and counts nothing for the CQ, and when it comes up
             during the CQ it ends the CQ (WstxCqWhenIdle::'CL-097-08').
             It comes as AutoRules as operatingStrategies last gave it
             (WstxStrategySelection::'CL-097-10') and as the QSOStatus AutoOperation last took
             (WstxStandardQso::'CL-010-26').
             This is not the contest's rule on automatic operation, which the product does not
             read: it is whether AutoOperation can make the contest's QSOs at all. */
        assume WstxStrategySelection::'CL-097-10' {
            in :>> operatingStrategies = backend.operating.operatingStrategies;
            in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }
}
