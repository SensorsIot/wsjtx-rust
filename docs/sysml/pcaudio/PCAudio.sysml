package WsjtRustPCAudio {
    doc /* The audio system of the PC the shack runs on. */
    private import WsjtRustSettings::PCAudioPort;

    part def PCAudio {
        port pcAudioPort : ~PCAudioPort;
    }
}
