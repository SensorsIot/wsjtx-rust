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
             start ('CL-111-02'). No StartRefused answers a choice that begins a QSO or a CQ, or a
             StartCQ that comes while the QSO calls CQ. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-010-020'> 'The operator\'s start given on at once' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        @CaseLevel { level = 1; }
        enum def OperatorChoice { enum doubleClick; enum doubleClickRxFrequency; enum cqButton; }
        enum def QSOAtChoice {
            doc /* At each value the start is given on at once, and nothing more at the QSO's end.
                   */
            enum notActive;
            enum callingCQ {
                doc /* Its runs: operatorChoice doubleClick, and operatorChoice
                       doubleClickRxFrequency, and operatorChoice cqButton. */
            }
            enum withStation {
                doc /* Its runs: operatorChoice doubleClick, and operatorChoice
                       doubleClickRxFrequency, and operatorChoice cqButton. */
            }
        }
        enum def ChosenMessage {
            enum ranked;
            enum greyCQ { doc /* Given on as any other, with no question back. */ }
            enum withoutRank;
        }
        enum def ChoiceOutcome {
            enum begun { doc /* No StartRefused is given. */ }
            enum refused {
                doc /* The QSO refuses the start: one StartRefused with its reason answers the
                       choice over the port it came by; its runs: operatorChoice doubleClick, and
                       operatorChoice doubleClickRxFrequency, and operatorChoice cqButton. */
            }
            enum receiveNotReady {
                doc /* Receive is not ready: no CallStation, and one StartRefused with
                       receiveNotReady over the port the StationChosen came by; the StartCQ is
                       given on, with no StartRefused. Its runs: operatorChoice doubleClick, and
                       operatorChoice doubleClickRxFrequency, and operatorChoice cqButton. */
            }
        }
        in operatorChoice : OperatorChoice default OperatorChoice::doubleClick {
            ref :> manualSelector.manualChoicePort.stationChosen;
            ref :> manualSelector.rxFrequencyChoicePort.stationChosen;
            ref :> manualSelector.manualCQPort.startCQ; }
        in qsoAtChoice : QSOAtChoice default QSOAtChoice::notActive {
            ref :> manualSelector.startPort.qsoActive;
            ref :> manualSelector.startPort.otherCallsign;
            ref :> manualSelector.startPort.callStation; ref :> manualSelector.startPort.startCQ;
            ref :> manualSelector.startPort.qsoEnded; }
        in chosenMessage : ChosenMessage default ChosenMessage::ranked {
            ref :> manualSelector.manualChoicePort.stationChosen; }
        in outcome : ChoiceOutcome default ChoiceOutcome::begun {
            ref :> manualSelector.receiveReady;
            ref :> manualSelector.startPort.startRefused;
            ref :> manualSelector.manualChoicePort.startRefused;
            ref :> manualSelector.rxFrequencyChoicePort.startRefused;
            ref :> manualSelector.manualCQPort.startRefused; }
        objective { verify 'CL-010-29'; }
    }

    requirement <'CL-010-41'> 'A station given up and a CQ ended while Auto is off' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* While Auto is off, the manual selector MUST give HaltQSO for the QSO with a station
             that does not answer by the LeaveMode of the selection and for the CQ after cqCalls
             CQs, show how far the QSO is from that (leaveCount) and whom it gave up last (left),
             and let nothing start after it but by the operator.
             The selection, its autoKeys and the lists taken are those of Auto ('CL-039-22',
             'CL-039-05'), here by the settings, the strategy and the RankedLists the manual
             selector reads. A QSO with a station is in progress while startPort.qsoActive is
             true with an otherCallsign, the CQ while it is true without one.
             The rules of 'CL-097-04' for the unanswered call, the progress, each LeaveMode, the
             staying, the change points and leaveCount, and those of 'CL-097-06' for a busy
             station, hold for the QSO with a station as for Auto's, with the manual selector in
             Auto's place and the PSK cases and moveEvery values of 'CL-097-05'. A QSO in progress
             when Auto goes off is worked as Auto works one in progress at its start. The counts
             start at 0 there, at each CallStation that begins, also one for the station of the
             QSO in progress, and at a change of the selection.
             What differs: no Tx offset is moved, and a change point counts all the same; no
             station is left for one that calls the station, whatever leaveForCallingStations is;
             a change of the selection ends nothing; while activityInForce is hound nothing is
             counted, nobody is given up and leaveCount is absent, since only the Hound's limits
             hold then ('CL-111-10'), and when the Hound ends the counts start at 0.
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
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-010-029'> 'A station given up and a CQ ended by the selection\'s keys' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        @CaseLevel { level = 1; }
        enum def GiveUpBy {
            doc /* The LeaveMode and what decides under it: HaltQSO at the last list, not before,
                   left with the reason, and no start after it. */
            enum calls { doc /* The reason is repetitions. */ }
            enum callsHeard { doc /* He hears the station: leaveCallsHeard counts. */ }
            enum untilLogged { doc /* The reason is gone. */ }
            enum contest {
                doc /* Each change point counts, and the Tx offset is asked of nobody; the reason is
                       txChangesUsed. */
            }
            enum contestStaying {
                doc /* He is decoded, hears the station and no ranked RankedMessage of another
                       stands before his own: no HaltQSO, and leaveCount is staying. */
            }
            enum receiveTurnsNotReady { doc /* HaltQSO at once, and left stays absent. */ }
            enum receiveNotReadyAtStart {
                doc /* As receiveTurnsNotReady, at the manual selector's start with a QSO in
                       progress while receive is not ready; its run: workedFrom autoSwitchedOff. */
            }
            enum houndLimitHalted {
                doc /* A Hound's limit has halted the sending: no HaltQSO at a list while hound is
                       in force, HaltQSO at the first list after it, and left stays absent. */
            }
        }
        enum def Meanwhile {
            enum noAnswer;
            enum answerCame { doc /* The count goes back to 0. */ }
            enum heIsBusy { doc /* The count stands. */ }
            enum anotherCalls {
                doc /* Another station calls the station, leaveForCallingStations true: the QSO goes
                       on to the end the LeaveMode gives it. */
            }
            enum selectionChanged {
                doc /* Another strategy is selected: no HaltQSO, and the count starts at 0 by its
                       keys. */
            }
            enum underHound { doc /* No HaltQSO, and leaveCount is absent. */ }
        }
        enum def WorkedFrom {
            enum callStation;
            enum autoSwitchedOff {
                doc /* A started QSO is in progress at the manual selector's start: the count starts
                       at 0. */
            }
            enum calledAgain {
                doc /* A CallStation for the station of the QSO in progress begins when one call is
                       left: the count starts at 0. */
            }
        }
        enum def OperatorsCQ {
            enum noCQ;
            enum cqCallsReached {
                doc /* HaltQSO at the start of the transmission with the number cqCalls, not
                       before, and no StartCQ after it. */
            }
            enum cqAnswered {
                doc /* As cqCallsReached, with stations that call the station in each list: no
                       CallStation, and the same count. */
            }
            enum cqWithoutList { doc /* As cqCallsReached, and no RankedList comes. */ }
            enum startCQAgain {
                doc /* As cqCallsReached, with a StartCQ during the CQ: the count goes on. */
            }
        }
        enum def LeftAfter {
            enum noStartAfter;
            enum startBegins { doc /* A StationChosen begins a QSO: left is absent. */ }
            enum startRefused { doc /* A StationChosen begins nothing: left stays. */ }
        }
        in giveUpBy : GiveUpBy default GiveUpBy::calls {
            ref :> manualSelector.settingsPort.operatingStrategies;
            ref :> manualSelector.settingsPort.selectedContest;
            ref :> manualSelector.rankedListPort.rankedList;
            ref :> manualSelector.ownParity; ref :> manualSelector.lastTransmissionStartMs;
            ref :> manualSelector.pskSpotsInUse; ref :> manualSelector.heardBy;
            ref :> manualSelector.sendingPSKSpots; ref :> manualSelector.receiveReady;
            ref :> manualSelector.startPort.messageToSend; ref :> manualSelector.activityInForce;
            ref :> manualSelector.startPort.haltQSO; ref :> manualSelector.leaveCount; }
        in meanwhile : Meanwhile default Meanwhile::noAnswer {
            ref :> manualSelector.rankedListPort.rankedList;
            ref :> manualSelector.settingsPort.callsign; ref :> manualSelector.selectedStrategy;
            ref :> manualSelector.startPort.busyWith; ref :> manualSelector.activityInForce; }
        in workedFrom : WorkedFrom default WorkedFrom::callStation {
            ref :> manualSelector.startPort.callStation; ref :> manualSelector.startPort.qsoActive;
            ref :> manualSelector.manualChoicePort.stationChosen; }
        in operatorsCQ : OperatorsCQ default OperatorsCQ::noCQ {
            ref :> manualSelector.manualCQPort.startCQ;
            ref :> manualSelector.lastTransmissionStartMs;
            ref :> manualSelector.rankedListPort.rankedList; }
        in leftAfter : LeftAfter default LeftAfter::noStartAfter {
            ref :> manualSelector.left; ref :> manualSelector.manualCQPort.left;
            ref :> manualSelector.startPort.startRefused; }
        objective { verify 'CL-010-41'; }
    }

    verification <'TC-010-030'> 'Nothing sent after an end while Auto is off, but by the operator' {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 2; }
        enum def EndInManual {
            doc /* How a QSO in which the station had his signal report ends, Auto off. Then he
                   calls the station in several periods: messageToSend stays absent until the
                   operator double-clicks his message; the QSO goes on with its earlier signal
                   reports. */
            enum givenUp;
            enum haltQSO;
            enum emergencyHalt;
            enum doubleClickThenHaltQSO {
                doc /* A double-click begins a QSO with another station in place of his, and Halt
                       QSO ends that one. */
            }
        }
        in endInManual : EndInManual default EndInManual::givenUp {
            ref :> station.receive.decodingPort.decodedMessage;
            ref :> station.receive.decodingPort.periodDecoded;
            ref :> station.manualSelector.left;
            ref :> station.ui.controls.haltQSOPort.haltQSO;
            ref :> station.emergencyHaltPort.haltGiven;
            ref :> station.ui.bandActivity.manualChoicePort.stationChosen;
            ref :> station.qso.messageToSend; ref :> station.qso.dialogue; }
        objective {
            verify 'CL-010-41' { subject :>> manualSelector = station.manualSelector; }
            verify WsjtRustQSORequirements::'CL-111-02' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-34' { subject :>> qso = station.qso; }
        }
    }
}
