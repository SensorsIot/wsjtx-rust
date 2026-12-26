package WsjtRustRankingRequirements {
    doc /* The rules of ranking and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;
    private import WsjtRustSettings::WorkedBeforeScope;
    private import WsjtRustSettings::WorkedBeforeBasis;
    private import WsjtRustSettings::DuplicateQSORule;
    private import WsjtRustSettings::PointsRule;
    private import WsjtRustSettings::MultiplierRule;
    private import WsjtRustSettings::CountedModes;
    private import WsjtRustSettings::RegionKind;
    private import WsjtRustSettings::WindowKind;
    private import WsjtRustRanking::WorkedBeforeResult;

    requirement <'CL-039-02'> 'The decoded messages of a period ranked' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* While the station is active, ranking MUST keep the decoded messages of each period
             ranked under the contest selected for the shack (settingsPort.selectedContest) while
             there is one, else under the station's operating strategy (selectedStrategy), one
             RankedMessage for each decoded message and two for a DXpedition message, given as one
             RankedList for the period. That contest or strategy is here the selection.
             Every decoded message has a RankedMessage, whatever its family; one that names an
             other station is ranked, one that names none has no rank and the why
             WhyText::noOtherStation. The other station of a
             decoded message is the station that transmits it, named by a field of its fields
             (PayloadFields): of StandardFields, RTTYRoundupFields, FieldDayFields and EuVHFFields
             fromCallsign; of NonstandardFields fullCallsign with cq, else hashedCallsign with
             hashSecond, else fullCallsign; of DXpeditionFields hashedCallsign, the DXpedition. A
             field names a station only when it holds a callsign (CallsignFieldKind::isCallsign)
             or a hashed callsign receive has filled in. Every other decoded message names no
             other station: one of FreeTextFields, a Fox's code of 'CL-024-07' among them, or of
             TelemetryFields, and one without fields, of the family wspr or a SuperFox's free text
             or verification code ('CL-007-16'); whether a Fox's code shows is Band Activity's
             ('CL-010-09'). Of the two RankedMessages of a DXpedition message one is the message
             as an RR73 to its first callsign, the other the message with the signal report to its
             second (dxpeditionAddressee); both name the DXpedition as the other station. The
             first of the two is the one that goes to the shack's callsign, else the one to its
             first callsign; where every key of CL-097-03 or CL-063-04 ties, it stands before the
             other.
             For each PeriodDecoded the band picture gives (bandPicturePort.periodDecoded,
             'CL-007-01'), ranking evaluates the decoded messages of its span, from firstNumber up
             to, not including, nextNumber, that the band picture gave it (decodedMessage) since
             the latest NewSource (newSource) and while receive was ready (receiveReady), and
             gives one RankedList that names that PeriodDecoded (rankedListPort, rankingPort); a
             decoded message of the span not given so has no RankedMessage in the list.
             Ranking keeps the latest PeriodDecoded, the decoded messages of its span and those
             given since it, until a PeriodDecoded of their own comes, and drops all those messages
             with each NewSource and when receiveReady becomes false, as the band picture drops its
             own ('CL-008-03').
             When a worked set changes (CL-010-13), and when a QSO with a station ends
             (CL-097-15), ranking evaluates the latest PeriodDecoded again, with what it reads
             then, and gives its RankedList again on both ports; after such a drop that RankedList
             names the PeriodDecoded and holds no RankedMessage.
             Under an operating strategy the RankedMessages are found by CL-097-02 and
             ordered by CL-097-03; under a selected contest both by CL-063-04. The keys are the
             rankingKeys of the selection as the settings hold them
             (settingsPort.operatingStrategies, settingsPort.contests); a changed key counts from
             the next evaluation.
             RankedList::offBand is true while the rankingKeys have bands and the station's band
             (band) is unknown or none of them, and under a contest also while the band is unknown
             or none of the contest's bands; then no RankedMessage of the list has a rank. An
             operating strategy without bands is never off band, also while the band is unknown.
             Ranking evaluates with what it reads at that moment: the selection and its keys, the
             station's band and OperatingMode, the settings' lists, the worked sets of CL-010-13
             and the count of CL-063-09, who hears the station (bandPicturePort.heardBy), the
             retry pauses of CL-097-15, and as its moment the start of the period
             (periodStartMs). */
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

    metadata noOtherStationWhy : CoderChoice about 'CL-039-02',
        WsjtRustRanking::WhyText::noOtherStation {
        what = "the why of a RankedMessage whose decoded message names no other station";
    }

    verification <'TC-039-040'> 'Each period\'s decoded messages ranked' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def EvaluationTrigger {
            enum periodDecodedGiven; enum setsChanged;
            enum qsoEnded {
                doc /* The other callsign becomes absent after the PeriodDecoded, and in a second
                       run another callsign: the RankedList of that period once more on both
                       ports. */
            }
        }
        enum def SelectionKind { enum strategySelected; enum contestSelected; }
        enum def SpanKept {
            enum allKept;
            enum givenBeforeNewSource {
                doc /* A decoded message with a number in the span given before the latest
                       NewSource, and one of the new source with a number in the span after
                       it. */
            }
            enum receiveNotReady {
                doc /* A decoded message of the span given while receive was not ready. */
            }
            enum newSourceAfterPeriodDecoded {
                doc /* A NewSource after the PeriodDecoded; its run: trigger setsChanged. */
            }
            enum receiveNotReadyAfterPeriodDecoded {
                doc /* Receive becomes not ready after the PeriodDecoded; its run: trigger
                       setsChanged. */
            }
        }
        enum def StationBand { enum onBands; enum offStrategyBands; enum offContestBands; }
        enum def DecodedMessageForm {
            enum standardMessage; enum nonstandardCallsign;
            enum dxpedition {
                doc /* The Fox's hashed callsign filled in; its runs: neither callsign the
                       shack's, and the shack's callsign as the second callsign with stationBand
                       offStrategyBands. */
            }
            enum filledHash; enum unresolvedHash; enum freeText;
        }
        enum def Meanwhile {
            enum nothingMeanwhile;
            enum keysChanged {
                doc /* A key of the selection changed in the settings; its
                       runs: selectionKind strategySelected, and contestSelected with a second
                       contest in the settings. */
            }
        }
        in trigger : EvaluationTrigger default EvaluationTrigger::periodDecodedGiven {
            ref :> ranking.bandPicturePort.periodDecoded; ref :> ranking.workedBeforePort.records;
            ref :> ranking.otherCallsign; }
        in selectionKind : SelectionKind default SelectionKind::strategySelected {
            ref :> ranking.selectedStrategy; ref :> ranking.settingsPort.selectedContest; }
        in stationBand : StationBand default StationBand::onBands {
            ref :> ranking.band; ref :> ranking.settingsPort.operatingStrategies;
            ref :> ranking.settingsPort.contests; }
        assert constraint contestBandsOnlyUnderContest {
            stationBand != StationBand::offContestBands
                or selectionKind == SelectionKind::contestSelected }
        in messageForm : DecodedMessageForm default DecodedMessageForm::standardMessage {
            ref :> ranking.bandPicturePort.decodedMessage; }
        in spanKept : SpanKept default SpanKept::allKept {
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.bandPicturePort.newSource;
            ref :> ranking.bandPicturePort.receiveReady; }
        in meanwhile : Meanwhile default Meanwhile::nothingMeanwhile {
            ref :> ranking.settingsPort.operatingStrategies; ref :> ranking.settingsPort.contests; }
        objective { verify 'CL-039-02'; }
    }

    requirement <'CL-097-02'>
    'Ranked only on the operating strategy\'s bands, a station that calls, then the filter'
    {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* When ranking evaluates a decoded message under a selected operating strategy, it
             MUST give it a rank only on the strategy's bands and only while its station can be
             called, there whenever that station calls the station, and else only to a wanted one
             or one that passes every line asked of it, and name in its RankedMessage the line that
             fails. These tests are made in this order, and the first that applies decides; the
             order counts. A decoded message that none halts has a rank.
             The other station is ignored (CL-042-09): no rank.
             The decoded message is a CQ that CL-039-03 leaves to others: no rank, grey, with that
             requirement's why.
             The other station's callsign is the shack's callsign: no rank, why
             WhyText::ownMessage.
             The strategy has bands and the station's band is none of them: no rank, why
             bandNotInOperatingStrategy, while the station's band is unknown unknownBand. A
             strategy without bands ranks on every band.
             The other station cannot be called: the QSO would answer a CallStation on this
             decoded message under the activity in force (activityInForce) with
             StartRefusal::stationNotCallable or callsignsNotSendable ('CL-010-01', 'CL-010-12',
             'CL-111-02'), what the station itself lacks for a start left aside: no rank, why
             cannotBeCalled. While that activity is hound this is not asked.
             The other station calls the station: a rank of the kind callsOwnCallsign, why
             callsOwnCallsignText. It calls the station with a decoded message that goes to the
             shack's callsign and is no RR73 and no 73, or is an RR73 or a 73 of a station in
             keptCallsigns, whose unlogged QSO it can go on with ('CL-010-34'). An RR73 of a
             DXpedition message is no call. A decoded message of a station with whom the
             station's QSO has ended is no call when its period starts no later than the newest
             period at that end (CL-097-15).
             The other station is in its retry pause (CL-097-15): no rank, why retryPauseText.
             The decoded message is of a wanted station, by the wanted list of the settings at
             this evaluation (CL-124-02): a rank of the kind wanted, with the why that requirement
             gives it.
             The strategy's skipWorked is on and the other station's callsign is worked on the
             station's band in the OperatingMode: the worked set of the strategy's workedSince
             gives it WorkedBeforeResult::workedThisBandAndOperatingMode: worked. With skipWorked
             off no decoded message fails this line. While the station's band is unknown no
             callsign is worked.
             The other station's callsign has fewer than three characters, no digit or no letter,
             or ends in /R: callsignGuard. The decoded message is no CQ and, with treat73AsCQ, no
             RR73 or 73 to another callsign than the shack's: notCQ.
             The region fails by RegionKind: for dx unless the station's continent (CL-039-33) and
             the other station's are both known and differ; for selected unless the other
             station's continent is known and listed: regionText.
             An SNR below the strategy's minimumSnrDb: belowMinSnr.
             WorkedBefore is true for every WorkedBeforeThing of the strategy (CL-042-01, with its
             workedBeforeScope, workedBeforeBasis and workedSince): notNew. With an empty
             workedBeforeThing no decoded message fails it.
             The DXCCEntity list: a prefix entry matches a station whose callsign begins with it;
             a DXCCEntity entry one whose DXCCEntity has that name, without regard to letter
             case, and no station without a DXCCEntity; an entry with bands matches only while
             the station's band is one of them. It fails when an excluded entry matches, or the
             included entries are not empty and none matches: dxccEntityList.
             The US-state list is asked when one of its lists is not empty. A station's state is
             known only for one whose DXCCEntity is the United States, Alaska or Hawaii: the state
             in the QSO exchange of the last RTTY Roundup message of that station among the decoded
             messages of this evaluation (in the evaluation of CL-042-04, that message alone), by
             their messageNumber, else the state the worked set gives for its callsign; a state
             sent in an earlier period counts only through the worked set. It fails when the state
             is excluded, or the included list is not empty and the state is unknown or not on it:
             stateList.
             The CQ directive list fails for a CQ whose CQ directive is excluded, and, when the
             included list is not empty, for every decoded message but a CQ whose CQ directive is
             included: cqDirective.
             Every two neighbouring tests can both apply, and the first decides.
             A candidate's why is newText and the names of the strategy's workedBeforeThing for
             which not WorkedBefore is true in the workedBeforeScope by the workedBeforeBasis,
             each as WorkedBeforeThingNames names it, in the order of declaration of
             WorkedBeforeThingNames, joined by thingSeparator;
             then with the scope thisBand onText and the station's band as ranking reads it
             (band); with bandOperatingMode onText, the band, a space and the OperatingMode as
             OperatingModeNames names it; with the scope ever, nothing more: "new DXCC, grid on
             20m", "new DXCC on 20m FT4", "new DXCC". With an empty workedBeforeThing a
             candidate's why is "" where CL-097-03 gives it no Most Wanted mark. CL-097-03 adds
             the Most Wanted mark at the end of a ranked result's why. */
        @CoderChoice { what = "the why of a ranked station that calls the station"; }
        require 'CL-042-09' { in :>> ranking = ranking; }
        require 'CL-039-03' { in :>> ranking = ranking; }
        require 'CL-042-01' { in :>> ranking = ranking; }
        require 'CL-124-02' { in :>> ranking = ranking; }
        require 'CL-097-15' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    metadata candidateWhyWords : CoderChoice about 'CL-097-02',
        WsjtRustRanking::WhyText::newText, WsjtRustRanking::WhyText::thingSeparator,
        WsjtRustRanking::WhyText::onText, WsjtRustRanking::WorkedBeforeThingNames,
        WsjtRustRanking::OperatingModeNames {
        what = "the words and separators of a candidate's why";
    }

    requirement <'CL-097-15'> 'No rank in the retry pause after a QSO' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* After each end of a QSO with a station, ranking MUST give that station no rank for
             AutoKeys::retryMinutes of the selection (CL-039-02) on the band and in the
             OperatingMode of that QSO, unless he calls the station (CL-097-02).
             A QSO with a station ends for ranking when otherCallsign, present until then, becomes
             absent or another callsign, whatever ended it: its completion, a HaltQSO of whomever,
             or a start in its place; with Auto on or off alike. A CQ has no other station, and its
             end begins no pause.
             The newest period at that end is the latest of which ranking had been given a
             DecodedMessage or a PeriodDecoded (bandPicturePort). The pause lasts from its start
             (periodStartMs) for retryMinutes as the selection has them at that end; an evaluation
             of a period that starts before the end of the pause gives him no rank, one of a
             period that starts at it or later does.
             The band and the OperatingMode are those ranking read last while that QSO was active.
             On another band and in another OperatingMode he is in no pause; one whose band was
             unknown then is in his pause only while the band is unknown.
             The pause ends only at its time and when a new QSO with him begins (otherCallsign
             becomes his): not when Auto is switched on or off, and not at a change of the
             selection or of its retryMinutes. Pauses of several stations run at the same time.
             retryPauses holds the pauses that run; a pause goes from it at the first PeriodDecoded
             whose period starts at its end or later. None is saved: at the start of ranking there
             is none. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-039-030'>
    'A decoded message ranked by the strategy\'s bands, a call of its station and the filter'
    {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def MessageUnderStrategy {
            enum aCQ; enum callsOwnCallsign;
            enum rr73OfKept {
                doc /* An RR73 to the shack's callsign of a station in keptCallsigns: a rank as a
                       station that calls the station has it. */
            }
            enum signoffOfKept { doc /* His 73: as rr73OfKept. */ }
            enum rr73OfNotKept {
                doc /* An RR73 to the shack's callsign of a station not in keptCallsigns while
                       another station is: no rank, why notCQ. */
            }
            enum dxpeditionRr73OfKept {
                doc /* The shack's callsign as the first callsign of a DXpedition message of a
                       station in keptCallsigns: no rank, why cannotBeCalled; and under hound, by
                       which this is not asked, why notCQ; its runs: the base run, and callable
                       askedNotUnderHound. */
            }
        }
        enum def Callable {
            enum canBeCalled;
            enum cqCannotBeCalled {
                doc /* The callsign of a CQ and the shack's are both nonstandard: no rank, why
                       cannotBeCalled. */
            }
            enum callerCannotBeCalled {
                doc /* The shack log's record does not allow the callsign of a station that calls
                       the station: no rank, why cannotBeCalled; its run: rankedMessage
                       callsOwnCallsign. */
            }
            enum wantedCannotBeCalled { doc /* As cqCannotBeCalled, of a wanted station. */ }
            enum askedNotUnderHound {
                doc /* As cqCannotBeCalled while hound is activityInForce: a rank. */
            }
        }
        enum def LineOfCaller {
            doc /* What a filter line says of a station that calls the station: at each value it
                   has a rank, before every station that does not call, with the kind
                   callsOwnCallsign and the why callsOwnCallsignText. */
            enum none;
            enum outsideRegion { doc /* Its run: rankedMessage callsOwnCallsign. */ }
            enum excludedDXCCEntity { doc /* Its run: rankedMessage callsOwnCallsign. */ }
            enum excludedUSState { doc /* Its run: rankedMessage callsOwnCallsign. */ }
            enum byCallsignGuard {
                doc /* A callsign that ends in /R; its run: rankedMessage callsOwnCallsign. */
            }
        }
        enum def AfterQSO {
            enum noQSOBefore;
            enum inRetryPause {
                doc /* The last period that starts before the end of the pause: a CQ of the other
                       station of the QSO ended, here logged, has no rank, why retryPauseText. */
            }
            enum afterHaltQSO { doc /* As inRetryPause, the QSO ended by HaltQSO. */ }
            enum afterStartWithAnother {
                doc /* As inRetryPause, the QSO ended by a start with another station in its place.
                       */
            }
            enum autoSwitchedInPause {
                doc /* As inRetryPause, Auto switched on and off meanwhile. */
            }
            enum selectionChangedInPause {
                doc /* As inRetryPause, by the retryMinutes of the selection at the end, another
                       strategy with fewer selected meanwhile. */
            }
            enum wantedInRetryPause { doc /* As inRetryPause, he a wanted station. */ }
            enum atEndOfPause { doc /* A period starts at the end of the pause: a rank. */ }
            enum callsInRetryPause {
                doc /* He calls the station in a later period during his pause: a rank; its run:
                       rankedMessage callsOwnCallsign. */
            }
            enum messageOfTheEnd {
                doc /* The newest period at the end holds his message to the shack's callsign: at
                       the evaluation of that period no call and no rank, why retryPauseText; its
                       run: rankedMessage callsOwnCallsign. */
            }
            enum onAnotherBand { doc /* The station's band is another one since: a rank. */ }
            enum bandUnknownAtTheEnd {
                doc /* The band is unknown at the end, and known at the evaluation: a rank. */
            }
            enum newQSOWithHim {
                doc /* A new QSO with him begins during the pause: retryPauses holds none of him. */
            }
            enum afterCQ {
                doc /* A CQ without an other station ends: retryPauses stays empty. */
            }
        }
        in callable : Callable default Callable::canBeCalled {
            ref :> ranking.bandPicturePort.decodedMessage; ref :> ranking.settingsPort.callsign;
            ref :> ranking.settingsPort.wantedList; ref :> ranking.activityInForce; }
        in lineOfCaller : LineOfCaller default LineOfCaller::none {
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.settingsPort.operatingStrategies;
            ref :> ranking.settingsPort.countryFileInUse;
            ref :> ranking.workedBeforePort.records; }
        in afterQSO : AfterQSO default AfterQSO::noQSOBefore {
            ref :> ranking.otherCallsign; ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.bandPicturePort.periodDecoded; ref :> ranking.band;
            ref :> ranking.settingsPort.wantedList; ref :> ranking.retryPauses;
            ref :> ranking.autoOn; ref :> ranking.selectedStrategy;
            ref :> ranking.settingsPort.operatingStrategies; }
        enum def SignoffAsCQ { enum asCQ; enum notAsCQ; }
        enum def USStateSource { enum fromWorkedSet; enum fromQSOExchange; }
        enum def MinimumSnr {
            enum atMinimum {
                doc /* The SNR equals minimumSnrDb: the line passes. */
            }
            enum belowMinimum {
                doc /* The SNR is one below minimumSnrDb: no rank, why belowMinSnr. */
            }
            enum callerBelowMinimum {
                doc /* A station that calls the station with an SNR below minimumSnrDb: the line is
                       not asked, and it has a rank; its run: rankedMessage callsOwnCallsign. */
            }
        }
        enum def WorkedCaller {
            enum noCaller;
            enum callerWorkedHere {
                doc /* A station that calls the station, worked on the station's band in the
                       OperatingMode: the worked line is not asked, and it has a rank; its run:
                       rankedMessage callsOwnCallsign, workedStanding
                       workedThisBandAndOperatingMode. */
            }
            enum callerNotNew {
                doc /* A station that calls the station for which WorkedBefore is true for every
                       WorkedBeforeThing of the strategy: the line is not asked, and it has a rank;
                       its run: rankedMessage callsOwnCallsign. */
            }
        }
        enum def WorkedSkip {
            enum skipped;
            enum notSkipped {
                doc /* Under a strategy with skipWorked false a station that does not call the
                       station, worked on the station's band in the OperatingMode, has a rank;
                       its run: workedStanding workedThisBandAndOperatingMode. */
            }
        }
        in workedSkip : WorkedSkip default WorkedSkip::skipped {
            ref :> ranking.settingsPort.operatingStrategies;
            ref :> ranking.workedBeforePort.records; }
        in workedCaller : WorkedCaller default WorkedCaller::noCaller {
            ref :> ranking.workedBeforePort.records;
            ref :> ranking.settingsPort.operatingStrategies; }
        in minimumSnr : MinimumSnr default MinimumSnr::atMinimum {
            ref :> ranking.settingsPort.operatingStrategies;
            ref :> ranking.bandPicturePort.decodedMessage; }
        in rankedMessage : MessageUnderStrategy default MessageUnderStrategy::aCQ {
            ref :> ranking.bandPicturePort.decodedMessage; ref :> ranking.keptCallsigns; }
        in signoffAsCQ : SignoffAsCQ default SignoffAsCQ::asCQ {
            ref :> ranking.settingsPort.operatingStrategies; }
        in per : WorkedBeforeScope default WorkedBeforeScope::thisBand {
            ref :> ranking.settingsPort.operatingStrategies; }
        in workedBeforeThingEmpty : Boolean default false {
            ref :> ranking.settingsPort.operatingStrategies; }
        in regionKind : RegionKind default RegionKind::'all' {
            ref :> ranking.settingsPort.operatingStrategies;
            ref :> ranking.settingsPort.countryFileInUse; }
        in stateFrom : USStateSource default USStateSource::fromWorkedSet {
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.workedBeforePort.records; }
        in workedStanding : WorkedBeforeResult default WorkedBeforeResult::notWorked {
            ref :> ranking.workedBeforePort.records; }
        objective { verify 'CL-097-02'; verify 'CL-097-15'; }
    }

    requirement <'CL-097-03'> 'Ordered by the operating strategy\'s criteria' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* When ranking has the RankedMessages of an evaluation under a selected operating
             strategy, it MUST order them by the criteria of the strategy, the ranked ones first
             and then the others, each next key breaking a tie of the keys before, the order of
             decoding deciding only between decoded messages equal in every other key
             (qsoValueOrder).
             The ranked results come first, by their rank from 0: the stations that call the
             station (the kind callsOwnCallsign, CL-097-02) first, a wanted one among them as any
             other, then those of the kind wanted (CL-124-02), then the candidates. The results
             without a rank follow, in one group.
             Within a group the criteria of RankingKeys::order decide, in their order, each only
             where the ones before it are equal; then the order of decoding, the decoded
             message's messageNumber, the lower first. No other key orders a group. The order of
             the criteria counts: where two neighbouring ones both differ, the first decides, and
             every two neighbouring ones can both differ. With an empty order the order of
             decoding alone decides.
             In the group without a rank, a decoded message that names no other station comes
             after every one that names one; among themselves the messageNumber decides, the
             lower first.
             The order of callsigns, which orders no group and decides which pattern CL-124-02
             names: callsigns compared by the ASCII codes of their characters one by one ("/"
             before the digits, the digits before the letters), a callsign that is the beginning
             of a longer one first.
             cq: a CQ before every other decoded message, an RR73 or a 73 that treat73AsCQ lets
             pass among them; equal among the CQs and among the others.
             mostWanted: a station whose DXCCEntity is on the MostWantedList (CL-039-10) before
             one that is not, the lower Most Wanted rank first.
             notWorkedBeforeDXCCEntity, notWorkedBeforeDXCCEntityBand,
             notWorkedBeforeDXCCEntityBandOperatingMode, notWorkedBeforeCallsign,
             notWorkedBeforeCallsignBand, notWorkedBeforeGrid, notWorkedBeforeGridBand,
             notWorkedBeforeCQZone, notWorkedBeforeItuZone, notWorkedBeforeContinent,
             notWorkedBeforePrefix: a station for which not WorkedBefore is true for that
             WorkedBeforeThing (CL-042-01) before one for which WorkedBefore is true, in the scope
             its name ends with, ever without an ending, with the strategy's workedBeforeBasis and
             workedSince.
             snrBucket: an SNR above qsoValueOrder::snrBucketUpperDb, then one from
             snrBucketLowerDb up to it, then one below; equal within a bucket.
             snr: the stronger first.
             distance: the farther first, an unknown distance last. The distance of a station is
             the great circle on a sphere of qsoValueOrder::earthRadiusKm from the centre
             of the shack's grid locator to the centre of the first four characters of the grid
             locator in the message, and without one to the position of the station's DXCCEntity,
             in whole kilometres rounded to the nearest, a half up; it is unknown while the shack
             has no grid locator, and for a station without a grid locator in the message and
             without a DXCCEntity.
             hearsUs: a station in the band picture's heardBy before one that is not; all equal
             while pskSpotsInUse is false.
             A ranked result, while mostWanted is a criterion and its DXCCEntity is on the list,
             has WhyText::mostWantedMark and its Most Wanted rank at the end of its why. */
        require 'CL-042-01' { in :>> ranking = ranking; }
        require 'CL-039-10' { in :>> ranking = ranking; }
        @DiffersFromSource {
            what = "WSJT-X replies to the first decoded station that calls; under every "
                + "operating strategy the station ranks every station that can be called and "
                + "orders them by the strategy's criteria, the order of decoding "
                + "deciding last, the rule of 'CL-097-03'.";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/azdist.f90, the distance in "
                + "whole kilometres rounded to the nearest";
        }
        @DiffersFromSource {
            what = "WSJT-X's azdist measures on the Clarke 1866 ellipsoid (lib/geodist.f90) "
                + "from the centre of the six-character square, padding a four-character grid "
                + "locator with 'mm'; the station measures on a sphere of earthRadiusKm to the "
                + "centre of the four-character square of the message's grid locator, the rule "
                + "of 'CL-097-03'.";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-097-008'>
    'The RankedMessages ordered by the operating strategy\'s criteria'
    {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def FirstCriterion {
            enum mostWanted;
            enum noCriterion {
                doc /* An operator's strategy with an empty order: the order of decoding alone
                       decides, whatever the SNR, the frequency and the callsign. */
            }
            enum defaultOrder {
                doc /* Default's order: a CQ before an RR73 or a 73, then the farther station first,
                       between two at one distance the stronger SNR, then the order of decoding. */
            }
            enum cq {
                doc /* An RR73 to another station, decoded earlier, farther and with the stronger
                       SNR than a CQ: the CQ comes first. */
            }
            enum tieAfterCriteria {
                doc /* Two decoded messages equal in every criterion of the order, the later decoded
                       with the stronger SNR, the lower frequency and the callsign first in the
                       order of callsigns: the earlier decoded comes first. */
            }
            enum snrBucket; enum snr; enum notWorkedBeforeThing;
            enum distance; enum distanceFromDXCCEntity;
            enum distanceUnknown {
                doc /* Its runs: a station whose distance is unknown, and a decoded message that
                       names no other station. */
            }
            enum hearsUs; enum hearsUsNotInUse;
        }
        enum def Groups {
            enum candidatesAlone;
            enum callerBeforeWanted {
                doc /* A station that calls the station, a wanted one and a candidate, by the
                       criterion in the opposite order: they stand in this order. */
            }
            enum twoCallersOneWanted {
                doc /* Two stations that call the station, the second by the criterion a wanted one:
                       the criterion decides, and the wanted one stands second. */
            }
        }
        in criterion : FirstCriterion default FirstCriterion::mostWanted {
            ref :> ranking.settingsPort.operatingStrategies;
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.settingsPort.gridLocator;
            ref :> ranking.bandPicturePort.heardBy; ref :> ranking.bandPicturePort.pskSpotsInUse; }
        in groups : Groups default Groups::candidatesAlone {
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.settingsPort.wantedList; }
        objective { verify 'CL-097-03'; }
    }

    requirement <'CL-042-01'> 'What of a station is not WorkedBefore' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* When ranking evaluates an other station under a selected operating strategy, it
             MUST judge for which WorkedBeforeThing of the station not WorkedBefore is true from
             what the shack log says has been worked and confirmed, and claim not WorkedBefore of
             nothing that it cannot check.
             Whether not WorkedBefore is true for a WorkedBeforeThing of a station, in a
             WorkedBeforeScope, by a WorkedBeforeBasis, is read in the worked set of the
             strategy's workedSince (CL-010-13), by the key of its WorkedBeforeThing: dxcc, cqZone,
             ituZone and continent from the station's DXCCEntity; gridKey the first four
             characters of a grid locator in the message; callsignKey and prefix from the
             station's callsign, each formed as CL-010-13 forms the key of a record.
             The scope ever is every record of the set; thisBand the station's band in any
             OperatingMode; bandOperatingMode that band in the OperatingMode.
             By the basis notWorked not WorkedBefore is true when the Standing of the key in the
             scope is not worked; by notConfirmed when it is not worked or not confirmed.
             Not WorkedBefore is true for no key: for the DXCCEntity keys while the station has no
             DXCCEntity; in thisBand and bandOperatingMode while the station's band is unknown; for
             gridKey when the message has no grid locator, and when the set says that a record with
             the station has no grid locator. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-042-001'> 'Each key WorkedBefore or not, by scope and basis' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def WorkedBeforeThingChecked {
            enum dxccChecked; enum callsignChecked; enum gridChecked; enum prefixChecked;
        }
        enum def MissingFact {
            enum nothingMissing; enum noDXCCEntity; enum noBand; enum noGrid;
            enum gridlessOtherStation;
        }
        in thingChecked : WorkedBeforeThingChecked default WorkedBeforeThingChecked::dxccChecked {
            ref :> ranking.settingsPort.operatingStrategies;
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.workedBeforePort.records; }
        in per : WorkedBeforeScope default WorkedBeforeScope::thisBand {
            ref :> ranking.settingsPort.operatingStrategies; }
        in means : WorkedBeforeBasis default WorkedBeforeBasis::notConfirmed {
            ref :> ranking.settingsPort.operatingStrategies; }
        in missing : MissingFact default MissingFact::nothingMissing {
            ref :> ranking.settingsPort.countryFileInUse; ref :> ranking.band;
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.workedBeforePort.records; }
        objective { verify 'CL-042-01'; }
    }

    requirement <'CL-039-03'> 'A CQ that is not for the station greyed' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* When ranking evaluates a CQ, ranking MUST judge whether its CQ directive leaves the
             station out, under every operating strategy and contest, and then mark it grey
             without a rank.
             The CQ directive of a CQ is what stands between CQ and the other station's callsign:
             "CQ DX K1ABC FN42" has DX. A CQ without one, and a decoded message that is no CQ, are
             for the station.
             A CQ with a CQ directive is for the station in these cases, and leaves it out in
             every other: the directive is DX, and the station's continent and the other station's
             are both known and differ; it is one of the shack's CQ words (settingsPort.cqWords);
             it is one of the CQ words of the rankingKeys ranking evaluates by, of a strategy or a
             contest (CQDirectiveList::included); under a selected contest, it is one of the
             contest's cqWords, whatever the continents are, also unknown ones.
             Under an operating strategy a word of a contest counts as no word; the special
             activity the operator has set adds no CQ word of its own.
             The other station's continent is that of its DXCCEntity; a station without a DXCC
             entity has none. A decoded message of an ignored station is not grey (CL-042-09).
             The station's continent is that of CL-039-33.
             The why of a grey RankedMessage is WhyText::cqPrefix, the CQ directive, notFor and the
             station's continent, with thisStation in place of the continent while it is
             unknown. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-002'> 'Directed CQs and the station\'s continent' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def CQDirectiveCarried {
            enum noDirective; enum dx; enum shackWord; enum rankingKeysWord;
            enum contestWordUnderContest; enum otherWord;
        }
        enum def StationContinent {
            enum continentKnown;
            enum continentUnknown {
                doc /* Its run: cqDirectiveCarried dx, otherStationContinent notDiffering. */
            }
        }
        enum def OtherStationContinent {
            enum differs;
            enum notDiffering { doc /* Its run: cqDirectiveCarried dx. */ }
        }
        in cqDirectiveCarried : CQDirectiveCarried default CQDirectiveCarried::noDirective {
            ref :> ranking.bandPicturePort.decodedMessage; ref :> ranking.settingsPort.cqWords;
            ref :> ranking.settingsPort.operatingStrategies; ref :> ranking.settingsPort.contests;
            ref :> ranking.settingsPort.selectedContest; }
        in stationContinent : StationContinent default StationContinent::continentKnown {
            ref :> ranking.settingsPort.shackContinent; ref :> ranking.settingsPort.callsign; }
        in otherStationContinent : OtherStationContinent default OtherStationContinent::differs {
            ref :> ranking.settingsPort.countryFileInUse; }
        assert constraint noDifferenceFromUnknown {
            stationContinent != StationContinent::continentUnknown
                or otherStationContinent == OtherStationContinent::notDiffering
        }
        objective { verify 'CL-039-03'; }
    }

    requirement <'CL-039-33'> 'The station\'s continent kept' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* While the station is active, ranking MUST keep the station's continent, from the
             shack's setting, else from the shack's callsign, else from the shack's grid locator
             (ownContinent).
             ownContinent is settingsPort.shackContinent when the operator has set one; else the
             continent of the DXCCEntity of the shack's callsign; else that of the DXCCEntity of
             the CountryFile whose position is nearest to the centre of the shack's grid locator;
             else it is unknown.
             It follows every change of the setting, of the shack's callsign and grid locator and
             of the CountryFile; ranking gives it over rankingPort. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-058'> 'The station\'s continent kept and given' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def ContinentSource {
            enum continentSet; enum ofCallsign; enum ofGrid; enum continentUnknown;
        }
        enum def ContinentTrigger {
            enum shackStart; enum settingChangesContinent;
            enum countryFileChangesContinent { doc /* its run: continentSource ofCallsign */ }
            enum changeKeepsContinent;
        }
        in continentSource : ContinentSource default ContinentSource::continentSet {
            ref :> ranking.settingsPort.shackContinent; ref :> ranking.settingsPort.callsign;
            ref :> ranking.settingsPort.gridLocator;
            ref :> ranking.settingsPort.countryFileInUse; }
        in trigger : ContinentTrigger default ContinentTrigger::shackStart {
            ref :> ranking.settingsPort.shackContinent;
            ref :> ranking.settingsPort.countryFileInUse;
            ref :> ranking.settingsPort.callsign; ref :> ranking.settingsPort.gridLocator; }
        objective { verify 'CL-039-33'; }
    }

    requirement <'CL-055-02'> 'What ranking adds to each decoded message' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* While the station is active, ranking MUST give Band Activity, for every decoded
             message, a RankedMessage by itself, two for a DXpedition message (CL-039-02), with
             the station's DXCCEntity, for which WorkedBeforeThing of the station not
             WorkedBefore is true against the shack log by the basis notWorked,
             the WorkedBeforeResult of its callsign and its highlight (CL-055-07), when the band
             picture gives the message and again on the occasions named below (rankedMessage via
             rankingPort), and give Rx Frequency the same RankedMessage (rxFrequencyRankingPort).
             The RankedMessage is given also for a decoded message the band picture gives while
             receive is not ready, which ranking does not keep (CL-039-02).
             The RankedMessage of a decoded message that names no other station (CL-039-02) has
             no dxccEntity, no flags and no callsignStanding, and is not grey; it has its
             gridDistance by the rule below and its highlight by CL-055-07.
             A RankedMessage given by itself carries no rank, no kind and no contest facts. It is
             grey when CL-039-03 leaves its CQ to others, judged as in the evaluation of that
             message alone (CL-042-04) unless it has the grey of another evaluation as said below,
             and then has the why CL-039-03 gives a grey RankedMessage; every other such
             RankedMessage is not grey and has no why. The RankedMessages of a RankedList carry
             these facts as well, with the rank, the kind, grey, the why and the contest facts of
             the evaluation (CL-039-02).
             dxccEntity: the station's DXCCEntity, with its shown name, continent and zones, and
             km, the distance of CL-097-03 to the DXCCEntity's position, also for a message with
             a grid locator; km is absent while the shack has no grid locator.
             gridDistance: for a message with a grid locator, the distance of CL-097-03 to it, and
             the azimuth, the initial bearing of that great circle from the centre of the shack's
             grid locator, clockwise from true north, in whole degrees rounded to the nearest, 0
             to 359; absent for a message without a grid locator and while the shack has none.
             While the setting distanceInMiles is on (settingsPort.displaySettings), km and
             gridDistance carry miles too: the distance in kilometres before it is rounded,
             divided by 1.609344 and rounded to the nearest, as WSJT-X's azdist.
             flags: those of NotWorkedBeforeFlag that apply, from the worked set of every record
             of the shack log (CL-010-13). A flag applies when not WorkedBefore is true for its
             WorkedBeforeThing by the basis notWorked: without the ending Band in the scope ever,
             with it in the scope thisBand. The Band flags are given only while the station's band
             is known, the grid flags only for a message with a grid locator, the DXCCEntity flags
             only for a station with one.
             callsignStanding: the WorkedBeforeResult of the station's callsign for the station's
             band and the OperatingMode, for every decoded message that names an other station,
             whatever its family, while the station's band is known.
             Ranking gives a decoded message's RankedMessage once, when the band picture gives the
             message; and again for every decoded message it keeps, those of the latest
             PeriodDecoded and those given since it (CL-039-02), when a worked set changes
             (CL-010-13), when the station's band changes and when the highlights of the selection
             (CL-039-02) change: by an edit or a Factory reset of them ('CL-216-01'), by another
             operating strategy selected, by a contest selected or ended, or by a
             UseShippedContests while a contest is selected ('CL-005-18'). A change after which
             the selection's highlights are the same is none of them.
             When the evaluation of a PeriodDecoded (CL-039-02), at its coming or at the end of a
             QSO with a station, gives a decoded message another grey than its RankedMessage given
             last by itself, or, both grey, another why, ranking gives that RankedMessage again by
             itself, over both ports, before the RankedList: with the grey of that evaluation, the
             why where it is grey, and its facts and its highlight as they are at that evaluation.
             When the highlights of the selection change and no worked set changes with them,
             ranking gives the RankedList of the latest PeriodDecoded again too, also when the
             station's band changes together with them: to Band Activity alone (rankingPort), not
             to Auto and the manual selector (rankedListPort). In it each RankedMessage has its
             highlight anew, and all else is as in the RankedList last given for that
             PeriodDecoded: the order, the rank, the kind, grey, the why, the facts and the contest
             facts of each RankedMessage, offBand and the tally. The period is not evaluated again
             for it. None is given while there is no PeriodDecoded yet, nor once ranking has
             dropped the messages of that PeriodDecoded (CL-039-02). At a change of a worked set
             and at the end of a QSO with a station the RankedList that CL-039-02 gives to both
             ports is the only one.
             A RankedMessage given again by itself because the highlights changed, and
             no worked set and no band with them, has its highlight anew and is otherwise as
             ranking gave it last: it keeps its facts, and the grey, with the why of a grey one,
             of the latest evaluation of its message, alone or in a RankedList. So another
             operating strategy with other CQ words changes the grey from the next evaluation on
             (CL-039-02). The facts of an older period, and those of a decoded message
             ranking has dropped, stay as they were given. A change of the shack's grid locator, of
             distanceInMiles or of the shack's callsign gives no RankedMessage again: the next
             decoded message uses it. */
        require 'CL-010-13' { in :>> ranking = ranking; }
        require 'CL-042-04' { in :>> ranking = ranking; }
        require 'CL-055-07' { in :>> ranking = ranking; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: LogBook::match with "
                + "highlighting by mode off, the six categories each for the shack log "
                + "and for the band";
        }
        @DiffersFromSource {
            what = "WSJT-X looks a decoded message up when it prints it and colours it at "
                + "once, never again; ranking gives the facts and the highlight, again for the "
                + "messages it keeps after a change ('CL-055-02'), and Band Activity and Rx "
                + "Frequency show them: another station of the shack can log a QSO into the "
                + "one shack log during a period ('CL-010-23').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-055-002'> 'The facts given for each decoded message' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def OtherStationForm {
            enum standardCallsign; enum nonstandardCallsign;
            enum dxpedition {
                doc /* The Fox's hashed callsign filled in. */
            }
            enum filledHash;
            enum noOtherStation {
                doc /* A message whose fields name no callsign, or one without fields: its
                       RankedMessage comes by itself over both ports, without any of the facts;
                       its run: gridInMessage false, dxccEntityKnown false. */
            }
            enum unresolvedHashWithGrid {
                doc /* A CQ with a grid locator from a hashed callsign not filled in: its
                       RankedMessage comes by itself over both ports, with gridDistance and without
                       dxccEntity, flags and callsignStanding; its run: gridInMessage true,
                       dxccEntityKnown false. */
            }
        }
        enum def FactsTrigger {
            enum decodedMessageGiven; enum setsChanged; enum bandChanged;
            enum otherStrategyWithOtherCQWords {
                doc /* Another operating strategy that differs in its highlights and its CQ words
                       selected after a PeriodDecoded, the CQ having a CQ directive that is for the
                       station by the CQ words of the first alone: the RankedMessage is given again
                       with its highlight anew and its facts kept, not grey and without a why, and
                       the RankedList is given again to Band Activity alone, with the highlights
                       anew and the grey, the why and the order as before. */
            }
            enum decodedMessageWhileReceiveNotReady {
                doc /* The band picture gives the decoded message while receive is not ready. */
            }
            enum evaluatedAfterCQWordsChanged {
                doc /* A CQ whose CQ directive is one of the shack's CQ words when it comes, and is
                       taken off them before its PeriodDecoded: the RankedMessage is given again
                       over both ports, grey with its why, before the RankedList, which has the
                       same grey. */
            }
        }
        enum def MessageKept {
            enum ofLatestPeriodDecoded;
            enum givenSince {
                doc /* A decoded message given since the latest PeriodDecoded, which no
                       PeriodDecoded covers yet; its runs: trigger setsChanged, and trigger
                       bandChanged. */
            }
        }
        in otherStationForm : OtherStationForm default OtherStationForm::standardCallsign {
            ref :> ranking.bandPicturePort.decodedMessage; }
        in bandKnown : Boolean default true { ref :> ranking.band; }
        in gridInMessage : Boolean default true { ref :> ranking.bandPicturePort.decodedMessage; }
        in dxccEntityKnown : Boolean default true {
            ref :> ranking.settingsPort.countryFileInUse; }
        in shackGrid : Boolean default true { ref :> ranking.settingsPort.gridLocator; }
        in milesOn : Boolean default false { ref :> ranking.settingsPort.displaySettings; }
        in trigger : FactsTrigger default FactsTrigger::decodedMessageGiven {
            ref :> ranking.workedBeforePort.records; ref :> ranking.settingsPort.countryFileInUse;
            ref :> ranking.band; ref :> ranking.bandPicturePort.receiveReady;
            ref :> ranking.selectedStrategy; ref :> ranking.settingsPort.operatingStrategies;
            ref :> ranking.settingsPort.cqWords; ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.bandPicturePort.periodDecoded;
            ref :> ranking.rankingPort.rankedList; ref :> ranking.rankedListPort.rankedList; }
        in callsignStanding : WorkedBeforeResult default WorkedBeforeResult::notWorked {
            doc /* A worked callsign is worked by one record, on the station's band, with the
                   grid locator of the message: workedThisBandAndOperatingMode in the
                   OperatingMode, workedOtherBandOrOperatingMode in another OperatingMode. */
            ref :> ranking.workedBeforePort.records; }
        in messageKept : MessageKept default MessageKept::ofLatestPeriodDecoded {
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.bandPicturePort.periodDecoded; }
        assert constraint dxpeditionWithoutGrid {
            otherStationForm != OtherStationForm::dxpedition or not gridInMessage
        }
        assert constraint nonstandardWithoutGrid {
            otherStationForm != OtherStationForm::nonstandardCallsign or not gridInMessage
        }
        assert constraint noOtherStationNoFacts {
            otherStationForm != OtherStationForm::noOtherStation
                or (not gridInMessage and not dxccEntityKnown)
        }
        assert constraint noGreyWithoutOtherStation {
            otherStationForm != OtherStationForm::unresolvedHashWithGrid
                or trigger != FactsTrigger::evaluatedAfterCQWordsChanged
        }
        objective { verify 'CL-055-02'; }
    }

    requirement <'CL-055-07'> 'The highlight of a decoded message' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* While the station is active, ranking MUST give each RankedMessage, that of a decoded
             message that names no other station (CL-039-02) among them, as its highlight the
             background of the first entry of the selection's highlights that is on and whose
             HighlightClass applies to the decoded message, and no highlight where there is no
             such entry.
             The selection is that of CL-039-02, and its highlights are those the settings hold
             (settingsPort.contests, settingsPort.operatingStrategies) when ranking gives the
             RankedMessage; when they change, the RankedMessages and the RankedList CL-055-02 names
             are given again with the highlights they then have.
             A decoded message names a callsign only by a field of its fields (PayloadFields). So
             no HighlightClass applies to one of FreeTextFields or TelemetryFields, nor to one
             without fields, also when its text holds the shack's callsign.
             When each HighlightClass applies to every other decoded message:
             toOwnCallsign: the message's first callsign is the shack's; of a DXpedition message,
             for both its RankedMessages, when either of its two callsigns is the shack's;
             namesOwnCallsign: the message names the shack's callsign, and toOwnCallsign does not
             apply;
             each class whose name begins with notWorkedBefore: the message is a CQ, and its
             RankedMessage has the NotWorkedBeforeFlag of that name (CL-055-02);
             cq: the message is a CQ;
             newMultiplier: a contest is the selection, the message is a CQ, and in the evaluation
             of that message alone (CL-042-04), made when ranking gives the RankedMessage, it has a
             ContestRankingResult whose newMultiplier is true (CL-063-04). So it applies neither to
             a CQ without a ContestRankingResult, one grey in that evaluation among them, nor to a
             duplicate QSO, nor under MultiplierRule::noMultiplier.
             The RankedMessage of a message that names no other station has neither a
             NotWorkedBeforeFlag nor a ContestRankingResult, so of these classes only
             toOwnCallsign, namesOwnCallsign and cq can apply to it.
             Several classes can apply to one message, and the order of the entries alone decides.
             A grey RankedMessage has its highlight by the same rule. A RankedMessage outside a
             RankedList has the highlight that follows from its ContestRankingResult and carries no
             contest facts all the same (CL-055-02).
             The highlight changes neither the rank, the kind, grey, the why, the OperatorAlerts nor
             what Auto does. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: models/DecodeHighlightingModel.cpp and "
                + "widgets/displaytext.cpp (resolve_colors, one ordered list whose first entry "
                + "that is on and applies decides; DisplayText::displayDecodedText, MyCall for a "
                + "first word or a '; ' before the shack's callsign)";
        }
        @DiffersFromSource {
            what = "WSJT-X has one list of highlights for the program; here each operating "
                + "strategy and each contest has its own, and the selection's counts "
                + "('CL-055-07').";
        }
        @DiffersFromSource {
            what = "WSJT-X has no highlight for a new Multiplier; a contest has one, for a CQ "
                + "that brings a new Multiplier ('CL-055-07').";
        }
        @DiffersFromSource {
            what = "WSJT-X finds the operator's callsign in the text of every line, a free text "
                + "too (DisplayText::displayDecodedText); here a message names a callsign only by "
                + "a field, so a free text has no highlight ('CL-055-07').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-055-011'> 'The highlight by its list, its selection and its occasion' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def WhatApplies {
            enum newDXCCEntity {
                doc /* A CQ of a DXCCEntity not WorkedBefore, its continent and its zones worked on
                       the band. */
            }
            enum toOwnCallsign;
            enum dxpeditionToOwnCallsign {
                doc /* A DXpedition message with the shack's callsign as its second callsign: both
                       RankedMessages have the highlight of toOwnCallsign. */
            }
            enum toOwnCallsignFromUnresolvedHash {
                doc /* A message to the shack's callsign whose sender is a hashed callsign not
                       filled in: its RankedMessage comes by itself over both ports and in the
                       RankedList, each with the highlight of toOwnCallsign. */
            }
            enum namesOwnCallsign;
            enum newItuZone {
                doc /* A CQ of an ITU zone not WorkedBefore, a class that ships off, with no flag of
                       another class that is on; its run: highlightsList shippedOffSwitchedOn. */
            }
            enum cqWithoutFlag {
                doc /* A CQ with no NotWorkedBeforeFlag. */
            }
            enum newMultiplier {
                doc /* A CQ that brings a new Multiplier; its run: selectionKind
                       contestSelected. */
            }
            enum duplicateQSO {
                doc /* A CQ of a station that is a duplicate QSO: newMultiplier does not apply; its
                       run: selectionKind contestSelected. */
            }
            enum greyCQ {
                doc /* A CQ left to others whose key of the MultiplierRule is not counted: grey,
                       with the highlight of the first class that applies, which is not
                       newMultiplier; its run: selectionKind contestSelected. */
            }
            enum otherMessage {
                doc /* No CQ, and without the shack's callsign: no highlight. */
            }
        }
        enum def HighlightsList {
            enum asShipped;
            enum firstOff {
                doc /* The first class that applies is off: the next one that is on decides. */
            }
            enum laterMovedBefore {
                doc /* A later class that applies stands before the first one. */
            }
            enum otherBackground;
            enum shippedOffSwitchedOn {
                doc /* A class that ships off is on; its run: whatApplies newItuZone. */
            }
            enum everyClassOff {
                doc /* No highlight. */
            }
        }
        enum def SelectionKind {
            enum strategySelected;
            enum contestSelected {
                doc /* The contest's highlights differ from those of the station's strategy, and
                       the contest's count. */
            }
        }
        enum def HighlightOccasion {
            enum messageGiven;
            enum highlightsEdited {
                doc /* The highlights of the selection edited after a PeriodDecoded: each message of
                       it is given again by itself with its highlight anew, those of an older
                       period are not; and the RankedList of that PeriodDecoded is given again to
                       Band Activity alone, each highlight anew and all else as before;
                       its runs: whatApplies newDXCCEntity, and whatApplies
                       toOwnCallsignFromUnresolvedHash. */
            }
            enum otherStrategySelected {
                doc /* Another operating strategy that differs in its highlights alone selected
                       after a PeriodDecoded: as highlightsEdited; its run: whatApplies
                       newDXCCEntity. */
            }
            enum editedBeforePeriodDecoded {
                doc /* The highlights edited after a message while there is no PeriodDecoded yet:
                       the message is given again, and no RankedList. */
            }
            enum otherKeyEdited {
                doc /* A key of the selection other than its highlights edited: nothing is given
                       again. */
            }
        }
        in whatApplies : WhatApplies default WhatApplies::newDXCCEntity {
            ref :> ranking.bandPicturePort.decodedMessage; ref :> ranking.settingsPort.callsign;
            ref :> ranking.workedBeforePort.records; ref :> ranking.settingsPort.contests; }
        in highlightsList : HighlightsList default HighlightsList::asShipped {
            ref :> ranking.settingsPort.operatingStrategies; ref :> ranking.settingsPort.contests; }
        in selectionKind : SelectionKind default SelectionKind::strategySelected {
            ref :> ranking.selectedStrategy; ref :> ranking.settingsPort.selectedContest;
            ref :> ranking.settingsPort.contests; }
        in occasion : HighlightOccasion default HighlightOccasion::messageGiven {
            ref :> ranking.settingsPort.operatingStrategies; ref :> ranking.selectedStrategy;
            ref :> ranking.bandPicturePort.periodDecoded;
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.rankingPort.rankedMessage; ref :> ranking.rankingPort.rankedList;
            ref :> ranking.rankedListPort.rankedList; }
        assert constraint contestFactsOnlyUnderContest {
            (whatApplies != WhatApplies::newMultiplier and whatApplies != WhatApplies::duplicateQSO
                and whatApplies != WhatApplies::greyCQ)
                or selectionKind == SelectionKind::contestSelected }
        objective { verify 'CL-055-07'; }
    }

    requirement <'CL-010-13'> 'What has been worked' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* While the station is active, ranking MUST find, at each evaluation, from the shack
             log's records and the CountryFile as they are then, what has been worked and what is
             confirmed in the window it ranks by (worked set).
             A worked set counts the records of its window (WorkedSince): every record for all;
             for today those whose 'qso_date' is the UTC date of the start of the period
             evaluated; for fromTo those whose 'qso_date' lies from the first to the last date,
             both included.
             A record counts for its keys of WorkedBeforeThing ever; on its band, when it has one;
             and on that band in its ADIF mode ('CL-010-04').
             The keys of a record: callsignKey, its callsign in upper case; gridKey, the first four
             characters of its grid locator in upper case, and none for a record without them;
             dxcc, the name of its callsign's DXCCEntity as the CountryFile writes it
             (DXCCEntity::name), so that an entity of the WAE list counts apart from its DXCC
             entity; continent, cqZone and ituZone, those of that DXCCEntity. A callsign without a
             DXCCEntity counts for none of the four DXCCEntity keys.
             The prefix key is that of the callsign in upper case, with the parts P, M, MM, AM, A,
             E, J, QRP, B and R dropped. One part left: its letters and digits up to its last
             digit, and without a digit its first two characters and 0. A part and a single digit:
             the part's prefix with that digit in the place of its last digit. Otherwise the
             prefix of the shorter of the first two parts, the left one when they are equally
             long.
             For a callsign a worked set also gives its WorkedBeforeResult for a band and an
             OperatingMode, whether a record with it has no grid locator, and the US state of its
             latest record that names one ('state'): by 'qso_date', a confirmed record before one
             that is not, and of the same date and confirmation the later in the shack log; the
             state is read from every record of the shack log, whatever the window.
             A key is confirmed in a scope when a confirmed record (Y or V in one of its three QSL
             fields) counts for it there. WorkedBeforeResult is told by the callsign without
             regard to letter case; a record whose band is unknown is never on this band.
             Ranking reads the records over workedBeforePort, and forms the worked set and the
             contest's count (CL-063-09) from them for the window and the contest of the selection.
             A worked set changes when the records change, by a QSO any station of the shack logs
             or by records taken in from a file ('FR-034'); when the CountryFile changes; when the
             selection brings another window, another contest or another moment of the contest's
             selection; and for today when the UTC date of the period evaluated changes.
             Ranking takes a callsign's DXCCEntity from the CountryFile of the settings
             (settingsPort.countryFileInUse, 'CL-055-03'). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: WorkedBefore and LogBook::match "
                + "with highlighting by mode off, which the scope of a band in any OperatingMode "
                + "follows";
        }
        @FollowsSource {
            reference = "The rules of the CQ WPX contest: the prefix, as the station applies "
                + "them";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-003'> 'What has been worked and confirmed, per window' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def RecordKind {
            enum confirmed; enum unconfirmed; enum withoutBand; enum withoutGrid;
            enum callsignWithoutDXCCEntity; enum waeEntity; enum lowerCaseCallsign;
            enum withUSState;
        }
        enum def ChangeTrigger {
            enum setsKept; enum recordsChanged; enum countryFileChanged; enum dateChanged;
            enum selectionChanged;
        }
        in windowKind : WindowKind default WindowKind::'all' {
            ref :> ranking.settingsPort.operatingStrategies; }
        in recordKind : RecordKind default RecordKind::confirmed {
            ref :> ranking.workedBeforePort.records; }
        in setsChange : ChangeTrigger default ChangeTrigger::setsKept {
            ref :> ranking.workedBeforePort.records; ref :> ranking.settingsPort.countryFileInUse;
            ref :> ranking.bandPicturePort.periodDecoded;
            ref :> ranking.selectedStrategy; ref :> ranking.settingsPort.selectedContest;
            ref :> ranking.settingsPort.contestSelectedAt; }
        objective { verify 'CL-010-13'; }
    }

    requirement <'CL-039-10'> 'The Most Wanted rank of a DXCCEntity' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* When ranking orders stations by the criterion mostWanted, it MUST give each
             station's DXCCEntity its Most Wanted rank from the MostWantedList the settings
             hold (settingsPort.mostWantedListInUse).
             The list is in use from the moment the settings give it. Without one no DXCCEntity
             has a Most Wanted rank.
             The Most Wanted rank of a DXCCEntity is MostWantedRow::mostWantedRank of the row whose
             adifNumber is the entity's DXCCEntity::dxccNumber; a DXCCEntity without a number, or
             with one that no row carries, has none. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-031'> 'The Most Wanted rank of a DXCCEntity by its ADIF number' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def MostWantedDXCCEntity { enum onList; enum notRanked; }
        in listGiven : Boolean default true { ref :> ranking.settingsPort.mostWantedListInUse; }
        in listedEntity : MostWantedDXCCEntity default MostWantedDXCCEntity::onList {
            ref :> ranking.settingsPort.countryFileInUse;
            ref :> ranking.settingsPort.mostWantedListInUse; }
        assert constraint notRankedWithoutList {
            listGiven or listedEntity == MostWantedDXCCEntity::notRanked
        }
        in mostWantedListChanged : Boolean default false {
            ref :> ranking.settingsPort.mostWantedListInUse; }
        objective { verify 'CL-039-10'; }
    }

    requirement <'CL-042-02'> 'The ignore list' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* When the operator or an agent puts an entry on the ignore list, takes one off or
             clears the list (IgnoreCommand, ClearIgnoreList via rankingPort), ranking MUST change
             the list as asked, holding that one list until the shack ends (ignoreList).
             An entry is a callsign or a pattern of the form of WantedEntry::pattern.
             Ranking owns the list: it is not saved, it is empty at the shack's start, and it
             applies on every band; a change of the station's band leaves it as it is.
             An IgnoreCommand with ignore true puts its entry at the end; an entry that is listed
             is taken off first. With ignore false it takes its entry off; one that is not listed
             changes nothing. ClearIgnoreList takes every entry off.
             A request is refused and changes nothing (RankingRefused) by these tests, made in
             this order, the first that applies deciding; the order counts, and each two
             neighbouring tests can both apply. While Auto is on (autoOn) an IgnoreCommand and a
             ClearIgnoreList are refused with autoIsOn ('CL-119-09'). An IgnoreCommand with ignore
             true whose entry has not that form is refused with invalidEntry. With
             rankingLimits::ignoreListMax entries listed, one with ignore true for an entry that
             is not among them is refused with ignoreListFull. Auto itself never writes the
             list.
             Ranking gives the list over rankingPort, in the order in which its entries were put
             on it. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-042-002'> 'Entries put on and taken off' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def IgnoreTrigger {
            enum ignoreOn; enum ignoreAgain; enum ignoreOff; enum ignoreOffUnlisted; enum clearList;
        }
        in trigger : IgnoreTrigger default IgnoreTrigger::ignoreOn {
            ref :> ranking.rankingPort.ignoreCommand; ref :> ranking.rankingPort.clearIgnoreList; }
        in underAuto : Boolean default false { ref :> ranking.autoOn; }
        objective { verify 'CL-042-02'; }
    }

    requirement <'CL-042-09'> 'An ignored station ranked by no operating strategy' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* In each evaluation it makes, ranking MUST give no rank to an other station whose
             callsign an entry of the ignore list (CL-042-02) matches.
             An entry matches a callsign when it matches the whole callsign: "*" stands for any
             run of characters, also for none, wherever and as often as it occurs; "?" for exactly
             one character; every other character for itself.
             A station that an entry matches is ignored whatever operating strategy or contest
             ranking ranks by and whatever its filter and order say: its RankedMessage has no
             rank and is not grey, also when it calls the shack's callsign, and it stands among
             the results without a rank.
             Its why is the callsign and WhyText::ignoredText, and for a pattern the callsign,
             WhyText::ignoredBy, the entry and close. The entry that is the callsign itself is
             named before a pattern, and of several patterns the first in the order of callsigns
             of CL-097-03. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-042-008'> 'The stations an entry matches' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def EntryForm {
            enum exactCallsign; enum starPattern; enum questionPattern; enum exactAndPattern;
            enum twoPatterns;
        }
        enum def IgnoredStation { enum plain; enum callsOwnCallsign; enum greyCQ; }
        in entryForm : EntryForm default EntryForm::exactCallsign {
            ref :> ranking.rankingPort.ignoreCommand; }
        in ignoredStation : IgnoredStation default IgnoredStation::plain {
            ref :> ranking.bandPicturePort.decodedMessage; }
        objective { verify 'CL-042-09'; }
    }

    requirement <'CL-124-02'> 'A wanted station ranked before every other that does not call' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* In each evaluation it makes, ranking MUST give a wanted station on whose decoded
             message it can be called a rank before every station that neither calls the station
             nor is wanted, under every operating strategy and contest, so that Auto calls it
             before them, until a QSO with it is logged.
             The wanted list is the settings' (settingsPort.wantedList) as ranking reads it for
             the evaluation. An entry matches a callsign as an entry of the ignore list matches it
             (CL-042-09). A station is wanted while an entry matches its callsign and the shack
             log's records (CL-010-13) hold no QSO with that callsign whose end ('qso_date_off'
             and 'time_off') lies at or after the entry's addedUTCMs, on any band and in any
             OperatingMode; of a record that lacks a field of its end the start counts
             ('qso_date' and 'time_on').
             A decoded message of a wanted station has this rank when the tests made before the
             wanted line pass it (CL-097-02 under an operating strategy, CL-063-04 under a
             contest), its callsign passes the callsign guard of CL-097-02, and it is a CQ, an
             RR73, an RRR or a 73 to another callsign than the shack's, under an operating
             strategy with an SNR not below its minimumSnrDb, or a message to the shack's
             callsign. So a wanted station that calls the station is ranked as one that calls,
             with that kind and why, and one in its retry pause has no rank. No test after the
             wanted line and no treat73AsCQ takes this rank. Its RankedMessage is of the kind
             wanted (RankingResultKind::wanted), and its why is WhyText::wantedText, the entry and
             close; of several entries that match, the callsign itself is named before a pattern,
             and of several patterns the first in the order of callsigns of CL-097-03.
             Every other decoded message of a wanted station is ranked as that of any other
             station. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-124-001'> 'A wanted station ranked after the callers and before the rest' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def WantedEntryForm { enum exactCallsign; enum pattern; enum exactAndPattern; }
        enum def WantedMessage {
            enum aCQ; enum signoffToOther;
            enum callsOwnCallsign {
                doc /* He is ranked as a station that calls the station, with its kind and why. */
            }
            enum callerBeside {
                doc /* A station that calls the station and is not wanted has a message in the same
                       period: it stands before the wanted one, and he before the candidates; its
                       runs: the base run, and wantedUnderContest true. */
            }
            enum greyCQ; enum ignored;
            enum offBand {
                doc /* The station's band is none of the operating strategy's rankingKeys'
                       bands. */
            }
            enum offRankingKeysBandsUnderContest {
                doc /* On one of the contest's bands and on none of the contest's rankingKeys'
                       bands, a duplicate QSO by the count: no rank, why bandNotInOperatingStrategy;
                       its run: wantedUnderContest true. */
            }
            enum cqBelowMinimum {
                doc /* A CQ with an SNR below the strategy's minimumSnrDb: not of the kind wanted;
                       it is ranked as any other station's and has no rank, why belowMinSnr. */
            }
            enum rr73BelowMinimum {
                doc /* His RR73 to the shack's callsign, he not in keptCallsigns, with an SNR below
                       minimumSnrDb: no call, and of the kind wanted. */
            }
        }
        enum def WantedLog {
            enum notLogged; enum loggedBeforeAdded; enum loggedAfterAdded;
            enum startedBeforeEndedAfter {
                doc /* The QSO starts before the entry was added and ends at that very second: not
                       wanted. */
            }
            enum withoutEndStartedAfter {
                doc /* A record without 'time_off' that starts after the entry was added: not
                       wanted. */
            }
            enum withoutEndStartedBefore {
                doc /* A record without 'time_off' that starts before the entry was added:
                       wanted. */
            }
        }
        in wantedEntryForm : WantedEntryForm default WantedEntryForm::exactCallsign {
            ref :> ranking.settingsPort.wantedList; }
        in wantedMessage : WantedMessage default WantedMessage::aCQ {
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.settingsPort.operatingStrategies; ref :> ranking.ignoreList;
            ref :> ranking.band; ref :> ranking.settingsPort.contests;
            ref :> ranking.workedBeforePort.records; }
        in wantedLog : WantedLog default WantedLog::notLogged {
            ref :> ranking.workedBeforePort.records; }
        in wantedUnderContest : Boolean default false {
            ref :> ranking.settingsPort.selectedContest; }
        objective { verify 'CL-124-02'; }
    }

    requirement <'CL-124-03'> 'A worked exact callsign taken off the wanted list' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* While the station is active, ranking MUST report each exact entry of the wanted list
             with whose callsign a QSO that ends at or after the entry's addedUTCMs is logged,
             on any band and in any OperatingMode, so that the settings take the entry off the
             list (WantedWorked via settingsPort); a pattern stays until the operator takes it
             off.
             The end is judged as CL-124-02 says, so that a QSO that goes on from before the entry
             was added ('CL-010-34') takes the entry off all the same.
             An entry is exact when it contains neither "*" nor "?"; it matches that callsign
             only (CL-124-02), so that a QSO with K1ABC/P leaves the entry K1ABC on the list.
             Ranking gives WantedWorked, naming the entry, for each exact entry of the wanted list
             for which the shack log's records (CL-010-13) hold such a QSO, for as long as the
             entry is on the list, on two occasions only: a change of the records and a change of
             the wanted list; not at the shack's start, where the records read are no change.
             A QSO counts whichever station of the shack logged it, also one taken in from another
             log program's ADIF file ('FR-034'). A pattern is never named: a station it matches
             halts being wanted by CL-124-02. */
        @CoderChoice { what = "the occasions on which ranking gives WantedWorked"; }
        require 'CL-010-13' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-124-002'> 'A worked exact entry reported, a pattern kept' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def WorkedEntry {
            enum exactWorked; enum exactWorkedBeforeAdded; enum exactWorkedWithSuffix;
            enum patternWorked;
            enum exactStartedBeforeEndedAfter {
                doc /* The QSO starts before the entry was added and ends after it: WantedWorked. */
            }
            enum exactWithoutEndStartedAfter {
                doc /* A record without 'time_off' that starts after the entry was added:
                       WantedWorked. */
            }
        }
        enum def WorkedTrigger {
            enum recordsChanged; enum wantedListChanged;
            enum shackStart {
                doc /* At the shack's start the records already hold the QSO and the wanted list
                       already holds the entry. */
            }
        }
        in listEntry : WorkedEntry default WorkedEntry::exactWorked {
            ref :> ranking.settingsPort.wantedList; ref :> ranking.workedBeforePort.records; }
        in trigger : WorkedTrigger default WorkedTrigger::recordsChanged {
            ref :> ranking.workedBeforePort.records; ref :> ranking.settingsPort.wantedList; }
        objective { verify 'CL-124-03'; }
    }

    requirement <'CL-042-04'>
    'An OperatorAlert for each newly ranked station, a ring for each call'
    {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* While the station is active, ranking MUST record one OperatorAlert for each other
             station of a newly decoded message that the selection ranks as wanted, and for each
             ranked candidate the selection asks for, once for a callsign and band within the
             dedupe time, ring for each station that calls the station, is not ignored and is not
             the other station of the station's QSO, and keep the latest OperatorAlerts as a
             history (operatorAlertHistory).
             Each decoded message is judged once, when the band picture gives it ('CL-007-01'),
             also while receive is not ready, as an evaluation of that message alone by CL-097-02
             or CL-063-04, with what ranking reads then, a DXpedition message by the first of its
             two RankedMessages (CL-039-02); a later change of the selection causes no
             OperatorAlert for it any more.
             A decoded message of a station that calls the station is one of CL-097-02. It rings,
             and causes no other OperatorAlert, whatever is selected and whatever its
             RankedMessage: a ring is one OperatorAlert with callsOwnStation and the sound
             OperatorAlertSound::oldPhone. It
             does not ring while its callsign is the other station of the station's QSO
             (otherCallsign, as ranking reads it when the message comes), nor while an entry of
             the ignore list matches its callsign (CL-042-09); each other decoded message that
             calls the station rings, whatever rang before it.
             Every other decoded message causes an OperatorAlert only with a rank. Under an
             operating strategy it causes one when its RankedMessage has a rank and is a candidate
             or of the kind wanted (CL-124-02); under a selected contest when it has a rank and is
             of the kind wanted, or is a candidate with a rank and
             ContestRankingResult::newMultiplier. An ignored station, a grey CQ and a decoded
             message without a rank cause none.
             While the selection has no operatorAlertSound (Off) the OperatorAlerts of these other
             decoded messages are recorded all the same, without a sound, and are not heard; a
             ring keeps its sound.
             A candidate causes no OperatorAlert when one was recorded for the same callsign on
             the same station band, an unknown band counting as a band of its own, when the start
             of this decoded message's period minus the start of the period of that OperatorAlert's
             decoded message is less than rankingLimits::operatorAlertDedupeMinutes, also when it
             is negative. Every recorded OperatorAlert counts, a ring and one of the kind wanted
             among them. A decoded message of the kind wanted
             causes one whenever it is ranked, whatever was recorded before it.
             An OperatorAlert is one OperatorAlertEntry at the end of operatorAlertHistory, a ring
             with its own sound and every other with the sound of the selection; with
             rankingLimits::operatorAlertHistoryMax kept, one more drops the oldest. An
             entry carries its id (1 for the first since the shack's start, one higher for
             each), the start of the message's period, the callsign, the message's text, the name
             of the selection, the station's band (absent while unknown), the
             OperatingMode, callsOwnStation, the SNR, the name of the DXCCEntity (absent without
             one) and the sound (absent while Off).
             ClearOperatorAlerts (via rankingPort) empties the history; it does not change which
             callsign caused an OperatorAlert when on which band, and the ids go on. While Auto is
             on (autoOn) it is refused with autoIsOn ('CL-119-09').
             The history and the OperatorAlerts that the dedupe time counts are ranking's until
             the shack ends and are empty at the shack's start. Ranking gives the history over
             rankingPort. */
        @CoderChoice { what = "which recorded OperatorAlerts the dedupe time counts, and how"; }
        require 'CL-097-02' { in :>> ranking = ranking; }
        require 'CL-063-04' { in :>> ranking = ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-042-006'> 'OperatorAlerts recorded, kept and cleared' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def AlertSelection {
            enum strategyWithSound; enum soundOff; enum contestNewMultiplier;
            enum contestNoNewMultiplier;
        }
        enum def AlertCase {
            enum candidate; enum notCandidate; enum wanted; enum callsOwnStation;
            enum callsFromQSOOtherStation; enum ignoredCallsOwnStation;
            enum rr73OfKept {
                doc /* An RR73 to the shack's callsign of a station in keptCallsigns rings. */
            }
            enum rr73OfNotKept {
                doc /* An RR73 to the shack's callsign of a station not in keptCallsigns: no
                       OperatorAlert. */
            }
            enum dxpeditionRR73ToShack {
                doc /* The shack's callsign as the first callsign; the Fox's hashed callsign
                       filled in. */
            }
            enum dxpeditionReportToShack {
                doc /* The shack's callsign as the second callsign; the Fox's hashed callsign
                       filled in. */
            }
            enum dxpeditionToOthersAsCQ {
                doc /* Neither callsign the shack's, under an operating strategy with treat73AsCQ
                       on; the Fox's hashed callsign filled in: its station cannot be called, and
                       there is no OperatorAlert. */
            }
        }
        enum def RepeatMoment {
            enum firstAlert; enum sameCallsignBandWithin; enum wantedWithin; enum ringAgain;
            enum candidateAfterRing {
                doc /* The candidate's callsign rang on the same band within the dedupe time. */
            }
            enum candidateAfterWanted {
                doc /* The station's entry is taken off the wanted list after its OperatorAlert
                       of the kind wanted, on the same band within the dedupe time. */
            }
        }
        in alertSelection : AlertSelection default AlertSelection::strategyWithSound {
            ref :> ranking.selectedStrategy; ref :> ranking.settingsPort.selectedContest;
            ref :> ranking.settingsPort.operatingStrategies; ref :> ranking.settingsPort.contests; }
        in alertResult : AlertCase default AlertCase::candidate {
            ref :> ranking.bandPicturePort.decodedMessage; ref :> ranking.otherCallsign;
            ref :> ranking.keptCallsigns; ref :> ranking.ignoreList; }
        in alertRepeat : RepeatMoment default RepeatMoment::firstAlert {
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.settingsPort.wantedList; }
        assert constraint wantedWithinOnlyForWanted {
            alertRepeat != RepeatMoment::wantedWithin or alertResult == AlertCase::wanted }
        assert constraint ringAgainOnlyForRing {
            alertRepeat != RepeatMoment::ringAgain or alertResult == AlertCase::callsOwnStation }
        assert constraint afterRingOnlyForCandidate {
            alertRepeat != RepeatMoment::candidateAfterRing
                or alertResult == AlertCase::candidate }
        assert constraint afterWantedOnlyForCandidate {
            alertRepeat != RepeatMoment::candidateAfterWanted
                or alertResult == AlertCase::candidate }
        in receiveReadyAtMessage : Boolean default true {
            doc /* Its run false: the decoded message is given while receive is not ready. */
            ref :> ranking.bandPicturePort.receiveReady; }
        in historyCleared : Boolean default false {
            ref :> ranking.rankingPort.clearOperatorAlerts; }
        in historyFull : Boolean default false { ref :> ranking.bandPicturePort.decodedMessage; }
        in selectedAfter : Boolean default false { ref :> ranking.selectedStrategy; }
        objective { verify 'CL-042-04'; }
    }

    requirement <'CL-063-09'> 'The QSOs of the selected contest counted by its rules' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* While the station is active under a selected contest, ranking MUST keep the QSOs
             logged under the contest since its selection counted by the rules of the contest,
             each station once as its DuplicateQSORule says, and tell the QSOs, the Multipliers,
             the points and the score (ContestTally).
             The contest is the one selected for the shack (settingsPort.selectedContest), since
             the one moment of its selection (settingsPort.contestSelectedAt), so that the tally is
             the same at every station.
             A record of the shack log (CL-010-13) is counted when its 'contest_id' is the one
             the contest's QSOs are logged with ('CL-085-02'), its start ('qso_date' and
             'time_on') lies at or after that moment, whichever station logged
             it, its ADIF mode is one of the contest's CountedModes, its band is one of the
             contest's bands, and it is no duplicate QSO of a record counted before it by the
             contest's DuplicateQSORule; the records are taken in the order of their start, and
             records of the same start in the order of the shack log. A record whose band is
             unknown is not counted. Under perBandGrid the grid locator is its first four
             characters; a record without a grid locator is a duplicate QSO when the callsign is
             counted on the band at all, and every grid locator is a duplicate QSO of a counted
             record of the callsign on the band that has none.
             The ContestTally: qsos the number of counted records; multipliers the number of
             different keys of the contest's MultiplierRule among them, a record without a grid
             locator giving none; points the sum of their points by the contest's PointsRule, with
             the shack's grid locator as the station's and 0 for a record whose points need a grid
             locator that is not known; score points times multipliers, and the points alone under
             MultiplierRule::noMultiplier. PointsRule: onePlusPer3000Km, 1 and 1 more for each full
             3000 km, and onePlusPer500KmUp, 1 and 1 more for each 500 km begun, one at least, the
             distance being that between the centres of the two four-character squares on a
             sphere of qsoValueOrder::earthRadiusKm, not rounded before the points are counted;
             fieldDayPoints, 1 in phone, 2 in CW and in digital; vhfJanuary, 1 on 6m, 5m, 4m and
             2m, 2 on 1.25m and 70cm, 4 on 33cm and 23cm, 8 above; vhfJuneSeptember, 1, 2, 3 and 4
             on the same bands; under vhfJanuary and vhfJuneSeptember a band of a lower frequency
             than 6m (a longer wavelength) gives 1; kilometres, 50 within one
             four-character square, otherwise 1 and the great-circle angle between the centres of
             the two four-character squares, in degrees, times 111.2 km, rounded down to whole
             kilometres; onePerCallsign, 1.
             RankedList::tally is the count's tally under a contest, and absent without one. */
        @FollowsSource {
            reference = "The official rules of each contest of the contest file in use, in the "
                + "version that the file names for it ('CL-098-02')";
        }
        @CoderChoice {
            what = "the points of a band of a lower frequency than 6m under vhfJanuary and "
                + "vhfJuneSeptember";
        }
        @DiffersFromSource {
            what = "WSJT-X keeps the QSOs of a contest in a log of their own, which holds what "
                + "was logged under a special activity until the operator resets it, with the "
                + "duplicate QSOs by callsign and band, and tells no score; ranking counts the "
                + "records of the shack log logged under the contest's Contest ID since its "
                + "selection: every station of the shack logs to that one shack log "
                + "('CL-010-23'), and each contest counts its duplicate QSOs by its own "
                + "DuplicateQSORule, the rule of 'CL-063-09'.";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-063-005'> 'The tally of the selected contest' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def ContestRecord {
            enum sinceSelection; enum beforeSelection; enum otherContest; enum otherStation;
            enum withoutBand; enum adifModeNotCounted;
            enum bandNotInContest; enum withoutGrid; enum sameStartAsCounted;
        }
        in contestDuplicateRule : DuplicateQSORule default DuplicateQSORule::perBand {
            ref :> ranking.settingsPort.contests; }
        in contestPointsRule : PointsRule default PointsRule::onePlusPer3000Km {
            ref :> ranking.settingsPort.contests; }
        in contestMultiplierRule : MultiplierRule default MultiplierRule::fieldPerBand {
            ref :> ranking.settingsPort.contests; }
        in contestCountedModes : CountedModes default CountedModes::ft8FT4 {
            ref :> ranking.settingsPort.contests; }
        in contestRecord : ContestRecord default ContestRecord::sinceSelection {
            ref :> ranking.workedBeforePort.records;
            ref :> ranking.settingsPort.contestSelectedAt; }
        objective { verify 'CL-063-09'; }
    }

    requirement <'CL-063-04'> 'A contest\'s stations ranked by what they are worth' {
        subject ranking : WsjtRustRanking::Ranking;
        doc /* When ranking evaluates decoded messages under a selected contest, it MUST give a
             rank only on the bands of the contest and only while its station can be called, there
             whenever that station calls the station, and else only to a wanted one or one that is
             no duplicate QSO and passes every line asked of it, and order those stations by
             whether a QSO with each brings a new Multiplier, and then by its points.
             These tests are made in this order, the first that applies deciding, each but the
             call and the wanted line without a rank: the other station is ignored (CL-042-09);
             the decoded message is a CQ that CL-039-03 leaves to others: grey, with its why; the
             other station's callsign is the shack's callsign: WhyText::ownMessage; the station's
             band is unknown: unknownBand; the band is none of the contest's: bandNotInContest;
             the contest's rankingKeys have bands and the band is none of them:
             bandNotInOperatingStrategy; the other station cannot be called, as CL-097-02 judges
             it: cannotBeCalled; the other station calls the station, as CL-097-02 judges it: a
             rank of the kind callsOwnCallsign; the other station is in its retry pause
             (CL-097-15): retryPauseText; the decoded message is of a wanted station, by the
             wanted list of the settings at this evaluation (CL-124-02): a rank of the kind
             wanted, with the why that requirement gives it; a QSO with the station is a duplicate
             QSO by the count (CL-063-09), on the station's band, in the class of modes digital
             and from the first four characters of the grid locator in its message:
             duplicateQSOText; the callsign fails the callsign guard of CL-097-02, under
             DuplicateQSORule::perBandGrid the callsign without an ending /R: callsignGuard; the
             decoded message is neither a CQ nor an RR73 or 73 to another callsign: notCQ; the
             DXCCEntity, the US-state or the CQ directive list of the contest's rankingKeys, in
             this order, fails as CL-097-02 says: that line's why. unknownBand and
             bandNotInContest cannot both apply, since an unknown band is compared with no band;
             every other two neighbouring tests can, and the first decides. A QSO exchange is no
             CQ, and one of Field Day or of the RTTY Roundup has no grid locator.
             A decoded message halted by a test up to bandNotInContest, by cannotBeCalled, by the
             callsign guard or by the CQ line has no ContestRankingResult; every other has one:
             newMultiplier when its key of the MultiplierRule is not among the counted ones;
             newMultiplier is false for a decoded message whose key cannot be known (a message
             without a grid locator under a grid or field Multiplier), and under
             MultiplierRule::noMultiplier, which has no key; points by the PointsRule, absent when
             they need a grid locator that is not known. That of a duplicate QSO has duplicateQSO
             true, newMultiplier false and no points.
             The why of a station that calls the station and of a candidate is these parts in this
             order, joined by joiner: callsOwnCallsignText for a station that calls the station;
             newMultiplierText when newMultiplier is true; the points as a whole number followed
             by pointsText when they are known; duplicateQSOText for a duplicate QSO. A candidate
             with no new Multiplier and unknown points has the empty why "".
             The ranked decoded messages: the stations that call the station first, a wanted one
             among them as any other, then those of the kind wanted, then the others; within
             each group, each only where the keys before it are equal, a new Multiplier before
             none, whatever the points; the more points; the stronger SNR; the order of decoding,
             the decoded message's messageNumber, the lower first. The order of the keys counts:
             where two neighbouring keys both differ, the first decides, and every two neighbouring
             keys can both differ. The results without a rank follow by the same keys, without the
             groups; a decoded message among them that names no other station stands where CL-097-03
             puts it. Unknown points count as 0, and a decoded message without a
             ContestRankingResult as no new Multiplier and 0 points. */
        require 'CL-042-09' { in :>> ranking = ranking; }
        require 'CL-039-03' { in :>> ranking = ranking; }
        require 'CL-124-02' { in :>> ranking = ranking; }
        require 'CL-063-09' { in :>> ranking = ranking; }
        require 'CL-097-15' { in :>> ranking = ranking; }
        @DiffersFromSource {
            what = "WSJT-X replies to the first decoded station that calls; under a contest "
                + "the station ranks every station that can be called, a new Multiplier before "
                + "none and then by the points, the rule of 'CL-063-04'.";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-063-006'> 'The RankedMessages and their order under a contest' {
        subject ranking : WsjtRustRanking::Ranking;
        @CaseLevel { level = 1; }
        enum def ContestMessage {
            enum aCQ; enum callsOwnCallsign;
            enum signoffToOther { doc /* Its run: qsoValue keyUnknown. */ }
            enum fieldDayQSOExchangeToMe { doc /* Its run: qsoValue keyUnknown. */ }
            enum rr73OfKept {
                doc /* An RR73 to the shack's callsign of a station in keptCallsigns: ranked as a
                       station that calls the station; its run: qsoValue keyUnknown. */
            }
            enum roverUnderBandGrid;
        }
        enum def LineUnderContest {
            enum noLine;
            enum callerDuplicateQSO {
                doc /* A station that calls the station is a duplicate QSO by the count: a rank, why
                       callsOwnCallsignText, joiner and duplicateQSOText, without points and a new
                       Multiplier; its run: contestMessage callsOwnCallsign, qsoValue
                       noNewMultiplier. */
            }
            enum callerExcludedDXCCEntity {
                doc /* The DXCCEntity of a station that calls the station is excluded by the
                       rankingKeys: a rank; its run: contestMessage callsOwnCallsign. */
            }
            enum callerExcludedUSState {
                doc /* As callerExcludedDXCCEntity, his US state; its run: contestMessage
                       callsOwnCallsign. */
            }
            enum callerByCallsignGuard {
                doc /* A station that calls the station with a callsign that ends in /R, under
                       another DuplicateQSORule than perBandGrid: a rank; its run: contestMessage
                       callsOwnCallsign. */
            }
            enum cannotBeCalled {
                doc /* The callsign of a CQ and the shack's are both nonstandard: no rank, why
                       cannotBeCalled, and no ContestRankingResult. */
            }
            enum inRetryPause {
                doc /* A CQ of a station in its retry pause: no rank, why retryPauseText, with a
                       ContestRankingResult. */
            }
            enum callerInRetryPause {
                doc /* He calls the station in a later period during his pause: a rank; its run:
                       contestMessage callsOwnCallsign. */
            }
        }
        enum def ContestGroups {
            enum candidatesAlone;
            enum callerWantedCandidate {
                doc /* A candidate with a new Multiplier, a wanted station with fewer points and a
                       duplicate QSO that calls the station: they stand in the opposite order. */
            }
            enum twoCallersOneWanted {
                doc /* Two stations that call the station, the one with fewer points a wanted one:
                       he stands second. */
            }
        }
        enum def ContestQSOValue {
            enum newMultiplier; enum noNewMultiplier; enum pointsUnknown; enum keyUnknown;
            enum newMultiplierFewerPoints; enum noMultiplierRule;
            enum equalUpToSnr {
                doc /* Two candidates with the same new Multiplier, points and SNR, the later
                       decoded on the lower frequency and with the callsign first in the order
                       of callsigns: the earlier decoded comes first. */
            }
        }
        in contestMessage : ContestMessage default ContestMessage::aCQ {
            ref :> ranking.bandPicturePort.decodedMessage; ref :> ranking.settingsPort.contests;
            ref :> ranking.keptCallsigns; }
        in lineUnderContest : LineUnderContest default LineUnderContest::noLine {
            ref :> ranking.workedBeforePort.records; ref :> ranking.settingsPort.contests;
            ref :> ranking.settingsPort.callsign; ref :> ranking.otherCallsign;
            ref :> ranking.retryPauses; }
        in contestGroups : ContestGroups default ContestGroups::candidatesAlone {
            ref :> ranking.bandPicturePort.decodedMessage;
            ref :> ranking.settingsPort.wantedList; }
        in qsoValue : ContestQSOValue default ContestQSOValue::newMultiplier {
            ref :> ranking.workedBeforePort.records;
            ref :> ranking.bandPicturePort.decodedMessage; ref :> ranking.settingsPort.contests; }
        assert constraint noKeyWithoutGrid {
            (contestMessage != ContestMessage::fieldDayQSOExchangeToMe
                and contestMessage != ContestMessage::rr73OfKept
                and contestMessage != ContestMessage::signoffToOther)
                or (qsoValue != ContestQSOValue::newMultiplier
                    and qsoValue != ContestQSOValue::noNewMultiplier
                    and qsoValue != ContestQSOValue::newMultiplierFewerPoints)
        }
        objective { verify 'CL-063-04'; }
    }
}
