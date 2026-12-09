package WstxKeptDecodedMessages {
    private import WstxTerms::Limits;
    private import ScalarValues::*;
    private import WstxRxPart::ReceiveService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::LeftOpen;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-008-03'> 'DecodedMessages numbered and kept' {
        subject rxControl : ReceiveService;
        in ref backend : WstxShack::Backend;
        doc /* Rx control MUST number the DecodedMessages of an epoch without a gap, keep the latest
             of them for reading, and go on under a new source identity after a loss in
             the capture (DecodedMessageLimits).
             Each ProcessingResult of a DecoderRun of the current source becomes one DecodedMessage
             with the next sequence.
             A ProcessingResult is dropped when the sequence count is at its end.
             Rx control keeps the latest DecodedMessages, at most keptDecodedMessages of them; the
             oldest may leave earlier, and firstSequence grows as they leave.
             ReadDecodedMessages is answered with the kept DecodedMessages from its cursor on, in
             the order of their sequence, at most its limit of them; a page may have fewer.
             A page has at least one DecodedMessage while its cursor is below nextSequence.
             A ReadDecodedMessages is checked in the order of the next four sentences, the first
             that applies gives its answer, and the order counts.
             A malformed ReadDecodedMessages, one whose source id is not of the form of
             SourceIdentity::sourceId, whose cursor is below 0 or above maxCount, or whose
             limit is not from 1 to maxLimit, is answered Refused with invalidRequest.
             One that names another source than the current one, also while there is
             none, is answered Refused with notFound.
             One with a cursor before firstSequence is answered CursorExpired.
             One with a cursor beyond nextSequence is answered Refused with
             invalidRequest.
             A cursor before firstSequence and one beyond nextSequence cannot both apply,
             since firstSequence is never above nextSequence. Every other two
             neighbouring checks can both apply, and the first decides.
             With every epoch, and every OperatingModeGiven that changes the OperatingMode
             while Rx control has a source (WstxStationAuthority::'CL-005-08'), the stream gets
             a new source id, the DecodedMessages are numbered from 0 again, and the view last
             published and LiveReceiveValues::lastOverrun are cleared.
             A gap of known length, a marked block that is not the first of its epoch,
             keeps the source, the DecodedMessages and the view last published.
             When Rx control stops being ready, it forgets the source and drops the kept
             DecodedMessages.
             LiveReceiveValues::lossEpochs counts the epochs since station start whose EpochProposal
             has the reason captureLoss, but not the first epoch after station start nor the
             first after the capture was not ready; LiveReceiveValues::lastLoss is the
             disturbance of the EpochProposal of the latest epoch counted. */
        assume WstxCapture::'CL-008-02' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-006-02' {
            in :>> rxControl = rxControl;
            in :>> backend = backend;
        }
        @LeftOpen {
            what = "when the oldest DecodedMessages leave before keptDecodedMessages is reached; "
                + "at least DecodedMessageLimits::keptMinDecodedMessages stay";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def DecodedMessageLimits :> Limits {
        doc /* The limits of the DecodedMessages. */
        attribute keptDecodedMessages : Integer = 2048;
        attribute keptMinDecodedMessages : Integer = 1024 {
            doc /* The fewest of the latest DecodedMessages that stay kept. */ }
        attribute maxCount : Integer = 2 ** 53 - 1 {
            doc /* The highest sequence of a DecodedMessage, and the highest view id
                 (CL-007-01). */ }
        attribute maxLimit : Integer = 16 { doc /* The highest limit of a ReadDecodedMessages. */ }
    }

    verification <'TC-009-004'> 'DecodedMessages across a loss in the capture' {
        subject rxControl : ReceiveService;
        @CaseLevel { level = 1; }
        enum def StreamEvent {
            enum none;
            enum operatingModeChange {
                doc /* Stands for an epoch of a capture start too, which CL-008-03 takes
                     alike: a new source, its DecodedMessages numbered from 0, the view last
                     published and lastOverrun cleared. */ }
            enum lossEpoch;
            enum captureLost { doc /* Needs the capture ready again with a new epoch. */ }
        }
        in streamEvent : StreamEvent default StreamEvent::none {
            ref varies :> rxControl.audio.epoch; ref variesToo :> rxControl.control.operatingMode;
            ref variesAlso :> rxControl.audio.status; }
        enum def DecodedMessagesRead { enum within; enum atNext; }
        in decodedMessagesRead : DecodedMessagesRead default DecodedMessagesRead::within {
            ref varies :> rxControl.control.readDecodedMessages; }
        in limitGiven : Boolean default true {
            ref varies :> rxControl.control.readDecodedMessages.limit;
        }
        objective { verify 'CL-008-03'; }
    }
}
