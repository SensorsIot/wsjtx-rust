package WstxShackLog {
    doc /* The shack log. */
    private import ScalarValues::*;
    private import SequenceFunctions::size;
    private import WstxMarks::*;
    private import WstxQSO::CompletedQSOPort;
    private import WstxQSO::CompletedQSO;
    private import WstxSettings::SettingsPort;
    private import WstxSettings::LoTWPasswordPort;
    private import WstxShackTime::ShackTimePort;
    private import WstxCarriers::UDP;
    private import WstxCarriers::HTTP;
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
        port lotwQueryPort : LoTWQueryPort;
        port lotwPasswordPort : ~LoTWPasswordPort;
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
            doc /* The query of LoTW, the upload to it and the change that follows them at the
                   shack's end have ended, or none of them was due ('CL-010-33'); false until then.
                   The shack log owns it; the shack waits for it at its end. */
        }
        attribute lotwUploadFailure : LoTWUploadFailure[0..1] {
            doc /* Why the last upload to LoTW that failed did so, as the log file keeps it; absent
                   once no record is left not yet sent ('CL-010-33'). The shack log owns it and
                   keeps it from one run to the next with its records; the ShackUI shows it. */
        }
        attribute lotwQueryFailure : LoTWQueryFailure[0..1] {
            doc /* Why the last query of LoTW failed, as the log file keeps it; absent while none
                   failed since the last one that succeeded ('CL-010-36'). The shack log owns it
                   and keeps it from one run to the next with its records; the ShackUI shows it. */
        }
        attribute lotwHeld : String[0..*] {
            doc /* The 'app_wstxrust_contact_id' of each record not yet sent that was in the file
                   of an upload TQSL ended with exit code 8 or 9, since the last query of LoTW that
                   succeeded ('CL-010-33'). The shack log owns it and keeps it from one run to the
                   next with its records. */
        }
        attribute lotwNotSent : LoTWNotSentQSO[0..*] ordered {
            doc /* The first LogLimits::lotwNotSentShownMax records not yet sent to LoTW, in the
                   order of the shack log; empty while lotwUploadFailure is absent ('CL-010-33').
                   The shack log owns it; the ShackUI shows it. */
        }
        attribute logLimits : LogLimits;
        bind logFilePort.lotwUploadFailure = lotwUploadFailure;
        bind logFilePort.lotwQueryFailure = lotwQueryFailure;
        bind logFilePort.lotwNotSent = lotwNotSent;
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
                   uploaded to LoTW ('CL-010-33') or found there ('CL-010-36'), N while it is not
                   yet sent, which the shack log writes into each record it keeps of a
                   CompletedQSO. */
        }
        attribute 'lotw_qslsdate' : String[0..1] {
            doc /* The day the record was uploaded to LoTW or found there, YYYYMMDD. */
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
        attribute fileWaitSeconds : Integer = 5 {
            doc /* The longest wait for a file another program has locked ('CL-010-23'). */
        }
        attribute fieldCharactersMax : Integer = 1024 {
            doc /* The longest value of a field: a value at the limit is taken, one over is not.
                   */
        }
        attribute consolidationSeconds : Integer = 120 {
            doc /* The longest time between the starts of two records that count as one QSO in a
                   log import, and of a record and a QSO of a LoTWReport that count as one
                   ('CL-010-36'). */
        }
        attribute lotwUploadMaxSeconds : Integer = 45 {
            doc /* How long TQSL's process of an upload to LoTW may run from its start. */
        }
        attribute lotwQueryMaxSeconds : Integer = 60 {
            doc /* How long a query of LoTW may last from its start to the whole answer. */
        }
        attribute lotwNotSentShownMax : Integer = 50 {
            doc /* The most records lotwNotSent names. */
        }
    }

    attribute def LoTWUploadFailure {
        doc /* Why an upload to LoTW failed, and how many records are not yet sent. */
        attribute cause : LoTWUploadCause;
        attribute exitCode : Integer[0..1] {
            doc /* TQSL's exit code; present only for tqslSkipped and tqslFailed. */
        }
        attribute notSent : Integer;
        assert constraint codeWithFailure {
            (cause == LoTWUploadCause::tqslSkipped or cause == LoTWUploadCause::tqslFailed)
                == (size(exitCode) == 1)
        }
    }

    enum def LoTWUploadCause {
        doc /* fileNotWritten: the ADIF file for TQSL could not be written. tqslNotFound: TQSL
               could not be started. tqslSkipped: TQSL ended with exit code 8, no QSO of the file
               processed, or 9, some processed; the others were duplicates or outside the dates
               of the callsign certificate, and TQSL does not say which. tqslFailed: TQSL ended
               with an exit code other than 0, 8 and 9, also for a missing callsign certificate.
               timeLimit: TQSL had not ended within LogLimits::lotwUploadMaxSeconds. */
        enum fileNotWritten;
        enum tqslNotFound;
        enum tqslSkipped {
            @BuildStatus { build = BuildProgress::planned; }
        }
        enum tqslFailed;
        enum timeLimit;
    }

    enum def LoTWQueryFailure {
        doc /* Why a query of LoTW failed ('CL-010-36'). */
        @BuildStatus { build = BuildProgress::planned; }
        enum noAnswer {
            doc /* No connection, a certificate refused, or an answer broken off before its
                   status. */
        }
        enum timeLimit {
            doc /* The whole answer had not come within LogLimits::lotwQueryMaxSeconds. */
        }
        enum noReport {
            doc /* The answer is no report of QSOs: a status other than 200, or a whole body
                   without an end of header. A refused login is among them, and nothing tells it
                   from another refusal. */
        }
        enum incomplete {
            doc /* Every other answer that is not complete. */
        }
    }

    attribute def LoTWNotSentQSO {
        doc /* A record not yet sent to LoTW as the ShackUI names it. */
        @BuildStatus { build = BuildProgress::planned; }
        attribute call : String;
        attribute qsoDate : String {
            doc /* Its 'qso_date'. */
        }
        attribute timeOn : String {
            doc /* Its 'time_on'. */
        }
        attribute band : String[0..1] {
            doc /* Its effective band ('CL-010-04'); absent while that is unknown. */
        }
        attribute mode : String {
            doc /* Its ADIF mode ('CL-010-04'). */
        }
    }

    attribute def LogQSO {
        doc /* A CompletedQSO as the controls and the ShackUI name it, logged or not. */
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

    connection def LoTWQueryLink :> HTTP {
        doc /* The shack log's query of LoTW and the LoTWReport that answers it, carried by HTTP
               as one GET of the query's address. */
        @BuildStatus { build = BuildProgress::planned; }
        end shackLog : LoTWQueryPort :>> shackSide;
        end lotw : ~LoTWQueryPort :>> farSide;
    }

    port def LoTWQueryPort {
        doc /* Written from the shack log's side: the query goes out, LoTW's answer comes in. LoTW
               uses the conjugate. One query goes out in a run of the shack. It is open until its
               report comes or LogLimits::lotwQueryMaxSeconds pass, whichever is first; a report
               that comes when they have passed, or later, is not taken. */
        @BuildStatus { build = BuildProgress::planned; }
        out item lotwQuery : LoTWQuery;
        in item lotwReport : LoTWReport;
    }

    item def LoTWQuery {
        doc /* A query for the QSOs LoTW has received, confirmed or not ('CL-010-36'): sourceUrl
               with these parameters and no other, each value percent-encoded as UTF-8: login
               userName, password password, qso_query 1, qso_qsl no, qso_withown yes and
               qso_qsorxsince receivedSince. */
        @FollowsSource {
            reference = "ARRL, the query for QSOs and QSLs "
                + "(lotw.arrl.org/lotw-help/developer-query-qsos-qsls): its address and parameters";
        }
        @BuildStatus { build = BuildProgress::planned; }
        attribute sourceUrl : String = "https://lotw.arrl.org/lotwuser/lotwreport.adi";
        attribute userName : String;
        attribute password : String;
        attribute receivedSince : String {
            doc /* The day before the oldest 'qso_date' of the records not yet sent, written
                   YYYY-MM-DD. */
        }
    }

    item def LoTWReport {
        doc /* LoTW's answer to a query: its status and its body. Without status: no answer came,
               the connection failed, a certificate was refused, or the answer broke off before its
               status; it has no body then. With a status, without a body: the answer broke off
               before its body came whole, or its body is longer than the shack log takes. */
        @LeftOpen { what = "the longest body taken, at least 16 MiB: a limit that guards memory"; }
        @BuildStatus { build = BuildProgress::planned; }
        ref item query : LoTWQuery {
            doc /* The query it answers. */
        }
        attribute status : Integer[0..1];
        attribute body : FileBytes[0..1];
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
        doc /* Written from the shack log's side: the records that go to TQSL go out as one ADIF
               file. LoTW uses the conjugate. */
        out item lotwUploadFile : LoTWUploadFile;
    }

    item def LoTWUploadFile {
        doc /* The records that go to TQSL, in the order of the shack log, as one ADIF file as an
               export writes them ('CL-010-33'). */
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
               last upload to LoTW and the last query of it failed and the records not yet sent.
               Each answer names, by its ref item, the request it answers. The ShackUI uses the
               conjugate. */
        out attribute lotwUploadFailure : LoTWUploadFailure[0..1];
        out attribute lotwQueryFailure : LoTWQueryFailure[0..1];
        out attribute lotwNotSent : LoTWNotSentQSO[0..*] ordered;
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
        doc /* The bytes of a file or of the body of an answer, any values, with no text
               encoding. */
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
        enum writeError { doc /* Its change met a write error ('CL-010-23'). */ }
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
