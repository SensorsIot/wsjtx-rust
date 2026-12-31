package WsjtRustRadioController {
    doc /* The radio controller of the shack, the digital twin of its radio. */
    private import ScalarValues::Integer;
    private import ScalarValues::Boolean;
    private import ScalarValues::Real;
    private import ScalarValues::String;
    private import ISQ::FrequencyValue;
    private import SequenceFunctions::size;
    private import WstxMarks::*;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustSettings::WorkingFrequency;
    private import WsjtRustSettings::RadioChoice;
    private import WsjtRustSettings::RadioPlace;
    private import WsjtRustSettings::StationRecord;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustQSO::QSO::Activity;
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
        port settingsPort : ~SettingsPort;
        port radioHaltPort : RadioHaltPort;
        port catPort : ~CatPort;
        part sliceTwins : SliceTwin[1..6] {
            doc /* One slice twin for each station, with the station's letter. */
        }
        port radioControllerPort : RadioControllerPort;
        attribute shackInService : Boolean {
            doc /* The shack starts control when it enters service. */
        }
        attribute radioFound : RadioChoice[0..1] {
            doc /* Last search result, absent if the search found nothing ('CL-044-15'). */
        }
        attribute radioDiffers : Boolean {
            doc /* The discovered model or kind differs from the selection. */
        }
        attribute noRadio : Boolean {
            doc /* The shack has neither a selection nor a discovery. */
        }
        attribute slicesLost : String[0..6] {
            doc /* Lost slice letters awaiting the operator's answer. */
        }
        attribute slicesOffered : Integer {
            doc /* Number of stations the shack can offer. */
        }
        attribute hamlibRigs : HamlibRig[0..*] ordered {
            doc /* The linked Hamlib catalogue in registration order for settings. */
        }
        attribute radioPlace : RadioPlace[0..1] {
            doc /* The attachment for matching audio devices ('CL-044-24'). */
        }
        bind radioControllerPort.radioFound = radioFound;
        bind radioControllerPort.radioDiffers = radioDiffers;
        bind radioControllerPort.slicesOffered = slicesOffered;
        bind radioControllerPort.noRadio = noRadio;
        bind radioControllerPort.slicesLost = slicesLost;
        attribute attachedLetters : String[0..6];
        assert constraint attachedLettersGiven {
            attachedLetters == sliceTwins
                ->ControlFunctions::select { in t : SliceTwin; t.attached and t.sliceLive }
                ->ControlFunctions::collect { in t : SliceTwin; t.letter }
        }
        bind radioControllerPort.attachedLetters = attachedLetters;
        part transmitterTwin : TransmitterTwin {
            ref part :>> currentSlice :> sliceTwins;
        }
        connection inputBreaks connect [1..6] sliceTwins.inputBreakPort
            to [1] transmitterTwin.inputBreakPort {
            doc /* Each slice twin tells the transmitter twin each break Windows reports in the
                   sound its slice receives. */
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute retryAfterMs : Integer[0..1] {
            doc /* The length of the current retry wait in milliseconds, absent outside a wait.
                 It does not count down. */
        }
        attribute linkClosed : Boolean {
            doc /* The shack waits for this indication of closure at shutdown. */
        }
        attribute abilities : RadioAbility[0..*] {
            doc /* Abilities of the last radio to answer. */
        }
        attribute dialRange : FrequencyRange[0..1] {
            doc /* The span of the reported receive ranges, absent without any. */
        }
        attribute txRanges : FrequencyRange[0..*] {
            doc /* The reported transmit ranges, empty if none are known. */
        }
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
    }

    part def SliceTwin {
        port stationPort : ~SlicePort;
        port sliceAudioPort : SliceAudioPort;
        port audioPacketPort : ~AudioPacketPort;
        port bandChoicePort : BandChoicePort;
        port sliceTwinTimePort : ~SliceTwinTimePort;
        port inputBreakPort : InputBreakPort {
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute letter : String;
        bind letter = stationPort.letter;
        attribute attached : Boolean {
            doc /* A shack slice with this letter is attached. */
        }
        attribute sliceLive : Boolean {
            doc /* The station can use this slice ('CL-008-04'). */
        }
        bind sliceAudioPort.sliceLive = sliceLive;
        attribute split : SplitOperation;
        attribute workingFrequencies : WorkingFrequency[*] ordered;
        attribute stationRecords : StationRecord[0..6];
        attribute band : String[0..1] {
            doc /* The lower-case ADIF band shared with the station, absent before a band is
                 available. */
        }
        attribute bandRefusal : BandRefusal[0..1] {
            doc /* Reason for the last refused choice, cleared by a successful choice. */
        }
        attribute bandOffers : BandOffer[0..*] ordered;
        attribute radioAbilities : RadioAbility[0..*];
        attribute dialRange : FrequencyRange[0..1];
        attribute txRanges : FrequencyRange[0..*];
        attribute desiredDialFrequency : FrequencyValue[0..1] {
            doc /* The target for this station, absent without a band. */
        }
        attribute actualDialFrequency : FrequencyValue[0..1] {
            doc /* Last reported dial excluding a temporary shift ('CL-008-13'). */
        }
        attribute actualAttenuatorDb : Integer[0..1] {
            doc /* The radio's last report ('CL-008-22'). */
        }
        attribute attenuatorRefusal : AttenuatorRefusal[0..1] {
            doc /* Of the last SetAttenuator, cleared by the next one. */
        }
        attribute actualPreamp : Integer[0..1] {
            doc /* The radio's last report ('CL-008-22'). */
        }
        attribute desiredRadioMode : RadioMode {
            doc /* USB with data for FT8 and FT4. */
        }
        attribute actualRadioMode : RadioMode[0..1];
        attribute actualSplit : Boolean[0..1];
        attribute valueNotSetBack : Boolean {
            doc /* A correction fault specific to this slice. */
        }
        attribute transmitterKeyed : Boolean {
            doc /* The radio may be keyed for this slice. A closed link cannot establish whether
                 the radio is still transmitting. */
        }
        attribute transmitterRequested : Boolean {
            doc /* This station has a pending Tune check or an approval. */
        }
        attribute inputAudioEndpoint : String[0..1];
        attribute audioCondition : AudioCondition;
        assert constraint audioReadyGiven {
            sliceAudioPort.audioReady
                == (audioCondition == AudioCondition::audioRunning and sliceLive)
        }
        bind sliceAudioPort.actualDialFrequency = actualDialFrequency;
        bind stationPort.band = band;
        bind bandChoicePort.band = band;
        bind bandChoicePort.actualDialFrequency = actualDialFrequency;
        bind bandChoicePort.actualAttenuatorDb = actualAttenuatorDb;
        bind bandChoicePort.attenuatorRefusal = attenuatorRefusal;
        bind bandChoicePort.actualPreamp = actualPreamp;
        bind bandChoicePort.bandRefusal = bandRefusal;
        bind bandChoicePort.bandOffers = bandOffers;
        bind bandChoicePort.radioAbilities = radioAbilities;
        bind bandChoicePort.audioCondition = audioCondition;
        bind bandChoicePort.valueNotSetBack = valueNotSetBack;
    }

    part def TransmitterTwin {
        ref part currentSlice : SliceTwin[0..1] {
            doc /* The attached slice holding the transmitter, if known. */
        }
        port transmitterSlicePort : ~TransmitterSlicePort[1..6];
        port transmissionAudioPort : ~TransmissionAudioPort[1..6];
        port transmitterStatusPort : TransmitterStatusPort;
        port audioFramePort : AudioFramePort;
        port inputBreakPort : ~InputBreakPort[1..6] {
            @BuildStatus { build = BuildProgress::built; }
        }
        port journalPort : AudioJournalPort {
            @BuildStatus { build = BuildProgress::built; }
        }

        attribute audioDrives : BandLevel[0..*] {
            doc /* One drive per band with an entry, shared by the stations. */
        }
        attribute commonAudioDrive : Integer {
            doc /* The drive a band inherits when it has no entry. */
        }
        attribute toneLevel : Integer[0..1] {
            doc /* The current Tune level, absent without a tone. */
        }
        attribute tuneLevels : BandLevel[0..*] {
            doc /* Separate Tune levels by band when enabled. */
        }
        attribute txPowers : BandPower[0..*] {
            doc /* The effective band powers, including defaults. */
        }
        attribute workingFrequencies : WorkingFrequency[*] ordered;
        attribute rememberTuneLevel : Boolean;
        attribute keptAudioDrives : BandLevel[0..*];
        attribute keptTuneLevels : BandLevel[0..*];
        attribute keptTxPowers : BandPower[0..*];
        attribute keptCommonAudioDrive : Integer;
        attribute levelMode : LevelMode;
        attribute finding : Boolean;
        attribute result : LevelResult[0..1] {
            doc /* The last finding across bands, absent before a result, during finding and
                 after an accepted manual change. */
        }
        attribute meters : MeterReadings[0..1] {
            doc /* Last successful reading, absent until one succeeds. */
        }
        attribute meterReadFailed : Boolean;
        attribute warnings : LevelWarning[0..*];
        attribute transmitting : Boolean[0..1] {
            doc /* Last PTT report, absent until the first reading on a new link. */
        }
        attribute actualVox : Boolean[0..1];
        attribute actualPowerPct : Integer[0..1];
        attribute radioNotReady : RadioNotReady[0..*] {
            doc /* All current radio-wide reasons. The slice reports its own correction fault. */
        }
        attribute retryAfterMs : Integer[0..1];
        attribute outputAudioEndpoint : String[0..1];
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
    }

    port def RadioHaltPort {
        doc /* The controller reports causes to the shack and receives its halt order. */
        out item haltCauseSeen : HaltCauseSeen;
        in item haltTransmitter : HaltTransmitter;
    }

    item def HaltCauseSeen {
        doc /* The controller has already acted on this cause. */
        attribute haltCause : HaltCause;
    }

    item def HaltTransmitter {
        doc /* The shack orders release at emergency halt and shutdown. */
    }

    enum def HaltCause {
        enum operatorAsked {
            doc /* The operator requested an emergency halt. */
        }
        enum radioDiffers {
            doc /* A twin cannot restore a radio setting. */
        }
        enum radioError {
            doc /* An unconfirmed switch or an unrecoverable link error. */
        }
        enum swrFault;
    }

    port def SlicePort {
        doc /* The station supplies the conditions for the band offers and a band choice and
             receives its band. */
        out attribute letter : String;
        out attribute operatingMode : OperatingMode;
        out attribute activityInForce : Activity;
        out attribute autoOn : Boolean;
        out attribute qsoActive : Boolean;
        in attribute band : String[0..1];
    }

    port def SliceAudioPort {
        doc /* Receive takes the station's slice status, dial and audio. */
        out attribute sliceLive : Boolean;
        out attribute audioReady : Boolean;
        out attribute actualDialFrequency : FrequencyValue[0..1] {
            doc /* The last reported dial reaches the QSO through Receive. */
        }
        out item audioBlock : AudioBlock;
    }

    port def RadioControllerPort {
        doc /* The ShackUI displays the search and slice status and returns the operator's
             decision. */
        out attribute radioFound : RadioChoice[0..1];
        out attribute radioDiffers : Boolean;
        out attribute slicesOffered : Integer;
        out attribute attachedLetters : String[0..6];
        out attribute noRadio : Boolean;
        out attribute slicesLost : String[0..6];
        in item sliceLostAnswer : SliceLostAnswer;
    }

    item def SliceLostAnswer {
        doc /* An answer for the lost slice with this letter ('CL-008-04'). */
        attribute letter : String;
        attribute openNew : Boolean;
    }

    enum def AudioCondition {
        enum audioRunning {
            doc /* An open input, even without buffers, or an available DAX stream. */
        }
        enum audioOpening {
            doc /* The input or stream is opening. */
        }
        enum audioMissing {
            doc /* No stream is available, including during retry or without a DAX channel. */
        }
        enum audioRefused {
            doc /* The input refused its format and has not begun another opening. */
        }
        enum noAudioEndpoint {
            doc /* CAT has no selected input. */
        }
    }

    item def AudioPacket {
        doc /* One delivery of interleaved samples at full scale 1, with silent frames given as
             zeros. The first frame's arrival on the shack time clock is absent when the carrier
             marks its time invalid. */
        attribute samples : Real[0..*];
        attribute firstFrame : Integer;
        attribute arrivalTimeMs : Real[0..1];
        attribute silent : Boolean;
        attribute discontinuity : Boolean;
    }

    item def AudioBlock {
        doc /* Mono at 12 kHz, full scale 1. The time is that of the first sample and the gap
             counts missing samples before it. */
        attribute samples : Real[1..*];
        attribute firstSampleTimeMs : Real;
        attribute gapSamples : Integer;
        attribute newStart : Boolean;
    }

    port def TransmitterStatusPort {
        doc /* The ShackUI reads these values and requests changes by band. */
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
        in item setAudioDrive : SetAudioDrive;
        in item setTxPower : SetTxPower;
    }

    item def SetAudioDrive {
        doc /* A manual drive or Tune level in whole dB relative to full scale ('CL-044-12'). */
        attribute band : String;
        attribute driveDb : Integer;
    }

    item def SetTxPower {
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

    enum def LevelResult {
        doc /* Outcome of the request to find a drive ('CL-044-23'). */
        enum levelSet;
        enum alcBeforeTarget;
        enum maxWithoutALC;
        enum noALC;
        enum highSWR;
        enum interrupted;
        enum metersNotRead;
    }

    enum def LevelWarning {
        enum alcHigh;
        enum poLow;
        enum powerNotReached;
        enum swrHigh;
        enum swrFault;
    }

    enum def SplitOperation {
        enum noSplit {
            doc /* Transmit on the dial without a shift. */
        }
        enum rig {
            doc /* Transmit on the second VFO at the dial plus the shift. */
        }
        enum fakeIt {
            doc /* Move the main dial temporarily for transmission. */
        }
    }

    attribute def MeterReadings {
        doc /* ALC and power in whole percent, SWR in tenths. A missing meter has no value. */
        attribute alc : Integer[0..1];
        attribute poPct : Integer[0..1];
        attribute swrTimesTen : Integer[0..1];
    }

    attribute def AudioDrive {
        doc /* The whole dB range shared with settings, relative to full scale. */
        attribute levelMinDb : Integer = -40;
        attribute levelMaxDb : Integer = 0;
    }

    port def BandChoicePort {
        doc /* The station controls offer working frequencies, send the operator's choice of a band
             or a dial frequency or his request to switch the attenuator, and report the outcome
             and the slice's condition. */
        out attribute band : String[0..1];
        out attribute actualDialFrequency : FrequencyValue[0..1];
        out attribute actualAttenuatorDb : Integer[0..1] {
            doc /* As CatSlicePort::attenuatorDbReported. */
        }
        out attribute attenuatorRefusal : AttenuatorRefusal[0..1];
        out attribute actualPreamp : Integer[0..1] {
            doc /* As CatSlicePort::preampReported. */
        }
        out attribute bandRefusal : BandRefusal[0..1];
        out attribute bandOffers : BandOffer[0..*] ordered;
        out attribute radioAbilities : RadioAbility[0..*];
        out attribute audioCondition : AudioCondition;
        out attribute valueNotSetBack : Boolean {
            doc /* As SliceTwin::valueNotSetBack. */
        }
        in item chooseBand : ChooseBand;
        in item setAttenuator : SetAttenuator;
    }

    item def SetAttenuator {
        doc /* The operator's request to switch the attenuator. It names the wanted end, so that a
             repeated request asks for the same again. */
        attribute on : Boolean {
            doc /* True for the smallest step the radio's model has, false for off. */
        }
    }

    enum def AttenuatorRefusal {
        doc /* Why a SetAttenuator was not carried out. */
        enum noLink {
            doc /* There is no link to the radio, or it was lost before the request was carried
                 out. */
        }
        enum notTaken {
            doc /* The radio refused it, cannot do it, did not answer or did not confirm it by the
                 readback. */
        }
    }

    item def ChooseBand {
        doc /* The operator's choice of a band, of a dial frequency or of both together, for the
               station ('CL-008-11'). */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
        attribute band : String[0..1] {
            doc /* As ADIF writes it in lower case; absent, it follows from dialFrequency. */
        }
        attribute dialFrequency : FrequencyValue[0..1] {
            doc /* In whole Hz; absent, the choice is of the band's usual frequency. */
        }
        assert constraint somethingChosen { size(band) + size(dialFrequency) >= 1 }
    }

    attribute def BandOffer {
        doc /* One working frequency of the station's OperatingMode, offered for the station. */
        attribute band : String;
        attribute dialFrequency : FrequencyValue {
            doc /* In whole Hz. */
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
            doc /* The transmitter is requested or may be keyed for this station. */
        }
        enum noWorkingFrequency {
            doc /* No dialFrequency is named and the band has no usual frequency. */
        }
        enum outsideBand {
            doc /* The dialFrequency named is no working frequency of the station's OperatingMode
                   and does not lie, with all the station can send there, inside one amateur band,
                   or it does not lie inside the band named beside it. */
            @BuildStatus { build = BuildProgress::planned; }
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

    enum def RadioNotReady {
        doc /* Why the radio cannot transmit. */
        enum linkMissing {
            doc /* Control or initial release confirmation is missing. */
        }
        enum cannotKey {
            doc /* The radio link is there, and the radio cannot be keyed over it. */
        }
        enum audioInputMissing {
            doc /* On CAT the input is missing, opening or unselected. */
        }
        enum audioOutputMissing {
            doc /* On CAT the link is there, and the output is missing, opening or unselected. */
        }
        enum keyNotConfirmed {
            doc /* A key or a release was not confirmed. */
        }
        enum valueNotSetBack {
            doc /* A transmitter setting could not be restored. */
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
    }

    attribute def FrequencyRange {
        doc /* A range of frequencies, from its low end to its high end. */
        attribute lowHz : Integer;
        attribute highHz : Integer;
    }

    port def CatPort {
        doc /* The radio reports only available values. The controller requests changes through
             the conjugate port. */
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
        doc /* Slice controls and readbacks, absent where unreported. */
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
        out attribute attenuatorDbReported : Integer[0..1] {
            doc /* The attenuator in whole dB, 0 while it is off. */
        }
        in item setAttenuator : SetAttenuator;
        out attribute preampReported : Integer[0..1] {
            doc /* The preamp by its number at the radio, 0 while it is off. */
        }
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
        doc /* CAT carries control for a serial radio. A FlexRadio session also sets up the DAX
             receive streams. */
        end controller : ~CatPort :>> shackSide;
        end radio : CatPort :>> farSide;
        attribute serialPorts : SerialPortEntry[0..*] ordered {
            doc /* The last serial port enumeration, empty on failure. */
        }
    }

    attribute def SerialPortEntry {
        doc /* A port and its available device identity. */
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
        attribute manufacturer : String;
        attribute modelName : String;
        attribute onSerialPort : Boolean {
            doc /* Hamlib's port type of the rig is serial (RIG_PORT_SERIAL). */
        }
    }

    port def AudioPacketPort {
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
    }

    port def AudioFramePort {
        out item audioFrames : AudioFrames;
    }

    item def AudioFrames {
        doc /* Frames of the audio the transmitter twin plays; each sample goes to every channel of
               the output AudioEndpoint. */
        attribute samples : Real[1..*];
    }

    port def InputBreakPort {
        doc /* Written from the slice twin's side: each break Windows reports in the sound its slice
               receives goes out ('CL-009-19'). The transmitter twin uses the conjugate, one port
               for each slice twin. */
        @BuildStatus { build = BuildProgress::built; }
        out item inputBreak : InputBreak;
    }

    item def InputBreak {
        doc /* Windows has reported one break in the sound received from the radio. */
        @BuildStatus { build = BuildProgress::built; }
    }

    port def AudioJournalPort {
        doc /* Written from the transmitter twin's side: each break in the sound of a transmission
               goes out, for the journal ('CL-009-18'). The shack uses the conjugate. */
        @BuildStatus { build = BuildProgress::built; }
        out item audioBreak : AudioBreak;
    }

    item def AudioBreak {
        doc /* One break in the sound of a transmission. */
        @BuildStatus { build = BuildProgress::built; }
        attribute stationLetter : String {
            doc /* The station whose transmission it was. */
        }
        attribute kind : AudioBreakKind;
    }

    enum def AudioBreakKind {
        doc /* Where a break in the sound of a transmission was found ('CL-009-18'). */
        @BuildStatus { build = BuildProgress::built; }
        enum inProgram;
        enum reportedByWindows;
    }

    connection def TransmitterAudioLink :> AudioCarrier {
        @ImplementedIn {
            module = "crates/radiocontroller/src/output.rs";
        }
        doc /* The path to the CAT radio's output AudioEndpoint. FlexRadio transmission is
             planned ('CL-013-09'). */
        end transmitterTwin : AudioFramePort :>> shackSide;
        end transmitter : ~AudioFramePort :>> farSide;
    }
}
