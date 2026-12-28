package WsjtRustAuto {
    doc /* Auto. */
    private import ScalarValues::*;
    private import WstxMarks::*;
    private import WsjtRustQSO::StartPort;
    private import WsjtRustQSO::StartRefusal;
    private import WsjtRustManualSelector::ManualChoicePort;
    private import WsjtRustQSO::PeriodParity;
    private import WsjtRustQSO::TxChoice;
    private import WsjtRustQSO::FreeSlotChoiceLimits;
    private import WsjtRustQSO::QSO::Activity;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustSettings::OperatingStrategy;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustReceive::FreeSlotsPort;
    private import WsjtRustTransmit::TxOffsetPort;
    private import WsjtRustRanking::RankedListPort;

    part def Auto {
        @ImplementedIn {
            module = "crates/auto/src/lib.rs; crates/auto/src/limits.rs; "
                + "crates/auto/src/part.rs; crates/auto/src/periods.rs; "
                + "crates/auto/src/port.rs; crates/auto/src/ranked.rs; "
                + "crates/auto/src/seams.rs";
        }
        port startPort : StartPort;
        port settingsPort : ~SettingsPort;
        port freeSlotsPort : ~FreeSlotsPort;
        port txOffsetPort : ~TxOffsetPort;
        port rankedListPort : ~RankedListPort;
        port autoStatusPort : AutoStatusPort;
        port bandActivityChoicePort : ~ManualChoicePort;
        port rxFrequencyChoicePort : ~ManualChoicePort;

        attribute selectedStrategy : OperatingStrategy;
        attribute operatingMode : OperatingMode;
        attribute activityInForce : Activity;
        attribute ownParity : PeriodParity;
        attribute qsoExchange : String[0..1];
        attribute pskSpotsInUse : Boolean;
        attribute heardBy : String[0..*];
        attribute sendingPSKSpots : String[0..*];

        attribute freeSlotChoiceLimits : FreeSlotChoiceLimits;
        attribute moveOffLimits : MoveOffLimits;
        attribute waitReason : WaitReason[0..1] {
            doc /* Why Auto starts nothing; absent with no context reason. Auto owns it. */
        }
        attribute cqPauseLeft : Integer[0..1] {
            doc /* The lists left of the CQ pause; absent without one. Auto owns it. */
        }
        attribute txChoice : TxChoice[0..1] {
            doc /* The Tx offset Auto chose last ('CL-039-09'); absent before the first and in a QSO
                   with a station until Auto moves it there. Auto owns it. */
        }
        attribute nextStation : NextStation[0..1] {
            doc /* The station the operator chose, while he waits for his call and after one that
                   began nothing ('CL-039-37'); absent from the call that begins. Auto owns it. */
        }
        bind autoStatusPort.waitReason = waitReason;
        bind autoStatusPort.cqPauseLeft = cqPauseLeft;
        bind autoStatusPort.txChoice = txChoice;
        bind autoStatusPort.nextStation = nextStation;
    }

    port def AutoStatusPort {
        doc /* Written from Auto's side: why it waits, the CQ pause, the Tx offset it chose and the
               next station go out; the drop of the next station comes in. The controls use the
               conjugate. */
        out attribute waitReason : WaitReason[0..1];
        out attribute cqPauseLeft : Integer[0..1];
        out attribute txChoice : TxChoice[0..1];
        out attribute nextStation : NextStation[0..1];
        in item dropNextStation : DropNextStation;
    }

    attribute def NextStation {
        @BuildStatus { build = BuildProgress::planned; }
        attribute callsign : String;
        attribute startRefusal : StartRefusal[0..1] {
            doc /* Why the call of him began nothing: he waits no more. Absent while he waits. */
        }
    }

    item def DropNextStation {
        doc /* The operator drops the next station; without one it changes nothing. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    enum def WaitReason {
        doc /* The context reasons, in their order. */
        enum noReceive;
        enum callsignOrGridUnusable;
        enum activitySet;
        enum offBand;
        enum noQSOExchange;
    }

    attribute def MoveOffLimits {
        doc /* A signal report above clearlyHeardDb is heard clearly. */
        attribute clearlyHeardDb : Integer = -5;
    }
}
