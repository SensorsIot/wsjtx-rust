package WsjtRustShack {
    doc /* The shack, its stations, and the shack's environment. */
    private import ScalarValues::*;
    private import SequenceFunctions::size;
    private import ControlFunctions::forAll;
    private import WstxMarks::*;
    private import WsjtRustRadio::Radio;
    private import WsjtRustBandPicture::BandPicture;
    private import WsjtRustBandPicture::DecodedMessagePort;
    private import WsjtRustOperator::Operator;
    private import WsjtRustAgent::ShackAgent;
    private import WsjtRustPCClock::PCClock;
    private import WsjtRustPCAudio::PCAudio;
    private import WsjtRustPSKReporter::PSKReporter;
    private import WsjtRustExternalLog::ExternalLog;
    private import WsjtRustClubLog::ClubLog;
    private import WsjtRustFoxVerifier::FoxVerifier;
    private import WsjtRustLoTW::LoTW;
    private import WsjtRustCountryFiles::CountryFiles;
    private import WsjtRustQSO::QSO;
    private import WsjtRustQSO::QSOJournalPort;
    private import WsjtRustAuto::Auto;
    private import WsjtRustAuto::AutoJournalPort;
    private import WsjtRustReceive::Receive;
    private import WsjtRustTransmit::Transmit;
    private import WsjtRustTransmit::TransmitJournalPort;
    private import WsjtRustRanking::Ranking;
    private import WsjtRustUI::UIPort;
    private import WsjtRustUI::StationUI;
    private import WsjtRustUI::ShackUI;
    private import WsjtRustUI::ShackLifePort;
    private import WsjtRustUI::ShackCloseAnswer;
    private import WsjtRustUI::HaltRequestPort;
    private import WsjtRustUI::EmergencyHaltRequest;
    private import WsjtRustUI::AutoPort;
    private import WsjtRustUI::SetAuto;
    private import WsjtRustUI::TransmitCondition;
    private import WsjtRustUI::OffReason;
    private import WsjtRustRadioController::RadioController;
    private import WsjtRustRadioController::SlicePort;
    private import WsjtRustRadioController::AudioJournalPort;
    private import WsjtRustRadioController::RadioHaltPort;
    private import WsjtRustRadioController::HaltCauseSeen;
    private import WsjtRustRadioController::HaltTransmitter;
    private import WsjtRustRadioController::HaltCause;
    private import WsjtRustManualSelector::ManualSelector;
    private import WsjtRustShackLog::ShackLog;
    private import WsjtRustShackLog::LogFileRead;
    private import WsjtRustSettings::ShackSettings;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustSettings::SettingsQuestion;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustSettings::OperatingModePort;
    private import WsjtRustSettings::SetOperatingMode;
    private import WsjtRustSettings::OperatingModeRefused;
    private import WsjtRustSettings::StrategySelectionRefused;
    private import WsjtRustSettings::WhatRuns;
    private import WsjtRustSettings::UpdateEntry;
    private import WsjtRustSettings::SettingsCollection;
    private import WsjtRustSettings::StationRecord;
    private import WsjtRustSettings::OperatingStrategy;
    private import WsjtRustSettings::StrategySelectionPort;
    private import WsjtRustSettings::SetOperatingStrategy;
    private import WsjtRustSettings::SetSpecialActivity;
    private import WsjtRustSettings::SetLogFields;
    private import WsjtRustQSO::HaltQSO;
    private import WsjtRustQSO::PeriodParity;
    private import WsjtRustQSO::QSO::Activity;
    private import WsjtRustShackTime::ShackTime;
    private import WsjtRustCarriers::*;
    private import WsjtRustRadioController::CatLink;
    private import WsjtRustRadioController::SliceAudioLink;
    private import WsjtRustRadioController::TransmitterAudioLink;
    private import WsjtRustShackLog::ExternalLogLink;
    private import WsjtRustShackLog::LoTWUploadLink;
    private import WsjtRustBandPicture::ReceptionReportLink;
    private import WsjtRustBandPicture::PSKSpotLink;
    private import WsjtRustQSO::FoxVerificationLink;
    private import WsjtRustSettings::MostWantedListLink;
    private import WsjtRustSettings::CountryFileLink;
    private import WsjtRustSettings::PCAudioLink;
    private import WsjtRustPCClock::PCTimeLink;
    private import WsjtRustNeeds::BehaviorBaseline;

    part def Shack {
        @ImplementedIn {
            module = "crates/shack/src/lib.rs; crates/shack/src/main.rs; "
                + "crates/shack/src/shack.rs; crates/shack/src/limits.rs; "
                + "crates/shack/src/convert.rs; crates/shack/src/operating_system.rs; "
                + "crates/shack/src/operating_system/app_windows.rs; "
                + "crates/shack/src/data_directory.rs; crates/shack/src/threads.rs; "
                + "crates/shack/src/journal.rs; "
                + "crates/shack/src/program.rs; crates/shack/src/program/shared.rs; "
                + "crates/shack/src/program/shack.rs; crates/shack/src/program/radio.rs; "
                + "crates/shack/src/program/no_flex_radio.rs; crates/shack/src/program/log.rs; "
                + "crates/shack/src/program/uis.rs";
        }
        part stations : OwnStation[1..6] {
            doc /* As many stations as the radio offers slices at that moment, at most six, each
                   named by its letter, A to F ('CL-005-09'). */
        }
        assert constraint stationsAsSlices { size(stations) == radioController.slicesOffered }
        part shackUI : ShackUI;
        part shackTime : ShackTime;
        part settings : ShackSettings;
        part shackLog : ShackLog;
        part radioController : RadioController;
        port haltRequestPort : ~HaltRequestPort;
        port radioHaltPort : ~RadioHaltPort;
        port emergencyHaltPort : EmergencyHaltPort;
        port shackLifePort : ~ShackLifePort;
        port autoJournalPort : ~AutoJournalPort {
            @BuildStatus { build = BuildProgress::built; }
        }
        port qsoJournalPort : ~QSOJournalPort {
            @BuildStatus { build = BuildProgress::built; }
        }
        port transmitJournalPort : ~TransmitJournalPort {
            @BuildStatus { build = BuildProgress::built; }
        }
        port stationJournalPort : ~StationJournalPort {
            @BuildStatus { build = BuildProgress::built; }
        }
        port audioJournalPort : ~AudioJournalPort {
            @BuildStatus { build = BuildProgress::planned; }
        }
        port decodedMessagePort : ~DecodedMessagePort {
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute journal {
            doc /* The journal, and how long its lines are kept at least ('CL-005-25'). */
            @BuildStatus { build = BuildProgress::built; }
            attribute keptDays : Integer = 7;
        }
        attribute shackClosing : Boolean default false {
            doc /* The shack closes, at a confirmed closing or for a new start: false before, true
                   from the entry into ending on. The shack owns it; the ShackUI reads it. */
        }
        attribute callsignAtStart : String {
            doc /* The callsign the settings held at the shack's start, the same for the whole run.
                   The shack owns it. */
        }
        attribute startsAgain : Boolean default false {
            doc /* The shack starts again once it has ended, since its callsign changed
                   ('CL-005-09'). The shack owns it. */
        }
        bind shackLifePort.shackClosing = shackClosing;
        attribute shackInService : Boolean default false {
            doc /* The shack owns it; the shack log and the radio controller are bound to it
                   ('CL-005-09'). */
        }
        bind shackLog.shackInService = shackInService;
        bind radioController.shackInService = shackInService;
        bind settings.autoOnAtStations = stations.autoOn;
        bind settings.qsoActiveAtStations = stations.qso.aPrioriContext.qsoActive;
        bind settings.onAirAtStations = stations.transmit.onAir;
        bind settings.tuneOnAtStations = stations.transmit.tuneOn;
        bind settings.slicesOffered = radioController.slicesOffered;
        bind settings.hamlibRigs = radioController.hamlibRigs;
        bind settings.radioPlace = radioController.radioPlace;
        attribute startRefusal : ShackStartRefusal[0..1] {
            doc /* Why the shack's start ended. The shack owns it. */
        }
        attribute shackEndLimits : ShackEndLimits;
        attribute behaviorBaseline : BehaviorBaseline;
        attribute closeWaitOver : Boolean {
            doc /* shackEndLimits::closeWaitMs have passed since the shack gave the radio controller
                   ShackEnds, of the time that has passed. The shack owns it. */
        }
        bind settings.selectedStrategies = stations.selectedStrategy;
        bind stations.operatingStrategies = settings.operatingStrategies;
        connection sliceAudio connect [1] radioController.sliceTwins.sliceAudioPort
            to [1] stations.receive.sliceAudioPort {
            doc /* A slice twin gives its station's receive the slice audio, whether the slice is
                   live and gives audio, and the dial frequency the slice actually has; each station
                   has one slice twin, each slice twin one station. */
        }
        connection transmissionAudio connect [1..6] stations.transmit.transmissionAudioPort
            to [1] radioController.transmitterTwin.transmissionAudioPort {
            doc /* Each station's transmit gives the transmitter twin the audio of each transmission
                   and each Tune tone, and its halt; the transmitter twin tells transmit when the
                   audio has started and when it has ended. */
        }
        connection transmitterSlice connect [1..6] stations.transmit.transmitterSlicePort
            to [1] radioController.transmitterTwin.transmitterSlicePort {
            doc /* Each station's transmit tells the transmitter twin whether a CQ or a QSO needs
                   the transmitter, asks for it, for a transmission, a Tune or a level finding, and
                   gives it back; the transmitter twin approves, with the shift of the split
                   operation, or refuses, and may take its approval back. It flows both ways. */
        }
        connection transmitterStatus
            connect [1] radioController.transmitterTwin.transmitterStatusPort
            to [1] shackUI.transmitterStatusPort {
            doc /* The transmitter twin gives the ShackUI the audio drive, the levels of
                   a Tune tone and the output power of each band, the LevelMode, the meters, the
                   warnings, the result of a level finding, why the radio cannot transmit and the
                   wait to the next attempt at the radio link; the operator's choice there asks the
                   transmitter twin for another audio drive or output power. It flows both ways. */
        }
        connection haltRequest connect [1] shackUI.haltRequestPort to [1] haltRequestPort {
            doc /* The operator's Emergency halt in the ShackUI asks the shack for the emergency
                   halt. */
        }
        connection stationHaltRequest connect [1..6] stations.ui.controls.haltRequestPort
            to [1] haltRequestPort {
            doc /* The operator's Emergency halt in any StationUI, also a detached one, asks the
                   shack for the one emergency halt of every station. */
        }
        connection radioHalt connect [1] radioController.radioHaltPort to [1] radioHaltPort {
            doc /* The radio controller reports to the shack each cause of an emergency halt its
                   twins see, after the twin has halted the transmitter; the shack orders it to
                   halt the transmitter when the operator asks for the halt. It flows both ways. */
        }
        connection emergencyHalt connect [1] emergencyHaltPort
            to [1..6] stations.emergencyHaltPort {
            doc /* The shack gives every station the emergency halt with its HaltCause. */
        }
        connection radioControllerUI connect [1] radioController.radioControllerPort
            to [1] shackUI.radioControllerPort {
            doc /* The radio controller gives the ShackUI the radio found and whether it differs
                   from the one the settings name, whether there is no radio, the slices the radio
                   offers, the letter of each slice attached and whether it is live, and the
                   letters of the slices closed outside the shack; the ShackUI gives the operator's
                   answer about one of these. It flows both ways. */
        }
        connection shackLife connect [1] shackUI.shackLifePort to [1] shackLifePort {
            doc /* The operator's confirmed closing in the ShackUI asks the shack to end; the shack
                   gives whether it closes. It flows both ways. */
        }
        connection bandChoice connect [1] stations.ui.controls.bandChoicePort
            to [1] radioController.sliceTwins.bandChoicePort {
            doc /* The band, or the working frequency of a band, the operator chooses in a station's
                   controls goes to the slice twin of the station; the slice twin gives the
                   controls the station's band, the dial frequency its slice actually has,
                   why a choice was not taken, and whether the AudioEndpoint or the stream of
                   its slice audio is there and why not. It flows both ways. */
        }
        connection receiveShackTime connect [1] shackTime.receiveShackTimePort
            to [1..6] stations.receive.receiveShackTimePort {
            doc /* The shack time gives each station's receive the shack time and its clock
                   correction; receive asks it for a clock correction and tells it what it has found
                   of the timing of its band. Each station's come over its own end of the
                   connection, so the shack time knows the station they came from ('CL-043-01'). It
                   flows both ways. */
        }
        connection sliceTwinTime connect [1] shackTime.sliceTwinTimePort
            to [1..6] radioController.sliceTwins.sliceTwinTimePort {
            doc /* The shack time gives each slice twin the PC clock's time of day, by which the
                   slice twin times the samples of its slice audio. */
        }
        connection txBegin connect [1] shackTime.txBeginPort
            to [1..6] stations.transmit.txBeginPort {
            doc /* The shack time gives each station's transmit the shack time and its condition, by
                   which transmit finds its periods and the start of each transmission. */
        }
        connection stationMode connect [1] stations.slicePort
            to [1] radioController.sliceTwins.stationPort {
            doc /* A slice twin reads its station's letter, its OperatingMode, to find the dial
                   frequency of the station's band in the working frequencies of that mode, whether
                   Auto is on and whether its QSO is active; it gives the station its band. It
                   flows both ways. */
        }
        connection stationSettings connect [1] settings.settingsPort
            to [1..6] stations.settingsPort {
            doc /* The settings give each station the StationRecord they keep under its letter, the
                   retain switches and the contest selected for the shack; the station updates its
                   StationRecord at each change of a value the record keeps. Each station's request
                   comes over its own end of the connection, so the settings know the station it
                   came from ('CL-039-01'). It flows both ways. */
        }
        connection radioControllerSettings connect [1] settings.settingsPort
            to [1] radioController.settingsPort {
            doc /* The settings give the radio controller for its slice twins the working
                   frequencies, the split operation, the input AudioEndpoint and the
                   StationRecords, from which each slice twin takes its station's band at the
                   shack's start; for its transmitter twin the working frequencies, from which it
                   takes the bands that have an output power, the Tune memory setting, the kept
                   audio drives, Tune levels and output powers and the output AudioEndpoint; and for
                   the cat connection the radio named, the place where it last answered through CAT,
                   the slice count, the GUIClient named and the FlexRadio's addresses; the
                   transmitter twin asks the settings to keep its audio drives, Tune levels and
                   output powers, and the radio controller asks them to name the radio it found
                   while none is named, to keep the place where the radio through CAT answered, and
                   to lower the slice count when the operator answers no to its question. It flows
                   both ways. */
        }
        connection qsoSettings connect [1] settings.settingsPort
            to [1..6] stations.qso.settingsPort {
            doc /* The settings give every station's QSO the settings it needs: the callsign, the
                   grid locator, the operator's callsign, the QSO comment, Hold Tx, the Fox
                   verifier's address, and the operating strategies, the contests and the one
                   selected, by whose keys it gives up a station and ends a CQ. It flows one way:
                   the QSO sends the settings no request. */
        }
        connection rankingSettings connect [1] settings.settingsPort
            to [1..6] stations.ranking.settingsPort {
            doc /* The settings give every station's ranking the operating strategies, the contests,
                   the one selected with the moment of its selection, the MostWantedList, the
                   CountryFile, the wantedList, the shack's continent, its CQ words, its callsign,
                   its grid locator and the display settings (distanceInMiles); ranking reports
                   each worked exact entry of the wanted list. It flows both ways. */
        }
        connection autoSettings connect [1] settings.settingsPort
            to [0..6] stations.auto.settingsPort {
            doc /* The settings give every station's Auto the operating strategies, the contests
                   and the one selected, by which it works, and the shack's callsign and grid
                   locator. */
        }
        connection workedBefore connect [1] shackLog.workedBeforePort
            to [1..6] stations.ranking.workedBeforePort {
            doc /* The shack log gives every station's ranking its records, from which ranking finds
                   what is WorkedBefore. */
        }
        connection shackLogSettings connect [1] settings.settingsPort to [1] shackLog.settingsPort {
            doc /* The settings give the shack log the run's directory (runDirectory), the shack's
                   callsign, the contest selected with its rules and the moment of its selection,
                   the Cabrillo header, the UDPTargets, the TQSL path and the LoTWStationLocations.
                   */
        }
        connection logFiles connect [1] shackUI.logFilePort to [1] shackLog.logFilePort {
            doc /* The operator's Export Cabrillo in the ShackUI asks the shack log for the
                   Cabrillo file of a contest since its latest selection, his ADIF export for an
                   ADIF file of every record, and his log import gives it another log program's
                   ADIF file; the shack log gives the file, the result or its refusal, how its read
                   at the shack's start ended (logFileRead), the files of other callsigns it could
                   not use, the QSOs not logged (notLoggedQSOs), why the last upload of a callsign
                   log to LoTW failed, the callsign logs without a LoTWStationLocation and the QSOs
                   TQSL cannot sign (lotwNotSigned, lotwNotSignedQSOs). It flows both ways. */
        }
        connection settingsShackTime connect [1] shackTime.shackTimePort
            to [1] settings.shackTimePort {
            doc /* The shack time gives the settings the shack time, by which they date the
                   MostWantedList they take, each entry of the wanted list and the selection of a
                   contest. */
        }
        connection logRecords connect [1..6] stations.qso.completedQSOPort
            to [1] shackLog.completedQSOPort {
            doc /* A station's QSO hands the shack log its CompletedQSO at its completion, where
                   'CL-085-02' gives one, with its station's letter, and so is logged, and each
                   contest serial as it goes on the air; the shack log gives every QSO the contest
                   serial next and the station logged last. It flows both ways. */
        }
        connection autoJournal connect [0..6] stations.auto.journalPort to [1] autoJournalPort {
            doc /* Each station's Auto tells the shack each start it asks for and why, what becomes
                   of a station the operator chose, and why it waits, for the journal. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection qsoJournal connect [1..6] stations.qso.journalPort to [1] qsoJournalPort {
            doc /* Each station's QSO tells the shack how each QSO and each CQ ended, for the
                   journal. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection transmitJournal connect [1..6] stations.transmit.journalPort
            to [1] transmitJournalPort {
            doc /* Each station's transmit tells the shack the start and the end of each
                   transmission and each tune, and each message as it goes on the air, for the
                   journal. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection stationJournal connect [1..6] stations.journalPort to [1] stationJournalPort {
            doc /* Each station tells the shack each act given to its StationUI, with what came of
                   it, and each halt it gives, for the journal. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection audioJournal connect [1] radioController.transmitterTwin.journalPort
            to [1] audioJournalPort {
            doc /* The transmitter twin tells the shack each break in the sound of a transmission,
                   for the journal. */
            @BuildStatus { build = BuildProgress::planned; }
        }
        connection messagesHeard connect [1..6] stations.bandPicture.decodedMessagePort
            to [1] decodedMessagePort {
            doc /* Each station's band picture gives the shack each decoded message as it takes it,
                   for the journal. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection logAgain connect [1..6] stations.ui.controls.logAgainPort
            to [1] shackLog.logAgainPort {
            doc /* The operator's Log again in a station's controls asks the shack log to send its
                   last QSO to the external log again, and the shack log answers. The shack log
                   gives the controls each record kept (QSOKept) and the troubles of the UDPTargets.
                   It flows both ways. */
        }
        connection dxCall connect [1..6] stations.ui.bandActivity.dxCallPort
            to [1] shackLog.dxCallPort {
            doc /* A click in a station's Band Activity gives the clicked callsign to the
                   shack log as the station's DX call, with its letter, which the shack log passes
                   on to the external log. */
        }
        connection stationReports connect [1..6] stations.bandPicture.stationReportsPort
            to [1] shackLog.stationReportsPort {
            doc /* Each station's band picture gives the shack log each decoded message of the
                   station's periods once, with the station's letter and OperatingMode, a
                   DecodesCleared with the letter when the station's band changes, and the
                   station's status; the shack log passes them on to the external log. */
        }
        connection qsoShackTime connect [1] shackTime.shackTimePort
            to [1..6] stations.qso.shackTimePort {
            doc /* The shack time gives each station's QSO the shack time, for the Hound's limits,
                   the TU window and the times of its record. */
        }
        connection shackTimeUI connect [1] shackTime.timeConditionPort
            to [1] shackUI.timeConditionPort {
            doc /* The shack time gives the ShackUI the shack time and its condition, to be shown.
                   */
        }
        connection receiveSettings connect [1] settings.settingsPort
            to [1..6] stations.receive.settingsPort {
            doc /* The settings give each station's receive the callsign, Enable AP, the Decode
                   depth, the SuperFox tolerance and Flatten. */
        }
        connection bandPictureSettings connect [1] settings.settingsPort
            to [1..6] stations.bandPicture.settingsPort {
            doc /* The settings give each station's band picture the callsign, the grid locator, the
                   switches of PSK Reporter's spots and reception reports, the broker of the spots,
                   the shack's id and the radio. */
        }
        connection settingsUI connect [1] settings.settingsPort
            to [1..6] stations.ui.controls.settingsPort {
            doc /* The settings give each station's controls the settings its views need: the
                   display settings, the operating strategies, the contests of the file in use, in
                   its order, the one selected with its moment or why it ended, and the wantedList
                   with its revision. What goes back over it is exactly the choice of the shack's
                   contest (SelectContest), the waterfall's adjustments, Zero, Gain, Speed and its
                   height, each a SaveShack of its one display value, a view change, and an entry
                   of the wantedList put on or taken off (CreateEntry, DeleteEntry), as a row of
                   Band Activity asks it ('CL-037-05'). Of these only the CreateEntry and the
                   DeleteEntry carry a revision ('CL-005-07'), and the settings answer each that
                   they took, refused or failed it; the station's own
                   Tx power and propagation mode, the only values its drawer changes, go to the
                   station (strategySelection). It flows both ways. */
        }
        connection shackSettingsUI connect [1] settings.settingsPort
            to [1] shackUI.settingsPort {
            doc /* The settings give the ShackUI every setting of the shack, its revision, what
                   could not be used at the start, whether they wait for the operator's word to
                   write new settings and for which directory, the CountryFile's status and the
                   attribution of the MostWantedList; the operator's change there asks the
                   settings for it, a fetch and the writing of new settings among them, and the
                   settings answer that they took, refused or failed it. It flows both ways. */
        }
        connection shackLogShackTime connect [1] shackTime.shackTimePort
            to [1] shackLog.shackTimePort {
            doc /* The shack time gives the shack log the shack time, by which it dates an export
                   and the records an upload to LoTW marks sent. */
        }

        exhibit state life {
            doc /* A PortSignal in a state that has no transition for it changes nothing.
                   The end of the PC's session, a logoff or a shutdown of the PC, is a confirmed
                   closing in awaitingSettings, inService, ending and finishing; one that comes in
                   startup is taken as soon as startup is left. */
            @DiffersFromSource {
                what = "WSJT-X ends at once when its main window is closed "
                    + "(MainWindow::closeEvent); closing a BrowserPage ends nothing "
                    + "('CL-005-09'), and the operator's closing asks him to confirm first "
                    + "('CL-010-31'), since it shuts down every station (life).";
            }
            entry; then startup;
            state startup {
                doc /* The starting shack finds whether another shack holds the PC. While one does,
                       the starting shack waits, and ends once it has shown the operator the main
                       window of that shack or told him why not ('CL-005-22'). Once it holds the PC
                       itself,
                       it makes the dataDirectory ready ('CL-005-19'), then waits for
                       the shack log's read at its start ('CL-005-09'), and it and its stations take
                       up the state they kept ('CL-045-04'). */
            }
            state awaitingSettings {
                doc /* The start is not refused, and the settings wait for the operator's word to
                       write new settings, or he has named another directory for the next start
                       (settingsQuestion, 'CL-005-24'). The shack is not in service: no radio is
                       searched, nothing is set at a radio and nothing transmits ('CL-005-09'). */
            }
            state inService {
                doc /* The shack works with its stations: the radio controller finds the radio and
                       keeps the radio link and the shack's slices, each attached to the station of
                       its letter. */
            }
            state ending {
                doc /* The closing is confirmed, or the callsign has changed. The stations'
                       shutdown, the transmitter's halt and the radio controller's ShackEnds wait
                       for nothing. The shack waits until every station is in shutdown, so that what
                       a station hands over last is logged and kept. */
                entry action {
                    assign shackClosing := true;
                    send new ShutDownStation() to stations;
                    send new HaltTransmitter() via radioHaltPort;
                    send new ShackEnds() to radioController;
                }
                then stationsEnding;
                state stationsEnding;
                transition closeConfirmedInEnding first stationsEnding
                    accept ShackCloseAnswer via shackLifePort
                    do action { assign startsAgain := false; }
                    then stationsEnding;
            }
            state finishing {
                doc /* Every station is in shutdown, and the shack log has its ShackEnds. The shack
                       waits for the radio link closed, at most shackEndLimits::closeWaitMs, for
                       the settings to have kept all that was handed to them (saving), and for the
                       shack log to carry out all that was handed to it and end its upload to LoTW
                       (lotwUploadDone). */
            }
            state ended {
                doc /* The run is over. While startsAgain is true a new run follows, which begins in
                       startup with every part new. After a confirmed closing app windows close as
                       'CL-103-02' says before the program ends. */
            }

            transition started first startup
                accept when size(startRefusal) == 0 and size(shackLog.logFileRead) == 1
                    and shackLog.logFileRead != LogFileRead::readError
                    and settings.settingsQuestion == SettingsQuestion::none
                do action { assign shackInService := true; }
                then inService;
            transition startedWithoutSettings first startup
                accept when size(startRefusal) == 0 and size(shackLog.logFileRead) == 1
                    and shackLog.logFileRead != LogFileRead::readError
                    and settings.settingsQuestion != SettingsQuestion::none
                then awaitingSettings;
            transition settingsCreated first awaitingSettings
                accept when settings.settingsQuestion == SettingsQuestion::none
                do action { assign shackInService := true; }
                then inService;
            transition haltAskedAwaitingSettings first awaitingSettings
                accept EmergencyHaltRequest via haltRequestPort
                do action {
                    send new HaltTransmitter() via radioHaltPort;
                    send new EmergencyHalt(haltCause = HaltCause::operatorAsked)
                        via emergencyHaltPort;
                }
                then awaitingSettings;
            transition causeSeenAwaitingSettings first awaitingSettings
                accept seen : HaltCauseSeen via radioHaltPort
                do send new EmergencyHalt(haltCause = seen.haltCause) via emergencyHaltPort
                then awaitingSettings;
            transition closeConfirmedAwaitingSettings first awaitingSettings
                accept ShackCloseAnswer via shackLifePort
                then ending;
            transition startRefused first startup
                accept when size(startRefusal) == 1
                then ended;
            transition shackLogRefused first startup
                accept when size(startRefusal) == 0
                    and shackLog.logFileRead == LogFileRead::readError
                do action { assign startRefusal := ShackStartRefusal::shackLogUnusable; }
                then ended;
            transition haltAskedInStartup first startup
                accept EmergencyHaltRequest via haltRequestPort
                do action {
                    send new HaltTransmitter() via radioHaltPort;
                    send new EmergencyHalt(haltCause = HaltCause::operatorAsked)
                        via emergencyHaltPort;
                }
                then startup;
            transition causeSeenInStartup first startup
                accept seen : HaltCauseSeen via radioHaltPort
                do send new EmergencyHalt(haltCause = seen.haltCause) via emergencyHaltPort
                then startup;
            transition haltAsked first inService
                accept EmergencyHaltRequest via haltRequestPort
                do action {
                    send new HaltTransmitter() via radioHaltPort;
                    send new EmergencyHalt(haltCause = HaltCause::operatorAsked)
                        via emergencyHaltPort;
                }
                then inService;
            transition causeSeen first inService
                accept seen : HaltCauseSeen via radioHaltPort
                do send new EmergencyHalt(haltCause = seen.haltCause) via emergencyHaltPort
                then inService;
            transition closeConfirmed first inService
                accept ShackCloseAnswer via shackLifePort
                then ending;
            transition callsignChanged first inService
                accept when settings.callsign != callsignAtStart
                do action { assign startsAgain := true; }
                then ending;
            transition closeConfirmedInFinishing first finishing
                accept ShackCloseAnswer via shackLifePort
                do action { assign startsAgain := false; }
                then finishing;
            transition stationsShutDown first ending
                accept when stations->forAll { in station : OwnStation; station.inShutdown }
                do send new ShackEnds() to shackLog
                then finishing;
            transition shackEnded first finishing
                accept when (radioController.linkClosed or closeWaitOver)
                    and not settings.saving and shackLog.lotwUploadDone
                do action { assign shackInService := false; }
                then ended;
        }
    }

    item def ShutDownStation {
        doc /* The shack's order to every station to shut down, given when the shack closes: its
               transmission and its Tune end at once and its QSO in progress ends as by a HaltQSO
               ('CL-011-04'); each stays in shutdown until the shack ends, and the ShackUI shows
               the closing ('CL-010-31'). */
    }

    item def ShackEnds {
        doc /* The shack's order to a part of it to end, given when the shack closes: the radio
               controller releases the transmitter, closes the shack's slices and the radio link;
               the shack log, once every station is in shutdown, carries out all that was handed to
               it and then uploads its records not yet sent to LoTW. */
    }

    attribute def ShackEndLimits {
        doc /* How long the shack waits at its end for the radio link closed, of the time that
               has passed. */
        attribute closeWaitMs : Integer = 2000;
    }

    enum def ShackStartRefusal {
        doc /* Why a start of the shack ended. */
        enum otherShack {
            doc /* Another shack holds the PC: the program started second ends once it has shown the
                   operator the main window of that other shack, or told him why not ('CL-005-22').
                   */
        }
        enum dataDirectoryNotReady {
            doc /* The dataDirectory could not be created ('CL-005-19'). */
        }
        enum shackLogUnusable {
            doc /* The shack log's read of its files at the start ended with readError
                   ('CL-010-23', 'CL-010-38'). */
        }
        enum listenerRefused {
            doc /* The operator link cannot listen ('CL-003-07'). */
        }
    }

    port def EmergencyHaltPort {
        doc /* Written from the shack's side: the emergency halt goes out. Each station uses the
               conjugate. */
        out item haltGiven : EmergencyHalt {
            doc /* The emergency halt the shack gives. */
        }
    }

    item def EmergencyHalt {
        attribute haltCause : HaltCause;
    }

    port def StationJournalPort {
        doc /* Written from the station's side: each act given to its StationUI, with what came of
               it, and each halt of the station go out, for the journal ('CL-081-02'). The shack
               uses the conjugate. */
        @BuildStatus { build = BuildProgress::built; }
        out item actDone : ActDone;
        out item stationHalted : StationHalted;
    }

    item def ActDone {
        doc /* An act of the operator or an agent, and what came of it. */
        @BuildStatus { build = BuildProgress::built; }
        ref item act {
            doc /* The act as it came in at UIPort::act. */
        }
        attribute outcome : ActOutcome;
        attribute refusalReason[0..1] {
            doc /* The owner's reason, as its answer gives it; present with refused alone. */
        }
    }

    enum def ActOutcome {
        doc /* What came of an act given to a StationUI. */
        @BuildStatus { build = BuildProgress::built; }
        enum taken;
        enum refused {
            doc /* Also of a message that the station has not ('CL-003-08'). */
        }
        enum heldBack {
            doc /* Auto is on ('CL-039-35'). */
        }
        enum droppedAtHalt {
            doc /* An act that starts something, dropped at an emergency halt ('CL-008-20') or
                   because the station is in shutdown. */
        }
    }

    item def StationHalted {
        doc /* The station has halted its QSO and its transmit, and which halt it was. */
        @BuildStatus { build = BuildProgress::built; }
        attribute stationHalt : StationHalt;
        attribute haltCause : HaltCause[0..1] {
            doc /* Present with emergencyHalt alone. */
        }
    }

    enum def StationHalt {
        doc /* The halts a station gives ('CL-009-16', 'CL-011-04'). */
        @BuildStatus { build = BuildProgress::built; }
        enum emergencyHalt;
        enum sliceGone;
        enum shutdown;
    }

    part def ShackEnvironment {
        doc /* The shack and the outside things it is connected to. */
        part shack : Shack;
        part operator : Operator[0..1];
        part agent : ShackAgent[0..1];
        assert constraint operatorOrAgent {
            doc /* How the shack is used; the shack does not check it ('CL-012-02'). */
            size(operator) + size(agent) == 1
        }
        part pcClock : PCClock;
        part pcAudio : PCAudio;
        part radio : Radio;
        part pskReporter : PSKReporter;
        part externalLog : ExternalLog[0..1];
        part clubLog : ClubLog;
        part foxVerifier : FoxVerifier;
        part lotw : LoTW;
        part countryFiles : CountryFiles;
        connection operatorShack : OperatorLink connect [0..1] operator.uiPort
            to [1] shack.shackUI.uiPort {
            doc /* The operator works the shack's own acts through the ShackUI: the slice count,
                   the shack's settings, the transmitter, the emergency halt and the closing. It
                   flows both ways. */
        }
        connection operatorStations : OperatorLink connect [0..1] operator.uiPort
            to [*] shack.stations.ui.uiPort {
            doc /* The operator works each station through its StationUI. It flows both ways. */
        }
        connection agentShack : AgentLink connect [0..1] agent.uiPort
            to [1] shack.shackUI.uiPort {
            doc /* The agent works the shack's own acts through the ShackUI as the operator does,
                   with the same requests to the same owners and the same refusals, carried by MCP.
                   It flows both ways. */
        }
        connection agentStations : AgentLink connect [0..1] agent.uiPort
            to [*] shack.stations.ui.uiPort {
            doc /* The agent works each station through its StationUI as the operator does, with
                   the same requests to the same owners and the same refusals, carried by MCP. It
                   flows both ways. */
        }
        connection pcTime : PCTimeLink connect [1] pcClock.pcTimePort
            to [1] shack.shackTime.pcTimePort {
            doc /* The PC clock gives the shack time its time of day, read through the
                   OperatingSystem. */
        }
        connection pcAudioEndpoints : PCAudioLink connect [1] pcAudio.pcAudioPort
            to [1] shack.settings.pcAudioPort {
            doc /* The PC's audio gives the shack's settings its active AudioEndpoints, on their
                   read, carried by the OperatingSystem. It flows both ways. */
        }
        connection receiveAudio : SliceAudioLink connect [1] radio.slices.audioPacketPort
            to [1] shack.radioController.sliceTwins.audioPacketPort {
            doc /* Each slice of the radio gives its slice twin the audio it receives, carried by a
                   SoundDevice for a radio through CAT and by DAX for a FlexRadio. */
        }
        connection transmitAudio : TransmitterAudioLink
            connect [1] shack.radioController.transmitterTwin.audioFramePort
            to [1] radio.transmitter.audioFramePort {
            doc /* The transmitter twin gives the radio's transmitter the audio to transmit, carried
                   by a SoundDevice for a radio through CAT. */
        }
        connection cat : CatLink connect [1] shack.radioController.catPort to [1] radio.catPort {
            doc /* The one control link between the radio controller and the radio: what the
                   twins set, the slices opened and closed, the key and its release go to the
                   radio; what the radio is, can do and has comes back. It is carried by CAT, or
                   for a FlexRadio by the FlexRadioAPI. It flows both ways. */
        }
        assert constraint oneRadioWay {
            (cat istype FlexRadioAPI) == (receiveAudio istype DAX)
        }
        connection receptionReports : ReceptionReportLink
            connect [*] shack.stations.bandPicture.receptionReportPort
            to [1] pskReporter.receptionReportPort {
            doc /* Each station's band picture reports to PSK Reporter the other stations the
                   station hears, carried by UDP. */
        }
        connection pskSpots : PSKSpotLink connect [1] pskReporter.pskSpotsPort
            to [*] shack.stations.bandPicture.pskSpotsPort {
            doc /* PSK Reporter gives each station's band picture the spots it asks for: who
                   receives whom, carried by MQTT. It flows both ways. */
        }
        connection externalLogMessages : ExternalLogLink connect [1] shack.shackLog.externalLogPort
            to [0..1] externalLog.externalLogPort {
            doc /* The shack log gives the external log, for each station as one instance of the
                   WSJT-X UDP protocol, each QSO it keeps of the station's completed QSOs, its last
                   one again at Log again, its status with the DX call the operator clicks, and its
                   decoded messages and their clearing at a change of its band, carried by UDP to
                   each UDPTarget; the header schema of what arrives from the external log comes
                   back. It flows both ways. */
        }
        connection foxVerification : FoxVerificationLink
            connect [*] shack.stations.qso.foxVerificationPort
            to [1] foxVerifier.foxVerificationPort {
            doc /* A station's QSO asks the Fox verifier whether a Fox's code is genuine, and takes
                   its answer, carried by HTTP. It flows both ways. */
        }
        connection mostWantedList : MostWantedListLink connect [1] clubLog.mostWantedListPort
            to [1] shack.settings.mostWantedListPort {
            doc /* Club Log gives the shack's settings the MostWantedList, on their query, carried
                   by HTTP. It flows both ways. */
        }
        connection countryFile : CountryFileLink connect [1] countryFiles.countryFilePort
            to [1] shack.settings.countryFilePort {
            doc /* country-files.com gives the shack's settings the newest CountryFile, on their
                   query, carried by HTTP. It flows both ways. */
        }
        connection lotwUpload : LoTWUploadLink connect [1] shack.shackLog.lotwUploadPort
            to [1] lotw.lotwUploadPort {
            doc /* At the shack's end the shack log uploads the records not yet sent to LoTW, each
                   callsign log by itself and in parts, carried by TQSL. */
        }
    }

    connection def OperatorLink :> HTTP {
        @ImplementedIn {
            module = "crates/shack/src/operator_link.rs; crates/shack/src/operator_link/accept.rs; "
                + "crates/shack/src/operator_link/answers.rs; "
                + "crates/shack/src/operator_link/connection.rs; "
                + "crates/shack/src/operator_link/http.rs; "
                + "crates/shack/src/operator_link/listener.rs; "
                + "crates/shack/src/operator_link/page_feed.rs; "
                + "crates/shack/src/operator_link/page_files.rs; "
                + "crates/shack/src/operator_link/page_socket.rs; "
                + "crates/shack/src/operator_link/requests.rs; "
                + "crates/shack/src/operator_link/websocket.rs; "
                + "crates/shack/src/operator_link/wire.rs; "
                + "crates/shack/src/socket.rs; crates/shack/src/socket/section.rs; "
                + "crates/shack/src/log_import.rs; crates/shack/src/log_import/base64.rs";
        }
        doc /* The operator link: every flow between the operator and the ShackUI and each
               StationUI, carried by HTTP between the shack and each BrowserPage: the operator's
               acts as requests and their answers, the BrowserPage's own files, and one socket for
               each BrowserPage over which the values it is given are pushed, with every change
               of them, and the events ('CL-003-08'). */
        end operator : ~UIPort :>> farSide;
        end ui : UIPort :>> shackSide;
        attribute linkLimits : LinkLimits;
        attribute statusRule : StatusRule;
        attribute answerHeaders : AnswerHeaders;
        attribute socketProtocol : SocketProtocol;
        attribute clientBuild : ClientBuild;
        attribute sourceCommit : SourceCommit;
        attribute uploadLimits : UploadLimits;
    }

    connection def AgentLink :> MCP {
        @ImplementedIn {
            module = "crates/shack/src/agent_link.rs; crates/shack/src/agent_link/tools.rs";
        }
        doc /* The agent link: every flow between the agent and the ShackUI and each StationUI,
               carried by MCP at its endpoint on the operator link's listener: the operator's acts
               as the agent's tool calls and their answers, and the values the UIs show as the
               agent reads them. */
        end agent : ~UIPort :>> farSide;
        end ui : UIPort :>> shackSide;
        attribute mcpEndpoint : MCPEndpoint;
        attribute protocolVersions : ProtocolVersions;
        attribute toolCatalog : ToolCatalog;
        attribute statusRule : StatusRule;
        attribute answerHeaders : AnswerHeaders;
    }

    attribute def MCPEndpoint {
        doc /* The endpoint of the agent link on the operator link's listener: its path, the
               largest body it takes, the name it gives itself in its answers, and the caching
               hints of its answers to server/discover and tools/list. */
        attribute path : String = "/mcp";
        attribute bodyBytesMax : Integer = 65536;
        attribute serverName : String = "wsjt-rust" {
            doc /* The program name. */
        }
        attribute ttlMs : Integer = 0;
        attribute cacheScope : String = "private";
    }

    attribute def ProtocolVersions {
        doc /* The versions of the Model Context Protocol the agent link speaks, in their order:
               the modern one, then the handshake ones, which open by the initialize handshake. */
        attribute modern : String = "2026-07-28";
        attribute handshake : String[2] ordered = ("2025-11-25", "2025-06-18");
    }

    attribute def MCPRequestFields {
        doc /* What the agent link reads of a request at its endpoint, each absent where the
               request has none. */
        attribute rpcMethod : String[0..1] {
            doc /* The JSON-RPC method of the body. */
        }
        attribute rpcName : String[0..1] {
            doc /* The name of the tool a tools/call names. */
        }
        attribute metaVersionGiven : Boolean {
            doc /* The params of the body carry _meta with the key of the protocol version, as
                   the modern version names it. */
        }
        attribute metaCapabilitiesGiven : Boolean {
            doc /* The _meta of the params carries the client's capabilities, under the key the
                   modern version names. */
        }
        attribute metaVersion : String[0..1] {
            doc /* The protocol version under that key, where it is a string. */
        }
        attribute protocolVersionHeader : String[0..1] {
            doc /* The value of MCP-Protocol-Version. */
        }
        attribute methodHeader : String[0..1] {
            doc /* The value of the header that names the method, as the modern version names
                   it. */
        }
        attribute nameHeader : String[0..1] {
            doc /* The value of the header that names the tool, as the modern version names it. */
        }
    }

    attribute def ToolCatalog {
        doc /* The names of the agent link's tools and of their arguments ('CL-012-02'). */
        attribute readTool : String = "wsjt_rust_read";
        attribute shackTool : String = "wsjt_rust_shack";
        attribute stationTool : String = "wsjt_rust_station";
        attribute viewArgument : String = "view";
        attribute stationArgument : String = "station";
        attribute requestArgument : String = "request";
        attribute bodyArgument : String = "body";
    }

    attribute def ToolResult {
        doc /* The result of a tools/call: v, the constant 1; the tool's name; the HTTP status the
               operator link gives the same answer (StatusRule); and the answer, the value read or
               the refusal, as any JSON value. */
        attribute v : Integer = 1;
        attribute tool : String;
        attribute status : Integer;
        attribute result;
    }

    attribute def AnswerHeaders {
        doc /* The headers every answer of the operator link carries. */
        attribute cacheControl : String = "no-store";
        attribute contentTypeOptions : String = "nosniff";
        attribute contentSecurityPolicy : String = "default-src 'self'; connect-src 'self'; script-src 'self'; style-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";
    }

    attribute def LinkLimits {
        doc /* The limits of the operator link. */
        attribute controlBytes : Integer = 1024;
        attribute settingsBytes : Integer = 32768;
        attribute uploadChunkBytes : Integer = 16384;
        attribute uploadBytesMax : Integer = 67108864;
        attribute maxCount : Integer = 8388608 * 1073741824 - 1 {
            doc /* The largest integer a JSON number carries exactly, 2 to the power 53 less 1. */
        }
    }

    attribute def StatusRule {
        doc /* The HTTP status of a refusal by its code: 400 for invalidRequest,
               unsupportedVersion, outOfRange and every code beginning with invalid; 403 for
               forbiddenOrigin; 404 for notFound; 413 for
               requestTooLarge; 415 for unsupportedMediaType; 503 for storageUnavailable; 409
               for every other code. */
        @FollowsSource { reference = "RFC 9110 section 15"; }
    }

    attribute def ClientBuild {
        doc /* hexDigits lower-case hexadecimal digits of a SHA-256 over the BrowserPage and its
               files as built into the program. */
        @FollowsSource { reference = "FIPS 180-4"; }
        attribute hexDigits : Integer = 16;
    }

    attribute def SourceCommit {
        doc /* The 40 lower-case hexadecimal digits of the commit the program was built from
               (WSJT_RUST_SOURCE_COMMIT), or unknown when the build had none or one of another
               form. */
    }

    attribute def SocketProtocol {
        doc /* The socket of a BrowserPage: the GET of /ws with the shack's origin and the
               subprotocol wsjt-rust.v1; text messages of one JSON object each, at most
               LinkLimits::controlBytes from the BrowserPage; a binary message closes it with
               1003. At the socket's opening the shack sends station.status with the program's
               version and build, then what 'CL-003-08' gives at the opening, and last that the
               opening is whole. The BrowserPage sends {v, type, id, station}: spectrum.off,
               spectrum.thin and spectrum.detail, each for the station of that letter and answered
               by spectrum.subscription. It sends {v, type, id} for a tab of Settings:
               settings.<section>, the section of ShackSettingsSection in snake case, opens that
               tab in place of the one before, and settings.off closes it; at the socket's opening
               no tab is open. The shack answers each with settings.subscription: the id and the
               section, with every value of the tab whole, or the id and the section off. The shack
               sends heartbeat and a ping every heartbeatMs, each waiting for the end of a message
               that is going out, and closes at the next heartbeat a socket that answered no ping
               for silentMs, the time a message was going out not counted. A socket has a detail
               for each station, off at first, and what follows of a station goes by that
               station's. It gets each change within eventDelayMs, but while a message is going out
               only after its end; a value that changes faster goes at most once per eventDelayMs
               with its latest; a change of the Tune's seconds left alone goes at most once per
               countdownThinMs at thin and off; a station.tick goes once per tickDetailMs at detail
               and tickThinMs at thin and off; a station's rows go not at all at off, at most once
               per thinRowMs at thin and each detailed row at detail, waiting for a slow socket up
               to detailRecentRows. A station.tick carries the shack time (currentTimeMs) and the
               periodGonePct of each station whose detail has it due and that transmit has given
               it; a station whose periodGonePct has never been given is left out, so its period
               bar shows not known ('CL-010-16'). */
        @FollowsSource { reference = "RFC 6455; RFC 4648 section 4"; }
        attribute socketsMax : Integer = 16;
        attribute outputMs : Integer = 2000;
        attribute heartbeatMs : Integer = 5000;
        attribute silentMs : Integer = 15000;
        attribute eventDelayMs : Integer = 1000;
        attribute countdownThinMs : Integer = 5000;
        attribute tickDetailMs : Integer = 1000;
        attribute tickThinMs : Integer = 5000;
        attribute thinRowMs : Integer = 2000;
        attribute detailRecentRows : Integer = 25;
    }

    attribute def UploadLimits {
        doc /* How long an upload in uploading keeps another from being reserved. */
        attribute idleSeconds : Integer = 60;
    }

    attribute def AppWindowLimits {
        doc /* How long the shack waits for its windows on its PC ('CL-103-02'), of the time that
               has passed. */
        attribute returnMs : Integer = 12000 {
            doc /* From the beginning of the listening: a main window left by an earlier run
                   connects within it. */
        }
        attribute opensMs : Integer = 10000 {
            doc /* From the moment a main window is asked for: it counts as standing so long. */
        }
        attribute closesMs : Integer = 2000 {
            doc /* From the moment the shack begins to close app windows, at its end or those left
                   at its start. */
        }
    }

    part def OwnStation {
        @ImplementedIn {
            module = "crates/shack/src/station.rs; crates/shack/src/program/station.rs; "
                + "crates/shack/src/program/station/ends.rs";
        }
        attribute letter : String {
            doc /* The station's letter, A to F: the letter of the slice that attaches to it. */
        }
        attribute operatingMode : OperatingMode {
            doc /* The station's OperatingMode: at the shack's start the one its StationRecord
                   keeps, else ft8 ('CL-045-01'). The station owns it. */
        }
        attribute record : StationRecord {
            doc /* The station's state as the settings keep it under its letter from one run to
                   the next; the station sends it at each change of a value it holds, and it is no
                   copy ('CL-045-01'). */
        }
        bind record.stationLetter = letter;
        bind record.band = band;
        bind record.operatingMode = operatingMode;
        bind record.selectedStrategyName = selectedStrategy.name;
        bind record.specialActivity = specialActivity;
        bind record.qsoExchange = qsoExchange;
        bind record.rxOffset = receive.rxOffset;
        bind record.txOffset = transmit.txOffset;
        bind record.txPower = txPower;
        bind record.propagationMode = propagationMode;
        port operatingModePort : OperatingModePort;
        port slicePort : SlicePort;
        port settingsPort : ~SettingsPort;
        bind operatingModePort.operatingMode = operatingMode;
        bind slicePort.letter = letter;
        bind slicePort.operatingMode = operatingMode;
        bind receive.operatingMode = operatingMode;
        bind transmit.operatingMode = operatingMode;
        bind qso.operatingMode = operatingMode;
        attribute selectedStrategy : OperatingStrategy {
            doc /* The station's operating strategy ('CL-063-03'), in force while no contest is
                   selected for the shack (settingsPort.selectedContest). The station owns it;
                   ranking, the QSO and Auto are bound to it. */
        }
        attribute operatingStrategies : OperatingStrategy[*] ordered;
        port strategySelectionPort : StrategySelectionPort;
        bind strategySelectionPort.selectedStrategy = selectedStrategy;
        bind ranking.selectedStrategy = selectedStrategy;
        bind auto.selectedStrategy = selectedStrategy;
        bind qso.selectedStrategy = selectedStrategy;
        attribute band : String[0..1] {
            doc /* The band its slice twin gives ('CL-008-11'); absent while there is none. The
                   slice twin owns it; ranking is bound to it. */
        }
        bind band = slicePort.band;
        bind ranking.band = band;
        bind ranking.operatingMode = operatingMode;
        bind auto.operatingMode = operatingMode;
        bind ranking.otherCallsign = qso.aPrioriContext.otherCallsign;
        bind ranking.keptCallsigns = qso.keptCallsigns;
        bind ui.controls.retryPauses = ranking.retryPauses;
        attribute autoOn : Boolean default false {
            doc /* Auto is on at the station, false at its start and not kept ('CL-045-04'). The
                   station owns it. */
        }
        attribute offReason : OffReason[0..1] {
            doc /* Why Auto last went off; absent before the first off and while Auto is on. The
                   station owns it. */
        }
        port autoPort : AutoPort;
        bind autoPort.autoOn = autoOn;
        bind autoPort.offReason = offReason;
        bind slicePort.autoOn = autoOn;
        bind slicePort.qsoActive = qso.aPrioriContext.qsoActive;
        bind transmit.autoOn = autoOn;
        bind transmit.qsoActive = qso.aPrioriContext.qsoActive;
        bind receive.autoOn = autoOn;
        bind ranking.autoOn = autoOn;
        assert constraint autoWhileOn { autoOn == (size(auto) == 1) }
        attribute ownParity : PeriodParity;
        attribute lastTransmissionStartMs : Integer[0..1] {
            doc /* The shack time at the start of the station's last transmission; absent before the
                   first. The station owns it; the QSO is bound to it and sets it; receive is bound
                   to it. */
        }
        attribute previousRr73Ms : Integer[0..1] {
            doc /* The shack time of the last RR73 of the QSO's other station to the shack's
                   callsign, counted or in the received message of the CallStation that started
                   the QSO ('CL-010-12'); absent before the first. The station owns it, so that
                   the next QSO reads it; the QSO is bound to it and sets it. */
        }
        attribute foxVerifiedMinuteMs : Integer[0..1] {
            doc /* The start of the UTC minute of the shack time in which the Fox verifier last said
                   verified; absent before and when the Hound ends. The station owns it; the QSO is
                   bound to it and sets it. */
        }
        bind qso.ownParity = ownParity;
        bind qso.lastTransmissionStartMs = lastTransmissionStartMs;
        bind qso.previousRr73Ms = previousRr73Ms;
        bind qso.foxVerifiedMinuteMs = foxVerifiedMinuteMs;
        bind receive.ownParity = ownParity;
        bind receive.lastTransmissionStartMs = lastTransmissionStartMs;
        bind auto.ownParity = ownParity;
        attribute specialActivity : Activity default Activity::none;
        attribute qsoExchange : String[0..1];
        bind strategySelectionPort.specialActivity = specialActivity;
        bind strategySelectionPort.qsoExchange = qsoExchange;
        bind qso.qsoExchange = qsoExchange;
        bind auto.qsoExchange = qsoExchange;
        attribute txPower : String[0..1] {
            doc /* The station's Tx power in watts, which its QSOs are logged with: a positive
                   decimal of at most 16 characters; absent until the operator sets it, and at the
                   station's start the one its StationRecord keeps while retainTxPower is on. The
                   station owns it and takes his SetLogFields at once, unless 'CL-039-35' refuses
                   it; the QSO is bound to it. */
        }
        attribute propagationMode : String[0..1] {
            doc /* The station's propagation mode, which its QSOs are logged with: a value of the
                   ADIF enumeration Propagation Mode, in capitals; absent until the operator sets
                   it, and at the station's start the one its StationRecord keeps while
                   retainPropagationMode is on. The station owns it; the QSO is bound to it. */
        }
        bind strategySelectionPort.txPower = txPower;
        bind strategySelectionPort.propagationMode = propagationMode;
        bind qso.txPower = txPower;
        bind qso.propagationMode = propagationMode;
        bind qso.stationLetter = letter;
        bind ui.controls.stationLetter = letter;
        attribute activityInForce : Activity;
        assert constraint activityGiven {
            activityInForce == (if size(settingsPort.selectedContest) == 1
                ? (if operatingMode == OperatingMode::ft4
                    and settingsPort.selectedContest.contestSpecialActivity == Activity::hound
                    ? Activity::none else settingsPort.selectedContest.contestSpecialActivity)
                else if operatingMode == OperatingMode::ft4 and specialActivity == Activity::hound
                ? Activity::none else specialActivity)
        }
        bind qso.activityInForce = activityInForce;
        bind receive.activityInForce = activityInForce;
        bind auto.activityInForce = activityInForce;
        bind ranking.activityInForce = activityInForce;
        attribute transmitAllowed : Boolean;
        bind receive.transmitAllowed = transmitAllowed;
        bind transmit.transmitAllowed = transmitAllowed;
        attribute inShutdown : Boolean default false {
            doc /* The station's life is in shutdown, its QSO in progress and its
                   transmission ended. The station owns it; the shack reads it at its end. */
        }
        port emergencyHaltPort : ~EmergencyHaltPort;
        port journalPort : StationJournalPort {
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute emergencyHaltCause : HaltCause[0..1] {
            doc /* The cause of the station's last emergency halt; absent before the first and from
                   when its life is transmit again. The station owns it; its controls are bound to
                   it and show it. */
        }
        bind ui.controls.emergencyHaltCause = emergencyHaltCause;
        bind auto.pskSpotsInUse = bandPicture.pskSpotsInUse;
        bind auto.heardBy = bandPicture.heardBy;
        bind auto.sendingPSKSpots = bandPicture.sendingPSKSpots;
        bind qso.pskSpotsInUse = bandPicture.pskSpotsInUse;
        bind qso.heardBy = bandPicture.heardBy;
        bind qso.sendingPSKSpots = bandPicture.sendingPSKSpots;
        bind qso.receiveReady = receive.receiveReady;
        bind bandPicture.band = band;
        bind bandPicture.operatingMode = operatingMode;
        bind bandPicture.stationLetter = letter;
        bind bandPicture.otherCallsign = qso.aPrioriContext.otherCallsign;
        bind bandPicture.dialFrequency = receive.sliceAudioPort.actualDialFrequency;
        bind bandPicture.sliceLive = receive.sliceAudioPort.sliceLive;
        bind bandPicture.currentTimeMs = receive.receiveShackTimePort.currentTimeMs;
        bind bandPicture.stationStatus.otherGrid = qso.aPrioriContext.otherGrid;
        bind bandPicture.stationStatus.reportSent = qso.qsoExchangeSent;
        bind bandPicture.stationStatus.autoOn = autoOn;
        bind bandPicture.stationStatus.onAir = transmit.onAir;
        bind bandPicture.stationStatus.decoding = receive.decoderRunInWork;
        bind bandPicture.stationStatus.rxOffset = receive.rxOffset;
        bind bandPicture.stationStatus.txOffset = transmit.txOffset;
        bind bandPicture.stationStatus.activityInForce = activityInForce;
        bind bandPicture.stationStatus.messageToSend = qso.messageToSend;
        bind ui.bandActivity.stationLetter = letter;
        bind ui.controls.sliceLive = receive.sliceAudioPort.sliceLive;
        attribute transmitCondition : TransmitCondition {
            doc /* Whether the station may transmit and why not. The station owns it; its controls
                   are bound to it. */
        }
        assert constraint transmitConditionGiven {
            transmitCondition == (if transmitAllowed
                ? (if autoOn ? TransmitCondition::onAuto else TransmitCondition::on)
                else if size(emergencyHaltCause) == 1 ? TransmitCondition::halted
                else if not receive.sliceAudioPort.sliceLive ? TransmitCondition::sliceNotLive
                else TransmitCondition::off)
        }
        bind ui.controls.transmitCondition = transmitCondition;
        bind ui.controls.onAir = transmit.onAir;
        bind ui.controls.houndVerified = qso.houndVerified;
        bind ui.bandActivity.operatingMode = operatingMode;
        bind ui.bandActivity.band = band;
        bind ui.bandActivity.activityInForce = activityInForce;
        bind ui.bandActivity.autoOn = autoOn;
        bind ui.bandActivity.foxVerificationResult = qso.foxVerificationResult;
        bind ui.bandActivity.heardByReceivers = bandPicture.heardByReceivers;
        bind ui.rxFrequency.autoOn = autoOn;
        bind ui.waterfall.operatingMode = operatingMode;
        bind ui.waterfall.band = band;
        bind ui.waterfall.autoOn = autoOn;
        bind receive.txOffset = transmit.txOffset;
        bind receive.onAir = transmit.onAir;
        bind receive.latestStartPct = transmit.latestStartPct;
        part receive : Receive;
        part bandPicture : BandPicture;
        part qso : QSO {
            doc /* The station's QSO part, there from the station's start on. A QSO begins with the
                   start that calls another station or with a CQ ('CL-111-02'). */
        }
        part transmit : Transmit;
        part auto : Auto[0..1];
        part ranking : Ranking;
        part manualSelector : ManualSelector;
        part ui : StationUI;
        connection decodedMessages connect [1] receive.decodingPort
            to [1] bandPicture.decodingPort {
            doc /* Receive writes into the band picture each decoded message, each PeriodDecoded and
                   each new source, and tells it whether receive is ready. */
        }
        connection qsoBandPicture connect [1] bandPicture.decodedMessagePort
            to [1] qso.decodedMessagePort {
            doc /* The band picture gives the QSO each decoded message as it takes it, from which
                   the QSO counts its other station's messages, and the end of each period's
                   decoding. */
        }
        connection uiBandPicture connect [1] bandPicture.rxFrequencyPort
            to [1] ui.rxFrequency.rxFrequencyPort {
            doc /* The band picture gives Rx Frequency each decoded message receive marks for it,
                   each new source, who hears the station, whether the QSO's other station hears it,
                   the state of PSK Reporter's feed and whether a reception report was lost. */
        }
        connection freeSlots connect [1] receive.freeSlotsPort to [0..1] auto.freeSlotsPort {
            doc /* Receive gives Auto the free slots it finds and whether it is ready. */
        }
        connection autoTxOffset connect [0..1] auto.txOffsetPort to [1] transmit.autoTxOffsetPort {
            doc /* Transmit gives Auto the Tx offset; Auto asks transmit for a new one among the
                   free slots. It flows both ways. */
        }
        connection qsoReceive connect [1] qso.qsoReceivePort to [1] receive.qsoReceivePort {
            doc /* The QSO asks receive to move the Rx offset to the station it calls, and gives
                   receive's decoder its a-priori context; receive gives the QSO the Rx offset,
                   whether the slice is live, the dial frequency it actually has and the free slots.
                   It flows both ways. */
        }
        connection hashedCallsigns connect [1] receive.hashedCallsignsPort
            to [1] transmit.hashedCallsignsPort {
            doc /* Receive gives transmit the table of hashed callsigns, which transmit's packer
                   checks against, and whether the slice is live; transmit gives receive each text
                   it packs, which the table learns from. It flows both ways. */
        }
        connection strategySelection connect [1] ui.controls.strategySelectionPort
            to [1] strategySelectionPort {
            doc /* The station gives its controls its operating strategy, its special activity, its
                   QSO exchange, its Tx power and its propagation mode; the operator's choice there
                   asks the station for another, and the station says what runs when it refuses one.
                   It flows both ways. */
        }
        connection manualChoice connect [1] ui.bandActivity.manualChoicePort
            to [1] manualSelector.manualChoicePort {
            doc /* The operator's double-click on a RankedMessage in Band Activity while Auto is off
                   asks the manual selector to call its station; the manual selector gives back the
                   QSO's StartRefused to a choice that begins nothing. It flows both ways. */
        }
        connection autoChoice connect [1] ui.bandActivity.autoChoicePort
            to [0..1] auto.bandActivityChoicePort {
            doc /* The operator's double-click on a RankedMessage in Band Activity while Auto is on
                   asks Auto to call its station next; Auto gives back a StartRefused to a choice
                   refused at once ('CL-039-37'). It flows both ways. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection manualCQ connect [1] ui.controls.manualCQPort
            to [1] manualSelector.manualCQPort {
            doc /* The operator's CQ in the controls asks the manual selector to call CQ; the
                   manual selector gives back the QSO's StartRefused to a CQ that begins nothing. It
                   flows both ways. */
        }
        connection rxFrequencyChoice connect [1] ui.rxFrequency.manualChoicePort
            to [1] manualSelector.rxFrequencyChoicePort {
            doc /* The operator's double-click on a message in Rx Frequency while Auto is off asks
                   the manual selector to call its station; the manual selector gives back the QSO's
                   StartRefused to a choice that begins nothing. It flows both ways. */
        }
        connection rxFrequencyAutoChoice connect [1] ui.rxFrequency.autoChoicePort
            to [0..1] auto.rxFrequencyChoicePort {
            doc /* As autoChoice, for a double-click on a message in Rx Frequency. It flows both
                   ways. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection rxFrequencyRanking connect [1] ranking.rxFrequencyRankingPort
            to [1] ui.rxFrequency.rankingPort {
            doc /* Ranking gives Rx Frequency each RankedMessage, whose highlight and grey it shows
                   and whose station a double-click there calls. */
        }
        connection ownTransmissions connect [1] transmit.sentMessagePort
            to [1] ui.rxFrequency.sentMessagePort {
            doc /* Transmit gives Rx Frequency each message of the station as it goes on the air.
                   */
        }
        connection rankingUI connect [1] ranking.rankingPort to [1] ui.bandActivity.rankingPort {
            doc /* Ranking gives Band Activity each RankedMessage, the RankedList of each period,
                   the ignore list, the station's continent and the alert history; Band Activity
                   gives ranking the changes of the ignore list and the clearing of the alerts, and
                   gets their refusals. It flows both ways. */
        }
        connection autoSwitch connect [1] ui.controls.autoPort to [1] autoPort {
            doc /* The station gives its controls whether Auto is on and why it went off; the
                   operator's switch there asks the station to switch Auto on or off. It flows both
                   ways. */
        }
        connection autoStatus connect [0..1] auto.autoStatusPort to [1] ui.controls.autoStatusPort {
            doc /* Auto gives the controls why it waits, the CQ pause, the Tx offset it chose and
                   the next station; the operator's cancel and his Halt QSO there drop that one.
                   It flows both ways. */
        }
        connection modeChoice connect [1] ui.controls.operatingModePort to [1] operatingModePort {
            doc /* The station gives its controls its OperatingMode; the operator's choice there
                   asks the station for another. It flows both ways. */
        }
        connection qsoHalt connect [1] ui.controls.haltQSOPort to [1] qso.haltQSOPort {
            doc /* The operator's Halt QSO in the controls gives the QSO a HaltQSO; the QSO gives
                   the controls its message to send, whether a Hound's limit has halted the sending,
                   its other station, whom that station is busy with, how far it is from giving him
                   up, whom it gave up last and why, and each QSO completed with the station logged
                   last. It flows both ways. */
        }
        connection receiveWaterfall connect [1] receive.receiveWaterfallPort
            to [1] ui.waterfall.receiveWaterfallPort {
            doc /* Receive gives the waterfall the spectrum rows, the receive level, the free slots,
                   the Rx offset and whether it is ready; a click in the waterfall asks receive for
                   a new Rx offset. It flows both ways. */
        }
        connection transmitWaterfall connect [1] transmit.waterfallTxOffsetPort
            to [1] ui.waterfall.txOffsetPort {
            doc /* Transmit gives the waterfall the Tx offset; a Shift-click there and a click on
                   the bar of a free slot ask transmit for a new one. It flows both ways. */
        }
        connection freeSlotMove connect [1] ui.waterfall.freeSlotMovePort
            to [1] qso.freeSlotMovePort {
            doc /* Free goes from the waterfall's strip to the QSO, which answers NoFreeSlot when
                   there is no free slot to move to. It flows both ways. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection tune connect [1] ui.controls.tunePort to [1] transmit.tunePort {
            doc /* The operator's Tune and his request for a level finding go from the controls to
                   transmit; transmit gives back whether a Tune is on, the seconds left of its tone,
                   why a transmission or a Tune did not start and the part of the current period
                   gone by. It flows both ways. */
        }
        connection qsoTransmit connect [1] qso.messageToSendPort
            to [1] transmit.messageToSendPort {
            doc /* The QSO gives transmit the message to send, its other station, its own parity and
                   requests for a new Tx offset; transmit gives the QSO the Tx offset, the start of
                   each transmission and the end of each that has gone out to its end. It flows both
                   ways. */
        }
        connection rankingBandPicture connect [1] bandPicture.bandPicturePort
            to [1] ranking.bandPicturePort {
            doc /* The band picture gives ranking each decoded message it takes, the end of each
                   period's decoding, each new source, receive's readiness and who hears the
                   station. */
        }
        connection autoRanking connect [1] ranking.rankedListPort to [0..1] auto.rankedListPort {
            doc /* Ranking gives Auto the RankedList of each period. */
        }
        connection qsoRanking connect [1] ranking.rankedListPort to [1] qso.rankedListPort {
            doc /* Ranking gives the QSO the RankedList of each period, at which it judges whether
                   its other station is given up. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection autoStart connect [0..1] auto.startPort to [1] qso.startPort {
            doc /* Auto gives the QSO each start, a call or CQ; the QSO gives Auto whether it is
                   active, its other station, his QSO exchange, its counts, why a start of Auto
                   began nothing and its end. It flows both ways. */
        }
        connection manualStart connect [1] manualSelector.startPort to [1] qso.startPort {
            doc /* The manual selector gives the QSO each start the operator asks for, a call or CQ;
                   the QSO gives it why one of these began nothing. It flows both ways. */
        }

        exhibit state life {
            entry; then running;
            state running parallel {
                doc /* Two things at once: what the station may do with its slice (operating), and
                       the operator's requests it takes or refuses (requests). A request leaves
                       operating as it is, so a transmission on the air runs on. */
                state operating {
                    entry; then startup;
                    state startup {
                        doc /* The station's slice is not live. */
                    }
                    state receive {
                        doc /* The station receives and may not transmit; its life comes here from
                               startup when its slice is live, and back here at an emergency halt
                               and when nothing is left to transmit. */
                    }
                    state transmit {
                        doc /* The station may transmit, from a QSO start or a Tune switched on; its
                               part transmit decides when it sends. */
                        entry action {
                            assign transmitAllowed := true;
                            assign emergencyHaltCause := null;
                        }
                        exit assign transmitAllowed := false;
                    }

                    transition startupDone first startup
                        accept when OwnStation::receive.sliceAudioPort.sliceLive
                        then receive;
                    transition qsoStarted first receive
                        accept when qso.aPrioriContext.qsoActive then transmit;
                    transition tuneSwitchedOn first receive
                        accept when OwnStation::transmit.tuneOn then transmit;
                    transition nothingToTransmit first transmit
                        accept when not (qso.aPrioriContext.qsoActive
                            or OwnStation::transmit.tuneOn or OwnStation::transmit.onAir)
                        then receive;
                    transition haltedInTransmit first transmit
                        accept halt : EmergencyHalt via emergencyHaltPort
                        do action haltTaken {
                            doc /* Every starting act given before the halt and not yet carried out
                                   is dropped, as 'CL-008-20' names them; so in receive and in
                                   startup. */
                            assign emergencyHaltCause := halt.haltCause;
                            if autoOn { assign offReason := OffReason::offByEmergencyHalt; }
                            assign autoOn := false;
                            send new HaltQSO() to qso;
                        }
                        then receive;
                    transition haltedInReceive first receive
                        accept halt : EmergencyHalt via emergencyHaltPort
                        do action haltTaken {
                            assign emergencyHaltCause := halt.haltCause;
                            if autoOn { assign offReason := OffReason::offByEmergencyHalt; }
                            assign autoOn := false;
                            send new HaltQSO() to qso;
                        }
                        then receive;
                    transition haltedInStartup first startup
                        accept halt : EmergencyHalt via emergencyHaltPort
                        do action haltTaken {
                            assign emergencyHaltCause := halt.haltCause;
                            if autoOn { assign offReason := OffReason::offByEmergencyHalt; }
                            assign autoOn := false;
                            send new HaltQSO() to qso;
                        }
                        then startup;
                    transition sliceGoneInReceive first receive
                        accept when not OwnStation::receive.sliceAudioPort.sliceLive
                        do send new HaltQSO() to qso
                        then startup;
                    transition sliceGoneInTransmit first transmit
                        accept when not OwnStation::receive.sliceAudioPort.sliceLive
                        do send new HaltQSO() to qso
                        then startup;
                }
                state requests {
                    entry; then taking;
                    state taking {
                        doc /* The station takes or refuses each request as it comes, whatever
                               operating is in. */
                    }

                    transition modeSet first taking
                        accept set : SetOperatingMode via operatingModePort
                        if set.operatingMode != operatingMode
                            and not (autoOn or qso.aPrioriContext.qsoActive
                                or OwnStation::transmit.tuneOn or OwnStation::transmit.onAir)
                        do action {
                            assign operatingMode := set.operatingMode;
                            send new UpdateEntry(collection = SettingsCollection::stationRecords,
                                key = letter, stationRecord = record) via settingsPort;
                        }
                        then taking;
                    transition modeRefused first taking
                        accept set : SetOperatingMode via operatingModePort
                        if set.operatingMode != operatingMode
                            and (autoOn or qso.aPrioriContext.qsoActive
                                or OwnStation::transmit.tuneOn or OwnStation::transmit.onAir)
                        do send new OperatingModeRefused(whatRuns = if autoOn ? WhatRuns::auto
                            else if qso.aPrioriContext.qsoActive ? WhatRuns::qso
                            else if OwnStation::transmit.tuneOn ? WhatRuns::tune
                            else WhatRuns::transmission)
                            via operatingModePort
                        then taking;
                    transition autoSwitchedOn first taking
                        accept set : SetAuto via autoPort
                        if set.on and not autoOn
                        do action {
                            assign autoOn := true;
                            assign offReason := null;
                        }
                        then taking;
                    transition autoSwitchedOff first taking
                        accept set : SetAuto via autoPort
                        if not set.on and autoOn
                        do action {
                            assign autoOn := false;
                            assign offReason := OffReason::offByOperator;
                        }
                        then taking;
                    transition strategySet first taking
                        accept SetOperatingStrategy via strategySelectionPort
                        if not autoOn
                        do action strategyTaken {
                            doc /* The station carries it out as 'CL-063-03' says. */
                        }
                        then taking;
                    transition activitySet first taking
                        accept set : SetSpecialActivity via strategySelectionPort
                        if not autoOn
                        do action {
                            assign specialActivity := set.specialActivity;
                            assign qsoExchange := set.qsoExchange;
                            send new UpdateEntry(collection = SettingsCollection::stationRecords,
                                key = letter, stationRecord = record) via settingsPort;
                        }
                        then taking;
                    transition logFieldsSet first taking
                        accept SetLogFields via strategySelectionPort
                        if not autoOn
                        do action logFieldsTaken {
                            doc /* The station takes both values and updates its StationRecord
                                   (UpdateEntry via settingsPort, 'CL-045-01'). */
                        }
                        then taking;
                    transition strategyRefused first taking
                        accept SetOperatingStrategy via strategySelectionPort
                        if autoOn
                        do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                            via strategySelectionPort
                        then taking;
                    transition activityRefused first taking
                        accept SetSpecialActivity via strategySelectionPort
                        if autoOn
                        do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                            via strategySelectionPort
                        then taking;
                    transition logFieldsRefused first taking
                        accept SetLogFields via strategySelectionPort
                        if autoOn
                        do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                            via strategySelectionPort
                        then taking;
                }
            }
            state shutdown {
                doc /* The station has no way out of shutdown: it stays here until the shack ends
                       ('CL-005-09'). */
                entry assign inShutdown := true;
            }

            transition shutDown first running
                accept ShutDownStation
                do send new HaltQSO() to qso
                then shutdown;
        }
    }
}
