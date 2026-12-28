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
        attribute stationStatus : StationStatus;
        bind stationStatus.stationLetter = stationLetter;
        bind stationStatus.operatingMode = operatingMode;
        bind stationStatus.dialFrequency = dialFrequency;
        bind stationStatus.otherCallsign = otherCallsign;
        bind stationStatus.callsign = settingsPort.callsign;
        bind stationStatus.gridLocator = settingsPort.gridLocator;
        bind stationReportsPort.stationStatus = stationStatus;
        attribute spotsWanted : String[0..2] {
            doc /* The callsigns whose spots the band picture asks PSK Reporter for ('CL-039-20').
                   The band picture owns it. */
        }
        attribute otherStationHearing : OtherStationHearing[0..1];
        attribute feedCondition : FeedCondition;
        bind feedCondition = pskSpotsPort.feedCondition;
        attribute receptionReportLost : Boolean;
        attribute pskSpotLimits : PSKSpotLimits;
        attribute receptionReportLimits : ReceptionReportLimits;
        attribute pskSpotsInUse : Boolean;
        attribute heardBy : String[0..*];
        attribute heardByCount : Integer[0..1];
        attribute heardByReceivers : SpotReceiver[0..*] {
            doc /* The receivers of heardBy ('CL-039-20'). The band picture owns it; Band Activity
                   is bound to it. */
        }
        attribute sendingPSKSpots : String[0..*];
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
        out item decodedMessage : DecodedMessage;
        out item periodDecoded : PeriodDecoded;
    }

    port def StationReportsPort {
        out item stationDecode : StationDecode;
        out item decodesCleared : DecodesCleared;
        out attribute stationStatus : StationStatus;
    }

    attribute def StationStatus {
        doc /* The station's part of the external log's Status ('CL-040-07'). */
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
        out item decodedMessage : DecodedMessage;
        out item newSource : NewSource;
        out attribute heardBy : String[0..*];
        out attribute heardByCount : Integer[0..1];
        out attribute otherStationHearing : OtherStationHearing[0..1];
        out attribute feedCondition : FeedCondition;
        out attribute receptionReportLost : Boolean;
    }

    port def PSKSpotsPort {
        out item pskSpot : PSKSpot;
        out attribute feedCondition : FeedCondition;
        in attribute spotsWanted : String[0..2];
    }

    port def ReceptionReportPort {
        out item receptionReport : ReceptionReport;
    }

    item def PSKSpot {
        doc /* A spot requires sc, rc and a whole UTC timestamp in one JSON object.
               A whole number is a number without a fraction, however JSON writes it,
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
        attribute receiverGridSquare : String[0..1] {
            doc /* From rl: its first four characters, taken in capital letters, two letters A to R
                   and two digits; absent for anything else. */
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

    attribute def SpotReceiver {
        doc /* A receiver that heard the station, with the grid square, the time and the SNR of its
               newest counting spot. */
        attribute callsign : String;
        attribute gridSquare : String[0..1];
        attribute spotSeconds : Integer;
        attribute snrDb : Integer[0..1];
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
            doc /* It carries PSK Reporter's templates. */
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
        doc /* The delays after a change of the dial, which receive takes too ('CL-039-28'). */
        attribute dialTakenFt8Ms : Integer = 9000;
        attribute dialTakenFt4Ms : Integer = 4500;
    }

    port def BandPicturePort {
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
        attribute value : String;
    }

    attribute def TelemetryFields :> PayloadFields {
        attribute value : String;
    }

    attribute def StandardFields :> PayloadFields {
        doc /* The standard and portable families. */
        attribute toCallsign : CallsignField;
        attribute fromCallsign : CallsignField;
        attribute ack : Boolean;
        attribute exchange : QSOExchange;
    }

    attribute def RTTYRoundupFields :> PayloadFields {
        attribute tu : Boolean;
        attribute toCallsign : CallsignField;
        attribute fromCallsign : CallsignField;
        attribute ack : Boolean;
        attribute rst : Integer;
        attribute exchange : QSOExchange;
        assert constraint rstRange { rst >= 529 and rst <= 599 and rst % 10 == 9 }
    }

    attribute def DXpeditionFields :> PayloadFields {
        attribute firstCallsign : CallsignField;
        attribute secondCallsign : CallsignField;
        attribute hashedCallsign : CallsignField;
        attribute reportDb : Integer;
        assert constraint reportDbRange { reportDb >= -30 and reportDb <= 32 }
    }

    attribute def FieldDayFields :> PayloadFields {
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
        doc /* Each reception report goes to PSK Reporter as one IPFIX datagram with the
               receiver and sender records defined by templates 0x50e2 and 0x50e3. */
        @FollowsSource {
            reference = "PSK Reporter, pskreporter.info/pskdev.html; WSJT-X at the behaviour "
                + "baseline: Network/PSKReporterIPFIX.cpp, Network/PSKReporter.hpp";
        }
        end bandPicture : ReceptionReportPort :>> shackSide;
        end pskReporter : ~ReceptionReportPort :>> farSide;
        attribute collectorHost : String = "report.pskreporter.info";
        attribute collectorPort : Integer = 4739;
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
        doc /* PSK Reporter's own broker. */
        attribute brokerHost : String = "mqtt.pskreporter.info";
        attribute brokerPort : Integer = 1884;
    }
}
