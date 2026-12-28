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
        attribute callsign : String default "" {
            doc /* Empty at first, as in WSJT-X ('CL-005-02'). */
        }
        attribute gridLocator : String default "" {
            doc /* Empty at first, as in WSJT-X ('CL-005-02'). */
        }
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
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: widgets/logqso.cpp, SaveComments "
                    + "and LogComments of loadSettings and storeSettings, off at the first start";
            }
        }
        attribute retainTxPower : Boolean default false {
            doc /* A station's Tx power is kept from one run to the next; off at first. WSJT-X's
                   Retain of the Tx power. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: widgets/logqso.cpp, SaveTxPower "
                    + "and TxPower of loadSettings and storeSettings, off at the first start";
            }
        }
        attribute retainPropagationMode : Boolean default false {
            doc /* A station's propagation mode is kept from one run to the next; off at first.
                   WSJT-X's Retain of the propagation mode. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: widgets/logqso.cpp, SavePropMode "
                    + "and PropMode of loadSettings and storeSettings, off at the first start";
            }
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
                   the radio settings is refused ('CL-119-09'). The stations' transmits own it; the
                   shack binds the settings to it. */
        }
        attribute tuneOnAtStations : Boolean[0..6] {
            doc /* Whether a Tune, a level finding among them, is on, of each station; while one
                   is, a change of the radio settings is refused ('CL-119-09'). The stations'
                   transmits own it; the shack binds the settings to it. */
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
            doc /* The radios the operator chooses from, as WSJT-X's list of rigs: made from
                   hamlibRigs and the FlexRadio models.
                   The rigs of kind cat, each with slicesOffered 1, are every rig of hamlibRigs on
                   a serial port (HamlibRig::onSerialPort), since a radio through CAT is reached
                   over a serial port only (CAT, 'CL-044-22'); a rig of another port type
                   (network, USB or none: rigctl over the network, FLRig and the Dummy among them)
                   is not listed. The model of such a rig is its manufacturer name and its model
                   name, each without blanks at its ends, joined by one blank, also where one of
                   them is empty (Icom IC-7300; an empty manufacturer gives a model that begins with
                   the blank), as WSJT-X names it.
                   The FlexRadio models are each of kind flexRadio with the slices it offers, its
                   independent receivers: FLEX-6300 2, FLEX-6500 4, FLEX-6700 8, FLEX-6400 2,
                   FLEX-6400M 2, FLEX-6600 4, FLEX-6600M 4, FLEX-8400 2, FLEX-8400M 2, FLEX-8600 4,
                   FLEX-8600M 4, AU-510 2, AU-510M 2, AU-520 4, AU-520M 4; the discontinued models
                   among them ('CL-005-09'). Of a model's slices at most six are counted
                   (RadioChoice::slicesOffered).
                   Two models are the same exactly when they are the same text, code point by code
                   point; letter case counts. Each model stands once in radioList: of the serial
                   rigs of hamlibRigs each model stands once, whatever other rigs of hamlibRigs
                   have that model, and a rig's model holds the joining blank, which no FlexRadio
                   model holds.
                   radioList is one list sorted by model, by Unicode code point, a model before
                   every longer one it begins, as WSJT-X shows its rigs sorted by their key; the
                   FlexRadio models stand by their model among the rigs. */
            @FollowsSource {
                reference = "FlexRadio's pages, the independent receivers of each model its "
                    + "slices: https://www.flexradio.com/6300-6500-6700-model-comparison/ , "
                    + "https://www.flexradio.com/6400-6600-model-comparison/ , "
                    + "https://www.flexradio.com/aurora-model-comparison/ , "
                    + "and the product pages below https://www.flexradio.com/products/ : "
                    + "flex-8400-signature-series-sdr-transceiver/ , "
                    + "flex-8400m-signature-series-sdr-transceiver/ , "
                    + "flex-8600-signature-series-sdr-transceiver/ , "
                    + "flex-8600m-signature-series-sdr-transceiver/";
            }
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: Transceiver/HamlibTransceiver.cpp "
                    + "register_callback, the key of a rig its manufacturer and model name "
                    + "joined by a blank, kept in a map by that key";
            }
            @DiffersFromSource {
                what = "WSJT-X lists every Hamlib rig, those of the network and None among them; "
                    + "radioList lists only those on a serial port, since a radio through CAT is "
                    + "reached over a serial port only (CAT, 'CL-044-22').";
            }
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
            doc /* The shack's own id: seven lower-case hexadecimal digits drawn at random at each
                   start at which the part shackSettings counts as never kept ('CL-005-01'), also
                   where another part is kept, and from the next keeping of shackSettings on, that
                   of a CreateSettings ('CL-005-24') among them, kept with it; changed by no request
                   ('CL-005-02'). It tells the shack from another of the same callsign
                   ('CL-039-27'). */
            @CoderChoice { what = "when shackId is kept"; }
        }
        attribute settingsDirectory : String[0..1] {
            doc /* The directory of the settings' files (SettingsFiles), as the small file in the
                   dataDirectory names it; absent: the dataDirectory. The next start of
                   the program uses the directory a change names; where that holds no settings, the
                   change itself writes them there ('CL-005-02'), unless it names the missing
                   directory ('CL-005-01'). Absent, or an absolute path of a directory as the PC's
                   operating system takes it; an empty text and a relative path are outside its
                   rule. A change of it while settingsQuestion is not none writes no settings
                   ('CL-005-24'). */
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
            doc /* The band pictures take PSK Reporter's spots ('CL-039-20'); on at first. */
        }
        attribute pskSpotsUsed : Boolean default true {
            doc /* Ranking, Auto and the UI are given what the spots say ('CL-039-20'); it counts
                   only while pskSpotsRead is on; on at first. */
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
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: PSKReporter of Configuration.cpp, "
                    + "saved with the settings and off at the first start";
            }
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
        attribute renamedStrategies : RenamedStrategy[0..*] ordered {
            doc /* The saved operating strategies read under another name at this start, until
                   the next change of the strategies ('CL-005-01'). */
        }
        attribute operatingStrategies : OperatingStrategy[*] ordered {
            doc /* Every built-in operating strategy, Default first, in their order, changed or
                   not, and after them the operator's own, at most
                   strategyLimits::operatingStrategiesMax of his own. */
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
        attribute strategyLimits : StrategyLimits;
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
            doc /* The stations the operator wants called first, in the order he put them on,
                   at most strategyLimits::wantedListMax. */
        }
        attribute shackContinent : Continent[0..1] {
            doc /* The continent the operator sets for the shack; absent until he sets one. */
        }
        attribute cqWords : String[0..*] {
            doc /* The shack's own CQ words: a CQ with one of them is for the station. Each word as
                   a word of CQDirectiveList, each once, at most strategyLimits::cqDirectivesMax;
                   empty at first. */
        }
        attribute cabrilloHeader : CabrilloHeader;
        attribute workingFrequencies : WorkingFrequency[*] ordered {
            doc /* WSJT-X's default working frequencies at the first start and after a
                   ResetFrequencies ('CL-039-01'): every FT8 and every FT4 row, of every region,
                   the DXpedition rows among them. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: default_frequency_list of "
                    + "models/FrequencyList.cpp, its FT8 and FT4 rows";
            }
        }
        attribute holdTx : Boolean default false {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: widgets/mainwindow_settings.cpp, "
                    + "HoldTxFreq saved with the settings and off at the first start";
            }
        }
        attribute foxVerificationURL : String default "https://www.9dx.cc" {
            doc /* The OTP URL: the address of the Fox verifier, https://www.9dx.cc at first.
                   WSJT-X's OTP URL. An absolute URL beginning with "http://" or "https://" and a
                   host. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: OTPUrl of Configuration.cpp, "
                    + "FOXVERIFIER_DEFAULT_BASE_URL of Network/FoxVerifier.hpp";
            }
        }
        attribute enableAP : Boolean default false {
            doc /* WSJT-X's Enable AP: in FT8 the decoder tries a-priori decoding, under the hound
                   also while it is off ('CL-007-10'); off at first. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: the Decode menu's Enable AP "
                    + "(actionEnable_AP_FT8 and lft8apon of widgets/mainwindow.cpp; FT8AP of "
                    + "widgets/mainwindow_settings.cpp, off at the first start)";
            }
        }
        attribute decodeDepth : DecodeDepth default DecodeDepth::deep {
            doc /* WSJT-X's Decode depth; deep at first. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: the Decode menu's Fast, Normal "
                    + "and Deep (m_ndepth of widgets/mainwindow.cpp; NDepth of "
                    + "widgets/mainwindow_settings.cpp, Deep at the first start)";
            }
        }
        attribute superFoxTolerance : Integer default 50 {
            doc /* WSJT-X's F Tol of a Hound, 1 to 100 Hz, 50 at first: how far from the Rx offset
                   the decoder looks for a SuperFox signal. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: F Tol in FT8 under the Hound "
                    + "(sbFtol of widgets/mainwindow.ui; Ftol_SF of widgets/mainwindow.cpp, 50 "
                    + "at the first start)";
            }
        }
        assert constraint toleranceRange { superFoxTolerance >= 1 and superFoxTolerance <= 100 }
        attribute split : SplitOperation default SplitOperation::noSplit {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: Split Operation with None, Rig "
                    + "and Fake It (split_mode_button_group and SplitMode of Configuration.cpp, "
                    + "saved with the settings and None at the first start; SplitMode of "
                    + "Transceiver/TransceiverFactory.hpp)";
            }
        }
        attribute rememberTuneLevel : Boolean default false {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: Remember power settings by "
                    + "band, Tune (checkBoxPwrBandTuneMemory and pwrBandTuneMemory of "
                    + "Configuration.cpp, saved with the settings and off at the first start)";
            }
        }
        attribute keptAudioDrives : BandLevel[0..*] {
            doc /* The audio drives of the bands as the settings keep them between runs of the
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
            doc /* The output powers of the bands as the settings keep them between runs of the
                   shack. The settings own it; the transmitter twin takes them as its txPowers at
                   the shack's start and asks the settings to keep its own. Each band once, as
                   keptAudioDrives; its powerPct from 1 to 100, as a SetTxPower takes it. */
        }
        attribute keptCommonAudioDrive : Integer default 0 {
            doc /* The last audio drive set outside a Tune tone, which a band without an entry
                   starts from, as the settings keep it from one run to the next, in dB as the
                   radio controller's AudioDrive gives it (0 dB plays a waveform of peak 1 at
                   AudioDrive::playbackScale): a whole number from AudioDrive::levelMinDb to
                   AudioDrive::levelMaxDb; 0 at first. The settings own it; the transmitter twin
                   takes it at the shack's start and asks the settings to keep its own. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: OutAttenuation of "
                    + "widgets/mainwindow_settings.cpp, saved with the settings and 0 at the "
                    + "first start";
            }
        }
        attribute saving : Boolean {
            doc /* A request is not yet kept, or a keeping of the names of the AudioEndpoints is
                   open ('CL-005-02', 'CL-044-07'). The settings own it; the shack waits for it at
                   its end. */
        }
        attribute inputAudioEndpoint : String[0..1] {
            doc /* The id of the input AudioEndpoint of a radio through CAT; none at first. WSJT-X's
                   Soundcard Input. Absent, or an id of 1 to AudioEndpointNaming::maxTextBytes
                   bytes; an id that is not present is taken, and the list shows it not present
                   ('CL-044-07'). */
        }
        attribute outputAudioEndpoint : String[0..1] {
            doc /* The id of the output AudioEndpoint of a radio through CAT; none at first.
                   WSJT-X's Soundcard Output. Its rule is inputAudioEndpoint's. */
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
                   AudioEndpoints marks the radio's ('CL-044-07'); absent while it is not known. The
                   radio controller owns it ('CL-044-24'); the shack binds the settings to it. */
        }
        attribute catPlace : CatPlace[0..1] {
            doc /* Where the radio through CAT that radio names last answered a search, its serial
                   port and serial rate, which the next search asks first ('CL-044-15'); absent at
                   first. Only the radio controller names it, and a change that gives radio another
                   value makes it absent ('CL-005-02'). No UI shows it, and the operator link
                   gives it to every BrowserPage at the opening of its socket, with no tab of
                   Settings ('CL-003-08'); no radio setting. */
        }
        attribute audioEndpointNaming : AudioEndpointNaming;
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
                   multicastTtl 1 and no multicastInterface ('CL-040-01'). WSJT-X's UDP Server. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: UDPServer and UDPServerPort of "
                    + "Configuration.cpp, 127.0.0.1 and 2237 at the first start";
            }
        }
        attribute tqslPath : String[0..1] {
            doc /* The path of ARRL's program TQSL on the shack's PC, by which the shack log
                   uploads to LoTW ('CL-010-33'); absent at first. Else not empty; none is
                   given by an empty path. */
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
        bind settingsPort.pskSpotsUsed = pskSpotsUsed;
        bind settingsPort.shackId = shackId;
        bind settingsPort.pskSpotsBroker = pskSpotsBroker;
        bind settingsPort.receptionReportsSent = receptionReportsSent;
        bind settingsPort.revision = revision;
        bind settingsPort.strategiesRevision = strategiesRevision;
        bind settingsPort.wantedListRevision = wantedListRevision;
        bind settingsPort.unusableSaved = unusableSaved;
        bind settingsPort.renamedStrategies = renamedStrategies;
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
        doc /* Written from the settings' side: the values and the answers go out, the requests
               come in. The parts that use them use the conjugate.
               Every request (SettingsRequest) is answered by exactly one of SettingsTaken,
               SettingsRefused and SettingsFailed, which names it (request) and goes only to the
               part that sent it, over the connection it came over. A ListAudioEndpoints is
               answered with SettingsTaken once audioEndpoints and audioEndpointFailure are
               renewed, also when the list failed, which audioEndpointFailure then says; it never
               fails. It is the operator's request over shackSettingsUI only, and is refused over
               every other connection ('CL-005-07'). The list at the shack's start has no request
               and no answer.
               The connection a request comes over decides whether it is a part's own request or
               the operator's or an agent's ('CL-005-07'). */
        out attribute callsign : String;
        out attribute gridLocator : String;
        out attribute operatingStrategies : OperatingStrategy[*] ordered;
        out attribute contests : Contest[*] ordered;
        out attribute selectedContest : Contest[0..1];
        out attribute contestSelectedAt : String[0..1];
        out attribute selectionEnd : SelectionEnd[0..1];
        out attribute workingFrequencies : WorkingFrequency[*] ordered;
        out attribute holdTx : Boolean;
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
        out attribute pskSpotsUsed : Boolean;
        out attribute shackId : String;
        out attribute pskSpotsBroker : String[0..1];
        out attribute receptionReportsSent : Boolean;
        out attribute revision : Integer;
        out attribute strategiesRevision : Integer;
        out attribute wantedListRevision : Integer;
        out attribute unusableSaved : SavedPart[0..*];
        out attribute renamedStrategies : RenamedStrategy[0..*] ordered;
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
                   own, on a view change and on one over settingsUI ('CL-005-07', 'CL-005-02'). */
        }
        attribute changes : SettingChange[0..*] ordered {
            doc /* The changes in the order the request gives them, each the name of a value with
                   its new value; one at least, and a name that stands twice is refused
                   ('CL-005-02'). */
        }
    }

    abstract attribute def SettingChange {
        doc /* One value a SaveShack changes, by its name with its new value: each kind carries
               the value of ShackSettings of its name, or for a DisplaySettingChange the value of
               displaySettings of its path, with that value's type and multiplicity and held to
               its rule. On the wire a change is that name with the new value. No other value of
               ShackSettings is named by a SaveShack, displaySettings as a whole among them
               ('CL-005-02'). */
    }
    attribute def CallsignChange :> SettingChange { attribute callsign : String; }
    attribute def GridLocatorChange :> SettingChange { attribute gridLocator : String; }
    attribute def OperatorCallsignChange :> SettingChange {
        attribute operatorCallsign : String[0..1];
    }
    attribute def QSOCommentChange :> SettingChange { attribute qsoComment : String[0..1]; }
    attribute def RetainQSOCommentChange :> SettingChange {
        attribute retainQSOComment : Boolean;
    }
    attribute def RetainTxPowerChange :> SettingChange { attribute retainTxPower : Boolean; }
    attribute def RetainPropagationModeChange :> SettingChange {
        attribute retainPropagationMode : Boolean;
    }
    abstract attribute def DisplaySettingChange :> SettingChange {
        doc /* A change of one value of DisplaySettings, named by its path displaySettings.<value>
               (displaySettings.zeroDb); each kind carries that value with its type. The other
               values of displaySettings stay as kept; the ranges of DisplaySettings are checked
               for the value named ('CL-005-02'). */
    }
    attribute def ThemeChange :> DisplaySettingChange { attribute theme : Theme; }
    attribute def WaterfallRowsChange :> DisplaySettingChange {
        attribute waterfallRows : WaterfallRows;
    }
    attribute def ZeroDbChange :> DisplaySettingChange { attribute zeroDb : Integer; }
    attribute def GainDbChange :> DisplaySettingChange { attribute gainDb : Integer; }
    attribute def SpeedChange :> DisplaySettingChange { attribute speed : Real; }
    attribute def FlattenChange :> DisplaySettingChange { attribute flatten : Boolean; }
    attribute def SpectrumLineChange :> DisplaySettingChange {
        attribute spectrumLine : Boolean;
    }
    attribute def SignalHeightPxChange :> DisplaySettingChange {
        attribute signalHeightPx : Integer[0..1];
    }
    attribute def DistanceInMilesChange :> DisplaySettingChange {
        attribute distanceInMiles : Boolean;
    }
    attribute def AlertSoundChange :> DisplaySettingChange { attribute alertSound : Boolean; }
    attribute def AlertNotificationChange :> DisplaySettingChange {
        attribute alertNotification : Boolean;
    }
    attribute def TxMessagesToRxFrequencyChange :> DisplaySettingChange {
        attribute txMessagesToRxFrequency : Boolean;
    }
    attribute def ShowFoxCodesChange :> DisplaySettingChange {
        attribute showFoxCodes : Boolean;
    }
    attribute def RadioChange :> SettingChange { attribute radio : RadioChoice[0..1]; }
    attribute def SliceCountChange :> SettingChange { attribute sliceCount : Integer; }
    attribute def GUIClientChange :> SettingChange { attribute guiClient : String[0..1]; }
    attribute def StationUIPlacesChange :> SettingChange {
        attribute stationUIPlaces : StationUIPlace[0..6];
    }
    attribute def StationUIShownChange :> SettingChange {
        attribute stationUIShown : String[0..1];
    }
    attribute def SettingsDirectoryChange :> SettingChange {
        attribute settingsDirectory : String[0..1];
    }
    attribute def PSKSpotsReadChange :> SettingChange { attribute pskSpotsRead : Boolean; }
    attribute def PSKSpotsUsedChange :> SettingChange { attribute pskSpotsUsed : Boolean; }
    attribute def PSKSpotsBrokerChange :> SettingChange {
        attribute pskSpotsBroker : String[0..1];
    }
    attribute def ReceptionReportsSentChange :> SettingChange {
        attribute receptionReportsSent : Boolean;
    }
    attribute def ShackContinentChange :> SettingChange {
        attribute shackContinent : Continent[0..1];
    }
    attribute def CQWordsChange :> SettingChange { attribute cqWords : String[0..*]; }
    attribute def CabrilloHeaderChange :> SettingChange {
        attribute cabrilloHeader : CabrilloHeader;
    }
    attribute def HoldTxChange :> SettingChange { attribute holdTx : Boolean; }
    attribute def FoxVerificationURLChange :> SettingChange {
        attribute foxVerificationURL : String;
    }
    attribute def EnableAPChange :> SettingChange { attribute enableAP : Boolean; }
    attribute def DecodeDepthChange :> SettingChange { attribute decodeDepth : DecodeDepth; }
    attribute def SuperFoxToleranceChange :> SettingChange {
        attribute superFoxTolerance : Integer;
    }
    attribute def SplitChange :> SettingChange { attribute split : SplitOperation; }
    attribute def RememberTuneLevelChange :> SettingChange {
        attribute rememberTuneLevel : Boolean;
    }
    attribute def KeptAudioDrivesChange :> SettingChange {
        attribute keptAudioDrives : BandLevel[0..*];
    }
    attribute def KeptTuneLevelsChange :> SettingChange {
        attribute keptTuneLevels : BandLevel[0..*];
    }
    attribute def KeptTxPowersChange :> SettingChange {
        attribute keptTxPowers : BandPower[0..*];
    }
    attribute def KeptCommonAudioDriveChange :> SettingChange {
        attribute keptCommonAudioDrive : Integer;
    }
    attribute def InputAudioEndpointChange :> SettingChange {
        attribute inputAudioEndpoint : String[0..1];
    }
    attribute def OutputAudioEndpointChange :> SettingChange {
        attribute outputAudioEndpoint : String[0..1];
    }
    attribute def CatPlaceChange :> SettingChange { attribute catPlace : CatPlace[0..1]; }
    attribute def FlexRadioAddressChange :> SettingChange {
        attribute flexRadioAddress : String[0..1];
    }
    attribute def FlexDiscoveryAddressChange :> SettingChange {
        attribute flexDiscoveryAddress : String[0..1];
    }
    attribute def FlexRegisterPortChange :> SettingChange {
        attribute flexRegisterPort : Integer[0..1];
    }
    attribute def UDPTargetsChange :> SettingChange {
        attribute udpTargets : UDPTarget[0..*] ordered;
    }
    attribute def TQSLPathChange :> SettingChange { attribute tqslPath : String[0..1]; }
    attribute def LoTWStationLocationsChange :> SettingChange {
        attribute lotwStationLocations : LoTWStationLocation[0..*] ordered;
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
                   ('CL-005-07', 'CL-039-01'). */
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
            doc /* The value outside its rule, as a path: the names of the features from the value
                   the request names down to the value outside its rule, joined by ".", with the
                   place of a member of a list in brackets, counted from 1 in the order the request
                   gives them. A SaveShack's path begins at the setting's name (callsign,
                   displaySettings.zeroDb, udpTargets[2].address); a CreateEntry's and an
                   UpdateEntry's at the member (name, rankingKeys.minimumSnrDb,
                   rankingKeys.bands.bands[2]); a ReplaceContestFile's at contests
                   (contests[3].name); a feature of the request itself is its own name
                   (collection, expectedRevision, operatingStrategy, changes, key, pattern).
                   In every list a request carries but changes ('CL-005-02'), a member outside its
                   rule is named by its place, and so is, where each stands once, a member that
                   repeats an earlier one: the later of the two (cqWords[2], contests[1].bands[2],
                   udpTargets[1].messages[3], rankingKeys.regionContinents[2]). Where what repeats
                   is one value of the member, the path goes down to that value
                   (stationUIPlaces[3].stationLetter, keptAudioDrives[2].band, contests[3].id).
                   The list itself is named, without a place, when it has more members than the
                   limit its rule names (strategyLimits,
                   WsjtRustShackLog::ProtocolValues::udpTargetsMax), when it is empty and needs a
                   member, when it has members and must be empty (cqWords,
                   contests[2].cqWords, udpTargets, rankingKeys.regionContinents,
                   contests[2].rankingKeys.order), and when it has fewer entries than the
                   HighlightClasses it holds (highlights, contests[2].highlights). A number of
                   members that follows only from each standing once (stationUIPlaces,
                   workedBeforeThing, regionContinents, USStateFilter, highlights) is no limit of
                   its own: the member that repeats is named. The newMultiplier of an operating
                   strategy is named as a class that repeats is (highlights[3].highlightClass).
                   Of several values outside their rule, the first in the order of the features on
                   the way down is named, a list itself before its members, its members in their
                   order.
                   Absent for another reason than invalidSettings, and for a request its
                   connection does not carry that is neither a SaveShack nor an entry request
                   ('CL-005-07'). */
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
            doc /* What failed, word for word as the rule of the request writes it; absent where
                   the rule writes none. */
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
        doc /* The files of the settings: the small file in the dataDirectory, which is that
               of the SavedPart settingsDirectory and names the directory, and in the
               settingsDirectory one for each other SavedPart kept and one for audioLastNames
               ('CL-005-01').
               A file has the name of its SavedPart or audioLastNames in snake case, then ".json",
               but ".txt" for countryFile (shack_settings.json, country_file.txt).
               The file of countryFile is the text of the CountryFile as it was fetched, byte for
               byte, without a form number. Every other file is one JSON object in UTF-8 with the
               member form_number, the present form number of the version that wrote it, and these
               members:
               shackSettings: each value of ShackSettings that a SaveShack can name
               (SettingChange) but settingsDirectory, displaySettings whole as one member; and
               stationRecords, shackId, revision, contestKeys, workingFrequencies, webBind,
               webOrigin, selectedContest, as the contest's id alone, and contestSelectedAt;
               operatingStrategies: operatingStrategies, of them only the saved ones
               ('CL-005-01'), and strategiesRevision;
               wantedList: wantedList and wantedListRevision;
               mostWantedList: date and rows of MostWantedList, each number in rows as text
               ('CL-039-30');
               contestFile: contests;
               audioLastNames: audioLastNames;
               the small file: settingsDirectory.
               A member has the name of its feature in snake case. A value with features of its
               own is an object of them, a value of an enumeration its literal's name in snake
               case as text, a frequency or an offset its number of Hz. An Integer and a number of
               Hz are written without fraction and exponent. A feature that can have more than one
               value is an array, empty without a value; any other that is absent has no member.
               In snake case a name is written in small letters, with "_" before each capital
               after a small letter or a digit, and before the last capital of a run of capitals
               that a small letter follows (retain_qso_comment, treat73_as_cq,
               one_plus_per3000_km, ft8_ft4).
               These are the rules of the present form, and the present form number is 6. Form 5 is
               the present form with, in each StationRecord, the member selected_strategy in place
               of selected_strategy_name: an object whose member name is the selectedStrategyName
               and whose other members are passed over, whatever their value, also where they are
               missing. Form 4 is form 5 without the member highlights. Form 3 is form 4 with, in
               the file of shackSettings, kept_tx_levels in the place of kept_audio_drives and
               kept_common_tx_level in the place of kept_common_audio_drive, each value with the
               same form and range. Form 2 is form 3 with the member lotw_station_location, one
               text or none, in place of lotw_station_locations in the file of shackSettings. Form 1
               is form 2 without the form number. A file of an earlier form is read as 'CL-005-21'
               says; the lotw_station_location of a file of form 1 or 2 that is not empty is the
               name of the LoTWStationLocation of the callsign the file keeps, and is passed over
               while that callsign is empty.
               A member the rules of a file's form do not name, as highlights in forms 1 to 4, a
               former name of an audio drive in forms 4 to 6, a present one in forms 1 to 3,
               lotw_station_location in forms 3 to 6, lotw_station_locations in forms 1 and 2,
               selected_strategy in form 6, selected_strategy_name in forms 1 to 5, and
               call_first, repetition_limit and calling_stations_first in every form, is passed
               over, whatever its value, in every object of every JSON file of the settings, and is
               gone from the file once that file is next written. A request whose text is of this
               form ('CL-003-08') is taken with such a member, which is passed over in it too, and
               every other value is as it is written.
               A JSON file is not of its form when its text is not one JSON object, lacks a member
               these rules give it, has one name twice in an object, or has a value of another
               kind, among them null, a number with a fraction or an exponent for an Integer or a
               number of Hz (3.0, 14074000.0) and a literal its enumeration does not have. Only a
               setting that the file of shackSettings lacks, a value of displaySettings among
               them, counts as never kept by itself ('CL-005-01'), so that an update of the
               program that adds or drops a setting leaves every other setting as kept;
               a StationRecord without its selectedStrategyName, and one of form 1 to 5 whose
               selected_strategy has no member name, has the name of Default
               (BuiltinOperatingStrategies::defaultName); an AutoKeys object without
               leave_for_calling_stations has leaveForCallingStations true, in every file (an
               operating strategy, contestKeys, the ContestFile), so that what was kept before
               reads as the shipped value; the RankingKeys object of an operating strategy without
               minimum_snr_db, or without skip_worked, has the minimumSnrDb, or the skipWorked,
               BuiltinOperatingStrategies::base ships, and that of a contest (contestKeys, the
               ContestFile) has none; without shackId or revision the file is not of its form.
               selectedContest and contestSelectedAt are the exception: they stand in the file both
               or neither, and with one of them alone it holds a value outside the rule of its
               definition (contestMoment), so the part shackSettings cannot be used ('CL-005-01').
               An operating strategy without the member highlights has those of
               BuiltinOperatingStrategies::base, a contest of a ContestFile and a ContestKeys
               without it have ContestTable::contestHighlights, and each has every other value as
               it is written, wherever such an object is read: in every file, and in every request
               whose text is of this form ('CL-003-08'), such as a ReplaceContestFile whose
               contests have none. A member highlights that the form names and that is empty is a
               list outside its rule.
               A directory holds settings ('CL-005-02') when the file of one SavedPart at least is
               in it, also one that cannot be used; the small file, the file of audioLastNames,
               a part kept aside and a copy of a file of an earlier form do not count. At the
               shack's start the directory of the run holds settings also where nobody can tell
               that it holds none: where the record of an unfinished change cannot be read
               ('CL-005-02'), or where it cannot be told whether the file of a part is there
               ('CL-005-01').
               The small file cannot be used when it cannot be read for any other reason than that
               it is not there, is not of its form or names no settingsDirectory within its rule.
               It is not kept aside for that: the next change of settingsDirectory takes its place,
               and a change to absent takes it away.
               A part kept aside ('CL-005-01'), and each file 'CL-005-02' keeps aside, stays in its
               directory under its file's name with ".aside-" and the first free number from 1
               before the ending (shack_settings.aside-1.json).
               A copy of a file of an earlier form ('CL-005-21') stands in the file's directory
               under its name with ".form-", its form number, "-" and the first free number from 1
               before the ending (shack_settings.form-1-1.json). A file of another name that a
               keeping leaves there is none of the settings' files. */
        @CoderChoice { what = "the files, their names and their form"; }
        @CoderChoice { what = "when a directory holds settings"; }
        @CoderChoice { what = "a change of settingsDirectory to absent takes the small file away"; }
        @CoderChoice { what = "the name of a part kept aside"; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: its settings read by key through "
                + "QSettings, a key it does not know left unread";
        }
    }

    attribute def RenamedStrategy {
        doc /* A saved operating strategy read under another name than it was kept under. */
        attribute savedName : String;
        attribute readName : String;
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
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: udp_server_port_spin_box of "
                    + "Configuration.ui, maximum 65534, 'If this is zero no updates will be sent'";
            }
        }
        attribute enabled : Boolean;
        attribute messages : UDPMessage[0..*] {
            doc /* Each once. */
        }
        attribute multicastTtl : Integer {
            doc /* A whole number from 0 to 255, 1 at first. */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: udp_TTL_spin_box of "
                    + "Configuration.ui, maximum 255, value 1";
            }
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
        doc /* Written from the settings' side: a read of the active AudioEndpoints goes out, the
               reading comes in. The PC's audio uses the conjugate. Nothing on it opens an
               AudioEndpoint. One read is open at a time. A read is open until its reading comes
               or ReadAudioEndpoints::answerMaxSeconds pass, whichever is first; a reading that
               comes when they have passed, or later, is not taken. A reading that names another
               read than the open one is not taken. */
        out item readAudioEndpoints : ReadAudioEndpoints;
        in item audioEndpointsReading : AudioEndpointsReading;
    }

    item def ReadAudioEndpoints {
        doc /* A read of the PC's active AudioEndpoints ('CL-044-20'). */
        attribute answerMaxSeconds : Integer = 5 {
            doc /* The seconds the read is open: a reading taken comes before they pass; when they
                   pass, the reading fails ('CL-044-20'). */
        }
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

    attribute def AudioEndpointNaming {
        doc /* The limit of an entry's id and name. */
        attribute maxTextBytes : Integer = 256;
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
        doc /* Written from the settings' side: the query goes out, Club Log's answer comes in.
               Club Log uses the conjugate. One query is open at a time. A query is open until
               its download comes or MostWantedQuery::answerMaxSeconds pass, whichever is first;
               a download that comes when they have passed, or later, is not taken. A download
               that names another query than the open one is not taken. */
        out item mostWantedQuery : MostWantedQuery;
        in item mostWantedDownload : MostWantedDownload;
    }

    item def MostWantedQuery {
        doc /* A query for Club Log's MostWantedList. */
        attribute sourceUrl : String = "https://clublog.org/mostwanted.php?api=1";
        attribute answerMaxSeconds : Integer = 20;
    }

    item def MostWantedDownload {
        doc /* Club Log's answer: its status and its body. Without status and body: no answer
               came, the connection failed, or an answer without a status line broke off before
               its body came whole. Without a status, with a body: an answer without a status
               line that came whole, its body the bytes that came. With a status, without a body:
               the answer broke off before its body came whole. */
        ref item query : MostWantedQuery {
            doc /* The query it answers. */
        }
        attribute status : Integer[0..1];
        attribute body : AnswerBody[0..1];
    }

    attribute def AnswerBody {
        doc /* The body of an HTTP answer as it came: its bytes in their order, each a whole
               number from 0 to 255. The settings read it as UTF-8. The most bytes are 16 MiB for
               an answer with a status line and 64 KiB (65536 bytes) for one without. An answer
               whose body is longer is given as one that broke off before its body came whole,
               with and without a status line. */
        @CoderChoice { what = "the longest body taken, and what a longer one counts as"; }
        attribute bytes : Integer[0..16777216] ordered nonunique;
    }

    port def CountryFilePort {
        doc /* Written from the settings' side: the query goes out, the answer of
               country-files.com comes in. country-files.com uses the conjugate. One query is open
               at a time. A query is open until its download comes or
               CountryFileQuery::answerMaxSeconds pass, whichever is first; a download that comes
               when they have passed, or later, is not taken. A download that names another query
               than the open one is not taken. */
        out item countryFileQuery : CountryFileQuery;
        in item countryFileDownload : CountryFileDownload;
    }

    item def CountryFileQuery {
        doc /* A query for the newest CountryFile. */
        attribute sourceUrl : String = "http://www.country-files.com/bigcty/cty.dat";
        attribute answerMaxSeconds : Integer = 20;
    }

    item def CountryFileDownload {
        doc /* The answer of country-files.com: its status and its body. Without status and
               body: no answer came, the connection failed, or an answer without a status line
               broke off before its body came whole. Without a status, with a body: an answer
               without a status line that came whole, its body the bytes that came. With a status,
               without a body: the answer broke off before its body came whole. */
        ref item query : CountryFileQuery {
            doc /* The query it answers. */
        }
        attribute status : Integer[0..1];
        attribute body : AnswerBody[0..1];
    }

    metadata brokenOffWithoutStatusLine : CoderChoice about MostWantedDownload,
        CountryFileDownload {
        what = "the form of an answer without a status line that broke off";
    }

    attribute def OperatingStrategy {
        attribute name : String {
            doc /* 1 to strategyLimits::nameMax printable ASCII characters, without a space at
                   either end. */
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
            doc /* 1 to strategyLimits::nameMax characters of a to z, 0 to 9 and "_". */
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
            doc /* The contest's own CQ words, as ShackSettings::cqWords: each a word of
                   CQDirectiveList, each once, at most strategyLimits::cqDirectivesMax. */
        }
        attribute bands : String[1..*] {
            doc /* As OperatingStrategyBands: band names of ADIF 3.1.8 in lower case, each once,
                   at most strategyLimits::bandsMax. */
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
            doc /* Of a contest only bands, dxccEntities, states and cqDirectives count; its other
                   keys are absent and empty. */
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
        doc /* The keys ranking ranks by under an operating strategy or a contest. Under an
               operating strategy skipWorked, workedBeforeScope, workedBeforeBasis, region,
               minimumSnrDb, workedSince and treat73AsCQ are present. */
        attribute bands : OperatingStrategyBands[0..1] {
            doc /* Absent: every band. */
        }
        attribute skipWorked : Boolean[0..1] {
            doc /* true: a station whose callsign is worked on the station's band in the
                   OperatingMode gets no rank ('CL-097-02'); present under every operating
                   strategy. A contest has none: it has its duplicate QSO ('CL-063-04'). */
        }
        attribute workedBeforeThing : WorkedBeforeThing[0..7] {
            doc /* Each once; empty: none is asked. */
        }
        attribute workedBeforeScope : WorkedBeforeScope[0..1];
        attribute workedBeforeBasis : WorkedBeforeBasis[0..1];
        attribute region : RegionKind[0..1];
        attribute regionContinents : Continent[0..7] {
            doc /* With region selected one at least, each once; with another region, or without
                   one, empty. */
        }
        attribute minimumSnrDb : Integer[0..1] {
            doc /* -50 to 49; present under every operating strategy. A contest has none
                   ('CL-097-02'). */
        }
        attribute workedSince : WorkedSince[0..1];
        attribute treat73AsCQ : Boolean[0..1];
        attribute dxccEntities : DXCCEntityList;
        attribute states : USStateFilter;
        attribute cqDirectives : CQDirectiveList;
        attribute order : QSOValueCriterion[0..*] ordered {
            doc /* Each criterion once, at most strategyLimits::orderMax; the first decides. */
        }
    }

    enum def WorkedBeforeThing {
        doc /* What of a station must not be WorkedBefore: its DXCCEntity, its callsign, the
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

    attribute def OperatingStrategyBands {
        doc /* Band names of ADIF 3.1.8 in lower case, each once, at most
               strategyLimits::bandsMax. */
        @FollowsSource { reference = "ADIF 3.1.8: the Band enumeration"; }
        attribute bands : String[1..*];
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
        attribute bands : OperatingStrategyBands[0..1] {
            doc /* The bands on which the entry counts; absent for every band. */
        }
    }

    attribute def DXCCEntityList {
        doc /* The prefixes and DXCCEntities taken and left out, at most
               strategyLimits::dxccEntitiesMax in each list; an entry may stand twice. */
        attribute included : DXCCEntityEntry[0..*];
        attribute excluded : DXCCEntityEntry[0..*];
    }

    attribute def USStateFilter {
        doc /* The two-letter codes of the 50 states and DC taken and left out, each once in a
               list. */
        attribute included : String[0..51];
        attribute excluded : String[0..51];
    }

    attribute def CQDirectiveList {
        doc /* The CQ words taken and left out: words of 1 to 8 characters of A to Z and 0 to 9,
               each once in a list, at most strategyLimits::cqDirectivesMax in each. */
        attribute included : String[0..*];
        attribute excluded : String[0..*];
    }

    enum def QSOValueCriterion {
        doc /* The criteria of an order; what each puts first is ranking's 'CL-097-03'. */
        enum mostWanted;
        enum notWorkedBeforeDXCCEntity;
        enum notWorkedBeforeDXCCEntityBand;
        enum notWorkedBeforeDXCCEntityBandOperatingMode;
        enum notWorkedBeforeCallsign;
        enum notWorkedBeforeCallsignBand;
        enum notWorkedBeforeGrid;
        enum notWorkedBeforeGridBand;
        enum notWorkedBeforeCQZone;
        enum notWorkedBeforeItuZone;
        enum notWorkedBeforeContinent;
        enum notWorkedBeforePrefix;
        enum snrBucket;
        enum snr;
        enum distance;
        enum hearsUs;
        enum cq;
    }

    attribute def AutoKeys {
        doc /* When a station is given up, when a CQ ends and what Auto does under an operating
               strategy or a contest. leaveMode with its values, the moveEvery values and cqCalls
               are those of the standard operation ('CL-010-41', 'CL-010-45'); retryMinutes is
               ranking's ('CL-097-15'); the others are Auto's, which also ends the CQ by cqCalls
               ('CL-097-08') and moves the Tx offset by the moveEvery values ('CL-097-05'). By
               leaveMode, its values and the moveEvery values
               ranking also limits the answers to a station that repeats after a logged QSO
               ('CL-097-02'). Of leaveCalls, leaveCallsHeard, goneMinutes and txChanges only those
               of its leaveMode are present. */
        attribute leaveMode : LeaveMode;
        attribute leaveCalls : Integer[0..1] {
            doc /* With calls: 1 to 20. */
        }
        attribute leaveCallsHeard : Integer[0..1] {
            doc /* With calls: from leaveCalls to 40. */
        }
        attribute goneMinutes : Integer[0..1] {
            doc /* With untilLogged: 1 to 60. */
        }
        attribute txChanges : Integer[0..1] {
            doc /* With contest: 1 to 20. */
        }
        attribute leaveForCallingStations : Boolean {
            doc /* true: Auto leaves a station that has not answered at once for a station that
                   calls the station, and answers that one ('CL-039-36'); false: it does not.
                   Present under every leaveMode. */
        }
        attribute moveEveryHeard : Integer {
            doc /* 0 to 20: the unanswered calls to a move of Auto's Tx offset, 0 for no move, and
                   under LeaveMode::contest to a change point ('CL-010-45'). */
        }
        attribute moveEveryNotHeard : Integer {
            doc /* As moveEveryHeard. */
        }
        attribute moveEveryNoReports : Integer {
            doc /* As moveEveryHeard. */
        }
        attribute cqWhenIdle : Boolean;
        attribute cqWaitPeriods : Integer {
            doc /* 1 to 20. */
        }
        attribute retryMinutes : Integer {
            doc /* 1 to 120. */
        }
        attribute cqQuietPeriods : Integer {
            doc /* 0 to 40. */
        }
        attribute cqCalls : Integer {
            doc /* 1 to 99. */
        }
    }

    enum def LeaveMode {
        doc /* How a station with whom the QSO makes no progress is given up ('CL-010-45'): after a
               number of calls; when for a number of minutes he is not decoded or, once he has
               answered, there is no progress; after a number of Tx offset changes. */
        enum calls;
        enum untilLogged;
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
        doc /* The kinds of decoded message that have a highlight of their own; to which messages
               each applies is ranking's 'CL-055-07'. The names that begin with notWorkedBefore are
               those of the NotWorkedBeforeFlags they stand for. */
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
            doc /* Every CQ. */
        }
        enum newMultiplier {
            doc /* A CQ that brings a new Multiplier; a contest's class alone. */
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

    attribute def StrategyLimits {
        doc /* The bounds of the operating strategies and lists the settings keep. */
        attribute operatingStrategiesMax : Integer = 16;
        attribute nameMax : Integer = 32;
        attribute orderMax : Integer = 16;
        attribute bandsMax : Integer = 32;
        attribute dxccEntitiesMax : Integer = 64;
        attribute cqDirectivesMax : Integer = 32;
        attribute wantedListMax : Integer = 100;
    }

    attribute def BuiltinOperatingStrategies {
        doc /* The operating strategies the shack ships, in this order, with their shipped
               values: Default, DXCC all, New DXCC on band, New DXCC, Casual, POTA/SOTA. base is
               no built-in: it holds what every built-in has unless it states its own. */
        attribute defaultName : String = "Default";
        @DiffersFromSource {
            what = "WSJT-X ships one order and one set of colours for the program "
                + "(models/DecodeHighlightingModel.cpp, the default highlighting); the order, "
                + "the colours and what is on, here and in ContestTable, are the shack's own, "
                + "the values a Factory reset of 'CL-216-01' gives back.";
        }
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
            :>> rankingKeys {
                :>> bands default ();
                :>> skipWorked default true;
                :>> region default RegionKind::'all';
                :>> regionContinents default ();
                :>> minimumSnrDb default -15;
                :>> workedSince {
                    :>> kind default WindowKind::'all';
                    :>> firstDate default ();
                    :>> lastDate default ();
                }
                :>> treat73AsCQ default true;
                :>> dxccEntities { :>> included default (); :>> excluded default (); }
                :>> states { :>> included default (); :>> excluded default (); }
                :>> cqDirectives { :>> included default (); :>> excluded default (); }
            }
            :>> autoKeys {
                :>> leaveMode default LeaveMode::calls;
                :>> leaveCalls default 4;
                :>> leaveCallsHeard default 4;
                :>> goneMinutes default ();
                :>> txChanges default ();
                :>> leaveForCallingStations default true;
                :>> moveEveryHeard default 0;
                :>> moveEveryNotHeard default 1;
                :>> moveEveryNoReports default 2;
                :>> cqWhenIdle default false;
                :>> cqWaitPeriods default 2;
                :>> retryMinutes default 10;
                :>> cqQuietPeriods default 8;
                :>> cqCalls default 6;
            }
        }
        attribute defaultOperatingStrategy :> base {
            :>> name = defaultName;
            :>> rankingKeys {
                :>> workedBeforeThing = ();
                :>> workedBeforeScope = WorkedBeforeScope::bandOperatingMode;
                :>> workedBeforeBasis = WorkedBeforeBasis::notConfirmed;
                :>> order = (QSOValueCriterion::cq, QSOValueCriterion::distance,
                    QSOValueCriterion::snr);
            }
        }
        attribute dxccAll :> base {
            :>> name default "DXCC all";
            :>> rankingKeys {
                :>> workedBeforeThing default WorkedBeforeThing::dxcc;
                :>> workedBeforeScope default WorkedBeforeScope::bandOperatingMode;
                :>> workedBeforeBasis default WorkedBeforeBasis::notConfirmed;
                :>> order default (QSOValueCriterion::mostWanted, QSOValueCriterion::snr);
            }
            :>> autoKeys {
                :>> leaveMode default LeaveMode::untilLogged;
                :>> leaveCalls default ();
                :>> leaveCallsHeard default ();
                :>> goneMinutes default 10;
            }
        }
        attribute notWorkedBeforeDXCCEntityOnBand :> dxccAll {
            :>> name = "New DXCC on band";
            :>> rankingKeys { :>> workedBeforeScope = WorkedBeforeScope::thisBand; }
        }
        attribute notWorkedBeforeDXCCEntity :> dxccAll {
            :>> name = "New DXCC";
            :>> rankingKeys { :>> workedBeforeScope = WorkedBeforeScope::ever; }
        }
        attribute casual :> base {
            :>> name default "Casual";
            :>> rankingKeys {
                :>> workedBeforeThing default WorkedBeforeThing::callsignKey;
                :>> workedBeforeScope default WorkedBeforeScope::thisBand;
                :>> workedBeforeBasis default WorkedBeforeBasis::notWorked;
                :>> order default (QSOValueCriterion::snrBucket, QSOValueCriterion::distance);
            }
            :>> autoKeys { :>> cqWhenIdle default true; }
        }
        attribute potaSota :> casual {
            :>> name = "POTA/SOTA";
            :>> rankingKeys {
                :>> workedSince { :>> kind = WindowKind::today; }
                :>> cqDirectives { :>> included = ("POTA", "SOTA"); }
            }
            :>> autoKeys { :>> cqWhenIdle = false; }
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
        doc /* The points of one QSO; ranking's 'CL-063-09' gives each. */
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
        doc /* The contests of the ContestFile the shack ships, in the order in which they are
               offered, with their shipped keys. */
        @NotStated {
            what = "the 26 contests the shipped ContestFile holds beside these nine, with the "
                + "facts of their official rules and the rules of points, Multipliers, duplicate "
                + "QSOs and QSO exchanges they need beyond these; meanwhile the shipped file "
                + "holds these nine. What the official rules of these nine say of automatic "
                + "operation (automationText) and what else the operator should know of them "
                + "(notes); meanwhile each of the nine ships an empty automationText and no "
                + "notes";
        }
        @FollowsSource {
            reference = "The official rules of each contest: ARRL Field Day 2026; the IARU "
                + "Region 1 VHF Handbook V10.03 (2026-02) for IARU 50 and 70 MHz MGM; for WW "
                + "Digi, the ARRL Digital Contest, the ARRL January, June and September VHF "
                + "contests and FT8 Activity the text at their address, which names no version";
        }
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
        attribute contestRankingKeys : RankingKeys {
            :>> bands = ();
            :>> skipWorked = ();
            :>> workedBeforeThing = ();
            :>> workedBeforeScope = ();
            :>> workedBeforeBasis = ();
            :>> region = ();
            :>> regionContinents = ();
            :>> minimumSnrDb = ();
            :>> workedSince = ();
            :>> treat73AsCQ = ();
            :>> dxccEntities { :>> included = (); :>> excluded = (); }
            :>> states { :>> included = (); :>> excluded = (); }
            :>> cqDirectives { :>> included = (); :>> excluded = (); }
            :>> order = ();
        }
        attribute contestAutoKeys : AutoKeys {
            :>> leaveMode = LeaveMode::contest;
            :>> leaveCalls = ();
            :>> leaveCallsHeard = ();
            :>> goneMinutes = ();
            :>> txChanges = 2;
            :>> leaveForCallingStations = true;
            :>> moveEveryHeard = 0;
            :>> moveEveryNotHeard = 2;
            :>> moveEveryNoReports = 2;
            :>> cqWhenIdle = true;
            :>> cqWaitPeriods = 2;
            :>> retryMinutes = 10;
            :>> cqQuietPeriods = 8;
            :>> cqCalls = 6;
        }
        attribute wwDigi : Contest {
            :>> id = "ww_digi";
            :>> adifContestId = "WW-DIGI";
            :>> name = "WW Digi";
            :>> contestSpecialActivity = Activity::wwDigi;
            :>> cqWords = "WW";
            :>> bands = ("160m", "80m", "40m", "20m", "15m", "10m");
            :>> duplicateQSORule = DuplicateQSORule::perBand;
            :>> pointsRule = PointsRule::onePlusPer3000Km;
            :>> multiplierRule = MultiplierRule::fieldPerBand;
            :>> countedModes = CountedModes::ft8FT4;
            :>> rankingKeys = contestRankingKeys;
            :>> automationText = "";
            :>> notes = ();
            :>> autoKeys = contestAutoKeys;
            :>> operatorAlertSound = ();
            :>> highlights = contestHighlights;
        }
        attribute arrlDigi : Contest {
            :>> id = "arrl_digi";
            :>> adifContestId = "ARRL-DIGI";
            :>> name = "ARRL Digi";
            :>> contestSpecialActivity = Activity::arrlDigi;
            :>> cqWords = "TEST";
            :>> bands = (wwDigi.bands, "6m");
            :>> duplicateQSORule = DuplicateQSORule::perBand;
            :>> pointsRule = PointsRule::onePlusPer500KmUp;
            :>> multiplierRule = MultiplierRule::noMultiplier;
            :>> countedModes = CountedModes::digitalNoRTTY;
            :>> rankingKeys = contestRankingKeys;
            :>> automationText = "";
            :>> notes = ();
            :>> autoKeys = contestAutoKeys;
            :>> operatorAlertSound = ();
            :>> highlights = contestHighlights;
        }
        attribute arrlFieldDay : Contest {
            :>> id = "arrl_field_day";
            :>> adifContestId = "ARRL-FIELD-DAY";
            :>> name = "ARRL Field Day";
            :>> contestSpecialActivity = Activity::fieldDay;
            :>> cqWords = "FD";
            :>> bands = (wwDigi.bands, arrlVHFJan.bands);
            :>> duplicateQSORule = DuplicateQSORule::perBandClassMode;
            :>> pointsRule = PointsRule::fieldDayPoints;
            :>> multiplierRule = MultiplierRule::noMultiplier;
            :>> countedModes = CountedModes::any;
            :>> rankingKeys = contestRankingKeys;
            :>> automationText = "";
            :>> notes = ();
            :>> autoKeys = contestAutoKeys;
            :>> operatorAlertSound = ();
            :>> highlights = contestHighlights;
        }
        attribute arrlVHFJan : Contest {
            :>> id = "arrl_vhf_jan";
            :>> adifContestId = "ARRL-VHF-JAN";
            :>> name = "ARRL January VHF";
            :>> contestSpecialActivity = Activity::naVHF;
            :>> cqWords = "TEST";
            :>> bands = ("6m", "5m", "4m", "2m", "1.25m", "70cm", "33cm", "23cm", "13cm",
                "9cm", "6cm", "3cm", "1.25cm", "6mm", "4mm", "2.5mm", "2mm", "1mm", "submm");
            :>> duplicateQSORule = DuplicateQSORule::perBandGrid;
            :>> pointsRule = PointsRule::vhfJanuary;
            :>> multiplierRule = MultiplierRule::gridPerBand;
            :>> countedModes = CountedModes::any;
            :>> rankingKeys = contestRankingKeys;
            :>> automationText = "";
            :>> notes = ();
            :>> autoKeys = contestAutoKeys;
            :>> operatorAlertSound = ();
            :>> highlights = contestHighlights;
        }
        attribute arrlVHFJun : Contest {
            :>> id = "arrl_vhf_jun";
            :>> adifContestId = "ARRL-VHF-JUN";
            :>> name = "ARRL June VHF";
            :>> contestSpecialActivity = Activity::naVHF;
            :>> cqWords = "TEST";
            :>> bands = arrlVHFJan.bands;
            :>> duplicateQSORule = DuplicateQSORule::perBandGrid;
            :>> pointsRule = PointsRule::vhfJuneSeptember;
            :>> multiplierRule = MultiplierRule::gridPerBand;
            :>> countedModes = CountedModes::any;
            :>> rankingKeys = contestRankingKeys;
            :>> automationText = "";
            :>> notes = ();
            :>> autoKeys = contestAutoKeys;
            :>> operatorAlertSound = ();
            :>> highlights = contestHighlights;
        }
        attribute arrlVHFSep : Contest {
            :>> id = "arrl_vhf_sep";
            :>> adifContestId = "ARRL-VHF-SEP";
            :>> name = "ARRL September VHF";
            :>> contestSpecialActivity = Activity::naVHF;
            :>> cqWords = "TEST";
            :>> bands = arrlVHFJan.bands;
            :>> duplicateQSORule = DuplicateQSORule::perBandGrid;
            :>> pointsRule = PointsRule::vhfJuneSeptember;
            :>> multiplierRule = MultiplierRule::gridPerBand;
            :>> countedModes = CountedModes::any;
            :>> rankingKeys = contestRankingKeys;
            :>> automationText = "";
            :>> notes = ();
            :>> autoKeys = contestAutoKeys;
            :>> operatorAlertSound = ();
            :>> highlights = contestHighlights;
        }
        attribute iaru50Mgm : Contest {
            :>> id = "iaru_50_mgm";
            :>> adifContestId = ();
            :>> name = "IARU R1 50 MHz MGM";
            :>> contestSpecialActivity = Activity::none;
            :>> cqWords = ();
            :>> bands = "6m";
            :>> duplicateQSORule = DuplicateQSORule::perBand;
            :>> pointsRule = PointsRule::kilometres;
            :>> multiplierRule = MultiplierRule::gridPerBand;
            :>> countedModes = CountedModes::digital;
            :>> rankingKeys = contestRankingKeys;
            :>> automationText = "";
            :>> notes = ();
            :>> autoKeys = contestAutoKeys;
            :>> operatorAlertSound = ();
            :>> highlights = contestHighlights;
        }
        attribute iaru70Mgm : Contest {
            :>> id = "iaru_70_mgm";
            :>> adifContestId = ();
            :>> name = "IARU R1 70 MHz MGM";
            :>> contestSpecialActivity = Activity::none;
            :>> cqWords = ();
            :>> bands = "4m";
            :>> duplicateQSORule = DuplicateQSORule::perBand;
            :>> pointsRule = PointsRule::kilometres;
            :>> multiplierRule = MultiplierRule::gridPerBand;
            :>> countedModes = CountedModes::digital;
            :>> rankingKeys = contestRankingKeys;
            :>> automationText = "";
            :>> notes = ();
            :>> autoKeys = contestAutoKeys;
            :>> operatorAlertSound = ();
            :>> highlights = contestHighlights;
        }
        attribute ft8Activity : Contest {
            :>> id = "ft8_activity";
            :>> adifContestId = ();
            :>> name = "FT8 Activity";
            :>> contestSpecialActivity = Activity::none;
            :>> cqWords = ();
            :>> bands = ("2m", "70cm", "23cm");
            :>> duplicateQSORule = DuplicateQSORule::perCallsign;
            :>> pointsRule = PointsRule::onePerCallsign;
            :>> multiplierRule = MultiplierRule::gridPerBand;
            :>> countedModes = CountedModes::digital;
            :>> rankingKeys = contestRankingKeys;
            :>> automationText = "";
            :>> notes = ();
            :>> autoKeys = contestAutoKeys;
            :>> operatorAlertSound = ();
            :>> highlights = contestHighlights;
        }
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
        doc /* AD1C's file of the DXCCEntity of each callsign prefix, read as 'CL-055-03' says:
               its DXCCEntities and their entries. */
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

    attribute def DXCCEntityNumbers {
        doc /* The ADIF DXCC number of each DXCCEntity name, as the shack ships it: 349 pairs of
               name and number, one for each of the 346 DXCCEntities of the shipped CountryFile,
               its number by AD1C's cty.csv (its third column), and three for the names a newer
               file gives three of them: Cabo Verde 409, Juan de Nova & Europa 124, Tristan da
               Cunha & Gough Islands 274. A DXCCEntity known only to the WAE list carries its
               DXCCEntity's number. A name the table does not hold has no number.
               The table stands in dxcc-entity-numbers.json beside this file
               (docs/sysml/settings/): a JSON array of the 349 pairs, each an object with the name
               (name) and the number (dxccNumber). */
        @FollowsSource {
            reference = "AD1C's cty.csv of 2026-11, its third column (the ADIF DXCC number); "
                + "the shipped cty.dat VER20250115";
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
            doc /* Its ADIF number; absent for an entity of the WAE list without one. */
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
               exchange, its Rx offset, its Tx offset, its Tx power and its propagation mode. The
               station and its slice twin own these values while the shack runs; the record is no
               copy. */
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
            doc /* A factor without unit of the waterfall's time scale, 1.0 the default scale: from
                   0.5 to 8.0, a multiple of the UI's DisplayLevels::speedStep. */
        }
        attribute flatten : Boolean default true {
            doc /* Receive gives the waterfall its rows flattened ('CL-006-03'). */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: Flatten of widgets/widegraph.cpp, "
                    + "on at the first start";
            }
        }
        attribute spectrumLine : Boolean default false;
        attribute signalHeightPx : Integer[0..1] {
            doc /* Absent: the default height; else a whole number of CSS pixels from 1. */
        }
        attribute distanceInMiles : Boolean default false {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: Miles of Configuration.cpp, off "
                    + "at the first start";
            }
        }
        attribute alertSound : Boolean default false;
        attribute alertNotification : Boolean default false;
        attribute txMessagesToRxFrequency : Boolean default true {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: Tx2QSO of Configuration.cpp, on "
                    + "at the first start";
            }
        }
        attribute showFoxCodes : Boolean default false {
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: ShowOTP of Configuration.cpp, off "
                    + "at the first start";
            }
        }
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

    enum def OperatingMode {
        enum ft8;
        enum ft4;
    }

    attribute def OperatingModeFigures {
        doc /* The figures of FT8 and FT4: period, nominal start, frame, bandwidth and decode
               samples. */
        @FollowsSource { reference =
            "WSJT-X at the behaviour baseline, Protocol.md 2.1, 2.8, 3.2.1"; }
        attribute ft8PeriodMs : Integer = 15000;
        attribute ft4PeriodMs : Integer = 7500;
        attribute ft8NominalStartMs : Integer = 500;
        attribute ft4NominalStartMs : Integer = 500;
        attribute ft8FrameMs : Integer = 12640;
        attribute ft4FrameMs : Integer = 5040;
        attribute ft8BandwidthHz : Real = 50.0;
        attribute ft4BandwidthHz : Real = 83.333333;
        attribute ft8DecodeSamples : Integer = 180000;
        attribute ft4DecodeSamples : Integer = 72576;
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
