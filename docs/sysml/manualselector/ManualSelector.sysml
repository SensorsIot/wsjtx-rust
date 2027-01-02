package WsjtRustManualSelector {
    doc /* The manual selector. */
    private import WstxMarks::*;
    private import WsjtRustQSO::StartPort;
    private import WsjtRustQSO::StartCQ;
    private import WsjtRustQSO::StartRefused;
    private import WsjtRustRanking::RankedMessage;

    part def ManualSelector {
        doc /* The OwnStation's source of manual QSOStarts ('CL-010-29'). */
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
        doc /* Band Activity and Rx Frequency each have a choice port to the manual selector
               and one to Auto. */
        out item stationChosen : StationChosen;
        in item startRefused : StartRefused;
    }

    port def ManualCQPort {
        doc /* The CQ button's connection to the manual selector. */
        out item startCQ : StartCQ;
        in item startRefused : StartRefused;
    }

    item def StationChosen {
        doc /* The row the operator double-clicked. */
        ref item rankedMessage : RankedMessage;
    }
}
