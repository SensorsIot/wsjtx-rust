package WstxSettingsCollections {
    private import ScalarValues::*;
    private import WstxProfilePart::ProfileService;
    private import WstxProfileAccess::SettingsCollection;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-039-01'> 'The collections of settings' {
        subject profile : ProfileService;
        doc /* On each CreateEntry, UpdateEntry, DeleteEntry and ResetFrequencies the
             profile MUST change the member by its key, or the list of working frequencies, within
             the rules of the member's part, write its collection's file and end with the
             collection's snapshot, or refuse or fail it and change nothing; the
             OperatingStrategies and the wanted list outlast every stop of the station
             (SettingsCollection, OperatingStrategiesFile, WantedFile).
             The member is held to the rules its part states for it and for its collection;
             an OperatingStrategy to WstxStrategies::OperatingStrategyForm, and the value a refusal
             names is named as WstxStrategies::ConfigurationKeys says, from the OperatingStrategy
             down. The first that applies refuses a command, in this order (SaveRefused), and the
             order counts:
             1. entryUnknown: an UpdateEntry or a DeleteEntry whose key the collection does
             not have.
             2. collectionFull: a CreateEntry into a collection that has as many members as
             its rules allow.
             3. invalidSettings: the member of a CreateEntry or an UpdateEntry outside the
             rules its part states for it, with one value that is outside
             (SaveRefused::field).
             4. entryExists: a CreateEntry whose key the collection has, or an UpdateEntry
             whose member's own key is another member's.
             5. revisionConflict: the command was made from another revision than that of its
             collection's file, compared as WstxProfileDocument::'CL-005-07' says for every
             shared file.
             Steps 1 and 2 cannot both apply: they belong to different commands. Every other
             pair of neighbouring steps can, and the first decides.
             A command that none of these refuses and whose file cannot be written fails with
             storageUnavailable (SaveFailed).
             A command that is not refused writes its collection's file with the change and
             the revision one higher, as profile.json is written, under the file's lock. Only
             then is it answered, with the snapshot of the collection: SavedSharedFiles for
             operatingStrategies and wantedList, SavedShackSettings for udpTargets, txMacros and
             workingFrequencies.
             A ResetFrequencies puts WSJT-X's default list in the place of the working
             frequencies.
             A created wanted entry takes as addedUTCMs the moment the profile carries the
             command out.
             A member keeps its place in its collection; a new one is added at the end.
             A saved OperatingStrategy's DXCCEntityEntry is not checked again when another
             CountryFile comes into use, nor its contest when another contest file comes into use
             (WstxStrategies::OperatingStrategy::contest). A changed built-in
             (WstxStrategySelection::'CL-216-01') is a member of operatingStrategies like any other
             and counts toward its limit. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def OperatingStrategiesFile {
        doc /* The DefinitionFile in which the profile keeps the saved OperatingStrategies:
             the file strategy.json in the shack's folder (ShackFolder). The object has exactly
             the keys schemaVersion (5), revision (a whole number from 0) and
             operatingStrategies (OperatingStrategyCollection::operatingStrategies, each by
             WstxStrategies::ConfigurationKeys). revision counts the changes
             (SavedSharedFiles::revision).
             Without a file there is no saved OperatingStrategy.
             It cannot be used when it is not of this form: another key, a key absent or
             twice, a value of another type, another schemaVersion (the 4 of an older
             station's file among them, which WstxProfileDocument::'CL-005-17' takes over), or
             OperatingStrategies that WstxProfileDocument::'CL-005-01' (step 11) does not take
             when it reads the file. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def WantedFile {
        doc /* The DefinitionFile in which the profile keeps the wanted list: the file
             wanted.json in the shack's folder (ShackFolder). The object has exactly the keys
             schemaVersion (1), revision (a whole number from 0) and entries: an array in the
             order of adding, each an object with exactly the keys callsign and addedUTCMs
             (WantedEntry). revision counts the changes (SavedSharedFiles::wantedRevision).
             Without a file the list is empty.
             It cannot be used when it is not of this form: a key absent, twice or not named,
             a value of another type, another schemaVersion, an entry outside the rules of
             WantedEntry, a callsign that stands twice, or more entries than
             RankingLimits::wantedListMax. */
    }

    requirement <'CL-005-18'> 'The contest file kept' {
        subject profile : ProfileService;
        doc /* On each ReplaceContestFile the profile MUST keep its contests as the shack's
             contest file and end with SavedSharedFiles, or refuse or fail it and change
             nothing; on each UseShippedContests it MUST put the shack back on the contest file
             the station ships and end with SavedSharedFiles or SaveFailed; the contest file it
             keeps outlasts every stop of the station (ContestsFile,
             SavedSharedFiles::contestFile); and it MUST show the shack's other stations the
             contest in force at its station (StationContest).
             The contests of a ReplaceContestFile are those of the operator's file, in its
             order; a file that is no list of Contests in the form of WstxStrategies::Contest is
             refused by the link before it comes (WstxStationLink::JSONValues). The first of
             these refuses a ReplaceContestFile, in this order, and the order counts:
             1. contestInForce, named by the station (SaveRefused::station): a contest is in
             force at the profile's station, as its last StationContest gave it, or at another
             station whose entry of stations.json, read under that file's lock when the command
             is carried out, names one (StationEntry::contestInForce) and whose profile's lock
             of its profileId (WstxProfileDocument::'CL-005-01' step 9) is held.
             2. invalidSettings, with the first value outside its rule (SaveRefused::field),
             the Contests taken in their order: a value of a Contest outside the rule its
             definition gives, or an id, or a name letter case aside, that a Contest before it
             has.
             The two can both apply, and the first decides.
             A ReplaceContestFile that is not refused writes contests.json with its contests, as
             profile.json is written, under the file's lock; a UseShippedContests deletes
             contests.json under its lock, and is carried out also when there is none. Only then
             is it answered, with SavedSharedFiles; a file that cannot be written or deleted
             fails with storageUnavailable (SaveFailed). The later of two commands stands: the
             contest file has no revision.
             Another station's change of contests.json is followed as
             WstxProfileDocument::'CL-005-07' says.
             Whenever the contest file in use changes, by a ReplaceContestFile or a
             UseShippedContests carried out or by another station's change followed, the
             profile reads strategy.json anew by the rules of WstxProfileDocument::'CL-005-01'
             step 11 against the built-ins of the new file, and the SavedSharedFiles it gives
             carries both.
             On each StationContest the profile holds the contest in force at its station and
             writes it into its station's entry of stations.json (StationEntry::contestInForce)
             under that file's lock; a write that fails is made again each
             WstxProfileDocument::ShackFolder::followMaxSeconds until it is written or the next
             StationContest comes. */
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def ContestsFile {
        doc /* The DefinitionFile in which the profile keeps the contest file the operator has
             put in place of the shipped one: contests.json in the shack's folder
             (ShackFolder). The object has exactly the keys schemaVersion (1) and contests, the
             Contests in their order, each in the form of WstxStrategies::Contest. Without the
             file the shipped contest file is in use (WstxStrategySelection::'CL-098-02'). It
             cannot be used when it is not of this form, has no Contest, or has one that
             CL-005-18 would refuse. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-022-013'>
        'The contest file replaced or refused, and the shipped one in use again' {
        subject profile : ProfileService;
        @CaseLevel { level = 1; }
        enum def ContestFileCommand { enum replace; enum useShipped; }
        enum def ContestInForceAt {
            enum nowhere;
            enum ownStation;
            enum otherStation;
            enum otherStationEnded {
                doc /* An entry of stations.json names a contest, and the lock of its profileId
                     is not held. */ }
        }
        enum def SavedContestStrategy {
            enum none;
            enum keepsName { doc /* A changed built-in whose contest the new file lacks. */ }
            enum nameTaken {
                doc /* The same, and the new file has another contest of its name. */ }
        }
        in command : ContestFileCommand default ContestFileCommand::replace {
            ref onReplace :> profile.context.replaceContestFile;
            ref onShipped :> profile.context.useShippedContests; }
        in contestAt : ContestInForceAt default ContestInForceAt::nowhere {
            ref varies :> profile.context.stationContest; }
        in saved : SavedContestStrategy default SavedContestStrategy::none {
            ref varies :> profile.context.savedSharedFiles; }
        objective { verify 'CL-005-18'; }
    }

    verification <'TC-039-001'> 'A member of a collection created, changed and deleted' {
        subject profile : ProfileService;
        @CaseLevel { level = 1; }
        enum def EntryCommand {
            enum create;
            enum update;
            enum delete;
            enum reset {
                doc /* Needs the collection workingFrequencies: a ResetFrequencies names no
                     collection and resets the working frequencies. */ }
        }
        in command : EntryCommand default EntryCommand::create {
            ref onCreate :> profile.context.create; ref onUpdate :> profile.context.update;
            ref onDelete :> profile.context.delete; ref onReset :> profile.context.reset; }
        in collection : SettingsCollection default SettingsCollection::operatingStrategies {
            ref varies :> profile.context.create.collection; }
        assert constraint resetOfFrequencies {
            command != EntryCommand::reset or collection == SettingsCollection::workingFrequencies }
        assert constraint wantedNotUpdated {
            command != EntryCommand::update or collection != SettingsCollection::wantedList }
        objective { verify 'CL-039-01'; }
    }
}
