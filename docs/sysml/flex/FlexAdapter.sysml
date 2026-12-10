package WstxFlexAdapterPart {
    private import WstxTerms::Adapter;
    private import WstxFlexControl::NativeControlPort;
    private import WstxAudioStreams::CaptureSamples;
    private import WstxFlexApi::FlexAPIPort;
    private import WstxModelBindings::ImplementedIn;

    part def FlexAdapter :> Adapter {
        doc /* The station's connection to the shack's FlexRadio over the radio's own network
             API, on a profile of that connection: it keeps one session at a time with the
             radio as a client of its own, with one slice and one receive stream, gives the
             stream to audio, tunes the slice for the part that uses its control port, and
             reports the status of the session. It is the only part of the station that knows the
             radio's API. Nothing of its receive session keys the radio (CL-013-05); the
             keying of the radio for radio control is CL-013-09's. */
        @ImplementedIn {
            module = "server/src/flexAdapter/mod.rs; server/src/flexAdapter/session.rs; "
                + "server/src/flexAdapter/wire.rs";
        }
        port control : ~NativeControlPort {
            doc /* The part that uses the adapter: the NativeAssignment, the tune, the
                 NewAttempt and the end of the StationRun in; the session's status and the
                 answers out. */ }
        port samples : CaptureSamples {
            doc /* Audio's capture: the input's status, the format and the packets. */ }
        port radio : FlexAPIPort { doc /* The FlexRadio. */ }
    }
}
