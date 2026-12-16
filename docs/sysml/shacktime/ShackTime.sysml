package WstxShackTime {
    doc /* The shack time. */
    private import ScalarValues::Integer;
    private import ScalarValues::Boolean;
    private import WstxMarks::ImplementedIn;
    private import WstxPCClock::PCTimePort;

    part def ShackTime {
        @ImplementedIn {
            module = "crates/shacktime/src/lib.rs; crates/shacktime/src/limits.rs; "
                + "crates/shacktime/src/operating_system.rs; crates/shacktime/src/part.rs; "
                + "crates/shacktime/src/pc_clock.rs; crates/shacktime/src/port.rs; "
                + "crates/shacktime/src/seams.rs; crates/shacktime/src/slew.rs";
        }
        port pcTimePort : ~PCTimePort;
        port shackTimePort : ShackTimePort;
        port receiveShackTimePort : ReceiveShackTimePort;
        port sliceTwinTimePort : SliceTwinTimePort;
        port timeConditionPort : TimeConditionPort;
        port txBeginPort : TxBeginPort;

        attribute currentTimeMs : Integer;
        attribute timeOfDayMs : Integer {
            doc /* The PC clock's time of day, as the shack time reads it. */
        }
        attribute clockCorrection : Integer {
            doc /* What the shack time adds to the PC clock's time of day, in ms, positive or
                   negative. */
        }
        attribute timeCondition : ShackTimeCondition;
        attribute rhythmOffStands : Boolean {
            doc /* The BandTiming kept of at least one station is rhythmOff and that of none is
                   stationDecoded ('CL-043-01'), the one just taken counted. */
        }
        bind shackTimePort.currentTimeMs = currentTimeMs;
        bind receiveShackTimePort.currentTimeMs = currentTimeMs;
        bind receiveShackTimePort.clockCorrection = clockCorrection;
        bind sliceTwinTimePort.timeOfDayMs = timeOfDayMs;
        bind timeConditionPort.timeCondition = timeCondition;
        bind timeConditionPort.clockCorrection = clockCorrection;
        bind timeConditionPort.currentTimeMs = currentTimeMs;
        bind txBeginPort.currentTimeMs = currentTimeMs;
        bind txBeginPort.timeCondition = timeCondition;
        bind txBeginPort.clockCorrection = clockCorrection;

        exhibit state life {
            doc /* The condition of the shack time. A BandTiming without a transition leaves the
                   state as it is. */
            entry; then synchronized;
            state synchronized;
            state unsynchronized;

            transition foundOff first synchronized
                accept timing : BandTiming via receiveShackTimePort if rhythmOffStands
                then unsynchronized;
            transition foundDecoded first unsynchronized
                accept timing : BandTiming via receiveShackTimePort
                if timing.evidence == TimingEvidence::stationDecoded
                then synchronized;
        }
    }

    port def ShackTimePort {
        doc /* Written from the shack time's side: the current time goes out. Its readers use the
               conjugate. */
        out attribute currentTimeMs : Integer {
            doc /* The shack time now, in ms of UTC: the PC clock's time of day plus the clock
                   correction. The shack time owns it. */
        }
    }

    port def ReceiveShackTimePort {
        doc /* Written from the shack time's side: the shack time and its clock correction go out;
               a clock correction request and what receive has found of the band's timing come in,
               those of each station over its own end of the connection. Receive uses the
               conjugate. */
        out attribute currentTimeMs : Integer;
        out attribute clockCorrection : Integer;
        in item clockCorrectionRequest : ClockCorrectionRequest {
            doc /* A request of receive for a clock correction. */
        }
        in item bandTiming : BandTiming {
            doc /* What receive has found of the timing of its station's band. */
        }
    }

    port def SliceTwinTimePort {
        doc /* Written from the shack time's side: the PC clock's time of day goes out. Each slice
               twin uses the conjugate. */
        out attribute timeOfDayMs : Integer;
    }

    port def TimeConditionPort {
        doc /* Written from the shack time's side: the shack time, its condition and its clock
               correction go out. The ShackUI uses the conjugate. */
        out attribute currentTimeMs : Integer;
        out attribute timeCondition : ShackTimeCondition;
        out attribute clockCorrection : Integer;
    }

    port def TxBeginPort {
        doc /* Written from the shack time's side: the current time, its condition and the clock
               correction go out. Transmit uses the conjugate. */
        out attribute currentTimeMs : Integer;
        out attribute timeCondition : ShackTimeCondition;
        out attribute clockCorrection : Integer;
    }

    item def ClockCorrectionRequest {
        doc /* Receive's request to the shack time for another clock correction, found from the
               stations heard ('CL-043-02') or from the rhythm of the band ('CL-043-04'). */
        attribute clockCorrection : Integer {
            doc /* The clock correction asked for itself, in ms, no difference from the one in
                   force. */
        }
    }

    item def BandTiming {
        doc /* What receive has found of the timing of the transmissions on its station's band
               ('CL-043-04'). */
        attribute evidence : TimingEvidence;
    }

    enum def TimingEvidence {
        enum stationDecoded {
            doc /* A station is decoded ('CL-007-13'): the shack time is right for the band. */
        }
        enum rhythmOff {
            doc /* No station is decoded, and the rhythm of the band is off the shack time by more
                   than the decoder takes. */
        }
        enum noEvidence { doc /* Neither of the two. */ }
    }

    enum def ShackTimeCondition {
        enum synchronized;
        enum unsynchronized;
    }
}
