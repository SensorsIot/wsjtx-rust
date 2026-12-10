package WstxOperatingScreen {
    private import ScalarValues::*;
    private import SI::s;
    private import WstxBrowserClientPart::BrowserClient;
    private import WstxBrowserClientPart::ThemeSwitch;
    private import WstxOperatorInteraction::OperatorInput;
    private import WstxStationLink::LinkRequest;
    private import WstxStationLink::SocketOpened;
    private import WstxStationLink::StationGet;
    private import WstxStationLink::StationGetAnswer;
    private import WstxStationLink::SubscribeSpectrum;
    private import WstxStationCommands::StationRequest;
    private import WstxQsoControl::QSOAnswer;
    private import WstxTransmitControl::SystemHalt;
    private import WstxTransmitControl::HaltResult;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* The operating screen as a whole: its regions, its overlays and the keyboard, the rules
         of every region and every control, HALT, the link to the station, a new client of
         the station, the readinesses, the transmit line and the help. */

    enum def ScreenRegion {
        doc /* The regions of the operating screen, in this order, top to bottom and in the
             workspace left to right; on a narrow window the right column goes below Band
             Activity. */
        enum topBar {
            doc /* The selection, the dial frequency, the station's time, the transmit line
                 and the top bar's controls ('CL-010-16'). */ }
        enum signalArea {
            doc /* The waterfall with its rulers and the Rx/Tx strip
                 (WstxSignalArea::'CL-006-08'). */ }
        enum divider {
            doc /* The divider that sets the signal area's height
                 (WstxSignalArea::'CL-006-08'). */ }
        enum operatingStrategyLine {
            doc /* The OperatingStrategy's selection, the button of the ignore list and
                 AutoOperation's line (WstxBandActivityPane::'CL-039-04'). */ }
        enum bandActivity {
            doc /* The DecodedMessages of the latest periods
                 (WstxBandActivityPane::'CL-010-09'). */ }
        enum qsoPane {
            doc /* The running QSO, its dialogue, what the station transmits next and the
                 OtherStations that call OwnStation (WstxQsoPane::'CL-037-04'). */ }
        enum controlPanel {
            doc /* The QSO's own values (WstxLowerPanel::'CL-037-01'). */ }
        enum errorField {
            doc /* The problems the operator must act on (WstxLowerPanel::'CL-037-02'). */ }
    }
    enum def Overlay {
        doc /* What opens over the workspace; one at a time: one opened from its control takes
             the place of the open one, but a confirmation, which stands over the overlay it
             was asked from and returns to it when it closes. Its close control, Esc
             ('CL-010-08') or a click outside closes it, the waterfall keeps running and a HALT
             stays on screen ('CL-037-03'). */
        enum settings { doc /* The settings drawer (WstxSettings::'CL-227-01'). */ }
        enum logbook { doc /* The logbook's records ('CL-010-16'). */ }
        enum help { doc /* The help ('CL-017-01'). */ }
        enum operatingStrategyEditor {
            doc /* The editor of the saved OperatingStrategies (WstxSettings::'CL-097-12'). */ }
        enum ignoreList {
            doc /* The ignore list (WstxBandActivityPane::'CL-039-04'). */ }
        enum confirmation { doc /* A question before a command (Confirmation). */ }
    }

    requirement <'CL-010-16'> 'The operating screen' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show the station on one operating screen of the
             regions of ScreenRegion, each showing its views as ViewRule says, and give the
             operator's commands through its controls as ControlRule says.
             ViewRule, the rules of every region:
             Each region shows the last value of each view it names, whole from the socket's
             first subscription and changed by each event after it
             (WstxStationLink::SocketProtocol), and the last answer of each read it names;
             the page reads no view.
             The page reads the DecodedMessages when a period's view comes
             (WstxBandActivityPane::'CL-057-01'), the history page by page while the logbook
             is open, the AudioEndpoints when Settings opens, udp when Destinations opens, the
             diagnostics when Advanced opens, the contests when the editor or the contest
             prompt opens, the DXCCEntity of WstxQsoControl::QSO::otherCallsign at each new
             OtherStation, the DXCCEntity of the shack's callsign when the station section opens,
             and WstxRankingControl::RankingStatus at each first subscription of a
             socket; the reads web polls (receiveStatus, clock, readOtherStationHearing) come
             as their events; the page reads nothing on a timer.
             A read refused leaves its region as before the read, with the refusal in words in
             the result line; the next view, or the region's next opening, makes it again.
             A view that has not come shows its region as before its first value; a feature a
             view does not give is shown as not known, never as a default or a guess.
             What a region shows follows from those values by its requirement's rules alone;
             the page keeps no copy of the station's status of its own.
             A region shows views; besides, exactly these answers change what a region shows:
             EvaluateAnswer (the preview of
             WstxSettings::'CL-097-12'), SaveRefused (its reason at its field,
             WstxSettings::SaveForm), SaveFailed (its reason in the form's line,
             WstxSettings::SaveForm),
             HaltReceipt ('CL-037-03'), the refusal cqDirectiveNotAnswerable of a CallStation
             (Confirmation),
             UpdateResult and UploadAnswer (WstxSettings::'CL-227-01'), the refusal of
             UpdateMostWanted (WstxSettings::'CL-227-01'), the refusals of a
             ReplaceContestFile (WstxSettings::SettingsSection::files), RankingStatus
             (WstxBandActivityPane::'CL-039-04', WstxLowerPanel::'CL-037-02',
             WstxSettings::'CL-227-01'), and the answers of the reads. Every other answer
             shows only in the result line.
             A text of the station (a callsign, a message, a name) is shown as text, never read as
             markup.
             Lists, frequencies and messages are written in a fixed-width font; the colours
             keep WSJT-X's meanings (WstxBandActivityPane::'CL-050-02').
             ControlRule, the rules of every control; exactly these controls are excepted where
             their rules say so: HALT ('CL-037-03'), Save (WstxSettings::SaveForm), Call 1st and
             Hold Tx Freq, which give two commands each (WstxLowerPanel::'CL-037-01'), and Log
             QSO, whose answers show as its rule says (WstxQsoPane::'CL-037-04'):
             A control gives the one command it names (WstxStationCommands::StationOperations),
             as one LinkExchange, with a new commandId and the profile_id and
             boot_id of the views it shows (WstxStationCommands::StationRequest).
             SelectBand and SelectOperatingMode take SelectionStatus::operatingRevision; an entry
             command and ResetFrequencies the revision of their document's view;
             ApplyRecommended WstxRadioControl::RadioStatus::connectionNumber.
             A command of the QSO carries WstxQsoControl::QSOStatus::qsoRevision of the
             latest QSOStatus the page holds. Refused staleRevision, the result line shows the
             refusal, and the regions show the present status (the view qso as it came);
             nothing is sent again.
             A control shows the status of the views only: a value typed or chosen shows as set
             once the view has it.
             Until the views a control's command needs have come, the control is disabled; one
             whose command the station refuses now by a view's status is disabled with the
             reason on hover: while the transmitter is off, a control that keys it; while
             WstxAutoControl::AutoActivity::condition is on, every control whose command
             WstxStationAuthority::'CL-119-09' refuses then by its
             WstxStationCommands::StationRequest::kind, titled 'Auto is on: only the stops act',
             and a row, the waterfall and the strip give nothing then; Tune on while that
             requirement refuses it with qsoActive by WstxQsoControl::QSOStatus::sequence,
             titled 'Tune: a QSO or CQ is running'. HALT, Stop QSO, Tune off while a tone is on,
             'Auto' off, every read and the browser's own choices (FrontendDisplayChoices)
             stay.
             While Link is not connected a command is given as in connected (one LinkExchange, the
             last views' ids), but Save, which is given only while connected
             (WstxSettings::SaveForm).
             When the page learns another boot_id, every control but HALT is disabled until the
             new start's views have come (ViewRule), and an open confirmation closes without
             its command (Confirmation).
             The page gives one command at a time: a further press waits until the answer
             before it has come or counts as not come, then goes. While an answer is on its
             way the result line shows '<control's name>: pending · waiting for the station'.
             The answer of a command shows in the result line until the next command: an
             accepted command shows nothing more there; a refusal or a failure shows
             WstxStationLink::ErrorBody::message, or the code in words while it has none; a
             refusal transmitRefused shows WstxQsoControl::QSOAnswer::transmitRefusal in words
             after it; an answer with WstxQsoControl::QSOAnswer::transmitFailure shows it in
             words.
             An answer counts as not come when its LinkExchange ends without one, or when none has
             come within AnswerTiming::answerMs. A command whose answer does not come shows
             '<control's name> outcome unknown' in the result line until the view of its
             function comes again; the page never sends a command again by itself.
             Every control shows a short help on hover and on keyboard focus: what it does for
             the operator and when, and while it is disabled, why ('CL-017-01').
             A control that writes to the radio or keys it states what it does in its title
             before the page's scripts have loaded and after they failed to load.
             In words, wherever a rule of the page says so: a literal's or a code's name split
             into lower-case words (clock_not_synchronized: clock not synchronized).
             From a window of ScreenLayout::minWidthPx by minHeightPx on, the whole screen
             fits the window and only lists scroll inside it; on a narrower window the regions
             stack and the workspace scrolls up and down, never sideways, down to
             phoneWidthPx.
             The top bar contains only: the band and the OperatingMode
             (WstxStationCommands::SelectBand, SelectOperatingMode; the band selector offers
             SelectionStatus::availableBands and on each the working frequencies of the
             OperatingMode as the supervisor's rule of the region
             selects them from WorkingFrequencies), the dial frequency
             (SelectionStatus::selection.nominalHz), the station's UTC ('CL-010-14'), the
             transmit line ('CL-111-04'), Logbook, Settings, ?, Stop QSO and HALT
             ('CL-037-03'). While the phase of SelectionStatus::operation is waiting, the band
             selector shows the band and OperatingMode it asks for, followed by ' · after this
             transmission'.
             A change of band or OperatingMode while a QSO is in progress or the OwnCQ calls
             (WstxQsoControl::QSOStatus::sequence neither none, idle, completed nor cancelled)
             asks first (Confirmation, selectionDuringQSO); otherwise it is given at once, with no
             question. What a change does stands in WstxOperatingSelection::'CL-008-20'.
             The window's title and the top bar name the station by
             WstxProfileAccess::ProfileConfig::displayName (the view config).
             The theme is FrontendDisplayChoices::theme: by hand it stays; byTime it is day from
             FrontendDisplayChoices::dayFrom and night from nightFrom, local time; bySun day from
             sunrise and night from sunset at the shack's grid
             (WstxProfileAccess::ShackConfig::grid), and while that grid is empty the theme
             stays as by hand.
             Logbook opens the logbook over the workspace (Overlay::logbook): its records page
             by page, newest first (the read history, WstxStationLink::HistoryPage), Export
             (the read export, the file contacts.adi of WstxStationLink::Transfers); its close
             returns to the operating
             screen. It shows each record's fields as the logbook gives them, and no
             count of fields it does not keep.
             It starts when a browser window loads the station's page, and ends when the
             window closes or loads again; every other process of the page but the window it
             runs in (CL-103-01, a root of its own) is started by it and ends with it. Each
             starts with the window's load and ends with its close.
             Each command or read of its controls goes as one LinkExchange
             (WstxListener::'CL-003-08'), and its answer is the answer to that request
             (StationRequest::commandId; a read's answer names its read).
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        require WstxSignalArea::'CL-006-08' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxSignalArea::'CL-050-01' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxOperatingScreen::'CL-010-07' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxOperatingScreen::'CL-010-14' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxOperatingScreen::'CL-111-04' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxOperatingScreen::'CL-037-03' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxBandActivityPane::'CL-010-09' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxBandActivityPane::'CL-037-05' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxBandActivityPane::'CL-039-04' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxBandActivityPane::'CL-050-02' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxBandActivityPane::'CL-055-04' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxBandActivityPane::'CL-057-01' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxBandActivityPane::'CL-057-03' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxBandActivityPane::'CL-113-01' {
            in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxLowerPanel::'CL-037-01' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxQsoPane::'CL-037-04' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxSettings::'CL-227-01' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxSettings::'CL-097-12' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require 'CL-017-01' { in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxQsoPane::'CL-039-31' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxQsoPane::'CL-050-05' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxQsoPane::'CL-111-09' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxSignalArea::'CL-054-02' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxSettings::'CL-073-01' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require 'CL-003-04' { in :>> browser = browser; in :>> ownStation = ownStation; }
        require 'CL-010-08' { in :>> browser = browser; }
        require 'CL-051-02' { in :>> browser = browser; in :>> ownStation = ownStation; }
        require 'CL-051-03' { in :>> browser = browser; in :>> ownStation = ownStation; }
        require WstxLowerPanel::'CL-037-02' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxSettings::'CL-042-07' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxSettings::'CL-042-08' {
            in :>> browser = browser;
            in :>> ownStation = ownStation;
        }
        require WstxListener::'CL-003-08' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def ScreenLayout {
        doc /* The window sizes of 'CL-010-16', in CSS pixels. */
        attribute minWidthPx : Integer = 1366;
        attribute minHeightPx : Integer = 768;
        attribute phoneWidthPx : Integer = 360;
    }
    attribute def AnswerTiming {
        doc /* The time of ControlRule ('CL-010-16'). */
        attribute answerMs : Integer = 10000;
    }

    enum def ConfirmKind {
        doc /* The questions of the page; each literal its question, its confirm button and
             the command its confirm gives. */
        enum selectionDuringQSO {
            doc /* "Band change ends the QSO with <callsign>. Change?" for a SelectBand and "Mode
                 change ends the QSO with <callsign>. Change?" for a SelectOperatingMode, with
                 "the CQ" for "the QSO with <callsign>" while the OwnCQ calls; "Change"; the held
                 WstxStationCommands::SelectBand or SelectOperatingMode. */ }
        enum restartDuringQSO {
            doc /* "Applying these settings may reopen the audio or the radio and interrupt
                 the QSO in progress. Apply now?", "Apply"; the held saveConfig
                 (WstxProfileAccess::SaveProfile), which WstxSettings::SaveForm gives. */ }
        enum directedCQ {
            doc /* The refusal's WstxQsoControl::QSOAnswer::notForStation, the why the CQ is
                 not for the station, then "Answer anyway?", "Answer anyway"; the refused
                 WstxQsoControl::CallStation with cqDirectiveConfirmed. */ }
        enum applyRecommended {
            doc /* "Write the recommended <radio> settings? Each write is read back.", "Apply
                 radio settings"; WstxRadioControl::ApplyRecommended. */ }
        enum factoryReset {
            doc /* "Set <name> back to the values it ships with? Your changes to it are lost.",
                 "Factory reset"; the deleteEntry of the saved OperatingStrategy of that
                 built-in's name (WstxSettings::'CL-097-12'). */ }
    }
    state def Confirmation {
        doc /* A question the page asks before it gives a command. While a confirmation is
             open the pointer reaches only the confirmation and its HALT; Esc closes it
             ('CL-010-08'). An event in a state with no transition for it changes nothing; its
             HALT gives Halt in every state as 'CL-037-03' says. The
             link lost while asking changes nothing: a confirm then goes as any command
             (ControlRule, 'CL-010-16'). The confirm of restartDuringQSO closes the question
             and sends nothing of its own: WstxSettings::SaveForm gives the save, only while
             Link is connected; otherwise the form stays edited. */
        ref part browser : BrowserClient;
        attribute kind : ConfirmKind { doc /* The question open in asking. */ }
        attribute asksFirst : Boolean {
            doc /* True for an input whose control's rule asks first by a ConfirmKind
                 ('CL-010-16', WstxSettings::'CL-227-01' and 'CL-097-12'); false for every
                 other. */ }
        attribute cqDirectiveRefused : Boolean {
            doc /* True for a QSOAnswer refused cqDirectiveNotAnswerable of a CallStation the
                 page gave; false for every other. */ }
        attribute onConfirm : Boolean {
            doc /* True for a press of the question's confirm button, but for that of
                 restartDuringQSO; false for every other input. */ }
        attribute onConfirmSave : Boolean {
            doc /* True for a press of the confirm button of restartDuringQSO; false for every
                 other input. */ }
        attribute onDecline : Boolean {
            doc /* True for its cancel button, Esc or a click outside the question. */ }
        attribute onHalt : Boolean {
            doc /* True for its HALT while a HALT can be sent ('CL-037-03'). */ }
        attribute otherBoot : Boolean {
            doc /* True from the moment a view, an event, a row or an answer names a boot_id
                 other than the one the page's values belong to; false again once the new
                 start's views have come ('CL-003-04'). */ }

        entry; then closed;
        state closed;
        state asking;

        transition asked first closed accept input : OperatorInput via browser.operator
            if asksFirst then asking {
            doc /* The input's command is held, and kind is its question. */ }
        transition refusedCQDirective first closed accept answer : QSOAnswer via browser.station
            if cqDirectiveRefused then asking {
            doc /* The refused command is held, and kind is directedCQ. */ }
        transition confirmed first asking accept input : OperatorInput via browser.operator
            if onConfirm do send new StationRequest() via browser.station then closed {
            doc /* The held command of kind. */ }
        transition confirmedSave first asking accept input : OperatorInput
            via browser.operator if onConfirmSave then closed {
            doc /* Nothing is sent here: the same press is the onSave of
                 WstxSettings::SaveForm, whose transition save gives the one save while Link
                 is connected; otherwise nothing is sent and the form stays edited. */ }
        transition declined first asking accept input : OperatorInput via browser.operator
            if onDecline then closed { doc /* Nothing is sent. */ }
        transition halted first asking accept input : OperatorInput via browser.operator
            if onHalt do send new SystemHalt() via browser.station then closed {
            doc /* The held command is not given. */ }
        transition newStart first asking accept when otherBoot then closed {
            doc /* Nothing is sent: the held command was made from the earlier start's
                 views. */ }
    }

    attribute def LinkTiming {
        doc /* The times of the link (Link). */
        attribute silenceMs : Integer = 12000;
        attribute downloadSilenceMs : Integer = 30000 {
            doc /* The bound of silence in the place of silenceMs while the page downloads one
                 of its own files after its load, whose bytes hold the station's messages back
                 on a slow link. */ }
        attribute retryMs : Integer = 1000;
        attribute retryMaxMs : Integer = 4000;
        attribute connectMs : Integer = 5000;
    }

    state def Link {
        doc /* The page's link to its station. Only connected is ready. Before the first
             connected the page shows connecting and the error field shows no entry; from a
             loss until connected again it shows stale and the error field shows linkLost
             only; in both every region shows its views as stale. The page sends nothing for
             its presence: web learns it from the socket (WstxListener::Presence). At the
             page's load it opens its socket, the GET of /ws (a LinkRequest), and the machine
             starts in opening.
             In greeting the socket is open: the views, rows and ticks that come before
             station.status are taken as in connected (ViewRule, 'CL-010-16'). Nothing of a
             socket comes in opening before its opening, nor in stale; an opening cannot come
             in greeting or connected (one socket). spectrum.subscription and an error message
             of the socket of v 1 change nothing on the screen; a message of the protocol
             whose data is not of its item's form falls under 'CL-051-03', and the link stays.
             A new start of the station has no transition: ViewRule drops the values
             ('CL-003-04'). A change of FrontendDisplayChoices::display in greeting or connected
             goes at once on the open socket; in opening or stale it sends nothing, and the next
             opened subscribes to it. A socket closed while opening goes to stale at once, at
             load and after a retry; connectMs counts only when nothing comes. A
             station.status in connected renews the time the link's details show
             (WstxSettings::SettingsSection::advanced) and changes no state. An event in a
             state with no transition for it changes nothing. */
        ref part browser : BrowserClient;
        attribute timing : LinkTiming;
        attribute everConnected : Boolean := false {
            doc /* False at the page's load; true from the first greeted on. */ }
        attribute retryDelayMs : Integer {
            doc /* timing.retryMs at the page's load and at each connected, twice the delay
                 before after each retry, at most timing.retryMaxMs. */ }
        attribute linkLost : Boolean {
            doc /* True when the socket closes (BrowserOperations::socketClosed), when a message
                 of the socket is no JSON object or has v other than 1, or when no message has
                 come for timing.silenceMs since the last one or since the socket opened,
                 timing.downloadSilenceMs while the page downloads one of its own files, whose
                 end counts as a message; false at the page's load and again at each retry,
                 when the next socket is asked for. */ }
        attribute displayChanged : Boolean {
            doc /* True for an input that changes FrontendDisplayChoices::display; false for every
                 other. */ }

        entry; then open;
        state open {
            doc /* Groups opening, greeting and connected; it has no meaning of its own. */
            entry; then opening;
            state opening;
            state greeting;
            state connected;

            transition opened first opening accept SocketOpened via browser.station
                do action {
                    send new StationGet() via browser.station;
                    send new SubscribeSpectrum() via browser.station;
                } then greeting {
                doc /* The subscription is that of FrontendDisplayChoices::display. */ }
            transition greeted first greeting accept StationGetAnswer via browser.station
                then connected { doc /* everConnected becomes true. */ }
            transition resubscribe first connected accept input : OperatorInput
                via browser.operator if displayChanged
                do send new SubscribeSpectrum() via browser.station then connected {
                doc /* The subscription of the new display; the waterfall begins empty. */ }
            transition resubscribeGreeting first greeting accept input : OperatorInput
                via browser.operator if displayChanged
                do send new SubscribeSpectrum() via browser.station then greeting {
                doc /* The subscription of the new display; the waterfall begins empty. */ }
        }
        state stale;

        transition openTimeout first open.opening accept after (timing.connectMs / 1000) [s]
            then stale { doc /* The attempt is given up. */ }
        transition lost first open accept when linkLost then stale {
            doc /* The page closes the socket. */ }
        transition retry first stale accept after (retryDelayMs / 1000) [s]
            do send new LinkRequest() via browser.station then open {
            doc /* The opening of a new socket, the GET of /ws. */ }
    }

    requirement <'CL-103-01'> 'An app window of its own' {
        subject browser : BrowserClient;
        doc /* The browser client MUST fill a window of its own without tabs, address bar or
             toolbars, one window for each station.
             On the PC the station runs on, the station opens that window
             (WstxStartup::'CL-005-09'). On another PC, an Android phone or an iPhone the page
             is installed as an app from the station's address, by the manifest web serves
             (WstxListener::'CL-003-16'), with nothing else to install; the PC or phone trusts
             the root of the station's certificate chain
             (WstxWebPart::ListenEnvironment::tlsCertificate) once.
             On a PC the window opens at the size and position it had when it was last closed.
             The page offers no full-screen control: it fills its app window. */
        @FollowsSource { reference = "W3C Web Application Manifest (display standalone)"; }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    requirement <'CL-037-03'> 'One HALT always on screen' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST keep one HALT on screen at all times, and give Halt at
             once from it whenever the station is set up to transmit.
             The QSO pane's HALT is the one on screen; the top bar's HALT shows whenever the
             pane's is not wholly on screen (an overlay covers the workspace, or a narrow
             window has scrolled it away); an open confirmation carries a HALT of its own.
             Every HALT gives Halt (WstxStationCommands::StationOperations::halt) at
             once, without a question, in every state of Link, as one LinkExchange (it needs no
             socket), with the profile_id and boot_id of the latest views or events the page
             has: after the page learns another boot_id, those of the new start, though
             ViewRule has dropped the values. Halt is never queued behind another command.
             A HALT cannot be sent in two moments only: before the first view config, and
             while WstxTransmitControl::TransmitStatus::condition is off; then HALT is shown
             disabled, and its help says why.
             Its answer shows in the result line: 'Halt: stopped' for
             WstxTransmitControl::HaltResult::stopped, 'Halt: not confirmed yet' for pending; a
             refusal or a LinkExchange that ends without an answer: 'Halt not confirmed · <the
             refusal's message, or its code in words, or the failure>'; no answer within
             AnswerTiming::answerMs: 'Halt not confirmed · no answer'. These texts stand in the
             place of ControlRule's for HALT.
             What a Halt does stands in WstxStationAuthority::'CL-006-07'. After a new start the
             page has not seen, its Halt carries the old boot_id and the supervisor passes it
             all the same (WstxStationAuthority::'CL-006-07'); its answer, which names the new
             start, shows as that of every Halt, while the page learns the new start from it
             ('CL-003-04').
             Stop QSO gives WstxQsoControl::StopQSO, which is no Halt; it reads 'Stop QSO' in
             the top bar and in the QSO pane and is offered at all times, whether AutoOperation
             is on or off; what it ends stands in WstxStandardQso::'CL-011-04'.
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
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    requirement <'CL-010-08'> 'The keyboard' {
        subject browser : BrowserClient;
        doc /* The browser client MUST be usable by keyboard with the keys of a browser page
             alone, and offer no shortcut key.
             KeyRule: Tab moves the focus from control to control, with visible focus; Enter
             and Space press the control that has the focus; the arrow keys step an offset field
             that has the focus (WstxSignalArea::'CL-050-01'); Esc closes the open
             confirmation, else the open overlay, and does nothing else. Every other key does
             what the browser does with it, and no key gives a command of its own.
             InputRule: every control is used by pointer, keyboard (KeyRule) and touch (a tap)
             as the browser gives it; the actions a requirement names beyond that (a
             double-click, a double tap, the other button, a drag, the wheel) stand with the
             region that takes them (the divider in WstxSignalArea::'CL-006-08',
             WstxSignalArea::'CL-050-01', WstxBandActivityPane::'CL-037-05',
             WstxQsoPane::'CL-037-04'); every other action on a region does nothing. */
        @DiffersFromSource {
            what = "WSJT-X's main window gives keyboard shortcuts (F1 to F5, Alt+1 to Alt+6, "
                + "Alt+H, Alt+Q, Esc as Halt Tx, F11 and F12 with Shift and Ctrl: "
                + "widgets/mainwindow.ui, MainWindow::keyPressEvent); the station offers none "
                + "and is used by keyboard with the keys of a browser page alone, the rule of "
                + "'CL-010-08'.";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-007-009'> 'The keyboard and the one HALT' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def KeyTried {
            enum 'none';
            enum tabAndEnter { doc /* HALT reached by Tab and pressed by Enter. */ }
            enum escConfirmation; enum escOverlay; enum escNothingOpen;
        }
        enum def HaltPlace { enum workspace; enum coveredOrScrolled; enum confirmation; }
        enum def LinkSeen {
            enum connected;
            enum newStartNotSeen {
                doc /* Needs a new start of the station that the page has not learned: its Halt
                     carries the old boot_id; 'Halt: stopped' shows, and the regions drop their
                     values ('CL-003-04'). */ }
            enum newStartLearned {
                doc /* Another boot_id learned before its views have come: needs an event or a
                     row of the new start, and none of its views yet. */ }
        }
        enum def HaltAble {
            enum canSend;
            enum transmitterOff {
                doc /* Varies browser.station.transmit: TransmitStatus::condition off. */ }
            enum beforeFirstConfig {
                doc /* Varies browser.station.config: no view config has come yet. */ }
        }
        in key : KeyTried default KeyTried::'none' { ref varies :> browser.operator.input; }
        in overlay : HaltPlace default HaltPlace::workspace {
            ref varies :> browser.operator.input; }
        in halt : HaltResult default HaltResult::stopped {
            ref varies :> browser.station.haltReceipt.haltResult; }
        in link : LinkSeen default LinkSeen::connected { ref varies :> browser.station; }
        in able : HaltAble default HaltAble::canSend {
            ref varies :> browser.station.transmit; ref variesToo :> browser.station.config; }
        objective { verify 'CL-010-08'; verify 'CL-037-03'; }
    }

    requirement <'CL-010-14'> 'StationTime shown' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show the station's time and the progress of its period
             on StationTime, never on the browser's clock (WstxStationLink::StationTick).
             The top bar shows StationTick::utcMs as UTC; from a loss of the link until it is
             connected again it is marked stale (Link).
             Beside the message lines a bar shows the part of the current period gone by
             (StationTick::periodMs), restarting at each period start; it is red in a period
             of the own Tx parity (WstxQsoControl::QSOStatus::parity) while
             QSOStatus::transmissionOn, and whenever StationTick::transmitting; green
             otherwise.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-010-009'> 'The station\'s UTC and the period bar' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def ParityShown { enum otherParity; enum ownWithTransmission; }
        in transmitting : Boolean default false {
            ref varies :> browser.station.tick.transmitting; }
        in parity : ParityShown default ParityShown::otherParity {
            ref varies :> browser.station.qso; }
        in lost : Boolean default false { ref varies :> browser.station; }
        objective { verify 'CL-010-14'; }
    }

    requirement <'CL-003-04'> 'The link to the station' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST hold one socket to its station, show every view as
             stale while it is lost, open a new one by itself, and never show a value of an
             earlier start of the station (Link).
             The page opens its one socket as WstxStationLink::SocketProtocol says, asks
             station.get and the subscription of FrontendDisplayChoices::display, and is connected
             from the answer station.status on (Link).
             From a loss until connected again every region keeps its last values marked
             stale, and the error field shows the link's entry only
             (WstxLowerPanel::'CL-037-02').
             When a view, an event, a row or an answer names a boot_id other than the one the
             page's values belong to, every region drops its values at once and shows what a
             freshly loaded page shows before its first views; an answer of another start is
             not used, but the answer to a Halt, which shows as 'CL-037-03' says. Once the new
             start's views have come, the page equals a freshly loaded one, without a reload.
             Its socket is web's (WstxListener::'CL-003-02'): the opening of this page's socket,
             its station.get and subscription, and their answers on that socket
             (BrowserOperations::stationStatus, subscriptionAnswer). */
        require WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-021-007'> 'A lost link, its retries and a new start' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def ReturnAt { enum firstAttempt; enum afterThree; }
        enum def BootSeen { enum same; enum newBoot; enum lateAnswer; }
        in back : ReturnAt default ReturnAt::firstAttempt { ref varies :> browser.station; }
        in boot : BootSeen default BootSeen::same { ref varies :> browser.station.views; }
        in displayChange : Boolean default false { ref varies :> browser.displayChoices.display; }
        objective { verify 'CL-003-04'; }
    }

    requirement <'CL-051-02'> 'A new client of the station taken up' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST load itself again when the station serves another
             client than its own, keeping FrontendDisplayChoices.
             When station.status names a build other than the page's own
             (WstxListener::ClientBuild), the page loads itself again, once per build in this
             window.
             It waits while WstxQsoControl::QSOStatus::otherCallsign is present or
             QSOStatus::transmissionOn, while WstxTransmitControl::TransmitStatus::tune, while a
             confirmation is open or Settings has unsaved changes; the error field then shows
             'Station updated · reload', whose click loads the page again.
             A station.status of a build the page loaded for already shows the entry and loads
             nothing by itself.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    requirement <'CL-051-03'> 'Station data not understood' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show nothing of a view, an answer or a row that is not
             of the form of its item, and tell the operator.
             The error field shows 'Station data not understood (<which>) · reload', whose
             click loads the page again; the next one of that kind in its form clears the
             entry.
             The page checks nothing else of what the station gives it, which is the
             product's: only a page of another build than its station's, until it loads again
             ('CL-051-02'), can meet a view, an answer or a row not of the form it reads.
             A message of the socket's protocol whose data is not of its item's form is this
             requirement's: it is not shown, its entry shows, and the link stays (Link).
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-051-002'> 'A new client and data not understood' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def BuildSeen { enum own; enum other; enum otherReloaded; }
        enum def DataForm {
            enum ofItsForm;
            enum viewNotOfItsForm {
                doc /* A view not of the form of its item; the next of its kind is of it. */ }
            enum socketMessageNotOfItsForm {
                doc /* A message of the socket's protocol whose data is not of its item's form:
                     the link stays. */ }
        }
        in build : BuildSeen default BuildSeen::own {
            ref varies :> browser.station.stationStatus; }
        in hold : Boolean default false { ref varies :> browser.station.qso; }
        in form : DataForm default DataForm::ofItsForm { ref varies :> browser.station; }
        objective { verify 'CL-051-02'; verify 'CL-051-03'; }
    }

    requirement <'CL-010-07'> 'Each readiness shown by itself' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show the readiness of each function of the station by
             itself, from its own view, and a readiness it does not know as not known.
             Settings > Advanced shows the readiness of audio (WstxAudioControl::AudioStatus),
             Rx control (WstxReceiveControl::ReceiveReading), Tx control
             (WstxTransmitControl::TransmitStatus::condition with its reason), the radio
             (WstxKeying::RadioReadiness with its reasons), the clock
             (WstxStationTime::ClockReadiness), the log (WstxLogControl::LogReadiness) and udp
             (WstxUdpControl::UDPReadiness, with its udpTargetError),
             each in words; a connected link says nothing of any of them.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-007-002'> 'The operating screen and its readinesses' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def WindowSize { enum wide; enum narrow; }
        enum def ViewsCome { enum every; enum oneMissing; }
        enum def ReadinessShown { enum allReady; enum audioUnavailable; }
        enum def SelectionChange {
            enum 'none'; enum whileIdle; enum duringQSOConfirmed;
            enum duringQSODeclined;
        }
        enum def LogbookUse { enum closed; enum opened; }
        enum def ShackGrid {
            enum given;
            enum empty { doc /* Needs ThemeSwitch::bySun: the theme stays as by hand. */ }
        }
        in window : WindowSize default WindowSize::wide {
            ref varies :> browser.operator.window.widthPx;
            ref variesToo :> browser.operator.window.heightPx; }
        in secondPress : Boolean default false { ref varies :> browser.operator.input; }
        in newStart : Boolean default false { ref varies :> browser.station.views; }
        in views : ViewsCome default ViewsCome::every { ref varies :> browser.station.views; }
        in readiness : ReadinessShown default ReadinessShown::allReady {
            ref varies :> browser.station.audio; }
        in selection : SelectionChange default SelectionChange::'none' {
            ref varies :> browser.operator.input; ref variesToo :> browser.station.qso; }
        in theme : ThemeSwitch default ThemeSwitch::manual {
            ref varies :> browser.displayChoices.themeSwitch; }
        in logbook : LogbookUse default LogbookUse::closed {
            ref varies :> browser.operator.input; }
        in grid : ShackGrid default ShackGrid::given { ref varies :> browser.station.shack; }
        objective { verify 'CL-010-16'; verify 'CL-010-07'; }
    }

    requirement <'CL-111-04'> 'The transmit line' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show at all times, in the top bar at every width,
             whether the station transmits next and why not, from the views of the QSO and
             of Tx control (TxLine); the line takes no input.
             While WstxQsoControl::QSOStatus::transmissionOn: TxLine::on, and
             TxLine::onAutoOperation while WstxAutoControl::AutoActivity::condition is on and
             QSOStatus::transmissionOn. Otherwise the text of QSOStatus::stopCause.
             While WstxTransmitControl::TransmitStatus::refusal is present, ' · not sent: ' and
             the refusal in words follow; for the cause refused they stand in the place of the
             cause's text.
             While TransmitStatus::condition is halting, ' · stopping' follows; while checking,
             ' · Tune checks the radio'.
             The QSO pane's badge (WstxQsoPane::'CL-037-04') stays.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def TxLine {
        doc /* The texts of the transmit line: on and onAutoOperation, and one for each literal
             of WstxQsoControl::TransmissionStop, named as it; <N> is
             WstxQsoControl::QSOShared::repetitionLimit, <reason> the refusal in words
             (WstxQsoControl::QSOStatus::stopRefusal). */
        attribute on : String = "Tx on";
        attribute onAutoOperation : String = "Tx on · Auto";
        attribute startup : String = "Tx off";
        attribute qsoCompleted : String = "Tx off · QSO complete";
        attribute qsoCancelled : String = "Tx off · QSO cancelled";
        attribute halt : String = "Tx off · halted";
        attribute txWatchdog : String = "Tx off · Tx watchdog: same message sent <N> times";
        attribute refused : String = "Tx off · not sent: <reason>";
        attribute radioOrOutputLost : String = "Tx off · radio lost";
    }

    requirement <'CL-017-01'> 'The help' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST offer the help: the keys, the pointer's actions, the
             station's version, the notice, the license and the sources.
             ? in the top bar opens it over the screen (Overlay::help). It shows the keys of
             'CL-010-08' and what the pointer does in the waterfall and in Band Activity; the
             station's version
             and build (station.status); the notice that this program is an independent port
             of WSJT-X, not made or endorsed by its authors; its license, GPL-3.0-only, with
             the license's text; the sources it uses: WSJT-X, AD1C's CountryFile, Club Log's
             Most Wanted list and PSK Reporter; links to WSJT-X's online User Guide, and to the
             station's own guide where there is one.
             A control of a radio function the radio lacks
             (WstxRadioControl::RadioStatus::abilities) is disabled, its help '<radio> cannot
             <function> over CAT'; a band or working frequency outside the radio's transmit
             ranges (RadioStatus::txRanges) is disabled, its help '<radio> cannot transmit on
             <band>'.
             It acts on the events of the view radio and on station.status on this page's
             socket: each change of RadioStatus::abilities or txRanges disables or enables its
             controls anew, and station.status gives the version and build it shows. */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-017-001'> 'Help, notices and what the radio cannot do' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def RadioLimit { enum 'none'; enum lacksFunction; enum bandOutside; }
        in radio : RadioLimit default RadioLimit::'none' { ref varies :> browser.station.radio; }
        objective { verify 'CL-017-01'; }
    }
}
