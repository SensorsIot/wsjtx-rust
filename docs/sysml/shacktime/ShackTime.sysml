package WsjtRustShackTime {
    doc /* The shack time. */
    private import ScalarValues::Integer;
    private import ScalarValues::Boolean;
    private import WstxMarks::ImplementedIn;
    private import WsjtRustPCClock::PCTimePort;

    part def ShackTime {
        @ImplementedIn {
            module = "crates/shacktime/src/lib.rs; crates/shacktime/src/operating_system.rs; "
                + "crates/shacktime/src/part.rs; crates/shacktime/src/port.rs; "
                + "crates/shacktime/src/seams.rs";
        }
        port pcTimePort : ~PCTimePort;
        port shackTimePort : ShackTimePort;
        port receiveShackTimePort : ReceiveShackTimePort;
        port sliceTwinTimePort : SliceTwinTimePort;
        port timeConditionPort : TimeConditionPort;
        port txBeginPort : TxBeginPort;

        attribute currentTimeMs : Integer;
        attribute timeOfDayMs : Integer {
            doc /* UTC milliseconds since the Unix epoch, before correction. */
        }
        attribute clockCorrection : Integer {
            doc /* Signed milliseconds added to the PC clock. */
        }
        attribute timeCondition : ShackTimeCondition;
        attribute rhythmOffStands : Boolean {
            doc /* After the latest report, at least one OwnStation has rhythmOff and none has
                   stationDecoded. */
        }
        bind shackTimePort.currentTimeMs = currentTimeMs;
        bind receiveShackTimePort.currentTimeMs = currentTimeMs;
        bind receiveShackTimePort.clockCorrection = clockCorrection;
        bind sliceTwinTimePort.timeOfDayMs = timeOfDayMs;
        bind timeConditionPort.timeCondition = timeCondition;
        bind timeConditionPort.currentTimeMs = currentTimeMs;
        bind txBeginPort.currentTimeMs = currentTimeMs;
        bind txBeginPort.timeCondition = timeCondition;

        exhibit state life {
            doc /* A report without a transition leaves the condition alone. */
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
        doc /* Shared corrected time. */
        out attribute currentTimeMs : Integer {
            doc /* PC time plus clockCorrection in milliseconds, within the range of a
                   signed 64-bit integer. */
        }
    }

    port def ReceiveShackTimePort {
        doc /* Each OwnStation reports its own evidence and reads the current time and correction
               together. */
        out attribute currentTimeMs : Integer;
        out attribute clockCorrection : Integer;
        in item clockCorrectionRequest : ClockCorrectionRequest;
        in item bandTiming : BandTiming;
    }

    port def SliceTwinTimePort {
        doc /* The slice twin dates its samples without the correction. */
        out attribute timeOfDayMs : Integer;
    }

    port def TimeConditionPort {
        doc /* The ShackUI reads the current condition with the time. */
        out attribute currentTimeMs : Integer;
        out attribute timeCondition : ShackTimeCondition;
    }

    port def TxBeginPort {
        doc /* Transmit reads both values together when deciding whether a period can begin. */
        out attribute currentTimeMs : Integer;
        out attribute timeCondition : ShackTimeCondition;
    }

    item def ClockCorrectionRequest {
        doc /* Receive supplies a correction from decoded OtherStations or band rhythm. */
        attribute clockCorrection : Integer {
            doc /* The full signed correction in milliseconds. */
        }
    }

    item def BandTiming {
        doc /* The evidence from one receive. */
        attribute evidence : TimingEvidence;
    }

    enum def TimingEvidence {
        enum stationDecoded {
            doc /* A decode supports the current timing. */
        }
        enum rhythmOff {
            doc /* Receive reports a persistent mismatch with the rhythm of the band. */
        }
        enum noEvidence { doc /* Neither form of evidence. */ }
    }

    enum def ShackTimeCondition {
        enum synchronized;
        enum unsynchronized;
    }
}
