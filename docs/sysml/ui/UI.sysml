package WstxUI {
    doc /* The UIs: the ShackUI, and the StationUI of each station with its parts. */
    private import ScalarValues::Boolean;
    private import ScalarValues::Integer;
    private import ScalarValues::String;
    private import ScalarValues::Real;
    private import WstxSettings::OperatingMode;
    private import WstxSettings::DisplaySettings;
    private import WstxQSO::QSO::Activity;
    private import WstxQSO::QSO::FoxCheckResult;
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
    private import WstxShack::HaltRequestPort;
    private import WstxShack::ShackLifePort;
    private import WstxRadioController::RadioControllerPort;
    private import WstxShack::HaltCause;
    private import WstxShack::AutoPort;
    private import WstxShack::TransmitCondition;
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
            doc /* A value the UI shows, as its owner gives it. */
        }
        in item act {
            doc /* An act of the operator, which the UI gives its owner as a request. */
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
        attribute foxVerificationResult : FoxCheckResult[0..1];
    }

    part def RxFrequency {
        port rxFrequencyPort : ~RxFrequencyPort;
        port rankingPort : ~RankedMessagePort;
        port sentMessagePort : ~SentMessagePort;
        port manualChoicePort : ManualChoicePort;
        attribute operatingMode : OperatingMode;
        attribute autoOn : Boolean;
        attribute displaySettings : DisplaySettings;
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
        attribute stationLetter : String;
        attribute onAir : Boolean;
        attribute houndVerified : Boolean;
        attribute transmitCondition : TransmitCondition;
        attribute txLine : TxLine;
        attribute messageLines : MessageLines;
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
