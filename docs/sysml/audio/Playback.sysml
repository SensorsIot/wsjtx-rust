package WstxPlayback {
    private import ScalarValues::*;
    private import SI::s;
    private import WstxAudioPart::AudioOutput;
    private import WstxAudioControl::AudioContext;
    private import WstxAudioControl::ReopenWait;
    private import WstxAudioStreams::PlayTransmissionAudio;
    private import WstxAudioStreams::StopOutput;
    private import WstxAudioStreams::OpenOutputAudioEndpoint;
    private import WstxAudioStreams::CloseOutputAudioEndpoint;
    private import WstxAudioStreams::OutputOpened;
    private import WstxAudioStreams::OutputFailed;
    private import WstxAudioStreams::OutputAudioEndpointLost;
    private import WstxAudioStreams::PlayTaken;
    private import WstxAudioStreams::PlayRefused;
    private import WstxAudioStreams::TransmissionAudioPlayed;
    private import WstxAudioStreams::ChannelCount;
    private import WstxStationCommands::NewAttempt;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-009-14'> 'The output kept open' {
        subject output : AudioOutput;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, the output MUST keep the output AudioEndpoint of its
             configuration open, report its status at every moment, and open the
             AudioEndpoint again by itself after it goes missing, with a growing wait and
             without end; a missing AudioEndpoint halts nothing (TransmissionAudioPlayback,
             ReopenWait).
             The AudioEndpoint is the one AudioConfig::outputAudioEndpoint names. The
             configuration is the AudioContext the supervisor gives
             (WstxStationAuthority::'CL-005-08'); one that names an output AudioEndpoint
             while the output is closed opens it.
             In every other state the output takes up an AudioContext that names another
             output AudioEndpoint than the one in use, or none while one is in use: it closes
             the AudioEndpoint in use and opens the one named, or, with none named, stays
             closed. The AudioEndpoint in use is the one of the AudioContext the output took
             up last (AudioOutput::outputAudioEndpoint); an AudioContext that names it
             changes nothing.
             The AudioEndpoint is opened by the OpenOutputAudioEndpoint the output sends to
             the audio adapter; the answers that count are the OutputOpened or the
             OutputFailed of that opening, an answer to an opening sent before a change of
             the AudioEndpoint counts for none, and while it is open an
             OutputAudioEndpointLost tells that the AudioEndpoint is lost
             (WstxAudioAdapter::'CL-009-08').
             The AudioEndpoint in use is closed by a CloseOutputAudioEndpoint to the audio
             adapter while it is open or being opened; after a failure the adapter has
             released it already.
             After OutputFailureReason::unavailable and audioEndpointLost the output opens the
             same AudioEndpoint again by itself after the wait of ReopenWait, until an
             AudioContext names another one or none. After
             OutputFailureReason::unsupportedFormat, an error that trying again cannot cure,
             it makes no attempt by itself: it opens that AudioEndpoint again on the
             supervisor's NewAttempt, which a Tune or a save of a COM, radio or sound setting
             gives (WstxStationAuthority::'CL-006-07'), and another when an AudioContext names
             another one; meanwhile the station is halted (WstxRequirements::'FR-029'). A
             NewAttempt in every other case changes nothing. Between its attempts the output
             reports failed, with its OutputFailureReason. No output AudioEndpoint named is no
             fault: the output is closed.
             After a change of the AudioEndpoint the output reports opening, or closed with
             none named, and after it the outcome of the opening, as at the first one; the
             OutputStatus of that opening, and of that closed, is marked as a change
             (OutputStatus::audioEndpointChanged): an end by a change is no failure of the
             output AudioEndpoint.
             The state is given to Tx control as OutputStatus at station start (closed) and
             with every change.
             No part switches the output on or off: it follows from the configuration
             and from the AudioEndpoint. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: accepted settings take up the output "
                + "AudioEndpoint only when it changed (Configuration::impl::accept; "
                + "restart_audio_output in MainWindow::on_actionSettings_triggered)";
        }
        @DiffersFromSource {
            what = "WSJT-X opens its output AudioEndpoint at each transmission and each Tune "
                + "(Modulator::start, SoundOutput::restart with the AudioEndpoint of "
                + "SoundOutput::setFormat) and closes it after (Modulator::close, "
                + "SoundOutput::stop), so that an AudioEndpoint that failed, whatever the "
                + "failure, is opened again at the next transmission, and keeps the "
                + "AudioEndpoint it has when the accepted settings name none "
                + "(MainWindow::on_actionSettings_triggered); the station keeps it open while "
                + "it runs, so that an AudioEndpoint lost shows when it is lost, opens it again "
                + "by itself after the wait of ReopenWait when it is lost or missing, after a "
                + "format it refuses only on a NewAttempt of a Tune or a save of a COM, radio or "
                + "sound setting, and closes it when none is named ('CL-009-14').";
        }
        require WstxAudioAdapter::'CL-009-08' { in :>> adapter = backend.audioAdapter; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def TransmissionAudioPlayback {
        doc /* The output on a SoundDevice: the AudioEndpoint kept open (CL-009-14) and,
             inside open, the TransmissionAudio played (CL-009-06). A state is reported as
             the literal of OutputCondition of its name; open only groups.
             An event that no transition of the state takes, also one whose guards all
             fail, leaves the state as it is and makes the machine send nothing.
             An AudioContext that names an output AudioEndpoint opens it in closed
             (configured).
             In every other state an AudioContext is taken up only where it names another
             output AudioEndpoint, or none, than the one in use
             (AudioOutput::outputAudioEndpoint), by the transitions changedOpening,
             clearedOpening, changedOpen, clearedOpen, changedFailed and clearedFailed
             (CL-009-14). An AudioContext that names the AudioEndpoint in use changes
             nothing, in every state.
             A NewAttempt opens the AudioEndpoint in use again in failed after
             OutputFailureReason::unsupportedFormat (triedAgain); in every other state it
             changes nothing.
             SetScale while a TransmissionAudio plays changes its scale (CL-009-06). */
        ref part output : AudioOutput;
        attribute silencePrefillMs : Integer = 20 {
            doc /* Without a TransmissionAudio at most this much silence is queued, so the
                 first sample of a TransmissionAudio is delayed by no more. */ }
        attribute reopenWait : ReopenWait;
        attribute retryWaitMs : Integer {
            doc /* The wait before an attempt to open again, counted from the failure, as
                 ReopenWait gives it. */ }
        attribute reopenFollows : Boolean := false {
            doc /* True in failed while its error is OutputFailureReason::unavailable or
                 audioEndpointLost: the output opens the AudioEndpoint again by itself
                 (reopened). False after OutputFailureReason::unsupportedFormat: it opens it
                 again only on a NewAttempt (triedAgain) or when an AudioContext names another
                 one (CL-009-14). */ }
        attribute answersOpening : Boolean := false {
            doc /* True for an OutputOpened or an OutputFailed that answers the last
                 OpenOutputAudioEndpoint the output sent (OutputOpened::request,
                 OutputFailed::request): an answer to an opening sent before a change of the
                 AudioEndpoint answers none (CL-009-14). */ }

        entry; then closed;
        state closed;
        state opening;
        state open {
            state ready { doc /* The AudioEndpoint plays silence. */ }
            state playing;
            state finished;

            transition transmissionAudioTaken first ready accept PlayTransmissionAudio
                via output.txControl
                do send new PlayTaken() via output.txControl then playing;
            transition refusedPlaying first playing accept PlayTransmissionAudio
                via output.txControl
                do send new PlayRefused() via output.txControl then playing;
            transition refusedFinished first finished accept PlayTransmissionAudio
                via output.txControl
                do send new PlayRefused() via output.txControl then finished;
            transition transmissionAudioPlayed first playing accept TransmissionAudioPlayed
                via output.soundDevice
                then finished {
                doc /* A waveform only. */ }
            transition stoppedPlaying first playing accept StopOutput via output.txControl
                do send new StopOutput() via output.soundDevice then ready {
                doc /* The TransmissionAudio ends at once. */ }
            transition stoppedFinished first finished accept StopOutput via output.txControl
                then ready;
        }
        state failed { doc /* Reported with its OutputFailureReason. */ }

        transition configured first closed accept context : AudioContext
            via output.control if context.config.outputAudioEndpoint != null
            do send new OpenOutputAudioEndpoint(audioEndpoint = context.config.outputAudioEndpoint)
                via output.soundDevice then opening;
        transition refusedClosed first closed accept PlayTransmissionAudio via output.txControl
            do send new PlayRefused() via output.txControl then closed;
        transition outputOpened first opening accept OutputOpened via output.soundDevice
            if answersOpening then open.ready;
        transition openFailed first opening accept OutputFailed via output.soundDevice
            if answersOpening then failed;
        transition refusedOpening first opening accept PlayTransmissionAudio via output.txControl
            do send new PlayRefused() via output.txControl then opening;
        transition lost first open accept OutputAudioEndpointLost
            via output.soundDevice then failed {
            doc /* Reported with OutputFailureReason::audioEndpointLost. */ }
        transition reopened first failed accept after (retryWaitMs / 1000) [s]
            if reopenFollows
            do send new OpenOutputAudioEndpoint(audioEndpoint = output.outputAudioEndpoint)
                via output.soundDevice then opening {
            doc /* The same AudioEndpoint. */ }
        transition triedAgain first failed accept NewAttempt via output.control
            if not reopenFollows
            do send new OpenOutputAudioEndpoint(audioEndpoint = output.outputAudioEndpoint)
                via output.soundDevice then opening {
            doc /* The same AudioEndpoint. */
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition refusedFailed first failed accept PlayTransmissionAudio via output.txControl
            do send new PlayRefused() via output.txControl then failed;
        transition changedOpening first opening accept context : AudioContext
            via output.control
            if context.config.outputAudioEndpoint != null
                and context.config.outputAudioEndpoint != output.outputAudioEndpoint
            do action {
                send new CloseOutputAudioEndpoint() via output.soundDevice;
                send new OpenOutputAudioEndpoint(audioEndpoint = context.config.outputAudioEndpoint)
                    via output.soundDevice;
            }
            then opening {
            doc /* Reported with OutputStatus::audioEndpointChanged. */
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition clearedOpening first opening accept context : AudioContext
            via output.control if context.config.outputAudioEndpoint == null
            do send new CloseOutputAudioEndpoint() via output.soundDevice then closed {
            doc /* Reported with OutputStatus::audioEndpointChanged. */
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition changedOpen first open accept context : AudioContext
            via output.control
            if context.config.outputAudioEndpoint != null
                and context.config.outputAudioEndpoint != output.outputAudioEndpoint
            do action {
                send new CloseOutputAudioEndpoint() via output.soundDevice;
                send new OpenOutputAudioEndpoint(audioEndpoint = context.config.outputAudioEndpoint)
                    via output.soundDevice;
            }
            then opening {
            doc /* A TransmissionAudio that plays ends at once. Reported with
                 OutputStatus::audioEndpointChanged. */
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition clearedOpen first open accept context : AudioContext
            via output.control if context.config.outputAudioEndpoint == null
            do send new CloseOutputAudioEndpoint() via output.soundDevice then closed {
            doc /* A TransmissionAudio that plays ends at once. Reported with
                 OutputStatus::audioEndpointChanged. */
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition changedFailed first failed accept context : AudioContext
            via output.control
            if context.config.outputAudioEndpoint != null
                and context.config.outputAudioEndpoint != output.outputAudioEndpoint
            do send new OpenOutputAudioEndpoint(audioEndpoint = context.config.outputAudioEndpoint)
                via output.soundDevice then opening {
            doc /* Reported with OutputStatus::audioEndpointChanged. */
            @BuildStatus { build = ImplementationStatus::target; }
            }
        transition clearedFailed first failed accept context : AudioContext
            via output.control if context.config.outputAudioEndpoint == null then closed {
            doc /* Reported with OutputStatus::audioEndpointChanged. */
            @BuildStatus { build = ImplementationStatus::target; }
            }
    }

    requirement <'CL-009-06'> 'A TransmissionAudio played' {
        subject output : AudioOutput;
        in ref backend : WstxShack::Backend;
        doc /* On each PlayTransmissionAudio Tx control gives it, the output MUST play the
             TransmissionAudio on its open AudioEndpoint until all of a waveform is played or
             the TransmissionAudio is stopped, and report it playing and then finished
             (TransmissionAudioPlayback).
             A PlayTransmissionAudio is taken only while the output is ready, and answered
             with PlayTaken; in every other state it is refused with PlayRefused, which names
             the state, and in failed also its OutputFailureReason.
             A PlayTransmissionAudio with a toneHz is a tone, and its samples are not used;
             one without is a waveform. A PlayTransmissionAudio taken is played whatever its
             skip, scale and toneHz: a skip at or beyond the end of its samples gives a
             waveform with no sample from skip on.
             The frames of the TransmissionAudio go to the AudioEndpoint the output keeps
             open; the TransmissionAudioPlayed that names the frames that end a waveform
             (OutputSamples::endsWaveform) ends it, and a StopOutput while the
             TransmissionAudio plays goes on to the adapter, which drops the frames not yet
             played (WstxAudioAdapter::'CL-009-15').
             The frames of the TransmissionAudio are marked as frames of a TransmissionAudio
             (OutputSamples::ofTransmissionAudio). While the AudioEndpoint is open and no
             TransmissionAudio plays (ready, finished), the output gives silence, at most
             silencePrefillMs ahead of the AudioEndpoint, in frames not so marked.
             A failure of the AudioEndpoint while the TransmissionAudio plays ends the
             TransmissionAudio (CL-009-14), and so does a change of the output AudioEndpoint
             while it plays, to another AudioEndpoint or to none (CL-009-14): the
             TransmissionAudio ends at once; the close of the AudioEndpoint drops its frames
             not yet played, no TransmissionAudioPlayed comes for them, and nothing of the
             TransmissionAudio plays after the close, on either AudioEndpoint.
             The TransmissionAudio goes to every channel of the AudioEndpoint, each sample
             multiplied by the scale and limited to full scale.
             A waveform plays from its sample skip to its last sample; the frames that end
             it are the last the output gives until TransmissionAudioPlayed or a StopOutput.
             A waveform with no sample from skip on ends at once: the first frames the
             output gives for it are the frames that end it. A tone plays until it is
             stopped.
             SetScale changes the scale of the TransmissionAudio that plays from its next
             sample; a tone keeps its phase.
             No time is promised under load: frames the output gives late leave the
             AudioEndpoint playing silence until they come, and the TransmissionAudio goes on
             from where it was, unless the AudioEndpoint has played no frame for longer than
             OutputLimits::stallMs while the TransmissionAudio plays: then it is lost
             (WstxAudioAdapter::'CL-009-08'). */
        @DiffersFromSource {
            what = "WSJT-X plays the audio of a transmission under way on to its end on the "
                + "output AudioEndpoint it started on and opens the new output AudioEndpoint at "
                + "the next transmission (SoundOutput::setFormat, Modulator::start, "
                + "SoundOutput::restart); the station ends the TransmissionAudio that plays at "
                + "once, and nothing more of it reaches the radio ('CL-009-06').";
        }
        require WstxAudioAdapter::'CL-009-15' { in :>> adapter = backend.audioAdapter; }
        assume 'CL-009-14' { in :>> output = output; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-008-007'> 'The state of the output, its loss and its reopening' {
        subject output : AudioOutput;
        @CaseLevel { level = 1; }
        enum def AudioEndpointChange {
            enum none;
            enum otherWhileOpen {
                doc /* Another output AudioEndpoint named while it is open; its run needs
                     TransmissionAudioPlayback::changedOpen built. */ }
            enum noneWhileOpen {
                doc /* No output AudioEndpoint named while it is open; its run needs
                     TransmissionAudioPlayback::clearedOpen built. */ }
            enum otherWhileOpening {
                doc /* Another named after the OpenOutputAudioEndpoint and before its answer;
                     its run needs TransmissionAudioPlayback::changedOpening built. */ }
            enum noneWhileOpening {
                doc /* None named after the OpenOutputAudioEndpoint and before its answer; its
                     run needs TransmissionAudioPlayback::clearedOpening built. */ }
            enum otherWhileFailed {
                doc /* Another named after a failure, before the output opens the AudioEndpoint
                     again; its run needs an OutputFailed and
                     TransmissionAudioPlayback::changedFailed built. */ }
            enum noneWhileFailed {
                doc /* None named after a failure, before the output opens the AudioEndpoint
                     again; its run needs an OutputFailed and
                     TransmissionAudioPlayback::clearedFailed built. */ }
        }
        enum def Attempt {
            enum none;
            enum newAttempt {
                doc /* A NewAttempt after OutputFailureReason::unsupportedFormat at the
                     opening: the same AudioEndpoint is opened again; its run needs that
                     failure and TransmissionAudioPlayback::triedAgain built. */ }
        }
        in outputNamed : Boolean default true { ref varies :> output.control.context; }
        in change : AudioEndpointChange default AudioEndpointChange::none {
            ref varies :> output.control.context; }
        in attempt : Attempt default Attempt::none { ref varies :> output.control.newAttempt; }
        assert constraint changeOfNamedAudioEndpoint {
            outputNamed or (change == AudioEndpointChange::none and attempt == Attempt::none) }
        objective { verify 'CL-009-14'; }
    }

    verification <'TC-008-004'> 'A TransmissionAudio on an output AudioEndpoint' {
        subject output : AudioOutput;
        @CaseLevel { level = 1; }
        enum def TransmissionAudioKind {
            enum waveform;
            enum tone;
            enum emptyWaveform { doc /* A waveform with no sample from skip on. */ }
        }
        enum def DuringTransmissionAudio {
            enum none; enum setScale; enum stop;
            enum audioEndpointChanged {
                doc /* The output AudioEndpoint changed while the TransmissionAudio plays; its
                     run needs TransmissionAudioPlayback::changedOpen built. */ }
            enum lateFrames {
                doc /* The output gives frames of the TransmissionAudio late: the
                     AudioEndpoint has played all it was given, and the next frames come
                     within OutputLimits::stallMs; its run needs the output held back while
                     the TransmissionAudio plays. */ }
        }
        in transmissionAudio : TransmissionAudioKind default TransmissionAudioKind::waveform {
            ref varies :> output.txControl.play; }
        in channels : ChannelCount default ChannelCount::two {
            ref varies :> output.soundDevice.outputOpened.format.channels; }
        in during : DuringTransmissionAudio default DuringTransmissionAudio::none {
            ref varies :> output.txControl.level; ref variesToo :> output.txControl.stop;
            ref variesAlso :> output.control.context;
            ref variesAsWell :> output.soundDevice.frames; }
        objective { verify 'CL-009-06'; }
    }
}
