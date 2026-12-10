package WstxReceptionReports {
    private import ScalarValues::*;
    private import WstxSpotsPart::PSKSpotsService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-039-28'> 'The OtherStations decoded, sent to PSK Reporter' {
        subject pskSpots : PSKSpotsService;
        in ref backend : WstxShack::Backend;
        doc /* While OwnStation runs and the shack's switch of the ReceptionReports is on
             (PSKSpotsConfig::receptionReports), spots MUST send the OtherStations OwnStation
             decodes to PSK Reporter's collector in ReceptionReports, as WSJT-X does, and send
             the collector nothing else (ReceptionReportValues, EclipseFile).
             The sending starts at station start while the switch is on, and with a
             PSKSpotsConfiguration that switches it on; it ends with one that switches it off,
             and at the end of the StationRun. Spots follows the last PSKSpotsConfiguration and
             FeedContext the supervisor gives (WstxStationAuthority::'CL-005-08'), at station
             start and with every change.
             The collector is the one OwnStation names in its own settings
             (PSKReporterHosts::collector), for tests; while it names none, or its value is
             blank or cannot be read, the official one, ReceptionReportValues::collectorHost at
             collectorPort. After a change of the collector the ReceptionReports go to the new
             one, and the first ReceptionReportValues::templateSendMoments send moments after the
             change carry the templates.
             Spots takes each DecodedMessage Rx control publishes on decodedMessages
             (WstxLiveReceive::'CL-007-01') when it comes, and keeps one SenderRecord of it
             until the next send moment when all of these are true: its fields are StandardFields
             whose 'from' carries a callsign (WstxModeProcessing::CallsignFieldKind::callsign);
             it carries a grid or is a CQ; it is not of low confidence (lowConfidence); its
             text does not contain both the base of the shack's callsign and the first four
             characters of the shack's grid, which every text contains while the shack has no
             grid; the latest FeedContext has a callsign and a dial frequency; and its callsign
             may be kept. The SenderRecord's frequency is that dial plus the DecodedMessage's
             measuredOffsetHz, rounded to the nearest whole Hz, a half up; its OperatingMode is
             the latest FeedContext's.
             The base of the shack's callsign is the callsign in capitals with the endings /0
             to /9, /A, /M, /P, /Q, /R, /QRP, /FD, /FF, /AM, /MM, /LH, /LT and /LGT taken off
             its end one after the other while one is there; where a "/" is left, it is the
             side after the first "/" when that side is not shorter than the side before it,
             else the side before it.
             A callsign may be kept when no SenderRecord of it was kept in the StationRun, when
             more than ReceptionReportValues::repeatSeconds have passed since the last one was
             kept, whatever the band, when the frequency is above
             ReceptionReportValues::limitAboveHz, or when the PCClock is within
             ReceptionReportValues::eclipseHours before or after a moment of the EclipseFile,
             both ends included. A DecodedMessage whose callsign may not be
             kept gives no SenderRecord and leaves the time its callsign was last kept as it
             is. These times are taken by the PCClock in whole seconds.
             With ReceptionReportValues::waitingMax SenderRecords waiting, one more drops the
             oldest.
             The send moments are: every ReceptionReportValues::sendSeconds from the start of the
             sending, each change of OwnStation's band (FeedContext::band) while it runs,
             and the PSKSpotsConfiguration that switches it off. At a send moment spots sends
             the SenderRecords that wait, in the order they were kept, in as few
             ReceptionReports as the source's largest IPFIX payload over UDP allows, each with
             the receiver of the latest FeedContext; they wait no more. While none waits it
             sends one ReceptionReport with the receiver alone, except at a send moment of
             sendSeconds that carries no templates and is no multiple of
             ReceptionReportValues::flushSendMoments in the count of the StationRun's send
             moments: there it sends nothing. The first templateSendMoments send moments after
             the start of the sending, and the first templateSendMoments after each
             templateSeconds since that start, carry PSK Reporter's templates in their first
             ReceptionReport.
             While the latest FeedContext has no callsign, there is no send moment; the
             SenderRecords that wait stay until the next send moment.
             A ReceptionReport that cannot be sent (the collector's name not resolved, a
             datagram not sent) is lost with its SenderRecords; spots reports it in
             FeedValues::receptionReportLost, true from then until a ReceptionReport is sent
             again or the sending ends and false at every other time, and OwnStation shows it
             (WstxStartup::'CL-005-09'); the next send moment comes at its time. When the
             sending ends, the SenderRecords that still wait are dropped. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: Network/PSKReporter.cpp "
                + "(addRemoteStation, sendReport, send_report, flushing, the spot cache and "
                + "the descriptor timer), and widgets/mainwindow.cpp (pskPost, pskSetLocal, "
                + "applyBandChange, and the settings accepted with 'Enable PSK Reporter "
                + "Spotting' off)";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def ReceptionReportValues {
        doc /* The values of the ReceptionReports that the source states in its code. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: Network/PSKReporter.hpp "
                + "(Options) and Network/PSKReporter.cpp (MIN_SEND_INTERVAL, FLUSH_INTERVAL, "
                + "CACHE_TIMEOUT, MAX_PENDING_SPOTS, eclipse_active, send_descriptors_ and the "
                + "descriptor timer)";
        }
        attribute collectorHost : String = "report.pskreporter.info";
        attribute collectorPort : Integer = 4739;
        attribute sendSeconds : Integer = 121 {
            doc /* The time from one send moment of this kind to the next (CL-039-28). */ }
        attribute repeatSeconds : Integer = 300 {
            doc /* A callsign may be kept again once more than this has passed. */ }
        attribute limitAboveHz : Integer = 49000000;
        attribute eclipseHours : Integer = 6;
        attribute waitingMax : Integer = 2048;
        attribute flushSendMoments : Integer = 125 {
            doc /* Each send moment whose number in the StationRun is a multiple of this sends
                 a ReceptionReport also while no SenderRecord waits. */ }
        attribute templateSendMoments : Integer = 3 {
            doc /* So many send moments carry the templates after each start of them. */ }
        attribute templateSeconds : Integer = 3600 {
            doc /* The time from one start of the templates to the next. */ }
    }

    attribute def EclipseFile {
        doc /* The moments of solar eclipses around which every callsign may be kept
             (CL-039-28): eclipse.txt as WSJT-X at BehaviorBaseline ships it with its program,
             built into the station; nothing fetches it, and nothing changes it. Each of its lines
             that is a time of UTC in ISO 8601, YYYY-MM-DDThh:mm:ssZ, is one moment; its other
             lines are comments that begin with "#". */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: eclipse.txt, one of its data files "
                + "(CMake/Sources.cmake, WSJTX_DATA_FILES), as Network/PSKReporter.cpp "
                + "(eclipse_load, eclipse_active) reads it";
        }
        attribute lastMoment : String = "2030-11-25T06:51:37Z" {
            doc /* The last moment of the file, by which the file WSJT-X at BehaviorBaseline
                 ships is told from another; it has no version of its own. */ }
    }

    verification <'TC-039-060'> 'The OtherStations decoded, in ReceptionReports to the collector' {
        subject pskSpots : PSKSpotsService;
        @CaseLevel { level = 3; }
        enum def DecodedForm {
            enum withGrid { doc /* A message that carries a grid and is no CQ. */ }
            enum cqWithoutGrid; enum noGridNoCQ;
            enum notStandard {
                doc /* Fields that are no StandardFields whose 'from' carries a callsign, such as
                     a free text or a message with a hashed callsign as its 'from'. */ }
            enum lowConfidence;
            enum ownStation {
                doc /* A text that contains the shack's callsign and the first four characters of
                     its grid. */ }
            enum ownBaseCallsign {
                doc /* Needs a shack's callsign with an ending such as /P, and a text that
                     contains its base and the first four characters of the shack's grid. */ }
        }
        enum def CallsignRepeat {
            enum firstTime;
            enum withinRepeat {
                doc /* Needs the same callsign kept less than ReceptionReportValues::repeatSeconds
                     before, on another band. */ }
            enum afterRepeat {
                doc /* Needs the same callsign kept more than repeatSeconds before, and taken
                     again less than repeatSeconds before without being kept. */ }
            enum aboveLimit { doc /* Needs a dial above ReceptionReportValues::limitAboveHz and the
                                   same callsign kept less than repeatSeconds before. */ }
            enum withinEclipse {
                doc /* Needs the PCClock within ReceptionReportValues::eclipseHours of a moment of
                     the EclipseFile, and the same callsign kept less than repeatSeconds
                     before. */ }
        }
        enum def ReceptionReportSwitch {
            enum alwaysOn; enum alwaysOff;
            enum turnedOn { doc /* Needs the switch turned on while the station runs. */ }
            enum turnedOff { doc /* Needs SenderRecords waiting when the switch goes off. */ }
            enum turnedOffNoneWaiting {
                doc /* Needs no SenderRecord waiting when the switch goes off. */ }
            enum stationEnded {
                doc /* Needs SenderRecords waiting when the StationRun ends; its end crosses
                     no port of spots. */ }
        }
        enum def Collector {
            enum official; enum own;
            enum changed {
                doc /* Needs a change of PSKReporterHosts::collector after
                     templateSendMoments send moments. */ }
        }
        enum def ContextGiven {
            enum full;
            enum noCallsign {
                doc /* Needs SenderRecords waiting when a FeedContext without a callsign
                     comes, and the callsign given again later. */ }
            enum noGrid {
                doc /* Needs a DecodedMessage whose text contains the base of the shack's
                     callsign. */ }
            enum noDial;
            enum ft4 { doc /* Needs OwnStation's OperatingMode ft4. */ }
        }
        enum def SendMoment {
            enum firstSend;
            enum later {
                doc /* Needs templateSendMoments send moments since the start of the sending,
                     within its first templateSeconds. */ }
            enum afterHour {
                doc /* Needs templateSeconds since the start of the sending, and
                     templateSendMoments send moments in them. */ }
            enum noneWaiting {
                doc /* Needs templateSendMoments send moments since the start of the sending,
                     within its first templateSeconds, and no SenderRecord kept since the
                     last. */ }
            enum firstNoneWaiting {
                doc /* Needs no SenderRecord kept before the first send moment. */ }
            enum flushMoment {
                doc /* Needs flushSendMoments - 1 send moments of the StationRun before it, a
                     next one that carries no templates, and no SenderRecord waiting. */ }
            enum bandChanged {
                doc /* Needs a change of FeedContext::band between two send moments of
                     sendSeconds, with no SenderRecord waiting. */ }
        }
        enum def Waiting {
            enum few;
            enum overDatagram {
                doc /* Needs more SenderRecords waiting than fit in one ReceptionReport of the
                     source's largest IPFIX payload over UDP. */ }
            enum full {
                doc /* Needs ReceptionReportValues::waitingMax SenderRecords waiting and one more
                     kept. */ }
        }
        in decoded : DecodedForm default DecodedForm::withGrid {
            ref varies :> pskSpots.decodedMessages.decodedMessage; }
        in repeat : CallsignRepeat default CallsignRepeat::firstTime {
            ref varies :> pskSpots.decodedMessages.decodedMessage;
            ref variesToo :> pskSpots.control.context.dialFrequencyHz; }
        in receptionReportSwitch : ReceptionReportSwitch
            default ReceptionReportSwitch::alwaysOn {
            ref varies :> pskSpots.control.configuration.config.receptionReports; }
        in collector : Collector default Collector::official {
            ref varies :> pskSpots.control.configuration.hosts.collector; }
        in context : ContextGiven default ContextGiven::full {
            ref varies :> pskSpots.control.context; }
        in sendMoment : SendMoment default SendMoment::firstSend {
            ref varies :> pskSpots.decodedMessages.decodedMessage;
            ref variesToo :> pskSpots.control.context.band; }
        in waiting : Waiting default Waiting::few {
            ref varies :> pskSpots.decodedMessages.decodedMessage; }
        objective { verify 'CL-039-28'; }
    }
}
