package WsjtRustAuto {
    doc /* Auto. */
    private import ScalarValues::*;
    private import WstxMarks::*;
    private import WsjtRustQSO::StartPort;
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
                + "crates/auto/src/message.rs; crates/auto/src/part.rs; "
                + "crates/auto/src/periods.rs; crates/auto/src/port.rs; "
                + "crates/auto/src/qso_work.rs; crates/auto/src/ranked.rs; "
                + "crates/auto/src/seams.rs";
        }
        port startPort : StartPort;
        port settingsPort : ~SettingsPort;
        port freeSlotsPort : ~FreeSlotsPort;
        port txOffsetPort : ~TxOffsetPort;
        port rankedListPort : ~RankedListPort;
        port autoStatusPort : AutoStatusPort;

        attribute selectedStrategy : OperatingStrategy;
        attribute operatingMode : OperatingMode;
        attribute band : String[0..1];
        attribute activityInForce : Activity;
        attribute ownParity : PeriodParity;
        attribute lastTransmissionStartMs : Integer[0..1];
        attribute qsoExchange : String[0..1];
        attribute pskSpotsInUse : Boolean;
        attribute heardBy : String[0..*];
        attribute sendingPSKSpots : String[0..*];
        attribute keptCallsigns : String[0..*] {
            doc /* The other stations whose unlogged QSO the QSO keeps to go on ('CL-010-34'), by
                   which Auto knows a station that calls the station ('CL-097-02'). */
        }

        attribute freeSlotChoiceLimits : FreeSlotChoiceLimits;
        attribute moveOffLimits : MoveOffLimits;
        attribute waitReason : WaitReason[0..1] {
            doc /* Why Auto starts nothing; absent with no context reason. Auto owns it. */
        }
        attribute left : Leaving[0..1] {
            doc /* The station Auto left last, and why; absent before the first. Auto owns it. */
        }
        attribute retryPauses : RetryPause[0..*] {
            doc /* The retry pauses that run. Auto owns them. */
        }
        attribute leaveCount : LeaveCount[0..1] {
            doc /* How far the QSO in progress is from being left; absent without one, and from
                   Auto's start or a change of the selection to the first list it takes
                   ('CL-097-04'). Auto owns it. */
        }
        attribute cqPauseLeft : Integer[0..1] {
            doc /* The lists left of the CQ pause; absent without one. Auto owns it. */
        }
        attribute txChoice : TxChoice[0..1] {
            doc /* The Tx offset Auto chose last; absent before the first. Auto owns it. */
        }
        bind autoStatusPort.waitReason = waitReason;
        bind autoStatusPort.left = left;
        bind autoStatusPort.retryPauses = retryPauses;
        bind autoStatusPort.leaveCount = leaveCount;
        bind autoStatusPort.cqPauseLeft = cqPauseLeft;
        bind autoStatusPort.txChoice = txChoice;
    }

    port def AutoStatusPort {
        doc /* Written from Auto's side: why it waits, whom it left and why, its retry pauses, how
               far the QSO is from being left, the CQ pause and the Tx offset it chose go out. The
               controls use the conjugate. */
        out attribute waitReason : WaitReason[0..1];
        out attribute left : Leaving[0..1];
        out attribute retryPauses : RetryPause[0..*];
        out attribute leaveCount : LeaveCount[0..1];
        out attribute cqPauseLeft : Integer[0..1];
        out attribute txChoice : TxChoice[0..1];
    }

    enum def WaitReason {
        doc /* The context reasons, in their order. */
        enum noReceive;
        enum callsignOrGridUnusable;
        enum activitySet;
        enum offBand;
        enum noQSOExchange;
    }

    attribute def Leaving {
        doc /* A station Auto left, with the reason. */
        attribute otherCallsign : String;
        attribute leaveReason : LeaveReason;
    }

    enum def LeaveReason {
        doc /* Why Auto left a station: its unanswered calls, not decoded for goneMinutes, the Tx
               offset changes used up, a station that calls the station while he gave no answer
               (AutoKeys::leaveForCallingStations). */
        enum repetitions;
        enum gone;
        enum txChangesUsed;
        enum callingStation;
    }

    attribute def RetryPause {
        doc /* A station Auto does not call again on a band and in an OperatingMode before the
               end, in ms of UTC; a band absent while it was unknown. */
        attribute otherCallsign : String;
        attribute band : String[0..1];
        attribute operatingMode : OperatingMode;
        attribute endMs : Integer;
    }

    attribute def LeaveCount {
        doc /* What is left before the leaving, by the LeaveMode: the unanswered calls, the
               minutes or the Tx offset changes; and whether the station stays. */
        attribute remaining : Integer;
        attribute staying : Boolean;
    }

    attribute def MoveOffLimits {
        doc /* A signal report above clearlyHeardDb is heard clearly. */
        attribute clearlyHeardDb : Integer = -5;
    }
}
