package WstxAutoTxOffset {
    private import WstxTerms::Limits;
    private import ScalarValues::*;
    private import WstxAutoPart::AutoService;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* Where OwnStation transmits under AutoOperation, and when AutoOperation moves its
         Tx. */

    requirement <'CL-039-09'> 'The TxOffset choice' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* Each time AutoOperation calls an OtherStation, transmits CQ or moves its Tx
             (WstxTargetChoice::'CL-039-05', WstxCqWhenIdle::'CL-097-08', CL-097-05, CL-097-13,
             WstxLeave::'CL-097-04'), AutoOperation MUST take the TxOffset from the quietest
             free place in the audio, clear of the OtherStation it calls, and set it on the QSO
             before the start (FreeSlotChoiceLimits); the process ends with the answer to the
             last command it gives.
             The candidates are the offsets of the FreeSlotStatus' grid
             (WstxQsoControl::FreeSlotStatus::offsets, one every
             WstxHoldTx::FreeSlotLimits::stepHz) from FreeSlotChoiceLimits::candidateLowHz up to
             the high offset of WstxQsoControl::FreeSlotRange of the OperatingMode; each keeps
             FreeSlotChoiceLimits::clearanceHz from the OtherStation's signal (the offset of his
             newest DecodedMessage in the list AutoOperation took). The current Tx
             (QSOStatus::txOffsetHz) is a candidate only when it is one of them: an offset off
             the grid has no level and no judgement of the decoded OtherStations, and is only
             the place from which the ties and the choice without a counted period measure the
             nearness. For a move, candidates whose signal overlaps the current Tx are left out;
             with none left Tx stays.
             Of them, while one is left: those whose signal overlaps no OtherStation decoded in
             a counted period; of those, the ones whose signal stays at or below
             FreeSlotChoiceLimits::upperEdgeHz.
             The lowest level wins, also below the floor; of equal levels the current Tx, then
             the nearer to it, then the lower. What the OtherStation decodes at his end plays
             no part; the clearance is kept from his own signal.
             Without a counted period no OtherStation is decoded in a counted period and the
             upper edge plays no part: the current Tx is chosen when it is a candidate, else
             the nearest candidate, the lower on a tie; the choice is made by nearness, and its
             level is absent.
             A call from a running CQ keeps the CQ's Tx unless it is within clearanceHz of
             the OtherStation it calls; then the nearest candidate clear of him and, while one
             is free, of the decoded OtherStations, the lower on a tie, by nearness and not by
             level.
             Every offset f stands for the signal [f, f + width) of the OperatingMode
             (WstxHoldTx::FreeSlotLimits::ft8SignalHz, ft4SignalHz). The levels, the decoded
             OtherStations and the counted periods are those of the FreeSlotStatus qso last
             gave (WstxQsoControl::FreeSlotStatus::offsets and periods, WstxHoldTx::'CL-065-01').
             AutoOperation reads them, and the QSOStatus it last
             took, at the moment it chooses; it acts on no change of either.
             AutoOperation sets the choice with SetAudioOffset with txOffsetHz alone, so Rx stays;
             while QSOStatus::holdTx is false (AutoOperation switched it on when it went on,
             WstxAutoMode::'CL-039-22', and the operator may switch it off meanwhile, as a
             setting) it first gives SetHoldTx with enabled true, so that a CallStation, whose
             preparation puts Rx onto the OtherStation, leaves Tx where AutoOperation set it
             (WstxHoldTx::'CL-010-11'). A choice equal to the current Tx gives no
             SetAudioOffset.
             The commands are given through WstxTargetChoice::'CL-119-08'. Every candidate lies
             within the QSO's Tx range (WstxHoldTx::OffsetLimits), so no SetAudioOffset of the
             choice is refused outOfRange.
             AutoActivity::txChoice names each choice and the level of its offset (TxChoice),
             also a choice made by nearness and one that keeps the current Tx; a move with no
             candidate left makes no choice and leaves txChoice as it was. */
        require WstxTargetChoice::'CL-119-08' { in :>> auto = auto; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def FreeSlotChoiceLimits :> Limits {
        doc /* The bounds of the TxOffset choice. */
        attribute clearanceHz : Integer = 50 {
            doc /* The gap OwnStation's signal keeps from the signal of the OtherStation it
                 calls; between the lower edges of the two signals it is this and the width
                 of the signal (WstxHoldTx::FreeSlotLimits): FT8 100 Hz, FT4 140 Hz. */ }
        attribute candidateLowHz : Integer = 500 { doc /* The lowest candidate. */ }
        attribute upperEdgeHz : Integer = 2400 {
            doc /* Up to here the receivers' filters are flat: a signal goes above it only
                 when no offset below is free. */ }
    }

    verification <'TC-039-010'> 'The quietest free TxOffset chosen' {
        subject auto : AutoService;
        @CaseLevel { level = 1; }
        enum def TxOffsetTrigger {
            enum callStation; enum startCQ; enum move;
            enum callFromCQ {
                doc /* With otherStation clearOfTx: the CQ's Tx is kept, no SetAudioOffset, and
                     txChoice names it with its level. */ }
            enum moveWithNoneLeft {
                doc /* A move at which every candidate overlaps the current Tx: Tx stays, no
                     SetAudioOffset is given, and txChoice stays as it was. */ }
        }
        enum def Counted {
            enum some;
            enum none { doc /* Stands for periods without a floor, which do not count alike. */ }
        }
        enum def OtherStationPlace {
            enum clearOfTx;
            enum withinClearanceOfTx {
                doc /* Needs a call: the OtherStation's signal lies within clearanceHz of the
                     current Tx, for callFromCQ of the CQ's Tx, which is then no candidate:
                     the call from the CQ takes the nearest candidate clear of him. */ }
        }
        enum def FloorLevels {
            enum atOrAbove;
            enum belowFloor {
                doc /* Needs counted periods in which the quietest candidates lie below the
                     floor with levels that differ: the lowest wins and is named with its
                     negative level. */ }
        }
        in trigger : TxOffsetTrigger default TxOffsetTrigger::callStation {
            ref varies :> auto.ranked.ranked; ref variesToo :> auto.qso.status; }
        in counted : Counted default Counted::some { ref varies :> auto.qso.freeSlotStatus; }
        in freeOfDecodedMessages : Boolean default true { ref varies :> auto.qso.freeSlotStatus; }
        in belowEdgeFree : Boolean default true { ref varies :> auto.qso.freeSlotStatus; }
        in tie : Boolean default false { ref varies :> auto.qso.freeSlotStatus; }
        in otherStation : OtherStationPlace default OtherStationPlace::clearOfTx {
            ref varies :> auto.ranked.ranked; ref variesToo :> auto.qso.status; }
        in floorLevels : FloorLevels default FloorLevels::atOrAbove {
            ref varies :> auto.qso.freeSlotStatus; }
        in currentIsCandidate : Boolean default true { ref varies :> auto.qso.status; }
        in holdTx : Boolean default true { ref varies :> auto.qso.status; }
        in operatingMode : OperatingMode :> auto.control.context.operatingMode
            default OperatingMode::ft8;
        assert constraint levelsNeedCounted {
            counted == Counted::some or (freeOfDecodedMessages and belowEdgeFree
                and floorLevels == FloorLevels::atOrAbove) }
        assert constraint noOtherStationForCQ {
            trigger != TxOffsetTrigger::startCQ
                or otherStation == OtherStationPlace::clearOfTx }
        objective { verify 'CL-039-09'; }
    }

    requirement <'CL-097-05'>
        'AutoOperation moves its Tx between unanswered calls and off its OtherStation' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* While AutoOperation is on, AutoOperation MUST move the Tx of the QSO in progress
             between unanswered calls, until the OtherStation's first progress, as his PSK
             case says, and move it off the OtherStation whenever his
             signal comes within the clearance of the Tx (WstxAutoMode::AutoOperation); it
             starts when AutoOperation goes on and ends when AutoOperation goes off.
             The PSK case, from the OtherStationHearingAnswer of WstxLeave::'CL-097-04':
             noPSKSpots while OtherStationHearingAnswer::inUse is false, while its
             otherStationHearing is absent, or while the callsign of that OtherStationHearing
             is not the OtherStation's callsign (QSOStatus::otherCallsign); otherwise heard
             while its condition is heard; notHeard while it is no and
             OtherStationHearing::sendsPSKSpots is true; noPSKSpots otherwise, also while it is
             unknown.
             The order counts: an OtherStationHearing whose callsign is not the OtherStation's
             callsign and the condition heard can both apply, and noPSKSpots decides; heard and
             notHeard cannot both apply: an OtherStationHearingAnswer has one condition.
             Their moveEvery values are AutoKeys::moveEveryHeard, AutoKeys::moveEveryNotHeard
             and AutoKeys::moveEveryNoReports.
             At each unanswered call (WstxLeave::'CL-097-04') the count since the call or the
             last move, a count of the QSO (WstxLeave::'CL-097-04'), rises by one; at the
             unanswered call at which it reaches or passes the moveEvery value of the case
             AutoOperation moves its Tx; a value of 0 never moves. Under the LeaveMode contest
             the moves come at the change points of WstxLeave::'CL-097-04' instead.
             The lists are the RankedLists of WstxValueOrder::'CL-039-02' that AutoOperation
             takes (WstxTargetChoice::'CL-039-05'); the unanswered calls are those
             WstxLeave::'CL-097-04' judges for that QSO; the Tx is QSOStatus::txOffsetHz of the
             QSOStatus AutoOperation last took (WstxStandardQso::'CL-010-26'); the
             DecodedMessages of a list are those of its view as Rx control gave them
             (WstxLiveReceive::'CL-007-01'); the move is the TxOffset choice's (CL-039-09).
             After the OtherStation's first progress no move of the PSK case is made, in every
             LeaveMode; under contest the change points still count, and txChanges still
             leaves. An unanswered call while the OtherStation is busy counts nothing and
             moves nothing: it is a paused call (WstxLeave::'CL-097-06').
             The count goes back to 0 when a move of the PSK case changes QSOStatus::txOffsetHz;
             one that leaves Tx where it is keeps the count, so the next unanswered call moves
             again. No other move touches the count: not the clearance move below, not a move of
             CL-097-13, not a move the operator makes.
             At each list of the OtherStation's parity, while the QSO is in progress,
             AutoOperation moves its Tx by the TxOffset choice when the OtherStation's newest
             DecodedMessage in it lies within FreeSlotChoiceLimits::clearanceHz of the Tx, before
             its next transmission, in every LeaveMode, also after progress and while he is
             busy. */
        assume WstxValueOrder::'CL-039-02' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        assume WstxLeave::'CL-097-04' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxLeave::'CL-097-06' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        require 'CL-039-09' { in :>> auto = auto; in :>> backend = backend; }
        require WstxTargetChoice::'CL-119-08' { in :>> auto = auto; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-022'> 'AutoOperation moves its Tx' {
        subject auto : AutoService;
        @CaseLevel { level = 1; }
        enum def PskCase {
            enum notHeard; enum heard;
            enum noPSKSpots {
                doc /* Stands for the feed not in use, no OtherStationHearing, one of another
                     callsign, no without reports and unknown, which take moveEveryNoReports
                     alike. */ }
        }
        enum def MoveEvery {
            enum positive;
            enum zero {
                doc /* The moveEvery value of the case is 0: no move of the PSK case, under
                     contest every unanswered call is a change point and moves nothing. */ }
        }
        enum def Answered {
            enum no; enum yes;
            enum yesUnderContest { doc /* Needs leaveMode contest. */ }
        }
        enum def Moved { enum changed; enum unchanged; }
        enum def MoveLeaveMode { enum calls; enum contest; }
        enum def OtherStationNear { enum clear; enum withinClearance; }
        in pskCase : PskCase default PskCase::notHeard {
            ref varies :> auto.hearing.answer.otherStationHearing; }
        in answered : Answered default Answered::no {
            ref varies :> auto.decodedMessages.decodedMessage;
        }
        in busy : Boolean default false { ref varies :> auto.qso.status; }
        in moveEvery : MoveEvery default MoveEvery::positive { ref varies :> auto.rules.rules; }
        in moved : Moved default Moved::changed { ref varies :> auto.qso.status; }
        in leaveMode : MoveLeaveMode default MoveLeaveMode::calls {
            ref varies :> auto.rules.rules; }
        in otherStationNear : OtherStationNear default OtherStationNear::clear {
            ref varies :> auto.decodedMessages.decodedMessage; ref variesToo :> auto.qso.status; }
        assert constraint contestAnswer {
            answered != Answered::yesUnderContest or leaveMode == MoveLeaveMode::contest }
        assert constraint changedNeedsAMove {
            moved == Moved::unchanged or (moveEvery == MoveEvery::positive
                and answered == Answered::no and not busy) }
        objective { verify 'CL-097-05'; }
    }

    requirement <'CL-097-13'> 'AutoOperation moves off another OtherStation on its Tx' {
        subject auto : AutoService;
        in ref backend : WstxShack::Backend;
        doc /* While AutoOperation is on and a QSO or a CQ is in progress, AutoOperation MUST move
             its Tx off another OtherStation that comes up on it in the periods it receives in
             before its next transmission, unless OwnStation is heard clearly or its last
             message was answered (WstxAutoMode::AutoOperation); it starts when AutoOperation goes
             on and ends when AutoOperation goes off.
             Another OtherStation comes up on the Tx at a list of the parity OwnStation receives
             in (the other than QSOStatus::parity) that contains a DecodedMessage of a callsign
             other than the OtherStation's whose signal overlaps the signal of the Tx
             (QSOStatus::txOffsetHz; an offset f stands for the signal [f, f + width) of the
             OperatingMode, CL-039-09); the OtherStation's own signal is CL-097-05's.
             OwnStation is heard clearly while the last SignalReport of the OtherStation in
             this QSO (QSO::signalReportRcvd, read as the signed whole dB in which
             WstxMessageChoice::SignalReportRange writes it) is above
             MoveOffLimits::clearlyHeardDb; without one it is not. Its last message was
             answered when the last list of the OtherStation's parity brought progress
             (WstxLeave::'CL-097-04'). A CQ has neither.
             The move is the TxOffset choice's (CL-039-09), which leaves out the candidates whose
             signal overlaps the current Tx; it is set before the next transmission and never
             changes a transmission under way. At a list at which CL-097-05 moves the Tx, at
             which AutoOperation leaves the OtherStation (WstxLeave::'CL-097-04') or calls an
             OtherStation (WstxTargetChoice::'CL-039-05', WstxCqWhenIdle::'CL-097-08'), that
             move or the TxOffset of that call is the one move, and this one makes none.
             The lists are those of WstxValueOrder::'CL-039-02' that AutoOperation takes
             (WstxTargetChoice::'CL-039-05'), with the DecodedMessages of their view as Rx control
             gave them (WstxLiveReceive::'CL-007-01'); the QSO, its parity and its Tx are those of
             the QSOStatus AutoOperation last took (WstxStandardQso::'CL-010-26'); progress, a move
             of CL-097-05, a leaving and a call are those of the same list. */
        assume WstxValueOrder::'CL-039-02' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-26' {
            in :>> qso = backend.operating.qso; in :>> backend = backend; }
        assume WstxLeave::'CL-097-04' { in :>> auto = auto; in :>> backend = backend; }
        assume 'CL-097-05' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxTargetChoice::'CL-039-05' { in :>> auto = auto; in :>> backend = backend; }
        assume WstxCqWhenIdle::'CL-097-08' { in :>> auto = auto; in :>> backend = backend; }
        require 'CL-039-09' { in :>> auto = auto; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def MoveOffLimits :> Limits {
        doc /* The bound of the move off another OtherStation on the Tx (CL-097-13). */
        attribute clearlyHeardDb : Integer = -5 {
            doc /* A SignalReport of the OtherStation above this is clear: OwnStation is
                 heard clearly, and its Tx stays on another OtherStation that comes up on
                 it. */ }
    }
}
