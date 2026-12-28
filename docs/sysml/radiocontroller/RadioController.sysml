package WsjtRustRadioController {
    doc /* The radio controller of the shack, the digital twin of its radio. */
    private import ScalarValues::Integer;
    private import ScalarValues::Boolean;
    private import ScalarValues::Real;
    private import ScalarValues::String;
    private import ISQ::FrequencyValue;
    private import WstxMarks::*;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustSettings::WorkingFrequency;
    private import WsjtRustSettings::RadioChoice;
    private import WsjtRustSettings::RadioPlace;
    private import WsjtRustSettings::StationRecord;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustTransmit::TransmitterSlicePort;
    private import WsjtRustTransmit::TransmissionAudioPort;
    private import WsjtRustShackTime::SliceTwinTimePort;
    private import WsjtRustCarriers::*;

    part def RadioController {
        @ImplementedIn {
            module = "crates/radiocontroller/src/lib.rs; crates/radiocontroller/src/bands.rs; "
                + "crates/radiocontroller/src/core.rs; crates/radiocontroller/src/levels.rs; "
                + "crates/radiocontroller/src/limits.rs; crates/radiocontroller/src/link.rs; "
                + "crates/radiocontroller/src/link/linked.rs; crates/radiocontroller/src/part.rs; "
                + "crates/radiocontroller/src/port.rs; crates/radiocontroller/src/seams.rs; "
                + "crates/radiocontroller/src/transmitter.rs; "
                + "crates/radiocontroller/src/values.rs; crates/radiocontroller/src/audio.rs; "
                + "crates/radiocontroller/src/windows_audio.rs; "
                + "crates/radiocontroller/src/flex_radio.rs; "
                + "crates/radiocontroller/src/flex_session.rs";
        }
        @DiffersFromSource {
            what = "WSJT-X also runs a radio without CAT (its rig None); the shack works only "
                + "with a radio it controls, over CAT or a FlexRadio's own API, because it is "
                + "made for automatic operation.";
        }
        port settingsPort : ~SettingsPort;
        port radioHaltPort : RadioHaltPort;
        port catPort : ~CatPort;
        part sliceTwins : SliceTwin[1..6] {
            doc /* One slice twin for each station, with the station's letter. */
        }
        port radioControllerPort : RadioControllerPort;
        attribute shackInService : Boolean {
            doc /* The shack is in service, as the shack gives it: from then on the radio
                   controller finds the radio and keeps the radio link and the shack's slices by
                   itself ('CL-008-04'). */
        }
        attribute radioFound : RadioChoice[0..1] {
            doc /* The radio the last search found; absent while it found none. The radio
                   controller owns it. */
        }
        attribute radioDiffers : Boolean {
            doc /* The radio found is another than the one the settings name. The radio
                   controller owns it; the ShackUI warns while it is true. */
        }
        attribute noRadio : Boolean {
            doc /* No radio is named and the last search found none: no attempt at the radio link is
                   made, and the ShackUI asks for the radio. The radio controller owns it. */
        }
        attribute slicesLost : String[0..6] {
            doc /* The letters of the shack's slices that were closed outside it, perhaps by
                   SmartSDR, and that the operator has not answered yet ('CL-008-04'). The radio
                   controller owns it; the ShackUI asks for each. */
        }
        attribute slicesOffered : Integer {
            doc /* The slices the radio offers, at most six counted: of the radio connected, else
                   of the radio the settings name, else 1. The radio controller owns it; the shack
                   has as many stations. */
        }
        attribute hamlibRigs : HamlibRig[0..*] ordered {
            doc /* The rigs of the Hamlib the radio controller links, every rig Hamlib registers,
                   in the order it registers them. The radio controller owns it; the shack binds
                   the settings to it. */
        }
        attribute radioPlace : RadioPlace[0..1] {
            doc /* Where the radio found through CAT is attached to the PC, and its model, as the
                   cat connection gives it ('CL-044-24'); absent while it is not known. The radio
                   controller owns it; the shack binds the settings to it. */
        }
        bind radioControllerPort.radioFound = radioFound;
        bind radioControllerPort.radioDiffers = radioDiffers;
        bind radioControllerPort.slicesOffered = slicesOffered;
        bind radioControllerPort.noRadio = noRadio;
        bind radioControllerPort.slicesLost = slicesLost;
        attribute attachedLetters : String[0..6] {
            doc /* The letters of the stations whose slice is attached and live. The radio
                   controller owns it. */
        }
        assert constraint attachedLettersGiven {
            attachedLetters == sliceTwins
                ->ControlFunctions::select { in t : SliceTwin; t.attached and t.sliceLive }
                ->ControlFunctions::collect { in t : SliceTwin; t.letter }
        }
        bind radioControllerPort.attachedLetters = attachedLetters;
        part transmitterTwin : TransmitterTwin {
            ref part :>> currentSlice :> sliceTwins;
        }
        attribute retryAfterMs : Integer[0..1] {
            doc /* The length of the wait that has begun to the next attempt at the radio link,
                   while the radio controller is waiting: the same until that attempt begins, for it
                   does not count down; absent otherwise. The radio controller owns it. */
        }
        attribute linkClosed : Boolean {
            doc /* No radio link is open: true before the first attempt and from the end of a link's
                   close until the next attempt; a close that has not ended leaves it false
                   ('CL-008-04'). The radio controller owns it; the shack waits for it at its
                   end. */
        }
        attribute abilities : RadioAbility[0..*] {
            doc /* What the radio can do over its link, as the cat connection reports it for the
                   radio that answered last ('CL-044-15'). The radio controller owns it. */
        }
        attribute dialRange : FrequencyRange[0..1] {
            doc /* The dial frequencies the radio that answered last can be set to; absent until
                   one has named receive ranges ('CL-044-15'). The radio controller owns it. */
        }
        attribute txRanges : FrequencyRange[0..*] {
            doc /* The ranges the radio that answered last may transmit in, where it names them
                   ('CL-044-15'). The radio controller owns it. */
        }
        attribute linkTimes : LinkTimes;
        attribute radioModeLimits : RadioModeLimits;
        bind sliceTwins.split = settingsPort.split;
        bind sliceTwins.workingFrequencies = settingsPort.workingFrequencies;
        bind sliceTwins.stationRecords = settingsPort.stationRecords;
        bind sliceTwins.radioAbilities = abilities;
        bind sliceTwins.dialRange = dialRange;
        bind sliceTwins.txRanges = txRanges;
        bind transmitterTwin.retryAfterMs = retryAfterMs;
        bind sliceTwins.inputAudioEndpoint = settingsPort.inputAudioEndpoint;
        bind transmitterTwin.outputAudioEndpoint = settingsPort.outputAudioEndpoint;
        bind transmitterTwin.rememberTuneLevel = settingsPort.rememberTuneLevel;
        bind transmitterTwin.keptAudioDrives = settingsPort.keptAudioDrives;
        bind transmitterTwin.keptTuneLevels = settingsPort.keptTuneLevels;
        bind transmitterTwin.keptTxPowers = settingsPort.keptTxPowers;
        bind transmitterTwin.keptCommonAudioDrive = settingsPort.keptCommonAudioDrive;
        bind transmitterTwin.workingFrequencies = settingsPort.workingFrequencies;

        exhibit state life {
            entry; then idle;
            state idle {
                doc /* No attempt at the radio link is made: the shack is not in service yet, the
                       search at its start or after a change of the radio settings is in work, or no
                       radio is named and none found (noRadio). */
            }
            state connecting {
                doc /* One attempt at the radio link is in work. */
            }
            state linked {
                doc /* The radio link is there: the radio has reported a dial frequency. */
            }
            state waiting {
                doc /* The radio link is missing; the next attempt follows after retryAfterMs. */
            }
            state closing {
                doc /* At a change of the radio settings and at the shack's end: the transmitter is
                       released, the shack's slices are closed while the radio link is there, then
                       the link. After a change
                       the search and an attempt follow, at the shack's end nothing. */
            }
        }
    }

    part def SliceTwin {
        port stationPort : ~SlicePort;
        port sliceAudioPort : SliceAudioPort;
        port audioPacketPort : ~AudioPacketPort;
        port bandChoicePort : BandChoicePort;
        port sliceTwinTimePort : ~SliceTwinTimePort;
        attribute letter : String {
            doc /* The letter of its station, as the station gives it (stationPort). */
        }
        bind letter = stationPort.letter;
        attribute attached : Boolean {
            doc /* A slice of the shack with its letter is attached to it. The slice twin owns it.
                   */
        }
        attribute sliceLive : Boolean {
            doc /* A slice of the shack with the slice twin's letter is attached, and the radio has
                   it and has been given the values kept for it. 'CL-008-04' says when it becomes
                   true and false. */
        }
        bind sliceAudioPort.sliceLive = sliceLive;
        attribute split : SplitOperation;
        attribute workingFrequencies : WorkingFrequency[*] ordered;
        attribute stationRecords : StationRecord[0..6] {
            doc /* The StationRecords the settings keep, as the radio controller gives them; the
                   slice twin takes the band of its station's record at the shack's start
                   ('CL-008-11'). */
        }
        attribute band : String[0..1] {
            doc /* The station's band, as ADIF writes it in lower case: the band taken up at the
                   shack's start, then the band the operator last chose and the slice twin took
                   ('CL-008-11'); absent while no band is offered. The slice twin owns it; the
                   station reads it and keeps it in its StationRecord. */
        }
        attribute bandRefusal : BandRefusal[0..1] {
            doc /* Why the last ChooseBand was not taken; absent when it was taken. The slice twin
                   owns it. */
        }
        attribute bandOffers : BandOffer[0..*] ordered {
            doc /* The working frequencies the operator can choose for the station, each with its
                   band ('CL-008-11'). The slice twin owns it. */
        }
        attribute radioAbilities : RadioAbility[0..*] {
            doc /* What the radio can do over its link, as the radio controller gives it. */
        }
        attribute dialRange : FrequencyRange[0..1] {
            doc /* The dial frequencies the radio can be set to, as the radio controller gives it;
                   while it is absent no working frequency is outsideRadio for it ('CL-008-11').
                   */
        }
        attribute txRanges : FrequencyRange[0..*] {
            doc /* The ranges the radio may transmit in, as the radio controller gives them. */
        }
        attribute desiredDialFrequency : FrequencyValue[0..1] {
            doc /* The dial frequency the slice twin keeps its slice at, and opens it on
                   ('CL-005-15'): that of the station's band, or the working frequency of it the
                   operator chose; absent while the station has no band. A dial the radio reports
                   never becomes it ('CL-008-11'). The slice twin owns it. */
        }
        attribute actualDialFrequency : FrequencyValue[0..1] {
            doc /* The dial frequency the radio last reported for the slice; absent until then. The
                   slice twin owns it. */
        }
        attribute desiredRadioMode : RadioMode {
            doc /* The RadioMode FT8 and FT4 need: USB with data. The slice twin keeps its slice at
                   it. */
        }
        attribute actualRadioMode : RadioMode[0..1] {
            doc /* The RadioMode the radio last reported for the slice; absent until then. The
                   slice twin owns it. */
        }
        attribute actualSplit : Boolean[0..1] {
            doc /* Whether the radio last reported the slice in split; absent until then. The slice
                   twin owns it. */
        }
        attribute valueNotSetBack : Boolean {
            doc /* A value of the slice differs from its desired one and the slice twin could not
                   set it back; until the fault ends ('CL-009-09'). The slice twin owns it. */
        }
        attribute transmitterKeyed : Boolean {
            doc /* The transmitter belongs to this slice and the radio may be keyed; false once a
                   radio link has been closed or the next attempt begins ('CL-008-09'). The
                   transmitter twin sets it. */
        }
        attribute transmitterRequested : Boolean {
            doc /* The transmitter twin has taken a request of this slice's station for the
                   transmitter, and the transmitter is neither released nor the request refused or
                   given back ('CL-008-11'). The transmitter twin sets it. */
        }
        attribute inputAudioEndpoint : String[0..1] {
            doc /* The id of the input AudioEndpoint the settings name for a radio through CAT;
                   absent while none is named. */
        }
        attribute audioCondition : AudioCondition {
            doc /* Whether the AudioEndpoint or the stream of the slice audio is there, and why not
                   ('CL-008-08'). The slice twin owns it; the controls show it. */
        }
        attribute captureStream : CaptureStream;
        attribute captureClock : CaptureClock;
        assert constraint audioReadyGiven {
            sliceAudioPort.audioReady
                == (audioCondition == AudioCondition::audioRunning and sliceLive)
        }
        bind sliceAudioPort.actualDialFrequency = actualDialFrequency;
        bind stationPort.band = band;
        bind bandChoicePort.band = band;
        bind bandChoicePort.actualDialFrequency = actualDialFrequency;
        bind bandChoicePort.bandRefusal = bandRefusal;
        bind bandChoicePort.bandOffers = bandOffers;
        bind bandChoicePort.radioAbilities = radioAbilities;
        bind bandChoicePort.audioCondition = audioCondition;
    }

    part def TransmitterTwin {
        ref part currentSlice : SliceTwin[0..1] {
            doc /* The slice twin of the slice the radio last reported as the one that has the
                   transmitter; absent while none has it. The transmitter twin owns it. */
        }
        port transmitterSlicePort : ~TransmitterSlicePort[1..6];
        port transmissionAudioPort : ~TransmissionAudioPort[1..6];
        port transmitterStatusPort : TransmitterStatusPort;
        port audioFramePort : AudioFramePort;

        attribute audioDrives : BandLevel[0..*] {
            doc /* The audio drive of each band, at most one entry for a band; a band takes
                   commonAudioDrive as its entry when the station's band becomes it, and at the
                   shack's start the kept ones count. The transmitter twin owns it: the shack has
                   one transmitter (CL-044-12). */
        }
        attribute commonAudioDrive : Integer {
            doc /* The last audio drive the transmitter twin set for a station outside a Tune tone;
                   a band without an entry of audioDrives starts from it, and it counts while the
                   station's band is unknown. The transmitter twin owns it (CL-044-12). */
        }
        attribute toneLevel : Integer[0..1] {
            doc /* The level the running Tune tone plays at; absent without a tone. The transmitter
                   twin owns it. */
        }
        attribute tuneLevels : BandLevel[0..*] {
            doc /* The level of a Tune tone on each band while rememberTuneLevel is on, at most one
                   entry for a band; the tone of a band without one plays at the audio drive that
                   counts for the station (CL-044-12), which becomes its entry when the tone ends.
                   The transmitter twin owns it. */
        }
        attribute txPowers : BandPower[0..*] {
            doc /* The output power of each band, at most one entry for a band, which the
                   transmitter twin keeps at the radio: the one the operator entered, else 100
                   percent. Which bands have an entry says 'CL-044-12'. The transmitter twin owns
                   it; it starts the shack's run with the kept ones. */
        }
        attribute workingFrequencies : WorkingFrequency[*] ordered {
            doc /* The shack's working frequencies, whose bands have an entry in txPowers. */
        }
        attribute rememberTuneLevel : Boolean;
        attribute keptAudioDrives : BandLevel[0..*];
        attribute keptTuneLevels : BandLevel[0..*];
        attribute keptTxPowers : BandPower[0..*];
        attribute keptCommonAudioDrive : Integer {
            doc /* The commonAudioDrive as the settings keep it from one run to the next. */
        }
        attribute levelMode : LevelMode;
        attribute alcKnown : ALCKnown {
            doc /* Whether the radio gives its ALC, by the last reading of the meters. The
                   transmitter twin owns it. */
        }
        attribute finding : Boolean {
            doc /* The audio drive is being found. The transmitter twin owns it. */
        }
        attribute result : LevelResult[0..1] {
            doc /* How the last level finding since the shack's start ended; absent before the
                   first, while one runs and after an audio drive the operator has set. The
                   transmitter twin owns it. */
        }
        attribute meters : MeterReadings[0..1] {
            doc /* The radio's meters as last read; absent before the first reading. The transmitter
                   twin owns it. */
        }
        attribute meterReadFailed : Boolean {
            doc /* The last reading of the meters failed. The transmitter twin owns it. */
        }
        attribute warnings : LevelWarning[0..*] {
            doc /* Every LevelWarning that applies. The transmitter twin owns it. */
        }
        attribute transmitting : Boolean[0..1] {
            doc /* Whether the radio last reported that it transmits; absent until the first
                   reading of the link. The transmitter twin owns it. */
        }
        attribute actualVox : Boolean[0..1] {
            doc /* Whether the radio last reported VOX on; absent until then. The transmitter twin
                   owns it. */
        }
        attribute actualPowerPct : Integer[0..1] {
            doc /* The output power the radio last reported; absent until then. The transmitter
                   twin owns it. */
        }
        attribute radioNotReady : RadioNotReady[0..*] {
            doc /* Every reason that applies why the radio cannot transmit. The transmitter twin
                   owns it. */
        }
        attribute retryAfterMs : Integer[0..1];
        attribute outputAudioEndpoint : String[0..1] {
            doc /* The id of the output AudioEndpoint the settings name for a radio through CAT;
                   absent while none is named. */
        }
        attribute keyingLimits : KeyingLimits;
        bind transmitterStatusPort.audioDrives = audioDrives;
        bind transmitterStatusPort.toneLevel = toneLevel;
        bind transmitterStatusPort.tuneLevels = tuneLevels;
        bind transmitterStatusPort.txPowers = txPowers;
        bind transmitterStatusPort.levelMode = levelMode;
        bind transmitterStatusPort.finding = finding;
        bind transmitterStatusPort.result = result;
        bind transmitterStatusPort.meters = meters;
        bind transmitterStatusPort.warnings = warnings;
        bind transmitterStatusPort.radioNotReady = radioNotReady;
        bind transmitterStatusPort.retryAfterMs = retryAfterMs;

        attribute audioDrive : AudioDrive;
        attribute levelFinding : LevelFinding;
        attribute levelMonitor : LevelMonitor;
        attribute splitRule : SplitRule;

        exhibit state life {
            entry; then unread;
            state unread {
                doc /* Whether the radio transmits is not yet read on this radio link, nor the
                       release in place of that reading confirmed ('CL-008-09'). */
            }
            state released {
                doc /* The radio is confirmed released. */
            }
            state keyed {
                doc /* The radio is confirmed keyed by the transmitter twin. */
            }
            state switching {
                doc /* A key or a release is begun and not yet confirmed; whether the radio may be
                       keyed says 'CL-008-09'. */
            }
        }
    }

    port def RadioHaltPort {
        doc /* Written from the radio controller's side: a cause its twins have seen goes out; the
               order to halt the transmitter comes in. The shack uses the conjugate. */
        out item haltCauseSeen : HaltCauseSeen {
            doc /* A cause of an emergency halt that a twin has seen. */
        }
        in item haltTransmitter : HaltTransmitter {
            doc /* The shack's order to halt the transmitter. */
        }
    }

    item def HaltCauseSeen {
        doc /* A twin of the radio controller has seen a cause of an emergency halt and has halted
               the transmitter. */
        attribute haltCause : HaltCause;
    }

    item def HaltTransmitter {
        doc /* Halt the transmitter at once: the shack's order to the radio controller at the
               operator's emergency halt and at its end ('CL-008-09'). */
    }

    enum def HaltCause {
        enum operatorAsked {
            doc /* The operator asked for the halt with Emergency halt in the ShackUI or in a
                   StationUI. */
        }
        enum radioDiffers {
            doc /* Something at the radio differs from what its twin keeps (a dial frequency, a
                   RadioMode, any other value) and the twin cannot set it back. What a twin sets
                   back is no cause. */
        }
        enum radioError {
            doc /* An error of the radio link that trying again cannot cure, as the radio or an
                   audio that refuses the format, or a key or a release that is not confirmed. A
                   radio link that goes missing or does not close is by itself no cause. */
        }
        enum swrFault;
    }

    port def SlicePort {
        doc /* Written from the station's side: its letter, its OperatingMode, whether Auto is on
               and whether its QSO is active go out; the station's band comes in. The slice twin
               uses the conjugate. */
        out attribute letter : String;
        out attribute operatingMode : OperatingMode;
        out attribute autoOn : Boolean;
        out attribute qsoActive : Boolean;
        in attribute band : String[0..1];
    }

    port def SliceAudioPort {
        doc /* Written from the slice twin's side: whether the slice is live, whether there is
               audio, the dial frequency the slice actually has and the audio blocks go out. Receive
               uses the conjugate. */
        out attribute sliceLive : Boolean;
        out attribute audioReady : Boolean {
            doc /* The slice twin gives audio; a slice that is not live gives none. */
        }
        out attribute actualDialFrequency : FrequencyValue[0..1] {
            doc /* The dial frequency the slice actually has; absent until the radio reports it. The
                   slice twin gives it receive, and receive gives it the QSO. */
        }
        out item audioBlock : AudioBlock {
            doc /* One block of the slice's audio. */
        }
    }

    port def RadioControllerPort {
        doc /* Written from the radio controller's side: the radio found, whether it differs from
               the one named, whether there is none, the slices offered, the letters of the
               stations whose slice is attached and live, and those of the slices lost and not
               answered go out; the operator's answer comes in. The ShackUI uses the conjugate.
               */
        out attribute radioFound : RadioChoice[0..1];
        out attribute radioDiffers : Boolean;
        out attribute slicesOffered : Integer;
        out attribute attachedLetters : String[0..6];
        out attribute noRadio : Boolean;
        out attribute slicesLost : String[0..6];
        in item sliceLostAnswer : SliceLostAnswer {
            doc /* The operator's yes or no to a new slice for one lost. */
        }
    }

    item def SliceLostAnswer {
        doc /* The operator's answer for the slice of that letter in slicesLost: yes opens a new
               slice; no asks the settings to lower the slice count by one. */
        attribute letter : String;
        attribute openNew : Boolean;
    }

    enum def AudioCondition {
        doc /* Whether the AudioEndpoint or the stream of a slice twin's slice audio is there, and
               why not ('CL-008-08'). */
        enum audioRunning {
            doc /* Its input AudioEndpoint is open, also when it gives no buffers, or the
                   FlexRadio's session gives its stream. */
        }
        enum audioOpening {
            doc /* Its input AudioEndpoint or its DAX receive stream is being opened. */
        }
        enum audioMissing {
            doc /* None of the others applies: its input AudioEndpoint or its DAX receive stream is
                   missing and waits to be opened again by itself, or there is nothing to open yet,
                   as before the shack is in service, without a radio, while the radio controller is
                   closing and no stream is given any more, without a session or without a DAX
                   channel ('CL-008-08'). */
        }
        enum audioRefused {
            doc /* Its input AudioEndpoint refused the format, and since then it was not opened
                   again and the radio settings did not change. */
        }
        enum noAudioEndpoint {
            doc /* On a radio through CAT the settings name no input AudioEndpoint. */
        }
    }

    item def AudioPacket {
        doc /* The frames a carrier of the slice audio gives at once: the samples of every channel
               of its frames on full scale 1, zeros when it is marked silent; its first frame;
               its arrival time, at which that frame came, on the time of day the shack time gives
               the slice twin (sliceTwinTimePort), absent where the carrier marks that time as
               wrong; and the marks silent and discontinuity. */
        attribute samples : Real[0..*];
        attribute firstFrame : Integer;
        attribute arrivalTimeMs : Real[0..1];
        attribute silent : Boolean;
        attribute discontinuity : Boolean;
    }

    item def AudioBlock {
        doc /* Samples of a slice's audio, mono at 12 kHz, full scale 1, with the PC clock time of
               the first and what came before it. */
        attribute samples : Real[1..*];
        attribute firstSampleTimeMs : Real;
        attribute gapSamples : Integer;
        attribute newStart : Boolean;
    }

    port def TransmitterStatusPort {
        doc /* Written from the transmitter twin's side: the audio drives, the Tune levels and the
               powers of the bands, who sets the audio drive, the meters, the warnings, the result
               of a finding, why the radio cannot transmit and the wait to the next attempt at the
               radio link go out; requests for another audio drive or output power come in. The
               ShackUI uses the conjugate. */
        out attribute audioDrives : BandLevel[0..*];
        out attribute toneLevel : Integer[0..1];
        out attribute tuneLevels : BandLevel[0..*];
        out attribute txPowers : BandPower[0..*];
        out attribute levelMode : LevelMode;
        out attribute finding : Boolean;
        out attribute result : LevelResult[0..1];
        out attribute meters : MeterReadings[0..1];
        out attribute warnings : LevelWarning[0..*];
        out attribute radioNotReady : RadioNotReady[0..*];
        out attribute retryAfterMs : Integer[0..1];
        in item setAudioDrive : SetAudioDrive {
            doc /* A request for another audio drive of a band. */
        }
        in item setTxPower : SetTxPower {
            doc /* A request for another output power of a band. */
        }
    }

    item def SetAudioDrive {
        doc /* The operator's request to the transmitter twin for another audio drive of a band,
               taken while levelMode is manual; while rememberTuneLevel is on and a Tune tone plays
               on that band, for another level of the tone. */
        attribute band : String;
        attribute driveDb : Integer;
    }

    item def SetTxPower {
        doc /* The operator's request to the transmitter twin for another output power of a band. */
        attribute band : String;
        attribute powerPct : Integer;
    }

    attribute def BandLevel {
        doc /* The audio drive, or the level of a Tune tone, of one band. */
        attribute band : String;
        attribute driveDb : Integer;
    }

    attribute def BandPower {
        doc /* The output power of one band. */
        attribute band : String;
        attribute powerPct : Integer;
        assert constraint powerRange { powerPct >= 1 and powerPct <= 100 }
    }

    enum def LevelMode {
        enum manual;
        enum automatic;
    }

    enum def ALCKnown {
        doc /* Whether the radio gives its ALC, by the last reading of the meters. */
        enum unknown;
        enum available;
        enum unavailable;
    }

    enum def LevelResult {
        doc /* How a level finding ended. */
        enum levelSet;
        enum alcBeforeTarget {
            doc /* The ALC went above the ALC limit before the output power reached the power
                   target: the audio drive one step below was found ('CL-044-23'). */
        }
        enum maxWithoutALC {
            doc /* The highest audio drive reached neither the power target nor the ALC limit. */
        }
        enum noALC;
        enum highSWR;
        enum interrupted;
        enum metersNotRead;
    }

    enum def LevelWarning {
        enum alcHigh;
        enum poLow;
        enum powerNotReached {
            doc /* The last level finding ended with alcBeforeTarget ('CL-044-23'). */
        }
        enum swrHigh;
        enum swrFault;
    }

    enum def SplitOperation {
        enum noSplit {
            doc /* The radio not in split: on the dial, without a shift. WSJT-X's None. */
        }
        enum rig {
            doc /* The radio in split: on its second VFO, the dial plus the shift. WSJT-X's Rig. */
        }
        enum fakeIt {
            doc /* The radio not in split: its dial moved by the shift while it is keyed. WSJT-X's
                   Fake It. */
        }
    }

    attribute def MeterReadings {
        attribute alc : Integer[0..1];
        attribute poPct : Integer[0..1];
        attribute swrTimesTen : Integer[0..1];
    }

    attribute def AudioDrive {
        doc /* The range and the step of the audio drive, in dB below full scale, and the times of
               a reading of the meters. */
        attribute levelMinDb : Integer = -40;
        attribute levelMaxDb : Integer = 0;
        attribute stepDb : Integer = 1;
        attribute tuneReadMs : Integer = 1000;
        attribute meterReadMaxMs : Integer = 400;
    }

    attribute def LevelFinding {
        doc /* The figures of finding the audio drive with the Tune tone, and of a tone under an
               SWR fault. */
        attribute startDb : Integer = -30;
        attribute settleMs : Integer = 400;
        attribute swrFaultX10 : Integer = 30;
    }

    attribute def LevelMonitor {
        doc /* The limits of the watch of a transmission by the radio's meters, and the power
               target and the ALC limit a level finding keeps too. */
        attribute alcLimitPct : Integer = 2 {
            doc /* Just above the knee of the ALC: an IC-7300 at 40 m reaches 93 percent output
                   power at an ALC of 1.7 percent, and each further dB of drive adds about 10
                   percent ALC and 0.3 percent output power. */
        }
        attribute alcHighPct : Integer = 50;
        attribute targetPct : Integer = 90 {
            @CoderChoice { what = "the power target at 90 percent of the band's output power"; }
        }
        attribute swrHighX10 : Integer = 20;
    }

    attribute def SplitRule {
        doc /* How the shift of a split operation is found. */
        attribute shiftStepHz : Integer = 500;
        attribute toneLowHz : Integer = 1500;
    }

    port def BandChoicePort {
        doc /* Written from the slice twin's side: the station's band, the dial frequency the slice
               actually has, why the last choice was not taken, the working frequencies offered,
               what the radio can do, and whether the AudioEndpoint or the stream of the slice
               audio is there and why not go out; the operator's choice of a band or of one working
               frequency of it comes in. The controls use the conjugate. */
        out attribute band : String[0..1];
        out attribute actualDialFrequency : FrequencyValue[0..1];
        out attribute bandRefusal : BandRefusal[0..1];
        out attribute bandOffers : BandOffer[0..*] ordered;
        out attribute radioAbilities : RadioAbility[0..*];
        out attribute audioCondition : AudioCondition;
        in item chooseBand : ChooseBand {
            doc /* The operator chooses a band, or one working frequency of it, for the station. */
        }
    }

    item def ChooseBand {
        doc /* The operator's choice of a band, or of one working frequency of it, for the
               station. */
        attribute band : String {
            doc /* As ADIF writes it in lower case. */
        }
        attribute dialFrequency : FrequencyValue[0..1] {
            doc /* The working frequency chosen on the band, in whole Hz; absent, the choice is of
                   the band's own dial frequency ('CL-008-11'). */
        }
    }

    attribute def BandOffer {
        doc /* One working frequency of the station's OperatingMode, offered for the station. */
        attribute band : String;
        attribute dialFrequency : FrequencyValue {
            doc /* In whole Hz. */
        }
        attribute outsideRadio : Boolean {
            doc /* Its dialFrequency lies outside what the radio can be set to or transmit on. */
        }
        attribute desired : Boolean {
            doc /* It is the offer the slice twin keeps its slice at ('CL-008-11'). */
        }
    }

    enum def BandRefusal {
        doc /* Why a ChooseBand was not taken. */
        enum autoOn {
            doc /* Auto is on at the station ('CL-039-35'). */
        }
        enum qsoActive {
            doc /* The station's QSO is active ('CL-119-09'). */
        }
        enum onAir {
            doc /* A transmission or a Tune is on at the station ('CL-119-09'). */
        }
        enum noWorkingFrequency {
            doc /* The band has no working frequency for the station's OperatingMode, or the
                   dialFrequency named is none of that OperatingMode on that band. */
        }
        enum outsideRadio {
            doc /* The frequency chosen lies outside what the radio can be set to or transmit on.
                   */
        }
    }

    attribute def RadioMode {
        doc /* The RadioMode of a slice: its sideband, absent where the radio reports none, and
               whether the transmit audio comes from the data input. */
        attribute sideband : Sideband[0..1];
        attribute data : Boolean;
    }

    enum def Sideband {
        enum lsb;
        enum usb;
    }

    enum def RadioValue {
        doc /* The values of the radio a twin reports, in the order a setting back takes them. */
        enum radioMode;
        enum dialFrequency;
        enum split;
        enum vox;
        enum outputPower;
        enum transmitting;
    }

    enum def RadioNotReady {
        doc /* Why the radio cannot transmit. */
        enum linkMissing {
            doc /* The radio link, but for an input AudioEndpoint (audioInputMissing), is missing or
                   not yet there, or its first reading or release is not done. */
        }
        enum cannotKey {
            doc /* The radio link is there, and the radio cannot be keyed over it. */
        }
        enum audioInputMissing {
            doc /* The radio link is there, on a radio through CAT, and its input AudioEndpoint is
                   not open, so the station hears nothing; no fault ('CL-009-09'). */
        }
        enum keyNotConfirmed {
            doc /* A key or a release was not confirmed. */
        }
        enum valueNotSetBack {
            doc /* A value a twin could not set back. */
        }
        enum linkError {
            doc /* An error of the radio link that trying again cannot cure. */
        }
    }

    enum def RadioAbility {
        doc /* What a radio can do over its link. */
        enum keyOverLink;
        enum setPower;
        enum split;
        enum dataRadioMode;
        enum readALC;
        enum readPower;
        enum readSWR;
    }

    attribute def FrequencyRange {
        doc /* A range of frequencies, from its low end to its high end. */
        attribute lowHz : Integer;
        attribute highHz : Integer;
    }

    attribute def LinkTimes {
        doc /* The times of the radio link: the poll, the bound of an attempt, and the waits
               between attempts. */
        attribute pollMs : Integer = 500 {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: a poll of the radio every 500 ms "
                    + "(PollingTransceiver::do_post_start)";
            }
        }
        attribute connectMaxMs : Integer = 5000;
        attribute firstRetrySeconds : Integer = 1;
        attribute maxRetrySeconds : Integer = 8;
    }

    attribute def KeyingLimits {
        doc /* switchMaxMs bounds a key or a release with its readings, and the readbacks of a value
               set. switchSettleMs is the wait before each reading of a key or a release and before
               a readback is made again. closingReleaseMaxMs bounds the release before the radio
               link is closed and, while the radio controller is closing, then the
               setting back of a shifted dial, each, and in these and in the close of the link each
               answer of the radio, where the time Hamlib gives the model is longer ('CL-008-06',
               'CL-008-09', 'CL-008-13', 'CL-044-09'). */
        attribute switchMaxMs : Integer = 1000;
        attribute switchSettleMs : Integer = 100 {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: TransceiverBase::set, 100 ms "
                    + "after the PTT command, since some rigs take no CAT command while they "
                    + "switch";
            }
        }
        attribute closingReleaseMaxMs : Integer = 250;
    }

    attribute def RadioModeLimits {
        doc /* radioPassbandHz is the passband width a radio through CAT is given with every
               RadioMode set on it, of a slice and of its second VFO ('CL-044-09'). */
        attribute radioPassbandHz : Integer = 3000;
    }

    port def CatPort {
        doc /* Written from the radio's side: what the radio is and can do, its slices, the slice
               that has the transmitter, whether it transmits, its VOX, its output power and its
               meters go out; the values the twins set, the slices the radio controller opens and
               closes, the key and its release come in. A value the radio has not reported or does
               not have is absent. The radio controller uses the conjugate. */
        out attribute model : String[0..1] {
            doc /* The radio's model, as the radio announces or answers it. */
        }
        out attribute abilities : RadioAbility[0..*];
        out attribute dialRange : FrequencyRange[0..1];
        out attribute txRanges : FrequencyRange[0..*];
        port slices : CatSlicePort[1..*];
        in attribute transmitterSliceSet : String[0..1] {
            doc /* The letter of the slice the transmitter twin moves the transmitter to. */
        }
        out attribute transmitterSliceReported : String[0..1] {
            doc /* The letter of the slice that has the transmitter; absent while none has it. */
        }
        out attribute transmitting : Boolean[0..1];
        in attribute voxSet : Boolean;
        out attribute voxReported : Boolean[0..1];
        in attribute powerPctSet : Integer[0..1];
        out attribute powerPctReported : Integer[0..1];
        out attribute meters : MeterReadings[0..1];
        in item openSlice : OpenSlice;
        in item closeSlice : CloseSlice;
        in item key : KeyRadio;
        in item release : ReleaseRadio;
    }

    port def CatSlicePort {
        doc /* One slice of the radio at its CatPort, written from the radio's side: its letter and
               what it has go out, a value not reported absent; what the twins set comes in. */
        out attribute letter : String;
        in attribute dialFrequencySet : FrequencyValue[0..1];
        out attribute dialFrequencyReported : FrequencyValue[0..1];
        in attribute radioModeSet : RadioMode;
        in attribute passbandSet : Integer[0..1] {
            doc /* The passband width in Hz set with a RadioMode of the slice or of its second VFO;
                   absent where the RadioMode is set without one, and the radio keeps its width.
                   It is not reported. */
        }
        out attribute radioModeReported : RadioMode[0..1];
        in attribute splitSet : Boolean;
        out attribute splitReported : Boolean[0..1];
        in attribute secondVFOSet : FrequencyValue[0..1] {
            doc /* The frequency of the slice's second VFO in a split operation. */
        }
        out attribute secondVFOReported : FrequencyValue[0..1];
    }

    item def OpenSlice {
        doc /* The radio controller opens a slice; the radio gives it its letter. */
    }

    item def CloseSlice {
        doc /* The radio controller closes a slice of the shack. */
        attribute letter : String;
    }

    item def KeyRadio {
        doc /* The transmitter twin keys the radio. */
    }

    item def ReleaseRadio {
        doc /* The transmitter twin releases the radio. */
    }

    connection def CatLink :> RadioControlCarrier {
        @ImplementedIn {
            module = "crates/radiocontroller/src/link/cat.rs; "
                + "crates/radiocontroller/src/hamlib.rs; "
                + "crates/radiocontroller/src/serial_ports.rs; "
                + "crates/radiocontroller/src/windows_serial_ports.rs; "
                + "crates/radiocontroller/src/link/flex.rs; crates/hamlib/src/lib.rs; "
                + "crates/hamlib/src/ffi.rs; crates/hamlib/src/rig.rs; "
                + "crates/hamlib/src/caps_shim.c";
        }
        doc /* The one control link between the radio controller and the radio, carried by CAT for
               a radio through CAT and by the FlexRadioAPI for a FlexRadio. On a FlexRadio it is
               one session, which also sets up the DAX receive streams of the shack's slices. */
        end controller : ~CatPort :>> shackSide;
        end radio : CatPort :>> farSide;
        attribute sessionLife : SessionLife;
        attribute sliceMode : SliceMode;
        attribute serialPorts : SerialPortEntry[0..*] ordered {
            doc /* The serial ports of the shack's PC as the last reading for a search or an
                   attempt gave them ('CL-044-22'); empty while they could not be read. */
        }
        attribute failedReadings : Integer = 3 {
            doc /* The number of failed readings in a row that ends the link of a radio through CAT
                   ('CL-008-06'). */
        }
        attribute radioLinkLog {
            doc /* The file of the radio link log and its size ('CL-008-21'). */
            attribute fileName : String = "radio-link.log";
            attribute rotateBytes : Integer = 4194304;
        }
    }

    attribute def SerialPortEntry {
        doc /* One serial port of the shack's PC as the PC gives it ('CL-044-22'): its name COMn
               and its number n, its friendly name and its USB vendor and product, these three each
               where the PC gives it, its container and its USB parent. */
        attribute name : String;
        attribute number : Integer;
        attribute friendlyName : String[0..1];
        attribute usbVendor : String[0..1] {
            doc /* The USB vendor id as four hexadecimal digits ('10C4'); letter case carries no
                   meaning. */
        }
        attribute usbProduct : String[0..1] {
            doc /* The USB product id as four hexadecimal digits; letter case carries no meaning.
                   */
        }
        attribute container : String[0..1] {
            doc /* The port's container, present and absent as RadioPlace::container. */
        }
        attribute usbParent : String[0..1] {
            doc /* The port's USB parent, present and absent as RadioPlace::usbParent. */
        }
    }

    attribute def HamlibRig {
        doc /* One rig the Hamlib the radio controller links registers, as Hamlib registers it. */
        attribute manufacturer : String {
            doc /* Hamlib's manufacturer name of the rig. */
        }
        attribute modelName : String {
            doc /* Hamlib's model name of the rig. */
        }
        attribute onSerialPort : Boolean {
            doc /* Hamlib's port type of the rig is serial (RIG_PORT_SERIAL). */
        }
    }

    enum def SessionEnd {
        doc /* How an attempt or a session over the FlexRadioAPI ends ('CL-013-01',
               'CL-013-02'). */
        enum discoveryUnavailable;
        enum radioNotFound;
        enum severalRadios;
        enum capacityClients;
        enum transportLost;
        enum incompatibleAPI;
        enum radioRefused;
        enum timeout;
        enum protocolError;
        enum resourceLost;
    }

    port def AudioPacketPort {
        doc /* Written from the slice's side: the AudioPackets of its audio go out. The slice twin
               uses the conjugate. */
        out item audioPacket : AudioPacket;
    }

    connection def SliceAudioLink :> AudioCarrier {
        @ImplementedIn {
            module = "crates/radiocontroller/src/input.rs; "
                + "crates/radiocontroller/src/slice_audio.rs";
        }
        doc /* The audio of one slice to its slice twin, as AudioPackets: carried by the input
               AudioEndpoint of a SoundDevice for a radio through CAT, and by the slice's DAX
               receive stream for a FlexRadio. */
        end slice : AudioPacketPort :>> farSide;
        end sliceTwin : ~AudioPacketPort :>> shackSide;
        attribute reopenWait : ReopenWait;
        attribute streamIntake : StreamIntake;
    }

    port def AudioFramePort {
        doc /* Written from the transmitter twin's side: the frames it plays go out. The radio's
               transmitter uses the conjugate. */
        out item audioFrames : AudioFrames;
    }

    item def AudioFrames {
        doc /* Frames of the audio the transmitter twin plays; each sample goes to every channel of
               the output AudioEndpoint. */
        attribute samples : Real[1..*];
    }

    connection def TransmitterAudioLink :> AudioCarrier {
        @ImplementedIn {
            module = "crates/radiocontroller/src/output.rs";
        }
        doc /* The audio of the transmitter twin to the radio's transmitter, as frames: carried by
               the output AudioEndpoint of a SoundDevice for a radio through CAT; on a FlexRadio
               as 'CL-013-09' says. */
        end transmitterTwin : AudioFramePort :>> shackSide;
        end transmitter : ~AudioFramePort :>> farSide;
        attribute reopenWait : ReopenWait;
        attribute outputLimits : OutputLimits;
    }

    attribute def ReopenWait {
        doc /* The wait before a missing AudioEndpoint is opened again: firstRetryMs after the
               first failure in a row, twice as long after each further one, at most maxRetryMs.
               The row starts anew when the AudioEndpoint opens and when another or none is
               named. */
        attribute firstRetryMs : Integer = 1000;
        attribute maxRetryMs : Integer = 8000;
    }

    attribute def OutputLimits {
        doc /* The rate of the output AudioEndpoint, its time limits and the silence written ahead
               of it; openMaxMs also bounds a Tune check's wait for the input AudioEndpoint
               ('CL-009-11'). */
        attribute sampleRateHz : Integer = 48000;
        attribute openMaxMs : Integer = 1000;
        attribute stallMs : Integer = 500;
        attribute silencePrefillMs : Integer = 20;
    }

    attribute def StreamIntake {
        doc /* The values of a DAX receive stream given to the slice twin. */
        attribute rateHz : Integer = 48000;
        attribute channels : Integer = 2;
        attribute reorderPackets : Integer = 5;
        attribute unknownGapMs : Integer = 200;
    }

    attribute def SessionLife {
        doc /* The times and the version of a session over the FlexRadioAPI. */
        attribute stepSeconds : Integer = 5;
        attribute listenSeconds : Integer = 3;
        attribute keepAliveSeconds : Integer = 5;
        attribute admittedVersion : String = "1.4.0.0";
    }

    attribute def SliceMode {
        doc /* The mode of a FlexRadio's slice that FT8 and FT4 need, by the FlexRadioAPI's
               name. */
        attribute sliceMode : String = "DIGU";
    }

    attribute def CaptureStream {
        doc /* The rate and the limits of the slice audio the slice twin makes. */
        attribute rateHz : Integer = 12000;
        attribute passbandHighHz : Integer = 3500;
        attribute passbandRippleDb : Real = 0.1;
        attribute stopbandLowHz : Integer = 5500;
        attribute stopbandDb : Integer = 60;
        attribute queueMs : Integer = 500;
        attribute glitchToleranceMs : Integer = 2;
        attribute blockSamplesMax : Integer = 240;
    }

    attribute def CaptureClock {
        doc /* The limit of the tie of the slice audio to the PC clock. */
        attribute reanchorMs : Integer = 50;
    }
}
