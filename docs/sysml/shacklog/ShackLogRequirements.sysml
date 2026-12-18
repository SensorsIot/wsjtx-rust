package WstxShackLogRequirements {
    doc /* The rules of the shack log and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;

    requirement <'CL-010-21'> 'A contest\'s QSOs exported as a Cabrillo file' {
        subject shackLog : WstxShackLog::ShackLog;
        doc /* When the operator or an agent asks for it (ExportCabrillo via logFilePort), the
             shack log MUST give the QSOs of a contest since its latest selection as one
             Cabrillo file, as WSJT-X's Export Cabrillo writes it, with the header the shack's
             settings keep, and answer with the file (CabrilloFile), or refuse the request
             (CabrilloRefused); also after the operator has selected something else.
             The shack log keeps for each contest ever selected at a station where its file
             starts (contestSelections): at a selection of the contest at a station
             (selectedContests, contestSelectedAt) while no other station has it selected, that
             selection's moment, with the 'contest_id' its QSOs are logged with ('CL-085-02'), in
             place of the one before; a selection while another station has it selected changes
             nothing, so that the stations that work one contest share one file. A station that
             takes up its selection at the shack's start makes no selection ('CL-045-01'). The
             shack log keeps contestSelections from one run to the next with its records.
             Refused, by the first that applies: the shack log not ready, logNotReady; the contest
             of ExportCabrillo::contestId has no entry in contestSelections,
             contestNeverSelected. A refused request changes nothing.
             The QSOs are the records whose 'contest_id' is the entry's loggedContestId and whose
             start ('qso_date' and 'time_on') lies at or after its selectedAt, in the order of
             their start, those of the same start in the order of the shack log; every station
             of the shack logs to that one shack log ('CL-010-23'). A contest without such a QSO
             gives a file without a QSO line.
             The header is the settings' cabrilloHeader, and the own callsign of the QSO lines the
             shack's callsign (settingsPort), as the settings hold them when the request comes.
             The text of the file, every line ending with a line feed: the line START-OF-LOG:3.0;
             then the header, one line for each value of CabrilloHeader, its tag, ":", a blank and
             the value, empty while absent: LOCATION location, CONTEST contestName, CALLSIGN
             headerCallsign, CATEGORY-OPERATOR categoryOperator, CATEGORY-TRANSMITTER
             categoryTransmitter, CATEGORY-POWER categoryPower, CATEGORY-ASSISTED categoryAssisted,
             CATEGORY-BAND categoryBand, CLAIMED-SCORE claimedScore, OPERATORS operators, CLUB
             club, NAME operatorName, ADDRESS address1, ADDRESS address2, in this order; then one
             QSO line for each QSO; then the line END-OF-LOG:.
             A QSO line: "QSO:", a blank, the frequency right-aligned in 5 characters, a blank,
             DG, a blank, 'qso_date' as YYYY-MM-DD, a blank, 'time_on' as HHMM, a blank, the own
             callsign left-aligned in 12 characters, a blank, the QSO exchange transmitted
             left-aligned in 13, a blank, 'call' left-aligned in 12, a blank, and the QSO exchange
             received left-aligned in 13. A value longer than its width is written whole; an
             absent one is empty.
             The frequency: for a record of a band from 6m up the band's Cabrillo name (6m 50, 4m
             70, 2m 144, 1.25m 222, 70cm 432, 33cm 902, 23cm 1.2G, 13cm 2.3G, 9cm 3.4G, 6cm 5.7G,
             3cm 10G, 1.25cm 24G, 6mm 47G, 4mm 75G, 2.5mm 134G, 2mm 241G, 1mm LIGHT); else its
             'freq' in whole kHz, cut off; empty without either.
             The QSO exchanges transmitted and received are formed from the record as the QSO
             exchange sent and the QSO exchange received that the shack log gives the external
             log for a logged QSO are. */
        @FollowsSource { reference = "Cabrillo, version 3.0 (the WWROF specification)"; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/ExportCabrillo.cpp "
                + "(save_log, the header fields the operator gives and keeps in its settings) "
                + "and models/CabrilloLog.cpp (export_qsos and cabrillo_frequency_string, the "
                + "QSO lines)";
        }
        @DiffersFromSource {
            what = "WSJT-X exports the QSOs of its own contest log, which holds what was logged "
                + "under a special activity until the operator resets it; the shack log exports "
                + "its records logged under the contest's Contest ID since its latest selection, "
                + "the rule of 'CL-010-21': every station of the shack logs to that one shack "
                + "log.";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-019'> 'The Cabrillo file of a contest\'s QSOs' {
        subject shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def CabrilloQSO {
            enum hfSinceSelection; enum vhfBand; enum beforeSelection; enum otherContest;
            enum withoutQSOExchange;
        }
        enum def CabrilloWindow {
            enum selectedNow; enum selectedBefore; enum selectedAgain; enum joinedAtSecondStation;
            enum keptOverRestart;
        }
        enum def CabrilloAnswer { enum fileGiven; enum logNotReady; enum contestNeverSelected; }
        in cabrilloQSO : CabrilloQSO default CabrilloQSO::hfSinceSelection {
            ref :> shackLog.workedBeforePort.records; ref :> shackLog.contestSelections; }
        in cabrilloWindow : CabrilloWindow default CabrilloWindow::selectedNow {
            ref :> shackLog.selectedContests; ref :> shackLog.contestSelectedAt;
            ref :> shackLog.contestSelections; }
        in headerSet : Boolean default true { ref :> shackLog.settingsPort.cabrilloHeader; }
        in cabrilloAnswer : CabrilloAnswer default CabrilloAnswer::fileGiven {
            ref :> shackLog.logFilePort.exportCabrillo; ref :> shackLog.contestSelections;
            ref :> shackLog.workedBeforePort.logReady; }
        objective { verify 'CL-010-21'; }
    }

    requirement <'CL-010-23'> 'The shack log kept whole' {
        subject shackLog : WstxShackLog::ShackLog;
        doc /* The shack log MUST keep every record of the shack's stations whole, in the order
             it took them, from one run of the shack to the next, give its readers the records as
             they are, and say whether it can use them (records, logReady, fileUsable).
             At the shack's start the shack log reads its kept records; then it is ready
             (logReady). When they cannot be read after its tries, or are not as it keeps them,
             fileUsable is false and the shack's start ends ('CL-005-09'); what is kept is left
             as it is. The read at the start ends with logReady true or with fileUsable false,
             and neither holds while it is tried. A file with an 'app_wstxrust_contact_id' twice
             is not as it keeps it.
             The shack log keeps its records, and what it keeps with them, in the settings'
             runDirectory ('CL-005-01'). At the start, kept and never kept are judged there. A
             shack log is kept there while its own mark stands in that directory: with the mark
             and without its records it cannot be used; with its records and without the mark
             they are read; without either it counts as never kept there and is empty, also when
             the operator removed the mark. After a change that succeeds the shack log writes its
             mark, unless the mark is known to stand. The mark is known to stand from a start
             that found it, or from a write of it that succeeded, until the shack log meets its
             records not found in the runDirectory; it does not read the mark again during the
             run. With its records read at the start, a read of the mark its store refuses
             counts as the mark not found and is not tried again. A write of the mark that its store refuses is not tried again
             and leaves the change done; the mark is then written after the next change that
             succeeds. A change of
             settingsDirectory does not write the mark into the new directory. In a run whose
             runDirectory is missing the shack log counts as never kept and reads, writes,
             creates, renames and removes nothing there for the whole run, also once the
             directory is there again; in such a run every ExportLog, and a LogImport that
             reaches its store ('CL-010-18'), fails at once (LogFailed). In a run whose read at
             the start made fileUsable false the shack log likewise writes, creates, renames and
             removes nothing there for the rest of the run, every ExportLog and a LogImport that
             reaches its store fail at once (LogFailed), and nothing is uploaded ('CL-010-33').
             A runDirectory that is not missing and cannot be read refuses the read.
             The shack log has one record for each 'app_wstxrust_contact_id'. A record is added
             at its end and keeps its place. A record kept is never changed and never removed;
             only a log import adds a confirmation to it ('CL-010-18'), and an upload to LoTW
             marks it sent ('CL-010-33').
             Every change, a record or a confirmation added, records marked sent,
             lotwUploadFailure set or removed ('CL-010-33') or contestSelections changed
             ('CL-010-21'), is made in one step: however the
             run ends during it, also by a loss of power, what is kept is as before the change or
             as the change leaves it, and the change is durable before the shack log counts it
             done.
             A read or a change its store refuses is tried again until LogLimits::retrySeconds of
             the time that has passed since its first refusal, and given up then, not before; a
             read at the start that still fails makes fileUsable false, a later one fails only
             the use it serves ('CL-010-04').
             A changed contestSelections is kept in one change once no record waits
             ('CL-010-04') and no other change is being made; a refusal of that change is tried
             until LogLimits::retrySeconds and the change given up then; after that, the next
             change that succeeds keeps it.
             Ranking reads the records and logReady over workedBefore; the controls read logReady
             over logAgainPort.
             An export (ExportLog via logFilePort) gives the records as they are, as the text of an
             ADIF file (ADIFFile): the line "ADIF Export", then one line for each of the fields
             adif_ver 3.1.8, created_timestamp (the UTC of the shack time of the export, YYYYMMDD
             HHMMSS), programid WSTXRUST and programversion (the version of the program), then
             "<eoh>", every line ending with a line feed; then each record as its fields from call
             to 'eqsl_qslrdate' in the order of ShackLogRecord, then 'app_wstxrust_contact_id'. A
             field is "<", its name in lower case, ":", the length of its value in characters, ">"
             and the value, with no type indicator. call, gridsquare, mode, 'rst_sent', 'rst_rcvd',
             'qso_date', 'time_on', 'qso_date_off', 'time_off', band, freq and 'station_callsign'
             are written also without a value, of length 0; every other field only with a value. One
             blank stands between two fields, and a record's line ends with a blank, "<eor>" and a
             line feed. The shack log keeps its records in this form. An export whose read its store
             refuses after the tries fails (LogFailed). An ExportLog that comes while the read at
             the start is tried waits until that read ends. After the start, records kept that are
             not found in the runDirectory are a refusal of its store: while the shack log holds
             a record, each read and each change is refused and nothing is written there; while
             it holds none, the shack log counts as kept without a record, and its next change of
             those named above writes there again, with its records, contestSelections as it
             holds them and the lotwUploadFailure kept. An ExportLog not answered when
             shackInService turns false ('CL-005-09') fails then (LogFailed), without waiting for
             its store. */
        @FollowsSource {
            reference = "ADIF 3.1.8, the ADI file format; WSJT-X at the behaviour baseline: the "
                + "record as AdifQso::to_adif (logbook/AdifQso.cpp) writes it";
        }
        @DiffersFromSource {
            what = "WSJT-X keeps wsjtx_log.adi beside its settings in its writable data "
                + "directory (Configuration.cpp writeable_data_dir_); the shack log keeps its "
                + "records beside the settings in the runDirectory ('CL-005-01').";
        }
        @LeftOpen {
            what = "how often the shack log tries again within LogLimits::retrySeconds of the "
                + "tries";
        }
        @CoderChoice { what = "an ExportLog during the read at the start"; }
        @CoderChoice {
            what = "when a changed contestSelections is kept, and after its change is given up";
        }
        @CoderChoice {
            what = "what is kept with the records, written again after they are found gone "
                + "while none is held";
        }
        @CoderChoice { what = "when the mark is written"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-005'> 'The shack log kept whole, read and exported' {
        subject shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def LogUse {
            enum readByRanking; enum exported; enum recordAdded; enum logImport;
            enum selectionChanged;
        }
        enum def KeptAtStart {
            enum present {
                doc /* The shack log is kept in the runDirectory as it keeps it. */
            }
            enum neverKept; enum keptThenMissing; enum notAsKept;
            enum recordsWithoutMark {
                doc /* The records kept stand in the runDirectory and the shack log's mark does
                       not; its runs: logUse readByRanking, and logUse recordAdded. */
            }
            enum directoryMissing { doc /* The runDirectory is missing. */ }
        }
        enum def Interruption { enum noInterruption; enum runEnded; enum powerLost; }
        enum def StoreRefuses {
            enum never;
            enum withinTries {
                doc /* Its runs: logUse readByRanking, and logUse selectionChanged. */
            }
            enum outlastsTries {
                doc /* Its runs: logUse readByRanking, and logUse selectionChanged. */
            }
            enum untilShackEnded {
                doc /* The store refuses an ExportLog's read, and shackInService turns false within
                       the tries; its run: logUse exported. */
            }
            enum fileGone {
                doc /* The records kept are removed from the runDirectory after the start while
                       the shack log holds a record; its runs: logUse exported, and logUse
                       recordAdded, and logUse logImport, and logUse selectionChanged. */
            }
            enum fileGoneEmpty {
                doc /* The records kept are removed from the runDirectory after the start while
                       the shack log holds no record; its runs: logUse exported, and logUse
                       recordAdded, and logUse logImport, and logUse selectionChanged. */
            }
        }
        in logUse : LogUse default LogUse::readByRanking {
            ref :> shackLog.workedBeforePort.records; ref :> shackLog.logFilePort.exportLog;
            ref :> shackLog.completedQSOPort.completedQSO;
            ref :> shackLog.logFilePort.logImport; ref :> shackLog.selectedContests;
            ref :> shackLog.contestSelectedAt; ref :> shackLog.contestSelections; }
        in keptAtStart : KeptAtStart default KeptAtStart::present {
            ref :> shackLog.records; ref :> shackLog.fileUsable;
            ref :> shackLog.settingsPort.runDirectory; }
        in interruption : Interruption default Interruption::noInterruption {
            ref :> shackLog.records; }
        in storeRefuses : StoreRefuses default StoreRefuses::never {
            ref :> shackLog.records; ref :> shackLog.shackInService;
            ref :> shackLog.logFilePort.exportLog; ref :> shackLog.settingsPort.runDirectory; }
        in gridKnown : Boolean default true { ref :> shackLog.completedQSOPort.completedQSO; }
        objective { verify 'CL-010-23'; }
    }

    requirement <'CL-010-04'> 'QSOs kept in the shack log' {
        subject shackLog : WstxShackLog::ShackLog;
        doc /* The shack log MUST take every CompletedQSO a station's QSO hands it, at once and
             always, without a question to the operator, keep it as one record, and pass each
             record kept on once ('CL-112-05'); it MUST say what became of each and whether one
             waits (QSOKept via logAgainPort, blockedQSO, givenUpQSOs, saving).
             A record taken and not yet kept is queued; queued records are kept at once, the
             oldest first, each added at the end ('CL-010-23'). A CompletedQSO whose
             'app_wstxrust_contact_id' a record or a queued record has adds no second record and
             gives no QSOKept.
             The record is the CompletedQSO as the QSO gives it ('CL-085-02'); the shack log adds
             only 'lotw_qsl_sent' N ('CL-010-33'). The rules of the fields of a record: call 3
             to 13 characters of A to Z, 0 to 9 and "/" with at least one digit; gridsquare a
             Maidenhead locator of 4 or 6 characters; mode FT8, or MFSK with submode FT4;
             'rst_sent' and 'rst_rcvd' a signed signal report of two digits from -50 to +49, an RST
             5n9 with n from 2 to 9, or an RS from 52 to 59; 'qso_date' and 'qso_date_off'
             YYYYMMDD, 'time_on' and 'time_off' HHMMSS, the end not before the start; band of the
             ADIF enumeration in lower case; freq in MHz with six decimals, within the band;
             'station_callsign' and operator as the settings' callsign and operatorCallsign;
             'my_gridsquare' the shack's grid locator; 'tx_pwr' watts, a positive decimal of at
             most 16 characters; 'comment' as the settings' qsoComment; 'prop_mode' of the ADIF
             enumeration Propagation Mode in capitals; stx and srx 1 to 4 digits; 'stx_string',
             'srx_string', 'contest_id', 'class', 'arrl_sect' and 'state' 1 to 32 printable ASCII
             characters without "<" and ">". The ADIF mode of a record is its submode in capitals
             when its mode is MFSK and it has a submode, else its mode in capitals. Its effective
             band is its band in lower case, else the band that holds freq, else unknown.
             When a keeping fails, its record and the records queued behind it are delayed at
             once, and so is each record taken while the tries run; then the shack log tries
             again as 'CL-010-23' says. The tries of the queued records run
             together: they begin with a keeping that fails while none runs, and a keeping that
             succeeds ends them. The records still queued when the tries are spent are given up
             together. In a run whose runDirectory is missing, or whose read at the start made
             fileUsable false, no keeping is tried: each record taken is given up at once
             ('CL-010-23'). A record given up is not in the shack log.
             Each record kept of a CompletedQSO gives one QSOKept when it is kept, also one kept
             after a delay; the QSOKepts go out in the order the records are kept.
             blockedQSO is the oldest record whose keeping is delayed and that is not yet kept or
             given up, absent while none is. givenUpQSOs holds each record given up in this run,
             in the order the shack log took them, until the operator closes it
             (CloseNotLogged via logAgainPort or logFilePort); a CloseNotLogged of a record
             givenUpQSOs does not name changes nothing. saving is true while a record is queued, a
             delayed one among them, and false when none waits. Every station's controls get the
             QSOKepts, blockedQSO, givenUpQSOs and saving (logAgainPort), and the ShackUI gets
             saving, blockedQSO and givenUpQSOs (logFilePort).
             The shack's end waits until saving is false, every record kept or given up
             ('CL-005-09'); an emergency halt halts the transmitter at once all the same. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-001'> 'A completed QSO kept once' {
        subject shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def QSOIdentity {
            enum newToLog; enum inShackLog;
            enum delayed {
                doc /* A record whose keeping is delayed (the store refuses) has the same
                       'app_wstxrust_contact_id'. */
            }
        }
        enum def Waiting {
            enum noWait;
            enum delayedThenKept {
                doc /* blockedQSO names the record while it waits, then one QSOKept. */
            }
            enum delayedThenGivenUp {
                doc /* blockedQSO names the record, then it stands in givenUpQSOs; no QSOKept. */
            }
            enum twoDelayedThenGivenUp {
                doc /* Two records, delayed together, both given up: blockedQSO names the older
                       while they wait, givenUpQSOs lists both, the older first. */
            }
            enum givenUpThenClosed {
                doc /* As delayedThenGivenUp, then the operator closes it: givenUpQSOs is empty
                       again. */
            }
            enum closedInShackUI {
                doc /* As givenUpThenClosed, the close coming over logFilePort. */
            }
            enum givenUpAtOnce {
                doc /* The runDirectory is missing, or the read at the start made fileUsable
                       false. */
            }
        }
        in identity : QSOIdentity default QSOIdentity::newToLog {
            ref :> shackLog.completedQSOPort.completedQSO; ref :> shackLog.records; }
        in waiting : Waiting default Waiting::noWait {
            ref :> shackLog.records; ref :> shackLog.completedQSOPort.completedQSO;
            ref :> shackLog.logAgainPort.closeNotLogged;
            ref :> shackLog.logFilePort.closeNotLogged;
            ref :> shackLog.settingsPort.runDirectory; ref :> shackLog.fileUsable; }
        objective { verify 'CL-010-04'; }
    }

    requirement <'CL-010-18'> 'The shack log updated from a file' {
        subject shackLog : WstxShackLog::ShackLog;
        doc /* When the operator or an agent asks for a log import of another log program's ADIF
             file (LogImport via logFilePort), the shack log MUST take the file's QSOs so that
             each QSO stands in it once (ImportResult, ImportRefused, LogLimits).
             The file is UTF-8; a byte order mark at its start is skipped. A file that does not
             begin with a tag has a header of any text and fields up to "<eoh>". A tag is a
             field's name, ":" and its length, with ":" and a type indicator or without, between
             "<" and ">", or "<eoh>" or "<eor>"; a tag is read in either case, and the length
             counts characters. A record ends with "<eor>". Between the fields of a record stands
             white space; other text after the value of a field ShackLogRecord does not name is
             left out with that field. Between "<eoh>" or "<eor>" and the next tag, and after the
             last "<eor>", stands white space; other text there, a control character aside, is
             malformed. White space is blank, tab, carriage return and line feed.
             A file is refused whole, and nothing of it is kept, when it cannot be read as ADIF
             (bytes that are not UTF-8 and a control character other than tab, carriage return
             and line feed outside a value, unsupportedCharacter; a broken tag, a missing "<eoh>"
             or "<eor>", an "<eoh>" after the header and an "<eor>" without a field before it,
             malformed; a length beyond the end of the file, lengthMismatch; a field name longer
             than the shack log takes, fieldTooLong); when one of its records lacks call,
             'qso_date', 'time_on' or mode, missingRequiredField, or has a field of
             ShackLogRecord twice, malformed; and when a value of a field of ShackLogRecord is
             faulty.
             A control character other than tab, carriage return and line feed between a value
             and the next tag is outside a value: unsupportedCharacter, named before every fault
             of that value, wherever it stands in that text, and also after a field
             ShackLogRecord does not name.
             A value is faulty when it is longer than LogLimits::fieldCharactersMax, contains a
             character that is not printable ASCII, is followed by other text than white space,
             or is outside the limits for a file. A value's fault is named in this order: text
             after it (lengthMismatch), longer than fieldCharactersMax (fieldTooLong), a control
             character or one not printable ASCII (unsupportedCharacter), outside the limits for
             a file (invalidValue); the first that applies is named, and every two neighbouring
             faults can both apply to one value.
             The limits for a file: call, 'station_callsign' and operator 1 to 32 letters, digits
             and "/"; a grid a Maidenhead locator of 2, 4, 6 or 8 characters; mode and submode 1
             to 32 letters, digits and "-"; a signal report at most 16 characters; a date a day
             of the calendar from 1930 on; a time HHMM or HHMMSS; band and 'prop_mode' of their
             ADIF enumerations in either case; freq, 'freq_rx' and 'tx_pwr' positive decimals;
             'app_wstxrust_contact_id' a UUID once in lower case; every other field as
             ShackLogRecord says. 'comment', name, 'sat_name' and 'sat_mode' take any value that
             is not faulty.
             ADIFault names bytes that are not UTF-8 first, as unsupportedCharacter without a
             record; otherwise the first fault in the order of the file, with its record. Of two
             faults of two records the earlier is named. ADIFault::field names the first missing
             one of call, 'qso_date', 'time_on' and mode, in this order; any two can be missing
             together. A missing field stands at the end of its record, after the faults of its
             fields: a faulty field and a missing one can both apply, and the faulty one is
             named. A last record without "<eor>" is named malformed, also when it lacks one of these
             fields. Every field ShackLogRecord does not name is left out and is no fault. An empty
             value is an absent field. An 'app_wstxrust_contact_id' is kept in lower case.
             Values are kept as written.
             A record is present when its 'app_wstxrust_contact_id' is in the shack log or was
             added before it from this file, or when such a record has the same callsign without
             regard to letter case, the same effective band, the same ADIF mode ('CL-010-04') and
             a start at most LogLimits::consolidationSeconds from its own. When several are so
             present, the one with its 'app_wstxrust_contact_id' takes its confirmation, else the
             first of them in the order of the shack log, the records added from this file after
             the others. A time without seconds starts at second 0. An unknown band equals only
             an unknown band.
             A present record stays as it is, but for its confirmation: for each of LoTW, QSL
             card and eQSL that the file's record confirms with Y or V and the present one does
             not, the present record takes the status and, where the file gives them, its date
             and its via. A confirmation is never taken away or lowered.
             Every other record is added at the end, in the order of the file, with a new
             'app_wstxrust_contact_id', a UUID, when it has none, and with 'lotw_qsl_sent' N when
             it has none ('CL-010-33').
             The records added and those whose confirmation changed are kept in one change
             ('CL-010-23').
             A log import that comes after ShackEnds is refused at once, with shackClosing
             (ImportRefused), whatever else applies. Any other ends without its result in this
             order, and the order counts: refused while Auto is on at a station of the shack
             (autoOnAtStations, 'CL-119-09'), with autoOn (ImportRefused); refused for a fault of
             the file, with fileFault and the fault (ImportRefused); failed when it reaches its
             store and fails there (LogFailed, 'CL-010-23'). The first two can both apply; a
             LogImport reaches its store only as a file without a fault, so the last two cannot.
             A log import that comes before ShackEnds waits while the shack log is saving
             ('CL-010-04'); then it is judged by this order and carried out against the records
             kept. A CompletedQSO taken while its change is made is queued and kept after it. */
        @FollowsSource { reference = "ADIF 3.1.8, the ADI file format"; }
        @LeftOpen {
            what = "the longest field name the shack log takes, at least the longest it writes "
                + "itself, 'app_wstxrust_contact_id' (23 characters): a limit that guards memory";
        }
        @CoderChoice {
            what = "the fault of a last record without <eor> that also lacks a required field";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-002'> 'An ADIF file taken into the shack log' {
        subject shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def ImportContent {
            enum presentRecords; enum newRecords; enum presentInFile; enum severalPresent;
        }
        enum def IdGiven { enum idAbsent; enum upperCaseUUID; }
        enum def QueuedAtImport {
            enum noneQueued;
            enum queuedThenKept {
                doc /* A record whose keeping is delayed (the store refuses) when the log import
                       comes, whose id the file holds, is then kept. */
            }
            enum queuedThenGivenUp {
                doc /* A record whose keeping is delayed (the store refuses) when the log import
                       comes, whose id the file holds, is then given up. */
            }
            enum autoOnWhileWaiting {
                doc /* A record whose keeping is delayed (the store refuses) when the log import
                       comes, Auto comes on at a station while it waits, and the record is then
                       kept: refused with autoOn, nothing of the file kept. */
            }
        }
        in importContent : ImportContent default ImportContent::presentRecords {
            ref :> shackLog.logFilePort.logImport; }
        in idGiven : IdGiven default IdGiven::idAbsent {
            ref :> shackLog.logFilePort.logImport; }
        in queuedAtImport : QueuedAtImport default QueuedAtImport::noneQueued {
            ref :> shackLog.completedQSOPort.completedQSO; ref :> shackLog.records;
            ref :> shackLog.autoOnAtStations; ref :> shackLog.logFilePort.logImport; }
        in autoOnAtAStation : Boolean default false {
            ref :> shackLog.autoOnAtStations; ref :> shackLog.logFilePort.importRefused; }
        objective { verify 'CL-010-18'; }
    }

    requirement <'CL-010-33'> 'The QSOs uploaded to LoTW at the shack\'s end' {
        subject shackLog : WstxShackLog::ShackLog;
        doc /* At the shack's end the shack log MUST upload every record not yet sent to LoTW
             (lotwUpload), mark the records of each upload TQSL takes as sent, keep every other
             not yet sent for the next end of the shack, and say why an upload failed
             (lotwUploadFailure, lotwUploadDone).
             A record is not yet sent while its 'lotw_qsl_sent' is other than Y in either case.
             The upload begins at ShackEnds once saving is false ('CL-010-04') and no log import
             waits or is being carried out ('CL-010-18'): a log import that waited has ended,
             with its result, refused or failed; one that comes after ShackEnds is refused
             ('CL-010-18') and is not waited for. It takes the settings' lotwStationLocation and
             tqslPath (settingsPort) as they are then. With no
             lotwStationLocation, or no record not yet sent, there is no upload, and
             lotwUploadFailure stays as it is. Otherwise the shack log writes the records not yet
             sent, in the order of the shack log, into one ADIF file as an export writes them
             ('CL-010-23'), and runs TQSL with it as LoTWUploadLink says: the program tqslPath
             names, or while it names none tqsl as the PC finds it by its search path.
             TQSL's exit code 0, 8 or 9 takes the upload (8 and 9: TQSL skipped some or all QSOs,
             those LoTW holds already or TQSL refuses, which a second upload would skip again): the
             records of the file get 'lotw_qsl_sent' Y and 'lotw_qslsdate' the UTC day of the
             shack time (shackTimePort) in one change ('CL-010-23'), and lotwUploadFailure goes.
             Every other end fails the upload, with its LoTWUploadCause: the ADIF file could not
             be written, fileNotWritten, and TQSL is not run; TQSL not started, tqslNotFound;
             another exit code, a missing callsign certificate among them, tqslFailed with the
             code; TQSL not ended within LogLimits::lotwUploadMaxSeconds from its start, of the
             time that has passed, timeLimit, and the shack log ends TQSL's process. A failed
             upload marks nothing: its records stay not yet sent and go with the next end of the
             shack; lotwUploadFailure names the cause and the records not yet sent.
             The change that follows TQSL's end or the file not written, the marking with
             lotwUploadFailure gone or lotwUploadFailure set, is a change of 'CL-010-23' with its
             tries of LogLimits::retrySeconds. A change its store refuses after the tries leaves
             what is kept as it was: the records stay not yet sent, and the lotwUploadFailure kept
             stays the one before; the shack log's own lotwUploadFailure holds the new value for
             the rest of the run: absent after an upload TQSL takes, otherwise its cause.
             A run that ends otherwise, by a crash or a loss of power, also during an upload,
             marks nothing, and its records not yet sent go with the next end of the shack.
             lotwUploadDone is false from the shack's start and true once the change that follows
             the upload is kept or its tries are spent, or, where there is no upload, when the
             upload would begin; the shack ends only then ('CL-005-09').
             lotwUploadFailure stands from the end of a failed upload, and from each start until
             an upload is taken; the ShackUI shows it (logFilePort, 'CL-010-31'). TQSL and the
             callsign certificate of the station location are the operator's, installed on the
             shack's PC. The confirmations
             of LoTW come back by a log import of LoTW's ADIF file ('CL-010-18'). */
        @DiffersFromSource {
            what = "WSJT-X does not upload to LoTW: the operator runs TQSL himself; the shack log "
                + "uploads its records at the shack's end through TQSL ('CL-010-33').";
        }
        @FollowsSource {
            reference = "ADIF 3.1.8: LOTW_QSL_SENT and LOTW_QSLSDATE, values of QSL Sent";
        }
        @LeftOpen {
            what = "where the ADIF file of an upload stands on the PC; it is removed at each end "
                + "of the upload named above, a file not written whole among them";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-008'> 'The records uploaded to LoTW or kept not yet sent' {
        subject shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def UploadEnd {
            enum exitCode0; enum exitCode8or9; enum otherExitCode; enum noTQSL; enum timeLimit;
            enum noStationLocation;
        }
        enum def ImportAtEnd {
            enum noImport;
            enum carriedOut {
                doc /* A log import waits at ShackEnds while a record is delayed; it is carried
                       out; the upload begins after it and holds the records it added that are not
                       yet sent. */
            }
        }
        in uploadEnd : UploadEnd default UploadEnd::exitCode0 {
            ref :> shackLog.settingsPort.lotwStationLocation;
            ref :> shackLog.settingsPort.tqslPath; ref :> shackLog.logLimits;
            ref :> shackLog.lotwUploadPort; }
        in importAtEnd : ImportAtEnd default ImportAtEnd::noImport {
            ref :> shackLog.logFilePort.logImport; ref :> shackLog.records;
            ref :> shackLog.completedQSOPort.completedQSO; }
        in markingRefused : Boolean default false {
            doc /* True: TQSL takes the upload with exit code 0, and the store refuses the change
                   that marks the records sent until the tries are spent. */
            ref :> shackLog.records; ref :> shackLog.lotwUploadFailure; }
        objective { verify 'CL-010-33'; }
    }

    verification <'TC-011-030'> 'TQSL found, run and ended at the shack\'s end' {
        subject shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 3; }
        enum def TQSLFound { enum byPath; enum bySearchPath; enum notFound; }
        enum def TQSLEnd { enum exitZero; enum otherExitCode; enum noEnd; }
        in tqslFound : TQSLFound default TQSLFound::byPath {
            ref :> shackLog.settingsPort.tqslPath; ref :> shackLog.lotwUploadPort; }
        in tqslEnd : TQSLEnd default TQSLEnd::exitZero { ref :> shackLog.lotwUploadPort; }
        assert constraint endNeedsStart {
            tqslFound != TQSLFound::notFound or tqslEnd == TQSLEnd::exitZero }
        objective { verify 'CL-010-33'; }
    }

    requirement <'CL-085-03'> 'The contest serial' {
        subject shackLog : WstxShackLog::ShackLog;
        doc /* The shack log MUST keep the contest serial the shack transmits next, one for the
             shack and all its stations, and give it to every station's QSO (nextContestSerial via
             completedQSOPort).
             It counts up by one with each CompletedQSO taken that carries an 'stx_string', also
             one later given up; a CompletedQSO whose 'app_wstxrust_contact_id' a record or a
             queued record has counts nothing.
             It is set anew only at the shack's start and at a selection of a contest at a station
             while no station has a contest selected: at the shack's start, 1 plus the highest
             stx among the records in the windows of 'CL-010-21' (contestSelections) of the
             contests the stations have selected then, 1 when there is none or no station has
             one; at such a selection, 1. An stx that is not 1 to 4 digits counts as none. Every
             other selection, a station joining a contest another station has selected among
             them, leaves it as it is.
             A message the QSO made before the serial counted up keeps the serial it was made
             with. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-085-007'> 'The contest serial counted' {
        subject shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def SerialActivity { enum withoutExchange; enum withExchange; }
        enum def SelectionMoment {
            enum noContestSelected;
            enum selectedAtStart {
                doc /* A contest selected at the shack's start whose window holds records with an
                       stx. */
            }
            enum firstSelection {
                doc /* After a QSO with a contest's QSO exchange has made nextContestSerial 2, the
                       contest is deselected, so that no station has one, and a contest selected
                       at a station sets nextContestSerial back to 1; its run: serialActivity
                       withExchange. */
            }
            enum joinedSelection {
                doc /* After a QSO with a contest's QSO exchange has made nextContestSerial 2, a
                       station selects a contest another station has selected: nextContestSerial
                       stays 2; its run: serialActivity withExchange. */
            }
        }
        in serialActivity : SerialActivity default SerialActivity::withoutExchange {
            ref :> shackLog.completedQSOPort.completedQSO; }
        in selectionMoment : SelectionMoment default SelectionMoment::noContestSelected {
            ref :> shackLog.selectedContests; ref :> shackLog.contestSelections; }
        objective { verify 'CL-085-03'; }
    }

    requirement <'CL-112-05'> 'A logged QSO given to the external log' {
        subject shackLog : WstxShackLog::ShackLog;
        doc /* The shack log MUST give the external log each record it keeps of a CompletedQSO,
             once, when it is kept; give it again the last record of a station when the operator
             asks with Log again in that station's controls; and give it each DX call a single
             click in Band Activity gives (externalLogPort).
             No record of a log import and no record given up is given ('CL-010-04').
             Log again (LogAgain via logAgainPort) gives the last record of the asking station that
             the shack log has kept in this run (lastQSOOfStation) again, for an external log
             that missed it, and adds nothing to the shack log. It is answered (LogAgainAnswer)
             with given true, or false while that station has no record kept in this run.
             The DX call (dxCallPort) is given as it comes; it changes no QSO and no
             transmission.
             Over the externalLogMessages connection each record goes as QSO Logged and then
             Logged ADIF, under the Id of the station whose QSO it is, to each open UDPTarget that
             selects them (ExternalLogLink::loggedFields, 'CL-040-01'); Logged ADIF names the
             program WSTXRUST in its header.
             The shack takes no command from the external log. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/MessageClient.cpp qso_logged "
                + "and logged_ADIF for each logged QSO, and the DX call of its Status";
        }
        @DiffersFromSource {
            what = "WSJT-X's Log QSO logs the QSO in progress; Log again only gives the "
                + "station's last record again, since every completed QSO is logged at its "
                + "completion ('CL-112-05').";
        }
        @DiffersFromSource {
            what = "WSJT-X names WSJT-X as programid of Logged ADIF; the shack names WSTXRUST "
                + "('CL-112-05').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-040-01'> 'The links to the external logs' {
        subject link : WstxShackLog::ExternalLogLink;
        doc /* While the shack is in service (shackInService, 'CL-005-09'), the
             externalLogMessages connection MUST keep a link to every enabled UDPTarget of the
             settings, send each the messages of the WSJT-X UDP protocol it selects of Heartbeat,
             Status, Decode, Clear, QSO Logged, Logged ADIF and Close, for each station as one
             instance of that protocol, and take nothing from an external log but the header
             schema.
             The links open when shackInService turns true, and no link opens while it is false,
             so a start that ends refused sends nothing. When it turns false, every open link
             closes without waiting for the network; one that selects Close first gets it once
             for each station, as its last datagram.
             A link to a host name opens once the name resolves, and the shack log does not wait
             for it; until then the link is not open and its UDPTarget shows no condition, and a
             name that does not resolve is a link that cannot be opened. The link sets no
             time limit of its own on a name resolving: a link waits for its name until the PC
             answers or gives up on it, and a name the PC gives up on does not resolve. A name
             that resolves to several addresses opens its link to the first the PC gives.
             ShackEnds changes nothing on the links: Heartbeat, Status, Decode, Clear, QSO Logged
             and Logged ADIF go out after it as at any other time, those of a record kept after a
             delay during the closing among them ('CL-112-05').
             A station's Id is the instance name (ProtocolValues::instanceName), " - " and the
             station's letter; every datagram carries the Id of the station it is of.
             A message goes to a UDPTarget only while its link is open and only when the
             UDPTarget selects it; one due while the link is not open is not sent later.
             A UDPTarget of a new list whose address, port, enabled, multicastTtl and
             multicastInterface are those of one before keeps its link; its new selection
             counts from the next datagram. Every other UDPTarget gets a new link; one that left
             the list or changed one of these five gets Close for each station first, by its
             selection before.
             To a multicast address it sends with multicastTtl as the TTL or hop limit, through
             multicastInterface, with multicast loopback on; without one the system chooses.
             When a link opens and every pulseSeconds after, of the time that has passed, it gets
             a Heartbeat for each station, naming schemaMax, the product's version and an empty
             revision.
             The header schema starts at firstSchema and is raised to that of each datagram
             that arrives on the link and can be read, from any address and with any Id (a
             datagram can be read when it begins with the protocol's magic number, a schema from
             1 to schemaMax, a message type and a whole Id; one naming a schema above schemaMax
             cannot), when it is higher; it is never lowered. Of a datagram that arrives nothing
             else is taken and none is answered.
             A UDPTarget whose link cannot be opened is sent nothing and shows socketUnavailable
             until the settings change it or the shack starts again; a datagram that cannot be
             sent shows sendFailed until the next is sent, and is not sent again. The shack log
             gives the controls each UDPTarget's condition (udpConditions). */
        @DiffersFromSource {
            what = "WSJT-X sends to one UDP server and acts on Reply, Free Text and its other "
                + "commands while Accept UDP requests is on; the shack sends to a list of "
                + "UDPTargets, acts on no command and has no such setting ('CL-040-01').";
        }
        @DiffersFromSource {
            what = "WSJT-X sends each multicast datagram through each interface of its list "
                + "(Network/MessageClient.cpp); the shack sends it through the one interface "
                + "multicastInterface names, or the system's choice ('CL-040-01').";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/NetworkMessage.hpp (pulse, "
                + "schema), Network/NetworkMessage.cpp Reader (a schema above its own is an "
                + "unrecognized message schema), Network/MessageClient.cpp (the heartbeat a "
                + "QTimer; Close sent in MessageClient::impl::closedown, which its destructor "
                + "calls, the last datagram of the run), and main.cpp, the Id of an instance "
                + "started with --rig-name ('WSJT-X - <rig-name>')";
        }
        @CoderChoice { what = "how long a host name may take to resolve"; }
        @CoderChoice { what = "the address of a host name that resolves to several"; }
        @ImplementedIn {
            module = "crates/shacklog/src/external_log.rs; crates/shacklog/src/protocol.rs; "
                + "crates/shacklog/src/limits.rs; crates/shacklog/src/operating_system.rs";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-012-001'> 'The UDPTargets\' links carried over UDP' {
        subject link : WstxShackLog::ExternalLogLink;
        in ref shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 3; }
        enum def UDPTargetAddress { enum unicast; enum multicastV4; enum multicastV6; }
        enum def InterfaceGiven {
            enum noInterface;
            enum v4Address { doc /* its run: address multicastV4 */ }
            enum v6Index { doc /* its run: address multicastV6 */ }
        }
        enum def ExternalLogDatagram { enum noDatagram; enum higherSchema; }
        in address : UDPTargetAddress default UDPTargetAddress::unicast {
            ref :> shackLog.settingsPort.udpTargets; }
        in multicastInterface : InterfaceGiven default InterfaceGiven::noInterface {
            ref :> shackLog.settingsPort.udpTargets; }
        in datagram : ExternalLogDatagram default ExternalLogDatagram::noDatagram {
            ref :> link.externalLog.headerSchema; }
        assert constraint interfaceFitsAddress {
            (multicastInterface != InterfaceGiven::v4Address
                or address != UDPTargetAddress::multicastV6)
            and (multicastInterface != InterfaceGiven::v6Index
                or address != UDPTargetAddress::multicastV4) }
        objective { verify 'CL-040-01'; }
    }

    verification <'TC-012-030'> 'What each UDPTarget gets and when' {
        subject link : WstxShackLog::ExternalLogLink;
        in ref shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def Selection { enum allMessages; enum statusAndClose; }
        enum def LinkTrigger {
            enum pulse; enum messagesOnly; enum settingsChanged; enum settingsDropClose;
            enum removed;
            enum shackEnded { doc /* shackInService turns false. */ }
            enum neverInService { doc /* shackInService stays false. */ }
            enum openedLate {
                doc /* The address is a host name whose link opens after shackInService has
                       turned true and a Status was due: that Status is not sent later, and the
                       Heartbeat and the Status go out when the link opens. */
            }
        }
        enum def ExternalLogDatagram {
            enum noDatagram; enum higherSchema; enum higherSchemaElsewhere;
            enum lowerAfterHigher; enum unreadableFirst;
            enum aboveSchemaMax {
                doc /* A datagram naming schemaMax + 1: the header schema stays. */
            }
        }
        in enabled : Boolean default true { ref :> shackLog.settingsPort.udpTargets; }
        in selection : Selection default Selection::allMessages {
            ref :> shackLog.settingsPort.udpTargets; }
        in trigger : LinkTrigger default LinkTrigger::pulse {
            ref :> shackLog.settingsPort.udpTargets; ref :> link.protocolValues;
            ref :> shackLog.shackInService; }
        in datagram : ExternalLogDatagram default ExternalLogDatagram::noDatagram {
            ref :> link.externalLog.headerSchema; }
        assert constraint datagramNeedsLink {
            datagram == ExternalLogDatagram::noDatagram or enabled }
        objective { verify 'CL-040-01'; }
    }

    requirement <'CL-040-07'> 'The Status of each station' {
        subject link : WstxShackLog::ExternalLogLink;
        doc /* While the shack is in service ('CL-040-01'), the externalLogMessages connection
             MUST give each open UDPTarget that selects Status the Status of each station
             (stationStatus via stationReportsPort), when its link opens and whenever a value of
             that station's Status changes, and at no other time.
             Status carries: Id and Configuration Name the station's Id ('CL-040-01'); Dial
             Frequency (Hz) its dialFrequency, 0 without one; Mode and Tx Mode "FT8" or "FT4"
             by its OperatingMode; DX call the QSO's other station (otherCallsign) or the
             callsign the operator clicked last in the station's Band Activity (dxCallGiven of its
             letter), whichever changed last, empty before either; DX grid the QSO's otherGrid
             while DX call is the QSO's other station, else empty; Report the signal report of
             reportSent when it is one, as a whole number in decimal, with a minus sign when it is
             negative and no plus sign and no leading zero (-12, -5, 0, 5), else empty; Tx Enabled autoOn; Transmitting onAir;
             Decoding decoding; Rx DF and Tx DF rxOffset and txOffset in Hz; DE call and DE grid
             callsign and gridLocator; Tx Watchdog false; Sub-mode empty; Fast mode false;
             Special Operation Mode by activityInForce: none 0, naVHF 1, euVHF 2, fieldDay 3,
             rtty 4, wwDigi 5, hound 7, arrlDigi 8; Frequency Tolerance and T/R Period the value
             the source reads as not applicable, as WSJT-X gives them in FT8 and FT4; Tx Message
             messageToSend, empty without one. */
        @DiffersFromSource {
            what = "WSJT-X's DX call is its DX Call field, which calling a station sets; the "
                + "station's is also the callsign the operator single-clicks in Band Activity, "
                + "whichever changed last ('CL-040-07').";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp statusUpdate, "
                + "Network/NetworkMessage.hpp (Status), the report as QString::number of the "
                + "report's spin box";
        }
        @ImplementedIn {
            module = "crates/shacklog/src/external_log.rs; crates/shacklog/src/protocol.rs";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-012-007'> 'The Status of each station sent' {
        subject link : WstxShackLog::ExternalLogLink;
        in ref shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def StatusTrigger { enum valueChanged; enum sameValues; enum linkOpens; }
        enum def DXCallSource { enum noneYet; enum clicked; enum qsoOther; enum clickedAfterQSO; }
        enum def StationsRunning { enum oneStation; enum severalStations; }
        in trigger : StatusTrigger default StatusTrigger::valueChanged {
            ref :> link.shackLog.stationStatus;
            ref :> shackLog.settingsPort.udpTargets; }
        in dxCallSource : DXCallSource default DXCallSource::clicked {
            ref :> link.shackLog.dxCallGiven;
            ref :> link.shackLog.stationStatus.otherCallsign; }
        in activity : WstxQSO::QSO::Activity default WstxQSO::QSO::Activity::none {
            ref :> link.shackLog.stationStatus.activityInForce; }
        in stations : StationsRunning default StationsRunning::oneStation {
            ref :> link.shackLog.stationStatus; }
        objective { verify 'CL-040-07'; }
    }

    verification <'TC-112-005'> 'A logged QSO sent as QSO Logged and Logged ADIF' {
        subject shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def ExchangeFields { enum noExchange; enum both; enum sentOnly; }
        enum def RecordFields { enum complete; enum sparse; }
        enum def RecordMode { enum modeOnly; enum mfskWithSubmode; }
        enum def SendTrigger { enum completed; enum logAgain; enum logAgainWithoutQSO; }
        in qsoExchange : ExchangeFields default ExchangeFields::noExchange {
            ref :> shackLog.externalLogPort.completedQSO.'stx_string';
            ref :> shackLog.externalLogPort.completedQSO.'srx_string'; }
        in recordMode : RecordMode default RecordMode::modeOnly {
            ref :> shackLog.externalLogPort.completedQSO.mode; }
        in fields : RecordFields default RecordFields::complete {
            ref :> shackLog.externalLogPort.completedQSO; }
        in trigger : SendTrigger default SendTrigger::completed {
            ref :> shackLog.externalLogPort.completedQSO; ref :> shackLog.logAgainPort.logAgain; }
        objective { verify 'CL-112-05'; }
    }

    requirement <'CL-040-04'> 'Each decoded message sent once' {
        subject shackLog : WstxShackLog::ShackLog;
        doc /* The shack log MUST send each decoded message a station's band picture gives it
             (stationDecode via stationReportsPort) once, as Decode, over the externalLogMessages
             connection to each open UDPTarget that selects Decode ('CL-040-01'), and never
             again: not at Log again and not to a link that opens later.
             Decode carries: Id the station's Id ('CL-040-01'); New true; Time the time of day in
             UTC of the message's periodStartMs, to the second; snr its snrDb; Delta time (S) its
             dt; Delta frequency (Hz) its frequency in Hz; Mode "~" for FT8 and "+" for FT4;
             Message its content; Low confidence its lowConfidence; Off air false.
             A decoded message a station gives before ProtocolValues::decodeHoldShare of the
             period of its OperatingMode (OperatingModeFigures) has passed since that station's
             last DecodesCleared is not sent; the hold counts the time that has passed. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/NetworkMessage.hpp (Decode), "
                + "Network/MessageClient.cpp decode, widgets/mainwindow.cpp postDecode and "
                + "no_decodes_to_UDP after a band change";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-112-003'> 'Each decoded message sent once as a Decode' {
        subject shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def DecodeGiven { enum ft8; enum ft4; enum lowConfidence; enum twoStations; }
        enum def DecodeMoment { enum afterHold; enum withinHold; }
        enum def DecodeTrigger { enum given; enum logAgain; enum linkOpensLater; }
        in decode : DecodeGiven default DecodeGiven::ft8 {
            ref :> shackLog.stationReportsPort.stationDecode; }
        in moment : DecodeMoment default DecodeMoment::afterHold {
            ref :> shackLog.stationReportsPort.decodesCleared; }
        in trigger : DecodeTrigger default DecodeTrigger::given {
            ref :> shackLog.logAgainPort.logAgain; ref :> shackLog.settingsPort.udpTargets; }
        in selected : Boolean default true { ref :> shackLog.settingsPort.udpTargets; }
        objective { verify 'CL-040-04'; }
    }

    requirement <'CL-040-10'> 'Clear on a band change' {
        subject shackLog : WstxShackLog::ShackLog;
        doc /* The shack log MUST send Clear once for each DecodesCleared a station's band picture
             gives it (decodesCleared via stationReportsPort), over the externalLogMessages
             connection to each open UDPTarget that selects Clear, under the station's Id
             ('CL-040-01'), and at no other time. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/NetworkMessage.hpp (Clear), "
                + "Network/MessageClient.cpp decodes_cleared";
        }
        @DiffersFromSource {
            what = "WSJT-X sends Clear when the operator erases Band Activity and when it "
                + "closes, and none at a band change; the shack sends it at each change of a "
                + "station's band, and Erase, which empties only the station's view, sends none "
                + "('CL-040-10').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-012-010'> 'Clear sent on a band change' {
        subject shackLog : WstxShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def ClearTrigger { enum bandChanged; enum decodeOnly; }
        in trigger : ClearTrigger default ClearTrigger::bandChanged {
            ref :> shackLog.stationReportsPort.decodesCleared;
            ref :> shackLog.stationReportsPort.stationDecode; }
        in selected : Boolean default true { ref :> shackLog.settingsPort.udpTargets; }
        objective { verify 'CL-040-10'; }
    }
}
