package WstxAutoPart {
    private import WstxTerms::Service;
    private import WstxAutoControl::AutoControlPort;
    private import WstxStrategies::AutoSharePort;
    private import WstxDecodedMessages::DecodedMessagesPort;
    private import WstxOperatingChain::RankedActivityPort;
    private import WstxQsoControl::QSOCommandPort;
    private import WstxHearing::OtherStationHearingPort;
    private import WstxModelBindings::ImplementedIn;

    part def AutoService :> Service {
        doc /* The part of AutoOperation: it operates OwnStation as an operator does while it
             is switched on: it gives qso the operator's commands and reads the QSOStatus.
             It saves nothing. */
        @ImplementedIn {
            module = "server/src/operating/auto/automation.rs";
        }
        port control : ~AutoControlPort {
            doc /* The supervisor: AutoOperation's switch, its halt and its context, and
                 AutoOperation's status. */ }
        port rules : ~AutoSharePort {
            doc /* operatingStrategies: the rules of the active OperatingStrategy that
                 AutoOperation executes. */
                 }
        port ranked : ~RankedActivityPort {
            doc /* Ranking: the ranked list of each period's view. */ }
        port decodedMessages : ~DecodedMessagesPort {
            doc /* Rx control: the DecodedMessages of each view, the view, and Rx control's
                 readiness. */ }
        port qso : QSOCommandPort {
            doc /* The QSO's command port, as every operator has it: AutoOperation's commands and
                 their answers, the QSOStatus and the FreeSlotStatus. AutoOperation gives no
                 Tune. */ }
        port hearing : ~OtherStationHearingPort {
            doc /* What the OtherStation of the QSO in progress hears
                 (WstxHearing::OtherStationHearingAnswer): the PSK case of AutoOperation's Tx
                 moves and whether the OtherStation hears the shack's callsign, for the leave
                 rules. */ }
    }
}
