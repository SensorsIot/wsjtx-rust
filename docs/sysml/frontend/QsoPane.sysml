package WstxQsoPane {
    private import ScalarValues::*;
    private import WstxBrowserClientPart::BrowserClient;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* The QSO pane: the running QSO, its dialogue, the OtherStations that call OwnStation,
         what the station transmits next, the direct buttons, AutoOperation and PSK Reporter, and
         the messages Tx1 to Tx6. */

    requirement <'CL-037-04'> 'The QSO pane' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show the running QSO, its dialogue and the OtherStations
             that call OwnStation in a pane of fixed height at the top of the workspace's right
             column, with the direct buttons, from the view qso
             (WstxQsoControl::QSOStatus).
             The pane's height depends on the window only, never on its content, so the
             control panel and the error field below never move. Top to bottom: the header;
             the direct buttons and the fold-out ('CL-111-09'); the message lines
             ('CL-050-05'); the QSO section, PaneLayout::qsoRows high (narrowQSORows on a
             narrow window), kept at its newest row, 'No QSO' while
             WstxQsoControl::QSOStatus::sequence is none, idle or cancelled; the Calling me
             section, at least callingRows high. The open fold-out
             covers the two sections and moves nothing.
             The header: WstxQsoControl::QSO::otherCallsign and otherGrid; the shown name and
             continent of the OtherStation's DXCCEntity (the read dxccEntity,
             WstxCountryFileControl::DXCCEntityRequest); the distance as Dist of
             WstxBandActivityPane::'CL-010-09' gives it, from the OtherStation's DecodedMessage;
             signalReportSent and signalReportRcvd, while QSO::otherCallsign is present;
             'Calling CQ' with 'Tx even (1st)' or 'Tx odd (2nd)' (QSOStatus::parity) while the
             OwnCQ is calling (QSOStatus::sequence calling); 'No QSO selected' otherwise; while
             QSOStatus::activity is other than none, its name as a mark, as WSJT-X's label of
             the special operation, for hound green while QSOStatus::houndVerified and red
             otherwise; and the
             badge: 'Receive only' while WstxTransmitControl::TransmitStatus::condition is off,
             'Not ready' while it is notReady, 'Transmitting' while
             TransmitStatus::transmitting, 'Tx on' while QSOStatus::transmissionOn, else
             'Ready'. With Receive only, CQ, Tune and the starts
             are disabled with the reason beside them.
             The QSO section is the dialogue (QSO::dialogue; while the OwnCQ runs
             OwnCQ::dialogue), one row per entry, oldest
             first, headed 'UTC | Direction | Exchange | Rep | Rx SNR | Tx SNR' (on a narrow
             window UTC, Dir, Exch, Rep, Rx, Tx): UTC the period start, HH:MM:SS; Direction
             the two callsigns in the order of the message, with ◂ between them pointing at the
             first ('HB9BLA ◂ CT1BFP' received, 'CT1BFP ◂ HB9BLA' transmitted), a
             hashed callsign as decoded, a CQ as 'CQ <callsign>' or 'CQ DX <callsign>' without the
             arrow and its grid the Exchange; Exchange the message after the two callsigns, a
             free text all Exchange; Rep ×N for a message counted N times in a row, empty for
             once; on every row Rx SNR the SNR of the latest received entry up to it and Tx SNR
             the latest SignalReport the OtherStation transmitted up to it ('R-02' gives −2),
             empty while none; transmitted rows have a colour of their own.
             Calling me: one line per station whose message to the shack's callsign is in the
             two latest periods (as ownCallsign of WstxBandActivityPane::'CL-050-02'), but the
             OtherStation, on any frequency, as soon as its DecodedMessage is shown, at most
             CallingMe::callingLines, oldest first: the callsign as decoded, the SNR, the grid
             of its message and the shown name of its DXCCEntity; while a QSO runs an
             OtherStation that calls OwnStation within crowdingHz of QSOStatus::rxOffsetHz or
             txOffsetHz is marked ⚠; a line carries the colour of the highest HighlightSlot of a
             notWorkedBefore kind that is on and applies to its OtherStation, and the tip of its
             row (WstxBandActivityPane::'CL-050-02');
             'Nobody is calling' without one. A double-click or Enter on a line gives
             WstxQsoControl::CallStation of its DecodedMessage, as a row's double-click does
             (WstxBandActivityPane::'CL-037-05').
             The direct buttons, in one row: CQ (WstxQsoControl::StartCQ, one command, also
             during a QSO in progress; what it does then stands in
             WstxQsoTransmit::'CL-111-02'); 'Auto' and PSK ('CL-039-31'); Tune
             (WstxQsoControl::Tune on, and off while TransmitStatus::tune, without an offset;
             while on with TransmitStatus::tuneRemainingSeconds; red while
             TransmitStatus::faultMode); HALT (WstxOperatingScreen::'CL-037-03'); Stop QSO
             (WstxQsoControl::StopQSO, offered at all times as
             WstxOperatingScreen::'CL-037-03' says); Reset
             (WstxQsoControl::ResetRepetitions: 'Reset count' while a QSO with an OtherStation
             has QSOStatus::transmissionOn, 'Reset · transmit again' while QSOStatus::expired,
             absent otherwise); Log QSO: WstxQsoControl::LogQSO while
             QSOStatus::logQSOPending, else WstxUdpControl::ResendNewestLogRecord, which gives
             the logbook's newest LogRecord again to the logging programs
             (WstxUdpMessages::'CL-112-05'); the resend's answer shows in the result line in
             the place of ControlRule's texts, LogRecordResent as 'Log QSO: <call> sent again'
             (the 'call' of its LogRecord), ResendFailed with logbookEmpty as 'Log QSO: the
             logbook is empty' and with storageUnavailable as 'Log QSO failed · <reason in
             words>'. Log QSO closes no QSO.
             A QSO or the OwnCQ that QSOStatus gives with transmission off stays in the pane
             with its header, dialogue and buttons, as QSOStatus gives it; the transmit line
             names the cause. What ends a QSO stands in WstxStandardQso::'CL-011-04'.
             While AutoOperation is on, ControlRule's rule for it applies to the pane
             (WstxOperatingScreen::'CL-010-16').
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

    attribute def PaneLayout {
        doc /* The heights of the pane's sections, in rows ('CL-037-04'). */
        attribute qsoRows : Integer = 12;
        attribute narrowQSORows : Integer = 6;
        attribute callingRows : Integer = 5;
    }
    attribute def CallingMe {
        doc /* The values of the Calling me section ('CL-037-04'). */
        attribute callingLines : Integer = 8;
        attribute crowdingHz : Integer = 50;
    }

    verification <'TC-007-003'> 'The running QSO in the QSO pane' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def QSOShown {
            enum byHand; enum 'none'; enum ownCQ;
            enum stoppedOff { doc /* Stopped with transmission off and kept in the pane. */ }
        }
        enum def BadgeShown {
            enum ready; enum receiveOnly; enum notReady; enum txOn; enum transmitting;
        }
        enum def CallingStations {
            enum 'none'; enum one; enum withinCrowding; enum moreThanLines;
            enum doubleClicked {
                doc /* A line double-clicked: CallStation of its DecodedMessage. */ }
        }
        enum def PaneButton {
            enum 'none'; enum cq;
            enum tune {
                doc /* Needs no QSO in progress, no OwnCQ calling and AutoOperation off. */ }
            enum stopQSO;
            enum resetCount { doc /* Needs transmission on. */ }
            enum resetTransmitAgain { doc /* Needs QSOStatus::expired. */ }
            enum logQSO;
            enum resendNewest { doc /* Log QSO while no QSO waits to be logged. */ }
        }
        enum def ActivityShown {
            enum 'none'; enum fieldDay;
            enum houndVerified { doc /* Needs the Hound with QSOStatus::houndVerified. */ }
            enum houndNotVerified;
        }
        enum def WindowSize { enum wide; enum narrow; }
        in qso : QSOShown default QSOShown::byHand {
            ref varies :> browser.station.qso; }
        in badge : BadgeShown default BadgeShown::ready {
            ref varies :> browser.station.transmit; ref variesToo :> browser.station.qso; }
        in callingStations : CallingStations default CallingStations::'none' {
            ref varies :> browser.station.decodedMessagesPage; }
        in button : PaneButton default PaneButton::'none' {
            ref varies :> browser.operator.input; }
        in faultMode : Boolean default false {
            ref varies :> browser.station.transmit.faultMode; }
        in autoOperationOn : Boolean default false { ref varies :> browser.station.auto; }
        in window : WindowSize default WindowSize::wide {
            ref varies :> browser.operator.window.widthPx;
            ref variesToo :> browser.operator.window.heightPx; }
        in activity : ActivityShown default ActivityShown::'none' {
            ref varies :> browser.station.qso; }
        objective { verify 'CL-037-04'; }
    }

    requirement <'CL-050-05'> 'What the station transmits next' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show in one fixed area below the direct buttons what
             the station transmits next and what came of the last QSO, from the views qso,
             transmit, logAttempt and logSaving and the read readOtherStationHearing.
             The last message of the OtherStation with its SNR, and ×N when it came N times in a
             row.
             While WstxTransmitControl::TransmitStatus::transmitting: '▶ TX now:
             <TransmitStatus::lastText>' with the seconds left of its period, or '▶ TX now:
             Tune' with tuneRemainingSeconds; while WstxQsoControl::QSOStatus::transmissionOn
             otherwise: '▸ next: <the message due> · Tx in <n> s', the text of the MessageSlot
             due in QSO::messages, while the OwnCQ runs in WstxQsoControl::OwnCQ::messages.
             While WstxQsoControl::QSOShared::autoSeq is off in a QSO or a CQ: 'Auto Seq
             off' with a button Auto Seq on (saveShack, as a direct control of
             WstxSettings::'CL-227-01'), and while
             WstxQsoControl::QSO::suggestedMessageSlot is present '<callsign> expects' with a
             button 'Transmit <exchange> next' (WstxQsoControl::TransmitNext of that MessageSlot).
             While QSOStatus::logQSOPending: 'Log <callsign>?' with its callsigns, SignalReports and
             the start and end of its WstxOperatingChain::CompletedQSO::record, and the buttons
             Log QSO (WstxQsoControl::LogQSO) and Discard
             (WstxQsoControl::DiscardQSO).
             While QSOStatus::pendingStart is present: 'After this QSO: CQ' for its kind
             startCQ, else 'After this QSO: call <PendingStart::otherCallsign>'.
             For each WstxLogControl::LogAttempt: saved, '✓ Logged <callsign>' for
             MessageLines::loggedSeconds; not saved, 'Not logged <callsign> · <error in words>'
             while LogAttempt names it, refused as 'same station as the last log
             entry'; givenUp, one such line for each QSO whose record is given up, which stays,
             whatever LogAttempt comes after it, until the operator closes it with its close
             control. While the latest WstxLogControl::LogSaving::waiting (the view logSaving)
             is above 0: 'saving the log…'.
             While a QSO is in progress, from the latest WstxHearing::OtherStationHearingAnswer:
             'Hears us: <age> ago · <dB> dB' while the HearingCondition of its
             otherStationHearing is heard (' · <dB> dB' only with its snrDb); 'Hears us: no'
             while it is no and OtherStationHearing::sendsPSKSpots is true; 'Does not report'
             while it is no and sendsPSKSpots is false; 'Hears us: unknown' in every other case
             (unknown, or otherStationHearing absent).
             The transmissions left: 'WD:<QSOStatus::repetitionsLeft>' for every QSO; while
             QSOStatus::busyWith is present (the OtherStation's other QSO,
             WstxStandardQso::'CL-010-28') ' · <callsign> busy with <busyWith>', and while
             WstxAutoControl::AutoActivity::pausedCalls is present ' · <pausedCalls> calls not
             counted'.
             The result line (ControlRule, WstxOperatingScreen::'CL-010-16') stands here.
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
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp "
                + "MainWindow::acceptQSO, the warning Log file error for each QSO it cannot "
                + "write, open until the operator closes it";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def MessageLines {
        doc /* The time of 'CL-050-05'. */
        attribute loggedSeconds : Integer = 8;
    }

    verification <'TC-050-005'> 'The message lines below the buttons' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def TransmitShown {
            enum idle; enum transmitting; enum tune; enum onWaiting;
            enum startWaiting { doc /* Needs a start that waits for the QSO in progress. */ }
        }
        enum def AutoSeqShown { enum on; enum off; enum offWithSuggestion; }
        enum def LogShown {
            enum 'none'; enum saved; enum notSavedSameStation; enum pending;
            enum givenUpTogether {
                doc /* Needs two QSOs whose records are given up together: a line for each,
                     each until it is closed. */ }
        }
        enum def OtherStationHearingShown {
            enum heard;
            enum notHeard;
            enum doesNotReport;
            enum unknown;
        }
        in transmit : TransmitShown default TransmitShown::idle {
            ref varies :> browser.station.transmit; ref variesToo :> browser.station.qso; }
        in autoSeq : AutoSeqShown default AutoSeqShown::on {
            ref varies :> browser.station.config; ref variesToo :> browser.station.qso; }
        in log : LogShown default LogShown::'none' {
            ref varies :> browser.station.logAttempt; ref variesToo :> browser.station.qso; }
        in saving : Boolean default false { ref varies :> browser.station.logSaving; }
        in otherStationHearing : OtherStationHearingShown
            default OtherStationHearingShown::unknown {
            ref varies :> browser.station.otherStationHearingAnswer; }
        enum def BusyShown {
            enum 'none';
            enum busyWith;
            enum busyWithAutoOperationOn {
                doc /* Needs AutoOperation on: the paused calls show. */
            }
        }
        enum def LinesButton {
            enum 'none';
            enum autoSeqOn { doc /* Needs Auto Seq off. */ }
            enum transmitNext { doc /* Needs Auto Seq off and a suggested MessageSlot. */ }
            enum logQSO { doc /* Needs a QSO waiting to be logged. */ }
            enum discard { doc /* Needs a QSO waiting to be logged. */ }
        }
        in busy : BusyShown default BusyShown::'none' {
            ref varies :> browser.station.qso.busyWith; ref variesToo :> browser.station.auto; }
        in button : LinesButton default LinesButton::'none' {
            ref varies :> browser.operator.input; }
        objective { verify 'CL-050-05'; }
    }

    requirement <'CL-039-31'> 'AutoOperation and PSK Reporter on the screen' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST offer AutoOperation and the use of PSK Reporter as two
             toggles among the direct buttons, and show AutoOperation's line from the view auto
             (WstxAutoControl::AutoActivity).
             AutoOperation on gives WstxAutoControl::SwitchAutoOperation switchOn, off switchOff;
             its title says that AutoOperation off finishes a QSO already started. Nothing asks
             first. AutoOperation's line stands in the OperatingStrategy line
             (WstxBandActivityPane::'CL-039-04') and shows AutoActivity: on, waiting with its reason
             in words ('waiting · outside period'), or what the QSO does from QSOStatus::sequence
             (the OtherStation's callsign; 'calling CQ' while the OwnCQ runs); stopped after it was
             on, 'stopped · <offReason in words>' (halted, stopped, noClient); the station last left
             and why (left); each retry pause with its end (quiet,
             WstxAutoControl::RetryPause::endUTC); the CQ pause with its periods left
             (AutoActivity::cqPauseLeft); the leave count (AutoActivity::leave, in the kind of
             WstxStrategies::AutoKeys::leaveMode of the active OperatingStrategy); the error,
             'message cannot be transmitted to <callsign>' for packRefused and 'Tx frequency out
             of range' for frequencyOutOfRange. PSK, titled 'Use PSK Reporter', switches
             WstxHearing::PSKSpotsConfig::'use' by saveShack, as a direct control of
             WstxSettings::'CL-227-01'; it is disabled, titled 'PSK Reporter is off in Settings',
             while PSKSpotsConfig::enabled is false.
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

    verification <'TC-081-006'> 'The AutoOperation and PSK toggles and AutoOperation\'s line' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def AutoOperationSwitch { enum on; enum off; }
        enum def AutoOperationLine {
            enum waitingWithReason; enum onWithQSO; enum onCallingCQ;
            enum stoppedWithReason; enum packRefused; enum frequencyOutOfRange; enum retryPause;
            enum cqPause; enum stationLeft; enum leaveCount;
        }
        in autoOperationSwitch : AutoOperationSwitch default AutoOperationSwitch::on {
            ref varies :> browser.operator.input; }
        in autoOperationLine : AutoOperationLine default AutoOperationLine::waitingWithReason {
            ref varies :> browser.station.auto; }
        in pskEnabled : Boolean default true { ref varies :> browser.station.shack; }
        in pskPressed : Boolean default false { ref varies :> browser.operator.input; }
        objective { verify 'CL-039-31'; }
    }

    requirement <'CL-111-09'> 'The six messages and the activity' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST offer the QSO's six messages and the special
             activity in a fold-out 'Messages Tx1-Tx6' of the direct buttons.
             Each message of WstxQsoControl::QSO::messages, while the OwnCQ runs of
             WstxQsoControl::OwnCQ::messages, with its Next choice (WstxQsoControl::ChooseNext)
             and its text, which can be edited (WstxQsoControl::EditMessage): Tx5 whenever a
             QSO or the OwnCQ exists, for free text,
             offering the shack's Tx macros (WstxQsoControl::QSOShared::macros) as the
             operator types; the others once they have a text. Skip Tx1
             (WstxQsoControl::SetTx1Skip) and RRR or RR73 (WstxQsoControl::SetTx4). Choosing a
             message never starts a
             transmission; there is no Now button. A text shows as qso keeps it, as it goes on
             the air (WstxMessageChoice::'CL-010-12'), before it is transmitted.
             Above them the activity (WstxQsoControl::QSOConfig::activity: None, NA VHF, EU
             VHF, WW Digi, ARRL Digi, Field Day, RTTY Roundup, Hound), with the QSOExchange
             beside it for Field Day and RTTY Roundup (QSOConfig::qsoExchange), saved by
             saveConfig as a direct control of WstxSettings::'CL-227-01';
             WstxQsoControl::QSOStatus::serial shows while it is present.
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

    verification <'TC-024-006'> 'The fold-out of messages and the activity' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def MessageInput {
            enum chooseNext; enum editTx5; enum macroOffered; enum skipTx1; enum rr73;
        }
        enum def ActivityTried { enum 'none'; enum fieldDay; }
        in 'message' : MessageInput default MessageInput::chooseNext {
            ref varies :> browser.operator.input; }
        in activity : ActivityTried default ActivityTried::'none' {
            ref varies :> browser.station.config; }
        objective { verify 'CL-111-09'; }
    }
}
