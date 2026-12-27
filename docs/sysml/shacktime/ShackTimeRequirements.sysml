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
}
