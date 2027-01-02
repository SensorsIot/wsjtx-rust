package WsjtRustShack {
    doc /* The shack, its OwnStations, and the shack's environment. */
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
    private import WsjtRustSettings::StationRecord;
    private import WsjtRustSettings::OperatingStrategy;
    private import WsjtRustSettings::StrategySelectionPort;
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
        part ownStations : OwnStation[1..6] {
            doc /* One OwnStation per offered letter once the offer is known. */
        }
        assert constraint stationsAsSlices { size(ownStations) == radioController.slicesOffered }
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
            @BuildStatus { build = BuildProgress::built; }
        }
        port decodedMessagePort : ~DecodedMessagePort {
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute journal {
            doc /* Local operating history ('CL-005-25'). */
            @BuildStatus { build = BuildProgress::built; }
            attribute keptDays : Integer = 7;
        }
        attribute shackClosing : Boolean default false {
            doc /* The ShackUI sees closing through a callsign restart as well as a confirmed
                   close. */
        }
        attribute callsignAtStart : String {
            doc /* The callsign read at startup, fixed for this run. */
        }
        attribute startsAgain : Boolean default false {
            doc /* Whether another run follows this one. */
        }
        bind shackLifePort.shackClosing = shackClosing;
        attribute shackInService : Boolean default false {
            doc /* The shared service signal for the radio controller and shack log. */
        }
        bind shackLog.shackInService = shackInService;
        bind radioController.shackInService = shackInService;
        bind settings.autoOnAtStations = ownStations.autoOn;
        bind settings.qsoActiveAtStations = ownStations.qso.aPrioriContext.qsoActive;
        bind settings.onAirAtStations = ownStations.transmit.onAir;
        bind settings.tuneOnAtStations = ownStations.transmit.tuneOn;
        bind settings.slicesOffered = radioController.slicesOffered;
        bind settings.hamlibRigs = radioController.hamlibRigs;
        bind settings.radioPlace = radioController.radioPlace;
        attribute startRefusal : ShackStartRefusal[0..1] {
            doc /* Absent unless startup was refused. */
        }
        attribute shackEndLimits : ShackEndLimits;
        attribute behaviorBaseline : BehaviorBaseline;
        attribute closeWaitOver : Boolean {
            doc /* The elapsed deadline for the radio controller's answer to ShackEnds. */
        }
        bind settings.selectedStrategies = ownStations.selectedStrategy;
        bind ownStations.operatingStrategies = settings.operatingStrategies;
        connection sliceAudio connect [1] radioController.sliceTwins.sliceAudioPort
            to [1] ownStations.receive.sliceAudioPort {
            doc /* Each slice twin supplies its OwnStation with audio, readiness and actual
                   DialFrequency. */
        }
        connection transmissionAudio connect [1..6] ownStations.transmit.transmissionAudioPort
            to [1] radioController.transmitterTwin.transmissionAudioPort {
            doc /* Transmit supplies the waveform or halt and receives notice of audio start and
                   end. */
        }
        connection transmitterSlice connect [1..6] ownStations.transmit.transmitterSlicePort
            to [1] radioController.transmitterTwin.transmitterSlicePort {
            doc /* An OwnStation requests and releases the shared transmitter and receives approval
                   with the split shift, refusal or withdrawal. */
        }
        connection transmitterStatus
            connect [1] radioController.transmitterTwin.transmitterStatusPort
            to [1] shackUI.transmitterStatusPort {
            doc /* Transmitter settings, readings, availability and faults go to the ShackUI, and
                   drive and power requests return. */
        }
        connection haltRequest connect [1] shackUI.haltRequestPort to [1] haltRequestPort {
            doc /* The ShackUI asks for a shack-wide halt. */
        }
        connection stationHaltRequest connect [1..6] ownStations.ui.controls.haltRequestPort
            to [1] haltRequestPort {
            doc /* A detached StationUI has the same halt as the ShackUI. */
        }
        connection radioHalt connect [1] radioController.radioHaltPort to [1] radioHaltPort {
            doc /* A reported cause follows a local halt at the radio. An operator request travels
                   the other way. */
        }
        connection emergencyHalt connect [1] emergencyHaltPort
            to [1..6] ownStations.emergencyHaltPort {
            doc /* The cause goes to every OwnStation, including those waiting for a slice. */
        }
        connection radioControllerUI connect [1] radioController.radioControllerPort
            to [1] shackUI.radioControllerPort {
            doc /* Radio and slice status go to the ShackUI, which returns the operator's answer
                   about a lost slice. */
        }
        connection shackLife connect [1] shackUI.shackLifePort to [1] shackLifePort {
            doc /* The UI sends confirmation and receives the closing state. */
        }
        connection bandChoice connect [1] ownStations.ui.controls.bandChoicePort
            to [1] radioController.sliceTwins.bandChoicePort {
            doc /* The slice twin takes a band or frequency choice and the request to switch the
                   attenuator, and reports its band, actual dial, attenuator, preamp, audio
                   availability, any refusal and a setting it could not restore. */
        }
        connection receiveShackTime connect [1] shackTime.receiveShackTimePort
            to [1..6] ownStations.receive.receiveShackTimePort {
            doc /* Each receive identifies its OwnStation when reporting timing or requesting a
                   correction. */
        }
        connection sliceTwinTime connect [1] shackTime.sliceTwinTimePort
            to [1..6] radioController.sliceTwins.sliceTwinTimePort {
            doc /* The slice twin dates audio samples by the uncorrected PC clock. */
        }
        connection txBegin connect [1] shackTime.txBeginPort
            to [1..6] ownStations.transmit.txBeginPort {
            doc /* Transmit needs the time and its condition together at the start of a period. */
        }
        connection stationMode connect [1] ownStations.slicePort
            to [1] radioController.sliceTwins.stationPort {
            doc /* Each slice twin reads the matching OwnStation's mode, activityInForce, Auto and
                   QSO state and supplies its band. */
        }
        connection stationSettings connect [1] settings.settingsPort
            to [1..6] ownStations.settingsPort {
            doc /* The OwnStation reads its record, retain switches and contest, and writes its
                   record by letter. */
        }
        connection radioControllerSettings connect [1] settings.settingsPort
            to [1] radioController.settingsPort {
            doc /* The controller reads radio, audio, frequency and slice settings and reports the
                   discovered radio, CAT place, SliceCount and transmitter settings to keep. */
        }
        connection qsoSettings connect [1] settings.settingsPort
            to [1..6] ownStations.qso.settingsPort {
            doc /* The QSO reads identity, exchange settings, Fox verifier address, strategies and
                   contests. */
        }
        connection rankingSettings connect [1] settings.settingsPort
            to [1..6] ownStations.ranking.settingsPort {
            doc /* Ranking reads the OwnStation's selection data. */
        }
        connection autoSettings connect [1] settings.settingsPort
            to [0..6] ownStations.auto.settingsPort {
            doc /* Auto reads the shared identity, strategies and contests. */
        }
        connection workedBefore connect [1] shackLog.workedBeforePort
            to [1..6] ownStations.ranking.workedBeforePort {
            doc /* Ranking reads records from the current callsign log. */
        }
        connection shackLogSettings connect [1] settings.settingsPort to [1] shackLog.settingsPort {
            doc /* The log reads the runDirectory, identity, contest, export and reporting
                   settings. */
        }
        connection logFiles connect [1] shackUI.logFilePort to [1] shackLog.logFilePort {
            doc /* The ShackUI requests exports and imports and receives files, outcomes and
                   unresolved log or upload problems. */
        }
        connection settingsShackTime connect [1] shackTime.shackTimePort
            to [1] settings.shackTimePort {
            doc /* The settings date the MostWantedList and contest selections by shack time. */
        }
        connection completedQSOs connect [1..6] ownStations.qso.completedQSOPort
            to [1] shackLog.completedQSOPort {
            doc /* The QSO supplies each CompletedQSO and serials sent, and receives the next serial
                   and the LoggedLast. */
        }
        connection autoJournal connect [0..6] ownStations.auto.journalPort to [1] autoJournalPort {
            doc /* Auto reports starts and waits with their reasons. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection qsoJournal connect [1..6] ownStations.qso.journalPort to [1] qsoJournalPort {
            doc /* The QSO reports each end of a QSO or a CQ and each call by 'CL-010-54'. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection transmitJournal connect [1..6] ownStations.transmit.journalPort
            to [1] transmitJournalPort {
            doc /* Transmit reports starts, messages and endings, including Tune. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection stationJournal connect [1..6] ownStations.journalPort to [1] stationJournalPort {
            doc /* The OwnStations report acts, outcomes and halts. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection audioJournal connect [1] radioController.transmitterTwin.journalPort
            to [1] audioJournalPort {
            doc /* The transmitter twin reports breaks in the sound. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection messagesHeard connect [1..6] ownStations.bandPicture.decodedMessagePort
            to [1] decodedMessagePort {
            doc /* The shack receives decoded messages for the journal. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection logAgain connect [1..6] ownStations.ui.controls.logAgainPort
            to [1] shackLog.logAgainPort {
            doc /* The controls request another delivery and receive outcomes, kept records and
                   target problems. */
        }
        connection dxCall connect [1..6] ownStations.ui.bandActivity.dxCallPort
            to [1] shackLog.dxCallPort {
            doc /* A click supplies the DXCall and stationLetter for the external log. */
        }
        connection stationReports connect [1..6] ownStations.bandPicture.stationReportsPort
            to [1] shackLog.stationReportsPort {
            doc /* The OwnStation supplies its status, decodes and notice to clear old decodes on a
                   band change. */
        }
        connection qsoShackTime connect [1] shackTime.shackTimePort
            to [1..6] ownStations.qso.shackTimePort {
            doc /* The QSO uses shack time for deadlines and contact times. */
        }
        connection shackTimeUI connect [1] shackTime.timeConditionPort
            to [1] shackUI.timeConditionPort {
            doc /* The ShackUI reads the time and synchronization together. */
        }
        connection receiveSettings connect [1] settings.settingsPort
            to [1..6] ownStations.receive.settingsPort {
            doc /* Receive reads the callsign and decoder settings. */
        }
        connection bandPictureSettings connect [1] settings.settingsPort
            to [1..6] ownStations.bandPicture.settingsPort {
            doc /* The band picture reads identity, radio and PSK Reporter settings. */
        }
        connection settingsUI connect [1] settings.settingsPort
            to [1..6] ownStations.ui.controls.settingsPort {
            doc /* The OwnStation's controls read settings and can select a contest and change
                   the view. */
        }
        connection shackSettingsUI connect [1] settings.settingsPort
            to [1] shackUI.settingsPort {
            doc /* The ShackUI reads settings, revisions and loading problems and receives answers
                   to operator changes. */
        }
        connection sharedProblems connect [1] shackUI.sharedProblemsPort
            to [1..6] ownStations.ui.controls.sharedProblemsPort {
            doc /* The controls of every OwnStation read the problems of the whole shack and ask for
                   the settings that clear one. */
        }
        connection shackLogShackTime connect [1] shackTime.shackTimePort
            to [1] shackLog.shackTimePort {
            doc /* The log uses shack time for exports and upload dates. */
        }

        exhibit state life {
            doc /* A session end during startup remains pending until startup ends. */
            entry; then startup;
            state startup {
                doc /* Waiting for the PC or for the result of the log read. */
            }
            state awaitingSettings {
                doc /* The page is available while the radio remains out of service. */
            }
            state inService {
                doc /* The shack can work with live slices. */
            }
            state ending {
                doc /* The OwnStations can still hand over their final changes. */
                entry action {
                    assign shackClosing := true;
                    send new ShutDownStation() to ownStations;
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
                doc /* The log has the last handover and the shack awaits completion
                       ('CL-005-09'). */
            }
            state ended {
                doc /* A new run follows only if startsAgain still holds. */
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
                accept when ownStations->forAll {
                    in ownStation : OwnStation; ownStation.inShutdown }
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
        doc /* The OwnStation must stop sending and end its QSO before reporting inShutdown. */
    }

    item def ShackEnds {
        doc /* The order to end goes to the radio controller at closing and to the log after
               the shutdown of the OwnStations. */
    }

    attribute def ShackEndLimits {
        doc /* How long the shack waits at its end for the RadioLink closed, of the
               TimeThatHasPassed. */
        attribute closeWaitMs : Integer = 2000;
    }

    enum def ShackStartRefusal {
        doc /* Why a start of the shack ended. */
        enum otherShack {
            doc /* A competing start yields to the running shack ('CL-005-22'). */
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
        doc /* The shack supplies the same cause to its OwnStations. */
        out item haltGiven : EmergencyHalt;
    }

    item def EmergencyHalt {
        attribute haltCause : HaltCause;
    }

    port def StationJournalPort {
        doc /* An OwnStation's acts and halts for the shack's journal ('CL-081-02'). */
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
            doc /* Present only on refusal, as given by the owner. */
        }
    }

    enum def ActOutcome {
        doc /* What came of an act given to a StationUI. */
        @BuildStatus { build = BuildProgress::built; }
        enum taken;
        enum refused {
            doc /* Also of a message that the OwnStation has not ('CL-003-08'). */
        }
        enum heldBack {
            doc /* Auto is on ('CL-039-35'). */
        }
        enum droppedAtHalt {
            doc /* An act that starts something, dropped at an emergency halt ('CL-008-20') or
                   because the OwnStation is in shutdown. */
        }
    }

    item def StationHalted {
        doc /* The reason an OwnStation halted its QSO and transmit. */
        @BuildStatus { build = BuildProgress::built; }
        attribute stationHalt : StationHalt;
        attribute haltCause : HaltCause[0..1] {
            doc /* Present with emergencyHalt alone. */
        }
    }

    enum def StationHalt {
        doc /* The halts an OwnStation gives ('CL-009-16', 'CL-011-04'). */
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
            doc /* The parties arrange this between themselves ('CL-012-02'). */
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
            doc /* The operator works the shared controls. */
        }
        connection operatorStations : OperatorLink connect [0..1] operator.uiPort
            to [*] shack.ownStations.ui.uiPort {
            doc /* Each OwnStation has its own operator controls. */
        }
        connection agentShack : AgentLink connect [0..1] agent.uiPort
            to [1] shack.shackUI.uiPort {
            doc /* The agent reaches shared controls through MCP. */
        }
        connection agentStations : AgentLink connect [0..1] agent.uiPort
            to [*] shack.ownStations.ui.uiPort {
            doc /* The agent reaches each OwnStation's controls through MCP. */
        }
        connection pcTime : PCTimeLink connect [1] pcClock.pcTimePort
            to [1] shack.shackTime.pcTimePort {
            doc /* The PC clock supplies the time of day. */
        }
        connection pcAudioEndpoints : PCAudioLink connect [1] pcAudio.pcAudioPort
            to [1] shack.settings.pcAudioPort {
            doc /* The settings request the PC's active AudioEndpoints. */
        }
        connection receiveAudio : SliceAudioLink connect [1] radio.slices.audioPacketPort
            to [1] shack.radioController.sliceTwins.audioPacketPort {
            doc /* Each slice supplies audio to its own twin. */
        }
        connection transmitAudio : TransmitterAudioLink
            connect [1] shack.radioController.transmitterTwin.audioFramePort
            to [1] radio.transmitter.audioFramePort {
            doc /* The transmitter twin supplies the radio's output audio. */
        }
        connection cat : CatLink connect [1] shack.radioController.catPort to [1] radio.catPort {
            doc /* One control link carries radio commands, status, key and release. */
        }
        assert constraint oneRadioWay {
            (cat istype FlexRadioAPI) == (receiveAudio istype DAX)
        }
        connection receptionReports : ReceptionReportLink
            connect [*] shack.ownStations.bandPicture.receptionReportPort
            to [1] pskReporter.receptionReportPort {
            doc /* Reception reports go to PSK Reporter. */
        }
        connection pskSpots : PSKSpotLink connect [1] pskReporter.pskSpotsPort
            to [*] shack.ownStations.bandPicture.pskSpotsPort {
            doc /* Spots from PSK Reporter identify who hears whom. */
        }
        connection externalLogMessages : ExternalLogLink connect [1] shack.shackLog.externalLogPort
            to [0..1] externalLog.externalLogPort {
            doc /* Each OwnStation has its own identity in the WSJT-X UDP protocol for logged QSOs,
                   status and decodes. */
        }
        connection foxVerification : FoxVerificationLink
            connect [*] shack.ownStations.qso.foxVerificationPort
            to [1] foxVerifier.foxVerificationPort {
            doc /* The QSO asks the Fox verifier to check a code. */
        }
        connection mostWantedList : MostWantedListLink connect [1] clubLog.mostWantedListPort
            to [1] shack.settings.mostWantedListPort {
            doc /* The settings request the MostWantedList from Club Log. */
        }
        connection countryFile : CountryFileLink connect [1] countryFiles.countryFilePort
            to [1] shack.settings.countryFilePort {
            doc /* The settings request the CountryFile. */
        }
        connection lotwUpload : LoTWUploadLink connect [1] shack.shackLog.lotwUploadPort
            to [1] lotw.lotwUploadPort {
            doc /* The shack log reaches LoTW through TQSL. */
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
        doc /* The BrowserPage uses HTTP for files and acts and a socket for UI values and events. */
        end operator : ~UIPort :>> farSide;
        end ui : UIPort :>> shackSide;
        attribute linkLimits : LinkLimits;
        attribute statusRule : StatusRule;
        attribute answerHeaders : AnswerHeaders;
        attribute socketProtocol : SocketProtocol;
        attribute clientBuild : ClientBuild;
        attribute sourceCommit : SourceCommit;
    }

    connection def AgentLink :> MCP {
        @ImplementedIn {
            module = "crates/shack/src/agent_link.rs; crates/shack/src/agent_link/tools.rs";
        }
        doc /* An agent reads UI values and requests acts through MCP on the same listener. */
        end agent : ~UIPort :>> farSide;
        end ui : UIPort :>> shackSide;
        attribute mcpEndpoint : MCPEndpoint;
        attribute protocolVersions : ProtocolVersions;
        attribute toolCatalog : ToolCatalog;
        attribute statusRule : StatusRule;
        attribute answerHeaders : AnswerHeaders;
    }

    attribute def MCPEndpoint {
        doc /* The shared listener's MCP endpoint and discovery hints. */
        attribute path : String = "/mcp";
        attribute bodyBytesMax : Integer = 65536;
        attribute serverName : String = "wsjt-rust" {
            doc /* The ProgramName. */
        }
        attribute ttlMs : Integer = 0;
        attribute cacheScope : String = "private";
    }

    attribute def ProtocolVersions {
        doc /* Supported versions in preference order, with initialize for handshake versions. */
        attribute modern : String = "2026-07-28";
        attribute handshake : String[2] ordered = ("2025-11-25", "2025-06-18");
    }

    attribute def ToolCatalog {
        doc /* The names of the agent link's tools and of their arguments ('CL-012-02'), but for
               the argument that names an OwnStation by its letter: its name stands as
               STATION_ARGUMENT in crates/shack/src/limits.rs. */
        attribute readTool : String = "wsjt_rust_read";
        attribute shackTool : String = "wsjt_rust_shack";
        attribute stationTool : String = "wsjt_rust_station";
        attribute viewArgument : String = "view";
        attribute requestArgument : String = "request";
        attribute bodyArgument : String = "body";
    }

    attribute def ToolResult {
        doc /* The agent receives the tool name, version, status (StatusRule) and result. */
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
        doc /* The BrowserPage opens /ws with the shack's origin and wsjt-rust.v1. Version 1 JSON
               messages begin with the one that gives version and build, then the opening state
               and values.whole. Settings and spectrum subscriptions carry an id for the reply,
               with spectrum detail per OwnStation and one open tab of Settings. The message with
               the time gives currentTimeMs and available periodGonePct values. Missing progress
               stays unknown. Another message names by its letter an OwnStation that has ended.
               Heartbeats count towards the page's silence limit. Thin rows follow thinRowMs and
               slow readers can lose older rows. */
        @FollowsSource { reference = "RFC 6455; RFC 4648 section 4"; }
        attribute silentMs : Integer = 15000;
        attribute thinRowMs : Integer = 2000;
    }

    part def OwnStation {
        @ImplementedIn {
            module = "crates/shack/src/own_station.rs; crates/shack/src/program/own_station.rs; "
                + "crates/shack/src/program/own_station/ends.rs";
        }
        attribute letter : String {
            doc /* The OwnStation's letter, A to F: the letter of the slice that attaches to it. */
        }
        attribute operatingMode : OperatingMode {
            doc /* The mode shared by this OwnStation's parts. */
        }
        attribute record : StationRecord {
            doc /* The values sent to the settings under this letter ('CL-045-01'). */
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
        bind record.ignoreList = ranking.ignoreList;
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
            doc /* The selection remains while a contest takes precedence ('CL-063-03'). */
        }
        attribute operatingStrategies : OperatingStrategy[*] ordered;
        port strategySelectionPort : StrategySelectionPort;
        bind strategySelectionPort.selectedStrategy = selectedStrategy;
        bind ranking.selectedStrategy = selectedStrategy;
        bind auto.selectedStrategy = selectedStrategy;
        bind qso.selectedStrategy = selectedStrategy;
        attribute band : String[0..1] {
            doc /* The slice twin supplies the band, absent until known. */
        }
        bind band = slicePort.band;
        bind ranking.band = band;
        bind ranking.operatingMode = operatingMode;
        bind auto.operatingMode = operatingMode;
        bind ranking.otherCallsign = qso.aPrioriContext.otherCallsign;
        bind ranking.left = qso.left;
        bind ranking.waitingCallers = qso.waitingCallers;
        bind ui.controls.retryPauses = ranking.retryPauses;
        attribute autoOn : Boolean default false {
            doc /* Auto belongs to this run alone. */
        }
        attribute offReason : OffReason[0..1] {
            doc /* Absent before the first switch off and while Auto is on. */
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
            doc /* The QSO sets the last transmission start in shack time for receive, absent
                   before the first. */
        }
        attribute previousRr73Ms : Integer[0..1] {
            doc /* The OwnStation keeps the last qualifying RR73 time for the next QSO ('CL-010-12'),
                   absent before the first. */
        }
        attribute foxVerifiedMinuteMs : Integer[0..1] {
            doc /* The UTC minute of the last verified Fox, absent before verification and when
                   the Hound ends. */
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
            doc /* Optional power in watts for the log, a positive decimal of at most 16
                   characters. */
        }
        attribute propagationMode : String[0..1] {
            doc /* Optional ADIF propagation mode in capitals. */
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
                ? (if not operatingMode.properties.hasHound
                    and settingsPort.selectedContest.contestSpecialActivity == Activity::hound
                    ? Activity::none else settingsPort.selectedContest.contestSpecialActivity)
                else if not operatingMode.properties.hasHound
                    and specialActivity == Activity::hound
                ? Activity::none else specialActivity)
        }
        bind qso.activityInForce = activityInForce;
        bind receive.activityInForce = activityInForce;
        bind auto.activityInForce = activityInForce;
        bind ranking.activityInForce = activityInForce;
        bind slicePort.activityInForce = activityInForce;
        attribute transmitAllowed : Boolean;
        bind receive.transmitAllowed = transmitAllowed;
        bind transmit.transmitAllowed = transmitAllowed;
        attribute inShutdown : Boolean default false {
            doc /* The shack waits for this signal before ending the log. */
        }
        port emergencyHaltPort : ~EmergencyHaltPort;
        port journalPort : StationJournalPort {
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute emergencyHaltCause : HaltCause[0..1] {
            doc /* The controls show the cause until the OwnStation may transmit again. */
        }
        bind ui.controls.emergencyHaltCause = emergencyHaltCause;
        bind qso.emergencyHaltCause = emergencyHaltCause;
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
        bind bandPicture.stationStatus.messageToSend = qso.nextMessage;
        bind ui.bandActivity.stationLetter = letter;
        bind ui.controls.sliceLive = receive.sliceAudioPort.sliceLive;
        attribute transmitCondition : TransmitCondition {
            doc /* Permission to transmit and the reason when withheld. */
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
        bind ui.rxFrequency.band = band;
        bind ui.rxFrequency.currentTimeMs = receive.receiveShackTimePort.currentTimeMs;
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
            doc /* One QSO part stays with the OwnStation across contacts. */
        }
        part transmit : Transmit;
        part auto : Auto[0..1];
        part ranking : Ranking;
        part manualSelector : ManualSelector;
        part ui : StationUI;
        connection decodedMessages connect [1] receive.decodingPort
            to [1] bandPicture.decodingPort {
            doc /* Receive reports decodes, completed periods, source changes and readiness. */
        }
        connection qsoBandPicture connect [1] bandPicture.decodedMessagePort
            to [1] qso.decodedMessagePort {
            doc /* The band picture passes decodes and period endings to the QSO. */
        }
        connection uiBandPicture connect [1] bandPicture.rxFrequencyPort
            to [1] ui.rxFrequency.rxFrequencyPort {
            doc /* Rx Frequency receives messages, source changes, hearing and reporting status. */
        }
        connection freeSlots connect [1] receive.freeSlotsPort to [0..1] auto.freeSlotsPort {
            doc /* Receive supplies Auto with readiness and free slots. */
        }
        connection autoTxOffset connect [0..1] auto.txOffsetPort to [1] transmit.autoTxOffsetPort {
            doc /* Auto reads and requests the Tx offset. */
        }
        connection qsoReceive connect [1] qso.qsoReceivePort to [1] receive.qsoReceivePort {
            doc /* The QSO supplies decoder context and requests Rx offset changes. Receive
                   returns frequency, slice and slot data. */
        }
        connection hashedCallsigns connect [1] receive.hashedCallsignsPort
            to [1] transmit.hashedCallsignsPort {
            doc /* Receive shares callsigns and slice status and learns the text packed by
                   transmit. */
        }
        connection strategySelection connect [1] ui.controls.strategySelectionPort
            to [1] strategySelectionPort {
            doc /* Controls request strategy, activity, exchange and log field changes and receive
                   any refusal. */
        }
        connection manualChoice connect [1] ui.bandActivity.manualChoicePort
            to [1] manualSelector.manualChoicePort {
            doc /* Manual choices from Band Activity return a refusal if the start fails. */
        }
        connection autoChoice connect [1] ui.bandActivity.autoChoicePort
            to [0..1] auto.bandActivityChoicePort {
            doc /* Auto takes the operator's choice or returns a refusal. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection manualCQ connect [1] ui.controls.manualCQPort
            to [1] manualSelector.manualCQPort {
            doc /* The manual selector takes a CQ request and returns any refusal. */
        }
        connection rxFrequencyChoice connect [1] ui.rxFrequency.manualChoicePort
            to [1] manualSelector.rxFrequencyChoicePort {
            doc /* Rx Frequency gives the manual selector the chosen message. */
        }
        connection rxFrequencyAutoChoice connect [1] ui.rxFrequency.autoChoicePort
            to [0..1] auto.rxFrequencyChoicePort {
            doc /* Rx Frequency gives Auto the chosen message. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection rxFrequencyRanking connect [1] ranking.rxFrequencyRankingPort
            to [1] ui.rxFrequency.rankingPort {
            doc /* Ranking supplies the ranked message for each displayed decode. */
        }
        connection waterfallRanking connect [1] ranking.waterfallRankingPort
            to [1] ui.waterfall.rankingPort {
            doc /* Ranking supplies the ranked message for each decoded message. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection ownTransmissions connect [1] transmit.sentMessagePort
            to [1] ui.rxFrequency.sentMessagePort {
            doc /* Transmit supplies messages sent by this OwnStation. */
        }
        connection rankingUI connect [1] ranking.rankingPort to [1] ui.bandActivity.rankingPort {
            doc /* Band Activity receives ranked messages, lists and alerts and requests changes
                   to alerts and the ignore list. */
        }
        connection autoSwitch connect [1] ui.controls.autoPort to [1] autoPort {
            doc /* The controls request Auto and read its switch and off reason. */
        }
        connection autoStatus connect [0..1] auto.autoStatusPort to [1] ui.controls.autoStatusPort {
            doc /* Auto reports its wait, its CQ pause and its choice of a Tx offset. */
        }
        connection modeChoice connect [1] ui.controls.operatingModePort to [1] operatingModePort {
            doc /* The controls read and request the OwnStation's mode. */
        }
        connection qsoHalt connect [1] ui.controls.haltQSOPort to [1] qso.haltQSOPort {
            doc /* Controls can halt the QSO, give it Tx=Rx and read its progress and outcome. */
        }
        connection receiveWaterfall connect [1] receive.receiveWaterfallPort
            to [1] ui.waterfall.receiveWaterfallPort {
            doc /* Receive supplies spectrum, level, free slots and readiness and accepts Rx
                   offset choices. */
        }
        connection transmitWaterfall connect [1] transmit.waterfallTxOffsetPort
            to [1] ui.waterfall.txOffsetPort {
            doc /* The waterfall reads and requests the Tx offset. */
        }
        connection freeSlotMove connect [1] ui.waterfall.freeSlotMovePort
            to [1] qso.freeSlotMovePort {
            doc /* The QSO receives Free and can report that no slot is free. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection tune connect [1] ui.controls.tunePort to [1] transmit.tunePort {
            doc /* Controls request Tune or LevelFinding and receive progress and refusals. */
        }
        connection qsoTransmit connect [1] qso.messageToSendPort
            to [1] transmit.messageToSendPort {
            doc /* The QSO supplies messages, parity and offset requests and receives offset and
                   transmission events. */
        }
        connection rankingBandPicture connect [1] bandPicture.bandPicturePort
            to [1] ranking.bandPicturePort {
            doc /* Ranking receives decodes, period and source changes, readiness and hearing
                   reports. */
        }
        connection autoRanking connect [1] ranking.rankedListPort to [0..1] auto.rankedListPort {
            doc /* Auto receives the ranked list. */
        }
        connection qsoRanking connect [1] ranking.rankedListPort to [1] qso.rankedListPort {
            doc /* The QSO receives the ranked list. */
            @BuildStatus { build = BuildProgress::built; }
        }
        connection autoStart connect [0..1] auto.startPort to [1] qso.startPort {
            doc /* Auto requests a call or CQ and receives QSO progress, refusals and endings. */
        }
        connection manualStart connect [1] manualSelector.startPort to [1] qso.startPort {
            doc /* The manual selector requests a call or CQ and receives start refusals. */
        }

        exhibit state life {
            entry; then running;
            state running {
                entry; then startup;
                state startup {
                    doc /* The slice is not live. */
                }
                state receive {
                    doc /* The slice is live without permission to transmit. */
                }
                state transmit {
                    doc /* The OwnStation permits transmission. Transmit determines its start. */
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
            state shutdown {
                doc /* Terminal for this OwnStation. */
                entry assign inShutdown := true;
            }

            transition shutDown first running
                accept ShutDownStation
                do send new HaltQSO() to qso
                then shutdown;
        }
    }
}
