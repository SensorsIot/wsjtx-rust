package WstxUdpPart {
    private import WstxTerms::Service;
    private import WstxUdpControl::UDPControlPort;
    private import WstxDecodedMessages::DecodedMessagesPort;
    private import WstxOperatingChain::LoggedQSOPort;
    private import WstxUdpTargets::UDPPort;
    private import WstxLogControl::NewestLogRecordPort;
    private import WstxStationTime::StationTimePort;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    part def UDPService :> Service {
        doc /* It tells the logging programs at the UDPTargets the operator names what the
             station does, in
             the messages of the WSJT-X UDP protocol: its status, its DecodedMessages and its
             logged QSOs. Of what they send it takes only the header schema
             (WstxUdpSender::'CL-040-01'). */
        @ImplementedIn {
            module = "server/src/udp/udp.rs; server/src/udp/network_message.rs";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        port control : ~UDPControlPort {
            doc /* The supervisor: the configuration, the station's status, the end of the
                 StationRun, each ReadUDP and each ResendNewestLogRecord in; their answers and
                 udp's readiness out. */ }
        port decodedMessages : ~DecodedMessagesPort {
            doc /* Rx control: the DecodedMessages, and its ReceiveReadiness, whose decoding Status
                 gives. A PeriodSpan changes nothing in udp. */ }
        port logged : ~LoggedQSOPort;
        port newestRecord : ~NewestLogRecordPort {
            doc /* The log: the logbook's newest LogRecord, which udp reads when the operator
                 asks for it again (WstxUdpMessages::'CL-112-05'). */ }
        port udpTargets : UDPPort {
            doc /* The UDPTargets: the one end of the connections to all of them, one
                 connection for each UDPTarget, which is the link of that UDPTarget
                 (WstxUdpSender::UDPTargetLink). A Datagram goes only to the UDPTarget of the
                 link that sends it, and a UDPTargetDatagram counts only for the link at whose
                 socket it arrives; each link has a socket of its own, so the end needs no
                 arbiter. The readiness of a UDPTarget is the state of its link, which the
                 UDPReading of a ReadUDP gives (UDPTargetLinkValues). */ }
        port time : ~StationTimePort {
            doc /* The clock: udp reads StationTime when it sends. It sends whatever the
                 clock's readiness; a ClockReadiness changes nothing in udp. */ }
    }
}
