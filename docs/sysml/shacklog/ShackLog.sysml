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
                + "crates/shacklog/src/import.rs; crates/shacklog/src/import_read.rs; "
                + "crates/shacklog/src/import_text.rs; crates/shacklog/src/import_value.rs; "
                + "crates/shacklog/src/kept.rs; "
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
            doc /* The upload to LoTW at the shack's end and its last change have ended, or, where
                   there is no upload, the upload would have begun ('CL-010-33'); false until then.
                   The shack log owns it; the shack waits for it at its end. */
        }
        attribute lotwUploadFailure : LoTWUploadFailure[0..1] {
            doc /* Why the last upload to LoTW failed, as the log file keeps it; absent when
                   'CL-010-33' says so. The shack log owns it and keeps it from one run to the next
                   with its records; the ShackUI shows it. */
        }
        attribute lotwNotSignedIds : String[0..*] {
            doc /* The 'app_wsjtrust_contact_id' of each record with the mark not signed: TQSL left
                   it out when it was last to sign it ('CL-010-33'). The shack log owns it and keeps
                   it from one run to the next with its records. It is no field of a record, so no
                   export, no datagram to an external log and no CabrilloFile has it, and a log
                   import neither reads nor changes it. */
        }
        attribute lotwNotSigned : LoTWNotSigned {
            doc /* The records not yet sent to LoTW with the mark not signed (lotwNotSignedIds), as
                   the ShackUI shows them. The shack log owns it. */
        }
        attribute logLimits : LogLimits;
        bind logFilePort.lotwNotSigned = lotwNotSigned;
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
        doc /* The shack log's file in the settings' runDirectory ('CL-010-23').
               The present form number is 3. It stands in the file's header as the field
               'app_wsjtrust_form_number'; an export carries none. Form 2 is the present form
               without lotwNotSignedIds, and its lotwUploadFailure can have one cause more,
               tqslSkippedQSOs; form 1 is form 2 without the form number. A copy of a file of an
               earlier form ('CL-010-39') is named as SettingsFiles names one
               (wsjt-rust-shacklog.form-1-1.adi). */
        attribute fileName : String = "wsjt-rust-shacklog.adi";
    }

    port def WorkedBeforePort {
        doc /* Written from the shack log's side: its records go out. Ranking uses the
               conjugate. */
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
                + "to LoTW until LoTW has taken or confirmed it ('CL-010-33'), 'lotw_qsl_rcvd' to "
                + "'eqsl_qslrdate', which a log import brings, and 'app_wsjtrust_contact_id', the "
                + "QSO's identity, of which the shack log has one record each ('CL-010-23').";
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
            doc /* A value of the ADIF enumeration QSL Sent, in either case: Y once a part of an
                   upload to LoTW with the record is taken, N until then, which the shack log
                   writes into each record it keeps of a CompletedQSO ('CL-010-33'). */
        }
        attribute 'lotw_qslsdate' : String[0..1] {
            doc /* The day LoTW took the record in an upload, YYYYMMDD. */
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
        attribute 'app_wsjtrust_contact_id' : String {
            doc /* The QSO's identity: a UUID in lower case. */
        }
    }

    attribute def LogLimits {
        doc /* The limits of the shack log. */
        attribute fileWaitSeconds : Integer = 5 {
            doc /* The longest wait for a file another program has locked ('CL-010-23'). */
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
            doc /* How long all runs of TQSL of one upload to LoTW may take together, from the start
                   of the first. */
        }
        attribute lotwFirstPartQSOsMax : Integer = 100 {
            doc /* The most records of the first part of an upload to LoTW: few, so that a slow PC
                   or connection still sends some at each end of the shack. */
        }
        attribute lotwPartQSOsMax : Integer = 1000 {
            doc /* The most records of every further part of an upload to LoTW. */
        }
        attribute lotwNotSignedShownMax : Integer = 100 {
            doc /* The most records LoTWNotSigned names, so that a large log passes the operator
                   link's slow connection. */
        }
    }

    attribute def LoTWNotSigned {
        doc /* The records not yet sent to LoTW with the mark not signed ('CL-010-33'). */
        attribute count : Integer {
            doc /* The number of them all; 0 while there is none and until the log file is read. */
        }
        attribute qsos : LoTWNotSignedQSO[0..*] ordered {
            doc /* The first LogLimits::lotwNotSignedShownMax of them, the latest start first as
                   an upload orders them. */
        }
    }

    attribute def LoTWNotSignedQSO {
        doc /* One record TQSL could not sign, as the ShackUI names it. */
        attribute call : String;
        attribute qsoDate : String {
            doc /* Its 'qso_date'. */
        }
        attribute timeOn : String {
            doc /* Its 'time_on'. */
        }
        attribute band : String[0..1] {
            doc /* Its band; absent when the record has none. */
        }
        attribute mode : String {
            doc /* The ADIF mode of the record ('CL-010-04'). */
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
        doc /* fileNotWritten: an ADIF file for TQSL could not be written. tqslNotFound: TQSL
               could not be started. tqslFailed: a run of TQSL ended with an exit code that does
               not end it well, in the second run of a part every one other than 0, so 8 and 9 too;
               also for a missing callsign certificate. signedFileUnreadable: TQSL signed, and its
               signed file is not readable ('CL-010-33'). timeLimit: the runs of TQSL had not ended
               within LogLimits::lotwUploadMaxSeconds. */
        enum fileNotWritten;
        enum tqslNotFound;
        enum tqslFailed;
        enum signedFileUnreadable;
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
        doc /* The shack log's records not yet sent to LoTW, in parts, carried by TQSL. For each
               part the shack log runs it twice ('CL-010-33'), each time with an ADIF file
               (LoTWUploadFile). The first run signs and uploads nothing:
               tqsl -d -a all -x -l "<lotwStationLocation>" -o <signed file> <file>
               The second signs the records the first has signed, and uploads them over HTTPS:
               tqsl -d -u -a all -x -l "<lotwStationLocation>" <file>
               (-d no dialog of the date range, -a all: a QSO TQSL signed before is signed again,
               since LoTW may never have received it, -x batch mode: no dialog, its messages to
               stderr, its result as its exit code, -o the signed file, -u upload after signing).
               The signed file has exactly the path of <file> with the extension .tq8, and no file
               stands there before the run: up to 2.8.1 TQSL ignores -o and writes there, and no
               TQSL empties a file that stands there.
               TQSL signs with the callsign certificate of the station location. */
        end shackLog : LoTWUploadPort :>> shackSide;
        end lotw : ~LoTWUploadPort :>> farSide;
    }

    port def LoTWUploadPort {
        doc /* Written from the shack log's side: the records not yet sent go out, each part as up
               to two ADIF files, one for each run of TQSL. LoTW uses the conjugate. */
        out item lotwUploadFile : LoTWUploadFile;
    }

    item def LoTWUploadFile {
        doc /* The records of one run of TQSL, in the order of their part ('CL-010-33'), as an ADIF
               file with the header and the form of an export ('CL-010-23'), but each record only
               with its call, band, mode, submode, freq, 'freq_rx', 'prop_mode', 'sat_name',
               'qso_date', 'time_on', 'station_callsign' and 'my_gridsquare', in the order of
               ShackLogRecord and each only with a value, and with each length counting the bytes
               of its value, as TQSL reads it. */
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
               the read of the log file at the shack's start ended, the QSOs not logged, why the
               last upload to LoTW failed and the QSOs TQSL cannot sign. Each answer names, by its
               ref item, the request it answers. The ShackUI uses the conjugate. */
        out attribute lotwUploadFailure : LoTWUploadFailure[0..1];
        out attribute lotwNotSigned : LoTWNotSigned;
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
                   not have; two that give one record a confirmation count two. */
        }
        attribute valuesCorrected : Integer {
            doc /* The entries of faults with a takenValue. */
        }
        attribute valuesLeftOut : Integer {
            doc /* The entries of faults without a takenValue. */
        }
        attribute faults : ADIFault[0..*] ordered {
            doc /* What was corrected or left out, in the order of the file. */
        }
    }

    item def ImportRefused {
        doc /* A LogImport refused whole; it changed nothing. */
        ref item logImport : LogImport;
        attribute reason : ImportRefusalReason {
            doc /* The first reason that applies, in the order of 'CL-010-18'. */
        }
        attribute fault : ADIFault[0..1] {
            doc /* The fault for which a QSO of its file cannot be read; absent for any other
                   reason. */
        }
        assert constraint oneCause {
            (reason == ImportRefusalReason::qsoUnreadable) == (size(fault) == 1)
        }
    }

    enum def ImportRefusalReason {
        doc /* Why a LogImport was refused ('CL-010-18'). */
        enum shackClosing { doc /* It came after ShackEnds. */ }
        enum autoOn { doc /* Auto is on at a station ('CL-119-09'). */ }
        enum notADIF { doc /* Its file has neither an "<eoh>" nor an "<eor>". */ }
        enum cutOff { doc /* Its file has a QSO or a tag without its end. */ }
        enum qsoUnreadable { doc /* What defines a QSO of its file cannot be read. */ }
        enum writeError { doc /* Its change met a write error ('CL-010-23'). */ }
    }

    enum def ADIFaultKind {
        doc /* The kind of a fault of a file of a log import ('CL-010-18'). */
        enum malformed { doc /* The value's tag names its field but is no field's tag. */ }
        enum lengthMismatch { doc /* The length of the value's tag fits by no count. */ }
        enum unsupportedCharacter { doc /* The value has a control character. */ }
        enum fieldTooLong {
            doc /* The value is longer than LogLimits::fieldCharactersMax. */
        }
        enum missingRequiredField {
            doc /* The record has no value of call, 'qso_date', 'time_on' or mode. */
        }
        enum invalidValue { doc /* The value is outside the limits for a file. */ }
        enum repeatedField { doc /* The record has another value of the field. */ }
    }

    attribute def ADIFault {
        doc /* A fault of a file of a log import ('CL-010-18'): one it corrected, one for which it
               left out a value, or the one for which it was refused. */
        attribute code : ADIFaultKind;
        attribute recordIndex : Integer {
            doc /* The number of the record in the file, counted from 1. */
        }
        attribute field : String {
            doc /* The name of the field in lower case, as ShackLogRecord names it. */
        }
        attribute call : String[0..1] {
            doc /* The record's call as read; where it cannot be read, the first value the file
                   gives of it. At most its first 32 characters; absent when the file gives none.
                   */
        }
        attribute qsoDate : String[0..1] {
            doc /* The record's 'qso_date', chosen and cut as call is. */
        }
        attribute takenValue : String[0..1] {
            doc /* The value taken after the correction; absent when the value was left out and in
                   a refusal. */
        }
    }
}
