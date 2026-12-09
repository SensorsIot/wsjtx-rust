package WstxOperatingPart {
    private import WstxTerms::Service;
    private import WstxStrategies::RankingShare;
    private import WstxStrategies::AutoShare;
    private import WstxStrategies::ActivityShare;
    private import WstxStrategiesPart::OperatingStrategiesService;
    private import WstxOperatingChain::RankedActivity;
    private import WstxRankingControl::CQDirectiveCheck;
    private import WstxRankingPart::RankingService;
    private import WstxAutoPart::AutoService;
    private import WstxQsoPart::QSOService;
    private import WstxQsoControl::QSOCommands;

    part def OperatingService :> Service {
        doc /* Operating by an OperatingStrategy: operatingStrategies, and the three functions that
             work by the active OperatingStrategy, ranking, auto and qso. It has no behaviour of
             its own; its parts are joined to the station through their own ports, and auto to
             qso's command port, on which it gives the operator's commands. */
        part operatingStrategies : OperatingStrategiesService;
        part ranking : RankingService;
        part auto : AutoService;
        part qso : QSOService;

        interface rankingRules : RankingShare connect operatingStrategies.rankingShare
            to ranking.rules;
        interface autoRules : AutoShare connect operatingStrategies.autoShare to auto.rules;
        interface contestActivity : ActivityShare
            connect operatingStrategies.activityShare to qso.activity;
        interface rankedActivity : RankedActivity connect ranking.ranked to auto.ranked;
        interface cqDirectiveCheck : CQDirectiveCheck connect ranking.cqDirective
            to qso.cqDirective;
        interface autoQSO : QSOCommands connect auto.qso to qso.operations {
            doc /* AutoOperation gives qso the operator's commands and reads its status, as
                 whoever operates the station does. It shares the end at qso.operations with the
                 supervisor's connection (WstxShack::Backend::qsoOperations): qso
                 takes the commands of both one at a time, each against its revision, and
                 refuses as stale one given on a status that a command before it changed
                 (WstxStandardQso::'CL-010-27'). */ }
    }
}
