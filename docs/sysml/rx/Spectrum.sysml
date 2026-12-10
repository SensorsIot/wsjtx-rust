package WstxSpectrum {
    private import ScalarValues::*;
    private import WstxRxPart::ReceiveService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::LeftOpen;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-006-03'> 'Spectrum rows' {
        subject rxControl : ReceiveService;
        in ref backend : WstxShack::Backend;
        doc /* Rx control MUST publish, for each second of the receive stream, a thin
             spectrum row, and for each fifth of a second a detailed row (SpectrumRow,
             DetailedSpectrumRow).
             No row is short and none spans a break in the stream (the start of an epoch,
             a gap of known length, or an OperatingModeGiven that changes the OperatingMode,
             WstxStationAuthority::'CL-005-08'): a row, thin or detailed, is
             published only when every sample its levels are formed
             from has come before the next break, and a row whose later samples lie
             beyond a break, or never come, is not published; the next row begins at the
             first whole multiple of its row length at or after the break. */
        assume WstxCapture::'CL-008-02' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @LeftOpen {
            what = "how many samples after a row its levels are formed from, and so how many "
                + "whole rows before a break are not published; every row published is "
                + "whole and begins on a multiple of its row length";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-010-001'> 'Spectrum rows of the stream' {
        subject rxControl : ReceiveService;
        @CaseLevel { level = 1; }
        enum def StreamBreak {
            enum none;
            enum gap {
                doc /* Stands for the start of an epoch and a change of the OperatingMode too, which
                     CL-006-03 takes alike as a break in the stream. Needs a gap that ends
                     inside a row. */ }
        }
        in streamBreak : StreamBreak default StreamBreak::none {
            ref varies :> rxControl.audio.samples.discontinuity; }
        objective { verify 'CL-006-03'; }
    }
}
