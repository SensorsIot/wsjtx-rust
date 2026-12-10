package WstxRadioControl {
    private import WstxTerms::Records;
    private import WstxTerms::Config;
    private import WstxTerms::Status;
    private import WstxTerms::Failure;
    private import WstxTerms::Refusal;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import WstxTerms::Command;
    private import WstxTerms::Directive;
    private import WstxTerms::Context;
    private import ScalarValues::*;
    private import WstxRadioProperties::RadioMode;
    private import WstxRadioProperties::AGC;
    private import WstxRadioProperties::Setting;
    private import WstxCat::CATPacket;
    private import WstxKeying::RadioReadiness;
    private import WstxKeying::SplitOperation;
    private import WstxTransmitControl::StationOperatingMode;
    private import WstxStationCommands::StationRunEnds;
    private import WstxStationCommands::NewAttempt;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelNotes::FollowsSource;

    doc /* The configuration and the records of radio control; what the supervisor
         gives radio control and what radio control reports; and the access of radio
         control to the serial ports through the CAT adapter. */

    enum def ControlMode {
        doc /* How OwnStation controls its radio: not at all, or by CAT. */
        enum disabled;
        enum cat;
    }
    enum def PTTMode {
        doc /* How OwnStation switches its radio to transmit: not at all, or by CAT. No
             serial line keys the radio (WstxCat::SerialLine). A radio keyed when its
             connection ends stays keyed until a later connection releases it
             (WstxCatControl::'CL-008-09') or its own time-out timer ends the transmission;
             the station does not set that timer. */
        enum disabled;
        enum cat;
    }
    attribute def RadioPlace {
        doc /* Where the serial port of the profile's radio is attached to the PC, for the
             AudioEndpoints of the same radio (WstxEndpoints::'CL-044-07' says when an
             AudioEndpoint is at that place). */
        attribute model : String[0..1] {
            doc /* The name of the radio at that place: of the profile's radio (RigModel::name)
                 in PlaceAnswer, of the radio found in RadioDiscovered; absent for an identity
                 that has no name. */ }
        attribute container : String[0..1] { doc /* PortEntry::container of the port. */ }
        attribute usbParent : String[0..1] { doc /* PortEntry::usbParent of the port. */ }
    }
    attribute def ControlSelection {
        doc /* How the operator wants the radio of the station controlled. It is intent:
             it says nothing of whether the radio is there.
             The radio and the endpoint are absent exactly when the ControlMode is disabled.
             With the ControlMode cat the endpoint is a text of 1 to 256 bytes without
             control characters.
             PTT by CAT needs the ControlMode cat. */
        attribute controlMode : ControlMode = ControlMode::disabled {
            doc /* The ControlMode. disabled: the station controls no radio. cat: it
                 keeps a connection to the radio of the endpoint, reads it and sets
                 it. */ }
        attribute rigModel : RigModel[0..1] {
            doc /* The radio the operator has chosen, as in WSJT-X. */ }
        attribute endpoint : String[0..1] {
            doc /* The CAT port: the serial port, the rate and the address of the radio
                 the station connects to. */ }
        attribute ptt : PTTMode = PTTMode::disabled {
            doc /* The PTT method. disabled: the station cannot transmit. cat: Tx control keys the
                 radio over the radio connection. */ }
    }
    attribute def RigModel {
        doc /* A radio of Hamlib's list of radios. Radio control offers the radios its
             catalogue has a connection for; each has its rules of connection and its held
             settings in its own elements (the IC-7300:
             IC7300RigModel, IC7300ConnectionRules, IC7300Menu, and its family's search
             CIVSearch). */
        attribute id : String { doc /* The catalogue's name of the radio: icom.ic7300. */ }
        attribute hamlibModel : Integer {
            doc /* Hamlib's number of the radio: 3073 for the IC-7300. */ }
        attribute name : String {
            doc /* The radio's name as the operator sees it: IC-7300. */ }
        attribute abilities : RadioAbility[0..*] {
            doc /* What the radio can do over CAT, as its element gives it from the radio's
                 source: Hamlib's capabilities of the radio at the version its element names,
                 or the radio's manual (IC7300RigModel). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute txRanges : FrequencyRange[1..*] {
            doc /* The frequencies the radio transmits on, as its element gives them from the
                 radio's source. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute dialRange : FrequencyRange {
            doc /* The frequencies the station reads from the radio and sets on it, as its
                 element gives them from the radio's source. A frequency outside them is
                 refused before anything is sent, and an answer outside them is not a
                 frequency. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute held : HeldSetting[0..*] ordered {
            doc /* The settings of the radio that radio control can set and read back and
                 keeps on the radio (WstxRadioSetup::'CL-044-10'), in the order of a
                 restore. */ }
    }
    attribute def IC7300RigModel :> RigModel {
        doc /* The catalogue entry of the radio icom.ic7300.
             The RadioMode for FT8 and FT4: USB with filter 1, and its data on with
             filter 1.
             rfPower is the RF POWER level from 0 to 255 for 0 to 100 percent. The RF POWER
             level of a percent is the percent times 255 / 100, rounded to the nearest whole
             level, a half up; the power is as set when the level read is that of the
             wanted percent. PowerReading::pct is the level read times 100 / 255, rounded to
             the nearest whole percent, a half up.
             The meters, from the radio's count of 0 to 255, in the units of
             WstxKeying::MeterReadings. The SWR, as ten times the ratio, is 10 at the count 0,
             15 at 48, 20 at 80 and 30 at 120, linear between two neighbouring points and on
             above 120 with the slope from 80 to 120 (4 counts for 1), rounded down to a whole
             number; so it is 30 or more exactly from the count 120, the source's SWR of 3.0.
             The output power is 0 percent at 0, 50 at 143 and 100 at 213, linear between
             them and on above 213 with the slope from 143 to 213, rounded down to a whole
             percent. The ALC is 0 percent at 0 and 100 at 120, the end of the zone the meter
             marks, linear and on above 120, rounded to the nearest whole percent, a half
             up. */
        @FollowsSource {
            reference = "Icom IC-7300 Full Manual A7292-4EX-12a, section 19, CI-V command "
                + "table; section 16, frequency coverage of the transmitter";
        }
        attribute :>> id = "icom.ic7300";
        attribute :>> hamlibModel = 3073;
        attribute :>> name = "IC-7300";
        attribute :>> abilities = (RadioAbility::keyOverCAT, RadioAbility::setPower,
            RadioAbility::split, RadioAbility::setAGC, RadioAbility::dataRadioMode,
            RadioAbility::readALC, RadioAbility::readPower, RadioAbility::readSWR) {
            doc /* All eight, by the commands of the radio's source. */ }
        attribute :>> txRanges = (tx160m, tx80m, tx60m, tx40m, tx30m, tx20m, tx17m, tx15m,
            tx12m, tx10m, tx6m, tx4m) {
            doc /* Every range on which a version of the radio transmits, as its source lists
                 them; a version transmits on some of them only, and the radio does not
                 transmit outside its own. */ }
        attribute tx160m : FrequencyRange {
            attribute :>> lowHz = 1800000; attribute :>> highHz = 1999999; }
        attribute tx80m : FrequencyRange {
            attribute :>> lowHz = 3500000; attribute :>> highHz = 3999999; }
        attribute tx60m : FrequencyRange {
            attribute :>> lowHz = 5255000; attribute :>> highHz = 5405000; }
        attribute tx40m : FrequencyRange {
            attribute :>> lowHz = 7000000; attribute :>> highHz = 7300000; }
        attribute tx30m : FrequencyRange {
            attribute :>> lowHz = 10100000; attribute :>> highHz = 10150000; }
        attribute tx20m : FrequencyRange {
            attribute :>> lowHz = 14000000; attribute :>> highHz = 14350000; }
        attribute tx17m : FrequencyRange {
            attribute :>> lowHz = 18068000; attribute :>> highHz = 18168000; }
        attribute tx15m : FrequencyRange {
            attribute :>> lowHz = 21000000; attribute :>> highHz = 21450000; }
        attribute tx12m : FrequencyRange {
            attribute :>> lowHz = 24890000; attribute :>> highHz = 24990000; }
        attribute tx10m : FrequencyRange {
            attribute :>> lowHz = 28000000; attribute :>> highHz = 29700000; }
        attribute tx6m : FrequencyRange {
            attribute :>> lowHz = 50000000; attribute :>> highHz = 54000000; }
        attribute tx4m : FrequencyRange {
            attribute :>> lowHz = 70000000; attribute :>> highHz = 70500000; }
        attribute :>> dialRange {
            attribute :>> lowHz = 30000;
            attribute :>> highHz = 74800000;
        }
        attribute :>> held = (HeldSetting::radioMode, HeldSetting::frequency, HeldSetting::split,
            HeldSetting::vox, HeldSetting::agc, HeldSetting::rfPower, HeldSetting::menuItem);
    }
    attribute def FrequencyRange {
        doc /* The frequencies from lowHz to highHz, both included. */
        attribute lowHz : Integer {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute highHz : Integer {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    enum def RadioAbility {
        doc /* A function of the radio that not every radio has over CAT.
             keyOverCAT: key the transmitter. setPower: set the RF power.
             split: use a second VFO for transmit. setAGC: set the AGC.
             dataRadioMode: switch the data of the RadioMode. readALC, readPower, readSWR:
             read the ALC, the output power and the SWR meter. */

        enum keyOverCAT {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum setPower {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum split;
        enum setAGC {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum dataRadioMode {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum readALC {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum readPower {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum readSWR {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    enum def HeldSetting {
        doc /* A setting radio control keeps on the radio.
             frequency: the dial.
             radioMode: the RadioMode: its sideband or its code with its filter, and its data
             with the filter of its data.
             split: the transmit on a second VFO.
             vox: the voice-operated switch.
             agc: the AGC.
             rfPower: the output power.
             menuItem: one menu item of the last completed ApplyRecommended. */
        enum frequency;
        enum radioMode;
        enum split;
        enum vox;
        enum agc;
        enum rfPower;
        enum menuItem;
    }
    attribute def RadioConfig :> Config {
        doc /* The configuration of radio control: what the operator sets of the radio
             of the station. A radio is managed when control.controlMode is cat,
             control.rigModel is a radio of radio control's catalogue and control.endpoint
             reads as a connection of that radio. */
        attribute control : ControlSelection;
        attribute agc : AGC[0..1] {
            doc /* The AGC radio control keeps on the radio (WstxRadioSetup::'CL-044-10').
                 Present exactly for a managed radio, and slow until the operator sets
                 another. */ }
        attribute powers : BandPower[0..*] {
            doc /* The output power of each band that radio control keeps on the radio
                 (WstxRadioSetup::'CL-044-10'), at most one entry for a band. A band
                 without one leaves the radio's power as it is. */ }
    }
    attribute def RadioShackConfig :> Config {
        doc /* radio control's part of the shack's settings
             (WstxProfileAccess::ShackSettings). */
        attribute radioDiscovery : Boolean = false {
            doc /* Whether radio control makes sure which radio is the profile's
                 (WstxRadioSetup::'CL-044-15'): at station start, after a save that changes a
                 setting of the radio (WstxProfileAccess::StationConfig::radio) or switches this
                 on, and before a Tune while no radio is connected. The operator turns it on,
                 and so confirms that the radios on the serial ports of this PC do not key from
                 a serial line, or stand on a dummy load, because opening a port can raise a
                 line for a moment (WstxCat::SerialLine); a radio's menu names the items that
                 set those lines (WstxRadioSetup::IC7300Menu). False: the profile's control
                 stays as saved, whatever answers on its port, and no port is opened to look for
                 a radio. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    attribute def BandPower {
        doc /* The output power of one band. */
        attribute band : String { doc /* An ADIF band name in lower case. */ }
        attribute powerPct : Integer {
            doc /* In percent of the radio's full power, from 1 to 100. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    attribute def RadioRecords :> Records {
        doc /* What radio control wants saved across the StationRuns. No menu shows any
             of it. */
        attribute applied : WrittenSetting[0..*] {
            doc /* The menu items of the last completed ApplyRecommended at their
                 recommended values; empty before the first. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def ControlAssignment :> Context {
        doc /* The configuration of radio control, given at station start and whenever it
             changes. An assignment whose control (the radio, the endpoint or the PTT
             method) or native differs from the one before is another radio connection;
             any other change keeps the connection (WstxCatControl::'CL-008-04'). */
        attribute config : RadioConfig;
        attribute shared : RadioShackConfig {
            doc /* radio control's part of the shack's settings. */ }
        attribute native : Boolean {
            doc /* True on a profile of a radio's native network connection
                 (WstxProfileAccess::ConnectionType::nativeFlex). */ }
        attribute split : SplitOperation {
            doc /* The station's split setting, as Tx control has it
                 (WstxTransmitControl::TransmitConfig::split). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def SaveRadioMemory :> Command {
        doc /* Save these records of radio control: radio control hands them back when it
             has changed one (WstxStationAuthority::'CL-005-13'). */
        attribute records : RadioRecords;
    }
    item def RadioMemory :> Answer, Context {
        doc /* The records of radio control as the profile saves them. The supervisor gives
             them unasked (WstxStationAuthority::'CL-005-08'), and as the answer to each
             SaveRadioMemory: the records handed back when the profile has saved them, the
             ones before when it could not (WstxStationAuthority::'CL-005-13'). A changed
             record counts only when it has come back. */
        ref item request : SaveRadioMemory[0..1] {
            doc /* The SaveRadioMemory it answers; absent when it is given unasked. */ }
        attribute records : RadioRecords;
    }

    enum def LinkCondition {
        doc /* The condition of the connection to the radio, by the name of its state in
             WstxCatControl::RadioLink.
             off: no connection is kept: the profile controls no radio by CAT, the radio's
             rules do not take its endpoint, the DiscoverRadio of station start is not
             answered yet, or the StationRun has ended.
             connecting: an attempt runs: the port is opened and the radio asked.
             pending: the radio has answered; its TransmitReading is not read yet, or the
             release at station start is not answered.
             released: the switch is off, confirmed by the radio.
             keyed: the switch is on, confirmed by the radio.
             indeterminate: a key or a release was not confirmed; the radio may
             transmit.
             closing: the port is being closed.
             retryWaiting: the last attempt failed, the connection was lost, or a
             DiscoverRadio is carried out after a close; the port is closed and the next
             attempt waits, each wait after a failure longer than the last up to the longest,
             and the attempts do not end (WstxCatControl::LinkTimes,
             WstxRadioSetup::'CL-044-15'). It is no fault.
             quarantined: the port did not close; no attempt follows in this StationRun, and
             only a new start of the program ends it. A radio that was keyed may still
             transmit (PTTMode). */
        enum off;
        enum connecting;
        enum pending;
        enum released;
        enum keyed;
        enum indeterminate;
        enum closing;
        enum retryWaiting;
        enum quarantined;
    }
    enum def ControlFailureReason {
        doc /* Why radio control did not do what was asked, or lost the radio.
             invalidConfiguration: the endpoint names no radio connection the station
             has.
             invalidRequest: a value of the request is outside its range.
             unsupported: the station has no such operation for this radio.
             busy: the radio transmits where a change asks whether it does
             (WstxCatControl::'CL-044-09').
             unavailable: no radio is connected, or the port cannot be opened.
             resourceInUse: another program has the port open, or two ports of the PC have its
             number (WstxCatAdapter::'CL-008-16').
             cancelled: the connection was asked to close while the CATExchange was in
             work (WstxCatControl::'CL-008-06').
             timeout: the radio did not answer in time.
             protocol: the radio answered with something the link's source does not
             allow.
             limit: more arrived on the link than a CATExchange takes.
             rejected: the radio refused the command.
             partialWrite: the port did not take a whole CATPacket.
             readbackMismatch: the radio acknowledged a change and then reported
             another value.
             indeterminate: the radio acknowledged a change and the value could not be
             read.
             failedClose: the port did not close.
             notAsSet: a setting radio control keeps could not be set back: the radio refused
             its restore or its change or read back another value, and on a profile that keys
             over CAT nothing is written for the held settings until a Tune check
             (WstxRadioSetup::'CL-044-10').
             An error is given to Tx control as KeyFailureReason (in MetersFailed and
             RadioReadiness::pttFailure): unavailable, timeout, rejected, readbackMismatch and
             indeterminate as they are; partialWrite as timeout; protocol and limit as
             indeterminate; every other but busy as unavailable. A ReadMeters that is not
             taken is answered with MeterReadingRefused instead
             (WstxCatControl::'CL-008-17'). */
        @BuildStatus { build = ImplementationStatus::partial; }
        enum invalidConfiguration;
        enum invalidRequest;
        enum unsupported;
        enum busy;
        enum unavailable;
        enum resourceInUse;
        enum cancelled;
        enum timeout;
        enum protocol;
        enum limit;
        enum rejected;
        enum partialWrite;
        enum readbackMismatch;
        enum indeterminate;
        enum failedClose;
        enum notAsSet { @BuildStatus { build = ImplementationStatus::partial; } }
    }
    attribute def HeldValue {
        doc /* One held setting that has a wanted value (WstxRadioSetup::'CL-044-10'). */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute setting : HeldSetting;
        attribute 'item' : Setting[0..1] { doc /* The menu item, with menuItem. */ }
        attribute asSet : Boolean {
            doc /* True while the last reading of the setting is its wanted value. */ }
    }
    attribute def RadioReading {
        doc /* One value the radio itself reported, and how far it can be relied on.
             Before the first answer every feature is absent and confirmed is false. */
        attribute querySequence : Integer[0..1] {
            doc /* The place of the answer among all answers of this connection, from
                 1. */ }
        attribute observedAtMs : Integer[0..1] {
            doc /* When the answer arrived, in milliseconds since station start. */ }
        attribute confirmed : Boolean {
            doc /* The value is what the radio last said and nothing has happened
                 since that could have changed it. */ }
    }
    attribute def FrequencyReading :> RadioReading {
        doc /* The frequency as radio control read it from the radio, in Hz. */
        attribute dialFrequencyHz : Integer[0..1]; }
    attribute def RadioModeReading :> RadioReading {
        doc /* The RadioMode as radio control read it from the radio, its data included. The
             read of the RadioMode with its filter sets its sideband, its code and its filter, and
             the read of the data sets RadioMode::data; querySequence and observedAtMs are
             those of the later of the two answers, and it is confirmed while both are. */
        attribute radioMode : RadioMode[0..1]; }
    attribute def TransmitReading :> RadioReading {
        doc /* Whether the radio transmits, as radio control read it. */
        attribute transmitting : Boolean[0..1]; }
    attribute def SplitReading :> RadioReading {
        doc /* Whether split is on, as radio control read it from the radio. */
        attribute split : Boolean[0..1]; }
    attribute def AGCReading :> RadioReading {
        doc /* The AGC setting as radio control read it from the radio. */
        attribute agc : AGC[0..1]; }
    attribute def PowerReading :> RadioReading {
        attribute pct : Integer[0..1] { doc /* In percent of the radio's full power. */ }
    }
    attribute def VOXReading :> RadioReading {
        doc /* Whether VOX is on, as radio control read it from the radio. */
        attribute on : Boolean[0..1]; }
    attribute def MenuReading :> RadioReading {
        doc /* One menu setting of the radio and its value, as radio control read it. */
        attribute 'item' : Setting;
        attribute value : Integer[0..1] { doc /* In the radio's own coding of the item. */ }
    }
    attribute def RadioReadings {
        doc /* The things radio control reads from the radio: the frequency, the RadioMode,
             the switch and split, and the other held settings. */
        attribute frequency : FrequencyReading;
        attribute radioMode : RadioModeReading;
        attribute rxTx : TransmitReading;
        attribute split : SplitReading;
        attribute agc : AGCReading {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute rfPower : PowerReading {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute vox : VOXReading {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute menu : MenuReading[0..*] {
            doc /* One for each held menu item. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def RadioStatus :> Status {
        doc /* The radio connection and the radio as radio control holds them. */
        attribute connectionNumber : Integer {
            doc /* Counts the attempts to connect since station start; 0 before the
                 first. ApplyRecommended names the connection it is meant for. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute link : LinkCondition;
        attribute error : ControlFailureReason[0..1] {
            doc /* Why the last attempt failed or the last connection was lost: the error
                 of the CATExchange, of the AccessFailed or of the PortFailed;
                 invalidConfiguration while the radio's rules do not take the endpoint;
                 failedClose in quarantined. Absent while the connection is ready, and after
                 a close that was asked. */ }
        attribute retryAfterMs : Integer[0..1] {
            doc /* The time to the next attempt; present in retryWaiting. */ }
        attribute deviceId : String[0..1] {
            doc /* The name Windows gives the device of the port. */ }
        attribute effectiveBaud : Integer[0..1] {
            doc /* The rate the radio answered at. */ }
        attribute model : String[0..1] {
            doc /* RigModel::name of the profile's radio; absent while the profile controls
                 none by CAT. */ }
        attribute abilities : RadioAbility[0..*] {
            doc /* RigModel::abilities of the radio; empty while the profile controls none
                 by CAT. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute txRanges : FrequencyRange[0..*] {
            doc /* RigModel::txRanges of the radio; empty while the profile controls none
                 by CAT. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute facts : RadioReadings;
        attribute held : HeldValue[0..*] {
            doc /* Each held setting that has a wanted value, in the order of
                 RigModel::held (WstxRadioSetup::'CL-044-10'). */ }
    }

    item def WantedDial :> Command {
        doc /* The dial the station wants: the operating selection's, and the station's
             band. The supervisor gives it at station start, with each selection and
             whenever the station's band changes. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute dialFrequencyHz : Integer[0..1] {
            doc /* The dial of the selected band for the OperatingMode; absent while no band is
                 selected. */ }
        attribute band : String[0..1] {
            doc /* The station's band, an ADIF band name in lower case; absent while it
                 is not known. */ }
    }
    item def ChangedAtRadio :> Status {
        doc /* The frequency or the RadioMode was changed at the radio itself
             (WstxRadioSetup::'CL-044-10'). */
        attribute setting : HeldSetting;
        assert constraint frequencyOrRadioMode {
            setting == HeldSetting::frequency or setting == HeldSetting::radioMode
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }
    item def DialHeld :> Answer {
        doc /* The radio reads back the wanted dial and the settings it changed. */
        ref item request : WantedDial { doc /* The request it answers. */ }
        attribute facts : RadioReadings;
    }
    item def DialFailed :> Failure {
        doc /* The wanted dial is not on the radio. */
        ref item request : WantedDial { doc /* The request it answers. */ }
        attribute error : ControlFailureReason;
    }
    item def DialRefused :> Refusal {
        doc /* The wanted dial is not taken, because its frequency lies outside
             RigModel::dialRange (WstxRadioSetup::'CL-044-10'). Nothing has changed. */
        ref item request : WantedDial { doc /* The request it answers. */ }
    }
    item def ReadPlace :> Read {
        doc /* Read where the profile's radio is attached to the PC. */
    }
    item def PlaceAnswer :> Answer {
        ref item request : ReadPlace { doc /* The request it answers. */ }
        attribute place : RadioPlace[0..1] {
            doc /* The place of the profile's radio; absent when there is none
                 (WstxRadioSetup::'CL-044-24'). */ }
    }

    item def ApplyRecommended :> Command {
        doc /* Set the menu items of the radio to the values the station recommends. */
        attribute connectionNumber : Integer {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    attribute def WrittenSetting {
        doc /* One setting that radio control wrote to the radio, with its value. */
        attribute setting : Setting;
        attribute value : Integer;
    }
    item def SettingsOutcome :> Answer {
        doc /* What a completed ApplyRecommended wrote (WstxRadioSetup::'CL-044-04'). */
        ref item request : ApplyRecommended { doc /* The request it answers. */ }
        attribute written : WrittenSetting[0..*];
    }
    item def SettingsFailed :> Failure {
        doc /* An ApplyRecommended that was taken and failed, with what it wrote before
             (WstxRadioSetup::'CL-044-04'). */
        ref item request : ApplyRecommended { doc /* The request it answers. */ }
        attribute written : WrittenSetting[0..*];
        attribute failedItem : Setting[0..1] {
            doc /* The item whose read or write failed; absent when the read of the radio's
                 identity failed. */ }
        attribute error : ControlFailureReason;
    }
    enum def SettingsRefusalReason {
        doc /* radioUnavailable: the radio is not connected and ready.
             connectionConflict: the request names another connection.
             transmitting: the radio may be keyed (RadioLink keyed or indeterminate).
             unsupportedRadio: the radio answers with another identity than that of a radio
             whose element has a menu. */
        enum radioUnavailable;
        enum connectionConflict;
        enum transmitting;
        enum unsupportedRadio;
    }
    item def SettingsRefused :> Refusal {
        ref item request : ApplyRecommended { doc /* The request it answers. */ }
        attribute reason : SettingsRefusalReason;
    }
    item def DiscoverRadio :> Command {
        doc /* Make sure which radio is the profile's (WstxRadioSetup::'CL-044-15'): at station
             start, before the radio connection is first opened, after a save of the station
             config that changes a setting of the radio (WstxProfileAccess::StationConfig::radio),
             after a save of the shack's settings that switches RadioShackConfig::radioDiscovery
             on, and before a Tune while no radio is connected. */
        attribute profileSaved : Boolean {
            doc /* False for a profile that was never saved. */ }
    }
    item def RadioDiscovered :> Answer {
        doc /* Another radio than the profile names is this station's. The supervisor
             saves it as the profile's control. */
        ref item request : DiscoverRadio { doc /* The request it answers. */ }
        attribute control : ControlSelection;
        attribute model : String { doc /* RigModel::name of the radio. */ }
        attribute place : RadioPlace[0..1];
    }
    item def RadioKept :> Answer {
        doc /* The profile's control stays as it is. */
        ref item request : DiscoverRadio { doc /* The request it answers. */ }
    }

    port def RadioControl {
        doc /* Written from the supervisor's side; radio control uses the conjugate.
             ControlAssignment comes at station start and whenever it changes; RadioMemory
             unasked at station start and as the answer to each SaveRadioMemory, which it names
             (RadioMemory::request); WantedDial at station start, with each selection and
             whenever the station's band changes; StationOperatingMode at station start and
             with every change of the station's OperatingMode; DiscoverRadio after the first
             ControlAssignment, after a save of the station config that changes a setting of
             the radio (WstxProfileAccess::StationConfig::radio), after a save of the shack's
             settings that switches RadioShackConfig::radioDiscovery on, and before a Tune
             while no radio is connected; NewAttempt after each save of a COM, radio or sound
             setting; ReadPlace with each read of the AudioEndpoints; ApplyRecommended when the
             supervisor passes it on (WstxStationAuthority::'CL-006-07'); StationRunEnds when
             the StationRun is asked to end or a start ends with an outcome. ControlAssignment,
             StationOperatingMode, StationRunEnds, NewAttempt and RadioMemory have no answer of
             their own. Each answer names its request. Radio control gives RadioReadiness and
             RadioStatus at station start and with every change, ChangedAtRadio for each change
             made at the radio (WstxRadioSetup::'CL-044-10'), and a SaveRadioMemory
             whenever it has changed one of its records, which the supervisor answers with the
             RadioMemory that names it. Radio control gives one SaveRadioMemory at a time: the
             next only after the answer to the one before. */
        out item assignment : ControlAssignment {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item savedRecords : RadioMemory;
        out item dial : WantedDial;
        out item stationOperatingMode : StationOperatingMode {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item applyRecommended : ApplyRecommended {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item discover : DiscoverRadio;
        out item readPlace : ReadPlace;
        out item newAttempt : NewAttempt;
        out item stationRunEnds : StationRunEnds;
        in item readiness : RadioReadiness {
            doc /* Whether radio control can key the radio for Tx control: the same
                 RadioReadiness as on Keying. */ }

        in item status : RadioStatus;
        in item changedAtRadio : ChangedAtRadio;
        in item recordsToSave : SaveRadioMemory;
        in item dialHeld : DialHeld;
        in item dialFailed : DialFailed;
        in item dialRefused : DialRefused;
        in item settingsOutcome : SettingsOutcome {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item settingsRefused : SettingsRefused {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item settingsFailed : SettingsFailed {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item discovered : RadioDiscovered;
        in item radioKept : RadioKept {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item place : PlaceAnswer;
    }
    interface def StationRadioControl {
        doc /* The supervisor commands radio control; radio control reports the
             radio. */
        end station : RadioControl;
        end radioControl : ~RadioControl;
    }

    abstract item def PortRequest :> Command {
        doc /* A request about one serial port. */
        attribute comPort : Integer {
            doc /* The number of the COM port, 1 to 256. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def OpenRadio :> PortRequest {
        doc /* Open the serial port for this station alone. */
    }
    item def RadioOpened :> Answer {
        ref item request : OpenRadio { doc /* The request it answers. */ }
        attribute deviceId : String {
            doc /* The name Windows gives the device of the port. Two ports of one
                 device have the same name. */ }
    }
    item def AccessFailed :> Failure {
        doc /* An OpenRadio was not granted, with the error WstxCatAdapter::'CL-008-16' gives
             it: resourceInUse or unavailable. */
        ref item request : PortRequest { doc /* The OpenRadio it answers. */ }
        attribute error : ControlFailureReason;
    }
    item def SetRate :> Directive {
        doc /* Set the serial line to this rate (WstxCat::SerialLine). */
        attribute comPort : Integer;
        attribute baud : Integer;
    }
    item def WritePacket :> Directive {
        doc /* A CATPacket to the radio on this port. */
        attribute comPort : Integer;
        item packet : CATPacket;
    }
    item def ReceivedBytes :> Status {
        doc /* What arrived on the port, as it arrived: not cut into CATPackets. */
        attribute comPort : Integer;
        attribute bytes : Integer[1..*] ordered {
            doc /* What arrived, in its order, each 0 to 255. */ }
    }
    item def PortFailed :> Status {
        doc /* The open port failed: partialWrite when it did not take a whole CATPacket,
             unavailable when the port was lost. */
        attribute comPort : Integer;
        attribute error : ControlFailureReason;
    }
    item def CloseRadio :> Command {
        doc /* Close the port and give the radio up. */
        attribute comPort : Integer;
    }
    item def RadioClosed :> Answer {
        doc /* The port is closed. */
        ref item request : CloseRadio { doc /* The request it answers. */ }
    }
    item def CloseFailed :> Failure {
        doc /* The port did not close. The radio stays with this station. */
        ref item request : CloseRadio { doc /* The request it answers. */ }
    }
    item def ReadPorts :> Read { doc /* List the serial ports of the PC. */ }
    attribute def PortEntry {
        doc /* One serial port of the PC. The forms are those of
             WstxSoundDevice::AudioEndpoint. */
        attribute comPort : Integer { doc /* The number of the COM port, 1 to 256. */ }
        attribute instanceId : String {
            doc /* The Windows device instance id of the port. */ }
        attribute friendlyName : String[0..1];
        attribute vendorId : String[0..1] {
            doc /* The USB vendor of the port's USB device, four hexadecimal digits;
                 absent without one. */ }
        attribute productId : String[0..1] {
            doc /* The USB product of the port's USB device, four hexadecimal digits;
                 absent without one. */ }
        attribute container : String[0..1] {
            doc /* The device container Windows puts the port's device in: its GUID in
                 braces, in lower case ({8-4-4-4-12 hexadecimal digits}). Absent when it
                 cannot be read, and for the null containers
                 {00000000-0000-0000-ffff-ffffffffffff} and
                 {00000000-0000-0000-0000-000000000000}. */ }
        attribute usbParent : String[0..1] {
            doc /* The Windows device instance id of the hub that the port's nearest USB
                 device hangs on. That USB device is the first node, going up from the
                 port's node at most 16 levels, whose id begins with USB\ and is not an
                 interface (no &MI_). Absent when there is no such node or it has no
                 parent, or when it cannot be read. A root hub's id contains ROOT_HUB. */ }
    }
    item def PortsAnswer :> Answer {
        ref item request : ReadPorts { doc /* The request it answers. */ }
        attribute ports : PortEntry[0..*];
    }
    item def PortsUnreadable :> Failure {
        doc /* The ports could not be listed. */
        ref item request : ReadPorts { doc /* The request it answers. */ }
    }
    port def RadioAccess {
        doc /* Written from radio control's side; the CAT adapter uses the conjugate. Every
             item about a port names it (comPort), or refers to the request that does. On
             one port one request of each kind is open at a time; each answer names its
             request. */
        out item open : OpenRadio;
        out item rate : SetRate;
        out item sent : WritePacket;
        out item close : CloseRadio;
        out item readPorts : ReadPorts;
        in item opened : RadioOpened;
        in item accessFailed : AccessFailed;
        in item received : ReceivedBytes;
        in item failed : PortFailed;
        in item closed : RadioClosed;
        in item closeFailed : CloseFailed {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item ports : PortsAnswer;
        in item portsUnreadable : PortsUnreadable;
    }
    interface def RadioAccessLink {
        doc /* Between radio control and the CAT adapter of its station. */
        end radioControl : RadioAccess;
        end catAdapter : ~RadioAccess;
    }
}
