package WstxRxPart {
    private import WstxTerms::Service;
    private import ScalarValues::*;
    private import WstxReceiveControl::ReceiveControlPort;
    private import WstxReceiveControl::ReceiveConfig;
    private import WstxAudioStreams::ReceiveSamples;
    private import WstxModeProcessing::ReceiveProcessing;
    private import WstxDecodedMessages::DecodedMessagesPort;
    private import WstxDisplayData::DisplayDataPort;
    private import WstxStationTime::StationTimePort;
    private import WstxStationTime::StationsHeardPort;
    private import WstxBand::DialFrequencyHeardPort;
    private import WstxModelBindings::ImplementedIn;

    part def ReceiveService :> Service {
        doc /* Rx control, the function of the station that receives: spectrum rows and
             DecodedMessages of the receive stream. It runs while the station runs; it is ready or
             not ready. */
        @ImplementedIn {
            module = "server/src/receive/recording.rs; server/src/receive/receive.rs; "
                + "server/src/receive/spectrum.rs; server/src/receive/receive_diagnostics.rs; "
                + "server/src/receive/receive_http.rs; server/src/receive/receive_job.rs; "
                + "server/src/receive/live_receive.rs; server/src/receive/spectrum_rows.rs";
        }
        attribute config : ReceiveConfig {
            doc /* Its configuration, as the last ReceiveConfiguration gave it. */ }
        port control : ~ReceiveControlPort {
            doc /* The supervisor: the configuration, the reads, and Rx control's status. */ }
        port audio : ~ReceiveSamples { doc /* The capture of audio: the receive stream. */ }
        port processing : ReceiveProcessing { doc /* The operatingModes part: the decoder. */ }
        port decodedMessages : DecodedMessagesPort { doc /* The consumers of the DecodedMessages. */
                                                          }
        port display : DisplayDataPort { doc /* The consumers of the spectrum rows. */ }
        port time : ~StationTimePort {
            doc /* The clock: StationTime. A ClockReadiness changes nothing in Rx control. */ }
        port heard : StationsHeardPort { doc /* The clock: the stations heard. */ }
        port dialFrequency : DialFrequencyHeardPort {
            doc /* The stations on the band: the messages heard. */ }
    }
}
