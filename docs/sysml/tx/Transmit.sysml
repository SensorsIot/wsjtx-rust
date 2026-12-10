package WstxTxPart {
    private import WstxTerms::Service;
    private import ScalarValues::*;
    private import WstxTransmitControl::TransmitControlPort;
    private import WstxTransmitControl::TransmitConfig;
    private import WstxOperatingChain::MessageToSendPort;
    private import WstxModeProcessing::EncodeProcessing;
    private import WstxAudioStreams::Playback;
    private import WstxStationTime::StationTimePort;
    private import WstxKeying::Keying;
    private import WstxBand::DialFrequencyTransmittedPort;
    private import WstxModelBindings::ImplementedIn;

    part def TransmitService :> Service {
        doc /* The station's Tx control: the transmitter state, the requests of
             the QSO on the air, the Tune tone and the audio drive. It knows neither
             the radio type nor the output AudioEndpoint. */
        @ImplementedIn {
            module = "server/src/transmit/service.rs; server/src/transmit/schedule.rs; "
                + "server/src/transmit/transmit_http.rs; server/src/transmit/radio_level.rs";
        }
        attribute config : TransmitConfig {
            doc /* Its configuration, as the last TransmitSetup gave it. */ }
        port operations : ~TransmitControlPort {
            doc /* The supervisor: Halt, FindLevel, the station's facts and the
                 configuration. */ }
        port qso : ~MessageToSendPort {
            doc /* Qso: its requests and their withdrawal, and the Tune tone. */ }
        port encode : EncodeProcessing {
            doc /* The part operatingModes: the waveform of a message. */ }
        port audio : Playback { doc /* The output of audio: the TransmissionAudio. */ }
        port control : Keying {
            doc /* Radio control: the key, the release, the check, the meters and its
                 readiness. */ }
        port time : ~StationTimePort { doc /* The clock: StationTime and its readiness. */ }
        port dialFrequency : DialFrequencyTransmittedPort {
            doc /* The stations on the DialFrequency: the messages transmitted. */ }
    }
}
