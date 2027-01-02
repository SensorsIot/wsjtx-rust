package WsjtRustCarriers {
    doc /* Only these carriers give the shack access to its PC's serial ports, sound devices,
           network and installed programs. The operator's device runs only the BrowserPage.
           An agent reaches the shack through MCP. */
    private import ScalarValues::Integer;
    private import ScalarValues::String;
    private import WstxMarks::*;

    abstract connection def RadioControlCarrier {
        doc /* The control link from the shack to its radio. */
        end port shackSide;
        end port farSide;
    }

    connection def CAT :> RadioControlCarrier {
        doc /* Hamlib over a serial port of the shack's PC only. */
        @DiffersFromSource {
            what = "WSJT-X reaches a rig through Hamlib also over the network (rigctld, FLRig); "
                + "a radio through CAT is reached over a serial port only ('CL-044-22').";
        }
    }

    connection def FlexRadioAPI :> RadioControlCarrier {
        doc /* One TCP session for a FlexRadio's commands, status and DAX stream setup. */
    }

    abstract connection def AudioCarrier {
        doc /* Slice or transmitter audio between the radio and the shack. */
        end port shackSide;
        end port farSide;
    }

    connection def SoundDevice :> AudioCarrier {
        doc /* A CAT radio uses shared AudioEndpoints on the shack's PC, identified by id. The
               input carries SliceAudio and the output carries transmit audio. Samples fill their
               containers in little-endian float32, pcm16, pcm24 or pcm32 format. */
        @FollowsSource {
            reference = "Windows Core Audio: MMDevice API and WASAPI, shared mode, event driven, "
                + "Windows 10 and Windows 11";
        }
    }

    connection def DAX :> AudioCarrier {
        doc /* A FlexRadio slice's UDP audio stream on a DAX channel set up through the
               FlexRadioAPI. */
    }

    connection def UDP {
        doc /* IPv4 or IPv6 datagrams to a unicast or multicast address, without acknowledgement
               or retry by the carrier. */
        end port shackSide;
        end port farSide;
    }

    connection def HTTP {
        doc /* Requests and responses over TCP, with TLS for HTTPS, including connections upgraded
               to WebSocket. */
        end port shackSide;
        end port farSide;
    }

    connection def MCP {
        doc /* Each agent request or reply carries one JSON-RPC 2.0 message over Streamable HTTP
               at the MCP endpoint on the operator link's listener. */
        @FollowsSource {
            reference = "Model Context Protocol 2026-07-28, 2025-11-25 and 2025-06-18: base "
                + "protocol, versioning, Streamable HTTP transport; JSON-RPC 2.0";
        }
        end port shackSide;
        end port farSide;
    }

    connection def TQSL {
        doc /* ARRL's TQSL runs on the shack's PC in batch mode. It signs ADIF records for a
               LoTWStationLocation with the callsign certificate and writes a signed file or
               uploads to LoTW over HTTPS. Its exit code reports the outcome independently of language or
               text encoding. */
        @FollowsSource {
            reference = "ARRL, TQSL's command line (lotw.arrl.org/lotw-help/cmdline); its exit "
                + "codes as apps/tqslapp.h of TQSL 2.8 names them; the form of its signed file as "
                + "TQSL 2.8.1 and 2.8.8 write it, in the source of 2.8.1: src/location.cpp "
                + "(tqsl_getGABBItCONTACTData), src/tqslconvert.cpp (tqsl_getConverterGABBI), "
                + "apps/tqsl.cpp (MyFrame::ConvertLogFile)";
        }
        end port shackSide;
        end port farSide;
        attribute exitCode : Integer[0..1] {
            doc /* The result of the TQSL run, absent until it ends. */
        }
        attribute signedFile : String[0..1] {
            doc /* The signed file, absent if TQSL wrote none. Only tCONTACT records identify
                   signed QSOs by CALL, BAND, QSO_DATE and QSO_TIME. Contacts can repeat, seconds
                   can be zeroed and MODE can use LoTW's name. */
        }
    }

    connection def OperatingSystem {
        doc /* Read access to the PC clock and the list of active AudioEndpoints. */
        end port shackSide;
        end port farSide;
    }

    connection def MQTT {
        doc /* A session with a broker over TLS for messages on subscribed topics. */
        end port shackSide;
        end port farSide;
    }
}
