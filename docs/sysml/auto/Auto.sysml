package WsjtRustAuto {
    doc /* Auto. */
    private import ScalarValues::*;
    private import WstxMarks::*;
    private import WsjtRustQSO::StartPort;
    private import WsjtRustQSO::StartRefusal;
    private import WsjtRustManualSelector::ManualChoicePort;
    private import WsjtRustQSO::PeriodParity;
    private import WsjtRustQSO::TxChoice;
    private import WsjtRustQSO::QSO::Activity;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustSettings::OperatingStrategy;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustReceive::FreeSlotsPort;
    private import WsjtRustTransmit::TxOffsetPort;
    private import WsjtRustRanking::RankedListPort;

    part def Auto {
        doc /* The station's optional source of QSO starts ('FR-032'). */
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
        port journalPort : AutoJournalPort {
            @BuildStatus { build = BuildProgress::built; }
        }

        attribute selectedStrategy : OperatingStrategy;
        attribute operatingMode : OperatingMode;
        attribute activityInForce : Activity;
        attribute ownParity : PeriodParity;
        attribute qsoExchange : String[0..1];
        attribute pskSpotsInUse : Boolean;
        attribute heardBy : String[0..*];
        attribute sendingPSKSpots : String[0..*];

        attribute waitReason : WaitReason[0..1] {
            doc /* The first applicable reason for waiting, absent without one. What it holds back
                   stands in 'CL-039-05'. */
        }
        attribute cqPauseLeft : Integer[0..1] {
            doc /* Lists left in the CQ pause, absent outside it. */
        }
        attribute txChoice : TxChoice[0..1] {
            doc /* The last choice, including an unchanged offset. Absent at switch-on,
                   from the start of a QSO with a station and from the time
                   startPort.txOffsetKept is true, until Auto makes another choice. */
        }
        bind autoStatusPort.waitReason = waitReason;
        bind autoStatusPort.cqPauseLeft = cqPauseLeft;
        bind autoStatusPort.txChoice = txChoice;
        bind journalPort.waitReason = waitReason;
    }

    port def AutoStatusPort {
        doc /* The controls read Auto's status. */
        out attribute waitReason : WaitReason[0..1];
        out attribute cqPauseLeft : Integer[0..1];
        out attribute txChoice : TxChoice[0..1];
    }

    port def AutoJournalPort {
        doc /* The shack records Auto's decisions and their outcomes ('CL-039-38'). */
        @BuildStatus { build = BuildProgress::built; }
        out attribute waitReason : WaitReason[0..1];
        out item autoStart : AutoStart;
    }

    item def AutoStart {
        doc /* A call or a CQ Auto has asked the QSO for, and why. */
        @BuildStatus { build = BuildProgress::built; }
        attribute otherCallsign : String[0..1] {
            doc /* The station called, absent for a CQ. */
        }
        attribute startReason : AutoStartReason;
        attribute startRefusal : StartRefusal[0..1] {
            doc /* Absent for an accepted start. */
        }
    }

    enum def AutoStartReason {
        doc /* Why Auto calls a station or CQ. */
        @BuildStatus { build = BuildProgress::built; }
        enum chosenByOperator {
            doc /* A double-click. */
        }
        enum callsStation {
            doc /* A waiting caller in place of the QSO's station ('CL-039-36'). */
        }
        enum answersCQ {
            doc /* A waiting caller during CQ. */
        }
        enum topLine {
            doc /* The first row when no other reason applies. */
        }
        enum nothingToCall {
            doc /* An idle CQ. */
        }
    }

    enum def WaitReason {
        doc /* Reasons in order of precedence. */
        enum noReceive {
            doc /* Receive is not ready. */
        }
        enum callsignOrGridUnusable {
            doc /* A nonstandard callsign or a grid locator too short for the activity. */
        }
        enum activitySet {
            doc /* A special activity without a selected contest. */
        }
        enum noQSOExchange;
        enum offBand {
            doc /* Ranking marked the last new complete list off band. Whom Auto still calls stands
                   in 'CL-039-05'. */
        }
    }
}
