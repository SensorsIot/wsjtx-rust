package WsjtRustPCClock {
    doc /* The clock of the PC the shack runs on. */
    private import ScalarValues::Integer;
    private import WsjtRustCarriers::OperatingSystem;

    part def PCClock {
        port pcTimePort : PCTimePort;
    }

    port def PCTimePort {
        doc /* Written from the PC clock's side: its time of day goes out. The shack time uses the
               conjugate. */
        out attribute timeOfDayMs : Integer {
            doc /* The PC clock's time of day, in ms since 1970-01-01 UTC, without leap seconds. */
        }
    }

    connection def PCTimeLink :> OperatingSystem {
        doc /* The PC clock's time of day, given to the shack time by the OperatingSystem. */
        end pcClock : PCTimePort :>> farSide;
        end reader : ~PCTimePort :>> shackSide;
    }
}
