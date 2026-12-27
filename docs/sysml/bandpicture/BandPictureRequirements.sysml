package WsjtRustBandPictureRequirements {
    doc /* The rules of the band picture and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;

    requirement <'CL-008-03'> 'DecodedMessages numbered and kept' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        doc /* The band picture MUST keep the decoded messages receive writes into it by their
             numbers, without a gap, the latest of them for its readers, and start anew with each
             new source of receive (decodedMessages, keptMessages).
             Each decoded message comes with its messageNumber, which receive gives it, 0 for
             the first of a source ('CL-007-01'). The band picture keeps the latest decoded
             messages, at most maximumKept of them; the oldest may leave earlier, and at least
             minimumKept of the latest stay.
             It gives its readers: the QSO and ranking each decoded message as it takes it and
             each PeriodDecoded as it comes, the QSO before ranking (decodedMessagePort,
             bandPicturePort), so that what the QSO takes from them stands before ranking gives
             its RankedList; ranking receive's readiness (receiveReady via bandPicturePort) and
             each NewSource; Rx Frequency each NewSource and each decoded message
             receive marks for it (forRxFrequency, 'CL-007-17'), and the shack log each decoded
             message once, with its station's letter and OperatingMode (StationDecode via
             stationReportsPort). Everything goes out in the order receive gives it: a NewSource
             before the first decoded message of its source, a PeriodDecoded after the decoded
             messages of its period that it follows.
             The band picture gives the shack log its station's status, also while the station is
             not active (stationStatus via stationReportsPort).
             At each change of the station's band it gives the shack log a DecodesCleared with its
             station's letter, also while the station is not active. Every change of the value of
             band is a change of the band, also from absent to a band and from a band to absent;
             the band taken up at the shack's start is the value it begins with and no change, and a
             change of the dial frequency on the same band is none, so it gives no DecodesCleared.
             The kept decoded messages stay at a change of the band.
             With each NewSource of receive the numbers start from 0 again, and the kept decoded
             messages are dropped. A gap of known length in the slice audio keeps the source.
             When receive halts being ready (receiveReady false), the band picture forgets the
             source and drops the kept decoded messages. */
        @LeftOpen {
            what = "when the oldest decoded messages leave before maximumKept is reached; at least "
                + "minimumKept stay";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-004'>
        'DecodedMessages across a loss of the slice audio and a band change' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        @CaseLevel { level = 1; }
        enum def SourceEvent { enum noEvent; enum newSourceGiven; enum receiveHalted; }
        enum def BandEvent {
            enum bandKept; enum bandChanged;
            enum dialOnSameBand {
                doc /* The dial frequency changes and the band stays: no DecodesCleared goes out,
                       and the kept decoded messages stay. */
            }
        }
        in sourceEvent : SourceEvent default SourceEvent::noEvent {
            ref :> bandPicture.decodingPort.newSource;
            ref :> bandPicture.rxFrequencyPort.newSource;
            ref :> bandPicture.decodingPort.receiveReady; }
        in bandEvent : BandEvent default BandEvent::bandKept {
            ref :> bandPicture.band; ref :> bandPicture.dialFrequency;
            ref :> bandPicture.stationReportsPort.decodesCleared; }
        in operatingMode : WsjtRustSettings::OperatingMode default WsjtRustSettings::OperatingMode::ft8 {
            ref :> bandPicture.operatingMode; ref :> bandPicture.stationReportsPort.stationDecode; }
        objective { verify 'CL-008-03'; }
    }

    requirement <'CL-039-20'> 'Who hears the station' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        doc /* The band picture MUST take the PSK spots of PSK Reporter over its pskSpots connection
             ('CL-039-27') while its station is active (sliceLive), keep those it uses, tell from
             those that count which other stations hear the station, whether the other station of
             its QSO hears it and whether he sends spots, and mark what PSK Reporter cannot tell
             (heardBy, sendingPSKSpots, otherStationHearing, pskSpotsInUse).
             While the station is not active no spot comes; the spots kept stay and age, and every
             value follows the same rules.
             The band picture asks PSK Reporter for the spots of the shack's callsign while
             pskSpotsRead is on, and for those received by the QSO's other station while
             pskSpotsRead and pskSpotsUsed are on and the QSO has one (spotsWanted via
             pskSpotsPort), each a setting (settingsPort); a callsign is asked for only when it
             has 1 to PSKSpotLimits::maxFieldLength characters, each a capital letter, a digit or
             "/".
             A spot is used when its heard callsign is the shack's callsign or its receiver the
             QSO's other station; any other is dropped. Its time is its sent time, or the shack
             time at its arrival where the sent time lies ahead. A spot is recent until its time
             is PSKSpotLimits::heardWindowSeconds old. The shack time is taken here in whole
             seconds, rounded down. A spot counts while it is recent, of the
             station's band and of its OperatingMode, whatever its frequency on that band, so also
             one from before a change of the dial frequency on it; without a band none counts. The
             newest spot is the one with the latest time, of two with the same time the later come.
             The band picture keeps at most PSKSpotLimits::heardMax other stations that heard the
             shack's callsign, over every band and OperatingMode; for one more when it is full
             it first gives up those with no recent spot, then, while it is still full, the one
             with the oldest time, that of its newest spot, and then keeps the new one, also when
             the new spot is the oldest.
             heardBy: the callsigns at which a counting spot of the shack's callsign was
             received, each once. heardByCount is their number while there is one or more, also
             while the feed is not connected, since those spots still count. With none it is 0
             while pskSpotsInUse is true, the feed is connected (feedCondition), the station has a
             band and the shack's callsign may be asked for; in every other case it is absent,
             which means unknown.
             otherStationHearing gives the QSO's other station heard while a counting spot of
             the shack's callsign received by him exists, with the time and the SNR of the
             newest; no while the feed is connected (feedCondition), the station has a band, his
             callsign may be asked for, no such spot counts and sendingPSKSpots holds his
             callsign; notReporting in the same case while sendingPSKSpots does not hold it;
             unknown in every other case.
             sendingPSKSpots: the callsigns at which a counting spot of any station was received,
             each once.
             When the QSO's other station changes or goes, the spots he received from other
             stations are forgotten; those of the shack's callsign stay. When the shack's
             callsign changes or pskSpotsRead goes off, every spot is forgotten. The end of the
             feed forgets none.
             While pskSpotsRead and pskSpotsUsed are not both on, pskSpotsInUse is false, heardBy
             and sendingPSKSpots are empty, and otherStationHearing is absent, which means unknown,
             never no; while both are on pskSpotsInUse is true. otherStationHearing is absent also
             while the QSO has no other station.
             Rx Frequency shows heardBy, heardByCount, otherStationHearing and feedCondition
             (rxFrequencyPort). Ranking, Auto and the manual selector are given pskSpotsInUse,
             heardBy and sendingPSKSpots; ranking reads the first two, the others all three. */
        @LeftOpen {
            what = "which of two other stations with the same oldest time is given up when the "
                + "band picture keeps heardMax of them";
        }
        @FollowsSource {
            reference = "PSK Reporter MQTT feed (mqtt.pskreporter.info), the JSON payload of "
                + "pskr/filter/v2";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-039-020'> 'Who hears the station, from PSK Reporter' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        @CaseLevel { level = 1; }
        enum def SpotSource {
            enum otherStationHearsAnother; enum ownCallsignAtOtherStation;
            enum ownCallsignElsewhere; enum unrelated;
        }
        enum def SpotTime {
            enum past;
            enum ahead {
                doc /* The sent time lies ahead of the shack time; its run: source
                       ownCallsignAtOtherStation. */
            }
            enum notNewer {
                doc /* An older spot after a newer one of the same receiver; its run: source
                       ownCallsignAtOtherStation. */
            }
        }
        enum def SNRGiven {
            enum withSNR;
            enum withoutSNR { doc /* its run: source ownCallsignAtOtherStation */ }
        }
        enum def SpotMatch {
            enum same {
                doc /* The spot has the station's OperatingMode and, where the station has a band,
                       its band. */
            }
            enum otherBand; enum otherOperatingMode; enum noOperatingMode;
            enum ft4 { doc /* As same, the station and the spot both FT4. */ }
        }
        enum def ReadMoment { enum withinWindow; enum afterWindow; }
        enum def SwitchChange {
            enum noSwitch;
            enum usedOffAndOn { doc /* While pskSpotsUsed is off heardByCount is absent. */ }
            enum readOffAndOn { doc /* While pskSpotsRead is off heardByCount is absent. */ }
        }
        enum def ContextChange {
            enum noContextChange; enum otherStationChanged; enum otherStationGone;
            enum callsignChanged;
        }
        enum def FeedChange {
            enum feedStays;
            enum feedEnds {
                doc /* The feed ends while no spot of the shack's callsign counts: heardByCount is
                       absent. */
            }
            enum feedEndsWhileHeard {
                doc /* The feed ends while a spot of the shack's callsign counts: heardByCount
                       stays; its run: source ownCallsignElsewhere. */
            }
        }
        enum def ContextGiven {
            enum full;
            enum noBand {
                doc /* The station has no band; the spot names one, and none counts: heardByCount
                       is absent. */
            }
            enum ownCallsignNotAsked {
                doc /* The shack's callsign may not be asked for, as while it is empty: no spot of
                       it can come, and heardByCount is absent. */
            }
            enum otherStationNotAsked {
                doc /* The callsign of the QSO's other station has a character that is no capital
                       letter, digit or "/", so that it may not be asked for and
                       otherStationHearing is unknown; its run: source ownCallsignElsewhere,
                       otherSends sendsNone. */
            }
        }
        enum def OtherSends {
            enum sendsSpots {
                doc /* The QSO's other station received the spot of source, whether it counts or
                       not; where source is ownCallsignElsewhere or unrelated, he received one more
                       spot, its heard callsign not the shack's, and that counts unless context is
                       noBand. */
            }
            enum sendsNone {
                doc /* The QSO's other station received no spot, so that he is notReporting where
                       he may be asked for; its run: source ownCallsignElsewhere. */
            }
        }
        enum def StationsKept {
            enum belowMax;
            enum fullOneOld {
                doc /* heardMax other stations are kept, one without a recent spot, and the spot
                       is of one more; its run: source ownCallsignElsewhere. */
            }
            enum fullAllRecent {
                doc /* heardMax other stations are kept, each with a recent spot, and the spot is
                       of one more; its run: source ownCallsignElsewhere. */
            }
        }
        in source : SpotSource default SpotSource::otherStationHearsAnother {
            ref :> bandPicture.pskSpotsPort.pskSpot; }
        in spotMatch : SpotMatch default SpotMatch::same {
            ref :> bandPicture.pskSpotsPort.pskSpot; }
        in spotTime : SpotTime default SpotTime::past { ref :> bandPicture.pskSpotsPort.pskSpot; }
        in snrGiven : SNRGiven default SNRGiven::withSNR {
            ref :> bandPicture.pskSpotsPort.pskSpot; }
        in readWhen : ReadMoment default ReadMoment::withinWindow {
            ref :> bandPicture.heardBy; ref :> bandPicture.otherStationHearing; }
        in switchChange : SwitchChange default SwitchChange::noSwitch {
            ref :> bandPicture.settingsPort.pskSpotsRead;
            ref :> bandPicture.settingsPort.pskSpotsUsed;
            ref :> bandPicture.rxFrequencyPort.heardByCount; }
        in contextChange : ContextChange default ContextChange::noContextChange {
            ref :> bandPicture.otherCallsign; ref :> bandPicture.settingsPort.callsign; }
        in feedChange : FeedChange default FeedChange::feedStays {
            ref :> bandPicture.feedCondition; ref :> bandPicture.rxFrequencyPort.heardByCount; }
        in context : ContextGiven default ContextGiven::full {
            ref :> bandPicture.band; ref :> bandPicture.otherCallsign;
            ref :> bandPicture.settingsPort.callsign; }
        in otherSends : OtherSends default OtherSends::sendsSpots {
            ref :> bandPicture.sendingPSKSpots; }
        in stationsKept : StationsKept default StationsKept::belowMax {
            ref :> bandPicture.pskSpotsPort.pskSpot; }
        assert constraint spotAtOtherStationSent {
            otherSends == OtherSends::sendsSpots
                or (source != SpotSource::otherStationHearsAnother
                    and source != SpotSource::ownCallsignAtOtherStation) }
        assert constraint otherStationAskedFor {
            context != ContextGiven::otherStationNotAsked
                or source != SpotSource::otherStationHearsAnother }
        assert constraint ownCallsignAskedFor {
            context != ContextGiven::ownCallsignNotAsked
                or (source != SpotSource::ownCallsignAtOtherStation
                    and source != SpotSource::ownCallsignElsewhere) }
        assert constraint heardWhenFeedEnds {
            feedChange != FeedChange::feedEndsWhileHeard
                or (source != SpotSource::otherStationHearsAnother
                    and source != SpotSource::unrelated and context != ContextGiven::noBand) }
        assert constraint stationsHeardShack {
            stationsKept == StationsKept::belowMax
                or (source != SpotSource::otherStationHearsAnother
                    and source != SpotSource::unrelated) }
        objective { verify 'CL-039-20'; }
    }

    requirement <'CL-039-27'> 'The session with the PSK Reporter broker' {
        subject link : WsjtRustBandPicture::PSKSpotLink;
        doc /* While the band picture's station is active (sliceLive) and pskSpotsRead is on, the
             pskSpots connection MUST hold one session with PSK Reporter's broker for that band
             picture, as a subscriber to the spots of the callsigns the band picture wants
             (spotsWanted, 'CL-039-20'), send the broker nothing else, connect again by itself
             after each end after a wait, and give the state of the feed (feedCondition via
             pskSpotsPort, FeedLife, feedSession).
             The broker is the one the settings name (pskSpotsBroker), at
             FeedSession::brokerPort where they name no port; while they name none, it is PSK
             Reporter's own, FeedSession::brokerHost at FeedSession::brokerPort. An attempt
             reaches the broker named at the moment it begins; a change of the broker leaves a
             session held, or an attempt that runs, with the broker it began with.
             The pskSpots connection reaches the broker over one TCP connection at a time, the
             name resolved by the operating system within its own limits, and secures it with
             TLS. It accepts a broker's certificate chain only when the chain is valid as TLS
             checks a chain, is for the name by which it reaches that broker, and ends at ISRG
             Root X1 or X2, the roots built into the program, at which the chain of PSK Reporter's
             broker ends; a broker the settings name gets the same check, with no other root.
             With any other chain the attempt ends and the broker gets no CONNECT.
             It waits at most stepWaitSeconds for each address to take the connection, for each
             answer of the TLS handshake and for the CONNACK; an answer of the handshake has come
             once what came from the broker gives the program something of the handshake to send, or
             ends the handshake.
             Every wait, every silence and the time a connection lasted count the time that has
             passed, which no change of the PC clock or of the shack time moves.
             An attempt begins when the broker's name starts to be resolved, and runs until the
             broker answers its CONNECT or the attempt ends. An attempt begins while the station
             is active, pskSpotsRead is on, the shack has a callsign, no attempt runs, no session
             is held and the wait since the last end is over.
             The CONNECT asks for a clean session, has no will, no user name and no password, and
             gives keepAliveSeconds as its keep-alive.
             It gives the client identifier wsjtrust, then the first 7 letters and digits of
             the shack's callsign in their order and as the callsign has them, every other
             character left out, then the shack's id (shackId), then the station's letter: at
             most the 23 characters every broker takes (MQTT 3.1.1, 3.1.3.1). So no two band
             pictures, of one shack or of two shacks of one callsign, send the same client
             identifier, and the broker ends no session of one for another (MQTT 3.1.1,
             3.1.4).
             The pskSpots connection sends the CONNECT, SUBSCRIBEs at QoS 0 and the UNSUBSCRIBEs
             of them, PINGREQs and DISCONNECT, and nothing else. It holds one subscription for
             each callsign of spotsWanted: for the shack's callsign the spots in which it is
             heard, pskr/filter/v2/+/+/<callsign>/+/#, for the QSO's other station those he
             received, pskr/filter/v2/+/+/+/<callsign>/#; <callsign> is the callsign with each
             "/" written as ".". From the acceptance of the CONNECT on, whenever the
             subscriptions it should hold differ from those it holds, it removes each it should
             not hold (UNSUBSCRIBE) and makes each it should (SUBSCRIBE); a change of spotsWanted
             while an attempt runs or the connection waits is taken at the acceptance.
             A payload from the broker is a PSKSpot only in the form PSKSpot gives, and goes to
             the band picture (pskSpot); any other is dropped. A PINGREQ goes before the
             connection's own silence reaches keepAliveSeconds.
             When pskSpotsRead goes off, when the station stops being active and when the shack's
             callsign changes, the session held ends with DISCONNECT at once and an attempt that
             runs is given up; the next attempt sends its CONNECT with the callsign the shack has
             then. After a DISCONNECT, and when an attempt is given up, the connection to the
             broker is closed where one is open and nothing more is taken from it.
             An attempt ends by itself when the broker's name does not resolve; when no address
             takes the connection, each within stepWaitSeconds; when the TLS handshake fails or an
             answer of it does not come within stepWaitSeconds; when the certificate chain is not
             accepted; when no CONNACK comes within stepWaitSeconds; and when the CONNACK refuses.
             A session ends by itself when the broker refuses a subscription and when nothing
             comes from the broker for one and a half times keepAliveSeconds.
             Either ends by itself when the broker closes the connection; when reading or writing
             fails; when a packet comes that a subscriber at QoS 0 does not receive at that point,
             before the CONNACK any other packet; and when a packet comes that is longer than
             maxPacketBytes.
             After every end the next attempt waits. An end is an attempt or a session ended by
             itself, a session ended with DISCONNECT, or an attempt given up. The first
             wait is firstRetrySeconds; each later wait is twice the one before, up to
             maxRetrySeconds. When the connection of that end had lasted stableSessionSeconds or
             more, from its opening to its end, the wait is firstRetrySeconds again. The first
             attempt after the station becomes active does not wait, which leaves the doubling of
             the waits as it is; nothing else shortens a wait, a switch of pskSpotsRead off and on
             neither. */
        @CoderChoice { what = "when an answer of the TLS handshake has come"; }
        @CoderChoice { what = "the doubling of the waits when the station becomes active"; }
        @ImplementedIn {
            module = "crates/bandpicture/src/psk_spot_link.rs"
                + "; crates/bandpicture/src/broker_connection.rs; crates/bandpicture/src/mqtt.rs"
                + "; crates/bandpicture/src/operating_system.rs; crates/bandpicture/src/port.rs"
                + "; crates/bandpicture/src/limits.rs; crates/bandpicture/src/seams.rs";
        }
        @FollowsSource {
            reference = "MQTT 3.1.1 (OASIS); PSK Reporter MQTT feed "
                + "(mqtt.pskreporter.info), its topics pskr/filter/v2 and its page, by which a / "
                + "in a callsign is written as . in the topic; ISRG Root X1 and X2";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    state def FeedLife {
        doc /* The life of the pskSpots connection of one band picture ('CL-039-27').
             feedCondition is the literal of FeedCondition of the name of its state. What happens
             in a state that has no transition for it leaves the state as it is. Of several that
             come at one moment the feed not wanted goes first, then the change of the callsign,
             then the end by itself, then the acceptance of the CONNECT; the last two do nothing
             once one before them has ended the attempt or the session. */
        ref link : WsjtRustBandPicture::PSKSpotLink;
        ref part bandPicture : WsjtRustBandPicture::BandPicture;
        attribute feedWanted : Boolean = bandPicture.settingsPort.pskSpotsRead
            and bandPicture.sliceLive {
            doc /* pskSpotsRead is on and the station is active. */
        }
        attribute attemptBegins : Boolean {
            doc /* An attempt begins ('CL-039-27'). */
        }
        attribute connectAccepted : Boolean {
            doc /* The broker's CONNACK accepts the CONNECT of the attempt that runs. */
        }
        attribute endedByItself : Boolean {
            doc /* The attempt that runs, or the session held, ends by itself ('CL-039-27'). */
        }
        attribute callsignChanged : Boolean {
            doc /* The shack's callsign changes. */
        }

        entry; then off;
        state off;
        state connecting {
            doc /* An attempt runs, or the first one after the feed was turned on or after a change
                   of the shack's callsign is awaited, also while the shack has no callsign. */
        }
        state connected {
            doc /* A session is held. */
        }
        state error {
            doc /* After an attempt or a session that ended by itself, until the next attempt
                   begins, also when the shack's callsign goes or changes meanwhile. */
        }

        transition feedTurnedOn first off accept when feedWanted then connecting;
        transition sessionAccepted first connecting accept when connectAccepted then connected;
        transition attemptFailed first connecting accept when endedByItself then error;
        transition sessionLost first connected accept when endedByItself then error;
        transition triedAgain first error accept when attemptBegins then connecting;
        transition callsignReplaced first connected accept when callsignChanged then connecting;
        transition offWhileConnecting first connecting accept when not feedWanted then off;
        transition offWhileConnected first connected accept when not feedWanted then off;
        transition offWhileError first error accept when not feedWanted then off;
    }

    verification <'TC-039-052'> 'The session with a broker' {
        subject link : WsjtRustBandPicture::PSKSpotLink;
        in ref bandPicture : WsjtRustBandPicture::BandPicture;
        @CaseLevel { level = 3; }
        enum def SessionChange {
            enum noChange; enum readOffAndOn; enum spotsWantedChanged; enum callsignChanged;
            enum brokerChanged {
                doc /* The settings name another broker; afterwards the broker also ends the
                       session, so that the next attempt reaches the new one. */
            }
            enum stationNotActive {
                doc /* The station is not active and then active again: the next attempt does not
                       wait. */
            }
        }
        enum def SessionMoment {
            enum connected {
                doc /* The change falls while a session is held, or, where none can be held, while
                       the next attempt is awaited. */
            }
            enum inAttempt {
                doc /* The change falls while an attempt runs; its runs: change readOffAndOn, and
                       change callsignChanged, and change spotsWantedChanged. */
            }
            enum inWait {
                doc /* The change falls in the wait after the broker has ended a session; its runs:
                       change readOffAndOn, and change callsignChanged, and change
                       spotsWantedChanged. */
            }
        }
        enum def CallsignForm {
            enum formsFilter;
            enum withSlash {
                doc /* The shack's callsign and that of the QSO's other station each have a "/", and
                       both topics have "." for it. */
            }
            enum otherStationNotWanted {
                doc /* The callsign of the QSO's other station has a character that is no capital
                       letter, digit or "/", such as an unresolved hash "<...>", so that it may not
                       be asked for: only the shack's callsign is subscribed to. */
            }
            enum noCallsign { doc /* The shack has no callsign: no attempt begins. */ }
        }
        enum def SessionEnds {
            enum noEnd {
                doc /* The broker ends no session but the one another value names. */
            }
            enum beforeStable {
                doc /* The broker ends session after session, each before stableSessionSeconds,
                       until the wait is maxRetrySeconds. */
            }
            enum afterStable {
                doc /* The broker ends two sessions before stableSessionSeconds, then one that
                       lasted them: the wait is firstRetrySeconds again. */
            }
        }
        in change : SessionChange default SessionChange::noChange {
            ref :> bandPicture.spotsWanted; ref :> bandPicture.sliceLive;
            ref :> bandPicture.settingsPort.pskSpotsRead; ref :> bandPicture.settingsPort.callsign;
            ref :> bandPicture.settingsPort.pskSpotsBroker; }
        in moment : SessionMoment default SessionMoment::connected {
            ref :> link.feedSession; ref :> bandPicture.feedCondition; }
        in callsignForm : CallsignForm default CallsignForm::formsFilter {
            ref :> bandPicture.spotsWanted; ref :> bandPicture.settingsPort.callsign; }
        in brokerNamed : Boolean default false {
            ref :> bandPicture.settingsPort.pskSpotsBroker; }
        in otherShackSameCallsign : Boolean default false {
            ref :> bandPicture.settingsPort.shackId; ref :> bandPicture.stationLetter; }
        in callsignLonger : Boolean default false { ref :> bandPicture.settingsPort.callsign; }
        in chainAccepted : Boolean default true { ref :> bandPicture.feedCondition; }
        in ends : SessionEnds default SessionEnds::noEnd { ref :> link.feedSession; }
        assert constraint attemptNeedsCallsign {
            callsignForm != CallsignForm::noCallsign
                or (change != SessionChange::brokerChanged
                    and not otherShackSameCallsign and not callsignLonger and chainAccepted
                    and moment == SessionMoment::connected and ends == SessionEnds::noEnd) }
        assert constraint sessionNeedsChain {
            chainAccepted
                or (change != SessionChange::spotsWantedChanged
                    and change != SessionChange::callsignChanged
                    and change != SessionChange::brokerChanged
                    and moment != SessionMoment::inWait
                    and callsignForm == CallsignForm::formsFilter
                    and not otherShackSameCallsign and not callsignLonger
                    and ends == SessionEnds::noEnd) }
        objective { verify 'CL-039-27'; }
    }

    requirement <'CL-039-28'> 'The other stations decoded, sent to PSK Reporter' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        doc /* While the setting receptionReportsSent is on, the band picture MUST report to PSK
             Reporter the other stations its station decodes, as WSJT-X does, and send over the
             receptionReports connection nothing beyond what ReceptionReport and
             ReceptionReportLink give (receptionReportPort, ReceptionReportLimits,
             eclipseMoments).
             The sending starts at the shack's start while the setting is on and when it is
             switched on; it ends when it is switched off.
             The band picture takes each decoded message receive writes into it (decodingPort), and
             keeps one
             SenderRecord of it until the next send moment when all of these are true: its
             fields are StandardFields whose fromCallsign is a callsign; it carries a grid
             locator or is a CQ; it is not of low confidence; its text does not contain both the
             base of the shack's callsign and the first four characters of the shack's grid
             locator, which every text contains while the shack has none; the shack has a
             callsign and the station a dial frequency; that dial frequency holds for the message;
             and its callsign may be kept. The SenderRecord's frequency is that dial frequency plus
             the message's frequency, rounded to the nearest whole Hz, a half up; its OperatingMode
             is the station's.
             The dial frequency holds for a decoded message when it equals the period's dial
             frequency (periodDialFrequency) of the moment the message's decoder run was made, did
             so at each earlier decoded message of that decoder run, and more than
             ReceptionReportLimits::dialSettleFt8Seconds or dialSettleFt4Seconds, by the station's
             OperatingMode when the message comes, have passed from its last change to the message,
             each of the two moments in whole seconds of the shack time, rounded down.
             The last dial frequency of the station is the one it has or, while it has none, the
             last one it had. A change of the dial frequency is a value other than that one, and
             the first value since the shack's start; an absence by itself is no change. A decoder
             run is made when stationStatus.decoding becomes true; a decoded message belongs to the
             decoder run made last ('CL-007-05').
             The period's dial frequency takes the last dial frequency of the station
             ReceptionReportLimits::dialTakenFt8Ms or dialTakenFt4Ms after each change of the dial
             frequency, by the station's OperatingMode at that change, whatever the PC clock and
             the shack time do; a later change neither moves nor cancels this moment, and where a
             change or a decoder run falls on it, the period's dial frequency is taken first. While
             the period's dial frequency is absent, it takes the last dial frequency of the station
             also when a decoder run is made.
             The base of the shack's callsign is the callsign in capitals with each "/" and the
             text after it taken off its end, one after the other, while that text is one of the
             endings of step 3 of 'CL-055-03'; where a "/" is left, it is the side after
             the first "/" when that side is not shorter than the side before it, else the side
             before it.
             A callsign may be kept when none of it was kept since the shack's start, when
             more than ReceptionReportLimits::repeatSeconds have passed since the last was kept,
             whatever the band, when the SenderRecord's frequency is above
             ReceptionReportLimits::limitAboveHz,
             or when the shack time is within ReceptionReportLimits::eclipseHours before or after
             a moment of eclipseMoments, both ends included. A decoded message whose callsign may
             not be kept gives no SenderRecord and leaves the time its callsign was last kept as
             it is. These times are taken in whole seconds of the shack time.
             With ReceptionReportLimits::waitingMax SenderRecords waiting, one more drops the
             oldest.
             The send moments are: every ReceptionReportLimits::sendSeconds from the start of the
             sending, each change of the station's band ('CL-008-03') while it runs, and the switch
             off. At a send moment the band picture sends the SenderRecords that wait, in the order
             kept, each ReceptionReport filled before the next, in as few as
             ReceptionReportLink::maxPayloadBytes allows; they wait no more. The receiver of each
             ReceptionReport is the shack's callsign, its grid locator and rigInformation as the
             settings give them at the send moment, also for SenderRecords kept before a change of
             them; such a change is no send moment and drops no SenderRecord. While none waits the
             band picture sends one
             ReceptionReport with the receiver alone, except at a send moment of sendSeconds that
             carries no templates and whose number is no multiple of
             ReceptionReportLimits::flushSendMoments: there it sends nothing. The number of a send
             moment counts every one since the shack's start, whatever its cause. The first
             templateSendMoments send moments after the start of the sending, and the first
             templateSendMoments after each templateSeconds since that start, carry PSK
             Reporter's templates, in their first ReceptionReport only. sendSeconds and
             templateSeconds count the time that has passed, which no change of the PC clock or of
             the shack time moves. Where send moments of sendSeconds pass while the program stands
             still, as while the PC sleeps, the last of them comes when the program goes on, and
             the others are no send moments. Whether it carries the templates is judged by the time
             at which it should have come; its export time is the shack time when it comes.
             While the shack has no callsign, and while the station is not active (sliceLive),
             there is no send moment, neither at a change of the band nor at the switch off; the
             SenderRecords that wait stay until the next one, or until the sending ends, which
             drops them.
             The header of a ReceptionReport gives as the export time the shack time in whole
             seconds, rounded down; as the observation domain a number the band picture draws at
             random at the shack's start and keeps until the shack ends; and as the sequence number
             the count of the SenderRecords of every ReceptionReport of this band picture before it
             since the shack's start, also of one the PC did not take, but not of one lost because
             the collector's name did not resolve.
             Each ReceptionReport goes to the first of the collector's addresses, in the order the
             name resolution gives them, to which the PC takes its datagram. From the shack's start
             on all go from the same port of the PC, one for IPv4 and one for IPv6.
             A ReceptionReport cannot be sent when the name of the collector does not resolve or the
             PC takes its datagram to none of the collector's addresses. It is lost with its
             SenderRecords; receptionReportLost is true from then until one is sent again or the
             sending ends, and Rx Frequency shows it. A lost ReceptionReport changes no send
             moment. */
        @CoderChoice {
            what = "the order where a change of the dial frequency or a decoder run falls on the "
                + "moment the period's dial frequency is taken";
        }
        @CoderChoice {
            what = "of the send moments that pass while the program stands still only the last "
                + "comes, and whether it carries the templates is judged by the time at which it "
                + "should have come";
        }
        @CoderChoice { what = "the collector's address and the PC's port of a ReceptionReport"; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/PSKReporter.cpp "
                + "(setLocalStation, addRemoteStation, sendReport, send_report, flushing, the spot "
                + "cache and the descriptor timer), Network/PSKReporter.hpp, eclipse.txt, and "
                + "widgets/mainwindow.cpp (pskPost, pskSetLocal, applyBandChange, okToPost, "
                + "displayDialFrequency, applyOperatingFrequencyTransition, "
                + "currentDecodeOperatingContext, publishDecodeRequest, "
                + "decodeOperatingContextMatchesCurrent)";
        }
        @DiffersFromSource {
            what = "WSJT-X sends its collected reports at once also when the operator picks "
                + "another frequency on the same band (MainWindow::applyBandChange calls "
                + "sendReport under m_bandEdited without keep_frequency); of the changes of the "
                + "dial frequency only one that changes the band makes the band picture send "
                + "them early ('CL-039-28').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-060'> 'The other stations decoded, in reception reports to PSK Reporter' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        @CaseLevel { level = 3; }
        enum def DecodedForm {
            enum withGrid; enum cqWithoutGrid; enum noGridNoCQ; enum notStandard;
            enum lowConfidence;
            enum ownStation {
                doc /* The text holds the shack's callsign and the first four characters of its
                       grid locator: not reported. */
            }
            enum ownBaseCallsign {
                doc /* The shack's callsign has an ending such as /P, and the text holds its base
                       and the first four characters of its grid locator: not reported. */
            }
        }
        enum def CallsignRepeat {
            enum firstTime; enum withinRepeat;
            enum afterRepeat { doc /* its run: sendMoment later */ }
            enum aboveLimit; enum withinEclipse;
        }
        enum def ReportSwitch {
            enum alwaysOn;
            enum alwaysOff { doc /* Nothing is sent. */ }
            enum turnedOn;
            enum turnedOff {
                doc /* Switched off while the SenderRecords that waiting names wait. */
            }
        }
        enum def ContextGiven {
            enum full; enum noCallsign;
            enum callsignChanged {
                doc /* The shack's callsign changes from one to another while the SenderRecords
                       wait; the ReceptionReport names the new one. */
            }
            enum noGrid {
                doc /* The shack has no grid locator, and the text holds the base of its callsign.
                       */
            }
            enum noDial {
                doc /* The station has no dial frequency when the decoded message comes: no
                       SenderRecord of it. The other SenderRecords of waiting were kept while it had
                       one, and go out. */
            }
            enum dialTaken {
                doc /* The dial frequency changed from one value to another, the decoder run was
                       made after the period's dial frequency had taken the new value, and the
                       decoded message comes more than dialSettleFt8Seconds after the change,
                       counted in whole seconds as 'CL-039-28' counts them: a SenderRecord of it
                       with the new dial frequency. The other SenderRecords of waiting were kept
                       before, with the dial frequency of then. */
            }
            enum dialJustChanged {
                doc /* As dialTaken, but the decoded message comes less than dialSettleFt8Seconds
                       after the change: no SenderRecord of it. The other SenderRecords of waiting
                       were kept before, and go out. */
            }
            enum dialChangedInRun {
                doc /* The dial frequency changed from one value to another after the decoder run
                       was made, and the decoded message comes more than dialSettleFt8Seconds after
                       the change, counted as in dialTaken: no SenderRecord of it. The other
                       SenderRecords of waiting were kept before, and go out. */
            }
            enum dialChangedBeforeRun {
                doc /* The dial frequency changed from one value to another less than
                       dialTakenFt8Ms before the decoder run was made, so that the period's dial
                       frequency was still the old one, and the decoded message comes more than
                       dialSettleFt8Seconds after the change, counted as in dialTaken: no
                       SenderRecord of it. The other SenderRecords of waiting were kept before, and
                       go out. */
            }
            enum stationNotActive {
                doc /* The station is not active at a send moment's time and active again later:
                       what waits goes at the first send moment after that. */
            }
            enum ft4;
        }
        enum def SendMoment {
            enum firstSend;
            enum later {
                doc /* A send moment of sendSeconds after the first templateSendMoments: it carries
                       no templates. */
            }
            enum afterHour {
                doc /* The first send moment after templateSeconds: it carries the templates. */
            }
            enum flushMoment {
                doc /* The send moment whose number is flushSendMoments; its run: waiting none. */
            }
            enum bandChanged;
        }
        enum def Waiting {
            enum none {
                doc /* No SenderRecord waits at the send moment: the decoded message comes after
                       it. The receiver goes alone at the first send moment, at a change of the
                       band and at the switch off, and nothing goes at a later one; its runs:
                       sendMoment firstSend, and sendMoment later, and sendMoment bandChanged,
                       and reportSwitch turnedOff. */
            }
            enum few {
                doc /* The SenderRecords that wait, those of other decoded messages among them, fit
                       one ReceptionReport. */
            }
            enum overOneReport;
            enum full {
                doc /* waitingMax SenderRecords wait, and one more drops the oldest. */
            }
        }
        in decoded : DecodedForm default DecodedForm::withGrid {
            ref :> bandPicture.decodingPort.decodedMessage; }
        in repeat : CallsignRepeat default CallsignRepeat::firstTime {
            ref :> bandPicture.decodingPort.decodedMessage; ref :> bandPicture.dialFrequency; }
        in reportSwitch : ReportSwitch default ReportSwitch::alwaysOn {
            ref :> bandPicture.settingsPort.receptionReportsSent; }
        in context : ContextGiven default ContextGiven::full {
            ref :> bandPicture.settingsPort.callsign; ref :> bandPicture.settingsPort.gridLocator;
            ref :> bandPicture.dialFrequency; ref :> bandPicture.sliceLive;
            ref :> bandPicture.operatingMode; ref :> bandPicture.stationStatus.decoding; }
        assert constraint limitNeedsDial {
            context != ContextGiven::noDial or repeat != CallsignRepeat::aboveLimit }
        assert constraint ownTextNeedsCallsignAndGrid {
            (context != ContextGiven::noCallsign and context != ContextGiven::noGrid)
                or (decoded != DecodedForm::ownStation
                    and decoded != DecodedForm::ownBaseCallsign) }
        in sendMoment : SendMoment default SendMoment::firstSend {
            ref :> bandPicture.decodingPort.decodedMessage; ref :> bandPicture.band; }
        in waiting : Waiting default Waiting::few {
            ref :> bandPicture.decodingPort.decodedMessage; }
        objective { verify 'CL-039-28'; }
    }
}
