package WsjtRustShackTimeRequirements {
    doc /* The rules of the shack time. */
    private import WstxMarks::*;

    requirement <'CL-043-01'> 'The shack time kept' {
        subject shackTime : WsjtRustShackTime::ShackTime;
        doc /* The shack time MUST give receive, transmit and the other readers one corrected
             UTC time even when unsynchronized. It starts synchronized with zero correction
             and follows changes of the PC clock without setting it or changing the correction
             or condition. Slice twins receive the uncorrected time.
             Each OwnStation's latest BandTiming counts, initially noEvidence. An OwnStation
             without a decode cannot change the correction while another has stationDecoded. The shack
             time takes any other ClockCorrectionRequest in full immediately and clears old
             rhythmOff evidence without changing the condition.
             The condition follows the BandTiming transitions of life, including loss of the
             last decode while another band still reports rhythmOff. Receive, transmit and the
             ShackUI see a correction on their next read even if the condition remains
             unsynchronized. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-043-008'> 'A corrected period boundary shared by receive and transmit' {
        subject shackTime : WsjtRustShackTime::ShackTime;
        objective { verify 'CL-043-01'; }
    }

    verification <'TC-043-009'> 'A decode takes precedence over the rhythm of another band' {
        subject shackTime : WsjtRustShackTime::ShackTime;
        objective { verify 'CL-043-01'; }
    }
}
