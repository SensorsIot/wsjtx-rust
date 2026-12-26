package WsjtRustQSORequirements {
    doc /* The rules of the QSO and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;
    private import WsjtRustSettings::OperatingMode;

    requirement <'CL-010-12'> 'The six messages of a QSO' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST make messageToSend the message of its state: Tx6 in calling, Tx1 in
             replying, Tx2 in signalReport, Tx3 in rogerSignalReport, Tx4 in rogers, Tx5 in
             signoff.
             The messages of a QSO with the other station DX, from the shack's callsign MY and the
             first four characters GRID of its grid locator: Tx1 "DX MY GRID", Tx2 "DX MY report",
             Tx3 "DX MY R report", Tx4 "DX MY RRR" or "DX MY RR73" as tx4Form says, Tx5 "DX MY 73",
             Tx6 "CQ MY GRID", with the CQ word of activityInForce after CQ. The report is the
             signal report the QSO sends (CL-010-01), written with its sign and two digits (-05,
             +03, +00), R and report written R-12.
             activityInForce changes them. Under naVHF and arrlDigi the CQ word is TEST, under
             wwDigi WW, and the QSO exchange is the grid locator: Tx2 "DX MY GRID", Tx3 "DX MY R
             GRID". Under fieldDay the CQ word is FD and under rtty RU; Tx2 "DX MY exchange" and Tx3
             "DX MY R exchange" with the station's qsoExchange: under fieldDay the
             transmitter count from 1 to 32 with the class A to F and the ARRL or RAC section,
             written in capitals with one space ("1A EMA"); under rtty the state or province, or
             DX or # for the contest serial up to 7999, or a fixed serial from 0001 to 7999,
             transmitted as "5n9" with n from the signal report and the multiplier or the serial.
             Under euVHF the CQ word is TEST, Tx6 and Tx1 carry the first four grid locator
             characters, Tx2 is "<DX> <MY> 5nSSSS LOCATOR6" and Tx3 "<DX> <MY> R 5nSSSS LOCATOR6",
             with the contest serial up to 2047. The contest serial is the shack log's
             (completedQSOPort.nextContestSerial, 'CL-085-03') as it stands until the
             TransmissionStarted of the first message that carries it; from then on that number
             is the QSO's, and every repeat carries it. At that TransmissionStarted the QSO gives
             the shack log one ContestSerialSent with it (completedQSOPort), and at no repeat.
             euVHF needs a grid locator of 6 characters, a callsign of at most 11 characters and
             the two callsigns of the QSO together at most 16. The digit n of 5n9 and of 5n is the
             signal report plus 36, divided by 6 and cut to a whole number, at least 2 and at most
             9. Under fieldDay or rtty without a QSO exchange, or with one that is none of the
             forms above, no message can be made.
             In FT4 under rtty a QSO started by CallStation within tuWindow::lastTransmissionS of
             lastTransmissionStartMs and within tuWindow::lastRr73S of previousRr73Ms, by the
             shack time, makes Tx3 "TU; " followed by its text. At each TransmissionStarted the
             QSO sets lastTransmissionStartMs to the shack time, and at each counted RR73 of its
             other station previousRr73Ms; the station keeps both from one QSO to the next. The
             received message of a CallStation that starts a QSO counts here as one of his
             messages: an RR73 of the other station to the shack's callsign in it sets
             previousRr73Ms.
             One of the two callsigns of a QSO may be nonstandard or compound. The nonstandard
             callsign is written in full and the other in angle brackets where WSJT-X does: a
             nonstandard other station DX gets Tx1 "<DX> MY GRID", Tx2 "<DX> MY report", Tx3 "<DX>
             MY R report", Tx4 "DX <MY> RRR", Tx5 "DX <MY> 73"; a nonstandard own callsign MY gets
             Tx1 "<DX> MY", Tx2 "DX <MY> report", Tx3 "DX <MY> R report", Tx4 "<DX> MY RRR", Tx5
             "<DX> MY 73" and Tx6 "CQ MY" without the grid locator. With both callsigns
             nonstandard no message can be made. Under fieldDay and rtty messageToSend holds Tx2
             and Tx3 with a nonstandard callsign without angle brackets, the QSO exchange after
             the callsigns; the brackets stand in the Message on the air, which 'CL-009-10' gives
             in the form WSJT-X's packer gives it.
             A QSO whose messages cannot be made does not start (CL-010-01, CL-111-02), and a CQ
             whose messages to a station that answers could not be made does not start
             (CL-111-02).
             A change of activityInForce or of qsoExchange makes the messages of the active QSO
             anew at once; where they cannot be made, the QSO keeps its messages. A halted sending
             stays halted (CL-010-03). A change of the shack's callsign or grid locator changes
             the messages of the next QSO; an active QSO keeps its messages.
             A new QSO's tx4Form is rrr while operatingMode is FT8 and rr73 while it is FT4. In
             FT4 Tx4 is always RR73.
             tx1Skip is true while naVHF, wwDigi, arrlDigi, fieldDay or rtty is activityInForce,
             and false otherwise, never under hound: then a start that would give Tx1 gives Tx2
             (CL-010-01). Which of the messages a Hound transmits, CL-024-04 says. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the standard messages Tx1 to Tx6 "
                + "and their signal report";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the special operations NA VHF, "
                + "WW Digi, ARRL Digi, ARRL Field Day, RTTY Roundup and the EU VHF Contest "
                + "message, the section and QSO exchange tables";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp genStdMsgs, "
                + "the RS of the 77-bit messages, and compound and nonstandard callsigns";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: RecordRr73Received in "
                + "planProcessMessage, also at a double-click";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-016'> 'The six messages' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def MessageChange {
            enum noChange; enum callsignChanged; enum activityChanged; enum changedCannotMake;
            enum serialChangedBeforeSent {
                doc /* nextContestSerial changes while the message is prepared and not sent: the
                       message carries the new one, and its first transmission gives one
                       ContestSerialSent with it; its run: activity rttySerial. */
            }
            enum serialChangedAfterSent {
                doc /* nextContestSerial changes after the first transmission with it, which gave
                       one ContestSerialSent: every repeat carries the number sent and gives none;
                       its run: activity rttySerial. */
            }
            enum qsoExchangeChanged {
                doc /* The station's qsoExchange changes during the QSO: its message carries the
                       new one; its run: activity fieldDay. */
            }
        }
        enum def MessageActivity {
            enum withoutActivity; enum gridTest; enum wwDigi; enum fieldDay; enum rttyState;
            enum rttySerial; enum euVHF;
            enum rttyTu { doc /* its run: stationOperatingMode ft4 */ }
        }
        enum def CallsignForm { enum 'standard'; enum otherStationNonstandard;
            enum ownNonstandard; }
        enum def MessageOtherStation { enum present; enum callingCQ; }
        in activity : MessageActivity default MessageActivity::withoutActivity {
            ref :> qso.activityInForce; ref :> qso.tx1Skip; ref :> qso.qsoExchange;
            ref :> qso.lastTransmissionStartMs; ref :> qso.previousRr73Ms; }
        in callsignForm : CallsignForm default CallsignForm::'standard' {
            ref :> qso.startPort.callStation; ref :> qso.settingsPort.callsign; }
        in change : MessageChange default MessageChange::noChange {
            ref :> qso.settingsPort.callsign; ref :> qso.settingsPort.gridLocator;
            ref :> qso.activityInForce; ref :> qso.qsoExchange;
            ref :> qso.completedQSOPort.nextContestSerial;
            ref :> qso.completedQSOPort.contestSerialSent;
            ref :> qso.messageToSendPort.transmissionStarted; }
        in otherStationPresent : MessageOtherStation default MessageOtherStation::present {
            ref :> qso.startPort.callStation; ref :> qso.startPort.startCQ; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> qso.operatingMode; }
        objective { verify 'CL-010-12'; }
    }

    requirement <'CL-010-01'> 'A QSO prepared from a DecodedMessage or a callsign' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST take its other station from the received message of a CallStation,
             or, while it calls CQ with Call 1st on, from the first station that answers.
             A CallStation in starting starts the QSO with the station of its received message as
             otherStation. A received message that names no other station (no standard,
             nonstandard, Field Day, RTTY Roundup or EU VHF message with a callsign as the other
             station; a hashed callsign not resolved; a DXpedition message) starts nothing.
             Without the shack's callsign or a grid locator of at least 4 characters nothing
             starts. The shack's own callsign as the other station, and a callsign the shack log's
             record does not allow ('CL-010-04'), start nothing.
             A start whose messages cannot be made (CL-010-12) starts nothing. A QSO that does not
             start stays in starting and answers with the reason (CL-111-02).
             A CallStation that comes while the QSO calls CQ starts the QSO with its station in
             place of the CQ, as in starting (cqCall and the five beside it); one that comes while
             a QSO with a station is active changes nothing (CL-111-02).
             The QSO gets: its other station; his grid locator from the received message when it
             carries a valid one; the signal report it sends, the SNR of the received message
             brought into signalReportRange; tx4Form, activityInForce and its messages
             (CL-010-12); and the state of its first message.
             The first message, by the classing of CL-010-02: a received message not to the
             shack's callsign gives Tx1 (stationCalled), and Tx2 while tx1Skip
             (stationCalledSkippingTx1); one to the shack's callsign gives Tx2 for his grid
             locator or a message without QSO exchange (stationCalledWithGrid), Tx3 for his
             signal report (stationCalledWithReport), Tx4 for his R and signal report
             (stationCalledWithRogerReport), Tx5 for his RRR, RR73 or 73
             (stationCalledWithRogers).
             A CallStation that starts the QSO asks receive to move the Rx offset, and every start
             with a station takes the Tx offset clear of his signals (CL-010-11). The received
             message itself is never counted again; one to the shack's callsign is the first
             entry of the dialogue, which else starts empty, and gives its signal report or its
             QSO exchange as qsoExchangeRcvd.
             Where a QSO with him ended unlogged before, a start on a message to the shack's
             callsign lets that QSO go on, with its dialogue and what else CL-010-34 says.
             A station that cannot transmit starts QSOs as any other.
             Call 1st: while the shack's setting callFirst is on, autoOn is false and the QSO
             calls CQ with messageToSend present, the first decoded message, in the band picture's
             order, to the shack's callsign exactly (not as a hash), from a callsign, in a period
             of the parity opposite ownParity, not counted, whose message is a
             grid locator or a signal report, makes its station the other station, with the
             checks of a CallStation: the QSO goes on in signalReport (answered) or
             rogerSignalReport (answeredWithReport). A station that fails these checks passes to
             the next that calls. A station whose earlier QSO goes on at the message (CL-010-34)
             is taken alike on every message of his that CL-010-02 counts, a hashed callsign
             filled with his among them, and the QSO goes on in the state a CallStation with that
             message gives: rogers at his R and signal report (answeredWithRogerReport), signoff
             at his RRR or RR73 (answeredWithRogers) or his 73 (answeredWithSignoff). Of every
             other station a message that continues a QSO (R and signal report, RRR, RR73, 73) and
             a hashed or nonstandard callsign change nothing, and so do later stations that call;
             with callFirst off the QSO calls CQ until it is halted or a CallStation comes. While
             autoOn is true the QSO takes no station that calls first by itself: Auto chooses whom
             to answer ('CL-097-08').
             Under the Hound CL-024-04 says which CallStation starts nothing and which first
             message the others give. */
        require 'CL-010-12' { in :>> qso = qso; }
        require 'CL-010-02' { in :>> qso = qso; }
        require 'CL-010-11' { in :>> qso = qso; }
        require 'CL-010-34' { in :>> qso = qso; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Call 1st (the auto-respond period "
                + "and the direct auto-respond candidate of widgets/mainwindow.cpp)";
        }
        @DiffersFromSource {
            what = "WSJT-X's Call 1st takes only a standard message to the shack's callsign "
                + "whose exchange is none of R, R and signal report, RRR, RR73 and 73, whoever "
                + "sends it (isDirectAutoRespondCandidate in AutoRespondPeriod.cpp); the QSO "
                + "takes also these messages, and those with his callsign as a hash, of a "
                + "station whose unlogged QSO it keeps, so that nothing of that QSO is lost, "
                + "the rule of 'CL-010-01' with 'CL-010-34'.";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-001'> 'A QSO prepared' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def PrepareTrigger {
            enum byCallStation; enum byCallFirst; enum callFirstNoAnswer; enum callFirstOfTwo;
            enum callFirstContinuing {
                doc /* A station without an unlogged QSO sends a message that continues one: the QSO
                       goes on calling CQ; its runs: addressee toMeRogerSignalReport, and addressee
                       toMeRr73. */
            }
        }
        enum def QSOBefore { enum notActive; enum inProgress; enum inCalling; }
        enum def Addressee {
            enum toOther; enum toMeGrid; enum toMeSignalReport; enum toMeRogerSignalReport;
            enum toMeRr73;
        }
        enum def DecodedMessageGrid { enum valid; enum noValidGridNewOtherStation; }
        in trigger : PrepareTrigger default PrepareTrigger::byCallStation {
            ref :> qso.startPort.callStation; ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.settingsPort.callFirst; }
        in before : QSOBefore default QSOBefore::notActive {
            ref :> qso.startPort.callStation; ref :> qso.startPort.startCQ; }
        in addressee : Addressee default Addressee::toOther {
            ref :> qso.startPort.callStation; ref :> qso.decodedMessagePort.decodedMessage; }
        in tx1Skipped : Boolean default false { ref :> qso.tx1Skip; }
        in underAuto : Boolean default false { ref :> qso.autoOn; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> qso.operatingMode; }
        in decodedMessageGrid : DecodedMessageGrid default DecodedMessageGrid::valid {
            ref :> qso.startPort.callStation; }
        objective { verify 'CL-010-01'; }
    }

    requirement <'CL-010-34'> 'An unlogged QSO goes on when its station calls again' {
        subject qso : WsjtRustQSO::QSO;
        doc /* When a station whose QSO with the station ended unlogged calls the shack's callsign
             again, or goes on with that QSO in a new one, the QSO MUST go on as the earlier QSO,
             so that nothing of it is lost.
             The QSO keeps each QSO with an other station that ends in halted, whichever HaltQSO
             ended it (CL-011-04), for unloggedQSOLimits::keptMinutes by the shack time from that
             end; at exactly that time it still goes on, later no more. Several are kept at the
             same time, none beyond the program's run. A CQ without an other station is not kept,
             and a logged QSO never goes on.
             A kept QSO goes on at a start by CallStation, with autoOn true or false, or by Call
             1st (CL-010-01) when all of these hold: the received message is to the shack's
             callsign and from the callsign of the kept QSO's other station; operatingMode,
             activityInForce and the contest are those at its end; the shack's callsign is the one
             in its messages; the band is its band. The contest is the same when
             settingsPort.selectedContest and contestSelectedAt are, or when none was selected then
             and none is now; so none goes on after another contest was selected in between, nor
             after its own was selected anew ('CL-063-10'). The band at the start is that of the
             dial frequency receive gives then (qsoReceivePort.actualDialFrequency), the band of
             the kept QSO that of the dial frequency receive gave last while it was active; where
             either is missing, the kept QSO does not go on. Every other start begins a new QSO,
             also one on his CQ. It leaves the kept QSOs as they are, and so does a CallStation
             that starts nothing (CL-010-01).
             A new QSO begun on a message of his that is not to the shack's callsign goes on as the
             kept one from the first message counted in it (CL-010-02) when that is his R and
             signal report, RRR, RR73 or 73 and all of these hold at that message. It goes on in
             the state a CallStation with that message gives: rogers at his R and signal report,
             signoff at the others, also at a 73 in replying or signalReport; under the Hound
             CL-024-04 gives the state. Any other first counted message leaves it a new QSO, also
             for his later ones.
             The QSO that goes on has from the earlier one its identity and its transmissions as
             they give its start (CL-085-02), his grid locator, qsoExchangeSent, qsoExchangeRcvd,
             the contest serial it has sent, tx4Sent, the messages of his it has counted
             (CL-010-02) and its dialogue. Every message that carries a contest serial carries the
             one sent, with no second ContestSerialSent (CL-010-12). Of a CQ that ran before the
             start it has nothing. A new QSO that goes on as the earlier one keeps its own grid
             locator, qsoExchangeSent and contest serial sent where it has them; its transmissions
             and its dialogue follow the earlier ones, and its busyWith, its offsets and its limits
             go on.
             The grid locator, the signal report or the QSO exchange in the received message takes
             the place of the one it has; what the message does not carry stays. The received
             message enters the dialogue as a counted message does (CL-050-06), unless the earlier
             QSO has counted it.
             When a start lets it go on, everything else is as at every start: the first message
             and the signal report the QSO sends, by the received message (CL-010-01), its messages
             made anew (CL-010-12), the offsets and the own parity (CL-010-11), busyWith absent
             (CL-010-28), a new count of the repetition limit (CL-039-06) and the Hound's limits
             (CL-111-10).
             While a QSO that goes on is active it is not kept; when it ends unlogged again it is
             kept anew, from that end.
             Of the QSOs with the same other station, band, OperatingMode, activityInForce, contest
             and shack's callsign one is kept: the one that ended last, but an earlier one, with
             the time from its own end, where its dialogue holds a message of his and that of the
             last holds none. When a QSO is logged, the one kept with all six the same is dropped.
             keptCallsigns holds the callsign of each other station whose kept QSO would go on at a
             start now on a message of his to the shack's callsign; it changes with each of the
             conditions, the time among them. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: DecodedMessageReaction.cpp, "
                + "appendReactedTail (the grid cleared and the DX call set only where the base "
                + "call differs); widgets/mainwindow.cpp, the report received, the report sent "
                + "and the start of the QSO (m_rptRcvd, m_rptSent, m_dateTimeQSOOn), which stay "
                + "while the DX call stays, the start only until Tx1 is selected";
        }
        @DiffersFromSource {
            what = "WSJT-X keeps the reports and the start for the one station that is its DX "
                + "call, without a limit in time; when it calls him on his CQ it keeps the "
                + "reports, and the start only where it does not select Tx1 (on_txrb1_toggled in "
                + "widgets/mainwindow.cpp); the QSO keeps those of several stations for "
                + "unloggedQSOLimits::keptMinutes, each by its whole callsign, and begins a new "
                + "QSO on his CQ, which goes on as the earlier one, with its start, only when he "
                + "answers with an R and signal report, RRR, RR73 or 73, the rule of 'CL-010-34'.";
        }
        @CoderChoice { what = "a QSO is kept whichever HaltQSO ended it, a CQ alone never"; }
        @CoderChoice { what = "the band by receive's dial frequency, a new QSO without one"; }
        @CoderChoice { what = "a new QSO under another callsign of the shack"; }
        @CoderChoice { what = "keptMinutes, and going on at exactly its end"; }
        @CoderChoice { what = "going on at Call 1st, without what the CQ before it sent"; }
        @CoderChoice { what = "which of two unlogged QSOs with the same station is kept"; }
        @CoderChoice { what = "a kept QSO dropped when a QSO with the same station is logged"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-019'> 'An unlogged QSO goes on' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def CallsAgainWith {
            enum reportRepeated {
                doc /* His signal report of the earlier QSO again, in a later period: the QSO is the
                       earlier one, goes on with Tx3, and the entry of the dialogue counts up. */
            }
            enum otherReport {
                doc /* A signal report with another value: it becomes qsoExchangeRcvd. */
            }
            enum gridLocator {
                doc /* The QSO goes on with Tx2, and the qsoExchangeRcvd of the earlier QSO stays.
                       */
            }
            enum rogerReport { doc /* The QSO goes on with Tx4. */ }
            enum rrr { doc /* As rr73. */ }
            enum rr73 {
                doc /* The QSO goes on with Tx5 and is logged at its TransmissionStarted, with the
                       identity, the start and the signal reports of the earlier QSO. */
            }
            enum seventyThree { doc /* As rr73. */ }
            enum countedMessage {
                doc /* The message the earlier QSO counted last, same period and text: it adds
                       nothing to the dialogue. */
            }
            enum hisCQ { doc /* A new QSO begins. */ }
            enum reportThenRr73 {
                doc /* The first message counted in the new QSO is his signal report, the next his
                       RR73: the QSO stays the new one; its run: goesOnBy inNewQSO. */
            }
        }
        enum def EarlierEnd {
            enum haltBySelector;
            enum haltByControls {
                doc /* The operator's Halt QSO; the HaltQSO of an emergency halt comes the same way.
                       */
            }
            enum sliceNotLive {
                doc /* The slice stops being live, which gives HaltQSO, and receive gives no dial
                       frequency until the slice is live again on the same band. */
            }
            enum logged {
                doc /* A new QSO begins at a CallStation; at Call 1st his RR73 starts nothing; its
                       runs: callsAgainWith reportRepeated, and callsAgainWith rr73 goesOnBy
                       byCallFirst. */
            }
        }
        enum def EarlierSent {
            enum tx3;
            enum onlyTx1 {
                doc /* The start is one period before the first Tx3, which goes out after the QSO
                       goes on. */
            }
            enum nothing;
            enum tx4 {
                doc /* tx4Sent is true: his 73 before the next Tx4 completes the QSO; its run:
                       callsAgainWith rogerReport. */
            }
            enum contestSerial {
                doc /* Under rtty Tx3 has carried a contest serial, and nextContestSerial is higher
                       since: every message carries the serial sent, and no ContestSerialSent is
                       given. */
            }
        }
        enum def SinceEnd {
            enum withinKept;
            enum exactlyKept { doc /* The QSO still goes on. */ }
            enum pastKept {
                doc /* A new QSO begins, or a new one stays new: the time ends between its start and
                       his message; its runs: goesOnBy byCallStation, and goesOnBy inNewQSO
                       callsAgainWith rr73. */
            }
        }
        enum def Otherwise {
            doc /* What at the start is not as in the earlier QSO: each value but same begins a new
                   QSO, and his callsign is not in keptCallsigns. */
            enum same; enum otherBand; enum noDialAtStart; enum noDialInEarlier;
            enum otherOperatingMode; enum otherActivity; enum otherShackCallsign;
            enum otherContest {
                doc /* Another contest is selected, with the same activityInForce. */
            }
            enum contestAndBack {
                doc /* Another contest was selected in between, and that of the earlier QSO again:
                       contestSelectedAt is another. */
            }
            enum contestEnded { doc /* The contest of the earlier QSO is not selected any more. */ }
        }
        enum def Between {
            enum nothingBetween;
            enum anotherLogged {
                doc /* A QSO with another station is logged: his still goes on. */
            }
            enum anotherUnlogged {
                doc /* A QSO with another station ends unlogged too: each of the two goes on when
                       its station calls again. */
            }
            enum onCQWithoutAnswer {
                doc /* A new QSO on his CQ ends unlogged without a message of his: the earlier one
                       goes on, by the time from its own end. */
            }
            enum onCQWithAnswer {
                doc /* A new QSO on his CQ ends unlogged with a message of his: that one goes on. */
            }
            enum onCQLogged { doc /* A new QSO on his CQ is logged: a new QSO begins. */ }
            enum goneOnAndHalted {
                doc /* The QSO has gone on once and ended unlogged again: it goes on again, by the
                       time from that end. */
            }
            enum startedNothing {
                doc /* A CallStation with a message of his to the shack's callsign comes while no
                       message can be made: the QSO goes on at the next one that starts. */
            }
        }
        enum def GoesOnBy {
            enum byCallStation;
            enum byCallStationDuringCQ {
                doc /* The dialogue is the earlier QSO's, with no CQ in it. */
            }
            enum byCallFirst {
                doc /* The dialogue is the earlier QSO's, with no CQ in it; its runs:
                       callsAgainWith reportRepeated, and callsAgainWith rogerReport, and
                       callsAgainWith rrr, and callsAgainWith rr73, and callsAgainWith
                       seventyThree. */
            }
            enum inNewQSO {
                doc /* A new QSO on his CQ runs, and has sent Tx1. At his R and signal report, RRR,
                       RR73 or 73 it goes on as the earlier one, whose dialogue the entries of the
                       new one follow; at his signal report or grid locator it stays the new one;
                       its runs: callsAgainWith rogerReport, and callsAgainWith rrr, and
                       callsAgainWith rr73, and callsAgainWith seventyThree, and callsAgainWith
                       reportRepeated, and callsAgainWith gridLocator. */
            }
            enum inNewQSOWithTx2 {
                doc /* The same with tx1Skip: the new QSO has sent Tx2, and its signal report is the
                       'rst_sent' of the record; its run: callsAgainWith seventyThree. */
            }
            enum inNewQSOAsHound {
                doc /* Both QSOs under hound: the Fox's RR73 completes the QSO in replying, with the
                       identity, the start and the signal reports of the earlier one; its run:
                       callsAgainWith rr73. */
            }
        }
        in callsAgainWith : CallsAgainWith default CallsAgainWith::reportRepeated {
            ref :> qso.startPort.callStation; ref :> qso.dialogue; ref :> qso.started;
            ref :> qso.qsoExchangeRcvd; ref :> qso.aPrioriContext;
            ref :> qso.completedQSOPort.completedQSO; }
        in earlierEnd : EarlierEnd default EarlierEnd::haltBySelector {
            ref :> qso.startPort.haltQSO; ref :> qso.haltQSOPort.haltQSO;
            ref :> qso.qsoReceivePort.sliceLive; ref :> qso.keptCallsigns; }
        in underAuto : Boolean default false { ref :> qso.autoOn; }
        in earlierSent : EarlierSent default EarlierSent::tx3 {
            ref :> qso.messageToSendPort.transmissionStarted; ref :> qso.tx4Sent;
            ref :> qso.qsoExchangeSent; ref :> qso.completedQSOPort.contestSerialSent;
            ref :> qso.completedQSOPort.nextContestSerial; }
        in sinceEnd : SinceEnd default SinceEnd::withinKept {
            ref :> qso.shackTimePort.currentTimeMs; ref :> qso.unloggedQSOLimits;
            ref :> qso.keptCallsigns; }
        in otherwise : Otherwise default Otherwise::same {
            ref :> qso.qsoReceivePort.actualDialFrequency; ref :> qso.operatingMode;
            ref :> qso.activityInForce; ref :> qso.settingsPort.callsign;
            ref :> qso.settingsPort.selectedContest; ref :> qso.settingsPort.contestSelectedAt;
            ref :> qso.keptCallsigns; }
        in between : Between default Between::nothingBetween {
            ref :> qso.startPort.callStation; ref :> qso.startPort.haltQSO;
            ref :> qso.decodedMessagePort.decodedMessage; }
        in goesOnBy : GoesOnBy default GoesOnBy::byCallStation {
            ref :> qso.startPort.callStation; ref :> qso.startPort.startCQ;
            ref :> qso.settingsPort.callFirst; ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.tx1Skip; ref :> qso.activityInForce; }
        objective { verify 'CL-010-34'; }
    }

    requirement <'CL-010-02'> 'The QSO goes on message by message' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST go on with each counted message of the other station, and complete,
             as its life says.
             A message of the other station counts when it is a decoded message from the other
             station's callsign (a hashed callsign filled with it counts), to the
             shack's callsign, decoded in a period of the parity opposite ownParity, by its
             periodStartMs, not counted before (a second decoded message of the same period and
             text is the same message), while the QSO is active. Messages of other stations and of
             the own parity change nothing.
             The classing of his messages, taken alike by the first message and Call 1st
             (CL-010-01): his grid locator is a GridReceived, his signal report a
             SignalReportReceived, his R and signal report a RogerSignalReportReceived, his RRR or
             RR73 a RogersReceived, his 73 a SignoffReceived. Under naVHF, wwDigi and arrlDigi his
             grid locator counts as a signal report and his R and grid locator as an R and signal
             report; under fieldDay his Field Day QSO exchange counts as a signal report, with R
             as an R and signal report, and under rtty his RTTY Roundup QSO exchange likewise;
             under euVHF his EU VHF message likewise, which counts only from the other station's
             hash to the hash of the shack's callsign. Every other message counts as without an
             activity. His RRR, RR73 and 73 count so under every activity. A Field Day, RTTY
             Roundup or EU VHF QSO exchange under another activity than its own counts as no
             message.
             The reply rule: the QSO always goes on by itself; no setting switches it off.
             A counted message moves the QSO in replying, signalReport, rogerSignalReport, rogers
             or signoff to the state whose message answers it: his grid locator to signalReport,
             his signal report to rogerSignalReport, his R and signal report to rogers, his RRR
             or RR73 to signoff; in rogerSignalReport his 73 to signoff, and in rogers his 73
             completes the QSO once a Tx4 of the QSO has gone on the air (its TransmissionStarted
             came, tx4Sent), else takes it to signoff. Every other pair of state and message
             changes nothing, but his 73 at which an earlier QSO goes on (CL-010-34) takes a QSO in
             replying or signalReport to signoff. Under the Hound CL-024-04 says which counted
             messages move it.
             The counted messages of one period of his are taken together: each moves the QSO
             from the state it had before that period's first counted message, and the QSO takes
             the furthest of the states they give - calling, replying, signalReport,
             rogerSignalReport, rogers, signoff, completed in this order; a message that gives no
             new state gives the state before. So no message of a period takes back what another
             of the same period gave, and an earlier message he repeats in a later period steps
             the QSO back.
             The step the QSO gives receive (aPrioriContext) is WSJT-X's QSOProgress of its
             state: 0 in calling, 1 in replying, 2 in signalReport, 3 in rogerSignalReport, 4 in
             rogers, 5 in signoff and in logged, else 0.
             Every counted message enters the dialogue (CL-050-06); its signal report, brought
             into signalReportRange (a decoded message carries one of up to 231), or its contest
             QSO exchange becomes qsoExchangeRcvd.
             The QSO completes at the TransmissionStarted of its Tx5 in signoff or of its Tx4 RR73
             in rogers, at his 73 in rogers after its Tx4 went on the air, or under the Hound at
             the Fox's RR73 (CL-024-04): it sends CompletedQSO, is logged (CL-085-02) and
             messageToSend is absent. When a completion and a new state come at one event, the
             QSO completes.
             The decoded messages are those receive gives for each period ('CL-007-01'); transmit
             sends messageToSend in its periods ('CL-009-03'). */
        require 'CL-085-02' { in :>> qso = qso; }
        require 'CL-050-06' { in :>> qso = qso; }
        require 'CL-010-28' { in :>> qso = qso; }
        require 'CL-010-12' { in :>> qso = qso; }
        require 'CL-024-04' { in :>> qso = qso; }
        require 'CL-111-10' { in :>> qso = qso; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: DecodedMessageReaction.cpp, "
                + "planProcessMessage and the plan of the auto sequence; for the classing its "
                + "branch for a grid in the fourth word and its EU VHF, RTTY and Field Day "
                + "branches";
        }
        @DiffersFromSource {
            what = "WSJT-X has Auto Seq as a checkbox, and with it off the operator chooses "
                + "each next message; the station has no such setting and the QSO always goes "
                + "on by itself, since the operator's message commands are not taken "
                + "('CL-010-02').";
        }
        @DiffersFromSource {
            what = "WSJT-X answers his 73 in rogerSignalReport (its RogerReport) with Tx3 "
                + "again until its Tx watchdog halts it (DecodedMessageReaction.cpp, "
                + "planProcessMessage); the station answers it with one 73 and completes, by "
                + "the reply rule of 'CL-010-02' (in rogerSignalReport his 73 gives Tx5).";
        }
        @DiffersFromSource {
            what = "WSJT-X logs at his 73 in its RRR state also when its own RRR was never sent "
                + "(DecodedMessageReaction.cpp, planProcessMessage); the station completes at "
                + "his 73 in rogers only after its Tx4 went on the air, else sends its 73 and "
                + "completes then ('CL-010-02').";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp, the start "
                + "of a transmission: its first 73 or RR73 (m_sentFirst73) logs the QSO "
                + "(scheduleLogQso) and switches Tx off (auto_tx_mode)";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: QsoProgress.hpp (QSOProgress), "
                + "Protocol.md 3.5.7";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-010'> 'The QSO goes on' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def GoOnTrigger { enum otherStationMessage; enum started; }
        enum def GoOnState {
            enum inRogers; enum inReplying; enum inSignalReport; enum inRogerSignalReport;
            enum inSignoff;
        }
        enum def MessageKind {
            enum seventyThree; enum grid; enum report; enum rogerReport; enum roger; enum other;
        }
        enum def ClassingActivity {
            enum withoutActivity; enum gridQSOExchange; enum qsoExchangeFamily; enum euVHF;
            enum euVHFOtherHash;
        }
        enum def CountedMessage { enum fromOtherStation; enum notCounted; }
        enum def MessageBefore {
            enum present;
            enum absentAtLimit {
                doc /* The repetition limit has halted the sending ('CL-039-06'): the counted
                       message moves the QSO all the same, and messageToSend is present again; its
                       run: qsoState inReplying, messageKind report. */
            }
        }
        enum def SamePeriod {
            enum one;
            enum rogersThenReport {
                doc /* His RRR, then his signal report, both counted in one period: the QSO goes
                       to signoff; its run: qsoState inRogerSignalReport. */
            }
            enum reportThenRogers {
                doc /* His signal report, then his RRR, both counted in one period: the QSO goes
                       to signoff; its run: qsoState inRogerSignalReport. */
            }
        }
        in trigger : GoOnTrigger default GoOnTrigger::otherStationMessage {
            ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.messageToSendPort.transmissionStarted; }
        in qsoState : GoOnState default GoOnState::inRogers {
            ref :> qso.startPort.callStation; ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.aPrioriContext; }
        in messageKind : MessageKind default MessageKind::seventyThree {
            ref :> qso.decodedMessagePort.decodedMessage; }
        in tx4 : WsjtRustQSO::QSO::Tx4Form default WsjtRustQSO::QSO::Tx4Form::rrr { ref :> qso.tx4Form; }
        in messageBefore : MessageBefore default MessageBefore::present {
            ref :> qso.messageToSend; }
        in counted : CountedMessage default CountedMessage::fromOtherStation {
            ref :> qso.decodedMessagePort.decodedMessage; }
        in activity : ClassingActivity default ClassingActivity::withoutActivity {
            ref :> qso.activityInForce; }
        in tx4Sent : Boolean default true {
            ref :> qso.tx4Sent; ref :> qso.messageToSendPort.transmissionStarted; }
        in samePeriod : SamePeriod default SamePeriod::one {
            ref :> qso.decodedMessagePort.decodedMessage; }
        objective { verify 'CL-010-02'; }
    }

    requirement <'CL-050-06'> 'The dialogue of the QSO' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST enter each counted message of the other station and each of its own
             transmissions whose TransmissionStarted came in its dialogue, also while it calls CQ.
             An own transmission enters at its TransmissionStarted; the entries stand oldest
             first. A message equal to the newest entry of its direction counts that entry up,
             unless a new count closed that entry (CL-039-06); it keeps its first period and takes
             the latest SNR that is not absent. Only the newest dialogueLimits::maxEntries entries
             are kept; the oldest goes. The periods are those transmit sends in ('CL-009-03'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-050-006'> 'The dialogue' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def DialogueTrigger { enum otherStationMessage; enum ownTransmissionStarted; }
        enum def Repeat { enum 'new'; enum equalToNewest; }
        in dialogueEntry : DialogueTrigger default DialogueTrigger::otherStationMessage {
            ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.messageToSendPort.transmissionStarted; }
        in repeat : Repeat default Repeat::'new' { ref :> qso.dialogue; }
        objective { verify 'CL-050-06'; }
    }

    requirement <'CL-011-04'> 'The QSO ended' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST end only by its completion (CL-010-02) or by HaltQSO, and send
             nothing more once it is halted.
             Nothing else ends an active QSO: no StartCQ, no CallStation, no message of the other
             station or of another station, no halt of transmitting, no setting and no change of
             the operating strategy, the contest or activityInForce, with one exception: a CQ
             that runs when hound becomes activityInForce ends as by HaltQSO (CL-024-04). The
             controls give HaltQSO at the operator's Halt QSO; an emergency halt gives the QSO of
             every station one ('CL-008-20'); a station gives its QSO one when its slice stops
             being live and when it shuts down; Auto gives one over startPort when it leaves a
             station ('CL-097-04'). A CallStation
             while the QSO calls CQ ends no QSO: the QSO goes on with that station (CL-010-01).
             Nor does a StartCQ that starts a halted CQ anew: the new CQ takes its place
             (CL-111-02).
             HaltQSO ends an active QSO in halted: it is not logged, and messageToSend is absent.
             It ends no transmission on the air, which runs to its
             end unless a halt ends it ('CL-009-16'); nothing more is sent for the QSO unless it
             goes on when its station calls again (CL-010-34). HaltQSO in
             starting changes nothing. On entering logged or halted the QSO sends QSOEnded to
             the selector the station has then, Auto or the manual selector, with wasLogged true
             from logged and false from halted. From logged and from halted its life goes to
             starting at once, before its QSOEnded reaches the selector, so that the selector can
             give the next start; it has then nothing of the QSO that ended but its
             foxVerificationResult ('CL-024-07'), the unlogged QSOs it keeps to go on (CL-010-34)
             and what the station keeps:
             lastTransmissionStartMs and previousRr73Ms (CL-010-12), foxVerifiedMinuteMs
             ('CL-024-07') and ownParity (CL-010-11).
             The repetition limit (CL-039-06) ends nothing: an active QSO keeps its state, its
             other station, its messages and its dialogue. */
        require 'CL-010-03' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-008'> 'A QSO ended' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def EndTrigger { enum halt; enum haltByAuto; enum noEnd; enum otherCommand; }
        enum def EndState { enum notActive; enum inProgress; enum inCalling; }
        enum def TransmissionBefore { enum messageAbsent; enum messagePresent; }
        in trigger : EndTrigger default EndTrigger::halt {
            ref :> qso.haltQSOPort.haltQSO; ref :> qso.startPort.haltQSO;
            ref :> qso.startPort.callStation; ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.activityInForce; ref :> qso.startPort.qsoEnded; }
        in qsoState : EndState default EndState::notActive {
            ref :> qso.startPort.callStation; ref :> qso.startPort.startCQ; }
        in transmission : TransmissionBefore default TransmissionBefore::messageAbsent {
            ref :> qso.messageToSend; }
        objective { verify 'CL-011-04'; }
    }

    requirement <'CL-010-28'> 'The OtherStation\'s other QSO shown' {
        subject qso : WsjtRustQSO::QSO;
        doc /* While the QSO is active with an other station, it MUST keep whether he is in
             another QSO, and with whom (busyWith), as his decoded messages show it, and give the
             controls busyWith and his own callsign (haltQSOPort.otherCallsign) as they change;
             busyWith is absent at the start and ends with the QSO.
             He is busy from a decoded standard message from him to another callsign (a hashed
             callsign not filled with the shack's callsign is another; an unresolved hash too)
             that carries a grid locator, a signal report, an R and signal report or a contest QSO
             exchange. He stays busy, however long he is not decoded and also with a further
             station, until his RR73, RRR or 73 to another callsign, his CQ, QRZ or DE, his free
             text, or any message of his to the shack's callsign.
             His messages of one period (by periodStartMs) decide busyWith together, at the
             PeriodDecoded of that period (decodedMessagePort.periodDecoded): with a message of
             his to the shack's callsign among them he is not busy, whatever else they say; else
             the last of them that begins or ends a busy decides it. A period without a message
             of his, and one whose PeriodDecoded does not come, leaves busyWith as it is.
             A free text counts as his when it is decoded in a period of his parity within
             busyOtherStationLimits::freeTextHz of his last decoded message. busyWith gives the
             callsign he works as decoded, at most 13 characters, "<...>" for an unresolved hash.
             Under the Hound busyWith stays absent.
             The QSO goes on while he is busy. The decoded messages are those receive gives for
             each period ('CL-007-01'), and the PeriodDecoded of a period comes after them
             ('CL-008-03'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-014'> 'The OtherStation\'s other QSO' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def Ender {
            enum stillBusy; enum ended;
            enum toShackThenOther {
                doc /* In one period his message to the shack's callsign, then one of his to
                       another callsign: at that period's PeriodDecoded he is not busy. */
            }
            enum otherThenToShack {
                doc /* In one period his message to another callsign, then one of his to the
                       shack's callsign: at that period's PeriodDecoded he is not busy. */
            }
        }
        enum def OtherCallsign {
            doc /* The callsign the other station works (busyWith), not his own, which is
                   haltQSOPort.otherCallsign. */
            enum plainCallsign; enum unresolvedHash;
        }
        enum def OtherStationActivity { enum notHound; enum hound; }
        in ender : Ender default Ender::stillBusy {
            ref :> qso.decodedMessagePort.decodedMessage; ref :> qso.startPort.callStation;
            ref :> qso.decodedMessagePort.periodDecoded;
            ref :> qso.haltQSOPort.busyWith; ref :> qso.haltQSOPort.otherCallsign; }
        in otherCallsign : OtherCallsign default OtherCallsign::plainCallsign {
            ref :> qso.decodedMessagePort.decodedMessage; }
        in activity : OtherStationActivity default OtherStationActivity::notHound {
            ref :> qso.activityInForce; }
        objective { verify 'CL-010-28'; }
    }

    requirement <'CL-085-02'> 'A completed QSO handed to the log once' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST give the shack log each completed QSO once, as a CompletedQSO with a
             complete record.
             At its completion (CL-010-02) the QSO sends one CompletedQSO and is logged; a QSO
             that only called CQ, and a QSO halted that does not go on (CL-010-34), is never
             given.
             The record is the fields of CompletedQSO, named as ADIF names them ('CL-010-04'):
             'app_wsjtrust_contact_id' the QSO's identity, a random UUID of version 4 in lower
             case, a new one for each QSO, which one that goes on (CL-010-34) keeps; call the other
             station's callsign;
             gridsquare his grid locator; mode FT8, or MFSK with submode FT4, as operatingMode
             is; 'rst_sent' the signal report of the last transmitted Tx2 or Tx3 (RTTY Roundup:
             the 5n9 transmitted; EU VHF: the RS transmitted), 'rst_rcvd' likewise of the
             received, both absent under fieldDay; 'qso_date' (YYYYMMDD) and 'time_on' (HHMMSS)
             from the start, 'qso_date_off' and 'time_off' from the end, each in UTC by the shack
             time, the milliseconds cut off; freq the dial frequency receive gives
             (qsoReceivePort.actualDialFrequency) plus txOffset at the hand-over, in MHz with six
             decimals, and band that dial frequency's band in lower case (both absent while
             receive gives none); 'station_callsign' and 'my_gridsquare' the shack's callsign and
             grid locator, in capitals; operator and 'comment' the settings' operatorCallsign and
             qsoComment, 'tx_pwr' and 'prop_mode' the station's txPower and propagationMode, each
             absent while it is; the contest fields. The QSO writes no other field: name, the
             satellite's fields, 'freq_rx' and the QSL fields stay without a value.
             qsoExchangeSent is the QSO exchange of the last transmitted Tx2 or Tx3 as it went on
             the air: its words after the callsigns and the R; qsoExchangeRcvd that of his last
             counted message that carries one, written alike. The contest fields: under every
             activityInForce but none and hound, 'stx_string' is qsoExchangeSent and 'srx_string'
             qsoExchangeRcvd, each absent while the QSO has none; besides, a QSO exchange of a
             word and a serial gives stx or srx; fieldDay gives for the received QSO exchange
             'class' and 'arrl_sect'; rtty gives the 5n9 as 'rst_sent' and 'rst_rcvd', a contest
             serial as stx and srx in the four digits transmitted ('0001'), and 'state' of a
             received state or province; euVHF gives
             the four serial digits as stx and srx and the RS as 'rst_sent' and 'rst_rcvd'; naVHF,
             wwDigi and arrlDigi give the QSO with the grid locator and without signal reports.
             'contest_id' is, while a contest is selected (settingsPort.selectedContest), its
             adifContestId, else its id, by which a contest's QSOs are known ('CL-063-09',
             'CL-010-21'); without a contest it is ARRL-FIELD-DAY under fieldDay, and absent
             under every other activityInForce.
             The times: the start is taken once, at the first transmitted Tx2 or Tx3, whichever
             goes out first: the period of that Tx2, or one period before that Tx3; without
             either, the period of the first transmitted message, else the QSO's start; the end
             is the moment the QSO completes, and not before the start. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp, the "
                + "transmission of a message, set_dateTimeQSO (the start set once, at the first "
                + "Tx2 or Tx3), m_sentFirst73 and logQSOTimer; "
                + "widgets/mainwindow_slots.cpp, on_logQSOButton_clicked (the end at the "
                + "time of logging, not before the start)";
        }
        @DiffersFromSource {
            what = "WSJT-X's record carries a QSO exchange in STX_STRING and SRX_STRING only where "
                + "no other contest field takes it (to_adif in logbook/AdifQso.cpp); the "
                + "station's carries both QSO exchanges there under every special activity with a "
                + "QSO exchange, as transmitted and received, so that the external logs get "
                + "them as WSJT-X sends them ('CL-085-02').";
        }
        @DiffersFromSource {
            what = "WSJT-X writes CONTEST_ID only under Field Day; the QSO writes it under every "
                + "selected contest, by which ranking and the shack log know the contest's QSOs, "
                + "and for a contest without an ADIF Contest ID the contest file's id "
                + "('CL-085-02').";
        }
        @DiffersFromSource {
            what = "WSJT-X logs a completed QSO when the operator confirms it in its Log QSO "
                + "window, and by itself only with Log automatically under a contest; the "
                + "station has no such setting and gives every completed QSO to the shack log "
                + "at its completion ('CL-085-02').";
        }
        @DiffersFromSource {
            what = "WSJT-X's Log QSO window lets the operator write the name, the comment, the Tx "
                + "power, the propagation mode and the operator of each QSO before it is logged "
                + "(widgets/logqso.cpp); the QSO takes them from the settings and the station, "
                + "and the name from nothing ('CL-085-02').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-085-008'> 'A completed QSO handed over' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def LogActivity {
            enum withoutActivity; enum fieldDay; enum rttyState; enum rttySerial; enum euVHF;
            enum gridQSOExchange;
        }
        enum def LogStart {
            enum firstTx3; enum firstTx2; enum otherFirst;
            enum tx2AfterTx3 {
                doc /* A Tx3 goes out first and a Tx2 later, after a step back: the start is one
                       period before that Tx3. */
            }
        }
        in activity : LogActivity default LogActivity::withoutActivity {
            ref :> qso.activityInForce; ref :> qso.qsoExchangeSent; }
        in logStart : LogStart default LogStart::firstTx3 {
            ref :> qso.messageToSendPort.transmissionStarted;
            ref :> qso.shackTimePort.currentTimeMs; }
        in dialGiven : Boolean default true { ref :> qso.qsoReceivePort.actualDialFrequency; }
        in logFieldsSet : Boolean default true {
            ref :> qso.settingsPort.operatorCallsign; ref :> qso.settingsPort.qsoComment;
            ref :> qso.txPower; ref :> qso.propagationMode; }
        in contestSelected : Boolean default false {
            ref :> qso.settingsPort.selectedContest; }
        objective { verify 'CL-085-02'; }
    }

    requirement <'CL-010-03'> 'The requests of a QSO and their ends' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST hold messageToSend, the text of the message of its state, while it is
             active and sending, and take it away when its sending halts.
             messageToSend is present while the QSO is active, its message has a text, and neither
             the repetition limit (CL-039-06) nor a Hound's limit (CL-111-10) has halted it; it
             is absent in starting, logged and halted. When the state or the text changes,
             messageToSend changes with it; transmit sends it in its periods until it changes
             ('CL-009-03', 'CL-111-01').
             The sending halts, and messageToSend is absent, at HaltQSO (CL-011-04), at the
             repetition limit, then a Hound's limit, and at the completion (CL-010-02). When a
             halt and a new message come at one event, the halt is taken.
             A sending that the repetition limit or a Hound's limit has halted begins again only
             by a counted message (CL-010-02, CL-111-10) or a new start (CL-111-02): not when the
             Hound ends, when another activityInForce makes the message anew (CL-010-12) or when
             Auto is switched on, which gives such a QSO HaltQSO ('CL-097-04'). */
        require 'CL-039-06' { in :>> qso = qso; }
        require 'CL-111-10' { in :>> qso = qso; }
        require 'CL-010-02' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-004'> 'Requests and their ends' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def SendingEnd { enum completed; enum halt; }
        enum def RequestChange {
            enum unchanged; enum changed;
            enum changedAfterLimit {
                doc /* The repetition limit has halted the Hound's sending; then the Hound ends,
                       which makes the message anew, and Auto is switched on: messageToSend stays
                       absent to the HaltQSO; its run: sendingEnd halt. */
            }
        }
        in sendingEnd : SendingEnd default SendingEnd::completed {
            ref :> qso.haltQSOPort.haltQSO; ref :> qso.messageToSendPort.transmissionStarted; }
        in requestChange : RequestChange default RequestChange::unchanged {
            ref :> qso.messageToSend; ref :> qso.repetitionLimitReached;
            ref :> qso.activityInForce; ref :> qso.autoOn; }
        objective { verify 'CL-010-03'; }
    }

    requirement <'CL-111-02'> 'Transmission on by a start only' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST begin sending only at its start, a StartCQ or a CallStation, and answer
             a start that begins nothing with its reason.
             StartCQ starts calling CQ (cqStarted); a CallStation starts a QSO with the station of
             its received message (CL-010-01). From the start messageToSend is present
             (CL-010-03). Nothing else makes the QSO send: no decoded message, no setting, no
             halt, no Call 1st; how the sending of an active QSO begins again after a limit,
             CL-010-03 says.
             A StartCQ that comes while the QSO calls CQ and the repetition limit has halted its
             sending (repetitionLimitReached) starts the CQ anew, as in starting, in place of the
             halted one (cqStartedAnew), with no QSOEnded: it is a new QSO, with an empty dialogue,
             its messages made anew (CL-010-12) and a new count (CL-039-06), and it keeps
             ownParity and the offsets as every StartCQ does (CL-010-11). Every other StartCQ that
             comes while the QSO is active, with its CQ sending or with an other station, leaves
             the QSO as it is.
             While the station's slice is not live (qsoReceivePort.sliceLive false) the QSO takes
             no StartCQ and no CallStation, and none waits, so that nothing transmits by itself
             when the slice returns.
             A CallStation that comes while the QSO calls CQ starts the QSO with its station in
             place of the CQ (cqCall and the five beside it, CL-010-01), with no QSOEnded. While a
             QSO with a station is active the selectors give no start, but after its QSOEnded
             ('CL-010-29', 'CL-039-05'); a CallStation that came then would change nothing.
             Under the Hound StartCQ starts nothing: the Hound transmits no CQ. StartCQ also
             starts nothing without the shack's callsign or grid locator, and when the activity's
             messages to a station that answers could not be made (CL-010-12).
             The QSO answers a StartCQ or a CallStation that begins nothing at once with one
             StartRefused (startPort), with Auto on or off. Its reason is the first of these that
             applies, in this order, and the order counts: sliceNotLive;
             callsignOrGridUnusable without the shack's callsign or a grid locator of at least 4
             characters, under euVHF also with a grid locator not of 6 characters or a shack's
             callsign of more than 11; houndCallsNoCQ at a StartCQ under the Hound;
             stationNotCallable at a CallStation whose received message names no other station,
             the shack's own callsign or one the shack log's record does not allow (CL-010-01),
             or that the Hound does not take (CL-024-04); noQSOExchange under fieldDay or rtty
             without a qsoExchange or with one that is none of the activity's forms;
             contestSerialTooHigh only where a message of the QSO carries the contest serial, under
             euVHF and under rtty with the qsoExchange DX or #, and the serial is above what that
             message can carry (CL-010-12), also when the start's first message is one without it;
             callsignsNotSendable at every other CallStation whose messages cannot be made, as
             with both callsigns nonstandard, and at every other StartCQ when the activity's
             messages could be made to no station that could answer: under euVHF a shack's
             callsign of 11 characters starts the CQ, since a short callsign can answer it.
             houndCallsNoCQ and stationNotCallable cannot both
             apply, nor can noQSOExchange and contestSerialTooHigh.
             A CallStation that begins nothing while the QSO calls CQ is answered so too, and so is
             a StartCQ that begins nothing at a CQ the repetition limit has halted; the CQ stays
             as it is, a halted one halted. No StartRefused answers a start that begins, a StartCQ
             that comes while the CQ is sending, or a start that comes while a QSO with a station
             is active.
             A start takes the station's life to transmit, so that transmitting is allowed;
             transmit sends the message in its next own period, after a transmission still on the
             air ('CL-009-03'). What a start does to the repetition count is CL-039-06's, and to
             the Hound's calling limit CL-111-10's. */
        require 'CL-010-01' { in :>> qso = qso; }
        require 'CL-010-03' { in :>> qso = qso; }
        require 'CL-010-12' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-111-002'> 'Starts' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def StartTrigger { enum byCallStation; enum byStartCQ; enum notAStart; }
        enum def StartBefore {
            enum notActive; enum inProgress; enum inCalling;
            enum inCallingHalted {
                doc /* The repetition limit has halted the CQ. A StartCQ that begins makes
                       messageToSend present again, counted from 0, repetitionLimitReached false and
                       the dialogue empty, and neither a QSOEnded nor a StartRefused is given; its
                       run: trigger byStartCQ. */
            }
        }
        enum def StartBegunNothing {
            doc /* The start that begins nothing: a value named as a StartRefusal is the reason of
                   the one StartRefused given. */
            enum none { doc /* No start is refused, and no StartRefused is given. */ }
            enum sliceNotLive {
                doc /* The start does not wait: nothing transmits when the slice returns. */
            }
            enum callsignOrGridUnusable;
            enum houndCallsNoCQ { doc /* its run: trigger byStartCQ */ }
            enum stationNotCallable; enum noQSOExchange; enum contestSerialTooHigh;
            enum callsignsNotSendable;
            enum callDuringCQ {
                doc /* A CallStation that begins nothing while the QSO calls CQ: one StartRefused
                       is given, and the CQ goes on; its run: before inCalling. */
            }
            enum cqAtHaltedCQ {
                doc /* A StartCQ that begins nothing at a halted CQ, since fieldDay has become
                       activityInForce meanwhile and the station has no qsoExchange: one
                       StartRefused with noQSOExchange is given, messageToSend stays absent and
                       repetitionLimitReached true; its run: trigger byStartCQ, before
                       inCallingHalted. */
            }
        }
        in trigger : StartTrigger default StartTrigger::byCallStation {
            ref :> qso.startPort.callStation; ref :> qso.startPort.startCQ;
            ref :> qso.decodedMessagePort.decodedMessage; ref :> qso.activityInForce; }
        in before : StartBefore default StartBefore::notActive {
            ref :> qso.startPort.callStation; ref :> qso.startPort.startCQ;
            ref :> qso.startPort.qsoEnded; ref :> qso.messageToSend;
            ref :> qso.repetitionCount; ref :> qso.repetitionLimitReached;
            ref :> qso.dialogue; }
        in begunNothing : StartBegunNothing default StartBegunNothing::none {
            ref :> qso.startPort.startRefused; ref :> qso.qsoReceivePort.sliceLive;
            ref :> qso.settingsPort.callsign; ref :> qso.settingsPort.gridLocator;
            ref :> qso.activityInForce; ref :> qso.qsoExchange;
            ref :> qso.completedQSOPort.nextContestSerial; }
        objective { verify 'CL-111-02'; }
    }

    requirement <'CL-039-06'> 'The repetition limit' {
        subject qso : WsjtRustQSO::QSO;
        doc /* While Auto is off, the QSO MUST halt sending before a message would be
             transmitted more often than the repetition limit allows, without an emergency halt,
             and give the controls how often the message has been transmitted and may be, and that
             the limit has halted the sending.
             The limit is the shack's setting repetitionLimit; a limit lowered to the count or
             under it halts the sending at once.
             A new count (a different message, a new QSO, a start at which an earlier QSO goes on,
             CL-010-34) closes the newest own entry of the dialogue; the next transmission of the
             message opens a new entry, whose count starts at 1. The count of the message is the
             count of the newest own entry when it holds that message and is not closed, else 0. A
             message of the other station begins a new count only by changing the message or, after
             a halt of the Hound, by CL-111-10; settings and the received message of the start
             begin none.
             The transmission after the one that reaches the limit is never sent: messageToSend
             is absent from the TransmissionStarted whose count reaches the limit; that
             transmission finishes; the station's life stays as it is, and the QSO stays active,
             also while it calls CQ (CL-011-04). A message counted from the other station after
             it still changes the message: messageToSend is present again, and transmit sends it
             in its next own period, late in a period whose start window is open ('CL-009-02').
             So the QSO goes on by itself after the limit at each step of the reply rule
             (CL-010-02), without a start by the operator and whether callFirst is on or off: at
             his grid locator, signal report, R and signal report, RRR, RR73 and 73.
             Every QSO has the limit while autoOn is false, also while it calls CQ. While autoOn
             is true no repetition limit halts the sending: Auto's keys end what goes unanswered
             ('CL-097-04', 'CL-097-08').
             The QSO gives the controls repetitionCount and repetitionLimitReached (haltQSOPort)
             as they change. repetitionCount is present exactly while messageToSend is present and
             autoOn is false, also while the QSO calls CQ: transmissions is the count of the
             message, 0 before its first TransmissionStarted, and limit the setting
             repetitionLimit, each as it stands.
             repetitionLimitReached becomes true only when the repetition limit itself halts a
             sending that was going on (messageToSend present): at the TransmissionStarted whose
             count reaches the limit, or at once when the limit is lowered to the count or under
             it or autoOn becomes false with the count at or above the limit. It stays true until
             messageToSend is present again or the QSO ends, so also when the limit is raised and
             when the message is made anew while the sending stays halted (CL-010-03). It is false
             at the start of a QSO, and a sending a Hound's limit (CL-111-10) has halted leaves
             it false, also when repetitionLimit is then lowered to the count or under it, or
             autoOn becomes false. */
        @DiffersFromSource {
            what = "WSJT-X halts transmitting after a set number of minutes without "
                + "operator action (its Tx watchdog); the station halts after a set number of "
                + "transmissions of one message, CQ or any other, by the repetition limit of "
                + "'CL-039-06'.";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-008-001'> 'The repetition limit and its reset' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def LimitTrigger {
            enum limitReached; enum limitLoweredWhileWaiting; enum newCount; enum startFindingOff;
            enum limitRaisedAfterHalt {
                doc /* The repetition limit is raised after it has halted the sending: the sending
                       stays halted, and repetitionLimitReached stays true. */
            }
        }
        enum def Whose { enum runningQSO; enum callingCQ; }
        enum def AfterLimit {
            doc /* His message counted after the limit, and the state it reaches the QSO in. At each
                   value but none and seventyThreeInRogers messageToSend is present again, without a
                   start. */
            enum none;
            enum gridInReplying { doc /* The QSO goes on with Tx2. */ }
            enum reportInReplying { doc /* The QSO goes on with Tx3. */ }
            enum rogerReportInSignalReport { doc /* The QSO goes on with Tx4. */ }
            enum rrrInRogerSignalReport {
                doc /* The QSO goes on with Tx5 and is logged at its TransmissionStarted. */
            }
            enum rr73InRogerSignalReport { doc /* As rrrInRogerSignalReport. */ }
            enum seventyThreeInRogerSignalReport { doc /* As rrrInRogerSignalReport. */ }
            enum seventyThreeInRogers {
                doc /* The limit was reached with Tx4 RRR: the QSO completes, and messageToSend
                       stays absent. */
            }
        }
        enum def CallFirstThen {
            enum on;
            enum off { doc /* Its run: afterLimit reportInReplying. */ }
        }
        in trigger : LimitTrigger default LimitTrigger::limitReached {
            ref :> qso.messageToSendPort.transmissionStarted;
            ref :> qso.decodedMessagePort.decodedMessage; ref :> qso.messageToSend;
            ref :> qso.startPort.callStation; ref :> qso.settingsPort.repetitionLimit;
            ref :> qso.haltQSOPort.repetitionCount;
            ref :> qso.haltQSOPort.repetitionLimitReached; }
        in whose : Whose default Whose::runningQSO {
            ref :> qso.startPort.callStation; ref :> qso.startPort.startCQ; }
        in underAuto : Boolean default false { ref :> qso.autoOn; }
        in afterLimit : AfterLimit default AfterLimit::none {
            ref :> qso.decodedMessagePort.decodedMessage; ref :> qso.messageToSend;
            ref :> qso.repetitionLimitReached; ref :> qso.tx4Sent;
            ref :> qso.completedQSOPort.completedQSO; }
        in callFirst : CallFirstThen default CallFirstThen::on {
            ref :> qso.settingsPort.callFirst; }
        objective { verify 'CL-039-06'; }
    }

    requirement <'CL-010-11'> 'The Rx and Tx offsets, Hold Tx and Call 1st' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At a start with a station the QSO MUST ask receive to move the Rx offset onto the
             station a CallStation calls, take the Tx offset clear of his signals unless Auto
             chose it, and transmit in the parity opposite the other station's.
             A CallStation that starts the QSO asks receive (SetRxOffset) for the frequency of
             its received message, rounded; what receive takes, 'CL-006-10' says. Call 1st moves
             no Rx offset.
             A start with a station, by a CallStation that starts the QSO or by Call 1st, while
             autoOn is false and activityInForce is not hound, asks transmit (SetTxOffset), before
             its first transmission, for the offset TxOffsetChoice takes ('CL-039-09') clear of
             his signals - the frequencies of his messages decoded by then in the period of the
             received message, the received message among them - from the free slots receive gives
             it (qsoReceivePort.freeSlotStatus) and the current txOffset: for a call (forCall),
             the quietest candidate clear of him, while holdTx is off and the received message is
             not to the shack's callsign; for a call from a CQ (forCallFromCQ), the current Tx
             offset while it is clear of him, else the nearest candidate clear of him, while
             holdTx is on or the received message is to the shack's callsign, as at Call 1st. A
             choice equal to the current Tx offset, and no choice, asks nothing.
             While autoOn is true a start moves no Tx offset, whatever holdTx is: Auto chose it
             clear of him ('CL-039-09'). Under the Hound its rules hold (CL-024-04). StartCQ moves
             no offset.
             Nothing else of the QSO moves the Rx offset. The QSO moves the Tx offset only so, at
             Free ('CL-010-35') and under the Hound by its rules (CL-024-04).
             When the other station becomes busy, or busy with another callsign (busyWith,
             CL-010-28), the QSO asks for no offset, with holdTx on or off, with autoOn true or
             false, and also where his signal is within the clearance of the Tx offset
             ('CL-039-09'); what Auto itself moves, 'CL-097-05' and 'CL-097-13' say.
             The own parity (ownParity) is the parity of the periods the QSO transmits in, which
             it gives transmit. The station keeps it from one QSO to the next; it is odd at the
             shack's start. A start with a station sets it opposite the parity of the received
             message's period, by its periodStartMs; StartCQ keeps it. Messages of the other
             station count in the other parity (CL-010-02). Under the Hound it is odd
             (CL-024-04).
             Call 1st is the shack's setting callFirst (CL-010-01). */
        require 'CL-024-04' { in :>> qso = qso; }
        @DiffersFromSource {
            what = "WSJT-X halts the transmission when the other station answers another station "
                + "within 50 Hz of the Tx (stopTolerance in DecodedMessageReaction.cpp); the QSO "
                + "goes on and asks for no Tx offset ('CL-010-11').";
        }
        @DiffersFromSource {
            what = "WSJT-X moves its Tx frequency onto the station called unless Hold Tx is on or "
                + "his message is to the operator's callsign, and keeps it also on his signal; a "
                + "start with a station takes the Tx offset clear of his signals ('CL-010-11').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-009'> 'Offsets, Hold Tx and Call 1st' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def OffsetTrigger {
            enum selection;
            enum noSelection {
                doc /* A StartCQ: no offset moves. */
            }
            enum callFirst {
                doc /* Call 1st takes the station that answers the CQ: the Rx offset stays, and
                       the Tx offset moves to the nearest candidate clear of him; its run:
                       offsetMessage toShack, hisSignal withinClearanceOfTx. */
            }
            enum otherStationBusy {
                doc /* The other station becomes busy with another callsign, then with a further
                       one: no offset moves; its runs: the base run, and holdTxOn true, and
                       underAuto true, and hisSignal withinClearanceOfTx. */
            }
        }
        enum def OffsetMessage {
            enum notToShack;
            enum toShack {
                doc /* The received message is to the shack's callsign: the Tx offset stays while
                       it is clear of his signal. */
            }
            enum hound;
        }
        enum def HisSignal {
            enum clearOfTx;
            enum withinClearanceOfTx {
                doc /* His signal is within the clearance of the current Tx offset: at a start Hold
                       Tx moves it to the nearest candidate clear of him; its run: holdTxOn true.
                       */
            }
            enum twoSignals {
                doc /* Two signals of his in the period of the received message, one clear of the
                       current Tx offset and one within its clearance: the Tx offset moves clear of
                       both; its run: holdTxOn true. */
            }
        }
        in trigger : OffsetTrigger default OffsetTrigger::selection {
            ref :> qso.startPort.callStation; ref :> qso.startPort.startCQ;
            ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.qsoReceivePort.setRxOffset; ref :> qso.messageToSendPort.setTxOffset;
            ref :> qso.ownParity; ref :> qso.qsoReceivePort.freeSlotStatus;
            ref :> qso.decodedMessagePort.periodDecoded; }
        in holdTxOn : Boolean default false { ref :> qso.settingsPort.holdTx; }
        in underAuto : Boolean default false { ref :> qso.autoOn; }
        in offsetMessage : OffsetMessage default OffsetMessage::notToShack {
            ref :> qso.startPort.callStation; ref :> qso.activityInForce; }
        in hisSignal : HisSignal default HisSignal::clearOfTx {
            ref :> qso.decodedMessagePort.decodedMessage; ref :> qso.qsoReceivePort.freeSlotStatus;
            ref :> qso.messageToSendPort.setTxOffset; }
        objective { verify 'CL-010-11'; }
    }

    requirement <'CL-010-35'> 'The Tx offset moved to the quietest free slot' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At Free (MoveToFreeSlot via freeSlotMovePort), the QSO MUST move the Tx offset to the
             quietest free place that the signal of the current Tx offset does not overlap, or
             answer that there is none and move nothing (NoFreeSlot).
             The offset is the one TxOffsetChoice takes for it (forFreeSlot): the choice for a move
             ('CL-039-09'), in which a candidate counts only when its whole signal lies within one
             free slot (FreeSlotStatus::slots, 'CL-065-01'). So this choice never falls back to a
             candidate outside the free slots, whether a decoded station or its level keeps it out,
             and is never made by nearness.
             While the QSO has an other station, the choice is clear of each of his signals, by the
             clearance of 'CL-039-09'. His signals are here the offsets of every decoded message
             with his callsign as its sender, to whatever callsign, in his newest period. That is
             the period with the latest periodStartMs, not the one decoded last, among those of the
             received message of the start ('CL-010-11') and of all such messages decoded by the
             time of the request, before or after the start. So the period of the received message
             does not count once a message of his of a later period is decoded, also before the
             start, however many messages of other stations came since. A free text does not count,
             also where 'CL-010-28' takes it as his. A later period without a message of his
             changes nothing, and an older period of his does not count. During a CQ and without a
             QSO no clearance is kept.
             The QSO reads the free slots receive gives it (qsoReceivePort.freeSlotStatus) and
             txOffset at the moment it takes the request. With a choice it asks transmit once
             (SetTxOffset) and answers nothing. With none, also while receive gives no free slot
             status, it asks nothing and answers NoFreeSlot.
             It does so with holdTx on or off, with or without a QSO, during a CQ, during a
             transmission or a Tune, and under the Hound, whose own rules ('CL-024-04') go on after
             it. While autoOn is true it does nothing and answers nothing ('CL-119-09').
             The Rx offset, ownParity, messageToSend and the state of the QSO (life) stay as they
             are. From which transmission on the new Tx offset counts, 'CL-009-03' says.
             The Tx offset stays there until it is moved again; the starts and the Hound move it by
             their rules. */
        @CoderChoice { what = "his newest period by periodStartMs, not by the order of decoding"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-025'> 'The quietest free slot, or none' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def FreeSlotsGiven {
            enum severalFree {
                doc /* Several free slots, the quietest not the nearest, and a quieter offset beside
                       them that is not free, since a decoded station is on it. */
            }
            enum noneFree {
                doc /* No free slot at all: on some candidates a decoded station, their level at
                       most FreeSlotLimits::highestFreeLevelDb; on the others no decoded station,
                       but a level above it. */
            }
            enum onlyAtTxOffset {
                doc /* A free slot only where the signal of the current Tx offset is. */
            }
            enum notGiven { doc /* Receive gives no free slot status. */ }
        }
        enum def QSOAtRequest {
            enum noQSO;
            enum stationAtQuietest {
                doc /* The QSO has an other station whose signal is within the clearance of the
                       quietest free slot: the choice is the quietest one clear of him. */
            }
        }
        in freeSlotsGiven : FreeSlotsGiven default FreeSlotsGiven::severalFree {
            ref :> qso.freeSlotMovePort.moveToFreeSlot;
            ref :> qso.qsoReceivePort.freeSlotStatus; ref :> qso.messageToSendPort.txOffset;
            ref :> qso.messageToSendPort.setTxOffset; ref :> qso.freeSlotMovePort.noFreeSlot; }
        in qsoAtRequest : QSOAtRequest default QSOAtRequest::noQSO {
            ref :> qso.startPort.callStation; ref :> qso.aPrioriContext;
            ref :> qso.decodedMessagePort.decodedMessage; }
        in holdTxOn : Boolean default false { ref :> qso.settingsPort.holdTx; }
        in underAuto : Boolean default false { ref :> qso.autoOn; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> qso.operatingMode; }
        objective { verify 'CL-010-35'; }
    }

    verification <'TC-010-026'> 'A press of Free in the StationUI moves the Tx offset' {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 2; }
        in freeSlotThere : Boolean default true {
            doc /* False: NoFreeSlot comes back to the StationUI, and the Tx offset stays. */
            ref :> station.ui.waterfall.freeSlotMovePort.moveToFreeSlot;
            ref :> station.ui.waterfall.freeSlotMovePort.noFreeSlot;
            ref :> station.receive.freeSlotStatus; ref :> station.transmit.txOffset; }
        objective { verify 'CL-010-35' { subject :>> qso = station.qso; } }
    }

    requirement <'CL-024-04'> 'The Hound' {
        subject qso : WsjtRustQSO::QSO;
        doc /* While activityInForce is hound, the QSO MUST run as WSJT-X's Hound does,
             from the start of the Hound to its end ('CL-024-06').
             The Hound of WSJT-X, without automation: FT8 only; it transmits in the second
             period and transmits only Tx1 and Tx3; it transmits no CQ (CL-111-02).
             When hound becomes activityInForce ownParity becomes odd, a CQ that runs ends in
             halted as by HaltQSO (cqEndedByHound), and an active QSO with a station goes to
             replying unless it is in rogerSignalReport.
             A start gives Tx3 for a signal report to the shack's callsign and Tx1 for every
             other message. Of the counted messages only the Fox's signal report, which takes the
             QSO to rogerSignalReport, and his RR73 change the state.
             Its Tx offset follows its own rules: before a transmission of Tx1 while txOffset is
             below 999 Hz, the QSO asks transmit (SetTxOffset) for a random whole offset from 1000
             Hz to 2998 Hz, as WSJT-X's Hound draws it. After the Fox's signal report it asks for
             the Fox's frequency; at a repeated signal report of the Fox for 300 Hz above it (a
             Fox at or below 600 Hz) or 300 Hz below it, and at the next back for the Fox's
             frequency. A start on the Fox's signal report to the shack's callsign, which gives
             Tx3, asks for the Fox's frequency as after his report during the QSO, and counts as
             his first signal report for the rule of the repeated one. Every other start moves
             no Tx offset (CL-010-11).
             A CallStation starts nothing when the period of its received message starts at :15 or
             :45, or it is another Hound's R and signal report; a multi-message names no
             other station (CL-010-01). tx1Skip is false (CL-010-12).
             After the Fox's signal report, standard or inside a multi-message, Tx3 carries the
             SNR of the Fox's message. The Fox's RR73 to the shack's callsign, standard or inside
             a multi-message, completes the QSO in replying (foxRogersInReplying) as in
             rogerSignalReport (foxRogersReceived), and it is logged. An RRR of the Fox does not:
             in both the state stays, and nothing is logged.
             The Hound's limits are those of CL-111-10.
             While the Hound runs, each Fox's code among the decoded messages is checked
             (CL-024-07). The decoded messages are those receive gives for each period
             ('CL-007-01'). */
        require 'CL-111-10' { in :>> qso = qso; }
        require 'CL-024-07' { in :>> qso = qso; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: HoundTransmissionPolicy.cpp "
                + "(planClassicTxStart, planFoxReportReply); widgets/mainwindow.cpp, "
                + "hound_reply and the Hound's Tx frequency (bounded from 1000 to 2999)";
        }
        @CoderChoice { what = "the Tx offset at a start on the Fox's signal report"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-024-011'> 'A Hound works the Fox' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def FoxMessage {
            enum foxSignalReport;
            enum foxRr73 { doc /* After the Fox's signal report, in rogerSignalReport. */ }
            enum foxRr73InReplying;
            enum otherStationsRr73;
            enum foxRrr {
                doc /* The Fox's RRR to the shack's callsign, in replying and in rogerSignalReport:
                       the state stays, and nothing is logged. */
            }
        }
        enum def HoundStart {
            enum inForceBefore; enum becomesActive; enum becomesActiveTx3Due;
            enum becomesActiveDuringCQ;
        }
        enum def CalledOn {
            enum foxCQ;
            enum signalReportToShack {
                doc /* The start gives Tx3. */
            }
            enum otherToShack {
                doc /* A message to the shack's callsign that is no signal report: the start gives
                       Tx1. */
            }
        }
        enum def TxLow { enum atOrAbove999; enum below999; }
        enum def FoxRepeat { enum noRepeat; enum signalReportAgain; }
        enum def FoxHz { enum above600; enum atOrBelow600; }
        in fox : FoxMessage default FoxMessage::foxSignalReport {
            ref :> qso.decodedMessagePort.decodedMessage; }
        in txLow : TxLow default TxLow::atOrAbove999 {
            ref :> qso.messageToSendPort.txOffset; ref :> qso.messageToSendPort.setTxOffset; }
        in repeat : FoxRepeat default FoxRepeat::noRepeat {
            ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.messageToSendPort.setTxOffset; }
        in foxHz : FoxHz default FoxHz::above600 {
            ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.messageToSendPort.setTxOffset; }
        in houndStart : HoundStart default HoundStart::inForceBefore {
            ref :> qso.activityInForce; ref :> qso.startPort.qsoEnded; }
        in calledOn : CalledOn default CalledOn::foxCQ { ref :> qso.startPort.callStation; }
        objective { verify 'CL-024-04'; }
    }

    requirement <'CL-111-10'> 'The Hound\'s limits' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST halt a Hound's sending at its limits (houndLimits), and give the
             controls that one of them has halted it.
             While the Hound calls with Tx1, in replying, messageToSend is absent once the calling
             limit ends: it runs from the QSO's start, the latest one where an earlier QSO goes on
             (CL-010-34), or from when hound became activityInForce where that is later,
             houndLimits::callingMs long by the shack time. A new QSO, also one a CallStation
             starts during the limits (CL-111-02), runs its own limits.
             After the Fox's signal report the QSO stays in rogerSignalReport, and messageToSend
             is absent once the reply limit ends without the Fox's RR73: it runs from the moment
             the Fox's signal report is counted, houndLimits::replyPeriods periods of
             operatingMode long by the shack time, and the next signal report of the Fox starts
             it again. A signal report of the Fox counted after a limit, the repetition limit among
             them, moves the QSO all the same (CL-010-02), messageToSend is present again, and a
             new count begins, also when its Tx3 is the one sent before and also once the Hound
             has ended, with one exception: after the reply limit the QSO stands in
             rogerSignalReport already, and a signal report that gives the same Tx3 again starts
             the sending anew only while hound is activityInForce. Once the Hound has ended it
             changes nothing there.
             When the repetition limit halts the Hound's sending (CL-039-06) in rogerSignalReport,
             the QSO goes to replying at that halt (houndAtRepetitionLimit); no other limit moves
             it there. messageToSend stays absent until a counted message moves the QSO
             (CL-010-02).
             houndLimitReached (haltQSOPort) becomes true only when the calling limit or the reply
             limit itself halts a sending that was going on (messageToSend present). It stays true
             until messageToSend is present again or the QSO ends, so also when the Hound ends
             (CL-010-03), and it is false at the start of a QSO. It and repetitionLimitReached are
             never both true: the limit that halted first stays the cause, so a sending the
             repetition limit has halted leaves it false when a limit of the Hound ends later. */
        require 'CL-039-06' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-111-016'> 'The Hound halted at a limit' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 1; }
        enum def HoundTrigger {
            enum callingLimit { doc /* houndLimitReached becomes true. */ }
            enum replyLimit {
                doc /* The QSO stays in rogerSignalReport, and houndLimitReached becomes true; the
                       Fox's next signal report gives the same Tx3 again, counted from 1, and
                       houndLimitReached is false again. */
            }
            enum startDuringWait;
            enum repetitionLimit {
                doc /* Reached with Tx3: the QSO goes to replying and sends nothing, no Tx1
                       either, until the Fox's next signal report; that report gives the same Tx3
                       again, counted from 1. houndLimitReached stays false, also once the calling
                       limit ends. */
            }
            enum houndAfterStart {
                doc /* hound becomes activityInForce during a QSO: the calling limit runs from
                       then. */
            }
            enum reportAfterCallingLimit {
                doc /* messageToSend is present again, and houndLimitReached is false again. */
            }
            enum houndEndsAfterLimit {
                doc /* The Hound ends after the calling limit has halted the sending: messageToSend
                       stays absent and houndLimitReached true, until a message moves the QSO
                       (CL-010-02) or the QSO ends. */
            }
            enum houndEndsAfterReplyLimit {
                doc /* The Hound ends after the reply limit has halted the sending, and then the
                       same signal report comes again: the QSO stays in rogerSignalReport,
                       messageToSend absent and houndLimitReached true. */
            }
            enum houndEndsAfterRepetitionLimit {
                doc /* The Hound ends after the repetition limit has halted the sending of Tx3, and
                       then a signal report of the Fox is counted: the QSO goes from replying to
                       rogerSignalReport, and messageToSend is present, counted anew. */
            }
        }
        in trigger : HoundTrigger default HoundTrigger::callingLimit {
            ref :> qso.houndLimits; ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.messageToSend; ref :> qso.shackTimePort.currentTimeMs;
            ref :> qso.startPort.callStation; ref :> qso.activityInForce;
            ref :> qso.repetitionLimitReached; ref :> qso.haltQSOPort.houndLimitReached;
            ref :> qso.aPrioriContext; }
        objective { verify 'CL-111-10'; }
    }

    verification <'TC-010-028'>
    'What the QSO and the manual selector say reaches the StationUI'
    {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 2; }
        enum def ToldToStationUI {
            enum otherStationAndCount {
                doc /* otherCallsign, busyWith, repetitionCount and repetitionLimitReached come to
                       the controls as they change; before the QSO and after it the first three are
                       absent and repetitionLimitReached is false. */
            }
            enum houndLimitAndHeldCQ {
                doc /* In a Hound's QSO houndLimitReached becomes true at the limit, and false when
                       the QSO has ended. A CQ held in that QSO shows in the controls as
                       waitingStart; refused when it is given on, it shows as heldStartRefused until
                       the operator's next choice. */
            }
            enum startRefusedAtOnce {
                doc /* The operator's StationChosen in Band Activity and his StartCQ in the controls
                       each begin nothing: one StartRefused with its reason answers each, at the
                       place it came from alone. The next start that begins gets none. */
            }
        }
        in told : ToldToStationUI default ToldToStationUI::otherStationAndCount {
            ref :> station.ui.controls.haltQSOPort.otherCallsign;
            ref :> station.ui.controls.haltQSOPort.busyWith;
            ref :> station.ui.controls.haltQSOPort.repetitionCount;
            ref :> station.ui.controls.haltQSOPort.repetitionLimitReached;
            ref :> station.ui.controls.haltQSOPort.houndLimitReached;
            ref :> station.ui.controls.manualCQPort.startCQ;
            ref :> station.ui.controls.manualCQPort.startRefused;
            ref :> station.ui.controls.manualCQPort.waitingStart;
            ref :> station.ui.controls.manualCQPort.heldStartRefused;
            ref :> station.ui.bandActivity.manualChoicePort.stationChosen;
            ref :> station.ui.bandActivity.manualChoicePort.startRefused; }
        objective {
            verify 'CL-039-06' { subject :>> qso = station.qso; }
            verify 'CL-010-28' { subject :>> qso = station.qso; }
            verify 'CL-111-10' { subject :>> qso = station.qso; }
            verify WsjtRustManualSelectorRequirements::'CL-010-29' {
                subject :>> manualSelector = station.manualSelector; }
        }
    }

    requirement <'CL-024-07'> 'A Fox\'s code checked' {
        subject qso : WsjtRustQSO::QSO;
        doc /* While activityInForce is hound, the QSO MUST ask the Fox verifier for each Fox's
             code among the decoded messages whether the code is valid, and keep what the Fox
             verifier says (foxVerificationResult, houndVerified).
             Each query names the station, not WSJT-X, in its User-Agent, as the station's other
             requests to a service on the internet do. It goes by the scheme of the URL: for an
             https address over HTTPS, and the QSO checks the Fox verifier's certificate, a query
             whose certificate fails the check giving the Fox as not verified, as one whose Fox
             verifier cannot be reached; for an http address, which foxVerificationURL allows,
             over HTTP without TLS.
             A code is in a decoded message: a free text of a Fox, its callsign of 2 to 6 letters
             and digits, a full halt and six digits ('K8R.920749'), or the verification of a
             SuperFox, '$VERIFY$', its callsign of 2 to 13 letters, digits and slashes and six
             digits ('CL-007-16'). A code 000000 is asked nothing. For each other code the QSO
             sends one FoxVerificationQuery, at once; a code decoded again in the same period with
             the same text is asked once. Nothing else goes to the Fox verifier, and
             nothing goes there while another activity is in force.
             A FoxVerificationQuery carries the Fox's callsign (foxCallsign), the period start of
             the code's message (periodStartUTC) and the code; it is one HTTP GET of
             <URL>/check/<callsign>/<time>/<code>.text, URL the shack's setting
             foxVerificationURL (blank, it is its first value), the callsign percent-encoded,
             the time the UTC date of the shack time and the hour, minute and second of the
             period start of the code's message, written YYYY-MM-DDThh:mm:ssZ, the code its six
             digits; with the headers User-Agent
             "wsjt-rust/<version> (+https://github.com/SensorsIot/wsjtx-rust)", where <version> is
             the version of the program, and Accept for any media type. A redirect is followed
             unless it leads from https to http. Nothing else is sent. Each query goes on a
             request of its own, and its answer comes on it; several may be open.
             A FoxVerificationAnswer carries its query, the HTTP status and the first 1024 bytes
             of the body. One with a status from 200 to 299 whose body ends with ' VERIFIED'
             gives verified, one whose body ends with ' INVALID' gives invalid: each such answer
             adds one result to foxVerificationResult, in the order the answers come, with the
             Fox's callsign, the period start of the code's message and its offset (750 Hz for a
             SuperFox, else the frequency of the code's message, rounded). Every other answer, an
             error of the connection, a certificate that fails the check and no answer within
             foxVerificationLimits::answerMaxMs change nothing and are shown nowhere. An answer
             that comes after the Hound has ended adds no result and does not set
             foxVerifiedMinuteMs.
             The QSO keeps the results of the latest period of each parity that has one, the
             period being that of the code's message: a result of a later period takes the place
             of those of the earlier one of its parity, an answer for an earlier period than the
             one kept of its parity adds nothing, and the results of one period all stay. The end
             of a QSO takes none away: the QSO that follows has them. There is none at the
             shack's start.
             At each verified answer, also one that adds no result, the QSO sets
             foxVerifiedMinuteMs to the start of the UTC minute of the shack time it came in; the
             station keeps it from one QSO to the next, absent at the shack's start and from when
             the Hound ends (CL-024-04).
             houndVerified is true while the shack time is in that minute or the next one: from
             a verified answer until the first whole UTC minute before which no verified answer
             came in the minute. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp "
                + "processSFoxVerification, handleVerifyMsg, on_the_minute and "
                + "updateHoundVerificationStyle (m_houndVerified); Network/FoxVerifier.cpp "
                + "(formatDecodeMessage, httpFinished, the transfer timeout)";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/FoxVerifier.cpp (the URL, the "
                + "headers, NoLessSafeRedirectPolicy); OTPUrl of Configuration.cpp, "
                + "FOXVERIFIER_DEFAULT_BASE_URL of Network/FoxVerifier.hpp";
        }
        @DiffersFromSource {
            what = "WSJT-X writes the verified or invalid line into its decoded text and into "
                + "ALL.TXT; the station keeps the answer in the QSO's foxVerificationResult "
                + "('CL-024-07').";
        }
        @DiffersFromSource {
            what = "WSJT-X ignores errors of the service's certificate (ignoreSslErrors in "
                + "Network/FoxVerifier.cpp); the station checks it, and a failed check gives "
                + "the Fox as not verified ('CL-024-07').";
        }
        @DiffersFromSource {
            what = "WSJT-X sends its own User-Agent (http_user_agent: WSJT-X, its version and "
                + "the platform); the station sends the User-Agent of its other requests to a "
                + "service, since it is not WSJT-X ('CL-024-07').";
        }
        @CoderChoice { what = "a code decoded again in the same period with the same text"; }
        @CoderChoice { what = "an answer that comes after the Hound has ended"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-024-016'> 'A Fox\'s code checked by the service' {
        subject qso : WsjtRustQSO::QSO;
        @CaseLevel { level = 3; }
        enum def CodeForm { enum superFox; enum foxFreeText; enum zeroCode; }
        enum def ServiceAnswer { enum verified; enum invalid; enum nothingShown; }
        enum def CheckActivity { enum hound; enum notHound; }
        enum def SinceVerified { enum withinMinute; enum minutePassed; }
        enum def ResultKept {
            enum none;
            enum ofOtherParity { doc /* Both results are kept. */ }
            enum ofSamePeriod { doc /* Both are kept, in the order the answers came. */ }
            enum ofEarlierPeriod {
                doc /* The result kept is of an earlier period of the same parity: the new one takes
                       its place. */
            }
            enum ofLaterPeriod {
                doc /* The answer is for an earlier period of the same parity than the result kept:
                       it adds nothing, and houndVerified and foxVerifiedMinuteMs follow it. */
            }
            enum qsoEndsAfter {
                doc /* The QSO ends after the result: the QSO that follows has it. */
            }
        }
        in form : CodeForm default CodeForm::superFox {
            ref :> qso.decodedMessagePort.decodedMessage; }
        in serviceAnswer : ServiceAnswer default ServiceAnswer::verified {
            ref :> qso.foxVerificationPort.answer; }
        in activity : CheckActivity default CheckActivity::hound { ref :> qso.activityInForce; }
        in since : SinceVerified default SinceVerified::withinMinute {
            ref :> qso.houndVerified; ref :> qso.foxVerifiedMinuteMs;
            ref :> qso.shackTimePort.currentTimeMs; }
        in resultKept : ResultKept default ResultKept::none {
            doc /* The result the QSO keeps when the answer comes. */
            ref :> qso.foxVerificationResult; ref :> qso.startPort.qsoEnded; }
        objective { verify 'CL-024-07'; }
    }
}
