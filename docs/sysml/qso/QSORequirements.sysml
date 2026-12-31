package WsjtRustQSORequirements {
    doc /* The rules of the QSO and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-12'> 'The six messages of a QSO' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST prepare messages that transmit can pack for the callsigns and activity
             in force. With no special activity, the report is the selected message's SNR within
             the report range, with a sign and two digits. Tx4 says RR73.
             Field Day and RTTY Roundup need a sendable QSO exchange and EU VHF needs a
             six-character grid locator. A change of activity or QSO exchange updates the active
             messages where they can be made and leaves the prepared texts otherwise. A new grid
             locator applies at the next start.
             For a QSO that uses the shack log's contest serial, the number follows the log until
             its first transmission carrying that serial. It then sends ContestSerialSent once and
             keeps that serial for the QSO, even across a continuation.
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
        doc /* On CallStation the QSO MUST take the other station from the selected DecodedMessage.
             It refuses a multi-message, a message without a resolved sender, the shack's own
             callsign or a callsign the shack log cannot record. The shack needs its callsign and
             at least four characters of its grid locator.
             For a QSO with a station the first reply follows the selected message and the
             activity in force. The QSO gives receive the other callsign and any valid grid
             locator and gives startPort the received signal report or QSO exchange when present. */
        require 'CL-010-12' { in :>> qso = qso; }
        require 'CL-010-02' { in :>> qso = qso; }
        require 'CL-010-11' { in :>> qso = qso; }
        require 'CL-010-34' { in :>> qso = qso; }
        require 'CL-010-42' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-34'> 'An unlogged QSO goes on at a start on its station\'s message' {
        subject qso : WsjtRustQSO::QSO;
        doc /* A start on a message to the shack MUST resume a recent unlogged QSO from this run
             when the callsign, known band, OperatingMode, activity and contest selection match. A
             call on a message to others starts afresh, but his first counted reply can resume the
             earlier QSO on an R and report, RRR, RR73 or 73. For the station logged last only a
             matching active QSO can continue.
             A continuation carries forward the earlier start and fills missing grid locator, QSO
             exchange and sent serial values from that QSO. With the shack's callsign and at least
             four grid locator characters, keptCallsigns gives ranking the callsigns eligible now,
             with the station logged last taking precedence ('CL-010-42'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-42'> 'A repeat of the station logged last answered once' {
        subject qso : WsjtRustQSO::QSO;
        doc /* Outside the Hound, a repeat to the shack from the station logged last ('CL-010-51')
             MUST get one answer per accepted CallStation without a new QSO. His 73 gives
             alreadyLogged. If the active QSO continues, neither rule applies.
             The answer waits until its transmission starts, HaltQSO, another accepted start or
             entry into the Hound. While it waits, aPrioriContext.qsoActive and
             startPort.answerWaiting are true and startPort.qsoActive is false. It has no
             otherCallsign and gives no QSOEnded.
             For the current band and OperatingMode the entry for the station logged last gives
             ranking his grid locator where available and the number of answers even under the
             Hound. Each transmitted answer adds one. Completion resets the count to zero. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-02'> 'The QSO goes on message by message' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST choose the next message by the reply rule. It counts the other station's
             messages to the shack in the opposite parity, ignoring remembered repeats of the same
             text and period. Outside the Hound, from the R and signal report step on, a free text
             of two or more words including 73 or RR73 near the Rx or Tx offset can count as his
             73.
             A grid locator under naVHF, wwDigi or arrlDigi and a matching contest QSO exchange
             count as a signal report, with R as an acknowledged report. Other contest families do
             not advance the active QSO. Outside the Hound, consecutive counted messages of one
             period give the furthest reply and a repeat in a later period can take the QSO back.
             For receive, aPrioriContext.step runs from 1 for Tx1 through 5 for Tx5 and is 0 for
             CQ and outside a QSO. The QSO gives startPort the latest received signal report or
             QSO exchange and the band picture the last one sent.
             The QSO completes when its Tx5 or its Tx4 starts at the corresponding step. The Hound
             follows its own completion rule ('CL-024-04').
             The course of a QSO is the same in every OperatingMode. The QSO takes from the
             OperatingModeProperties what differs between the modes and otherwise only compares
             whether two QSOs were in the same OperatingMode. */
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
        doc /* The QSO MUST end on completion, HaltQSO, the calling and receive conditions of
             'CL-010-41' or a start that takes its place without continuing it. Entry into the
             Hound ends a CQ. HaltQSO also clears a waiting answer. Ending a QSO alone leaves a
             transmission on the air to finish.
             Except at a start in its place the QSO gives QSOEnded on startPort when ready for a
             new start, after any log handover. Completion gives logged. Other ends give givenUp,
             cqCallsMade or halted.
             The QSO gives the controls callsCQ, true from an accepted StartCQ, whoever gave it, to
             the end of that CQ, also between two transmissions, and false otherwise. */
        require 'CL-010-03' { in :>> qso = qso; }
        require 'CL-010-41' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-50'>
    'How a QSO ended and each call to a station that answers a CQ given for the journal'
    {
        subject qso : WsjtRustQSO::QSO;
        doc /* At each end of a QSO or CQ, including a start in its place, the QSO MUST give the
             shack one QSOFinished with the cause and, for a QSO with a station, the log outcome.
             For each call by 'CL-010-54', accepted or refused, it gives one CQAnswered. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-049'>
    'The station logged last is answered, not worked and logged twice in a row'
    {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify 'CL-010-42' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustShackLogRequirements::'CL-010-51' {
                subject :>> shackLog = shack.shackLog; }
            verify WsjtRustRankingRequirements::'CL-097-02' {
                subject :>> ranking = shack.stations.ranking; }
            verify 'CL-085-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-010-02' { subject :>> qso = shack.stations.qso; }
            verify 'CL-011-04' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustAutoRequirements::'CL-039-05' {
                subject :>> auto = shack.stations.auto; }
            verify WsjtRustAutoRequirements::'CL-039-37' {
                subject :>> auto = shack.stations.auto; }
        }
    }

    requirement <'CL-010-41'> 'A station given up and a CQ ended' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST use the selected contest's keys, otherwise the station's operating
             strategy, to end calling. A change of selection alone ends nothing. A CQ ends at the
             transmission start that reaches or passes cqCalls, even without a RankedList.
             A QSO with a station ends on loss of receive readiness or when the station is given
             up ('CL-010-45'). If sending remains halted by a Hound limit outside the Hound, the
             next complete list taken ends the QSO without giving up the station. */
        require 'CL-010-45' { in :>> qso = qso; }
        require 'CL-010-46' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-44'> 'The unanswered calls of a QSO counted' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST count as unanswered calls, only outside the Hound, how often the other
             station could have answered the shack and did not. This holds for every station and
             QSO alike, in manual, in Auto, under every operating strategy and in a contest, which
             say only what follows from the count.
             After each transmission of the shack to him his next period decides, before and after
             he has answered, with at most one count a period. It counts nothing when he brings
             progress, whatever else he sends in it, or when he is heard and sends only to
             stations he was already working. It counts one in every other case, even if only one
             of his messages is such a case: he begins with a station he was not working before,
             also while he goes on with another, calls CQ, sends the shack a message that brings
             no progress, a repeat of his last one among them, sends a free text or anything else,
             or is not heard.
             The stations he works are all those other than the shack he sent to in the last
             period in which he sent to such a station or called CQ, also in the whole period of
             the message he was called on and in periods without a call of the shack. An unresolved
             callsign (<...>) is one station of its own. A CQ alone leaves none, and silence, a
             message to the shack or a free text does not alter which stations he works.
             Progress is a change of messageToSend text since the start or last list. The
             withdrawal by 'CL-010-03' is none, nor is the return of the same text; another text
             is progress, also when it follows a withdrawal. Progress or a fresh call resets
             unanswered calls and change points. A change of selection or leaving the Hound resets
             them too and retains whether he answered. The Hound can show progress; its own limits
             stand in 'CL-111-10'.
             The QSO gives startPort its counts when it has judged a complete RankedList, ignoring
             another list for the last period taken. A start on a message to the shack or a
             decoded change of step marks the station as having answered at once, and progress
             also marks him as having answered. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-45'> 'When a station is given up' {
        subject qso : WsjtRustQSO::QSO;
        doc /* Outside the Hound, the QSO MUST give up its station by the selected LeaveMode in the
             other station's period. With calls it leaves at leaveCalls unanswered calls even if
             he hears the shack.
             With contest each moveEvery interval of unanswered calls gives a change point, and
             with zero every unanswered call gives one. The limit is reached at the first change
             point after txChanges, even if the Tx offset did not move, also when it falls into
             the stay.
             Only the giving up at the limit waits while he stays: he is decoded in the period
             judged, hears the shack, has yet to answer, and no other ranked station precedes him.
             When the limit was reached during the stay, he is given up at the first list at which
             his stay is over and which follows a transmission of the shack in the preceding
             period, even if that period counts nothing, unless the counts have begun anew
             ('CL-010-44').
             With leaveWhenWorkingAnother the QSO also gives him up, with the reason worksAnother,
             at the list of the first period of his, after that of the message he was called on,
             in which he begins with a station he was not working before ('CL-010-44'), unless he
             has answered by then. This needs no transmission of the shack before it, and neither
             the stay nor the limits delay it. Where a limit is reached at the same list, the
             reason is worksAnother. The limits hold beside it unchanged.
             Under a selected contest an unranked message uses the original ranked message for the
             comparison with other stations where available.
             The PSK case is heard when spots are in use and heardBy names him, otherwise notHeard
             if spots are in use and sendingPSKSpots names him, otherwise noPSKSpots. */
        require 'CL-010-44' { in :>> qso = qso; }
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
             indication unchanged. Being busy alone moves no Tx offset; when it ends the QSO stands
             in 'CL-010-45', and what his messages count in 'CL-010-44'. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-085-02'> 'A completed QSO handed to the log once' {
        subject qso : WsjtRustQSO::QSO;
        doc /* On completion the QSO MUST give the shack log a CompletedQSO unless stationLoggedLast
             applies to the callsign, band, OperatingMode and grid locator at completion
             ('CL-010-51'). In that case it gives the controls QSOInLogAlready instead, also under
             the Hound. Neither a CQ nor an answer to a repeat gives a record.
             The record carries the QSO's times, station details and available reports and QSO
             exchanges. Contest activities carry the sent and received QSO exchanges where
             available in 'stx_string' and 'srx_string' alongside the applicable contest fields. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-03'> 'The requests of a QSO and their ends' {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST give transmit messageToSend while sending and withdraw it on a Hound
             limit or an end without a new start. Outside an active QSO or CQ it is absent except
             for a waiting answer ('CL-010-42'). A change of activity alone cannot restart halted
             sending.
             The QSO also withdraws messageToSend while the other station's period after its newest
             transmission to him can end the QSO without another transmission of the shack, so that
             the transmitter is not keyed for a message that is not sent. endPending is true
             meanwhile. This holds from the start of two transmissions alone: the Hound's Tx3,
             which the Fox's RR73 can complete ('CL-024-04'), but not its Tx1, since the Fox gives
             his report before his RR73; and, outside the Hound, one after which the judgement of
             his next period can give him up ('CL-010-45'). With leaveWhenWorkingAnother that is
             every one until he has answered; without it, or once he has answered, only one after
             which the limit is reached if it stays unanswered, by the counts and the PSK case as
             they stand. Every other transmission leaves messageToSend in place.
             Outside the Hound the QSO decides anew, at each list of an earlier period taken after
             that start, whether he can be given up. This can withdraw the message or give it back.
             The message comes back at once when a message of his changes the step, a CallStation
             continues the QSO or the Hound is entered or left. Otherwise it comes back when the
             QSO has taken the list of a period later than that of the transmission, complete or
             not, and goes on. A Hound limit and the end of the QSO make endPending false without
             giving the message back. */
        require 'CL-111-10' { in :>> qso = qso; }
        require 'CL-010-02' { in :>> qso = qso; }
        require 'CL-010-45' { in :>> qso = qso; }
        require 'CL-024-04' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-111-02'>
    'Sending begins only by a start or by a call to a station that answers a CQ'
    {
        subject qso : WsjtRustQSO::QSO;
        doc /* The QSO MUST wait for a QSO start, either StartCQ or CallStation, before it begins
             sending, except when it calls a station that answers a CQ ('CL-010-54'). An accepted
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

    requirement <'CL-010-54'> 'Who answers a CQ is called without a start while Auto is off' {
        subject qso : WsjtRustQSO::QSO;
        doc /* While autoOn is false, the QSO MUST call the station of the first RankedMessage of a
             complete RankedList when its resultKind is callsOwnCallsign, with every effect of an
             accepted CallStation on that message. It does so at the lists it takes during a CQ,
             whoever began it, and after a CQ that ended with cqCallsMade up to the list of the
             period right after the last call. An accepted CallStation, HaltQSO or entry into the
             Hound ends this at once. The call is refused as a CallStation is ('CL-111-02'), but a
             refusal gives no StartRefused and leaves the CQ as it is. */
        require 'CL-010-01' { in :>> qso = qso; }
        require WsjtRustRankingRequirements::'CL-039-40' {
            in :>> ranking = (qso.that as WsjtRustShack::OwnStation).ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-058'>
    'Who answers a CQ made by hand is worked by itself, the strongest first'
    {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-010-54' { subject :>> qso = station.qso; }
            verify 'CL-111-02' { subject :>> qso = station.qso; }
            verify 'CL-011-04' { subject :>> qso = station.qso; }
            verify 'CL-010-41' { subject :>> qso = station.qso; }
            verify WsjtRustRankingRequirements::'CL-039-40' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-042-09' {
                subject :>> ranking = station.ranking; }
        }
    }

    requirement <'CL-010-11'> 'The Rx and Tx offsets of a QSO' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At a start with a station, including an answer, the QSO MUST ask receive for the
             selected message's Rx offset and give transmit the opposite parity. Outside the
             Hound, during a QSO with a station, it also asks receive for the frequency of every
             message of the other station to the shack, a repeat too. During the QSO no other
             message moves the Rx offset, and following the other station leaves the Tx offset
             where it is.
             The station starts with odd parity and keeps its parity across QSOs and a StartCQ,
             which moves neither offset. The Hound uses odd parity and its own Tx offset rules.
             Otherwise the QSO seeks at the start a Tx offset clear of the selected signal and
             other remembered signals of that station in its period. With Hold Tx it keeps a Tx
             offset that is already clear. */
        require 'CL-024-04' { in :>> qso = qso; }
        require 'CL-010-47' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-47'> 'The Tx offset choice among the free places' {
        subject qso : WsjtRustQSO::QSO;
        doc /* TxOffsetChoice MUST leave the clearance in FreeSlotChoiceLimits between the chosen
             signal and each supplied signal. Each signal extends from its offset up by the signal
             width of the OperatingMode (signalWidthHz). A move must also avoid overlap with the
             current signal. With no candidate it gives no choice.
             The choice favours offsets clear of decoded stations and normally uses the quietest
             preferred offset. A choice by nearness, including one without measured levels, gives
             no level. Free also requires a whole signal inside a free slot ('CL-010-35'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-35'> 'The Tx offset moved to the quietest free slot' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At Free the QSO MUST ask transmit once for the quietest suitable free slot or give
             NoFreeSlot without moving, including when receive gives no free slot status. It keeps
             clear of the other station's signals in his newest known period, when working a
             station. Free applies even with Hold Tx or the Hound and leaves the Rx offset, parity
             and QSO unchanged. */
        require 'CL-010-47' { in :>> qso = qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-53'> 'The Tx offset stays where Tx=Rx put it until the next station' {
        subject qso : WsjtRustQSO::QSO;
        doc /* At MoveToRxOffset the QSO MUST ask transmit to put the Tx offset on the Rx offset,
             in every activity and with Auto on or off, and keep it there (txOffsetKept) until
             the next accepted CallStation, which chooses the Tx offset by 'CL-010-11'. The
             keeping ends earlier when the operator chooses another Tx offset, Free included, or
             the Fox's report sets it ('CL-024-04'). A Free refused with NoFreeSlot does not end
             it.
             A request that transmit does not take ('CL-009-03') starts no keeping and leaves one
             that lasts as it is. MoveToRxOffset leaves the Rx offset, parity, QSO and Auto
             unchanged. The QSO takes each MoveToRxOffset and MoveToFreeSlot to its end before
             the next of either. */
        @BuildStatus { build = BuildProgress::built; }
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
        doc /* The Hound MUST send only Tx1 or Tx3 in odd periods and end a running CQ on entry.
             It refuses a start on an odd period or another Hound's R and signal report.
             For Tx1 below the calling range the QSO asks transmit for a higher offset unless
             txOffsetKept is true. His report to the shack calls for Tx3 from its SNR and a Tx
             offset at his frequency or displaced on a repeat.
             The Fox's RR73 addressed to the shack completes the QSO even in a multi-message. RRR
             does not. */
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
            verify 'CL-010-42';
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
            verify 'CL-010-42';
            verify 'CL-010-12';
            verify 'CL-010-34';
        }
    }
}
