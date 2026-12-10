package WstxAutoMode {
    private import ScalarValues::*;
    private import WstxAutoPart::AutoService;
    private import WstxAutoControl::SwitchAutoOperation;
    private import WstxAutoControl::SwitchKind;
    private import WstxAutoControl::HaltAutoOperation;
    private import WstxAutoControl::AutoContext;
    private import WstxAutoControl::OffReason;
    private import WstxQsoControl::QSOCommand;
    private import WstxQsoControl::QSOAnswer;
    private import WstxQsoControl::QSOStatus;
    private import WstxRankingControl::RankedList;
    private import WstxHearing::ReadOtherStationHearing;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* AutoOperation as a toggle: when it goes on, what switches it off, and what it gives the
         QSO when it goes off. */

    requirement <'CL-039-22'> 'AutoOperation switched on' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* When the operator or an agent switches AutoOperation on, AutoOperation MUST go on,
             under every OperatingStrategy and every contest, and start anew at each change of the
             active OperatingStrategy while it is on (AutoOperation); the process ends when
             AutoOperation is on and the answer to the last command it gives as it goes on has
             come, and AutoOperation holds whether it is on in memory alone. Both
             triggers have one outcome, AutoOperation on with its memory empty but for the
             operator's Hold Tx and Call 1st that it remembers; at a change of the
             OperatingStrategy AutoOperation is on already and does not go off between.
             AutoOperation is off at station start and saves nothing: whether it is on, the
             callsigns completed, the retry pauses, the OtherStation dropped at an end by another
             giver, the last OtherStation left, the paused calls, the CQ counts (the lists of the
             CQ wait and the CQs without an answer), the CQ pause, and
             the operator's Hold Tx and Call 1st as they were before AutoOperation changed them
             are memory. Its SetHoldTx and SetCallFirst change no saved value: a station start
             finds Hold Tx and Call 1st as the shack's settings hold them
             (WstxQsoControl::QSOShared::holdTx and callFirst, WstxHoldTx::'CL-010-11'), and
             a change of them saved at any station of the shack sets them as a change of the
             operator does (CL-081-01).
             Default is an OperatingStrategy like every other, with its own leave rule:
             AutoOperation executes the rules that AutoRules::active gives for the active
             OperatingStrategy, whichever it is. No switchOn is refused and no switch asks for a
             confirmation: under a contest AutoOperation runs by the contest's rules, and whether
             those rules allow automatic operation is the operator's to decide.
             A switchOn while AutoOperation is off puts it on with no callsign completed, no
             retry pause, no OtherStation dropped, no OtherStation left, no paused call, no
             error, no CQ pause and both CQ counts at 0. A switchOn counts as presence: it puts
             AutoOperation on whatever the last AutoContext::present said, and also while
             AutoContext::faultMode is true. A switchOn while AutoOperation is on changes
             nothing; the supervisor refuses one of the operator or an agent then
             (WstxStationAuthority::'CL-119-09').
             When AutoOperation goes on it gives, from the QSOStatus it last took
             (WstxStandardQso::'CL-010-26'), SetHoldTx with enabled true while QSOStatus::holdTx
             is false, so that Tx stays where the TxOffset choice puts it
             (WstxAutoTxOffset::'CL-039-09'), and SetCallFirst with enabled false while
             QSOStatus::callFirst is true, so that the active OperatingStrategy's order decides
             which OtherStation that calls OwnStation is answered (WstxCqWhenIdle::'CL-097-08').
             For each switch it changes, here or later while it is on
             (WstxAutoTxOffset::'CL-039-09', WstxCqWhenIdle::'CL-097-08'), it
             remembers the value the switch had before that change: the value the operator had
             set last; CL-081-01 gives it back.
             A QSO or a CQ in progress at the switchOn stays: from then on AutoOperation operates
             it as the QSO or CQ in progress, and takes one whose transmission is off as one
             whose transmission stopped at the first list (WstxLeave::'CL-097-04',
             WstxCqWhenIdle::'CL-097-08').
             A change of the active OperatingStrategy (AutoRules::active names another
             OperatingStrategy, another contest or other ContestTimes of it) while AutoOperation is
             on starts it anew as a switchOn does, without going off: AutoOperation gives StopQSO
             for the CQ and for a QSO that is not started (WstxLeave::'CL-097-04'), a started QSO
             goes on and AutoOperation operates it under the new rules, and the memory starts empty
             but for the operator's Hold Tx and Call 1st that it remembers, which CL-081-01 gives
             back at the off: no callsign completed, no retry pause, no OtherStation dropped or
             left, no paused call, no count of the QSO, both CQ counts at 0 and no CQ pause. So an
             OtherStation completed before the change can be called again
             (WstxTargetChoice::'CL-039-05'). A QSO that is not started at the change was
             AutoOperation's choice under the rules before it, and goes. A changed key of the same
             OperatingStrategy applies from the next event that reads it.
             The change of the OperatingStrategy is AutoRules as operatingStrategies last gave it
             (WstxStrategySelection::'CL-097-10'), never a command of the operator or an agent at
             OwnStation: while AutoOperation is on the supervisor refuses those
             (WstxStationAuthority::'CL-119-09'). Every command AutoOperation gives here, the
             SetHoldTx and SetCallFirst as it goes on and the StopQSO at a change, is given
             through WstxTargetChoice::'CL-119-08'.
             AutoOperation reads no StationTime: each moment it measures is the
             PeriodSpan::periodStartUTC of a list it took. */
        assume WstxStrategySelection::'CL-097-10' {
            in :>> operatingStrategies = backend.operating.operatingStrategies;
            in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        require WstxTargetChoice::'CL-119-08' { in :>> auto = auto; in :>> backend = backend; }
        @ImplementedIn { module = "server/src/operating/strategy.rs"; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def AutoOperation {
        doc /* is: OwnStation works QSOs without the operator: it chooses whom to call, calls,
                   replies and logs. "Auto" is its label on the screen.
               limits: A state is reported as the literal of AutoCondition of its name
                   (AutoActivity::condition).
                   dueCommand and offDone apply for one event, from the event at which the rule
                   that names them finds them until it is taken. offCause is present from the event
                   at which CL-081-01 finds a cause until AutoOperation is stopped; while it
                   is present, the only commands due are those CL-081-01 gives at the off, each
                   after the answer to the one before or, after one refused staleRevision, at
                   the QSOStatus taken next. None applies at station start.
                   While a command of AutoOperation is open AutoOperation takes no other event
                   but its QSOAnswer (WstxTargetChoice::'CL-119-08').
                   An event in a state that has no transition for it changes no state.
                   Whatever the state: AutoActivity is given at station start, at every change
                   of a value it carries, and as the answer to every switchOn and switchOff
                   (CL-039-34); the memory, the reasons, the leave count, the paused calls, the
                   TxOffset choice and the error change by the rules of the requirements.
                   In stopped: a switchOn goes on (switchedOn); a switchOff is answered and
                   changes nothing; a HaltAutoOperation changes nothing; AutoContext,
                   AutoRules, QSOStatus, FreeSlotStatus and ReceiveReadiness are kept as the
                   last taken, for the switchOn; DecodedMessages and PeriodSpans are kept as
                   while on, those of the current source until the RankedList of their view
                   (WstxTargetChoice::'CL-039-05'), which drops them and is no list
                   AutoOperation takes: it decides nothing and gives no command while it is off.
                   So the first list after a switchOn reads the DecodedMessages of its view,
                   also those that came while AutoOperation was off, and none of an earlier
                   view. No QSOAnswer and no OtherStationHearingAnswer comes, since it asks
                   nothing.
                   In on: a switchOn is answered and changes nothing; a switchOff, a
                   HaltAutoOperation and an AutoContext that is a cause start the off of
                   CL-081-01 (switchedOff, halted, contextOff); every other AutoContext,
                   AutoRules, a RankedList with its DecodedMessages and PeriodSpan,
                   ReceiveReadiness, QSOStatus, QSOAnswer, FreeSlotStatus and
                   OtherStationHearingAnswer are taken by the rules of the requirements, and
                   what they make AutoOperation give is commandGiven's and hearingAsked's send;
                   the off ends at offAnswered or statusOff.
               source: ours */
        ref part auto : AutoService;
        attribute offCause : OffReason[0..1] {
            doc /* From the event at which CL-081-01 switches AutoOperation off until AutoOperation
                 is stopped, its reason; absent otherwise. */ }
        ref item dueCommand : QSOCommand[0..1] {
            doc /* For an event at which a process of AutoOperation hands
                 WstxTargetChoice::'CL-119-08' a command, the next command it gives; absent for
                 every other event and while a command is open. */ }
        attribute hearingDue : Boolean := false {
            doc /* True for a RankedList of the OtherStation's parity that AutoOperation takes
                 while a QSO is in progress (WstxLeave::'CL-097-04'); false for every other
                 event. */ }
        attribute offDone : Boolean := false {
            doc /* True for an event at which CL-081-01 has a cause and no command of the off
                 is open or left to give: the cause itself when none is due, the answer to the
                 last command of the off, or the QSOStatus taken after a staleRevision of the
                 off when no command is due again; dueCommand is then absent. False for every
                 other event, also for an answer staleRevision. */ }

        entry; then stopped;
        state stopped;
        state on;

        transition switchedOn first stopped accept sw : SwitchAutoOperation via auto.control
            if sw.kind == SwitchKind::switchOn then on;
        transition commandGiven first on accept when dueCommand != null
            do send dueCommand via auto.qso then on;
        transition hearingAsked first on accept RankedList via auto.ranked if hearingDue
            do send new ReadOtherStationHearing() via auto.hearing then on {
            doc /* on has no time limit that this transition would start again. */ }
        transition switchedOff first on accept SwitchAutoOperation via auto.control
            if offDone then stopped {
            doc /* A switchOff at which no command of the off is due. */ }
        transition halted first on accept HaltAutoOperation via auto.control
            if offDone then stopped {
            doc /* A HaltAutoOperation at which no command of the off is due. */ }
        transition contextOff first on accept AutoContext via auto.control
            if offDone then stopped {
            doc /* An AutoContext whose faultMode turns true or whose present is false, at which
                 no command of the off is due. */ }
        transition offAnswered first on accept QSOAnswer via auto.qso
            if offDone then stopped {
            doc /* The answer to the last command of the off. */ }
        transition statusOff first on accept QSOStatus via auto.qso
            if offDone then stopped {
            doc /* The QSOStatus taken after a staleRevision of the off, at which no command
                 is due again. */ }
    }

    verification <'TC-039-042'> 'AutoOperation goes on or starts anew' {
        subject auto : AutoService;
        @CaseLevel { level = 1; }
        enum def SwitchBefore { enum 'first'; enum afterAnOff; }
        enum def SwitchTrigger {
            enum switchOn;
            enum operatingStrategyChanged { doc /* Needs AutoOperation on. */ }
            enum keysChanged { doc /* Needs AutoOperation on. */ }
            enum switchOnWhileOn;
        }
        enum def SwitchHolding {
            enum waiting;
            enum notStarted { doc /* A CQ or a QSO that is not started. */ }
            enum startedQSO;
        }
        in before : SwitchBefore default SwitchBefore::'first' {
            ref varies :> auto.control.switchAutoOperation; }
        in trigger : SwitchTrigger default SwitchTrigger::switchOn {
            ref varies :> auto.control.switchAutoOperation; ref variesToo :> auto.rules.rules; }
        in holding : SwitchHolding default SwitchHolding::waiting {
            ref varies :> auto.qso.status; }
        in holdTxOn : Boolean default false { ref varies :> auto.qso.status; }
        in callFirstOn : Boolean default true { ref varies :> auto.qso.status; }
        objective { verify 'CL-039-22'; }
    }

    requirement <'CL-039-34'> 'AutoOperation\'s status given' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* While OwnStation runs, AutoOperation MUST give its status (AutoActivity) at
             station start, before it takes a command, and again at every change of a value it
             carries. Each value is given as the process that keeps it last set it: whether
             AutoOperation is on, and the off reason (CL-039-22, CL-081-01); the waiting reason
             (WstxTargetChoice::'CL-039-05', WstxTargetChoice::'CL-119-08'); the error
             (WstxLeave::'CL-097-04', WstxCqWhenIdle::'CL-097-08'; cleared by
             WstxTargetChoice::'CL-119-08'); the OtherStation left, the retry pauses and the
             leave count (WstxLeave::'CL-097-04'); the paused calls (WstxLeave::'CL-097-06'); the
             CQ pause (WstxCqWhenIdle::'CL-097-11'); the TxOffset choice
             (WstxAutoTxOffset::'CL-039-09').
             AutoActivity also answers every switchOn and switchOff, also while AutoOperation is
             off; a HaltAutoOperation gets no answer: the AutoActivity it changes is given
             unasked, without request. The AutoActivity that answers a switch carries every
             change that switch has made by then; no unasked AutoActivity is given besides it
             for those changes. A context reason that applies at a switchOn is taken after the
             answer and given unasked (WstxTargetChoice::'CL-039-05'). */
        assume 'CL-039-22' { in :>> auto = auto; in :>> backend = backend; }
        assume 'CL-081-01' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxTargetChoice::'CL-039-05' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxTargetChoice::'CL-119-08' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxLeave::'CL-097-04' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxLeave::'CL-097-06' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxCqWhenIdle::'CL-097-08' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxCqWhenIdle::'CL-097-11' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxAutoTxOffset::'CL-039-09' { in :>> auto = auto; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-059'>
        'AutoOperation\'s status at start, at each change and as an answer' {
        subject auto : AutoService;
        @CaseLevel { level = 1; }
        enum def StatusTrigger {
            enum change; enum stationStart; enum switchOnAnswered; enum switchOffWhileOff;
            enum switchOnWithReason {
                doc /* Needs a context reason that applies at the switchOn: the answer carries no
                     waitReason, and an unasked AutoActivity with it follows at once. */ }
            enum switchOffAnswered {
                doc /* Needs AutoOperation on: one AutoActivity, at the stop, answers the
                     switchOff and carries its changes; none is given unasked for them. */ }
            enum halt { doc /* Needs AutoOperation on. */ }
        }
        in trigger : StatusTrigger default StatusTrigger::change {
            ref varies :> auto.control.switchAutoOperation;
            ref variesToo :> auto.control.haltAutoOperation; }
        objective { verify 'CL-039-34'; }
    }

    requirement <'CL-081-01'> 'What switches AutoOperation off, and what it gives the QSO then' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* When AutoOperation is on and the operator or an agent switches it off, OwnStation
             halts, or nobody is present, AutoOperation MUST go off with the reason, end the CQ and
             a QSO that is not started, unless OwnStation halts, and give back the operator's Hold
             Tx and Call 1st (AutoOperation); the process ends when AutoOperation is off.
             The causes, each with its OffReason: stopped: a switchOff. halted: a Halt, by
             whoever operates (HaltAutoOperation) or by OwnStation's faultMode (an AutoContext
             taken while AutoOperation is on whose faultMode is true where the AutoContext
             before it had it false: an SWR fault, or an error of the connection to the radio
             that trying again cannot cure, an audio fault or radio control blocked, halts
             OwnStation, TransmitStatus::faultMode, which the QSO takes as a halt,
             WstxQsoTransmit::'CL-010-03', WstxRequirements::'FR-029'). noClient: an
             AutoContext with present false taken while AutoOperation is on: no browser is present
             and no agent was active within PresenceRule::presenceSeconds; a started QSO
             then runs on by itself under the QSO's rules: so AutoOperation lets it finish.
             The causes come as SwitchAutoOperation, which the supervisor passes while
             AutoOperation is on (WstxStationAuthority::'CL-119-09'), as the HaltAutoOperation the
             supervisor gives with each Halt (WstxStationAuthority::'CL-006-07') and at each change
             of the radio's frequency or RadioMode (WstxOperatingSelection::'CL-008-20'), and as
             AutoContext as the supervisor last gave it (present:
             WstxStationAuthority::'CL-005-12'; faultMode: WstxStationAuthority::'CL-005-08').
             The causes are taken in the order stopped, halted, noClient; the first that applies
             decides, and the order counts. stopped and halted cannot both apply: a
             SwitchAutoOperation, a HaltAutoOperation and an AutoContext are each an event of its
             own. halted and noClient can both apply, by one AutoContext whose faultMode turns
             true and whose present is false, and halted decides.
             A cause that comes while the off runs (offCause is present) changes nothing: the first
             cause stands with its OffReason and its commands, and a switchOff that comes then
             is answered at the stop.
             Nothing else switches AutoOperation off: no OperatingStrategy, no contest, no answer of
             the QSO and no end of a QSO or of its transmission (a refusal of Tx control, a lost
             radio or output, the repetition limit); each is the decision of the process that
             reads it (WstxTargetChoice::'CL-119-08', WstxLeave::'CL-097-04',
             WstxCqWhenIdle::'CL-097-08').
             What AutoOperation gives when it goes off, by the QSOStatus it last took
             (WstxStandardQso::'CL-010-26'), in this order, each through
             WstxTargetChoice::'CL-119-08' after the answer to the one before: on stopped and
             noClient, StopQSO while it shows the CQ or a QSO that is not started
             (WstxLeave::'CL-097-04'); on halted none: what a Halt does to the QSO is
             WstxStationAuthority::'CL-006-07''s, what a fault does WstxStandardQso::'CL-011-04''s.
             Then, on every cause, SetHoldTx with enabled false where AutoOperation switched Hold Tx
             on, and SetCallFirst with enabled true where it switched Call 1st off (CL-039-22), each
             with the value it remembered and only while the QSOStatus still shows AutoOperation's
             value: a switch that shows another value was set by the operator after AutoOperation's
             last change of it, and stands. One
             refused staleRevision is given again against the QSOStatus AutoOperation takes next
             (WstxTargetChoice::'CL-119-08'), while that still shows AutoOperation's value; one
             that shows another value was set by the operator, and stands. AutoOperation is
             stopped when nothing more is due: at the cause itself when it finds no command due,
             else at the answer to the last command of the off, or at the QSOStatus after a
             staleRevision at which none is due again.
             A started QSO that AutoOperation lets run on at the off goes on as every QSO: the
             settings' repetition limit bounds it (WstxQsoTransmit::'CL-039-06'), and the
             supervisor passes the operator's commands for it again
             (WstxStationAuthority::'CL-119-09'). A StopQSO lets a transmission on the air
             finish its period, and nothing is keyed after it.
             A command of AutoOperation that is open when a cause comes is answered first
             (WstxTargetChoice::'CL-119-08'); the cause is taken after the answer.
             Only a switchOn puts AutoOperation on again; from the stop on AutoActivity says stopped
             with the reason, and answers the switchOff then. */
        assume WstxStationAuthority::'CL-005-12' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        require WstxTargetChoice::'CL-119-08' { in :>> auto = auto; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-033'> 'Every cause of AutoOperation off, with what it gives' {
        subject auto : AutoService;
        @CaseLevel { level = 1; }
        enum def OffCause {
            enum switchOff;
            enum halt {
                doc /* Stands for a HaltAutoOperation and an AutoContext with faultMode true,
                     which go off alike. */ }
            enum noClient;
            enum faultModeKept {
                doc /* Needs AutoOperation switched on while faultMode was true: an AutoContext
                     whose faultMode stays true is no cause, and AutoOperation stays on. */ }
        }
        enum def OffHolding {
            enum notStartedQSO {
                doc /* Stands for a QSO that is not started and the OwnCQ, which get StopQSO
                     alike. */ }
            enum waiting; enum startedQSO;
        }
        enum def OffMoment {
            enum between;
            enum commandOpen { doc /* Needs a command of AutoOperation open. */ }
            enum duringOff {
                doc /* Needs a command of the off of another cause due or open: the first cause
                     stands with its OffReason, and a switchOff is answered at the stop. */ }
        }
        enum def GiveBack {
            enum both {
                doc /* Stands for a give-back with and without a change of the OperatingStrategy
                     between AutoOperation's change of the switches and the off, which give both
                     back alike. */ }
            enum none { doc /* The operator had Hold Tx on and Call 1st off. */ }
            enum changedSince { doc /* A setting of the operator changed one meanwhile. */ }
            enum changedThenSetAgain {
                doc /* Needs none first: the operator switched Hold Tx off while AutoOperation was
                     on, and AutoOperation switched it on again. */ }
        }
        in cause : OffCause default OffCause::switchOff {
            ref varies :> auto.control.switchAutoOperation; ref variesToo :> auto.control.context;
            ref variesAlso :> auto.control.haltAutoOperation; }
        in holding : OffHolding default OffHolding::notStartedQSO {
            ref varies :> auto.qso.status; }
        in moment : OffMoment default OffMoment::between {
            ref varies :> auto.qso.answer; ref variesToo :> auto.control.haltAutoOperation; }
        in giveBack : GiveBack default GiveBack::both {
            ref varies :> auto.qso.status; ref variesToo :> auto.qso.answer;
            ref variesAlso :> auto.rules.rules; }
        objective { verify 'CL-081-01'; }
    }
}
