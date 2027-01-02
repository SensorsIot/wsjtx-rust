package WsjtRustTransmit {
    doc /* An OwnStation's transmit. */
    private import ScalarValues::Boolean;
    private import ScalarValues::Integer;
    private import ScalarValues::Real;
    private import SequenceFunctions::isEmpty;
    private import ISQ::FrequencyValue;
    private import WstxMarks::*;
    private import WsjtRustReceive::HashedCallsignsPort;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustQSO::MessageToSendPort;
    private import WsjtRustShackTime::TxBeginPort;
    private import WsjtRustBandPicture::Message;

    part def Transmit {
        @ImplementedIn {
            module = "crates/transmit/src/lib.rs; crates/transmit/src/limits.rs; "
                + "crates/transmit/src/part.rs; crates/transmit/src/period.rs; "
                + "crates/transmit/src/port.rs; crates/transmit/src/seams.rs";
        }
        port messageToSendPort : ~MessageToSendPort;
        port hashedCallsignsPort : ~HashedCallsignsPort;
        port txBeginPort : ~TxBeginPort;
        port transmitterSlicePort : TransmitterSlicePort;
        port transmissionAudioPort : TransmissionAudioPort;
        port waterfallTxOffsetPort : TxOffsetPort;
        port autoTxOffsetPort : TxOffsetPort;
        port tunePort : TunePort;
        port sentMessagePort : SentMessagePort;
        port journalPort : TransmitJournalPort {
            @BuildStatus { build = BuildProgress::built; }
        }

        attribute operatingMode : OperatingMode;
        attribute transmitAllowed : Boolean;
        attribute autoOn : Boolean;
        attribute qsoActive : Boolean;
        attribute txOffset : FrequencyValue;
        attribute onAir : Boolean {
            doc /* The transmitter twin's approval holds, even while the key is unconfirmed. */
        }
        attribute refusal : TransmissionRefusal[0..1] {
            doc /* Last local refusal, including notApproved before audio starts.
                   Cleared when a waveform or tone starts playing. */
        }
        attribute transmitterRefusal : TransmitterRefusal[0..1] {
            doc /* The twin's last reason, cleared at the next approval. */
        }
        attribute tuneOn : Boolean {
            doc /* Includes the wait for permission and the TuneCheck. */
        }
        attribute tuneRemainingSeconds : Integer {
            doc /* Seconds left rounded up, zero until the tone plays and after it ends. */
        }
        attribute periodGonePct : Integer {
            doc /* Whole percent of the current period elapsed, rounded down. */
        }
        attribute transmitterNeed : TransmitterNeed[0..1] {
            doc /* The transmitter twin uses this need to allocate the transmitter even
                   between transmissions ('CL-009-17'). */
        }
        assert constraint transmitterNeedGiven {
            transmitterNeed == (if messageToSendPort.endPending ? TransmitterNeed::forQSO
                else if isEmpty(messageToSendPort.messageToSend) ? null
                else if isEmpty(messageToSendPort.otherCallsign) ? TransmitterNeed::forCQ
                else TransmitterNeed::forQSO)
        }
        bind transmitterSlicePort.transmitterNeed = transmitterNeed;
        bind messageToSendPort.txOffset = txOffset;
        bind waterfallTxOffsetPort.txOffset = txOffset;
        bind autoTxOffsetPort.txOffset = txOffset;
        bind tunePort.tuneOn = tuneOn;
        bind tunePort.tuneRemainingSeconds = tuneRemainingSeconds;
        bind tunePort.refusal = refusal;
        bind tunePort.transmitterRefusal = transmitterRefusal;
        bind tunePort.periodGonePct = periodGonePct;

        attribute latestStartPct : Integer = 75 {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: TxStartPolicy.hpp "
                    + "(TxStartLatestPeriodFraction)";
            }
        }
        attribute txOffsetRange : TxOffsetRange;
    }

    item def SetTxOffset {
        doc /* A request to transmit for a new Tx offset, with the frequency asked for. */
        attribute frequency : FrequencyValue;
    }

    port def SentMessagePort {
        doc /* Written from transmit's side: each Message as it goes on the air goes out. Rx
               Frequency uses the conjugate. */
        out item sentMessage : Message;
    }

    port def TransmitJournalPort {
        doc /* Written from transmit's side: the start and the end of each transmission and each
               tune, and each Message as it goes on the air, go out, for the journal ('CL-111-12').
               The shack uses the conjugate. */
        @BuildStatus { build = BuildProgress::built; }
        out item transmitStarted : TransmitStarted;
        out item sentMessage : Message;
        out item transmitEnded : TransmitEnded;
    }

    item def TransmitStarted {
        doc /* Approval for a message, Tune or LevelFinding, before audio starts. */
        @BuildStatus { build = BuildProgress::built; }
        attribute transmitterUse : TransmitterUse;
    }

    item def TransmitEnded {
        doc /* A transmission due or a tune asked for has ended, whether it started or not, and
               how. */
        @BuildStatus { build = BuildProgress::built; }
        attribute transmitterUse : TransmitterUse;
        attribute endCause : TransmitEndCause;
        attribute refusal : TransmissionRefusal[0..1] {
            doc /* Transmit's own reason, present with refused alone, where transmit refused. */
        }
        attribute transmitterRefusal : TransmitterRefusal[0..1] {
            doc /* The transmitter twin's reason, present with refused alone, where that twin
                   refused. */
        }
    }

    enum def TransmitEndCause {
        doc /* Why the attempt ended, even if no audio started. */
        @BuildStatus { build = BuildProgress::built; }
        enum ranToEnd;
        enum switchedOff;
        enum halted;
        enum refused;
        enum timeLimit;
        enum tooLate;
        enum messageGone {
            doc /* The message disappeared or the OperatingMode or own parity changed
                   before the waveform was given. */
        }
        enum sliceNotLive;
    }

    port def TxOffsetPort {
        doc /* Written from transmit's side: the Tx offset goes out, a request for a new one comes
               in. The waterfall and Auto use the conjugate. */
        out attribute txOffset : FrequencyValue;
        in item setTxOffset : SetTxOffset;
    }

    port def TransmitterSlicePort {
        doc /* Written from transmit's side: what the OwnStation needs the transmitter for, the
               request for it and its release go out; the approval, the shift and a refusal come in. The
               transmitter twin uses the conjugate, one port for each OwnStation. */
        out attribute transmitterNeed : TransmitterNeed[0..1];
        out item requestTransmitter : RequestTransmitter;
        out item releaseTransmitter : ReleaseTransmitter;
        in attribute approved : Boolean;
        in attribute shiftHz : Integer {
            doc /* Shift to subtract from the Tx offset, zero without split. */
        }
        in item transmitterRefused : TransmitterRefused;
    }

    enum def TransmitterNeed {
        doc /* What an OwnStation needs the transmitter for ('CL-009-17'), by
               Transmit::transmitterNeedGiven. */
        enum forCQ;
        enum forQSO;
    }

    item def RequestTransmitter {
        doc /* An OwnStation's request for the transmitter, with the Tx offset and what it is for. */
        attribute txOffset : FrequencyValue;
        attribute transmitterUse : TransmitterUse;
    }

    item def ReleaseTransmitter {
        doc /* The OwnStation gives the transmitter back or cancels a pending request. */
        attribute atHalt : Boolean {
            doc /* Transmit gives it at a halt ('CL-009-16'). */
        }
    }

    item def TransmitterRefused {
        doc /* The transmitter twin's refusal of a request, or its approval taken back, with the
               reason. */
        attribute reason : TransmitterRefusal;
    }

    enum def TransmitterUse {
        doc /* What an OwnStation asks the transmitter for. */
        enum forMessage;
        enum forTune;
        enum forLevelFinding;
    }

    enum def TransmitterRefusal {
        doc /* Why the transmitter twin refuses the transmitter or takes it back. */
        enum otherStationTransmits;
        enum radioNotReady;
        enum swrFaultLasts;
        enum notAutomatic;
        enum bandUnknown;
        enum findingEnded;
    }

    port def TransmissionAudioPort {
        doc /* Written from transmit's side: a waveform, a tone and the halt of the audio go out;
               the start and the end of the audio come in. The transmitter twin uses the conjugate,
               one port for each OwnStation. */
        out item waveform : Waveform;
        out item tone : Tone;
        out item haltAudio : HaltAudio;
        in item audioStarted : AudioStarted;
        in item audioEnded : AudioEnded;
    }

    item def Waveform {
        doc /* The samples of a transmission, mono at 48 kHz, amplitude 1, with skipSamples
               naming the first sample still due, counting from zero. */
        attribute samples : Real[1..*];
        attribute skipSamples : Integer;
    }

    item def Tone {
        doc /* The unmodulated tone at the requested offset less the approved shift. */
        attribute playedFrequency : FrequencyValue;
    }

    item def HaltAudio {
        doc /* The halt of a waveform or a tone that plays. */
    }

    item def AudioStarted {
        doc /* The transmitter twin begins writing signal frames ('CL-009-06'). */
    }

    item def AudioEnded {
        doc /* The output has played the last sample of the waveform, and it has left the radio
               ('CL-009-15'). */
    }

    port def TunePort {
        doc /* Written from transmit's side: a SetTune and a FindLevel come in; whether a tune is
               on, the seconds left, the refusals and the part of the period gone by go out. The
               controls use the conjugate. */
        in item setTune : SetTune;
        in item findLevel : FindLevel;
        out attribute tuneOn : Boolean;
        out attribute tuneRemainingSeconds : Integer;
        out attribute refusal : TransmissionRefusal[0..1];
        out attribute transmitterRefusal : TransmitterRefusal[0..1];
        out attribute periodGonePct : Integer;
    }

    item def SetTune {
        doc /* The Tune toggle: the Tune tone on or off, with the offset of the tone when one is
               named. */
        attribute enabled : Boolean;
        attribute txOffset : FrequencyValue[0..1];
    }

    item def FindLevel {
        doc /* The request to find the AudioDrive of the OwnStation's band with the Tune tone. */
    }

    enum def TransmissionRefusal {
        enum autoOn;
        enum qsoActive;
        enum busy;
        enum shackTimeNotSynchronized;
        enum packRefused;
        enum frequencyOutOfRange;
        enum notApproved;
    }

    attribute def TxOffsetRange {
        doc /* A request outside this inclusive range leaves the Tx offset unchanged. */
        @DiffersFromSource {
            what = "WSJT-X's Tx frequency field (TxFreqSpinBox of widgets/mainwindow.ui) takes "
                + "200 to 5000 Hz; the Tx offset takes only minimumHz to maximumHz, so that "
                + "an OtherStation receives what is sent ('CL-010-52').";
        }
        @BuildStatus { build = BuildProgress::built; }
        attribute minimumHz : Integer = 210;
        attribute maximumHz : Integer = 3450;
    }
}
