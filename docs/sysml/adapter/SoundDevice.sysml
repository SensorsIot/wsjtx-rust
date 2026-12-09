package WstxSoundDevice {
    private import ScalarValues::*;
    private import WstxTerms::Directive;
    private import WstxTerms::Read;
    private import WstxTerms::Answer;
    private import WstxTerms::Failure;
    private import WstxModelNotes::FollowsSource;

    doc /* The SoundDevices of the PC, by their active input and output AudioEndpoints; among
         them the SoundDevice of a radio that gives its audio to the PC over USB as a sound
         card. A radio on its native network connection has no SoundDevice.
         Whether an AudioEndpoint can be used, the capture and the output of audio keep and
         report (WstxAudioControl::AudioStatus, WstxAudioStreams::OutputStatus). */

    enum def Encoding {
        doc /* The sample encodings the audio adapter takes from and gives to a
             SoundDevice, each little-endian and filling its container; a format whose valid
             bits are fewer than its container's is none of them. */
        enum float32 { doc /* A 32-bit floating-point number in 4 bytes. */ }
        enum pcm16 { doc /* A signed 16-bit integer in 2 bytes. */ }
        enum pcm24 { doc /* A signed 24-bit integer in 3 bytes. */ }
        enum pcm32 { doc /* A signed 32-bit integer in 4 bytes. */ }
    }

    item def AudioEndpoint {
        doc /* is: One input or one output of a SoundDevice. */
        attribute id : String { doc /* The identifier Windows gives the AudioEndpoint. */ }
        attribute name : String { doc /* The friendly name Windows gives it. */ }
        attribute container : String[0..1] {
            doc /* The device container Windows puts the AudioEndpoint's SoundDevice in: its
                 GUID in braces, in lower case ({8-4-4-4-12 hexadecimal digits}). Absent
                 when it is unknown, and for the null containers
                 {00000000-0000-0000-ffff-ffffffffffff} and
                 {00000000-0000-0000-0000-000000000000}. */ }
        attribute usbParent : String[0..1] {
            doc /* The Windows device instance id of the hub that the AudioEndpoint's USB
                 device hangs on: the nearest USB device above the AudioEndpoint whose id
                 begins with USB\ and is no interface of it (no &MI_). Absent when it is
                 unknown, when there is no such USB device, and when it hangs on no hub. A
                 root hub's id has ROOT_HUB in it (for example USB\ROOT_HUB30\...). */ }
    }
    item def AudioEndpointCapture :> Directive {
        doc /* A buffer of the stream of an input AudioEndpoint, as the port's source gives
             it; its other fields are the source's. */
        attribute rateHz : Integer { doc /* The rate of the AudioEndpoint's format. */ }
        attribute channels : Integer { doc /* The channels of the AudioEndpoint's format. */ }
        attribute encoding : Encoding[0..1] {
            doc /* The encoding of its samples; absent when the AudioEndpoint's format has
                 none of them. */ }
        attribute position : Integer {
            doc /* The AudioEndpoint's own position of the buffer's first frame. */ }
        attribute time : Integer {
            doc /* The time the AudioEndpoint gives for the buffer's first frame, on the
                 MonotonicClock, in units of 100 ns. */ }
        attribute timestampError : Boolean {
            doc /* The AudioEndpoint marks the time of the buffer as wrong. */ }
        attribute discontinuity : Boolean {
            doc /* The AudioEndpoint marks that frames may be missing before the buffer. */ }
        attribute silent : Boolean {
            doc /* The AudioEndpoint marks a buffer as silent: it gives no samples for it. */ }
    }
    item def AudioEndpointOutput :> Directive {
        doc /* The stream of an output AudioEndpoint, as the port's source takes it; its
             other fields are the source's. */
        attribute rateHz : Integer { doc /* The rate of the AudioEndpoint's format. */ }
        attribute channels : Integer { doc /* The channels of the AudioEndpoint's format. */ }
        attribute encoding : Encoding[0..1] {
            doc /* The encoding of its samples; absent when the AudioEndpoint's format has
                 none of them. */ }
    }

    item def ReadActiveAudioEndpoints :> Read {
        doc /* Ask the SoundDevices for their active AudioEndpoints. */
    }
    item def ActiveAudioEndpoints :> Answer {
        doc /* The active AudioEndpoints of the SoundDevices of the PC. */
        ref item request : ReadActiveAudioEndpoints { doc /* The reading it answers. */ }
        item audioEndpoints : AudioEndpoint[0..*];
    }
    item def ActiveAudioEndpointsUnreadable :> Failure {
        doc /* The active AudioEndpoints cannot be read. */
        ref item request : ReadActiveAudioEndpoints { doc /* The reading it answers. */ }
    }

    port def SoundDevicePort {
        doc /* Written from the station's side; the SoundDevice uses the conjugate. One
             reading is open at a time, and its answer is the next ActiveAudioEndpoints or
             ActiveAudioEndpointsUnreadable. */
        @FollowsSource {
            reference = "Windows Core Audio: MMDevice API and WASAPI, shared mode, "
                + "event driven, Windows 10 and Windows 11";
        }
        out item read : ReadActiveAudioEndpoints;
        in item active : ActiveAudioEndpoints;
        in item unreadable : ActiveAudioEndpointsUnreadable;
        in item capture : AudioEndpointCapture;
        out item playing : AudioEndpointOutput;
    }
    interface def SoundDeviceLink {
        doc /* The audio adapter and the AudioEndpoints of the SoundDevices of the PC. */
        end audioAdapter : SoundDevicePort;
        end soundDevice : ~SoundDevicePort;
    }
}
