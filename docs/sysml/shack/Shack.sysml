package WstxShack {
    doc /* The shack, its stations, and the shack's environment. */
    private import ScalarValues::*;
    private import SequenceFunctions::size;
    private import WstxMarks::*;
    private import WstxRadio::Radio;
    private import WstxBandPicture::BandPicture;
    private import WstxOperator::Operator;
    private import WstxAgent::ShackAgent;
    private import WstxPCClock::PCClock;
    private import WstxPCAudio::PCAudio;
    private import WstxPSKReporter::PSKReporter;
    private import WstxExternalLog::ExternalLog;
    private import WstxClubLog::ClubLog;
    private import WstxFoxVerifier::FoxVerifier;
    private import WstxLoTW::LoTW;
    private import WstxCountryFiles::CountryFiles;
    private import WstxQSO::QSO;
    private import WstxAuto::Auto;
    private import WstxReceive::Receive;
    private import WstxTransmit::Transmit;
    private import WstxRanking::Ranking;
    private import WstxUI::UIPort;
    private import WstxUI::StationUI;
    private import WstxUI::ShackUI;
    private import WstxRadioController::RadioController;
    private import WstxManualSelector::ManualSelector;
    private import WstxShackLog::ShackLog;
    private import WstxSettings::ShackSettings;
    private import WstxSettings::SettingsPort;
    private import WstxSettings::SaveShack;
    private import WstxSettings::StationsPausedAtEndChange;
    private import WstxSettings::OperatingMode;
    private import WstxSettings::OperatingModePort;
    private import WstxSettings::SetOperatingMode;
    private import WstxSettings::OperatingModeRefused;
    private import WstxSettings::StrategySelectionRefused;
    private import WstxSettings::WhatRuns;
    private import WstxSettings::UpdateEntry;
    private import WstxSettings::SettingsCollection;
    private import WstxSettings::StationRecord;
    private import WstxSettings::OperatingStrategy;
    private import WstxSettings::Contest;
    private import WstxSettings::StrategySelectionPort;
    private import WstxSettings::SelectionEnd;
    private import WstxSettings::SetStrategyOrContest;
    private import WstxSettings::SetSpecialActivity;
    private import WstxSettings::SetLogFields;
    private import WstxQSO::HaltQSO;
    private import WstxQSO::PeriodParity;
    private import WstxQSO::QSO::Activity;
    private import WstxShackTime::ShackTime;
    private import WstxCarriers::*;
    private import WstxRadioController::CatLink;
    private import WstxRadioController::SliceAudioLink;
    private import WstxRadioController::TransmitterAudioLink;
    private import WstxShackLog::ExternalLogLink;
    private import WstxShackLog::LoTWUploadLink;
    private import WstxBandPicture::ReceptionReportLink;
    private import WstxBandPicture::PSKSpotLink;
    private import WstxQSO::FoxVerificationLink;
    private import WstxSettings::MostWantedListLink;
    private import WstxSettings::CountryFileLink;
    private import WstxSettings::PCAudioLink;
    private import WstxPCClock::PCTimeLink;
    private import WstxNeeds::BehaviorBaseline;

    part def Shack {
        part stations : OwnStation[1..6] {
            doc /* As many stations as the radio offers slices, at most six, each named by its
                   letter, A to F; they start with the shack and live as long as it. */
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
        port ownSettingsPort : ~SettingsPort {
            doc /* The shack's own requests to its settings: only its SaveShack of
                   stationsPausedAtEnd ('CL-005-07'). */
        }
        attribute stationsRunning : Boolean default false {
            doc /* The stations run: the shack's life is in stationsStarted. The shack owns it; the
                   radio controller and the ShackUI read it. */
        }
        bind shackLifePort.stationsRunning = stationsRunning;
        attribute shackClosing : Boolean default false {
            doc /* The operator has confirmed the closing: false before, true from the entry into
                   ending on. The shack owns it; the ShackUI reads it. */
        }
        bind shackLifePort.shackClosing = shackClosing;
        attribute shackRuns : Boolean default false {
            doc /* The shack runs: its start ended without a refusal, and it has not ended; true
                   from the move out of startup into stationsStarted or stationsPaused until the
                   move into ended ('CL-005-09'). The shack owns it and binds the shack log to
                   it. */
        }
        bind shackLog.shackRuns = shackRuns;
        bind radioController.stationsRunning = stationsRunning;
        bind settings.stationsRunning = stationsRunning;
        bind settings.autoOnAtStations = stations.autoOn;
        bind settings.qsoActiveAtStations = stations.qso.aPrioriContext.qsoActive;
        bind settings.slicesOffered = radioController.slicesOffered;
        bind settings.hamlibRigs = radioController.hamlibRigs;
        bind settings.radioPlace = radioController.radioPlace;
        attribute startRefusal : ShackStartRefusal[0..1] {
            doc /* Why the shack's start ended; absent while the shack runs. The shack owns it. */
        }
        attribute shackEndLimits : ShackEndLimits;
        attribute behaviorBaseline : BehaviorBaseline;
        attribute closeWaitOver : Boolean {
            doc /* shackEndLimits::closeWaitMs have passed since the shack gave the radio controller
                   ShackEnds, of the time that has passed. The shack owns it. */
        }
        attribute contestInForce : Boolean {
            doc /* A station of the shack has a selected contest. The shack owns it; the settings
                   are bound to it. */
        }
        assert constraint contestInForceGiven {
            contestInForce == (size(stations.selectedContest) > 0)
        }
        bind settings.contestInForce = contestInForce;
        bind settings.selectedStrategies = stations.selectedStrategy;
        bind stations.operatingStrategies = settings.operatingStrategies;
        bind stations.contests = settings.contests;
        bind shackLog.selectedContests = stations.selectedContest;
        bind shackLog.contestSelectedAt = stations.contestSelectedAt;
        bind shackLog.autoOnAtStations = stations.autoOn;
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
            doc /* Each station's transmit asks the transmitter twin for the transmitter, for a
                   transmission, a Tune or a level finding, and gives it back; the transmitter twin
                   approves, with the shift of the split operation, or refuses, and may take its
                   approval back. It flows both ways. */
        }
        connection transmitterStatus
            connect [1] radioController.transmitterTwin.transmitterStatusPort
            to [1] shackUI.transmitterStatusPort {
            doc /* The transmitter twin gives the ShackUI the audio drive, the levels of
                   a Tune tone and the output power of each band, the LevelMode, the meters, the
                   warnings, the result of a level finding, why the radio cannot transmit and the
                   wait to the next attempt at the radio link; the operator's choice there asks the
                   transmitter twin for another level or output power. It flows both ways. */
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
        connection shackOwnSettings connect [1] settings.settingsPort to [1] ownSettingsPort {
            doc /* The shack's own request: its SaveShack of stationsPausedAtEnd, true at Pause
                   stations and false at Start stations, without expectedRevision, a part's own
                   request ('CL-005-07', 'CL-045-04'); and the settings' answer to it. Of the
                   requests only this one goes over it; the settings' values stand at it as on
                   every SettingsPort, and the shack reads none of them there. It flows both
                   ways. */
        }
        connection radioControllerUI connect [1] radioController.radioControllerPort
            to [1] shackUI.radioControllerPort {
            doc /* The radio controller gives the ShackUI the radio found and whether it differs
                   from the one the settings name, the slices the radio offers, the letter of each
                   slice attached and whether it is live, and its question when a slice of the
                   shack was closed outside it; the ShackUI gives the operator's answer. It flows
                   both ways. */
        }
        connection shackLife connect [1] shackUI.shackLifePort to [1] shackLifePort {
            doc /* The operator's Start stations, Pause stations and closing of the program in the
                   ShackUI ask the shack for them; the shack gives whether the stations run, asks
                   him there to confirm the closing, and the ShackUI gives his answer. It flows
                   both ways. */
        }
        connection bandChoice connect [1] stations.ui.controls.bandChoicePort
            to [1] radioController.sliceTwins.bandChoicePort {
            doc /* The band the operator chooses in a station's controls goes to the slice twin of
                   the station; the slice twin gives the controls the station's band, the
                   dial frequency its slice actually has, why a choice was not taken, whether its
                   slice audio comes and why not, and the warning of that audio. It flows both
                   ways. */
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
            doc /* The shack time gives each station's transmit the shack time, its condition and
                   its clock correction, by which transmit finds its periods and the start of each
                   transmission. */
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
            doc /* The settings give each station the StationRecord they keep under its letter and
                   the retain switches; the station updates its StationRecord at each change of a
                   value the record keeps. Each station's request comes over its own end of the
                   connection, so the settings know the station it came from ('CL-039-01'). It
                   flows both ways. */
        }
        connection radioControllerSettings connect [1] settings.settingsPort
            to [1] radioController.settingsPort {
            doc /* The settings give the radio controller for its slice twins the working
                   frequencies, the split operation, the input AudioEndpoint and the
                   StationRecords, from which each slice twin takes its station's band at the
                   shack's start; for its transmitter twin the memory settings, the kept levels and
                   output powers and the output AudioEndpoint; and for the cat connection the radio
                   named, the slice count, the GUIClient named and the FlexRadio's addresses; the
                   transmitter twin asks the settings to keep its levels and powers, and the radio
                   controller asks them to name the radio it found while none is named, and to
                   lower the slice count when the operator answers no to its question. It flows
                   both ways. */
        }
        connection qsoSettings connect [1] settings.settingsPort
            to [0..6] stations.qso.settingsPort {
            doc /* The settings give every station's QSO the settings it needs: the callsign, the
                   grid locator, the operator's callsign, the QSO comment, Call 1st, Hold Tx, the
                   repetition limit and the Fox verifier's address. It flows one way: the QSO sends
                   the settings no request. */
        }
        connection rankingSettings connect [1] settings.settingsPort
            to [1..6] stations.ranking.settingsPort {
            doc /* The settings give every station's ranking the operating strategies, the contests,
                   the MostWantedList, the CountryFile, the wantedList, the shack's continent,
                   its CQ words, its callsign, its grid locator and the display settings
                   (distanceInMiles); ranking reports each worked exact entry of the wanted list.
                   It flows both ways. */
        }
        connection autoSettings connect [1] settings.settingsPort
            to [0..6] stations.auto.settingsPort {
            doc /* The settings give every station's Auto the operating strategies and contests it
                   works by, and the shack's callsign. */
        }
        connection workedBefore connect [1] shackLog.workedBeforePort
            to [1..6] stations.ranking.workedBeforePort {
            doc /* The shack log gives every station's ranking whether it is ready and its records,
                   from which ranking finds what is WorkedBefore. */
        }
        connection shackLogSettings connect [1] settings.settingsPort to [1] shackLog.settingsPort {
            doc /* The settings give the shack log the run's directory (runDirectory), the shack's
                   callsign, the Cabrillo header, the UDPTargets, the TQSL path and the LoTW station
                   location. */
        }
        connection logFiles connect [1] shackUI.logFilePort to [1] shackLog.logFilePort {
            doc /* The operator's Export Cabrillo in the ShackUI asks the shack log for the
                   Cabrillo file of a contest since its latest selection, his ADIF export for an
                   ADIF file of every record, and his log import gives it another log program's
                   ADIF file; the shack log gives the file, the result, its refusal or its failure,
                   why its last upload to LoTW failed, whether it is still saving, the record that
                   blocks its store (blockedQSO) and the records given up (givenUpQSOs), whose Not
                   logged line the operator closes there (CloseNotLogged). It flows both ways. */
        }
        connection settingsShackTime connect [1] shackTime.shackTimePort
            to [1] settings.shackTimePort {
            doc /* The shack time gives the settings the shack time, by which they date the
                   MostWantedList they take. */
        }
        connection logRecords connect [0..6] stations.qso.completedQSOPort
            to [1] shackLog.completedQSOPort {
            doc /* A station's QSO hands the shack log its CompletedQSO at its completion, with its
                   station's letter, and so is logged; the shack log gives every QSO the contest
                   serial next. It flows both ways. */
        }
        connection logAgain connect [1..6] stations.ui.controls.logAgainPort
            to [1] shackLog.logAgainPort {
            doc /* The operator's Log again in a station's controls asks the shack log to send its
                   last QSO to the external log again, and the shack log answers; his close of a
                   record given up reaches the shack log. The shack log gives the controls whether
                   it is ready, whether it is still saving, each record kept (QSOKept), the
                   record that blocks its store (blockedQSO), the records given up (givenUpQSOs)
                   and the troubles of the UDPTargets. It flows both ways. */
        }
        connection dxCall connect [1..6] stations.ui.bandActivity.dxCallPort
            to [1] shackLog.dxCallPort {
            doc /* A single click in a station's Band Activity gives the clicked callsign to the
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
            to [0..6] stations.qso.shackTimePort {
            doc /* The shack time gives each station's QSO the shack time, for the Hound's limits,
                   the TU window and the times of its record. */
        }
        connection shackTimeUI connect [1] shackTime.timeConditionPort
            to [1] shackUI.timeConditionPort {
            doc /* The shack time gives the ShackUI the shack time, its condition and its clock
                   correction, to be shown. */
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
            doc /* The settings give each station's controls the settings its views need: its
                   StationRecord, the display settings, the operating strategies and the contests of
                   the file in use, in its order. What goes back over it is exactly the waterfall's
                   adjustments, Zero, Gain, Speed and its height, each a SaveShack of its one
                   display value, a view change without a revision ('CL-005-07'), and the settings
                   answer that they took, refused or failed it;
                   the station's own Tx power and propagation mode, the only values its drawer
                   changes, go to the station (strategySelection). It flows both ways. */
        }
        connection shackSettingsUI connect [1] settings.settingsPort
            to [1] shackUI.settingsPort {
            doc /* The settings give the ShackUI every setting of the shack, its revision, what
                   could not be used at the start, the CountryFile's status and the attribution of
                   the MostWantedList; the operator's change there asks the settings for it, a
                   fetch among them, and the settings answer that they took, refused or failed it.
                   It flows both ways. */
        }
        connection shackLogShackTime connect [1] shackTime.shackTimePort
            to [1] shackLog.shackTimePort {
            doc /* The shack time gives the shack log the shack time, by which it dates an export
                   and the records an upload to LoTW marks sent. */
        }

        exhibit state life {
            doc /* A PortSignal in a state that has no transition for it changes nothing. */
            @DiffersFromSource {
                what = "WSJT-X closes at once when its window is closed "
                    + "(MainWindow::closeEvent); the shack asks the operator to confirm first, "
                    + "since its close shuts down every station (life).";
            }
            entry; then startup;
            state startup {
                doc /* The shack waits for the shack log's read at its start and finds whether
                       another shack runs on the PC ('CL-005-09'). The shack and its stations take
                       up the state they kept ('CL-045-04'). */
            }
            state stationsStarted {
                doc /* The stations run: the radio controller finds the radio and keeps the shack's
                       slices at the slice count, each attached to the station of its letter. */
                entry assign stationsRunning := true;
                exit assign stationsRunning := false;
            }
            state stationsPaused {
                doc /* The stations are paused: the radio controller has closed the shack's slices
                       and the radio link, and the values of the stations' whole run can be
                       changed ('CL-119-09'). */
            }
            state ending {
                doc /* The operator has confirmed the closing: the shack waits for the radio link
                       closed, at most shackEndLimits::closeWaitMs, for the shack log and the
                       settings to keep all that was handed to them, for the operator to close each
                       record given up, and for the shack log's upload to LoTW to end. */
                entry action {
                    assign shackClosing := true;
                    send new ShutDownStation() to stations;
                    send new HaltTransmitter() via radioHaltPort;
                    send new ShackEnds() to radioController;
                    send new ShackEnds() to shackLog;
                    send new ShackEnds() to settings;
                }
            }
            state ended;

            transition started first startup
                accept when size(startRefusal) == 0 and shackLog.logReady
                    and not settings.stationsPausedAtEnd
                do action { assign shackRuns := true; }
                then stationsStarted;
            transition startedPaused first startup
                accept when size(startRefusal) == 0 and shackLog.logReady
                    and settings.stationsPausedAtEnd
                do action { assign shackRuns := true; }
                then stationsPaused;
            transition startRefused first startup
                accept when size(startRefusal) == 1
                then ended;
            transition shackLogRefused first startup
                accept when size(startRefusal) == 0 and not shackLog.fileUsable
                do action { assign startRefusal := ShackStartRefusal::shackLogUnusable; }
                then ended;
            transition haltAsked first stationsStarted
                accept EmergencyHaltRequest via haltRequestPort
                do action {
                    send new HaltTransmitter() via radioHaltPort;
                    send new EmergencyHalt(haltCause = HaltCause::operatorAsked)
                        via emergencyHaltPort;
                }
                then stationsStarted;
            transition causeSeen first stationsStarted
                accept seen : HaltCauseSeen via radioHaltPort
                do send new EmergencyHalt(haltCause = seen.haltCause) via emergencyHaltPort
                then stationsStarted;
            transition haltAskedPaused first stationsPaused
                accept EmergencyHaltRequest via haltRequestPort
                do action {
                    send new HaltTransmitter() via radioHaltPort;
                    send new EmergencyHalt(haltCause = HaltCause::operatorAsked)
                        via emergencyHaltPort;
                }
                then stationsPaused;
            transition causeSeenPaused first stationsPaused
                accept seen : HaltCauseSeen via radioHaltPort
                do send new EmergencyHalt(haltCause = seen.haltCause) via emergencyHaltPort
                then stationsPaused;
            transition pauseAsked first stationsStarted
                accept PauseStations via shackLifePort
                do action pauseKept {
                    doc /* The shack gives the settings a SaveShack of stationsPausedAtEnd true
                           over shackOwnSettings, a part's own request ('CL-005-07',
                           'CL-045-04'). */
                    send new SaveShack(changes = new StationsPausedAtEndChange(
                        stationsPausedAtEnd = true)) via ownSettingsPort;
                }
                then stationsPaused;
            transition noRadio first stationsStarted
                accept when radioController.noRadio
                then stationsPaused;
            transition startAsked first stationsPaused
                accept StartStations via shackLifePort
                do action startKept {
                    doc /* The shack gives the settings a SaveShack of stationsPausedAtEnd false
                           over shackOwnSettings, a part's own request ('CL-005-07',
                           'CL-045-04'). */
                    send new SaveShack(changes = new StationsPausedAtEndChange(
                        stationsPausedAtEnd = false)) via ownSettingsPort;
                }
                then stationsStarted;
            transition closeAsked first stationsStarted
                accept ShackCloseRequest via shackLifePort
                do send new ShackCloseQuestion() via shackLifePort
                then stationsStarted;
            transition closeConfirmed first stationsStarted
                accept answer : ShackCloseAnswer via shackLifePort
                if answer.confirmed
                then ending;
            transition closeRefused first stationsStarted
                accept answer : ShackCloseAnswer via shackLifePort
                if not answer.confirmed
                then stationsStarted;
            transition closeAskedPaused first stationsPaused
                accept ShackCloseRequest via shackLifePort
                do send new ShackCloseQuestion() via shackLifePort
                then stationsPaused;
            transition closeConfirmedPaused first stationsPaused
                accept answer : ShackCloseAnswer via shackLifePort
                if answer.confirmed
                then ending;
            transition closeRefusedPaused first stationsPaused
                accept answer : ShackCloseAnswer via shackLifePort
                if not answer.confirmed
                then stationsPaused;
            transition shackEnded first ending
                accept when (radioController.linkClosed or closeWaitOver)
                    and not shackLog.saving and not settings.saving and shackLog.lotwUploadDone
                    and size(shackLog.givenUpQSOs) == 0
                do action { assign shackRuns := false; }
                then ended;
        }
    }

    port def ShackLifePort {
        doc /* Written from the ShackUI's side: Start stations, Pause stations, the request to close
               and the answer go out; whether the stations run, whether the shack closes and the
               question come in. The shack uses the conjugate. */
        out item startStations : StartStations {
            doc /* The operator's request to start the stations. */
        }
        out item pauseStations : PauseStations {
            doc /* The operator's request to pause the stations. */
        }
        in attribute stationsRunning : Boolean;
        in attribute shackClosing : Boolean;
        out item shackCloseRequest : ShackCloseRequest {
            doc /* The operator's request to close the program. */
        }
        in item shackCloseQuestion : ShackCloseQuestion {
            doc /* The shack's question whether the program shall close. */
        }
        out item shackCloseAnswer : ShackCloseAnswer {
            doc /* The operator's yes or no to the question. */
        }
    }

    item def StartStations {
        doc /* The operator starts the stations in the ShackUI. */
    }

    item def PauseStations {
        doc /* The operator pauses the stations in the ShackUI: each station is as one whose slice
               is gone, and the radio controller closes the shack's slices and the radio link. */
    }

    item def ShackCloseRequest {
        doc /* The operator closes the program in the ShackUI. */
    }

    item def ShackCloseQuestion {
        doc /* The shack asks the operator in the ShackUI to confirm the closing, with yes and no.
               */
    }

    item def ShackCloseAnswer {
        doc /* The operator's answer: on yes every station shuts down and then the shack ends; on no
               nothing changes. */
        attribute confirmed : Boolean;
    }

    item def ShutDownStation {
        doc /* The shack's order to every station to shut down when the operator has confirmed the
               closing: its transmission and its Tune end at once and its QSO in progress is halted
               and not logged; each stays in shutdown until the shack ends, and the ShackUI shows
               the closing ('CL-010-31'). */
    }

    item def ShackEnds {
        doc /* The shack's order to a part of it to end, given when the operator has confirmed the
               closing: the radio controller releases the transmitter, closes the shack's slices
               and the radio link;
               the shack log and the settings keep all that was handed to them, and then the
               shack log uploads its records not yet sent to LoTW. */
    }

    attribute def ShackEndLimits {
        doc /* How long the shack waits at its end for the radio link closed, of the time that
               has passed. */
        attribute closeWaitMs : Integer = 2000;
    }

    enum def ShackStartRefusal {
        doc /* Why a start of the shack ended. */
        enum otherShack {
            doc /* Another shack runs on the PC. */
        }
        enum shackLogUnusable {
            doc /* The shack log's read at the start failed after its tries, or found its file
                   not as the shack log keeps it (fileUsable false, 'CL-010-23'). */
        }
        enum listenerRefused {
            doc /* The operator link cannot listen ('CL-003-07'). */
        }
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

    port def HaltRequestPort {
        doc /* Written from the side of the ShackUI or a StationUI's controls: the request for an
               emergency halt goes out. The shack uses the conjugate. */
        out item emergencyHaltRequest : EmergencyHaltRequest {
            doc /* The operator's request for an emergency halt. */
        }
    }

    item def EmergencyHaltRequest {
        doc /* The operator pressed Emergency halt in the ShackUI or in a StationUI. */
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
               operator's emergency halt and at its end. The transmitter twin takes every approval
               back and releases the radio. */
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

    port def AutoPort {
        doc /* Written from the station's side: whether Auto is on and why it went off go out; the
               operator's switch comes in. The controls use the conjugate. */
        out attribute autoOn : Boolean;
        out attribute offReason : OffReason[0..1];
        in item setAuto : SetAuto;
    }

    item def SetAuto {
        doc /* Switch Auto on, or with on false off. */
        attribute on : Boolean;
    }

    enum def TransmitCondition {
        doc /* Whether a station may transmit and why not ('CL-111-04'). */
        enum on;
        enum onAuto;
        enum off;
        enum halted;
        enum sliceNotLive;
    }

    enum def OffReason {
        doc /* What switched Auto off: an emergency halt; the operator. */
        enum offByEmergencyHalt;
        enum offByOperator;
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
            doc /* An error of the radio link that trying again cannot cure: the radio or an audio
                   refuses the format or gives bad data, a key or a release is not confirmed, or the
                   radio link cannot be closed. A radio link that goes missing is no cause. */
        }
        enum swrFault;
    }

    part def ShackEnvironment {
        doc /* The shack and the outside things it is connected to. */
        part shack : Shack;
        part operator : Operator[0..1];
        part agent : ShackAgent[0..1];
        assert constraint operatorOrAgent { size(operator) + size(agent) == 1 }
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
                   the shack's settings, the transmitter, Start and Pause stations, the emergency
                   halt and the closing. It flows both ways. */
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
            doc /* At the shack's end the shack log uploads its records not yet sent to LoTW as
                   one ADIF file, carried by TQSL on the shack's PC, whose exit code says whether
                   LoTW took them. */
        }
    }

    connection def OperatorLink :> HTTP {
        doc /* The operator link: every flow between the operator and the ShackUI and each
               StationUI, carried by HTTP between the shack and each BrowserPage: the operator's
               acts as requests and their answers, the BrowserPage's own files, and one socket for
               each BrowserPage over which every change of an owner is pushed. */
        end operator : ~UIPort :>> farSide;
        end ui : UIPort :>> shackSide;
        attribute linkLimits : LinkLimits;
        attribute statusRule : StatusRule;
        attribute answerHeaders : AnswerHeaders;
        attribute socketProtocol : SocketProtocol;
        attribute clientBuild : ClientBuild;
        attribute sourceCommit : SourceCommit;
        attribute uploadLimits : UploadLimits;
        attribute linkTrafficLog : LinkTrafficLog;
        attribute thinLinkBudget : ThinLinkBudget;
    }

    connection def AgentLink :> MCP {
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
               largest body it takes, and the name it gives itself in its answers. */
        @NotStated {
            what = "the values of path, bodyBytesMax and serverName; meanwhile those the program "
                + "has";
        }
        attribute path : String;
        attribute bodyBytesMax : Integer;
        attribute serverName : String;
    }

    attribute def ProtocolVersions {
        doc /* The versions of the Model Context Protocol the agent link speaks, in their order:
               the modern one, then the legacy ones. */
        attribute modern : String = "2026-07-28";
        attribute legacy : String[2] ordered = ("2025-11-25", "2025-06-18");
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
        attribute readTool : String = "wstx_read";
        attribute shackTool : String = "wstx_shack";
        attribute stationTool : String = "wstx_station";
        attribute viewArgument : String = "view";
        attribute stationArgument : String = "station";
        attribute requestArgument : String = "request";
        attribute bodyArgument : String = "body";
    }

    attribute def ToolResult {
        doc /* The result of a tools/call: v, the constant 1; the tool's name; the HTTP status the
               operator link gives the same answer (StatusRule); and the answer, the value read or
               the refusal, as one JSON value. */
        attribute v : Integer = 1;
        attribute tool : String;
        attribute status : Integer;
        attribute result : String;
    }

    attribute def AnswerHeaders {
        doc /* The headers every answer of the operator link carries. */
        attribute cacheControl : String = "no-store";
        attribute contentTypeOptions : String = "nosniff";
        attribute contentSecurityPolicy : String =
            "default-src 'self'; connect-src 'self'; script-src 'self'; style-src 'self'; "
                + "frame-ancestors 'none'; base-uri 'none'; form-action 'self'";
    }

    attribute def LinkLimits {
        doc /* The limits of the operator link. */
        attribute controlBytes : Integer = 1024;
        attribute settingsBytes : Integer = 32768;
        attribute uploadChunkBytes : Integer = 16384;
        attribute uploadBytesMax : Integer = 67108864;
        attribute maxCount : Integer = 2 ** 53 - 1;
    }

    attribute def StatusRule {
        doc /* The HTTP status of a refusal by its code: 400 for invalidRequest,
               unsupportedVersion, outOfRange and every code beginning with invalid; 403 for
               forbiddenOrigin; 404 for notFound; 413 for
               requestTooLarge; 415 for unsupportedMediaType; 422 for integrityMismatch; 503 for
               storageUnavailable; 409 for every other code. */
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
               (WSTX_SOURCE_COMMIT), or unknown when the build had none or one of another
               form. */
    }

    attribute def SocketProtocol {
        doc /* The socket of a BrowserPage: the GET of /ws with the shack's origin and the
               subprotocol wstx.v1; text messages of one JSON object each, at most
               LinkLimits::controlBytes from the BrowserPage; a binary message closes it with
               1003. At the socket's opening the shack sends station.status with the program's
               version and build, then every value whole. The BrowserPage sends {v, type, id}:
               spectrum.off, spectrum.thin and spectrum.detail, answered by
               spectrum.subscription. The shack sends heartbeat and a ping every heartbeatMs, and
               closes at the next heartbeat a socket that answered no ping for silentMs. A socket
               starts at off; it gets each change within eventDelayMs, a value that changes faster
               at most once per eventDelayMs with its latest; a change of the Tune's seconds left
               alone goes at most once per countdownThinMs to a socket at thin or off; a
               station.tick goes once per tickDetailMs at detail and tickThinMs at thin and off;
               rows go at most once per thinRowMs at thin, each detailed row at detail, waiting for
               a slow socket up to detailRecentRows. */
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

    attribute def LinkTrafficLog {
        doc /* The file of the link byte log and its size ('CL-003-05'). */
        attribute fileName : String = "link-traffic.log";
        attribute rotateBytes : Integer = 4194304;
    }

    attribute def ThinLinkBudget {
        doc /* Two BrowserPages share one link of bitsPerSecond each way with roundTripMs. Judged
               by the bytes of the link byte log over measurementSeconds per direction: two
               at thin during receive on a busy band with one QSO at most thinBytesPerSecond;
               at off with the operator idle at most idleBytesPerSecond; a value shown within
               statusShownMs of a refresh. The BrowserPage, a reconnection, a choice, an upload
               and detail carry no target. */
        attribute bitsPerSecond : Integer = 32000;
        attribute roundTripMs : Integer = 300;
        attribute measurementSeconds : Integer = 60;
        attribute thinBytesPerSecond : Integer = 3000;
        attribute idleBytesPerSecond : Integer = 1000;
        attribute statusShownMs : Integer = 2000;
    }

    part def OwnStation {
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
        bind record.selectedStrategy = selectedStrategy;
        bind record.selectedContest = selectedContest;
        bind record.contestSelectedAt = contestSelectedAt;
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
        attribute selectedStrategy : OperatingStrategy[0..1];
        attribute selectedContest : Contest[0..1];
        assert constraint strategyOrContest { size(selectedStrategy) + size(selectedContest) == 1 }
        attribute contestSelectedAt : String[0..1] {
            doc /* The moment the selected contest was selected, in UTC by the shack time
                   (receive.receiveShackTimePort), written YYYY-MM-DDTHH:MM:SSZ; absent without a
                   selected contest. The station owns it; ranking and the shack log are bound to
                   it. */
        }
        assert constraint contestMoment { size(contestSelectedAt) == size(selectedContest) }
        attribute selectionEnd : SelectionEnd[0..1] {
            doc /* What ended the last selection without a request; absent from the next
                   selection. The station owns it. */
        }
        attribute operatingStrategies : OperatingStrategy[*];
        attribute contests : Contest[*];
        port strategySelectionPort : StrategySelectionPort;
        bind strategySelectionPort.selectedStrategy = selectedStrategy;
        bind strategySelectionPort.selectedContest = selectedContest;
        bind strategySelectionPort.contestSelectedAt = contestSelectedAt;
        bind strategySelectionPort.selectionEnd = selectionEnd;
        bind ranking.selectedStrategy = selectedStrategy;
        bind ranking.selectedContest = selectedContest;
        bind ranking.contestSelectedAt = contestSelectedAt;
        bind qso.selectedStrategy = selectedStrategy;
        bind qso.selectedContest = selectedContest;
        bind auto.selectedStrategy = selectedStrategy;
        bind auto.selectedContest = selectedContest;
        attribute band : String[0..1] {
            doc /* The band its slice twin gives ('CL-008-11'); absent while there is none. The
                   slice twin owns it; ranking and Auto are bound to it. */
        }
        bind band = slicePort.band;
        bind ranking.band = band;
        bind auto.band = band;
        bind ranking.operatingMode = operatingMode;
        bind auto.operatingMode = operatingMode;
        bind ranking.otherCallsign = qso.aPrioriContext.otherCallsign;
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
        bind qso.autoOn = autoOn;
        assert constraint autoWhileOn { autoOn == (size(auto) == 1) }
        attribute ownParity : PeriodParity;
        attribute lastTransmissionStartMs : Integer[0..1] {
            doc /* The shack time at the start of the station's last transmission; absent before the
                   first. The station owns it; the QSO is bound to it and sets it; receive is bound
                   to it. */
        }
        attribute previousRr73Ms : Integer[0..1] {
            doc /* The shack time of the last RR73 the QSO counted from its other station; absent
                   before the first. The station owns it, so that the next QSO reads it; the QSO is
                   bound to it and sets it. */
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
        bind auto.lastTransmissionStartMs = lastTransmissionStartMs;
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
                   station owns it and takes his SetLogFields at once, unless 'CL-119-09' refuses
                   it or a value lies outside its rule; the QSO is bound to it. */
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
            activityInForce == (if size(selectedContest) == 1
                ? (if operatingMode == OperatingMode::ft4
                    and selectedContest.contestSpecialActivity == Activity::hound
                    ? Activity::none else selectedContest.contestSpecialActivity)
                else if operatingMode == OperatingMode::ft4 and specialActivity == Activity::hound
                ? Activity::none else specialActivity)
        }
        bind qso.activityInForce = activityInForce;
        bind ranking.activityInForce = activityInForce;
        bind receive.activityInForce = activityInForce;
        bind auto.activityInForce = activityInForce;
        attribute transmitAllowed : Boolean;
        bind receive.transmitAllowed = transmitAllowed;
        bind transmit.transmitAllowed = transmitAllowed;
        port emergencyHaltPort : ~EmergencyHaltPort;
        attribute emergencyHaltCause : HaltCause[0..1] {
            doc /* The cause of the station's last emergency halt; absent before the first and from
                   when its life is transmit again. The station owns it; its controls are bound to
                   it and show it. */
        }
        bind ui.controls.emergencyHaltCause = emergencyHaltCause;
        bind manualSelector.emergencyHaltCause = emergencyHaltCause;
        bind auto.pskSpotsInUse = bandPicture.pskSpotsInUse;
        bind auto.heardBy = bandPicture.heardBy;
        bind auto.sendingPSKSpots = bandPicture.sendingPSKSpots;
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
        bind ui.rxFrequency.operatingMode = operatingMode;
        bind ui.rxFrequency.autoOn = autoOn;
        bind ui.waterfall.operatingMode = operatingMode;
        bind ui.waterfall.band = band;
        bind ui.waterfall.autoOn = autoOn;
        bind receive.txOffset = transmit.txOffset;
        bind receive.onAir = transmit.onAir;
        bind receive.latestStartPct = transmit.latestStartPct;
        part receive : Receive;
        part bandPicture : BandPicture;
        part qso : QSO[0..1];
        part transmit : Transmit;
        part auto : Auto[0..1];
        part ranking : Ranking;
        part manualSelector : ManualSelector[0..1];
        part ui : StationUI;
        assert constraint autoOrManual { size(auto) + size(manualSelector) == 1 }
        connection decodedMessages connect [1] receive.decodingPort
            to [1] bandPicture.decodingPort {
            doc /* Receive writes into the band picture each decoded message, each PeriodDecoded and
                   each new source, and tells it whether receive is ready. */
        }
        connection qsoBandPicture connect [1] bandPicture.decodedMessagePort
            to [0..1] qso.decodedMessagePort {
            doc /* The band picture gives the QSO each decoded message as it takes it, from which
                   the QSO counts its other station's messages. */
        }
        connection uiBandPicture connect [1] bandPicture.rxFrequencyPort
            to [1] ui.rxFrequency.rxFrequencyPort {
            doc /* The band picture gives Rx Frequency each decoded message receive marks for it,
                   who hears the station, whether the QSO's other station hears it, the state of PSK
                   Reporter's feed and whether a reception report was lost. */
        }
        connection freeSlots connect [1] receive.freeSlotsPort to [0..1] auto.freeSlotsPort {
            doc /* Receive gives Auto the free slots it finds and whether it is ready. */
        }
        connection autoTxOffset connect [0..1] auto.txOffsetPort to [1] transmit.autoTxOffsetPort {
            doc /* Transmit gives Auto the Tx offset; Auto asks transmit for a new one among the
                   free slots. It flows both ways. */
        }
        connection qsoReceive connect [0..1] qso.qsoReceivePort to [1] receive.qsoReceivePort {
            doc /* The QSO asks receive to move the Rx offset to the station it calls, and gives
                   receive's decoder its a-priori context; receive gives the QSO the Rx offset, the
                   dial frequency the slice actually has and the free slots. It flows both ways. */
        }
        connection hashedCallsigns connect [1] receive.hashedCallsignsPort
            to [1] transmit.hashedCallsignsPort {
            doc /* Receive gives transmit the table of hashed callsigns, which transmit's packer
                   checks against; transmit gives receive each text it packs, which the table learns
                   from. It flows both ways. */
        }
        connection strategySelection connect [1] ui.controls.strategySelectionPort
            to [1] strategySelectionPort {
            doc /* The station gives its controls its selected strategy or contest, its special
                   activity, its QSO exchange, its Tx power and its propagation mode; the
                   operator's choice there asks the station for another, and the station says
                   what runs when it refuses one. It flows both ways. */
        }
        connection manualChoice connect [1] ui.bandActivity.manualChoicePort
            to [0..1] manualSelector.manualChoicePort {
            doc /* The operator's double-click on a RankedMessage in Band Activity asks the manual
                   selector to call its station; the manual selector answers a CQ that is not for
                   the station with NotForStation. It flows both ways. */
        }
        connection manualCQ connect [1] ui.controls.manualCQPort
            to [0..1] manualSelector.manualCQPort {
            doc /* The operator's CQ in the controls asks the manual selector to call CQ; the
                   manual selector gives the controls the start it holds. It flows both ways. */
        }
        connection rxFrequencyChoice connect [1] ui.rxFrequency.manualChoicePort
            to [0..1] manualSelector.rxFrequencyChoicePort {
            doc /* The operator's double-click on a message in Rx Frequency asks the manual
                   selector to call its station; the manual selector answers a CQ that is not for
                   the station with NotForStation. It flows both ways. */
        }
        connection rxFrequencyRanking connect [1] ranking.rxFrequencyRankingPort
            to [1] ui.rxFrequency.rankingPort {
            doc /* Ranking gives Rx Frequency each RankedMessage, whose colour it shows and whose
                   station a double-click there calls. */
        }
        connection ownTransmissions connect [1] transmit.sentMessagePort
            to [1] ui.rxFrequency.sentMessagePort {
            doc /* Transmit gives Rx Frequency each message of the station as it goes on the air.
                   */
        }
        connection rankingUI connect [1] ranking.rankingPort to [1] ui.bandActivity.rankingPort {
            doc /* Ranking gives Band Activity each RankedMessage, the RankedList of each period,
                   the ignore list, the continents and the alert history; Band Activity gives
                   ranking the changes of the ignore list and the clearing of the alerts, and gets
                   their refusals. It flows both ways. */
        }
        connection autoSwitch connect [1] ui.controls.autoPort to [1] autoPort {
            doc /* The station gives its controls whether Auto is on and why it went off; the
                   operator's switch there asks the station to switch Auto on or off. It flows both
                   ways. */
        }
        connection autoStatus connect [0..1] auto.autoStatusPort to [1] ui.controls.autoStatusPort {
            doc /* Auto gives the controls why it waits, whom it left and why, the stations in their
                   retry pause, how far the QSO is from being left, the paused calls, the CQ pause
                   and the Tx offset it chose. */
        }
        connection modeChoice connect [1] ui.controls.operatingModePort to [1] operatingModePort {
            doc /* The station gives its controls its OperatingMode; the operator's choice there
                   asks the station for another. It flows both ways. */
        }
        connection qsoHalt connect [1] ui.controls.haltQSOPort to [0..1] qso.haltQSOPort {
            doc /* The operator's Halt QSO in the controls gives the QSO a HaltQSO. */
        }
        connection receiveWaterfall connect [1] receive.receiveWaterfallPort
            to [1] ui.waterfall.receiveWaterfallPort {
            doc /* Receive gives the waterfall the spectrum rows, the receive level, the free slots,
                   the Rx offset and whether it is ready; a click in the waterfall asks receive for
                   a new Rx offset. It flows both ways. */
        }
        connection transmitWaterfall connect [1] transmit.waterfallTxOffsetPort
            to [1] ui.waterfall.txOffsetPort {
            doc /* Transmit gives the waterfall the Tx offset; a Shift-click there asks transmit for
                   a new one. It flows both ways. */
        }
        connection tune connect [1] ui.controls.tunePort to [1] transmit.tunePort {
            doc /* The operator's Tune and his request for a level finding go from the controls to
                   transmit; transmit gives back whether a Tune is on, the seconds left of its tone,
                   why a transmission or a Tune did not start and the part of the current period
                   gone by. It flows both ways. */
        }
        connection qsoTransmit connect [0..1] qso.messageToSendPort
            to [1] transmit.messageToSendPort {
            doc /* The QSO gives transmit the message to send, its own parity and requests for a new
                   Tx offset; transmit gives the QSO the Tx offset and tells it of each transmission
                   whether it started or was refused. It flows both ways. */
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
        connection autoStart connect [0..1] auto.startPort to [0..1] qso.startPort {
            doc /* Auto gives the QSO each start, a call or CQ, and HaltQSO when it leaves a
                   station; the QSO gives Auto whether it is active, its other station, its message
                   to send, whom that station is busy with, his QSO exchange, its dialogue and its
                   end. It flows both ways. */
        }
        connection manualStart connect [0..1] manualSelector.startPort to [0..1] qso.startPort {
            doc /* The manual selector gives the QSO each start the operator asks for; the QSO gives
                   it whether it is active, its other station and its end, at which a start that
                   waited is given. It flows both ways. */
        }

        exhibit state life {
            entry; then startup;
            state startup;
            state receive {
                doc /* The station receives and may not transmit; its life comes here from startup
                       when its slice is live and gives audio, and back here at an emergency halt
                       and when nothing is left to transmit. */
            }
            state transmit {
                doc /* The station may transmit, from a QSO start or a Tune switched on; its part
                       transmit decides when it sends. */
                entry action {
                    assign transmitAllowed := true;
                    assign emergencyHaltCause := null;
                }
                exit assign transmitAllowed := false;
            }
            state shutdown {
                doc /* The station has no way out of shutdown: it stays here until the shack ends
                       ('CL-005-09'). */
            }

            transition startupDone first startup
                accept when OwnStation::receive.sliceAudioPort.sliceLive
                    and OwnStation::receive.receiveReady
                then receive;
            transition qsoStarted first receive
                accept when qso.aPrioriContext.qsoActive then transmit;
            transition tuneSwitchedOn first receive
                accept when OwnStation::transmit.tuneOn then transmit;
            transition nothingToTransmit first transmit
                accept when not (qso.aPrioriContext.qsoActive or OwnStation::transmit.tuneOn
                    or OwnStation::transmit.onAir)
                then receive;
            transition emergencyHalted first transmit
                accept halt : EmergencyHalt via emergencyHaltPort
                do action {
                    assign emergencyHaltCause := halt.haltCause;
                    if autoOn { assign offReason := OffReason::offByEmergencyHalt; }
                    assign autoOn := false;
                    send new HaltQSO() to qso;
                }
                then receive;
            transition haltedInReceive first receive
                accept halt : EmergencyHalt via emergencyHaltPort
                do action {
                    assign emergencyHaltCause := halt.haltCause;
                    if autoOn { assign offReason := OffReason::offByEmergencyHalt; }
                    assign autoOn := false;
                }
                then receive;
            transition haltedInStartup first startup
                accept halt : EmergencyHalt via emergencyHaltPort
                do action {
                    assign emergencyHaltCause := halt.haltCause;
                    if autoOn { assign offReason := OffReason::offByEmergencyHalt; }
                    assign autoOn := false;
                }
                then startup;
            transition modeSetInStartup first startup
                accept set : SetOperatingMode via operatingModePort
                if not autoOn and set.operatingMode != operatingMode
                do action {
                    assign operatingMode := set.operatingMode;
                    send new UpdateEntry(collection = SettingsCollection::stationRecords,
                        key = letter, stationRecord = record) via settingsPort;
                }
                then startup;
            transition modeRefusedUnderAuto first startup
                accept set : SetOperatingMode via operatingModePort
                if autoOn and set.operatingMode != operatingMode
                do send new OperatingModeRefused(whatRuns = WhatRuns::auto) via operatingModePort
                then startup;
            transition modeRefusedInReceive first receive
                accept set : SetOperatingMode via operatingModePort
                if autoOn and set.operatingMode != operatingMode
                do send new OperatingModeRefused(whatRuns = WhatRuns::auto) via operatingModePort
                then receive;
            transition modeRefusedInTransmit first transmit
                accept set : SetOperatingMode via operatingModePort
                if set.operatingMode != operatingMode
                do send new OperatingModeRefused(whatRuns = if autoOn ? WhatRuns::auto
                    else if qso.aPrioriContext.qsoActive ? WhatRuns::qso
                    else if OwnStation::transmit.tuneOn ? WhatRuns::tune
                    else WhatRuns::transmission)
                    via operatingModePort
                then transmit;
            transition modeSetInReceive first receive
                accept set : SetOperatingMode via operatingModePort
                if not autoOn and set.operatingMode != operatingMode
                do action {
                    assign operatingMode := set.operatingMode;
                    send new UpdateEntry(collection = SettingsCollection::stationRecords,
                        key = letter, stationRecord = record) via settingsPort;
                }
                then receive;
            transition sliceGoneInReceive first receive
                accept when not OwnStation::receive.sliceAudioPort.sliceLive
                then startup;
            transition sliceGoneInTransmit first transmit
                accept when not OwnStation::receive.sliceAudioPort.sliceLive
                do send new HaltQSO() to qso
                then startup;
            transition autoOnInStartup first startup
                accept set : SetAuto via autoPort
                if set.on and not autoOn
                do action {
                    assign autoOn := true;
                    assign offReason := null;
                }
                then startup;
            transition autoOffInStartup first startup
                accept set : SetAuto via autoPort
                if not set.on and autoOn
                do action {
                    assign autoOn := false;
                    assign offReason := OffReason::offByOperator;
                    if not qso.started { send new HaltQSO() to qso; }
                }
                then startup;
            transition selectionSetInStartup first startup
                accept SetStrategyOrContest via strategySelectionPort
                if not autoOn
                do action selectionTaken {
                    doc /* The station carries it out as 'CL-063-03' says. */
                }
                then startup;
            transition activitySetInStartup first startup
                accept set : SetSpecialActivity via strategySelectionPort
                if not autoOn
                do action {
                    assign specialActivity := set.specialActivity;
                    assign qsoExchange := set.qsoExchange;
                    send new UpdateEntry(collection = SettingsCollection::stationRecords,
                        key = letter, stationRecord = record) via settingsPort;
                }
                then startup;
            transition logFieldsSetInStartup first startup
                accept SetLogFields via strategySelectionPort
                if not autoOn
                do action logFieldsTaken {
                    doc /* The station takes the values within their rules and updates its
                           StationRecord (UpdateEntry via settingsPort, 'CL-045-01'). */
                }
                then startup;
            transition selectionRefusedInStartup first startup
                accept SetStrategyOrContest via strategySelectionPort
                if autoOn
                do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                    via strategySelectionPort
                then startup;
            transition activityRefusedInStartup first startup
                accept SetSpecialActivity via strategySelectionPort
                if autoOn
                do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                    via strategySelectionPort
                then startup;
            transition logFieldsRefusedInStartup first startup
                accept SetLogFields via strategySelectionPort
                if autoOn
                do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                    via strategySelectionPort
                then startup;
            transition autoOnInReceive first receive
                accept set : SetAuto via autoPort
                if set.on and not autoOn
                do action {
                    assign autoOn := true;
                    assign offReason := null;
                }
                then receive;
            transition autoOffInReceive first receive
                accept set : SetAuto via autoPort
                if not set.on and autoOn
                do action {
                    assign autoOn := false;
                    assign offReason := OffReason::offByOperator;
                    if not qso.started { send new HaltQSO() to qso; }
                }
                then receive;
            transition selectionSetInReceive first receive
                accept SetStrategyOrContest via strategySelectionPort
                if not autoOn
                do action selectionTaken {
                    doc /* The station carries it out as 'CL-063-03' says. */
                }
                then receive;
            transition activitySetInReceive first receive
                accept set : SetSpecialActivity via strategySelectionPort
                if not autoOn
                do action {
                    assign specialActivity := set.specialActivity;
                    assign qsoExchange := set.qsoExchange;
                    send new UpdateEntry(collection = SettingsCollection::stationRecords,
                        key = letter, stationRecord = record) via settingsPort;
                }
                then receive;
            transition logFieldsSetInReceive first receive
                accept SetLogFields via strategySelectionPort
                if not autoOn
                do action logFieldsTaken {
                    doc /* The station takes the values within their rules and updates its
                           StationRecord (UpdateEntry via settingsPort, 'CL-045-01'). */
                }
                then receive;
            transition selectionRefusedInReceive first receive
                accept SetStrategyOrContest via strategySelectionPort
                if autoOn
                do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                    via strategySelectionPort
                then receive;
            transition activityRefusedInReceive first receive
                accept SetSpecialActivity via strategySelectionPort
                if autoOn
                do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                    via strategySelectionPort
                then receive;
            transition logFieldsRefusedInReceive first receive
                accept SetLogFields via strategySelectionPort
                if autoOn
                do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                    via strategySelectionPort
                then receive;
            transition autoOnInTransmit first transmit
                accept set : SetAuto via autoPort
                if set.on and not autoOn
                do action {
                    assign autoOn := true;
                    assign offReason := null;
                }
                then transmit;
            transition autoOffInTransmit first transmit
                accept set : SetAuto via autoPort
                if not set.on and autoOn
                do action {
                    assign autoOn := false;
                    assign offReason := OffReason::offByOperator;
                    if not qso.started { send new HaltQSO() to qso; }
                }
                then transmit;
            transition selectionSetInTransmit first transmit
                accept SetStrategyOrContest via strategySelectionPort
                if not autoOn
                do action selectionTaken {
                    doc /* The station carries it out as 'CL-063-03' says. */
                }
                then transmit;
            transition activitySetInTransmit first transmit
                accept set : SetSpecialActivity via strategySelectionPort
                if not autoOn
                do action {
                    assign specialActivity := set.specialActivity;
                    assign qsoExchange := set.qsoExchange;
                    send new UpdateEntry(collection = SettingsCollection::stationRecords,
                        key = letter, stationRecord = record) via settingsPort;
                }
                then transmit;
            transition logFieldsSetInTransmit first transmit
                accept SetLogFields via strategySelectionPort
                if not autoOn
                do action logFieldsTaken {
                    doc /* The station takes the values within their rules and updates its
                           StationRecord (UpdateEntry via settingsPort, 'CL-045-01'). */
                }
                then transmit;
            transition selectionRefusedInTransmit first transmit
                accept SetStrategyOrContest via strategySelectionPort
                if autoOn
                do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                    via strategySelectionPort
                then transmit;
            transition activityRefusedInTransmit first transmit
                accept SetSpecialActivity via strategySelectionPort
                if autoOn
                do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                    via strategySelectionPort
                then transmit;
            transition logFieldsRefusedInTransmit first transmit
                accept SetLogFields via strategySelectionPort
                if autoOn
                do send new StrategySelectionRefused(whatRuns = WhatRuns::auto)
                    via strategySelectionPort
                then transmit;
            transition shutDownInStartup first startup
                accept ShutDownStation
                then shutdown;
            transition shutDownInReceive first receive
                accept ShutDownStation
                then shutdown;
            transition shutDownInTransmit first transmit
                accept ShutDownStation
                do send new HaltQSO() to qso
                then shutdown;
        }
    }
}
