package WstxSpotsPart {
    private import WstxTerms::Service;
    private import WstxHearing::HeardByPort;
    private import WstxHearing::OtherStationHearingPort;
    private import WstxHearing::PSKSpotsControlPort;
    private import WstxHearing::PSKSpotsConfig;
    private import WstxPskReporter::PSKReporterPort;
    private import WstxPskReporter::PSKReporterCollectorPort;
    private import WstxDecodedMessages::DecodedMessagesPort;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    part def PSKSpotsService :> Service {
        doc /* Tells OwnStation who hears it. It reads the PSKSpots of the PSK Reporter feed
             for the shack's callsign and for the OtherStation of the QSO in progress, and
             tells ranking which OtherStations hear OwnStation, and AutoOperation and the
             supervisor what that OtherStation hears. It sends the OtherStations OwnStation
             decodes to PSK Reporter (WstxReceptionReports::'CL-039-28'). */
        @ImplementedIn { module = "server/src/spots/pskr.rs"; }
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute config : PSKSpotsConfig {
            doc /* Its configuration, as the last PSKSpotsConfiguration gave it. */ }
        port control : ~PSKSpotsControlPort {
            doc /* The supervisor: the configuration and the station's context; the state of
                 the feed. */ }
        port heardBy : HeardByPort { doc /* Ranking. */ }
        port otherStationHearing : OtherStationHearingPort { doc /* AutoOperation and the
                                                                  supervisor. */ }
        port pskReporter : PSKReporterPort { doc /* The PSK Reporter broker. */ }
        port collector : PSKReporterCollectorPort {
            doc /* PSK Reporter's collector of ReceptionReports. */ }
        port decodedMessages : ~DecodedMessagesPort {
            doc /* Rx control: the DecodedMessages, from which spots sends the OtherStations
                 decoded to PSK Reporter. A PeriodSpan and ReceiveReadiness change nothing in
                 spots. */ }
    }
}
