package WsjtRustBandPicture {
    doc /* The station's band picture, the other stations it hears and their messages. */
    private import ScalarValues::*;
    private import ISQ::FrequencyValue;
    private import WstxMarks::*;
    private import WsjtRustReceive::DecodingPort;
    private import WsjtRustReceive::PeriodDecoded;
    private import WsjtRustReceive::NewSource;
    private import WsjtRustQSO::QSOExchange;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustQSO::QSO::Activity;
    private import WsjtRustCarriers::UDP;
    private import WsjtRustCarriers::MQTT;

    part def BandPicture {
        @ImplementedIn {
            module = "crates/bandpicture/src/lib.rs; crates/bandpicture/src/dial.rs"
                + "; crates/bandpicture/src/ipfix.rs; crates/bandpicture/src/limits.rs"
                + "; crates/bandpicture/src/message.rs; crates/bandpicture/src/neighbours.rs"
                + "; crates/bandpicture/src/operating_system.rs; crates/bandpicture/src/part.rs"
                + "; crates/bandpicture/src/port.rs; crates/bandpicture/src/reports.rs"
                + "; crates/bandpicture/src/seams.rs; crates/bandpicture/src/spots.rs";
        }
        part otherStations : OtherStation[*];
        port decodingPort : ~DecodingPort;
        port decodedMessagePort : DecodedMessagePort;
        port bandPicturePort : BandPicturePort;
        port rxFrequencyPort : RxFrequencyPort;
        port settingsPort : ~SettingsPort;
        port pskSpotsPort : ~PSKSpotsPort;
        port receptionReportPort : ReceptionReportPort;
        port stationReportsPort : StationReportsPort;
        attribute keptMessages : KeptMessages;
        item decodedMessages : DecodedMessage[0..*] ordered {
            doc /* The decoded messages the band picture keeps, in the order of their numbers
                   ('CL-008-03'). The band picture owns them; the operator link reads them
                   ('CL-003-08'). */
        }
        attribute sliceLive : Boolean {
            doc /* The station is active ('CL-005-09'): its slice is live. */
        }
        attribute band : String[0..1];
        attribute operatingMode : OperatingMode;
        attribute stationLetter : String;
        attribute otherCallsign : String[0..1] {
            doc /* The callsign of the QSO's other station; absent without one. */
        }
        attribute dialFrequency : FrequencyValue[0..1] {
            doc /* The dial frequency the slice actually has; absent while there is none. */
        }
        attribute periodDialFrequency : FrequencyValue[0..1] {
            doc /* The period's dial frequency, against which a decoded message is judged before it
                   is reported ('CL-039-28'); absent until it is first taken. The band picture owns
                   it. */
        }
        attribute currentTimeMs : Integer {
            doc /* The shack time. */
        }
        attribute stationStatus : StationStatus {
            doc /* The station's values its Status gives the external log ('CL-040-07'). Their
                   owners are the station and its parts; the station binds the band picture to them.
                   */
        }
        bind stationStatus.stationLetter = stationLetter;
        bind stationStatus.operatingMode = operatingMode;
        bind stationStatus.dialFrequency = dialFrequency;
        bind stationStatus.otherCallsign = otherCallsign;
        bind stationStatus.callsign = settingsPort.callsign;
        bind stationStatus.gridLocator = settingsPort.gridLocator;
        bind stationReportsPort.stationStatus = stationStatus;
        item pskSpots : PSKSpot[0..*] {
            doc /* The spots the band picture keeps ('CL-039-20'). The band picture owns them. */
        }
        attribute spotsWanted : String[0..2] {
            doc /* The callsigns whose spots the band picture asks PSK Reporter for ('CL-039-20').
                   The band picture owns it. */
        }
        attribute otherStationHearing : OtherStationHearing[0..1] {
            doc /* Whether the QSO's other station hears the station ('CL-039-20'); absent while
                   the spots are not used and while the QSO has no other station. The band picture
                   owns it. */
        }
        attribute feedCondition : FeedCondition {
            doc /* The state of PSK Reporter's feed of spots, as the pskSpots connection gives it
                   ('CL-039-27'); the band picture reads it over pskSpotsPort. */
        }
        bind feedCondition = pskSpotsPort.feedCondition;
        attribute senderRecords : SenderRecord[0..*] ordered {
            doc /* The other stations decoded that wait for the next send moment ('CL-039-28').
                   The band picture owns them. */
        }
        attribute receptionReportLost : Boolean {
            doc /* A reception report could not be sent ('CL-039-28'). The band picture owns it. */
        }
        attribute pskSpotLimits : PSKSpotLimits;
        attribute receptionReportLimits : ReceptionReportLimits;
        attribute eclipseMoments : String[1..*] ordered = (
            "2023-06-10T21:30:00Z", "2023-06-15T18:00:00Z", "2023-07-01T18:00:00Z",
            "2023-07-15T18:00:00Z", "2023-08-01T18:00:00Z", "2023-08-15T18:00:00Z",
            "2023-09-01T18:00:00Z", "2023-09-15T18:00:00Z", "2023-10-01T18:00:00Z",
            "2023-10-14T18:00:40Z", "2024-04-08T18:18:29Z", "2024-10-02T18:46:13Z",
            "2025-03-29T10:48:36Z", "2025-09-21T19:43:04Z", "2026-02-17T12:13:05Z",
            "2026-08-12T17:47:05Z", "2027-02-06T16:00:47Z", "2027-08-02T10:04:49Z",
            "2028-01-26T15:08:58Z", "2028-07-22T02:56:39Z", "2029-01-14T17:13:47Z",
            "2029-06-12T04:06:13Z", "2029-07-11T15:37:18Z", "2029-12-05T15:03:57Z",
            "2030-06-01T06:29:13Z", "2030-11-25T06:51:37Z") {
            doc /* The moments around which a callsign is reported again at once ('CL-039-28'),
                   as WSJT-X's eclipse.txt lists them. */
            @FollowsSource { reference = "WSJT-X at the behaviour baseline: eclipse.txt"; }
        }
        attribute pskSpotsInUse : Boolean {
            doc /* PSK Reporter's spots are read. The band picture owns it. */
        }
        attribute heardBy : String[0..*] {
            doc /* The callsigns at which a spot of the shack's callsign counts. The band picture
                   owns it. */
        }
        attribute heardByCount : Integer[0..1] {
            doc /* The number of callsigns in heardBy; absent while unknown ('CL-039-20'). The band
                   picture owns it. */
        }
        attribute sendingPSKSpots : String[0..*] {
            doc /* The callsigns that send spots to PSK Reporter, as far as the spots kept tell.
                   The band picture owns it. */
        }
        bind bandPicturePort.receiveReady = decodingPort.receiveReady;
        bind bandPicturePort.pskSpotsInUse = pskSpotsInUse;
        bind bandPicturePort.heardBy = heardBy;
        bind bandPicturePort.sendingPSKSpots = sendingPSKSpots;
        bind rxFrequencyPort.heardBy = heardBy;
        bind rxFrequencyPort.heardByCount = heardByCount;
        bind rxFrequencyPort.otherStationHearing = otherStationHearing;
        bind rxFrequencyPort.feedCondition = feedCondition;
        bind rxFrequencyPort.receptionReportLost = receptionReportLost;
        bind pskSpotsPort.spotsWanted = spotsWanted;
    }

    part def OtherStation;

    port def DecodedMessagePort {
        doc /* Written from the band picture's side: each decoded message it takes and the end of
               each period's decoding go out. Its readers use the conjugate. */
        out item decodedMessage : DecodedMessage;
        out item periodDecoded : PeriodDecoded;
    }

    port def StationReportsPort {
        doc /* Written from the band picture's side: each decoded message it takes, with its
               station's letter and OperatingMode, each change of the station's band and the
               station's status go out. The shack log uses the conjugate. */
        out item stationDecode : StationDecode;
        out item decodesCleared : DecodesCleared;
        out attribute stationStatus : StationStatus;
    }

    attribute def StationStatus {
        doc /* The values of a station that WSJT-X's Status carries and the station has: its
               letter, the dial frequency its slice actually has, its OperatingMode, the QSO's
               other station and his grid locator, the signal report the QSO sent last, whether
               Auto is on, whether it is on the air, whether receive decodes, the Rx and Tx
               offsets, the shack's callsign and grid locator, the special activity in force and
               the QSO's message to send. */
        attribute stationLetter : String;
        attribute dialFrequency : FrequencyValue[0..1];
        attribute operatingMode : OperatingMode;
        attribute otherCallsign : String[0..1];
        attribute otherGrid : String[0..1];
        attribute reportSent : QSOExchange[0..1];
        attribute autoOn : Boolean;
        attribute onAir : Boolean;
        attribute decoding : Boolean;
        attribute rxOffset : FrequencyValue;
        attribute txOffset : FrequencyValue;
        attribute callsign : String;
        attribute gridLocator : String;
        attribute activityInForce : Activity;
        attribute messageToSend : String[0..1];
    }

    item def StationDecode {
        doc /* A decoded message of a station, with the station's letter and the OperatingMode
               it was decoded in. */
        attribute stationLetter : String;
        attribute operatingMode : OperatingMode;
        ref item decodedMessage : DecodedMessage;
    }

    item def DecodesCleared {
        doc /* A station's band changed: the decoded messages it gave before are of another
               band. */
        attribute stationLetter : String;
    }

    port def RxFrequencyPort {
        doc /* Written from the band picture's side: each decoded message receive marks for Rx
               Frequency, each new source, who hears the station and how many, whether the QSO's
               other station hears it, the state of PSK Reporter's feed and a reception report
               lost go out. Rx Frequency uses the conjugate. */
        out item decodedMessage : DecodedMessage;
        out item newSource : NewSource {
            doc /* Each NewSource of receive. */
        }
        out attribute heardBy : String[0..*];
        out attribute heardByCount : Integer[0..1];
        out attribute otherStationHearing : OtherStationHearing[0..1];
        out attribute feedCondition : FeedCondition;
        out attribute receptionReportLost : Boolean;
    }

    port def PSKSpotsPort {
        doc /* Written from PSK Reporter's side: each spot and the state of the feed go out; the
               callsigns whose spots the band picture wants come in. The band picture uses the
               conjugate. */
        out item pskSpot : PSKSpot;
        out attribute feedCondition : FeedCondition;
        in attribute spotsWanted : String[0..2];
    }

    port def ReceptionReportPort {
        doc /* Written from the band picture's side: each reception report goes out. PSK Reporter
               uses the conjugate. */
        out item receptionReport : ReceptionReport;
    }

    item def PSKSpot {
        doc /* One spot of PSK Reporter: the heard callsign, the receiver, the OperatingMode and
               the band where it gives them, when it was sent and its SNR. It is read from one JSON
               object, each feature from the key its doc names; every other key is not read. A
               payload that does not give heardCallsign, receiver and sentSeconds as their docs say
               is no PSKSpot. A whole number is a number without a fraction, however JSON writes it,
               such as 12.0. */
        @CoderChoice { what = "a whole number written with a point or an exponent is taken"; }
        @FollowsSource {
            reference = "PSK Reporter MQTT feed (mqtt.pskreporter.info), the JSON payload of "
                + "pskr/filter/v2";
        }
        attribute heardCallsign : String {
            doc /* From sc, a text of 1 to PSKSpotLimits::maxFieldLength characters, taken in
                   capital letters. */
        }
        attribute receiver : String {
            doc /* From rc, a text of 1 to PSKSpotLimits::maxFieldLength characters, taken in
                   capital letters. */
        }
        attribute operatingMode : OperatingMode[0..1] {
            doc /* From md, taken in capital letters: FT8 or FT4; absent for anything else. */
        }
        attribute band : String[0..1] {
            doc /* From b, a text, taken in small letters; absent without a text. */
        }
        attribute sentSeconds : Integer {
            doc /* When it was sent, in seconds of UTC: from t_tx, or from t where the payload has
                   no t_tx, a whole number. */
        }
        attribute snrDb : Integer[0..1] {
            doc /* From rp, a whole number from -99 to 99; absent for anything else. */
        }
        assert constraint snrRange { snrDb == null or (snrDb >= -99 and snrDb <= 99) }
    }

    attribute def OtherStationHearing {
        doc /* Whether the QSO's other station hears the station: heard with the time and the SNR
               of the newest spot, no, not reporting, or unknown. */
        attribute callsign : String;
        attribute condition : HearingCondition;
        attribute spotSeconds : Integer[0..1];
        attribute snrDb : Integer[0..1];
    }

    enum def HearingCondition {
        enum heard;
        enum no;
        enum notReporting;
        enum unknown;
    }

    enum def FeedCondition {
        doc /* The state of PSK Reporter's feed of spots. */
        enum off;
        enum connecting;
        enum connected;
        enum error;
    }

    attribute def PSKSpotLimits {
        doc /* The limits of the spots the band picture keeps. */
        attribute heardWindowSeconds : Integer = 600;
        attribute heardMax : Integer = 256;
        attribute maxFieldLength : Integer = 16;
    }

    item def ReceptionReport {
        doc /* One report to PSK Reporter: the receiver, the shack, and the other stations it
               decoded. An absent grid locator goes out as an empty text. */
        attribute receiverCallsign : String;
        attribute receiverGrid : String[0..1];
        attribute decodingSoftware : String {
            doc /* "wsjt-rust", a space and the program's version. */
        }
        attribute antennaInformation : String = "" {
            doc /* Empty, as WSJT-X's without a description of the station. */
        }
        attribute rigInformation : String {
            doc /* The model of the radio the settings name (RadioChoice::model); "No CAT control"
                   while they name none. */
        }
        attribute templates : Boolean {
            doc /* It carries PSK Reporter's templates ('CL-039-28'). */
        }
        attribute senders : SenderRecord[0..*] ordered;
    }

    attribute def SenderRecord {
        doc /* One other station decoded, as it is reported to PSK Reporter. */
        attribute callsign : String;
        attribute grid : String[0..1];
        attribute frequencyHz : Integer;
        attribute snrDb : Integer;
        attribute operatingMode : OperatingMode;
        attribute flowStartSeconds : Integer {
            doc /* The start of its period, in whole seconds of the shack time, rounded down. */
        }
    }

    attribute def ReceptionReportLimits {
        doc /* The limits of the reports to PSK Reporter, as WSJT-X's. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Network/PSKReporter.cpp, its send "
                + "interval, its spot cache, its limit above 49 MHz, its eclipse window, its "
                + "flushing and its descriptor timer; widgets/mainwindow.cpp, the waits after a "
                + "change of the dial (applyOperatingFrequencyTransition, displayDialFrequency, "
                + "okToPost)";
        }
        attribute sendSeconds : Integer = 121;
        attribute repeatSeconds : Integer = 300;
        attribute limitAboveHz : Integer = 49000000;
        attribute eclipseHours : Integer = 6;
        attribute waitingMax : Integer = 2048;
        attribute flushSendMoments : Integer = 125;
        attribute templateSendMoments : Integer = 3;
        attribute templateSeconds : Integer = 3600;
        attribute dialSettleFt8Seconds : Integer = 12;
        attribute dialSettleFt4Seconds : Integer = 6;
        attribute dialTakenFt8Ms : Integer = 9000;
        attribute dialTakenFt4Ms : Integer = 4500;
    }

    port def BandPicturePort {
        doc /* Written from the band picture's side: each decoded message it takes, the end of each
               period's decoding, a new source, receive's readiness, who hears the station and who
               sends spots go out. Ranking uses the conjugate. */
        out item decodedMessage : DecodedMessage;
        out item periodDecoded : PeriodDecoded;
        out item newSource : NewSource;
        out attribute receiveReady : Boolean;
        out attribute pskSpotsInUse : Boolean;
        out attribute heardBy : String[0..*];
        out attribute sendingPSKSpots : String[0..*];
    }

    attribute def KeptMessages {
        doc /* The limits of the decoded messages the band picture keeps. */
        attribute maximumKept : Integer = 2048;
        attribute minimumKept : Integer = 1024;
    }

    item def Message {
        attribute content : String;
        attribute frequency : FrequencyValue;
        attribute periodStartMs : Integer;
        attribute snrDb : Integer[0..1];
    }

    item def DecodedMessage :> Message {
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.1.4"; }
        attribute :>> snrDb : Integer[1];
        attribute dt : Real;
        attribute aPriori : Integer[0..1];
        attribute lowConfidence : Boolean;
        attribute family : MessageFamily[0..1];
        attribute fields : PayloadFields[0..1];
        attribute messageNumber : Integer;
        attribute forRxFrequency : Boolean {
            doc /* The message shows in Rx Frequency. Receive marks it ('CL-007-17'). */
        }
        assert constraint aPrioriRange { aPriori == null or (aPriori >= 1 and aPriori <= 8) }
    }

    enum def MessageFamily {
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 1.1"; }
        enum freeText {
            doc /* Free text, 0.0. */
        }
        enum dxpedition {
            doc /* The DXpedition message, 0.1. */
        }
        enum fieldDay {
            doc /* The ARRL Field Day message, 0.3 and 0.4. */
        }
        enum telemetry {
            doc /* Telemetry, 0.5. */
        }
        enum wspr {
            doc /* WSPR, 0.6. */
        }
        enum 'standard';
        enum portable {
            doc /* A standard message with /P, 2. */
        }
        enum rttyRoundup {
            doc /* The RTTY Roundup message, 3. */
        }
        enum nonstandard {
            doc /* A message with a nonstandard callsign, 4. */
        }
        enum euVHF {
            doc /* The EU VHF message, 5. */
        }
    }

    attribute def PayloadFields {
        doc /* The fields of a decoded message, each the value of its word in the text. */
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 1.5, 1.6.5"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    attribute def FreeTextFields :> PayloadFields {
        doc /* The fields of the family freeText: its text. */
        attribute value : String;
    }

    attribute def TelemetryFields :> PayloadFields {
        doc /* The fields of the family telemetry: its hexadecimal digits. */
        attribute value : String;
    }

    attribute def StandardFields :> PayloadFields {
        doc /* The fields of the families standard and portable: to, from, R and the QSO exchange.
               */
        attribute toCallsign : CallsignField;
        attribute fromCallsign : CallsignField;
        attribute ack : Boolean;
        attribute exchange : QSOExchange;
    }

    attribute def RTTYRoundupFields :> PayloadFields {
        doc /* The fields of the family rttyRoundup: TU, to, from, R, the RST and the QSO exchange.
               */
        attribute tu : Boolean;
        attribute toCallsign : CallsignField;
        attribute fromCallsign : CallsignField;
        attribute ack : Boolean;
        attribute rst : Integer;
        attribute exchange : QSOExchange;
        assert constraint rstRange { rst >= 529 and rst <= 599 and rst % 10 == 9 }
    }

    attribute def DXpeditionFields :> PayloadFields {
        doc /* The fields of the family dxpedition: the callsign that gets RR73, the one that gets
               the signal report, the Fox's hashed callsign and the signal report. */
        attribute firstCallsign : CallsignField;
        attribute secondCallsign : CallsignField;
        attribute hashedCallsign : CallsignField;
        attribute reportDb : Integer;
        assert constraint reportDbRange { reportDb >= -30 and reportDb <= 32 }
    }

    attribute def FieldDayFields :> PayloadFields {
        doc /* The fields of the family fieldDay: to, from, R, the transmitters, the class and the
               section. */
        attribute toCallsign : CallsignField;
        attribute fromCallsign : CallsignField;
        attribute ack : Boolean;
        attribute transmitters : Integer;
        attribute 'class' : String;
        attribute section : String;
        assert constraint transmittersRange { transmitters >= 1 and transmitters <= 32 }
    }

    attribute def NonstandardFields :> PayloadFields {
        doc /* The fields of the family nonstandard: a full callsign, a hashed one, and RRR, RR73 or
               73. With cq the text has no word for the hashed one: it is the 12-bit hash the
               message carries, looked up like any other ('CL-007-09'). */
        attribute fullCallsign : CallsignField;
        attribute hashedCallsign : CallsignField;
        attribute hashSecond : Boolean;
        attribute cq : Boolean;
        attribute rogerWord : String;
    }

    attribute def EuVHFFields :> PayloadFields {
        doc /* The fields of the family euVHF: to, from, R, the RS, the contest serial and the grid
               locator. */
        attribute toCallsign : CallsignField;
        attribute fromCallsign : CallsignField;
        attribute ack : Boolean;
        attribute rs : Integer;
        attribute contestSerial : Integer;
        attribute locator : String;
        assert constraint euVHFRange {
            rs >= 52 and rs <= 59 and contestSerial >= 1 and contestSerial <= 2047
        }
    }

    attribute def CallsignField {
        doc /* One callsign field of a message: a callsign, a token, a hashed callsign, or a
               callsign number with no callsign assigned (Protocol.md 1.3.2, 532444 to 2063591). A
               hashed callsign has its hashBits and hashValue. A number with no callsign assigned
               is isHash with no hashBits, no hashValue and no text, since it carries no hash. */
        attribute callsignKind : CallsignFieldKind;
        attribute text : String[0..1];
        attribute hashBits : Integer[0..1];
        attribute hashValue : Integer[0..1];
    }

    enum def CallsignFieldKind {
        doc /* What a callsign field holds. */
        enum isCallsign;
        enum isToken;
        enum isHash;
    }

    connection def ReceptionReportLink :> UDP {
        doc /* A band picture's reception reports to PSK Reporter, carried by UDP to PSK Reporter's
               collector, each ReceptionReport one datagram in the IPFIX form PSK Reporter takes:
               the templates 0x50e2 and 0x50e3, the fields, their limits of length and the padding
               as WSJT-X writes them, with a header of the export time, the sequence number and the
               observation domain ('CL-039-28'). */
        @FollowsSource {
            reference = "PSK Reporter, pskreporter.info/pskdev.html; WSJT-X at the behaviour "
                + "baseline: Network/PSKReporterIPFIX.cpp, Network/PSKReporter.hpp";
        }
        end bandPicture : ReceptionReportPort :>> shackSide;
        end pskReporter : ~ReceptionReportPort :>> farSide;
        attribute collectorHost : String = "report.pskreporter.info";
        attribute collectorPort : Integer = 4739;
        attribute maxPayloadBytes : Integer = 952 {
            doc /* The most bytes of one ReceptionReport, the payload of its UDP datagram. */
        }
    }

    connection def PSKSpotLink :> MQTT {
        doc /* PSK Reporter's spots to a band picture, carried by MQTT from PSK Reporter's broker in
               one session for each band picture; the callsigns whose spots the band picture wants
               go back as its subscriptions. */
        end pskReporter : PSKSpotsPort :>> farSide;
        end bandPicture : ~PSKSpotsPort :>> shackSide;
        attribute feedSession : FeedSession;
    }

    attribute def FeedSession {
        doc /* PSK Reporter's own broker, the waits of an attempt and of a session, and the size
               of a packet the pskSpots connection takes. */
        attribute brokerHost : String = "mqtt.pskreporter.info";
        attribute brokerPort : Integer = 1884;
        attribute stepWaitSeconds : Integer = 10;
        attribute keepAliveSeconds : Integer = 60;
        attribute maxPacketBytes : Integer = 4096 {
            doc /* The longest packet taken, by its Remaining Length (MQTT 3.1.1, 2.2.3). */
        }
        attribute firstRetrySeconds : Integer = 5;
        attribute maxRetrySeconds : Integer = 300;
        attribute stableSessionSeconds : Integer = 60;
    }
}
