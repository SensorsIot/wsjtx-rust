package WsjtRustSettingsRequirements {
    doc /* The rules of the shack's settings and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;

    requirement <'CL-216-01'> 'A built-in changed in place and set back' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* When the operator changes a built-in operating strategy, or asks for its Factory
             reset and confirms it, the settings MUST hold that built-in with the values he gave
             it, or again with the values it ships with, saved with the shack's settings, so that
             it is the same after every halt and at every station of the shack.
             Default (BuiltinOperatingStrategies::defaultName) is a built-in like the others. A
             built-in keeps its name and is never deleted: operatingStrategies holds every
             built-in, Default first, in their order, changed or not, and after them the
             operator's own.
             A changed built-in is saved by an UpdateEntry with the built-in's name as its key and
             a member of that name ('CL-039-01'): a saved strategy with exactly a built-in's name is
             that built-in's values, stands in its place, is selected by that name, and is no
             strategy of its own. A CreateEntry with a built-in's name, letter case aside, is
             refused with entryExists, since every built-in is a member of operatingStrategies.
             Its Factory reset is a DeleteEntry of the built-in: it takes the saved values away,
             and the built-in stays in operatingStrategies, so a station's selection of it stays
             and nothing refuses the reset for the selection; a DeleteEntry of a built-in without
             saved values is taken and changes nothing but strategiesRevision, one higher. The UI
             gives the Factory reset only with the operator's confirmation, and without the
             confirmation nothing changes. A built-in without saved values has the values it
             ships with (builtinOperatingStrategies).
             The keys of a contest (ContestKeys) are changed in place and set back in the same way:
             the settings keep the changed keys by the contest's id (contestKeys) from an
             UpdateEntry of contestKeys with the contest's id as its key, and its Factory reset is
             a DeleteEntry of contestKeys, which takes the kept keys away ('CL-039-01'); a contest
             without kept keys has the keys it ships with (contestTable).
             A change of a built-in's values or of a contest's keys, and its Factory reset, leave
             every station's selected strategy ('CL-063-03') and the selected contest
             ('CL-063-10') selected; ranking, Auto and the manual selector read the new values
             over settingsPort at once.
             A strategy the operator created has no shipped values and no Factory reset. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-216-001'> 'A built-in changed, and set back by its Factory reset' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def BuiltinChange { enum valuesChanged; enum factoryReset; }
        enum def ChangedThing { enum builtinStrategy; enum contestKeys; }
        in builtinChange : BuiltinChange default BuiltinChange::valuesChanged {
            ref :> settings.settingsPort.updateEntry; ref :> settings.settingsPort.deleteEntry;
            ref :> settings.operatingStrategies; }
        in changedThing : ChangedThing default ChangedThing::builtinStrategy {
            ref :> settings.operatingStrategies; ref :> settings.contests;
            ref :> settings.contestKeys; }
        enum def ShippedLeaveKeys {
            enum notLooked;
            enum leaveKeysShipped {
                doc /* After the Factory reset every built-in has leaveForCallingStations true,
                       Default leaveCallsHeard 4, and every contest without kept keys
                       leaveForCallingStations true; its run: builtinChange factoryReset. */
            }
        }
        in shippedLeaveKeys : ShippedLeaveKeys default ShippedLeaveKeys::notLooked {
            ref :> settings.builtinOperatingStrategies; ref :> settings.contestTable;
            ref :> settings.operatingStrategies; ref :> settings.contests; }
        enum def ShippedRankingKeys {
            enum notLooked;
            enum rankingKeysShipped {
                doc /* After the Factory reset every built-in has minimumSnrDb -15 and skipWorked
                       true, Default the order cq, distance, snr, and every contest without kept
                       keys neither minimumSnrDb nor skipWorked; its run: builtinChange
                       factoryReset. */
            }
        }
        in shippedRankingKeys : ShippedRankingKeys default ShippedRankingKeys::notLooked {
            ref :> settings.builtinOperatingStrategies; ref :> settings.contestTable;
            ref :> settings.operatingStrategies; ref :> settings.contests; }
        enum def HighlightsLooked {
            enum notLooked;
            enum highlightsShipped {
                doc /* The highlights edited, then the Factory reset: every built-in has those of
                       BuiltinOperatingStrategies::base and every contest without kept keys
                       ContestTable::contestHighlights, each in its order; its run: builtinChange
                       factoryReset. */
            }
        }
        in highlightsLooked : HighlightsLooked default HighlightsLooked::notLooked {
            ref :> settings.builtinOperatingStrategies; ref :> settings.contestTable;
            ref :> settings.operatingStrategies; ref :> settings.contests; }
        objective { verify 'CL-216-01'; }
    }

    requirement <'CL-098-02'> 'The contests from the ContestFile' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* The settings MUST hold the contests of one ContestFile in use, the one the
             shack ships or one the operator has put in its place (contests, contestTable).
             Each Contest of a ContestFile has the facts of its official rules in the form of
             Contest; no two have one id, nor one name letter case aside (Contest::name).
             The shipped file is the one of the program that runs and holds the contests of
             contestTable. It is never kept: only a file the operator put in its place is. While
             no file of his is kept, or the one kept cannot be used, the shipped file is in use,
             so after an update of the program the one of the new program. A file he put in place
             stays his also when its contests are those of the shipped file, and stays in use
             after an update.
             A ContestFile the operator puts in place of the one in use, and his request for the
             shipped one, are taken as 'CL-005-18' says, unless 'CL-119-09' refuses them.
             A change of the file in use applies at once: contests holds its contests, each with
             the keys the settings keep for its id (contestKeys), else with the keys it ships with
             ('CL-216-01').
             A file in use that lacks the contest selected for the shack ends its selection, at
             the shack's start only ('CL-063-10').
             The keys the operator gave a contest are kept by its id while the file in use lacks
             the contest, and are that contest's again once a file in use holds it.
             Ranking reads every contest of the file in use, by which it counts and ranks under a
             contest and judges a contest's own CQ word ('CL-063-09', 'CL-063-04', 'CL-039-03');
             each station takes the selected contest's contestSpecialActivity ('CL-024-06'), and
             its Auto reads that contest's autoKeys ('CL-039-22').
             The settings give every contest of the file in use, in the file's order, to each
             station's controls (contests via settingsPort), with no time of a contest. Every
             contest is offered at every station, whatever its place or the class of its entry.
             The offer follows every change of the contests. */
        require 'CL-216-01' { in :>> settings = settings; }
        require 'CL-005-18' { in :>> settings = settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-098-021'> 'The contests of the ContestFile in use' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def FileInUse {
            doc /* The ContestFile in use when contests is read. */
            enum shipped; enum operatorsFile;
        }
        enum def FileChange {
            enum fileKept;
            enum leavesOutContestWithChangedKeys {
                doc /* A contest's keys changed, then a ContestFile in use without that contest,
                       then a ContestFile in use that holds it again. */
            }
        }
        in fileInUse : FileInUse default FileInUse::shipped {
            ref :> settings.contests; }
        in fileChange : FileChange default FileChange::fileKept {
            ref :> settings.settingsPort.updateEntry;
            ref :> settings.settingsPort.replaceContestFile;
            ref :> settings.settingsPort.useShippedContests; ref :> settings.contests; }
        objective { verify 'CL-098-02'; }
    }

    requirement <'CL-063-10'> 'The contest selected for the shack' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* When the operator or an agent asks for it (SelectContest over settingsUI), the
             settings MUST select one contest of the ContestFile in use for the shack and all its
             stations at once, with the moment of the selection, or end the selected one, keep
             that from one run of the shack to the next and answer, or refuse or fail the request
             and change nothing (selectedContest, contestSelectedAt).
             At most one contest is selected for the shack. While one is, every station works by
             it; once it ends, each works by its own operating strategy again ('CL-063-03'). When
             a contest runs is the operator's to know: he selects it when he works it, and ends it
             or selects another when he is done.
             The first that applies decides, in this order, and the order counts: the refusal
             inUse with auto while Auto is on at any station (autoOnAtStations, 'CL-119-09'); the
             refusal entryUnknown for a contestId that no contest of contests has; the failure
             storageUnavailable where the request cannot be kept, as in every run with a missing
             directory ('CL-005-01'), or settingsNotCreated while settingsQuestion is not none
             ('CL-005-24'). Every two neighbouring reasons can both apply.
             A request none of these meets is taken. One that names the contest already selected,
             or names none while none is selected, changes nothing. A contest selected by one gets
             as its contestSelectedAt the shack time at which the settings take the request
             (shackTimePort), to the second, also when it was selected before, so that its count,
             its Cabrillo file and the contest serial begin anew ('CL-063-09', 'CL-010-21',
             'CL-085-03'); selectionEnd is absent from then. The request carries no revision and
             leaves revision as it is ('CL-005-07').
             Without a request the selection ends only at the shack's start, when the ContestFile
             then in use lacks the contest kept. No contest is selected then, and
             selectionEnd is contestLeftOut. That end is kept as one asked for is; one the settings
             cannot keep at the start holds for the run.
             At the shack's start the settings take up the contest kept, with its moment: this is
             no new selection. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-063-014'> 'The contest of the shack selected, ended and taken up' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def ContestEvent {
            enum selected;
            enum sameAgain {
                doc /* The contest already selected is named again: taken, its moment stays. */
            }
            enum selectedAfterItsEnd {
                doc /* A contest selected, ended and selected later: it has the later moment. */
            }
            enum ended;
            enum leftOutAtStart {
                doc /* The kept ContestFile cannot be used at the start, and the shipped one lacks
                       the contest kept. */
            }
            enum takenUpAtStart;
        }
        enum def SelectAnswer {
            enum taken;
            enum autoAtOtherStation {
                doc /* Refused with inUse and auto, an unknown contestId among them: Auto is on
                       at a station other than the one the request comes from. */
            }
            enum unknownId;
            enum notKept;
        }
        in contestEvent : ContestEvent default ContestEvent::selected {
            ref :> settings.settingsPort.selectContest; ref :> settings.selectedContest;
            ref :> settings.contestSelectedAt; ref :> settings.selectionEnd;
            ref :> settings.unusableSaved;
            ref :> settings.shackTimePort.currentTimeMs; ref :> settings.revision; }
        in answer : SelectAnswer default SelectAnswer::taken {
            ref :> settings.autoOnAtStations; ref :> settings.contests;
            ref :> settings.settingsPort.settingsTaken;
            ref :> settings.settingsPort.settingsRefused;
            ref :> settings.settingsPort.settingsFailed; }
        objective { verify 'CL-063-10'; }
    }

    requirement <'CL-005-01'> 'The settings of one run of the shack' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* At the shack's start the settings MUST take what they kept at the end of the last
             run (the settings, the saved operating strategies, the wanted list, the
             MostWantedList, the ContestFile, the CountryFile, each station's StationRecord and
             what the parts asked them to keep) from the settingsDirectory, and name what they
             could not use (unusableSaved, renamedStrategies).
             One shack runs on a PC ('CL-005-09'), so one run holds the settings at a time.
             The settingsDirectory is the directory a small file in the dataDirectory
             ('CL-005-19') names, and the dataDirectory while there is no such file or it
             cannot be used. SettingsFiles gives the form of the files, when the small file cannot
             be used, and the name of a part kept aside.
             A missing directory is one the small file names at the start and that does not exist or
             cannot be read then. The settings give the directory they took and whether it is
             missing (runDirectory), the same for the whole run.
             Settings that the settingsDirectory does not hold count as never kept, and with a
             missing directory all settings do. Without one each part counts by itself: one whose
             file cannot be read for any other reason than that it is not there is a kept part that
             cannot be used.
             unusableSaved names settingsDirectory when the small file cannot be used, and with a
             missing directory, then settingsDirectory only. Without a small file unusableSaved
             does not name settingsDirectory.
             A part that was never kept is as its definition gives it: each setting with WSJT-X's
             value at its first start, shackId drawn at random, no saved operating strategy, an
             empty wanted list, no MostWantedList, the shipped ContestFile and the bundled
             CountryFile. Where the directory of this run holds no settings at all, the settings
             ask before they write any ('CL-005-24').
             A kept part that cannot be used counts as never kept, whole, but for
             settingsDirectory with a missing directory, whose value stays; unusableSaved names
             the part, which the ShackUI shows, and it is left as it is until its next change.
             That change first keeps the part that could not be used aside under another name,
             never read again and never deleted, then keeps the change in its place, a
             UseShippedContests nothing ('CL-005-18'); a change whose keeping aside fails fails as
             one that cannot be kept ('CL-005-02'). An unusable small file is not kept aside
             (SettingsFiles), but for what 'CL-005-02' says.
             The part shackSettings cannot be used when it cannot be read, is not of its form, or
             holds a value outside the rule of its definition or of 'CL-005-02', but for the two
             rules that hold for a change only: sliceCount at most slicesOffered and a radio of
             radioList. The StationRecords, the kept audio drives, Tune levels and output powers and
             the kept contest keys are values of shackSettings. A shackSettings that cannot be used
             gives every setting of it its value at the first start, and shackId is drawn anew.
             The saved operating strategies are read so: one with exactly a built-in's name is
             that built-in changed ('CL-216-01'); one whose name is a built-in's in another
             letter case is read under that name, a blank and "copy", else "copy 2", "copy 3" and
             so on, the first that is neither a built-in's nor another saved one, and
             renamedStrategies gives its saved and its
             read name until the next change of the strategies. They are taken when, read so,
             they are at most strategyLimits::operatingStrategiesMax of the operator's own, each
             within the rules of OperatingStrategy and each name once without regard to letter
             case; else none is taken, and unusableSaved names them.
             A wanted list, a MostWantedList, a ContestFile or a CountryFile not of its form
             counts as never kept ('CL-039-01', 'CL-039-30', 'CL-005-18', 'CL-055-03').
             In a run with a missing directory, to its end and also once the directory is there
             again, this rule holds: every request that nothing refuses fails with
             storageUnavailable and changes nothing, also one that names the value already held, a
             part's own request and a UseShippedContests among them; what fails a download comes
             first. Excepted are a ListAudioEndpoints, answered as ever, and one change: a
             SaveShack that names settingsDirectory and no other value.
             This change names the missing directory when the written text of its path does,
             without regard to letter case, "/" for "\", several separators in a row for one
             (D:\\radio for D:\radio, but for the two that begin a network path), a closing
             separator, "." and ".."; a change to absent names the dataDirectory, by the
             text of its path. Every other path names another directory, also one inside the
             missing directory and one that leads to the missing directory another way (a link, a
             short name, a mapped drive).
             Where it names the missing directory, it is kept in the small file alone, whatever
             that directory holds and whether it is there or not, and fails, as 'CL-005-02' says,
             only where the small file cannot be written, its copy cannot be kept ('CL-005-21') or
             the record of an unfinished change cannot be read.
             Where it names another directory, 'CL-005-02' holds for it as in any run, but that
             nothing is kept in the directory the settings are in now, the missing one.
             In the missing directory by its own path the settings write, create, rename and
             remove none of their files for the whole run.
             The change taken raises revision as every change does ('CL-005-07'). The raised value
             is kept only where this change writes the settings; otherwise the next start has the
             revision as it finds it kept, 0 where none is. The rest of the run goes on by this
             rule.
             qsoComment is taken only while retainQSOComment is on; else it is absent, as WSJT-X's
             Log QSO window keeps its comment only while Retain is on. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/logqso.cpp, LogComments kept "
                + "and restored only while SaveComments is on";
        }
        @CoderChoice { what = "several separators in a row in a directory's path read as one"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-022-003'> 'One run of the shack for its settings' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def StrategiesRead { enum asSaved; enum builtinOtherCase; enum builtinChanged; }
        enum def UnusablePart {
            enum noPart; enum shackSettings; enum operatingStrategies; enum wantedList;
            enum mostWantedList; enum contestFile; enum countryFile;
            enum settingsDirectory {
                doc /* The small file is there and cannot be used. */
            }
        }
        in kept : Boolean default true { ref :> settings.revision; }
        in strategiesRead : StrategiesRead default StrategiesRead::asSaved {
            ref :> settings.operatingStrategies; ref :> settings.renamedStrategies; }
        in unusablePart : UnusablePart default UnusablePart::noPart {
            ref :> settings.unusableSaved; }
        enum def ChangedAfter {
            enum none;
            enum ofUnusablePart {
                doc /* A change of a part of the settingsDirectory that could not be used at the
                       start: the part kept aside under another name, the change kept in its
                       place, unusableSaved as before; its run: unusablePart shackSettings. */
            }
            enum ofUnusableSmallFile {
                doc /* A change of settingsDirectory after a start with a small file that could not
                       be used: it takes the file's place, nothing kept aside; its run:
                       unusablePart settingsDirectory. */
            }
            enum otherWhileMissing {
                doc /* A change of another value: it fails with storageUnavailable, the missing
                       directory untouched; its run: directoryNamed namedAndMissing. */
            }
            enum sameDirectoryWhileMissing {
                doc /* The missing directory named again: taken, only the small file written; its
                       run: directoryNamed namedAndMissing. */
            }
            enum otherDirectoryWhileMissing {
                doc /* Another directory named by its path: taken, nothing written in the missing
                       one, and the next start uses the new one; its run: directoryNamed
                       namedAndMissing. */
            }
        }
        in changedAfter : ChangedAfter default ChangedAfter::none {
            ref :> settings.settingsPort.saveShack; ref :> settings.unusableSaved; }
        in commentRetained : Boolean default false {
            ref :> settings.retainQSOComment; ref :> settings.qsoComment; }
        enum def DirectoryNamed {
            doc /* The directory the small file names. */
            enum noneNamed;
            enum namedAndThere;
            enum namedAndMissing {
                doc /* The directory does not exist or cannot be read; kept then speaks of what it
                       held before. */
            }
        }
        in directoryNamed : DirectoryNamed default DirectoryNamed::noneNamed {
            ref :> settings.settingsDirectory; ref :> settings.unusableSaved; }
        in stationRecordKept : Boolean default false { ref :> settings.stationRecords; }
        enum def AutoKeysKept {
            enum withLeaveForCallingStations;
            enum withoutLeaveForCallingStations {
                doc /* A kept operating strategy, kept contestKeys and a kept ContestFile whose
                       AutoKeys lack the member leave_for_calling_stations: each part is used, with
                       leaveForCallingStations true. */
            }
        }
        in autoKeysKept : AutoKeysKept default AutoKeysKept::withLeaveForCallingStations {
            ref :> settings.operatingStrategies;
            ref :> settings.contestKeys; ref :> settings.contests; }
        enum def RankingKeysKept {
            enum withMinimumSnrDb;
            enum withoutMinimumSnrDb {
                doc /* A kept operating strategy whose RankingKeys lack the member
                       minimum_snr_db: the part is used, with minimumSnrDb -15; kept contestKeys
                       and a kept ContestFile without it are used without a minimum. */
            }
            enum withoutSkipWorked {
                doc /* A kept operating strategy whose RankingKeys lack the member skip_worked:
                       the part is used, with skipWorked true; kept contestKeys and a kept
                       ContestFile without it are used without one. */
            }
        }
        in rankingKeysKept : RankingKeysKept default RankingKeysKept::withMinimumSnrDb {
            ref :> settings.operatingStrategies;
            ref :> settings.contestKeys; ref :> settings.contests; }
        enum def HighlightsKept {
            enum withHighlights;
            enum withoutHighlights {
                doc /* A kept operating strategy, kept contestKeys and a kept ContestFile that
                       lack the member highlights: each part is used, with the highlights
                       SettingsFiles gives its kind and all its other values. */
            }
            enum emptyHighlights {
                doc /* A kept operating strategy whose member highlights is empty: the part
                       operatingStrategies cannot be used. */
            }
        }
        in highlightsKept : HighlightsKept default HighlightsKept::withHighlights {
            ref :> settings.operatingStrategies;
            ref :> settings.contestKeys; ref :> settings.contests;
            ref :> settings.unusableSaved; }
        enum def UnnamedMembers {
            enum noUnnamedMember;
            enum withUnnamedMembers {
                doc /* The file of shackSettings has the members call_first and repetition_limit,
                       and the RankingKeys of a kept operating strategy, of a StationRecord's
                       selectedStrategy, of kept contestKeys and of a kept ContestFile have
                       calling_stations_first: each part is used, with every other value as it is
                       written; and a ReplaceContestFile whose contests have it is taken alike. */
            }
        }
        in unnamedMembers : UnnamedMembers default UnnamedMembers::noUnnamedMember {
            ref :> settings.operatingStrategies; ref :> settings.stationRecords;
            ref :> settings.contestKeys; ref :> settings.contests; ref :> settings.holdTx;
            ref :> settings.settingsPort.replaceContestFile; }
        assert constraint unusableSmallFileNamesNone {
            unusablePart != UnusablePart::settingsDirectory
                or directoryNamed == DirectoryNamed::noneNamed }
        assert constraint missingDirectoryHoldsNothing {
            directoryNamed != DirectoryNamed::namedAndMissing
                or (unusablePart == UnusablePart::noPart
                    and strategiesRead == StrategiesRead::asSaved
                    and not commentRetained and not stationRecordKept) }
        assert constraint changeOfUnusablePart {
            changedAfter != ChangedAfter::ofUnusablePart
                or (unusablePart != UnusablePart::noPart
                    and unusablePart != UnusablePart::settingsDirectory) }
        assert constraint changeOfUnusableSmallFile {
            changedAfter != ChangedAfter::ofUnusableSmallFile
                or unusablePart == UnusablePart::settingsDirectory }
        assert constraint changeWhileMissing {
            (changedAfter != ChangedAfter::otherWhileMissing
                and changedAfter != ChangedAfter::sameDirectoryWhileMissing
                and changedAfter != ChangedAfter::otherDirectoryWhileMissing)
                or directoryNamed == DirectoryNamed::namedAndMissing }
        objective { verify 'CL-005-01'; }
    }

    requirement <'CL-005-21'> 'Kept settings of every earlier version' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* At the shack's start the settings MUST read every file of theirs that an earlier
             version of the program kept and that can be used, with each value it holds, and keep
             that file unchanged as a copy before they first change it.
             A file is of an earlier version while its form number is lower than the present form
             number (SettingsFiles); a file without one has form 1. This holds for every JSON
             file of the settings, the small file and that of audioLastNames among them. The text
             of the CountryFile is read as country-files.com gives it, whichever version kept it.
             Every value of such a file counts as kept, also one that has another name or form now,
             but for the station location that SettingsFiles passes over while the callsign kept is
             empty; a value the present version does not have is passed over, and one the file lacks
             has what SettingsFiles says of it. Reading writes nothing; the file gets the present
             form with its next change.
             The first change of a file of an earlier version that can be used, its taking away
             among them, keeps the copy in the same step, in the file's directory under the name
             SettingsFiles gives. A copy once kept is never read, overwritten or deleted. Where it
             cannot be kept, the change fails and changes nothing, as one that cannot be kept
             ('CL-005-02'). A change that fails, for whatever reason, leaves no copy; of an
             unfinished one the copy goes only once its file is as it was before the change
             ('CL-005-02').
             The copy is owed only for a file the settings read at this start: a file of
             audioLastNames that stands in a new settingsDirectory without settings, and whose place
             the change of settingsDirectory takes ('CL-005-02'), gets none.
             A file of an earlier version that cannot be converted, a file with a form number above
             the present form number, which is one of a newer version, and a file whose form
             number is no Integer from 1 on cannot be used, as one that is damaged or cannot be
             read. A file that cannot be used at the start, whatever the reason, gets no copy, also
             where it could be read by the time of its next change, and that change needs none to
             succeed: what 'CL-005-01', SettingsFiles and, for audioLastNames, 'CL-044-07' say of
             such a file holds for it. */
        @CoderChoice {
            what = "a file that is owed a copy but is not there at its first change gets none, and "
                + "the change is kept";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-022-014'> 'Kept settings of another version read and changed' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def KeptForm {
            enum present;
            enum earlier {
                doc /* The file of every part, with a value for each it can hold, the station
                       location of the kept callsign among them. This run and that of firstChange
                       are made for each earlier form (SettingsFiles). */
            }
            enum newer {
                doc /* Every file of the settingsDirectory but that of countryFile is of a newer
                       form; the small file is of the present form. */
            }
        }
        enum def ChangeAfter {
            enum 'none';
            enum firstChange {
                doc /* The copy stands beside the file, which has the change in the present form;
                       its run: keptForm earlier. */
            }
            enum secondChange { doc /* No further copy; its run: keptForm earlier. */ }
            enum copyNotKept {
                doc /* The change fails with storageUnavailable and the file is unchanged; its run:
                       keptForm earlier. */
            }
        }
        enum def Conversion {
            enum converted;
            enum notConverted { doc /* its run: keptForm earlier */ }
        }
        enum def StrategyCopy {
            doc /* The other members of the selected_strategy of a StationRecord, beside its
                   name (SettingsFiles). */
            enum withinRules;
            enum outsideRules {
                doc /* One holds a value outside its rule, one a value of another kind, and one is
                       missing: the file is used, the record has the name, and every other value of
                       the file is as kept; its run: keptForm earlier. */
            }
        }
        in keptForm : KeptForm default KeptForm::present {
            ref :> settings.settingsPort; ref :> settings.unusableSaved; }
        in changeAfter : ChangeAfter default ChangeAfter::'none' {
            ref :> settings.settingsPort.saveShack;
            ref :> settings.settingsPort.settingsFailed; }
        in conversion : Conversion default Conversion::converted {
            ref :> settings.unusableSaved; }
        in strategyCopy : StrategyCopy default StrategyCopy::withinRules {
            ref :> settings.stationRecords; }
        assert constraint strategyCopyOfAnEarlierFormOnly {
            strategyCopy == StrategyCopy::withinRules or keptForm == KeptForm::earlier }
        assert constraint copyOfAnEarlierFormOnly {
            (changeAfter != ChangeAfter::copyNotKept and conversion == Conversion::converted)
                or keptForm == KeptForm::earlier }
        assert constraint noCopyOfAnUnusableFile {
            changeAfter == ChangeAfter::'none'
                or (keptForm != KeptForm::newer and conversion == Conversion::converted) }
        objective { verify 'CL-005-21'; }
    }

    requirement <'CL-005-02'> 'A change of the settings saved' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* When the operator, an agent or a part asks for a change of the settings
             (SaveShack, 'CL-005-07'), the settings MUST take it only when every value lies within
             its rule, keep it from one run of the shack to the next, and answer it with the
             settings as they now are, or refuse or fail it and keep the settings as they were
             (SettingsTaken, SettingsRefused, SettingsFailed).
             The values a SaveShack may name are those of the kinds of SettingChange, a value of
             displaySettings by its path (displaySettings.theme); a part's own SaveShack and one
             over settingsUI name only those of their connection's list ('CL-005-07'). A
             SaveShack changes only the values it names; every other value stays as kept.
             The first that applies refuses it, in this order, and the order counts:
             first, a request its connection does not carry ('CL-005-07');
             invalidSettings for the request's own form (SettingsRefused::field), its fields in
             the order of SaveShack's features: expectedRevision, absent on the operator's or an
             agent's SaveShack over shackSettingsUI but a view change; present on a part's own,
             on a view change or on one over settingsUI ('CL-005-07'); changes, empty;
             a change of a value while something that uses it runs (autoOnAtStations,
             qsoActiveAtStations, onAirAtStations, tuneOnAtStations), as 'CL-119-09' refuses it
             and names what runs: of the values the change names that are refused so, the first in
             the order of the values of ShackSettings decides, and of what runs for that value
             the first in the order of WhatRuns names it (SettingsRefused::whatRuns), so a
             callsign changed while Auto is on at one station and a QSO is active at another names
             auto;
             invalidSettings, named by its value (SettingsRefused::field); revisionConflict
             ('CL-005-07').
             Every two neighbouring reasons can both apply, and the first decides.
             invalidSettings by its value is, first, another name the SaveShack may not name, with
             that name as the field: a value of ShackSettings that no SettingChange names
             (displaySettings as a whole, shackId, webBind and webOrigin among them, a derived or
             bound value, a collection with its own requests, mostWantedAttribution), catPlace in
             a SaveShack of the operator or an agent, or an unknown name; then the first name the
             change names twice, in the order of changes, with that name as the field; then the
             first value
             outside the rule its definition gives or this requirement states, of the values the
             change names, in the order of the values of ShackSettings, those of displaySettings
             at its place in the order of DisplaySettings. A value the change does not name is
             not checked.
             The radio settings are radio, flexRadioAddress, flexDiscoveryAddress,
             flexRegisterPort and guiClient: a SaveShack of the operator or an agent that names
             one of them, also with the value it has, is refused by 'CL-119-09' while at any
             station Auto is on, the QSO is active, a transmission is on the air or a Tune is on.
             The radio settings change only when one of them has another value than before; then
             the radio controller connects anew by itself ('CL-008-04'). One named with the value
             it has connects nothing anew once it is taken. A part's own request passes
             'CL-119-09' ('CL-005-07').
             A change taken that gives radio another value than before also makes catPlace
             absent, kept in the same step; radio named with the value it has leaves it. catPlace
             is no radio setting: its change connects nothing anew.
             A change that none refuses and that cannot be kept fails with storageUnavailable
             and changes nothing.
             A change that is not refused is kept whole, durably and in one step, and only then
             answered; until then the kept settings are those before. A change during which the run
             ends is complete, and the next start finds the settings as it leaves them, or it is
             unfinished. A change that fails while one of its files cannot be put back at once is
             unfinished too; any other that fails takes its own new files away and leaves nothing
             of its own aside.
             An unfinished change whose record stands in the dataDirectory ('CL-005-19') counts as
             not made, in its run and at every later start, in each directory in which its files
             stand, also while a file there is held by another program and cannot be put back yet;
             each file is put back as it was before it once a change, or a renewal of
             audioLastNames ('CL-044-07'), can be kept in its place. It ends no start. A file that
             cannot be put back yet fails only a change, or a renewal, that writes or takes away
             that same file; every other one is kept.
             But a file that stands in its place with other content than the change wrote there,
             byte for byte, or where the change wrote none, is not the change's: in every
             directory, and for every file of the settings, it counts as it stands, and putting
             back leaves it as it is. Where the record does not say what the change wrote, the
             file is the change's, unless it stood there before the change and the change has not
             moved it yet: then it counts as it stands. While the file cannot be read, the change
             counts as not made as ever, and nothing removes or overwrites it. Where a file the
             unfinished change names could not be read at the start and proves, once it can be read
             in that run, not to be that change's, the next change of its part first keeps it
             aside, the small file too, as a part that could not be used ('CL-005-01').
             Putting back deletes no content of a SavedPart's file, the small file among them:
             what it takes out of its place, and what stood there before the change where a file
             with yet other content stays, is kept aside under the name SettingsFiles gives. What
             stood there before is not kept aside where its copy of an earlier form is kept
             already ('CL-005-21'). Of audioLastNames nothing is kept aside ('CL-044-07').
             A change of an earlier version whose record is not taken over ('CL-005-20') is unknown
             to the program, and its files count as they stand. With a missing directory 'CL-005-01'
             holds unchanged. A record that can be read and is not of its form names no file.
             While the record is there but cannot be read, nobody can tell which files the change
             touched: the small file counts as it stands, and, without a missing directory, every
             other part, also one that has no file, counts as a kept one whose file cannot be read
             ('CL-005-01'), and so does audioLastNames ('CL-044-07'). Nothing can be kept then, nor
             a part kept aside: each change fails with storageUnavailable. Once the record can be
             read, the unfinished change counts as not made as ever, and a part that has no file
             has nothing to keep aside: its change succeeds without it.
             Changes are taken one after the other, so of two changes of one value, from two places
             or not, the one taken last stands. From a request until it is kept, refused or failed,
             saving is true; the shack waits for it at its end ('CL-005-09').
             A change of settingsDirectory is kept in the small file in the dataDirectory
             and takes effect at the next start of the program ('CL-005-01'). A SaveShack that
             names it is kept whole in one step: the other values it names in the settings where
             they are kept now, the small file, and, where the new directory, for a change to
             absent the dataDirectory, holds no settings (SettingsFiles), the settings as
             they are after this change written there, audioLastNames with them, and a
             ContestFile among them only where the operator's is in use ('CL-098-02'), the
             directory created in that step where it does not exist. All of it is kept, or
             nothing: any error of the PC on the way, such as a directory that cannot be read,
             created or written, fails the change with storageUnavailable, and nothing changes.
             Where the new directory holds settings, nothing is written there, and the next start
             takes those; the other values of this change then stay in the old directory only.
             Until the next start the settings stay where they are kept.
             In a run with a missing directory 'CL-005-01' says which change is taken and what it
             writes, and while settingsQuestion is not none 'CL-005-24' does.
             The rules of the values that concern the radio and the stations: a change of
             sliceCount names one from 1 to the slices the radio offers as the radio controller
             gives it, at most six counted (slicesOffered, 'CL-044-15'), so 1 to 6 for a
             FLEX-6700 of 8 slices; radio absent or one of the radios of radioList in a SaveShack
             of the operator or an agent, of RadioChoice's form in the radio controller's
             ('CL-044-15'), so that a radio found is always named.
             The radios the operator chooses from ('CL-010-32') are radioList
             (ShackSettings::radioList).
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
        @CoderChoice { what = "audioLastNames written to a new settingsDirectory"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-022-001'> 'A change of the settings' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def ChangedValue {
            enum shackValue;
            enum directory;
            enum directoryAndShackValue {
                doc /* A SaveShack naming settingsDirectory and another value. */
            }
        }
        in changedValue : ChangedValue default ChangedValue::shackValue {
            ref :> settings.settingsPort.saveShack; ref :> settings.settingsDirectory; }
        enum def NewDirectory {
            enum withoutSettings;
            enum holdingSettings {
                doc /* The new settingsDirectory already holds settings, and the SaveShack names
                       another value beside it: nothing is written in the new directory, the other
                       value is kept in the old directory only, and the next start takes the
                       settings of the new one; its run: changedValue directoryAndShackValue. */
            }
        }
        in newDirectory : NewDirectory default NewDirectory::withoutSettings {
            ref :> settings.settingsDirectory; }
        assert constraint holdsNeedsDirectory {
            newDirectory == NewDirectory::withoutSettings
                or changedValue == ChangedValue::directory
                or changedValue == ChangedValue::directoryAndShackValue }
        enum def EarlierChange {
            enum noEarlier;
            enum otherValue {
                doc /* The gain set from 50 to 70 at the waterfall, then the theme changed in the
                       settings form and saved: the theme takes effect and the gain stays 70. */
            }
            enum sameValue {
                doc /* One value changed in two places, one after the other: the change taken
                       last stands. */
            }
        }
        in earlierChange : EarlierChange default EarlierChange::noEarlier {
            ref :> settings.settingsPort.saveShack; ref :> settings.displaySettings; }
        assert constraint earlierOfShackValue {
            earlierChange == EarlierChange::noEarlier or changedValue == ChangedValue::shackValue
        }
        enum def ShippedRigs {
            enum serialAndOther {
                doc /* Serial rigs and rigs of another port type, all of different models,
                       registered out of the order of their models: radioList is the fifteen
                       FlexRadio models with their slices, FLEX-6700 with 8, and the serial rigs
                       only, sorted by model, checked whole. */
            }
            enum sameModelTwice {
                doc /* Two serial rigs of one model: the model is listed once. */
            }
            enum serialAndOtherSameModel {
                doc /* A serial and a non-serial rig of one model, the non-serial one registered
                       last: the model is listed once, of kind cat. */
            }
        }
        in shippedRigs : ShippedRigs default ShippedRigs::serialAndOther {
            ref :> settings.hamlibRigs; ref :> settings.radioList;
            ref :> settings.settingsPort.radioList; }
        enum def KeptCatPlace {
            enum notLooked;
            enum otherRadioNamed {
                doc /* catPlace is present and the operator names another radio: the change is
                       taken and catPlace is absent, also after the next start. */
            }
            enum sameRadioNamed {
                doc /* catPlace is present and the operator names the radio it names: catPlace
                       stays. */
            }
            enum namedByOperator {
                doc /* The operator's SaveShack over shackSettingsUI names catPlace: refused with
                       invalidSettings, field catPlace. */
            }
        }
        in keptCatPlace : KeptCatPlace default KeptCatPlace::notLooked {
            ref :> settings.catPlace; ref :> settings.radio;
            ref :> settings.settingsPort.saveShack; }
        objective { verify 'CL-005-02'; }
    }

    requirement <'CL-005-24'> 'New settings only at the operator\'s word' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* When the shack starts and the directory of this run holds no settings, the settings
             MUST ask (settingsQuestion open) and write new settings only at a CreateSettings.
             settingsQuestion is open at the start exactly when runDirectory is not missing and
             that directory holds no settings, as SettingsFiles says, also after a small file that
             cannot be used. At every other start it is none, and stays so for the whole run.
             While it is not none, every part but settingsDirectory has the values of one never
             kept ('CL-005-01'), and the settings write no SavedPart but settingsDirectory, nor
             audioLastNames ('CL-044-07'); putting back the files of an unfinished change
             ('CL-005-02') is no such writing. After a run that ends without an answer the next
             start asks again, unless a CreateSettings was complete ('CL-005-02') or the directory
             of that run holds settings by then.
             questionDirectory tells the operator where his settings were looked for, or will be:
             the directory of this run while settingsQuestion is open, the one the next start uses
             while it is otherDirectoryNamed.
             A CreateSettings answers the question. The first that applies decides, in this order,
             and the order counts: refused, where its connection does not carry it ('CL-005-07');
             while settingsQuestion is none, taken, and it changes nothing, revision neither, but
             in a run with a missing directory it fails as every request there ('CL-005-01');
             while it is otherDirectoryNamed, it fails with settingsNotCreated; where the directory
             of this run holds settings by then (SettingsFiles), it fails with settingsFound,
             overwrites nothing, and the next start takes them; where it cannot be told whether that
             directory holds settings, or the new settings cannot be kept ('CL-005-02'), it fails
             with storageUnavailable. A CreateSettings that fails leaves settingsQuestion as it is.
             settingsFound and storageUnavailable can both apply.
             One that none of these meets keeps the part shackSettings with every value as it is
             then, shackId among them, durably and in one step; settingsQuestion is none from then
             on, revision is 1, and only then is it answered. Every other part stays never kept.
             While settingsQuestion is not none, a SaveShack over shackSettingsUI that names
             settingsDirectory and no other value is taken where 'CL-005-02' does not refuse it.
             It keeps settingsDirectory alone: it writes settings neither in the directory of this
             run nor in the one named, and creates no directory. settingsQuestion is then
             otherDirectoryNamed for the rest of the run, also where the directory named is that of
             this run, and a further such change is taken in the same way. The next start uses the
             directory named last and asks again where that holds no settings. revision rises as
             'CL-005-01' says of a change that does not write the settings.
             Such a SaveShack fails and changes nothing, the first that applies: with
             directoryNotFound where the directory it names, or for absent the dataDirectory, does
             not exist or cannot be read; with storageUnavailable where the change of the small file
             cannot be kept ('CL-005-02'), its taking away for a change to absent among them. Both
             can apply.
             While settingsQuestion is not none, every other request that nothing refuses fails
             with settingsNotCreated and changes nothing, also one that names the value already
             held, a part's own request and a UseShippedContests; what fails a download comes
             first. Excepted is a ListAudioEndpoints, answered as ever.
             A part takes the requests for its own values meanwhile as ever (a SetTxPower): the
             value holds for this run, its keeping fails so, and it is kept once a later request
             of its owner names it ('CL-045-04'). */
        @DiffersFromSource {
            what = "WSJT-X that finds no configuration takes a default name for one and goes on "
                + "with default values, asking nothing (MultiSettings::impl::impl); the settings "
                + "ask first, so that lost settings are seen before anything is transmitted with "
                + "first values ('CL-005-24').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-022-015'> 'A start without settings, asked and answered' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def DirectoryHolds {
            doc /* What the directory of this run holds at the start. */
            enum nothing;
            enum settingsKept { doc /* No question; its run: answer noneGiven. */ }
            enum unusablePartOnly {
                doc /* One part, whose file cannot be used: no question; its run: answer
                       noneGiven. */
            }
            enum nothingWithUnusableSmallFile {
                doc /* The small file cannot be used, and the directory taken without it holds
                       nothing: the question is open. */
            }
            enum audioLastNamesOnly {
                doc /* The file of audioLastNames alone, which is no settings: the question is
                       open. */
            }
            enum nothingWithUnreadableRecord {
                doc /* The directory holds nothing, and the record of an unfinished change cannot be
                       read: no question, and unusableSaved names every part but
                       settingsDirectory; its run: answer noneGiven. */
            }
            enum filesPutAfterUnfinishedCreate {
                doc /* After an unfinished CreateSettings, a file of shackSettings with other
                       content than it wrote, and a wanted list, both put there by the operator: no
                       question, and both are taken; both are still there after a change of another
                       part and the next start; its run: answer noneGiven. */
            }
            enum fileOfUnfinishedCreate {
                doc /* Only the file an unfinished CreateSettings wrote: the question is open. That
                       file is kept aside, and the settings then created are still there after a
                       change of another part and the next start; its run: answer created. */
            }
            enum nothingAfterUnfinishedCreate {
                doc /* Nothing, after an unfinished CreateSettings: the question is open. The files
                       put there are the two of filesPutAfterUnfinishedCreate: both stay, and the
                       next start takes them; its run: answer settingsFoundMeanwhile. */
            }
            enum missing { doc /* No question; its run: answer noneGiven. */ }
        }
        enum def SettingsAnswer {
            enum created;
            enum noneGiven {
                doc /* The run ends without an answer: where it asked, nothing is kept, and the
                       next start asks again. */
            }
            enum createFails { doc /* The settings cannot be kept; the question stays. */ }
            enum createFailsFileLeft {
                doc /* The CreateSettings fails with storageUnavailable while its file cannot be
                       taken away again: the question stays, and once the file can be taken away a
                       further CreateSettings is taken. */
            }
            enum settingsFoundMeanwhile {
                doc /* Settings are copied into the directory while the question stands: the
                       CreateSettings overwrites nothing, and the next start takes them. */
            }
            enum createdTwice {
                doc /* A second CreateSettings is taken; revision stays 1. */
            }
            enum otherDirectory {
                doc /* settingsDirectory alone is kept, and questionDirectory is the directory
                       named; the next start takes its settings. */
            }
            enum otherDirectoryAfterUnfinishedChange {
                doc /* The directory named holds, after an unfinished change of settingsDirectory to
                       it, two files the operator put there: a file of shackSettings with other
                       content than that change wrote, and a file of wantedList with the content it
                       wrote. The next start takes the shackSettings; the wanted list counts as
                       never kept, and putting back keeps its file aside. */
            }
            enum smallFileFails {
                doc /* Another directory is named and settingsDirectory cannot be kept: the change
                       fails with storageUnavailable, and the question stays open. */
            }
            enum directoryWithAnotherValue {
                doc /* A SaveShack of settingsDirectory and another value fails with
                       settingsNotCreated, and nothing is kept. */
            }
            enum otherDirectoryWithoutSettings {
                doc /* Nothing is written in the directory named; the next start asks for it. */
            }
            enum directoryNotFound;
            enum createAfterOtherDirectory {
                doc /* The CreateSettings after the other directory is named fails with
                       settingsNotCreated. */
            }
        }
        enum def OtherRequest {
            doc /* Another request before the answer, while the question is open. */
            enum none;
            enum asked {
                doc /* The operator's: it fails with settingsNotCreated, and nothing is kept. */
            }
            enum partsOwn { doc /* A part's own: as asked. */ }
        }
        in directoryHolds : DirectoryHolds default DirectoryHolds::nothing {
            ref :> settings.settingsQuestion; ref :> settings.questionDirectory;
            ref :> settings.runDirectory; ref :> settings.unusableSaved; }
        in answer : SettingsAnswer default SettingsAnswer::created {
            ref :> settings.questionDirectory;
            ref :> settings.settingsPort.createSettings; ref :> settings.settingsPort.saveShack;
            ref :> settings.settingsPort.settingsTaken;
            ref :> settings.settingsPort.settingsFailed; ref :> settings.revision; }
        in otherRequest : OtherRequest default OtherRequest::none {
            ref :> settings.settingsPort.saveShack; ref :> settings.settingsPort.updateEntry; }
        assert constraint answerNeedsQuestion {
            answer == SettingsAnswer::noneGiven
                or directoryHolds == DirectoryHolds::nothing
                or directoryHolds == DirectoryHolds::nothingWithUnusableSmallFile
                or directoryHolds == DirectoryHolds::audioLastNamesOnly
                or directoryHolds == DirectoryHolds::fileOfUnfinishedCreate
                or directoryHolds == DirectoryHolds::nothingAfterUnfinishedCreate }
        objective { verify 'CL-005-24'; }
    }

    requirement <'CL-005-07'> 'The shack\'s settings shared by its stations' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* The settings MUST be the one owner of every setting of the shack: every part reads
             a setting over its connection to the settings as they hold it at that moment, a
             change taken counts for every station of the shack at once, and no part keeps a
             copy (revision).
             revision counts the changes taken: 0 while the settings were never kept, but for the
             exception ShackSettings::revision gives, one higher with each change, kept with
             them; a view change, a SelectContest, a station's update
             of its StationRecord and the radio controller's SaveShack of catPlace leave it as it
             is (below).
             The connection a request comes over decides who sends it. The operator's and an
             agent's requests are exactly those over settingsUI and shackSettingsUI: an agent
             works through the ShackUI and the StationUIs (AgentLink), so no other connection
             carries them; 'CL-119-09' holds for them.
             Every other connection to settingsPort is a part's own connection, and a request over
             it is a part's own request, only of its connection's list, each naming only these
             values: over radioControllerSettings a SaveShack of radio (the radio found while none
             is named, 'CL-044-15'), of catPlace (where the radio through CAT answered,
             'CL-044-15'), of sliceCount (lowered at the operator's no, 'CL-008-04'), and of
             keptAudioDrives, keptTuneLevels, keptTxPowers and keptCommonAudioDrive (the
             transmitter twin's); over stationSettings a station's UpdateEntry of stationRecords,
             its key checked by 'CL-039-01'; over rankingSettings a WantedWorked; over
             qsoSettings, autoSettings, receiveSettings, bandPictureSettings and
             shackLogSettings none, since they flow one way. A part's own request carries no
             revision, passes 'CL-119-09', and counts as one change of the settings, but for
             three: a station's update of its StationRecord and the radio controller's SaveShack
             of catPlace count as none, so that no change the operator or an agent asks for is
             refused for a StationRecord updated or a radio found meanwhile;
             ranking's WantedWorked counts as one change of the wanted list.
             A request its connection does not carry is refused before every other check, with
             invalidSettings ('CL-005-02', 'CL-039-01'): a request over a part's own connection
             that is not of its list, one over settingsUI that is not of settingsUI's (below),
             a SelectContest over another connection than settingsUI, a CreateSettings over another
             connection than shackSettingsUI, and a WantedWorked over another connection than
             rankingSettings, since a WantedWorked is only ranking's. Its
             field: for a SaveShack, the first name of its changes that the
             list of its connection lacks, changes when it names none; for an entry request
             (CreateEntry, UpdateEntry, DeleteEntry), collection; for a request of any other kind,
             none.
             A SaveShack of the operator or an agent that names one view value at least and no
             other is a view change. The view values: stationUIShown, stationUIPlaces,
             displaySettings.zeroDb, displaySettings.gainDb, displaySettings.speed and
             displaySettings.signalHeightPx (the tab chosen, the places of the StationUIs, the
             waterfall's Zero, Gain, Speed and height: 'CL-010-30', 'CL-054-02', 'CL-006-08'). A
             view change carries no revision, is never refused with revisionConflict, and leaves
             revision as it is; one that carries expectedRevision is refused with invalidSettings,
             field expectedRevision ('CL-005-02'); otherwise it is checked, kept and answered as
             every SaveShack.
             settingsUI carries only the waterfall's adjustments, the choice of the contest
             (SelectContest, 'CL-063-10'), and a CreateEntry and a DeleteEntry of wantedList, each
             as over shackSettingsUI ('CL-039-01'). A SaveShack over it carries no
             expectedRevision, whatever it names, and names only displaySettings.zeroDb,
             displaySettings.gainDb, displaySettings.speed and displaySettings.signalHeightPx, so
             it is a view change. A SaveShack over it naming another value, a CreateEntry or a
             DeleteEntry over it of another collection, every UpdateEntry over it, and a request
             of another kind over it, are requests its connection does not carry (above).
             Every other SaveShack of the operator or an agent, and each CreateEntry,
             UpdateEntry, DeleteEntry and ResetFrequencies of theirs, carries the revision it was
             made from (expectedRevision) and counts as one change; when that revision differs
             from revision, or from its collection's ('CL-039-01'), it is refused with
             revisionConflict; the settings as they now are stand on settingsPort, from which the
             change can be asked again. A CreateSettings carries no revision, and one that writes
             the settings counts as one change ('CL-005-24').
             The members of the operator's operating strategies and of the wanted list are
             counted alike, each collection by its own revision (strategiesRevision,
             wantedListRevision, 'CL-039-01'); the working frequencies and the kept contest keys
             count with the settings. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-022-011'> 'The shack\'s settings read and changed by its stations' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def SettingsChange {
            enum askedChange; enum recordUpdatedMeanwhile;
            enum catPlaceKeptMeanwhile {
                doc /* The radio controller's SaveShack of catPlace over radioControllerSettings is
                       taken and revision stays; a change of the settings form made from the
                       revision before it is taken. */
            }
        }
        in change : SettingsChange default SettingsChange::askedChange {
            ref :> settings.settingsPort.saveShack; ref :> settings.revision;
            ref :> settings.stationRecords; ref :> settings.catPlace; }
        enum def ViewChange {
            enum noViewChange;
            enum taken {
                doc /* A view change, the operator's or an agent's: the tab chosen, a window
                       place, a waterfall adjustment, taken without a revision; revision stays,
                       and a change of the settings form made from the revision before it is
                       taken. */
            }
        }
        in viewChange : ViewChange default ViewChange::noViewChange {
            ref :> settings.settingsPort.saveShack; ref :> settings.revision;
            ref :> settings.stationUIShown; ref :> settings.stationUIPlaces;
            ref :> settings.displaySettings; }
        enum def WantedEntryAsked {
            enum noEntry;
            enum created {
                doc /* A CreateEntry of wantedList over settingsUI, made from wantedListRevision:
                       taken, wantedListRevision one higher, revision unchanged. */
            }
            enum deleted {
                doc /* A DeleteEntry of wantedList over settingsUI, made from wantedListRevision:
                       taken, wantedListRevision one higher, revision unchanged. */
            }
        }
        in wantedEntry : WantedEntryAsked default WantedEntryAsked::noEntry {
            ref :> settings.settingsPort.createEntry; ref :> settings.settingsPort.deleteEntry;
            ref :> settings.wantedList; ref :> settings.wantedListRevision;
            ref :> settings.revision; }
        objective { verify 'CL-005-07'; }
    }

    requirement <'CL-039-01'> 'The collections of settings' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* When the operator or an agent creates, changes or deletes a member of a collection
             of settings, or resets the working frequencies (CreateEntry, UpdateEntry,
             DeleteEntry, ResetFrequencies), when a station updates its StationRecord, and when
             ranking reports a worked entry of the wanted list (WantedWorked), the settings MUST
             change that member by its key within the rules of its collection, keep the
             collection from one run of the shack to the next and answer with it, or refuse or
             fail the request and change nothing (SettingsCollection).
             The collections: operatingStrategies, keyed by name without regard to letter case,
             each member held to the rules of OperatingStrategy and of its keys, at most
             strategyLimits::operatingStrategiesMax of the operator's own, a changed built-in
             beside them ('CL-216-01'); wantedList, keyed by WantedEntry::pattern
             as written, each entry of the form of WantedEntry, at most
             strategyLimits::wantedListMax,
             added and deleted, never changed; workingFrequencies, keyed by OperatingMode, band
             and dial frequency in Hz, written as FT8 20m 14074000, each row held to the rules of
             WorkingFrequency; stationRecords, keyed by the station's letter, each record held to
             the rules of StationRecord with its stationLetter the key, at most one for each
             station, updated only by the station itself over its own connection ('CL-005-07'),
             with its own letter as the key (key, below), an update of a letter without a record
             creating it;
             contestKeys, keyed by Contest::id, its keys the ids of the ContestFile in use, each
             member held to the rules of its features of Contest, its rankingKeys to
             Contest::rankingKeys, an UpdateEntry of an id without kept keys creating them, a
             DeleteEntry taking the kept keys away ('CL-216-01').
             The member a request carries is the one its collection takes: operatingStrategy for
             operatingStrategies, wanted for wantedList, frequency for workingFrequencies,
             stationRecord for stationRecords, contestKeys for contestKeys; a DeleteEntry carries
             none.
             The first that applies refuses a request, in this order, and the order counts:
             first, a request its connection does not carry ('CL-005-07');
             invalidSettings for the request's own form (SettingsRefused::field), its fields in
             this order: collection, a collection its sender's request does not serve (an
             UpdateEntry of wantedList, a CreateEntry or a DeleteEntry of stationRecords, a
             CreateEntry of contestKeys, an operator's or an agent's UpdateEntry of
             stationRecords, 'CL-005-07'), whatever its key; then the request's features against
             their definitions, in the order of its features: a feature it must carry that is
             missing, or one it may not carry that is present, with that feature's name as the
             field (the member its collection takes missing; a member of another collection present;
             expectedRevision absent on the operator's or an agent's request or present on a
             part's own, 'CL-005-07'); key, a station's UpdateEntry whose key is not the letter
             of the station it came from; pattern, a WantedWorked's pattern with "*" or "?";
             a DeleteEntry, or an UpdateEntry that renames, of an operating strategy of the
             operator's own that a station has selected (selectedStrategies), as 'CL-119-09'
             refuses it (inUse with selection);
             entryUnknown: a DeleteEntry, or an UpdateEntry outside stationRecords, whose key the
             collection lacks, an id the ContestFile in use lacks for contestKeys; a WantedWorked
             whose pattern the wanted list lacks as written;
             collectionFull: a CreateEntry into a collection that has as many members as its
             rules allow; invalidSettings for the member: its first value outside its rule
             (SettingsRefused::field), stationLetter for a stationRecord whose stationLetter is not
             the key, and name for an UpdateEntry of a built-in whose member's name is not exactly
             the built-in's ('CL-216-01'); entryExists: a CreateEntry whose key the collection
             has, or an UpdateEntry whose member's own key is another member's;
             revisionConflict: made from another revision than its collection's ('CL-005-07').
             Every two neighbouring reasons can both apply, and the first decides, but for: the
             selection refusal and entryUnknown, since a selected strategy is held; entryUnknown
             and collectionFull, since they belong to different requests.
             A request none refuses and that cannot be kept fails with storageUnavailable, and with
             settingsNotCreated while settingsQuestion is not none ('CL-005-24').
             A request that is not refused is kept, with its collection's revision one higher, a
             station's update of its record excepted ('CL-005-07'), and only then answered
             (SettingsTaken). workingFrequencies and contestKeys count with the settings
             (revision). A DeleteEntry of contestKeys of an id without kept keys is taken and
             changes nothing but revision.
             A ResetFrequencies puts WSJT-X's default working frequencies in their place.
             A created wanted entry takes as addedUTCMs the shack time at which the settings take
             it. A WantedWorked of ranking takes the exact entry it names off the wanted list,
             never a pattern with "*" or "?" ('CL-124-03'); it counts with wantedListRevision.
             A member keeps its place; a new one is added at the end. A saved strategy's
             DXCCEntities are not checked again when another CountryFile comes into use. */
        require 'CL-216-01' { in :>> settings = settings; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the default working frequencies of "
                + "Configuration.cpp (Reset of the Frequencies tab)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-001'> 'A member of a collection created, changed and deleted' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def EntryRequest {
            enum create; enum update; enum delete; enum reset; enum takenOffAsWorked;
        }
        in request : EntryRequest default EntryRequest::create {
            ref :> settings.settingsPort.createEntry; ref :> settings.settingsPort.updateEntry;
            ref :> settings.settingsPort.deleteEntry;
            ref :> settings.settingsPort.resetFrequencies;
            ref :> settings.settingsPort.wantedWorked; }
        enum def EntryCollection {
            doc /* The values of SettingsCollection. */
            enum operatingStrategies;
            enum wantedList;
            enum workingFrequencies;
            enum stationRecords { doc /* its run: request update */ }
            enum contestKeys { doc /* its run: request update */ }
        }
        in collection : EntryCollection default EntryCollection::operatingStrategies {
            ref :> settings.settingsPort.createEntry; ref :> settings.settingsPort.updateEntry;
            ref :> settings.settingsPort.deleteEntry; }
        assert constraint resetOfFrequencies {
            request != EntryRequest::reset
                or collection == EntryCollection::workingFrequencies
        }
        assert constraint workedOfWanted {
            request != EntryRequest::takenOffAsWorked
                or collection == EntryCollection::wantedList
        }
        enum def StrategyMinimum {
            enum minimumGiven;
            enum minimumAbsent {
                doc /* An operating strategy created without minimumSnrDb: refused with
                       invalidSettings, field rankingKeys.minimumSnrDb. */
            }
            enum minimumOutOfRange {
                doc /* An operating strategy created with minimumSnrDb -51: refused with
                       invalidSettings, field rankingKeys.minimumSnrDb. */
            }
        }
        in strategyMinimum : StrategyMinimum default StrategyMinimum::minimumGiven {
            ref :> settings.settingsPort.createEntry; ref :> settings.operatingStrategies; }
        enum def StrategySkipWorked {
            enum skipWorkedGiven;
            enum skipWorkedAbsent {
                doc /* An operating strategy created without skipWorked: refused with
                       invalidSettings, field rankingKeys.skipWorked. */
            }
        }
        in strategySkipWorked : StrategySkipWorked default StrategySkipWorked::skipWorkedGiven {
            ref :> settings.settingsPort.createEntry; ref :> settings.operatingStrategies; }
        enum def StrategyHighlights {
            doc /* The highlights of an operating strategy created; each outside its rule is
                   refused with invalidSettings and the field named. */
            enum eachClassOnce;
            enum classLacking {
                doc /* Fourteen entries, each class once: field highlights. */
            }
            enum classTwice {
                doc /* Fifteen entries, the third with the class of the first: field
                       highlights[3].highlightClass. */
            }
            enum classTwiceBeyond {
                doc /* Sixteen entries, the last with the class of the first: field
                       highlights[16].highlightClass. */
            }
            enum withNewMultiplier {
                doc /* Fifteen entries, the third newMultiplier in the place of a class: field
                       highlights[3].highlightClass. */
            }
            enum backgroundOtherForm {
                doc /* The second background in capitals, "#FFFF00": field
                       highlights[2].background. */
            }
        }
        in strategyHighlights : StrategyHighlights default StrategyHighlights::eachClassOnce {
            ref :> settings.settingsPort.createEntry; ref :> settings.operatingStrategies; }
        objective { verify 'CL-039-01'; }
    }

    requirement <'CL-005-18'> 'The ContestFile kept' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* When the operator or an agent puts a ContestFile in place of the one in use
             (ReplaceContestFile), the settings MUST keep its contests as the shack's ContestFile
             and answer with it, or refuse or fail it and change nothing; when he asks for the
             shipped contests (UseShippedContests), they MUST put the shack back on the
             ContestFile it ships and answer, or refuse or fail it and change nothing; the
             ContestFile kept is kept from one run of the shack to the next ('CL-098-02').
             contestInForce refuses each of the two requests while a contest is selected
             ('CL-119-09'), whether Auto is on or off; it is the only refusal of a
             UseShippedContests that its connection carries ('CL-005-07').
             The contests of a ReplaceContestFile are those of his file, in its order. The first
             that applies refuses it, in this order, and the order counts: contestInForce;
             invalidSettings, with the first value
             outside its rule (SettingsRefused::field): a value of a Contest outside the rule of
             its definition, or an id, or a name letter case aside, that a contest before it has.
             Every two neighbouring reasons can both apply, and the first decides.
             A ReplaceContestFile not refused is kept, and only then answered; one that cannot be
             kept fails with storageUnavailable.
             A UseShippedContests not refused takes the kept ContestFile away, durably and in one
             step, and only then is answered; from then on the part contestFile counts as never
             kept ('CL-005-01'). A
             kept ContestFile that could not be used is kept aside under another name instead
             ('CL-005-01'), and nothing is kept in its place. One that cannot be taken away, or
             cannot be kept aside, fails the request with storageUnavailable. While no ContestFile
             is kept, there is nothing to take away, and a request not refused is taken, but in a
             run with a missing directory it fails with storageUnavailable ('CL-005-01'). While
             settingsQuestion is not none, each of the two requests that nothing refuses fails with
             settingsNotCreated ('CL-005-24').
             The later of two requests stands: the ContestFile has no revision. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-022-013'>
        'The ContestFile replaced or refused, and the shipped one in use again' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def ContestFileRequest { enum replace; enum useShipped; }
        in request : ContestFileRequest default ContestFileRequest::replace {
            ref :> settings.settingsPort.replaceContestFile;
            ref :> settings.settingsPort.useShippedContests; }
        enum def ContestHighlights {
            enum eachClassOnce;
            enum classLacking {
                doc /* The second contest's list lacks newMultiplier: refused with
                       invalidSettings, field contests[2].highlights. */
            }
        }
        in contestHighlights : ContestHighlights default ContestHighlights::eachClassOnce {
            ref :> settings.settingsPort.replaceContestFile; ref :> settings.contests;
            ref :> settings.settingsPort.settingsRefused; }
        assert constraint highlightsOfAReplacement {
            contestHighlights == ContestHighlights::eachClassOnce
                or request == ContestFileRequest::replace }
        objective { verify 'CL-005-18'; }
    }

    requirement <'CL-055-03'> 'The CountryFile in use' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* The settings MUST hold the CountryFile in use, the one last fetched and kept
             ('CL-055-06'), else the one bundled with the shack, and give it to every reader with
             its status (countryFileInUse, countryFileStatus); every reader finds the DXCCEntity
             of a callsign by DXCCEntityOf and the DXCCEntity nearest a point by
             NearestDXCCEntity, as this rule gives them.
             Each callsign has one DXCCEntity or none, by these steps in this order:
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
             7. The DXCCEntity is that of the deciding entry, with what that entry says in its
             place for the CQ zone, the ITU zone, the continent and the position; the longitude
             is turned to positive east. When the whole callsign begins with KG4 and has neither
             3 nor 5 characters, it is the first DXCCEntity of the file whose primary prefix is
             K, if there is one, still with what the deciding entry says for the zones, the
             continent and the position.
             Each DXCCEntity carries its ADIF number by DXCCEntityNumbers.
             The shown name is the name with these replacements, every occurrence, in this
             order: "Islands" by "Is.", "Island" by "Is.", "North " by "N. ", "Northern " by
             "N. ", "South " by "S. ", "East " by "E. ", "Eastern " by "E. ", "West " by "W. ",
             "Western " by "W. ", "Central " by "C. ", " and " by " & ", "Republic" by "Rep.",
             "United States of America" by "U.S.A.", "United States" by "U.S.A.", "Fed. Rep. of "
             by nothing, "French " by "Fr.", "Asiatic" by "AS", "European" by "EU", "African" by
             "AF". A DXCCEntity known only to the WAE list is then shown as its DXCCEntity by
             these replacements, every occurrence, in this order: "Bear Is." by "Svalbard",
             "Shetland Is." by "Scotland", "AF Italy" by "Italy", "Sicily" by "Italy", "Vienna
             Intl Ctr" by "Austria", "AF Turkey" by "Turkey", "EU Turkey" by "Turkey". The name
             itself stays the file's.
             The nearest DXCCEntity is the one whose position, as its entity line gives it, has
             the smallest great-circle distance to the point; of two equally near, the first in
             the file.
             The file in use is the one kept when it reads as a CountryFile, else the bundled
             one; a file the settings take by a fetch is in use for every reader at once.
             countryFileStatus gives where it comes from (bundled or fetched), its version entry
             (VER and eight digits, absent without one), the number and the names of its
             DXCCEntities.
             A text reads as a CountryFile when it is of this form; a fetch fails a text that
             does not with the line these rules name ('CL-055-06').
             The text is read line by line; a line ends at a line feed, and a carriage return
             before it is not part of it. A line with at least seven ":" begins a DXCCEntity.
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
             A DXCCEntity whose primary prefix begins with "*" is known only to the WAE list; the
             "*" is not part of the prefix.
             The text does not read, with the line of the DXCCEntity's line counted from 1, for: a
             CQ zone not a whole number from 0 to 40, or an ITU zone not from 0 to 90, in the
             entity line or in an entry; a latitude, a longitude or an offset that is not a
             number; a continent that is none of Continent; an empty primary prefix; a shown name
             not 1 to 40 printable ASCII characters; and a text that ends before the entity's
             ";". A latitude and a longitude are taken as written, whatever their value. A text
             without an entity line does not read, with line 1. Of several faulty DXCCEntities the
             first in the file is named. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: AD1CCty lookup and "
                + "abbreviated_entity_name, Radio effective_prefix, displaytext, and the display "
                + "of DXCCEntities with the extra WAE entities off";
        }
        @FollowsSource {
            reference = "AD1C's cty.dat as WSJT-X at 0f7d592 reads it (logbook/AD1CCty.cpp "
                + "load_cty); the format has no version of its own";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-055-001'> 'The CountryFile in use, and the DXCCEntity of a callsign' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def CountryFileUse { enum dxccEntityOf; enum nearest; }
        in kept : Boolean default false { ref :> settings.countryFileInUse; }
        in lookup : CountryFileUse default CountryFileUse::dxccEntityOf {
            ref :> settings.settingsPort.countryFileInUse; }
        objective { verify 'CL-055-03'; }
    }

    requirement <'CL-055-06'> 'The CountryFile fetched' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* When the operator or an agent asks for it (UpdateCountryFile), the settings MUST
             fetch the newest CountryFile from country-files.com, keep the one they take, and
             answer with it, or fail the request (SettingsTaken, SettingsFailed).
             Each request sends one CountryFileQuery (countryFilePort); the settings send none by
             themselves.
             The settings read the body's bytes (CountryFileDownload::body) as UTF-8.
             A download fails with downloadFailed and a detail, the first that holds: without
             status and body, "no connection"; without a status, "no status line"; another status
             than 200, a redirect among them, "status", a blank and the status (status 404);
             without a body, "no body"; a body that is not UTF-8, "not UTF-8". No answer before
             CountryFileQuery::answerMaxSeconds pass fails with downloadFailed and "no answer".
             A download that comes when they have passed, or later, is not taken
             (CountryFilePort) and changes nothing: it answers no request, is not kept and is not
             the CountryFile in use.
             A text that does not read as a CountryFile ('CL-055-03') fails with
             invalidCountryFile and the detail "line", a blank and its line counted from 1
             (line 17).
             A text that reads is kept and is the CountryFile in use from then on, for every
             reader; one that cannot be kept fails with storageUnavailable, and with
             settingsNotCreated while settingsQuestion is not none ('CL-005-24'). A failed fetch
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
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-055-009'> 'The CountryFile fetched from country-files.com' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 3; }
        objective { verify 'CL-055-06'; }
    }

    verification <'TC-055-010'> 'The CountryFile taken or refused from its download' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        objective { verify 'CL-055-06'; }
    }

    requirement <'CL-039-30'> 'The MostWantedList fetched' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* When the operator or an agent asks for it (UpdateMostWanted), the settings MUST
             fetch Club Log's MostWantedList, keep the list they take, and answer with it, or
             fail the request (mostWantedListInUse, SettingsTaken, SettingsFailed).
             Each request sends one MostWantedQuery (mostWantedListPort); the settings send none
             by themselves.
             The settings read the body's bytes (MostWantedDownload::body) as UTF-8.
             A MostWantedDownload of status 200 is taken as a list when its body is UTF-8 and a
             JSON object with one member for each row, the rank (a whole number from 1, as text)
             as its name and the ADIF number of a DXCCEntity (a whole number from 1 to 9999, as
             text or as a number) as its value, at least one row, no rank twice (an object that
             repeats a member's name among them) and no ADIF number twice; its rows stand in the
             order of their rank, from the lowest. A rank, and an ADIF number as text, is decimal
             digits only, without sign and without a leading 0; an ADIF number as a JSON number
             is written the same way, without fraction and exponent, so 3.0, 3e0, "03", "+3" and
             "3.0" make no list. Every other outcome fails with downloadFailed
             and a detail, the first that holds: without status and body, "no connection";
             without a status, "no status line"; another status than 200, a redirect among them,
             "status", a blank and the status (status 404); without a body, "no body"; a body
             that is no list, one not UTF-8 among them, "the reply is not a Most Wanted list".
             No answer before MostWantedQuery::answerMaxSeconds pass fails with downloadFailed
             and "no answer". A download that comes when they have passed, or later, is not taken
             (MostWantedListPort) and changes nothing: it answers no request, is not kept and is
             not the list in use.
             A list taken is kept with the UTC date of the shack time (shackTimePort) when it was
             taken, YYYY-MM-DD, each number as text, and is the list in use from then on; one
             that cannot be kept fails with storageUnavailable, and with settingsNotCreated while
             settingsQuestion is not none ('CL-005-24'). A failed fetch leaves the kept
             list as it is. A kept list not of this form counts as none ('CL-005-01').
             The ShackUI shows the list with mostWantedAttribution, with a list and without
             one. */
        @FollowsSource {
            reference = "The Club Log service, mostwanted.php with api=1: a JSON object from rank "
                + "to ADIF DXCC number";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-055'> 'The MostWantedList fetched from Club Log' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 3; }
        objective { verify 'CL-039-30'; }
    }

    verification <'TC-039-061'> 'The MostWantedList taken or refused from its download' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        objective { verify 'CL-039-30'; }
    }

    requirement <'CL-044-20'> 'The active AudioEndpoints read' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* For each list of the AudioEndpoints ('CL-044-07') the settings MUST read the
             active AudioEndpoints of the PC (ReadAudioEndpoints, pcAudioPort), each with its id,
             its name, its container and its USB parent, and open none for it.
             A container or a USB parent that cannot be read is absent, and its AudioEndpoint is
             listed all the same. When the AudioEndpoints cannot be read, also when the id or
             the name of one of them cannot be read, and when the reading does not come before
             ReadAudioEndpoints::answerMaxSeconds pass, the reading fails; a reading that comes
             when they have passed, or later, is not taken (PCAudioPort) and renews nothing. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-024'> 'The AudioEndpoints listed, none opened' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 3; }
        objective { verify 'CL-044-20'; }
    }

    verification <'TC-044-030'> 'The AudioEndpoints taken or refused from their reading' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        in containerPresent : Boolean default true {
            ref :> settings.pcAudioPort.audioEndpointsReading; }
        in usbParentPresent : Boolean default true {
            ref :> settings.pcAudioPort.audioEndpointsReading; }
        objective { verify 'CL-044-20'; }
    }

    requirement <'CL-044-07'> 'The AudioEndpoint list' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* At the shack's start and on each ListAudioEndpoints, the settings MUST read the
             AudioEndpoints of the PC ('CL-044-20'), renew the last known names of the two they
             name (audioLastNames), and give the AudioEndpoints by name (audioEndpoints), each
             told apart from the others and the radio's marked, or why they cannot
             (audioEndpointFailure).
             The list at the shack's start is read before the settings take their first request.
             A ListAudioEndpoints is taken in the line of the requests, one after the other, as
             every request ('CL-005-02'); its answer comes once its list stands.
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
             place, without a radio's place or without a model, none is the radio's. The radio's
             AudioEndpoints are marked by radioPlace as it stands: each change of radioPlace marks
             the last list anew, without a read, and renews no name; a failed list has nothing
             to mark.
             An AudioEndpoint the settings name that is not present is one more entry, last, not
             present, without the radio, with its last known name and the label
             "<name> · not present", or "Unknown device · not present" without a name. The other
             entries stand in the order of the reading. The list has no limit of entries.
             The last known names keep the name of no other AudioEndpoint. They are kept anew when
             a renewal leaves audioLastNames other than the kept ones, and beside that written to a
             new settingsDirectory by the change that names it, where 'CL-005-02' says so; at no
             other time, and never while settingsQuestion is not none ('CL-005-24'). That writing
             takes the place of last known names the new directory may hold, and the names kept in
             the directory used now stay as they are.
             They are kept apart from the part shackSettings and from every SavedPart: every
             other request's keeping leaves the names as they are, and a keeping of the names
             leaves what a request keeps. The settings begin a keeping of the names and a
             request's keeping each without waiting for the end of the other.
             One keeping of the names is open at a time; a renewal that changes the names while
             one is open is kept once that one ends, with the names as they are then, so that no
             newest names are lost. A keeping of the names is no change of the settings and
             raises no revision; saving is true while one is open, so the shack waits for it at
             its end. A keeping that cannot be kept leaves the kept names as they were and
             audioLastNames as renewed, is not reported, and the next renewal keeps them again.
             Kept names that cannot be used at the start count as none, and unusableSaved does
             not name them; the next keeping of the names takes the place of their file, and
             nothing of it is kept aside.
             The list fails with audioEndpointLimit when an entry has an id or a name that is
             empty or longer than AudioEndpointNaming::maxTextBytes, and with audioUnavailable
             when the reading fails; a failed list renews no name. The radio's place is the
             radio controller's ('CL-044-24'). */
        require 'CL-044-20' { in :>> settings = settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-006'> 'The names, labels and remembered names of the AudioEndpoints' {
        subject settings : WsjtRustSettings::ShackSettings;
        @CaseLevel { level = 1; }
        enum def ListTrigger {
            enum listAsked;
            enum shackStart;
            enum radioPlaceChanged {
                doc /* radioPlace changes after a list: the list marked anew, without a read */
            }
        }
        enum def RadioMatch { enum one; enum notOne; }
        enum def NamedEndpointCase { enum present; enum absentNamed; enum absentUnnamed; }
        enum def KeepAt { enum nothingOpen; enum whileKeeping; }
        in trigger : ListTrigger default ListTrigger::listAsked {
            ref :> settings.settingsPort.listAudioEndpoints; ref :> settings.radioPlace; }
        in sharedName : Boolean default false {
            ref :> settings.pcAudioPort.audioEndpointsReading; }
        in radioMatch : RadioMatch default RadioMatch::one { ref :> settings.radioPlace; }
        in named : NamedEndpointCase default NamedEndpointCase::present {
            ref :> settings.inputAudioEndpoint; ref :> settings.audioLastNames; }
        in keepAt : KeepAt default KeepAt::nothingOpen { ref :> settings.saving; }
        assert constraint keepingOnList {
            trigger == ListTrigger::listAsked or keepAt == KeepAt::nothingOpen }
        objective { verify 'CL-044-07'; }
    }
}
