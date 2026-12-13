package WstxShackTime {
    doc /* The shack time. */
    private import ScalarValues::Integer;
    private import ScalarValues::Boolean;
    private import WstxPCClock::PCTimePort;

    part def ShackTime {
        port pcTimePort : ~PCTimePort;
        port shackTimePort : ShackTimePort;
        port receiveShackTimePort : ReceiveShackTimePort;
        port sliceTwinTimePort : SliceTwinTimePort;
        port timeConditionPort : TimeConditionPort;
        port txBeginPort : TxBeginPort;

        attribute currentTimeMs : Integer;
        attribute clockCorrection : Integer;
        attribute timeCondition : ShackTimeCondition;
        attribute evidenceGiven : Boolean;
        attribute latestRequestCounts : Boolean;
        attribute clockCorrectionLimits : ClockCorrectionLimits;
        attribute pcReadingLimits : PCReadingLimits;
        bind shackTimePort.currentTimeMs = currentTimeMs;
        bind receiveShackTimePort.currentTimeMs = currentTimeMs;
        bind receiveShackTimePort.clockCorrection = clockCorrection;
        bind receiveShackTimePort.timeCondition = timeCondition;
        bind receiveShackTimePort.monotonicMs = pcTimePort.monotonicMs;
        bind receiveShackTimePort.txBoundMs = clockCorrectionLimits.txBoundMs;
        bind sliceTwinTimePort.timeOfDayMs = pcTimePort.timeOfDayMs;
        bind sliceTwinTimePort.monotonicMs = pcTimePort.monotonicMs;
        bind timeConditionPort.timeCondition = timeCondition;
        bind timeConditionPort.clockCorrection = clockCorrection;
        bind timeConditionPort.currentTimeMs = currentTimeMs;
        bind txBeginPort.currentTimeMs = currentTimeMs;
        bind txBeginPort.timeCondition = timeCondition;
        bind txBeginPort.clockCorrection = clockCorrection;

        exhibit state life {
            entry; then synchronized;
            state synchronized;
            state unsynchronized;
            state coarse;

            transition foundOff first synchronized
                accept request : ClockCorrectionRequest via receiveShackTimePort
                if not request.coarseChange
                    and (request.differenceMs > clockCorrectionLimits.txBoundMs
                        or request.differenceMs < -clockCorrectionLimits.txBoundMs)
                then unsynchronized;
            transition foundAgreeing first unsynchronized
                accept request : ClockCorrectionRequest via receiveShackTimePort
                if not request.coarseChange
                    and request.differenceMs <= clockCorrectionLimits.txBoundMs
                    and request.differenceMs >= -clockCorrectionLimits.txBoundMs
                then synchronized;
            transition requestHaltedCounting first unsynchronized
                accept when not latestRequestCounts then synchronized;
            transition coarseCorrected first synchronized
                accept request : ClockCorrectionRequest via receiveShackTimePort
                if request.coarseChange and not evidenceGiven then coarse;
            transition confirmedAgreeing first coarse
                accept request : ClockCorrectionRequest via receiveShackTimePort
                if not request.coarseChange
                    and request.differenceMs <= clockCorrectionLimits.txBoundMs
                    and request.differenceMs >= -clockCorrectionLimits.txBoundMs
                then synchronized;
            transition confirmedOff first coarse
                accept request : ClockCorrectionRequest via receiveShackTimePort
                if not request.coarseChange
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
               monotonic time go out ('CL-043-01'). Each slice twin uses the conjugate. */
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
        attribute differenceMs : Integer;
        attribute coarseChange : Boolean;
        attribute periodMs : Integer;
    }

    item def PCClockStepped {
        doc /* A step of the PC clock: it moved by more than maxStepMs against the PC's monotonic
               time. */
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
