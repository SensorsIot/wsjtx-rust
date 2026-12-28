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
             stays halted (CL-010-03). A change of the shack's grid locator changes the
             messages of the next QSO; an active QSO keeps its messages.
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
        enum def MessageChange {
            enum noChange; enum activityChanged; enum changedCannotMake;
            enum gridLocatorChanged {
                doc /* The shack's grid locator changes during the QSO: its messages stay, and those
                       of the next QSO carry the new one. */
            }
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
            ref :> qso.settingsPort.gridLocator;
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
        doc /* The QSO MUST take its other station from the received message of a CallStation and
             from nothing else.
             A CallStation in starting starts the QSO with the station of its received message as
             otherStation. A received message that names no other station (no standard,
             nonstandard, Field Day, RTTY Roundup or EU VHF message with a callsign as the other
             station; a hashed callsign not resolved; a DXpedition message) starts nothing.
             Without the shack's callsign or a grid locator of at least 4 characters nothing
             starts. The shack's own callsign as the other station, and a callsign the shack log's
             record does not allow ('CL-010-04'), start nothing.
             A start whose messages cannot be made (CL-010-12) starts nothing. A QSO that does not
             start stays in starting and answers with the reason (CL-111-02).
             A CallStation that comes while the QSO is active, calling CQ or with a station, starts
             the QSO with its station in place of what runs, as in starting (callInPlace and the
             five beside it, CL-111-02).
             A decoded message changes nothing while the QSO calls CQ, whoever answers and whatever
             the message carries: a station that answers is called by a CallStation.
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
             callsign lets that QSO go on, with its dialogue and what else CL-010-34 says. Where one
             with him was logged, a CallStation on his R and signal report, RRR or RR73 starts no
             QSO but answers him once, and one on his 73 starts nothing, as CL-010-42 says. This
             does not hold where the active QSO with him goes on at that message (CL-010-34).
             A station that cannot transmit starts QSOs as any other.
             Under the Hound CL-024-04 says which CallStation starts nothing and which first
             message the others give. */
        require 'CL-010-12' { in :>> qso = qso; }
        require 'CL-010-02' { in :>> qso = qso; }
        require 'CL-010-11' { in :>> qso = qso; }
        require 'CL-010-34' { in :>> qso = qso; }
        require 'CL-010-42' { in :>> qso = qso; }
        @DiffersFromSource {
            what = "WSJT-X's Call 1st answers by itself the first station that answers its CQ "
                + "(isDirectAutoRespondCandidate in AutoRespondPeriod.cpp); the QSO takes no "
                + "station by itself: it is called by a start, the rule of 'CL-010-01'.";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-34'> 'An unlogged QSO goes on at a start on its station\'s message' {
        subject qso : WsjtRustQSO::QSO;
        doc /* When a start is given on a message to the shack's callsign of a station whose QSO
             with the station ended unlogged, or when he goes on with that QSO in a new one, the
             QSO MUST go on as the earlier QSO, so that nothing of it is lost.
             His message alone starts nothing (CL-111-02).
             The QSO keeps each QSO with an other station that ends unlogged, whatever ended it
             (CL-011-04), for unloggedQSOLimits::keptMinutes by the shack time from that end; at
             exactly that time it still goes on, later no more.
             Several are kept at the same time, none beyond the shack's run. A CQ without an
             other station is not kept, and a logged QSO never goes on. Where one with him is
             remembered after which his repeat could be answered now (CL-010-42), and it ended no
             earlier than the kept one, his R and signal report, RRR, RR73 or 73 does not let the
             kept one go on; an active one is not held back by it.
             A kept QSO goes on at a start by CallStation, and so does the active one whose place
             the start takes, also where its end would complete it (CL-010-02), when all of these
             hold: the received message is to the shack's callsign and from the callsign of the
             kept QSO's other station; operatingMode, activityInForce and the contest are those at
             its end; the band is its band. Where both a kept one and the active one with him
             could, the active one goes on, unless only the kept one's dialogue holds a message of
             his to the shack's callsign. The contest is the same when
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
             the contest serial it has sent, tx4Sent, tx4Completed, the number of its Tx4 that
             CL-010-42 counts, the messages of his it has counted (CL-010-02) and its dialogue.
             Every message that carries a contest serial carries the one sent, with no second
             ContestSerialSent (CL-010-12). Of a CQ that ran before the start it has nothing.
             A new QSO that goes on as the earlier one keeps its own grid locator,
             qsoExchangeSent and contest serial sent where it has them; its transmissions and its
             dialogue follow the earlier ones, and its busyWith, its offsets and its limits go on.
             The grid locator, the signal report or the QSO exchange in the received message takes
             the place of the one it has; what the message does not carry stays. The received
             message enters the dialogue as a counted message does (CL-050-06), unless the earlier
             QSO has counted it.
             When a start lets it go on, everything else is as at every start: the first message
             and the signal report the QSO sends, by the received message (CL-010-01), its messages
             made anew (CL-010-12), the offsets and the own parity (CL-010-11), busyWith absent
             (CL-010-28) and the Hound's limits (CL-111-10).
             While a QSO that goes on is active it is not kept; when it ends unlogged again it is
             kept anew, from that end.
             Of the QSOs with the same other station, band, OperatingMode, activityInForce and
             contest one is kept: the one that ended last, but an earlier one, with the time from
             its own end, where its dialogue holds a message of his and that of the last holds
             none. When a QSO is logged, the one kept with all five the same is dropped.
             keptCallsigns holds an entry with wasLogged false for each other station whose kept QSO
             would go on at a start now on a message of his to the shack's callsign; it changes with
             each of the conditions, the time among them. A callsign stands in it once: where his
             repeat after a logged QSO could be answered too (CL-010-42), the QSO of the two that
             ended later counts alone, and the logged one where both ended at the same time. */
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
        @CoderChoice { what = "a QSO is kept whatever ended it unlogged, a CQ alone never"; }
        @CoderChoice { what = "the band by receive's dial frequency, a new QSO without one"; }
        @CoderChoice { what = "keptMinutes, and going on at exactly its end"; }
        @CoderChoice { what = "going on at a start during a CQ, without what the CQ sent"; }
        @CoderChoice { what = "which of two unlogged QSOs with the same station is kept"; }
        @CoderChoice { what = "a kept QSO dropped when a QSO with the same station is logged"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-42'> 'A repeat after a logged QSO answered once' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At a CallStation on a message by which the other station of a logged QSO shows that
             he did not copy the shack's last one, the QSO MUST send him that message once more, as
             an answer that is no QSO.
             He shows it by his R and signal report, RRR or RR73 to the shack's callsign, by the
             classing of CL-010-02: here his repeat. The answer is Tx4 at his R and signal report
             and Tx5 at his RRR or RR73 (CL-010-12).
             The QSO remembers each logged QSO until the shack ends: the other station's
             callsign, the band and the OperatingMode, and with them the number of answers for it.
             The number begins at 0; for a QSO completed at its end because a Tx4 RRR of it had
             gone out to its end (tx4Completed, CL-010-02), at the number of its Tx4 transmissions:
             the first counts in any case, each later one only when his R and signal report was
             decoded in the period directly before it. A new logged QSO with the same three takes
             the place of the earlier one. One completed under the Hound is not remembered: the
             Hound sends no RR73 or 73.
             A repeat is answered, however long after that QSO it comes, when all of these hold: it
             is from the callsign of the remembered QSO's other station; the band and
             operatingMode are those of that QSO, the band judged as CL-010-34 judges it;
             activityInForce is not hound; no active QSO with him goes on at it (CL-010-34),
             whenever the logged one ended; and no kept unlogged QSO with him that would go on at
             it ended later. Where one of the last two fails, that QSO goes on instead. A
             CallStation on his 73 at which all of them hold begins nothing: its StartRefused has
             the reason alreadyLogged (CL-111-02).
             The offsets, the own parity and the refusals are those of every start with a station
             (CL-010-11, CL-111-02). As every start, the answer takes the place of a CQ or of a QSO
             with a station (answerInPlace, CL-011-04).
             The answer waits in starting. messageToSend is present until its TransmissionStarted,
             at which the number of answers rises by one, then absent; HaltQSO, another start that
             begins and hound becoming activityInForce take it away before that. No message of his
             and no silence changes it, and each further answer needs a new CallStation.
             It has no other station and no entry in the dialogue, gives no QSOEnded, and nothing of
             it is kept. While it waits aPrioriContext.qsoActive is true, by which the station may
             transmit, and qsoInProgress is false: nothing is counted for it, and CL-010-41 does not
             end it.
             A QSO begun on any other message of his is a new one, but where an unlogged one goes on
             (CL-010-34); whether it is logged at its completion, CL-085-02 says.
             keptCallsigns holds an entry with wasLogged true and the number of answers for each
             station whose RR73 to the shack's callsign a start would answer now, beside the entries
             of CL-010-34; it changes with that number and with each of the conditions. The
             condition on the active QSO is left aside here: the entry stays while a further QSO
             with him is active. */
        @CoderChoice { what = "the logged QSO before an unlogged one that ended at the same time"; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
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
             One message counts without the callsigns: in rogerSignalReport, rogers or signoff,
             while activityInForce is not hound, a decoded free text with the word 73 or RR73 is
             taken as his 73 when it is decoded in a period of the parity opposite ownParity and
             its frequency is within the tolerance of WSJT-X of the Rx offset
             (qsoReceivePort.rxOffset) or of the Tx offset (messageToSendPort.txOffset). The state
             meant is the one before that period's first counted message, as for every message of
             the period. Every rule of a counted 73 holds for it. No other free text counts.
             The classing of his messages, taken alike by the first message (CL-010-01): his grid
             locator is a GridReceived, his signal report a SignalReportReceived, his R and signal
             report a RogerSignalReportReceived, his RRR or RR73 a RogersReceived, his 73 a
             SignoffReceived. Under naVHF, wwDigi and arrlDigi his grid locator counts as a signal
             report and his R and grid locator as an R and signal report; under fieldDay his Field
             Day QSO exchange counts as a signal report, with R as an R and signal report, and
             under rtty his RTTY Roundup QSO exchange likewise;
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
             in rogers, at his 73 in rogers after its Tx4 went on the air, under the Hound at
             the Fox's RR73 (CL-024-04), or, in rogers once a Tx4 RRR of it has gone out to its end
             (tx4Completed), at its end, whatever ends it (CL-011-04): it sends CompletedQSO, but
             where CL-085-02 says none, goes to logged, and messageToSend is absent. A Tx4 still on
             the air when the QSO ends does not count. A start at which the QSO goes on (CL-010-34)
             is no end. When a completion and a new state come at one event, the QSO completes.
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
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: DecodedMessageReaction.cpp, "
                + "isAcceptableFreeText73 and withinTolerance of planAutoSequence, for a 73 in a "
                + "free text and its tolerance";
        }
        @DiffersFromSource {
            what = "WSJT-X sequences the messages while a checkbox is on, and with it off the "
                + "operator chooses each; the station has no such setting and the QSO always goes "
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
        @DiffersFromSource {
            what = "WSJT-X leaves it to the operator to log with Log QSO a QSO whose RRR gets no "
                + "73; the QSO logs it by itself at its end ('CL-010-02').";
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
        enum def GoOnTrigger { enum otherStationMessage; enum started; }
        enum def GoOnState {
            enum inRogers; enum inReplying; enum inSignalReport; enum inRogerSignalReport;
            enum inSignoff;
        }
        enum def MessageKind {
            enum seventyThree; enum grid; enum report; enum rogerReport; enum roger; enum other;
            enum freeText73 {
                doc /* A free text with 73, far from the Rx offset: at the exact limit of the
                       tolerance from the Tx offset the QSO goes to signoff, 1 Hz further away
                       nothing changes; its run: qsoState inRogerSignalReport. */
            }
        }
        enum def ClassingActivity {
            enum withoutActivity; enum gridQSOExchange; enum qsoExchangeFamily; enum euVHF;
            enum euVHFOtherHash;
            enum hound {
                doc /* Its run: messageBefore absentAtLimit, qsoState inReplying, messageKind
                       report. */
            }
        }
        enum def CountedMessage { enum fromOtherStation; enum notCounted; }
        enum def MessageBefore {
            enum present;
            enum absentAtLimit {
                doc /* The Hound's calling limit has halted the sending (CL-111-10): the Fox's
                       signal report moves the QSO all the same, and messageToSend is present
                       again; its run: activity hound, qsoState inReplying, messageKind report. */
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
            ref :> qso.decodedMessagePort.decodedMessage;
            ref :> qso.qsoReceivePort.rxOffset; ref :> qso.messageToSendPort.txOffset; }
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
             transmissions whose TransmissionStarted came in its dialogue, also while it calls CQ,
             but no answer to a repeat after a logged QSO (CL-010-42).
             An own transmission enters at its TransmissionStarted; the entries stand oldest
             first. A message equal to the newest entry of its direction always counts that entry
             up; it keeps its first period and takes the latest SNR that is not absent. Only the
             newest dialogueLimits::maxEntries entries are kept; the oldest goes. The periods are
             those transmit sends in ('CL-009-03'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-011-04'> 'The QSO ended' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST end only by its completion (CL-010-02), by itself as CL-010-41 says, by
             HaltQSO or by a start that begins in its place (CL-111-02), and send nothing more once
             it has ended without a new start.
             Nothing else ends an active QSO: no start that begins nothing, no message of the
             other station or of another station, no halt of transmitting, no setting and no
             change of the operating strategy, the contest or activityInForce, with one
             exception: a CQ that runs when hound becomes activityInForce ends as by HaltQSO
             (CL-024-04). The controls give HaltQSO at the operator's Halt QSO; an emergency halt
             gives the QSO of every station one ('CL-008-20'); a station gives its QSO one when
             its slice stops being live and when it shuts down.
             A QSO that ends otherwise than by its completion is not logged; which ends complete it,
             CL-010-02 says. No end of a QSO ends a transmission on the air, which runs to its end
             unless a halt ends it ('CL-009-16'); nothing more is sent for the QSO unless a start
             lets it go on (CL-010-34). HaltQSO in starting changes nothing but that it takes away
             an answer that waits (CL-010-42).
             A start that begins while a QSO with a station is active, and at which it does not go
             on (CL-010-34), ends that QSO as HaltQSO does, the CompletedQSO of one it completes,
             if any (CL-085-02), sent first, but without logged or halted and without a QSOEnded,
             since what it begins stands in its place. A CallStation that begins while the QSO
             calls CQ takes the place of the CQ likewise.
             At every other end the QSO sends QSOEnded to each part that gives it starts
             (startPort), after the CompletedQSO where it sends one, and howEnded says how: logged
             at its completion, whatever ended it; else givenUp when its station is given up
             (CL-010-45), cqCallsMade when the CQ has made its calls (CL-010-41), and
             halted at all else. Its periodStartMs is the start of the period of the list at which
             the QSO ended, of his message that completed it, or of the own transmission whose
             TransmissionStarted completed it or ended the CQ; it is absent where none of these
             did, as at a HaltQSO or when receive turns not ready.
             From logged, givenUp, cqCallsMade and halted its life goes to starting at once, before
             its QSOEnded arrives, so that the next start can be given; it has then nothing of the
             QSO that ended but left (CL-010-46), its foxVerificationResult ('CL-024-07'), the
             unlogged QSOs it keeps to go on (CL-010-34), the logged ones it remembers (CL-010-42)
             and what the station keeps: lastTransmissionStartMs and previousRr73Ms (CL-010-12),
             foxVerifiedMinuteMs ('CL-024-07') and ownParity (CL-010-11). */
        require 'CL-010-03' { in :>> qso = qso; }
        require 'CL-010-41' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-045'> 'A QSO whose RRR went out is logged at its end without a 73' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def Course {
            doc /* What the periods and the operator bring after his R and signal report, and what
                   is sent and logged. In FT8. */
            enum silentAfterRRR {
                doc /* Auto is off. The operator calls CQ, a station answers, and he double-clicks
                       it. RRR goes out, and the station is silent. While RRR goes on nothing is
                       logged. At the giving up the shack log holds one record with both signal
                       reports, the external log has got it once, and left is absent. Then his 73
                       comes: nothing begins, and there is no second record. Then his R and signal
                       report: at the double-click RRR goes to him once, and there is still one
                       record. */
            }
            enum repeatsToTheEnd {
                doc /* Auto is on. He repeats his R and signal report in every period: RRR goes
                       leaveCalls times, one record is made at the giving up, and Auto sends him
                       nothing more though he goes on. */
            }
            enum callsCQThenRepeats {
                doc /* Auto is on, under a selected contest whose QSO exchange is not the signal
                       report alone. After the first RRR he calls CQ until he is given up: one
                       record, with both QSO exchanges. Then he sends his R and QSO exchange again:
                       Auto answers with RRR, and there is no second record. */
            }
            enum otherStationThenHaltQSO {
                doc /* Auto is off. After a complete RRR the operator double-clicks his repeated R
                       and signal report: the QSO goes on, and nothing is logged. Then he
                       double-clicks another station: the first QSO is logged at that moment, and
                       the other station is called at once. With that one Halt QSO comes during the
                       first RRR, which runs to its end: nothing is logged. At a double-click on his
                       R and signal report that QSO goes on; after a complete RRR, Halt QSO logs it
                       at once. Then the operator double-clicks that station's CQ, and a second QSO
                       with him begins. In it he answers with his grid locator, the shack sends its
                       signal report, and then he sends his R and signal report, by which it reaches
                       RRR. After a complete RRR he repeats his R and signal report, and the
                       operator double-clicks that: the second QSO goes on, and nothing more is
                       logged. Halt QSO then logs it: the second record with that station, the third
                       of the course. */
            }
            enum closedAfterRRR {
                doc /* The operator confirms the closing after a complete RRR: the QSO is in the
                       shack log's file at the end. */
            }
            enum rrrCutOff {
                doc /* The radio's CAT link goes during the first RRR, which is cut off; then Halt
                       QSO: nothing is logged. */
            }
        }
        in course : Course default Course::silentAfterRRR {
            ref :> shack.stations.receive.decodingPort.decodedMessage;
            ref :> shack.stations.receive.decodingPort.periodDecoded;
            ref :> shack.stations.ui.controls.manualCQPort.startCQ;
            ref :> shack.stations.ui.bandActivity.manualChoicePort.stationChosen;
            ref :> shack.stations.ui.controls.haltQSOPort.haltQSO;
            ref :> shack.stations.ui.controls.haltQSOPort.left;
            ref :> shack.stations.autoPort.setAuto;
            ref :> shack.stations.settingsPort.selectedContest;
            ref :> shack.stations.transmit.transmitterSlicePort.transmitterRefused;
            ref :> shack.stations.qso.messageToSend; ref :> shack.shackLifePort.shackCloseAnswer;
            ref :> shack.shackLog.records; ref :> shack.shackLog.externalLogPort.completedQSO; }
        objective {
            verify 'CL-010-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-011-04' { subject :>> qso = shack.stations.qso; }
            verify 'CL-085-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-34' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-41' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-42' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-46' { subject :>> qso = shack.stations.qso; }
            verify 'CL-111-02' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustTransmitRequirements::'CL-009-03' {
                subject :>> transmit = shack.stations.transmit; }
        }
    }

    verification <'TC-010-049'> 'A late message of a logged QSO gives no second log entry' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def Course {
            doc /* Which message of the logged QSO comes late, and what the operator does. In FT8,
                   Auto is off and there is no activity. Each course begins with a logged QSO with
                   the other station, meant by he. */
            enum rr73AfterCQ {
                doc /* The operator double-clicks his CQ. Before the shack has sent, his RR73 comes
                       again: 73 goes out once, and the shack log keeps one record. He calls CQ
                       again and is double-clicked, Tx1 goes out, his RR73 comes, and the operator
                       double-clicks that: 73 goes out, and there is still one record. Then he is
                       called on his CQ once more, and this time both signal reports are exchanged:
                       the second record. */
            }
            enum rogerReportAfterCQ {
                doc /* The operator double-clicks his CQ, Tx1 goes out, and his R and signal report
                       comes again: RRR goes out to its end, then Halt QSO: one record. The same
                       again, ended by his 73: one record. */
            }
        }
        in course : Course default Course::rr73AfterCQ {
            ref :> shack.stations.receive.decodingPort.decodedMessage;
            ref :> shack.stations.receive.decodingPort.periodDecoded;
            ref :> shack.stations.ui.bandActivity.manualChoicePort.stationChosen;
            ref :> shack.stations.ui.controls.haltQSOPort.haltQSO;
            ref :> shack.stations.qso.messageToSend; ref :> shack.shackLog.records; }
        objective {
            verify 'CL-085-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-42' { subject :>> qso = shack.stations.qso; }
        }
    }

    requirement <'CL-010-41'> 'A station given up and a CQ ended' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST end by itself when it makes no progress with its station, by the
             LeaveMode of the selection, and end the CQ after cqCalls calls.
             The selection is the contest selected for the shack (settingsPort.selectedContest)
             while there is one, else the station's operating strategy (selectedStrategy), as the
             settings hold them (settingsPort.operatingStrategies, settingsPort.contests); its
             autoKeys count. A changed key counts from the next list taken and from the next call
             of the CQ, and a change of the selection ends nothing. Default is an operating strategy
             like every other, with its own LeaveMode.
             At each list it takes during a QSO with a station the QSO counts first (CL-010-44) and
             then judges whether the station is given up (CL-010-45); if so it ends at once.
             The CQ: each TransmissionStarted in calling is one call and counts one, from 0 at the
             StartCQ that began the CQ. The CQ ends at the TransmissionStarted at which the count
             reaches or passes AutoKeys::cqCalls, also where no RankedList comes; that transmission
             runs to its end (CL-011-04). Stations that answer change nothing in the count, and
             neither does a change of the selection.
             A QSO with a station ends also, at once, when receive turns not ready (receiveReady);
             and, only while activityInForce is not hound, at a list it takes while messageToSend is
             absent, whose sending a Hound's limit has halted (CL-111-10): that comes first, and
             nothing else of that list is judged. Neither is a giving up.
             An unknown band and another station, whatever its worth, end nothing. */
        require 'CL-010-45' { in :>> qso = qso; }
        require 'CL-010-46' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-44'> 'The unanswered calls of a QSO counted' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST count, while it is active with a station, each call that goes unanswered
             while the other station is in no other QSO, and begin the count anew at each progress.
             The QSO takes the RankedList ranking gives for each PeriodDecoded (rankedListPort,
             'CL-039-02') once, when its PeriodDecoded has complete true; at one with complete
             false, and at one given again for a period whose list it has had, it counts and decides
             nothing.
             Progress is a change of its own message: at a list taken, messageToSend has another
             text than at the last list taken before, or at the first list than at the CallStation.
             A decoded message of his that leaves that message as it is, as a repeat does, is no
             progress. Progress puts every count back to 0.
             He has answered once the QSO has had progress, or when he was called on a message to
             the shack's callsign (settingsPort.callsign).
             A call goes unanswered at each list taken of his parity (the opposite of ownParity)
             whose period follows one in which a transmission of this QSO started
             (TransmissionStarted), and that brings no progress. A transmission that started before
             the CallStation is none of this QSO.
             An unanswered call while he is busy (busyWith present, CL-010-28) is a paused call and
             counts for nothing: the count stands meanwhile and goes on from there once he is not
             busy.
             The counts begin at 0, and with them the two times of LeaveMode::untilLogged
             (CL-010-45) anew, at each CallStation that begins, also one for the station of the QSO
             in progress and one at which an earlier QSO with him goes on (CL-010-34), at a change
             of the selection (CL-010-41) and when the Hound ends. At a CallStation the QSO has no
             progress; a change of the selection and the Hound's end leave whether he has answered
             as it was.
             While activityInForce is hound nothing is counted, since only the Hound's limits hold
             then (CL-111-10).
             qsoCounts (startPort) gives the counts as they stand once the QSO has judged the
             list (CL-010-41), with one exception: hasAnswered is true at once, from a CallStation
             on a message to the shack's callsign, and from the decoded message that gives
             messageToSend another text than at the last list taken, or before the first list than
             at the CallStation. */
        @CoderChoice { what = "a transmission from before the CallStation counts as no call"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-45'> 'When a station is given up' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At each list it takes, the QSO MUST judge by the LeaveMode of the selection whether
             its other station is given up: after a number of unanswered calls, when he is gone, or
             after a number of Tx offset changes.
             The selection is that of CL-010-41, the list taken, the unanswered call, the progress
             and whether he has answered those of CL-010-44.
             He hears the station while pskSpotsInUse is true and heardBy holds his callsign
             ('CL-039-20').
             With LeaveMode::calls he is given up at the first unanswered call at which the count
             reaches or passes AutoKeys::leaveCalls, whether he hears the station or not.
             With untilLogged he is given up at the first list of his parity whose period starts
             AutoKeys::goneMinutes or more after the period of his newest decoded message and in
             which he is not decoded. Once he has answered he is given up also, though he is decoded
             or busy, at the first list of his parity whose period starts goneMinutes or more after
             the period of the last list that brought progress. Both times count at a CallStation
             from the period of the decoded message he was called on, and where the counts begin
             anew without one from that of the first list taken after it. Until he has answered, a
             station that calls CQ is called as long as it is decoded.
             With contest, until he has answered, while he is decoded in the list, hears the
             station and no RankedMessage with a rank of another station stands before his own in
             the list, he stays and no unanswered call counts; under a selected contest, when his
             RankedMessage there has no rank, the RankedMessage he was called on stands in its
             place, by the order of 'CL-063-04'. The QSO finds that one at the CallStation in the
             RankedLists of the eight newest periods given to it (rankedListPort); where none of
             them has it, his own place in the list taken counts, also without a rank.
             Otherwise, with contest, an unanswered call at which the count since the call or the
             last change point reaches or passes the moveEvery
             value of his PSK case, or every unanswered call while that value is 0, is a change
             point, at which the count goes back to 0: with AutoKeys::txChanges change points made
             he is given up, else one more is made. A change point counts whether or not the Tx
             offset moves.
             The PSK case of the other station: noPSKSpots while pskSpotsInUse is false; otherwise
             heard while heardBy holds his callsign; notHeard while sendingPSKSpots holds his
             callsign and heardBy does not; noPSKSpots otherwise, also while it is unknown
             ('CL-039-20'). The order counts, and the first that applies decides. Their moveEvery
             values are AutoKeys::moveEveryHeard, AutoKeys::moveEveryNotHeard and
             AutoKeys::moveEveryNoReports. */
        require 'CL-010-44' { in :>> qso = qso; }
        @CoderChoice { what = "his place when called on a message older than the eight periods"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-043'> 'A station that hears the shack given up after leaveCalls calls' {
        subject qso : WsjtRustQSO::QSO;
        doc /* With LeaveMode::calls and the spots in use, which say that the other station hears
               the station, he never answers: he is given up at the unanswered call that reaches
               leaveCalls, with the LeaveReason repetitions, not one before and not one later. */
        @CaseLevel { level = 1; }
        objective { verify 'CL-010-45'; }
    }

    requirement <'CL-010-46'> 'How far a station is from being given up, and who was' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST give the controls (haltQSOPort) how far it is from giving up its station
             (leaveCount), and whom it gave up last and why (left).
             leaveCount is present while the QSO is active with a station and activityInForce is not
             hound. Its remaining is, by the LeaveMode (CL-010-45): the count at which he is given
             up less the count, at least 1; the minutes left, rounded up so that a begun minute
             counts as one, once he has answered the fewer of the two times of untilLogged; or the
             Tx offset changes left. staying is true while he stays under LeaveMode::contest.
             At a giving up that does not complete the QSO (CL-010-02) left names the station and
             the LeaveReason: repetitions with calls, gone with untilLogged, txChangesUsed with
             contest. It stays until the next start that begins, and is absent from then until the
             next such giving up, and before the first. */
        @CoderChoice { what = "the minutes left rounded up"; }
        @BuildStatus { build = BuildProgress::built; }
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
             For busyWith a free text counts as his when it is decoded in a period of his parity
             within busyOtherStationLimits::freeTextHz of his last decoded message. busyWith gives
             the callsign he works as decoded, at most 13 characters, "<...>" for an unresolved
             hash.
             Under the Hound busyWith stays absent.
             The QSO goes on while he is busy. The decoded messages are those receive gives for
             each period ('CL-007-01'), and the PeriodDecoded of a period comes after them
             ('CL-008-03'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-085-02'> 'A completed QSO handed to the log once' {
        subject qso : WsjtRustQSO::QSO;
        doc /* A completed QSO MUST create one log entry, and a repeated message none.
             At its completion (CL-010-02) the QSO gives the shack log one CompletedQSO with a
             complete record and is logged, unless the other station's messages in it were repeats
             of a logged QSO; how a repeat after a logged QSO is answered, CL-010-42 says. A QSO
             that only called CQ, and one that ended unlogged and does not go on (CL-010-34), is
             never given.
             They were repeats when a logged QSO with the same other station, band and
             OperatingMode is remembered (CL-010-42), and neither a Tx2 nor a Tx3 of the QSO that
             completes has gone on the air (its TransmissionStarted), those of an earlier QSO it
             goes on as (CL-010-34) included. Then, whichever way it completes, it sends no
             CompletedQSO, and it is neither kept as an unlogged QSO (CL-010-34) nor remembered as
             a logged one: the logged QSO stays remembered as it is. All else is as at every
             completion, also what it sends and its howEnded logged, since his QSO is in the log.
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
             receive gives none, but for a QSO completed at its end because a Tx4 RRR of it had
             gone out to its end (tx4Completed, CL-010-02) by the last one it gave while the QSO
             was active); 'station_callsign' and 'my_gridsquare' the shack's callsign and grid
             locator, in capitals; operator and 'comment' the settings' operatorCallsign and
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
                + "station has no such setting and gives a completed QSO to the shack log by "
                + "itself at its completion, as 'CL-085-02' says.";
        }
        @DiffersFromSource {
            what = "WSJT-X's Log QSO window lets the operator write the name, the comment, the Tx "
                + "power, the propagation mode and the operator of each QSO before it is logged "
                + "(widgets/logqso.cpp); the QSO takes them from the settings and the station, "
                + "and the name from nothing ('CL-085-02').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-010-03'> 'The requests of a QSO and their ends' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST hold messageToSend, the text of the message of its state, while it is
             active and sending, and take it away when its sending halts.
             messageToSend is present while the QSO is active, its message has a text, and no
             Hound's limit (CL-111-10) has halted it; it is absent once the QSO has ended, and in
             starting but while an answer waits there (CL-010-42). When the state or the text
             changes, messageToSend changes with it; transmit sends it in its periods until it
             changes ('CL-009-03', 'CL-111-01'), however often.
             The sending halts, and messageToSend is absent, at every end of the QSO (CL-011-04) and
             at a Hound's limit. When a halt and a new message come at one event, the halt is taken.
             A sending that a Hound's limit has halted begins again only by a counted message
             (CL-010-02, CL-111-10) or a new start (CL-111-02): not when the Hound ends or when
             another activityInForce makes the message anew (CL-010-12). */
        require 'CL-111-10' { in :>> qso = qso; }
        require 'CL-010-02' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-111-02'> 'Transmission on by a start only' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST begin sending only at its start, a StartCQ or a CallStation, and answer
             a start that begins nothing with its reason.
             StartCQ starts calling CQ (cqStarted); a CallStation starts a QSO with the station of
             its received message (CL-010-01), or begins the one answer to his repeat after a logged
             QSO (CL-010-42). From the start messageToSend is present (CL-010-03). Nothing else
             makes the QSO send: no decoded message, no setting, no halt, no end of a QSO; how the
             sending of a Hound begins again after a limit, CL-010-03 says.
             A start that begins while the QSO is active takes the place of what runs at once,
             with no QSOEnded. A CallStation takes the place of the CQ and of a QSO with a
             station, also of one with the same station (callInPlace and the five beside it,
             CL-010-01); a StartCQ takes the place of a QSO with a station (cqInPlace). The QSO
             with a station so ends (CL-011-04) and, unlogged, is kept (CL-010-34), but one that
             goes on at that start (CL-010-34) does not end; a transmission on the air is not cut
             off. The new QSO is as from every start: its first message, its
             messages, its dialogue, its offsets and its own parity (CL-010-01, CL-010-12,
             CL-010-11), or those of the earlier QSO it goes on as (CL-010-34).
             A StartCQ that comes while the QSO calls CQ changes nothing, and is not refused.
             While the station's slice is not live (qsoReceivePort.sliceLive false) the QSO takes
             no StartCQ and no CallStation, and none waits, so that nothing transmits by itself
             when the slice returns. While receive is not ready (receiveReady false) it takes no
             CallStation; a StartCQ it takes whatever receive does.
             Under the Hound StartCQ starts nothing: the Hound transmits no CQ. StartCQ also
             starts nothing without the shack's callsign or grid locator, and when the activity's
             messages to a station that answers could not be made (CL-010-12).
             The QSO answers a StartCQ or a CallStation that begins nothing at once with one
             StartRefused, to the part that gave the start (startPort). Its reason is the first of
             these that applies, in this order, and the order counts: receiveNotReady at a
             CallStation while receive is not ready; sliceNotLive; callsignOrGridUnusable without
             the shack's callsign or a grid locator of at least 4 characters, under euVHF also with
             a grid locator not of 6 characters or a shack's callsign of more than 11;
             houndCallsNoCQ at a StartCQ under the Hound;
             stationNotCallable at a CallStation whose received message names no other station,
             the shack's own callsign or one the shack log's record does not allow (CL-010-01),
             or that the Hound does not take (CL-024-04); alreadyLogged at a CallStation on a 73 of
             the other station of a logged QSO, as CL-010-42 says; noQSOExchange under fieldDay or
             rtty without a qsoExchange or with one that is none of the activity's forms;
             contestSerialTooHigh only where a message of the QSO carries the contest serial, under
             euVHF and under rtty with the qsoExchange DX or #, and the serial is above what that
             message can carry (CL-010-12), also when the start's first message is one without it;
             callsignsNotSendable at every other CallStation whose messages cannot be made, as
             with both callsigns nonstandard, and at every other StartCQ when the activity's
             messages could be made to no station that could answer: under euVHF a shack's
             callsign of 11 characters starts the CQ, since a short callsign can answer it.
             houndCallsNoCQ and stationNotCallable cannot both
             apply, nor can stationNotCallable and alreadyLogged, nor noQSOExchange and
             contestSerialTooHigh.
             A start that begins nothing while the QSO is active is answered so too, and the CQ or
             the QSO stays as it is. No StartRefused answers a start that begins or a StartCQ that
             comes while the QSO calls CQ.
             A start takes the station's life to transmit, so that transmitting is allowed;
             transmit sends the message in its next own period, after a transmission still on the
             air ('CL-009-03'). What a start does to the Hound's calling limit is CL-111-10's. */
        require 'CL-010-01' { in :>> qso = qso; }
        require 'CL-010-03' { in :>> qso = qso; }
        require 'CL-010-12' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-11'> 'The Rx and Tx offsets and Hold Tx' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At a start with a station the QSO MUST ask receive to move the Rx offset onto the
             station a CallStation calls, take the Tx offset clear of his signals, and transmit in
             the parity opposite the other station's.
             A CallStation that starts the QSO asks receive (SetRxOffset) for the frequency of
             its received message, rounded; what receive takes, 'CL-006-10' says.
             A CallStation that starts the QSO, also in place of what runs (CL-111-02), while
             activityInForce is not hound, asks transmit (SetTxOffset), before
             its first transmission, for the offset TxOffsetChoice takes (CL-010-47) clear of
             his signals - the frequencies of his messages decoded by then in the period of the
             received message, the received message among them - from the free slots receive gives
             it (qsoReceivePort.freeSlotStatus) and the current txOffset: for a call (forCall),
             the quietest candidate clear of him, while holdTx is off and the received message is
             not to the shack's callsign; for a call from a CQ (forCallFromCQ), the current Tx
             offset while it is clear of him, else the nearest candidate clear of him, while
             holdTx is on or the received message is to the shack's callsign. A choice equal to the
             current Tx offset, and no choice, asks nothing.
             Under the Hound its rules hold (CL-024-04). StartCQ moves no offset.
             Nothing else of the QSO moves the Rx offset. The QSO moves the Tx offset only so, at
             Free ('CL-010-35') and under the Hound by its rules (CL-024-04).
             When the other station becomes busy, or busy with another callsign (busyWith,
             CL-010-28), the QSO asks for no offset, with holdTx on or off, and also where his
             signal is within the clearance of the Tx offset (CL-010-47).
             The own parity (ownParity) is the parity of the periods the QSO transmits in, which
             it gives transmit. The station keeps it from one QSO to the next; it is odd at the
             shack's start. A start with a station sets it opposite the parity of the received
             message's period, by its periodStartMs; StartCQ keeps it. Messages of the other
             station count in the other parity (CL-010-02). Under the Hound it is odd
             (CL-024-04). */
        require 'CL-024-04' { in :>> qso = qso; }
        require 'CL-010-47' { in :>> qso = qso; }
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

    requirement <'CL-010-47'> 'The Tx offset choice among the free places' {
        subject qso : WsjtRustQSO::QSO;
        doc /* Whenever a Tx offset is chosen among the free slots (TxOffsetChoice), the choice MUST
             be the quietest free place in the audio, clear of the signals of the station called or
             worked.
             Every offset f stands for the signal [f, f + width) of the OperatingMode
             (FreeSlotLimits::ft8SignalHz, ft4SignalHz).
             The clearance, one measure everywhere: a signal is within the clearance of another
             when their lower edges are less than FreeSlotChoiceLimits::clearanceHz plus the
             width of the signal apart (FT8 100 Hz, FT4 140 Hz); at that distance or more it is
             clear.
             His signals are those given with the choice (otherSignalsHz). While none is given, no
             clearance is kept. A signal is clear of him when it is clear of each of his signals,
             and within his clearance when it is within that of any of them.
             The candidates are the offsets of the free slot status' grid
             (FreeSlotStatus::gridOffsets, one every FreeSlotLimits::stepHz) from
             FreeSlotChoiceLimits::candidateLowHz up to the high offset of FreeSlotRange for
             the OperatingMode that are clear of his signals. The current Tx offset is a candidate
             only when it is one of them: an offset off the grid has no level and no judgement of
             the decoded stations, and is only the place from which the ties and the choice without
             a counted period measure the nearness.
             For a move, candidates whose signal overlaps that of the current Tx offset are left
             out; with none left the Tx offset stays.
             Of them, while one is left: those whose signal overlaps no station decoded in a
             counted period (FreeSlotGridOffset::decoded false); of those, the ones whose signal
             stays at or below FreeSlotChoiceLimits::upperEdgeHz. So with every candidate
             on a decoded station the choice still takes one, never within the clearance of the
             station called.
             The lowest level wins (FreeSlotGridOffset::levelDb), also below the floor; of equal
             levels the current Tx offset, then the nearer to it, then the lower. What the other
             station decodes at his end plays no part; the clearance is kept from his own signals.
             Without a counted period no station is decoded in a counted period and the upper
             edge plays no part: the current Tx offset is chosen when it is a candidate, else the
             nearest candidate, the lower on a tie; the choice is made by nearness, and its level
             is absent.
             A call from a running CQ keeps the CQ's Tx offset unless it is within the clearance
             of the station it calls; then the nearest candidate clear of him and, while one is
             free, of the decoded stations, the lower on a tie, by nearness and not by level. A
             call that keeps the CQ's Tx offset is a choice by nearness too: its level is absent.
             The levels, the decoded stations and the counted periods are those of the free slot
             status receive gives ('CL-065-01'). Every candidate lies within transmit's
             txOffsetRange, so no SetTxOffset of the choice is refused. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-35'> 'The Tx offset moved to the quietest free slot' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At Free (MoveToFreeSlot via freeSlotMovePort), the QSO MUST move the Tx offset to the
             quietest free place that the signal of the current Tx offset does not overlap, or
             answer that there is none and move nothing (NoFreeSlot).
             The offset is the one TxOffsetChoice takes for it (forFreeSlot): the choice for a move
             (CL-010-47), in which a candidate counts only when its whole signal lies within one
             free slot (FreeSlotStatus::slots, 'CL-065-01'). So this choice never falls back to a
             candidate outside the free slots, whether a decoded station or its level keeps it out,
             and is never made by nearness.
             While the QSO has an other station, the choice is clear of each of his signals, by the
             clearance of CL-010-47. His signals are here the offsets of every decoded message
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
             it.
             The Rx offset, ownParity, messageToSend and the state of the QSO (life) stay as they
             are. From which transmission on the new Tx offset counts, 'CL-009-03' says.
             The Tx offset stays there until it is moved again; the starts and the Hound move it by
             their rules. */
        require 'CL-010-47' { in :>> qso = qso; }
        @CoderChoice { what = "his newest period by periodStartMs, not by the order of decoding"; }
        @BuildStatus { build = BuildProgress::built; }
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
             it again. A signal report of the Fox counted after a limit moves the QSO all the same
             (CL-010-02), and messageToSend is present again, also when its Tx3 is the one sent
             before and also once the Hound has ended, with one exception: after the reply limit
             the QSO stands in rogerSignalReport already, and a signal report that gives the same
             Tx3 again starts the sending anew only while hound is activityInForce. Once the Hound
             has ended it changes nothing there.
             houndLimitReached (haltQSOPort) becomes true only when the calling limit or the reply
             limit itself halts a sending that was going on (messageToSend present). It stays true
             until messageToSend is present again or the QSO ends, so also when the Hound ends
             (CL-010-03), and it is false at the start of a QSO. */
        @BuildStatus { build = BuildProgress::built; }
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
}
