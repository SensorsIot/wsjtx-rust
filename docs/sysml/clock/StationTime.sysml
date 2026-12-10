package WstxStationTime {
    private import WstxTerms::OperatorAlert;
    private import WstxTerms::Directive;
    private import WstxTerms::Context;
    private import WstxTerms::Callsign;
    private import WstxTerms::Status;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import ScalarValues::*;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxReceiveControl::ReceiveReadiness;

    enum def StationTimeCondition {
        doc /* Whether StationTime agrees with the stations heard. */
        enum synchronized;
        enum unsynchronized;
        enum coarse {
            doc /* StationTime was set coarsely from the rhythm of the band
                 (WstxStationClock::'CL-043-04'), and no estimate from the stations heard has
                 been evidence since. */ }
    }
    enum def PCClockCondition {
        doc /* Whether the PCClock agrees with the time server. */
        enum synchronized;
        enum unsynchronized;
        enum unknown {
            doc /* No reading of a time server counts, or the PCClock has stepped since the
                 reading. */ }
    }
    item def ClockReadiness :> Status {
        doc /* Whether the clock is ready: StationTime agrees with the stations heard. */
        attribute condition : StationTimeCondition;
        attribute ready : Boolean = condition == StationTimeCondition::synchronized;
    }

    item def ReadTime :> Read {
        doc /* Ask the clock for StationTime. It changes nothing: it is only the moment at
             which the clock notices a step of the PCClock that came before it
             (WstxStationClock::ClockCorrectionLifecycle::pcClockStepped). */
    }
    attribute def ClockCorrection {
        doc /* is: The difference between StationTime and the PCClock, in milliseconds, that
             the clock holds and adds to the PCClock (WstxStationClock::'CL-043-01'). It
             follows from the DTs of many DecodedMessages, and, set coarsely, from the rhythm
             of the band (WstxStationClock::'CL-043-04').
             limits: A DT and the ClockCorrection are never added twice.
             source: ours */
    }
    item def StationTime :> Answer {
        doc /* is: The time OwnStation works by - the PCClock plus the ClockCorrection. Periods
             start by it. As an answer to a ReadTime it is StationTime at the moment of the
             read, with its condition.
             limits: It is continuous from one observation to the next: a step of the PCClock
             that the clock takes up at its next observation (WstxStationClock::'CL-043-01')
             counts as continuous.
             source: ours */
        ref item request : ReadTime { doc /* The request it answers. */ }
        attribute utcMs : Integer {
            doc /* StationTime (WstxStationClock::'CL-043-01'), in milliseconds since
                 1970-01-01T00:00:00 UTC (Unix time, no leap seconds). */ }
        attribute timeCondition : StationTimeCondition {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute clockCorrectionMs : Integer { doc /* As ClockQuality::clockCorrectionMs. */ }
    }
    port def StationTimePort {
        doc /* Written from the clock's side; a function that keeps time uses the
             conjugate. Every ReadTime gets exactly one StationTime, which carries the
             request it answers. A ReadTime is answered before the reader takes any other
             event. */
        in item read : ReadTime;
        out item time : StationTime;
        out item readiness : ClockReadiness;
    }
    interface def StationTimeLink {
        doc /* A function that keeps time reads StationTime from the clock and is given its
             readiness. */
        end clock : StationTimePort;
        end consumer : ~StationTimePort;
    }

    item def StationHeard :> Directive {
        doc /* One DecodedMessage whose message names its OtherStation. */
        attribute callsign : Callsign { doc /* The callsign of the transmitting OtherStation. */ }
        attribute dtMs : Integer {
            doc /* The DT of the DecodedMessage against the PCClock, without the
                 ClockCorrection. */ }
        attribute snrDb : Integer {
            doc /* The SNR of the DecodedMessage (WstxModeProcessing::ProcessingResult::snrDb). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def PeriodDecoded :> Directive {
        doc /* Rx control has finished the decoding of a period (WstxLiveReceive::'CL-007-13'). */
        attribute periodMs : Integer {
            doc /* The period length of the OperatingMode that was decoded. */ }
    }
    item def BandAudio :> Directive {
        doc /* The audio of the band in one period as Rx control cut it: its signals, also those
             it could not decode, in which the clock looks for the rhythm of the periods
             (WstxStationClock::'CL-043-04'). */
        attribute periodStartUTCMs : Integer { doc /* The start of the period on StationTime. */ }
        attribute clockCorrectionMs : Integer {
            doc /* The ClockCorrection Rx control used for the first sample of the period. */ }
        attribute periodMs : Integer { doc /* The period length of its OperatingMode. */ }
        attribute samples : Real[0..180000] {
            doc /* The period's samples from place 0 at 12 kHz, each at its place, a place
                 without a sample 0 (WstxLiveReceive::'CL-007-01'). */ }
    }
    port def StationsHeardPort {
        doc /* Written from Rx control's side; the clock uses the conjugate. */
        out item readiness : ReceiveReadiness {
            doc /* Whether Rx control is ready. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item heard : StationHeard;
        out item bandAudio : BandAudio;
        out item done : PeriodDecoded;
    }
    interface def StationsHeard {
        doc /* Rx control gives the clock the stations it hears, from which the clock
             estimates how far StationTime is off, and the end and the audio of each period
             it decodes, in which the clock looks for the rhythm of the band. */
        end rxControl : StationsHeardPort;
        end clock : ~StationsHeardPort;
    }

    enum def ClockWarning :> OperatorAlert {
        doc /* is: What the operator is told when StationTime cannot be trusted. */
        enum pcClockOff { doc /* The PCClock is off against the time server. */ }
        enum ntpUnreachable {
            doc /* No time server gives a reading that counts; NTP is the protocol the time
                 servers speak. */ }
        enum stationsOff {
            doc /* The ClockCorrection is large although the PCClock agrees with the time
                 server. */ }
    }
    enum def WindowsTimeCondition {
        doc /* The condition of the Windows time service, as read without administrator
             rights. */
        @FollowsSource {
            reference = "Win32 API (winsvc.h) of Windows 10 and later, service control manager: "
                + "QueryServiceStatus (SERVICE_STATUS::dwCurrentState) and QueryServiceConfigW "
                + "(QUERY_SERVICE_CONFIGW::dwStartType), service W32Time";
        }
        enum running;
        enum stopped;
        enum disabled;
        enum unknown;
    }
    attribute def TimeServerReading {
        doc /* The latest valid answer of a time server. */
        attribute server : String;
        attribute offsetMs : Integer {
            doc /* The server's time minus the PCClock: positive when the PCClock is
                 behind. */ }
        attribute roundTripMs : Integer;
        attribute ageMs : Integer { doc /* Its age at the read. */ }
    }
    attribute def AirEstimate {
        doc /* The latest estimate from the stations heard on the air. */
        attribute medianDTMs : Integer { doc /* The median of the votes. */ }
        attribute stations : Integer {
            doc /* The distinct callsigns with an observation in the window: the votes. */ }
        attribute plus : Integer { doc /* The votes above +AirClock::sideMarginMs. */ }
        attribute minus : Integer { doc /* The votes below -AirClock::sideMarginMs. */ }
        attribute ageMs : Integer { doc /* Its age at the read. */ }
    }
    item def OwnCallsign :> Context {
        doc /* The shack's callsign, which the clock does not take as an observation. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute callsign : Callsign;
    }
    item def ReadQuality :> Read {
        doc /* Ask the clock for its quality. It changes nothing: it is only the moment at
             which the clock notices a step of the PCClock that came before it
             (WstxStationClock::ClockCorrectionLifecycle::pcClockStepped,
             WstxStationClock::TimeServerCheck::pcClockStepped). */
    }
    item def ClockQuality :> Answer {
        doc /* is: How well StationTime is known, and why, at the moment it is read. */
        ref item request : ReadQuality { doc /* The request it answers. */ }
        attribute timeCondition : StationTimeCondition {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute clockCorrectionMs : Integer {
            doc /* What the clock adds to the PCClock. */ }
        attribute warning : ClockWarning[0..1] { doc /* Absent while none applies. */ }
        attribute pcClockCondition : PCClockCondition {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute timeServer : TimeServerReading[0..1] {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute windowsTime : WindowsTimeCondition;
        attribute air : AirEstimate[0..1] {
            doc /* The latest estimate from the stations heard on the air. */ }
    }
    port def ClockStatusPort {
        doc /* Written from the clock's side; the supervisor uses the conjugate.
             Every ReadQuality gets exactly one ClockQuality, which carries the request it
             answers. OwnCallsign has no answer.
             Whether the PCClock agrees with the time server is
             ClockQuality::pcClockCondition; it is read, and it is no readiness of the
             clock. */
        in item read : ReadQuality;
        in item ownCallsign : OwnCallsign;
        out item quality : ClockQuality {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item readiness : ClockReadiness;
    }
    interface def ClockStatusLink {
        doc /* The supervisor reads the quality of the clock, is given its readiness, and
             gives it the shack's callsign. */
        end clock : ClockStatusPort;
        end station : ~ClockStatusPort;
    }
}
