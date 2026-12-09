package WstxHearing {
    private import WstxTerms::Callsign;
    private import WstxTerms::Grid;
    private import WstxTerms::ADIFBand;
    private import WstxTerms::Context;
    private import WstxTerms::Config;
    private import WstxTerms::Status;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import ScalarValues::*;
    private import WstxModeProcessing::OperatingMode;

    doc /* What spots tells ranking, AutoOperation and the supervisor: which OtherStations hear
         OwnStation (HeardByAnswer), and what the OtherStation of the QSO in progress hears
         (OtherStationHearingAnswer). */

    enum def HearingCondition {
        doc /* Whether the OtherStation of the QSO in progress hears OwnStation: heard, no and
             unknown as WstxHearingFeed::'CL-039-20' says. */
        enum heard;
        enum no;
        enum unknown;
    }

    attribute def OtherStationHearing {
        doc /* What the feed says about the OtherStation of the QSO in progress. */
        attribute callsign : Callsign {
            doc /* The callsign of the QSO's OtherStation (FeedContext::otherCallsign). */ }
        attribute condition : HearingCondition;
        attribute pskSpotSeconds : Integer[0..1] {
            doc /* The time of the newest PSKSpot that counts of the shack's callsign at the
                 QSO's OtherStation (WstxHearingFeed::'CL-039-20'), in seconds of UTC since 1970.
                 Present in HearingCondition::heard. */ }
        attribute snrDb : Integer[0..1] {
            doc /* The signal-to-noise ratio the QSO's OtherStation gave in that PSKSpot.
                 Absent when the newest PSKSpot names none, and outside
                 HearingCondition::heard. */ }
        attribute sendsPSKSpots : Boolean {
            doc /* The QSO's OtherStation sends PSKSpots: a PSKSpot it received, from any
                 station, counts. */ }
    }

    item def ReadHeardBy :> Read {
        doc /* Ask spots which OtherStations hear OwnStation. */
    }
    item def HeardByAnswer :> Answer {
        doc /* Which OtherStations hear OwnStation: for ranking, which of the OtherStations it
             orders have heard it. */
        ref item request : ReadHeardBy { doc /* The request it answers. */ }
        attribute inUse : Boolean {
            doc /* Both switches of the feed are on. While false, heardBy is empty and means
                 unknown. */ }
        attribute heardBy : Callsign[0..*] {
            doc /* The callsigns of the OtherStations at which a PSKSpot of the shack's
                 callsign counts; each callsign once. */ }
    }
    item def ReadOtherStationHearing :> Read {
        doc /* Ask spots what the OtherStation of the QSO in progress hears. */
    }
    item def OtherStationHearingAnswer :> Answer {
        doc /* What the OtherStation of the QSO in progress hears: whether it hears
             OwnStation and how strong, and whether it sends PSKSpots. */
        ref item request : ReadOtherStationHearing { doc /* The request it answers. */ }
        attribute inUse : Boolean {
            doc /* Both switches of the feed are on. While false, otherStationHearing is
                 absent. */ }
        attribute otherStationHearing : OtherStationHearing[0..1] {
            doc /* Absent while inUse is false or FeedContext names no otherCallsign. */ }
    }

    port def HeardByPort {
        doc /* Written from the side of spots; ranking uses the conjugate. Every ReadHeardBy
             gets exactly one HeardByAnswer, which carries the request it answers. A
             ReadHeardBy is answered before the reader takes any other event. Spots'
             readiness on this port is HeardByAnswer::inUse. */
        in item read : ReadHeardBy;
        out item answer : HeardByAnswer;
    }
    interface def HeardByLink {
        doc /* Which OtherStations hear OwnStation, from spots to ranking. */
        end pskSpots : HeardByPort;
        end ranking : ~HeardByPort;
    }
    port def OtherStationHearingPort {
        doc /* Written from the side of spots; AutoOperation and the supervisor use the conjugate.
             Every ReadOtherStationHearing gets exactly one OtherStationHearingAnswer, on the
             connection that asked, which carries the request it answers. A ReadOtherStationHearing
             is answered before the reader takes any other event. Spots' readiness on this port is
             OtherStationHearingAnswer::inUse. */
        in item read : ReadOtherStationHearing;
        out item answer : OtherStationHearingAnswer;
    }
    interface def OtherStationHearingLink {
        doc /* What the OtherStation of the QSO in progress hears, from spots to
             AutoOperation and to the supervisor. */
        end pskSpots : OtherStationHearingPort;
        end reader : ~OtherStationHearingPort;
    }

    enum def FeedEndReason {
        doc /* Why an attempt or a session ended.
             resolveFailed: the broker's name was not resolved.
             connectFailed: no address of the broker took the connection within
             FeedSession::stepWaitSeconds.
             tlsFailed: the TLS handshake failed: no TLS, a certificate chain that
             WstxFeedSession::'CL-039-27' does not accept, an answer of the handshake not
             within stepWaitSeconds, or the connection closed or failing during the
             handshake.
             connectionRefused: the broker answered the CONNECT with a refusal.
             connectionTimeout: the broker did not answer the CONNECT within
             stepWaitSeconds, or sent nothing for one and a half times
             FeedSession::keepAliveSeconds.
             connectionLost: reading or writing failed after the TLS handshake.
             connectionClosed: the broker closed the connection after the TLS handshake.
             protocolError: a packet a subscriber at QoS 0 does not receive (before the
             CONNACK any other packet, after it a second CONNACK), or one longer than
             FeedSession::maxPacketBytes.
             subscribeRefused: the broker refused a subscription. */
        enum resolveFailed;
        enum connectFailed;
        enum tlsFailed;
        enum connectionRefused;
        enum connectionTimeout;
        enum connectionLost;
        enum connectionClosed;
        enum protocolError;
        enum subscribeRefused;
    }
    enum def FeedCondition {
        doc /* The state of the connection to the broker, one literal for each state of
             WstxFeedSession::FeedSession. */
        enum off;
        enum connecting;
        enum connected;
        enum error;
    }
    attribute def PSKSpotsConfig :> Config {
        doc /* The operator's switches of PSK Reporter: the two of the feed and the one of the
             ReceptionReports. */
        attribute enabled : Boolean = true {
            doc /* The station reads the feed. Off: spots holds no session with the broker
                 and knows no PSKSpot. */ }
        attribute 'use' : Boolean = true {
            doc /* Ranking, AutoOperation and the supervisor are told what the feed says
                 (HeardByAnswer, OtherStationHearingAnswer). It counts only while enabled
                 is on. Off: the two answers tell nothing. */ }
        attribute receptionReports : Boolean = false {
            doc /* OwnStation sends the OtherStations it decodes to PSK Reporter in
                 ReceptionReports (WstxReceptionReports::'CL-039-28'). Off until the operator
                 switches it on, as in WSJT-X. */ }
    }
    attribute def PSKReporterHosts :> Config {
        doc /* A broker and a collector of PSK Reporter that a station names for itself, for
             tests. Each is a host name, an IPv4 address or an IPv6 address in square
             brackets, then ":" and a port from 1 to 65535. Which one is reached while a
             value is absent, blank or cannot be read, WstxFeedSession::'CL-039-27' and
             WstxReceptionReports::'CL-039-28' say. */
        attribute broker : String[0..1] {
            doc /* The broker of the feed (WstxFeedSession::'CL-039-27'). */ }
        attribute collector : String[0..1] {
            doc /* The collector of the ReceptionReports (WstxReceptionReports::'CL-039-28'). */ }
    }
    attribute def FeedValues {
        doc /* The switches and the state of the feed. */
        attribute enabled : Boolean { doc /* PSKSpotsConfig::enabled. */ }
        attribute 'use' : Boolean { doc /* PSKSpotsConfig::'use'. */ }
        attribute receptionReports : Boolean { doc /* PSKSpotsConfig::receptionReports. */ }
        attribute receptionReportLost : Boolean {
            doc /* Whether a ReceptionReport was lost, as WstxReceptionReports::'CL-039-28'
                 sets it. */ }
        attribute condition : FeedCondition;
        attribute error : FeedEndReason[0..1] {
            doc /* The FeedEndReason of the last attempt or session that ended with one,
                 as WstxFeedSession::'CL-039-27' says. */ }
        attribute lastPSKSpotSeconds : Integer[0..1] {
            doc /* The time of the newest PSKSpot used, as WstxFeedSession::'CL-039-27'
                 says, in seconds of UTC since 1970. */ }
    }
    item def PSKSpotsConfiguration :> Context {
        doc /* The configuration of spots. The supervisor gives it at station start and
             with every change. */
        attribute config : PSKSpotsConfig { doc /* The shack's switches. */ }
        attribute hosts : PSKReporterHosts { doc /* The station's own broker and collector. */ }
    }
    item def FeedContext :> Context {
        doc /* What spots needs to know of the station. The supervisor gives it at station
             start and with every change of one of its values. */
        attribute callsign : Callsign[0..1] {
            doc /* The shack's callsign (WstxProfileAccess::ShackConfig::callsign). Absent while
                 the shack has none. */ }
        attribute otherCallsign : Callsign[0..1] {
            doc /* The callsign of the OtherStation of the QSO in progress
                 (WstxStationAuthority::'CL-005-08'). Absent while none is in progress. */ }
        attribute band : ADIFBand[0..1] {
            doc /* The station's band (WstxOperatingSelection::'CL-008-11'); absent while it is
                 unknown. */ }
        attribute operatingMode : OperatingMode { doc /* The station's OperatingMode. */ }
        attribute grid : Grid[0..1] {
            doc /* The shack's grid (WstxProfileAccess::ShackConfig::grid). Absent while the
                 shack has none. */ }
        attribute dialFrequencyHz : Integer[0..1] {
            doc /* The dial radio control confirms on its ready connection: the
                 dialFrequencyHz of the frequency in WstxRadioControl::RadioStatus::facts
                 while that reading is confirmed; absent without one. */ }
        attribute radioName : String[0..1] {
            doc /* The name of the station's radio as the operator sees it
                 (WstxRadioControl::RigModel::name of the radio of its settings); absent
                 without one. */ }
        attribute bootId : String {
            doc /* The start of the StationRun (WstxStartup::'CL-005-09'), a UUID of
                 version 4 in lower case, the same for the whole StationRun. */ }
    }
    item def FeedStatus :> Status {
        doc /* The state of the feed. */
        attribute status : FeedValues;
    }
    port def PSKSpotsControlPort {
        doc /* Written from the supervisor's side; spots uses the conjugate.
             PSKSpotsConfiguration and FeedContext have no answer. Spots takes
             PSKSpotsConfiguration and FeedContext in every state, from station start; it needs
             no value to say it is ready here. FeedValues::condition is the state of the
             connection to the broker: the readiness of the outside part, which spots reports
             because that connection is its own. */
        out item configuration : PSKSpotsConfiguration;
        out item context : FeedContext;
        in item status : FeedStatus;
    }
    interface def PSKSpotsControl {
        doc /* The supervisor gives spots its configuration and the station's context; spots
             reports the state of the feed. */
        end station : PSKSpotsControlPort;
        end pskSpots : ~PSKSpotsControlPort;
    }
}
