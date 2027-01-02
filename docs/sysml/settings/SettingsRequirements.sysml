package WsjtRustSettingsRequirements {
    doc /* The rules of the shack's settings and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-216-01'> 'A built-in changed in place and set back' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST keep edits to a built-in strategy under its exact name and edits to a
               contest's keys under its id across runs. UpdateEntry changes them in place and
               DeleteEntry restores the values supplied by the program or the active ContestFile,
               even if already at those values. Both preserve selections and advance the
               corresponding revision.
               The built-ins stay in order with Default first, ahead of the operator's strategies,
               and cannot be renamed or removed. A built-in the operator has changed that the
               running program does not deliver stays as an OperatingStrategy of his own under its
               name, also where the collection is then over its limit. One of his own that has the
               name of a built-in of the running program, letter case aside, counts as that
               built-in changed by him, under its exact name. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-098-02'> 'The contests from the ContestFile' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST offer one ContestFile to all OwnStations and ranking, in file order with
               the operator's keys applied by id. They use the operator's file when usable, even
               if identical to the shipped file, otherwise the running program's file. Kept keys
               for a missing contest apply again when its id returns. */
        require 'CL-216-01' { in :>> settings = settings; }
        require 'CL-005-18' { in :>> settings = settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-063-10'> 'The contest selected for the shack' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* SelectContest over settingsUI MUST select or end one contest for the whole shack,
               unless Auto is on at any OwnStation (inUse), the id is unknown (entryUnknown) or the
               change cannot be saved. Settings keep the selection and its UTC second across
               starts without changing revision, preserve the time on a repeat request and take a
               new time on a fresh selection.
               If the file in use at startup lacks the selected id, the selection and its time
               lapse and selectionEnd reports contestLeftOut, even if that end cannot be saved. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-005-01'> 'The settings of one run of the shack' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST use one runDirectory for the run, from the small file in
               dataDirectory or, if absent or unusable, dataDirectory itself. At startup they
               restore each usable SavedPart independently, report unusable parts in unusableSaved
               and use initial values for missing or unusable parts, drawing a fresh shackId for
               missing or unusable shackSettings. A saved radio or SliceCount may exceed the
               current offer, and a QSO comment returns only with retainQSOComment.
               An unusable part stays untouched until its next change, which must set the original
               aside if still present or fail. The settings neither read nor delete that backup.
               This excludes the small file except when recovery protects it, and audioLastNames
               is separate ('CL-044-07').
               If the named directory is missing or unreadable, settings report only
               settingsDirectory and leave that directory alone for the run even if it returns.
               In that run valid writes fail with storageUnavailable except a SaveShack naming
               settingsDirectory alone. Naming the missing path again saves only the pointer,
               while another path follows 'CL-005-02' without writing the old directory. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-005-21'> 'Kept settings of every earlier version' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST read usable files from earlier versions with their values under the
               current names, without rewriting them merely to convert them. This covers each JSON
               file read at startup, including the directory pointer and audioLastNames, using the
               conversions and defaults checked by 'TC-022-014'. Of a setting that is gone only
               that stays which these conversions make of it as criteria of 'FR-069'. CountryFile
               stays plain text.
               The first change or removal of a usable earlier file still present must keep its
               original beside it as part of that change or fail. Recovery may give the copy back
               its original name but must preserve it if another file now occupies that path.
               Files unreadable at startup, invalid or newer forms and files first encountered at
               the destination of a move do not qualify.
               An earlier version's file of a part that SettingsFiles does not name stays as it
               is, neither read nor reported. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-022-014'> 'Kept settings of another version read and changed' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective { verify 'CL-005-21'; }
    }

    requirement <'CL-005-02'> 'A change of the settings saved' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST process requests in order and save a change in full before reporting
               success, leaving the last accepted values in force on refusal or failure. SaveShack
               changes only the named values, apart from clearing catPlace when radio changes, and
               refuses an empty request, repeated or unknown names, invalid values, revision
               conflicts and changes barred by 'CL-119-09'. A write that cannot be kept fails with
               storageUnavailable unless a more specific failure applies.
               The RadioSettings are radio, flexRadioAddress, flexDiscoveryAddress,
               flexRegisterPort and guiClient. Naming one in an operator or agent request invokes
               the guard even at its current value, but only a different value calls for
               reconnection.
               The controller may save a discovered radio outside the list. The operator must
               choose a listed radio or none, and a new sliceCount must fit the controller's
               current offer, at most six.
               An unfinished change counts as unmade even while restoration is blocked, and blocks
               only writes to files still awaiting restoration. Recovery protects other content
               found in their place and preserves displaced SavedPart data. While the recovery
               record cannot be read, the directory pointer stands as found, other files count as
               unreadable and writes fail.
               A directory change takes effect at the next start. Except under 'CL-005-01' and
               'CL-005-24', settings save the pointer and current changes together, also copying
               the resulting settings and last audio names to a destination without settings,
               creating it if needed. Settings in a different destination that already holds them
               stay untouched, so accompanying edits then remain in the current directory. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-022-001'> 'A change of the settings' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective { verify 'CL-005-02'; verify 'CL-005-07'; }
    }

    requirement <'CL-005-24'> 'New settings only at the operator\'s word' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* When runDirectory is not marked missing and holds no settings, settings MUST ask
               before creating any, naming the directory in questionDirectory. With the question
               open, only CreateSettings over shackSettingsUI may save shackSettings, at revision
               1, clearing the question on success. It fails without overwriting settings found
               meanwhile (settingsFound). A failed creation leaves the question open, and with no
               question CreateSettings does nothing unless the directory is missing ('CL-005-01').
               While asking, settings accept a change of settingsDirectory alone to a readable
               directory for the next start, otherwise reporting directoryNotFound or a write
               failure. This writes only the pointer and leaves settingsQuestion at
               otherDirectoryNamed for the run, so even creation must wait. Listing audio remains
               available, but other valid writes fail with settingsNotCreated and audio names are
               not saved. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-005-07'> 'The shack\'s settings shared by its OwnStations' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST provide one current set of values for the shack via SettingsPort and
               refuse requests outside the sender's connection with invalidSettings. The ShackUI
               edits shared settings including callsign, while a StationUI may select the contest
               and adjust the waterfall: its zero, gain, speed or height, or whether it shows the
               callsigns. The radio controller may save radio, sliceCount, catPlace and
               transmitter levels and powers, and each OwnStation its own record. These parts
               bypass the operator guard, and only the controller may save catPlace.
               Operator and agent SaveShack and collection edits including ResetFrequencies
               require expectedRevision, with revisionConflict for a stale value. As an exception,
               a change solely to the OwnStations' window positions, the visible OwnStation tab or
               those waterfall adjustments carries and advances no revision. Parts send no revision, and
               StationRecords, controller saves confined to catPlace or transmitter levels and
               powers, and the settings' own naming of an AudioEndpoint ('CL-044-25') leave
               revision unchanged.
               Count each accepted edit requiring a revision once, using strategiesRevision for
               strategies and revision for the rest. A controller save of radio or sliceCount
               advances revision. A directory change that writes no shackSettings advances
               revision for this run only. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-01'> 'The collections of settings' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST keep accepted collection edits across starts and refuse invalid
               members, unknown keys, duplicate keys and additions to full collections. Strategies use
               case-insensitive names, working frequencies use mode, band and whole Hz (FT8 20m
               14074000), StationRecords use the sending OwnStation's letter and contest keys use an
               id in the active file. A selected custom strategy cannot be renamed or deleted
               (inUse with selection, 'CL-119-09').
               StationRecord and contest key updates can create missing records. Updates retain
               position, new entries append, and ResetFrequencies restores the shipped working
               frequencies. */
        require 'CL-216-01' { in :>> settings = settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-005-18'> 'The ContestFile kept' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST keep a valid ReplaceContestFile or remove the operator's file on
               UseShippedContests, with immediate effect and no revision check. A selected contest
               bars both requests (contestInForce), and invalid contests, duplicate ids or names
               equal ignoring case cause invalidSettings. Returning to shipped contests also sets
               an unusable file aside, and succeeds without a file subject to 'CL-005-01' and
               'CL-005-24'. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-055-03'> 'The CountryFile in use' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST give readers the last usable saved CountryFile or the bundled file,
               with source, optional version, DXCCEntity count and names. DXCCEntityOf gives the
               matching DXCCEntity with the entry's zone, continent and position overrides, or
               none. NearestDXCCEntity uses the nearest DXCCEntity position by great-circle
               distance, taking the first in file order on a tie.
               Readers share these callsign rules.
               1. Trim the callsign and use capitals.
               2. Reject empty and non-ASCII callsigns and those ending in /MM or /AM.
               3. Strip trailing slash components that are a single digit, A, M, P, Q, R, QRP, FD,
               FF, AM, MM, LH, LT or LGT. Of the two sides of the first remaining slash use the
               shorter, the left on a tie, otherwise the whole remainder.
               An exact whole-call entry takes precedence over the longest matching prefix, and an
               exact entry cannot match a shorter prefix. For a matching KG4 callsign of length
               other than three or five, use the first K DXCCEntity if present, retaining the
               entry overrides. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-055-06'> 'The CountryFile fetched' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST fetch from country-files.com only on UpdateCountryFile and put
               a valid answer into use for all readers once saved.
               Failure and late replies leave the file unchanged. A download failure including
               invalid UTF-8 gives downloadFailed with the HTTP status if applicable, and
               malformed country text gives invalidCountryFile with the faulty line. */
        require 'CL-055-03' { in :>> settings = settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-055-009'> 'The CountryFile fetched from country-files.com' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective { verify 'CL-055-06'; }
    }

    requirement <'CL-039-30'> 'The MostWantedList fetched' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* Settings MUST fetch from Club Log only on UpdateMostWanted and give
               ranking the saved list in ascending rank order with the UTC date of receipt. A
               failed download or invalid list gives downloadFailed with the HTTP status or
               invalid-list detail where applicable, and failure or a late answer leaves the prior
               list in place. The ShackUI has mostWantedAttribution even without a list. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-055'> 'The MostWantedList fetched from Club Log' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective { verify 'CL-039-30'; }
    }

    requirement <'CL-044-20'> 'The active AudioEndpoints read' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* For each list, settings MUST request the PC's active AudioEndpoints without opening
               them. Each has an id, name and direction even when container or USB parent is
               unavailable. A failed or timed-out read gives no list and late readings change
               nothing. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-044-07'> 'The AudioEndpoint list' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* At startup, on ListAudioEndpoints and at each reading for 'CL-044-25', settings
               MUST give the UI numbered labels for duplicate names in each direction and identify
               a missing selection by its id and last known name if available. Mark the radio model
               only for a unique match in that direction by container or by USB parent ignoring
               case and excluding root hubs. Each change of radioPlace, also to absent, updates
               the marks on the current list at once, without waiting for a new reading.
               A failed list clears the entries and reports audioUnavailable or audioEndpointLimit
               without renewing names. Settings keep renewed names separately without advancing
               revision, retry after write failure on another renewal and disregard unusable names
               without warning or backup. Automatic name writes stop while the directory is
               missing or settingsQuestion is pending. */
        require 'CL-044-20' { in :>> settings = settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-044-25'> 'The radio\'s own AudioEndpoints chosen' {
        subject settings : WsjtRustSettings::ShackSettings;
        doc /* For each direction alone, settings MUST name the radio's own AudioEndpoint and keep
               it as the setting where none is named, or the named one is not present in a new
               reading, and exactly one present AudioEndpoint of that direction is the radio's by
               the comparison of 'CL-044-07'. With none or several the setting stays as it is. A
               named one that is present stays, also where it is not the radio's.
               When the radio answers, settings choose by the AudioEndpoints then present. One that
               Windows brings only after the radio has answered is named too, without an act of
               the operator.
               They name none while an OwnStation is on the air or tunes, and do it afterwards. They
               name none where 'CL-005-01' or 'CL-005-24' lets no setting be kept. */
        require 'CL-044-07' { in :>> settings = settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-022-024'> 'The radio\'s own sound device chosen or left to the operator' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective { verify 'CL-044-25'; verify 'CL-005-07'; }
    }

    verification <'TC-022-023'> 'New settings and the recovery of a damaged file' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective {
            verify 'CL-005-01';
            verify 'CL-005-24';
            verify 'CL-005-02';
        }
    }

    verification <'TC-022-016'> 'A missing settings directory returns during the run' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective {
            verify 'CL-005-01';
            verify 'CL-005-02';
        }
    }

    verification <'TC-022-017'> 'Strategy and contest changes survive a restart and reset' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective {
            verify 'CL-216-01';
            verify 'CL-063-10';
            verify 'CL-098-02';
            verify 'CL-005-18';
            verify 'CL-039-01';
        }
    }

    verification <'TC-022-018'> 'Failed updates leave the saved country file and wanted ranks in use' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective {
            verify 'CL-055-03';
            verify 'CL-055-06';
            verify 'CL-039-30';
        }
    }

    verification <'TC-022-019'> 'An audio selection survives a failed list and a missing device' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective {
            verify 'CL-044-07';
            verify 'CL-044-20';
        }
    }

    verification <'TC-022-021'> 'The QSO comment at the next start' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective {
            verify 'CL-005-01';
        }
    }

    verification <'TC-022-022'> 'A saved contest missing from the file at startup' {
        subject settings : WsjtRustSettings::ShackSettings;
        objective {
            verify 'CL-063-10';
            verify 'CL-005-01';
            verify 'CL-005-18';
        }
    }

    verification <'TC-022-025'> 'Invented courses of the settings keep what was entered last' {
        subject settings : WsjtRustSettings::ShackSettings;
        @ForRegressionTests;
        objective {
            verify 'CL-005-02';
            verify 'CL-005-07';
            verify 'CL-005-01';
            verify 'CL-039-01';
        }
    }
}
