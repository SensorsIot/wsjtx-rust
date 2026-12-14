package WstxPCAudio {
    doc /* The audio system of the PC the shack runs on. */
    private import WstxSettings::PCAudioPort;

    part def PCAudio {
        port pcAudioPort : ~PCAudioPort;
    }
}
