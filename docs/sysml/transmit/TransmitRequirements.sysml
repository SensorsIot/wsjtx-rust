package WsjtRustTransmitRequirements {
    doc /* The rules of transmit and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;
    private import WsjtRustSettings::OperatingMode;

    requirement <'CL-009-02'> 'The start of a transmission in its period' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* Transmit MUST start each transmission in the next own period by the shack time,
             start a late one inside the start window by leaving out what has passed, and start
             none in a period whose start window has closed (startWindow, latestStartPct).
             The own periods are the periods of operatingMode whose parity is ownParity. A period
             starts at each whole multiple of the period length of operatingMode, by the shack
             time (txBeginPort.currentTimeMs). The part of the current period gone by, in whole
             percent rounded down, is periodGonePct, which the controls show ('CL-010-14').
             The next own period is the earliest own period whose start window is open, and not
             the period in which the last transmission started, nor one in which a transmission
             was refused (CL-009-03) or its approval came too late. A message to send waits for
             it, however far ahead it is.
             Transmit asks for the transmitter at the period start, or at once for a transmission
             that becomes due later while the window is open (CL-009-03). The audio is due at the
             audio delay after the period start (startWindow::ft8AudioDelayMs in FT8,
             startWindow::ft4AudioDelayMs in FT4, counted to the ramp symbol that leads the
             waveform), with the first sample of the waveform.
             When the approval comes after the audio delay, transmit gives the audio at the
             approval, from the sample that would play at that moment had it started on time:
             the time passed since the audio delay, in samples of the waveform's rate, rounded
             down.
             The window of a period is open until latestStartPct percent of the
             period have passed. From the moment it closes no transmission of that period starts,
             and none when that sample lies at or after the end of the waveform: transmit asks for
             nothing then, gives back a transmitter approved only then, without a refusal and
             without asking for it again in that period, and the message waits for the next own
             period.
             While the shack time is unsynchronized (txBeginPort.timeCondition) no transmission
             starts: one due is refused with shackTimeNotSynchronized (CL-009-03).
             Once transmit has asked for the transmitter, the period of that transmission, its
             window and its audio delay stay as planned, and so does its release deadline once
             fixed (CL-009-03): the wait for each, and the sample of a late approval, count the
             time that has passed, whatever the PC clock and the shack time do. The next
             transmission is planned on the shack time as it then is.
             The start is best effort: no time is promised under load; when transmit notices the
             period start or the audio delay late, the rules above apply to the moment it notices
             it. */
        @DiffersFromSource {
            what = "WSJT-X keys the radio without audio for a transmission that becomes due "
                + "between the end of its audio and TxStartLatestPeriodFraction, 0.75 of the "
                + "period, which only FT4 has (TxStartPolicy.hpp); transmit starts none there "
                + "('CL-009-02').";
        }
        @CoderChoice { what = "a transmitter approved too late for its period"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-006-001'> 'A start planned for its period' {
        subject transmit : WsjtRustTransmit::Transmit;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def DueAt {
            enum beforeAudioDelay; enum afterAudioDelay;
            enum afterAudioEnd {
                doc /* After the end of the waveform and with the start window still open: nothing
                       starts in that period; its run: stationOperatingMode ft4. */
            }
            enum otherParityPeriod; enum windowClosed; enum afterTransmissionThisPeriod;
        }
        enum def ApprovedAt {
            enum beforeTheDelay;
            enum afterTheDelay {
                doc /* Transmit gives the audio at the approval, from the sample of that moment. */
            }
            enum afterWaveformEnd {
                doc /* With the window still open: nothing starts, and the transmitter is given
                       back; its run: stationOperatingMode ft4. */
            }
            enum afterWindowClosed;
        }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> transmit.operatingMode; }
        in dueAt : DueAt default DueAt::beforeAudioDelay {
            ref :> transmit.messageToSendPort.messageToSend;
            ref :> transmit.messageToSendPort.ownParity;
            ref :> transmit.txBeginPort.currentTimeMs; }
        in approvedAt : ApprovedAt default ApprovedAt::beforeTheDelay {
            ref :> transmit.transmitterSlicePort.approved;
            ref :> transmit.transmissionAudioPort.waveform; }
        objective { verify 'CL-009-02'; }
    }

    requirement <'CL-111-01'> 'The life of transmit' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* While the station is active, transmit MUST hold at every moment the one state of its
             life, which says what it does with the transmitter, and, while a transmission due
             did not start, why (life, refusal).
             Its life: tuning from a Tune it takes until its tune ends (CL-111-06), and tuneOn
             is true exactly then; otherwise idle while messageToSend is absent or
             transmitAllowed is false; awaitingPeriod while a message to send waits for its
             period; asking from its request for the transmitter for a transmission until the
             audio of that transmission starts; sending while that audio plays. A transmission
             whose messageToSend is taken away while its audio plays stays sending to its end
             (CL-009-03).
             awaitingPeriod, asking, sending and tuning are the course of the transmission or
             the tune under way (CL-009-03, CL-009-16, CL-111-06).
             No part switches transmit on or off. Whether the station may transmit is its
             station's life: transmitAllowed is true while that life is transmit, and transmit
             asks for the transmitter only while it is true (CL-009-16). Whether the radio can
             transmit, and for which station, is the transmitter twin's: it approves or refuses
             each request for the transmitter (CL-009-03), and holds every fault of the radio,
             of its audio and of its SWR ('CL-044-14').
             onAir is true while the transmitter twin's approval holds
             (transmitterSlicePort.approved), for a transmission and for a tone: from the
             approval to the release or the refusal that ends it. The station's life stays
             transmit while onAir is true, so that a transmission whose QSO has ended runs to
             its end.
             refusal names why the last transmission due did not start or the last Tune was not
             taken (CL-009-03, CL-111-06); it is absent from the next start of a transmission or
             a tone. transmitterRefusal is the reason of the transmitter twin's last refusal; it
             is absent from its next approval.
             At the shack's start the life is idle, onAir and tuneOn are false, and refusal
             and transmitterRefusal are absent: nothing of an earlier run of the shack is taken
             up but txOffset (CL-009-03).
             Transmit gives the controls tuneOn, what is left of a tune, refusal,
             transmitterRefusal (CL-111-11) and periodGonePct (CL-009-02), gives receive onAir,
             and gives the transmitter twin transmitterNeed (transmitterNeedGiven, 'CL-009-17').
             */
        require 'CL-009-03' { in :>> transmit = transmit; }
        require 'CL-111-06' { in :>> transmit = transmit; }
        require 'CL-009-16' { in :>> transmit = transmit; }
        require 'CL-111-11' { in :>> transmit = transmit; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-009-03'> 'A message on the air in its period' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* While messageToSend is present and transmitAllowed is true, transmit MUST put it on
             the air in each own period: pack it and make its audio, ask the transmitter twin for
             the transmitter at the period start, give the audio at the start CL-009-02 gives,
             give the transmitter back after the last sample, and tell the QSO of each
             transmission that has started (life).
             Transmit sends messageToSend in every own period (CL-009-02) until it changes or is
             absent.
             At the period start transmit asks the transmitter twin for the transmitter
             (RequestTransmitter with txOffset and forMessage), and sends only while the
             transmitter twin's approval holds (approved). The transmitter twin keys the radio
             and releases it ('CL-008-09'). Transmit does not wait for the radio's key: with the
             approval it gives the audio at the start CL-009-02 gives; the transmitter twin plays
             it from the confirmed key ('CL-009-06').
             The message transmitted is messageToSend as it stands when transmit gives the audio
             (Waveform): a change before that moment is the one transmitted, without a new
             request for the transmitter; a change after it goes in the next own period. A
             messageToSend taken away before transmit gives the audio ends the transmission:
             transmit gives the transmitter back and nothing is sent. One taken away after it
             leaves the transmission, which runs to its end. While the transmitter twin waits for
             the key ('CL-009-06') transmit neither halts the audio nor gives it again.
             Transmit packs the text (CL-009-10) and makes its waveform (CL-009-01) in
             operatingMode, with tone 0 at the played frequency: the Tx offset the transmission
             goes out at, less the shift the approval gives (shiftHz, 'CL-009-07'). With a shift
             other than 0 the transmission goes out at the txOffset its request for the
             transmitter named, and a later txOffset counts from the next transmission; without
             a shift it goes out at txOffset as it stands when transmit gives the audio
             (Waveform).
             A transmission due is refused, and nothing is sent, with the first of these that
             applies, in this order, and the order counts: busy while a tune is under way
             (CL-111-06); shackTimeNotSynchronized (CL-009-02); packRefused when the text is not
             packed (CL-009-10); frequencyOutOfRange when its lowest tone lies outside
             txOffsetRange (CL-009-01); notApproved when the transmitter twin refuses the
             transmitter. Every two neighbouring refusals can both apply, and the first decides.
             refusal names it; transmit gives back a transmitter it holds, and tries again in the
             next own period.
             Transmit gives the waveform to the transmitter twin (Waveform) with the sample to
             start from (skipSamples); the transmitter twin plays it at the audio drive
             ('CL-044-12') and tells when it has started (AudioStarted) and when its last sample
             was played (AudioEnded).
             At AudioStarted the transmission has started: transmit gives the QSO one
             TransmissionStarted with the Message as it goes on the air (sentMessage): its
             content the packed text, its frequency the Tx offset it goes out at, its
             periodStartMs the start of its period; it carries no SNR. The Message is the same
             for a late start that lacks the part left out. Transmit gives Rx Frequency the same
             Message at that moment (sentMessagePort).
             At AudioEnded transmit gives the transmitter back (ReleaseTransmitter).
             The release deadline is fixed when transmit gives the waveform: that moment plus the
             length of the samples from skipSamples to the last plus
             releaseLimits::releaseMarginMs; for a transmission on time or late alike, the period
             start plus the audio delay plus the frame length of operatingMode plus
             releaseMarginMs. An AudioStarted that comes later, after the key, does not move it:
             the transmitter twin leaves out the samples that passed meanwhile ('CL-009-06').
             The wait for it counts the time that has passed, whatever the PC clock and the shack
             time do. A transmission whose audio has ended by the release deadline completes,
             however late transmit takes the AudioEnded. One whose AudioEnded has not come by
             then is ended there: transmit halts the audio (HaltAudio) and gives the transmitter
             back. A transmission whose AudioStarted does not come is ended at its release
             deadline in the same way; the QSO gets no TransmissionStarted.
             A change of ownParity or operatingMode before the waveform is given, by which the
             period asked for is no own period any more, ends the request: transmit gives the
             transmitter back, without a refusal. An approval that comes while nothing waits for
             it is given back at once.
             A TransmitterRefused that comes while transmit is asking or sending takes the
             approval back and ends the transmission at once: transmit halts the audio, and one
             whose audio had not started is refused with notApproved. A halt ends the transmission
             at once wherever its course is (CL-009-16).
             Transmit owns txOffset; at its station's start it is the one the station's
             StationRecord keeps, and the station updates the record at each change of it
             ('CL-045-01').
             It takes a SetTxOffset of the QSO, the waterfall and Auto at once when its frequency
             lies within txOffsetRange, also while a tune is under way (CL-111-06), but one of the
             waterfall that 'CL-119-09' refuses, and keeps txOffset for one outside; it gives
             txOffset to all three and to receive.
             Transmit reads the shack time as it stands at the moment it takes an event; every
             refusal and every start is made from the time read that way, but for what CL-009-02
             keeps as planned once the transmitter is asked for. */
        require 'CL-009-02' { in :>> transmit = transmit; }
        require 'CL-009-10' { in :>> transmit = transmit; }
        require 'CL-009-01' { in :>> transmit = transmit; }
        @DiffersFromSource {
            what = "WSJT-X starts the audio TxDelay after its radio reports the PTT command "
                + "carried out (MainWindow::handle_transceiver_update, "
                + "startTxAudioAfterPttDelay); the transmitter twin plays it from the confirmed "
                + "key without a TxDelay ('CL-009-06'), at the place in the period 'CL-009-02' "
                + "gives.";
        }
        @CoderChoice { what = "a transmission whose AudioStarted does not come"; }
        @CoderChoice { what = "a change of ownParity or operatingMode before the waveform"; }
        @CoderChoice { what = "an approval that comes while nothing waits for it"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-009-16'> 'The halt of transmission' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* At each halt, transmit MUST halt at once what it has under way and give the
             transmitter back (transmitAllowed).
             A halt is each transmitAllowed false that its station gives it, also when it was
             false already. The station gives one, in whichever state its life is, at an emergency
             halt ('CL-008-20'), when its slice stops being live and when the shack ends.
             At a halt transmit halts the audio (HaltAudio) and gives the transmitter back
             (ReleaseTransmitter with atHalt true, which every other one has false) whatever it
             holds, also when it holds nothing: the release that ended the last transmission or
             tone may not be confirmed, and transmit does not know whether the radio is keyed.
             A halt ends the transmission under way (CL-009-03) and a tune, its check and its wait
             for transmitAllowed included (CL-111-06); it gives the QSO nothing.
             A halt is taken at every moment and in every state of the life; it waits for no step
             of transmit, for no decoding and for no display.
             After a halt the life is idle and tuneOn is false. While transmitAllowed is false
             transmit asks for nothing: a message to send waits until transmitting is allowed
             again, and nothing transmits by itself.
             The halt promises nothing about audio already given on: the transmitter twin plays
             without a time promised under load. Whether the radio has confirmed its release is
             the transmitter twin's ('CL-008-09'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-008-003'> 'The life of transmit and a message on the air' {
        subject transmit : WsjtRustTransmit::Transmit;
        @CaseLevel { level = 1; }
        enum def MessageChangeAt {
            enum messageKept; enum beforePeriodStart;
            enum beforeAudioStart {
                doc /* The message changes before transmit gives the waveform (Waveform). */
            }
            enum afterAudioStart {
                doc /* The message changes after transmit has given the waveform (Waveform). */
            }
        }
        enum def TakenAwayAt {
            enum notTakenAway; enum whileAwaitingPeriod; enum whileAsking; enum whileSending;
            enum nextQSOAtOnce {
                doc /* Taken away while awaitingPeriod by the halt of the QSO, and present again at
                       once for the next one: transmitterNeed goes forQSO, absent, forQSO. */
            }
        }
        enum def RefusalCause {
            enum notRefused;
            enum byOtherStation { doc /* its run: refusedAt whenAsked */ }
            enum byRadio;
            enum bySwrFault;
            enum byShackTime { doc /* its run: refusedAt whenAsked */ }
            enum byText { doc /* its run: refusedAt whenAsked */ }
            enum byTune { doc /* its run: refusedAt whenAsked */ }
        }
        enum def RefusedAt {
            enum duringAudio;
            enum beforeAudio { doc /* its run: refusalCause byRadio */ }
            enum whenAsked { doc /* its run: refusalCause bySwrFault */ }
        }
        enum def HaltAt { enum noHalt; enum underWay; enum nothingHeld; }
        enum def AudioEnd { enum endedInTime; enum takenAfterDeadline; enum notEndedByDeadline; }
        enum def MessageAt { enum presentBeforePeriod; enum presentAfterAudioDelay; }
        enum def PCClockSetBack {
            enum notSetBack;
            enum whileAsking {
                doc /* The PC clock is set back by an hour after transmit has asked for the
                       transmitter: transmit gives the audio when the time planned has passed. */
            }
            enum whileSending {
                doc /* The PC clock is set back by an hour while the audio plays, and no AudioEnded
                       comes: transmit halts the audio and gives the transmitter back when the time
                       to the release deadline has passed; its run: audioEnd notEndedByDeadline. */
            }
        }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> transmit.operatingMode; }
        in messageChangeAt : MessageChangeAt default MessageChangeAt::messageKept {
            ref :> transmit.messageToSendPort.messageToSend; }
        in takenAwayAt : TakenAwayAt default TakenAwayAt::notTakenAway {
            ref :> transmit.messageToSendPort.messageToSend; ref :> transmit.transmitterNeed; }
        in callingCQ : Boolean default false {
            ref :> transmit.messageToSendPort.otherCallsign; ref :> transmit.transmitterNeed; }
        in refusalCause : RefusalCause default RefusalCause::notRefused {
            ref :> transmit.transmitterSlicePort.transmitterRefused;
            ref :> transmit.transmitterSlicePort.approved;
            ref :> transmit.txBeginPort.timeCondition;
            ref :> transmit.messageToSendPort.messageToSend;
            ref :> transmit.tunePort.setTune; }
        in refusedAt : RefusedAt default RefusedAt::duringAudio {
            ref :> transmit.transmitterSlicePort.transmitterRefused;
            ref :> transmit.txBeginPort.timeCondition; }
        in haltAt : HaltAt default HaltAt::noHalt {
            ref :> transmit.transmitAllowed;
            ref :> transmit.transmitterSlicePort.releaseTransmitter; }
        in audioEnd : AudioEnd default AudioEnd::endedInTime {
            ref :> transmit.transmissionAudioPort.audioEnded; }
        in messageAt : MessageAt default MessageAt::presentBeforePeriod {
            ref :> transmit.messageToSendPort.messageToSend;
            ref :> transmit.txBeginPort.currentTimeMs; }
        in pcClockSetBack : PCClockSetBack default PCClockSetBack::notSetBack {
            ref :> transmit.txBeginPort.currentTimeMs; }
        objective { verify 'CL-111-01'; verify 'CL-009-03'; verify 'CL-009-16'; }
    }

    verification <'TC-006-006'> 'A message of the QSO on the band' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* With every split, no sample of the waveform reaches the radio's audio input before
               the radio reports that it transmits. */
        @CaseLevel { level = 3; }
        enum def RadioWay { enum catLink; enum flexRadio; }
        in splitChosen : WsjtRustRadioController::SplitOperation
            default WsjtRustRadioController::SplitOperation::noSplit {
            ref :> transmit.transmitterSlicePort.shiftHz; }
        in way : RadioWay default RadioWay::catLink {
            ref :> transmit.transmitterSlicePort.approved; }
        objective { verify 'CL-009-03'; }
    }

    requirement <'CL-111-06'> 'The Tune tone' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* On a SetTune that switches the Tune tone on and on every FindLevel it takes,
             transmit MUST ask the transmitter twin for the transmitter, play an unmodulated tone
             while the approval holds, and end the tone when it is switched off, when the
             transmitter twin takes its approval back, at a halt, or at its limit at the latest
             (life, tuneTone).
             The Tune is a toggle of the controls: a SetTune switches it on or off, and tuneOn
             says which it is.
             The tone of a SetTune goes out at its txOffset, or at tuneTone::toneHz when it names
             none; the tone of a FindLevel goes out at tuneTone::toneHz. Transmit plays it at its
             played frequency: that offset less the shift the approval gives ('CL-009-07'). The
             transmitter twin plays it at the tone's level and reads its meters ('CL-044-12',
             'CL-044-21', 'CL-044-23').
             While the station's slice is not live (hashedCallsignsPort.sliceLive false) no
             SetTune that switches on and no FindLevel is taken and none waits; nothing changes,
             refusal neither: the error field shows sliceNotLive ('CL-037-02').
             While it is live one is not taken, and nothing changes, with the first of these that
             applies, in this order, and the order counts: autoOn while
             Auto is on at the station, qsoActive while its QSO is active, both by 'CL-119-09';
             busy while the life is awaitingPeriod, asking, sending or tuning;
             frequencyOutOfRange for a txOffset outside txOffsetRange. Any two can apply
             together, and the first decides; refusal names it.
             While the slice is live a SetTune is not refused because the last transmission due
             was refused, whatever the reason, and not because transmitAllowed is false: a tune
             taken makes tuneOn true, which takes the station's life to transmit.
             A tune taken asks the transmitter twin for the transmitter as soon as
             transmitAllowed is true (RequestTransmitter with the tone's offset, forTune for a
             SetTune and forLevelFinding for a FindLevel) and waits for its answer without a
             limit of its own: the transmitter twin makes its Tune check first ('CL-009-11'),
             approves when the check passes, keys the radio and releases it ('CL-008-09').
             With the approval transmit gives the tone at once (Tone, with the played
             frequency); the transmitter twin plays it from the confirmed key ('CL-009-06'), and
             its limit counts from there: a check that passes always gives the tone.
             The tune ends: at a SetTune that switches off, which is always taken, also during
             the check; when the transmitter twin refuses the transmitter or takes its approval
             back (TransmitterRefused: the Tune check failed, the control link or the audio of the
             transmitter is missing ('CL-008-04'), an SWR fault, the end of a level finding); at a
             halt (CL-009-16), also while it still waits
             for transmitAllowed; and at its limit. At each end transmit halts the tone
             (HaltAudio) and gives the transmitter back, the life is idle and tuneOn is false.
             A tone switches off by itself at its limit, when tuneTone::limitSeconds have passed
             since it started (AudioStarted), whatever the PC clock and the shack time do. No
             setting changes the limit.
             tuneRemainingSeconds is what is left of the running tone before its limit, rounded
             up; it is 0 without one, also during the check.
             While a tune is under way a transmission due is refused with busy (CL-009-03). The
             tone keeps its frequency to its end: a SetTxOffset taken during the tune (CL-009-03)
             changes txOffset, which counts from the next transmission. */
        require 'CL-009-16' { in :>> transmit = transmit; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-111-010'> 'The Tune tone on request' {
        subject transmit : WsjtRustTransmit::Transmit;
        @CaseLevel { level = 1; }
        enum def ToneEnd { enum switchedOff; enum toneLimit; enum halted; enum approvalTakenBack; }
        enum def EndAt {
            enum duringTone; enum duringCheck;
            enum beforeAllowed {
                doc /* The tune is taken and transmitting not allowed yet: transmit has asked for
                       nothing, and asks for nothing after the halt; its run: toneEnd halted. */
            }
        }
        enum def ToneOffset { enum offsetAbsent; enum offsetWithin; }
        enum def TwinAtTune { enum twinReady; enum underSwrFault; enum underRadioFault; }
        enum def RunningAtTune { enum nothingRuns; enum autoRuns; enum qsoRuns; }
        enum def PCClockDuringTone {
            enum notMoved;
            enum setBack {
                doc /* The PC clock is set back by an hour while the tone plays: the tone ends when
                       limitSeconds have passed; its run: toneEnd toneLimit. */
            }
        }
        in allowedAtTune : Boolean default false { ref :> transmit.transmitAllowed; }
        in sliceLiveAtTune : Boolean default true {
            ref :> transmit.hashedCallsignsPort.sliceLive; }
        in runningAtTune : RunningAtTune default RunningAtTune::nothingRuns {
            ref :> transmit.autoOn; ref :> transmit.qsoActive; ref :> transmit.refusal; }
        in twinAtTune : TwinAtTune default TwinAtTune::twinReady {
            ref :> transmit.transmitterSlicePort.approved;
            ref :> transmit.transmitterSlicePort.transmitterRefused; }
        in toneEnd : ToneEnd default ToneEnd::switchedOff {
            ref :> transmit.tunePort.setTune; ref :> transmit.tuneTone;
            ref :> transmit.transmitAllowed;
            ref :> transmit.transmitterSlicePort.transmitterRefused; }
        in endAt : EndAt default EndAt::duringTone {
            ref :> transmit.transmitterSlicePort.approved; ref :> transmit.transmitAllowed; }
        in toneOffset : ToneOffset default ToneOffset::offsetAbsent {
            ref :> transmit.tunePort.setTune; }
        in qsoAsksTxOffset : Boolean default false {
            doc /* The QSO asks for a Tx offset within txOffsetRange while the tone plays:
                   txOffset changes, the tone does not. */
            ref :> transmit.messageToSendPort.setTxOffset; ref :> transmit.txOffset; }
        in pcClockDuringTone : PCClockDuringTone default PCClockDuringTone::notMoved {
            ref :> transmit.txBeginPort.currentTimeMs; }
        assert constraint noLimitInCheck {
            endAt != EndAt::duringCheck or toneEnd != ToneEnd::toneLimit }
        assert constraint onlyAHaltBeforeAllowed {
            endAt == EndAt::beforeAllowed implies
                (toneEnd == ToneEnd::halted and not allowedAtTune) }
        assert constraint setBackNeedsATone {
            pcClockDuringTone == PCClockDuringTone::setBack implies endAt == EndAt::duringTone }
        objective { verify 'CL-111-06'; }
    }

    verification <'TC-111-022'> 'A Tune tone of the operator on the radio' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* With every split, no sample of the tone reaches the radio's audio input before the
               radio reports that it transmits; the tone lasts from that report until it is
               switched off. */
        @CaseLevel { level = 3; }
        enum def RadioWay { enum catLink; enum flexRadio; }
        in splitChosen : WsjtRustRadioController::SplitOperation
            default WsjtRustRadioController::SplitOperation::noSplit {
            ref :> transmit.transmitterSlicePort.shiftHz; }
        in way : RadioWay default RadioWay::catLink {
            ref :> transmit.transmitterSlicePort.approved; }
        objective { verify 'CL-111-06'; }
    }

    requirement <'CL-111-11'> 'A Tune passed on to transmit' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* Transmit MUST take each Tune the controls ask for, and show the controls what
             became of it.
             Each SetTune and each FindLevel of the controls reaches transmit over tunePort;
             nothing stands between. A SetTune that switches on while a tune is under way starts
             nothing (busy, CL-111-06). A SetTune that switches off is taken at all times; one
             that comes while no tune is under way changes nothing.
             Transmit answers no SetTune and no FindLevel. The controls read what became of it:
             tuneOn from the tune taken to its end, tuneRemainingSeconds once the tone plays,
             and, while the slice is live, refusal when it was not taken or its tune ended before
             its tone played: autoOn, qsoActive, busy, frequencyOutOfRange, or notApproved with
             the transmitter twin's reason (transmitterRefusal, CL-111-06). */
        require 'CL-111-06' { in :>> transmit = transmit; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-111-021'> 'A Tune passed on' {
        subject transmit : WsjtRustTransmit::Transmit;
        @CaseLevel { level = 1; }
        enum def TuneAsked {
            enum switchOn; enum switchOnWhileTuning; enum switchOff; enum switchOffWithoutTune;
        }
        enum def TuneOutcome { enum tonePlays; enum notTaken; enum endedBeforeTone; }
        in tuneAsked : TuneAsked default TuneAsked::switchOn { ref :> transmit.tunePort.setTune; }
        in tuneOutcome : TuneOutcome default TuneOutcome::tonePlays {
            ref :> transmit.transmitterSlicePort.approved;
            ref :> transmit.transmitterSlicePort.transmitterRefused; ref :> transmit.refusal; }
        objective { verify 'CL-111-11'; }
    }

    requirement <'CL-009-10'> 'A text packed as WSJT-X packs it' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* Transmit MUST pack the text of every message to send into the 77 bits that WSJT-X's
             packer gives for it, in the form in which WSJT-X transmits it, and refuse only a text
             that it cannot transmit at all (messageTextLimits, freeTextLimits, encodeReference).
             The text is normalized as WSJT-X does: letters to upper case, NUL as a blank in FT8
             and in FT4, runs of blanks to one blank, no blank at either end.
             The family is chosen in WSJT-X's order, and a form other than telemetry and free
             text fits only when it passes WSJT-X's round-trip check; a form that fails it is no
             refusal, and the next family is tried, as WSJT-X's packer does. The check runs with
             the table of hashed callsigns ('CL-024-01') as receive gives it
             (hashedCallsignTable) before this message, without the callsigns WSJT-X's packer
             adds to its tables for this message, which it adds only after the form is chosen; a
             hashed callsign that the table does not hold unpacks as '<...>', which the check
             takes for the callsign this form hashed.
             A text that fits no other family goes out as free text, as WSJT-X's packer makes it:
             its first freeTextLimits::maxCharacters characters. A telemetry word of fewer than 18
             digits, and a Field Day or RTTY Roundup message with a callsign that is not a
             standard one, go out in the form WSJT-X's packer gives them.
             The packed text is the text that goes on the air: the normalized text in the form
             WSJT-X transmits it, each hashed callsign written as the callsign in angle brackets.
             It is the content of the transmission's Message (CL-009-03).
             A text is not packed, and its transmission is refused with packRefused: when nothing
             is left of it after it is normalized; when the normalized text has more than
             messageTextLimits::maxCharacters characters; when it is a DXpedition message, which
             a semicolon other than one leading TU; marks; when it fits no other family and one
             of its first freeTextLimits::maxCharacters characters is outside
             freeTextLimits::alphabet.
             A text that is not packed changes nothing. Transmit gives receive each text it
             packs (packedText), from which the table of 'CL-024-01' learns. */
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 1.8, 1.9"; }
        @DiffersFromSource {
            what = "WSJT-X transmits the DXpedition message of a Fox; transmit does not, since "
                + "the station never operates as a Fox ('CL-024-06').";
        }
        @DiffersFromSource {
            what = "WSJT-X cuts a text of more than 37 characters to 37 and transmits what is "
                + "left; transmit refuses it ('CL-009-10').";
        }
        @DiffersFromSource {
            what = "genft4 ends an FT4 text at its first NUL; transmit takes NUL as a blank in "
                + "both OperatingModes, as WSJT-X's FT8 packer does ('CL-009-10').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-009-01'> 'FT8 and FT4 audio of a message' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* Transmit MUST turn each message it packs into the samples of the transmission
             WSJT-X's transmitter transmits for it in operatingMode (waveformMatch,
             encodeReference).
             The 77 bits transmit packs from the text (CL-009-10) become the transmission as
             WSJT-X makes it in that OperatingMode: the checksum, the code, the tones, the sync
             and the waveform, sampled at 48 kHz as its transmitter samples it, with tone 0 at
             the played frequency (CL-009-03).
             The waveform is mono samples at 48 kHz from the first sample of the transmission to
             its last, and nothing before or after them: 48 samples for each ms of the frame
             length of operatingMode. Its amplitude is 1, with the ramp at each end; its first
             sample is 0.
             A text that is not packed gives no waveform (packRefused).
             A lowest tone outside txOffsetRange gives no waveform, and the transmission is
             refused with frequencyOutOfRange, after the text is packed, so that the table of
             'CL-024-01' has learned from it. The text is packed first, and
             the order counts: a text that is not packed and whose lowest tone is outside the
             range is refused with packRefused. */
        require 'CL-009-10' { in :>> transmit = transmit; }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md part 2"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-001'> 'A message as FT8 or FT4 audio' {
        subject transmit : WsjtRustTransmit::Transmit;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def TransmittedFamily {
            enum standardText; enum portableText; enum nonstandardText; enum freeTextText;
            enum telemetryText; enum fieldDayText; enum rttyRoundupText; enum euVHFText;
            enum wsprText; enum shortTelemetry; enum contestNonstandard; enum nextFamily;
            enum emptyText; enum textTooLong; enum dxpeditionText;
            enum characterOutsideAlphabet {
                doc /* A text that fits no other family, with a character outside the alphabet
                       among its first 13. */
            }
            enum laterCharacterOutside {
                doc /* The same with that character after the first 13: the text is packed. */
            }
        }
        enum def TableBefore { enum tableWithoutOther; enum otherCallsignSameHash; }
        enum def TextForm { enum normalized; enum toNormalize; enum withNUL; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> transmit.operatingMode; }
        in transmittedFamily : TransmittedFamily default TransmittedFamily::standardText {
            ref :> transmit.messageToSendPort.messageToSend; }
        in textForm : TextForm default TextForm::normalized {
            ref :> transmit.messageToSendPort.messageToSend; }
        in tableBefore : TableBefore default TableBefore::tableWithoutOther {
            ref :> transmit.hashedCallsignsPort.hashedCallsignTable; }
        objective { verify 'CL-009-01'; verify 'CL-009-10'; }
    }
}
