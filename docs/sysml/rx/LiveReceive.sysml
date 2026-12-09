package WstxLiveReceive {
    private import ScalarValues::*;
    private import WstxRxPart::ReceiveService;
    private import WstxReceiveControl::OperatingModeGiven;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModeProcessing::ProcessingRequest;
    private import WstxModeProcessing::Cancel;
    private import WstxModeProcessing::DecoderRunLimit;
    private import WstxModeProcessing::DecoderRestart;
    private import WstxModeProcessing::DecodeEnd;
    private import WstxModeProcessing::ProcessingResult;
    private import WstxAudioStreams::SampleBlock;
    private import WstxAudioStreams::EpochProposal;
    private import WstxAudioStreams::EpochAccepted;
    private import WstxAudioStreams::ReadMarks;
    private import WstxAudioControl::AudioStatus;
    private import WstxDecodedMessages::PeriodSpan;
    private import WstxDecodedMessages::DecodedMessage;
    private import WstxStationTime::PeriodDecoded;
    private import WstxStationTime::ReadTime;
    private import WstxReceiveControl::ReceiveReadiness;
    private import WstxStationTime::StationHeard;
    private import WstxStationTime::BandAudio;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelNotes::FollowsSource;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-006-02'> 'Rx control readiness' {
        subject rxControl : ReceiveService;
        in ref backend : WstxShack::Backend;
        doc /* Rx control MUST report, while the station runs, whether it is ready and, while
             it is not, why (PeriodDecoding).
             It is ready from an AudioStatus of the capture with ready true until one with
             ready false, and its state is decoding while it is ready and a DecoderRun of
             CL-007-05 is in work.
             No part switches it on or off.
             While it is not ready it gives the reason captureNotReady.
             It answers every ReadReceive at once with its ReceiveReading.
             It sends its ReceiveReadiness on decodedMessages, display and heard at station start
             and with every change of DecodingCondition. */
        assume WstxInputAudioEndpoint::'CL-008-08' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        assume 'CL-007-05' { in :>> rxControl = rxControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def PeriodDecoding {
        doc /* Rx control and the DecoderRuns. A state is reported as the literal of
             DecodingCondition of its name.
             Every Boolean attribute is false at station start.
             Rx control sends a ReadTime with each SampleBlock it takes, and judges the
             guards of that block with the StationTime that answers it (CL-007-01).
             An event in a state that has no transition for it, or whose guards all fail,
             leaves the state as it is; Rx control then sends nothing but the answers to the
             reads (CL-006-02, CL-008-03, ReadDiagnostics), the spectrum rows (CL-006-03)
             and, for a SampleBlock, its ReadTime.
             A transition accepted when an attribute is true is taken when the attribute
             becomes true in its state, and when the state is entered while it is true;
             stageLimitDue and stalled follow time, not a SampleBlock, and their transitions
             are taken after that of the SampleBlock in work.
             One SampleBlock can finish the decoding of a period and bring a DecoderRun of the
             next period due (CL-007-01): in waiting a transition then does both, the
             period's sends before the DecoderRun's; in decoding that DecoderRun is not made
             (CL-007-05), and the block's transition is that of the period. */
        ref part rxControl : ReceiveService;
        attribute decoderRunDue : Boolean := false {
            doc /* True for a SampleBlock with which a DecoderRun comes due by CL-007-05, which
                 says in which periods none does, and is made: no DecoderRun is in work, and
                 its period is not a transmit period (CL-061-04). */ }
        attribute stageLimitDue : Boolean := false {
            doc /* True from the moment StationTime reaches the time limit of the FT8
                 DecoderRun first or second in work until Rx control has sent that DecoderRun its
                 DecoderRunLimit (CL-007-05); never for a DecoderRun that Rx control has sent a
                 Cancel or a DecoderRestart. */ }
        attribute periodDone : Boolean := false {
            doc /* True for a DecodeEnd of the DecoderRun in work, and for a SampleBlock, with
                 which the decoding of a period of the current source is done (CL-007-01);
                 never for a period whose decoding CL-007-01 never counts as done: one in which
                 no DecoderRun comes due, and one that an epoch, a change of the
                 OperatingMode or the moment Rx control stopped being ready ended before its
                 decoding was done. */ }
        attribute transmitPeriod : Boolean := false {
            doc /* True when that period is a transmit period (CL-061-04). */ }
        attribute viewDue : Boolean := false {
            doc /* True when CL-007-01 publishes the view of that period: it is not of an
                 earlier period than the view last published, and its id does not pass
                 DecodedMessageLimits::maxCount. */ }
        attribute answersDecoderRun : Boolean := false {
            doc /* True for a ProcessingResult or a DecodeEnd that names the request of the
                 DecoderRun in work. */ }
        attribute decodedMessageRefused : Boolean := false {
            doc /* True for a ProcessingResult that CL-008-03 drops, and for one of a DecoderRun
                 that does not belong to the current source, also while Rx control has none,
                 which CL-007-01 drops. */ }
        attribute otherStationNamed : Boolean := false {
            doc /* True for a ProcessingResult whose message names its OtherStation
                 (CL-007-13). */ }
        attribute operatingModeChanged : Boolean := false {
            doc /* True for an OperatingModeGiven whose OperatingMode differs from
                 LiveReceiveValues::operatingMode (CL-008-03). */ }
        attribute stalled : Boolean := false {
            doc /* True while the DecoderRun in work has shown no progress for its stall time and
                 Rx control has not restarted the decoder for it (CL-007-05). */ }
        attribute stopping : Boolean := false {
            doc /* True from the Cancel that decodingStopped sends until the DecodeEnd of
                 that DecoderRun. */ }

        entry action reportAtStart {
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
        }
        then notReady;
        state notReady;
        state waiting;
        state decoding;

        transition becameReady first notReady accept status : AudioStatus
            via rxControl.audio if status.ready and not stopping
            do action {
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then waiting;
        transition becameReadyInWork first notReady accept status : AudioStatus
            via rxControl.audio if status.ready and stopping
            do action {
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then decoding;
        transition waitingStopped first waiting accept status : AudioStatus
            via rxControl.audio if not status.ready
            do action {
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then notReady;
        transition decodingStopped first decoding accept status : AudioStatus
            via rxControl.audio if not status.ready
            do action {
                send new Cancel() via rxControl.processing;
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then notReady;

        transition epochTakenNotReady first notReady accept epoch : EpochProposal
            via rxControl.audio
            do send new EpochAccepted(request = epoch) via rxControl.audio
            then notReady;
        transition epochTakenWaiting first waiting accept epoch : EpochProposal
            via rxControl.audio
            do send new EpochAccepted(request = epoch) via rxControl.audio
            then waiting;
        transition epochTakenDecoding first decoding accept epoch : EpochProposal
            via rxControl.audio
            do action {
                send new EpochAccepted(request = epoch) via rxControl.audio;
                send new Cancel() via rxControl.processing;
            }
            then decoding;
        transition operatingModeChangedDecoding first decoding accept OperatingModeGiven
            via rxControl.control
            if operatingModeChanged do send new Cancel() via rxControl.processing then decoding;

        transition decoderRunMade first waiting accept SampleBlock via rxControl.audio
            if decoderRunDue and not periodDone
            do action {
                send new ReadTime() via rxControl.time;
                send new ProcessingRequest() via rxControl.processing;
                send new ReadMarks() via rxControl.audio;
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then decoding;
        transition transmitPeriodWaiting first waiting accept SampleBlock
            via rxControl.audio if periodDone and viewDue and transmitPeriod and not decoderRunDue
            do action {
                send new ReadTime() via rxControl.time;
                send new PeriodSpan() via rxControl.decodedMessages;
            }
            then waiting;
        transition periodMissedWaiting first waiting accept SampleBlock via rxControl.audio
            if periodDone and viewDue and not transmitPeriod and not decoderRunDue
            do action {
                send new ReadTime() via rxControl.time;
                send new PeriodSpan() via rxControl.decodedMessages;
                send new BandAudio() via rxControl.heard;
                send new PeriodDecoded() via rxControl.heard;
            }
            then waiting;
        transition periodMissedUnseenWaiting first waiting accept SampleBlock
            via rxControl.audio
            if periodDone and not viewDue and not transmitPeriod and not decoderRunDue
            do action {
                send new ReadTime() via rxControl.time;
                send new BandAudio() via rxControl.heard;
                send new PeriodDecoded() via rxControl.heard;
            }
            then waiting;
        transition periodMissedDecoderRunMade first waiting accept SampleBlock via rxControl.audio
            if decoderRunDue and periodDone and viewDue and not transmitPeriod
            do action {
                send new ReadTime() via rxControl.time;
                send new PeriodSpan() via rxControl.decodedMessages;
                send new BandAudio() via rxControl.heard;
                send new PeriodDecoded() via rxControl.heard;
                send new ProcessingRequest() via rxControl.processing;
                send new ReadMarks() via rxControl.audio;
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then decoding;
        transition periodMissedUnseenDecoderRunMade first waiting accept SampleBlock
            via rxControl.audio
            if decoderRunDue and periodDone and not viewDue and not transmitPeriod
            do action {
                send new ReadTime() via rxControl.time;
                send new BandAudio() via rxControl.heard;
                send new PeriodDecoded() via rxControl.heard;
                send new ProcessingRequest() via rxControl.processing;
                send new ReadMarks() via rxControl.audio;
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then decoding;
        transition transmitPeriodDecoderRunMade first waiting accept SampleBlock via rxControl.audio
            if decoderRunDue and periodDone and viewDue and transmitPeriod
            do action {
                send new ReadTime() via rxControl.time;
                send new PeriodSpan() via rxControl.decodedMessages;
                send new ProcessingRequest() via rxControl.processing;
                send new ReadMarks() via rxControl.audio;
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then decoding;
        transition transmitPeriodUnseenDecoderRunMade first waiting accept SampleBlock
            via rxControl.audio if decoderRunDue and periodDone and not viewDue and transmitPeriod
            do action {
                send new ReadTime() via rxControl.time;
                send new ProcessingRequest() via rxControl.processing;
                send new ReadMarks() via rxControl.audio;
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then decoding;

        transition decodedMessageFound first decoding accept ProcessingResult
            via rxControl.processing
            if answersDecoderRun and not decodedMessageRefused and otherStationNamed
            do action {
                send new DecodedMessage() via rxControl.decodedMessages;
                send new StationHeard() via rxControl.heard;
            }
            then decoding;
        transition decodedMessageFoundUnnamed first decoding accept ProcessingResult
            via rxControl.processing
            if answersDecoderRun and not decodedMessageRefused and not otherStationNamed
            do send new DecodedMessage() via rxControl.decodedMessages then decoding;
        transition decoderRunEnded first decoding accept DecodeEnd via rxControl.processing
            if answersDecoderRun and not periodDone
            do action {
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then waiting;
        transition periodDecoded first decoding accept DecodeEnd via rxControl.processing
            if answersDecoderRun and periodDone and viewDue and not transmitPeriod
            do action {
                send new PeriodSpan() via rxControl.decodedMessages;
                send new BandAudio() via rxControl.heard;
                send new PeriodDecoded() via rxControl.heard;
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then waiting;
        transition periodDecodedUnseen first decoding accept DecodeEnd
            via rxControl.processing
            if answersDecoderRun and periodDone and not viewDue and not transmitPeriod
            do action {
                send new BandAudio() via rxControl.heard;
                send new PeriodDecoded() via rxControl.heard;
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then waiting;
        transition periodDecodedTransmit first decoding accept DecodeEnd
            via rxControl.processing
            if answersDecoderRun and periodDone and viewDue and transmitPeriod
            do action {
                send new PeriodSpan() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then waiting;
        transition periodDecodedTransmitUnseen first decoding accept DecodeEnd
            via rxControl.processing
            if answersDecoderRun and periodDone and not viewDue and transmitPeriod
            do action {
                send new ReceiveReadiness() via rxControl.decodedMessages;
                send new ReceiveReadiness() via rxControl.display;
                send new ReceiveReadiness() via rxControl.heard;
            }
            then waiting;
        transition limitReached first decoding accept when stageLimitDue
            do send new DecoderRunLimit() via rxControl.processing then decoding;
        transition periodMissed first decoding accept SampleBlock via rxControl.audio
            if periodDone and viewDue and not transmitPeriod
            do action {
                send new ReadTime() via rxControl.time;
                send new PeriodSpan() via rxControl.decodedMessages;
                send new BandAudio() via rxControl.heard;
                send new PeriodDecoded() via rxControl.heard;
            }
            then decoding;
        transition periodMissedUnseen first decoding accept SampleBlock via rxControl.audio
            if periodDone and not viewDue and not transmitPeriod
            do action {
                send new ReadTime() via rxControl.time;
                send new BandAudio() via rxControl.heard;
                send new PeriodDecoded() via rxControl.heard;
            }
            then decoding;
        transition transmitPeriodDecoding first decoding accept SampleBlock
            via rxControl.audio if periodDone and viewDue and transmitPeriod
            do action {
                send new ReadTime() via rxControl.time;
                send new PeriodSpan() via rxControl.decodedMessages;
            }
            then decoding;
        transition restarted first decoding accept when stalled
            do send new DecoderRestart() via rxControl.processing then decoding;
        transition restartedNotReady first notReady accept when stalled
            do send new DecoderRestart() via rxControl.processing then notReady;
    }

    verification <'TC-018-003'> 'Rx control ready or not with its reason' {
        subject rxControl : ReceiveService;
        @CaseLevel { level = 1; }
        enum def LossMoment {
            enum none; enum whileWaiting;
            enum whileDecoderRunInWork {
                doc /* Needs the capture ready again before the withdrawn DecoderRun's
                     DecodeEnd. */ }
        }
        in loss : LossMoment default LossMoment::none { ref varies :> rxControl.audio.status; }
        objective { verify 'CL-006-02'; }
    }

    requirement <'CL-007-01'> 'Periods decoded' {
        subject rxControl : ReceiveService;
        in ref backend : WstxShack::Backend;
        doc /* Rx control MUST, while it is ready, cut the receive stream into the periods of
             its OperatingMode on StationTime, give each period's audio to the operatingModes
             part in the DecoderRuns of CL-007-05, publish each ProcessingResult of a DecoderRun as
             a DecodedMessage when the decoder gives it, and publish the DecodedMessages of each
             period as one view when the period's decoding is done (PeriodDecoding,
             OperatingModeFigures, DecodedMessage).
             The StationTime of a sample is the PCClock time that the tie of its epoch
             gives it (CaptureTie) plus the ClockCorrection of the StationTime that Rx control
             reads when it takes the sample's block.
             A period begins with the first sample whose StationTime lies in a later
             period of the OperatingMode than the period in work.
             A period ends where the next begins.
             The place of a sample in its period is its distance from the period start in
             samples of the stream: the first sample of a period that begins at a boundary
             is at place 0; the first sample of an epoch or after a change of the
             OperatingMode is at its StationTime less the period start, in samples rounded
             down; each later sample is at the place of that first sample plus the frames
             counted between them, so that the frames of a gap of known length keep their
             places.
             The audio of a DecoderRun is the period's samples from place 0 up to, and not
             including, the DecoderRun's place, each at its place; a place without a sample
             is 0.
             With the same tie and the same ClockCorrection, the periods and the DecoderRuns are
             the same however the stream is cut into blocks.
             What one block brings is done in the order of its samples, as if the block
             were cut before each sample that begins a period or reaches a place: a period
             ends with the first sample of the next, a DecoderRun comes due with the sample that
             reaches its place (CL-007-05), and the DecoderRuns whose places one sample reaches
             come due in the order of their places.
             Each DecoderRun is one ProcessingRequest: the OperatingMode; the audio as samples;
             periodStartUTCMs, the period start in StationTime; which FT8DecoderRun it is for
             FT8 and none for FT4; and the APrioriKnowledge of the DecoderQSOContext last given
             before the DecoderRun is made.
             Before the first DecoderQSOContext, Rx control uses an APrioriKnowledge with no
             callsigns, calling, rxOffsetHz 0, txOffsetHz 0, cqOnly false, ft8APEnabled false, no
             otherGrid, the activity none, and decodeDepth and superFoxToleranceHz at the
             defaults of the shack's settings (WstxQsoControl::QSOShared).
             The first sample of an epoch, and the first sample Rx control takes after an
             OperatingModeGiven that changes the OperatingMode
             (WstxStationAuthority::'CL-005-08'), begin a new period, the one their
             StationTime gives, also when it has the start of the period they end.
             An epoch and a change of the OperatingMode while Rx control is ready, and the moment
             Rx control stops being ready, withdraw the DecoderRun in work (Cancel), whatever its
             period; that moment ends the period in work, and a period that an epoch, a
             change of the OperatingMode or that moment ends gets no further DecoderRun, and its
             decoding, when it was not done before, is never done.
             Each DecodedMessage is a message a station on the band transmitted in its period
             (WstxBand::Transmission), heard on the band (the port dialFrequency).
             A DecoderRun belongs to the source that is current when it is made; a ProcessingResult
             of a DecoderRun that does not belong to the current source, also while Rx control has
             none, is dropped.
             A DecodedMessage's periodStartUTC is the periodStartUTCMs of the request of the
             DecoderRun that found it, as UTCText.
             A DecodedMessage's DT is ProcessingResult::dtSeconds: its DT on StationTime, against
             the nominal start of that period (OperatingModeFigures).
             The decoding of a period in which a DecoderRun comes due (CL-007-05) is done at the
             DecodeEnd of its DecoderRun in work when no later DecoderRun of the period will be
             made, and, when its last DecoderRun is not made while none of its DecoderRuns is in
             work, at the moment that DecoderRun is due, or at the period's end when that
             DecoderRun does not come due.
             The decoding of a period in which no DecoderRun comes due is never done, and a
             period whose decoding is never done has no view.
             When the decoding of a period is done, Rx control publishes its view:
             firstSequence and nextSequence span the kept DecodedMessages of the period's
             DecoderRuns, and are both the next sequence when there is none and when the period
             is a transmit period (CL-061-04); complete is true when the period's last
             DecoderRun was made, its DecodeEnd is not cancelled and is no DecodeRefusal, and its
             audio has no gap of known length; transmitted is as CL-061-04 says.
             A view of an earlier period than the one last published is not published.
             Each view has the next id; a view whose id would pass DecodedMessageLimits::maxCount is
             not published, and the view last published stays.
             A cancelled DecodeEnd, and a DecodeRefusal, end their DecoderRun as one that is
             not cancelled does; receiving goes on.
             The DecodedMessages sent on decodedMessages before a Cancel or a DecoderRestart stay
             published.
             When Rx control stops being ready, in any state, the view last published is
             cleared. */
        require 'CL-007-05' { in :>> rxControl = rxControl; in :>> backend = backend; }
        require WstxKeptDecodedMessages::'CL-008-03' {
            in :>> rxControl = rxControl; in :>> backend = backend; }
        assume 'CL-006-02' { in :>> rxControl = rxControl; in :>> backend = backend; }
        assume WstxCapture::'CL-008-02' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        assume WstxCapture::'CL-007-11' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.1.4, 3.2.1, 3.2.2, 3.2.4";
        }
        @DiffersFromSource {
            what = "WSJT-X cuts its periods on the PCClock; Rx control cuts them on "
                + "StationTime (WstxStationClock::'CL-043-01').";
        }
        @DiffersFromSource {
            what = "WSJT-X puts the first sample it takes in a period at sample 0, appends "
                + "what arrives after it, and begins a new period when the time in the "
                + "period goes back; Rx control puts each sample at its place by the tie, "
                + "counts a missing frame as 0, and begins a period only when StationTime "
                + "reaches a later one, so that the DT of a DecodedMessage is taken against "
                + "StationTime, which the clock keeps in step with the stations heard by "
                + "their DTs (WstxStationClock::'CL-043-01').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-007-012'> 'Periods, DecodedMessage timing and period view' {
        subject rxControl : ReceiveService;
        @CaseLevel { level = 1; }
        in operatingMode : OperatingMode :> rxControl.control.operatingMode.operatingMode
            default OperatingMode::ft8 {
            doc /* The failure its ft4 run shows and that of TC-004-004 cannot: periods cut
                 at FT8's length, or the DT of a DecodedMessage against FT8's nominal start. */ }
        enum def AudioStart {
            enum epochBeforePeriod; enum epochBeforeFirstDecoderRun; enum epochAfterLastDecoderRun;
            enum laterEpochAfterFirstDecoderRun {
                doc /* Needs a DecoderRun of the period in work when the epoch begins. */ }
        }
        in audioStart : AudioStart default AudioStart::epochBeforePeriod {
            doc /* The failure its runs show and those of TC-004-004 and TC-009-004 cannot:
                 the first sample of an epoch at another place than its StationTime gives,
                 or a view of a period in which no DecoderRun came due or that an epoch ended. */
            ref varies :> rxControl.audio.epoch; }
        enum def Gap {
            enum none; enum inPeriod;
            enum acrossPeriodStart {
                doc /* Needs a gap that begins before the place of a period's last DecoderRun and
                     ends after the place of the next period's first DecoderRun, before its
                     second. */ }
        }
        in gap : Gap default Gap::none { ref varies :> rxControl.audio.samples.discontinuity; }
        enum def OperatingModeChange { enum none; enum whileDecoderRunInWork; }
        in operatingModeChange : OperatingModeChange default OperatingModeChange::none {
            doc /* The failure its run shows and that of TC-009-004 cannot: the DecoderRun in work
                 not withdrawn, or a view of the period the change ended. */
            ref varies :> rxControl.control.operatingMode; }
        enum def CaptureLoss {
            enum none;
            enum whileDecoderRunInWork {
                doc /* Needs the capture ready again before the withdrawn DecoderRun's DecodeEnd,
                     and a ProcessingResult of that DecoderRun after the loss. */ }
        }
        in captureLost : CaptureLoss default CaptureLoss::none {
            doc /* The failure its run shows and that of TC-009-004 cannot: the DecoderRun in work
                 not withdrawn, a view of the period the loss ended, or a DecodedMessage of a
                 ProcessingResult of that DecoderRun after the loss. */
            ref varies :> rxControl.audio.status; }
        enum def PeriodTimeMove { enum none; enum forward; enum back; }
        in timeMove : PeriodTimeMove default PeriodTimeMove::none {
            doc /* The failure its forward run shows and that of TC-004-004 cannot: the next
                 period not begun on StationTime, its DecodedMessages with the start of the period
                 before, or the view of the period the move cuts short missing at that
                 period's end or with complete true. */
            ref varies :> rxControl.time.time.clockCorrectionMs;
            ref variesToo :> rxControl.audio.tie; }
        enum def EarlierDecoderRun { enum ended; enum inWorkAtLaterLastDecoderRun; }
        in earlierDecoderRun : EarlierDecoderRun default EarlierDecoderRun::ended {
            doc /* The failure its run shows and those of TC-004-004 cannot: the view of the
                 period whose last DecoderRun was not made, missing at the moment that DecoderRun is
                 due, or with complete true. */
            ref varies :> rxControl.processing.ended; }
        in contextGiven : Boolean default true { ref varies :> rxControl.control.context; }
        objective { verify 'CL-007-01'; }
    }

    requirement <'CL-007-13'> 'Stations given to the clock' {
        subject rxControl : ReceiveService;
        in ref backend : WstxShack::Backend;
        doc /* Rx control MUST give the clock every station it hears, and the end and the audio
             of every period whose decoding is done (StationsHeard, PeriodDecoding).
             It sends one StationHeard for each DecodedMessage whose message names its OtherStation,
             with that callsign as StationHeard::callsign: the from of StandardFields,
             FieldDayFields and RTTYRoundupFields, and the fullCallsign of NonstandardFields when cq
             is true, each only when its CallsignField has the kind callsign; the text is the
             CallsignField's text, a /R or /P it carries included.
             No other family and no hash or token names an OtherStation.
             Its dtMs is the DecodedMessage's DT in ms, rounded to the nearest whole ms with halves
             away from zero, less the ClockCorrection that Rx control used for the first sample of
             the DecodedMessage's period: its DT on the PCClock; it is not brought into a half
             period; and snrDb is the DecodedMessage's SNR.
             It sends one PeriodDecoded, whose periodMs is the period length of the OperatingMode of
             that period (OperatingModeFigures::ft8PeriodMs or ft4PeriodMs), when the decoding of a
             period that is not a transmit period is done (CL-007-01), also when its view
             is not published, and just before it one BandAudio of that period: its samples
             from place 0 up to the last sample of the period that Rx control has taken when the
             decoding is done, none at a place of the period length in samples or beyond, each
             at its place as CL-007-01 places them and a place without a sample 0; its start on
             StationTime, the ClockCorrection Rx control used for its first sample and its period
             length.
             A period whose decoding is never done (CL-007-01), and a transmit period, get no
             BandAudio and no PeriodDecoded. */
        assume 'CL-007-01' { in :>> rxControl = rxControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-007-014'> 'Stations and period ends to the clock' {
        subject rxControl : ReceiveService;
        @CaseLevel { level = 1; }
        in operatingMode : OperatingMode :> rxControl.control.operatingMode.operatingMode
            default OperatingMode::ft8;
        enum def OtherStationField {
            enum standardFrom {
                doc /* Stands for the from of FieldDayFields and RTTYRoundupFields too, which
                     CL-007-13 takes alike. */ }
            enum nonstandardCQ;
            enum notNamed {
                doc /* Stands for another family, a NonstandardFields with cq false and a
                     CallsignField of the kind hash or token, which CL-007-13 takes alike:
                     no StationHeard. */ }
        }
        in otherStation : OtherStationField default OtherStationField::standardFrom {
            ref varies :> rxControl.processing.result.fields; }
        enum def ClockCorrectionValue {
            enum zero; enum ahead700;
            enum changedInPeriod {
                doc /* 700 at the period's first sample, 0 from a later block of it, so that
                     the period has more places than the period length in samples. */ }
        }
        in clockCorrection : ClockCorrectionValue default ClockCorrectionValue::zero {
            ref varies :> rxControl.time.time.clockCorrectionMs; }
        in transmitPeriod : Boolean :> rxControl.control.onAir.onAir default false;
        enum def PeriodEnd {
            enum decodingDone;
            enum viewNotPublished {
                doc /* Needs the period's last DecoderRun in work until the next period's last
                     DecoderRun is due, so that the next period's view is published first:
                     BandAudio and PeriodDecoded all the same. */ }
            enum decodingNeverDone {
                doc /* Stands for a period that an epoch, a change of the OperatingMode or the
                     loss of readiness ends too, which CL-007-13 takes alike: no BandAudio and
                     no PeriodDecoded. Needs an epoch that begins after the place of a period's
                     last DecoderRun. */ }
        }
        in periodEnd : PeriodEnd default PeriodEnd::decodingDone {
            ref varies :> rxControl.audio.epoch; ref variesToo :> rxControl.processing.ended; }
        objective { verify 'CL-007-13'; }
    }

    requirement <'CL-007-05'> 'DecoderRun schedule' {
        subject rxControl : ReceiveService;
        in ref backend : WstxShack::Backend;
        doc /* Rx control MUST make the DecoderRuns of each period at the places at which WSJT-X
             runs its decoder, make no DecoderRun while another is in work, and restart the
             decoder when a DecoderRun shows no progress, so that the operator or AutoOperation can
             decide from the DecodedMessages of a period whom to call before the next period starts
             (DecoderRunSchedule).
             An FT8 period has three DecoderRuns (FT8DecoderRun): the DecoderRun first at
             ft8FirstFrames, the DecoderRun second at ft8SecondFrames and the DecoderRun final
             at ft8FinalFrames; an FT4 period has one, at
             WstxModeProcessing::OperatingModeFigures::ft4DecodeSamples.
             The places count samples from the period start that CL-007-01 finds on
             StationTime; Rx control reads StationTime only as CL-007-01 says.
             The last DecoderRun of a period is its DecoderRun final in FT8 and its one
             DecoderRun in FT4.
             A place of a period is reached only when it lies after the period's first
             sample: with the first block that brings a sample whose place is at least the
             place less one; a DecoderRun comes due when its place is reached.
             A DecoderRun whose place is not reached before a later period begins does not come
             due.
             No DecoderRun comes due in a period of an epoch whose start equals that of a
             period of an earlier epoch in which a DecoderRun was made.
             A DecoderRun is in work from its ProcessingRequest to its DecodeEnd, also after
             Rx control has sent it a Cancel or a DecoderRestart.
             A DecoderRun that is due while another DecoderRun is in work is not made, and is not
             made later; a DecoderRun refused with the reason busy (DecodeRefusal) counts as
             not made;
             LiveReceiveValues::lastOverrun names it.
             While the DecoderRun first of a period is in work, Rx control sends a DecoderRunLimit
             when StationTime reaches the period start plus ft8FirstLimitMs; while its
             DecoderRun second is in work, when it reaches the period start plus
             ft8SecondLimitMs.
             StationTime at a moment is the PCClock then plus the ClockCorrection of the
             StationTime that Rx control read last.
             A DecoderRun shows progress when it is made and with each of its ProcessingResults.
             When the DecoderRun in work has shown no progress for its stall time, also after a
             Cancel, Rx control withdraws it and restarts the decoder (DecoderRestart), and
             lastOverrun names it.
             The stall time, counted on the MonotonicClock, is firstStallMs until a
             DecoderRun has gone to its end (a DecodeEnd that is not cancelled and is no
             DecodeRefusal) since station start or since the last DecoderRestart, and then
             ft8StallMs for FT8 and ft4StallMs for FT4.
             A restart loses the later ProcessingResults of the DecoderRun in work and what the
             decoder keeps, the table of hashed callsigns aside (WstxDecode::'CL-007-03',
             WstxMessagePayload::'CL-024-01').
             No time is promised for a DecoderRun; the DecoderRuns of every period are made by these
             rules however long the DecoderRuns before took.
             The ProcessingResults and the DecodeEnd of a DecoderRun are those that name its
             ProcessingRequest. */
        require WstxDecode::'CL-007-03' { in :>> operatingModes = backend.operatingModes; }
        assume WstxCapture::'CL-008-02' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.2.2, 3.2.3, 3.2.4, 3.5.13";
        }
        @DiffersFromSource {
            what = "WSJT-X's restart of its decoder process also loses the table of hashed "
                + "callsigns; the decoder keeps it, one table for each StationRun "
                + "(WstxMessagePayload::'CL-024-01').";
        }
        @DiffersFromSource {
            what = "WSJT-X's decoder reads the time limits of its DecoderRuns first and second "
                + "on the PCClock; Rx control sends them on StationTime "
                + "(WstxStationClock::'CL-043-01').";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def DecoderRunSchedule {
        doc /* The places of the DecoderRuns in a period, in samples of the
             receive stream from the period start; the time limits of the FT8 DecoderRuns
             first and second, in StationTime from the period start; and the stall times of a
             DecoderRun. The receive stream and the decoder both take 12 kHz
             (WstxCapture::CaptureStream::rateHz, ProcessingRequest::samples). */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.2.2, 3.2.3, 3.5.13";
        }
        attribute ft8FirstFrames : Integer = 141696 { doc /* WSJT-X's step 41. */ }
        attribute ft8SecondFrames : Integer = 162432 { doc /* WSJT-X's step 47. */ }
        attribute ft8FinalFrames : Integer = 172800 { doc /* WSJT-X's step 50. */ }
        attribute ft8FirstLimitMs : Integer = 13400 {
            doc /* The time limit of the DecoderRun first. */ }
        attribute ft8SecondLimitMs : Integer = 14300 {
            doc /* The time limit of the DecoderRun second. */ }
        attribute firstStallMs : Integer = 300000 {
            doc /* The stall time until a DecoderRun has gone to its end since station start or
                 since the last DecoderRestart (CL-007-05). */ }
        attribute ft8StallMs : Integer = 10000;
        attribute ft4StallMs : Integer = 6000;
        assert constraint ordered {
            ft8FirstFrames < ft8SecondFrames and ft8SecondFrames < ft8FinalFrames
                and ft8FirstLimitMs < ft8SecondLimitMs
        }
    }

    verification <'TC-004-004'> 'The DecoderRuns of a period on StationTime' {
        subject rxControl : ReceiveService;
        @CaseLevel { level = 1; }
        in operatingMode : OperatingMode :> rxControl.control.operatingMode.operatingMode
            default OperatingMode::ft8 {
            doc /* ft4 needs its DecoderRun to stall after a DecoderRun has gone to its end
                 (Stall::afterDecoderRunEnded), for ft4StallMs. */ }
        enum def DecoderRunEnd {
            enum endsBeforeLimit;
            enum afterLimit {
                doc /* Needs a ClockCorrection other than 0, so that the limit on StationTime
                     and the one on the PCClock differ. */ }
            enum afterNextPlace;
        }
        in decoderRunEnd : DecoderRunEnd default DecoderRunEnd::endsBeforeLimit {
            ref varies :> rxControl.processing.ended; }
        enum def Stall {
            enum none; enum afterDecoderRunEnded;
            enum beforeAnyDecoderRunEnded {
                doc /* Stands for a stall after a DecoderRestart too, which CL-007-05 takes
                     alike: the stall time is firstStallMs. */ }
            enum afterCancel {
                doc /* Needs a DecoderRun that has gone to its end, then a DecoderRun withdrawn
                     by the loss of the capture that stalls before its DecodeEnd. */ }
        }
        in stall : Stall default Stall::none {
            ref varies :> rxControl.processing.result;
            ref variesToo :> rxControl.processing.ended; }
        enum def TimeMove { enum none; enum forward; }
        in timeMove : TimeMove default TimeMove::none {
            ref varies :> rxControl.time.time.clockCorrectionMs;
            ref variesToo :> rxControl.audio.tie; }
        enum def PeriodJoin {
            enum fromPeriodStart; enum afterFirstPlace;
            enum laterEpochAfterDecoderRunMade {
                doc /* Needs a DecoderRun of the period made before a new epoch begins in that
                     period: no DecoderRun of the new epoch's period with that start comes
                     due. */ }
        }
        in periodJoin : PeriodJoin default PeriodJoin::fromPeriodStart {
            ref varies :> rxControl.audio.epoch; }
        objective { verify 'CL-007-05'; }
    }

    requirement <'CL-007-14'> 'Warning when decoding falls behind' {
        subject rxControl : ReceiveService;
        in ref backend : WstxShack::Backend;
        doc /* Rx control MUST mark, in the view of each period, whether its DecodedMessages came
             too late to act on in the next period (PeriodSpan::decodedLate), so that the
             station can warn the operator ("Decoding fell behind") from a view so marked until
             the view of the next period decoded in time.
             A period is decoded too late when its DecodedMessages are cut short - its last
             DecoderRun is not made because another DecoderRun is in work, or a DecoderRun of it
             is withdrawn for lack of progress (CL-007-05) - or when its decoding is done
             (CL-007-01) after the start window of the next period has closed
             (WstxTransmitControl::StartWindow::latestStartPct of that period), on StationTime
             as CL-007-05 reads it at that moment. Every other period is decoded in time.
             The view of a transmit period (CL-061-04) has decodedLate false and ends no
             warning; a period without a view changes nothing of it. */
        assume 'CL-007-01' { in :>> rxControl = rxControl; in :>> backend = backend; }
        assume 'CL-007-05' { in :>> rxControl = rxControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-007-017'> 'A period decoded too late' {
        subject rxControl : ReceiveService;
        @CaseLevel { level = 1; }
        enum def LateCause {
            enum inTime;
            enum lastDecoderRunNotMade {
                doc /* Needs a DecoderRun in work when the period's last DecoderRun is due. */ }
            enum withdrawn { doc /* Needs a DecoderRun of the period that stalls. */ }
            enum doneAfterStartWindow {
                doc /* Needs the DecodeEnd of the period's last DecoderRun after the next
                     period's start window has closed. */ }
            enum transmitPeriod {
                doc /* Needs a transmit period after a period decoded too late: decodedLate
                     false. */ }
        }
        in cause : LateCause default LateCause::inTime {
            ref varies :> rxControl.processing.ended; ref variesToo :> rxControl.processing.result;
            ref variesAlso :> rxControl.control.onAir; ref variesAsWell :> rxControl.time; }
        objective { verify 'CL-007-14'; }
    }

    requirement <'CL-061-04'> 'Transmit periods not decoded' {
        subject rxControl : ReceiveService;
        in ref backend : WstxShack::Backend;
        doc /* Rx control MUST decode nothing and measure no receive level in a period the
             station transmitted in, and mark the view and the spectrum rows of that
             period as transmitted (TransmitPeriods, RxLevel).
             A period is a transmit period when it contains the utcMs of a StationTime that
             Rx control reads (CL-007-01) while the last OnAir the supervisor gave it has onAir
             true, and when OnAir::lastPeriodStartMs names it; Rx control remembers the latest
             keptPeriods of them.
             Before the first OnAir, Rx control takes the station as not on the air, with no
             lastPeriodStartMs.
             A DecoderRun and a row are judged by the OnAir items the supervisor gave before the
             DecoderRun is due or the row is finished; what was published before stays as it
             is.
             No DecoderRun of a transmit period is made.
             A DecoderRun in work when its period becomes a transmit period goes on, and the
             later DecoderRuns of that period are not made.
             The view of a period that is a transmit period when its decoding is done
             (CL-007-01) has transmitted true and no DecodedMessage; the DecodedMessages of its
             DecoderRuns made before stay published.
             A SpectrumRow and a DetailedSpectrumRow have tx true when their middle
             lies in a transmit period, and when they are finished while the station is
             on the air.
             The receive stream runs on through a transmit period, and no epoch begins.
             The receive level is absent while the station is on the air, and for the
             rest of a transmit period; the samples of that time do not enter a later
             value. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.2.2"; }
        @DiffersFromSource {
            what = "WSJT-X stops its audio input while it transmits, draws no waterfall row "
                + "and shows the level 0, and after the transmission draws rows and shows the "
                + "level again for the rest of the period; Rx control keeps the stream through "
                + "the transmit period, since it runs while the station runs "
                + "(WstxBackendReceive::'CL-003-11'), and marks the rows of the whole period "
                + "and gives no level until the period ends, since it measures nothing in a "
                + "period the station transmits in (CL-061-04).";
        }
        @DiffersFromSource {
            what = "After a transmission that ends no later than 3.192 s into an FT8 period "
                + "or 1.452 s into an FT4 period, WSJT-X makes the DecoderRuns it then reaches, on "
                + "audio whose sample 0 is the restart; Rx control makes no DecoderRun of a "
                + "transmit period, since the station decodes only the periods it does not "
                + "transmit in (WstxBackendReceive::'CL-003-11').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def TransmitPeriods {
        doc /* The memory of the transmit periods. */
        attribute keptPeriods : Integer = 16;
    }

    verification <'TC-061-005'> 'Rx control in a transmit period' {
        subject rxControl : ReceiveService;
        @CaseLevel { level = 1; }
        enum def TxMark {
            enum none; enum onAirWholePeriod;
            enum onAirAfterFirstDecoderRun {
                doc /* Needs the period's first DecoderRun in work when onAir becomes true. */ }
            enum lastPeriodOnly;
        }
        in txMark : TxMark default TxMark::none {
            ref varies :> rxControl.control.onAir.onAir;
            ref variesToo :> rxControl.control.onAir.lastPeriodStartMs; }
        objective { verify 'CL-061-04'; }
    }
}
