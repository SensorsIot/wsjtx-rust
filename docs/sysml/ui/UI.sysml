package WstxUI {
    doc /* The UIs: the ShackUI, and the StationUI of each station with its parts. */
    private import ScalarValues::Boolean;
    private import ScalarValues::Integer;
    private import ScalarValues::String;
    private import ScalarValues::Real;
    private import WstxSettings::OperatingMode;
    private import WstxSettings::DisplaySettings;
    private import WstxQSO::QSO::Activity;
    private import WstxQSO::QSO::FoxVerificationResult;
    private import WstxRanking::RankedMessagePort;
    private import WstxTransmit::SentMessagePort;
    private import WstxQSO::HaltQSOPort;
    private import WstxSettings::OperatingModePort;
    private import WstxSettings::StrategySelectionPort;
    private import WstxReceive::ReceiveWaterfallPort;
    private import WstxShackTime::TimeConditionPort;
    private import WstxTransmit::TunePort;
    private import WstxTransmit::TxOffsetPort;
    private import WstxRadioController::TransmitterStatusPort;
    private import WstxRadioController::BandChoicePort;
    private import WstxRadioController::RadioControllerPort;
    private import WstxRadioController::HaltCause;
    private import WstxRanking::RankingPort;
    private import WstxManualSelector::ManualChoicePort;
    private import WstxManualSelector::ManualCQPort;
    private import WstxBandPicture::RxFrequencyPort;
    private import WstxAuto::AutoStatusPort;
    private import WstxShackLog::LogFilePort;
    private import WstxShackLog::LogAgainPort;
    private import WstxShackLog::DXCallPort;
    private import WstxSettings::SettingsPort;

    abstract part def UI {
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
        bind rxFrequency.displaySettings = controls.settingsPort.displaySettings;
        bind waterfall.displaySettings = controls.settingsPort.displaySettings;
    }

    part def BandActivity {
        port rankingPort : ~RankingPort;
        port manualChoicePort : ManualChoicePort;
        port dxCallPort : DXCallPort;
        attribute stationLetter : String;
        attribute operatingMode : OperatingMode;
        attribute band : String[0..1];
        attribute activityInForce : Activity;
        attribute autoOn : Boolean;
        attribute displaySettings : DisplaySettings;
        attribute foxVerificationResult : FoxVerificationResult[0..1];
    }

    part def RxFrequency {
        port rxFrequencyPort : ~RxFrequencyPort;
        port rankingPort : ~RankedMessagePort;
        port sentMessagePort : ~SentMessagePort;
        port manualChoicePort : ManualChoicePort;
        attribute operatingMode : OperatingMode;
        attribute autoOn : Boolean;
        attribute displaySettings : DisplaySettings;
        attribute rxFrequencyRows : RxFrequencyRows;
    }

    part def Waterfall {
        port receiveWaterfallPort : ~ReceiveWaterfallPort;
        port txOffsetPort : ~TxOffsetPort;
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
        attribute minHeightPx : Integer = 768;
        attribute phoneWidthPx : Integer = 360;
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
