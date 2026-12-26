package WsjtRustManualSelectorRequirements {
    doc /* The rules of the manual selector and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-29'> 'The manual selector starts what the operator chooses' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* While Auto is off, the manual selector MUST give the QSO the start the operator
             chooses, a CallStation for the RankedMessage he double-clicks in Band Activity or in
             Rx Frequency (StationChosen via manualChoicePort or rxFrequencyChoicePort) and a
             StartCQ for the CQ of the controls (manualCQPort), as soon as the QSO can take it,
             end no QSO for it, and give the reason of a choice that begins nothing.
             The manual selector exists while autoOn is false ('CL-081-01'); it gives its starts
             over startPort. The CallStation carries the RankedMessage's decodedMessage as its
             receivedMessage.
             While no QSO is active, and while the QSO calls CQ (startPort.qsoActive true without
             an otherCallsign), it gives each start on at once; what becomes of the CQ is the
             QSO's ('CL-111-02'). While a QSO with an other station is in progress it
             holds the start and gives it on at that QSO's QSOEnded, logged or halted by HaltQSO;
             of several that come meanwhile it holds the last. A StationChosen whose message names
             no station ('CL-010-01') is not held then, since the QSO would start nothing with
             it, and a start already held stays. An emergency halt of the station
             (emergencyHaltCause becomes present, 'CL-008-20') drops the start held. The manual
             selector gives no HaltQSO.
             waitingStart is the start held, with the callsign of the station to call and without
             one for a CQ, and is absent while none is held; the controls show it (manualCQPort).
             A StationChosen or a StartCQ that begins nothing is answered at once with one
             StartRefused over the port it came by: with the reason of the StartRefused the QSO
             gives for it ('CL-111-02'), and with stationNotCallable at a StationChosen that names
             no station while a QSO with an other station is in progress. No StartRefused answers
             a choice that begins a QSO or a CQ, one that is held, one answered with NotForStation
             or a StartCQ that comes while the QSO's CQ is sending.
             heldStartRefused (manualCQPort) is the held start the QSO refused when it was given
             on, with the callsign of the station to call, absent for a CQ, and the reason. So a
             held start given on while the station's slice is not live is gone ('CL-111-02') and
             shown here with sliceNotLive. heldStartRefused is present from that refusal until the
             next StationChosen or StartCQ the manual selector gets, whatever becomes of that one,
             and so never together with waitingStart. An emergency halt that drops a held start
             gives none, and a new manual selector has none.
             A CQ that is not for the station: a StationChosen whose RankedMessage is grey
             ('CL-039-03') is given on only with cqDirectiveConfirmed true. Without it the manual
             selector starts nothing and answers NotForStation with that StationChosen over the
             port it came by, so that the list it came from asks the operator, whose yes gives
             the StationChosen again with cqDirectiveConfirmed true. The grey that decides is that
             of the RankedMessage ranking gave last under the source, messageNumber and
             dxpeditionAddressee the StationChosen names ('CL-003-08'), by itself or in a
             RankedList, also where the row in Band Activity still shows another grey, that of its
             latest RankedList ('CL-010-09').
             What a start does at the QSO is the QSO's ('CL-010-01', 'CL-111-02'). */
        @DiffersFromSource {
            what = "WSJT-X's double-click on a message during a QSO leaves that QSO for the "
                + "clicked station at once, and its CQ button calls CQ at once; the start "
                + "waits for the end of the QSO in progress, the rule of 'CL-010-29'.";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-020'> 'The operator\'s start given on, held or asked back' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        @CaseLevel { level = 1; }
        enum def OperatorChoice { enum doubleClick; enum doubleClickRxFrequency; enum cqButton; }
        enum def QSOAtChoice {
            enum notActive; enum callingCQ; enum withStation;
            enum callingCQHalted {
                doc /* The repetition limit has halted the CQ (messageToSend absent): the StartCQ is
                       given on at once, and waitingStart stays absent; its run: operatorChoice
                       cqButton. */
            }
        }
        enum def HeldEnd {
            enum endLogged;
            enum endHalted { doc /* its run: qsoAtChoice withStation */ }
            enum emergencyHalt { doc /* its run: qsoAtChoice withStation */ }
            enum laterChoiceFirst { doc /* its run: qsoAtChoice withStation */ }
        }
        enum def DirectedCQ { enum forStation; enum notForStation; enum notForStationConfirmed; }
        enum def ChoiceOutcome {
            doc /* What becomes of the choice. */
            enum begun { doc /* No StartRefused is given, and heldStartRefused is absent. */ }
            enum refused {
                doc /* The QSO refuses the start: one StartRefused with its reason answers the
                       choice over the port it came by; its runs: operatorChoice doubleClick, and
                       operatorChoice cqButton. */
            }
            enum heldRefused {
                doc /* The start held is refused when it is given on: heldStartRefused has its
                       callsign and the reason, and waitingStart is absent; its run: qsoAtChoice
                       withStation. */
            }
            enum heldRefusedThenChoice {
                doc /* As heldRefused, then another choice comes: heldStartRefused is absent again;
                       its run: qsoAtChoice withStation. */
            }
            enum namesNoStation {
                doc /* With a start held, a StationChosen that names no station: a StartRefused with
                       stationNotCallable answers it, and the start held stays; its run:
                       qsoAtChoice withStation. */
            }
        }
        in operatorChoice : OperatorChoice default OperatorChoice::doubleClick {
            ref :> manualSelector.manualChoicePort.stationChosen;
            ref :> manualSelector.rxFrequencyChoicePort.stationChosen;
            ref :> manualSelector.manualCQPort.startCQ; }
        in qsoAtChoice : QSOAtChoice default QSOAtChoice::notActive {
            ref :> manualSelector.startPort.qsoActive;
            ref :> manualSelector.startPort.otherCallsign;
            ref :> manualSelector.startPort.messageToSend;
            ref :> manualSelector.startPort.startCQ; }
        in heldEnd : HeldEnd default HeldEnd::endLogged {
            ref :> manualSelector.startPort.qsoEnded;
            ref :> manualSelector.emergencyHaltCause;
            ref :> manualSelector.manualChoicePort.stationChosen;
            ref :> manualSelector.waitingStart; }
        in directedCQ : DirectedCQ default DirectedCQ::forStation {
            ref :> manualSelector.manualChoicePort.stationChosen;
            ref :> manualSelector.manualChoicePort.notForStation; }
        in outcome : ChoiceOutcome default ChoiceOutcome::begun {
            ref :> manualSelector.startPort.startRefused;
            ref :> manualSelector.manualChoicePort.startRefused;
            ref :> manualSelector.manualCQPort.startRefused;
            ref :> manualSelector.manualCQPort.heldStartRefused;
            ref :> manualSelector.waitingStart; }
        objective { verify 'CL-010-29'; }
    }
}
