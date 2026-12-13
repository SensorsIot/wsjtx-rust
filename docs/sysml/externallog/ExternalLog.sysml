package WstxExternalLog {
    doc /* The external log. */
    private import WstxShackLog::ExternalLogPort;

    part def ExternalLog {
        port externalLogPort : ~ExternalLogPort;
    }
}
