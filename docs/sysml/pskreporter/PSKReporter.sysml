package WstxPSKReporter {
    doc /* PSK Reporter. */
    private import WstxBandPicture::PSKSpotsPort;
    private import WstxBandPicture::ReceptionReportPort;

    part def PSKReporter {
        port pskSpotsPort : PSKSpotsPort;
        port receptionReportPort : ~ReceptionReportPort;
    }
}
