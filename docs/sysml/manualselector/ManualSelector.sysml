package WsjtRustManualSelector {
    doc /* The manual selector. */
    private import ScalarValues::*;
    private import WstxMarks::*;
    private import WsjtRustQSO::StartPort;
    private import WsjtRustQSO::StartCQ;
    private import WsjtRustQSO::StartRefusal;
    private import WsjtRustRanking::RankedMessage;
    private import WsjtRustRadioController::HaltCause;

    part def ManualSelector {
        @ImplementedIn {
            module = "crates/manualselector/src/lib.rs; crates/manualselector/src/message.rs; "
                + "crates/manualselector/src/part.rs; crates/manualselector/src/port.rs; "
                + "crates/manualselector/src/seams.rs";
        }
        port startPort : StartPort;
        port manualChoicePort : ~ManualChoicePort;
        port rxFrequencyChoicePort : ~ManualChoicePort;
        port manualCQPort : ~ManualCQPort;
        attribute emergencyHaltCause : HaltCause[0..1];
        attribute waitingStart : WaitingStart[0..1] {
            doc /* The start the manual selector holds for the end of the QSO in progress; absent
                   while it holds none. The manual selector owns it. */
        }
        bind manualCQPort.waitingStart = waitingStart;
        attribute choiceRefusal : StartRefusal[0..1] {
            doc /* Why the operator's last choice began nothing ('CL-010-29'). The manual selector
                   owns it. */
        }
        bind manualCQPort.choiceRefusal = choiceRefusal;
    }

    port def ManualChoicePort {
        doc /* Written from the side of Band Activity or of Rx Frequency: the station the
               operator double-clicks goes out, and NotForStation comes back. The manual selector
               uses the conjugate, one port for each of the two. */
        out item stationChosen : StationChosen;
        in item notForStation : NotForStation;
    }

    port def ManualCQPort {
        doc /* Written from the controls' side: the operator's CQ goes out, the start the manual
               selector holds and why the operator's last choice began nothing come in. The manual
               selector uses the conjugate. */
        out item startCQ : StartCQ;
        in attribute waitingStart : WaitingStart[0..1];
        in attribute choiceRefusal : StartRefusal[0..1];
    }

    attribute def WaitingStart {
        doc /* A start held: a call of the station of otherCallsign, or a CQ while that is absent.
               */
        attribute otherCallsign : String[0..1];
    }

    item def StationChosen {
        doc /* The RankedMessage the operator double-clicks: call its station. */
        ref item rankedMessage : RankedMessage;
        attribute cqDirectiveConfirmed : Boolean default false {
            doc /* The operator has confirmed that he calls a CQ that is not for the station. */
        }
    }

    item def NotForStation {
        doc /* A StationChosen not given on because its CQ is not for the station. */
        ref item stationChosen : StationChosen;
    }
}
