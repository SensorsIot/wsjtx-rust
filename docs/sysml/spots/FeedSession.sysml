package WstxFeedSession {
    private import ScalarValues::*;
    private import WstxSpotsPart::PSKSpotsService;
    private import WstxHearing::PSKSpotsConfiguration;
    private import WstxHearing::FeedContext;
    private import WstxPskReporter::Greeting;
    private import WstxPskReporter::GreetingAnswer;
    private import WstxPskReporter::Subscribe;
    private import WstxPskReporter::SubscribeAnswer;
    private import WstxPskReporter::Unsubscribe;
    private import WstxPskReporter::Ping;
    private import WstxPskReporter::Farewell;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::LeftOpen;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-039-27'> 'The session with the PSK Reporter broker' {
        subject pskSpots : PSKSpotsService;
        in ref backend : WstxShack::Backend;
        doc /* While OwnStation runs, spots MUST take part in the PSK Reporter feed while the
             feed is on, as a subscriber to the PSKSpots of the shack's callsign and of the
             OtherStation of the QSO in progress, send the broker nothing else, connect again
             by itself after each end after a wait, and report the state of the feed whether
             it is on or off (FeedSession, FeedStatus).
             The feed starts at station start when it is on (PSKSpotsConfig::enabled), and with a
             PSKSpotsConfiguration that switches it on later; it ends with one that switches it
             off, and at the end of the StationRun. A PSKSpotsConfiguration switches the feed on
             when enabled is on in it and off in the one before; the first after station start
             does not, as PSKSpotsConfig::enabled is on by default.
             FeedValues::condition is off while the feed is switched off, and from station
             start until the first attempt begins or a PSKSpotsConfiguration switches the feed
             on, also while the shack has no callsign. At every other time while the feed is
             on it is connecting, connected or error: connecting at a switch-on, also while
             the shack has no callsign.
             Spots follows the last PSKSpotsConfiguration and FeedContext the supervisor gives
             (WstxStationAuthority::'CL-005-08'), at station start and with every change: an
             attempt sends its CONNECT with the callsign and the bootId of the last FeedContext
             at the moment it begins, and the subscription of the QSO's OtherStation follows
             the otherCallsign of the last FeedContext and the switches of the last
             PSKSpotsConfiguration.
             The broker is the one the station names in its own settings
             (PSKSpotsConfiguration::hosts, PSKReporterHosts::broker), for tests a simulator;
             while the station names none, or its value is blank or cannot be read, it is the
             official broker, FeedSession::brokerHost at FeedSession::brokerPort. An attempt
             reaches the broker of the last PSKSpotsConfiguration at the moment it begins; a
             change of the broker leaves a session held, or an attempt that runs, with the
             broker it began with.
             Spots reaches the broker over one TCP connection at a time, the name resolved by
             the operating system within its own limits, and secures it with TLS. It accepts a
             broker's certificate chain only when the chain is valid as TLS checks a chain, is
             for the name by which spots reaches that broker (brokerHost, or the name the
             station gives its own broker) and ends at ISRG Root X1 or X2, the roots built into
             the station, at which the official broker's chain ends. A broker the station names
             gets the same check, with no other root. With any other chain the attempt
             ends with tlsFailed, and spots sends that broker no CONNECT. It waits at most
             stepWaitSeconds for each address to take the connection, for each answer of the
             TLS handshake and for the CONNACK.
             An attempt begins when spots starts to resolve the broker's name, and runs until
             the broker answers its CONNECT or the attempt ends. An attempt begins while the
             feed is on, the shack has a callsign, no attempt runs, no session is held and the
             wait since the last end is over.
             The CONNECT gives the client identifier wstx, then the first 12 letters and
             digits of the shack's callsign in their order and as the callsign has them, every
             other character left out, then the first seven hexadecimal digits of the start's
             bootId (FeedContext::bootId), so that the stations of one shack, which share the
             callsign, send different client identifiers, of at most the 23 characters every
             broker takes (MQTT 3.1.1, 3.1.3.1); the seven say nothing else of the station.
             Two stations of one shack whose bootIds begin with the same seven digits send the
             same client identifier: the broker then ends the older session for the newer
             (MQTT 3.1.1, 3.1.4), which ends there with connectionClosed and connects again
             after its wait.
             Spots sends the CONNECT, its SUBSCRIBEs at QoS 0 and the UNSUBSCRIBEs of them,
             PINGREQs and DISCONNECT, and nothing else.
             At the acceptance of the CONNECT spots subscribes to the PSKSpots of the
             transmissions of the callsign of the session, pskr/filter/v2/+/+/<callsign>/+/#,
             only when that callsign forms a filter.
             Spots holds at most one subscription of the QSO's OtherStation: the filter of its
             callsign, pskr/filter/v2/+/+/+/<callsign>/#, while both switches are on, the last
             FeedContext names an otherCallsign and it forms a filter, and none otherwise. From
             the acceptance on, whenever the subscription spots should hold differs from the
             one it holds, it removes the one it holds (Unsubscribe) and makes the one it
             should hold (Subscribe). An otherCallsign or a switch use that changes while an
             attempt runs or spots waits is taken at the acceptance, as one given before the
             attempt.
             A callsign forms a filter only when it has 1 to maxFieldLength characters, each a
             capital letter or a digit; any other callsign gets no subscription.
             A payload from the broker is a PSKSpot only in the form PSKSpot gives; any other
             payload is dropped.
             Spots sends a PINGREQ before its own silence reaches keepAliveSeconds.
             When the feed is switched off, spots reports off at once and holds no session:
             it ends the session it holds with DISCONNECT and gives up an attempt that runs.
             When the shack's callsign changes, spots ends the session it holds with
             DISCONNECT and gives up an attempt that runs; the next attempt sends its CONNECT
             with the new callsign. After its DISCONNECT, and when it gives up an attempt,
             spots closes the connection where one is open and reads nothing more from it.
             A session ends with a FeedEndReason when the broker closes the connection
             (connectionClosed), when reading or writing fails (connectionLost), when nothing
             comes from the broker for one and a half times keepAliveSeconds
             (connectionTimeout), when a packet comes that a subscriber at QoS 0 does not
             receive or that is longer than maxPacketBytes (protocolError), and when the
             broker refuses a subscription (subscribeRefused). An attempt ends with a
             FeedEndReason as FeedEndReason names it.
             A packet from the broker is judged in this order, and the order counts: its
             length (protocolError above maxPacketBytes), then whether a subscriber at QoS 0
             receives it (protocolError), then its answer (connectionRefused for a CONNACK,
             subscribeRefused for a SUBACK). Every two neighbouring checks can both apply, and
             the first decides.
             At the end of the StationRun the connection closes without DISCONNECT.
             After every end, the next attempt waits. An end is an attempt or a session ended
             by a FeedEndReason, a session spots ended with DISCONNECT, or an attempt
             spots gave up. The first wait is firstRetrySeconds; each later wait is twice
             the one before, up to maxRetrySeconds. When the connection of that end had lasted
             stableSessionSeconds or more, from its opening to its end, the wait is
             firstRetrySeconds again. No PSKSpotsConfiguration and no FeedContext
             shortens a wait. The first attempt after station start does not wait.
             What spots cannot repair it reports to the supervisor in its FeedStatus
             (FeedValues::condition error, FeedValues::error), and the station shows it
             (WstxStartup::'CL-005-09').
             Spots gives a FeedStatus when its first PSKSpotsConfiguration has come, and in
             every state whenever FeedValues changes; one whose only change is a newer
             lastPSKSpotSeconds may wait. FeedValues::receptionReportLost is as
             WstxReceptionReports::'CL-039-28' sets it, at the moment it sets it.
             FeedValues::lastPSKSpotSeconds follows the PSKSpots spots uses
             (WstxHearingFeed::'CL-039-20', which gives a PSKSpot its use and its time): it is
             the latest time of a PSKSpot used that came in a Publish since the feed was last
             switched on and was less than HearingFeed::heardWindowSeconds old when it came,
             and absent until such a PSKSpot has come.
             FeedValues::error is the FeedEndReason of the last attempt or session that
             ended with one: present in the state error and in the state connecting that
             follows it, until a session is accepted or the feed is switched off or on. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxHearingFeed::'CL-039-20' {
            in :>> pskSpots = pskSpots; in :>> backend = backend; }
        assume WstxReceptionReports::'CL-039-28' {
            in :>> pskSpots = pskSpots; in :>> backend = backend; }
        @LeftOpen {
            what = "how long a FeedStatus whose only change is a newer lastPSKSpotSeconds may "
                + "wait: less than a minute, since the page shows that age in whole minutes";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def FeedSession {
        doc /* The connection of spots to the PSK Reporter broker. A state is reported as the
             literal of WstxHearing::FeedCondition of its name, in FeedValues::condition. A
             transition states what spots sends to the broker; the FeedStatus is given as
             CL-039-27 says, in every state. What spots reads from its connection and judges
             itself stands in its guards; the broker's packets are items on
             pskSpots.pskReporter. An event in a state that has no transition for it leaves the
             state as it is. A ReadHeardBy, a ReadOtherStationHearing and a DecodedMessage are
             taken in every state as WstxHearingFeed::'CL-039-20' and
             WstxReceptionReports::'CL-039-28' say, and change no state. */
        ref part pskSpots : PSKSpotsService;
        attribute brokerHost : String = "mqtt.pskreporter.info";
        attribute brokerPort : Integer = 1884;
        attribute keepAliveSeconds : Integer = 60 {
            doc /* The keep-alive spots names in its CONNECT. */ }
        attribute firstRetrySeconds : Integer = 5;
        attribute maxRetrySeconds : Integer = 300;
        attribute stableSessionSeconds : Integer = 60;
        attribute stepWaitSeconds : Integer = 10 {
            doc /* How long spots waits at each step of an attempt: for each address of the
                 broker to take the connection, for each answer of the TLS handshake, and for
                 the CONNACK. */ }
        attribute maxPacketBytes : Integer = 4096 {
            doc /* A longer packet from the broker ends the session. */ }
        attribute maxFieldLength : Integer = 16;
        attribute feedOn : Boolean := false {
            doc /* True while the last PSKSpotsConfiguration has enabled on; false until the
                 first has come, while pskSpots.config holds the defaults of
                 PSKSpotsConfig. */ }
        attribute callsignKnown : Boolean := false {
            doc /* True while the last FeedContext has a callsign. */ }
        attribute connectionOpen : Boolean := false {
            doc /* True from the opening of a connection until spots closes it or it ends. */ }
        attribute attemptRuns : Boolean := false {
            doc /* True from the start of an attempt, when spots starts to resolve the
                 broker's name, until the broker answers the CONNECT or the attempt ends. */ }
        attribute attemptDue : Boolean := false {
            doc /* True while feedOn and callsignKnown are true, no attempt runs, no connection is
                 open, and the wait of CL-039-27 is over (counted from the last end). */ }
        attribute secured : Boolean := false {
            doc /* True once the TLS handshake of the open connection has ended with a chain
                 spots accepts, until the CONNECT is sent. */ }
        attribute attemptEndsWithReason : Boolean := false {
            doc /* True when the attempt that runs ends with a FeedEndReason (CL-039-27,
                 FeedEndReason): resolveFailed, connectFailed, tlsFailed, connectionTimeout
                 (counted from the CONNECT), connectionClosed, connectionLost or
                 protocolError. FeedValues::error names which. It is true only while no
                 CONNACK has come. */ }
        attribute sessionEndsWithReason : Boolean := false {
            doc /* True when the session ends with connectionClosed, connectionLost,
                 connectionTimeout (counted from the last packet from the broker) or
                 protocolError. */ }
        attribute pingDue : Boolean := false {
            doc /* True when spots must send a PINGREQ so that its own silence in the
                 session does not reach keepAliveSeconds (CL-039-27), while sessionEndsWithReason
                 is false. */ }
        attribute callsignChanged : Boolean := false {
            doc /* True for a FeedContext whose callsign differs from the callsign of the one
                 before. */ }
        attribute otherStationFilterChanged : Boolean := false {
            doc /* True for an item after which the subscription of the QSO's OtherStation
                 that spots should hold (CL-039-27) differs from the one it holds. */ }
        attribute callsignFilter : Boolean := false {
            doc /* True while the callsign of the session forms a filter. */ }
        attribute otherStationWanted : Boolean := false {
            doc /* True while the subscription of the QSO's OtherStation that spots should
                 hold is a filter. */ }
        attribute otherStationHeld : Boolean := false {
            doc /* True while spots holds a subscription of the QSO's OtherStation. */ }
        attribute sessionHeld : Boolean := false {
            doc /* True in the state connected. */ }

        entry; then off;
        state off {
            doc /* The feed is switched off, or it has been on since station start and no
                 attempt has begun. No connection is open. */ }
        state on {
            doc /* Groups connecting, connected and error; it has no meaning of its own. */
            state connecting {
                doc /* An attempt runs, or spots waits for the next one after a switch-on, a
                     session it ended itself or an attempt it gave up; while the shack has no
                     callsign it waits until a FeedContext gives one. */ }
            state connected {
                doc /* The broker has accepted the CONNECT. */ }
            state error {
                doc /* The last attempt or session ended with a FeedEndReason, and spots waits
                     for the next attempt. No connection is open. */ }

            transition attempted first connecting accept when attemptDue then connecting {
                doc /* An attempt begins. */ }
            transition greeted first connecting accept when secured
                do send new Greeting() via pskSpots.pskReporter then connecting {
                doc /* The CONNECT with clientId as CL-039-27 forms it, and
                     keepAliveSeconds. */ }
            transition sessionAccepted first connecting
                accept answer : GreetingAnswer via pskSpots.pskReporter if answer.accepted
                do action {
                    if callsignFilter { send new Subscribe() via pskSpots.pskReporter; }
                    if otherStationWanted { send new Subscribe() via pskSpots.pskReporter; }
                } then connected {
                doc /* The first Subscribe of the filter of the session's callsign, the second
                     of the QSO's OtherStation's. */ }
            transition refused first connecting
                accept answer : GreetingAnswer via pskSpots.pskReporter if not answer.accepted
                then error { doc /* The error is connectionRefused. */ }
            transition attemptEnded first connecting accept when attemptEndsWithReason then error;
            transition attemptGivenUp first connecting accept ctx : FeedContext
                via pskSpots.control if callsignChanged and attemptRuns then connecting {
                doc /* The attempt is given up; the wait begins. */ }
            transition resubscribed first connected accept ctx : FeedContext via pskSpots.control
                if not callsignChanged and otherStationFilterChanged
                do action {
                    if otherStationHeld { send new Unsubscribe() via pskSpots.pskReporter; }
                    if otherStationWanted { send new Subscribe() via pskSpots.pskReporter; }
                } then connected {
                doc /* The Unsubscribe of the held filter, the Subscribe of the wanted one. */ }
            transition resubscribedUse first connected
                accept cfg : PSKSpotsConfiguration via pskSpots.control
                if cfg.config.enabled and otherStationFilterChanged
                do action {
                    if otherStationHeld { send new Unsubscribe() via pskSpots.pskReporter; }
                    if otherStationWanted { send new Subscribe() via pskSpots.pskReporter; }
                } then connected {
                doc /* The Unsubscribe of the held filter, the Subscribe of the wanted one. */ }
            transition callsignChangedConnected first connected accept ctx : FeedContext
                via pskSpots.control if callsignChanged
                do send new Farewell() via pskSpots.pskReporter then connecting {
                doc /* The QSO's OtherStation is taken at the next acceptance. */ }
            transition pinged first connected accept when pingDue
                do send new Ping() via pskSpots.pskReporter then connected;
            transition subscribeRefused first connected
                accept answer : SubscribeAnswer via pskSpots.pskReporter if not answer.granted
                then error { doc /* The error is subscribeRefused. */ }
            transition sessionEnded first connected accept when sessionEndsWithReason then error;
            transition retried first error accept when attemptDue then connecting {
                doc /* An attempt begins. */ }
        }

        transition begun first off accept when attemptDue then on.connecting {
            doc /* The first attempt after station start begins; nothing is sent to the
                 broker. */ }
        transition switchedOn first off accept cfg : PSKSpotsConfiguration via pskSpots.control
            if cfg.config.enabled and not pskSpots.config.enabled then on.connecting {
            doc /* pskSpots.config holds the PSKSpotsConfiguration before this one, and the
                 defaults of PSKSpotsConfig until the first, so that the first after station
                 start switches nothing. */ }
        transition switchedOff first on accept cfg : PSKSpotsConfiguration via pskSpots.control
            if not cfg.config.enabled
            do action {
                if sessionHeld { send new Farewell() via pskSpots.pskReporter; }
            } then off {
            doc /* A session ends with DISCONNECT; an attempt that runs is given up. */ }
    }

    verification <'TC-039-052'> 'The session with a broker' {
        subject pskSpots : PSKSpotsService;
        @CaseLevel { level = 3; }
        enum def SessionChange {
            enum none;
            enum enabledOffAndOn {
                doc /* Needs an earlier end, and the session lasting stableSessionSeconds
                     before the change. */ }
            enum useOffAndOn; enum otherStationChanged; enum callsignChanged;
            enum brokerChanged {
                doc /* Needs a change of PSKReporterHosts::broker while a session is held. */ }
            enum stationEnded {
                doc /* Needs the end of the StationRun while a session is held; its end crosses
                     no port of spots. */ }
            enum receptionReportLost {
                doc /* Needs PSKSpotsConfig::receptionReports switched on while a session is
                     held, a collector the station names whose name does not resolve until a
                     send moment of WstxReceptionReports::'CL-039-28' has passed, then one that
                     resolves and the next send moment. */ }
            enum receptionReportLostOff {
                doc /* As receptionReportLost, then PSKSpotsConfig::receptionReports switched
                     off in place of the collector that resolves. */ }
        }
        enum def SessionMoment {
            enum connected;
            enum beforeStable {
                doc /* Needs an earlier end, and the change enabledOffAndOn before the session
                     has lasted stableSessionSeconds. */ }
            enum offInAttempt {
                doc /* Needs the change enabledOffAndOn while an attempt runs. */ }
            enum callsignInAttempt {
                doc /* Needs the change callsignChanged while an attempt runs. */ }
            enum offInWait {
                doc /* Needs an earlier end, and the change enabledOffAndOn during the wait. */ }
            enum callsignInWait {
                doc /* Needs an earlier end, and the change callsignChanged during the
                     wait. */ }
            enum otherStationInAttempt {
                doc /* Needs the change otherStationChanged while an attempt runs. */ }
            enum otherStationInWait {
                doc /* Needs an earlier end, and the change otherStationChanged during the
                     wait. */ }
        }
        enum def CallsignForm {
            enum formsFilter;
            enum noOtherStationSubscription {
                doc /* Spots should hold no subscription of the QSO's OtherStation: no
                     otherCallsign, an otherCallsign that forms no filter, or
                     PSKSpotsConfig::'use' off. */ }
            enum ownNoFilter; enum noCallsign;
        }
        enum def SessionEnds {
            enum none;
            enum repeated {
                doc /* Needs ends in a row, each before its connection lasted
                     stableSessionSeconds, until the wait reaches maxRetrySeconds. */ }
        }
        enum def PSKSpotArrival {
            enum used;
            enum none { doc /* No PSKSpot used comes after the switch-on. */ }
            enum tooOld {
                doc /* Needs a PSKSpot used that is HearingFeed::heardWindowSeconds old or
                     older when it comes. */ }
            enum older {
                doc /* Needs a PSKSpot used with an older time than one used before it. */ }
        }
        in change : SessionChange default SessionChange::none {
            ref varies :> pskSpots.control.configuration;
            ref variesToo :> pskSpots.control.context; }
        in moment : SessionMoment default SessionMoment::connected {
            ref varies :> pskSpots.control.configuration;
            ref variesToo :> pskSpots.control.context; }
        in callsignForm : CallsignForm default CallsignForm::formsFilter {
            ref varies :> pskSpots.control.context;
            ref variesToo :> pskSpots.control.configuration; }
        in ownBroker : Boolean default false {
            doc /* true: the station names a broker of its own. Needs a broker of the test under
                 a name that resolves to it, with a certificate for that name whose chain ends
                 at ISRG Root X1 or X2. */
            ref varies :> pskSpots.control.configuration.hosts.broker; }
        in ends : SessionEnds default SessionEnds::none {
            ref varies :> pskSpots.pskReporter; }
        in pskSpot : PSKSpotArrival default PSKSpotArrival::used {
            ref varies :> pskSpots.pskReporter.publish; }
        objective { verify 'CL-039-27'; }
    }
}
