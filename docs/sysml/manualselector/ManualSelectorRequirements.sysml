package WsjtRustManualSelectorRequirements {
    doc /* The rules of the manual selector and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-29'> 'The manual selector starts what the operator chooses' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* The manual selector MUST give the QSO at once each start the operator chooses while
             Auto is off, and give him back the reason of one that begins nothing. While Auto is on
             no start reaches it ('CL-039-35', 'CL-039-37').
             It gives its starts over startPort: a CallStation for the RankedMessage he
             double-clicks in Band Activity or in Rx Frequency (StationChosen via manualChoicePort
             or rxFrequencyChoicePort), with the RankedMessage's decodedMessage as its
             receivedMessage, and a StartCQ for the CQ of the controls (manualCQPort).
             It holds no start, judges none and asks nothing back: it gives on also a StationChosen
             whose RankedMessage has no rank or is grey. What a start does, and which begins
             nothing, is the QSO's ('CL-111-02').
             The StartRefused with which the QSO answers a start goes at once over the port the
             choice came by. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-030'>
    'After an end only the operator\'s double-click starts, with Auto on a repeat is answered, and a 73 in free text completes a QSO'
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
            enum freeText73 {
                doc /* In FT8. He answers, and the operator double-clicks his message. While the
                       shack sends its signal report, a free text with 73 on the Rx offset changes
                       nothing. After his R and signal report the shack sends RRR; a free text with
                       73 far from both offsets, and one without the word 73 on the Rx offset,
                       change nothing, and RRR goes on. Then a free text with 73 comes on the Rx
                       offset: the QSO is logged once, and nothing more is sent ('CL-010-02'). */
            }
        }
        in course : Course default Course::noAnswer {
            ref :> station.receive.decodingPort.decodedMessage;
            ref :> station.receive.decodingPort.periodDecoded;
            ref :> station.settingsPort.operatingStrategies;
            ref :> station.ui.bandActivity.manualChoicePort.stationChosen;
            ref :> station.ui.bandActivity.manualChoicePort.startRefused;
            ref :> station.autoPort.setAuto; ref :> station.qso.messageToSend;
            ref :> station.receive.rxOffset; ref :> station.transmit.txOffset;
            ref :> station.qso.dialogue; ref :> station.qso.completedQSOPort.completedQSO; }
        objective {
            verify 'CL-010-29' { subject :>> manualSelector = station.manualSelector; }
            verify WsjtRustQSORequirements::'CL-010-02' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-41' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-45' { subject :>> qso = station.qso; }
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
                   is absent. The OperatingMode is FT4. */
            enum cqWithoutAnswerAutoOff {
                doc /* The CQ ends after cqCalls CQs; then nothing is sent until the operator's next
                       start. */
            }
            enum cqWithoutAnswerAutoOn {
                doc /* cqWhenIdle on: the CQ ends after cqCalls CQs, none is sent for
                       cqQuietPeriods lists, and then Auto calls CQ again. A station answers the
                       last CQ of this next run, after the CQ has ended: Auto calls him. */
            }
            enum repeatsWithoutEndCalls {
                doc /* Auto is on. He answers and then sends the same message in every period: he is
                       given up by LeaveMode::calls, with the LeaveReason repetitions, and nothing
                       is sent to him in his retry pause though he goes on. */
            }
            enum repeatsWithoutEndUntilLogged {
                doc /* As repeatsWithoutEndCalls, by LeaveMode::untilLogged: he is given up with
                       gone though he is decoded. */
            }
            enum repeatsWithoutEndContest {
                doc /* As repeatsWithoutEndCalls, by LeaveMode::contest: he is given up with
                       txChangesUsed. */
            }
            enum receiveTurnsNotReadyAutoOff {
                doc /* Receive turns not ready during the QSO: it ends at once, and nothing is sent.
                       */
            }
            enum receiveTurnsNotReadyAutoOn {
                doc /* Auto is on. Receive turns not ready during the QSO: it ends at once, and
                       nothing is sent while receive is not ready. */
            }
            enum doubleClickThenHaltQSO {
                doc /* Auto is off. A double-click begins a QSO with another station in place of
                       his, and the operator's Halt QSO ends that one: nothing is sent, whichever of
                       the two calls, until the next double-click, and no QSO is logged. */
            }
            enum autoSwitchedOffNotHeardAgain {
                doc /* Auto is switched off during a QSO in which he has answered, after one
                       unanswered call, and he is not heard again. The QSO runs on, he is given up
                       after leaveCalls calls in all, the one before the switch counted, nothing is
                       sent after it, and no QSO is logged. */
            }
        }
        in ending : Ending default Ending::cqWithoutAnswerAutoOff {
            ref :> station.receive.decodingPort.decodedMessage;
            ref :> station.receive.decodingPort.periodDecoded; ref :> station.receive.receiveReady;
            ref :> station.settingsPort.operatingStrategies;
            ref :> station.ui.controls.manualCQPort.startCQ;
            ref :> station.ui.bandActivity.manualChoicePort.stationChosen;
            ref :> station.ui.controls.haltQSOPort.haltQSO; ref :> station.autoPort.setAuto;
            ref :> station.ui.controls.haltQSOPort.left; ref :> station.qso.messageToSend;
            ref :> station.qso.completedQSOPort.completedQSO; }
        objective {
            verify WsjtRustQSORequirements::'CL-010-41' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-45' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-46' { subject :>> qso = station.qso; }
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
