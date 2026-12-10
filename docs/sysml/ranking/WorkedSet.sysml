package WstxWorkedSet {
    private import ScalarValues::*;
    private import WstxRankingPart::RankingService;
    private import WstxRankingControl::WorkedSince;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-010-13'> 'What has been worked' {
        subject ranking : RankingService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, ranking MUST make, from the logbook's records and the
             CountryFile in use, what has been worked and what is confirmed, for each window
             it ranks by, and follow every change of the logbook, of the CountryFile and of
             the window and contest in force (WorkedSet).
             A WorkedSet counts the records of its window (WorkedSince): every record for
             all; for today those whose 'qso_date' is the UTC date of StationTime when the
             set is used; for fromTo those whose 'qso_date' lies from the first to the last
             date, both included.
             A record counts for its keys of WorkedCategory ever; on its effective band
             (LogRecord::band), when it has one; and on that band in its ADIF mode, which
             WstxLogControl::LogRecord::submode defines.
             The keys of a record: callsign, its callsign in upper case; grid, the first four
             characters of its grid in upper case, and none for a record without them; dxcc,
             the name of its callsign's DXCCEntity as the CountryFile writes it
             (DXCCEntity::name), so that a WAEEntity counts apart from its DXCCEntity; continent,
             cqZone and ituZone, those of that DXCCEntity. A callsign without a DXCCEntity counts
             for none of the four DXCCEntity keys.
             The prefix key is that of the callsign in upper case, with the parts P, M, MM, AM, A,
             E, J, QRP, B and R dropped. One part left: its letters and digits up to its last
             digit, and without a digit its first two characters and 0. A part and a single
             digit: the part's prefix with that digit in the place of its last digit.
             Otherwise the prefix of the shorter of the first two parts, the left one when
             they are equally long.
             For a callsign a WorkedSet also gives its WorkedBeforeResult for a band and an
             OperatingMode, whether a record with it has no grid, and the US state of its latest
             record that names one ('state'): by 'qso_date', a confirmed record before one that
             is not, and of the same date and confirmation the later in the logbook; the state
             is read from every record of the logbook, whatever the window.
             A key is confirmed in a scope when a confirmed record (one that LogRecord counts as
             confirmed: Y or V in one of its three QSL fields) counts for it there.
             WorkedBeforeResult is told by the callsign without regard to letter case; a record
             whose effective band (WstxLogControl::LogRecord::band) is unknown is never on this
             band.
             Ranking reads the logbook on logbookRecords only while the log reports itself
             ready (LogReadiness::ready).
             It reads every record (ReadLogbook from index 0, without count) when the log
             first reports itself ready (the LogReadiness of CL-010-23), after each
             LoggedQSO on logged (the QSO CL-010-04 has just saved), and when a check
             finds a change. A check is a ReadLogbook with count 0, made with each PeriodSpan,
             each EvaluateRequest and each ExportCabrillo that is not refused, and at no other
             time. The logbook has changed when LogbookRecordsAnswer::changes differs from that of
             the last whole read. Until a whole read has been answered by a
             LogbookRecordsAnswer, each check is a whole read. Ranking makes its WorkedSets and
             the contest count (WstxContestRanking::'CL-063-09') anew from the last whole read
             and the CountryFile in use: after each whole read, after each CountryFileStatus that
             WstxCountryFile::'CL-055-03' gives, after each RankingRules that
             WstxStrategySelection::'CL-097-10' gives with another window or another contest
             in force, and for today when the UTC date of StationTime is another than when
             the set was made.
             The check made for a PeriodSpan, an EvaluateRequest or an ExportCabrillo is
             answered before ranking evaluates that view or that request or answers that
             export (WstxValueOrder::'CL-039-02', WstxValueOrder::'CL-097-14',
             WstxCabrilloExport::'CL-010-21'): when it finds a change, the sets and the count
             are first made anew from the new whole read. For a request whose draft has another
             window, and for a draft of class contest of another contest, ranking makes that
             window's set and that contest's count for the request.
             While the log is not ready no check is made. A LogFailed, and a log that is not
             ready, leave the last whole read, its sets and the count as they are, and a view
             or a request is evaluated with them; that the logbook cannot be read is the log's
             error, which the log reports (LogReadiness) and the station shows. Before the
             first whole read ranking has no WorkedSet and no count.
             Ranking takes a callsign's DXCCEntity from the DXCCEntityAnswer to its
             DXCCEntityRequest (WstxCountryFileControl::CountryFilePort answers it before
             ranking takes another event); after a CountryFileStatus it uses no answer that came
             before it. */
        assume WstxLogbook::'CL-010-23' { in :>> log = backend.log; in :>> backend = backend; }
        assume WstxLogbook::'CL-010-04' { in :>> log = backend.log; in :>> backend = backend; }
        assume WstxCountryFile::'CL-055-03' { in :>> profile = backend.profile; }
        assume WstxStrategySelection::'CL-097-10' {
            in :>> operatingStrategies = backend.operating.operatingStrategies;
            in :>> backend = backend; }
        require WstxContestRanking::'CL-063-09' { in :>> ranking = ranking; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: WorkedBefore and LogBook::match "
                + "with highlighting by mode off, which the scope of a band in any OperatingMode "
                + "follows";
        }
        @FollowsSource {
            reference = "The rules of the CQ WPX contest: the prefix, as the station applies "
                + "them";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-011-003'> 'What has been worked and confirmed, per window' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def WindowCase { enum 'all'; enum today; enum fromTo; }
        enum def RecordKind {
            enum confirmed; enum unconfirmed; enum withoutBand; enum withoutGrid;
            enum callsignWithoutDXCCEntity;
            enum waeEntity;
            enum lowerCaseCallsign;
            enum withUSState;
        }
        enum def ChangeTrigger {
            enum none; enum logChangedBeforeCheck; enum loggedHere; enum countryFileChanged;
            enum logFailed; enum logNotReady;
            enum dateChanged { doc /* Needs the window today. */ }
            enum rulesChanged {
                doc /* A RankingRules that brings another window or another contest in
                     force. */ }
            enum draftWindow { doc /* Needs a request whose draft has another window. */ }
        }
        in window : WindowCase default WindowCase::'all' { ref varies :> ranking.rules.rules; }
        in records : RecordKind default RecordKind::confirmed {
            ref varies :> ranking.logbookRecords.records; }
        in change : ChangeTrigger default ChangeTrigger::none {
            ref records :> ranking.logbookRecords.records; ref logged :> ranking.logged.logged;
            ref fileStatus :> ranking.countryFile.fileStatus;
            ref failed :> ranking.logbookRecords.failed;
            ref logReadiness :> ranking.logbookRecords.readiness; ref time :> ranking.time.time;
            ref evaluate :> ranking.control.evaluate; ref rules :> ranking.rules.rules; }
        objective { verify 'CL-010-13'; }
    }

    enum def WorkedCategory {
        doc /* The keys a logged QSO counts for; WstxWorkedSet::'CL-010-13' forms them. */
        enum callsign;
        enum grid;
        enum dxcc;
        enum continent;
        enum cqZone;
        enum ituZone;
        enum prefix;
    }
    attribute def Standing {
        doc /* Whether a key is in the logbook, and whether a confirmed QSO has it. */
        attribute worked : Boolean;
        attribute confirmed : Boolean { doc /* Never true without worked. */ }
    }
    attribute def WorkedSet {
        doc /* What the logbook contains for the records of one window and the CountryFile
             in use, as WstxWorkedSet::'CL-010-13' makes it: a Standing for each key of each
             WorkedCategory, ever, on a band in any OperatingMode and on a band in an OperatingMode;
             and for a callsign its WorkedBeforeResult, whether a record with it has no grid, and
             its US state. */
        attribute window : WorkedSince { doc /* The window it counts. */ }
    }
    enum def WorkedBeforeResult {
        doc /* A callsign against the logbook, for one band and one OperatingMode, by the basis
             notWorked.
             notWorked: not WorkedBefore for the callsign in the scope ever.
             workedThisBandAndOperatingMode: WorkedBefore for the callsign on this band in this
             OperatingMode.
             workedOtherBandOrOperatingMode: WorkedBefore for the callsign, and not on this band
             in this OperatingMode. */
        enum notWorked;
        enum workedOtherBandOrOperatingMode;
        enum workedThisBandAndOperatingMode;
    }
}
