package WstxWebControl {
    private import WstxTerms::Context;
    private import WstxTerms::Status;
    private import WstxTerms::Refusal;
    private import WstxTerms::Failure;
    private import WstxTerms::Answer;
    private import WstxTerms::Command;
    private import ScalarValues::*;
    private import WstxStationCommands::StationRunEnds;

    doc /* What the supervisor gives the web function (its context, the request to take
         its listener, the end of the StationRun) and how web answers, with whether a browser
         is present. */

    port def WebControlPort {
        doc /* Written from the supervisor's side; web uses the conjugate. One Listen is open
             at a time: the supervisor gives one at each start. */
        out item context : WebContext;
        out item listen : Listen;
        out item stationRunEnds : StationRunEnds;
        in item listening : Listening;
        in item listenRefused : ListenRefused;
        in item listenFailed : ListenFailed;
        in item presence : BrowserPresence;
    }
    interface def WebControl {
        doc /* The supervisor starts web's listener; web answers and tells whether a browser
             is present. */
        end supervisor : WebControlPort;
        end web : ~WebControlPort;
    }

    attribute def ListenEndpoint {
        doc /* Where the station listens and under which origin a browser reaches it.
             The two are written into profile.json by hand; no save changes them. */
        attribute 'bind' : String = "127.0.0.1:8080" {
            doc /* The listener address: an IP address and a port from 1 to 65535. */
        }
        attribute origin : String[0..1] = null {
            doc /* The origin of the station page. Absent, or scheme, host and port with
                 the scheme http or https and without credentials, path, query,
                 fragment or a slash at the end. Its port, or the port of its scheme
                 when it names none, is the port of bind. */
        }
    }
    item def WebContext :> Context {
        doc /* web's context. The supervisor gives it at station start, before Listen. */
        attribute profileId : String;
        attribute bootId : String { doc /* The start of the StationRun. */ }
        attribute endpoint : ListenEndpoint {
            doc /* The station config's (WstxProfileAccess::StationConfig::web). */ }
        attribute displayName : String {
            doc /* The station's name (WstxProfileAccess::ProfileConfig::displayName), for
                 the manifest of the page. */ }
        attribute folder : String {
            doc /* The profile's folder (WstxProfileAccess::ProfileFolder::path), for the
                 link byte log. */ }
    }
    item def Listen :> Command {
        doc /* Take the listener of the endpoint (WstxListener::'CL-003-07'). Answered by
             Listening, ListenRefused or ListenFailed. */
    }
    item def Listening :> Answer {
        doc /* web listens. */
        ref item request : Listen { doc /* The Listen it answers. */ }
        attribute origin : String { doc /* The station's origin. */ }
    }
    enum def ListenRefusalReason {
        doc /* Why web does not listen: a rule forbids it; the start ends with the same
             outcome (WstxStartup::StartupOutcome).
             invalidRuntimeConfiguration: the TLS files or the origin are not as
             WstxListener::'CL-003-07' asks. */
        enum invalidRuntimeConfiguration;
    }
    item def ListenRefused :> Refusal {
        ref item request : Listen { doc /* The Listen it answers. */ }
        attribute reason : ListenRefusalReason;
    }
    enum def ListenFailureReason {
        doc /* Why web could not listen though it tried; the start ends with the same
             outcome (WstxStartup::StartupOutcome).
             resourceUnavailable: a TLS file cannot be read, or contains no certificate chain in
             PEM and a private key in PEM that belong together (WstxListener::'CL-003-07',
             check 4); or the listener cannot be opened for another cause than its port
             (check 5).
             endpointInUse: another process listens on the port. */
        enum resourceUnavailable;
        enum endpointInUse;
    }
    item def ListenFailed :> Failure {
        ref item request : Listen { doc /* The Listen it answers. */ }
        attribute reason : ListenFailureReason;
    }
    item def BrowserPresence :> Status {
        doc /* Whether a browser is present, by web's measure (WstxListener::'CL-003-14'). */
        attribute present : Boolean;
    }
}
