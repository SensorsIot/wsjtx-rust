package WsjtRustManualSelector {
    doc /* The manual selector. */
    private import ScalarValues::*;
    private import WstxMarks::*;
    private import WsjtRustQSO::StartPort;
    private import WsjtRustQSO::StartCQ;
    private import WsjtRustQSO::StartRefused;
    private import WsjtRustQSO::PeriodParity;
    private import WsjtRustQSO::QSO::Activity;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustSettings::OperatingStrategy;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustRanking::RankedListPort;
    private import WsjtRustRanking::RankedMessage;
    private import WsjtRustAuto::LeaveCount;
    private import WsjtRustAuto::Leaving;

    part def ManualSelector {
        @ImplementedIn {
            module = "crates/manualselector/src/lib.rs; crates/manualselector/src/part.rs; "
                + "crates/manualselector/src/port.rs; crates/manualselector/src/seams.rs";
        }
        port startPort : StartPort;
        port manualChoicePort : ~ManualChoicePort;
        port rxFrequencyChoicePort : ~ManualChoicePort;
        port manualCQPort : ~ManualCQPort;
        port settingsPort : ~SettingsPort;
        port rankedListPort : ~RankedListPort;

        attribute selectedStrategy : OperatingStrategy;
        attribute operatingMode : OperatingMode;
        attribute activityInForce : Activity;
        attribute ownParity : PeriodParity;
        attribute lastTransmissionStartMs : Integer[0..1];
        attribute receiveReady : Boolean;
        attribute pskSpotsInUse : Boolean;
        attribute heardBy : String[0..*];
        attribute sendingPSKSpots : String[0..*];

        attribute leaveCount : LeaveCount[0..1] {
            doc /* How far the QSO with a station is from being given up ('CL-010-41'); absent
                   without one. The manual selector owns it. */
        }
        attribute left : Leaving[0..1] {
            doc /* The station the manual selector gave up last, and why ('CL-010-41'); absent from
                   the next start that begins. The manual selector owns it. */
        }
        bind manualCQPort.leaveCount = leaveCount;
        bind manualCQPort.left = left;
    }

    port def ManualChoicePort {
        doc /* Written from the side of Band Activity or of Rx Frequency: the station the
               operator double-clicks goes out, and StartRefused comes back. The manual selector
               uses the conjugate, one port for each of the two. */
        out item stationChosen : StationChosen;
        in item startRefused : StartRefused;
    }

    port def ManualCQPort {
        doc /* Written from the controls' side: the operator's CQ goes out, and StartRefused comes
               back; how far the QSO is from being given up and the station given up last come in.
               The manual selector uses the conjugate. */
        out item startCQ : StartCQ;
        in item startRefused : StartRefused;
        in attribute leaveCount : LeaveCount[0..1];
        in attribute left : Leaving[0..1];
    }

    item def StationChosen {
        doc /* The RankedMessage the operator double-clicks: call its station. */
        ref item rankedMessage : RankedMessage;
    }
}
