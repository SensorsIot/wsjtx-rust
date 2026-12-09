package WstxRankingPart {
    private import WstxTerms::Service;
    private import WstxRankingControl::RankingControlPort;
    private import WstxStrategies::RankingSharePort;
    private import WstxDecodedMessages::DecodedMessagesPort;
    private import WstxOperatingChain::RankedActivityPort;
    private import WstxOperatingChain::LogbookRecordsPort;
    private import WstxOperatingChain::LoggedQSOPort;
    private import WstxHearing::HeardByPort;
    private import WstxCountryFileControl::CountryFilePort;
    private import WstxStationTime::StationTimePort;
    private import WstxRankingControl::CQDirectivePort;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    part def RankingService :> Service {
        doc /* Orders the DecodedMessages of each period by their QSOValue to OwnStation. It
             starts no QSO and transmits nothing.
             An item for which no rule of ranking says otherwise changes nothing. */
        @ImplementedIn {
            module = "server/src/operating/ranking/most_wanted.rs";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        port control : ~RankingControlPort {
            doc /* The supervisor: the context, the commands and the read, and the answers
                 and views. */ }
        port rules : ~RankingSharePort { doc /* Operating: the rules of the active
                                              OperatingStrategy. */ }
        port decodedMessages : ~DecodedMessagesPort {
            doc /* Rx control: the DecodedMessages, the view of each period and its
                 readiness. */ }
        port ranked : RankedActivityPort { doc /* AutoOperation: the ranked list of each period. */
                                                }
        port logbookRecords : ~LogbookRecordsPort {
            doc /* The log: the LogRecords of the logbook and its readiness. */ }
        port hearing : ~HeardByPort { doc /* Spots: which stations hear the station. */ }
        port countryFile : ~CountryFilePort {
            doc /* The profile: the DXCCEntity of a callsign and the CountryFile in use. */ }
        port time : ~StationTimePort {
            doc /* The clock: StationTime, read for the window today and for a contest's
                 ContestTimes. A ClockReadiness changes nothing in ranking. */ }
        port cqDirective : CQDirectivePort { doc /* The QSO: whether a CQ is for the station. */ }
        port logged : ~LoggedQSOPort { doc /* The log: each newly saved QSO. */ }
    }
}
