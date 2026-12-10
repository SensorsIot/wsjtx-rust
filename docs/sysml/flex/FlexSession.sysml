package WstxFlexSession {
    private import ScalarValues::*;
    private import SI::s;
    private import WstxFlexAdapterPart::FlexAdapter;
    private import WstxStationCommands::StationRunEnds;
    private import WstxStationCommands::NewAttempt;
    private import WstxFlexControl::NativeAssignment;
    private import WstxFlexControl::TuneRadio;
    private import WstxFlexControl::TuneRefused;
    private import WstxFlexControl::TuneFailed;
    private import WstxFlexControl::RadioTuned;
    private import WstxRadioControl::ControlFailureReason;
    private import WstxAudioStreams::NativeRate;
    private import WstxAudioStreams::ChannelCount;
    private import WstxAudioStreams::InputStatus;
    private import WstxAudioStreams::NativeFormat;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::NotStated;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-013-01'> 'The session with the radio' {
        subject adapter : FlexAdapter;
        doc /* From the NativeAssignment at station start to the StationRunEnds of the
             StationRun, the Flex adapter MUST keep one session at a time with the shack's
             FlexRadio over the radio's own network API, set up a new one by itself after every
             failure that trying again can cure, halt the station after one that it cannot,
             and report its status (SessionLifecycle).
             The supervisor gives the NativeAssignment once, at station start
             (WstxStartup::'CL-005-09'); its NativeIntent and FlexShackConfig apply for the
             StationRun.
             A session is the control connection to one radio with the client, the slice
             and the receive stream the adapter has on it. Each attempt, begun by
             SessionLifecycle::started, ::retried, ::retriedConflict or ::triedAgain, is one
             setup by CL-013-02; its end is the attempt's: setUp, or the SessionFailureReason
             that ends it.
             Every session keeps to CL-013-04 for its own slice and stream: those the radio
             reports under its RadioGreeting::handle.
             Every command the session sends, in an attempt and while ready, is one of
             CL-013-05.
             The input's status for the whole StationRun, and each ready session's stream from its
             setUp to its end, are given to audio by CL-013-06.
             One command is open at a time: the next is sent when the CommandLineAnswer of
             the one before has come or stepSeconds have passed; a CommandLineAnswer that
             comes later is passed over.
             The adapter gives SessionStatus at station start and with every change of a
             feature but SliceReading::observedAt.
             A ready session ends with transportLost when the control connection ends, with
             protocolError when the radio sends what the adapter cannot follow, with
             resourceLost when the radio stops reporting the slice or the stream under the
             adapter's handle, and with daxChannelConflict when a slice with a lower number
             uses the adapter's DAX channel. The check of the slice and the
             stream finds resourceLost before daxChannelConflict, and the order counts: the
             two can both apply (the slice reported under another handle, on a channel that a
             slice with a lower number uses), and resourceLost decides.
             Every end of an attempt or a session closes the control connection where one is
             open; the radio then removes the client with its slice and stream.
             The errors that trying again cannot cure are incompatibleAPI, antennaUnavailable
             and protocolError; every other SessionFailureReason is one that trying again can
             cure.
             After an error that trying again can cure the next attempt follows by itself
             after retryWaitMs, without end, and halts nothing: firstRetryMs after the first
             failure of the StationRun, after a session that was ready and after the failure
             of an attempt that a NewAttempt began, otherwise twice the wait before, up to
             maxRetryMs. SessionStatus::retryAfterMs gives it.
             After an error that trying again cannot cure the adapter makes no attempt by
             itself (halted): the next attempt begins on the supervisor's NewAttempt, which a
             Tune or a save of a COM, radio or sound setting gives
             (WstxStationAuthority::'CL-006-07'); meanwhile the station is halted
             (WstxRequirements::'FR-029'). A NewAttempt in every other state changes
             nothing.
             On the StationRunEnds of the end of the StationRun (WstxStartup::StationRun) the
             adapter closes the control connection and makes no attempt after it.
             What the session cannot repair it reports in SessionStatus (error, ready false)
             to the station, which shows it (the view nativeSession,
             WstxStationAuthority::'CL-006-07'). */
        require 'CL-013-02' { in :>> adapter = adapter; }
        require 'CL-013-04' { in :>> adapter = adapter; }
        require 'CL-013-05' { in :>> adapter = adapter; }
        require 'CL-013-06' { in :>> adapter = adapter; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def SessionLifecycle {
        doc /* The adapter's sessions with the radio, one at a time. A state is reported as
             the literal of SessionCondition of its name (SessionStatus::condition). An event
             in a state with no transition for it leaves the state as it is. InputStatus,
             NativeFormat and the answers to TuneRadio stand on the transitions. What the
             adapter does and sends whatever the state is a rule: SessionStatus (CL-013-01,
             CL-013-07), the commands, the datagrams and the close of the control
             connection (CL-013-01, CL-013-02, CL-013-04, CL-013-05), the packets in ready
             (CL-013-06). */
        ref part adapter : FlexAdapter;
        attribute stepSeconds : Integer = 5 {
            doc /* The radio has this long to take the control connection, to answer a
                 command and to report what the adapter waits for. */ }
        attribute firstRetryMs : Integer = 1000;
        attribute maxRetryMs : Integer = 4000;
        attribute intake : StreamIntake { doc /* The stream given to audio (CL-013-06). */ }
        attribute assigned : Boolean {
            doc /* True from started on; never false again. */ }
        attribute radioChosen : Boolean {
            doc /* True when the current attempt has chosen a radio (CL-013-02 step 1): at
                 once with a saved address (FlexShackConfig::radioAddress), otherwise when
                 listenSeconds are over and the one radio heard takes a client. False when an
                 attempt begins (started, retried, retriedConflict, triedAgain). */ }
        attribute choiceFailed : Boolean {
            doc /* True when the listening of the current attempt has ended without a
                 choice. False when an attempt begins. */ }
        attribute setupDone : Boolean {
            doc /* True when step 11 of CL-013-02 has passed. False when an attempt
                 begins (started, retried, retriedConflict, triedAgain). */ }
        attribute attemptFailed : Boolean {
            doc /* True when the current attempt ends with a SessionFailureReason: a step
                 fails, the control connection ends, or the radio sends a line the adapter
                 cannot read (WstxFlexApi::ControlLines). False when an attempt begins. */ }
        attribute sessionEnded : Boolean {
            doc /* True when the ready session ends with an error of CL-013-01, also during
                 a tune. False on the entry into ready. */ }
        attribute conflictFailure : Boolean {
            doc /* True when the error that ends the current attempt or session is
                 clientIdentityInUse, ownershipAmbiguous, sliceOwnership or
                 daxChannelConflict. False when an attempt begins. */ }
        attribute haltFailure : Boolean {
            doc /* True when the error that ends the current attempt or session is one that
                 trying again cannot cure (CL-013-01): incompatibleAPI, antennaUnavailable or
                 protocolError. Never true with conflictFailure. False when an attempt
                 begins. */ }
        attribute retryWaitMs : Integer {
            doc /* The wait before the next attempt (CL-013-01), counted from the
                 failure. */ }
        ref item openTune : TuneRadio[0..1] {
            doc /* The TuneRadio carried out and not yet answered: from tuneTaken to its
                 answer (tuned, tuneNotConfirmed, lost, channelTaken, sessionHalted, ended);
                 absent
                 otherwise. */ }
        attribute tuneConfirmed : Boolean {
            doc /* True when a StatusLine of the slice shows openTune's frequency with
                 OwnSlice::sliceMode, or at once when the tune has nothing to write
                 (CL-013-07). False when a TuneRadio is taken. */ }
        attribute tuneFailed : Boolean {
            doc /* True when the radio refuses a command of the open tune, or no such
                 StatusLine comes within stepSeconds from its start. False when a
                 TuneRadio is taken. */ }
        attribute tuneError : ControlFailureReason {
            doc /* With tuneFailed: rejected for a refusal, timeout otherwise. */ }

        entry; then running;
        state running {
            doc /* Groups the states before the end of the StationRun; it has no meaning of
                 its own. */
            entry; then discovering;
            state discovering {
                doc /* Before the NativeAssignment of station start the adapter waits for it; in an
                     attempt it looks for a radio (CL-013-02 step 1), and with a saved
                     address the state is passed at once. */ }
            state connecting {
                doc /* A radio is chosen and the session is being set up (CL-013-02 steps 2
                     to 11). */ }
            state ready {
                doc /* The slice and the stream are the adapter's; packets are given to audio
                     and the slice can be tuned. */ }
            state unavailable {
                doc /* The last attempt or session failed with a SessionFailureReason that
                     trying again can cure and that is no conflict; the next attempt waits. */ }
            state conflict {
                doc /* It failed with clientIdentityInUse, ownershipAmbiguous,
                     sliceOwnership or daxChannelConflict; the next attempt waits. */ }
            state halted {
                doc /* The last attempt or session failed with an error that trying again
                     cannot cure; no attempt follows until a NewAttempt. */ }

            transition started first discovering accept NativeAssignment via adapter.control
                if not assigned
                do send new InputStatus(available = false) via adapter.samples
                then discovering {
                doc /* The report at station start; the first attempt begins. */ }
            transition chosen first discovering accept when radioChosen then connecting;
            transition notChosen first discovering accept when choiceFailed
                do send new InputStatus(available = false, retryAfterMs = retryWaitMs)
                    via adapter.samples
                then unavailable;
            transition setUp first connecting accept when setupDone
                do action {
                    send new InputStatus(available = true) via adapter.samples;
                    send new NativeFormat(rate = intake.rate, channels = intake.channels)
                        via adapter.samples;
                }
                then ready {
                doc /* SessionStatus::session is one higher. */ }
            transition setupFailed first connecting
                accept when attemptFailed and not conflictFailure and not haltFailure
                do send new InputStatus(available = false, retryAfterMs = retryWaitMs)
                    via adapter.samples
                then unavailable;
            transition setupConflict first connecting
                accept when attemptFailed and conflictFailure
                do send new InputStatus(available = false, retryAfterMs = retryWaitMs)
                    via adapter.samples
                then conflict;
            transition setupHalted first connecting accept when attemptFailed and haltFailure
                do send new InputStatus(available = false) via adapter.samples
                then halted;
            transition lost first ready
                accept when sessionEnded and not conflictFailure and not haltFailure
                do action {
                    send new InputStatus(available = false, retryAfterMs = retryWaitMs)
                        via adapter.samples;
                    if openTune != null {
                        send new TuneFailed(request = openTune, error
                            = ControlFailureReason::unavailable)
                            via adapter.control;
                    }
                }
                then unavailable;
            transition channelTaken first ready accept when sessionEnded and conflictFailure
                do action {
                    send new InputStatus(available = false, retryAfterMs = retryWaitMs)
                        via adapter.samples;
                    if openTune != null {
                        send new TuneFailed(request = openTune, error
                            = ControlFailureReason::unavailable)
                            via adapter.control;
                    }
                }
                then conflict;
            transition sessionHalted first ready accept when sessionEnded and haltFailure
                do action {
                    send new InputStatus(available = false) via adapter.samples;
                    if openTune != null {
                        send new TuneFailed(request = openTune, error
                            = ControlFailureReason::unavailable)
                            via adapter.control;
                    }
                }
                then halted;
            transition retried first unavailable accept after (retryWaitMs / 1000) [s]
                do send new InputStatus(available = false) via adapter.samples
                then discovering {
                doc /* Counted from the failure. */ }
            transition retriedConflict first conflict accept after (retryWaitMs / 1000) [s]
                do send new InputStatus(available = false) via adapter.samples
                then discovering;
            transition triedAgain first halted accept NewAttempt via adapter.control
                then discovering {
                doc /* The next attempt begins. */ }
            transition tuneTaken first ready accept tune : TuneRadio via adapter.control
                if openTune == null
                then ready {
                doc /* The tune runs by CL-013-07; openTune is this TuneRadio. */ }
            transition refusedBusy first ready accept tune : TuneRadio via adapter.control
                if openTune != null
                do send new TuneRefused(request = tune) via adapter.control
                then ready {
                doc /* The open tune goes on. */
                @BuildStatus { build = ImplementationStatus::partial; }
            }
            transition tuned first ready accept when tuneConfirmed
                do send new RadioTuned(request = openTune) via adapter.control
                then ready;
            transition tuneNotConfirmed first ready accept when tuneFailed
                do send new TuneFailed(request = openTune, error = tuneError)
                    via adapter.control
                then ready;
            transition refusedDiscovering first discovering
                accept tune : TuneRadio via adapter.control
                do send new TuneRefused(request = tune) via adapter.control
                then discovering;
            transition refusedConnecting first connecting
                accept tune : TuneRadio via adapter.control
                do send new TuneRefused(request = tune) via adapter.control
                then connecting;
            transition refusedUnavailable first unavailable
                accept tune : TuneRadio via adapter.control
                do send new TuneRefused(request = tune) via adapter.control
                then unavailable;
            transition refusedConflict first conflict accept tune : TuneRadio via adapter.control
                do send new TuneRefused(request = tune) via adapter.control
                then conflict;
            transition refusedHalted first halted accept tune : TuneRadio via adapter.control
                do send new TuneRefused(request = tune) via adapter.control
                then halted;
        }
        state stopped {
            doc /* The StationRun has ended (StationRunEnds): the control connection is closed
                 and no attempt follows. It has no way out. */ }
        transition refusedStopped first stopped accept tune : TuneRadio via adapter.control
            do send new TuneRefused(request = tune) via adapter.control
            then stopped;

        transition ended first running accept StationRunEnds via adapter.control
            do action {
                send new InputStatus(available = false) via adapter.samples;
                if openTune != null {
                    send new TuneFailed(request = openTune, error
                        = ControlFailureReason::unavailable)
                        via adapter.control;
                }
            }
            then stopped {
            doc /* From discovering, connecting and halted the InputStatus repeats its value;
                 the capture takes it without a change. */ }
    }

    requirement <'CL-013-05'> 'Receive only' {
        subject adapter : FlexAdapter;
        doc /* In each session, from its first command to its end, the Flex adapter MUST send
             the radio the commands of its receive session and no other, so that nothing it
             sends keys the radio or reaches another client (WstxFlexApi::FlexCommandWord);
             the keying and the release of the radio for radio control are CL-013-09's.
             Every CommandLine carries one of FlexCommandWord; the one datagram the adapter
             sends is the Registration; to find a radio it sends nothing.
             No command of the receive session keys the radio or carries the source's tx, so
             no end of an attempt or a session (the end of the StationRun, a lost connection, a
             command the radio refuses, a close the radio does not see) has the adapter key
             the radio. */
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-023-002'> 'The session kept by itself' {
        subject adapter : FlexAdapter;
        @CaseLevel { level = 3; }
        enum def EndMoment {
            enum ready;
            enum connecting;
            enum waiting {
                doc /* No control connection open: in unavailable after the last attempt
                     failed, also standing for discovering and conflict. */ }
        }
        enum def FailuresBefore {
            enum 'none';
            enum one { doc /* Needs one attempt that failed right before. */ }
            enum toMax {
                doc /* Needs four attempts that failed in a row right before: twice the
                     wait after the third is more than maxRetryMs, so the wait after the
                     fourth is maxRetryMs. */ }
            enum readyBetween {
                doc /* Needs an attempt that failed, then a ready session that a failure
                     ends. */ }
        }
        enum def FailureCure {
            enum byRetry;
            enum byNewAttempt {
                doc /* Needs a failure with incompatibleAPI, then a NewAttempt, then a
                     RadioGreeting of the admitted version. */ }
        }
        in endAt : EndMoment default EndMoment::ready {
            ref varies :> adapter.control.stationRunEnds; }
        in before : FailuresBefore default FailuresBefore::'none' {
            doc /* The attempts that failed before the last attempt of the StationRun, the one
                 in or after which StationRunEnds comes. */
            ref varies :> adapter.radio.announcement; ref variesToo :> adapter.radio.status; }
        in cure : FailureCure default FailureCure::byRetry {
            ref varies :> adapter.radio.greeting; ref variesToo :> adapter.control.newAttempt; }
        objective { verify 'CL-013-01'; verify 'CL-013-05'; }
    }

    requirement <'CL-013-02'> 'A session set up from the profile\'s configuration' {
        subject adapter : FlexAdapter;
        doc /* For each attempt of its session (CL-013-01), the Flex adapter MUST set up the
             session from NativeIntent, FlexShackConfig and the frequency CL-013-07 confirmed
             last, with the shack's FlexRadio where it speaks the admitted version of the API,
             whatever its model and firmware, and take up a client
             identity, a slice, a DAX channel and a stream only where the radio shows them
             free or the adapter's own, until the session is ready or the attempt ends with
             its SessionFailureReason (RadioChoice, OwnSlice).
             The steps follow in this order, and the order counts. A failure ends the
             attempt with the SessionFailureReason named. Outside step 4, a CommandLineAnswer
             that refuses a command other than FlexCommandWord::sliceRemove ends it, with
             radioRefused where no other error is named, and SessionStatus::radioCode gives
             its code; and a CommandLineAnswer, a RadioGreeting or an awaited StatusLine that
             does not come within stepSeconds ends it with timeout.
             Of neighbouring checks these cannot both apply: the four ends of step 1;
             transportLost and a RadioGreeting that does not come; a RadioGreeting that does
             not come and incompatibleAPI; capacitySlices and sliceOwnership; a refused
             streamCreate and a CommandLineAnswer that names another stream; an end of step 1
             and transportLost, since no connection is opened without a chosen radio;
             capacitySlices and a sliceCreate CommandLineAnswer that names no slice number,
             since a CommandLineAnswer with a capacity code refuses the command; that
             CommandLineAnswer and sliceOwnership, since no slice is then awaited. Every
             other two neighbouring checks can both apply, and the first decides.
             In connecting a loss of the slice or the stream is not looked for: a StatusLine
             a step awaits and does not see ends the attempt with timeout (attemptFailed). A
             loss or a DAX conflict after the step that showed the slice or stream is found
             by the first check in ready: sessionEnded, with resourceLost (lost) or
             daxChannelConflict (channelTaken).
             1. The shack has one FlexRadio (WstxRequirements::'FR-022'), and the adapter takes
             a slice of no other. With FlexShackConfig::radioAddress the adapter chooses the
             radio at that address at once and listens for no Announcement. Without it the
             adapter listens for Announcements for listenSeconds at
             FlexShackConfig::discoveryAddress, or on every address of the PC at the source's
             port, beside the other stations of the PC; radios are told apart by their
             serial. When listenSeconds are over it chooses the one radio it heard, at the
             address and port its last Announcement names, where that Announcement says the
             radio takes a client. The attempt ends with discoveryUnavailable when the
             adapter could not listen, with radioNotFound when it heard no radio, with
             severalRadios when it heard more than one, whatever clients they take, and with
             capacityClients when the one radio it heard takes no client.
             2. The control connection is opened within stepSeconds (transportLost) and the
             RadioGreeting read (timeout).
             3. RadioGreeting::version is compared with ProtocolVersion::admitted before the
             first command; another version ends the attempt with incompatibleAPI, no
             command is sent, and FlexRadioReading::protocol shows it.
             4. With a saved address the radio's facts come from its answer to
             FlexCommandWord::info. An info that is refused or not answered within
             stepSeconds leaves the facts empty, and the attempt goes on.
             5. FlexCommandWord::subClientAll, then
             FlexCommandWord::clientStartPersistenceOff, whose CommandLineAnswer shows that
             the list of clients has come. A client that carries NativeIntent::clientId,
             compared without regard to capitals, ends the attempt with clientIdentityInUse
             before FlexCommandWord::clientGui is sent.
             6. FlexCommandWord::clientGui with NativeIntent::clientId,
             FlexCommandWord::subSliceAll and FlexCommandWord::subDaxAll. A slice in use
             that the radio already gives RadioGreeting::handle ends the attempt with
             ownershipAmbiguous, and the slice is left as it is. The CommandLineAnswer of
             FlexCommandWord::subDaxAll shows that the slices have come: the check for
             ownershipAmbiguous, and the choice of the DAX channel in step 9, read the
             slices the radio has reported by then.
             7. FlexCommandWord::clientUdpport with the PC's UDP port of the stream and no
             address: the radio sends to the address the control connection comes from.
             With a saved address a Registration goes from that port at once, and every
             keepAliveSeconds while the session is ready, until it ends, to
             FlexShackConfig::registerPort or to the radio's two registration ports.
             8. FlexCommandWord::sliceCreate with NativeIntent::rxAntenna and
             OwnSlice::sliceMode, without a frequency. A CommandLineAnswer with one of
             WstxFlexApi::CapacityCodes::codes is capacitySlices. A sliceCreate
             CommandLineAnswer that names no slice number is protocolError. The slice is
             created when a StatusLine shows it in use under a handle; another handle than
             RadioGreeting::handle is sliceOwnership, whatever the slice's antenna, and the
             slice is left as it is. A slice with another antenna is removed
             (FlexCommandWord::sliceRemove): antennaUnavailable. The created slice's RadioMode is
             not read back.
             9. The DAX channel is the lowest of the source's channels that no slice the
             radio reports uses; with none free the slice is removed: capacityDax.
             FlexCommandWord::sliceSet gives the slice that channel unless it has it, and a
             StatusLine must show it. A stream of another client on a channel no slice uses
             is the radio's to refuse: radioRefused (step 10).
             10. FlexCommandWord::streamCreate for that channel; when it is refused the
             slice is removed: radioRefused. The stream is the adapter's when a StatusLine
             shows a DAX receive stream of that channel under RadioGreeting::handle; a
             streamCreate CommandLineAnswer that names another stream than the StatusLine
             shows is protocolError; one that names none is passed over.
             In steps 8 to 10 an awaited StatusLine must come within stepSeconds from the
             command's CommandLineAnswer. The attempt ends with the error named, whatever
             the sliceRemove's answer; the adapter waits for that CommandLineAnswer up to
             stepSeconds before it closes.
             11. With a frequency confirmed before in the StationRun, the slice of this attempt is
             brought to the frequency CL-013-07 confirmed last; a failure ends the attempt
             with radioRefused, timeout, transportLost or protocolError.
             12. The session is ready (SessionLifecycle::setUp). */
        require 'CL-013-07' { in :>> adapter = adapter; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def RadioChoice {
        doc /* Which radio a session is opened with, and how its stream finds the PC. */
        attribute listenSeconds : Integer = 3;
        attribute keepAliveSeconds : Integer = 5;
    }
    attribute def OwnSlice {
        doc /* The adapter's slice. */
        attribute sliceMode : String = "DIGU" {
            doc /* The RadioMode of the adapter's slice by the source's name: digital upper
                 sideband, the RadioMode USB with data. */ }
    }

    requirement <'CL-013-04'> 'Only its own slice and stream on a shared radio' {
        subject adapter : FlexAdapter;
        doc /* In each session, from its first command to its end, the Flex adapter MUST
             change only the slice it created and take samples only from the stream it
             created, each as long as the radio reports it under the adapter's handle of that
             session.
             The adapter's handle is RadioGreeting::handle of the current session. A handle,
             a slice number and a stream identity of an earlier session count for nothing.
             Every FlexCommandWord::sliceSet, FlexCommandWord::sliceTune and
             FlexCommandWord::sliceRemove names the adapter's own slice; a slice is removed
             only while the radio still reports it under the adapter's handle.
             A StreamPacket is taken when it comes from the address of the session's radio
             and carries the identity of the adapter's stream; every other datagram at the
             stream's port is discarded.
             What another client has stays as it is: its client, its slice, its DAX
             channel and its stream. */
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-023-003'> 'A session set up on a shared radio' {
        subject adapter : FlexAdapter;
        @CaseLevel { level = 3; }
        enum def RadioPath {
            enum discovered;
            enum discoveredAt { doc /* Needs an Announcement at that address. */ }
            enum saved;
            enum savedWithPort;
            enum severalHeard { doc /* Needs Announcements of two radios. */ }
        }
        enum def OtherClients {
            enum 'none';
            enum anotherStation;
            enum earlierSession {
                doc /* The radio still sends the stream of the station's session before to
                     the stream's port, and reports a slice with the slice number the station
                     had under another client's handle; no client carries the profile's
                     client identity. */ }
        }
        in path : RadioPath default RadioPath::discovered {
            ref varies :> adapter.control.assignment.shack.radioAddress;
            ref variesToo :> adapter.control.assignment.shack.discoveryAddress;
            ref variesAlso :> adapter.control.assignment.shack.registerPort;
            ref variesWith :> adapter.radio.announcement; }
        in others : OtherClients default OtherClients::'none' {
            ref varies :> adapter.radio.status; }
        in tunedBefore : Boolean default false {
            doc /* true needs a tune confirmed in a session that is then lost; the next
                 attempt brings its slice to that frequency. */
            ref varies :> adapter.control.tune; }
        objective { verify 'CL-013-02'; verify 'CL-013-04'; }
    }

    requirement <'CL-013-06'> 'The stream given to audio' {
        subject adapter : FlexAdapter;
        doc /* From the NativeAssignment at station start to the end of the StationRun, the
             Flex adapter MUST report to audio whether the input can deliver, and from each
             setUp of its session to the session's end give audio the radio's receive stream
             as packets of the form audio takes from any radio connection, with every loss
             it can tell from the count or from a pause marked (StreamIntake).
             InputStatus and NativeFormat are given as SessionLifecycle's transitions send
             them; NativeFormat comes after
             each InputStatus available and before the first packet. Outside ready no packet
             is given.
             It takes only its own stream (CL-013-04) and only the one format of
             StreamPacket; a StreamPacket of another format, or with a sample that is not
             finite, is discarded.
             Each frame of a StreamPacket stands twice in the NativePacket, one after the
             other; both channels are given.
             StreamPackets are given on in the order of StreamPacket::count, in which 0
             follows 15. The turn is the count due next; the newest is the last StreamPacket
             taken as new. The turns waited for run from the turn to the newest; there are
             none once the newest is given on. A StreamPacket whose count is a turn waited
             for fills that turn, or comes twice where one of that count waits already.
             Another whose count is one to eight places after the newest is new and becomes
             the newest; so is the first of a session, and the first after the count starts
             over, whose count is then the turn. Every other StreamPacket is late: its turn
             was given on or given up. A late StreamPacket, and one that comes twice, is
             discarded; every other waits for its turn. A turn whose StreamPacket is missing
             is given up when reorderPackets StreamPackets wait behind it. The turns given up
             before a StreamPacket form one silent NativePacket of twice that StreamPacket's
             frames for each of them; that StreamPacket starts a new NativePacket.
             A pause of more than unknownGapMs between two StreamPackets is a loss of
             unknown length: what waits is given on first, the count starts over with the
             next StreamPacket, and the NativePacket that contains it has
             NativePacket::discontinuity. This rule goes before the one of eight in a row,
             and the order counts: the two can both apply, and the pause decides.
             After eight or more StreamPackets lost in a row with no pause of more than
             unknownGapMs before the next one, the count cannot tell the next ones from late
             ones: they are discarded as late until the count has come round; the frames of
             the lost packets and of those discarded are missing, and no packet marks them.
             The first NativePacket of a session that follows a lost one has
             NativePacket::discontinuity too.
             NativePacket::firstFrame counts every frame given to audio, the frames of the
             silent packets among them, and runs on from one session to the next.
             NativePacket::arrivalTime is the time on the MonotonicClock, in 100 ns, of
             the arrival of the first StreamPacket in or after the NativePacket, less the
             length of the frames from the NativePacket's first frame to the end of that
             StreamPacket. When the MonotonicClock gives no time, the time is that of the
             StreamPacket before plus the length of this StreamPacket; without a StreamPacket
             before, arrivalTime is absent.
             A StreamPacket that brings a discontinuity or has no arrival time starts a new
             NativePacket. Every NativePacket contains 1 to NativeLimits::maxNativePacketFrames
             frames; silent is true exactly in a NativePacket of turns given up; dropBefore
             is false in every NativePacket. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def StreamIntake {
        doc /* The values of the stream given to audio. */
        attribute rate : NativeRate = NativeRate::hz48000;
        attribute channels : ChannelCount = ChannelCount::two;
        attribute reorderPackets : Integer = 5;
        attribute unknownGapMs : Integer = 200;
    }

    verification <'TC-023-001'> 'The radio\'s stream given to audio' {
        subject adapter : FlexAdapter;
        @CaseLevel { level = 3; }
        enum def StreamArrival {
            enum inOrder; enum swappedWithinDepth; enum lostBeyondDepth; enum lostEightInRow;
            enum pause;
        }
        enum def StreamMoment {
            enum readySession;
            enum beforeReady {
                doc /* Needs a frequency confirmed before in the StationRun: a tune, then a lost
                     session. */ }
            enum afterLostSession;
        }
        in arrival : StreamArrival default StreamArrival::inOrder {
            ref varies :> adapter.radio.stream; }
        in moment : StreamMoment default StreamMoment::readySession {
            ref varies :> adapter.radio.stream;
            ref variesToo :> adapter.radio.status; }
        objective { verify 'CL-013-06'; }
    }

    requirement <'CL-013-07'> 'Tuning its own slice' {
        subject adapter : FlexAdapter;
        doc /* On each TuneRadio, and on each attempt with a frequency confirmed before
             (CL-013-02 step 11), the Flex adapter MUST tune its own slice and give a
             frequency as confirmed only when the radio's own StatusLine of that slice shows it;
             a tune ends with RadioTuned, TuneRefused or TuneFailed, which name its
             TuneRadio, and in an attempt with the confirmation or the error that ends the
             attempt.
             While the session is ready a TuneRadio is carried out: the RadioMode and the
             frequency of the slice as the radio last reported them are compared with
             OwnSlice::sliceMode and TuneRadio::dialFrequencyHz, and FlexCommandWord::sliceSet
             and FlexCommandWord::sliceTune are sent only for what differs. After a write the
             adapter asks for the status of the slices again (FlexCommandWord::subSliceAll).
             RadioTuned follows when a StatusLine of the slice shows the frequency together
             with OwnSlice::sliceMode, within stepSeconds from the start of the tune; with
             nothing to write no command is sent and RadioTuned follows at once.
             A tune gives no SessionStatus of its own: the SessionStatus that gives a change
             the tune brings (the slice as the radio reports it, SessionStatus::radioCode)
             comes before its RadioTuned or TuneFailed, and a tune that changes no feature of
             SessionStatus, as one with nothing to write, gives none. TuneRefused comes at
             once and changes nothing.
             TuneRefused: while the session is not ready, and while another TuneRadio is open;
             nothing is sent for it. TuneFailed: rejected when the radio refuses a command
             (SessionStatus::radioCode); timeout when no such StatusLine comes in time;
             unavailable when the session ends during the tune: the TuneRadio open
             (SessionLifecycle::openTune) when the ready session ends is answered by that
             end (CL-013-01; SessionLifecycle::lost, ::channelTaken, ::sessionHalted,
             ::ended). After rejected and timeout the session stays ready.
             The answer is the first that applies, and the order counts: TuneRefused while the
             session is not ready or another TuneRadio is open, when the TuneRadio comes;
             then, for a tune carried out, rejected, timeout or the end of the session,
             whichever comes first, so no two of them answer one tune. TuneRefused cannot
             apply with the other three, since a tune that is not carried out sends nothing
             and waits for nothing.
             The frequency last confirmed is kept until the end of the StationRun, and every
             later session brings its slice to it (CL-013-02 step 11). Only a later
             RadioTuned changes it. */
        assume 'CL-013-01' { in :>> adapter = adapter; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-023-008'> 'Tuning the own slice' {
        subject adapter : FlexAdapter;
        @CaseLevel { level = 3; }
        enum def SliceBefore {
            enum otherFrequency;
            enum sameFrequency;
            enum otherSliceMode { doc /* Another RadioMode at another frequency: both written. */ }
            enum otherSliceModeSameFrequency {
                doc /* Another RadioMode at the same frequency: only the RadioMode written. */ }
        }
        in slice : SliceBefore default SliceBefore::otherFrequency {
            ref varies :> adapter.radio.status; }
        objective { verify 'CL-013-07'; }
    }

    requirement <'CL-013-09'> 'Transmitting through a FlexRadio' {
        subject adapter : FlexAdapter;
        doc /* The Flex adapter MUST play the station's transmit audio to the radio and key,
             release and check the radio for radio control, so that the station can transmit
             on a Flex profile and run the Tune check there (WstxCatControl::'CL-009-11'). */
        @NotStated {
            what = "how the Flex adapter plays the transmit audio to the radio and keys, "
                + "releases and checks it for radio control (WstxCatControl::'CL-009-12'), "
                + "how it releases it at every end of a session and of the StationRun, and the "
                + "ports and items through which radio control and audio ask it; meanwhile "
                + "it has no such port, plays nothing and keys nothing (CL-013-05), and on "
                + "such a profile radio control reaches no radio: RadioReadiness is notReady "
                + "with notConnected (WstxCatControl::'CL-009-09'), no KeyTransmitter is "
                + "carried out, and a CheckRequest fails at its first step";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }
}
