package WstxTimeSource {
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import WstxModelNotes::FollowsSource;

    item def TimeRequest :> Read {
        doc /* One SNTP client request, with every field as the source defines it. */
        @FollowsSource { reference = "RFC 4330, SNTP version 4"; }
    }
    item def TimeAnswer :> Answer {
        doc /* The server's answer to one TimeRequest, with every field as the source
             defines it. */
        @FollowsSource { reference = "RFC 4330, SNTP version 4"; }
        ref item request : TimeRequest { doc /* The request it answers. */ }
    }
    port def TimeSourcePort {
        doc /* Written from the clock's side; a time server uses the conjugate.
             A TimeAnswer is matched to its request by its Originate Timestamp, which
             repeats the request's Transmit Timestamp.
             A time server lies outside OwnStation: a TimeRequest may get no TimeAnswer, or
             invalid or late ones, and the clock takes at most one valid TimeAnswer to it
             (WstxStationClock::'CL-009-05'). */
        out item request : TimeRequest;
        in item answer : TimeAnswer;
    }
    interface def TimeSource {
        doc /* The clock asks a time server over UDP port 123. */
        end clock : TimeSourcePort;
        end server : ~TimeSourcePort;
    }
}
