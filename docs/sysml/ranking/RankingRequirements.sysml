package WsjtRustRankingRequirements {
    doc /* The rules of ranking and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-039-02'> 'The decoded messages of a period ranked' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* For each PeriodDecoded, ranking MUST give the QSO, Auto and Band Activity one
             RankedList in the same order, using the selected contest or, without one, the
             station's operating strategy and its current settings. The list covers the group
             of 'CL-039-40' and the messages numbered from firstNumber up to but excluding
             nextNumber that arrived while receive was ready since the last NewSource or loss of
             readiness. Every list holds the waiting callers as they are when it is given, the
             first of a period after the QSO has read that period's messages. Ranking gives the
             latest period again when a caller has left waitingCallers after its list, on the
             changes in 'CL-010-13' or at the end of a QSO with another station, without its
             messages if it has dropped them.
             At a change to another band ranking drops the messages and the latest list of the
             former band, as at a NewSource: nothing received before the change is listed after
             it, neither in the list of the period in which the band changed nor in the latest
             period given again. A band that is unknown for a time and comes back the same is no
             change.
             Under either selection a message is eligible for a rank unless 'CL-042-09' or
             'CL-039-39' gives it none, it is the station's own or, outside the Hound, it is a
             DXpedition message or its sender has a callsign the QSO cannot call under the
             activity in force. A station whose rank 'CL-097-15' withholds is not eligible, nor,
             except as 'CL-039-40' says, is the station logged last ('CL-010-51'), even with
             skipWorked off.
             Each decoded message gives one RankedMessage except a DXpedition message, which gives
             one for each of its two addressees. Ranking and the QSO identify the sender by its
             decoded callsign or resolved hash in capitals without angle brackets, leaving
             messages without a sender unranked. For the two individual messages and to break a
             tie in the list, the shack's callsign comes first if present, otherwise the first
             addressee. */
        require 'CL-042-09' { in :>> ranking = ranking; }
        require 'CL-097-02' { in :>> ranking = ranking; }
        require 'CL-097-03' { in :>> ranking = ranking; }
        require 'CL-063-04' { in :>> ranking = ranking; }
        require 'CL-010-13' { in :>> ranking = ranking; }
        require 'CL-055-02' { in :>> ranking = ranking; }
        require 'CL-042-02' { in :>> ranking = ranking; }
        require 'CL-039-33' { in :>> ranking = ranking; }
        require 'CL-097-15' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-039-040'> 'Each period\'s decoded messages ranked' {
        subject ranking : WsjtRustRanking::Ranking;
        objective { verify 'CL-039-02'; verify 'CL-097-02'; verify 'CL-063-04'; }
    }

    requirement <'CL-097-02'>
    'Wanted stations and candidates ranked by the operating strategy\'s filters'
    {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Under an operating strategy ranking MUST rank, beside the group of 'CL-039-40',
             eligible ('CL-039-02') wanted stations and candidates that pass its filters, on every
             band alike. The strategy can skip candidates worked on this band in this
             OperatingMode and sets the minimum SNR for candidates and wanted messages. The reason
             gives the first exclusion or what qualified the message and may be empty for a
             candidate. */
        require 'CL-039-40' { in :>> ranking = ranking; }
        require 'CL-039-39' { in :>> ranking = ranking; }
        require 'CL-042-01' { in :>> ranking = ranking; }
        require 'CL-124-02' { in :>> ranking = ranking; }
        require 'CL-097-15' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-097-030'> 'A callsign that ends in /R ranked like any other' {
        subject ranking : WsjtRustRanking::Ranking;
        objective { verify 'CL-097-02'; verify 'CL-063-04'; }
    }

    requirement <'CL-097-15'> 'No rank in the retry pause after a QSO or while he works another' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* When a QSO's otherCallsign clears or changes to another callsign, ranking MUST
             withhold the departing station's rank on the QSO's band and in its OperatingMode for
             the selection's retryMinutes at that end. The RetryPause starts at the newest period
             known then and ends on expiry or a new QSO with that station. An unknown band matches
             only an unknown band.
             A station the QSO left with the reason worksAnother gets no RetryPause. In its place
             ranking withholds his rank on that band and in that OperatingMode until he is free or
             a new QSO with him begins. He is free once, in a period after the one he was left in,
             he calls CQ, or sends RR73 or 73 to another station and in that period sends no other
             station a message without one of these. From that period the general rules of rank
             apply again ('CL-097-02', 'CL-063-04'). This withholding has no end by time and is not
             among retryPauses.
             Neither holds for the message a waiting caller waits with ('CL-010-55') nor, under the
             Hound, for a message to the shack other than RR73 and 73. The controls get the running
             pauses and their end times. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-03'> 'Ordered by the operating strategy\'s criteria' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST put after the group of 'CL-039-40' the wanted stations, then other
             candidates and finally messages without a rank. Among the wanted stations, among the
             other candidates and among unranked messages with a sender, the operating strategy's
             criteria apply in the order set, with the lower messageNumber deciding ties. Messages
             without a sender follow in decoding order. */
        require 'CL-039-40' { in :>> ranking = ranking; }
        require 'CL-042-01' { in :>> ranking = ranking; }
        require 'CL-039-10' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-40'>
    'The waiting callers ranked first, among themselves in the order of the ranking'
    {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST put the QSO's waitingCallers ('CL-010-55'), as far as their messages are
             eligible ('CL-039-02'), first in every RankedList, on every band, under every
             operating strategy and under a contest, each once with the message he waits with,
             also where that is of an earlier period, and each with a rank and the resultKind
             callsOwnCallsign.
             Among themselves they stand in the order of 'CL-124-02' and then of 'CL-097-03' or,
             under a contest, of 'CL-063-04'. Whatever makes the selection leave a station out,
             such as a filter, the minimum SNR, that he was worked before, the bands of a contest
             or a duplicate QSO, and being the station logged last leave out no caller, and that
             order alone gives his place.
             Any other message to the shack has no rank. Under the Hound nobody waits, and the
             eligible messages of the period to the shack other than RR73 and 73 form this group;
             what is said here of a caller holds for their senders. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-042-01'> 'What of a station is not WorkedBefore' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST judge what is new by the operating strategy's WorkedBeforeScope and
             WorkedBeforeBasis in its selected window. Ranking cannot claim a new result without
             the key or, for a band scope, the band. It cannot claim a new grid square if a record
             for that callsign in the window lacks a grid locator. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-042-001'> 'Each key WorkedBefore or not, by scope and basis' {
        subject ranking : WsjtRustRanking::Ranking;
        objective { verify 'CL-042-01'; }
    }

    requirement <'CL-039-39'> 'A CQ is for the station unless it names somebody else' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST take a CQ as for the station unless its CQ directive names somebody
             else, and give a CQ that is not for the station no rank.
             Somebody else is another continent or country than the shack's own; DX, unless both
             continents are known and differ; the participants of a contest that is not selected;
             and whoever answers on another frequency, named by three digits. USA names the United
             States as K does, a US state its country, and ASIA the continent as AS does. The
             shack's own country is that of its callsign. While its own continent or country is
             unknown, a CQ that names one is for somebody else.
             Every other word leaves nobody out, also an unknown one. A word accepted by the shack
             or the selection is for the station all the same. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-33'> 'The station\'s continent kept' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST give Band Activity the station's continent from the shack's setting,
             otherwise from its callsign or, failing that, the nearest DXCCEntity to its grid
             locator. It is absent if none can be found. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-055-02'> 'What ranking adds to each decoded message' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST give Band Activity, Rx Frequency and the waterfall the same individual
             RankedMessages on arrival, even while receive is not ready. They are judged as for a
             list and carry the display facts, grey and highlight, but no rank, kind or contest
             result, and a reason only when grey. The flags and callsign standing use the full
             shack log regardless of the strategy's window.
             After a worked set change, ranking refreshes the messages it still holds from the
             latest period and those received since. On receipt of a PeriodDecoded or
             at the end of a QSO with another station, changes to grey, its reason, the highlight
             or its HighlightClass reach all three before the list. On a change of the
             selection's highlights alone all three get the kept messages again, and Band
             Activity alone gets the latest list if still held, with order and all facts but the
             highlight and its HighlightClass unchanged.
             For Band Activity's mark alone, a missing grid square can come from the last locator
             this station received from that callsign during this run, across changes of band,
             OperatingMode and source. */
        require 'CL-010-13' { in :>> ranking = ranking; }
        require 'CL-042-04' { in :>> ranking = ranking; }
        require 'CL-055-07' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-055-012'>
    'A grid locator sent earlier places the station for the mark and changes nothing in ranking' {
        subject ranking : WsjtRustRanking::Ranking;
        objective { verify 'CL-055-02'; }
    }

    requirement <'CL-055-07'> 'The highlight of a decoded message' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST give each RankedMessage the first enabled HighlightClass that applies in
             the selected contest or operating strategy, with its background, or neither.
             A message is worth a call when it does not go to the shack and has, or in a list would
             have, a rank. Every HighlightClass but toOwnCallsign and namesOwnCallsign applies only
             to such a message, be it a CQ or an RRR, RR73 or 73 to another station. A CQ that is
             not worth a call is grey with its reason, whatever the reason, and no other message is
             grey.
             Callsigns count through decoded fields, with either DXpedition addressee counting for
             both messages. */
        @DiffersFromSource {
            what = "WSJT-X colours every CQ; ranking colours only one worth a call, so that the "
                + "operator sees whom he can still work ('CL-081-03').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-13'> 'What has been worked' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST use the present callsign log from workedBeforePort and the current
             CountryFile to judge what is worked and confirmed. The strategy's workedSince selects
             the records by UTC date, with today taken at the start of the period. Ranking
             refreshes the latest period on notification of changed records or CountryFile and on
             a selection change that changes the window, contest or time of selection. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-10'> 'The Most Wanted rank of a DXCCEntity' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* For the Most Wanted criterion ranking MUST use the current MostWantedList from
             settings and show the matching rank in the reason of a ranked message. A DXCCEntity
             without a matching ADIF number has no Most Wanted rank. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-042-02'> 'The ignore list' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST keep the station's ignore list in order of addition across bands for
             this run and accept additions, removals and clearing from Band Activity. It refuses
             changes while Auto is on and otherwise refuses an invalid addition or a new entry
             when full. A refusal returns the request and reason and leaves the list intact. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-042-09'> 'An ignored station never ranked' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST leave a sender whose whole callsign matches an ignore list entry
             unranked under either selection, even when it calls the shack. The reason identifies
             the ignored callsign and, for a pattern, the matching entry. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-124-02'> 'A wanted station ranked first among the callers and among the others' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST give an eligible ('CL-039-02') wanted station priority over ordinary
             candidates and, when he is a caller, over the other callers ('CL-039-40'), under
             either selection. A wantedList entry ceases to give priority to a matching callsign
             when the shack log holds a QSO with it ending at or after addedUTCMs on any band or in
             any OperatingMode, using the start if the end is missing or unreadable. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-124-03'> 'A worked exact callsign taken off the wanted list' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* On a change of records or of the wanted list, ranking MUST report each exact entry
             worked as in 'CL-124-02' to settings by WantedWorked, including QSOs from a log
             import. It reports no pattern and the initial read of the log is no change. */
        require 'CL-010-13' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-124-003'> 'The wanted entry at the end of a QSO' {
        subject shack : WsjtRustShack::Shack;
        objective {
            verify 'CL-124-03' { subject :>> ranking = shack.stations.ranking; }
            verify WsjtRustSettingsRequirements::'CL-039-01' {
                subject :>> settings = shack.settings; }
        }
    }

    requirement <'CL-042-04'>
    'An OperatorAlert for each newly ranked station, a ring for each call'
    {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* On arrival ranking MUST record a ring for a message to the shack that needs an answer
             ('CL-010-02') or, under the Hound, one other than RR73 and 73 as in 'CL-039-40', even
             without a rank, except from an ignored station or the other station of the QSO. A
             waiting caller listed again does not ring again. Ranking also records an
             OperatorAlert for each ranked wanted message and for ranked candidates, restricting
             contest candidates to new Multipliers and suppressing repeated candidate alerts for
             the same callsign and band. With the selection's sound off it still records the
             alerts and gives rings their own sound.
             Ranking judges each message once for alerts, using the first addressee in ranking's
             individual messages for a DXpedition. Band Activity receives the latest entries of
             this run, oldest first, losing the oldest when full. Clearing the history preserves
             the sequence of ids and suppression of repeats, and is refused without change while
             Auto is on. */
        require 'CL-097-02' { in :>> ranking = ranking; }
        require 'CL-063-04' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-063-09'> 'The QSOs of the selected contest counted by its rules' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Under a contest ranking MUST give the ContestTally from the shared shack log for the
             selected Contest ID and QSOs starting at or after contestSelectedAt, counting none
             without a usable selection time. It counts qualifying bands and modes by the
             contest's duplicate QSO, Multiplier and points rules. Records with an unknown band or
             unreadable start do not count, and points that require an unknown distance contribute
             zero. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-063-04'> 'A contest\'s stations ranked by what they are worth' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Under a contest ranking MUST rank, beside the group of 'CL-039-40', eligible
             ('CL-039-02') messages only on the contest's bands: wanted ones even for a duplicate
             QSO, other candidates only when they pass the contest's filters and are no duplicate.
             The reason gives the exclusion or the grounds for the rank, and only the grounds can
             be empty.
             Among the wanted stations and among the other candidates a new Multiplier comes
             first, then more points, stronger SNR and lower messageNumber, as the QSO also
             compares them. Missing contest facts count as no new Multiplier and missing points as
             zero. Unranked messages follow in that order with messages without a sender last. */
        require 'CL-039-39' { in :>> ranking = ranking; }
        require 'CL-039-40' { in :>> ranking = ranking; }
        require 'CL-124-02' { in :>> ranking = ranking; }
        require 'CL-063-09' { in :>> ranking = ranking; }
        require 'CL-097-15' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-097-031'> 'One strategy order and the reasons for each place' {
        subject ranking : WsjtRustRanking::Ranking;
        objective {
            verify 'CL-039-02';
            verify 'CL-097-02';
            verify 'CL-097-03';
            verify 'CL-039-40';
            verify 'CL-042-01';
            verify 'CL-039-10';
            verify 'CL-124-02';
        }
    }

    verification <'TC-097-032'> 'A waiting caller, the retry pause and the station logged last' {
        subject ranking : WsjtRustRanking::Ranking;
        objective {
            verify 'CL-039-40';
            verify 'CL-039-02';
            verify 'CL-097-15';
        }
    }

    verification <'TC-042-009'> 'Ignored stations and the alerts that reach the operator' {
        subject ranking : WsjtRustRanking::Ranking;
        objective {
            verify 'CL-042-02';
            verify 'CL-042-09';
            verify 'CL-042-04';
            verify 'CL-055-07';
        }
    }

    verification <'TC-055-013'> 'The same facts and colours on both displays' {
        subject ranking : WsjtRustRanking::Ranking;
        objective {
            verify 'CL-039-39';
            verify 'CL-039-33';
            verify 'CL-055-02';
            verify 'CL-055-07';
            verify 'CL-010-13';
        }
    }

    verification <'TC-063-015'>
    'The order, score, grey and colour of a contest including duplicate QSOs'
    {
        subject ranking : WsjtRustRanking::Ranking;
        objective {
            verify 'CL-063-04';
            verify 'CL-039-40';
            verify 'CL-063-09';
            verify 'CL-124-02';
            verify 'CL-055-07';
        }
    }

    verification <'TC-124-004'> 'Wanted priority ends for the callsign worked' {
        subject ranking : WsjtRustRanking::Ranking;
        objective {
            verify 'CL-124-02';
            verify 'CL-124-03';
        }
    }
}
