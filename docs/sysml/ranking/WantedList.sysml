package WstxWantedList {
    private import ScalarValues::*;
    private import WstxRankingPart::RankingService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-124-02'> 'A wanted station ranked first' {
        subject ranking : RankingService;
        doc /* In each evaluation it makes, ranking MUST give a wanted OtherStation whose
             DecodedMessage can be called a rank before every OtherStation that is not wanted,
             under every OperatingStrategy and contest, so that AutoOperation calls it first,
             until a QSO with it is QSOLogged.
             The wanted list is RankingContext::wanted as ranking holds it for the evaluation. An
             entry matches a callsign as an entry of the ignore list matches it
             (WstxIgnoreLists::'CL-042-09'). An OtherStation is wanted while an entry matches its
             callsign and the last whole read of the logbook (WstxWorkedSet::'CL-010-13') holds
             no QSO with that callsign whose start ('qso_date' and 'time_on') lies at or after
             the entry's addedUTCMs, on any band and in any OperatingMode; before the first whole
             read every OtherStation that an entry matches is wanted.
             A DecodedMessage of a wanted OtherStation can be called when the tests made before
             the wanted line (WstxValueOrder::'CL-097-02', under a contest
             WstxContestRanking::'CL-063-04') pass it: no entry of the ignore list matches the
             callsign, the DecodedMessage is no CQ that WstxValueOrder::'CL-039-03' leaves to
             others, the callsign is not the shack's, the station's band is one of the
             OperatingStrategy's bands while it has bands, and under a contest the band is known
             and one of the contest's; and when its callsign passes the callsign guard of
             WstxValueOrder::'CL-097-02' and it is a CQ, an RR73, an RRR or a 73 to another
             callsign than the shack's, or a message to the shack's callsign. Every other test,
             treat73AsCQ, callingStationsFirst, the other lines of the OperatingStrategy's
             filter and the contest's tests after the wanted line, leaves it its rank. Its
             RankingResult is of the kind wanted (RankingResultKind::wanted), and its why is
             WhyText::wanted, the entry and close; of several entries that match, the callsign
             itself is named before a pattern, and of several patterns the first in the order of
             callsigns of WstxValueOrder::'CL-097-03'. Every other DecodedMessage of a wanted
             OtherStation is ranked as that of any other OtherStation. */
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-124-001'> 'A wanted station ranked first while it can be called' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def WantedEntryForm { enum exactCallsign; enum pattern; enum exactAndPattern; }
        enum def WantedMessage {
            enum cq; enum signoffToOther; enum callsOwnCallsign;
            enum greyCQ { doc /* Needs a CQDirective that leaves the station out. */ }
            enum ignored { doc /* Needs an entry of the ignore list that matches it. */ }
            enum offBand { doc /* Needs an OperatingStrategy with bands. */ }
        }
        enum def WantedLogbook {
            enum noQSO; enum qsoBeforeAdded; enum qsoAfterAdded;
            enum noWholeRead { doc /* Needs a log that answers the first whole read with
                                    LogFailed. */ }
        }
        in form : WantedEntryForm default WantedEntryForm::exactCallsign {
            ref varies :> ranking.control.context.wanted; }
        in 'message' : WantedMessage default WantedMessage::cq {
            ref decodedMessage :> ranking.decodedMessages.decodedMessage;
            ref rules :> ranking.rules.rules; ref context :> ranking.control.context; }
        in logbook : WantedLogbook default WantedLogbook::noQSO {
            ref records :> ranking.logbookRecords.records;
            ref failed :> ranking.logbookRecords.failed; }
        in contest : Boolean default false { ref varies :> ranking.rules.rules; }
        objective { verify 'CL-124-02'; }
    }

    requirement <'CL-124-03'> 'A worked exact callsign taken off the wanted list' {
        subject ranking : RankingService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, ranking MUST report each exact entry of the wanted list
             with whose callsign a QSO that starts at or after the entry's addedUTCMs is
             QSOLogged, on any band and in any OperatingMode, so that the entry is taken off the
             list; a pattern stays until the operator takes it off.
             An entry is exact when it contains neither "*" nor "?"; it matches that callsign only
             ('CL-124-02'), so that a QSO with K1ABC/P leaves the entry K1ABC on the list.
             Ranking gives WantedWorked via control, naming the entry, for each exact entry of
             the wanted list of the latest RankingContext that WstxStationAuthority::'CL-005-08'
             gives, for which the last whole read of the logbook that
             WstxWorkedSet::'CL-010-13' makes holds such a QSO: after each whole read and after
             each RankingContext, for as long as the entry is on the list. A QSO counts whichever
             station of the shack logged it, also one of another logging program's ADIF file
             (WstxRequirements::'FR-034'). A pattern is never named: an OtherStation it matches
             stops being wanted by 'CL-124-02'. */
        assume WstxWorkedSet::'CL-010-13' { in :>> ranking = ranking; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-124-002'> 'A worked exact entry reported, a pattern kept' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def WorkedEntry {
            enum exactWorked; enum exactWorkedBeforeAdded; enum exactWorkedWithSuffix;
            enum patternWorked;
        }
        enum def WorkedTrigger { enum wholeRead; enum context; }
        in listEntry : WorkedEntry default WorkedEntry::exactWorked {
            ref context :> ranking.control.context.wanted;
            ref records :> ranking.logbookRecords.records; }
        in trigger : WorkedTrigger default WorkedTrigger::wholeRead {
            ref records :> ranking.logbookRecords.records; ref context :> ranking.control.context;
            ref logged :> ranking.logged.logged; }
        objective { verify 'CL-124-03'; }
    }
}
