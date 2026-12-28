package WsjtRustManualSelector {
    doc /* The manual selector. */
    private import ScalarValues::*;
    private import WstxMarks::*;
    private import WsjtRustQSO::StartPort;
    private import WsjtRustQSO::CallStation;
    private import WsjtRustQSO::StartCQ;
    private import WsjtRustQSO::StartRefused;
    private import WsjtRustQSO::HaltQSO;
    private import WsjtRustQSO::QSOEnded;
    private import WsjtRustQSO::QSOExchange;
    private import WsjtRustQSO::PeriodParity;
    private import WsjtRustQSO::QSO::Activity;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustSettings::OperatingStrategy;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustRanking::RankedListPort;
    private import WsjtRustRanking::RankedMessage;

    part def ManualSelector {
        doc /* The standard operation of a station, always there and complete by itself: it gives
               the QSO every start, counts the calls that go unanswered and gives up a station or a
               CQ. */
        @ImplementedIn {
            module = "crates/manualselector/src/lib.rs; crates/manualselector/src/part.rs; "
                + "crates/manualselector/src/port.rs; crates/manualselector/src/seams.rs";
        }
        port startPort : StartPort;
        port operationPort : OperationPort;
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
        attribute takesChoices : Boolean {
            doc /* Whether the operator's own choices, a double-click and the CQ of the controls,
                   are taken now ('CL-010-29'); while it is false, the starts come over
                   operationPort. The station owns it. */
            @BuildStatus { build = BuildProgress::planned; }
        }

        attribute qsoCounts : QSOCounts[0..1] {
            doc /* What is counted for the QSO with a station ('CL-010-44'); absent without one. The
                   manual selector owns it. */
        }
        attribute leaveCount : LeaveCount[0..1] {
            doc /* How far the QSO with a station is from being given up ('CL-010-46'); absent
                   without one, under hound, and from a change of takesChoices during it to the
                   first list taken after that. The manual selector owns it. */
        }
        attribute left : Leaving[0..1] {
            doc /* The station the manual selector gave up last, and why ('CL-010-46'); absent from
                   the next start that begins or the next change of takesChoices on. The manual
                   selector owns it. */
        }
        bind manualCQPort.leaveCount = leaveCount;
        bind manualCQPort.left = left;
        bind operationPort.qsoActive = startPort.qsoActive;
        bind operationPort.otherCallsign = startPort.otherCallsign;
        bind operationPort.messageToSend = startPort.messageToSend;
        bind operationPort.qsoExchangeRcvd = startPort.qsoExchangeRcvd;
        bind operationPort.qsoCounts = qsoCounts;
        bind operationPort.leaveCount = leaveCount;
        bind operationPort.left = left;
    }

    port def OperationPort {
        doc /* Written from the manual selector's side, for a part that works the station through
               the standard operation: its starts and its HaltQSO come in; the refusal of a start,
               the QSO's end, whether the QSO is active, its other station, its message to send, his
               QSO exchange, the counts of the QSO, how far it is from being given up and the
               station given up last go out. That part uses the conjugate. */
        @BuildStatus { build = BuildProgress::planned; }
        in item callStation : CallStation;
        in item startCQ : StartCQ;
        in item haltQSO : HaltQSO;
        out item startRefused : StartRefused;
        out item qsoEnded : QSOEnded;
        out attribute qsoActive : Boolean;
        out attribute otherCallsign : String[0..1];
        out attribute messageToSend : String[0..1];
        out attribute qsoExchangeRcvd : QSOExchange[0..1];
        out attribute qsoCounts : QSOCounts[0..1];
        out attribute leaveCount : LeaveCount[0..1];
        out attribute left : Leaving[0..1];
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

    attribute def QSOCounts {
        doc /* What is counted for a QSO with a station ('CL-010-44', 'CL-010-45'). */
        @BuildStatus { build = BuildProgress::planned; }
        attribute hasProgressed : Boolean {
            doc /* The QSO has had progress since the counts began. */
        }
        attribute lastListProgressed : Boolean {
            doc /* The last list taken of the other station's parity brought progress. */
        }
        attribute hasAnswered : Boolean {
            doc /* The other station has answered. */
        }
        attribute unansweredCalls : Integer;
        attribute changePoints : Integer {
            doc /* The change points under LeaveMode::contest; 0 under the others. */
        }
    }

    attribute def Leaving {
        doc /* A station that was given up or left, with the reason. */
        attribute otherCallsign : String;
        attribute leaveReason : LeaveReason;
    }

    enum def LeaveReason {
        doc /* Why a station was left ('CL-010-45'). */
        enum repetitions {
            doc /* His unanswered calls. */
        }
        enum gone {
            doc /* Not decoded or, after his answer, without progress for goneMinutes. */
        }
        enum txChangesUsed {
            doc /* The Tx offset changes used up. */
        }
        enum callingStation {
            doc /* He was left for a station that calls the station. */
        }
    }

    attribute def LeaveCount {
        doc /* What is left before the giving up, by the LeaveMode: the unanswered calls, the
               minutes or the Tx offset changes; and whether the station stays. */
        attribute remaining : Integer;
        attribute staying : Boolean;
    }
}
