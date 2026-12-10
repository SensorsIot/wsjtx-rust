package WstxOperatingSelection {
    private import ScalarValues::*;
    private import WstxSupervisorPart::Supervisor;
    private import WstxShack::Backend;
    private import WstxProfileAccess::ConnectionType;
    private import WstxTransmitControl::SystemHalt;
    private import WstxAutoControl::HaltAutoOperation;
    private import WstxQsoControl::StopQSO;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::NotStated;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* The OperatingMode and band the station operates on: how they are selected, and what
         the station's OperatingMode and band are. */

    requirement <'CL-008-07'> 'Band and OperatingMode selected' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* When the operator or an agent selects a band or an OperatingMode, the supervisor
             MUST make it the selection once the station does not transmit, give the radio
             its dial and tell whether the radio took it; the selection changes only by an
             admitted SelectOperatingMode or SelectBand carried out, a dial taken (CL-008-18)
             and the saved selection taken up or let go (WstxStartup::'CL-045-01'), and the
             station's OperatingMode is that of the selection (Selection).
             A SelectOperatingMode or SelectBand passes the checks of
             WstxStationAuthority::'CL-006-07' and then these, in this order; a refusal
             (SelectionRefused) changes nothing. Another operating revision than the station's:
             revisionConflict. Another selection waiting or pending: busy.
             The band is the band of SelectBand, else the band of the selection, else the
             band of a working frequency of the OperatingMode (BandFrequency) that is the dial
             radio control confirms on its ready connection; without one: selectBandFirst. A
             nominalHz that is no working frequency of the OperatingMode on the band:
             selectionUnavailable. selectBandFirst applies only to a SelectOperatingMode and the
             nominalHz check only to a SelectBand, so these two cannot both apply.
             The OperatingMode is that of SelectOperatingMode, else the station's
             OperatingMode: a band keeps the OperatingMode and an OperatingMode keeps the band.
             A band without a working frequency for the OperatingMode: selectionUnavailable. A
             frequency outside the transmit ranges of the profile's radio, while
             RadioStatus::txRanges names any: selectionUnavailable; an empty txRanges refuses
             nothing. A band without a working frequency gives no frequency to check against
             the transmit ranges, and for a SelectOperatingMode no band known gives no band to
             check against the working frequencies: so a band without a working frequency cannot
             apply together with selectBandFirst, nor with a frequency outside the transmit
             ranges.
             On a profile that controls its radio by CAT, radio control's connection not ready
             (RadioStatus::link in none of the states of a ready connection,
             WstxCatControl::RadioLink::live::connected): radioUnavailable. On a profile of a
             radio's native connection, its adapter not ready
             (WstxFlexControl::SessionStatus::ready false): radioUnavailable.
             Every other two neighbouring checks can both apply, and the first decides.
             An admitted selection counts the operating revision up by one at once. It is
             carried out at once, but while the station transmits (TransmitStatus::condition
             keying, playing, checking or halting) it waits, its phase waiting, and is carried
             out when the station has stopped transmitting. Carried out, it becomes the selection:
             the OperatingMode, the band and the frequency asked for. A selection that waits
             when AutoOperation goes on, or when a Halt comes (WstxStationAuthority::'CL-006-07'),
             is not carried out: its phase becomes cancelled.
             On a profile that controls its radio by CAT, a selection carried out goes to the
             radio in the WantedDial of its change (CL-005-15), and the DialHeld, DialFailed
             or DialRefused that names that WantedDial answers it. On a profile of a radio's
             native connection the supervisor gives the adapter TuneRadio with the frequency
             of each selection carried out, and the RadioTuned, TuneRefused or TuneFailed that
             names that TuneRadio answers it. On a profile on which radio control controls no
             radio, a selection is applied when it is carried out.
             A saved selection taken to the radio at station start is pending in the same way
             until its request is answered (WstxStartup::'CL-045-01').
             A selection whose request is refused or fails stays as it was set: its phase is
             failed with the error radio control or the adapter gave, invalidRequest for a
             DialRefused, unavailable for a TuneRefused; after a failure radio control reports
             the radio not ready (WstxCatControl::'CL-009-09'). */
        require WstxFlexSession::'CL-013-07' { in :>> adapter = backend.flexAdapter; }
        assume 'CL-005-15' { in :>> supervisor = supervisor; in :>> backend = backend; }
        @DiffersFromSource {
            what = "WSJT-X at the behaviour baseline refuses a change of the dial while it "
                + "transmits or tunes, with 'Stop transmitting or tuning before changing the dial "
                + "frequency.' (MainWindow::nominalFrequencyChangeAllowed); the station keeps the "
                + "selection and carries it out when it has stopped transmitting ('CL-008-07').";
        }
        assume WstxStartup::'CL-045-01' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def Selection {
        doc /* The latest selection of band or OperatingMode: waiting while the station
             transmits, pending while radio control, or the adapter of a native connection,
             sets it. A SelectOperatingMode or SelectBand that a rule of CL-008-07 refuses
             changes nothing. Every other event in a state with no transition for it leaves the
             state as it is. The answers, the WantedDials, the TuneRadio, SelectionStatus and
             the items of the OperatingMode are given whatever the state, as CL-006-07,
             CL-008-07, CL-005-15, CL-008-18 and WstxStartup::'CL-045-01' say. */
        ref part supervisor : Supervisor;
        attribute admitted : Boolean {
            doc /* True from the admission of a selection (CL-008-07) until it leaves idle. */ }
        attribute transmitting : Boolean {
            doc /* True while TransmitStatus::condition is keying, playing, checking or
                 halting, as the supervisor last had it (CL-008-07). */ }
        attribute haltGiven : Boolean {
            doc /* True from a Halt of the operator or an agent (WstxStationAuthority::'CL-006-07')
                 while a selection waits, until it leaves waiting. */ }
        attribute autoOn : Boolean {
            doc /* True while AutoOperation is on (WstxStationAuthority::'CL-119-09'). */ }
        attribute withRadio : Boolean {
            doc /* True on a profile that controls its radio by CAT or by its native
                 connection. */ }
        attribute startRequest : Boolean {
            doc /* True from the request that takes the saved selection to the radio
                 (WstxStartup::'CL-045-01'), on a profile that controls its radio by CAT or by
                 its native connection, until it is answered; false otherwise. */ }
        attribute answered : Boolean {
            doc /* True from the DialHeld, DialFailed, DialRefused, RadioTuned, TuneRefused or
                 TuneFailed that answers the request of the pending selection until settled;
                 false otherwise. */ }

        entry; then idle;
        state idle;
        state waiting;
        state pending;

        transition admittedWaits first idle accept when admitted and transmitting
            then waiting;
        transition carriedOut first idle accept when admitted and not transmitting and withRadio
            do action {
                send new SystemHalt() via supervisor.txControl;
                send new HaltAutoOperation() via supervisor.auto;
                send new StopQSO(halt = true) via supervisor.qso;
            }
            then pending;
        transition applied first idle
            accept when admitted and not transmitting and not withRadio
            do action {
                send new SystemHalt() via supervisor.txControl;
                send new HaltAutoOperation() via supervisor.auto;
                send new StopQSO(halt = true) via supervisor.qso;
            }
            then idle { doc /* Its phase is applied. */ }
        transition startTaken first idle accept when startRequest and not admitted
            then pending;
        transition haltCancelled first waiting accept when haltGiven then idle {
            doc /* Its phase is cancelled; nothing is carried out. */ }
        transition waitEnded first waiting
            accept when not transmitting and not autoOn and withRadio
            do action {
                send new SystemHalt() via supervisor.txControl;
                send new HaltAutoOperation() via supervisor.auto;
                send new StopQSO(halt = true) via supervisor.qso;
            }
            then pending;
        transition waitEndedApplied first waiting
            accept when not transmitting and not autoOn and not withRadio
            do action {
                send new SystemHalt() via supervisor.txControl;
                send new HaltAutoOperation() via supervisor.auto;
                send new StopQSO(halt = true) via supervisor.qso;
            }
            then idle { doc /* Its phase is applied. */ }
        transition cancelled first waiting accept when autoOn then idle {
            doc /* Its phase is cancelled; nothing is carried out. */ }
        transition settled first pending accept when answered then idle;
    }

    attribute def BandFrequency {
        doc /* The dial frequency of a band for an OperatingMode: SelectBand::nominalHz, else
             the first working frequency of the OperatingMode on the band in the shack's
             WstxStationCommands::WorkingFrequencies, among the entries of the station's
             region. A band with none has no frequency for the OperatingMode.
             WSJT-X's default list: the FT8 and FT4 entries of WSJT-X's default list of
             frequencies, each with its region, in its order, the preferred entry of an
             OperatingMode on a band first. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: models/FrequencyList.cpp, the "
                + "FT8 and FT4 entries of the default frequency list and the region filter; "
                + "Configuration.cpp, the IARU region of Settings > Frequencies";
        }
    }

    verification <'TC-009-005'> 'A selection of band or OperatingMode' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def SelectionTrigger { enum selectBand; enum selectOperatingMode; }
        enum def BandSource {
            enum selection;
            enum dial { doc /* Needs a SelectOperatingMode with no band selected. */ }
        }
        enum def ControlKind { enum cat; enum noRadio; enum native; }
        enum def AdmittedMoment {
            enum notTransmitting;
            enum transmitting;
            enum autoOnWhileWaiting { doc /* Needs a selection admitted while transmitting. */ }
        }
        in trigger : SelectionTrigger default SelectionTrigger::selectBand {
            ref varies :> supervisor.webOperations.selectBand;
            ref variesToo :> supervisor.webOperations.selectOperatingMode; }
        in bandSource : BandSource default BandSource::selection {
            ref varies :> supervisor.control.status.facts; }
        in nominalHz : Boolean default false {
            ref varies :> supervisor.webOperations.selectBand.nominalHz; }
        in oneRegion : Boolean default false {
            ref varies :> supervisor.profile.shackSettings.document.settings.frequencies.region; }
        in control : ControlKind default ControlKind::cat {
            ref varies :> supervisor.profile.saved.document.config.radio.control;
            ref variesToo :> supervisor.profile.saved.document.config.native; }
        in moment : AdmittedMoment default AdmittedMoment::notTransmitting {
            ref varies :> supervisor.txControl.status;
            ref variesToo :> supervisor.auto.activity; }
        objective { verify 'CL-008-07'; }
    }

    requirement <'CL-008-20'> 'A selection carried out or a change made at the radio halts' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* When a SelectBand or a SelectOperatingMode is carried out (CL-008-07, Selection),
             or radio control reports the frequency or the RadioMode changed at the radio
             (ChangedAtRadio, WstxRadioSetup::'CL-044-10'), the supervisor MUST halt the station
             as a Halt does (WstxStationAuthority::'CL-006-07').
             The SystemHalt carries a commandId the supervisor makes, a UUID of version 4 in
             lower case; its HaltReceipt and qso's answer to the StopQSO go on no port. For a
             selection carried out the halt goes before the WantedDial or the TuneRadio of
             that selection and before the QSOContext that carries its band or OperatingMode
             (WstxStationAuthority::'CL-005-08'). */
        assume WstxRadioSetup::'CL-044-10' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume 'CL-008-07' { in :>> supervisor = supervisor; in :>> backend = backend; }
        require WstxTransmitState::'CL-009-16' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        require WstxAutoMode::'CL-081-01' {
            in :>> auto = backend.operating.auto; in :>> backend = backend; }
        require WstxStandardQso::'CL-010-27' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        @DiffersFromSource {
            what = "WSJT-X at the behaviour baseline halts a transmission and switches Auto Tx off "
                + "at a band change only when the operator's change moves the Tx frequency out of "
                + "the waterfall (MainWindow::applyBandChange), and follows a dial changed at the "
                + "radio without a halt; a selection carried out and a change made at the radio "
                + "halt the station ('CL-008-20').";
        }
        @NotStated {
            what = "Whether a frequency or a RadioMode changed at a FlexRadio by another client "
                + "of its slice is a change: the Flex adapter reports none. Meanwhile on a "
                + "profile of a radio's native connection only a selection carried out halts.";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-009-015'> 'A selection carried out or a change made at the radio halts' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def ChangeSource {
            enum changedAtRadio;
            enum selectionCarriedOut;
            enum selectionAfterWait;
            enum dialTaken { doc /* Needs no band selected. */ }
            enum stationStart { doc /* Needs a saved selection. */ }
        }
        in source : ChangeSource default ChangeSource::changedAtRadio {
            ref varies :> supervisor.control.changedAtRadio;
            ref variesToo :> supervisor.webOperations.selectBand;
            ref variesAlso :> supervisor.control.status.facts;
            ref variesAsWell :> supervisor.profile.memory.memory.station.lastSelection; }
        objective { verify 'CL-008-20'; }
    }

    requirement <'CL-005-15'> 'The radio given the wanted dial' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* While the station runs, the supervisor MUST keep radio control given the dial the
             station wants (WantedDial), on every profile but one of a radio's native
             connection, and take radio control's answer to each.
             A WantedDial carries the frequency of the selection, absent while no band is
             selected, and the station's band. It is given at station start, and with every
             change of the selection's frequency, by a selection (CL-008-07), a dial taken
             (CL-008-18) or the saved selection taken up or let go
             (WstxStartup::'CL-045-01'), and of the station's band (CL-008-11).
             Radio control answers each WantedDial with the DialHeld, DialFailed or
             DialRefused that names it (WstxRadioSetup::'CL-044-10'). The answer to the
             WantedDial of a pending selection's change ends that pending (Selection,
             CL-008-07, WstxStartup::'CL-045-01'). */
        require WstxRadioSetup::'CL-044-10' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume 'CL-008-07' { in :>> supervisor = supervisor; in :>> backend = backend; }
        assume 'CL-008-18' { in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxStartup::'CL-045-01' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        assume 'CL-008-11' { in :>> supervisor = supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-005-013'> 'The wanted dial given to radio control' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def DialTrigger { enum stationStart; enum selectionChanged; enum stationBandChanged; }
        in trigger : DialTrigger default DialTrigger::selectionChanged {
            ref varies :> supervisor.profile.open;
            ref variesToo :> supervisor.webOperations.selectBand;
            ref variesAlso :> supervisor.control.status.facts; }
        in connectionType : ConnectionType default ConnectionType::'standard' {
            ref varies :> supervisor.profile.saved.document.config.native; }
        objective { verify 'CL-005-15'; }
    }

    requirement <'CL-008-11'> 'The station\'s band held' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* While the station runs, the supervisor MUST hold the station's band, from the
             selection and the dial the radio confirms.
             The station's band is the band of the selection while a band is selected: a
             dial changed at the radio then changes no band.
             While no band is selected it is the ADIF band, in lower case, of the dial radio
             control confirms on its ready connection when that dial lies in one; absent when
             neither is known.
             It follows each RadioStatus whose facts name the confirmed dial
             (WstxRadioFacts::'CL-008-05'), and each change of the selection's band, by a
             selection (CL-008-07), a dial taken (CL-008-18) or the saved selection taken up
             or let go (WstxStartup::'CL-045-01'). */
        assume WstxRadioFacts::'CL-008-05' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume 'CL-008-07' { in :>> supervisor = supervisor; in :>> backend = backend; }
        assume 'CL-008-18' { in :>> supervisor = supervisor; in :>> backend = backend; }
        assume WstxStartup::'CL-045-01' {
            in :>> supervisor = supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-009-008'> 'The station\'s band from the dial or the selection' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def BandSource {
            enum dial { doc /* Needs no band selected. */ }
            enum selection;
            enum dialElsewhere {
                doc /* A band selected and a dial confirmed in another band. */ }
            enum unknown;
        }
        in source : BandSource default BandSource::selection {
            ref varies :> supervisor.control.status.facts;
            ref variesToo :> supervisor.webOperations.selectBand; }
        objective { verify 'CL-008-11'; }
    }

    requirement <'CL-008-18'> 'The radio\'s dial taken as the selection' {
        subject supervisor : Supervisor;
        in ref backend : Backend;
        doc /* When radio control confirms on its ready connection a dial that is a working
             frequency of the OperatingMode (BandFrequency) while no band is selected and no
             selection waits or is pending, the supervisor MUST take that dial as the
             selection.
             It acts on each RadioStatus whose facts name the confirmed dial
             (WstxRadioFacts::'CL-008-05').
             A dial outside the radio's transmit ranges (while RadioStatus::txRanges names any)
             is not taken.
             A dial taken counts no operating revision and changes no OperatingMode. It counts
             as a selected band: no later dial is taken while it stands. */
        assume WstxRadioFacts::'CL-008-05' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-009-014'> 'A dial taken while no band is selected' {
        subject supervisor : Supervisor;
        @CaseLevel { level = 1; }
        enum def DialReading {
            enum workingFrequency;
            enum otherFrequency { doc /* Needs no band selected. */ }
            enum outsideTxRanges {
                doc /* A working frequency outside RadioStatus::txRanges, which name ranges:
                     needs no band selected. */ }
        }
        enum def Pending { enum none; enum selectionPending { doc /* Needs no band selected. */ } }
        in bandSelected : Boolean default true {
            ref varies :> supervisor.webOperations.selectBand; }
        in dial : DialReading default DialReading::workingFrequency {
            ref varies :> supervisor.control.status.facts;
            ref variesToo :> supervisor.control.status.txRanges; }
        in pending : Pending default Pending::none { ref varies :> supervisor.control.dialHeld; }
        objective { verify 'CL-008-18'; }
    }
}
