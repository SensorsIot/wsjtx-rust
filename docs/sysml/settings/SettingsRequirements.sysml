package WstxSettingsRequirements {
    doc /* The rules of the shack's settings and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;

    requirement <'CL-216-01'> 'A built-in changed in place and set back' {
        subject settings : WstxSettings::ShackSettings;
        doc /* When the operator changes a built-in operating strategy, or asks for its Factory
             reset and confirms it, the settings MUST hold that built-in with the values he gave
             it, or again with the values it ships with, saved with the shack's settings, so that
             it is the same after every halt and at every station of the shack.
             Default (BuiltinOperatingStrategies::defaultName) is a built-in like the others. A
             built-in keeps its name and is never deleted: operatingStrategies holds every
             built-in, Default first, in their order, changed or not, and after them the
             operator's own.
             A changed built-in is saved as the operator saves a strategy of his own (CreateEntry or
             UpdateEntry, 'CL-039-01'): a saved strategy with exactly a built-in's name is that
             built-in's values, stands in its place, is selected by that name, and is no strategy of
             its own. Its Factory reset takes the saved values away (DeleteEntry); the UI gives it
             only with the operator's confirmation, and without the confirmation nothing changes. A
             built-in without saved values has the values it ships with
             (builtinOperatingStrategies).
             The keys of a contest (Contest::rankingKeys, autoKeys and operatorAlertSound) are
             changed in place and set back in the same way: the settings keep the changed keys by
             the contest's id (SaveShack, 'CL-005-02'), and a contest without them has the keys it
             ships with (contestTable).
             A change of a built-in's values or of a contest's keys, and its Factory reset, leave
             every station's selection as it is ('CL-063-03'); ranking and Auto read the new
             values over settingsPort at once.
             A strategy the operator created has no shipped values and no Factory reset. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-216-001'> 'A built-in changed, and set back by its Factory reset' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def BuiltinChange { enum valuesChanged; enum factoryReset; }
        enum def ChangedThing { enum builtinStrategy; enum contestKeys; }
        in builtinChange : BuiltinChange default BuiltinChange::valuesChanged {
            ref :> settings.settingsPort.updateEntry; ref :> settings.settingsPort.deleteEntry;
            ref :> settings.settingsPort.saveShack; ref :> settings.operatingStrategies; }
        in changedThing : ChangedThing default ChangedThing::builtinStrategy {
            ref :> settings.operatingStrategies; ref :> settings.contests; }
        in selectedAtAStation : Boolean default false {
            ref :> settings.settingsPort.operatingStrategies; }
        objective { verify 'CL-216-01'; }
    }

    requirement <'CL-098-02'> 'The contests from the contest file' {
        subject settings : WstxSettings::ShackSettings;
        doc /* The settings MUST hold the contests of one contest file in use, the one the
             shack ships or one the operator has put in its place (contests, contestTable).
             A contest file is a list of Contests, each with the facts of its official rules in
             the form of Contest, in the order in which they are offered; no two have one id, nor
             one name letter case aside (Contest::name). The one the shack ships holds the
             contests of contestTable.
             A contest file the operator puts in place of the one in use is taken as 'CL-005-18'
             says, unless 'CL-119-09' refuses it. A return to the shipped file, and a saved
             contest file that cannot be used, change the file in use also while a contest is
             selected. While the
             operator has put no file in place of the shipped one, or the one he put cannot be
             used, the shipped file is in use.
             A change of the file in use applies at once: contests holds its contests, each with
             the keys the settings keep for its id, else with the keys it ships with (CL-216-01).
             When a new file in use lacks the selected contest of a station, that station's
             selection ends with contestLeftOut ('CL-063-03').
             The keys the operator gave a contest are kept by its id while the file in use lacks
             the contest, and are that contest's again once a file in use holds it.
             Ranking reads every contest of the file in use, by which it counts and ranks under a
             contest and judges a contest's own CQ word ('CL-063-09', 'CL-063-04', 'CL-039-03');
             the station takes the selected contest's contestSpecialActivity ('CL-024-06'); Auto
             reads the selected contest's autoKeys ('CL-039-22').
             The settings give every contest of the file in use, in the file's order, to each
             station's controls (contests via settingsPort), with no time of a contest
             ('CL-063-03'). Every contest is offered to every station,
             whatever its place or the class of its entry. The offer follows every change of the
             contests. */
        require 'CL-216-01' { in :>> settings = settings; }
        require 'CL-005-18' { in :>> settings = settings; }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-098-021'> 'The contests of the contest file in use' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def FileInUse { enum shipped; enum operatorsFile; }
        enum def FileChange {
            enum fileKept; enum changedKeepsContest; enum leavesOutSelectedContest;
            enum leavesOutContestWithChangedKeys;
        }
        in fileInUse : FileInUse default FileInUse::shipped {
            ref :> settings.contests; }
        in fileChange : FileChange default FileChange::fileKept {
            ref :> settings.settingsPort.replaceContestFile;
            ref :> settings.settingsPort.useShippedContests; ref :> settings.contests;
            ref :> settings.contestInForce; }
        objective { verify 'CL-098-02'; }
    }

    requirement <'CL-005-01'> 'The settings of one run of the shack' {
        subject settings : WstxSettings::ShackSettings;
        doc /* At the shack's start the settings MUST take what they kept at the end of the last
             run (the settings, the saved operating strategies, the wanted list, the most-wanted
             list, the contest file, the country file, each station's StationRecord and what the
             parts asked them to keep) from the settingsDirectory, and name what they could not
             use (unusableSaved, renamedStrategies).
             One shack runs on a PC ('CL-005-09'), so one run holds the settings at a time.
             The settingsDirectory is the directory a small file in the program's directory
             names, and the program's directory while there is no such file. Settings that the
             directory does not hold count as never kept.
             A part that was never kept is as its definition gives it: each setting with WSJT-X's
             value at its first start, shackId drawn at random, no saved operating strategy, an
             empty wanted list, no most-wanted list, the shipped contest file and the bundled
             country file. A kept part that cannot be used counts as never kept, and unusableSaved
             names it, which the ShackUI shows; it is left as it is until its next change. That
             change first keeps the part that could not be used aside under another name, never read
             again and never deleted, then keeps the change in its place; a change whose keeping
             aside fails fails as one that cannot be kept ('CL-005-02').
             The saved operating strategies are read so: one with exactly a built-in's name is
             that built-in changed ('CL-216-01'); one whose name is a built-in's in another
             letter case is read under that name, a blank and "copy", else "copy 2", "copy 3" and
             so on, the first that is neither a built-in's nor another saved one, cut to
             strategyLimits::nameMax characters, and renamedStrategies gives its saved and its
             read name until the next change of the strategies. They are taken when, read so,
             they are at most strategyLimits::operatingStrategiesMax of the operator's own, each
             within the rules of OperatingStrategy and each name once without regard to letter
             case; else none is taken, and unusableSaved names them.
             A wanted list, a most-wanted list, a contest file or a country file not of its form
             counts as never kept ('CL-039-01', 'CL-039-30', 'CL-005-18', 'CL-055-03').
             qsoComment is taken only while retainQSOComment is on; else it is absent, as WSJT-X's
             Log QSO window keeps its comment only while Retain is on. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/logqso.cpp, LogComments kept "
                + "and restored only while SaveComments is on";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-022-003'> 'One run of the shack for its settings' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def StrategiesRead { enum asSaved; enum builtinOtherCase; enum builtinChanged; }
        enum def UnusablePart {
            enum noPart; enum shackSettings; enum operatingStrategies; enum wantedList;
            enum mostWantedList; enum contestFile; enum countryFile;
        }
        in kept : Boolean default true { ref :> settings.revision; }
        in strategiesRead : StrategiesRead default StrategiesRead::asSaved {
            ref :> settings.operatingStrategies; ref :> settings.renamedStrategies; }
        in unusablePart : UnusablePart default UnusablePart::noPart {
            ref :> settings.unusableSaved; }
        in changedAfter : Boolean default false { ref :> settings.settingsPort.saveShack; }
        in commentRetained : Boolean default false {
            ref :> settings.retainQSOComment; ref :> settings.qsoComment; }
        in directoryNamed : Boolean default false { ref :> settings.settingsDirectory; }
        in stationRecordKept : Boolean default false { ref :> settings.stationRecords; }
        objective { verify 'CL-005-01'; }
    }

    requirement <'CL-005-17'> 'The values of an older version taken over' {
        subject settings : WstxSettings::ShackSettings;
        doc /* At the shack's start, while the settingsDirectory holds no settings of the shack
             and holds the files of a station of an older version of the program, the settings
             MUST take the values of those files that the shack has into the settings and into
             station A's StationRecord, keep them before any part reads them, and then delete
             each older file they have so dealt with.
             The files of an older version are its station's profile.json, in the form that
             version wrote, and the files beside it. Each value with its place:
             - profile.json: callsign and locator as callsign and gridLocator; audio's
             input_device and output_device as inputAudioEndpoint and outputAudioEndpoint; with
             control's mode cat the IC-7300 of radioList as radio, the one radio an older station
             controls by CAT; native's radio_address, register_port and discovery_address as
             flexRadioAddress, flexRegisterPort and flexDiscoveryAddress, each absent where it is
             left out; endpoint as webBind;
             - tx-level.json: its one level as keptCommonTxLevel, the audio drive of every band;
             - qso-settings.json: callFirst;
             - pskr.json: enabled and use as pskSpotsRead and pskSpotsUsed;
             - udp.json: udpTargets, each UDPTarget as it stands;
             - receive-startup.json: its last receive choice, when it names a band, as the band
             and the OperatingMode of station A's StationRecord;
             - audio-endpoint-names.json: the names of the input and the output AudioEndpoint as
             audioLastNames;
             - strategy.json of schemaVersion 4: the OperatingStrategies of its configuration, in
             their order, as the operator's own operating strategies, read as 'CL-005-01' reads
             the saved ones, each value under the key of the feature that has it: one that has
             busyPause without it, one without cqQuietPeriods or cqCalls with that of
             BuiltinOperatingStrategies::base; the configuration's continent as shackContinent,
             absent where it is null; its active, contest, ignoreCalls and sessionIgnoreMinutes
             are not taken;
             - most_wanted.json and cty.dat as mostWantedListInUse and countryFileInUse, each only
             when it is of the form the settings take ('CL-039-30', 'CL-055-03').
             Nothing else of them is taken: not display_name, connection_type, profile_id,
             revision, control's endpoint and ptt, radio's agc, native's client_id and
             rx_antenna, autoSeq, 'Monitor off at startup' or power_limit_pct, and nothing of
             receive-diagnostics.json, radio-discovery.json, radio-keying-confirmed.json and
             radio-settings-undo.json. A file that cannot be read as the older version wrote it
             gives nothing and stays as it is. The logbook of the folder stays as it is; its QSOs
             come into the shack log only by a log import.
             The values taken are kept as one change, as 'CL-005-02' keeps a change; once they
             are kept the settings delete tx-level.json, qso-settings.json,
             receive-diagnostics.json, radio-discovery.json, pskr.json, udp.json,
             receive-startup.json, radio-keying-confirmed.json, audio-endpoint-names.json and
             radio-settings-undo.json, each one that could be read; profile.json, strategy.json,
             most_wanted.json, cty.dat and every other older file stay as they are. A take-over
             that cannot be kept changes and deletes nothing: the settings are as never kept, and
             it is made again at the next start. */
        @FollowsSource {
            reference = "The files of a station of the older version at a866b7eb0: "
                + "ProfileDocument in server/src/profile/profile.rs, STRATEGY_KEYS in "
                + "server/src/operating/strategy.rs, LEVEL_FILE in "
                + "server/src/transmit/radio_level.rs, DISCOVERY_FILE and KEYING_FILE in "
                + "server/src/radioControl/radio_setup.rs";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-022-012'> 'The files of an older version taken over' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def OlderFiles {
            enum settingsFiles; enum profileOnly; enum txLevel; enum strategies;
            enum strategyKeys; enum unreadable;
        }
        in olderFiles : OlderFiles default OlderFiles::settingsFiles {
            ref :> settings.settingsDirectory; ref :> settings.operatingStrategies;
            ref :> settings.stationRecords; }
        in shackSettingsThere : Boolean default false { ref :> settings.revision; }
        in keepFails : Boolean default false { ref :> settings.saving; }
        objective { verify 'CL-005-17'; }
    }

    requirement <'CL-005-02'> 'A change of the settings saved' {
        subject settings : WstxSettings::ShackSettings;
        doc /* When the operator or an agent asks for a change of the settings (SaveShack), the
             settings MUST take it only when every value lies within its rule, keep it from one
             run of the shack to the next, and answer it with the settings as they now are, or
             refuse or fail it and keep the settings as they were (SettingsTaken,
             SettingsRefused, SettingsFailed).
             The first that applies refuses it, in this order, and the order counts: a change of a
             value while something that uses it runs (autoOnAtStations, qsoActiveAtStations,
             stationsRunning), as 'CL-119-09' refuses it and names what runs; invalidSettings, named
             by its value (SettingsRefused::field): the first value outside the rule its definition
             gives, in the order of the values of ShackSettings; revisionConflict ('CL-005-07').
             Every two neighbouring reasons can both apply, and the first decides.
             The values of the stations' whole run are radio, flexRadioAddress,
             flexDiscoveryAddress, flexRegisterPort and guiClient: while the stations run, a
             change of one of them is refused by 'CL-119-09'. A part's own request passes it
             ('CL-005-07'). shackId is no value of a SaveShack: a change that names it is
             invalidSettings.
             A change that none refuses and that cannot be kept fails with storageUnavailable
             and changes nothing.
             A change that is not refused is kept whole, durably and in one step, and only then
             answered; until then the kept settings are those before, and a run that ends during
             the change finds them as they were or as the change leaves them. Changes are taken
             one after the other. From a request until it is kept, refused or failed, saving is
             true; the shack waits for it at its end ('CL-005-09').
             A change of settingsDirectory is kept in the small file in the program's directory
             and takes effect at the next start of the program (CL-005-01), also while the
             stations run; where the new directory holds no settings, the settings as they are
             are written there in the same step. Until the next start the settings stay where
             they are kept.
             The rules of the values that concern the radio and the stations: sliceCount from 1
             to the slices the radio offers as the radio controller gives it (slicesOffered,
             'CL-044-15'); radio absent or one of the radios of the list; stationRecords and
             stationUIPlaces each at most one for a letter, A to F; stationUIShown absent or a
             letter, A to F.
             The rules of the values the records of the shack log take: callsign empty, or 3 to
             12 characters of A to Z, 0 to 9 and "/" with at least one letter and one digit;
             gridLocator empty, or a Maidenhead locator of 4, 6 or 8 characters, two letters A
             to R, two digits, two letters A to X, two digits, in capitals; operatorCallsign
             absent, or 3 to 13 characters of A to Z, 0 to 9 and "/" with at least one digit;
             qsoComment absent, or one line of 1 to LogLimits::fieldCharactersMax printable
             ASCII characters without "<" and ">". */
        @DiffersFromSource {
            what = "WSJT-X keeps the values of its Settings dialog when OK closes it and those of "
                + "its main window when the program closes; the settings keep each change at "
                + "once, since the shack may end however it ends ('CL-005-02').";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-022-001'> 'A change of the settings' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def ChangeValues { enum allWithin; enum oneOutside; enum severalOutside; }
        enum def ChangedWhile { enum nothingRuns; enum aUserRuns; enum stationsRun; }
        enum def ChangedValue { enum shackValue; enum ofStationsRun; enum directory; }
        enum def RequestFrom { enum operatorOrAgent; enum partOwn; }
        in changeValues : ChangeValues default ChangeValues::allWithin {
            ref :> settings.settingsPort.saveShack; ref :> settings.slicesOffered; }
        in keepFails : Boolean default false {
            ref :> settings.revision; ref :> settings.saving; }
        in changedWhile : ChangedWhile default ChangedWhile::nothingRuns {
            ref :> settings.autoOnAtStations; ref :> settings.qsoActiveAtStations;
            ref :> settings.stationsRunning; ref :> settings.settingsPort.settingsRefused; }
        in changedValue : ChangedValue default ChangedValue::shackValue {
            ref :> settings.radio; ref :> settings.flexRadioAddress;
            ref :> settings.settingsDirectory; ref :> settings.sliceCount; }
        in requestFrom : RequestFrom default RequestFrom::operatorOrAgent {
            ref :> settings.settingsPort.saveShack; }
        in directoryHoldsSettings : Boolean default false { ref :> settings.settingsDirectory; }
        assert constraint holdsNeedsDirectory {
            not directoryHoldsSettings or changedValue == ChangedValue::directory }
        objective { verify 'CL-005-02'; }
    }

    requirement <'CL-005-07'> 'The shack\'s settings shared by its stations' {
        subject settings : WstxSettings::ShackSettings;
        doc /* The settings MUST be the one owner of every setting of the shack: every part reads
             a setting over its connection to the settings as they hold it at that moment, a
             change taken counts for every station of the shack at once, and no part keeps a
             copy (revision).
             revision counts the changes taken: 0 while the settings were never kept, one higher
             with each change, kept with them. A change the operator or an agent asks for carries
             the revision it was made from (SaveShack::expectedRevision); when that differs from
             revision the change is refused with revisionConflict; the settings as they now are
             stand on settingsPort, from which the change can be asked again.
             A part's own request (the levels and output powers the transmitter twin asks the
             settings to keep, a station's update of its StationRecord, the radio the radio
             controller found while none is named and the slice count it lowers at the
             operator's no ('CL-044-15', 'CL-008-04'), ranking's WantedWorked) names only what it
             changes, carries no revision, passes 'CL-119-09', and counts as one change, a
             station's update of its StationRecord excepted: it counts as none, so that no change
             the operator or an agent asks for is refused for a StationRecord updated meanwhile.
             The members of the operator's operating strategies and of the wanted list are
             counted alike, each collection by its own revision (strategiesRevision,
             wantedListRevision, 'CL-039-01'); the working frequencies count with the settings.
             */
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-022-011'> 'The shack\'s settings read and changed by its stations' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def SettingsChange {
            enum askedChange; enum otherRevision; enum partRequest; enum recordUpdatedMeanwhile;
        }
        enum def ReadAt { enum askingStation; enum otherStation; }
        in change : SettingsChange default SettingsChange::askedChange {
            ref :> settings.settingsPort.saveShack; ref :> settings.revision;
            ref :> settings.stationRecords; }
        in readAt : ReadAt default ReadAt::askingStation {
            ref :> settings.settingsPort.callsign; }
        objective { verify 'CL-005-07'; }
    }

    requirement <'CL-039-01'> 'The collections of settings' {
        subject settings : WstxSettings::ShackSettings;
        doc /* When the operator or an agent creates, changes or deletes a member of a collection
             of settings, or resets the working frequencies (CreateEntry, UpdateEntry,
             DeleteEntry, ResetFrequencies), the settings MUST change that member by its key
             within the rules of its collection, keep the collection from one run of the shack
             to the next and answer with it, or refuse or fail the request and change nothing
             (SettingsCollection).
             The collections: operatingStrategies, keyed by name without regard to letter case,
             each member held to the rules of OperatingStrategy and of its keys, checked in the
             order of their values, at most strategyLimits::operatingStrategiesMax of the
             operator's own, a changed built-in beside them ('CL-216-01'); wantedList, keyed by
             WantedEntry::pattern as written, each entry of the form of WantedEntry, at most
             strategyLimits::wantedListMax,
             added and deleted, never changed; workingFrequencies, keyed by OperatingMode, band
             and dial frequency written as FT8 20m 14074000, each row held to the rules of
             WorkingFrequency; stationRecords, keyed by the station's letter, each record held to
             the rules of StationRecord with its stationLetter the key, at most one for each
             station, updated only by the station itself (UpdateEntry without expectedRevision),
             an update of a letter without a record creating it.
             The first that applies refuses a request, in this order, and the order counts: a
             DeleteEntry, or an UpdateEntry that renames, of an operating strategy a station has
             selected (selectedStrategies), as 'CL-119-09' refuses it (inUse with selection);
             entryUnknown: a DeleteEntry, or an UpdateEntry outside stationRecords, whose key the
             collection lacks;
             collectionFull: a CreateEntry into a collection that has as many members as its
             rules allow; invalidSettings: the member outside its rules, with the
             first value outside (SettingsRefused::field); entryExists: a CreateEntry whose key
             the collection has, or an UpdateEntry whose member's own key is another member's;
             revisionConflict: made from another revision than its collection's ('CL-005-07').
             The first and entryUnknown cannot both apply, since a selected strategy is held;
             entryUnknown and collectionFull cannot both apply, since they belong to different
             requests; every other two neighbouring reasons can, and the first decides.
             A request none refuses and that cannot be kept fails with storageUnavailable.
             A request that is not refused is kept, with its collection's revision one higher, a
             station's update of its record excepted ('CL-005-07'), and only then answered
             (SettingsTaken).
             A ResetFrequencies puts WSJT-X's default working frequencies in their place.
             A created wanted entry takes as addedUTCMs the shack time at which the settings take
             it. A WantedWorked of ranking takes the exact entry it names off the wanted list,
             never a pattern with "*" or "?" ('CL-124-03').
             A member keeps its place; a new one is added at the end. A saved strategy's DXCC
             entities are not checked again when another country file comes into use. */
        require 'CL-216-01' { in :>> settings = settings; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the default working frequencies of "
                + "Configuration.cpp (Reset of the Frequencies tab)";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-039-001'> 'A member of a collection created, changed and deleted' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def EntryRequest {
            enum create; enum update; enum delete; enum reset; enum takenOffAsWorked;
        }
        in request : EntryRequest default EntryRequest::create {
            ref :> settings.settingsPort.createEntry; ref :> settings.settingsPort.updateEntry;
            ref :> settings.settingsPort.deleteEntry;
            ref :> settings.settingsPort.resetFrequencies;
            ref :> settings.settingsPort.wantedWorked; }
        in collection : WstxSettings::SettingsCollection
            default WstxSettings::SettingsCollection::operatingStrategies {
            ref :> settings.settingsPort.createEntry; }
        assert constraint resetOfFrequencies {
            request != EntryRequest::reset
                or collection == WstxSettings::SettingsCollection::workingFrequencies
        }
        assert constraint wantedNotUpdated {
            request != EntryRequest::update
                or collection != WstxSettings::SettingsCollection::wantedList
        }
        assert constraint workedOfWanted {
            request != EntryRequest::takenOffAsWorked
                or collection == WstxSettings::SettingsCollection::wantedList
        }
        assert constraint stationRecordsUpdated {
            collection != WstxSettings::SettingsCollection::stationRecords
                or request == EntryRequest::update
        }
        in memberInUse : Boolean default false {
            ref :> settings.settingsPort.settingsRefused; ref :> settings.selectedStrategies; }
        objective { verify 'CL-039-01'; }
    }

    requirement <'CL-005-18'> 'The contest file kept' {
        subject settings : WstxSettings::ShackSettings;
        doc /* When the operator or an agent puts a contest file in place of the one in use
             (ReplaceContestFile), the settings MUST keep its contests as the shack's contest
             file and answer with it, or refuse or fail it and change nothing; when he asks for
             the shipped contests (UseShippedContests), they MUST put the shack back on the
             contest file it ships and answer, or fail; the contest file kept is kept from one
             run of the shack to the next ('CL-098-02').
             The contests of a ReplaceContestFile are those of his file, in its order. The first
             that applies refuses it, in this order, and the order counts: contestInForce, the
             refusal of 'CL-119-09' for the contest file; invalidSettings, with the first value
             outside its rule (SettingsRefused::field), the contests taken in their order: a
             value of a Contest outside the rule of its definition, or an id, or a name letter
             case aside, that a contest before it has.
             Every two neighbouring reasons can both apply, and the first decides.
             A ReplaceContestFile not refused, and a UseShippedContests, are kept, and only then
             answered; one that cannot be kept fails with storageUnavailable. A
             UseShippedContests is carried out also while a contest is selected and while the
             shipped file is in use. The later of two stands: the contest file has no
             revision. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-022-013'>
        'The contest file replaced or refused, and the shipped one in use again' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def ContestFileRequest { enum replace; enum useShipped; }
        enum def ContestSelectedAt { enum nowhere; enum askingStation; enum otherStation; }
        in request : ContestFileRequest default ContestFileRequest::replace {
            ref :> settings.settingsPort.replaceContestFile;
            ref :> settings.settingsPort.useShippedContests; }
        in contestAt : ContestSelectedAt default ContestSelectedAt::nowhere {
            ref :> settings.contestInForce; ref :> settings.settingsPort.settingsRefused; }
        objective { verify 'CL-005-18'; }
    }

    requirement <'CL-055-03'> 'The country file in use' {
        subject settings : WstxSettings::ShackSettings;
        doc /* The settings MUST hold the country file in use, the one last fetched and kept
             ('CL-055-06'), else the one bundled with the shack, and give it to every reader with
             its status (countryFileInUse, countryFileStatus); every reader finds the DXCC
             entity of a callsign by DXCCEntityOf and the DXCC entity nearest a point by
             NearestDXCCEntity, as this rule gives them.
             Each callsign has one DXCC entity or none, by these steps in this order:
             1. The callsign is taken without white space at its ends, in capitals.
             2. An empty callsign, a callsign with a character outside ASCII, and a callsign
             that ends in /MM or /AM have none.
             3. The effective prefix: while the callsign has a "/" and the text after its last
             "/" is a digit, A, M, P, Q, R, QRP, FD, FF, AM, MM, LH, LT or LGT, that "/" and the
             text after it are taken off. If what is left has a "/", it is split at its first
             "/": the left side is the prefix when it is not longer than the right side, else
             the right side, which may itself hold a "/"; either side may be empty. Without a
             "/" what is left is the prefix.
             4. When the prefix is not the whole callsign and an exact entry is the whole
             callsign, that entry decides.
             5. Otherwise the prefix is shortened from its end one character at a time, from the
             whole prefix down to one character. The first text that is the key of an entry
             decides, if the entry is not exact or the text is the whole callsign; an exact entry
             of a shorter text is passed over.
             6. When no entry decides, an empty prefix among them, the callsign has none.
             7. The DXCC entity is that of the deciding entry, with what that entry says in its
             place for the CQ zone, the ITU zone, the continent and the position; the longitude
             is turned to positive east. When the whole callsign begins with KG4 and has neither
             3 nor 5 characters, it is the first DXCC entity of the file whose primary prefix is
             K, if there is one, still with what the deciding entry says for the zones, the
             continent and the position.
             Each DXCC entity carries its ADIF number by DXCCEntityNumbers.
             The shown name is the name with these replacements, every occurrence, in this
             order: "Islands" by "Is.", "Island" by "Is.", "North " by "N. ", "Northern " by
             "N. ", "South " by "S. ", "East " by "E. ", "Eastern " by "E. ", "West " by "W. ",
             "Western " by "W. ", "Central " by "C. ", " and " by " & ", "Republic" by "Rep.",
             "United States of America" by "U.S.A.", "United States" by "U.S.A.", "Fed. Rep. of "
             by nothing, "French " by "Fr.", "Asiatic" by "AS", "European" by "EU", "African" by
             "AF". A DXCC entity known only to the WAE list is then shown as its DXCC entity by
             these replacements, every occurrence, in this order: "Bear Is." by "Svalbard",
             "Shetland Is." by "Scotland", "AF Italy" by "Italy", "Sicily" by "Italy", "Vienna
             Intl Ctr" by "Austria", "AF Turkey" by "Turkey", "EU Turkey" by "Turkey". The name
             itself stays the file's.
             The nearest DXCC entity is the one whose position, as its entity line gives it, has
             the smallest great-circle distance to the point; of two equally near, the first in
             the file.
             The file in use is the one kept when it reads as a country file, else the bundled
             one; a file the settings take by a fetch is in use for every reader at once.
             countryFileStatus gives where it comes from (bundled or fetched), its version entry
             (VER and eight digits, absent without one), the number and the names of its DXCC
             entities.
             A text reads as a country file when it is of this form; a fetch refuses a text that
             does not with the line these rules name ('CL-055-06').
             The text is read line by line; a line ends at a line feed, and a carriage return
             before it is not part of it. A line with at least seven ":" begins a DXCC entity.
             Its fields, split at ":" and each without white space at its ends, are the name, the
             CQ zone, the ITU zone, the continent, the latitude, the longitude positive west, the
             offset from UTC and the primary prefix; what follows the eighth field is not read.
             The lines after it are its entries, whatever they hold, up to and including the
             first line that ends with ";" once white space at its end is taken off. These
             lines, each without white space at its end, are joined without anything between
             them; the last ";" is taken off, and the text is split at ",". Every other line is
             skipped.
             An entry is taken without white space at its ends. "=" before it makes it an exact
             entry for a whole callsign. Its key ends at the first of "(", "[", "<", "{" and "~".
             An entry with an empty key is skipped, and nothing else of it is read. Each of (n)
             the CQ zone, [n] the ITU zone, <lat/lon> the position (two numbers split at "/", the
             longitude positive west), {XX} the continent and ~n~ an offset from UTC (read and not
             used) is the text after its first opening sign, up to its closing sign or to the end
             of the entry. Keys compare in capitals, and the first entry of a key stands. An exact
             entry of VER and eight digits is the version of the file.
             A DXCC entity whose primary prefix begins with "*" is known only to the WAE list; the
             "*" is not part of the prefix.
             The file is refused, with the line of the DXCC entity's line counted from 1, for: a
             CQ zone not a whole number from 0 to 40, or an ITU zone not from 0 to 90, in the
             entity line or in an entry; a latitude, a longitude or an offset that is not a
             number; a continent that is none of Continent; an empty primary prefix; a shown name
             not 1 to 40 printable ASCII characters; and a text that ends before the entity's
             ";". A latitude and a longitude are taken as written, whatever their value. A file
             without an entity line is refused with line 1. Of several faulty DXCC entities the
             first in the file is named. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: AD1CCty lookup and "
                + "abbreviated_entity_name, Radio effective_prefix, displaytext, and the display "
                + "of DXCC entities with the extra WAE entities off";
        }
        @FollowsSource {
            reference = "AD1C's cty.dat as WSJT-X at 0f7d592 reads it (logbook/AD1CCty.cpp "
                + "load_cty); the format has no version of its own";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-055-001'> 'The country file in use, and the DXCC entity of a callsign' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def CountryFileUse { enum dxccEntityOf; enum nearest; }
        enum def FileChange { enum noChange; enum fetched; }
        in kept : Boolean default false { ref :> settings.countryFileInUse; }
        in lookup : CountryFileUse default CountryFileUse::dxccEntityOf {
            ref :> settings.settingsPort.countryFileInUse; }
        in fileChange : FileChange default FileChange::noChange {
            ref :> settings.settingsPort.updateCountryFile; }
        objective { verify 'CL-055-03'; }
    }

    requirement <'CL-055-06'> 'The country file fetched' {
        subject settings : WstxSettings::ShackSettings;
        doc /* When the operator or an agent asks for it (UpdateCountryFile), the settings MUST
             fetch the newest country file from country-files.com, keep the one they take, and
             answer with it, or refuse or fail the request (SettingsTaken, SettingsRefused,
             SettingsFailed).
             Each request sends one CountryFileQuery (countryFilePort); the settings send none by
             themselves.
             An answer with another status than 200, a redirect among them, fails with
             downloadFailed and the detail "status", a blank and the status (status 404); an
             answer that is not text of UTF-8, a connection that fails, or no answer within
             CountryFileQuery::answerMaxSeconds, with downloadFailed and what failed.
             A text that does not read as a country file ('CL-055-03') fails with
             invalidCountryFile and its line, counted from 1.
             A text that reads is kept and is the country file in use from then on, for every
             reader; one that cannot be kept fails with storageUnavailable. A failed fetch
             leaves the kept file and the file in use as they are. */
        require 'CL-055-03' { in :>> settings = settings; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Download Latest CTY.dat in Settings "
                + "(Configuration on_CTY_download_button_clicked); the downloaded file in place "
                + "of the installed one";
        }
        @DiffersFromSource {
            what = "WSJT-X waits for the download of CTY.dat without a limit; the settings wait "
                + "at most CountryFileQuery::answerMaxSeconds, since they take one request "
                + "after the other and every change of a setting waits behind the fetch "
                + "('CL-055-06').";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-055-009'> 'The country file fetched from country-files.com' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 3; }
        enum def CountryFileAnswer {
            enum readsAsCountryFile; enum otherStatus; enum notUTF8; enum noAnswer;
            enum notACountryFile; enum keepFails;
        }
        in answer : CountryFileAnswer default CountryFileAnswer::readsAsCountryFile {
            ref :> settings.countryFilePort.countryFileDownload;
            ref :> settings.countryFileInUse; }
        objective { verify 'CL-055-06'; }
    }

    requirement <'CL-039-30'> 'The most-wanted list fetched' {
        subject settings : WstxSettings::ShackSettings;
        doc /* When the operator or an agent asks for it (UpdateMostWanted), the settings MUST
             fetch Club Log's most-wanted list, keep the list they take, and answer with it, or
             refuse or fail the request (mostWantedListInUse, SettingsTaken, SettingsRefused,
             SettingsFailed).
             Each request sends one MostWantedQuery (mostWantedListPort); the settings send none
             by themselves.
             A MostWantedDownload of status 200 is taken as a list when it is a JSON object with
             one member for each row, the rank (a whole number from 1, as text) as its name and
             the ADIF number of a DXCC entity (a whole number from 1 to 9999, as text or as a
             number) as its value, at least one row, no number twice. Every other outcome fails
             with downloadFailed and a detail: for another status, a redirect among them,
             "status", a blank and the status (status 404); "the reply is not a Most Wanted list"
             for an answer of status 200 that is no list; for every other failure (a connection
             that fails, no answer within MostWantedQuery::answerMaxSeconds, an answer without a
             status line) a text that names it.
             A list taken is kept with the UTC date of the shack time (shackTimePort) when it was
             taken, YYYY-MM-DD, each number as text, and is the list in use from then on; one
             that cannot be kept fails with storageUnavailable. A failed fetch leaves the kept
             list as it is. A kept list not of this form counts as none ('CL-005-01').
             MostWantedList::unmapped counts the rows whose ADIF number no name of
             DXCCEntityNumbers carries. The ShackUI shows the list with mostWantedAttribution,
             with a list and without one. */
        @FollowsSource {
            reference = "The Club Log service, mostwanted.php with api=1: a JSON object from rank "
                + "to ADIF DXCC number";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-039-055'> 'The most-wanted list fetched from Club Log' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 3; }
        enum def ClubLogAnswer { enum listGiven; enum otherStatus; enum notAList; enum noAnswer; }
        in answer : ClubLogAnswer default ClubLogAnswer::listGiven {
            ref :> settings.mostWantedListPort.mostWantedDownload; }
        objective { verify 'CL-039-30'; }
    }

    requirement <'CL-044-20'> 'The active AudioEndpoints read' {
        subject settings : WstxSettings::ShackSettings;
        doc /* For each list of the AudioEndpoints (CL-044-07) the settings MUST read the active
             AudioEndpoints of the PC, each with its id, its name, its container and its USB
             parent, and open none for it.
             A container or a USB parent that cannot be read is absent, and its AudioEndpoint is
             listed all the same. When the AudioEndpoints cannot be read, also when the id or
             the name of one of them cannot be read, the reading fails. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-044-024'> 'The AudioEndpoints listed, none opened' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 3; }
        in containerPresent : Boolean default true { ref :> settings.audioEndpoints; }
        in usbParentPresent : Boolean default true { ref :> settings.audioEndpoints; }
        objective { verify 'CL-044-20'; }
    }

    requirement <'CL-044-07'> 'The AudioEndpoint list' {
        subject settings : WstxSettings::ShackSettings;
        doc /* At the shack's start and on each ListAudioEndpoints, the settings MUST read the
             AudioEndpoints of the PC (CL-044-20), renew the last known names of the two they
             name (audioLastNames), and give the AudioEndpoints by name (audioEndpoints), each
             told apart from the others and the radio's marked, or why they cannot
             (audioEndpointFailure).
             The inputs and the outputs are its two directions; each rule applies to each by
             itself. An entry's name is the friendly name with each run of blanks made one,
             without blanks at its ends, after an opening bracket or before a closing one. Its
             label is the name; present AudioEndpoints of one direction with the same name each
             get " #n" after it, n from 1 in the byte order of their ids.
             The one AudioEndpoint of a direction at the radio's place (radioPlace) has the
             radio's model, and its label ends with " — " and the model. It is at the radio's
             place when its container and the radio's are both present and equal, or its USB
             parent and the radio's are both present, equal without regard to case, and name no
             root hub (no ROOT_HUB in them, without regard to case). With none or several at the
             place, without a radio's place or without a model, none is the radio's.
             An AudioEndpoint the settings name that is not present is one more entry, last, not
             present, without the radio, with its last known name and the label
             "<name> · not present", or "Unknown device · not present" without a name. The other
             entries stand in the order of the reading. The list has no limit of entries.
             The last known names keep the name of no other AudioEndpoint and are kept anew when
             a renewal changes them, and only then; one such keeping is open at a time.
             The list fails with audioEndpointLimit when an entry has an id or a name that is
             empty or longer than AudioEndpointNaming::maxTextBytes, and with audioUnavailable
             when the reading fails; a failed list renews no name. The radio's place is the
             radio controller's ('CL-044-24'). */
        require 'CL-044-20' { in :>> settings = settings; }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-044-006'> 'The names, labels and remembered names of the AudioEndpoints' {
        subject settings : WstxSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def ListTrigger { enum listAsked; enum shackStart; }
        enum def RadioMatch { enum one; enum notOne; }
        enum def NamedAudioEndpoint { enum present; enum absentNamed; enum absentUnnamed; }
        enum def KeepAt { enum nothingOpen; enum whileKeeping; }
        in trigger : ListTrigger default ListTrigger::listAsked {
            ref :> settings.settingsPort.listAudioEndpoints; }
        in sharedName : Boolean default false { ref :> settings.audioEndpoints; }
        in radio : RadioMatch default RadioMatch::one { ref :> settings.radioPlace; }
        in named : NamedAudioEndpoint default NamedAudioEndpoint::present {
            ref :> settings.inputAudioEndpoint; ref :> settings.audioLastNames; }
        in keepAt : KeepAt default KeepAt::nothingOpen { ref :> settings.saving; }
        assert constraint keepingOnList {
            trigger == ListTrigger::listAsked or keepAt == KeepAt::nothingOpen }
        assert constraint radioOnList {
            trigger == ListTrigger::listAsked or radio == RadioMatch::one }
        objective { verify 'CL-044-07'; }
    }
}
