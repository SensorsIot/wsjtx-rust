package WstxProfilePart {
    private import WstxTerms::Service;
    private import WstxProfileAccess::*;
    private import WstxClubLog::ClubLogPort;
    private import WstxCountryFiles::CountryFilesPort;
    private import WstxCountryFileControl::CountryFilePort;
    private import WstxRankingControl::WantedEntry;
    private import WstxCountryFile::SavedCountryFile;
    private import WstxModelBindings::ImplementedIn;

    part def ProfileService :> Service {
        doc /* The profile of one station: it opens the station's folder for this
             StationRun alone, saves the station config and the StationMemory there and the
             settings and files the shack's stations share in the shack's folder, gives
             them to the supervisor, takes each change in one step and only within the
             rules of the part the value belongs to, fetches the Most Wanted list and the
             CountryFile when asked, and answers which DXCCEntity a callsign belongs to. What a
             setting or a record means is defined by the part that uses it. */
        @ImplementedIn {
            module = "server/src/profile/profile.rs; server/src/main.rs; "
                + "server/src/operating/strategy.rs; server/src/log/dxcc.rs; "
                + "server/src/operating/ranking/most_wanted.rs; server/src/log/logbook.rs";
        }
        attribute config : StationConfig {
            doc /* The station config, as the saved document contains it. */ }
        attribute memory : StationMemory {
            doc /* The StationMemory, as it is saved. */ }
        attribute shackDocument : ShackDocument[0..1] {
            doc /* What shack.json contains as the profile read it; absent without the file. */ }
        attribute stations : StationsFile[0..1] {
            doc /* What stations.json contains as the profile read it; absent without the
                 file. */ }
        attribute operatingStrategies : OperatingStrategyCollection[0..1] {
            doc /* What strategy.json contains as the profile read it; absent without the
                 file. */ }
        attribute wanted : WantedEntry[0..*] ordered {
            doc /* What wanted.json contains as the profile read it; empty without the file. */ }
        attribute mostWanted : MostWantedList[0..1] {
            doc /* What mostWanted.json contains as the profile read it; absent without the
                 file. */ }
        attribute savedCountryFile : SavedCountryFile[0..1] {
            doc /* What cty.dat contains as the profile read it; absent without the file. */ }
        item contestFile : WstxStrategies::ContestFile[0..1] {
            doc /* What contests.json contains as the profile read it; absent without the
                 file. */ }
        port context : ~ProfileAccess {
            doc /* The supervisor: the open, the creation, the saves and the commands in;
                 the folders, the snapshots and the refusals out. */
        }
        port countryFile : CountryFilePort {
            doc /* The askers of the CountryFile (ranking and the supervisor): the DXCCEntity
                 of a callsign, and which file is in use. */ }
        port clubLog : ClubLogPort { doc /* The Club Log service, for the Most Wanted list. */ }
        port countryFiles : CountryFilesPort {
            doc /* country-files.com, for the CountryFile. */ }
    }
}
