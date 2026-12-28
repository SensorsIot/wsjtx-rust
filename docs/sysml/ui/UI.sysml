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
        doc /* Written from the UI's side: each value it shows goes out as its owner gives it,
               with every change; the operator's acts come in, each a request to the owner of
               what it acts on, and the owner's answer goes out. The operator and the agent use
               the conjugate. */
        out attribute shownValue[0..*] {
            doc /* A value the UI shows, as its owner gives it, by its name of 'CL-003-08'. */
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
               placed as a tab or, detached, as its own window; and the shack's own controls. It
               places the StationUIs and has no connection to them. */
        port haltRequestPort : HaltRequestPort;
        port shackLifePort : ShackLifePort;
        port transmitterStatusPort : ~TransmitterStatusPort;
        port timeConditionPort : ~TimeConditionPort;
        port logFilePort : ~LogFilePort;
        port settingsPort : ~SettingsPort;
        port radioControllerPort : ~RadioControllerPort;
    }

    part def StationUI :> UI {
        part bandActivity : BandActivity;
        part rxFrequency : RxFrequency;
        part waterfall : Waterfall;
        part controls : Controls;
        attribute screenLayout : ScreenLayout;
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
        attribute currentTimeMs : Integer {
            doc /* The shack time. */
        }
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
        attribute freeSlotMarks : FreeSlotMarks;
        attribute displayLevels : DisplayLevels;
        attribute rxTxStrip : RxTxStrip;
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
        attribute retryPauses : RetryPause[0..*];
        attribute emergencyHaltCause : HaltCause[0..1];
        attribute sliceLive : Boolean;
        attribute activityInForce : Activity;
        attribute stationLetter : String;
        attribute onAir : Boolean;
        attribute houndVerified : Boolean;
        attribute transmitCondition : TransmitCondition;
        attribute txLine : TxLine;
        attribute messageLines : MessageLines;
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

    attribute def ScreenLayout {
        doc /* The window sizes of 'CL-010-16', in CSS pixels. */
        attribute minWidthPx : Integer = 1366;
        attribute minHeightPx : Integer = 800;
        attribute phoneWidthPx : Integer = 360;
        attribute fullSizeWidthPx : Integer = 2560;
        attribute fullSizeHeightPx : Integer = 1372;
    }

    attribute def TxLine {
        doc /* The texts of the transmit line ('CL-111-04'). */
        attribute on : String = "Tx on";
        attribute onAuto : String = "Tx on · Auto";
        attribute off : String = "Tx off";
        attribute halted : String = "Tx off · halted · <cause>";
        attribute sliceNotLive : String = "Tx off · slice not live";
    }

    attribute def MessageLines {
        doc /* The time of 'CL-050-05'. */
        attribute loggedSeconds : Integer = 8;
    }

    attribute def RxFrequencyRows {
        doc /* The most rows of Rx Frequency a BrowserPage is given when its socket opens
               ('CL-003-08', 'CL-050-09'). */
        attribute atOpening : Integer = 50;
    }

    attribute def FreeSlotMarks {
        doc /* The bars of the free slots ('CL-006-08'), in CSS pixels. */
        attribute barHeightPx : Integer = 8;
    }

    attribute def DisplayLevels {
        doc /* The values of 'CL-054-02'. */
        attribute referenceDbfs : Integer = -85;
        attribute speedStep : Real = 0.5;
    }

    attribute def RxTxStrip {
        doc /* The steps of the strip ('CL-050-01'), in Hz. */
        attribute stepHz : Integer = 1;
        attribute shiftStepHz : Integer = 10;
    }
}
