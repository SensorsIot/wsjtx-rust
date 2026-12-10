package WstxContestRanking {
    private import ScalarValues::*;
    private import WstxRankingPart::RankingService;
    private import WstxStrategies::DuplicateQSORule;
    private import WstxStrategies::PointsRule;
    private import WstxStrategies::MultiplierRule;
    private import WstxStrategies::CountedModes;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-063-09'> 'The QSOs of a contest\'s ContestTimes counted by its rules' {
        subject ranking : RankingService;
        doc /* While the station runs, ranking MUST keep the QSOs of the contest's ContestTimes
             counted by the rules of the contest, each station once as its DuplicateQSORule
             says, and tell the QSOs, the Multipliers, the points and the score; and count them
             for a request's draft of another contest.
             The contest is a Contest of the contest file in use (RankingRules::contests). The
             contest and its ContestTimes:
             under the active OperatingStrategy the contest in force (ContestInForce: its
             contestId, from startUTCMs up to, not including, endUTCMs); for a draft of class
             contest the contest in force when it is the draft's, and else the draft's contest
             with ContestTimes without bounds.
             A LogRecord of the last whole read (CL-010-13) is counted when its start
             ('qso_date' and 'time_on') lies in the ContestTimes, its ADIF mode is one of
             the contest's CountedModes, its effective band is one of the contest's bands, and
             it is no DuplicateQSO of a LogRecord counted before it; the LogRecords are taken in
             the order of their start, and LogRecords of the same start in the order of the
             logbook. A LogRecord whose effective band is unknown is not counted.
             The DuplicateQSO, by the contest's DuplicateQSORule: band, the callsign is counted
             on the band; bandClassMode, it is counted on the band in the same ClassMode of
             phone, CW and digital; callsign, it is counted; bandGrid, it is counted on the band
             from the same first four characters of the grid; a LogRecord without a grid is a
             DuplicateQSO when the callsign is counted on the band at all, and every grid is a
             DuplicateQSO of a counted LogRecord of the callsign on the band that has none.
             The ContestTally: qsos the number of counted LogRecords; multipliers the number of
             different keys of the contest's MultiplierRule among them, a LogRecord without a
             grid giving none; points the sum of their points by the contest's PointsRule,
             with the shack's grid as the station's grid and 0 for a LogRecord whose points
             need a grid that is not known; score points times multipliers, and the points
             alone under MultiplierRule::none.
             There is a count from the first whole read on, made from the last whole read
             (CL-010-13). EvaluateAnswer::tally and
             RankedList::tally are the count's tally, under a contest, and absent without a
             count. */
        @FollowsSource {
            reference = "The official rules of each contest of the contest file in use, in the "
                + "version that the file names for it (WstxStrategySelection::'CL-098-02')";
        }
        @DiffersFromSource {
            what = "WSJT-X keeps the QSOs of a contest in a log of their own, with the "
                + "DuplicateQSOs by callsign and band; ranking counts the QSOs of the logbook that "
                + "start in the ContestTimes: every station of the shack logs to that one logbook "
                + "(WstxLogbook::'CL-010-23'), and each contest counts its DuplicateQSOs by its "
                + "own DuplicateQSORule, the rule of 'CL-063-09'.";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-063-005'> 'The tally of a contest\'s ContestTimes' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def ContestRecord {
            enum inContestTimes;
            enum outOfContestTimes;
            enum withoutBand;
            enum adifModeNotCounted;
            enum bandNotInContest; enum withoutGrid; enum sameStartAsCounted;
        }
        enum def CountedContestTimes {
            enum activeInForce;
            enum draftOfContestInForce { doc /* Needs a request with that draft. */ }
            enum draftOfOtherContest { doc /* Needs a request with that draft. */ }
        }
        enum def FirstRead {
            enum afterWholeRead;
            enum noWholeReadYet {
                doc /* Needs a log that answers the first whole read with LogFailed. */ }
        }
        in duplicateQSORule : DuplicateQSORule default DuplicateQSORule::band {
            ref varies :> ranking.rules.rules;
        }
        in points : PointsRule default PointsRule::onePlusPer3000Km {
            ref varies :> ranking.rules.rules; }
        in multipliers : MultiplierRule default MultiplierRule::fieldPerBand {
            ref varies :> ranking.rules.rules; }
        in counted : CountedModes default CountedModes::ft8FT4 {
            ref varies :> ranking.rules.rules; }
        in record : ContestRecord default ContestRecord::inContestTimes {
            ref varies :> ranking.logbookRecords.records; }
        in contestTimes : CountedContestTimes default CountedContestTimes::activeInForce {
            ref views :> ranking.decodedMessages.periodSpan;
            ref requests :> ranking.control.evaluate; }
        in read : FirstRead default FirstRead::afterWholeRead {
            ref records :> ranking.logbookRecords.records;
            ref failed :> ranking.logbookRecords.failed; }
        objective { verify 'CL-063-09'; }
    }

    requirement <'CL-063-04'> 'A contest\'s stations ranked by what they are worth' {
        subject ranking : RankingService;
        doc /* When ranking evaluates DecodedMessages under an OperatingStrategy of class contest,
             it MUST give a rank only to a station that can be called in the contest and is no
             DuplicateQSO, or that can be called as a wanted one, and order those stations by
             whether a QSO with each brings a new Multiplier, and then by its points.
             These tests are made in this order, the first that applies deciding, each without
             a rank: the OtherStation is ignored (WstxIgnoreLists::'CL-042-09'); the
             DecodedMessage is a CQ that CL-039-03 leaves to others: grey, with its why; the
             OtherStation's callsign is the shack's callsign: WhyText::ownMessage; the station's
             band is unknown: bandUnknown; the band is none of the contest's: bandNotInContest;
             the DecodedMessage is of a wanted OtherStation and can be called, by the wanted list
             ranking holds for this evaluation (WstxWantedList::'CL-124-02'): a rank of the kind
             wanted, with the why that requirement gives it, which of the OperatingStrategy's
             lines below only its bands take from it; there is no count (CL-063-09):
             logbookUnreadable; a QSO with the OtherStation is a DuplicateQSO by the count, on
             the station's band, in the ClassMode digital and from the first four characters of
             the grid in its message: duplicateQSO, also for an OtherStation
             that calls OwnStation; the DecodedMessage is not of an OtherStation that calls
             OwnStation and its callsign fails the callsign guard of CL-097-02, under
             DuplicateQSORule::bandGrid the callsign without an ending /R: callsignGuard; the
             DecodedMessage is not of an OtherStation that calls OwnStation and neither a CQ nor
             an RR73 or 73 to another callsign: notCQ. bandUnknown and
             bandNotInContest cannot both apply, since an unknown band is compared with no band;
             nor logbookUnreadable and duplicateQSO, since without a count no QSO with an
             OtherStation is a DuplicateQSO. The ContestRankingResult of a DuplicateQSO has
             duplicateQSO true, newMultiplier false and no points. A DecodedMessage stopped
             before the DuplicateQSO test, or by the callsign guard or the CQ line, has no
             ContestRankingResult; a wanted one has the ContestRankingResult the count gives it,
             none while there is no count. One whose rank the OperatingStrategy then takes keeps
             its ContestRankingResult. A QSOExchange is no CQ, and one of Field Day or of the
             RTTY Roundup has no grid.
             Every other DecodedMessage is of an OtherStation that calls OwnStation or a
             candidate with a ContestRankingResult: newMultiplier when its key of the
             MultiplierRule is not among the counted ones; newMultiplier is false for a
             DecodedMessage whose key cannot be known (a message without a grid under a grid or
             field Multiplier), and under MultiplierRule::none, which has no key; points by the
             PointsRule, absent when they need a grid that is not known. Its why is these parts
             in this order, joined by joiner: callsOwnCallsign for an OtherStation that calls
             OwnStation; newMultiplier when it is true; the points as a whole number followed
             by points when they are known. A candidate with no new
             Multiplier and unknown points has the empty why "".
             The OperatingStrategy then takes the rank from such a DecodedMessage: while the
             station is off the OperatingStrategy's bands, with the why CL-097-02 gives for it,
             without a prefix; when its DXCCEntity, US-state or CQDirective list fails as
             CL-097-02 says, with that line's why; and from an OtherStation that calls OwnStation
             while callingStationsFirst is off, notAnswered. For an OtherStation that calls
             OwnStation a list line and notAnswered are written after callsOwnCallsign and
             joiner. The CQDirective list is not asked of an OtherStation that calls OwnStation,
             so it and notAnswered cannot both apply. The order of all these tests counts: every
             other two neighbouring ones can both apply, and the first decides.
             The ranked DecodedMessages: those of the kind wanted first, then with
             callingStationsFirst the OtherStations that call OwnStation, then the others;
             within each group, each only where the keys before it are equal, a new Multiplier
             before none, whatever the points; the more points; the stronger SNR; the lower
             audio frequency; the OtherStation's callsign in the order of callsigns of
             WstxValueOrder::'CL-097-03'; the DecodedMessage's sequence, the lower first. The
             order of the keys counts: where two neighbouring keys both differ, the first
             decides, and every two neighbouring keys can both differ. The RankingResults
             without a rank follow by the same keys, without the groups. Unknown points count
             as 0, and a DecodedMessage without a ContestRankingResult as no new Multiplier and
             0 points. */
        require WstxIgnoreLists::'CL-042-09' { in :>> ranking = ranking; }
        require WstxValueOrder::'CL-039-03' { in :>> ranking = ranking; }
        @DiffersFromSource {
            what = "WSJT-X replies to the first decoded station that calls; under a contest "
                + "the station ranks every station that can be called, a new Multiplier before "
                + "none and then by the points, the rule of 'CL-063-04'.";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-063-006'> 'The RankingResults and their order under a contest' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def ContestMessage {
            enum cq; enum callsOwnCallsign; enum signoffToOther; enum fieldDayQSOExchangeToMe;
            enum roverUnderBandGrid { doc /* Needs the DuplicateQSORule bandGrid. */ }
        }
        enum def CallingStationsFirst {
            enum answered; enum notAnswered { doc /* Needs an OtherStation that calls the
                                                   shack's callsign. */ }
        }
        enum def ContestQSOValue {
            enum newMultiplier; enum noNewMultiplier;
            enum pointsUnknown {
                doc /* Needs a message without a grid and a PointsRule by distance. */ }
            enum keyUnknown {
                doc /* Needs a message without a grid and a MultiplierRule by grid or
                     field. */ }
            enum newMultiplierFewerPoints {
                doc /* Needs a candidate without a new Multiplier that has more points. */ }
            enum noMultiplierRule { doc /* Needs MultiplierRule::none. */ }
        }
        in 'message' : ContestMessage default ContestMessage::cq {
            ref decodedMessage :> ranking.decodedMessages.decodedMessage;
            ref rules :> ranking.rules.rules; }
        in callingStationsFirst : CallingStationsFirst default CallingStationsFirst::answered {
            ref varies :> ranking.rules.rules; }
        in qsoValue : ContestQSOValue default ContestQSOValue::newMultiplier {
            ref records :> ranking.logbookRecords.records;
            ref decodedMessage :> ranking.decodedMessages.decodedMessage; }
        objective { verify 'CL-063-04'; }
    }
}
