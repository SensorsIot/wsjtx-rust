package WstxAudioPart {
    private import WstxTerms::Service;
    private import ScalarValues::*;
    private import WstxAudioControl::CaptureControlPort;
    private import WstxAudioControl::OutputControlPort;
    private import WstxAudioControl::EndpointListPort;
    private import WstxAudioControl::AudioConfig;
    private import WstxAudioControl::AudioRecords;
    private import WstxAudioStreams::ReceiveSamples;
    private import WstxAudioStreams::Playback;
    private import WstxAudioStreams::CaptureAccess;
    private import WstxAudioStreams::OutputAccess;
    private import WstxAudioStreams::EndpointAccess;
    private import WstxAudioStreams::CaptureSamples;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    part def AudioService :> Service {
        doc /* The audio of the station: the capture, the output and the endpoint list.
             It has no behaviour and no port of its own; each of its three parts is
             joined to the rest of the station through its own ports. */
        @BuildStatus { build = ImplementationStatus::partial; }
        part capture : AudioCapture;
        part output : AudioOutput;
        part endpoints : AudioEndpoints;
    }

    part def AudioCapture :> Service {
        doc /* The capture: it turns the packets of the profile's radio connection into
             the receive stream and keeps that stream tied to the PCClock.
             The packets come from one of two connections, by the profile's ConnectionType:
             the SoundDevice of a radio on USB, through the audio adapter, or the native
             network connection of a radio, through its own adapter. The receive stream
             is the same for both. It keeps the connection to the input AudioEndpoint and
             reports its status. */
        @ImplementedIn { module = "server/src/audio/audio.rs; server/src/audio/source.rs"; }
        attribute inputAudioEndpoint : String[0..1] {
            doc /* The AudioEndpoint in use: the input AudioEndpoint of the AudioContext the
                 capture took up last (AudioConfig::inputAudioEndpoint); absent while none
                 is named. */ }
        port control : CaptureControlPort {
            doc /* The supervisor: the configuration and the NewAttempt. */ }
        port rxControl : ReceiveSamples { doc /* Rx control: the receive stream. */ }
        port soundDevice : ~CaptureAccess {
            doc /* The audio adapter: the input AudioEndpoint of a SoundDevice. */ }
        port native : ~CaptureSamples {
            doc /* The adapter of a radio's native network connection. */ }
    }

    part def AudioOutput :> Service {
        doc /* The output: it plays the TransmissionAudio on the SoundDevice. It keeps
             the connection to the output AudioEndpoint and reports its status. */
        @ImplementedIn { module = "server/src/audio/playback.rs"; }
        attribute outputAudioEndpoint : String[0..1] {
            doc /* The AudioEndpoint in use: the output AudioEndpoint of the AudioContext the
                 output took up last (AudioConfig::outputAudioEndpoint); absent while none
                 is named. */ }
        port control : OutputControlPort {
            doc /* The supervisor: the configuration and the NewAttempt. */ }
        port txControl : ~Playback { doc /* Tx control: the TransmissionAudio to play. */ }
        port soundDevice : ~OutputAccess {
            doc /* The audio adapter: the output AudioEndpoint of a SoundDevice. */ }
    }

    part def AudioEndpoints :> Service {
        doc /* The endpoint list: it names the AudioEndpoints of the PC for the
             operator's choice. It opens none. */
        @ImplementedIn {
            module = "server/src/radioControl/radio_setup.rs; server/src/radioControl/setup.rs";
        }
        attribute config : AudioConfig {
            doc /* The configuration, as the last AudioContext gave it. */ }
        attribute records : AudioRecords {
            doc /* Its records, as the last AudioMemory of the supervisor gave them. */ }
        port control : EndpointListPort {
            doc /* The supervisor: the request for the list and the records. */ }
        port soundDevice : ~EndpointAccess {
            doc /* The audio adapter: the AudioEndpoints of the PC. */ }
    }
}
