package WstxLogPart {
    private import WstxTerms::Service;
    private import WstxLogControl::LogControlPort;
    private import WstxLogControl::NewestLogRecordPort;
    private import WstxLogbook::LogbookFile;
    private import WstxLogControl::Logbook;
    private import WstxOperatingChain::CompletedQSOPort;
    private import WstxOperatingChain::LoggedQSOPort;
    private import WstxOperatingChain::LogbookRecordsPort;
    private import WstxModelBindings::ImplementedIn;

    part def LogService :> Service {
        doc /* The log of the station. It keeps the shack's logbook, saves completed QSOs
             in it, keeps the file in step with the shack's other stations, and answers
             reads, exports and updates of it. */
        @ImplementedIn {
            module = "server/src/log/logbook.rs; server/src/log/logbook_http.rs";
        }
        attribute logbook : Logbook {
            doc /* The shack's logbook as its file has it, which the shack's stations share and
                 change. */ }
        attribute logbookFile : LogbookFile {
            doc /* The names of the logbook file and of its lock file. */ }
        port control : ~LogControlPort {
            doc /* The supervisor: what the station says, the log commands, their
                 answers, and the log's readiness. */ }
        port completed : ~CompletedQSOPort {
            doc /* Qso: the completed QSOs and their answers. The log is ready here in
                 every state: it takes a completed QSO in every state. */ }
        port logged : LoggedQSOPort {
            doc /* Udp and ranking: each completed QSO whose record the log has just saved
                 (WstxLogbook::'CL-010-04'); no record of an update. The log only
                 sends here; nobody uses the log through it. */ }
        port logbookRecords : LogbookRecordsPort {
            doc /* Ranking: the records of the logbook, and the log's readiness. */ }
        port newestRecord : NewestLogRecordPort {
            doc /* Udp: the newest record of the logbook. The log is ready here in every
                 state: it answers each ReadNewestLogRecord in every state, with LogFailed
                 while the logbook is unavailable. */ }
    }
}
