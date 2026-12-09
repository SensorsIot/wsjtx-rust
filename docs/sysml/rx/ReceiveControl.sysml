package WstxReceiveControl {
    private import WstxTerms::Context;
    private import WstxTerms::Config;
    private import WstxTerms::Status;
    private import WstxTerms::Refusal;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import ScalarValues::*;
    private import WstxAudioStreams::CaptureDisturbance;
    private import WstxAudioStreams::CaptureCounts;
    private import WstxAudioStreams::EpochTie;
    private import WstxAudioStreams::UTCText;
    private import WstxDecodedMessages::DecodedMessage;
    private import WstxDecodedMessages::PeriodSpan;
    private import WstxDecodedMessages::SourceIdentity;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModeProcessing::APrioriKnowledge;
    private import WstxModeProcessing::FT8DecoderRun;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelNotes::Debugging;
    private import WstxProfileAccess::ProfileFolder;

    doc /* The configuration of Rx control; what the supervisor gives Rx control
         (its configuration, its OperatingMode, and when the station is on the air) and what
         Rx control reports: whether it is ready, the status of live receive, the DecodedMessages it
         keeps and the counters of its DecoderRuns. */

    attribute def ReceiveConfig :> Config {
        doc /* The configuration of Rx control. */
        attribute windowDump : Boolean = false {
            doc /* The switch by which Rx control writes the audio of each DecoderRun to a file,
                 for the diagnosis of the decoder. */
            @Debugging;
        }
    }
    item def ReceiveConfiguration :> Context {
        doc /* The configuration of Rx control, and the profile's folder. */
        attribute config : ReceiveConfig;
        item folder : ProfileFolder {
            doc /* The profile's folder. Rx control writes the dumped DecoderRuns of the decoder
                 into a folder of its own inside it: the newest 20 of them stay, their files
                 at most 16 MiB together, and older ones are deleted. Rx control deletes no file
                 outside that folder of its own. */
            @Debugging;
        }
    }

    item def OperatingModeGiven :> Context {
        doc /* The station's OperatingMode, in which Rx control decodes. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute operatingMode : OperatingMode;
    }
    enum def DecodingCondition {
        doc /* The state of Rx control.
             notReady: it decodes nothing.
             waiting: it is ready, and no DecoderRun is in work.
             decoding: a DecoderRun is in work. */
        enum notReady;
        enum waiting;
        enum decoding;
    }
    enum def ReceiveNotReady {
        doc /* Why Rx control is not ready.
             captureNotReady: the capture of audio is not ready. */
        enum captureNotReady;
    }
    enum def ErrorCode {
        doc /* Why Rx control refuses a request.
             notFound: the request names a source that is not the current one.
             invalidRequest: a request for DecodedMessages that cannot be answered. */
        enum notFound;
        enum invalidRequest;
    }

    item def OnAir :> Context {
        doc /* Whether the station is on the air: it keys the radio, plays a
             transmission or tunes. */
        attribute onAir : Boolean;
        attribute lastPeriodStartMs : Integer[0..1] {
            doc /* The start, in StationTime, of the period the station last
                 transmitted in. Absent before the first transmission. */ }
    }

    item def DecoderQSOContext :> Context {
        doc /* What the station knows about its callsigns and its QSO, with the shack's settings
             of the decoder (Enable AP, Decode depth, F Tol), for the next DecoderRuns of the
             decoder; Rx control passes it on whole in each ProcessingRequest
             (WstxLiveReceive::'CL-007-01'). */
        attribute context : APrioriKnowledge;
    }

    item def ReadDecodedMessages :> Read {
        doc /* Ask for the kept DecodedMessages from a sequence on. */
        attribute source : SourceIdentity;
        attribute cursor : Integer { doc /* The sequence of the first DecodedMessage wanted. */ }
        attribute limit : Integer[0..1] {
            doc /* The most DecodedMessages wanted. Absent: as many as
                 WstxKeptDecodedMessages::DecodedMessageLimits::maxLimit. */ }
    }
    item def DecodedMessagesPage :> Answer {
        doc /* The answer to a ReadDecodedMessages Rx control carries out. */
        ref item request : ReadDecodedMessages { doc /* The request it answers. */ }
        attribute source : SourceIdentity { doc /* The current source. */ }
        attribute firstSequence : Integer { doc /* The oldest DecodedMessage kept. */ }
        attribute nextSequence : Integer {
            doc /* The sequence the next DecodedMessage will have. */ }
        item decodedMessages : DecodedMessage[0..*] ordered;
        attribute more : Boolean {
            doc /* True when kept DecodedMessages after the last one of the page exist. */ }
        item latestPeriodSpan : PeriodSpan[0..1] {
            doc /* The view last published; absent before the first one and after it is
                 cleared. */ }
    }
    item def CursorExpired :> Refusal {
        doc /* The answer to ReadDecodedMessages for a cursor before the oldest
             DecodedMessage kept. */
        ref item request : ReadDecodedMessages { doc /* The request it answers. */ }
        attribute firstSequence : Integer;
        attribute nextSequence : Integer;
    }
    item def Refused :> Refusal {
        doc /* The answer to a ReadDecodedMessages Rx control does not carry out. */
        ref item request : ReadDecodedMessages { doc /* The request it answers. */ }
        attribute error : ErrorCode;
    }

    attribute def MissedDecoderRun {
        doc /* A DecoderRun that was not made because another DecoderRun was in work,
             or that was withdrawn for lack of progress (CL-007-05). */
        attribute periodStartUTC : UTCText { doc /* The start of its period. */ }
        attribute stage : FT8DecoderRun[0..1] {
            doc /* Which FT8 DecoderRun it is; absent for FT4. */ }
        attribute withdrawn : Boolean { doc /* True for a withdrawn DecoderRun. */ }
    }
    attribute def LiveReceiveValues {
        doc /* The status of live receive. */
        attribute operatingMode : OperatingMode default OperatingMode::ft8 {
            doc /* The OperatingMode of the last OperatingModeGiven; ft8 before the first one. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute source : SourceIdentity[0..1] {
            doc /* The current source. Absent before the first epoch, and while Rx control
                 has forgotten it (CL-008-03). */ }
        attribute tie : EpochTie[0..1] {
            doc /* The tie of the current epoch to the PCClock, as the capture gave it
                 last. Absent before the first epoch, and while Rx control has forgotten the
                 source (CL-008-03). */ }
        attribute nextFrame : Integer {
            doc /* The sample of the current epoch that comes next. */ }
        attribute firstSequence : Integer { doc /* The oldest DecodedMessage kept. */ }
        attribute nextSequence : Integer;
        attribute lastOverrun : MissedDecoderRun[0..1] {
            doc /* The DecoderRun last missed (CL-007-05). Absent until that has happened for the
                 current source. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute rxLevelDb : Integer[0..1] {
            doc /* The level of the receive stream (RxLevel), from 0 to RxLevel::maxDb;
                 absent where CL-006-09 and CL-061-04 say. */ }
        attribute lossEpochs : Integer {
            doc /* How many epochs since station start began with a loss in the capture
                 (CL-008-03). */ }
        attribute lastLoss : CaptureDisturbance[0..1] {
            doc /* What began the latest of them (CL-008-03). Absent while lossEpochs
                 is 0. */ }
    }
    attribute def RxLevel {
        doc /* The scale of LiveReceiveValues::rxLevelDb: the mean power of the samples Rx control
             took since the previous value, in dB above the power of one step, with full scale
             as fullScale steps, rounded to the nearest whole dB with halves away from
             zero, then limited to maxDb; silence gives 0. */
        attribute maxDb : Integer = 90;
        attribute fullScale : Integer = 32768;
        attribute levelSeconds : Integer = 1 {
            doc /* At least this much time on the MonotonicClock between two values. */ }
    }
    item def ReceiveReadiness :> Status {
        doc /* Whether Rx control is ready, and whether a DecoderRun is in work
             (PeriodDecoding). */
        attribute condition : DecodingCondition;
        attribute ready : Boolean = condition != DecodingCondition::notReady;
        attribute reason : ReceiveNotReady[0..1] {
            doc /* Present in the state notReady. */ }
        attribute decoding : Boolean = condition == DecodingCondition::decoding {
            doc /* True while Rx control is ready and a DecoderRun is in work. */ }
    }
    item def ReadReceive :> Read {
        doc /* Ask for the status of Rx control. */
    }
    item def ReceiveReading :> ReceiveReadiness, Answer {
        doc /* The status of Rx control at the moment it is read. */
        ref item request : ReadReceive { doc /* The request it answers. */ }
        attribute live : LiveReceiveValues {
            doc /* Before the first epoch it has no source, no tie, nextFrame 0,
                 firstSequence and nextSequence 0, no lastOverrun and no rxLevelDb.
                 While Rx control has forgotten the source, after a lost capture and until
                 the next epoch, it is as before the first epoch; operatingMode, lossEpochs and
                 lastLoss keep their values. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        item latestPeriodSpan : PeriodSpan[0..1] {
            doc /* The view last published; absent before the first one and after it is
                 cleared. */ }
        attribute decoderRuns : Integer {
            doc /* How many ProcessingRequests Rx control has sent since station start. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }

    attribute def WindowCounters {
        doc /* What Rx control counted in one DecoderRun it made. */
        @Debugging;
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute operatingMode : OperatingMode;
        attribute stage : FT8DecoderRun[0..1] {
            doc /* Which FT8 DecoderRun it is; absent for FT4. */ }
        attribute origin : Integer {
            doc /* The first frame of the epoch in the DecoderRun's audio. */ }
        attribute frames : Integer {
            doc /* The samples of the DecoderRun's audio, its zeros included. */ }
        attribute periodStartFrame : Integer {
            doc /* The frame of the epoch at the start of the DecoderRun's period; it is below
                 origin when the period's audio begins after the period start, and may be
                 below 0. */ }
        attribute periodStartUTC : UTCText;
        attribute windowOffsetMs : Integer {
            doc /* The place of origin in its period, in ms. */ }
        attribute zeroSamples : Integer { doc /* Samples that are exactly 0. */ }
        attribute longestZeroRun : Integer;
        attribute earlyBufferZeroSamples : Integer[0..1] {
            doc /* The zeros among the first DecoderRunSchedule::ft8FirstFrames samples of the
                 DecoderRun's audio. Absent for FT4. */ }
        attribute zeroFilledFrames : Integer {
            doc /* CaptureMarks::zeroFilledFrames of the DecoderRun's frames. */ }
        attribute glitchFrames : Integer {
            doc /* CaptureMarks::glitchFrames of the DecoderRun's frames. */ }
        attribute capture : CaptureCounts;
        attribute captureDriftMs : Integer[0..1] {
            doc /* AudioStatus::captureDriftMs of the last AudioStatus Rx control had when it
                 made the DecoderRun. */ }
        attribute dump : String[0..1] {
            doc /* The name of the file the DecoderRun's audio was written to. Absent for a
                 DecoderRun that was not written. */ }
    }
    item def ReadDiagnostics :> Read {
        doc /* Ask for the counters of the latest DecoderRuns. */
        @Debugging;
    }
    item def DiagnosticsAnswer :> Answer {
        doc /* The answer to ReadDiagnostics. */
        @Debugging;
        ref item request : ReadDiagnostics { doc /* The request it answers. */ }
        attribute windowDump : Boolean { doc /* ReceiveConfig::windowDump. */ }
        attribute dumpFailed : Boolean {
            doc /* True while the last DecoderRun to be dumped could not be written. */ }
        attribute dumpedWindows : Integer {
            doc /* How many DecoderRuns were written since station start. */ }
        attribute windows : WindowCounters[0..*] ordered {
            doc /* The latest DecoderRuns, the oldest first. */ }
    }

    port def ReceiveControlPort {
        doc /* Written from the supervisor's side; Rx control uses the conjugate.
             ReceiveConfiguration, OperatingModeGiven, OnAir and DecoderQSOContext have no answer.
             Every ReadDecodedMessages, ReadDiagnostics and ReadReceive gets exactly one answer,
             which carries the request it answers; Rx control answers a request before it
             takes the next, so one request is open at a time. */
        out item configuration : ReceiveConfiguration;
        out item operatingMode : OperatingModeGiven;
        out item onAir : OnAir;
        out item context : DecoderQSOContext;
        out item readDecodedMessages : ReadDecodedMessages {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item readDiagnostics : ReadDiagnostics {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item readStatus : ReadReceive;
        in item page : DecodedMessagesPage;
        in item expired : CursorExpired;
        in item refused : Refused;
        in item diagnostics : DiagnosticsAnswer;
        in item status : ReceiveReading;
    }
    interface def ReceiveControl {
        doc /* The supervisor configures Rx control, which reports its status. */
        end station : ReceiveControlPort;
        end rxControl : ~ReceiveControlPort;
    }
}
