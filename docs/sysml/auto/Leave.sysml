package WstxLeave {
    private import ScalarValues::*;
    private import WstxAutoPart::AutoService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* When AutoOperation leaves the OtherStation of the QSO in progress that does not
         answer, the retry pause after it, and the busy OtherStation. What ends a QSO is
         WstxStandardQso::'CL-011-04''s. */

    requirement <'CL-097-04'>
        'AutoOperation leaves an OtherStation by the OperatingStrategy\'s LeaveMode' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* While AutoOperation is on, AutoOperation MUST leave an OtherStation that does not
             answer by the LeaveMode of the active OperatingStrategy alone, call on beyond the
             settings' repetition limit while that LeaveMode keeps the OtherStation, call him
             again on that band and OperatingMode only after his retry pause, give StopQSO for
             the QSO in progress only where its rules say, and show how far that QSO is from
             being left (WstxAutoMode::AutoOperation); it starts when AutoOperation goes on and
             ends when AutoOperation goes off.
             The QSO is the one in progress in the QSOStatus AutoOperation last took
             (WstxStandardQso::'CL-010-26'), whoever started it, and the OtherStation is its
             OtherStation (QSOStatus::otherCallsign); while AutoOperation is on the supervisor
             passes no start of the operator or an agent (WstxStationAuthority::'CL-119-09').
             A QSO is started while its dialogue (WstxQsoControl::QSO::dialogue) contains a
             message of the OtherStation and an own transmission of the QSO whose audio
             started. For a QSO in progress at the switchOn (WstxAutoMode::'CL-039-22') the
             counts start at 0 at the switchOn, for untilLogged the period of the first list
             AutoOperation takes after the switchOn stands for his newest DecodedMessage until a
             list it takes carries one of his (a stopped AutoOperation keeps no DecodedMessage of
             an earlier view, WstxAutoMode::AutoOperation), and no message of his is left out of
             its progress: AutoOperation did not call him. At a change of the OperatingStrategy
             the counts of a started QSO that goes on start at 0 too, and its newest
             DecodedMessage for untilLogged is his newest one before the change
             (WstxAutoMode::'CL-039-22').
             The calls of the QSO go unanswered at each list of the OtherStation's parity (the
             other than QSOStatus::parity) that AutoOperation takes while the QSO's
             transmission is on (QSOStatus::transmissionOn) and that brings no progress: each
             such list counts one unanswered call. This count is not the QSO's own count of
             its transmissions (QSOStatus::repetitions). Progress is a DecodedMessage
             of the view from the OtherStation whose message is to the shack's callsign
             (AutoContext::callsign), also one he repeats, other than the message he was called
             on when AutoOperation called him as an OtherStation that calls OwnStation. Progress
             puts every count of the QSO back to 0. An unanswered call while the OtherStation is
             busy counts for nothing: whether an unanswered call is a paused call is
             CL-097-06's judgement of the same unanswered call, at the same list.
             An unanswered call is judged at a list of the OtherStation's parity that
             AutoOperation takes (WstxTargetChoice::'CL-039-05'), with the DecodedMessages of
             that view as Rx control gave them (WstxLiveReceive::'CL-007-01'), the DecodedMessages
             of the view's source from PeriodSpan::firstSequence up to, not including, nextSequence;
             the transmission and the parity are those of the QSOStatus AutoOperation last took;
             Rx control not ready is ReceiveReadiness as Rx control last gave it
             (WstxLiveReceive::'CL-006-02'); the band and the OperatingMode of a retry pause are
             those of AutoContext as the supervisor last gave it
             (WstxStationAuthority::'CL-005-08'), read at the list; AutoOperation gives its
             commands through WstxTargetChoice::'CL-119-08', and moves its Tx by the TxOffset
             choice (WstxAutoTxOffset::'CL-039-09').
             AutoOperation reads OtherStationHearingAnswer (ReadOtherStationHearing on
             hearing) at each list of the OtherStation's parity: a read at its own moment of
             what WstxHearingFeed::'CL-039-20' keeps. The OtherStation hears the
             shack's callsign while OtherStationHearingAnswer::inUse is true, its
             otherStationHearing is present with the OtherStation's callsign, and its condition
             is heard. With WstxStrategies::LeaveMode::calls the OtherStation is left at the
             first unanswered call at which the count reaches or passes AutoKeys::leaveCalls, or
             AutoKeys::leaveCallsHeard while he hears the shack's callsign;
             LeaveCount::remaining is the count at which he is left less the count, at least 1.
             With untilLogged he is left at the first list of his parity whose period starts
             AutoKeys::goneMinutes or more after the period of his newest DecodedMessage
             (first the DecodedMessage he was called on), also after his answer, and in which
             he is not decoded.
             With contest, while the OtherStation is decoded in the list, hears the shack's
             callsign and no RankingResult that can be called stands before his own in the
             list, he stays and no unanswered call counts; under an OperatingStrategy of class
             contest, when his RankingResult there has no rank, the RankingResult he was
             called on stands in its place, by the order of WstxContestRanking::'CL-063-04'.
             Otherwise, with contest, an unanswered call at which the count since the call or
             the last change point reaches or passes the moveEvery value of his PSK case
             (WstxAutoTxOffset::'CL-097-05'), or every unanswered call while that value is 0, is
             a change point: with AutoKeys::txChanges changes made he is left, else one more
             change is made, the count goes back to 0, and with a value of 1 or more, and
             before his first progress, AutoOperation moves its Tx. A change point counts as
             one of the txChanges also where no move is made (a moveEvery of 0, or after his
             first progress).
             The LeaveMode alone decides how long an OtherStation is called. While it keeps the
             OtherStation, AutoOperation gives ResetRepetitions through
             WstxTargetChoice::'CL-119-08' at each list of the OtherStation's parity at which
             QSOStatus::repetitionsLeft is 1, before the settings' repetition limit
             (WstxQsoTransmit::'CL-039-06') would stop the QSO, and calls on; AutoOperation
             never waits for the operator because of the limit.
             At a leaving AutoOperation gives StopQSO, which ends the QSO as
             WstxStandardQso::'CL-011-04' says; AutoActivity::left names the OtherStation and the
             reason (repetitions, gone, txChanges), his retry pause starts, and AutoOperation
             takes the same list as a waiting AutoOperation (WstxTargetChoice::'CL-039-05',
             WstxCqWhenIdle::'CL-097-08').
             A retry pause lasts AutoKeys::retryMinutes from the period start of the last list
             AutoOperation took when it began: at a list whose period starts before its end
             the OtherStation is not called on the band and OperatingMode he was left on; he
             can be called on another band or OperatingMode. Only a switchOn and a change of the
             OperatingStrategy clear the pauses.
             AutoOperation gives StopQSO for the QSO in progress also: at a list, while a contest is
             in force, whose period lies outside the ContestTimes (a started QSO gets none:
             AutoOperation operates it on under these rules until it ends, and starts nothing
             after it, with outsideContestTimes); when Rx control reports not ready, at that
             ReceiveReadiness; after a stop of its transmission as the rules below say; and as
             WstxAutoMode::'CL-039-22' and WstxAutoMode::'CL-081-01' say. It gives StopQSO for no
             other cause: not while OwnStation's band is unknown, and not for a more valuable
             OtherStation or an OtherStation that calls OwnStation, which wait for the next
             pick.
             The QSO's transmission stopped while the QSO stays (QSOStatus::stopCause):
             refused, with QSOStatus::stopRefusal: packRefused and frequencyOutOfRange are an
             error: AutoActivity::error names the kind and the OtherStation until the error ends
             (WstxTargetChoice::'CL-119-08') or until AutoOperation goes off; the QSO, also a
             started one, is ended with StopQSO, AutoActivity::left names the OtherStation
             with LeaveReason refused, and his retry pause starts. A reason of Tx control
             (clockNotSynchronized, busy, transmitUnsupported, notReady) makes AutoOperation wait
             with the reason WstxTargetChoice::'CL-119-08' maps from it; every other refusal
             (stalePeriod, misalignedPeriod, staleRequest, duplicateSequence) with no reason.
             radioOrOutputLost makes AutoOperation wait with transmit. A CallStation that prepared
             the QSO and whose answer carries a reason of Tx control makes AutoOperation wait with
             the reason CL-119-08 maps from that answer, and the QSO is taken as one whose
             transmission stopped with that reason. After each of these but the error, a QSO that is
             not started is ended with StopQSO, with no retry pause, and AutoOperation picks from
             the next list; a started QSO keeps its state, and AutoOperation gives TransmitNext of
             the message due (WstxQsoControl::QSO::nextMessageSlot) at each following list of the
             OtherStation's parity until one carries no reason of Tx control; the QSO then goes on
             under its leave rules (while it waits its transmission is off, so no list is an
             unanswered call). halt, by a Halt or OwnStation's faultMode, switches
             AutoOperation off (WstxAutoMode::'CL-081-01').
             txWatchdog, a stop by the repetition limit that came all the same (a limit of 1):
             while the LeaveMode keeps the OtherStation AutoOperation gives ResetRepetitions,
             which begins a new count of QSOStatus::repetitions and starts the QSO again
             (WstxQsoTransmit::'CL-039-06'), while the unanswered calls count on; a
             QSO in progress at the switchOn that the limit stopped before it is taken so at the
             first list of the OtherStation's parity (WstxAutoMode::'CL-039-22').
             A QSO in progress at the switchOn whose transmission is off by another cause
             (faultMode, a refusal or a loss kept it, or it was prepared and never started) is
             taken at the first list of the OtherStation's parity as one whose transmission
             stopped then: with no wait reason of its own, a QSO that is not started is ended with
             StopQSO, with no retry pause, and AutoOperation picks from the next list, and a
             started QSO gets TransmitNext of the message due at that list and at each following
             one of the OtherStation's parity until one carries no reason of Tx control, as above.
             For a QSO that is not started, at one list the causes are taken in this order, the
             first decides, and the order counts: the end of the ContestTimes (StopQSO); the
             leaving. Both can apply, and the first decides. For a started QSO the end of the
             ContestTimes gives no StopQSO: its leaving is taken as at every list.
             At the end of the ContestTimes no start follows: outsideContestTimes applies.
             LeaveCount is given while the QSO is in progress, by the LeaveMode: the unanswered
             calls left, the minutes left, or the Tx changes left, and staying. */
        assume WstxValueOrder::'CL-039-02' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-006-02' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        assume 'CL-097-06' { in :>> auto = auto; in :>> backend = backend; }
        require WstxAutoTxOffset::'CL-039-09' { in :>> auto = auto; in :>> backend = backend; }
        require WstxTargetChoice::'CL-119-08' { in :>> auto = auto; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-043'> 'AutoOperation leaves an OtherStation by the LeaveMode' {
        subject auto : AutoService;
        @CaseLevel { level = 1; }
        enum def LeaveCase {
            enum calls; enum callsHeard;
            enum callsHeardThenNot {
                doc /* Heard at the unanswered calls before leaveCalls is reached, not at the one
                     that reaches it: left there. */ }
            enum untilLogged; enum contestCounting; enum contestStaying;
            enum contestStayingMoreValuable;
            enum contestWithoutRank {
                doc /* Needs class contest and his RankingResult in the list without a rank: the
                     RankingResult he was called on stands in its place. */ }
            enum contestMoveEveryZero {
                doc /* The moveEvery value of his PSK case is 0: every unanswered call is a
                     change point, counted as a Tx change, and moves nothing. */ }
        }
        enum def LeaveProgress {
            enum none; enum answer; enum busy;
            enum calledOnMessageAgain {
                doc /* Needs the OtherStation called as one that calls OwnStation: the
                     message AutoOperation called on, repeated, is no progress. */ }
        }
        enum def QSOOrigin {
            enum calledByAutoOperation;
            enum inProgressAtSwitchOn {
                doc /* A QSO started before the switchOn: its counts start at 0 at the
                     switchOn, untilLogged from the first list AutoOperation takes after it,
                     and no message of his is left out of its progress. */ }
            enum expiredAtSwitchOn {
                doc /* Needs a QSO in progress at the switchOn that the repetition limit
                     stopped before it: AutoOperation gives ResetRepetitions at the first list
                     of the OtherStation's parity. */ }
            enum startedOffAtSwitchOn {
                doc /* Needs a started QSO in progress at the switchOn whose transmission
                     faultMode, a refusal or a loss stopped, which stop alike: TransmitNext of
                     the message due at the first list of the OtherStation's parity. */ }
            enum preparedAtSwitchOn {
                doc /* Needs a QSO prepared and never started at the switchOn: StopQSO at the
                     first list of the OtherStation's parity, with no retry pause. */ }
            enum goesOnAtOperatingStrategyChange {
                doc /* Needs a started QSO at a change of the OperatingStrategy: it goes on, its
                     counts start at 0 and untilLogged from his newest DecodedMessage before the
                     change. */ }
        }
        enum def QSOEnd {
            enum none; enum receiveNotReady;
            enum contestTimesEnd { doc /* Needs a contest in force. */ }
            enum contestTimesEndStarted {
                doc /* Needs a contest in force and a started QSO. */ }
            enum refusedClockStarted { doc /* Needs a started QSO. */ }
            enum beyondLimit {
                doc /* QSOStatus::repetitionsLeft 1 while the LeaveMode keeps the
                     OtherStation. */ }
            enum stoppedByLimit {
                doc /* Needs a repetition limit of 1: the stop txWatchdog is followed by
                     ResetRepetitions while the LeaveMode keeps him. */ }
            enum bandUnknown {
                doc /* OwnStation's band becomes unknown: AutoOperation gives no StopQSO and
                     operates the QSO on. */ }
            enum moreValuableOrCallsOwnStation {
                doc /* Stands for a more valuable OtherStation and an OtherStation that calls
                     OwnStation in the list, for which AutoOperation alike gives no StopQSO. */ }
        }
        enum def LeaveList { enum callableInIt; enum noneInIt; }
        enum def Retry {
            enum within; enum 'after';
            enum otherBand {
                doc /* Stands for another band and another OperatingMode, on which he is called
                     alike. */ }
            enum leftWithBandUnknown {
                doc /* Needs him left while the band was unknown: the pause applies only while
                     the band is unknown. */ }
            enum clearedBySwitchOn { doc /* Needs an off and a switchOn within the pause. */ }
            enum clearedByOperatingStrategyChange {
                doc /* Needs a change of the OperatingStrategy within the pause. */ }
        }
        in leaveMode : LeaveCase default LeaveCase::calls {
            ref varies :> auto.rules.rules;
            ref variesToo :> auto.hearing.answer.otherStationHearing; }
        in progress : LeaveProgress default LeaveProgress::none {
            ref varies :> auto.decodedMessages.decodedMessage; ref variesToo :> auto.qso.status; }
        in origin : QSOOrigin default QSOOrigin::calledByAutoOperation {
            ref varies :> auto.control.switchAutoOperation; ref variesToo :> auto.qso.status;
            ref variesAlso :> auto.rules.rules; }
        in ending : QSOEnd default QSOEnd::none {
            ref varies :> auto.ranked.ranked; ref variesToo :> auto.decodedMessages.readiness;
            ref variesAlso :> auto.qso.status; }
        in leaveList : LeaveList default LeaveList::callableInIt {
            ref varies :> auto.ranked.ranked; }
        in retry : Retry default Retry::within {
            ref varies :> auto.ranked.ranked; ref variesToo :> auto.control.context;
            ref variesAlso :> auto.control.switchAutoOperation;
            ref variesAsWell :> auto.rules.rules; }
        objective { verify 'CL-097-04'; }
    }

    requirement <'CL-097-06'> 'No unanswered call counted while the OtherStation is busy' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* While AutoOperation is on, AutoOperation MUST count no unanswered call of the QSO
             in progress while its OtherStation is in another QSO, however many there are, and
             move no Tx because he is busy
             (WstxAutoMode::AutoOperation); it starts when AutoOperation goes on and ends when
             AutoOperation goes off. A pause starts when the QSOStatus AutoOperation takes shows
             QSOStatus::busyWith present and ends when it shows it absent or the QSO ended.
             The OtherStation is busy while QSOStatus::busyWith is present, as the QSO gives it
             (WstxStandardQso::'CL-010-28').
             An unanswered call (CL-097-04) while he is busy is a paused call: it counts nothing
             for the LeaveMode and for the moves (WstxAutoTxOffset::'CL-097-05'), and
             AutoActivity::pausedCalls counts it. The unanswered call is the one CL-097-04
             judges at a list of the same QSO. pausedCalls goes back to 0 when the message
             due changes (QSO::nextMessageSlot), at progress, when the QSO ends and at a change
             of the OperatingStrategy (WstxAutoMode::'CL-039-22'); the end of a pause (busyWith
             absent) keeps it, and a later pause of the same message due counts on. No number
             of paused calls makes an unanswered call count again. The QSO's own count of its
             transmissions (QSOStatus::repetitions) goes on, and CL-097-04's rule on the
             repetition limit keeps that count from stopping the QSO. His signal
             within the clearance of the Tx moves it also while he is busy
             (WstxAutoTxOffset::'CL-097-05'); the move when he answers another callsign is qso's
             (WstxHoldTx::'CL-010-11'). */
        assume WstxStandardQso::'CL-010-28' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        assume 'CL-097-04' { in :>> auto = auto; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-097-011'> 'The busy OtherStation' {
        subject auto : AutoService;
        @CaseLevel { level = 1; }
        enum def PauseEnd {
            enum stillBusy;
            enum busyEnded {
                doc /* busyWith absent while the message due stays: pausedCalls is kept, and a
                     later busy pause of the same message due counts on from it. */ }
            enum messageDueChanged;
            enum progress {
                doc /* A message of his to the shack's callsign, which also clears busyWith:
                     pausedCalls goes back to 0. */ }
            enum qsoEnded;
            enum operatingStrategyChanged;
        }
        enum def PausedSoFar {
            enum fewerThanLimit;
            enum beyondLimit {
                doc /* Needs more paused calls of one message due than the repetition limit:
                     none of them counts, and none makes an unanswered call count again. */ }
        }
        in pauseEnd : PauseEnd default PauseEnd::stillBusy {
            ref varies :> auto.qso.status; ref variesToo :> auto.rules.rules; }
        in paused : PausedSoFar default PausedSoFar::fewerThanLimit {
            ref varies :> auto.qso.status; }
        objective { verify 'CL-097-06'; }
    }
}
