package WstxUdpControl {
    private import WstxTerms::Callsign;
    private import WstxTerms::Grid;
    private import WstxTerms::Context;
    private import WstxTerms::Status;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import WstxTerms::Command;
    private import WstxTerms::Failure;
    private import WstxTerms::Config;
    private import ScalarValues::*;
    private import WstxModeProcessing::OperatingMode;
    private import WstxQsoControl::Activity;
    private import WstxStationCommands::StationRunEnds;
    private import WstxStationCommands::Band;
    private import WstxUdpTargets::OutboundMessage;
    private import WstxLogControl::LogRecord;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelNotes::FollowsSource;

    doc /* The configuration of udp, what it puts of the station into the message Status,
         its answers and its readiness: the control interface between the supervisor and
         udp. */

    attribute def UDPTarget {
        doc /* is: An address the station sends its UDP messages to. What listens there is a
                   logging program.
               limits: The address is its identity: no two UDPTargets of a list name the
                   same IP address and port, however they are written. */
        @FollowsSource { reference = "RFC 4291, section 2.7: multicast scopes"; }
        attribute address : String {
            doc /* An IP address in numbers with a port from 1 to 65535: an IPv4 address in
                 dotted decimal, a colon and the port (127.0.0.1:2237), or an IPv6 address
                 in brackets, a colon and the port ([ff02::1]:2237). An IPv6 address may
                 carry a zone: "%" and the index of an interface, a decimal number, inside
                 the brackets ([fe80::1%3]:2237). A zone of 0 is the same address as none;
                 two addresses with different zones are two UDPTargets. The unspecified address
                 and 255.255.255.255 are not admitted; nor is an IPv6 group of the reserved
                 scopes 0 and 15.
                 A subnet's broadcast address is admitted; udp sends no broadcast, so every
                 datagram to it fails (UDPTargetFailureReason::sendFailed). */ }
        attribute enabled : Boolean { doc /* A UDPTarget that is not enabled is not sent to. */ }
        attribute multicastTtl : Integer {
            doc /* The TTL of the datagrams to an IPv4 multicast address, and the hop
                 limit of those to an IPv6 multicast address. Every UDPTarget names one. */ }
        attribute multicastInterface : String[0..1] {
            doc /* The interface the datagrams to a multicast address leave through.
                 For an IPv6 multicast address it is the index of the interface, written as
                 a decimal number from 1 to 4294967295 without a sign and without a leading
                 zero; a group of the scopes 1 and 2 names one, a group of a wider scope may
                 leave it out. For every other address it is an IPv4 address.
                 An index that no interface of the PC has is admitted; the link then cannot
                 be opened and shows UDPTargetFailureReason::socketUnavailable
                 (WstxUdpSender::'CL-040-01').
                 A zone in the address does not count as it; with both, the system chooses
                 the interface.
                 Absent: the system chooses.
                 On a unicast address it has no effect; a change of it still gives the
                 UDPTarget a new link, as a change of multicastTtl does
                 (WstxUdpSender::'CL-040-01'). */ }
        attribute messages : OutboundMessage[0..7] {
            doc /* The messages the UDPTarget selects, each at most once. An empty selection
                 sends nothing. */ }
        assert constraint ttlRange { multicastTtl >= 1 and multicastTtl <= 255 }
    }
    attribute def UDPConfiguration :> Config {
        doc /* The configuration of udp: the list of the UDPTargets with the messages each
             gets.
             Until the operator sets a list it is one UDPTarget: 127.0.0.1:2237, enabled,
             every message selected, TTL 1, no interface.
             Udp follows it as WstxUdpSender::'CL-040-01' says. */
        attribute udpTargets : UDPTarget[0..*] ordered {
            doc /* The UDPTargets the station sends to: at most udpTargetsMax, in the order
                 the operator gave them. An empty list sends nothing. */ }
        attribute udpTargetsMax : Integer = 16;
    }
    item def UDPConfigured :> Context {
        doc /* The configuration of udp, one of the shack's settings. The supervisor
             gives it at station start and whenever they change
             (WstxStationAuthority::'CL-005-08'). */
        attribute config : UDPConfiguration;
    }

    item def UDPStationContext :> Context {
        doc /* What udp reports of the station in Status. The supervisor gives it at
             station start and whenever a value changes (WstxStationAuthority::'CL-005-08').
             Each feature is the feature of another part that it names, as the supervisor
             last had it. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute stationName : String {
            doc /* The station's name, WstxProfileAccess::ProfileConfig::displayName. */ }
        attribute callsign : Callsign[0..1] {
            doc /* The shack's callsign (WstxProfileAccess::ShackConfig::callsign); absent while it
                 has none. */ }
        attribute grid : Grid[0..1] {
            doc /* The shack's grid (WstxProfileAccess::ShackConfig::grid); absent while
                 it has none. */ }
        attribute operatingMode : OperatingMode {
            doc /* The station's OperatingMode: that of the selection
                 (WstxStationCommands::SelectionStatus::selection,
                 WstxStationCommands::OperatingSelection::operatingMode). */ }
        attribute dialFrequencyHz : Integer[0..1] {
            doc /* The dial radio control confirms on its ready connection: the
                 dialFrequencyHz of the frequency in WstxRadioControl::RadioStatus::facts
                 while that reading is confirmed; absent without one. */ }
        attribute selectionBand : Band[0..1] {
            doc /* The band of the selection (WstxStationCommands::OperatingSelection::band);
                 absent while it names none. */ }
        attribute selectionHz : Integer[0..1] {
            doc /* The dial frequency of the selection
                 (WstxStationCommands::OperatingSelection::nominalHz); absent while it names
                 none. */ }
        attribute otherCallsign : Callsign[0..1] {
            doc /* The DX call (WstxQsoControl::QSOStatus::dxCall); absent without one. */ }
        attribute otherGrid : Grid[0..1] {
            doc /* The grid that goes with it (WstxQsoControl::QSOStatus::dxGrid); absent
                 without one. */ }
        attribute signalReportDb : Integer {
            doc /* The SignalReport transmitted to the next OtherStation
                 (WstxQsoControl::QSOStatus::signalReportDb). */ }
        attribute rxOffsetHz : Integer {
            doc /* The current RxOffset (WstxQsoControl::QSOStatus::rxOffsetHz). */ }
        attribute txOffsetHz : Integer {
            doc /* The current TxOffset (WstxQsoControl::QSOStatus::txOffsetHz). */ }
        attribute activity : Activity {
            doc /* The activity in force (WstxQsoControl::QSOStatus::activity). */ }
        attribute txMessage : String[0..1] {
            doc /* The message of the station's latest transmission
                 (WstxTransmitControl::TransmitStatus::lastText), or "TUNE" after a tune
                 (WstxStationAuthority::'CL-005-08'); absent before both. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute txEnabled : Boolean {
            doc /* Transmission is on for the QSO or the CQ
                 (WstxQsoControl::QSOStatus::transmissionOn). */ }
        attribute transmitting : Boolean {
            doc /* The station transmits (WstxTransmitControl::TransmitStatus::transmitting). */ }
        attribute txWatchdogExpired : Boolean {
            doc /* The repetition limit stopped transmission
                 (WstxQsoControl::QSOStatus::expired). */ }
    }

    enum def UDPTargetFailureReason {
        doc /* socketUnavailable: the UDPTarget's link could not be opened with its settings.
             sendFailed: the last datagram to the UDPTarget could not be sent. */
        enum socketUnavailable;
        enum sendFailed;
    }
    attribute def UDPTargetLinkValues {
        doc /* The values of one UDPTarget's link, in the order of the list. */
        attribute address : String {
            doc /* The UDPTarget's address as written in its shortest form (RFC 5952 for
                 IPv6). */
            @FollowsSource { reference = "RFC 5952: the text form of IPv6 addresses"; }
        }
        attribute active : Boolean { doc /* The UDPTarget's link is open. */ }
        attribute schema : Integer {
            doc /* The header schema of the datagrams to it.
                 WstxUdpSender::ProtocolValues::firstSchema until a datagram that arrives on
                 the link raises it (WstxUdpSender::'CL-040-01'), and on a link that is not
                 open. */ }
        attribute lastSendMs : Integer[0..1] {
            doc /* When the last datagram to it was sent, in StationTime, in milliseconds
                 since 1970; absent until one is sent. A new link has none; a link kept
                 through a change of the UDPTarget's messages keeps it. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute error : UDPTargetFailureReason[0..1] { doc /* Absent while none applies. */ }
    }
    item def ReadUDP :> Read {
        doc /* Ask udp for its UDPReading. */
    }
    item def UDPReading :> Answer {
        doc /* The values of udp and of each UDPTarget's link at the moment it is read. */
        ref item request : ReadUDP { doc /* The read it answers. */ }
        attribute instanceName : String { doc /* WstxUdpSender::InstanceName. */ }
        attribute status : UDPTargetLinkValues[0..*] ordered {
            doc /* One for each UDPTarget of the configuration, in the order of the list, as udp
                 runs (WstxUdpSender::'CL-040-01': a ReadUDP reaches udp only then). */ }
    }
    item def UDPReadiness :> Status {
        doc /* Whether udp is ready. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute ready : Boolean {
            doc /* True while udp runs (WstxUdpSender::UDPSending::running). */ }
        attribute udpTargetError : Boolean {
            doc /* True while an enabled UDPTarget shows a UDPTargetFailureReason. */ }
    }
    item def ResendNewestLogRecord :> Command {
        doc /* Give the logbook's newest LogRecord again to the logging programs at the
             UDPTargets (WstxUdpMessages::'CL-112-05'). */
    }
    item def LogRecordResent :> Answer {
        doc /* The newest LogRecord went again as QSO Logged and Logged ADIF to each open
             UDPTarget that selects them. */
        ref item request : ResendNewestLogRecord { doc /* The command it answers. */ }
        attribute record : LogRecord { doc /* The LogRecord that went. */ }
    }
    enum def ResendFailureReason {
        doc /* Why udp could not give the newest LogRecord again, as the log's answer to its
             read says (WstxUdpMessages::'CL-112-05').
             logbookEmpty: the logbook has no LogRecord (a NewestLogRecordAnswer without
             one).
             storageUnavailable: the log could not read the logbook
             (WstxLogControl::LogFailed). */
        enum logbookEmpty;
        enum storageUnavailable;
    }
    item def ResendFailed :> Failure {
        doc /* A ResendNewestLogRecord that udp took and could not carry out; nothing was
             sent. */
        ref item request : ResendNewestLogRecord { doc /* The command it answers. */ }
        attribute reason : ResendFailureReason;
    }

    port def UDPControlPort {
        doc /* Written from the supervisor's side; udp uses the conjugate.
             UDPConfigured, UDPStationContext and StationRunEnds have no answer. Each ReadUDP is
             answered at once by one UDPReading that names it. Each ResendNewestLogRecord is
             answered by one LogRecordResent or ResendFailed that names it; several may be
             open at once. UDPReadiness says whether udp runs and whether an enabled
             UDPTarget shows a UDPTargetFailureReason; which UDPTargets show one, with their
             addresses and errors, and the instance name, the UDPReading of a ReadUDP
             says. */
        out item configuration : UDPConfigured;
        out item context : UDPStationContext;
        out item stationRunEnds : StationRunEnds {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item read : ReadUDP;
        out item resend : ResendNewestLogRecord;
        in item reading : UDPReading;
        in item resent : LogRecordResent;
        in item resendFailed : ResendFailed;
        in item readiness : UDPReadiness;
    }
    interface def UDPControl {
        doc /* The supervisor gives udp its configuration and the station's status, and
             passes each ReadUDP and the operator's request for the newest LogRecord again;
             udp answers each and reports its readiness. */
        end station : UDPControlPort;
        end udp : ~UDPControlPort;
    }
}
