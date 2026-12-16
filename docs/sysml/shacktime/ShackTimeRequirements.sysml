package WstxShackTimeRequirements {
    doc /* The rules of the shack time and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-043-01'> 'The shack time kept' {
        subject shackTime : WstxShackTime::ShackTime;
        doc /* While the shack runs, the shack time MUST give every reader the same time at once,
             the PC clock's time of day plus the clock correction, take each clock correction the
             stations' receives ask for, and tell whether it is synchronized.
             The shack time (currentTimeMs) is at each read the PC clock's time of day at that
             moment plus clockCorrection. At the shack's start clockCorrection is 0 and the shack
             time is synchronized. It is the same for every reader, at whichever port; every read
             after a change of clockCorrection gives the new one. It is given at once, also while it
             is not synchronized, with its condition (timeCondition, the state of its life); what a
             reader must not do on a time that is not synchronized is that reader's rule. It gives
             the ShackUI its condition and its clock correction, to be shown, and each slice twin
             the PC clock's time of day (sliceTwinTimePort).
             Only a ClockCorrectionRequest changes clockCorrection. The shack time takes each at
             once and whole, from any station: the clock correction asked for takes the place of
             the one in force.
             Only a BandTiming changes the condition, from any station: one that does not fit makes
             the shack time unsynchronized, one that fits makes it synchronized. No request, no
             time that passes and no silence on the band changes it.
             A move of the PC clock moves the shack time with it and changes neither
             clockCorrection nor the condition: the shack time does not judge the PC clock, and
             never sets it. */
        @DiffersFromSource {
            what = "WSJT-X works on the PC clock alone; the shack time adds a clock correction "
                + "found from the stations heard and from the rhythm of the band ('CL-043-01', "
                + "'CL-043-04').";
        }
        @NotStated {
            what = "when the timing of one station's band fits and that of another's is off, which "
                + "BandTiming counts, and whether the coarse request of the station whose band is "
                + "off is taken; meanwhile each BandTiming counts and each request is taken as it "
                + "comes, the last one deciding";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-043-002'> 'The clock correction and the condition of the shack time' {
        subject shackTime : WstxShackTime::ShackTime;
        @CaseLevel { level = 1; }
        enum def RequestsTaken {
            enum oneRequest { doc /* One station asks once. */ }
            enum noRequest { doc /* The clock correction stays 0. */ }
            enum sameValueTwice {
                doc /* Two stations ask for the same clock correction, one after the other: it is
                       that value. */
            }
            enum anotherValueNext {
                doc /* Two stations ask for different clock corrections, one after the other: it is
                       the value of the second. */
            }
        }
        enum def CorrectionSign { enum positive; enum negative; }
        enum def TimingTold {
            enum nothingTold { doc /* No BandTiming comes: synchronized. */ }
            enum fitsAtStart { doc /* A BandTiming that fits: synchronized as before. */ }
            enum off {
                doc /* A BandTiming that does not fit, before the requests: unsynchronized, also
                       after them. */
            }
            enum offTwice { doc /* Two that do not fit: unsynchronized. */ }
            enum offThenFits { doc /* One that does not fit, then one that fits: synchronized. */ }
            enum offThenSilence {
                doc /* One that does not fit, then none while an hour passes: unsynchronized. */
            }
        }
        enum def PCClockMove {
            enum noMove;
            enum movedAhead {
                doc /* The PC clock is moved ahead by an hour after the requests and the BandTiming:
                       the shack time moves with it, the clock correction and the condition stay. */
            }
            enum movedBack {
                doc /* As movedAhead, back by an hour; its run: timingTold off. */
            }
        }
        in requestsTaken : RequestsTaken default RequestsTaken::oneRequest {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest; }
        in correctionSign : CorrectionSign default CorrectionSign::positive {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest.clockCorrection; }
        in timingTold : TimingTold default TimingTold::nothingTold {
            ref :> shackTime.receiveShackTimePort.bandTiming; }
        in pcClockMove : PCClockMove default PCClockMove::noMove {
            ref :> shackTime.pcTimePort.timeOfDayMs; }
        assert constraint signNeedsARequest {
            correctionSign == CorrectionSign::negative
                implies requestsTaken != RequestsTaken::noRequest
        }
        objective { verify 'CL-043-01'; }
    }

    verification <'TC-043-005'> 'The time of day of the real PC clock' {
        subject shackTime : WstxShackTime::ShackTime;
        @CaseLevel { level = 3; }
        objective { verify 'CL-043-01'; }
    }
}
