package WsjtRustAuto {
    doc /* Auto. */
    private import ScalarValues::*;
    private import ISQ::FrequencyValue;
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
        port keepTxOffsetPort : KeepTxOffsetPort {
            @BuildStatus { build = BuildProgress::planned; }
        }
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
            doc /* The first applicable reason for waiting, absent when free to start. */
        }
        attribute cqPauseLeft : Integer[0..1] {
            doc /* Lists left in the CQ pause, absent outside it. */
        }
        attribute txChoice : TxChoice[0..1] {
            doc /* The last choice, including an unchanged offset. Absent at switch-on,
                   from the start of a QSO with a station and from an accepted KeepTxOffset
                   ('CL-097-16') until Auto makes another choice. */
        }
        attribute nextStation : NextStation[0..1] {
            doc /* The waiting choice or its refusal, absent once the call begins. */
        }
        bind autoStatusPort.waitReason = waitReason;
        bind autoStatusPort.cqPauseLeft = cqPauseLeft;
        bind autoStatusPort.txChoice = txChoice;
        bind autoStatusPort.nextStation = nextStation;
        bind journalPort.waitReason = waitReason;
    }

    port def AutoStatusPort {
        doc /* The controls show Auto's status and can cancel the next station. */
        out attribute waitReason : WaitReason[0..1];
        out attribute cqPauseLeft : Integer[0..1];
        out attribute txChoice : TxChoice[0..1];
        out attribute nextStation : NextStation[0..1];
        in item dropNextStation : DropNextStation;
    }

    attribute def NextStation {
        @BuildStatus { build = BuildProgress::built; }
        attribute callsign : String;
        attribute startRefusal : StartRefusal[0..1] {
            doc /* Absent while waiting. A refusal ends the wait. */
        }
    }

    item def DropNextStation {
        doc /* Cancel the displayed choice, if any. */
        @BuildStatus { build = BuildProgress::built; }
    }

    port def KeepTxOffsetPort {
        doc /* Written from Auto's side: the operator's Tx=Rx comes in, and no answer goes back.
               The waterfall uses the conjugate. */
        @BuildStatus { build = BuildProgress::planned; }
        in item keepTxOffset : KeepTxOffset;
    }

    item def KeepTxOffset {
        doc /* The operator's request to put the Tx offset on this frequency, the Rx offset he
               sees, and to leave it there ('CL-097-16'). */
        @BuildStatus { build = BuildProgress::planned; }
        attribute frequency : FrequencyValue;
    }

    port def AutoJournalPort {
        doc /* The shack records Auto's decisions and their outcomes ('CL-039-38'). */
        @BuildStatus { build = BuildProgress::built; }
        out attribute waitReason : WaitReason[0..1];
        out item autoStart : AutoStart;
        out item nextStationWaits : NextStationWaits;
        out item nextStationDropped : NextStationDropped;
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
        attribute answersRepeat : Boolean {
            doc /* The start answered a repeat without opening a QSO ('CL-010-42'). */
        }
    }

    enum def AutoStartReason {
        doc /* Why Auto calls a station or CQ. */
        @BuildStatus { build = BuildProgress::built; }
        enum chosenByOperator {
            doc /* An immediate or deferred double-click. */
        }
        enum callsStation {
            doc /* Another station calls the shack before the first answers ('CL-039-36'). */
        }
        enum answersCQ {
            doc /* A station calls the shack during CQ. */
        }
        enum topLine {
            doc /* The first row when no other reason applies. */
        }
        enum nothingToCall {
            doc /* An idle CQ. */
        }
    }

    item def NextStationWaits {
        doc /* The choice awaits the QSO named by qsoWith, the waitReason clearing, or the next
               list if both are absent. */
        @BuildStatus { build = BuildProgress::built; }
        attribute callsign : String;
        attribute qsoWith : String[0..1];
        attribute waitReason : WaitReason[0..1];
    }

    item def NextStationDropped {
        doc /* A choice dismissed without a start request. */
        @BuildStatus { build = BuildProgress::built; }
        attribute callsign : String;
        attribute dropReason : DropReason;
    }

    enum def DropReason {
        doc /* Why Auto dismissed the choice ('CL-039-37'). */
        @BuildStatus { build = BuildProgress::built; }
        enum droppedByOperator {
            doc /* Cancel or Halt QSO. */
        }
        enum otherChosen;
        enum autoOff;
        enum workedAlready {
            doc /* The operator chose the station that has already answered in this QSO. */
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
        enum offBand {
            doc /* Ranking marked the last new complete list off band. */
        }
        enum noQSOExchange;
    }
}
