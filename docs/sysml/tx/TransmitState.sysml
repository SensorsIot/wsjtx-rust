package WstxTransmitState {
    private import ScalarValues::*;
    private import SI::s;
    private import WstxTerms::Limits;
    private import WstxTxPart::TransmitService;
    private import WstxTransmitControl::SystemHalt;
    private import WstxTransmitControl::SetTune;
    private import WstxTransmitControl::FindLevel;
    private import WstxTransmitControl::WithdrawRequest;
    private import WstxTransmitControl::CommandAnswer;
    private import WstxTransmitControl::LevelFound;
    private import WstxTransmitControl::HaltReceipt;
    private import WstxTransmitControl::HaltResult;
    private import WstxTransmitControl::TransmitOutcome;
    private import WstxTransmitControl::OutcomeKind;
    private import WstxTransmitControl::TransmitFailureReason;
    private import WstxOperatingChain::TransmitRequest;
    private import WstxModeProcessing::EncodeRequest;
    private import WstxModeProcessing::Waveform;
    private import WstxStationCommands::StationRunEnds;
    private import WstxAudioStreams::PlayTransmissionAudio;
    private import WstxAudioStreams::StopOutput;
    private import WstxAudioStreams::SetScale;
    private import WstxAudioStreams::OutputStatus;
    private import WstxAudioStreams::OutputCondition;
    private import WstxAudioStreams::PlayRefused;
    private import WstxAudioStreams::PlayTaken;
    private import WstxKeying::KeyTransmitter;
    private import WstxKeying::UnkeyTransmitter;
    private import WstxKeying::CheckRequest;
    private import WstxKeying::ReadMeters;
    private import WstxKeying::Released;
    private import WstxKeying::CheckDone;
    private import WstxKeying::MeterValues;
    private import WstxKeying::MetersFailed;
    private import WstxKeying::MeterReadingRefused;
    private import WstxBand::Transmission;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxCaseLevel::CaseLevel;
    private import WstxModeProcessing::OperatingMode;

    requirement <'CL-111-01'> 'The transmitter state' {
        subject txControl : TransmitService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, Tx control MUST report at every moment the one
             transmitter state of the station, which says whether the station can transmit
             and, while it cannot, why (Transmitter).
             The state follows from the profile, from what radio control, the clock and
             the output of audio report, and from the course of a transmission; no part
             switches it on or off.
             It is off while the last TransmitSetup says that the station is not set up
             to transmit (TransmitSetup::configured); a tune's check and a Halt that are
             under way end first (checking, halting), and then it is off.
             While the station is set up and no transmission, tone or Halt is under way,
             it is notReady while a NotReadyReason applies, and it names the first that applies
             in the order of NotReadyReason, and the order counts; outputNotReady and
             outputChanged cannot both apply, since each follows from another OutputStatus;
             every other two neighbouring reasons can both apply, and the first is named.
             radioNotReady applies while the last RadioReadiness radio control gave does not
             report ready (WstxKeying::RadioReadiness::condition), the radio not as set
             (settingsNotAsSet) among its reasons.
             outputChanged applies while the output of audio reports opening with
             OutputStatus::audioEndpointChanged: it opens the output AudioEndpoint that a change
             named.
             outputNotReady applies while the output is not ready (OutputStatus::ready)
             otherwise and does not report failed with OutputFailureReason::unsupportedFormat.
             audioFault applies while the output reports failed with
             OutputFailureReason::unsupportedFormat, and while the last TransmitSetup gives
             inputFault: the input failed with an error that trying again cannot cure
             (WstxRequirements::'FR-029'). An end of a transmission or
             a tone by an output that is lost or missing, or by a change of the output
             AudioEndpoint (outputChanged, OutputStatus::audioEndpointChanged), is no audio
             fault: the output tries again by itself (WstxPlayback::'CL-009-14').
             swrFault applies from an SWR fault (CL-044-14, CL-044-21, CL-044-23) until a Tune
             tone runs clean (CL-044-21).
             clockNotSynchronized applies while the clock is not ready (ClockReadiness::ready).
             TransmitStatus::faultMode is true while swrFault or audioFault applies and while
             radio control reports blocked, in every state: the fault of
             WstxRequirements::'FR-029', which keys nothing but the Tune tone that tries to end
             it (CL-111-06), until it ends.
             radioNotReady ends when radio control reports ready; on a profile that keys the
             radio over CAT radio control keeps a fault until a Tune check (CheckRequest) or a
             NewAttempt clears it (WstxKeying::KeyingCondition).
             outputNotReady and outputChanged end when the output reports ready, and
             clockNotSynchronized when the clock reports ready.
             swrFault ends only with a Tune tone that runs clean (CL-044-21); audioFault ends
             when the output AudioEndpoint is open again and the last TransmitSetup gives
             inputFault false (the input AudioEndpoint open again, the Flex adapter's session
             out of halted), which a Tune or a save of a COM, radio or sound setting asks for
             (WstxStationAuthority::'CL-006-07'); becoming ready starts nothing.
             Until the first of each, RadioReadiness counts as notReady,
             OutputStatus as not ready, ClockReadiness as not ready, and TransmitSetup as
             not set up.
             At station start the state is off; nothing of an earlier StationRun is taken up,
             neither the state nor a request.
             Tx control gives the state as TransmitStatus to qso and to the
             supervisor, at station start and with every change of one of its values, in
             every state: of the state it rests in after an event (Transmitter), and of
             every other value, also where the state does not change (reason, faultMode,
             tune, pendingSequence, lastText, lastTxOffsetHz, lastPeriodUTCMs, haltResult,
             refusal, tuneRemainingSeconds, outcomes); after the end of the StationRun
             (StationRunEnds) it gives none.
             At the end of the StationRun (StationRunEnds) Tx control stops the output, ends
             what is under way, asks radio control for the release, also when nothing is
             held, and waits for nothing; radio control releases the radio before its
             connection closes (WstxCatControl::'CL-008-09').
             The states waiting, keying, playing, checking and halting are the course of the
             request, the tone or the Halt under way (CL-009-03, CL-009-16, CL-111-06,
             CL-044-23). */
        assume WstxCatControl::'CL-009-09' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume WstxPlayback::'CL-009-14' {
            in :>> output = backend.audio.output; in :>> backend = backend; }
        assume WstxStationClock::'CL-043-01' {
            in :>> clock = backend.clock; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxTxLevel::'CL-044-14' {
            in :>> txControl = txControl; in :>> backend = backend; }
        assume WstxTxLevel::'CL-044-21' {
            in :>> txControl = txControl; in :>> backend = backend; }
        assume 'CL-009-03' {
            in :>> txControl = txControl; in :>> backend = backend; }
        assume 'CL-111-06' {
            in :>> txControl = txControl; in :>> backend = backend; }
        assume 'CL-009-16' {
            in :>> txControl = txControl; in :>> backend = backend; }
        assume WstxTxLevel::'CL-044-23' {
            in :>> txControl = txControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def Transmitter {
        doc /* The transmitter of the station. A state is reported as the literal of
             TransmitterCondition of its name. steady, standingBy and underWay only group:
             steady every state but halting, standingBy idle and waiting, underWay keying
             and playing; each exists so that one transition with its sends leaves all its
             inner states.
             The Tune tone runs through checking and playing; in playing toneHeld tells it
             from a transmission.
             A transition without accept is taken at once when its condition is true, except
             while an EncodeRequest is open.
             After an event the machine takes every transition without accept whose
             condition is true before it takes the next event; TransmitStatus is given for the
             state it then rests in, and a state it passes through on the way is not
             reported.
             A request is held from its outcome accepted to its end outcome. A
             TransmitOutcome a transition sends for the request held is sent only while
             one is held, and one for the next request only while a next one is held. An
             outcome halted goes to each request the transition ends: the one held and the
             next one.
             Every CommandAnswer a transition sends via txControl.qso answers the
             SetTune that switched the tone on, and is sent only while such a SetTune is
             not answered.
             Every Halt before the end of the StationRun is answered by exactly one
             HaltReceipt (CL-009-16). A HaltReceipt
             that a transition from halting sends goes to every Halt that waits for one,
             each with its own commandId.
             radioReady, canTransmit and neighbourLost follow from the last RadioReadiness
             (WstxKeying::RadioReadiness).
             A guard on CheckDone reads the RadioReadiness radio control gave before it
             (Keying).
             The plan and its refusals (CL-009-02) read StationTime::timeCondition of the read
             made in taking the event; the state, its reason clockNotSynchronized and the
             guards that read canTransmit follow the last ClockReadiness
             (WstxStationClock::'CL-043-01'). Both give clockNotSynchronized, so a moment in
             which the two differ gives the same refusal or failure by either.
             notSetUp and neighbourLost are true at station start, as CL-111-01 counts
             each before its first; every other Boolean attribute is false then.
             An event in a state that has no transition for it changes no state. What a
             requirement gives for an event in every state, whether or not a transition
             takes the event, follows from that rule and stands on no transition: the
             TransmitOutcome refused of a TransmitRequest that a refusal before the encoding
             refuses and of an EncodeRefusal, and the TransmitOutcome failed with
             frequencyOutOfRange of an EncodeFailure (CL-009-03); the CommandAnswer
             accepted of every WithdrawRequest and SetTune that switches off, and the
             CommandAnswer not accepted of a SetTune that switches on and of a FindLevel
             that is refused (CL-009-03, CL-111-06, CL-044-23); the LevelFound of a
             correction of the level (CL-044-12). The values of TransmitStatus and
             TxLevelStatus follow their rules in every state, haltResult after a late
             Released among them (CL-009-16).
             Each item the ports bring, in a state with no transition for it:
             a Waveform, an EncodeRefusal or an EncodeFailure comes in no such state: while
             an EncodeRequest is open Tx control takes no other event, no time condition and no
             transition without accept (WstxModeProcessing::EncodeProcessing), so its answer
             comes in the state whose transition sent it, idle, waiting, keying or playing,
             each of which has a transition for a Waveform;
             a TransmitRequest, a SetTune that switches on and a FindLevel are refused, and a
             WithdrawRequest and a SetTune that switches off are answered as accepted, by the
             rule above, and change nothing else;
             a Halt in halting joins the Halt that waits (CL-009-16);
             StationOperatingMode, StationBand, TransmitSetup, RadioReadiness,
             ClockReadiness and OutputStatus change only the values the guards read, and a
             transition without accept whose condition then is true is taken;
             a PlayTaken, a PlayRefused or a CheckDone that answers a transmission or a tune
             that has ended, and a Released of another release than that of the Halt that
             waits, change no state;
             MeterValues, MeterReadingRefused and MetersFailed count by CL-044-12, CL-044-14,
             CL-044-21 and CL-044-23 wherever they come; an SWR fault outside underWay ends
             nothing under way and makes swrFaultPresent true, from which canTransmit follows;
             after StationRunEnds (done) no item changes anything, and nothing is given. */
        ref part txControl : TransmitService;
        attribute releaseMarginMs : Integer = 1000 {
            doc /* The time after the last sample by which the release is due. */ }
        attribute releaseBoundFT8Ms : Integer = 14500 {
            doc /* The release bound of FT8, after the period start. */ }
        attribute releaseBoundFT4Ms : Integer = 7000 {
            doc /* The release bound of FT4, after the period start. */ }
        attribute keptOutcomes : Integer = 32 {
            doc /* TransmitStatus::outcomes holds the latest outcomes, this many. */ }
        attribute releaseDeadlinePassed : Boolean := false {
            doc /* True from the release deadline of CL-009-03 of the transmission that plays,
                 counted from the start of its audio, until it ends. */ }
        attribute toneLimitReached : Boolean := false {
            doc /* True from TransmitShackConfig::tuneSeconds after the PlayTaken of the tone
                 held, until it ends (CL-111-06). */ }
        attribute givesWay : Boolean := false {
            doc /* True for a Waveform whose request takes the place of a request held: the
                 current one, for the same period and OperatingMode while its audio has not
                 started, or a next one already held (CL-009-03). */ }
        attribute levelWasFound : Boolean := false {
            doc /* True when the finding that ends has found a level: saved or
                 maxWithoutALC (CL-044-23). */ }
        attribute haltBound : HaltLimit {
            doc /* The limit of a Halt. */ }
        attribute notSetUp : Boolean := true {
            doc /* True while the last TransmitSetup says that the station is not set
                 up to transmit, and before the first one (CL-111-01). */ }
        attribute canTransmit : Boolean := false {
            doc /* True while the last TransmitSetup says configured and no
                 NotReadyReason applies (CL-111-01). The reasons follow from the last
                 RadioReadiness on control, the last OutputStatus on audio, the last
                 ClockReadiness on time, swrFaultPresent and audioFaultPresent. */ }
        attribute neighbourLost : Boolean := true {
            doc /* True while the last TransmitSetup says not configured or gives
                 inputFault, radio control does not report ready (radioReady) or the output of
                 audio is not ready (OutputStatus::ready). */ }
        attribute radioReady : Boolean := false {
            doc /* True while the last RadioReadiness says ready
                 (WstxKeying::RadioReadiness::condition). */ }
        attribute requestChecked : Boolean := false {
            doc /* True for a TransmitRequest that none of the refusals of CL-009-03
                 before the encoding refuses. */ }
        attribute operatingModeStale : Boolean := false {
            doc /* True while the request held names another OperatingMode than
                 StationOperatingMode::operatingMode (CL-009-03); false before the first
                 StationOperatingMode. */ }
        attribute startPlanned : Boolean := false {
            doc /* True while CL-009-02 gives the request held a start. */ }
        attribute periodStarted : Boolean := false {
            doc /* True while StationTime has reached the period start of the request
                 held. */ }
        attribute audioDue : Boolean := false {
            doc /* True while StationTime has reached that period start plus the audio
                 delay (CL-009-02). */ }
        attribute noSampleLeft : Boolean := false {
            doc /* True while the plan of the request held starts its audio at or after the
                 end of its waveform (CL-009-02, CL-009-03). */ }
        attribute nextHeld : Boolean := false {
            doc /* True while a next request is held (CL-009-03). */ }
        attribute withdrawMatches : Boolean := false {
            doc /* True for a WithdrawRequest that names a request that waits
                 (CL-009-03). */ }
        attribute toneAdmitted : Boolean := false {
            doc /* True for a SetTune that CL-111-06 does not refuse. */ }
        attribute checkMatches : Boolean := false {
            doc /* True for a CheckDone that answers the CheckRequest of the tune held
                 (CheckDone::request). */ }
        attribute toneHeld : Boolean := false {
            doc /* True from a SetTune that CL-111-06 admits, or a FindLevel that CL-044-23
                 admits, until its tune ends: when the transmitter leaves checking or playing
                 for another state. */ }
        attribute findAdmitted : Boolean := false {
            doc /* True for a FindLevel that CL-044-23 does not refuse. */ }
        attribute findingEnds : Boolean := false {
            doc /* True from a rule of CL-044-23 that ends the finding until the finding has
                 ended: a level found, noALC, metersNotRead, or a change of the station's
                 band, also while its check runs. */ }
        attribute outputFinished : Boolean := false {
            doc /* True when the output has reported the TransmissionAudio held as finished
                 (OutputStatus::condition), counted at the moment it gave that OutputStatus
                 (CL-009-03). */ }
        attribute haltReleased : Boolean := false {
            doc /* True for a Released that names the UnkeyTransmitter of the Halt that entered
                 halting (Released::request). */ }
        attribute swrFault : Boolean := false {
            doc /* True for a reading of the meters that is an SWR fault (CL-044-14,
                 CL-044-21, CL-044-23). */ }
        attribute swrFaultPresent : Boolean := false {
            doc /* True from a reading that is an SWR fault until a Tune tone runs clean
                 (CL-044-21). */ }
        attribute audioFaultPresent : Boolean := false {
            doc /* True while audioFault applies: the output reports failed with
                 OutputFailureReason::unsupportedFormat, or the last TransmitSetup gives
                 inputFault (CL-111-01). */ }
        attribute meterReadingDue : Boolean := false {
            doc /* True at a moment at which CL-044-23, CL-044-14 or CL-044-21 asks for a
                 reading of the meters. */ }
        attribute levelChanged : Boolean := false {
            doc /* True when the level at which the tone held plays changes (CL-044-12,
                 CL-044-21, CL-044-23). */ }

        entry; then steady.off;
        state steady {
            state off;
            state notReady;
            state standingBy {
                state idle;
                state waiting;

                transition encodeAskedIdle first idle accept TransmitRequest
                    via txControl.qso if requestChecked
                    do send new EncodeRequest() via txControl.encode then idle;
                transition requestAccepted first idle accept Waveform via txControl.encode
                    do action {
                        send new TransmitOutcome(kind = OutcomeKind::accepted)
                            via txControl.qso;
                    }
                    then waiting;
                transition nextBecomesCurrent first idle if nextHeld and canTransmit
                    then waiting {
                    doc /* The current request has ended; the next one becomes the current
                         one. */ }
                transition encodeAskedWaiting first waiting accept TransmitRequest
                    via txControl.qso if requestChecked
                    do send new EncodeRequest() via txControl.encode then waiting;
                transition requestReplaced first waiting accept Waveform
                    via txControl.encode
                    do action {
                        send new TransmitOutcome(kind = OutcomeKind::replaced)
                            via txControl.qso;
                        send new TransmitOutcome(kind = OutcomeKind::accepted)
                            via txControl.qso;
                    }
                    then waiting {
                    doc /* The admitted request takes the place of the current one, which
                         has the outcome replaced. */ }
                transition withdrawnWaiting first waiting accept WithdrawRequest
                    via txControl.qso if withdrawMatches
                    do send new TransmitOutcome(kind = OutcomeKind::withdrawn)
                        via txControl.qso
                    then idle;
                transition periodFailed first waiting
                    if periodStarted and (operatingModeStale or not startPlanned) and canTransmit
                    do send new TransmitOutcome(kind = OutcomeKind::failed)
                        via txControl.qso
                    then idle {
                    doc /* Fails with staleRequest for the OperatingMode, else with stalePeriod,
                         the refusal of the plan (CL-009-02). */ }
            }
            state underWay {
                state keying;
                state playing;

                transition audioStarts first keying
                    if audioDue and startPlanned and not noSampleLeft and not neighbourLost
                    do send new PlayTransmissionAudio() via txControl.audio then playing;
                transition encodeAskedKeying first keying accept TransmitRequest
                    via txControl.qso if requestChecked
                    do send new EncodeRequest() via txControl.encode then keying;
                transition requestTakenKeying first keying accept Waveform
                    via txControl.encode if givesWay
                    do action {
                        send new TransmitOutcome(kind = OutcomeKind::replaced)
                            via txControl.qso;
                        send new TransmitOutcome(kind = OutcomeKind::accepted)
                            via txControl.qso;
                    }
                    then keying {
                    doc /* The request takes the place of the current one for the same
                         period and OperatingMode, or of a next one already held; the outcome
                         replaced goes to the request that gives way. */ }
                transition requestAddedKeying first keying accept Waveform
                    via txControl.encode if not givesWay
                    do action {
                        send new TransmitOutcome(kind = OutcomeKind::accepted)
                            via txControl.qso;
                    }
                    then keying { doc /* The request becomes the next one. */ }
                transition withdrawnKeying first keying accept WithdrawRequest
                    via txControl.qso if withdrawMatches
                    do send new TransmitOutcome(kind = OutcomeKind::withdrawn)
                        via txControl.qso
                    then keying { doc /* The next request is dropped. */ }
                transition transmissionAudioStarted first playing accept PlayTaken
                    via txControl.audio if not toneHeld
                    do action {
                        send new Transmission() via txControl.dialFrequency;
                        send new TransmitOutcome(kind = OutcomeKind::started)
                            via txControl.qso;
                    }
                    then playing;
                transition toneAnswered first playing accept PlayTaken
                    via txControl.audio if toneHeld
                    do send new CommandAnswer(accepted = true) via txControl.qso
                    then playing;
                transition encodeAskedPlaying first playing accept TransmitRequest
                    via txControl.qso if requestChecked
                    do send new EncodeRequest() via txControl.encode then playing;
                transition nextTakenPlaying first playing accept Waveform
                    via txControl.encode if givesWay
                    do action {
                        send new TransmitOutcome(kind = OutcomeKind::replaced)
                            via txControl.qso;
                        send new TransmitOutcome(kind = OutcomeKind::accepted)
                            via txControl.qso;
                    }
                    then playing {
                    doc /* The request becomes the next one in the place of a next one
                         already held, which has the outcome replaced. */ }
                transition nextAddedPlaying first playing accept Waveform
                    via txControl.encode if not givesWay
                    do action {
                        send new TransmitOutcome(kind = OutcomeKind::accepted)
                            via txControl.qso;
                    }
                    then playing { doc /* The request becomes the next one. */ }
                transition withdrawnPlaying first playing accept WithdrawRequest
                    via txControl.qso if withdrawMatches
                    do send new TransmitOutcome(kind = OutcomeKind::withdrawn)
                        via txControl.qso
                    then playing { doc /* The next request is dropped. */ }
                transition metersAsked first playing if meterReadingDue
                    do send new ReadMeters() via txControl.control then playing;
                transition scaleFollowed first playing if toneHeld and levelChanged
                    do send new SetScale() via txControl.audio then playing;
            }
            state checking;

            transition setUpReady first off if canTransmit then standingBy.idle;
            transition setUpGiven first off if not notSetUp and not canTransmit
                then notReady;
            transition setUpLost first notReady if notSetUp then off;
            transition becameReady first notReady if canTransmit then standingBy.idle;
            transition periodBegins first standingBy.waiting
                if periodStarted and startPlanned and not operatingModeStale and canTransmit
                do send new KeyTransmitter() via txControl.control then underWay.keying;
            transition lostSetUp first standingBy if notSetUp
                do send new TransmitOutcome(kind = OutcomeKind::failed,
                    failure = TransmitFailureReason::transmitUnsupported) via txControl.qso
                then off {
                doc /* The outcome goes to the request held: in waiting the current one, in
                     idle the next one. */ }
            transition lost first standingBy if not notSetUp and not canTransmit
                do send new TransmitOutcome(kind = OutcomeKind::failed)
                    via txControl.qso
                then notReady {
                doc /* Fails with clockNotSynchronized or outputChanged when that is the reason
                     given, and with notReady otherwise (CL-009-03). The outcome goes to the
                     request held: in waiting the current one, in idle the next one. */ }

            transition toneAsked first standingBy.idle accept tune : SetTune
                via txControl.qso if tune.enabled and toneAdmitted
                do send new CheckRequest() via txControl.control then checking;
            transition toneAskedNotReady first notReady accept tune : SetTune
                via txControl.qso if tune.enabled and toneAdmitted
                do send new CheckRequest() via txControl.control then checking;
            transition levelAsked first standingBy.idle accept FindLevel
                via txControl.operations if findAdmitted
                do action {
                    send new CommandAnswer(accepted = true) via txControl.operations;
                    send new CheckRequest() via txControl.control;
                }
                then checking;

            transition toneSwitchedOff first underWay.playing accept tune : SetTune
                via txControl.qso if not tune.enabled and toneHeld
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new CommandAnswer(accepted = false) via txControl.qso;
                }
                then standingBy.idle;
            transition lostUnderWay first underWay if neighbourLost
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new TransmitOutcome(kind = OutcomeKind::failed)
                        via txControl.qso;
                    send new CommandAnswer(accepted = false,
                        failure = TransmitFailureReason::notReady) via txControl.qso;
                }
                then standingBy.idle {
                doc /* The request held fails with radioLost when radio control does not
                     report ready or the station is not set up any more; otherwise with
                     notReady when the last TransmitSetup gives inputFault; otherwise with
                     outputChanged when the output reports a change of its AudioEndpoint
                     (OutputStatus::audioEndpointChanged), and with outputAudioEndpointLost else.
                     The tune of a SetTune fails with notReady. */ }
            transition startFailed first underWay.keying
                if audioDue and not startPlanned and not neighbourLost
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new TransmitOutcome(kind = OutcomeKind::failed)
                        via txControl.qso;
                }
                then standingBy.idle {
                doc /* Fails with clockNotSynchronized or stalePeriod, as the plan refuses
                     the start (CL-009-02). */ }
            transition startedEmpty first underWay.keying
                if audioDue and startPlanned and noSampleLeft and not neighbourLost
                do action {
                    send new UnkeyTransmitter() via txControl.control;
                    send new Transmission() via txControl.dialFrequency;
                    send new TransmitOutcome(kind = OutcomeKind::started)
                        via txControl.qso;
                    send new TransmitOutcome(kind = OutcomeKind::completed)
                        via txControl.qso;
                }
                then standingBy.idle {
                doc /* No sample of the waveform is left to play (CL-009-03). */ }
            transition transmissionAudioFinished first underWay.playing
                accept status : OutputStatus via txControl.audio
                if status.condition == OutputCondition::finished
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new TransmitOutcome(kind = OutcomeKind::completed)
                        via txControl.qso;
                }
                then standingBy.idle;
            transition transmissionAudioRefused first underWay.playing
                accept PlayRefused via txControl.audio
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new TransmitOutcome(kind = OutcomeKind::failed)
                        via txControl.qso;
                    send new CommandAnswer(accepted = false) via txControl.qso;
                }
                then standingBy.idle {
                doc /* The request held, or the tune of a SetTune (CommandAnswer::failure),
                     fails with outputAudioEndpointLost when the output is failed with
                     audioEndpointLost (PlayRefused::error), and with audioUnavailable
                     otherwise. */ }
            transition stalled first underWay.playing
                if releaseDeadlinePassed and not toneHeld and not outputFinished
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new TransmitOutcome(kind = OutcomeKind::failed,
                        failure = TransmitFailureReason::audioStalled) via txControl.qso;
                }
                then standingBy.idle;
            transition swrFaulted first underWay accept MeterValues via txControl.control
                if swrFault
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new TransmitOutcome(kind = OutcomeKind::halted)
                        via txControl.qso;
                    send new CommandAnswer(accepted = false,
                        failure = TransmitFailureReason::notReady) via txControl.qso;
                }
                then standingBy.idle;
            transition failedUnderFault first underWay.playing
                accept MetersFailed via txControl.control if toneHeld and swrFaultPresent
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new CommandAnswer(accepted = false,
                        failure = TransmitFailureReason::notReady) via txControl.qso;
                }
                then standingBy.idle {
                doc /* The SWR cannot be judged: the tone ends (CL-044-21). */ }
            transition refusedUnderFault first underWay.playing
                accept MeterReadingRefused via txControl.control if toneHeld and swrFaultPresent
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new CommandAnswer(accepted = false,
                        failure = TransmitFailureReason::notReady) via txControl.qso;
                }
                then standingBy.idle {
                doc /* The SWR cannot be judged: the tone ends (CL-044-21). */ }
            transition levelFoundEnded first underWay.playing
                if findingEnds and levelWasFound
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new LevelFound() via txControl.operations;
                }
                then standingBy.idle {
                doc /* A finding that found a level ends its tone (CL-044-23). */ }
            transition findingEnded first underWay.playing
                if findingEnds and not levelWasFound
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                }
                then standingBy.idle {
                doc /* A finding that found no level ends its tone (CL-044-23). */ }
            transition toneLimit first underWay.playing
                if toneHeld and toneLimitReached
                do action {
                    send new StopOutput() via txControl.audio;
                    send new UnkeyTransmitter() via txControl.control;
                    send new CommandAnswer(accepted = false) via txControl.qso;
                }
                then standingBy.idle;

            transition checkPassed first checking accept CheckDone via txControl.control
                if checkMatches and not neighbourLost and not findingEnds
                do action {
                    send new KeyTransmitter() via txControl.control;
                    send new PlayTransmissionAudio() via txControl.audio;
                }
                then underWay.playing {
                doc /* The check passed: the tone is keyed and played at once. */ }
            transition checkEndedOff first checking accept CheckDone via txControl.control
                if checkMatches and radioReady and notSetUp
                do send new CommandAnswer(accepted = false,
                    failure = TransmitFailureReason::transmitUnsupported) via txControl.qso
                then standingBy.idle;
            transition checkEndedNotReady first checking accept CheckDone
                via txControl.control
                if checkMatches and radioReady and not notSetUp
                    and (neighbourLost or findingEnds)
                do send new CommandAnswer(accepted = false,
                    failure = TransmitFailureReason::notReady) via txControl.qso
                then standingBy.idle {
                doc /* The output is not ready or the last TransmitSetup gives inputFault, or a
                     change of the station's band ended the finding during its check
                     (CL-044-23). */ }
            transition checkFailed first checking accept CheckDone via txControl.control
                if checkMatches and not radioReady
                do send new CommandAnswer(accepted = false,
                    failure = TransmitFailureReason::notReady) via txControl.qso
                then standingBy.idle;
            transition toneSwitchedOffChecking first checking accept tune : SetTune
                via txControl.qso if not tune.enabled and toneHeld
                do send new CommandAnswer(accepted = false) via txControl.qso
                then standingBy.idle {
                doc /* The tune ends before its key; the CheckDone that follows changes
                     nothing. */ }
        }
        state halting;

        transition halted first steady accept SystemHalt via txControl.operations
            do action {
                send new StopOutput() via txControl.audio;
                send new UnkeyTransmitter() via txControl.control;
                send new TransmitOutcome(kind = OutcomeKind::halted) via txControl.qso;
                send new CommandAnswer(accepted = false) via txControl.qso;
            }
            then halting {
            doc /* Every Halt asks for the release: Tx control does not know whether the radio
                 is keyed (CL-009-16). */ }
        transition stationRunEnded first steady accept StationRunEnds via txControl.operations
            do action {
                send new StopOutput() via txControl.audio;
                send new UnkeyTransmitter() via txControl.control;
                send new TransmitOutcome(kind = OutcomeKind::halted) via txControl.qso;
                send new CommandAnswer(accepted = false) via txControl.qso;
            }
            then done {
            doc /* Tx control waits for nothing; radio control releases the radio before its
                 connection closes (CL-111-01). */ }
        transition haltNotConfirmed first halting
            accept after (haltBound.haltBoundMs / 1000) [s]
            do send new HaltReceipt(haltResult = HaltResult::pending)
                via txControl.operations
            then steady.standingBy.idle {
            doc /* Counted from the Halt that entered halting. */ }
        transition haltConfirmed first halting accept Released via txControl.control
            if haltReleased
            do send new HaltReceipt(haltResult = HaltResult::stopped)
                via txControl.operations
            then steady.standingBy.idle;
        transition stationRunEndedHalting first halting accept StationRunEnds
            via txControl.operations
            do action {
                send new StopOutput() via txControl.audio;
                send new UnkeyTransmitter() via txControl.control;
                send new HaltReceipt(haltResult = HaltResult::pending) via txControl.operations;
            }
            then done;
    }

    requirement <'CL-009-03'> 'A message on the air in its period' {
        subject txControl : TransmitService;
        in ref backend : WstxShack::Backend;
        doc /* Tx control MUST, on every TransmitRequest it admits, put the message on the
             air in the period the request names: have operatingModes encode it, have radio
             control key the radio at the period start, have the output play the audio at
             the start the plan gives (CL-009-02) without waiting for the key, have radio
             control release the radio after the last sample, give the message on the
             DialFrequency, report every step of the request as an outcome, and end it at
             once when a Halt or the end of the StationRun interrupts it (Transmitter).
             Tx control asks radio control to key the radio for the request held by its
             KeyTransmitter and to release it by an UnkeyTransmitter (CL-008-09; on a profile of a
             radio's native connection CL-009-12), and acts on every RadioReadiness radio
             control gives (CL-009-09).
             Tx control starts the audio at the start the plan gives, whether or not the radio
             has confirmed the key: it does not wait for the key.
             A TransmitRequest is refused with the first of the refusals below that
             applies, in their order, and the order counts; its outcome is refused with that
             TransmitRefusalReason.
             It is refused with duplicateSequence when its requestSequence is 0 or not
             higher than that of every request before, admitted or not; nothing else
             changes.
             It is refused with transmitUnsupported while the transmitter is off.
             It is refused while the transmitter is notReady: with
             clockNotSynchronized when that is the reason given, and with notReady
             otherwise.
             It is refused with busy while a tune is under way (TransmitStatus::tune) and
             while the transmitter is halting.
             It is refused with staleRequest when it names another OperatingMode than
             StationOperatingMode::operatingMode; until the first StationOperatingMode no
             request is refused with staleRequest.
             It is refused with clockNotSynchronized, misalignedPeriod or stalePeriod
             when its start cannot be planned now (CL-009-02).
             It is refused with audioStarted when the audio of the transmission for the
             same period and OperatingMode has started.
             It is refused with packRefused when operatingModes answers the EncodeRequest
             made of the message, the OperatingMode and the played frequency of CL-009-07 as
             toneZeroHz with an EncodeRefusal.
             While an EncodeRequest is open Tx control takes no other event and no time
             condition: its Waveform, EncodeRefusal or EncodeFailure comes first
             (WstxModeProcessing::EncodeProcessing).
             A request that passes every refusal and whose EncodeRequest operatingModes
             answers with an EncodeFailure is not admitted: it fails with
             frequencyOutOfRange, since operatingModes has packed its text
             (WstxMessagePayload::'CL-024-01').
             transmitUnsupported and notReady cannot both apply, since the transmitter is in
             one state at a time; nor notReady and busy, since a tune is under way only
             while the transmitter is checking or playing, and halting is another state.
             Every other two neighbouring refusals can both apply, and the first decides.
             Tx control takes StationTime (StationTime::utcMs, ::timeCondition) as the clock
             gives it at the moment it takes an event or a time condition; reading it is
             part of taking that event. Every refusal and every plan is made from the
             time taken that way.
             At most two requests are held: the current one and one behind it, the next
             one.
             While the current request is keyed and its audio has not started, an
             admitted request for the same period and OperatingMode takes its place; Tx control
             sends no new KeyTransmitter for it, and the radio stays keyed with the split and
             the shift it was keyed with (CL-009-07).
             While the current request is keyed, an admitted request for another period or
             another OperatingMode becomes the next one, in the place of a next one already
             held.
             A WithdrawRequest drops the request it names while that request waits: the
             current one in waiting, or the next one; a request that is keyed or plays
             goes on. Every WithdrawRequest is answered as accepted.
             The waveform is played from the sample the plan gives (PlayTransmissionAudio::skip),
             at the scale of the audio drive (CL-044-12).
             A transmission whose plan starts its audio at or after the end of its waveform
             (CL-009-02) plays no sample: its audio counts as started and ended at the moment
             Tx control takes that start; Tx control gives it no PlayTransmissionAudio, gives its
             Transmission and the outcomes started and completed, and asks for the release
             at once.
             The release deadline is the start of the audio plus the length of the
             samples still to play plus releaseMarginMs, and not later than the release
             bound of the OperatingMode after the period start.
             A transmission whose TransmissionAudio the output has reported finished by the
             release deadline completes, however late Tx control takes that OutputStatus.
             The Transmission of a transmission carries the packed text of its Waveform
             as messageText, the OperatingMode and periodStartUTCMs of its request, the start of
             its RFSignal on time (the audio delay) as startMs, also for a late start that
             lacks the part left out, and the TxOffset it goes out at as audioOffsetHz
             (CL-009-07);
             it carries no snrDb.
             Tx control gives a TransmitOutcome for every step of a request.
             The Waveform that answers the EncodeRequest of a request is the one played for
             that request; the KeyTransmitter of a request carries the split and the shift of
             CL-009-07 for its TxOffset.
             A request held before its key fails when the transmitter state becomes
             notReady or off: with outputChanged when it becomes notReady with
             outputChanged, and otherwise with the TransmitFailureReason of the name of the
             refusal a request gets in that state. A request whose period starts while it names
             another OperatingMode than StationOperatingMode::operatingMode fails with
             staleRequest; one whose start CL-009-02 refuses at its period start or at its
             audio delay fails with the TransmitFailureReason of the name of that refusal,
             clockNotSynchronized or stalePeriod.
             A RadioReadiness that does not report ready, an OutputStatus not ready, or a
             TransmitSetup that does not set the station up or gives inputFault, given while
             the current request is keyed or plays, ends it with the outcome failed: radioLost
             for radio control and a setup that does not set the station up; notReady for
             inputFault; for the output outputChanged when it reports a change of
             its AudioEndpoint (OutputStatus::audioEndpointChanged), and outputAudioEndpointLost
             otherwise. A reading of the meters at the SWR fault level (CL-044-14), also a late one
             of an earlier transmission, ends the transmission under way with the outcome
             halted.
             Halt and the end of the StationRun interrupt the transmission: each ends it at
             once wherever its course is, and gives each request held the outcome halted. What
             a Halt does beyond that, its release and its HaltReceipt, is CL-009-16's; what the
             end of the StationRun does, CL-111-01's. */
        require WstxSchedule::'CL-009-02' { in :>> txControl = txControl; }
        require 'CL-009-07' { in :>> txControl = txControl; }
        require WstxMessageEncode::'CL-009-01' { in :>> operatingModes = backend.operatingModes; }
        require WstxCatControl::'CL-008-09' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxCatControl::'CL-009-12' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxPlayback::'CL-009-06' {
            in :>> output = backend.audio.output; in :>> backend = backend; }
        assume WstxPlayback::'CL-009-14' {
            in :>> output = backend.audio.output; in :>> backend = backend; }
        assume WstxCatControl::'CL-009-09' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume 'CL-111-01' {
            in :>> txControl = txControl; in :>> backend = backend; }
        assume WstxTxLevel::'CL-044-14' {
            in :>> txControl = txControl; in :>> backend = backend; }
        @DiffersFromSource {
            what = "WSJT-X starts the audio TxDelay after its radio reports the PTT "
                + "command carried out (MainWindow::handle_transceiver_update, "
                + "startTxAudioAfterPttDelay); the station starts it at the start of its plan "
                + "and does not wait for the key ('CL-009-03')";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    requirement <'CL-009-16'> 'The SystemHalt of transmission' {
        subject txControl : TransmitService;
        in ref backend : WstxShack::Backend;
        doc /* Tx control MUST, on every Halt, stop the output and what it has under way at once,
             ask radio control to release the radio, and answer the Halt with a HaltReceipt
             within its bound that tells whether the release is confirmed (HaltLimit,
             Transmitter).
             On a Halt that joins no earlier one Tx control stops the output and asks radio
             control to release the radio by an UnkeyTransmitter (CL-008-09; on a profile of a
             radio's native connection CL-009-12) whatever Tx control holds, also when no
             request is held: the release that ended the last transmission or tone may not be
             confirmed, and Tx control does not know whether the radio is keyed.
             A Halt ends the transmission under way and every request held with the outcome
             halted (CL-009-03), and a Tune tone, its check included (CL-111-06).
             Halt is taken at every moment and in every state; it waits for no step of
             Tx control that is under way but the answer to an open EncodeRequest, for no
             decoding and for no display. A request whose EncodeRequest is open when the Halt
             comes gets its first outcome first and is then ended by the Halt.
             Tx control answers each Halt with a HaltReceipt that tells whether the release
             it asked is confirmed. The HaltReceipt is given at most haltBoundMs after the
             Halt (HaltLimit): stopped when radio control's Released that names the Halt's
             UnkeyTransmitter came by then, pending otherwise. On a PC too busy for that it is
             given as soon as it can, with what is known then.
             The bound promises nothing about sound already queued at the output
             AudioEndpoint: the output plays without a time promised under load
             (WstxPlayback::'CL-009-06').
             A Halt that comes while an earlier one has no receipt yet starts nothing new
             and has no bound of its own: it gets its HaltReceipt together with the
             earlier one, with the same haltResult.
             After a HaltReceipt pending, TransmitStatus::haltResult becomes stopped when
             the Released for that Halt's UnkeyTransmitter comes; haltResult holds the result of
             the last Halt of the StationRun until the next Halt.
             A Halt leaves TransmitStatus::faultMode as it is.
             After a Halt Tx control holds no request and keys nothing until a new
             TransmitRequest, SetTune or FindLevel comes: nothing transmits by itself.
             A Halt that comes after the end of the StationRun (StationRunEnds) changes
             nothing and gets no HaltReceipt (CL-111-01). */
        require WstxCatControl::'CL-008-09' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxCatControl::'CL-009-12' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-008-003'> 'The transmitter state and a message on the air' {
        subject txControl : TransmitService;
        @CaseLevel { level = 1; }
        enum def SecondAt { enum none; enum beforePeriodStart; enum beforeAudioStart; }
        enum def SecondPeriod {
            enum same { doc /* Needs secondAt beforeAudioStart. */ }
            enum later;
            enum laterTwice {
                doc /* Needs secondAt beforeAudioStart: a third request, for a later period,
                     takes the place of the next one. */ }
        }
        enum def Withdraw {
            enum none; enum current;
            enum next { doc /* Needs secondAt beforeAudioStart. */ }
            enum keyed;
        }
        enum def Lost {
            enum none; enum radioBlocked;
            enum radioNotReady {
                doc /* Radio control reports notReady (WstxKeying::KeyingCondition): a lost
                     connection that it tries again, no fault. */ }
            enum output {
                doc /* The output reports failed with audioEndpointLost
                     (WstxAudioStreams::OutputFailureReason): it tries again, no fault. */ }
            enum outputFormat {
                doc /* The output reports failed with unsupportedFormat
                     (WstxAudioStreams::OutputFailureReason): an audio fault. */ }
            enum outputChanged {
                doc /* The output reports opening with OutputStatus::audioEndpointChanged. Needs a
                     next request held. */ }
            enum clock { doc /* Needs lostAt keying. */ }
            enum setUp;
            enum inputFault { doc /* The last TransmitSetup gives inputFault. */ }
        }
        enum def LostAt {
            enum playing;
            enum keying { doc /* Needs lost radioBlocked. */ }
            enum waiting { doc /* Needs lost radioBlocked. */ }
            enum idle { doc /* Needs lost radioBlocked. */ }
            enum checking { doc /* Needs lost setUp: while a tune's check runs. */ }
            enum halting { doc /* Needs lost setUp and stop halt. */ }
        }
        enum def Stop { enum none; enum halt; enum stationRunEnds; }
        enum def StopAt {
            enum underWay;
            enum nothingHeld { doc /* Needs stop halt or stationRunEnds. */ }
            enum afterStationRunEnds {
                doc /* Needs stop halt: the Halt comes after a StationRunEnds. */ }
            enum encoding {
                doc /* Needs stop halt: the Halt comes while the EncodeRequest of a request
                     is open. */ }
            enum halting {
                doc /* Needs stop stationRunEnds after a Halt that has no receipt yet. */ }

        }
        enum def SecondHalt {
            enum none;
            enum otherIdWhileHalting { doc /* Needs stop halt. */ }
        }
        enum def ReleasedAt {
            enum beforeBound;
            enum afterBound { doc /* Needs stop halt. */ }
            enum never { doc /* Needs stop halt. */ }
        }
        enum def FinishedTaken {
            enum onTime;
            enum afterDeadline {
                doc /* The output gives the OutputStatus finished before the release deadline,
                     and Tx control takes it after the deadline. */ }
        }
        enum def RequestAt {
            enum beforePeriodStart;
            enum afterAudioDelay {
                doc /* Taken after the audio delay of its period, while its window is
                     open. */ }
            enum afterAudioEnd {
                doc /* Taken while the window of its period is open, after the audio of its
                     waveform would have ended. Needs operatingMode ft4: in FT8 the window
                     closes first. */ }
        }
        in operatingMode : OperatingMode :> txControl.qso.request.operatingMode
            default OperatingMode::ft8 {
            doc /* The failure it shows: an FT4 transmission with the release bound of FT8
                 (releaseBoundFT8Ms), or with a Transmission that carries the OperatingMode
                 or the audio delay of FT8. */ }
        in secondAt : SecondAt default SecondAt::none {
            ref varies :> txControl.qso.request; }
        in secondPeriod : SecondPeriod default SecondPeriod::later {
            ref varies :> txControl.qso.request.periodStartUTCMs; }
        in withdraw : Withdraw default Withdraw::none { ref varies :> txControl.qso.withdraw; }
        in lost : Lost default Lost::none {
            ref varies :> txControl.control.readiness; ref variesToo :> txControl.audio.status;
            ref variesAlso :> txControl.time;
            ref variesAsWell :> txControl.operations.transmitSetup; }
        in lostAt : LostAt default LostAt::playing {
            ref varies :> txControl.control.readiness; ref variesToo :> txControl.audio.status;
            ref variesAlso :> txControl.time;
            ref variesAsWell :> txControl.operations.transmitSetup; }
        in stop : Stop default Stop::none {
            ref varies :> txControl.operations.halt;
            ref variesToo :> txControl.operations.stationRunEnds; }
        in stopAt : StopAt default StopAt::underWay {
            ref varies :> txControl.operations.halt;
            ref variesToo :> txControl.operations.stationRunEnds; }
        in secondHalt : SecondHalt default SecondHalt::none {
            ref varies :> txControl.operations.halt; }
        in releasedAt : ReleasedAt default ReleasedAt::beforeBound {
            ref varies :> txControl.control.released; }
        in requestAt : RequestAt default RequestAt::beforePeriodStart {
            ref varies :> txControl.qso.request.periodStartUTCMs; }
        in finishedTaken : FinishedTaken default FinishedTaken::onTime {
            ref varies :> txControl.audio.status; }
        objective { verify 'CL-111-01'; verify 'CL-009-03'; verify 'CL-009-16'; }
    }

    verification <'TC-006-006'> 'A message of the QSO on the band' {
        subject backend : WstxShack::Backend;
        @CaseLevel { level = 3; }
        enum def Way {
            enum cat;
            enum flexRadio {
                doc /* Needs WstxCatControl::'CL-009-12' and WstxFlexSession::'CL-013-09'
                     built. */ }
        }
        in split : WstxKeying::SplitOperation
            :> backend.txControl.operations.transmitSetup.config.split
            default WstxKeying::SplitOperation::none {
            doc /* The failure it shows: the message on the air at another radio frequency
                 than the dial plus its TxOffset, because radio control does not carry out
                 the split and the shift of its KeyTransmitter (WstxCatControl::'CL-008-13'). */ }
        in way : Way default Way::cat {
            ref varies :> backend.supervisor.profile.saved.document.config.native; }
        objective { verify 'CL-009-03'; }
    }

    attribute def HaltLimit :> Limits {
        doc /* The limit of a Halt. */
        attribute haltBoundMs : Integer = 250 {
            doc /* From the Halt to its HaltReceipt. */ }
    }

    requirement <'CL-009-07'> 'The shift of a split operation' {
        subject txControl : TransmitService;
        doc /* Tx control MUST, for every transmission and every Tune tone in a split
             operation, play its audio in one fixed range of audio frequencies and have the
             radio shift its transmit frequency by the difference (SplitRule).
             The TxOffset of a transmission is that of its request, but for a request that
             takes the place of a keyed one (below); that of a Tune tone is
             SetTune::txOffsetHz, or TuneTone::toneHz when the SetTune names none and for the
             tone of a finding (CL-111-06, WstxTxLevel::'CL-044-23').
             With TransmitConfig::split rig or fakeIt the shift is that TxOffset rounded down
             to a multiple of shiftStepHz, less toneLowHz; with none it is 0.
             Tx control gives the split and the shift with the KeyTransmitter.
             The played frequency is the audio frequency in the TransmissionAudio: the TxOffset
             less the shift. Tx control plays the waveform and the Tune tone at it.
             While the radio is keyed neither the shift nor the radio's frequency changes: a
             request that takes the place of the keyed one (CL-009-03) gets no KeyTransmitter
             of its own. With split rig or fakeIt it goes out at the TxOffset of the request in
             whose place it goes, its waveform at the played frequency of that request; its own
             TxOffset counts from the next transmission; with none it goes out at its own
             TxOffset. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: MainWindow::setXIT, "
                + "requested_xit = (n/500)*500 - 1500";
        }
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: RigFrequencyChangePolicy.hpp, "
                + "TxPathCorrection, and Configuration.cpp, TxQSYAllowed false by default: "
                + "no change of the radio's transmit frequency while it transmits";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def SplitRule {
        doc /* The values of the shift of a split operation. */
        attribute shiftStepHz : Integer = 500 {
            doc /* The shift is a multiple of this. */ }
        attribute toneLowHz : Integer = 1500 {
            doc /* The lowest played frequency of a shifted tone; the highest lies one
                 short of shiftStepHz above it. */ }
    }

    verification <'TC-009-009'> 'The shift in the key and in the audio' {
        subject txControl : TransmitService;
        @CaseLevel { level = 1; }
        enum def KeyedFor {
            enum transmission; enum tone;
            enum findingTone { doc /* The tone of a FindLevel admitted. */ }
            enum replacingKeyed {
                doc /* A request for the same period takes the place of the keyed one, with
                     a TxOffset in another block of shiftStepHz. Needs split rig or
                     fakeIt. */ }
        }
        in split : WstxKeying::SplitOperation :> txControl.operations.transmitSetup.config.split
            default WstxKeying::SplitOperation::none;
        in keyedFor : KeyedFor default KeyedFor::transmission {
            ref varies :> txControl.qso.request; ref variesToo :> txControl.qso.tune;
            ref variesAlso :> txControl.operations.findLevel; }
        objective { verify 'CL-009-07'; }
    }

    requirement <'CL-111-06'> 'The Tune tone' {
        subject txControl : TransmitService;
        in ref backend : WstxShack::Backend;
        doc /* Tx control MUST, on a SetTune that switches the Tune tone on and on every
             FindLevel it admits (CL-044-23), have radio control check the radio and key it,
             have the output play the tone on the radio, and end the tone when it is
             switched off, when its finding ends, or at its limit at the latest
             (Transmitter, TuneTone).
             The tone is unmodulated. The tone of a SetTune goes out at SetTune::txOffsetHz,
             or TuneTone::toneHz when the SetTune names none, played at its played frequency
             (CL-009-07), at the scale of the audio drive (CL-044-12), and while an SWR fault
             lasts at the level of CL-044-21; the tone of a finding plays at the frequency and
             the level of CL-044-23.
             The readings of the tone of a SetTune are those of CL-044-21, from the output's
             PlayTaken for this tone to its end; the tone of a finding has the readings of its
             finding (CL-044-23).
             The tone of a finding starts on the FindLevel that CL-044-23 admits and
             answers; the refusals and the answers of a SetTune below do not apply to it.
             A SetTune that switches on is refused with the first of these that applies,
             in this order, and the order counts: transmitUnsupported while the transmitter
             is off; busy while a request is held, a tune is under way or the transmitter
             is halting; frequencyOutOfRange for a txOffsetHz below TuneTone::offsetMinHz or
             above TuneTone::offsetMaxHz.
             transmitUnsupported and busy cannot both apply, since while the transmitter is
             off it holds no request, runs no tune and is not halting; busy and
             frequencyOutOfRange can both apply, and the first decides.
             A SetTune that switches on and is refused is answered at once, as not accepted
             with its refusal.
             A SetTune is not refused because the transmitter is notReady, whatever the
             reason.
             An admitted tune sends radio control a CheckRequest and waits for the
             CheckDone that answers it, without a limit of its own (CL-009-11); it keys the
             radio by a KeyTransmitter and releases it by an UnkeyTransmitter (CL-008-09). On a
             profile of a radio's native connection radio control carries out the check, the
             key and the release by CL-009-12.
             When the check ends with radio control ready, the output of audio ready and the
             station set up without inputFault, Tx control asks radio control to key the radio
             and plays the
             tone at once; a check that passes always gives the tone, except for a finding
             that has ended during its check (CL-044-23).
             A SetTune that switches on and is admitted is answered once: as accepted
             when the output answers its tone with PlayTaken; as not accepted when the tune
             ends before that, with the failure that ends it (CommandAnswer::failure):
             transmitUnsupported when the check ends with radio control ready and the
             station not set up; notReady when the check ends with radio control not ready,
             or with it ready, the station set up and the output not ready or the last
             TransmitSetup giving inputFault, when radio control, the output or the setup is
             lost after the key and before the tone plays, and when an SWR fault ends it;
             audioUnavailable or outputAudioEndpointLost when the output refuses the
             TransmissionAudio, as a transmission then fails (CL-009-03); and without a
             failure when Halt, SetTune off, the end of the StationRun or the tone's limit
             ends it.
             A SetTune that switches off is always admitted and answered as accepted.
             A RadioReadiness that does not report ready, an OutputStatus not ready, or a
             TransmitSetup that does not set the station up or gives inputFault, given while
             the tone plays, ends the tone.
             The limit of a tone is TransmitShackConfig::tuneSeconds as the last
             TransmitSetup gave it, counted from the output's PlayTaken of the tone; a
             changed limit applies to the next tone. */
        require 'CL-009-07' { in :>> txControl = txControl; }
        require WstxTxLevel::'CL-044-21' {
            in :>> txControl = txControl; in :>> backend = backend; }
        require WstxCatControl::'CL-009-11' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxCatControl::'CL-008-09' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxCatControl::'CL-009-12' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxPlayback::'CL-009-06' {
            in :>> output = backend.audio.output; in :>> backend = backend; }
        assume WstxPlayback::'CL-009-14' {
            in :>> output = backend.audio.output; in :>> backend = backend; }
        assume WstxCatControl::'CL-009-09' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def TuneTone {
        doc /* The TxOffsets of the Tune tone. A chosen TxOffset is admitted from
             offsetMinHz to offsetMaxHz, the range of WSJT-X's Tx frequency field, at whose
             frequency WSJT-X plays its Tune tone. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: widgets/mainwindow.ui, "
                + "TxFreqSpinBox";
        }
        attribute toneHz : Integer = 1500 {
            doc /* The TxOffset of the Tune tone, the middle of the spectrum, when its
                 SetTune chooses none. */
            @DiffersFromSource {
                what = "WSJT-X plays the Tune tone at the Tx audio frequency "
                    + "(MainWindow::transmit: request.frequency_hz = TxFreqSpinBox - XIT); "
                    + "the station plays it at toneHz, the middle of the spectrum, unless its "
                    + "SetTune chooses a frequency ('CL-111-06')";
            }
        }
        attribute offsetMinHz : Integer = 200 {
            doc /* The lowest TxOffset a SetTune may choose. */ }
        attribute offsetMaxHz : Integer = 5000 {
            doc /* The highest TxOffset a SetTune may choose. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }

    verification <'TC-111-010'> 'The Tune tone on request' {
        subject txControl : TransmitService;
        @CaseLevel { level = 1; }
        enum def ToneEnd {
            enum switchedOff; enum limit; enum halt; enum stationRunEnds;
            enum lost {
                doc /* Radio control, the output or the setup is lost while the tone
                     plays. */ }
            enum limitChanged {
                doc /* A TransmitSetup changes tuneSeconds while the tone plays: the tone
                     ends at the limit it started with. */ }
        }
        enum def EndAt { enum duringTone; enum duringCheck; }
        enum def Offset { enum absent; enum within; }
        enum def StatusAtTune { enum ready; enum swrFault; enum audioFault; }
        in statusAtTune : StatusAtTune default StatusAtTune::ready {
            ref varies :> txControl.control.meters; ref variesToo :> txControl.audio.status; }
        in toneEnd : ToneEnd default ToneEnd::switchedOff {
            ref varies :> txControl.qso.tune;
            ref variesToo :> txControl.operations.transmitSetup.shared.tuneSeconds;
            ref variesAlso :> txControl.operations.halt;
            ref variesFurther :> txControl.operations.stationRunEnds;
            ref variesMore :> txControl.control.readiness; }
        in endAt : EndAt default EndAt::duringTone {
            ref varies :> txControl.control.checkDone; }
        in offset : Offset default Offset::absent {
            ref varies :> txControl.qso.tune.txOffsetHz; }
        assert constraint noLimitInCheck {
            endAt != EndAt::duringCheck
                or (toneEnd != ToneEnd::limit and toneEnd != ToneEnd::limitChanged) }
        objective { verify 'CL-111-06'; }
    }

    verification <'TC-111-022'> 'A Tune tone of the operator on the radio' {
        subject backend : WstxShack::Backend;
        @CaseLevel { level = 3; }
        enum def Way {
            enum cat;
            enum flexRadio {
                doc /* Needs WstxCatControl::'CL-009-12' and WstxFlexSession::'CL-013-09'
                     built. */ }
        }
        in split : WstxKeying::SplitOperation
            :> backend.txControl.operations.transmitSetup.config.split
            default WstxKeying::SplitOperation::none {
            doc /* The failure it shows: the Tune tone on the air at another radio frequency
                 than the dial plus its TxOffset, because radio control does not carry out
                 the split and the shift of its KeyTransmitter (WstxCatControl::'CL-008-13'). */ }
        in way : Way default Way::cat {
            ref varies :> backend.supervisor.profile.saved.document.config.native; }
        objective { verify 'CL-111-06'; }
    }
}
