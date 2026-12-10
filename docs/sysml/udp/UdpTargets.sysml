package WstxUdpTargets {
    private import ScalarValues::*;
    private import WstxTerms::Directive;
    private import WstxModelNotes::FollowsSource;

    doc /* The external interface between udp and the logging programs at the UDPTargets the
         operator names: the datagrams of the WSJT-X UDP protocol. The layouts, the type numbers
         and the encodings are the source's. */

    enum def OutboundMessage {
        doc /* The messages a UDPTarget can select, by the names of the configuration. */
        enum heartbeat;
        enum status;
        enum decode;
        enum clear;
        enum qsoLogged;
        enum close;
        enum loggedADIF;
    }
    item def Datagram :> Directive {
        doc /* One message of the source, sent to one UDPTarget. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: Network/NetworkMessage.hpp and "
                + "Network/MessageClient.cpp";
        }
        attribute kind : OutboundMessage {
            doc /* The message: Heartbeat, Status, Decode, Clear, QSO Logged, Close or Logged
                 ADIF. */ }
        attribute schema : Integer {
            doc /* Its header schema: the UDPTarget's (WstxUdpSender::'CL-040-01'). */ }
        attribute id : String {
            doc /* The station's instance name (WstxUdpSender::InstanceName). */ }
    }
    item def UDPTargetDatagram :> Directive {
        doc /* A datagram that arrives at the socket of a UDPTarget's link, from any
             address. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: Network/NetworkMessage.hpp and "
                + "Network/MessageClient.cpp";
        }
        attribute schema : Integer[0..1] {
            doc /* Its header schema, where udp can read it as the source's Reader reads a
                 datagram: the source's magic number and a schema from 0 to
                 WstxUdpSender::ProtocolValues::schemaMax; absent for a datagram udp cannot
                 read. */ }
    }
    port def UDPPort {
        doc /* Written from udp's side; a logging program uses the conjugate. Nothing a
             logging program sends answers a datagram. */
        out item datagram : Datagram;
        in item received : UDPTargetDatagram;
    }
    interface def UDP {
        doc /* Udp and the logging programs at the UDPTargets the operator configures. */
        end udp : UDPPort;
        end loggingPrograms : ~UDPPort;
    }
}
