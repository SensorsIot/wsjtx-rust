package WstxCabrilloExport {
    private import ScalarValues::*;
    private import WstxRankingPart::RankingService;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-010-21'> 'A contest\'s QSOs exported as a Cabrillo file' {
        subject ranking : RankingService;
        doc /* When the operator or an agent asks for it (ExportCabrillo), ranking MUST give the
             QSOs of the logbook that start in the ContestTimes the request names as one Cabrillo
             file, as WSJT-X's Export Cabrillo writes it, with the header the shack's settings
             keep, and answer with the file (CabrilloFile, CabrilloLayout), or refuse the
             request, or answer that the logbook could not be read.
             Refused with RankingRefused that names the request, in this order: a start or an
             end that is not an instant of UTC to the minute written YYYY-MM-DDTHH:MMZ,
             contestTimesForm; an end that is not after the start, contestTimesOrder. The second
             is asked only of a start and an end of that form, so the two cannot both apply. A
             refused request makes no check of the logbook and changes nothing.
             The QSOs are the LogRecords of the last whole read of the logbook
             (WstxWorkedSet::'CL-010-13') whose start ('qso_date' and 'time_on') lies from
             ExportCabrillo::contestTimesStart up to, not including,
             ExportCabrillo::contestTimesEnd, in the order of their start, those of the same
             start in the order of the logbook; every station of the shack logs to that one
             logbook. The check of the logbook that CL-010-13
             makes for the request is answered first.
             The header is RankingContext::cabrilloHeader, and the own callsign of the QSO lines
             RankingContext::callsign, as ranking holds them when the request comes.
             Ranking answers CabrilloFailed, and gives no file, while the log is not ready
             (LogReadiness) when the request comes, when the log answers the check made for the
             request with LogFailed, and while ranking has no whole read of the logbook: a file is
             made only from a read that the check has found current. A ContestTimes without a QSO
             gives a file without a QSO line. */
        @FollowsSource { reference = "Cabrillo, version 3.0 (the WWROF specification)"; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/ExportCabrillo.cpp "
                + "(save_log, the header fields the operator gives and keeps in its settings) "
                + "and models/CabrilloLog.cpp (export_qsos and cabrillo_frequency_string, the "
                + "QSO lines)";
        }
        @DiffersFromSource {
            what = "WSJT-X exports the QSOs of its own contest log; ranking exports those of the "
                + "logbook that start in the ContestTimes the operator names, the rule of "
                + "'CL-010-21': every station of the shack logs to that one logbook.";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def CabrilloLayout {
        doc /* The text of a Cabrillo file, as WSJT-X writes it. Every line ends with a line
             feed.
             The line START-OF-LOG:3.0; then the header, one line for each value of
             WstxRankingControl::CabrilloHeader, its tag, ":", a blank and the value, empty
             while absent: LOCATION location, CONTEST contest, CALLSIGN callsign,
             CATEGORY-OPERATOR categoryOperator, CATEGORY-TRANSMITTER categoryTransmitter,
             CATEGORY-POWER categoryPower, CATEGORY-ASSISTED categoryAssisted, CATEGORY-BAND
             categoryBand, CLAIMED-SCORE claimedScore, OPERATORS operators, CLUB club, NAME name,
             ADDRESS address1, ADDRESS address2, in this order; then one QSO line for each QSO;
             then the line END-OF-LOG:.
             A QSO line: "QSO:", a blank, the frequency right-aligned in 5 characters, a blank,
             DG, a blank, 'qso_date' as YYYY-MM-DD, a blank, 'time_on' as HHMM, a blank, the own
             callsign left-aligned in 12 characters, a blank, the QSOExchange transmitted
             left-aligned in 13, a blank, 'call' left-aligned in 12, a blank, and the QSOExchange
             received left-aligned in 13. A value longer than its width is written whole; an absent
             one is empty.
             The frequency: for a LogRecord of a band from 6m up the band's Cabrillo name (6m
             50, 4m 70, 2m 144, 1.25m 222, 70cm 432, 33cm 902, 23cm 1.2G, 13cm 2.3G, 9cm 3.4G,
             6cm 5.7G, 3cm 10G, 1.25cm 24G, 6mm 47G, 4mm 75G, 2.5mm 134G, 2mm 241G, 1mm LIGHT);
             else its freq in whole kHz, cut off; empty without either.
             The QSOExchanges transmitted and received are formed from the LogRecord as the Exchange
             sent and Exchange received of QSO Logged are (WstxUdpMessages::LoggedFields). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/ExportCabrillo.cpp save_log "
                + "and models/CabrilloLog.cpp export_qsos and cabrillo_frequency_string";
        }
    }

    verification <'TC-010-019'> 'The Cabrillo file of a contest\'s QSOs' {
        subject ranking : RankingService;
        @CaseLevel { level = 1; }
        enum def CabrilloQSO {
            enum hfInContestTimes; enum vhfBand; enum outOfContestTimes;
            enum withoutQSOExchange;
        }
        in qso : CabrilloQSO default CabrilloQSO::hfInContestTimes {
            ref varies :> ranking.logbookRecords.records; }
        in header : Boolean default true {
            doc /* false: no value of the header set. */
            ref varies :> ranking.control.context.cabrilloHeader; }
        enum def CabrilloAnswer {
            enum file; enum startNotOfForm; enum endNotAfterStart;
            enum logNotReady; enum checkFailed;
        }
        in answer : CabrilloAnswer default CabrilloAnswer::file {
            ref request :> ranking.control.exportCabrillo;
            ref logReadiness :> ranking.logbookRecords.readiness;
            ref failed :> ranking.logbookRecords.failed; }
        objective { verify 'CL-010-21'; }
    }
}
