package WsjtRustAutoRequirements {
    doc /* The rules of Auto and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-039-22'> 'Auto switched on' {
        subject auto : WsjtRustAuto::Auto;
        doc /* When the station switches Auto on ('CL-081-01'), Auto MUST start with its memory
             empty, under every operating strategy and every contest, and leave a QSO or a CQ in
             progress as it is.
             Auto is based on the standard operation: it uses the QSO as the operator does. It gives
             CallStation and StartCQ over startPort, never HaltQSO, and the QSO's rules hold for
             them as for his.
             How the QSO stands and how it ended it reads there too, never from decoded messages. At
             each list the QSO judges first ('CL-010-41'), and Auto then acts on what the QSO shows.
             Auto exists while autoOn is true. It saves nothing: its memory is the lists of the CQ
             wait (CL-097-08), the CQ pause (CL-097-11), the count to its next move of the Tx
             offset (CL-097-05), the next station, and whether the operator chose the other station
             of the QSO in progress (both CL-039-37); at its start there is no CQ pause and no next
             station, the operator chose none, and both counts are 0.
             The selection ('CL-010-41') stays the same while Auto is on (CL-039-35). Whether a
             contest's rules allow automatic operation is the operator's to decide. Auto changes no
             setting ('CL-081-01').
             Auto reads no shack time: each moment it measures is the periodStartMs of a list it
             took or of a QSOEnded. */
        require WsjtRustQSORequirements::'CL-111-02' {
            in :>> qso = (auto.that as WsjtRustShack::OwnStation).qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-35'> 'What the operator cannot do while Auto is on' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST have to itself the starts of its station and every value it
             uses that the operator can change: what the operator or an agent asks for then of
             these is refused, as 'CL-119-09' says for what runs, or held back. The one start of
             his that it takes is the double-click on a row (CL-039-37).
             While Auto is on at a station (autoOn), refused are: by the station a
             SetOperatingMode ('CL-008-07'), a SetOperatingStrategy ('CL-063-03'), a
             SetSpecialActivity ('CL-024-06') and a SetLogFields; by transmit a Tune that switches
             on and a level finding ('CL-111-06'), and the waterfall's request for a Tx offset; by
             receive the waterfall's request for an Rx offset; by ranking a change of its ignore
             list and the clearing of its alerts ('CL-042-02', 'CL-042-04'); by the station's slice
             twin a ChooseBand ('CL-008-11').
             While Auto is on at any station, refused are: the selection and the end of a contest
             ('CL-063-10'), a change of the radio settings ('CL-005-02'), at which Auto would stay
             on without a live slice, and a change of the callsign.
             The CQ button and Free the StationUI holds back, whether they come from its page or
             from an agent ('CL-012-02'): no StartCQ or MoveToFreeSlot leaves it, nothing changes,
             and the answer is v alone ('CL-003-08').
             The refusal of the waterfall's request for an Rx or Tx offset is told by no item: the
             page gives no such request while Auto is on ('CL-010-16'), and one an agent gives then
             changes nothing, its answer is v alone, and the offset among the values shows it.
             Halt QSO, Emergency halt, a Tune switched off, Auto switched off and all else that
             'CL-119-09' always lets pass pass here too. Auto's own starts and its requests for a Tx
             offset are no requests of the operator. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-34'> 'Auto\'s status given' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST give the controls its status (autoStatusPort): why it waits
             (waitReason, CL-039-05), the lists left of the CQ pause (cqPauseLeft, CL-097-11), the
             Tx offset it chose last (txChoice, CL-039-09) and the next station (nextStation,
             CL-039-37).
             Whether Auto is on, and why it went off, is the station's ('CL-081-01'). */
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-097-11' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        require 'CL-039-37' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-37'> 'The station the operator chooses comes before Auto\'s next choice' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST call the station the operator double-clicks (StationChosen
             via bandActivityChoicePort or rxFrequencyChoicePort) before every station of the list,
             also before one that calls the station, and also in his retry pause or without a rank,
             and go on by its own rules after him.
             At the double-click Auto gives his CallStation at once (startPort) while it waits,
             while it calls CQ, and while the other station of the QSO in progress has not answered
             (qsoCounts.hasAnswered false, 'CL-010-44'); it takes the place of what runs
             ('CL-111-02'). When that station has answered, his QSO goes on to its end, and the
             chosen one is called then, before Auto judges a list (CL-039-05). While a context
             reason applies he waits with Auto and is called by the same rule once none applies. An
             end without the operator, as when receive turns not ready, does not drop him; only
             after one whose howEnded is halted ('CL-011-04') is he not called before the next
             list.
             One station waits at most: that of another double-click takes his place. A double-click
             on the other station of an answered QSO in progress changes nothing; nor does one on a
             message that names no station that can be called ('CL-010-01'), which is refused at
             once (stationNotCallable). The operator's cancel and his Halt QSO drop him
             (DropNextStation via autoStatusPort), and he goes with Auto when it is switched off or
             an emergency halt comes ('CL-081-01').
             nextStation is present while he waits and after a call of him that began nothing, and
             absent from the call that begins; one called at the double-click never stands in it.
             Once his call has begun he is worked, given up and paused as every other station, but
             until he has answered or is given up Auto does not leave him for a station that calls
             the station (CL-039-36), and a cancel does not change that.
             When he has waited and his call begins nothing, he waits no more and nothing else
             changes. The reason goes to the operator as the startRefusal of nextStation until the
             next double-click that is not refused at once, cancel or Halt QSO. What is refused at
             the double-click itself is answered by a StartRefused over the port it came by. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-38'> 'What Auto did, and why, given for the journal' {
        subject auto : WsjtRustAuto::Auto;
        doc /* Auto MUST give the shack (journalPort), as it happens, each call and each CQ it asks
             the QSO for, with why and with what it began or the QSO's refusal, what becomes of a
             station the operator chose (CL-039-37) until his call, and its waitReason.
             An AutoStart whose call takes the place of a QSO says by its startReason why Auto left
             that one's station too. NextStationWaits comes when he begins to wait and when what he
             waits for changes. A next station whose call begins nothing is dropped by that
             AutoStart, and no NextStationDropped follows. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-039-063'>
    'A station double-clicked while Auto is on comes before Auto\'s next choice'
    {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        objective {
            verify 'CL-039-37' { subject :>> auto = station.auto; }
            verify 'CL-039-05' { subject :>> auto = station.auto; }
            verify 'CL-039-36' { subject :>> auto = station.auto; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = station.qso; }
        }
    }

    verification <'TC-039-064'>
    'A chosen station that repeats its report is worked and logged once'
    {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        objective {
            verify 'CL-039-37' { subject :>> auto = shack.stations.auto; }
            verify WsjtRustQSORequirements::'CL-010-02' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = shack.stations.qso; }
        }
    }

    requirement <'CL-039-05'> 'Auto calls the station in the top line of the list' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST call, at each list it takes while no QSO and no CQ is in
             progress, the station of the first RankedMessage when that one has a rank, and start
             nothing while a context reason applies. The one exception is the station the operator
             chooses (CL-039-37).
             Auto takes the lists the QSO takes ('CL-010-44', rankedListPort). A QSO with a station
             is in progress while qsoActive (startPort) is true with an otherCallsign, a CQ while it
             is true without one; else Auto waits.
             A list has something to call when its first RankedMessage has a rank. Auto chooses
             nothing itself: ranking alone says who has a rank and who stands first ('CL-097-02',
             'CL-097-03', 'CL-063-04'), and that is the top line Band Activity shows. Auto gives
             CallStation with the decoded message of that first RankedMessage (startPort). Where it
             begins nothing ('CL-111-02'), or gives an answer to a repeat after a logged QSO
             ('CL-010-42'), Auto waits for the next list.
             At a list with nothing to call it follows CL-097-08. While it does not wait Auto calls
             a station of a list only from the CQ (CL-097-08) and as CL-039-36 says.
             The context reasons (WaitReason), in this order: noReceive while receive is not
             ready (freeSlotsPort.receiveReady false, 'CL-006-02'); callsignOrGridUnusable while
             the shack's callsign is no standard callsign or its grid locator is not what the QSO's
             messages need ('CL-010-12'); activitySet while activityInForce is not none and no
             contest is selected; offBand while the last list has RankedList::offBand true;
             noQSOExchange as CL-098-08 gives it. While one applies Auto counts nothing for the CQ,
             and a QSO or a CQ in progress goes on. waitReason names the first that applies.
             After an end Auto stays on and waits. The first list it takes then is that of the
             period the QSOEnded names (periodStartMs, 'CL-011-04'), also when that list had come
             before and ranking gives it again at the end, with the retry pause of the station whose
             QSO ended ('CL-039-02', 'CL-097-15'); where it names none, the next one. */
        require 'CL-098-08' { in :>> auto = auto; }
        require 'CL-039-36' { in :>> auto = auto; }
        require 'CL-039-37' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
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
            ref :> auto.startPort.callStation; ref :> auto.startPort.qsoActive; }
        in pickBefore : PickBefore default PickBefore::noEndBefore {
            ref :> auto.startPort.qsoEnded; ref :> auto.rankedListPort.rankedList; }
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
                       Hold Tx is on, and each of these calls goes out on the Tx offset the operator
                       set, which is clear of that station. With nobody left Auto calls CQ and works
                       the station that answers. */
            }
            enum callerFirst {
                doc /* After a QSO that has been answered, a station that calls the shack comes
                       first, though the strategy excludes its DXCCEntity ('CL-097-02'). A station
                       that does not answer is given up after leaveCalls calls; when it then calls
                       the shack it is answered, also in its retry pause ('CL-097-15'). While Auto
                       calls a station that has not answered, another station calls the shack: Auto
                       calls that one at once. */
            }
            enum inContest {
                doc /* Under a selected contest whose activity carries a contest serial the QSO
                       exchange is the contest's, the contest serial goes up when it is first sent,
                       and a station that brings a new Multiplier comes after the callers and before
                       one that brings none. */
            }
            enum autoSwitchedOff {
                doc /* Auto is switched off during an answered QSO: it runs to its end. Switched off
                       during a call without an answer: the calls go on until he is given up by the
                       operating strategy, those before the switch counted. Nothing new begins in
                       either. */
            }
        }
        in course : Course default Course::stationsInTurn {
            ref :> station.receive.decodingPort.decodedMessage;
            ref :> station.receive.decodingPort.periodDecoded;
            ref :> station.settingsPort.operatingStrategies; ref :> station.settingsPort.wantedList;
            ref :> station.settingsPort.selectedContest; ref :> station.activityInForce;
            ref :> station.settingsPort.holdTx; ref :> station.transmit.txOffset;
            ref :> station.autoPort.setAuto; ref :> station.qso.messageToSend;
            ref :> station.qso.completedQSOPort.nextContestSerial;
            ref :> station.ui.bandActivity.rankingPort.rankedList;
            ref :> station.qso.completedQSOPort.completedQSO; }
        objective {
            verify 'CL-039-05' { subject :>> auto = station.auto; }
            verify 'CL-097-08' { subject :>> auto = station.auto; }
            verify 'CL-039-36' { subject :>> auto = station.auto; }
            verify WsjtRustQSORequirements::'CL-010-11' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-45' { subject :>> qso = station.qso; }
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
             Auto starts nothing and counts nothing for the CQ.
             This is not the contest's rule on automatic operation, which the station does not
             read: it is whether Auto can make the contest's QSOs at all. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-36'> 'Auto leaves a station for one that calls the station' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, under every operating strategy and contest, Auto MUST leave the other
             station of the QSO in progress, when he has not answered, at once for a station that
             calls the station and stands first in the list, unless he is the station the operator
             chose (CL-039-37).
             It does so at a list it takes whose first RankedMessage is of the kind
             callsOwnCallsign, has a rank and is of another station ('CL-097-02'), while he has not
             answered, that list counted (qsoCounts, 'CL-010-44'), and no context reason applies
             (CL-039-05), also while he is busy. At a list at which he is given up ('CL-010-45')
             CL-039-05 holds instead.
             The CallStation takes the place of the QSO as a double-click does ('CL-111-02'). He is
             not given up, and left does not name him ('CL-010-46'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-08'> 'Auto transmits CQ when idle' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST, with the selection's CQ when idle on, transmit CQ after
             cqWaitPeriods lists with nothing to call, and call from the CQ the station of the first
             RankedMessage at a list of the other parity that has something to call.
             The CQ wait: with AutoKeys::cqWhenIdle on, Auto, waiting, counts one for each list of
             either parity it takes with nothing to call (CL-039-05); a list taken while a context
             reason applies counts nothing and leaves the count; a list with something to call
             leaves the count, and Auto calls. At each list with nothing to call at which the count
             has reached AutoKeys::cqWaitPeriods, Auto sets the Tx offset by the Tx offset choice
             (CL-039-09) and gives StartCQ (startPort). A StartCQ after which no CQ is in
             progress ('CL-111-02' says which start nothing) leaves the count where it is, so
             StartCQ is given again at the next list with nothing to call. A StartCQ that starts
             the CQ ends the wait. With cqWhenIdle off Auto counts nothing and never transmits CQ.
             The count is 0 at Auto's start (CL-039-22) and whenever the QSO or the CQ in progress
             ends while Auto stays on; the first list Auto takes as waiting after the end
             (CL-039-05) counts as the first, but after a CQ that has made its calls as CL-097-11
             says.
             During the CQ, at each list of the parity opposite ownParity with something to call
             and no context reason, Auto calls the station of the first RankedMessage, as CL-039-05
             calls it, and the call takes the place of the CQ ('CL-111-02'); a station answering
             the CQ stands in that list as every station that calls the station. With nothing to
             call the CQ goes on. A list of the CQ's own parity changes nothing. A call that gives
             an answer to a repeat after a logged QSO ('CL-010-42') ends the CQ too, with no
             QSOEnded: Auto waits, and the next list is the first of the CQ wait.
             The CQ ends by the QSO's own rule ('CL-010-41'), at the start of its last transmission.
             A station that answers this one stands in the list of the period after it, and Auto,
             waiting by then, calls him as at every list. */
        require 'CL-097-11' { in :>> auto = auto; }
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @CoderChoice { what = "which list counts as the first of the CQ wait after an end"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-11'> 'The CQ pause' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST, after a CQ that has made its calls without an answer, call
             no CQ for AutoKeys::cqQuietPeriods lists and still call at every list with something to
             call (CL-039-05).
             A CQ pause starts at the QSOEnded that says that the CQ's calls were made (cqCallsMade,
             'CL-011-04'). The lists up to and with that of the period after the one it names
             (periodStartMs) count neither for the pause nor for the CQ wait. Every other end of the
             CQ is followed by the CQ wait of CL-097-08.
             The pause lasts cqQuietPeriods lists, counted as the CQ wait counts its lists
             (CL-097-08): each list taken with nothing to call counts one, a list taken while a
             context reason applies counts nothing, and a list whose PeriodDecoded is not complete
             is not taken. During it Auto calls no CQ and still calls as CL-039-05 says, and the
             station the operator chose (CL-039-37); the QSO either call starts ends the pause, and
             the CQ wait follows the QSO's end; a call that gives an answer to a repeat after a
             logged QSO ('CL-010-42') does not end it. After
             the last list of the pause Auto gives StartCQ at the next list with nothing to call,
             as CL-097-08 does at a count that has reached cqWaitPeriods: the pause takes the place
             of the CQ wait, and the two do not add. With cqQuietPeriods 0 there is no pause, and
             the CQ wait follows.
             cqPauseLeft gives the lists left of the pause, one less at each list that counts for
             it. It is absent once the last list of the pause is counted, and with cqQuietPeriods
             0. */
        @CoderChoice { what = "cqPauseLeft at the pause's end"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-09'> 'The Tx offset choice' {
        subject auto : WsjtRustAuto::Auto;
        doc /* Each time Auto transmits CQ (CL-097-08) or moves the Tx offset during a QSO or a CQ
             (CL-097-05, CL-097-13), Auto MUST take the Tx offset by the choice of 'CL-010-47' and
             ask transmit for it (TxOffsetChoice, freeSlotChoiceLimits), whatever holdTx is.
             It chooses for its CQ (forCQ), before the StartCQ, and for a move (forMove). The Tx
             offset of a call the QSO takes ('CL-010-11').
             While activityInForce is hound Auto makes no choice: the Tx offset follows the
             Hound's rules ('CL-024-04').
             The signals of the station worked are the offsets of every decoded message of his in
             his newest period in the list Auto took; where that list has none of his, those of his
             newest period Auto knows in this QSO, first the message Auto called him on.
             Auto reads the free slot status (freeSlotsPort.freeSlotStatus) and the Tx offset
             (txOffsetPort.txOffset) at the moment it chooses; it acts on no change of either.
             Auto asks transmit for the choice with SetTxOffset (txOffsetPort), so the Rx offset
             stays. A choice equal to the current Tx offset asks nothing.
             txChoice names Auto's last choice and the level of its offset (TxChoice), also a choice
             made by nearness and one that keeps the current Tx offset; a move with no candidate
             left makes no choice and leaves txChoice as it was. It is absent from the start of a
             QSO with a station until Auto's first move in it. */
        require WsjtRustQSORequirements::'CL-010-47' {
            in :>> qso = (auto.that as WsjtRustShack::OwnStation).qso; }
        @CoderChoice { what = "his signals where the list Auto took has none of his"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-05'>
    'Auto moves its Tx offset between unanswered calls and off its other station'
    {
        subject auto : WsjtRustAuto::Auto;
        doc /* While it is on, Auto MUST move the Tx offset of the QSO in progress between
             unanswered calls, until the QSO's first progress ('CL-010-44'), as the PSK case of the
             other station says, and move it off him when a signal of his is within the clearance of
             the Tx offset at a list without progress.
             Auto decides at a list by the counts the QSO shows then (qsoCounts, CL-039-22). At a
             list at which the station is given up ('CL-010-45') or Auto calls another one
             (CL-039-36) it moves nothing, in every LeaveMode.
             At each unanswered call that counts ('CL-010-44') Auto's own count, from 0 at the start
             of the QSO and at Auto's start (CL-039-22), rises by one; at the one at which it
             reaches or passes the moveEvery value of his PSK case ('CL-010-45') Auto moves the Tx offset; a
             value of 0 never moves.
             Under LeaveMode::contest the moves come at the change points of 'CL-010-45' instead,
             but not while that value is 0.
             The move is the Tx offset choice's (CL-039-09).
             After the QSO's first progress no move of the PSK case is made, in every LeaveMode.
             The count goes back to 0 at progress and when a move of the PSK case changes the Tx
             offset; one that leaves the Tx offset where it is keeps the count, so the next
             unanswered call moves again. No other move touches the count: not the clearance move
             below, not a move of CL-097-13.
             At each list of the other station's parity that brings no progress Auto moves the Tx
             offset by the Tx offset choice when a signal of his (CL-039-09) is within the clearance
             of the Tx offset ('CL-010-47'), before the next transmission, in every LeaveMode, also
             in a QSO that has had progress and while he is busy. A list with progress moves
             nothing. That he is busy moves nothing by itself. */
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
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
             this QSO (startPort.qsoExchangeRcvd, in whole dB) is above
             moveOffLimits::clearlyHeardDb; without one it is not. Its last message was
             answered when the last list of the other station's parity brought progress (qsoCounts,
             'CL-010-44'). A CQ has neither.
             The move is the Tx offset choice's (CL-039-09), which leaves out the candidates whose
             signal overlaps that of the current Tx offset; Auto asks for it before the next
             transmission, and it never changes a transmission on the air. At a list at which
             CL-097-05 moves the Tx offset, at which the other station is given up ('CL-010-45') or
             at which Auto calls a station (CL-097-08, CL-039-36) this rule makes no move. */
        require 'CL-097-05' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }
}
