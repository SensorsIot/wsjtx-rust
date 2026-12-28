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
        port journalPort : AutoJournalPort {
            @BuildStatus { build = BuildProgress::planned; }
        }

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
        bind journalPort.waitReason = waitReason;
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
        @BuildStatus { build = BuildProgress::built; }
        attribute callsign : String;
        attribute startRefusal : StartRefusal[0..1] {
            doc /* Why the call of him began nothing: he waits no more. Absent while he waits. */
        }
    }

    item def DropNextStation {
        doc /* The operator drops the next station; without one it changes nothing. */
        @BuildStatus { build = BuildProgress::built; }
    }

    port def AutoJournalPort {
        doc /* Written from Auto's side: what Auto does and why goes out, for the journal
               ('CL-039-38'). The shack uses the conjugate. */
        @BuildStatus { build = BuildProgress::planned; }
        out attribute waitReason : WaitReason[0..1];
        out item autoStart : AutoStart;
        out item nextStationWaits : NextStationWaits;
        out item nextStationDropped : NextStationDropped;
    }

    item def AutoStart {
        doc /* A call or a CQ Auto has asked the QSO for, and why. */
        @BuildStatus { build = BuildProgress::planned; }
        attribute otherCallsign : String[0..1] {
            doc /* The station called; absent for a CQ. */
        }
        attribute startReason : AutoStartReason;
        attribute startRefusal : StartRefusal[0..1] {
            doc /* Why it began nothing; absent where it began. */
        }
        attribute answersRepeat : Boolean {
            doc /* It began the answer to a repeat after a logged QSO, which is no QSO
                   ('CL-010-42'). */
        }
    }

    enum def AutoStartReason {
        doc /* Why Auto calls a station or CQ. */
        @BuildStatus { build = BuildProgress::planned; }
        enum chosenByOperator {
            doc /* The next station, or one called at the double-click ('CL-039-37'). */
        }
        enum callsStation {
            doc /* He calls the station, and Auto leaves for him one that has not answered
                   ('CL-039-36'). */
        }
        enum answersCQ {
            doc /* He calls the station during Auto's CQ ('CL-097-08'). */
        }
        enum topLine {
            doc /* He stands in the top line, and none of the others applies ('CL-039-05'). */
        }
        enum nothingToCall {
            doc /* Of a CQ alone ('CL-097-08', 'CL-097-11'). */
        }
    }

    item def NextStationWaits {
        doc /* The next station waits for his call, and for what: the QSO in progress, else the
               context reason, else the next list ('CL-039-37'). */
        @BuildStatus { build = BuildProgress::planned; }
        attribute callsign : String;
        attribute qsoWith : String[0..1] {
            doc /* The other station of the QSO in progress he waits for. */
        }
        attribute waitReason : WaitReason[0..1];
    }

    item def NextStationDropped {
        doc /* A station the operator chose is not called, and why. */
        @BuildStatus { build = BuildProgress::planned; }
        attribute callsign : String;
        attribute dropReason : DropReason;
    }

    enum def DropReason {
        doc /* Why a station the operator chose is not called ('CL-039-37'). */
        @BuildStatus { build = BuildProgress::planned; }
        enum droppedByOperator {
            doc /* His cancel or his Halt QSO. */
        }
        enum otherChosen;
        enum autoOff;
        enum workedAlready {
            doc /* He is the other station of the answered QSO in progress: nothing changes. */
        }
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
