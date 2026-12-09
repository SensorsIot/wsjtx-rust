package WstxQsoTransmit {
    private import ScalarValues::*;
    private import WstxQsoPart::QSOService;
    private import WstxQsoControl::TransmissionStop;
    private import WstxOperatingChain::TransmitRequest;
    private import WstxTransmitControl::WithdrawRequest;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* When a QSO transmits: the requests it gives Tx control and their ends, the
         starts that switch transmission on, the repetition limit, and the Tune passed on to Tx
         control. TransmissionSwitch is the QSO's state; qso gives each message as a TransmitRequest
         over WstxOperatingChain::MessageToSend. */

    requirement <'CL-010-03'> 'The requests of a QSO and their ends' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* qso MUST keep, while transmission is on, one request for the message due in
             its next own period, and stop transmission by its stop rule (TransmissionSwitch).
             While transmission is on, the QSO is calling or in progress, its message due has
             a text that the repetition limit does not stop (CL-039-06), and the last
             TransmitStatus is not notReady with outputChanged, qso holds one request
             (TransmitRequest) for it: the id of the QSO or the OwnCQ, the station's
             OperatingMode (QSOContext::operatingMode), the message due, the Tx offset
             (QSOStatus::txOffsetHz) and the next own period (CL-111-02). When one of these
             changes, qso gives a new request with the new values, and Tx control puts it in the
             place of the one that waits
             (WstxTransmitState::'CL-009-03').
             Each request carries a requestSequence higher than every one qso gave since
             station start; qso takes as a request's outcome only the TransmitOutcome that
             names that requestSequence, and as Tx control's status the TransmitStatus Tx control
             last gave. A request that Tx control refused with audioStarted is not given again
             unchanged; every other refusal ends transmission (refused), but for the one below.
             A change of the output AudioEndpoint ends no transmission: a TransmitOutcome failed
             with outputChanged of a request held or on the air, a TransmitStatus notReady
             with outputChanged, and a TransmitOutcome refused with notReady that comes while
             that TransmitStatus is the last stop nothing; when Tx control is ready again, qso
             gives the request for the message due in its next own period.
             The stop rule: transmission stops when one of these comes while it is on, with
             the first that applies in this order as its cause: a TransmitOutcome halted of a
             request held or on the air (TransmissionSwitch), a TransmitStatus halting or one
             with faultMode true, or the StopQSO that comes with a Halt (StopQSO::halt) (halt);
             a TransmitOutcome failed of a request held or on the air with radioLost,
             audioUnavailable, outputAudioEndpointLost or audioStalled, or a TransmitStatus off,
             or notReady with radioNotReady or outputNotReady (radioOrOutputLost); a
             TransmitOutcome refused of a request held or on the air, with another refusal than
             audioStarted and than the notReady of a change of the output AudioEndpoint above,
             or failed with frequencyOutOfRange, transmitUnsupported, notReady,
             clockNotSynchronized, staleRequest or stalePeriod (refused); the
             repetition limit (txWatchdog, and expired becomes true, CL-039-06), then a
             Hound's limit (txWatchdog, WstxSpecialActivities::'CL-111-10'); every other StopQSO
             (qsoCancelled); the QSO's completion (qsoCompleted). Neighbours that cannot both
             apply, each at an event of its own (an outcome has one kind and one reason; StopQSO
             is an event of its own): radioOrOutputLost and refused, StopQSO and the
             completion. Every other pair of neighbours can both apply. The stop sends Tx control a
             WithdrawRequest of the request held for qsoCancelled, txWatchdog and qsoCompleted, and
             nothing for halt, radioOrOutputLost and refused: Tx control ends or has ended what it
             holds. When a stop and a request are due at one event, the stop is taken and no request
             is given. While a WithdrawRequest is open, a stop that would withdraw sends its
             WithdrawRequest when the open one is answered, if the request it names has no
             final outcome by then.
             On the completion the QSO is completed (WstxStandardQso::'CL-010-02').
             qso reads StationTime (WstxStationTime::ReadTime) whenever it plans a request,
             judges a stop point, a Hound's limit, the TU; window or cqOnly, and dates a
             dialogue entry or a log time. The stop point of a period
             (WstxStandardQso::StopPoint) and a Hound's limits
             (WstxSpecialActivities::HoundLimits) are moments of StationTime at which the
             stop rule is judged. */
        require WstxTransmitState::'CL-009-03' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        require 'CL-039-06' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxTransmitState::'CL-111-01' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        assume WstxStandardQso::'CL-011-04' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxSpecialActivities::'CL-111-10' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-02' { in :>> qso = qso; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def TransmissionSwitch {
        doc /* Whether qso asks Tx control for transmissions for the QSO or the OwnCQ:
             qso's side of the connection to Tx control (WstxOperatingChain::MessageToSend).
             QSOStatus::transmissionOn is true in on and false in off; no other value is
             reported for these states. At station start it is off, and QSOStatus::stopCause is
             startup.
             An event in a state that has no transition for it changes no state. QSOStatus is
             given after every change (WstxStandardQso::'CL-010-26'). A start while
             transmission is on changes no state (CL-111-02). An outcome of a request that is
             neither held nor on the air changes nothing but the dialogue and the completion
             (WstxStandardQso::'CL-050-06', WstxStandardQso::'CL-010-02'). What is sent
             whatever the state stands on no transition: the SetTune passed on and its answer
             are rules of CL-111-11, and the WithdrawRequest of a stop that came while another
             was open, sent when that one is answered, CL-010-03's. */
        ref part qso : QSOService;
        attribute canStart : Boolean := false {
            doc /* True while the last TransmitStatus is ready (not off, not notReady), not
                 tune and not halting; false before the first TransmitStatus and
                 otherwise. */ }
        attribute startTaken : Boolean := false {
            doc /* True for a start (CL-111-02) that its rules accept while canStart is true;
                 false for every other event. */ }
        attribute requestDue : Boolean := false {
            doc /* True while Sequence is calling or in progress, the message due has a text,
                 the repetition limit does not stop it (CL-039-06), the last TransmitStatus is
                 not notReady with outputChanged (CL-010-03), and its period,
                 text, Tx offset and QSO differ from those of the request held and of the
                 request last refused with audioStarted; false otherwise, and for an event with
                 a stopCause. */ }
        attribute requestHeld : Boolean := false {
            doc /* True from a TransmitRequest given until its outcome started, completed,
                 halted, withdrawn, refused or failed, or until a later request takes its
                 place; false otherwise. */ }
        attribute requestOnAir : Boolean := false {
            doc /* True from the outcome started of a request until its outcome completed,
                 halted, refused or failed; false otherwise. */ }
        attribute stopCause : TransmissionStop[0..1] {
            doc /* For an event at which the stop rule of CL-010-03 finds a stop while on,
                 its cause; absent for every other event. QSOStatus::stopCause keeps the last
                 one given until the next switchedOn. */ }
        attribute stopSend : StopSend := StopSend::none {
            doc /* For an event with a stopCause, what the stop rule of CL-010-03 gives that
                 cause: withdraw for the causes it names so, while requestHeld and no
                 WithdrawRequest is open (none without a request held, and none while one is
                 open: CL-010-03 sends it when the open one is answered); none for halt,
                 radioOrOutputLost and refused, and for every other event. */ }
        attribute expired : Boolean := false {
            doc /* QSOStatus::expired: true from a stop with txWatchdog by the repetition
                 limit until the next start; false at station start and otherwise. */ }

        entry; then off;
        state off;
        state on;

        transition switchedOn first off accept when startTaken then on {
            doc /* A start clears expired. */ }
        transition requestGiven first on accept when requestDue
            do send new TransmitRequest() via qso.txControl then on {
            doc /* on has no time limit that this transition would start again. */ }
        transition stoppedWithdrawing first on
            accept when stopCause != null and stopSend == StopSend::withdraw
            do send new WithdrawRequest() via qso.txControl then off {
            doc /* It names the request held. */ }
        transition stopped first on
            accept when stopCause != null and stopSend == StopSend::none then off;
    }

    enum def StopSend {
        doc /* What a stop of TransmissionSwitch sends to Tx control (CL-010-03). */
        enum none;
        enum withdraw;
    }

    verification <'TC-007-004'> 'Requests and their ends' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def Stop {
            enum completed;
            enum halt {
                doc /* Stands for TransmitStatus::faultMode, an outcome halted of a request held
                     or on the air and the StopQSO that comes with a Halt, which the stop rule
                     treats alike. */ }
            enum refused; enum refusedAudioStarted;
            enum radioOrOutputLost {
                doc /* Stands for an outcome failed with radioLost or a failure of the
                     output of a request held or on the air, and a radio or output lost. */ }
            enum outputChanged {
                doc /* Stands for an outcome failed with outputChanged of a request held or
                     on the air, a TransmitStatus notReady with outputChanged, and a refusal
                     notReady while that TransmitStatus is the last, which stop nothing
                     alike. */ }
        }
        enum def RequestChange {
            enum none;
            enum changed {
                doc /* Stands for another message, Tx offset, period or QSO, which give a
                     new request alike. */ }
        }
        enum def OpenCommand {
            enum none;
            enum stopWhileWithdrawOpen {
                doc /* The WithdrawRequest goes when the open one is answered. */ }
        }
        in stop : Stop default Stop::completed {
            ref varies :> qso.txControl.status; ref variesToo :> qso.txControl.outcome;
            ref variesAlso :> qso.operations.stopQSO; }
        in requestChange : RequestChange default RequestChange::none {
            ref varies :> qso.operations.chooseNext; ref variesToo :> qso.operations.setAudioOffset;
            ref variesAlso :> qso.operations.callStation; }
        in openCommand : OpenCommand default OpenCommand::none {
            ref varies :> qso.txControl.answer; }
        objective { verify 'CL-010-03'; }
    }

    requirement <'CL-111-11'> 'A Tune passed on to Tx control' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* When a command switches the Tune tone on or off, qso MUST pass
             it on to Tx control and answer it with Tx control's answer.
             qso passes a Tune on as SetTune, with its enabled and txOffsetHz, while no
             SetTune is open, and answers it with Tx control's answer, the CommandAnswer that
             names that SetTune: accepted; transmitRefused with CommandAnswer::refusal as
             transmitRefusal; with no refusal and CommandAnswer::failure as transmitFailure
             where Tx control took the SetTune and its tune failed; or transmitRefused without
             transmitRefusal where Tx control gives neither. A Tune on while a SetTune is open,
             one that switches on or one that switches off, is refused busy and sends
             nothing. A Tune off is passed on at all times (MessageToSendPort), but a Tune off
             while a SetTune that switches off is open is answered accepted and sends
             nothing. */
        require WstxTransmitState::'CL-111-06' {
            in :>> txControl = backend.txControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-111-021'> 'A Tune passed on' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def TuneCommand {
            enum tuneOn; enum tuneOff; enum tuneOffWhileOffOpen;
        }
        enum def TuneAnswer {
            enum accepted;
            enum refusedWithoutReason {
                doc /* Tx control refuses with no reason: transmitRefused, transmitRefusal
                     absent. */ }
            enum failed {
                doc /* Tx control took the SetTune and its tune failed: no refusal,
                     transmitFailure. */ }
        }
        in command : TuneCommand default TuneCommand::tuneOn { ref varies :> qso.operations.tune; }
        in answer : TuneAnswer default TuneAnswer::accepted { ref varies :> qso.txControl.answer; }
        objective { verify 'CL-111-11'; }
    }

    requirement <'CL-111-02'> 'Transmission on by a start only' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* qso MUST switch transmission on for a QSO or the OwnCQ only by a start, keep a
             start given during a QSO in progress until that QSO ends, but drop it when a Halt
             ends that QSO, and answer a start that cannot transmit with the reason
             (TransmissionSwitch).
             The starts are CallStation, StartCQ, CallEnteredStation, TransmitNext and
             ResetRepetitions (CL-039-06). A start switches TransmissionSwitch on, which begins
             the requests of CL-010-03 for that QSO. Nothing else switches transmission on: not
             a preparation, a SelectRow, a chosen message (a ChooseNext of Tx6 that waits is
             taken as a StartCQ, below), a setting, an OtherStation message or Call 1st.
             CallStation prepares from the DecodedMessage, CallEnteredStation from the entered
             callsign (WstxStandardQso::'CL-010-01'); then both switch on. TransmitNext makes its
             MessageSlot due as ChooseNext of that MessageSlot does
             (WstxMessageChoice::'CL-010-12') and switches on; TransmitNext of Tx6 is a StartCQ.
             StartCQ starts a new OwnCQ (QSOStatus::ownCQ) with a new identity, state calling,
             and the QSO before it goes (QSOStatus::qso). While the OwnCQ is calling with
             transmission off (after a stop that ends nothing, WstxStandardQso::'CL-011-04'),
             StartCQ goes on with it: its identity stays and transmission switches on. An idle
             OwnCQ is not kept: StartCQ starts a new one. While the OwnCQ is calling with
             transmission on, StartCQ is accepted and changes nothing, whether
             TransmissionSwitch::canStart is true or not. Only StartCQ starts an OwnCQ.
             While a QSO is in progress, which only the ends of WstxStandardQso::'CL-011-04' end,
             a CallStation or CallEnteredStation of another OtherStation and a StartCQ wait, and
             a ChooseNext of Tx6 waits as a StartCQ. qso answers such a command with its
             refusals at once, but not Tx control's reason. An accepted one becomes the
             pending start (QSOStatus::pendingStart), in the place of the one that waited; the
             QSO in progress and its transmission stay as they are. A
             CallStation or CallEnteredStation of the OtherStation of the QSO in progress waits
             for nothing: it is taken on that QSO (WstxStandardQso::'CL-010-01') and switches
             on. When the QSO in progress completes (WstxStandardQso::'CL-010-02')
             or a StopQSO with halt false ends it, qso takes the pending start at once after
             that end, as an event of its own: it prepares or starts the OwnCQ and switches on as
             that start does when it comes with no QSO in progress, and no pending start is
             left. The StopQSO that comes with a Halt (StopQSO::halt true) ends the QSO in
             progress as every StopQSO does and drops the pending start: nothing starts after
             it.
             The refusals of the starts, each list in this order; the first that applies is the
             answer. CallStation and CallEnteredStation: their refusals of
             WstxStandardQso::'CL-010-01'. StartCQ: noQSO (a Hound); profileIncomplete (no
             callsign or grid, or under fieldDay or rtty no QSOExchange); Tx control's reason,
             except while transmission is on or a QSO is in progress. TransmitNext: noQSO (no QSO in
             progress); stateConflict (a Hound's MessageSlot, WstxSpecialActivities::'CL-024-04');
             invalidMessage (a MessageSlot without text); Tx control's reason, but for Tx6, which
             has the refusals of StartCQ. In CallStation's list rowUnavailable and
             cqDirectiveNotAnswerable cannot both apply (WstxStandardQso::'CL-010-01'); every other
             pair of neighbours can both apply. A start can transmit while
             TransmissionSwitch::canStart is true. While it is not, a CallStation or
             CallEnteredStation is accepted and prepares the QSO, and transmission stays as it is:
             off, and the answer names Tx control's reason (QSOAnswer::transmitRefusal); or on, and
             the answer names none. TransmitNext and ResetRepetitions are refused with Tx control's
             reason and change nothing, whether transmission is on or off. Nothing starts by itself
             when the reason goes. Tx control's reason, by the last TransmitStatus, is a refusal and
             the TransmitRefusalReason its answer names (QSOAnswer::transmitRefusal), the one Tx
             control gives a request in that state (WstxTransmitState::'CL-009-03'): while Tx
             control is off, and before the first TransmitStatus, transmitUnavailable with
             transmitUnsupported; while it is notReady for StationTime, clockNotSynchronized with
             clockNotSynchronized; while it is notReady for the radio, the output, an SWR or an
             audio fault, transmitUnavailable with notReady; while a tune is under way or it is
             halting, busy with busy. No two of these apply together: Tx control is in one state at
             a time, and a tune is under way only while it is checking or playing. What a start does
             to the repetition count is CL-039-06's, and to the Hound's calling limit
             WstxSpecialActivities::'CL-111-10''s. A start that is accepted while transmission is on
             leaves it on. The first request goes in the next own period whose start window is open
             (WstxTransmitControl::StartWindow) when qso gives it, not before the period after the
             last started transmission. */
        require WstxStandardQso::'CL-010-01' { in :>> qso = qso; in :>> backend = backend; }
        require 'CL-010-03' { in :>> qso = qso; in :>> backend = backend; }
        require WstxMessageChoice::'CL-010-12' { in :>> qso = qso; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-111-002'> 'Starts' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def StartTrigger {
            enum callStation; enum startCQ; enum callEnteredStation;
            enum transmitNext { doc /* Needs a QSO in progress. */ }
            enum notAStart {
                doc /* Stands for a SelectRow, an EnterCallsign, a chosen message, a setting, an
                     OtherStation message and Call 1st, which switch nothing on alike. */ }
        }
        enum def Transmitter {
            enum ready;
            enum off;
            enum notReady {
                doc /* Stands for notReady for the radio, the output, an SWR or an audio fault,
                     which give transmitUnavailable with notReady alike. */ }
            enum notReadyClock;
            enum busy { doc /* Stands for a tune under way and halting. */ }
        }
        enum def Before {
            enum noQSOInProgress {
                doc /* Stands for no QSO and a completed one, which the rules treat
                     alike. */ }
            enum callingOn;
            enum callingOff {
                doc /* Needs StartCQ: it goes on with the OwnCQ that is calling, its identity
                     kept. */ }
            enum idleCQ { doc /* Needs StartCQ: a new CQ with a new identity. */ }
            enum inProgressWaits {
                doc /* Needs a QSO in progress; stands for CallStation and CallEnteredStation of
                     another OtherStation, StartCQ, and TransmitNext and ChooseNext of Tx6, which
                     wait alike: the QSO and its transmission stay, and the start is the pending
                     start. */ }
            enum inProgressOn {
                doc /* Needs transmission on for a QSO in progress, Tx control notReady for
                     StationTime, and CallStation or CallEnteredStation of its OtherStation: the
                     QSO is kept, transmission stays on, and the answer names no reason. */ }
        }
        enum def PendingStartEnd {
            enum completion {
                doc /* Stands for a StopQSO with halt false too, which takes the pending start
                     alike. */ }
            enum dropped {
                doc /* The StopQSO that comes with a Halt: the QSO ends, nothing starts. */ }
            enum replacedByLater { doc /* A later start takes the place of the pending one. */ }
        }
        enum def StartMoment {
            enum otherParityPeriod;
            enum ownPeriodWindowOpen;
            enum ownPeriodWindowClosed;
            enum afterTransmissionThisPeriod {
                doc /* Needs a transmission started in the current own period and
                     stopped. */ }
        }
        in trigger : StartTrigger default StartTrigger::callStation {
            ref varies :> qso.operations.callStation; ref variesToo :> qso.operations.startCQ;
            ref variesAlso :> qso.operations.callEnteredStation;
            ref variesAsWell :> qso.operations.transmitNext;
            ref variesMore :> qso.operations.selectRow;
            ref variesBeside :> qso.operations.chooseNext;
            ref variesWith :> qso.operations.context.config;
            ref variesLast :> qso.decodedMessages.decodedMessage; }
        in transmitter : Transmitter default Transmitter::ready {
            ref varies :> qso.txControl.status; }
        in before : Before default Before::noQSOInProgress {
            ref varies :> qso.operations.startCQ; ref variesToo :> qso.operations.callStation;
            ref variesAlso :> qso.operations.stopQSO; }
        in startMoment : StartMoment default StartMoment::otherParityPeriod {
            ref varies :> qso.time; }
        in pendingEnd : PendingStartEnd default PendingStartEnd::completion {
            ref varies :> qso.txControl.outcome; ref variesToo :> qso.operations.stopQSO;
            ref variesAlso :> qso.operations.stopQSO.halt; }
        objective { verify 'CL-111-02'; }
    }

    requirement <'CL-039-06'> 'The repetition limit' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* qso MUST stop transmission before a message would be transmitted more often than
             the repetition limit allows, without a halt (TransmissionSwitch).
             The limit is QSOShared::repetitionLimit of the latest QSOContext; a limit lowered
             under the count while a request waits stops transmission at once.
             A new count (a different message, a new QSO, a start that finds transmission
             off, ResetRepetitions) closes the newest own entry
             of the dialogue; the next transmission of the message opens a new entry, whose count
             starts at 1. The count of the message due is the count of the newest own entry
             when it holds that message and is not closed, else 0. OtherStation messages,
             settings and a selection of the OtherStation's DecodedMessage begin no new count. A
             start that finds transmission off is one that CL-111-02 accepts and that switches
             TransmissionSwitch on; the count it begins is that of the QSO it starts.
             When the next transmission would exceed the limit it is never keyed: transmission
             goes off with txWatchdog at once while a request waits, otherwise at the stop point
             of the period it would have gone in (WstxStandardQso::StopPoint); nothing is
             halted; a transmission on the air finishes; the QSO is kept, an OwnCQ
             calling (WstxStandardQso::'CL-011-04'); expired is true until the next start. A
             message counted from the OtherStation before that moment
             still changes the message due.
             QSOStatus::repetitions is the count of the message due, and
             QSOStatus::repetitionsLeft the limit less the count while transmission is on, 0
             while it is off. Every QSO and every OwnCQ has the limit.
             ResetRepetitions is refused, in this order, the first that applies: noQSO
             without a QSO in progress or calling; stateConflict while transmission is off by
             another stop than the limit; Tx control's reason (CL-111-02), the count
             unchanged. Each pair of neighbours can both apply. While transmission is on it
             begins a new count. While transmission is
             off and expired it begins a new count and switches on, as a start
             (CL-111-02). */
        assume 'CL-111-02' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @DiffersFromSource {
            what = "WSJT-X stops transmitting after a set number of minutes without "
                + "operator action (its Tx watchdog); the station stops after a set number of "
                + "transmissions of one message, CQ or any other, by the repetition limit of "
                + "CL-039-06.";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-008-001'> 'The repetition limit and its reset' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def LimitTrigger {
            enum limitReached {
                doc /* Stands for the next transmission due at the limit, an OtherStation message
                     after the stop point and a selection of the OtherStation's DecodedMessage,
                     none of which begins a new count. */ }
            enum limitLoweredWhileWaiting;
            enum newCount {
                doc /* Stands for a different message before the stop point, by the OtherStation or
                     chosen, and ResetRepetitions while transmission is on. */ }
            enum startFindingOff {
                doc /* Stands for a start that finds transmission off and for ResetRepetitions
                     after the limit. */ }
        }
        enum def Whose { enum runningQSO; enum ownCQ; }
        in trigger : LimitTrigger default LimitTrigger::limitReached {
            ref varies :> qso.txControl.outcome;
            ref variesToo :> qso.decodedMessages.decodedMessage;
            ref variesAlso :> qso.operations.context.shared.repetitionLimit;
            ref variesAsWell :> qso.operations.chooseNext;
            ref variesFurther :> qso.operations.callStation;
            ref variesLast :> qso.operations.resetRepetitions; }
        in what : Whose default Whose::runningQSO {
            ref varies :> qso.operations.callStation; ref variesToo :> qso.operations.startCQ; }
        objective { verify 'CL-039-06'; }
    }
}
