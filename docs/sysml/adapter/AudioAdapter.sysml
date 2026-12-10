package WstxAudioAdapter {
    private import WstxTerms::Limits;
    private import WstxTerms::Adapter;
    private import ScalarValues::*;
    private import WstxAudioStreams::CaptureAccess;
    private import WstxAudioStreams::OutputAccess;
    private import WstxAudioStreams::EndpointAccess;
    private import WstxSoundDevice::SoundDevicePort;
    private import WstxSoundDevice::Encoding;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    part def AudioAdapter :> Adapter {
        doc /* Joins audio to the AudioEndpoints of the PC: it lists them, opens the one
             audio names, and passes packets in and frames out. Its readiness on each port
             is the status of the AudioEndpoint it keeps open there, which it tells by its
             answers and by the loss of an open AudioEndpoint (InputAudioEndpointLost,
             OutputAudioEndpointLost), and which the part of audio on that port keeps. */
        @ImplementedIn {
            module = "server/src/audio/windows.rs; server/src/modes/playback/windows.rs";
        }
        port capture : CaptureAccess { doc /* The capture of audio. */ }
        port output : OutputAccess { doc /* The output of audio. */ }
        port list : EndpointAccess { doc /* The endpoint list of audio. */ }
        port soundDevice : SoundDevicePort { doc /* The SoundDevice. */ }
    }

    requirement <'CL-008-14'> 'The input AudioEndpoint opened' {
        subject adapter : AudioAdapter;
        doc /* The audio adapter MUST, on an OpenInputAudioEndpoint, open the input
             AudioEndpoint it names and no other, and pass its packets to the capture until
             the AudioEndpoint is lost, it is closed or the StationRun ends.
             The AudioEndpoint is named by its id (AudioEndpoint::id) and by nothing else.
             An opened AudioEndpoint is answered with CaptureOpened, which carries its
             NativeFormat: its rate and its channels. The answer comes when the
             AudioEndpoint has opened or has failed to open, however long that takes: no time
             limit ends an opening.
             An AudioEndpoint whose format has no NativeRate, no ChannelCount or no Encoding
             is not opened; the opening fails with SourceFailureReason::unsupportedFormat.
             Every other AudioEndpoint that does not open is answered with CaptureFailed and
             SourceFailureReason::unavailable. One that fails or disappears while open is
             lost, told with InputAudioEndpointLost and SourceFailureReason::unavailable. One
             that gives no buffers and does not fail is not lost, however long: it stays
             open, and its next buffer is checked and passed on when it comes.
             The adapter releases a lost AudioEndpoint: no packet of it follows its
             InputAudioEndpointLost. A CloseInputAudioEndpoint closes the AudioEndpoint opened
             or being opened before it: the adapter releases it, and no packet and no
             InputAudioEndpointLost of it follows the close; an opening the close follows is
             answered all the same.
             Each packet has 1 to maxNativePacketFrames frames. Each buffer of the
             AudioEndpoint meets two checks in this order, and the order counts: the first
             that applies decides.
             A buffer without frames, with more than maxNativePacketFrames frames, or
             without samples while it is not marked silent, gives no packet, and the next
             packet has dropBefore.
             A buffer with a sample that is not a finite number ends the stream: the
             AudioEndpoint is lost, told with InputAudioEndpointLost and
             SourceFailureReason::invalidBlock.
             Each packet carries the samples of every channel of its frames, converted
             from the AudioEndpoint's encoding to numbers on full scale 1; a packet the
             AudioEndpoint marks silent carries none.
             firstFrame is the buffer's AudioEndpointCapture::position; arrivalTime is its
             AudioEndpointCapture::time, and absent when the AudioEndpoint marks that time as
             wrong (AudioEndpointCapture::timestampError); silent and discontinuity are its
             AudioEndpointCapture::silent and AudioEndpointCapture::discontinuity. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    requirement <'CL-009-08'> 'The output AudioEndpoint opened' {
        subject adapter : AudioAdapter;
        doc /* The audio adapter MUST, on an OpenOutputAudioEndpoint, open the output
             AudioEndpoint it names and no other, and write the frames the output gives it
             to that AudioEndpoint, in the AudioEndpoint's encoding, until it is lost, it is
             closed or the StationRun ends (OutputLimits).
             The AudioEndpoint is named by its id (AudioEndpoint::id) and by nothing else.
             An opened AudioEndpoint is answered with OutputOpened, which carries its
             OutputFormat: its channels.
             An AudioEndpoint whose rate is not OutputFormat::sampleRateHz, or whose format
             has no ChannelCount or no Encoding, is not opened; the opening fails with
             OutputFailureReason::unsupportedFormat.
             Every other AudioEndpoint that does not open, also one that has not opened
             within openMaxMs, is answered with OutputFailed and
             OutputFailureReason::unavailable.
             An AudioEndpoint lost while open is told with OutputAudioEndpointLost: one that
             fails or disappears, and, while a TransmissionAudio that CL-009-15 plays on this
             AudioEndpoint plays (from its first frames to its end), one that has played no
             frame for longer than stallMs, counted from the last frame it played, also while
             the frames of the TransmissionAudio come late; outside a TransmissionAudio the
             stall does not count.
             The adapter releases an AudioEndpoint it tells lost, and one that opens only
             after openMaxMs: it drops the frames written to it and not yet played and writes
             nothing more to it, so that nothing of it plays after the
             OutputAudioEndpointLost or the OutputFailed; an OpenOutputAudioEndpoint after it
             opens the AudioEndpoint anew.
             A CloseOutputAudioEndpoint closes the AudioEndpoint opened or being opened
             before it: the adapter releases it in the same way, so that nothing of it plays
             after the close, and gives no OutputAudioEndpointLost of it after the close; an
             opening the close follows is answered all the same.
             The AudioEndpoint plays the frames in the order they are given; one that has
             played every frame written to it before the next come plays silence until they
             come. */
        assume 'CL-009-15' { in :>> adapter = adapter; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    requirement <'CL-009-15'> 'The frames of a TransmissionAudio played' {
        subject adapter : AudioAdapter;
        doc /* The audio adapter MUST play the frames of each TransmissionAudio the output
             gives it on the open output AudioEndpoint, from its first frames
             (OutputSamples::ofTransmissionAudio) until it gives the TransmissionAudioPlayed
             that names the frames that end its waveform, or until a StopOutput, a loss or a
             close of the AudioEndpoint ends the TransmissionAudio.
             The AudioEndpoint is the one CL-009-08 keeps open for the output; after its loss
             (OutputAudioEndpointLost) or its close (CloseOutputAudioEndpoint) nothing of the
             TransmissionAudio plays, and no TransmissionAudioPlayed comes for it.
             TransmissionAudioPlayed is given when the AudioEndpoint has played every frame
             written to it and the last of them are frames that end a waveform
             (OutputSamples::endsWaveform).
             On a StopOutput the adapter drops the frames written to the AudioEndpoint and
             not yet played, and gives no TransmissionAudioPlayed for them. */
        assume 'CL-009-08' { in :>> adapter = adapter; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def OutputLimits :> Limits {
        doc /* The time limits of an output AudioEndpoint. */
        attribute openMaxMs : Integer = 1000 {
            doc /* An AudioEndpoint that has not opened within this is unavailable. */ }
        attribute stallMs : Integer = 500 {
            doc /* While a TransmissionAudio plays, an open AudioEndpoint that has played no
                 frame for longer than this is lost. */ }
    }

    requirement <'CL-044-20'> 'The active AudioEndpoints read' {
        subject adapter : AudioAdapter;
        doc /* The audio adapter MUST answer every ReadAudioEndpoints with the active
             AudioEndpoints of the PC, each with its id, its name, its container and its
             usbParent, and open none for it.
             A container or a usbParent that cannot be read is absent, and its
             AudioEndpoint is listed all the same.
             When the AudioEndpoints cannot be read (ActiveAudioEndpointsUnreadable), also
             when the id or the name of one of them cannot be read, it says so
             (AudioEndpointsUnreadable). */
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-002-002'> 'An input AudioEndpoint opened by its id' {
        subject adapter : AudioAdapter;
        @CaseLevel { level = 3; }
        enum def BuffersGiven {
            enum steady;
            enum paused {
                doc /* The AudioEndpoint gives no buffers for a while and does not fail. */ }
        }
        enum def CloseAt {
            enum none;
            enum whileOpening {
                doc /* A CloseInputAudioEndpoint after the OpenInputAudioEndpoint and before
                     its answer. */ }
            enum whileOpen {
                doc /* A CloseInputAudioEndpoint while the AudioEndpoint is open. */ }
        }
        in encoding : Encoding default Encoding::float32 {
            ref varies :> adapter.soundDevice.capture.encoding; }
        in markedSilent : Boolean default false {
            ref varies :> adapter.soundDevice.capture.silent; }
        in timestampError : Boolean default false {
            ref varies :> adapter.soundDevice.capture.timestampError; }
        in discontinuity : Boolean default false {
            ref varies :> adapter.soundDevice.capture.discontinuity; }
        in buffers : BuffersGiven default BuffersGiven::steady {
            ref varies :> adapter.soundDevice.capture; }
        in closeAt : CloseAt default CloseAt::none { ref varies :> adapter.capture.closeCapture; }
        assert constraint noBufferBeforeOpen {
            closeAt != CloseAt::whileOpening or (not markedSilent and not timestampError
                and not discontinuity and buffers == BuffersGiven::steady) }
        objective { verify 'CL-008-14'; }
    }

    verification <'TC-008-006'> 'An output AudioEndpoint opened by its id' {
        subject adapter : AudioAdapter;
        @CaseLevel { level = 3; }
        enum def FramesGiven {
            enum inTime;
            enum late {
                doc /* After the AudioEndpoint has played every frame written to it, within
                     OutputLimits::stallMs. */ }
        }
        enum def FramesOf {
            enum transmissionAudio;
            enum silence {
                doc /* The silence the output gives while no TransmissionAudio plays; its run
                     needs it late beyond OutputLimits::stallMs. */ }
        }
        enum def CloseAt {
            enum none;
            enum whileOpening {
                doc /* A CloseOutputAudioEndpoint after the OpenOutputAudioEndpoint and before
                     its answer. */ }
            enum whileOpen {
                doc /* A CloseOutputAudioEndpoint while the AudioEndpoint is open and frames
                     wait to be played. */ }
        }
        in encoding : Encoding default Encoding::float32 {
            ref varies :> adapter.soundDevice.playing.encoding; }
        in given : FramesGiven default FramesGiven::inTime { ref varies :> adapter.output.frames; }
        in framesOf : FramesOf default FramesOf::transmissionAudio {
            ref varies :> adapter.output.frames.ofTransmissionAudio; }
        in closeAt : CloseAt default CloseAt::none { ref varies :> adapter.output.closeOutput; }
        assert constraint noFramePlayedBeforeOpen {
            closeAt != CloseAt::whileOpening
                or (given == FramesGiven::inTime and framesOf == FramesOf::transmissionAudio) }
        objective { verify 'CL-009-08'; }
    }

    verification <'TC-008-008'> 'The frames of a TransmissionAudio played to their end' {
        subject adapter : AudioAdapter;
        @CaseLevel { level = 3; }
        enum def FramesEnd {
            enum waveformEnd;
            enum stop { doc /* A StopOutput while frames wait to be played. */ }
            enum closed {
                doc /* A CloseOutputAudioEndpoint while frames of the TransmissionAudio wait
                     to be played. */ }
        }
        in ending : FramesEnd default FramesEnd::waveformEnd {
            ref varies :> adapter.output.frames.endsWaveform;
            ref variesToo :> adapter.output.stop; ref variesAlso :> adapter.output.closeOutput; }
        objective { verify 'CL-009-15'; }
    }

    verification <'TC-044-024'> 'The AudioEndpoints listed, none opened' {
        subject adapter : AudioAdapter;
        @CaseLevel { level = 3; }
        in containerPresent : Boolean default true {
            ref varies :> adapter.soundDevice.active.audioEndpoints.container; }
        in usbParentPresent : Boolean default true {
            ref varies :> adapter.soundDevice.active.audioEndpoints.usbParent; }
        objective { verify 'CL-044-20'; }
    }
}
