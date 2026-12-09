package WstxLowerPanel {
    private import ScalarValues::*;
    private import WstxBrowserClientPart::BrowserClient;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* Below the QSO pane: the control panel and the error field. */

    requirement <'CL-037-01'> 'The control panel' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST offer the QSO's own values below the QSO pane, of
             its width, each showing the value of its view only.
             'DX Call' and 'DX Grid' with 'Generate' (WstxQsoControl::EnterCallsign) and 'Call':
             Call and Enter in either field give WstxQsoControl::CallEnteredStation, whether a
             QSO is in progress or not; what it does then stands in
             WstxQsoTransmit::'CL-111-02'. 'Report' in dB
             (WstxQsoControl::SetSignalReport). 'Auto Seq' (WstxQsoControl::QSOShared::autoSeq,
             saved by saveShack as a direct control of WstxSettings::'CL-227-01'). 'Call 1st'
             shows WstxQsoControl::QSOStatus::callFirst; a change gives
             WstxQsoControl::SetCallFirst and, once that is accepted, the save of
             QSOShared::callFirst by saveShack as a direct control of WstxSettings::'CL-227-01',
             so that the choice applies at the next station start; a SetCallFirst refused or
             whose answer does not come saves nothing. 'Hold Tx Freq' shows
             WstxQsoControl::QSOStatus::holdTx ('Hold', directly beside the Tx field, where the
             label does not fit at ScreenLayout::phoneWidthPx); a change gives
             WstxQsoControl::SetHoldTx and, once that is accepted, the save of
             QSOShared::holdTx by saveShack as a direct control of WstxSettings::'CL-227-01', so
             that the choice applies at the next station start; a SetHoldTx refused or whose
             answer does not come saves nothing. The Tx period 'Even / 1st' or 'Odd / 2nd'
             (WstxQsoControl::SetPeriodParity). Call, Enter and Generate with an empty DX Call
             send nothing; the result line says 'Enter a DX call first'.
             The QSO pane, the control panel and the error field stand in one column at every
             width and fit the screen of ScreenLayout's minimum.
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

    verification <'TC-037-001'> 'The DX fields and the values below the pane' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def PanelControl {
            enum callOrEnter; enum generate; enum signalReport; enum autoSeq; enum callFirst;
            enum holdTx; enum txPeriod;
        }
        enum def WindowSize { enum wide; enum phone; }
        in control : PanelControl default PanelControl::callOrEnter {
            ref varies :> browser.operator.input; }
        in window : WindowSize default WindowSize::wide {
            ref varies :> browser.operator.window.widthPx;
            ref variesToo :> browser.operator.window.heightPx; }
        objective { verify 'CL-037-01'; }
    }

    requirement <'CL-037-02'> 'The error field' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST list in a small block below the control panel only the
             problems that apply now and that the operator must act on, each with its severity
             (EntrySeverity) and the time this page first saw it apply.
             Each entry of ErrorEntry that applies shows its text with 'since HH:MM' (UTC); an
             entry goes by itself when its problem clears; there is no history and no
             acknowledgement; with none the block shows 'No problems'. The block scrolls inside
             and never moves the control panel.
             A click on an entry opens Settings at the section that contains what it names
             (WstxSettings::SettingsSection): radioNotReady, radioPortNotClosed, swrFault,
             audioFault, txRefused, alcHigh, poLow, swrHigh, audioUnavailable, levelLow and
             levelHigh open radio; clockOff, clockWarning, captureWarning, selectionFailed and
             selectionCancelled open advanced; nativeNotReady opens flex;
             noContinent opens station; logUnavailable, logBlocked and logGivenUp open files;
             udpTargetError and receptionReportLost open destinations; stationUpdated and
             dataNotUnderstood load the page again; linkLost and every other entry, decodingLate
             among them, open advanced.
             From a loss of the link until it is connected again only linkLost shows.
             The station is halted while WstxTransmitControl::TransmitStatus::faultMode
             (WstxRequirements::'FR-029'). The error field is the one place that says why and
             how the halt ends: the entry of each cause that applies - swrFault, audioFault (an
             AudioEndpoint or the session of a FlexRadio), radioNotReady with a fault while
             WstxKeying::RadioReadiness::condition is blocked,
             radioPortNotClosed - says its end: a Tune tone that runs clean for swrFault; a Tune
             or a save of this station's settings, each of which tries again, for audioFault and
             a radio fault; a new start of the station for radioPortNotClosed. Meanwhile Tune is
             red (WstxQsoPane::'CL-037-04') and AutoOperation's line says that it stopped
             (WstxQsoPane::'CL-039-31').
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    enum def EntrySeverity {
        doc /* error: something the station cannot do until the operator acts. warn: it
             works, worse than it should. */
        enum error;
        enum warn;
    }
    enum def ErrorEntry {
        doc /* The entries of the error field, in the order shown; each literal its source,
             its severity and its text. */
        enum linkLost {
            doc /* WstxOperatingScreen::Link from a loss until connected again; error;
                 'Station connection lost · reconnecting'. */ }
        enum radioNotReady {
            doc /* One entry for each of WstxKeying::RadioReadiness::reasons but notClosed
                 (radioPortNotClosed), in RadioReason's order; error; 'Radio not ready · <reason
                 in words>', for pttFault with ': <pttFailure in words>', for settingsNotAsSet
                 with ': <the names of WstxRadioControl::RadioStatus::held not as set>', for
                 linkLost with ' · reconnecting', and ' · station halted · press Tune or save
                 the settings to try again' while RadioReadiness::condition is blocked. */ }
        enum radioPortNotClosed {
            doc /* WstxKeying::RadioReadiness::reasons with notClosed; error; 'Radio port did
                 not close · station halted · start the station again'. */ }
        enum swrFault {
            doc /* WstxTransmitControl::TxLevelStatus::warnings or TransmitStatus::reason
                 swrFault; error; the text of WstxStationCommands::RefusalMessages::swrFault. */ }
        enum audioFault {
            doc /* WstxTransmitControl::TransmitStatus::reason audioFault: an AudioEndpoint
                 failed with an error that trying again cannot cure; error; 'Audio <input or
                 output> failed · station halted · press Tune or save the settings to try
                 again'. And while WstxFlexControl::SessionStatus::condition is halted (the
                 view nativeSession): 'FlexRadio session failed · <error in words> · station
                 halted · press Tune or save the settings to try again'. */ }
        enum txRefused {
            doc /* While WstxTransmitControl::TransmitStatus::refusal is one of
                 transmitUnsupported, clockNotSynchronized, packRefused and
                 frequencyOutOfRange, and while the newest of TransmitStatus::outcomes failed
                 with frequencyOutOfRange; error; 'Tx refused · <refusal in words>'; the other
                 refusals and failures make none. */ }
        enum alcHigh {
            doc /* WstxTransmitControl::TxLevelStatus::warnings; warn; 'ALC too high · audio
                 drive lowered'. */ }
        enum poLow { doc /* TxLevelStatus::warnings; warn; 'Output power low'. */ }
        enum swrHigh { doc /* TxLevelStatus::warnings; warn; 'SWR high'. */ }
        enum nativeNotReady {
            doc /* WstxFlexControl::SessionStatus::ready false (the view nativeSession), but in
                 the condition halted (audioFault); error; its line
                 (WstxSettings::SettingsSection::flex). */ }
        enum audioUnavailable {
            doc /* WstxAudioControl::AudioStatus::condition unavailable; error; 'Audio unavailable ·
                 <error in words>'. */ }
        enum levelLow {
            doc /* WstxStationLink::StationTick::rxLevelDb below LevelMarks::lowBelowDb; warn;
                 'Audio level low'. */ }
        enum levelHigh {
            doc /* StationTick::rxLevelDb above LevelMarks::highAboveDb; warn; 'Audio
                 overdriven'. */ }
        enum clockOff {
            doc /* WstxStationTime::ClockReadiness not ready while TransmitStatus::condition is
                 other than off; error; 'Clock off · Tx blocked'. */ }
        enum clockWarning {
            doc /* WstxStationTime::ClockQuality::warning, following each event of the read
                 clock as web gives it; warn; its words as Settings > Advanced gives them
                 (WstxSettings::SettingsSection::advanced). */ }
        enum decodingLate {
            doc /* WstxDecodedMessages::PeriodSpan::decodedLate true, of the latest PeriodSpan
                 of the read receiveStatus, from such a view until the view of a period decoded
                 in time (WstxLiveReceive::'CL-007-14'); warn; 'Decoding fell behind'. */ }
        enum captureWarning {
            doc /* WstxAudioControl::AudioStatus::warning driftHigh; warn; 'Sound card clock
                 drifts over <WstxCapture::CaptureClock::driftWarnPpm> ppm · check the audio
                 device'. */ }
        enum selectionFailed {
            doc /* WstxStationCommands::SelectionStatus::operation phase failed; error;
                 'Band/mode change failed · <error in words>'. */ }
        enum selectionCancelled {
            doc /* SelectionStatus::operation phase cancelled; warn; 'Band/mode change not made ·
                 Auto went on'. */ }
        enum noContinent {
            doc /* WstxRankingControl::RankingStatus::ownContinent and
                 WstxProfileAccess::ShackConfig::continent absent; error; 'Set the station's
                 continent'. */ }
        enum logUnavailable {
            doc /* WstxLogControl::LogReadiness::notReady unavailable; error; 'Logbook file
                 damaged at line <faultLine> · repair it by hand before the next start' with a
                 faultLine, and 'Logbook unavailable · <notReady in words>' without one. */ }
        enum logBlocked {
            doc /* While the latest WstxLogControl::LogAttempt of a QSO has the error delayed,
                 from that LogAttempt until one of the same qsoId is saved or givenUp; error; one
                 entry for all such QSOs: 'Logbook file blocked · <callsign> <timeOn> waits · free
                 the file within <WstxLogControl::LogLimits::retrySeconds> s', each such QSO by
                 its callsign and timeOn. */ }
        enum logGivenUp {
            doc /* For each QSO whose LogAttempt is givenUp, from that LogAttempt until a later
                 LogAttempt is saved; error; 'Not logged · <callsign> <qsoDate> <timeOn> · the
                 logbook file could not be written'. */ }
        enum udpTargetError {
            doc /* WstxUdpControl::UDPReadiness::udpTargetError; warn; 'UDP target error · see
                 Destinations'. */ }
        enum receptionReportLost {
            doc /* WstxHearing::FeedValues::receptionReportLost (the view pskSpots); warn; 'PSK
                 Reporter reception reports not sent'. */ }
        enum stationUpdated {
            doc /* WstxOperatingScreen::'CL-051-02'; warn; 'Station updated · reload'. */ }
        enum dataNotUnderstood {
            doc /* WstxOperatingScreen::'CL-051-03'; error; 'Station data not understood
                 (<which>) · reload'. */ }
    }
    attribute def LevelMarks {
        doc /* The marks of the input level on StationTick::rxLevelDb. */
        attribute lowBelowDb : Integer = 15;
        attribute highAboveDb : Integer = 85;
    }

    verification <'TC-037-002'> 'The problems listed below the panel' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def EntryShown {
            enum 'none'; enum linkLost; enum radioNotReady; enum radioBlocked;
            enum settingsNotAsSet; enum swrFault; enum audioFault; enum txRefused; enum alcHigh;
            enum audioUnavailable; enum levelLow; enum clockOff; enum clockWarning;
            enum captureWarning; enum selectionFailed; enum noContinent; enum logUnavailable;
            enum radioPortNotClosed; enum udpTargetError; enum decodingLate;
            enum receptionReportLost; enum selectionCancelled;
            enum flexHalted { doc /* Needs a profile of the native connection. */ }
            enum logBlocked; enum logGivenUp;
        }
        in shown : EntryShown default EntryShown::'none' { ref varies :> browser.station.views; }
        in clears : Boolean default false { ref varies :> browser.station.views; }
        enum def ClickTarget {
            enum 'none';
            enum radio { doc /* Needs radioNotReady (or another entry of radio). */ }
            enum advanced { doc /* Needs clockOff or linkLost (the default). */ }
            enum station { doc /* Needs noContinent. */ }
            enum files { doc /* Needs logUnavailable, logBlocked or logGivenUp. */ }
            enum destinations { doc /* Needs udpTargetError. */ }
            enum flex { doc /* Needs nativeNotReady, on a profile of the native connection. */ }
            enum reload { doc /* Needs stationUpdated or dataNotUnderstood. */ }
        }
        in click : ClickTarget default ClickTarget::'none' { ref varies :> browser.operator.input; }
        in many : Boolean default false { ref varies :> browser.station.views; }
        objective { verify 'CL-037-02'; }
    }
}
