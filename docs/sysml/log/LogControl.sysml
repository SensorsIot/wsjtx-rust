package WstxLogControl {
    private import WstxTerms::Grid;
    private import WstxTerms::Callsign;
    private import WstxTerms::Limits;
    private import WstxTerms::Context;
    private import WstxTerms::Config;
    private import WstxTerms::Status;
    private import WstxTerms::Refusal;
    private import WstxTerms::Failure;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import WstxTerms::Command;
    private import WstxTerms::Request;
    private import ScalarValues::*;
    private import WstxStrategies::DuplicateQSORule;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    doc /* What the supervisor gives the log function (what the profile says, the
         operator's log commands) and what the log answers and reports. */

    attribute def LogRecord {
        doc /* One QSO of the logbook, as its ADIF fields.
             Each feature bears the name of the ADIF field the log writes for it, in lower
             case, as the logbook file writes it; ADIF's names are the same in either case, so
             a field another program's file writes in upper case is the field of that name.
             The model names each field and tag so.
             An absent feature is a field without a value.
             The sentences on the features say what the log saves for a completed QSO;
             a record taken from another program's file keeps what that file says, within
             the wider limits of the update.
             For a completed QSO each field is filled so, and by nothing else: qso fills
             'app_wstxrust_contact_id', call, gridsquare, mode, submode, 'rst_sent',
             'rst_rcvd', 'qso_date', 'time_on', 'qso_date_off', 'time_off', band, freq,
             'station_callsign', 'my_gridsquare', the contest fields (stx, 'stx_string', srx,
             'contest_id', 'srx_string', 'class', 'arrl_sect', 'state')
             (WstxStandardQso::'CL-085-02'); the log fills operator, 'comment', 'tx_pwr' and
             'prop_mode' (WstxLogbook::'CL-010-04'); name, 'sat_name', 'sat_mode', 'freq_rx'
             and the QSL fields stay without a value. */
        @FollowsSource {
            reference = "ADIF 3.1.8: the fields and their enumerations; WSJT-X at the "
                + "behaviour baseline (WstxRequirements::BehaviorBaseline): AdifQso::to_adif "
                + "(logbook/AdifQso.cpp), the field set and its order";
        }
        @DiffersFromSource {
            what = "WSJT-X writes no QSL confirmation field and no field of its own; the "
                + "record adds 'lotw_qsl_rcvd' to 'eqsl_qslrdate', which an update takes in "
                + "(CL-010-18), and 'app_wstxrust_contact_id', the QSO's identity, of which "
                + "the logbook has one record each (CL-010-23).";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute 'app_wstxrust_contact_id' : UUID {
            doc /* The identity of the QSO. */ }
        attribute call : Callsign {
            doc /* 3 to 13 characters of A to Z, 0 to 9 and "/", with at least one
                 digit. */ }
        attribute gridsquare : Grid[0..1] {
            doc /* A Maidenhead locator of 4 or 6 characters; absent when not known. */ }
        attribute mode : String {
            doc /* FT8, or MFSK for FT4. */ }
        attribute submode : String[0..1] {
            doc /* FT4 with the mode MFSK, absent with FT8. The ADIF mode of a record is its
                 submode in upper case when its mode is MFSK in either case and it has a
                 submode, otherwise its mode in upper case: a record with the mode MFSK and no
                 submode has the ADIF mode MFSK. */ }
        attribute 'rst_sent' : String[0..1] {
            doc /* A signed SignalReport of two digits from -50 to +49, an RST 5n9 with n
                 from 2 to 9, or an RS from 52 to 59. */ }
        attribute 'rst_rcvd' : String[0..1] { doc /* As 'rst_sent'. */ }
        attribute 'qso_date' : String {
            doc /* The date of the start on the PCClock's UTC, without the ClockCorrection,
                 YYYYMMDD. */ }
        attribute 'time_on' : String {
            doc /* The time of the start on the PCClock's UTC, without the ClockCorrection,
                 HHMMSS. */ }
        attribute 'qso_date_off' : String[0..1] {
            doc /* The date of the end on the PCClock's UTC, as 'qso_date'. This, 'time_off'
                 and 'station_callsign' may be absent on a record of an update; the record of
                 a completed QSO always has them. */ }
        attribute 'time_off' : String[0..1] {
            doc /* The time of the end on the PCClock's UTC, as 'time_on'; the end is not
                 before the start. */ }
        attribute band : String[0..1] {
            doc /* A band of the ADIF enumeration, in lower case. The effective band of a
                 record is its band in lower case, without one the band that contains freq,
                 and otherwise unknown. */ }
        attribute freq : String[0..1] {
            doc /* The frequency in MHz with six decimals; it lies in the band. */ }
        attribute 'station_callsign' : Callsign[0..1] { doc /* The shack's callsign. */ }
        attribute 'my_gridsquare' : Grid[0..1] {
            doc /* The shack's grid; absent when the shack has none. */ }
        attribute 'tx_pwr' : String[0..1] {
            doc /* Watts: a positive decimal of at most 16 characters. */ }
        attribute 'comment' : String[0..1] {
            doc /* One line of 1 to LogLimits::fieldCharactersMax printable ASCII
                 characters without "<" and ">". */ }
        attribute name : String[0..1] {
            doc /* The name of the OtherStation's operator, as 'comment'. No completed QSO
                 fills it. */ }
        attribute operator : Callsign[0..1] {
            doc /* The callsign of the Operator, where it is another than the shack's
                 callsign. */ }
        attribute 'prop_mode' : String[0..1] {
            doc /* A value of the ADIF enumeration Propagation Mode, in upper case. */ }
        attribute 'sat_name' : String[0..1] { doc /* The satellite, as 'comment'. */ }
        attribute 'sat_mode' : String[0..1] {
            doc /* The mode of the satellite, as 'comment'. */ }
        attribute 'freq_rx' : String[0..1] {
            doc /* The receive frequency in MHz: a positive decimal. */ }
        attribute stx : String[0..1] { doc /* The serial transmitted: 1 to 4 digits. */ }
        attribute 'stx_string' : String[0..1] {
            doc /* This and the other contest texts: 1 to 32 printable ASCII characters
                 without "<" and ">". */ }
        attribute srx : String[0..1] { doc /* The serial received: 1 to 4 digits. */ }
        attribute 'contest_id' : String[0..1];
        attribute 'srx_string' : String[0..1];
        attribute 'class' : String[0..1];
        attribute 'arrl_sect' : String[0..1];
        attribute 'state' : String[0..1];
        attribute 'lotw_qsl_rcvd' : String[0..1] {
            doc /* This, 'qsl_rcvd' and 'eqsl_qsl_rcvd': a value of the ADIF enumeration
                 QSL Rcvd (Y, N, R, I, V), in either case. A record is confirmed when one
                 of the three is Y or V. */ }
        attribute 'lotw_qslrdate' : String[0..1] { doc /* A date, as the other two dates. */ }
        attribute 'qsl_rcvd' : String[0..1];
        attribute qslrdate : String[0..1];
        attribute 'qsl_rcvd_via' : String[0..1] {
            doc /* A value of the ADIF enumeration QSL Via (B, D, E, M). */ }
        attribute 'eqsl_qsl_rcvd' : String[0..1];
        attribute 'eqsl_qslrdate' : String[0..1];
    }
    attribute def UUID :> String {
        doc /* A UUID of version 4: 36 lower-case characters, hexadecimal digits in groups
             of 8, 4, 4, 4 and 12 joined by "-", with the variant digit 8, 9, a or b. */
    }
    attribute def LogShackConfig :> Config {
        doc /* The shack's settings that the log writes into the LogRecord of each completed
             QSO (LogRecord). Each is absent until the operator sets it. */
        attribute operator : Callsign[0..1] {
            doc /* The operator's own callsign where it is another than the shack's, for
                 operator: 3 to 13 characters of A to Z, 0 to 9 and "/", with at least one
                 digit. */ }
        attribute 'comment' : String[0..1] {
            doc /* The comment of every QSO, for the field 'comment': one line of 1 to
                 LogLimits::fieldCharactersMax printable ASCII characters without "<" and
                 ">". */ }
    }
    attribute def LogStationConfig :> Config {
        doc /* The station's settings that the log writes into the LogRecord of each completed
             QSO (LogRecord). Each is absent until the operator sets it. */
        attribute txPower : String[0..1] {
            doc /* The station's transmit power in watts, for 'tx_pwr': a positive decimal of
                 at most 16 characters. */ }
        attribute propMode : String[0..1] {
            doc /* The station's propagation mode, for 'prop_mode': a value of the ADIF
                 enumeration Propagation Mode, in upper case. */ }
    }
    item def LogConfigured :> Context {
        doc /* The settings of the log, which the supervisor gives
             (WstxStationAuthority::'CL-005-08'). */
        attribute shack : LogShackConfig;
        attribute station : LogStationConfig;
    }
    attribute def LogLimits :> Limits {
        doc /* The limits of the log. */
        attribute retrySeconds : Integer = 30 {
            doc /* The longest time from a save or a read of the file that fails, while no try
                 runs, during which the log tries again (WstxLogbook::'CL-010-04'). */ }
        attribute fieldCharactersMax : Integer = 1024 {
            doc /* The longest value of a field: a value at the limit is taken, one over is
                 refused. */ }
        attribute consolidationSeconds : Integer = 120 {
            doc /* The longest time between the starts of two records that count as the same
                 QSO when a file updates the logbook (WstxLogbook::'CL-010-18'). */ }
    }

    item def LogContext :> Context {
        doc /* What the log needs to know of the station, which the supervisor gives
             (WstxStationAuthority::'CL-005-08'). */
        attribute contestDuplicateQSORule : DuplicateQSORule[0..1] {
            doc /* The DuplicateQSORule of the contest in force; absent while the active
                 OperatingStrategy is not a contest OperatingStrategy. */ }
        attribute folder : String {
            doc /* The shack's folder (WstxProfileAccess::ProfileFolder,
                 its shackPath), in which the log saves the logbook, shared by the shack's
                 stations. The folder of the first LogContext applies for the StationRun; a
                 later one changes nothing until the next station start. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }

    attribute def Logbook {
        doc /* is: The saved QSOs of the shack, shared by its OwnStations. */
        attribute records : LogRecord[0..*] ordered;
    }
    constraint def QSOLogged {
        doc /* is: The QSO is saved in the logbook. */
    }
    abstract item def LogRequest :> Request {
        doc /* A request that the log answers: from the supervisor on control, ReadLogbook
             also from ranking on logbookRecords, and ReadNewestLogRecord from udp on
             newestRecord. */
    }
    item def ReadLogbook :> LogRequest, Read {
        doc /* Read records of the logbook. Answered by LogbookRecordsAnswer, or by
             LogFailed. */
        attribute firstIndex : Natural {
            doc /* The index of the first record asked for. */ }
        attribute count : Natural[0..1] {
            doc /* How many records are asked for; absent: all. */ }
    }
    attribute def IndexedRecord {
        doc /* One record of the logbook with its place in it. */
        attribute index : Integer {
            doc /* The place of the record in the logbook, from 0. */ }
        attribute record : LogRecord;
    }
    item def LogbookRecordsAnswer :> Answer {
        ref item request : ReadLogbook { doc /* The read it answers. */ }
        attribute total : Integer { doc /* The records in the logbook. */ }
        attribute changes : Integer {
            doc /* A number that two answers give alike only when the logbook did not change
                 between them, by this station or by another station's change taken in. */ }
        attribute records : IndexedRecord[0..*] ordered {
            doc /* The records asked for, in the order of the logbook. */ }
    }
    item def ReadNewestLogRecord :> LogRequest, Read {
        doc /* Read the newest record of the logbook: its last one. Answered by
             NewestLogRecordAnswer, or by LogFailed. */
    }
    item def NewestLogRecordAnswer :> Answer {
        ref item request : ReadNewestLogRecord { doc /* The read it answers. */ }
        attribute record : LogRecord[0..1] {
            doc /* The last LogRecord of the logbook; absent while the logbook has
                 none. */ }
    }
    item def ExportLogbook :> LogRequest, Read {
        doc /* Give the whole logbook as an ADIF file. Answered by ExportLogbookAnswer, or
             by LogFailed. */
    }
    item def ExportLogbookAnswer :> Answer {
        ref item request : ExportLogbook { doc /* The read it answers. */ }
        attribute text : String { doc /* The logbook as the text of an ADIF file. */ }
    }
    attribute def FileBytes {
        doc /* Bytes of a file: any byte values, with no text encoding. */
    }
    item def UpdateFromFile :> LogRequest, Command {
        doc /* Take the QSOs of another logging program's ADIF file into the logbook.
             Answered by UpdateResult, or by LogRefused or LogFailed. */
        attribute file : FileBytes { doc /* The whole file. */ }
    }
    item def UpdateResult :> Answer {
        ref item request : UpdateFromFile { doc /* The command it answers. */ }
        attribute added : Integer { doc /* The records added. */ }
        attribute present : Integer { doc /* The file's records that were already present. */ }
        attribute confirmed : Integer {
            doc /* The file's present records that gave the record already there a
                 confirmation it did not have; two that give one record a confirmation
                 count two. */ }
    }
    enum def LogRefusalReason {
        doc /* Why the log refuses. A refusal changes nothing. Each refusal is bound to its
             one reason: LogRefused to fileFaulty, WstxOperatingChain::CompletedQSORefused
             to sameStationAgain.
             fileFaulty: an update's file has a fault and is refused as a whole;
             LogRefused::fault names it.
             sameStationAgain: a completed QSO is WstxLogbook::SameStationAgain. */
        @BuildStatus { build = ImplementationStatus::partial; }
        enum fileFaulty;
        enum sameStationAgain;
    }
    item def LogRefused :> Refusal {
        ref item request : UpdateFromFile { doc /* The update it refuses. */ }
        attribute reason : LogRefusalReason = LogRefusalReason::fileFaulty;
        attribute fault : ADIFault { doc /* The fault for which the file is refused. */ }
    }
    item def LogFailed :> Failure {
        doc /* The answer to a request that the log could not carry out because the file of
             the logbook cannot be read or written. It changes nothing. */
        ref item request : LogRequest { doc /* The request it answers. */ }
        attribute reason : LogFailureReason = LogFailureReason::storageUnavailable;
    }
    enum def ADIFaultKind {
        doc /* The kind of a fault of a file, a record or a field.
             malformed: a broken tag, an "<eoh>" after the header or an "<eor>" without a
             field before it, a missing end of header or of record, or a field of LogRecord
             given twice.
             lengthMismatch: a length that reaches beyond the file, or text after a value of
             a field of LogRecord.
             unsupportedCharacter: bytes that are not UTF-8, a control character other than
             tab, carriage return and line feed outside a value, or a character of a value of
             a field of LogRecord that is not printable ASCII (WstxLogbook::'CL-010-18').
             fieldTooLong: a value of a field of LogRecord longer than
             LogLimits::fieldCharactersMax, or a field name longer than the reader takes.
             missingRequiredField: no call, 'qso_date', 'time_on' or mode.
             invalidValue: a value of a field of LogRecord outside what its field allows. */
        enum malformed;
        enum lengthMismatch;
        enum unsupportedCharacter;
        enum fieldTooLong;
        enum missingRequiredField;
        enum invalidValue;
    }
    attribute def ADIFault {
        doc /* The fault of a file for which an update refuses it as a whole: the first
             that WstxLogbook::'CL-010-18' names. */
        attribute code : ADIFaultKind;
        attribute recordIndex : Integer[0..1] {
            doc /* The record at which it was found, counted from 0; a fault of the header
                 is named at record 0, at the start of the file; absent for bytes that are not
                 UTF-8. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute field : String[0..1] {
            doc /* The name of the field in lower case; absent when none is meant. */ }
    }
    enum def LogFailureReason {
        doc /* Why the log could not do what it took.
             storageUnavailable: the file of the logbook cannot be read or written, in the
             state unavailable of WstxLogbook::LogbookAvailability or for a blockage of the
             file in the state available; it does not tell the two apart (LogFailed,
             WstxOperatingChain::CompletedQSOFailed). */
        enum storageUnavailable;
    }
    enum def LogAttemptError {
        doc /* What became of the completed QSO a LogAttempt names, while it is not saved: an
             outcome, no reason of a Refusal or a Failure.
             delayed: a save of its record failed; the record is tried again.
             givenUp: the tries are spent, or the logbook is unavailable: the record is not in
             the logbook and is not given.
             refused: the QSO was refused (WstxOperatingChain::CompletedQSORefused, with its
             reason). */
        @BuildStatus { build = ImplementationStatus::partial; }
        enum delayed;
        enum givenUp;
        enum refused;
    }
    item def LogAttempt :> Status {
        doc /* What last became of a completed QSO, the one it names; one is sent at each
             event WstxLogbook::'CL-010-04' names for it. Absent until the first one. */
        attribute qsoId : UUID;
        attribute callsign : Callsign { doc /* The OtherStation's: the record's call. */ }
        attribute qsoDate : String { doc /* The QSO's start: the record's 'qso_date'. */ }
        attribute timeOn : String {
            doc /* The QSO's start: the record's 'time_on'. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute saved : Boolean { doc /* True when the QSO is QSOLogged. */ }
        attribute error : LogAttemptError[0..1] { doc /* Absent when saved. */ }
    }
    enum def LogNotReady {
        doc /* Why the log is not ready: each literal is the name of the state of
             WstxLogbook::LogbookAvailability it is reported in. */
        enum reading;
        enum unavailable;
    }
    item def LogReadiness :> Status {
        doc /* Whether the log is ready. */
        attribute notReady : LogNotReady[0..1] {
            doc /* Present in the states reading and unavailable. */ }
        attribute ready : Boolean {
            doc /* True in the state available, where notReady is absent. */ }
        attribute faultLine : Integer[0..1] {
            doc /* In the state unavailable: the first line of the logbook file, counted from
                 1, that is not as the log writes it; absent when the log could not read the
                 file, and in every other state. For an 'app_wstxrust_contact_id' given twice
                 it is the line of the second. */ }
    }
    item def LogSaving :> Status {
        doc /* How many completed QSOs the log has still to save or give up
             (WstxLogbook::'CL-010-04'). */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute waiting : Natural {
            doc /* The QSOs that wait for the lock and the records queued, delayed records
                 among them; 0 when none. */ }
    }

    port def LogControlPort {
        doc /* Written from the supervisor's side; the log uses the conjugate.
             Several commands may be open at once; each answer names its command.
             LogContext and LogConfigured have no answer. */
        out item context : LogContext;
        out item configuration : LogConfigured;
        out item read : ReadLogbook {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item export : ExportLogbook;
        out item update : UpdateFromFile;
        in item records : LogbookRecordsAnswer;
        in item exported : ExportLogbookAnswer;
        in item result : UpdateResult;
        in item refused : LogRefused;
        in item failed : LogFailed;
        in item attempt : LogAttempt;
        in item saving : LogSaving;
        in item readiness : LogReadiness {
            doc /* Whether the log is ready. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    port def NewestLogRecordPort {
        doc /* Written from the log's side; udp uses the conjugate. Each ReadNewestLogRecord is
             answered once, by a NewestLogRecordAnswer that names it, or by a LogFailed that
             names it
             when the log cannot read the logbook file: while the logbook is unavailable, or
             when a blockage of the file outlasts the tries (WstxLogbook::'CL-010-23'). */
        in item read : ReadNewestLogRecord;
        out item newest : NewestLogRecordAnswer;
        out item failed : LogFailed;
    }
    interface def NewestLogRecordLink {
        doc /* The logbook's newest record, from the log to udp. */
        end log : NewestLogRecordPort;
        end udp : ~NewestLogRecordPort;
    }
    interface def LogControl {
        doc /* The supervisor commands the log function; the log answers, reports what
             becomes of each completed QSO (LogAttempt) and how many it has still to save
             (LogSaving), and reports its readiness (LogReadiness). */
        end station : LogControlPort;
        end log : ~LogControlPort;
    }
}
