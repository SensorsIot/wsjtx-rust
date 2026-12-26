package WsjtRustRadioControllerRequirements {
    doc /* The rules of the radio controller, its slice twins and its transmitter twin, and their
           test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;
    private import WsjtRustRadioController::SplitOperation;
    private import WsjtRustRadioController::RadioController;

    requirement <'CL-008-04'> 'The radio link and the shack\'s slices kept' {
        subject radioController : WsjtRustRadioController::RadioController;
        doc /* From when the shack is in service (shackInService) until the shack's end, the radio
             controller MUST keep its radio link to the shack's radio, make it anew by itself
             after every loss with a growing wait and without end, poll the radio, and keep the
             shack's slices open at the slice count, each attached to the station of its letter
             (linkTimes, life, sliceTwins).
             The radio link is the control link to the radio (cat) and the audio of each slice
             and of the transmitter (receiveAudio, transmitAudio). How each is carried stands on
             its connection (CatLink, SliceAudioLink, TransmitterAudioLink).
             When the shack comes into service, and at each change of the radio settings
             ('CL-005-02') taken after that, the radio controller searches for the radio
             (CL-044-15) and then makes one attempt at once, with the row of failures begun
             anew. While no radio is named and the search found none (noRadio) it makes no
             attempt (idle). Before the search of a change it is closing, as said below; a
             change taken meanwhile begins no second closing, since the search takes the
             settings of its moment. The radio controller's own naming of the radio it found is
             no such change.
             An attempt ends within linkTimes::connectMaxMs, the time of a search not counted;
             the link is there when the radio has reported a dial frequency (CL-008-05).
             An attempt on a radio through CAT that follows a search asks at the serial port and
             the serial rate at which that search found the radio, and makes no search; where it
             found none, the attempt asks only at the kept place (catPlace), at its port as
             CL-044-15 finds it among the serial ports read for the attempt (CL-044-22), and fails
             at once where there is no kept place or no port for it. Every other attempt on it
             asks first at the kept place, at its port so found. Where there is none, and where
             the radio does not answer there, the attempt makes the search of CL-044-15, once,
             which does not ask that port at that rate again.
             After a failed attempt and after a link that went missing the radio controller is
             waiting: the next attempt follows linkTimes::firstRetrySeconds after the first
             failure in a row, and after each further one twice the wait before, up to
             linkTimes::maxRetrySeconds. The wait starts when the failure is found; a wait that
             has long passed gives one attempt. One attempt is in work at a time. The row of
             failures starts anew when a link is there, and not before. A Tune check while the
             radio controller is waiting makes the attempt at once (CL-009-11).
             A radio link that goes missing, the control link or an audio, is by itself no cause
             of an emergency halt and halts nothing; a release not confirmed before its close is
             one (CL-008-09). Each slice twin keeps its sliceLive as it was, a slice twin without
             its audio gives none (audioReady false), the transmitter twin refuses the
             transmitter (radioNotReady, CL-009-09), at a missing slice audio of a radio through
             CAT to new requests only, and every twin keeps its desired values and
             sets them when the link is back (CL-044-10). An error of the link that trying again
             cannot cure is a fault (linkError, CL-009-09).
             The close of a link is asked for when the exchange in work has ended, whether or not
             Hamlib's call has returned; the release and the setting back of a shifted dial
             before it (CL-008-09) count into its time. A close that has ended has closed the
             link, whatever Hamlib returned. Besides its own wait only a close in work holds the
             next attempt up, and at most linkTimes::connectMaxMs from when it was asked for. A
             link whose close has not ended by then is a missing link like any other: the
             attempts go on with their growing waits, one that cannot open the radio because an
             earlier call has not returned fails like any other, and neither a fault nor a halt
             begins. From then sliceLive is false at every slice twin and no slice audio is given
             (audioReady false, CL-008-08), so that each station's QSO in progress ends as at a
             slice gone ('CL-005-09') and Auto stays as it was: on a FlexRadio until a new link is
             there, with which the slices are live again; on a radio through CAT until the slice
             is live again as 'CL-005-15' says, not already when the new link is there.
             linkClosed is true exactly while no link is open: before the first attempt, and from
             the end of a close, also that of a link that went missing and of an attempt that
             failed, until the next attempt. While a close has not ended it is false.
             While the link is there the radio controller reads once in each linkTimes::pollMs
             the dial frequency and the RadioMode of each slice and whether the radio transmits;
             every other value its twins keep once in each period (CL-044-10); each of them where
             the radio can be asked for it (CL-008-06); while the radio may be keyed nothing but
             the meters ('CL-008-17'). What follows a reading that fails stands in CL-008-06.
             Nothing else waits for these readings. What the radio controller sends to the radio by
             itself are these readings, the settings back of CL-044-10 and the releases of
             CL-008-09.
             The shack's slices are the slices attached to its stations, and no other: a slice
             SmartSDR or another client holds is never attached, changed or closed (CL-013-04).
             The radio controller keeps as many of them open as the slice count (sliceCount of
             the settings), at most slicesOffered: while fewer are open it opens one more, while
             more are open it closes the one with the highest letter. The radio gives each new
             slice its letter, which no client chooses; the slice is attached to the station of
             that letter, whose slice twin has it (attached). A new slice whose letter no
             station of the shack has is closed again. A slice the radio does not open, and one
             closed again so, leaves the count unreached until the radio reports a slice closed or
             a new link is there; then the radio controller opens again. On a radio through CAT
             the one slice, A, is the shack's while the link is there, and nothing is opened or
             closed.
             A slice of the shack that the radio has lost and the radio controller did not
             close is lost from outside (closed in SmartSDR, a restart of the radio): its slice
             twin has none attached, and slicesLost holds its letter until the operator has
             answered in the ShackUI whether to open a new slice (SliceLostAnswer); before his
             answer the radio controller opens none in its place. Yes opens one new slice; no
             asks the settings to lower the slice count by one (SaveShack of sliceCount, a part's
             own request, 'CL-005-07').
             A link that goes missing loses no slice by itself: when it is back, the shack's
             slices the radio still has are attached again by their letters (CL-013-02).
             At a change of the radio settings and at the shack's end (ShackEnds) the radio
             controller is closing: the transmitter twin releases the radio as CL-008-09 says
             and sets a shifted dial back ('CL-008-13'), the shack's slices are closed, then the
             link (linkClosed). At the shack's end no attempt follows; the shack waits for the
             close within its own bound and ends then whatever the radio does ('CL-005-09').
             The radio controller gives the transmitter twin the link's condition and the wait to
             the next attempt (retryAfterMs) at once with every change, for the ShackUI
             (CL-009-09). */
        require 'CL-008-05' { in :>> radioController = radioController; }
        require 'CL-008-09' { in :>> transmitterTwin = radioController.transmitterTwin; }
        require 'CL-044-15' { in :>> radioController = radioController; }
        require 'CL-008-17' { in :>> transmitterTwin = radioController.transmitterTwin; }
        @CoderChoice {
            what = "an attempt on a radio through CAT after a search that found none asks only "
                + "at the kept place, and fails at once without one";
        }
        @DiffersFromSource {
            what = "WSJT-X halts its transmission and its Enable Tx at a failure of its rig, "
                + "tries once more and then waits for the operator in an error box "
                + "(MainWindow::handle_transceiver_failure, MainWindow::rigFailure); the "
                + "radio controller makes the radio link anew by itself without end, and a link "
                + "that goes missing halts nothing by itself ('CL-008-04').";
        }
        @DiffersFromSource {
            what = "In WSJT-X the operator opens each slice in SmartSDR, and each WSJT-X works "
                + "one; the radio controller opens and closes the shack's slices at the slice "
                + "count and opens none again that was closed outside before the operator says "
                + "so ('CL-008-04').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-009-003'> 'The radio link and the shack\'s slices kept by themselves' {
        subject radioController : WsjtRustRadioController::RadioController;
        @CaseLevel { level = 1; }
        enum def LinkEvent {
            enum noEvent; enum attemptFails; enum linkMissing; enum linkError;
            enum shackEnds;
            enum closeDoesNotEnd {
                doc /* The link goes missing and its close does not end: after connectMaxMs the
                       attempts go on with their growing waits and fail while Hamlib's call has not
                       returned, sliceLive is false, the slice twin gives no audio (audioReady
                       false), also with the AudioEndpoint open, and no fault begins; once the call
                       has returned an attempt makes the link, and the slice is live again; its
                       run: radioKind cat. */
            }
            enum closeReturnsError {
                doc /* The link goes missing, its close ends and Hamlib returns an error from it:
                       the link is closed, no fault begins, and the next attempt follows; its run:
                       radioKind cat. */
            }
            enum shackEndsDuringClose {
                doc /* The link goes missing while the radio may be keyed, and the shack ends
                       before the link's close has ended: linkClosed is true only after the release
                       and the close; its run: radioKind cat. */
            }
        }
        enum def EventMoment { enum linked; enum connecting; enum waiting; }
        enum def SliceEvent {
            enum noSliceEvent; enum countRaised; enum countLowered; enum lostAnsweredYes;
            enum lostAnsweredNo; enum letterWithoutStation; enum noSliceFree;
        }
        enum def SearchOutcome {
            enum namedFound; enum noneNamedFound; enum otherFound; enum namedNotFound;
            enum noneNamedNoneFound {
                doc /* noRadio is true and no attempt is made; the operator then names the radio,
                       and a search and one attempt at once follow. */
            }
            enum namedFoundAtLowerRate {
                doc /* The radio named answers only at a serial rate below the highest its model
                       allows; its run: radioKind cat. */
            }
            enum namedAnswersLater {
                doc /* The radio named answers nowhere in the first search and answers later: a
                       later attempt finds it, and the link is there; its run: radioKind cat. */
            }
            enum namedOnOtherPort {
                doc /* The link goes missing and the radio named answers on another serial port
                       only: the next attempt finds it there; its run: radioKind cat, linkEvent
                       linkMissing. */
            }
            enum namedWithoutReceiveRange {
                doc /* The radio named is found and names no receive range: dialRange is absent;
                       its run: radioKind cat. */
            }
        }
        enum def SearchAt {
            enum shackInService;
            enum radioSettingsChanged {
                doc /* The radio settings change while the link is there: the slices and the link
                       are closed, then the search and one attempt at once follow, the row of
                       failures anew. */
            }
            enum changedDuringSearch {
                doc /* The radio settings change while the search at the start is in work: its
                       exchange in work ends and counts for nothing, and the search of the new
                       settings follows. */
            }
            enum sameRadioNamedAgain {
                doc /* While the link is there the radio is named with the value it has: the link
                       stays, and no search follows. */
            }
        }
        in linkEvent : LinkEvent default LinkEvent::noEvent {
            ref :> radioController.life; ref :> radioController.retryAfterMs;
            ref :> radioController.linkClosed; ref :> radioController.sliceTwins.sliceLive;
            ref :> radioController.sliceTwins.sliceAudioPort.audioReady; }
        in moment : EventMoment default EventMoment::linked { ref :> radioController.life; }
        in checkWhileWaiting : Boolean default false {
            ref :> radioController.transmitterTwin.transmitterSlicePort.requestTransmitter; }
        assert constraint checkNeedsWaiting {
            not checkWhileWaiting or moment == EventMoment::waiting }
        in radioKind : WsjtRustSettings::RadioKind default WsjtRustSettings::RadioKind::flexRadio {
            ref :> radioController.settingsPort.radio; }
        in sliceEvent : SliceEvent default SliceEvent::noSliceEvent {
            ref :> radioController.settingsPort.sliceCount;
            ref :> radioController.sliceTwins.attached;
            ref :> radioController.slicesLost;
            ref :> radioController.radioControllerPort.sliceLostAnswer;
            ref :> radioController.settingsPort.saveShack; }
        in otherClientSlice : Boolean default false {
            ref :> radioController.sliceTwins.attached; }
        assert constraint slicesOfAFlexRadio {
            radioKind == WsjtRustSettings::RadioKind::flexRadio
                or (sliceEvent == SliceEvent::noSliceEvent and not otherClientSlice) }
        in searchOutcome : SearchOutcome default SearchOutcome::namedFound {
            ref :> radioController.radioFound; ref :> radioController.radioDiffers;
            ref :> radioController.noRadio; ref :> radioController.slicesOffered;
            ref :> radioController.dialRange; ref :> radioController.settingsPort.saveShack; }
        in searchAt : SearchAt default SearchAt::shackInService {
            ref :> radioController.shackInService; ref :> radioController.settingsPort.radio; }
        enum def KeptPlace {
            enum noneKept {
                doc /* catPlace is absent: the search asks in its order, and a radio through CAT
                       found is kept (SaveShack of catPlace). */
            }
            enum answersAtKeptPlace {
                doc /* catPlace names a port and a serial rate below the highest of the model, and
                       the radio answers there: the search opens that port at that rate only, and
                       no SaveShack of catPlace follows; its run: radioKind cat. */
            }
            enum keptPortRenamed {
                doc /* The port at catPlace's container has another COMn name now, and a port of
                       another device has the kept name: the port at the container is asked
                       first, and catPlace is kept with its new name; its run: radioKind cat. */
            }
            enum twoPortsAtPlace {
                doc /* Two ports share catPlace's container: the one named serialPort is asked
                       first; its run: radioKind cat. */
            }
            enum keptByNameOnly {
                doc /* catPlace has neither container nor USB parent: the port named serialPort is
                       asked first; its run: radioKind cat. */
            }
            enum noAnswerAtKeptPlace {
                doc /* The radio answers on another port only: the kept port at the kept rate is
                       asked first, then the ports in their order without that port at that
                       rate; catPlace is kept with the new port, and the attempt that follows asks
                       there; its run: radioKind cat. */
            }
            enum afterSearchFoundNone {
                doc /* The search finds no radio, and the radio is switched on before the attempt
                       that follows: the attempt asks at the kept place only, makes no search, and
                       the link is there; its run: radioKind cat, searchOutcome namedNotFound. */
            }
            enum noneKeptAfterSearchFoundNone {
                doc /* catPlace is absent and the search finds no radio: the attempt that follows
                       asks nowhere, makes no search and fails at once, and the next attempt
                       follows firstRetrySeconds after; its run: radioKind cat, searchOutcome
                       namedNotFound. */
            }
            enum attemptAtKeptPlace {
                doc /* The link goes missing and the radio answers at the kept place: the next
                       attempt reads the serial ports, asks there and makes no search; its run:
                       radioKind cat, linkEvent linkMissing. */
            }
        }
        in keptPlace : KeptPlace default KeptPlace::noneKept {
            ref :> radioController.settingsPort.catPlace;
            ref :> radioController.settingsPort.saveShack; }
        objective { verify 'CL-008-04'; verify 'CL-044-15'; }
    }

    requirement <'CL-044-15'> 'The radio found' {
        subject radioController : WsjtRustRadioController::RadioController;
        doc /* When the shack comes into service, after each change of the radio settings taken
             ('CL-005-02'), and in each attempt on a radio through CAT that CL-008-04 sends to
             search, the radio controller MUST find where the radio is and which radio is there,
             name the radio found in the settings while they name none, and give the ShackUI
             whether it differs from the one named and how many slices the radio offers
             (radioFound, radioDiffers, noRadio, slicesOffered).
             The search opens no slice, keys nothing and makes no radio link.
             The search an attempt makes asks only for the radio the settings name, on the serial
             ports; one that does not find it never counts as the last search, and what an
             earlier one found stays.
             A FlexRadio is found as the first step of a session finds it (CL-013-02), with the
             model its announcement or its info gives. A radio through CAT is found when it
             answers the cat connection as the model the settings name: Hamlib opens the serial
             port with that model, and the radio then reports a dial frequency. While none is
             named, no radio through CAT is found.
             On each serial port the search asks at those of the serial rates 115200, 57600,
             38400, 19200, 9600, 4800, 2400 and 1200 that lie within the range Hamlib gives the
             model, from the highest down, until the radio answers; the radio link uses the port
             and the rate at which it answered. Every other serial setting is Hamlib's for the
             model.
             The search asks first at the kept place the settings give (catPlace): at its port at
             its serialRate. Its port is the serial port read (CL-044-22) at its place by the
             comparison of 'CL-044-07': the container of both present and equal, or the USB
             parent of both present, equal without regard to case, and naming no root hub; of
             several ports there the one named serialPort; with none there the port named
             serialPort. Where there is no such port, and where the radio does not answer there,
             the search goes on as above and does not ask that port at that rate again.
             When the radio answers at a port and a rate whose CatPlace, the port's container,
             USB parent and name with the rate, differs from catPlace in any value or catPlace is
             absent, the radio controller asks the settings to keep it (SaveShack of catPlace, a
             part's own request, 'CL-005-07'), also where it answers in an attempt
             ('CL-008-04'). The settings forget it when another radio is named ('CL-005-02').
             radioFound is the radio the last search found, absent while it found none. Then:
             - none named and one found: the radio controller asks the settings to name it
             (SaveShack of radio, a part's own request, 'CL-005-07');
             - one named and another found: radioDiffers is true, the ShackUI warns, and the
             setting stays;
             - none named and none found: noRadio is true, no attempt is made (CL-008-04), and
             the ShackUI asks the operator to choose the radio from the list ('CL-010-32'); his
             choice is a change of the radio settings, so the link follows by itself;
             - one named and none found: the radio link is missing (CL-008-04).
             slicesOffered is what the radio found offers, else the radio named, else 1, at most
             six counted (RadioChoice::slicesOffered): the radio connected is the single source of
             the slices it offers. The shack has as many stations.
             It gives every rig the Hamlib it links registers, with its manufacturer, model name
             and whether its port type is serial, in the order Hamlib registers them
             (hamlibRigs).
             The abilities of a radio through CAT are those Hamlib has for the model of the radio
             found (abilities); dataRadioMode is one of them only where both the modes of its
             ranges and its filters name the USB data mode, so that no radio is set to a RadioMode
             it refuses. Its ranges are those of both of Hamlib's lists for the model, each range
             once.
             dialRange runs from the lowest to the highest end of the receive ranges the radio
             found last names; it is absent until one is found in the shack's run and for a
             radio that names none, and while it is absent no working frequency is outsideRadio
             for it ('CL-008-11'). A radio that names no transmit range gives no txRanges, and no
             working frequency is refused for it. */
        @DiffersFromSource {
            what = "WSJT-X opens the rig the operator chose, on the port, at the rate and with "
                + "the other serial settings he chose (Configuration.ui), and finds no radio by "
                + "itself; the radio controller finds the radio with its port and its rate, takes "
                + "every other serial setting from Hamlib, names the radio while none is named, "
                + "and warns when the one found is another ('CL-044-15').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-008-05'> 'Only what the radio answered' {
        subject radioController : WsjtRustRadioController::RadioController;
        doc /* While the shack runs, each twin of the radio controller MUST report of the radio only
             what the radio itself has reported, and keep it apart from the desired value.
             A reported value is set by the radio's report of that value and by nothing else: a
             desired value, a setting asked for and the radio's acknowledgement of a setting set
             none. The report of one value leaves the others as they are.
             A new link starts with the dial frequency the radio reported as its first reported
             value and every other one absent. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-006'> 'Values only from the radio\'s answers' {
        subject radioController : WsjtRustRadioController::RadioController;
        @CaseLevel { level = 1; }
        enum def ReportEvent { enum reported; enum settingBegun; }
        in reportEvent : ReportEvent default ReportEvent::reported {
            ref :> radioController.sliceTwins.actualDialFrequency;
            ref :> radioController.transmitterTwin.transmitting; }
        objective { verify 'CL-008-05'; }
    }

    requirement <'CL-044-09'> 'A value changed only where it differs, confirmed by its readback' {
        subject radioController : WsjtRustRadioController::RadioController;
        doc /* When a twin of the radio controller sets a value of the radio, to set back a
             difference or to take a new desired value (CL-044-10), it MUST read the value
             first, set it only where it differs from the desired one, and count it set only
             when the radio reports the desired value or, for a value that cannot be read, takes
             the setting.
             Each setting takes these steps, in this order; the first that ends it decides, and
             the order counts:
             1. The value is read. A reading the radio refuses ends the setting with rejected.
             2. A value that is the desired one is not set; the reading confirms it.
             3. While the radio transmits, by the transmitter twin's key or not, nothing is set:
             the setting waits until the radio is confirmed released (CL-008-09).
             4. The value is set. A refusal of the radio ends the setting with rejected.
             5. The value is read again. A reading that shows another value than the desired one is
             made again after keyingLimits::switchSettleMs, until keyingLimits::switchMaxMs has
             passed since the value was set; only then it ends the setting with readbackMismatch.
             A refused reading ends it with indeterminate.
             A reading of step 1, of step 5 or at the end (below) that gets no answer, or one not
             understood, ends the setting with indeterminate; but on a radio through CAT, except in
             the shift before a key ('CL-008-13'), it is made again as CL-008-06 says, and only the
             one that ends the link ends the setting so.
             For a value whose reading is unavailable (CL-008-06) steps 1, 2 and 5 fall away: the
             radio's taking the setting confirms it. It is set in the first poll of each new link,
             at each new desired value and at a Tune check (CL-009-11), and at no other time; when
             the second VFO is set, and how a shifted dial is set back in closing, stands in
             'CL-008-13'.
             Every two neighbouring steps can both apply, and the first decides: a radio whose
             value is the desired one and that refuses its reading ends the setting with
             rejected, and nothing is set.
             Within one setting nothing is set a second time, but a RadioMode whose width the radio
             did not take (below); a value the radio changes later is set back by the next setting
             (CL-044-10).
             A slice twin sets the RadioMode with its data and then the dial frequency, each by
             these steps. When one of them was set, both are read once more at the end and must
             be the desired ones, each made again as in step 5, else the setting ends with
             readbackMismatch; one of these readings the radio refuses ends it with rejected. When
             none was set, the readings are the confirmation.
             On a radio through CAT every RadioMode set, that of a slice in step 4 and that of
             its second VFO in a split operation ('CL-008-13'), goes with the passband width
             radioModeLimits::radioPassbandHz in the same exchange (passbandSet). Where that
             exchange ends rejected or unavailable (CL-008-06), the same setting sets the RadioMode
             once more without a width, so that the radio keeps the width it has (Hamlib's
             RIG_PASSBAND_NOCHANGE), and that second exchange alone decides how the setting goes
             on and ends, as without a width; a width the radio refuses or cannot set is no fault.
             Nothing is kept of it: the next setting tries with the width again. The width is
             not read and is no kept value (CL-044-10): it goes only with a RadioMode set, so a
             RadioMode that is the desired one is not set (step 2) and the radio's width stays as
             it is. A FlexRadio's RadioMode goes without a width.
             The output power is read and set as 'CL-008-17' gives it. Keying the transmitter is
             no setting of a value (CL-008-09). */
        require 'CL-008-05' { in :>> radioController = radioController; }
        @DiffersFromSource {
            what = "WSJT-X sets the mode with RIG_PASSBAND_NOCHANGE (HamlibTransceiver::do_mode "
                + "and do_tx_frequency), so the radio keeps its own filter; the twins give it "
                + "radioPassbandHz with every RadioMode set ('CL-044-09').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-044-012'> 'A value changed only where it differs, by its readback' {
        subject radioController : WsjtRustRadioController::RadioController;
        in ref link : WsjtRustRadioController::CatLink;
        @CaseLevel { level = 1; }
        enum def ChangedValue {
            enum dialFrequency; enum outputPower;
            enum radioMode {
                doc /* The slice's RadioMode on a radio through CAT: it goes with
                       radioModeLimits::radioPassbandHz, 3000 Hz, in one exchange. */
            }
            enum secondVFORadioMode {
                doc /* The split is rig: the second VFO's RadioMode set before a key, with the
                       width as the slice's. */
            }
        }
        enum def WidthEnd {
            enum taken;
            enum refused {
                doc /* The radio refuses the RadioMode with the width: the same setting sets it
                       once more without a width, the radio takes that, and no fault begins; the
                       next setting tries with the width again; its run: changedValue radioMode. */
            }
            enum unavailable {
                doc /* Hamlib cannot set the width on this radio: as refused; its run: changedValue
                       radioMode. */
            }
            enum bothRefused {
                doc /* The setting without a width is refused too: the setting ends rejected, and
                       valueNotSetBack begins; its run: changedValue radioMode. */
            }
            enum refusedOnSecondVFO {
                doc /* As refused, for the second VFO: the shift is confirmed and the key goes out;
                       its run: changedValue secondVFORadioMode. */
            }
            enum bothRefusedOnSecondVFO {
                doc /* As bothRefused, for the second VFO: the shift is not confirmed and no key
                       command goes; its run: changedValue secondVFORadioMode. */
            }
            enum modeIsDesired {
                doc /* The RadioMode read is the desired one: nothing is set, no width goes, and
                       the radio's width stays; its run: changedValue radioMode, differs false. */
            }
        }
        enum def Readback {
            enum showsDesired;
            enum showsDesiredLater {
                doc /* The first readback still shows the old value and the second the desired one:
                       the setting is confirmed. */
            }
            enum unavailable {
                doc /* The value can be set and not read: it is set in the first poll of the link
                       and at the new desired value, each time confirmed by being taken, and at no
                       other time; its run: changedValue outputPower. */
            }
            enum unansweredOnce {
                doc /* The first readback gets no answer: it is made again, the value is set once,
                       and the setting is confirmed on the same link. */
            }
            enum unansweredThreeTimes {
                doc /* The readback gets no answer three times in a row (CatLink::failedReadings):
                       the value is set once, the link goes missing, and no fault begins. */
            }
        }
        in differs : Boolean default true {
            ref :> radioController.sliceTwins.actualDialFrequency;
            ref :> radioController.sliceTwins.actualRadioMode;
            ref :> radioController.transmitterTwin.actualPowerPct; }
        in changedValue : ChangedValue default ChangedValue::dialFrequency {
            ref :> radioController.sliceTwins.desiredDialFrequency;
            ref :> radioController.sliceTwins.desiredRadioMode;
            ref :> radioController.sliceTwins.split;
            ref :> radioController.transmitterTwin.txPowers;
            ref :> radioController.catPort.slices.radioModeSet; }
        in widthEnd : WidthEnd default WidthEnd::taken {
            ref :> radioController.catPort.slices.passbandSet;
            ref :> radioController.radioModeLimits;
            ref :> radioController.sliceTwins.valueNotSetBack;
            ref :> radioController.transmitterTwin.transmitterSlicePort.approved; }
        in readback : Readback default Readback::showsDesired {
            ref :> radioController.sliceTwins.actualDialFrequency;
            ref :> radioController.transmitterTwin.actualPowerPct;
            ref :> link.failedReadings; ref :> radioController.life; }
        objective { verify 'CL-044-09'; }
    }

    requirement <'CL-044-10'> 'The values the twins keep on the radio' {
        subject radioController : WsjtRustRadioController::RadioController;
        doc /* While the link is there, the twins of the radio controller MUST keep each value
             they keep at its desired value on the radio, read it in the polls, and set back
             every difference at once; the desired value is the only source (RadioValue).
             A slice twin keeps of its slice: the RadioMode with its data that FT8 and FT4 need
             (desiredRadioMode), the dial frequency (desiredDialFrequency, CL-008-11), and split
             on while split is rig and off otherwise. The transmitter twin keeps VOX off and the
             output power of the band of the slice the transmitter belongs to ('CL-044-12').
             The passband width is not kept: it goes only with a RadioMode set (CL-044-09).
             A value without a desired one is not kept. A value the radio cannot set, by its
             abilities over its link (abilities) or because its setting is unavailable on this
             link (CL-008-06), is not kept either, and is no fault, where it is the RadioMode,
             VOX, the output power, split off or, on a FlexRadio, split on; a setting that the
             radio cannot make so counts as rejected where it is the dial frequency or, on a
             radio through CAT, split on. The radio's value is never taken as a desired value. A
             control of the radio no twin keeps is not read, and nothing reacts to it.
             The dial frequency and the RadioMode are read in every poll (CL-008-04).
             Every other kept value is read once in each period of the OperatingMode of the
             slice's station, for the transmitter twin of the station whose slice the transmitter
             belongs to, or, while it belongs to none, of the station with the lowest letter whose
             slice is attached: in the first poll with
             the radio confirmed released once a period has passed since its last reading.
             A reported value that differs from its desired one begins a setting back at once
             (CL-044-09): a value changed at the radio, by the operator at the radio or by another
             program, is set back after its next reading, the dial frequency too ('CL-008-11').
             One setting back runs at a time, the
             values in the order of RadioValue; a difference found during it is set back by the
             next.
             The first poll of a new link reads every kept value and sets back what
             differs. A radio the cat connection finds on another port is kept at the same
             desired values.
             A new desired value counts at once and is set as a setting back. While the link is
             missing a twin keeps its desired values and sets them when the link is back.
             A setting back that the radio refuses or reports with another value (rejected or
             readbackMismatch, CL-044-09) is a difference the twin cannot set back: the fault
             valueNotSetBack (CL-009-09), with no setting back while it lasts but that of a Tune
             check (CL-009-11); the desired values may change meanwhile, and the check sets back
             against those of its moment. A setting back that ends because the link goes missing
             or is closed is no fault: the first poll of the next link sets back what differs.
             Nothing is read or set while the radio may be keyed (CL-008-09); a difference that
             arose then is found after the release and set back. A key due while a setting back
             runs waits for its readbacks; the radio stays ready meanwhile. */
        require 'CL-044-09' { in :>> radioController = radioController; }
        require 'CL-008-05' { in :>> radioController = radioController; }
        require 'CL-008-04' { in :>> radioController = radioController; }
        require 'CL-008-09' { in :>> transmitterTwin = radioController.transmitterTwin; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: HamlibTransceiver::do_frequency and "
                + "do_tx_frequency raise an error for a dial frequency and for split on that the "
                + "radio cannot set, and ignore a missing function only when split is switched "
                + "off";
        }
        @DiffersFromSource {
            what = "WSJT-X takes what the rig reports and sets nothing back; its Mode is None at "
                + "the first start (DataMode of Configuration.cpp), and it sets no VOX. "
                + "The twins keep the dial frequency, the RadioMode, split, VOX and the output "
                + "power at their desired values and set back every change made at the radio "
                + "('CL-044-10').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-009'> 'The kept values' {
        subject radioController : WsjtRustRadioController::RadioController;
        @CaseLevel { level = 1; }
        enum def KeepTrigger {
            enum newDesired;
            enum differenceRead {
                doc /* A kept value other than the dial frequency is changed at the radio, as the
                       RadioMode, and is set back. */
            }
            enum dialDifferenceRead {
                doc /* The dial is turned at the radio: the poll reads it, and it is set back to
                       desiredDialFrequency like every other kept value. */
            }
            enum newLink;
        }
        enum def SettingBack {
            enum confirmed; enum notSetBack; enum linkMissing;
            enum cannotBeSet {
                doc /* Hamlib has no way to set the radio's VOX: it is not kept on this link, and no
                       fault begins. */
            }
            enum dialCannotBeSet {
                doc /* Hamlib has no way to set the radio's dial frequency: the setting counts as
                       rejected, and valueNotSetBack begins. */
            }
            enum splitOnCannotBeSet {
                doc /* The radio is one through CAT, the split is rig, and Hamlib has no way to set
                       split on: the setting counts as rejected, and valueNotSetBack begins. */
            }
        }
        in bandChosen : Boolean default true {
            ref :> radioController.sliceTwins.desiredDialFrequency; }
        in trigger : KeepTrigger default KeepTrigger::newDesired {
            ref :> radioController.sliceTwins.desiredDialFrequency;
            ref :> radioController.sliceTwins.actualRadioMode;
            ref :> radioController.sliceTwins.actualDialFrequency;
            ref :> radioController.life; }
        in keyDuring : Boolean default false {
            ref :> radioController.transmitterTwin.life; }
        in settingBack : SettingBack default SettingBack::confirmed {
            ref :> radioController.sliceTwins.valueNotSetBack;
            ref :> radioController.sliceTwins.split;
            ref :> radioController.radioHaltPort.haltCauseSeen; }
        objective { verify 'CL-044-10'; }
    }

    requirement <'CL-008-09'> 'Keying and releasing the transmitter' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST key the radio when it approves a request for the
             transmitter, release it when the station gives the transmitter back, when it takes
             its approval back, at a halt and before the link is closed, confirm each by the
             radio's own report or, on a radio that cannot be asked whether it transmits and
             before a link is closed, by its taking the command, release every key it did not
             make, and keep every reading and setting but that of the meters from a radio that
             may be keyed (keyingLimits, life).
             A key follows an approval (CL-009-17) after at most the reading or setting in work,
             after the readbacks of a setting back that runs (CL-044-10), and after the shift of
             a split operation is set and confirmed ('CL-008-13'), whose failure is that key
             failing: no key command goes then. On a radio through CAT neither a key command nor
             the shift before it goes out until the first poll of the link has ended (CL-008-06):
             a key approved before, for a message, a Tune tone or a level finding, waits for that
             end.
             A key and a release each take two steps, in this order, and the order counts: the
             command, which the radio must take; then, keyingLimits::switchSettleMs after it, the
             reading whether the radio transmits, which confirms the key or the release when the
             radio reports what was asked. While it reports the other state the reading is made
             again after the same wait, until keyingLimits::switchMaxMs has passed since the
             command was begun; only then the key or the release fails with readbackMismatch. A
             command the radio refuses fails with rejected; with no answer or a refused reading
             the key or the release ends with indeterminate. A command that failed is not followed
             by a reading. Where the reading is unavailable (CL-008-06) there is no second step:
             the command taken confirms, and transmitting stays absent (CL-008-05).
             On a radio whose PTT Hamlib offers for the microphone and for the data input, the key
             is the one of the data input, since the slice twin keeps the radio there
             (desiredRadioMode).
             A key or a release not confirmed is the fault keyNotConfirmed (CL-009-09), before the
             close of a link and in closing as said below: the twin takes its approval back
             (TransmitterRefused with radioNotReady) and releases. One that fails with rejected or
             readbackMismatch leaves the link there; one that fails otherwise is a link that goes
             missing (CL-008-04).
             While the link is there and a radio that can be keyed over it (abilities) transmits
             without the twin's key, or a release is not confirmed, the twin asks the radio to
             release, one release at a time, the next when the last has ended. It never keys for
             it. This holds from the first reading of each link: such a radio found transmitting
             is released. Where such a radio cannot be asked, each new link begins with one
             release in place of the first reading, sent like any other; it confirms the radio
             released. Where such a radio is not confirmed released since an earlier link was
             closed with its release not taken, and the first reading of whether it transmits
             fails and leaves the link there (CL-008-06), one release goes out as the next
             exchange, before any further reading, sent, confirmed and judged like any other; once
             it is confirmed the first poll goes on at its time.
             A radio that cannot be keyed over its link (abilities) is sent no key and no
             release, also at a halt and while it reports that it transmits: an operator who keys
             it by hand causes no fault and no halt. It counts as released while it does not
             report that it transmits.
             The radio may be keyed from the moment a key command goes out until a release is
             confirmed. Meanwhile the next command to the radio is a release or a reading of the
             meters ('CL-008-17'). Once a link has been closed or the next attempt begins,
             transmitterKeyed is false at every slice twin: the first reading or release of the
             next link finds out whether the radio transmits.
             A release goes out as the next exchange, as soon as the exchange in work has ended
             and Hamlib's call has returned (CL-008-06), at a ReleaseTransmitter, a halt, a
             closing and a link that goes missing alike. A key whose command has not gone out when
             its approval ends is dropped: nothing is keyed, and a shift made for it is set back
             ('CL-008-13'). A key being confirmed then ends at once: no further reading of it
             follows, and whatever its exchange gave, it does not itself count as not confirmed. A
             ReleaseTransmitter of a station that does not hold the approval changes nothing for
             the station that does. A release while the radio is confirmed released and nothing
             was keyed since sends nothing.
             A halt of the transmitter is HaltTransmitter or a cause a twin sees (CL-009-09,
             'CL-044-14'). At a halt the twin takes every approval back and ends a Tune check that
             runs (TransmitterRefused with radioNotReady, at an SWR fault with swrFaultLasts), and
             releases the radio at once, whether or not it may be keyed. From then on it refuses
             each request of a station with radioNotReady until a ReleaseTransmitter of that
             station with atHalt true has come, which the station's own halt always gives
             ('CL-009-16'), so that a request under way when the halt comes keys nothing; one with
             atHalt false releases as ever and ends no refusal. A station started anew is not held
             back.
             While the radio controller is closing (CL-008-04) no key command goes out. The
             exchange in work when the closing begins, whatever it belongs to, runs to its own
             bounds (CL-008-06); its outcome counts for nothing, and no further step of its key,
             release, reading, setting, attempt or search follows.
             Before a link is closed, in closing and when it goes missing alike, the twin sends
             one release to a radio that may be keyed, and to one not confirmed released since it
             reported on this link that it transmits, or since an earlier link was closed with its
             release not taken. It goes out within keyingLimits::closingReleaseMaxMs, and no
             reading follows it. It is the release that waits, where one does: no two go out; a
             release in work when the closing begins is not this one.
             Where the radio has not taken this release when the close has ended, or has lasted
             linkTimes::connectMaxMs (CL-008-04), because it refused it or did not answer it, or
             because the release could not go out (the serial port has failed, or Hamlib's call
             has not returned), it is a release not confirmed: keyNotConfirmed begins, unless it
             lasts already. One the radio has taken begins no fault. This holds when a link goes
             missing and at a change of the radio settings; at the shack's end no fault begins.
             The halt this fault makes (CL-009-09) sends no further release.
             In closing nothing else that fails begins a fault: no key, no reading, no setting and
             no release that was in work when the closing began.
             In closing a dial still shifted is set back after the release the radio has taken
             ('CL-008-13'), within a further closingReleaseMaxMs; at a link that goes missing it
             is not. The close of the slices and of the link follows whatever the outcomes. A
             radio still keyed then stays keyed until the next link releases it or the radio's own
             timer ends its transmission. */
        require 'CL-008-13' { in :>> transmitterTwin = transmitterTwin; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: HamlibTransceiver::do_ptt and "
                + "do_poll, a PTT command without an error taken as done and the PTT read only "
                + "where Hamlib can; TransceiverBase::shutdown, the release before every close, "
                + "also after a failure";
        }
        @DiffersFromSource {
            what = "WSJT-X leaves a radio that transmits without its PTT command as it is; the "
                + "transmitter twin releases every key it did not make ('CL-008-09').";
        }
        @DiffersFromSource {
            what = "WSJT-X keys the data input only where the operator has chosen the rear input "
                + "(HamlibTransceiver::do_ptt, back_ptt_port_); the transmitter twin keys it on "
                + "every radio whose PTT Hamlib offers for both inputs ('CL-008-09').";
        }
        @DiffersFromSource {
            what = "WSJT-X ignores a release that fails when it closes its rig "
                + "(TransceiverBase::shutdown); the transmitter twin shows it at a change of the "
                + "radio settings ('CL-008-09').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-009-007'> 'Keying and releasing' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def SwitchEvent {
            enum keyAndRelease; enum releaseOnly; enum releaseBeforeKeyOut;
            enum releaseOfOtherStation {
                doc /* While a station is approved and keyed, another one gives a
                       ReleaseTransmitter: the radio stays keyed and the approval holds. */
            }
            enum haltTransmitter;
            enum radioSettingsChanged {
                doc /* The radio settings change when a transmission has ended and the radio may
                       still be keyed, and it takes the release: no fault begins, and
                       transmitterKeyed is false when the link is closed. */
            }
            enum shackEnds;
            enum shackEndsReleaseUnanswered {
                doc /* The shack ends while the radio is keyed, and the radio does not answer the
                       release of the closing: no fault begins, no further release follows that one,
                       and the link is closed. */
            }
            enum releaseWithoutLink;
            enum confirmedLater {
                doc /* The radio reports the state asked for only at the second reading: the key
                       and the release are confirmed by it. */
            }
            enum keyNotAnswered {
                doc /* The answer to the key does not come: one release goes out when Hamlib's call
                       has returned, then the link is closed. */
            }
            enum releaseDuringKey {
                doc /* The ReleaseTransmitter comes while the key is being confirmed, before the
                       radio has reported that it transmits: one release goes out, no further
                       reading of the key follows, and no fault begins. */
            }
            enum releaseWhileKeyUnanswered {
                doc /* The ReleaseTransmitter comes while the key's exchange is in work, and the
                       radio never answers the key: one release goes out and is taken, no fault
                       begins, and the link is closed. */
            }
            enum releaseUnanswered {
                doc /* As releaseWhileKeyUnanswered, but the radio does not answer the release
                       either: keyNotConfirmed begins, and no further release follows. */
            }
            enum portFailsWhileKeyed {
                doc /* The serial port fails under a reading of the meters while the radio is keyed:
                       no release goes out, and keyNotConfirmed begins. */
            }
            enum pollUnansweredWhileKeyWaits {
                doc /* A reading of a poll after the first gets no answer while a key waits for its
                       end: the link stays, and the key goes out after that reading. */
            }
            enum lastFailedReadingWhileKeyWaits {
                doc /* As pollUnansweredWhileKeyWaits, but the request comes during the reading that
                       fills the row (CatLink::failedReadings, 'CL-008-06'): no key and no release
                       go out, the link goes missing, and no fault begins. */
            }
            enum firstPollUnansweredWhileKeyWaits {
                doc /* On a link made anew, with the slice still live, a request is approved after
                       the first reading; then a reading of the first poll gets no answer: the key
                       goes out only when that reading has been answered and the first poll has
                       ended, with what it found set back. */
            }
        }
        enum def FirstReading {
            enum notTransmitting; enum transmittingWithoutKey;
            enum transmittingAfterLinkMissing {
                doc /* The link before went missing while the radio was keyed, and the radio is
                       found transmitting: it is released. Where the radio settings change while
                       this first release is in work, one more release goes out before the close;
                       its runs: switchEvent keyAndRelease, and switchEvent radioSettingsChanged.
                       */
            }
            enum unansweredWithReleaseOwed {
                doc /* The radio did not take the release before the close of the earlier link and
                       still transmits, and the first reading gets no answer: one release goes out
                       as the next exchange, before any other reading, on the same link.
                       keyNotConfirmed lasts from the earlier close, so a request for a message is
                       refused; the key and the release of switchEvent are those of a Tune after
                       that release. */
            }
            enum cannotBeAsked {
                doc /* The radio cannot be asked whether it transmits: one release goes out at the
                       new link, and the key and the release are each confirmed by being taken. */
            }
            enum cannotBeKeyed {
                doc /* The radio cannot be keyed over its link and reports that it transmits, keyed
                       by hand: nothing is sent, also at the halt, and no fault begins; its run:
                       switchEvent haltTransmitter. */
            }
        }
        enum def HaltMoment {
            enum whileKeyed;
            enum duringTuneCheck { doc /* its run: switchEvent haltTransmitter */ }
            enum beforeKeyOut { doc /* its run: switchEvent haltTransmitter */ }
            enum requestBeforeItsRelease {
                doc /* Between the halt and the station's own halt come a ReleaseTransmitter with
                       atHalt false and a request of the station: the request is refused, nothing is
                       keyed, and its request after the ReleaseTransmitter with atHalt true is
                       approved; its run: switchEvent haltTransmitter. */
            }
            enum whileKeyInWork {
                doc /* The radio has not yet answered the key when the closing begins, and never
                       does: the key's exchange runs to its own bound and no reading of the key
                       follows, then one release goes out within closingReleaseMaxMs and is taken,
                       the link closes, and no fault begins; its run: switchEvent shackEnds. */
            }
            enum whileReleaseInWork {
                doc /* A release is in work when the closing begins, and the radio then refuses it:
                       its outcome counts for nothing, one more release goes out and is taken, the
                       link closes, and no fault begins; its run: switchEvent
                       radioSettingsChanged. */
            }
        }
        in switchEvent : SwitchEvent default SwitchEvent::keyAndRelease {
            ref :> transmitterTwin.transmitterSlicePort.requestTransmitter;
            ref :> transmitterTwin.transmitterSlicePort.releaseTransmitter;
            ref :> transmitterTwin.life; ref :> transmitterTwin.radioNotReady;
            ref :> transmitterTwin.currentSlice.transmitterKeyed; }
        in haltMoment : HaltMoment default HaltMoment::whileKeyed {
            ref :> transmitterTwin.transmitterSlicePort.approved;
            ref :> transmitterTwin.transmitterSlicePort.transmitterRefused;
            ref :> transmitterTwin.life; }
        in firstReading : FirstReading default FirstReading::notTransmitting {
            ref :> transmitterTwin.transmitting; ref :> transmitterTwin.life;
            ref :> transmitterTwin.currentSlice.radioAbilities;
            ref :> transmitterTwin.radioNotReady; }
        objective { verify 'CL-008-09'; }
    }

    requirement <'CL-008-17'> 'The meters read while the radio may be keyed' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST read the radio's meters only while the radio may be keyed,
             for each reading of 'CL-044-14', 'CL-044-21' and 'CL-044-23', and take what the radio
             gives (meters).
             A reading that falls due while the radio may not be keyed (CL-008-09) is not made,
             and changes nothing.
             The meters are read in the order alc, poPct, swrTimesTen (MeterReadings). The ALC, the
             output power and the output power set are Hamlib's level times 100, the SWR Hamlib's
             times 10, each rounded to the nearest whole number; an output power is set as its
             percent divided by 100. A meter the radio
             refuses to give is absent from the reading, and the reading goes on: a refusal is no
             failure of the reading.
             A release that comes during a reading ends it as failed (meterReadFailed); so does a
             reading not ended within audioDrive::meterReadMaxMs, and a reading that fails
             otherwise. A reading ends at the first of these. Only a release ends a reading so: a
             key cannot come during one, since a release always comes first.
             A reading that fails leaves the link as it is, but for a serial port that fails and a
             call of Hamlib that never returns, which end it as CL-008-06 says. */
        require 'CL-008-09' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-013'> 'The meters read while keyed' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        objective { verify 'CL-008-17'; }
    }

    requirement <'CL-008-13'> 'The split around the key' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* Before it keys for a transmission or a tone in a split operation, the transmitter
             twin MUST have the radio confirm the shift ('CL-009-07'), and with fakeIt set the
             dial back after it, whatever becomes of the key (keyingLimits).
             With rig the radio's second VFO is set to the dial frequency the slice twin last
             confirmed plus shiftHz; with fakeIt the dial is set to that frequency. Each is read
             back (CL-044-09); one that is not confirmed is a key that fails (CL-008-09): no key
             command goes, only the release of the halt. A second VFO that cannot be read
             (CL-008-06) is set before every key, and the radio's taking it confirms the shift.
             Where the radio can set it over its link (dataRadioMode among the abilities,
             'CL-044-10'), the second VFO gets the slice twin's desiredRadioMode with its
             frequency, and with the passband width as 'CL-044-09' gives it; a refusal of it, of
             the setting without a width where the one with it was not taken, is a shift not
             confirmed, and it is not read back. On any
             other radio only the frequency is set, and the key goes on.
             With fakeIt every shift is set back, whatever split and currentSlice are by then: at
             once when no key command went out, after the release where a halt is the reason; else
             after the confirmed release, also one that only a later release confirms. It comes
             before any other reading or setting of that slice and before any further key: the
             dial is set back to the slice twin's desired dial frequency as it then stands. Like
             every setting back it reads the dial first, and sets it and reads it back only where
             it differs (CL-044-09), so a dial the shift did not move, as at a shift the radio
             refused, is read after the release of the halt and not set. A dial that cannot be
             set back is valueNotSetBack of that slice twin (CL-044-10).
             Between the shift and the end of its setting back the slice twin of that slice reads
             and sets nothing of its slice, and its actualDialFrequency keeps the dial from
             before.
             While the radio controller is closing (CL-008-04) the dial is set back before the
             link closes, within its bound there (CL-008-09), by one setting with no reading
             before or after it; the radio's taking it counts as set back. Where the radio has not
             taken the release or the dial is not set back by then, or the link goes missing while
             the dial is shifted, the first poll of the next link sets it back (CL-044-10). */
        require 'CL-009-07' { in :>> transmitterTwin = transmitterTwin; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Settings > Radio, Split Operation; "
                + "MainWindow::setXIT; HamlibTransceiver::do_tx_frequency "
                + "(rig_set_split_freq_mode)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-017'> 'The shift confirmed before the key' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def ShiftCourse {
            enum keyedAndReleased; enum notConfirmed;
            enum fakeItNotConfirmed {
                doc /* The radio refuses the shift: no key command goes, only the release of the
                       halt; after it the dial is read and, still the desired one, not set; its
                       run: splitChosen fakeIt. */
            }
            enum keyDropped {
                doc /* The station gives the transmitter back after the shift and before the key
                       command: the dial is set back at once; its run: splitChosen fakeIt. */
            }
            enum releasedLater {
                doc /* The first release is refused and a later one confirmed: the dial is set back
                       after that one; its run: splitChosen fakeIt. */
            }
            enum linkMissingWhileShifted { doc /* its run: splitChosen fakeIt */ }
            enum shackEndsWhileKeyed { doc /* its run: splitChosen fakeIt */ }
            enum secondVFOCannotBeRead {
                doc /* The second VFO cannot be read, and two transmissions follow with the same
                       shift: it is set before each key, and each key goes out; its run:
                       splitChosen rig. */
            }
        }
        in splitChosen : WsjtRustRadioController::SplitOperation
            default WsjtRustRadioController::SplitOperation::rig {
            ref :> transmitterTwin.transmitterSlicePort.shiftHz; }
        in shiftCourse : ShiftCourse default ShiftCourse::keyedAndReleased {
            ref :> transmitterTwin.transmitterSlicePort.approved;
            ref :> transmitterTwin.transmitterSlicePort.releaseTransmitter;
            ref :> transmitterTwin.currentSlice.actualDialFrequency;
            ref :> transmitterTwin.life; }
        in setsDataRadioMode : Boolean default true {
            ref :> transmitterTwin.currentSlice.radioAbilities; }
        objective { verify 'CL-008-13'; }
    }

    requirement <'CL-009-09'> 'The radio ready to transmit' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* While the shack runs, the transmitter twin MUST refuse the transmitter while the
             radio cannot transmit for a station, show why, and keep each fault until it ends as
             said below (radioNotReady).
             The radio cannot transmit for any station while one of these applies, each named by
             RadioNotReady: linkMissing while the link is missing or not yet there, but for a
             missing slice audio of a radio through CAT, which audioInputMissing names, or the
             radio does not yet count as released on it, by a reading of whether it transmits or
             by the confirmed release that stands for that reading or follows it (CL-008-04,
             CL-008-09); cannotKey and audioInputMissing only while the link is there (CL-008-04),
             so that without a link linkMissing alone names it: cannotKey while the abilities
             reported lack keyOverLink, by these alone and never by the kind of the radio;
             audioInputMissing on a radio through CAT while the audioCondition of its slice twin
             is audioMissing, audioOpening or noAudioEndpoint ('CL-008-08'), since the station
             then hears nothing; and while a fault of the transmitter or of the link
             lasts: keyNotConfirmed, linkError and valueNotSetBack of the transmitter twin.
             For cannotKey and audioInputMissing the link is there from the dial frequency the
             radio has reported on it until the control link goes missing or the radio controller
             is closing. So each of them that applies is given together with linkMissing while the
             audio of the transmitter is missing or the radio does not yet count as released.
             valueNotSetBack of a slice twin refuses the transmitter to that slice's station only.
             For a station the radio so cannot transmit for, the twin refuses each request for a
             message with radioNotReady, leaves a request for a Tune or a level finding to its
             Tune check (CL-009-11), and takes back an approval that holds. By audioInputMissing
             alone it takes none back: a transmission, a Tune tone or a level finding approved
             before runs on and ends as it always does. Any other reason that applies takes the
             approval back also when audioInputMissing applies with it.
             audioInputMissing is no fault: it halts nothing, the radio controller reports no
             cause for it, and it ends by itself once the input AudioEndpoint is open.
             The faults: keyNotConfirmed, a key or a release not confirmed (CL-008-09,
             'CL-008-13'); valueNotSetBack, a value a twin cannot set back (CL-044-10); linkError,
             an error of the link that trying again cannot cure, as its connection names it, as
             the radio or its audio that refuses the format. A link that goes missing or does not
             close is by itself no fault (CL-008-04); a release not confirmed before its close is
             one (CL-008-09).
             When a fault begins, the twin that sees it halts the transmitter (CL-008-09) and the
             radio controller reports the cause to the shack (HaltCauseSeen): radioDiffers for
             valueNotSetBack, radioError for the others ('CL-008-20').
             What begins a fault while the radio controller is closing stands in CL-008-09. The
             next link releases a radio still keyed (CL-008-09), and its first poll sets back what
             differs (CL-044-10).
             A fault lasts until a Tune check clears it (CL-009-11), also when its cause is gone.
             The new link made after a change of the radio settings ('CL-005-02') ends every fault
             that began before the change, but not keyNotConfirmed: only a Tune check ends that
             one, whether it began before the change or at the close for it, since the radio it
             was seen on may still be keyed. An AudioEndpoint that refuses its format again after
             the change has begun a new fault, which that new link does not end.
             On a radio that cannot be keyed over its link the Tune check fails at its first step
             (CL-009-11), so keyNotConfirmed lasts there until a radio that can be keyed is named
             and a Tune check clears it, or until the shack ends.
             A change of the settings that names an AudioEndpoint ends only the linkError of that
             audio, once the AudioEndpoint is open, or at once where it names none. Nothing else
             ends a fault: not a link made anew by itself, a setting back or a reading that
             complies, a new desired value, a release confirmed later.
             The SWR is judged by 'CL-044-14', not here.
             The transmitter twin gives the ShackUI each reason that applies (radioNotReady) and
             the wait to the next attempt (retryAfterMs), at the shack's start and with every
             change. */
        require 'CL-008-04' { in :>> radioController = transmitterTwin.that as RadioController; }
        require 'CL-008-09' { in :>> transmitterTwin = transmitterTwin; }
        require 'CL-044-10' { in :>> radioController = transmitterTwin.that as RadioController; }
        require 'CL-009-11' { in :>> transmitterTwin = transmitterTwin; }
        @DiffersFromSource {
            what = "At an error of its audio input WSJT-X shows a message "
                + "(MainWindow::showSoundInError, widgets/mainwindow_show_messages.cpp) and goes "
                + "on transmitting; the transmitter twin starts no transmission until the input "
                + "AudioEndpoint is open again ('CL-009-09').";
        }
        @CoderChoice { what = "cannotKey and audioInputMissing given together with linkMissing"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-010'> 'The radio ready to transmit or not' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def Fault {
            enum noFault; enum attemptFailed; enum linkMissing; enum keyNotConfirmed;
            enum valueNotSetBack; enum linkError;
            enum releaseRefusedAtChange {
                doc /* The radio settings change when a transmission has ended and the radio may
                       still be keyed, and it refuses the release: keyNotConfirmed begins and is
                       shown; on the next link the radio found keyed is released, and the fault
                       stays. */
            }
        }
        enum def ClearedBy {
            enum notCleared;
            enum tuneCheck { doc /* its run: fault keyNotConfirmed */ }
            enum newLinkAfterChange {
                doc /* The operator names another radio, and the new link ends the fault; its runs:
                       fault linkError, and fault valueNotSetBack. */
            }
            enum refusedAgainAfterChange {
                doc /* The operator names another radio while linkError of an AudioEndpoint lasts,
                       and the AudioEndpoint refuses its format again before the new link is there:
                       linkError stays on the new link; its run: fault linkError. */
            }
            enum newLinkKeyNotConfirmed {
                doc /* keyNotConfirmed lasts already when the operator names another radio, and the
                       radio refuses the release before the close: on the link to the other radio
                       the fault stays and is shown; its run: fault keyNotConfirmed. */
            }
            enum otherAudioEndpoint {
                doc /* The operator names another output AudioEndpoint, which opens, while the fault
                       lasts: it stays; its run: fault keyNotConfirmed. */
            }
        }
        enum def FaultOf { enum transmitterOrLink; enum askingStation; enum otherStation; }
        in fault : Fault default Fault::noFault {
            ref :> transmitterTwin.radioNotReady; ref :> transmitterTwin.life;
            ref :> transmitterTwin.transmitterStatusPort.radioNotReady; }
        in clearedBy : ClearedBy default ClearedBy::notCleared {
            ref :> transmitterTwin.transmitterSlicePort.requestTransmitter;
            ref :> transmitterTwin.outputAudioEndpoint; }
        assert constraint clearingNeedsFault { clearedBy == ClearedBy::notCleared
            or (fault != Fault::noFault and fault != Fault::linkMissing) }
        in faultOf : FaultOf default FaultOf::transmitterOrLink {
            ref :> transmitterTwin.currentSlice.valueNotSetBack;
            ref :> transmitterTwin.transmitterSlicePort.transmitterRefused; }
        assert constraint slicesFaultIsValueNotSetBack {
            faultOf == FaultOf::transmitterOrLink or fault == Fault::valueNotSetBack }
        enum def InputAudioCondition {
            enum open;
            enum missing {
                doc /* audioInputMissing is given, a request for a message is refused, and no cause
                       of a halt is reported; once the AudioEndpoint has opened again by itself the
                       reason is gone, and the next request is approved without an act of the
                       operator. */
            }
            enum beingOpened { doc /* As missing, until the opening has ended. */ }
            enum noneNamed {
                doc /* The settings name no input AudioEndpoint: audioInputMissing is given, and a
                       request for a message is refused. */
            }
            enum missingDuringTransmission {
                doc /* The approval holds, and the waveform plays to its last sample; the next
                       request is refused. */
            }
            enum missingDuringTuneTone {
                doc /* The tone plays on until it is switched off; the next Tune is refused. */
            }
        }
        in inputAudioEndpoint : InputAudioCondition default InputAudioCondition::open {
            ref :> transmitterTwin.radioNotReady;
            ref :> transmitterTwin.transmitterSlicePort.approved;
            ref :> transmitterTwin.transmitterSlicePort.transmitterRefused;
            ref :> transmitterTwin.currentSlice.audioCondition;
            ref :> transmitterTwin.currentSlice.inputAudioEndpoint; }
        assert constraint approvalNeedsNoFault {
            (inputAudioEndpoint != InputAudioCondition::missingDuringTransmission
                and inputAudioEndpoint != InputAudioCondition::missingDuringTuneTone)
                or fault == Fault::noFault }
        assert constraint tuneCheckNeedsInput {
            clearedBy != ClearedBy::tuneCheck
                or (inputAudioEndpoint != InputAudioCondition::missing
                    and inputAudioEndpoint != InputAudioCondition::noneNamed) }
        assert constraint oneStationThroughCAT {
            faultOf != FaultOf::otherStation
                or inputAudioEndpoint == InputAudioCondition::open }
        objective { verify 'CL-009-09'; }
    }

    requirement <'CL-009-11'> 'The Tune check' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* On every request for the transmitter for a Tune or a level finding that is refused
             neither with otherStationTransmits nor for a halt (CL-009-17), the transmitter twin
             MUST check the link, the release and the kept values once before it approves, clear
             every fault the check finds gone, and approve only when the check passes.
             The check takes these steps, in this order, and the order counts; the first that
             fails ends the check, and no later step is taken:
             1. without a link, also after linkError, one attempt at once: while waiting at
             once, while connecting the attempt in work, and then the first reading of whether
             the radio transmits or the release in its place (CL-008-09). On a radio through CAT the
             step waits, whether the check began before the link was there or on it, until the
             first poll of the link has ended (CL-008-06); during this wait it fails when the link
             goes missing or any release to the radio made meanwhile (CL-008-09) fails.
             The step fails too while the radio cannot be keyed over its link
             (cannotKey, CL-009-09), and while on a radio through CAT the output AudioEndpoint is
             not open after one attempt to open it at once ('CL-009-14') or the input
             AudioEndpoint is not open. An opening of the input AudioEndpoint in work, also the
             one the check begins after a refused format ('CL-008-08'), is waited for until it
             ends, at most OutputLimits::openMaxMs from when the check begins to wait for it. With
             a missing one between two openings, and with none named, the step fails at once: the
             check begins no opening there, since a missing one is opened again by itself;
             2. one release, confirmed (CL-008-09);
             3. one reading of every value the slice twin of the asking station and the
             transmitter twin keep (CL-044-10), whether the radio transmits among them; a reading
             that fails fails the step, one that is unavailable (CL-008-06) does not;
             4. one setting back of each such value that differs, and one setting of each that
             cannot be read (CL-044-09), against the desired values of that moment.
             Every two neighbouring steps can both fail, and the first decides. So nothing is
             read or set while the radio may be keyed.
             A fault ends when the step that checks it passes: linkError with step 1,
             keyNotConfirmed with step 2, valueNotSetBack with step 4. Every other fault stays,
             and a step that fails adds the fault its failure makes (CL-009-09).
             A check whose steps have all passed fails all the same when on a radio through CAT the
             input AudioEndpoint, lost since step 1, is not open at the moment it would approve.
             A check that passes approves the request (CL-009-17), also while an SWR fault lasts
             ('CL-044-21'); the key of the tone follows the approval (CL-008-09). A check that
             fails refuses it with radioNotReady. The check keys nothing, and judges neither
             the SWR nor the audio drive ('CL-044-14').
             A check ends within the bounds of its attempt (CL-008-04), of the first poll it waits
             for (CL-008-06), of the opening of the output AudioEndpoint and of the wait for the
             input AudioEndpoint (OutputLimits::openMaxMs each) and of its readings and settings. A
             ReleaseTransmitter of the asking station and a halt (CL-008-09) end it, and
             nothing is approved. Checks are made one at a time, in the order the requests come. A
             release a check confirms confirms every release that waits (CL-008-09). */
        require 'CL-008-04' { in :>> radioController = transmitterTwin.that as RadioController; }
        require 'CL-008-09' { in :>> transmitterTwin = transmitterTwin; }
        require 'CL-044-10' { in :>> radioController = transmitterTwin.that as RadioController; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-009-011'> 'The Tune check on request' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def CheckMoment {
            enum whileLinked; enum afterKeyNotConfirmed; enum whileWaiting;
            enum afterValueNotSetBack; enum afterLinkError; enum whileConnecting;
            enum firstPollUnanswered {
                doc /* On a link made anew, with the slice still live, the check begins while a
                       reading of the first poll has got no answer: its release (step 2) goes out
                       only when that reading has been answered and the first poll has ended, and
                       the check passes. */
            }
            enum whileCannotKey {
                doc /* The radio cannot be keyed over its link, as a FlexRadio while 'CL-009-12' is
                       NotStated: the request is refused with radioNotReady (cannotKey), and a
                       request for a message too. */
            }
            enum outputAudioEndpointNotOpen;
            enum inputAudioEndpointNotOpen {
                doc /* The input AudioEndpoint is missing between two openings: the check fails at
                       its first step, nothing is released or keyed, and the check begins no opening
                       of it. */
            }
            enum inputAudioEndpointBeingOpened {
                doc /* The input AudioEndpoint opens within OutputLimits::openMaxMs, and the check
                       passes. */
            }
            enum inputAudioEndpointLost {
                doc /* The input AudioEndpoint is lost after the first step of the check: the
                       request is refused with radioNotReady, and nothing is keyed. */
            }
        }
        enum def CheckFinding { enum clean; enum faultFound; }
        enum def CheckUse { enum forTune; enum forLevelFinding; }
        in atCheck : CheckMoment default CheckMoment::whileLinked {
            ref :> transmitterTwin.radioNotReady; ref :> transmitterTwin.life;
            ref :> transmitterTwin.outputAudioEndpoint;
            ref :> transmitterTwin.currentSlice.audioCondition; }
        in finding : CheckFinding default CheckFinding::clean {
            ref :> transmitterTwin.transmitting; ref :> transmitterTwin.actualVox; }
        in useAsked : CheckUse default CheckUse::forTune {
            ref :> transmitterTwin.transmitterSlicePort.requestTransmitter; }
        in openRelease : Boolean default false {
            ref :> transmitterTwin.transmitterSlicePort.releaseTransmitter; }
        in otherStationAsks : Boolean default false {
            ref :> transmitterTwin.transmitterSlicePort.transmitterRefused; }
        objective { verify 'CL-009-11'; }
    }

    requirement <'CL-009-12'> 'Keying a FlexRadio' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST key, release and check a FlexRadio as it does any radio
             (CL-008-09, CL-009-11), on the slice the transmitter belongs to. */
        @NotStated {
            what = "how the key, the release and the audio of the transmitter reach a FlexRadio "
                + "over the cat and transmitAudio connections ('CL-013-09'); meanwhile the "
                + "transmitter twin reaches no FlexRadio's transmitter: the cat connection "
                + "reports no keyOverLink among the abilities of a FlexRadio, and by that alone "
                + "('CL-009-09') the twin, while the link is there, refuses each request for the "
                + "transmitter with radioNotReady (cannotKey), and a Tune check fails at its "
                + "first step ('TC-009-011'); the twin has no rule of its own for a FlexRadio; "
                + "'TC-009-018' waits for this, and so does the part that reaches the air of two "
                + "runs of 'TC-009-015', which need a FlexRadio, since only one adds a station "
                + "(slicesOffered grows) or has a station in startup (its slice gone): with "
                + "stationAdded true the added station's QSO keys the radio, and with occasion "
                + "causeWithStationInStartup the station's Tune and its QSO key the radio once "
                + "its slice is attached again; meanwhile the request for the transmitter of "
                + "the added station, and of the station in startup once its slice is attached, "
                + "reaches the transmitter twin, which refuses it with radioNotReady (cannotKey), "
                + "and the halt does not drop that request, an act given after it standing "
                + "('CL-008-20')";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-009-018'> 'A FlexRadio keyed, released and checked' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 3; }
        enum def FlexAct { enum key; enum release; enum check; }
        enum def SliceOfTransmitter { enum sliceA; enum laterSlice; }
        in act : FlexAct default FlexAct::key {
            ref :> transmitterTwin.transmitterSlicePort.requestTransmitter;
            ref :> transmitterTwin.transmitterSlicePort.releaseTransmitter; }
        in slice : SliceOfTransmitter default SliceOfTransmitter::sliceA {
            ref :> transmitterTwin.transmitterSlicePort; }
        objective { verify 'CL-009-12'; }
    }

    requirement <'CL-009-06'> 'The audio of a transmission played' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* On each waveform and tone a station gives it while its approval holds, the
             transmitter twin MUST play it to the radio's transmitter at the audio drive that
             counts for the station ('CL-044-12') until all of a waveform is played or the audio
             is halted, and tell the station when it has started and when it has ended.
             A waveform plays from its sample skipSamples to its last. A tone plays until it is
             halted. With the first sample played the twin gives AudioStarted, with the last
             sample of a waveform AudioEnded (CL-009-15). A HaltAudio ends the audio at once, and
             nothing more of it plays.
             A waveform or a tone given before the key is confirmed (CL-008-09) waits; on a radio
             whose reading is unavailable, the key command taken is the confirmation. At the
             confirmation a tone plays from its start, and a waveform from the sample that would
             play at that moment had it started when it was given: the time passed since then, in
             samples of its rate, added to skipSamples and rounded down. So the transmission
             keeps its place in the period, as at a late approval ('CL-009-02'). AudioStarted
             thus comes with the first sample played, and a Tune's limit and
             tuneRemainingSeconds count from the key. A waveform whose remaining samples have all
             passed by the confirmation plays nothing and gives no AudioStarted; transmit ends it
             at its release deadline ('CL-009-03'). After a HaltAudio, an approval taken back or a
             key that fails before the confirmation nothing plays.
             A waveform or a tone of a station whose approval does not hold is not played.
             The audio goes out as transmit gives it, multiplied by the scale of the audio drive
             (audioDrive::playbackScale at 0 dB) and limited to full scale, each sample to every
             channel of the output AudioEndpoint (CL-009-08). A tone follows a change of the
             level from its next sample and keeps its phase; a transmission keeps the level of
             its start ('CL-044-12').
             While the output AudioEndpoint is open and nothing plays, the twin writes silence to
             it, at most OutputLimits::silencePrefillMs ahead of what it has played.
             An audio of the transmitter that goes missing while audio plays, a loss of the
             output AudioEndpoint and a change of outputAudioEndpoint end that audio at once,
             and nothing of it plays later, on either AudioEndpoint: the twin takes its approval
             back with radioNotReady (CL-008-04, CL-009-09, CL-009-14).
             No time is promised under load: audio given late leaves the radio silent until it
             comes, and the audio goes on from where it was, unless the output AudioEndpoint
             counts as lost for its stall (OutputLimits::stallMs, CL-009-08). */
        require 'CL-009-15' { in :>> transmitterTwin = transmitterTwin; }
        @DiffersFromSource {
            what = "WSJT-X plays the audio under way to its end on the output AudioEndpoint it "
                + "started on and opens the new one at the next transmission "
                + "(SoundOutput::setFormat, Modulator::start); the transmitter twin ends it at "
                + "once ('CL-009-06').";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: guiUpdate keys (transceiver_ptt) and "
                + "startTx2 plays the audio only after the radio has reported the PTT "
                + "(handle_transceiver_update, startTxAudioAfterPttDelay), for a Tune and a "
                + "message alike";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-008-004'> 'A waveform and a tone played' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def AudioKind { enum waveform; enum tone; }
        enum def DuringAudio {
            enum nothingDuring; enum levelChange; enum halted; enum audioMissing;
            enum audioEndpointChanged; enum lateFrames;
        }
        enum def Channels { enum one; enum two; }
        enum def KeyAtAudio {
            enum keyedBefore {
                doc /* The key is confirmed before the audio is given: it plays at once. */
            }
            enum keyedAfter {
                doc /* The key is confirmed after the audio is given: no sample reaches the output
                       AudioEndpoint before the confirmation; then a tone plays from its start, a
                       waveform from the sample of that moment, and AudioStarted comes at the
                       confirmation. */
            }
            enum keyFails {
                doc /* The key fails: nothing plays, and no AudioStarted comes. */
            }
        }
        in audioKind : AudioKind default AudioKind::waveform {
            ref :> transmitterTwin.transmissionAudioPort.waveform;
            ref :> transmitterTwin.transmissionAudioPort.tone; }
        in channels : Channels default Channels::two { ref :> transmitterTwin.outputAudioEndpoint; }
        in during : DuringAudio default DuringAudio::nothingDuring {
            ref :> transmitterTwin.transmitterStatusPort.setAudioDrive;
            ref :> transmitterTwin.transmissionAudioPort.haltAudio;
            ref :> transmitterTwin.radioNotReady; ref :> transmitterTwin.outputAudioEndpoint;
            ref :> transmitterTwin.transmissionAudioPort.waveform; }
        in keyAtAudio : KeyAtAudio default KeyAtAudio::keyedBefore {
            ref :> transmitterTwin.transmissionAudioPort.audioStarted;
            ref :> transmitterTwin.life; }
        assert constraint keyFailsAlone {
            keyAtAudio != KeyAtAudio::keyFails or during == DuringAudio::nothingDuring }
        objective { verify 'CL-009-06'; }
    }

    requirement <'CL-009-17'> 'One station at a time on the transmitter' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST give the transmitter to one station at a time, keep it with
             a station's QSO until that QSO needs it no more, give it then to the stations that
             wait in the order they asked, refuse every other request at once, and move the
             transmitter to a slice only while the radio is confirmed released
             (CatPort::transmitterSliceSet).
             The transmitter stays with the station last approved for a message while its
             transmitterNeed is forQSO, also between its transmissions and while it listens, and
             is free between them while it is forCQ. The radio is released after each
             transmission all the same (CL-008-09).
             A station whose request for a message was refused with otherStationTransmits waits,
             in the order of its first such refusal, until it is approved or its transmitterNeed
             is absent.
             So a CQ answered before another station is approved is a QSO that keeps the
             transmitter, and the stations that wait keep their places; one answered later waits
             like any other. Between two QSOs of a station its transmitterNeed is absent, also
             when the next starts at once, and the transmitter twin takes every change of it in
             order, so that the end of a QSO always ends the hold and the next takes its turn. A
             Tune and a level finding hold nothing after their end and wait nowhere. While no
             other station waits nothing changes hands.
             A request from the station whose approval holds or whose Tune check runs changes
             nothing and is not answered: the approval or the check goes on as it is.
             A request for the transmitter (RequestTransmitter) is refused, and nothing but the
             waiting changes, with the first of these that applies, in this order, and the order
             counts: otherStationTransmits while another station's approval holds or its Tune
             check runs, the transmitter stays with another station, or, while it stays with none,
             another station waits before it, as each one that waits does before one that does
             not; radioNotReady while a halt holds the station back (CL-008-09), for a message
             while the radio cannot transmit for it (CL-009-09), and for a Tune or a level finding
             when its Tune check fails (CL-009-11); swrFaultLasts for a message while an SWR fault
             lasts ('CL-044-14'); for a level finding the refusals of 'CL-044-23' after these.
             Every two neighbouring refusals can both apply, and the first decides.
             A refused station asks again in its next own period.
             A request for a message that is not refused is approved at once (approved) with the
             shift of its split operation (shiftHz, 'CL-009-07'); one for a Tune or a
             level finding when its Tune check passes. With the approval the twin sets the
             transmitter to the station's slice (CatPort::transmitterSliceSet), and keys the
             radio (CL-008-09) once the radio reports the transmitter there (currentSlice).
             The approval holds until the station gives the transmitter back
             (ReleaseTransmitter) or the twin takes it back (TransmitterRefused). Requests that
             come together are taken in the order they come. */
        require 'CL-009-09' { in :>> transmitterTwin = transmitterTwin; }
        require 'CL-009-11' { in :>> transmitterTwin = transmitterTwin; }
        require 'CL-044-23' { in :>> transmitterTwin = transmitterTwin; }
        @DiffersFromSource {
            what = "Each WSJT-X owns its radio alone; the stations of the shack share one "
                + "transmitter, which the transmitter twin gives to one station at a time and "
                + "keeps with its QSO ('CL-009-17').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-016'> 'One station at a time' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def SecondRequest {
            enum noSecond; enum whileApproved; enum whileChecking;
            enum whileListeningInQSO {
                doc /* The first station's QSO has transmitted and listens: the second is refused,
                       and the first is approved again. */
            }
            enum afterQSOEnded {
                doc /* Refused during the first station's QSO, the second asks again after its end
                       and is approved; the first's new QSO, begun at once at the end of the one
                       before, is refused until then. */
            }
            enum afterUnansweredCQ {
                doc /* Refused during the first station's CQ, the second waits: the CQ's own next
                       request is refused and the second is approved; the CQ, answered only now,
                       is refused and waits. */
            }
            enum afterAnsweredCQ {
                doc /* Refused during the first station's CQ, the second asks again after the CQ is
                       answered: it is refused, the first is approved, and the second is approved
                       after the end of that QSO. */
            }
            enum twoWaiting {
                doc /* Two stations are refused during the first one's QSO: after its end the one
                       refused first is approved, also when the other asks before it. */
            }
        }
        enum def SecondUse { enum forMessage; enum forTune; }
        in secondRequest : SecondRequest default SecondRequest::whileApproved {
            ref :> transmitterTwin.transmitterSlicePort.requestTransmitter;
            ref :> transmitterTwin.transmitterSlicePort.transmitterNeed;
            ref :> transmitterTwin.transmitterSlicePort.transmitterRefused; }
        in secondUse : SecondUse default SecondUse::forMessage {
            ref :> transmitterTwin.transmitterSlicePort.requestTransmitter; }
        in otherSlice : Boolean default true { ref :> transmitterTwin.currentSlice; }
        objective { verify 'CL-009-17'; }
    }

    requirement <'CL-009-07'> 'The shift of a split operation' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* For every transmission and every Tune tone in a split operation, the transmitter
             twin MUST have the radio shift its transmit frequency so that the audio is played in
             one fixed range of audio frequencies, and give the station's transmit the shift
             (splitRule).
             The split is the shack's one setting (split of ShackSettings), noSplit at first.
             Each slice twin reads it and keeps its slice so at the radio; the split that counts
             is that of the slice the transmitter belongs to (split of currentSlice).
             With noSplit the radio is not in split and transmits on its dial: the audio is
             played at the Tx offset. With rig the radio is in split and transmits on its second
             VFO, at the dial plus the shift. With fakeIt the radio is not in split: its dial is
             moved by the shift while it is keyed, and set back when it is released.
             The Tx offset of a transmission or a tone is the txOffset of its request for the
             transmitter (RequestTransmitter).
             With rig or fakeIt the shift is that Tx offset rounded down to a multiple of
             splitRule::shiftStepHz, less splitRule::toneLowHz; with noSplit it is 0.
             The transmitter twin sets the shift on the radio before it keys ('CL-008-13') and
             gives it with its approval (shiftHz). The played frequency is the audio frequency in
             the audio transmit gives: the Tx offset less the shift ('CL-009-03', 'CL-111-06').
             While the radio is keyed neither the shift nor the radio's frequency changes: a
             message that changes before transmit gives its audio (Waveform) gets no key of its
             own. With rig or fakeIt it goes out at the Tx offset the transmitter was asked for,
             its waveform at the played frequency of that request, and a new txOffset counts from
             the next transmission; with noSplit it goes out at txOffset as it stands when
             transmit gives its audio (Waveform). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: MainWindow::setXIT, "
                + "requested_xit = (n/500)*500 - 1500";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Configuration.ui, Rig with both "
                + "VFOs and Fake It with VFO A only; Transceiver/EmulateSplitTransceiver.cpp, "
                + "Fake It: the radio's split off and its dial on the transmit frequency while "
                + "keyed";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: RigFrequencyChangePolicy.hpp, "
                + "TxPathCorrection, and Configuration.cpp, TxQSYAllowed false by default: "
                + "no change of the radio's transmit frequency while it transmits";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-009'> 'The shift in the key and in the audio' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def KeyedFor { enum aMessage; enum aTone; enum aFindingTone; enum changedWhileKeyed; }
        in splitChosen : SplitOperation default SplitOperation::noSplit {
            ref :> transmitterTwin.currentSlice.split; }
        in keyedFor : KeyedFor default KeyedFor::aMessage {
            ref :> transmitterTwin.transmitterSlicePort.requestTransmitter; }
        objective { verify 'CL-009-07'; }
    }

    requirement <'CL-044-12'> 'The audio drive of the station' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* While the shack runs, the transmitter twin MUST keep the audio drive of each band
             and play each station's audio at the level of that station's band, set by the
             operator in manual, and in automatic found with the Tune tone (CL-044-23) and
             corrected from the reading of each transmission towards the power target within the
             ALC limit (audioDrive, levelMonitor).
             The transmitter twin owns the level of each band (audioDrives) and the output power of
             each band (txPowers), at most one entry for a band in each: the shack has one
             transmitter, so no station has an audio drive or an output power of its own; the
             station's Tx power is the value its QSOs are logged with. It keeps the output
             power of a band at the radio; a band without an entry leaves the radio's power as
             it is.
             The shack's settings keep the entries from one run of the shack to the next:
             audioDrives as keptAudioDrives and txPowers as keptTxPowers; tuneLevels, the levels
             of a Tune tone, as keptTuneLevels while rememberTuneLevel is on. The transmitter twin
             takes keptAudioDrives and keptTxPowers as its own at the shack's start and asks the
             settings to keep its entries with every change of them (SaveShack). While
             rememberTuneLevel is on it takes keptTuneLevels as its own at the shack's start,
             and asks the settings to keep its tuneLevels when the setting comes on and with
             every change of them; while it is off, it starts without an entry of tuneLevels
             and asks for nothing: the kept ones stay as they are.
             The transmitter twin gives the ShackUI audioDrives, tuneLevels and txPowers and takes
             its requests for another. A SetTxPower is taken at all times
             for a powerPct from 1 to 100. A SetAudioDrive is taken while levelMode is manual, for
             a driveDb from audioDrive::levelMinDb to audioDrive::levelMaxDb. A request outside its
             range, and a SetAudioDrive while levelMode is automatic, changes nothing.
             One step of the level is audioDrive::stepDb. A waveform with a peak of 1 is played at
             the scale audioDrive::playbackScale at the level 0 dB.
             commonAudioDrive, which the transmitter twin owns, is the last level it set for a
             station outside a tone. The settings keep it from one run of the shack to the next
             as keptCommonAudioDrive, as WSJT-X keeps its OutAttenuation: the transmitter twin
             takes it at the shack's start and asks the settings to keep it with every change
             (SaveShack).
             The level that counts for a station is the entry of its band in audioDrives; the
             station's band is its slice twin's band ('CL-008-11'). While the band is unknown
             or has no entry, commonAudioDrive counts, and a band without an entry takes
             commonAudioDrive as its entry when a station's band becomes that band, as WSJT-X does
             at a change of band.
             A transmission takes the level at the start of its audio and keeps it to its end.
             The Tune tone follows a change of the level at once; the level it plays at is
             toneLevel, absent while no tone plays.
             While rememberTuneLevel is on, the tone of a SetTune has a level of its own on each
             band (tuneLevels, at most one entry for a band): it plays at the entry of the
             station's band; while the band has none it plays at the level that counts for the
             station, which becomes the band's entry when the tone ends. A SetAudioDrive taken for
             the band of the tone while the tone is on becomes that band's entry of tuneLevels
             and leaves the level that counts for the station as it is.
             While rememberTuneLevel is off, the tone plays at the level that counts for the
             station. A SetAudioDrive taken while the tone is on then changes the level it plays at
             and leaves audioDrives as it is; when the tone ends the band's entry counts again, as
             WSJT-X sets its Pwr level back to the band's at the end of a Tune.
             While levelMode is manual the level is the operator's: the transmitter twin finds
             none and corrects none. levelMode is manual while alcKnown is unavailable, and
             automatic otherwise.
             Every level the transmitter twin sets for a station outside a tone, a SetAudioDrive
             taken, a finding or a correction, becomes commonAudioDrive and the band's entry of
             audioDrives at once.
             While levelMode is automatic a reading of a transmission (CL-044-14) moves the level
             of the band of the station that transmitted by one step at most; while it is manual
             the level does not move. A reading of a transmission that arrives while the level is
             found corrects nothing. While that station's band is unknown a reading corrects
             nothing.
             The power target of a band is an output power of levelMonitor::targetPct percent of
             the band's output power (its entry of txPowers), and of targetPct percent of 100,
             the radio's maximum, while the band has no entry of txPowers; the ALC limit is
             levelMonitor::alcLimitPct. Both hold for a correction and for a finding (CL-044-23).
             The level goes down, and not below audioDrive::levelMinDb, when the ALC is above the
             ALC limit or the output power is above the band's output power.
             The level goes up, and not above audioDrive::levelMaxDb, when the output power is below
             the power target, the ALC is below the ALC limit, and the level above is below the
             ceiling of the band.
             A ceiling belongs to one band: a level of a band that the reading directly after the
             one that raised it lowers, both readings made on that band, is that band's ceiling,
             and its level does not go up to it again. Each band has at most one ceiling; a
             ceiling caps no other band, and a change of a station's band does not end it.
             A band's ceiling ends when a finding sets the level of that band, when the band's
             output power becomes another than the one the ceiling was made under, and at a start
             of the shack.
             A correction leaves result and the ceilings as they are. A SetAudioDrive taken is a
             level the operator has set: it makes result absent.
             The transmitter twin gives the ShackUI audioDrives, tuneLevels, toneLevel, txPowers,
             levelMode, finding, result, meters and warnings at the shack's start and with every
             change. */
        require 'CL-044-14' { in :>> transmitterTwin = transmitterTwin; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: m_pwrBandTxMemory and "
                + "m_pwrBandTuneMemory of widgets/mainwindow.cpp, the level of a band "
                + "remembered at a change of the Pwr slider, restored when the band is selected "
                + "and when a Tune starts and ends; widgets/mainwindow_settings.cpp, both kept "
                + "in the settings file";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: OutAttenuation of "
                + "widgets/mainwindow_settings.cpp, the one Pwr level kept from one run to the "
                + "next; MainWindow::end_tuning of widgets/mainwindow.cpp, the level set back "
                + "to the band's Transmit level when a Tune ends while either memory is on; "
                + "MainWindow::on_outAttenuation_valueChanged, no Transmit level remembered "
                + "while a Tune plays";
        }
        @DiffersFromSource {
            what = "WSJT-X keeps the Pwr level of each band only while Remember power settings "
                + "by band, Transmit, is on, off at its first start; the transmitter twin always "
                + "keeps one for each band and has no such setting.";
        }
        @CoderChoice {
            what = "the power target of a band without an output power taken against 100 percent";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-013'> 'The audio drive in a transmission and a tone' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def BandEntry { enum withEntry; enum withoutEntry; enum bandNotKnown; }
        enum def LevelChangeAt {
            enum whileIdle; enum duringTransmission; enum duringTuneTone; enum afterFinding;
        }
        enum def CeilingEnd {
            enum ceilingKept;
            enum outputPower { doc /* its run: driveReading raiseThenAboveLimit */ }
            enum levelFound { doc /* its run: driveReading raiseThenAboveLimit */ }
            enum otherBand { doc /* its run: driveReading raiseThenAboveLimit */ }
        }
        enum def PowerEntry {
            enum entryThere;
            enum noEntry {
                doc /* The power target counts against 100 percent; its run: driveReading
                       poBelowTarget */
            }
        }
        enum def TuneLevelMemory {
            enum notRemembered;
            enum remembered { doc /* its run: levelChangeAt duringTuneTone */ }
        }
        enum def DriveReading {
            enum driveWithin; enum alcAboveLimit;
            enum poBelowTarget {
                doc /* The output power below the power target with the ALC above 0 and below the
                       ALC limit: the level goes one step up. */
            }
            enum raiseThenAboveLimit;
            enum alcAbsent;
            enum whileFinding {
                doc /* A reading of a transmission is still in work when a level finding of the
                       station's band starts, after the station has given the transmitter back: it
                       corrects nothing. */
            }
        }
        enum def LevelAsked { enum levelInRange; enum levelOutOfRange; enum whileAutomatic; }
        in bandEntry : BandEntry default BandEntry::withoutEntry {
            ref :> transmitterTwin.currentSlice; ref :> transmitterTwin.audioDrives;
            ref :> transmitterTwin.commonAudioDrive; }
        in levelChangeAt : LevelChangeAt default LevelChangeAt::whileIdle {
            ref :> transmitterTwin.audioDrives; ref :> transmitterTwin.currentSlice; }
        in levelAsked : LevelAsked default LevelAsked::levelInRange {
            ref :> transmitterTwin.transmitterStatusPort.setAudioDrive;
            ref :> transmitterTwin.transmitterStatusPort.setTxPower; }
        in driveReading : DriveReading default DriveReading::driveWithin {
            ref :> transmitterTwin.meters; }
        in powerEntry : PowerEntry default PowerEntry::entryThere {
            ref :> transmitterTwin.txPowers; }
        in nextRun : Boolean default false {
            ref :> transmitterTwin.keptCommonAudioDrive; ref :> transmitterTwin.keptAudioDrives;
            ref :> transmitterTwin.keptTxPowers; }
        in tuneLevelMemory : TuneLevelMemory default TuneLevelMemory::notRemembered {
            ref :> transmitterTwin.rememberTuneLevel; ref :> transmitterTwin.tuneLevels;
            ref :> transmitterTwin.keptTuneLevels; ref :> transmitterTwin.toneLevel; }
        in ceilingEnd : CeilingEnd default CeilingEnd::ceilingKept {
            ref :> transmitterTwin.txPowers; ref :> transmitterTwin.audioDrives;
            ref :> transmitterTwin.currentSlice; }
        assert constraint ceilingNeedsCorrection {
            ceilingEnd == CeilingEnd::ceilingKept
                or (powerEntry == PowerEntry::entryThere
                    and bandEntry != BandEntry::bandNotKnown) }
        assert constraint findingNeedsAutomatic {
            levelChangeAt != LevelChangeAt::afterFinding
                or bandEntry != BandEntry::bandNotKnown }
        assert constraint readingWhileFindingNeedsAutomatic {
            driveReading != DriveReading::whileFinding
                or bandEntry != BandEntry::bandNotKnown }
        objective { verify 'CL-044-12'; }
    }

    requirement <'CL-044-23'> 'The level found with the Tune tone' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* On every request for the transmitter for a level finding that it approves, the
             transmitter twin MUST find with the Tune tone ('CL-111-06') and the radio's meters
             the audio drive of the station's band that gives the power target within the ALC
             limit (CL-044-12), set it as the band's level, and tell how the finding ended
             (levelFinding, result).
             A request for a level finding is refused with the first of these that applies, in
             this order, and the order counts: the refusals of CL-009-17 for a level finding;
             notAutomatic while levelMode is manual (CL-044-12); bandUnknown while the station's
             band is unknown. Every two neighbouring refusals can both apply, and the first
             decides. A refused request
             changes nothing.
             An approved request starts the Tune tone of 'CL-111-06': the tone from the check to
             the end of the finding is the finding's tone, and the finding's readings of the
             meters belong to it. The finding asks the radio to set nothing.
             The tone of a finding starts at levelFinding::startDb.
             levelFinding::settleMs after the tone of a finding has started (AudioStarted), and
             settleMs after each answer to the finding's last reading, the transmitter twin reads
             the meters and decides by the first of the seven rules below that applies, in their
             order, and the order counts.
             Without an ALC value the finding ends with noALC. A reading that also has an SWR of
             levelFinding::swrFaultX10 or more is an SWR fault all the same (CL-044-14).
             With an SWR of swrFaultX10 or more the finding ends with highSWR, and the reading is
             an SWR fault (CL-044-14).
             With an ALC above the ALC limit the level one step below the present one, and not
             below audioDrive::levelMinDb, is found, for the result alcBeforeTarget.
             With an output power above the band's output power the level one step below the
             present one, and not below levelMinDb, is found, for the result levelSet.
             With an output power at or above the power target the present level is found, for
             the result levelSet.
             At the level audioDrive::levelMaxDb that level is found, for the result maxWithoutALC.
             Otherwise the level goes one step up and the tone follows.
             Every two neighbouring rules of the first six can both apply, and the first
             decides; the seventh applies only where none of them applies.
             A reading of the meters that fails ends the finding with metersNotRead.
             An end of its tone that the finding did not make ends it with interrupted: a check
             that does not pass; the control link or the audio of the transmitter missing
             (CL-008-04); a halt of transmission ('CL-009-16'); a SetTune that switches off; the
             tone's limit; the station's or the shack's end.
             A finding that ends with metersNotRead or interrupted finds no level.
             A finding ends its tone when it ends: the transmitter twin takes its approval back
             (TransmitterRefused with findingEnded, at an SWR fault with swrFaultLasts,
             CL-044-14).
             The level found becomes the level that counts for the station's band at once
             (CL-044-12), with the result levelSet, alcBeforeTarget or maxWithoutALC, by the rules
             above.
             While the level is found, finding is true and result is absent. result is that of
             the last finding since the shack's start, whatever band it was found on; a change of
             a station's band leaves it as it is.
             While result is alcBeforeTarget, in both LevelModes, warnings holds powerNotReached:
             the output power is not reached within the ALC limit. It ends when result changes:
             at the start of the next finding, and at a SetAudioDrive taken. */
        require 'CL-044-12' { in :>> transmitterTwin = transmitterTwin; }
        @CoderChoice { what = "alcBeforeTarget and its warning powerNotReached"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-026'> 'A level found and its result' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def AlcCourse {
            enum targetReached {
                doc /* The output power reaches the power target with the ALC within the ALC
                       limit: that level, levelSet. */
            }
            enum alcAboveLimitFirst {
                doc /* The ALC goes above the ALC limit before the power target: the level one
                       step below, alcBeforeTarget, and powerNotReached shown until the next
                       finding starts. */
            }
            enum poAboveBandPower {
                doc /* The output power goes above the band's output power: the level one step
                       below, levelSet. */
            }
            enum targetNotReachedAtTop {
                doc /* At levelMaxDb neither the power target nor the ALC limit: maxWithoutALC. */
            }
            enum alcValueAbsent; enum swrAtFault; enum readingFails;
        }
        enum def BandChange { enum bandKept; enum bandChangedAfterEnd; }
        enum def ToneEnded { enum toneKept; enum endedByHalt; }
        in alcCourse : AlcCourse default AlcCourse::targetReached {
            ref :> transmitterTwin.meters; ref :> transmitterTwin.warnings; }
        in powerEntry : Boolean default true {
            ref :> transmitterTwin.txPowers; }
        assert constraint poAboveNeedsPowerEntry {
            powerEntry or alcCourse != AlcCourse::poAboveBandPower }
        in bandChange : BandChange default BandChange::bandKept {
            ref :> transmitterTwin.currentSlice; }
        in toneEnded : ToneEnded default ToneEnded::toneKept {
            ref :> transmitterTwin.transmitterSlicePort.releaseTransmitter; }
        objective { verify 'CL-044-23'; }
    }

    verification <'TC-044-028'> 'A level found on request and set' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 3; }
        objective { verify 'CL-044-23'; }
    }

    requirement <'CL-044-14'> 'The transmit signal watched' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* While the shack runs, the transmitter twin MUST watch the radio's transmit signal
             by reading its meters once in every transmission, show trouble that lasts, and halt
             the transmitter at an SWR fault and approve no transmission from then until a Tune
             tone runs clean (levelMonitor).
             The transmitter twin reads the meters once in each transmission, when half of the
             audio that was left at the start of the audio has played. It reads none when less
             than levelMonitor::meterMinRemainingMs was left; the readings of a tone are those of
             CL-044-21 and CL-044-23. Each reading has audioDrive::meterReadMaxMs; one reading is
             open at a time.
             The transmission, its audio and its release do not wait for the reading, and a
             reading that fails changes nothing.
             A reading counts wherever it arrives, also after the audio of its transmission has
             ended: for the correction of the level (CL-044-12), the warnings and the SWR fault.
             A condition of a reading that needs a value the reading does not have (alc, poPct,
             swrTimesTen of MeterReadings), or that needs the band's output power while the band
             has no entry of txPowers (the power target of CL-044-12 needs none), is not true for
             that reading: the level does not move by
             it, the row of readings of a warning that needs it ends with that reading of a
             transmission, and without an SWR value the reading is no SWR fault and ends none.
             This applies to every reading the transmitter twin judges: of a transmission, of a
             tone (CL-044-21) and of a finding (CL-044-23).
             In both LevelModes a LevelWarning is shown from the reading that makes
             levelMonitor::consecutiveReadings readings in a row with its condition, until the
             first reading without it. The row counts the readings of transmissions only: a
             reading of a tone or of a finding neither adds to it nor ends it. It runs over the
             readings of every band and starts anew at a start of the shack. alcHigh is shown
             for an ALC of levelMonitor::alcHighPct or more, poLow for an output power below
             levelMonitor::poLowPct percent of the band's output power, swrHigh for an SWR of
             levelMonitor::swrHighX10 or more.
             In both LevelModes an SWR of levelFinding::swrFaultX10 or more is an SWR fault, also
             by a late reading of an earlier transmission. The transmitter twin halts the
             transmitter at once, without waiting for the shack ('CL-008-09'). The SWR fault is a
             cause of an emergency halt, which the radio controller reports to the shack
             (HaltCauseSeen with swrFault, 'CL-008-20').
             From an SWR fault the transmitter twin refuses every request for a message with
             swrFaultLasts, on every band, and shows the warning swrFault, until a Tune tone runs
             clean (CL-044-21). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-017'> 'The meters read in a transmission' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def WatchReading {
            enum readingClean; enum alcAtHigh; enum poAtLow; enum swrAtHigh; enum swrAtFaultLevel;
            enum swrValueAbsent; enum readingFailed;
        }
        enum def StartTime { enum onTime; enum tooLate; }
        enum def ReadingAt {
            enum ownAudio; enum afterItsAudio; enum laterTransmission; enum whileTonePlays;
        }
        enum def BetweenReadings { enum noneBetween; enum toneBetween; enum bandChangeBetween; }
        enum def PowerEntry {
            enum entryThere;
            enum noEntry { doc /* its run: watchReading poAtLow */ }
        }
        in watchReading : WatchReading default WatchReading::readingClean {
            ref :> transmitterTwin.meters; }
        in startTime : StartTime default StartTime::onTime {
            ref :> transmitterTwin.transmissionAudioPort.waveform; }
        in powerEntry : PowerEntry default PowerEntry::entryThere {
            ref :> transmitterTwin.txPowers; }
        in readingAt : ReadingAt default ReadingAt::ownAudio {
            ref :> transmitterTwin.meters;
            ref :> transmitterTwin.transmitterSlicePort.releaseTransmitter; }
        in betweenReadings : BetweenReadings default BetweenReadings::noneBetween {
            ref :> transmitterTwin.transmissionAudioPort.tone;
            ref :> transmitterTwin.currentSlice; }
        objective { verify 'CL-044-14'; }
    }

    requirement <'CL-044-21'> 'A fault of the transmitter corrected by a tune' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST let the operator check the radio's transmit signal with
             the Tune tone and clear an SWR fault with it: a tune that runs clean clears it; a
             tune ends at once at a fault-level SWR (levelFinding, audioDrive).
             A request for the transmitter for a Tune (forTune) is approved also while an SWR
             fault lasts.
             While the tone of a SetTune is on ('CL-111-06'), the transmitter twin reads the
             meters when the tone has started (AudioStarted) and then every audioDrive::tuneReadMs,
             whatever levelMode is, shows them as meters and knows from them whether the radio
             gives its ALC (alcKnown).
             A reading that falls due while one is open is made when that one is answered; while
             the level steps up under an SWR fault, the next reading is made
             levelFinding::settleMs after the answer to the last.
             A reading of the tone with an SWR of levelFinding::swrFaultX10 or more is an SWR
             fault (CL-044-14): the tone ends.
             While an SWR fault lasts, the tone starts at the lower of levelFinding::startDb and
             its level on the station's band (CL-044-12), and goes one step up after each reading
             with an SWR value below swrFaultX10, until it has reached that level. At that
             level, the first reading with an SWR value below swrFaultX10 ends the SWR fault and
             its warning; the tone goes on. A level finding ends no SWR fault.
             While an SWR fault lasts, a reading that fails ends the tone (TransmitterRefused
             with swrFaultLasts); at other times it changes nothing but meterReadFailed. */
        require 'CL-044-14' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-029'> 'A tune under an SWR fault' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def TuneCourse {
            enum clean; enum faultAgain; enum tuneReadingFails; enum readingFailsUnderFault;
        }
        enum def DueWhileOpen {
            enum notDue;
            enum due {
                doc /* A reading falls due while one is open: a Hamlib call of the last reading
                       hangs past the end of that reading. */
            }
        }
        enum def BandLevelAtTune { enum aboveStart; enum belowStart; }
        in faultPresent : Boolean default false { ref :> transmitterTwin.warnings; }
        in tuneCourse : TuneCourse default TuneCourse::clean { ref :> transmitterTwin.meters; }
        assert constraint underFault {
            faultPresent or (tuneCourse != TuneCourse::faultAgain
                and tuneCourse != TuneCourse::readingFailsUnderFault) }
        in bandLevelAtTune : BandLevelAtTune default BandLevelAtTune::aboveStart {
            ref :> transmitterTwin.audioDrives; ref :> transmitterTwin.tuneLevels; }
        assert constraint belowStartUnderFault {
            faultPresent or bandLevelAtTune != BandLevelAtTune::belowStart }
        in dueWhileOpen : DueWhileOpen default DueWhileOpen::notDue {
            ref :> transmitterTwin.meters; }
        objective { verify 'CL-044-21'; }
    }

    requirement <'CL-008-11'> 'The station\'s band chosen and held' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* When the operator chooses a band for a station, or one working frequency of a band,
             its slice twin MUST make the dial frequency of that band for the station's
             OperatingMode, or the working frequency chosen, its desired dial frequency at once,
             unless it refuses the choice, and keep its slice there;
             when the OperatingMode changes, it moves the dial on the band; and while the shack
             runs it MUST give the band of its station: the band taken up at the shack's start
             until the operator chooses one, then the band chosen (band, desiredDialFrequency).
             At the shack's start the slice twin takes up as the station's band the band the
             StationRecord of its letter keeps (stationRecords), else 20m, and its dial frequency
             for the station's OperatingMode as its desired dial frequency ('CL-045-01'); a band
             without a dial frequency for that OperatingMode gives the first band of bandOffers
             with its dial frequency, and none while no band is offered. A working frequency
             chosen is not kept over a new start: the StationRecord keeps the band alone. A
             station whose slice is gone and attached again keeps its band and its desired dial
             frequency; nothing is taken up again.
             The dial frequency of a band for an OperatingMode is, among the working frequencies of
             that OperatingMode on that band in the shack's working frequencies
             (workingFrequencies), the one that WSJT-X's default working frequencies mark
             preferred, else the first. A working frequency is so marked where its OperatingMode
             and its dial frequency are those of a row of default_frequency_list marked preferred;
             the operator marks none.
             A ChooseBand chooses the working frequency it names (dialFrequency) or, where it names
             none, the dial frequency of its band. It is refused, and nothing changes but
             bandRefusal, with the first of these that applies, in this order, and the order
             counts, the first three by 'CL-119-09': autoOn while Auto is on at the station
             (stationPort); qsoActive while the station's QSO is active (stationPort); onAir
             while a transmission, a Tune or a level finding is on at the station: from the moment
             the transmitter twin takes a request of the station for the transmitter
             (RequestTransmitter), its Tune check included, until the transmitter is released or
             the request is refused or given back (transmitterRequested), and while the radio may be
             keyed for the station (transmitterKeyed); noWorkingFrequency when that band has no
             working frequency for the station's OperatingMode, or the dialFrequency named is, to
             the Hz, none of that OperatingMode on that band;
             outsideRadio when the frequency chosen lies outside the radio's dial range while there
             is one (dialRange) or, while the radio names transmit ranges (txRanges), outside all
             of them. Each of the first three can apply with any later one, and the first decides;
             noWorkingFrequency leaves no frequency to check, so the last two cannot both apply.
             bandRefusal names the refusal of the last ChooseBand.
             A ChooseBand not refused is taken at once: its band becomes the band and the frequency
             chosen desiredDialFrequency, which the slice twin sets (CL-044-10), and it gives
             the station the band (stationPort). A ChooseBand taken while the link is missing is
             set when the link is back. A choice of another working frequency on the band the
             station has is a ChooseBand like any other; the band stays, so nothing kept per band
             changes and the station's StationRecord is not updated.
             When the station's OperatingMode changes, the slice twin makes the dial frequency of
             the new OperatingMode on the band its desired dial frequency at once, whatever
             working frequency was chosen before; without one on that band it keeps the desired
             dial frequency it has, as WSJT-X does.
             Only the shack moves the dial: a dial frequency a poll reads that differs from
             desiredDialFrequency, turned at the radio or set by another program, is set back as
             every other kept value (CL-044-10), also while Auto is on or the station's QSO is
             active; the band, desiredDialFrequency and bandRefusal stay as they are.
             bandOffers: one offer for each working frequency of the station's OperatingMode. The
             bands stand in the order of their first working frequency, the offers of one band
             together: first the dial frequency of the band, then its others in the order of the
             working frequencies. Each has outsideRadio true where its own dialFrequency would be
             refused outsideRadio, and desired true where its band is the station's band and its
             dialFrequency is desiredDialFrequency: at most one is desired, and none while
             desiredDialFrequency is no working frequency of the OperatingMode on that band, as
             after an edit, or on a band without one for a new OperatingMode. bandOffers follows
             each change of the working frequencies, of the OperatingMode, of the radio's ranges,
             of the band and of desiredDialFrequency.
             An edit of the working frequencies moves no dial: it counts at the next ChooseBand,
             change of the OperatingMode, change of the radio settings (as 'CL-005-15' says) or
             start of the program.
             The slice twin gives the controls the band, the dial frequency its slice actually
             has, bandRefusal, bandOffers and what the radio can do over its link
             (radioAbilities, the radio controller's abilities) (bandChoicePort); it gives the
             station the band (stationPort),
             and the transmitter twin takes it as the band of the station ('CL-044-12'). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: models/FrequencyList.cpp, the "
                + "working frequencies, the rows default_frequency_list marks preferred and "
                + "best_working_frequency, which takes the preferred row of a band first; "
                + "MainWindow::switch_mode, the dial kept on a band without a working frequency "
                + "of the new mode; widgets/mainwindow.cpp, the band selector, which lists every "
                + "working frequency (ui->bandComboBox->setModel (m_config.frequencies ()), "
                + "MainWindow::on_bandComboBox_activated)";
        }
        @DiffersFromSource {
            what = "WSJT-X takes the dial the rig reports with its band "
                + "(OperatingFrequency::observe, MainWindow::displayDialFrequency); the slice "
                + "twin sets it back ('CL-008-11').";
        }
        @DiffersFromSource {
            what = "WSJT-X refuses a change of the dial only while it transmits or tunes "
                + "(MainWindow::nominalFrequencyChangeAllowed); the slice twin refuses a band "
                + "also while Auto is on or the station's QSO is active ('CL-008-11').";
        }
        @DiffersFromSource {
            what = "WSJT-X's operator marks a working frequency Preferred for Band/Mode; the "
                + "slice twin takes the rows WSJT-X's default working frequencies mark, and the "
                + "operator marks none ('CL-008-11').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-008'> 'The station\'s band taken up and chosen' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        @CaseLevel { level = 1; }
        enum def BandSource {
            enum chosen; enum kept; enum noRecord; enum keptWithoutFrequency; enum noneOffered;
            enum dialSetBack {
                doc /* A poll reads a dial inside a band other than the station's while Auto is on
                       and the QSO is active: the dial is set back, and the band and
                       desiredDialFrequency stay. */
            }
        }
        enum def DialRow {
            enum preferredFirst {
                doc /* The band's first working frequency of the OperatingMode is marked preferred.
                       */
            }
            enum preferredLater {
                doc /* The band has two working frequencies of the OperatingMode, the first not
                       marked preferred and the second marked: the second is the dial frequency. */
            }
            enum nonePreferred {
                doc /* The band has two working frequencies of the OperatingMode, neither marked
                       preferred: the first is the dial frequency. */
            }
            enum otherChosen {
                doc /* The band has two working frequencies of the OperatingMode, and the ChooseBand
                       names the one that is not the band's dial frequency: it becomes
                       desiredDialFrequency, the radio is set to it, and a dial turned away is set
                       back to it. */
            }
        }
        enum def ChoiceTrigger {
            enum chooseBand; enum operatingModeChanged;
            enum workingFrequenciesEdited {
                doc /* The working frequency of the station's band is edited: bandOffers follows at
                       once, and desiredDialFrequency stays until the band is chosen again. */
            }
        }
        enum def ChosenAt { enum linkPresent; enum linkMissing; }
        enum def ChoiceRefusal {
            enum notRefused; enum autoOn; enum qsoActive; enum onAir;
            enum onAirBeforeKey {
                doc /* The ChooseBand comes after the transmitter twin has taken the station's
                       request for the transmitter and before the key command goes out: it is
                       refused with onAir. */
            }
            enum noWorkingFrequency; enum outsideRadio;
        }
        enum def OfferedBand {
            enum insideRadio; enum outsideRadio;
            enum noRanges {
                doc /* The radio names neither a receive range nor a transmit range: dialRange is
                       absent, and no working frequency is refused for it. */
            }
            enum severalOffers {
                doc /* The station's band has two offers: its preferred working frequency, the later
                       one of the working frequencies, lies inside the radio's ranges and stands
                       first with outsideRadio false; the other lies outside them and stands after
                       it with outsideRadio true; the first is the desired one; its run: dialRow
                       preferredLater. */
            }
        }
        in source : BandSource default BandSource::chosen {
            ref :> sliceTwin.stationRecords; ref :> sliceTwin.actualDialFrequency;
            ref :> sliceTwin.band; ref :> sliceTwin.desiredDialFrequency;
            ref :> sliceTwin.stationPort.autoOn; ref :> sliceTwin.stationPort.qsoActive; }
        in dialRow : DialRow default DialRow::preferredFirst {
            ref :> sliceTwin.workingFrequencies; ref :> sliceTwin.desiredDialFrequency;
            ref :> sliceTwin.actualDialFrequency; ref :> sliceTwin.bandChoicePort.chooseBand; }
        in trigger : ChoiceTrigger default ChoiceTrigger::chooseBand {
            ref :> sliceTwin.bandChoicePort.chooseBand;
            ref :> sliceTwin.stationPort.operatingMode; ref :> sliceTwin.workingFrequencies; }
        in chosenAt : ChosenAt default ChosenAt::linkPresent {
            ref :> sliceTwin.desiredDialFrequency; }
        in refusal : ChoiceRefusal default ChoiceRefusal::notRefused {
            ref :> sliceTwin.stationPort.autoOn; ref :> sliceTwin.transmitterKeyed;
            ref :> sliceTwin.transmitterRequested; ref :> sliceTwin.workingFrequencies;
            ref :> sliceTwin.bandChoicePort.bandRefusal; }
        in offered : OfferedBand default OfferedBand::insideRadio {
            ref :> sliceTwin.bandOffers; ref :> sliceTwin.dialRange;
            ref :> sliceTwin.txRanges; }
        objective { verify 'CL-008-11'; }
    }

    requirement <'CL-005-15'> 'The radio given the wanted dial' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* When the shack comes into service and at each change of the radio settings
             ('CL-005-02') after that, the slice twin MUST give the radio its desired dial
             frequency on its station's band
             (desiredDialFrequency) before its slice is live, for a
             FlexRadio and for a radio over CAT alike, and not take the dial the radio has then as
             the station's band.
             The band is the one taken up at the shack's start or chosen since, and at the program's
             start the desired dial frequency is the one taken up with it ('CL-008-11'). A change
             of the radio settings changes neither the band nor the OperatingMode, and keeps
             desiredDialFrequency while it is still a working
             frequency of the OperatingMode on the band, so that the station does not leave the
             frequency chosen, also when an edit has added a preferred one; else it becomes the
             dial frequency of the band as the working frequencies give it then. While the station
             has no band, or its band no dial frequency for the OperatingMode, the slice twin keeps
             the desired dial frequency it has, as at a change of the OperatingMode.
             On a FlexRadio each slice of the shack is opened and brought to that dial frequency
             in the session's setup, before it is live (CL-013-02, steps 7, 11 and 12). On a radio
             over CAT the first poll of the new link sets the dial to it (CL-044-10), and a slice
             that is not live becomes live when that poll has ended (CL-008-06), not already when
             the dial is given; one that stayed live over a missing link stays so (CL-008-04). A
             dial the radio had before is set back as any difference. Giving the dial keys nothing
             ('CL-005-09'). */
        require 'CL-008-11' { in :>> sliceTwin = sliceTwin; }
        require 'CL-044-10' { in :>> radioController = sliceTwin.that as RadioController; }
        @DiffersFromSource {
            what = "WSJT-X follows the rig's dial at its start and takes its band from it; the "
                + "slice twin gives the radio the dial of the band and OperatingMode its station "
                + "kept ('CL-005-15').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-013'> 'The wanted dial given to the radio' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        @CaseLevel { level = 1; }
        enum def RadioKind { enum cat; enum flexRadio; }
        enum def StartMoment {
            enum programStart;
            enum radioSettingsChanged {
                doc /* The working frequency of the station's band is edited, so that the one before
                       is none any more, and then the radio settings change: the radio gets the
                       edited dial frequency. */
            }
            enum otherChosenThenSettings {
                doc /* A working frequency that is not the band's dial frequency is chosen, and then
                       the radio settings change: the radio gets the chosen one. */
            }
        }
        enum def DialBefore { enum wanted; enum otherBand; enum noBand; }
        in radioKind : RadioKind default RadioKind::flexRadio {
            ref :> sliceTwin.desiredDialFrequency; }
        in startMoment : StartMoment default StartMoment::programStart {
            ref :> sliceTwin.stationRecords; ref :> sliceTwin.band;
            ref :> sliceTwin.workingFrequencies; ref :> sliceTwin.bandChoicePort.chooseBand; }
        in dialBefore : DialBefore default DialBefore::otherBand {
            ref :> sliceTwin.actualDialFrequency; ref :> sliceTwin.sliceLive; }
        objective { verify 'CL-005-15'; }
    }

    requirement <'CL-008-14'> 'The input AudioEndpoint opened' {
        subject link : WsjtRustRadioController::SliceAudioLink;
        doc /* For a radio through CAT, the receiveAudio connection MUST open the input
             AudioEndpoint the settings name (inputAudioEndpoint of its slice twin), by its id and
             by nothing else, and give its buffers to the slice twin as AudioPackets until the
             AudioEndpoint is lost or closed, the radio settings change ('CL-005-02') or the shack
             ends.
             The answer to an opening comes when the AudioEndpoint has opened or has failed to
             open, however long that takes. An opened AudioEndpoint gives its format: a rate of
             44100 or 48000 Hz, one or two channels.
             An AudioEndpoint whose format has another rate, another number of channels or an
             encoding the SoundDevice does not take is not opened: its format is refused. Every
             other AudioEndpoint that does not open is missing. One that fails or disappears
             while open is missing. One that gives no buffers and does not fail stays open,
             however long; its next buffer is taken when it comes.
             A lost or closed AudioEndpoint is released: no packet of it follows.
             A buffer without frames gives no packet and marks no loss.
             A packet carries the samples of every channel of its frames on full scale 1, a zero
             for each when the AudioEndpoint marks it silent. Its first frame is the
             AudioEndpoint's position of the buffer; its arrival time is the AudioEndpoint's
             time of it, put on the time of day the shack time gives the slice twin, the shack's
             end of this connection (sliceTwinTimePort), absent where the AudioEndpoint marks
             that time as wrong; it keeps the AudioEndpoint's marks silent and discontinuity
             (AudioPacket). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-002-002'> 'An input AudioEndpoint opened by its id' {
        subject link : WsjtRustRadioController::SliceAudioLink;
        in ref sliceTwin : WsjtRustRadioController::SliceTwin;
        @CaseLevel { level = 3; }
        enum def SampleEncoding { enum float32; enum pcm16; enum pcm24; enum pcm32; }
        enum def BuffersGiven {
            enum steady;
            enum paused {
                doc /* No buffer comes for a while: the AudioEndpoint stays open, audioCondition
                       stays audioRunning, and the next buffer is taken. */
            }
        }
        enum def CloseAt { enum noClose; enum whileOpening; enum whileOpen; }
        in encoding : SampleEncoding default SampleEncoding::float32 { ref :> link; }
        in markedSilent : Boolean default false { ref :> link.slice.audioPacket.silent; }
        in timestampError : Boolean default false { ref :> link.slice.audioPacket.arrivalTimeMs; }
        in discontinuity : Boolean default false { ref :> link.slice.audioPacket.discontinuity; }
        in buffers : BuffersGiven default BuffersGiven::steady {
            ref :> link.slice.audioPacket; ref :> sliceTwin.audioCondition; }
        in closeAt : CloseAt default CloseAt::noClose {
            ref :> sliceTwin.inputAudioEndpoint; }
        assert constraint noBufferBeforeOpen {
            closeAt != CloseAt::whileOpening or (not markedSilent and not timestampError
                and not discontinuity and buffers == BuffersGiven::steady) }
        objective { verify 'CL-008-14'; }
    }

    requirement <'CL-008-08'> 'The slice audio kept coming' {
        subject link : WsjtRustRadioController::SliceAudioLink;
        doc /* While the shack is in service and has a radio (noRadio false), the receiveAudio
             connection MUST keep the audio of its slice coming to the slice twin: on a radio
             through CAT from the input AudioEndpoint the settings name (CL-008-14), on a
             FlexRadio from the slice's DAX receive stream (CL-013-06); the slice twin gives at
             every moment the condition of its AudioEndpoint or stream (audioCondition), and
             gives receive audio exactly while that is audioRunning and the slice is live
             (SliceAudioPort::audioReady, sliceLive).
             An input AudioEndpoint that is missing, at its opening or while it runs, is opened
             again by itself after the wait of reopenWait, without end (audioMissing); it halts
             nothing: meanwhile no transmission, Tune or level finding starts (audioInputMissing,
             CL-009-09), and one that runs goes on to its end.
             A format refused (CL-008-14) is an error that trying again cannot cure
             (audioRefused): the radio controller has the fault linkError and reports a cause of
             the emergency halt (HaltCause::radioError, CL-009-09), and the AudioEndpoint is
             opened again only at a Tune check of the radio (CL-009-11), at a change of the
             settings that names an input AudioEndpoint, the same one too, or at a change of the
             radio settings ('CL-005-02'), at which it is closed (CL-008-14).
             A change of inputAudioEndpoint closes the AudioEndpoint in use and opens the one
             named; with none named nothing is open and no audio comes (noAudioEndpoint). A
             change that names the AudioEndpoint in use changes nothing while it runs. An answer
             to an opening sent before a change counts for none.
             On a FlexRadio the audio comes while the session of the cat connection gives the
             slice's stream (CL-013-01); no AudioEndpoint is taken.
             audioCondition is at every moment the first of these that applies: noAudioEndpoint
             while the settings name a radio through CAT and no input AudioEndpoint; audioRefused
             from a refusal of the format until the radio settings change or the AudioEndpoint's
             next opening begins; audioOpening from when an opening begins and while it is under
             way; audioRunning while the input AudioEndpoint is open, also when it gives no
             buffers (CL-008-14), or while the FlexRadio's session gives the slice's stream;
             audioMissing at every other moment: in the wait between two openings, before the
             shack is in service, while noRadio is true, while the radio controller is closing
             and no stream is given any more, on a FlexRadio without a session, and for a slice
             without a DAX channel (CL-013-02, step 8).
             No part switches the audio on or off: it follows from the settings and from the
             carrier. */
        require 'CL-008-14' { in :>> link = link; }
        require 'CL-013-06' { in :>> link = link; }
        @DiffersFromSource {
            what = "After an error of the input AudioEndpoint WSJT-X opens it no more until "
                + "settings are accepted (Configuration::invalidate_audio_input_device, "
                + "MainWindow::showSoundInError); the shack opens a missing one again by itself, "
                + "and one with an error that trying again cannot cure at a Tune check or a "
                + "change of the settings ('CL-008-08').";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: accepted settings restart the input "
                + "only when its AudioEndpoint changed (Configuration::impl::accept, "
                + "MainWindow::on_actionSettings_triggered, SoundInput::start)";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-002-003'> 'The slice audio\'s condition, its loss and its reopening' {
        subject link : WsjtRustRadioController::SliceAudioLink;
        in ref sliceTwin : WsjtRustRadioController::SliceTwin;
        @CaseLevel { level = 1; }
        enum def AudioSource { enum soundDevice; enum daxStream; enum noSource; }
        enum def AudioEndpointChange {
            enum noChange; enum otherWhileRunning; enum noneWhileRunning; enum otherWhileOpening;
            enum noneWhileOpening; enum otherWhileMissing; enum noneWhileMissing;
        }
        enum def AudioFault { enum noFault; enum missing; enum formatRefused; }
        enum def Attempt {
            enum noAttempt;
            enum tuneCheck {
                doc /* The format was refused; at a Tune check the AudioEndpoint is opened again and
                       opens now, audio comes, and linkError has ended; its run: fault
                       formatRefused. */
            }
            enum sameNamedAgain {
                doc /* The format was refused; the same AudioEndpoint is named again, is opened
                       again and opens now, audio comes, and linkError has ended; its run: fault
                       formatRefused. */
            }
            enum radioSettingsChanged {
                doc /* The radio settings change after the format was refused: the AudioEndpoint is
                       opened again; its run: fault formatRefused. */
            }
        }
        in source : AudioSource default AudioSource::soundDevice {
            ref :> link; ref :> sliceTwin.inputAudioEndpoint; }
        in change : AudioEndpointChange default AudioEndpointChange::noChange {
            ref :> sliceTwin.inputAudioEndpoint; }
        in fault : AudioFault default AudioFault::noFault {
            ref :> sliceTwin.audioCondition; }
        in attempt : Attempt default Attempt::noAttempt {
            ref :> sliceTwin.audioCondition; ref :> sliceTwin.inputAudioEndpoint; }
        assert constraint changeOnSoundDevice {
            source == AudioSource::soundDevice
                or (change == AudioEndpointChange::noChange and attempt == Attempt::noAttempt) }
        objective { verify 'CL-008-08'; }
    }

    requirement <'CL-013-06'> 'The DAX receive stream given to the slice twin' {
        subject link : WsjtRustRadioController::SliceAudioLink;
        doc /* From each setup of a session (CL-013-02) to its end, on a FlexRadio the
             receiveAudio connection MUST give the slice twin its slice's DAX receive stream as
             AudioPackets of the form the input AudioEndpoint gives (CL-008-14), with every loss
             it can tell from the count or from a pause marked; the slice twin gives whether the
             stream is there (audioCondition) (streamIntake).
             It takes only the session's own streams (CL-013-04) and one format: two channels of
             32-bit float at 24 kHz; a packet of another format is dropped. Each frame stands
             twice in the packet given, one after the other, so that the packets come at
             StreamIntake::rateHz.
             The packets are given in the order of their count, 0 to 15 and round again. A packet
             one to eight places after the newest is new; a missing one is given up when
             reorderPackets packets wait behind it, and each turn given up becomes a silent
             packet of the same length. A late packet and one that comes twice are dropped.
             After a pause of more than unknownGapMs what waits is given first, the count starts
             over, and the next packet is marked a discontinuity, so that its arrival time tells
             the slice twin the length of the loss (CL-008-02); this goes before the rule of
             eight, and the order counts. After eight or more lost in a row without such a pause,
             the next are dropped as late until the count has come round. The first packet of a
             session that follows a lost one is marked a discontinuity too.
             The first frame counts every frame given and runs on from one session to the next.
             The arrival time is the time at which the first stream packet in or after the packet
             came, on the time of day the shack time gives the slice twin (sliceTwinTimePort), less
             the length of the frames before its end; without such a time, that of the packet
             before plus this one's length, and absent without one before. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-023-001'> 'The DAX receive stream in order, with its losses' {
        subject link : WsjtRustRadioController::SliceAudioLink;
        @CaseLevel { level = 3; }
        enum def StreamArrival {
            enum inOrder; enum swappedWithinDepth; enum lostBeyondDepth; enum lostEightInRow;
            enum pause;
        }
        enum def StreamMoment { enum readySession; enum afterLostSession; }
        in arrival : StreamArrival default StreamArrival::inOrder { ref :> link.slice.audioPacket; }
        in moment : StreamMoment default StreamMoment::readySession {
            ref :> link.slice.audioPacket.discontinuity; }
        objective { verify 'CL-013-06'; }
    }

    requirement <'CL-009-08'> 'The output AudioEndpoint opened' {
        subject link : WsjtRustRadioController::TransmitterAudioLink;
        doc /* For a radio through CAT, the transmitAudio connection MUST open the output
             AudioEndpoint the settings name (outputAudioEndpoint of the transmitter twin), by
             its id and by nothing else, and write the frames the transmitter twin plays to it in
             its encoding, until it is lost or closed, the radio settings change ('CL-005-02') or
             the shack ends (outputLimits).
             An AudioEndpoint whose rate is not OutputLimits::sampleRateHz, or whose format has
             no one or two channels or an encoding the SoundDevice does not take, is not opened:
             its format is refused. Every other AudioEndpoint that does not open, also one not
             open within openMaxMs, is missing.
             An AudioEndpoint is lost when it fails or disappears while open, and, while a
             waveform or a tone plays (CL-009-15), when it has played no frame for longer than
             stallMs, also while the frames come late; outside them the stall does not count.
             A lost AudioEndpoint, and one that opens only after openMaxMs, is released: the
             frames written and not played are dropped and nothing more is written, so nothing
             of it plays after. A close releases it in the same way.
             The AudioEndpoint plays the frames in their order; one that has played every frame
             before the next come plays silence until they come. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-008-006'> 'An output AudioEndpoint opened by its id' {
        subject link : WsjtRustRadioController::TransmitterAudioLink;
        in ref transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 3; }
        enum def SampleEncoding { enum float32; enum pcm16; enum pcm24; enum pcm32; }
        enum def FramesGiven { enum inTime; enum late; }
        enum def FramesOf { enum waveformFrames; enum silence; }
        enum def CloseAt { enum noClose; enum whileOpening; enum whileOpen; }
        in encoding : SampleEncoding default SampleEncoding::float32 { ref :> link; }
        in given : FramesGiven default FramesGiven::inTime {
            ref :> link.transmitterTwin.audioFrames; }
        in framesOf : FramesOf default FramesOf::waveformFrames {
            ref :> link.transmitterTwin.audioFrames; }
        in closeAt : CloseAt default CloseAt::noClose {
            ref :> transmitterTwin.outputAudioEndpoint; }
        assert constraint noFramePlayedBeforeOpen {
            closeAt != CloseAt::whileOpening
                or (given == FramesGiven::inTime and framesOf == FramesOf::waveformFrames) }
        objective { verify 'CL-009-08'; }
    }

    requirement <'CL-009-14'> 'The output AudioEndpoint kept open' {
        subject link : WsjtRustRadioController::TransmitterAudioLink;
        doc /* While the shack is in service with a radio through CAT, the transmitAudio connection
             MUST keep the output AudioEndpoint the settings name (outputAudioEndpoint) open, so
             that the transmitter twin knows at every moment whether it can play, and open the
             AudioEndpoint again by itself after it goes missing or is lost, after the wait of
             reopenWait, without end; it halts nothing, and meanwhile the transmitter twin
             refuses the transmitter (radioNotReady linkMissing, CL-009-09).
             A format refused is an error that trying again cannot cure: the transmitter twin has
             the fault linkError and the radio controller reports a cause of the emergency halt
             (HaltCause::radioError, CL-009-09); the AudioEndpoint is opened again only at a Tune
             check of the radio (CL-009-11), at a change of the settings that names an output
             AudioEndpoint, the same one too, or at a change of the radio settings ('CL-005-02'),
             at which it is closed (CL-009-08).
             A change of outputAudioEndpoint closes the AudioEndpoint in use and opens the one
             named; with none named nothing is open, which is no fault and no halt, and the
             transmitter twin refuses the transmitter (radioNotReady linkMissing). A change that
             names the AudioEndpoint in use changes nothing while it is open. An answer to an
             opening sent before a change counts for none. An end by a change is no failure of
             the AudioEndpoint.
             No part switches the output on or off: it follows from the settings and from the
             AudioEndpoint. */
        @DiffersFromSource {
            what = "WSJT-X opens its output AudioEndpoint at each transmission and each Tune "
                + "and closes it after (Modulator::start, SoundOutput::restart, "
                + "Modulator::close); the shack keeps it open while it runs, so that a lost one "
                + "shows when it is lost ('CL-009-14').";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: accepted settings take up the "
                + "output AudioEndpoint only when it changed (Configuration::impl::accept)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-008-007'> 'The output AudioEndpoint\'s state, its loss and its reopening' {
        subject link : WsjtRustRadioController::TransmitterAudioLink;
        in ref transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 1; }
        enum def AudioEndpointChange {
            enum noChange; enum otherWhileOpen; enum noneWhileOpen; enum otherWhileOpening;
            enum noneWhileOpening; enum otherWhileMissing; enum noneWhileMissing;
        }
        enum def Attempt {
            enum noAttempt;
            enum tuneCheck {
                doc /* After the format was refused, at a Tune check the AudioEndpoint is opened
                       again and opens now, and linkError has ended. */
            }
            enum sameNamedAgain {
                doc /* After the format was refused the same AudioEndpoint is named again: it is
                       opened again and opens now, and linkError has ended. */
            }
            enum radioSettingsChanged {
                doc /* The radio settings change after the format was refused: the AudioEndpoint is
                       opened again. */
            }
        }
        in outputNamed : Boolean default true {
            ref :> transmitterTwin.outputAudioEndpoint; }
        in change : AudioEndpointChange default AudioEndpointChange::noChange {
            ref :> transmitterTwin.outputAudioEndpoint; }
        in attempt : Attempt default Attempt::noAttempt {
            ref :> transmitterTwin.transmitterSlicePort.requestTransmitter;
            ref :> transmitterTwin.outputAudioEndpoint; ref :> transmitterTwin.radioNotReady; }
        assert constraint changeOfNamedAudioEndpoint {
            outputNamed or (change == AudioEndpointChange::noChange
                and attempt == Attempt::noAttempt) }
        objective { verify 'CL-009-14'; }
    }

    requirement <'CL-013-01'> 'The session with a FlexRadio' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* While the shack is in service with a FlexRadio, the cat connection MUST keep one
             session at a time with the radio over the FlexRadioAPI, one for the shack, and set
             up a new one by itself after every failure that trying again can cure (SessionEnd,
             sessionLife).
             A session is the control connection of the client and the DAX receive streams set
             up on it. Each attempt is one setup by CL-013-02; it is the radio controller's
             attempt at the radio link, and the waits between attempts are the radio link's
             (CL-008-04). Every session keeps to CL-013-04, sends only the commands of CL-013-05
             and gives each slice's stream by CL-013-06.
             One command is open at a time: the next is sent when the answer to the one before
             has come or SessionLife::stepSeconds have passed; an answer that comes later is
             passed over.
             A ready session ends with transportLost when the control connection ends, with
             protocolError when the radio sends what the cat connection cannot follow, and with
             resourceLost when the radio stops reporting a stream of the session under its
             handle. Every end of an attempt or a session closes the control connection; the
             radio then removes the client with its streams. Every end but by an error that
             trying again cannot cure is a radio link that goes missing (CL-008-04).
             incompatibleAPI and protocolError are errors that trying again cannot cure: the
             fault linkError and a cause of the emergency halt (HaltCause::radioError,
             CL-009-09); the next attempt begins only at a Tune check of the radio (CL-009-11) or
             at a change of the radio settings.
             At a change of the radio settings and at the shack's end the shack's slices and then
             the control connection are closed (CL-008-04). */
        require 'CL-013-02' { in :>> link = link; }
        require 'CL-013-04' { in :>> link = link; }
        require 'CL-013-05' { in :>> link = link; }
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-013-05'> 'Receive only' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* In each session, from its first command to its end, the cat connection MUST send a
             FlexRadio only the commands of its receive session, so that nothing it sends keys
             the radio or changes what another client has. The one datagram it sends is the
             registration; to find a radio it sends nothing. No end of an attempt or a session
             keys the radio. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-023-002'> 'The session kept by itself' {
        subject link : WsjtRustRadioController::CatLink;
        in ref radioController : WsjtRustRadioController::RadioController;
        @CaseLevel { level = 3; }
        enum def EndMoment { enum ready; enum connecting; enum waiting; }
        enum def FailuresBefore { enum noFailure; enum one; enum toMax; enum readyBetween; }
        enum def FailureCure { enum byRetry; enum byTuneCheck; enum bySettingsChange; }
        in endAt : EndMoment default EndMoment::ready { ref :> radioController.linkClosed; }
        in before : FailuresBefore default FailuresBefore::noFailure {
            ref :> radioController.retryAfterMs; }
        in cure : FailureCure default FailureCure::byRetry {
            ref :> radioController.transmitterTwin.transmitterSlicePort.requestTransmitter;
            ref :> radioController.settingsPort.flexRadioAddress; }
        objective { verify 'CL-013-01'; verify 'CL-013-05'; }
    }

    requirement <'CL-013-02'> 'A session set up from the settings' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* For each attempt on a FlexRadio the cat connection MUST set up the session from the
             settings, with the shack's one FlexRadio where it speaks SessionLife::admittedVersion
             of the API, bind it to the GUIClient the settings name, open the shack's slices up to
             the slice count, each attached to the station of the letter the radio gives it, take
             a DAX channel and a stream only where the radio shows them free or the session's
             own, and bring each slice of the shack to what its slice twin keeps, until the
             session is ready or the attempt ends with its failure (SessionEnd).
             The steps follow in this order, and the order counts. A refused command ends the
             attempt with radioRefused where no other failure is named; an answer, a greeting or
             an awaited status that does not come within stepSeconds ends it with timeout.
             1. With flexRadioAddress the radio at that address is chosen at once. Without it
             the cat connection listens for announcements for listenSeconds at
             flexDiscoveryAddress, or on every address of the PC at the source's port, and
             chooses the one radio it heard that takes a client; it fails with
             discoveryUnavailable when it could not listen, radioNotFound when it heard none,
             severalRadios when it heard more than one, capacityClients when the one takes no
             client.
             2. The control connection opens within stepSeconds (transportLost) and the greeting
             is read.
             3. Another version than admittedVersion ends the attempt with incompatibleAPI
             before the first command.
             4. With a saved address the radio's facts come from its info; an info refused or
             not answered leaves them empty, and the attempt goes on.
             5. The clients are read, and the session binds to a GUIClient: the one whose station
             name is guiClient, else the only GUIClient; with none, and with several of which
             none is named, it stays unbound.
             6. The slices and the DAX channels are read. The shack's slices from before the
             attempt that the radio still has, known by their letters, are the shack's again;
             one it does not have is lost from outside (CL-008-04).
             7. Slices are opened, one at a time, for the GUIClient bound or unbound, until the
             shack's slices and its lost slices not answered yet (slicesLost) are as many as the
             slice count, at most slicesOffered (CL-008-04). The radio gives each its letter, and
             it is attached to the station of that letter. A slice the radio does not open ends no
             attempt: the session goes on with the slices it has.
             8. Each slice of the shack without a DAX channel gets the lowest DAX channel no
             slice uses; while none is free it gets none, and no audio comes from it.
             9. The stream's UDP port is given, without an address; with a saved address a
             registration goes from that port at once and every keepAliveSeconds while ready,
             to flexRegisterPort or to the radio's two registration ports.
             10. A DAX receive stream is made for the DAX channel of each slice of the shack; it
             is the session's when the radio shows it under its handle.
             11. Each slice of the shack is brought to the dial frequency and the RadioMode its
             slice twin keeps (CL-013-07).
             12. The session is ready; each slice of the shack is live (sliceLive). */
        require 'CL-013-07' { in :>> link = link; }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-023-003'> 'A session set up on a shared radio' {
        subject link : WsjtRustRadioController::CatLink;
        in ref radioController : WsjtRustRadioController::RadioController;
        @CaseLevel { level = 3; }
        enum def RadioPath {
            enum discovered; enum discoveredAt; enum saved; enum savedWithPort; enum severalHeard;
        }
        enum def OtherClients { enum noOther; enum otherClient; enum earlierSession; }
        enum def GUIClientThere {
            enum namedThere; enum onlyOne; enum noneThere; enum severalUnnamed;
        }
        enum def SlicesBefore { enum noneBefore; enum stillThere; enum goneAtRadio; }
        in path : RadioPath default RadioPath::discovered {
            ref :> radioController.settingsPort.flexRadioAddress;
            ref :> radioController.settingsPort.flexDiscoveryAddress;
            ref :> radioController.settingsPort.flexRegisterPort; }
        in others : OtherClients default OtherClients::noOther {
            ref :> link.radio.slices; ref :> radioController.sliceTwins.attached; }
        in guiClientThere : GUIClientThere default GUIClientThere::onlyOne {
            ref :> radioController.settingsPort.guiClient; }
        in slicesBefore : SlicesBefore default SlicesBefore::noneBefore {
            ref :> radioController.sliceTwins.attached;
            ref :> radioController.radioControllerPort.slicesLost; }
        in sliceRefused : Boolean default false {
            ref :> radioController.settingsPort.sliceCount; ref :> link.radio.slices; }
        in daxChannelFree : Boolean default true {
            ref :> radioController.sliceTwins.audioCondition; }
        objective { verify 'CL-013-02'; verify 'CL-013-04'; }
    }

    requirement <'CL-013-04'> 'Only the shack\'s slices and streams on a shared radio' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* In each session the cat connection MUST open, change and close only the slices of
             the shack on a FlexRadio, the slices attached to its stations, and take samples only
             from the streams the session made, each as long as the radio reports it so under the
             handles of that session.
             A handle and a stream identity of an earlier session count for nothing; a slice of
             the shack is known again by its letter alone (CL-013-02). A stream packet is taken
             when it comes from the session's radio and carries the identity of one of its
             streams; every other datagram at the stream's port is dropped. What another client
             has stays as it is. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-013-07'> 'Tuning a slice of the shack' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* On each dial frequency or RadioMode a slice twin sets on a FlexRadio (CL-044-10),
             and at each setup (CL-013-02 step 11), the cat connection MUST bring the slice to it
             and confirm it only when the radio's own status of that slice shows it.
             The mode and the frequency as the radio last reported them are compared with
             SliceMode::sliceMode and the frequency asked; only what differs is written, and the
             slices' status is asked again after a write. The setting is confirmed when a status
             of the slice shows the frequency with sliceMode within stepSeconds; with nothing to
             write at once. A slice changed by another client is set back so.
             A setting that fails ends as 'CL-044-09' says: with rejected when the radio refuses a
             command, and with readbackMismatch when no such status comes within stepSeconds; the
             session stays ready after both. The end of the session is a link that goes missing
             (CL-008-04), and no fault. In a setup each of the three ends the attempt. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-023-008'> 'Tuning a slice' {
        subject link : WsjtRustRadioController::CatLink;
        @CaseLevel { level = 3; }
        enum def SliceBefore {
            enum otherFrequency; enum sameFrequency; enum otherSliceMode;
            enum otherSliceModeSameFrequency; enum changedByOtherClient;
        }
        enum def TuningEnd {
            enum confirmed; enum rejected; enum noStatusInTime; enum sessionEnds;
        }
        in slice : SliceBefore default SliceBefore::otherFrequency {
            ref :> link.radio.slices.dialFrequencyReported;
            ref :> link.radio.slices.radioModeReported; }
        in tuningEnd : TuningEnd default TuningEnd::confirmed {
            ref :> link.radio.slices.dialFrequencySet;
            ref :> link.radio.slices.dialFrequencyReported; }
        objective { verify 'CL-013-07'; }
    }

    requirement <'CL-013-09'> 'Transmitting through a FlexRadio' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* The cat connection MUST carry the key, the release and the check of a FlexRadio's
             transmitter for the transmitter twin, and the transmitAudio connection its audio, so
             that the shack can transmit and make the Tune check on a FlexRadio (CL-009-12). */
        @NotStated {
            what = "how the FlexRadioAPI keys, releases and checks the radio, how the audio of "
                + "the transmitter reaches it, and how the radio is released at every end of a "
                + "session and of the shack; meanwhile the cat connection keys nothing "
                + "(CL-013-05) and reports no keyOverLink among the abilities of a FlexRadio, "
                + "and by that alone (CL-009-09) the transmitter twin, while the link is there, "
                + "refuses each request with cannotKey and the Tune check fails at its first "
                + "step (CL-009-12); 'TC-013-001' waits for this";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-013-001'> 'The transmitter of a FlexRadio keyed, released, checked and fed' {
        subject link : WsjtRustRadioController::CatLink;
        in ref radioController : WsjtRustRadioController::RadioController;
        @CaseLevel { level = 3; }
        enum def FlexCarried { enum key; enum release; enum check; enum audio; }
        in carried : FlexCarried default FlexCarried::key {
            ref :> link.radio.key;
            ref :> link.radio.release;
            ref :> radioController.transmitterTwin.transmissionAudioPort; }
        objective { verify 'CL-013-09'; }
    }

    requirement <'CL-008-06'> 'One CAT exchange at a time' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* While it is carried by CAT, the cat connection MUST carry one CAT exchange at a
             time, each one command of the radio controller to the radio through Hamlib and the
             radio's answer to it, and send the radio nothing but the exchanges of the radio
             controller's twins, of its attempts (CL-008-04) and of its search (CL-044-15).
             Every exchange but one that is unavailable goes out to the radio, and its answer is
             what the radio gives to it after the command went out, never a value Hamlib kept from
             before or assumes.
             A command that comes while an exchange is in work waits for its end and is not
             refused for it. The cat connection repeats no exchange, and has Hamlib repeat none.
             An exchange ends at the first of: the radio's answer; the refusal of this command or
             value by the radio or by Hamlib (rejected); an answer the cat connection cannot
             follow, and every error that has no other end here (protocol); one of its two bounds
             (timeout); Hamlib has no way to ask the radio's model for this value, or to set it on
             it (unavailable). No two of them end one exchange.
             A command the radio has carried out although Hamlib shortened its value counts as
             answered, not as rejected: its readback, where there is one, decides (CL-044-09). A
             reading whose value Hamlib shortened is rejected.
             An exchange that is unavailable sends the radio nothing. It is no failure: it ends no
             link and is no fault; the value is not read again on this link, also that of the
             second VFO, or, where it cannot be set, not kept on it (CL-044-10). But a setting or
             a command that is unavailable counts as rejected for a key, a release, the shift
             before a key (CL-008-13), a dial frequency and split on. A dial frequency that cannot
             be read leaves the radio not found.
             The two bounds, of which the first to come ends the exchange: the radio has not
             answered one of its commands within the time Hamlib gives the radio's model, which is
             never longer than the exchange has from its begin to its latest end; and the exchange
             has not ended by its latest end, which is
             - for a key or a release with its readings what is left of keyingLimits::switchMaxMs;
             - for a meter read what is left of audioDrive::meterReadMaxMs;
             - for an exchange of an attempt (CL-008-04) what is left of linkTimes::connectMaxMs;
             - for the release and for the setting back of a shifted dial that CL-008-09 makes
             before a link is closed keyingLimits::closingReleaseMaxMs, each;
             - for every other one linkTimes::connectMaxMs.
             One call of Hamlib can send the radio several commands, as many as its backend sends
             for that function, that radio and its state. The time Hamlib gives the model bounds
             each of their answers, not the call, so a call can last after the exchange's latest
             end.
             For every close of a serial port, that of a link and that where an attempt or a
             search found no radio alike, and for the release and the setting back of a shifted
             dial before the close of a link, each answer of the radio has
             keyingLimits::closingReleaseMaxMs in place of the time Hamlib gives the model, where
             Hamlib's is longer. An answer that does not come to the close within it ends the
             close, and the port, with its link, is closed all the same (CL-008-04); the latest
             end of the close is what is left of linkTimes::connectMaxMs since it was asked for,
             as CL-008-04 counts it. A close that waits for a call of Hamlib still in work goes
             out at once when that call has returned, also after its latest end has passed, and
             not only with the next attempt.
             An exchange keeps the bounds it was begun with: nothing that arrives meanwhile
             extends or shortens them, the beginning of closing neither.
             Hamlib's call can return after the exchange has ended: what it then returns counts
             for nothing, the next exchange goes out to the radio only when the call has returned,
             and its bounds count from then; a close alone keeps its latest end counted from when
             it was asked for, and each of its answers has closingReleaseMaxMs from when its
             command goes out.
             An exchange in work when the closing begins, whatever it belongs to, still lasts
             until the first of these ends, and the next exchange begins only then. Its outcome
             counts for nothing: it has ended with cancelled, in place of that end.
             Whether an exchange that fails ends the link is one rule for every exchange, by what
             it belongs to and how it ended; a link so ended is a radio link that goes missing
             (CL-008-04):
             - a reading of a poll (CL-008-04), those of the first poll of a new link and its first
             reading of whether the radio transmits too, that ends with rejected, timeout or
             protocol, and a reading of a setting back that ends with timeout or protocol: only the
             failedReadings-th of these in a row ends it, as said below. A setting back is here
             every setting by CL-044-09 but the shift before a key: also that of a new desired
             value (CL-044-10), that of a Tune check (step 4 of CL-009-11) and that of a shifted
             dial after the release (CL-008-13);
             - every other failure of a change (CL-044-09: a setting back, the shift before a key of
             CL-008-13), and a failure of a key and a release (CL-008-09): rejected and
             readbackMismatch leave the link as it is; every other one ends it, also a refused
             reading that CL-044-09 or CL-008-09 makes indeterminate;
             - a reading of step 3 of a Tune check (CL-009-11): rejected leaves it as it is; timeout
             and protocol end it;
             - a meter read that fails leaves it as it is (CL-008-17);
             - an exchange on a serial port an attempt (CL-008-04) or the search (CL-044-15) opens
             to ask for the radio has no link to end: a refusal, no answer and protocol leave the
             radio not found on that port at that rate, a serial port that fails leaves it not
             found on that port, and the attempt or the search goes on with the next; the port is
             closed when its asking ends without the radio.
             A link has one row of failed readings, for those of its polls and of its settings back
             together. It begins anew with each link and with each of these readings that is
             answered; nothing else adds to it or ends it, no other exchange, no refused reading of
             a setting back and no reading that is unavailable.
             After a failed reading that counts in this row and leaves the link there, the radio
             controller makes that reading anew, as a new exchange; a refused reading of a setting
             back and a meter reading are not made anew. A failed reading of a poll ends that poll;
             the next poll, at its time (linkTimes::pollMs), makes that reading first and then the
             others that are due. But the first poll of a new link does not end so: at the time of
             the next poll it goes on with that reading and then those it has not made yet, and it
             has ended only when each of its readings has been answered or is unavailable and the
             settings back they began have ended. What CL-005-15, CL-044-09 and CL-044-10 say of
             the first poll, they say of the whole of it, up to this end.
             In a setting back the new reading follows keyingLimits::switchSettleMs after the
             failure, in the same step, also when keyingLimits::switchMaxMs has passed since the
             value was set, and nothing is set a second time for it. What goes out before a reading
             goes out before the new one too: a release before any, and a key before one of a poll
             but the first of a link (CL-008-09).
             Until the new reading the link is there, and the failure itself changes neither
             radioNotReady nor the values last reported; a release confirmed before the new
             reading (CL-008-09) changes them as ever.
             A serial port that fails ends a link at once, whatever exchange is in work, and is
             closed. One that cannot be opened, also because another program has it, is one that
             fails.
             A call of Hamlib that has not returned linkTimes::connectMaxMs after its exchange has
             ended ends a link too, whatever that exchange was.
             In closing (CL-008-04) the end of an exchange ends nothing more: the release and the
             setting back still follow (CL-008-09). Only a serial port that fails, also under the
             exchange in work, ends the link there too. cancelled comes only in closing. */
        @DiffersFromSource {
            what = "WSJT-X takes its rig offline at the first poll that fails "
                + "(PollingTransceiver::handle_timeout); for a reading of a poll that fails, and "
                + "one of a setting back that is not answered or not understood, the radio "
                + "controller ends the link only at the failedReadings-th in a row "
                + "('CL-008-06').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-009-001'> 'The CAT exchanges with the radio' {
        subject link : WsjtRustRadioController::CatLink;
        in ref radioController : WsjtRustRadioController::RadioController;
        @CaseLevel { level = 1; }
        enum def ExchangeOwner {
            enum poll; enum change; enum keyOrRelease; enum meterRead; enum search;
            enum attempt {
                doc /* Less of connectMaxMs is left than the time Hamlib gives the radio's model. */
            }
        }
        enum def ExchangeEnd {
            enum answered;
            enum rejected { doc /* One reading of the poll is refused: the link stays. */ }
            enum protocol { doc /* As rejected, for an answer that is not understood. */ }
            enum timeout {
                doc /* With the owner poll the time Hamlib gives the model ends the exchange, and
                       one such reading leaves the link there. With the owners keyOrRelease (a key,
                       and a release), meterRead and attempt that time is longer than the exchange's
                       latest end: no answer has longer than until that end, and the next command
                       goes out only when Hamlib's call has returned; its runs: owner poll, and
                       owner keyOrRelease, and owner meterRead, and owner attempt. */
            }
            enum callReturnsLate {
                doc /* Hamlib's call returns an answer after the exchange has ended with timeout: it
                       counts for nothing, the link stays, and the command that waits goes out only
                       then; its run: waits true. */
            }
            enum callNeverReturns {
                doc /* Hamlib's call does not return after the exchange has ended with timeout: the
                       link goes missing linkTimes::connectMaxMs after that end. */
            }
            enum unavailable {
                doc /* Hamlib has no way to ask the radio's model for a value of the poll: nothing
                       goes to the radio, the link stays, and the value is not read again. */
            }
            enum cancelled;
            enum portFailed {
                doc /* In the poll the first one ends the link at once; in the search the next
                       serial port is asked; its runs: owner poll, and owner search. */
            }
        }
        enum def FailedReadings {
            enum singleExchange { doc /* One exchange, which ends as ending says. */ }
            enum two { doc /* The link stays; its run: owner poll, ending timeout. */ }
            enum three {
                doc /* The link goes missing, and no fault begins; its run: owner poll, ending
                       timeout. */
            }
            enum answeredBetween {
                doc /* Two readings of the poll fail, the next is answered, and two more fail: the
                       link stays; its run: owner poll, ending timeout. */
            }
        }
        in waits : Boolean default false { ref :> link.radio.slices.dialFrequencySet; }
        in owner : ExchangeOwner default ExchangeOwner::poll {
            ref :> link.radio.slices.dialFrequencySet;
            ref :> link.radio.key; ref :> link.radio.release;
            ref :> link.radio.meters;
            ref :> link.radio.model; ref :> radioController.linkTimes; }
        in ending : ExchangeEnd default ExchangeEnd::answered {
            ref :> radioController.life; ref :> radioController.retryAfterMs; }
        in failedReadings : FailedReadings default FailedReadings::singleExchange {
            doc /* Whether one exchange is looked at or a row of readings of the poll, of which each
                   that fails ends as ending says. */
            ref :> link.failedReadings; ref :> radioController.life; }
        objective { verify 'CL-008-06'; }
    }

    verification <'TC-009-019'> 'The exchanges through Hamlib with the radio' {
        subject link : WsjtRustRadioController::CatLink;
        @CaseLevel { level = 3; }
        enum def ExchangeKind {
            enum poll; enum setting; enum keyAndRelease; enum meterRead; enum search;
        }
        enum def RadioDoes {
            enum answers;
            enum keyNotCarriedOut {
                doc /* The radio takes the key command and does not transmit: it is read as not
                       transmitting, also directly after the command; its run: exchange
                       keyAndRelease. */
            }
            enum dialChangedAtRadio {
                doc /* The dial is changed at the radio directly after a reading: the next reading
                       has the new one. */
            }
            enum noAnswer {
                doc /* The radio answers nothing more: each exchange ends with timeout by its latest
                       end, also while Hamlib's call still runs, and no fault begins. When the link
                       has gone missing (CL-008-06), the close goes out at once when the call in
                       work has returned, with each answer within keyingLimits::closingReleaseMaxMs,
                       and the link is closed within linkTimes::connectMaxMs from when that call has
                       returned. This holds also where the time Hamlib gives the model is above half
                       of linkTimes::connectMaxMs and one call sends the radio several commands. */
            }
        }
        in exchange : ExchangeKind default ExchangeKind::poll {
            ref :> link.radio.slices.dialFrequencyReported;
            ref :> link.radio.slices.dialFrequencySet;
            ref :> link.radio.key; ref :> link.radio.release;
            ref :> link.radio.meters;
            ref :> link.radio.model; }
        in radioDoes : RadioDoes default RadioDoes::answers {
            ref :> link.radio.transmitting; ref :> link.radio.slices.dialFrequencyReported; }
        objective { verify 'CL-008-06'; }
    }

    requirement <'CL-008-21'> 'The radio link log' {
        subject link : WsjtRustRadioController::CatLink;
        @ImplementedIn {
            module = "crates/radiocontroller/src/link/cat.rs; "
                + "crates/shack/src/operating_system.rs";
        }
        doc /* Until the shack has ended, the cat connection MUST have one line in the radio link
             log (radioLinkLog) for each CAT exchange with the radio that fails, which the radio
             controller writes when it has failed: the PC clock's time of day as the shack time
             gives it (timeOfDayMs, sliceTwinTimePort); what was asked: the opening of a serial
             port with its name and rate, the reading of a value, the setting of one and to what, a
             key, a release or a close; and how it ended: rejected, timeout, protocol or a serial
             port that failed (CL-008-06).
             This holds for every exchange of CL-008-06, also for those of an attempt, of the
             search, of a meter reading and before a close: a meter the radio refuses has a line,
             although the reading goes on (CL-008-17). An exchange that is answered, unavailable or
             cancelled has no line, one that is unavailable also where it counts as rejected
             (CL-008-06); a serial port that fails under an exchange in work in closing has one.
             The line is written to fileName in the dataDirectory's folder for it ('CL-005-19'); at
             rotateBytes the file moves to radio-link.1.log in the place of the older one.
             Nothing of it leaves the PC; writing it never makes an exchange wait; a line that
             cannot be written is lost and nothing else changes. */
        @LeftOpen {
            what = "the text form of the line, as long as one line holds the time, what was asked "
                + "and how it ended, and a person can read them";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-009-020'> 'The failed exchanges with the radio logged' {
        subject link : WsjtRustRadioController::CatLink;
        in ref radioController : WsjtRustRadioController::RadioController;
        @CaseLevel { level = 1; }
        enum def LoggedEnd {
            enum timeout; enum rejected; enum protocol; enum portFailed;
            enum answered { doc /* No line is written. */ }
            enum unavailable { doc /* No line is written. */ }
            enum cancelled { doc /* No line is written. */ }
        }
        in exchangeEnd : LoggedEnd default LoggedEnd::timeout {
            ref :> link.radio; ref :> radioController.life;
            ref :> radioController.sliceTwins.sliceTwinTimePort.timeOfDayMs; }
        in rotate : Boolean default false { ref :> link.radioLinkLog.rotateBytes; }
        in lineNotWritten : Boolean default false { ref :> link.radioLinkLog.fileName; }
        objective { verify 'CL-008-21'; }
    }

    requirement <'CL-044-22'> 'The serial ports of the PC' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* For each search for a radio through CAT (CL-044-15), and each attempt that asks
             first at the kept place ('CL-008-04'), the cat connection MUST read the serial ports
             of the shack's PC, each with its name and number, its friendly name, its USB vendor
             and product, its container and its USB parent, and open none for the reading; the
             search and the attempt ask for the radio on these ports only, the search in their
             order after the kept port (serialPorts).
             The container and the USB parent are those RadioPlace defines; a value that cannot
             be read is absent. A port whose name is not COMn with n from 1 to 256 is left out.
             The ports stand in the order of their numbers. Ports that cannot be read give none,
             so the search finds no radio. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-025'> 'The serial ports read, none opened' {
        subject link : WsjtRustRadioController::CatLink;
        @CaseLevel { level = 3; }
        enum def PortLeftOut { enum noneLeftOut; enum notCOMn; }
        in leftOut : PortLeftOut default PortLeftOut::noneLeftOut { ref :> link.serialPorts; }
        in unreadable : Boolean default false { ref :> link.serialPorts; }
        objective { verify 'CL-044-22'; }
    }

    requirement <'CL-044-24'> 'Where the radio is attached' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* When a search finds the radio through CAT on a serial port (CL-044-15), the cat
             connection MUST give the radio controller where the radio is attached to the PC
             (radioPlace), from the serial ports it read for that search (CL-044-22), without
             opening a port for it; by it the settings mark the radio's AudioEndpoints
             (CL-044-07).
             radioPlace is the RadioPlace of that port: its container and its USB parent, with
             the model found (radioFound). It is absent while the last search found no radio
             through CAT on a serial port, also for a FlexRadio. */
        require 'CL-044-22' { in :>> link = link; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-027'> 'The place of the radio read' {
        subject link : WsjtRustRadioController::CatLink;
        in ref radioController : WsjtRustRadioController::RadioController;
        @CaseLevel { level = 1; }
        enum def RadioOnPort { enum foundOnPort; enum notFound; enum flexRadio; }
        in radioOnPort : RadioOnPort default RadioOnPort::foundOnPort {
            ref :> radioController.radioPlace; ref :> link.serialPorts; }
        objective { verify 'CL-044-24'; }
    }

    requirement <'CL-008-02'> 'The slice audio' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* While audioReady is true (CL-008-08), the slice twin MUST give its station's
             receive the slice audio as AudioBlocks (SliceAudioPort::audioBlock): one mono stream
             at CaptureStream::rateHz, channel 0 of the AudioPackets, in which losses are given as
             gaps of known length by the rules below, and no sample is made up but the zeros of
             frames given as silent.
             The AudioPackets are those of the receiveAudio connection, from the input
             AudioEndpoint (CL-008-14) or from the slice's DAX receive stream (CL-013-06). The
             slice audio does not depend on how the packets cut the frames.
             Only the first block after audioReady becomes true is a new start
             (AudioBlock::newStart), whatever is lost while audioReady stays true; the samples of
             the old start that receive has not taken are dropped. A block has at most
             blockSamplesMax samples; none is given while audioReady is false.
             The samples of a gap are left out, and the next block gives their number
             (AudioBlock::gapSamples); the samples made of the frames before the gap are given
             first. A new start has no gap before it, also when a loss is reported before it.
             The frames of a packet marked silent stand as zeros in their place.
             The gap before a packet is given by the first of these rules that applies; the first
             two can both apply, so the order counts:
             - its first frame lies beyond the one expected: the frames between them, whatever the
               arrival times and the marks say;
             - a loss is reported before it, and its arrival time lies more than glitchToleranceMs
               after the time expected: that difference in time, rounded to whole samples of the
               slice audio;
             - otherwise there is no gap, and the packet goes on from the one before; a loss before
               it is given without a mark.
             A loss is reported before a packet that is marked as a discontinuity, before one
             whose first frame lies before the one expected, and before one that follows a packet
             dropped because the slice twin could not take it within queueMs.
             The packet before is the last one the slice twin took, never a dropped one: the first
             frame expected is the one after its last, and the time expected is its arrival time
             plus its length.
             A packet without an arrival time is by itself no loss, and the second rule does not
             apply to it. Only for the time expected of the next packet, its arrival time counts
             as its own time expected plus the gap before it, and for the first packet of a new
             start as the time CL-007-11 gives it.
             After a packet whose first frame lies before the one expected, the frames are counted
             on from that packet.
             A later arrival without a reported loss, as after a move of the PC clock, is no loss
             (CL-007-11). */
        require 'CL-007-11' { in :>> sliceTwin = sliceTwin; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Audio/soundin.cpp, SoundInput::reset "
                + "logs lost samples, and the audio input goes on";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-002-001'> 'The slice audio from packets' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        @CaseLevel { level = 1; }
        enum def StreamDisturbance {
            enum noDisturbance;
            enum knownGap { doc /* The first frame of a packet tells the length of the gap. */ }
            enum silentPacket; enum flaggedContinuing;
            enum gapByArrivalTime {
                doc /* A reported loss whose length the arrival time tells: one gap of that length,
                       no new start, and the samples after it stand at their arrival time. */
            }
            enum noLengthTold {
                doc /* A reported loss whose length nothing tells (a first frame before the one
                       expected that comes in time, or a dropped packet without a later arrival),
                       or a packet without an arrival time: no gap and no new start. */
            }
        }
        in disturbance : StreamDisturbance default StreamDisturbance::noDisturbance {
            ref :> sliceTwin.sliceAudioPort.audioBlock; }
        objective { verify 'CL-008-02'; }
    }

    requirement <'CL-008-19'> 'The slice audio true to the packets' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* The slice twin's conversion SHOULD change the level of the slice audio by at most
             passbandRippleDb up to passbandHighHz, lower it by at least stopbandDb from
             stopbandLowHz upward, and put each sample at its place in the packets to within one
             sample of the slice audio (CaptureStream). */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-002-004'> 'The conversion of the slice audio' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        @CaseLevel { level = 1; }
        enum def PacketRate { enum hz44100; enum hz48000; }
        in rate : PacketRate default PacketRate::hz48000 { ref :> sliceTwin.captureStream; }
        objective { verify 'CL-008-19'; }
    }

    requirement <'CL-007-11'> 'The slice audio tied to the PC clock' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* For each new start of the slice audio (CL-008-02) the slice twin MUST tie its
             samples to the PC clock's time of day as the shack time gives it (sliceTwinTimePort)
             and follow the drift of the audio's clock against it (captureClock).
             The first sample of a new start stands at the arrival time of its first packet;
             without an arrival time, at that time of day when the slice twin takes the packet.
             Each block gives the time of day of its first sample (AudioBlock::firstSampleTimeMs).
             The samples of a gap (CL-008-02) count in the tie, so a gap by itself does not move
             it.
             Every packet with an arrival time gives the distance of the audio's clock from the
             tie; when that distance has moved by more than reanchorMs since the tie was last
             set, the tie moves by it. So does it at a move of the PC clock, with no new
             start. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-011'> 'The tie of the slice audio to the PC clock' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        @CaseLevel { level = 1; }
        enum def AudioDrift {
            enum steady; enum moving;
            enum pcClockMoved {
                doc /* The PC clock is moved by more than reanchorMs, the audio's clock steady: the
                       tie moves by it, with no new start. */
            }
        }
        in firstArrival : Boolean default true { ref :> sliceTwin.sliceTwinTimePort.timeOfDayMs; }
        in drift : AudioDrift default AudioDrift::steady {
            ref :> sliceTwin.sliceAudioPort.audioBlock; }
        objective { verify 'CL-007-11'; }
    }

    requirement <'CL-009-15'> 'The frames of a transmission\'s audio played' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST play the frames of each waveform and tone on the open
             output AudioEndpoint (CL-009-08) from its first frames until the AudioEndpoint has
             played every frame written to it and the last of them end a waveform, or until a
             HaltAudio, a loss or a close of the AudioEndpoint ends it.
             It gives the station AudioEnded when the AudioEndpoint has played the last frame of
             a waveform. After a loss or a close nothing of it plays and no end is given. At a
             HaltAudio the frames written and not played are dropped, and no end is given for
             them. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-008-008'> 'The frames of a transmission\'s audio played to their end' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        @CaseLevel { level = 3; }
        enum def FramesEnd { enum waveformEnd; enum halted; enum closed; }
        in ending : FramesEnd default FramesEnd::waveformEnd {
            ref :> transmitterTwin.transmissionAudioPort.haltAudio;
            ref :> transmitterTwin.outputAudioEndpoint; }
        objective { verify 'CL-009-15'; }
    }
}
