package WstxAlert {
    private import ScalarValues::*;
    private import WstxRankingPart::RankingService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-042-04'>
    'An OperatorAlert for each newly ranked station, a ring for each call'
    {
        subject ranking : RankingService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, ranking MUST record one OperatorAlert for each
             OtherStation of a newly decoded DecodedMessage that the active OperatingStrategy
             ranks as wanted, and for each ranked candidate its class asks for, once for a
             callsign and band within the dedupe time, ring for each OtherStation that calls
             OwnStation, is not ignored and is not the OtherStation of the QSO in progress, and
             keep the latest OperatorAlerts as a history.
             Each DecodedMessage of the current source (WstxValueOrder::'CL-039-02') is
             judged once, when ranking takes it from Rx control (WstxLiveReceive::'CL-007-01'),
             as an evaluation of that DecodedMessage alone by WstxValueOrder::'CL-097-02' or
             WstxContestRanking::'CL-063-04', with what ranking holds then: a DecodedMessage
             judged before an OperatingStrategy became active causes no OperatorAlert any more.
             A DecodedMessage of an OtherStation that calls OwnStation is one whose message
             goes to the shack's callsign and is no RR73 and no 73. It rings, and causes no
             other OperatorAlert, whatever OperatingStrategy is active, before the first
             RankingRules too, and whatever its RankingResult: a ring is one OperatorAlert with
             OperatorAlertEntry::callsOwnStation and the sound OperatorAlertSound::oldPhone.
             It does not ring while its callsign is the OtherStation of the QSO in progress
             (RankingContext::qsoCallsign, as ranking holds it when it takes the
             DecodedMessage), nor while an entry of the ignore list matches its callsign
             (WstxIgnoreLists::'CL-042-09'); each other DecodedMessage that calls OwnStation
             rings, whatever rang before it.
             Every other DecodedMessage causes an OperatorAlert only with a rank, so none before
             the first RankingRules. Under an OperatingStrategy of class operatingStrategy it
             causes one when its RankingResult has a rank and is a candidate or of the kind
             wanted (WstxWantedList::'CL-124-02'); under class contest when it has a rank and is
             of the kind wanted, or is a candidate with a rank and
             ContestRankingResult::newMultiplier. An ignored OtherStation, a grey CQ and a
             DecodedMessage without a rank cause none.
             While the active OperatingStrategy has no OperatingStrategyRules::operatorAlertSound
             (Off) the OperatorAlerts of these other DecodedMessages are recorded all the same,
             without a sound, and are not heard; a ring keeps its sound.
             A candidate causes no OperatorAlert when one was recorded for the same callsign on
             the same station band, an unknown band counting as a band of its own, whose
             DecodedMessage's period started less than RankingLimits::operatorAlertDedupeMinutes
             before the period of this DecodedMessage. A DecodedMessage of the kind wanted
             causes one whenever it is ranked, whatever was recorded before it.
             An OperatorAlert is one OperatorAlertEntry, a ring with its own sound and every other
             with the OperatingStrategy's sound, at the
             end of OperatorAlertHistory::history; with RankingLimits::operatorAlertHistoryMax
             OperatorAlerts kept, one more drops the oldest.
             ClearOperatorAlerts empties the history and is answered by the one
             OperatorAlertHistory that names it; it does not change which callsign caused an
             OperatorAlert when on which band, and the ids go on.
             The history and the OperatorAlerts that the dedupe time counts are held by ranking
             for the StationRun and are empty at station start. Ranking gives
             OperatorAlertHistory via control at station start, with revision 0, and whenever
             it changes. */
        require WstxValueOrder::'CL-097-02' { in :>> ranking = ranking; }
        require WstxContestRanking::'CL-063-04' { in :>> ranking = ranking; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-042-006'> 'OperatorAlerts recorded, kept and cleared' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def OperatorAlertOperatingStrategy {
            enum operatingStrategyWithSound; enum soundOff; enum contestNewMultiplier;
            enum contestNoNewMultiplier;
        }
        enum def OperatorAlertRankingResult {
            enum candidate; enum notCandidate; enum wanted;
            enum callsOwnStation;
            enum callsFromQSOOtherStation {
                doc /* Needs a QSO in progress with the OtherStation that calls. */ }
            enum ignoredCallsOwnStation {
                doc /* Needs an entry of the ignore list that matches the OtherStation that
                     calls. */ }
        }
        enum def RepeatMoment {
            enum none; enum sameCallsignBandWithin;
            enum wantedWithin { doc /* Needs the result wanted. */ }
            enum ringAgain {
                doc /* Needs the result callsOwnStation, and the same callsign rung before. */ }
        }
        in active : OperatorAlertOperatingStrategy
            default OperatorAlertOperatingStrategy::operatingStrategyWithSound {
            ref varies :> ranking.rules.rules; }
        in decodedMessageRankingResult : OperatorAlertRankingResult
            default OperatorAlertRankingResult::candidate {
            ref varies :> ranking.decodedMessages.decodedMessage;
            ref variesToo :> ranking.control.context.qsoCallsign;
            ref ignored :> ranking.control.ignore; }
        in repeat : RepeatMoment default RepeatMoment::none {
            ref varies :> ranking.decodedMessages.decodedMessage; }
        in clear : Boolean default false { ref varies :> ranking.control.clearOperatorAlerts; }
        in historyFull : Boolean default false {
            ref varies :> ranking.decodedMessages.decodedMessage;
        }
        in activatedAfter : Boolean default false { ref varies :> ranking.rules.rules; }
        objective { verify 'CL-042-04'; }
    }
}
