package WsjtRustShackLog {
    doc /* The shack log. */
    private import ScalarValues::*;
    private import SequenceFunctions::size;
    private import WstxMarks::*;
    private import WsjtRustQSO::CompletedQSOPort;
    private import WsjtRustQSO::CompletedQSO;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustShackTime::ShackTimePort;
    private import WsjtRustCarriers::UDP;
    private import WsjtRustCarriers::TQSL;
    private import WsjtRustBandPicture::StationReportsPort;
    private import WsjtRustBandPicture::StationDecode;
    private import WsjtRustBandPicture::DecodesCleared;
    private import WsjtRustBandPicture::StationStatus;

    part def ShackLog {
        @ImplementedIn {
            module = "crates/shacklog/src/lib.rs; crates/shacklog/src/adif_read.rs; "
                + "crates/shacklog/src/cabrillo.rs; crates/shacklog/src/dates.rs; "
                + "crates/shacklog/src/external_log.rs; crates/shacklog/src/figures.rs; "
                + "crates/shacklog/src/import.rs; crates/shacklog/src/kept.rs; "
                + "crates/shacklog/src/limits.rs; crates/shacklog/src/neighbours.rs; "
                + "crates/shacklog/src/operating_system.rs; crates/shacklog/src/part.rs; "
                + "crates/shacklog/src/port.rs; crates/shacklog/src/protocol.rs; "
                + "crates/shacklog/src/record.rs; crates/shacklog/src/seams.rs";
        }
        port completedQSOPort : ~CompletedQSOPort;
        port externalLogPort : ExternalLogPort;
        port workedBeforePort : WorkedBeforePort;
        port settingsPort : ~SettingsPort;
        port logFilePort : LogFilePort;
        port logAgainPort : LogAgainPort;
        port dxCallPort : ~DXCallPort;
        port stationReportsPort : ~StationReportsPort;
        port shackTimePort : ~ShackTimePort;
        port lotwUploadPort : LoTWUploadPort;
        attribute logFileRead : LogFileRead[0..1] {
            doc /* How the read of the log file at the shack's start ended ('CL-010-23'); absent
                   until then, the same for the rest of the run. The shack log owns it; the shack
                   reads it at its start, and the ShackUI shows noLogFile. */
        }
        attribute records : ShackLogRecord[0..*] ordered {
            doc /* The records of the shack log, in its order. The shack log owns them. */
        }
        attribute shackInService : Boolean {
            doc /* The shack owns it and binds the shack log to it ('CL-040-01'). */
        }
        attribute notLoggedQSOs : LogQSO[0..*] ordered {
            doc /* Each CompletedQSO of this run whose write met a write error, in the order taken
                   ('CL-010-04'); it only grows and ends with the run. The shack log owns it; the
                   ShackUI shows it. */
        }
        attribute nextContestSerial : Integer {
            doc /* The contest serial the shack transmits next ('CL-085-03'). The shack log owns
                   it and keeps it from one run to the next with its records; each station's QSO
                   reads it. */
        }
        attribute lastQSOOfStation : StationLastQSO[0..6] {
            doc /* The last record each station's QSO handed in this run and the shack log kept,
                   at most one for a station's letter ('CL-112-05'). The shack log owns it. */
        }
        attribute contestSelections : ContestSelection[0..*] {
            doc /* For each contest ever selected, where its Cabrillo file starts ('CL-010-21').
                   The shack log owns it and keeps it from one run to the next with its
                   records. */
        }
        attribute autoOnAtStations : Boolean[0..6] {
            doc /* Whether Auto is on, of each station ('CL-010-18'). The stations own it; the
                   shack binds the shack log to it. */
        }
        attribute udpConditions : UDPTargetCondition[0..*] {
            doc /* Each UDPTarget whose link cannot be opened or whose last datagram could not be
                   sent ('CL-040-01'); empty while there is none. The shack log owns it; each
                   station's controls show it. */
        }
        attribute lotwUploadDone : Boolean {
            doc /* The upload to LoTW at the shack's end and the change that follows it have ended,
                   or, where there is no upload, the upload would have begun ('CL-010-33'); false
                   until then. The shack log owns it; the shack waits for it at its end. */
        }
        attribute lotwUploadFailure : LoTWUploadFailure[0..1] {
            doc /* Why the last upload to LoTW failed, as the log file keeps it; absent while none
                   failed since the last one taken ('CL-010-33'). The shack log owns it and keeps
                   it from one run to the next with its records; the ShackUI shows it. */
        }
        attribute logLimits : LogLimits;
        bind logFilePort.lotwUploadFailure = lotwUploadFailure;
        bind logFilePort.logFileRead = logFileRead;
        bind logFilePort.notLoggedQSOs = notLoggedQSOs;
        bind workedBeforePort.records = records;
        bind completedQSOPort.nextContestSerial = nextContestSerial;
        bind logAgainPort.udpConditions = udpConditions;
    }

    enum def LogFileRead {
        doc /* How the read of the log file at the shack's start ended ('CL-010-23'). */
        enum recordsRead;
        enum noLogFile {
            doc /* The PC's operating system answers that the file or its directory does not
                   exist; the shack log starts empty. */
        }
        enum readError {
            doc /* The read failed in any other way, a directory that stands there but cannot be
                   read among them, or the file is not as the shack log keeps it. */
        }
    }

    attribute def LogFile {
        doc /* The shack log's file in the settings' runDirectory ('CL-010-23'). */
        attribute fileName : String = "wsjt-rust-shacklog.adi";
    }

    port def WorkedBeforePort {
        doc /* Written from the shack log's side: its records go out. Ranking uses the
               conjugate. */
        out attribute records : ShackLogRecord[0..*] ordered;
    }

    attribute def ShackLogRecord {
        doc /* One QSO of the shack log, as its ADIF fields in the order the shack log writes
               them, each named as ADIF names it and absent while the record has none, and last
               its further fields. A record of a CompletedQSO has the fields the QSO gave
               ('CL-010-04') and no further field; one of a log import keeps what its file says
               ('CL-010-18'). */
        @FollowsSource {
            reference = "ADIF 3.1.8: the QSO fields of these names; WSJT-X at the behaviour "
                + "baseline: AdifQso::to_adif (logbook/AdifQso.cpp), the field set and its order";
        }
        @DiffersFromSource {
            what = "WSJT-X writes no QSL field and no field of its own; the record adds "
                + "'lotw_qsl_sent' and 'lotw_qslsdate', by which the shack log uploads each record "
                + "to LoTW once ('CL-010-33'), 'lotw_qsl_rcvd' to 'eqsl_qslsdate' and the further "
                + "fields, which a log import brings, and 'app_wsjtrust_contact_id', the QSO's "
                + "identity, of which the shack log has one record each ('CL-010-23').";
        }
        attribute call : String;
        attribute gridsquare : String[0..1];
        attribute mode : String;
        attribute submode : String[0..1];
        attribute 'rst_sent' : String[0..1];
        attribute 'rst_rcvd' : String[0..1];
        attribute 'qso_date' : String;
        attribute 'time_on' : String;
        attribute 'qso_date_off' : String[0..1];
        attribute 'time_off' : String[0..1];
        attribute band : String[0..1];
        attribute freq : String[0..1];
        attribute 'station_callsign' : String[0..1];
        attribute 'my_gridsquare' : String[0..1];
        attribute 'tx_pwr' : String[0..1];
        attribute 'comment' : String[0..1];
        attribute name : String[0..1];
        attribute operator : String[0..1];
        attribute 'prop_mode' : String[0..1];
        attribute 'sat_name' : String[0..1];
        attribute 'sat_mode' : String[0..1];
        attribute 'freq_rx' : String[0..1];
        attribute stx : String[0..1];
        attribute 'stx_string' : String[0..1];
        attribute srx : String[0..1];
        attribute 'contest_id' : String[0..1];
        attribute 'srx_string' : String[0..1];
        attribute 'class' : String[0..1];
        attribute 'arrl_sect' : String[0..1];
        attribute 'state' : String[0..1];
        attribute 'lotw_qsl_sent' : String {
            doc /* A value of the ADIF enumeration QSL Sent, in either case: Y once the record is
                   uploaded to LoTW, N while it is not yet sent, which the shack log writes into
                   each record it keeps of a CompletedQSO ('CL-010-33'). */
        }
        attribute 'lotw_qslsdate' : String[0..1] {
            doc /* The day the record was uploaded to LoTW, YYYYMMDD. */
        }
        attribute 'lotw_qsl_rcvd' : String[0..1] {
            doc /* This, 'qsl_rcvd' and 'eqsl_qsl_rcvd': a value of the ADIF enumeration QSL
                   Rcvd, in either case; a record is confirmed when one of them is Y or V. */
        }
        attribute 'lotw_qslrdate' : String[0..1];
        attribute 'qsl_rcvd' : String[0..1];
        attribute qslrdate : String[0..1];
        attribute 'qsl_rcvd_via' : String[0..1] {
            doc /* A value of the ADIF enumeration QSL Via. */
        }
        attribute 'eqsl_qsl_rcvd' : String[0..1];
        attribute 'eqsl_qslrdate' : String[0..1];
        attribute 'qsl_sent' : String[0..1] {
            doc /* This and 'eqsl_qsl_sent': a value of the ADIF enumeration QSL Sent, in either
                   case. */
        }
        attribute qslsdate : String[0..1];
        attribute 'qsl_sent_via' : String[0..1] {
            doc /* A value of the ADIF enumeration QSL Via. */
        }
        attribute 'eqsl_qsl_sent' : String[0..1];
        attribute 'eqsl_qslsdate' : String[0..1];
        attribute 'app_wsjtrust_contact_id' : String {
            doc /* The QSO's identity: a UUID in lower case. */
        }
        attribute furtherFields : FurtherField[0..*] ordered {
            doc /* The fields of its file that ShackLogRecord does not name, in the order of the
                   file, each name at most once. */
        }
    }

    attribute def FurtherField {
        doc /* A field a log import brought that ShackLogRecord does not name. It has no meaning for
               the shack, which only keeps it and gives it out in an export. */
        attribute name : String {
            doc /* In lower case (A to Z). */
        }
        attribute value : String;
    }

    attribute def LogLimits {
        doc /* The limits of the shack log. */
        attribute fileWaitSeconds : Integer = 5 {
            doc /* The longest wait for a file another program has locked ('CL-010-23'). */
        }
        attribute fieldCharactersMax : Integer = 1024 {
            doc /* The longest qsoComment of the settings ('CL-005-02'), in characters: one at the
                   limit is taken, one over is not. It bounds nothing else. */
        }
        attribute importValueCharactersMax : Integer = 65536 {
            doc /* The longest value of a field in a log import, in characters: a value at the limit
                   is taken, one over is not. */
        }
        attribute fieldNameCharactersMax : Integer = 64 {
            doc /* The longest name of a field in a log import, in characters: a name at the limit
                   is taken, one over is not. */
        }
        attribute undisturbedRecords : Integer = 50000 {
            doc /* The records of a log import, and of a shack log at a later change, up to which no
                   station's receiving suffers ('FR-034'). */
        }
        attribute consolidationSeconds : Integer = 120 {
            doc /* The longest time between the starts of two records that count as one QSO in a
                   log import. */
        }
        attribute lotwUploadMaxSeconds : Integer = 45 {
            doc /* How long TQSL's process of an upload to LoTW may run from its start. */
        }
    }

    attribute def LoTWUploadFailure {
        doc /* Why an upload to LoTW failed, and how many records it left not yet sent. */
        attribute cause : LoTWUploadCause;
        attribute exitCode : Integer[0..1] {
            doc /* TQSL's exit code; present only for tqslFailed. */
        }
        attribute notSent : Integer;
        assert constraint codeWithFailure {
            (cause == LoTWUploadCause::tqslFailed) == (size(exitCode) == 1)
        }
    }

    enum def LoTWUploadCause {
        doc /* fileNotWritten: the ADIF file for TQSL could not be written. tqslNotFound: TQSL
               could not be started. tqslFailed: TQSL ended with an exit code other than 0, 8 and
               9, also for a missing callsign certificate. timeLimit: TQSL had not ended within
               LogLimits::lotwUploadMaxSeconds. */
        enum fileNotWritten;
        enum tqslNotFound;
        enum tqslFailed;
        enum timeLimit;
    }

    attribute def LogQSO {
        doc /* A CompletedQSO as the controls and the ShackUI name it, logged or not. */
        attribute contactId : String {
            doc /* Its 'app_wsjtrust_contact_id'. */
        }
        attribute stationLetter : String {
            doc /* The letter of the station whose QSO handed it. */
        }
        attribute call : String;
        attribute qsoDate : String {
            doc /* Its 'qso_date'. */
        }
        attribute timeOn : String {
            doc /* Its 'time_on'. */
        }
    }

    item def QSOKept {
        doc /* One record of a CompletedQSO kept in the shack log. */
        attribute qso : LogQSO;
    }

    attribute def ContestSelection {
        doc /* One contest by its id, the 'contest_id' its QSOs are logged with, and the moment
               its Cabrillo file starts, written YYYY-MM-DDTHH:MM:SSZ. */
        attribute contestId : String;
        attribute loggedContestId : String;
        attribute selectedAt : String;
    }

    attribute def StationLastQSO {
        doc /* The last record a station's QSO handed and the shack log kept in this run. */
        attribute stationLetter : String;
        attribute contactId : String;
    }

    port def ExternalLogPort {
        doc /* Written from the shack log's side: each completed QSO, each DX call, each decoded
               message of a station, each clearing of a station's decoded messages and the status
               of each station go out, the header schema of what arrives from the external log
               comes in. The external log uses the conjugate. */
        out item completedQSO : CompletedQSO;
        out item dxCallGiven : DXCallGiven;
        out item stationDecode : StationDecode;
        out item decodesCleared : DecodesCleared;
        out attribute stationStatus : StationStatus[1..6];
        in attribute headerSchema : Integer {
            doc /* The schema of the WSJT-X UDP protocol the datagrams from the external log name
                   ('CL-040-01'). */
        }
    }

    port def DXCallPort {
        doc /* Written from Band Activity's side: the DX call of a click goes out. The shack log
               uses the conjugate. */
        out item dxCallGiven : DXCallGiven;
    }

    item def DXCallGiven {
        doc /* The callsign of a row the operator clicked in a station's Band Activity, with the
               station's letter. */
        attribute stationLetter : String;
        attribute callsign : String;
    }

    port def LogAgainPort {
        doc /* Written from the shack log's side: Log again comes in; the answer to it, each record
               kept and the troubles of the UDPTargets go out. The answer names, by its ref item,
               the request it answers. The controls use the conjugate. */
        in item logAgain : LogAgain;
        out item logAgainAnswer : LogAgainAnswer;
        out item qsoKept : QSOKept;
        out attribute udpConditions : UDPTargetCondition[0..*];
    }

    attribute def UDPTargetCondition {
        doc /* A UDPTarget whose link has a trouble, by its address and port, and the trouble. */
        attribute address : String;
        attribute 'port' : Integer;
        attribute condition : UDPCondition;
    }

    enum def UDPCondition {
        doc /* The trouble of a UDPTarget's link ('CL-040-01'). */
        enum socketUnavailable {
            doc /* Its link cannot be opened. */
        }
        enum sendFailed {
            doc /* Its last datagram could not be sent. */
        }
    }

    connection def ExternalLogLink :> UDP {
        doc /* The stations' QSOs, status, DX calls, decoded messages and their clearing from the
               shack log to the external log, each station as one instance of the WSJT-X UDP
               protocol, carried by UDP to each UDPTarget in the messages of that protocol; the
               header schema of what arrives from it comes back. */
        end shackLog : ExternalLogPort :>> shackSide;
        end externalLog : ~ExternalLogPort :>> farSide;
        attribute protocolValues : ProtocolValues;
        attribute loggedFields : LoggedFields;
    }

    attribute def ProtocolValues {
        doc /* The values of the WSJT-X UDP protocol that its source states only in its code. */
        attribute firstSchema : Integer = 2;
        attribute schemaMax : Integer = 3;
        attribute pulseSeconds : Integer = 15;
        attribute instanceName : String = "wsjt-rust" {
            doc /* The program name. */
        }
        attribute udpTargetsMax : Integer = 16;
        attribute decodeHoldShare : Real = 0.6 {
            doc /* The share of a period after a station's band change in which its decoded
                   messages are not sent ('CL-040-04'). */
        }
    }

    attribute def LoggedFields {
        doc /* What QSO Logged and Logged ADIF carry, both from one record.
               Date & Time On: qso_date and time_on in UTC. Date & Time Off: qso_date_off and
               time_off, else the start. DX call, DX grid, Report sent, Report received, Tx
               power, Comments, My call, My grid: call, gridsquare, rst_sent, rst_rcvd, tx_pwr,
               comment, station_callsign, my_gridsquare. Tx frequency (Hz): freq in Hz, digits
               after the sixth decimal left out, 0 without it. Mode: the ADIF mode of the record.
               Exchange sent and received: stx_string and srx_string. Name, Operator call, ADIF
               Propagation mode: name, operator, prop_mode. Then Satellite, Satellite mode and Rx
               frequency: sat_name, sat_mode, freq_rx. An absent field is empty.
               Logged ADIF: a line feed, "<adif_ver:5>3.1.8", a line feed,
               "<programid:8>WSJTRUST", a line feed, "<EOH>", a line feed, the record's fields as
               the shack log writes them but 'lotw_qsl_sent' and 'lotw_qslsdate', then " <EOR>".
               */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp acceptQSO, "
                + "Network/MessageClient.cpp qso_logged and logged_ADIF";
        }
    }

    connection def LoTWUploadLink :> TQSL {
        doc /* The shack log's records not yet sent to LoTW, as one ADIF file, carried by TQSL:
               the shack log runs it as
               tqsl -d -u -a compliant -x -l "<lotwStationLocation>" <file>
               (-d no dialog of the date range, -u upload after signing, -a compliant no
               duplicate signed, -x batch mode: no dialog, its messages to stderr, its result as
               its exit code); TQSL signs with the callsign certificate of the station location
               and uploads over HTTPS. */
        end shackLog : LoTWUploadPort :>> shackSide;
        end lotw : ~LoTWUploadPort :>> farSide;
    }

    port def LoTWUploadPort {
        doc /* Written from the shack log's side: the records not yet sent go out as one ADIF
               file. LoTW uses the conjugate. */
        out item lotwUploadFile : LoTWUploadFile;
    }

    item def LoTWUploadFile {
        doc /* The records not yet sent to LoTW, in the order of the shack log, as one ADIF file
               with the fields 'CL-010-33' names. */
        attribute text : String;
    }

    item def LogAgain {
        doc /* The operator's Log again in a station's controls. */
        attribute stationLetter : String;
    }

    item def LogAgainAnswer {
        doc /* The answer to a Log again: given true when the station's last QSO went to the
               external log again, false while that station has none kept in this run. */
        ref item logAgain : LogAgain;
        attribute given : Boolean;
    }

    port def LogFilePort {
        doc /* Written from the shack log's side: a request for a Cabrillo file or an ADIF file,
               and a log import, come in; the file, the result or a refusal goes out, and so do how
               the read of the log file at the shack's start ended, the QSOs not logged and why the
               last upload to LoTW failed. Each answer names, by its ref item, the request it
               answers. The ShackUI uses the conjugate. */
        out attribute lotwUploadFailure : LoTWUploadFailure[0..1];
        out attribute logFileRead : LogFileRead[0..1];
        out attribute notLoggedQSOs : LogQSO[0..*] ordered;
        in item exportCabrillo : ExportCabrillo;
        out item cabrilloFile : CabrilloFile;
        out item cabrilloRefused : CabrilloRefused;
        in item exportLog : ExportLog;
        out item adifFile : ADIFFile;
        in item logImport : LogImport;
        out item importResult : ImportResult;
        out item importRefused : ImportRefused;
    }

    item def ExportCabrillo {
        doc /* Give the QSOs of this contest since its latest selection as a Cabrillo file. */
        attribute contestId : String;
    }

    item def CabrilloFile {
        doc /* The answer to an ExportCabrillo: the text of the file. */
        ref item exportCabrillo : ExportCabrillo;
        attribute text : String;
    }

    item def CabrilloRefused {
        doc /* An ExportCabrillo refused: its contest was never selected. */
        ref item exportCabrillo : ExportCabrillo;
    }

    item def ExportLog {
        doc /* Give every record of the shack log as an ADIF file ('CL-010-23'). */
    }

    item def ADIFFile {
        doc /* The answer to an ExportLog: the text of the file. */
        ref item exportLog : ExportLog;
        attribute text : String;
    }

    attribute def FileBytes {
        doc /* The bytes of a file, any values, with no text encoding. */
    }

    item def LogImport {
        doc /* Take the QSOs of another log program's ADIF file into the shack log
               ('CL-010-18'). */
        attribute file : FileBytes;
    }

    item def ImportResult {
        doc /* The answer to a LogImport taken. */
        ref item logImport : LogImport;
        attribute added : Integer {
            doc /* The records added. */
        }
        attribute present : Integer {
            doc /* The file's records that were present already. */
        }
        attribute confirmed : Integer {
            doc /* The file's present records that gave the record there a confirmation it did
                   not have; two that give one record a confirmation count two. A mark that a QSL
                   was sent counts nothing here. */
        }
        attribute recordsLeftOut : Integer {
            doc /* The entries of leftOut for a whole record. */
        }
        attribute valuesLeftOut : Integer {
            doc /* The entries of leftOut for one value. */
        }
        attribute leftOut : LeftOutEntry[0..*] ordered {
            doc /* What was left out, in the order of the file. */
        }
    }

    attribute def LeftOutEntry {
        doc /* A record or a value of its file that a log import left out ('CL-010-18'). */
        attribute recordNumber : Integer {
            doc /* The number of the record in the file, counted from 1. */
        }
        attribute extent : LeftOutExtent;
        attribute call : String[0..1] {
            doc /* The value taken of the record's call; without one the first value the file gives
                   of it, faulty, and where no count applies to that value or its tag is malformed,
                   the text after its tag up to the next tag or the end of the file. At most its
                   first 32 characters; absent when the file gives none. */
        }
        attribute qsoDate : String[0..1] {
            doc /* The record's 'qso_date', chosen and cut as call is. */
        }
        attribute field : String {
            doc /* The name of the field as the file writes it, at most its first 64 characters; for
                   missingRequiredField as ShackLogRecord names it. */
        }
        attribute reason : ADIFaultKind;
    }

    enum def LeftOutExtent {
        doc /* How much of a file a LeftOutEntry says was left out. */
        enum wholeRecord;
        enum oneValue;
    }

    item def ImportRefused {
        doc /* A LogImport refused whole; it changed nothing. */
        ref item logImport : LogImport;
        attribute reason : ImportRefusalReason {
            doc /* The first reason that applies, in the order of 'CL-010-18'. */
        }
    }

    enum def ImportRefusalReason {
        doc /* Why a LogImport was refused ('CL-010-18'). */
        enum shackClosing { doc /* It came after ShackEnds. */ }
        enum autoOn { doc /* Auto is on at a station ('CL-119-09'). */ }
        enum notADIF { doc /* Its file has neither an <eoh> nor an <eor>. */ }
        enum cutOff { doc /* Its file ends inside a record or a tag. */ }
        enum writeError { doc /* Its change met a write error ('CL-010-23'). */ }
    }

    enum def ADIFaultKind {
        doc /* Why a log import left out a value or a record of its file ('CL-010-18'). */
        enum malformed { doc /* The value's tag has ":" but is no field's tag. */ }
        enum lengthMismatch { doc /* The length of the value's tag fits by no count. */ }
        enum fieldTooLong {
            doc /* The value or the name of the field is over its limit of LogLimits. */
        }
        enum unsupportedCharacter {
            doc /* The value has a control character its field does not take. */
        }
        enum invalidValue { doc /* The value is outside the limits for a file. */ }
        enum missingRequiredField {
            doc /* The record has no value of call, 'qso_date', 'time_on' or mode. */
        }
        enum repeatedField { doc /* A value of the field was taken before in the record. */ }
    }
}
