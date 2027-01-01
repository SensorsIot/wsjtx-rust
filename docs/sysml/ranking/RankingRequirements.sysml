package WsjtRustRankingRequirements {
    doc /* The rules of ranking and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-039-02'> 'The decoded messages of a period ranked' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* For each PeriodDecoded, ranking MUST give the QSO, Auto and Band Activity one
             RankedList in the same order ('FR-066'), using the selected contest or, without one,
             the station's operating strategy and its current settings. The list covers the
             WaitingCallers of 'CL-039-40' and the messages numbered from firstNumber up to but
             excluding nextNumber that arrived while receive was ready since the last NewSource,
             loss of readiness or change to another band. Every list holds the waiting callers as
             they are when it is given, the first of a period after the QSO has read that period's
             messages. Ranking gives the latest period again when a caller has left waitingCallers
             after its list, on the changes in 'CL-010-13' or at the end of a QSO with another
             station, without its messages if it has dropped them.
             Each decoded message gives one RankedMessage except a DXpedition message, which gives
             one for each of its two addressees. Ranking and the QSO identify the sender by its
             decoded callsign or resolved hash in capitals without angle brackets. For the two
             individual messages and to break a tie between them in the list, the shack's callsign
             comes first if present, otherwise the first addressee. */
        require 'CL-042-09' { in :>> ranking = ranking; }
        require 'CL-097-02' { in :>> ranking = ranking; }
        require 'CL-097-03' { in :>> ranking = ranking; }
        require 'CL-063-04' { in :>> ranking = ranking; }
        require 'CL-010-13' { in :>> ranking = ranking; }
        require 'CL-055-02' { in :>> ranking = ranking; }
        require 'CL-042-02' { in :>> ranking = ranking; }
        require 'CL-039-33' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-039-040'> 'Each period\'s decoded messages ranked' {
        subject ranking : WsjtRustRanking::Ranking;
        objective { verify 'CL-039-02'; verify 'CL-097-02'; verify 'CL-063-04'; }
    }

    requirement <'CL-097-02'> 'The class of each OtherStation found' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST find the class of each sender by 'FR-064' and 'FR-065', under an
             operating strategy and a contest alike, and give it with the reason that decided it
             (rankingClass, why). The reason may be empty for a candidate alone.
             A contest has no treat73AsCQ; under it ranking takes "Treat 73 as CQ" as on.
             Outside the Hound the shack cannot call the sender of a DXpedition message nor one
             whose callsign the QSO cannot call under the activity in force. The station's own
             message has no class. */
        require 'CL-039-40' { in :>> ranking = ranking; }
        require 'CL-039-39' { in :>> ranking = ranking; }
        require 'CL-042-09' { in :>> ranking = ranking; }
        require 'CL-063-04' { in :>> ranking = ranking; }
        require 'CL-010-13' { in :>> ranking = ranking; }
        require 'CL-042-01' { in :>> ranking = ranking; }
        require 'CL-097-15' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-097-030'> 'A callsign that ends in /R ranked like any other' {
        subject ranking : WsjtRustRanking::Ranking;
        objective { verify 'CL-097-02'; verify 'CL-063-04'; }
    }

    requirement <'CL-097-15'> 'How long an OtherStation halted or given up waits' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* For class 3 of 'FR-064' ranking MUST count the time since an OtherStation was halted
             or given up as a RetryPause, from the newest period known when HaltQSO or the giving
             up at the CallLimit ('CL-010-45') ends a QSO with it, as left says ('CL-010-46'), on
             the QSO's band and in its OperatingMode. The RetryPause ends when that time is over or
             a new QSO with that station begins. An unknown band matches only an unknown band.
             No other end of a QSO starts one. A station left with the reason worksAnother gets
             none.
             Ranking gives the running pauses with their end times in retryPauses. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-097-03'> 'The RankedMessages sorted by the criteria' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST sort the RankedMessages by 'FR-066', under an operating strategy and a
             contest alike, with the criteria of the selection's RankingKeys::order behind the
             class. The lower messageNumber decides a tie. Messages without a class follow last, in
             decoding order. */
        require 'CL-042-01' { in :>> ranking = ranking; }
        require 'CL-039-10' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-039-40'> 'The WaitingCallers taken into every RankedList' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* For class 0 of 'FR-064' ranking MUST take the QSO's waitingCallers ('CL-010-55') into
             every RankedList, each once with the message he waits with, also where that is of an
             earlier period. One of class 0 has the resultKind callsOwnCallsign, one of class 7
             has none. Under the Hound nobody waits, and the senders of the period's calls by
             'FR-075' take their place. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-042-01'> 'What of an OtherStation is new, worked or confirmed' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST judge what is new by 'FR-070' and 'FR-071' among the records that count
             ('CL-010-13'). Without the key or, on Band, without the band it claims nothing new. It
             claims no new gridSquare or gridField while one of these records of that callsign lacks
             a grid locator.
             It also finds for 'FR-076' whether the entity is worked and whether it is confirmed.
             What of the entity is unknown is not new and not confirmed: it allows class 4 and
             never class 5, and the reason says what is unknown, not that it was worked. */
        require 'CL-010-13' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-042-001'> 'Each key found new, worked or confirmed' {
        subject ranking : WsjtRustRanking::Ranking;
        objective { verify 'CL-042-01'; }
    }

    requirement <'CL-039-39'> 'A CQ is for the station unless it names somebody else' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST take a CQ as for the station unless its CQDirective names somebody
             else, and then as meant for someone else (class 6 of 'FR-064').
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
             RankedMessages on arrival, even while receive is not ready. They have the
             class they have in a list and carry it with the display facts, grey and highlight, but
             no rank, kind or contest result, and a reason only when grey. The flags and callsign
             standing use the full shack log regardless of the strategy's window.
             After a worked set change, ranking refreshes the messages it still holds from the
             latest period and those received since. On receipt of a PeriodDecoded or
             at the end of a QSO with another station, changes to the class, grey, its reason, the
             highlight or its HighlightClass reach all three before the list. On a change of the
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
             A message is worth a call when it does not go to the shack and is of a class Auto may
             call ('FR-046'). Every HighlightClass but toOwnCallsign and namesOwnCallsign applies
             only to such a message. A message that 'FR-067' shows in grey is marked grey with its
             reason.
             Callsigns count through decoded fields, with either DXpedition addressee counting for
             both messages. */
        @DiffersFromSource {
            what = "WSJT-X colours every CQ; ranking colours only one worth a call, so that the "
                + "operator sees whom he can still work ('CL-081-03').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-010-13'> 'What has been worked' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST use the present callsign log from workedBeforePort and the current
             CountryFile to judge what is worked and confirmed. For 'FR-072' the strategy's
             workedSince selects the records by UTC date, with today taken at the start of the
             period, and a contest starts at contestSelectedAt ('CL-063-09'). Ranking
             refreshes the latest period on notification of changed records or CountryFile and on
             a selection change that changes the window, contest or time of selection. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-039-10'> 'The Most Wanted rank of a DXCCEntity' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* For the criterion Most wanted DXCC entity ('FR-069') ranking MUST use the current
             MostWantedList from settings and show the matching Most Wanted rank in the reason of a
             message Auto may call ('FR-046'). A DXCCEntity without a matching ADIF number has no
             Most Wanted rank. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-042-02'> 'The ignoreList' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Ranking MUST keep the station's ignoreList in order of addition and accept additions,
             removals and clearing from Band Activity. An entry holds over bands,
             OperatingStrategies, contests and runs until the operator takes it off. Ranking refuses
             changes while Auto is on and otherwise refuses an invalid addition or a new entry when
             full. A refusal returns the request and reason and leaves the list intact.
             For this list alone, DXCCEntities of the CountryFile with the same dxccNumber are one
             DXCCEntity; one without a number stands for itself. It stands on the list once, under
             the one of its shownNames that DisplayedDXCCEntity::ignoreEntry gives. An addition or a
             removal may name it by any of its shownNames, in small letters or capitals. A text that
             is such a shownName means the DXCCEntity, not a callsign. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-042-09'> 'An ignored station recognized' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* For class 7 of 'FR-064' ranking MUST take a sender as on the ignoreList when its
             whole callsign matches an entry or its DXCCEntity is one. The reason names the ignored
             callsign or DXCCEntity and, for a pattern, the matching entry. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-124-03'> 'A worked exact callsign taken off the wanted list' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* On a change of records or of the wanted list, ranking MUST report each exact entry
             worked to settings by WantedWorked, including QSOs from a LogImport. An entry is
             worked when the shack log holds a QSO with its callsign ending at or after addedUTCMs,
             on any band and in any OperatingMode, using the start if the end is missing or
             unreadable. Ranking reports no pattern and the initial read of the log is no change. */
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
    'An OperatorAlert for each new station Auto may call, a ring for each call'
    {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* On arrival ranking MUST record a ring for a message to the shack that needs an answer
             ('CL-010-02') or, under the Hound, for a call by 'FR-075', whatever its class, except
             from an ignored station or the other station of the QSO. A waiting caller listed again
             does not ring again. Of the other messages of a class Auto may call ('FR-046') ranking
             also records an OperatorAlert for each whose sender matches a wantedList entry and for
             the rest, the candidates, restricting contest candidates to new Multipliers and
             suppressing repeated candidate alerts for the same callsign and band. With the
             selection's sound off it still records the alerts and gives rings their own sound.
             A wantedList entry, a pattern too, does not count for a callsign with which the shack
             log holds a QSO ended since the entry was added, judged as in 'CL-124-03'.
             Ranking judges each message once for alerts, using the first addressee in ranking's
             individual messages for a DXpedition. Band Activity receives the latest entries of
             this run, oldest first, losing the oldest when full. Clearing the history preserves
             the sequence of ids and suppression of repeats, and is refused without change while
             Auto is on. */
        require 'CL-097-02' { in :>> ranking = ranking; }
        require 'CL-063-04' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-063-09'> 'The QSOs of the selected contest counted by its rules' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Under a contest ranking MUST give the ContestTally from the shared shack log for the
             selected Contest ID and QSOs starting at or after contestSelectedAt, counting none
             without a usable selection time. It counts qualifying bands and modes by the
             contest's DuplicateQSO, Multiplier and points rules. Records with an unknown band or
             unreadable start do not count, and points that require an unknown distance contribute
             zero. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-063-04'> 'What a contest says of each message' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* Under a contest ranking MUST judge for class 5 of 'FR-064' whether a QSO would be a
             DuplicateQSO by the contest's duplicateQSORule. It also judges whether the band counts
             by Contest::bands, an unknown band counting as none of them, and gives the contest
             facts of each message with a sender (ContestRankingResult). */
        require 'CL-063-09' { in :>> ranking = ranking; }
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
        }
    }

    verification <'TC-097-032'> 'The waiting callers, and how long a station left waits' {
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
    'The order, score, grey and colour of a contest including DuplicateQSOs'
    {
        subject ranking : WsjtRustRanking::Ranking;
        objective {
            verify 'CL-063-04';
            verify 'CL-039-40';
            verify 'CL-063-09';
            verify 'CL-055-07';
            verify 'CL-097-03';
            verify 'CL-042-01';
        }
    }

    verification <'TC-124-004'> 'A wanted entry ends for the callsign worked' {
        subject ranking : WsjtRustRanking::Ranking;
        objective { verify 'CL-124-03'; verify 'CL-042-04'; }
    }
}
