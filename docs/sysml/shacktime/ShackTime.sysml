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
            doc /* The time of day in the pair of the latest reading of the PC clock
                   ('CL-043-01'). */
        }
        attribute monotonicMs : Integer {
            doc /* The monotonic time in the same pair. */
        }
        attribute clockCorrection : Integer {
            doc /* What the shack time adds to the PC clock's time of day, in ms. */
        }
        attribute timeCondition : ShackTimeCondition;
        attribute evidenceGiven : Boolean {
            doc /* Whether a request that is not coarse has been taken from any station since the
                   shack's start. */
        }
        attribute latestRequestCounts : Boolean {
            doc /* Whether the latest request taken that is not coarse still decides the condition
                   ('CL-043-01'); false before the first. */
        }
        attribute requestDropped : Boolean {
            doc /* Whether the request that comes notices a step of the PC clock and is dropped
                   ('CL-043-01'). */
        }
        attribute clockCorrectionLimits : ClockCorrectionLimits;
        attribute pcReadingLimits : PCReadingLimits;
        bind shackTimePort.currentTimeMs = currentTimeMs;
        bind receiveShackTimePort.currentTimeMs = currentTimeMs;
        bind receiveShackTimePort.clockCorrection = clockCorrection;
        bind receiveShackTimePort.timeCondition = timeCondition;
        bind receiveShackTimePort.monotonicMs = monotonicMs;
        bind receiveShackTimePort.txBoundMs = clockCorrectionLimits.txBoundMs;
        bind sliceTwinTimePort.timeOfDayMs = timeOfDayMs;
        bind sliceTwinTimePort.monotonicMs = monotonicMs;
        bind timeConditionPort.timeCondition = timeCondition;
        bind timeConditionPort.clockCorrection = clockCorrection;
        bind timeConditionPort.currentTimeMs = currentTimeMs;
        bind txBeginPort.currentTimeMs = currentTimeMs;
        bind txBeginPort.timeCondition = timeCondition;
        bind txBeginPort.clockCorrection = clockCorrection;

        exhibit state life {
            doc /* The condition of the shack time. A request or a reading without a transition
                   leaves the state as it is; what it does to clockCorrection, 'CL-043-01' says. */
            entry; then synchronized;
            state synchronized;
            state unsynchronized;
            state coarse;

            transition foundOff first synchronized
                accept request : ClockCorrectionRequest via receiveShackTimePort
                if not requestDropped and not request.coarseChange
                    and (request.differenceMs > clockCorrectionLimits.txBoundMs
                        or request.differenceMs < -clockCorrectionLimits.txBoundMs)
                then unsynchronized;
            transition foundAgreeing first unsynchronized
                accept request : ClockCorrectionRequest via receiveShackTimePort
                if not requestDropped and not request.coarseChange
                    and request.differenceMs <= clockCorrectionLimits.txBoundMs
                    and request.differenceMs >= -clockCorrectionLimits.txBoundMs
                then synchronized;
            transition requestHaltedCounting first unsynchronized
                accept when not latestRequestCounts then synchronized;
            transition coarseCorrected first synchronized
                accept request : ClockCorrectionRequest via receiveShackTimePort
                if not requestDropped and request.coarseChange and not evidenceGiven
                then coarse;
            transition confirmedAgreeing first coarse
                accept request : ClockCorrectionRequest via receiveShackTimePort
                if not requestDropped and not request.coarseChange
                    and request.differenceMs <= clockCorrectionLimits.txBoundMs
                    and request.differenceMs >= -clockCorrectionLimits.txBoundMs
                then synchronized;
            transition confirmedOff first coarse
                accept request : ClockCorrectionRequest via receiveShackTimePort
                if not requestDropped and not request.coarseChange
                    and (request.differenceMs > clockCorrectionLimits.txBoundMs
                        or request.differenceMs < -clockCorrectionLimits.txBoundMs)
                then unsynchronized;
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
        doc /* Written from the shack time's side: the shack time, the clock correction, the
               condition, the monotonic time, the bound and a step of the PC clock go out; a clock
               correction request comes in. Receive uses the conjugate. */
        out attribute currentTimeMs : Integer;
        out attribute clockCorrection : Integer;
        out attribute timeCondition : ShackTimeCondition;
        out attribute monotonicMs : Integer;
        out attribute txBoundMs : Integer {
            doc /* How far off the stations heard may be, either way, while the shack time is
                   synchronized. */
        }
        out item pcClockStepped : PCClockStepped {
            doc /* The shack time noticed a step of the PC clock. */
        }
        in item clockCorrectionRequest : ClockCorrectionRequest {
            doc /* A request of receive for a clock correction. */
        }
    }

    port def SliceTwinTimePort {
        doc /* Written from the shack time's side: the PC clock's time of day and the PC's
               monotonic time go out, the pair of one reading ('CL-043-01'). Each slice twin uses
               the conjugate. */
        out attribute timeOfDayMs : Integer;
        out attribute monotonicMs : Integer;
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
        doc /* Receive's request to the shack time to correct itself: by the difference to the
               stations heard, or coarsely to the rhythm of the band. */
        attribute differenceMs : Integer {
            doc /* How much later the period start of the stations heard, with coarseChange the
                   rhythm's, is than the shack time's, in ms; positive while the shack time is
                   ahead. */
        }
        attribute coarseChange : Boolean {
            doc /* Whether the request is coarse: to the rhythm of the band ('CL-043-04'), not to
                   the stations heard ('CL-043-02'). */
        }
        attribute periodMs : Integer {
            doc /* The period length of the asking station's OperatingMode, in ms. */
        }
    }

    item def PCClockStepped {
        doc /* A step of the PC clock, noticed and taken up ('CL-043-01'). */
    }

    enum def ShackTimeCondition {
        enum synchronized;
        enum unsynchronized;
        enum coarse;
    }

    attribute def ClockCorrectionLimits {
        doc /* The limits of the shack time's clock correction. */
        attribute startCorrectionMs : Integer = 0;
        attribute maxSlewPerSpanMs : Integer = 1000;
        attribute txBoundMs : Integer = 1000;
        attribute maxStepMs : Integer = 100;
        attribute maxStepRestartMs : Integer = 3000;
        attribute requestMaxAgeS : Integer = 60;
        assert constraint limitsOrdered {
            maxSlewPerSpanMs <= txBoundMs and txBoundMs < maxStepRestartMs
        }
    }

    attribute def PCReadingLimits {
        doc /* The limit of a reading of the PC clock. */
        attribute bracketMaxMs : Integer = 2;
    }
}
