package WsjtRustRadio {
    doc /* A radio outside the shack, its slices and its transmitter. */
    private import WsjtRustRadioController::CatPort;
    private import WsjtRustRadioController::AudioPacketPort;
    private import WsjtRustRadioController::AudioFramePort;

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
