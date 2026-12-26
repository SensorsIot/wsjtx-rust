package WsjtRustCarriers {
    doc /* The carriers of the shack's connections to the outside, each a connection definition
           with an end on the shack's side and one on the far side. A connection's own
           definition specializes its carrier and redefines its two ends; what is the
           connection's own (the protocol on top, its retry, its port) stands on that
           definition. Where a connection may be carried one way or another, it specializes
           the abstract carrier, and each connection is one of its kinds. A connection inside
           the shack has no carrier: the shack is one program.
           The shack runs on one PC, the shack's PC. Its serial ports, sound devices, network and
           installed programs are reached only through these carriers. The operator's device
           runs only the BrowserPage, behind the operator link; an agent reaches the shack by
           MCP, behind the agent link. */
    private import ScalarValues::Integer;
    private import ScalarValues::String;
    private import WstxMarks::*;

    abstract connection def RadioControlCarrier {
        doc /* What carries the control link to the radio (cat): CAT for a radio through CAT, the
               FlexRadioAPI for a FlexRadio. */
        end port shackSide;
        end port farSide;
    }

    connection def CAT :> RadioControlCarrier {
        doc /* The radio's CAT, reached through Hamlib over a serial port of the shack's PC only;
               only a FlexRadio is reached over the network (FlexRadioAPI). */
        @DiffersFromSource {
            what = "WSJT-X reaches a rig through Hamlib also over the network (rigctld, FLRig); "
                + "a radio through CAT is reached over a serial port only ('CL-044-22').";
        }
    }

    connection def FlexRadioAPI :> RadioControlCarrier {
        doc /* A FlexRadio's own network API: one client session of commands and status over TCP
               on the shack's PC's network, which also sets up the DAX streams of its slices. */
    }

    abstract connection def AudioCarrier {
        doc /* What carries the audio of a slice or of the transmitter between the radio and the
               shack: a SoundDevice for a radio through CAT, DAX for a FlexRadio. */
        end port shackSide;
        end port farSide;
    }

    connection def SoundDevice :> AudioCarrier {
        doc /* A sound device of the shack's PC: an input AudioEndpoint gives the audio of a radio's
               slice, an output AudioEndpoint takes the audio of its transmitter, each opened by its
               id, in shared mode. Its samples are float32, pcm16, pcm24 or pcm32, each
               little-endian and filling its container. */
        @FollowsSource {
            reference = "Windows Core Audio: MMDevice API and WASAPI, shared mode, event driven, "
                + "Windows 10 and Windows 11";
        }
    }

    connection def DAX :> AudioCarrier {
        doc /* A FlexRadio's DAX: the audio of a slice as a stream of UDP packets to the shack's
               PC, which the FlexRadioAPI sets up on a DAX channel of the slice. */
    }

    connection def UDP {
        doc /* Datagrams over UDP on IPv4 or IPv6 on the shack's PC's network, to a unicast or a
               multicast address; each goes once, and none is answered by the carrier. */
        end port shackSide;
        end port farSide;
    }

    connection def HTTP {
        doc /* HTTP over TCP on the shack's PC's network, with TLS where the address is https: the
               requests of a client and the answers of a server, and a WebSocket opened on such a
               connection. */
        end port shackSide;
        end port farSide;
    }

    connection def MCP {
        doc /* The Model Context Protocol over HTTP on the shack's PC's network, at its endpoint on
               the operator link's listener: an agent's requests and the shack's answers, each one
               JSON-RPC 2.0 message in the protocol's Streamable HTTP. */
        @FollowsSource {
            reference = "Model Context Protocol 2026-07-28, 2025-11-25 and 2025-06-18: base "
                + "protocol, versioning, Streamable HTTP transport; JSON-RPC 2.0";
        }
        end port shackSide;
        end port farSide;
    }

    connection def TQSL {
        doc /* ARRL's program TQSL on the shack's PC, run in batch mode: it signs the QSOs of an
               ADIF file for a station location with a callsign certificate, writes them to a
               signed file or, where asked, uploads them to LoTW over HTTPS, and says by its exit
               code how it went. Its messages come in the language of the PC and in no encoding one
               can rely on, so nothing is read from them. */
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
            doc /* The exit code of TQSL's last run, which says how the run ended; absent before
                   TQSL has ended. What each code means for the records says 'CL-010-33'. */
        }
        attribute signedFile : String[0..1] {
            doc /* The content of the signed file of TQSL's last run; absent when it wrote none.
                   The file is compressed with gzip, whatever its extension; the gzip can have more
                   than one member, and all of them together are the content. Inside stand fields as
                   ADIF writes them, <NAME:length>value or <NAME:length:type>value, the length
                   counting the bytes of the value, which can hold line breaks. A record ends with
                   <eor>, and there is no header.
                   Each QSO signed has a record of Rec_Type tCONTACT. A record of another Rec_Type
                   is no QSO; tSTATION too has a CALL, the operator's own. In a tCONTACT record
                   stand CALL, in capitals; BAND, ADIF's name in capitals; QSO_DATE, YYYY-MM-DD;
                   QSO_TIME, HH:MM:SSZ, whose seconds can be 00 whatever the QSO's were, by a
                   preference of TQSL; and MODE, which can be LoTW's own name. A QSO can be in it
                   more than once, from TQSL 2.8.2 on where it was signed before. */
        }
    }

    connection def OperatingSystem {
        doc /* The operating system of the shack's PC: the shack reads the PC clock's time of day
               and the PC's active AudioEndpoints through it. */
        end port shackSide;
        end port farSide;
    }

    connection def MQTT {
        doc /* MQTT over TLS on the shack's PC's network: a session with a broker, whose topics give
               the messages a client subscribes to. */
        end port shackSide;
        end port farSide;
    }
}
