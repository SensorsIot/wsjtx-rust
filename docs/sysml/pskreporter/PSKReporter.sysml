package WsjtRustPSKReporter {
    doc /* PSK Reporter. */
    private import WsjtRustBandPicture::PSKSpotsPort;
    private import WsjtRustBandPicture::ReceptionReportPort;

    part def PSKReporter {
        port pskSpotsPort : PSKSpotsPort;
        port receptionReportPort : ~ReceptionReportPort;
    }
}
