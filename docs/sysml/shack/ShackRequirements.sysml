package WsjtRustShackRequirements {
    doc /* The rules of the shack and their test cases. */
    private import ScalarValues::Boolean;
    private import ScalarValues::Integer;
    private import WstxMarks::*;

    requirement <'CL-008-20'> 'The emergency halt' {
        subject shack : WsjtRustShack::Shack;
        doc /* When the operator asks for an emergency halt in the ShackUI or a StationUI, or a
             twin of the radio controller sees a cause of one, the shack MUST halt every station
             at once: whatever a station does with the radio halts, and nothing transmits again
             by itself (life, HaltCause).
             There is one emergency halt, the shack's. It holds for the whole radio and for
             every station; no station has a halt of its own.
             Whatever a twin finds at the radio that differs from what it keeps (the RadioMode,
             the dial frequency, any other value), it first sets back at the radio, whoever
             changed it: the operator at the radio, or another program that uses the same radio
             ('CL-008-11').
             A difference the twin sets back is no cause.
             The causes a twin sees: a difference it cannot set back (radioDiffers); an error
             of the radio link that trying again cannot cure: the radio or an audio refuses the
             format, or a key or a release is not confirmed (radioError, 'CL-009-09'); an SWR
             fault, which the transmitter twin sees ('CL-044-14', swrFault). The twin that sees a
             cause halts the transmitter at once, without waiting for the shack, and the radio
             controller reports the cause (HaltCauseSeen).
             A radio link that goes missing, the control link or an audio, also one that does not
             close, is by itself no cause and halts nothing; a release not confirmed before its
             close is one ('CL-008-09'). The radio controller makes the link anew by itself, with a
             growing wait and without end ('CL-008-04'); meanwhile the transmitter twin refuses the
             transmitter (radioNotReady), which the ShackUI shows, and when the link is back the
             stations carry on by themselves.
             At the operator's request (EmergencyHaltRequest, with the cause operatorAsked) the
             shack first tells the radio controller to halt the transmitter (HaltTransmitter).
             With each request and with each cause reported, from its startup on until it closes,
             the shack gives every station one EmergencyHalt with its cause; a twin sees a cause
             only while the radio link is there ('CL-008-04'), so in the shack's startup only the
             operator's request halts. A station takes its EmergencyHalt at once, in startup, in
             receive and in transmit, and waits for no transmission, no decoding and no display.
             A station in transmit is in receive from then; a station in startup or in receive
             stays there. Each gives its transmit transmitAllowed false, also when it was false
             already, so that a transmission and a Tune end at once ('CL-009-16'). Its Auto goes
             off with offByEmergencyHalt ('CL-081-01'): the manual selector takes Auto's place, and
             drops a start it holds ('CL-010-29'). Its QSO in progress ends as by a HaltQSO, not
             logged ('CL-011-04').
             It keeps the cause (emergencyHaltCause), which its controls show, until its life
             is transmit again.
             An act given to a station before an EmergencyHalt and not yet carried out is dropped
             when it starts something (a StartCQ, a StationChosen, a SetAuto with on true, a
             SetTune that switches on, a FindLevel) and carried out when it ends something, and an
             act given after the EmergencyHalt stands and is carried out. A starting act so
             dropped is answered as one its owner has taken ('CL-003-08'), not as a refusal: that
             nothing came of it shows in the halt, whose cause the controls show
             (emergencyHaltCause).
             A station transmits again by what takes its life to transmit at any time, a start of
             a QSO or a Tune switched on, given after the halt; so does a station added after it
             ('CL-005-09').
             A band or an OperatingMode the operator selects for a station is no emergency halt
             ('CL-008-07').
             A slice that stops being live at the radio, and the close at a change of the radio
             settings, are by themselves no difference and no cause: each station's life takes its
             slice gone (sliceLive, 'CL-005-09'). */
        @DiffersFromSource {
            what = "WSJT-X's halt button halts the transmission and the tune and switches Auto "
                + "Tx off, and keeps the DX call and the messages (MainWindow::requestTxHalt); "
                + "an emergency halt also ends the QSO in progress of every station "
                + "('CL-008-20').";
        }
        @DiffersFromSource {
            what = "WSJT-X follows what the rig reports; a twin of the shack sets the radio back "
                + "to what it keeps, the dial too, and a difference it cannot set back is a cause "
                + "of an emergency halt ('CL-008-20').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-009-015'> 'An emergency halt from each cause' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def StationAtHalt {
            enum inStartup; enum inReceive; enum qsoInProgress; enum onTheAir; enum inTune;
            enum withAutoOn;
        }
        enum def Occasion {
            enum operatorAsked; enum radioDiffers; enum radioError; enum swrFault;
            enum differenceSetBack; enum operatorSelects; enum sliceGone; enum linkMissing;
            enum linkDoesNotClose;
            enum causeWithStationInStartup {
                doc /* The shack is in service, and a station is in startup because its slice is
                       gone (a FlexRadio with two slices, B's slice closed outside). A twin then
                       sees a cause at the other station's slice (radioDiffers): the station in
                       startup is given its halt and shows the cause; when its slice is attached
                       again, its Tune is taken and a QSO it starts transmits; what reaches the
                       air waits for 'CL-009-12'; its run: stationAtHalt inStartup. */
            }
            enum operatorInShackStartup {
                doc /* The operator asks in the shack's startup, with Auto on at a station: its
                       Auto goes off, it shows the cause, and after the startup nothing transmits by
                       itself; its run: stationAtHalt withAutoOn. */
            }
        }
        enum def DifferenceAt {
            enum radioMode;
            enum dialFrequency {
                doc /* The dial is a new desired one, after a ChooseBand, that the radio does not
                       take (rejected or readbackMismatch): nobody changed it at the radio, and
                       changedBy names nothing in its run; its run: occasion radioDiffers. */
            }
            enum otherValue { doc /* its run: occasion radioDiffers */ }
        }
        enum def ChangedBy {
            enum operatorAtRadio;
            enum otherProgram {
                doc /* Another program holds the RadioMode at another value; its run: occasion
                       radioDiffers. */
            }
        }
        enum def WaitingAct {
            enum noAct;
            enum tuneOn { doc /* its run: stationAtHalt inReceive */ }
            enum findLevel { doc /* its run: stationAtHalt inReceive */ }
            enum startCQ { doc /* its run: stationAtHalt inReceive */ }
            enum stationChosen { doc /* its run: stationAtHalt inReceive */ }
            enum autoOn { doc /* its run: stationAtHalt inReceive */ }
        }
        in occasion : Occasion default Occasion::operatorAsked {
            ref :> shack.haltRequestPort.emergencyHaltRequest;
            ref :> shack.radioHaltPort.haltCauseSeen;
            ref :> shack.radioController.transmitterTwin.transmitterSlicePort.transmitterRefused;
            ref :> shack.stations.operatingModePort.setOperatingMode;
            ref :> shack.radioController.sliceTwins.sliceLive;
            ref :> shack.life; }
        in stationAtHalt : StationAtHalt default StationAtHalt::qsoInProgress {
            ref :> shack.stations.transmitAllowed; ref :> shack.stations.emergencyHaltCause; }
        in askedInOtherStation : Boolean default false {
            ref :> shack.emergencyHaltPort.haltGiven; }
        in differenceAt : DifferenceAt default DifferenceAt::radioMode {
            ref :> shack.radioHaltPort.haltCauseSeen;
            ref :> shack.radioController.sliceTwins.desiredDialFrequency; }
        in changedBy : ChangedBy default ChangedBy::operatorAtRadio {
            ref :> shack.radioHaltPort.haltCauseSeen; }
        in waitingAct : WaitingAct default WaitingAct::noAct {
            doc /* The act given before the halt and not yet carried out when it comes: it is
                   dropped, and answered as one its owner has taken, not as a refusal. */
            ref :> shack.stations.transmit.tunePort.setTune;
            ref :> shack.stations.transmit.tunePort.findLevel;
            ref :> shack.stations.manualSelector.manualCQPort.startCQ;
            ref :> shack.stations.manualSelector.manualChoicePort.stationChosen;
            ref :> shack.stations.autoPort.setAuto;
            ref :> shack.stations.ui.uiPort.actAnswer; }
        in stationAdded : Boolean default false {
            doc /* A station is added after the halt and starts a QSO; what reaches the air waits
                   for 'CL-009-12'. */
            ref :> shack.stations; ref :> shack.radioController.slicesOffered; }
        objective { verify 'CL-008-20'; }
    }

    requirement <'CL-005-09'> 'The shack started and ended' {
        subject shack : WsjtRustShack::Shack;
        doc /* When the program starts, the shack MUST start its parts and its stations, as many
             as the radio offers slices, at most six, each named by its letter, A to F, unless
             another shack holds the PC, the dataDirectory is not ready, the shack log cannot
             read its files or the operator link cannot listen; and when the operator confirms the
             closing it MUST shut every station down, halt the transmitter, and end only after the
             radio controller has closed the radio link, or shackEndLimits::closeWaitMs has passed,
             the settings have kept and the shack log has carried out all that was handed to them,
             and the shack log's upload to LoTW has ended (life); and when the shack's callsign has
             changed it MUST end in the same way by itself and start again.
             One shack runs on a PC, whichever of its users starts it: a start while another shack
             holds the PC starts nothing. It ends for that shack (startRefusal otherShack), or goes
             on as an ordinary start once that one has gone ('CL-005-22').
             Once the start holds the PC, the shack makes the dataDirectory ready ('CL-005-19',
             'CL-005-20'); where it cannot, the start ends (dataDirectoryNotReady), and before it
             ends the program tells the operator, on the PC it runs on:
             'Data folder not ready · <path>', the path of the directory or file that caused it. The
             listener and the shack log come after it, so of these refusals the first that applies
             decides.
             The start waits until the shack log has read its files (logFileRead of the shack log,
             'CL-010-23'). A readError ends the start
             (shackLogUnusable); noLogFile does not. At a readError the program tells the operator,
             on the PC it runs on, before it ends: 'Log file read error · <path of the log file>',
             the path that unusableLogFile of the shack log gives.
             The program does not wait for the operator to close a text it tells him on the PC.
             An operator link that cannot listen ends the start (listenerRefused, 'CL-003-07').
             A start ended by dataDirectoryNotReady, shackLogUnusable or listenerRefused ends the
             program with an error.
             A start that ends for another shack or a refused listener does not wait for the
             read. A start so ended starts no station and keys nothing. The shack gives whether it
             is in service (shackInService). A write error of the shack log ends nothing.
             The stations are as many as the radio offers slices (slicesOffered,
             stationsAsSlices): 1 for a radio over CAT, 2 for a FLEX-6400, 4 for a FLEX-6600, six
             at most. Each starts with the shack, in startup, with Auto off ('CL-081-01') and
             with what its StationRecord keeps ('CL-045-01', 'CL-045-04'). When slicesOffered
             changes, the stations of the letters added start as at the shack's start, and those
             whose letter the radio does not offer end; their StationRecords stay. No station is
             started or shut down by a slice that becomes live or is gone.
             A station is active while the slice of its letter is attached to it and live
             (sliceLive); otherwise it is in startup, and its parts work only while it is active.
             When its slice is gone, its transmission and its Tune end at once and its QSO in
             progress is halted and not logged; it keeps everything else for the shack's run: its
             band, its OperatingMode, its operating strategy, Auto's switch and its
             StationUI. When the slice of its letter is live again, it is active again.
             A start that nothing refuses brings the shack into service only while the settings ask
             nothing (settingsQuestion none, 'CL-005-24'). Until then (awaitingSettings of life) no
             radio is searched, no radio link is made, nothing is set at a radio and nothing
             transmits, a Tune among it, while the operator link serves its pages. After another
             directory is named for the next start the shack waits until it is closed.
             From when it is in service on the radio controller finds the radio, opens the slices
             up to the slice count, attaches each to the station of its letter and keeps the radio
             link by itself ('CL-008-04').
             At a change of the radio settings ('CL-005-02'), whether or not the radio link was
             there, every station is as one whose slice is gone until its slice is live on the new
             link ('CL-008-04').
             While no radio is named and the radio controller finds none (noRadio), the
             stations stay in startup and the ShackUI asks the operator to choose the radio
             ('CL-010-32').
             Nothing the shack does keys the radio: not its start, a radio link that comes back
             or a slice attached again. A station transmits only by a QSO start or a Tune (life of
             OwnStation).
             In awaitingSettings and in service, the shack ends itself only at a confirmed closing:
             the operator's, or the end of the PC's session; and in service also, to start again, at
             a change of its callsign. An end of the process by force is not covered: this rule
             promises nothing for it. Closing a BrowserPage, its tab, its window or the whole
             browser, also the last one open, never ends the shack: it stays in the state it is in,
             and in service its stations go on with what they do, a QSO, a transmission and Auto
             included. The shack follows the end of the PC's session by a window the program never
             shows. A close request of the PC to that window changes nothing, in every state of
             life: the shack goes on as it was, asks nothing, and still follows the end of the PC's
             session after it, which closes it as ever. No other window of the program is meant.
             The ShackUI asks the operator to confirm the closing ('CL-010-31'); the shack takes
             only a confirmed one (ShackCloseAnswer). The shack then closes: it gives every
             station ShutDownStation, so that every transmission and Tune ends at once and every
             QSO in progress ends, not logged; and it orders the radio controller at once to halt
             the transmitter (HaltTransmitter) and to end (ShackEnds), and the radio controller
             releases the transmitter before it closes the radio link. Only once every station is
             in shutdown does the shack give the shack log its ShackEnds and read whether the
             settings have kept all that was handed to them (saving): a CompletedQSO or a
             StationRecord a station hands over last is logged and kept before the upload to LoTW
             begins and before the shack ends. The shack gives that it closes (shackClosing) from
             the moment it begins to close, at a confirmed closing and at a change of its callsign
             alike. While the shack closes, a confirmed closing changes nothing but that no new
             start follows, and an emergency halt, asked or caused, halts nothing more: the
             transmitter is halted already (life).
             The shack waits for the radio link closed (linkClosed), at most
             shackEndLimits::closeWaitMs from its order, of the time that has passed, and not at
             all where linkClosed is true already; and it waits, each with no bound of its own,
             until the settings have kept every change asked of them and the shack log's upload to
             LoTW has ended (lotwUploadDone), which begins only after all that was handed to the
             shack log has been carried out ('CL-010-33').
             Meanwhile the ShackUI shows the closing as 'CL-010-31' says. Then the shack ends, and
             before the program ends app windows close as 'CL-103-02' says.
             The PC's own end of the program, at a logoff or a shutdown of the PC, is a
             confirmed closing (life), asks no question and waits the same.
             The callsign has changed when the settings have kept another one than the shack
             started with (callsignAtStart), entered for the first time, altered or emptied,
             whoever asked for it; one kept with the value it has changes nothing. The shack in
             service then closes as at a confirmed closing, without a question, and starts again
             (startsAgain): the same end and a start like any other, with the steps of 'CL-005-19'
             and 'CL-005-20' too, now with the callsign the settings hold; for one that changed
             before the shack was in service, as soon as it is. A confirmed closing while the shack
             closes for it, the end of the PC's session among them, takes the new start away. The
             run before it refuses the new start nothing: it counts neither as another shack nor
             as another program on webBind ('CL-003-07'). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: MainWindow::closeEvent takes the rig "
                + "offline and writes the settings before the program ends";
        }
        @DiffersFromSource {
            what = "WSJT-X runs one station per program and opens its rig at its start; the shack "
                + "has a station for each slice its radio offers, active while the slice of its "
                + "letter is live ('CL-005-09').";
        }
        @LeftOpen {
            what = "by which means, one for all of them, the PC shows every text the program tells "
                + "the operator on the PC: the log file read error, the data folder not ready and "
                + "those of 'CL-003-07', 'CL-005-22' and 'CL-103-01', as long as the operator sees "
                + "it without opening a file";
        }
        @CoderChoice {
            what = "the path told for a file 'CL-005-20' takes over: that of its place in the "
                + "dataDirectory where it cannot be written there, as on a full disk, and that of "
                + "the file in the program's directory where it cannot be read there";
        }
        @LeftOpen {
            what = "whether the new start after a change of the callsign is a new process, as long "
                + "as every part starts as at any start of the program and the shack holds the PC "
                + "without a gap ('CL-005-22')";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-004'> 'The start and the end of the shack' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 1; }
        @ForRegressionTests;
        enum def ShackStart {
            enum alone;
            enum otherShack { doc /* The other shack holds the PC until the start has ended. */ }
            enum dataDirectoryNotReady; enum shackLogUnusable;
        }
        enum def RadioAt {
            enum found; enum noRadio;
            enum otherAddress {
                doc /* The FlexRadio's own address changes while the radio link is there: every
                       station is in startup, then active again. */
            }
            enum otherRadio {
                doc /* The operator names a radio that offers four slices, then one that offers one:
                       stations C and D start, then B, C and D end, and their StationRecords
                       stay. */
            }
        }
        enum def SliceEvent {
            enum noEvent; enum sliceGone; enum attachedAgain;
            enum sliceGoneAtStart {
                doc /* The slice goes just as a QSO starts, before the station transmits: the QSO is
                       halted and not logged, and nothing transmits when the slice is attached
                       again. */
            }
        }
        enum def CloseAnswer {
            enum confirmed; enum pcEnds;
            enum pcEndsInStartup { doc /* The end of the PC's session comes in startup. */ }
        }
        enum def ClosedUnconfirmed {
            doc /* What is closed, without a confirmed closing, while the shack is in service. */
            enum nothing;
            enum everyBrowserPage {
                doc /* The shack stays in service and its stations go on; the confirmed closing then
                       ends it. */
            }
            enum sessionWindow {
                doc /* The PC's close request to the never shown window itself, by which the shack
                       follows the end of the PC's session, and to no other window: nothing
                       changes, and the end of the PC's session after it still closes the shack in
                       order; its run: closeAnswer pcEnds. */
            }
        }
        enum def LinkAtEnd { enum closesInTime; enum notClosed; enum missing; }
        enum def SettingsAsked {
            doc /* Whether the settings ask at the start, and what comes while they do. */
            enum notAsked;
            enum created {
                doc /* Before the CreateSettings no radio is searched, no radio link is made and
                       nothing goes to the radio; after it the shack is in service. */
            }
            enum closedWhileAsked {
                doc /* The operator's confirmed closing: the shack ends without having been in
                       service; its run: linkAtEnd missing. */
            }
            enum pcEndsWhileAsked {
                doc /* The end of the PC's session: as closedWhileAsked; its run: closeAnswer pcEnds
                       linkAtEnd missing. */
            }
            enum haltWhileAsked {
                doc /* An Emergency halt: every station is given its halt and the question stays;
                       after the CreateSettings the shack is in service. */
            }
            enum otherDirectoryNamed {
                doc /* No radio is searched and the shack does not come into service; the confirmed
                       closing ends it; its run: linkAtEnd missing. */
            }
        }
        in shackStart : ShackStart default ShackStart::alone {
            ref :> shack.startRefusal; ref :> shack.shackLog.logFileRead; }
        in radioAt : RadioAt default RadioAt::found {
            ref :> shack.radioController.noRadio; ref :> shack.settings.settingsPort.saveShack;
            ref :> shack.radioController.shackInService; }
        in sliceEvent : SliceEvent default SliceEvent::noEvent {
            ref :> shack.radioController.sliceTwins.attached; ref :> shack.stations; }
        in slicesOffered : Integer default 2 {
            ref :> shack.radioController.slicesOffered; }
        in closeAnswer : CloseAnswer default CloseAnswer::confirmed {
            ref :> shack.shackLifePort.shackCloseAnswer; }
        in closedUnconfirmed : ClosedUnconfirmed default ClosedUnconfirmed::nothing {
            ref :> shack.life; ref :> shack.shackInService; ref :> shack.shackClosing;
            ref :> shack.shackUI; ref :> shack.stations; }
        in linkAtEnd : LinkAtEnd default LinkAtEnd::closesInTime {
            ref :> shack.radioController.linkClosed; ref :> shack.shackEndLimits; }
        in lotwUploading : Boolean default false { ref :> shack.shackLog.lotwUploadDone; }
        in settingsSaving : Boolean default false { ref :> shack.settings.saving; }
        in handedOverLast : Boolean default false {
            doc /* A station hands over a CompletedQSO and a changed StationRecord as it shuts down.
                   */
            ref :> shack.shackLog.completedQSOPort.completedQSO; ref :> shack.stations.record; }
        enum def CallsignKept {
            doc /* The callsign the settings keep while the shack is in service. */
            enum unchanged;
            enum changed {
                doc /* The shack ends as at a confirmed closing and starts again, with Auto off at
                       every station and nothing keyed. */
            }
            enum changedThenClosed {
                doc /* The closing is confirmed while the shack closes for the changed callsign: no
                       new start follows. */
            }
            enum enteredAfterCreated {
                doc /* The operator enters the callsign for the first time after the CreateSettings
                       of this run. The CreateSettings alone starts nothing again; the callsign
                       does, and the new run asks nothing and is in service with it; its run:
                       settingsAsked created. */
            }
        }
        in callsignKept : CallsignKept default CallsignKept::unchanged {
            ref :> shack.settings.settingsPort.saveShack; ref :> shack.settings.callsign;
            ref :> shack.shackLifePort.shackCloseAnswer; ref :> shack.startsAgain; }
        in settingsAsked : SettingsAsked default SettingsAsked::notAsked {
            ref :> shack.settings.settingsQuestion; ref :> shack.life;
            ref :> shack.shackInService; ref :> shack.haltRequestPort.emergencyHaltRequest; }
        assert constraint askedAfterAStartNotRefused {
            settingsAsked == SettingsAsked::notAsked or shackStart == ShackStart::alone }
        assert constraint closedByWhomWhileAsked {
            (settingsAsked != SettingsAsked::closedWhileAsked
                or closeAnswer == CloseAnswer::confirmed)
                and (settingsAsked != SettingsAsked::pcEndsWhileAsked
                    or closeAnswer == CloseAnswer::pcEnds) }
        assert constraint neverInService {
            (settingsAsked != SettingsAsked::closedWhileAsked
                and settingsAsked != SettingsAsked::pcEndsWhileAsked
                and settingsAsked != SettingsAsked::otherDirectoryNamed)
                or (sliceEvent == SliceEvent::noEvent
                    and closedUnconfirmed == ClosedUnconfirmed::nothing
                    and linkAtEnd == LinkAtEnd::missing and not lotwUploading
                    and not handedOverLast and callsignKept == CallsignKept::unchanged) }
        assert constraint enteredOnlyAfterCreated {
            callsignKept != CallsignKept::enteredAfterCreated
                or settingsAsked == SettingsAsked::created }
        objective { verify 'CL-005-09'; }
    }

    requirement <'CL-005-19'> 'Where the program\'s files stand' {
        subject shack : WsjtRustShack::Shack;
        doc /* When the program starts, the shack MUST take as the place of its files the
             dataDirectory, whatever the version, the directory of the program's file and the
             working directory of the process, and give it to all that uses it: the settings
             ('CL-005-01'), the shack log ('CL-010-23') by the settings' runDirectory, so that a
             settingsDirectory the operator names counts for it too, the link byte log
             ('CL-003-05'), the radio link log ('CL-008-21') and the listener for the relative paths
             of its TLS files ('CL-003-07').
             The dataDirectory is the folder wsjt-rust in the folder Windows names as the local
             application data of the user who runs the program; the link byte log and the radio link
             log stand in its folder Logs. The shack asks Windows for the folder of the local
             application data and builds no path from a drive or a user name.
             Once the start holds the PC ('CL-005-22'), and before the settings and the shack log
             read anything, the shack creates the dataDirectory and its folder Logs where they do
             not exist. A dataDirectory that cannot be created ends the start ('CL-005-09');
             without its folder Logs only lines of these two logs are lost ('CL-003-05',
             'CL-008-21').
             The program writes, changes and removes nothing in the program's directory, the one in
             which the file of the running program stands, nor in the working directory, and
             takes nothing from them but what 'CL-005-20' takes over; excepted are the dataDirectory
             itself, from which nothing is taken over where the program's file stands in it, and a
             directory the operator names, as the settingsDirectory or by the absolute path of a TLS
             file. The files by which a change is made in one step stand beside the file they
             replace, the record of a change of the settings in the dataDirectory, also when the
             settings stand elsewhere. The claim that one shack runs on the PC, and the origin by
             which a second start reaches the shack that holds the PC ('CL-005-22'), stand outside
             the dataDirectory, since they are for all users of the PC. */
        @FollowsSource {
            reference = "Windows Known Folders: FOLDERID_LocalAppData";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-014'> 'The files of a run in the dataDirectory' {
        subject shack : WsjtRustShack::Shack;
        doc /* The program's file stands in one folder, the dataDirectory is another, and the
               program starts from a third as its working directory, with a relative path of its TLS
               files and no settingsDirectory named. */
        @CaseLevel { level = 3; }
        objective { verify 'CL-005-19'; }
    }

    requirement <'CL-005-22'> 'A start while the shack runs' {
        subject shack : WsjtRustShack::Shack;
        doc /* When the program is started while another shack holds the PC, the shack started
             second MUST show the operator the main window of that shack, or tell him on the PC it
             runs on why not, and then end, or, once the PC is free, go on as an ordinary start
             ('CL-005-09').
             One shack at a time holds the PC, from its start until its process has ended, so also
             for a while after its life is ended. A shack that starts again after a change of its
             callsign ('CL-005-09') holds the PC without a gap over every new start; between two
             runs it is a shack that does not listen yet. A start while another shack holds the PC,
             whichever Windows user started that one, is a second start, only until it goes on,
             and does not disturb the shack that holds the PC: the transmission, the QSO and Auto
             of each of its stations stay as they are. From the moment a second start goes on it
             holds the PC and is an ordinary start in everything: 'CL-005-09', 'CL-003-07' and
             'CL-103-02' say what it does and how it ends, and no rule here on a second start
             applies to it.
             Where the shack that holds the PC listens ('CL-003-07'), in startup, in
             awaitingSettings, in service or closing, the second start goes by the main window on
             the desktop of its own Windows user, whoever runs that shack, connected or not
             ('CL-103-02'), and ends without an error:
             Where it stands, the second start opens none and brings it to the front, also when it
             is minimised or covered. This holds for every second start the operator makes from
             the window he is working in, as by the program's icon or in the Start menu. Windows
             may refuse the front to a start made otherwise, such as one from a program in the
             background, or when the operator has gone to another window meanwhile; only then may
             the window stay where it is, and none is opened then either. The window keeps its size
             and place. Where more than one stand, which only the exceptions in 'CL-103-02' allow,
             the second start brings one that is connected to the front.
             Where it is asked for and does not stand yet, the second start awaits it as
             'CL-103-02' says and then does the same.
             Where none stands, the second start opens one as 'CL-103-01' says, at the origin that
             shack listens under now.
             While that shack closes, the window shows the closing ('CL-010-31').
             The origin is never one taken from the settings, since a webBind changed since counts
             only from that shack's next start, and never one an earlier run left. One an earlier
             run left, whichever Windows user left it, never keeps the shack that holds the PC
             from giving its own.
             While the second start has no such origin, because that shack does not listen yet,
             has stopped listening or gives none, it waits. Once it has the origin, it shows the
             main window as above. Once the PC is free, one of the second starts that wait goes on;
             each other one is still a second start, now for the shack that went on.
             Where a second start has neither the origin nor the PC 10 s after its own start, of
             the time that has passed, whichever shack holds the PC by then, the program tells the
             operator, on the PC it runs on:
             'Page not opened · the shack that runs gives no address', and ends with an error.
             Where the page of the shack that holds the PC cannot be opened, the second start
             tells him the text of 'CL-103-01', with the origin of that shack, and ends with an
             error. A second start ends in no other way, or goes on.
             A second start starts no station, keys nothing, does not listen, neither reads nor
             changes a file of the settings or of the shack log, and makes no dataDirectory ready:
             it creates, takes over and removes nothing there ('CL-005-19', 'CL-005-20'). */
        @CoderChoice {
            what = "where several main windows stand and none is connected, the second start "
                + "brings the foremost of them to the front";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-016'> 'A start while the shack runs' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        enum def ShackThatRuns {
            enum inService {
                doc /* A station of it transmits in its QSO, with Auto on, and all three go on. */
            }
            enum closing { doc /* It closes and has not ended. */ }
            enum notListeningYet {
                doc /* It listens while the second start waits; the second start then shows the main
                       window. */
            }
            enum startsAgain {
                doc /* Its run has ended for a changed callsign and the new one does not listen yet;
                       it listens while the second start waits, and the second start then shows the
                       main window. */
            }
            enum endsBeforeListening {
                doc /* Its start is refused and its process ends while the second start waits; the
                       second start goes on as an ordinary start. */
            }
            enum hasEnded {
                doc /* Its life is ended and it has stopped listening; its process ends while the
                       second start waits; the second start goes on as an ordinary start. */
            }
            enum givesNoAddress {
                doc /* It runs on, and the time 'CL-005-22' gives it passes without its origin. */
            }
        }
        enum def MainWindowThere {
            enum open;
            enum minimised { doc /* It comes to the front at the size and place it had. */ }
            enum 'none';
            enum askedFor {
                doc /* It has been asked for and does not stand yet: it stands while the second
                       start waits, and no second one opens. */
            }
        }
        ref part otherShack : WsjtRustShack::Shack {
            doc /* The shack that holds the PC at the second start; the subject is the shack started
                   second. */
        }
        in shackThatRuns : ShackThatRuns default ShackThatRuns::inService {
            doc /* Where the shack that holds the PC stands at the second start. */
            ref :> otherShack.startRefusal; ref :> otherShack.life; }
        enum def PageOpening {
            enum opens;
            enum cannotOpen {
                doc /* Neither Edge nor the default browser can be started; its run: mainWindow
                       none. */
            }
        }
        in pageOpens : PageOpening default PageOpening::opens {
            doc /* Whether the PC can open the page of the shack that holds it. */
            ref :> otherShack.shackUI.uiPort; }
        in mainWindow : MainWindowThere default MainWindowThere::open {
            doc /* What there is at the second start of the main window on the desktop of its
                   Windows user. */
            ref :> otherShack.shackUI.uiPort; }
        objective { verify 'CL-005-22'; }
    }

    requirement <'CL-005-23'> 'No console window' {
        subject shack : WsjtRustShack::Shack;
        doc /* While the program runs, from its start to its end, the shack MUST show no console
             window, neither one of its own nor one of any program it starts. This holds for every
             program it starts, among them those for the download of a list, for the read of the
             AudioEndpoints and of the serial ports and for the look for Edge, the PowerShell that
             may show a text on the PC, and TQSL.
             So there is no console window whose closing, and no Ctrl+C, that ends the shack.
             What the program writes to the standard output and to the standard error
             ('CL-003-07') still reaches whoever started it with these redirected; without a
             reader the lines are lost, and nothing else changes. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: WIN32_EXECUTABLE ON for the target "
                + "wsjtx in CMakeLists.txt, a program without a console window";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-017'> 'No console window' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 4; }
        objective { verify 'CL-005-23'; }
    }

    requirement <'CL-005-20'> 'The files of an earlier version taken over' {
        subject shack : WsjtRustShack::Shack;
        doc /* When the program starts and the dataDirectory holds nothing that counts in step 2
             below, the shack MUST take over the files an earlier version kept in the program's
             directory, all of them or none, so that the shack works on with every setting and
             every QSO.
             The files are the small file, that of each SavedPart and of audioLastNames, every part
             kept aside and every copy of an earlier form (SettingsFiles); of the shack log the file
             of every callsign log, the file without a callsign, every one kept aside and every
             copy of an earlier form (LogFile); and the two files of the link byte log
             (LinkTrafficLog), these into the folder Logs ('CL-005-19'). Each goes byte for byte,
             whether or not it can be used. A TLS file is not taken over.
             Once the dataDirectory is there ('CL-005-19'), and before the settings and the shack
             log read anything, the shack takes these steps in this order, and waits in none for a
             file another program holds:
             1. A taking over is unfinished when the program ended in the middle of it or could not
             remove the files of one that failed. It counts as not made: the shack removes the
             files it had put into the dataDirectory, and no other.
             2. Where the dataDirectory holds one of these files, usable or not, or a record of an
             unfinished change ('CL-005-02'), whether it can be read and is of its form or not,
             nothing is taken over; the folder Logs and what stands in it do not count.
             3. Else the shack takes over the files the program's directory holds, if any. It
             overwrites nothing in the dataDirectory and changes nothing in the program's directory,
             which it looks at in this step only. A file of the link byte log that stands in the
             folder Logs already or cannot be taken over is left out, which is no failure. Where
             the program's directory holds the record of an unfinished change, its files there are
             taken over as they were before that change; for its files in a settingsDirectory
             elsewhere, or in the program's directory where the small file, as it was before that
             change, names it, the shack takes over what the record says of them, so that
             'CL-005-02' holds for them at this and every later start. But what the record says of
             files in the dataDirectory is not taken over, since the files taken over stand there.
             The dataDirectory is not ready and the start ends (dataDirectoryNotReady, 'CL-005-09')
             where the shack cannot read the dataDirectory, cannot tell whether a taking over is
             unfinished, cannot remove a file in step 1, or fails to take over in step 3: there
             every other file it cannot take over, a record of an unfinished change that cannot be
             read, and a program's directory that cannot be read are a failure, after which the
             shack removes the files it had put into the dataDirectory. A file or directory outside
             these two is never a cause, held or missing: the shack does not look at it here. The
             next start takes the steps anew; a shack that started empty instead would fill the
             dataDirectory and leave the QSOs behind for good. */
        @CoderChoice {
            what = "each file taken over stands in the folder taking_over of the dataDirectory "
                + "until it is put into its place; the folder goes when the taking over is done or "
                + "undone, but a file in it with a name no taking over uses stays, and the folder "
                + "with it";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-015'> 'The files of an earlier version taken over or left' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def ProgramDirectoryHolds {
            enum nothingKept;
            enum everyFile {
                doc /* The small file names the dataDirectory, so that the files taken over are
                       those in use. Of the shack log there are a file without a callsign, the file
                       of a callsign log, a file kept aside and a copy of a file of an earlier form;
                       after a start that takes them over the records of the file without a callsign
                       are in the logs of their callsigns. */
            }
            enum unfinishedChangeThere {
                doc /* The files of an earlier version that ended in the middle of a change of the
                       settings, with the settings in the program's directory, which no small file
                       names: the settings are those before the change. */
            }
            enum unfinishedChangeElsewhere {
                doc /* As unfinishedChangeThere, but with the settings in a settingsDirectory
                       elsewhere, which the small file in the program's directory names: the
                       settings there are those before the change, at this start and at the next
                       one. */
            }
        }
        enum def DataDirectoryHolds {
            enum nothingKept;
            enum fileOfItsOwn {
                doc /* Nothing is taken over and nothing overwritten; its run: programDirectory
                       everyFile. */
            }
            enum cannotBeRead {
                doc /* The start ends with its text on the PC and no station started. */
            }
        }
        enum def TakingOver {
            enum succeeds;
            enum fails {
                doc /* The start ends with its text on the PC, no station started and none of the
                       files in the dataDirectory, and the next start takes them over; its run:
                       programDirectory everyFile. */
            }
            enum programEndsInMiddle {
                doc /* The next start removes the files put there, leaves every other file in the
                       dataDirectory, none of them one 'CL-005-20' names, and takes over again; its
                       run: programDirectory everyFile. */
            }
        }
        in programDirectory : ProgramDirectoryHolds default ProgramDirectoryHolds::nothingKept {
            ref :> shack.settings.settingsPort; ref :> shack.shackLog.records;
            ref :> shack.shackLog.callsignLogs; }
        in dataDirectory : DataDirectoryHolds default DataDirectoryHolds::nothingKept {
            ref :> shack.settings.settingsPort; ref :> shack.shackLog.records;
            ref :> shack.startRefusal; }
        in takingOver : TakingOver default TakingOver::succeeds { ref :> shack.startRefusal; }
        assert constraint failureNeedsFiles {
            takingOver == TakingOver::succeeds
                or (programDirectory != ProgramDirectoryHolds::nothingKept
                    and dataDirectory == DataDirectoryHolds::nothingKept) }
        objective { verify 'CL-005-20'; }
    }

    requirement <'CL-045-04'> 'The state kept and taken up' {
        subject shack : WsjtRustShack::Shack;
        doc /* The shack MUST keep its own state and the state of each station with the settings at
             every change of it, take both up at the next start of the program, and keep nothing
             that would transmit by itself.
             At every change, not only at the end, the owner of a kept value gives it to the
             settings, which keep it whole and durably before they answer ('CL-005-02',
             'CL-039-01'). A change the settings fail ('CL-005-02', 'CL-005-01', 'CL-005-24') is
             not kept, and the state kept is the one before it.
             Each kept value is given as 'CL-005-07' names its sender: a station's
             StationRecord, the slice count the radio controller lowers and the audio drives, the
             Tune levels and the output powers of the transmitter twin are a part's own request,
             which passes 'CL-119-09'; stationUIShown and stationUIPlaces come as the operator's
             view change, which the ShackUI gives ('CL-010-30').
             The shack's own state is the shack's settings (ShackSettings), among them the slice
             count, the contest selected with the moment of its selection ('CL-063-10'), where each
             StationUI shows (stationUIPlaces) and the StationUI the frame shows (stationUIShown,
             'CL-010-30').
             Each station's state is its StationRecord, which the station keeps and takes up
             ('CL-045-01'), its band through its slice twin ('CL-008-11'), which gives the radio
             the dial of that band ('CL-005-15').
             Not kept, since it would transmit by itself: Auto, off at every start
             ('CL-081-01'); a QSO in progress, which is not resumed; a Tune; a transmission.
             Taking the state up keys nothing ('CL-005-09'). */
        require WsjtRustSettingsRequirements::'CL-005-02' { in :>> settings = shack.settings; }
        require WsjtRustSettingsRequirements::'CL-039-01' { in :>> settings = shack.settings; }
        @DiffersFromSource {
            what = "WSJT-X keeps its band, mode and offsets for each instance when it closes and "
                + "follows the rig's dial at its start; the shack keeps the state of the shack "
                + "and of each station at every change and gives the radio each station's kept "
                + "band ('CL-045-04').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-045-004'> 'The state kept and taken up at the next start' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        enum def KeptState {
            enum stationRecord; enum stationUIShown; enum stationUIPlace; enum sliceCount;
            enum selectedContest {
                doc /* The contest is selected at every station again, with the moment it had. */
            }
        }
        enum def AtEnd { enum idle; enum autoOn; enum qsoInProgress; enum tuneOn; enum onAir; }
        in kept : KeptState default KeptState::stationRecord {
            ref :> shack.stations.record; ref :> shack.settings.stationUIShown;
            ref :> shack.settings.stationUIPlaces; ref :> shack.settings.sliceCount;
            ref :> shack.settings.selectedContest; ref :> shack.settings.contestSelectedAt; }
        in atEnd : AtEnd default AtEnd::idle {
            ref :> shack.stations.autoOn; ref :> shack.stations.qso.aPrioriContext;
            ref :> shack.stations.transmit.tuneOn; ref :> shack.stations.transmit.onAir; }
        objective { verify 'CL-045-04'; }
    }

    requirement <'CL-119-09'> 'A change refused while it would hurt what runs' {
        subject shack : WsjtRustShack::Shack;
        doc /* The owner of a value MUST refuse a change of it that the operator or an agent asks
             for while something that uses the value runs: Auto, a QSO, from the manual selector or
             from Auto, a transmission, a Tune, a station that has an operating strategy selected,
             and a contest selected, for the contest file. A refused change takes nothing half-way
             and changes nothing, so that a transmission on the air runs on, and its refusal names
             what runs, which the UI shows. The refusal of the waterfall's request for an Rx or Tx
             offset, and that of Free, is told by no item: the StationUI gives no such request
             while Auto is on ('CL-010-16'), and one an agent gives then ('CL-012-02') is ignored.
             It changes nothing, its answer is v alone ('CL-003-08'), and the offset among the
             values shows it.
             The rule stands here once; each owner applies it to its own values, and its rules
             point here.
             What uses a value is decided value by value:
             Auto uses every value of its station that the operator can change, so while Auto is
             on at a station (autoOn) the station refuses a SetOperatingMode ('CL-008-07'), a
             SetOperatingStrategy ('CL-063-03'), a SetSpecialActivity ('CL-024-06') and a
             SetLogFields; transmit a Tune that switches on and a level finding ('CL-111-06'),
             and the waterfall's request for a Tx offset; receive the waterfall's request for an
             Rx offset; the QSO Free ('CL-010-35'); ranking a change of its ignore list and the
             clearing of its alerts ('CL-042-02', 'CL-042-04'); the station's slice twin a
             ChooseBand ('CL-008-11').
             The manual selector is not there while Auto is on (autoOrManual), so a double-click
             and CQ start nothing.
             A station's band and its OperatingMode are refused only by that station's Auto, QSO
             active (qsoActive), transmission or Tune; what runs at another station refuses
             neither. Its transmission or Tune refuses its band from its request for the
             transmitter on ('CL-008-11', onAir): a Tune that transmit has taken and that still
             waits for transmitAllowed keys nothing yet and refuses no band, and its tone then
             goes out on the band chosen.
             A value the stations share is refused while it is used at any station. What uses
             each such value: Auto uses the contest selected for the shack, so no contest is
             selected or ended while Auto is on at any station ('CL-063-10'), but for the selection
             a UseShippedContests ends when the shipped file lacks that contest; a station uses its
             operating strategy, so a selected strategy is neither deleted nor renamed (inUse with
             selection, 'CL-039-01'); a selected contest uses the contest file, so a
             ReplaceContestFile is refused while one is selected ('CL-005-18'); the radio settings
             ('CL-005-02') are refused while at any station Auto is on, a QSO is active, a
             transmission is on the air or a Tune, a level finding among them, runs, since no slice
             stays live at such a change ('CL-008-04'): the QSO, the transmission and the Tune would
             end, and Auto would stay on without a live slice; the callsign is refused while any
             station has Auto on or a QSO active.
             A Tune that switches on is refused while its station's QSO is active (qsoActive).
             The settings directory is never refused: a change of it takes effect at the next
             start of the program.
             What always passes: Halt QSO, Emergency halt, a Tune switched off, Auto switched off,
             the closing of the program, every read, every export and a log import ('CL-010-18');
             the fetch of the country file and of the most-wanted list, a change of the wanted
             list, and an edit of the values of an operating strategy, a selected one among them,
             or of a contest's keys ('CL-216-01'), each applied at once: they hurt nothing that
             runs, the next period uses them, and an edit of the highlights shows at once
             ('CL-055-02'); a change of the working frequencies, which moves no dial ('CL-008-11');
             a UseShippedContests, also while Auto is on and while a contest is selected
             ('CL-005-18'); and a part's own request, which is no request of the operator: Auto's
             starts and its requests for a Tx offset, the transmitter twin keeping an audio drive
             it found, a station's update of its StationRecord. */
        @DiffersFromSource {
            what = "WSJT-X refuses a change of the dial only while it transmits or tunes "
                + "(MainWindow::nominalFrequencyChangeAllowed) and reopens the rig at a change of "
                + "the rig's settings; the shack refuses a band also while Auto is on or the "
                + "station's QSO is active ('CL-008-11'), and any change while something that "
                + "uses the value runs ('CL-119-09').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-006'> 'Changes while what uses them runs' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 1; }
        enum def RequestKind {
            enum changes; enum halts; enum reads; enum exports; enum partOwnRequest;
        }
        enum def ValueKind {
            enum stationValue; enum stationBand; enum sharedValue;
            enum selectedStrategy { doc /* its run: whatRuns selection */ }
            enum contestFile {
                doc /* Refused while a contest is selected; its run: whatRuns contest */
            }
            enum selectedContest { doc /* its run: runsAt otherStationOnly */ }
            enum radioSetting {
                doc /* A radio setting is the shack's: what runs at any station refuses it; its
                       runs: runsAt otherStationOnly whatRuns auto, and runsAt otherStationOnly
                       whatRuns qso, and runsAt otherStationOnly whatRuns tune, and runsAt
                       thisStation whatRuns transmission at the only station of a radio over CAT */
            }
            enum settingsDirectory;
            enum alwaysPasses {
                doc /* A log import among them: the shack log takes its records, and Auto stays
                       on. */
            }
        }
        enum def RunningNow {
            enum auto; enum qso; enum transmission; enum tune;
            enum selection { doc /* its run: valueKind selectedStrategy */ }
            enum contest { doc /* its run: valueKind contestFile */ }
        }
        enum def RunsAt { enum thisStation; enum otherStationOnly; }
        in requestKind : RequestKind default RequestKind::changes {
            ref :> shack.stations.operatingModePort.setOperatingMode;
            ref :> shack.stations.strategySelectionPort.setOperatingStrategy;
            ref :> shack.stations.ui.controls.haltQSOPort;
            ref :> shack.radioController.transmitterTwin; }
        in valueKind : ValueKind default ValueKind::stationValue {
            ref :> shack.stations.transmit.tunePort;
            ref :> shack.stations.receive.receiveWaterfallPort;
            ref :> shack.stations.slicePort.autoOn; ref :> shack.settings.settingsPort.saveShack;
            ref :> shack.settings.radio; ref :> shack.settings.settingsPort.updateEntry;
            ref :> shack.settings.settingsPort.deleteEntry;
            ref :> shack.settings.settingsPort.replaceContestFile;
            ref :> shack.settings.settingsPort.selectContest;
            ref :> shack.settings.settingsPort.updateCountryFile;
            ref :> shack.settings.settingsPort.updateMostWanted;
            ref :> shack.shackLog.logFilePort.logImport; }
        in whatRuns : RunningNow default RunningNow::auto {
            ref :> shack.stations.autoOn; ref :> shack.stations.qso.aPrioriContext;
            ref :> shack.stations.transmit.onAir; ref :> shack.stations.transmit.tuneOn;
            ref :> shack.settings.selectedStrategies; ref :> shack.settings.selectedContest;
            ref :> shack.settings.onAirAtStations; ref :> shack.settings.tuneOnAtStations; }
        in runsAt : RunsAt default RunsAt::thisStation { ref :> shack.stations; }
        objective { verify 'CL-119-09'; }
    }

    verification <'TC-005-008'> 'Every part up with the shack and ended before it ends' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        enum def RadioKind { enum cat; enum flexRadio; }
        in radioKind : RadioKind default RadioKind::cat { ref :> shack.radioController; }
        objective { verify 'CL-005-09'; }
    }

    requirement <'CL-003-07'> 'The listener' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link.rs; "
                + "crates/shack/src/operator_link/listener.rs; "
                + "crates/shack/src/operator_link/accept.rs; "
                + "crates/shack/src/operator_link/connection.rs; "
                + "crates/shack/src/operator_link/http.rs; "
                + "crates/shack/src/operator_link/page_feed.rs; "
                + "crates/shack/src/operator_link/page_socket.rs; "
                + "crates/shack/src/operator_link/wire.rs; crates/shack/src/program.rs; "
                + "crates/shack/src/program/shack.rs; crates/shack/src/shack.rs";
        }
        doc /* From the shack's start, the operator link MUST listen on webBind, with TLS where
             the environment names both its files, under the shack's origin, take a request until
             the shack has ended (ended of its life), its closing among it, and then end every
             connection, after a closing only once every open socket has been given that the
             shack closes or the time for it has passed.
             TLS is used only when WSJT_RUST_TLS_CERT and WSJT_RUST_TLS_KEY both name files; an
             empty variable names a file that cannot be read; a relative path counts from the
             dataDirectory ('CL-005-19'), in every run. A listener beyond loopback (127.0.0.0/8,
             ::1) needs TLS and webOrigin. No credential is asked: whoever reaches the listener is
             taken by the rules of the operator link.
             The origin is webOrigin, whose scheme is the listener's, else the listener's scheme,
             address and port.
             The checks, in this order; the first that applies refuses the listener, and the
             order counts: 1. one TLS file without the other; 2. a listener beyond loopback
             without TLS or without webOrigin; 3. a webOrigin of the other scheme (each
             invalidRuntimeConfiguration); 4. a TLS file that cannot be read, or no certificate
             chain and private key in PEM that belong together (resourceUnavailable); 5. a
             port another program listens on (endpointInUse), or a listener that cannot be opened
             otherwise (resourceUnavailable). Every two neighbouring checks can both
             apply, and the first decides. A refused listener ends the shack's start
             (listenerRefused). Before it ends, the code of its check is written to the standard
             error, and the program tells the operator, on the PC it runs on:
             'Page not served · <cause> · <webBind>'. The cause for endpointInUse is
             'another program uses the address', for resourceUnavailable
             'the address or a TLS file cannot be used', for invalidRuntimeConfiguration
             'address, origin and TLS files do not fit together'.
             It speaks HTTP/1.1, over TLS too; TLS is 1.3 or 1.2. Listening, it writes to the
             standard output 'wsjt-rust address ' with its scheme, :// and its address and port,
             then 'wsjt-rust listening ' with the origin. Every answer carries AnswerHeaders.
             When the shack has ended after a closing, also one that a new start follows, the
             operator link first gives shackClosing as true on each open socket on which it has
             not gone out yet, without waiting for SocketProtocol::eventDelayMs. A socket that
             takes nothing delays no other in this.
             Once it has gone out on each of them that is still open, or SocketProtocol::outputMs
             have passed since the shack has ended, one time for all sockets together, whichever
             comes first, every request that waits or is not answered, every socket and every
             connection ends without an answer and without a close message. After a refused start
             they end so at once. The shack begins to close its app windows ('CL-103-02') only
             after this end. */
        @FollowsSource {
            reference = "RFC 9110; RFC 9112; RFC 8446; RFC 5246; RFC 7468; RFC 5280; RFC 5958, "
                + "RFC 8017, RFC 5915";
        }
        @LeftOpen {
            what = "the largest request target and header section the listener takes, as the "
                + "HTTP library gives them";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-003-002'> 'The listener and its refusals' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 1; }
        enum def ListenSetup { enum plain; enum tls; enum named; enum remote; }
        enum def ListenRefusal {
            enum noRefusal; enum oneTlsFile; enum remoteWithoutTls; enum otherScheme;
            enum unreadableTls; enum portInUse;
        }
        enum def LinkAtClosing {
            enum running;
            enum requestWhileClosing { doc /* A request taken while the shack closes. */ }
            enum ended { doc /* Every connection ended once the shack has ended. */ }
            enum endedBeforeTold {
                doc /* The shack ends while an open socket has not been given shackClosing yet: it
                       is given it as true, and then it ends. */
            }
            enum endedWithBlockedSocket {
                doc /* The shack ends while one open socket takes nothing and another has not been
                       given shackClosing yet: the other is given it as true, and every connection
                       ends once outputMs have passed since the shack has ended. */
            }
        }
        in setup : ListenSetup default ListenSetup::remote { ref :> link.ui; ref :> link; }
        in refusal : ListenRefusal default ListenRefusal::noRefusal { ref :> link; }
        in atClosing : LinkAtClosing default LinkAtClosing::running {
            ref :> link; ref :> link.socketProtocol; }
        objective { verify 'CL-003-07'; }
    }

    requirement <'CL-003-08'> 'Every flow of the UI carried' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link.rs; "
                + "crates/shack/src/operator_link/connection.rs; "
                + "crates/shack/src/operator_link/requests.rs; "
                + "crates/shack/src/operator_link/answers.rs; "
                + "crates/shack/src/socket/section.rs; crates/shack/src/program/uis.rs; "
                + "crates/ui/src/flows.rs; crates/ui/src/form.rs; crates/ui/src/form/read.rs; "
                + "crates/ui/src/form/written.rs; crates/ui/src/part/shown.rs; "
                + "crates/ui/src/port.rs; crates/ui/page/link.mjs";
        }
        doc /* Until the shack has ended, the operator link MUST carry every flow between the
             ShackUI and each StationUI and the BrowserPages: push each value a BrowserPage is
             given, each change of it and every event to it over its socket as they come
             ('CL-003-02'), take the operator's acts as requests, and refuse a request not of its
             form. The BrowserPage polls nothing; its requests are only the operator's acts and the
             GET of /shack/radio_list, answered by v and radio_list, which goes each time the tab
             radio of Settings is opened (CL-227-01) and again on a new socket while it is the open
             tab.
             It checks each request in this order; the first check that fails answers with the
             refusal's code and the status of StatusRule, and the order counts: 1. the route,
             matched exactly (notFound; a method the route has not: 405 with Allow, no body);
             2. a request other than GET or HEAD without exactly one Origin equal to the shack's
             origin, or a GET or HEAD with another (forbiddenOrigin); 3. where a body is due,
             exactly one Content-Type of application/json, with or without ;charset=utf-8, and
             no Content-Encoding (unsupportedMediaType); 4. a body above its limit of LinkLimits
             (requestTooLarge): uploadBytesMax for a ReplaceContestFile, settingsBytes for every
             other request to the settings and for a log_import, controlBytes for every other act;
             5. the form: a key not percent-encoded UTF-8, a query not of its form, a GET with a
             body, a body not of the JSON form (invalidRequest; v an integer other than 1:
             unsupportedVersion with the field v), a body whose stationLetter is not the letter
             of its route (invalidRequest with the field station_letter), a SetLogFields with a
             value outside the rule of the station's txPower or propagationMode (invalidRequest
             with its field); 6. the checks of a log_import (CL-003-13); 7. the station's letter,
             of no station of the shack, and a StationChosen whose RankedMessage is of an earlier
             source or of a decoded message the band picture does not keep ('CL-008-03')
             (notFound). Steps 6 and 7 cannot both apply. Every other
             two neighbouring steps can both apply, and the first decides. A refused request
             changes nothing.
             Every request that passes goes to its owner as the operator's request. An answer with a
             ref item answers the request it refers to; its owner gives one without a ref item at
             once, before it takes the next request over that port, and it answers the request just
             given.
             The BrowserPage, the operator link and the agent link take their names from one rule.
             An act is an item that a port of the ShackUI, or of a part of a StationUI, gives its
             owner; an answer is an item with which the owner answers it. A value is an attribute
             such a port takes from its owner, or one of such a part that its station binds. An
             event is an item such a port takes from its owner that is no answer. The name of each
             is its feature's name in snake case, as SettingsFiles writes a name. The value of an
             event's name is the list of those of its events that a BrowserPage is given at its
             socket's opening, in their order; it is empty while there is none. The settings are
             values of the ShackUI alone, and a StationUI shows them from there. These values are
             the exception to what is said of values here: countryFileInUse is not carried, and
             countryFileStatus tells of it; shackId, keptAudioDrives, keptTuneLevels,
             keptTxPowers, keptCommonAudioDrive and stationRecords are not carried,
             since no UI shows them;
             catPlace is carried though no UI shows it, given at the opening and with no tab;
             mostWantedListInUse goes with its date alone; radioList goes only as the answer
             named above. Two values more are made by the operator link from the settings' and
             named here: strategyNames, the name of each of operatingStrategies, and contestNames,
             the id and the name of each of contests, both in the settings' order.
             These are no acts: WantedWorked, which is ranking's; at the ShackUI
             SelectContest; and at a StationUI every request to the settings but SaveShack,
             SelectContest, CreateEntry and DeleteEntry ('CL-005-07').
             An act is a POST to /shack/<name> for the ShackUI and to /stations/<letter>/<name>
             for a StationUI. Its body is one JSON object: v, the constant 1, and the item's
             features, named and written as SettingsFiles writes them. A LogImport goes in parts,
             each a log_import, whose body, answer and status are those of CL-003-13. Every other
             act is answered with status 200 by v and the features of the answer, its ref item
             left out, or by v alone where the owner gives none: the owner has the request, and
             what became of it shows in the values he gives (bandRefusal, refusal). By v alone are
             answered too a StationChosen and a StartCQ while Auto is on; they change nothing,
             since the manual selector is not there ('CL-119-09').
             A refusal or a failure carries its code, that of a StartRefused its reason, the field
             where it has one, and its message (CL-003-12). One whose item has neither a code nor
             a reason has as its code the item's name with a small first letter
             (operatingModeRefused), and carries the item's features as an answer does.
             At the opening of its socket a BrowserPage is given every value whole but those the
             ShackUI shows in a tab of Settings alone, which ShackSettingsSection names with their
             tab. These it is given whole each time it opens their tab, and from then on each
             change of them while that tab is open; it has at most one tab open, and is given no
             change of a value of another. A change of a value of a tab goes with the revision that
             counts it, where one counts it.
             At the opening it is given these events too, in this order: for each station the
             periods Band Activity shows and the one whose RankedList has not come yet, but none
             that a change of the band or OperatingMode has hidden (CL-057-03), of each its
             RankedMessages as ranking last gave them and after them its RankedList; and for each
             station the latest rows of Rx Frequency, decoded messages and own transmissions, at
             most RxFrequencyRows::atOpening, oldest first, each decoded message with its
             RankedMessage, also one of a hidden period.
             Where the latest RankedList of a period given at the opening came without a
             RankedMessage, and one before it of the same period, by the identity of CL-057-03,
             had any, the RankedList given at the opening has the RankedMessages and the source of
             the last one that had any, and every other feature of the latest.
             Each of these events is given once and stands once in the value of its name: a
             RankedMessage that has gone with its period does not go again with its row of Rx
             Frequency; source and messageNumber join the two. From then on the BrowserPage is
             given each change of a value given at the opening and each event as it comes, an event
             by itself and never its list again, at the pace of SocketProtocol. A RankedList that
             comes for a hidden period goes so too and carries hidden, true; every other
             RankedList carries no hidden. The StationUI makes this mark; ranking does not give
             it. Of the events the UIs were given the operator link holds those a BrowserPage is
             given at its socket's opening, and nothing beyond them; they are gone when the
             program ends.
             The message numbers begin anew with each NewSource of a station's receive, which is
             not carried itself: the link counts the station's sources, 1 the first since the
             shack's start, and gives this count as source with each decoded message,
             RankedMessage and RankedList. A RankedMessage carries its decoded message whole, a
             RankedList its PeriodDecoded. A RankedMessage inside a RankedList carries only
             messageNumber, dxpeditionAddressee, rank, resultKind, grey, why and contestResult. In
             a StationChosen the RankedMessage is written as source, messageNumber and
             dxpeditionAddressee. A count or an id of the link is from 0 to maxCount. */
        require 'CL-003-02' { in :>> link = link; }
        require 'CL-003-13' { in :>> link = link; }
        require 'CL-003-07' { in :>> link = link; }
        require 'CL-003-09' { in :>> link = link; }
        require 'CL-003-16' { in :>> link = link; }
        require 'CL-003-12' { in :>> link = link; }
        require 'CL-003-05' { in :>> link = link; }
        require 'CL-003-04' { in :>> link = link; }
        require 'CL-051-02' { in :>> link = link; }
        require 'CL-103-01' { in :>> link = link; }
        require 'CL-103-02' { in :>> link = link; }
        require 'CL-003-17' { in :>> link = link; }
        @FollowsSource {
            reference = "RFC 3986 sections 2.1 and 3.3; RFC 9110 sections 8.3 and 15.5.6";
        }
        @LeftOpen {
            what = "the envelope in which the socket carries the values and the events, as long "
                + "as the BrowserPage and the operator link have the same and each value and "
                + "each event stands under its name";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-003-001'> 'Every flow carried' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 1; }
        enum def LinkFeature {
            enum request; enum setting;
            enum export { doc /* its run: uiKind shackUI */ }
            enum head;
            enum radioList { doc /* The list given on request; its run: uiKind shackUI */ }
        }
        enum def Pushed {
            enum atOpening {
                doc /* Every value but those of a tab, strategyNames and contestNames among them,
                       and the events of the opening; its run: uiKind shackUI. */
            }
            enum valueChange; enum eventGiven;
            enum atOpeningAfterEmptyList {
                doc /* The period's RankedList came again without a RankedMessage before the socket
                       opens: the period is given with its rows. */
            }
        }
        enum def SettingsTab {
            enum 'none';
            enum opened {
                doc /* Each tab opened in turn: its values come whole, and no other tab's; its run:
                       uiKind shackUI. */
            }
        }
        enum def UIKind { enum shackUI; enum stationUI; }
        in feature : LinkFeature default LinkFeature::request { ref :> link.ui; }
        in pushed : Pushed default Pushed::valueChange { ref :> link.socketProtocol; }
        in settingsTab : SettingsTab default SettingsTab::'none' {
            ref :> link.ui; ref :> link.socketProtocol; }
        in uiKind : UIKind default UIKind::stationUI { ref :> link.ui; }
        in refused : Boolean default false { ref :> link.statusRule; }
        enum def HighlightsInRequest {
            enum given;
            enum lacking {
                doc /* A ReplaceContestFile whose contests, and a CreateEntry and an UpdateEntry
                       whose operating strategy, lack the member highlights: each goes to the
                       settings with the highlights SettingsFiles gives its kind and all its other
                       values; its run: uiKind shackUI. */
            }
        }
        in highlightsInRequest : HighlightsInRequest default HighlightsInRequest::given {
            ref :> link.ui; }
        objective { verify 'CL-003-08'; verify 'CL-003-12'; }
    }

    requirement <'CL-003-09'> 'Answers coded for the thin link' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link/page_files.rs; "
                + "crates/shack/src/operator_link/http.rs";
        }
        doc /* Until the shack has ended, the operator link MUST code the files of the BrowserPage
             with gzip where the BrowserPage accepts it, to keep them small on a slow link.
             A successful GET of a file of the BrowserPage goes with gzip when the request's
             Accept-Encoding selects it, else without a coding. gzip is selected when
             Accept-Encoding gives it, by name or by *, a weight above 0 and at least that of
             identity; identity has the weight 1 unless named, or * names it. A coded answer
             keeps its content type, names Accept-Encoding in Vary and carries no length of the
             uncoded body. Every other answer, the BrowserPage itself, its manifest, the export,
             the upload and the socket's messages go without a coding. */
        @FollowsSource { reference = "RFC 9110 sections 8.4 and 12.5.3; RFC 1952"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-003-003'> 'The coding of the answers' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 1; }
        enum def CodingChoice { enum gzip; enum notChosen; enum neither; }
        enum def CodedAnswer { enum file; enum other; }
        in acceptEncoding : CodingChoice default CodingChoice::gzip { ref :> link; }
        in answer : CodedAnswer default CodedAnswer::file { ref :> link.clientBuild; }
        objective { verify 'CL-003-09'; }
    }

    requirement <'CL-003-16'> 'The BrowserPage served' {
        subject link : WsjtRustShack::OperatorLink;
        doc /* Until the shack has ended, the operator link MUST serve the BrowserPage, its files
             and its manifest, so that a browser loads it from the shack's address and installs it
             as an app, with nothing else to install.
             The GET of / gives the BrowserPage, the GET of each script's, style's and icon's name
             that file; each is checked as CL-003-08 checks. They are built into the program and
             hold no value of a station. The BrowserPage carries its build as data-build of its
             body (ClientBuild); the station.status the socket sends at its opening carries the
             program's (SocketProtocol); equal builds mean the BrowserPage is the one served.
             Every answer to the GET of / carries one header x-wsjt-rust-source-commit
             (SourceCommit).
             The manifest names the shack and its icons, has the origin as start and scope and
             the display standalone. */
        @ImplementedIn {
            module = "crates/shack/src/operator_link.rs; "
                + "crates/shack/src/operator_link/page_files.rs; crates/ui/src/page.rs; "
                + "crates/ui/page/index.html; crates/ui/page/page.css; "
                + "crates/ui/page/manifest.webmanifest; crates/ui/page/icon_192.png; "
                + "crates/ui/page/icon_512.png";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-003-007'> 'The BrowserPage, its files and their build' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 1; }
        enum def PageItem { enum page; enum file; enum manifest; }
        in served : PageItem default PageItem::page { ref :> link.clientBuild; }
        in commitKnown : Boolean default true { ref :> link.sourceCommit; }
        objective { verify 'CL-003-16'; }
    }

    requirement <'CL-003-12'> 'Every refusal and failure names its cause and the next step' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link/answers.rs; crates/shack/src/socket.rs; "
                + "crates/ui/src/form.rs; crates/ui/src/form/message.rs";
        }
        doc /* Until the shack has ended, the operator link MUST give with every refusal its
             message: one fixed text for each code, and for each reason of a code, that names the
             cause and, where the operator can do something, the next step; the BrowserPage shows
             it. Where a rule of the UI says 'in words', it is this text of the value named. */
        @LeftOpen {
            what = "the wording of each message that no rule of the UI gives, within this rule";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-02'> 'One socket for each BrowserPage' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link/page_socket.rs; "
                + "crates/shack/src/operator_link/page_feed.rs; "
                + "crates/shack/src/operator_link/websocket.rs; "
                + "crates/shack/src/operator_link/wire.rs; crates/shack/src/socket.rs; "
                + "crates/shack/src/socket/section.rs; crates/shack/src/program/uis.rs";
        }
        doc /* Until the shack has ended, the operator link MUST hold one socket for each
             BrowserPage that opens one, push on it the values, their changes and the events
             'CL-003-08' gives that BrowserPage as they come, at the pace of SocketProtocol and the
             rows of a station only at the detail the BrowserPage has asked for that station, and
             close a socket that is silent or takes nothing of its output, without delaying
             another.
             An opening is checked in this order, each answered without a body, and the first
             decides: the Origin (403), the subprotocol wsjt-rust.v1 (400), one socket beyond
             socketsMax (503). A text message is checked in this order, the first that fails
             answered as a refusal and the socket left open: not JSON (invalidJSON); not an
             object of exactly v, type, id and station, or, where type begins with "settings.", of
             exactly v, type and id, id an integer from 0 to maxCount, type and station strings
             (invalidRequest); v other than 1 (unsupportedVersion); a type the socket does not
             take, an unknown section after "settings." among them (unknownCommand); but for
             settings, a station that is the letter of no station of the shack (notFound). The
             first two cannot both apply; every other two neighbouring checks can both apply, and
             the first decides.
             A socket that takes nothing of its output for outputMs is closed; one that takes some
             of it within that time is not closed for its output, however long the message. One
             closed for its silence or its output ends without a close message. No socket ends for
             its age. A slow socket delays no other. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-005'> 'The sockets, their values and events, and their bounds' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 1; }
        enum def SpectrumDetail { enum off; enum thin; enum detail; }
        enum def ValueChange {
            enum ordinary;
            enum countdownOnly {
                doc /* its runs: spectrumDetail thin, and spectrumDetail off */
            }
            enum fast; enum transmittingChange;
        }
        enum def TabAtSocket {
            enum 'none';
            enum changeInOpenTab {
                doc /* The tab opened is answered with its id, its section and its values whole;
                       then a change of one of them goes, with the revision that counts it. */
            }
            enum replacedByOther {
                doc /* A second tab opened in place of the first, which is shack, whose changes
                       revision counts: a change of the first goes not at all, its revision alone,
                       and one of the second goes. */
            }
            enum closed {
                doc /* The tab closed is answered with its id and the section off; then a change of
                       its values goes not at all. */
            }
            enum unknownSection { doc /* Refused as unknownCommand, and the socket stays. */ }
        }
        enum def SlowSocket {
            enum 'none';
            enum takesSome {
                doc /* The message with the values of a tab takes longer than silentMs, and some of
                       it is taken within each outputMs: it comes whole, and the socket stays; its
                       run: settingsTab changeInOpenTab. */
            }
            enum takesNothing { doc /* The socket is closed after outputMs. */ }
        }
        in spectrumDetail : SpectrumDetail default SpectrumDetail::detail {
            ref :> link.socketProtocol; }
        in change : ValueChange default ValueChange::ordinary { ref :> link.ui; }
        in settingsTab : TabAtSocket default TabAtSocket::'none' { ref :> link.socketProtocol; }
        in slowSocket : SlowSocket default SlowSocket::'none' {
            ref :> link.socketProtocol.outputMs; }
        in transmitRow : Boolean default false { ref :> link.ui; }
        in stationNotAsked : Boolean default false {
            doc /* The rows are of a station whose rows the socket did not ask for. */
            ref :> link.socketProtocol; }
        objective { verify 'CL-003-02'; }
    }

    requirement <'CL-003-05'> 'The link byte log' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link.rs; crates/shack/src/operating_system.rs";
        }
        doc /* Until the shack has ended, the operator link MUST write to the link byte log
             (LinkTrafficLog) one line for each message it pushes, as the message goes out: its
             time on the shack time, its BrowserPage and its bytes; written to fileName in the
             dataDirectory's folder for it ('CL-005-19'); at rotateBytes the file moves to
             link-traffic.1.log in the place of the older one.
             Nothing of it goes on a socket or into an answer; writing it never makes a message
             wait; a line that cannot be written is lost and nothing else changes. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-080-001'> 'The bytes of the link logged' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 1; }
        in rotate : Boolean default false { ref :> link.linkTrafficLog.rotateBytes; }
        in lineNotWritten : Boolean default false { ref :> link.linkTrafficLog.fileName; }
        objective { verify 'CL-003-05'; }
    }

    requirement <'CL-003-13'> 'A log file uploaded in parts' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/log_import.rs; crates/shack/src/log_import/base64.rs; "
                + "crates/shack/src/operator_link/requests.rs; crates/ui/src/form.rs; "
                + "crates/ui/page/link.mjs";
        }
        doc /* When an upload of a log file is reserved, the operator link MUST take the file in
             parts, hand it whole once to the ShackUI as its log import (LogImport, via logFiles
             to the shack log), and answer the last part with its result.
             A reservation and each part are a log_import, a POST to /shack/log_import in the
             form of CL-003-08. The body of a reservation is v, id and total_bytes; that of a
             part the same with start, the bytes before it, and bytes, its 1 to uploadChunkBytes
             bytes as base64 text.
             A reservation's checks follow CL-003-08's, in this order, the first that fails
             answering: 1. an id not a UUID of version 4 in lower case (invalidRequest); 2. a
             total_bytes not an integer (invalidRequest), 0 (outOfRange), above uploadBytesMax
             (requestTooLarge); 3. the upload's own id with another size (stateConflict);
             4. another id while the upload is in uploading and had a reservation or part less
             than UploadLimits::idleSeconds ago (busy). A part's: 1. no bytes (invalidRequest),
             more than uploadChunkBytes (requestTooLarge); 2. an id not the upload's (notFound);
             3. the upload not in uploading, a total_bytes not the reserved size, a start not the
             bytes taken, or an end beyond the reserved size (stateConflict). A reservation's
             checks 3 and 4 cannot both apply, nor a part's 2 and 3; every other two neighbouring
             checks can both apply, and the first decides. After a new start of the program a
             reservation is a new one.
             When the last part has come, the file goes to the shack log. While the shack log
             takes it, every request of the upload waits for the answer.
             A new reservation is answered 201, the upload's own id with its size reserved again
             200, a part that is not the last 202, each with v, id, total_bytes and taken, the
             bytes taken so far. The last part is answered 201 with the ImportResult, or with the
             ImportRefused as a refusal (StatusRule); the upload's own id with its size, reserved
             again after it, is answered with that result again.
             The BrowserPage reserves the upload again by itself when an answer is lost, the one
             exception 'CL-073-01' makes. */
        @FollowsSource { reference = "RFC 9562 section 5.4; RFC 4648 section 4"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-003-005'> 'The upload of a log file' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 1; }
        enum def UploadProgress { enum betweenParts; enum whileImporting; enum afterEnd; }
        in again : Boolean default false { ref :> link.uploadLimits; }
        in afterIdle : Boolean default false { ref :> link.uploadLimits.idleSeconds; }
        in progressAt : UploadProgress default UploadProgress::betweenParts { ref :> link.ui; }
        in refused : Boolean default false { ref :> link.ui; }
        objective { verify 'CL-003-13'; }
    }

    requirement <'CL-003-10'> 'The link stays within its budget' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link/page_socket.rs; "
                + "crates/shack/src/operator_link/page_feed.rs; "
                + "crates/shack/src/operator_link/page_files.rs";
        }
        doc /* The operator link between the shack and its BrowserPages SHOULD stay within
             ThinLinkBudget. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-003-008'> 'The link measured against its budget' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 1; }
        enum def LinkLoad { enum thinBusyBand; enum offIdle; }
        in load : LinkLoad default LinkLoad::thinBusyBand {
            ref :> link.thinLinkBudget.thinBytesPerSecond;
            ref :> link.thinLinkBudget.idleBytesPerSecond; }
        in valueChanged : Boolean default false { ref :> link.thinLinkBudget.statusShownMs; }
        objective { verify 'CL-003-10'; }
    }

    requirement <'CL-003-04'> 'The BrowserPage\'s link to the shack' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/ui/page/link.mjs; crates/ui/page/page.mjs; "
                + "crates/shack/src/operator_link/page_feed.rs";
        }
        doc /* While a BrowserPage is open, the operator link MUST keep its one socket to the shack
             ('CL-003-02'), show every value and every event as stale from a loss of the socket
             until the whole opening of a new one has come, open the new one by itself, and then
             show none of an earlier socket but the values given with the open tab of Settings
             (ShackSettingsSection), stale until the answer with that tab's new ones has come.
             The BrowserPage opens its socket as SocketProtocol says and is connected once the
             whole opening has come ('CL-003-08'), not at its station.status; it then asks again
             the detail of each StationUI it shows ('CL-006-08') and the values of the open tab of
             Settings (CL-227-01).
             The socket is lost when it closes, or when, from its station.status on, the
             BrowserPage has got no message on it for SocketProtocol::silentMs since the last one;
             every message counts, whatever its type, the heartbeat too, but only once it has come
             whole: one that takes longer than silentMs to arrive is silence like any other, also
             among the values given at the opening and as the answer with the values of a tab of
             Settings. An attempt at a socket, also the first at the load, that has not given its
             station.status within silentMs of its beginning is given up; no other message
             lengthens this time. The BrowserPage closes a socket lost by silence and an attempt
             given up, nothing that still comes on it is shown or changes anything, and all goes
             on as after a close. The BrowserPage's timers measure these times: where the browser
             holds them back (a hidden page, a device asleep), the loss is noticed when they run
             again.
             From a loss of the socket until it is connected again, every UI the BrowserPage
             shows keeps its last values and events, each marked stale, and every list of problems
             shows the entry linkLost alone (CL-037-02); the BrowserPage opens a new socket by
             itself, one attempt at a time, as long as it is open. Of a socket lost before its
             opening is whole the UIs show nothing, and nothing they show changes.
             Once connected, the BrowserPage drops every value and every event it has, those of a
             tab opened before and left among them, but for those given with the open tab, and
             shows those of the new socket, all at once, so that after a new start of the program
             it equals a freshly loaded one, but for what CL-227-01 keeps, without a reload. A
             value given at the opening is then a new one and not stale, also where the open tab
             shows it.
             The operator's acts go as requests, not on the socket, and their answers come
             whatever the socket does ('CL-073-01'). */
        @LeftOpen {
            what = "the wait between two attempts at a new socket, at most 5000 ms by the "
                + "BrowserPage's timers; the BrowserPage keeps trying while it is open";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-021-007'> 'A lost socket, its new socket and a new start' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 3; }
        enum def ReturnAt { enum firstAttempt; enum afterThree; }
        enum def SocketLoss {
            enum closed { doc /* The connection is cut. */ }
            enum silent {
                doc /* Every byte is held back in both directions, and nothing closes. */
            }
            enum silentAtOpening {
                doc /* The connection is cut, and the attempt that follows is taken by the network
                       but gives no station.status: the BrowserPage gives it up after silentMs.
                       The attempts of the factor back count from the next one. */
            }
        }
        in back : ReturnAt default ReturnAt::firstAttempt { ref :> link.socketProtocol; }
        in newStart : Boolean default false { ref :> link.ui; ref :> link.socketProtocol; }
        in detailAsked : Boolean default false { ref :> link.socketProtocol; }
        in openingSlow : Boolean default false {
            doc /* A new socket is lost before its opening is whole, and the opening of the next
                   comes slowly, each message within silentMs of the one before: that socket is
                   kept, and the old values stay, stale, with linkLost, until its opening is whole;
                   then the new ones show all at once. */
            ref :> link.socketProtocol; ref :> link.ui; }
        in settingsOpen : Boolean default false {
            doc /* A tab of Settings is open over the loss and asked for again once the opening is
                   whole. The values given at the opening that it shows are then the new ones, not
                   stale; those given with it stay stale until its answer comes. Another tab,
                   opened before the loss and left, shows the values given with it as not known
                   when it is opened on the new socket, until they come. */
            ref :> link.socketProtocol; ref :> link.ui; }
        in loss : SocketLoss default SocketLoss::closed { ref :> link.socketProtocol.silentMs; }
        in quietShack : Boolean default false {
            doc /* Before the loss nothing changes in the shack for longer than silentMs, so that
                   only what the shack sends by itself comes: the socket is not lost by that. */
            ref :> link.socketProtocol.heartbeatMs; }
        objective { verify 'CL-003-04'; }
    }

    requirement <'CL-051-02'> 'A new build of the BrowserPage taken up' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/ui/page/page.mjs; crates/shack/src/operator_link/page_files.rs; "
                + "crates/shack/src/socket.rs";
        }
        doc /* When the whole opening of a socket has come ('CL-003-04') and its station.status
             names a build other than the BrowserPage's own (ClientBuild, 'CL-003-16'), the
             operator link MUST have the BrowserPage load itself again, once for each build in its
             window, and never while the operator is in the middle of an act.
             It waits while, by the values of that opening and their changes since, a station it
             shows has its QSO active, is on the air or has its Tune on, while a confirmation is
             open, while a typed change of the settings has not been given ('CL-227-01'), and while
             a change waits to be given ('CL-073-01').
             It waits while text stands in a box for a new member of any list in the ShackUI's
             Settings, the callsign and the name of a new LoTWStationLocation among them, also
             while another tab is shown, or of the ignore list in a StationUI ('CL-039-04'), a
             detached one too. An emptied box, and one whose overlay is closed, does not hold it.
             It waits while a log import of this BrowserPage runs, whether or not Settings is
             open, and then, since the load would take the import's outcome away unread: for an
             ImportResult, until it has stood in the open tab files and the operator has closed
             Settings after that; for a refusal or no answer, as long as it shows, in the tab
             files or in the result line ('CL-227-01', 'CL-010-16').
             While it waits, for whichever cause, every list of problems shows the entry
             shackUpdated, whose click loads the BrowserPage again at once. An opening that names
             a build it has loaded itself for already shows the entry and loads nothing by itself.
             Nothing loads by itself while the socket is lost; the whole opening of the next one
             decides again.
             A load loses nothing the operator chose: where each UI shows and how is kept by the
             settings (stationUIPlaces, displaySettings). */
        @CoderChoice {
            what = "a box for a new member that holds only blanks holds no text, so the load does "
                + "not wait for it";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-051-006'> 'Another build seen, with and without an act in work' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 3; }
        enum def BuildSeen { enum own; enum other; enum otherReloaded; }
        enum def ActInWork {
            enum noAct;
            enum qsoActive { doc /* its run: build other */ }
            enum onAir { doc /* its run: build other */ }
            enum tuneOn { doc /* its run: build other */ }
            enum confirmationOpen { doc /* its run: build other */ }
            enum settingsTyped { doc /* its run: build other */ }
            enum importRuns { doc /* its run: build other */ }
            enum importOutcomeUnread {
                doc /* An import that was taken has ended while Settings is closed: the load waits
                       until Settings has been opened at the tab files and closed again; its run:
                       build other. */
            }
            enum newMemberTyped {
                doc /* Text stands in the box for a new entry of the ignore list; its run: build
                       other. */
            }
        }
        enum def ChangeOverLoss {
            enum 'none';
            enum qsoBegan {
                doc /* A QSO began meanwhile: nothing loads, neither at the station.status nor once
                       the opening is whole, and shackUpdated shows from then on; its run: build
                       other. */
            }
            enum qsoEnded {
                doc /* A QSO ended meanwhile: nothing loads at the station.status, and the
                       BrowserPage loads itself again once the opening is whole; its run: build
                       other. */
            }
        }
        in build : BuildSeen default BuildSeen::own {
            ref :> link.clientBuild; ref :> link.socketProtocol; }
        in hold : ActInWork default ActInWork::noAct { ref :> link.ui; }
        in changeOverLoss : ChangeOverLoss default ChangeOverLoss::'none' {
            doc /* The build is seen on a new socket after a loss, whose opening comes slowly and
                   whose values differ from the old ones. */
            ref :> link.socketProtocol; ref :> link.ui; }
        objective { verify 'CL-051-02'; }
    }

    requirement <'CL-103-01'> 'An app window of its own' {
        subject link : WsjtRustShack::OperatorLink;
        doc /* The operator link MUST show the BrowserPage in a window of its own, without
             tabs, address bar or toolbars, and each window the BrowserPage opens for a detached
             StationUI ('CL-010-30') as one more such window, and open the main window of the
             Windows user who runs the shack at the size and place it had when it was last closed.
             On the shack's PC the main window is opened, when 'CL-103-02' or 'CL-005-22' says so,
             with Microsoft Edge as an app of the shack's origin (msedge --app=<origin>); where
             Edge cannot be started, the origin is opened in the default browser. Where neither can
             be started, the program tells the operator, on the PC it runs on:
             'Page not opened · <origin>', and the shack goes on.
             The main window on the desktop of the user who runs the shack opens maximised where it
             was closed so, and keeps its size and place over an install too and whoever opens it,
             the shack or a second start of that user; one on another user's desktop opens where
             Edge puts it. The shack sees to it and keeps the place in a file of its own in
             the dataDirectory ('CL-005-19'), since Edge keeps none for the origin
             http://127.0.0.1:<port>. The file is neither a setting nor one of the files
             'CL-005-20' takes over or counts.
             One closed while minimised opens as it stood before that. A place that is on no screen
             is moved onto one. With no place kept, or a file that cannot be read, the main window
             opens where Edge puts it; a file that cannot be written loses only the place. Neither
             is told to the operator, and neither keeps the start from going on. One moved while no
             shack runs opens at the place kept before, and one left open by an end of the process
             by force stays where it is.
             A detached StationUI's window opens where stationUIPlaces keeps it ('CL-010-30'); on
             another PC the browser places the window of the installed app.
             On another PC, an Android phone or an iPhone the BrowserPage is installed as an app
             from the shack's address, by the manifest the operator link serves ('CL-003-16'),
             with nothing else to install; the device trusts the root of the shack's certificate
             chain (WSJT_RUST_TLS_CERT, 'CL-003-07') once.
             The BrowserPage offers no full-screen control: it fills its window. */
        @ImplementedIn {
            module = "crates/shack/src/operating_system.rs; "
                + "crates/shack/src/operating_system/app_windows.rs; "
                + "crates/shack/src/operator_link.rs; crates/shack/src/program/shack.rs; "
                + "crates/shack/src/shack.rs; crates/ui/page/page.mjs; "
                + "crates/ui/page/manifest.webmanifest; crates/ui/page/icon_192.png; "
                + "crates/ui/page/icon_512.png";
        }
        @FollowsSource { reference = "W3C Web Application Manifest (display standalone)"; }
        @LeftOpen {
            what = "the name and the form of the file with the place of the main window, and by "
                + "which means the shack follows and sets that place";
        }
        @CoderChoice {
            what = "the title of a BrowserPage: 'wsjt-rust · <origin>' while it is connected "
                + "('CL-003-04'), 'wsjt-rust · No link · <origin>' while it is not";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-103-001'> 'The app windows on the shack\'s PC and on another device' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 4; }
        enum def WindowDevice {
            enum shacksPC; enum shacksPCWithoutEdge;
            enum shacksPCWithoutBrowser {
                doc /* Neither Edge nor the default browser can be started: the operator is told
                       the origin, and the shack goes on. */
            }
            enum otherPC; enum phone;
        }
        enum def ClosedBefore {
            doc /* How the main window was closed before it opens again. */
            enum notReopened;
            enum withShacksEnd { doc /* It opens at the next start of the shack. */ }
            enum byOperator {
                doc /* The operator closes it while the shack runs, and a second start opens it. */
            }
            enum maximised;
            enum placeOffScreen { doc /* The place kept is on no screen. */ }
            enum noUsableFile { doc /* The file with the place is missing or cannot be read. */ }
        }
        in device : WindowDevice default WindowDevice::shacksPC {
            ref :> link.ui; ref :> link; }
        in detached : Boolean default false { ref :> link.ui; }
        in reopened : ClosedBefore default ClosedBefore::notReopened { ref :> link.ui; }
        objective { verify 'CL-103-01'; }
    }

    requirement <'CL-103-02'> 'One main window, which closes with the program' {
        subject link : WsjtRustShack::OperatorLink;
        doc /* While the shack listens on its PC, however it was started, the operator link MUST
             keep on the desktop of each Windows user there at most one main window that the shack
             or a second start ('CL-005-22') has opened, and leave no app window on the desktop of
             the user who runs the shack once it has ended in order.
             At the shack's start, once the listener listens ('CL-003-07'), the shack goes by the
             main windows that stand on the desktop of the user who runs it:
             Where none stands, it opens one at once, as 'CL-103-01' says.
             Where one stands, left by an earlier run, it opens none and waits until the
             BrowserPage of that one is connected ('CL-003-04'), which is then the main window.
             Where several stand, the first that is connected stays, and the shack closes the
             others.
             Where none that stands is connected within AppWindowLimits::returnMs of the beginning
             of the listening, the shack closes what stands and opens one.
             At most one has two exceptions. A main window that the shack closes at its start and
             that does not close within AppWindowLimits::closesMs, as with a typed change not given
             and the browser's question ('CL-227-01'), stays, and the shack goes on and opens its
             own where none is connected. A main window that appears only after
             AppWindowLimits::opensMs, when another has been opened meanwhile, stays beside that
             one.
             A BrowserPage in a tab of a browser, on another device or on the desktop of another
             Windows user counts for nothing here, connected or not. The new start after a change
             of the callsign ('CL-005-09') opens, closes and awaits no window: the BrowserPages
             open their socket again ('CL-003-04').
             A main window that the shack or a second start has asked for and that does not stand
             yet counts as standing on its desktop for at most AppWindowLimits::opensMs, so that a
             double click on the program's icon gives one window; after that it counts as none.
             From then on, while the shack runs, it opens no window by itself: where a main window
             has been closed, a second start on its desktop opens the next. It closes no window of a
             detached StationUI while it runs.
             When its life has ended after a confirmed closing ('CL-005-09'), one confirmed in
             awaitingSettings among them, the shack stops listening and then closes all its app
             windows on the desktop of the user who runs it, those of detached StationUIs too, also
             where their main window is gone already. A main window that the shack or a second start
             has asked for on that desktop and that does not stand yet when the shack begins to
             close them is awaited and closed too. The program ends, and the end of the PC's
             session goes on, once all these are closed or AppWindowLimits::closesMs have passed
             since that beginning. A window that does not close in that time, or appears only
             later, stays, and the next start takes it as one left by an earlier run. This closing
             asks the operator nothing ('CL-227-01'), and a typed change not given, or a change
             that still waits ('CL-073-01'), is lost with its window. Only where a page could not
             be given shackClosing ('CL-003-07'), since it has no socket then or takes nothing, may
             the browser ask about such a change, and its window is then one that does not close
             in that time.
             The shack closes no window at an end that a new start follows (startsAgain), at a
             refused start and at the end of a second start; for an end of the process by force
             this rule promises nothing. It never closes a tab of a browser, a window on another
             device or one on another user's desktop: their BrowserPages open their socket again
             ('CL-003-04').
             Where Edge cannot be started, the page opens in the default browser ('CL-103-01') at
             each start and at each second start; a page there is no app window, so it is neither
             found, brought to the front nor closed. */
        @ImplementedIn {
            module = "crates/shack/src/shack.rs; crates/shack/src/program/shack.rs; "
                + "crates/shack/src/operating_system/app_windows.rs; "
                + "crates/shack/src/operator_link.rs; crates/ui/page/page.mjs";
        }
        @LeftOpen {
            what = "by which means the shack finds its app windows, tells the main window from the "
                + "others and closes them, as long as it takes no window of another origin and no "
                + "tab of a browser for one of its own";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-103-002'> 'The windows on the shack\'s PC from its start to its end' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 4; }
        enum def WindowsAtStart {
            enum 'none';
            enum leftAndConnects;
            enum leftNotConnecting {
                doc /* The window left is not connected within the time 'CL-103-02' gives it. */
            }
            enum severalLeft;
            enum otherPagesOnly {
                doc /* A page in a tab of a browser and one of another device, both connected. */
            }
        }
        enum def EndOfRun {
            enum confirmed;
            enum pcEnds { doc /* The end of the PC's session. */ }
            enum byForce { doc /* The next start finds the window. */ }
            enum newStart {
                doc /* The callsign changes: the windows stay, and none opens or closes. */
            }
        }
        enum def WindowsAtEnd {
            enum mainWindowOnly;
            enum withDetached;
            enum detachedAlone {
                doc /* The window of a detached StationUI whose main window the operator has
                       closed. */
            }
            enum typedNotGiven {
                doc /* A typed change of the settings is not given: the window closes without a
                       question. */
            }
            enum doesNotClose {
                doc /* A window does not close in the time 'CL-103-02' gives it: the program ends,
                       and the next start finds the window. */
            }
        }
        in windowsAtStart : WindowsAtStart default WindowsAtStart::'none' {
            ref :> link.ui; ref :> link.socketProtocol; }
        in endOfRun : EndOfRun default EndOfRun::confirmed { ref :> link.ui; ref :> link; }
        in windowsAtEnd : WindowsAtEnd default WindowsAtEnd::mainWindowOnly { ref :> link.ui; }
        objective { verify 'CL-103-02'; }
    }

    requirement <'CL-003-17'> 'ShackAgent requests carried to the agent link' {
        subject link : WsjtRustShack::OperatorLink;
        @ImplementedIn {
            module = "crates/shack/src/operator_link.rs; "
                + "crates/shack/src/operator_link/connection.rs; crates/shack/src/agent_link.rs";
        }
        doc /* Until the shack has ended, the operator link MUST hand every request at the MCP
             endpoint to the agent link, and its answer back, unchanged.
             Every request whose path is exactly MCPEndpoint::path, from a browser or a program,
             goes to the agent link as it came, with the shack's origin ('CL-003-07'); the agent
             link's answer goes back with its status, fields and body as they came, and
             AnswerHeaders added. The operator link reads a body at that path up to
             MCPEndpoint::bodyBytesMax and one byte more and hands on what it read. It checks and
             refuses nothing of such a request: the checks of 'CL-003-08' are not made, those of
             'CL-012-01' are. A path with anything after it is the operator link's own
             ('CL-003-08'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-003-009'> 'An agent request carried' {
        subject link : WsjtRustShack::OperatorLink;
        @CaseLevel { level = 1; }
        in fromBrowser : Boolean default false { ref :> link; ref :> link.ui; }
        in oversize : Boolean default false { ref :> link; }
        in pathExtended : Boolean default false { ref :> link.statusRule; }
        objective { verify 'CL-003-17'; }
    }

    requirement <'CL-012-01'> 'The MCP endpoint' {
        subject link : WsjtRustShack::AgentLink;
        @ImplementedIn {
            module = "crates/shack/src/agent_link.rs; crates/shack/src/operator_link/answers.rs";
        }
        doc /* Until the shack has ended, the agent link MUST answer each request the operator
             link hands it ('CL-003-17') by the Model Context Protocol in the versions of
             ProtocolVersions, with one answer: it puts the request through the checks below and
             hands a tools/list or a tools/call to its tools ('CL-012-02').
             It asks an agent for no authorization: the agent reaches the endpoint with the
             shack's address alone, as a browser reaches the BrowserPage ('CL-003-07'), and an
             Authorization field is not read.
             It serves the protocol's Streamable HTTP at MCPEndpoint::path; a status in this rule
             is the HTTP status of its answer. It answers a 405 and a notification's 202 without a
             body and every other request with one JSON object: a JSON-RPC result, also one that
             carries a tool error ('CL-012-02'), with status 200, and a refusal with the status
             its check gives. It opens no event stream, gives no session and sends the agent no
             request of its own; it reads neither Accept nor Mcp-Session-Id nor Last-Event-ID. Of
             the fields of its answer it sets Content-Type application/json on every answer with a
             body and Allow POST on a 405, and no other.
             The checks of a request (MCPRequestFields), in this order; the first that fails
             answers, and the order counts:
             1. A method other than POST is answered 405 with Allow POST.
             2. A request with no Origin passes, and one with exactly one, equal character for
             character to the shack's origin; any other is refused with forbiddenOrigin.
             3. A request with a query, also an empty one, is refused with invalidRequest.
             4. A Content-Type of application/json or application/json;charset=utf-8, with
             letters in any case and white space around each part ignored, passes; any other,
             and none, is refused with unsupportedMediaType.
             5. A body above MCPEndpoint::bodyBytesMax bytes is refused with requestTooLarge.
             6. The body is one JSON-RPC 2.0 request or notification; otherwise it is refused as
             JSON-RPC 2.0 says, with the request's id where it has one of a string or an
             integer, else null. A request without id is a notification: one whose method
             begins with notifications/ is answered 202 and changes nothing, whatever its version
             and headers; any other is refused with JSON-RPC 2.0's Invalid Request, with id null.
             Each refusal of this check has status 400.
             7. The version. With metaVersionGiven the request is refused as invalid params when
             metaVersion is absent or metaCapabilitiesGiven is false; as a version not offered
             when metaVersion is not ProtocolVersions::modern; as headers that do not match when
             protocolVersionHeader differs from metaVersion, methodHeader from rpcMethod or, for
             tools/call, nameHeader from rpcName (an absent value differs from a present one);
             otherwise it is of the modern version. Without metaVersionGiven an initialize is the
             handshake, answered whatever its headers with the version it asks for when that is
             a handshake one, else with the first handshake one; any other method is refused as
             headers that do not match when protocolVersionHeader is absent or
             ProtocolVersions::modern, as a version not offered when it is no handshake one, and
             is otherwise of that handshake version. Each of these refusals has status 400. With
             metaVersionGiven invalid params and a version not offered can both apply (the
             capabilities missing, the version another), and invalid params decides; a version
             not offered and headers that do not match can both apply, and the version decides.
             Without metaVersionGiven headers that do not match and a version not offered cannot
             both apply.
             8. A request of the modern version is answered for server/discover, ping, tools/list
             and tools/call, one of a handshake version for ping, tools/list and tools/call; any
             other method is refused as a method not found, with status 404 in the modern version
             and 200 in a handshake one.
             Every other two neighbouring checks can both apply, and the first decides.
             The JSON-RPC error codes of these refusals: invalid params -32602, headers that do
             not match -32020, a version not offered -32022 with the data supported
             (ProtocolVersions in their order) and requested (the version the request named),
             and a method not found -32601.
             Every result of the modern version carries resultType "complete" and, in its _meta
             under io.modelcontextprotocol/serverInfo, the endpoint's name MCPEndpoint::serverName
             and the program's version (station.status, SocketProtocol); the result of ping is
             these two alone. server/discover gives supportedVersions (ProtocolVersions in their
             order), the capabilities, the instructions and the caching hints ttlMs and
             cacheScope. The answers of server/discover and of tools/list carry the caching
             hints MCPEndpoint::ttlMs and MCPEndpoint::cacheScope: the instructions name the
             callsign, which can change. A result of a handshake version carries no resultType and
             no _meta: ping gives an empty object, and initialize gives protocolVersion, the
             capabilities, serverInfo with MCPEndpoint::serverName and the program's version, and
             the instructions. The key names under _meta are as the modern version names them.
             The capabilities are the tools, whose list does not change (listChanged false). The
             instructions name the shack by its callsign and say how to work it: read the values
             before an act, give with a change of the settings the revision read
             (SaveShack::expectedRevision) but for a view change ('CL-005-07'), and read anew
             after a refusal before acting again. */
        require 'CL-012-02' { in :>> link = link; }
        @FollowsSource {
            reference = "Model Context Protocol 2026-07-28, 2025-11-25 and 2025-06-18: base "
                + "protocol, versioning, Streamable HTTP transport, server/discover and "
                + "initialize, and its authorization, which it makes optional; JSON-RPC 2.0";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-020-005'> 'The MCP endpoint, its versions and its refusals' {
        subject link : WsjtRustShack::AgentLink;
        @CaseLevel { level = 3; }
        enum def RequestVersion { enum modern; enum handshake; }
        enum def EndpointMethod {
            enum toolsCall; enum discover; enum ping; enum notification;
            enum initialize { doc /* its run: version handshake */ }
            enum initializeOther { doc /* its run: version handshake */ }
        }
        enum def EndpointRefusal {
            enum noRefusal; enum notPost; enum otherOrigin; enum withQuery; enum otherContentType;
            enum bodyTooLarge; enum notJsonRpc; enum noMetaVersion; enum versionNotOffered;
            enum headersDiffer; enum methodNotFound; enum noClientCapabilities;
        }
        in version : RequestVersion default RequestVersion::modern {
            ref :> link.protocolVersions; }
        in method : EndpointMethod default EndpointMethod::toolsCall { ref :> link; }
        in refusal : EndpointRefusal default EndpointRefusal::noRefusal {
            ref :> link.mcpEndpoint; ref :> link.statusRule; }
        objective { verify 'CL-012-01'; }
    }

    requirement <'CL-012-02'> 'The operator\'s acts as tools' {
        subject link : WsjtRustShack::AgentLink;
        @ImplementedIn {
            module = "crates/shack/src/agent_link.rs; crates/shack/src/agent_link/tools.rs; "
                + "crates/shack/src/operator_link/requests.rs; crates/shack/src/log_import.rs; "
                + "crates/shack/src/program/uis.rs";
        }
        doc /* When a tools/list or a tools/call passes the checks of 'CL-012-01', the agent link
             MUST answer the tools/list with its tools (ToolCatalog), and give each tools/call to
             the owner of the act it names as that act's request, answering it with the owner's
             answer as it came (ToolResult).
             The agent's acts are the operator's: every request the operator link takes from a
             BrowserPage ('CL-003-08') an agent gives by a tool, to the same owner, which takes,
             refuses or fails it as the operator's; an agent can do nothing more. The shack does
             not check that only one of the two works it (operatorOrAgent): it takes each request
             as it comes, an Emergency halt of the operator among them. What the agent reads is
             every value a BrowserPage is given, at its socket's opening or with a tab of Settings,
             each whole and whether or not a tab is open anywhere, that of an event's name among
             them, and radioList ('CL-003-08').
             The tools: readTool reads one value, named by viewArgument, with stationArgument, a
             station's letter, for a value of a station; shackTool gives the request of an act in
             the ShackUI, and stationTool that of an act in the StationUI of the station
             stationArgument names. Each of the two names its request by requestArgument and
             carries the request's body as bodyArgument, an object; so shackTool gives a log file
             in parts, each a log_import ('CL-003-13').
             tools/list gives every tool with its input and output schemas, readTool first.
             readTool is marked read-only (readOnlyHint), shackTool and stationTool destructive
             and not idempotent (destructiveHint true, idempotentHint false). Each tool has a title
             and a description that names what it does and each value or request it takes.
             Every input and output schema is a JSON Schema object with additionalProperties
             false. An input schema has exactly the arguments of its tool, all required but
             stationArgument of readTool; viewArgument is an enumeration of the names of the
             values the agent reads, requestArgument one of the names of the requests the operator
             link takes from the tool's UI ('CL-003-08'), stationArgument a letter of A to F.
             The body's own form is no schema of the tool: it is the request's body as the
             operator link takes it ('CL-003-08'). The output schema is ToolResult: v the
             constant 1, tool a string, status an integer and result any JSON value, all four
             required.
             The result of a tools/call carries ToolResult as its structuredContent, the same JSON
             as its one text content, and isError true when ToolResult::status is 400 or more,
             false otherwise. The bytes of a file in a body are base64 text.
             The checks of a tools/call, in this order; the first that fails answers, and the
             order counts; nothing that fails one reaches an owner:
             1. A tools/call whose rpcName (MCPRequestFields) is no tool's is refused as the
             protocol refuses an unknown tool.
             2. A tools/call whose arguments are neither absent nor an object is refused as the
             protocol refuses invalid params. The refusals of checks 1 and 2 are JSON-RPC errors
             with status 400 in the modern version and 200 in a handshake one.
             Checks 3 to 6 answer with a tool error: a JSON-RPC result with status 200 whose
             ToolResult::status is that of its code by StatusRule.
             3. The tool's form: arguments that are missing, unknown or of the wrong type, a
             viewArgument that names no value the agent reads and a request the tool's UI does not
             take are invalidRequest with the field. Of several, the field names an unknown
             argument first (the first in the order of the names' characters), then a missing one
             (in the schema's order), then one of the wrong type or value (in the schema's order).
             4. A body above its LinkLimits, as the operator link refuses it ('CL-003-08'), is
             requestTooLarge; its bytes are those of its JSON text.
             5. The body's form, as the operator link checks it ('CL-003-08'), a stationLetter
             against stationArgument: invalidRequest, or unsupportedVersion for a v that is an
             integer other than 1, with the field of the fault, its path in the body.
             6. The checks of a log_import ('CL-003-13'), each with its code; a value not given
             since the shack's start, a letter of no station of the shack and a StationChosen that
             the operator link does not find ('CL-003-08') are notFound. The value of an event's
             name is never one not given: an empty list is given as an empty list.
             7. Then the owner.
             Checks 2 and 3 cannot both fail: arguments that are no object have no form to test,
             and absent arguments are taken as an empty object, which check 3 tests. Every other
             two neighbouring checks can both apply, and the first decides.
             An answer or a value is given whole, whatever its size. A refusal or a failure of an
             owner is a tool error, never a JSON-RPC error, given as it came with its code and its
             message ('CL-003-12'), its ToolResult::status by StatusRule. */
        @FollowsSource {
            reference = "Model Context Protocol 2026-07-28, 2025-11-25 and 2025-06-18: tools "
                + "(tools/list, tools/call, inputSchema, outputSchema, structuredContent, "
                + "isError, annotations); RFC 4648 section 4";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-020-001'> 'The operator\'s acts through the tools' {
        subject link : WsjtRustShack::AgentLink;
        @CaseLevel { level = 1; }
        enum def ToolUse {
            enum readValue; enum readStationValue;
            enum readEvents { doc /* The agent reads the events of one name. */ }
            enum shackAct; enum stationAct; enum logFileUploaded; enum list; enum refusedByOwner;
        }
        enum def ToolFault {
            enum noFault; enum unknownTool; enum argumentsNoObject; enum toolForm;
            enum tooLarge { doc /* its run: toolUse shackAct */ }
            enum bodyForm { doc /* its run: toolUse shackAct */ }
            enum notGiven;
            enum noSuchStation { doc /* its run: toolUse readStationValue */ }
        }
        in toolUse : ToolUse default ToolUse::readValue { ref :> link.toolCatalog; ref :> link.ui; }
        in fault : ToolFault default ToolFault::noFault {
            ref :> link.toolCatalog; ref :> link.statusRule; }
        objective { verify 'CL-012-02'; }
    }
}
