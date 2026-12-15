package WstxShackTimeRequirements {
    doc /* The rules of the shack time and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-043-01'> 'The shack time kept' {
        subject shackTime : WstxShackTime::ShackTime;
        doc /* While the shack runs, the shack time MUST run on the PC clock, keep its clock
             correction in step with the stations the stations' receives hear, and give every
             reader the same time at once (clockCorrectionLimits).
             The shack time (currentTimeMs) is the PC clock's time of day plus clockCorrection; at
             the shack's start clockCorrection is startCorrectionMs and the shack time is
             synchronized. It is the same for every reader, at whichever port; every read after a
             change of clockCorrection gives the new one. It is given at once, also while it is
             not synchronized, with its condition (timeCondition, the state of its life); what a
             reader must not do on a time that is not synchronized is that reader's rule. It gives
             the ShackUI its condition and its clock correction, to be shown, each receive the
             PC's monotonic time, and each slice twin the PC clock's time of day and the PC's
             monotonic time (sliceTwinTimePort).
             Each read of a reader and each clock correction request makes one reading of the PC
             clock: its monotonic time, and its time of day read within bracketMaxMs around it
             (pcReadingLimits). This one pair (timeOfDayMs, monotonicMs) serves every value the
             shack time gives from it, the span of the request and the noticing of a step. A
             reading that cannot be done within bracketMaxMs fails; its pair is then its
             monotonic time with the time of day of the last reading that did not fail, carried
             on by the monotonic time, and without such a reading the time of day it read.
             The shack time takes the requests of all stations as they come. A request that is
             not coarse ('CL-043-02') moves clockCorrection toward the stations heard: its
             differenceMs is subtracted as far as the sizes of these moves, whatever their
             direction, add up to at most maxSlewPerSpanMs within one span, all stations
             together. A span runs from a whole multiple of the request's period length, counted
             on the PC clock from the Unix epoch, to the next, and a request lies in the span of
             its time on its own period length. Neither a coarse request nor the take-up of a
             step counts in the total. It is kept for the last span in which clockCorrection
             moved toward the stations heard; a request in any other span, also an earlier one
             after a step back or one on another period length, starts with the whole budget.
             A coarse request ('CL-043-04') is taken only while evidenceGiven is false; one that
             is not taken changes nothing. Of one taken the whole differenceMs is subtracted. The
             shack time is then coarse until a request that is not coarse is taken: within
             txBoundMs either way it is synchronized, beyond it unsynchronized.
             A step of the PC clock is a move of more than maxStepMs against the monotonic time
             since the latest of the shack's start, the latest request taken and the latest step
             noticed. Each of the three stands for the last reading that had not failed by then,
             or, where there was none, for the first after it that does not fail. The shack time
             notices the step at the first request or read after it whose reading does not fail;
             until then it moves with the PC clock and its condition stays as it was. Before it
             answers, it takes the step up: it subtracts the step from a nonzero
             clockCorrection, so that the shack time is continuous, sets a clockCorrection then
             beyond maxStepRestartMs either way to 0, leaves one of 0 at 0, and gives
             pcClockStepped to every receive; the answer holds the new clockCorrection and
             condition. A request that notices a step is dropped, coarse or not: the step is
             taken up, and the request is not taken and changes nothing.
             Apart from coarse, the shack time is unsynchronized while the latest request taken
             counts (latestRequestCounts: no older than requestMaxAgeS on the monotonic time, no
             step noticed since) and its difference is beyond txBoundMs either way, and
             synchronized otherwise.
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
        enum def EstimateKind {
            enum noEvidence { doc /* No request that is not coarse is taken. */ }
            enum evidenceWithinBound {
                doc /* A request that is not coarse, its differenceMs not 0 and within
                       txBoundMs. */
            }
            enum evidenceBeyondBound {
                doc /* A request that is not coarse, its differenceMs beyond txBoundMs. */
            }
        }
        enum def PerSpan {
            enum oneRequest { doc /* The request is the only one in its span. */ }
            enum twoMoves {
                doc /* A second request in the same span of FT8, in its other half and in the
                       opposite direction, the sizes of the two together beyond
                       maxSlewPerSpanMs. */
            }
            enum moveThenTakeUp {
                doc /* A move, a step taken up, then a second move in the same span, the two
                       moves together beyond maxSlewPerSpanMs; its run: stepAfterEstimate
                       atNonzero. */
            }
            enum anotherSpan {
                doc /* Two requests with the period length of FT4, in one span of FT8 but two of
                       FT4, together beyond maxSlewPerSpanMs. */
            }
        }
        enum def RequestingStations {
            enum oneStation { doc /* Every request comes from one station. */ }
            enum twoInOneSpan {
                doc /* The two requests in one span come from two stations; its run: perSpan
                       twoMoves. */
            }
        }
        enum def AfterEstimate {
            enum noneBelowMaxAge {
                doc /* No further request, read before requestMaxAgeS have passed. */
            }
            enum noneBeyondMaxAge {
                doc /* No further request, read after requestMaxAgeS have passed; its run: estimate
                       evidenceBeyondBound. */
            }
            enum nextStillOff {
                doc /* A request in the next span, its differenceMs still beyond txBoundMs; its
                       run: estimate evidenceBeyondBound. */
            }
            enum nextAgreeing {
                doc /* A request in the next span, its differenceMs within txBoundMs; its run:
                       estimate evidenceBeyondBound. */
            }
        }
        enum def StepAfterEstimate {
            enum noStep { doc /* The PC clock does not step. */ }
            enum atZero {
                doc /* A step while clockCorrection is 0; its run: estimate noEvidence. */
            }
            enum atNonzero {
                doc /* A step that a nonzero clockCorrection takes up within maxStepRestartMs; its
                       run: estimate evidenceBeyondBound. */
            }
            enum beyondRestart {
                doc /* A step that leaves a nonzero clockCorrection beyond maxStepRestartMs. */
            }
        }
        enum def TakeUp {
            enum atRead { doc /* A read is the first to come after the step. */ }
            enum atRequest {
                doc /* A request in another span, its differenceMs beyond txBoundMs, is the first
                       to come after the step; its run: estimate evidenceBeyondBound,
                       stepAfterEstimate atNonzero. */
            }
        }
        enum def CoarseRequest {
            enum noCoarse { doc /* No coarse request. */ }
            enum onlyCoarse {
                doc /* Two coarse requests, each beyond maxSlewPerSpanMs; its run: estimate
                       noEvidence. */
            }
            enum coarseThenAgreeing {
                doc /* A coarse request before the estimate; its run: estimate
                       evidenceWithinBound. */
            }
            enum coarseThenOff {
                doc /* A coarse request before the estimate; its run: estimate
                       evidenceBeyondBound. */
            }
        }
        enum def PCReading {
            enum withinBracket { doc /* Every reading is done within bracketMaxMs. */ }
            enum failedAfterGood {
                doc /* A reading fails after one that did not, its time of day more than maxStepMs
                       off. */
            }
            enum failedWithoutGood {
                doc /* Every reading since the shack's start fails. */
            }
        }
        in estimate : EstimateKind default EstimateKind::evidenceWithinBound {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest; }
        in perSpan : PerSpan default PerSpan::oneRequest {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest;
            ref :> shackTime.pcTimePort.timeOfDayMs; }
        in requestingStations : RequestingStations default RequestingStations::oneStation {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest; }
        in afterEstimate : AfterEstimate default AfterEstimate::noneBelowMaxAge {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest;
            ref :> shackTime.pcTimePort.monotonicMs; }
        in stepAfterEstimate : StepAfterEstimate default StepAfterEstimate::noStep {
            ref :> shackTime.pcTimePort.timeOfDayMs; ref :> shackTime.pcTimePort.monotonicMs; }
        in takeUp : TakeUp default TakeUp::atRead {
            ref :> shackTime.receiveShackTimePort.currentTimeMs;
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest; }
        in coarseRequest : CoarseRequest default CoarseRequest::noCoarse {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest;
            ref :> shackTime.evidenceGiven; }
        in pcReading : PCReading default PCReading::withinBracket {
            ref :> shackTime.sliceTwinTimePort.timeOfDayMs;
            ref :> shackTime.currentTimeMs;
            ref :> shackTime.pcReadingLimits.bracketMaxMs; }
        assert constraint severalRequestsNeedEvidence {
            perSpan == PerSpan::oneRequest or estimate != EstimateKind::noEvidence
        }
        assert constraint takeUpBetweenMovesNeedsCorrection {
            perSpan != PerSpan::moveThenTakeUp
                or stepAfterEstimate == StepAfterEstimate::atNonzero
                or stepAfterEstimate == StepAfterEstimate::beyondRestart
        }
        assert constraint twoStationsNeedOneSpan {
            requestingStations != RequestingStations::twoInOneSpan
                or perSpan == PerSpan::twoMoves or perSpan == PerSpan::moveThenTakeUp
        }
        assert constraint stillOffNeedsOff {
            afterEstimate != AfterEstimate::nextStillOff
                or estimate == EstimateKind::evidenceBeyondBound
        }
        assert constraint nextAgreeingNeedsEvidence {
            afterEstimate != AfterEstimate::nextAgreeing or estimate != EstimateKind::noEvidence
        }
        assert constraint correctionNeedsRequest {
            estimate != EstimateKind::noEvidence or coarseRequest != CoarseRequest::noCoarse
                or stepAfterEstimate == StepAfterEstimate::noStep
                or stepAfterEstimate == StepAfterEstimate::atZero
        }
        assert constraint requestTakesUpStep {
            takeUp != TakeUp::atRequest or stepAfterEstimate != StepAfterEstimate::noStep
        }
        assert constraint onlyCoarseNeedsNoEvidence {
            coarseRequest != CoarseRequest::onlyCoarse or estimate == EstimateKind::noEvidence
        }
        assert constraint thenAgreeingNeedsWithinBound {
            coarseRequest != CoarseRequest::coarseThenAgreeing
                or estimate == EstimateKind::evidenceWithinBound
        }
        assert constraint thenOffNeedsBeyondBound {
            coarseRequest != CoarseRequest::coarseThenOff
                or estimate == EstimateKind::evidenceBeyondBound
        }
        assert constraint stepNeedsGoodReading {
            pcReading != PCReading::failedWithoutGood
                or stepAfterEstimate == StepAfterEstimate::noStep
        }
        objective { verify 'CL-043-01'; }
    }

    verification <'TC-043-005'> 'The time of day and the monotonic time of the real PC clock' {
        subject shackTime : WstxShackTime::ShackTime;
        @CaseLevel { level = 3; }
        objective { verify 'CL-043-01'; }
    }
}
