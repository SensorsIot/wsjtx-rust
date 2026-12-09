package WstxProfileDocument {
    private import ScalarValues::*;
    private import WstxProfilePart::ProfileService;
    private import WstxProfileAccess::ConnectionType;
    private import WstxProfileAccess::OpenRequest;
    private import WstxProfileAccess::CreateRequest;
    private import WstxProfileAccess::ProfileCreated;
    private import WstxProfileAccess::OpenRefused;
    private import WstxProfileAccess::OpenFailed;
    private import WstxProfileAccess::ProfileReadiness;
    private import WstxProfileAccess::ProfileFolder;
    private import WstxProfileAccess::SavedProfile;
    private import WstxProfileAccess::SavedShackSettings;
    private import WstxProfileAccess::SavedMemory;
    private import WstxProfileAccess::SavedSharedFiles;
    private import WstxProfileAccess::ProfileCommand;
    private import WstxProfileAccess::SaveProfile;
    private import WstxProfileAccess::SaveShack;
    private import WstxProfileAccess::SaveMemory;
    private import WstxProfileAccess::SettingsCollection;
    private import WstxProfileAccess::CreateEntry;
    private import WstxProfileAccess::UpdateEntry;
    private import WstxProfileAccess::DeleteEntry;
    private import WstxProfileAccess::ResetFrequencies;
    private import WstxProfileAccess::ReplaceContestFile;
    private import WstxProfileAccess::UseShippedContests;
    private import WstxProfileAccess::UpdateMostWanted;
    private import WstxProfileAccess::UpdateCountryFile;
    private import WstxProfileAccess::SaveRefused;
    private import WstxProfileAccess::SaveFailed;
    private import WstxCountryFileControl::CountryFileStatus;
    private import WstxCountryFileControl::DXCCEntityRequest;
    private import WstxCountryFileControl::DXCCEntityAnswer;
    private import WstxCountryFileControl::NearestDXCCEntityRequest;
    private import WstxCountryFileControl::NearestDXCCEntityAnswer;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* The profile's functions: the open and the creation of a profile, the station
         config, the StationMemory, and the shack's folder. */

    requirement <'CL-005-01'> 'The profile of one station process' {
        subject profile : ProfileService;
        doc /* On the StationRun's OpenRequest the profile MUST open the profile of the
             folder the launch names for this StationRun alone, give the supervisor its
             folders, the station config, the shack's settings, the StationMemory and the
             definitions, and hold it until the StationRun ends; or refuse or fail the
             open with its reason and leave nothing but the lock files and the folder that its
             steps 7 and 9 name (ProfileHolding, OpenRefusalReason, OpenFailureReason).
             The folder is the one the OpenRequest names. It is taken by its real place, so
             that every other name of it is the same folder.
             The shack's folder is the one OpenRequest::shackFolder names, else the folder
             WSTX-Rust\shack in the account's local application data (LOCALAPPDATA).
             When the profile is opened it takes two locks and holds them until the station
             process ends, however it ends: one on the file .profile.lock of the folder, and
             one on the file named by the profileId and .lock in the folder
             wstx-rust-profile-locks of the account's local application data, or of the
             temporary folder when the account has none. A lock file that a process left
             behind locks nothing: the profile can be opened again as soon as that process
             has ended.
             The open reads profile.json (Profile or OlderProfile) and memory.json
             (StationMemory) of the folder, and shack.json (ShackDocument), stations.json
             (StationsFile), strategy.json (OperatingStrategiesFile), wanted.json (WantedFile),
             mostWanted.json (MostWantedFile), contests.json (ContestsFile) and cty.dat
             (SavedCountryFile) of the shack's folder. A temporary file left beside a file is
             not read.
             The first that applies ends the open, in this order: resourceUnavailable fails it
             (OpenFailed), every other reason refuses it (OpenRefused):
             1. resourceUnavailable: the folder does not exist.
             2. resourceUnavailable: profile.json cannot be opened or read.
             3. invalidProfile: profile.json is not a JSON object of the keys of Profile (one
             with the key config) or of OlderProfile (one without it), each once and with a
             value of its type, as each definition says.
             4. unsupportedConnectionType: an OlderProfile of schemaVersion 1 with the
             connection type nativeFlex.
             5. unsupportedSchema: a Profile of a schemaVersion other than 3; an OlderProfile
             of schemaVersion 2 without native, or of a schemaVersion other than 1 and 2.
             6. invalidProfile: an OlderProfile of schemaVersion 1 with native or of
             schemaVersion 2 with the connection type standard; a Profile whose native is
             present without the connection type nativeFlex or absent with it; a NativeIntent
             outside its rules; on a profile of the native connection an AudioEndpoint or a
             radio control that such a profile does not have (CL-005-02); a profileId that is
             no UUID of version 4 in lower case; a value of StationConfig, of a Profile or as
             CL-005-17 takes it from an OlderProfile, outside the rule its definition gives;
             or a ListenEndpoint outside its rules.
             A profile.json that passes steps 3 to 6 is read so: a Profile as it stands, an
             OlderProfile as CL-005-17 takes it over; an AudioEndpoint
             of AudioConfig that is a text of 1 to 256 bytes without a control character but no
             AudioEndpoint id is taken as it is and not changed.
             7. profileInUse: another station process holds .profile.lock of the folder;
             resourceUnavailable: that lock cannot be taken for another reason.
             8. Once the lock is held, profile.json is read again by steps 2 to 6;
             invalidProfile also when its profileId is other than the one read before
             (another process saved in between).
             9. resourceUnavailable: the folder wstx-rust-profile-locks cannot be made;
             profileInUse: another station process holds the lock of the profileId there;
             resourceUnavailable: that lock cannot be taken for another reason.
             10. resourceUnavailable: no shack's folder is named and the account has no local
             application data; or the shack's folder exists and cannot be read.
             11. The other files are read; none refuses the open. A file that is absent counts as
             what its definition gives without it. A file that is present is read by the rules
             below. One that is not of its form gives what is said for it here and is left as it
             is until the next change of it:
             - memory.json (StationMemory) not of its form, or of another schemaVersion: every
             record of the StationMemory is as its definition gives it, also those that were of
             their form, and SavedMemory::unreadable is true. A value of a record that cannot be
             used is as its definition gives it, every other value as it stands, and
             SavedMemory::unreadable is true.
             - shack.json (ShackDocument) not of its form: the settings as their definitions give
             them, at revision 0, with SavedShackSettings::unusable true.
             - stations.json (StationsFile) not of its form: no station listed.
             - strategy.json (OperatingStrategiesFile) is read by these rules: a saved
             OperatingStrategy with exactly the name, the class and the contest of a built-in,
             one of WstxStrategies::BuiltinOperatingStrategies with those of class contest of
             the contest file in use as contests.json puts it, is that built-in changed
             (WstxStrategySelection::'CL-216-01') and is read as it stands; one whose name is a
             built-in's in another letter case, or exactly a built-in's with another class or
             contest, is read under another name: the name, one space and 'copy', and when that
             is taken, one space and 'copy 2', 'copy 3' and so on, the first that is neither a
             built-in's nor a saved one, the name cut so that the whole has at most
             OperatingStrategyForm::nameMax characters. The file is taken when, read so, its
             OperatingStrategies are at most OperatingStrategyForm::operatingStrategiesMax, a
             changed built-in among them, each within OperatingStrategyForm, each name once
             without regard to letter case. A file not of its form gives no saved
             OperatingStrategy, and SavedSharedFiles::unusable is true.
             - wanted.json (WantedFile) not of its form: an empty list, and
             SavedSharedFiles::wantedUnusable is true.
             - mostWanted.json (MostWantedFile) not of its form: no list, and
             SavedSharedFiles::mostWantedUnusable is true; its keys but schemaVersion, date and
             list are not read.
             - contests.json (ContestsFile) not of its form: no contest, so that the shipped
             contest file is in use, and SavedSharedFiles::contestFileUnusable is true.
             - cty.dat (SavedCountryFile) not of its form: no saved CountryFile, and
             CountryFileStatus::savedUnusable is true.
             The next change of a file that is not of its form, a memory.json of another
             schemaVersion among them, first copies it, as a part of that change, to its name,
             '.unusable-' and the UTC of the PCClock written YYYYMMDDTHHMMSSZ
             (shack.json.unusable-20261209T101500Z), and then writes the change in its place; a
             change whose copy fails is carried out as one whose file cannot be written, and a
             change whose write fails leaves the file under its name as it was. A copy is never
             read and never deleted.
             12. resourceUnavailable: the shack's folder does not exist and cannot be made.
             It is made last, when every check before has passed. Steps 2 and 3 cannot both
             apply: a profile.json that cannot be read has no form to judge. Steps 4 and 5
             cannot both apply: step 4 is of an OlderProfile of schemaVersion 1, step 5 of a
             Profile or of an OlderProfile of another schemaVersion. Steps 7
             and 8 cannot both apply: step 8 comes only once the lock of step 7 is held. Steps
             10 and 12 cannot both apply: step 10 is of a shack's folder that exists, or of
             none named without local application data, and step 12 of one that does not
             exist; step 11 refuses nothing. Within steps 6 and 8 several reasons can apply together
             and give the same refusal; within each other step the reasons cannot both apply. Every
             other pair of neighbouring steps can, and the first decides.
             A saved file that cannot be used is reported to the supervisor by the flags of
             step 11, in the snapshot that gives it at the open and when it is read anew
             (CL-005-07); the supervisor shows it (WstxStartup::'CL-005-09').
             What an open that ends at a step has done: one that ends at step 7 or later may
             have made the file .profile.lock in the folder; one at step 9 or later the folder
             wstx-rust-profile-locks and the lock file of the profileId in it. A lock file is
             never deleted. No other file and no other folder is made or changed.
             Once every step has passed, the profile takes over the values of an older station's
             files in the folder it opens (CL-005-17). Then it makes the station's name the only
             one in the shack: under the lock of stations.json it writes the station's entry with
             its profileId, its folder, its name and no contest in force, and leaves out every
             entry whose folder contains no profile.json of that entry's profileId; when another
             entry has the station's name, the name becomes the first of the name, one space and
             2, 3 and so on that no other entry has, cut so that the whole has at most
             ProfileLimits::displayNameMaxBytes bytes, and profile.json is written with it as a
             save writes it, but with Profile::configSaved as it was. A stations.json or a
             profile.json it cannot write fails nothing: the open goes on, and the next open
             does it again. Then it gives the folders, the snapshots of the files as they are
             after these and the CountryFile in use (ProfileHolding::opened).
             In its folder the profile writes profile.json, memory.json, a temporary file
             beside one of them while it writes it, and .profile.lock, it copies a memory.json
             that cannot be used (step 11), and it deletes the older files CL-005-17 names;
             every other file of the folder it leaves as it is. A StationRun has one profile,
             and a profile shares no file, no lock and nothing it holds with another profile but
             the shack's folder (CL-005-07); of another profile's folder it reads only whether
             its profile.json contains the profileId of its entry. */
        require 'CL-005-17' { in :>> profile = profile; }
        @DiffersFromSource {
            what = "WSJT-X at the behaviour baseline keeps one lock file in the temporary "
                + "folder, named by the application and its rig name, and offers to "
                + "remove a lock that is left behind; the profile locks its folder and "
                + "its identity, and a lock left behind needs no removal, since up to six "
                + "stations run on one PC, each from a profile folder of its own, and a "
                + "station that ended, however it ended, can be started again "
                + "(WstxRequirements::'FR-022'), without a window of its own in which to ask "
                + "(WstxRequirements::'FR-019').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def ProfileHolding {
        doc /* Whether the profile is open for this StationRun. ready is the profile's
             readiness on context and on countryFile. An event with no transition for it
             leaves the state as it is. In open no OpenRequest and no CreateRequest arrives:
             the supervisor gives one OpenRequest, once, at station start, and a creation is a
             StationRun of its own (WstxStartup::'CL-005-09'). In closed no other command
             arrives, since the supervisor gives the station's commands only after
             ProfileFolder (WstxStartup::'CL-005-09'). No transition leaves open: the locks
             end with the process, whatever ends it, and nothing is sent then. A creation
             leaves it closed, and the StationRun ends after it.
             The outside services have no standing connection: each query has a connection
             of its own that closes after the answer, so the status of a connection is the
             outcome of its query, given in the answer to the command (SaveFailed
             downloadFailed). */
        ref part profile : ProfileService;
        attribute ready : Boolean { doc /* True exactly in open. */ }
        attribute openAllowed : Boolean := false {
            doc /* True when no step of CL-005-01 ends the OpenRequest. */ }
        attribute openFails : Boolean := false {
            doc /* True when the step of CL-005-01 that ends the OpenRequest fails it
                 (resourceUnavailable). */ }
        attribute createAllowed : Boolean := false {
            doc /* True when no rule of CL-005-05 ends the CreateRequest. */ }
        attribute createFails : Boolean := false {
            doc /* True when the rule of CL-005-05 that ends the CreateRequest fails it
                 (resourceUnavailable). */ }
        attribute ruleRefuses : Boolean := false {
            doc /* True when a rule of the requirement of the command refuses it; never for a
                 SaveMemory, an UpdateMostWanted, an UpdateCountryFile or a
                 UseShippedContests. */ }
        attribute carryOutFails : Boolean := false {
            doc /* True when a command that no rule refuses cannot be carried out, by the
                 rules of its requirement; never for a SaveMemory (CL-005-06). */ }
        attribute shackChanged : Boolean := false {
            doc /* True from another station's write of shack.json until the profile has read
                 it anew (CL-005-07). */ }
        attribute sharedFileChanged : Boolean := false {
            doc /* True from another station's write of a file that SavedSharedFiles gives
                 until the profile has read it anew (CL-005-07). */ }
        attribute countryFileReplaced : Boolean := false {
            doc /* True when the file read anew puts another CountryFile in use
                 (WstxCountryFile::'CL-055-03'). */ }

        entry; then closed;
        state closed;
        state open;

        transition opened first closed accept OpenRequest via profile.context if openAllowed
            do action {
                send new ProfileReadiness(ready = true) via profile.context;
                send new ProfileFolder() via profile.context;
                send new SavedProfile() via profile.context;
                send new SavedShackSettings() via profile.context;
                send new SavedMemory() via profile.context;
                send new SavedSharedFiles() via profile.context;
                send new ProfileReadiness(ready = true) via profile.countryFile;
                send new CountryFileStatus() via profile.countryFile;
            }
            then open {
            doc /* ProfileReadiness and CountryFileStatus go on every connection of
                 countryFile. */ }
        transition openRefused first closed accept OpenRequest via profile.context
            if not openAllowed and not openFails
            do send new OpenRefused() via profile.context then closed;
        transition openFailed first closed accept OpenRequest via profile.context
            if not openAllowed and openFails
            do send new OpenFailed() via profile.context then closed;
        transition made first closed accept CreateRequest via profile.context
            if createAllowed
            do send new ProfileCreated() via profile.context then closed;
        transition makeRefused first closed accept CreateRequest via profile.context
            if not createAllowed and not createFails
            do send new OpenRefused() via profile.context then closed;
        transition makeFailed first closed accept CreateRequest via profile.context
            if not createAllowed and createFails
            do send new OpenFailed() via profile.context then closed;

        transition profileSaved first open accept SaveProfile via profile.context
            if not ruleRefuses and not carryOutFails
            do send new SavedProfile() via profile.context then open;
        transition shackSaved first open accept SaveShack via profile.context
            if not ruleRefuses and not carryOutFails
            do send new SavedShackSettings() via profile.context then open;
        transition frequenciesReset first open accept ResetFrequencies via profile.context
            if not ruleRefuses and not carryOutFails
            do send new SavedShackSettings() via profile.context then open;
        transition memorySaved first open accept SaveMemory via profile.context
            if not ruleRefuses and not carryOutFails
            do send new SavedMemory() via profile.context then open;
        transition entryCreated first open accept command : CreateEntry via profile.context
            if not ruleRefuses and not carryOutFails
                and command.collection != SettingsCollection::operatingStrategies
                and command.collection != SettingsCollection::wantedList
            do send new SavedShackSettings() via profile.context then open;
        transition sharedEntryCreated first open accept command : CreateEntry via profile.context
            if not ruleRefuses and not carryOutFails
                and (command.collection == SettingsCollection::operatingStrategies
                    or command.collection == SettingsCollection::wantedList)
            do send new SavedSharedFiles() via profile.context then open;
        transition entryUpdated first open accept command : UpdateEntry via profile.context
            if not ruleRefuses and not carryOutFails
                and command.collection != SettingsCollection::operatingStrategies
            do send new SavedShackSettings() via profile.context then open;
        transition sharedEntryUpdated first open accept command : UpdateEntry via profile.context
            if not ruleRefuses and not carryOutFails
                and command.collection == SettingsCollection::operatingStrategies
            do send new SavedSharedFiles() via profile.context then open;
        transition entryDeleted first open accept command : DeleteEntry via profile.context
            if not ruleRefuses and not carryOutFails
                and command.collection != SettingsCollection::operatingStrategies
                and command.collection != SettingsCollection::wantedList
            do send new SavedShackSettings() via profile.context then open;
        transition sharedEntryDeleted first open accept command : DeleteEntry via profile.context
            if not ruleRefuses and not carryOutFails
                and (command.collection == SettingsCollection::operatingStrategies
                    or command.collection == SettingsCollection::wantedList)
            do send new SavedSharedFiles() via profile.context then open;
        transition contestFileReplaced first open accept ReplaceContestFile via profile.context
            if not ruleRefuses and not carryOutFails
            do send new SavedSharedFiles() via profile.context then open;
        transition shippedContestsUsed first open accept UseShippedContests via profile.context
            if not ruleRefuses and not carryOutFails
            do send new SavedSharedFiles() via profile.context then open;
        transition mostWantedFetched first open accept UpdateMostWanted via profile.context
            if not ruleRefuses and not carryOutFails
            do send new SavedSharedFiles() via profile.context then open;
        transition countryFileFetched first open accept UpdateCountryFile via profile.context
            if not ruleRefuses and not carryOutFails
            do action {
                send new SavedSharedFiles() via profile.context;
                send new CountryFileStatus() via profile.countryFile;
            }
            then open {
            doc /* CountryFileStatus goes on every connection of countryFile. */ }
        transition commandRefused first open accept ProfileCommand via profile.context
            if ruleRefuses
            do send new SaveRefused() via profile.context then open;
        transition commandFailed first open accept ProfileCommand via profile.context
            if not ruleRefuses and carryOutFails
            do send new SaveFailed() via profile.context then open;
        transition dxccEntityAnswered first open accept DXCCEntityRequest via profile.countryFile
            do send new DXCCEntityAnswer() via profile.countryFile then open;
        transition nearestAnswered first open
            accept NearestDXCCEntityRequest via profile.countryFile
            do send new NearestDXCCEntityAnswer() via profile.countryFile then open;
        transition shackFollowed first open accept when shackChanged
            do send new SavedShackSettings() via profile.context then open;
        transition sharedFilesFollowed first open
            accept when sharedFileChanged and not countryFileReplaced
            do send new SavedSharedFiles() via profile.context then open;
        transition countryFileFollowed first open
            accept when sharedFileChanged and countryFileReplaced
            do action {
                send new SavedSharedFiles() via profile.context;
                send new CountryFileStatus() via profile.countryFile;
            }
            then open {
            doc /* CountryFileStatus goes on every connection of countryFile. */ }
    }

    verification <'TC-022-003'> 'One station process for a profile' {
        subject profile : ProfileService;
        @CaseLevel { level = 1; }
        in connectionType : ConnectionType default ConnectionType::'standard' {
            ref varies :> profile.config.station.connectionType; }
        in shackNamed : Boolean default false { ref varies :> profile.context.open.shackFolder; }
        in saved : Boolean default true {
            ref memory :> profile.memory;
            ref shack :> profile.shackDocument;
            ref operatingStrategies :> profile.operatingStrategies;
            ref wanted :> profile.wanted; ref mostWanted :> profile.mostWanted;
            ref countryFile :> profile.savedCountryFile; }
        enum def ProfileFileKind {
            enum current;
            enum older { doc /* An OlderProfile, as an older station writes it. */ }
        }
        in profileFile : ProfileFileKind default ProfileFileKind::current {
            ref varies :> profile.config; }
        enum def OperatingStrategiesRead {
            enum current;
            enum builtinName {
                doc /* A saved OperatingStrategy named as a built-in in another letter case, or
                     with a built-in's name and another class or contest. */ }
            enum builtinChanged {
                doc /* A saved OperatingStrategy with exactly a built-in's name, class and
                     contest. */ }
        }
        in operatingStrategiesRead : OperatingStrategiesRead
            default OperatingStrategiesRead::current {
            ref varies :> profile.operatingStrategies; }
        assert constraint readNeedsFile {
            saved or operatingStrategiesRead == OperatingStrategiesRead::current
        }
        enum def UnusableFile {
            doc /* A saved file the open finds that cannot be used. */
            enum none;
            enum memory;
            enum memoryValue { doc /* memory.json with one value of a record outside its rule. */ }
            enum shack;
            enum stations;
            enum operatingStrategies;
            enum wanted;
            enum mostWanted;
            enum contestFile;
            enum countryFile;
        }
        in unusable : UnusableFile default UnusableFile::none {
            ref memoryRead :> profile.memory;
            ref shackRead :> profile.shackDocument;
            ref stationsRead :> profile.stations;
            ref operatingStrategiesFileRead :> profile.operatingStrategies;
            ref wantedRead :> profile.wanted; ref mostWantedRead :> profile.mostWanted;
            ref contestFileRead :> profile.contestFile;
            ref countryFileRead :> profile.savedCountryFile; }
        assert constraint unusableNeedsFile { saved or unusable == UnusableFile::none }
        assert constraint unusableNotRead {
            unusable != UnusableFile::operatingStrategies
                or operatingStrategiesRead == OperatingStrategiesRead::current
        }
        in nameTaken : Boolean default false {
            doc /* True: another station of the shack has the station's name in
                 stations.json. */
            ref varies :> profile.stations; }
        in changedAfter : Boolean default false {
            doc /* True: a change of the file that cannot be used follows the open, so that
                 the file is copied first. */
            ref shackChange :> profile.context.saveShack;
            ref entryChange :> profile.context.create;
            ref memoryChange :> profile.context.saveMemory;
            ref mostWantedChange :> profile.context.updateMostWanted;
            ref contestFileChange :> profile.context.replaceContestFile;
            ref countryFileChange :> profile.context.updateCountryFile; }
        assert constraint changeNeedsUnusable {
            not changedAfter
                or (unusable != UnusableFile::none and unusable != UnusableFile::memoryValue
                    and unusable != UnusableFile::stations)
        }
        objective { verify 'CL-005-01'; }
    }

    requirement <'CL-005-17'> 'The values of an older station taken over' {
        subject profile : ProfileService;
        doc /* At an open whose folder contains files of an older station, the profile MUST take
             the values those files contain into the files of this station and of its shack, so
             that the station starts with them, and delete each older file it has so dealt
             with; of the values the shack's stations share, those of the first older station
             opened are taken.
             It takes them over once every step of CL-005-01 has passed, under the locks of that
             open and before the open gives its snapshots; the snapshots give the files as it
             leaves them, read by the rules of CL-005-01 step 11.
             The files of an older station, each value with its place:
             - profile.json, while it is an OlderProfile: display_name, connection_type,
             endpoint, audio's input_device and output_device, control's mode, endpoint and
             ptt, radio's agc, and native's client_id and rx_antenna as
             ProfileConfig::displayName and connectionType, StationConfig::web, AudioConfig's
             input and output AudioEndpoint, ControlSelection::controlMode, endpoint and ptt,
             RadioConfig::agc and StationConfig::native, with the ControlMode cat the IC-7300
             (WstxRadioControl::IC7300RigModel) as ControlSelection::rigModel, the one radio an
             older station controls by CAT; profile_id as Profile::profileId; configSaved true
             where its revision is above 0; callsign and locator as ShackConfig::callsign and
             ShackConfig::grid; native's radio_address, register_port and discovery_address as
             ShackSettings::flex (WstxFlexControl::FlexShackConfig), each absent where it is
             left out;
             - tx-level.json: its one level as the level of every band of
             WstxStationCommands::Band (TransmitConfig::levels);
             - qso-settings.json: QSOShared::autoSeq and QSOShared::callFirst;
             - receive-diagnostics.json: ReceiveConfig::windowDump;
             - radio-discovery.json and radio-keying-confirmed.json:
             RadioShackConfig::radioDiscovery, true only where radio-keying-confirmed.json contains
             the confirmation and radio-discovery.json, where there is one, contains the switch on;
             - pskr.json: PSKSpotsConfig::enabled and PSKSpotsConfig::'use';
             - udp.json: UDPConfiguration::udpTargets, each UDPTarget as it stands;
             - receive-startup.json: its last receive choice, when it names a band, as
             SupervisorRecords::lastSelection, its OperatingMode and band;
             - audio-endpoint-names.json: the names it contains of the input and the output
             AudioEndpoint of AudioConfig, as AudioRecords::lastNames;
             - strategy.json of schemaVersion 4: the OperatingStrategies of its configuration, in
             their order, as strategy.json of the shack's folder (OperatingStrategiesFile) at
             revision 0, each value under the key of the feature that has it: one that has
             busyPause without it, one without cqQuietPeriods or cqCalls with that of
             WstxStrategies::BuiltinOperatingStrategies::base (autoOperation.cqQuietPeriods,
             autoOperation.cqCalls), a DXCCEntityEntry as it stands; the configuration's
             continent as ShackConfig::continent, absent where it is null; the configuration's
             active, contest, ignoreCalls and sessionIgnoreMinutes are not taken and not
             checked;
             - most_wanted.json and cty.dat, each as it is, as mostWanted.json and cty.dat of
             the shack's folder.
             Nothing else of them is taken: no revision, no 'Monitor off at startup', no
             power_limit_pct and nothing of radio-settings-undo.json. A file that cannot be read
             as the older station wrote it gives nothing and is left as it is. The logbook of
             the folder stays as it is; its QSOs come into the shack's logbook only by an
             UpdateFromFile (WstxLogbook::'CL-010-18').
             A value whose place is profile.json is taken while profile.json is an
             OlderProfile; one whose place is another file, of the folder or of the shack's
             folder, only while that file does not exist; so a later older station's values of
             shack.json, strategy.json, mostWanted.json and cty.dat are not taken. A name
             that another station of the shack has is changed by the open (CL-005-01).
             shack.json is written as a SaveShack writes it, under its lock (CL-005-07),
             strategy.json, mostWanted.json and cty.dat each as profile.json is written, under
             its lock, memory.json as a SaveMemory writes it, and profile.json last, as a save
             writes it, as a Profile with the values taken into it, and only when every other
             file it takes values into is written or exists.
             Once profile.json is written, the profile deletes tx-level.json, qso-settings.json,
             receive-diagnostics.json, radio-discovery.json, pskr.json, udp.json,
             receive-startup.json, radio-keying-confirmed.json, audio-endpoint-names.json and
             radio-settings-undo.json, each one that could be read and of which every value is
             written or not taken by these rules; strategy.json, most_wanted.json, cty.dat and
             every other older file it leaves as it is.
             A file it cannot write fails nothing: the open goes on with the files as they then
             are, what is written stays, what is not written is taken over at the next open,
             and SavedProfile::olderValuesPending is true, which the supervisor shows. */
        @FollowsSource {
            reference = "The files of the station at a866b7eb0: ProfileDocument in "
                + "server/src/profile/profile.rs, STRATEGY_KEYS in "
                + "server/src/operating/strategy.rs, LEVEL_FILE in "
                + "server/src/transmit/radio_level.rs, DISCOVERY_FILE and KEYING_FILE in "
                + "server/src/radioControl/radio_setup.rs";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-022-012'> 'The files of an older station taken over' {
        subject profile : ProfileService;
        @CaseLevel { level = 1; }
        enum def OlderFiles {
            enum settingsFiles {
                doc /* An OlderProfile with the older files of the settings and records beside
                     it, each of which can be read. */ }
            enum profileOnly { doc /* An OlderProfile and no other older file. */ }
            enum txLevel { doc /* With tx-level.json. */ }
            enum strategies { doc /* With strategy.json, most_wanted.json and cty.dat. */ }
            enum strategyKeys {
                doc /* With a strategy.json one of whose OperatingStrategies has busyPause
                     and lacks cqQuietPeriods, and whose configuration has continent. */ }
            enum unreadable {
                doc /* With an older file that cannot be read as the older station wrote
                     it. */ }
        }
        in olderFiles : OlderFiles default OlderFiles::settingsFiles {
            ref varies :> profile.config; ref variesToo :> profile.operatingStrategies; }
        in shackGiven : Boolean default false {
            doc /* True: another older station of the shack was opened before this one, so
                 that shack.json and strategy.json exist. */
            ref varies :> profile.shackDocument; }
        objective { verify 'CL-005-17'; }
    }

    requirement <'CL-005-05'> 'A profile made' {
        subject profile : ProfileService;
        doc /* On a CreateRequest the profile MUST make a new profile in a new folder, of the
             connection through a SoundDevice with no AudioEndpoint and no radio control, or of
             a FlexRadio's native connection with the request's antenna; it ends with
             ProfileCreated, a refusal or a failure, and no station runs
             (ProfileHolding::made).
             The folder is made new and profile.json is written into it, as a save writes
             it, with the values each feature of Profile and of the configurations of
             StationConfig is given in its definition, a new profileId (a UUID of version 4
             in lower case) and no radio. The station has the name ProfileConfig::displayName
             gives; its first open gives it another where a station of the shack has that one
             (CL-005-01).
             A CreateRequest without native makes the connection type standard. One with
             native makes the connection type nativeFlex and a NativeIntent of a new clientId
             (a UUID of version 4 in lower case) with the request's receive antenna. The
             address of the FlexRadio is the shack's (ShackSettings::flex).
             The first of these ends it, and then no folder is made and what exists is left as
             it is: invalidRuntimeConfiguration refuses it (OpenRefused): an antenna outside
             the rules of NativeIntent. resourceUnavailable fails it
             (OpenFailed): the folder exists, also an empty one, its parent does not exist, or
             the file cannot be written.
             An OpenRequest makes no profile. */
        @DiffersFromSource {
            what = "WSJT-X at the behaviour baseline makes its settings at the first "
                + "start and saves further configurations inside one settings file; a "
                + "profile is made by a command of its own, in a folder of its own, since "
                + "each of up to six stations of the shack is started with a profile of its "
                + "own (WstxRequirements::'FR-022') and has no window of its own in which a "
                + "first start could ask for its settings (WstxRequirements::'FR-019').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-022-002'> 'A profile made in a new folder' {
        subject profile : ProfileService;
        @CaseLevel { level = 1; }
        in native : Boolean default false { ref varies :> profile.context.make.native; }
        objective { verify 'CL-005-05'; }
    }

    requirement <'CL-005-02'> 'The station config saved' {
        subject profile : ProfileService;
        doc /* On each SaveProfile the profile MUST take the change only when all its values
             lie within the rules of their parts, write it durably and end with the new
             SavedProfile, or refuse or fail it and keep the station config as it was; the config
             so saved outlasts every stop of the station.
             A SaveProfile without RadioConfig::agc for a managed radio first takes the saved
             AGC, or slow when none is saved. Then the first that applies refuses it, in this
             order (SaveRefused), each value named by its field (SaveRefused::field):
             1. invalidSettings: the first value of StationConfig outside the rule its
             definition gives, in the order of the definitions. For an input and an output
             AudioEndpoint the rule here is AudioConfig's sentence "An id is a text of 1 to 256
             bytes of UTF-8 without a control character". config.radio.agc is named when
             RadioConfig::agc is present and the radio is not managed.
             2. invalidSettings, on a profile of the native connection: an input AudioEndpoint,
             an output AudioEndpoint, a ControlMode other than disabled, a control endpoint, or
             a PTT other than disabled, the first in that order.
             3. notAudioEndpointId: an input AudioEndpoint, then an output AudioEndpoint,
             that is no AudioEndpoint id of its direction by AudioConfig's sentence on the form
             of an input and an output id.
             4. invalidSettings, named config.station.display_name: a name another station of
             the shack has (StationsFile), as stations.json contains it under its lock, which the
             save holds from this step until it is answered.
             A save that none of these refuses and whose file cannot be written fails with
             storageUnavailable (SaveFailed). A save that changes the station's name writes the
             station's entry in stations.json with that name before profile.json, and fails
             with storageUnavailable when it cannot; an entry that a failed save leaves so is
             written anew at the next open (CL-005-01).
             ProfileConfig::connectionType, StationConfig::web and StationConfig::native are
             not taken from a SaveProfile: they stay as profile.json contains them, and step 1
             does not judge them.
             A save that is not refused writes the whole profile.json anew beside it, with
             Profile::configSaved true, makes it durable and puts it in its place in one step;
             only then is it answered, with
             the new SavedProfile. Until then the saved profile is the one before, in the
             file and in every SavedProfile; a save that fails leaves no temporary file
             behind.
             Saves are carried out one after the other, and the later one stands: the
             station config has no revision. profileId is the same after every save. */
        @DiffersFromSource {
            what = "WSJT-X at the behaviour baseline writes all the settings of its "
                + "Settings dialog together when the operator closes it with OK, as a save "
                + "of the Settings drawer does, and the values of its main window, such as "
                + "Auto Seq, when the program closes; the profile saves such a value with "
                + "the whole station config, or the shack's settings (CL-005-07), as soon as "
                + "it is saved (WstxRequirements::'FR-033'), "
                + "since a station has no window of its own whose close could save it "
                + "(WstxRequirements::'FR-019') and ends however it ends "
                + "(WstxRequirements::'FR-022').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-022-001'> 'A save of the station config' {
        subject profile : ProfileService;
        @CaseLevel { level = 1; }
        in fixedChanged : Boolean default false {
            ref connectionType :> profile.context.save.config.station.connectionType;
            ref web :> profile.context.save.config.web;
            ref native :> profile.context.save.config.native; }
        enum def SavedRadio {
            enum managedWithAGC;
            enum managedWithoutAGC;
            enum unmanaged;
        }
        in radio : SavedRadio default SavedRadio::managedWithAGC {
            ref control :> profile.context.save.config.radio.control;
            ref agc :> profile.context.save.config.radio.agc; }
        in nameChanged : Boolean default false {
            ref varies :> profile.context.save.config.station.displayName; }
        objective { verify 'CL-005-02'; }
    }

    requirement <'CL-005-06'> 'The StationMemory saved' {
        subject profile : ProfileService;
        doc /* On each SaveMemory the profile MUST save the records whole and durably and end
             with the SavedMemory of the records it then holds; the records outlast every
             stop of the station, and no menu shows them.
             A SaveMemory is saved whole, written as profile.json is, and answered with the
             new SavedMemory when it is durable. A StationMemory that cannot be saved is answered
             with the SavedMemory of before, and the saved StationMemory stays as it was.
             Saving the StationMemory changes no other file. The profile saves a SaveMemory as it
             comes and checks none of its records: what a record means is its part's, and a
             value outside its rule is, at the next open, as its definition gives it, the other
             values as they stand (CL-005-01 step 11). */
        @BuildStatus { build = ImplementationStatus::target; }
    }

    requirement <'CL-005-07'> 'The shack\'s settings and files' {
        subject profile : ProfileService;
        doc /* The profile MUST save the settings and files the shack's stations share in
             the shack's folder: on each SaveShack it takes the change under the file's lock
             and from its revision and ends with the new SavedShackSettings, a refusal or a
             failure; and from the open until the StationRun ends it gives its station each
             change another station makes to shack.json, strategy.json, wanted.json,
             mostWanted.json, contests.json or cty.dat (ShackFolder). A SaveShack of its
             station and a change another station makes end alike: its station then has the
             snapshot of the file as it is saved.
             A station changes a file of the shack's folder only while it holds that file's
             lock, for the change alone; a station waits while another holds it. A station
             holds a file's lock for one change only. The system releases a lock when the
             process that holds it ends, whatever ends it, and a lock file left behind locks
             nothing.
             The first of these refuses a SaveShack, in this order (SaveRefused):
             invalidSettings, named by its field (SaveRefused::field): the first value of
             ShackSettings outside the rule its definition gives, in the order shack
             (callsign, grid, continent, cqWords), pskSpots, udp, qso, frequencies, transmit,
             radio, flex, log, cabrilloHeader, each by the order of its definition's features.
             revisionConflict: expectedRevision is not the revision of
             shack.json. A SaveShack that none of these refuses and whose file cannot be
             written fails with storageUnavailable (SaveFailed).
             The revision of a shared file is compared with the file as it is, read under its
             lock when the command is carried out. When it differs, the SaveRefused
             revisionConflict carries the snapshot of that file as it is now, and the station
             can make its change again from it.
             A SaveShack that is not refused writes shack.json with the new settings and the
             revision one higher, as profile.json is written, under the file's lock, and is
             answered with the new SavedShackSettings.
             When another station has changed one of these files, the profile reads it anew
             by the rules of WstxProfileDocument::'CL-005-01' step 11 and gives its snapshot
             (SavedShackSettings, SavedSharedFiles; for cty.dat also CountryFileStatus,
             WstxCountryFile::'CL-055-03') within ShackFolder::followMaxSeconds of the end of
             that station's write; a PC that cannot keep up gives it later, with the file as
             it then is. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def ShackFolder {
        doc /* The folder the shack's stations share. It contains shack.json (ShackDocument),
             stations.json (StationsFile), strategy.json (OperatingStrategiesFile), wanted.json
             (WantedFile), mostWanted.json (MostWantedFile), contests.json (ContestsFile) and
             cty.dat (SavedCountryFile), the copies of these that could not be used
             ('CL-005-01' step 11), and the files the functions of the stations save
             there by themselves: the logbook (the log's). */
        attribute followMaxSeconds : Integer = 1 {
            doc /* The longest from the end of another station's write of a file of the
                 folder to the snapshot of it that the profile gives (CL-005-07). */ }
    }

    verification <'TC-022-011'> 'The shack\'s settings shared by its stations' {
        subject profile : ProfileService;
        @CaseLevel { level = 1; }
        enum def ShackChange {
            enum ownSave;
            enum otherShack;
            enum otherSharedFile {
                doc /* Another station's change of strategy.json, wanted.json, mostWanted.json
                     or contests.json, which the profile gives alike (SavedSharedFiles). */ }
            enum otherCountryFile { doc /* Needs a cty.dat another station of the shack saved. */ }
        }
        in change : ShackChange default ShackChange::ownSave {
            ref saveShack :> profile.context.saveShack;
            ref shackDocument :> profile.shackDocument;
            ref operatingStrategies :> profile.operatingStrategies;
            ref wanted :> profile.wanted; ref mostWanted :> profile.mostWanted;
            ref contestFile :> profile.contestFile;
            ref countryFile :> profile.savedCountryFile; }
        in lockHeld : Boolean default false { ref varies :> profile.context.saveShack; }
        objective { verify 'CL-005-07'; }
    }
}
