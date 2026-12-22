package WstxLoTW {
    doc /* LoTW. */
    private import WstxShackLog::LoTWUploadPort;
    private import WstxShackLog::LoTWQueryPort;

    part def LoTW {
        port lotwUploadPort : ~LoTWUploadPort;
        port lotwQueryPort : ~LoTWQueryPort;
    }
}
