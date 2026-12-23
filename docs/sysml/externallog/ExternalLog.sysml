package WsjtRustExternalLog {
    doc /* The external log. */
    private import WsjtRustShackLog::ExternalLogPort;

    part def ExternalLog {
        port externalLogPort : ~ExternalLogPort;
    }
}
