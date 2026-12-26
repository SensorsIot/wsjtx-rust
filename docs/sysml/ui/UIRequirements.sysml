package WsjtRustUIRequirements {
    doc /* The rules of the ShackUI and of the StationUI, and their test cases. */
    private import ScalarValues::*;
    private import WstxMarks::*;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustSettings::Theme;
    private import WsjtRustSettings::WaterfallRows;

    requirement <'CL-010-16'> 'The operating screen' {
        subject ui : WsjtRustUI::UI;
        doc /* Each UI MUST show the values its owners give and turn each act of the operator into
             one request to the owner of what the act changes, given as CL-073-01 says; a
             StationUI shows its station on one screen of its four parts, the ShackUI the shack
             as CL-010-30 says.
             In a StationUI the waterfall stands across the width at the top; below it Band
             Activity, and Rx Frequency to its right; the controls below the two lists.
             Each part shows the latest value each owner gives it. A value not given yet shows as
             not known, never as a default or a guess. No readiness is shown as following from
             another. A UI keeps no value of its own and judges nothing: an order, a colour, a
             mark, a free slot, a warning and a refusal show as their owner gives them; an order is
             shown as given or, where a rule names it, read from its last entry to its first
             (CL-042-07). There are three exceptions, the same in every UI. One is this fixed
             mapping of an owner's state to a colour or a severity: the period bar red while onAir,
             else green (CL-010-14); Tune red while the station's emergencyHaltCause is swrFault or
             tunePort::transmitterRefusal is swrFaultLasts (CL-037-04); the SWR in the error colour
             while the transmitter twin gives swrHigh or
             swrFault (CL-010-31); the Hound mark green while houndVerified, else red
             (CL-037-04); each ErrorEntry with the EntrySeverity it names (CL-037-02); and every
             text that stands on a highlight, of a row or of a HighlightClass in the editor
             (CL-097-12), black (0, 0, 0 in sRGB) or white (255, 255, 255) in every theme,
             whichever has the higher contrast ratio of WCAG 2 to that highlight, black where both
             are equal.
             The second is the seconds a UI counts by itself between two values of their owner, by
             the time passed since the last one came, in two places: the shack time, which runs on
             (CL-010-31), and the rest of the Tune (CL-037-04). The next value stands in its place
             at once. A value that is stale ('CL-003-04') or not given does not run, and the
             period bar stays as given (CL-010-14).
             The third is the UI's own check whether a typed text or a chosen file has the form its
             request needs, such as a number (CL-227-01, CL-050-01); where it has not, the UI gives
             nothing. Beside these, the strategies' editor of the ShackUI shows a value the
             operator has changed before the settings give it (CL-097-12).
             A refusal, by the owner or by the UI's own check, or a failure shows in words at the
             field or in the list it came from, in a tab of Settings (CL-227-01), the station's
             Settings (CL-227-02), the strategies' editor (CL-097-12) or the ignore list
             (CL-039-04), or in the question for new settings (CL-010-40), while that is open and
             until the next request given in it, but at a value of the strategies' editor as long
             as CL-097-12 says; one its owner gives as a value shows only where the rule on that
             value says (CL-050-05, CL-111-04, CL-037-02, CL-227-02), the band's as said below;
             every other, and one that comes with the act that closes its place, after that or while
             another tab is open, shows in the result line until the next request. In each of these
             places the outcome of a change shows as CL-073-01 says where a change has waited or was
             changed again. A request taken shows nothing more there. Each UI on a page has its own
             result line, and only a request given in that UI counts for it.
             From the answer to a ChooseBand that the operator link takes until the next request of
             the same StationUI, or until the BrowserPage is connected again ('CL-003-04'), that
             StationUI's result line shows bandRefusal (bandChoicePort) in words as the slice twin
             gives it, also when it is the same as before, following its changes, and is empty
             while it is absent. bandRefusal comes on the socket: until the new value is there the
             line can still show the one before. Once the BrowserPage is connected again, the line
             is empty of bandRefusal until the next such answer to a ChooseBand given there, also
             while bandRefusal still stands.
             Every text a UI shows, the messages of the operator link's refusals ('CL-003-12')
             among them, that speaks of the program as what the page is linked to, what answers
             it, its build or its start calls it the server, as does the text that asks the
             operator to allow its pop-ups. The shack stays the name of the operator's station,
             with its log, settings, time and radio, and the software keeps its name in Help and
             in its licence.
             A text of the station, a callsign or a message, shows as text. Lists, frequencies and
             messages stand in a fixed-width font.
             While Auto is on (autoPort::autoOn), every control and act of the StationUI whose
             request its owner refuses while Auto runs ('CL-119-09') is disabled, titled 'Auto
             is on: only the halts act'; a row of Band Activity offers 'Wanted' or 'Not wanted'
             alone (CL-037-05); a row of Rx Frequency, the waterfall and the strip give nothing;
             Halt QSO, Tune off while a Tune is on and Auto off stay.
             Every control shows a short help on hover and on focus: what it does and when, and
             while it is disabled, why.
             How the parts stand depends on whether the page is shown on a touch device.
             On every other device the four parts stand in the layout this rule gives in every
             window, that of a detached StationUI too: all at once, every part, every control and
             every line whole, none covering another, in a window with the ShackUI together with
             what it shows around them. The page never scrolls, neither down nor sideways; only
             lists scroll and, each in itself, the blocks of problems (CL-037-02) and an open
             overlay.
             What the layout of a window needs at full size is what that window shows. It includes
             the waterfall at its height (displaySettings.signalHeightPx), the 25 rows of Band
             Activity, the width at which a row of it holds the longest text of each column in one
             line (CL-113-01), and room for every line that can stand in the layout itself: the
             controls' block of problems (CL-037-02) and, but in the window of a detached
             StationUI, the ShackUI's (CL-010-31), each at its greatest height, the result lines,
             the line above Band Activity (CL-039-04, CL-057-03), the lines above Rx Frequency
             (CL-050-09), the transmit line (CL-111-04), Auto's line (CL-039-31) and the lines of
             CL-050-05. This room is kept whether the line shows or not, so that a line that comes
             or goes changes the size of nothing. Only while a line shown needs more room than is
             kept for it, as a long result line or several 'Logged' lines can, the layout needs
             that room too, and in a window without it everything becomes smaller until that line
             is whole as well. A question (CL-010-31, CL-010-32, CL-037-05, CL-010-40), every other
             overlay and the second Emergency halt (CL-037-03) lie over the screen, may cover it
             and change the size of nothing.
             In a window with room for this everything has its full size, and nothing is ever
             larger; one of screenLayout::fullSizeWidthPx by screenLayout::fullSizeHeightPx has
             this room while the waterfall has its default height and the browser its default text
             size. In a smaller window everything the page shows becomes smaller in the same
             measure, text, controls, waterfall and an open overlay too, until all the layout needs
             fits, and no smaller than that; there is no smallest size of the text. A size in
             pixels that a rule or a setting names (freeSlotMarks::barHeightPx,
             displaySettings.signalHeightPx) is the size at full size. At every size an act of the
             pointer meets what is shown under the pointer.
             On a device that is no touch device, all at once, whole and none covering another has
             one exception: while the divider of the waterfall is dragged (CL-006-08), the size of
             everything stays as it was at the press, until the release. Meanwhile a part may be
             cut off or covered, and the page still does not scroll. After the release the size
             follows the height the settings give, as always.
             On a touch device nothing becomes smaller, and the page scrolls only as said here,
             also while the divider is dragged. From a window of screenLayout::minWidthPx by
             screenLayout::minHeightPx on, the four parts stand there in the same layout, all at
             once, none covering another and without the page scrolling; only lists scroll and, each
             in itself, the blocks of problems (CL-037-02) and an open overlay. Band Activity shows
             the rows it has room for, which may be fewer while a line shows, and the others by
             scrolling. Only where the waterfall's height leaves no room for even one row of Band
             Activity beside the rest, the page scrolls up and down there, and still no part covers
             another. On a window narrower than minWidthPx or lower than minHeightPx the parts
             stack and the page scrolls up and down, never sideways, down to
             screenLayout::phoneWidthPx. Both sizes are edges: a window of exactly minWidthPx by
             minHeightPx has the side-by-side layout.
             The controls hold the band selector, which offers the working frequencies the slice
             twin gives (bandOffers) and asks it (ChooseBand); the OperatingMode selector, which
             asks the station (SetOperatingMode); the dial frequency the slice actually has; the
             period bar (CL-010-14); the transmit line (CL-111-04); Settings (CL-227-02), Help and
             the buttons (CL-037-04).
             The band selector shows one entry for each BandOffer, in their order: of a band with
             one offer the band ('40m'); of a band with several, each as '<band> · <dialFrequency
             in MHz with six decimals> MHz' ('20m · 14.090000 MHz'), the number in the same form as
             the dial frequency beside it. The entry chosen gives one ChooseBand: with band and
             dialFrequency where the band has several offers, with the band alone where it has one.
             The selector shows as selected the offer that is desired (BandOffer::desired); while
             none is, the station's band alone, which is then none of the entries, so that every
             entry can be chosen. Until the slice twin gives the new choice, and after a refusal,
             it shows the one before.
             A band or OperatingMode chosen gives its request as CL-073-01 says and asks nothing; a
             refusal ('CL-119-09') shows in the result line.
             Erase among the buttons empties Rx Frequency; a double-click on it empties Band
             Activity too; each in its own BrowserPage alone and until that is connected again
             ('CL-003-04'). Each list then shows what comes after: Rx Frequency its next rows,
             Band Activity the next period (CL-057-03).
             A StationUI's tab label, and the title of its window when it is detached, show the
             station's letter (stationLetter), its band (bandChoicePort::band) and the text of
             txLine of its transmitCondition (CL-111-04), as the station gives them:
             '<letter> · <band> · <text>'.
             No UI shows the shack log's records, but for the QSOs TQSL cannot sign, which the
             ShackUI lists in Settings at files ('CL-227-01').
             The theme is the setting theme (displaySettings), chosen by hand. */
        require 'CL-010-08' { in :>> ui = ui; }
        require 'CL-073-01' { in :>> ui = ui; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: on_EraseButton_clicked "
                + "(widgets/mainwindow_slots.cpp), a click erases the right window and a "
                + "double-click both; no view of the log's records";
        }
        @FollowsSource {
            reference = "W3C Web Content Accessibility Guidelines (WCAG) 2.2: contrast ratio and "
                + "relative luminance";
        }
        @DiffersFromSource {
            what = "WSJT-X has no view of its log's records; the ShackUI lists the QSOs TQSL "
                + "cannot sign, so that the operator can put right what keeps them from LoTW "
                + "('CL-010-16').";
        }
        @DiffersFromSource {
            what = "WSJT-X takes the background and the text colour of a row each from the first "
                + "entry that is on, applies and has one (DecodeHighlightingModel.cpp, "
                + "displaytext.cpp), so that a row can show two of them; here the text follows "
                + "from the highlight, and a row shows one HighlightClass only ('CL-010-16').";
        }
        @CoderChoice {
            what = "when the browser refuses the window of a detached StationUI ('CL-010-30'), "
                + "the text that asks the operator to allow the pop-ups shows in the result line "
                + "of that StationUI, in place of what stood there, until its next request or "
                + "until its window opens";
        }
        @CoderChoice {
            what = "in the title of a detached StationUI's window ' · wsjt-rust · <origin>' "
                + "follows the text this rule gives, whether its BrowserPage is connected or not";
        }
        @CoderChoice {
            what = "on a touch device with the parts side by side the room for one row of Band "
                + "Activity is that of its headers and of a row of three lines of text, 72 CSS "
                + "pixels in all, whatever rows stand at the moment; so the page already scrolls "
                + "where a row of one line, 40 CSS pixels high, would still fit below the headers";
        }
        @LeftOpen {
            what = "how much room is kept for each line this rule names on a device that is no "
                + "touch device, as long as it is at least one line of text for each and a window "
                + "of screenLayout::fullSizeWidthPx by screenLayout::fullSizeHeightPx has room for "
                + "all at full size where this rule says so";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    enum def WideOrSmallestWindow {
        doc /* The windows in which an act of the pointer is tried, on no touch device. */
        enum wide { doc /* 1366x800. */ }
        enum smallest { doc /* 800x600: everything is smaller than at full size (CL-010-16). */ }
    }

    verification <'TC-007-002'> 'The operating screen and its readinesses' {
        subject ui : WsjtRustUI::StationUI;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def WindowSize {
            enum wide {
                doc /* No touch device, 1366x800: the four parts stand side by side, everything
                       whole, nothing covers another, and the page does not scroll. */
            }
            enum roomy {
                doc /* No touch device, fullSizeWidthPx by fullSizeHeightPx (2560x1372): as in
                       wide, at full size. */
            }
            enum narrower { doc /* No touch device, 1265x1372: as in wide. */ }
            enum small {
                doc /* No touch device, 1000x700: as in wide, everything smaller than at full size.
                       */
            }
            enum smallest {
                doc /* No touch device, 800x600: as in wide, everything smaller than at full size.
                       */
            }
            enum detached {
                doc /* The window of a detached StationUI, no touch device, 800x600: as in wide,
                       everything smaller than at full size. */
            }
            enum phone {
                doc /* A touch device, phoneWidthPx wide: the parts stack, and the page scrolls
                       down and not sideways. */
            }
            enum touchAtMin {
                doc /* A touch device, exactly minWidthPx by minHeightPx (1366x800): the parts
                       stand side by side, and no part covers another. */
            }
            enum touchLow {
                doc /* A touch device, minWidthPx by minHeightPx - 1 (1366x799): the parts stack.
                       */
            }
            enum touchNarrow {
                doc /* A touch device, minWidthPx - 1 by minHeightPx (1365x800): the parts stack.
                       */
            }
        }
        enum def LinesShown {
            enum 'none';
            enum 'all' {
                doc /* Every line CL-010-16 names is shown at once, each with a text that fits one
                       line: in the same window everything has the same size as with none, in
                       touchAtMin text and controls, while Band Activity may show fewer rows there;
                       its runs: window wide, and window roomy, and window narrower, and window
                       small, and window smallest, and window detached, and window touchAtMin. */
            }
        }
        enum def ReadinessShown { enum allReady; enum receiveNotReady; enum notGivenYet; }
        enum def SelectionChange {
            enum 'none';
            enum bandTaken {
                doc /* The entry of a band with one offer is chosen: one request with the band
                       alone. */
            }
            enum modeTaken; enum bandRefused; enum modeRefused;
            enum frequencyTaken {
                doc /* An entry of a band with several offers is chosen: one request with the band
                       and the frequency, and the entry shows as selected once the slice twin gives
                       it. */
            }
            enum bandRefusedAgain {
                doc /* The band is refused twice for the same reason: the result line shows it both
                       times. */
            }
            enum bandTakenAfterRefusal {
                doc /* The band is refused and then taken: the result line is empty. */
            }
        }
        enum def StartShown {
            doc /* The start asked for, and the result line after its answer. */
            enum 'none';
            enum refused { doc /* A StartRefused answers it: its reason shows in words. */ }
            enum refusedAgain { doc /* Refused twice for the same reason, shown both times. */ }
        }
        enum def EraseUsed { enum 'none'; enum click; enum doubleClick; }
        in window : WindowSize default WindowSize::wide {
            doc /* In each window but those of a touch device a click in the middle of each control
                   meets that control. */
            ref :> ui.controls; }
        in lines : LinesShown default LinesShown::'none' {
            ref :> ui.controls; ref :> ui.bandActivity; }
        in readiness : ReadinessShown default ReadinessShown::allReady {
            ref :> ui.waterfall.receiveWaterfallPort.receiveReady; }
        in selection : SelectionChange default SelectionChange::'none' {
            ref :> ui.controls.bandChoicePort.chooseBand;
            ref :> ui.controls.bandChoicePort.bandRefusal;
            ref :> ui.controls.bandChoicePort.bandOffers;
            ref :> ui.controls.operatingModePort.setOperatingMode; }
        in startAsked : StartShown default StartShown::'none' {
            ref :> ui.controls.manualCQPort.startCQ; ref :> ui.controls.manualCQPort.startRefused;
            ref :> ui.bandActivity.manualChoicePort.stationChosen;
            ref :> ui.bandActivity.manualChoicePort.startRefused; }
        in autoOn : Boolean default false { ref :> ui.controls.autoPort.autoOn; }
        in erase : EraseUsed default EraseUsed::'none' {
            ref :> ui.bandActivity; ref :> ui.rxFrequency; }
        in tabLabel : WsjtRustUI::TransmitCondition default WsjtRustUI::TransmitCondition::on {
            ref :> ui.controls.stationLetter; ref :> ui.controls.bandChoicePort.band;
            ref :> ui.controls.transmitCondition; }
        in theme : Theme default Theme::dark {
            ref :> ui.controls.settingsPort.displaySettings; }
        objective { verify 'CL-010-16'; }
    }

    requirement <'CL-037-03'> 'One Emergency halt always on screen' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST keep one Emergency halt on screen at all times and give the
             EmergencyHaltRequest at once from it, whatever the stations do.
             It stands on the ShackUI's bar (CL-010-30); it asks nothing and waits behind no
             other request. While an overlay covers the bar, or the page has scrolled it away
             (CL-010-16), a second Emergency halt stands at the top of the screen; an open question
             carries one of its own. Each StationUI's controls offer an Emergency halt of their own
             as well (CL-037-04), so that a detached StationUI has one; both ask for the same one
             halt of every station. After an emergency halt each station's controls show its cause
             (CL-037-02). */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-08'> 'The keyboard' {
        subject ui : WsjtRustUI::UI;
        doc /* Each UI MUST let the operator press each of its controls by keyboard with the keys of
             a browser page alone, and offer no shortcut key.
             Calling a station from a row and ignoring one by the other button are acts of the
             pointer and of no key, as in WSJT-X; so are 'Wanted' and 'Not wanted' by the other
             button and, a touch being the pointer here, each of these choices by a long press
             (CL-037-05);
             by keyboard Enter on a row of Band Activity gives the DX call (CL-037-05), an entry is
             put on the ignore list in the opened list (CL-039-04), and the wanted list is changed
             in the ShackUI's Settings (CL-227-01).
             Tab moves the focus from control to control, with the focus visible; Enter and Space
             press the control that has the focus; Enter in the field of a setting gives its text
             (CL-227-01), but in one of several lines (CL-097-12); the arrow keys step an offset
             field that has the focus (CL-050-01); Esc closes the open question, else the open
             overlay, and does nothing else; it closes neither the question for new settings nor
             anything behind it (CL-010-40). Every other key does what the browser does with it;
             no key gives a request of its own.
             Every control is used by pointer, keyboard and touch (a tap) as the browser gives it;
             the acts a rule names beyond that (a double-click, a double tap, the other button, a
             long press, a Shift-click, a drag of the divider, the wheel) stand with the part
             that takes them;
             every other act on a part does nothing. */
        @DiffersFromSource {
            what = "WSJT-X's main window gives keyboard shortcuts (F1 to F5, Alt+1 to Alt+6, "
                + "Alt+H, Alt+Q, Esc to halt the transmission, F11 and F12 with Shift and Ctrl: "
                + "widgets/mainwindow.ui, MainWindow::keyPressEvent); each UI offers none and is "
                + "used by keyboard with the keys of a browser page alone, the rule of "
                + "'CL-010-08'.";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-009'> 'The keys tried' {
        subject ui : WsjtRustUI::StationUI;
        @CaseLevel { level = 3; }
        enum def KeyTried {
            enum 'none'; enum tabAndEnter; enum enterOnRow; enum arrowOnOffset;
            enum escQuestion; enum escOverlay; enum escNothingOpen; enum otherKey;
        }
        in key : KeyTried default KeyTried::'none' { ref :> ui.controls; }
        objective { verify 'CL-010-08'; }
    }

    requirement <'CL-010-14'> 'The period on the shack time' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST show the progress of the current period on the shack time, never on
             another clock.
             Beside the lists a bar shows the part of the current period gone by as transmit gives
             it (tunePort::periodGonePct), in the colour CL-010-16 maps to onAir. The ShackUI
             shows the shack time itself (CL-010-31). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-009'> 'The period bar' {
        subject stationControls : WsjtRustUI::Controls;
        @CaseLevel { level = 3; }
        in onAir : Boolean default false { ref :> stationControls.onAir; }
        in periodGone : Integer default 0 { ref :> stationControls.tunePort.periodGonePct; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> stationControls.operatingModePort.operatingMode; }
        objective { verify 'CL-010-14'; }
    }

    requirement <'CL-111-04'> 'The transmit line' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST show at all times, at every width, whether the station may transmit
             and why not, as the station gives it (transmitCondition), and what became of the
             last transmission or Tune; the line takes no input.
             Each TransmitCondition shows the text of txLine of its name; halted with the cause
             in words (emergencyHaltCause).
             While tunePort::refusal or tunePort::transmitterRefusal is present, ' · not sent: '
             and the refusal in words follow; while tunePort::tuneOn, ' · Tune'; while onAir,
             ' · on the air'. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-111-023'> 'Each transmit condition on the transmit line' {
        subject stationControls : WsjtRustUI::Controls;
        @CaseLevel { level = 3; }
        in condition : WsjtRustUI::TransmitCondition default WsjtRustUI::TransmitCondition::off {
            ref :> stationControls.transmitCondition;
            ref :> stationControls.emergencyHaltCause; }
        in refused : Boolean default false {
            ref :> stationControls.tunePort.refusal;
            ref :> stationControls.tunePort.transmitterRefusal; }
        in tuneOn : Boolean default false { ref :> stationControls.tunePort.tuneOn; }
        in onAir : Boolean default false { ref :> stationControls.onAir; }
        objective { verify 'CL-111-04'; }
    }

    requirement <'CL-017-01'> 'The help' {
        subject ui : WsjtRustUI::StationUI;
        doc /* The StationUI MUST offer the help: the pointer's acts, the keys, the program's
             version, the notice, the licence and the sources.
             Help in the controls opens it over the screen. It shows the keys of CL-010-08 and
             what the pointer, a touch included, does in the waterfall, in Band Activity and in Rx
             Frequency; the program's version and build; the notice that this program is an
             independent port of WSJT-X, not made or endorsed by its authors; its licence,
             GPL-3.0-only, with its text; the sources it uses: WSJT-X, AD1C's country file, Club
             Log's most-wanted list and PSK Reporter; links to WSJT-X's online User Guide.
             For the choices on a row of Band Activity (CL-037-05) it names both ways, the
             other button and the long press, the long press as one that only some browsers give.
             A control of a function the radio cannot do over its link (missing from
             bandChoicePort::radioAbilities) is disabled, its help 'The radio cannot <function>';
             each offer is disabled by its own outsideRadio alone, its help 'The radio cannot
             transmit on <the entry as it shows>' (CL-010-16). Each change of either enables or
             disables them anew. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-017-001'> 'Help, notices and what the radio cannot do' {
        subject ui : WsjtRustUI::StationUI;
        @CaseLevel { level = 3; }
        enum def RadioLimit { enum 'none'; enum lacksFunction; enum bandOutside; }
        in radio : RadioLimit default RadioLimit::'none' {
            ref :> ui.controls.bandChoicePort.radioAbilities;
            ref :> ui.controls.bandChoicePort.bandOffers; }
        objective { verify 'CL-017-01'; }
    }

    requirement <'CL-010-09'> 'Each decoded message in Band Activity' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* Band Activity MUST show every decoded message of the periods it shows, from each
             period's RankedList on (CL-055-04), unranked ones too, each as one row of the columns
             of RowColumn, on its highlight as the row's ground, with the facts and the tip (why)
             ranking gives it; a message ranking does not rank (rank absent) shows without a rank.
             A row has its place, its rank, its tip and its grey from the latest RankedList of its
             period that has a RankedMessage (CL-057-03), and its highlight and the other facts from
             its RankedMessage given last by itself, not inside a RankedList. A RankedMessage given
             again by itself changes neither the place, the rank, the tip nor the grey, and gives
             no other row.
             The text on a highlight is that of CL-010-16. A row without a highlight has the ground
             and the text colour of the theme, a grey one among them the grey text.
             A decoded message with two RankedMessages, a DXpedition message, shows as one row, in
             the place and with the highlight of the first of them ('CL-039-02').
             A decoded message that carries a Fox's code ('CL-024-07') shows only while the
             station's activityInForce is hound, the setting showFoxCodes is on (displaySettings)
             and its code is other than 000000; else it stays hidden.
             While Band Activity has no period to show (CL-057-03), it shows 'Listening for
             <OperatingMode>', so also after a change of the band or OperatingMode and when the
             only RankedList that came is one of a hidden period. For a period whose RankedList
             held no RankedMessage from the start (CL-057-03) it shows 'No stations decoded'
             while the RankedList's PeriodDecoded has complete true; 'No stations decoded in
             partial attempt' for one whose PeriodDecoded has complete false.
             Rows are as tight as the normal size of text allows; on a touch device a row stays
             tall enough to tap. Where the parts stack (CL-010-16) a row is a compact row of two
             lines without headers; on every device but a touch device it has its columns and
             headers in every window. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Band Activity's columns, the a-priori "
                + "marker and the question mark of a decoded message of low confidence; every "
                + "decode shown; a Fox's code shown only with Show OTP messages (ShowOTP)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    enum def RowColumn {
        doc /* The columns of a row, left to right, each with its header. */
        enum utc {
            doc /* UTC: the start of the message's period, HH:MM:SS in FT8, HH:MM:SS.S in FT4. */
        }
        enum db { doc /* dB: the SNR, a plain whole number. */ }
        enum dt { doc /* DT: signed, one decimal, +0.0 for zero. */ }
        enum freq { doc /* Freq: the lowest tone in Hz. */ }
        enum 'message' {
            doc /* Message: the text of the decoded message, a hashed callsign as <CALLSIGN>;
                 after it, apart, aN for a message decoded with a-priori help (N up to 8) and
                 WSJT-X's ? for a message of low confidence. */
        }
        enum dxcc {
            doc /* DXCC: the shown name of the station's DXCC entity as ranking gives it, its
                 continent and zones on the pointer. */
        }
        enum distance {
            doc /* Dist: gridDistance, the distance and the azimuth to the grid locator in the
                 message (4523 km 285°); else dxccEntity's km, written ~n km; in miles, written
                 mi, where ranking gives miles. */
        }
    }

    verification <'TC-007-006'> 'A decoded message\'s row' {
        subject bandActivity : WsjtRustUI::BandActivity;
        @CaseLevel { level = 3; }
        enum def MessageKind {
            enum standardWithGrid; enum hashedCallsign; enum aPriori; enum lowConfidence;
            enum noGrid; enum dxpedition; enum unranked; enum foxCodeShown; enum foxCodeHidden;
            enum unresolvedHash {
                doc /* A message to the shack's callsign from a hashed callsign not filled in: its
                       row is on the highlight of its RankedMessage given by itself. */
            }
            enum unresolvedHashWithGrid {
                doc /* CQ <...> FN42: its row shows the distance and the azimuth to FN42. */
            }
        }
        enum def EmptyStatus {
            enum withDecodedMessages; enum noPeriodYet; enum completeEmpty; enum partialEmpty;
        }
        enum def WindowSize {
            enum wide { doc /* No touch device, 1366x800. */ }
            enum smallest {
                doc /* No touch device, 800x600: a row with its columns and headers. */
            }
            enum phone { doc /* A touch device, phoneWidthPx wide: the compact row. */ }
        }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> bandActivity.operatingMode; }
        in 'message' : MessageKind default MessageKind::standardWithGrid {
            ref :> bandActivity.rankingPort.rankedMessage;
            ref :> bandActivity.rankingPort.rankedList; ref :> bandActivity.activityInForce;
            ref :> bandActivity.displaySettings; }
        in empty : EmptyStatus default EmptyStatus::withDecodedMessages {
            ref :> bandActivity.rankingPort.rankedList; }
        in miles : Boolean default false { ref :> bandActivity.rankingPort.rankedMessage; }
        in window : WindowSize default WindowSize::wide { ref :> bandActivity; }
        enum def RowGround {
            enum highlightWithBlackText { doc /* The highlight #ff6666. */ }
            enum highlightWithWhiteText { doc /* The highlight #0000ff. */ }
            enum noHighlight {
                doc /* The ground and the text colour of the theme. */
            }
            enum greyWithoutHighlight {
                doc /* The ground of the theme and the grey text. */
            }
            enum givenAgain {
                doc /* The RankedMessage given again with another highlight and no why once the
                       period shows: the same row in its place and with its tip, on the other
                       highlight. */
            }
        }
        in rowGround : RowGround default RowGround::highlightWithBlackText {
            ref :> bandActivity.rankingPort.rankedMessage;
            ref :> bandActivity.rankingPort.rankedList; }
        objective { verify 'CL-010-09'; }
    }

    requirement <'CL-057-03'> 'The latest periods' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* Band Activity MUST show the latest period on top with all its RankedMessages, and
             below a divider with its UTC the latest period of the other parity, as ranking's
             RankedLists give them, each naming its PeriodDecoded.
             A period comes at its first RankedList (CL-055-04). When a period of one parity comes,
             the older shown period of that parity goes.
             A RankedList given again for a period that has come ('CL-039-02', 'CL-055-02') is no
             new period: Band Activity does not jump to the top, no other period goes, and a
             period erased, or hidden by a change of the band or OperatingMode, stays hidden. One
             with RankedMessages takes the place of the one before, in its order. One without a
             RankedMessage, as after a loss of the slice audio or a new source, leaves the
             period's rows as they are shown, and 'No stations decoded' is not shown for it.
             Older periods are not shown again; after Erase (CL-010-16) only the periods that
             come after show, also one whose RankedMessages came before Erase. A BrowserPage
             opened later begins with the periods shown and their rows, also where the latest
             RankedList of a period came without a RankedMessage ('CL-003-08').
             A change of the station's band or OperatingMode begins an empty Band Activity and
             hides each period that had a RankedMessage or a RankedList before the change. A
             RankedList is one of the period of its start and its source; the same start of
             another source is another period. But one without a RankedMessage, whose source has
             given no RankedMessage of that start, is one of the latest period of that start
             whose RankedList has come, where there is one, hidden or not: ranking gives it again
             so after a NewSource ('CL-039-02'). A hidden period stays hidden also on a
             BrowserPage opened after the change, by the mark hidden of its RankedList
             ('CL-003-08'). A change of the dial frequency alone, the band staying,
             leaves the shown periods: they go as the next periods come, and until then their rows
             act as every row does. A loss of the slice audio leaves the shown periods until the
             next period comes.
             For a PeriodDecoded with transmitPeriod true, Band Activity shows one row 'Tx <UTC> ·
             this station transmitted · no decode' on top, and its header reads 'Tx ·
             <OperatingMode> period <UTC> UTC · this station transmitted, no decode'; the period
             below stays with its divider, and no 'No stations decoded' is added. When the next
             period comes the Tx row goes.
             While the latest RankedList's PeriodDecoded has decodedLate true, the line above Band
             Activity
             shows 'Decoding fell behind', until a period decoded in time comes.
             Each period stands in the order of CL-055-04.
             While the station's activityInForce is hound, every result of foxVerificationResult
             shows as one row, Freq its offset and Message '<callsign> verified' or '<callsign>
             invalid', last in the period of its message while that period is shown, two of one
             period in the order they came; the row has no colour and takes no input. */
        require 'CL-055-04' { in :>> bandActivity = bandActivity; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the display survives an audio gap; "
                + "MainWindow::applyBandChange (widgets/mainwindow.cpp), the decode windows "
                + "erased at a change of the band only while the setting to erase them then is on "
                + "(erase_BandActivity, off by default; Configuration.cpp), and never at another "
                + "dial frequency on it; "
                + "Show OTP messages and the verification line (MainWindow, ShowOTP)";
        }
        @DiffersFromSource {
            what = "WSJT-X keeps a running list in Band Activity, also at a change of the band "
                + "unless its setting to erase the decode windows then is on; Band Activity shows "
                + "the latest period of each parity, each in ranking's order, and begins empty at "
                + "each change of the band or OperatingMode, the rule of 'CL-057-03'.";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-057-004'> 'The latest even and odd periods' {
        subject bandActivity : WsjtRustUI::BandActivity;
        @CaseLevel { level = 3; }
        enum def NextPeriod {
            enum otherParity; enum sameParity; enum transmitted; enum late;
            enum listAfterErase {
                doc /* Erase comes after the period's RankedMessages and before its RankedList: the
                       period shows at its RankedList; its run: erased true. */
            }
            enum listAfterSourceChange {
                doc /* The band changes after the period's RankedMessages and before its
                       RankedList: the period does not show; its run: source bandOrOperatingMode. */
            }
            enum listGivenAgain {
                doc /* The period's RankedList comes again in another order: the rows take that
                       order, no other period goes, and a scrolled list stays where it was; its
                       run: scrolled true. */
            }
            enum listGivenAgainEmpty {
                doc /* The period's RankedList comes again without a RankedMessage, on a BrowserPage
                       that is open then: the rows stay, without 'No stations decoded'. */
            }
            enum listGivenAgainAfterErase {
                doc /* The period's RankedList comes again after Erase: Band Activity stays empty;
                       its run: erased true. */
            }
            enum listGivenAgainToLaterPage {
                doc /* The BrowserPage is opened after the change of the band, and then the
                       RankedList of the hidden period comes again with its RankedMessages: Band
                       Activity stays empty, without 'No stations decoded', and the next period
                       shows; its run: source bandOrOperatingMode. */
            }
        }
        enum def SourceChange { enum same; enum bandOrOperatingMode; enum afterLoss; }
        enum def FoxCodeShown {
            enum notHound; enum verified; enum invalid;
            enum twoResults { doc /* Two results of one period. */ }
        }
        enum def WindowSize {
            doc /* The windows of these names of TC-007-002. */
            enum wide; enum roomy; enum narrower; enum small; enum smallest; enum detached;
            enum phone {
                doc /* The parts stack, and Band Activity shows its 25 rows without scrolling of
                       its own. */
            }
        }
        enum def LinesShown {
            enum 'none';
            enum 'all' {
                doc /* Every line CL-010-16 names is shown at once; its runs: window wide, and
                       window roomy, and window narrower, and window small, and window smallest,
                       and window detached, and window phone. */
            }
        }
        enum def RowTexts {
            enum ordinary;
            enum longest {
                doc /* Every row has the longest text in each column (CL-113-01): each row is still
                       one line, at least 25 show, and in the same window everything has the same
                       size as with ordinary; its runs: window wide, and window narrower. */
            }
        }
        in next : NextPeriod default NextPeriod::otherParity {
            ref :> bandActivity.rankingPort.rankedList; }
        in erased : Boolean default false { ref :> bandActivity; }
        in source : SourceChange default SourceChange::same {
            ref :> bandActivity.band; ref :> bandActivity.operatingMode; }
        in scrolled : Boolean default false { ref :> bandActivity; }
        in foxCode : FoxCodeShown default FoxCodeShown::notHound {
            ref :> bandActivity.activityInForce; ref :> bandActivity.foxVerificationResult; }
        in window : WindowSize default WindowSize::wide {
            doc /* In each at least 25 whole rows show without scrolling; a row counts only where
                   nothing covers it but the second Emergency halt (CL-037-03). */
            ref :> bandActivity; }
        in lines : LinesShown default LinesShown::'none' { ref :> bandActivity; }
        in rowTexts : RowTexts default RowTexts::ordinary {
            ref :> bandActivity.rankingPort.rankedMessage;
            ref :> bandActivity.rankingPort.rankedList; }
        objective { verify 'CL-057-03'; verify 'CL-113-01'; }
    }

    requirement <'CL-055-04'> 'The order of Band Activity' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* Band Activity MUST show each period in the order ranking gives it, and order nothing
             itself.
             A period shows only from its RankedList on, in that list's order, whole and at once
             when the list comes: a RankedMessage of a period whose RankedList has not come does
             not show. Band Activity shows nothing on a timer. A RankedList whose
             PeriodDecoded has complete false, a partial attempt, shows in its order too, and the
             period's next RankedList takes its place as CL-057-03 says. It offers no sort by a
             column, nor by a message's value. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-055-006'> 'Band Activity in ranking\'s order' {
        subject bandActivity : WsjtRustUI::BandActivity;
        @CaseLevel { level = 3; }
        enum def RankedUse {
            enum come {
                doc /* The period shows whole at its RankedList, before any time has passed, and
                       time alone changes nothing. */
            }
            enum notCome {
                doc /* The period's RankedMessages have come and its RankedList has not: nothing of
                       the period shows, nor does it after time has passed. */
            }
            enum partialThenComplete {
                doc /* A RankedList with complete false, then the period's RankedList with complete
                       true: the first shows in its order, and the second takes its place in its
                       own order. */
            }
        }
        in ranked : RankedUse default RankedUse::come {
            ref :> bandActivity.rankingPort.rankedList; }
        in headerClicked : Boolean default false { ref :> bandActivity; }
        objective { verify 'CL-055-04'; }
    }

    requirement <'CL-037-05'> 'What the pointer and the keys do on a row' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* Band Activity MUST give a row's callsign as the DX call on a click, call its station
             on a double-click and offer on the other button to ignore it, and to put it on the
             shack's wanted list or, where it is on it, to take it off.
             A click, a tap, or Enter on a row with the focus gives the callsign that transmitted
             the row's message to the shack log as the DX call, with the station's letter
             (dxCallPort), whether the station transmits or receives and whether a QSO is in
             progress; it changes no QSO and no transmission.
             The first click of a double-click, or tap of a double tap, gives the DX call at once
             as every click does; the second gives only a StationChosen to the manual selector
             (manualChoicePort), of the RankedMessage of the row the first met, also when that row
             has moved or is drawn again between the two, and whether a QSO is in progress or not;
             the selector gives its start once that QSO has ended. A NotForStation that comes back
             asks, in one line, the why of its RankedMessage and 'Answer anyway?', with Answer
             anyway and Cancel; Answer anyway gives the StationChosen again with
             cqDirectiveConfirmed true.
             The other button on a row offers, while Auto is off, two choices, 'Ignore <callsign>',
             and 'Wanted <callsign>' or 'Not wanted <callsign>', <callsign> the callsign that
             transmitted the row's message, and while Auto is on (autoOn) 'Wanted' or 'Not wanted'
             alone; a row offers nothing else.
             A long press by touch on a row offers the same in every browser that tells the page
             of it as a request for the row's menu, also where it names no button with it, as in
             Chromium browsers; where the browser tells the page nothing of it, a touch has no way
             to a choice. What is said here of the other button holds for the long press too. A
             key by which a browser asks for that menu offers no choice (CL-010-08).
             'Ignore' gives ranking an IgnoreCommand with that callsign and ignore true.
             'Not wanted' is offered when an entry of wantedList has a pattern
             (WantedEntry::pattern) equal to that callsign, else 'Wanted', also when only a pattern
             with "*" or "?" matches it. 'Wanted' gives the settings one CreateEntry of wantedList
             with that callsign as WantedEntry::pattern, 'Not wanted' one DeleteEntry of
             wantedList with that callsign as its key; each carries as expectedRevision the
             wantedListRevision the settings gave last when the choice is pressed, and goes over
             the controls' settingsPort (settingsUI). Neither changes a QSO, a transmission or the
             ignore list. A refusal or a failure shows in the result line (CL-010-16).
             What the other button opened stays open while values come, and as it was then: a
             change of wantedList meanwhile does not turn a choice into its opposite, and the
             settings refuse a request the list does not fit by then (entryExists, entryUnknown,
             'CL-039-01'); one opened while Auto is on gains no 'Ignore' when Auto goes off. But
             choices opened while Auto is off close when Auto goes on, and give nothing.
             On a row whose message names no callsign that transmitted it, as with a hashed
             callsign receive has not resolved, a click, a tap or Enter gives no DX call and the
             other button offers nothing.
             While Auto is on, every other act on a row, a click, a tap, Enter, a double-click or a
             double tap, gives nothing (CL-010-16). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp "
                + "handleDecodeSelection with quick call";
        }
        @DiffersFromSource {
            what = "WSJT-X's double-click calls at once and ends the QSO in progress, and its "
                + "single click gives nothing; here a double-click waits for the QSO's end and "
                + "every click gives the DX call, the rule of 'CL-037-05'.";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-037-004'> 'A row\'s actions' {
        subject bandActivity : WsjtRustUI::BandActivity;
        @CaseLevel { level = 3; }
        enum def RowInput {
            enum click; enum enterOnRow; enum doubleClick; enum doubleTap;
            enum otherButton {
                doc /* The other button offers both choices, and 'Ignore' is pressed. */
            }
            enum longPress {
                doc /* A long press by touch offers both choices, and 'Ignore' is pressed. */
            }
            enum wantedChoice {
                doc /* The other button offers both choices, and the second is pressed: 'Wanted' or
                       'Not wanted', as wantedStanding says. */
            }
            enum wantedChoiceUnderAuto {
                doc /* The other button while Auto is on offers 'Wanted' or 'Not wanted' alone, as
                       wantedStanding says, without 'Ignore'; pressed, it gives its CreateEntry or
                       DeleteEntry; its run: autoOn true. */
            }
            enum autoOnWhileChoicesOpen {
                doc /* The other button opens the choices while Auto is off, and then Auto goes on:
                       they close, and nothing is given. */
            }
            enum redrawnBetweenClicks;
            enum answerAnyway { doc /* its run: row cqNotForStation */ }
        }
        enum def RowKind {
            enum cq; enum qsoBetweenOthers;
            enum cqNotForStation { doc /* its run: input doubleClick */ }
        }
        enum def WantedStanding {
            enum notListed {
                doc /* No entry of the wanted list is or matches the row's callsign: 'Wanted' is
                       offered and gives a CreateEntry. */
            }
            enum exactListed {
                doc /* An entry is the row's callsign: 'Not wanted' is offered and gives a
                       DeleteEntry; its run: input wantedChoice. */
            }
            enum patternOnly {
                doc /* Only a pattern matches the row's callsign: 'Wanted' is offered and gives a
                       CreateEntry; its run: input wantedChoice. */
            }
        }
        in qsoInProgress : Boolean default false { ref :> bandActivity.manualChoicePort; }
        in input : RowInput default RowInput::click {
            ref :> bandActivity.dxCallPort; ref :> bandActivity.manualChoicePort.stationChosen;
            ref :> bandActivity.rankingPort.ignoreCommand; ref :> bandActivity.autoOn; }
        in wantedStanding : WantedStanding default WantedStanding::notListed {
            ref :> bandActivity.wantedList; ref :> bandActivity.wantedListRevision; }
        in autoOn : Boolean default false { ref :> bandActivity.autoOn; }
        in row : RowKind default RowKind::cq {
            ref :> bandActivity.rankingPort.rankedMessage;
            ref :> bandActivity.manualChoicePort.notForStation; }
        in window : WideOrSmallestWindow default WideOrSmallestWindow::wide {
            doc /* In each a click gives the callsign of the row under the pointer. */
            ref :> bandActivity; }
        objective { verify 'CL-037-05'; }
    }

    requirement <'CL-039-04'> 'The operating strategy line above Band Activity' {
        subject ui : WsjtRustUI::StationUI;
        doc /* The StationUI MUST offer the selection of the station's operating strategy and of the
             shack's contest in the controls, and above Band Activity the ignore list, the
             OperatorAlerts and, under a contest, its tally.
             The selector offers every operating strategy of the settings, Default first, and every
             contest of the file in use, each by its name, as strategyNames and contestNames give
             them ('CL-003-08'), whether or not Settings was opened, grouped 'Strategy' and
             'Contest', and shows the contest selected for the shack
             (settingsPort::selectedContest), else the station's selectedStrategy. A contest chosen
             gives the settings a SelectContest with its id. A strategy chosen while a contest is
             selected gives the settings first a SelectContest without an id and, once that is
             taken, the station a SetOperatingStrategy; where it is refused or fails, the station
             gets none. Without a contest a strategy chosen gives the station a
             SetOperatingStrategy alone. The selector counts as one value (CL-073-01): a choice in
             it waits for the answer to the earlier choice, to both requests where that gives two,
             and is then given by what is selected at that time.
             'Ignored' above Band Activity opens the ignore list over the screen: its entries, a
             callsign or a pattern each, as ranking gives them, in their order; an entry added
             gives an IgnoreCommand with ignore true, one removed with ignore false, Clear a
             ClearIgnoreList; a refusal shows its reason. An entry is also added from a row
             (CL-037-05).
             'Alerts' beside it opens the OperatorAlerts (CL-042-07).
             Under a contest the line shows, at every station, the contest, the moment it was
             selected (settingsPort::contestSelectedAt) and the tally of the latest RankedList:
             QSOs, multipliers and score. A BrowserPage opened after a change of the band or
             OperatingMode shows no tally until a RankedList comes to it, since that of a hidden
             period is not given at the opening ('CL-003-08'). While the settings give a
             selectionEnd, the line shows 'Contest ended · not in the contest file' at every
             station.
             While ranking gives no ownContinent, the line shows 'Set the station's continent'. */
        require 'CL-037-05' { in :>> bandActivity = ui.bandActivity; }
        require 'CL-042-07' { in :>> bandActivity = ui.bandActivity; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-006'> 'The operating strategy line' {
        subject ui : WsjtRustUI::StationUI;
        @CaseLevel { level = 3; }
        enum def SelectionKind {
            enum operatingStrategy {
                doc /* The selector offers every operating strategy and every contest while no tab
                       of Settings was opened; a strategy chosen gives its request. */
            }
            enum contest; enum contestEnded;
            enum strategyAfterContest {
                doc /* A strategy chosen while a contest is selected: the SelectContest without an
                       id first, the SetOperatingStrategy once it is taken. */
            }
            enum strategyAfterContestRefused {
                doc /* As before, and the settings refuse the SelectContest: no
                       SetOperatingStrategy, and the refusal shows. */
            }
        }
        enum def IgnoreChange { enum 'none'; enum added; enum removed; enum cleared;
            enum refused; }
        enum def RankedGiven {
            enum given; enum notYet { doc /* its run: selection contest */ }
            enum ofHiddenPeriod {
                doc /* The latest RankedList is one of a hidden period (CL-057-03) and has another
                       tally than the one before: the line shows that tally; its run: selection
                       contest. */
            }
        }
        in selection : SelectionKind default SelectionKind::operatingStrategy {
            ref :> ui.controls.strategySelectionPort.selectedStrategy;
            ref :> ui.controls.strategySelectionPort.setOperatingStrategy;
            ref :> ui.controls.settingsPort.selectContest;
            ref :> ui.controls.settingsPort.selectedContest;
            ref :> ui.controls.settingsPort.contestSelectedAt;
            ref :> ui.controls.settingsPort.selectionEnd;
            ref :> ui.controls.settingsPort.operatingStrategies;
            ref :> ui.controls.settingsPort.contests; }
        in ranked : RankedGiven default RankedGiven::given {
            ref :> ui.bandActivity.rankingPort.rankedList; }
        in ignore : IgnoreChange default IgnoreChange::'none' {
            ref :> ui.bandActivity.rankingPort.ignoreCommand;
            ref :> ui.bandActivity.rankingPort.rankingRefused; }
        in continentGiven : Boolean default true {
            ref :> ui.bandActivity.rankingPort.ownContinent; }
        objective { verify 'CL-039-04'; }
    }

    requirement <'CL-113-01'> 'Band Activity\'s rows and its jump to the top' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* Band Activity MUST jump to the top, best-ranked first, at each new period; letters
             are never clipped, on any device.
             On every device but a touch device a row of a decoded message is always one line. The
             layout is wide enough for the longest text each column can hold, whatever texts stand
             at the moment, so that the size of everything (CL-010-16) does not change with the
             texts of the rows: a message of the greatest length ('CL-007-09') with its a-priori
             mark and its question mark, a shown name of the greatest length
             (DXCCEntity::shownName) and the longest distance with its azimuth. On a touch device a
             row grows with its text.
             On every device but a touch device in every window, in the size everything has there,
             and where the parts stack (CL-010-16), it shows at the browser's default text size at
             least 25 whole rows without scrolling, also while every line CL-010-16 names is shown;
             the drag of the divider is the exception CL-010-16 states. No control and no line
             covers any of them but the second Emergency halt, where the page has scrolled the bar
             away (CL-037-03); a row under it counts. The rows of decoded messages count among the
             25 and, where they show, those of foxVerificationResult (CL-057-03). The headers, the
             divider between the two periods and the Tx row (CL-057-03) stand beside the 25 and are
             not counted: there is room for these too. Where the parts stack the 25 are compact
             rows of two lines (CL-010-09), Band Activity keeps its height, and the page scrolls; a
             row whose text needs more lines grows, and then fewer may show. On a touch device with
             the parts side by side no number of rows is promised; what holds there says CL-010-16.
             It jumps to the top when a period comes (CL-057-03), wherever the operator had
             scrolled it; between two periods it stays where he scrolls it. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-050-09'> 'Rx Frequency' {
        subject rxFrequency : WsjtRustUI::RxFrequency;
        doc /* Rx Frequency MUST show, oldest first and newest at the bottom, every decoded message
             the band picture gives it, which receive marked for it, and each own transmission, from
             the StationUI's start or the last Erase on (CL-010-16), and select none itself; and
             show who hears the station.
             A change of the station's band or OperatingMode leaves its rows.
             A BrowserPage opened later begins with the latest of these rows, at most
             rxFrequencyRows::atOpening ('CL-003-08').
             A received row has the columns UTC, dB, DT, Freq and Message of Band Activity
             (RowColumn). It takes its highlight and its grey from the message's RankedMessage given
             last (rankingPort), in its place and without another row, and has neither until the
             first has come; its ground and its text are as CL-010-09 says of a row of Band
             Activity. While the setting txMessagesToRxFrequency is on, each message transmit gives
             as it goes on the air (sentMessagePort) shows as one row at its period: its UTC, 'Tx',
             its Tx offset and its message, in the colour of own transmissions.
             A double-click or a double tap on a received row gives the manual selector a
             StationChosen of its RankedMessage (manualChoicePort) and takes NotForStation as
             Band Activity does (CL-037-05); a row without a RankedMessage, an own transmission
             and every other act on a row give nothing; while Auto is on no act gives anything
             (CL-010-16).
             Above the rows, from the band picture: PSK Reporter's feedCondition; 'Heard by <n>',
             <n> heardByCount, or 'Heard by —' while it is absent, with the callsigns of heardBy on
             the pointer; and, while a QSO has an other station, from otherStationHearing: 'Hears
             us at <HH:MM:SS> · <dB> dB' while heard (' · <dB> dB' only with an SNR); 'Hears us:
             no' while no; 'Does not report' while notReporting; 'Hears us: unknown' while unknown
             or absent. While receptionReportLost is true: 'Reception report lost'. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Rx Frequency pane "
                + "(DecodeOutputPlan::decideRouting, displayTransmittedText, Tx2QSO), erased at a "
                + "change of the band only while the setting to erase the decode windows then is "
                + "on (erase_BandActivity, off by default; MainWindow::applyBandChange in "
                + "widgets/mainwindow.cpp, Configuration.cpp)";
        }
        @DiffersFromSource {
            what = "WSJT-X does not show who hears the station; Rx Frequency shows it as the band "
                + "twin gives it from PSK Reporter, the rule of 'CL-050-09'.";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-050-010'> 'The messages of Rx Frequency' {
        subject rxFrequency : WsjtRustUI::RxFrequency;
        @CaseLevel { level = 3; }
        enum def RowSource {
            enum marked;
            enum withoutRankedMessage {
                doc /* The message has come and its RankedMessage has not: the row has no highlight
                       and is not grey. */
            }
            enum ownTransmission;
            enum fromUnresolvedHash {
                doc /* A marked message to the shack's callsign from a hashed callsign not filled
                       in: the row is on the highlight of its RankedMessage. */
            }
        }
        enum def HearingShown { enum heard; enum notHeard; enum doesNotReport; enum unknown; }
        enum def HeardByShown {
            enum several;
            enum zero { doc /* heardByCount is 0: 'Heard by 0'. */ }
            enum absent { doc /* heardByCount is absent: 'Heard by —'. */ }
        }
        enum def TxMessages { enum on; enum off { doc /* its run: row ownTransmission */ } }
        in row : RowSource default RowSource::marked {
            ref :> rxFrequency.rxFrequencyPort.decodedMessage;
            ref :> rxFrequency.rankingPort.rankedMessage;
            ref :> rxFrequency.sentMessagePort.sentMessage; }
        in txMessages : TxMessages default TxMessages::on { ref :> rxFrequency.displaySettings; }
        in erased : Boolean default false { ref :> rxFrequency; }
        in bandChanged : Boolean default false {
            doc /* The station's band changes after the rows have come: the rows stay. */
            ref :> rxFrequency; }
        in doubleClick : Boolean default false {
            ref :> rxFrequency.manualChoicePort.stationChosen; ref :> rxFrequency.autoOn; }
        in hearing : HearingShown default HearingShown::unknown {
            ref :> rxFrequency.rxFrequencyPort.otherStationHearing;
            ref :> rxFrequency.rxFrequencyPort.feedCondition; }
        in heardByShown : HeardByShown default HeardByShown::several {
            ref :> rxFrequency.rxFrequencyPort.heardBy;
            ref :> rxFrequency.rxFrequencyPort.heardByCount; }
        in reportLost : Boolean default false {
            ref :> rxFrequency.rxFrequencyPort.receptionReportLost; }
        enum def HighlightShown {
            enum firstGiven;
            enum givenAgain {
                doc /* The RankedMessage of a row already shown given again with another highlight:
                       the same row in its place, on the other highlight. */
            }
            enum greyGivenAgain {
                doc /* A row without a highlight and not grey, its RankedMessage given again grey,
                       without a highlight: the same row in its place, with the grey text. */
            }
        }
        in highlightShown : HighlightShown default HighlightShown::firstGiven {
            ref :> rxFrequency.rankingPort.rankedMessage; }
        assert constraint highlightOfARankedMessage {
            highlightShown == HighlightShown::firstGiven or row == RowSource::marked }
        objective { verify 'CL-050-09'; }
    }

    requirement <'CL-037-02'> 'The error field' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST list in a small block below them only the problems of their station
             that apply now and that the operator must act on, each with its EntrySeverity.
             Their entries are emergencyHalt, sliceNotLive, txRefused, audioNotReady and
             externalLogFailed; the ShackUI lists the others (CL-010-31). The operator link's
             entries linkLost and shackUpdated stand in every UI's list ('CL-003-04',
             'CL-051-02').
             Each ErrorEntry that applies shows its text while it applies; an entry goes by itself
             when its owner stops giving its problem; there is no history and no acknowledgement;
             with none the block shows 'No problems'. The block scrolls inside and never moves the
             controls. It shows a scroll bar only while its entries do not fit into it, and never
             one sideways: a text too long for its width goes on in the next line. An entry takes
             no input, but a click on shackUpdated loads the BrowserPage again. After an emergency
             halt, the entry of its cause says what clears it: a Tune tone that runs clean for
             swrFault; a Tune for radioDiffers and radioError; nothing for operatorAsked.
             Meanwhile Tune is red (CL-037-04) and Auto's line says that Auto went off (CL-039-31).
             */
        @BuildStatus { build = BuildProgress::built; }
    }

    enum def EntrySeverity {
        doc /* error: something the station cannot do until the operator acts. warn: it works,
             worse than it should. */
        enum error;
        enum warn;
    }

    enum def ErrorEntry {
        doc /* The entries of the error fields, in the order shown; each its source, its severity
             and its text. */
        enum linkLost {
            doc /* The BrowserPage's socket is lost ('CL-003-04'); error; 'No link to the server ·
                 reconnecting', alone in its list. */
        }
        enum shackUpdated {
            doc /* The program is of another build than the BrowserPage, which waits to load
                 itself again ('CL-051-02'); warn; 'Server updated · reload'. */
        }
        enum emergencyHalt {
            doc /* emergencyHaltCause present; error; 'Emergency halt · <cause in words> · <what
                 clears it>'. */
        }
        enum sliceNotLive { doc /* sliceLive false; error; 'Slice not live · waiting for the
            radio'. */ }
        enum radioNotReady {
            doc /* transmitterStatusPort::radioNotReady not empty; error; 'Radio not ready ·
                 <reasons in words>', with the wait to the next attempt while retryAfterMs is
                 present. */
        }
        enum txRefused {
            doc /* tunePort::refusal shackTimeNotSynchronized, packRefused or frequencyOutOfRange;
                 error; 'Tx refused · <refusal in words>'. */
        }
        enum shackTimeOff {
            doc /* timeCondition unsynchronized; error; 'Shack time <condition in words>
                 · Tx blocked'. */
        }
        enum otherRadioFound {
            doc /* radioControllerPort::radioDiffers; warn; 'Radio found: <model of radioFound> ·
                 the settings name <model of radio>'. */
        }
        enum alcHigh { doc /* The transmitter twin's warning; warn; 'ALC too high · audio drive
            lowered'. */ }
        enum poLow { doc /* The transmitter twin's warning; warn; 'Output power low'. */ }
        enum powerNotReached {
            doc /* The transmitter twin's warning; warn; 'Output power not reached at low ALC ·
                 audio drive held below the ALC limit'. */
        }
        enum swrHigh { doc /* The transmitter twin's warning; warn; 'SWR high'. */ }
        enum swrFault {
            doc /* The transmitter twin's warning; error; 'SWR fault · no transmission until a
                 Tune tone runs clean'. */
        }
        enum noLogFile {
            doc /* logFilePort::logFileRead noLogFile; warn; 'No log file · the shack log started
                 empty'; it stands for the rest of the run. */
        }
        enum callsignLogUnreadable {
            doc /* logFilePort::unreadableCallsignLogs not empty; error; one entry for each, in
                 their order: 'Log file read error · <path> · its QSOs are not uploaded'; each
                 stands for the rest of the run. */
        }
        enum logWriteError {
            doc /* logFilePort::notLoggedQSOs not empty; error; one entry for each, the oldest
                 first: 'Log file error · not logged: <stationLetter> <call> <qsoDate> <timeOn>';
                 each stands for the rest of the run. */
        }
        enum audioNotReady {
            doc /* bandChoicePort::audioCondition other than audioRunning; error; 'No slice audio ·
                 <condition in words>'. */
        }
        enum externalLogFailed {
            doc /* logAgainPort::udpConditions not empty; warn; one entry for each UDPTarget:
                 'External log not reached · <address> · <condition in words>'. */
        }
        enum lotwUploadFailed {
            doc /* logFilePort::lotwUploadFailures not empty; warn; one entry for each, in their
                 order: 'Not uploaded to LoTW · <callsign> · <notSent> QSOs · <cause in words, with
                 the exit code> · they go when the server next stops'; an exit code shows only
                 where the failure has one. */
        }
        enum lotwQSOsNotSigned {
            doc /* logFilePort::lotwNotSigned not empty; warn; one entry for each, in their order:
                 'TQSL cannot sign <count> QSOs of <callsign> for LoTW · they are tried again when
                 the server next stops'. */
        }
        enum lotwStationLocationMissing {
            doc /* logFilePort::logsWithoutStationLocation not empty while
                 settingsPort::lotwStationLocations is not empty; warn; one entry for each, in
                 their order: 'No LoTW station location for <callsign> · <notSent> QSOs not
                 uploaded'. */
        }
        enum settingsDirectoryMissing {
            doc /* settingsPort::runDirectory with missing true; error; 'Settings directory missing
                 · <path> · no change is kept'. */
        }
        enum savedNotUsable {
            doc /* settingsPort::unusableSaved not empty and runDirectory with missing false; warn;
                 'Saved data not usable · <parts in words> · first values in use'. */
        }
        enum strategyRenamed {
            doc /* settingsPort::renamedStrategies not empty; warn; one entry for each: 'Operating
                 strategy <savedName> is now <readName>'. */
        }
    }

    verification <'TC-037-002'> 'The problems listed below the controls' {
        subject stationControls : WsjtRustUI::Controls;
        @CaseLevel { level = 3; }
        enum def EntryShown {
            enum 'none'; enum haltOperatorAsked; enum haltRadioDiffers; enum haltRadioError;
            enum haltSwrFault; enum sliceNotLive; enum txRefused; enum audioNotReady;
            enum externalLogFailed;
            enum linkLost {
                doc /* The BrowserPage's socket is lost: the entry stands alone, its text fits, and
                       the block shows no scroll bar. */
            }
        }
        enum def EntryCourse {
            enum stays;
            enum clears { doc /* its run: shown sliceNotLive */ }
            enum clicked { doc /* its run: shown sliceNotLive */ }
            enum many {
                doc /* More entries than the block has room for; its run: shown externalLogFailed.
                       */
            }
        }
        in shown : EntryShown default EntryShown::'none' {
            ref :> stationControls.emergencyHaltCause; ref :> stationControls.sliceLive;
            ref :> stationControls.tunePort;
            ref :> stationControls.bandChoicePort.audioCondition;
            ref :> stationControls.logAgainPort.udpConditions; }
        in course : EntryCourse default EntryCourse::stays { ref :> stationControls; }
        objective { verify 'CL-037-02'; }
    }

    requirement <'CL-037-04'> 'The buttons of the controls' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST offer in one row CQ, Auto, Tune, Halt QSO, Log again, Erase and
             Emergency halt, and show the station's special activity as a mark.
             Emergency halt gives the shack the EmergencyHaltRequest at once (haltRequestPort),
             asks nothing and halts every station ('CL-037-03'); it stands in the row while the
             StationUI is a tab and while it is detached.
             CQ gives the manual selector a StartCQ (manualCQPort), also during a QSO in
             progress, after whose end it is given. Auto as CL-039-31 says. Tune gives transmit a
             SetTune on, and off while tunePort::tuneOn; while on it shows
             tunePort::tuneRemainingSeconds, which runs down between two values (CL-010-16), not
             below 0; its colour is the one CL-010-16 maps to an SWR fault. Halt QSO gives
             HaltQSO; it is offered at all times, also while Auto is on.
             Log again gives the shack log its request (LogAgain); its answer shows in the result
             line: 'Log again: sent again' while given, else 'Log again: no QSO of this station
             kept in this run'; it logs nothing. Erase as CL-010-16 says.
             While the station's specialActivity is other than none, its name shows as a mark, as
             WSJT-X labels the special operation, for hound in the colour CL-010-16 maps to
             houndVerified. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the label of the special operation "
                + "and its colour (MainWindow::updateHoundVerificationStyle)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-003'> 'The buttons and the activity\'s mark' {
        subject stationControls : WsjtRustUI::Controls;
        @CaseLevel { level = 3; }
        enum def ButtonPressed {
            enum 'none'; enum cq; enum cqDuringQSO; enum tuneOn; enum tuneOff; enum haltQSO;
            enum logAgain; enum logAgainEmpty; enum emergencyHalt;
        }
        enum def ActivityShown { enum 'none'; enum fieldDay; enum houndVerified;
            enum houndNotVerified; }
        enum def TuneSeconds {
            enum asGiven;
            enum counted {
                doc /* The seconds left run down between two values, not below 0; as CL-010-16 says,
                       the next value takes their place, and a stale one stands still. Its run:
                       button tuneOn. */
            }
        }
        in button : ButtonPressed default ButtonPressed::'none' {
            ref :> stationControls.manualCQPort.startCQ; ref :> stationControls.tunePort.setTune;
            ref :> stationControls.haltQSOPort.haltQSO; ref :> stationControls.logAgainPort;
            ref :> stationControls.haltRequestPort.emergencyHaltRequest; }
        in swrFault : Boolean default false {
            ref :> stationControls.emergencyHaltCause;
            ref :> stationControls.tunePort.transmitterRefusal; }
        in autoOn : Boolean default false { ref :> stationControls.autoPort.autoOn; }
        in activity : ActivityShown default ActivityShown::'none' {
            ref :> stationControls.strategySelectionPort.specialActivity;
            ref :> stationControls.houndVerified; }
        in tuneSeconds : TuneSeconds default TuneSeconds::asGiven {
            ref :> stationControls.tunePort.tuneRemainingSeconds; }
        objective { verify 'CL-037-04'; }
    }

    requirement <'CL-050-05'> 'What the station transmits next' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST show in one fixed area the QSO's message to send with how often it
             has been transmitted and may be, or that the repetition limit or a Hound's limit has
             halted the sending, whom the other station works instead, the start that waits or why
             it began nothing, and each QSO of their station logged.
             The message to send (haltQSOPort.messageToSend) shows while it is present, with Auto
             on or off. While repetitionCount is present, ' · ' and '<transmissions> of <limit>'
             follow it, as in 'K1ABC HB9BLA -12 · 3 of 6'; without it, as with Auto on, the
             message stands alone.
             While repetitionLimitReached is true, 'Repetition limit reached · not sending' stands
             in the place of the message to send, so also while the last transmission allowed still
             runs to its end ('CL-039-06'). While houndLimitReached is true, 'Hound limit reached ·
             not sending' stands there, for either limit of the Hound ('CL-111-10'). While
             messageToSend is absent for another reason, its place is empty.
             While busyWith is present, a line of its own reads '<otherCallsign> works <busyWith>',
             with Auto on or off and whatever stands in the message's place; the callsign he works
             shows as given, also '<...>' ('CL-010-28').
             While the manual selector holds a start (waitingStart): 'After this QSO: call
             <callsign>' where that start has an otherCallsign, else 'After this QSO: CQ'. While
             heldStartRefused is present, never together with waitingStart ('CL-010-29'), the same
             line reads 'Not started: call <callsign> · <reason in words>' where it has an
             otherCallsign, else 'Not started: CQ · <reason in words>'.
             For each QSOKept of its station (logAgainPort): '✓ Logged <call>' for
             messageLines::loggedSeconds.
             The result line (CL-010-16) stands here. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-050-005'> 'The lines of the controls' {
        subject stationControls : WsjtRustUI::Controls;
        @CaseLevel { level = 3; }
        enum def StartWaiting {
            enum 'none'; enum cq; enum call;
            enum heldCallRefused {
                doc /* heldStartRefused has a callsign: 'Not started: call' with the callsign and
                       the reason. */
            }
            enum heldCQRefused {
                doc /* heldStartRefused has no callsign: 'Not started: CQ' with the reason. */
            }
        }
        enum def LogShown {
            enum 'none'; enum kept;
            enum otherStation { doc /* A QSOKept of another station shows no line. */ }
        }
        enum def MessagePlace {
            enum present;
            enum absent {
                doc /* Absent for another reason than a limit: the place is empty. */
            }
            enum limitReached {
                doc /* The repetition limit has halted the sending: its line stands in the place. */
            }
            enum houndLimitReached {
                doc /* A Hound's limit has halted the sending: its line stands in the place. */
            }
            enum nextAfterLimit {
                doc /* After the repetition limit has halted the sending a message to send is
                       present again: it stands in the place, and the line of the limit is gone. */
            }
        }
        enum def CountGiven {
            enum whileAutoOff { doc /* A message to send has its repetitionCount. */ }
            enum whileAutoOn { doc /* It has none and stands alone. */ }
        }
        enum def OtherStationBusy {
            enum notBusy; enum busy;
            enum busyEnded { doc /* busyWith was present and is absent: its line is gone. */ }
        }
        in messagePlace : MessagePlace default MessagePlace::present {
            ref :> stationControls.haltQSOPort.messageToSend;
            ref :> stationControls.haltQSOPort.repetitionLimitReached;
            ref :> stationControls.haltQSOPort.houndLimitReached; }
        in countGiven : CountGiven default CountGiven::whileAutoOff {
            ref :> stationControls.haltQSOPort.repetitionCount; }
        in otherStationBusy : OtherStationBusy default OtherStationBusy::notBusy {
            ref :> stationControls.haltQSOPort.busyWith;
            ref :> stationControls.haltQSOPort.otherCallsign; }
        in waiting : StartWaiting default StartWaiting::'none' {
            ref :> stationControls.manualCQPort.waitingStart;
            ref :> stationControls.manualCQPort.heldStartRefused; }
        in log : LogShown default LogShown::'none' {
            ref :> stationControls.logAgainPort.qsoKept; }
        objective { verify 'CL-050-05'; }
    }

    requirement <'CL-039-31'> 'Auto in the controls' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST offer Auto as a toggle among the buttons, and show Auto's line.
             Auto on gives the station SetAuto with on true, off with on false; its title says that
             Auto off lets a QSO already started run to its end. Nothing asks first.
             Auto's line shows, from Auto's status: on; waiting with its reason in words
             (callsignOrGridUnusable: 'callsign or grid locator not usable'); 'off · <offReason
             in words>' after it was on; the station it last left and why; each retry pause with
             its end; the CQ pause with its periods left; the leave count; its choice of the Tx
             offset. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-081-006'> 'The Auto toggle and Auto\'s line' {
        subject stationControls : WsjtRustUI::Controls;
        @CaseLevel { level = 3; }
        enum def AutoSwitch { enum on; enum off; }
        enum def AutoLine {
            enum waitingWithReason; enum offWithReason; enum retryPause; enum cqPause;
            enum stationLeft; enum leaveCount; enum txChoice;
        }
        in autoSwitch : AutoSwitch default AutoSwitch::on {
            ref :> stationControls.autoPort.setAuto; }
        in autoLine : AutoLine default AutoLine::waitingWithReason {
            ref :> stationControls.autoStatusPort; ref :> stationControls.autoPort.offReason; }
        objective { verify 'CL-039-31'; }
    }

    requirement <'CL-111-09'> 'The special activity' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST offer the station's special activity with its QSO exchange.
             The choice offers None, NA VHF, EU VHF, WW Digi, ARRL Digi, Field Day, RTTY Roundup
             and Hound, with the QSO exchange beside it for Field Day and RTTY Roundup; a choice
             gives the station a SetSpecialActivity, which carries both together (CL-073-01). It
             shows specialActivity and qsoExchange as the station gives them.
             While a contest is selected (settingsPort::selectedContest) the choice of the activity
             is disabled, titled 'The contest's activity is in force', and shows activityInForce.
             Under fieldDay and rtty the QSO exchange stays beside it and changeable: a change
             gives a SetSpecialActivity with specialActivity unchanged. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-024-006'> 'The special activity chosen' {
        subject stationControls : WsjtRustUI::Controls;
        @CaseLevel { level = 3; }
        enum def ActivityTried {
            enum 'none'; enum fieldDay; enum hound; enum underContest;
            enum exchangeUnderContest {
                doc /* Under a contest with fieldDay the operator changes the QSO exchange: the
                       station gets a SetSpecialActivity with the new one and specialActivity
                       unchanged. */
            }
        }
        in activity : ActivityTried default ActivityTried::'none' {
            ref :> stationControls.strategySelectionPort.setSpecialActivity;
            ref :> stationControls.activityInForce;
            ref :> stationControls.settingsPort.selectedContest; }
        objective { verify 'CL-111-09'; }
    }

    requirement <'CL-227-01'> 'The shack\'s settings' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST offer every setting of the shack in Settings, a drawer over the
             screen with one tab for each section of ShackSettingsSection, showing each as the
             settings give it, and ask the settings for each change.
             Settings on the bar opens the drawer at the tab shack; the stations keep running and
             Emergency halt stays on screen; its close control, a click outside or Esc (CL-010-08)
             closes it. The tabs stand in the order of ShackSettingsSection, and the content of one
             shows at a time; the page changes from one to another by itself and gives the owners
             no request for it.
             The BrowserPage asks for a tab at its socket (SocketProtocol) each time the tab is
             opened, and again on a new socket for the one open then ('CL-003-04'); when Settings
             closes, in whichever way, it closes the tab there. But while a change waits in the
             editor of CL-097-12, the tab strategies stays open there, on a new socket too; the
             BrowserPage closes it or asks for another tab once none waits. A value that is not
             known takes no change, and a collection that is not known no new member. Until the
             answer with the tab's values ('CL-003-08') has come, a value given with the tab
             (ShackSettingsSection) shows as not known where the BrowserPage has none, and stale
             where it has one; a value given at the opening shows as everywhere else
             ('CL-003-04').
             Until the list of radios ('CL-003-08') has come, the choice of the radio shows the
             radio named and takes no change; where the list could not be read, the field says so.
             An open drawer stays open, at the tab shown, while the shack closes
             (shackLifePort::shackClosing), over a new socket and over a new start of the shack
             ('CL-003-04', 'CL-005-09'), except where the BrowserPage loads itself again for a new
             build ('CL-051-02').
             From shackClosing true until the ShackUI is given it as false, also while the socket
             is lost in between, every control of the drawer is disabled and gives nothing, and
             its help says why (CL-010-31), except the Emergency halt, the tabs and the close
             control, which stay usable; a tab opened meanwhile shows its values as said above.
             Once shackClosing is given as false, every control can be used again, except one that
             another rule disables (the audio drive while levelMode is automatic, the import while
             one runs).
             Every typed change of the drawer not yet given, in the tab shown or in another one,
             stays in its field through all of this, whether or not the field has the focus:
             neither the closing nor a loss of the focus or another tab opened meanwhile nor the
             new start gives it. After the new start the operator finishes the change, also without
             typing anything more, and only then is it given. There are three exceptions. The
             first is a typed audio drive when levelMode comes as automatic after the new start:
             the field is disabled and shows the one in use, and the typed text goes and does not
             count as a typed change not given. The second is the question for new settings, which
             drops every typed change (CL-010-40). The third is a change that waits in the editor
             of CL-097-12: what becomes of it is said there. A value that this editor keeps after a
             refusal, a failure or no answer stays over the closing, a new socket and the new start
             as long as CL-097-12 says.
             A change of the ShackUI, but one of that editor, that still waits (CL-073-01) when
             shackClosing turns true is not given, neither during the closing nor by itself after
             the new start, whatever becomes of the earlier change. A text typed in the field of a
             setting, but for an audio drive or an output power, goes back into its field as a
             typed change not yet given. Every other one is dropped and counts as refused, with the
             reason that the server stops (CL-010-31), which stays as any refusal's does
             (CL-010-16), also over the new socket and the new start. In both cases a tab asked for
             before does not open; the next click opens it.
             A change of a value gives the settings one SaveShack with only that value changed, a
             display setting named by its path (displaySettings.theme, 'CL-005-02'); a
             member of a collection (an entry of the wanted list, a working frequency) is created,
             changed or deleted by its own request; a new one is created with its Add, and leaving
             the field for it gives nothing.
             A text changed in the field of a setting is given once: with Enter or, where Enter was
             not pressed on it, when the operator leaves the field. Another tab asked for, by a
             click or by the ShackUI itself (CL-010-31, CL-010-40), leaves the field too; the last
             one asked for opens once every change of a value or a member not answered yet, one that
             still waits to be given (CL-073-01) too, has been answered without a refusal or a
             failure, an audio drive or an output power also where the transmitter twin did not
             take it ('CL-044-12'). A refusal, a failure or a missing answer that does not show, as
             CL-073-01 says, holds back no tab, nor does an Update, the Reset of the working
             frequencies, a Refresh or a file chosen. After every other refusal, the field's own
             among them, failure or missing answer the tab shown stays, and the next click opens
             the other tab; a setting's field left shows its owner's value again, but in the editor
             of CL-097-12 it keeps the text as said there.
             A refusal or a failure shows (CL-010-16) at the field it names or, where it names none
             or one the tab does not show (revisionConflict, storageUnavailable), at the field or
             the list its change was made in; a change refused while something that uses its value
             runs ('CL-119-09') says what runs. A value shows as changed once the settings give it,
             in the editor of CL-097-12 at once.
             A field that takes a number gives nothing for a text that is no number, nor for an
             empty text where the value cannot be absent, and its refusal says '<label> must be a
             number', <label> the field's; the fields of a working frequency, an audio drive and an
             output power refuse as said below. Every other check is its owner's.
             A working frequency shows its dial frequency in MHz with six decimals, as WSJT-X's
             Frequencies tab, and is typed in MHz; a change gives one UpdateEntry of that row with
             the typed value in whole Hz, rounded to the nearest Hz; its refusal of a text that is
             no number, or empty, says 'Frequency must be a number in MHz'.
             While a typed change has not been given, or a change, typed or chosen, waits to be
             given (CL-073-01), a close or a reload of the window brings the browser's own
             question whether to leave the page, but not from shackClosing true until the ShackUI
             is given it as false; none comes otherwise.
             The audio drives, the Tune levels, the output powers and the LevelMode show as the
             transmitter twin gives them; an audio drive or an output power changed gives it
             SetAudioDrive or SetTxPower. The field of a band's output power offers 1 to 100. While
             levelMode is automatic the field of each band's audio drive is disabled and shows the
             one in use, and its help says that the shack sets the drive itself. Either field
             emptied, or without a whole number, gives no request, and its refusal says '<label>
             must be a whole number'. A value out of range is given as typed; the twin does not take
             it ('CL-044-12'), nor an audio drive once levelMode has become automatic. After Enter
             or on leaving, whether a request is given or the field itself refuses, both fields show
             at once the value the transmitter twin gives, never the typed one. A refusal of the
             request itself shows at the field.
             The display settings count for every StationUI; the operating strategies and the
             contests' keys are edited in the editor of CL-097-12. */
        require 'CL-097-12' { in :>> shackUI = shackUI; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Frequencies tab of Configuration "
                + "(Frequency (MHz) column)";
        }
        @CoderChoice {
            what = "the name of the file an export gives the browser: wsjt-rust_log.adi for the "
                + "ADIF file, wsjt-rust_cabrillo.log for the Cabrillo file";
        }
        @CoderChoice {
            what = "a typed change not given is a text typed in the field of a setting, a change "
                + "of the editor of CL-097-12 that still waits for the one before it, and the "
                + "path typed in the question of CL-010-40 and not yet given; the text in the box "
                + "for a new member, which its Add alone gives, is none, and neither is a value "
                + "refused, failed or left without an answer, nor a text its field has refused "
                + "once the field is left";
        }
        @CoderChoice {
            what = "while a log import of a BrowserPage runs, that page's control for the import "
                + "of a log is disabled and says why, so that a second import cannot take the "
                + "place of the first one's result";
        }
        @CoderChoice {
            what = "the callsign or the name of a station location that is being typed stays in "
                + "its field when the settings change that row meanwhile, and is given only once "
                + "the operator has finished it; when that station location is itself deleted "
                + "meanwhile, its row goes and the typed text with it: nothing is given, and the "
                + "text brings no question whether to leave the page";
        }
        @CoderChoice {
            what = "the question of Factory reset ('CL-097-12') that is open when shackClosing "
                + "turns true stays open: its answer Factory reset is disabled and its help says "
                + "why, as for the drawer's controls, and its Cancel stays usable; once "
                + "shackClosing is given as false, both can be used again";
        }
        @CoderChoice {
            what = "after the new start the operator finishes a typed change kept over it by Enter "
                + "in its field, or by leaving the field after he has been in it again, in a field "
                + "of several lines by leaving it alone; the browser's window losing the focus "
                + "finishes nothing; a text with a button of its own (Add beside it) is given by "
                + "that button, as at any other time";
        }
        @CoderChoice {
            what = "a text that waits when shackClosing turns true and whose field went when the "
                + "operator closed Settings meanwhile is dropped like every other change, and its "
                + "reason shows in the result line ('CL-010-16'); Settings opened again shows the "
                + "owner's value";
        }
        @LeftOpen {
            what = "the name of each tab, as long as it says what the tab holds";
        }
        @LeftOpen {
            what = "how the list of the values a log import corrected or left out is laid out, as "
                + "long as the operator can reach every entry";
        }
        @LeftOpen {
            what = "the wording of what the operator can check for the QSOs TQSL cannot sign, as "
                + "long as it says that the shack does not know which of them is the reason";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    enum def ShackSettingsSection {
        doc /* The sections of the ShackUI's Settings, each one tab, in the order of the tabs
             (CL-227-01); each what it shows, and the values given with its tab, which no UI
             shows elsewhere ('CL-003-08'). */
        enum shack {
            doc /* The shack's callsign, with 'A change restarts the server', grid locator,
                 continent and CQ words; the operator's callsign and the QSO comment each
                 CompletedQSO takes from the settings, the comment with its Retain, and the Retain
                 of the Tx power and of the propagation mode, with the labels of WSJT-X's Log QSO
                 window.
                 Given with it: callsign, gridLocator, shackContinent, cqWords, operatorCallsign,
                 qsoComment, retainQSOComment, retainTxPower, retainPropagationMode. */
        }
        enum radio {
            doc /* The radio, chosen from the list of radios (CL-010-32); the GUIClient; the
                 FlexRadio's address, the address of its announcements and its registration port;
                 the split operation; the output power and the audio drive of each band, the
                 LevelMode, the meters, the warnings and the result of the last level finding, as
                 the transmitter twin gives them; the memory of the Tune levels; the working
                 frequencies; the input and the output AudioEndpoint, chosen from the
                 AudioEndpoint list with its labels, or why it failed, and Refresh, which gives the
                 settings ListAudioEndpoints.
                 Given with it: guiClient, flexRadioAddress, flexDiscoveryAddress,
                 flexRegisterPort, split, rememberTuneLevel, workingFrequencies,
                 inputAudioEndpoint, outputAudioEndpoint, audioEndpoints and audioEndpointFailure;
                 of the transmitter twin audioDrives, txPowers, tuneLevels, toneLevel, levelMode,
                 finding and result. */
        }
        enum operating {
            doc /* Call 1st, Hold Tx Freq, the repetition limit; Enable AP and
                 Decode depth, as WSJT-X's Decode menu; F Tol; OTP URL and Show OTP messages.
                 Given with it: callFirst, holdTx, repetitionLimit, enableAP, decodeDepth,
                 superFoxTolerance, foxVerificationURL. */
        }
        enum wantedAndContests {
            doc /* The wanted list; the most-wanted list with its date and Update; the contest
                 file, with the name of each of its contests (contestNames, 'CL-003-08').
                 Given with it: mostWantedListInUse, mostWantedAttribution. */
        }
        enum files {
            doc /* The import of a log, with its result (ImportResult): the records added, present
                 and confirmed, for each callsign log a record went to its callsign with the
                 records added and present (callsignLogCounts), the values corrected and left out,
                 and for each entry of faults its
                 record number, callsign, date, field and fault in words, and 'corrected to' with
                 takenValue, or 'left out' without one; the result, the answer to an act and no
                 value or event ('CL-003-04'), stands until the next import or until the page is
                 loaded anew, also over a new socket and a new start of the program. An import
                 refused shows, as CL-010-16 says of a refusal, its message alone (ImportRefused),
                 for qsoUnreadable with the record number, the callsign and the date where given,
                 the field and the fault in words; but one refused with writeError also shows each
                 callsign log written before the error, with the same counts as in a result
                 (callsignLogCounts).
                 Export ADIF, of every record (ExportLog); Export Cabrillo, of the contest the
                 operator chooses among those of the file in use (contestNames, 'CL-003-08'), with
                 its header, or why it was refused (CabrilloRefused); either export gives the file
                 to the browser as a download; the country file with Update; the UDPTargets of the
                 external logs, each with its address, enabled, its UDPMessages, its multicastTtl
                 and its multicastInterface; the operator link's webBind and webOrigin, shown and
                 not changed, since no SaveShack changes them;
                 the settings directory, with 'Takes effect at the next start of the server';
                 the upload to LoTW: the TQSL path; the LoTWStationLocations, each with its callsign
                 and its name, to add, change and delete; for each callsign log without one that has
                 records not yet sent, its callsign and their number (logsWithoutStationLocation);
                 and for each entry of lotwNotSigned its callsign and its QSOs TQSL cannot sign
                 (lotwNotSignedQSOs), one line each with call, date, time, band, or 'no band' where
                 it is absent, and mode, then 'and <n> more' when the count is higher by n than the
                 QSOs given; below them, while there is an entry, what the operator can check: that
                 the callsign certificate is there, and its dates, the band and the mode in TQSL,
                 and the callsign and the locator of the station location.
                 Given with it: cabrilloHeader, countryFileStatus, udpTargets, webBind, webOrigin,
                 settingsDirectory, tqslPath; of the shack log lotwNotSignedQSOs. */
        }
        enum pskReporter {
            doc /* Listen to PSK Reporter spots, Use PSK Reporter and Enable PSK Reporter
                 Spotting, as WSJT-X's; the broker of the spots.
                 Given with it: pskSpotsRead, pskSpotsUsed, pskSpotsBroker, receptionReportsSent.
                 */
        }
        enum strategies {
            doc /* The editor of the operating strategies and of the contests' keys (CL-097-12).
                 Given with it: operatingStrategies, contests, strategiesRevision. */
        }
        enum display {
            doc /* The theme; the waterfall's rows, Detailed, Thin or Off; Flatten and the
                 spectrum line; distances in km or miles; Tx messages to Rx Frequency; the
                 OperatorAlerts' Sound and Browser notification, which apply to the ring too.
                 Given with it: none, since displaySettings operates the page. */
        }
    }

    verification <'TC-039-021'> 'Every section of the shack\'s settings' {
        subject shackUI : WsjtRustUI::ShackUI;
        @CaseLevel { level = 3; }
        enum def SectionTried {
            enum shack; enum radio; enum operating;
            enum wantedAndContests { doc /* its run: change createMember */ }
            enum files; enum pskReporter;
            enum strategies {
                doc /* A value of an operating strategy is changed; its run: change updateMember */
            }
            enum display;
        }
        enum def ChangeKind {
            enum saveShack;
            enum createMember { doc /* its run: section wantedAndContests */ }
            enum updateMember { doc /* its run: section radio */ }
            enum deleteMember { doc /* its run: section wantedAndContests */ }
            enum refused; enum refusedWhileUsed;
            enum settingsDirectory { doc /* its run: section files */ }
            enum stationLocations {
                doc /* A LoTWStationLocation is added, one is changed and one is deleted, each by
                       one SaveShack with the whole list; its run: section files */
            }
            enum typedNotGiven;
            enum typedOverNewStart {
                doc /* In this order: the callsign is given, and the operator begins to type his
                       grid locator; shackClosing turns true: the typed text stands in its field,
                       that field and another one are disabled, and nothing is given; the socket is
                       lost, and a new one opens after the new start with shackClosing false: the
                       drawer is still open at the same tab, and the typed text still stands in its
                       field; finished without more typing, it gives exactly one SaveShack, of the
                       grid locator; another field can be changed, and its change is given; its run:
                       section shack. */
            }
            enum waitingOverNewStart {
                doc /* The callsign is given, and before its answer it is corrected and finished,
                       and a switch of the tab is changed twice, so that both second changes wait;
                       shackClosing turns true: neither is given, the corrected callsign stands in
                       its field, the switch shows the settings' value, and the reason shows. After
                       the new start nothing is given by itself, and the callsign, finished by the
                       operator, gives exactly one SaveShack; its run: section shack. */
            }
            enum notAFrequency { doc /* its run: section radio */ }
            enum notANumber {
                doc /* A text that is no number, and an empty one where the value cannot be absent:
                       nothing is given, and the field says so; an empty one where it can be absent
                       gives the change. In the fields of an audio drive and an output power a
                       number that is not whole is refused too, and the value in use shows again at
                       once. Its run: section radio, levelMode manual. */
            }
            enum powerZeroTyped {
                doc /* An output power of 0 is typed: the field shows the value in use again; its
                       run: section radio. */
            }
            enum driveOutOfRange {
                doc /* An audio drive out of its range is typed: the field shows the value in use
                       again; its run: section radio, levelMode manual. */
            }
        }
        enum def TabCourse {
            enum opened {
                doc /* The tab is opened, its values come, and then the change is made. */
            }
            enum valuesNotCome {
                doc /* The tab shows its values as not known and takes no change until they
                       come. */
            }
            enum changedElsewhere {
                doc /* Another BrowserPage changes a value of the open tab, and it shows. */
            }
            enum openedWhenAnswered {
                doc /* A text is changed and another tab clicked: the text is given, the tab shown
                       stays until the answer, and the other opens once it is answered without a
                       refusal or a failure. */
            }
            enum keptByRefusal {
                doc /* As openedWhenAnswered, but refused: the tab stays, with the reason at the
                       field, which shows the settings' value again; the next click opens the other
                       tab and gives nothing. Its run: change refused. */
            }
            enum closed {
                doc /* Settings is closed, and the page closes the tab at its socket. */
            }
        }
        enum def LevelModeShown {
            enum manual {
                doc /* The field of the audio drive can be changed; its run: section radio. */
            }
            enum automatic {
                doc /* In section radio the field of the audio drive is disabled and says why. */
            }
        }
        enum def LogFileUse {
            enum 'none';
            enum importTaken { doc /* its run: section files */ }
            enum importIntoTwoLogs { doc /* its run: section files */ }
            enum importWithFaults {
                doc /* An import taken with values corrected and left out; its run: section files.
                       */
            }
            enum importRefused { doc /* Refused as qsoUnreadable; its run: section files. */ }
            enum importAnswerLost {
                doc /* The answer to a part of the upload is lost once: the upload is reserved again
                       with the same id and size and goes on at the bytes taken, and its result
                       shows as at importTaken, with no refusal; its run: section files. */
            }
            enum adifExported { doc /* its run: section files */ }
            enum cabrilloExported { doc /* its run: section files */ }
        }
        enum def NotSignedShown {
            doc /* The QSOs TQSL cannot sign. */
            enum 'none';
            enum some { doc /* its run: section files */ }
            enum moreThanShown {
                doc /* More of one callsign log than the port gives; its run: section files. */
            }
        }
        in section : SectionTried default SectionTried::shack {
            ref :> shackUI.settingsPort; }
        in change : ChangeKind default ChangeKind::saveShack {
            ref :> shackUI.settingsPort.saveShack; ref :> shackUI.settingsPort.settingsRefused;
            ref :> shackUI.transmitterStatusPort.setAudioDrive;
            ref :> shackUI.transmitterStatusPort.setTxPower;
            ref :> shackUI.transmitterStatusPort.audioDrives;
            ref :> shackUI.transmitterStatusPort.txPowers;
            ref :> shackUI.shackLifePort.shackClosing; }
        in course : TabCourse default TabCourse::opened { ref :> shackUI.settingsPort; }
        in levelMode : LevelModeShown default LevelModeShown::automatic {
            ref :> shackUI.transmitterStatusPort.levelMode; }
        in logFile : LogFileUse default LogFileUse::'none' { ref :> shackUI.logFilePort; }
        in notSigned : NotSignedShown default NotSignedShown::'none' {
            ref :> shackUI.logFilePort.lotwNotSigned;
            ref :> shackUI.logFilePort.lotwNotSignedQSOs; }
        objective { verify 'CL-227-01'; verify 'CL-073-01'; }
    }

    requirement <'CL-227-02'> 'The station\'s settings' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST offer the station's own values, its Tx power and its propagation
             mode, in a Settings drawer of the sections of StationSettingsSection, showing each as
             the station gives it, and ask the station for each change, as CL-227-01 says of the
             ShackUI's drawer. Its sections show all at once, and what CL-227-01 says of tabs does
             not hold here.
             Settings in the controls opens the drawer over the StationUI; the waterfall keeps
             running; its close control or a click outside closes it.
             A change of the Tx power or the propagation mode gives the station a SetLogFields
             (strategySelectionPort), which carries both together (CL-073-01). Set level gives
             transmit a FindLevel (tunePort), whose refusal shows as transmit gives it. The Retain
             switches, the display settings and the operating strategies are the shack's settings
             (CL-227-01). */
        @BuildStatus { build = BuildProgress::built; }
    }

    enum def StationSettingsSection {
        doc /* The sections of a station's drawer, in the order shown; each what it shows. */
        enum logFields {
            doc /* The station's Tx power and propagation mode, with the labels of WSJT-X's Log
                 QSO window. */
        }
        enum level {
            doc /* Set level, for the station's band. */
        }
    }

    verification <'TC-010-024'> 'Every section of a station\'s settings' {
        subject stationControls : WsjtRustUI::Controls;
        @CaseLevel { level = 3; }
        enum def SectionTried { enum logFields; enum level; }
        enum def LevelFound {
            enum 'none';
            enum asked { doc /* its run: section level */ }
            enum refused { doc /* its run: section level */ }
        }
        in section : SectionTried default SectionTried::logFields {
            ref :> stationControls.settingsPort; }
        in logFields : Boolean default false {
            ref :> stationControls.strategySelectionPort.setLogFields;
            ref :> stationControls.strategySelectionPort.txPower; }
        in level : LevelFound default LevelFound::'none' {
            ref :> stationControls.tunePort.findLevel;
            ref :> stationControls.tunePort.transmitterRefusal; }
        objective { verify 'CL-227-02'; }
    }

    requirement <'CL-010-30'> 'The shack\'s frame' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST frame the shack: its bar of the shack's own controls on top, its
             problems below the bar (CL-010-31), the result line (CL-010-16) to their right, and
             below them a tab for each active station, tab A always, and place each station's
             StationUI as a tab or, detached, as its own window, where the settings keep it.
             A station is active while its letter stands in radioControllerPort::attachedLetters
             ('CL-005-09'). The tabs stand in the order of the letters, A
             first; tab A stands also while station A is not active. A tab chosen shows its
             StationUI below the bar, with the label of CL-010-16, and gives the settings a
             SaveShack of stationUIShown with its letter, a view change without a revision
             (CL-005-07). At the ShackUI's start the tab stationUIShown names is chosen as soon as
             its station is active, tab A until then and while it names none ('CL-045-04').
             'Detach' on a tab shows its StationUI as its own window, and the tab stays, a press
             on it bringing the window to the front; 'Back to the tabs' in that window, or its
             closing, shows it as a tab again. stationUIPlaces is one for the shack and says of each
             StationUI whether it is detached, a tab where it names none; a window belongs to the
             BrowserPage that opened it. A BrowserPage that does not have the window of a detached
             StationUI open, also at its own start, shows the StationUI under its tab, with 'Open
             its window', whose press opens the window at the kept place; no window opens without a
             press. When stationUIPlaces names the StationUI a tab again, every BrowserPage closes
             its window of it. Each detach, each return to the tabs and the end of each move or
             resize of a detached window gives the settings a SaveShack of stationUIPlaces, a view
             change without a revision (CL-005-07). The StationUI of a station that is not active
             is not shown, and its place stays kept.
             The ShackUI places the StationUIs and gives them nothing; each StationUI speaks to its
             owners itself.
             The bar holds, left to right: the slice count, the shack time, the transmitter's
             meters (CL-010-31), Settings (CL-227-01), Emergency
             halt (CL-037-03) and the closing (CL-010-31). */
        require 'CL-010-31' { in :>> shackUI = shackUI; }
        require 'CL-037-03' { in :>> shackUI = shackUI; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the positions of its windows kept "
                + "with its settings";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-021'> 'The frame, its tabs and its Emergency halt' {
        subject shackUI : WsjtRustUI::ShackUI;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def TabsShown { enum onlyA; enum aNotActive; enum several; }
        enum def PlaceChange {
            enum 'none'; enum detached; enum backToTabs; enum windowClosed; enum moved;
            enum keptPlace; enum notActive;
            enum windowNotOpen { doc /* Detached, its window not open on this page. */ }
        }
        enum def HaltPlace { enum onBar; enum coveredOrScrolled; enum inQuestion; }
        enum def ShownAtStart {
            enum noneKept;
            enum keptActive { doc /* its run: tabs several */ }
            enum keptNotYetActive;
        }
        in tabs : TabsShown default TabsShown::onlyA {
            ref :> shackUI.radioControllerPort.attachedLetters; }
        in shownAtStart : ShownAtStart default ShownAtStart::noneKept {
            ref :> shackUI.settingsPort.stationUIShown; ref :> shackUI.settingsPort.saveShack; }
        in place : PlaceChange default PlaceChange::'none' {
            ref :> shackUI.settingsPort.stationUIPlaces; ref :> shackUI.settingsPort.saveShack; }
        in halt : HaltPlace default HaltPlace::onBar {
            ref :> shackUI.haltRequestPort.emergencyHaltRequest; }
        objective { verify 'CL-010-30'; verify 'CL-037-03'; }
    }

    requirement <'CL-010-31'> 'The shack\'s own controls' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST offer on its bar the slice count and the closing, show there the
             shack time and the transmitter's meters, and list the shack's problems below it.
             The closing's button reads 'Stop server'. It asks on that page alone, in one line:
             'Stop the server? Every station shuts down.', with Yes and No; Yes gives the shack the
             ShackCloseAnswer, No closes the question and gives nothing.
             While the shack log's read has not ended (logFilePort::logFileRead absent) the bar
             shows 'Starting', and while the shack closes (shackLifePort::shackClosing) 'Stopping',
             and in both not the closing; while the shack closes no page shows the closing's
             question. The question for new settings (CL-010-40) offers the closing too, with the
             same button and question.
             Every text the ShackUI shows about the end of the shack says that the server stops,
             never that a program or the shack closes: also the help of the button and of Yes, why
             a control is disabled meanwhile, and the message of the refusal shackClosing of a log
             import (ImportRefused). Only the help of No says that the server goes on.
             The slice count, shown only while the radio offers more than one slice
             (radioControllerPort::slicesOffered), offers 1 to slicesOffered and shows the setting
             sliceCount; a choice gives the settings a SaveShack of sliceCount.
             The shack time shows as UTC, HH:MM:SS (timeConditionPort::currentTimeMs).
             The meters show as the transmitter twin gives them (transmitterStatusPort::meters):
             the SWR with one decimal (swrTimesTen), in the colour CL-010-16 maps to it, the ALC
             and the output power.
             Below the bar the ShackUI lists its problems as the controls list theirs (CL-037-02):
             radioNotReady, shackTimeOff, otherRadioFound, alcHigh, poLow, powerNotReached,
             swrHigh, swrFault, noLogFile, callsignLogUnreadable, logWriteError, lotwUploadFailed,
             lotwQSOsNotSigned, lotwStationLocationMissing, settingsDirectoryMissing,
             savedNotUsable, strategyRenamed and the operator link's entries, whether or not a
             station is active.
             A click on lotwUploadFailed, lotwQSOsNotSigned, lotwStationLocationMissing or
             settingsDirectoryMissing opens Settings at files, one on strategyRenamed at
             strategies, one on radioNotReady, otherRadioFound, alcHigh, poLow, powerNotReached,
             swrHigh or swrFault at radio; the operator link's entries take the clicks of
             CL-037-02; a click on noLogFile, callsignLogUnreadable, logWriteError or
             savedNotUsable does nothing. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp "
                + "MainWindow::acceptQSO, the warning Log file error for each QSO it cannot "
                + "write";
        }
        @DiffersFromSource {
            what = "WSJT-X shows its warning until the operator closes it; the ShackUI's entry "
                + "stands for the rest of the run and has no close ('CL-010-31').";
        }
        @LeftOpen {
            what = "the wording of the texts about the end of the shack that are not quoted, as "
                + "long as each says that the server stops, and the help of No that it goes on";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-022'> 'The shack\'s own controls and its problems' {
        subject shackUI : WsjtRustUI::ShackUI;
        @CaseLevel { level = 3; }
        enum def Closing { enum 'none'; enum confirmed; enum notConfirmed; }
        enum def ProblemShown {
            enum 'none'; enum radioNotReady; enum shackTimeOff; enum otherRadioFound;
            enum alcHigh; enum poLow; enum powerNotReached;
            enum swrHigh { doc /* its run: swr high */ }
            enum swrFault { doc /* its run: swr fault */ }
            enum noLogFile;
            enum callsignLogUnreadable {
                doc /* The file of another callsign than the shack's could not be used. */
            }
            enum logWriteError; enum lotwUploadFailed; enum lotwQSOsNotSigned;
            enum lotwStationLocationMissing;
            enum settingsDirectoryMissing; enum savedNotUsable; enum strategyRenamed;
            enum linkLost {
                doc /* The BrowserPage's socket is lost: the entry stands alone, its text fits, and
                       the block shows no scroll bar. */
            }
        }
        enum def SwrShown { enum normal; enum high; enum fault; enum notGiven; }
        enum def BarLine {
            enum 'none';
            enum closing { doc /* The shack closes while the page's question stands. */ }
            enum starting { doc /* The shack log's read has not ended. */ }
        }
        enum def EntryClicked {
            enum notClicked;
            enum opensFiles { doc /* its run: problem settingsDirectoryMissing */ }
            enum opensFilesForNotSigned { doc /* its run: problem lotwQSOsNotSigned */ }
            enum opensStrategies { doc /* its run: problem strategyRenamed */ }
            enum opensRadio { doc /* its run: problem radioNotReady */ }
            enum doesNothing { doc /* its run: problem savedNotUsable */ }
        }
        enum def SecondsShown {
            enum asGiven;
            enum counted {
                doc /* Between two values the shack time runs on; the next value takes its place,
                       and a stale one stands still. */
            }
        }
        in slicesOffered : Integer default 1 {
            ref :> shackUI.radioControllerPort.slicesOffered;
            ref :> shackUI.settingsPort.sliceCount; }
        in closing : Closing default Closing::'none' {
            ref :> shackUI.shackLifePort.shackCloseAnswer; }
        in problem : ProblemShown default ProblemShown::'none' {
            ref :> shackUI.transmitterStatusPort.radioNotReady;
            ref :> shackUI.transmitterStatusPort.retryAfterMs;
            ref :> shackUI.transmitterStatusPort.warnings;
            ref :> shackUI.timeConditionPort.timeCondition;
            ref :> shackUI.radioControllerPort.radioDiffers;
            ref :> shackUI.logFilePort.lotwUploadFailures;
            ref :> shackUI.logFilePort.lotwNotSigned;
            ref :> shackUI.logFilePort.logsWithoutStationLocation;
            ref :> shackUI.settingsPort.lotwStationLocations;
            ref :> shackUI.logFilePort.logFileRead; ref :> shackUI.logFilePort.notLoggedQSOs;
            ref :> shackUI.logFilePort.unreadableCallsignLogs;
            ref :> shackUI.settingsPort.runDirectory; ref :> shackUI.settingsPort.unusableSaved;
            ref :> shackUI.settingsPort.renamedStrategies; }
        in barLine : BarLine default BarLine::'none' {
            ref :> shackUI.shackLifePort.shackClosing; ref :> shackUI.logFilePort.logFileRead; }
        in swr : SwrShown default SwrShown::normal {
            ref :> shackUI.transmitterStatusPort.meters;
            ref :> shackUI.transmitterStatusPort.warnings; }
        in clicked : EntryClicked default EntryClicked::notClicked { ref :> shackUI; }
        in seconds : SecondsShown default SecondsShown::asGiven {
            ref :> shackUI.timeConditionPort.currentTimeMs; }
        objective { verify 'CL-010-31'; verify 'CL-010-16'; }
    }

    requirement <'CL-010-32'> 'The radio chosen and a slice lost' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST ask the operator for the radio while none is named and none is
             found, warn while the radio found is another than the one named, and ask him whether
             to open a new slice for each slice of the shack lost from outside it.
             When radioControllerPort::noRadio comes as true, and so not before the first search for
             the radio has ended, and the last value the page had was false or it had none, the
             ShackUI opens Settings at the tab radio, also when it comes with a new socket's
             opening ('CL-003-04'); where Settings is open already, neither the tab nor the focus
             moves, since the operator may be typing. At no other moment does noRadio open it: once
             the operator has closed Settings, it stays closed while noRadio is still true.
             While Settings is open and noRadio is true, Settings shows 'Choose the radio' above
             the content of whichever tab is shown; the line goes when noRadio turns false.
             The radio is chosen from the list of radios, Hamlib's rigs and the FlexRadio models,
             each with the slices it offers; a choice gives the settings a SaveShack of radio, and
             the radio controller connects to it by itself ('CL-008-04').
             While the radio found differs from the one named (radioDiffers), otherRadioFound
             stands below the bar (CL-010-31); the setting stays as it is.
             For each letter of a slice lost and not answered, as the radio controller gives them
             (radioControllerPort::slicesLost), the ShackUI asks in one line: 'Slice <letter> was
             closed outside the shack, perhaps by SmartSDR. Open a new slice?', with Yes and No;
             Yes gives the SliceLostAnswer of its letter with openNew true, No with openNew false.
             The questions stand one below the other, and each goes on every page when its letter
             goes, whoever answered it. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Settings, Radio, Rig, the list of "
                + "Hamlib's rigs";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-023'> 'The radio chosen, a radio that differs and a slice lost' {
        subject shackUI : WsjtRustUI::ShackUI;
        @CaseLevel { level = 3; }
        enum def RadioState {
            enum named; enum noneNamedNoneFound; enum chosen; enum differs;
            enum searchNotEnded { doc /* None is named and the first search has not ended. */ }
            enum noneFoundWhileSettingsOpen {
                doc /* The operator is typing in the tab shack of Settings when noRadio turns true:
                       'Choose the radio' shows above the tab's content, and the tab, the focus and
                       the text stay. */
            }
            enum noneFoundOverLoss {
                doc /* Settings is closed, and noRadio is false when the socket is lost and true in
                       the new opening: Settings opens at the tab radio. */
            }
        }
        enum def SliceLost {
            enum 'none'; enum answeredYes; enum answeredNo; enum two; enum answeredOnOtherPage;
        }
        in radio : RadioState default RadioState::named {
            ref :> shackUI.settingsPort.radio; ref :> shackUI.radioControllerPort.radioFound;
            ref :> shackUI.radioControllerPort.radioDiffers;
            ref :> shackUI.radioControllerPort.noRadio; }
        in sliceLost : SliceLost default SliceLost::'none' {
            ref :> shackUI.radioControllerPort.slicesLost;
            ref :> shackUI.radioControllerPort.sliceLostAnswer; }
        objective { verify 'CL-010-32'; }
    }

    requirement <'CL-010-40'> 'The question for new settings' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* While settingsPort::settingsQuestion is not none ('CL-005-24'), the ShackUI MUST show
             the question for new settings over the screen on every open page.
             While it is open the question reads 'No settings found in <directory>. Create new
             settings?', with two answers, 'Create new settings' and 'Use another directory'.
             'Create new settings' gives the settings one CreateSettings. Once its answer says that
             it is taken and settingsQuestion is none, Settings opens at the tab shack on the page
             that gave it, so that the operator enters his callsign, his grid locator, his radio
             and the output power of his bands.
             'Use another directory' shows a field for the path and its confirmation, which gives
             one SaveShack of settingsDirectory with the revision; unlike in the field of a setting
             in Settings (CL-227-01), neither Enter in this field nor leaving it gives anything. An
             empty path is not given. A path not given, an empty one or one of blanks only, brings
             no refusal (CL-010-16). A path typed and not confirmed is dropped when the question
             closes or has no answer to give any more.
             A refusal, a failure or no answer (CL-073-01) shows in words in the question, which
             stays, and not in the result line (CL-010-16); one that comes when the question is
             gone already, answered on another page, shows in the result line.
             While it is otherDirectoryNamed the question reads 'Settings directory <directory> is
             used from the next start. Stop the server and start it again.' and has no answer to
             give.
             In both texts <directory> is settingsPort::questionDirectory.
             In both the question offers the closing, 'Stop server' with its own question, where
             the bar offers it (CL-010-31), and an Emergency halt (CL-037-03).
             Only the value closes the question, on every page at once: not Esc (CL-010-08), a
             click outside, a reload or a new socket. By itself it does not hold the load of a new
             build ('CL-051-02'), but a path typed in it and not yet given does, as a typed change
             of the settings, and the closing's question over it does, as a confirmation.
             Nothing else of the page takes an act meanwhile. What was typed or edited in Settings
             (CL-227-01) or in a station's Settings (CL-227-02) and not given is dropped when the
             question shows, and is given neither then nor after the answer, since it belonged to
             settings that are gone; either stays open behind the question. While the shack closes
             (shackLifePort::shackClosing) the question does not show. */
        @CoderChoice { what = "the confirmation of the path reads 'Use this directory'"; }
        @CoderChoice {
            what = "a path given and not taken, or left without an answer, stays in the field and "
                + "counts as given, so the load of a new build does not wait for it";
        }
        @CoderChoice {
            what = "the path is given without the blanks at its ends, and one of blanks only, like "
                + "an empty one, is not given";
        }
        @CoderChoice {
            what = "while the answer to 'Create new settings' or to the confirmation of the path "
                + "is awaited, pressing either gives nothing; the closing and the Emergency halt "
                + "act as ever";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-027'> 'The question for new settings, shown and answered' {
        subject shackUI : WsjtRustUI::ShackUI;
        @CaseLevel { level = 3; }
        enum def QuestionShown {
            enum open;
            enum notAsked { doc /* No question shows; its run: course reloaded. */ }
            enum otherDirectoryNamed {
                doc /* The text shows without an answer to give; its run: course reloaded. */
            }
        }
        enum def QuestionCourse {
            enum created {
                doc /* One CreateSettings; the question goes once settingsQuestion is none, and
                       Settings opens at the tab shack once the answer says too that it is taken. */
            }
            enum createFails { doc /* The failure shows in the question, which stays. */ }
            enum directoryGiven {
                doc /* One SaveShack of the path with the revision; an empty path gives none. */
            }
            enum directoryRefused { doc /* The reason shows in the question, which stays. */ }
            enum answeredOnOtherPage {
                doc /* The question goes, and Settings does not open. */
            }
            enum directoryGivenAfterOtherPageCreated {
                doc /* The path is confirmed just as another page has created the settings: the
                       question is gone, the refusal revisionConflict shows in the result line, and
                       Settings does not open. */
            }
            enum reloaded;
            enum escPressed { doc /* The question stays, and so does what is behind it. */ }
            enum closingAsked {
                doc /* The closing's question stands over it; No leads back to it, and Yes gives the
                       ShackCloseAnswer and takes it away. */
            }
            enum newBuildSeen {
                doc /* The page loads itself again, and the question shows after it. */
            }
            enum newBuildWhileTyped {
                doc /* A path is typed and not given: the page loads itself only once it is given or
                       dropped. */
            }
            enum settingsTypedBefore {
                doc /* A text is typed in the tab shack of Settings and not given when the page's
                       new socket brings the question, and the settings are then created: the
                       CreateSettings is the only request given, and Settings shows the settings'
                       values. */
            }
        }
        in question : QuestionShown default QuestionShown::open {
            ref :> shackUI.settingsPort.settingsQuestion;
            ref :> shackUI.settingsPort.questionDirectory; }
        in course : QuestionCourse default QuestionCourse::created {
            ref :> shackUI.settingsPort.createSettings; ref :> shackUI.settingsPort.saveShack;
            ref :> shackUI.settingsPort.settingsFailed;
            ref :> shackUI.settingsPort.settingsRefused;
            ref :> shackUI.shackLifePort.shackCloseAnswer; }
        assert constraint answerNeedsQuestion {
            question == QuestionShown::open or course == QuestionCourse::reloaded
                or course == QuestionCourse::escPressed or course == QuestionCourse::closingAsked
                or course == QuestionCourse::newBuildSeen }
        objective { verify 'CL-010-40'; }
    }

    requirement <'CL-073-01'> 'A request given once' {
        subject ui : WsjtRustUI::UI;
        doc /* Each UI MUST give each request of the operator once, the changes of one value that
             wait together as one (but in the editor of CL-097-12), take its owner's answer as its
             outcome, and never give a request again by itself, but for the upload of a log file.
             A value the request changes shows as changed only once its owner gives it, but in the
             editor of CL-097-12; a refusal shows as CL-010-16 says. A request whose link fails
             before its answer comes shows 'No answer from the server' where a refusal in its
             answer would show; whether it was taken shows in the values its owner gives.
             When the operator types a value in a field, an offset too (CL-050-01), or chooses one,
             the switch of a setting such as Call 1st or a Retain included, while an earlier change
             of the same value from that UI waits for its answer, the UI gives the later one once
             the earlier has been answered or its link has failed, so that the later one holds.
             A change of the ShackUI that waits when the shack closes is not given (CL-227-01). Of
             several changes of one field that come while the earlier waits, the UI gives only the
             last. An earlier one that was answered never makes the owner refuse the later one, as
             by the revision ('CL-005-07'); after one left without an answer the later one goes
             with the values and the revision the owner has given by then, and can be refused with
             revisionConflict where the owner has taken the earlier one unseen. When the later one
             is refused its reason shows, and the value stays as its owner gives it.
             Neither the answer to the earlier change nor a value given meanwhile takes away a
             text typed since.
             Where one request carries several fields together, as a SetLogFields, a
             SetSpecialActivity and a SaveShack of cabrilloHeader, udpTargets,
             lotwStationLocations or stationUIPlaces do, they wait as one value, and each act that
             changes one of them waits like a typed change, also a button's, as an external log
             added or deleted, or a LoTWStationLocation added, changed or deleted. The request
             carries every act that waits: for each field the operator's last change where that
             change waits, or is taken and not given back by the owner yet, else the value as the
             owner gives it, and of a list each entry so added and none so deleted. A change
             refused, failed or left without an answer is not carried on.
             No other press of a button, no step by a button, the wheel or a key and no click in
             the waterfall or on the bar of a free slot waits for an earlier change, a halt least
             of all. When such an act sets the same value, as a step, Free, Tx=Rx, Rx=Tx or such a
             click sets an offset, the change of that value that still waits is dropped, so that
             the last act holds.
             The editor of CL-097-12 differs: it gives its requests one after the other, whatever
             value they are of, each of them and in order, those of its Copy, Delete and Factory
             reset among them. What each carries, what stays at its control after a refusal, and
             what becomes of one that still waits when the shack closes, is as CL-097-12 says.
             A change that waits is not given yet: it holds the load of a new build ('CL-051-02'),
             and one made in Settings or in a station's Settings is dropped with what was typed
             there when the question for new settings shows (CL-010-40). That question is the
             exception: while the answer to one of its two requests is awaited, a press there
             gives nothing, as CL-010-40 says, and nothing waits.
             A change given after it has waited is no next request for any place that shows a
             refusal (CL-010-16), a field, a list or the result line: the reason of a refused
             change of another field stays. Where a further change of the field has been given
             since, waits or was dropped at the closing (CL-227-01), neither a refusal nor a
             failure nor a missing answer of the earlier one shows, but the outcome of the further
             one. A text typed and not finished, also one gone back into its field at the closing,
             is no such change and hides nothing.
             When the answer to a reservation or a part of an upload ('CL-003-13') is lost, the
             BrowserPage reserves the upload again by itself, with the same id and size, and goes
             on at the bytes taken, so that a single lost answer shows nothing and the import has
             its result as if none had been lost. When answers stay lost in a row it gives up, and
             the upload shows 'No answer from the server'. */
        @LeftOpen {
            what = "how many answers lost in a row end an upload; the limits: one lost answer does "
                + "not end it, and it ends while the link stays down, so that the operator sees "
                + "'No answer from the server'";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-073-001'> 'A request taken or refused' {
        subject ui : WsjtRustUI::StationUI;
        @CaseLevel { level = 3; }
        enum def Outcome { enum taken; enum refused; enum noAnswer; }
        enum def SecondChange {
            doc /* What the operator changes while his first change, of the Tx power, waits for its
                   answer. */
            enum 'none';
            enum sameValueAgain {
                doc /* The Tx power again: its SetLogFields is given once the first is answered, and
                       the second value holds. */
            }
            enum otherLogField {
                doc /* The propagation mode: the SetLogFields given once the first is answered
                       carries both changes. */
            }
            enum firstRefused {
                doc /* The propagation mode, and the station refuses the first change: the
                       SetLogFields given after the refusal carries the Tx power as the station
                       gives it, and the reason of the refusal stays shown. */
            }
            enum firstRefusedOvertaken {
                doc /* The Tx power again, and the station refuses the first change: no reason
                       shows, and the second value holds. */
            }
        }
        in outcome : Outcome default Outcome::taken { ref :> ui.controls.settingsPort; }
        in secondChange : SecondChange default SecondChange::'none' {
            ref :> ui.controls.strategySelectionPort.setLogFields;
            ref :> ui.controls.strategySelectionPort.strategySelectionRefused;
            ref :> ui.controls.strategySelectionPort.txPower;
            ref :> ui.controls.strategySelectionPort.propagationMode; }
        objective {
            verify 'CL-073-01';
            verify 'CL-227-02' { subject :>> controls = ui.controls; }
        }
    }

    requirement <'CL-097-12'> 'The operating strategies\' editor' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST offer an editor of the operating strategies of the settings and of
             the contests' keys, whose changes select nothing.
             It is the content of its section of the shack's Settings (CL-227-01,
             ShackSettingsSection::strategies); the stations keep running. It lists
             the operating strategies, Default first, the built-ins and then the operator's own,
             and after them the contests of the file in use (settingsPort::contests).
             A new operating strategy is made only by Copy, which gives one CreateEntry at once: of
             the strategy as the settings hold it, its highlights among it, under the name '<name>
             copy'. Once it is taken, the copy stands in the list and is the entry the editor
             shows, its name a field like the others. A refused copy shows its reason at the list
             and leaves the entry shown as it was.
             A built-in is changed in place: its name is not edited, and it has no Delete;
             'Factory reset' asks first, in one line: 'Set <name> back to the values it ships
             with? Your changes to it are lost.', with Factory reset and Cancel; Factory reset
             gives the settings its request, which they take without effect for an unchanged
             built-in ('CL-216-01').
             A contest's keys are edited in place and set back by Factory reset as a built-in's,
             with the same question, by an UpdateEntry and a DeleteEntry of contestKeys
             ('CL-216-01'). Of its ranking keys only those that count for a contest show
             (Contest::rankingKeys); its name is not edited, it has no Delete and is not copied.
             An operating strategy shows its decisions in their order, the OperatorAlert among
             them (Off or a sound, each heard when chosen), the CQ pause and 'CQ calls without an
             answer'.
             Beside the other keys an operating strategy and a contest show their highlights, one
             line for each entry in the order of the list, a contest's with newMultiplier. Each line
             shows its HighlightClass by its name as its row will look, on its background with the
             text of CL-010-16, also while it is off, and lets the operator set it on or off, choose
             its background and move it one place up or down; the first line cannot go up and the
             last cannot go down. No text colour is offered. Factory reset sets the highlights back
             with the other keys.
             Each changed value gives the settings one UpdateEntry; there is no Save. A typed one, a
             date among them, is given as CL-227-01 says of the field of a setting; but in a field
             of several lines Enter begins a new line, and only leaving it gives the text. A choice,
             a switch, a highlight set on or off and one moved are given at once, a highlight's
             background once the choice of the colour is finished, not at the colours passed over
             on the way. The change shows at once at its control or in the highlight's line.
             The request carries the whole strategy or all of the contest's keys: the values the
             settings give, with the value changed now and, of the values that stand refused,
             failed or without an answer, only those of its group. The groups are region with
             regionContinents; leaveMode with leaveCalls, leaveCallsHeard, goneMinutes and
             txChanges; and workedSince with its kind and dates. Every other value, the name and
             the whole list of the highlights among them, is a group of its own. So values that are
             valid only together are refused until the last of them is there and are then taken
             together, and a refused value holds back no change of another group.
             Another leaveMode, region or kind of workedSince chosen takes away the values of its
             group that it does not have (AutoKeys, RankingKeys::regionContinents, WorkedSince),
             with every reason at their fields: these are empty, and a request that carries the
             choice leaves them out. A value it has is carried as it stands; one taken away before
             shows again, and is carried, as the settings give it. A value typed afterwards that
             the choice does not have is given and refused as any other.
             A value refused, failed or left without an answer stays at its control until it is
             changed or taken, or until the operator chooses another entry of the list, opens
             another tab or closes Settings, a confirmed Factory reset is given, or the question
             for new settings shows (CL-010-40): then the settings' value shows again.
             Its reason shows where CL-227-01 says: for region selected without a continent at the
             continents, for leaveMode untilLogged without its number at goneMinutes, for
             workedSince fromTo without dates at firstDate. A group shows one such reason, as long
             as the values it is of stay and until the next request of the group has its outcome:
             taken, it clears the reason; else its own reason shows instead.
             A text the field itself refuses, as no number where one is needed or no list in the
             form of the DXCC entities, gives nothing and stays as long as a refused value, its
             reason at that field, whatever is answered for the rest of its group; a request for
             another change carries the settings' value of that key.
             The editor gives one request at a time: a change made while the one before waits for
             its answer, or before the settings' values after that answer have come, is given after
             it, in order and with the revision they then have, also when Settings has been closed
             meanwhile; so a change of the editor that was answered refuses none after it with
             revisionConflict.
             While the socket alone is lost, a change waits until the settings' values come again.
             What still waits when shackClosing turns true is given neither then nor after the new
             start: a change counts as one without an answer and stays at its control with that
             reason (CL-073-01); where Settings is closed, the reason shows in the result line.
             Another entry chosen in the list leaves the field, and opens once every change of the
             editor still waiting has been answered without a refusal or a failure. After one, the
             field's own among them, or without an answer, the entry shown stays with the reason,
             and the next choice opens the other. The same holds for Copy. After a rename is taken
             the editor goes on with the strategy under its new name.
             Delete, of the operator's own only, and a confirmed Factory reset give their request
             after the changes still waiting, whatever became of these, Delete under the name the
             settings then have. The settings refuse to delete or rename a strategy a station has
             selected ('CL-119-09'), and the editor shows the refusal. */
        @CoderChoice {
            what = "each opening of Settings begins the editor at Default; but while a request of "
                + "the editor still waits for its answer or to be given, at the entry that request "
                + "belongs to";
        }
        @CoderChoice {
            what = "a value refused, failed or left without an answer after Settings has been "
                + "closed is kept while a request of the editor still waits, and a waiting change "
                + "of its group carries it; once none waits and Settings is still closed, it is "
                + "dropped. Its reason stands in the result line: a change that waited already "
                + "when the reason came is no next request there (CL-010-16), but the reason goes "
                + "once the next request of its group is taken";
        }
        @CoderChoice {
            what = "a Copy, a Delete or a confirmed Factory reset that still waits when "
                + "shackClosing turns true, and so is not given, shows 'No answer from the "
                + "server' at the list, with Settings closed in the result line";
        }
        @CoderChoice {
            what = "a rename left without an answer and taken all the same: once the settings "
                + "give a strategy under the new name and none under the old one, the editor goes "
                + "on with it under the new name, and the reason goes";
        }
        @CoderChoice {
            what = "a value refused, failed or left without an answer that the operator has "
                + "meanwhile changed again, or taken away by a choice, shows no reason, neither "
                + "in the editor nor in the result line; what comes of the later change shows. "
                + "Another entry chosen, or Copy, is held back by it as by any other refusal; "
                + "another tab asked for is not (CL-227-01)";
        }
        @CoderChoice {
            what = "a change made of a strategy while its Delete waits is not given once the "
                + "Delete is taken; where the Delete is not taken, it is given after it";
        }
        @CoderChoice {
            what = "once a Delete is taken the editor shows Default, or the entry the operator has "
                + "chosen meanwhile";
        }
        @CoderChoice {
            what = "a value given before the question for new settings shows ('CL-010-40'), and "
                + "refused, failed or left without an answer after it, shows its reason in the "
                + "result line, since its control shows the settings' value again";
        }
        @CoderChoice {
            what = "a text typed in a field of the editor, kept over a new start (CL-227-01) and "
                + "not yet finished, goes when another entry opens or Settings is closed, and "
                + "nothing is given of it";
        }
        @CoderChoice {
            what = "while the background of a highlight is being chosen, the name in its line "
                + "shows on each colour passed over; where the choice is left without one, the "
                + "line shows the background as before";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-097-020'> 'An operating strategy copied, edited or deleted' {
        subject shackUI : WsjtRustUI::ShackUI;
        @CaseLevel { level = 3; }
        enum def EditorAction {
            enum copied {
                doc /* Copy gives one CreateEntry of '<name> copy' with the highlights; once the
                       settings give it, it stands in the list and is shown. */
            }
            enum copyRefused {
                doc /* The reason shows at the list, and the entry shown stays. */
            }
            enum typedValueEdited {
                doc /* Of an own strategy a typed value is given by leaving its field and one by
                       Enter, each by one UpdateEntry; there is no button Save. In a field of
                       several lines Enter begins a new line and gives nothing, and leaving it gives
                       the text by one UpdateEntry. The name is typed and taken: the editor shows
                       the strategy under its new name, and a value changed then gives one
                       UpdateEntry under that name. */
            }
            enum choiceMade { doc /* A choice and a switch give one UpdateEntry each, at once. */ }
            enum deleted {
                doc /* Also with a typed value just left and refused: it does not hold back
                       Delete. */
            }
            enum selectedDeleted; enum operatorAlertChosen;
            enum builtinEdited {
                doc /* A typed value, a choice or a switch, and a highlight are changed, and
                       Settings is closed without anything else: each was given, and the next
                       opening shows them as the settings give them. */
            }
            enum factoryReset;
            enum refusedValue {
                doc /* The value stays at its control with its reason; a value of another group
                       changed then gives one request without it, and the refused one and its reason
                       stay; another entry chosen then opens, and back at the first one the
                       settings' value shows. */
            }
            enum keysValidTogether {
                doc /* Region selected is refused and stays at its control, and the reason shows at
                       the continents; a continent set then gives one request with both, and once it
                       is taken the reason is gone. LeaveMode untilLogged chosen in the place of
                       calls gives one request without the numbers of calls, whose fields are empty;
                       it is refused and stays, and the reason shows at goneMinutes; goneMinutes
                       typed then gives one request with both, and once it is taken the reason is
                       gone. */
            }
            enum changedWhileAwaited {
                doc /* A second change made while the first waits for its answer goes only after
                       it, with the new revision, and carries both. */
            }
            enum closedWhileAwaited {
                doc /* As changedWhileAwaited, but Settings is closed before the answer: the second
                       is still given. */
            }
            enum closingWhileAwaited {
                doc /* As changedWhileAwaited, but shackClosing turns true before the answer: the
                       second is given neither then nor after the new start, and stays at its
                       control with 'No answer from the server'. */
            }
            enum contestKeysEdited { doc /* As builtinEdited, of a contest. */ }
            enum contestKeysReset;
            enum highlightsEdited {
                doc /* Of an operating strategy one HighlightClass set off, one given a background
                       that asks for white text and one moved up: its line shows each at once, and
                       each gives one request with the whole list; the first cannot go up, the last
                       cannot go down. */
            }
            enum contestHighlightsEdited {
                doc /* As highlightsEdited, of a contest, whose list has newMultiplier. */
            }
        }
        in edit : EditorAction default EditorAction::copied {
            ref :> shackUI.settingsPort; }
        objective { verify 'CL-097-12'; }
    }

    requirement <'CL-042-07'> 'The OperatorAlerts announced and listed' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* Band Activity MUST list the station's OperatorAlerts and announce each new one by
             sound and by the browser's notification, as the settings say.
             'Alerts' (CL-039-04) opens the history as ranking gives it (operatorAlertHistory,
             oldest first), listed from its last entry to its first, so newest first, each
             '<HH:MM:SS> <callsign> <message> · <selection> · <band> <OperatingMode> · <snr> dB',
             with Clear, which gives ranking a ClearOperatorAlerts.
             Each BrowserPage announces for itself; what it is given at the opening of its socket
             ('CL-003-08') is listed and not announced, a ring (CL-042-08) among it.
             An OperatorAlert is new when it is an entry of operatorAlertHistory whose id is above
             the highest the BrowserPage has been given on this socket. Each new one is
             announced: it plays its sound while
             the setting alertSound is on and the page is shown, and gives the notification 'Alert
             <callsign>' with '<message> · <selection>' while alertNotification is on, also while
             the page is hidden. One of a station that calls the shack is announced as CL-042-08
             says, and in no other way. */
        require 'CL-042-08' { in :>> bandActivity = bandActivity; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-042-007'> 'The OperatorAlert history, its sound and its notification' {
        subject bandActivity : WsjtRustUI::BandActivity;
        @CaseLevel { level = 3; }
        enum def AlertChoice { enum bothOff; enum sound; enum notification; }
        enum def PageShown { enum shown; enum hidden { doc /* its run: choice notification */ } }
        enum def AlertKind { enum ordinary; enum ring { doc /* its run: choice sound */ } }
        enum def AlertGiven { enum asNew; enum atOpening { doc /* its run: choice sound */ } }
        in choice : AlertChoice default AlertChoice::bothOff {
            ref :> bandActivity.displaySettings; }
        in page : PageShown default PageShown::shown { ref :> bandActivity; }
        in clear : Boolean default false {
            ref :> bandActivity.rankingPort.clearOperatorAlerts; }
        in alertKind : AlertKind default AlertKind::ordinary {
            ref :> bandActivity.rankingPort.operatorAlertHistory; }
        in alertGiven : AlertGiven default AlertGiven::asNew {
            ref :> bandActivity.rankingPort.operatorAlertHistory; }
        objective { verify 'CL-042-07'; verify 'CL-042-08'; }
    }

    requirement <'CL-042-08'> 'A station that calls the shack rings' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* Band Activity MUST ring with the old phone ring for each new OperatorAlert of a
             station that calls the shack, and tell it by the browser's notification, as the
             settings say.
             Such an OperatorAlert is one ranking gives with callsOwnStation. It plays its sound,
             the old phone ring, and no other sound, while alertSound is on and the page is shown;
             alertSound off mutes it. It gives the notification '<callsign> calls you' with its
             message while alertNotification is on, also while the page is hidden. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-006-08'> 'The waterfall' {
        subject waterfall : WsjtRustUI::Waterfall;
        doc /* The waterfall MUST show receive's spectrum rows over 0 to 3000 Hz, newest on top,
             with the frequency ruler, the strip, the free slots, the receive level and why
             receive is not ready.
             Across the screen's width: the frequency ruler of 0 to 3000 Hz, the waterfall below it
             with a ruler of seconds at its side, the spectrum line above it while the setting
             spectrumLine is on, the strip below (CL-050-01). The whole span fits the width at
             every width. The divider below sets the waterfall's height by pointer: it stays under
             the pointer while it is dragged, in the size everything keeps during the drag
             (CL-010-16), and at the end of the drag it gives the settings one SaveShack of
             displaySettings.signalHeightPx, a view change without a revision (CL-005-07), one
             value for every StationUI. The height given is the one at full size: the height shown
             at the release divided by the size everything has then, taken as a fraction of its
             full size, rounded to the nearest whole pixel and at least 1. So also in a smaller
             window it shows the divider where the pointer let it go, but for a change of the size
             of everything that the new height itself brings. At the default height and speed it
             shows about two FT8 periods. The waterfall gives this SaveShack and those of CL-054-02
             over the controls' settingsPort (settingsUI); their refusal shows in the result line
             (CL-010-16).
             It shows the rows of the setting waterfallRows: detailed the detailed rows, thin the
             spectrum rows, off none. The BrowserPage asks the shack for the rows of each
             StationUI it shows by spectrum.detail while the setting is detailed, by spectrum.thin
             while it is thin and by spectrum.off while it is off (SocketProtocol), at each change
             of the setting or of the StationUIs it shows, and by spectrum.off for one it shows no
             longer.
             A row is drawn as receive gives it, each level in its own cell, without smoothing,
             older rows moving down at the time scale of CL-054-02. A row receive did not give in
             its time is a grey gap, and only such a row. A thin line without text crosses the
             waterfall at the start of each period. Rows are drawn in the order of their samples.
             Each run of rows with transmitPeriod true is one thin dark red band in the place of
             its time; the ruler of seconds stays true beyond the band; in every theme the
             waterfall keeps its dark ground and the band its dark red.
             A change of the station's band or OperatingMode begins an empty waterfall; a change of
             the dial frequency alone, the band staying, leaves its rows; after a loss of the slice
             audio the rows stay, with one grey gap row for the loss.
             The pointer over the waterfall reads the frequency and the level under it.
             Each free slot of receive's freeSlotStatus is a green bar,
             freeSlotMarks::barHeightPx high, in the ruler directly above the waterfall over its
             range, always; two touching slots show a gap between their bars; the bars carry no
             text; their green stands apart from the Rx and Tx lines and the ruler in every theme;
             what a click on a bar gives, 'CL-050-01' says. Each status redraws them; none, a
             status without slots and the rows off remove them.
             Beside the waterfall the receive level in dB, with 'Audio level low' or 'Audio
             overdriven' while receive gives its levelMark low or high. While receive is not ready
             the waterfall shows 'Receive not ready · <reason in words>'. */
        require 'CL-054-02' { in :>> waterfall = waterfall; }
        require 'CL-050-01' { in :>> waterfall = waterfall; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the waterfall kept at another dial "
                + "frequency on the band";
        }
        @DiffersFromSource {
            what = "WSJT-X keeps its waterfall at a change of the band (CPlotter::setRxBand, "
                + "widgets/plotter.cpp, only stores the band's name); the waterfall begins empty "
                + "at a change of the band or OperatingMode, the rule of 'CL-006-08'.";
        }
        @DiffersFromSource {
            what = "WSJT-X suspends its audio input while it transmits "
                + "(suspendAudioInputStream of widgets/mainwindow.cpp) and draws nothing in its "
                + "waterfall for that time; the waterfall shows each run of rows of a transmit "
                + "period as one thin dark red band in the place of its time, the rule of "
                + "'CL-006-08'.";
        }
        @CoderChoice {
            what = "where a row is lower than a pixel of the screen, as a detailed row can be at "
                + "full size too, a pixel shows one row alone, and a row that falls between two "
                + "pixels is not seen; a grey gap row and the thin line at the start of a period "
                + "always keep a pixel";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-003'> 'The waterfall, its rows and its marks' {
        subject waterfall : WsjtRustUI::Waterfall;
        @CaseLevel { level = 3; }
        enum def RowFlow { enum continuous; enum gap; enum transmitRun; }
        enum def SourceChange { enum same; enum bandOrOperatingMode; enum afterLoss; }
        enum def FreeSlotRanges { enum slots; enum touching; enum 'none'; }
        enum def LevelShown { enum normal; enum low; enum high; enum notReady; }
        in rows : WaterfallRows default WaterfallRows::detailed {
            ref :> waterfall.displaySettings; }
        in rowFlow : RowFlow default RowFlow::continuous {
            ref :> waterfall.receiveWaterfallPort.detailedSpectrumRow;
            ref :> waterfall.receiveWaterfallPort.spectrumRow; }
        in source : SourceChange default SourceChange::same {
            ref :> waterfall.band; ref :> waterfall.operatingMode; }
        in freeSlots : FreeSlotRanges default FreeSlotRanges::slots {
            ref :> waterfall.receiveWaterfallPort.freeSlotStatus; }
        in level : LevelShown default LevelShown::normal {
            ref :> waterfall.receiveWaterfallPort.levelMark;
            ref :> waterfall.receiveWaterfallPort.receiveReady; }
        in spectrumLine : Boolean default false { ref :> waterfall.displaySettings; }
        in dividerDragged : Boolean default false { ref :> waterfall; }
        enum def WindowSize {
            enum wide { doc /* No touch device, 1366x800. */ }
            enum smallest {
                doc /* No touch device, 800x600: the drag leaves the size of everything as it is
                       until the release, and the height given is the one at full size; its run:
                       dividerDragged true. */
            }
        }
        in window : WindowSize default WindowSize::wide { ref :> waterfall; }
        objective { verify 'CL-006-08'; }
    }

    requirement <'CL-054-02'> 'The waterfall\'s colours' {
        subject waterfall : WsjtRustUI::Waterfall;
        doc /* The waterfall MUST colour each level by one fixed mapping of level to colour, as
             WSJT-X's Wide Graph.
             For a row that came while the setting flatten is on, whose noise lies near the level 0
             ('CL-006-03'), the black of the scale is the level 0 minus the setting zeroDb
             (WSJT-X's Zero). For one that came while it is off, black lies at
             displayLevels::referenceDbfs minus zeroDb, in dBFS; a level L is L - 120 dBFS, so
             that black is the level 35 at Zero 0 and 30 at Zero 5. A higher Zero brightens, and a
             row keeps its kind when flatten is switched. The scale spans the setting gainDb
             (WSJT-X's Gain), in dB. No level follows the signal over time, and a new source
             changes none. Below the scale is dark, above it the strongest colour, a gap grey. The
             spectrum line's scale runs from the same black to the level 120. The setting speed,
             in steps of displayLevels::speedStep, sets the time scale.
             Zero, Gain and Speed sit in a corner of the waterfall with their values, as in
             WSJT-X, Flatten and the spectrum line in the ShackUI's settings; each choice at the
             waterfall gives the settings a SaveShack of that one value (displaySettings.zeroDb,
             gainDb or speed), a view change without a revision (CL-005-07), one value for every
             StationUI, and applies once they give it; every row is coloured again at a change of
             Zero or Gain. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Wide Graph (Zero, Gain; "
                + "CPlotter::draw of widgets/plotter.cpp)";
        }
        @DiffersFromSource {
            what = "WSJT-X's Gain multiplies the levels (gain = fac*pow(10.0, "
                + "0.015*m_plotGain)), so a higher Gain brightens; the waterfall's Gain is the "
                + "span of the scale in dB, so a higher Gain gives weaker colours ('CL-054-02').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-006'> 'Levels to colours in the waterfall' {
        subject waterfall : WsjtRustUI::Waterfall;
        @CaseLevel { level = 3; }
        enum def FlattenSetting {
            enum on; enum off;
            enum switchedOff {
                doc /* Switched off after a row has come: rows of both kinds stand on the screen. */
            }
        }
        in zero : Integer default 0 { ref :> waterfall.displaySettings; }
        in gain : Integer default 50 { ref :> waterfall.displaySettings; }
        in speed : Real default 1.0 { ref :> waterfall.displaySettings; }
        in flatten : FlattenSetting default FlattenSetting::on {
            ref :> waterfall.displaySettings; }
        objective { verify 'CL-054-02'; }
    }

    requirement <'CL-050-01'> 'The offsets set from the waterfall and the strip' {
        subject waterfall : WsjtRustUI::Waterfall;
        doc /* The waterfall MUST ask receive for a new Rx offset and transmit for a new Tx offset,
             from the waterfall and from the strip, transmit also for the low end of a free slot,
             from the slot's bar, and give the QSO Free, from the strip alone, by one request each,
             on one frequency scale.
             In the waterfall a click gives receive a SetRxOffset of the frequency under the
             pointer, a Shift-click gives transmit a SetTxOffset of it; any other key held with a
             click, and the other button, give nothing. The Rx line (green) and the Tx line (red)
             run over the waterfall's height without text, each at its offset as its owner gives
             it, with WSJT-X's bracket of its colour at the top over the width the signal takes by
             the OperatingMode. No act of the pointer starts a transmission.
             A click on the bar of a free slot ('CL-006-08'), wherever on the bar, gives transmit
             one SetTxOffset of that slot's loHz (FreeSlot) and nothing else: no SetRxOffset, no
             MoveToFreeSlot. The slot is the one whose bar is under the pointer at the release,
             also when a new freeSlotStatus has redrawn the bars since the press. A click on a bar
             with any key held, Shift too, and the other button give nothing; so does a click in
             the ruler beside the bars, the gap between two touching bars included.
             The click on a bar, a tap too, is an act of the pointer, like the click in the
             waterfall. A bar is no control in the sense of 'CL-010-08' and 'CL-010-16': it has no
             Tab stop and no help; by keyboard the Tx offset is typed in the strip. While Auto is
             off the pointer over a bar has the browser's shape for something that can be clicked
             (the hand); while Auto is on it has not.
             The strip, in one line: Rx with its offset and - and +, Tx with its offset and - and
             +, Free beside it, Tx=Rx (a SetTxOffset of the Rx offset), Rx=Tx (a SetRxOffset of the
             Tx offset).
             Free gives the QSO one MoveToFreeSlot (freeSlotMovePort, 'CL-010-35') and transmit
             nothing. At a NoFreeSlot the result line says 'No free slot to move to: Tx stays. Press
             Free again later or set Tx by hand.'; a move taken shows only in the Tx offset as
             transmit gives it ('CL-073-01').
             An offset is typed in whole Hz, or stepped by rxTxStrip::stepHz with the buttons, the
             wheel or the arrow keys, by rxTxStrip::shiftStepHz with Shift; each step gives one
             request, and a typed offset is given, or dropped at a later act, as CL-073-01 says;
             the fields show the offsets only as their owners give them. A typed offset that is
             not a whole number of Hz is not given; the result line says 'Frequency must be a
             whole number of Hz'.
             While Auto is on (autoOn) the waterfall, the bars of the free slots and the strip give
             nothing ('CL-010-16').
             The waterfall's width carries 0 Hz at its left edge and 3000 Hz at its right; the
             pointer, the two lines and the ruler's ticks use this one scale. An offset beyond the
             scale shows in the strip only, and its line is not drawn; a decoded message beyond
             it shows in the lists alone. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Wide Graph's click and "
                + "Shift-click and its Rx and Tx markers (widgets/plotter.cpp)";
        }
        @DiffersFromSource {
            what = "WSJT-X's Wide Graph also sets the Tx offset by a click of the other button "
                + "and both offsets by a Ctrl-click or a double-click of the other button "
                + "(CPlotter::mouseReleaseEvent, mouseDoubleClickEvent); the waterfall takes "
                + "only the click, the Shift-click and the click on the bar of a free slot, "
                + "which WSJT-X does not have, the rule of 'CL-050-01'.";
        }
        @CoderChoice {
            what = "a click on the bar of a free slot begins with a press on a bar: a press that "
                + "begins anywhere else (in the ruler beside the bars, in the gap between two "
                + "bars, in the waterfall) and is released on a bar gives nothing, and so does a "
                + "press on a bar released where no bar is, in the waterfall too; a press on one "
                + "bar released on another is a click on the bar of the release";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-008'> 'The offsets from the pointer and the strip' {
        subject waterfall : WsjtRustUI::Waterfall;
        @CaseLevel { level = 3; }
        enum def OffsetInput {
            enum click; enum shiftClick; enum otherButtonOrKey; enum typed; enum stepped;
            enum steppedShift; enum txEqualsRx; enum rxEqualsTx; enum notWhole; enum beyondScale;
            enum freePressed { doc /* its runs: autoOn false, and autoOn true */ }
            enum freeWithNoneFree { doc /* Free, which the QSO answers by NoFreeSlot. */ }
            enum steppedWhileTypedWaits {
                doc /* A second Tx offset is typed while the first waits for its answer, and then
                       the Tx offset is stepped: the step gives its request at once, and the
                       second typed offset is never given. */
            }
            enum slotClicked {
                doc /* A click on a bar at its left end, and one at its right end; its runs: autoOn
                       false, and autoOn true. */
            }
            enum touchingSlotsClicked { doc /* Two touching slots, the bar of each clicked. */ }
            enum besideSlotClicked { doc /* A click in the ruler beside a bar. */ }
        }
        in input : OffsetInput default OffsetInput::click {
            ref :> waterfall.receiveWaterfallPort.setRxOffset;
            ref :> waterfall.txOffsetPort.setTxOffset;
            ref :> waterfall.freeSlotMovePort.moveToFreeSlot;
            ref :> waterfall.freeSlotMovePort.noFreeSlot;
            ref :> waterfall.receiveWaterfallPort.freeSlotStatus; }
        in autoOn : Boolean default false { ref :> waterfall.autoOn; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> waterfall.operatingMode; }
        in window : WideOrSmallestWindow default WideOrSmallestWindow::wide {
            doc /* In each a click and a Shift-click give the frequency shown under the pointer,
                   and a click on a bar its slot. */
            ref :> waterfall; }
        objective { verify 'CL-050-01'; }
    }
}
