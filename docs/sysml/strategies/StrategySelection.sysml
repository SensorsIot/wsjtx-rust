package WstxStrategySelection {
    private import ScalarValues::*;
    private import WstxStrategiesPart::OperatingStrategiesService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-216-01'> 'A built-in changed in place and set back' {
        subject operatingStrategies : OperatingStrategiesService;
        doc /* When the operator changes a built-in OperatingStrategy, or asks for its
             "Factory reset" and confirms it, operatingStrategies MUST hold that built-in with the
             values he gave it, or again with the values it ships with, saved with the operator's
             OperatingStrategies, so that it is the same after every stop of the station and at
             every station of the shack.
             Default (BuiltinOperatingStrategies::defaultName) is a built-in like the others. A
             built-in keeps its name and its class, and for class contest its contest, and is
             never deleted: OperatingStrategiesStatus::builtins gives every built-in, changed or
             not.
             A changed built-in is a saved OperatingStrategy with exactly that built-in's name,
             class and contest, which the operator saves as he saves one of his own (a
             CreateEntry or an UpdateEntry of the saved OperatingStrategies,
             WstxSettingsCollections::'CL-039-01'); its "Factory reset" is the DeleteEntry of
             that saved one, which the operator gives only with his confirmation. Without the
             confirmation nothing changes.
             Of the SavedOperatingStrategies that CL-063-03 takes, operatingStrategies takes one
             with exactly a built-in's name, class and contest as that built-in's values: it
             stands in OperatingStrategiesStatus::builtins in that built-in's place, is selected
             by that name as the built-in, and is no saved OperatingStrategy of its own. A
             built-in without such a one has the values it ships with
             (BuiltinOperatingStrategies).
             A change of a built-in's values, and its "Factory reset", gives
             OperatingStrategiesStatus unasked with the new builtins (CL-063-03); of the active
             built-in it leaves the selection as it is and gives anew each share whose values
             change (CL-097-10).
             While the contest file in use does not contain the contest of a changed built-in
             of class contest, that saved OperatingStrategy is one of the operator's own, kept
             (CL-098-02) under the name the SavedOperatingStrategies give it. That is its own
             name, and it is that built-in changed again once a file in use contains the
             contest; but where a built-in of the file in use has its name with another
             contest, the profile gives it under another name ('<name> copy',
             WstxProfileDocument::'CL-005-01' step 11), under which it is one of the
             operator's own.
             An OperatingStrategy the operator or an agent created has no shipped values and no
             "Factory reset". */
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-216-001'> 'A built-in changed, and set back by its Factory reset' {
        subject operatingStrategies : OperatingStrategiesService;
        @CaseLevel { level = 1; }
        enum def BuiltinChange { enum changed; enum factoryReset; }
        in change : BuiltinChange default BuiltinChange::changed {
            ref varies :> operatingStrategies.control.saved; }
        in active : Boolean default false {
            doc /* true: the built-in changed is the active OperatingStrategy. */
            ref varies :> operatingStrategies.control.selection; }
        objective { verify 'CL-216-01'; }
    }

    requirement <'CL-098-02'> 'The contests from the contest file' {
        subject operatingStrategies : OperatingStrategiesService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, operatingStrategies MUST know the contests from one contest
             file in use, the one the station ships or one the operator has put in its place,
             and give ranking, auto and qso what each takes of them (ContestFile, ContestTable).
             A contest file is a list of Contests, each with the facts of its official rules
             in the form of Contest, in the order in which they are offered; no two have one
             id, nor one name letter case aside (Contest::name). The one the station ships
             contains the contests of the ContestTable.
             A contest file the operator puts in place of the one in use is refused while a
             contest is in force at any station of the shack, and otherwise taken
             (WstxSettingsCollections::'CL-005-18'); a UseShippedContests and a saved contest
             file that cannot be used change the file in use also while one is in force.
             The file in use is the ContestFile the supervisor last gave
             (WstxStationAuthority::'CL-005-08'), at station start and with every change of the
             shack's files; while it has no contest, because the operator has put no file in
             place of the shipped one or the one he put cannot be used, the shipped file is in
             use.
             A change of the file in use applies at once: the built-ins of class contest are those
             of its contests (BuiltinOperatingStrategies), and OperatingStrategiesStatus is given
             unasked when they change (CL-063-03); a ReadContests is answered with its contests;
             and each share whose values change is given anew (CL-097-10). When a new file in
             use does not contain the contest in force, or the contest of the active
             OperatingStrategy, the selection ends as CL-063-03 ends it when the saved
             OperatingStrategies leave its OperatingStrategy out: Default is active, no
             contest is in force, and OperatingStrategiesStatus is given unasked with the
             cause contestLeftOut (OperatingStrategiesStatus::ended).
             A saved OperatingStrategy whose contest the file in use does not contain is kept,
             with its values, under the name the SavedOperatingStrategies give it (CL-216-01):
             it cannot be selected (CL-063-03) until a file in use contains its contest
             again.
             What each part takes: ranking every Contest of the file in use
             (WstxRankingControl::RankingRules::contests), by which it counts and ranks under a
             contest and judges a contest's own CQ word; qso the special activity of the
             contest in force (ContestActivity); auto takes nothing of it. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-098-021'> 'The contests of the contest file in use' {
        subject operatingStrategies : OperatingStrategiesService;
        @CaseLevel { level = 1; }
        enum def FileInUse { enum shipped; enum operatorsFile; }
        enum def FileChange {
            enum none; enum changedKeepsContest;
            enum leavesOutContestInForce { doc /* Needs a contest in force. */ }
            enum leavesOutSavedContest {
                doc /* Needs a saved OperatingStrategy of class contest, a changed built-in
                     among them, whose contest the new file does not contain. */ }
        }
        in file : FileInUse default FileInUse::shipped {
            ref varies :> operatingStrategies.control.contestFile; }
        in change : FileChange default FileChange::none {
            ref varies :> operatingStrategies.control.contestFile;
            ref variesToo :> operatingStrategies.control.selection; }
        objective { verify 'CL-098-02'; }
    }

    requirement <'CL-063-03'>
        'The OperatingStrategies and contests held, and the active one selected' {
        subject operatingStrategies : OperatingStrategiesService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, operatingStrategies MUST hold the built-in
             OperatingStrategies, the operator's own and the contests the station knows, take
             the operator's selection of the active OperatingStrategy and the contest, put a
             contest in force only with its ContestTimes and with an active OperatingStrategy of
             class contest for that contest, hold the selection until the next one or until the
             saved OperatingStrategies leave its OperatingStrategy out or change its class or
             contest, or the contest file in use leaves its contest out, and answer each
             ReadContests with every contest and the ContestTimes of its round that runs or
             comes next at StationTime.
             The process starts with the StationRun, which takes the first
             OperatingStrategiesStatus, and ends with the station.
             The saved OperatingStrategies are those of the SavedOperatingStrategies the
             supervisor last gave (WstxStationAuthority::'CL-005-08'), at station start and with
             every SavedSharedFiles.
             The built-in OperatingStrategies (BuiltinOperatingStrategies) stand beside the
             saved ones, each selected by its name as a saved one is;
             OperatingStrategiesStatus::builtins gives every built-in, Default first, in their
             order, with their values. A built-in keeps the values it ships with until the
             operator changes it in place: a saved OperatingStrategy with exactly its name, class
             and contest is its change (CL-216-01); a saved OperatingStrategy with the values of
             a built-in and another name is a saved one like any other.
             One OperatingStrategy is always active. At station start Default
             (BuiltinOperatingStrategies::defaultName) is active and no contest is in force; no
             earlier selection is restored, and the settings keep none.
             A SelectOperatingStrategy is carried out when its active is exactly the name of a
             built-in or of a saved OperatingStrategy, and its contest is absent for an
             OperatingStrategy that is not of class contest and a ContestSelection of the contest
             the OperatingStrategy names for one of class contest, which the contest file in use
             contains (CL-098-02).
             Otherwise it is refused with OperatingStrategiesRefused that names it, by the first
             that applies, and the order counts: active names none of them, field active; a contest
             with an OperatingStrategy that is not of class contest, a contest of another contest
             than the OperatingStrategy names or of one the contest file in use does not contain,
             or an OperatingStrategy of class contest without one, field contest. The two
             cannot both apply: a contest is judged against the OperatingStrategy that active
             names, and an active that names none has none. A refused
             SelectOperatingStrategy changes nothing.
             The ContestTimes are the operator's: they need not be those ScheduleRule offers, and
             they may lie in the past.
             A SelectOperatingStrategy carried out becomes the selection and is answered by one
             OperatingStrategiesStatus that names it, which is also the view; a selection of an
             OperatingStrategy that is not of class contest ends the contest in force.
             When SavedOperatingStrategies leave the active saved OperatingStrategy out by its
             exact name (a change of its letter case among them), or change its class or the
             contest it names, the selection ends: Default is active, no contest is in force,
             and OperatingStrategiesStatus is given unasked with the cause savedLeftOut or
             savedChanged (OperatingStrategiesStatus::ended). Every other change of the saved
             OperatingStrategies leaves the selection as it is.
             OperatingStrategiesStatus is given unasked at station start and whenever what it
             holds changes otherwise than by a SelectOperatingStrategy: when the selection ends,
             and when the built-ins change, a built-in's values changed or set back (CL-216-01)
             or the built-ins of class contest of another contest file in use (CL-098-02). Its
             ended names the cause in the one given when the selection ends, and is absent in
             every other.
             The contests are those of the contest file in use, each known by the facts of its
             official rules (CL-098-02). A ReadContests is answered by the ContestList that names
             it, with every contest of that file in its order, each with its Contest and its
             OfferedContestTimes. The moment is the StationTime
             operatingStrategies reads (ReadTime on time) when the ReadContests comes, in UTC. The
             ContestTimes offered are those of the round, of those ScheduleRule gives that have not
             ended at that moment, that starts first, with the band of that round where it
             has one: a round that runs is offered until its end, from its end the next one.
             A contest whose day is asked has none. Every contest is offered to every
             station, whatever its place or the class of its entry. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        require 'CL-216-01' { in :>> operatingStrategies = operatingStrategies; }
        assume 'CL-098-02' {
            in :>> operatingStrategies = operatingStrategies; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-032'>
        'A selection carried out, refused and ended, and the contests offered' {
        subject operatingStrategies : OperatingStrategiesService;
        @CaseLevel { level = 1; }
        enum def SelectedOperatingStrategy {
            enum operatingStrategy;
            enum contest { doc /* With its contest and its ContestTimes. */ }

            enum afterContest {
                doc /* An OperatingStrategy of class operatingStrategy, Default among them,
                     selected while a contest is in force: the contest ends. */ }
        }
        enum def SelectionCause {
            enum select;
            enum readContests;
            enum savedLeavesOut {
                doc /* Needs a saved OperatingStrategy active, which the SavedOperatingStrategies
                     leave out. */ }
            enum savedChangesClassOrContest {
                doc /* Needs a saved OperatingStrategy active, whose class or contest the
                     SavedOperatingStrategies change. */ }
            enum savedChangesOther;
        }
        enum def RoundMoment {
            enum beforeRound;
            enum duringRound { doc /* Needs the trigger readContests. */ }
            enum atRoundEnd { doc /* Needs the trigger readContests. */ }
        }
        in selected : SelectedOperatingStrategy
            default SelectedOperatingStrategy::operatingStrategy {
            ref varies :> operatingStrategies.control.selection; }
        in cause : SelectionCause default SelectionCause::select {
            ref selection :> operatingStrategies.control.selection;
            ref saved :> operatingStrategies.control.saved;
            ref contests :> operatingStrategies.control.readContests; }
        in moment : RoundMoment default RoundMoment::beforeRound {
            ref time :> operatingStrategies.time.time; }
        objective { verify 'CL-063-03'; }
    }

    requirement <'CL-097-10'> 'Each function given its share of the active OperatingStrategy' {
        subject operatingStrategies : OperatingStrategiesService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, operatingStrategies MUST give ranking, auto and qso
             each its share of the active OperatingStrategy (RankingRules, AutoRules,
             ContestActivity): at station start, and again each share whenever one of its
             values changes, and only then.
             The process starts with the StationRun and ends with the station.
             The shares follow the active OperatingStrategy and the contest in force as
             operatingStrategies holds them by CL-063-03. Their values can change when a
             SelectOperatingStrategy is carried out, when the selection ends, when
             SavedOperatingStrategies change a value of the active OperatingStrategy (of a
             built-in too, CL-216-01), and when the contest file in use changes (CL-098-02); a
             share whose values stay as they were is not given again.
             RankingRules::active is the OperatingStrategyRules of the active OperatingStrategy
             (WstxStrategies::OperatingStrategy), its ContestInForce for class contest with the
             ContestTimes of the contest in force; RankingRules::contests the contests of the
             contest file in use (CL-098-02).

             AutoRules::active is the AutoOperatingStrategy of the active OperatingStrategy: its
             name, OperatingStrategy::autoOperation as keys, and for class contest its
             ContestSelection.
             ContestActivity::inForce is true while a contest is in force, and activity is
             then that contest's Contest::activity; a contest without one gives none.
             A function is given its own share and no other value of an OperatingStrategy. */
        assume 'CL-063-03' {
            in :>> operatingStrategies = operatingStrategies;
            in :>> backend = backend;
        }
        assume 'CL-098-02' {
            in :>> operatingStrategies = operatingStrategies; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-097-021'> 'Each function given its share' {
        subject operatingStrategies : OperatingStrategiesService;
        @CaseLevel { level = 1; }
        enum def ActiveClass {
            enum operatingStrategy;
            enum contest;
            enum afterContest {
                doc /* An OperatingStrategy of class operatingStrategy, Default among them,
                     selected while a contest with its special activity is in force: the contest
                     ends. */ }
        }
        enum def ShareTrigger {
            enum select;
            enum rankingRulesChanged { doc /* Needs a saved OperatingStrategy active. */ }
            enum autoKeysChanged { doc /* Needs a saved OperatingStrategy active. */ }
            enum otherOperatingStrategyChanged;
            enum selectionEnded { doc /* Needs a saved OperatingStrategy active. */ }
            enum contestFileChanged;
        }
        in active : ActiveClass default ActiveClass::operatingStrategy {
            ref varies :> operatingStrategies.control.selection; }
        in activity : Boolean default true {
            doc /* false: a contest without a special activity; needs active contest. */
            ref varies :> operatingStrategies.control.selection; }
        in trigger : ShareTrigger default ShareTrigger::select {
            ref selection :> operatingStrategies.control.selection;
            ref saved :> operatingStrategies.control.saved;
            ref contestFile :> operatingStrategies.control.contestFile; }
        assert constraint activityNeedsContest { activity or active == ActiveClass::contest }
        objective { verify 'CL-097-10'; }
    }
}
