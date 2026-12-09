package WstxAutoControl {
    private import WstxTerms::Callsign;
    private import WstxTerms::ADIFBand;
    private import WstxTerms::Context;
    private import WstxTerms::Status;
    private import WstxTerms::Answer;
    private import WstxTerms::Command;
    private import WstxTerms::Directive;
    private import ScalarValues::*;
    private import WstxModeProcessing::OperatingMode;
    private import WstxAudioStreams::UTCText;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    doc /* What the supervisor commands the part auto and tells it of OwnStation, and what
         auto reports: its status. */

    enum def SwitchKind {
        doc /* switchOn: the operator or an agent switches AutoOperation on.
             switchOff: they switch it off. */
        enum switchOn;
        enum switchOff {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def SwitchAutoOperation :> Command {
        doc /* Switch AutoOperation on or off. Every switchOn and switchOff is answered by
             AutoActivity. */
        attribute kind : SwitchKind;
    }
    item def HaltAutoOperation :> Directive {
        doc /* OwnStation halts: AutoOperation goes off with the reason halted
             (WstxAutoMode::'CL-081-01'). The supervisor gives it with every Halt, whatever its
             source (WstxStationAuthority::'CL-006-07', WstxOperatingSelection::'CL-008-20'); it
             gets no answer: the AutoActivity it changes is given unasked. */
    }
    item def AutoContext :> Context {
        doc /* What AutoOperation needs to know of OwnStation. The supervisor gives it at station
             start and whenever one of its values changes. */
        attribute present : Boolean {
            doc /* An operator or an agent is present (WstxStationAuthority::PresenceRule). */ }
        attribute faultMode : Boolean {
            doc /* WstxTransmitControl::TransmitStatus::faultMode as the supervisor last had
                 it. */ }
        attribute autoSeq : Boolean { doc /* WstxQsoControl::QSOShared::autoSeq. */ }
        attribute callsign : Callsign[0..1] {
            doc /* The shack's callsign (WstxProfileAccess::ShackConfig::callsign); absent while it
                 has none. */ }
        attribute standardCallsign : Boolean {
            doc /* The shack's callsign is a standard callsign; false while it has none. */ }
        attribute band : ADIFBand[0..1] {
            doc /* OwnStation's band; absent while unknown. */ }
        attribute operatingMode : OperatingMode { doc /* OwnStation's OperatingMode. */ }
    }

    enum def AutoCondition {
        doc /* What AutoOperation is doing. */
        enum stopped { doc /* AutoOperation is off. */ }
        enum on {
            doc /* AutoOperation is on. What the QSO is doing is QSOStatus's
                 (WstxQsoControl::QSOStatus::sequence). */ }
    }
    enum def WaitReason {
        doc /* Why AutoOperation, being on, starts nothing, or starts and finds Tx control refusing
             (WstxTargetChoice::'CL-039-05', WstxTargetChoice::'CL-098-08',
             WstxTargetChoice::'CL-119-08', WstxLeave::'CL-097-04',
             WstxCqWhenIdle::'CL-097-08'); AutoActivity names the first that applies, in this
             order.
             clock, tune, transmit: Tx control's reason that AutoOperation took last, from the
             answer to a start or from a stop of the transmission (QSOStatus::stopRefusal, and
             radioOrOutputLost, which gives transmit: WstxLeave::'CL-097-04',
             WstxCqWhenIdle::'CL-097-08'), as WstxTargetChoice::'CL-119-08' maps it; the one
             taken last stands. */
        enum noReceive;
        enum autoSeq;
        enum callsign;
        enum activity;
        enum band;
        enum outsideContestTimes;
        enum qsoExchange {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        enum clock;
        enum tune { doc /* Tx control is busy: a Tune is on, or a Halt is under way. */ }
        enum transmit;
    }
    enum def OffReason {
        doc /* Why AutoOperation went off (WstxAutoMode::'CL-081-01'). */
        enum halted;
        enum stopped;
        enum noClient;
    }
    enum def LeaveReason {
        doc /* Why AutoOperation left an OtherStation (WstxLeave::'CL-097-04').
             repetitions: its unanswered calls reached the bound of the LeaveMode calls.
             gone: it was not decoded for AutoKeys::goneMinutes (untilLogged).
             txChanges: the Tx changes of the LeaveMode contest were made.
             refused: a message of the QSO could not be transmitted (packRefused or
             frequencyOutOfRange). */
        enum repetitions;
        enum gone;
        enum txChanges;
        enum refused;
    }
    attribute def Leaving {
        doc /* The OtherStation AutoOperation left last, and why. */
        attribute callsign : Callsign;
        attribute reason : LeaveReason;
    }
    attribute def RetryPause {
        doc /* An OtherStation in its retry pause (WstxLeave::'CL-097-04'). */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute callsign : Callsign;
        attribute band : ADIFBand[0..1] {
            doc /* Absent: the OtherStation was left while OwnStation's band was unknown; the
                 pause applies only while the band is unknown. */ }
        attribute operatingMode : OperatingMode;
        attribute endUTC : UTCText {
            doc /* The period start from which the OtherStation can be called again. */ }
    }
    attribute def LeaveCount {
        doc /* How far the QSO in progress is from being left (WstxLeave::'CL-097-04'). */
        attribute remaining : Integer[0..1] {
            doc /* With calls: the unanswered calls left, at least 1. With untilLogged, while
                 the OtherStation is not decoded in the last list AutoOperation took: the
                 minutes left, AutoKeys::goneMinutes less the time from the period start of
                 his newest DecodedMessage to the period start of that list, rounded up to
                 whole minutes, and 0 once that time is up; absent while he is decoded in it.
                 With contest: the Tx changes left; absent while he stays. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute staying : Boolean {
            doc /* Under contest: the OtherStation stays while WstxLeave::'CL-097-04' keeps
                 him (decoded in the list, hearing the shack's callsign, and no RankingResult
                 that can be called before his own); false outside the LeaveMode contest. */ }
    }
    enum def AutoErrorKind {
        doc /* What kind of error AutoOperation met: a message was refused when it was packed, or
             a frequency was out of range. */
        enum packRefused;
        enum frequencyOutOfRange;
    }
    attribute def AutoErrorDetail {
        doc /* One error of AutoOperation: its kind and the callsign it concerns. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute kind : AutoErrorKind;
        attribute callsign : Callsign[0..1] {
            doc /* The OtherStation's; absent for an OwnCQ. */ }
    }
    item def AutoActivity :> Answer, Status {
        doc /* AutoOperation's status, whole, each time it is given. */
        ref item request : SwitchAutoOperation[0..1] {
            doc /* The switch it answers; absent when given unasked. */ }
        attribute condition : AutoCondition;
        attribute waitReason : WaitReason[0..1] {
            doc /* Present while AutoOperation is on and a reason applies: a context reason while
                 its condition lasts (WstxTargetChoice::'CL-039-05', 'CL-098-08'); Tx control's
                 reason from the answer or the stop that gave it until the first start whose answer
                 carries none (WstxTargetChoice::'CL-119-08'). Absent while AutoOperation is off and
                 in the AutoActivity that answers a switchOn: a context reason that applies then is
                 given in the AutoActivity that follows at once (WstxTargetChoice::'CL-039-05'). A
                 change of the OperatingStrategy keeps it. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute offReason : OffReason[0..1] {
            doc /* Present while AutoOperation is off after it was on. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute left : Leaving[0..1] {
            doc /* Absent until AutoOperation leaves an OtherStation after it was switched on
                 or started anew (WstxAutoMode::'CL-039-22'); each leaving sets it anew; kept
                 while AutoOperation is off, until the next switchOn. */ }
        attribute quiet : RetryPause[0..*] {
            doc /* The OtherStations in their retry pause, one each for his callsign, band and
                 OperatingMode: added at the leaving that starts it (WstxLeave::'CL-097-04'),
                 gone at the first list AutoOperation takes whose period starts at or after
                 its endUTC, and all gone at a switchOn and a change of the OperatingStrategy.
                 While AutoOperation is off it takes no list, and quiet stays as it was. */ }
        attribute cqPauseLeft : Integer[0..1] {
            doc /* While the CQ pause lasts: the lists left of it, one less at each list that
                 counts for it, a list with nothing to call taken while no context reason
                 applies (WstxCqWhenIdle::'CL-097-11'); absent while there is none and while
                 AutoOperation is off. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute leave : LeaveCount[0..1] {
            doc /* Present while AutoOperation is on and a QSO is in progress. */ }
        attribute pausedCalls : Integer[0..1] {
            doc /* While AutoOperation is on and the OtherStation of the QSO in progress is busy:
                 the paused calls of the message due (WstxLeave::'CL-097-06'). Absent while he
                 is not busy; the count behind it is kept as that requirement says and shows
                 again at the next busy pause of the same message due. */ }
        attribute txChoice : TxChoice[0..1] {
            doc /* The last TxOffset choice (WstxAutoTxOffset::'CL-039-09'): set at every
                 choice, also one that keeps the current Tx (a call from a running CQ that
                 keeps the CQ's Tx, a choice equal to the current Tx); a move with no
                 candidate left makes no choice and leaves it as it was. Absent until
                 AutoOperation chooses after it was switched on; a change of the
                 OperatingStrategy keeps it. */ }
        attribute error : AutoErrorDetail[0..1] {
            doc /* From the stop that gives it (WstxLeave::'CL-097-04',
                 WstxCqWhenIdle::'CL-097-08'), a later one in its place, until the first start
                 whose answer carries no reason of Tx control (WstxTargetChoice::'CL-119-08').
                 Absent while AutoOperation is off and at a switchOn; a change of the
                 OperatingStrategy keeps it. */ }
    }
    attribute def TxChoice {
        doc /* A TxOffset choice (WstxAutoTxOffset::'CL-039-09'). */
        attribute txOffsetHz : Integer;
        attribute powerDb : Integer[0..1] {
            doc /* The level of the chosen offset as the FreeSlotStatus it was chosen from gives
                 it (WstxQsoControl::FreeSlotGridOffset::levelDb), in whole dB, negative below
                 the floor: also for a choice made by nearness and not by level (a call from a
                 running CQ). Absent when that FreeSlotStatus has no counted period, and for a
                 kept Tx off the grid, which has no level. */ }
    }
    port def AutoControlPort {
        doc /* Written from the supervisor's side; auto uses the conjugate. AutoContext and
             HaltAutoOperation have no answer. Every switchOn and switchOff is answered once,
             by the AutoActivity that names it. AutoActivity is also given unasked.
             AutoOperation reports no readiness: it answers in every state. */
        out item switchAutoOperation : SwitchAutoOperation;
        out item haltAutoOperation : HaltAutoOperation;
        out item context : AutoContext;
        in item activity : AutoActivity;
    }
    interface def AutoControl {
        doc /* The supervisor switches AutoOperation, halts it and tells it of OwnStation; auto
             reports its status. */
        end station : AutoControlPort;
        end auto : ~AutoControlPort;
    }
}
