package WstxStrategiesPart {
    private import WstxTerms::Service;
    private import WstxStrategies::OperatingStrategiesPort;
    private import WstxStrategies::RankingSharePort;
    private import WstxStrategies::AutoSharePort;
    private import WstxStrategies::ActivitySharePort;
    private import WstxStationTime::StationTimePort;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    part def OperatingStrategiesService :> Service {
        doc /* The service of the OperatingStrategies: the operator's named sets of rules for what
             the station goes for. It defines what an OperatingStrategy is and its rules, holds the
             built-in OperatingStrategies and the contests the station knows, takes the operator's
             selection of the active OperatingStrategy and the contest, and gives ranking, auto
             and qso each its share of the active one. It keeps no file: the
             profile keeps the operator's OperatingStrategies and the contest file he puts in
             place of the shipped one. An item for which no rule of
             operatingStrategies says otherwise changes nothing. */
        @ImplementedIn {
            module = "server/src/operating/strategy.rs; server/src/operating/contest.rs";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        port control : ~OperatingStrategiesPort {
            doc /* The supervisor: the saved OperatingStrategies, the selection, the read of the
                 contests, and the answers and views. */ }
        port rankingShare : RankingSharePort {
            doc /* Ranking: the rules of the active OperatingStrategy. */ }
        port autoShare : AutoSharePort {
            doc /* auto: the rules of the active OperatingStrategy that AutoOperation
                 executes. */ }
        port activityShare : ActivitySharePort {
            doc /* qso: the special activity of the contest in force. */ }
        port time : ~StationTimePort {
            doc /* The clock: StationTime, the moment of a ReadContests. A ClockReadiness
                 changes nothing in operatingStrategies. */ }
    }
}
