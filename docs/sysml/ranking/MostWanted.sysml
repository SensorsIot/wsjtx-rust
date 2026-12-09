package WstxMostWanted {
    private import ScalarValues::*;
    private import WstxRankingPart::RankingService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-039-10'> 'The Most Wanted rank of a DXCCEntity' {
        subject ranking : RankingService;
        doc /* When ranking orders OtherStations by the criterion mostWanted, it MUST give each
             OtherStation's DXCCEntity its Most Wanted rank from the Most Wanted list the profile
             keeps.
             The list is RankingContext::mostWanted; it is in use from the moment a context
             brings it. Without one no DXCCEntity has a Most Wanted rank.
             The Most Wanted rank of a DXCCEntity is MostWantedRow::rank of the row whose ADIF
             number is the DXCCEntity's DXCCEntity::dxccNumber; a DXCCEntity without a number, or
             with one that no row carries, has none. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-031'> 'The Most Wanted rank of a DXCCEntity by its ADIF number' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def MostWantedDXCCEntity { enum onList; enum notRanked; }
        in list : Boolean default true { ref varies :> ranking.control.context; }
        in dxccEntity : MostWantedDXCCEntity default MostWantedDXCCEntity::onList {
            ref answer :> ranking.countryFile.dxccEntity; ref context :> ranking.control.context; }
        in listChanged : Boolean default false { ref varies :> ranking.control.context; }
        objective { verify 'CL-039-10'; }
    }
}
