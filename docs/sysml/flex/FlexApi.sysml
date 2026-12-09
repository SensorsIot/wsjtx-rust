package WstxFlexApi {
    private import WstxTerms::Status;
    private import WstxTerms::Answer;
    private import WstxTerms::Request;
    private import WstxTerms::Directive;
    private import ScalarValues::*;
    private import WstxModelNotes::FollowsSource;

    doc /* The network API of a FlexRadio: the radio's announcements, its control connection
         and its receive stream. A radio on a SoundDevice and a CAT link is not reached
         over it. Only what the station chooses is stated here; every layout, port and code
         is the source's. */

    attribute def ProtocolVersion {
        doc /* The version of the source the station speaks. */
        attribute admitted : String = "1.4.0.0";
    }

    item def Announcement :> Status {
        doc /* What a radio says about itself on the local network (the source's discovery
             packet).
             It reads the serial, the model, the firmware version, the address, the port
             and availableClients, and no other field.
             An announcement without a serial is not used. */
        attribute availableClients : Integer[0..1] {
            doc /* How many more clients the radio takes. Absent when the radio does not
                 say. A radio that does not say counts as one that takes a client. */ }
    }

    item def RadioGreeting :> Status {
        doc /* What the radio states when the control connection opens. */
        attribute version : String {
            doc /* The version of the source the radio speaks. */ }
        attribute handle : Integer {
            doc /* The handle the radio gives this client for this connection. The radio
                 names the client a slice or a stream belongs to by it. */ }
    }
    enum def FlexCommandWord {
        doc /* The commands of the source the station sends, each by the source's text.
             info: "info".
             subClientAll: "sub client all".
             clientStartPersistenceOff: "client start_persistence off".
             clientGui: "client gui", with a client identity.
             subSliceAll: "sub slice all".
             subDaxAll: "sub dax all".
             clientUdpport: "client udpport", with a UDP port of the PC.
             sliceCreate: "slice create", with rxant and mode.
             sliceSet: "slice set", with the number of a slice and dax or mode.
             streamCreate: "stream create type=dax_rx", with dax_channel.
             sliceTune: "slice tune", with the number of a slice and a frequency in MHz
             to the hertz.
             sliceRemove: "slice remove", with the number of a slice. */
        enum info;
        enum subClientAll;
        enum clientStartPersistenceOff;
        enum clientGui;
        enum subSliceAll;
        enum subDaxAll;
        enum clientUdpport;
        enum sliceCreate;
        enum sliceSet;
        enum streamCreate;
        enum sliceTune;
        enum sliceRemove;
    }
    item def CommandLine :> Request {
        doc /* One command to the radio: with FlexCommandWord::info it changes nothing, with
             every other word it changes something on the radio. */
        attribute command : FlexCommandWord;
    }
    item def CommandLineAnswer :> Answer {
        doc /* The radio's answer to one CommandLine, matched by the number the source
             puts on both. */
        attribute code : Integer {
            doc /* 0 when the radio has done what was asked; every other code is a
                 refusal. */ }
        attribute 'message' : String {
            doc /* The text the source puts after the code. Of an info CommandLineAnswer the
                 station reads chassis_serial, model and software_ver; of a sliceCreate
                 CommandLineAnswer the slice's number; of a streamCreate CommandLineAnswer
                 the stream's identity; of every other CommandLineAnswer the code only. */ }
    }
    attribute def CapacityCodes {
        doc /* The codes of a CommandLineAnswer that mean capacitySlices. */
        attribute codes : Integer[3] = (1342177281, 1342177283, 1342177309) {
            doc /* The CommandLineAnswer codes 50000001, 50000003 and 5000001D, as the
                 source writes them in hexadecimal, for no receiver, licence or
                 resource. */ }
    }
    attribute def ControlLines {
        doc /* The lines of the control connection. A line is UTF-8 text without a control
             character; a longer one or another one is protocolError, a line of a form the
             source does not give is passed over. */
        attribute lineMaxBytes : Integer = 4096 {
            doc /* The longest line of the radio the station reads, its LF counted; a CR
                 right before the LF is dropped. */ }
    }
    item def StatusLine :> Status {
        doc /* What the radio reports about one of its objects, unasked and after a
             subscription.
             Of a client the station reads its handle, its client identity and that it
             has disconnected.
             Of a slice it reads in_use, client_handle, RF_frequency, mode, rxant, dax
             and index_letter, and that it was removed.
             Of a stream it reads type, dax_channel and client_handle, and that it was
             removed.
             Every other object, field and line of the radio is passed over. */
    }

    item def Registration :> Directive {
        doc /* A datagram from the UDP port the stream goes to, naming the client's handle
             (the source's "client udp_register"). It opens the way back for the stream
             on a path that carries no announcement. */
    }
    item def StreamPacket {
        doc /* One packet of the radio's DAX receive stream. The station takes one format:
             two channels of 32-bit float at 24 kHz. A packet of the stream in another
             format is not used. */
        attribute streamId : Integer {
            doc /* The identity the radio gave the stream. */ }
        attribute count : Integer {
            doc /* The packet's number in its stream, from 0 to 15 and round again. */ }
    }

    port def FlexAPIPort {
        doc /* Written from the station's side; the radio uses the conjugate. */
        @FollowsSource {
            reference = "SmartSDR TCP/IP API (FlexRadio) at ProtocolVersion::admitted, with "
                + "FlexLib 4.3.16 as its reference implementation; discovery and stream "
                + "packets in the form of ANSI/VITA 49.0";
        }
        in item announcement : Announcement;
        in item greeting : RadioGreeting;
        out item command : CommandLine;
        in item answer : CommandLineAnswer;
        in item status : StatusLine;
        out item registration : Registration;
        in item stream : StreamPacket;
    }
    interface def FlexAPI {
        doc /* The Flex adapter and a FlexRadio's native API. */
        end flexAdapter : FlexAPIPort;
        end radio : ~FlexAPIPort;
    }
}
