package WstxPCClock {
    doc /* The clock of the PC the shack runs on. */
    private import ScalarValues::Integer;
    private import WstxCarriers::OperatingSystem;

    part def PCClock {
        port pcTimePort : PCTimePort;
    }

    port def PCTimePort {
        doc /* Written from the PC clock's side: its time of day and its monotonic time go out. The
               shack time uses the conjugate. */
        out attribute timeOfDayMs : Integer {
            doc /* The PC clock's time of day, in ms since 1970-01-01 UTC, without leap seconds. */
        }
        out attribute monotonicMs : Integer {
            doc /* The PC's monotonic time, in ms, which no step of the PC clock moves. The PC clock
                   gives it; the shack time passes it on to receive and to each slice twin. */
        }
    }

    connection def PCTimeLink :> OperatingSystem {
        doc /* The PC clock's time of day and its monotonic time, given to the shack time only,
               carried by the OperatingSystem. */
        end pcClock : PCTimePort :>> farSide;
        end reader : ~PCTimePort :>> shackSide;
    }
}
