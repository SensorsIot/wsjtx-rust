package WsjtRustQSO {
    doc /* The QSO of a station, how it is told whom to call, and what it gives and takes. */
    private import ScalarValues::String;
    private import ScalarValues::Integer;
    private import ScalarValues::Boolean;
    private import WstxMarks::*;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustCarriers::HTTP;
    private import WsjtRustBandPicture::Message;
    private import WsjtRustBandPicture::DecodedMessage;
    private import WsjtRustBandPicture::OtherStation;
    private import WsjtRustBandPicture::DecodedMessagePort;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustSettings::OperatingStrategy;
    private import WsjtRustRanking::RankedListPort;
    private import WsjtRustReceive::QSOReceivePort;
    private import WsjtRustReceive::APrioriContext;
    private import WsjtRustReceive::FreeSlotStatus;
    private import WsjtRustTransmit::SetTxOffset;
    private import WsjtRustShackTime::ShackTimePort;
    private import WsjtRustShackLog::StationLoggedLast;
    private import ISQ::FrequencyValue;

    part def QSO {
        @ImplementedIn {
            module = "crates/qso/src/lib.rs; crates/qso/src/active.rs; "
                + "crates/qso/src/counts.rs; "
                + "crates/qso/src/dialogue.rs; crates/qso/src/fox_code.rs; "
                + "crates/qso/src/fox_verification_link.rs; crates/qso/src/limits.rs; "
                + "crates/qso/src/messages.rs; crates/qso/src/operating_system.rs; "
                + "crates/qso/src/part.rs; crates/qso/src/port.rs; "
                + "crates/qso/src/ranked_list.rs; crates/qso/src/reading.rs; "
                + "crates/qso/src/record.rs; crates/qso/src/seams.rs; "
                + "crates/qso/src/tx_offset_choice.rs; crates/qso/src/unlogged.rs; "
                + "crates/qso/src/utc.rs";
        }
        port settingsPort : ~SettingsPort;
        port startPort : ~StartPort;
        port decodedMessagePort : ~DecodedMessagePort;
        port messageToSendPort : MessageToSendPort;
        port completedQSOPort : CompletedQSOPort;
        port foxVerificationPort : FoxVerificationPort;
        port qsoReceivePort : ~QSOReceivePort;
        port haltQSOPort : ~HaltQSOPort;
        port freeSlotMovePort : ~FreeSlotMovePort;
        port shackTimePort : ~ShackTimePort;
        port rankedListPort : ~RankedListPort;
        port journalPort : QSOJournalPort {
            @BuildStatus { build = BuildProgress::built; }
        }

        attribute selectedStrategy : OperatingStrategy;
        attribute receiveReady : Boolean;
        attribute autoOn : Boolean {
            @BuildStatus { build = BuildProgress::planned; }
        }
        attribute pskSpotsInUse : Boolean;
        attribute heardBy : String[0..*];
        attribute sendingPSKSpots : String[0..*];
        attribute operatingMode : OperatingMode;
        attribute stationLetter : String;
        bind completedQSOPort.stationLetter = stationLetter;
        attribute txPower : String[0..1];
        attribute propagationMode : String[0..1];
        attribute ownParity : PeriodParity;
        bind messageToSendPort.ownParity = ownParity;
        attribute lastTransmissionStartMs : Integer[0..1];
        attribute previousRr73Ms : Integer[0..1];
        attribute foxVerifiedMinuteMs : Integer[0..1];
        attribute aPrioriContext : APrioriContext;
        bind qsoReceivePort.aPrioriContext = aPrioriContext;
        attribute qsoInProgress : Boolean {
            doc /* The QSO calls CQ or works a station. A waiting answer alone leaves this
                   false ('CL-010-42'). */
        }
        attribute answerWaiting : Boolean {
            doc /* An answer to a repeat waits for its transmission ('CL-010-42'). */
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute callsCQ : Boolean {
            doc /* The QSO calls CQ ('CL-011-04'). */
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute txOffsetKept : Boolean {
            doc /* The QSO keeps the Tx offset where Tx=Rx put it ('CL-010-53'). */
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute qsoCounts : QSOCounts[0..1] {
            doc /* What is counted for the QSO with a station ('CL-010-44'); absent without one. The
                   QSO owns it. */
        }
        attribute leaveCount : LeaveCount[0..1] {
            doc /* How far the QSO with a station is from being given up ('CL-010-46'); absent
                   without one and under hound. The QSO owns it. */
        }
        attribute left : Leaving[0..1] {
            doc /* The station given up last and the reason ('CL-010-46'). */
        }
        bind startPort.qsoActive = qsoInProgress;
        bind startPort.answerWaiting = answerWaiting;
        bind startPort.txOffsetKept = txOffsetKept;
        bind startPort.otherCallsign = aPrioriContext.otherCallsign;
        bind startPort.qsoExchangeRcvd = qsoExchangeRcvd;
        bind startPort.qsoCounts = qsoCounts;

        ref part otherStation : OtherStation[0..1];
        attribute qsoExchangeSent : QSOExchange[0..1];
        attribute qsoExchangeRcvd : QSOExchange[0..1];
        attribute messageToSend : String[0..1];
        attribute nextMessage : String[0..1] {
            doc /* The message the QSO will send next, for the controls and the station status:
                   present also while endPending is true, else equal to messageToSend. */
            @BuildStatus { build = BuildProgress::built; }
        }
        bind haltQSOPort.messageToSend = nextMessage;
        bind haltQSOPort.otherCallsign = aPrioriContext.otherCallsign;
        bind haltQSOPort.busyWith = busyWith;
        bind haltQSOPort.callsCQ = callsCQ;
        bind haltQSOPort.houndLimitReached = houndLimitReached;
        bind haltQSOPort.leaveCount = leaveCount;
        bind haltQSOPort.left = left;
        bind messageToSendPort.messageToSend = messageToSend;
        attribute endPending : Boolean {
            @BuildStatus { build = BuildProgress::built; }
        }
        bind messageToSendPort.endPending = endPending;
        bind messageToSendPort.otherCallsign = aPrioriContext.otherCallsign;
        attribute houndLimitReached : Boolean {
            doc /* A Hound's limit has halted the sending ('CL-111-10'). The QSO owns it. */
        }
        attribute activityInForce : Activity;
        attribute qsoExchange : String[0..1] {
            doc /* The station's QSO exchange for fieldDay or rtty, absent until set. */
        }
        attribute busyWith : String[0..1];
        attribute keptCallsigns : KeptCallsign[0..*] {
            doc /* The callsigns the QSO gives ranking ('CL-010-34', 'CL-010-42'). */
        }
        attribute foxVerificationResult : FoxVerificationResult[0..*] ordered;
        attribute houndVerified : Boolean;

        enum def Activity {
            enum none {
                doc /* No special activity. */
            }
            enum naVHF {
                doc /* The NA VHF contest. */
            }
            enum euVHF {
                doc /* The EU VHF contest. */
            }
            enum wwDigi {
                doc /* The WW Digi contest. */
            }
            enum arrlDigi {
                doc /* The ARRL Digi contest. */
            }
            enum fieldDay {
                doc /* ARRL Field Day. */
            }
            enum rtty {
                doc /* The RTTY Roundup. */
            }
            enum hound {
                doc /* The Hound of WSJT-X's Fox/Hound operation. */
            }
        }

        enum def FoxCheckResult {
            doc /* What the Fox verifier said of a Fox's code. */
            enum verified;
            enum invalid;
        }

        attribute def FoxVerificationResult {
            doc /* What the Fox verifier said of a Fox's code, and of which Fox and message
                   ('CL-024-07'). */
            attribute result : FoxCheckResult;
            attribute foxCallsign : String;
            attribute periodStartMs : Integer;
            attribute offsetHz : Integer;
        }
    }

    attribute def KeptCallsign {
        doc /* Another station whose unlogged QSO can go on, or the station logged last; each
               callsign once. */
        attribute callsign : String;
        attribute wasLogged : Boolean {
            doc /* He is the station logged last ('CL-010-42'); else his QSO ended unlogged and can
                   go on ('CL-010-34'). */
        }
        attribute answers : Integer[0..1] {
            doc /* The answer count for his repeats ('CL-010-42'); absent while wasLogged is
                   false. */
        }
        attribute gridLocator : String[0..1] {
            doc /* That of his StationLoggedLast; absent while wasLogged is false. */
            @BuildStatus { build = BuildProgress::built; }
        }
    }

    port def StartPort {
        doc /* Written from the side of a part that gives the QSO its starts: the start goes out;
               whether the QSO is active, whether an answer to a repeat waits, whether the
               operator's Tx offset is kept, its other station, his QSO exchange, the counts of
               the QSO, the refusal of a start and the QSO's end come back. The QSO uses the
               conjugate. */
        out item callStation : CallStation {
            doc /* Call this station. */
        }
        out item startCQ : StartCQ;
        in attribute qsoActive : Boolean;
        in attribute answerWaiting : Boolean {
            doc /* The shack's own one answer to a repeat of the station logged last waits for its
                   transmission ('CL-010-42'). */
            @BuildStatus { build = BuildProgress::built; }
        }
        in attribute txOffsetKept : Boolean {
            @BuildStatus { build = BuildProgress::built; }
        }
        in attribute otherCallsign : String[0..1];
        in attribute qsoExchangeRcvd : QSOExchange[0..1];
        in attribute qsoCounts : QSOCounts[0..1];
        in item startRefused : StartRefused {
            doc /* The start just given began nothing. */
        }
        in item qsoEnded : QSOEnded {
            doc /* The QSO ended. */
        }
    }

    item def CallStation {
        doc /* Start: call the station of a received message. */
        ref item receivedMessage : DecodedMessage;
    }

    item def StartCQ {
        doc /* Start: call CQ. */
    }

    item def StartRefused {
        doc /* The reason a QSO start was refused ('CL-111-02'). */
        attribute reason : StartRefusal;
    }

    enum def StartRefusal {
        doc /* Reasons for refusing a QSO start, in order of precedence ('CL-111-02'). */
        enum receiveNotReady {
            doc /* Of a CallStation alone. */
        }
        enum sliceNotLive;
        enum callsignOrGridUnusable;
        enum houndCallsNoCQ;
        enum stationNotCallable;
        enum alreadyLogged;
        enum noQSOExchange;
        enum contestSerialTooHigh {
            doc /* The required contest serial exceeds the capacity of a message, even if the
                   first message omits it. */
        }
        enum callsignsNotSendable {
            doc /* The messages cannot be made for these callsigns or, for a CQ, for an
                   answering station. */
        }
    }

    item def QSOEnded {
        doc /* The QSO or the CQ ended, and how ('CL-011-04'). A start in place of an active QSO
               gives none ('CL-111-02'). */
        attribute howEnded : QSOEnd;
        attribute periodStartMs : Integer[0..1] {
            doc /* The start of the period of the list, the message or the own transmission that
                   ended it; absent where none of these did. */
        }
    }

    enum def QSOEnd {
        doc /* How a QSO or a CQ ended ('CL-011-04'). */
        enum logged;
        enum givenUp;
        enum cqCallsMade {
            doc /* The CQ has made its number of calls ('CL-010-41'). */
        }
        enum halted {
            doc /* Every other end. */
        }
    }

    port def QSOJournalPort {
        doc /* Written from the QSO's side: each end of a QSO or a CQ and each call to a station
               that answers a CQ go out, for the journal ('CL-010-50'). The shack uses the
               conjugate. */
        @BuildStatus { build = BuildProgress::built; }
        out item qsoFinished : QSOFinished;
        out item cqAnswered : CQAnswered {
            @BuildStatus { build = BuildProgress::planned; }
        }
    }

    item def CQAnswered {
        doc /* The QSO called a station that answers a CQ ('CL-010-54'). */
        @BuildStatus { build = BuildProgress::planned; }
        attribute otherCallsign : String;
        attribute startRefusal : StartRefusal[0..1] {
            doc /* Absent for an accepted call. */
        }
        attribute answersRepeat : Boolean {
            doc /* The call answered a repeat without opening a QSO ('CL-010-42'). */
        }
    }

    item def QSOFinished {
        doc /* A QSO or a CQ has ended: what ended it, and whether it was handed to the shack
               log. */
        @BuildStatus { build = BuildProgress::built; }
        attribute otherCallsign : String[0..1] {
            doc /* Absent for a CQ. */
        }
        attribute endCause : QSOEndCause;
        attribute leaveReason : LeaveReason[0..1] {
            doc /* Present with givenUp alone. */
        }
        attribute logHandover : LogHandover[0..1] {
            doc /* Absent for a CQ. */
        }
    }

    enum def QSOEndCause {
        doc /* What ended a QSO or a CQ ('CL-011-04', 'CL-010-41'). */
        @BuildStatus { build = BuildProgress::built; }
        enum completed {
            doc /* A message sent or received completed it. */
        }
        enum givenUp;
        enum cqCallsMade;
        enum haltQSOGiven {
            doc /* By the operator's Halt QSO or by a halt of the station; which one, ActDone or
                   StationHalted says ('CL-081-02'). */
        }
        enum receiveNotReady;
        enum houndLimit;
        enum activityChanged {
            doc /* The special activity became hound during a CQ. */
        }
        enum newStart {
            doc /* A start took its place ('CL-111-02'). */
        }
        enum cqAnswered {
            doc /* The call to a station that answers the CQ took its place ('CL-010-54'). */
            @BuildStatus { build = BuildProgress::planned; }
        }
    }

    enum def LogHandover {
        doc /* Whether an ended QSO was handed to the shack log ('CL-085-02'). */
        @BuildStatus { build = BuildProgress::built; }
        enum handedOver;
        enum loggedAlready {
            doc /* It completed with the station logged last; the controls got QSOInLogAlready in
                   place of the CompletedQSO. */
        }
        enum notCompleted;
    }

    attribute def QSOCounts {
        doc /* What is counted for a QSO with a station ('CL-010-44', 'CL-010-45'). */
        @BuildStatus { build = BuildProgress::built; }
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
            doc /* The change points counted under LeaveMode::contest. */
        }
    }

    attribute def Leaving {
        doc /* A station that was given up, with the reason. */
        attribute otherCallsign : String;
        attribute leaveReason : LeaveReason;
    }

    enum def LeaveReason {
        doc /* Why a station was given up ('CL-010-45'). */
        enum repetitions {
            doc /* His unanswered calls. */
        }
        enum txChangesUsed {
            doc /* The change points used up ('CL-010-45'). */
        }
        enum worksAnother {
            doc /* He began with another station. */
            @BuildStatus { build = BuildProgress::built; }
        }
    }

    attribute def LeaveCount {
        doc /* What remains by 'CL-010-46', in unanswered calls or in change points, and whether
               the station stays. */
        attribute remaining : Integer;
        attribute staying : Boolean;
    }

    port def MessageToSendPort {
        doc /* Written from the QSO's side: the message to send, endPending, the other station, the
               own parity the message goes in and requests for a new Tx offset go out; the Tx
               offset and the start of each transmission come back. messageToSend, endPending and
               otherCallsign reach transmit as one change. Transmit uses the conjugate. */
        out attribute messageToSend : String[0..1];
        out attribute endPending : Boolean {
            doc /* The QSO waits for the other station's period to say whether it ends, by
                   completion or by giving him up; messageToSend is absent meanwhile
                   ('CL-010-03'). */
            @BuildStatus { build = BuildProgress::built; }
        }
        out attribute otherCallsign : String[0..1];
        out attribute ownParity : PeriodParity;
        out item setTxOffset : SetTxOffset {
            doc /* A request of the QSO for a new Tx offset. */
        }
        in attribute txOffset : FrequencyValue;
        in item transmissionStarted : TransmissionStarted {
            doc /* A transmission of the message to send started. */
        }
    }

    item def TransmissionStarted {
        doc /* The start of a transmission, with the message as it goes on the air. */
        item sentMessage : Message;
    }

    enum def PeriodParity {
        doc /* Whether a period is even or odd: even when its start divided by its length is even.
               Two stations in a QSO transmit in opposite ones. */
        enum even;
        enum odd;
    }

    calc def TxOffsetChoice {
        doc /* The Tx offset the choice takes from the free slots, by 'CL-010-47', for a call, a CQ,
               a move, a call from a CQ or Free ('CL-010-35'); none for a move with no candidate
               left, and none for Free with no free slot left. */
        in freeSlotStatus : FreeSlotStatus[0..1];
        in operatingMode : OperatingMode;
        in txOffset : FrequencyValue;
        in otherSignalsHz : Integer[0..*] {
            doc /* The signals of the other station, as the rule that takes the choice names them,
                   'CL-010-11' for a start with a station, 'CL-010-35' for Free; none: no clearance
                   kept. */
        }
        in purpose : ChoicePurpose;
        in limits : FreeSlotChoiceLimits;
        return : TxChoice[0..1];
    }

    enum def ChoicePurpose {
        doc /* What a Tx offset is chosen for. */
        enum forCall;
        enum forCQ;
        enum forMove;
        enum forCallFromCQ;
        enum forFreeSlot {
            doc /* The move at Free ('CL-010-35'). */
            @BuildStatus { build = BuildProgress::built; }
        }
    }

    attribute def TxChoice {
        doc /* A Tx offset chosen and the level of its offset; the level absent for a choice by
               nearness. */
        attribute txOffsetHz : Integer;
        attribute levelDb : Integer[0..1];
    }

    attribute def FreeSlotChoiceLimits {
        doc /* The clearance between the edges of two signals ('CL-010-47'). */
        attribute clearanceHz : Integer = 50;
    }

    port def CompletedQSOPort {
        doc /* Written from the QSO's side: the completed QSO, the letter of its station and each
               contest serial as it goes on the air go out, the contest serial next and the station
               logged last come in. The shack log uses the conjugate. */
        out item completedQSO : CompletedQSO;
        out item contestSerialSent : ContestSerialSent;
        out attribute stationLetter : String;
        in attribute nextContestSerial : Integer;
        in attribute stationLoggedLast : StationLoggedLast[0..1] {
            @BuildStatus { build = BuildProgress::built; }
        }
    }

    item def ContestSerialSent {
        doc /* A message that carries this contest serial is on the air for the first time
               ('CL-010-12'). */
        attribute serial : Integer;
    }

    item def CompletedQSO {
        doc /* ADIF fields for the shack log ('CL-085-02'). The identity is a lower-case UUID
               of version 4. FT4 uses MFSK with submode FT4.
               Times are UTC to the second. The first Tx2 or Tx3 sets the start to its period
               for Tx2 or the preceding period for Tx3. Without either, the first transmission
               or, failing that, the QSO start counts. The end is completion or the start if later. */
        attribute 'app_wsjtrust_contact_id' : String;
        attribute call : String;
        attribute gridsquare : String[0..1];
        attribute mode : String;
        attribute submode : String[0..1];
        attribute 'rst_sent' : String[0..1];
        attribute 'rst_rcvd' : String[0..1];
        attribute 'qso_date' : String;
        attribute 'time_on' : String;
        attribute 'qso_date_off' : String;
        attribute 'time_off' : String;
        attribute band : String[0..1];
        attribute freq : String[0..1] {
            doc /* Dial frequency plus Tx offset in MHz. The band is that of the dial frequency
                   where known. Both values are absent without a dial frequency. */
        }
        attribute 'station_callsign' : String;
        attribute 'my_gridsquare' : String[0..1];
        attribute 'tx_pwr' : String[0..1];
        attribute 'comment' : String[0..1];
        attribute operator : String[0..1];
        attribute 'prop_mode' : String[0..1];
        attribute stx : String[0..1];
        attribute 'stx_string' : String[0..1];
        attribute srx : String[0..1];
        attribute 'srx_string' : String[0..1];
        attribute 'contest_id' : String[0..1] {
            doc /* The selected contest's adifContestId or, without one, its id. Without a
                   selected contest, ARRL-FIELD-DAY for fieldDay and absent otherwise. */
        }
        attribute 'class' : String[0..1];
        attribute 'arrl_sect' : String[0..1];
        attribute 'state' : String[0..1];
    }

    port def FoxVerificationPort {
        doc /* Written from the QSO's side: the query goes out, the answer comes back. The Fox
               verifier uses the conjugate. */
        out item query : FoxVerificationQuery {
            doc /* A query whether a Fox is genuine, with the code it sent; in an answer, the query
                   it answers. */
        }
        in item answer : FoxVerificationAnswer {
            doc /* The Fox verifier's answer to a query. */
        }
    }

    item def FoxVerificationQuery {
        doc /* A request for one Fox, the UTC period start and the six digits of its code. */
        attribute foxCallsign : String;
        attribute periodStartUTC : String;
        attribute code : String;
    }

    item def FoxVerificationAnswer {
        doc /* The HTTP status and the first 1024 bytes of the body for this query. */
        ref item query : FoxVerificationQuery;
        attribute status : Integer;
        attribute body : String;
    }

    port def HaltQSOPort {
        doc /* Written from the controls' side: the halt and Tx=Rx go out; the QSO's nextMessage as
               messageToSend, whether the QSO calls CQ, whether a Hound's limit has halted the
               sending, the other station, whom he is busy with, how far the QSO is from being
               given up, the station given up last and each QSO completed with the station logged
               last come in. The QSO uses the conjugate. */
        out item haltQSO : HaltQSO;
        out item moveToRxOffset : MoveToRxOffset {
            @BuildStatus { build = BuildProgress::built; }
        }
        in attribute messageToSend : String[0..1];
        in attribute callsCQ : Boolean {
            @BuildStatus { build = BuildProgress::built; }
        }
        in attribute otherCallsign : String[0..1];
        in attribute busyWith : String[0..1];
        in attribute houndLimitReached : Boolean;
        in attribute leaveCount : LeaveCount[0..1];
        in attribute left : Leaving[0..1];
        in item qsoInLogAlready : QSOInLogAlready {
            @BuildStatus { build = BuildProgress::built; }
        }
    }

    item def HaltQSO;

    item def QSOInLogAlready {
        doc /* A QSO completed with the station logged last, which gave the shack log no
               CompletedQSO ('CL-085-02'). */
        @BuildStatus { build = BuildProgress::built; }
        attribute otherCallsign : String;
    }

    port def FreeSlotMovePort {
        doc /* Written from the waterfall's side: Free goes out, and NoFreeSlot comes back. The QSO
               uses the conjugate; without a NoFreeSlot it has asked transmit ('CL-010-35'). */
        @BuildStatus { build = BuildProgress::built; }
        out item moveToFreeSlot : MoveToFreeSlot;
        in item noFreeSlot : NoFreeSlot;
    }

    item def MoveToFreeSlot {
        doc /* Free: the QSO is to move the Tx offset to the quietest free slot ('CL-010-35'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    item def MoveToRxOffset {
        doc /* Tx=Rx: the QSO is to put the Tx offset on the Rx offset ('CL-010-53'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    item def NoFreeSlot {
        doc /* A MoveToFreeSlot refused: there is no free slot to move to, and nothing moved. */
        @BuildStatus { build = BuildProgress::built; }
        ref item moveToFreeSlot : MoveToFreeSlot;
    }

    attribute def QSOExchange {
        attribute exchangeKind : QSOExchangeKind;
        attribute textValue : String[0..1];
        attribute numericValue : Integer[0..1];
        assert constraint exchangeRange {
            (exchangeKind != QSOExchangeKind::report or numericValue == null
                or (numericValue >= -50 and numericValue <= 231))
            and (exchangeKind != QSOExchangeKind::serial or numericValue == null
                or (numericValue >= 1 and numericValue <= 7999))
        }
    }

    enum def QSOExchangeKind {
        doc /* A grid locator, roger word, signoff or state or province uses textValue.
               A report or serial uses numericValue. A contest QSO exchange can also carry
               its full text. Blank has neither value. RR73 is a roger word ('CL-007-09'). */
        enum blank;
        enum grid;
        enum report;
        enum rogerOr73;
        enum stateOrProvince;
        enum serial;
    }

    connection def FoxVerificationLink :> HTTP {
        doc /* A QSO's query whether a Fox's code is genuine, and the Fox verifier's answer,
               carried by HTTP to the address the settings give, with TLS for an https address
               ('CL-024-07'). */
        end qso : FoxVerificationPort :>> shackSide;
        end foxVerifier : ~FoxVerificationPort :>> farSide;
    }
}
