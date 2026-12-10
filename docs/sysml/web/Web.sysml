package WstxWebPart {
    private import WstxTerms::Adapter;
    private import ScalarValues::*;
    private import WstxStationLink::BrowserOperations;
    private import WstxStationLink::ProgramPort;
    private import WstxStationCommands::StationOperations;
    private import WstxWebControl::WebControlPort;
    private import WstxWebControl::WebContext;
    private import WstxMcpAgents::MCPCarriagePort;
    private import WstxDisplayData::DisplayDataPort;
    private import WstxStationTime::StationTimePort;
    private import WstxModelBindings::ImplementedIn;

    doc /* The part web and its ports. */

    part def WebAdapter :> Adapter {
        doc /* The station's listener: it serves the station's page, carries the features of
             the station boundary between the browsers and the supervisor in the form of the
             station link (WstxStationLink), carries the agents' requests to mcp, and tells
             the supervisor whether a browser is present. It decides nothing of the station's
             Status.
             Web is ready on control once it gives Listening, and on client while the station
             serves (WstxListener::Listener::serving); a browser that is answered talks to a
             ready station. It uses mcp, Rx control, the clock and the supervisor's
             StationOperations and reports nothing there.
             It keeps the last view of each kind the supervisor gave. */
        @ImplementedIn {
            module = "server/src/main.rs; server/src/web/listener.rs; "
                + "server/src/web/link_log.rs; server/src/web/content_coding.rs";
        }
        item context : WebContext {
            doc /* Its context, as the supervisor last gave it. */ }
        attribute environment : ListenEnvironment {
            doc /* The environment of the process, as web reads it at Listen. */ }
        port client : ~BrowserOperations {
            doc /* The browsers of the station: each request and socket, and their
                 answers. */ }
        port programs : ~ProgramPort {
            doc /* Any program but a browser of the station: its HTTP requests at the
                 listener, and their answers. */ }
        port supervisor : StationOperations {
            doc /* The supervisor: the browsers' commands and reads out; the answers, the
                 views and the station's readiness in. */ }
        port mcp : MCPCarriagePort {
            doc /* Mcp: each request of an agent at WstxMcpEndpoint::MCPEndpoint::path, with
                 the station's origin, out; its answer in. */ }
        port control : ~WebControlPort {
            doc /* The supervisor: the context, the listener and the end of the StationRun in;
                 whether web listens and whether a browser is present out. */ }
        port display : ~DisplayDataPort {
            doc /* The rows from Rx control. A ReceiveReadiness changes nothing in web. */ }
        port time : ~StationTimePort {
            doc /* StationTime from the clock, read for the tick and for the periods of the
                 link byte log. A ClockReadiness changes nothing in web. */ }
    }

    attribute def ListenEnvironment {
        doc /* The variables of the process's environment that web reads at Listen. */
        attribute tlsCertificate : String[0..1] {
            doc /* WSTX_TLS_CERT: the file of the TLS certificate chain, PEM. */ }
        attribute tlsKey : String[0..1] {
            doc /* WSTX_TLS_KEY: the file of its private key, PEM. */ }
    }
}
