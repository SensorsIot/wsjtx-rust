package WsjtRustBandPictureRequirements {
    doc /* The rules of the band picture and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;

    requirement <'CL-008-03'> 'DecodedMessages numbered and kept' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        doc /* The band picture MUST keep the latest decodedMessages of the source in receive's
             unbroken messageNumber order. It keeps at most maximumKept and at least the
             latest minimumKept when available (keptMessages).
             A NewSource restarts numbering at zero ('CL-007-01'). It clears the history, as
             does loss of receiveReady, but a known gap in the audio keeps the source.
             The QSO takes each decoded message and PeriodDecoded before ranking so its
             decision is available when ranking gives the RankedList. Both see receive's
             order, with the messages before their PeriodDecoded.
             Ranking reads receiveReady. Ranking and Rx Frequency get each NewSource before
             its messages, and Rx Frequency gets the messages marked forRxFrequency ('CL-007-17').
             The shack log gets each message once with the stationLetter and OperatingMode
             (StationDecode) and can read stationStatus even while the OwnStation is inactive.
             Each change of band, including to or from no band, gives the shack log one
             DecodesCleared for that OwnStation even while inactive, leaving the history intact.
             The initial band and tuning within a band give no DecodesCleared. */
        @LeftOpen {
            what = "when the oldest decoded messages leave before maximumKept is reached; at least "
                + "minimumKept stay";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-008-009'> 'Delivery to the QSO, ranking and the shack log' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        objective { verify 'CL-008-03'; }
    }

    requirement <'CL-039-20'> 'Who hears the OwnStation' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        doc /* The band picture MUST tell ranking, the QSO, Auto, Rx Frequency and Band Activity
             which OtherStations hear this OwnStation, using PSK Reporter ('CL-039-27').
             With pskSpotsRead on, pskSpotsInUse is true and the band picture requests spots
             of the shack's callsign and spots received by the QSO's OtherStation, if
             present (spotsWanted).
             Each requested callsign has 1 to PSKSpotLimits::maxFieldLength characters,
             each a capital letter, digit or slash.
             Only recent spots on this band and OperatingMode count.
             heardBy: the callsigns at which a counting spot of the shack's callsign was
             received, each once.
             heardByReceivers: for Band Activity, each callsign of heardBy once, with what its
             newest counting spot reports (SpotReceiver).
             sendingPSKSpots: the callsigns at which a counting spot of any sender was received,
             each once. Ranking, the QSO and Auto read heardBy, sendingPSKSpots and pskSpotsInUse.
             Rx Frequency gets heardBy and its count even if the feed disconnects. With no
             listeners heardByCount is zero only with reading on, a connected feed, a band
             and a valid shack callsign, otherwise absent.
             For the QSO's OtherStation, otherStationHearing gives heard with the newest
             time and SNR if available. Without such a spot, a connected feed, a band and a
             valid other callsign give no if he reports others and notReporting
             otherwise. Without that evidence it gives unknown.
             Rx Frequency gets feedCondition and otherStationHearing, the latter absent
             without an OtherStation or with reading off. With reading off pskSpotsInUse is
             false, every list is empty and the count is absent. */
        @FollowsSource {
            reference = "PSK Reporter MQTT feed (mqtt.pskreporter.info), the JSON payload of "
                + "pskr/filter/v2";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-068'> 'Who hears the OwnStation through a feed outage' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        objective { verify 'CL-039-20'; }
    }

    requirement <'CL-039-27'> 'The session with the PSK Reporter broker' {
        subject link : WsjtRustBandPicture::PSKSpotLink;
        doc /* The pskSpots connection MUST serve each active OwnStation with pskSpotsRead on
             as a subscriber to PSK Reporter (FeedLife). It attempts one session at a time
             once the shack has a callsign. Switching reading off or losing sliceLive cancels
             an attempt or disconnects the session at once.
             Each attempt uses the broker then named by pskSpotsBroker, otherwise
             FeedSession::brokerHost, with FeedSession::brokerPort if no port is given.
             Even for a named broker, TLS must validate its name and chain to ISRG Root X1
             or X2 before CONNECT.
             The client identifies the shack and the OwnStation in a clean session with no will,
             user name or password. It sends only CONNECT, QoS 0 subscriptions for spotsWanted
             ('CL-039-20'), their unsubscriptions, PINGREQ and DISCONNECT.
             It follows changes of the wanted callsigns, writing slash as a dot in the
             broker's topics. Only valid PSKSpot payloads reach the band picture.
             An attempt or a session ends by itself when the broker refuses, breaks the protocol
             or gives no answer for too long.
             A failed attempt or a lost session gives error on feedCondition until the
             next attempt or switch-off. The next attempt comes by itself after a wait, which
             grows while the attempts fail; switching the setting off and on does not shorten
             it. The first attempt after the OwnStation becomes active can start at once. */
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
        doc /* The state gives feedCondition ('CL-039-27'). Switching off takes priority
               over a simultaneous answer or failure. */
        ref link : WsjtRustBandPicture::PSKSpotLink;
        ref part bandPicture : WsjtRustBandPicture::BandPicture;
        attribute feedWanted : Boolean = bandPicture.settingsPort.pskSpotsRead
            and bandPicture.sliceLive {
            doc /* pskSpotsRead is on and the OwnStation is active. */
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

        entry; then off;
        state off;
        state connecting {
            doc /* An attempt runs, or the first one after the feed was turned on is awaited, also
                   while the shack has no callsign. */
        }
        state connected {
            doc /* A session is held. */
        }
        state error {
            doc /* After an attempt or a session that ended by itself, until the next attempt
                   begins. */
        }

        transition feedTurnedOn first off accept when feedWanted then connecting;
        transition sessionAccepted first connecting accept when connectAccepted then connected;
        transition attemptFailed first connecting accept when endedByItself then error;
        transition sessionLost first connected accept when endedByItself then error;
        transition triedAgain first error accept when attemptBegins then connecting;
        transition offWhileConnecting first connecting accept when not feedWanted then off;
        transition offWhileConnected first connected accept when not feedWanted then off;
        transition offWhileError first error accept when not feedWanted then off;
    }

    verification <'TC-039-052'> 'The session with a broker' {
        subject link : WsjtRustBandPicture::PSKSpotLink;
        objective { verify 'CL-039-27'; }
    }

    requirement <'CL-039-28'> 'The OtherStations decoded, sent to PSK Reporter' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        doc /* The band picture MUST collect SenderRecords only with receptionReportsSent on.
             It reports them through receptionReportPort as defined by ReceptionReport
             and ReceptionReportLink.
             It keeps one SenderRecord of a decoded message of receive (decodingPort) until the
             next send moment when all of these are true: its fields are StandardFields whose
             fromCallsign is a callsign; it carries a grid locator or is a CQ; it is not of low
             confidence; its text does not contain both the base of the shack's callsign and the
             first four characters of the shack's grid locator, which every text contains while the
             shack has none; the shack has a callsign and the OwnStation a DialFrequency; that
             DialFrequency holds for the message; and its callsign may be kept. The SenderRecord gives
             that DialFrequency plus the message's frequency, and the OwnStation's OperatingMode.
             At this message the DialFrequency must have settled. At this and each
             earlier message of the run it must match the periodDialFrequency captured
             when the DecoderRun began.
             The last DialFrequency of the OwnStation is the one it has or, while it has none, the
             last one it had. A change of the DialFrequency is a value other than that one, and
             the first value since the shack's start; an absence by itself is no change.
             Receive and the band picture take the last DialFrequency as periodDialFrequency
             after dialTakenFt8Ms or dialTakenFt4Ms (ReceptionReportLimits) for the mode at
             each change, independent of clock adjustments and later changes. A sample due
             at a change or DecoderRun is taken first. A run with no sample yet takes the
             last DialFrequency.
             The base of the shack's callsign is the callsign in capitals with each "/" and the
             text after it taken off its end, one after the other, while that text is one of the
             endings of step 3 of 'CL-055-03'; where a "/" is left, it is the side after
             the first "/" when that side is not shorter than the side before it, else the side
             before it.
             A callsign is kept again only after WSJT-X's interval for repeated reports, whatever
             the band; above WSJT-X's frequency limit for it, always.
             Where more wait than WSJT-X lets wait, the oldest is lost.
             The SenderRecords that wait are sent at each send moment: at WSJT-X's interval, at
             each change of the OwnStation's band
             ('CL-008-03') and when receptionReportsSent goes off. While the shack has no callsign,
             and while the OwnStation is not active (sliceLive), there is no send moment, and what
             waits when receptionReportsSent goes off then is dropped.
             A ReceptionReport that cannot be sent, because the collector's name does not resolve or
             the PC takes its datagram to none of the collector's addresses, is lost with its
             SenderRecords; receptionReportLost is true from then until one is sent again or
             receptionReportsSent goes off, and Rx Frequency shows it. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/PSKReporter.cpp "
                + "(setLocalStation, addRemoteStation, sendReport, send_report, flushing, the spot "
                + "cache and the descriptor timer), Network/PSKReporter.hpp, and "
                + "widgets/mainwindow.cpp (pskPost, pskSetLocal, applyBandChange, okToPost, "
                + "displayDialFrequency, applyOperatingFrequencyTransition, "
                + "currentDecodeOperatingContext, publishDecodeRequest, "
                + "decodeOperatingContextMatchesCurrent)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-066'> 'Only reportable decodes on the right dial' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        objective { verify 'CL-039-28'; }
    }

    verification <'TC-039-067'> 'A failed report and an inactive OwnStation' {
        subject bandPicture : WsjtRustBandPicture::BandPicture;
        objective { verify 'CL-039-28'; }
    }
}
