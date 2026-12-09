package WstxShack {
    private import WstxTerms::Station;
    private import SequenceFunctions::size;
    private import WstxBrowserClientPart::BrowserClient;
    private import WstxSupervisorPart::Supervisor;
    private import WstxWebPart::WebAdapter;
    private import WstxMcpPart::MCPAdapter;
    private import WstxProfilePart::ProfileService;
    private import WstxRxPart::ReceiveService;
    private import WstxModesPart::OperatingModeFunctions;
    private import WstxClockPart::ClockService;
    private import WstxTxPart::TransmitService;
    private import WstxOperatingPart::OperatingService;
    private import WstxLogPart::LogService;
    private import WstxSpotsPart::PSKSpotsService;
    private import WstxUdpPart::UDPService;
    private import WstxAudioPart::AudioService;
    private import WstxAudioAdapter::AudioAdapter;
    private import WstxRadioPart::RadioService;
    private import WstxRadioPart::CATAdapter;
    private import WstxFlexAdapterPart::FlexAdapter;
    private import WstxStationLink::StationLink;
    private import WstxStationCommands::StationCommands;
    private import WstxStationCommands::AgentCommands;
    private import WstxMcpAgents::MCPCarriage;
    private import WstxUdpControl::UDPControl;
    private import WstxWebControl::WebControl;
    private import WstxProfileAccess::ProfileAccessLink;
    private import WstxCountryFileControl::CountryFileLink;
    private import WstxReceiveControl::ReceiveControl;
    private import WstxTransmitControl::TransmitControl;
    private import WstxQsoControl::QSOControl;
    private import WstxRankingControl::RankingControl;
    private import WstxAutoControl::AutoControl;
    private import WstxLogControl::LogControl;
    private import WstxLogControl::NewestLogRecordLink;
    private import WstxAudioControl::CaptureControl;
    private import WstxAudioControl::OutputControl;
    private import WstxAudioControl::EndpointListControl;
    private import WstxRadioControl::StationRadioControl;
    private import WstxRadioControl::RadioAccessLink;
    private import WstxFlexControl::NativeControl;
    private import WstxKeying::KeyingLink;
    private import WstxAudioStreams::CaptureAccessLink;
    private import WstxAudioStreams::OutputAccessLink;
    private import WstxAudioStreams::EndpointAccessLink;
    private import WstxAudioStreams::CaptureSamplesLink;
    private import WstxAudioStreams::ReceiveSamplesLink;
    private import WstxAudioStreams::PlaybackLink;
    private import WstxModeProcessing::ReceiveProcessingLink;
    private import WstxModeProcessing::EncodeProcessingLink;
    private import WstxModeProcessing::PackProcessingLink;
    private import WstxDecodedMessages::DecodedMessages;
    private import WstxDisplayData::DisplayData;
    private import WstxHearing::HeardByLink;
    private import WstxHearing::OtherStationHearingLink;
    private import WstxHearing::PSKSpotsControl;
    private import WstxStrategies::OperatingStrategiesControl;
    private import WstxStationTime::StationTimeLink;
    private import WstxStationTime::ClockStatusLink;
    private import WstxStationTime::StationsHeard;
    private import WstxOperatingChain::MessageToSend;
    private import WstxOperatingChain::CompletedQSOLink;
    private import WstxOperatingChain::LoggedQSOLink;
    private import WstxOperatingChain::LogbookRecordsLink;

    doc /* The shack and its stations: their parts and how they are joined. */

    part def Shack {
        doc /* is: Everything of one operator on one PC - all his OwnStations, each with its own
             profile.
             for: To operate QSOs message by message until each is QSOCompleted and logged -
             by the operator in a browser, by an agent through MCP, or by AutoOperation, which
             calls the stations ranking puts first or transmits CQ - at up to six stations side
             by side on one PC; and to keep the logbook, filled from another logging program's
             ADIF file and given out as an ADIF or a Cabrillo file.
             limits: One station of a radio through a SoundDevice, or stations that are slices
             of one FlexRadio (WstxRequirements::'FR-022'). No connection joins one station to
             another: what the stations share stands in the shack's folder
             (WstxProfileDocument::ShackFolder).
             source: ours */
        part ownStations[*] : OwnStation {
            doc /* One for the radio through a SoundDevice, or one for each slice of the
                 shack's FlexRadio, that the shack operates. Six side by side are promised;
                 nothing limits their number (WstxRequirements::'FR-022'). */ }
    }

    part def OwnStation :> Station {
        doc /* is: Our station - one radio, or one slice of a FlexRadio, and the program that
             operates it with its UI, with one profile.
             source: ours */
        part frontend : Frontend;
        part backend : Backend;
        interface browserStation : StationLink
            connect frontend.browsers.station to backend.web.client {
            doc /* One connection for each browser window. They share the end at web;
                 each request is answered on its own connection and nothing arbitrates
                 between them, since their commands enter the station through the
                 supervisor, which checks them one after the other
                 (WstxStationAuthority::'CL-006-07'). */ }
    }

    part def Frontend {
        doc /* is: Everything of OwnStation that runs in the browser: its browser clients. A
             ContainerPart. */
        part browsers[*] : BrowserClient {
            doc /* One for each open browser window of the station. */ }
    }

    part def Backend {
        doc /* is: Everything of OwnStation that runs as one program on the PC: its functions
             and their connections. A ContainerPart.
             Six ends are shared by several connections: clock.time, rxControl.decodedMessages,
             rxControl.display, log.logged, pskSpots.otherStationHearing and
             profile.countryFile.
             rxControl.decodedMessages, rxControl.display and log.logged carry out items only, so
             nothing has to arbitrate them;
             clock.time takes a ReadTime, pskSpots.otherStationHearing a
             ReadOtherStationHearing and profile.countryFile a DXCCEntityRequest and a
             NearestDXCCEntityRequest on each of its connections and answers each on the
             connection that asked, the answer naming its request.
             clock.time gives its ClockReadiness, and profile.countryFile its ProfileReadiness
             and CountryFileStatus, on each of its connections. */

        part supervisor : Supervisor;
        part web : WebAdapter;
        part mcp : MCPAdapter;
        part profile : ProfileService;
        part rxControl : ReceiveService;
        part operatingModes : OperatingModeFunctions;
        part clock : ClockService;
        part txControl : TransmitService;
        part operating : OperatingService;
        part log : LogService;
        part pskSpots : PSKSpotsService;
        part udp : UDPService;
        part audio : AudioService;
        part radioControl : RadioService;
        part flexAdapter[0..1] : FlexAdapter {
            doc /* It gives the capture its packets (audio.capture.native) and takes the
                 supervisor's native control (supervisor.native). */
        }
        part audioAdapter : AudioAdapter {
            doc /* Present on every profile; on a profile that uses a FlexRadio through its
                 native API no AudioEndpoint is opened through it. */
        }
        part catAdapter[0..1] : CATAdapter {
            doc /* It opens the radio's serial port for radio control (radioControl.backend). */
        }
        assert constraint oneRadioAdapter {
            doc /* Each profile has exactly one of catAdapter and flexAdapter: catAdapter on
                 a profile of the connection through a SoundDevice
                 (WstxProfileAccess::ConnectionType::'standard'), flexAdapter on a profile of
                 a radio's native connection (ConnectionType::nativeFlex). Without
                 flexAdapter nothing is joined to audio.capture.native and supervisor.native;
                 without catAdapter radio control opens no serial port. */
            size(catAdapter) + size(flexAdapter) == 1
        }

        interface webOperations : StationCommands
            connect web.supervisor to supervisor.webOperations;
        interface mcpOperations : AgentCommands
            connect mcp.supervisor to supervisor.mcpOperations;
        interface mcpCarriage : MCPCarriage connect web.mcp to mcp.listener;
        interface profileContext : ProfileAccessLink connect supervisor.profile to profile.context;
        interface rankingCountryFile : CountryFileLink
            connect operating.ranking.countryFile to profile.countryFile;
        interface supervisorCountryFile : CountryFileLink
            connect supervisor.countryFile to profile.countryFile;
        interface supervisorRxControl : ReceiveControl
            connect supervisor.rxControl to rxControl.control;
        interface supervisorTxControl : TransmitControl
            connect supervisor.txControl to txControl.operations;
        interface qsoOperations : QSOControl connect supervisor.qso to operating.qso.operations;
        interface supervisorRanking : RankingControl
            connect supervisor.ranking to operating.ranking.control;
        interface supervisorAuto : AutoControl connect supervisor.auto to operating.auto.control;
        interface supervisorOperatingStrategies : OperatingStrategiesControl
            connect supervisor.operatingStrategies to operating.operatingStrategies.control;
        interface supervisorLog : LogControl connect supervisor.log to log.control;
        interface supervisorRadioControl : StationRadioControl
            connect supervisor.control to radioControl.supervisor;
        interface captureControl : CaptureControl
            connect supervisor.audioCapture to audio.capture.control;
        interface outputControl : OutputControl
            connect supervisor.audioOutput to audio.output.control;
        interface audioEndpointList : EndpointListControl
            connect supervisor.audioEndpoints to audio.endpoints.control;
        interface udpControl : UDPControl connect supervisor.udp to udp.control;
        interface webControl : WebControl connect supervisor.web to web.control;
        interface supervisorPSKSpots : PSKSpotsControl connect supervisor.pskSpots
            to pskSpots.control;
        interface clockStatus : ClockStatusLink connect clock.status to supervisor.clock;

        interface timeRxControl : StationTimeLink connect clock.time to rxControl.time;
        interface timeTxControl : StationTimeLink connect clock.time to txControl.time;
        interface timeQSO : StationTimeLink connect clock.time to operating.qso.time;
        interface timeOperatingStrategies : StationTimeLink
            connect clock.time to operating.operatingStrategies.time;
        interface timeRanking : StationTimeLink connect clock.time to operating.ranking.time;
        interface timeWeb : StationTimeLink connect clock.time to web.time;
        interface timeUDP : StationTimeLink connect clock.time to udp.time;
        interface stationsHeard : StationsHeard connect rxControl.heard to clock.heard;

        interface inputAudioEndpoint : CaptureAccessLink
            connect audio.capture.soundDevice to audioAdapter.capture;
        interface outputAudioEndpoint : OutputAccessLink
            connect audio.output.soundDevice to audioAdapter.output;
        interface audioEndpointReading : EndpointAccessLink
            connect audio.endpoints.soundDevice to audioAdapter.list;
        interface nativeSamples : CaptureSamplesLink
            connect audio.capture.native to flexAdapter.samples;
        interface rxControlSamples : ReceiveSamplesLink
            connect audio.capture.rxControl to rxControl.audio;
        interface txControlAudio : PlaybackLink
            connect txControl.audio to audio.output.txControl;
        interface rxControlModem : ReceiveProcessingLink connect rxControl.processing
            to operatingModes.rxControl;
        interface encodeModem : EncodeProcessingLink connect txControl.encode
            to operatingModes.encode;
        interface packQSO : PackProcessingLink connect operating.qso.pack to operatingModes.pack;

        interface decodedMessagesRanking : DecodedMessages connect rxControl.decodedMessages
            to operating.ranking.decodedMessages;
        interface decodedMessagesAuto : DecodedMessages connect rxControl.decodedMessages
            to operating.auto.decodedMessages;
        interface decodedMessagesQSO : DecodedMessages connect rxControl.decodedMessages
            to operating.qso.decodedMessages;
        interface decodedMessagesUDP : DecodedMessages connect rxControl.decodedMessages
            to udp.decodedMessages;
        interface decodedMessagesSpots : DecodedMessages connect rxControl.decodedMessages
            to pskSpots.decodedMessages;
        interface displayWeb : DisplayData connect rxControl.display to web.display;
        interface displayQSO : DisplayData connect rxControl.display to operating.qso.display;

        interface qsoTxControl : MessageToSend
            connect operating.qso.txControl to txControl.qso;
        interface completedQSO : CompletedQSOLink
            connect operating.qso.completed to log.completed;
        interface loggedQSO : LoggedQSOLink connect log.logged to udp.logged;
        interface newestLogRecord : NewestLogRecordLink connect log.newestRecord
            to udp.newestRecord;
        interface loggedRanking : LoggedQSOLink connect log.logged to operating.ranking.logged;
        interface logbookRecords : LogbookRecordsLink
            connect log.logbookRecords to operating.ranking.logbookRecords;
        interface heardByRanking : HeardByLink connect pskSpots.heardBy
            to operating.ranking.hearing;
        interface otherStationHearingAuto : OtherStationHearingLink
            connect pskSpots.otherStationHearing to operating.auto.hearing;
        interface otherStationHearingSupervisor : OtherStationHearingLink
            connect pskSpots.otherStationHearing to supervisor.hearing;

        interface keying : KeyingLink
            connect txControl.control to radioControl.txControl {
            doc /* Tx control keys the radio through it only for a TransmitRequest it admits and
                 for the Tune tone of a SetTune that switches on or of a FindLevel; nothing
                 else switches the transmitter on. */ }
        interface nativeControl : NativeControl
            connect supervisor.native to flexAdapter.control;
        interface serialAccess : RadioAccessLink
            connect radioControl.backend to catAdapter.serial;
    }
}
