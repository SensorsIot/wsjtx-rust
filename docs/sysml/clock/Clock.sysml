package WstxClockPart {
    private import WstxTerms::Service;
    private import WstxStationTime::StationTimePort;
    private import WstxStationTime::ClockStatusPort;
    private import WstxStationTime::StationsHeardPort;
    private import WstxTimeSource::TimeSourcePort;
    private import WstxModelBindings::ImplementedIn;

    part def ClockService :> Service {
        doc /* The station's clock. It holds StationTime, corrects it from the stations
             heard and coarsely from the rhythm of the band, checks the PCClock against a
             time server, and gives time to the functions that keep time. */
        @ImplementedIn {
            module = "server/src/clock/air.rs; server/src/clock/clock.rs; "
                + "server/src/clock/windows_time.rs; server/src/clock/clock_http.rs";
        }
        port time : StationTimePort {
            doc /* The functions that keep time: StationTime and the clock's readiness. */ }
        port status : ClockStatusPort {
            doc /* The supervisor: the quality and the readiness of the clock, and the
                 shack's callsign. */ }
        port heard : ~StationsHeardPort {
            doc /* Rx control: the stations heard, and the end and the audio of each period
                 decoded. */ }
        port timeSource : TimeSourcePort { doc /* The time servers. */ }
    }
}
