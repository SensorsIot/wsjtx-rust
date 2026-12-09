package WstxLogbook {
    private import ScalarValues::*;
    private import WstxLogPart::LogService;
    private import WstxLogControl::LogRequest;
    private import WstxLogControl::LogRefused;
    private import WstxLogControl::LogFailed;
    private import WstxLogControl::ReadLogbook;
    private import WstxLogControl::LogbookRecordsAnswer;
    private import WstxLogControl::ReadNewestLogRecord;
    private import WstxLogControl::NewestLogRecordAnswer;
    private import WstxLogControl::ExportLogbook;
    private import WstxLogControl::ExportLogbookAnswer;
    private import WstxLogControl::UpdateFromFile;
    private import WstxLogControl::UpdateResult;
    private import WstxOperatingChain::CompletedQSO;
    private import WstxOperatingChain::LogAnswer;
    private import WstxOperatingChain::CompletedQSORefused;
    private import WstxOperatingChain::CompletedQSOFailed;
    private import WstxOperatingChain::LoggedQSO;
    private import WstxLogControl::LogAttempt;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelNotes::LeftOpen;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementedIn;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-010-23'> 'The logbook kept whole in its file' {
        subject log : LogService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, the log MUST keep the shack's logbook whole in one
             file of the shack's folder in which every station of the shack saves its QSOs,
             in the order in which its records were added, and answer each ReadLogbook, each
             ReadNewestLogRecord and each export with the logbook as it is
             (LogbookAvailability, LogbookFile, LogbookHeader, ADIField, GoodLogbookFile).
             The log first reads the file when the first LogContext that
             WstxStationAuthority::'CL-005-08' gives comes, in the folder it names
             (LogContext::folder), and keeps the logbook until the StationRun ends.
             The log reads and changes no other logbook file: a file LogbookFile::fileName in
             another folder, a profile's folder among them, stays as it is, and its QSOs come
             into the logbook only by an update (CL-010-18).
             The file's lock is the system's exclusive lock on the file
             LogbookFile::lockFileName: the log reads and changes the logbook file only while
             it has that lock, which a log of another station waits for, and a change starts
             from the file as read before it, without the lock given up between them.
             A blockage of the file is a time in which the log cannot open, read or write the
             logbook file or its lock file; a file it reads that is no GoodLogbookFile is no
             blockage.
             A log that wants the lock while another station has it waits until the lock is
             free; that wait is no blockage of the file and counts no try.
             A lock file that the log cannot open or create is a blockage of the file.
             A log has the lock only for one read of the file, or for one read and the one
             change that starts from it.
             The file is the header and one line for each record.
             A record is written as the fields of LogRecord from call to 'eqsl_qslrdate'
             in the order of their declaration, then 'app_wstxrust_contact_id'.
             The fields call, gridsquare, mode, 'rst_sent', 'rst_rcvd', 'qso_date',
             'time_on', 'qso_date_off', 'time_off', band, freq and 'station_callsign' are
             written also without a value, as an empty field; every other field is written
             only with a value.
             One space stands between two fields of a record, and its line ends with a
             space, "<eor>" and a line feed.
             The logbook has one record for each 'app_wstxrust_contact_id'.
             A record is added at the end and keeps its index.
             A saved record is not changed and not removed; the one exception is a
             confirmation that an update adds to it (CL-010-18).
             Every change of the file, a record added or a confirmation added, is made in
             one step: whenever the file is read, also after the station stopped or the PC
             lost power during the change, it is as it was before the change or as the
             change leaves it, and the change is durable before the log reports it done.
             After a change the file is a GoodLogbookFile, and its header is the one of the
             station that made the change (LogbookHeader).
             A change that fails leaves the file and the logbook as they were, and no other
             file behind; a change that a stop of the station or a loss of power interrupts
             may leave one file of the log's own beside it, which nothing reads.
             Before the log uses the logbook (to save, to answer a ReadLogbook or a
             ReadNewestLogRecord, to export or to update), it reads the file again when the
             file has changed since this log last read or wrote it, and takes in what another
             station changed.
             A missing file is an empty logbook, unless this log has found the file at an
             earlier read of this StationRun or has written it; then it is a blockage of the
             file.
             A read or a change that a blockage of the file stops is made again, as a delayed
             record is saved again (CL-010-04). At station start a file the log still cannot read
             after those tries makes the logbook unavailable. After the station start a
             blockage that outlasts the tries stops only the use it meets, also before the
             log knows whether the file has changed: a record is delayed (CL-010-04), and a
             ReadLogbook, a ReadNewestLogRecord, an export or an update fails with
             storageUnavailable (LogFailed); the next use reads again.
             A file that is no GoodLogbookFile makes the logbook unavailable, at station start
             and at every later read, and the log leaves the file as it is.
             A ReadLogbook gives the records from its first index on, in the order of the
             logbook, as many as it asks or all; a first index at or beyond the number of
             records gives none. A ReadNewestLogRecord gives the last record of the logbook,
             whatever wrote it, and none while it has none.
             The export is the logbook as it is when asked for, as the text of an ADIF file;
             it begins with the header of an export (LogbookHeader) and contains every record
             as the file has it.
             The log sends its LogReadiness on control and on logbookRecords at station start
             and with every change of it. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @FollowsSource {
            reference = "ADIF 3.1.8, the ADI file format; WSJT-X at the behaviour "
                + "baseline (WstxRequirements::BehaviorBaseline): the record as "
                + "AdifQso::to_adif (logbook/AdifQso.cpp) writes it";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def LogbookAvailability {
        doc /* Whether the log can use the shack's logbook.
             In LogReadiness, reading and unavailable are reported as the literals of
             LogNotReady of their name, and available by ready.
             Every Boolean attribute is false at station start. recordSaved, recordDelayed
             and triesSpent are true at their event and false again once it is taken.
             An input that makes the log read the file (CL-010-23) is taken after that
             read, in the state the read leaves.
             LogContext and LogConfigured are taken at once in every state, have no answer
             and change no state; the first LogContext starts the read of the state reading.
             An event in a state that has no transition for it leaves the state as it is;
             what the log answers to it stands in the rules of the requirements. */
        ref part log : LogService;
        attribute fileUnusable : Boolean := false {
            doc /* True when the read at station start cannot read the file after the tries,
                 or a read finds a file that is no GoodLogbookFile (CL-010-23). */ }
        attribute useBlocked : Boolean := false {
            doc /* True for a ReadLogbook, a ReadNewestLogRecord or an export whose read
                 of the file a blockage stops after the tries (CL-010-23). It is known once the
                 read has been tried, and the request is taken with that value. */ }
        attribute fileFaulty : Boolean := false {
            doc /* True for an update whose file is refused as a whole (CL-010-18). */ }
        attribute changeFailed : Boolean := false {
            doc /* True for an update whose read or change of the file a blockage stops after
                 the tries (CL-010-23). It is known once the change has been tried, and the
                 update is taken with that value. */ }
        attribute sameStationAgain : Boolean := false {
            doc /* True for a completed QSO that is SameStationAgain (CL-010-04). It is known
                 once the log has compared the QSO with the QSO before it, and the QSO is taken
                 with that value. */ }
        attribute recordSaved : Boolean := false {
            doc /* True when the change that adds a queued record has become durable, once for
                 each such record (CL-010-04). */ }
        attribute recordDelayed : Boolean := false {
            doc /* True when a save fails and its record and the records queued behind it
                 become delayed (CL-010-04). */ }
        attribute triesSpent : Boolean := false {
            doc /* True when the tries are spent while records are still queued
                 (CL-010-04). */ }

        entry; then reading;
        state reading {
            doc /* From station start until the file is read (CL-010-23). Every input but
                 LogContext and LogConfigured that arrives in it is dealt with, in order, once
                 the file is read, in the state then reached. */ }
        state unavailable {
            doc /* It has no way out: only the next station start reads the file anew. */ }
        state available;

        transition fileRead first reading if not fileUnusable then available {
            doc /* The file has been read. */ }
        transition fileUnusableAtStart first reading if fileUnusable then unavailable {
            doc /* The file has been read. */ }
        transition fileUnusableAvailable first available accept when fileUnusable
            do send new LogAttempt() via log.control
            then unavailable {
            doc /* A read before a use has found a file that is no GoodLogbookFile. It sends
                 one LogAttempt
                 givenUp for each record still queued, the oldest first, and none when none is
                 queued. */ }
        transition failedUnavailable first unavailable accept cmd : LogRequest
            via log.control
            do send new LogFailed(request = cmd) via log.control
            then unavailable;
        transition failedUnavailableRanking first unavailable accept r : ReadLogbook
            via log.logbookRecords
            do send new LogFailed(request = r) via log.logbookRecords
            then unavailable;
        transition failedUnavailableNewest first unavailable accept r : ReadNewestLogRecord
            via log.newestRecord
            do send new LogFailed(request = r) via log.newestRecord
            then unavailable;
        transition failedUnavailableQSO first unavailable accept q : CompletedQSO
            via log.completed
            do action {
                send new CompletedQSOFailed(qso = q) via log.completed;
                send new LogAttempt() via log.control; }
            then unavailable {
            doc /* The LogAttempt is givenUp. */ }
        transition takenQSO first available accept q : CompletedQSO via log.completed
            if not sameStationAgain
            do send new LogAnswer(qso = q) via log.completed
            then available;
        transition refusedQSO first available accept q : CompletedQSO via log.completed
            if sameStationAgain
            do action {
                send new CompletedQSORefused(qso = q) via log.completed;
                send new LogAttempt() via log.control; }
            then available {
            doc /* The LogAttempt is refused. */ }
        transition savedRecord first available accept when recordSaved
            do action {
                send new LoggedQSO() via log.logged;
                send new LogAttempt() via log.control; }
            then available {
            doc /* The LoggedQSO of that record, and its LogAttempt saved. */ }
        transition delayedRecords first available accept when recordDelayed
            do send new LogAttempt() via log.control
            then available {
            doc /* One LogAttempt delayed for each record that becomes delayed, the oldest
                 first. */ }
        transition givenUpRecords first available accept when triesSpent
            do send new LogAttempt() via log.control
            then available {
            doc /* One LogAttempt givenUp for each record still queued, the oldest first. */ }
        transition answeredRead first available accept r : ReadLogbook via log.control
            if not useBlocked
            do send new LogbookRecordsAnswer(request = r) via log.control
            then available;
        transition failedRead first available accept r : ReadLogbook via log.control
            if useBlocked
            do send new LogFailed(request = r) via log.control
            then available;
        transition answeredReadRanking first available accept r : ReadLogbook
            via log.logbookRecords if not useBlocked
            do send new LogbookRecordsAnswer(request = r) via log.logbookRecords
            then available;
        transition failedReadRanking first available accept r : ReadLogbook
            via log.logbookRecords if useBlocked
            do send new LogFailed(request = r) via log.logbookRecords
            then available;
        transition answeredNewest first available accept r : ReadNewestLogRecord
            via log.newestRecord if not useBlocked
            do send new NewestLogRecordAnswer(request = r) via log.newestRecord
            then available;
        transition failedNewest first available accept r : ReadNewestLogRecord
            via log.newestRecord if useBlocked
            do send new LogFailed(request = r) via log.newestRecord
            then available;
        transition exported first available accept x : ExportLogbook via log.control
            if not useBlocked
            do send new ExportLogbookAnswer(request = x) via log.control
            then available;
        transition failedExport first available accept x : ExportLogbook via log.control
            if useBlocked
            do send new LogFailed(request = x) via log.control
            then available;
        transition updated first available accept u : UpdateFromFile via log.control
            if not fileFaulty and not changeFailed
            do send new UpdateResult(request = u) via log.control
            then available;
        transition updateRefusedFile first available accept u : UpdateFromFile
            via log.control if fileFaulty
            do send new LogRefused(request = u) via log.control
            then available;
        transition updateFailedChange first available accept u : UpdateFromFile
            via log.control if not fileFaulty and changeFailed
            do send new LogFailed(request = u) via log.control
            then available;
    }

    attribute def LogbookFile {
        doc /* The names of the file of the logbook and of its lock file. */
        attribute fileName : String = "contacts.adi" {
            doc /* The file, in LogContext::folder. */
            @DiffersFromSource {
                what = "WSJT-X at WstxRequirements::BehaviorBaseline keeps its logbook as "
                    + "wsjtx_log.adi in its own data folder (logbook/WorkedBefore.cpp); the "
                    + "station keeps the shack's logbook as contacts.adi in the shack's folder, "
                    + "the one file in which all the shack's stations save their QSOs "
                    + "(CL-010-23).";
            }
        }
        attribute lockFileName : String = "contacts.adi.lock" {
            doc /* The file whose lock is the logbook file's lock, beside it in
                 LogContext::folder. No station deletes it. */ }
    }
    attribute def ADIField {
        doc /* How the log writes one field into an ADI file: "<", the name in lower case,
             ":", the length of the value in characters, ">", then the value. It writes no
             type indicator. A field without a value, where it is written (CL-010-23), has
             the length 0. */
        attribute name : String;
        attribute value : String;
    }
    attribute def LogbookHeader {
        doc /* The header of the logbook file and of an export: the line "ADIF Export",
             then one line for each field below in the order of their declaration, each an
             ADIField, then the line "<eoh>". Every line ends with a line feed. */
        attribute adifVersion : String = "3.1.8" { doc /* The field adif_ver. */ }
        attribute createdTimestamp : String {
            doc /* The field created_timestamp: the UTC time, YYYYMMDD HHMMSS, at which the
                 log of the station that made the last change of the file read the file at
                 its station start, or found it missing. An export carries the time of the
                 export. Both are UTC times of the PCClock. */ }
        attribute programId : String = "WSTXRUST" { doc /* The field programid. */ }
        attribute programVersion : String {
            doc /* The field programversion: the version of the program of the station that
                 made the last change; an export carries the version of the station that
                 exports. */ }
    }

    constraint def GoodLogbookFile {
        doc /* A logbook file as the log writes it (CL-010-23): empty, or exactly the
             header (LogbookHeader), then one line for each record, each record with call,
             'qso_date', 'time_on', mode and 'app_wstxrust_contact_id', its values within the
             limits for a file of CL-010-18, and no 'app_wstxrust_contact_id' twice.
             An empty field of a field that the log writes also without a value is a field
             without a value; a record may also leave out such a field, which then has none.
             Any other field with an empty value is not as the log writes it.
             A station parses the file as its own version writes it, and a file with a value
             it does not know is not good for it; a header's created_timestamp and
             programversion are good whatever station wrote them.
             A file is good or not as a whole: no kinds of fault are told apart, and only
             the first line that is not as the log writes it is named
             (WstxLogControl::LogReadiness::faultLine). */
    }

    verification <'TC-011-005'>
    'The logbook kept whole, shared by the stations, read and exported'
    {
        subject log : LogService;
        @CaseLevel { level = 1; }
        enum def LogbookUse {
            enum readOnLogbookRecords; enum readOnControl;
            enum readNewest; enum exportLogbook; enum recordSaved; enum update;
        }
        enum def ReadCount {
            enum given;
            enum absent { doc /* Needs a ReadLogbook without count. What it shows: all
                     records from its first index. */ }
        }
        enum def FileAtStart {
            enum present; enum missing;
        }
        enum def Interruption {
            enum none;
            enum stopped {
                doc /* Needs the station process ended during a change of the file. What it
                     shows: at the next start the file is good, as it was before the change or
                     as the change leaves it, and the log reads no other file. */ }
            enum powerCut {
                doc /* Needs a file system under test that, at a cut during a change, loses
                     every write not yet made durable. What it shows: the file is as it was
                     before the change or as the change leaves it, and every record the log
                     reported saved before the cut is in it. */ }
        }
        enum def GridOfRecord {
            enum known;
            enum unknown { doc /* Needs a record saved without a grid. */ }
        }
        enum def SecondLog {
            enum none;
            enum changedFile {
                doc /* Needs a second log that changes the file, then a record saved by this
                     log. What it shows: this log takes in the other's change, and after its
                     own change the header is its own. */ }
        }
        enum def Lock {
            enum free;
            enum heldThenFreed {
                doc /* Needs a second log that has the lock longer than
                     LogLimits::retrySeconds. What it shows: this log waits for it, the use
                     does not fail, and no record is delayed or given up. */ }
        }
        enum def Blockage {
            enum none;
            enum endsWithinTries {
                doc /* Needs a blockage of the file that ends within LogLimits::retrySeconds.
                     What it shows: the use does not fail. */ }
            enum outlastsTries {
                doc /* Needs a blockage of the file that outlasts LogLimits::retrySeconds.
                     What it shows: a use other than a save fails with storageUnavailable,
                     and the next use reads again. */ }
        }
        in logbookUse : LogbookUse default LogbookUse::readOnLogbookRecords {
            ref varies :> log.logbookRecords.read; ref variesToo :> log.control.read;
            ref variesAlso :> log.control.export; ref variesAsWell :> log.completed.qso;
            ref newest :> log.newestRecord.read; ref update :> log.control.update; }
        in readCount : ReadCount default ReadCount::given {
            ref varies :> log.logbookRecords.read.count; }
        in interruption : Interruption default Interruption::none {
            doc /* A value other than none needs a change of the file: a record saved. */
            ref varies :> log.logbook; }
        in laterFolder : Boolean default false {
            doc /* true: a later LogContext names other folders. What it shows: the log keeps
                 the folders of the first until the next station start. */
            ref varies :> log.control.context.folder; }
        in fileAtStart : FileAtStart default FileAtStart::present {
            ref varies :> log.logbook; }
        in secondLog : SecondLog default SecondLog::none {
            ref varies :> log.logbook; }
        in lock : Lock default Lock::free { ref varies :> log.logbook; }
        in blockage : Blockage default Blockage::none { ref varies :> log.logbook; }
        in gridOfRecord : GridOfRecord default GridOfRecord::known {
            ref varies :> log.completed.qso; }
        objective { verify 'CL-010-23'; }
    }


    requirement <'CL-010-04'> 'QSOs saved in the logbook' {
        subject log : LogService;
        in ref backend : WstxShack::Backend;
        doc /* When qso hands it a QSO that is QSOCompleted (CompletedQSO), the log MUST
             save it as one record of the shack's logbook, and report it saved only when the
             record is durable: the QSO is then QSOLogged (LogRecord, LogAttempt, LogSaving).
             A record the log has taken and not yet saved is queued; a queued record whose
             save failed is delayed and is tried again.
             Each completed QSO is answered once, by an answer that names its CompletedQSO:
             a LogAnswer when the log takes it and its record is saved or queued; a
             CompletedQSORefused when it is refused (the rules below); a CompletedQSOFailed
             when the log takes it and gives its record up at once, while the logbook is
             unavailable.
             The answer is sent when the log has dealt with the QSO: refused, saved,
             queued or given up; it does not wait for a later try. What becomes of a
             queued record is told by LogAttempt alone.
             A QSO that comes while another station of the shack has the lock is dealt with
             once the log has it; until then the log sends no answer and no LogAttempt for
             it.
             The record is the one the QSO gives, with the fields the log fills from the
             settings (LogRecord, LogConfigured): operator and 'comment' of the shack,
             'tx_pwr' and 'prop_mode' of the station, as the latest LogConfigured that
             WstxStationAuthority::'CL-005-08' gives has them when the log takes the QSO.
             The log fills no other field and waits for no further input for the QSO.
             A CompletedQSO whose 'app_wstxrust_contact_id' the logbook or a queued record
             has already adds no second record: it is answered by a LogAnswer and gives no
             LogAttempt.
             A QSO that is SameStationAgain is refused (the rules below).
             Every other record is queued and saved at once, the oldest first, each added at
             the end of the logbook that CL-010-23 keeps, by one change of its file under its
             lock; the record of that CompletedQSO is then given once as LoggedQSO.
             While the logbook is unavailable a record is not saved: it is given up at
             once, and so are the queued records when it becomes unavailable
             (LogAttemptError::givenUp).
             When a save fails, its record and the records queued behind it are delayed
             (LogAttemptError::delayed) at once, and their LogAttempts are sent before the
             log tries again; the log then tries again for at most LogLimits::retrySeconds.
             The tries are those of the queued records together: they begin with a save that
             fails while no try runs, and a save that succeeds ends them; the records still
             queued when the tries are spent are given up together
             (LogAttemptError::givenUp): they are not QSOLogged and are not given as
             LoggedQSO.
             The log deals with every QSO handed to it and saves or gives up every queued
             record by these rules also when the StationRun is asked to end; it gives
             LogSaving at station start and whenever its number changes, and the number is 0
             once no QSO waits for the lock and no record is queued.
             LogAttempt tells what became of a completed QSO and names it by its
             'app_wstxrust_contact_id', its call and its start. The log sends one
             when it refuses a QSO, and when a QSO's record is saved, becomes delayed or is
             given up, also for a QSO it dealt with before the last; a queued record that is
             not delayed gives none, so a record saved at its first try gives exactly one
             LogAttempt, saved. Records to which this happens together give one LogAttempt
             each, the oldest first, so that each QSO whose record is given up is named in a
             LogAttempt of its own.
             The log compares a QSO with the QSO before it (SameStationAgain) once, when it
             deals with it; a queued record is not compared again. While the logbook is
             unavailable no comparison is made: the unavailable logbook goes before this
             refusal, and the order counts. The two can both apply, since a logbook that
             becomes unavailable at a later read still knows its last record; the QSO is then
             given up.
             A refused QSO writes no record, changes no saved one and is not given as
             LoggedQSO; its LogAttempt says LogAttemptError::refused and its answer
             is CompletedQSORefused.
             The rule applies to completed QSOs only: an update of the logbook is saved
             as it is. */
        assume 'CL-010-23' { in :>> log = log; in :>> backend = backend; }
        @DiffersFromSource {
            what = "WSJT-X at WstxRequirements::BehaviorBaseline (LogBook::add in "
                + "logbook/logbook.cpp) adds every logged QSO without comparing it with the "
                + "one before; the log refuses a completed QSO "
                + "with the OtherStation of the QSO before it on its band and in its ADIF mode "
                + "(CL-010-04).";
        }
        @DiffersFromSource {
            what = "WSJT-X's Log QSO window lets the operator write the name, the comments, "
                + "the Tx power, the propagation mode and the operator of each QSO before it "
                + "is logged (widgets/logqso.cpp); the station has no such window: the log "
                + "fills them from the settings and the name not at all, the rule of "
                + "'CL-010-04'.";
        }
        @LeftOpen {
            what = "how often the log tries again within LogLimits::retrySeconds to save a "
                + "delayed record or to read the file";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        @ImplementedIn { module = "server/src/operating/qso/contact_http.rs"; }
    }

    constraint def SameStationAgain {
        doc /* A completed QSO that is with the same OtherStation as the QSO before it, on
             the same band and in the same ADIF mode: the same station twice in a row.
             Its callsign equals the callsign of the QSO before it without regard to letter
             case, its effective band equals that record's, and its ADIF mode equals that
             record's. K1ABC/P is another OtherStation than K1ABC. An unknown band equals
             only an unknown band. Time plays no part.
             While LogContext::contestDuplicateQSORule is DuplicateQSORule::bandGrid, a QSO
             whose grid and the grid of the QSO before it both have four characters or more
             and differ in their first four, without regard to letter case, is not
             SameStationAgain.
             The QSO before it is the record queued last, while one is queued, and otherwise
             the last record of the logbook, whatever wrote it, a record of an update too;
             after a station start that is the last record of the file, and when a blockage
             stops the read before the QSO, the last record this log read or wrote. With no
             QSO before it, a QSO is not SameStationAgain. */
    }

    verification <'TC-011-001'>
    'A completed QSO is saved once, and the same OtherStation in a row is refused'
    {
        subject log : LogService;
        @CaseLevel { level = 1; }
        enum def DuplicateQSORuleInForce {
            enum none {
                doc /* No contest in force, or a contest whose DuplicateQSORule is not bandGrid. */
                     }
            enum bandGrid {
                doc /* Needs a QSO that differs from the QSO before it only in the first four
                     characters of its grid. */ }
        }
        enum def Before {
            enum saved;
            enum delayed {
                doc /* Needs a blockage of the file, so that a record is delayed, and a QSO
                     with the OtherStation of the last saved record but not of the delayed
                     one. The failure it shows also: no LogAttempt that names the delayed QSO
                     when its record is saved. */ }
            enum readBlocked {
                doc /* Needs a blockage of the read before the QSO, after another station
                     saved a record of the QSO's OtherStation. What it shows: the QSO is
                     compared with the last record this log read or wrote, is delayed, and is
                     not compared again when it is saved. */ }
        }
        enum def QSOIdentity {
            enum unknownToLog;
            enum inLogbook {
                doc /* Needs a CompletedQSO whose 'app_wstxrust_contact_id' a record of the
                     logbook has. What it shows: a LogAnswer, no second record, no LogAttempt
                     and no LoggedQSO. */ }
            enum queued {
                doc /* Needs a blockage of the file, so that a record is delayed, and a
                     CompletedQSO with its 'app_wstxrust_contact_id'. What it shows: a
                     LogAnswer, no second record and no LogAttempt for it. */ }
        }
        enum def Waiting {
            enum none;
            enum delayedThenSaved {
                doc /* Needs a blockage of the file that ends within LogLimits::retrySeconds.
                     What it shows: the LogAttempt delayed comes at the first save that fails,
                     before a try again; LogSaving gives 1 until the record is saved, then
                     0. */ }
            enum delayedThenGivenUp {
                doc /* Needs a blockage of the file that outlasts LogLimits::retrySeconds.
                     What it shows: the LogAttempt delayed at the first save that fails, the
                     LogAttempt givenUp when the tries are spent, and LogSaving 0 then. */ }
        }
        enum def Lock {
            enum free;
            enum heldThenFreed {
                doc /* Needs a second log that has the lock when the QSO comes. The
                     failure it shows: an answer or a LogAttempt sent for the QSO before
                     the log has the lock. */ }
        }
        in contestDuplicateQSORule : DuplicateQSORuleInForce default DuplicateQSORuleInForce::none {
            ref varies :> log.control.context.contestDuplicateQSORule; }
        in before : Before default Before::saved { ref varies :> log.completed.qso; }
        in lock : Lock default Lock::free { ref varies :> log.logbook; }
        in settings : Boolean default false {
            doc /* true: the four settings of LogConfigured set. */
            ref varies :> log.control.configuration; }
        in waiting : Waiting default Waiting::none { ref varies :> log.logbook; }
        in identity : QSOIdentity default QSOIdentity::unknownToLog {
            ref varies :> log.completed.qso.record.'app_wstxrust_contact_id'; }
        objective { verify 'CL-010-04'; }
    }

    requirement <'CL-010-18'> 'The logbook updated from a file' {
        subject log : LogService;
        in ref backend : WstxShack::Backend;
        doc /* When an update from another logging program's ADIF file comes (UpdateFromFile),
             the log MUST take the file's QSOs into the logbook so that each QSO stands in it
             once (LogLimits, UpdateResult).
             The file is UTF-8; a byte order mark at its start is skipped. A file that does
             not begin with a tag has a header of any text and fields up to "<eoh>". A tag is
             a field's name, ":" and its length, with ":" and a type indicator or without,
             between "<" and ">", or "<eoh>" or "<eor>"; a tag is parsed in either case, and
             the length counts characters. A record ends with "<eor>". Between the fields of
             a record stands white space only.
             A file is refused as a whole, and nothing of it is saved, when it cannot be
             parsed as ADIF (bytes that are not UTF-8, a control character other than tab,
             carriage return and line feed outside a value, a broken tag, a missing "<eoh>"
             or "<eor>", an "<eoh>" after the header or an "<eor>" without a field before it,
             a length beyond the end of the file, a field name longer than the log takes);
             when one of its records lacks call, 'qso_date', 'time_on' or mode or has a field
             of LogRecord twice; and when a value of a field of LogRecord is faulty.
             A value is faulty when it is longer than LogLimits::fieldCharactersMax, contains a
             character that is not printable ASCII, is followed by other text than white
             space, or is outside the limits for a file.
             A value's fault is named in this order: text after it (lengthMismatch), longer
             than LogLimits::fieldCharactersMax (fieldTooLong), a control character or a
             character that is not printable ASCII (unsupportedCharacter), outside the
             limits for a file (invalidValue). The first that applies is named, and the order
             counts; every two neighbouring faults can both apply to one value.
             The limits for a file: call, 'station_callsign' and operator are 1 to 32
             letters, digits and "/"; a grid is a Maidenhead locator of 2, 4, 6 or 8
             characters; mode and submode are 1 to 32 letters, digits and "-"; a
             SignalReport has at most 16 characters; a date is a day of the calendar from
             1930 on; a time is HHMM or HHMMSS; band and 'prop_mode' are of their ADIF
             enumerations in either case; freq, 'freq_rx' and 'tx_pwr' are positive decimals;
             'app_wstxrust_contact_id' is a UUID once it is in lower case; every other field
             is as LogRecord says.
             'comment', name, 'sat_name' and 'sat_mode' take any value that is not faulty.
             ADIFault names bytes that are not UTF-8 first, as unsupportedCharacter without
             a record; otherwise the first fault in the order of the file, with the record at
             which it stands. The order counts: bytes that are not UTF-8 go before a fault
             that stands before them, and of two faults of two records the earlier is named.
             ADIFault::field names the first missing one of call, 'qso_date', 'time_on'
             and mode, in this order, and the order counts; any two of them can be missing
             together.
             A missing field of a record stands at the end of that record, after the faults
             of its fields: a faulty field and a missing one can both apply, and the faulty
             field is named.
             Every field LogRecord does not name is left out and is no fault.
             An empty value is an absent field.
             An 'app_wstxrust_contact_id' is saved in lower case.
             Values are saved as they are written.
             A record is already present when its 'app_wstxrust_contact_id' is in the logbook
             or was added before it from this file, or when such a record has the same
             callsign without regard to letter case, the same effective band, the same
             ADIF mode, and a start at most LogLimits::consolidationSeconds from its
             own. When several records are so present for it, the one with its
             'app_wstxrust_contact_id' takes its confirmation, otherwise the first of them in
             the order of the logbook, the records added from this file after the others.
             A time without seconds starts at second 0. An unknown band equals only an
             unknown band.
             A present record stays as it is, but for its confirmation: for each of LoTW,
             QSL card and eQSL that the file's record confirms with Y or V and the present
             record does not, the present record takes the status and, where the file gives
             them, its date and its via. A confirmation is not taken away or lowered.
             Every other record is added at the end, in the order of the file, with a new
             'app_wstxrust_contact_id', a UUID, when it has none.
             The records added and the records whose confirmation changed are written in
             one change of the file of the logbook that CL-010-23 keeps.
             An update ends without its result in this order, and the order counts: it fails
             with storageUnavailable while the logbook is unavailable (LogbookAvailability);
             it is refused with fileFaulty for a fault of the file; it fails with
             storageUnavailable when a blockage of the file outlasts the tries (CL-010-23).
             An unavailable logbook and a fault of the file can both apply, and the logbook
             decides; a fault of the file and a blockage cannot, since the log uses the
             logbook file only for a file without a fault.
             No record of an update is given as LoggedQSO. */
        assume 'CL-010-23' { in :>> log = log; in :>> backend = backend; }
        @FollowsSource { reference = "ADIF 3.1.8, the ADI file format"; }
        @LeftOpen {
            what = "the longest field name the log takes, at least the longest name the "
                + "log writes itself, 'app_wstxrust_contact_id' (23 characters): a limit that "
                + "guards memory (the code takes 64 characters)";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-011-002'> 'An ADIF file taken into the logbook' {
        subject log : LogService;
        @CaseLevel { level = 1; }
        enum def UpdateContent {
            enum presentRecords {
                doc /* Needs a logbook that has the file's QSOs, some without the
                     confirmation the file gives and some with one the file lacks. */ }
            enum newRecords;
            enum presentInFile {
                doc /* Needs a file with two records of one QSO that the logbook lacks. What it
                     shows: the first is added, the second is present by it and gives it only
                     the confirmation it lacks. */ }
            enum severalPresent {
                doc /* Needs a record for which several records are present, one of them with
                     its 'app_wstxrust_contact_id', and also one without any. What it shows:
                     the one with its 'app_wstxrust_contact_id' takes the confirmation, and
                     without one the first of them in the order of the logbook. */ }
        }
        enum def QSOIdGiven {
            enum absent;
            enum uuid {
                doc /* Needs a record that is added with a UUID in upper case that the logbook
                     does not have. */ }
        }
        in updateContent : UpdateContent default UpdateContent::presentRecords {
            ref varies :> log.control.update.file; }
        in qsoIdGiven : QSOIdGiven default QSOIdGiven::absent {
            ref varies :> log.control.update.file; }
        objective { verify 'CL-010-18'; }
    }
}
