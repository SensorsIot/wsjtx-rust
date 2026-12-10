package WstxSignalArea {
    private import ScalarValues::*;
    private import WstxBrowserClientPart::BrowserClient;
    private import WstxStationLink::SpectrumDetail;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* The signal area: the waterfall of 0 to 3000 Hz with its rulers and spectrum line,
         its colours, the Rx and Tx lines on it, the Rx/Tx strip, the marks of the FreeSlots
         and the last SWR. */

    requirement <'CL-006-08'> 'The signal area' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST show the station's rows over 0 to 3000 Hz as a
             waterfall, newest on top, with the frequency ruler, the Rx/Tx strip, the FreeSlots
             and the last SWR.
             Across the screen's width above the workspace: the frequency ruler of 0 to 3000
             Hz, the waterfall below it with a ruler of seconds at its side, the spectrum line
             above it while FrontendDisplayChoices::spectrumLine, the Rx/Tx strip below. The whole
             span fits the width at every width. The divider below sets the area's height by
             pointer, kept as FrontendDisplayChoices::signalHeightPx; at the default height and
             speed the waterfall
             shows about two FT8 periods.
             The waterfall takes the rows of FrontendDisplayChoices::display (detail the detailed
             rows, thin the thin rows, off none; WstxStationLink::DisplayRows); a row is drawn
             as the station gave it, each level in its own cell, without smoothing, older rows
             moving down at the time scale of 'CL-054-02'. A row the station did not give
             within its window is a grey gap, and only such a row. A thin line without text
             crosses the waterfall at the start of each period. Rows are drawn in the order of
             their sequence: a detailed row that comes late after a stall is drawn in its
             place, a thin row the station paced out between two sent rows is drawn with the
             next.
             Each run of rows marked tx is one thin dark red band in the place of its time; a
             row missing between two tx rows of one period belongs to the band; the ruler of
             seconds stays true beyond the band; in every theme the waterfall keeps its dark
             ground and the band its dark red.
             A new source begins an empty waterfall, and so do a change of the selection's band
             or OperatingMode and a new start of the station; after a loss of audio the rows
             stay, with one grey gap row for the loss (WstxBandActivityPane::'CL-057-03').
             The pointer over the waterfall reads the frequency and the level under it.
             Each FreeSlot of WstxQsoControl::FreeSlotStatus::freeSlots is a green bar,
             FreeSlotMarks::barHeightPx high, in the ruler directly above the waterfall over
             its range, always, whoever runs the QSO; two
             touching ranges show a gap between their bars; the bars carry no text and take no
             input; their green stands apart from the Rx and Tx lines and the ruler in every
             theme. Each view redraws them; no view, a view without ranges, a new start and the
             display off remove them.
             The strip ends with SWR and the SWR of
             WstxTransmitControl::TxLevelStatus::meters with one decimal while
             TxLevelStatus::managed and a reading exists; it stays until a newer one, also
             after its transmission or Tune and across a change of band; above
             SWRValue::redAboveSWR in the error colour; it takes no input.
             It takes the events of the views and reads it names, and the rows and the tick, on
             this page's socket (BrowserOperations), each as SocketProtocol gives it
             (WstxListener::'CL-003-02'). */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @DiffersFromSource {
            what = "WSJT-X takes no receive audio while it transmits (its audio input is "
                + "suspended, suspendAudioInputStream of widgets/mainwindow.cpp) and draws "
                + "nothing in its waterfall for that time; the station shows each run of rows "
                + "marked tx as one thin dark red band in the place of its time, the rule of "
                + "'CL-006-08'.";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def FreeSlotMarks {
        doc /* The bars of the FreeSlots ('CL-006-08'), in CSS pixels. */
        attribute barHeightPx : Integer = 8;
    }
    attribute def SWRValue {
        doc /* The SWR of the strip ('CL-006-08'). */
        attribute redAboveSWR : Real = 2.0;
    }

    verification <'TC-010-003'> 'The waterfall, its rows and its marks' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def RowFlow {
            enum continuous; enum gap; enum lateAfterStall; enum thinPacedOut; enum txRun;
        }
        enum def SourceChange { enum same; enum newSourceOrBand; enum afterLoss; }
        enum def FreeSlotRanges { enum ranges; enum touching; enum 'none'; }
        enum def SwrShown { enum reading; enum aboveRed; enum notManaged; }
        enum def DividerInput { enum 'none'; enum dragged; }
        enum def ReadoutInput { enum 'none'; enum pointer; }
        in display : SpectrumDetail default SpectrumDetail::detail {
            ref varies :> browser.displayChoices.display; }
        in rows : RowFlow default RowFlow::continuous {
            ref varies :> browser.station.detailedSpectrum;
            ref variesToo :> browser.station.spectrum; }
        in source : SourceChange default SourceChange::same {
            ref varies :> browser.station.receiveReading;
            ref variesToo :> browser.station.selection; }
        in freeSlots : FreeSlotRanges default FreeSlotRanges::ranges {
            ref varies :> browser.station.freeSlotStatus; }
        in swr : SwrShown default SwrShown::reading { ref varies :> browser.station.txLevel; }
        in spectrumLine : Boolean default false {
            ref varies :> browser.displayChoices.spectrumLine; }
        in divider : DividerInput default DividerInput::'none' {
            ref varies :> browser.operator.input; }
        in readout : ReadoutInput default ReadoutInput::'none' {
            ref varies :> browser.operator.input; }
        objective { verify 'CL-006-08'; }
    }

    requirement <'CL-054-02'> 'The waterfall\'s colours' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST colour the waterfall by one fixed mapping of level to
             colour, as WSJT-X's Wide Graph.
             The black of the scale lies DisplayLevels::referenceDbfs below full scale, moved
             by FrontendDisplayChoices::sensitivityDb (WSJT-X's Zero); the scale spans
             FrontendDisplayChoices::rangeDb (WSJT-X's Gain).
             No level follows the signal over time, and a new source changes none.
             Below the scale is dark, above it the strongest colour, a gap grey.
             FrontendDisplayChoices::flatten evens out the passband's shape across frequency in each
             row as WSJT-X's flattening; it changes no level over time, and the readout keeps
             the station's level.
             The spectrum line's scale runs from the scale's black to full scale.
             FrontendDisplayChoices::speed, in steps of DisplayLevels::speedStep, sets the
             waterfall's time scale.
             Sensitivity, Range and Speed sit in a corner of the waterfall with their values,
             Flatten and the spectrum line in Settings > Display; every choice applies at
             once.
             It colours each row of the waterfall as the row comes on this page's socket
             (DisplayRows), and every row again at a change of FrontendDisplayChoices' levels. */
        assume WstxListener::'CL-003-02' {
            in :>> web = ownStation.backend.web; in :>> backend = ownStation.backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Wide Graph (Zero, Gain, Flatten)";
        }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    attribute def DisplayLevels {
        doc /* The values of 'CL-054-02'. */
        attribute referenceDbfs : Integer = -85;
        attribute speedStep : Real = 0.5;
    }

    verification <'TC-010-006'> 'Levels to colours in the waterfall' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        in sensitivity : Integer default 0 { ref varies :> browser.displayChoices.sensitivityDb; }
        in range : Integer default 50 { ref varies :> browser.displayChoices.rangeDb; }
        in speed : Real default 1.0 { ref varies :> browser.displayChoices.speed; }
        in flatten : Boolean default false { ref varies :> browser.displayChoices.flatten; }
        objective { verify 'CL-054-02'; }
    }

    requirement <'CL-050-01'> 'The offsets set from the waterfall and the strip' {
        subject browser : BrowserClient;
        in ref ownStation : WstxShack::OwnStation;
        doc /* The browser client MUST set the Rx and Tx offsets from the waterfall and from
             the Rx/Tx strip, each by one WstxQsoControl::SetAudioOffset, on one frequency
             scale.
             In the waterfall a click gives SetAudioOffset of txOffsetHz, a double-click of
             rxOffsetHz and txOffsetHz together; a key held with the click changes nothing, the
             other mouse button sets nothing. The Rx line (green) and the Tx line (red) run over the
             waterfall's height without text; each is dragged to a new place, and its release gives
             one SetAudioOffset. No pointer action switches transmission on.
             The strip, in one line: Rx with its offset and - and +, Tx with its offset and -
             and +, Tx=Rx, Rx=Tx, then the SWR ('CL-006-08'). An offset is typed in whole Hz,
             or stepped by RxTxStrip::stepHz with the buttons, the wheel or the arrow keys, by
             shiftStepHz with Shift; each change gives one SetAudioOffset; the fields show
             WstxQsoControl::QSOStatus::rxOffsetHz and txOffsetHz only.
             The waterfall's own width carries 0 Hz at its left edge and 3000 Hz at its right;
             the pointer, the two lines and the ruler's ticks use this one scale at every
             width, display choice and pixel density. Each line marks the lowest tone of the
             signal and carries WSJT-X's bracket of its colour at the top over the width the
             signal takes by the OperatingMode. An offset beyond the scale (the offsets run up to
             WstxHoldTx::OffsetLimits::rxMaxHz and txMaxHz) shows in the strip only, and its line is
             not drawn, as WSJT-X draws no marker outside the span of its Wide Graph; a
             DecodedMessage beyond the scale shows in Band Activity alone.
             While AutoOperation is on these inputs give nothing (ControlRule,
             WstxOperatingScreen::'CL-010-16').
             A typed offset that is not a whole number of Hz is not sent; the result line says
             'Frequency must be a whole number of Hz'.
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
            reference = "WSJT-X at the behaviour baseline: the Wide Graph's Rx and Tx markers "
                + "(widgets/plotter.cpp)";
        }
        @DiffersFromSource {
            what = "WSJT-X's Wide Graph sets the Rx offset on a click, the Tx offset on a "
                + "Shift+click or a click of the other button and both on a Ctrl+click or a "
                + "double-click of the other button (CPlotter::mouseReleaseEvent, "
                + "mouseDoubleClickEvent); the station sets the Tx offset on a click and both on "
                + "a double-click, and a key held or the other button sets nothing, the rule of "
                + "'CL-050-01'.";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def RxTxStrip {
        doc /* The steps of the strip ('CL-050-01'). */
        attribute stepHz : Integer = 1;
        attribute shiftStepHz : Integer = 10;
    }

    verification <'TC-010-008'> 'The offsets from the pointer and the strip' {
        subject browser : BrowserClient;
        @CaseLevel { level = 3; }
        enum def OffsetInput {
            enum click; enum doubleClick; enum rxDragged; enum txDragged; enum otherButtonOrKey;
            enum typed; enum stepped; enum arrowShift; enum txEqualsRx; enum rxEqualsTx;
            enum beyondScale { doc /* An offset typed above 3000 Hz. */ }
        }
        in input : OffsetInput default OffsetInput::click { ref varies :> browser.operator.input; }
        in autoOperationOn : Boolean default false { ref varies :> browser.station.auto; }
        in operatingMode : OperatingMode default OperatingMode::ft8 {
            ref varies :> browser.station.selection;
        }
        objective { verify 'CL-050-01'; }
    }
}
