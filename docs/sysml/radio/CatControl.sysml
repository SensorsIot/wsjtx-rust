package WstxCatControl {
    private import WstxTerms::Limits;
    private import ScalarValues::*;
    private import WstxRadioPart::RadioService;
    private import WstxRadioControl::ControlAssignment;
    private import WstxRadioControl::OpenRadio;
    private import WstxRadioControl::AccessFailed;
    private import WstxRadioControl::CloseRadio;
    private import WstxRadioControl::RadioClosed;
    private import WstxRadioControl::CloseFailed;
    private import WstxStationCommands::StationRunEnds;
    private import WstxStationCommands::NewAttempt;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::NotStated;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-008-04'> 'The connection to the profile\'s radio' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, radio control MUST connect the profile's radio by itself
             by the rules of its radio, keep it connected while the profile controls it by CAT,
             connect again after a failure, but make no further attempt after a port that did
             not close, and reach no radio otherwise (RadioLink, LinkTimes).
             It follows the last ControlAssignment the supervisor gave, at station start and
             with every change (WstxStationAuthority::'CL-005-08'). The
             profile controls a radio by CAT when ControlSelection::controlMode is cat, the radio is
             one of the catalogue (RigModel), its rules take the endpoint, and
             ControlAssignment::native is false.
             An endpoint the radio's rules do not take opens no port; RadioStatus::error is
             invalidConfiguration.
             With a profile that controls a radio by CAT, radio control makes one attempt
             at once at station start and for every assignment that is another radio
             connection (ControlAssignment). No attempt is made while a DiscoverRadio is
             carried out or waits (CL-044-15): at station start the first attempt follows when
             the DiscoverRadio of station start is answered. For such an
             assignment the connection that exists is closed first, and the attempt follows
             when its port is closed. Any other assignment keeps the connection, and the
             held settings take its values (CL-044-10).
             An attempt opens the port (OpenRadio) and asks the radio for its frequency as
             the radio's rules say; the connection is ready when the radio has answered with
             one, the first fact of the connection (CL-008-05). An attempt ends within
             connectMaxMs; without an answer the port is closed and the error is that of the
             last read. A PortFailed in connecting ends
             the attempt at once with its error.
             The CAT adapter's answers that count are those that name the attempt's
             OpenRadio or the connection's CloseRadio, and a PortFailed of the connection's
             port (WstxCatAdapter::'CL-008-16'). Each read of an attempt and of a cycle is a
             CATExchange on that port (CL-008-06).
             After a failed attempt, and after a connection that was lost, whose port is
             closed, the next attempt follows after firstRetrySeconds; after each further
             failure in a row the wait is twice as long, up to maxRetrySeconds. The wait
             starts when radio control finds the failure; a wait that has long passed
             gives one attempt. One attempt is in work at a time. The row of failures
             starts anew when a connection is ready, and not before. An attempt whose
             OpenRadio fails (AccessFailed) is a failed attempt.
             A CheckRequest while radio control waits for the next attempt makes it at
             once (CL-009-11).
             A port that does not close (CloseFailed) is left alone: the state is
             quarantined with failedClose, no attempt follows for as long as the StationRun
             lasts, whatever assignment comes, and RadioStatus reports it to the end of the
             StationRun (link quarantined, error failedClose). Neither a Tune check nor a
             NewAttempt makes an attempt then (CL-009-11): only a new start of the program
             ends it.
             In released radio control reads the frequency, the RadioMode and the
             TransmitReading once in pollMs, and every other held setting once in each receive
             period (CL-008-05, CL-044-10); in pending it reads the TransmitReading
             (CL-008-09); in keyed and indeterminate it reads nothing but the meters
             (CL-008-09). Nothing else waits for these reads.
             What radio control sends by itself on the connection are these reads, the
             restores of the held settings (CL-044-10) and the releases of CL-008-09.
             A close that is asked (an assignment that is another radio connection, or
             StationRunEnds) enters closing at once; CL-008-09's release goes first on this
             connection to a radio that may be keyed, and the CloseRadio when that release
             has ended (RadioLink). A connection in pending becomes ready only with
             CL-008-09's first TransmitReading. On StationRunEnds radio
             control closes its connection and makes no attempt after it.
             Radio control gives RadioStatus at station start and with every change: link
             is the state of RadioLink, error and retryAfterMs as they say. */
        require 'CL-008-06' { in :>> radioControl = radioControl; in :>> backend = backend; }
        require 'CL-008-09' { in :>> radioControl = radioControl; in :>> backend = backend; }
        require WstxRadioFacts::'CL-008-05' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        require WstxCatAdapter::'CL-008-16' { in :>> catAdapter = backend.catAdapter; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxRadioSetup::'CL-044-15' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def RadioLink {
        doc /* The connection to the radio and the radio's transmit switch on it. A state is
             reported as the literal of LinkCondition of its name (RadioStatus::link).
             RadioLink takes the items of the CAT adapter that name the port of its
             connection; those of the other ports are the CATExchanges of CL-044-15. A
             transition on an outcome is taken when the CATExchange that gives it has ended;
             until then the state is the one before, so released while a key's command is out
             (the radio may be keyed from that moment, CL-008-09).
             Every pair of a state and an event that has no transition leaves the state as
             it is. KeyTransmitter, UnkeyTransmitter, CheckRequest, NewAttempt and ReadMeters are
             carried out in every state as CL-008-09, CL-008-17 and CL-009-11 say; their
             outcomes are the change events keyConfirmed, switchReleased and
             switchUnconfirmed, and a check taken in closing or retryWaiting makes
             checkAttempt true. A ControlAssignment and StationRunEnds set eligible,
             controlChanged, closeAsked and stationRunEnded, and a DiscoverRadio and its answer
             set searched, which the change events and the guards of off, closing and
             retryWaiting read. An asked close (reassigned, ended) enters closing at once, and
             stays in closing while its release (CL-008-09) is out; its CloseRadio goes when that
             release has ended (closeSent). A connection that failed sends its CloseRadio as
             it enters closing (failed). WantedDial, RadioMemory, ApplyRecommended,
             DiscoverRadio, ReadPlace and StationOperatingMode are their requirements' in every
             state (CL-044-10, CL-044-04, CL-044-15, CL-044-24). RadioOpened, ReceivedBytes,
             PortsAnswer and PortsUnreadable, and every item of another port, are taken by the
             CATExchanges of the requirements. In quarantined no event changes the state.
             What radio control gives whatever the state is a rule of a requirement:
             RadioReadiness and RadioStatus with every change (CL-009-09, CL-008-04),
             Released for every confirmed release (CL-008-09), MeterValues,
             MeterReadingRefused and MetersFailed (CL-008-17), CheckDone at the end of a check
             (CL-009-11), ChangedAtRadio (CL-044-10), and the answers to the supervisor
             (their requirements). The CATPackets
             of the CATExchanges are rules of CL-008-06, CL-008-09, CL-008-17, CL-044-09 and
             CL-044-10. */
        ref part radioControl : RadioService;
        attribute eligible : Boolean {
            doc /* True while the last ControlAssignment is one of a profile that controls a
                 radio by CAT (CL-008-04). */ }
        attribute controlChanged : Boolean {
            doc /* True for a ControlAssignment that is another radio connection. */ }
        attribute stationRunEnded : Boolean { doc /* True from StationRunEnds on. */ }
        attribute closeDue : Boolean {
            doc /* True in closing from the end of the release of an asked close, whatever
                 its outcome (CL-008-09), or from its start when the radio may not be keyed
                 and no release goes, to the moment its CloseRadio is sent. Never true for a
                 connection that failed. */ }
        attribute closeAsked : Boolean {
            doc /* True from a ControlAssignment that is another radio connection, or from
                 StationRunEnds, that comes while a connection is open, to the end of its
                 close; also one that comes in closing. */ }
        attribute searched : Boolean {
            doc /* False before the first DiscoverRadio and from each DiscoverRadio until it is
                 answered with RadioKept, or with RadioDiscovered and a ControlAssignment has
                 come after it; true from then (CL-044-15). */ }
        attribute checkAttempt : Boolean {
            doc /* True from the moment a check is taken (CL-009-11) while RadioLink is in
                 closing or retryWaiting. False from the moment reopened or retried sends its
                 OpenRadio, and from the end of that check. */ }
        attribute radioAnswered : Boolean {
            doc /* True when the radio answered the attempt's first read with a
                 frequency. */ }
        attribute linkEnds : Boolean {
            doc /* True when the attempt or the connection ends: by a failure that ends it
                 (CL-008-06), at connectMaxMs, or by a PortFailed of its port. */ }
        attribute attemptDue : Boolean {
            doc /* True when the wait of the cadence has passed (CL-008-04), when
                 checkAttempt, or when an assignment that is another radio connection has
                 come. */ }
        attribute switchReleased : Boolean {
            doc /* True when, on this connection, the radio's answer confirms the switch
                 released (a reading that it does not transmit, or the readback of a
                 release: of an UnkeyTransmitter, a release asked again, the release at
                 station start or a check), or when the first reading finds it
                 transmitting on a connection where CL-008-09 leaves it alone. */ }
        attribute switchUnconfirmed : Boolean {
            doc /* True when a key or a release ends with rejected or readbackMismatch, and
                 no release after it is confirmed; or when the first reading of a later
                 connection finds the radio transmitting and the last connection ended while
                 the radio may be keyed (CL-008-09). A key that ends so and the release that
                 follows it count as one for RadioLink: switchUnconfirmed is read when
                 that release has ended. A key not confirmed whose release is confirmed
                 leaves RadioLink in released, and no RadioStatus gives indeterminate;
                 pttFault applies (CL-009-09). A key or a release that ends with another
                 failure ends the connection (linkEnds). */ }
        attribute keyConfirmed : Boolean {
            doc /* True when the radio's answer confirms a key (CL-008-09). */ }

        entry; then off;
        state off;
        state live {
            doc /* Groups connecting and connected; it has no meaning of its own. */
            state connecting;
            state connected {
                doc /* Groups the states of a connection whose radio has answered; it has
                     no meaning of its own. */
                state pending;
                state released;
                state keyed;
                state indeterminate;

                transition switchedOn first released accept when keyConfirmed then keyed;
            }

            transition answered first connecting accept when radioAnswered
                then connected.pending;
            transition switchedOff first connected accept when switchReleased
                then connected.released;
            transition unconfirmed first connected accept when switchUnconfirmed
                then connected.indeterminate;
        }
        state closing;
        state retryWaiting;
        state quarantined;

        transition attempted first off accept when eligible and searched and not stationRunEnded
            do send new OpenRadio() via radioControl.backend then live.connecting;
        transition notOpened first live.connecting accept failure : AccessFailed
            via radioControl.backend if failure.request istype OpenRadio then retryWaiting;
        transition failed first live accept when linkEnds
            do send new CloseRadio() via radioControl.backend then closing {
            doc /* No release goes before the CloseRadio: the connection has failed.
                 linkLost applies when the state was a connected one (CL-009-09). A radio that
                 is keyed then stays keyed until a later connection releases it
                 (CL-008-09) or its own time-out timer ends the transmission
                 (WstxRadioControl::PTTMode); the operator sees linkLost, or notClosed when its
                 port does not close (CL-009-09). */ }
        transition reassigned first live accept ControlAssignment via radioControl.supervisor
            if controlChanged then closing {
            doc /* The release of CL-008-09 goes first; the CloseRadio follows (closeSent). */ }
        transition ended first live accept StationRunEnds via radioControl.supervisor
            then closing {
            doc /* The release of CL-008-09 goes first; the CloseRadio follows (closeSent). */ }
        transition closeSent first closing accept when closeDue
            do send new CloseRadio() via radioControl.backend then closing;
        transition reopened first closing accept RadioClosed via radioControl.backend
            if eligible and not stationRunEnded and searched and (closeAsked or checkAttempt)
            do send new OpenRadio() via radioControl.backend then live.connecting;
        transition closedForRetry first closing accept RadioClosed via radioControl.backend
            if eligible and not stationRunEnded
                and (not searched or (not closeAsked and not checkAttempt))
            then retryWaiting {
            doc /* A DiscoverRadio that waits is carried out here (CL-044-15). */ }
        transition closedOff first closing accept RadioClosed via radioControl.backend
            if not eligible or stationRunEnded then off;
        transition notClosed first closing accept CloseFailed via radioControl.backend
            then quarantined;
        transition retried first retryWaiting
            accept when attemptDue and eligible and searched and not stationRunEnded
            do send new OpenRadio() via radioControl.backend then live.connecting;
        transition stopped first retryWaiting accept when not eligible or stationRunEnded
            then off;
    }

    attribute def LinkTimes {
        doc /* The times of the connection to the radio. */
        attribute pollMs : Integer = 500 {
            doc /* The cycle of the reads of a ready connection: the frequency, the RadioMode
                 and the TransmitReading (CL-008-04). */
            @FollowsSource {
                reference = "WSJT-X at the behaviour baseline: a poll of the radio every 500 ms "
                    + "(PollingTransceiver::do_post_start)";
            }
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute connectMaxMs : Integer = 5000 {
            doc /* From the OpenRadio of an attempt to its end. */ }
        attribute firstRetrySeconds : Integer = 1 {
            doc /* The wait after the first failure in a row. */ }
        attribute maxRetrySeconds : Integer = 8 { doc /* The longest wait. */ }
    }

    attribute def IC7300ConnectionRules {
        doc /* The rules of connection of the radio icom.ic7300.
             The endpoint is "COMn", or
             "icom7300://COMn?baud=<rate>&radio=<address>&controller=<address>" with
             exactly these three keys in this order. n is 1 to 256 without a leading zero,
             in capitals or not. The rate is "auto" or one of the rates of the serial line.
             An address is two hexadecimal digits from 01 to EF, in capitals or not, and
             the two differ.
             "COMn" alone means the rate auto, the radio at 94 and the controller at E0.
             Any other text is not taken.
             With a rate named, the radio is asked once at that rate. With auto it is asked
             at 9600, 19200, 4800, 115200, 57600 and 38400 in this order until it answers;
             RadioStatus::effectiveBaud is the rate it answered at, and the profile stays
             as it is.
             The station sends from the controller's address to the radio's, or to the
             broadcast address for the read of the radio identity. On the link every
             CATPacket the station sends comes back as an echo, and other stations of the bus
             and the radio itself may send CATPackets unasked.
             An answer is a CATPacket from the radio's address to the controller's that fits
             the command. The echo of the station's own CATPacket, CATPackets of other
             addresses and CATPackets the radio sends unasked are passed over.
             The radio's identity is asked only where a rule says so (CL-044-04,
             CL-044-15). */
        @FollowsSource {
            reference = "Icom IC-7300 Full Manual A7292-4EX-12a, section 19, CI-V command table";
        }
        attribute packetMaxBytes : Integer = 32 {
            doc /* A longer CATPacket, in or out, is limit. */ }
        attribute autoRateMs : Integer = 500 {
            doc /* With the rate auto each rate is asked for this long; a named rate for
                 CATExchangeLimits::answerMaxMs. */ }
    }

    verification <'TC-009-003'> 'The connection kept by itself' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        enum def ControlKind { enum cat; enum notCAT; }
        enum def LinkEvent { enum none; enum reassigned; enum notEligible; enum stationRunEnds; }
        enum def EventMoment {
            enum connected;
            enum connecting { doc /* Needs event reassigned while an attempt runs. */ }
            enum retryWaiting {
                doc /* Needs a failed attempt and event reassigned in the wait after it. */ }
            enum closingAfterLoss {
                doc /* Needs a ready connection lost and event reassigned while its port
                     closes. */ }
        }
        enum def StartAnswer {
            enum kept;
            enum discovered {
                doc /* Needs the profile's radio not answering at station start and a radio
                     the station can control on another port. */ }
        }
        in control : ControlKind default ControlKind::cat {
            ref varies :> radioControl.supervisor.assignment.config.control.controlMode;
            ref variesToo :> radioControl.supervisor.assignment.native; }
        in 'event' : LinkEvent default LinkEvent::none {
            ref varies :> radioControl.supervisor.assignment;
            ref variesToo :> radioControl.supervisor.stationRunEnds; }
        in moment : EventMoment default EventMoment::connected {
            ref varies :> radioControl.supervisor.assignment;
            ref variesToo :> radioControl.backend.opened;
            ref variesAlso :> radioControl.backend.failed;
            ref variesAsWell :> radioControl.backend.closed; }
        in startAnswer : StartAnswer default StartAnswer::kept {
            ref varies :> radioControl.supervisor.discovered;
            ref variesToo :> radioControl.supervisor.assignment; }
        objective { verify 'CL-008-04'; }
    }

    requirement <'CL-008-06'> 'Only its own commands, one CATExchange at a time' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* When radio control has a command for the radio, it MUST send it as one
             CATExchange that ends with an answer of that radio or at a limit of time or size,
             and send a radio nothing else (CATExchangeLimits).
             A change is checked before anything is sent, in this order; the first that applies
             ends the change, and the order counts: a frequency outside RigModel::dialRange is
             invalidRequest; a setting or a function the radio has not over CAT is
             unsupported; a connection that is not ready is unavailable. Nothing is sent
             then.
             invalidRequest and unsupported cannot both apply, since only a frequency can be
             outside dialRange and every radio sets its frequency (RigModel::dialRange);
             unsupported and unavailable can both apply, and the first decides.
             One CATExchange is in work at a time. A request of the supervisor or of Tx control that
             comes while a CATExchange is in work waits for its end and is not refused for it.
             A CATExchange is one CATPacket to the radio and the radio's answer
             to it, as the radio's rules say what an answer is and which CATPackets are passed
             over (IC7300ConnectionRules).
             A refusal of the radio is rejected. An answer the radio's source does not allow,
             and a frequency outside RigModel::dialRange, is protocol. More than a
             CATExchange takes is limit. A RadioMode the station does not set is kept by its
             code (RadioMode::radioModeCode).
             A CATPacket is sent once: radio control does not repeat a CATExchange by itself.
             A CATExchange the radio does not answer within answerMaxMs ends with timeout;
             what arrives meanwhile does not extend it. A change or a cycle that has not
             ended within its limit ends with timeout. A CATExchange in work when its
             connection is asked to close ends with cancelled, but for a key, a release and
             a meter read (CL-008-09, CL-008-17). A CATExchange ends at the first of
             rejected, protocol, limit, timeout and cancelled that occurs, so no two of them
             apply to one CATExchange.
             Whether a failure ends the connection is one rule for every CATExchange radio
             control makes, by what the CATExchange belongs to and the error it ends with. An
             answer given before anything is sent (invalidRequest, unsupported, unavailable,
             notAsSet, a refused meter reading and the refusals of the supervisor's requests)
             ends nothing. An attempt (CL-008-04) that fails closes its port, whatever its
             error; one whose OpenRadio failed opened none.
             For a change (CL-044-09: a restore, a wanted dial,
             a menu item of CL-044-04, the split before a key of CL-008-13), a key and a
             release (CL-008-09), rejected, readbackMismatch and busy leave the connection as
             it is, and every other error ends it, a refused read that CL-044-09 or CL-008-09
             makes indeterminate too. A read of a cycle (CL-008-04) that fails ends it
             whatever its error, a refusal too. A read of the radio's identity or of a menu
             item on the connection (CL-044-04) ends it with timeout, protocol or
             limit; an item the radio refuses to give is absent and ends nothing, and the
             radio's refusal of the identity read is passed over, so that the read ends with
             timeout. A meter read that fails leaves it as it is (CL-008-17). On a port
             opened only for a discovery (CL-044-15) there is no
             connection to end: a refusal, no answer, protocol and limit leave the identity
             or the item unread, and the asking goes on; a PortFailed ends the asking of that
             port; the port is closed when its asking ends, in every case. A PortFailed of
             the connection's port ends the connection, whatever CATExchange is in work. A
             connection that ends so has its port closed (RadioLink::failed). cancelled comes
             only in closing (CL-008-04) and ends nothing more.
             A CATExchange hands its CATPacket to the CAT adapter as WritePacket on the port it uses
             and takes its answer from the ReceivedBytes of that port that arrive after it
             (WstxCatAdapter::'CL-008-16'). */
        require WstxCatAdapter::'CL-008-16' { in :>> catAdapter = backend.catAdapter; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    attribute def CATExchangeLimits :> Limits {
        doc /* The time and the size of a CATExchange. */
        attribute answerMaxMs : Integer = 1000 {
            doc /* From a CATPacket to the radio to its answer. */ }
        attribute changeMaxMs : Integer = 3000 {
            doc /* For a change of the AGC, VOX, the RF power, split or a menu item, and an
                 identity read, with all its CATPackets. */ }
        attribute dialChangeMaxMs : Integer = 5000 {
            doc /* For a change of the dial and of the RadioMode for FT8 and FT4, its data
                 included, with all its CATPackets. */ }
        attribute cycleMaxMs : Integer = 5000 { doc /* For one cycle of the reads. */ }
        attribute requestMaxBytes : Integer = 4096 {
            doc /* More than this in one CATExchange is limit. */ }
        attribute requestMaxPackets : Integer = 64 {
            doc /* More than this in one CATExchange is limit. */ }
    }

    verification <'TC-009-001'> 'The CATExchanges with the radio' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        enum def RequestOwner {
            enum cycle;
            enum change { doc /* A change (CL-044-09), a key or a release. */ }
            enum identityOrMenuRead {
                doc /* Needs an ApplyRecommended on a ready connection. */ }
            enum meterRead { doc /* Needs the radio keyed for Tx control. */ }
            enum discoveryPort {
                doc /* Needs a DiscoverRadio and a radio on a port the search opens. */ }
        }
        in waits : Boolean default false { ref varies :> radioControl.supervisor.dial; }
        in owner : RequestOwner default RequestOwner::cycle {
            ref varies :> radioControl.supervisor.dial;
            ref variesToo :> radioControl.txControl.key;
            ref variesAlso :> radioControl.supervisor.applyRecommended;
            ref variesAsWell :> radioControl.txControl.readMeters;
            ref variesFurther :> radioControl.supervisor.discover; }
        objective { verify 'CL-008-06'; }
    }

    requirement <'CL-044-09'> 'A value changed only where it differs, confirmed by its readback' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* When it changes a value of the radio, for a restore or a wanted dial
             (CL-044-10) or for a menu item (CL-044-04), radio control MUST read the value
             first, write it only where it differs from the wanted one, and count the change
             as made only when the radio answers with the new value.
             Every change of a held setting (CL-044-10) and of a menu item (CL-044-04)
             takes these steps, in this order; the first that ends the change decides, and
             the order counts. Each read and each write of a step is one CATExchange
             (CL-008-06).
             1. The value is read. A read the radio refuses ends the change with rejected.
             2. A value that is the wanted one is not written; the read is the
             confirmation.
             3. For the AGC and a menu item the radio is asked whether it transmits; while
             it does, and when it refuses to say, the change ends with busy.
             4. The value is written. The radio must acknowledge; a refusal is rejected.
             5. The value is read again. Another value than the wanted one is
             readbackMismatch; no answer and a refused read are indeterminate.
             Every two neighbouring steps can both apply, and the first decides: a radio whose
             value is the wanted one and that refuses its read ends the change with
             rejected, and nothing is written.
             Within one change nothing is written a second time; a value the radio changes
             later is set back only by a restore (CL-044-10).
             A change of the dial and of the RadioMode for FT8 and FT4, its data included, sets
             the RadioMode, its data and the frequency in this order, each by these steps.
             When one of them was written, the three are read once more at the end and must
             be the wanted ones; otherwise it ends with readbackMismatch. One of these reads
             that the radio refuses ends it with rejected, and one it does not answer with
             timeout. When none was written, the three reads are the confirmation.
             Keying the transmitter is no change of a value (CL-008-09). */
        require 'CL-008-06' { in :>> radioControl = radioControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-044-012'> 'A value changed only where it differs, by its readback' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        enum def ChangedValue { enum dial; enum agc; enum rfPower; }
        in differs : Boolean default true { ref varies :> radioControl.backend.received; }
        in value : ChangedValue default ChangedValue::dial {
            ref varies :> radioControl.supervisor.dial;
            ref variesToo :> radioControl.supervisor.assignment.config.agc;
            ref variesAlso :> radioControl.supervisor.assignment.config.powers; }
        objective { verify 'CL-044-09'; }
    }

    requirement <'CL-008-09'> 'Keying and releasing for Tx control' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* Radio control MUST key the radio on Tx control's KeyTransmitter and release it on an
             UnkeyTransmitter, before a close it is asked for and once at station start when it
             finds the radio transmitting, confirm each only by the radio's own answer, and
             keep every other CATExchange but a meter read from the radio while it may be
             keyed (KeyingRules).
             While radio control is ready, a KeyTransmitter keys the radio after at most the
             CATExchange in flight, after the readbacks of a restore or a change of a held
             setting that runs (CL-044-10), and after the split it asks for is set and read
             back (CL-008-13): the split of that KeyTransmitter, whose failure is that key
             failing, so that no key command goes. A KeyTransmitter has no answer.
             A key or a release takes two steps, in this order, and the order counts: the
             command, which the radio must acknowledge; then the read of the
             TransmitReading, which confirms the key or the release when the radio answers
             with the one asked for. Both steps end within switchMaxMs from the moment the
             command may go out. The command fails with rejected when the radio refuses it,
             with timeout when no acknowledgement has come by then, and otherwise as its
             CATExchange fails (CL-008-06); the read fails with readbackMismatch when the
             radio answers with the other one, and with indeterminate when the radio refuses
             the read, when no answer has come by then, or when the read fails otherwise. So
             rejected comes only from the command, and readbackMismatch only from the read. A
             failure of the command and one of the read can both apply, and the first
             decides: a command that failed is not followed by a read.
             A key or a release that is not confirmed makes pttFault apply, and
             RadioReadiness::pttFailure gives its KeyFailureReason (ControlFailureReason,
             CL-009-09). One that fails with rejected or readbackMismatch leaves the connection
             ready, and a key command that failed so is followed by a release. One that fails
             otherwise ends the connection (CL-008-06, RadioLink::failed).
             A KeyTransmitter that comes while radio control is not ready is not carried out,
             and nothing is sent. A key held for a restore that fails is dropped.
             An UnkeyTransmitter releases the radio whether or not it may be keyed, but for a
             switch confirmed released with nothing keyed since (below). A connection that
             is asked to close sends its release before the CloseRadio (as below); an
             UnkeyTransmitter that comes in closing gets that release's Released when it was
             confirmed, else its Released waits. One that comes while no connection is ready
             gets its Released when a later release confirms the switch released. One
             that comes while radio control is not ready is carried out where the
             connection allows it.
             KeyTransmitters, UnkeyTransmitters and CheckRequests are carried out in the order
             they come. An UnkeyTransmitter drops a KeyTransmitter whose command has not gone to the
             radio; nothing is keyed.
             Each UnkeyTransmitter gets one Released once the radio has confirmed its switch
             released after it. Every release the radio confirms gives its Released to every
             UnkeyTransmitter that waits for one: that of an UnkeyTransmitter, a release asked
             again, the release at station start and that of a check. When its switch is confirmed
             released and nothing was keyed since, radio control gives an UnkeyTransmitter its
             Released at once and sends nothing.
             While the connection is ready and the switch is indeterminate, radio control
             asks the radio to release again, one release at a time, the next when the last
             has ended. It never keys for it. A confirmed one does not end pttFault.
             A radio that transmits by itself, without a key, is left alone.
             On the first TransmitReading on the first ready connection of the StationRun: a radio
             that does not transmit is released; one that transmits gets one release, and is
             released when the radio confirms it, indeterminate with pttFault (CL-009-09)
             when it does not. There is no halt of radio control's own.
             This release is made once in a StationRun, whatever the profile says of transmitting.
             On a later connection the switch is taken from its first TransmitReading:
             released when the radio does not transmit; indeterminate when it transmits and
             the last connection ended while the radio may be keyed (the release is asked
             again); released when it transmits and the last connection ended otherwise.
             The radio may be keyed from the moment a key command is to go out until a
             release is confirmed. During that time the next CATPacket to the radio is a release
             or a meter read (CL-008-17).
             Before a close that is asked (another radio connection, or the end of the
             StationRun), radio control sends one release with its readback to a radio that
             may be keyed, and no key. Its two steps end within closingUnkeyMaxMs, in place
             of switchMaxMs; the CloseRadio follows when it has ended, whatever its outcome
             (RadioLink::closeSent).
             A connection that fails is closed at once, with no release. */
        require 'CL-008-06' { in :>> radioControl = radioControl; in :>> backend = backend; }
        require 'CL-008-13' { in :>> radioControl = radioControl; in :>> backend = backend; }
        assume WstxRadioSetup::'CL-044-10' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def KeyingRules {
        doc /* The limits of keying and releasing. */
        attribute switchMaxMs : Integer = 1000 {
            doc /* From the moment a key or a release may go out to the end of its two
                 steps. */ }
        attribute closingUnkeyMaxMs : Integer = 250 {
            doc /* The same for the release before a close that is asked. */ }
    }

    requirement <'CL-008-17'> 'The meters read while the radio may be keyed' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* On a ReadMeters of Tx control, radio control MUST read the radio's meters once
             while the radio may be keyed, and answer within the request's withinMs with
             what the radio gave (MeterValues), with its refusal (MeterReadingRefused) or
             with why it could not (MetersFailed).
             It is refused (MeterReadingRefused) while the radio may not be keyed
             (CL-008-09) and while no connection is ready, in closing too; this is checked
             before any read, and nothing is sent then.
             The meters are read in the order alc, po, swr, each given in the units of
             MeterReadings from the radio's count, by the radio's element (IC7300RigModel).
             It is answered with MeterValues when the three reads have ended. A meter the
             radio refuses to give is absent from MeterReadings, and the reading goes on: a
             refusal is no failure of the reading.
             A KeyTransmitter or an UnkeyTransmitter that comes during the reading ends it, and it
             is answered with MetersFailed and timeout; so is a reading that has not ended
             within its withinMs. A read that fails otherwise (CL-008-06) ends the reading,
             which is answered with MetersFailed and its KeyFailureReason (ControlFailureReason). A
             reading ends at the first that occurs of a KeyTransmitter or an UnkeyTransmitter, its
             withinMs and a read that fails, and that one answers.
             A reading that fails leaves the connection as it is. */
        require 'CL-008-06' { in :>> radioControl = radioControl; in :>> backend = backend; }
        assume 'CL-008-09' { in :>> radioControl = radioControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-009-013'> 'The meters read while keyed' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        objective { verify 'CL-008-17'; }
    }

    requirement <'CL-008-13'> 'The split around the key' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* When a KeyTransmitter asks for a split operation, radio control MUST put the
             radio's transmit frequency at the dial plus the request's shift before it keys,
             and for fakeIt set the dial back after the release.
             A KeyTransmitter with KeyTransmitter::split rig or fakeIt, before its key command:
             rig sets the radio's split on with the transmit VFO at the dial radio control
             confirmed last plus KeyTransmitter::shiftHz; fakeIt sets the dial to that
             frequency. Each is read back; one that fails is a key that fails (CL-008-09):
             pttFault applies, and no key command and no release go. After the confirmed
             release (CL-008-09) of that KeyTransmitter's key with fakeIt the dial is set back
             and read back.
             The held settings are not read between the setting and the setting back, and
             the dial fact keeps the dial from before. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Settings > Radio, Split Operation; "
                + "MainWindow::setXIT";
        }
        require 'CL-008-06' { in :>> radioControl = radioControl; in :>> backend = backend; }
        assume 'CL-008-09' { in :>> radioControl = radioControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-009-007'> 'Keying and releasing' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        enum def SwitchEvent {
            enum keyAndRelease; enum releaseOnly;
            enum releaseBeforeKeyOut {
                doc /* Needs a CATExchange in work when the KeyTransmitter comes, so that its
                     command has not gone when the UnkeyTransmitter comes. */ }
            enum stationRunEndsKeyed; enum unkeyWhileNotConnected;
        }
        enum def FirstReading {
            enum notTransmitting;
            enum transmittingFirstOfRun;
            enum transmittingAfterKeyed {
                doc /* Needs a ready connection lost while the radio was keyed. */ }
            enum transmittingAfterReleased {
                doc /* Needs a later connection of the StationRun, the last one ended while the
                     radio could not be keyed. */ }
        }
        in 'event' : SwitchEvent default SwitchEvent::keyAndRelease {
            ref varies :> radioControl.txControl.key;
            ref variesToo :> radioControl.txControl.unkey;
            ref variesAlso :> radioControl.supervisor.stationRunEnds; }
        in firstReading : FirstReading default FirstReading::notTransmitting {
            ref varies :> radioControl.backend.received;
            ref variesToo :> radioControl.backend.opened; }
        objective { verify 'CL-008-09'; }
    }

    requirement <'CL-009-09'> 'Readiness for Tx control' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, radio control MUST report at every moment whether it can
             key the radio for Tx control (RadioReadiness, KeyingCondition), and keep a fault on a
             profile that keys the radio over CAT until a Tune check or a NewAttempt clears
             it.
             Radio control gives RadioReadiness on Tx control and on supervisor at station
             start, with every change of its condition, its reasons or its pttFailure, and at
             the end of each check, also when nothing changed (CL-009-11).
             notConnected applies in off, connecting, pending, closing, retryWaiting and
             quarantined (RadioLink): no connection is ready, or its TransmitReading has not
             yet been read once, or the release at station start is not done (CL-008-09).
             linkLost applies from a connection that was ready and ends without being asked to
             close (RadioLink::failed), also during a restore or a change (CL-044-10), until a
             connection is ready again, and not in off: radio control tries again by itself
             (CL-008-04), and linkLost is no fault. A connection that never was ready gives
             notConnected only.
             pttFault applies from a key or a release the radio does not confirm (CL-008-09,
             CL-008-13) and from a release at station start it does not confirm; pttFailure
             gives the KeyFailureReason of the last such failure.
             settingsNotAsSet applies from a restore or a change that the radio refused or read
             back with another value (CL-044-10), and ends as CL-044-10 says.
             notClosed applies in quarantined: the port did not close, and no attempt follows in
             the StationRun (CL-008-04).
             The SWR and the audio give no reason of radio control: Tx control judges them and
             joins them with these (WstxTransmitControl::NotReadyReason,
             WstxTransmitControl::TransmitStatus::faultMode).
             The faults are pttFault, settingsNotAsSet and notClosed: errors that trying again
             cannot cure, which halt the station (WstxRequirements::'FR-029').
             RadioReadiness::condition is blocked while a fault applies; otherwise notReady while
             notConnected or linkLost applies; otherwise ready. The order counts: notConnected
             and linkLost can each apply with a fault, and blocked decides. reasons lists every
             reason that applies, in the order of RadioReason.
             On a profile whose ControlSelection::ptt is cat, a fault applies from its
             occurrence until a Tune check or a NewAttempt clears it (CL-009-11), also when its
             cause is gone; notClosed neither a check nor a NewAttempt clears: only a new start
             of the program ends it. Nothing else clears a fault: not a reconnect, a restore or
             a reading that complies, a WantedDial, a ControlAssignment, a confirmed release
             asked again.
             On a profile whose ptt is disabled, and on one of a radio's native connection,
             a fault applies only while its cause does (pttFault while the switch is
             indeterminate, settingsNotAsSet as CL-044-10 says, notClosed in quarantined), and
             RadioReadiness::condition is notReady then: blocked is not given there. */
        assume 'CL-008-04' { in :>> radioControl = radioControl; in :>> backend = backend; }
        assume 'CL-008-09' { in :>> radioControl = radioControl; in :>> backend = backend; }
        assume 'CL-008-13' { in :>> radioControl = radioControl; in :>> backend = backend; }
        assume WstxRadioSetup::'CL-044-10' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        assume 'CL-009-11' { in :>> radioControl = radioControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-009-010'> 'The readiness reported to Tx control' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        enum def Fault {
            enum none; enum attemptFailed; enum linkLost; enum pttFault; enum settingsNotAsSet;
            enum notClosed { doc /* Needs a port that does not close. */ }
        }
        enum def PTTProfile {
            enum keysOverCAT;
            enum other { doc /* Needs a fault. */ }
        }
        in fault : Fault default Fault::none {
            ref varies :> radioControl.backend.failed;
            ref variesToo :> radioControl.backend.received;
            ref variesAlso :> radioControl.backend.accessFailed;
            ref variesAsWell :> radioControl.backend.closeFailed; }
        in profile : PTTProfile default PTTProfile::keysOverCAT {
            ref varies :> radioControl.supervisor.assignment.config.control.ptt;
            ref variesToo :> radioControl.supervisor.assignment.native; }
        objective { verify 'CL-009-09'; }
    }

    requirement <'CL-009-11'> 'The Tune check' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* Radio control MUST, on a CheckRequest, and on a NewAttempt of the supervisor
             while it reports blocked, check the connection, the held settings and the switch
             once, clear every fault the check finds gone, and answer a CheckRequest with
             CheckDone after the RadioReadiness of the result.
             A NewAttempt has no answer; one that comes while radio control does not report
             blocked changes nothing. The supervisor gives it after a save of a COM, radio or
             sound setting (WstxStationAuthority::'CL-006-07').
             The check takes these steps, in this order, and the order counts; the first
             that fails ends the check, and no step after it is taken:
             1. without a ready connection, one attempt to connect: in retryWaiting at
             once, or when a DiscoverRadio carried out there is answered (CL-044-15), when
             the port has closed in closing, the attempt in work in
             connecting, and in pending the first TransmitReading
             (CL-008-09); in off and quarantined none is made, and the step fails;
             2. one release with its readback (CL-008-09);
             3. one cycle of the reads with every held setting, the TransmitReading among
             them; it fails when one of
             its reads fails, which ends the connection (CL-008-06);
             4. one restore of the held settings against the wanted values of that moment,
             where one differs or settingsNotAsSet applies.
             Every two neighbouring steps can both fail, and the first decides. So nothing is
             read or restored while the radio may be keyed (CL-008-09).
             It keys nothing: the key of the Tune tone is Tx control's KeyTransmitter after a
             check that passed.
             It does not judge the SWR or the audio; they are Tx control's.
             Its result: a fault that applied before ends when the step that checks it passes
             (pttFault with step 2, settingsNotAsSet with step 4);
             every other fault stays, and a step that fails adds the faults its failure
             makes (CL-009-09). Radio control gives the RadioReadiness of the result, as
             CL-009-09 forms it, then CheckDone for the request.
             A change during the check is reported as usual. Checks are carried out in the
             order they come, a CheckRequest's with its own CheckDone. The release a check confirms
             gives its Released to every UnkeyTransmitter that waits for one (CL-008-09).
             A check that waits for its attempt ends when RadioLink enters off or
             quarantined: no attempt follows there.
             A check ends within connectMaxMs and the bounds of its CATExchanges.
             The attempt, the release, the cycle and the restore of a check are those it asks
             for once it is taken; its CheckDone names its CheckRequest.
             A CheckRequest is taken in every state and never refused; a check that fails has
             done its steps up to the one that failed. */
        require 'CL-008-04' { in :>> radioControl = radioControl; in :>> backend = backend; }
        require 'CL-008-09' { in :>> radioControl = radioControl; in :>> backend = backend; }
        require WstxRadioSetup::'CL-044-10' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-009-011'> 'The Tune check on request' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        enum def CheckMoment {
            enum whileReady;
            enum afterKeyUnconfirmed { doc /* Needs a key the radio does not confirm. */ }
            enum afterConnectionLost {
                doc /* Needs a ready connection lost; the check comes in retryWaiting. */ }
            enum afterRestoreFailed { doc /* Needs a restore that is not confirmed. */ }
            enum inClosing {
                doc /* Needs a ready connection lost; the check comes while its port closes. */ }
            enum inConnecting { doc /* Needs an attempt in work when the check comes. */ }
            enum withoutAttempt { doc /* Needs RadioLink in off or quarantined. */ }
        }
        enum def CheckFinding { enum clean; enum faultFound; }
        enum def CheckStart {
            enum checkRequest;
            enum newAttempt { doc /* Needs radio control blocked. */ }
        }
        in startedBy : CheckStart default CheckStart::checkRequest {
            ref varies :> radioControl.txControl.check;
            ref variesToo :> radioControl.supervisor.newAttempt; }
        in atCheck : CheckMoment default CheckMoment::whileReady {
            ref varies :> radioControl.txControl.check; }
        in finding : CheckFinding default CheckFinding::clean {
            ref varies :> radioControl.backend.received; }
        in openUnkey : Boolean default false {
            doc /* true needs an UnkeyTransmitter that no confirmed release has answered when the
                 check comes. */
            ref varies :> radioControl.txControl.unkey; }
        in secondCheck : Boolean default false { ref varies :> radioControl.txControl.check; }
        objective { verify 'CL-009-11'; }
    }

    requirement <'CL-009-12'> 'Keying a FlexRadio' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* On a profile of a radio's native connection, radio control MUST key and
             release the radio on Tx control's KeyTransmitter and UnkeyTransmitter, and run the Tune
             check on a CheckRequest.
             It has the adapter of that connection key, release and check the radio
             (WstxFlexSession::'CL-013-09'). */
        @NotStated {
            what = "how radio control keys, releases and checks a FlexRadio through the "
                + "Flex adapter (WstxFlexSession::'CL-013-09'), over which port, and when it "
                + "is ready on such a profile; meanwhile it reaches no radio on such a "
                + "profile: RadioLink stays off, RadioReadiness is notReady with "
                + "notConnected (CL-009-09), no KeyTransmitter is carried out, and a "
                + "CheckRequest fails at its first step";
        }
        require WstxFlexSession::'CL-013-09' { in :>> adapter = backend.flexAdapter; }
        @BuildStatus { build = ImplementationStatus::target; }
    }
}
