package WstxBandPictureRequirements {
    doc /* The rules of the band picture and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;

    requirement <'CL-008-03'> 'DecodedMessages numbered and kept' {
        subject bandPicture : WstxBandPicture::BandPicture;
        doc /* The band picture MUST keep the decoded messages receive writes into it by their
             numbers, without a gap, the latest of them for its readers, and start anew with each
             new source of receive (keptMessages).
             Each decoded message comes with its messageNumber, which receive gives it, 0 for
             the first of a source ('CL-007-01'). The band picture keeps the latest decoded
             messages, at most maximumKept of them; the oldest may leave earlier, and at least
             minimumKept of the latest stay. It keeps the latest PeriodDecoded with them, and gives
             its readers: the QSO and ranking each decoded message as it takes it, ranking each
             PeriodDecoded and the kept ones, Rx Frequency each one receive marks for it
             (forRxFrequency, 'CL-007-17'), and the shack log each one once, with its station's
             letter and OperatingMode (StationDecode via stationReportsPort); each time the
             station's band changes it gives the shack log a DecodesCleared with its station's
             letter.
             With each NewSource of receive the numbers start from 0 again, and the kept decoded
             messages and the PeriodDecoded last kept are dropped. A gap of known length in the
             slice audio keeps the source.
             When receive halts being ready (receiveReady false), the band picture forgets the
             source and drops the kept decoded messages. */
        @LeftOpen {
            what = "when the oldest decoded messages leave before maximumKept is reached; at least "
                + "minimumKept stay";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-009-004'>
        'DecodedMessages across a loss of the slice audio and a band change' {
        subject bandPicture : WstxBandPicture::BandPicture;
        @CaseLevel { level = 1; }
        enum def SourceEvent { enum noEvent; enum newSourceGiven; enum receiveHalted; }
        enum def BandEvent { enum bandKept; enum bandChanged; }
        in sourceEvent : SourceEvent default SourceEvent::noEvent {
            ref :> bandPicture.decodingPort.newSource;
            ref :> bandPicture.decodingPort.receiveReady; }
        in bandEvent : BandEvent default BandEvent::bandKept {
            ref :> bandPicture.band; ref :> bandPicture.stationReportsPort.decodesCleared; }
        in operatingMode : WstxSettings::OperatingMode default WstxSettings::OperatingMode::ft8 {
            ref :> bandPicture.operatingMode; ref :> bandPicture.stationReportsPort.stationDecode; }
        objective { verify 'CL-008-03'; }
    }

    requirement <'CL-039-20'> 'Who hears the station' {
        subject bandPicture : WstxBandPicture::BandPicture;
        doc /* While its station is active, the band picture MUST keep the PSK spots it takes from
             PSK Reporter over its pskSpots connection ('CL-039-27') and uses, tell from
             those that count which other stations hear the station, whether the other station
             of its QSO hears it and whether he sends spots, and mark what PSK Reporter cannot
             tell (heardBy, sendingPSKSpots, otherStationHearing, pskSpotsInUse).
             The band picture asks PSK Reporter for the spots of the shack's callsign while
             pskSpotsRead is on, and for those received by the QSO's other station while
             pskSpotsRead and pskSpotsUsed are on and the QSO has one (spotsWanted via
             pskSpotsPort), each a setting (settingsPort); a callsign is asked for only when it
             has 1 to PSKSpotLimits::maxFieldLength characters, each a capital letter or a digit.
             A spot is used when its heard callsign is the shack's callsign or its receiver the
             QSO's other station; any other is dropped. Its time is its sent time, or the shack
             time at its arrival where the sent time lies ahead. A spot is recent until its time
             is PSKSpotLimits::heardWindowSeconds old. It counts while it is recent, of the
             station's band and of its OperatingMode; without a band none counts. The newest
             spot is the one with the latest time, of two with the same time the later come.
             The band picture keeps at most PSKSpotLimits::heardMax other stations that heard the
             shack's callsign, over every band and OperatingMode; for one more when it is full
             it gives up those with no recent spot, then the one with the oldest time.
             heardBy: the callsigns at which a counting spot of the shack's callsign was
             received, each once; heardByCount their number.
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
             and sendingPSKSpots are empty, heardByCount 0 and otherStationHearing absent, which
             mean unknown, never no; while both are on pskSpotsInUse is true.
             feedCondition is off while pskSpotsRead is off, else connecting, connected or
             error, as the pskSpots connection gives it. Rx Frequency shows
             heardBy, heardByCount, otherStationHearing and feedCondition (rxFrequencyPort);
             ranking and Auto read pskSpotsInUse, heardBy and sendingPSKSpots. */
        @FollowsSource {
            reference = "PSK Reporter MQTT feed (mqtt.pskreporter.info), the JSON payload of "
                + "pskr/filter/v2";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-039-020'> 'Who hears the station, from PSK Reporter' {
        subject bandPicture : WstxBandPicture::BandPicture;
        @CaseLevel { level = 1; }
        enum def SpotSource {
            enum otherStationHearsAnother; enum ownCallsignAtOtherStation;
            enum ownCallsignElsewhere; enum unrelated;
        }
        enum def SpotTime { enum past; enum ahead; enum notNewer; }
        enum def SpotMatch {
            enum same; enum otherBand; enum otherOperatingMode; enum noOperatingMode; enum ft4;
            enum otherLetters;
        }
        enum def ReadMoment { enum withinWindow; enum afterWindow; }
        enum def SwitchChange { enum noSwitch; enum usedOffAndOn; enum readOffAndOn; }
        enum def ContextChange {
            enum noContextChange; enum otherStationChanged; enum otherStationGone;
            enum callsignChanged;
        }
        enum def ContextGiven { enum full; enum noBand; enum otherStationNotAsked; }
        enum def StationsKept { enum belowMax; enum fullOneOld; enum fullAllRecent; }
        in source : SpotSource default SpotSource::otherStationHearsAnother {
            ref :> bandPicture.pskSpotsPort.pskSpot; }
        in spotMatch : SpotMatch default SpotMatch::same {
            ref :> bandPicture.pskSpotsPort.pskSpot; }
        in spotTime : SpotTime default SpotTime::past { ref :> bandPicture.pskSpotsPort.pskSpot; }
        in snrGiven : Boolean default true { ref :> bandPicture.pskSpotsPort.pskSpot; }
        in readWhen : ReadMoment default ReadMoment::withinWindow {
            ref :> bandPicture.heardBy; ref :> bandPicture.otherStationHearing; }
        in switchChange : SwitchChange default SwitchChange::noSwitch {
            ref :> bandPicture.settingsPort.pskSpotsRead;
            ref :> bandPicture.settingsPort.pskSpotsUsed; }
        in contextChange : ContextChange default ContextChange::noContextChange {
            ref :> bandPicture.otherCallsign; ref :> bandPicture.settingsPort.callsign; }
        in feedEnds : Boolean default false { ref :> bandPicture.feedCondition; }
        in context : ContextGiven default ContextGiven::full {
            ref :> bandPicture.band; ref :> bandPicture.otherCallsign; }
        in otherSendsSpots : Boolean default true { ref :> bandPicture.sendingPSKSpots; }
        in stationsKept : StationsKept default StationsKept::belowMax {
            ref :> bandPicture.pskSpotsPort.pskSpot; }
        objective { verify 'CL-039-20'; }
    }

    requirement <'CL-039-27'> 'The session with the PSK Reporter broker' {
        subject link : WstxBandPicture::PSKSpotLink;
        doc /* While the band picture's station is active and pskSpotsRead is on, the pskSpots
             connection MUST hold one session with PSK Reporter's broker for that band picture, as a
             subscriber to the spots of the callsigns the band picture wants (spotsWanted,
             'CL-039-20'), send the broker nothing else, connect again by itself after each end
             after a wait, and give the state of the feed (feedCondition via pskSpotsPort,
             lastFeedEnd, feedSession).
             feedCondition is off while pskSpotsRead is off or the station is not active; else
             connecting until a session is accepted, also while the shack has no callsign;
             connected while a session is held; error from an end by a FeedEndReason until the
             next attempt begins, then connecting. lastFeedEnd is that reason, present in error
             and in the connecting that follows it, until a session is accepted or pskSpotsRead is
             switched off or on.
             The broker is the one the settings name (pskSpotsBroker), for tests a simulator;
             while they name none, or a value that is blank or cannot be read, it is PSK
             Reporter's own, FeedSession::brokerHost at FeedSession::brokerPort. An attempt
             reaches the broker named at the moment it begins; a change of the broker leaves a
             session held, or an attempt that runs, with the broker it began with.
             The pskSpots connection reaches the broker over one TCP connection at a time, the
             name resolved by the operating system within its own limits, and secures it with
             TLS. It accepts a broker's certificate chain only when the chain is valid as TLS
             checks a chain, is for the name by which it reaches that broker, and ends at ISRG
             Root X1 or X2, the roots built into the program, at which the chain of PSK Reporter's
             broker ends; a broker the settings name gets the same check, with no other root.
             With any other chain the attempt ends with tlsFailed and the broker gets no CONNECT.
             It waits at most stepWaitSeconds for each address to take the connection, for each
             answer of the TLS handshake and for the CONNACK.
             An attempt begins when the broker's name starts to be resolved, and runs until the
             broker answers its CONNECT or the attempt ends. An attempt begins while the station
             is active, pskSpotsRead is on, the shack has a callsign, no attempt runs, no session
             is held and the wait since the last end is over.
             The CONNECT gives the client identifier wstx, then the first 11 letters and digits of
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
             received, pskr/filter/v2/+/+/+/<callsign>/#. From the acceptance of the CONNECT on,
             whenever the subscriptions it should hold differ from those it holds, it removes each
             it should not hold (UNSUBSCRIBE) and makes each it should (SUBSCRIBE); a change of
             spotsWanted while an attempt runs or the connection waits is taken at the
             acceptance.
             A payload from the broker is a PSKSpot only in the form PSKSpot gives, and goes to
             the band picture (pskSpot); any other is dropped. A PINGREQ goes before the
             connection's own silence reaches keepAliveSeconds.
             When pskSpotsRead goes off or the station stops being active, feedCondition is off
             at once and no session is held: the session held ends with DISCONNECT and an
             attempt that runs is given up. When the shack's callsign changes, the session held
             ends with DISCONNECT and an attempt that runs is given up; the next attempt sends its
             CONNECT with the new callsign. After a DISCONNECT, and when an attempt is given up,
             the connection to the broker is closed where one is open and nothing more is read
             from it. At the shack's end it closes without DISCONNECT.
             A session ends with a FeedEndReason when the broker closes the connection
             (connectionClosed), when reading or writing fails (connectionLost), when nothing
             comes from the broker for one and a half times keepAliveSeconds
             (connectionTimeout), when a packet comes that a subscriber at QoS 0 does not receive
             or that is longer than maxPacketBytes (protocolError), and when the broker refuses a
             subscription (subscribeRefused). An attempt ends with a FeedEndReason as
             FeedEndReason names it.
             A packet from the broker is judged in this order, and the order counts: its length
             (protocolError above maxPacketBytes), then whether a subscriber at QoS 0 receives it
             (protocolError), then its answer (connectionRefused for a CONNACK, subscribeRefused
             for a SUBACK). Every two neighbouring checks can both apply, and the first decides.
             After every end the next attempt waits. An end is an attempt or a session ended by a
             FeedEndReason, a session ended with DISCONNECT, or an attempt given up. The first
             wait is firstRetrySeconds; each later wait is twice the one before, up to
             maxRetrySeconds. When the connection of that end had lasted stableSessionSeconds or
             more, from its opening to its end, the wait is firstRetrySeconds again. The first
             attempt after the station becomes active does not wait; nothing else shortens a
             wait, a switch of pskSpotsRead off and on neither. */
        @FollowsSource {
            reference = "MQTT 3.1.1 (OASIS), sections 3.1.3.1 and 3.1.4; PSK Reporter MQTT feed "
                + "(mqtt.pskreporter.info), its topics pskr/filter/v2; ISRG Root X1 and X2";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-039-052'> 'The session with a broker' {
        subject link : WstxBandPicture::PSKSpotLink;
        @CaseLevel { level = 3; }
        enum def SessionChange {
            enum noChange; enum readOffAndOn; enum spotsWantedChanged; enum callsignChanged;
            enum brokerChanged; enum stationNotActive; enum shackEnded;
        }
        enum def SessionMoment { enum connected; enum beforeStable; enum inAttempt; enum inWait; }
        enum def CallsignForm {
            enum formsFilter; enum otherStationNotWanted; enum ownNoFilter; enum noCallsign;
        }
        enum def SessionEnds { enum noEnd; enum repeated; }
        in change : SessionChange default SessionChange::noChange {
            ref :> link.bandPicture.spotsWanted; ref :> link; }
        in moment : SessionMoment default SessionMoment::connected {
            ref :> link.feedSession; ref :> link.pskReporter.feedCondition; }
        in callsignForm : CallsignForm default CallsignForm::formsFilter {
            ref :> link.bandPicture.spotsWanted; }
        in ownBroker : Boolean default false { ref :> link; }
        in otherShackSameCallsign : Boolean default false { ref :> link; }
        in callsignLonger : Boolean default false { ref :> link.bandPicture.spotsWanted; }
        in chainAccepted : Boolean default true { ref :> link; ref :> link.lastFeedEnd; }
        in ends : SessionEnds default SessionEnds::noEnd {
            ref :> link.lastFeedEnd; ref :> link.feedSession; }
        objective { verify 'CL-039-27'; }
    }

    requirement <'CL-039-28'> 'The other stations decoded, sent to PSK Reporter' {
        subject bandPicture : WstxBandPicture::BandPicture;
        doc /* While the setting receptionReportsSent is on, the band picture MUST report to PSK
             Reporter the other stations its station decodes, as WSJT-X does, and send it nothing
             else (ReceptionReport via receptionReportPort, ReceptionReportLimits,
             eclipseMoments).
             The sending starts at the shack's start while the setting is on and when it is
             switched on; it ends when it is switched off and when the shack ends.
             The band picture takes each decoded message receive writes into it (decodingPort), and
             keeps one
             SenderRecord of it until the next send moment when all of these are true: its
             fields are StandardFields whose fromCallsign is a callsign; it carries a grid
             locator or is a CQ; it is not of low confidence; its text does not contain both the
             base of the shack's callsign and the first four characters of the shack's grid
             locator, which every text contains while the shack has none; the shack has a
             callsign and the station a dial frequency; and its callsign may be kept. The
             SenderRecord's frequency is that dial frequency plus the message's frequency,
             rounded to the nearest whole Hz, a half up; its OperatingMode is the station's.
             The base of the shack's callsign is the callsign in capitals with each "/" and the
             text after it taken off its end, one after the other, while that text is one of the
             endings of step 3 of 'CL-055-03'; where a "/" is left, it is the side after
             the first "/" when that side is not shorter than the side before it, else the side
             before it.
             A callsign may be kept when none of it was kept since the shack's start, when
             more than ReceptionReportLimits::repeatSeconds have passed since the last was kept,
             whatever the band, when the frequency is above ReceptionReportLimits::limitAboveHz,
             or when the shack time is within ReceptionReportLimits::eclipseHours before or after
             a moment of eclipseMoments, both ends included. A decoded message whose callsign may
             not be kept gives no SenderRecord and leaves the time its callsign was last kept as
             it is. These times are taken in whole seconds of the shack time.
             With ReceptionReportLimits::waitingMax SenderRecords waiting, one more drops the
             oldest.
             The send moments are: every ReceptionReportLimits::sendSeconds from the start of the
             sending, each change of the station's band while it runs, and the switch off. At a
             send moment the band picture sends the SenderRecords that wait, in the order kept, in
             as few ReceptionReports as PSK Reporter takes, each with the shack's callsign and
             grid locator as the receiver; they wait no more. While none waits it sends one
             ReceptionReport with the receiver alone, except at a send moment of sendSeconds that
             carries no templates and whose number since the shack's start is no multiple of
             ReceptionReportLimits::flushSendMoments: there it sends nothing. The first
             templateSendMoments send moments after the start of the sending, and the first
             templateSendMoments after each templateSeconds since that start, carry PSK
             Reporter's templates.
             While the shack has no callsign there is no send moment; the SenderRecords that wait
             stay until the next.
             A ReceptionReport that cannot be sent is lost with its SenderRecords;
             receptionReportLost is true from then until one is sent again or the sending ends,
             and Rx Frequency shows it; the next send moment comes at its time. When the sending
             ends, the SenderRecords that still wait are dropped. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/PSKReporter.cpp "
                + "(addRemoteStation, sendReport, send_report, flushing, the spot cache and the "
                + "descriptor timer), Network/PSKReporter.hpp, eclipse.txt, and "
                + "widgets/mainwindow.cpp (pskPost, pskSetLocal, applyBandChange)";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-039-060'> 'The other stations decoded, in reception reports to PSK Reporter' {
        subject bandPicture : WstxBandPicture::BandPicture;
        @CaseLevel { level = 3; }
        enum def DecodedForm {
            enum withGrid; enum cqWithoutGrid; enum noGridNoCQ; enum notStandard;
            enum lowConfidence; enum ownStation; enum ownBaseCallsign;
        }
        enum def CallsignRepeat {
            enum firstTime; enum withinRepeat; enum afterRepeat; enum aboveLimit;
            enum withinEclipse;
        }
        enum def ReportSwitch {
            enum alwaysOn; enum alwaysOff; enum turnedOn; enum turnedOff;
            enum turnedOffNoneWaiting; enum shackEnded;
        }
        enum def ContextGiven { enum full; enum noCallsign; enum noGrid; enum noDial; enum ft4; }
        enum def SendMoment {
            enum firstSend; enum later; enum afterHour; enum noneWaiting; enum firstNoneWaiting;
            enum flushMoment; enum bandChanged;
        }
        enum def Waiting { enum few; enum overOneReport; enum full; }
        in decoded : DecodedForm default DecodedForm::withGrid {
            ref :> bandPicture.decodingPort.decodedMessage; }
        in repeat : CallsignRepeat default CallsignRepeat::firstTime {
            ref :> bandPicture.decodingPort.decodedMessage; ref :> bandPicture.dialFrequency; }
        in reportSwitch : ReportSwitch default ReportSwitch::alwaysOn {
            ref :> bandPicture.settingsPort.receptionReportsSent; }
        in context : ContextGiven default ContextGiven::full {
            ref :> bandPicture.settingsPort.callsign; ref :> bandPicture.dialFrequency; }
        in sendMoment : SendMoment default SendMoment::firstSend {
            ref :> bandPicture.decodingPort.decodedMessage; ref :> bandPicture.band; }
        in waiting : Waiting default Waiting::few {
            ref :> bandPicture.decodingPort.decodedMessage; }
        objective { verify 'CL-039-28'; }
    }
}
