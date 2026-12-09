package WstxCapture {
    private import ScalarValues::*;
    private import WstxTerms::Limits;
    private import WstxAudioPart::AudioCapture;
    private import WstxAudioStreams::NativeRate;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::DesignGoal;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-008-02'> 'The receive stream' {
        subject capture : AudioCapture;
        in ref backend : WstxShack::Backend;
        doc /* While it runs (WstxInputAudioEndpoint::'CL-008-08'), the capture MUST give Rx control
             the audio of the radio connection as one mono stream at one rate in which every
             loss that the connection reports or the capture meets is marked, and no sample
             is made up but the zeros of the frames that the connection gives as silent
             (CaptureStream).
             The packets are those of the epoch's connection: those the audio adapter
             passes from the opened input AudioEndpoint (WstxAudioAdapter::'CL-008-14'), or
             those the adapter of a radio's native connection gives
             (WstxFlexSession::'CL-013-06').
             The stream is channel 0 of the packets at rateHz, whatever the connection and
             its rate.
             The stream does not depend on how the connection cuts its frames into
             packets.
             The first packet the capture takes after it starts running starts an epoch:
             with EpochReason::captureStart, or with captureLoss and its CaptureDisturbance
             when that packet is also a loss of unknown length (below: a loss the capture met
             before it, or no arrival time); the loss is counted either way.
             The capture gives the start of every epoch as an EpochProposal, and the
             samples of an epoch as SampleBlocks once Rx control has taken the epoch up
             (EpochAccepted).
             The capture ties every epoch it starts to the PCClock (CL-007-11): the
             CaptureTie of that epoch comes before its first SampleBlock.
             A SampleBlock has at most blockSamplesMax samples.
             No SampleBlock is given while the capture does not run.
             A ReadMarks is answered at once by the CaptureMarks that carries it; its span
             is of the epoch Rx control has taken up last.
             An EpochAccepted that does not name the proposal that is pending (made and not
             yet taken up, while the capture runs) is dropped and changes nothing; no item
             answers it.
             A gap of known length (NativePacket::firstFrame) leaves the frames of the gap
             out and counts on; the block after it is marked.
             The frames of a packet marked silent (NativePacket::silent) stand in the stream
             as zeros, in their place, as the connection gives them: no mark on the block
             tells them, and the marks of their span count them
             (CaptureMarks::zeroFilledFrames).
             A loss of unknown length ends the epoch and starts a new one, which names
             what caused it; samples of the old epoch that Rx control has not taken are
             discarded. Such a loss is: a packet the capture could not take, a packet
             without an arrival time, a packet that steps back, a jump of the PCClock,
             a packet flagged as a discontinuity whose arrival time does not continue
             the packet before it, and a packet after a dropped buffer
             (NativePacket::dropBefore).
             When a packet meets more than one of these, the epoch names the first in this
             order, and the order counts: a loss the capture met before the packet (a packet
             it could not take, a dropped buffer, a jump of the PCClock: the first of them
             it met), a packet without an arrival time, a packet that steps back, a flagged
             packet that does not continue in time. The last two cannot both apply: the flag
             counts only at the place expected. Every other two neighbouring checks can both
             apply, and the first decides.
             A flagged packet that continues the packet before it in place and in time
             stays in the stream without a mark on the block; its frames are counted
             (CaptureMarks).
             Every CaptureDisturbance is counted for the diagnosis of the capture. */
        require 'CL-007-11' { in :>> capture = capture; in :>> backend = backend; }
        assume WstxAudioAdapter::'CL-008-14' { in :>> adapter = backend.audioAdapter; }
        assume WstxFlexSession::'CL-013-06' { in :>> adapter = backend.flexAdapter; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def CaptureStream :> Limits {
        doc /* The rate and the limits of the receive stream. */
        attribute rateHz : Integer = 12000 { doc /* The rate of the receive stream. */ }
        attribute passbandHighHz : Integer = 3500 {
            doc /* Up to this frequency the conversion changes the level by at most
                 passbandRippleDb. */ }
        attribute passbandRippleDb : Real = 0.1;
        attribute stopbandLowHz : Integer = 5500 {
            doc /* From this frequency upward the conversion lowers the level by at least
                 stopbandDb. */ }
        attribute stopbandDb : Integer = 60;
        attribute queueMs : Integer = 500 {
            doc /* The capture holds up to this much audio that Rx control has not taken; a
                 packet beyond it is a loss (CaptureDisturbance::queueFull). */ }
        attribute glitchToleranceMs : Integer = 2 {
            doc /* A flagged packet continues the packet before it in time when its
                 arrival time is within this of the time expected. */ }
        attribute blockSamplesMax : Integer = 240 {
            doc /* A SampleBlock has at most this many samples (20 ms of the stream). */ }
    }

    verification <'TC-002-001'> 'The receive stream from packets' {
        subject capture : AudioCapture;
        @CaseLevel { level = 1; }
        enum def StreamDisturbance {
            enum none; enum knownGap; enum silentPacket; enum flaggedContinuing;
        }
        in disturbance : StreamDisturbance default StreamDisturbance::none {
            ref varies :> capture.soundDevice.packet; }
        objective { verify 'CL-008-02'; }
    }

    requirement <'CL-008-19'> 'The receive stream true to the packets' {
        subject capture : AudioCapture;
        doc /* The capture's conversion SHOULD change the level of the receive stream by at
             most passbandRippleDb up to passbandHighHz, lower it by at least stopbandDb from
             stopbandLowHz upward, and put each sample at its place in the packets to within
             one frame of the stream (CaptureStream). */
        @DesignGoal;
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-002-004'> 'The conversion of the receive stream' {
        subject capture : AudioCapture;
        @CaseLevel { level = 1; }
        in rate : NativeRate default NativeRate::hz48000 {
            ref varies :> capture.soundDevice.captureOpened.format.rate; }
        objective { verify 'CL-008-19'; }
    }

    requirement <'CL-007-11'> 'The stream tied to the PCClock' {
        subject capture : AudioCapture;
        in ref backend : WstxShack::Backend;
        doc /* For each epoch of the receive stream (CL-008-02), the capture MUST tie its
             frame count to the PCClock, follow the drift of the capture clock against it,
             and warn while that drift is high (CaptureClock).
             The first frame of an epoch stands at the arrival time of its first packet on
             the PCClock, read within bracketMaxMs around a reading of the monotonic
             clock.
             When that packet has no arrival time, the first frame stands at the PCClock
             as the capture reads it when it takes the packet. A reading of the PCClock
             that cannot be done within bracketMaxMs fails; the capture then takes the
             PCClock from its last reading that did not fail, carried on by the monotonic
             clock; with no such reading in the StationRun it takes the reading that failed.
             EpochTie::uncertaintyNs says how closely the reading it took was done.
             The capture gives Rx control the tie of every epoch, and every move of it, as a
             CaptureTie.
             The arrival times are those of the epoch's packets as the adapter of its
             connection gives them (WstxAudioAdapter::'CL-008-14',
             WstxFlexSession::'CL-013-06').
             Every packet with an arrival time gives the distance of the capture clock
             from the tie; when the distance has moved by more than reanchorMs since the
             tie was last set, the tie is moved by that distance.
             The rate of the drift is known after rateKnownSeconds of the stream of an
             epoch; each epoch measures it anew.
             CaptureWarning::driftHigh applies while the known rate of the drift is beyond
             driftWarnPpm; without an epoch, and while the capture does not run, no
             warning applies.
             The tie is on the PCClock; Rx control forms StationTime from it
             (WstxLiveReceive::'CL-007-01'). */
        assume WstxAudioAdapter::'CL-008-14' { in :>> adapter = backend.audioAdapter; }
        assume WstxFlexSession::'CL-013-06' { in :>> adapter = backend.flexAdapter; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def CaptureClock :> Limits {
        doc /* The limits of the tie of the receive stream to the PCClock. */
        attribute bracketMaxMs : Integer = 2;
        attribute clockJumpMs : Integer = 20 {
            doc /* A jump of the PCClock against the MonotonicClock beyond this ends
                 the epoch (CaptureDisturbance::clockStep). */ }
        attribute reanchorMs : Integer = 50 {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute rateKnownSeconds : Integer = 60 {
            doc /* The rate of the drift is known after this much of an epoch's stream. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute driftWarnPpm : Integer = 1000 {
            doc /* The bound of the drift of the capture clock: the rate is beyond it either
                 way, faster or slower. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }

    verification <'TC-007-011'> 'The tie of the stream to the PCClock' {
        subject capture : AudioCapture;
        @CaseLevel { level = 1; }
        enum def CaptureDrift {
            enum steady;
            enum moving { doc /* The distance moves by more than reanchorMs. */ }
            enum high {
                doc /* The rate is beyond driftWarnPpm; its run needs rateKnownSeconds of the
                     stream of one epoch. */ }
        }
        in firstArrival : Boolean default true {
            ref varies :> capture.soundDevice.packet.arrivalTime; }
        in drift : CaptureDrift default CaptureDrift::steady {
            ref varies :> capture.soundDevice.packet.arrivalTime; }
        objective { verify 'CL-007-11'; }
    }
}
