package WstxHoldTx {
    private import WstxTerms::Limits;
    private import ScalarValues::*;
    private import WstxQsoPart::QSOService;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* Where a QSO transmits (the Rx and Tx offsets, Hold Tx, the parity and the
         FreeSlots), and Call 1st. */

    requirement <'CL-010-11'> 'The Rx and Tx offsets, Hold Tx and Call 1st' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, qso MUST keep the Rx and Tx offsets, Hold Tx, Call 1st
             and the own parity, and set them when a command sets one of them, at a
             selection, Tx following Rx only while Hold Tx is off, and move Tx to a free place
             when the OtherStation answers another callsign (OffsetLimits).
             SetAudioOffset sets the Rx offset, the Tx offset or both; with neither it is
             invalidRequest. Rx lies from OffsetLimits::rxMinHz to OffsetLimits::rxMaxHz, Tx
             from OffsetLimits::txMinHz to OffsetLimits::txMaxHz in both OperatingModes; a
             value outside is outOfRange.
             SetAudioOffset switches nothing on.
             Hold Tx (QSOStatus::holdTx) and Call 1st (QSOStatus::callFirst) are
             QSOShared::holdTx and QSOShared::callFirst of the first QSOContext. After that
             SetHoldTx and SetCallFirst set each to its enabled, a QSOContext sets each to its
             QSOShared value only when that differs from the value of the QSOContext before
             it, and a Hound that becomes the activity in force sets Hold Tx on
             (WstxSpecialActivities::'CL-024-04'); whichever came last stands, so a QSOContext
             whose value is unchanged leaves a SetHoldTx or SetCallFirst in force. SetHoldTx
             switches Hold Tx also under the Hound, where Hold Tx changes nothing: a selection
             never moves Tx under the Hound.
             SetHoldTx and SetCallFirst are accepted also when they change nothing; neither has
             a refusal of its own.
             A selection (a preparation from a DecodedMessage, WstxStandardQso::'CL-010-01')
             moves Rx onto the DecodedMessage's frequency, rounded, which lies
             in the Rx range; with Hold Tx off
             Tx goes there too, unless the DecodedMessage is to the
             profile's callsign, the station is a Hound, or the frequency is outside the Tx
             range.
             QSOConfig::rxOffsetHz and QSOConfig::txOffsetHz are the offsets at station start.
             SetAudioOffset is refused, in this order, the first that applies: invalidRequest;
             outOfRange. The two cannot both apply: without an offset no value is out of range.
             Tx changes only by SetAudioOffset, by a selection while Hold Tx is off, by the
             busy move, and under the Hound by its rules (WstxSpecialActivities::'CL-024-04').
             The busy move: when the DecodedMessages Rx control publishes for a period make the
             OtherStation of the QSO in progress busy with a callsign (QSOStatus::busyWith
             becomes present, or names another callsign: WstxStandardQso::'CL-010-28'), qso
             moves Tx at once, before its next transmission, to the offset the TxOffset choice
             takes for a move (WstxAutoTxOffset::'CL-039-09': of the grid of the FreeSlotStatus
             qso last gave, clear of the OtherStation's signal by his newest DecodedMessage,
             none overlapping the current Tx); with no such offset Tx stays. It moves so with
             Hold Tx on or off and with AutoOperation on or off; Rx stays, and the QSO goes on.
             Tx stays where the move put it until a SetAudioOffset, a selection that moves Tx
             or the next busy move.
             The own parity is the parity of the periods qso transmits in; it is odd at
             station start. A selection sets it to the parity opposite the DecodedMessage's
             period; SelectRow, EnterCallsign, CallEnteredStation, StartCQ and an OperatingMode
             change keep it. SetPeriodParity sets it at any time; during a QSO the
             next request goes in the new parity and OtherStation messages count in the other
             one. A Hound
             keeps odd: SetPeriodParity even is stateConflict. */
        assume WstxStandardQso::'CL-010-01' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-28' { in :>> qso = qso; in :>> backend = backend; }
        assume 'CL-065-01' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @DiffersFromSource {
            what = "WSJT-X stops the transmission when the OtherStation answers another station "
                + "within 50 Hz of the Tx (stopTolerance in DecodedMessageReaction.cpp); the "
                + "station goes on with the QSO and moves its Tx to a free place, the busy move "
                + "of 'CL-010-11'.";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow_settings.cpp, "
                + "HoldTxFreq saved with the settings and off at the first start";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def OffsetLimits :> Limits {
        doc /* The bounds within which the RxOffset and the TxOffset are set. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Rx and Tx frequency fields "
                + "(RxFreqSpinBox and TxFreqSpinBox of widgets/mainwindow.ui, 200 to 5000 Hz)";
        }
        attribute rxMinHz : Integer = 200 { doc /* The lowest Rx offset. */ }
        attribute rxMaxHz : Integer = 5000 {
            doc /* The highest Rx offset. */
            @BuildStatus { build = ImplementationStatus::partial; } }
        attribute txMinHz : Integer = 200 { doc /* The lowest Tx offset. */ }
        attribute txMaxHz : Integer = 5000 { doc /* The highest Tx offset, in FT8 and FT4. */ }
    }

    verification <'TC-039-009'> 'Offsets, Hold Tx and Call 1st' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def OffsetTrigger {
            enum selection; enum setAudioOffset;
            enum setParity { doc /* During a QSO. */ }
            enum 'entry' {
                doc /* Stands for SelectRow, EnterCallsign, CallEnteredStation, StartCQ and a change
                     of OperatingMode, which keep Rx, Tx and the parity alike. */ }
            enum setCallFirst;
            enum busyMove {
                doc /* The OtherStation's message to another callsign: Tx moves by the TxOffset
                     choice, Rx stays. */ }
            enum busyMoveNoneFree {
                doc /* Needs no offset of the choice left: Tx stays. */ }
            enum callFirstSettingChanged {
                doc /* A QSOContext whose callFirst differs from the one before: Call 1st
                     follows it; stands for its holdTx too, which Hold Tx follows alike. */ }
            enum callFirstSettingKept {
                doc /* Needs a SetCallFirst before it: a QSOContext whose callFirst is unchanged
                     leaves Call 1st as SetCallFirst set it; stands for SetHoldTx and holdTx
                     too, which keep Hold Tx alike. */ }
        }
        enum def OffsetDecodedMessage {
            enum followable;
            enum exception {
                doc /* Needs Hold Tx off; stands for a DecodedMessage to the profile's callsign,
                     a Hound, and a frequency outside the Tx range, which keep Tx
                     alike. */ }
        }
        in trigger : OffsetTrigger default OffsetTrigger::selection {
            ref varies :> qso.operations.callStation;
            ref variesToo :> qso.operations.setAudioOffset;
            ref variesAlso :> qso.operations.context.operatingMode;
            ref variesAsWell :> qso.operations.setParity;
            ref variesFurther :> qso.operations.enterCallsign;
            ref variesWith :> qso.operations.selectRow;
            ref variesMore :> qso.operations.setCallFirst;
            ref variesLast :> qso.operations.context.shared.callFirst;
            ref variesBeside :> qso.operations.context.shared.holdTx;
            ref variesAgain :> qso.decodedMessages.decodedMessage; }
        in holdTx : Boolean :> qso.operations.setHoldTx.enabled default true;
        in decodedMessage : OffsetDecodedMessage default OffsetDecodedMessage::followable {
            ref varies :> qso.decodedMessages.decodedMessage;
            ref variesAlso :> qso.operations.context.config.activity; }
        objective { verify 'CL-010-11'; }
    }

    attribute def FreeSlotLimits :> Limits {
        doc /* The grid and the counted periods of the FreeSlots. */
        attribute periodsPerParity : Integer = 4 {
            doc /* How many of the latest periods of the judged parity are counted. */ }
        attribute stepHz : Integer = 10 {
            doc /* The grid of the FreeSlots: one offset every stepHz. */ }
        attribute ft8SignalHz : Integer = 50 {
            doc /* The width of the signal an FT8 offset stands for: the FT8 bandwidth
                 (WstxModeProcessing::OperatingModeFigures::ft8BandwidthHz) rounded up to
                 stepHz. */ }
        attribute ft4SignalHz : Integer = 90 {
            doc /* The width of the signal an FT4 offset stands for: the FT4 bandwidth
                 (OperatingModeFigures::ft4BandwidthHz, 83.33 Hz) rounded up to stepHz. */ }
    }

    requirement <'CL-065-01'> 'The FreeSlots' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, qso MUST keep the FreeSlots given as each build finds
             them, with or without a QSO, and give them again from the first build after Rx control
             was not ready (WstxQsoControl::FreeSlotStatus). The FreeSlots are the offsets of the
             grid (FreeSlotLimits::stepHz) within WstxQsoControl::FreeSlotRange of the
             OperatingMode, from its low offset, whose level is 0 or less and whose signal overlaps
             no decoded station of a counted period; no clearance and no fallback apply to them.
             The level: every offset f stands for the signal [f, f + width) of the
             OperatingMode (FreeSlotLimits::ft8SignalHz, ft4SignalHz). The judged parity is the
             parity of the periods the station receives in: while a QSO is in progress the parity
             its OtherStation transmits in, during a CQ the other of the parity the CQ is
             transmitted in, otherwise the parity of the period in progress. The counted periods
             are the received ones among the last FreeSlotLimits::periodsPerParity periods of the
             judged parity that are due: a period is due once it has ended, or earlier, while in
             progress, once its complete publication is there, and never before it starts. A
             period the station transmitted in, or did not receive, leaves a gap that no older
             period fills. Only periods after the last change of the station's band, and of Rx
             control's source, count. In a counted period an offset reads the mean level of the
             detailed spectrum bins of its signal over the period's rows (the DetailedSpectrumRows
             whose periodStartUTC is that period's start), less the mean of that period's passband
             floor over the same bins. Its level is the highest of these over the counted periods,
             in whole dB; a level below the floor is negative. Without a counted period an offset
             has no level. The passband floor of a period is the one WSJT-X's decoder fits to the
             period's levels from 300 to 2700 Hz. A period whose levels do not reach the floor's top
             bin has no floor and does not count. Each build also gives every offset of the grid
             within FreeSlotRange of the OperatingMode with its level and whether its signal
             overlaps a decoded station of a counted period (WstxQsoControl::FreeSlotGridOffset), so
             that every reader of FreeSlotStatus reads the one judgement.
             The open ranges (WstxQsoControl::FreeSlot) are the union of their signals:
             overlapping ones join, touching ones stay apart, so each is at least one width
             long, and they ascend without overlap.
             A build happens at each period start; when the DecodedMessages of a counted period are
             published, and the complete publication of the period in progress of the judged
             parity; at once when a QSO or a CQ starts (WstxQsoTransmit::'CL-111-02'),
             completes (WstxStandardQso::'CL-010-02') or ends (WstxStandardQso::'CL-011-04');
             at once when Rx control's source, its OperatingMode or the station's band changes. Each
             build gives FreeSlotStatus; while Rx control is not ready FreeSlotStatus is not given.
             The waterfall's periods come from the display port
             (WstxDisplayData::DetailedSpectrumRow); a period with tx true is not kept, and a
             new source starts empty. */
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume WstxSpectrum::'CL-006-03' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxQsoTransmit::'CL-111-02' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxStandardQso::'CL-011-04' { in :>> qso = qso; in :>> backend = backend; }
        assume WstxStandardQso::'CL-010-02' { in :>> qso = qso; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the decoder's baseline fit of the "
                + "passband";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-066-002'> 'The FreeSlots built' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def BuildTrigger {
            enum periodStart; enum decodedMessagesPublished; enum completePublication;
            enum qsoStartsOrEnds; enum sourceOperatingModeOrBand;
        }
        enum def BuildCounted {
            enum some;
            enum none { doc /* Stands for periods without a floor, which do not count alike. */ }
            enum gap {
                doc /* Stands for a period of the judged parity the station transmitted in and
                     one it did not receive, which leave a gap alike: no older period fills
                     it. */ }
        }
        in trigger : BuildTrigger default BuildTrigger::periodStart {
            ref varies :> qso.time; ref variesToo :> qso.decodedMessages.periodSpan;
            ref variesAlso :> qso.operations.startCQ; ref variesAsWell :> qso.operations.context; }
        in receiveReady : Boolean default true { ref varies :> qso.decodedMessages.readiness; }
        in inQSO : Boolean default false {
            ref varies :> qso.operations.startCQ; ref variesToo :> qso.operations.callStation; }
        in counted : BuildCounted default BuildCounted::some {
            ref varies :> qso.decodedMessages.periodSpan; }
        in operatingMode : OperatingMode :> qso.operations.context.operatingMode
            default OperatingMode::ft8;
        objective { verify 'CL-065-01'; }
    }
}
