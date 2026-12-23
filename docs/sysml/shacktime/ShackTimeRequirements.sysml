package WsjtRustShackTimeRequirements {
    doc /* The rules of the shack time and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-043-01'> 'The shack time kept' {
        subject shackTime : WsjtRustShackTime::ShackTime;
        doc /* While the shack runs, the shack time MUST give every reader the same time at once,
             the PC clock's time of day plus the clock correction, take each clock correction the
             stations' receives ask for, but for the one named below, and tell whether it is
             synchronized.
             The shack time (currentTimeMs) is at each read the PC clock's time of day at that
             moment plus clockCorrection. At the shack's start clockCorrection is 0 and the shack
             time is synchronized. It is the same for every reader, at whichever port; every read
             after a change of clockCorrection gives the new one. It is given at once, also while it
             is not synchronized, with its condition (timeCondition, the state of its life); what a
             reader must not do on a time that is not synchronized is that reader's rule. It gives
             the ShackUI its condition and its clock correction, to be shown, and each slice twin
             the PC clock's time of day (sliceTwinTimePort).
             The shack time keeps the latest BandTiming of each station; at the shack's start, and
             for a station that has told none, it is noEvidence. With each request it takes, every
             rhythmOff it keeps becomes noEvidence, and the condition stays as it is.
             Only a ClockCorrectionRequest changes clockCorrection. The shack time takes each, but
             for the one named next, at once and whole: the clock correction asked for takes the
             place of the one in force. While the BandTiming kept of the station that asks is not
             stationDecoded and that of another station is, its request is not taken and changes
             nothing.
             Only a BandTiming changes the condition. The shack time becomes unsynchronized with
             any BandTiming, also noEvidence, after which the one kept of at least one station is
             rhythmOff and that of none is stationDecoded. It becomes synchronized with a
             BandTiming stationDecoded of any station, and by nothing else: no rhythm that fits, no
             request taken, no time that passes and no silence on the band.
             A move of the PC clock moves the shack time with it and changes neither
             clockCorrection nor the condition: the shack time does not judge the PC clock, and
             never sets it. */
        @DiffersFromSource {
            what = "WSJT-X works on the PC clock alone; the shack time adds a clock correction "
                + "found from the stations heard and from the rhythm of the band ('CL-043-01', "
                + "'CL-043-04').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-043-002'> 'The clock correction and the condition of the shack time' {
        subject shackTime : WsjtRustShackTime::ShackTime;
        @CaseLevel { level = 1; }
        enum def RequestsMade {
            enum oneRequest {
                doc /* One station asks once: station B in decodedThenOtherOff and
                       decodedGivesWay, else station A; after every BandTiming of the run, but in
                       offThenRequest where that says. Its request is taken, but where timingTold
                       says that it is not. */
            }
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
            enum decodedAtStart {
                doc /* Station A tells stationDecoded: synchronized as before. */
            }
            enum bothDecoded {
                doc /* Stations A and B tell stationDecoded: synchronized. The request of A is
                       taken. */
            }
            enum off {
                doc /* Station A tells rhythmOff: unsynchronized, also after its request. */
            }
            enum offTwice { doc /* Station A tells rhythmOff twice: unsynchronized. */ }
            enum offThenNoEvidence {
                doc /* Station A tells rhythmOff, then noEvidence: still unsynchronized. */
            }
            enum offThenDecoded {
                doc /* Station A tells rhythmOff, then stationDecoded: synchronized. */
            }
            enum offThenSilence {
                doc /* Station A tells rhythmOff, then nothing comes while an hour passes:
                       unsynchronized. */
            }
            enum offThenOtherDecoded {
                doc /* Station A tells rhythmOff, then station B stationDecoded: synchronized. The
                       request of A is not taken. */
            }
            enum offThenRequest {
                doc /* Station A tells rhythmOff and makes its request; then station B tells
                       stationDecoded, then noEvidence: synchronized, also after the last. */
            }
            enum decodedThenOtherOff {
                doc /* Station A tells stationDecoded, then station B rhythmOff: synchronized. The
                       request of B is not taken. */
            }
            enum decodedGivesWay {
                doc /* As decodedThenOtherOff, then A tells noEvidence: unsynchronized. The request
                       of B is taken. */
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
        in requestsMade : RequestsMade default RequestsMade::oneRequest {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest; }
        in correctionSign : CorrectionSign default CorrectionSign::positive {
            ref :> shackTime.receiveShackTimePort.clockCorrectionRequest.clockCorrection; }
        in timingTold : TimingTold default TimingTold::nothingTold {
            ref :> shackTime.receiveShackTimePort.bandTiming; }
        in pcClockMove : PCClockMove default PCClockMove::noMove {
            ref :> shackTime.pcTimePort.timeOfDayMs; }
        assert constraint signNeedsARequest {
            correctionSign == CorrectionSign::negative
                implies requestsMade != RequestsMade::noRequest
        }
        objective { verify 'CL-043-01'; }
    }

    verification <'TC-043-005'> 'The time of day of the real PC clock' {
        subject shackTime : WsjtRustShackTime::ShackTime;
        @CaseLevel { level = 3; }
        objective { verify 'CL-043-01'; }
    }
}
