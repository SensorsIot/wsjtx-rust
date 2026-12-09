package WstxModesPart {
    private import WstxTerms::Service;
    private import ScalarValues::*;
    private import WstxModeProcessing::ReceiveProcessing;
    private import WstxModeProcessing::EncodeProcessing;
    private import WstxModeProcessing::PackProcessing;
    private import WstxModelBindings::ImplementedIn;

    part def OperatingModeFunctions :> Service {
        doc /* The FT8 and FT4 protocol functions of the station, which its requirements
             name by what they do: the decoder finds the transmissions in the audio of a
             period, the payload reader turns each payload into a message with its fields,
             and the encoder turns a text into a message and a message into its waveform.
             It cannot be not ready, so it reports no readiness: it takes every item it
             is given. */
        @ImplementedIn {
            module = "server/src/modes/decoder/mod.rs; server/src/modes/decoder/payload.rs; "
                + "server/src/modes/decoder/search.rs; server/src/modes/decoder/subtraction.rs; "
                + "server/src/lib.rs; server/src/modes/decoder/apriori.rs; "
                + "server/src/modes/decoder/baseband.rs; server/src/modes/decoder/bitmetrics.rs; "
                + "server/src/modes/decoder/channel.rs; server/src/modes/decoder/coarse_ft4.rs; "
                + "server/src/modes/decoder/fit.rs; server/src/modes/decoder/hashes.rs; "
                + "server/src/modes/decoder/history.rs; server/src/modes/decoder/parallel.rs; "
                + "server/src/modes/decoder/physical_ft4.rs; "
                + "server/src/modes/decoder/physical_sync.rs; server/src/modes/decoder/snr.rs; "
                + "server/src/modes/decoder/synchronization.rs; "
                + "server/src/modes/decoder/waveform.rs; server/src/modes/playback/windows.rs; "
                + "server/src/modes/transmit/mod.rs; server/src/modes/transmit/waveform.rs; "
                + "server/src/modes/transmit/pack.rs";
        }
        attribute pcLogicalProcessors : Integer {
            doc /* The logical processors of the PC on which the station runs, which its
                 ProcessingResults do not depend on (CL-057-02). */ }
        port rxControl : ~ReceiveProcessing {
            doc /* ReceiveService: the audio of a period to decode, and the
                 ProcessingResults. */ }
        port encode : ~EncodeProcessing {
            doc /* TransmitService: the messages to encode, and their waveforms. */ }
        port pack : ~PackProcessing {
            doc /* QSOService: the texts of the messages it prepares, and their packed
                 messages. */ }
    }
}
