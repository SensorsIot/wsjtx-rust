package WsjtRustSettings {
    doc /* The shack's settings and what they give the stations. */
    private import ScalarValues::*;
    private import SequenceFunctions::size;
    private import ISQ::FrequencyValue;
    private import WstxMarks::*;
    private import WsjtRustQSO::QSO::Activity;
    private import WsjtRustRadioController::SplitOperation;
    private import WsjtRustRadioController::BandLevel;
    private import WsjtRustRadioController::BandPower;
    private import WsjtRustRadioController::HamlibRig;
    private import WsjtRustShackTime::ShackTimePort;
    private import WsjtRustCarriers::HTTP;
    private import WsjtRustCarriers::OperatingSystem;

    part def ShackSettings {
        @ImplementedIn {
            module = "crates/settings/src/lib.rs; crates/settings/src/audio.rs; "
                + "crates/settings/src/contest.rs; crates/settings/src/country.rs; "
                + "crates/settings/src/defaults.rs; crates/settings/src/files.rs; "
                + "crates/settings/src/http.rs; crates/settings/src/json.rs; "
                + "crates/settings/src/kept_form.rs; crates/settings/src/most_wanted.rs; "
                + "crates/settings/src/neighbours.rs; crates/settings/src/operating_system.rs; "
                + "crates/settings/src/part.rs; crates/settings/src/port.rs; "
                + "crates/settings/src/requests.rs; crates/settings/src/rules.rs; "
                + "crates/settings/src/seams.rs; crates/settings/src/storage.rs; "
                + "crates/settings/src/store.rs; crates/settings/src/strategy.rs; "
                + "crates/settings/src/values.rs";
        }
        attribute callsign : String default "";
        attribute gridLocator : String default "";
        attribute operatorCallsign : String[0..1] {
            doc /* The operator's own callsign where it is another than the shack's, which the
                   QSO writes as operator into each CompletedQSO; absent until he sets it. */
        }
        attribute qsoComment : String[0..1] {
            doc /* The comment the QSO writes as 'comment' into each CompletedQSO; absent until
                   the operator sets it, and at the shack's start while retainQSOComment is off. */
        }
        attribute retainQSOComment : Boolean default false {
            doc /* qsoComment is kept from one run to the next; off at first. WSJT-X's Retain of
                   the comment. */
        }
        attribute retainTxPower : Boolean default false {
            doc /* A station's Tx power is kept from one run to the next; off at first. WSJT-X's
                   Retain of the Tx power. */
        }
        attribute retainPropagationMode : Boolean default false {
            doc /* A station's propagation mode is kept from one run to the next; off at first.
                   WSJT-X's Retain of the propagation mode. */
        }
        attribute stationRecords : StationRecord[0..6] {
            doc /* What each station keeps from one run to the next, at most one record for a
                   letter; created and updated by the station's UpdateEntry at each change of a
                   value it keeps. The settings keep it; at the shack's start a station takes its
                   own up, the Tx power and the propagation mode each while its retain is on, and
                   its slice twin the band ('CL-045-01'). */
        }
        attribute displaySettings : DisplaySettings {
            doc /* How every StationUI shows what it is given; set in the ShackUI ('CL-227-01'). */
        }
        attribute radio : RadioChoice[0..1] {
            doc /* The radio of the shack, chosen by the operator from the list as in WSJT-X's
                   Settings, Radio, or the radio found while none was named; absent at first. */
        }
        attribute autoOnAtStations : Boolean[0..6] {
            doc /* Whether Auto is on, of each station; while one is on a change of a value its
                   Auto uses is refused, a SelectContest among them ('CL-039-35'). The stations own
                   it; the shack binds the settings to it. */
        }
        attribute qsoActiveAtStations : Boolean[0..6] {
            doc /* Whether the QSO is active, of each station; while one is active a change of a
                   value it uses is refused ('CL-119-09'). The stations' QSOs own it; the shack
                   binds the settings to it. */
        }
        attribute onAirAtStations : Boolean[0..6] {
            doc /* Whether a transmission is on the air, of each station; while one is, a change of
                   the RadioSettings is refused ('CL-119-09') and the settings name no AudioEndpoint
                   themselves ('CL-044-25'). The stations' transmits own it; the shack binds the
                   settings to it. */
        }
        attribute tuneOnAtStations : Boolean[0..6] {
            doc /* Whether a Tune, a LevelFinding among them, is on, of each station; while one
                   is, a change of the RadioSettings is refused ('CL-119-09') and the settings name
                   no AudioEndpoint themselves ('CL-044-25'). The stations' transmits own it; the
                   shack binds the settings to it. */
        }
        attribute slicesOffered : Integer {
            doc /* The slices the radio offers, as the radio controller gives it, at most six
                   counted: the upper bound of sliceCount ('CL-005-02'). The radio controller owns
                   it; the shack binds the settings to it. */
        }
        attribute hamlibRigs : HamlibRig[0..*] ordered {
            doc /* The rigs Hamlib registers, as the radio controller gives them. The radio
                   controller owns it; the shack binds the settings to it. The settings make
                   radioList from it and read nothing else for it. */
        }
        attribute radioList : RadioChoice[0..*] ordered {
            doc /* The radio choices in model order, each name once. Only serial Hamlib rigs
                   qualify. Each uses its manufacturer and model joined by a space, with one
                   slice.
                   For each FlexRadio the count gives its independent receivers: FLEX-6300 2,
                   FLEX-6500 4, FLEX-6700 8, FLEX-6400 2, FLEX-6400M 2, FLEX-6600 4, FLEX-6600M 4,
                   FLEX-8400 2, FLEX-8400M 2, FLEX-8600 4, FLEX-8600M 4, AU-510 2, AU-510M 2,
                   AU-520 4, AU-520M 4; the shack uses at most six. */
        }
        attribute sliceCount : Integer default 1 {
            doc /* How many slices the radio controller keeps open for the stations: at least 1; a
                   change names at most slicesOffered ('CL-005-02'), and the kept value may stand
                   above it until the radio controller lowers it ('CL-044-15', 'CL-008-04'). */
        }
        attribute guiClient : String[0..1] {
            doc /* The station name of the FlexRadio's GUIClient the radio controller binds to;
                   absent: the only GUIClient, or none. Else not empty. */
        }
        attribute stationUIPlaces : StationUIPlace[0..6] {
            doc /* Where each StationUI shows, as a tab or as its own window with its place, as
                   WSJT-X keeps its window positions; at most one for a letter. */
        }
        attribute stationUIShown : String[0..1] {
            doc /* The letter of the StationUI the ShackUI's frame shows, kept at each tab chosen
                   ('CL-010-30'); absent at first. Absent, or a letter A to F. */
        }
        attribute shackId : String {
            doc /* Seven random lower-case hexadecimal digits distinguish shacks with the same
                   callsign ('CL-039-27'). The id persists with shackSettings and cannot be
                   edited. */
        }
        attribute settingsDirectory : String[0..1] {
            doc /* The absolute path for the next start, absent for dataDirectory. The current run
                   keeps its runDirectory ('CL-005-02'). */
        }
        attribute runDirectory : RunDirectory {
            doc /* The settings own it ('CL-005-01'); the shack log reads it. */
        }
        attribute settingsQuestion : SettingsQuestion {
            doc /* Whether the settings wait for the operator's word before they write new settings
                   ('CL-005-24'). The settings own it; the shack comes into service only while it is
                   none ('CL-005-09'). Not kept. */
        }
        attribute questionDirectory : String[0..1] {
            doc /* The directory settingsQuestion speaks of ('CL-005-24'), by its absolute path,
                   also where no settingsDirectory is named; absent while settingsQuestion is none.
                   The settings own it. Not kept. */
        }
        attribute pskSpotsRead : Boolean default true {
            doc /* The band pictures take PSK Reporter's spots, and ranking, the QSO, Auto and the UI
                   are given what they say ('CL-039-20'); on at first. */
        }
        attribute pskSpotsBroker : String[0..1] {
            doc /* The broker of PSK Reporter's spots where it is another than PSK Reporter's own;
                   absent at first, and then PSK Reporter's own ('CL-039-27'). Else a
                   host, optionally followed by ":" and a port from 1 to 65535. A host is a host
                   name of 1 to 253 characters of letters, digits, "-" and ".", an IPv4 address in
                   dotted decimal form, or an IPv6 address in brackets. */
        }
        attribute receptionReportsSent : Boolean default false {
            doc /* The band pictures report the other stations decoded to PSK Reporter
                   ('CL-039-28'); off at first. WSJT-X's Enable PSK Reporter Spotting. */
        }
        attribute revision : Integer default 0 {
            doc /* The count of the changes of the settings taken, kept with them; 0 while they
                   were never kept ('CL-005-07'), but for a change of settingsDirectory that writes
                   no settings ('CL-005-01', 'CL-005-24'). */
        }
        attribute strategiesRevision : Integer default 0 {
            doc /* The count of the changes of the operator's operating strategies taken, as
                   revision ('CL-005-07'). */
        }
        attribute wantedListRevision : Integer default 0 {
            doc /* The count of the changes of the wanted list taken, as revision
                   ('CL-005-07'). */
        }
        attribute unusableSaved : SavedPart[0..*] {
            doc /* The parts kept at the end of the last run that could not be used at this
                   start ('CL-005-01'); empty when every part could. It stays so for the run, also
                   after the next change of such a part. */
        }
        attribute operatingStrategies : OperatingStrategy[*] ordered {
            doc /* The strategies available for selection ('CL-216-01'). */
        }
        attribute contests : Contest[*] ordered {
            doc /* The contests of the ContestFile in use, in its order, each with the keys the
                   settings keep for its id (contestKeys), else with the keys it ships with
                   ('CL-098-02'). */
        }
        attribute contestKeys : KeptContestKeys[0..*] {
            doc /* The keys the operator gave contests, each by the contest's id, at most one for an
                   id, also for an id the ContestFile in use lacks ('CL-216-01', 'CL-098-02'); kept
                   with the part shackSettings; none at first. */
        }
        attribute builtinOperatingStrategies : BuiltinOperatingStrategies;
        attribute contestTable : ContestTable;
        attribute selectedContest : Contest[0..1] {
            doc /* The contest of contests selected for the shack and all its stations, as
                   contests holds it now; absent while none is ('CL-063-10'). While one is selected
                   a ReplaceContestFile and a UseShippedContests are refused ('CL-005-18'). */
        }
        attribute contestSelectedAt : String[0..1] {
            doc /* The moment selectedContest was selected, in UTC by the shack time, written
                   YYYY-MM-DDTHH:MM:SSZ. */
        }
        assert constraint contestMoment { size(contestSelectedAt) == size(selectedContest) }
        attribute selectionEnd : SelectionEnd[0..1] {
            doc /* What ended the last selection of a contest without a request; absent from the
                   next selection on. Not kept. */
        }
        attribute selectedStrategies : OperatingStrategy[0..6] {
            doc /* The operating strategy selected at each station, also while a contest is
                   selected; a selected one is neither deleted nor renamed ('CL-119-09'). The
                   stations own them; the shack binds the settings to them. */
        }
        attribute mostWantedListInUse : MostWantedList[0..1] {
            doc /* Club Log's MostWantedList as the settings keep it; absent until one came. */
        }
        attribute mostWantedAttribution : String =
            "Club Log Most Wanted list, Club Log (c) Michael Wells G7VJR, clublog.org" {
            doc /* The source line the ShackUI shows with the MostWantedList, with a list and
                   without one ('CL-039-30'). */
        }
        attribute countryFileInUse : CountryFile {
            doc /* The CountryFile as the settings keep it: the newest from country-files.com,
                   else the one the shack ships. */
        }
        attribute countryFileStatus : CountryFileStatus {
            doc /* Where the CountryFile in use comes from, its version and its DXCCEntities
                   ('CL-055-03'). */
        }
        attribute wantedList : WantedEntry[0..*] ordered {
            doc /* Stations of interest to the operator, in order of addition. */
        }
        attribute shackContinent : Continent[0..1] {
            doc /* The continent the operator sets for the shack; absent until he sets one. */
        }
        attribute cqWords : String[0..*] {
            doc /* The CQ words the shack accepts although they name somebody else ('CL-039-39'),
                   each once as in CQDirectiveList. */
        }
        attribute cabrilloHeader : CabrilloHeader;
        attribute workingFrequencies : WorkingFrequency[*] ordered {
            doc /* WSJT-X's default working frequencies at the first start and after a
                   ResetFrequencies ('CL-039-01'): every FT8 and every FT4 row, of every region,
                   the DXpedition rows among them. */
        }
        attribute holdTx : Boolean default false;
        attribute answerCallers : AnswerCallers default AnswerCallers::afterCQ {
            doc /* The setting of 'FR-063', which the QSO reads for 'CL-010-54'. */
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute foxVerificationURL : String default "https://www.9dx.cc" {
            doc /* The OTP URL: the address of the Fox verifier, https://www.9dx.cc at first.
                   WSJT-X's OTP URL. An absolute URL beginning with "http://" or "https://" and a
                   host. */
        }
        attribute enableAP : Boolean default false {
            doc /* WSJT-X's Enable AP: in FT8 the decoder tries a-priori decoding, under the hound
                   also while it is off ('CL-007-10'); off at first. */
        }
        attribute decodeDepth : DecodeDepth default DecodeDepth::deep {
            doc /* WSJT-X's Decode depth; deep at first. */
        }
        attribute superFoxTolerance : Integer default 50 {
            doc /* WSJT-X's F Tol of a Hound, 1 to 100 Hz, 50 at first: how far from the Rx offset
                   the decoder looks for a SuperFox signal. */
        }
        assert constraint toleranceRange { superFoxTolerance >= 1 and superFoxTolerance <= 100 }
        attribute split : SplitOperation default SplitOperation::noSplit;
        attribute rememberTuneLevel : Boolean default false;
        attribute keptAudioDrives : BandLevel[0..*] {
            doc /* The AudioDrives of the bands as the settings keep them between runs of the
                   shack. The settings own it; the transmitter twin takes them as its audioDrives at
                   the shack's start and asks the settings to keep its own. Each band once, a band
                   name of ADIF 3.1.8 in lower case, its driveDb as
                   keptCommonAudioDrive. */
        }
        attribute keptTuneLevels : BandLevel[0..*] {
            doc /* The levels of a Tune tone of the bands as the settings keep them between runs of
                   the shack. The settings own it; while rememberTuneLevel is on the transmitter
                   twin takes them as its tuneLevels at the shack's start and asks the settings to
                   keep its own. Each band once, as keptAudioDrives. */
        }
        attribute keptTxPowers : BandPower[0..*] {
            doc /* The OutputPowers the operator entered for the bands, as the settings keep them
                   between runs of the shack; a band for which he entered none has no entry. The
                   settings own it; the transmitter twin takes them into its txPowers at the
                   shack's start and asks the settings to keep those entered. Each band once, as
                   keptAudioDrives; its powerPct from 1 to 100, as a SetTxPower takes it. */
        }
        attribute keptCommonAudioDrive : Integer default 0 {
            doc /* The last AudioDrive set outside a Tune tone, which a band without an entry
                   starts from, as the settings keep it from one run to the next, in dB as the
                   radio controller's AudioDrive gives it (0 dB plays a waveform of peak 1 at
                   full scale): a whole number from AudioDrive::levelMinDb to
                   AudioDrive::levelMaxDb; 0 at first. The settings own it; the transmitter twin
                   takes it at the shack's start and asks the settings to keep its own. */
        }
        attribute saving : Boolean {
            doc /* The shack waits at shutdown while a request, a write of audio names, a write of
                   an AudioEndpoint the settings name themselves ('CL-044-25') or the end of a
                   contest selection at startup is pending. */
        }
        attribute inputAudioEndpoint : String[0..1] {
            doc /* The id of the input AudioEndpoint of a radio through CAT, named by the operator
                   or by the settings themselves ('CL-044-25'); none at first. It may name one that
                   is not present ('CL-044-07'). */
        }
        attribute outputAudioEndpoint : String[0..1] {
            doc /* The id of the output AudioEndpoint of a radio through CAT, named by the operator
                   or by the settings themselves; none at first. WSJT-X's Soundcard Output.
                   Its rule is inputAudioEndpoint's. */
        }
        attribute audioLastNames : NamedAudioEndpoint[0..2] {
            doc /* The last known name of the input and of the output AudioEndpoint named, at most
                   one of each direction ('CL-044-07'); kept, not shown. */
        }
        attribute audioEndpoints : AudioEndpointEntry[0..*] ordered {
            doc /* The AudioEndpoints of the PC by name, for the operator's choice of the two
                   AudioEndpoints ('CL-044-07'); empty while the last list failed. The settings own
                   it. */
        }
        attribute audioEndpointFailure : AudioEndpointFailure[0..1] {
            doc /* Why the last list of the AudioEndpoints failed; absent when it did not. The
                   settings own it. */
        }
        attribute radioPlace : RadioPlace[0..1] {
            doc /* Where the radio is attached to the PC, and its model, by which the list of the
                   AudioEndpoints marks the radio's ('CL-044-07') and the settings name them
                   ('CL-044-25'). The radio controller owns it, and 'CL-044-24' says when it is
                   present; the shack binds the settings to it. */
        }
        attribute catPlace : CatPlace[0..1] {
            doc /* Where the radio through CAT that radio names last answered a search, its serial
                   port and serial rate; 'CL-044-15' says what it is kept for. Absent at first.
                   Only the radio controller names it, and a change that gives radio another value
                   makes it absent ('CL-005-02'). It is none of the RadioSettings. */
        }
        attribute flexRadioAddress : String[0..1] {
            doc /* The address of the shack's FlexRadio; absent at first, and then the radio is
                   found by its announcements ('CL-013-02'). Else an IPv4 address in dotted
                   decimal form. */
        }
        attribute flexDiscoveryAddress : String[0..1] {
            doc /* The address at which the announcements of a FlexRadio are listened for; absent
                   at first, and then every address of the PC ('CL-013-02'). Else an IPv4 address
                   in dotted decimal form. */
        }
        attribute flexRegisterPort : Integer[0..1] {
            doc /* The port the registration of the DAX receive streams goes to with a saved
                   flexRadioAddress; absent at first, and then the radio's two registration ports
                   ('CL-013-02'). Else a whole number from 1 to 65535. */
        }
        attribute udpTargets : UDPTarget[0..*] ordered {
            doc /* The UDPTargets, at most WsjtRustShackLog::ProtocolValues::udpTargetsMax: at first
                   one, 127.0.0.1 at port 2237, enabled, selecting every UDPMessage, with
                   multicastTtl 1 and no multicastInterface. WSJT-X's UDP Server. */
        }
        attribute tqslPath : String[0..1] {
            doc /* The path of ARRL's program TQSL on the shack's PC, by which the shack log
                   uploads to LoTW ('CL-010-33'); absent at first, and then TQSL is taken
                   from the PC's search path. Else not empty; none is given by an empty path. */
        }
        attribute lotwStationLocations : LoTWStationLocation[0..*] ordered {
            doc /* The LoTWStationLocation of each callsign of the shack, by which the shack log
                   uploads that callsign's log to LoTW ('CL-010-33'), each callsign once; empty at
                   first. */
        }
        attribute webBind : String default "127.0.0.1:8080" {
            doc /* The address and port the shack's operator link listens on ('CL-003-07'): an IPv4
                   address, or an IPv6 address in brackets, then ":" and a port from 1 to 65535.
                   Read from the kept settings at the shack's start only, since the listener runs
                   from then; a SaveShack that names it is refused ('CL-005-02'). */
        }
        attribute webOrigin : String[0..1] {
            doc /* The origin the operator link answers under, where it is another than its
                   listener's ('CL-003-07'); absent at first. Else "http://" or "https://", a host
                   as pskSpotsBroker's, optionally ":" and a port from 1 to 65535, and nothing
                   after. Read from the kept settings at the shack's start only; a SaveShack that
                   names it is refused ('CL-005-02'). */
        }
        port settingsPort : SettingsPort;
        port shackTimePort : ~ShackTimePort;
        port mostWantedListPort : MostWantedListPort;
        port countryFilePort : CountryFilePort;
        port pcAudioPort : PCAudioPort;
        bind settingsPort.operatorCallsign = operatorCallsign;
        bind settingsPort.qsoComment = qsoComment;
        bind settingsPort.retainQSOComment = retainQSOComment;
        bind settingsPort.retainTxPower = retainTxPower;
        bind settingsPort.retainPropagationMode = retainPropagationMode;
        bind settingsPort.stationRecords = stationRecords;
        bind settingsPort.radio = radio;
        bind settingsPort.radioList = radioList;
        bind settingsPort.sliceCount = sliceCount;
        bind settingsPort.guiClient = guiClient;
        bind settingsPort.stationUIPlaces = stationUIPlaces;
        bind settingsPort.stationUIShown = stationUIShown;
        bind settingsPort.settingsDirectory = settingsDirectory;
        bind settingsPort.runDirectory = runDirectory;
        bind settingsPort.settingsQuestion = settingsQuestion;
        bind settingsPort.questionDirectory = questionDirectory;
        bind settingsPort.displaySettings = displaySettings;
        bind settingsPort.pskSpotsRead = pskSpotsRead;
        bind settingsPort.shackId = shackId;
        bind settingsPort.pskSpotsBroker = pskSpotsBroker;
        bind settingsPort.receptionReportsSent = receptionReportsSent;
        bind settingsPort.revision = revision;
        bind settingsPort.strategiesRevision = strategiesRevision;
        bind settingsPort.wantedListRevision = wantedListRevision;
        bind settingsPort.unusableSaved = unusableSaved;
        bind settingsPort.mostWantedAttribution = mostWantedAttribution;
        bind settingsPort.countryFileStatus = countryFileStatus;
        bind settingsPort.mostWantedListInUse = mostWantedListInUse;
        bind settingsPort.countryFileInUse = countryFileInUse;
        bind settingsPort.wantedList = wantedList;
        bind settingsPort.shackContinent = shackContinent;
        bind settingsPort.cqWords = cqWords;
        bind settingsPort.cabrilloHeader = cabrilloHeader;
        bind settingsPort.callsign = callsign;
        bind settingsPort.gridLocator = gridLocator;
        bind settingsPort.operatingStrategies = operatingStrategies;
        bind settingsPort.contests = contests;
        bind settingsPort.selectedContest = selectedContest;
        bind settingsPort.contestSelectedAt = contestSelectedAt;
        bind settingsPort.selectionEnd = selectionEnd;
        bind settingsPort.workingFrequencies = workingFrequencies;
        bind settingsPort.holdTx = holdTx;
        bind settingsPort.answerCallers = answerCallers;
        bind settingsPort.foxVerificationURL = foxVerificationURL;
        bind settingsPort.enableAP = enableAP;
        bind settingsPort.decodeDepth = decodeDepth;
        bind settingsPort.superFoxTolerance = superFoxTolerance;
        bind settingsPort.split = split;
        bind settingsPort.rememberTuneLevel = rememberTuneLevel;
        bind settingsPort.keptAudioDrives = keptAudioDrives;
        bind settingsPort.keptTuneLevels = keptTuneLevels;
        bind settingsPort.keptTxPowers = keptTxPowers;
        bind settingsPort.keptCommonAudioDrive = keptCommonAudioDrive;
        bind settingsPort.inputAudioEndpoint = inputAudioEndpoint;
        bind settingsPort.outputAudioEndpoint = outputAudioEndpoint;
        bind settingsPort.audioEndpoints = audioEndpoints;
        bind settingsPort.audioEndpointFailure = audioEndpointFailure;
        bind settingsPort.catPlace = catPlace;
        bind settingsPort.flexRadioAddress = flexRadioAddress;
        bind settingsPort.flexDiscoveryAddress = flexDiscoveryAddress;
        bind settingsPort.flexRegisterPort = flexRegisterPort;
        bind settingsPort.udpTargets = udpTargets;
        bind settingsPort.tqslPath = tqslPath;
        bind settingsPort.lotwStationLocations = lotwStationLocations;
        bind settingsPort.webBind = webBind;
        bind settingsPort.webOrigin = webOrigin;
    }

    attribute def RunDirectory {
        doc /* ('CL-005-01') */
        attribute path : String[0..1] {
            doc /* Absent: the dataDirectory. */
        }
        attribute missing : Boolean;
        assert constraint missingNamed { not missing or size(path) == 1 }
    }

    enum def SettingsQuestion {
        doc /* What the settings ask at a start whose directory holds no settings
               ('CL-005-24'). */
        enum none {
            doc /* Nothing: the settings are there, their directory is missing, or at the start
                   nobody could tell that it holds none (SettingsFiles). */
        }
        enum open {
            doc /* The directory of this run holds no settings, and the operator has not
                   answered. */
        }
        enum otherDirectoryNamed {
            doc /* The operator has named the directory the next start uses; this run writes no
                   settings. */
        }
    }

    port def SettingsPort {
        doc /* A request gets one answer on the sender's connection alone, identifying the
               request. SettingsTaken gives access to the current values, SettingsRefused names a
               refusal and SettingsFailed reports a failure.
               ListAudioEndpoints over shackSettingsUI gets SettingsTaken even on a failed
               reading, with audioEndpointFailure describing the failure. The startup list has no
               requester. */
        out attribute callsign : String;
        out attribute gridLocator : String;
        out attribute operatingStrategies : OperatingStrategy[*] ordered;
        out attribute contests : Contest[*] ordered;
        out attribute selectedContest : Contest[0..1];
        out attribute contestSelectedAt : String[0..1];
        out attribute selectionEnd : SelectionEnd[0..1];
        out attribute workingFrequencies : WorkingFrequency[*] ordered;
        out attribute holdTx : Boolean;
        out attribute answerCallers : AnswerCallers {
            @BuildStatus { build = BuildProgress::built; }
        }
        out attribute foxVerificationURL : String;
        out attribute enableAP : Boolean;
        out attribute decodeDepth : DecodeDepth;
        out attribute superFoxTolerance : Integer;
        out attribute split : SplitOperation;
        out attribute rememberTuneLevel : Boolean;
        out attribute keptAudioDrives : BandLevel[0..*];
        out attribute keptTuneLevels : BandLevel[0..*];
        out attribute keptTxPowers : BandPower[0..*];
        out attribute keptCommonAudioDrive : Integer;
        out attribute mostWantedListInUse : MostWantedList[0..1];
        out attribute countryFileInUse : CountryFile;
        out attribute wantedList : WantedEntry[0..*] ordered;
        out attribute shackContinent : Continent[0..1];
        out attribute cqWords : String[0..*];
        out attribute cabrilloHeader : CabrilloHeader;
        out attribute operatorCallsign : String[0..1];
        out attribute qsoComment : String[0..1];
        out attribute retainQSOComment : Boolean;
        out attribute retainTxPower : Boolean;
        out attribute retainPropagationMode : Boolean;
        out attribute stationRecords : StationRecord[0..6];
        out attribute radio : RadioChoice[0..1];
        out attribute radioList : RadioChoice[0..*] ordered;
        out attribute sliceCount : Integer;
        out attribute guiClient : String[0..1];
        out attribute stationUIPlaces : StationUIPlace[0..6];
        out attribute stationUIShown : String[0..1];
        out attribute settingsDirectory : String[0..1];
        out attribute runDirectory : RunDirectory;
        out attribute settingsQuestion : SettingsQuestion;
        out attribute questionDirectory : String[0..1];
        out attribute displaySettings : DisplaySettings;
        out attribute pskSpotsRead : Boolean;
        out attribute shackId : String;
        out attribute pskSpotsBroker : String[0..1];
        out attribute receptionReportsSent : Boolean;
        out attribute revision : Integer;
        out attribute strategiesRevision : Integer;
        out attribute wantedListRevision : Integer;
        out attribute unusableSaved : SavedPart[0..*];
        out attribute mostWantedAttribution : String;
        out attribute countryFileStatus : CountryFileStatus;
        out attribute inputAudioEndpoint : String[0..1];
        out attribute outputAudioEndpoint : String[0..1];
        out attribute audioEndpoints : AudioEndpointEntry[0..*] ordered;
        out attribute audioEndpointFailure : AudioEndpointFailure[0..1];
        out attribute catPlace : CatPlace[0..1];
        out attribute flexRadioAddress : String[0..1];
        out attribute flexDiscoveryAddress : String[0..1];
        out attribute flexRegisterPort : Integer[0..1];
        out attribute udpTargets : UDPTarget[0..*] ordered;
        out attribute tqslPath : String[0..1];
        out attribute lotwStationLocations : LoTWStationLocation[0..*] ordered;
        out attribute webBind : String;
        out attribute webOrigin : String[0..1];
        in item listAudioEndpoints : ListAudioEndpoints {
            doc /* The operator's request to read the AudioEndpoints of the PC anew. */
        }
        in item createSettings : CreateSettings {
            doc /* The operator's or an agent's request to write new settings, over shackSettingsUI
                   only ('CL-005-07'). */
        }
        in item saveShack : SaveShack {
            doc /* A change of the settings that a part asks for. */
        }
        in item wantedWorked : WantedWorked {
            doc /* Ranking's report of a worked exact entry of the wanted list. */
        }
        in item createEntry : CreateEntry;
        in item updateEntry : UpdateEntry;
        in item deleteEntry : DeleteEntry;
        in item resetFrequencies : ResetFrequencies;
        in item replaceContestFile : ReplaceContestFile;
        in item useShippedContests : UseShippedContests;
        in item selectContest : SelectContest;
        in item updateMostWanted : UpdateMostWanted;
        in item updateCountryFile : UpdateCountryFile;
        out item settingsTaken : SettingsTaken;
        out item settingsRefused : SettingsRefused;
        out item settingsFailed : SettingsFailed;
    }

    abstract item def SettingsRequest {
        doc /* A request to the settings, which they answer once (SettingsPort). */
    }

    item def CreateSettings :> SettingsRequest {
        doc /* Write new settings, with the values of a first start, into the directory of this
               run ('CL-005-24'). */
    }

    item def SaveShack :> SettingsRequest {
        doc /* Save these values in the place of the kept ones: the values it changes, each by
               its name with its new value. */
        attribute expectedRevision : Integer[0..1] {
            doc /* The revision the change was made from: present on the operator's and an
                   agent's SaveShack over shackSettingsUI but a view change; absent on a part's
                   own, on a view change and on one over settingsUI ('CL-005-07'). */
        }
        attribute changes : SettingChange[0..*] ordered {
            doc /* The changes in the order the request gives them, each the name of a value with
                   its new value; one at least, and a name that stands twice is refused
                   ('CL-005-02'). */
        }
    }

    attribute def SettingChange {
        doc /* A single value with the type and multiplicity of the named ShackSettings feature.
               For one DisplaySettings value use the path displaySettings.<value>, such as
               displaySettings.zeroDb. The other permitted names are callsign, gridLocator,
               operatorCallsign, qsoComment, retainQSOComment, retainTxPower,
               retainPropagationMode, radio, sliceCount, guiClient, stationUIPlaces,
               stationUIShown, settingsDirectory, pskSpotsRead, pskSpotsBroker,
               receptionReportsSent, shackContinent, cqWords, cabrilloHeader, holdTx,
               answerCallers, foxVerificationURL, enableAP, decodeDepth, superFoxTolerance, split,
               rememberTuneLevel, keptAudioDrives, keptTuneLevels, keptTxPowers,
               keptCommonAudioDrive, inputAudioEndpoint, outputAudioEndpoint, catPlace,
               flexRadioAddress, flexDiscoveryAddress, flexRegisterPort, udpTargets, tqslPath,
               lotwStationLocations. */
    }

    enum def SettingsCollection {
        doc /* The collections of settings whose members the operator creates, changes and
               deletes one by one ('CL-039-01'). */
        enum operatingStrategies;
        enum wantedList;
        enum workingFrequencies;
        enum stationRecords {
            doc /* Updated by a station alone, under its letter; an update of a letter without a
                   record creates it. */
        }
        enum contestKeys {
            doc /* The keys the operator gave a contest, by its id: changed by an UpdateEntry and
                   set back by a DeleteEntry ('CL-216-01'). */
        }
    }

    item def CreateEntry :> SettingsRequest {
        doc /* Add this member to a collection. It carries exactly the one member its collection
               takes: operatingStrategy for operatingStrategies, wanted for wantedList, frequency
               for workingFrequencies ('CL-039-01'). */
        attribute collection : SettingsCollection;
        attribute expectedRevision : Integer[0..1] {
            doc /* Present on the operator's and an agent's request, absent on a part's own
                   ('CL-005-07'). */
        }
        attribute operatingStrategy : OperatingStrategy[0..1];
        attribute wanted : WantedEntry[0..1] {
            doc /* Its addedUTCMs is the settings'. */
        }
        attribute frequency : WorkingFrequency[0..1];
    }

    item def UpdateEntry :> SettingsRequest {
        doc /* Put this member in the place of the member with the key; its own key may differ.
               A wanted entry is added and deleted, never changed. It carries exactly the one
               member its collection takes: operatingStrategy for operatingStrategies,
               frequency for workingFrequencies, stationRecord for stationRecords, contestKeys
               for contestKeys ('CL-039-01'). */
        attribute collection : SettingsCollection;
        attribute expectedRevision : Integer[0..1] {
            doc /* As CreateEntry::expectedRevision. */
        }
        attribute key : String;
        attribute operatingStrategy : OperatingStrategy[0..1];
        attribute frequency : WorkingFrequency[0..1];
        attribute stationRecord : StationRecord[0..1];
        attribute contestKeys : ContestKeys[0..1] {
            doc /* The keys of the contest whose id is the key. */
        }
    }

    item def DeleteEntry :> SettingsRequest {
        doc /* Take the member with the key out of its collection; it carries no member. */
        attribute collection : SettingsCollection;
        attribute expectedRevision : Integer[0..1] {
            doc /* As CreateEntry::expectedRevision. */
        }
        attribute key : String;
    }

    item def ResetFrequencies :> SettingsRequest {
        doc /* Put WSJT-X's default working frequencies in the place of the working
               frequencies. */
        attribute expectedRevision : Integer[0..1] {
            doc /* As CreateEntry::expectedRevision. */
        }
    }

    item def ReplaceContestFile :> SettingsRequest {
        doc /* Put these contests in the place of the ContestFile in use ('CL-005-18'). */
        attribute contests : Contest[1..*] ordered {
            doc /* The contests of the operator's file, in its order. */
        }
    }

    item def UseShippedContests :> SettingsRequest {
        doc /* Go back to the ContestFile the shack ships ('CL-005-18'). */
    }

    item def SelectContest :> SettingsRequest {
        doc /* Select a contest for the shack and all its stations at once, or end the selected
               one ('CL-063-10'). The operator's or an agent's, from a station's controls. */
        attribute contestId : String[0..1] {
            doc /* The id of a contest of contests; absent: end the contest. */
        }
    }

    item def UpdateMostWanted :> SettingsRequest {
        doc /* Fetch the MostWantedList anew from Club Log ('CL-039-30'). */
    }

    item def UpdateCountryFile :> SettingsRequest {
        doc /* Fetch the newest CountryFile from country-files.com ('CL-055-06'). */
    }

    item def SettingsTaken {
        doc /* A request taken and kept: the settings now hold it, and the port gives them as
               they are. */
        ref item request : SettingsRequest;
    }

    item def SettingsRefused {
        doc /* A request refused; it changed nothing. */
        ref item request : SettingsRequest;
        attribute reason : SettingsRefusal;
        attribute field : String[0..1] {
            doc /* For invalidSettings the path to the offending field, with dots between names
                   and list positions counted from one. A path starts at the setting, collection
                   member or request field, with a repeated entry identified by its later
                   occurrence. A request on the wrong connection names the offending setting or
                   changes for SaveShack, collection for entry requests and otherwise has no
                   field. */
        }
        attribute whatRuns : WhatRuns[0..1] {
            doc /* What uses the value and runs, for the reason inUse; absent for another. */
        }
    }

    enum def WhatRuns {
        doc /* What runs that a change would hurt ('CL-119-09'). */
        enum auto;
        enum qso;
        enum transmission;
        enum tune;
        enum selection {
            doc /* A station has the operating strategy selected: it is neither deleted nor
                   renamed. */
        }
    }

    enum def SettingsRefusal {
        doc /* Why the settings refuse a request: a value outside its rule; made from another
               revision; a key the collection has; a key it lacks; a full collection; a
               contest selected, for a change of the ContestFile in use; something that uses the
               value runs. */
        enum invalidSettings;
        enum revisionConflict;
        enum entryExists;
        enum entryUnknown;
        enum collectionFull;
        enum contestInForce;
        enum inUse {
            doc /* Something that uses the value runs ('CL-119-09'); whatRuns names it. */
        }
    }

    item def SettingsFailed {
        doc /* A request the settings could not carry out; it changed nothing. */
        ref item request : SettingsRequest;
        attribute reason : SettingsFailure;
        attribute detail : String[0..1] {
            doc /* For a download failure the UI recognizes "status " followed by the HTTP status
                   and the distinct invalid MostWantedList detail. Invalid CountryFile text
                   identifies the line counted from one. Absent on write failures. */
        }
    }

    enum def SettingsFailure {
        doc /* Why a request failed: it cannot be kept; a fetch failed; a fetched text does not
               read as a CountryFile; or a reason of 'CL-005-24'. */
        enum storageUnavailable;
        enum downloadFailed;
        enum invalidCountryFile;
        enum settingsNotCreated {
            doc /* This run has no settings yet, so nothing can be kept. */
        }
        enum settingsFound {
            doc /* A CreateSettings found settings in the directory of this run. */
        }
        enum directoryNotFound {
            doc /* The directory named does not exist or cannot be read. */
        }
    }

    enum def SavedPart {
        doc /* What the settings keep from one run to the next, part by part. */
        enum shackSettings;
        enum operatingStrategies;
        enum wantedList;
        enum mostWantedList;
        enum contestFile {
            doc /* The ContestFile the operator put in place of the shipped one ('CL-098-02'). */
        }
        enum countryFile;
        enum settingsDirectory {
            doc /* The directory the operator named for the settings, kept in the small file
                   (SettingsFiles). */
        }
    }

    attribute def SettingsFiles {
        doc /* The small file in dataDirectory names settingsDirectory. A directory holds settings
               if it has a SavedPart other than that pointer, even an unusable one. At startup
               uncertainty counts as occupied, but audioLastNames alone, backups and copies do
               not.
               Each SavedPart and audioLastNames have separate files, named in snake case with .json
               except for country_file.txt. The latter keeps the fetched text unchanged. The JSON
               files hold these values across runs.
               shackSettings holds the editable settings except settingsDirectory, plus
               stationRecords, shackId, revision, workingFrequencies, contestKeys, webBind,
               webOrigin and the selected contest id paired with contestSelectedAt.
               operatingStrategies holds saved strategies and strategiesRevision, wantedList its
               entries and wantedListRevision. mostWantedList holds date and rows with numbers as
               text, contestFile the operator's contests, and audioLastNames the remembered
               devices.
               The files and operator link share UTF-8 JSON objects with snake case member
               names and enumeration literals. Separate words before a capital following a
               lower-case letter or digit and before the final capital of a run followed by a
               lower-case letter. Lists are arrays, absent optional values are omitted and
               integers and whole Hz have no fraction or exponent.
               Read JSON files by their FormNumber, taking an absent one as form 1
               ('CL-005-21'). Unknown members are ignored, duplicate names rejected and missing
               settings take initial values, but shackId and revision are required. Originals stay
               beside the file with .aside-N or .form-F-N before the extension, where F is the
               earlier form and N the first free positive number. */
    }

    attribute def LoTWStationLocation {
        doc /* The station location in TQSL under which the QSOs of one callsign of the shack are
               uploaded to LoTW. */
        attribute callsign : String {
            doc /* 1 to 32 characters of A to Z, 0 to 9 and "/". */
        }
        attribute name : String {
            doc /* The station location's name, as TQSL has it; not empty. */
        }
    }

    attribute def UDPTarget {
        doc /* One UDPTarget: its address and port, whether it is enabled, the UDPMessages it
               selects, and for a multicast address the TTL or hop limit and the interface. */
        attribute address : String {
            doc /* An IPv4 address, an IPv6 address without brackets, or a host name as
                   pskSpotsBroker's, without a port. */
        }
        attribute 'port' : Integer {
            doc /* A whole number from 0 to 65534, 2237 at first; 0 sends the target nothing. */
        }
        attribute enabled : Boolean;
        attribute messages : UDPMessage[0..*] {
            doc /* Each once. */
        }
        attribute multicastTtl : Integer {
            doc /* A whole number from 0 to 255, 1 at first. */
        }
        attribute multicastInterface : String[0..1] {
            doc /* Absent where the system chooses; else an IPv4 address in dotted decimal form, or
                   an IPv6 interface index, a whole number from 1. */
        }
    }

    enum def UDPMessage {
        doc /* The messages of the WSJT-X UDP protocol the shack sends ('CL-040-01'). */
        enum heartbeat;
        enum status;
        enum decode;
        enum clear;
        enum qsoLogged;
        enum loggedADIF;
        enum close;
    }

    item def ListAudioEndpoints :> SettingsRequest {
        doc /* Read the AudioEndpoints of the PC anew ('CL-044-07'). */
    }

    port def PCAudioPort {
        doc /* One read at a time, without opening devices. Only a reading for the open request
               counts. */
        out item readAudioEndpoints : ReadAudioEndpoints;
        in item audioEndpointsReading : AudioEndpointsReading;
    }

    item def ReadAudioEndpoints {
        doc /* A read of the PC's active AudioEndpoints ('CL-044-20'). */
    }

    item def AudioEndpointsReading {
        doc /* The PC's answer to a read: each active AudioEndpoint, or that the reading failed:
               the AudioEndpoints, or the id or the name of one of them, cannot be read. */
        ref item read : ReadAudioEndpoints {
            doc /* The read it answers. */
        }
        attribute endpoints : ReadAudioEndpoint[0..*] ordered {
            doc /* In the order the PC gives them; empty when the reading failed. */
        }
        attribute failed : Boolean;
    }

    attribute def ReadAudioEndpoint {
        doc /* One active AudioEndpoint as the PC gives it. */
        attribute id : String;
        attribute friendlyName : String;
        attribute direction : AudioDirection;
        attribute containerId : String[0..1] {
            doc /* The AudioEndpoint's container, present and absent as RadioPlace::container. */
        }
        attribute usbParent : String[0..1] {
            doc /* The AudioEndpoint's USB parent, present and absent as RadioPlace::usbParent. */
        }
    }

    connection def PCAudioLink :> OperatingSystem {
        doc /* The PC's active AudioEndpoints to the settings on their read, carried by the
               OperatingSystem. */
        end pcAudio : ~PCAudioPort :>> farSide;
        end settings : PCAudioPort :>> shackSide;
    }

    enum def AudioDirection {
        doc /* Whether an AudioEndpoint gives audio to the shack or takes it. */
        enum input;
        enum output;
    }

    attribute def AudioEndpointEntry {
        doc /* One AudioEndpoint as the list gives it ('CL-044-07'): its id, its name and its
               label, its direction, whether it is present, and the radio's model where it is the
               radio's. */
        attribute id : String;
        attribute name : String[0..1];
        attribute label : String;
        attribute direction : AudioDirection;
        attribute present : Boolean;
        attribute radioModel : String[0..1];
    }

    attribute def NamedAudioEndpoint {
        doc /* The last known name of an AudioEndpoint the settings name. */
        attribute direction : AudioDirection;
        attribute id : String;
        attribute name : String;
    }

    enum def AudioEndpointFailure {
        doc /* Why a list of the AudioEndpoints failed ('CL-044-07'). */
        enum audioEndpointLimit {
            doc /* An entry has an id or a name that is empty or too long. */
        }
        enum audioUnavailable {
            doc /* The AudioEndpoints could not be read. */
        }
    }

    attribute def RadioPlace {
        doc /* Where the radio is attached to the PC, its container and its USB parent each where
               known, and its model. The container and the USB parent are defined here for each
               thing they are read of, a serial port or an AudioEndpoint, since 'CL-044-07'
               compares those of the one with those of the other. */
        attribute container : String[0..1] {
            doc /* The device container Windows puts the thing's device in: its GUID in braces, in
                   lower case. Absent where Windows gives one of the two that name no device of
                   their own, {00000000-0000-0000-ffff-ffffffffffff} and
                   {00000000-0000-0000-0000-000000000000}, and where it cannot be read. */
        }
        attribute usbParent : String[0..1] {
            doc /* The device instance id, as Windows gives it, of the device directly above the
                   thing's USB device: the hub the USB device is plugged into.
                   The thing's USB device is the nearest device, going up from the thing's own
                   device node, that node first, whose instance id begins with USB\ and has no
                   &MI_ in it, both without regard to case. Devices on the way that are no USB
                   devices are passed over (a serial port of an FTDI converter stands below an
                   FTDIBUS\ node), and so are the interfaces of a composite device (&MI_): the
                   composite device itself is the USB device.
                   Absent where there is no such USB device, where nothing stands above it, and
                   where it cannot be read. A root hub is given as it is; 'CL-044-07' leaves it
                   out of the comparison. */
        }
        attribute model : String[0..1];
    }

    attribute def CatPlace {
        doc /* The serial port and the serial rate at which the radio through CAT answered a
               search ('CL-044-15'). The port is told by its container and its USB parent, as
               RadioPlace defines them, so that it is found again under another COMn name, and by
               its name, which tells two ports of one device apart and finds a port that has
               neither. */
        attribute container : String[0..1];
        attribute usbParent : String[0..1];
        attribute serialPort : String {
            doc /* The port's name COMn, n from 1 to 256 ('CL-044-22'). */
        }
        attribute serialRate : Integer {
            doc /* One of the serial rates of 'CL-044-15'. */
        }
    }

    connection def MostWantedListLink :> HTTP {
        doc /* Club Log's MostWantedList to the settings on their query, carried by HTTP to the
               query's address. */
        end clubLog : ~MostWantedListPort :>> farSide;
        end settings : MostWantedListPort :>> shackSide;
    }

    connection def CountryFileLink :> HTTP {
        doc /* The newest CountryFile of country-files.com to the settings on their query,
               carried by HTTP to the query's address. */
        end countryFiles : ~CountryFilePort :>> farSide;
        end settings : CountryFilePort :>> shackSide;
    }

    port def MostWantedListPort {
        doc /* One query at a time to Club Log. Only a reply for the open query counts. */
        out item mostWantedQuery : MostWantedQuery;
        in item mostWantedDownload : MostWantedDownload;
    }

    item def MostWantedQuery {
        doc /* A query for Club Log's MostWantedList. */
        attribute sourceUrl : String = "https://clublog.org/mostwanted.php?api=1";
    }

    item def MostWantedDownload {
        doc /* Club Log's answer: its status and its body. Without status and body: no answer
               came, the connection failed, or the answer had no status line. With a status,
               without a body: the answer broke off before its body came whole. */
        ref item query : MostWantedQuery {
            doc /* The query it answers. */
        }
        attribute status : Integer[0..1];
        attribute body : AnswerBody[0..1];
    }

    attribute def AnswerBody {
        doc /* The ordered bytes of the reply, read as UTF-8. A truncated or oversized body is
               absent. */
        attribute bytes : Integer[0..*] ordered nonunique;
    }

    port def CountryFilePort {
        doc /* One query at a time to country-files.com. Only a reply for the open query counts.
               */
        out item countryFileQuery : CountryFileQuery;
        in item countryFileDownload : CountryFileDownload;
    }

    item def CountryFileQuery {
        doc /* A query for the newest CountryFile. */
        attribute sourceUrl : String = "http://www.country-files.com/bigcty/cty.dat";
    }

    item def CountryFileDownload {
        doc /* The answer of country-files.com: its status and its body. Without status and
               body: no answer came, the connection failed, or the answer had no status line. With
               a status, without a body: the answer broke off before its body came whole. */
        ref item query : CountryFileQuery {
            doc /* The query it answers. */
        }
        attribute status : Integer[0..1];
        attribute body : AnswerBody[0..1];
    }

    attribute def OperatingStrategy {
        attribute name : String {
            doc /* Nonempty printable ASCII without a leading or trailing space. */
        }
        attribute rankingKeys : RankingKeys;
        attribute autoKeys : AutoKeys;
        attribute operatorAlertSound : OperatorAlertSound[0..1] {
            doc /* The sound of its OperatorAlerts; absent for Off: they are recorded all the same
                   and not heard. */
        }
        attribute highlights : HighlightEntry[15] ordered {
            doc /* Each HighlightClass but newMultiplier exactly once; an earlier entry goes before
                   a later one ('CL-055-07'). */
        }
    }

    attribute def Contest {
        attribute id : String {
            doc /* A nonempty id of lower-case ASCII letters, digits and "_". */
        }
        attribute adifContestId : String[0..1] {
            doc /* The contest's value of ADIF's Contest ID enumeration, letter case aside, as ADIF
                   compares enumeration values, kept and logged as the file writes it; absent where
                   ADIF has none. A QSO under the contest is logged with it as 'contest_id', else
                   with id ('CL-085-02'); a value ADIF keeps for import only (EA-RTTY, RAC, URE-DX,
                   VIRGINIA QSO PARTY) is therefore outside its rule. */
            @FollowsSource { reference = "ADIF 3.1.6, the enumeration Contest ID"; }
            @CoderChoice { what = "a value of the enumeration that ADIF keeps for import only"; }
        }
        attribute name : String {
            doc /* As OperatingStrategy::name, and letter case aside another than that of every
                   other contest of its file and of every built-in operating strategy. */
        }
        attribute contestSpecialActivity : Activity {
            doc /* The special activity the contest is worked in. */
        }
        attribute cqWords : String[0..*] {
            doc /* The contest's own CQ words, each once as in CQDirectiveList. */
        }
        attribute bands : String[1..*] {
            doc /* ADIF band names in lower case, each once. */
            @FollowsSource { reference = "ADIF 3.1.8: the Band enumeration"; }
        }
        attribute duplicateQSORule : DuplicateQSORule;
        attribute pointsRule : PointsRule;
        attribute multiplierRule : MultiplierRule;
        attribute countedModes : CountedModes;
        attribute automationText : String {
            doc /* What its rules say of automatic operation, for the operator; any text, the
                   empty one among them. */
        }
        attribute notes : String[0..*] {
            doc /* What else the operator should know of its rules; any number of them, each any
                   text, the empty one among them. */
        }
        attribute rankingKeys : RankingKeys {
            doc /* A contest has no skipWorked, workedBeforeThing, workedBeforeScope,
                   workedBeforeBasis, minimumSnrDb, workedSince or treat73AsCQ: they are absent or
                   empty. */
            @BuildStatus { build = BuildProgress::partlyBuilt; }
        }
        attribute autoKeys : AutoKeys;
        attribute operatorAlertSound : OperatorAlertSound[0..1];
        attribute highlights : HighlightEntry[16] ordered {
            doc /* As OperatingStrategy::highlights, but with newMultiplier too: each
                   HighlightClass exactly once. */
        }
    }

    attribute def ContestKeys {
        doc /* The keys of a contest the operator can change in place and set back ('CL-216-01'),
               each held to the rule of its feature of Contest. */
        attribute rankingKeys : RankingKeys;
        attribute autoKeys : AutoKeys;
        attribute operatorAlertSound : OperatorAlertSound[0..1];
        attribute highlights : HighlightEntry[16] ordered;
    }

    attribute def KeptContestKeys {
        doc /* The keys the settings keep for one contest. */
        attribute contestId : String {
            doc /* The contest's id, as Contest::id. */
        }
        attribute keys : ContestKeys;
    }

    attribute def RankingKeys {
        doc /* What an operating strategy or a contest sets for the rules of the ranking
               (WsjtRustRankingRules). Under an operating strategy skipWorked, workedBeforeScope,
               workedBeforeBasis, region, minimumSnrDb, workedSince and treat73AsCQ are present.
               No rule of the ranking uses skipWorked, workedBeforeThing, workedBeforeScope or
               workedBeforeBasis; what is worked stands in 'FR-076'. */
        attribute skipWorked : Boolean[0..1] {
            doc /* The operator's setting for stations worked before. */
        }
        attribute workedBeforeThing : WorkedBeforeThing[0..7] {
            doc /* Each once. */
        }
        attribute workedBeforeScope : WorkedBeforeScope[0..1];
        attribute workedBeforeBasis : WorkedBeforeBasis[0..1];
        attribute region : RegionKind[0..1];
        attribute regionContinents : Continent[0..7] {
            doc /* With region selected one at least, each once; with another region, or without
                   one, empty. */
        }
        attribute minimumSnrDb : Integer[0..1] {
            doc /* -50 to 49 ('FR-064'). */
        }
        attribute workedSince : WorkedSince[0..1] {
            doc /* The dates of 'FR-072' ('CL-010-13'); it says nothing of the LoggedLast station
                   ('CL-010-51'). */
        }
        attribute treat73AsCQ : Boolean[0..1];
        attribute dxccEntities : DXCCEntityList;
        attribute states : USStateFilter;
        attribute cqDirectives : CQDirectiveList;
        attribute order : QSOValueCriterion[0..*] ordered {
            doc /* Each criterion once, in order of precedence. */
        }
    }

    enum def WorkedBeforeThing {
        doc /* What of a station can be WorkedBefore: its DXCCEntity, its callsign, the
               first four characters of the grid locator in its message, the zones and the
               continent of its DXCCEntity, the prefix of its callsign. */
        enum dxcc;
        enum callsignKey;
        enum gridKey;
        enum cqZone;
        enum ituZone;
        enum continent;
        enum prefix;
    }

    enum def WorkedBeforeScope {
        doc /* Where a QSO counts: in any QSO, on the station's band in any OperatingMode, on
               that band in the OperatingMode. */
        enum ever;
        enum thisBand;
        enum bandOperatingMode;
    }

    enum def WorkedBeforeBasis {
        doc /* notWorked: no QSO has the thing in the scope. notConfirmed: none has it, or none
               of them is confirmed. */
        enum notWorked;
        enum notConfirmed;
    }

    enum def RegionKind {
        doc /* Every station; a station of another continent than the station's; a station of
               a continent listed. */
        enum 'all';
        enum dx;
        enum selected;
    }

    enum def WindowKind {
        doc /* Which QSOs count for WorkedBefore: all, those of the UTC date of the period
               evaluated, those from a first to a last date. */
        enum 'all';
        enum today;
        enum fromTo;
    }

    attribute def WorkedSince {
        doc /* firstDate and lastDate are present exactly with kind fromTo: with another kind a
               present date, and with fromTo an absent one, is outside its rule. */
        attribute kind : WindowKind;
        attribute firstDate : String[0..1] {
            doc /* With fromTo: a day from 1930 to 2099, as YYYY-MM-DD. */
        }
        attribute lastDate : String[0..1] {
            doc /* With fromTo: as firstDate, and not before it. */
        }
    }

    enum def DXCCEntityEntryKind {
        doc /* The entry is the beginning of a callsign, or the name of a DXCCEntity as the
               CountryFile writes it. */
        enum prefix;
        enum dxccEntity;
    }

    attribute def DXCCEntityEntry {
        attribute kind : DXCCEntityEntryKind;
        attribute value : String {
            doc /* A prefix of 1 to 13 characters of A to Z, 0 to 9 and "/", or a name of 1 to 64
                   characters. */
        }
    }

    attribute def DXCCEntityList {
        doc /* The prefixes and DXCCEntities included and excluded, for the criterion of 'FR-069'.
               Entries may repeat. */
        attribute included : DXCCEntityEntry[0..*];
        attribute excluded : DXCCEntityEntry[0..*];
    }

    attribute def USStateFilter {
        doc /* The two-letter codes of the 50 states and DC included and excluded, each once in a
               list, for the criterion of 'FR-069'. */
        attribute included : String[0..51];
        attribute excluded : String[0..51];
    }

    attribute def CQDirectiveList {
        doc /* The CQ words included and excluded, for the criterion of 'FR-069': words of 1 to 8
               characters of A to Z and 0 to 9, each once in a list. */
        attribute included : String[0..*];
        attribute excluded : String[0..*];
    }

    enum def QSOValueCriterion {
        doc /* The criteria of 'FR-069' under their names in the settings. Class is none of them,
               since no selection sets its place. An ending Band is "on Band" by 'FR-071'. Grid
               stands for the gridSquare, GridField for the gridField. No rule of the ranking has
               snrBucket or cq. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
        enum mostWanted;
        enum notWorkedBeforeDXCCEntity;
        enum notWorkedBeforeDXCCEntityBand;
        enum notWorkedBeforeCallsign;
        enum notWorkedBeforeCallsignBand;
        enum notWorkedBeforeGrid;
        enum notWorkedBeforeGridBand;
        enum notWorkedBeforeGridField;
        enum notWorkedBeforeGridFieldBand;
        enum notWorkedBeforeCQZone;
        enum notWorkedBeforeCQZoneBand;
        enum notWorkedBeforeItuZone;
        enum notWorkedBeforeItuZoneBand;
        enum notWorkedBeforeContinent;
        enum notWorkedBeforeContinentBand;
        enum notWorkedBeforePrefix;
        enum notWorkedBeforePrefixBand;
        enum notWorkedBeforeUSState;
        enum notWorkedBeforeUSStateBand;
        enum snrBucket;
        enum snr;
        enum distance;
        enum distanceSteps3000Km;
        enum distanceSteps500Km;
        enum hearsUs;
        enum cq;
    }

    attribute def AutoKeys {
        doc /* What an operating strategy or a contest sets for the rules of the QSO
               (WsjtRustQSORules) and for Auto. leaveMode with its values ('FR-052'),
               leaveWhenWorkingAnother ('FR-053'), the moveEvery values for the change points and
               cqCalls ('FR-054') are the QSO's ('CL-010-41', 'CL-010-45'); no rule uses
               retryMinutes; the others are Auto's, which also uses the moveEvery values ('FR-059',
               'CL-097-05').
               Of leaveCalls and txChanges only the one of its leaveMode is present. */
        attribute leaveMode : LeaveMode;
        attribute leaveCalls : Integer[0..1] {
            doc /* With calls: 1 to 20. */
        }
        attribute txChanges : Integer[0..1] {
            doc /* With contest: 1 to 20. */
        }
        attribute leaveWhenWorkingAnother : Boolean {
            doc /* Whether the QSO also gives up a station that begins with another, with either
                   LeaveMode ('FR-053', 'CL-010-45'). */
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute moveEveryPSKHeard : Integer {
            doc /* 0 to 20: the UnansweredCalls to a move of Auto's Tx offset ('CL-097-05'), 0 for
                   no such move, and under LeaveMode::contest to a change point ('CL-010-45'). */
        }
        attribute moveEveryPSKNotHeard : Integer {
            doc /* As moveEveryPSKHeard. */
        }
        attribute moveEveryNoPSKSpots : Integer {
            doc /* As moveEveryPSKHeard. */
        }
        attribute cqWhenIdle : Boolean;
        attribute cqWaitPeriods : Integer {
            doc /* 1 to 20. */
        }
        attribute retryMinutes : Integer {
            doc /* 1 to 120: the minutes set for a RetryPause. No rule uses them; its length stands
                   in 'FR-064'. */
        }
        attribute cqQuietPeriods : Integer {
            doc /* 0 to 40. */
        }
        attribute cqCalls : Integer {
            doc /* 1 to 99. */
        }
    }

    enum def LeaveMode {
        doc /* The measure of the CallLimit ('FR-052', 'CL-010-45'): a number of UnansweredCalls or
               of change points. */
        enum calls;
        enum contest;
    }

    enum def OperatorAlertSound {
        doc /* The sounds of the OperatorAlerts, distinct from one another. */
        enum oldPhone;
        enum bell;
        enum chime;
        enum beep;
    }

    enum def HighlightClass {
        doc /* Ranking selects the highlight by these classes, each for the messages to which
               'CL-055-07' lets it apply.
               Names beginning with notWorkedBefore match the corresponding NotWorkedBeforeFlag. */
        enum toOwnCallsign {
            doc /* A message to the shack's callsign. */
        }
        enum namesOwnCallsign {
            doc /* A message that names the shack's callsign elsewhere. */
        }
        enum notWorkedBeforeContinent;
        enum notWorkedBeforeContinentBand;
        enum notWorkedBeforeCQZone;
        enum notWorkedBeforeCQZoneBand;
        enum notWorkedBeforeItuZone;
        enum notWorkedBeforeItuZoneBand;
        enum notWorkedBeforeDXCCEntity;
        enum notWorkedBeforeDXCCEntityBand;
        enum notWorkedBeforeGrid;
        enum notWorkedBeforeGridBand;
        enum notWorkedBeforeCallsign;
        enum notWorkedBeforeCallsignBand;
        enum cq {
            doc /* Every message worth a call ('CL-055-07'), whatever its station brings. */
        }
        enum newMultiplier {
            doc /* A message whose station brings a new Multiplier; a contest's class alone. */
        }
    }

    attribute def HighlightEntry {
        doc /* One HighlightClass of an operating strategy or a contest, with its highlight. */
        attribute highlightClass : HighlightClass;
        attribute on : Boolean {
            doc /* false: the class gives no row a highlight. */
        }
        attribute background : String {
            doc /* The highlight, present also while on is false: "#" and six characters of 0 to 9
                   and a to f, two each for red, green and blue in sRGB (#ff6666). */
        }
    }

    attribute def BuiltinOperatingStrategies {
        doc /* The built-ins are those of 'FR-073' in its order, Default first.
               AutoKeys::leaveWhenWorkingAnother ships true in Default and false in every other
               built-in and every contest. The shared highlight defaults also apply to a strategy
               read without highlights. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
        attribute defaultName : String = "Default";
        attribute base : OperatingStrategy {
            :>> operatorAlertSound default ();
            :>> highlights = (
                new HighlightEntry(highlightClass = HighlightClass::toOwnCallsign,
                    on = true, background = "#ff6666"),
                new HighlightEntry(highlightClass = HighlightClass::namesOwnCallsign,
                    on = true, background = "#ffff00"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeContinent,
                    on = true, background = "#ff9900"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeContinentBand,
                    on = true, background = "#ffcc88"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeCQZone,
                    on = true, background = "#00ccff"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeCQZoneBand,
                    on = true, background = "#99e6ff"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeItuZone,
                    on = false, background = "#a6ff00"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeItuZoneBand,
                    on = false, background = "#ddff99"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeDXCCEntity,
                    on = true, background = "#ff00ff"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeDXCCEntityBand,
                    on = true, background = "#ffaaff"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeGrid,
                    on = false, background = "#ff0063"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeGridBand,
                    on = false, background = "#ff99c2"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeCallsign,
                    on = false, background = "#ffbf00"),
                new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeCallsignBand,
                    on = false, background = "#ffe499"),
                new HighlightEntry(highlightClass = HighlightClass::cq,
                    on = true, background = "#66ff66"));
        }
    }

    enum def DuplicateQSORule {
        doc /* When a second QSO with a station counts nothing, by the contest's rules: on the
               same band; on the same band in the same class of modes, phone, CW or digital;
               on any band; on the same band from the same grid
               locator. */
        enum perBand;
        enum perBandClassMode;
        enum perCallsign;
        enum perBandGrid;
    }

    enum def PointsRule {
        doc /* Ranking uses this rule for each counted QSO ('CL-063-09'). */
        enum onePlusPer3000Km;
        enum onePlusPer500KmUp;
        enum fieldDayPoints;
        enum vhfJanuary;
        enum vhfJuneSeptember;
        enum kilometres;
        enum onePerCallsign;
    }

    enum def MultiplierRule {
        doc /* What counts as a Multiplier: nothing; each first two characters of a grid
               locator on each band; each first four on each band. */
        enum noMultiplier;
        enum fieldPerBand;
        enum gridPerBand;
    }

    enum def CountedModes {
        doc /* The ADIF modes whose QSOs a contest counts: FT8 and FT4; every mode that is
               neither CW nor phone; those without RTTY; every mode. Phone is SSB, USB, LSB, AM,
               FM and DIGITALVOICE. */
        enum ft8FT4;
        enum digital;
        enum digitalNoRTTY;
        enum any;
    }

    attribute def ContestTable {
        doc /* The highlight defaults for contests and contest keys read without highlights. */
        attribute contestHighlights : HighlightEntry[16] ordered = (
            new HighlightEntry(highlightClass = HighlightClass::toOwnCallsign,
                on = true, background = "#ff6666"),
            new HighlightEntry(highlightClass = HighlightClass::namesOwnCallsign,
                on = true, background = "#ffff00"),
            new HighlightEntry(highlightClass = HighlightClass::newMultiplier,
                on = true, background = "#0066ff"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeContinent,
                on = true, background = "#ff9900"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeContinentBand,
                on = true, background = "#ffcc88"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeCQZone,
                on = true, background = "#00ccff"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeCQZoneBand,
                on = true, background = "#99e6ff"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeItuZone,
                on = false, background = "#a6ff00"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeItuZoneBand,
                on = false, background = "#ddff99"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeDXCCEntity,
                on = true, background = "#ff00ff"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeDXCCEntityBand,
                on = true, background = "#ffaaff"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeGrid,
                on = false, background = "#ff0063"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeGridBand,
                on = false, background = "#ff99c2"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeCallsign,
                on = false, background = "#ffbf00"),
            new HighlightEntry(highlightClass = HighlightClass::notWorkedBeforeCallsignBand,
                on = false, background = "#ffe499"),
            new HighlightEntry(highlightClass = HighlightClass::cq,
                on = true, background = "#66ff66"));
    }

    attribute def MostWantedList {
        doc /* Club Log's MostWantedList: the UTC date it was taken, YYYY-MM-DD, and its rows. */
        attribute date : String;
        attribute rows : MostWantedRow[1..*] ordered {
            doc /* In the order of their rank, from the lowest; no rank twice and no ADIF number
                   twice. */
        }
    }

    attribute def MostWantedRow {
        doc /* One row of the MostWantedList: the Most Wanted rank and the ADIF number of a
               DXCCEntity, each a positive whole number. */
        attribute mostWantedRank : Integer;
        attribute adifNumber : Integer;
    }

    attribute def CountryFile {
        doc /* AD1C's file of the DXCCEntity of each callsign prefix, with its DXCCEntities
               and their entries for lookup ('CL-055-03'). */
        attribute dxccEntities : DXCCEntity[1..*] ordered {
            doc /* In the order of the file. */
        }
        attribute entries : CountryFileEntry[0..*] {
            doc /* One for each key. */
        }
        attribute bundledVersion : String = "VER20250115" {
            doc /* The version of the file the shack ships: cty.dat as WSJT-X at 0f7d592 ships
                   it. */
        }
    }

    attribute def CountryFileEntry {
        doc /* One entry of the CountryFile: its key, whether it is exact, the DXCCEntity it
               belongs to, and what it says in its place for the CQ zone, the ITU zone, the
               continent and the position, each absent where it says nothing. */
        attribute key : String {
            doc /* In capitals. */
        }
        attribute exact : Boolean {
            doc /* "=" stands before it: an entry for a whole callsign. */
        }
        attribute dxccEntity : DXCCEntity {
            doc /* One of the file's dxccEntities. */
        }
        attribute cqZone : Integer[0..1];
        attribute ituZone : Integer[0..1];
        attribute continent : Continent[0..1];
        attribute latitude : Real[0..1] {
            doc /* Degrees, positive north. */
        }
        attribute longitude : Real[0..1] {
            doc /* Degrees, positive east. */
        }
    }

    enum def CountryFileSource {
        doc /* Where the CountryFile in use comes from: shipped with the shack, or fetched. */
        enum bundled;
        enum fetched;
    }

    attribute def CountryFileStatus {
        doc /* The CountryFile in use, as the ShackUI shows it. */
        attribute source : CountryFileSource;
        attribute version : String[0..1] {
            doc /* Its version entry, VER and eight digits; absent when it has none. */
        }
        attribute dxccEntityCount : Integer;
        attribute dxccEntityNames : String[1..*] {
            doc /* The names of its DXCCEntities, as the file writes them. */
        }
    }

    attribute def DXCCEntity {
        attribute name : String {
            doc /* The name as the CountryFile writes it. */
        }
        attribute shownName : String {
            doc /* The name shown: 1 to 40 printable ASCII characters. */
        }
        attribute primaryPrefix : String;
        attribute continent : Continent;
        attribute cqZone : Integer {
            doc /* 0 to 40. */
        }
        attribute ituZone : Integer {
            doc /* 0 to 90. */
        }
        attribute latitude : Real {
            doc /* Degrees, positive north. */
        }
        attribute longitude : Real {
            doc /* Degrees, positive east. */
        }
        attribute dxccNumber : Integer[0..1] {
            doc /* The ADIF number from dxcc-entity-numbers.json, absent for a name outside the
                   table. */
        }
    }

    calc def DXCCEntityOf {
        doc /* The DXCCEntity of a callsign by the CountryFile; none for a callsign no prefix
               covers ('CL-055-03'). Every part that needs one takes it so. */
        in ofCallsign : String;
        in countryFile : CountryFile;
        return : DXCCEntity[0..1];
    }

    calc def NearestDXCCEntity {
        doc /* The DXCCEntity of the CountryFile whose position is nearest to a point
               ('CL-055-03'). Every part that needs one takes it so. */
        in latitude : Real;
        in longitude : Real;
        in countryFile : CountryFile;
        return : DXCCEntity;
    }

    enum def Continent {
        doc /* The continents as the CountryFile writes them. */
        enum AF;
        enum AN;
        enum AS;
        enum EU;
        enum NA;
        enum OC;
        enum SA;
    }

    attribute def WantedEntry {
        doc /* One entry of the wanted list: a callsign, or a pattern with "*" for any run of
               characters and "?" for one, of 1 to 13 characters of A to Z, 0 to 9, "/", "*" and
               "?" with at least one letter; and when it was put on, in ms of UTC. */
        attribute pattern : String;
        attribute addedUTCMs : Integer;
    }

    item def WantedWorked :> SettingsRequest {
        doc /* An exact entry of the wanted list is worked: the settings take it off. It carries
               no expectedRevision. */
        attribute pattern : String {
            doc /* A callsign: of WantedEntry's form, without "*" and "?". */
        }
    }

    attribute def CabrilloHeader {
        doc /* The values of a Cabrillo file's header the operator gives, as WSJT-X's Export
               Cabrillo keeps them; each absent until he sets it. Each value present is not
               empty and holds no line feed and no carriage return: a header value of Cabrillo
               3.0 is one line. */
        attribute location : String[0..1];
        attribute contestName : String[0..1];
        attribute headerCallsign : String[0..1];
        attribute categoryOperator : String[0..1];
        attribute categoryTransmitter : String[0..1];
        attribute categoryPower : String[0..1];
        attribute categoryAssisted : String[0..1];
        attribute categoryBand : String[0..1];
        attribute claimedScore : String[0..1];
        attribute operators : String[0..1];
        attribute club : String[0..1];
        attribute operatorName : String[0..1];
        attribute address1 : String[0..1];
        attribute address2 : String[0..1];
    }

    attribute def WorkingFrequency {
        doc /* One row of the working frequencies. */
        attribute operatingMode : OperatingMode;
        attribute band : String {
            doc /* A band name of ADIF 3.1.8, in lower case. */
        }
        attribute dialFrequency : FrequencyValue {
            doc /* In whole Hz, within the limits of its band as ADIF 3.1.8 gives them. */
        }
    }

    port def OperatingModePort {
        doc /* Written from the station's side: its OperatingMode and a refusal go out, a request
               for another comes in. The controls use the conjugate. */
        out attribute operatingMode : OperatingMode;
        in item setOperatingMode : SetOperatingMode {
            doc /* A request for another OperatingMode. */
        }
        out item operatingModeRefused : OperatingModeRefused {
            doc /* The request was refused ('CL-119-09'). */
        }
    }

    item def OperatingModeRefused {
        doc /* The station refused another OperatingMode because something that uses it runs. */
        attribute whatRuns : WhatRuns;
    }

    item def SetOperatingMode {
        doc /* The operator's request to the station for another OperatingMode. */
        attribute operatingMode : OperatingMode;
    }

    attribute def StationRecord {
        doc /* What the settings keep for one station under its letter from one run to the next:
               its whole state but what would transmit by itself ('CL-045-04'): its band, its
               OperatingMode, the name of its operating strategy, its special activity and QSO
               exchange, its Rx offset, its Tx offset, its Tx power, its propagation mode and its
               ignoreList. The station and its slice twin own these values while the shack runs; the
               record is no copy. */
        attribute stationLetter : String {
            doc /* A to F; the key of the record. */
        }
        attribute band : String[0..1] {
            doc /* Absent, or a band name of ADIF 3.1.8 in lower case. */
        }
        attribute operatingMode : OperatingMode;
        attribute selectedStrategyName : String {
            doc /* The name of the station's selectedStrategy: any text, as the station gives it.
                   It is checked neither against operatingStrategies nor against the rule of
                   OperatingStrategy::name, since the record is the station's ('CL-045-04'); a
                   name the settings do not hold gives Default at the start ('CL-063-03'). */
        }
        attribute specialActivity : Activity;
        attribute qsoExchange : String[0..1] {
            doc /* Any text, as the station gives it. */
        }
        attribute rxOffset : FrequencyValue[0..1] {
            doc /* Absent, or whole Hz from 0; receive owns its range. */
        }
        attribute txOffset : FrequencyValue[0..1] {
            doc /* Absent, or whole Hz from 0; transmit owns its range. */
        }
        attribute txPower : String[0..1] {
            doc /* Any text. */
        }
        attribute propagationMode : String[0..1] {
            doc /* Any text. */
        }
        attribute ignoreList : String[0..*] ordered {
            doc /* Any texts, as the station gives them; ranking owns what an entry is. */
        }
    }

    attribute def RadioChoice {
        doc /* A radio of the list: its model as the list names it, how it is reached, and the
               slices it offers. */
        attribute model : String {
            doc /* Not empty. */
        }
        attribute kind : RadioKind;
        attribute slicesOffered : Integer {
            doc /* 1 with kind cat; with kind flexRadio a whole number from 1, whatever its model,
                   on FlexRadio's list or not, so that a radio found is always named
                   ('CL-005-02'). A FlexRadio of radioList offers its model's slices as FlexRadio
                   gives them, FLEX-6700's 8 among them. Of these at most six are counted: the radio
                   controller's slicesOffered, and with it the stations and the upper bound of
                   sliceCount, is at most 6 ('CL-044-15', 'CL-005-02'). */
        }
    }

    enum def RadioKind {
        doc /* How the radio is reached. */
        enum cat;
        enum flexRadio;
    }

    attribute def StationUIPlace {
        doc /* Where one StationUI shows: as a tab, or detached as its own window at a place. */
        attribute stationLetter : String {
            doc /* A to F. */
        }
        attribute detached : Boolean;
        attribute windowPlace : String[0..1] {
            doc /* The detached window's place and size, as the browser gives them; any text,
                   present or absent whatever detached is, kept for the next time the StationUI
                   is detached. */
        }
    }

    attribute def DisplaySettings {
        doc /* How every StationUI shows what the owners give, one value for every StationUI;
               the operator chooses each in the ShackUI's settings or at a waterfall. */
        attribute theme : Theme default Theme::dark;
        attribute waterfallRows : WaterfallRows default WaterfallRows::detailed;
        attribute zeroDb : Integer default 0;
        attribute gainDb : Integer default 50;
        attribute speed : Real default 1.0 {
            doc /* A factor without unit of the height of a received period in the waterfall, 1.0
                   its default: from 0.5 to 8.0, a multiple of the UI's
                   DisplayLevels::speedStep. */
        }
        attribute flatten : Boolean default true {
            doc /* Receive gives the waterfall its rows flattened ('CL-006-03'). */
        }
        attribute spectrumLine : Boolean default false;
        attribute signalHeightPx : Integer[0..1] {
            doc /* Absent: the default height; else a whole number of CSS pixels from 1. */
        }
        attribute distanceInMiles : Boolean default false;
        attribute alertSound : Boolean default false;
        attribute alertNotification : Boolean default false;
        attribute txMessagesToRxFrequency : Boolean default true;
        attribute showFoxCodes : Boolean default false;
        attribute waterfallCallsigns : Boolean default true;
        assert constraint ranges {
            zeroDb >= -30 and zeroDb <= 30 and gainDb >= 10 and gainDb <= 80 and speed >= 0.5
                and speed <= 8.0
        }
    }

    enum def Theme {
        enum day;
        enum dark;
        enum night;
    }

    enum def WaterfallRows {
        doc /* The rows the waterfall shows: receive's detailed rows, its spectrum rows, or none.
               */
        enum detailed;
        enum thin;
        enum off;
    }

    enum def OperatingMode :> OperatingModeEntry {
        enum ft8 {
            attribute :>> properties : FT8Properties;
        }
        enum ft4 {
            attribute :>> properties : FT4Properties;
        }
    }

    attribute def OperatingModeEntry {
        doc /* What every OperatingMode has. */
        attribute properties : OperatingModeProperties;
    }

    attribute def OperatingModeProperties {
        doc /* What belongs to an OperatingMode and can differ between them, for every part that
               needs it. */
        attribute periodMs : Integer {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline, Protocol.md 2.1, 2.8"; }
        }
        attribute nominalStartMs : Integer {
            doc /* From the start of the period to the start of a signal with a dt of zero. */
            @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 2.8"; }
        }
        attribute bandwidthHz : Real {
            doc /* The width a signal has on the air, as the waterfall shows it. */
            @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 2.1"; }
        }
        attribute signalWidthHz : Integer {
            doc /* The width kept free for a signal from its offset up when a Tx offset is judged
                   or chosen; at least bandwidthHz. */
        }
        attribute lowestSlotOffsetHz : Integer {
            doc /* The lowest Tx offset of a free slot. */
        }
        attribute highestSlotOffsetHz : Integer {
            doc /* The highest Tx offset of a free slot. */
        }
        attribute modeField : String {
            doc /* The ADIF field MODE of the record of a QSO. */
        }
        attribute submodeField : String[0..1] {
            doc /* The ADIF field SUBMODE of the record of a QSO, absent for a mode without one. */
        }
        attribute hasHound : Boolean {
            doc /* Whether a station can be a Hound. */
        }
        attribute thanksWithNextMessage : Boolean {
            doc /* Whether in the RTTY Roundup the thanks for a QSO go out together with the next
                   message. */
        }
    }

    attribute def FT8Properties :> OperatingModeProperties {
        attribute periodMs redefines OperatingModeProperties::periodMs = 15000;
        attribute nominalStartMs redefines OperatingModeProperties::nominalStartMs = 500;
        attribute bandwidthHz redefines OperatingModeProperties::bandwidthHz = 50.0;
        attribute signalWidthHz redefines OperatingModeProperties::signalWidthHz = 50;
        attribute lowestSlotOffsetHz redefines OperatingModeProperties::lowestSlotOffsetHz = 300;
        attribute highestSlotOffsetHz redefines OperatingModeProperties::highestSlotOffsetHz = 2650;
        attribute modeField redefines OperatingModeProperties::modeField = "FT8";
        attribute submodeField redefines OperatingModeProperties::submodeField [0];
        attribute hasHound redefines OperatingModeProperties::hasHound = true;
        attribute thanksWithNextMessage
            redefines OperatingModeProperties::thanksWithNextMessage = false;
    }

    attribute def FT4Properties :> OperatingModeProperties {
        attribute periodMs redefines OperatingModeProperties::periodMs = 7500;
        attribute nominalStartMs redefines OperatingModeProperties::nominalStartMs = 500;
        attribute bandwidthHz redefines OperatingModeProperties::bandwidthHz = 83.333333;
        attribute signalWidthHz redefines OperatingModeProperties::signalWidthHz = 90;
        attribute lowestSlotOffsetHz redefines OperatingModeProperties::lowestSlotOffsetHz = 300;
        attribute highestSlotOffsetHz redefines OperatingModeProperties::highestSlotOffsetHz = 2610;
        attribute modeField redefines OperatingModeProperties::modeField = "MFSK";
        attribute submodeField redefines OperatingModeProperties::submodeField = "FT4";
        attribute hasHound redefines OperatingModeProperties::hasHound = false;
        attribute thanksWithNextMessage
            redefines OperatingModeProperties::thanksWithNextMessage = true;
    }

    enum def AnswerCallers {
        doc /* The values of the setting Answer callers ('FR-063'). */
        @BuildStatus { build = BuildProgress::built; }
        enum afterCQ {
            doc /* "After a CQ". */
        }
        enum always {
            doc /* "Always". */
        }
    }

    enum def DecodeDepth {
        doc /* How deep the decoder searches: WSJT-X's ndepth 1, 2, 3. */
        enum fast {
            doc /* Fast, ndepth 1. */
        }
        enum normal {
            doc /* Normal, ndepth 2. */
        }
        enum deep {
            doc /* Deep, ndepth 3. */
        }
    }

    port def StrategySelectionPort {
        doc /* Written from the station's side: its operating strategy, its special activity, its
               QSO exchange, its Tx power, its propagation mode and a refusal go out; a request for
               another comes in. The controls use the conjugate. */
        out attribute selectedStrategy : OperatingStrategy;
        out attribute specialActivity : Activity;
        out attribute qsoExchange : String[0..1];
        out attribute txPower : String[0..1];
        out attribute propagationMode : String[0..1];
        in item setOperatingStrategy : SetOperatingStrategy {
            doc /* A request for another operating strategy. */
        }
        in item setSpecialActivity : SetSpecialActivity {
            doc /* A request for another special activity and QSO exchange. */
        }
        in item setLogFields : SetLogFields {
            doc /* A request for another Tx power and propagation mode. */
        }
        out item strategySelectionRefused : StrategySelectionRefused {
            doc /* A request was refused ('CL-119-09'). */
        }
    }

    item def StrategySelectionRefused {
        doc /* The station refused another operating strategy, special activity or log fields
               because something that uses them runs. */
        attribute whatRuns : WhatRuns;
    }

    item def SetLogFields {
        doc /* The operator's request to the station for the Tx power and the propagation mode
               its QSOs are logged with; an absent value takes the station's away. */
        attribute txPower : String[0..1];
        attribute propagationMode : String[0..1];
    }

    item def SetOperatingStrategy {
        doc /* The operator's request to the station for another operating strategy. */
        attribute name : String {
            doc /* The name of the strategy. */
        }
    }

    enum def SelectionEnd {
        doc /* What ended the selection of a contest without a request, at the shack's start: the
               ContestFile then in use leaves the contest out. */
        enum contestLeftOut;
    }

    item def SetSpecialActivity {
        doc /* The operator's request to the station for another special activity, with the QSO
               exchange that goes with it. */
        attribute specialActivity : Activity;
        attribute qsoExchange : String[0..1];
    }
}
