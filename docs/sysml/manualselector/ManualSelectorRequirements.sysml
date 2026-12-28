package WsjtRustManualSelectorRequirements {
    doc /* The rules of the manual selector and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-29'> 'The manual selector starts what the operator chooses' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* The manual selector MUST give the QSO at once each start the operator chooses,
             whatever the QSO does, a CallStation, while receive is ready, for the RankedMessage
             he double-clicks in Band Activity or in Rx Frequency (StationChosen via
             manualChoicePort or rxFrequencyChoicePort) and a StartCQ for the CQ of the controls
             (manualCQPort), give no start of its own, and give the reason of a choice that
             begins nothing.
             It gives its starts over startPort. The CallStation carries the RankedMessage's
             decodedMessage as its receivedMessage.
             It holds no start and asks nothing back: it gives on also a StationChosen whose
             RankedMessage has no rank or is grey. What a start does at the QSO, and to a QSO or
             a CQ in progress, is the QSO's ('CL-010-01', 'CL-111-02').
             While takesChoices is false a StationChosen and the StartCQ of the controls begin
             nothing, end nothing and get no StartRefused.
             While receive is not ready (receiveReady false) it gives on no StationChosen: that
             one begins nothing and ends nothing. A StartCQ it gives on whatever receiveReady is.
             Any other StationChosen or StartCQ that begins nothing is answered at once with one
             StartRefused over the port it came by: with receiveNotReady for a StationChosen it
             does not give on, else with the reason of the StartRefused the QSO gives for the
             start ('CL-111-02'). No StartRefused comes at a choice that begins a QSO, a CQ or an
             answer to a repeat after a logged QSO ('CL-010-42'), or at a StartCQ that comes while
             the QSO calls CQ. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-010-43'> 'The standard operation given to a part that works by it' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* The manual selector MUST give the QSO at once each CallStation, StartCQ and HaltQSO
             that comes over operationPort, and give back there how the QSO stands: the refusal of
             that start, its end and the values of operationPort.
             A StartRefused goes to the port over which its start came; each QSOEnded goes on over
             operationPort, whoever gave the start and whatever ended the QSO. qsoActive,
             otherCallsign, messageToSend and qsoExchangeRcvd are those of startPort.
             A QSO with a station is worked by the same rules whoever gave its start; who ends a CQ
             after its number of CQs, takesChoices decides, and not who gave the StartCQ
             (CL-010-41). A HaltQSO that comes over operationPort is no giving up: left stays as it
             is. */
        require 'CL-010-41' { in :>> manualSelector = manualSelector; }
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-010-41'> 'A station given up and a CQ ended' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* The manual selector MUST give HaltQSO for a QSO with a station that makes no progress
             by the LeaveMode of the selection and, while takesChoices is true, for the CQ after
             cqCalls CQs, and let nothing start after it but by a start given to it.
             The selection is the contest selected for the shack (settingsPort.selectedContest)
             while there is one, else the station's operating strategy (selectedStrategy), as the
             settings hold them (settingsPort.operatingStrategies, settingsPort.contests); its
             autoKeys count. A changed key counts from the next list taken, and a change of the
             selection ends nothing. Default is an operating strategy like every other, with its
             own LeaveMode.
             A QSO with a station is in progress while startPort.qsoActive is true with an
             otherCallsign, the CQ while it is true without one.
             A station is given up when CL-010-45 says so, at once at that list, by HaltQSO
             (startPort), which ends the QSO as 'CL-011-04' says.
             The manual selector gives HaltQSO for the QSO with a station also, at once, when
             receive turns not ready (receiveReady); and, only while activityInForce is not hound,
             at a list it takes while the QSO's messageToSend (startPort) is absent, whose sending a
             Hound's limit has halted ('CL-111-10'). That is no giving up, and left stays as it is;
             the QSO is kept, and a later start on a message of its station lets it go on
             ('CL-010-34').
             The order at a list it takes during a QSO with a station: where the HaltQSO for an
             absent messageToSend is due, it comes first, and nothing else of that list is judged.
             Otherwise:
             step 1: the progress and whether he has answered are taken with that list (CL-010-44),
             and qsoCounts shows them;
             step 2: a HaltQSO that comes over operationPort at that list ends the QSO, and he is
             not given up;
             step 3: without one CL-010-45 is judged; when he is given up, the QSO ends and
             qsoCounts is absent;
             step 4: when he stays, qsoCounts shows the counts as they stand after that list, with
             its unanswered call and its change point.
             The CQ: while takesChoices is true the manual selector ends it by its own count. Each
             transmission that starts (lastTransmissionStartMs) while the QSO calls CQ counts one,
             from 0 at the StartCQ that began it. At the start of the transmission at which the
             count reaches or passes AutoKeys::cqCalls the manual selector gives HaltQSO; that
             transmission runs to its end ('CL-011-04'), and no further one follows, so also where
             no RankedList comes. Stations that answer change nothing in the count, and neither
             does a change of the selection. While takesChoices is false the manual selector ends no
             CQ by its count: the part at operationPort ends the CQ at its number of CQs, by a
             HaltQSO over operationPort, whoever gave the StartCQ.
             It gives HaltQSO of itself for nothing else: not while the station's band is unknown,
             and not for another station, whatever its worth. After an end, whoever made it,
             nothing starts, whatever is received, until a start is given (CL-010-29,
             CL-010-43). */
        require 'CL-010-29' { in :>> manualSelector = manualSelector; }
        require 'CL-010-45' { in :>> manualSelector = manualSelector; }
        require 'CL-010-46' { in :>> manualSelector = manualSelector; }
        @ImplementedIn { module = "crates/manualselector/src/part.rs"; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-010-44'> 'The unanswered calls of a QSO counted' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* The manual selector MUST count, for the QSO with a station in progress, each call
             that goes unanswered while the other station is in no other QSO, and begin the count
             anew at each progress of the QSO (qsoCounts).
             The other station is the QSO's otherCallsign. The manual selector takes the RankedList
             ranking gives for each PeriodDecoded (rankedListPort, 'CL-039-02') once, when its
             PeriodDecoded has complete true; at one with complete false, and at one given again for
             a period whose list it has had, it counts and decides nothing.
             Progress is a change of the station's own message: at a list taken, the QSO's message
             to send (startPort.messageToSend) has another text than at the last list taken before,
             or at the first list than at the CallStation. A decoded message of his that leaves
             that message as it is, as a repeat does, is no progress. Progress puts every count of
             the QSO back to 0.
             He has answered once the QSO has had progress, when he was called on a message to the
             shack's callsign (settingsPort.callsign), or once takesChoices has changed during the
             QSO.
             The calls of the QSO go unanswered at each list taken of the other station's parity
             (the opposite of ownParity), whose period follows one in which a transmission of the
             station started (lastTransmissionStartMs), and that brings no progress: each such list
             counts one unanswered call. A transmission that started before the CallStation makes
             no unanswered call of the QSO it began.
             An unanswered call while the other station is busy is a paused call and counts for
             nothing: he is busy while startPort.busyWith is present, as the QSO keeps it
             ('CL-010-28'). The count stands meanwhile and goes on from there once he is not busy.
             The counts begin at 0, and with them the two times of LeaveMode::untilLogged
             (CL-010-45) anew, at each CallStation that begins, also one for the station of the QSO
             in progress and one at which an earlier QSO with him goes on ('CL-010-34'), at a change
             of the selection (CL-010-41), when the Hound ends and at a change of takesChoices. At a
             CallStation and at a change of takesChoices the QSO has no progress; a change of the
             selection and the Hound's end leave whether he has answered as it was. The first list
             taken after a change of takesChoices gives the text the next one is compared with, and
             brings no progress.
             While activityInForce is hound nothing is counted, since only the Hound's limits hold
             then ('CL-111-10'). */
        @CoderChoice { what = "a transmission from before the CallStation counts as no call"; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-010-45'> 'When a station is given up' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* At each list it takes, the manual selector MUST judge by the LeaveMode of the
             selection whether the other station of the QSO in progress is given up: after a number
             of unanswered calls, when he is gone, or after a number of Tx offset changes.
             The selection is that of CL-010-41, the list taken, the unanswered call, the progress
             and whether he has answered those of CL-010-44.
             He hears the station while pskSpotsInUse is true and heardBy holds his callsign
             ('CL-039-20').
             With LeaveMode::calls he is given up at the first unanswered call at which the count
             reaches or passes AutoKeys::leaveCalls, or AutoKeys::leaveCallsHeard while he hears
             the station.
             With untilLogged he is given up at the first list of his parity whose period starts
             AutoKeys::goneMinutes or more after the period of his newest decoded message and in
             which he is not decoded. Once he has answered he is given up also, though he is decoded
             or busy, at the first list of his parity whose period starts goneMinutes or more after
             the period of the last list that brought progress. Both times count at a CallStation
             from the period of the decoded message he was called on, and where the counts begin
             anew without one from that of the first list taken after it. Until he has answered, a
             station that calls CQ is called as long as it is decoded.
             With contest, until he has answered, while he is decoded in the list, hears the
             station and no RankedMessage with a rank of another station stands before his own in
             the list, he stays and no unanswered call counts; under a selected contest, when his
             RankedMessage there has no rank, the RankedMessage he was called on stands in its
             place, by the order of 'CL-063-04'. Otherwise, with contest, an unanswered call at
             which the count since the call or the last change point reaches or passes the moveEvery
             value of his PSK case, or every unanswered call while that value is 0, is a change
             point, at which the count goes back to 0: with AutoKeys::txChanges change points made
             he is given up, else one more is made. A change point counts whether or not the Tx
             offset moves.
             The PSK case of the other station: noPSKSpots while pskSpotsInUse is false; otherwise
             heard while heardBy holds his callsign; notHeard while sendingPSKSpots holds his
             callsign and heardBy does not; noPSKSpots otherwise, also while it is unknown
             ('CL-039-20'). The order counts, and the first that applies decides. Their moveEvery
             values are AutoKeys::moveEveryHeard, AutoKeys::moveEveryNotHeard and
             AutoKeys::moveEveryNoReports. */
        require 'CL-010-44' { in :>> manualSelector = manualSelector; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-010-46'> 'How far a station is from being given up, and who was' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* The manual selector MUST give how far the QSO with a station in progress is from
             being given up (leaveCount), and whom it gave up last and why (left).
             leaveCount is present while that QSO is in progress and activityInForce is not hound,
             but not from a change of takesChoices during that QSO to the first list taken after it.
             Its remaining is, by the LeaveMode (CL-010-45): the count at which he is given up less
             the count, at least 1; the minutes left, rounded up so that a begun minute counts as
             one, once he has answered the fewer of the two times of untilLogged; or the Tx offset
             changes left. staying is true while he stays under LeaveMode::contest.
             At a giving up left names the station and the LeaveReason: repetitions with calls, gone
             with untilLogged, txChangesUsed with contest. It stays until the next start that
             begins or the next change of takesChoices, and is absent from then until the next
             giving up, and before the first. */
        @CoderChoice { what = "the minutes left rounded up"; }
        @CoderChoice { what = "leaveCount from a change of takesChoices to the first list"; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-010-030'>
    'After an end only the operator\'s double-click starts, and with Auto on a repeat is answered'
    {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def Course {
            doc /* What the periods and the operator bring, and what the station does. Auto is off
                   and the OperatingMode is FT4 where nothing else is said. Where nothing is sent,
                   messageToSend is absent. */
            enum doubleClickDuringQSO {
                doc /* It ends the QSO, and the other station is called at once. A later
                       double-click on a message of the first to the shack's callsign goes on with
                       his QSO, which ends with the shack's 73 and gives one CompletedQSO with the
                       start and the signal reports of the earlier QSO. Then he repeats his RR73: at
                       the double-click 73 goes to him once more, and the shack log makes no second
                       record ('CL-010-42'). */
            }
            enum noAnswer {
                doc /* He is given up after leaveCalls calls; then nothing is sent, also when he
                       calls the shack in several periods, until the double-click on his message.
                       */
            }
            enum repeatsAfterLogged {
                doc /* The shack's RR73 has logged the QSO. Then he sends his R and signal report
                       again: while Auto is off RR73 goes to him once at the double-click, and
                       nothing before it; while Auto is on RR73 goes to him without one, once for
                       each repeat, leaveCalls times in all, the one at the double-click counted.
                       One of these repeats is not decoded: nothing is sent for it, and it does not
                       set the number of answers back. Then nothing more is sent to him though he
                       goes on. At the end Auto is off again, he sends 73, and the operator
                       double-clicks it: nothing begins or is sent, and the page shows the refusal
                       alreadyLogged ('CL-010-42'). The shack log keeps one record of his QSO. */
            }
        }
        in course : Course default Course::noAnswer {
            ref :> station.receive.decodingPort.decodedMessage;
            ref :> station.receive.decodingPort.periodDecoded;
            ref :> station.settingsPort.operatingStrategies;
            ref :> station.ui.bandActivity.manualChoicePort.stationChosen;
            ref :> station.ui.bandActivity.manualChoicePort.startRefused;
            ref :> station.autoPort.setAuto; ref :> station.qso.messageToSend;
            ref :> station.qso.dialogue; ref :> station.qso.completedQSOPort.completedQSO; }
        objective {
            verify 'CL-010-29' { subject :>> manualSelector = station.manualSelector; }
            verify 'CL-010-41' { subject :>> manualSelector = station.manualSelector; }
            verify 'CL-010-44' { subject :>> manualSelector = station.manualSelector; }
            verify 'CL-010-45' { subject :>> manualSelector = station.manualSelector; }
            verify WsjtRustQSORequirements::'CL-010-01' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-03' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-34' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-42' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-011-04' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-111-02' { subject :>> qso = station.qso; }
            verify WsjtRustRankingRequirements::'CL-097-02' {
                subject :>> ranking = station.ranking; }
        }
    }

    verification <'TC-010-031'> 'A QSO or a CQ ended, and nothing sent after it' {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 3; }
        enum def Ending {
            doc /* What ends the QSO or the CQ, and what follows. At each ending a transmission on
                   the air runs to its end, and none follows. Where nothing is sent, messageToSend
                   is absent. */
            enum cqWithoutAnswerAutoOff {
                doc /* The CQ ends after cqCalls CQs; then nothing is sent until the operator's next
                       start. */
            }
            enum cqWithoutAnswerAutoOn {
                doc /* cqWhenIdle on: the CQ ends after cqCalls CQs, none is sent for
                       cqQuietPeriods lists, and then Auto calls CQ again. */
            }
            enum repeatsWithoutEndCalls {
                doc /* Auto is on. He answers and then sends the same message in every period: he is
                       left by LeaveMode::calls, with the LeaveReason repetitions, and nothing is
                       sent to him in his retry pause though he goes on. */
            }
            enum repeatsWithoutEndUntilLogged {
                doc /* As repeatsWithoutEndCalls, by LeaveMode::untilLogged: he is left with gone
                       though he is decoded. */
            }
            enum repeatsWithoutEndContest {
                doc /* As repeatsWithoutEndCalls, by LeaveMode::contest: he is left with
                       txChangesUsed. */
            }
            enum receiveTurnsNotReadyAutoOff {
                doc /* Receive turns not ready during the QSO: HaltQSO at once, and nothing is sent.
                       */
            }
            enum receiveTurnsNotReadyAutoOn {
                doc /* Auto is on. Receive turns not ready during the QSO: HaltQSO at once, and
                       nothing is sent while receive is not ready. */
            }
            enum doubleClickThenHaltQSO {
                doc /* Auto is off. A double-click begins a QSO with another station in place of
                       his, and the operator's Halt QSO ends that one: nothing is sent, whichever of
                       the two calls, until the next double-click, and no QSO is logged. */
            }
            enum autoSwitchedOffNotHeardAgain {
                doc /* Auto is switched off during a QSO in which he has answered, and he is not
                       heard again. The QSO runs on, he is given up after leaveCalls calls
                       ('CL-010-41'), nothing is sent after it, and no QSO is logged. */
            }
        }
        in ending : Ending default Ending::cqWithoutAnswerAutoOff {
            ref :> station.receive.decodingPort.decodedMessage;
            ref :> station.receive.decodingPort.periodDecoded; ref :> station.receive.receiveReady;
            ref :> station.settingsPort.operatingStrategies;
            ref :> station.ui.controls.manualCQPort.startCQ;
            ref :> station.ui.bandActivity.manualChoicePort.stationChosen;
            ref :> station.ui.controls.haltQSOPort.haltQSO; ref :> station.autoPort.setAuto;
            ref :> station.ui.controls.autoStatusPort.left; ref :> station.qso.messageToSend;
            ref :> station.qso.completedQSOPort.completedQSO; }
        objective {
            verify 'CL-010-41' { subject :>> manualSelector = station.manualSelector; }
            verify 'CL-010-44' { subject :>> manualSelector = station.manualSelector; }
            verify 'CL-010-45' { subject :>> manualSelector = station.manualSelector; }
            verify 'CL-010-46' { subject :>> manualSelector = station.manualSelector; }
            verify WsjtRustAutoRequirements::'CL-039-34' { subject :>> auto = station.auto; }
            verify WsjtRustAutoRequirements::'CL-097-08' { subject :>> auto = station.auto; }
            verify WsjtRustAutoRequirements::'CL-097-11' { subject :>> auto = station.auto; }
            verify WsjtRustStationRequirements::'CL-081-01';
            verify WsjtRustQSORequirements::'CL-010-03' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-011-04' { subject :>> qso = station.qso; }
            verify WsjtRustRankingRequirements::'CL-097-15' {
                subject :>> ranking = station.ranking; }
        }
    }
}
