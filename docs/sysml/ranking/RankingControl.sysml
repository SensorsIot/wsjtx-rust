package WstxRankingControl {
    private import WstxTerms::CQDirective;
    private import WstxTerms::Callsign;
    private import WstxTerms::Grid;
    private import WstxTerms::OperatorAlert;
    private import WstxTerms::Limits;
    private import WstxTerms::Context;
    private import WstxTerms::Config;
    private import WstxTerms::Failure;
    private import WstxTerms::Status;
    private import WstxTerms::Refusal;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import WstxTerms::Command;
    private import WstxTerms::Request;
    private import WstxTerms::Directive;
    private import ScalarValues::*;
    private import WstxModeProcessing::OperatingMode;
    private import WstxDecodedMessages::SourceIdentity;
    private import WstxDecodedMessages::PeriodSpan;
    private import WstxAudioStreams::UTCText;
    private import WstxCountryFileControl::Continent;
    private import WstxWorkedSet::WorkedBeforeResult;
    private import WstxProfileAccess::MostWantedList;
    private import WstxStrategies::OperatorAlertSound;
    private import WstxStrategies::OperatingStrategy;
    private import WstxStrategies::Contest;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelNotes::FollowsSource;

    doc /* What the supervisor gives ranking and asks of it, what ranking answers and
         reports, and the rules of an OperatingStrategy that operatingStrategies gives it. */

    enum def WorkedBeforeThing {
        doc /* What not WorkedBefore must be true for.
             dxcc: the DXCCEntity of the OtherStation.
             callsign: the OtherStation's callsign.
             grid: the first four characters of the grid in the message.
             cqZone, ituZone, continent: those of the OtherStation's DXCCEntity.
             prefix: the prefix of the OtherStation's callsign by the rules of the CQ WPX contest.
             */
        enum dxcc;
        enum callsign;
        enum grid;
        enum cqZone;
        enum ituZone;
        enum continent;
        enum prefix;
    }
    enum def WorkedBeforeScope {
        doc /* The scope in which not WorkedBefore must be true.
             ever: in any QSO.
             band: on the station's band, in any OperatingMode.
             bandOperatingMode: on the station's band in the OperatingMode. */
        enum ever;
        enum band;
        enum bandOperatingMode;
    }
    attribute def CallsignEntry :> String {
        doc /* is: One entry of the ignore list or of the wanted list: a callsign, or a pattern
             of callsigns, which contains "*" or "?".
             limits: 1 to 13 characters of A to Z, 0 to 9, "/", "*" and "?", with at least one
             letter. Which callsigns it matches: WstxIgnoreLists::'CL-042-09'.
             not: [Callsign]
             source: ours */
    }
    constraint def WorkedBefore {
        doc /* is: The logbook contains a QSO that is QSOLogged with the same thing inside the
             scope, and by the basis notConfirmed one that is also confirmed. The thing is a
             callsign, a grid, a DXCCEntity, a zone, a continent or a prefix; the scope is ever,
             this band, or this band in this OperatingMode; the basis is notWorked or
             notConfirmed. Where a requirement names a window (WorkedSince), only the QSOs of
             that window count.
             limits: Its opposite is written not WorkedBefore.
             source: WSJT-X */
        in thing : WorkedBeforeThing;
        in scope : WorkedBeforeScope;
        in basis : WorkedBeforeBasis;
    }
    enum def WorkedBeforeBasis {
        doc /* The basis of WorkedBefore: what not WorkedBefore means.
             notWorked: no QSO has the thing in the scope.
             notConfirmed: no QSO has it there, or none of them is confirmed. */
        enum notWorked;
        enum notConfirmed;
    }
    enum def QSOValueCriterion {
        doc /* The criteria of an order. What each one puts first is said by
             WstxValueOrder::'CL-097-03'. */
        enum mostWanted;
        enum notWorkedBeforeDXCCEntity;
        enum notWorkedBeforeDXCCEntityBand;
        enum notWorkedBeforeDXCCEntityBandOperatingMode;
        enum notWorkedBeforeCallsign;
        enum notWorkedBeforeCallsignBand;
        enum notWorkedBeforeGrid;
        enum notWorkedBeforeGridBand;
        enum notWorkedBeforeCQZone;
        enum notWorkedBeforeItuZone;
        enum notWorkedBeforeContinent;
        enum notWorkedBeforePrefix;
        enum snrBucket;
        enum snr;
        enum distance;
        enum hearsUs;
    }
    enum def RegionKind {
        doc /* 'all': every OtherStation.
             dx: an OtherStation of another continent than the station's.
             selected: an OtherStation of one of the continents listed. */
        enum 'all';
        enum dx;
        enum selected;
    }
    enum def WindowKind {
        doc /* Which QSOs count for WorkedBefore.
             'all': every QSO of the logbook.
             today: those whose qso_date is the UTC date of StationTime.
             fromTo: those from a first to a last date, both included. */
        enum 'all';
        enum today;
        enum fromTo;
    }
    attribute def WorkedSince {
        doc /* The QSOs that count for WorkedBefore under an OperatingStrategy. */
        attribute kind : WindowKind;
        attribute firstDate : String[0..1] {
            doc /* With fromTo: a day of the calendar from 1930 to 2099, as YYYY-MM-DD. */ }
        attribute lastDate : String[0..1] {
            doc /* With fromTo: as firstDate, and not before it. */ }
    }
    attribute def OperatingStrategyBands {
        doc /* The bands an OperatingStrategy works on: band names of the ADIF Band enumeration in
             lower case, each once, at most RankingLimits::bandsMax. */
        @FollowsSource { reference = "ADIF 3.1.8: the Band enumeration"; }
        attribute bands : String[1..*];
    }
    enum def DXCCEntityEntryKind {
        doc /* prefix: the entry is the beginning of a callsign.
             dxccEntity: the entry is the name of a DXCCEntity as the CountryFile writes it. */
        enum prefix;
        enum dxccEntity;
    }
    attribute def DXCCEntityEntry {
        doc /* One entry of a DXCCEntityList: a prefix or a DXCCEntity, with the bands on
             which it counts. */
        attribute kind : DXCCEntityEntryKind;
        attribute value : String {
            doc /* A prefix has 1 to 13 characters of A to Z, 0 to 9 and "/". A DXCCEntity
                 name has 1 to 64 characters. */ }
        attribute bands : OperatingStrategyBands[0..1] {
            doc /* The bands on which the entry counts; absent for every band. */ }
    }
    attribute def DXCCEntityList {
        doc /* The prefixes and DXCCEntities an OperatingStrategy takes and leaves out, at most
             RankingLimits::dxccEntitiesMax in each list. An entry may stand twice. */
        attribute included : DXCCEntityEntry[0..*];
        attribute excluded : DXCCEntityEntry[0..*];
    }
    attribute def USStateFilter {
        doc /* The US states an OperatingStrategy takes and leaves out: the two-letter codes of the
             50 states and DC, each once in a list. */
        attribute included : String[0..51];
        attribute excluded : String[0..51];
    }
    attribute def CQDirectiveList {
        doc /* The CQDirectives an OperatingStrategy takes and leaves out: words of 1 to 8
             characters of A to Z and 0 to 9, each once in a list, at most
             RankingLimits::cqDirectivesMax in each.
             The included words are the OperatingStrategy's own CQ words: a CQ that carries one
             of them is for the station under the OperatingStrategy
             (WstxValueOrder::'CL-039-03'). */
        attribute included : CQDirective[0..*];
        attribute excluded : CQDirective[0..*];
    }
    attribute def RankingKeys {
        doc /* The rules of one OperatingStrategy that ranking works by. An OperatingStrategy of
             class contest gives bands, dxccEntities, states, cqDirectives and callingStationsFirst;
             its other rules come from its contest.
             Under class operatingStrategy workedBeforeThing, workedBeforeScope,
             workedBeforeBasis, region, workedSince and treat73AsCQ are present, and minSnrDb
             is absent for no minimum (WstxStrategies::OperatingStrategyForm); under class
             contest they are absent, workedBeforeThing and order empty, and not read. */
        attribute bands : OperatingStrategyBands[0..1] { doc /* Absent: every band. */ }
        attribute workedBeforeThing : WorkedBeforeThing[0..7] {
            doc /* Each once; empty: no WorkedBeforeThing is asked. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute workedBeforeScope : WorkedBeforeScope[0..1] { doc /* One scope for every
                                                                     WorkedBeforeThing. */ }
        attribute workedBeforeBasis : WorkedBeforeBasis[0..1];
        attribute region : RegionKind[0..1];
        attribute regionContinents : Continent[0..7] {
            doc /* With selected: one at least, each once. */ }
        attribute minSnrDb : Integer[0..1] {
            doc /* -50 to 49. Absent: no minimum. */ }
        attribute workedSince : WorkedSince[0..1];
        attribute treat73AsCQ : Boolean[0..1];
        attribute dxccEntities : DXCCEntityList;
        attribute states : USStateFilter;
        attribute cqDirectives : CQDirectiveList;
        attribute order : QSOValueCriterion[0..*] ordered {
            doc /* Each criterion once, at most RankingLimits::orderMax; the first
                 decides. Empty for class contest. */ }
        attribute callingStationsFirst : Boolean {
            doc /* Whether an OtherStation that calls OwnStation is ranked, and before the
                 candidates (WstxValueOrder::'CL-097-02', WstxValueOrder::'CL-097-03'). */ }
    }
    attribute def ContestInForce {
        doc /* The contest an OperatingStrategy of class contest ranks by, and its ContestTimes. */
        attribute contestId : String {
            doc /* The id of the contest, one of RankingRules::contests. */ }
        attribute startUTCMs : Integer { doc /* The first instant of the ContestTimes. */ }
        attribute endUTCMs : Integer { doc /* The first instant after it. */ }
    }
    attribute def OperatingStrategyRules {
        doc /* What ranking needs of one OperatingStrategy. */
        attribute name : String;
        attribute keys : RankingKeys;
        attribute contest : ContestInForce[0..1] {
            doc /* Present for an OperatingStrategy of class contest. */ }
        attribute operatorAlertSound : OperatorAlertSound[0..1] {
            doc /* The OperatingStrategy's OperatingStrategy::operatorAlertSound; absent, Off:
                 its OperatorAlerts are recorded and not heard. */ }
    }

    attribute def RankingLimits :> Limits {
        attribute orderMax : Integer = 16 { doc /* Criteria in an order. */ }
        attribute bandsMax : Integer = 32 { doc /* Bands in an OperatingStrategyBands. */ }
        attribute dxccEntitiesMax : Integer = 64 { doc /* Entries in each DXCCEntity list. */ }
        attribute cqDirectivesMax : Integer = 32 { doc /* Words in each CQDirective list. */ }
        attribute ignoreListMax : Integer = 20 {
            doc /* Entries in the ignore list. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute wantedListMax : Integer = 100 {
            doc /* Entries in the wanted list (WstxWantedList::'CL-124-02'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute evaluateMax : Integer = 2048 {
            doc /* DecodedMessages one EvaluateRequest may span. */ }
        attribute operatorAlertHistoryMax : Integer = 100 { doc /* OperatorAlerts the history keeps.
                                                                 */ }
        attribute operatorAlertDedupeMinutes : Integer = 10 {
            doc /* The time in which a callsign causes one OperatorAlert on a band. */ }
    }
    attribute def WantedEntry {
        doc /* is: One entry of the wanted list, which the profile keeps for the shack's
             stations (WstxSettingsCollections::WantedFile).
             limits: How long it stays on the list: WstxWantedList::'CL-124-03'. */
        attribute callsign : CallsignEntry;
        attribute addedUTCMs : Integer {
            doc /* When the entry was added, in milliseconds of UTC since 1970; set by
                 the profile when it adds the entry (WstxSettingsCollections::'CL-039-01'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def RankingContext :> Context {
        doc /* What ranking needs to know of the station. The supervisor gives it at
             station start and whenever one of its values changes. */
        attribute callsign : Callsign[0..1] {
            doc /* The shack's callsign (ShackConfig::callsign); absent while it has none. */ }
        attribute grid : Grid[0..1] {
            doc /* The shack's grid (ShackConfig::grid). */ }
        attribute band : String[0..1] {
            doc /* The station's band (WstxOperatingSelection::'CL-008-11'); absent while
                 unknown. */ }
        attribute operatingMode : OperatingMode { doc /* The OperatingMode. */ }
        attribute continent : Continent[0..1] {
            doc /* The continent the operator has set (ShackConfig::continent); absent:
                 ranking derives it (WstxValueOrder::'CL-039-33'). */ }
        attribute cqWords : CQDirective[0..*] {
            doc /* The station's CQ words (ShackConfig::cqWords). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute mostWanted : MostWantedList[0..1] {
            doc /* The Most Wanted list the profile keeps (SavedSharedFiles::mostWanted);
                 absent while it has none or its file cannot be used. */ }
        attribute wanted : WantedEntry[0..*] ordered {
            doc /* The wanted list the profile keeps (SavedSharedFiles::wanted), in its order;
                 empty while it has none or its file cannot be used. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute qsoCallsign : Callsign[0..1] {
            doc /* The OtherStation of the QSO in progress
                 (WstxQsoControl::QSOStatus::otherCallsign); absent while none is in
                 progress. */ }
        attribute cabrilloHeader : CabrilloHeader {
            doc /* The header of a Cabrillo file the shack's settings keep
                 (WstxProfileAccess::ShackSettings::cabrilloHeader). */ }
    }
    attribute def CabrilloHeader :> Config {
        doc /* The values of a Cabrillo file's header that the operator gives in the shack's
             settings, as WSJT-X's Export Cabrillo keeps them; each is absent until he sets it
             (WstxCabrilloExport::'CL-010-21'). */
        attribute location : String[0..1];
        attribute contest : String[0..1];
        attribute callsign : String[0..1];
        attribute categoryOperator : String[0..1];
        attribute categoryTransmitter : String[0..1];
        attribute categoryPower : String[0..1];
        attribute categoryAssisted : String[0..1];
        attribute categoryBand : String[0..1];
        attribute claimedScore : String[0..1];
        attribute operators : String[0..1];
        attribute club : String[0..1];
        attribute name : String[0..1];
        attribute address1 : String[0..1];
        attribute address2 : String[0..1];
    }
    item def RankingRules :> Status {
        doc /* The rules ranking works by. operatingStrategies gives them at station start and
             whenever one changes. */
        attribute active : OperatingStrategyRules {
            doc /* The active OperatingStrategy, Default included. */ }
        attribute contests : Contest[1..*] ordered {
            doc /* The contests of the contest file in use
                 (WstxStrategySelection::'CL-098-02'), in its order. */ }
    }
    abstract item def RankingRequest :> Request {
        doc /* A command or a read of ranking, which the supervisor passes on from the
             operator or an agent (WstxStationAuthority::'CL-006-07'). */
    }
    item def EvaluateRequest :> RankingRequest, Read {
        doc /* Evaluate the DecodedMessages of one source from firstSequence up to, and not
             including, nextSequence. Answered by EvaluateAnswer or RankingRefused. */
        attribute source : SourceIdentity { doc /* The source of the DecodedMessages. */ }
        attribute firstSequence : Integer;
        attribute nextSequence : Integer {
            doc /* Not below firstSequence, and at most RankingLimits::evaluateMax above
                 it. */ }
        attribute draft : OperatingStrategy[0..1] {
            doc /* The OperatingStrategy to evaluate. Absent: the active one. */ }
        attribute explain : Boolean { doc /* Ask for every RankingResult with its reason. */ }
        assert constraint span {
            attribute limits : RankingLimits;
            nextSequence >= firstSequence
                and nextSequence - firstSequence <= limits.evaluateMax
        }
    }
    item def IgnoreCommand :> RankingRequest, Command {
        doc /* Put an entry on the ignore list, or take it off. Answered by RankingStatus
             or RankingRefused. */
        attribute callsign : CallsignEntry { doc /* The entry. */ }
        attribute ignore : Boolean { doc /* False takes the entry off. */ }
        assert constraint callsignLength {
            StringFunctions::Length(callsign) >= 1 and StringFunctions::Length(callsign) <= 13
        }
    }
    item def ClearIgnoreList :> RankingRequest, Command {
        doc /* Take every entry off the ignore list. Answered by RankingStatus. */
    }
    item def ReadRankingLists :> RankingRequest, Read {
        doc /* Ask for the lists. Answered by RankingStatus. */ }
    item def ClearOperatorAlerts :> RankingRequest, Command {
        doc /* Empty the OperatorAlert history. Answered by OperatorAlertHistory. */ }
    item def ExportCabrillo :> RankingRequest, Read {
        doc /* Give the QSOs of the logbook that start in a contest's ContestTimes as a
             Cabrillo file (WstxCabrilloExport::'CL-010-21'). Answered by CabrilloFile,
             RankingRefused or CabrilloFailed. */
        attribute contestTimesStart : String {
            doc /* The first minute of the ContestTimes, as
                 WstxStrategies::ContestSelection::start. */ }
        attribute contestTimesEnd : String {
            doc /* The first minute after them, as WstxStrategies::ContestSelection::'end'. */ }
    }
    item def CabrilloFile :> Answer {
        doc /* The answer to an ExportCabrillo. */
        ref item request : ExportCabrillo { doc /* The read it answers. */ }
        attribute text : String {
            doc /* The Cabrillo file (WstxCabrilloExport::CabrilloLayout). */ }
    }
    item def CabrilloFailed :> Failure {
        doc /* The answer to an ExportCabrillo for which ranking has no current read of the
             logbook (WstxCabrilloExport::'CL-010-21'); nothing is given. */
        ref item request : ExportCabrillo { doc /* The read it answers. */ }
    }

    attribute def WhyText {
        doc /* The fixed texts of a RankingResult's why that the requirements name, each exactly
             as written here; the rules of the requirements say how they are put together.
             joiner is a middle dot with a space on each side, notFor contains an em dash. */
        attribute ownMessage : String = "my own message";
        attribute bandUnknown : String = "band unknown";
        attribute bandNotInOperatingStrategy : String = "band not in the strategy";
        attribute bandNotInContest : String = "band not in the contest";
        attribute callsignGuard : String = "callsign guard";
        attribute notCQ : String = "not a CQ";
        attribute region : String = "region";
        attribute belowMinSnr : String = "below min SNR";
        attribute workedBefore : String = "not new";
        attribute worked : String = "worked on this band";
        attribute dxccEntityList : String = "country list";
        attribute stateList : String = "state list";
        attribute cqDirective : String = "CQ target";
        attribute callsOwnCallsign : String = "calls my call";
        attribute notAnswered : String = "not answered";
        attribute logbookUnreadable : String = "log unreadable";
        attribute duplicateQSO : String = "dupe";
        attribute newMultiplier : String = "new multiplier";
        attribute wanted : String = "wanted (";
        attribute points : String = " points";
        attribute joiner : String = " · ";
        attribute mostWantedMark : String = " · Most Wanted #";
        attribute notFor : String = " — not for ";
        attribute thisStation : String = "this station";
        attribute ignored : String = " is ignored (ignore list)";
        attribute ignoredBy : String = " is ignored (ignore list: ";
        attribute cq : String = "CQ ";
        attribute close : String = ")";
    }
    enum def RankingResultKind {
        doc /* wanted: its OtherStation is wanted and its DecodedMessage can be called
             (WstxWantedList::'CL-124-02').
             callsOwnCallsign: its OtherStation calls the shack's callsign.
             candidate: every other ranked DecodedMessage. */
        enum wanted;
        enum callsOwnCallsign;
        enum candidate;
    }
    attribute def ContestRankingResult {
        doc /* What a RankingResult adds under a contest. */
        attribute duplicateQSO : Boolean;
        attribute newMultiplier : Boolean;
        attribute points : Integer[0..1] { doc /* Absent when they are not known. */ }
    }
    attribute def RankingResult {
        doc /* is: What ranking says about one DecodedMessage. */
        attribute sequence : Integer { doc /* The number of the DecodedMessage in its source. */ }
        attribute rank : Integer[0..1] {
            doc /* The place among the ranked DecodedMessages of the evaluation, from 0.
                 Absent: the DecodedMessage is not ranked. */ }
        attribute kind : RankingResultKind[0..1] { doc /* Present with a rank. */ }
        attribute grey : Boolean {
            doc /* The DecodedMessage is a CQ that WstxValueOrder::'CL-039-03' leaves to
                 others, and its OtherStation is not ignored. */ }
        attribute why : String[0..1] {
            doc /* The reason for the RankingResult, made of WhyText as the rules of its
                 requirement say; in an EvaluateAnswer only when the request asked for it. */ }
        attribute contest : ContestRankingResult[0..1] {
            doc /* Present under a contest for a DuplicateQSO, for a DecodedMessage that passes
                 every test before the OperatingStrategy's and for a wanted one while there is a
                 count
                 (WstxContestRanking::'CL-063-04'); absent otherwise. */ }
    }
    item def RankedList :> Status {
        doc /* is: The result of ranking one period: the RankingResults of one evaluation of a
             period's view.
             limits: They stand in the order of WstxValueOrder::'CL-097-03' (under a contest
             WstxContestRanking::'CL-063-04'): the ranked DecodedMessages by their rank, then
             the others. */
        item periodSpan : PeriodSpan {
            doc /* The view whose DecodedMessages were evaluated. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute rankingResults : RankingResult[0..*] ordered;
        attribute offBand : Boolean {
            doc /* Whether the station is off the bands it is ranked on, as
                 WstxValueOrder::'CL-039-02' says. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute tally : ContestTally[0..1] {
            doc /* Present under a contest while there is a count
                 (WstxContestRanking::'CL-063-09'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    attribute def ContestTally {
        doc /* What the logbook contains of the contest's ContestTimes. */
        attribute qsos : Integer;
        attribute multipliers : Integer;
        attribute points : Integer;
        attribute score : Integer;
    }
    item def EvaluateAnswer :> Answer {
        doc /* The answer to an EvaluateRequest. */
        ref item request : EvaluateRequest { doc /* The request it answers. */ }
        attribute operatingStrategy : String {
            doc /* The name of the OperatingStrategy evaluated; under a contest the name of the
                 contest. */ }
        attribute ownContinent : Continent[0..1];
        attribute rankingResults : RankingResult[0..*] ordered {
            doc /* Every RankingResult of the DecodedMessages named, in the order of
                 RankedList. */ }
        attribute tally : ContestTally[0..1] {
            doc /* Present under a contest while there is a count
                 (WstxContestRanking::'CL-063-09'). */ }
    }
    item def RankingStatus :> Answer, Status {
        doc /* The ignore list and the station's continent as ranking holds them when it
             gives it: the Answer to the request it names, and, given unasked, the Status of
             what ranking holds. */
        ref item request : RankingRequest[0..1] {
            doc /* The request it answers: an IgnoreCommand, a ClearIgnoreList or a
                 ReadRankingLists; absent when ranking gives it unasked. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute ignoreList : CallsignEntry[0..*] ordered {
            doc /* The entries of the ignore list, in the order in which they were put
                 on it. */ }
        attribute ownContinent : Continent[0..1] {
            doc /* The station's continent as ranking uses it. */ }
        attribute derivedContinent : Continent[0..1] {
            doc /* The continent of the DXCCEntity of the shack's callsign. */ }
    }
    attribute def OperatorAlertEntry :> OperatorAlert {
        doc /* One OperatorAlert as the history keeps it: the DecodedMessage that caused it and the
             rule that asked for it. */
        attribute id : Integer {
            doc /* 1 for the first OperatorAlert since station start, one higher for each
                 OperatorAlert. */ }
        attribute utc : UTCText {
            doc /* The start of the DecodedMessage's period (DecodedMessage::periodStartUTC). */ }
        attribute callsign : Callsign { doc /* The OtherStation. */ }
        attribute messageText : String { doc /* The text of the DecodedMessage. */ }
        attribute rule : String {
            doc /* The name of the active OperatingStrategy, also under a contest; for a ring
                 before the first RankingRules empty. */ }
        attribute band : String[0..1] {
            doc /* The station's band when the DecodedMessage was judged; absent while
                 unknown. */ }
        attribute operatingMode : OperatingMode {
            doc /* The OperatingMode the DecodedMessage was decoded in. */ }
        attribute callsOwnStation : Boolean {
            doc /* True for a ring: the OtherStation calls OwnStation
                 (WstxAlert::'CL-042-04'). */ }
        attribute snrDb : Integer { doc /* DecodedMessage::snrDb of the DecodedMessage. */ }
        attribute dxcc : String[0..1] {
            doc /* The OtherStation's DXCCEntity as the CountryFile writes it. Absent without a
                 DXCCEntity. */ }
        attribute sound : OperatorAlertSound[0..1] {
            doc /* OperatingStrategyRules::operatorAlertSound of the active OperatingStrategy,
                 absent while it is Off; OperatorAlertSound::oldPhone for a ring. */ }
    }
    item def OperatorAlertHistory :> Answer, Status {
        doc /* The OperatorAlert history: the newest RankingLimits::operatorAlertHistoryMax
             OperatorAlerts in the order in which they were recorded. The Answer to the
             ClearOperatorAlerts it names, and, given unasked whenever it changes, the Status of
             the history. */
        ref item request : ClearOperatorAlerts[0..1] {
            doc /* The ClearOperatorAlerts it answers; absent when ranking gives it unasked. */ }
        attribute revision : Integer {
            doc /* 0 at station start, one higher for each OperatorAlert recorded and for each
                 ClearOperatorAlerts. */ }
        attribute history : OperatorAlertEntry[0..*] ordered;
    }
    enum def NotWorkedBeforeFlag {
        doc /* For what of the OtherStation of a DecodedMessage not WorkedBefore is true, by the
             basis notWorked: its callsign, the grid of its message, its DXCCEntity, and the
             continent and the zones of that DXCCEntity, each in the scope ever and, with the
             ending Band, in the scope band. */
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
        doc /* The DXCCEntity of an OtherStation, for a display. */
        attribute name : String { doc /* The shown name of the DXCCEntity. */ }
        attribute continent : Continent;
        attribute cqZone : Integer;
        attribute ituZone : Integer;
        attribute km : Integer[0..1] {
            doc /* The distance from the shack's grid to the position of the DXCCEntity, in
                 whole kilometres, 0 to 20015, as WstxValueOrder::'CL-055-02' measures it.
                 Absent while the shack has no grid. */ }
    }
    item def DecodedMessageAnnotation :> Status {
        doc /* What ranking adds to one DecodedMessage. */
        attribute source : SourceIdentity { doc /* The source of the DecodedMessages. */ }
        attribute sequence : Integer { doc /* The number of the DecodedMessage. */ }
        attribute dxccEntity : DisplayedDXCCEntity[0..1] {
            doc /* Absent when the OtherStation has no DXCCEntity. */ }
        attribute flags : NotWorkedBeforeFlag[0..12] { doc /* Those that apply, each once. */ }
        attribute worked : WorkedBeforeResult[0..1] {
            doc /* The WorkedBeforeResult of the OtherStation's callsign for the station's band
                 and the OperatingMode; absent where WstxValueOrder::'CL-055-02' gives none. */ }
    }
    enum def RankingRefusalReason {
        doc /* Why a request is refused.
             notConfigured: the request names no draft and no OperatingStrategy is active.
             staleRequest: the request names another source than the current one, or no
             source is current.
             ignoreListFull: the ignore list has RankingLimits::ignoreListMax entries
             and the entry is not among them.
             contestTimesForm: the start or the end of an ExportCabrillo is not of the form
             of WstxStrategies::ContestSelection::start.
             contestTimesOrder: its end is not after its start. */
        enum notConfigured;
        enum staleRequest;
        enum contestTimesForm;
        enum contestTimesOrder;
        enum ignoreListFull {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def RankingRefused :> Refusal {
        doc /* The answer to an EvaluateRequest, an IgnoreCommand or an ExportCabrillo that is
             refused. A refused request changes nothing. */
        ref item request : RankingRequest {
            doc /* The request it refuses: an EvaluateRequest, an IgnoreCommand or an
                 ExportCabrillo. */ }
        attribute refusal : RankingRefusalReason;
    }

    item def ReadCQDirective :> Read {
        doc /* Ask whether the CQ of a DecodedMessage of the current source is for the
             station. */
        attribute sequence : Integer { doc /* The number of the DecodedMessage. */ }
    }
    item def CQDirectiveAnswer :> Answer {
        doc /* The answer to a ReadCQDirective. */
        ref item request : ReadCQDirective { doc /* The read it answers. */ }
        attribute notForStation : String[0..1] {
            doc /* The why of WstxValueOrder::'CL-039-03' when the DecodedMessage is a CQ that
                 rule leaves to others; absent otherwise, and for a DecodedMessage ranking does
                 not keep. */ }
    }
    item def WantedWorked :> Directive {
        doc /* An exact entry of the wanted list with whose callsign a QSO has been logged
             (WstxWantedList::'CL-124-03'). */
        attribute callsign : CallsignEntry {
            doc /* The entry, as WantedEntry::callsign lists it. */ }
    }

    port def CQDirectivePort {
        doc /* Written from ranking's side; the QSO uses the conjugate. Every
             ReadCQDirective gets exactly one CQDirectiveAnswer that names it, before the
             QSO takes any other event. */
        in item read : ReadCQDirective;
        out item answer : CQDirectiveAnswer;
    }
    interface def CQDirectiveCheck {
        doc /* The QSO reads a CQDirective from ranking and gets one answer for each read. */
        end ranking : CQDirectivePort;
        end qso : ~CQDirectivePort;
    }

    port def RankingControlPort {
        doc /* Written from the supervisor's side; ranking uses the conjugate.
             RankingContext has no answer. Every other request is answered once, by an
             answer that names it by its request reference; several may be open at once.
             RankedList, DecodedMessageAnnotation, OperatorAlertHistory and RankingStatus are
             also given unasked, as their requirements say; WantedWorked is a Directive and has no
             answer. Ranking reports no readiness: it answers at all times. */
        out item context : RankingContext;
        out item evaluate : EvaluateRequest;
        out item ignore : IgnoreCommand;
        out item clearIgnore : ClearIgnoreList {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item readRankingLists : ReadRankingLists {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item clearOperatorAlerts : ClearOperatorAlerts;
        out item exportCabrillo : ExportCabrillo;
        in item ranked : RankedList;
        in item answer : EvaluateAnswer;
        in item lists : RankingStatus;
        in item operatorAlertHistory : OperatorAlertHistory;
        in item facts : DecodedMessageAnnotation;
        in item refused : RankingRefused;
        in item cabrillo : CabrilloFile;
        in item cabrilloFailed : CabrilloFailed;
        in item wantedWorked : WantedWorked {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    interface def RankingControl {
        doc /* The supervisor commands ranking and asks it for a Cabrillo file;
             ranking reports the ranked list, what it knows of each DecodedMessage, its lists,
             its OperatorAlerts and each worked exact entry of the wanted list. */
        end station : RankingControlPort;
        end ranking : ~RankingControlPort;
    }
}
