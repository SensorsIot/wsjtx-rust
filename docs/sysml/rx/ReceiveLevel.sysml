package WstxReceiveLevel {
    private import WstxRxPart::ReceiveService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-006-09'> 'Receive level' {
        subject rxControl : ReceiveService;
        in ref backend : WstxShack::Backend;
        doc /* Rx control MUST measure the level of the receive stream while it is ready and
             report it as LiveReceiveValues::rxLevelDb (RxLevel).
             A new value is formed with the first block that arrives once at least
             levelSeconds have passed on the MonotonicClock since the previous value,
             or since measuring started again; the value stays until then.
             Measuring starts again when the capture becomes ready, with each new epoch,
             with each OperatingModeGiven that changes the OperatingMode
             (WstxStationAuthority::'CL-005-08'), and with the first block after a transmit
             period (WstxLiveReceive::'CL-061-04'); from then until the first value, and
             while the capture is not ready, the value is absent. */
        assume WstxCapture::'CL-008-02' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        assume WstxInputAudioEndpoint::'CL-008-08' {
            in :>> capture = backend.audio.capture; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-006-005'> 'Level of the receive stream' {
        subject rxControl : ReceiveService;
        @CaseLevel { level = 1; }
        enum def Level { enum mid; enum silence; enum fullScale; }
        in level : Level default Level::mid { ref varies :> rxControl.audio.samples.samples; }
        enum def Restart {
            enum none;
            enum newEpoch {
                doc /* Stands for a change of the OperatingMode too, which CL-006-09 takes alike:
                     measuring starts again. */ }
            enum captureLost;
            enum transmitPeriodEnded {
                doc /* Needs a transmit period (CL-061-04) before the value is read. */ }
        }
        in restart : Restart default Restart::none {
            ref varies :> rxControl.audio.epoch; ref variesToo :> rxControl.audio.status;
            ref variesAlso :> rxControl.control.onAir; }
        objective { verify 'CL-006-09'; }
    }
}
