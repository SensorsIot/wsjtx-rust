package WsjtRustShackLogRequirements {
    doc /* The rules of the shack log and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;

    requirement <'CL-010-21'> 'A contest\'s QSOs exported as a Cabrillo file' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* When the operator or an agent asks for it (ExportCabrillo via logFilePort), the
             shack log MUST give the QSOs of a contest since its latest selection as one
             Cabrillo file, as WSJT-X's Export Cabrillo writes it, with the header the shack's
             settings keep, and answer with the file (CabrilloFile), or refuse the request
             (CabrilloRefused); also after the operator has selected something else.
             The shack log keeps for each contest ever selected where its file starts
             (contestSelections): at each selection of the contest for the shack
             (settingsPort.selectedContest, settingsPort.contestSelectedAt), that selection's
             moment, with the 'contest_id' its QSOs are logged with ('CL-085-02'), in place of the
             one before. The contest the settings take up at the shack's start is no selection
             ('CL-063-10') where the present callsign log knows its moment; else it counts as one
             in that log ('CL-010-37'). The shack log keeps contestSelections from one run to the
             next with its records. Both are those of the present callsign log.
             The request is refused only when the contest of ExportCabrillo::contestId has no entry
             in contestSelections. A refused request changes nothing.
             The QSOs are the records whose 'contest_id' is the entry's loggedContestId and whose
             start ('qso_date' and 'time_on') lies at or after its selectedAt, in the order of
             their start, those of the same start in the order of the shack log; every station
             of the shack logs to that one shack log ('CL-010-23'). A contest without such a QSO
             gives a file without a QSO line.
             The header is the settings' cabrilloHeader, as the settings hold it when the request
             comes, and the own callsign of the QSO lines that of the present callsign log
             ('CL-010-37').
             The text of the file, in UTF-8, every line ending with a line feed: the line
             START-OF-LOG:3.0; then the header, one line for each value of CabrilloHeader, its tag,
             ":", a blank and the value, empty while absent: LOCATION location, CONTEST
             contestName, CALLSIGN headerCallsign, CATEGORY-OPERATOR categoryOperator,
             CATEGORY-TRANSMITTER categoryTransmitter, CATEGORY-POWER categoryPower,
             CATEGORY-ASSISTED categoryAssisted, CATEGORY-BAND categoryBand, CLAIMED-SCORE
             claimedScore, OPERATORS operators, CLUB club, NAME operatorName, ADDRESS address1,
             ADDRESS address2, in this order; then one QSO line for each QSO; then the line
             END-OF-LOG:.
             A QSO line: "QSO:", a blank, the frequency right-aligned in 5 characters, a blank,
             DG, a blank, 'qso_date' as YYYY-MM-DD, a blank, 'time_on' as HHMM, a blank, the own
             callsign left-aligned in 12 characters, a blank, the QSO exchange transmitted
             left-aligned in 13, a blank, 'call' left-aligned in 12, a blank, and the QSO exchange
             received left-aligned in 13. A width counts characters, not bytes. A value longer than
             its width is written whole; an absent one is empty.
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
        subject shackLog : WsjtRustShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def CabrilloQSO {
            enum hfSinceSelection; enum vhfBand; enum beforeSelection; enum otherContest;
            enum withoutQSOExchange;
        }
        enum def CabrilloWindow {
            enum selectedNow; enum selectedBefore; enum selectedAgain; enum keptOverRestart;
            enum callsignChangedBack {
                doc /* The shack starts again with another callsign and the contest still selected,
                       a QSO is logged in each run, and it starts again with the first callsign:
                       the file holds the QSOs of the first callsign since the selection the
                       operator made. */
            }
        }
        enum def CabrilloAnswer { enum fileGiven; enum contestNeverSelected; }
        in cabrilloQSO : CabrilloQSO default CabrilloQSO::hfSinceSelection {
            ref :> shackLog.workedBeforePort.records; ref :> shackLog.contestSelections; }
        in cabrilloWindow : CabrilloWindow default CabrilloWindow::selectedNow {
            ref :> shackLog.settingsPort.selectedContest;
            ref :> shackLog.settingsPort.contestSelectedAt;
            ref :> shackLog.settingsPort.callsign; ref :> shackLog.contestSelections; }
        in headerSet : Boolean default true { ref :> shackLog.settingsPort.cabrilloHeader; }
        in cabrilloAnswer : CabrilloAnswer default CabrilloAnswer::fileGiven {
            ref :> shackLog.logFilePort.exportCabrillo; ref :> shackLog.contestSelections; }
        objective { verify 'CL-010-21'; }
    }

    requirement <'CL-010-23'> 'The shack log kept whole' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST keep every record of the shack's stations whole, in the order
             it took them, in the file of its callsign log in the settings' runDirectory
             ('CL-010-37', LogFile::fileName), from one run of the shack to the next, and give its
             readers the records as they are (records).
             What this requirement says of the file, its read, its writes and its lock holds for
             the file of each callsign log by itself.
             At the shack's start the shack log reads the files of all callsign logs before it
             takes anything else: every file in the runDirectory with a name of the form of
             LogFile::fileName, in either case; a file of another name is none. What
             comes meanwhile is taken after the read, in the order it came. An ExportLog, an
             ExportCabrillo and a LogAgain among it are answered before the first change is
             written, so without a QSO that came meanwhile.
             logFileRead says how the read ended. It is noLogFile only when the PC's operating
             system answers that the file of the present callsign log or its directory does not
             exist, or when the settings hold no callsign; the other files are read all the same.
             Every other failure at that file, a directory that
             stands there but cannot be read among them, is readError, and so is a file that is not
             as the shack log keeps it, one with an 'app_wsjtrust_contact_id' twice or with a
             record that does not name the callsign of the file's name among them: the
             shack's start ends ('CL-005-09'), unusableLogFile names the file, and every file is
             left as it is.
             The same at a file of another callsign ends nothing: unreadableCallsignLogs gives its
             path, and for the rest of the run the file is left as it is and is none of
             callsignLogs, so it is not uploaded, and a change for its callsign meets a write
             error.
             With a callsign in the settings and no file of the present callsign log, the shack log
             creates that file at the start, without a record, as a change before every other; a
             write error there ends nothing.
             The shack log reads each log file by characters and with none of the leniency of a log
             import ('CL-010-18'); a log file in ASCII is one in UTF-8. How a log file of another
             version is read says 'CL-010-39'.
             An entry of lotwNotSignedIds in a log file whose record the file does not hold, as
             after a deletion by hand, counts for nothing: it is no readError and in no upload,
             count or list, the next change leaves it out, and a record with that
             'app_wsjtrust_contact_id' added later does not have the mark by it.
             A callsign log has one record for each 'app_wsjtrust_contact_id'. A record is added
             at its end and keeps its place. A record kept is never changed and never removed;
             only a log import adds a confirmation to it ('CL-010-18'), and an upload to LoTW
             marks it sent ('CL-010-33').
             Every change, a record or a confirmation added, records marked sent,
             lotwNotSignedIds changed, lotwUploadFailure set or removed ('CL-010-33'),
             contestSelections ('CL-010-21') or nextContestSerial ('CL-085-03') changed, is
             written at once, in the order the changes come, in one step: the file is as before
             the change or holds the records, contestSelections, nextContestSerial,
             lotwNotSignedIds and lotwUploadFailure as the change leaves them, never half written.
             While another program has the file locked, a read or a write waits until it is free,
             at most LogLimits::fileWaitSeconds of the time that has passed. A lock that lasts
             longer, and every other failure, at once, is a read error or a write error. Nothing is
             tried again.
             The file counts as locked while the PC's operating system refuses the read or the write
             because another program uses it, also one that only has the file open so that it cannot
             be replaced; the new file that takes its place in a write counts alike. A lock of its
             content that still lets others read it is not noticed and counts as none.
             A write error leaves the file as it was and ends only the change it meets: a record is
             not logged ('CL-010-04'), a log import is refused ('CL-010-18'), an upload's marking
             is not made ('CL-010-33'); a changed contestSelections or nextContestSerial holds for
             the run and is kept with the next write that succeeds. Its write error is shown
             nowhere, and when no later write of the run succeeds, the next start has both as the
             file holds them. The shack goes on, and the next change is written as ever.
             The shack log creates no directory: a write into one that does not exist is a write
             error. A callsign log that had no file at the start gets it with the first write that
             succeeds, in a directory that stands there by then. Until then the shack log looks for
             that file just before each write: one that stands there makes the write a write error
             and is left as it is; one that appears only after that look is replaced.
             An export (ExportLog via logFilePort) gives the records as they are, as the text of an
             ADIF file (ADIFFile) in UTF-8: the line "ADIF Export", then one line for each of the
             fields adif_ver 3.1.8, created_timestamp (the UTC of the shack time of the export,
             YYYYMMDD HHMMSS), programid WSJTRUST and programversion (the version of the program),
             then "<eoh>", every line ending with a line feed; then each record as its fields from
             call to 'eqsl_qslrdate' in the order of ShackLogRecord, then
             'app_wsjtrust_contact_id'. A field is "<", its name in lower case, ":", the length of
             its value in characters, ">" and the value, with no type indicator. call, gridsquare,
             mode, 'rst_sent', 'rst_rcvd', 'qso_date', 'time_on', 'qso_date_off', 'time_off', band,
             freq and 'station_callsign' are written also without a value, of length 0; every other
             field only with a value. One blank stands between two fields, and a record's line ends
             with a blank, "<eor>" and a line feed. The shack log keeps its records in this form, in
             UTF-8 too. An export reads no file, so it neither waits for one nor fails.
             An export is of the log of one callsign ('CL-010-37'). A log import ('CL-010-18') of it
             into an empty log of that callsign gives the same records in the same order, but for
             records that count as one QSO by its rule of a present record. */
        @FollowsSource {
            reference = "ADIF 3.1.8, the ADI file format; WSJT-X at the behaviour baseline: the "
                + "record as AdifQso::to_adif (logbook/AdifQso.cpp) writes it";
        }
        @DiffersFromSource {
            what = "ADIF 3.1.8 allows only ASCII in an ADI file; the shack log writes UTF-8, since "
                + "it keeps the letters of a log import ('CL-010-23').";
        }
        @DiffersFromSource {
            what = "WSJT-X keeps wsjtx_log.adi beside its settings in its writable data "
                + "directory (Configuration.cpp writeable_data_dir_); the shack log keeps its "
                + "records beside the settings in the runDirectory ('CL-005-01').";
        }
        @DiffersFromSource {
            what = "WSJT-X's WorkedBefore::add (logbook/WorkedBefore.cpp) creates the directory of "
                + "its log file and appends to a log file that has appeared since its start; the "
                + "shack log creates no directory, and a write that finds such a file is a write "
                + "error and leaves it as it is ('CL-010-23').";
        }
        @CoderChoice {
            what = "the order of what came during the read at the start, and what is answered "
                + "before the first change is written";
        }
        @CoderChoice { what = "when the file counts as locked"; }
        @CoderChoice { what = "an entry of lotwNotSignedIds without its record"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-37'> 'A log for each callsign of the shack' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST keep one callsign log for each callsign of the shack, put each QSO
             into the log of the callsign it was worked under, and give its readers the present
             one (callsignLogs).
             The present callsign log is that of the callsign the settings hold at the shack's
             start (settingsPort.callsign), for the whole run; a change of the callsign starts the
             shack again ('CL-005-09'). To its end the shack log works with the callsign of this
             log alone, also once the settings hold another: in the QSO lines of a CabrilloFile
             ('CL-010-21'), for a record of a log import that names none and for noCallsign
             ('CL-010-18').
             Two callsigns are the same only when all their characters are, without regard to
             letter case: HB9BLA, HB9BLA/P and DL/HB9BLA have three logs. Each callsign log has
             its own records, contestSelections, nextContestSerial, lotwNotSignedIds and
             lotwUploadFailure and its own file ('CL-010-23').
             The present callsign log takes every CompletedQSO ('CL-010-04'), gives ranking the
             records (workedBeforePort) and the stations' QSOs nextContestSerial
             (completedQSOPort), and answers ExportLog and ExportCabrillo. A run that starts with
             an empty callsign has none: no record is given, nextContestSerial is 1, an ExportLog
             gives a file without a record, and an ExportCabrillo is refused as one whose contest
             was never selected.
             A change of the callsign moves, alters and loses no record, and with the first
             callsign its log is the present one again.
             A contest the operator selects is selected in the present callsign log only. When the
             shack starts with a contest selected (settingsPort.selectedContest) and the present
             callsign log's entry for it has another moment than settingsPort.contestSelectedAt,
             or it has none, that counts as a selection of the contest in this log at
             contestSelectedAt: the entry is set ('CL-010-21') and nextContestSerial is 1
             ('CL-085-03'). Where the entry has the same moment both stay. So a change and the
             change back go on with the contest serial and the Cabrillo file of the first callsign.
             This is judged after the read and the taking over ('CL-010-38'). */
        @DiffersFromSource {
            what = "WSJT-X keeps one wsjtx_log.adi for every callsign of its operator; the shack "
                + "log keeps one for each, since LoTW takes a QSO only signed for the callsign it "
                + "was worked under ('CL-010-37').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-38'> 'The log file without a callsign taken over' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* When the shack starts with a callsign in the settings and the log file without a
             callsign (LogFile::fileNameWithoutCallsign) stands in the runDirectory, the shack log
             MUST take each record of that file into the log of the callsign it names, once and as
             soon as that log can be read, and then keep the file aside.
             The file is read after those of the callsign logs, by the rules of 'CL-010-23', but
             that its records may name any callsign or none. It is taken over by this one rule
             whatever its form number, from 1 to the present one ('CL-010-39'). In the order of the
             file, each record
             is added at the end of the callsign log its 'station_callsign' names, in either case;
             one without a value there goes into the present one and gets its callsign as
             'station_callsign'. A record whose 'app_wsjtrust_contact_id' that log has already
             adds nothing. The file's contestSelections go to the present callsign log, each for a
             contest that has no entry there, and its nextContestSerial where that log keeps none;
             it gives no lotwNotSignedIds, and its lotwUploadFailure is left out, since the next
             upload tells anew.
             The change of each callsign log is one step. Only once every one is written is the
             file kept aside, under the name LogFile gives, and never deleted. logFileRead
             then says recordsRead when the present callsign log has a file, else noLogFile, and the
             shack log creates that file only then ('CL-010-23').
             A record that names a callsign whose file is one of unreadableCallsignLogs waits:
             everything else of the file is taken over as ever, and the file is kept aside whole. In
             the same step the waiting records take its place, alone and in their order, in a file
             of its name with the present form number and without contestSelections,
             nextContestSerial, lotwNotSignedIds and lotwUploadFailure, so that a run that ends in
             between finds the one file or the other at the next start and no record is lost. The
             start goes on, and
             the next start takes that file over by the same rule. A file that holds only such
             records, and neither contestSelections nor nextContestSerial, stays as it is, and
             nothing is kept aside.
             When the file is not as the shack log keeps it ('CL-010-23'), or when a read, a write
             or the keeping aside fails, the start ends as at any readError
             ('CL-005-09'): logFileRead is readError, unusableLogFile names the file at which it
             failed, and the file without a callsign stays. The next start begins again, and no
             record comes twice.
             While the settings hold no callsign the file is left as it is and is not read. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-005'> 'The shack log kept whole, read and exported' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def LogUse {
            enum readByRanking; enum exported; enum recordAdded; enum logImport;
            enum selectionChanged;
            enum exportImported {
                doc /* The export of the log of a callsign, its records with confirmations and
                       letters beyond ASCII, is taken by a log import into an empty log of that
                       callsign. */
            }
        }
        enum def KeptAtStart {
            doc /* The file of the present callsign log at the start; this factor says nothing of
                   other files. */
            enum present {
                doc /* It stands in the runDirectory as the shack log keeps it. */
            }
            enum markWithoutRecord {
                doc /* It has two entries of lotwNotSignedIds, one of them without its record: the
                       start goes on, and lotwNotSigned counts the other alone. The log import adds
                       the missing record, which does not have the mark, neither then nor at a next
                       start; its run: logUse logImport. */
            }
            enum noLogFile {
                doc /* It does not stand there: the shack log creates it at the start, without a
                       record of its own. */
            }
            enum readError {
                doc /* It stands there and cannot be used: the start ends, and unusableLogFile names
                       it. */
            }
        }
        enum def FileLocked {
            doc /* How long another program has the file of the present callsign log locked when the
                   read at the start meets it. */
            enum never; enum withinWait; enum outlastsWait;
        }
        enum def CallsignAtNextStart {
            doc /* The settings' callsign at a second start, with a QSO logged in each run whose
                   start no readError ended. */
            enum same;
            enum another {
                doc /* The callsign of the other callsign log at the start: the records given and
                       the export are those that log had and the QSO logged under it; the file of
                       the first callsign is as it was. */
            }
            enum withAddition {
                doc /* The same callsign with "/P": it is another callsign, one without a file. */
            }
            enum backToFirst {
                doc /* A third start with the first callsign after a second with another: the
                       records given and the export are again those of the first callsign, its
                       later QSO behind them. */
            }
        }
        enum def OtherFilesAtStart {
            doc /* What stands in the runDirectory beside the file of the present callsign log. */
            enum otherCallsignLog {
                doc /* The file of one other callsign log, as the shack log keeps it. */
            }
            enum otherDamaged {
                doc /* That file, damaged: the start goes on, unreadableCallsignLogs gives its path,
                       and the file is as it was. */
            }
            enum withoutCallsign {
                doc /* The log file without a callsign and no file of any callsign log, as at the
                       first start that keeps a log for each callsign; its records name the present
                       callsign, another one and none. They go into the logs of both callsigns,
                       logFileRead is recordsRead, and the file is kept aside; its run: keptAtStart
                       noLogFile. */
            }
        }
        in logUse : LogUse default LogUse::readByRanking {
            ref :> shackLog.workedBeforePort.records; ref :> shackLog.logFilePort.exportLog;
            ref :> shackLog.completedQSOPort.completedQSO;
            ref :> shackLog.logFilePort.logImport; ref :> shackLog.settingsPort.selectedContest;
            ref :> shackLog.settingsPort.contestSelectedAt; ref :> shackLog.contestSelections; }
        in keptAtStart : KeptAtStart default KeptAtStart::present {
            ref :> shackLog.records; ref :> shackLog.logFileRead;
            ref :> shackLog.unusableLogFile; ref :> shackLog.settingsPort.runDirectory;
            ref :> shackLog.settingsPort.lotwStationLocations;
            ref :> shackLog.logFilePort.lotwNotSigned;
            ref :> shackLog.logFilePort.lotwNotSignedQSOs; }
        in fileLocked : FileLocked default FileLocked::never {
            ref :> shackLog.logFileRead; ref :> shackLog.logLimits; }
        in gridKnown : Boolean default true { ref :> shackLog.completedQSOPort.completedQSO; }
        in callsignAtNextStart : CallsignAtNextStart default CallsignAtNextStart::same {
            ref :> shackLog.settingsPort.callsign; ref :> shackLog.callsignLogs;
            ref :> shackLog.workedBeforePort.records; ref :> shackLog.logFilePort.exportLog;
            ref :> shackLog.completedQSOPort.completedQSO; }
        in otherFilesAtStart : OtherFilesAtStart default OtherFilesAtStart::otherCallsignLog {
            ref :> shackLog.callsignLogs; ref :> shackLog.logFileRead;
            ref :> shackLog.unreadableCallsignLogs;
            ref :> shackLog.settingsPort.runDirectory; ref :> shackLog.settingsPort.callsign; }
        objective { verify 'CL-010-23'; verify 'CL-010-37'; verify 'CL-010-38'; }
    }

    requirement <'CL-010-39'> 'A kept log file of every earlier version' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* At the shack's start the shack log MUST read each log file that an earlier version of
             the program kept, by itself, with every record, contestSelections, nextContestSerial
             and lotwUploadFailure it holds, but for what this rule excepts, and keep that file
             unchanged, as a copy before it first changes it or, the file without a callsign, aside.
             The file of a callsign log (LogFile::fileName): what 'CL-005-21' says of a file of an
             earlier version, its form number, its values, its next change and its copy, holds for
             it with the present form number of the log files (LogFile). A change whose copy cannot
             be kept meets a write error ('CL-010-23').
             But a log file has no record of an unfinished change: a copy that a change not kept
             could not take away, since the run ended or another program held it, stays, and the
             next change keeps its own copy under the next free number.
             After the read of the file of a callsign log of an earlier form no record has the mark
             not signed (lotwNotSignedIds), and a lotwUploadFailure whose cause is tqslSkippedQSOs
             is left out: its records go with the next upload. One of any cause is left out when no
             record of that log is not yet sent ('CL-010-33').
             The file without a callsign (LogFile::fileNameWithoutCallsign) is taken over as
             'CL-010-38' says. The shack log does not change it and makes no copy of it: kept aside
             whole, it is its own copy. Not every value it holds is taken over: its
             lotwUploadFailure is not, and a contest selection and the contest serial are only where
             'CL-010-38' says so.
             A log file that cannot be converted, one with a form number above the present form
             number and one whose form number is no Integer from 1 on is not as the shack log keeps
             it. It is left as it is; what follows for the start says 'CL-010-23' for the file of
             the present callsign log and for that of another, and 'CL-010-38' for the file without
             a callsign. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-033'> 'A kept log file of another version read and changed' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def KeptForm {
            doc /* The form of a log file at the start. The log file these factors speak of is that
                   of the present callsign log, where a value names no other. */
            enum present;
            enum earlier {
                doc /* The file has records, one not yet sent among them, contest selections, a
                       contest serial and a failure of the upload to LoTW whose cause the present
                       form has too. */
            }
            enum earlierSkippedQSOs {
                doc /* A file of form 3 whose failure of the upload to LoTW has the cause
                       tqslSkippedQSOs: every record is read, and the log has no
                       lotwUploadFailure. */
            }
            enum newer;
            enum withoutCallsign {
                doc /* The file without a callsign as an earlier version kept it, with no file of a
                       callsign log, once in form 1 and once in form 2: every record is in the log
                       of its callsign, the contest selections and the contest serial are in the
                       present one, and the file is kept aside byte for byte. Also once in form 3,
                       as 'CL-010-38' leaves the records that waited for a callsign log, without
                       contest selections and contest serial. */
            }
            enum newerOfOther {
                doc /* The file of another callsign has a newer form: the start goes on,
                       unreadableCallsignLogs gives its path, and the file is as it was. */
            }
        }
        enum def ChangeAfter {
            enum 'none';
            enum firstChange {
                doc /* The copy stands beside the log file, which has the change in the present
                       form; its run: keptForm earlier. */
            }
            enum secondChange { doc /* No further copy; its run: keptForm earlier. */ }
            enum copyNotKept {
                doc /* The change meets a write error and the log file is unchanged; its run:
                       keptForm earlier. */
            }
        }
        enum def Conversion {
            enum converted;
            enum notConverted { doc /* its run: keptForm earlier */ }
        }
        in keptForm : KeptForm default KeptForm::present {
            ref :> shackLog.records; ref :> shackLog.contestSelections;
            ref :> shackLog.nextContestSerial; ref :> shackLog.lotwUploadFailures;
            ref :> shackLog.logFileRead; ref :> shackLog.callsignLogs;
            ref :> shackLog.unreadableCallsignLogs; }
        in changeAfter : ChangeAfter default ChangeAfter::'none' {
            ref :> shackLog.completedQSOPort.completedQSO; ref :> shackLog.notLoggedQSOs; }
        in conversion : Conversion default Conversion::converted {
            ref :> shackLog.logFileRead; }
        assert constraint copyOfAnEarlierFormOnly {
            changeAfter != ChangeAfter::copyNotKept or keptForm == KeptForm::earlier
                or keptForm == KeptForm::earlierSkippedQSOs }
        assert constraint conversionOfAnEarlierFormOnly {
            conversion == Conversion::converted or keptForm == KeptForm::earlier
                or keptForm == KeptForm::earlierSkippedQSOs
                or keptForm == KeptForm::withoutCallsign }
        assert constraint noChangeAfterReadError {
            changeAfter == ChangeAfter::'none'
                or (keptForm != KeptForm::newer and conversion == Conversion::converted) }
        objective { verify 'CL-010-39'; }
    }

    requirement <'CL-010-04'> 'QSOs kept in the shack log' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST take every CompletedQSO a station's QSO hands it, at once and
             always, without a question to the operator, keep it as one record, pass each record
             kept on once ('CL-112-05'), and say what became of each: a QSOKept when it is kept, an
             entry in notLoggedQSOs when its write met a write error ('CL-010-23').
             The CompletedQSOs are written in the order taken. One whose 'app_wsjtrust_contact_id'
             a record has adds nothing and gives no QSOKept and no entry. This is judged when its
             turn to be written comes: a QSO handed again while its first still waits adds nothing
             once the first is kept, and is written when the first met a write error.
             An entry says that a write of this QSO met a write error. That write is not tried
             again, and the QSO is not in the shack log and goes to no external log, unless it is
             handed again and then kept. The entry stands for the rest of the run, also then. A
             QSO handed again whose write fails again has two entries.
             Every station's controls get the QSOKepts (logAgainPort), and the ShackUI gets
             notLoggedQSOs (logFilePort).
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
             band is its band in lower case, else the band that holds freq, else unknown. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: WorkedBefore::add "
                + "(logbook/WorkedBefore.cpp), the write of a logged QSO";
        }
        @CoderChoice { what = "a QSO handed again while its first waits to be written"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-001'> 'A completed QSO kept once' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def QSOIdentity { enum newToLog; enum inShackLog; }
        enum def Writing {
            enum written;
            enum lockedBriefly {
                doc /* Another program has the file locked for less than fileWaitSeconds: then one
                       QSOKept. */
            }
            enum writeError {
                doc /* The QSO stands in notLoggedQSOs and not in records; no QSOKept. */
            }
        }
        in identity : QSOIdentity default QSOIdentity::newToLog {
            ref :> shackLog.completedQSOPort.completedQSO; ref :> shackLog.records; }
        in writing : Writing default Writing::written {
            ref :> shackLog.records; ref :> shackLog.logAgainPort.qsoKept;
            ref :> shackLog.logFilePort.notLoggedQSOs; ref :> shackLog.logLimits; }
        objective { verify 'CL-010-04'; }
    }

    requirement <'CL-010-18'> 'The shack log updated from a file' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* When the operator or an agent asks for a log import of another log program's ADIF
             file (LogImport via logFilePort), the shack log MUST take every QSO of the file, with
             each field of it that ShackLogRecord names, so that each QSO stands once in the
             callsign log it goes to, and say which values it corrected or left out, or refuse the
             file whole (ImportResult, ImportRefused, LogLimits). Of a file taken, added and
             present together are the number of its records.
             A byte order mark at the start of the file is skipped. The file is read as UTF-8; when
             its bytes are not UTF-8, the whole file is read as Windows-1252, where a byte that
             encoding does not define is a control character. White space is blank, tab, carriage
             return and line feed.
             A field's tag is "<", a name, ":", a length in decimal digits, with ":" and a type
             indicator of one letter or without, and ">". A name is any characters but ",", ":",
             "<", ">", "{", "}" and control characters; blanks around it are no part of it, so
             "<call :6>" and "< call:6>" are tags of call. The end tags are "<eoh>" and "<eor>". A
             name and an end tag are read in either case. A tag begins at the last "<" before its
             ">"; a "<" that another "<" follows before the next ">" is text. Anything else between
             "<" and ">" is a malformed tag when it begins, after blanks or without, with the name
             of a field of ShackLogRecord, in either case, and a character follows that is no
             letter, digit or "_", as in "<call 6>", "<call:x>" and "<call:>"; it gives that field
             a faulty value. Otherwise it is text, as "<call>" and the tag that ends a file of
             LoTW, "<APP_LoTW_EOF>". What stands inside a value is no tag.
             What stands before an "<eoh>", from the start of the file or from the end tag before
             it, is a header, whether or not the file begins with a tag; a file without "<eoh>" has
             none. Nothing of a header is a record or has an entry. The first programid of a
             header, also an empty or a faulty one, counts for the records after it up to the next
             header; a header without one has none for them. A record ends with "<eor>"; an "<eor>"
             ends none only when nothing but white space stands between it and the end tag before
             it or the start of the file. Text outside values is a comment, whatever characters it
             has, and is otherwise ignored.
             A length counts bytes of the file or characters. For each value the first of these
             counts that applies is taken, and the order counts: a file that counts bytes can look
             right by characters, since a blank is swallowed unseen.
             1. The count in bytes, when only white space stands between the value and the next tag
             or the end of the file.
             2. The count in characters, on the same condition.
             3. The count in bytes, when white space follows the value directly and the value holds
             no field's tag; the text after it is a comment.
             4. The count in characters, on the conditions of 3.
             No count applies that ends inside a character or beyond the end of the file, or whose
             value would hold an end tag, so that no value swallows a QSO. For the records of
             programid WSJTRUST, the shack log's own export, 2 and 4 alone are tried, and 2 applies
             also to a value that holds an end tag. Reading goes on at the next tag after the
             value, or, when none applies, after the field's own tag.
             A field ShackLogRecord does not name is ignored, whatever is wrong with it; its length
             is read as that of any other, and so is that of a field of a header. A value is empty
             when its length is 0 and a count applies to it; an empty value counts as none.
             A value has these faults, and a faulty one is corrected fault by fault in this order,
             what results being judged for the next; its first fault names it. Every two
             neighbouring faults can both apply to one value.
             1. Its tag is malformed (malformed) or no count applies (lengthMismatch), which cannot
             both apply: it becomes the text after its tag up to the next tag or the end of the
             file, without the white space around it.
             2. It is longer than LogLimits::fieldCharactersMax (fieldTooLong): it becomes its
             first fieldCharactersMax characters.
             3. It has a control character (unsupportedCharacter): a carriage return with a line
             feed, or a single tab, carriage return or line feed, becomes one blank; every other
             control character goes.
             4. It is outside the limits for a file (invalidValue): the white space around it goes;
             then a date written YYYY-MM-DD, YYYY/MM/DD or YYYY.MM.DD loses its separators, and a
             time written HH:MM or HH:MM:SS its colons; a band loses the white space inside it; a
             locator longer than 8 characters whose first 8 are a locator becomes these 8; freq and
             'freq_rx' lose a unit MHz after the number and 'tx_pwr' a unit W, in either case, with
             the white space before it; and one comma without a point becomes a point in these
             three, in 'tx_pwr' only when one or two digits follow it, since three can be thousands.
             A value that is still faulty after that, or empty, has no reading.
             The limits for a file, whose letters are A to Z in either case: call,
             'station_callsign' and operator 1 to 32 letters, digits and "/"; a grid a Maidenhead
             locator of 2, 4, 6 or 8 characters; mode and submode 1 to 32 characters of printable
             ASCII with no blank at either end, as "OLIVIA 8/250"; a signal report at most 16
             characters; a date a day of the calendar from 1930 on; a time HHMM or HHMMSS; band and
             'prop_mode' of their ADIF enumerations in either case; freq, 'freq_rx' and 'tx_pwr'
             decimals above 0; 'app_wsjtrust_contact_id' a UUID once in lower case; the statuses and
             the via of a QSL as ShackLogRecord says. 'comment', name, stx, 'stx_string', srx,
             'srx_string', 'contest_id', 'class', 'arrl_sect', 'state', 'sat_name' and 'sat_mode'
             take any value, also with white space around it. Letters beyond ASCII are kept
             wherever these limits allow them.
             What defines a QSO is its call, 'qso_date', 'time_on' and mode, the four. Of each of
             the four a record must have exactly one value that is not empty, and that value a
             reading, which is taken, with an entry in ImportResult::faults when it was corrected.
             Otherwise the import is refused (qsoUnreadable), so that two QSOs run together by a
             lost "<eor>" never become one, not even with the same four. ImportRefused::fault is
             that of the first such record in the file and in it of the first such one of the four,
             in their order: the fault of its first value without a reading, else repeatedField, or
             missingRequiredField when it has no value.
             Of every other field the first value with a reading is taken, with an entry when it
             was corrected. Every other value of it that is not empty is left out: one without a
             reading with an entry of its fault, one that reads differently from the value taken
             with an entry repeatedField, one that reads the same with none. A field without a value
             taken is absent, an 'app_wsjtrust_contact_id' and a 'lotw_qsl_sent' too. The entries
             of a record stand also when it is present.
             A value taken is kept as it reads, an 'app_wsjtrust_contact_id' in lower case.
             The records of programid LoTW, in either case, are LoTW's report, which names LoTW's
             own confirmation 'qsl_rcvd': there 'qsl_rcvd' is another name of the field
             'lotw_qsl_rcvd' and 'qslrdate' of 'lotw_qslrdate', and a record without a value taken
             of 'lotw_qsl_sent' gets Y, since LoTW holds it.
             Each record goes into the callsign log its 'station_callsign' names, in either case
             ('CL-010-37'), and one that names none into the present one. A record whose
             'station_callsign' was left out as faulty is taken as every QSO and names none, so it
             goes into the present callsign log, and its entry in ImportResult::faults tells the
             operator. Of two values that read differently the one taken, the first with a reading,
             names the log.
             Whether a record is present is judged in the callsign log it goes to, and in that one
             alone: it is present when its 'app_wsjtrust_contact_id' is in that log or was added to
             it before from this file, or when such a record has the same callsign without
             regard to letter case, the same effective band, the same ADIF mode ('CL-010-04') and
             a start at most LogLimits::consolidationSeconds from its own. When several are so
             present, the one with its 'app_wsjtrust_contact_id' takes its confirmation, else the
             first of them in the order of that log, the records added from this file after the
             others. A time without seconds starts at second 0. An unknown band equals only
             an unknown band.
             A present record stays as it is, but for its confirmation: for each of LoTW, QSL
             card and eQSL that the file's record confirms with Y or V and the present one does
             not, the present record takes the status and, where the file gives them, its date
             and its via. A confirmation is never taken away or lowered.
             Every other record is added at the end of that log, in the order of the file, with a
             new 'app_wsjtrust_contact_id', a UUID, when it has none, with 'lotw_qsl_sent' N when
             it has none ('CL-010-33'), and with the present callsign log's callsign as
             'station_callsign' when it names none, all before it is kept.
             The records added and those whose confirmation changed are kept in one change
             ('CL-010-23') of each callsign log. The callsign logs are written one after the other,
             in the order of their callsigns as text, and callsignLogCounts says what was added to
             each and what was present. At the first write error the import stops and is refused
             with writeError; the callsign logs written before it keep what the import did in them,
             and ImportRefused::callsignLogCounts names them. The same import asked again adds
             nothing twice.
             But for the callsign logs written before a writeError, a log import is refused whole
             and changes nothing (ImportRefused), by the first of
             these that applies, and the order counts: shackClosing when it comes after ShackEnds,
             whatever else applies; autoOn while Auto is on at a station of the shack
             (autoOnAtStations, 'CL-119-09'); notADIF when the file has neither an "<eoh>" nor an
             "<eor>", an empty file among them; cutOff when after its last end tag stands a field's
             tag, a malformed tag or a "<" without a ">" after it, or when in a header stands one of
             the four with a value that is not empty, which is a QSO without its end;
             qsoUnreadable; noCallsign when the run has no present callsign log ('CL-010-37') and a
             record of the file names no callsign, one whose 'station_callsign' was left out as
             faulty among them, judged for a file that none of the reasons before it refuses;
             writeError when a change of it meets a write error ('CL-010-23'). autoOn can
             apply with notADIF, cutOff, qsoUnreadable and noCallsign, and every two of these last
             three with each other; notADIF applies with none of the three, since such a file has
             no end tag and so no record, and writeError with none, since only a file taken is
             written. A file with a header and no record is
             taken, and every count of its ImportResult is 0. autoOn is judged when the import's
             turn comes, after the changes before it, and not again while its own writes wait. */
        @FollowsSource { reference = "ADIF 3.1.8, the ADI file format"; }
        @DiffersFromSource {
            what = "ADIF 3.1.8 allows only ASCII in an ADI file; a log import also takes UTF-8 and "
                + "Windows-1252, lengths counted in bytes or in characters, and values that it "
                + "can correct, as other log programs write them ('CL-010-18').";
        }
        @CoderChoice { what = "when autoOn is judged"; }
        @CoderChoice {
            what = "the value of a faulty programid of a header: the one corrections 1 to 3 give "
                + "it; white space around a value that a count gives stays, so ' LoTW' is not "
                + "LoTW";
        }
        @CoderChoice {
            what = "when two values of a field read differently: when what they read as, after the "
                + "corrections, differs in any character, letter case included, so that '20M' and "
                + "'20m' differ and the second has an entry repeatedField; an "
                + "'app_wsjtrust_contact_id' reads in lower case, so its case makes no difference";
        }
        @CoderChoice {
            what = "the letter case of the programid of the shack log's own export: WSJTRUST "
                + "counts in capitals only, as the shack log writes it";
        }
        @CoderChoice {
            what = "several tabs or line ends one after the other: each becomes one blank, a "
                + "carriage return with its line feed being one line end";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-002'> 'An ADIF file taken into the shack log' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def ImportContent {
            enum presentRecords; enum newRecords; enum presentInFile; enum severalPresent;
        }
        enum def IdGiven { enum idAbsent; enum upperCaseUUID; }
        enum def FileForm {
            enum charactersInUTF8 {
                doc /* Another log program's export in UTF-8, its lengths in characters, also with
                       fields that ShackLogRecord does not name. */
            }
            enum lengthsInBytes { doc /* its run: importContent newRecords */ }
            enum windows1252 { doc /* its run: importContent newRecords */ }
            enum lotwReport;
        }
        enum def FaultyField {
            enum 'none';
            enum corrected { doc /* its run: importContent newRecords */ }
            enum valueLeftOut { doc /* its run: importContent newRecords */ }
            enum qsoUnreadable { doc /* its run: importContent newRecords */ }
        }
        in importContent : ImportContent default ImportContent::presentRecords {
            ref :> shackLog.logFilePort.logImport; }
        in fileForm : FileForm default FileForm::charactersInUTF8 {
            ref :> shackLog.logFilePort.logImport; ref :> shackLog.records; }
        in faultyField : FaultyField default FaultyField::'none' {
            ref :> shackLog.logFilePort.importResult; ref :> shackLog.logFilePort.importRefused;
            ref :> shackLog.records; }
        in idGiven : IdGiven default IdGiven::idAbsent {
            ref :> shackLog.logFilePort.logImport; }
        in autoOnAtAStation : Boolean default false {
            ref :> shackLog.autoOnAtStations; ref :> shackLog.logFilePort.importRefused; }
        enum def CallsignNamed {
            doc /* The 'station_callsign' of a record of the file. */
            enum presentCallsign;
            enum anotherCallsign {
                doc /* The same QSO stands in the present callsign log: it is added to the other
                       log all the same. */
            }
            enum noneNamed;
        }
        in callsignNamed : CallsignNamed default CallsignNamed::presentCallsign {
            ref :> shackLog.logFilePort.logImport; ref :> shackLog.logFilePort.importResult;
            ref :> shackLog.settingsPort.callsign; ref :> shackLog.callsignLogs; }
        objective { verify 'CL-010-18'; }
    }

    requirement <'CL-010-33'> 'The QSOs uploaded to LoTW at the shack\'s end' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* At the shack's end the shack log MUST upload the records not yet sent to LoTW of
             every callsign log whose callsign has a LoTWStationLocation (lotwUpload), mark those
             LoTW takes as sent, keep every other not yet sent for the next end of the shack, and
             say why an upload failed, which callsign log cannot be uploaded and which records TQSL
             cannot sign (lotwUploadFailures, logsWithoutStationLocation, lotwNotSigned,
             lotwNotSignedQSOs, lotwUploadDone).
             A record is not yet sent while its 'lotw_qsl_sent' is other than Y and its
             'lotw_qsl_rcvd' is neither Y nor V, each in either case. So one that LoTW has
             confirmed counts as sent, and its 'lotw_qsl_sent' stays as it is.
             The uploads begin at ShackEnds, once everything handed to the shack log before
             ShackEnds has been carried out, its writes included. They take the settings'
             lotwStationLocations and tqslPath (settingsPort) as they are then. Each callsign log
             that has records not yet sent and a LoTWStationLocation for its callsign is one
             upload, the present one no exception, one after the other in the order of the
             callsigns as text. Each has its own parts, its own marks, its own lotwUploadFailure
             and its own LogLimits::lotwUploadMaxSeconds for all its runs of TQSL together. One that
             fails, or whose change meets a write error, ends its own parts alone; the next callsign
             log is uploaded all the same.
             At any time of the run logsWithoutStationLocation gives each callsign log that has
             records not yet sent and no LoTWStationLocation for its callsign, with their number;
             it is not uploaded, its records stay not yet sent, and its marks stay.
             An upload takes each record of its callsign log not yet sent once, in parts, the first
             of at most LogLimits::lotwFirstPartQSOsMax and every further one of at most
             LogLimits::lotwPartQSOsMax records: first all without the mark not signed
             (lotwNotSignedIds), then all with it, by the marks as they are when the upload begins;
             no part holds both kinds. Within each kind the latest start ('qso_date' and 'time_on')
             comes first, those of the same start in the order of the callsign log.
             Each part is two runs of TQSL, one after the other, by the commands LoTWUploadLink
             gives; TQSL is the program tqslPath names, or while it names none tqsl as the PC finds
             it by its search path.
             1. The shack log writes the part as an ADIF file (LoTWUploadFile), and TQSL signs it
             into a signed file and uploads nothing. The exit codes 0, 8 and 9 end this run well.
             With 0 or 9 the signed file (TQSL::signedFile) says which records TQSL signed; with 8
             it signed none, as without a valid callsign certificate, and no signed file is read. A
             record of the part is signed when the signed file has a QSO with its call, 'qso_date',
             effective band ('CL-010-04') and 'time_on' to the minute, without regard to letter
             case and to how the two write date and time; seconds and mode are not compared. So
             records alike in these four are all signed once TQSL has signed one of them, and a
             record whose effective band is unknown is never signed.
             The signed file is not readable when it is missing or the PC cannot read it, its gzip
             does not decode whole, a value is shorter than its length, its content does not end
             with "<eor>", line breaks after it aside, or it has no tCONTACT record.
             2. The shack log writes the records signed as an ADIF file, and TQSL signs and uploads
             it. Only exit code 0 takes the part. Where the first run signed none, there is no
             second, and the part has ended without a failure.
             One change of 'CL-010-23' follows each part and is written before the next begins. In
             it each record uploaded in a part taken gets 'lotw_qsl_sent' Y and 'lotw_qslsdate' the
             UTC day of the shack time (shackTimePort). Once the first run has ended well, each
             record it left out gets the mark not signed and each it signed loses it, also when the
             second then fails.
             The first failure of either run ends the upload: no further part of its callsign log
             begins, and the log's lotwUploadFailure is set in the change of that part, with the
             number of all its records then not yet sent (notSent) and its LoTWUploadCause: an ADIF
             file could not be written, fileNotWritten; TQSL not started, tqslNotFound; an exit
             code that does not end the first run well or take the part in the second, tqslFailed
             with the code; the first run ended with 0 or 9 and its signed file is not readable,
             signedFileUnreadable, which uploads nothing and changes no mark; the runs of the
             upload not all ended within LogLimits::lotwUploadMaxSeconds from the start of the
             first, of the time that has passed, timeLimit, and the shack log ends TQSL's process
             and starts no further run of this upload.
             When a change meets a write error, what is kept stays as it was, lotwUploadFailure
             among it, and no further part of this callsign log begins.
             What LoTW may have taken unmarked, after a broken connection, a time limit or a write
             error, is sent again with the next end of the shack.
             The ADIF files and the signed files stand in the temporary folder of the user, as
             Windows names it, and are removed at each end of the upload named here, a file not
             written whole among them.
             A lotwUploadFailure goes in the change of the last part of an upload of its callsign
             log when every part has ended without a failure, also where TQSL left records out. It
             is absent, too, while no record of that log is not yet sent: a log import
             ('CL-010-18') whose confirmations leave none takes it away in its change of that log.
             Otherwise it stands, from one run to the next, also that of a callsign log not
             uploaded for want of a LoTWStationLocation.
             lotwUploadDone is false from the shack's start and true once the change of the part
             that ends the last upload is written or has met its write error, or, without any
             upload, when the first would begin; the shack ends only then ('CL-005-09').
             From the read at the shack's start on, so that the next start warns the operator,
             lotwNotSigned gives each callsign log that has records not yet sent with the mark and a
             LoTWStationLocation for its callsign, with their number, and lotwNotSignedQSOs the
             latest of them, until they are sent or LoTW has confirmed them. A callsign log without
             a LoTWStationLocation stands in logsWithoutStationLocation alone, since its records are
             not tried again; it stands in lotwNotSigned again once its callsign has one.
             The ShackUI shows all this (logFilePort, 'CL-010-31', 'CL-227-01'). TQSL, its station
             locations and the callsign certificate of each callsign are the operator's, installed
             on the shack's PC. The confirmations of LoTW come back by a log import of LoTW's ADIF
             file. */
        @DiffersFromSource {
            what = "WSJT-X does not upload to LoTW: the operator runs TQSL himself; the shack log "
                + "uploads its records at the shack's end through TQSL ('CL-010-33').";
        }
        @FollowsSource {
            reference = "ADIF 3.1.8: LOTW_QSL_SENT and LOTW_QSLSDATE, values of QSL Sent";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-008'> 'The records uploaded to LoTW or kept not yet sent' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def UploadEnd {
            enum taken;
            enum otherExitCode {
                doc /* The second run of a part fails: the records the first signed stay not yet
                       sent without the mark, and any it left out get the mark; its run: signed
                       some. */
            }
            enum noTQSL;
            enum timeLimit {
                doc /* The two runs together last longer than the limit, neither does alone. */
            }
            enum signedFileUnreadable; enum noStationLocation;
        }
        enum def Signed {
            doc /* What TQSL signs of the records without the mark not signed. */
            enum 'all';
            enum some {
                doc /* The first run ends with exit code 9: the records signed are uploaded and,
                       once taken, marked sent; the others get the mark. */
            }
            enum 'none' {
                doc /* The first run ends with exit code 8: there is no second and no failure. */
            }
        }
        enum def Parts {
            doc /* The parts of the records without the mark not signed. */
            enum one;
            enum two { doc /* More records than the first part holds, the latest in it. */ }
            enum secondFails {
                doc /* The second of two parts fails, and the records of the first stay marked
                       sent; its run: uploadEnd otherExitCode. */
            }
        }
        enum def MarkedBefore {
            doc /* Whether a record has the mark not signed when the upload begins. */
            enum 'none';
            enum stillNotSigned {
                doc /* TQSL leaves it out again: it goes after all others and holds none back. */
            }
            enum nowSigned { doc /* TQSL signs it: it is sent and has the mark no more. */ }
        }
        enum def LogsNotSent {
            doc /* The callsign logs with records not yet sent; uploadEnd is the end of the first
                   upload, and every other is taken. */
            enum oneLog;
            enum twoLogs;
            enum twoOneWithoutStationLocation {
                doc /* The one with a LoTWStationLocation is uploaded; the other stands in
                       logsWithoutStationLocation before and after. */
            }
            enum twoFirstFails {
                doc /* The second is uploaded and marked all the same; its run: uploadEnd
                       otherExitCode. */
            }
        }
        in uploadEnd : UploadEnd default UploadEnd::taken {
            ref :> shackLog.settingsPort.lotwStationLocations;
            ref :> shackLog.settingsPort.tqslPath; ref :> shackLog.logLimits;
            ref :> shackLog.lotwUploadPort; ref :> shackLog.lotwUploadFailures; }
        in signed : Signed default Signed::'all' {
            ref :> shackLog.lotwUploadPort; ref :> shackLog.records;
            ref :> shackLog.logFilePort.lotwNotSigned;
            ref :> shackLog.logFilePort.lotwNotSignedQSOs; }
        in parts : Parts default Parts::one {
            ref :> shackLog.records; ref :> shackLog.logLimits.lotwFirstPartQSOsMax;
            ref :> shackLog.lotwUploadPort; }
        in markedBefore : MarkedBefore default MarkedBefore::'none' {
            ref :> shackLog.callsignLogs.lotwNotSignedIds;
            ref :> shackLog.logFilePort.lotwNotSigned; }
        in confirmedByLoTW : Boolean default false {
            doc /* A record with 'lotw_qsl_sent' N and 'lotw_qsl_rcvd' Y is not handed to TQSL. */
            ref :> shackLog.records; }
        in logsNotSent : LogsNotSent default LogsNotSent::oneLog {
            ref :> shackLog.callsignLogs; ref :> shackLog.logFilePort.lotwUploadFailures;
            ref :> shackLog.logFilePort.logsWithoutStationLocation;
            ref :> shackLog.settingsPort.lotwStationLocations; ref :> shackLog.lotwUploadDone; }
        assert constraint firstFailsNeedsFailure {
            logsNotSent != LogsNotSent::twoFirstFails
                or (uploadEnd != UploadEnd::taken
                    and uploadEnd != UploadEnd::noStationLocation) }
        objective { verify 'CL-010-33'; }
    }

    verification <'TC-011-030'> 'TQSL found, run and ended at the shack\'s end' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        @CaseLevel { level = 3; }
        enum def TQSLFound { enum byPath; enum bySearchPath; enum notFound; }
        enum def TQSLEnd {
            enum exitZero;
            enum otherExitCode { doc /* The first run of a part, which signs, ends with it. */ }
            enum noEnd;
        }
        enum def Signed {
            enum 'all';
            enum some {
                doc /* Read from the signed file that a run of TQSL wrote: the first run ends with
                       exit code 9, and exitZero is the end of the second, which uploads. */
            }
        }
        in tqslFound : TQSLFound default TQSLFound::byPath {
            ref :> shackLog.settingsPort.tqslPath; ref :> shackLog.lotwUploadPort; }
        in tqslEnd : TQSLEnd default TQSLEnd::exitZero { ref :> shackLog.lotwUploadPort; }
        in signed : Signed default Signed::'all' {
            ref :> shackLog.lotwUploadPort; ref :> shackLog.logFilePort.lotwNotSigned; }
        assert constraint endNeedsStart {
            tqslFound != TQSLFound::notFound
                or (tqslEnd == TQSLEnd::exitZero and signed == Signed::'all') }
        objective { verify 'CL-010-33'; }
    }

    requirement <'CL-085-03'> 'The contest serial' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST keep the contest serial the shack transmits next, one in each
             callsign log for all stations of the shack, and give that of the present one to every
             station's QSO (nextContestSerial via completedQSOPort).
             At each ContestSerialSent the shack log makes it one higher than the serial sent,
             unless it is higher already: a serial is used once it is on the air, also when its
             QSO is halted later. A CompletedQSO counts nothing. A serial that cannot be stored
             refuses and delays no transmission ('CL-010-23').
             The shack log keeps it with contestSelections ('CL-010-23'). At the shack's start it
             is the one kept, and 1 while none is kept or no contest is selected, or where the
             contest selected counts as a selection in the present callsign log ('CL-010-37').
             Each selection of a contest for the shack ('CL-063-10') sets it to 1; the end of a
             selection leaves it as it is. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-085-007'> 'The contest serial counted' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def SerialGiven {
            enum noneSent {
                doc /* A CompletedQSO with a QSO exchange comes and no ContestSerialSent:
                       nextContestSerial stays. */
            }
            enum sent;
            enum sentBelowNext {
                doc /* The serial sent is lower than nextContestSerial less one: it stays. */
            }
            enum sentNotStored {
                doc /* The write meets a write error: nextContestSerial is one higher for the run
                       and is kept with the next write that succeeds. */
            }
        }
        enum def SelectionMoment {
            enum noContestSelected;
            enum selectedAtStart {
                doc /* The shack starts again with the contest still selected: nextContestSerial
                       is the one it had, also after a QSO halted once its serial was sent. */
            }
            enum noneKeptAtStart {
                doc /* The shack starts with a contest selected and a log file that keeps no
                       nextContestSerial: it is 1. */
            }
            enum nextSelection {
                doc /* After the serial 1 sent has made nextContestSerial 2, another contest is
                       selected: nextContestSerial is 1 again; its run: serialGiven sent. */
            }
            enum callsignChangedBack {
                doc /* After the serial 1 sent, the shack starts again with another callsign and the
                       contest still selected: nextContestSerial is 1; it starts again with the
                       first callsign: it is 2 again; its run: serialGiven sent. */
            }
        }
        in serialGiven : SerialGiven default SerialGiven::noneSent {
            ref :> shackLog.completedQSOPort.contestSerialSent;
            ref :> shackLog.completedQSOPort.completedQSO; }
        in selectionMoment : SelectionMoment default SelectionMoment::noContestSelected {
            ref :> shackLog.settingsPort.selectedContest; ref :> shackLog.settingsPort.callsign;
            ref :> shackLog.settingsPort.contestSelectedAt; ref :> shackLog.contestSelections; }
        objective { verify 'CL-085-03'; }
    }

    requirement <'CL-112-05'> 'A logged QSO given to the external log' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST give the external log each record it keeps of a CompletedQSO,
             once, when it is kept; give it again the last record of a station when the operator
             asks with Log again in that station's controls; and give it each DX call a click in
             Band Activity gives (externalLogPort).
             No record of a log import and no QSO not logged is given ('CL-010-04').
             Log again (LogAgain via logAgainPort) gives the last record of the asking station that
             the shack log has kept in this run (lastQSOOfStation) again, for an external log
             that missed it, and adds nothing to the shack log. It is answered (LogAgainAnswer)
             with given true, or false while that station has no record kept in this run.
             The DX call (dxCallPort) is given as it comes; it changes no QSO and no
             transmission.
             Over the externalLogMessages connection each record goes as QSO Logged and then
             Logged ADIF, under the Id of the station whose QSO it is, to each open UDPTarget that
             selects them (ExternalLogLink::loggedFields, 'CL-040-01'); Logged ADIF names the
             program WSJTRUST in its header.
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
            what = "WSJT-X names WSJT-X as programid of Logged ADIF; the shack names WSJTRUST "
                + "('CL-112-05').";
        }
        @DiffersFromSource {
            what = "WSJT-X sends a QSO to its UDP server also when the write to its log failed; "
                + "the shack gives the external log only a QSO it has logged ('CL-112-05').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-040-01'> 'The links to the external logs' {
        subject link : WsjtRustShackLog::ExternalLogLink;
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
             and Logged ADIF go out after it as at any other time.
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
        subject link : WsjtRustShackLog::ExternalLogLink;
        in ref shackLog : WsjtRustShackLog::ShackLog;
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
        subject link : WsjtRustShackLog::ExternalLogLink;
        in ref shackLog : WsjtRustShackLog::ShackLog;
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
        subject link : WsjtRustShackLog::ExternalLogLink;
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
                + "station's is also the callsign the operator clicks in Band Activity, "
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
        subject link : WsjtRustShackLog::ExternalLogLink;
        in ref shackLog : WsjtRustShackLog::ShackLog;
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
        in activity : WsjtRustQSO::QSO::Activity default WsjtRustQSO::QSO::Activity::none {
            ref :> link.shackLog.stationStatus.activityInForce; }
        in stations : StationsRunning default StationsRunning::oneStation {
            ref :> link.shackLog.stationStatus; }
        objective { verify 'CL-040-07'; }
    }

    verification <'TC-112-005'> 'A logged QSO sent as QSO Logged and Logged ADIF' {
        subject shackLog : WsjtRustShackLog::ShackLog;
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
        subject shackLog : WsjtRustShackLog::ShackLog;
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
        subject shackLog : WsjtRustShackLog::ShackLog;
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
        subject shackLog : WsjtRustShackLog::ShackLog;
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
        subject shackLog : WsjtRustShackLog::ShackLog;
        @CaseLevel { level = 1; }
        enum def ClearTrigger { enum bandChanged; enum decodeOnly; }
        in trigger : ClearTrigger default ClearTrigger::bandChanged {
            ref :> shackLog.stationReportsPort.decodesCleared;
            ref :> shackLog.stationReportsPort.stationDecode; }
        in selected : Boolean default true { ref :> shackLog.settingsPort.udpTargets; }
        objective { verify 'CL-040-10'; }
    }
}
