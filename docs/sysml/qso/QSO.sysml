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
    private import WsjtRustSettings::OperatingStrategy;
    private import WsjtRustRanking::RankedListPort;
    private import WsjtRustRanking::RankedList;
    private import WsjtRustReceive::QSOReceivePort;
    private import WsjtRustReceive::SetRxOffset;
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
            doc /* The QSO is in its state active: it calls CQ or works a station; false while only
                   an answer waits ('CL-010-42'). The QSO owns it. */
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
            doc /* The station given up last, and why ('CL-010-46'); absent from the next start that
                   begins on. The QSO owns it. */
        }
        bind startPort.qsoActive = qsoInProgress;
        bind startPort.otherCallsign = aPrioriContext.otherCallsign;
        bind startPort.qsoExchangeRcvd = qsoExchangeRcvd;
        bind startPort.qsoCounts = qsoCounts;

        ref part otherStation : OtherStation[0..1];
        attribute qsoExchangeSent : QSOExchange[0..1];
        attribute qsoExchangeRcvd : QSOExchange[0..1];
        attribute messageToSend : String[0..1];
        bind haltQSOPort.messageToSend = messageToSend;
        bind haltQSOPort.otherCallsign = aPrioriContext.otherCallsign;
        bind haltQSOPort.busyWith = busyWith;
        bind haltQSOPort.houndLimitReached = houndLimitReached;
        bind haltQSOPort.leaveCount = leaveCount;
        bind haltQSOPort.left = left;
        bind messageToSendPort.messageToSend = messageToSend;
        bind messageToSendPort.otherCallsign = aPrioriContext.otherCallsign;
        attribute houndLimitReached : Boolean {
            doc /* A Hound's limit has halted the sending ('CL-111-10'). The QSO owns it. */
        }
        attribute tx4Sent : Boolean {
            doc /* A Tx4 of the QSO has gone on the air: its TransmissionStarted came
                   ('CL-010-02'). The QSO owns it. */
        }
        attribute tx4Completed : Boolean {
            doc /* A Tx4 of the QSO has gone out to its end before the QSO ended: its
                   TransmissionCompleted came ('CL-010-02'). The QSO owns it. */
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
        attribute busyWith : String[0..1];
        attribute keptCallsigns : KeptCallsign[0..*] {
            doc /* The other stations whose kept unlogged QSO would go on at a start now
                   ('CL-010-34'), and the station logged last, while he is it on the station's band
                   and in its OperatingMode ('CL-010-42'). The QSO owns it; ranking is bound to
                   it. */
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
                   station's for busyWith ('CL-010-28'). */
            attribute freeTextHz : Integer = 10;
        }

        attribute def TUWindow {
            doc /* The times within which a message to the next other station begins with the thanks
                   to the previous one, "TU; ". */
            attribute lastTransmissionS : Integer = 15;
            attribute lastRr73S : Integer = 3;
        }

        attribute def UnloggedQSOLimits {
            doc /* How long after its end a QSO that ended unlogged can go on ('CL-010-34'). */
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
            doc /* A message of the QSO's other station to the station's callsign that carries 73, or
                   a free text taken as his 73 ('CL-010-02'). */
        }

        exhibit state life {
            doc /* The transitions by the counted messages of one period of the other station are
                   taken together, as 'CL-010-02' says. Where a transition from rogers and one from
                   active both apply, the one from rogers is taken. What a start in place of a QSO
                   with a station does to that QSO, 'CL-011-04' says. Where a transition to logged
                   sends CompletedQSO, it sends QSOInLogAlready in its place when 'CL-085-02' says
                   so. */
            entry; then starting;
            state starting {
                doc /* No QSO is active; the next start begins one ('CL-111-02') or lets an earlier
                       one go on ('CL-010-34'). An answer to a repeat of the station logged last
                       waits here ('CL-010-42'). */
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
                entry send new QSOEnded(howEnded = QSOEnd::logged) via startPort;
            }
            state givenUp {
                entry send new QSOEnded(howEnded = QSOEnd::givenUp) via startPort;
            }
            state cqCallsMade {
                entry send new QSOEnded(howEnded = QSOEnd::cqCallsMade) via startPort;
            }
            state halted {
                entry send new QSOEnded(howEnded = QSOEnd::halted) via startPort;
            }

            transition nextAfterLogged first logged then starting;
            transition nextAfterGivenUp first givenUp then starting;
            transition nextAfterCQCallsMade first cqCallsMade then starting;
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

            transition answerGiven first starting accept cs : CallStation via startPort
                if GivesAnswer(cs)
                do send new SetRxOffset() via qsoReceivePort then starting;
            transition answerInPlace first active accept cs : CallStation via startPort
                if GivesAnswer(cs)
                do send new SetRxOffset() via qsoReceivePort then starting;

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
                accept when activityInForce == Activity::hound then active.replying;
            transition houndInSignoff first active.signoff
                accept when activityInForce == Activity::hound then active.replying;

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
                then active.signalReport;
            transition reportInRogers first active.rogers accept SignalReportReceived
                via decodedMessagePort then active.rogerSignalReport;
            transition rogersInRogers first active.rogers accept RogersReceived
                via decodedMessagePort then active.signoff;
            transition loggedAtSignoffReceived first active.rogers accept SignoffReceived
                via decodedMessagePort
                if tx4Sent
                do send new CompletedQSO() via completedQSOPort then logged;
            transition signoffInRogers first active.rogers accept SignoffReceived
                via decodedMessagePort
                if not tx4Sent then active.signoff;

            transition gridInSignoff first active.signoff accept GridReceived via decodedMessagePort
                then active.signalReport;
            transition reportInSignoff first active.signoff accept SignalReportReceived
                via decodedMessagePort then active.rogerSignalReport;
            transition rogerReportInSignoff first active.signoff
                accept RogerSignalReportReceived via decodedMessagePort then active.rogers;

            transition loggedAfterRogers first active.rogers accept TransmissionStarted
                via messageToSendPort
                if tx4Form == Tx4Form::rr73
                do send new CompletedQSO() via completedQSOPort then logged;
            transition loggedAfterSignoff first active.signoff accept TransmissionStarted
                via messageToSendPort
                do send new CompletedQSO() via completedQSOPort then logged;
            transition loggedAtGivingUp first active.rogers accept given : RankedList
                via rankedListPort
                if tx4Completed and GivenUpAt(given)
                do send new CompletedQSO() via completedQSOPort then logged;
            transition loggedAtHaltQSO first active.rogers accept HaltQSO via haltQSOPort
                if tx4Completed
                do send new CompletedQSO() via completedQSOPort then logged;
            transition loggedAtReceiveNotReady first active.rogers accept when not receiveReady
                if tx4Completed
                do send new CompletedQSO() via completedQSOPort then logged;

            transition qsoHalted first active accept HaltQSO via haltQSOPort then halted;
            transition stationGivenUp first active accept given : RankedList via rankedListPort
                if GivenUpAt(given) then givenUp;
            transition cqCallsReached first active.calling accept started : TransmissionStarted
                via messageToSendPort
                if CQCallsMadeAt(started) then cqCallsMade;
            transition receiveTurnedNotReady first active accept when not receiveReady
                if notEmpty(otherStation) then halted;
            transition houndLimitAtList first active accept given : RankedList via rankedListPort
                if HoundLimitEndsAt(given) then halted;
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
            doc /* The number of answers to his repeats ('CL-010-42'); absent while wasLogged is
                   false. */
        }
        attribute gridLocator : String[0..1] {
            doc /* That of his StationLoggedLast; absent while wasLogged is false. */
            @BuildStatus { build = BuildProgress::built; }
        }
    }

    port def StartPort {
        doc /* Written from the side of a part that gives the QSO its starts: the start goes out;
               whether the QSO is active, its other station, his QSO exchange, the counts of the
               QSO, the refusal of a start and the QSO's end come back. The QSO uses the
               conjugate. */
        out item callStation : CallStation {
            doc /* Call this station. */
        }
        out item startCQ : StartCQ;
        in attribute qsoActive : Boolean;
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
        doc /* The QSO's answer to a StartCQ or a CallStation that began nothing ('CL-111-02');
               the manual selector, and Auto for a double-click, give it back to where the
               operator's choice came from ('CL-010-29', 'CL-039-37'). Auto gives it by itself to a
               double-click on a message that names no station that can be called. */
        attribute reason : StartRefusal;
    }

    enum def StartRefusal {
        doc /* Why a StartCQ or a CallStation began nothing; 'CL-111-02' says when each applies. */
        enum receiveNotReady {
            doc /* Of a CallStation alone. */
        }
        enum sliceNotLive;
        enum callsignOrGridUnusable;
        enum houndCallsNoCQ;
        enum stationNotCallable;
        enum alreadyLogged;
        enum noQSOExchange;
        enum contestSerialTooHigh;
        enum callsignsNotSendable;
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
        doc /* Written from the QSO's side: each end of a QSO or a CQ goes out, for the journal
               ('CL-010-50'). The shack uses the conjugate. */
        @BuildStatus { build = BuildProgress::built; }
        out item qsoFinished : QSOFinished;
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
            doc /* The change points under LeaveMode::contest; 0 under the others. */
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
        enum gone {
            doc /* Not decoded or, after his answer, without progress for goneMinutes. */
        }
        enum txChangesUsed {
            doc /* The Tx offset changes used up. */
        }
    }

    attribute def LeaveCount {
        doc /* What is left before the giving up, by the LeaveMode: the unanswered calls, the
               minutes or the Tx offset changes; and whether the station stays. */
        attribute remaining : Integer;
        attribute staying : Boolean;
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
               the message goes in and requests for a new Tx offset go out; the Tx offset, the
               start of each transmission and the end of each that has gone out to its end come
               back. Transmit uses the conjugate. */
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
        in item transmissionCompleted : TransmissionCompleted {
            doc /* A transmission of the message to send has gone out to its end. */
        }
    }

    item def TransmissionStarted {
        doc /* The start of a transmission, with the message as it goes on the air. */
        item sentMessage : Message;
    }

    item def TransmissionCompleted {
        doc /* A transmission has gone out to its end ('CL-009-03'), with the message of its
               TransmissionStarted. */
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
               nothing, and a CallStation that gives an answer begins no QSO (GivesAnswer). */
        in item startGiven {
            doc /* The StartCQ or the CallStation. */
        }
        return : Boolean;
    }

    calc def GivesAnswer {
        doc /* Whether a CallStation gives an answer to a repeat of the station logged last
               ('CL-010-42'). */
        in item startGiven : CallStation;
        return : Boolean;
    }

    calc def GivenUpAt {
        doc /* Whether the QSO takes the list ('CL-010-44') and gives up its other station at it
               ('CL-010-45'), in the order of 'CL-010-41'. */
        in item given : RankedList;
        return : Boolean;
    }

    calc def HoundLimitEndsAt {
        doc /* Whether the QSO takes the list ('CL-010-44') and ends at it since a Hound's limit has
               halted its sending ('CL-010-41'). */
        in item given : RankedList;
        return : Boolean;
    }

    calc def CQCallsMadeAt {
        doc /* Whether the CQ has made its number of calls with the transmission that starts
               ('CL-010-41'). */
        in item started : TransmissionStarted;
        return : Boolean;
    }

    calc def EarlierQSOGoesOn {
        doc /* Whether a kept unlogged QSO with the station that sends the message goes on at it in
               a new QSO with him ('CL-010-34'). */
        in received : Message;
        return : Boolean;
    }

    calc def CarriesRR73 {
        doc /* Whether the message, standard or a multi-message, carries RR73 to the station's
               callsign; an RRR is none ('CL-024-04'). */
        in received : Message;
        return : Boolean;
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
        doc /* The bounds of the Tx offset choice: the clearance from the called station's
               signal, the lowest candidate, and the edge a signal stays below while it can. */
        attribute clearanceHz : Integer = 50;
        attribute candidateLowHz : Integer = 500;
        attribute upperEdgeHz : Integer = 2400;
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
               Hound's limit has halted the sending, the other station, whom he is busy with, how
               far the QSO is from being given up, the station given up last and each QSO completed
               with the station logged last come in. The QSO uses the conjugate. */
        out item haltQSO : HaltQSO;
        in attribute messageToSend : String[0..1];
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
               uses the conjugate and takes each request to its end before the next; without a
               NoFreeSlot it has asked transmit ('CL-010-35'). */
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
