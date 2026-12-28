package WsjtRustTransmit {
    doc /* A station's transmit. */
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
            @BuildStatus { build = BuildProgress::planned; }
        }

        attribute operatingMode : OperatingMode;
        attribute transmitAllowed : Boolean;
        attribute autoOn : Boolean;
        attribute qsoActive : Boolean {
            doc /* The station's QSO is active, as APrioriContext::qsoActive says. The QSO owns it;
                   transmit is bound to it. */
        }

        attribute txOffset : FrequencyValue {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: widgets/mainwindow_settings.cpp, "
                    + "TxFreq saved with the settings and 1500 at the first start";
            }
        }
        attribute onAir : Boolean;
        attribute refusal : TransmissionRefusal[0..1] {
            doc /* Why the last transmission due did not start or the last Tune was not taken;
                   absent from the next start of a transmission or a tone. Transmit owns it. */
        }
        attribute transmitterRefusal : TransmitterRefusal[0..1] {
            doc /* The reason of the transmitter twin's last refusal of this station; absent from
                   its next approval. Transmit owns it. */
        }
        attribute tuneOn : Boolean {
            doc /* A tune is under way: transmit's life is tuning. Transmit owns it; the controls
                   read it, and it takes the station's life to transmit. */
        }
        attribute tuneRemainingSeconds : Integer {
            doc /* What is left of the running Tune tone before its limit, in seconds rounded up; 0
                   without one. Transmit owns it. */
        }
        attribute periodGonePct : Integer {
            doc /* The part of the current period gone by, in whole percent ('CL-009-02').
                   Transmit owns it. */
        }
        attribute transmitterNeed : TransmitterNeed[0..1] {
            doc /* What the station needs the transmitter for, also between its transmissions;
                   absent while it has no message to send. Transmit owns it. */
        }
        assert constraint transmitterNeedGiven {
            transmitterNeed == (if isEmpty(messageToSendPort.messageToSend) ? null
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
        attribute startWindow : StartWindow;
        attribute txOffsetRange : TxOffsetRange;
        attribute releaseLimits : ReleaseLimits;
        attribute tuneTone : TuneTone;
        attribute encodeReference : EncodeReference;
        attribute waveformMatch : WaveformMatch;

        exhibit state life {
            entry; then idle;
            state idle;
            state awaitingPeriod;
            state asking;
            state sending;
            state tuning;
        }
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
        @BuildStatus { build = BuildProgress::planned; }
        out item transmitStarted : TransmitStarted;
        out item sentMessage : Message;
        out item transmitEnded : TransmitEnded;
    }

    item def TransmitStarted {
        doc /* The transmitter twin has approved the transmitter for a transmission or a tune, and
               keys the radio. */
        @BuildStatus { build = BuildProgress::planned; }
        attribute transmitterUse : TransmitterUse;
    }

    item def TransmitEnded {
        doc /* A transmission due or a tune asked for has ended, whether it started or not, and
               how. */
        @BuildStatus { build = BuildProgress::planned; }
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
        doc /* What ended a transmission ('CL-009-03') or a tune ('CL-111-06'). */
        @BuildStatus { build = BuildProgress::planned; }
        enum ranToEnd {
            doc /* Of a transmission alone. */
        }
        enum switchedOff {
            doc /* Of a tune alone: the operator switched it off. */
        }
        enum halted;
        enum refused {
            doc /* By transmit or by the transmitter twin, before the start or while it runs. */
        }
        enum timeLimit {
            doc /* The release deadline of a transmission, or the limit of the tone. */
        }
        enum tooLate {
            doc /* The approval came too late for a start in the period ('CL-009-02'). */
        }
        enum messageGone {
            doc /* Before the audio was given, the message was taken away, or its period was no own
                   one after a change ('CL-009-03'). */
        }
        enum sliceNotLive {
            doc /* Of a tune alone, which is not taken then ('CL-111-06'). */
        }
    }

    port def TxOffsetPort {
        doc /* Written from transmit's side: the Tx offset goes out, a request for a new one comes
               in. The waterfall and Auto use the conjugate. */
        out attribute txOffset : FrequencyValue;
        in item setTxOffset : SetTxOffset;
    }

    port def TransmitterSlicePort {
        doc /* Written from transmit's side: what the station needs the transmitter for, the request
               for it and its release go out; the approval, the shift and a refusal come in. The
               transmitter twin uses the conjugate, one port for each station. */
        out attribute transmitterNeed : TransmitterNeed[0..1];
        out item requestTransmitter : RequestTransmitter {
            doc /* Transmit asks for the transmitter. */
        }
        out item releaseTransmitter : ReleaseTransmitter {
            doc /* Transmit gives the transmitter back. */
        }
        in attribute approved : Boolean {
            doc /* The transmitter twin has approved this station's request and has not taken the
                   approval back: the keeper's yes, not the radio's confirmation of the key. The
                   transmitter twin owns it. */
        }
        in attribute shiftHz : Integer {
            doc /* The shift of the radio's transmit frequency for the approved request, 0 without
                   split. The transmitter twin owns it. */
        }
        in item transmitterRefused : TransmitterRefused {
            doc /* The transmitter twin refuses a request or takes its approval back. */
        }
    }

    enum def TransmitterNeed {
        doc /* What a station with a message to send needs the transmitter for ('CL-009-17'). */
        enum forCQ;
        enum forQSO;
    }

    item def RequestTransmitter {
        doc /* A station's request for the transmitter, with the Tx offset and what it is for. */
        attribute txOffset : FrequencyValue;
        attribute transmitterUse : TransmitterUse;
    }

    item def ReleaseTransmitter {
        doc /* A station gives the transmitter back; the transmitter twin releases the radio. */
        attribute atHalt : Boolean {
            doc /* Transmit gives it at a halt ('CL-009-16'). */
        }
    }

    item def TransmitterRefused {
        doc /* The transmitter twin's refusal of a request, or its approval taken back, with the
               reason. */
        attribute reason : TransmitterRefusal;
        attribute atHalt : Boolean {
            doc /* The transmitter twin gives it at the shack's HaltTransmitter ('CL-008-09'); false
                   at a cause a twin saw. */
            @BuildStatus { build = BuildProgress::planned; }
        }
    }

    enum def TransmitterUse {
        doc /* What a station asks the transmitter for. */
        enum forMessage;
        enum forTune;
        enum forLevelFinding;
    }

    enum def TransmitterRefusal {
        doc /* Why the transmitter twin refuses the transmitter or takes it back. */
        enum otherStationTransmits {
            doc /* Another station has the transmitter, also while its QSO only listens, or waits
                   for it before this one ('CL-009-17'). */
        }
        enum radioNotReady {
            doc /* The radio cannot transmit for the station ('CL-009-09'), its Tune check failed
                   ('CL-009-11'), or a halt holds the station back ('CL-008-09'). */
        }
        enum swrFaultLasts;
        enum notAutomatic;
        enum bandUnknown;
        enum findingEnded;
    }

    port def TransmissionAudioPort {
        doc /* Written from transmit's side: a waveform, a tone and the halt of the audio go out;
               the start and the end of the audio come in. The transmitter twin uses the conjugate,
               one port for each station. */
        out item waveform : Waveform {
            doc /* The audio of one transmission. */
        }
        out item tone : Tone {
            doc /* An unmodulated tone to play until it is halted. */
        }
        out item haltAudio : HaltAudio {
            doc /* Transmit halts the audio it gave. */
        }
        in item audioStarted : AudioStarted {
            doc /* The transmitter twin has started the audio. */
        }
        in item audioEnded : AudioEnded {
            doc /* The transmitter twin has played the last sample. */
        }
    }

    item def Waveform {
        doc /* The samples of a transmission, mono at 48 kHz, amplitude 1, with the sample to start
               from. */
        attribute samples : Real[1..*];
        attribute skipSamples : Integer;
    }

    item def Tone {
        doc /* The Tune tone as audio. */
        attribute playedFrequency : FrequencyValue;
    }

    item def HaltAudio {
        doc /* The halt of a waveform or a tone that plays. */
    }

    item def AudioStarted {
        doc /* The first sample of a waveform or a tone is played. */
    }

    item def AudioEnded {
        doc /* The last sample of a waveform is played. */
    }

    port def TunePort {
        doc /* Written from transmit's side: a SetTune and a FindLevel come in; whether a tune is
               on, the seconds left, the refusals and the part of the period gone by go out. The
               controls use the conjugate. */
        in item setTune : SetTune {
            doc /* The operator switches the Tune on or off. */
        }
        in item findLevel : FindLevel {
            doc /* The operator asks for the audio drive of the station's band to be found. */
        }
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
        doc /* The request to find the audio drive of the station's band with the Tune tone. */
    }

    enum def TransmissionRefusal {
        enum autoOn {
            doc /* Auto is on at the station: a Tune that switches on and a level finding are not
                   taken ('CL-039-35'). */
        }
        enum qsoActive {
            doc /* A QSO is active at the station: a Tune that switches on and a level finding
                   are not taken ('CL-119-09'). */
        }
        enum busy;
        enum shackTimeNotSynchronized;
        enum packRefused;
        enum frequencyOutOfRange;
        enum notApproved;
    }

    attribute def StartWindow {
        doc /* How long after its period start the audio of a transmission on time begins. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Modulator.cpp (delay_ms)";
        }
        attribute ft8AudioDelayMs : Integer = 500;
        attribute ft4AudioDelayMs : Integer = 300;
    }

    attribute def TxOffsetRange {
        doc /* The range of the Tx offset: a request outside it leaves the Tx offset as it is. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Tx frequency field "
                + "(TxFreqSpinBox of widgets/mainwindow.ui)";
        }
        attribute minimumHz : Integer = 200;
        attribute maximumHz : Integer = 5000;
    }

    attribute def ReleaseLimits {
        doc /* The margin after the last sample of a transmission by which it has ended and the
               transmitter is given back at the latest. */
        attribute releaseMarginMs : Integer = 1000;
    }

    attribute def TuneTone {
        doc /* The offset of the Tune tone and the limit of a tone. */
        attribute toneHz : Integer = 1500 {
            @DiffersFromSource {
                what = "WSJT-X plays the Tune tone at the Tx audio frequency "
                    + "(MainWindow::transmit: request.frequency_hz = TxFreqSpinBox - XIT); "
                    + "the station plays it at toneHz, the middle of the spectrum, unless its "
                    + "SetTune names an offset ('CL-111-06').";
            }
        }
        attribute limitSeconds : Integer = 90 {
            @DiffersFromSource {
                what = "WSJT-X lets the operator set the time of its Tune watchdog and switch "
                    + "it off (Configuration.cpp, TuneWatchdog and TuneWatchdogTime, on and 90 "
                    + "at the first start); the station has no such setting: its Tune tone "
                    + "always switches off by itself after limitSeconds ('CL-111-06').";
            }
        }
    }

    attribute def EncodeReference {
        doc /* What transmit's packing and waveform are compared with: for each family the station
               transmits, the first vector of the family in WSJT-X's vector files (ft8code for FT8,
               ft4sim for FT4) whose unpacked text equals its text; packed with an empty table it
               gives the vector's 77 bits, for FT4 before the scrambling; for the family
               nonstandard, the first vector with a callsign in angle brackets. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline, Protocol.md 1.5.2, 1.10, part 2, 2.10";
        }
        attribute toneZeroHz : Real = 1500.0;
    }

    attribute def WaveformMatch {
        doc /* How a waveform is compared with WSJT-X's own: its samples 0, 4, 8 and so on against
               the noise-free 12 kHz output of ft8sim or ft4sim for the same message at toneZeroHz,
               both scaled to the same peak and turned to the same initial phase. */
        attribute minCorrelation : Real = 0.9999;
        attribute maxDifference : Real = 0.02;
    }
}
