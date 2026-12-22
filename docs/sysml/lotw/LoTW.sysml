package WsjtRustLoTW {
    doc /* LoTW. */
    private import WsjtRustShackLog::LoTWUploadPort;

    part def LoTW {
        port lotwUploadPort : ~LoTWUploadPort;
    }
}
