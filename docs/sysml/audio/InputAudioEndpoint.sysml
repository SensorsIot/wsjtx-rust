package WstxInputAudioEndpoint {
    private import ScalarValues::*;
    private import SI::s;
    private import WstxAudioPart::AudioCapture;
    private import WstxAudioControl::AudioContext;
    private import WstxAudioControl::ReopenWait;
    private import WstxAudioStreams::OpenInputAudioEndpoint;
    private import WstxAudioStreams::CloseInputAudioEndpoint;
    private import WstxAudioStreams::CaptureOpened;
    private import WstxAudioStreams::CaptureFailed;
    private import WstxAudioStreams::InputAudioEndpointLost;
    private import WstxAudioStreams::NativePacket;
    private import WstxAudioStreams::EpochProposal;
    private import WstxAudioStreams::InputStatus;
    private import WstxStationCommands::NewAttempt;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-008-08'> 'The capture kept open' {
        subject capture : AudioCapture;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, the capture MUST keep the input AudioEndpoint of its
             configuration open, report the status of the capture at every moment, and open
             the AudioEndpoint again by itself after it goes missing
             (SourceFailureReason::unavailable), at its opening or while it runs, with a
             growing wait and without end; a missing AudioEndpoint halts nothing
             (CaptureLifecycle, ReopenWait).
             After SourceFailureReason::unsupportedFormat or SourceFailureReason::invalidBlock,
             errors that trying again cannot cure, the capture makes no attempt by itself: it
             opens that AudioEndpoint again on the supervisor's NewAttempt, which a Tune or a
             save of a COM, radio or sound setting gives (WstxStationAuthority::'CL-006-07'), and
             another when an AudioContext names another input AudioEndpoint; meanwhile the
             station is halted (WstxRequirements::'FR-029'). A NewAttempt in every other case
             changes nothing.
             AudioStatus reports it, as unavailable with that error and without
             retryAfterMs.
             The AudioEndpoint is the one AudioConfig::inputAudioEndpoint names. The
             configuration is the AudioContext the supervisor gives
             (WstxStationAuthority::'CL-005-08'); one that names an input AudioEndpoint while
             the capture is closed opens it.
             In every other state the capture takes up an AudioContext that names another
             input AudioEndpoint than the one in use, or none while one is in use: it closes
             the AudioEndpoint in use and opens the one named, or, with none named, stays
             closed. The AudioEndpoint in use is the one of the AudioContext the capture took
             up last (AudioCapture::inputAudioEndpoint); an AudioContext that names it
             changes nothing, also after an error after which no attempt follows.
             The AudioEndpoint is opened by the OpenInputAudioEndpoint the capture sends to
             the audio adapter; the answers that count are the CaptureOpened or the
             CaptureFailed of that opening, an answer to an opening sent before a change of
             the AudioEndpoint counts for none, and while the capture runs an
             InputAudioEndpointLost tells that the AudioEndpoint is lost
             (WstxAudioAdapter::'CL-008-14').
             The AudioEndpoint in use is closed by a CloseInputAudioEndpoint to the audio
             adapter while it is open or being opened; after a failure or a loss the adapter
             has released it already. After a change of the AudioEndpoint the capture reports
             opening, or closed with none named, and after it the outcome of the opening, as
             at the first one.
             On a profile of a radio's native network connection, the capture follows, at
             each change, the InputStatus that the adapter of that connection gives
             (WstxFlexSession::'CL-013-06'). Only such a profile has that adapter
             (WstxShack::Backend::oneRadioAdapter), and it names no input AudioEndpoint
             (WstxProfileDocument::'CL-005-01', 'CL-005-02').
             Each CaptureOpened that answers its opening, and each InputStatus available of
             the native connection, starts the receive stream, whose first packet starts a
             new epoch (WstxCapture::'CL-008-02'); whatever ends running ends it: the
             failure, the InputStatus not available, or a change of the AudioEndpoint.
             The state is given as AudioStatus to the supervisor and to Rx control at station
             start (closed) and with every change of its condition, its error, its next
             attempt or its warning;
             captureDriftMs and captureDriftPpm carry their values at that moment.
             No part switches the capture on or off: it follows from the configuration
             and from the AudioEndpoint. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: accepted settings restart the input "
                + "stream only when its AudioEndpoint changed or none is chosen "
                + "(Configuration::impl::accept; restart_audio_input in "
                + "MainWindow::on_actionSettings_triggered); the input stream is stopped and "
                + "the new AudioEndpoint opened (SoundInput::start)";
        }
        @DiffersFromSource {
            what = "After every error of the input AudioEndpoint WSJT-X opens it no more "
                + "(Configuration::invalidate_audio_input_device, "
                + "MainWindow::showSoundInError) until settings are accepted, which then "
                + "restart the input, with the same AudioEndpoint too "
                + "(Configuration::impl::accept); the station opens the AudioEndpoint again by "
                + "itself after SourceFailureReason::unavailable, so that the capture is kept "
                + "open while the station runs, and after another error, which halts the "
                + "station, opens it again on a NewAttempt of a Tune or a save of a COM, radio "
                + "or sound setting, and another when an AudioContext names it ('CL-008-08').";
        }
        require WstxCapture::'CL-008-02' { in :>> capture = capture; in :>> backend = backend; }
        require WstxAudioAdapter::'CL-008-14' { in :>> adapter = backend.audioAdapter; }
        assume WstxFlexSession::'CL-013-06' { in :>> adapter = backend.flexAdapter; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def CaptureLifecycle {
        doc /* The capture from a SoundDevice or from a radio's native network connection.
             A state is reported as the literal of AudioCondition of its name.
             An event that no transition of the state takes, also one whose guards all
             fail, leaves the state as it is and makes the machine send nothing.
             An AudioContext that names an input AudioEndpoint opens it in closed
             (configured).
             In every other state an AudioContext is taken up only where it names another
             input AudioEndpoint, or none, than the one in use
             (AudioCapture::inputAudioEndpoint), by the transitions changedOpening,
             clearedOpening, changedRunning, clearedRunning, changedUnavailable and
             clearedUnavailable (CL-008-08). An AudioContext that names the AudioEndpoint in
             use changes nothing, in every state.
             A NewAttempt opens the AudioEndpoint in use again in unavailable after
             SourceFailureReason::unsupportedFormat or invalidBlock on a SoundDevice
             (triedAgain); in every other state it changes nothing.
             What the capture gives on rxControl (SampleBlock, CaptureTie, CaptureMarks) is a
             rule of CL-008-02 and CL-007-11, not a transition. */
        @BuildStatus { build = ImplementationStatus::partial; }
        ref part capture : AudioCapture;
        attribute reopenWait : ReopenWait;
        attribute retryWaitMs : Integer {
            doc /* The wait before an attempt to open again, counted from the failure, as
                 ReopenWait gives it. */ }
        attribute reopenFollows : Boolean := false {
            doc /* True in unavailable while its error is SourceFailureReason::unavailable on a
                 SoundDevice: the AudioEndpoint failed with it at its opening or was lost with
                 it while it ran. False after every other error and on the native connection:
                 the capture then opens no AudioEndpoint by itself, only on a NewAttempt
                 (newAttemptOpens) or by an AudioContext that names another input
                 AudioEndpoint (CL-008-08). */ }
        attribute newAttemptOpens : Boolean := false {
            doc /* True in unavailable while its error is SourceFailureReason::unsupportedFormat
                 or invalidBlock on a SoundDevice: a NewAttempt opens the AudioEndpoint in use
                 again (CL-008-08). */ }
        attribute answersOpening : Boolean := false {
            doc /* True for a CaptureOpened or a CaptureFailed that answers the last
                 OpenInputAudioEndpoint the capture sent (CaptureOpened::request,
                 CaptureFailed::request): an answer to an opening sent before a change of
                 the AudioEndpoint answers none (CL-008-08). */ }
        attribute startsEpoch : Boolean := false {
            doc /* True for the first packet the capture takes after it starts running, and
                 for a packet that meets a loss of unknown length (CL-008-02). */ }

        entry; then closed;
        state closed;
        state opening;
        state running;
        state unavailable;

        transition configured first closed accept context : AudioContext
            via capture.control if context.config.inputAudioEndpoint != null
            do send new OpenInputAudioEndpoint(audioEndpoint = context.config.inputAudioEndpoint)
                via capture.soundDevice then opening;
        transition opened first opening accept CaptureOpened via capture.soundDevice
            if answersOpening then running {
            doc /* The receive stream starts; its first packet starts a new epoch. */ }
        transition openFailed first opening accept CaptureFailed via capture.soundDevice
            if answersOpening then unavailable {
            doc /* Reported with the error of the failure. */ }
        transition lost first running accept InputAudioEndpointLost via capture.soundDevice
            then unavailable {
            doc /* Reported with the error of the loss: SourceFailureReason::unavailable, or
                 SourceFailureReason::invalidBlock. */ }
        transition epochStarted first running accept NativePacket via capture.soundDevice
            if startsEpoch
            do send new EpochProposal() via capture.rxControl then running {
            doc /* A new epoch of the receive stream starts: at the first packet after the
                 opening, or at a loss of unknown length, which it names. */ }
        transition retried first unavailable accept after (retryWaitMs / 1000) [s]
            if reopenFollows
            do send new OpenInputAudioEndpoint(audioEndpoint = capture.inputAudioEndpoint)
                via capture.soundDevice then opening {
            doc /* The same AudioEndpoint. */ }
        transition triedAgain first unavailable accept NewAttempt via capture.control
            if newAttemptOpens
            do send new OpenInputAudioEndpoint(audioEndpoint = capture.inputAudioEndpoint)
                via capture.soundDevice then opening {
            doc /* The same AudioEndpoint. */
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition nativeAvailable first closed accept input : InputStatus
            via capture.native if input.available then running {
            doc /* The receive stream starts; its first packet starts a new epoch. */ }
        transition nativeDown first closed accept input : InputStatus via capture.native
            if not input.available then unavailable {
            doc /* Reported with SourceFailureReason::unavailable and the retryAfterMs of the
                 InputStatus. */ }
        transition nativeLost first running accept input : InputStatus via capture.native
            if not input.available then unavailable {
            doc /* Reported with SourceFailureReason::unavailable and the retryAfterMs of the
                 InputStatus. */ }
        transition nativeEpochStarted first running accept NativePacket via capture.native
            if startsEpoch
            do send new EpochProposal() via capture.rxControl then running {
            doc /* A new epoch of the receive stream starts: at the first packet after the
                 connection became available, or at a loss of unknown length, which it
                 names. */ }
        transition nativeStillLost first unavailable accept input : InputStatus
            via capture.native if not input.available then unavailable {
            doc /* Reported with the retryAfterMs of the InputStatus. */ }
        transition nativeBack first unavailable accept input : InputStatus via capture.native
            if input.available then running {
            doc /* The receive stream starts; its first packet starts a new epoch. */ }
        transition changedOpening first opening accept context : AudioContext
            via capture.control
            if context.config.inputAudioEndpoint != null
                and context.config.inputAudioEndpoint != capture.inputAudioEndpoint
            do action {
                send new CloseInputAudioEndpoint() via capture.soundDevice;
                send new OpenInputAudioEndpoint(audioEndpoint = context.config.inputAudioEndpoint)
                    via capture.soundDevice;
            }
            then opening {
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition clearedOpening first opening accept context : AudioContext
            via capture.control
            if context.config.inputAudioEndpoint == null and capture.inputAudioEndpoint != null
            do send new CloseInputAudioEndpoint() via capture.soundDevice then closed {
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition changedRunning first running accept context : AudioContext
            via capture.control
            if context.config.inputAudioEndpoint != null
                and context.config.inputAudioEndpoint != capture.inputAudioEndpoint
            do action {
                send new CloseInputAudioEndpoint() via capture.soundDevice;
                send new OpenInputAudioEndpoint(audioEndpoint = context.config.inputAudioEndpoint)
                    via capture.soundDevice;
            }
            then opening {
            doc /* The receive stream of the AudioEndpoint in use ends. */
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition clearedRunning first running accept context : AudioContext
            via capture.control
            if context.config.inputAudioEndpoint == null and capture.inputAudioEndpoint != null
            do send new CloseInputAudioEndpoint() via capture.soundDevice then closed {
            doc /* The receive stream of the AudioEndpoint in use ends. */
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition changedUnavailable first unavailable accept context : AudioContext
            via capture.control
            if context.config.inputAudioEndpoint != null
                and context.config.inputAudioEndpoint != capture.inputAudioEndpoint
            do send new OpenInputAudioEndpoint(audioEndpoint = context.config.inputAudioEndpoint)
                via capture.soundDevice then opening {
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition clearedUnavailable first unavailable accept context : AudioContext
            via capture.control
            if context.config.inputAudioEndpoint == null and capture.inputAudioEndpoint != null
            then closed {
            @BuildStatus { build = ImplementationStatus::target; }
            }
    }

    verification <'TC-002-003'> 'The state of the capture, its loss and its reopening' {
        subject capture : AudioCapture;
        @CaseLevel { level = 1; }
        enum def CaptureSource { enum soundDevice; enum native; enum none; }
        enum def AudioEndpointChange {
            enum none;
            enum otherWhileRunning {
                doc /* Another input AudioEndpoint named while the capture runs; its run needs
                     CaptureLifecycle::changedRunning built. */ }
            enum noneWhileRunning {
                doc /* No input AudioEndpoint named while the capture runs; its run needs
                     CaptureLifecycle::clearedRunning built. */ }
            enum otherWhileOpening {
                doc /* Another named after the OpenInputAudioEndpoint and before its answer; its
                     run needs CaptureLifecycle::changedOpening built. */ }
            enum noneWhileOpening {
                doc /* None named after the OpenInputAudioEndpoint and before its answer; its
                     run needs CaptureLifecycle::clearedOpening built. */ }
            enum otherWhileUnavailable {
                doc /* Another named after SourceFailureReason::unsupportedFormat at the
                     opening; its run needs that failure and
                     CaptureLifecycle::changedUnavailable built. */ }
            enum noneWhileUnavailable {
                doc /* None named after SourceFailureReason::unsupportedFormat at the opening;
                     its run needs that failure and CaptureLifecycle::clearedUnavailable
                     built. */ }
        }
        enum def Attempt {
            enum none;
            enum newAttempt {
                doc /* A NewAttempt after SourceFailureReason::unsupportedFormat at the
                     opening: the same AudioEndpoint is opened again; its run needs that
                     failure and CaptureLifecycle::triedAgain built. */ }
        }
        in source : CaptureSource default CaptureSource::soundDevice {
            ref varies :> capture.control.context; ref variesToo :> capture.native.input; }
        in change : AudioEndpointChange default AudioEndpointChange::none {
            ref varies :> capture.control.context; }
        in attempt : Attempt default Attempt::none { ref varies :> capture.control.newAttempt; }
        assert constraint changeOnSoundDevice {
            source == CaptureSource::soundDevice
                or (change == AudioEndpointChange::none and attempt == Attempt::none) }
        objective { verify 'CL-008-08'; }
    }
}
