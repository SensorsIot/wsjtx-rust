package WstxOperatingChain {
    private import WstxTerms::Answer;
    private import WstxTerms::Refusal;
    private import WstxTerms::Failure;
    private import WstxTerms::Command;
    private import WstxTerms::Directive;
    private import WstxTerms::Status;
    private import ScalarValues::*;
    private import WstxRankingControl::RankedList;
    private import WstxLogControl::LogRecord;
    private import WstxLogControl::ReadLogbook;
    private import WstxLogControl::LogbookRecordsAnswer;
    private import WstxLogControl::LogFailed;
    private import WstxLogControl::LogRefusalReason;
    private import WstxLogControl::LogFailureReason;
    private import WstxLogControl::LogReadiness;
    private import WstxTransmitControl::SetTune;
    private import WstxTransmitControl::WithdrawRequest;
    private import WstxTransmitControl::CommandAnswer;
    private import WstxTransmitControl::TransmitOutcome;
    private import WstxTransmitControl::TransmitStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    doc /* What passes along the operating chain: the ranked list from ranking to auto,
         the messages of a QSO to Tx control, a completed QSO
         to the log, and what the log tells ranking and the programs told of a QSO. */

    port def RankedActivityPort {
        doc /* Written from ranking's side; auto uses the conjugate. */
        out item ranked : RankedList;
    }
    interface def RankedActivity {
        doc /* The ranked list of each evaluation, from ranking to auto. */
        end ranking : RankedActivityPort;
        end auto : ~RankedActivityPort;
    }
    port def MessageToSendPort {
        doc /* Written from qso's side; Tx control uses the conjugate. SetTune and
             WithdrawRequest are each answered by one CommandAnswer, which names its
             command (CommandAnswer::request). At most one command of each kind is open at
             a time, with one exception: while a SetTune that switches on is open, a SetTune
             that switches off may be sent.
             A TransmitOutcome names its request by the sequence the request carried. */
        out item request : TransmitRequest;
        out item withdraw : WithdrawRequest;
        out item tune : SetTune;
        in item answer : CommandAnswer;
        in item outcome : TransmitOutcome;
        in item status : TransmitStatus {
            doc /* The transmitter state, and whether Tx control is ready here. */ }
    }
    interface def MessageToSend {
        doc /* The next message of a QSO and its period, its withdrawal and the Tune
             tone, from qso to Tx control; and the outcomes and the transmitter
             state, from Tx control to qso. */
        end qso : MessageToSendPort;
        end txControl : ~MessageToSendPort;
    }
    port def CompletedQSOPort {
        doc /* Written from qso's side; the log uses the conjugate. Each CompletedQSO is
             answered once, in the order the QSOs came, by a LogAnswer, a
             CompletedQSORefused or a CompletedQSOFailed that names it. */
        out item qso : CompletedQSO;
        in item answer : LogAnswer;
        in item refused : CompletedQSORefused;
        in item failed : CompletedQSOFailed;
    }
    item def CompletedQSO :> Command {
        doc /* A QSO that is QSOCompleted (WstxQsoControl::QSOCompleted), which qso hands to
             the log: its LogRecord, within what LogRecord allows, with every field but those
             the log fills from the settings (WstxLogbook::'CL-010-04'). */
        attribute record : LogRecord;
    }
    item def LogAnswer :> Answer {
        doc /* The log took the completed QSO: its LogRecord is saved, or waits to be saved. */
        ref item qso : CompletedQSO { doc /* The QSO it answers. */ }
    }
    item def CompletedQSORefused :> Refusal {
        doc /* The log refused the completed QSO: it is with the same OtherStation again.
             Nothing is saved or changed. */
        ref item qso : CompletedQSO { doc /* The QSO it refuses. */ }
        attribute reason : LogRefusalReason = LogRefusalReason::sameStationAgain;
    }
    item def CompletedQSOFailed :> Failure {
        doc /* The log took the completed QSO and could not save it: the logbook is
             unavailable, and the LogRecord is given up. */
        ref item qso : CompletedQSO { doc /* The QSO it answers. */ }
        attribute reason : LogFailureReason = LogFailureReason::storageUnavailable;
    }
    interface def CompletedQSOLink {
        doc /* A completed QSO, and the log's answer (WstxStandardQso::'CL-085-02'). */
        end producer : CompletedQSOPort;
        end consumer : ~CompletedQSOPort;
    }
    port def LoggedQSOPort {
        doc /* Written from the log's side; the consumer uses the conjugate. */
        out item logged : LoggedQSO;
    }
    item def LoggedQSO :> Status {
        doc /* A completed QSO that the log has just made QSOLogged
             (WstxLogControl::QSOLogged, WstxLogbook::'CL-010-04'), given once; no record of
             an update is given. */
        attribute record : LogRecord;
    }
    interface def LoggedQSOLink {
        doc /* Each completed QSO the log has just saved, from the log to a part that is
             told of it. */
        end log : LoggedQSOPort;
        end consumer : ~LoggedQSOPort;
    }

    port def LogbookRecordsPort {
        doc /* Written from the log's side; ranking uses the conjugate. Each ReadLogbook is
             answered once, by a LogbookRecordsAnswer that names it, or by a LogFailed that
             names it when the log cannot read the logbook file: while the logbook is
             unavailable, or when a blockage of the file outlasts the tries
             (WstxLogbook::'CL-010-23'). */
        out item readiness : LogReadiness {
            doc /* Whether the log is ready. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        in item read : ReadLogbook;
        out item records : LogbookRecordsAnswer;
        out item failed : LogFailed;
    }
    interface def LogbookRecordsLink {
        doc /* The LogRecords of the logbook, and the log's readiness, from log to ranking. */
        end log : LogbookRecordsPort;
        end ranking : ~LogbookRecordsPort;
    }

    item def TransmitRequest :> Command {
        doc /* A message of a QSO in progress or of a CQ to put on the air in a period. qso
             sends one for nothing else: a reconnect of a browser, a reload of its page, a
             restart of the station or the return of the radio creates none. Which request
             Tx control admits and how it goes on the air are Tx control's
             (WstxTransmitState::'CL-009-03' with its state machine Transmitter). */
        attribute qsoId : String {
            doc /* The identity of the QSO or the CQ whose message it is
                 (WstxQsoControl::QSO::id or WstxQsoControl::OwnCQ::id). */ }
        attribute requestSequence : Integer {
            doc /* The number its TransmitOutcome names (WstxQsoTransmit::'CL-010-03'). */ }
        attribute operatingMode : WstxModeProcessing::OperatingMode;
        attribute periodStartUTCMs : Integer {
            doc /* The start of the period to transmit it in, on StationTime. */ }
        attribute messageText : String { doc /* The message to encode. */ }
        attribute txOffsetHz : Integer {
            doc /* Its TxOffset: where its lowest tone lies
                 (WstxQsoControl::QSOStatus::txOffsetHz). */ }
    }
}
