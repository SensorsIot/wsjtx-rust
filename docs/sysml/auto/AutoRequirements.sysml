package WsjtRustAutoRequirements {
    doc /* The rules of Auto and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-039-22'> 'Auto switched on' {
        subject auto : WsjtRustAuto::Auto;
        doc /* When the station switches Auto on ('CL-081-01'), Auto MUST start with its memory
             empty, under every operating strategy and every contest, and work on a QSO or a CQ in
             progress.
             Auto is based on the standard operation, the manual selector's ('CL-010-43'): it gives
             its starts and its HaltQSO over operationPort and reads there how the QSO stands. The
             rules of the standard operation hold while Auto is on, and where a rule of Auto says
             otherwise it takes the place of the standard one.
             Auto exists while autoOn is true. It saves nothing: the station left last, the CQ
             counts (the lists of the CQ wait and the CQs without an answer) and the CQ pause are
             its memory, and at its start there is no station left, no CQ pause, and both CQ counts
             are 0.
             The selection ('CL-010-41') stays the same while Auto is on (CL-039-35). Whether a
             contest's rules allow automatic operation is the operator's to decide. Auto changes no
             setting ('CL-081-01').
             A QSO or a CQ in progress when Auto starts stays, but a CQ while a context reason holds
             then (CL-097-08).
             When Auto goes on or off with a QSO in progress, the counts of that QSO
             ('CL-010-44') begin anew, he counts as one that has answered, and the first list taken
             after it gives the text the next is compared with; leaveCount is absent until that
             list. When Auto goes on or off, left ('CL-010-46') is absent.
             Under hound too Auto counts and leaves by the LeaveMode, and gives HaltQSO at a list it
             takes while the QSO's messageToSend is absent.
             While Auto is on, a transmission that started before the CallStation makes an
             unanswered call of the QSO too.
             Auto reads no shack time: each moment it measures is the periodStartMs of a list it
             took. */
        require WsjtRustManualSelectorRequirements::'CL-010-43' {
            in :>> manualSelector = (auto.that as WsjtRustShack::OwnStation).manualSelector; }
        require 'CL-097-08' { in :>> auto = auto; }
        @CoderChoice { what = "leaveCount from Auto's start to the first list"; }
        @LeftOpen {
            what = "how a rule of Auto takes the place of one of the manual selector while Auto is "
                + "on, as long as nothing of the manual selector depends on Auto";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-039-35'> 'What the operator cannot do while Auto is on' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST have to itself the starts of its station and every value it
             uses that the operator can change: what the operator or an agent asks for then of
             these is refused or starts nothing, as 'CL-119-09' says for what runs.
             While Auto is on at a station (autoOn), refused are: by the station a
             SetOperatingMode ('CL-008-07'), a SetOperatingStrategy ('CL-063-03'), a
             SetSpecialActivity ('CL-024-06') and a SetLogFields; by transmit a Tune that switches
             on and a level finding ('CL-111-06'), and the waterfall's request for a Tx offset; by
             receive the waterfall's request for an Rx offset; by the QSO Free ('CL-010-35'); by
             ranking a change of its ignore list and the clearing of its alerts ('CL-042-02',
             'CL-042-04'); by the station's slice twin a ChooseBand ('CL-008-11').
             While Auto is on at any station, refused are: the selection and the end of a contest
             ('CL-063-10'), a change of the radio settings ('CL-005-02'), at which Auto would stay
             on without a live slice, and a change of the callsign.
             A double-click and the CQ button start nothing and end nothing (takesChoices,
             'CL-010-29'), and are answered as 'CL-003-08' says.
             The refusal of the waterfall's request for an Rx or Tx offset, and that of Free, is
             told by no item: the StationUI gives no such request while Auto is on ('CL-010-16'),
             and one an agent gives then ('CL-012-02') is ignored. It changes nothing, its answer is
             v alone ('CL-003-08'), and the offset among the values shows it.
             Halt QSO, Emergency halt, a Tune switched off, Auto switched off and all else that
             'CL-119-09' always lets pass pass here too. Auto's own starts and its requests for a Tx
             offset are no requests of the operator. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-34'> 'Auto\'s status given' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST keep its status as values the controls read
             (autoStatusPort), each as the rule that keeps it last set it: why it waits
             (waitReason, CL-039-05), the station left last (left), the leave count (leaveCount,
             'CL-010-46'), the lists left of the CQ pause (cqPauseLeft, CL-097-11) and the Tx offset
             it chose last (txChoice, CL-039-09).
             left names the station given up last ('CL-010-46') or left last for one that calls the
             station (CL-039-36), with the reason, and stays until the next one or until Auto goes
             off.
             At Auto's start waitReason, left, leaveCount, cqPauseLeft and txChoice are absent; a
             context reason that holds then is named at once (CL-039-05).
             Whether Auto is on, and why it went off, is the station's ('CL-081-01'). */
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-039-36' { in :>> auto = auto; }
        require 'CL-097-11' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-05'> 'Auto calls the station in the top line of the list' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST call, at the RankedList of each complete period it takes
             while no QSO and no CQ is in progress, the station of the first RankedMessage of that
             list when that one has a rank, and start nothing while a context reason applies.
             Auto takes the lists the standard operation takes ('CL-010-44', rankedListPort), and a
             QSO or a CQ is in progress as 'CL-010-41' says (operationPort). Each decision is taken
             at the list that brings what it needs.
             A list has something to call when its first RankedMessage has a rank. Auto chooses
             nothing itself: ranking alone says who has a rank and who stands first ('CL-097-02',
             'CL-097-03', 'CL-063-04'), and that is the top line Band Activity shows.
             At a list it takes while waiting without a context reason and with something to call,
             Auto sets the Tx offset by the Tx offset choice (CL-039-09) and gives CallStation
             with the decoded message of the first RankedMessage (operationPort). Where that
             CallStation begins nothing ('CL-111-02'), as for a contest serial too high, Auto
             calls nobody at this list, which counts nothing for the CQ, and takes the next one.
             One that gives an answer to a repeat after a logged QSO ('CL-010-42') begins no QSO in
             progress: Auto stays waiting and takes the next list.
             At a list with nothing to call it follows CL-097-08. The StartRefused of a start
             (operationPort) changes nothing else at Auto, here and in CL-097-08. Auto gives a start
             only while no QSO with a station is active, after the QSOEnded of the one before, and
             from a CQ a CallStation at once (CL-097-08). A list that comes between the end of a
             QSO or a CQ and its QSOEnded is taken at the QSOEnded.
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
             When a station is given up ('CL-010-45') or left for one that calls the station
             (CL-039-36), Auto takes the list of that same period, at which it was left, as waiting.
             Where it so takes the list of a period whose list had come before the end, it takes
             it as ranking gives it again at that end, with the retry pause of the station whose
             QSO ended ('CL-039-02', 'CL-097-15').
             After every other QSOEnded with wasLogged false, as after the operator's Halt QSO,
             which passes while Auto is on ('CL-011-04'), Auto stays on and takes the next list.
             What such an end does to a CQ is CL-097-08's. */
        require 'CL-098-08' { in :>> auto = auto; }
        require 'CL-039-36' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @CoderChoice { what = "a list between the end of a QSO or CQ and its QSOEnded"; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-039-004'> 'Auto calls the station in the top line' {
        subject auto : WsjtRustAuto::Auto;
        @CaseLevel { level = 1; }
        enum def PickList {
            enum severalRanked { doc /* Auto calls the first, whatever its kind. */ }
            enum firstWithoutRank { doc /* No RankedMessage of the list has a rank. */ }
            enum firstStartsNothing {
                doc /* Under rtty the contest serial is too high for the station's message: the
                       CallStation of the first begins nothing, the second is not called, and Auto
                       takes the next list. */
            }
            enum incompleteList;
            enum givenAgain {
                doc /* The list of a period Auto has taken comes again, with another first
                       RankedMessage, at no end of a QSO: no start. */
            }
        }
        enum def PickBefore {
            enum noEndBefore; enum completionBeforeList;
            enum completionAfterList {
                doc /* The list of the completing message's period comes, then the QSO completes,
                       and the list is given again with another first RankedMessage: Auto calls the
                       station of that one. */
            }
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
        in pickList : PickList default PickList::severalRanked {
            ref :> auto.rankedListPort.rankedList;
            ref :> auto.operationPort.callStation; ref :> auto.operationPort.qsoActive; }
        in pickBefore : PickBefore default PickBefore::noEndBefore {
            ref :> auto.operationPort.qsoEnded; ref :> auto.rankedListPort.rankedList; }
        in contextReason : PickReason default PickReason::noContextReason {
            ref :> auto.freeSlotsPort.receiveReady; ref :> auto.settingsPort.callsign;
            ref :> auto.settingsPort.gridLocator; ref :> auto.activityInForce;
            ref :> auto.settingsPort.selectedContest; ref :> auto.rankedListPort.rankedList; }
        objective { verify 'CL-039-05'; }
    }

    verification <'TC-039-062'> 'Auto works the top line, one QSO after another' {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def Course {
            doc /* What the periods and the operator bring, and what the station does. Auto is on at
                   the start of each. In FT4. */
            enum stationsInTurn {
                doc /* Auto works the station in the top line, logs it and goes on to the next one.
                       One of the stations heard is wanted and is therefore called before the
                       others; these follow in the order of the strategy's criteria, the first of
                       them decoded last. A directed CQ that is not for the shack is not answered.
                       With nobody left Auto calls CQ and works the station that answers. */
            }
            enum callerFirst {
                doc /* After a QSO that has been answered, a station that calls the shack comes
                       first, though the strategy excludes its DXCCEntity ('CL-097-02'). A station
                       that does not answer is left after leaveCalls calls; when it then calls the
                       shack it is answered, also in its retry pause ('CL-097-15'). */
            }
            enum inContest {
                doc /* Under a selected contest whose activity carries a contest serial the QSO
                       exchange is the contest's, the contest serial goes up when it is first sent,
                       and a station that brings a new Multiplier comes after the callers and before
                       one that brings none. */
            }
            enum autoSwitchedOff {
                doc /* Auto is switched off during an answered QSO: it runs to its end, and nothing
                       new begins. Switched off during a call without an answer: the call stops; a
                       transmission on the air runs to its end, and none follows. */
            }
        }
        in course : Course default Course::stationsInTurn {
            ref :> station.receive.decodingPort.decodedMessage;
            ref :> station.receive.decodingPort.periodDecoded;
            ref :> station.settingsPort.operatingStrategies; ref :> station.settingsPort.wantedList;
            ref :> station.settingsPort.selectedContest; ref :> station.activityInForce;
            ref :> station.autoPort.setAuto; ref :> station.qso.messageToSend;
            ref :> station.qso.completedQSOPort.nextContestSerial;
            ref :> station.ui.bandActivity.rankingPort.rankedList;
            ref :> station.qso.completedQSOPort.completedQSO; }
        objective {
            verify 'CL-039-05' { subject :>> auto = station.auto; }
            verify 'CL-097-08' { subject :>> auto = station.auto; }
            verify WsjtRustManualSelectorRequirements::'CL-010-43' {
                subject :>> manualSelector = station.manualSelector; }
            verify WsjtRustManualSelectorRequirements::'CL-010-44' {
                subject :>> manualSelector = station.manualSelector; }
            verify WsjtRustManualSelectorRequirements::'CL-010-45' {
                subject :>> manualSelector = station.manualSelector; }
            verify WsjtRustStationRequirements::'CL-081-01';
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = station.qso; }
            verify WsjtRustRankingRequirements::'CL-039-03' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-063-04' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-097-02' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-097-03' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-097-15' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-124-02' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustShackLogRequirements::'CL-085-03' {
                subject :>> shackLog = (station.that as WsjtRustShack::Shack).shackLog; }
        }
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

    requirement <'CL-039-36'> 'Auto leaves a station for one that calls the station' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on and the selection's AutoKeys::leaveForCallingStations is true, Auto
             MUST leave the other station of the QSO in progress, when he has not answered, at once
             for a station that calls the station.
             It does so at a list it takes that holds a RankedMessage of the kind callsOwnCallsign
             of another station ('CL-097-02') while he has not answered ('CL-010-44') and no
             context reason applies (CL-039-05), also while he is busy. It gives HaltQSO
             (operationPort), and left names him with the reason callingStation, also where the
             LeaveMode gives him up at that list. One that has answered is never left so. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-097-08'> 'Auto transmits CQ when idle' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST, with the selection's CQ when idle on, transmit CQ after
             cqWaitPeriods lists with nothing to call, call from the CQ the station of the first
             RankedMessage at a list of the other parity that has something to call, and end the
             CQ after cqCalls CQs without an answer.
             The CQ wait: with AutoKeys::cqWhenIdle on, Auto, waiting, counts one for each list of
             either parity it takes with nothing to call (CL-039-05); a list taken while a context
             reason applies counts nothing and leaves the count; a list with something to call
             leaves the count, and Auto calls. At each list with nothing to call at which the count
             has reached AutoKeys::cqWaitPeriods, Auto sets the Tx offset by the Tx offset choice
             (CL-039-09) and gives StartCQ (operationPort). A StartCQ after which no CQ is in
             progress ('CL-111-02' says which start nothing) leaves the count where it is, so
             StartCQ is given again at the next list with nothing to call. A StartCQ that starts
             the CQ ends the wait. With cqWhenIdle off Auto counts nothing and never transmits CQ.
             The count is 0 at Auto's start (CL-039-22) and whenever the QSO or the CQ in progress
             ends while Auto stays on; the first list Auto takes as waiting after the end counts
             as the first. The list of the period at which the end came counts as the first only
             where Auto takes it as waiting (CL-039-05); after every other end, also of the CQ at
             cqCalls with cqQuietPeriods 0 (CL-097-11), the next list is the first.
             During the CQ, at each list of the parity opposite ownParity with something to call,
             Auto calls the station of the first RankedMessage, as CL-039-05 calls it, with the Tx
             offset the Tx offset choice keeps for a call from the CQ; a station answering the CQ
             stands in that list as every station that calls the station. With nothing to call the
             CQ goes on. A list of the CQ's own parity changes nothing.
             A context reason that comes up during the CQ (CL-039-05), or that holds already at
             Auto's start with a CQ in progress, makes Auto end it with HaltQSO and wait with the
             reason.
             A CQ goes without an answer at each list of the parity opposite ownParity that Auto
             takes during the CQ, whose period follows one in which a transmission of the station
             started (lastTransmissionStartMs), and at which Auto gives no CallStation that starts
             a QSO; a CallStation that starts one is the answer, and it ends the CQ: its QSO is
             the QSO in progress. One that gives an answer to a repeat after a logged
             QSO ('CL-010-42') ends the CQ too, with no QSOEnded: Auto waits, and the next list is
             the first of the CQ wait.
             The CQs without an answer are counted from 0 at the StartCQ Auto gave, and for a CQ in
             progress at Auto's start from that start.
             The CQ ends at the list at which it has made AutoKeys::cqCalls CQs without an answer,
             and not at the start of its last transmission, since Auto must hear the answer to that
             one: Auto ends it with HaltQSO and waits; the CQ pause of CL-097-11 follows and takes
             the place of the CQ wait: after it StartCQ is given as at a count that has reached
             cqWaitPeriods.
             The autoKeys alone decide how long Auto transmits CQ.
             A CQ that the operator's Halt QSO ends leaves Auto on, waiting, and the count starts
             anew. */
        require 'CL-097-11' { in :>> auto = auto; }
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @CoderChoice { what = "a context reason at Auto's start ends the CQ in progress"; }
        @CoderChoice { what = "which list counts as the first of the CQ wait after an end"; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-097-11'> 'The CQ pause' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST, after it ended its CQ at AutoKeys::cqCalls CQs without
             an answer (CL-097-08), call no CQ for AutoKeys::cqQuietPeriods lists and still call at
             every list with something to call (CL-039-05).
             A CQ pause starts at the list at which CL-097-08 ends the CQ at cqCalls CQs without
             an answer. Auto's start (CL-039-22) ends it. Every other
             end of the CQ (Halt QSO, a context reason, a station called from it) is
             followed by the CQ wait of CL-097-08.
             The pause lasts cqQuietPeriods lists, counted as the CQ wait counts its lists
             (CL-097-08): each list taken with nothing to call counts one, a list taken while a
             context reason applies counts nothing, and a list whose PeriodDecoded is not complete
             is not taken. During it Auto calls no CQ and still calls as CL-039-05 says; the QSO
             such a call starts ends the pause, and the CQ wait follows the QSO's end; a call that
             gives an answer to a repeat after a logged QSO ('CL-010-42') does not end it. After
             the last list of the pause Auto gives StartCQ at the next list with nothing to call,
             as CL-097-08 does at a count that has reached cqWaitPeriods: the pause takes the place
             of the CQ wait, and the two do not add. With cqQuietPeriods 0 there is no pause, and
             the CQ wait follows.
             cqPauseLeft gives the lists left of the pause, one less at each list that counts for
             it; the list at which the CQ ends does not count. It is absent once the last list of
             the pause is counted, and with cqQuietPeriods 0. */
        @CoderChoice { what = "the list that ends the CQ, and cqPauseLeft at the pause's end"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-09'> 'The Tx offset choice' {
        subject auto : WsjtRustAuto::Auto;
        doc /* Each time Auto calls a station, transmits CQ or moves the Tx offset (CL-039-05,
             CL-097-08, CL-097-05, CL-097-13), Auto MUST take the Tx offset by the choice of
             'CL-010-47' and ask transmit for it before the start (TxOffsetChoice,
             freeSlotChoiceLimits), whatever holdTx is.
             It chooses for a call (forCall), for its CQ (forCQ), for a move (forMove) and, at a
             CallStation given during a CQ, for a call from a CQ (forCallFromCQ).
             His signals, those of the station Auto calls or works, are the offsets of every
             decoded message of his in his newest period in the list Auto took; where that list
             has none of his, those of his newest period Auto knows in this QSO, first the
             message he was called on.
             Auto reads the free slot status (freeSlotsPort.freeSlotStatus) and the Tx offset
             (txOffsetPort.txOffset) at the moment it chooses; it acts on no change of either.
             Auto asks transmit for the choice with SetTxOffset (txOffsetPort), so the Rx offset
             stays. A choice equal to the current Tx offset asks nothing. A CallStation
             that starts nothing (CL-039-05) leaves the Tx offset asked for it, and the next
             choice starts from that one.
             txChoice names each choice and the level of its offset (TxChoice), also a choice made
             by nearness and one that keeps the current Tx offset; a move with no candidate left
             makes no choice and leaves txChoice as it was. */
        require WsjtRustQSORequirements::'CL-010-47' {
            in :>> qso = (auto.that as WsjtRustShack::OwnStation).qso; }
        @CoderChoice { what = "his signals where the list Auto took has none of his"; }
        @CoderChoice { what = "the Tx offset after a CallStation that starts nothing"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-05'>
    'Auto moves its Tx offset between unanswered calls and off its other station'
    {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST move the Tx offset of the QSO in progress between
             unanswered calls, until the QSO's first progress ('CL-010-44'), as the PSK case of the
             other station says, and move it off him whenever a signal of his comes within the
             clearance of the Tx offset.
             At each unanswered call that counts ('CL-010-44') the count since the call or the last
             move rises by one; at the one at which it reaches or passes the moveEvery value of his
             PSK case ('CL-010-45') Auto moves the Tx offset; a value of 0 never moves.
             Under LeaveMode::contest the moves come at the change points of 'CL-010-45' instead,
             but at the one at which he is given up and while that value is 0.
             The move is the Tx offset choice's (CL-039-09).
             After the QSO's first progress no move of the PSK case is made, in every LeaveMode.
             The count goes back to 0 at progress and when a move of the PSK case changes the Tx
             offset; one that leaves the Tx offset where it is keeps the count, so the next
             unanswered call moves again. No other move touches the count: not the clearance move
             below, not a move of CL-097-13.
             At each list of the other station's parity, while the QSO is in progress, Auto moves
             the Tx offset by the Tx offset choice when a signal of the other station (CL-039-09)
             is within the clearance of the Tx offset ('CL-010-47'), before the next transmission,
             in every LeaveMode, also after progress and while he is busy. That he is busy moves
             nothing by itself. */
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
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
             stands for the signal [f, f + width) of the OperatingMode, 'CL-010-47'); the other
             station's own signals are CL-097-05's.
             The station is heard clearly while the last signal report of the other station in
             this QSO (operationPort.qsoExchangeRcvd, in whole dB) is above
             moveOffLimits::clearlyHeardDb; without one it is not. Its last message was
             answered when the last list of the other station's parity brought progress
             ('CL-010-44'). A CQ has neither.
             The move is the Tx offset choice's (CL-039-09), which leaves out the candidates whose
             signal overlaps that of the current Tx offset; Auto asks for it before the next
             transmission, and it never changes a transmission on the air. At a list at which
             CL-097-05 moves the Tx offset, at which the other station is given up or left
             ('CL-010-45', CL-039-36) or at which Auto calls a station (CL-039-05, CL-097-08), that
             move or the Tx offset of that call is the one move, and this rule makes none. */
        require 'CL-097-05' { in :>> auto = auto; }
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-097-08' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }
}
