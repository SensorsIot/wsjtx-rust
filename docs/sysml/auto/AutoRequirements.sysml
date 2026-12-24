package WsjtRustAutoRequirements {
    doc /* The rules of Auto and their test cases. */
    private import ScalarValues::Boolean;
    private import ScalarValues::Integer;
    private import WstxMarks::*;
    private import WsjtRustSettings::OperatingMode;

    requirement <'CL-039-22'> 'Auto switched on' {
        subject auto : WsjtRustAuto::Auto;
        doc /* When the station switches Auto on ('CL-081-01'), Auto MUST start with its memory
             empty, under every operating strategy and every contest, work on a QSO or a CQ in
             progress, and start anew at each change of the selection while it is on.
             Auto exists while autoOn is true. It saves nothing: the retry pauses, the station
             left out at the next pick (CL-039-05), the station left last, the CQ counts (the
             lists of the CQ wait and the CQs without an answer) and the CQ pause are its memory,
             and at its start there is no retry pause, no station left out, no station left, no CQ
             pause, and both CQ counts are 0.
             Default is an operating strategy like every other, with its own leave mode: Auto
             works by the autoKeys of the contest selected for the shack
             (settingsPort.selectedContest) while there is one, else of the station's operating
             strategy (selectedStrategy), as the settings hold them
             (settingsPort.operatingStrategies, settingsPort.contests). That contest or strategy
             is here the selection. Whether a contest's rules allow automatic operation is the
             operator's to decide.
             Auto changes no setting ('CL-081-01'). What the QSO leaves undone while autoOn is
             true ('CL-010-01', 'CL-010-11', 'CL-039-06') leaves to Auto which station that calls
             the station is answered (CL-097-08), where the Tx offset stays (CL-039-09) and when
             what goes unanswered ends (CL-097-04, CL-097-08).
             A QSO or a CQ in progress when Auto starts stays: from then on Auto works it as the
             QSO or CQ in progress (CL-097-04, CL-097-08). Two end at Auto's start: a QSO while
             receive is not ready then (CL-097-04), and a CQ while a context reason holds then
             (CL-097-08).
             A change of the selection while Auto is on starts Auto anew without the station
             switching it off: Auto gives HaltQSO for the CQ and for a QSO that is not started
             (QSO::started), a started QSO goes on and Auto works it by the new keys, and the
             memory is empty as at its start: no retry pause, no station left out or left, no
             count of the QSO, both CQ counts 0 and no CQ pause. A QSO that is not started at the
             change was Auto's choice by the keys before it, and goes. txChoice is no part of the
             memory: it stays at a change of the selection.
             A changed key of the same strategy or contest counts from the next list Auto takes.
             The selection changes while Auto is on only when a ContestFile in use leaves the
             selected contest out ('CL-063-10'): a SelectContest and a SetOperatingStrategy are
             refused then ('CL-119-09').
             Auto reads no shack time: each moment it measures is the periodStartMs of a list it
             took. */
        require 'CL-097-04' { in :>> auto = auto; }
        require 'CL-097-08' { in :>> auto = auto; }
        @CoderChoice { what = "txChoice stays at a change of the selection"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-042'> 'Auto goes on or starts anew' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def SwitchBefore { enum firstStart; enum afterAnOff; }
        enum def SwitchTrigger { enum autoSwitchedOn; enum selectionChanged; enum keysChanged; }
        enum def SwitchHolding { enum noQSO; enum notStarted; enum startedQSO; }
        in autoBefore : SwitchBefore default SwitchBefore::firstStart { ref :> auto.retryPauses; }
        in trigger : SwitchTrigger default SwitchTrigger::autoSwitchedOn {
            ref :> auto.selectedStrategy; ref :> auto.settingsPort.selectedContest;
            ref :> auto.settingsPort.operatingStrategies; }
        in holding : SwitchHolding default SwitchHolding::noQSO {
            ref :> auto.startPort.qsoActive; ref :> auto.startPort.started; }
        objective { verify 'CL-039-22'; }
    }

    requirement <'CL-039-34'> 'Auto\'s status given' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST keep its status as values the controls read
             (autoStatusPort), each as the rule that keeps it last set it: why it waits
             (waitReason, CL-039-05), the station it left last, the retry pauses and the leave
             count (left, retryPauses, leaveCount, CL-097-04), the lists left of the CQ pause
             (cqPauseLeft, CL-097-11) and the Tx offset it chose last (txChoice, CL-039-09).
             At Auto's start waitReason, left, leaveCount, cqPauseLeft and txChoice are absent and
             retryPauses is empty; a context reason that holds then is named at once (CL-039-05).
             Whether Auto is on, and why it went off, is the station's ('CL-081-01'). */
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-097-04' { in :>> auto = auto; }
        require 'CL-097-11' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-059'> 'Auto\'s status at its start and at each change' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def StatusTrigger { enum statusChanged; enum atAutoStart; enum atAutoStartWithReason; }
        in trigger : StatusTrigger default StatusTrigger::statusChanged {
            ref :> auto.waitReason; ref :> auto.left; ref :> auto.retryPauses;
            ref :> auto.leaveCount; ref :> auto.cqPauseLeft;
            ref :> auto.txChoice; ref :> auto.freeSlotsPort.receiveReady; }
        objective { verify 'CL-039-34'; }
    }

    requirement <'CL-039-05'> 'Auto calls the most valuable station that can be called' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST call, at the RankedList of each complete period it takes
             while no QSO and no CQ is in progress, the first station of that list that can be
             called, and start nothing while a context reason applies.
             Auto takes the RankedList ranking gives for each PeriodDecoded (rankedListPort,
             'CL-039-02') once, when its PeriodDecoded has complete true. At a list whose
             PeriodDecoded has complete false Auto decides nothing: no call, no unanswered call,
             no move, no count for the CQ and no HaltQSO. Each decision is taken at the list that
             brings what it needs. A QSO is in progress while startPort.qsoActive is true with an
             otherCallsign, a CQ while it is true without one.
             A RankedMessage can be called when it has a rank, its station is not in its retry
             pause on the station's band and OperatingMode (CL-097-04) or its message is one of a
             station that calls the station, by 'CL-097-02' with keptCallsigns as Auto reads it at
             the list, and, at the first pick after a QSO ended, logged or ended by another, it is
             not that QSO's other station: he is left out there. Of the ranking results of one
             callsign the first in the list counts. Auto keeps no list of the stations it worked:
             ranking gives a worked station no rank, by the worked line of 'CL-097-02' while the
             strategy's skipWorked is on and by the duplicate QSO of 'CL-063-04', but a wanted one
             ('CL-124-02') and, under an operating strategy, one that calls the station. With
             skipWorked off Auto may call a station worked on the band in the OperatingMode
             again.
             At a list it takes while waiting without a context reason, Auto calls the first
             RankedMessage that can be called: it sets the Tx offset by the Tx offset choice
             (CL-039-09) and gives CallStation with that result's decoded message (startPort).
             A CallStation after which no QSO with that station is active ('CL-010-01' says which
             start nothing) leaves that result out at this list, and Auto goes on with the next
             one that can be called. With none it follows CL-097-08. The StartRefused of a start
             (startPort) changes nothing at Auto, here and in CL-097-08. Auto gives a start only
             while no QSO is active, after the QSOEnded of the one before ('CL-111-02'), and from
             a CQ a CallStation at once (CL-097-08). A list that comes between the end of a QSO
             or a CQ and its QSOEnded is taken at the QSOEnded.
             The context reasons (WaitReason), in this order: noReceive while receive is not
             ready (freeSlotsPort.receiveReady false, 'CL-006-02'); callsignOrGridUnusable while
             the shack's callsign (settingsPort.callsign) is no standard callsign (here the
             standard call of Protocol.md 1.3.1 with or without /R or /P, as the QSO's messages
             take it), or the shack has no grid locator (settingsPort.gridLocator) or, under
             euVHF, none of the length 'CL-010-12' needs; activitySet while activityInForce is
             not none and no contest is selected; offBand from a list with RankedList::offBand
             true to one with it false; noQSOExchange as CL-098-08 gives it.
             While one applies Auto starts nothing and counts nothing for the CQ. waitReason names
             the first that applies, in this order, and is absent with none; the order counts,
             and every two neighbouring reasons can both apply.
             At its start Auto takes the context reasons that hold then; offBand comes with the
             first list it takes.
             When the QSO in progress is logged (a QSOEnded with wasLogged true), Auto waits and
             takes as waiting the list of the period that carried the other station's completing
             message: when that list comes after the QSOEnded, at its coming; when it came
             before, at the QSOEnded. A completion at the start of an own transmission (Tx5 or Tx4
             RR73, 'CL-010-02') has no such list, and Auto takes the next list.
             At a leaving Auto ends the QSO with HaltQSO (CL-097-04) and takes that same
             RankedList, at which CL-097-04 left the station, as waiting, with that station in its
             retry pause from it.
             An end by another is a QSOEnded with wasLogged false that follows no HaltQSO of Auto:
             the operator's Halt QSO, which passes while Auto is on ('CL-011-04'). Auto stays on.
             The station left out gets no retry pause; with nothing else that can be called
             there, that list counts for the CQ wait as one with nothing to call. What an end by
             another does to a CQ is CL-097-08's. */
        require 'CL-098-08' { in :>> auto = auto; }
        require 'CL-097-04' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @CoderChoice { what = "a list between the end of a QSO or CQ and its QSOEnded"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-004'> 'Auto calls the most valuable station' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def PickList {
            enum firstCallable; enum firstInRetryPause;
            enum firstInRetryPauseCalls {
                doc /* The first station of the list is in his retry pause on the station's band and
                       OperatingMode and calls the station: Auto calls him. */
            }
            enum firstInRetryPauseSignsOff {
                doc /* The first station of the list is in his retry pause and in keptCallsigns, and
                       sends an RR73 to the shack's callsign: Auto calls him. */
            }
            enum firstOfEndedQSO {
                doc /* The first station of the list, a wanted one, is the other station of the QSO
                       logged last: Auto calls the next one at this list, and the first again at a
                       later one; its run: pickBefore completionAfterList. */
            }
            enum sameCallsignTwice; enum noneCallable; enum firstStartsNothing;
            enum incompleteList;
        }
        enum def PickBefore {
            enum noEndBefore; enum completionBeforeList; enum completionAfterList;
            enum completionByOwnTransmission; enum endByAnotherBefore;
        }
        enum def PickReason {
            enum noContextReason; enum noReceive; enum callsignNotStandard;
            enum gridTooShort {
                doc /* Under a contest with euVHF the shack's grid locator has 4 characters: the
                       reason is callsignOrGridUnusable. */
            }
            enum activitySet; enum offBand;
        }
        in pickList : PickList default PickList::firstCallable {
            ref :> auto.rankedListPort.rankedList; ref :> auto.retryPauses;
            ref :> auto.keptCallsigns;
            ref :> auto.startPort.callStation; ref :> auto.startPort.qsoActive;
            ref :> auto.settingsPort.callsign; }
        in pickBefore : PickBefore default PickBefore::noEndBefore {
            ref :> auto.startPort.qsoEnded; ref :> auto.rankedListPort.rankedList; }
        in contextReason : PickReason default PickReason::noContextReason {
            ref :> auto.freeSlotsPort.receiveReady; ref :> auto.settingsPort.callsign;
            ref :> auto.settingsPort.gridLocator; ref :> auto.activityInForce;
            ref :> auto.settingsPort.selectedContest; ref :> auto.rankedListPort.rankedList; }
        objective { verify 'CL-039-05'; }
    }

    requirement <'CL-098-08'> 'Auto waits when it cannot work the contest' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on under a selected contest, Auto MUST wait, with the reason
             noQSOExchange, while the station cannot transmit the contest's QSO exchange.
             The station cannot transmit it while activityInForce is fieldDay or rtty and the
             station's qsoExchange is absent, or is present and none 'CL-010-12' can send under
             activityInForce: no message can be made then ('CL-010-12'). Both give
             noQSOExchange.
             It is a context reason of CL-039-05, after offBand: while it applies
             Auto starts nothing and counts nothing for the CQ, and when it comes up during the CQ
             it ends the CQ (CL-097-08).
             This is not the contest's rule on automatic operation, which the station does not
             read: it is whether Auto can make the contest's QSOs at all. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-098-022'> 'Auto waits when the contest\'s QSO exchange cannot be sent' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def ExchangeCase {
            enum exchangeGiven; enum exchangeAbsent; enum noExchangeNeeded;
            enum exchangeNotSendable {
                doc /* qsoExchange is present and is none 'CL-010-12' can send under
                       activityInForce. */
            }
        }
        in exchangeCase : ExchangeCase default ExchangeCase::exchangeAbsent {
            ref :> auto.activityInForce; ref :> auto.qsoExchange; }
        in duringCQ : Boolean default false { ref :> auto.startPort.qsoActive; }
        in contestSelected : Boolean default true { ref :> auto.settingsPort.selectedContest; }
        objective { verify 'CL-098-08'; }
    }

    requirement <'CL-097-04'> 'Auto leaves a station by the operating strategy\'s LeaveMode' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST leave an other station that does not answer by the
             LeaveMode of the selection ('CL-039-22'), and at once for a station that calls the
             station while the selection's leaveForCallingStations is true, call him again on that
             band and in that OperatingMode only after his retry pause unless he calls the
             station, give HaltQSO for the QSO in progress only where its rules say, and show how
             far that QSO is from being left (leaveCount).
             The QSO is the one in progress (CL-039-05), whoever started it, and the other station
             is its otherCallsign; the QSO says whether it is started (startPort, QSO::started).
             At the CallStation Auto gives for it the counts start at 0 and it has no progress,
             also where an earlier QSO with him goes on ('CL-010-34').
             For a QSO in progress when Auto starts (CL-039-22) the counts start at 0, for
             untilLogged the period of the first list Auto takes stands for his newest decoded
             message until a list it takes carries one of his, and no message of his is left out
             of its progress: Auto did not call him. At a change of the selection the counts of a
             started QSO that goes on start at 0 too, and its newest decoded message for
             untilLogged is his newest one before the change.
             The calls of the QSO go unanswered at each list of the other station's parity (the
             opposite of ownParity) that Auto takes, whose period follows one in which a
             transmission of the station started (lastTransmissionStartMs), and that brings no
             progress: each such list counts one unanswered call. This count is not the QSO's own
             count of its transmissions ('CL-039-06'). Progress is a decoded message of the list's
             period from the other station to the shack's callsign (settingsPort.callsign), also a
             message he repeats; only a repeat of the message Auto called him on, where that
             message was to the shack's callsign, is no progress. Progress puts every count of the
             QSO back to 0. An unanswered call while the other station is busy counts for nothing:
             it is a paused call (CL-097-06).
             The other station hears the station while pskSpotsInUse is true and heardBy holds his
             callsign ('CL-039-20').
             With LeaveMode::calls he is left at the first unanswered call at which the count
             reaches or passes AutoKeys::leaveCalls, or AutoKeys::leaveCallsHeard while he hears
             the station; LeaveCount::remaining is the count at which he is left less the count,
             at least 1.
             With untilLogged he is left at the first list of his parity whose period starts
             AutoKeys::goneMinutes or more after the period of his newest decoded message (first
             the decoded message he was called on), also after his answer, and in which he is not
             decoded.
             With contest, while he is decoded in the list, hears the station and no ranking
             result that can be called stands before his own in the list, he stays and no
             unanswered call counts; under a selected contest, when his RankedMessage there has
             no rank, the RankedMessage he was called on stands in its place, by the order of
             'CL-063-04'. Otherwise, with contest, an unanswered call at which the count since the
             call or the last change point reaches or passes the moveEvery value of his PSK case
             (CL-097-05), or every unanswered call while that value is 0, is a change point: with
             AutoKeys::txChanges changes made he is left, else one more change is made, and with
             a value of 1 or more, and before his first progress, Auto moves the Tx offset. At
             every change point the count goes back to 0, also where the move leaves the Tx
             offset where it is. A change point counts as one of the txChanges also where no move
             is made (a moveEvery of 0, or after his first progress).
             With AutoKeys::leaveForCallingStations true, the QSO in progress is a call without
             progress while Auto gave CallStation for it since its start or the last change of the
             selection, the decoded message Auto called him on is not to the shack's callsign, and
             no list Auto took since brought progress. At a list Auto takes while the QSO is a call
             without progress and no context reason applies (CL-039-05), in which a station that
             calls the station can be called (CL-039-05, which names what calls the station; an RR73
             or a 73 of a station in keptCallsigns does), Auto leaves him at that list
             with the reason callingStation, also while he is busy (CL-097-06) and also where the
             LeaveMode leaves him at that list. At that list Auto calls the first RankedMessage of
             a station that calls the station that can be called, in the order of the list
             ('CL-097-03'), before any other; a CallStation that starts nothing goes on with the
             next such one, and with none left the list is taken as CL-039-05 takes it. A QSO with
             progress, a QSO Auto started on a message to the shack's callsign, and a QSO in
             progress at Auto's start or going on across a change of the selection are never left
             for a station that calls the station. Under both values the paused calls
             (CL-097-06) and leaveCount stay as this requirement gives them.
             The LeaveMode and leaveForCallingStations alone decide how long a station is called:
             while Auto is on no repetition limit halts the QSO ('CL-039-06').
             At a leaving Auto gives HaltQSO (startPort), which ends the QSO as 'CL-011-04' says;
             left names the station and the reason (LeaveReason: repetitions, gone, txChangesUsed,
             callingStation), his retry pause starts, and Auto takes the same list as waiting
             (CL-039-05, CL-097-08).
             A retry pause lasts AutoKeys::retryMinutes from the period start of the list at which
             he was left: at a list whose period starts before its end Auto does not call him by
             its own pick on the band and in the OperatingMode he was left on; a RankedMessage of
             his that calls the station can be called during his pause, and he can be called on
             another band or in another OperatingMode. A station left while the band was unknown
             is in his pause only
             while the band is unknown. Only Auto's start and a change of the selection clear the
             pauses (CL-039-22); retryPauses holds them.
             Auto gives HaltQSO for the QSO in progress also: when receive turns not ready
             (freeSlotsPort.receiveReady false), at once, and at Auto's start for a QSO in
             progress while receive is not ready then; for a QSO whose messageToSend is absent
             at a list Auto takes, which sends no more ('CL-010-03'), with no retry pause, and Auto
             picks from the next list; and as CL-039-22 says. It gives HaltQSO for no other
             cause: not while the station's band is unknown, not for a more valuable station, and
             with leaveForCallingStations false not for a station that calls the station; they
             wait for the next pick.
             leaveCount is present while the QSO is in progress, by the LeaveMode: the unanswered
             calls left, the minutes left, rounded up so that a begun minute counts as one, or
             the Tx offset changes left (remaining), and staying. At Auto's start, also with a
             QSO in progress, and at a change of the selection it is absent (CL-039-34), and it is
             present from the first list Auto takes while the QSO is in progress. */
        require 'CL-097-06' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @CoderChoice {
            what = "leaveCount from Auto's start or a change of the selection to the first list";
        }
        @CoderChoice { what = "the minutes left rounded up"; }
        @CoderChoice { what = "HaltQSO at Auto's start while receive is not ready"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-043'> 'Auto leaves a station by the LeaveMode' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def LeaveCase {
            enum callsNotHeard; enum callsHeard; enum callsHeardThenNot; enum untilLogged;
            enum contestCounting; enum contestStaying; enum contestStayingMoreValuable;
            enum contestWithoutRank; enum contestMoveEveryZero;
        }
        enum def LeaveProgress {
            enum noProgress; enum answerCame; enum whileBusy; enum calledOnMessageAgain;
        }
        enum def QSOOrigin {
            enum calledByAuto; enum inProgressAtAutoStart; enum notSendingAtAutoStart;
            enum goesOnAtSelectionChange;
            enum calledAgainAfterLeaving {
                doc /* Auto left him, and calls him again on his message to the shack's callsign,
                       the QSO started already: the counts start at 0. */
            }
        }
        enum def QSOEnd {
            enum noHaltQSO; enum receiveNotReady; enum sendsNoMore; enum bandBecomesUnknown;
            enum moreValuable;
        }
        enum def ForCallers {
            enum leaveAndAnswer;
            enum leaveByLeaveMode {
                doc /* leaveForCallingStations false: no HaltQSO, the station that calls the
                       station waits for the next pick; its run: caller callerInList. */
            }
        }
        enum def CallerCase {
            enum noCaller;
            enum callerInList {
                doc /* A station that calls the station can be called in a list while the call has
                       no progress: Auto leaves him there with callingStation, his retry pause
                       starts, and Auto calls the caller at that list. */
            }
            enum keptCallerSignsOff {
                doc /* As callerInList, the caller a station in keptCallsigns that sends an RR73 to
                       the shack's callsign. */
            }
            enum callersInListOrder {
                doc /* Two stations that call the station and a wanted station before them in the
                       list: Auto calls the first of the two callers in the order of the list. */
            }
            enum firstCallerStartsNothing {
                doc /* The CallStation of the first caller starts nothing: Auto calls the second;
                       with none left it takes the list as CL-039-05 takes it. */
            }
            enum callerAtLeaveModeLeaving {
                doc /* The list at which the LeaveMode leaves him carries a caller: the reason is
                       callingStation, and the caller is called. */
            }
            enum callerWhileBusy {
                doc /* He is busy: he is left all the same; its run: leaveProgress whileBusy. */
            }
            enum callerAfterProgress {
                doc /* The call had progress: no HaltQSO; its run: leaveProgress answerCame. */
            }
            enum callerOnCalledMessage {
                doc /* Auto called him on a message to the shack's callsign: no HaltQSO. */
            }
            enum callerAtAutoStart {
                doc /* The QSO was in progress at Auto's start: no HaltQSO; its run: origin
                       inProgressAtAutoStart. */
            }
            enum callerWhileContextReason {
                doc /* A context reason applies at the list: no HaltQSO. */
            }
        }
        enum def LeaveList { enum callableInIt; enum noneInIt; }
        enum def Retry {
            enum withinPause; enum afterPause; enum onOtherBand; enum leftWithBandUnknown;
            enum clearedByAutoStart; enum clearedBySelectionChange;
        }
        in leaveCase : LeaveCase default LeaveCase::callsNotHeard {
            ref :> auto.settingsPort.operatingStrategies; ref :> auto.settingsPort.contests;
            ref :> auto.heardBy; ref :> auto.pskSpotsInUse; }
        in leaveProgress : LeaveProgress default LeaveProgress::noProgress {
            ref :> auto.rankedListPort.rankedList; ref :> auto.startPort.busyWith; }
        in origin : QSOOrigin default QSOOrigin::calledByAuto {
            ref :> auto.startPort.qsoActive; ref :> auto.startPort.messageToSend;
            ref :> auto.selectedStrategy; ref :> auto.settingsPort.selectedContest; }
        in ending : QSOEnd default QSOEnd::noHaltQSO {
            ref :> auto.rankedListPort.rankedList; ref :> auto.freeSlotsPort.receiveReady;
            ref :> auto.startPort.messageToSend; ref :> auto.band; }
        in leaveList : LeaveList default LeaveList::callableInIt {
            ref :> auto.rankedListPort.rankedList; }
        in retry : Retry default Retry::withinPause {
            ref :> auto.rankedListPort.rankedList; ref :> auto.band; ref :> auto.operatingMode;
            ref :> auto.retryPauses; ref :> auto.settingsPort.selectedContest; }
        in forCallers : ForCallers default ForCallers::leaveAndAnswer {
            ref :> auto.settingsPort.operatingStrategies; ref :> auto.settingsPort.contests; }
        in caller : CallerCase default CallerCase::noCaller {
            ref :> auto.rankedListPort.rankedList; ref :> auto.settingsPort.callsign;
            ref :> auto.keptCallsigns;
            ref :> auto.startPort.callStation; ref :> auto.startPort.haltQSO;
            ref :> auto.left; ref :> auto.retryPauses; ref :> auto.freeSlotsPort.receiveReady; }
        objective { verify 'CL-097-04'; }
    }

    requirement <'CL-097-06'> 'No unanswered call counted while the station is busy' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST count no unanswered call of the QSO in progress while its
             other station is in another QSO, however many there are, and move no Tx offset
             because he is busy.
             The other station is busy while startPort.busyWith is present, as the QSO keeps it
             ('CL-010-28').
             An unanswered call (CL-097-04) while he is busy is a paused call: it counts nothing
             for the LeaveMode and for the moves (CL-097-05). The count of unanswered calls stands
             meanwhile and goes on from there once he is not busy.
             A signal of his within the clearance of the Tx offset moves it also while he is busy
             (CL-097-05); the move when he answers another callsign is the QSO's busy move
             ('CL-010-11'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-097-011'> 'The busy station' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def PauseEnd {
            enum stillBusy;
            enum busyEnded { doc /* The count goes on from where it stood. */ }
        }
        in pauseEnd : PauseEnd default PauseEnd::stillBusy {
            ref :> auto.startPort.busyWith; ref :> auto.rankedListPort.rankedList;
            ref :> auto.leaveCount; }
        objective { verify 'CL-097-06'; }
    }

    requirement <'CL-097-08'> 'Auto transmits CQ when idle' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST, with the selection's CQ when idle on, transmit CQ after
             cqWaitPeriods lists with nothing to call, answer from the CQ the first station that
             can be called, at the lists of the other parity, in the order of the selection, and
             end the CQ after cqCalls CQs without an answer.
             The CQ wait: with AutoKeys::cqWhenIdle on, Auto, waiting, counts one for each list of
             either parity it takes in which nothing can be called; a list taken while a context
             reason applies counts nothing and leaves the count; a list with something to call
             leaves the count, and Auto calls (CL-039-05). At each list with nothing to call at
             which the count has reached AutoKeys::cqWaitPeriods, Auto sets the Tx offset by the
             Tx offset choice (CL-039-09) and gives StartCQ (startPort). A StartCQ after which no
             CQ is in progress ('CL-111-02' says which start nothing) leaves the count where it
             is, so StartCQ is given again at the next list with nothing to call. A StartCQ that
             starts the CQ ends the wait. With cqWhenIdle off Auto counts nothing and never
             transmits CQ.
             The count is 0 at Auto's start, at a change of the selection (CL-039-22) and whenever
             the QSO or the CQ in progress ends while Auto stays on; the first list Auto takes as
             waiting after the end counts as the first, also a list with nothing to call but the
             station left out (CL-039-05). The list at which the end came counts as the first
             only at a leaving (the RankedList at which CL-097-04 left the station) and at a
             completion by a message in it (CL-039-05); after every other end Auto makes, also of
             the CQ at cqCalls with cqQuietPeriods 0 (CL-097-11), the next list is the first.
             During the CQ, at each list of the parity opposite ownParity, Auto calls the first
             RankedMessage that can be called, as CL-039-05 calls it, with the Tx offset the Tx
             offset choice keeps for a call from the CQ; a station answering the CQ is one of
             them, and the order of the selection decides which station that calls the station
             comes first ('CL-097-03', 'CL-063-04'); with nothing to call the CQ goes on. A list
             of the CQ's own parity changes nothing. While autoOn is true the QSO by itself
             answers no station that calls the station ('CL-010-01').
             A context reason that comes up during the CQ (CL-039-05), or that holds already at
             Auto's start with a CQ in progress, makes Auto end it with HaltQSO and wait with the
             reason.
             A CQ goes without an answer at each list of the parity opposite ownParity that Auto
             takes during the CQ, whose period follows one in which a transmission of the station
             started (lastTransmissionStartMs), and at which Auto gives no CallStation that starts
             a QSO; a CallStation that starts one is the answer, and it ends the CQ: its QSO is
             the QSO in progress (CL-097-04). The CQs without an answer are counted from 0 at the
             StartCQ Auto gave, and for a CQ in progress at Auto's start from that start.
             At the list at which the CQ has made AutoKeys::cqCalls CQs without an answer, Auto
             ends it with HaltQSO and waits; the CQ pause of CL-097-11 follows and takes the place
             of the CQ wait: after it StartCQ is given as at a count that has reached
             cqWaitPeriods.
             The autoKeys alone decide how long Auto transmits CQ: while Auto is on no repetition
             limit halts the CQ ('CL-039-06').
             A CQ whose messageToSend is absent at a list Auto takes sends no more ('CL-010-03'):
             Auto ends it with HaltQSO, and the count starts anew. A CQ that another ends (an end
             by another, CL-039-05) leaves Auto on, waiting, and the count starts anew. */
        require 'CL-097-11' { in :>> auto = auto; }
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-097-04' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @CoderChoice { what = "a context reason at Auto's start ends the CQ in progress"; }
        @CoderChoice { what = "which list counts as the first of the CQ wait after an end"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-045'> 'The CQ when idle, its count and the calls from it' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def CqOrigin {
            enum startCQGiven; enum inProgressAtAutoStart; enum notSendingAtAutoStart;
        }
        enum def CountStart {
            enum afterAutoStart; enum afterCompletion; enum afterLeaving; enum afterEndByAnother;
            enum afterCQEnd; enum afterSelectionChange;
        }
        enum def WaitList { enum nothingCallable; enum callable; enum reasonApplies; }
        enum def DuringCq {
            enum cqGoesOn; enum callableOnOtherParity; enum callableOnOwnParity; enum reasonComesUp;
            enum cqCallsReached;
        }
        in cqWhenIdleOn : Boolean default true {
            ref :> auto.settingsPort.operatingStrategies; ref :> auto.settingsPort.contests; }
        in cqOrigin : CqOrigin default CqOrigin::startCQGiven {
            ref :> auto.startPort.startCQ; ref :> auto.startPort.qsoActive;
            ref :> auto.startPort.messageToSend; }
        in countStart : CountStart default CountStart::afterAutoStart {
            ref :> auto.startPort.qsoEnded; ref :> auto.settingsPort.selectedContest; }
        in waitList : WaitList default WaitList::nothingCallable {
            ref :> auto.rankedListPort.rankedList; ref :> auto.freeSlotsPort.receiveReady; }
        in duringCQ : DuringCq default DuringCq::cqGoesOn {
            ref :> auto.rankedListPort.rankedList; ref :> auto.freeSlotsPort.receiveReady;
            ref :> auto.lastTransmissionStartMs; }
        objective { verify 'CL-097-08'; }
    }

    requirement <'CL-097-11'> 'The CQ pause' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST, after it ended its CQ at AutoKeys::cqCalls CQs without
             an answer (CL-097-08), call no CQ for AutoKeys::cqQuietPeriods lists and still call
             every station that can be called.
             A CQ pause starts at the list at which CL-097-08 ends the CQ at cqCalls CQs without
             an answer. Auto's start and a change of the selection (CL-039-22) end it. Every other
             end of the CQ (an end by another, a CQ that sends no more, a context reason, a
             station called from it) is followed by the CQ wait of CL-097-08.
             The pause lasts cqQuietPeriods lists, counted as the CQ wait counts its lists
             (CL-097-08): each list taken with nothing to call counts one, a list taken while a
             context reason applies counts nothing, and a list whose PeriodDecoded is not complete
             is not taken. During it Auto calls no CQ and still calls every station that can be
             called (CL-039-05); the QSO such a call starts ends the pause, and the CQ wait
             follows the QSO's end. After the last list of the pause Auto gives StartCQ at the
             next list with nothing to call, as CL-097-08 does at a count that has reached
             cqWaitPeriods: the pause takes the place of the CQ wait, and the two do not add. With
             cqQuietPeriods 0 there is no pause, and the CQ wait follows.
             cqPauseLeft gives the lists left of the pause, one less at each list that counts for
             it; the list at which the CQ ends does not count. It is absent once the last list of
             the pause is counted, and with cqQuietPeriods 0. */
        @CoderChoice { what = "the list that ends the CQ, and cqPauseLeft at the pause's end"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-097-023'> 'The CQ pause counted and ended' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def PauseList { enum nothingCallable; enum callable; enum reasonApplies; }
        enum def PauseEnd {
            enum pauseRunsOut; enum qsoStarted; enum autoStart; enum selectionChanged;
        }
        in quietPeriods : Integer default 2 {
            ref :> auto.settingsPort.operatingStrategies; ref :> auto.settingsPort.contests; }
        in pauseList : PauseList default PauseList::nothingCallable {
            ref :> auto.rankedListPort.rankedList; ref :> auto.freeSlotsPort.receiveReady; }
        in pauseEnd : PauseEnd default PauseEnd::pauseRunsOut {
            ref :> auto.cqPauseLeft; ref :> auto.startPort.startCQ;
            ref :> auto.settingsPort.selectedContest; }
        objective { verify 'CL-097-11'; }
    }

    requirement <'CL-039-09'> 'The Tx offset choice' {
        subject auto : WsjtRustAuto::Auto;
        doc /* Each time Auto calls a station, transmits CQ or moves the Tx offset (CL-039-05,
             CL-097-08, CL-097-05, CL-097-13, CL-097-04), Auto MUST take the Tx offset from the
             quietest free place in the audio, clear of the station it calls, and ask transmit
             for it before the start (TxOffsetChoice, freeSlotChoiceLimits).
             Every offset f stands for the signal [f, f + width) of the OperatingMode
             (FreeSlotLimits::ft8SignalHz, ft4SignalHz).
             The clearance, one measure everywhere: a signal is within the clearance of another
             when their lower edges are less than freeSlotChoiceLimits::clearanceHz plus the
             width of the signal apart (FT8 100 Hz, FT4 140 Hz); at that distance or more it is
             clear. It decides the candidates, the call from a running CQ below and the clearance
             move of CL-097-05.
             His signals, those of the station Auto calls or works, are the offsets of every
             decoded message of his in his newest period in the list Auto took; where that list
             has none of his, those of his newest period Auto knows in this QSO, first the
             message he was called on. While none is known, no clearance is kept. A signal is
             clear of him when it is clear of each of his signals, and within his clearance when
             it is within that of any of them.
             The candidates are the offsets of the free slot status' grid
             (FreeSlotStatus::gridOffsets, one every FreeSlotLimits::stepHz) from
             freeSlotChoiceLimits::candidateLowHz up to the high offset of FreeSlotRange for
             the OperatingMode that are clear of his signals. The current Tx offset
             (txOffsetPort.txOffset) is a candidate only when it is one of them: an offset off the
             grid has no level and no judgement of the decoded stations, and is only the place
             from which the ties and the choice without a counted period measure the nearness.
             For a move, candidates whose signal overlaps that of the current Tx offset are left
             out; with none left the Tx offset stays.
             Of them, while one is left: those whose signal overlaps no station decoded in a
             counted period (FreeSlotGridOffset::decoded false); of those, the ones whose signal
             stays at or below freeSlotChoiceLimits::upperEdgeHz. So with every candidate
             on a decoded station the choice still takes one, never within the clearance of the
             station Auto calls.
             The lowest level wins (FreeSlotGridOffset::levelDb), also below the floor; of equal
             levels the current Tx offset, then the nearer to it, then the lower. What the other
             station decodes at his end plays no part; the clearance is kept from his own signals.
             Without a counted period no station is decoded in a counted period and the upper
             edge plays no part: the current Tx offset is chosen when it is a candidate, else the
             nearest candidate, the lower on a tie; the choice is made by nearness, and its level
             is absent.
             A call from a running CQ keeps the CQ's Tx offset unless it is within the clearance
             of the station it calls; then the nearest candidate clear of him and, while one is
             free, of the decoded stations, the lower on a tie, by nearness and not by level. A
             call that keeps the CQ's Tx offset is a choice by nearness too: its level is absent.
             The levels, the decoded stations and the counted periods are those of the free slot
             status receive gives
             (freeSlotsPort.freeSlotStatus, 'CL-065-01'). Auto reads them, and the Tx offset, at
             the moment it chooses; it acts on no change of either.
             Auto asks transmit for the choice with SetTxOffset (txOffsetPort), so the Rx offset
             stays; while autoOn is true the start of a QSO moves no Tx offset ('CL-010-11'). A
             choice equal to the current Tx offset asks nothing. Every candidate lies within
             transmit's txOffsetRange, so no SetTxOffset of the choice is refused. A CallStation
             that starts nothing (CL-039-05) leaves the Tx offset asked for it, and the next
             choice starts from that one.
             txChoice names each choice and the level of its offset (TxChoice), also a choice made
             by nearness and one that keeps the current Tx offset; a move with no candidate left
             makes no choice and leaves txChoice as it was.
             The QSO takes its offset by this choice ('CL-010-11'): at a start with a station
             without Auto for a call or for a call from a CQ, and at its busy move for a move. */
        @CoderChoice { what = "his signals where the list Auto took has none of his"; }
        @CoderChoice { what = "the Tx offset after a CallStation that starts nothing"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-010'> 'The quietest free Tx offset chosen' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def TxOffsetTrigger {
            enum forCallStation; enum forStartCQ; enum forMove; enum forCallFromCQ;
            enum forMoveWithNoneLeft;
        }
        enum def CountedPeriods { enum someCounted; enum noneCounted; }
        enum def OtherStationPlace {
            enum clearOfTx; enum withinClearanceOfTx;
            enum twoSignals {
                doc /* Two signals of his in his newest period, one clear of the current Tx offset
                       and one within its clearance: the choice is clear of both; its runs:
                       trigger forCallStation, and trigger forCallFromCQ, and trigger forMove. */
            }
        }
        enum def FloorLevels { enum atOrAbove; enum belowFloor; }
        in trigger : TxOffsetTrigger default TxOffsetTrigger::forCallStation {
            ref :> auto.rankedListPort.rankedList; ref :> auto.startPort.qsoActive;
            ref :> auto.txOffsetPort.setTxOffset; }
        in countedPeriods : CountedPeriods default CountedPeriods::someCounted {
            ref :> auto.freeSlotsPort.freeSlotStatus; }
        in freeOfDecodedMessages : Boolean default true {
            ref :> auto.freeSlotsPort.freeSlotStatus; }
        in belowEdgeFree : Boolean default true { ref :> auto.freeSlotsPort.freeSlotStatus; }
        in tie : Boolean default false { ref :> auto.freeSlotsPort.freeSlotStatus; }
        in otherStationPlace : OtherStationPlace default OtherStationPlace::clearOfTx {
            ref :> auto.rankedListPort.rankedList; ref :> auto.txOffsetPort.txOffset; }
        in floorLevels : FloorLevels default FloorLevels::atOrAbove {
            ref :> auto.freeSlotsPort.freeSlotStatus; }
        in currentIsCandidate : Boolean default true { ref :> auto.txOffsetPort.txOffset; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> auto.operatingMode; }
        assert constraint levelsNeedCounted {
            countedPeriods == CountedPeriods::someCounted or (freeOfDecodedMessages
                and belowEdgeFree
                and floorLevels == FloorLevels::atOrAbove) }
        assert constraint noOtherStationForCQ {
            trigger != TxOffsetTrigger::forStartCQ
                or otherStationPlace == OtherStationPlace::clearOfTx }
        objective { verify 'CL-039-09'; }
    }

    requirement <'CL-097-05'>
    'Auto moves its Tx offset between unanswered calls and off its other station'
    {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST move the Tx offset of the QSO in progress between
             unanswered calls, until the other station's first progress, as his PSK case says,
             and move it off the other station whenever a signal of his comes within the
             clearance of the Tx offset.
             The PSK case of the other station: noPSKSpots while pskSpotsInUse is false; otherwise
             heard while heardBy holds his callsign; notHeard while sendingPSKSpots holds his
             callsign and heardBy does not; noPSKSpots otherwise, also while it is unknown
             ('CL-039-20'). The order counts, and the first that applies decides. Their moveEvery
             values are AutoKeys::moveEveryHeard, AutoKeys::moveEveryNotHeard and
             AutoKeys::moveEveryNoReports.
             At each unanswered call (CL-097-04) the count since the call or the last move, a
             count of the QSO, rises by one; at the unanswered call at which it reaches or passes
             the moveEvery value of the case Auto moves the Tx offset; a value of 0 never moves.
             Under LeaveMode::contest the moves come at the change points of CL-097-04 instead.
             The move is the Tx offset choice's (CL-039-09).
             After the other station's first progress no move of the PSK case is made, in every
             LeaveMode; under contest the change points still count, and txChanges still leaves.
             An unanswered call while the other station is busy counts nothing and moves nothing:
             it is a paused call (CL-097-06).
             The count goes back to 0 when a move of the PSK case changes the Tx offset; under
             LeaveMode::calls and untilLogged one that leaves the Tx offset where it is keeps the
             count, so the next unanswered call moves again; under contest the count goes back to
             0 at every change point (CL-097-04). No other move touches the count: not the
             clearance move below, not a move of CL-097-13, not the QSO's busy move.
             At each list of the other station's parity, while the QSO is in progress, Auto moves
             the Tx offset by the Tx offset choice when a signal of the other station is within
             the clearance of the Tx offset (both CL-039-09), before the next transmission, in every
             LeaveMode, also after progress and while he is busy. */
        require 'CL-097-04' { in :>> auto = auto; }
        require 'CL-097-06' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-022'> 'Auto moves its Tx offset' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def PskCase { enum notHeard; enum heard; enum noPSKSpots; }
        enum def MoveEvery { enum moveEveryPositive; enum moveEveryZero; }
        enum def OtherStationAnswered {
            enum notAnsweredYet; enum answeredOnce; enum answeredUnderContest;
        }
        enum def Moved { enum txOffsetChanged; enum txOffsetKept; }
        enum def MoveLeaveMode { enum underCalls; enum underContest; }
        enum def OtherStationNear { enum clearOfOtherStation; enum withinClearance; }
        in pskCase : PskCase default PskCase::notHeard {
            ref :> auto.pskSpotsInUse; ref :> auto.heardBy; ref :> auto.sendingPSKSpots; }
        in otherStationAnswered : OtherStationAnswered
            default OtherStationAnswered::notAnsweredYet {
            ref :> auto.rankedListPort.rankedList; }
        in otherStationBusy : Boolean default false { ref :> auto.startPort.busyWith; }
        in moveEvery : MoveEvery default MoveEvery::moveEveryPositive {
            ref :> auto.settingsPort.operatingStrategies; ref :> auto.settingsPort.contests; }
        in moved : Moved default Moved::txOffsetChanged { ref :> auto.txOffsetPort.txOffset; }
        in moveLeaveMode : MoveLeaveMode default MoveLeaveMode::underCalls {
            ref :> auto.settingsPort.operatingStrategies; ref :> auto.settingsPort.contests; }
        in otherStationNear : OtherStationNear default OtherStationNear::clearOfOtherStation {
            ref :> auto.rankedListPort.rankedList; ref :> auto.txOffsetPort.txOffset; }
        assert constraint contestAnswer {
            otherStationAnswered != OtherStationAnswered::answeredUnderContest or
                moveLeaveMode == MoveLeaveMode::underContest }
        assert constraint changedNeedsAMove {
            moved == Moved::txOffsetKept or (moveEvery == MoveEvery::moveEveryPositive
                and otherStationAnswered == OtherStationAnswered::notAnsweredYet
                    and not otherStationBusy) }
        objective { verify 'CL-097-05'; }
    }

    requirement <'CL-097-13'> 'Auto moves off another station on its Tx offset' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on and a QSO or a CQ is in progress, Auto MUST move the Tx offset off
             another station that comes up on it in the periods the station receives in, before
             the next transmission, unless the station is heard clearly or its last message was
             answered.
             Another station comes up on the Tx offset at a list of the parity opposite ownParity
             that holds a decoded message of a callsign other than the other station's whose
             signal overlaps the signal of the Tx offset (txOffsetPort.txOffset; an offset f
             stands for the signal [f, f + width) of the OperatingMode, CL-039-09); the other
             station's own signals are CL-097-05's.
             The station is heard clearly while the last signal report of the other station in
             this QSO (startPort.qsoExchangeRcvd, in whole dB) is above
             moveOffLimits::clearlyHeardDb; without one it is not. Its last message was
             answered when the last list of the other station's parity brought progress
             (CL-097-04). A CQ has neither.
             The move is the Tx offset choice's (CL-039-09), which leaves out the candidates whose
             signal overlaps that of the current Tx offset; Auto asks for it before the next
             transmission, and it never changes a transmission on the air. At a list at which
             CL-097-05 moves the Tx offset, at which Auto leaves the other station (CL-097-04) or
             calls a station (CL-039-05, CL-097-08), that move or the Tx offset of that call is
             the one move, and this rule makes none. */
        require 'CL-097-04' { in :>> auto = auto; }
        require 'CL-097-05' { in :>> auto = auto; }
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-097-08' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-097-024'> 'Another station on the Tx offset moved off' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def OnTxOffset { enum noneOnIt; enum anotherOnIt; enum otherStationOnIt; }
        enum def MoveHeld { enum notHeld; enum heardClearly; enum lastAnswered; enum otherMove; }
        in onTxOffset : OnTxOffset default OnTxOffset::anotherOnIt {
            ref :> auto.rankedListPort.rankedList; ref :> auto.txOffsetPort.txOffset; }
        in moveHeld : MoveHeld default MoveHeld::notHeld {
            ref :> auto.startPort.qsoExchangeRcvd; ref :> auto.rankedListPort.rankedList; }
        in duringCQ : Boolean default false { ref :> auto.startPort.qsoActive; }
        objective { verify 'CL-097-13'; }
    }
}
