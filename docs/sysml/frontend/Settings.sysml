package WstxSettings {
    private import ScalarValues::*;
    private import WstxBrowserClientPart::BrowserClient;
    private import WstxOperatorInteraction::OperatorInput;
    private import WstxProfileAccess::ProfileCommand;
    private import WstxProfileAccess::SaveRefused;
    private import WstxProfileAccess::SaveFailed;
    private import WstxTransmitControl::LevelMode;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* The settings drawer: its sections, what each shows and changes, how a change is
         saved, the OperatingStrategies' editor and the
         OperatorAlerts. */

    requirement <'CL-227-01'> 'The settings' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST offer every setting of the station and of the shack in
             a Settings drawer of the sections of SettingsSection, showing the values of the
             views config, shack and savedSharedFiles, and change them by one save or one
             member at a time.
             Settings in the top bar opens the drawer over the workspace
             (WstxOperatingScreen::Overlay::settings); the waterfall keeps running and a HALT
             stays on screen; its close control or a click outside closes it.
             Each value is marked as the shack's, shared by the stations of the PC (the view
             shack), or this station's own (the view config). What the station keeps for
             itself shows nowhere.
             This station's values are changed in the form and saved by one saveConfig of the
             whole station config; the shack's values by one saveShack from the revision they
             were read at (WstxProfileAccess::SaveShack::expectedRevision). SaveForm stands
             for each of the two documents. A section's Save gives one save for each document
             whose values in the section changed, the station's values first, then the
             shack's; each document's SaveForm goes to saving with its own save and leaves it
             by its own answer.
             A change of the input or output AudioEndpoint, the radio, the CAT port or the PTT
             method asks first while WstxQsoControl::QSOStatus::otherCallsign is present or
             QSOStatus::transmissionOn (WstxOperatingScreen::Confirmation,
             restartDuringQSO).
             A member of a collection (an OperatingStrategy, a UDPTarget, an entry of the wanted
             list, a Tx macro, a working frequency) is created, changed or deleted by its own
             control (createEntry, updateEntry, deleteEntry), one command each under
             ControlRule (WstxOperatingScreen::'CL-010-16'), outside SaveForm; so is the
             OperatingStrategy editor's Save ('CL-097-12').
             A direct control that changes a value of a document (the activity of the
             station's values; Auto Seq, Call 1st after its SetCallFirst and Hold Tx Freq after
             its SetHoldTx (WstxLowerPanel::'CL-037-01'), and Use PSK Reporter of the shack's)
             gives
             the save of that document built from its last view with only its value changed,
             never from the form. A form's save of the station's values takes the values of the
             latest view config and puts in them only the fields the operator changed in the
             form; a form's later save of the shack's values made from an older view is refused
             revisionConflict (SaveForm).
             Unsaved changes stay until they are saved or Reload is pressed (SaveForm). While
             a SaveForm is in unsaved, a close or a reload of the window brings the browser's
             own question whether to leave the page; in every other state none comes.
             Each command or read of its controls goes as one LinkExchange
             (WstxListener::'CL-003-08'), and its answer is the answer to that request
             (StationRequest::commandId; a read's answer names its read).
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02').
             An update from a file goes as web's upload (WstxLogbookUpload::'CL-003-13'): the
             reservation and the parts of the file the operator chose in Files, and the answers
             to them (UploadAnswer of that upload's id). */
        require WstxListener::'CL-003-08' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        require WstxLogbookUpload::'CL-003-13' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    enum def SavedDocument {
        doc /* The two documents a form saves. config: this station's values, saved by
             saveConfig. shack: the shack's values, saved by saveShack. */
        enum config;
        enum shack;
    }
    state def SaveForm {
        doc /* The settings form of one document: it stands for each of the two. Save is
             enabled in edited only, and only while WstxOperatingScreen::Link is connected. In
             saving the fields take no typing; in held they do. A Save whose change asks first
             (restartDuringQSO) sends nothing while the question is open: the form stays
             edited; the confirm gives the save (saving), the decline leaves it edited.
             The link lost in saving: the LinkExchange goes on and decides; in every other state it
             changes nothing. After a new start, a save in saving ends without an answer
             (lost) or is refused (refused); in edited and held the form keeps what was typed;
             in clean viewCame takes the new views. An event in a state with no
             transition for it changes nothing: a change of a field in edited or held keeps
             it, and a view that comes in edited or held leaves what was typed. */
        ref part browser : BrowserClient;
        attribute document : SavedDocument;
        attribute onField : Boolean { doc /* True for an input that changes a field. */ }
        attribute onSave : Boolean {
            doc /* True, while Link is connected, for a press of the document's Save that asks
                 nothing first and for the confirm of its question restartDuringQSO;
                 false for every other input. */ }
        attribute onReload : Boolean { doc /* True for a press of Reload. */ }
        attribute conflictRefusal : Boolean {
            doc /* True for a SaveRefused of the reason revisionConflict; false for every
                 other. */ }
        attribute saveAnswered : Boolean {
            doc /* True from the coming of the view of the document that names the save on its
                 way by its request; false again at the next save. */ }
        attribute ownSaveFailed : Boolean {
            doc /* True for a SaveFailed that names the form's save on its way by its request;
                 false for every other. */ }
        attribute saveRefused : Boolean {
            doc /* True when the save's answer is a refusal other than a SaveRefused of the
                 reason revisionConflict: a SaveRefused of another reason, a StationRefused or
                 a refusal of the link; false again at the next save. */ }
        attribute saveLost : Boolean {
            doc /* True when the save's answer counts as not come
                 (WstxOperatingScreen::AnswerTiming::answerMs, ControlRule); false again at the
                 next save. */ }
        attribute viewsNew : Boolean {
            doc /* True when a view of the document has come that the form has not taken; false
                 once the form has taken it. */ }

        entry; then clean;
        state clean;
        state unsaved {
            doc /* Groups edited and held; it has no meaning of its own. */
            entry; then edited;
            state edited;
            state held;
        }
        state saving;

        transition edit first clean accept input : OperatorInput via browser.operator
            if onField then unsaved.edited;
        transition save first unsaved.edited accept input : OperatorInput via browser.operator
            if onSave do send new ProfileCommand() via browser.station then saving {
            doc /* The save of the document: saveConfig or saveShack. */ }
        transition saved first saving accept when saveAnswered then clean {
            doc /* 'Saved'; the form takes its values. */ }
        transition refused first saving accept when saveRefused then unsaved.edited {
            doc /* Its reason shows at the field it names (SaveRefused::field, the path of
                 the value from the top of the document's file, such as
                 config.station.display_name or settings.shack.callsign; 'Invalid callsign'
                 for the callsign) or in the form's line; the form keeps what was typed. */ }
        transition failed first saving accept failure : SaveFailed via browser.station
            if ownSaveFailed then unsaved.edited {
            doc /* Its reason in words shows in the form's line; the form keeps what was
                 typed. */ }
        transition conflicted first saving accept refusal : SaveRefused via browser.station
            if conflictRefusal then unsaved.held {
            doc /* The form keeps what was typed and shows 'Settings changed elsewhere · reload
                 saved settings before saving'; Save stays disabled until Reload. */ }
        transition lost first saving accept when saveLost then unsaved.held {
            doc /* 'Save outcome unknown. Reload saved settings before retrying.'; Save stays
                 disabled until Reload. */ }
        transition reload first unsaved accept input : OperatorInput via browser.operator
            if onReload then clean {
            doc /* The last views in the form; 'Loaded saved settings.' */ }
        transition viewCame first clean accept when viewsNew then clean {
            doc /* The form takes the view. */ }
    }

    enum def SettingsSection {
        doc /* The sections of the drawer, in the order shown; each literal what it shows. */
        enum station {
            doc /* The station's name (WstxProfileAccess::ProfileConfig::displayName), offered
                 as the radio's name, a FlexRadio's model and slice A to F, or 'No radio', taken
                 or typed; a refusal of its save shows. The shack's callsign, grid,
                 continent (WstxProfileAccess::ShackConfig::continent;
                 WstxRankingControl::RankingStatus::derivedContinent shows while it is not set)
                 and CQ words (ShackConfig::cqWords), proposed as the continent's code and the
                 primary prefix of the DXCCEntity of the shack's callsign (the read dxccEntity),
                 taken or changed. The fields of each LogRecord, with the labels of WSJT-X's Log
                 QSO window: 'Operator' and 'Comments' (WstxLogControl::LogShackConfig::operator
                 and 'comment', the shack's), 'Tx power' and 'Prop Mode'
                 (WstxLogControl::LogStationConfig::txPower and propMode, this station's), each
                 empty while it is not set. */ }
        enum radio {
            doc /* The radio, from radio control's catalogue by Hamlib's name
                 (WstxRadioControl::ControlSelection::rigModel, as WSJT-X's radio list); the
                 ControlMode, the CAT port and the PTT method. The radio's line,
                 WstxRadioControl::RadioStatus in words: 'ready · <dial> <RadioMode>', 'CAT
                 unavailable · <error in words> · automatic retry in <n> s', '<port> in use by
                 another program' for the port held elsewhere, 'Actual radio frequency unknown'
                 while the dial is not known; there is no Connect or Disconnect. The AGC
                 choice, hidden for a radio without it, with its line from RadioStatus::held
                 ('Radio AGC <value> · set and read back', '· read back, already as set', '·
                 not applied · <reason>', '· not yet read from the radio') and 'AGC SLOW ·
                 recommended for FT8/FT4'. The automatic discovery of the radio
                 (WstxRadioControl::RadioShackConfig::radioDiscovery), a switch whose label is its
                 confirmation: 'Find the radio automatically · USB SEND and USB keying
                 (CW/RTTY) are OFF or the radio is on a dummy load; opening a port can pulse
                 DTR/RTS, also on other CP210x boards'; ticking it gives that confirmation.
                 Apply recommended settings (WstxRadioControl::ApplyRecommended, asked first:
                 WstxOperatingScreen::Confirmation, applyRecommended). The audio: the input
                 with the Rx level meter beside it (WstxStationLink::StationTick::rxLevelDb,
                 marked low and high by WstxLowerPanel::LevelMarks, 'Tx · not measured' in a
                 transmitted period), the output, and the radio's recommendation; each offers
                 None and the AudioEndpoints of its direction (the read endpoints,
                 WstxAudioControl::ListAudioEndpoints, when the drawer opens), shown by its label
                 and saved by its id, its id shown on hover; a saved AudioEndpoint that is gone
                 shows its last known name, marked absent. The output power of the station's band
                 in percent, set by a slider (WstxRadioControl::RadioConfig::powers), with what
                 came of it
                 (RadioStatus::held). The audio drive: a slider for the station's band
                 (WstxTransmitControl::TransmitConfig::levels, as WSJT-X's Pwr), offered and
                 saved only while WstxTransmitControl::TxLevelStatus::levelMode is manual, and Set
                 level (WstxTransmitControl::FindLevel) only while it is automatic; the meters
                 and the drive's warnings in both. Split operation, 'None', 'Rig' or 'Fake It'
                 (TransmitConfig::split), with a radio over CAT. Every control of a radio
                 function the radio lacks is disabled (WstxOperatingScreen::'CL-017-01'). */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: Settings > Radio, Rig and Pwr";
            }
        }
        enum flex {
            doc /* Only on a profile of the native connection: the receive antenna
                 (WstxFlexControl::NativeIntent::rxAntenna, this station's); the radio's address,
                 its register port and the discovery address
                 (WstxProfileAccess::ShackSettings::flex, the shack's, saved by saveShack), each
                 empty while it is not set; and the session's line from
                 the view nativeSession: 'Native FlexRadio <status> · <error> · <model,
                 firmware, serial, address, API> · slice <letter, frequency, RadioMode, antenna> ·
                 transmit unsupported', or 'Native FlexRadio status stale · station
                 disconnected' while the link is not connected. */ }
        enum operating {
            doc /* Auto Seq and the repetition limit (WstxQsoControl::QSOShared), and Call 1st
                 (the control of WstxLowerPanel::'CL-037-01'); the Tune limit in seconds
                 (WstxTransmitControl::TransmitShackConfig::tuneSeconds); the
                 Rx and Tx offsets at station start; the working frequencies (the collection
                 workingFrequencies), Reset (WstxProfileAccess::ResetFrequencies) and the IARU
                 region (WstxStationCommands::WorkingFrequencies::region); Log automatically
                 (WstxQsoControl::QSOShared::logQSOAtCompletion); the Tx macros (the collection
                 txMacros). 'Enable AP' (WstxQsoControl::QSOShared::ft8APEnabled), as WSJT-X's
                 Decode menu: in FT8 the decoder tries a-priori decoding; off at first. 'Decode
                 depth', 'Fast', 'Normal' or 'Deep' (QSOShared::decodeDepth), as WSJT-X's Decode
                 menu. 'F Tol' in Hz (QSOShared::superFoxToleranceHz), as WSJT-X's for a Hound.
                 'OTP URL'
                 (QSOShared::foxVerificationURL; blank is the default) and 'Show OTP messages'
                 (QSOShared::showFoxCodes), as WSJT-X's. The activity stands in the fold-out
                 (WstxQsoPane::'CL-111-09'). */ }
        enum operatingStrategies {
            doc /* The OperatingStrategy editor ('CL-097-12'); the wanted list, the one place
                 where it is edited, one entry at a time (the collection wantedList); the Most
                 Wanted list (WstxProfileAccess::SavedSharedFiles::mostWanted), 'List from <date> ·
                 <n> entries' with the entries mapped to no DXCCEntity (MostWantedList::unmapped),
                 or 'No list; strategies call the strongest first', with the attribution
                 SavedSharedFiles::mostWantedAttribution beside either, and Update Most Wanted
                 (WstxProfileAccess::UpdateMostWanted), fetched once on the click, whose
                 refusal keeps the list and shows its reason in one line; the OperatorAlert history,
                 newest first, with Clear ('CL-042-07'). */
        }
        enum files {
            doc /* It opens the logbook (WstxOperatingScreen::Overlay::logbook). The update
                 from ADIF: a file, then the button; the file goes in parts
                 (WstxStationLink::Transfers) with its progress
                 (WstxStationLink::UploadAnswer::uploadedBytes) and its line, 'Logbook updated: N
                 added, M already present (C confirmations updated)'
                 (WstxLogControl::UpdateResult) or 'Logbook not updated · <reason>'.
                 Export Cabrillo (WstxCabrilloExport::'CL-010-21'), as WSJT-X's: the fields of the
                 header with its labels, 'Location', 'Contest', 'Callsign', 'Category-Operator',
                 'Category-Transmitter', 'Category-Power', 'Category-Assisted', 'Category-Band',
                 'Claimed-Score', 'Operators', 'Club', 'Name', 'Address' and 'Address'
                 (WstxProfileAccess::ShackSettings::cabrilloHeader, the shack's, saved by
                 saveShack); the start and the end of the ContestTimes, typed as UTC to the
                 minute in the form of WstxStrategies::ContestSelection::start and 'end', at
                 first those of the contest in force (OperatingStrategiesStatus::contest), else
                 empty; and 'Export', which gives WstxRankingControl::ExportCabrillo with them.
                 'Export' is disabled while the start or the end is not of that form or the end
                 is not after the start, and while the shack's SaveForm is not clean, titled
                 'Save the header first', since the file takes the header as saved. A
                 CabrilloFile is saved by the browser as a download of a file ending .cbr, as
                 WSJT-X's Cabrillo Log; a CabrilloFailed shows 'Cabrillo not exported · the
                 logbook cannot be read' in the section's line.
                 The contest file: 'Shipped contests' while
                 WstxProfileAccess::SavedSharedFiles::contestFile contains no contest, else '<n>
                 contests', the number of its contests; 'Contest file cannot be used · the
                 shipped contests are in use' while SavedSharedFiles::contestFileUnusable;
                 'Replace contest file', a file the operator chooses, whose contests go as
                 WstxProfileAccess::ReplaceContestFile, a refusal showing its reason with the
                 path it names (SaveRefused::field) in the section's line, for contestInForce 'A
                 contest is in force at <SaveRefused::station>', and a file that is no
                 JSON not sent, the line saying 'Not a contest file'; 'Use shipped contests'
                 (WstxProfileAccess::UseShippedContests).
                 The CountryFile in use (WstxCountryFileControl::CountryFileStatus: its version
                 and source) and Update CountryFile (WstxProfileAccess::UpdateCountryFile). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum destinations {
            doc /* The WSJT-X UDP interface: the station's instance name; the UDPTargets (the
                 collection udpTargets: address and port, enabled, the multicast TTL or hop
                 limit, the interface and the messages it gets,
                 WstxUdpControl::UDPTarget::messages), each with its status from the read udp
                 (WstxUdpControl::UDPReading: active, schema, last send, error); the note that
                 programs listen and send nothing to the station.
                 PSK Reporter: Listen to PSK Reporter spots
                 (WstxHearing::PSKSpotsConfig::enabled) with its line from the view pskSpots
                 (WstxHearing::FeedStatus): 'Connected · no spot yet', 'Connected · last spot
                 <n> min ago', 'Off', 'Not connected · <error in words> · retrying', and 'Not
                 connected · retrying' while it is connecting;
                 Use PSK Reporter as in WstxQsoPane::'CL-039-31'; and 'Enable PSK Reporter
                 Spotting' (PSKSpotsConfig::receptionReports), as WSJT-X's, with 'Reception reports
                 not sent · retrying' while WstxHearing::FeedValues::receptionReportLost.
                 'Broker' and 'Collector' (WstxHearing::PSKReporterHosts), each a host and a
                 port, for tests; empty: the official ones.
                 The UDPTargets and the three switches are the shack's, the broker and the
                 collector this station's. */ }
        enum display {
            doc /* This browser's choices (FrontendDisplayChoices): the theme and its switch with
                 its two times; the display, 'Detailed', 'Thin' or 'Off', with the note that
                 Detailed needs a fast link; Flatten and the spectrum line; the HighlightSlots,
                 each with its colour; distances in km or miles; the OperatorAlerts' Sound and
                 Browser notification, which apply to the ring too ('CL-042-07', 'CL-042-08').
                 Each applies at once. */ }
        enum advanced {
            doc /* Shown and not changed: the listener's address and the origin
                 (WstxProfileAccess::StationConfig::web) and the connection type
                 (WstxProfileAccess::ProfileConfig::connectionType), from the view config. The
                 readiness of each function (WstxOperatingScreen::'CL-010-07'). The clock in
                 words from the read clock (WstxStationTime::ClockQuality), both its lines
                 following each event of that read while the drawer is open
                 (WstxStationLink::SocketProtocol::readEventMs): StationTime's
                 status and its ClockCorrection; the TimeServer and its status; the Windows
                 time service's status, and for a PCClock that is off the remedy by it; the
                 stations heard, 'Clock accepted (stations heard are not off to one side)' or how
                 far they are off; the warning, pcClockOff 'PC clock <n> ms fast|slow vs NTP · see
                 Settings', ntpUnreachable 'NTP not reachable · check the network', stationsOff
                 'Clock corrected <±n> ms from the air · PC clock matches NTP, check audio
                 latency'. Tune at an entered Tx offset (WstxQsoControl::Tune with
                 txOffsetHz). The link's details: its state (WstxOperatingScreen::Link), the
                 station's version and build and the time of the last station.status, with
                 'Refresh', which gives station.get; the profile's id and name and the boot_id,
                 from the view config. Diagnostics: Save FT8 decode windows
                 (WstxReceiveControl::ReceiveConfig::windowDump) with the latest window's
                 counters (the read diagnostics); the radio's facts as read
                 (WstxRadioControl::RadioStatus::facts). */ }
    }

    verification <'TC-039-021'> 'Every section of the settings drawer' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def SaveKind {
            enum saveConfig; enum saveShack; enum createEntry; enum updateEntry; enum deleteEntry;
        }
        enum def SectionTried {
            enum station; enum radio;
            enum flex { doc /* Needs a profile of the native connection. */ }
            enum operating; enum operatingStrategies; enum files; enum destinations; enum display;
            enum advanced;
        }
        in section : SectionTried default SectionTried::station {
            ref varies :> browser.operator.input; }
        in save : SaveKind default SaveKind::saveConfig { ref varies :> browser.operator.input; }
        in askFirst : Boolean default false { ref varies :> browser.station.qso; }
        in drive : LevelMode default LevelMode::automatic {
            ref varies :> browser.station.txLevel.levelMode; }
        in upload : Boolean default false { ref varies :> browser.station.uploadAnswer; }
        objective { verify 'CL-227-01'; }
    }

    requirement <'CL-073-01'> 'A save\'s answer is its outcome' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST take the answer of a save as its outcome, and never send
             a save again by itself (SaveForm).
             Each command or read of its controls goes as one LinkExchange
             (WstxListener::'CL-003-08'), and its answer is the answer to that request
             (StationRequest::commandId; a read's answer names its read).
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        require WstxListener::'CL-003-08' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-073-001'> 'A save answered, refused or lost' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def ViewCame {
            enum 'none';
            enum inClean { doc /* A view of its document in clean: taken. */ }
            enum inEdited { doc /* A view of its document in edited: kept; held is alike. */ }
        }
        in reload : Boolean default false { ref varies :> browser.operator.input; }
        in viewCame : ViewCame default ViewCame::'none' {
            ref varies :> browser.station.config; ref variesToo :> browser.station.shack; }
        in connected : Boolean default true { ref varies :> browser.station; }
        objective { verify 'CL-073-01'; }
    }

    requirement <'CL-097-12'> 'The OperatingStrategies\' editor' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST offer an editor of the saved OperatingStrategies over the
             screen, with a HALT of its own, whose save selects nothing.
             It opens from edit (WstxBandActivityPane::'CL-039-04') or Settings >
             Strategies and contests
             (WstxOperatingScreen::Overlay::operatingStrategyEditor); Rx control keeps
             running. It lists the OperatingStrategies grouped 'Strategy' and 'Contest',
             Default first: the built-ins, changed or not, and the operator's own.
             A new OperatingStrategy is made only as a copy of another, '<name> copy', keeping its
             class, contest and OperatorAlert; a class is never switched.
             A built-in (WstxStrategies::OperatingStrategiesStatus::builtins) is edited in
             place. It is changed while the saved OperatingStrategies of the view
             savedSharedFiles contain one with exactly its name, its class and its contest
             (WstxStrategySelection::'CL-216-01'). Its name, class and
             contest are not edited, and it has no Delete. Its Save gives createEntry of the
             collection operatingStrategies with exactly its name, class and contest while it
             is not changed, and updateEntry once it is. 'Factory reset', offered for a changed
             built-in only, asks first (WstxOperatingScreen::Confirmation, factoryReset); its
             confirm gives the deleteEntry of that saved one.
             An OperatingStrategy shows the decisions of WstxStrategies::OperatingStrategyForm in
             their order, the OperatorAlert among them (Off or a sound of
             WstxStrategies::OperatorAlertSound, each heard when chosen), the CQ pause, and the CQ
             calls ('CQ calls without an answer'); there is no busy pause. A refused value shows at
             its control with its reason (the refusal's field: its path of
             WstxStrategies::ConfigurationKeys).
             The preview evaluates the unsaved form against the latest period
             (WstxRankingControl::EvaluateRequest with the draft) after each edit and shows
             each DecodedMessage's rank and why.
             Save gives one createEntry or updateEntry of the collection operatingStrategies,
             under ControlRule and outside SaveForm, and selects nothing; Delete, of the
             operator's own only, gives deleteEntry, and deleting the active OperatingStrategy
             ends the selection (the view
             operatingStrategiesStatus says so, WstxBandActivityPane::'CL-039-04').
             Each rename by the station shows once, in the editor, as 'Renamed <from> to
             <to>'.
             The contest prompt offers a contest's ContestTimes and its OperatingStrategies from the
             read contests (WstxStrategies::ContestList), and shows the contest's scheduleText,
             automationText and notes (WstxStrategies::Contest).
             Each command or read of its controls goes as one LinkExchange
             (WstxListener::'CL-003-08'), and its answer is the answer to that request
             (StationRequest::commandId; a read's answer names its read).
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        require WstxListener::'CL-003-08' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-097-020'> 'An OperatingStrategy copied, edited, previewed or deleted' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def EditorAction {
            enum copySaved; enum editSaved; enum deleted; enum activeDeleted; enum previewed;
            enum operatorAlertChosen; enum contestPrompt;
            enum builtinEdited { doc /* A built-in not changed before: createEntry. */ }
            enum factoryReset {
                doc /* Needs a changed built-in; the question confirmed: deleteEntry. */ }
        }
        in edit : EditorAction default EditorAction::copySaved {
            ref varies :> browser.operator.input; }
        in renamed : Boolean default false { ref varies :> browser.station.savedSharedFiles; }
        objective { verify 'CL-097-12'; }
    }

    requirement <'CL-042-07'> 'The OperatorAlerts announced and listed' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST list the station's OperatorAlerts and announce each new one
             by sound and by the browser's notification, as the operator chose for this browser.
             Sound and Browser notification, both off by default, are
             FrontendDisplayChoices::operatorAlertSound and operatorAlertNotify; ticking Browser
             notification is the one place that asks the browser for its permission, and one not
             granted leaves it unticked with the reason.
             The history of the view operatorAlertHistory
             (WstxRankingControl::OperatorAlertHistory), in Settings > Strategies and
             contests, newest first, each '<HH:MM:SS> <callsign> <message> · <rule> · <band>
             <OperatingMode> · <snr> dB · <dxcc>', with Clear
             (WstxRankingControl::ClearOperatorAlerts).
             The first event of the view operatorAlertHistory on a socket, at load and after a
             new link, lists its OperatorAlerts and announces none; a later event announces each
             OperatorAlert newer than every one the page has seen. An OperatorAlert recorded
             while the link was lost is listed and not announced (best effort).
             An OperatorAlert announced plays its WstxRankingControl::OperatorAlertEntry::sound
             while Sound is on and the page is shown, and gives the notification 'Alert
             <callsign>' with '<message> · <rule>' while Browser notification is on, also while
             the page is
             hidden. An OperatorAlert with WstxRankingControl::OperatorAlertEntry::callsOwnStation
             is announced as 'CL-042-08' says, and in no other way.
             Each command or read of its controls goes as one LinkExchange
             (WstxListener::'CL-003-08'), and its answer is the answer to that request
             (StationRequest::commandId; a read's answer names its read).
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        require WstxListener::'CL-003-08' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-042-007'> 'The OperatorAlert history, its sound and its notification' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def OperatorAlertChoice { enum bothOff; enum sound; enum notification; }
        enum def FirstOperatorAlert { enum newOperatorAlert; enum historyAtFirstView; }
        in choice : OperatorAlertChoice default OperatorAlertChoice::bothOff {
            ref varies :> browser.displayChoices.operatorAlertSound;
            ref variesToo :> browser.displayChoices.operatorAlertNotify; }
        enum def PageShown {
            enum shown;
            enum hidden { doc /* Needs the notification on: only it acts while the page is
                 hidden. */ }
        }
        in page : PageShown default PageShown::shown { ref varies :> browser.operator; }
        in arrival : FirstOperatorAlert default FirstOperatorAlert::newOperatorAlert {
            ref varies :> browser.station.operatorAlertHistory; }
        in clear : Boolean default false { ref varies :> browser.operator.input; }
        in ring : Boolean default false {
            doc /* true: the new OperatorAlert is a ring (callsOwnStation, 'CL-042-08'). */
            ref varies :> browser.station.operatorAlertHistory; }
        objective { verify 'CL-042-07'; verify 'CL-042-08'; }
    }

    requirement <'CL-042-08'> 'An OtherStation that calls OwnStation rings' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST ring with the old phone ring for each new OperatorAlert of
             an OtherStation that calls OwnStation, and tell it by the browser's notification,
             as the operator chose for this browser.
             Such an OperatorAlert is one with
             WstxRankingControl::OperatorAlertEntry::callsOwnStation
             (WstxAlert::'CL-042-04': an OtherStation that calls OwnStation, is not on the
             ignore list and is not the OtherStation of the QSO in progress, also while no QSO
             is in progress). It is new,
             and announced, as 'CL-042-07' says of every OperatorAlert, by the same choices:
             it plays its OperatorAlertEntry::sound, the old phone ring
             (WstxStrategies::OperatorAlertSound::oldPhone), and no other sound, while Sound
             (FrontendDisplayChoices::operatorAlertSound) is on and the page is shown; Sound off
             mutes it. It gives the notification '<callsign> calls you' with its message while
             Browser notification is on, also while the page is hidden.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }
}
