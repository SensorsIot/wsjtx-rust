package WsjtRustReceive {
    doc /* Receive. */
    private import ScalarValues::String;
    private import ScalarValues::Integer;
    private import ScalarValues::Boolean;
    private import ScalarValues::Real;
    private import ISQ::FrequencyValue;
    private import WstxMarks::*;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustSettings::OperatingModeFigures;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustRadioController::SliceAudioPort;
    private import WsjtRustShackTime::ReceiveShackTimePort;
    private import WsjtRustBandPicture::DecodedMessage;
    private import WsjtRustQSO::PeriodParity;
    private import WsjtRustQSO::QSO::Activity;

    part def Receive {
        @ImplementedIn {
            module = "crates/receive/src/lib.rs; crates/receive/src/a_priori.rs; "
                + "crates/receive/src/callsign_table.rs; crates/receive/src/code.rs; "
                + "crates/receive/src/code_tables.rs; crates/receive/src/decoder.rs; "
                + "crates/receive/src/decoder_run.rs; crates/receive/src/dial.rs; "
                + "crates/receive/src/exchange_tables.rs; crates/receive/src/fft.rs; "
                + "crates/receive/src/free_slots.rs; crates/receive/src/ft4.rs; "
                + "crates/receive/src/ft4/channel.rs; crates/receive/src/ft4/search.rs; "
                + "crates/receive/src/ft8.rs; crates/receive/src/ft8/channel.rs; "
                + "crates/receive/src/ft8/likely_texts.rs; "
                + "crates/receive/src/ft8/previous_period.rs; "
                + "crates/receive/src/ft8/search.rs; crates/receive/src/ft8/sole_signal.rs; "
                + "crates/receive/src/level.rs; crates/receive/src/limits.rs; "
                + "crates/receive/src/math.rs; crates/receive/src/message.rs; "
                + "crates/receive/src/neighbours.rs; crates/receive/src/operating_system.rs; "
                + "crates/receive/src/pack.rs; crates/receive/src/part.rs; "
                + "crates/receive/src/payload.rs; crates/receive/src/period.rs; "
                + "crates/receive/src/port.rs; crates/receive/src/rhythm.rs; "
                + "crates/receive/src/rows.rs; crates/receive/src/seams.rs; "
                + "crates/receive/src/shack_clock.rs; crates/receive/src/soft_bits.rs; "
                + "crates/receive/src/stations.rs; crates/receive/src/timing.rs; "
                + "crates/receive/src/transmitted.rs; crates/receive/src/unpack.rs; "
                + "crates/receive/src/waveform.rs";
        }
        port sliceAudioPort : ~SliceAudioPort;
        port receiveShackTimePort : ~ReceiveShackTimePort;
        port settingsPort : ~SettingsPort;
        port qsoReceivePort : QSOReceivePort;
        port decodingPort : DecodingPort;
        port receiveWaterfallPort : ReceiveWaterfallPort;
        port freeSlotsPort : FreeSlotsPort;
        port hashedCallsignsPort : HashedCallsignsPort;

        attribute operatingMode : OperatingMode;
        attribute activityInForce : Activity;
        attribute transmitAllowed : Boolean;
        attribute autoOn : Boolean;
        attribute ownParity : PeriodParity;
        attribute lastTransmissionStartMs : Integer[0..1];
        attribute txOffset : FrequencyValue;
        attribute onAir : Boolean;
        attribute latestStartPct : Integer {
            doc /* The share of a period after which no transmission of it starts. Transmit owns
                   it; receive is bound to it. */
        }

        attribute rxOffset : FrequencyValue {
            doc /* Receive owns it and changes it by 'CL-006-10'; the station keeps it in its
                   StationRecord ('CL-045-01'). */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: widgets/mainwindow_settings.cpp, "
                    + "RxFreq saved with the settings and 1500 at the first start";
            }
        }
        attribute rxOffsetRange : RxOffsetRange;
        attribute receiveReady : Boolean {
            doc /* Receive is ready: its slice twin gives audio. Receive owns it. */
        }
        attribute notReadyReason : ReceiveNotReady[0..1] {
            doc /* Why receive is not ready; absent while it is. Receive owns it. */
        }
        attribute decoderRunInWork : Boolean;
        attribute cqOnly : Boolean;
        attribute receiveLevelDb : Integer[0..1] {
            doc /* The level of the slice audio, 0 to maxDb; absent while receive is not ready,
                   while the station is on the air and until the first value. Receive owns it. */
        }
        attribute levelMark : LevelMark[0..1] {
            doc /* Whether the receive level is too low or too high ('CL-006-09'); absent while it
                   is neither or absent. Receive owns it. */
        }
        attribute levelMarks : LevelMarks;
        attribute freeSlotStatus : FreeSlotStatus[0..1] {
            doc /* The free slots of the latest build; absent while receive is not ready. Receive
                   owns it. */
        }
        attribute hashedCallsignTable : HashedCallsignTable;
        bind qsoReceivePort.rxOffset = rxOffset;
        bind qsoReceivePort.actualDialFrequency = sliceAudioPort.actualDialFrequency;
        bind qsoReceivePort.sliceLive = sliceAudioPort.sliceLive;
        bind decodingPort.receiveReady = receiveReady;
        bind receiveWaterfallPort.rxOffset = rxOffset;
        bind receiveWaterfallPort.receiveReady = receiveReady;
        bind receiveWaterfallPort.notReadyReason = notReadyReason;
        bind receiveWaterfallPort.receiveLevelDb = receiveLevelDb;
        bind receiveWaterfallPort.levelMark = levelMark;
        bind receiveWaterfallPort.freeSlotStatus = freeSlotStatus;
        bind freeSlotsPort.freeSlotStatus = freeSlotStatus;
        bind freeSlotsPort.receiveReady = receiveReady;
        bind qsoReceivePort.freeSlotStatus = freeSlotStatus;
        bind hashedCallsignsPort.hashedCallsignTable = hashedCallsignTable;
        bind hashedCallsignsPort.sliceLive = sliceAudioPort.sliceLive;

        attribute operatingModeFigures : OperatingModeFigures;
        attribute decoderRunSchedule : DecoderRunSchedule;
        attribute audioRange : AudioRange;
        attribute transmitPeriods : TransmitPeriods;
        attribute receiveLevelScale : ReceiveLevelScale;
        attribute estimateLimits : EstimateLimits;
        attribute decoderWindow : DecoderWindow;
        attribute coarseRule : CoarseRule;
        attribute cqOnlyRule : CQOnlyRule;
        attribute freeSlotLimits : FreeSlotLimits;
        attribute freeSlotRange : FreeSlotRange;
        attribute decodeQuality : DecodeQuality;
        attribute noTransmissionCorpus : NoTransmissionCorpus;
        attribute repeatability : Repeatability;
        attribute decodeBudgets : DecodeBudgets;

        exhibit state life {
            doc /* A PortSignal in a state that has no transition for it leaves the state as it is.
                   */
            entry; then notReady;
            state notReady;
            state waiting;
            state decoding;

            transition becameReady first notReady
                accept when sliceAudioPort.audioReady and not decoderRunInWork then waiting;
            transition becameReadyInWork first notReady
                accept when sliceAudioPort.audioReady and decoderRunInWork then decoding;
            transition decoderRunMade first waiting accept when decoderRunInWork then decoding;
            transition decoderRunEnded first decoding accept when not decoderRunInWork then waiting;
            transition waitingHalted first waiting
                accept when not sliceAudioPort.audioReady then notReady;
            transition decodingHalted first decoding
                accept when not sliceAudioPort.audioReady then notReady;
        }
    }

    port def QSOReceivePort {
        doc /* Written from receive's side: the Rx offset, whether the slice is live, the dial
               frequency it actually has and the free slots go out; a request for a new Rx offset
               and the QSO's a-priori context come in. The QSO uses the conjugate. */
        out attribute rxOffset : FrequencyValue;
        out attribute sliceLive : Boolean;
        out attribute actualDialFrequency : FrequencyValue[0..1];
        out attribute freeSlotStatus : FreeSlotStatus[0..1];
        in item setRxOffset : SetRxOffset {
            doc /* The QSO's request for a new Rx offset. */
        }
        in attribute aPrioriContext : APrioriContext;
    }

    item def SetRxOffset {
        doc /* A request to receive for a new Rx offset, with the frequency asked for. */
        attribute frequency : FrequencyValue;
    }

    attribute def APrioriContext {
        attribute otherCallsign : String[0..1] {
            doc /* In the a-priori context, the callsign of the QSO's other station: WSJT-X's
                   DxCall, absent while the QSO has none. In TC-010-014, how the callsign he works
                   is decoded. */
        }
        attribute otherGrid : String[0..1];
        attribute step : Integer;
        attribute qsoActive : Boolean {
            doc /* The QSO is in its state active: it calls CQ or works a station; or an answer to
                   a repeat after a logged QSO waits for its transmission ('CL-010-42'). */
        }
    }

    attribute def RxOffsetRange {
        doc /* The range of the Rx offset ('CL-006-10'). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Rx frequency field "
                + "(RxFreqSpinBox of widgets/mainwindow.ui)";
        }
        attribute minimumHz : Integer = 200;
        attribute maximumHz : Integer = 5000;
    }

    enum def ReceiveNotReady {
        doc /* Why receive is not ready. */
        enum noSliceAudio;
    }

    port def DecodingPort {
        doc /* Written from receive's side: its readiness, each decoded message, each PeriodDecoded
               and each NewSource go out. The band picture uses the conjugate. */
        out attribute receiveReady : Boolean;
        out item decodedMessage : DecodedMessage;
        out item periodDecoded : PeriodDecoded {
            doc /* The end of the decoding of one period. */
        }
        out item newSource : NewSource {
            doc /* Receive begins a new source. */
        }
    }

    item def PeriodDecoded {
        attribute periodStartMs : Integer;
        attribute firstNumber : Integer;
        attribute nextNumber : Integer;
        attribute complete : Boolean;
        attribute transmitPeriod : Boolean;
        attribute decodedLate : Boolean;
    }

    item def NewSource {
        doc /* Receive begins its decoded messages anew: at a new start of the slice audio, a change
               of the OperatingMode, or the shack time set back ('CL-007-01'). */
    }

    port def ReceiveWaterfallPort {
        doc /* Written from receive's side: the spectrum rows, the free slots, the Rx offset, the
               receive level and its mark, the readiness and its reason go out; a request for a
               new Rx offset comes in. The waterfall uses the conjugate. */
        out item spectrumRow : SpectrumRow {
            doc /* One spectrum row. */
        }
        out item detailedSpectrumRow : DetailedSpectrumRow {
            doc /* One detailed spectrum row. */
        }
        out attribute freeSlotStatus : FreeSlotStatus[0..1];
        out attribute rxOffset : FrequencyValue;
        out attribute receiveLevelDb : Integer[0..1];
        out attribute levelMark : LevelMark[0..1];
        out attribute receiveReady : Boolean;
        out attribute notReadyReason : ReceiveNotReady[0..1];
        in item setRxOffset : SetRxOffset;
    }

    item def SpectrumRow {
        doc /* 128 levels over 0 to 3000 Hz for one second of the slice audio. */
        attribute firstSample : Integer;
        attribute levels : Integer[128];
        attribute transmitPeriod : Boolean;
    }

    item def DetailedSpectrumRow {
        doc /* 1024 levels over 0 to 3000 Hz for 0.2 s of the slice audio, with the start of its
               period. */
        attribute firstSample : Integer;
        attribute levels : Integer[1024];
        attribute transmitPeriod : Boolean;
        attribute periodStartMs : Integer;
    }

    port def FreeSlotsPort {
        doc /* Written from receive's side: the free slots and receive's readiness go out. Auto
               uses the conjugate. */
        out attribute freeSlotStatus : FreeSlotStatus[0..1];
        out attribute receiveReady : Boolean;
    }

    attribute def FreeSlotStatus {
        doc /* The free slots of one build and the judgement of every grid offset. */
        attribute slots : FreeSlot[*] ordered;
        attribute gridOffsets : FreeSlotGridOffset[*] ordered;
    }

    attribute def FreeSlot {
        attribute loHz : Integer;
        attribute hiHz : Integer;
    }

    attribute def FreeSlotGridOffset {
        doc /* One offset of the free slots' grid as a build judged it. */
        attribute txOffsetHz : Integer;
        attribute levelDb : Integer[0..1];
        attribute decoded : Boolean;
    }

    attribute def FreeSlotLimits {
        doc /* The grid and the counted periods of the free slots, and the highest level of a free
               offset. */
        attribute highestFreeLevelDb : Integer = 1 {
            doc /* The level is rounded ('CL-065-01'): a free offset lies less than 1.5 dB above the
                   passband floor. */
        }
        attribute periodsPerParity : Integer = 4;
        attribute stepHz : Integer = 10;
        attribute ft8SignalHz : Integer = 50;
        attribute ft4SignalHz : Integer = 90;
    }

    attribute def FreeSlotRange {
        doc /* The lowest and highest Tx offset of a free slot in each OperatingMode. */
        attribute ft8LowHz : Integer = 300;
        attribute ft8HighHz : Integer = 2650;
        attribute ft4LowHz : Integer = 300;
        attribute ft4HighHz : Integer = 2610;
    }

    port def HashedCallsignsPort {
        doc /* Written from receive's side: the table of hashed callsigns and whether the slice is
               live go out, each text transmit packs comes in. Transmit uses the conjugate. */
        out attribute hashedCallsignTable : HashedCallsignTable;
        out attribute sliceLive : Boolean;
        in item packedText : PackedText {
            doc /* A text transmit packed. */
        }
    }

    attribute def HashedCallsignTable {
        doc /* At most one entry for each hashBits and hashValue; their order means nothing. */
        attribute hashedCallsigns : HashedCallsign[*];
    }

    attribute def HashedCallsign {
        doc /* One entry of the table of hashed callsigns: the callsign found by one hash. Its
               hashBits and hashValue are those of a CallsignField with that hash. */
        attribute hashBits : Integer;
        attribute hashValue : Integer;
        attribute callsign : String;
        assert constraint hashWidths { hashBits == 10 or hashBits == 12 or hashBits == 22 }
    }

    item def PackedText {
        doc /* A text transmit packs, also one it then does not send, for the table of hashed
               callsigns to learn from. */
        attribute text : String;
    }

    attribute def DecoderRunSchedule {
        doc /* The places of the decoder runs in a period, the time limits of the first and second
               FT8 decoder runs, and the stall times. */
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.2.2, 3.2.3, "
            + "3.5.13"; }
        attribute ft8FirstSamples : Integer = 141696;
        attribute ft8SecondSamples : Integer = 162432;
        attribute ft8FinalSamples : Integer = 172800;
        attribute ft8FirstLimitMs : Integer = 13400;
        attribute ft8SecondLimitMs : Integer = 14300;
        attribute firstStallMs : Integer = 300000;
        attribute ft8StallMs : Integer = 10000;
        attribute ft4StallMs : Integer = 6000;
        assert constraint placesOrdered {
            ft8FirstSamples < ft8SecondSamples and ft8SecondSamples < ft8FinalSamples
                and ft8FirstLimitMs < ft8SecondLimitMs
        }
    }

    enum def FT8DecoderRun {
        doc /* The three decoder runs of an FT8 period, WSJT-X's nzhsym 41, 47, 50. */
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.5.1"; }
        enum 'first';
        enum second;
        enum 'final';
    }

    attribute def AudioRange {
        doc /* The audio the decoder searches, WSJT-X's nfa and nfb, both ends included. */
        @DiffersFromSource {
            what = "WSJT-X searches the range its waterfall shows; receive searches AudioRange, "
                + "since the waterfall only shows what receive gives ('FR-019'), and Auto and "
                + "the agent work the station without anyone looking at it ('FR-032').";
        }
        attribute lowHz : Integer = 200;
        attribute highHz : Integer = 3500;
        attribute houndHighHz : Integer = 1000;
    }

    attribute def TransmitPeriods {
        doc /* The memory of the transmit periods. */
        attribute keptPeriods : Integer = 16;
    }

    attribute def ReceiveLevelScale {
        doc /* The scale of the receive level. */
        attribute maxDb : Integer = 90;
        attribute fullScale : Integer = 32768;
        attribute levelSeconds : Integer = 1;
    }

    attribute def LevelMarks {
        doc /* The bounds of the receive level's marks ('CL-006-09'), in dB. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/meterwidget.cpp, red above 85 "
                + "and orange below 15";
        }
        attribute lowBelowDb : Integer = 15;
        attribute highAboveDb : Integer = 85;
    }

    enum def LevelMark {
        enum low;
        enum high;
    }

    attribute def EstimateLimits {
        doc /* The limits of receive's estimate of the shack time from the stations heard. */
        attribute minSnrDb : Integer = -20;
        attribute maxDTMs : Integer = 3000;
        attribute windowSeconds : Integer = 120;
        attribute sideMarginMs : Integer = 100;
        attribute minStations : Integer = 4;
        attribute sameSidePct : Integer = 80;
        assert constraint votesSound { minStations >= 2 and sameSidePct > 50 }
    }

    attribute def DecoderWindow {
        doc /* How far off the shack time, either way, the transmissions of each OperatingMode may
               start and still be decoded: the bound beyond which the rhythm of the band is off
               ('CL-043-04'). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/ft8/sync8.f90 (JZ=62, '+/- 2.5s "
                + "relative to 0.5s TX start time') and lib/ft4_decode.f90 (ibmin=-344, "
                + "ibmax=1012 at 666.67 samples/s, less 0.5 s)";
        }
        attribute ft8BoundMs : Integer = 2500;
        attribute ft4BoundMs : Integer = 1000;
    }

    attribute def CoarseRule {
        doc /* When a series of undecoded periods stands, by which receive tells rhythmOff and asks
               for a coarse clock correction ('CL-043-04'), from how much of a transmission it finds
               the rhythm, and how near. A part is measured on the whole transmission, ft8FrameMs or
               ft4FrameMs long (OperatingModeFigures). While stations transmit in both parities at
               DTs within DecodeQuality::levelDTS, a period's audio without a gap from the period
               start to the place of its last decoder run holds a part of a transmission of at
               least ft8MinPartMs or ft4MinPartMs with its beginning or its end, however far the PC
               clock is off. */
        attribute undecodedPeriods : Integer = 4;
        attribute ft8MinPartMs : Integer = 5500;
        attribute ft4MinPartMs : Integer = 1300;
        attribute foundWithinMs : Integer = 500;
        attribute agreeWithinMs : Integer = 1000;
    }

    attribute def CQOnlyRule {
        doc /* The time after which cqOnly is true. */
        attribute afterS : Integer = 300;
    }

    attribute def DecodeQuality {
        doc /* The corpus of the decode quality, with its shares and tolerances. */
        attribute strongDecodedPct : Integer = 90;
        attribute weakDecodedPct : Integer = 50;
        attribute ft8StrongSnrDb : Integer = -15;
        attribute ft8WeakSnrDb : Integer = -18;
        attribute ft4StrongSnrDb : Integer = -10;
        attribute ft4WeakSnrDb : Integer = -13;
        attribute overlapDecodedPct : Integer = 90;
        attribute oneSpacingDifferenceDb : Integer = 6;
        attribute oneSpacingStrongDecodedPct : Integer = 90;
        attribute oneSpacingWeakDecodedPct : Integer = 50;
        attribute ft8DTToleranceS : Real = 0.02;
        attribute ft4DTToleranceS : Real = 0.012;
        attribute ft8FrequencyToleranceHz : Integer = 1;
        attribute ft4FrequencyToleranceHz : Integer = 3;
        attribute jt9SnrToleranceDb : Integer = 1;
        attribute strongAwgnSnrToleranceDb : Integer = 3;
        attribute levelSignals : Integer = 40;
        attribute pairSignals : Integer = 20;
        attribute accuracySignals : Integer = 20;
        attribute pairSnrDb : Integer = -10;
        attribute jt9MatchedPct : Integer = 98;
        attribute jt9MatchHz : Integer = 5;
        attribute levelTonesHz : Real[3] ordered = (250.0, 1000.3, 3400.0);
        attribute levelDTS : Real[3] ordered = (-0.4, 0.0, 0.5);
        attribute pairTonesHz : Real[3] ordered = (700.3, 950.3, 1200.3);
        attribute accuracyTonesHz : Real[3] ordered = (250.0, 250.5, 1000.3);
        attribute accuracyAmplitude : Real = 0.15;
        attribute rxOffsetHz : Real = 1500.0;
        attribute ft8Recording : String = "samples/FT8/210703_133430.wav";
        attribute ft4Recording : String = "samples/FT4/000000_000002.wav";
    }

    attribute def NoTransmissionCorpus {
        doc /* The audio without a transmission of its OperatingMode. */
        attribute noisePeriods : Integer = 1000;
        attribute noiseStdDevs : Real[4] ordered = (0.001, 0.01, 0.05, 0.1);
        attribute signalAmplitude : Real = 0.15;
    }

    attribute def Repeatability {
        doc /* The tolerances of two runs on the same recording. */
        attribute dtToleranceS : Real = 0.0001;
        attribute ft8RepeatToleranceHz : Real = 0.2;
        attribute ft4RepeatToleranceHz : Real = 0.5;
    }

    attribute def DecodeBudgets {
        doc /* The memory of decoding. */
        attribute workerMemoryMaxMiB : Integer = 64;
        attribute processDeltaMaxMiB : Integer = 96;
    }
}
