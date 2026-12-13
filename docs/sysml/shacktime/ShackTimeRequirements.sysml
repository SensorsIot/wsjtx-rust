package WstxShackTimeRequirements {
    doc /* The rules of the shack time and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;
    private import WstxSettings::OperatingMode;

    requirement <'CL-043-01'> 'The shack time kept' {
        subject shackTime : WstxShackTime::ShackTime;
        doc /* While the shack runs, the shack time MUST run on the PC clock, keep its clock
             correction in step with the stations the stations' receives hear, and give every
             reader the same time at once (clockCorrectionLimits).
             The shack time (currentTimeMs) is the PC clock's time of day plus clockCorrection; at
             the shack's start clockCorrection is startCorrectionMs and the shack time is
             synchronized. It is the same for every reader: each station's receive over
             receiveShackTime, each station's transmit over txBegin and each station's QSO over
             qsoShackTime; every read after a change of clockCorrection gives the new one. It is
             given at once, also while it is not synchronized, with its condition (timeCondition,
             the state of its life); what a reader must not do on a time that is not synchronized
             is that reader's rule. It gives the ShackUI its condition and its clock correction,
             to be shown, each receive the PC's monotonic time, and each slice twin the PC clock's
             time of day and the PC's monotonic time (sliceTwinTimePort).
             The time of day it gives a slice twin is read within bracketMaxMs around a reading
             of the monotonic time (pcReadingLimits). A reading that cannot be done within
             bracketMaxMs fails; the shack time then gives the time of day of its last reading
             that did not fail, carried on by the monotonic time, and without one the reading
             that failed.
             The shack time takes the requests of all stations as they come. A clock correction
             request of a receive ('CL-043-02') moves clockCorrection toward the stations heard:
             it becomes clockCorrection minus the request's difference, but changes by at most
             maxSlewPerSpanMs in total within one span, one total for all stations. A span runs
             from a whole multiple of the request's period length, counted on the PC clock from
             the Unix epoch, to the next, and a request lies in the span of its time on its own
             period length. The take-up of a step does not count in it. The total is kept for
             the last span in which clockCorrection moved toward the stations heard; a request in
             any other span, also an earlier one after a step back or one on another period
             length, starts with the whole budget.
             A coarse request ('CL-043-04') is taken only while no request that is not coarse
             has come from any station since the shack's start (evidenceGiven false); one that
             is not taken changes nothing. One taken changes clockCorrection by its distance;
             maxSlewPerSpanMs does not bound it. The shack time is then coarse until a request
             that is not coarse comes: within txBoundMs either way it is synchronized, beyond it
             unsynchronized.
             The shack time notices a step of the PC clock, a move of more than maxStepMs against
             the PC's monotonic time since the latest request, at the first request or read after
             it; until then it moves with the PC clock and its condition stays as it was. It then
             subtracts the step from a nonzero clockCorrection, so that the shack time is
             continuous, and gives pcClockStepped to every receive. A clockCorrection then beyond
             maxStepRestartMs either way is 0; a clockCorrection of 0 stays 0.
             Apart from coarse, the shack time is unsynchronized while the latest request of any
             station counts (latestRequestCounts: no older than requestMaxAgeS on the PC's
             monotonic time, no step noticed since) and its difference is beyond txBoundMs either
             way, and synchronized otherwise.
             The PC clock is never set. */
        @DiffersFromSource {
            what = "WSJT-X works on the PC clock alone; the shack time adds a clock correction "
                + "found from the stations heard and from the rhythm of the band ('CL-043-01', "
                + "'CL-043-04').";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-043-002'> 'The clock correction and the condition of the shack time' {
        subject shackTime : WstxShackTime::ShackTime;
        @CaseLevel { level = 1; }
        enum def EstimateKind { enum noEvidence; enum evidenceWithinBound;
            enum evidenceBeyondBound; }
        enum def InOneSpan { enum oneRequest; enum twoMoves; enum moveThenTakeUp; }
        enum def AfterEstimate { enum noneBelowMaxAge; enum noneBeyondMaxAge; enum nextStillOff;
            enum nextAgreeing; }
        enum def StepAfterEstimate { enum noStep; enum atZero; enum atNonzero; enum beyondRestart; }
        enum def ReadMoment { enum afterRequest; enum atShackStart; enum afterStepBeforeRequest; }
        enum def TakeUp { enum atRead; enum atRequest; }
        enum def RequestingStations { enum oneStation; enum twoInOneSpan; }
        enum def PCReading { enum withinBracket; enum failedAfterGood; enum failedWithoutGood; }
        in estimate : EstimateKind default EstimateKind::evidenceWithinBound {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest; }
        in perSpan : InOneSpan default InOneSpan::oneRequest {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest;
            ref :> shackTime.pcTimePort.timeOfDayMs; }
        in requestMode : OperatingMode default OperatingMode::ft8 {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest; }
        in afterEstimate : AfterEstimate default AfterEstimate::noneBelowMaxAge {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest;
            ref :> shackTime.pcTimePort.monotonicMs; }
        in stepAfterEstimate : StepAfterEstimate default StepAfterEstimate::noStep {
            ref :> shackTime.pcTimePort.timeOfDayMs; ref :> shackTime.pcTimePort.monotonicMs; }
        in read : ReadMoment default ReadMoment::afterRequest {
            ref :> shackTime.receiveShackTimePort.currentTimeMs; }
        in takeUp : TakeUp default TakeUp::atRead {
            ref :> shackTime.receiveShackTimePort.currentTimeMs;
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest; }
        in requestingStations : RequestingStations default RequestingStations::oneStation {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest; }
        in coarseAfterEvidence : Boolean default false {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest;
            ref :> shackTime.evidenceGiven; }
        in pcReading : PCReading default PCReading::withinBracket {
            ref :> shackTime.sliceTwinTimePort.timeOfDayMs;
            ref :> shackTime.pcReadingLimits.bracketMaxMs; }
        objective { verify 'CL-043-01'; }
    }
}
