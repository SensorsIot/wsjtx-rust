package WstxRadio {
    doc /* A radio outside the shack, its slices and its transmitter. */
    private import WstxRadioController::CatPort;
    private import WstxRadioController::AudioPacketPort;
    private import WstxRadioController::AudioFramePort;

    part def Radio {
        port catPort : CatPort;
        part slices : Slice[1..*];
        part transmitter : Transmitter;
    }

    part def Slice {
        port audioPacketPort : AudioPacketPort;
    }

    part def Transmitter {
        port audioFramePort : ~AudioFramePort;
    }
}
