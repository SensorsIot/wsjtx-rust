package WstxCqWhenIdle {
    private import ScalarValues::*;
    private import WstxAutoPart::AutoService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* AutoOperation's CQ: when AutoOperation transmits CQ, whom it answers from it, and the
         pause after a CQ nobody answered. */

    requirement <'CL-097-08'> 'AutoOperation transmits CQ when idle' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* While AutoOperation is on, AutoOperation MUST, with the OperatingStrategy's CQ
             when idle on, transmit CQ after cqWaitPeriods lists with nothing to call, answer from
             the CQ the first OtherStation that can be called, at the lists of his parity, in
             the order of the active OperatingStrategy, and end the CQ after cqCalls CQs without
             an answer (WstxAutoMode::AutoOperation); it starts when AutoOperation goes on and
             ends when AutoOperation goes off.
             The CQ wait: with AutoKeys::cqWhenIdle on, AutoOperation, waiting, counts one for
             each list of either parity it takes in which nothing can be called; a list taken
             while a context reason applies counts nothing and leaves the count; a list with
             something to call leaves the count, and AutoOperation calls
             (WstxTargetChoice::'CL-039-05'). At each list with nothing to call at which the
             count has reached AutoKeys::cqWaitPeriods, AutoOperation sets its Tx by the TxOffset
             choice (WstxAutoTxOffset::'CL-039-09'), gives SetCallFirst with enabled false while
             QSOStatus::callFirst is true (the operator may switch it on meanwhile, as a
             setting), and gives StartCQ. A StartCQ refused, with a reason of Tx control (with which
             AutoOperation then waits, WstxTargetChoice::'CL-119-08') or with another refusal,
             leaves the count where it is, so StartCQ is given again at the next list with
             nothing to call. An accepted StartCQ ends the wait. With cqWhenIdle off
             AutoOperation counts nothing and never transmits CQ.
             The lists are the RankedLists AutoOperation takes (WstxTargetChoice::'CL-039-05',
             WstxValueOrder::'CL-039-02'); the CQ in progress, its ends and its parity are
             those of the QSOStatus AutoOperation last took (WstxStandardQso::'CL-010-26'); a
             context reason that comes up is one WstxTargetChoice::'CL-039-05' gives, at the
             event that brings it there; the commands are given through
             WstxTargetChoice::'CL-119-08'.
             The count is 0 at a switchOn, at a change of the OperatingStrategy
             (WstxAutoMode::'CL-039-22') and whenever the QSO or the CQ in progress ends while
             AutoOperation stays on; the first list AutoOperation takes as waiting after
             the end counts as the first, also the list at which the end came (a leaving: the
             RankedList at which WstxLeave::'CL-097-04' left the OtherStation, which
             AutoOperation takes as waiting) and the list of the next pick after an end by
             another giver with nothing else to call.
             During the CQ, at each list of the OtherStation's parity (the other than
             QSOStatus::parity), AutoOperation calls the first RankingResult that can be
             called, as WstxTargetChoice::'CL-039-05' calls it, with the Tx the TxOffset
             choice keeps for a call from the CQ; an OtherStation answering the CQ is one of them,
             and the order of the active OperatingStrategy decides which OtherStation that calls
             OwnStation comes first (WstxValueOrder::'CL-097-03'); with nothing to call
             the CQ goes on. A list of the CQ's own parity changes nothing. With Call 1st off
             (WstxAutoMode::'CL-039-22') qso by itself answers no OtherStation that calls
             OwnStation.
             A context reason that comes up during the CQ (WstxTargetChoice::'CL-039-05')
             makes AutoOperation end it with StopQSO and wait with the reason.
             A CQ goes without an answer at each list of the OtherStation's parity that
             AutoOperation takes during the CQ while its transmission is on
             (QSOStatus::transmissionOn) and at which AutoOperation gives no CallStation that
             the QSO accepts; an accepted CallStation is the answer, and it ends the CQ: the
             QSO it prepares is the QSO in progress (WstxLeave::'CL-097-04'). The CQs without
             an answer are counted from 0 at the StartCQ AutoOperation gave, and for a CQ in
             progress at the switchOn from the switchOn (WstxAutoMode::'CL-039-22').
             At the list at which the CQ has made AutoKeys::cqCalls CQs without an answer,
             AutoOperation ends it with StopQSO and waits; the CQ pause of CL-097-11 follows
             and takes the place of the CQ wait: after it StartCQ is given as at a count that
             has reached cqWaitPeriods.
             The OperatingStrategy alone decides how long AutoOperation transmits CQ. While the
             CQs without an answer are fewer than cqCalls, AutoOperation gives
             ResetRepetitions through WstxTargetChoice::'CL-119-08' at each list of the
             OtherStation's parity at which QSOStatus::repetitionsLeft is 1, before the
             settings' repetition limit (WstxQsoTransmit::'CL-039-06') would stop the CQ, and
             calls on; a stop by the limit that came all the same (QSOStatus::stopCause
             txWatchdog, a limit of 1) is followed, while they are fewer than cqCalls, by
             ResetRepetitions, which begins a new count of QSOStatus::repetitions and starts
             the CQ again, while the CQs without an answer count on; a CQ in
             progress at the switchOn that the limit stopped before it is taken so at the first
             list of the OtherStation's parity (WstxAutoMode::'CL-039-22').
             The CQ's transmission stopped while the CQ stays (QSOStatus::stopCause refused,
             with QSOStatus::stopRefusal, or radioOrOutputLost): AutoOperation ends the CQ with
             StopQSO, and the count starts anew; packRefused and frequencyOutOfRange are an
             error, AutoActivity::error with the kind and no callsign, until the error ends
             (WstxTargetChoice::'CL-119-08') or until AutoOperation goes off; a reason of Tx control
             (clockNotSynchronized, busy, transmitUnsupported, notReady) makes AutoOperation wait
             with the reason WstxTargetChoice::'CL-119-08' maps from it, every other refusal
             (stalePeriod, misalignedPeriod, staleRequest, duplicateSequence) with no reason;
             radioOrOutputLost makes AutoOperation wait with transmit. A CQ in progress at the
             switchOn whose transmission is off by another cause than the limit (faultMode, a
             refusal or a loss kept it) is taken so at the first list AutoOperation takes, with no
             wait reason of its own: StopQSO, and the count starts anew. A CQ that another giver
             ends (QSOStatus::stopCause qsoCancelled, an end by another giver,
             WstxTargetChoice::'CL-039-05') leaves AutoOperation on, waiting, and the count starts
             anew. */
        assume WstxValueOrder::'CL-039-02' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        assume 'CL-097-11' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxTargetChoice::'CL-039-05' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxLeave::'CL-097-04' { in :>> auto = auto; in :>> backend = backend; }
        require WstxAutoTxOffset::'CL-039-09' { in :>> auto = auto; in :>> backend = backend; }
        require WstxTargetChoice::'CL-119-08' { in :>> auto = auto; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-045'> 'The CQ when idle, its count and the calls from it' {
        subject auto : AutoService;
        @CaseLevel { level = 1; }
        enum def CountStart {
            enum afterSwitchOn; enum afterCompletion; enum afterLeaving;
            enum afterEndByAnotherGiver;
            enum afterCQEnd {
                doc /* A CQ that another giver ends (qsoCancelled): the count starts anew. */ }
            enum afterOperatingStrategyChange {
                doc /* Needs AutoOperation on with a count above 0: a change of the
                     OperatingStrategy puts it back to 0. */ }
        }
        enum def WaitList {
            enum nothingCallable;
            enum callable {
                doc /* A list with something to call during the CQ wait: the count is left,
                     AutoOperation calls, and the count is 0 when that QSO ends. */ }
            enum reasonApplies {
                doc /* A list with nothing to call at which a context reason applies: it counts
                     nothing for the CQ wait. */ }
        }
        enum def DuringCq {
            enum none; enum callableOnOtherStationParity; enum callableOnOwnParity;
            enum reasonComesUp; enum cqCallsReached;
            enum beyondLimit {
                doc /* QSOStatus::repetitionsLeft 1 while the CQs without an answer are fewer
                     than cqCalls. */ }
            enum stoppedByLimit {
                doc /* Needs a repetition limit of 1: the stop txWatchdog is followed by
                     ResetRepetitions while the CQs without an answer are fewer than
                     cqCalls. */ }
        }
        enum def CqOrigin {
            enum startCQGiven;
            enum inProgressAtSwitchOn {
                doc /* A CQ started before the switchOn: AutoOperation gives no StartCQ, and counts
                     its CQs without an answer from the switchOn. */ }
            enum expiredAtSwitchOn {
                doc /* Needs a CQ in progress at the switchOn that the repetition limit stopped
                     before it: AutoOperation gives ResetRepetitions at the first list of the
                     OtherStation's parity. */ }
            enum offAtSwitchOn {
                doc /* Needs a CQ in progress at the switchOn whose transmission faultMode, a
                     refusal or a loss stopped, which stop alike: StopQSO at the first list, and the
                     count starts anew. */ }
        }
        in cqWhenIdle : Boolean default true { ref varies :> auto.rules.rules; }
        in cqOrigin : CqOrigin default CqOrigin::startCQGiven {
            ref varies :> auto.control.switchAutoOperation; ref variesToo :> auto.qso.status; }
        in callFirstOn : Boolean default false { ref varies :> auto.qso.status; }
        in countStart : CountStart default CountStart::afterSwitchOn {
            ref varies :> auto.control.switchAutoOperation; ref variesToo :> auto.qso.status;
            ref variesAlso :> auto.rules.rules; }
        in waitList : WaitList default WaitList::nothingCallable {
            ref varies :> auto.ranked.ranked; ref variesToo :> auto.control.context; }
        in during : DuringCq default DuringCq::none {
            ref varies :> auto.ranked.ranked; ref variesToo :> auto.control.context;
            ref variesAlso :> auto.qso.status; }
        objective { verify 'CL-097-08'; }
    }

    requirement <'CL-097-11'> 'The CQ pause' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* While AutoOperation is on, AutoOperation MUST, after it ended its CQ at
             AutoKeys::cqCalls CQs without an answer (CL-097-08), call no CQ for
             AutoKeys::cqQuietPeriods lists and still call every OtherStation that can be
             called (WstxAutoMode::AutoOperation); it starts when AutoOperation goes on and
             ends when AutoOperation goes off.
             A CQ pause starts at the list at which CL-097-08 ends the CQ at cqCalls CQs
             without an answer. A switchOn, a change of the OperatingStrategy
             (WstxAutoMode::'CL-039-22') and the off end it. Every other end of the CQ (an end by
             another giver, a refusal, a context reason, an OtherStation called from it) is
             followed by the CQ wait of CL-097-08.
             The pause lasts cqQuietPeriods lists, counted as the CQ wait counts its lists
             (CL-097-08): each list taken with nothing to call counts one, a list taken while
             a context reason applies counts nothing, and a period whose view is not complete
             gives no list. During it AutoOperation calls no CQ and still calls every
             OtherStation that can be called (WstxTargetChoice::'CL-039-05'); the QSO in
             progress that such a call prepares ends the pause, and the CQ wait follows the
             QSO's end. After the last list of the pause AutoOperation gives StartCQ at the next
             list with nothing to call, as CL-097-08 does at a count that has reached
             cqWaitPeriods, also after a refusal: the pause takes the place of the CQ wait, and
             the two do not add. With cqQuietPeriods 0 there is no
             pause, and the CQ wait follows.
             AutoActivity::cqPauseLeft gives the lists left of the pause, one less at each list
             that counts for it.
             The lists are the RankedLists of WstxValueOrder::'CL-039-02' that CL-097-08 takes;
             the end of the CQ is CL-097-08's, at the same list; a QSO in progress is that of
             the QSOStatus AutoOperation last took (WstxStandardQso::'CL-010-26'). */
        assume 'CL-097-08' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxValueOrder::'CL-039-02' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }
}
