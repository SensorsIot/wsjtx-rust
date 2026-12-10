package WstxProfileAccess {
    private import WstxTerms::Callsign;
    private import WstxTerms::Grid;
    private import WstxTerms::Limits;
    private import WstxTerms::Config;
    private import WstxTerms::Status;
    private import WstxTerms::Refusal;
    private import WstxTerms::Failure;
    private import WstxTerms::Answer;
    private import WstxTerms::Command;
    private import WstxTerms::Context;
    private import ScalarValues::*;
    private import WstxRadioControl::RadioConfig;
    private import WstxRadioControl::RadioRecords;
    private import WstxAudioControl::AudioConfig;
    private import WstxAudioControl::AudioRecords;
    private import WstxTransmitControl::TransmitConfig;
    private import WstxTransmitControl::TransmitShackConfig;
    private import WstxRadioControl::RadioShackConfig;
    private import WstxReceiveControl::ReceiveConfig;
    private import WstxHearing::PSKSpotsConfig;
    private import WstxHearing::PSKReporterHosts;
    private import WstxLogControl::LogShackConfig;
    private import WstxLogControl::LogStationConfig;
    private import WstxRankingControl::CabrilloHeader;
    private import WstxUdpControl::UDPConfiguration;
    private import WstxUdpControl::UDPTarget;
    private import WstxStrategies::OperatingStrategy;
    private import WstxStrategies::Contest;
    private import WstxStrategies::ContestFile;
    private import WstxRankingControl::WantedEntry;
    private import WstxClubLog::MostWantedRow;
    private import WstxQsoControl::QSOConfig;
    private import WstxQsoControl::QSOShared;
    private import WstxQsoControl::TxMacro;
    private import WstxCountryFileControl::Continent;
    private import WstxStationCommands::SupervisorRecords;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    doc /* What the profile saves and what crosses between the profile and the supervisor.
         The settings have two levels: the station config contains what the operator sets of
         this station, in the profile's folder; the shack's settings contain what the shack's
         stations share, in the shack's folder (one station of a radio through a
         SoundDevice, or the slices of one FlexRadio, WstxRequirements::'FR-022'): the shack
         carries what its stations have in common, a station only what is its own. The
         StationMemory contains what the station's parts want saved across StationRuns and no
         menu shows. Beside them stand the DefinitionFiles (the OperatingStrategies, the
         wanted list, the contest file) and the DataFiles (the Most Wanted list, the
         CountryFile), each in the shack's folder. A setting and
         a record are defined by the part that uses them, in that part's control interface,
         with their rules; the profile saves them, gives them and applies their rules, and
         defines its own values only.

         Each JSON file of the profile is one object of UTF-8. Its keys and the names of the
         values of an enumeration are written as WstxStationLink::WireNames says (a model
         name in snake case: displayName as display_name), and every value as
         WstxStationLink::JSONValues says: an attribute typed by a definition as an object of
         its attributes, a multiplicity above one as an array in its order, an absent
         optional value as null. A feature with a fixed value that the operator does not
         set, such as UDPConfiguration::udpTargetsMax, is no key; a file's schemaVersion is
         a key. An object has exactly its keys. The files an older station wrote under
         other keys are taken over once (WstxProfileDocument::'CL-005-17'). */

    enum def ConnectionType {
        doc /* How the station reaches its radio.
             'standard': through a SoundDevice, and CAT where it is set.
             nativeFlex: through the native interface of a FlexRadio. */
        enum 'standard';
        enum nativeFlex;
    }
    attribute def ProfileLimits :> Limits {
        doc /* The bounds of a saved profile. */
        attribute displayNameMaxBytes : Integer = 64;
    }
    attribute def ProfileConfig :> Config {
        doc /* The profile's own configuration: what is set of this station itself. No
             value is altered on the way in: a value outside its rule is refused. */
        attribute displayName : String = "New station" {
            doc /* The station's name, shown wherever the station is named: in the
                 browser, to an agent, in the UDP instance name as it is at station start
                 (WstxUdpSender::InstanceName) and as the Configuration Name of the message
                 Status. It stays until the
                 operator changes it, and does not depend on the radio answering. No two
                 stations of the shack have the same name (StationsFile;
                 WstxProfileDocument::'CL-005-01', 'CL-005-02'). 1 to
                 ProfileLimits::displayNameMaxBytes bytes of UTF-8, without a control
                 character and without white space at its beginning or end. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute connectionType : ConnectionType = ConnectionType::'standard' {
            doc /* Chosen when the profile is created. No save changes it. */
        }
    }
    attribute def ShackConfig :> Config {
        doc /* What the operator sets of the shack's identity, shared by all its
             stations. No value is altered on the way in: a value outside its rule is
             refused. */
        attribute callsign : Callsign = "" {
            doc /* The callsign the station transmits and logs under. Empty, or 3 to 12
                 characters of A to Z, 0 to 9 and "/" with at least one letter and one
                 digit. */
        }
        attribute grid : Grid = "" {
            doc /* The place of the station, which it transmits in its messages and
                 measures distances from. Empty, or a Maidenhead locator of 4, 6 or 8
                 characters: two letters A to R, two digits, then two letters A to X,
                 then two digits; all letters in upper case. */
        }
        attribute continent : Continent[0..1] {
            doc /* The continent of the station as the operator has set it. Absent:
                 ranking derives it (WstxValueOrder::'CL-039-33'). */
        }
        attribute cqWords : String[0..*] {
            doc /* The CQ words for this station: a CQ that carries one of them after CQ
                 is for the station (WstxValueOrder::'CL-039-03'). Each is a word of
                 1 to 8 characters of A to Z and 0 to 9, and stands once. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }

    attribute def StationConfig :> Config {
        doc /* The config of one station: every value the operator sets of this
             station, as the collection of the configurations of the station's parts.
             The profile saves it and defines none of the values of another part. */
        attribute station : ProfileConfig;
        attribute audio : AudioConfig;
        attribute radio : RadioConfig;
        attribute transmit : TransmitConfig;
        attribute receive : ReceiveConfig;
        attribute qso : QSOConfig;
        attribute log : LogStationConfig;
        attribute pskReporter : PSKReporterHosts;
        attribute web : WstxWebControl::ListenEndpoint;
        attribute native : WstxFlexControl::NativeIntent[0..1] {
            doc /* Present exactly with ConnectionType::nativeFlex. */
        }
    }
    attribute def ShackSettings {
        doc /* The settings the shack's stations share, as the collection of the
             configurations of their parts. The profile saves them in the shack's
             folder and defines none of the values of another part. */
        attribute shack : ShackConfig {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute pskSpots : PSKSpotsConfig;
        attribute udp : UDPConfiguration;
        attribute qso : QSOShared;
        attribute frequencies : WstxStationCommands::WorkingFrequencies;
        attribute transmit : TransmitShackConfig;
        attribute radio : RadioShackConfig;
        attribute flex : WstxFlexControl::FlexShackConfig {
            doc /* The shack's one FlexRadio, which every station of the native connection
                 uses. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute log : LogShackConfig;
        attribute cabrilloHeader : CabrilloHeader;
    }
    attribute def ShackDocument {
        doc /* The shack's saved settings: the content of the file shack.json in the shack's
             folder. The object has exactly the keys schemaVersion (1), revision (a whole
             number from 0) and settings (ShackSettings), each as this package's rule writes
             it. It cannot be used when it is not of this form: a key that is absent, given
             twice or not named, a value of another type, a schemaVersion other than 1, or a
             value outside its rule. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute schemaVersion : Integer = 1 {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute revision : Integer = 0 {
            doc /* The count of the saves of the file. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute settings : ShackSettings;
    }
    attribute def StationMemory {
        doc /* The records of one station that its parts want saved across
             the StationRuns, as the collection of the records of each
             part. No menu shows it. The profile saves it and defines no record.
             It is the content of the file memory.json beside profile.json. The object has
             exactly the keys schemaVersion (1), radio, audio and station (RadioRecords,
             AudioRecords, SupervisorRecords); a key absent, twice or not named, or a value of
             another type, is not of this form. Within radio, audio and station each value is
             read alone: one that is absent, of another type or outside its rule cannot be
             used, and a key not named there is not read. */
        attribute schemaVersion : Integer = 1;
        attribute radio : RadioRecords;
        attribute audio : AudioRecords;
        attribute station : SupervisorRecords;
    }
    attribute def OperatingStrategyCollection {
        doc /* The saved OperatingStrategies of the shack. The profile saves them in a
             DefinitionFile of their own (WstxSettingsCollections::OperatingStrategiesFile). */
        attribute operatingStrategies : OperatingStrategy[0..*] ordered;
    }
    attribute def Profile {
        doc /* is: The saved settings of one station: its identity and its station config. It
                   is the content of the file profile.json.
               limits: The object has exactly the keys schemaVersion (3), profileId,
                   configSaved and config (StationConfig), each as this package's rule writes
                   it; only the rigModel of RadioConfig::control is written as the id of the
                   chosen radio (RigModel::id). A profile.json that an older station wrote is
                   an OlderProfile, which the open takes over
                   (WstxProfileDocument::'CL-005-17'). A file that is neither refuses the open
                   by the steps of WstxProfileDocument::'CL-005-01': its keys and their types
                   at step 3, its schemaVersion and the presence of native at steps 4 to 6,
                   the rule of each value at step 6.
               source: ours */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute schemaVersion : Integer = 3 {
            doc /* 3: the form of this definition, for both connection types. 1 and 2 are
                 those of an OlderProfile. */
        }
        attribute profileId : String {
            doc /* The identity of the profile: a UUID of version 4 in lower case, made
                 when the profile is created. No save changes it. */
        }
        attribute configSaved : Boolean = false {
            doc /* Whether the station config was saved since the profile was created: false
                 as the creation writes it, true from the first save
                 (WstxProfileDocument::'CL-005-02'). The supervisor reads it from each
                 SavedProfile (WstxStartup::'CL-005-09'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute config : StationConfig;
        @FollowsSource { reference = "RFC 9562 section 5.4 (UUID version 4); RFC 8259 (JSON)"; }
    }
    attribute def OlderProfile {
        doc /* The profile.json an older station writes, under its own keys: one object with
             exactly the keys schema_version (1 with the connection type standard, 2 with
             native_flex), profile_id, revision (a whole number from 0), display_name,
             callsign, locator, endpoint (bind, origin), connection_type, audio (input_device,
             output_device), control (mode, endpoint, ptt), radio (agc, power_limit_pct) and
             native (client_id, rx_antenna, radio_address, register_port,
             discovery_address). radio is present exactly for a managed radio, and
             power_limit_pct in it may be missing; native, and native's radio_address,
             register_port and discovery_address, are left out when absent, and a null in
             their place is not of the form; audio's two values, control's endpoint and
             endpoint's origin are null when absent. Each value has the form of the feature of
             Profile or of ShackSettings it becomes (WstxProfileDocument::'CL-005-17'). */
        @FollowsSource {
            reference = "The station at a866b7eb0: ProfileDocument in "
                + "server/src/profile/profile.rs";
        }
    }
    attribute def StationEntry {
        doc /* One station of the shack in StationsFile. */
        attribute profileId : String { doc /* Profile::profileId of the station. */ }
        attribute folder : String {
            doc /* The station's folder, by its real place, as its open took it. */ }
        attribute displayName : String {
            doc /* The station's name as its open or its save wrote it. */ }
        attribute contestInForce : String[0..1] {
            doc /* The id of the contest in force at the station, as its last StationContest
                 gave it (WstxSettingsCollections::'CL-005-18'); absent while none is, and from
                 its open. */ }
    }
    attribute def StationsFile {
        doc /* The file stations.json in the shack's folder: the shack's stations, so that no
             two of them have one name (ProfileConfig::displayName). The object has exactly
             the keys schemaVersion (1) and stations, each entry with exactly the keys of
             StationEntry, one entry for a profileId. Another station of the shack has a name
             when an entry of another profileId has it. Without the file no station is
             listed; a file not of this form lists none (WstxProfileDocument::'CL-005-01' step
             11). */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute schemaVersion : Integer = 1;
        attribute stations : StationEntry[0..*] ordered;
    }

    item def OpenRequest :> Command {
        doc /* Open the profile of this folder, at station start
             (WstxProfileDocument::'CL-005-01'). Answered by ProfileFolder and the
             snapshots, or by OpenRefused or OpenFailed. */
        attribute folder : String { doc /* The folder as the launch named it. */ }
        attribute shackFolder : String[0..1] {
            doc /* The shack's folder the launch named; absent: the default
                 (WstxProfileDocument::ShackFolder). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def CreateRequest :> Command {
        doc /* Make a profile in this folder (WstxProfileDocument::'CL-005-05').
             Answered by ProfileCreated, OpenRefused or OpenFailed. */
        attribute folder : String;
        attribute native : WstxFlexControl::NativeIntent[0..1] {
            doc /* For a profile of the native connection: the receive antenna
                 (WstxProfileDocument::'CL-005-05'); the profile makes its clientId. */
        }
    }
    item def ProfileCreated :> Answer { doc /* The profile is made. */ }
    enum def OpenRefusalReason {
        doc /* Why the profile is not opened or made: a rule forbids it.
             invalidProfile: profile.json is not a Profile.
             invalidRuntimeConfiguration: the NativeIntent of a CreateRequest is outside the
             rules of WstxFlexControl::NativeIntent.
             unsupportedSchema: the schemaVersion is none the station knows.
             unsupportedConnectionType: the connection type does not go with the
             schemaVersion.
             profileInUse: another station process holds the profile. */
        enum invalidProfile;
        enum invalidRuntimeConfiguration;
        enum unsupportedSchema;
        enum unsupportedConnectionType;
        enum profileInUse;
    }
    item def OpenRefused :> Refusal {
        doc /* The answer that the profile is not opened or made, with the reason. */
        attribute reason : OpenRefusalReason; }
    enum def OpenFailureReason {
        doc /* Why the profile could not be opened or made though it tried.
             resourceUnavailable: the folder, a file or a lock cannot be had. */
        enum resourceUnavailable;
    }
    item def OpenFailed :> Failure {
        doc /* The answer that the profile could not be opened or made, with the reason. */
        attribute reason : OpenFailureReason; }
    item def ProfileReadiness :> Status {
        doc /* Whether the profile is ready on this port. It is given when it changes; before
             the first, the profile is not ready. */
        attribute ready : Boolean { doc /* WstxProfileDocument::ProfileHolding::ready. */ }
    }
    item def ProfileFolder :> Answer {
        doc /* The two folders, in which a function of the station saves its own files by
             itself. The profile gives them once, at station start, to the supervisor, which
             gives each function the folder of its files with its context. */
        attribute path : String {
            doc /* The profile's folder. While the station runs, no other station
                 process uses it. */ }
        attribute shackPath : String {
            doc /* The shack's folder (WstxProfileDocument::ShackFolder), which the
                 shack's stations share. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def SavedShackSettings :> Answer, Status {
        doc /* The shack's settings as they are saved. The supervisor gives each part its
             configuration from it, over that part's control interface. */
        ref item request : ProfileCommand[0..1] {
            doc /* The command it answers; absent when the profile gives it unasked, at the
                 open or after another station's change. */ }
        attribute document : ShackDocument;
        attribute unusable : Boolean {
            doc /* shack.json cannot be used; document has the settings as their
                 definitions give them. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def SaveShack :> ProfileCommand {
        doc /* Save these shack's settings in the place of the saved ones. */
        attribute expectedRevision : Integer {
            doc /* The revision of shack.json the save was made from. */ }
        attribute settings : ShackSettings;
    }
    item def SavedProfile :> Answer, Status {
        doc /* The profile as it is saved. The supervisor gives each part its configuration
             from it, over that part's control interface. */
        ref item request : ProfileCommand[0..1] {
            doc /* The command it answers; absent when the profile gives it unasked, at the
                 open. */ }
        attribute document : Profile;
        attribute olderValuesPending : Boolean {
            doc /* True when the values of an older station's files could not all be written
                 at the open (WstxProfileDocument::'CL-005-17'); the next open takes them over
                 again. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def SavedMemory :> Answer, Status {
        doc /* The StationMemory as it is saved (WstxProfileDocument::'CL-005-06'). */
        ref item request : ProfileCommand[0..1] {
            doc /* The command it answers; absent when the profile gives it unasked, at the
                 open. */ }
        attribute memory : StationMemory {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute unreadable : Boolean {
            doc /* True when the saved StationMemory, or a value of it, could not be used at station
                 start; what could not be used is then as its definition gives it. */ }
    }
    item def ProfileCommand :> Command { doc /* A command to the profile that one answer names. */ }
    item def SaveProfile :> ProfileCommand {
        doc /* Save this station config in the place of the saved one. It is the one way
             a change of a setting takes: the operator's change reaches the supervisor,
             which brings it here. */
        attribute config : StationConfig;
    }
    enum def SettingsCollection {
        doc /* The collections of settings whose members the operator creates, changes
             and deletes one by one. A member is named by its key, which stands once
             in its collection.
             operatingStrategies: OperatingStrategyCollection::operatingStrategies, keyed by
             OperatingStrategy::name without regard to letter case; held to
             WstxStrategies::OperatingStrategyForm.
             udpTargets: UDPConfiguration::udpTargets of the shack's settings, keyed by
             UDPTarget::address as an address: two keys name one member when they name the
             same IP address and port however written (UDPTarget); held to the rules of
             UDPTarget and UDPConfiguration.
             wantedList: SavedSharedFiles::wanted, keyed by WantedEntry::callsign as it is
             written; held to the rules of WantedEntry.
             txMacros: QSOShared::macros of the shack's settings, keyed by TxMacro::text;
             held to the rules of TxMacro.
             workingFrequencies: WorkingFrequencies::entries of the shack's settings,
             keyed by OperatingMode, band and frequency written as FT8 20m 14074000; held to the
             rules of WorkingFrequency and WorkingFrequencies. */
        enum operatingStrategies;
        enum udpTargets {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum wantedList {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum txMacros {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum workingFrequencies {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def CreateEntry :> ProfileCommand {
        doc /* Add this member to a collection; a copy is a member made from another.
             Answered by the snapshot of the collection or by SaveRefused. It carries exactly
             the member of its collection and no other member. */
        attribute collection : SettingsCollection;
        attribute expectedRevision : Integer {
            doc /* The revision of the collection's file the command was made from. */ }
        attribute operatingStrategy : OperatingStrategy[0..1] {
            doc /* For operatingStrategies. */ }
        attribute target : UDPTarget[0..1] { doc /* For udpTargets. */ }
        attribute wanted : WantedEntry[0..1] {
            doc /* For wantedList; its addedUTCMs is set by the profile. */ }
        attribute macro : TxMacro[0..1] {
            doc /* For txMacros. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute frequency : WstxStationCommands::WorkingFrequency[0..1] {
            doc /* For workingFrequencies. */ }
    }
    item def UpdateEntry :> ProfileCommand {
        doc /* Put this member in the place of the member with the key; its own key may
             differ. Answered by the snapshot of the collection or by SaveRefused. It carries
             exactly the member of its collection and no other member. collection is
             operatingStrategies, udpTargets, txMacros or workingFrequencies: a wanted entry is
             added and deleted, never changed. */
        attribute collection : SettingsCollection;
        assert constraint notWanted { collection != SettingsCollection::wantedList }
        attribute expectedRevision : Integer {
            doc /* The revision of the collection's file the command was made from. */ }
        attribute key : String;
        attribute operatingStrategy : OperatingStrategy[0..1] {
            doc /* For operatingStrategies. */ }
        attribute target : UDPTarget[0..1] { doc /* For udpTargets. */ }
        attribute macro : TxMacro[0..1] {
            doc /* For txMacros. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute frequency : WstxStationCommands::WorkingFrequency[0..1] {
            doc /* For workingFrequencies. */ }
    }
    item def DeleteEntry :> ProfileCommand {
        doc /* Remove the member with the key. Answered by the snapshot of the
             collection or by SaveRefused. */
        attribute collection : SettingsCollection;
        attribute expectedRevision : Integer {
            doc /* The revision of the collection's file the command was made from. */ }
        attribute key : String;
    }
    item def ResetFrequencies :> ProfileCommand {
        doc /* Put WSJT-X's default list in the place of the working frequencies.
             Answered by the snapshot of the collection or by SaveRefused. */
        attribute expectedRevision : Integer {
            doc /* The revision of the shack's file the command was made from. */ }
    }
    attribute def RenamedEntry {
        doc /* A member read under another key than its file gives it. */
        attribute savedName : String {
            doc /* The key in the file. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute readName : String {
            doc /* The key it is held under. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def SavedSharedFiles :> Answer, Status {
        doc /* The DefinitionFiles and the DataFiles as the profile saves them. */
        ref item request : ProfileCommand[0..1] {
            doc /* The command it answers; absent when the profile gives it unasked, at the
                 open or after another station's change. */ }
        attribute operatingStrategies : OperatingStrategyCollection {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute revision : Integer {
            doc /* The count of the changes of the file of the OperatingStrategies; 0 without a
                 file that can be used. */ }
        attribute wanted : WantedEntry[0..*] ordered {
            doc /* The wanted list (WstxSettingsCollections::WantedFile). */ }
        attribute wantedRevision : Integer {
            doc /* The count of the changes of the wanted list's file; 0 without a file
                 that can be used. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute wantedUnusable : Boolean {
            doc /* The file of the wanted list cannot be used; wanted is empty. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute unusable : Boolean {
            doc /* The file of the OperatingStrategies cannot be used; operatingStrategies
                 has no OperatingStrategy. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute mostWanted : MostWantedList[0..1] {
            doc /* The Most Wanted list. Absent while the profile holds none. */ }
        attribute mostWantedAttribution : String =
            "Club Log Most Wanted list, Club Log (c) Michael Wells G7VJR, clublog.org" {
            doc /* The source line the station shows with the Most Wanted list, with a list
                 and without one. */ }
        attribute mostWantedUnusable : Boolean {
            doc /* The Most Wanted file cannot be used. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        item countryFile : WstxCountryFileControl::CountryFileStatus {
            doc /* The CountryFile in use (CL-055-03). */ }
        item contestFile : ContestFile {
            doc /* The contest file the operator has put in place of the one the station
                 ships (WstxSettingsCollections::'CL-005-18'); without a contest while he has
                 put none and while the saved one cannot be used. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute contestFileUnusable : Boolean {
            doc /* The saved contest file cannot be used; contestFile has no contest. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute renamed : RenamedEntry[0..*] ordered {
            doc /* The OperatingStrategies read under another name, in the order of the file.
                 Empty from the next change of the OperatingStrategies. */ }
    }
    attribute def MostWantedList {
        doc /* The Most Wanted list the profile saves (WstxMostWantedFetch::MostWantedFile). */
        attribute date : String {
            doc /* The UTC date of the PCClock when the list was taken, YYYY-MM-DD. */ }
        attribute rows : MostWantedRow[1..*] ordered;
        attribute unmapped : Integer {
            doc /* The rows whose ADIF number no name of DXCCEntityNumbers carries. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def UpdateCountryFile :> ProfileCommand {
        doc /* Fetch the newest CountryFile (WstxCountryFile::'CL-055-06').
             Answered by a SavedSharedFiles or a SaveFailed. */
    }
    item def ReplaceContestFile :> ProfileCommand {
        doc /* Put these contests in the place of the contest file in use
             (WstxSettingsCollections::'CL-005-18'). Answered by a SavedSharedFiles, a
             SaveRefused or a SaveFailed. */
        attribute contests : Contest[1..*] ordered {
            doc /* The contests of the operator's file, in its order. */ }
    }
    item def UseShippedContests :> ProfileCommand {
        doc /* Go back to the contest file the station ships
             (WstxSettingsCollections::'CL-005-18'). Answered by a SavedSharedFiles or a
             SaveFailed. */
    }
    item def StationContest :> Context {
        doc /* The contest in force at the station, which the profile shows the shack's other
             stations (WstxSettingsCollections::'CL-005-18'). The supervisor gives it at
             station start and whenever it changes; it has no answer. */
        attribute contestId : String[0..1] {
            doc /* The id of the contest in force; absent while none is. */ }
    }
    item def UpdateMostWanted :> ProfileCommand {
        doc /* Fetch the Most Wanted list anew (WstxMostWantedFetch::'CL-039-30').
             Answered by a SavedSharedFiles or a SaveFailed. */
    }
    item def SaveMemory :> ProfileCommand {
        doc /* Save this StationMemory in the place of the saved one. The supervisor
             brings it when a part has changed a record. */
        attribute memory : StationMemory {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    enum def SaveRefusalReason {
        doc /* Why a save is refused: a rule forbids it. A refused save changes nothing.
             invalidSettings: a value of the settings is outside its rule.
             notAudioEndpointId: an input or an output AudioEndpoint of the settings is no
             AudioEndpoint id of its direction.
             revisionConflict: a SaveShack or a command for a collection
             was made from another revision than that of its shared file.
             entryExists: a CreateEntry, or an UpdateEntry to another key, names a key
             the collection has.
             entryUnknown: an UpdateEntry or a DeleteEntry names a key the collection
             does not have.
             collectionFull: a CreateEntry for a collection that has as many members
             as its rules allow.
             contestInForce: a ReplaceContestFile while a contest is in force at a station of
             the shack. */
        enum invalidSettings;
        enum notAudioEndpointId;
        enum revisionConflict;
        enum entryExists {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum entryUnknown {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum collectionFull {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum contestInForce {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def SaveRefused :> Refusal {
        doc /* The answer to a ProfileCommand the profile does not carry out (ProfileAccess).
             A snapshot it carries names no request; the SaveRefused names the command. */
        ref item request : ProfileCommand { doc /* The command it refuses. */ }
        attribute reason : SaveRefusalReason;
        attribute field : String[0..1] {
            doc /* For invalidSettings and notAudioEndpointId: the value outside its
                 rule, as the path of its keys in its file from the top, joined by ".", an
                 element of an array by its index in brackets, each key as the file writes it:
                 config.station.display_name, config.audio.input_audio_endpoint,
                 config.radio.powers[1].power_pct, settings.shack.callsign,
                 settings.psk_spots.enabled. For a member of a collection: the path within the
                 member, its keys written so; for a ReplaceContestFile the path from its
                 contests (contests[2].id). Absent for every other reason. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute station : String[0..1] {
            doc /* For contestInForce: the name of the station at which a contest is in force,
                 the profile's own station first, then by the order of StationsFile. Absent for
                 every other reason. */ }
        item shack : SavedShackSettings[0..1] {
            doc /* For a revisionConflict of a SaveShack or of a command of udpTargets,
                 txMacros, workingFrequencies or ResetFrequencies: shack.json as it is now. */ }
        item savedSharedFiles : SavedSharedFiles[0..1] {
            doc /* For a revisionConflict of a command of operatingStrategies or wantedList:
                 strategy.json or wanted.json as it is now. */ }
    }
    enum def SaveFailureReason {
        doc /* Why a save or a fetch could not be carried out though the profile tried. A
             failed save or fetch changes nothing.
             storageUnavailable: the file cannot be written.
             downloadFailed: an UpdateMostWanted or an UpdateCountryFile got no list or
             no file.
             invalidCountryFile: the downloaded text does not read as a CountryFile. */
        enum storageUnavailable;
        enum downloadFailed;
        enum invalidCountryFile {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def SaveFailed :> Failure {
        doc /* The answer to a ProfileCommand the profile could not carry out
             (ProfileAccess). */
        ref item request : ProfileCommand { doc /* The command it answers. */ }
        attribute reason : SaveFailureReason;
        attribute detail : String[0..1] {
            doc /* For downloadFailed: what failed; for invalidCountryFile: the line,
                 counted from 1. */ }
    }

    port def ProfileAccess {
        doc /* Written from the side of the function that uses the profile; the profile
             uses the conjugate. Each ProfileCommand is answered by exactly one item that
             names it by request; which item answers which command stands on the transitions
             of WstxProfileDocument::ProfileHolding. A snapshot without request is unasked.
             The open and the creation have no other request open beside them, so their
             answers name none. The profile deals with one command after the other. */
        out item open : OpenRequest;
        out item make : CreateRequest;
        in item created : ProfileCreated;
        in item openRefused : OpenRefused {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item openFailed : OpenFailed {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item readiness : ProfileReadiness;
        in item folder : ProfileFolder;
        in item saved : SavedProfile;
        in item shackSettings : SavedShackSettings {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item savedSharedFiles : SavedSharedFiles {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item memory : SavedMemory {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item save : SaveProfile;
        out item saveShack : SaveShack {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item create : CreateEntry;
        out item update : UpdateEntry;
        out item delete : DeleteEntry;
        out item reset : ResetFrequencies;
        out item saveMemory : SaveMemory;
        out item updateMostWanted : UpdateMostWanted {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item updateCountryFile : UpdateCountryFile {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item replaceContestFile : ReplaceContestFile {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item useShippedContests : UseShippedContests {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item stationContest : StationContest {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item refused : SaveRefused;
        in item failed : SaveFailed;
    }
    interface def ProfileAccessLink {
        doc /* A function of the station uses the profile. */
        end client : ProfileAccess;
        end profile : ~ProfileAccess;
    }
}
