package WsjtRustReceive {
    doc /* Receive. */
    private import ScalarValues::String;
    private import ScalarValues::Integer;
    private import ScalarValues::Boolean;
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
        attribute receiveReady : Boolean;
        attribute decoderRunInWork : Boolean {
            doc /* A decoder run is in work ('CL-007-05'). Receive owns it. */
        }
        attribute receiveLevelDb : Integer[0..1];
        attribute levelMark : LevelMark[0..1];
        attribute freeSlotStatus : FreeSlotStatus[0..1];
        attribute hashedCallsignTable : HashedCallsignTable;
        bind qsoReceivePort.rxOffset = rxOffset;
        bind qsoReceivePort.actualDialFrequency = sliceAudioPort.actualDialFrequency;
        bind qsoReceivePort.sliceLive = sliceAudioPort.sliceLive;
        bind decodingPort.receiveReady = receiveReady;
        bind receiveWaterfallPort.rxOffset = rxOffset;
        bind receiveWaterfallPort.receiveReady = receiveReady;
        bind receiveWaterfallPort.receiveLevelDb = receiveLevelDb;
        bind receiveWaterfallPort.levelMark = levelMark;
        bind receiveWaterfallPort.freeSlotStatus = freeSlotStatus;
        bind freeSlotsPort.freeSlotStatus = freeSlotStatus;
        bind freeSlotsPort.receiveReady = receiveReady;
        bind qsoReceivePort.freeSlotStatus = freeSlotStatus;
        bind hashedCallsignsPort.hashedCallsignTable = hashedCallsignTable;
        bind hashedCallsignsPort.sliceLive = sliceAudioPort.sliceLive;

        attribute operatingModeFigures : OperatingModeFigures;
        attribute freeSlotLimits : FreeSlotLimits;
        attribute freeSlotRange : FreeSlotRange;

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
        out attribute rxOffset : FrequencyValue;
        out attribute sliceLive : Boolean;
        out attribute actualDialFrequency : FrequencyValue[0..1];
        out attribute freeSlotStatus : FreeSlotStatus[0..1];
        in item setRxOffset : SetRxOffset;
        in attribute aPrioriContext : APrioriContext;
    }

    item def SetRxOffset {
        attribute frequency : FrequencyValue;
    }

    attribute def APrioriContext {
        attribute otherCallsign : String[0..1] {
            doc /* In the a-priori context, the callsign of the QSO's other station: WSJT-X's
                   DxCall, absent while the QSO has none. */
        }
        attribute otherGrid : String[0..1];
        attribute step : Integer;
        attribute qsoActive : Boolean {
            doc /* The QSO is in its state active: it calls CQ or works a station; or an answer to
                   a repeat of a station in the log already waits for its transmission
                   ('CL-010-42'). */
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

    port def DecodingPort {
        out attribute receiveReady : Boolean;
        out item decodedMessage : DecodedMessage;
        out item periodDecoded : PeriodDecoded;
        out item newSource : NewSource;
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
        out item spectrumRow : SpectrumRow;
        out item detailedSpectrumRow : DetailedSpectrumRow;
        out attribute freeSlotStatus : FreeSlotStatus[0..1];
        out attribute rxOffset : FrequencyValue;
        out attribute receiveLevelDb : Integer[0..1];
        out attribute levelMark : LevelMark[0..1];
        out attribute receiveReady : Boolean;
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
        doc /* The offset grid and signal widths shared with the QSO and Auto. */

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
        out attribute hashedCallsignTable : HashedCallsignTable;
        out attribute sliceLive : Boolean;
        in item packedText : PackedText;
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

    enum def LevelMark {
        enum low;
        enum high;
    }
}
