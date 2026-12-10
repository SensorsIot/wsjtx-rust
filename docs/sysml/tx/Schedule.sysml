package WstxSchedule {
    private import WstxTxPart::TransmitService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;
    private import WstxModeProcessing::OperatingMode;

    requirement <'CL-009-02'> 'The start of a transmission in its period' {
        subject txControl : TransmitService;
        doc /* Tx control MUST, for every TransmitRequest, plan the start of its transmission in
             the period the request names from StationTime, start a late one inside the
             start window by leaving out what has passed, and refuse a start it cannot make
             in that period (StartWindow, OperatingMode).
             The plan says when the audio of a transmission starts and at which sample of
             its waveform.
             It is made from StationTime (StationTime::utcMs), for the OperatingMode and the
             period the request names.
             While StationTime::timeCondition is not synchronized the start is refused with
             TransmitRefusalReason::clockNotSynchronized.
             A period start that is not a whole multiple of the period length of the
             OperatingMode is refused with misalignedPeriod.
             Up to the audio delay after the period start the audio starts at the audio
             delay, with the first sample of the waveform.
             After it, while the window is open, the audio starts at once and from the
             sample that would play at that moment had it started on time: the time
             passed since the audio delay, in samples of the waveform's rate, rounded
             down. Where that sample lies at or after the end of the waveform, the start is
             planned all the same, at that moment, with no sample left to play (CL-009-03).
             From the moment the window closes the start is refused with stalePeriod.
             When several of these refusals apply, the first of clockNotSynchronized,
             misalignedPeriod and stalePeriod, in this order, is given, and the order
             counts; every two neighbouring refusals can both apply, and the first decides.
             A request for a period any distance ahead waits for it.
             A request stays with its period and is not moved to a later one.
             Once the request is keyed, a change of the ClockCorrection moves neither its
             period nor its planned audio start: they stay on the PCClock as they were planned,
             and the new ClockCorrection counts from the next request planned.
             The start is best effort: no time is promised under load; when Tx control
             notices the period start or the audio delay late, the rules above apply to
             the moment it notices it. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-006-001'> 'A start planned for its period' {
        subject txControl : TransmitService;
        @CaseLevel { level = 1; }
        enum def RequestAt {
            enum beforeAudioDelay; enum afterAudioDelay;
            enum afterAudioEnd {
                doc /* Taken while the window of its period is open, after the audio of its
                     waveform would have ended. Needs operatingMode ft4. */ }
            enum periodsAhead {
                doc /* For a period two or more periods after the next one of its
                     parity. */ }
        }
        in operatingMode : OperatingMode :> txControl.qso.request.operatingMode
            default OperatingMode::ft8;
        in requestAt : RequestAt default RequestAt::beforeAudioDelay {
            ref varies :> txControl.qso.request; }
        objective { verify 'CL-009-02'; }
    }
}
