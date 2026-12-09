package WstxUdpSender {
    private import ScalarValues::*;
    private import WstxUdpPart::UDPService;
    private import WstxUdpControl::UDPConfigured;
    private import WstxUdpControl::UDPTarget;
    private import WstxUdpControl::UDPReadiness;
    private import WstxUdpTargets::Datagram;
    private import WstxUdpTargets::OutboundMessage;
    private import WstxStationCommands::StationRunEnds;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxCaseLevel::CaseLevel;

    doc /* Udp's UDPTargets and their links, under the instance name of the station. */

    requirement <'CL-040-01'> 'The links to the logging programs' {
        subject udp : UDPService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, udp MUST keep a link to every enabled UDPTarget of its
             configuration, send each UDPTarget the messages of the WSJT-X UDP protocol it
             selects, and no other, under one instance name, and take nothing from a logging
             program but the header schema of what it sends (UDPTargetLink).
             It starts when it holds the station's first UDPConfigured and UDPStationContext,
             and ends with StationRunEnds (UDPSending).
             It follows each UDPConfigured the supervisor gives
             (WstxStationAuthority::'CL-005-08'), at station start and with every change.
             In running its open links carry what 'CL-040-04', 'CL-040-07', 'CL-040-10' and
             'CL-112-05' give: each Decode, Status, Clear, QSO Logged and Logged ADIF goes on
             the link of every UDPTarget that selects it.
             A message goes to a UDPTarget only while its link is open and only when the UDPTarget
             selects it (UDPTarget::messages). No other message of the protocol is sent.
             A Decode, a Status, a Clear, a QSO Logged and a Logged ADIF that come due while a
             UDPTarget's link is not open are not sent to it later, also not when its link
             opens.
             A UDPTarget of a new list whose address, enabled, multicastTtl and
             multicastInterface are those of a UDPTarget of the list before keeps that
             UDPTarget's link with its UDPTargetLinkValues, and its new messages apply from the next
             datagram on. Every other UDPTarget of the new list gets a new link; a UDPTarget that
             left the list or changed one of these four gets Close first, by the messages
             the UDPTarget selected before the change (UDPTargetLink).
             To a multicast address it sends with the UDPTarget's multicastTtl as the TTL
             (IPv4) or the hop limit (IPv6), through the UDPTarget's interface, with multicast
             loopback on. Without an interface the system chooses one.
             At each of its pulses, when it opens and then every ProtocolValues::pulseSeconds,
             each open link gets a Heartbeat when the UDPTarget selects it; the station's
             status goes in Status only as WstxUdpMessages::'CL-040-07' says. The
             Heartbeat names ProtocolValues::schemaMax as its Maximum schema number, the
             product's version (WstxStationLink::SocketProtocol: version) as its version and
             an empty revision.
             The header schema of the datagrams to a UDPTarget starts at
             ProtocolValues::firstSchema. It is raised to the header schema of each datagram
             that arrives on the UDPTarget's link, from any address and with any Id, whose
             header udp can read (UDPTargetDatagram::schema), when that schema is higher; it
             is never lowered.
             Of a datagram that arrives udp takes nothing but that schema: it acts on nothing
             else of it and answers none, and the datagrams behind it are read.
             Every datagram carries the station's instance name as its Id, one name for the
             StationRun (InstanceName). Udp takes the station's name from the first
             UDPStationContext and keeps it.
             A UDPTarget whose link cannot be opened with its settings is sent nothing and
             shows UDPTargetFailureReason::socketUnavailable until a configuration changes the
             UDPTarget or the station starts again.
             A datagram that cannot be sent leaves the link open and shows
             UDPTargetFailureReason::sendFailed until the next datagram to the UDPTarget is sent; it
             is not sent again.
             Udp reports what it cannot repair in its UDPReadiness
             (UDPReadiness::udpTargetError) to the supervisor, which shows it
             (WstxStartup::'CL-005-09').
             When the StationRun ends (StationRunEnds), each open link of a UDPTarget that
             selects close gets Close once; udp does not wait for the network, and sends
             nothing more (UDPSending).
             Each ReadUDP is answered at once by a UDPReading: the instance name and the
             UDPTargetLinkValues of each UDPTarget in the order of the list, as each link is at that
             moment. A read after a UDPConfigured shows the new list. A ReadUDP and a
             ResendNewestLogRecord reach udp only while it runs: the station passes reads and
             commands only while it serves (WstxStationAuthority::'CL-006-07'), and serves
             only after udp's UDPReadiness with ready true (WstxStartup::'CL-005-09').
             Udp gives its UDPReadiness at station start and with every change of one of its
             values. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        require WstxUdpMessages::'CL-040-04' { in :>> udp = udp; in :>> backend = backend; }
        require WstxUdpMessages::'CL-040-07' { in :>> udp = udp; in :>> backend = backend; }
        require WstxUdpMessages::'CL-040-10' { in :>> udp = udp; in :>> backend = backend; }
        require WstxUdpMessages::'CL-112-05' { in :>> udp = udp; in :>> backend = backend; }
        @DiffersFromSource {
            what = "WSJT-X acts on Reply, Clear, Close, Replay, Halt Tx, Free Text, Location, "
                + "Highlight Callsign, SwitchConfiguration, Configure, AnnotationInfo and "
                + "TxInhibit while its setting Accept UDP requests is on (off by default); the "
                + "station acts on no command a logging program sends and has no such "
                + "setting, the rule of 'CL-040-01'.";
        }
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: Network/NetworkMessage.hpp (pulse, "
                + "schema negotiation) and Network/MessageClient.cpp";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def UDPSending {
        doc /* Udp from station start to the end of the StationRun. It is reported as
             UDPReadiness::ready: true in running, false in waiting and ended.
             An event in a state with no transition for it changes no state. In waiting and
             ended nothing is sent to a UDPTarget. In running the rules of 'CL-040-01' (the
             schema, sendFailed, lastSendMs), WstxUdpMessages::'CL-040-04', 'CL-040-07',
             'CL-040-10' and 'CL-112-05' still act on it and send what they say. A ReadUDP
             and a ResendNewestLogRecord reach udp only in running and are answered as
             'CL-040-01' and WstxUdpMessages::'CL-112-05' say. */
        ref part udp : UDPService;
        attribute startGiven : Boolean := false {
            doc /* True when udp holds a UDPConfigured and a UDPStationContext; both come at
                 station start, in either order. */ }

        entry action initial;
        state waiting;
        state running;
        state ended;

        transition entered first initial
            do send new UDPReadiness(ready = false) via udp.control then waiting;
        transition started first waiting accept when startGiven
            do send new UDPReadiness(ready = true) via udp.control then running {
            doc /* Each enabled UDPTarget's link opens (UDPTargetLink). */ }
        transition endedWaiting first waiting accept StationRunEnds via udp.control then ended;
        transition endedRunning first running accept StationRunEnds via udp.control
            do send new UDPReadiness(ready = false) via udp.control then ended {
            doc /* Each open link of a UDPTarget that selects close sends its Close
                 (UDPTargetLink::closedAtEnd). */ }
    }

    state def UDPTargetLink {
        doc /* The link to one UDPTarget, from the configuration that brings the UDPTarget until
             one that ends it. There is one for each UDPTarget of the configuration while udp
             runs, and its state is reported in UDPTargetLinkValues. active is true in open; error
             is socketUnavailable in unavailable, and sendFailed in open after a datagram
             that could not be sent. A link that a UDPConfigured has ended has no
             UDPTargetLinkValues.
             A message a transition sends goes only when the UDPTarget selects it
             (UDPTarget::messages).
             An event in a state with no transition for it changes no state of the link. The
             rules of 'CL-040-01' still act on it in open: a datagram that arrives raises its
             schema; a datagram that cannot be sent sets sendFailed; one that is sent
             clears it and sets lastSendMs; a UDPConfigured that keeps the UDPTarget's four
             settings gives the link the UDPTarget's new messages. What else goes on an open
             link (Decode, Clear, QSO Logged, Logged ADIF, a Status on a change) is sent by
             the rules of WstxUdpMessages::'CL-040-04', 'CL-040-07', 'CL-040-10' and
             'CL-112-05'. */
        ref part udp : UDPService;
        attribute udpTarget : UDPTarget {
            doc /* The UDPTarget as the configuration gives it: its four settings are those it
                 came with, its messages those of the latest UDPConfigured that keeps the
                 link. A UDPConfigured that ends the link leaves the messages as they were,
                 so its Close goes by the messages before the change. */ }
        attribute socketOpens : Boolean := false {
            doc /* True when the UDPTarget's socket opens with its settings. */ }
        attribute pulseDue : Boolean := false {
            doc /* True ProtocolValues::pulseSeconds after the link's last pulse; the opening
                 is its first. */ }
        attribute atStart : Boolean := false {
            doc /* True for a link that opens at UDPSending::started, false for one a later
                 UDPConfigured brings. */ }
        attribute endsLink : Boolean := false {
            doc /* True for a UDPConfigured that leaves the UDPTarget out or changes its
                 address, enabled, multicastTtl or multicastInterface. */ }

        entry action initial;
        state open;
        state disabled;
        state unavailable;

        transition openedAtStart first initial if udpTarget.enabled and socketOpens and atStart
            do action {
                send new Datagram(kind = OutboundMessage::heartbeat) via udp.udpTargets;
                send new Datagram(kind = OutboundMessage::status) via udp.udpTargets;
            }
            then open {
            doc /* The UDPTarget comes at UDPSending::started. The pulse at the opening, and
                 the Status of udp's start (WstxUdpMessages::'CL-040-07'). */ }
        transition opened first initial if udpTarget.enabled and socketOpens and not atStart
            do send new Datagram(kind = OutboundMessage::heartbeat) via udp.udpTargets
            then open {
            doc /* The UDPTarget comes in a UDPConfigured. The pulse at the opening; its first
                 Status comes with the next change (WstxUdpMessages::'CL-040-07'). */ }
        transition notOpened first initial if udpTarget.enabled and not socketOpens
            then unavailable {
            doc /* The UDPTarget comes, in a UDPConfigured or at UDPSending::started. */ }
        transition notEnabled first initial if not udpTarget.enabled then disabled {
            doc /* The UDPTarget comes, in a UDPConfigured or at UDPSending::started. */ }
        transition pulse first open accept when pulseDue
            do send new Datagram(kind = OutboundMessage::heartbeat) via udp.udpTargets
            then open;
        transition closed first open accept UDPConfigured via udp.control if endsLink
            do send new Datagram(kind = OutboundMessage::close) via udp.udpTargets then done {
            doc /* A changed UDPTarget comes again as a new link. */ }
        transition leftDisabled first disabled accept UDPConfigured via udp.control
            if endsLink then done;
        transition leftUnavailable first unavailable accept UDPConfigured via udp.control
            if endsLink then done;
        transition closedAtEnd first open accept StationRunEnds via udp.control
            do send new Datagram(kind = OutboundMessage::close) via udp.udpTargets then done;
    }

    verification <'TC-012-001'> 'The UDPTargets, their links and what each gets' {
        subject udp : UDPService;
        @CaseLevel { level = 3; }
        enum def UDPTargetAddress {
            enum unicast;
            enum multicastV4;
            enum multicastV6 {
                doc /* A group of scope 5, which may leave out the interface. */ }
        }
        enum def InterfaceGiven {
            enum none { doc /* No multicastInterface: the system chooses. */ }
            enum v4Address {
                doc /* Needs the address multicastV4: the IPv4 address of an interface of the
                     PC, through which the datagrams leave. */ }
            enum v6Index {
                doc /* Needs the address multicastV6: the index of an interface of the PC,
                     through which the datagrams leave. */ }
        }
        enum def StartOrder {
            enum together;
            enum contextLater {
                doc /* Needs the first UDPStationContext some time after the first
                     UDPConfigured: nothing is sent before it comes. */ }
        }
        enum def Selection { enum 'all'; enum statusAndClose; }
        enum def LinkTrigger {
            enum pulse; enum messagesOnly; enum settings;
            enum settingsDropClose {
                doc /* A UDPConfigured that changes the UDPTarget's multicastTtl and takes
                     close out of its messages: Close still goes, by the messages before. */ }
            enum removed; enum stationRunEnds;
        }
        enum def LoggingProgramEvent {
            enum none;
            enum higherSchema {
                doc /* A datagram udp can read, with a schema above the link's, from the
                     UDPTarget's address: a Replay, which udp does not answer. */ }
            enum higherSchemaElsewhere {
                doc /* The same from another address and with another Id: the schema is
                     raised. */ }
            enum lowerAfterHigher {
                doc /* A datagram with a higher schema, then one udp can read with a lower
                     one: the schema stays the higher. */ }
            enum unreadableFirst {
                doc /* A datagram udp cannot read, such as one with a schema above
                     ProtocolValues::schemaMax, then one with a higher schema it can read: the
                     second raises it. */ }
        }
        enum def LinkOpening {
            enum beforeMessages;
            enum afterMessages {
                doc /* Needs a DecodedMessage, a band change and a saved QSO before the UDPTarget
                     comes in a UDPConfigured. */ }
        }
        in address : UDPTargetAddress default UDPTargetAddress::unicast {
            ref varies :> udp.control.configuration.config.udpTargets.address; }
        in multicastInterface : InterfaceGiven default InterfaceGiven::none {
            ref varies :> udp.control.configuration.config.udpTargets.multicastInterface; }
        in startOrder : StartOrder default StartOrder::together {
            ref varies :> udp.control.context; }
        in enabled : Boolean default true {
            ref varies :> udp.control.configuration.config.udpTargets.enabled; }
        in selection : Selection default Selection::'all' {
            ref varies :> udp.control.configuration.config.udpTargets.messages; }
        in trigger : LinkTrigger default LinkTrigger::pulse {
            ref varies :> udp.control.configuration; ref variesToo :> udp.control.stationRunEnds; }
        in loggingProgramEvent : LoggingProgramEvent default LoggingProgramEvent::none {
            ref varies :> udp.udpTargets.received;
        }
        in opening : LinkOpening default LinkOpening::beforeMessages {
            ref varies :> udp.control.configuration.config.udpTargets; }
        in laterName : Boolean default false { ref varies :> udp.control.context.stationName; }
        assert constraint datagramNeedsLink {
            loggingProgramEvent == LoggingProgramEvent::none or enabled }
        assert constraint interfaceFitsAddress {
            (multicastInterface != InterfaceGiven::v4Address
                or address != UDPTargetAddress::multicastV6)
            and (multicastInterface != InterfaceGiven::v6Index
                or address != UDPTargetAddress::multicastV4) }
        objective { verify 'CL-040-01'; }
    }

    attribute def InstanceName {
        doc /* The name is the base, " - " and the station's name
             (UDPStationContext::stationName) as udp has it at station start, as WSJT-X's
             "WSJT-X - <rig name>"; udp adds nothing to it. A later station name changes
             Status' Configuration Name only. No two stations of the shack have the same name
             (WstxProfileAccess::ProfileConfig::displayName). */
        attribute base : String = "WSTX-Rust";
    }

    attribute def ProtocolValues {
        doc /* The values of the source's protocol that the source states only in its code. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: Network/MessageClient.cpp "
                + "(MessageClient::impl schema_, parse_message), Network/NetworkMessage.cpp "
                + "(Reader) and Network/NetworkMessage.hpp (NetworkMessage::pulse, "
                + "Builder::schema_number)";
        }
        attribute firstSchema : Integer = 2 {
            doc /* The header schema before a datagram on the link raises it (the client's
                 schema_ before the negotiation). */ }
        attribute schemaMax : Integer = 3 {
            doc /* The highest header schema (Builder::schema_number). The Reader refuses a
                 datagram of a higher one, and parse_message raises the client's schema_ only
                 to a higher one. */ }
        attribute pulseSeconds : Integer = 15 {
            doc /* The time from one pulse of a link to the next, in seconds
                 (NetworkMessage::pulse). */ }
    }
}
