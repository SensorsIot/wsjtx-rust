package WsjtRustQSORequirements {
    doc /* The rules of the QSO and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-12'> 'The six messages of a QSO' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST prepare messages that transmit can pack for the callsigns and activity
             in force. With no special activity, the report is the SNR of the message the station
             was called on, within the report range, with a sign and two digits. Outside the Hound
             ('CL-024-04') it stays the same during the QSO, and an interrupted QSO that goes on
             ('CL-010-34') keeps the report it has sent. Tx4 says RR73.
             For 'FR-060' Field Day and RTTY Roundup need a sendable QSO exchange and EU VHF needs
             a six-character grid locator. A change of activity or QSO exchange updates the active
             messages where they can be made and leaves the prepared texts otherwise. A new grid
             locator applies at the next start.
             For a QSO that uses the shack log's contest serial, the number follows the log until
             its first transmission carrying that serial. It then sends ContestSerialSent once and
             keeps that serial for the QSO.
             The station keeps the times of the last transmission start and the last RR73 counted
             or addressed to the shack in a message that started a QSO. In the RTTY Roundup, in an
             OperatingMode with thanksWithNextMessage, Tx3 to the next station called begins with
             the thanks for the previous QSO when both times are recent enough at that call. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-016'> 'The six messages' {
        subject qso : WsjtRustQSO::QSO;
        objective { verify 'CL-010-12'; }
    }

    requirement <'CL-010-01'> 'A station called from a DecodedMessage' {
        subject qso : WsjtRustQSO::QSO;
        doc /* On CallStation the QSO MUST call the station that sent the DecodedMessage given, also
             where that is an earlier one, with the message of 'FR-048' ('CL-010-02'). A waiting
             caller gets the answer to the message he waits with ('CL-010-55').
             It refuses a multi-message, a message without a resolved sender, the shack's own
             callsign, a callsign the shack log cannot record and, outside the Hound with
             nothingToAnswer, a station whose last message is a 73 to the shack. The shack needs
             its callsign and at least four characters of its grid locator.
             The QSO gives receive the other callsign and any valid grid locator. */
        require 'CL-010-12' { in :>> qso = qso; }
        require 'CL-010-02' { in :>> qso = qso; }
        require 'CL-010-11' { in :>> qso = qso; }
        require 'CL-010-34' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-34'> 'What is kept of an interrupted and of a logged QSO' {
        subject qso : WsjtRustQSO::QSO;
        doc /* For 'FR-049' the QSO MUST keep what was exchanged with each station, the start of the
             QSO, his grid locator and the sent serial on the same known band, in the same
             OperatingMode, activity and contest selection. A recent unlogged QSO goes on with
             them at the next start with him or message of his to the shack.
             Those of a logged QSO, with the fact that it is logged, are kept in this run until
             the shack has sent him a signal report or QSO exchange in a new QSO with him. Until
             then his R and report, RR73, RRR and 73 belong to the logged QSO, also after the
             shack or he has called anew: they make no new QSO a ValidQSO and give no record.
             Nothing else of it enters the new QSO. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-55'> 'Nobody who called is forgotten' {
        subject qso : WsjtRustQSO::QSO;
        doc /* Outside the Hound the QSO MUST keep in waitingCallers each station whose last message
             to the shack needs an answer ('CL-010-02') and has not got it, with that message,
             unless he is the QSO's other station. He waits without a limit by time, whether he
             was heard now or in an earlier period or was left unanswered for another station.
             He leaves when his answer goes on the air, when he sends 73 or a message to another
             station, a CQ being none, and at a change of band or OperatingMode.
             Once a station is given up at the CallLimit ('CL-010-45') or HaltQSO ends his QSO, no
             message from before that end makes him wait. For the selection's retryMinutes after
             it, counted as the RetryPause of 'CL-097-15', neither does one that asks for no other
             answer than his last one to the shack before that end, if any. This is over earlier
             when he is called again and at a change of band or OperatingMode. After it only a
             message he sends from then on can make him wait. */
        require 'CL-010-02' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-02'> 'How the QSO reads a station\'s messages and answers them' {
        subject qso : WsjtRustQSO::QSO;
        doc /* Outside the Hound the QSO MUST answer a station's last message to the shack by the
             reply rule ('FR-048'), whether his QSO is in progress, interrupted or in the log. When
             an answer is sent stands in 'CL-111-02' and 'CL-010-54'.
             Something new is a message to the shack that asks for another answer than the last
             one sent to him: another step of the exchange, never only another text. Silence, a
             repeat and a message to another station are nothing new, and the last message is
             repeated until he is given up ('CL-010-45') or, before a RunningQSO, a waiting caller
             takes his place ('CL-039-36', 'CL-010-54'). After a ValidQSO nothing is repeated by
             itself. The QSO tells by nothingNew whether his period after its newest
             transmission to him brought nothing new, and judges nothing before that transmission.
             The messages of the station being worked count in the opposite parity alone, those of
             every other station in either, and of several in one period the furthest. A grid
             locator under naVHF, wwDigi or arrlDigi and a matching contest QSO exchange count as
             a signal report, and other contest families do not count. From the R and report step
             on, a free text of two or more words including 73 or RR73 near the Rx or Tx offset
             can count as his 73.
             For receive, aPrioriContext.step runs from 1 for Tx1 through 5 for Tx5 and is 0 for
             CQ and outside a QSO. The QSO gives startPort the latest received signal report or
             QSO exchange and the band picture the last one sent.
             The course of a QSO is the same in every OperatingMode, which differ only in their
             OperatingModeProperties. */
        require 'CL-085-02' { in :>> qso = qso; }
        require 'CL-010-28' { in :>> qso = qso; }
        require 'CL-010-12' { in :>> qso = qso; }
        require 'CL-024-04' { in :>> qso = qso; }
        require 'CL-111-10' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-010'> 'The QSO goes on, by the same course in every OperatingMode' {
        subject qso : WsjtRustQSO::QSO;
        objective {
            verify 'CL-010-02';
            verify 'CL-085-02';
        }
    }

    requirement <'CL-011-04'> 'The QSO ended' {
        subject qso : WsjtRustQSO::QSO;
        doc /* For 'FR-051' the QSO MUST end, outside the Hound, at the start of the shack's RR73,
             after his RR73 or RRR at the start of the shack's 73, and at once at his 73. A QSO
             that ends at either 73 without being a ValidQSO ends unlogged with the cause
             signedOff. In the Hound it ends as a ValidQSO ('CL-024-04').
             HaltQSO ('FR-055'), the conditions of 'CL-010-41', that of 'FR-062' for a QSO with a
             station alone, and a start that takes its place without continuing it ('CL-111-02'),
             StartCQ included, end it too, and entry into the Hound ends a CQ. The end leaves a
             transmission on the air to finish.
             Except at a start in its place the QSO gives QSOEnded on startPort when ready for a
             new start ('FR-050'), after any log handover. A ValidQSO gives logged. Other ends give
             givenUp, cqCallsMade or halted.
             The QSO gives the controls callsCQ, true from an accepted StartCQ, whoever gave it, to
             the end of that CQ, also between two transmissions, and false otherwise. */
        require 'CL-010-03' { in :>> qso = qso; }
        require 'CL-010-41' { in :>> qso = qso; }
        require 'CL-085-02' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-50'>
    'How a QSO ended and each call to a waiting caller without Auto given for the journal'
    {
        subject qso : WsjtRustQSO::QSO;
        doc /* At each end of a QSO or CQ, including a start in its place, the QSO MUST give the
             shack one QSOFinished with the cause and, for a QSO with a station, the log outcome,
             and one more when an interrupted QSO becomes a ValidQSO while it is not the one in
             progress.
             For each call by 'CL-010-54', accepted or refused, it gives one CQAnswered. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-061'> 'No caller is forgotten, and each QSO is logged once' {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify 'CL-010-55' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-085-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-34' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-44' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-45' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-12' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustAutoRequirements::'CL-039-36' {
                subject :>> auto = shack.stations.auto; }
            verify WsjtRustRankingRequirements::'CL-039-40' {
                subject :>> ranking = shack.stations.ranking; }
            verify WsjtRustRankingRequirements::'CL-039-02' {
                subject :>> ranking = shack.stations.ranking; }
        }
    }

    verification <'TC-010-062'>
    'A RunningQSO is protected, and before it the OtherStation gives way to a WaitingCaller'
    {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify WsjtRustAutoRequirements::'CL-039-36' {
                subject :>> auto = shack.stations.auto; }
            verify 'CL-010-54' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-45' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-55' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-03' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-56' { subject :>> qso = shack.stations.qso; }
            verify 'CL-011-04' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustAutoRequirements::'CL-039-05' {
                subject :>> auto = shack.stations.auto; }
            verify 'CL-085-02' { subject :>> qso = shack.stations.qso; }
        }
    }

    verification <'TC-010-049'>
    'A whole second QSO in a row gives no second record, and a late repeat none'
    {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify WsjtRustShackLogRequirements::'CL-010-51' {
                subject :>> shackLog = shack.shackLog; }
            verify WsjtRustRankingRequirements::'CL-039-02' {
                subject :>> ranking = shack.stations.ranking; }
            verify 'CL-085-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-011-04' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustAutoRequirements::'CL-039-05' {
                subject :>> auto = shack.stations.auto; }
        }
    }

    requirement <'CL-010-41'> 'A station given up and a CQ ended' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST use the selected contest's keys, otherwise the station's operating
             strategy, to end calling. A change of selection alone ends nothing. The CQ of 'FR-054'
             ends at the transmission start that reaches or passes cqCalls, even without a
             RankedList.
             For 'FR-062' the loss of receive readiness ends a QSO with a station, while a CQ goes
             on. When a station is given up stands in 'CL-010-45'. If sending remains halted by a
             Hound limit outside the Hound, the next complete list taken ends the QSO without
             giving up the station. */
        require 'CL-010-45' { in :>> qso = qso; }
        require 'CL-010-46' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-44'> 'The unanswered calls of a QSO counted' {
        subject qso : WsjtRustQSO::QSO;
        doc /* For the CallLimit ('FR-052') the QSO MUST count the unanswered calls, only outside
             the Hound. This holds for every station and QSO alike, in manual, in Auto, under every
             operating strategy and in a contest, which say only what follows from the count.
             After each transmission of the shack to him his next period decides, before and after
             he has answered and also after his ValidQSO, when none with him is in progress, with
             at most one count a period. It counts nothing when he brings progress, whatever else
             he sends in it, or when he is heard and sends only to stations he was already working.
             It counts one in every other case, even if only one of his messages is such a case:
             he begins with a station he was not working before, also while he goes on with
             another, calls CQ, sends the shack a message that brings no progress, a repeat of his
             last one among them, sends a free text or anything else, or is not heard.
             The stations he works are all those other than the shack he sent to in the last
             period in which he sent to such a station or called CQ, also in the whole period of
             the message he was called on and in periods without a call of the shack. An unresolved
             callsign (<...>) is one station of its own. A CQ alone leaves none, and silence, a
             message to the shack or a free text does not alter which stations he works.
             Progress is a change of messageToSend text since the start or last list. The
             withdrawal by 'CL-010-03' is none, nor is the return of the same text or another
             report value for the same step; any other text is progress, also when it follows a
             withdrawal.
             The counts belong to the station. They go on when his QSO is interrupted for another
             station and, while he only repeats, after his ValidQSO. Unanswered calls and change
             points begin anew with something new from him ('CL-010-02'), when the operator
             chooses him and at the next call after he was given up. A change of selection or
             leaving the Hound resets them too and retains whether he answered. The Hound can show
             progress; its own limits stand in 'CL-111-10'.
             The QSO gives startPort its counts when it has judged a complete RankedList, ignoring
             another list for the last period taken. For the stay of 'CL-010-45' alone, a start on
             a message to the shack or a decoded change of step marks the station as having
             answered at once, and progress also marks him as having answered. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-56'> 'How far the QSO with a station is, judged and given to Auto' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST judge by 'FR-041' and 'FR-042' at which QSOStage its QSO with a station
             is and give that to Auto on startPort with its counts (QSOCounts::qsoStage). What was
             exchanged earlier in a QSO that goes on ('FR-049', 'CL-010-34') counts too, whether it
             was interrupted or he was given up.
             While the shack answers a message of his that belongs to a logged QSO ('CL-010-34'),
             also after a new call, the stage is that of the logged QSO, validQSO. No new QSO
             becomes a ValidQSO by it. */
        require 'CL-010-34' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-45'> 'When a station is given up' {
        subject qso : WsjtRustQSO::QSO;
        doc /* Outside the Hound, the QSO MUST give up its station at the CallLimit ('FR-052') of
             the selected LeaveMode in the other station's period. With calls the CallLimit is
             reached at leaveCalls unanswered calls even if he hears the shack.
             With contest each moveEvery interval of unanswered calls gives a change point, and
             with zero every unanswered call gives one. The CallLimit is reached at the first
             change point after txChanges, even if the Tx offset did not move, also when it falls
             into the stay.
             With contest alone a station can stay, and only the giving up at the CallLimit waits
             for it. He stays while he is decoded in the period judged, hears the shack, has yet to
             answer, and no other ranked station precedes him.
             When the CallLimit was reached during the stay, he is given up at the first list at
             which his stay is over and which follows a transmission of the shack in the preceding
             period, even if that period counts nothing, unless the counts have begun anew
             ('CL-010-44').
             With leaveWhenWorkingAnother the QSO also gives him up within 'FR-053', with the
             reason worksAnother, at the list of the first period of his, after that of the
             message he was called on, in which he begins with a station he was not working before
             ('CL-010-44'). This needs no transmission of the shack before it, and neither the
             stay nor the CallLimit delays it. Where the CallLimit is reached at the same list,
             the reason is worksAnother. The CallLimit holds beside it unchanged.
             The CallLimit holds by the same counts, but without the stay, for a station that
             repeats after his ValidQSO. He is given up at it in the period that reaches it, before
             ranking gives that period's list. This ends no QSO, his record stays, and neither
             left nor QSOFinished gives anything for it.
             Under a selected contest an unranked message uses the original ranked message for the
             comparison with other stations where available.
             The PSK case is heard when spots are in use and heardBy names him, otherwise notHeard
             if spots are in use and sendingPSKSpots names him, otherwise noPSKSpots. */
        require 'CL-010-44' { in :>> qso = qso; }
        require 'CL-010-56' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-043'>
    'A station that hears the shack given up after leaveCalls unanswered calls'
    {
        subject qso : WsjtRustQSO::QSO;
        objective { verify 'CL-010-45'; }
    }

    requirement <'CL-010-46'> 'How far a station is from being given up, and who was' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST give the controls leaveCount while working a station outside the Hound:
             what remains by the count of 'CL-010-44', in calls or, with contest, in the change
             points left up to txChanges, with staying for the contest exception. There 0 can
             still leave one change point to come ('CL-010-45').
             After giving up, left names the station and the reason until the next accepted
             start. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-28'> 'The OtherStation\'s other QSO shown' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST give the controls the other callsign and, outside the Hound, busyWith
             when his messages show whom he is working, with <...> for an unresolved hash. At
             PeriodDecoded a message of his to the shack takes precedence, and silence leaves the
             indication unchanged. When being busy ends the QSO stands in 'CL-010-45', and what his
             messages count in 'CL-010-44'. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-085-02'> 'A ValidQSO handed to the log' {
        subject qso : WsjtRustQSO::QSO;
        doc /* For 'FR-056' the QSO MUST give the shack log one CompletedQSO of a ValidQSO
             ('FR-041', the Hound's by 'CL-024-04'): at the start of the shack's RR73 or at the
             reception of his RR73, RRR or 73, also while another station or none is the QSO's.
             His R and report says that he has the shack's report.
             R and report, RR73, RRR and 73 never begin a new QSO; how long they belong to the
             logged one stands in 'CL-010-34'. After the log entry a new QSO begins with his call,
             his plain report or the shack's call.
             If stationLoggedLast applies to a new ValidQSO ('FR-057', 'CL-010-51'), the controls
             get QSOInLogAlready in place of the record, also under the Hound. A further answer in
             a logged QSO gives neither.
             The record carries the QSO's times, station details and available reports and QSO
             exchanges. Contest activities carry the sent and received QSO exchanges where
             available in 'stx_string' and 'srx_string' alongside the applicable contest fields. */
        require 'CL-010-34' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-03'> 'The requests of a QSO and their ends' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST give transmit messageToSend while sending and withdraw it on a Hound
             limit or an end without a new start. Outside an active QSO or CQ it is absent. A change
             of activity alone cannot restart halted sending.
             The QSO also withdraws messageToSend while the other station's period after its newest
             transmission to him can give him up, put a waiting caller in his place or, in the
             Hound, make it a ValidQSO, without another transmission of the shack to him, so that
             the transmitter is not keyed for a message that is not sent. endPending is true
             meanwhile. In the Hound this holds from the start of its Tx3 alone, which the Fox's
             RR73 can complete ('CL-024-04').
             Outside the Hound it holds, before a RunningQSO, after every transmission while Auto
             is on ('CL-039-36') or callers are called without Auto ('CL-010-54'). Otherwise it
             holds only after one whose judgement can give him up ('CL-010-45'): with
             leaveWhenWorkingAnother every one before a RunningQSO; without it, or in a
             RunningQSO, only one after which the CallLimit is reached if it stays unanswered, by
             the counts and the PSK case as they stand.
             There the QSO decides anew, at each list of an earlier period taken after that start,
             whether he can be given up. This can withdraw the message or give it back.
             Outside the Hound no message is held back for his 73 ('CL-011-04').
             The message comes back at once when a message of his changes the step, a CallStation
             continues the QSO or the Hound is entered or left. Otherwise it comes back when the
             QSO has taken the list of a period later than that of the transmission, complete or
             not, and goes on. A Hound limit and the end of the QSO make endPending false without
             giving the message back. */
        require 'CL-111-10' { in :>> qso = qso; }
        require 'CL-010-02' { in :>> qso = qso; }
        require 'CL-010-45' { in :>> qso = qso; }
        require 'CL-010-56' { in :>> qso = qso; }
        require 'CL-024-04' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-111-02'>
    'Sending begins only by a QSO start or by a call to a waiting caller'
    {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST wait for a QSO start, either StartCQ or CallStation, before it begins
             sending, except when it calls a waiting caller by 'CL-010-54'. An accepted
             start takes the place of what runs, except that StartCQ during a CQ has no effect and
             gives no refusal. A refused start gives its sender one StartRefused at once, leaves
             what runs in place and never waits for a retry.
             Both starts need a live slice, usable shack callsign and grid locator and sendable
             messages ('CL-010-12'). Only CallStation needs receive ready and a callable station
             ('CL-010-01'). The Hound refuses CQ. */
        require 'CL-010-01' { in :>> qso = qso; }
        require 'CL-010-03' { in :>> qso = qso; }
        require 'CL-010-12' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-54'> 'The waiting callers called without Auto' {
        subject qso : WsjtRustQSO::QSO;
        doc /* Outside the Hound, while autoOn is false, the QSO MUST, as 'FR-045' and the setting
             of 'FR-063' allow, call the station of the first RankedMessage of a complete
             RankedList when it is of the group of 'CL-039-40' (its resultKind is
             callsOwnCallsign), with every effect of an accepted CallStation. During a QSO, also
             one the operator started, it does so as 'CL-039-36' says of Auto.
             With "After a CQ" it does so from a CQ on, whoever began it: during the CQ, after the
             end of a QSO and during one. Once the CQ or a QSO has ended and the list of the
             period right after the last transmission holds nobody of that group, this is over, and
             no new CQ begins. HaltQSO, loss of receive readiness or entry into the Hound ends it
             at once.
             With "Always" it does so at each complete RankedList, without a CQ, also after HaltQSO.
             With either value the QSO calls nobody by this requirement while emergencyHaltCause
             is present ('CL-008-20').
             The call is refused as a CallStation is ('CL-111-02'), but a refusal gives no
             StartRefused and leaves what runs as it is. */
        require 'CL-010-01' { in :>> qso = qso; }
        require 'CL-010-55' { in :>> qso = qso; }
        require 'CL-010-56' { in :>> qso = qso; }
        require WsjtRustRankingRequirements::'CL-039-40' {
            in :>> ranking = (qso.that as WsjtRustShack::OwnStation).ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-063'>
    'With Auto off and "Always" each WaitingCaller is answered and nobody else, and after an emergency halt nobody until the operator acts'
    {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify WsjtRustQSORules::'FR-063';
            verify WsjtRustQSORules::'FR-045';
            verify 'CL-010-54' { subject :>> qso = shack.stations.qso; }
            verify 'CL-111-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-55' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustShackRequirements::'CL-008-20';
        }
    }

    verification <'TC-010-058'>
    'Who answers a CQ made by hand is worked by itself, one after the other, in the order of the ranking'
    {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-010-54' { subject :>> qso = station.qso; }
            verify 'CL-010-55' { subject :>> qso = station.qso; }
            verify 'CL-111-02' { subject :>> qso = station.qso; }
            verify 'CL-011-04' { subject :>> qso = station.qso; }
            verify 'CL-010-41' { subject :>> qso = station.qso; }
            verify WsjtRustRankingRequirements::'CL-039-40' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-042-09' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustUIRequirements::'CL-037-05' {
                subject :>> bandActivity = station.ui.bandActivity; }
            verify 'CL-010-01' { subject :>> qso = station.qso; }
        }
    }

    requirement <'CL-010-11'> 'The Rx and Tx offsets of a QSO' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At a start with a station the QSO MUST ask receive for the Rx offset of his last
             message and give transmit the opposite parity. For 'FR-058', outside the Hound, during
             a QSO with a station, it also asks receive for the frequency of every message of the
             other station to the shack, a repeat too. During the QSO no other message moves the Rx
             offset. Outside the Hound the QSO asks for no Tx offset at a start or on a message
             ('FR-059').
             The station starts with odd parity and keeps its parity across QSOs and a StartCQ,
             which moves neither offset. The Hound uses odd parity, and its Tx offset stands in
             'CL-024-04'. */
        require 'CL-024-04' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-010-47'> 'The Tx offset choice among the free places' {
        subject qso : WsjtRustQSO::QSO;
        doc /* TxOffsetChoice MUST leave the clearance in FreeSlotChoiceLimits between the chosen
             signal and each supplied signal. Each signal extends from its offset up by the signal
             width of the OperatingMode (signalWidthHz). A move must also avoid overlap with the
             current signal. With no candidate it gives no choice.
             The choice favours offsets clear of decoded stations and normally uses the quietest
             preferred offset. A choice by nearness, including one without measured levels, gives
             no level.
             A Tx offset is in a FreeSlot when its whole signal lies inside one FreeSlot of
             freeSlotStatus. Free ('CL-010-35') and Auto's moves ('CL-039-09') also require a
             chosen offset that is in one. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-010-35'> 'The Tx offset moved to the quietest free slot' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At Free the QSO MUST ask transmit once for the quietest suitable free slot or give
             NoFreeSlot without moving, including when receive gives no free slot status. It keeps
             clear of the other station's signals in his newest known period, when working a
             station. Free applies even in the Hound and leaves the Rx offset, parity and QSO
             unchanged. */
        require 'CL-010-47' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-53'> 'The Tx offset put on the Rx offset by Tx=Rx and kept' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At MoveToRxOffset the QSO MUST ask transmit to put the Tx offset on the Rx offset,
             in every activity and with Auto on or off, and keep it there for 'FR-059'
             (txOffsetKept). The keeping ends at the next accepted start, StartCQ included, that
             does not continue the QSO in progress, and earlier when the operator chooses another
             Tx offset, Free included, or the Fox's report sets it ('CL-024-04'). A StartCQ during
             a CQ, which has no effect ('CL-111-02'), and a Free refused with NoFreeSlot do not
             end it.
             A request that transmit does not take ('CL-009-03') starts no keeping and leaves one
             that lasts as it is. MoveToRxOffset leaves the Rx offset, parity, QSO and Auto
             unchanged. The QSO takes each MoveToRxOffset and MoveToFreeSlot to its end before
             the next of either. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-010-056'>
    'The Rx offset follows the station, and Tx=Rx does the same by hand and with Auto'
    {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-010-53' { subject :>> qso = station.qso; }
            verify 'CL-010-11' { subject :>> qso = station.qso; }
            verify 'CL-024-04' { subject :>> qso = station.qso; }
            verify WsjtRustAutoRequirements::'CL-039-09' { subject :>> auto = station.auto; }
            verify WsjtRustTransmitRequirements::'CL-009-03' {
                subject :>> transmit = station.transmit; }
        }
    }

    requirement <'CL-024-04'> 'The Hound' {
        subject qso : WsjtRustQSO::QSO;
        doc /* For 'FR-061' the Hound MUST send only Tx1 or Tx3 in odd periods and end a running CQ
             on entry.
             It refuses a start on an odd period or another Hound's R and signal report.
             For Tx1 below the calling range the QSO asks transmit for a higher offset unless
             txOffsetKept is true. His report to the shack calls for Tx3 from its SNR and a Tx
             offset at his frequency or displaced on a repeat.
             The Fox's RR73 addressed to the shack makes the QSO a ValidQSO even in a
             multi-message. RRR does not. */
        require 'CL-111-10' { in :>> qso = qso; }
        require 'CL-024-07' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-111-10'> 'The Hound\'s limits' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At the calling or reply limit the Hound MUST withdraw messageToSend and give the
             controls houndLimitReached until sending resumes or the QSO ends. A counted Fox
             report renews the reply interval and can restart sending even for the same Tx3. After
             leaving the Hound, repeating the same report at Tx3 leaves sending halted. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-024-07'> 'A Fox\'s code checked' {
        subject qso : WsjtRustQSO::QSO;
        doc /* While the Hound runs the QSO MUST ask the Fox verifier about a Fox's six-digit code
             in a callsign followed by a dot and the code or in a SuperFox $VERIFY$ message. It
             skips 000000 and remembered repeats for the same Fox, code and period. The link
             checks the certificate for HTTPS and refuses a redirect from HTTPS to HTTP.
             The page gets verified or invalid results from successful answers for the latest
             period with results of each parity, across QSOs. A verified answer sets houndVerified
             for the UTC minute of receipt and the next, even when its period is too old to
             display. An error gives no result and leaving the Hound clears the indication and
             outstanding queries. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-050'> 'The last CQ and the last unanswered call' {
        subject qso : WsjtRustQSO::QSO;
        objective {
            verify 'CL-111-02';
            verify 'CL-010-41';
            verify 'CL-010-44';
            verify 'CL-010-45';
            verify 'CL-010-46';
            verify 'CL-010-03';
            verify 'CL-011-04';
        }
    }

    verification <'TC-010-051'> 'An interrupted QSO, its completion and a late repeat' {
        subject qso : WsjtRustQSO::QSO;
        objective {
            verify 'CL-010-02';
            verify 'CL-010-34';
            verify 'CL-010-55';
            verify 'CL-011-04';
            verify 'CL-085-02';
            verify 'CL-010-12';
        }
    }

    verification <'TC-010-052'> 'A Hound reaches its limits and hears the Fox' {
        subject qso : WsjtRustQSO::QSO;
        objective {
            verify 'CL-024-04';
            verify 'CL-111-10';
            verify 'CL-010-41';
            verify 'CL-010-03';
            verify 'CL-085-02';
        }
    }

    verification <'TC-010-053'> 'A station becomes busy and the operator asks for a free slot' {
        subject qso : WsjtRustQSO::QSO;
        objective {
            verify 'CL-010-11';
            verify 'CL-010-28';
            verify 'CL-010-35';
            verify 'CL-010-47';
        }
    }

    verification <'TC-010-054'> 'Invented courses of a QSO keep the general rules' {
        subject qso : WsjtRustQSO::QSO;
        @ForRegressionTests;
        objective {
            verify 'CL-111-02';
            verify 'CL-010-54';
            verify 'CL-010-03';
            verify 'CL-010-02';
            verify 'CL-010-11';
            verify 'CL-010-01';
            verify 'CL-011-04';
            verify 'CL-085-02';
            verify 'CL-010-55';
            verify 'CL-010-12';
            verify 'CL-010-34';
            verify 'CL-010-56';
            verify 'CL-010-45';
        }
    }
}
