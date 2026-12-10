package WstxQsoPart {
    private import WstxTerms::Service;
    private import WstxQsoControl::QSOControlPort;
    private import WstxStationTime::StationTimePort;
    private import WstxStrategies::ActivitySharePort;
    private import WstxDecodedMessages::DecodedMessagesPort;
    private import WstxDisplayData::DisplayDataPort;
    private import WstxOperatingChain::MessageToSendPort;
    private import WstxOperatingChain::CompletedQSOPort;
    private import WstxModeProcessing::PackProcessing;
    private import WstxRankingControl::CQDirectivePort;
    private import WstxQsoControl::FoxVerificationPort;
    private import WstxModelBindings::ImplementedIn;

    part def QSOService :> Service {
        doc /* The QSO, and where it transmits. */
        @ImplementedIn {
            module = "server/src/operating/qso/contact.rs; "
                + "server/src/operating/qso/contact_http.rs; "
                + "server/src/operating/qso/freeslot.rs";
        }
        port operations : ~QSOControlPort {
            doc /* Whoever operates the station, on each connection joined to this port
                 (WstxOperatingPart::OperatingService): one brings the QSO's context, the end
                 of the StationRun and the commands that pass the supervisor's door, another
                 brings commands only;
                 the QSO takes the commands of all one at a time, each against its
                 revision (WstxStandardQso::'CL-010-27'). Each QSOAnswer goes back on the
                 connection its command came on; QSOStatus and FreeSlotStatus go on every one. */ }
        port time : ~StationTimePort {
            doc /* The clock: StationTime. A ClockReadiness changes nothing in the QSO;
                 a clock that is not ready reaches it as Tx control's reason. */ }
        port activity : ~ActivitySharePort;
        port txControl : MessageToSendPort;
        port completed : CompletedQSOPort;
        port decodedMessages : ~DecodedMessagesPort {
            doc /* The DecodedMessages: the OtherStation's messages and the stations decoded in a
                 period. */
        }
        port display : ~DisplayDataPort {
            doc /* The detailed spectrum rows, whose levels the FreeSlots judge
                 (WstxHoldTx::'CL-065-01'). */
        }
        port cqDirective : ~CQDirectivePort {
            doc /* Ranking: whether the CQ of a selected DecodedMessage is for the station. */
        }
        port foxVerification : FoxVerificationPort {
            doc /* The service that checks a Fox's code (WstxSpecialActivities::'CL-024-07'). */ }
        port pack : PackProcessing {
            doc /* Whether a text can be transmitted, and as which text it goes on the air:
                 every message a QSO or the OwnCQ would transmit is asked before it is set. */
        }
    }
}
