package WsjtRustRanking {
    doc /* Ranking. */
    private import ScalarValues::*;
    private import WstxMarks::*;
    private import WsjtRustSettings::SettingsPort;
    private import WsjtRustSettings::OperatingStrategy;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustSettings::Continent;
    private import WsjtRustSettings::HighlightClass;
    private import WsjtRustSettings::OperatorAlertSound;
    private import WsjtRustBandPicture::BandPicturePort;
    private import WsjtRustBandPicture::DecodedMessage;
    private import WsjtRustReceive::PeriodDecoded;
    private import WsjtRustQSO::QSO::Activity;
    private import WsjtRustQSO::WaitingCaller;
    private import WsjtRustQSO::Leaving;
    private import WsjtRustShackLog::WorkedBeforePort;
    private import WsjtRustShackLog::StationLoggedLast;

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
        port waterfallRankingPort : RankedMessagePort {
            @BuildStatus { build = BuildProgress::built; }
        }

        attribute selectedStrategy : OperatingStrategy;
        attribute band : String[0..1];
        attribute operatingMode : OperatingMode;
        attribute activityInForce : Activity;
        attribute autoOn : Boolean;
        attribute otherCallsign : String[0..1] {
            doc /* The QSO gives the current station so ranking can recognise the end of a QSO
                   ('CL-039-02', 'CL-097-15'). */
        }
        attribute left : Leaving[0..1] {
            doc /* The QSO gives the station given up or halted last and the reason, which decides
                   whether a RetryPause starts ('CL-097-15'). */
            @BuildStatus { build = BuildProgress::partlyBuilt; }
        }
        ref item waitingCallers : WaitingCaller[0..*] {
            doc /* The QSO gives the stations that wait for an answer ('CL-039-40'). */
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute stationLoggedLast : StationLoggedLast[0..1] {
            doc /* The shack log's value, as the QSO receives it ('CL-010-51'). No rule of the
                   ranking uses it. */
            @BuildStatus { build = BuildProgress::built; }
        }

        attribute ignoreList : String[0..*] ordered {
            doc /* The station's entries in order of addition: each a callsign, a pattern of
                   callsigns by the rules of WantedEntry or a DXCCEntity. Ranking owns the list and
                   changes it by 'CL-042-02'; the station keeps it in its StationRecord
                   ('CL-045-01').
                   For this list alone, DXCCEntities of the CountryFile with the same dxccNumber
                   are one DXCCEntity; one without a number stands for itself. It stands on the
                   list once, under the shortest shownName among them, of equally short ones the
                   first in the CountryFile: "Turkey" for "Turkey" and "AS Turkey". An addition or
                   a removal may name it by any of these shownNames, in small letters or capitals.
                   A text that is such a shownName means the DXCCEntity, not a callsign. */
        }
        attribute retryPauses : RetryPause[0..*] {
            doc /* The running pauses, which the controls read ('CL-097-15'). */
        }
        attribute ownContinent : Continent[0..1] {
            doc /* Absent while unknown. */
        }
        attribute operatorAlertHistory : OperatorAlertEntry[0..*] ordered {
            doc /* The latest OperatorAlerts, oldest first. */
        }
        bind rankingPort.ignoreList = ignoreList;
        bind rankingPort.ownContinent = ownContinent;
        bind rankingPort.operatorAlertHistory = operatorAlertHistory;
    }

    port def RankedListPort {
        doc /* The QSO and Auto receive the period's order here. */
        out item rankedList : RankedList;
    }

    port def RankedMessagePort {
        doc /* Rx Frequency and the waterfall receive individual messages here. */
        out item rankedMessage : RankedMessage;
    }

    port def RankingPort {
        doc /* Band Activity receives the same order as the QSO and Auto. It also receives
               individual messages, reads the station's lists and continent and requests changes. */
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
        doc /* The RankedMessages of one period and of the callers of 'CL-039-40', also those heard
               earlier, in the order of 'FR-066'. */
        ref item periodDecoded : PeriodDecoded;
        item rankedMessages : RankedMessage[0..*] ordered;
        attribute offBand : Boolean {
            doc /* True exactly under a contest whose bands do not hold the station's band, an
                   unknown band included ('CL-063-04'). */
        }
        attribute tally : ContestTally[0..1] {
            doc /* The selected contest's count, absent without a contest. */
        }
    }

    item def RankedMessage {
        doc /* A decoded message with the facts for its row and, in a RankedList, the result of
               ranking it. */
        ref item decodedMessage : DecodedMessage;
        attribute dxpeditionAddressee : DXpeditionAddressee[0..1] {
            doc /* Of a DXpedition message, which of its two RankedMessages this is; absent for
                   every other decoded message. */
        }
        attribute rankingClass : Integer[0..1] {
            doc /* The RankingClass of its OtherStation by 'FR-064'; absent without a sender and for
                   the station's own message. */
            @BuildStatus { build = BuildProgress::planned; }
        }
        attribute rank : Integer[0..1] {
            doc /* The place in the order of 'FR-066', from 0; absent without a class and in an
                   individual message. */
            @BuildStatus { build = BuildProgress::partlyBuilt; }
        }
        attribute resultKind : RankingResultKind[0..1] {
            doc /* The kind of a message Auto may call ('FR-046'); absent for any other. */
        }
        attribute grey : Boolean {
            doc /* Whether 'FR-067' shows it in grey ('CL-055-07'). */
            @BuildStatus { build = BuildProgress::partlyBuilt; }
        }
        attribute why : String[0..1] {
            doc /* The reason that decided the class ('CL-097-02'). */
        }
        attribute contestResult : ContestRankingResult[0..1] {
            doc /* In a contest's list alone ('CL-063-04').
                   A duplicate has no points and brings no new Multiplier. */
        }
        attribute dxccEntity : DisplayedDXCCEntity[0..1];
        attribute gridDistance : GridDistance[0..1] {
            doc /* The distance and the azimuth to the grid locator of its message; absent
                   without one and while the shack has no grid locator. */
        }
        attribute gridSquare : String[0..1] {
            doc /* The square of the message's grid locator, else of an earlier message
                   ('CL-055-02'); absent while unknown. */
        }
        attribute flags : NotWorkedBeforeFlag[0..12] {
            doc /* No flags without a sender and no band flags without a band. */
        }
        attribute callsignStanding : WorkedBeforeResult[0..1] {
            doc /* Absent without a sender or while the band is unknown. */
        }
        attribute highlight : String[0..1] {
            doc /* The optional colour of the row and of the callsign on the waterfall, in the form
                   of WsjtRustSettings::HighlightEntry::background. */
        }
        attribute highlightClass : HighlightClass[0..1] {
            doc /* The class whose background the highlight is. */
        }
    }

    enum def DXpeditionAddressee {
        doc /* The callsign of a DXpedition message a RankedMessage goes to: the first, with RR73;
               the second, with the SignalReport. */
        enum firstCallsign;
        enum secondCallsign;
    }

    enum def RankingResultKind {
        enum callsOwnCallsign {
            doc /* Of a caller of class 0 by 'CL-039-40', even when wanted. */
        }
        enum wanted {
            doc /* Of a sender for whom a wantedList entry counts ('CL-042-04'). */
        }
        enum candidate {
            doc /* Of every other message Auto may call ('FR-046'). */
        }
    }

    attribute def RetryPause {
        doc /* The wait of an OtherStation halted or given up ('CL-097-15'). The end time is in UTC
               milliseconds. The band is absent if unknown at the end of the QSO. */
        attribute otherCallsign : String;
        attribute band : String[0..1];
        attribute operatingMode : OperatingMode;
        attribute endMs : Integer;
    }

    attribute def ContestRankingResult {
        doc /* Whether a QSO would be a DuplicateQSO, whether it brings a new Multiplier, and its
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
        attribute ignoreEntry : String {
            doc /* The name under which this DXCCEntity stands on Ranking::ignoreList, whether it
                   is on it or not. Band Activity looks for it in the list and sends it in the
                   IgnoreCommand. */
            @BuildStatus { build = BuildProgress::built; }
        }
        attribute continent : Continent;
        attribute cqZone : Integer;
        attribute ituZone : Integer;
        attribute km : Integer[0..1] {
            doc /* Absent while the shack has no grid locator. */
        }
        attribute miles : Integer[0..1] {
            doc /* Whole miles when distanceInMiles is on and km is present. */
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

    abstract item def RankingRequest {
        doc /* A request that ranking may refuse. */
    }

    item def IgnoreCommand :> RankingRequest {
        doc /* Put an entry on the ignoreList, or with ignore false take it off. */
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
        doc /* Auto is on, the entry is no DXCCEntity and fails the WantedEntry pattern rules, or
               the ignore list is full. */
        enum autoIsOn;
        enum invalidEntry {
            @BuildStatus { build = BuildProgress::built; }
        }
        enum ignoreListFull;
    }

    enum def WorkedBeforeResult {
        doc /* A callsign against a band and an OperatingMode: not worked; worked, but not on
               this band in this OperatingMode; worked on this band in this OperatingMode. */
        enum notWorked;
        enum workedOtherBandOrOperatingMode;
        enum workedThisBandAndOperatingMode;
    }
}
