package WstxPskReporter {
    private import WstxTerms::Callsign;
    private import WstxTerms::Grid;
    private import WstxTerms::ADIFBand;
    private import WstxTerms::Answer;
    private import WstxTerms::Command;
    private import WstxTerms::Read;
    private import WstxTerms::Directive;
    private import ScalarValues::*;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    doc /* PSK Reporter's feed of PSKSpots, which spots reads as a subscriber at a broker, and
         its collector of ReceptionReports, to which spots sends the OtherStations OwnStation
         decodes. */

    attribute def PSKSpot {
        doc /* is: That one station heard another, with time, band and strength, as the feed
                   of PSK Reporter delivers it, read from the payload of a Publish.
               limits: Of the payload spots reads the fields below; a text field has 1 to
                   FeedSession::maxFieldLength characters. A payload that does not give them
                   in this form is no PSKSpot. Its callsigns and md are taken in capital
                   letters, its band in small letters.
               source: PSK Reporter */
        @FollowsSource {
            reference = "PSK Reporter MQTT feed (mqtt.pskreporter.info), the JSON payload of "
                + "pskr/filter/v2";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute heardCallsign : Callsign { doc /* The callsign that was heard (sc). */ }
        attribute receiver : Callsign { doc /* The callsign that heard it (rc). */ }
        attribute operatingMode : OperatingMode[0..1] {
            doc /* The OperatingMode of the heard transmission, from the text field md: ft8
                 where md is FT8, ft4 where it is FT4, and absent for every other value, such
                 as JT65 or CW. */ }
        attribute band : ADIFBand[0..1] {
            doc /* The band (b), such as 20m; absent where b names no ADIFBand. */ }
        attribute sentSeconds : Integer {
            doc /* When the heard station transmitted, in seconds of UTC since 1970 (t_tx); the
                 field t where the payload names no t_tx. */ }
        attribute snrDb : Integer[0..1] {
            doc /* The signal-to-noise ratio the receiver gave (rp), a whole number
                 from -99 to 99. Absent for a payload without it or with another value;
                 the payload is a PSKSpot all the same. */ }
    }

    item def Greeting :> Command {
        doc /* CONNECT (MQTT 3.1.1, 3.1): a clean session, with no will, no "User Name" and no
             password. */
        attribute clientId : String;
        attribute keepAliveSeconds : Integer;
    }
    item def GreetingAnswer :> Answer {
        doc /* CONNACK (3.2): accepted with the return code 0; any other code refuses. */
        ref item request : Greeting { doc /* The CONNECT of the connection. */ }
        attribute accepted : Boolean;
    }
    item def Subscribe :> Command {
        doc /* SUBSCRIBE (3.8) of one topic filter at QoS 0. */
        attribute topicFilter : String;
    }
    item def SubscribeAnswer :> Answer {
        doc /* SUBACK (3.9): granted when each return code grants a QoS from 0 to 2. */
        ref item request : Subscribe { doc /* The SUBSCRIBE it answers. */ }
        attribute granted : Boolean;
    }
    item def Unsubscribe :> Command {
        doc /* UNSUBSCRIBE (3.10) of one topic filter. */
        attribute topicFilter : String;
    }
    item def UnsubscribeAnswer :> Answer {
        doc /* UNSUBACK (3.11). */
        ref item request : Unsubscribe { doc /* The UNSUBSCRIBE it answers. */ }
    }
    item def Ping :> Read {
        doc /* PINGREQ (3.12). */
    }
    item def PingAnswer :> Answer {
        doc /* PINGRESP (3.13). */
        ref item request : Ping { doc /* The PINGREQ it answers. */ }
    }
    item def Farewell :> Directive {
        doc /* DISCONNECT (3.14). */
    }
    item def Publish :> Directive {
        doc /* PUBLISH (3.3) at QoS 0: one message of the feed. Its payload is a PSKSpot when it
             has PSKSpot's form (CL-039-27). */
        attribute payload : String;
    }

    port def PSKReporterPort {
        doc /* Written from spots' side; the broker uses the conjugate. It is carried by one
             TCP connection at a time to the broker of WstxFeedSession::'CL-039-27' (the
             official one is FeedSession::brokerHost at FeedSession::brokerPort), secured by
             TLS as the source defines it; spots' choices in TLS stand in
             WstxFeedSession::'CL-039-27'. Over the connection cross the MQTT packets below.
             Each Subscribe gets one SubscribeAnswer and each Unsubscribe one
             UnsubscribeAnswer, matched by the packet identifier as MQTT 3.1.1 matches
             them; the GreetingAnswer answers the Greeting of its connection, and each
             PingAnswer the oldest Ping not yet answered. A Publish gets no answer. */
        out item greeting : Greeting;
        in item greetingAnswer : GreetingAnswer;
        out item subscribe : Subscribe;
        in item subscribeAnswer : SubscribeAnswer;
        out item unsubscribe : Unsubscribe;
        in item unsubscribeAnswer : UnsubscribeAnswer;
        out item ping : Ping;
        in item pingAnswer : PingAnswer;
        out item farewell : Farewell;
        in item publish : Publish;
    }
    attribute def SenderRecord {
        doc /* One OtherStation that OwnStation decoded, as a ReceptionReport gives it to the
             collector. */
        attribute callsign : Callsign { doc /* The station that transmitted. */ }
        attribute grid : Grid[0..1] {
            doc /* The grid its message carries; absent for a CQ without one. */ }
        attribute frequencyHz : Integer {
            doc /* The dial frequency and the DecodedMessage's measuredOffsetHz, as
                 WstxReceptionReports::'CL-039-28' forms it. */ }
        attribute snrDb : Integer { doc /* The DecodedMessage's snrDb. */ }
        attribute operatingMode : OperatingMode {
            doc /* The OperatingMode of WstxReceptionReports::'CL-039-28', written FT8 or FT4 as
                 WSJT-X writes it. */ }
        attribute flowStartSeconds : Integer {
            doc /* The start of the DecodedMessage's period, in seconds of UTC since 1970. */ }
    }
    item def ReceptionReport :> Directive {
        doc /* One UDP datagram to the collector, in the IPFIX form PSK Reporter defines: the
             receiver, which is OwnStation, and SenderRecords of the OtherStations it decoded.
             All other fields - the IPFIX message header with its export time, sequence number
             and observation domain, the templates where WstxReceptionReports::'CL-039-28' says,
             and informationSource in each SenderRecord - are as WSJT-X writes them. */
        @FollowsSource {
            reference = "PSK Reporter: the IPFIX format of reception reports "
                + "(pskreporter.info/pskdev.html); WSJT-X at BehaviorBaseline: "
                + "Network/PSKReporter.cpp and Network/PSKReporterIPFIX.cpp";
        }
        attribute receiverCallsign : Callsign { doc /* The shack's callsign. */ }
        attribute receiverGrid : Grid[0..1] {
            doc /* The shack's grid; absent while it has none, which the datagram gives as an
                 empty text, as WSJT-X does. */ }
        attribute decodingSoftware : String {
            doc /* "WSTX-Rust", a blank and the product's version as the program was built,
                 its package version. */ }
        attribute antennaInformation : String {
            doc /* Empty, as WSJT-X's while no station description names the band. */ }
        attribute rigInformation : String {
            doc /* FeedContext::radioName, and "No CAT control" without one. */ }
        attribute senders : SenderRecord[0..*] ordered {
            doc /* In the order in which they were kept; none in a ReceptionReport that
                 carries only the receiver. */ }
    }
    port def PSKReporterCollectorPort {
        doc /* Written from spots' side; the collector uses the conjugate. It is carried by
             UDP datagrams to the collector of WstxReceptionReports::'CL-039-28'. Nothing
             answers a ReceptionReport. */
        out item receptionReport : ReceptionReport;
    }
    interface def PSKReporterCollector {
        doc /* The spots function and PSK Reporter's collector of ReceptionReports. */
        end pskSpots : PSKReporterCollectorPort;
        end collector : ~PSKReporterCollectorPort;
    }
    interface def PSKReporter {
        doc /* The spots function and the PSK Reporter broker. */
        @FollowsSource {
            reference = "MQTT Version 3.1.1, OASIS Standard, 29 October 2014; TLS 1.2 "
                + "(RFC 5246) and TLS 1.3 (RFC 8446); PSK Reporter MQTT feed "
                + "(mqtt.pskreporter.info), topics pskr/filter/v2";
        }
        end pskSpots : PSKReporterPort;
        end broker : ~PSKReporterPort;
    }
}
