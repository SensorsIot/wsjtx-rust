package WstxSupervisorPart {
    private import WstxStationCommands::StationOperations;
    private import WstxStationCommands::AgentOperations;
    private import WstxStationCommands::SupervisorRecords;
    private import WstxProfileAccess::ProfileAccess;
    private import WstxCountryFileControl::CountryFilePort;
    private import WstxReceiveControl::ReceiveControlPort;
    private import WstxTransmitControl::TransmitControlPort;
    private import WstxQsoControl::QSOControlPort;
    private import WstxRankingControl::RankingControlPort;
    private import WstxAutoControl::AutoControlPort;
    private import WstxLogControl::LogControlPort;
    private import WstxHearing::PSKSpotsControlPort;
    private import WstxHearing::OtherStationHearingPort;
    private import WstxUdpControl::UDPControlPort;
    private import WstxStrategies::OperatingStrategiesPort;
    private import WstxRadioControl::RadioControl;
    private import WstxFlexControl::NativeControlPort;
    private import WstxAudioControl::CaptureControlPort;
    private import WstxAudioControl::OutputControlPort;
    private import WstxAudioControl::EndpointListPort;
    private import WstxStationTime::ClockStatusPort;
    private import WstxWebControl::WebControlPort;
    private import WstxStartup::AppWindowPort;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    part def Supervisor {
        doc /* is: The one part that starts and stops the others and passes on the operator's
                   commands.
               limits: It starts and ends the StationRun, holds the operating selection and
                   gives every function its configuration and context. It passes on the
                   agents' commands as well, and the reads of the operator and the agents,
                   each to the function it belongs to. */
        @ImplementedIn {
            module = "server/src/supervisor/selection.rs; server/src/supervisor/selection_http.rs; "
                + "server/src/supervisor/operating_selection.rs; "
                + "server/src/supervisor/receive_startup.rs";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute records : SupervisorRecords {
            doc /* Its records, as the last SavedMemory of the profile gave them. */ }
        port webOperations : ~StationOperations {
            doc /* The operator's commands and reads through web; the answers, the views and
                 the station's readiness out. */ }
        port mcpOperations : ~AgentOperations {
            doc /* The agents' commands and reads, and each AgentActive, through mcp; the
                 answers, the views, the station's readiness and mcp's context out. */ }
        port profile : ProfileAccess {
            doc /* The profile: the open, the saves and the records. */ }
        port countryFile : ~CountryFilePort {
            doc /* The CountryFile: its status and the DXCCEntity of a callsign. */ }
        port rxControl : ReceiveControlPort {
            doc /* Rx control: its configuration and context, the reads, and what it
                 reports. */ }
        port txControl : TransmitControlPort {
            doc /* Tx control: its configuration and context, its commands, the end of the
                 StationRun, and what it reports. */ }
        port qso : QSOControlPort {
            doc /* Qso: its configuration and context, its commands, and what it reports. */ }
        port ranking : RankingControlPort {
            doc /* Ranking: its configuration and context, its commands and reads, and what
                 it reports. */ }
        port auto : AutoControlPort {
            doc /* Auto: its context, its switch, and what it reports. */ }
        port operatingStrategies : OperatingStrategiesPort {
            doc /* operatingStrategies: the saved OperatingStrategies, the choice of the active
                 one (SelectOperatingStrategy), the read of the contests, and their answers and
                 views. */ }
        port log : LogControlPort {
            doc /* The log: its context, its commands and reads, and what it reports. */ }
        port pskSpots : PSKSpotsControlPort {
            doc /* pskSpots: its configuration and context, and what it reports. */ }
        port hearing : ~OtherStationHearingPort {
            doc /* What the OtherStation of the QSO in progress hears
                 (WstxHearing::OtherStationHearingAnswer), read for the station's read of it. */ }
        port udp : UDPControlPort {
            doc /* Udp: its configuration and the station's context, the end of the
                 StationRun, the reads, and what it reports. */ }
        port control : RadioControl {
            doc /* Radio control: its configuration, records and wanted dial, its commands,
                 the end of the StationRun, and what it reports. */ }
        port native : NativeControlPort {
            doc /* The adapter of a radio's native network connection: the intent, the tune
                 and the end of the StationRun out; the session's status and the answers in. */ }
        port audioCapture : ~CaptureControlPort {
            doc /* The capture of audio: its context, and what it reports. */ }
        port audioOutput : ~OutputControlPort {
            doc /* The output of audio: its context. */ }
        port audioEndpoints : ~EndpointListPort {
            doc /* The endpoint list of audio: its context and records, the reads, and what
                 it reports. */ }
        port clock : ~ClockStatusPort {
            doc /* The clock: the station's own callsign, the reads, and what it reports. */ }
        port web : WebControlPort {
            doc /* Web: its context, its listener, the end of the StationRun, and what it
                 reports. */ }
        port appWindow : AppWindowPort {
            doc /* The browsers of the PC: the opening of the station's app window out, its
                 answer in (WstxStartup::'CL-005-09'). */ }
    }
}
