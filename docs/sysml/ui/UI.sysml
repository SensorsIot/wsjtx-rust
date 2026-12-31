package WsjtRustUI {
    doc /* The UIs: the ShackUI, and the StationUI of each station with its parts. */
    private import ScalarValues::Boolean;
    private import ScalarValues::Integer;
    private import ScalarValues::String;
    private import ScalarValues::Real;
    private import WstxMarks::*;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustSettings::DisplaySettings;
    private import WsjtRustSettings::WantedEntry;
    private import WsjtRustQSO::QSO::Activity;
    private import WsjtRustQSO::QSO::FoxVerificationResult;
    private import WsjtRustRanking::RankedMessagePort;
    private import WsjtRustTransmit::SentMessagePort;
    private import WsjtRustQSO::HaltQSOPort;
    private import WsjtRustQSO::FreeSlotMovePort;
    private import WsjtRustSettings::OperatingModePort;
    private import WsjtRustSettings::StrategySelectionPort;
    private import WsjtRustReceive::ReceiveWaterfallPort;
    private import WsjtRustShackTime::TimeConditionPort;
    private import WsjtRustTransmit::TunePort;
    private import WsjtRustTransmit::TxOffsetPort;
    private import WsjtRustRadioController::TransmitterStatusPort;
    private import WsjtRustRadioController::BandChoicePort;
    private import WsjtRustRadioController::RadioControllerPort;
    private import WsjtRustRadioController::HaltCause;
    private import WsjtRustRadioController::RadioNotReady;
    private import WsjtRustRadioController::LevelWarning;
    private import WsjtRustRanking::RankingPort;
    private import WsjtRustRanking::RetryPause;
    private import WsjtRustManualSelector::ManualChoicePort;
    private import WsjtRustManualSelector::ManualCQPort;
    private import WsjtRustBandPicture::RxFrequencyPort;
    private import WsjtRustBandPicture::SpotReceiver;
    private import WsjtRustAuto::AutoStatusPort;
    private import WsjtRustShackLog::LogFilePort;
    private import WsjtRustShackLog::LogAgainPort;
    private import WsjtRustShackLog::DXCallPort;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustUIRequirements::ShackSettingsSection;

    abstract part def UI {
        @ImplementedIn {
            module = "crates/ui/src/lib.rs; crates/ui/src/flows.rs; crates/ui/src/form.rs; "
                + "crates/ui/src/form/message.rs; crates/ui/src/form/read.rs; "
                + "crates/ui/src/form/written.rs; crates/ui/src/limits.rs; "
                + "crates/ui/src/neighbours.rs; crates/ui/src/page.rs; crates/ui/src/part.rs; "
                + "crates/ui/src/part/shown.rs; crates/ui/src/port.rs; crates/ui/page/index.html; "
                + "crates/ui/page/page.css; crates/ui/page/asking.mjs; crates/ui/page/dom.mjs; "
                + "crates/ui/page/licence.mjs; crates/ui/page/link.mjs; crates/ui/page/lists.mjs; "
                + "crates/ui/page/main.mjs; crates/ui/page/page.mjs; crates/ui/page/shack_ui.mjs; "
                + "crates/ui/page/station_ui.mjs; crates/ui/page/waterfall.mjs; "
                + "crates/ui/page/words.mjs";
        }
        doc /* What the operator sees and works the shack in: the ShackUI or a StationUI. */
        port uiPort : UIPort;
    }

    port def UIPort {
        doc /* Written from the UI's side: each value goes out as its owner gives it, with every
               change; the operator's acts come in, each a request to the owner of
               what it acts on, and the owner's answer goes out. The operator and the agent use
               the conjugate. */
        out attribute shownValue[0..*] {
            doc /* A value the UI shows the operator or gives the agent alone, as its owner gives
                   it, by its name of 'CL-003-08'. */
        }
        in item act {
            doc /* An act of the operator, by its name of 'CL-003-08', which the UI gives its owner
                   as a request. */
        }
        out item actAnswer {
            doc /* The owner's answer to an act: taken, or refused with its reason. */
        }
    }

    part def ShackUI :> UI {
        doc /* The shack's frame: a tab for each active station, tab A always, each StationUI
               placed as a tab or, detached, as its own window; and the shack's own controls. */
        port haltRequestPort : HaltRequestPort;
        port shackLifePort : ShackLifePort;
        port transmitterStatusPort : ~TransmitterStatusPort;
        port timeConditionPort : ~TimeConditionPort;
        port logFilePort : ~LogFilePort;
        port settingsPort : ~SettingsPort;
        port radioControllerPort : ~RadioControllerPort;
        port sharedProblemsPort : SharedProblemsPort {
            @BuildStatus { build = BuildProgress::planned; }
        }
    }

    port def SharedProblemsPort {
        doc /* Written from the ShackUI's side: the problems of the whole shack go out, and the
               request for the settings that clear one comes in. The controls use the conjugate. */
        @BuildStatus { build = BuildProgress::planned; }
        out attribute sharedProblems : SharedProblem[0..*] ordered {
            doc /* The current problems of the radio and its transmitter, of shack time, of the
                   log, its files and uploads, and of loading the settings, errors first; empty
                   while there is none. */
        }
        in item showSettings : ShowSettings;
    }

    attribute def SharedProblem {
        doc /* One problem of the whole shack. */
        @BuildStatus { build = BuildProgress::planned; }
        attribute isError : Boolean {
            doc /* False for a warning. */
        }
        attribute reason : String {
            doc /* What its owner reports, for linkMissing with any retry delay. */
        }
        attribute radioNotReady : RadioNotReady[0..1] {
            doc /* The reason of the transmitter twin that this problem tells, each reason a
                   problem of its own; absent for any other problem. */
        }
        attribute levelWarning : LevelWarning[0..1] {
            doc /* The warning of the transmitter twin that this problem tells; absent for any
                   other problem. */
        }
        attribute settingsSection : ShackSettingsSection[0..1] {
            doc /* The section of Settings that clears the problem; absent where none does. */
        }
    }

    item def ShowSettings {
        doc /* The operator pressed a problem that a setting clears. */
        @BuildStatus { build = BuildProgress::planned; }
        attribute settingsSection : ShackSettingsSection;
    }

    part def StationUI :> UI {
        part bandActivity : BandActivity;
        part rxFrequency : RxFrequency;
        part waterfall : Waterfall;
        part controls : Controls;
        bind controls.activityInForce = bandActivity.activityInForce;
        bind bandActivity.displaySettings = controls.settingsPort.displaySettings;
        bind bandActivity.wantedList = controls.settingsPort.wantedList;
        bind bandActivity.wantedListRevision = controls.settingsPort.wantedListRevision;
        bind rxFrequency.displaySettings = controls.settingsPort.displaySettings;
        bind waterfall.displaySettings = controls.settingsPort.displaySettings;
    }

    part def BandActivity {
        port rankingPort : ~RankingPort;
        port manualChoicePort : ManualChoicePort;
        port autoChoicePort : ManualChoicePort;
        port dxCallPort : DXCallPort;
        attribute stationLetter : String;
        attribute operatingMode : OperatingMode;
        attribute band : String[0..1];
        attribute activityInForce : Activity;
        attribute autoOn : Boolean;
        attribute displaySettings : DisplaySettings;
        attribute wantedList : WantedEntry[0..*] ordered;
        attribute wantedListRevision : Integer;
        attribute foxVerificationResult : FoxVerificationResult[0..*] ordered;
        attribute heardByReceivers : SpotReceiver[0..*];
    }

    part def RxFrequency {
        port rxFrequencyPort : ~RxFrequencyPort;
        port rankingPort : ~RankedMessagePort;
        port sentMessagePort : ~SentMessagePort;
        port manualChoicePort : ManualChoicePort;
        port autoChoicePort : ManualChoicePort;
        attribute autoOn : Boolean;
        attribute displaySettings : DisplaySettings;
        attribute rxFrequencyRows : RxFrequencyRows;
    }

    part def Waterfall {
        port receiveWaterfallPort : ~ReceiveWaterfallPort;
        port txOffsetPort : ~TxOffsetPort;
        port freeSlotMovePort : FreeSlotMovePort;
        attribute operatingMode : OperatingMode;
        attribute band : String[0..1];
        attribute autoOn : Boolean;
        attribute displaySettings : DisplaySettings;
        attribute displayLevels : DisplayLevels;
    }

    part def Controls {
        port haltQSOPort : HaltQSOPort;
        port operatingModePort : ~OperatingModePort;
        port strategySelectionPort : ~StrategySelectionPort;
        port tunePort : ~TunePort;
        port haltRequestPort : HaltRequestPort;
        port manualCQPort : ManualCQPort;
        port autoPort : ~AutoPort;
        port autoStatusPort : ~AutoStatusPort;
        port logAgainPort : ~LogAgainPort;
        port settingsPort : ~SettingsPort;
        port bandChoicePort : ~BandChoicePort;
        port sharedProblemsPort : ~SharedProblemsPort {
            @BuildStatus { build = BuildProgress::planned; }
        }
        attribute retryPauses : RetryPause[0..*];
        attribute emergencyHaltCause : HaltCause[0..1];
        attribute sliceLive : Boolean;
        attribute activityInForce : Activity;
        attribute stationLetter : String;
        attribute onAir : Boolean;
        attribute houndVerified : Boolean;
        attribute transmitCondition : TransmitCondition;
    }

    port def ShackLifePort {
        doc /* Written from the ShackUI's side: the confirmed closing, by which the operator stops
               the shack, goes out; whether the shack closes comes in. The shack uses the
               conjugate. */
        in attribute shackClosing : Boolean;
        out item shackCloseAnswer : ShackCloseAnswer {
            doc /* The operator's confirmed closing. */
        }
    }

    item def ShackCloseAnswer {
        doc /* The operator has asked in the ShackUI to stop the shack and has said yes to the
               page's question ('CL-010-31'); it is given only on yes. */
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
        doc /* Whether a station may transmit and why not. */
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

    attribute def RxFrequencyRows {
        doc /* The most rows of Rx Frequency a BrowserPage is given when its socket opens
               ('CL-003-08', 'CL-050-09'). */
        attribute atOpening : Integer = 50;
    }

    attribute def DisplayLevels {
        doc /* The increment accepted by settings for waterfall speed. */
        attribute speedStep : Real = 0.5;
    }
}
