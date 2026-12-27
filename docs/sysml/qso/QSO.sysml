package WsjtRustQSO {
    doc /* The QSO of a station, how it is told whom to call, and what it gives and takes. */
    private import ScalarValues::String;
    private import ScalarValues::Integer;
    private import ScalarValues::Boolean;
    private import SequenceFunctions::notEmpty;
    private import WstxMarks::*;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustCarriers::HTTP;
    private import WsjtRustBandPicture::Message;
    private import WsjtRustBandPicture::DecodedMessage;
    private import WsjtRustBandPicture::OtherStation;
    private import WsjtRustBandPicture::DecodedMessagePort;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustReceive::QSOReceivePort;
    private import WsjtRustReceive::SetRxOffset;
    private import WsjtRustReceive::APrioriContext;
    private import WsjtRustReceive::PeriodDecoded;
    private import WsjtRustReceive::FreeSlotStatus;
    private import WsjtRustTransmit::SetTxOffset;
    private import WsjtRustShackTime::ShackTimePort;
    private import ISQ::FrequencyValue;

    part def QSO {
        @ImplementedIn {
            module = "crates/qso/src/lib.rs; crates/qso/src/active.rs; "
                + "crates/qso/src/dialogue.rs; crates/qso/src/fox_code.rs; "
                + "crates/qso/src/fox_verification_link.rs; crates/qso/src/limits.rs; "
                + "crates/qso/src/messages.rs; crates/qso/src/operating_system.rs; "
                + "crates/qso/src/part.rs; crates/qso/src/port.rs; crates/qso/src/reading.rs; "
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
        attribute autoOn : Boolean;
        bind startPort.qsoActive = aPrioriContext.qsoActive;
        bind startPort.otherCallsign = aPrioriContext.otherCallsign;
        bind startPort.messageToSend = messageToSend;
        bind startPort.busyWith = busyWith;
        bind startPort.qsoExchangeRcvd = qsoExchangeRcvd;
        bind startPort.endSentAgain = endSentAgain;

        ref part otherStation : OtherStation[0..1];
        attribute qsoExchangeSent : QSOExchange[0..1];
        attribute qsoExchangeRcvd : QSOExchange[0..1];
        attribute messageToSend : String[0..1];
        bind haltQSOPort.messageToSend = messageToSend;
        bind haltQSOPort.otherCallsign = aPrioriContext.otherCallsign;
        bind haltQSOPort.busyWith = busyWith;
        bind haltQSOPort.houndLimitReached = houndLimitReached;
        bind messageToSendPort.messageToSend = messageToSend;
        bind messageToSendPort.otherCallsign = aPrioriContext.otherCallsign;
        attribute houndLimitReached : Boolean {
            doc /* A Hound's limit has halted the sending ('CL-111-10'). The QSO owns it. */
        }
        attribute tx4Sent : Boolean {
            doc /* A Tx4 of the QSO has gone on the air: its TransmissionStarted came
                   ('CL-010-02'). The QSO owns it. */
        }

        attribute activityInForce : Activity;
        attribute qsoExchange : String[0..1] {
            doc /* The QSO exchange the operator writes for fieldDay and rtty, one or two words;
                   absent until written. The station owns it; its QSO is bound to it; the controls
                   read it and ask for another with the special activity. In a SetSpecialActivity,
                   the one asked for. */
        }
        attribute tx1Skip : Boolean;
        attribute tx4Form : Tx4Form;
        attribute dialogue : DialogueEntry[0..*] ordered;
        attribute started : Boolean {
            doc /* The QSO is started: its dialogue holds an entry of the other station and one of
                   an own transmission ('CL-050-06'). The QSO owns it. */
        }
        attribute busyWith : String[0..1];
        attribute keptCallsigns : KeptCallsign[0..*] {
            doc /* The other stations whose kept unlogged QSO would go on at a start now
                   ('CL-010-34'), or the end of whose logged QSO a start would send again now
                   ('CL-010-42'). The QSO owns it; ranking is bound to it. */
        }
        attribute endSentAgain : Boolean {
            doc /* What is active is no new QSO but the end of a logged one sent again
                   ('CL-010-42'). The QSO owns it. */
        }
        attribute foxVerificationResult : FoxVerificationResult[0..*] ordered;
        attribute houndVerified : Boolean;
        attribute signalReportRange : SignalReportRange;
        attribute dialogueLimits : DialogueLimits;
        attribute busyOtherStationLimits : BusyOtherStationLimits;
        attribute tuWindow : TUWindow;
        attribute unloggedQSOLimits : UnloggedQSOLimits;
        attribute houndLimits : HoundLimits;
        attribute foxVerificationLimits : FoxVerificationLimits;

        enum def Activity {
            @DiffersFromSource {
                what = "WSJT-X also has Fox and Q65 pileup; the station has neither: it never "
                    + "operates as a Fox, and Q65 is no OperatingMode of it ('CL-024-06').";
            }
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

        enum def Tx4Form {
            doc /* The text of Tx4. */
            enum rrr;
            enum rr73;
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

        attribute def DialogueEntry {
            doc /* One message of the dialogue. */
            attribute transmitted : Boolean {
                doc /* Transmitted by the station, else received. */
            }
            attribute text : String;
            attribute snrDb : Integer[0..1];
            attribute periodStartMs : Integer;
            attribute count : Integer;
        }

        attribute def SignalReportRange {
            doc /* The range of a signal report: from minimumDb to maximumDb, written with its sign
                   and two digits (-05, +03, +00). */
            attribute minimumDb : Integer = -50;
            attribute maximumDb : Integer = 49;
        }

        attribute def DialogueLimits {
            doc /* The bound of the entries of the dialogue. */
            attribute maxEntries : Integer = 16;
        }

        attribute def BusyOtherStationLimits {
            doc /* How near to his last decoded message a free text must be to count as the other
                   station's. */
            attribute freeTextHz : Integer = 10;
        }

        attribute def TUWindow {
            doc /* The times within which a message to the next other station begins with the thanks
                   to the previous one, "TU; ". */
            attribute lastTransmissionS : Integer = 15;
            attribute lastRr73S : Integer = 3;
        }

        attribute def UnloggedQSOLimits {
            doc /* How long after its end a QSO that ended unlogged can go on ('CL-010-34'), and the
                   end of a logged one can be sent again ('CL-010-42'). */
            attribute keptMinutes : Integer = 30;
        }

        attribute def HoundLimits {
            doc /* The limits at which a Hound's sending halts. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: the Hound's reply timeout and its "
                    + "calling limit";
            }
            attribute callingMs : Integer = 300000;
            attribute replyPeriods : Integer = 11;
        }

        attribute def FoxVerificationLimits {
            doc /* The bound of a query to the Fox verifier. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: FOXVERIFIER_DEFAULT_TIMEOUT_MSEC of "
                    + "Network/FoxVerifier.hpp";
            }
            attribute answerMaxMs : Integer = 5000;
        }

        item def SignoffReceived :> Message {
            doc /* A message of the QSO's other station to the station's callsign that carries 73.
                   */
        }

        exhibit state life {
            doc /* The transitions by the counted messages of one period of the other station are
                   taken together, as 'CL-010-02' says. */
            entry; then starting;
            state starting {
                doc /* No QSO is active; the next start begins one ('CL-111-02'), lets an earlier
                       one go on ('CL-010-34') or sends the end of a logged one again
                       ('CL-010-42'), with Auto on or off. */
            }
            state active {
                state calling;
                state replying;
                state signalReport;
                state rogerSignalReport;
                state rogers;
                state signoff;
            }
            state logged {
                entry send new QSOEnded(wasLogged = true) via startPort;
            }
            state halted {
                entry send new QSOEnded(wasLogged = false) via startPort;
            }

            transition nextAfterLogged first logged then starting;
            transition nextAfterHalted first halted then starting;

            transition cqStarted first starting accept cq : StartCQ via startPort
                if StartBegins(cq) then active.calling;
            transition stationCalled first starting accept cs : CallStation via startPort
                if StartBegins(cs) and not tx1Skip
                    and not (cs.receivedMessage istype SignalReportReceived)
                    and (activityInForce == Activity::hound
                        or not (cs.receivedMessage istype GridReceived
                            or cs.receivedMessage istype RogerSignalReportReceived
                            or cs.receivedMessage istype RogersReceived
                            or cs.receivedMessage istype SignoffReceived))
                do send new SetRxOffset() via qsoReceivePort then active.replying;
            transition stationCalledSkippingTx1 first starting accept cs : CallStation via startPort
                if StartBegins(cs) and tx1Skip and not (cs.receivedMessage istype GridReceived
                    or cs.receivedMessage istype SignalReportReceived
                    or cs.receivedMessage istype RogerSignalReportReceived
                    or cs.receivedMessage istype RogersReceived
                    or cs.receivedMessage istype SignoffReceived)
                do send new SetRxOffset() via qsoReceivePort then active.signalReport;
            transition stationCalledWithGrid first starting accept cs : CallStation via startPort
                if StartBegins(cs) and activityInForce != Activity::hound
                    and cs.receivedMessage istype GridReceived
                do send new SetRxOffset() via qsoReceivePort then active.signalReport;
            transition stationCalledWithReport first starting accept cs : CallStation via startPort
                if StartBegins(cs) and cs.receivedMessage istype SignalReportReceived
                do send new SetRxOffset() via qsoReceivePort then active.rogerSignalReport;
            transition stationCalledWithRogerReport first starting accept cs : CallStation
                via startPort
                if StartBegins(cs) and activityInForce != Activity::hound
                    and cs.receivedMessage istype RogerSignalReportReceived
                do send new SetRxOffset() via qsoReceivePort then active.rogers;
            transition stationCalledWithRogers first starting accept cs : CallStation via startPort
                if StartBegins(cs) and activityInForce != Activity::hound
                    and (cs.receivedMessage istype RogersReceived
                        or cs.receivedMessage istype SignoffReceived)
                do send new SetRxOffset() via qsoReceivePort then active.signoff;

            transition cqInPlace first active accept cq : StartCQ via startPort
                if StartBegins(cq) and notEmpty(otherStation) then active.calling;
            transition callInPlace first active accept cs : CallStation via startPort
                if StartBegins(cs) and not tx1Skip
                    and not (cs.receivedMessage istype SignalReportReceived)
                    and (activityInForce == Activity::hound
                        or not (cs.receivedMessage istype GridReceived
                            or cs.receivedMessage istype RogerSignalReportReceived
                            or cs.receivedMessage istype RogersReceived
                            or cs.receivedMessage istype SignoffReceived))
                do send new SetRxOffset() via qsoReceivePort then active.replying;
            transition callInPlaceSkippingTx1 first active accept cs : CallStation via startPort
                if StartBegins(cs) and tx1Skip and not (cs.receivedMessage istype GridReceived
                    or cs.receivedMessage istype SignalReportReceived
                    or cs.receivedMessage istype RogerSignalReportReceived
                    or cs.receivedMessage istype RogersReceived
                    or cs.receivedMessage istype SignoffReceived)
                do send new SetRxOffset() via qsoReceivePort then active.signalReport;
            transition callInPlaceWithGrid first active accept cs : CallStation via startPort
                if StartBegins(cs) and activityInForce != Activity::hound
                    and cs.receivedMessage istype GridReceived
                do send new SetRxOffset() via qsoReceivePort then active.signalReport;
            transition callInPlaceWithReport first active accept cs : CallStation via startPort
                if StartBegins(cs) and cs.receivedMessage istype SignalReportReceived
                do send new SetRxOffset() via qsoReceivePort then active.rogerSignalReport;
            transition callInPlaceWithRogerReport first active accept cs : CallStation
                via startPort
                if StartBegins(cs) and activityInForce != Activity::hound
                    and cs.receivedMessage istype RogerSignalReportReceived
                do send new SetRxOffset() via qsoReceivePort then active.rogers;
            transition callInPlaceWithRogers first active accept cs : CallStation via startPort
                if StartBegins(cs) and activityInForce != Activity::hound
                    and (cs.receivedMessage istype RogersReceived
                        or cs.receivedMessage istype SignoffReceived)
                do send new SetRxOffset() via qsoReceivePort then active.signoff;

            transition cqEndedByHound first active.calling
                accept when activityInForce == Activity::hound then halted;
            transition houndInSignalReport first active.signalReport
                accept when activityInForce == Activity::hound then active.replying;
            transition houndInRogers first active.rogers
                accept when activityInForce == Activity::hound
                if not endSentAgain then active.replying;
            transition houndInSignoff first active.signoff
                accept when activityInForce == Activity::hound
                if not endSentAgain then active.replying;
            transition endSentAgainEndedByHound first active
                accept when activityInForce == Activity::hound
                if endSentAgain then halted;

            transition gridInReplying first active.replying accept GridReceived
                via decodedMessagePort
                if activityInForce != Activity::hound then active.signalReport;
            transition reportReceived first active.replying accept SignalReportReceived
                via decodedMessagePort then active.rogerSignalReport;
            transition rogerReportInReplying first active.replying
                accept RogerSignalReportReceived via decodedMessagePort
                if activityInForce != Activity::hound then active.rogers;
            transition rogersInReplying first active.replying accept RogersReceived
                via decodedMessagePort
                if activityInForce != Activity::hound then active.signoff;
            transition foxRogersInReplying first active.replying
                accept received : RogersReceived via decodedMessagePort
                if activityInForce == Activity::hound and CarriesRR73(received)
                do send new CompletedQSO() via completedQSOPort then logged;
            transition signoffInReplying first active.replying
                accept received : SignoffReceived via decodedMessagePort
                if activityInForce != Activity::hound and EarlierQSOGoesOn(received)
                then active.signoff;

            transition reportInSignalReport first active.signalReport
                accept SignalReportReceived via decodedMessagePort then active.rogerSignalReport;
            transition rogerReportReceived first active.signalReport
                accept RogerSignalReportReceived via decodedMessagePort then active.rogers;
            transition rogersInSignalReport first active.signalReport accept RogersReceived
                via decodedMessagePort then active.signoff;
            transition signoffInSignalReport first active.signalReport
                accept received : SignoffReceived via decodedMessagePort
                if EarlierQSOGoesOn(received) then active.signoff;

            transition gridInRogerSignalReport first active.rogerSignalReport
                accept GridReceived via decodedMessagePort
                if activityInForce != Activity::hound then active.signalReport;
            transition rogerReportInRogerSignalReport first active.rogerSignalReport
                accept RogerSignalReportReceived via decodedMessagePort
                if activityInForce != Activity::hound then active.rogers;
            transition rogersReceived first active.rogerSignalReport accept RogersReceived
                via decodedMessagePort
                if activityInForce != Activity::hound then active.signoff;
            transition foxRogersReceived first active.rogerSignalReport
                accept received : RogersReceived via decodedMessagePort
                if activityInForce == Activity::hound and CarriesRR73(received)
                do send new CompletedQSO() via completedQSOPort then logged;
            transition signoffInRogerSignalReport first active.rogerSignalReport
                accept SignoffReceived via decodedMessagePort
                if activityInForce != Activity::hound then active.signoff;

            transition gridInRogers first active.rogers accept GridReceived via decodedMessagePort
                if not endSentAgain then active.signalReport;
            transition reportInRogers first active.rogers accept SignalReportReceived
                via decodedMessagePort
                if not endSentAgain then active.rogerSignalReport;
            transition rogersInRogers first active.rogers accept RogersReceived
                via decodedMessagePort then active.signoff;
            transition loggedAtSignoffReceived first active.rogers accept SignoffReceived
                via decodedMessagePort
                if tx4Sent and not endSentAgain
                do send new CompletedQSO() via completedQSOPort then logged;
            transition signoffInRogers first active.rogers accept SignoffReceived
                via decodedMessagePort
                if not tx4Sent and not endSentAgain then active.signoff;

            transition gridInSignoff first active.signoff accept GridReceived via decodedMessagePort
                if not endSentAgain then active.signalReport;
            transition reportInSignoff first active.signoff accept SignalReportReceived
                via decodedMessagePort
                if not endSentAgain then active.rogerSignalReport;
            transition rogerReportInSignoff first active.signoff
                accept RogerSignalReportReceived via decodedMessagePort then active.rogers;

            transition loggedAfterRogers first active.rogers accept TransmissionStarted
                via messageToSendPort
                if tx4Form == Tx4Form::rr73 and not endSentAgain
                do send new CompletedQSO() via completedQSOPort then logged;
            transition loggedAfterSignoff first active.signoff accept TransmissionStarted
                via messageToSendPort
                if not endSentAgain
                do send new CompletedQSO() via completedQSOPort then logged;
            transition endNoLongerAsked first active accept ended : PeriodDecoded
                via decodedMessagePort
                if endSentAgain and BringsNoRepeat(ended) then logged;

            transition qsoHalted first active accept HaltQSO via haltQSOPort then halted;
            transition haltedBySelector first active accept HaltQSO via startPort then halted;
        }
    }

    attribute def KeptCallsign {
        doc /* An other station with whom the QSO can still go on or send the end again, and which
               of the two. */
        attribute callsign : String;
        attribute wasLogged : Boolean {
            doc /* His QSO was logged, and its end can be sent again ('CL-010-42'); else it ended
                   unlogged and can go on ('CL-010-34'). */
        }
    }

    port def StartPort {
        doc /* Written from the side of the selector, Auto or the manual selector: the start and
               its HaltQSO go out; whether the QSO is active, its other station, its message to
               send, whom he is busy with, his QSO exchange, whether the end of a logged QSO is
               being sent again, the refusal of a start and the QSO's end come back. The QSO uses
               the conjugate. */
        out item callStation : CallStation {
            doc /* Call this station. */
        }
        out item startCQ : StartCQ;
        out item haltQSO : HaltQSO;
        in attribute qsoActive : Boolean;
        in attribute otherCallsign : String[0..1];
        in attribute messageToSend : String[0..1];
        in attribute busyWith : String[0..1];
        in attribute qsoExchangeRcvd : QSOExchange[0..1];
        in attribute endSentAgain : Boolean;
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
        doc /* The answer to a start that began nothing: the QSO's to a StartCQ or a CallStation
               ('CL-111-02'), which the manual selector gives on for a StartCQ or a StationChosen,
               and the manual selector's own to a StationChosen it does not give on
               ('CL-010-29'). */
        attribute reason : StartRefusal;
    }

    enum def StartRefusal {
        doc /* Why a StartCQ, a CallStation or a StationChosen began nothing; 'CL-111-02' says when
               each applies, for receiveNotReady 'CL-010-29'. */
        enum sliceNotLive;
        enum callsignOrGridUnusable;
        enum houndCallsNoCQ;
        enum stationNotCallable;
        enum alreadyLogged;
        enum noQSOExchange;
        enum contestSerialTooHigh;
        enum callsignsNotSendable;
        enum receiveNotReady {
            doc /* Given by the manual selector alone, to a StationChosen that comes while receive
                   is not ready ('CL-010-29'); the QSO never gives it. */
        }
    }

    item def QSOEnded {
        doc /* The QSO is logged or halted. A start in place of an active QSO gives none
               ('CL-111-02'). */
        attribute wasLogged : Boolean {
            doc /* The QSO ended logged, or the end of a logged one sent again was over without a
                   further repeat ('CL-010-42'); else halted. */
        }
    }

    item def GridReceived :> Message {
        doc /* A message of the QSO's other station to the station's callsign that carries a grid
               locator. */
    }

    item def SignalReportReceived :> Message {
        doc /* A message of the QSO's other station to the station's callsign that carries a signal
               report. */
    }

    item def RogerSignalReportReceived :> Message {
        doc /* A message of the QSO's other station to the station's callsign that carries R and a
               signal report. */
    }

    item def RogersReceived :> Message {
        doc /* A message of the QSO's other station to the station's callsign that carries RR73 or
               RRR. */
    }

    port def MessageToSendPort {
        doc /* Written from the QSO's side: the message to send, the other station, the own parity
               the message goes in and requests for a new Tx offset go out; the Tx offset and the
               start of each transmission come back. Transmit uses the conjugate. */
        out attribute messageToSend : String[0..1];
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

    calc def StartBegins {
        doc /* Whether a start begins the CQ or the QSO it asks for; 'CL-111-02' says when it begins
               nothing. */
        in item startGiven {
            doc /* The StartCQ or the CallStation. */
        }
        return : Boolean;
    }

    calc def EarlierQSOGoesOn {
        doc /* Whether a kept unlogged QSO with the station that sends the message goes on at it in
               a new QSO with him ('CL-010-34'). */
        in received : Message;
        return : Boolean;
    }

    calc def BringsNoRepeat {
        doc /* Whether the period is one of the other station's parity, later than that of his
               newest message that asks for the end of the logged QSO again, and brought none
               ('CL-010-42'). */
        in ended : PeriodDecoded;
        return : Boolean;
    }

    calc def CarriesRR73 {
        doc /* Whether the message, standard or a multi-message, carries RR73 to the station's
               callsign; an RRR is none ('CL-024-04'). */
        in received : Message;
        return : Boolean;
    }

    calc def TxOffsetChoice {
        doc /* The Tx offset the choice takes from the free slots, by Auto's 'CL-039-09', for a
               call, a CQ, a move, a call from a CQ or Free ('CL-010-35'); none for a move with no
               candidate left, and none for Free with no free slot left.
               Auto and the QSO ('CL-010-11', 'CL-010-35') take it. */
        in freeSlotStatus : FreeSlotStatus[0..1];
        in operatingMode : OperatingMode;
        in txOffset : FrequencyValue;
        in otherSignalsHz : Integer[0..*] {
            doc /* The signals of the other station: for Auto those 'CL-039-09' names, for the
                   QSO's start with a station those of 'CL-010-11', for Free those of 'CL-010-35';
                   none: no clearance kept. */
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
        doc /* The bounds of the Tx offset choice: the clearance from the called station's
               signal, the lowest candidate, and the edge a signal stays below while it can. */
        attribute clearanceHz : Integer = 50;
        attribute candidateLowHz : Integer = 500;
        attribute upperEdgeHz : Integer = 2400;
    }

    port def CompletedQSOPort {
        doc /* Written from the QSO's side: the completed QSO, the letter of its station and each
               contest serial as it goes on the air go out, the contest serial next comes in. The
               shack log uses the conjugate. */
        out item completedQSO : CompletedQSO;
        out item contestSerialSent : ContestSerialSent;
        out attribute stationLetter : String;
        in attribute nextContestSerial : Integer;
    }

    item def ContestSerialSent {
        doc /* A message that carries this contest serial is on the air for the first time
               ('CL-010-12'). */
        attribute serial : Integer;
    }

    item def CompletedQSO {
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
        attribute freq : String[0..1];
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
        attribute 'contest_id' : String[0..1];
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
        doc /* A query to the Fox verifier. */
        attribute foxCallsign : String;
        attribute periodStartUTC : String;
        attribute code : String;
    }

    item def FoxVerificationAnswer {
        doc /* The Fox verifier's answer. */
        ref item query : FoxVerificationQuery;
        attribute status : Integer;
        attribute body : String;
    }

    port def HaltQSOPort {
        doc /* Written from the controls' side: the halt goes out; the message to send, whether a
               Hound's limit has halted the sending, the other station and whom he is busy with
               come in. The QSO uses the conjugate. */
        out item haltQSO : HaltQSO;
        in attribute messageToSend : String[0..1];
        in attribute otherCallsign : String[0..1];
        in attribute busyWith : String[0..1];
        in attribute houndLimitReached : Boolean;
    }

    item def HaltQSO;

    port def FreeSlotMovePort {
        doc /* Written from the waterfall's side: Free goes out, and NoFreeSlot comes back. The QSO
               uses the conjugate and takes each request to its end before the next; without a
               NoFreeSlot it has asked transmit, or Auto is on ('CL-010-35'). */
        @BuildStatus { build = BuildProgress::built; }
        out item moveToFreeSlot : MoveToFreeSlot;
        in item noFreeSlot : NoFreeSlot;
    }

    item def MoveToFreeSlot {
        doc /* Free: the QSO is to move the Tx offset to the quietest free slot ('CL-010-35'). */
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
        doc /* What a QSO exchange holds, as one message carries it: a grid locator, RRR, RR73 or
               73, or a state or province in textValue; a signal report or a contest serial in
               numericValue; blank, neither. grid never holds RR73 ('CL-007-09'). */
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
