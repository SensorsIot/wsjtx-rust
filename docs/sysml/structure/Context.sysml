package WstxContext {
    private import WstxTerms::Operator;
    private import WstxTerms::TimeServer;
    private import WstxTerms::OtherStation;
    private import SequenceFunctions::size;
    private import WstxShack::Shack;
    private import WstxRadioProperties::Radio;
    private import WstxOperatorInteraction::OperatorInteractionPort;
    private import WstxOperatorInteraction::OperatorInteraction;
    private import WstxMcpAgents::MCPPort;
    private import WstxMcpAgents::MCP;
    private import WstxStationLink::ProgramPort;
    private import WstxStationLink::ProgramLink;
    private import WstxCat::CATPort;
    private import WstxCat::CAT;
    private import WstxSoundDevice::SoundDevicePort;
    private import WstxSoundDevice::SoundDeviceLink;
    private import WstxFlexApi::FlexAPIPort;
    private import WstxFlexApi::FlexAPI;
    private import WstxUdpTargets::UDPPort;
    private import WstxUdpTargets::UDP;
    private import WstxPskReporter::PSKReporterPort;
    private import WstxPskReporter::PSKReporter;
    private import WstxPskReporter::PSKReporterCollectorPort;
    private import WstxPskReporter::PSKReporterCollector;
    private import WstxClubLog::ClubLogPort;
    private import WstxClubLog::ClubLog;
    private import WstxCountryFiles::CountryFilesPort;
    private import WstxCountryFiles::CountryFiles;
    private import WstxTimeSource::TimeSourcePort;
    private import WstxTimeSource::TimeSource;
    private import WstxQsoControl::FoxVerificationPort;
    private import WstxQsoControl::FoxVerificationLink;
    private import WstxBand::DialFrequencyHeardPort;
    private import WstxBand::HeardOnDialFrequency;
    private import WstxBand::DialFrequencyTransmittedPort;
    private import WstxBand::TransmittedOnDialFrequency;
    private import WstxStartup::AppWindowPort;
    private import WstxStartup::AppWindowLink;

    part def ShackEnvironment {
        doc /* The shack and what it exchanges messages with. An outside thing is a black
             box: the model has its port and its connection, and nothing of its
             inside. The part that owns the interface is the one its port is joined
             to. */
        part shack : Shack;

        part operator : Operator {
            doc /* The licensed person who operates the shack's stations through their
                 browsers. */
            port link : ~OperatorInteractionPort;
        }
        part agent[*] {
            doc /* A program that operates stations through their MCP. One for each program
                 that reaches the MCP endpoint of a station; it may reach several stations,
                 each at its own address, as a browser does. Its commands enter the station
                 through the supervisor, which says what an agent may give
                 (WstxStationAuthority::'CL-006-07'). Nothing arbitrates between agents: each
                 request is answered by itself, and the supervisor takes the commands one by
                 one. */
            port link : ~MCPPort;
            port http : ProgramPort {
                doc /* Its HTTP requests at the station's listener, and their answers. */ }
        }
        part catRadio[0..1] : Radio {
            doc /* A radio reached through its CAT serial link: the radio the profile of the
                 shack's one station of a radio through a SoundDevice names, which runs alone
                 on its PC (WstxRequirements::'FR-022'). Absent while the shack has no such
                 station, or its profile controls no radio by CAT. */
            port link : ~CATPort;
        }
        part flexRadio[0..1] : Radio {
            doc /* The shack's one FlexRadio, reached through its native API: the radio the
                 profiles of the shack's stations of a radio's native connection name, each
                 station a client of its own with one slice of it (WstxRequirements::'FR-022').
                 Absent while the shack has no such station. */
            port link : ~FlexAPIPort;
        }
        part soundDevice[0..1] {
            doc /* The input and output AudioEndpoints of a SoundDevice: those the profile of
                 the shack's one station of a radio through a SoundDevice names
                 (WstxRequirements::'FR-022'). Absent while the shack has no such station. */
            port link : ~SoundDevicePort;
        }
        assert constraint oneRadio {
            doc /* The shack has one radio: a radio through a SoundDevice, with catRadio where
                 its profile controls it by CAT, or one FlexRadio with its slices. Slices of
                 more than one FlexRadio are not offered. */
            size(flexRadio) == 0 or size(catRadio) + size(soundDevice) == 0
        }
        part udpTarget[*] {
            doc /* A configured UDPTarget of the WSJT-X UDP messages. A station sends to
                 every UDPTarget its operator configures; the logging program at a UDPTarget
                 of several stations tells them apart by the instance name
                 (WstxUdpSender::InstanceName). */
            port link : ~UDPPort;
        }
        part pskReporter[*] {
            doc /* A broker of PSK Reporter's feed of PSKSpots: the official one
                 (WstxFeedSession::FeedSession::brokerHost), or one a station names for
                 itself for tests (WstxHearing::PSKReporterHosts::broker). One for each broker
                 a station of the shack reaches; absent while no station has the feed on.
                 Each station reaches one broker at a time, the one WstxFeedSession::'CL-039-27'
                 chooses. Stations that reach the same broker each have a session of their own
                 there, with the client identifier CL-039-27 forms, so nothing arbitrates
                 them. */
            port link : ~PSKReporterPort;
        }
        part pskReporterCollector[*] {
            doc /* A collector of PSK Reporter's ReceptionReports: the official one
                 (WstxReceptionReports::ReceptionReportValues::collectorHost), or one a station
                 names for itself for tests (WstxHearing::PSKReporterHosts::collector). One for each
                 collector a station of the shack sends to; absent while no station sends
                 ReceptionReports. Each station sends to one collector at a time, the one
                 WstxReceptionReports::'CL-039-28' chooses. The ReceptionReports of stations that
                 send to the same collector each carry their receiver, and nothing answers
                 them, so nothing arbitrates them. */
            port link : ~PSKReporterCollectorPort;
        }
        part clubLog {
            doc /* The Club Log service that gives the most-wanted list. All the shack's
                 stations share it: each query is answered on its own, so nothing
                 arbitrates them. */
            port link : ~ClubLogPort;
        }
        part countryFiles {
            doc /* country-files.com, which gives the newest CountryFile of AD1C. All the
                 shack's stations share it: each query is answered on its own, so nothing
                 arbitrates them. */
            port link : ~CountryFilesPort;
        }
        part timeServer[*] : TimeServer {
            doc /* An SNTP time server of the clock's list
                 (WstxStationClock::TimeServerCheck), asked in the order of the list
                 until one answers validly. All the shack's stations share the servers:
                 each request is answered on its own, so nothing arbitrates them. */
            port link : ~TimeSourcePort;
        }
        part foxVerifier {
            doc /* The service that checks a Fox's code, at QSOShared::foxVerificationURL
                 (www.9dx.cc by default). All the shack's stations share it: each query is
                 answered on its own, so nothing arbitrates them. */
            port link : ~FoxVerificationPort;
        }
        part stationOnAir[*] : OtherStation {
            doc /* An OtherStation on the DialFrequency: one whose messages a station of the
                 shack hears or which hears the messages of one. No wire reaches it: its two
                 interfaces are carried over the connections to the SoundDevice and to the
                 radio. All of them share the two ends at a station of the shack:
                 Rx control hears every one it decodes in a period, and what Tx control
                 transmits reaches every one that receives it, so nothing arbitrates them. */
            port transmission : ~DialFrequencyHeardPort;
            port reception : ~DialFrequencyTransmittedPort;
        }
        part pcBrowsers {
            doc /* The browsers of the PC the shack's stations run on: Microsoft Edge and the
                 default browser, which open a station's app window (WstxStartup::'CL-005-09'):
                 the browser window without tabs, address bar or toolbars of
                 WstxOperatingScreen::'CL-103-01'. Each station opens its own app window; each
                 opening is answered on its own, so nothing arbitrates them. */
            port link : ~AppWindowPort;
        }

        interface operatorLink : OperatorInteraction
            connect shack.ownStations.frontend.browsers.operator to operator.link;
        interface agentLink : MCP connect shack.ownStations.backend.mcp.agent to agent.link;
        interface agentHttp : ProgramLink
            connect agent.http to shack.ownStations.backend.web.programs {
            doc /* One connection for each agent. They share the end at web, and each
                 request is answered on its own. This is the wire the interface with mcp
                 (agentLink) is carried over. */ }
        interface catLink : CAT connect shack.ownStations.backend.catAdapter.radio to catRadio.link;
        interface soundDeviceLink : SoundDeviceLink
            connect shack.ownStations.backend.audioAdapter.soundDevice to soundDevice.link;
        interface flexAPILink : FlexAPI
            connect shack.ownStations.backend.flexAdapter.radio to flexRadio.link;
        interface udpLink : UDP connect shack.ownStations.backend.udp.udpTargets to udpTarget.link;
        interface pskReporterLink : PSKReporter
            connect shack.ownStations.backend.pskSpots.pskReporter to pskReporter.link;
        interface pskReporterCollectorLink : PSKReporterCollector
            connect shack.ownStations.backend.pskSpots.collector to pskReporterCollector.link;
        interface clubLogLink : ClubLog
            connect shack.ownStations.backend.profile.clubLog to clubLog.link;
        interface countryFilesLink : CountryFiles
            connect shack.ownStations.backend.profile.countryFiles to countryFiles.link;
        interface timeSourceLink : TimeSource
            connect shack.ownStations.backend.clock.timeSource to timeServer.link;
        interface foxVerificationLink : FoxVerificationLink
            connect shack.ownStations.backend.operating.qso.foxVerification to foxVerifier.link;
        interface heardOnDialFrequency : HeardOnDialFrequency
            connect shack.ownStations.backend.rxControl.dialFrequency
            to stationOnAir.transmission;
        interface transmittedOnDialFrequency : TransmittedOnDialFrequency
            connect shack.ownStations.backend.txControl.dialFrequency to stationOnAir.reception;
        interface appWindowLink : AppWindowLink
            connect shack.ownStations.backend.supervisor.appWindow to pcBrowsers.link;
    }

    part context : ShackEnvironment;
}
