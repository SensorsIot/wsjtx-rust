package WsjtRustRanking {
    doc /* Ranking. */
    private import ScalarValues::*;
    private import WstxMarks::*;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustSettings::OperatingStrategy;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustSettings::Continent;
    private import WsjtRustSettings::OperatorAlertSound;
    private import WsjtRustBandPicture::BandPicturePort;
    private import WsjtRustBandPicture::DecodedMessage;
    private import WsjtRustReceive::PeriodDecoded;
    private import WsjtRustQSO::QSO::Activity;
    private import WsjtRustQSO::KeptCallsign;
    private import WsjtRustShackLog::WorkedBeforePort;

    part def Ranking {
        @ImplementedIn {
            module = "crates/ranking/src/lib.rs; crates/ranking/src/band_picture.rs; "
                + "crates/ranking/src/callsign.rs; crates/ranking/src/contest.rs; "
                + "crates/ranking/src/country.rs; crates/ranking/src/evaluate.rs; "
                + "crates/ranking/src/geo.rs; crates/ranking/src/part.rs; "
                + "crates/ranking/src/qso.rs; crates/ranking/src/receive.rs; "
                + "crates/ranking/src/seams.rs; crates/ranking/src/sets.rs; "
                + "crates/ranking/src/settings.rs; crates/ranking/src/shack_log.rs; "
                + "crates/ranking/src/types.rs; crates/ranking/src/worked.rs";
        }
        port settingsPort : ~SettingsPort;
        port bandPicturePort : ~BandPicturePort;
        port workedBeforePort : ~WorkedBeforePort;
        port rankedListPort : RankedListPort;
        port rankingPort : RankingPort;
        port rxFrequencyRankingPort : RankedMessagePort;

        attribute selectedStrategy : OperatingStrategy;
        attribute band : String[0..1];
        attribute operatingMode : OperatingMode;
        attribute activityInForce : Activity;
        attribute autoOn : Boolean;
        attribute otherCallsign : String[0..1] {
            doc /* The other station of the station's QSO, by which ranking knows the end of a QSO
                   with him ('CL-097-15'). The QSO owns it. */
        }
        attribute keptCallsigns : KeptCallsign[0..*] {
            doc /* The other stations whose unlogged QSO can go on ('CL-010-34') or whose repeat
                   after a logged QSO can be answered ('CL-010-42'). By them ranking knows whether
                   such a message calls the station, and at the end of a QSO whether it ended logged
                   ('CL-097-02'). The QSO owns it. */
        }

        attribute ignoreList : String[0..*] ordered {
            doc /* The entries of the stations ranking gives no rank, in the order they were put
                   on, at most rankingLimits::ignoreListMax. Ranking owns it. */
        }
        attribute retryPauses : RetryPause[0..*] {
            doc /* The retry pauses that run ('CL-097-15'). Ranking owns them; the controls show
                   them. */
        }
        attribute ownContinent : Continent[0..1] {
            doc /* The station's continent; absent while unknown. Ranking owns it. */
        }
        attribute operatorAlertHistory : OperatorAlertEntry[0..*] ordered {
            doc /* The latest OperatorAlerts, oldest first. Ranking owns it. */
        }
        attribute contestCount : ContestTally[0..1] {
            doc /* The count of the selected contest since its selection; absent without one.
                   Ranking owns it. */
        }
        attribute rankingLimits : RankingLimits;
        attribute qsoValueOrder : QSOValueOrder;
        bind rankingPort.ignoreList = ignoreList;
        bind rankingPort.ownContinent = ownContinent;
        bind rankingPort.operatorAlertHistory = operatorAlertHistory;
    }

    port def RankedListPort {
        doc /* Written from ranking's side: the RankedList of each period goes out. The QSO and Auto
               use the conjugate. */
        out item rankedList : RankedList;
    }

    port def RankedMessagePort {
        doc /* Written from ranking's side: each RankedMessage goes out. Rx Frequency uses the
               conjugate. */
        out item rankedMessage : RankedMessage;
    }

    port def RankingPort {
        doc /* Written from ranking's side: each RankedMessage, the RankedList of each period, the
               ignore list, the station's continent and the alert history go out; changes of the
               ignore list and the clearing of the alerts come in, and a refusal goes out, naming
               the request it refuses (request). Band Activity uses the conjugate. */
        out item rankedList : RankedList;
        out item rankedMessage : RankedMessage;
        out attribute ignoreList : String[0..*] ordered;
        out attribute ownContinent : Continent[0..1];
        out attribute operatorAlertHistory : OperatorAlertEntry[0..*] ordered;
        in item ignoreCommand : IgnoreCommand;
        in item clearIgnoreList : ClearIgnoreList;
        in item clearOperatorAlerts : ClearOperatorAlerts;
        out item rankingRefused : RankingRefused;
    }

    item def RankedList {
        doc /* The RankedMessages of one period in ranking's order. */
        ref item periodDecoded : PeriodDecoded;
        item rankedMessages : RankedMessage[0..*] ordered;
        attribute offBand : Boolean {
            doc /* The station is off the bands of the contest selected, else of its operating
                   strategy ('CL-039-02'). */
        }
        attribute tally : ContestTally[0..1] {
            doc /* The contest's count; absent without one. */
        }
    }

    item def RankedMessage {
        doc /* One decoded message as ranking treats it: its rank, the tip, its highlight and its
               facts. */
        ref item decodedMessage : DecodedMessage;
        attribute dxpeditionAddressee : DXpeditionAddressee[0..1] {
            doc /* Of a DXpedition message, which of its two RankedMessages this is; absent for
                   every other decoded message. */
        }
        attribute rank : Integer[0..1] {
            doc /* The place among the ranked, from 0; absent for one not ranked. */
        }
        attribute resultKind : RankingResultKind[0..1] {
            doc /* Present exactly when rank is; so a result whose rank the contest's rankingKeys
                   take, and every other result without a rank, have none. */
            @CoderChoice { what = "when a RankedMessage has a kind"; }
        }
        attribute grey : Boolean {
            doc /* The message is shown grey, a CQ left to others ('CL-039-03', 'CL-055-02'). */
        }
        attribute why : String[0..1] {
            doc /* The tip: why it has its rank or has none; absent, it has no tip. */
        }
        attribute contestResult : ContestRankingResult[0..1];
        attribute dxccEntity : DisplayedDXCCEntity[0..1];
        attribute gridDistance : GridDistance[0..1] {
            doc /* The distance and the azimuth to the grid locator of its message; absent
                   without one and while the shack has no grid locator. */
        }
        attribute gridSquare : String[0..1] {
            doc /* Where its other station is ('CL-055-02'); absent while unknown. */
        }
        attribute flags : NotWorkedBeforeFlag[0..12];
        attribute callsignStanding : WorkedBeforeResult[0..1];
        attribute highlight : String[0..1] {
            doc /* The background colour of its row ('CL-055-07'), of the form of
                   WsjtRustSettings::HighlightEntry::background; absent for none. */
        }
    }

    enum def DXpeditionAddressee {
        doc /* The callsign of a DXpedition message a RankedMessage goes to: the first, with RR73;
               the second, with the signal report. */
        enum firstCallsign;
        enum secondCallsign;
    }

    enum def RankingResultKind {
        doc /* A station that calls the station, also a wanted one; a wanted station; every other
               ranked one. */
        enum callsOwnCallsign;
        enum wanted;
        enum candidate;
    }

    attribute def RetryPause {
        doc /* A station that has no rank on a band and in an OperatingMode before the end, in ms
               of UTC, unless he calls the station ('CL-097-15'); the band absent while it was
               unknown. */
        attribute otherCallsign : String;
        attribute band : String[0..1];
        attribute operatingMode : OperatingMode;
        attribute endMs : Integer;
    }

    attribute def ContestRankingResult {
        doc /* Whether a QSO would be a duplicate QSO, whether it brings a new Multiplier, and its
               points, absent while unknown. */
        attribute duplicateQSO : Boolean;
        attribute newMultiplier : Boolean;
        attribute points : Integer[0..1];
    }

    attribute def ContestTally {
        doc /* The count of a contest's QSOs: the QSOs counted, the Multipliers, the points and
               the score. */
        attribute qsos : Integer;
        attribute multipliers : Integer;
        attribute points : Integer;
        attribute score : Integer;
    }

    enum def NotWorkedBeforeFlag {
        doc /* The WorkedBeforeThings of a station that a flag can name as not WorkedBefore, each
               ever and, with the ending Band, on the band ('CL-055-02'). */
        enum notWorkedBeforeCallsign;
        enum notWorkedBeforeCallsignBand;
        enum notWorkedBeforeGrid;
        enum notWorkedBeforeGridBand;
        enum notWorkedBeforeDXCCEntity;
        enum notWorkedBeforeDXCCEntityBand;
        enum notWorkedBeforeContinent;
        enum notWorkedBeforeContinentBand;
        enum notWorkedBeforeCQZone;
        enum notWorkedBeforeCQZoneBand;
        enum notWorkedBeforeItuZone;
        enum notWorkedBeforeItuZoneBand;
    }

    attribute def DisplayedDXCCEntity {
        doc /* A station's DXCCEntity as Band Activity shows it, with the distance to it. */
        attribute shownName : String;
        attribute continent : Continent;
        attribute cqZone : Integer;
        attribute ituZone : Integer;
        attribute km : Integer[0..1] {
            doc /* Absent while the shack has no grid locator. */
        }
        attribute miles : Integer[0..1] {
            doc /* The distance in whole miles while the setting distanceInMiles is on; absent
                   otherwise and while km is. */
        }
    }

    attribute def GridDistance {
        doc /* The distance and the azimuth from the shack's grid locator to a station's. */
        attribute km : Integer;
        attribute azimuthDeg : Integer;
        attribute miles : Integer[0..1] {
            doc /* The distance in whole miles while the setting distanceInMiles is on; absent
                   otherwise. */
        }
    }

    attribute def WhyText {
        doc /* The fixed texts of a why, each exactly as written; joiner is a middle dot with a
               space on each side, notFor holds an em dash. */
        attribute ownMessage : String = "my own message";
        attribute unknownBand : String = "band unknown";
        attribute bandNotInOperatingStrategy : String = "band not in the strategy";
        attribute bandNotInContest : String = "band not in the contest";
        attribute callsignGuard : String = "callsign guard";
        attribute notCQ : String = "not a CQ";
        attribute regionText : String = "region";
        attribute belowMinSnr : String = "below min SNR";
        attribute notNew : String = "not new";
        attribute worked : String = "worked on this band";
        attribute dxccEntityList : String = "country list";
        attribute stateList : String = "state list";
        attribute cqDirective : String = "CQ target";
        attribute callsOwnCallsignText : String = "calls my call";
        attribute cannotBeCalled : String = "cannot be called";
        attribute retryPauseText : String = "retry pause";
        attribute duplicateQSOText : String = "dupe";
        attribute newMultiplierText : String = "new multiplier";
        attribute wantedText : String = "wanted (";
        attribute pointsText : String = " points";
        attribute joiner : String = " · ";
        attribute mostWantedMark : String = " · Most Wanted #";
        attribute notFor : String = " — not for ";
        attribute thisStation : String = "this station";
        attribute ignoredText : String = " is ignored (ignore list)";
        attribute ignoredBy : String = " is ignored (ignore list: ";
        attribute cqPrefix : String = "CQ ";
        attribute close : String = ")";
        attribute noOtherStation : String = "names no other station";
        attribute newText : String = "new ";
        attribute thingSeparator : String = ", ";
        attribute onText : String = " on ";
    }

    attribute def WorkedBeforeThingNames {
        doc /* The name of each WorkedBeforeThing in a candidate's why ('CL-097-02'), one feature
               for each literal. */
        attribute dxcc : String = "DXCC";
        attribute callsignKey : String = "call";
        attribute gridKey : String = "grid";
        attribute cqZone : String = "CQ zone";
        attribute ituZone : String = "ITU zone";
        attribute continent : String = "continent";
        attribute prefix : String = "prefix";
    }

    attribute def OperatingModeNames {
        doc /* The name of each OperatingMode in a candidate's why ('CL-097-02'). */
        attribute ft8 : String = "FT8";
        attribute ft4 : String = "FT4";
    }

    attribute def OperatorAlertEntry {
        doc /* One OperatorAlert as recorded. */
        attribute id : Integer {
            doc /* 1 for the first since the shack's start, one higher for each. */
        }
        attribute periodStartMs : Integer;
        attribute callsign : String;
        attribute messageText : String;
        attribute selectionName : String {
            doc /* The name of the contest selected, else of the station's operating strategy. */
        }
        attribute band : String[0..1];
        attribute operatingMode : OperatingMode;
        attribute callsOwnStation : Boolean {
            doc /* A ring: the message calls the station. */
        }
        attribute snrDb : Integer;
        attribute dxccEntityName : String[0..1];
        attribute sound : OperatorAlertSound[0..1];
    }

    attribute def RankingLimits {
        doc /* The bounds of what ranking keeps. */
        attribute ignoreListMax : Integer = 20;
        attribute operatorAlertHistoryMax : Integer = 100;
        attribute operatorAlertDedupeMinutes : Integer = 10;
    }

    attribute def QSOValueOrder {
        doc /* The figures of the order: the SNR buckets in dB and the earth's radius in km. */
        attribute snrBucketUpperDb : Integer = 0;
        attribute snrBucketLowerDb : Integer = -10;
        attribute earthRadiusKm : Integer = 6371;
    }

    abstract item def RankingRequest {
        doc /* A request of ranking, which ranking may refuse. */
    }

    item def IgnoreCommand :> RankingRequest {
        doc /* Put an entry on the ignore list, or with ignore false take it off. */
        attribute ignoreEntry : String;
        attribute ignore : Boolean;
    }

    item def ClearIgnoreList :> RankingRequest {
        doc /* Take every entry off the ignore list. */
    }

    item def ClearOperatorAlerts :> RankingRequest {
        doc /* Empty the history of OperatorAlerts. */
    }

    item def RankingRefused {
        doc /* A request ranking does not carry out, with its reason. */
        ref item request : RankingRequest;
        attribute refusalReason : RankingRefusalReason;
    }

    enum def RankingRefusalReason {
        doc /* Auto is on; the entry has not the form of an entry of the ignore list; the ignore
               list holds its maximum. */
        enum autoIsOn;
        enum invalidEntry;
        enum ignoreListFull;
    }

    attribute def Standing {
        doc /* Whether a key is worked, and whether confirmed; never confirmed without worked. */
        attribute worked : Boolean;
        attribute confirmed : Boolean;
    }

    enum def WorkedBeforeResult {
        doc /* A callsign against a band and an OperatingMode: not worked; worked, but not on
               this band in this OperatingMode; worked on this band in this OperatingMode. */
        enum notWorked;
        enum workedOtherBandOrOperatingMode;
        enum workedThisBandAndOperatingMode;
    }
}
