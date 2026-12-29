package WsjtRustShackLogRequirements {
    doc /* The rules of the shack log and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-21'> 'A contest\'s QSOs exported as a Cabrillo file' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* When the operator or an agent asks for it (ExportCabrillo via logFilePort), the
             shack log MUST give the QSOs of a contest since its latest selection, in the order of
             their start, as one Cabrillo file with the header the settings keep
             (CabrilloFile), or refuse the request (CabrilloRefused).
             The QSOs of a contest are the records with the 'contest_id' its QSOs are logged with
             ('CL-085-02'). Each selection of the contest for the shack ('CL-063-10') begins its
             file anew; the file is given also after the operator has selected something else.
             The request is refused only when the contest was never selected in the present
             callsign log ('CL-010-37'). A contest without a QSO since then gives a file without
             one. */
        @FollowsSource { reference = "Cabrillo, version 3.0 (the WWROF specification)"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-23'> 'The shack log kept whole' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST keep every record of the shack's stations whole and in the order
             it took them, from one run of the shack to the next, in the file of its callsign log
             in the settings' runDirectory (LogFile), and give its readers the records as they
             are. Every station of the shack logs to this one shack log.
             A record kept is never changed and never removed; only a log import adds a
             confirmation to it ('CL-010-18'), and an upload to LoTW marks it sent ('CL-010-33').
             A change of a file is made whole or not at all. A write error ends only the change it
             meets; the shack goes on, and the next change is written as ever. A contest selection
             or contest serial that meets one holds for the run all the same, and is kept with the
             next change written to the present callsign log.
             At the shack's start the shack log reads its files before it takes anything else; what
             comes meanwhile is taken after the read. logFileRead says how the read ended. At a
             readError the shack's start ends ('CL-005-09'), and unusableLogFile names the file. A
             file of another callsign than the present one that cannot be used ends nothing: for
             the rest of the run unreadableCallsignLogs names it, its records are not uploaded, and
             a change for its callsign meets a write error. A file that cannot be used is left as
             it is.
             An export (ExportLog via logFilePort) gives every record of the present callsign log
             as the text of an ADIF file in UTF-8, each length counting characters (ADIFFile). A
             log import of it into an empty log of that callsign gives the same records in the same
             order, but for records that a log import takes for one QSO ('CL-010-18'). */
        @FollowsSource { reference = "ADIF 3.1.8, the ADI file format"; }
        @DiffersFromSource {
            what = "WSJT-X keeps wsjtx_log.adi beside its settings in its writable data "
                + "directory; the shack log keeps its records beside the settings in the "
                + "runDirectory ('CL-005-01').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-37'> 'A log for each callsign of the shack' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST keep one callsign log for each callsign of the shack, with each
             QSO in the log of the callsign it was worked under, and work for the whole run with
             the present one, that of the callsign the settings hold at the shack's start.
             Two callsigns are the same only when all their characters are, without regard to
             letter case: HB9BLA and HB9BLA/P have two logs.
             The present callsign log gives ranking the records (workedBeforePort) and the
             stations' QSOs the contest serial and the station logged last (completedQSOPort,
             CL-010-51), and answers the exports. A run that starts with an empty callsign has none:
             no record is given, nextContestSerial is 1, an ExportLog gives a file without a record,
             and an ExportCabrillo is refused.
             A contest is selected in the present callsign log only. The contest the settings take
             up at the shack's start ('CL-063-10') counts as selected anew only where this log does
             not know that selection, so a change of the callsign and the change back go on with
             the Cabrillo file and the contest serial of the first callsign. */
        @DiffersFromSource {
            what = "WSJT-X keeps one wsjtx_log.adi for every callsign of its operator; the shack "
                + "log keeps one for each, since LoTW takes a QSO only signed for the callsign it "
                + "was worked under ('CL-010-37').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-38'> 'The log file without a callsign taken over' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* When the shack starts with a callsign in the settings, the shack log MUST take each
             record of the log file without a callsign (LogFile) once into the log of the callsign
             it names, one that names none into the present one, and then keep that file aside,
             unchanged.
             A record whose callsign log cannot be read waits in a file of the same name until a
             start can take it. Where the taking over fails, the start ends as at any readError
             ('CL-010-23') and the file stays; the next start takes what is left, and no record
             comes twice. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-005'> 'The shack log kept whole, read and exported' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        objective { verify 'CL-010-23'; verify 'CL-010-38'; }
    }

    requirement <'CL-010-39'> 'A kept log file of every earlier version' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST read each log file that an earlier version of the program kept,
             with every record it holds, and keep a copy of it, unchanged, before its first change
             ('CL-005-21'), but for the file without a callsign, which 'CL-010-38' keeps.
             A log file of a newer version, or one that cannot be converted, is one that cannot be
             used ('CL-010-23'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-033'> 'A kept log file of another version read and changed' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        objective { verify 'CL-010-39'; verify 'CL-010-21'; }
    }

    requirement <'CL-010-04'> 'QSOs kept in the shack log' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST take every CompletedQSO a station's QSO hands it, at once and
             always, without a question to the operator, keep it as one record, and say what became
             of it: a QSOKept to every station's controls when it is kept, an entry in
             notLoggedQSOs when its write met a write error ('CL-010-23').
             A QSO handed again that is kept already adds nothing. The shack log does not try one
             not logged again by itself; its entry stands for the rest of the run.
             The record has the fields the QSO gives, named as ADIF names them ('CL-085-02',
             ShackLogRecord), and 'lotw_qsl_sent' N. Its call has 3 to 13 characters of A to Z,
             0 to 9 and "/" with at least one digit.
             The ADIF mode of a record is its submode in capitals when its mode is MFSK and it has
             a submode, else its mode in capitals. Its effective band is its band in lower case,
             else the band that holds freq, else unknown. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-001'> 'A completed QSO kept once' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        objective { verify 'CL-010-04'; }
    }

    requirement <'CL-010-51'> 'The station logged last' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST tell every station's QSO which station is logged last, so that no
             station is logged twice in a row on a band and in an OperatingMode (stationLoggedLast
             via completedQSOPort).
             He is the other station of the last QSO in the present callsign log (CL-010-37): the
             record with the latest end ('qso_date_off' and 'time_off'), of several the last in the
             order of the shack log; of a record that lacks a field of its end the start counts
             ('qso_date' and 'time_on'). It counts whichever station of the shack logged the QSO,
             also one of a log import; a QSO not logged (CL-010-04) does not count.
             He is it on the effective band of that record and in the OperatingMode of its ADIF mode
             (CL-010-04), however long ago the QSO was, and until another record is the last. There
             is none while the log is empty, and none where that band is unknown or that mode is
             none of the OperatingModes.
             While a contest is selected (settingsPort.selectedContest) he is it only when the
             record was logged under the contest since its selection, by the 'contest_id' and the
             start as 'CL-063-09' says, also where the contest's count leaves it out as a duplicate
             QSO; under perBandGrid only for the grid locator of the record (gridLocator), and for
             every one where the record has none.
             stationLoggedLast holds for a station when it has his callsign and the band and the
             OperatingMode asked for, and, where it has a gridLocator and the message or the QSO
             asked about has a grid locator of his, the first four characters of that one are the
             same, without regard to letter case. Without a grid locator of his it holds. Two
             callsigns are the same only when all their characters are, without regard to letter
             case: K1ABC and K1ABC/P are two stations. */
        require 'CL-010-04' { in :>> shackLog = shackLog; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-18'> 'The shack log updated from a file' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* At a log import of another log program's ADIF file (LogImport via logFilePort) the
             shack log MUST take each QSO of the file once into the callsign log its
             'station_callsign' names, or the present one where it names none that can be read, and
             answer with what was corrected or left out (ImportResult), or refuse the file whole,
             but for the callsign logs written before a write error (ImportRefused).
             A QSO its callsign log has already adds nothing but a confirmation that log lacks; no
             confirmation is taken away.
             A log import that comes after ShackEnds is refused (shackClosing). */
        @FollowsSource { reference = "ADIF 3.1.8, the ADI file format"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-002'> 'An ADIF file taken into the shack log' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        objective { verify 'CL-010-18'; }
    }

    requirement <'CL-010-33'> 'The QSOs uploaded to LoTW at the shack\'s end' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* At the shack's end the shack log MUST upload the records not yet sent to LoTW of
             every callsign log whose callsign has a LoTWStationLocation (lotwUpload), and mark as
             sent only those LoTW took; every other stays not yet sent for the next end.
             A record is not yet sent while its 'lotw_qsl_sent' is not Y and LoTW has not confirmed
             it.
             The uploads begin at ShackEnds, once everything handed to the shack log before it has
             been carried out. Each callsign log goes by itself, and one that fails holds no other
             back. Each upload is bounded in time. lotwUploadDone turns true once the last has
             ended and what it changes in its callsign log is written or has met a write error, or,
             where there is none, when the first would have begun; the shack ends only then
             ('CL-005-09').
             The shack log tells the ShackUI (logFilePort) why the last upload of a callsign log
             failed, until one succeeds or none of its records is left not yet sent
             (lotwUploadFailures); which callsign logs cannot be uploaded for want of a
             LoTWStationLocation (logsWithoutStationLocation); and which records TQSL could not
             sign (lotwNotSigned, lotwNotSignedQSOs). The failures and the records not signed are
             kept from one run to the next. */
        @DiffersFromSource {
            what = "WSJT-X does not upload to LoTW: the operator runs TQSL himself; the shack log "
                + "uploads its records at the shack's end through TQSL ('CL-010-33').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-011-034'> 'Invented courses of the shack log lose and change no QSO' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        @ForRegressionTests;
        objective {
            verify 'CL-010-23';
            verify 'CL-010-37';
            verify 'CL-010-04';
            verify 'CL-010-18';
            verify 'CL-010-33';
        }
    }

    requirement <'CL-085-03'> 'The contest serial' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST keep the contest serial the shack transmits next, one in each
             callsign log for all stations of the shack, from one run to the next, and give that of
             the present one to every station's QSO (nextContestSerial via completedQSOPort).
             At a ContestSerialSent it becomes one higher than the serial sent, unless it is higher
             already: a serial is used once it is on the air, also when its QSO is halted later.
             Each selection of a contest for the shack ('CL-063-10') sets it to 1, and at a start
             of the shack without a contest selected it is 1. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-112-05'> 'A logged QSO given to the external log' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST give the external log each record it keeps of a CompletedQSO,
             once, when it is kept; give it again the last record of a station when the operator
             asks with Log again in that station's controls; and give it each DX call a click in
             Band Activity gives (externalLogPort).
             Each record goes as QSO Logged and then Logged ADIF over the externalLogMessages
             connection to each open UDPTarget that selects them.
             No record of a log import and no QSO not logged is given.
             Log again (LogAgain via logAgainPort) is for an external log that missed the QSO and
             adds nothing to the shack log. Its answer (LogAgainAnswer) says whether the station
             has a record kept in this run. */
        @DiffersFromSource {
            what = "WSJT-X's Log QSO logs the QSO in progress; Log again only gives the "
                + "station's last record again, since a completed QSO is logged by itself at its "
                + "completion, as 'CL-085-02' says ('CL-112-05').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-040-01'> 'The links to the external logs' {
        subject link : WsjtRustShackLog::ExternalLogLink;
        doc /* While the shack is in service (shackInService, 'CL-005-09'), the
             externalLogMessages connection MUST keep a link to every enabled UDPTarget of the
             settings and send each the messages of the WSJT-X UDP protocol it selects
             (UDPMessage), each station as one instance of that protocol.
             A station's Id is the instance name (ProtocolValues::instanceName), " - " and the
             station's letter; every datagram carries the Id of the station it is of.
             No link opens before the shack is in service, so a start that ends refused sends
             nothing. When the shack goes out of service every link closes at once, a UDPTarget
             that selects Close getting it first.
             Nothing is taken from an external log but the header schema of the protocol. A message
             that cannot be sent is not sent later. The controls get the condition of each
             UDPTarget whose link has a trouble (udpConditions). */
        @DiffersFromSource {
            what = "WSJT-X sends to one UDP server and acts on Reply, Free Text and its other "
                + "commands while Accept UDP requests is on; the shack sends to a list of "
                + "UDPTargets, acts on no command and has no such setting ('CL-040-01').";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/NetworkMessage.hpp, the "
                + "messages of its UDP protocol";
        }
        @ImplementedIn {
            module = "crates/shacklog/src/external_log.rs; crates/shacklog/src/protocol.rs; "
                + "crates/shacklog/src/limits.rs; crates/shacklog/src/operating_system.rs";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-040-07'> 'The Status of each station' {
        subject link : WsjtRustShackLog::ExternalLogLink;
        doc /* The externalLogMessages connection MUST give each open UDPTarget that selects Status
             the Status of each station (stationStatus via stationReportsPort), when its link opens
             and whenever a value of that station's Status changes, and at no other time.
             Its DX call is the other station of the station's QSO or the callsign the operator
             clicked last in the station's Band Activity (dxCallGiven), whichever changed last. */
        @DiffersFromSource {
            what = "WSJT-X's DX call is its DX Call field, which calling a station sets; the "
                + "station's is also the callsign the operator clicks in Band Activity, "
                + "whichever changed last ('CL-040-07').";
        }
        @ImplementedIn {
            module = "crates/shacklog/src/external_log.rs; crates/shacklog/src/protocol.rs";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-040-04'> 'Each decoded message sent once' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST send each decoded message a station's band picture gives it
             (stationDecode via stationReportsPort) once, as Decode, over the externalLogMessages
             connection to each open UDPTarget that selects Decode, and never again: not at Log
             again and not to a link that opens later.
             A message that comes so soon after the station's DecodesCleared that it can be of the
             band before is not sent. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-040-10'> 'Clear on a band change' {
        subject shackLog : WsjtRustShackLog::ShackLog;
        doc /* The shack log MUST send Clear once for each DecodesCleared a station's band picture
             gives it (decodesCleared via stationReportsPort), over the externalLogMessages
             connection to each open UDPTarget that selects Clear, and at no other time. */
        @DiffersFromSource {
            what = "WSJT-X sends Clear when the operator erases Band Activity and when it "
                + "closes, and none at a band change; the shack sends it at each change of a "
                + "station's band, and Erase, which empties only the station's view, sends none "
                + "('CL-040-10').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }
}
