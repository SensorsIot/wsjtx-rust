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
        @BuildStatus { build = BuildProgress::partlyBuilt; }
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
        @ImplementedIn {
            module = "crates/manualselector/src/part.rs; crates/auto/src/qso_work.rs";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-010-030'>
    'In manual only the operator\'s double-click starts, and nothing is sent after an end'
    {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 2; }
        @ForRegressionTests;
        enum def Course {
            doc /* What the periods and the operator bring while Auto is off, in autoSwitchedOff
                   also what came before, and what the station does. Where nothing is sent,
                   messageToSend is absent. */
            enum cqAnswered {
                doc /* A station answers the operator's CQ in several periods: the CQ goes on, and
                       nothing is sent to him. At the double-click the QSO with him starts, runs and
                       gives one CompletedQSO. */
            }
            enum doubleClickDuringQSO {
                doc /* It ends the QSO, and the other station is called at once. A later
                       double-click on a message of the first to the shack's callsign goes on with
                       his QSO, which then completes and gives one CompletedQSO with the start and
                       the signal reports of the earlier QSO. */
            }
            enum noAnswer {
                doc /* He is given up after leaveCalls calls; then nothing is sent, also when he
                       calls the shack in several periods, until the double-click on his message.
                       */
            }
            enum cqWithoutAnswer {
                doc /* The CQ ends after cqCalls CQs; then nothing is sent until the operator's next
                       start. */
            }
            enum repeatsWithoutEnd {
                doc /* He answers and then sends the same message in every period: he is given up by
                       the LeaveMode, and nothing is sent after it. */
            }
            enum repeatsAfterLogged {
                doc /* In FT8: the shack's 73 has logged the QSO, and the operator has called CQ
                       since. He sends RRR again: nothing is sent to him until the double-click;
                       then 73, once. At his next RRR nothing is sent until the next double-click;
                       then 73 once more. A double-click on his 73 begins nothing. His QSO has given
                       one CompletedQSO, with both signal reports. */
            }
            enum haltQSO {
                doc /* The operator's Halt QSO: nothing is sent after it, also when he calls, until
                       the next double-click. */
            }
            enum emergencyHalt { doc /* As haltQSO, by an emergency halt. */ }
            enum doubleClickThenHaltQSO {
                doc /* A double-click begins a QSO with another station in place of his, and Halt
                       QSO ends that one: then as haltQSO, whichever of the two calls. */
            }
            enum receiveTurnsNotReady {
                doc /* Receive turns not ready during the QSO: HaltQSO at once, then as haltQSO. */
            }
            enum autoSwitchedOff {
                doc /* Auto called a station that has answered once, and is switched off during that
                       QSO; he is not heard again. The QSO runs on, he is given up after leaveCalls
                       calls, and nothing is sent after it. */
            }
        }
        enum def LeaveModeOfCourse {
            enum calls { doc /* The LeaveReason is repetitions. */ }
            enum untilLogged {
                doc /* He is given up with gone though he is decoded; its run: course
                       repeatsWithoutEnd. */
            }
            enum contest {
                doc /* He is given up with txChangesUsed; its run: course repeatsWithoutEnd. */
            }
        }
        in course : Course default Course::cqAnswered {
            ref :> station.receive.decodingPort.decodedMessage;
            ref :> station.receive.decodingPort.periodDecoded;
            ref :> station.receive.receiveReady; ref :> station.operatingMode;
            ref :> station.settingsPort.operatingStrategies;
            ref :> station.ui.controls.manualCQPort.startCQ;
            ref :> station.ui.bandActivity.manualChoicePort.stationChosen;
            ref :> station.ui.controls.haltQSOPort.haltQSO;
            ref :> station.emergencyHaltPort.haltGiven; ref :> station.autoPort.setAuto;
            ref :> station.qso.messageToSend; ref :> station.qso.dialogue;
            ref :> station.ui.bandActivity.rankingPort.rankedList;
            ref :> station.qso.completedQSOPort.completedQSO; }
        in leaveMode : LeaveModeOfCourse default LeaveModeOfCourse::calls {
            ref :> station.settingsPort.operatingStrategies;
            ref :> station.ui.controls.manualCQPort.left; ref :> station.qso.messageToSend; }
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
            verify WsjtRustStationRequirements::'CL-081-01';
        }
    }
}
