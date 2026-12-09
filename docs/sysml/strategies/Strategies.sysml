package WstxStrategies {
    private import WstxTerms::CQDirective;
    private import WstxTerms::Status;
    private import WstxTerms::Refusal;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import WstxTerms::Command;
    private import WstxTerms::Context;
    private import ScalarValues::*;
    private import WstxQsoControl::Activity;
    private import WstxRankingControl::RankingKeys;
    private import WstxRankingControl::RankingRules;
    private import WstxRankingControl::WorkedBeforeThing;
    private import WstxRankingControl::WorkedBeforeScope;
    private import WstxRankingControl::WorkedBeforeBasis;
    private import WstxRankingControl::RegionKind;
    private import WstxRankingControl::WindowKind;
    private import WstxRankingControl::QSOValueCriterion;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelNotes::NotStated;

    doc /* What an OperatingStrategy and a contest are; what the supervisor commands
         operatingStrategies and what it answers; and what operatingStrategies gives ranking, auto
         and qso of the active OperatingStrategy.
         An OperatingStrategy is a named set of rules: the rules by which ranking orders the
         decoded stations, the rules AutoOperation executes, and for a contest the facts of its
         official rules. It decides and does nothing itself. */

    enum def OperatingStrategyClass {
        doc /* operatingStrategy: the ranking rules are the OperatingStrategy's own.
             contest: the ranking rules come from a contest, with the OperatingStrategy's bands,
             its DXCCEntity, US state and CQDirective lists and callingStationsFirst on
             top. */
        enum operatingStrategy;
        enum contest;
    }
    enum def LeaveMode {
        doc /* How an OtherStation that does not reply is left.
             calls: after a number of calls.
             untilLogged: it is called until its QSO is logged, however many calls go
             without a reply, and left only when it has not been decoded for a number of
             minutes.
             contest: after a number of Tx changes, while it does not hear OwnStation
             or is not the most valuable one. */
        enum calls;
        enum untilLogged;
        enum contest;
    }
    attribute def AutoKeys {
        doc /* The rules of one OperatingStrategy that AutoOperation executes. Every
             OperatingStrategy of either class has every one of them, of leaveCalls,
             leaveCallsHeard, goneMinutes and txChanges those of its LeaveMode only. */
        attribute leaveMode : LeaveMode;
        attribute leaveCalls : Integer[0..1] {
            doc /* With calls: the calls without a reply, 1 to 20. */ }
        attribute leaveCallsHeard : Integer[0..1] {
            doc /* With calls: the calls while the station is heard there, from
                 leaveCalls to 40. */ }
        attribute goneMinutes : Integer[0..1] {
            doc /* With untilLogged: 1 to 60. */ }
        attribute txChanges : Integer[0..1] {
            doc /* With contest: 1 to 20. */ }
        attribute moveEveryHeard : Integer {
            doc /* How often the TxOffset moves while the OtherStation called hears
                 OwnStation: 0 never, 1 at every call, n at every n-th call, up to
                 20. */ }
        attribute moveEveryNotHeard : Integer {
            doc /* The same while it reports and does not hear OwnStation. */ }
        attribute moveEveryNoReports : Integer {
            doc /* The same while it does not report, or that is unknown. */ }
        attribute cqWhenIdle : Boolean {
            doc /* AutoOperation transmits a CQ when no OtherStation can be called. */ }
        attribute cqWaitPeriods : Integer {
            doc /* The periods with nothing to call before that CQ: 1 to 20. It is
                 held also while cqWhenIdle is off. */ }
        attribute retryMinutes : Integer {
            doc /* The pause before an OtherStation that was left is called again: 1 to
                 120. */ }
        attribute cqQuietPeriods : Integer {
            doc /* The periods without a CQ after a CQ that nobody replied to, which the CQ
                 pause counts (WstxCqWhenIdle::'CL-097-11'): 0 to 40. It is held also while
                 cqWhenIdle is off. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute cqCalls : Integer {
            doc /* The CQs without a reply after which AutoOperation ends its CQ
                 (WstxCqWhenIdle::'CL-097-08'): 1 to 99. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    attribute def OperatingStrategy {
        doc /* is: A named set of rules that says which stations are worth a QSO and how
                   AutoOperation behaves. One is active at a time.
               limits: Every OperatingStrategy has every setting of its class (RankingKeys,
                   AutoKeys); the class says where its ranking rules come from. The
                   OperatingStrategyRules of an OperatingStrategy
                   (WstxRankingControl::OperatingStrategyRules, what ranking takes of it) are
                   its name, ranking as keys and operatorAlertSound as operatorAlertSound, and
                   for class contest a ContestInForce of its contest: for the active
                   OperatingStrategy with the ContestTimes of the contest in force
                   (WstxStrategySelection::'CL-097-10'), for a draft with ranking's own
                   (WstxContestRanking::'CL-063-09').
               source: ours */
        attribute name : String {
            doc /* 1 to OperatingStrategyForm::nameMax printable ASCII characters (space to tilde),
                 without a space at either end. Among the saved OperatingStrategies the profile
                 keys it without regard to letter case. */ }
        attribute operatingStrategyClass : OperatingStrategyClass;
        attribute ranking : RankingKeys;
        attribute contest : String[0..1] {
            doc /* For class contest: the id of its contest; where the OperatingStrategy is
                 created or changed, the id of a contest of the contest file in use. A saved
                 OperatingStrategy keeps it while the contest file in use does not contain it
                 (WstxStrategySelection::'CL-098-02'). Absent for class operatingStrategy. */ }
        attribute autoOperation : AutoKeys;
        attribute operatorAlertSound : OperatorAlertSound[0..1] {
            doc /* The sound with which the OperatorAlerts under the OperatingStrategy are heard
                 (WstxAlert::'CL-042-04'); absent, Off: they are caused and recorded all the
                 same, and not heard. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    enum def OperatorAlertSound {
        doc /* The sounds of the station's OperatorAlerts, distinct from one another. */
        @BuildStatus { build = ImplementationStatus::partial; }
        enum oldPhone;
        enum bell;
        enum chime;
        enum beep;
    }
    attribute def BuiltinOperatingStrategies {
        doc /* The OperatingStrategies the station offers beside the saved ones, with the values
             the station ships them with, in this order: defaultOperatingStrategy; dxccAll,
             notWorkedBeforeDXCCEntityOnBand, notWorkedBeforeDXCCEntity, casual and potaSota of
             class operatingStrategy; then one of class contest for each contest of the contest
             file in use (WstxStrategySelection::'CL-098-02'), in its order: contestBase with
             the contest's name as its name and the contest's id as its contest. base and
             contestBase are no built-ins: base has what every built-in of class
             operatingStrategy has, contestBase what every built-in of class contest has.
             Each built-in is the value it is made from with the values it states: a value
             of base, contestBase, dxccAll and casual is a default, which a built-in made
             from it has unless it states its own. */
        attribute defaultName : String = "Default" {
            doc /* The name of the built-in that is active at every station start. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute base : OperatingStrategy {
            :>> operatingStrategyClass default OperatingStrategyClass::operatingStrategy;
            :>> contest default ();
            :>> operatorAlertSound default ();
            :>> ranking {
                :>> bands default ();
                :>> region default RegionKind::'all';
                :>> regionContinents default ();
                :>> minSnrDb default ();
                :>> workedSince {
                    :>> kind default WindowKind::'all';
                    :>> firstDate default ();
                    :>> lastDate default ();
                }
                :>> treat73AsCQ default true;
                :>> dxccEntities { :>> included default (); :>> excluded default (); }
                :>> states { :>> included default (); :>> excluded default (); }
                :>> cqDirectives { :>> included default (); :>> excluded default (); }
                :>> callingStationsFirst default true;
            }
            :>> autoOperation {
                :>> leaveMode default LeaveMode::calls;
                :>> leaveCalls default 4;
                :>> leaveCallsHeard default 8;
                :>> goneMinutes default ();
                :>> txChanges default ();
                :>> moveEveryHeard default 0;
                :>> moveEveryNotHeard default 1;
                :>> moveEveryNoReports default 2;
                :>> cqWhenIdle default false;
                :>> cqWaitPeriods default 2;
                :>> retryMinutes default 10;
                :>> cqQuietPeriods default 8;
                :>> cqCalls default 6;
            }
        }
        attribute defaultOperatingStrategy :> base {
            :>> name = defaultName;
            :>> ranking {
                :>> workedBeforeThing = ();
                :>> workedBeforeScope = WorkedBeforeScope::bandOperatingMode;
                :>> workedBeforeBasis = WorkedBeforeBasis::notConfirmed;
                :>> order = ();
            }
        }
        attribute dxccAll :> base {
            :>> name default "DXCC all";
            :>> ranking {
                :>> workedBeforeThing default WorkedBeforeThing::dxcc;
                :>> workedBeforeScope default WorkedBeforeScope::bandOperatingMode;
                :>> workedBeforeBasis default WorkedBeforeBasis::notConfirmed;
                :>> order default (QSOValueCriterion::mostWanted, QSOValueCriterion::snr);
            }
            :>> autoOperation {
                :>> leaveMode default LeaveMode::untilLogged;
                :>> leaveCalls default ();
                :>> leaveCallsHeard default ();
                :>> goneMinutes default 10;
            }
        }
        attribute notWorkedBeforeDXCCEntityOnBand :> dxccAll {
            :>> name = "New DXCC on band";
            :>> ranking { :>> workedBeforeScope = WorkedBeforeScope::band; }
        }
        attribute notWorkedBeforeDXCCEntity :> dxccAll {
            :>> name = "New DXCC";
            :>> ranking { :>> workedBeforeScope = WorkedBeforeScope::ever; }
        }
        attribute casual :> base {
            :>> name default "Casual";
            :>> ranking {
                :>> workedBeforeThing default WorkedBeforeThing::callsign;
                :>> workedBeforeScope default WorkedBeforeScope::band;
                :>> workedBeforeBasis default WorkedBeforeBasis::notWorked;
                :>> order default (QSOValueCriterion::snrBucket, QSOValueCriterion::distance);
            }
            :>> autoOperation { :>> cqWhenIdle default true; }
        }
        attribute potaSota :> casual {
            :>> name = "POTA/SOTA";
            :>> ranking {
                :>> workedSince { :>> kind = WindowKind::today; }
                :>> cqDirectives { :>> included = ("POTA", "SOTA"); }
            }
            :>> autoOperation { :>> cqWhenIdle = false; }
        }
        attribute contestBase :> base {
            :>> operatingStrategyClass default OperatingStrategyClass::contest;
            :>> ranking {
                :>> workedBeforeThing default ();
                :>> workedBeforeScope default ();
                :>> workedBeforeBasis default ();
                :>> region default ();
                :>> workedSince default ();
                :>> treat73AsCQ default ();
                :>> order default ();
            }
            :>> autoOperation {
                :>> leaveMode default LeaveMode::contest;
                :>> leaveCalls default ();
                :>> leaveCallsHeard default ();
                :>> txChanges default 2;
                :>> moveEveryNotHeard default 2;
                :>> cqWhenIdle default true;
            }
        }
    }
    attribute def OperatingStrategyForm {
        doc /* The rules of an OperatingStrategy wherever one is created or changed: a saved one
             (WstxSettingsCollections::'CL-039-01') and a draft for an evaluation, where
             the command enters. The checks against a file in use, a DXCCEntity name against the
             CountryFile in use (p4) and a contest against the contest file in use (check 7),
             hold only there: a saved OperatingStrategy stays within the form when another
             file comes into use. Each range stands on its feature: OperatingStrategy::name,
             OperatingStrategy::contest, AutoKeys, and WstxRankingControl::RankingKeys with
             WorkedSince, OperatingStrategyBands, DXCCEntityEntry, DXCCEntityList, USStateFilter
             and CQDirectiveList. A DXCCEntity name is held as the CountryFile writes it.
             The checks go in this order, and the order counts; the first that fails is the
             refusal, with the field after its colon, the path of its keys from the
             OperatingStrategy down (ConfigurationKeys):
             1. not of the layout of ConfigurationKeys: no object, a key unknown or missing, or
             a value not of its feature's type, multiplicity or enumeration, taken in the order
             of faults of WstxStationLink::JSONValues: the path of the fault, operating_strategy
             for the whole.
             2. name not 1 to nameMax printable ASCII characters without a space at either
             end: name.
             3. under class contest a key of RankingKeys that the class does not give
             (WstxRankingControl::RankingKeys) not null, worked_before_thing,
             region_continents and order not empty; under class operatingStrategy one of
             worked_before_scope, worked_before_basis, region, worked_since and treat_73_as_cq
             null: ranking and the key, the first in the order of RankingKeys' features.
             4. ranking.bands of more than RankingLimits::bandsMax bands: ranking.bands.bands;
             its members by the place rule.
             5. the lists dxcc_entities, states and cq_directives of ranking, by the place rule
             and p4.
             6. ranking.order of more than RankingLimits::orderMax criteria: ranking.order; its
             members by the place rule.
             7. contest outside its rule: contest.
             8. a key of AutoKeys that belongs to another LeaveMode than leave_mode not null, or
             one of its LeaveMode null: auto_operation and the key, the first in the order of
             AutoKeys' features.
             9. auto_operation.leave_calls outside its rule: auto_operation.leave_calls.
             10. auto_operation.leave_calls_heard outside its rule:
             auto_operation.leave_calls_heard.
             11. auto_operation.gone_minutes outside its rule: auto_operation.gone_minutes.
             12. auto_operation.tx_changes outside its rule: auto_operation.tx_changes.
             13. auto_operation.move_every_heard outside its rule:
             auto_operation.move_every_heard.
             14. auto_operation.move_every_not_heard outside its rule:
             auto_operation.move_every_not_heard.
             15. auto_operation.move_every_no_reports outside its rule:
             auto_operation.move_every_no_reports.
             16. auto_operation.cq_wait_periods outside its range:
             auto_operation.cq_wait_periods.
             17. auto_operation.retry_minutes outside its range: auto_operation.retry_minutes.
             18. auto_operation.cq_quiet_periods outside its range:
             auto_operation.cq_quiet_periods.
             19. auto_operation.cq_calls outside its range: auto_operation.cq_calls.
             For class operatingStrategy only:
             20. ranking.worked_before_thing: its members by the place rule.
             21. ranking.region_continents not empty with a region other than selected, or
             empty with selected: ranking.region_continents; its members by the place rule.
             22. ranking.min_snr_db outside its rule: ranking.min_snr_db.
             23. ranking.worked_since.first_date or last_date not null with a kind other than
             from_to, or outside its rule with from_to, also a last_date before first_date:
             ranking.worked_since.first_date, else ranking.worked_since.last_date.
             For a saved OperatingStrategy only:
             24. the name of a built-in in another letter case, or exactly the name of a
             built-in with another operating_strategy_class or another contest than that
             built-in's (WstxStrategySelection::'CL-216-01'): name.
             The place rule, for every list of an OperatingStrategy (bands, a DXCCEntityEntry's
             bands, the included and excluded of dxcc_entities, states and cq_directives, order,
             worked_before_thing, region_continents): its members are checked one after the
             other, each whole before the next, and the first that is outside its rule or equal
             to a member before it is named by its place, <list>[i]. A member equal to one
             before it is a fault in every list but the included and excluded of
             dxcc_entities. The three lists of ranking are checked in the order dxcc_entities,
             states, cq_directives; each with its included first, its members too, then its
             excluded.
             p4. Inside a DXCCEntityEntry, in this order: value (its place.value: a prefix
             outside its form, or a DXCCEntity name of no DXCCEntity of the CountryFile in use,
             letter case aside), bands (its place.bands.bands, of more than bandsMax bands;
             then its members by the place rule).
             Checks 10 and 11, and 11 and 12, cannot both apply: after check 8 auto_operation
             has the leave keys of one LeaveMode only, and a null key is outside no rule.
             Every other two neighbouring checks can both apply, and the first decides; so also
             where the checks of one class or of a saved OperatingStrategy do not apply and the
             checks around them meet, and inside a check: the three lists, a list's members one
             after the other, the steps of p4. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute operatingStrategiesMax : Integer = 16 {
            doc /* The saved OperatingStrategies the profile keeps at most: its
                 collectionFull. A changed built-in counts among them
                 (WstxStrategySelection::'CL-216-01'). */ }
        attribute nameMax : Integer = 32;
    }
    attribute def ConfigurationKeys {
        doc /* The layout of an OperatingStrategy wherever it is written: the
             OperatingStrategiesFile, the link, an agent's body; and the names of its values in a
             refusal. Each key is the name of the feature it stands for and each value of an
             enumeration its literal, written as WstxStationLink::WireNames says, and each value as
             WstxStationLink::JSONValues says: a feature typed by a definition as an object of
             that definition's features, a multiplicity above one as an array, an absent
             optional value as null. So an OperatingStrategy has the keys name,
             operating_strategy_class, ranking (RankingKeys), contest, auto_operation (AutoKeys)
             and operator_alert_sound; ranking the keys bands (an object with the key bands, or
             null), worked_before_thing, worked_before_scope, worked_before_basis, region,
             region_continents, min_snr_db, worked_since (kind, first_date, last_date),
             treat_73_as_cq, dxcc_entities, states and cq_directives (each included and
             excluded), order and calling_stations_first; a DXCCEntityEntry kind, value and
             bands; auto_operation the features of AutoKeys by their names. A continent is
             written as the CountryFile writes it (AF, AN, AS, EU, NA, OC, SA), a band as ADIF
             3.1.8 writes it, a contest by its id, a day as YYYY-MM-DD.
             A value is named by its keys from the OperatingStrategy down, joined by a full
             stop, with the place in a list in square brackets counted from 0:
             auto_operation.leave_calls, ranking.bands.bands[2]. The OperatingStrategy as a whole
             is named operating_strategy. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    constraint def DuplicateQSO {
        doc /* is: In a contest - a second QSO with a station already worked in that
                   contest, which counts nothing.
               limits: Whether the earlier QSO must be on the same band, in the same ClassMode
                   or from the same grid, or counts within the whole ContestTimes, is each
                   contest's own rule, its DuplicateQSORule; the term names no band of its
                   own. */
        in rule : DuplicateQSORule;
    }
    enum def DuplicateQSORule {
        doc /* When a second QSO with a station counts nothing, by the rules of the contest.
             band: on the same band.
             bandClassMode: on the same band in the same ClassMode: phone, CW or digital.
             bandGrid: on the same band from the same grid.
             callsign: on any band, within the same ContestTimes. */
        enum band;
        enum bandClassMode;
        enum bandGrid;
        enum callsign;
    }
    enum def PointsRule {
        doc /* The points of one QSO. A distance is that between the centres of the two
             four-character squares, on a sphere of 6371 km radius.
             onePlusPer3000Km: 1, and 1 more for each full 3000 km.
             onePlusPer500KmUp: 1, and 1 more for each 500 km begun, one at least.
             fieldDay: 1 in the ClassMode phone, 2 in CW and in digital.
             vhfJanuary: 1 on 6m, 5m, 4m and 2m; 2 on 1.25m and 70cm; 4 on 33cm and
             23cm; 8 above.
             vhfJuneSeptember: 1, 2, 3 and 4 on the same bands.
             kilometres: 50 within one four-character square; otherwise 1 and the whole
             kilometres, with 111.2 km for a degree.
             onePerCallsign: 1. */
        enum onePlusPer3000Km;
        enum onePlusPer500KmUp;
        enum fieldDay;
        enum vhfJanuary;
        enum vhfJuneSeptember;
        enum kilometres;
        enum onePerCallsign;
    }
    enum def MultiplierRule {
        doc /* What counts as a Multiplier.
             none: nothing.
             fieldPerBand: each first two characters of a grid, on each band.
             gridPerBand: each first four characters of a grid, on each band. */
        enum none;
        enum fieldPerBand;
        enum gridPerBand;
    }
    enum def CountedModes {
        doc /* The ADIF modes whose QSOs a contest counts.
             ft8FT4: FT8 and FT4.
             digital: every ADIF mode that is neither CW nor phone.
             digitalNoRTTY: those, without RTTY.
             any: every ADIF mode.
             Phone is SSB, USB, LSB, AM, FM and DIGITALVOICE. */
        enum ft8FT4;
        enum digital;
        enum digitalNoRTTY;
        enum any;
    }
    enum def DayKind {
        doc /* How the rules of a contest name its day. */
        enum fullWeekend;
        enum lastFullWeekend;
        enum saturday;
        enum everyMonth;
        enum asked;
    }
    attribute def ContestRound {
        doc /* One round of a contest. */
        attribute day : DayKind;
        attribute month : Integer[0..1] {
            doc /* 1 to 12; absent with everyMonth and asked. */ }
        attribute n : Integer[0..1] {
            doc /* The n-th full weekend, Saturday or weekday, from 1. */ }
        attribute weekday : Integer[0..1] {
            doc /* With everyMonth: 0 Sunday to 6 Saturday. */ }
        attribute startMinute : Integer[0..1] {
            doc /* From 00:00 UTC of the day; absent with asked. */ }
        attribute endMinute : Integer[0..1] {
            doc /* The first minute after the round, from the same 00:00; absent with
                 asked. */ }
        attribute band : String[0..1] { doc /* The one band of the round. */ }
    }
    attribute def ScheduleRule {
        doc /* When a contest takes place: its rounds. A full weekend is a Saturday whose
             Sunday lies in the same month; its day is the Saturday. fullWeekend is the
             n-th full weekend of a month, lastFullWeekend the last, saturday the n-th
             Saturday of a month, everyMonth the n-th of the weekday in every month; asked
             has no day the station can compute. A round with a month comes every year in
             that month; one of everyMonth every month. */
        attribute rounds : ContestRound[1..*];
    }
    attribute def Contest {
        doc /* is: An event with fixed times and its own rules for the QSOExchange, the
                   DuplicateQSO and the score. Here it is the facts of one contest, from its
                   official rules.
               limits: automationText, scheduleText and notes are texts of its rules for the
                   operator, quoted or summed up from them: what they say of automatic
                   operation, its schedule in words, and what else the operator should know of
                   them. The contest prompt shows them, and nothing else uses them.
               source: the rules of each contest */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute id : String;
        attribute name : String {
            doc /* The name of its built-in OperatingStrategy (BuiltinOperatingStrategies): 1 to
                 OperatingStrategyForm::nameMax printable ASCII characters without a space at
                 either end, letter case aside another than that of every other contest of its
                 contest file and of every built-in of class operatingStrategy. */ }
        attribute activity : Activity[0..1] {
            doc /* The special activity of the station that goes with the contest. */ }
        attribute cqWords : CQDirective[0..*] {
            doc /* The contest's own CQ words; when they count is
                 WstxValueOrder::'CL-039-03'. */ }
        attribute bands : String[1..*] {
            doc /* Band names of ADIF 3.1.8, in lower case. */ }
        attribute duplicateQSORule : DuplicateQSORule;
        attribute points : PointsRule;
        attribute multipliers : MultiplierRule;
        attribute counted : CountedModes;
        attribute schedule : ScheduleRule;
        attribute automationText : String;
        attribute scheduleText : String;
        attribute notes : String[0..*];
    }
    attribute def ContestTable {
        doc /* The contests of the contest file the station ships
             (WstxStrategySelection::'CL-098-02'), in the order in which they are offered: the
             order of its features. The texts of each for the operator, automationText,
             scheduleText and notes, are data of the shipped file, quoted or summed up from
             the contest's official rules as Contest says; their words are no promise. */
        @NotStated {
            what = "the 26 contests the shipped contest file contains beside the nine of the "
                + "ContestTable (it contains 35: every contest whose official rules count FT8 "
                + "or FT4), with the facts of their official rules, and the rules of points, "
                + "Multipliers, DuplicateQSOs and QSOExchanges they need beyond PointsRule, "
                + "MultiplierRule, DuplicateQSORule and Activity; meanwhile the shipped file "
                + "contains the nine contests of the ContestTable";
        }
        @FollowsSource {
            reference = "The official rules of each contest, at the address the code names "
                + "for it (source in PROFILES, server/src/operating/contest.rs): ARRL Field "
                + "Day 2026; the IARU Region 1 VHF Handbook V10.03 (2026-02) for IARU 50 and "
                + "70 MHz MGM; for WW Digi, the ARRL Digital Contest, the ARRL January, June "
                + "and September VHF contests and FT8 Activity the text at that address, "
                + "which names no version";
        }
        attribute wwDigi : Contest {
            :>> id = "ww_digi";
            :>> name = "WW Digi";
            :>> activity = Activity::wwDigi;
            :>> cqWords = "WW";
            :>> bands = ("160m", "80m", "40m", "20m", "15m", "10m");
            :>> duplicateQSORule = DuplicateQSORule::band;
            :>> points = PointsRule::onePlusPer3000Km;
            :>> multipliers = MultiplierRule::fieldPerBand;
            :>> counted = CountedModes::ft8FT4;
            :>> schedule {
                attribute august :> rounds {
                    :>> day = DayKind::lastFullWeekend;
                    :>> month = 8;
                    :>> n = ();
                    :>> weekday = ();
                    :>> startMinute = 720;
                    :>> endMinute = 2160;
                    :>> band = ();
                }
            }
        }
        attribute arrlDigi : Contest {
            :>> id = "arrl_digi";
            :>> name = "ARRL Digi";
            :>> activity = Activity::arrlDigi;
            :>> cqWords = "TEST";
            :>> bands = (wwDigi.bands, "6m");
            :>> duplicateQSORule = DuplicateQSORule::band;
            :>> points = PointsRule::onePlusPer500KmUp;
            :>> multipliers = MultiplierRule::none;
            :>> counted = CountedModes::digitalNoRTTY;
            :>> schedule {
                attribute june :> rounds {
                    :>> day = DayKind::fullWeekend;
                    :>> month = 6;
                    :>> n = 1;
                    :>> weekday = ();
                    :>> startMinute = 1080;
                    :>> endMinute = 2880;
                    :>> band = ();
                }
            }
        }
        attribute arrlFieldDay : Contest {
            :>> id = "arrl_field_day";
            :>> name = "ARRL Field Day";
            :>> activity = Activity::fieldDay;
            :>> cqWords = "FD";
            :>> bands = (wwDigi.bands, arrlVHFJan.bands);
            :>> duplicateQSORule = DuplicateQSORule::bandClassMode;
            :>> points = PointsRule::fieldDay;
            :>> multipliers = MultiplierRule::none;
            :>> counted = CountedModes::any;
            :>> schedule {
                attribute june :> rounds {
                    :>> day = DayKind::fullWeekend;
                    :>> month = 6;
                    :>> n = 4;
                    :>> weekday = ();
                    :>> startMinute = 1080;
                    :>> endMinute = 2700;
                    :>> band = ();
                }
            }
        }
        attribute arrlVHFJan : Contest {
            :>> id = "arrl_vhf_jan";
            :>> name = "ARRL January VHF";
            :>> activity = Activity::naVHF;
            :>> cqWords = "TEST";
            :>> bands = ("6m", "5m", "4m", "2m", "1.25m", "70cm", "33cm", "23cm", "13cm",
                "9cm", "6cm", "3cm", "1.25cm", "6mm", "4mm", "2.5mm", "2mm", "1mm", "submm");
            :>> duplicateQSORule = DuplicateQSORule::bandGrid;
            :>> points = PointsRule::vhfJanuary;
            :>> multipliers = MultiplierRule::gridPerBand;
            :>> counted = CountedModes::any;
            :>> schedule {
                attribute january :> rounds {
                    :>> day = DayKind::asked;
                    :>> month = ();
                    :>> n = ();
                    :>> weekday = ();
                    :>> startMinute = ();
                    :>> endMinute = ();
                    :>> band = ();
                }
            }
        }
        attribute arrlVHFJun : Contest {
            :>> id = "arrl_vhf_jun";
            :>> name = "ARRL June VHF";
            :>> activity = Activity::naVHF;
            :>> cqWords = "TEST";
            :>> bands = arrlVHFJan.bands;
            :>> duplicateQSORule = DuplicateQSORule::bandGrid;
            :>> points = PointsRule::vhfJuneSeptember;
            :>> multipliers = MultiplierRule::gridPerBand;
            :>> counted = CountedModes::any;
            :>> schedule {
                attribute june :> rounds {
                    :>> day = DayKind::fullWeekend;
                    :>> month = 6;
                    :>> n = 2;
                    :>> weekday = ();
                    :>> startMinute = 1080;
                    :>> endMinute = 3060;
                    :>> band = ();
                }
            }
        }
        attribute arrlVHFSep : Contest {
            :>> id = "arrl_vhf_sep";
            :>> name = "ARRL September VHF";
            :>> activity = Activity::naVHF;
            :>> cqWords = "TEST";
            :>> bands = arrlVHFJan.bands;
            :>> duplicateQSORule = DuplicateQSORule::bandGrid;
            :>> points = PointsRule::vhfJuneSeptember;
            :>> multipliers = MultiplierRule::gridPerBand;
            :>> counted = CountedModes::any;
            :>> schedule {
                attribute september :> rounds {
                    :>> day = DayKind::fullWeekend;
                    :>> month = 9;
                    :>> n = 2;
                    :>> weekday = ();
                    :>> startMinute = 1080;
                    :>> endMinute = 3060;
                    :>> band = ();
                }
            }
        }
        attribute iaru50Mgm : Contest {
            :>> id = "iaru_50_mgm";
            :>> name = "IARU R1 50 MHz MGM";
            :>> activity = ();
            :>> cqWords = ();
            :>> bands = "6m";
            :>> duplicateQSORule = DuplicateQSORule::band;
            :>> points = PointsRule::kilometres;
            :>> multipliers = MultiplierRule::gridPerBand;
            :>> counted = CountedModes::digital;
            :>> schedule {
                attribute april :> rounds {
                    :>> day = DayKind::saturday;
                    :>> month = 4;
                    :>> n = 3;
                    :>> weekday = ();
                    :>> startMinute = 840;
                    :>> endMinute = 2280;
                    :>> band = ();
                }
            }
        }
        attribute iaru70Mgm : Contest {
            :>> id = "iaru_70_mgm";
            :>> name = "IARU R1 70 MHz MGM";
            :>> activity = ();
            :>> cqWords = ();
            :>> bands = "4m";
            :>> duplicateQSORule = DuplicateQSORule::band;
            :>> points = PointsRule::kilometres;
            :>> multipliers = MultiplierRule::gridPerBand;
            :>> counted = CountedModes::digital;
            :>> schedule {
                attribute may :> rounds {
                    :>> day = DayKind::saturday;
                    :>> month = 5;
                    :>> n = 3;
                    :>> weekday = ();
                    :>> startMinute = 840;
                    :>> endMinute = 2280;
                    :>> band = ();
                }
            }
        }
        attribute ft8Activity : Contest {
            :>> id = "ft8_activity";
            :>> name = "FT8 Activity";
            :>> activity = ();
            :>> cqWords = ();
            :>> bands = ("2m", "70cm", "23cm");
            :>> duplicateQSORule = DuplicateQSORule::callsign;
            :>> points = PointsRule::onePerCallsign;
            :>> multipliers = MultiplierRule::gridPerBand;
            :>> counted = CountedModes::digital;
            :>> schedule {
                attribute firstWednesday :> rounds {
                    :>> day = DayKind::everyMonth;
                    :>> month = ();
                    :>> n = 1;
                    :>> weekday = 3;
                    :>> startMinute = 1020;
                    :>> endMinute = 1260;
                    :>> band = "2m";
                }
                attribute secondWednesday :> rounds {
                    :>> day = DayKind::everyMonth;
                    :>> month = ();
                    :>> n = 2;
                    :>> weekday = 3;
                    :>> startMinute = 1020;
                    :>> endMinute = 1260;
                    :>> band = "70cm";
                }
                attribute thirdWednesday :> rounds {
                    :>> day = DayKind::everyMonth;
                    :>> month = ();
                    :>> n = 3;
                    :>> weekday = 3;
                    :>> startMinute = 1020;
                    :>> endMinute = 1260;
                    :>> band = "23cm";
                }
            }
        }
    }
    attribute def ContestSelection {
        doc /* The contest in force and its ContestTimes. */
        attribute contestTimesDaysMax : Integer = 31;
        attribute contestId : String {
            doc /* The id of a contest of the contest file in use. */ }
        attribute start : String {
            doc /* The first minute of the ContestTimes: an instant of UTC to the minute, written
                 YYYY-MM-DDTHH:MMZ. */ }
        attribute 'end' : String {
            doc /* The first minute after the ContestTimes: an instant to the minute, after start
                 and at most contestTimesDaysMax days after it. */ }
    }

    item def SavedOperatingStrategies :> Context {
        doc /* The OperatingStrategies the operator has saved, as the profile keeps them
             (WstxProfileAccess::SavedSharedFiles::operatingStrategies); none while
             WstxSettingsCollections::OperatingStrategiesFile cannot be used. The supervisor
             gives them at station start
             and with every SavedSharedFiles. */
        attribute operatingStrategies : OperatingStrategy[0..*] ordered;
    }
    item def SelectOperatingStrategy :> Command {
        doc /* Make this OperatingStrategy, a built-in or a saved one, the active one, for class
             contest with its contest. It is the one command by which the operator or an
             agent selects the active OperatingStrategy and the contest. Answered by
             OperatingStrategiesStatus or OperatingStrategiesRefused. */
        attribute active : String {
            doc /* The name of a built-in or of a saved OperatingStrategy, exactly as it is
                 written. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute contest : ContestSelection[0..1] {
            doc /* For an OperatingStrategy of class contest: its contest and its
                 ContestTimes. */ }
    }
    item def ContestFile :> Context {
        doc /* The contest file the operator has put in the place of the one the station ships,
             as the profile keeps it for the shack (WstxProfileAccess::SavedSharedFiles
             ::contestFile). The supervisor gives it at station start and with every
             SavedSharedFiles (WstxStationAuthority::'CL-005-08'). */
        attribute contests : Contest[0..*] ordered {
            doc /* Its contests, in its order; none while the operator has put no file in place
                 of the shipped one, and while the one he put cannot be used. */ }
    }
    item def ReadContests :> Read {
        doc /* Ask for the contests with the ContestTimes of each. Answered by ContestList. */
    }

    item def OperatingStrategiesStatus :> Answer, Status {
        doc /* The selection and the built-ins as operatingStrategies holds them when it gives
             it: the Answer to a SelectOperatingStrategy carried out, and, given unasked, the
             Status of what it holds (WstxStrategySelection::'CL-063-03'). */
        ref item request : SelectOperatingStrategy[0..1] {
            doc /* The SelectOperatingStrategy it answers; absent when given unasked. */ }
        attribute active : String { doc /* The active OperatingStrategy, as
                                         SelectOperatingStrategy::active. */ }
        attribute contest : ContestSelection[0..1] {
            doc /* The contest in force; present exactly while the active OperatingStrategy is of
                 class contest. */ }
        attribute builtins : OperatingStrategy[1..*] ordered {
            doc /* Every built-in, Default first, in their order, with their values
                 (WstxStrategySelection::'CL-063-03'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute ended : SelectionEnd[0..1] {
            doc /* Why the selection ended, in the one given unasked when it ends; absent in
                 every other (WstxStrategySelection::'CL-063-03'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    enum def SelectionEnd {
        doc /* Why the selection of the active OperatingStrategy ended without a
             SelectOperatingStrategy. Where several apply to one change, the first of this
             order is given.
             savedLeftOut: the SavedOperatingStrategies leave the active saved OperatingStrategy
             out by its exact name.
             savedChanged: they change its class or the contest it names.
             contestLeftOut: the contest file in use does not contain the contest in force. */
        enum savedLeftOut;
        enum savedChanged;
        enum contestLeftOut;
    }
    attribute def OfferedContestTimes {
        doc /* The ContestTimes of the round of a contest that ScheduleRule offers. */
        attribute start : String { doc /* As ContestSelection::start. */ }
        attribute 'end' : String { doc /* As ContestSelection::'end'. */ }
        attribute band : String[0..1] {
            doc /* The one band of the round. Absent for a round on every band of the
                 contest. */ }
    }
    attribute def ContestOffer {
        doc /* One contest that is offered, with its ContestTimes. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute contest : Contest { doc /* The contest, with its facts. */ }
        attribute contestTimes : OfferedContestTimes[0..1] {
            doc /* Absent for a contest whose day is asked. */ }
    }
    item def ContestList :> Answer {
        doc /* The contests of the contest file in use in its order, each with its
             ContestTimes at the moment of its ReadContests. */
        ref item request : ReadContests { doc /* The ReadContests it answers. */ }
        attribute contests : ContestOffer[1..*] ordered;
    }
    item def OperatingStrategiesRefused :> Refusal {
        doc /* A SelectOperatingStrategy that is not carried out; it changes nothing. */
        ref item request : SelectOperatingStrategy { doc /* The SelectOperatingStrategy it refuses.
                                                          */ }
        attribute field : SelectionField { doc /* The value it is refused by. */ }
    }
    enum def SelectionField {
        doc /* The value by which a SelectOperatingStrategy is refused, as
             WstxStrategySelection::'CL-063-03' says.
             active: it names none of the built-ins and the saved OperatingStrategies.
             contest: its contest does not fit the OperatingStrategy it names. */
        enum active;
        enum contest;
    }

    attribute def AutoOperatingStrategy {
        doc /* What AutoOperation needs of one OperatingStrategy. */
        attribute name : String;
        attribute keys : AutoKeys;
        attribute contest : ContestSelection[0..1] {
            doc /* Present for an OperatingStrategy of class contest: its contest and the
                 ContestTimes in force. */ }
    }
    item def AutoRules :> Status {
        doc /* The rules AutoOperation executes. operatingStrategies gives them at station start and
             whenever one changes. */
        attribute active : AutoOperatingStrategy {
            doc /* The active OperatingStrategy, Default included. */ }
    }
    item def ContestActivity :> Status {
        doc /* The special activity that goes with the contest in force. operatingStrategies gives
             it at station start and whenever it changes; qso uses it as
             WstxSpecialActivities::ActivityInForce says. */
        attribute inForce : Boolean {
            doc /* A contest is in force. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute activity : Activity[0..1] {
            doc /* Contest::activity of the contest in force. Absent while no
                 contest is in force, and for a contest without an activity. */ }
    }

    port def OperatingStrategiesPort {
        doc /* Written from the supervisor's side; operatingStrategies uses the conjugate.
             SavedOperatingStrategies and ContestFile have no answer. A SelectOperatingStrategy
             is answered by
             OperatingStrategiesStatus or OperatingStrategiesRefused that names it, a ReadContests
             by the ContestList that names it; several may be open at once.
             OperatingStrategiesStatus is also given unasked (WstxStrategySelection::'CL-063-03').
             operatingStrategies reports no readiness: it answers at all times. */
        out item saved : SavedOperatingStrategies;
        out item contestFile : ContestFile;
        out item selection : SelectOperatingStrategy;
        out item readContests : ReadContests;
        in item operatingStrategies : OperatingStrategiesStatus;
        in item contests : ContestList;
        in item refused : OperatingStrategiesRefused;
    }
    interface def OperatingStrategiesControl {
        doc /* The supervisor commands operatingStrategies; operatingStrategies answers with what
             it holds. */
        end station : OperatingStrategiesPort;
        end operating : ~OperatingStrategiesPort;
    }
    port def RankingSharePort {
        doc /* Written from the side of operatingStrategies; ranking uses the conjugate.
             RankingRules has no answer. */
        out item rules : RankingRules;
    }
    interface def RankingShare {
        doc /* operatingStrategies gives ranking the RankingRules of the active
             OperatingStrategy. */
        end operating : RankingSharePort;
        end ranking : ~RankingSharePort;
    }
    port def AutoSharePort {
        doc /* Written from the side of operatingStrategies; auto uses the conjugate. AutoRules has
             no answer. */
        out item rules : AutoRules;
    }
    interface def AutoShare {
        doc /* operatingStrategies gives auto the rules of the active OperatingStrategy that
             AutoOperation executes. */
        end operating : AutoSharePort;
        end autoOperation : ~AutoSharePort;
    }
    port def ActivitySharePort {
        doc /* Written from the side of operatingStrategies; qso uses the conjugate.
             ContestActivity has no answer. */
        out item activity : ContestActivity;
    }
    interface def ActivityShare {
        doc /* operatingStrategies gives qso the special activity of the contest in
             force. */
        end operating : ActivitySharePort;
        end qso : ~ActivitySharePort;
    }
}
