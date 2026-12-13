package WstxAuto {
    doc /* Auto. */
    private import ScalarValues::*;
    private import ISQ::FrequencyValue;
    private import WstxQSO::StartPort;
    private import WstxQSO::PeriodParity;
    private import WstxQSO::QSO::Activity;
    private import WstxSettings::SettingsPort;
    private import WstxSettings::OperatingStrategy;
    private import WstxSettings::Contest;
    private import WstxSettings::OperatingMode;
    private import WstxReceive::FreeSlotsPort;
    private import WstxReceive::FreeSlotStatus;
    private import WstxTransmit::TxOffsetPort;
    private import WstxRanking::RankedListPort;

    part def Auto {
        port startPort : StartPort;
        port settingsPort : ~SettingsPort;
        port freeSlotsPort : ~FreeSlotsPort;
        port txOffsetPort : ~TxOffsetPort;
        port rankedListPort : ~RankedListPort;
        port autoStatusPort : AutoStatusPort;

        attribute selectedStrategy : OperatingStrategy[0..1];
        attribute selectedContest : Contest[0..1];
        attribute operatingMode : OperatingMode;
        attribute band : String[0..1];
        attribute activityInForce : Activity;
        attribute ownParity : PeriodParity;
        attribute lastTransmissionStartMs : Integer[0..1];
        attribute qsoExchange : String[0..1];
        attribute pskSpotsInUse : Boolean;
        attribute heardBy : String[0..*];
        attribute sendingPSKSpots : String[0..*];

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
            doc /* How far the QSO in progress is from being left; absent without one. Auto owns
                   it. */
        }
        attribute pausedCalls : Integer[0..1] {
            doc /* The unanswered calls not counted while the other station is busy. Auto owns
                   it. */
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
        bind autoStatusPort.pausedCalls = pausedCalls;
        bind autoStatusPort.cqPauseLeft = cqPauseLeft;
        bind autoStatusPort.txChoice = txChoice;
    }

    port def AutoStatusPort {
        doc /* Written from Auto's side: why it waits, whom it left and why, its retry pauses, how
               far the QSO is from being left, the paused calls, the CQ pause and the Tx offset it
               chose go out. The controls use the conjugate. */
        out attribute waitReason : WaitReason[0..1];
        out attribute left : Leaving[0..1];
        out attribute retryPauses : RetryPause[0..*];
        out attribute leaveCount : LeaveCount[0..1];
        out attribute pausedCalls : Integer[0..1];
        out attribute cqPauseLeft : Integer[0..1];
        out attribute txChoice : TxChoice[0..1];
    }

    enum def WaitReason {
        doc /* The context reasons, in their order. */
        enum noReceive;
        enum callsignNotStandard;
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
               offset changes used up. */
        enum repetitions;
        enum gone;
        enum txChangesUsed;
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

    attribute def TxChoice {
        doc /* A Tx offset chosen and the level of its offset; the level absent for a choice by
               nearness. */
        attribute txOffsetHz : Integer;
        attribute levelDb : Integer[0..1];
    }

    attribute def FreeSlotChoiceLimits {
        doc /* The bounds of the Tx offset choice: the clearance from the called station's
               signal, the lowest candidate, and the edge a signal stays below while it can. */
        attribute clearanceHz : Integer = 50;
        attribute candidateLowHz : Integer = 500;
        attribute upperEdgeHz : Integer = 2400;
    }

    attribute def MoveOffLimits {
        doc /* A signal report above clearlyHeardDb is heard clearly. */
        attribute clearlyHeardDb : Integer = -5;
    }

    enum def ChoicePurpose {
        doc /* What a Tx offset is chosen for. */
        enum forCall;
        enum forCQ;
        enum forMove;
        enum forCallFromCQ;
    }

    calc def TxOffsetChoice {
        doc /* The Tx offset the choice takes from the free slots, by Auto's 'CL-039-09', for a
               call, a CQ, a move or a call from a CQ; none for a move with no candidate left. */
        in freeSlotStatus : FreeSlotStatus[0..1];
        in txOffset : FrequencyValue;
        in otherSignalHz : Integer[0..1];
        in purpose : ChoicePurpose;
        in limits : FreeSlotChoiceLimits;
        return : TxChoice[0..1];
    }
}
