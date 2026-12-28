package WsjtRustManualSelectorRequirements {
    doc /* The rules of the manual selector and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-29'> 'The manual selector starts what the operator chooses' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* While Auto is off, the manual selector MUST give the QSO at once each start the
             operator chooses, whatever the QSO does, a CallStation, while receive is ready, for
             the RankedMessage he double-clicks in Band Activity or in Rx Frequency
             (StationChosen via manualChoicePort or rxFrequencyChoicePort) and a StartCQ for the
             CQ of the controls (manualCQPort), give no other start, and give the reason of a
             choice that begins nothing.
             The manual selector exists while autoOn is false ('CL-081-01'); it gives its starts
             over startPort. The CallStation carries the RankedMessage's decodedMessage as its
             receivedMessage.
             It holds no start and asks nothing back: it gives on also a StationChosen whose
             RankedMessage has no rank or is grey. What a start does at the QSO, and to a QSO or
             a CQ in progress, is the QSO's ('CL-010-01', 'CL-111-02').
             While receive is not ready (receiveReady false) it gives on no StationChosen: that
             one begins nothing and ends nothing. A StartCQ it gives on whatever receiveReady is.
             A StationChosen or a StartCQ that begins nothing is answered at once with one
             StartRefused over the port it came by: with receiveNotReady for a StationChosen it
             does not give on, else with the reason of the StartRefused the QSO gives for the
             start ('CL-111-02'). No StartRefused comes at a choice that begins a QSO, a CQ or an
             answer to a repeat after a logged QSO ('CL-010-42'), or at a StartCQ that comes while
             the QSO calls CQ. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-41'> 'A station given up and a CQ ended while Auto is off' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* While Auto is off, the manual selector MUST give HaltQSO for a QSO with a station
             that makes no progress by the LeaveMode of the selection and for the CQ after cqCalls
             CQs, show how far the QSO is from that (leaveCount) and whom it gave up last (left),
             and let nothing start after it but by the operator.
             The selection, its autoKeys and the lists taken are those of Auto ('CL-039-22',
             'CL-039-05'), here by the settings, the strategy and the RankedLists the manual
             selector reads. A QSO with a station is in progress while startPort.qsoActive is
             true with an otherCallsign, the CQ while it is true without one.
             The rules of 'CL-097-04' for the unanswered call, the progress, whether he has
             answered, each LeaveMode, the staying, the change points and leaveCount, and those of
             'CL-097-06' for a busy station, hold for the QSO with a station as for Auto's, with
             the manual selector in Auto's place and the PSK cases and moveEvery values of
             'CL-097-05'. A QSO in progress when Auto goes off is worked as Auto works one in
             progress at its start. The counts start at 0 there, at each CallStation that begins,
             also one for the station of the QSO in progress, at a change of the selection and when
             the Hound ends, and with them the two times of untilLogged start anew: at a
             CallStation from the decoded message he was called on, else from the first list taken
             after it, as for a QSO in progress when Auto starts. A change of the selection and the
             Hound's end leave whether he has answered as it was.
             What differs: no Tx offset is moved, and a change point counts all the same; a
             transmission that started before the CallStation makes no unanswered call of the QSO
             it began; no station is left for one that calls the station, whatever
             leaveForCallingStations is; a change of the selection ends nothing; while
             activityInForce is hound nothing is counted, nobody is given up and leaveCount is
             absent, since only the Hound's limits hold then ('CL-111-10').
             At a giving up the manual selector gives HaltQSO (startPort), and left names the
             station and the LeaveReason. left stays until the next start that begins, and is
             absent at a new manual selector.
             It gives HaltQSO for the QSO with a station also, at once, when receive turns not
             ready (receiveReady) and at the manual selector's start while it is not ready; and,
             only while activityInForce is not hound, at a list it takes while the QSO's
             messageToSend (startPort) is absent, whose sending a Hound's limit has halted
             ('CL-111-10'). That is no giving up, and left stays as it is; the QSO is kept, and a
             later choice of a message of its station lets it go on ('CL-010-34').
             The CQ: each transmission that starts (lastTransmissionStartMs) while the QSO calls
             CQ counts one, from 0 at the StartCQ that began it. At the start of the transmission
             at which the count reaches or passes AutoKeys::cqCalls the manual selector gives
             HaltQSO; that transmission runs to its end ('CL-011-04'), and no further one follows,
             so also where no RankedList comes. Stations that answer change nothing in the count,
             and neither does a change of the selection. cqWhenIdle, cqWaitPeriods and
             cqQuietPeriods play no part.
             It gives HaltQSO for nothing else. After an end, whoever made it, nothing starts,
             whatever is received, until the operator chooses a start (CL-010-29). */
        require 'CL-010-29' { in :>> manualSelector = manualSelector; }
        @CoderChoice { what = "a transmission from before the CallStation counts as no call"; }
        @ImplementedIn { module = "crates/manualselector/src/part.rs"; }
        @BuildStatus { build = BuildProgress::built; }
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
            verify WsjtRustAutoRequirements::'CL-097-04' { subject :>> auto = station.auto; }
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
