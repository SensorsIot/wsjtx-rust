package WstxBandActivityPane {
    private import ScalarValues::*;
    private import WstxBrowserClientPart::BrowserClient;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* Band Activity: the decoded stations of the latest periods, their order, colours and
         marks, what the pointer and the keys do on a row, and the OperatingStrategy line above
         it with the ignore list. */

    requirement <'CL-010-09'> 'Each DecodedMessage in Band Activity' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show each DecodedMessage of the periods Band Activity shows
             as one row of the columns of RowColumn, from the read readDecodedMessages
             (WstxReceiveControl::DecodedMessagesPage) and their facts (the view decodedFacts,
             WstxRankingControl::DecodedMessageAnnotation).
             An empty Band Activity shows: 'Listening for <OperatingMode>' until the current
             source's first view; 'Receive not ready · <reason in words>' while
             WstxReceiveControl::ReceiveReading is not ready; 'No stations decoded' for a
             complete view without DecodedMessages, 'No stations decoded in partial attempt' for
             one not complete; 'Loading latest decode' while a view's DecodedMessages are read.
             Rows are as tight as the normal size of text allows; with a touch pointer a row
             stays tall enough to tap; on a narrow window a row is a compact row of two lines
             without headers.
             Sorting, colouring and the marks are the page's alone and change nothing at the
             station.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Band Activity's columns, the a-priori "
                + "marker and the question mark of a DecodedMessage of low confidence";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    enum def RowColumn {
        doc /* The columns of a row, left to right, each with its header. */
        enum utc {
            doc /* UTC: the start of the DecodedMessage's period, HH:MM:SS in FT8, HH:MM:SS.S
                 in FT4. */ }
        enum db { doc /* dB: the SNR, a plain whole number. */ }
        enum dt {
            doc /* DT: signed, one decimal, +0.0 for zero; the unavailable mark while the
                 source has no tie to StationTime. */ }
        enum freq { doc /* Freq: the lowest tone in Hz. */ }
        enum 'message' {
            doc /* Message: the text as the station gives it, a hashed callsign as <CALLSIGN> or
                 <...>; after it, apart, aN for a DecodedMessage decoded with a-priori help (N
                 up to 8) and WSJT-X's ? for a DecodedMessage of low confidence. */ }
        enum dxcc {
            doc /* DXCC: the shown name of the OtherStation's DXCCEntity
                 (DecodedMessageAnnotation::dxccEntity), its continent and zones on the pointer. */
                 }
        enum distance {
            doc /* Dist: to a grid in the message, with the azimuth to it (4523 km 285°); else
                 to the OtherStation's DXCCEntity, DecodedMessageAnnotation::dxccEntity's
                 DisplayedDXCCEntity::km written ~n km; in miles while
                 FrontendDisplayChoices::distanceInMiles. */ }
    }

    verification <'TC-007-006'> 'A DecodedMessage\'s row' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def MessageKind {
            enum standardWithGrid;
            enum hashedCallsign;
            enum aPriori;
            enum lowConfidence;
            enum noGrid;
        }
        enum def EmptyStatus {
            enum withDecodedMessages; enum noViewYet; enum receiveNotReady; enum completeEmpty;
            enum partialEmpty; enum decodedMessagesRead;
        }
        enum def WindowSize { enum wide; enum narrow; }
        in operatingMode : OperatingMode default OperatingMode::ft8 {
            ref varies :> browser.station.selection;
        }
        in 'message' : MessageKind default MessageKind::standardWithGrid {
            ref varies :> browser.station.decodedMessagesPage; }
        in facts : Boolean default true { ref varies :> browser.station.decodedFacts; }
        in empty : EmptyStatus default EmptyStatus::withDecodedMessages {
            ref varies :> browser.station.receiveReading; }
        in miles : Boolean default false { ref varies :> browser.displayChoices.distanceInMiles; }
        in window : WindowSize default WindowSize::wide {
            ref varies :> browser.operator.window.widthPx;
            ref variesToo :> browser.operator.window.heightPx; }
        in tied : Boolean default true { ref varies :> browser.station.decodedMessagesPage; }
        objective { verify 'CL-010-09'; }
    }

    requirement <'CL-057-03'> 'The latest periods' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show in Band Activity the latest period on top with all
             its DecodedMessages, and below a divider with its UTC the latest period of the other
             parity, from the latest period's view of the read receiveStatus
             (WstxReceiveControl::ReceiveReading::latestPeriodSpan,
             WstxDecodedMessages::PeriodSpan). When a period's view comes, the older shown period of
             its parity goes; a view of the same parity as the one before leaves the latest alone.
             Older periods are neither kept nor read again; after the page is loaded only the latest
             period shows until the next comes. Band Activity has no Erase.
             A new source (WstxDecodedMessages::SourceIdentity) begins an empty Band Activity, and
             so do a change of the selection's band or OperatingMode and a new start of the
             station; but a new source after a loss of audio (ReceiveReading::live.lossEpochs
             grew, the OperatingMode and the band unchanged) keeps the shown periods until the
             first period of the new source comes, each row bound to the source it came from;
             the error field shows nothing for it.
             While the latest view is transmitted (PeriodSpan::transmitted), Band Activity
             shows one row 'Tx <UTC> · this station transmitted · no decode' on top and its
             header reads 'Tx · <OperatingMode> period <UTC> UTC · this station transmitted, no
             decode'; the period below stays with its divider, and no 'No stations decoded' is
             added. When the next period comes, the Tx row goes.
             Each period is ordered as 'CL-055-04' says.
             While the activity in force is hound (WstxQsoControl::QSOStatus::activity), a
             DecodedMessage that carries a Fox's code (WstxSpecialActivities::'CL-024-07') is
             not shown unless the shack's WstxQsoControl::QSOShared::showFoxCodes is on, and one
             with the code 000000 never; each QSOStatus::foxVerification the page sees shows as
             one row, Freq its offsetHz and Message '<callsign> verified' or '<callsign>
             invalid', last in the period of its periodStartUTC while that period is shown; the
             row has no colour and takes no input.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the display survives an audio gap";
        }
        @DiffersFromSource {
            what = "WSJT-X keeps a running list in Band Activity until its Erase; the station "
                + "shows the latest period of each parity, each in its ranked order, and has no "
                + "Erase, the rule of 'CL-057-03'.";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-057-004'> 'The latest even and odd periods' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def NextPeriod { enum otherParity; enum sameParity; enum transmitted; }
        enum def SourceChange {
            enum same;
            enum newSourceBandOrOperatingMode;
            enum newSourceAfterLoss;
        }
        in next : NextPeriod default NextPeriod::otherParity {
            ref varies :> browser.station.receiveReading; }
        in source : SourceChange default SourceChange::same {
            ref varies :> browser.station.receiveReading;
            ref variesToo :> browser.station.selection; }
        in scrolled : Boolean default false {
            doc /* true: the list scrolled down when the next period's view comes. */
            ref varies :> browser.operator.input; }
        enum def FoxCodeShown {
            enum notHound;
            enum hidden { doc /* Needs the Hound and a DecodedMessage with a Fox's code. */ }
            enum shown { doc /* Needs the Hound, a Fox's code and showFoxCodes on. */ }
            enum checked { doc /* Needs the Hound and a QSOStatus::foxVerification. */ }
        }
        in foxCode : FoxCodeShown default FoxCodeShown::notHound {
            ref varies :> browser.station.qso; ref variesToo :> browser.station.shack; }
        objective { verify 'CL-057-03'; verify 'CL-113-01'; }
    }

    requirement <'CL-057-01'> 'A new period shown at once' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST read a new period's DecodedMessages at once when its view
             comes, page after page until it holds them all, and show each row as soon as it holds
             it (the read readDecodedMessages, WstxReceiveControl::ReadDecodedMessages).
             The page reads no DecodedMessages on a timer.
             Each command or read of its controls goes as one LinkExchange
             (WstxListener::'CL-003-08'), and its answer is the answer to that request
             (StationRequest::commandId; a read's answer names its read).
             It starts the read at the event of the read receiveStatus on this page's socket
             whose latestPeriodSpan is a period view it has not read
             (WstxDecodedMessages::PeriodSpan: its source, from firstSequence up to nextSequence),
             and reads that period's DecodedMessages. */
        require WstxListener::'CL-003-08' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-057-001'> 'A new period at once' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def DecodedMessagePages { enum onePage; enum severalPages; }
        in decodedMessagePages : DecodedMessagePages default DecodedMessagePages::onePage {
            ref varies :> browser.station.decodedMessagesPage; }
        objective { verify 'CL-057-01'; }
    }

    requirement <'CL-055-04'> 'The order of Band Activity' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST order each period of Band Activity by the QSOValue of
             its rows, best first, or by a column the operator chooses
             (FrontendDisplayChoices::sortField, sortDescending).
             Until the view ranked of a period has come, and while it ranks none of the
             period's rows (WstxRankingControl::RankedList::offBand), the QSOValue of a row
             is, best first: 1 a message to the shack's callsign; 2 a DXCCEntity or a
             continent not WorkedBefore (WstxRankingControl::DecodedMessageAnnotation::flags);
             3 the same on the band; 4 a CQ or ITU zone not WorkedBefore, also on the band; 5
             a grid not WorkedBefore, also on the band; 6 a callsign not WorkedBefore, also on
             the band; 7 none of these. Equal QSOValues follow the SNR, strongest first, then
             the order of decoding.
             Once the view ranked of a period ranks rows, the period stands in this order: the
             OtherStation's rows
             ('CL-050-02'); the rows with a RankingResult, in the order of the view ranked
             (WstxRankingControl::RankedList::rankingResults); the rows without one, in their order
             of decoding. A row to the shack's callsign stands where its RankingResult stands; under
             a contest the rows to the shack's callsign stand first after the OtherStation's rows.
             No flag orders Band Activity then.
             A click on the header of Freq, dB, DT or Message, or Enter or Space on it, orders
             by that column, dB strongest first and the others from the lowest; a second click
             turns the direction; the header of DXCC returns to
             the QSOValue. A row whose value is not known goes last in either direction. The
             choice is FrontendDisplayChoices::sortField and sortDescending.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-055-006'> 'Band Activity by QSOValue or by a column' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def OrderSource { enum rankedCome; enum noViewRanked; enum contest; }
        enum def ReloadAt { enum 'none'; enum afterColumnSort; }
        enum def SortInput {
            enum byQSOValue; enum columnHeader; enum sameHeaderAgain; enum dxccHeader;
            enum dbHeader { doc /* The header of dB: strongest first. */ }
        }
        in operatingStrategy : OrderSource default OrderSource::rankedCome {
            ref varies :> browser.station.ranked; }
        in sort : SortInput default SortInput::byQSOValue { ref varies :> browser.operator.input; }
        in unknown : Boolean default false { ref varies :> browser.station.decodedFacts; }
        in reload : ReloadAt default ReloadAt::'none' { ref varies :> browser.operator.input; }
        objective { verify 'CL-055-04'; }
    }

    requirement <'CL-050-02'> 'The colours and marks of Band Activity' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST colour and mark each row of Band Activity as WSJT-X
             colours its lines: by the first RowMark that applies, in the colour of the highest
             HighlightSlot that is on and applies to it.
             The HighlightSlots that are on are FrontendDisplayChoices::highlight. ownCallsign
             applies to a message whose first callsign is the shack's callsign, also as a
             filled-in hash or in a nonstandard message; ownCallsignSecond to a message that
             names the shack's callsign other than as its first; each HighlightSlot of a
             notWorkedBefore kind to the OtherStation of a DecodedMessage whose
             WstxRankingControl::DecodedMessageAnnotation::flags carry it; cq to every CQ, QRZ, 73
             or RR73 message. A row without such a HighlightSlot has no colour:
             WstxRankingControl::WorkedBefore colours nothing.
             An OtherStation row (RowMark::otherStation, while WstxQsoControl::QSOStatus::qso
             names its OtherStation, from the preparation to its end) stands at the top of its
             period above a red divider, newest period first, with a red bar at its left, ◆ QSO
             after its message and the message in bold, without a HighlightSlot's colour. callsMe:
             the whole row in ownCallsign's colour, also when WorkedBefore is true for its
             OtherStation. ownCallsignSecond: the whole row in ownCallsignSecond's colour. With its
             HighlightSlot off, a row of either of the two is coloured as the next RowMark that
             applies colours it.
             highlightWholeRow: the whole row in the colour of the highest HighlightSlot that is on
             and applies, of the notWorkedBefore kinds and cq. plain: no colour.
             A row with a reason that its colour does not show carries one tip line on the
             pointer and on focus: per kind (continent, DXCC, zone, grid, callsign) the strongest
             reason that is on, as 'New continent <cont>' or 'New continent on <band>', 'New
             DXCC' or 'New DXCC on <band>', 'New CQ zone <cq>', 'New ITU zone <itu>' or their
             forms on <band>, 'New grid <square>' or 'New grid on <band>', 'New call' or 'New
             on <band>'; then the RankingResult: 'Rank #<rank + 1>', under a contest 'Rank
             #<rank + 1>' followed by ' · new multiplier' while
             WstxRankingControl::ContestRankingResult::newMultiplier and ' · <points> points'
             while its points are known, for a
             WstxRankingControl::RankingResult::grey row 'Directed CQ, not calling us: the
             strategy skips it, a double-click warns', for a DuplicateQSO 'Dupe
             in the contest period'; joined by ' · '. The kinds stand in the order continent,
             DXCC, zone, grid, callsign; while an OperatingStrategy whose operatingStrategyClass is
             operatingStrategy is active, a kind stands at the place of its first criterion in
             WstxRankingControl::RankingKeys::order (continent notWorkedBeforeContinent; DXCC
             notWorkedBeforeDXCCEntity, notWorkedBeforeDXCCEntityBand,
             notWorkedBeforeDXCCEntityBandOperatingMode; zone notWorkedBeforeCQZone,
             notWorkedBeforeItuZone; grid notWorkedBeforeGrid, notWorkedBeforeGridBand;
             callsign notWorkedBeforeCallsign, notWorkedBeforeCallsignBand), the kinds it does
             not name after them in that order. The DXCCEntity, the continent, the distance and
             a call to the station are not in the tip.
             What ranking says of a row never colours it: under a contest a DuplicateQSO
             (ContestRankingResult::duplicateQSO) and a RankingResult::grey row are dimmed, in
             their colour with fainter text, and a new Multiplier shows in the tip.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: DecodeHighlightingModel, its colours, "
                + "priority and defaults";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    enum def RowMark {
        doc /* The mark of a row, highest first; a row takes the first that applies.
             otherStation: its OtherStation is the OtherStation of the QSO in progress (the
             view qso).
             callsMe: a message whose first callsign is the shack's callsign, from another
             station.
             ownCallsignSecond: a message that names the shack's callsign other than as its
             first.
             highlightWholeRow: a CQ, QRZ, 73 or RR73 message with a HighlightSlot that is on
             and applies.
             plain: everything else. */
        enum otherStation;
        enum callsMe;
        enum ownCallsignSecond;
        enum highlightWholeRow;
        enum plain;
    }

    verification <'TC-050-002'> 'The colours, marks and tip' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def HighlightSlotsOn {
            enum defaults;
            enum ownCallsignOffOnCallsMe;
            enum highlightSlotOffOnHighlightWholeRow;
        }
        enum def TipOperatingStrategy {
            enum operatingStrategy;
            enum contest { doc /* A new Multiplier with its points. */ }
            enum greyRow;
            enum duplicateQSO { doc /* Needs a contest: the row dimmed. */ }
        }
        in mark : RowMark default RowMark::plain {
            ref varies :> browser.station.decodedMessagesPage;
        }
        in highlightSlots : HighlightSlotsOn default HighlightSlotsOn::defaults {
            ref varies :> browser.displayChoices.highlight; }
        in operatingStrategy : TipOperatingStrategy
            default TipOperatingStrategy::operatingStrategy {
            ref varies :> browser.station.ranked; }
        objective { verify 'CL-050-02'; }
    }

    requirement <'CL-037-05'> 'What the pointer and the keys do on a row' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST give a row's callsign as the DX call on a click or a tap,
             call its station on a double-click or a double tap, and offer on the other button
             the one choice to ignore it, by one command each.
             A click, a tap, or Enter on a row with the focus, gives WstxQsoControl::SelectRow of
             the row's DecodedMessage (its source and sequence), whether the station transmits or
             receives and whether a QSO is in progress; what it changes stands in
             WstxStandardQso::'CL-010-26'.
             A double-click or a double tap gives WstxQsoControl::CallStation of the row's
             DecodedMessage, as WSJT-X's double-click with quick call, whether a QSO is in
             progress or not; what it does then stands in WstxQsoTransmit::'CL-111-02'. Refused
             cqDirectiveNotAnswerable, the confirmation directedCQ opens
             (WstxOperatingScreen::Confirmation, refusedCQDirective), whose confirm gives it
             again with cqDirectiveConfirmed. A double-click whose row is drawn again between
             its two clicks still calls. On a row of a QSO between others the CallStation's label
             in the result line is 'Call <callsign>', <callsign> the callsign that transmitted
             the row's message (ControlRule's '<control's name>',
             WstxOperatingScreen::'CL-010-16').
             The other button on a row offers one choice, 'Ignore <callsign>', <callsign> the
             callsign that transmitted the row's message, which gives
             WstxRankingControl::IgnoreCommand with that callsign and ignore true; a row offers
             nothing else. The offsets are set from the waterfall and the strip
             (WstxSignalArea::'CL-050-01').
             While AutoOperation is on, ControlRule's rule for it applies to the row
             (WstxOperatingScreen::'CL-010-16').
             Each command or read of its controls goes as one LinkExchange
             (WstxListener::'CL-003-08'), and its answer is the answer to that request
             (StationRequest::commandId; a read's answer names its read). */
        require WstxListener::'CL-003-08' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp "
                + "handleDecodeSelection with quick call";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-037-004'> 'A row\'s actions' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def RowInput {
            enum click; enum doubleClick;
            enum doubleTap { doc /* Needs a touch pointer. */ }
            enum otherButton;
        }
        enum def RowKind { enum cq; enum qsoBetweenOthers; }
        in qsoInProgress : Boolean default false { ref varies :> browser.station.qso; }
        in input : RowInput default RowInput::click { ref varies :> browser.operator.input; }
        in autoOperationOn : Boolean default false { ref varies :> browser.station.auto; }
        in row : RowKind default RowKind::cq { ref varies :> browser.station.decodedMessagesPage; }
        objective { verify 'CL-037-05'; }
    }

    requirement <'CL-039-04'> 'The OperatingStrategy line above Band Activity' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST offer above Band Activity the OperatingStrategy's selection,
             the ignore list and AutoOperation's line, and list only what the active
             OperatingStrategy lets through.
             In one line: the OperatingStrategy selector (the built-in OperatingStrategies of
             WstxStrategies::OperatingStrategiesStatus::builtins, Default first, and the saved
             ones of the view savedSharedFiles
             (WstxProfileAccess::SavedSharedFiles::operatingStrategies), grouped
             'Strategy' and 'Contest'; a choice gives
             WstxStrategies::SelectOperatingStrategy; choosing a contest OperatingStrategy opens
             the contest prompt (WstxSettings::'CL-097-12'), which reads the contests when it
             opens, and its choice gives SelectOperatingStrategy with that contest and its
             ContestTimes), 'edit' (the editor, WstxSettings::'CL-097-12'), 'Value' (the order
             back to the QSOValue, 'CL-055-04'), 'Show all', 'Ignored' and AutoOperation's line
             (WstxQsoPane::'CL-039-31'). A choice restarts nothing. An
             OperatingStrategiesStatus given unasked whose active OperatingStrategy is another
             than the one before shows a notice that names both, and the cause in words while
             OperatingStrategiesStatus::ended is present.
             While Show all is off, Band Activity lists only the rows the view ranked ranks,
             the messages to the shack's callsign and the OtherStation's rows; until the view
             ranked of a period has come, only the OtherStation's rows and those to the shack's
             callsign. Show all, off at each load and kept in the page only, shows every row in
             the order of 'CL-055-04'. Show all is offered under every OperatingStrategy.
             Under a contest the line shows the contest, its ContestTimes and the tally (qsos,
             Multipliers, score: WstxRankingControl::RankedList::tally of the view ranked); its
             rows are coloured and marked as 'CL-050-02' says; every row stays selectable with
             Show all.
             'Ignored' opens the ignore list over the workspace
             (WstxOperatingScreen::Overlay::ignoreList): its entries, a callsign or a pattern
             each, as the last WstxRankingControl::RankingStatus gave them, in their order; an
             entry added gives WstxRankingControl::IgnoreCommand with ignore true, one removed
             with ignore false, Clear WstxRankingControl::ClearIgnoreList; an entry the station
             refuses shows its refusal. An entry is also added from a row ('CL-037-05').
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

    verification <'TC-039-006'> 'The OperatingStrategy line' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def OperatingStrategyClass { enum operatingStrategy; enum contest; }
        enum def ShowAllUse { enum off; enum on; }
        enum def RankedUse { enum come; enum notCome; }
        enum def IgnoreChange { enum 'none'; enum added; enum removed; enum cleared; }
        enum def SelectInput { enum 'none'; enum choice; enum saveEndsSelection; }
        in operatingStrategy : OperatingStrategyClass
            default OperatingStrategyClass::operatingStrategy {
            ref varies :> browser.station.operatingStrategiesStatus; }
        in showAll : ShowAllUse default ShowAllUse::off { ref varies :> browser.operator.input; }
        in ranked : RankedUse default RankedUse::come { ref varies :> browser.station.ranked; }
        in ignore : IgnoreChange default IgnoreChange::'none' {
            ref varies :> browser.operator.input; }
        in 'select' : SelectInput default SelectInput::'none' {
            ref varies :> browser.operator.input;
            ref variesToo :> browser.station.savedSharedFiles; }
        objective { verify 'CL-039-04'; }
    }

    requirement <'CL-113-01'> 'Band Activity\'s rows and its jump to the top' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show Band Activity so that at each new period the list
             jumps to the top, best-ranked first; letters are never clipped, a row grows with
             its text, and at the default text size the pane shows at least 25 rows without
             scrolling.
             The list jumps to the top when a new period's view comes ('CL-057-03'), wherever
             the operator had scrolled it; between two periods it stays where he scrolls it.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }
}
