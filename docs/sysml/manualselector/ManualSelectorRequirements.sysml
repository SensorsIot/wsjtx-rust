package WsjtRustManualSelectorRequirements {
    doc /* The rules of the manual selector and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-29'> 'The manual selector starts what the operator chooses' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* While Auto is off, the manual selector MUST give the QSO the start the operator
             chooses, a CallStation for the RankedMessage he double-clicks in Band Activity or in
             Rx Frequency (StationChosen via manualChoicePort or rxFrequencyChoicePort) and a
             StartCQ for the CQ of the controls (manualCQPort), as soon as the QSO can take it,
             end no QSO for it, and give the controls why his last choice began nothing.
             The manual selector exists while autoOn is false ('CL-081-01'); it gives its starts
             over startPort. The CallStation carries the RankedMessage's decodedMessage as its
             receivedMessage.
             While no QSO is active it gives each start on at once. While the QSO calls CQ
             (startPort.qsoActive true without an otherCallsign) it gives a CallStation on at
             once, and the QSO takes that station in place of its CQ ('CL-111-02'); a StartCQ
             then changes nothing. While a QSO with an other station is in progress it holds the
             start and gives it on at that QSO's QSOEnded, logged or halted by HaltQSO; of
             several that come meanwhile it holds the last. A StationChosen whose message names
             no station ('CL-010-01') is not held then, since the QSO would start nothing with
             it, and a start already held stays. An emergency halt of the station
             (emergencyHaltCause becomes present, 'CL-008-20') drops the start held. One given on
             while the station's slice is not live is gone ('CL-111-02'). The manual selector
             gives no HaltQSO.
             waitingStart is the start held, with the callsign of the station to call and without
             one for a CQ, and is absent while none is held; the controls show it (manualCQPort).
             choiceRefusal (manualCQPort) is why the operator's last choice began nothing. Each
             StationChosen and each StartCQ the manual selector gets makes it absent, also one it
             holds, one it answers with NotForStation and a StartCQ while the QSO calls CQ; so
             does a held start as it is given on. It becomes present with the reason of each
             StartRefused of the QSO ('CL-111-02'), and with stationNotCallable at a StationChosen
             that names no station while a QSO with an other station is in progress. Nothing else
             changes it: a held start that an emergency halt drops gives no reason. A new manual
             selector has none.
             A CQ that is not for the station: a StationChosen whose RankedMessage is grey
             ('CL-039-03') is given on only with cqDirectiveConfirmed true. Without it the manual
             selector starts nothing and answers NotForStation with that StationChosen over the
             port it came by, so that the list it came from asks the operator, whose yes gives
             the StationChosen again with cqDirectiveConfirmed true.
             What a start does at the QSO is the QSO's ('CL-010-01', 'CL-111-02'). */
        @DiffersFromSource {
            what = "WSJT-X's double-click on a message during a QSO leaves that QSO for the "
                + "clicked station at once, and its CQ button calls CQ at once; the start "
                + "waits for the end of the QSO in progress, the rule of 'CL-010-29'.";
        }
        @CoderChoice { what = "a StationChosen that names no station during a QSO"; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-010-020'> 'The operator\'s start given on, held or asked back' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        @CaseLevel { level = 1; }
        enum def OperatorChoice { enum doubleClick; enum doubleClickRxFrequency; enum cqButton; }
        enum def QSOAtChoice { enum notActive; enum callingCQ; enum withStation; }
        enum def HeldEnd {
            enum endLogged; enum endHalted; enum emergencyHalt; enum laterChoiceFirst;
        }
        enum def DirectedCQ { enum forStation; enum notForStation; enum notForStationConfirmed; }
        enum def ChoiceOutcome {
            doc /* What becomes of the choice, and choiceRefusal after it. */
            enum begun { doc /* choiceRefusal stays absent. */ }
            enum refused {
                doc /* The QSO answers with a StartRefused: choiceRefusal is its reason. */
            }
            enum refusedThenBegun {
                doc /* A choice is refused, then one begins: choiceRefusal is absent again. */
            }
            enum refusedThenStartCQDuringCQ {
                doc /* A call is refused while the QSO calls CQ, then a StartCQ comes during that
                       CQ: choiceRefusal is absent again; its run: qsoAtChoice callingCQ. */
            }
            enum heldRefused {
                doc /* The start held is refused when it is given on: choiceRefusal is its reason;
                       its run: qsoAtChoice withStation. */
            }
            enum namesNoStation {
                doc /* With a start held, a StationChosen that names no station: choiceRefusal is
                       stationNotCallable, and the start held stays; its run: qsoAtChoice
                       withStation. */
            }
        }
        in operatorChoice : OperatorChoice default OperatorChoice::doubleClick {
            ref :> manualSelector.manualChoicePort.stationChosen;
            ref :> manualSelector.rxFrequencyChoicePort.stationChosen;
            ref :> manualSelector.manualCQPort.startCQ; }
        in qsoAtChoice : QSOAtChoice default QSOAtChoice::notActive {
            ref :> manualSelector.startPort.qsoActive;
            ref :> manualSelector.startPort.otherCallsign; }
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
            ref :> manualSelector.manualCQPort.choiceRefusal;
            ref :> manualSelector.waitingStart; }
        objective { verify 'CL-010-29'; }
    }
}
