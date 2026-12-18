package WstxShackLog {
    doc /* The shack log. */
    private import ScalarValues::*;
    private import SequenceFunctions::size;
    private import WstxMarks::*;
    private import WstxQSO::CompletedQSOPort;
    private import WstxQSO::CompletedQSO;
    private import WstxSettings::SettingsPort;
    private import WstxSettings::Contest;
    private import WstxShackTime::ShackTimePort;
    private import WstxCarriers::UDP;
    private import WstxCarriers::TQSL;
    private import WstxBandPicture::StationReportsPort;
    private import WstxBandPicture::StationDecode;
    private import WstxBandPicture::DecodesCleared;
    private import WstxBandPicture::StationStatus;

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
        attribute logReady : Boolean default false {
            doc /* The read at the shack's start has given the records: false from the shack's
                   start until then, true for the rest of the run ('CL-010-23'). The shack log
                   owns it; the shack waits for it at its start. */
        }
        attribute records : ShackLogRecord[0..*] ordered {
            doc /* The records of the shack log, in its order. The shack log owns them. */
        }
        attribute fileUsable : Boolean default true {
            doc /* True from the shack's start until the read at the start fails after its tries
                   or finds the file not as the shack log keeps it; then false for the rest of the
                   run ('CL-010-23'). The shack log owns it; the shack reads it at its start. */
        }
        assert constraint neverReadyAndUnusable { not (logReady and not fileUsable) }
        attribute shackInService : Boolean {
            doc /* The shack owns it and binds the shack log to it ('CL-040-01'). */
        }
        attribute saving : Boolean {
            doc /* A completed QSO handed to the shack log is not yet written or given up. The shack
                   log owns it; the shack waits for it at its end, and each station's controls and
                   the ShackUI show it. */
        }
        attribute blockedQSO : LogQSO[0..1] {
            doc /* The record whose delayed keeping blocks the shack log's store ('CL-010-04');
                   absent while none does. The shack log owns it; every station's controls and the
                   ShackUI show it. */
        }
        attribute givenUpQSOs : LogQSO[0..*] ordered {
            doc /* The records given up in this run that the operator has not closed
                   ('CL-010-04'). The shack log owns them; the controls of each record's station
                   and the ShackUI show them, and the shack waits at its end until there is none. */
        }
        attribute nextContestSerial : Integer {
            doc /* The contest serial the shack transmits next ('CL-085-03'). The shack log owns
                   it; each station's QSO reads it. */
        }
        attribute lastQSOOfStation : StationLastQSO[0..6] {
            doc /* The last record each station's QSO handed in this run and the shack log kept,
                   at most one for a station's letter ('CL-112-05'). The shack log owns it. */
        }
        attribute selectedContests : Contest[0..6] {
            doc /* The contests selected at the stations, in the order of the stations. The
                   stations own them; the shack binds the shack log to them. */
        }
        attribute contestSelectedAt : String[0..6] {
            doc /* The moment each of these contests was selected at its station, in the same
                   order. The stations own them; the shack binds the shack log to them. */
        }
        attribute contestSelections : ContestSelection[0..*] {
            doc /* For each contest ever selected at a station, where its Cabrillo file starts
                   ('CL-010-21'). The shack log owns it and keeps it from one run to the next with
                   its records. */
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
            doc /* Why the last upload to LoTW failed; absent while none failed since the last one
                   taken ('CL-010-33'). The shack log owns it and keeps it from one run to the next
                   with its records; the ShackUI shows it. */
        }
        attribute logLimits : LogLimits;
        bind logFilePort.lotwUploadFailure = lotwUploadFailure;
        bind logFilePort.givenUpQSOs = givenUpQSOs;
        bind logFilePort.saving = saving;
        bind logFilePort.blockedQSO = blockedQSO;
        bind workedBeforePort.logReady = logReady;
        bind workedBeforePort.records = records;
        bind completedQSOPort.nextContestSerial = nextContestSerial;
        bind logAgainPort.logReady = logReady;
        bind logAgainPort.saving = saving;
        bind logAgainPort.blockedQSO = blockedQSO;
        bind logAgainPort.givenUpQSOs = givenUpQSOs;
        bind logAgainPort.udpConditions = udpConditions;
    }

    port def WorkedBeforePort {
        doc /* Written from the shack log's side: whether it is ready and its records go out.
               Ranking uses the conjugate. */
        out attribute logReady : Boolean;
        out attribute records : ShackLogRecord[0..*] ordered;
    }

    attribute def ShackLogRecord {
        doc /* One QSO of the shack log, as its ADIF fields in the order the shack log writes
               them, each named as ADIF names it and absent while the record has none. A record
               of a CompletedQSO has the fields the QSO gave ('CL-010-04'); one of a log import
               keeps what its file says ('CL-010-18'). */
        @FollowsSource {
            reference = "ADIF 3.1.8: the QSO fields of these names; WSJT-X at the behaviour "
                + "baseline: AdifQso::to_adif (logbook/AdifQso.cpp), the field set and its order";
        }
        @DiffersFromSource {
            what = "WSJT-X writes no QSL field and no field of its own; the record adds "
                + "'lotw_qsl_sent' and 'lotw_qslsdate', by which the shack log uploads each record "
                + "to LoTW once ('CL-010-33'), 'lotw_qsl_rcvd' to 'eqsl_qslrdate', which a log "
                + "import brings, and 'app_wstxrust_contact_id', the QSO's identity, of which the "
                + "shack log has one record each ('CL-010-23').";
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
        attribute 'app_wstxrust_contact_id' : String {
            doc /* The QSO's identity: a UUID in lower case. */
        }
    }

    attribute def LogLimits {
        doc /* The limits of the shack log. */
        attribute retrySeconds : Integer = 30 {
            doc /* The time of the tries of 'CL-010-23', from the first refusal. */
        }
        attribute fieldCharactersMax : Integer = 1024 {
            doc /* The longest value of a field: a value at the limit is taken, one over is not.
                   */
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
        doc /* A record of a CompletedQSO, as the controls name it. */
        attribute contactId : String {
            doc /* Its 'app_wstxrust_contact_id'. */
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

    item def CloseNotLogged {
        doc /* The operator closes the Not logged line of a record given up. */
        attribute contactId : String {
            doc /* Its 'app_wstxrust_contact_id'. */
        }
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
        doc /* Written from Band Activity's side: the DX call of a single click goes out. The
               shack log uses the conjugate. */
        out item dxCallGiven : DXCallGiven;
    }

    item def DXCallGiven {
        doc /* The callsign of a row the operator single-clicked in a station's Band Activity,
               with the station's letter. */
        attribute stationLetter : String;
        attribute callsign : String;
    }

    port def LogAgainPort {
        doc /* Written from the shack log's side: Log again and the operator's close of a record
               given up come in; the answer to Log again, each record kept, whether the shack log
               is ready, whether it is still saving, the record that blocks its store, the records
               given up and the troubles of the UDPTargets go out. Each answer names, by its ref
               item, the request it answers. The controls use the conjugate. */
        in item logAgain : LogAgain;
        out item logAgainAnswer : LogAgainAnswer;
        out item qsoKept : QSOKept;
        in item closeNotLogged : CloseNotLogged;
        out attribute logReady : Boolean;
        out attribute saving : Boolean;
        out attribute blockedQSO : LogQSO[0..1];
        out attribute givenUpQSOs : LogQSO[0..*] ordered;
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
        attribute instanceName : String = "WSTX-Rust";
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
               "<programid:8>WSTXRUST", a line feed, "<EOH>", a line feed, the record's fields as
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
               as an export writes them ('CL-010-33'). */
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
               and a log import, come in; the file, the result, a refusal or a failure goes out,
               and why the last upload to LoTW failed; whether the shack log is still saving, the
               record that blocks its store and the records given up go out, and the operator's
               close of one given up comes in. Each answer names, by its ref item, the request it
               answers. The ShackUI uses the conjugate. */
        out attribute lotwUploadFailure : LoTWUploadFailure[0..1];
        out attribute saving : Boolean;
        out attribute blockedQSO : LogQSO[0..1];
        out attribute givenUpQSOs : LogQSO[0..*] ordered;
        in item closeNotLogged : CloseNotLogged;
        in item exportCabrillo : ExportCabrillo;
        out item cabrilloFile : CabrilloFile;
        out item cabrilloRefused : CabrilloRefused;
        in item exportLog : ExportLog;
        out item adifFile : ADIFFile;
        in item logImport : LogImport;
        out item importResult : ImportResult;
        out item importRefused : ImportRefused;
        out item logFailed : LogFailed;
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
        doc /* An ExportCabrillo refused, with its reason. */
        ref item exportCabrillo : ExportCabrillo;
        attribute refusalReason : CabrilloRefusalReason;
    }

    enum def CabrilloRefusalReason {
        doc /* The shack log not ready; the contest never selected at a station. */
        enum logNotReady;
        enum contestNeverSelected;
    }

    abstract item def LogFileRequest {
        doc /* A request of the shack log's file, which its store serves: an ExportLog or a
               LogImport. */
    }

    item def ExportLog :> LogFileRequest {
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

    item def LogImport :> LogFileRequest {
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
                   not have; two that give one record a confirmation count two. */
        }
    }

    item def ImportRefused {
        doc /* A LogImport refused whole; it changed nothing. */
        ref item logImport : LogImport;
        attribute reason : ImportRefusalReason {
            doc /* The first reason that applies, in the order of 'CL-010-18'. */
        }
        attribute fault : ADIFault[0..1] {
            doc /* The fault of its file; absent for any other reason. */
        }
        assert constraint oneCause {
            (reason == ImportRefusalReason::fileFault) == (size(fault) == 1)
        }
    }

    enum def ImportRefusalReason {
        doc /* Why a LogImport was refused ('CL-010-18'). */
        enum shackClosing { doc /* It came after ShackEnds. */ }
        enum autoOn { doc /* Auto is on at a station ('CL-119-09'). */ }
        enum fileFault { doc /* Its file has a fault. */ }
    }

    item def LogFailed {
        doc /* The answer to the ExportLog or the LogImport it names, which the shack log could
               not carry out ('CL-010-23'); it changed nothing. */
        ref item request : LogFileRequest;
    }

    enum def ADIFaultKind {
        doc /* The kind of a fault of a file of a log import ('CL-010-18'). */
        enum malformed;
        enum lengthMismatch;
        enum unsupportedCharacter;
        enum fieldTooLong;
        enum missingRequiredField;
        enum invalidValue;
    }

    attribute def ADIFault {
        doc /* The fault for which a log import is refused whole. */
        attribute code : ADIFaultKind;
        attribute recordIndex : Integer[0..1] {
            doc /* The place at which it was found: 0 for the header, a missing <eoh> among them;
                   the records counted from 1 in the order of the file; a missing <eor> at the
                   record that lacks it; a fault after the <eoh> or after the <eor> of a record,
                   before the next tag, at the number the next record would have, also after the
                   last; absent for bytes that are not UTF-8. */
        }
        attribute field : String[0..1] {
            doc /* The name of the field in lower case, present only for a fault of one field: a
                   fault of its value (lengthMismatch for text after it, fieldTooLong,
                   unsupportedCharacter, invalidValue), its length beyond the end of the file
                   (lengthMismatch), the field twice (malformed), and the missing field
                   (missingRequiredField). Absent for every other fault: bytes that are not
                   UTF-8, a control character outside a value, a broken tag, a field name longer
                   than the shack log takes, a missing <eoh> or <eor>, an <eoh> after the header,
                   an <eor> without a field before it, text other than white space after an <eoh>
                   or an <eor>. */
        }
    }
}
