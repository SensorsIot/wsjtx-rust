package WstxAudioStreams {
    private import WstxTerms::Limits;
    private import WstxTerms::Status;
    private import WstxTerms::Directive;
    private import WstxTerms::Failure;
    private import WstxTerms::Refusal;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import WstxTerms::Command;
    private import ScalarValues::*;
    private import WstxSoundDevice::AudioEndpoint;
    private import WstxAudioControl::AudioStatus;
    private import WstxModelNotes::Debugging;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;

    doc /* The sample streams of the station: the packets the radio connection gives to the
         capture, the receive stream the capture gives to Rx control, and the TransmissionAudio
         Tx control gives to the output for playing. The radio connection is the one the
         profile's ConnectionType names: the input AudioEndpoint of a SoundDevice, through
         the audio adapter, or a radio's native network connection, through its adapter. */

    enum def NativeRate {
        doc /* The rates of a radio connection the capture takes, in Hz. */
        enum hz44100;
        enum hz48000;
    }
    enum def ChannelCount {
        doc /* The numbers of channels the station takes and plays to. */
        enum one;
        enum two;
    }
    item def NativeFormat :> Status {
        doc /* The form of the packets of the radio connection, fixed while it is open. */
        attribute rate : NativeRate;
        attribute channels : ChannelCount;
    }
    attribute def NativeLimits :> Limits {
        doc /* The limit of a packet. */
        attribute maxNativePacketFrames : Integer = 8192;
    }
    item def NativePacket :> Directive {
        doc /* A run of frames as the radio connection delivers them. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute frames : Integer {
            doc /* From 1 to NativeLimits::maxNativePacketFrames. */ }
        attribute firstFrame : Integer {
            doc /* The place of the first frame in the radio connection's own count. A place
                 beyond the one expected is a gap of known length. */ }
        attribute arrivalTime : Integer[0..1] {
            doc /* When the first frame was taken, on the MonotonicClock, in units of
                 100 ns. Absent when the radio connection cannot say. */ }
        attribute samples : Real[0..*] {
            doc /* The samples of every channel, frame by frame, each a finite number on
                 full scale 1. Empty for a silent packet. */ }
        attribute silent : Boolean {
            doc /* The radio connection delivered no samples for these frames. */ }
        attribute discontinuity : Boolean {
            doc /* The radio connection reports that frames may be missing before this
                 one. */ }
        attribute dropBefore : Boolean {
            doc /* True when the adapter dropped a buffer of the AudioEndpoint just before
                 this packet. */ }
    }
    item def InputStatus :> Status {
        doc /* Whether the native network connection can deliver packets now. */
        attribute available : Boolean;
        attribute retryAfterMs : Integer[0..1] {
            doc /* The time to its next attempt. Absent while it is
                 available, and while no attempt waits to be made. */ }
    }
    port def CaptureSamples {
        doc /* Written from the side that delivers the packets. */
        out item format : NativeFormat;
        out item packet : NativePacket;
        out item input : InputStatus;
    }
    interface def CaptureSamplesLink {
        doc /* The packets of a radio's native network connection to the capture. */
        end audio : ~CaptureSamples;
        end session : CaptureSamples;
    }

    item def OutputSamples :> Directive {
        doc /* Frames for the opened output AudioEndpoint, in its own format. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute samples : Real[1..*] {
            doc /* The frames, each with a sample for every channel of the AudioEndpoint, in
                 the order of the frames, each a number on full scale 1. */ }
        attribute ofTransmissionAudio : Boolean {
            doc /* True for the frames of a TransmissionAudio; false for the silence the
                 output gives while no TransmissionAudio plays. */ }
        attribute endsWaveform : Boolean {
            doc /* True for the frames that carry the last sample of a waveform; a frame
                 after that sample in them is silence. */ }
    }
    item def OutputFormat {
        doc /* The form of the frames of one opened output AudioEndpoint. */
        attribute sampleRateHz : Integer = 48000 {
            doc /* The rate of the frames, the same for every AudioEndpoint and every
                 TransmissionAudio. */ }
        attribute channels : ChannelCount;
    }
    item def OpenInputAudioEndpoint :> Command {
        doc /* Open the input AudioEndpoint named. */
        attribute audioEndpoint : String { doc /* Its id (AudioEndpoint::id). */ }
    }
    item def CaptureOpened :> Answer {
        doc /* The adapter has opened the input AudioEndpoint. */
        ref item request : OpenInputAudioEndpoint { doc /* The opening it answers. */ }
        item format : NativeFormat { doc /* The format of the opened AudioEndpoint. */ }
    }
    item def CaptureFailed :> Failure {
        doc /* The adapter could not open the input AudioEndpoint. */
        ref item request : OpenInputAudioEndpoint { doc /* The opening it answers. */ }
        attribute error : SourceFailureReason {
            doc /* unavailable or unsupportedFormat. */ }
    }
    item def InputAudioEndpointLost :> Status {
        doc /* The input AudioEndpoint the adapter kept open is lost. */
        attribute error : SourceFailureReason { doc /* unavailable or invalidBlock. */ }
    }
    item def CloseInputAudioEndpoint :> Directive {
        doc /* Close the input AudioEndpoint opened or being opened. */
        @BuildStatus { build = ImplementationStatus::target; }
    }
    item def OpenOutputAudioEndpoint :> Command {
        doc /* Open the output AudioEndpoint named. */
        attribute audioEndpoint : String { doc /* Its id (AudioEndpoint::id). */ }
    }
    item def OutputOpened :> Answer {
        doc /* The adapter has opened the output AudioEndpoint. */
        ref item request : OpenOutputAudioEndpoint { doc /* The opening it answers. */ }
        item format : OutputFormat;
    }
    item def OutputFailed :> Failure {
        doc /* The adapter could not open the output AudioEndpoint. */
        ref item request : OpenOutputAudioEndpoint { doc /* The opening it answers. */ }
        attribute error : OutputFailureReason {
            doc /* unavailable or unsupportedFormat. */ }
    }
    item def OutputAudioEndpointLost :> Status {
        doc /* The output AudioEndpoint the adapter kept open is lost. */
    }
    item def CloseOutputAudioEndpoint :> Directive {
        doc /* Close the output AudioEndpoint opened or being opened. */
        @BuildStatus { build = ImplementationStatus::target; }
    }
    item def TransmissionAudioPlayed :> Status {
        doc /* The AudioEndpoint has played every frame written to it, the last of them
             frames that end a waveform. */
        ref item frames : OutputSamples { doc /* The frames that end the waveform. */ }
    }
    item def ReadAudioEndpoints :> Read {
        doc /* Read the active AudioEndpoints of the PC. */
    }
    item def AudioEndpointsAnswer :> Answer {
        doc /* The active AudioEndpoints of the PC. */
        ref item request : ReadAudioEndpoints { doc /* The reading it answers. */ }
        item inputs : AudioEndpoint[0..*];
        item outputs : AudioEndpoint[0..*];
    }
    item def AudioEndpointsUnreadable :> Failure {
        doc /* The AudioEndpoints cannot be read. */
        ref item request : ReadAudioEndpoints { doc /* The reading it answers. */ }
    }
    port def CaptureAccess {
        doc /* Written from the adapter's side; the capture of audio uses the conjugate.
             The packets of the opened input AudioEndpoint go to the capture. Each opening
             is answered by one CaptureOpened or CaptureFailed, which names it, in the order
             of the openings. An opening after the first comes only once the AudioEndpoint
             of the one before it is released: by its failure, its loss or a
             CloseInputAudioEndpoint (WstxInputAudioEndpoint::CaptureLifecycle); the
             AudioEndpoint it opens stays open until it is lost (InputAudioEndpointLost), it
             is closed (CloseInputAudioEndpoint) or the StationRun ends. */
        in item openCapture : OpenInputAudioEndpoint;
        in item closeCapture : CloseInputAudioEndpoint;
        out item captureOpened : CaptureOpened;
        out item captureFailed : CaptureFailed;
        out item captureLost : InputAudioEndpointLost;
        out item packet : NativePacket;
    }
    interface def CaptureAccessLink {
        doc /* The capture of audio and the adapter of its SoundDevice. */
        end capture : ~CaptureAccess;
        end adapter : CaptureAccess;
    }
    port def OutputAccess {
        doc /* Written from the adapter's side; the output of audio uses the conjugate.
             The frames to play come from the output. Each opening is answered by one
             OutputOpened or OutputFailed, which names it, in the order of the openings. An
             opening after the first comes only once the AudioEndpoint of the one before it
             is released: by its failure, its loss or a CloseOutputAudioEndpoint
             (WstxPlayback::TransmissionAudioPlayback); the AudioEndpoint it opens stays open
             until it is lost (OutputAudioEndpointLost), it is closed
             (CloseOutputAudioEndpoint) or the StationRun ends. A TransmissionAudioPlayed
             names the frames that ended its waveform. */
        in item openOutput : OpenOutputAudioEndpoint;
        in item closeOutput : CloseOutputAudioEndpoint;
        out item outputOpened : OutputOpened;
        out item outputFailed : OutputFailed;
        out item outputLost : OutputAudioEndpointLost;
        in item frames : OutputSamples;
        in item stop : StopOutput;
        out item played : TransmissionAudioPlayed;
    }
    interface def OutputAccessLink {
        doc /* The output of audio and the adapter of its SoundDevice. */
        end output : ~OutputAccess;
        end adapter : OutputAccess;
    }
    port def EndpointAccess {
        doc /* Written from the adapter's side; the endpoint list of audio uses the
             conjugate. One reading is open at a time, and its answer is the next
             AudioEndpointsAnswer or AudioEndpointsUnreadable. */
        in item read : ReadAudioEndpoints;
        out item audioEndpoints : AudioEndpointsAnswer;
        out item unreadable : AudioEndpointsUnreadable;
    }
    interface def EndpointAccessLink {
        doc /* The endpoint list of audio and the adapter of its SoundDevice. */
        end endpoints : ~EndpointAccess;
        end adapter : EndpointAccess;
    }

    enum def EpochReason {
        doc /* Why an epoch of the capture begins: the capture starts, or frames were lost. */
        enum captureStart;
        enum captureLoss;
    }
    enum def CaptureDisturbance {
        doc /* What can break the stream or disturb it.
             queueContention, queueFull, poolExhausted: the capture could not take a
             packet.
             invalidPacket: the adapter dropped a buffer of the AudioEndpoint
             (NativePacket::dropBefore).
             clockStep: the PCClock jumped against the MonotonicClock.
             timestampError: a packet without an arrival time.
             nativeDiscontinuity: a packet flagged as a discontinuity.
             frameBackstep: a packet whose first frame lies before the one expected. */
        enum queueContention;
        enum queueFull;
        enum poolExhausted;
        enum invalidPacket;
        enum clockStep;
        enum timestampError;
        enum nativeDiscontinuity;
        enum frameBackstep;
    }
    item def EpochProposal :> Command {
        doc /* The start of an epoch: a stretch of the stream without a loss of unknown
             length. Frames are counted from 0 in each epoch. */
        attribute proposal : Integer {
            doc /* The number of the proposal, higher for each one. */ }
        attribute reason : EpochReason;
        attribute disturbance : CaptureDisturbance[0..1] {
            doc /* What broke the stream. Absent for a capture start. */ }
        attribute arrivalTime : Integer[0..1] {
            doc /* The arrival time of the epoch's first packet; absent when that packet
                 has none. */ }
    }
    item def SampleBlock :> Directive {
        doc /* A run of samples of the receive stream: mono, at the rate of the stream
             (WstxCapture::CaptureStream::rateHz), each a finite number with full
             scale 1. */
        attribute firstFrame : Integer {
            doc /* The place of the first sample in its epoch. */ }
        attribute samples : Real[1..*] {
            doc /* From 1 to WstxCapture::CaptureStream::blockSamplesMax samples. */ }
        attribute discontinuity : Boolean {
            doc /* True for the first block of an epoch and for the first block after a
                 gap of known length. The frame count runs on across such a gap, and no
                 sample stands for a frame that was not captured. */ }
    }
    attribute def UTCText :> String {
        doc /* UTC as text in the form YYYY-MM-DDTHH:MM:SS.fffffffZ: the date, a T, the
             time with seven decimals of a second, and Z for the zone. */
    }
    attribute def EpochTie {
        doc /* Where an epoch stands on the PCClock. */
        attribute anchorFrame : Integer { doc /* A frame of the epoch. */ }
        attribute utc : UTCText { doc /* The PCClock time of that frame. */ }
        attribute uncertaintyNs : Integer {
            doc /* How closely the PCClock was read. */ }
    }
    item def CaptureTie :> Status {
        doc /* The tie of the current epoch, or a move of it. */
        attribute tie : EpochTie;
    }
    attribute def CaptureCounts {
        doc /* How often each CaptureDisturbance has happened since the capture was opened. */
        attribute queueContention : Integer;
        attribute queueFull : Integer;
        attribute poolExhausted : Integer;
        attribute invalidPacket : Integer;
        attribute clockStep : Integer;
        attribute timestampError : Integer;
        attribute nativeDiscontinuity : Integer;
        attribute frameBackstep : Integer;
    }
    item def ReadMarks :> Read {
        doc /* Ask for the marks of a span of frames, from firstFrame up to, and not
             including, endFrame. */
        @Debugging;
        attribute firstFrame : Integer;
        attribute endFrame : Integer;
    }
    item def CaptureMarks :> Answer {
        doc /* The marks of the span its ReadMarks asks for. */
        @Debugging;
        ref item request : ReadMarks { doc /* The request it answers. */ }
        attribute zeroFilledFrames : Integer {
            doc /* Frames the radio connection delivered as silent. */ }
        attribute glitchFrames : Integer {
            doc /* Frames of packets flagged as a discontinuity that were kept on the
                 timeline. */ }
        attribute events : CaptureCounts;
    }
    enum def SourceFailureReason {
        doc /* Why the capture does not give the stream.
             unavailable: the radio connection is missing or failed.
             unsupportedFormat: its format is none audio takes.
             invalidBlock: the stream cannot go on: a sample of the packets is not a finite
             number. */
        enum invalidBlock;
        enum unavailable;
        enum unsupportedFormat;
    }
    item def EpochAccepted :> Answer {
        doc /* Rx control has taken up an epoch. */
        ref item request : EpochProposal { doc /* The proposal it takes up. */ }
    }
    port def ReceiveSamples {
        doc /* Written from the side that gives the stream; Rx control uses the conjugate.
             An EpochAccepted is matched by the number of the proposal it takes up
             (EpochProposal::proposal). A ReadMarks is matched by the CaptureMarks that
             carries it. */
        out item status : AudioStatus {
            doc /* The status of the capture, and whether it is ready here. */ }
        out item epoch : EpochProposal;
        out item tie : CaptureTie;
        out item samples : SampleBlock;
        out item marks : CaptureMarks;
        in item readMarks : ReadMarks;
        in item accepted : EpochAccepted;
    }
    interface def ReceiveSamplesLink {
        doc /* The receive stream to Rx control. */
        end source : ReceiveSamples;
        end rxControl : ~ReceiveSamples;
    }

    enum def OutputCondition {
        doc /* closed: no output AudioEndpoint is chosen, or none has been opened yet.
             opening: the output AudioEndpoint is being opened.
             ready: open and playing silence, without a TransmissionAudio.
             playing: a TransmissionAudio plays.
             finished: the AudioEndpoint has played every sample of the TransmissionAudio.
             failed: see OutputFailureReason. */
        enum closed;
        enum opening;
        enum ready;
        enum playing;
        enum finished;
        enum failed;
    }
    enum def OutputFailureReason {
        doc /* Why the output is failed.
             unavailable: the AudioEndpoint is missing or inactive, or does not open, or not
             within its time.
             unsupportedFormat: its format is none audio plays to.
             audioEndpointLost: the AudioEndpoint was lost while open
             (OutputAudioEndpointLost): it failed or disappeared, or played no frame for too
             long while a TransmissionAudio played. */
        enum unavailable;
        enum unsupportedFormat;
        enum audioEndpointLost;
    }
    item def PlayTransmissionAudio :> Command {
        doc /* One TransmissionAudio to play: a waveform, or a tone that lasts until it is
             stopped. */
        attribute samples : Real[0..*] {
            doc /* The waveform: mono samples at the rate of the output
                 (OutputFormat::sampleRateHz) with a peak of 1. Empty for a tone. */ }
        attribute skip : Integer {
            doc /* The sample of the waveform at which playing starts. */ }
        attribute toneHz : Real[0..1] { doc /* The frequency of a tone. */ }
        attribute scale : Real {
            doc /* The factor every sample is multiplied by. */ }
    }
    item def SetScale :> Directive {
        doc /* Another factor for the TransmissionAudio that plays, from its next sample. */
        attribute scale : Real;
    }
    item def StopOutput :> Directive {
        doc /* Stop the TransmissionAudio at once. */
    }
    item def OutputStatus :> Status {
        doc /* The status of the output when it is given. */
        attribute condition : OutputCondition;
        attribute ready : Boolean = condition == OutputCondition::ready
            or condition == OutputCondition::playing or condition == OutputCondition::finished {
            doc /* Whether the output AudioEndpoint is open. */ }
        attribute error : OutputFailureReason[0..1] { doc /* Present in the state failed. */ }
        attribute audioEndpointChanged : Boolean {
            doc /* True in opening and in closed when a change of the output AudioEndpoint
                 (WstxPlayback::'CL-009-14') entered that state, until the output leaves
                 it; false otherwise. */ }
    }
    item def PlayTaken :> Answer {
        doc /* The output has taken the TransmissionAudio: it plays. */
        ref item request : PlayTransmissionAudio { doc /* The PlayTransmissionAudio it answers. */ }
    }
    item def PlayRefused :> Refusal {
        doc /* The answer to a PlayTransmissionAudio the output does not take. */
        ref item request : PlayTransmissionAudio { doc /* The PlayTransmissionAudio it answers. */ }
        attribute condition : OutputCondition {
            doc /* The state of the output, which does not take it: never ready. */ }
        attribute error : OutputFailureReason[0..1] {
            doc /* The failure of the output; present in the state failed. */ }
    }
    port def Playback {
        doc /* Written from Tx control's side; the output of audio uses the conjugate.
             A PlayTransmissionAudio is answered by PlayTaken or PlayRefused; one is open at
             a time. */
        out item play : PlayTransmissionAudio;
        out item level : SetScale;
        out item stop : StopOutput;
        in item status : OutputStatus;
        in item taken : PlayTaken;
        in item refused : PlayRefused;
    }
    interface def PlaybackLink {
        doc /* The TransmissionAudio to play, and the status of the output. */
        end txControl : Playback;
        end audio : ~Playback;
    }
}
