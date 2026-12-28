package WsjtRustManualSelector {
    doc /* The manual selector. */
    private import WstxMarks::*;
    private import WsjtRustQSO::StartPort;
    private import WsjtRustQSO::StartCQ;
    private import WsjtRustQSO::StartRefused;
    private import WsjtRustRanking::RankedMessage;

    part def ManualSelector {
        doc /* It gives the QSO the station the operator double-clicks and his CQ, and gives him the
               QSO's refusal back. */
        @ImplementedIn {
            module = "crates/manualselector/src/lib.rs; crates/manualselector/src/part.rs; "
                + "crates/manualselector/src/port.rs; crates/manualselector/src/seams.rs";
        }
        port startPort : StartPort;
        port manualChoicePort : ~ManualChoicePort;
        port rxFrequencyChoicePort : ~ManualChoicePort;
        port manualCQPort : ~ManualCQPort;
    }

    port def ManualChoicePort {
        doc /* Written from the side of Band Activity or of Rx Frequency: the station the
               operator double-clicks goes out, and StartRefused comes back. The manual selector and
               Auto use the conjugate, each one port for each of the two. */
        out item stationChosen : StationChosen;
        in item startRefused : StartRefused;
    }

    port def ManualCQPort {
        doc /* Written from the controls' side: the operator's CQ goes out, and StartRefused comes
               back. The manual selector uses the conjugate. */
        out item startCQ : StartCQ;
        in item startRefused : StartRefused;
    }

    item def StationChosen {
        doc /* The RankedMessage the operator double-clicks: call its station. */
        ref item rankedMessage : RankedMessage;
    }
}
