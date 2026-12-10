package WstxValueOrder {
    private import ScalarValues::*;
    private import WstxRankingPart::RankingService;
    private import WstxRankingControl::WorkedBeforeScope;
    private import WstxRankingControl::WorkedBeforeBasis;
    private import WstxWorkedSet::WorkedBeforeResult;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementedIn;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-039-02'> 'The DecodedMessages of a period ranked' {
        subject ranking : RankingService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, ranking MUST keep the DecodedMessages of each period ranked
             under the active OperatingStrategy, one RankingResult for each DecodedMessage with an
             OtherStation's callsign, given unasked as one RankedList for the period.
             A DecodedMessage has a RankingResult when it names an OtherStation, whatever its
             message type. The OtherStation of a DecodedMessage is the station that transmits
             it, named by its callsign: of a standard message, a contest's QSOExchange and a
             message with a nonstandard or compound callsign the callsign that transmits it; of
             a DXpedition message the callsign of the DXpedition; a hashed callsign counts once
             the decoder has filled it in. A DecodedMessage whose transmitting callsign is a
             hashed callsign not filled in ('<...>'), a free text and telemetry name no
             OtherStation and have no RankingResult. A DXpedition message goes to each of the
             two callsigns it names: as an RR73 to the first, with a SignalReport to the
             second.
             For each PeriodSpan of the current source that Rx control gives when the decoding of a
             period is done (WstxLiveReceive::'CL-007-01'), while an OperatingStrategy is active
             (RankingRules::active), ranking evaluates under it the DecodedMessages of the view's
             span that it keeps when the view comes, and gives one RankedList that names the view,
             via ranked and via control; a DecodedMessage of the span that it does not keep then has
             no RankingResult in the list. Until the first RankingRules no OperatingStrategy is
             active, and ranking gives no RankedList. When ranking has made its sets anew
             (WstxWorkedSet::'CL-010-13') it evaluates the current PeriodSpan again, with the
             DecodedMessages of its span that it keeps then, the context, the rules, the sets and
             the count it holds then and the HeardByAnswer and the StationTime it reads again, and
             gives its RankedList again.
             Under an OperatingStrategy of class operatingStrategy the RankingResults are found
             by CL-097-02 and ordered by CL-097-03; under one of class contest both by
             WstxContestRanking::'CL-063-04'.
             RankedList::offBand is true while the active OperatingStrategy has bands and the
             station's band is unknown or none of them, and under a contest also while the
             band is unknown or none of the contest's bands; then no RankingResult of the list
             has a rank. An OperatingStrategy without bands outside a contest is never off band,
             also while the band is unknown.
             The current source is that of the latest DecodedMessage or PeriodSpan; after
             Rx control reports that it is not ready (ReceiveReadiness) none is current.
             Ranking keeps the latest RankingLimits::evaluateMax DecodedMessages of the current
             source, each DecodedMessage as Rx control gives it (WstxLiveReceive::'CL-007-01'); a
             DecodedMessage of another source drops them, and so does Rx control's report that it is
             not ready (the ReceiveReadiness of WstxLiveReceive::'CL-006-02').
             Ranking evaluates a PeriodSpan once the check of the logbook that
             WstxWorkedSet::'CL-010-13' makes for that view is answered, with the sets and the
             count made current by it, and with the RankingContext and the RankingRules it
             holds then, the HeardByAnswer and the
             StationTime it reads for it (ReadHeardBy on hearing, ReadTime on time), and the
             OtherStations' DXCCEntities as WstxWorkedSet::'CL-010-13' says. A RankedList whose
             source is not the current one when it is given is given all the same; its view names
             its source. */
        require 'CL-097-02' { in :>> ranking = ranking; }
        require 'CL-097-03' { in :>> ranking = ranking; }
        require WstxContestRanking::'CL-063-04' { in :>> ranking = ranking; }
        require WstxWorkedSet::'CL-010-13' { in :>> ranking = ranking; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-006-02' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-040'> 'Each period\'s DecodedMessages ranked' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def EvaluationTrigger { enum periodSpan; enum setsRemade; }
        enum def ActiveOperatingStrategy {
            enum operatingStrategyClass; enum contestClass;
            enum noRulesYet { doc /* Needs a PeriodSpan before the first RankingRules. */ }
        }
        enum def SpanKept {
            enum allKept;
            enum notKept {
                doc /* Needs DecodedMessages of the view's span that ranking does not keep when
                     the view comes: dropped at Rx control's report that it is not ready, or older
                     than the latest RankingLimits::evaluateMax DecodedMessages. */ }
        }
        enum def StationBand {
            enum onBands;
            enum offOperatingStrategyBands { doc /* Needs an OperatingStrategy with bands. */ }
            enum offContestBands { doc /* Needs an OperatingStrategy of class contest. */ }
        }
        enum def DecodedMessageForm {
            enum standardMessage; enum nonstandardCallsign; enum dxpedition; enum filledHash;
            enum unresolvedHash; enum freeText;
        }
        enum def Meanwhile {
            enum none; enum rulesChanged;
            enum sourceChanged {
                doc /* A DecodedMessage of another source comes before the view's list is
                     given. */ }
        }
        in trigger : EvaluationTrigger default EvaluationTrigger::periodSpan {
            ref views :> ranking.decodedMessages.periodSpan; ref logged :> ranking.logged.logged; }
        in active : ActiveOperatingStrategy
            default ActiveOperatingStrategy::operatingStrategyClass {
            ref varies :> ranking.rules.rules; }
        in band : StationBand default StationBand::onBands {
            ref context :> ranking.control.context; ref rules :> ranking.rules.rules; }
        in decodedMessage : DecodedMessageForm default DecodedMessageForm::standardMessage {
            ref varies :> ranking.decodedMessages.decodedMessage; }
        in kept : SpanKept default SpanKept::allKept {
            ref decodedMessage :> ranking.decodedMessages.decodedMessage;
            ref receiveReadiness :> ranking.decodedMessages.readiness; }
        in meanwhile : Meanwhile default Meanwhile::none {
            ref rules :> ranking.rules.rules;
            ref decodedMessage :> ranking.decodedMessages.decodedMessage; }
        objective { verify 'CL-039-02'; }
    }

    requirement <'CL-097-14'> 'DecodedMessages evaluated on request' {
        subject ranking : RankingService;
        in ref backend : WstxShack::Backend;
        doc /* When the operator or an agent asks ranking to evaluate a span of DecodedMessages
             (EvaluateRequest), ranking MUST answer with the RankingResult of each DecodedMessage it
             names, under the request's draft or else the active OperatingStrategy, in the order of
             the RankedList, as one EvaluateAnswer, or refuse the request.
             The EvaluateAnswer names the request and carries the RankingResult of every
             DecodedMessage of its source from firstSequence up to, not including, nextSequence that
             ranking keeps and that has a RankingResult by CL-039-02, in the order of RankedList;
             under the draft (the OperatingStrategyRules of WstxStrategies::OperatingStrategy, with
             the contest of WstxContestRanking::'CL-063-09'), and without one under the active
             OperatingStrategy; the why of each only when the request asks for it (explain).
             Under an OperatingStrategy of class operatingStrategy the RankingResults are found
             by CL-097-02 and ordered by CL-097-03; under one of class contest both by
             WstxContestRanking::'CL-063-04'. EvaluateAnswer::operatingStrategy is the name of
             the OperatingStrategy evaluated, under a contest the name of its contest;
             ownContinent is the station's continent of CL-039-33.
             Refused with RankingRefused that names the request, in this order, the first
             that applies deciding: a request without a draft while no OperatingStrategy is active
             (before the first RankingRules, CL-039-02), notConfigured; a request for another
             source than the current one (CL-039-02), or while none is current,
             staleRequest. The order counts: the two can both apply. A refused request
             changes nothing.
             The DecodedMessages it evaluates are those CL-039-02 keeps when the request comes.
             A request is evaluated once the check of the logbook that
             WstxWorkedSet::'CL-010-13' makes for that request is answered, with the sets and
             the count made current by it for the window and the contest of its draft. It uses
             the RankingContext and the RankingRules ranking holds when it takes the request,
             the HeardByAnswer and the StationTime it reads for it (ReadHeardBy on hearing,
             ReadTime on time), and the OtherStations' DXCCEntities as
             WstxWorkedSet::'CL-010-13' says. */
        require 'CL-097-02' { in :>> ranking = ranking; }
        require 'CL-097-03' { in :>> ranking = ranking; }
        require WstxContestRanking::'CL-063-04' { in :>> ranking = ranking; }
        require WstxWorkedSet::'CL-010-13' { in :>> ranking = ranking; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-097-022'> 'A request evaluated or refused' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def ActiveOperatingStrategy { enum operatingStrategyClass; enum contestClass; }
        enum def DraftGiven { enum absent; enum present; }
        enum def WhyAsked { enum notAsked; enum asked; }
        enum def RequestSpan { enum withinKept; enum beyondKept; }
        in active : ActiveOperatingStrategy
            default ActiveOperatingStrategy::operatingStrategyClass {
            ref varies :> ranking.rules.rules; }
        in draft : DraftGiven default DraftGiven::absent { ref varies :> ranking.control.evaluate; }
        in explain : WhyAsked default WhyAsked::notAsked { ref varies :> ranking.control.evaluate; }
        in span : RequestSpan default RequestSpan::withinKept {
            ref varies :> ranking.control.evaluate; }
        objective { verify 'CL-097-14'; }
    }

    requirement <'CL-097-02'>
    'Ranked only on the OperatingStrategy\'s bands and through every line of its filter'
    {
        subject ranking : RankingService;
        doc /* When ranking evaluates a DecodedMessage under an OperatingStrategy of class
             operatingStrategy, it MUST give it a rank only on the OperatingStrategy's bands, and
             there only when it can be called as a wanted one, or when its OtherStation is not
             worked on the band in the OperatingMode by the logbook and it passes every line of
             the OperatingStrategy's filter, and else name in its RankingResult the line that
             fails. These tests are
             made in this order, and the first that applies decides; the order counts. A
             DecodedMessage that none stops has a rank.
             The OtherStation is ignored (WstxIgnoreLists::'CL-042-09'): no rank.
             The DecodedMessage is a CQ that CL-039-03 leaves to others: no rank, grey, with that
             requirement's why.
             The OtherStation's callsign is the shack's callsign: no rank, why
             WhyText::ownMessage.
             The OperatingStrategy has bands and the station's band is none of them: no rank,
             why bandNotInOperatingStrategy, while the station's band is unknown bandUnknown. An
             OperatingStrategy without bands ranks on every band.
             The DecodedMessage is of a wanted OtherStation and can be called, by the wanted list
             ranking holds for this evaluation (WstxWantedList::'CL-124-02'): a rank of the kind
             wanted, with the why that requirement gives it.
             Ranking has no WorkedSet (CL-010-13): logbookUnreadable.
             The OtherStation's callsign is worked on the station's band in the OperatingMode:
             the WorkedSet of the OperatingStrategy's workedSince gives it
             WorkedBeforeResult::workedThisBandAndOperatingMode: worked. While the station's
             band is unknown no callsign is worked.
             A DecodedMessage of an OtherStation that calls OwnStation is one whose message goes
             to the shack's callsign and is no RR73 and no 73. An OtherStation that calls
             OwnStation is stopped at the first line that fails for it, and its why is
             callsOwnCallsign, joiner and that one line; the ignore list, the grey CQ, the own
             message, the two band lines and logbookUnreadable are written without that prefix.
             The callsign guard, the CQ line and the CQDirective list are not asked of an
             OtherStation that calls OwnStation.
             The OtherStation's callsign has fewer than three characters, no digit or no letter, or
             ends in /R: callsignGuard. The DecodedMessage is no CQ and, with treat73AsCQ, no RR73
             or 73 to another callsign than the shack's: notCQ.
             The region fails by RegionKind: for dx unless the station's continent
             (CL-039-33) and the OtherStation's are both known and differ; for selected unless
             the OtherStation's continent is known and listed: region.
             With minSnrDb, an SNR below it: belowMinSnr.
             WorkedBefore is true for every WorkedBeforeThing of the OperatingStrategy (CL-042-01,
             with its workedBeforeScope, workedBeforeBasis and workedSince): workedBefore. With
             an empty workedBeforeThing no DecodedMessage fails it.
             The DXCCEntity list: a prefix entry matches an OtherStation whose callsign begins
             with it; a DXCCEntity entry one whose DXCCEntity has that name, without regard to
             letter case, and no OtherStation without a DXCCEntity; an entry with bands matches
             only while the station's band is one of them. It fails when an excluded entry
             matches, or the included entries are not empty and none matches: dxccEntityList.
             The US-state list is asked when one of its lists is not empty. An OtherStation's state
             is known only for one whose DXCCEntity is the United States, Alaska or Hawaii: the
             state in the QSOExchange of the last RTTY Roundup message of that OtherStation among
             the DecodedMessages evaluated, by their sequence, else the state the WorkedSet gives
             for its callsign. It fails when the state is excluded, or the included list is not
             empty and the state is unknown or not on it: stateList.
             The CQDirective list fails for a CQ whose CQDirective is excluded, and, when the
             included list is not empty, for every DecodedMessage but a CQ whose CQDirective is
             included: cqDirective.
             An OtherStation that calls OwnStation and passes has a rank while
             RankingKeys::callingStationsFirst is on, and none while it is off, why
             callsOwnCallsign, joiner and notAnswered. The CQDirective list and notAnswered cannot
             both apply, since the list is not asked of an OtherStation that calls OwnStation and
             notAnswered is only for an OtherStation that calls OwnStation. Nor can
             logbookUnreadable and worked, since without a WorkedSet no callsign is worked. Every
             other two neighbouring tests can both apply, and the first decides.
             A candidate's why names each WorkedBeforeThing for which not WorkedBefore is true in
             the workedBeforeScope by the workedBeforeBasis, and with the scope band the
             station's band, with bandOperatingMode that band and the OperatingMode; with an
             empty workedBeforeThing it names none. */
        require WstxIgnoreLists::'CL-042-09' { in :>> ranking = ranking; }
        require 'CL-039-03' { in :>> ranking = ranking; }
        require 'CL-042-01' { in :>> ranking = ranking; }
        require WstxWantedList::'CL-124-02' { in :>> ranking = ranking; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: with the CQ response None it "
                + "replies by itself to no OtherStation that calls it, which "
                + "callingStationsFirst off follows";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-030'>
    'A DecodedMessage ranked only on the OperatingStrategy\'s bands and through every filter line'
    {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def MessageUnderOperatingStrategy { enum cq; enum callsOwnCallsign; }
        enum def SignoffAsCQ {
            enum asCQ; enum notAsCQ { doc /* Needs an RR73 or a 73 to another callsign. */ }
        }
        enum def RegionTest {
            enum 'all';
            enum dx { doc /* Needs an OtherStation whose continent is the station's or unknown. */ }
            enum selected {
                doc /* Needs RankingKeys::regionContinents without the OtherStation's continent. */
                     }
        }
        enum def USStateSource {
            enum workedSet;
            enum qsoExchange {
                doc /* Needs a US-state list that is not empty and an RTTY Roundup message of
                     the OtherStation among the DecodedMessages evaluated. */ }
        }
        in 'message' : MessageUnderOperatingStrategy default MessageUnderOperatingStrategy::cq {
            ref varies :> ranking.decodedMessages.decodedMessage; }
        in treat73AsCQ : SignoffAsCQ default SignoffAsCQ::asCQ {
            ref varies :> ranking.rules.rules; }
        in per : WorkedBeforeScope default WorkedBeforeScope::band {
            doc /* The failure it shows beside TC-042-001: a candidate's why without the band or
                 the OperatingMode of its scope. */
            ref varies :> ranking.rules.rules;
        }
        in region : RegionTest default RegionTest::'all' {
            ref rules :> ranking.rules.rules; ref dxccEntity :> ranking.countryFile.dxccEntity; }
        in stateFrom : USStateSource default USStateSource::workedSet {
            ref decodedMessage :> ranking.decodedMessages.decodedMessage;
            ref records :> ranking.logbookRecords.records; }
        in worked : WorkedBeforeResult default WorkedBeforeResult::notWorked {
            ref varies :> ranking.logbookRecords.records; }
        in workedSet : Boolean default true { ref varies :> ranking.logbookRecords.readiness; }
        objective { verify 'CL-097-02'; }
    }

    requirement <'CL-097-03'> 'Ordered by the OperatingStrategy\'s criteria' {
        subject ranking : RankingService;
        doc /* When ranking has the RankingResults of an evaluation under an OperatingStrategy of
             class operatingStrategy, it MUST order them by the criteria of the
             OperatingStrategy, the ranked ones first and then the others, each next key
             breaking a tie of the keys before, the order of decoding deciding only between
             DecodedMessages equal in every other key (QSOValueOrder).
             The ranked RankingResults come first, by their rank from 0: those of the kind wanted
             (WstxWantedList::'CL-124-02') first, then with callingStationsFirst the OtherStations
             that call OwnStation, then the candidates. The RankingResults without a rank follow, in
             one group.
             Within a group these keys decide, in this order, each only where the keys before it are
             equal: the criteria of RankingKeys::order, in their order; the SNR, the stronger first;
             the audio frequency, the lower first; the OtherStation's callsign, compared by the
             ASCII codes of its characters one by one ("/" before the digits, the digits before the
             letters), a callsign that is the beginning of a longer one first; the DecodedMessage's
             sequence, the lower first. The order of the keys counts: where two neighbouring keys
             both differ, the first decides, and every two neighbouring keys can both differ.
             mostWanted: an OtherStation whose DXCCEntity is on the Most Wanted list
             (WstxMostWanted::'CL-039-10') before one that is not, the lower Most Wanted rank
             first.
             notWorkedBeforeDXCCEntity, notWorkedBeforeDXCCEntityBand,
             notWorkedBeforeDXCCEntityBandOperatingMode, notWorkedBeforeCallsign,
             notWorkedBeforeCallsignBand, notWorkedBeforeGrid, notWorkedBeforeGridBand,
             notWorkedBeforeCQZone, notWorkedBeforeItuZone, notWorkedBeforeContinent,
             notWorkedBeforePrefix: an OtherStation for which not WorkedBefore is true for that
             WorkedBeforeThing (CL-042-01) before one for which WorkedBefore is true, in the scope
             its name ends with, ever without an ending, with the OperatingStrategy's
             workedBeforeBasis and workedSince.
             snrBucket: an SNR above QSOValueOrder::snrBucketUpperDb, then one from
             snrBucketLowerDb up to it, then one below; equal within a bucket.
             snr: the stronger first.
             distance: the farther first, an unknown distance last. The distance of an OtherStation
             is the great circle on a sphere of QSOValueOrder::earthRadiusKm from the centre of
             the shack's grid to the centre of the first four characters of the grid
             in the message, and without one to the position of the OtherStation's DXCCEntity, in
             whole kilometres rounded to the nearest, a half up; it is unknown while the shack has
             no grid, and for
             an OtherStation without a grid in the message and without a DXCCEntity.
             hearsUs: an OtherStation in HeardByAnswer::heardBy before one that is not; all equal
             while HeardByAnswer::inUse is false.
             A ranked RankingResult, while mostWanted is a criterion and its DXCCEntity is on the
             list, has WhyText::mostWantedMark and its Most Wanted rank at the end of its
             why. */
        require 'CL-042-01' { in :>> ranking = ranking; }
        require WstxMostWanted::'CL-039-10' { in :>> ranking = ranking; }
        @DiffersFromSource {
            what = "WSJT-X replies to the first decoded station that calls; under every "
                + "OperatingStrategy the station ranks every station that can be called and "
                + "orders them by the OperatingStrategy's criteria, the order of decoding "
                + "deciding last, the rule of 'CL-097-03'.";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/azdist.f90, the distance in "
                + "whole kilometres rounded to the nearest";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    calc def QSOValue {
        doc /* is: How much a QSO with the station of a DecodedMessage is worth to OwnStation,
             under the active OperatingStrategy. It follows from the OperatingStrategy and the
             logbook.
             limits: It has no number of its own: it is the order of 'CL-097-03', under a
             contest that of WstxContestRanking::'CL-063-04', and RankingResult::rank is the
             place that order gives.
             source: ours */
    }
    attribute def QSOValueOrder {
        doc /* The constants of the order by QSOValue. */
        attribute snrBucketUpperDb : Integer = 0;
        attribute snrBucketLowerDb : Integer = -10;
        attribute earthRadiusKm : Integer = 6371 {
            doc /* The radius of the sphere of a distance. */ }
    }

    verification <'TC-097-008'> 'The RankingResults ordered by the OperatingStrategy\'s criteria' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def FirstCriterion {
            enum mostWanted; enum none; enum snrBucket; enum notWorkedBeforeThing; enum distance;
            enum distanceFromDXCCEntity; enum distanceUnknown; enum hearsUs; enum hearsUsNotInUse;
        }
        enum def CallingStationsFirst {
            enum answered; enum notAnswered { doc /* Needs an OtherStation that calls the
                                                   shack's callsign. */ }
        }
        in criterion : FirstCriterion default FirstCriterion::mostWanted {
            ref rules :> ranking.rules.rules; ref context :> ranking.control.context;
            ref heardBy :> ranking.hearing.answer; }
        in callingStationsFirst : CallingStationsFirst default CallingStationsFirst::answered {
            ref varies :> ranking.rules.rules; }
        objective { verify 'CL-097-03'; }
    }

    requirement <'CL-042-01'> 'What of an OtherStation is not WorkedBefore' {
        subject ranking : RankingService;
        doc /* When ranking evaluates an OtherStation under an OperatingStrategy of class
             operatingStrategy, it MUST judge for which WorkedBeforeThing of the OtherStation
             not WorkedBefore is true from what the logbook says has been worked and confirmed,
             and claim not WorkedBefore of nothing that it cannot check. Whether not
             WorkedBefore is true for a WorkedBeforeThing of an OtherStation, in a
             WorkedBeforeScope, by a WorkedBeforeBasis, is read in the WorkedSet of the
             OperatingStrategy's workedSince (CL-010-13), by the key of its WorkedCategory:
             dxcc, cqZone, ituZone and continent from the OtherStation's DXCCEntity; grid the
             first four characters of a grid in the message; callsign and prefix from the
             OtherStation's callsign, each formed as CL-010-13 forms the key of a LogRecord.
             The scope ever is every LogRecord of the set; band the station's band in any
             OperatingMode; bandOperatingMode that band in the OperatingMode.
             By the basis notWorked not WorkedBefore is true when the Standing of the key in the
             scope is not worked; by notConfirmed when it is not worked or not confirmed.
             The fact not WorkedBefore is true for no key: for the DXCCEntity keys while the
             OtherStation has no DXCCEntity; in band and bandOperatingMode while the station's
             band is unknown; for grid when the message has no grid, and when the set says that
             a LogRecord with the OtherStation has no grid; for every key while ranking has no
             WorkedSet. */
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-042-001'> 'Each key WorkedBefore or not, by scope and basis' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def WorkedBeforeThingChecked { enum dxcc; enum callsign; enum grid; enum prefix; }
        enum def MissingFact {
            enum none; enum noDXCCEntity; enum bandUnknown; enum noWorkedSet;
            enum noGrid { doc /* Needs the key grid. */ }
            enum gridlessOtherStation { doc /* Needs the key grid. */ }
        }
        in what : WorkedBeforeThingChecked default WorkedBeforeThingChecked::dxcc {
            ref rules :> ranking.rules.rules;
            ref decodedMessage :> ranking.decodedMessages.decodedMessage;
            ref records :> ranking.logbookRecords.records; }
        in per : WorkedBeforeScope default WorkedBeforeScope::band {
            ref varies :> ranking.rules.rules;
        }
        in means : WorkedBeforeBasis default WorkedBeforeBasis::notConfirmed {
            ref varies :> ranking.rules.rules;
        }
        in missing : MissingFact default MissingFact::none {
            ref dxccEntity :> ranking.countryFile.dxccEntity;
            ref context :> ranking.control.context;
            ref logReadiness :> ranking.logbookRecords.readiness;
            ref decodedMessage :> ranking.decodedMessages.decodedMessage;
            ref records :> ranking.logbookRecords.records; }
        objective { verify 'CL-042-01'; }
    }

    requirement <'CL-039-03'> 'A CQ that is not for the station greyed' {
        subject ranking : RankingService;
        doc /* When ranking evaluates a CQ, and when the QSO asks whether a CQ of a kept
             DecodedMessage is for the station (ReadCQDirective), ranking MUST judge whether its
             CQDirective leaves the station out, under every OperatingStrategy and contest, and
             then mark it grey without a rank in the evaluation, or name it so in the
             CQDirectiveAnswer.
             The CQDirective of a CQ is what stands between CQ and the OtherStation's callsign: "CQ
             DX K1ABC FN42" has DX. A CQ without one, and a DecodedMessage that is no CQ, are for
             the station.
             A CQ with a CQDirective is for the station in these cases, and leaves it out in
             every other: the CQDirective is DX, and the station's continent and the
             OtherStation's are both known and differ; it is one of the station's CQ words
             (RankingContext::cqWords); it is one of the CQ words of the OperatingStrategy
             ranking evaluates, of either class (CQDirectiveList::included); under an
             OperatingStrategy of class contest, it is one of the cqWords of the contest and
             ContestTimes that WstxContestRanking::'CL-063-09' names, while StationTime lies in
             that ContestTimes, whatever the continents are, also unknown ones.
             Before and after the ContestTimes, and under an OperatingStrategy of class
             operatingStrategy, a word of a contest counts as no word; the special activity the
             operator has set adds no CQ word of its own.
             The OtherStation's continent is that of its DXCCEntity; an OtherStation without a
             DXCCEntity has none.
             A DecodedMessage of an ignored OtherStation is not grey
             (WstxIgnoreLists::'CL-042-09').
             The station's continent is that of CL-039-33.
             The why of a grey RankingResult is WhyText::cq, the CQDirective, notFor and the
             station's continent, with thisStation in place of the continent while it is
             unknown.
             A ReadCQDirective is answered under the active OperatingStrategy; while no
             OperatingStrategy is active, with no OperatingStrategy's CQ words and no contest. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-002'> 'Directed CQs and the station\'s continent' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def CQDirectiveCarried {
            enum none;
            enum dx;
            enum stationWord;
            enum operatingStrategyWord;
            enum contestWordInContestTimes;
            enum otherWord;
        }
        enum def StationContinent { enum known; enum unknown; }
        enum def OtherStationContinent {
            enum differs; enum notDiffering { doc /* Needs the CQDirective DX. */ }
        }
        enum def CQDirectiveTrigger {
            enum byRanking; enum readCQDirective; enum readCQDirectiveNotKept;
        }
        in cqDirective : CQDirectiveCarried default CQDirectiveCarried::none {
            ref decodedMessage :> ranking.decodedMessages.decodedMessage;
            ref context :> ranking.control.context;
            ref rules :> ranking.rules.rules; ref time :> ranking.time.time; }
        in ownContinent : StationContinent default StationContinent::known {
            ref context :> ranking.control.context;
            ref dxccEntity :> ranking.countryFile.dxccEntity; }
        in otherStationContinent : OtherStationContinent default OtherStationContinent::differs {
            ref varies :> ranking.countryFile.dxccEntity; }
        in trigger : CQDirectiveTrigger default CQDirectiveTrigger::byRanking {
            ref read :> ranking.cqDirective.read;
            ref decodedMessage :> ranking.decodedMessages.decodedMessage; }
        objective { verify 'CL-039-03'; }
    }

    requirement <'CL-039-33'> 'The station\'s continent kept' {
        subject ranking : RankingService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, ranking MUST keep the station's continent, from the
             operator's setting, else from the shack's callsign, else from the shack's grid,
             and give it in RankingStatus at station start and at each change.
             The station's continent is RankingContext::continent when the operator has set
             one; else the continent of the DXCCEntity of the shack's callsign; else that of the
             DXCCEntity of the CountryFile whose position is nearest to the centre of the
             shack's grid; else it is unknown. RankingStatus::ownContinent is it, and
             RankingStatus::derivedContinent the continent of the DXCCEntity of the shack's callsign
             alone.
             Ranking gives RankingStatus via control unasked, without a request, at station
             start and whenever, after a RankingContext that WstxStationAuthority::'CL-005-08'
             gives or a CountryFileStatus that WstxCountryFile::'CL-055-03' gives, the
             station's continent or the derived continent is another. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxCountryFile::'CL-055-03' { in :>> profile = backend.profile; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-058'> 'The station\'s continent kept and given' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def ContinentSource { enum set; enum fromCallsign; enum fromGrid; enum unknown; }
        enum def ContinentTrigger {
            enum stationStart; enum contextChangesContinent; enum countryFileChangesContinent;
            enum changeKeepsContinent;
        }
        in source : ContinentSource default ContinentSource::set {
            ref context :> ranking.control.context;
            ref dxccEntity :> ranking.countryFile.dxccEntity; }
        in trigger : ContinentTrigger default ContinentTrigger::stationStart {
            ref context :> ranking.control.context;
            ref fileStatus :> ranking.countryFile.fileStatus; }
        objective { verify 'CL-039-33'; }
    }

    requirement <'CL-055-02'> 'What ranking adds to each DecodedMessage' {
        subject ranking : RankingService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, ranking MUST tell, for each DecodedMessage whose
             OtherStation it can name, the OtherStation's DXCCEntity, for which WorkedBeforeThing
             of the OtherStation not WorkedBefore is true against the logbook by the basis
             notWorked, and the WorkedBeforeResult of its callsign, when it takes the
             DecodedMessage and again at each change of what that rests on.
             A DecodedMessage that names no OtherStation (CL-039-02) gets no
             DecodedMessageAnnotation.
             dxccEntity: the OtherStation's DXCCEntity, with its shown name, continent and
             zones, and km, the great circle on a sphere of QSOValueOrder::earthRadiusKm from
             the centre of the shack's grid to the DXCCEntity's position, in whole kilometres
             rounded to the nearest, a half up; km is absent while the shack has no grid.
             flags: those that apply, from the WorkedSet of every LogRecord of the logbook
             (CL-010-13). A flag applies when not WorkedBefore is true for its WorkedBeforeThing by
             the basis notWorked: without the ending Band in the scope ever, with it in the
             scope band. The
             Band flags are given only while the station's band is known, the grid flags only
             for a message with a grid, the DXCCEntity flags only for an OtherStation with one.
             Every DecodedMessage gets no flag while ranking has no WorkedSet.
             worked: the WorkedBeforeResult of the OtherStation's callsign for the station's band
             and the OperatingMode, for every DecodedMessage that names an OtherStation, whatever
             its message type, while the station's band is known and ranking has a WorkedSet.
             Ranking gives a DecodedMessage's DecodedMessageAnnotation via control once, when it
             takes the DecodedMessage; and again for every DecodedMessage of the current PeriodSpan
             when it has made its WorkedSets anew (CL-010-13) and when the station's band changes
             (the RankingContext that WstxStationAuthority::'CL-005-08' gives). Each DecodedMessage
             is one as Rx control gives it (WstxLiveReceive::'CL-007-01'). The facts of an older
             period stay as they were given. */
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume WstxWorkedSet::'CL-010-13' { in :>> ranking = ranking; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: LogBook::match with "
                + "highlighting by mode off, the six categories each for the logbook "
                + "and for the band";
        }
        @DiffersFromSource {
            what = "WSJT-X looks a DecodedMessage up when it prints it and colours it at "
                + "once, never again; ranking gives the facts, again for the current "
                + "period after a change, and the browser colours: another station of the "
                + "shack can log a QSO into the one logbook during a period "
                + "(WstxLogbook::'CL-010-23'), and the operator's screen is a browser page "
                + "(WstxRequirements::'FR-019', WstxBandActivityPane::'CL-050-02').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        @ImplementedIn { module = "server/src/log/dxcc.rs"; }
    }

    verification <'TC-055-002'> 'The facts given for each DecodedMessage' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def OtherStationForm {
            enum standardCallsign; enum nonstandardCallsign; enum dxpedition; enum filledHash;
            enum noOtherStation;
        }
        enum def FactsTrigger { enum decodedMessageTaken; enum setsRemade; enum bandChanged; }
        in otherStation : OtherStationForm default OtherStationForm::standardCallsign {
            ref varies :> ranking.decodedMessages.decodedMessage; }
        in band : Boolean default true { ref varies :> ranking.control.context; }
        in grid : Boolean default true { ref varies :> ranking.decodedMessages.decodedMessage; }
        in dxccEntity : Boolean default true { ref varies :> ranking.countryFile.dxccEntity; }
        in shackGrid : Boolean default true { ref varies :> ranking.control.context; }
        in trigger : FactsTrigger default FactsTrigger::decodedMessageTaken {
            ref records :> ranking.logbookRecords.records;
            ref fileStatus :> ranking.countryFile.fileStatus;
            ref context :> ranking.control.context; }
        in workedSet : Boolean default true { ref varies :> ranking.logbookRecords.readiness; }
        in standing : WorkedBeforeResult default WorkedBeforeResult::notWorked {
            ref varies :> ranking.logbookRecords.records; }
        objective { verify 'CL-055-02'; }
    }
}
