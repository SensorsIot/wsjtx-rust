package WstxKeying {
    private import WstxTerms::Directive;
    private import WstxTerms::Status;
    private import WstxTerms::Failure;
    private import WstxTerms::Refusal;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import WstxTerms::Command;
    private import ScalarValues::*;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;

    doc /* What crosses between Tx control and radio control: the signals to key the radio's
         transmitter and to release it, the requests to check the radio before a Tune tone
         and to read its meters, the answers to a check and a reading, the confirmation of a
         release, and the readiness of radio control. Tx control does not know which radio it
         is, and it does not follow the radio's switch. */

    enum def KeyFailureReason {
        doc /* Why radio control did not read the meters (MetersFailed), or did not carry out
             a key or a release (RadioReadiness::pttFailure).
             unavailable: for a key or a release, no radio is connected; for a key, a
             release or a reading, radio control could not do it for another reason of its
             own (WstxRadioControl::ControlFailureReason). A reading while no connection is
             ready is refused (MeterReadingRefused), not failed.
             timeout: the radio did not answer in time; for a key or a release, it did not
             acknowledge the command (WstxCatControl::'CL-008-09'); for a reading of the
             meters, also a KeyTransmitter or an UnkeyTransmitter that came during it ended it
             (WstxCatControl::'CL-008-17').
             rejected: the radio refused the command.
             readbackMismatch: the radio acknowledged the command and then reported the
             other status.
             indeterminate: the radio's status after a key or a release could not be read, or
             the command's CATExchange ended with protocol or limit
             (WstxCatControl::'CL-008-09'). */
        enum unavailable;
        enum timeout;
        enum rejected;
        enum readbackMismatch;
        enum indeterminate;
    }

    enum def SplitOperation {
        doc /* How the radio transmits a shifted tone (WstxTransmitState::SplitRule).
             none: on the dial, without a shift.
             rig: on the radio's second VFO, the dial plus the shift.
             fakeIt: the dial moved by the shift while the radio is keyed. */
        enum none;
        enum rig;
        enum fakeIt;
    }
    item def KeyTransmitter :> Directive {
        doc /* Switch the radio's transmitter on. It has no answer. */
        attribute split : SplitOperation = SplitOperation::none;
        attribute shiftHz : Integer = 0 {
            doc /* The shift of the transmit frequency from the dial, a multiple of
                 WstxTransmitState::SplitRule::shiftStepHz; 0 with none. */ }
    }
    item def UnkeyTransmitter :> Directive {
        doc /* Switch the radio's transmitter off. It has no answer: radio control gives its
             Released when the radio has confirmed the release (Keying). */
    }
    item def CheckRequest :> Command {
        @BuildStatus { build = ImplementationStatus::target; }
        doc /* Check the radio before a Tune tone (WstxCatControl::'CL-009-11'). */
    }
    item def Released :> Status {
        @BuildStatus { build = ImplementationStatus::target; }
        doc /* The radio has confirmed its switch released after the UnkeyTransmitter it names, or
             the switch was confirmed released and nothing was keyed since that confirmation
             (Keying). */
        ref item request : UnkeyTransmitter { doc /* The UnkeyTransmitter it confirms. */ }
    }
    item def CheckDone :> Answer {
        @BuildStatus { build = ImplementationStatus::target; }
        doc /* The check of the request has ended; the RadioReadiness radio control gave
             before it is its result. A check is never refused: one that ends with radio
             control not ready may have reached the radio before the step that failed
             (WstxCatControl::'CL-009-11'). */
        ref item request : CheckRequest { doc /* The request it answers. */ }
    }

    enum def KeyingCondition {
        doc /* The readiness of radio control for Tx control.
             ready: radio control keys and releases the radio as Tx control asks.
             notReady: it cannot key the radio now: no connection is ready, or one that was
             ready was lost and radio control tries again by itself; on a profile that does
             not key the radio over CAT also while the cause of a fault lasts, with its
             reason.
             blocked: a fault is present, on a profile that keys the radio over CAT; it lasts until
             a Tune check or a NewAttempt clears it, and notClosed none
             (WstxCatControl::'CL-009-09'). */
        enum ready;
        enum notReady;
        enum blocked;
    }
    enum def RadioReason {
        doc /* Why radio control is not ready, by its own name. They are shown in this order.
             notConnected: no connection to the radio is ready yet, or radio control has not
             yet read the radio's transmit status on it or released at station start a radio
             it found transmitting.
             linkLost: a connection that was ready was lost; radio control tries again by
             itself.
             pttFault: a key or a release was not confirmed by the radio, or the release at
             station start was not (a fault).
             settingsNotAsSet: a setting radio control keeps on the radio could not be set
             back (a fault).
             notClosed: the port of the connection did not close; no attempt follows in the
             StationRun (a fault).
             A fault makes radio control blocked on a profile that keys the radio over CAT,
             and notReady on any other (KeyingCondition). */
        enum notConnected;
        enum linkLost;
        enum pttFault;
        enum settingsNotAsSet;
        enum notClosed;
    }
    item def RadioReadiness :> Status {
        @BuildStatus { build = ImplementationStatus::target; }
        doc /* What radio control reports of the radio, at station start and at every change.
             Radio control gives the same to the supervisor. */
        attribute condition : KeyingCondition;
        attribute reasons : RadioReason[0..*] {
            doc /* Every reason that applies; none while ready. */ }
        attribute pttFailure : KeyFailureReason[0..1] {
            doc /* Present with pttFault: what failed, by its own name. */ }
    }
    item def ReadMeters :> Read {
        doc /* Read the radio's meters once. */
        attribute withinMs : Integer {
            doc /* The time radio control has for it. */ }
    }
    attribute def MeterReadings {
        doc /* The three meters as radio control reads them. A meter the radio refuses to
             give is absent. */
        attribute alc : Integer[0..1] {
            doc /* In percent of the radio's ALC zone, rounded to a whole percent: 0
                 where the ALC begins to act, 100 at the end of the zone the radio's
                 meter marks; above 100 where the meter reads past it. Absent: the radio
                 refused the ALC reading. */ }
        attribute poPct : Integer[0..1] {
            doc /* The output power in percent of the radio's full power. */ }
        attribute swrTimesTen : Integer[0..1] {
            doc /* Ten times the standing wave ratio; 10 is a ratio of 1.0. */ }
    }
    item def MeterValues :> Answer {
        doc /* The meters as read. */
        ref item request : ReadMeters { doc /* The request it answers. */ }
        attribute readings : MeterReadings;
    }
    item def MeterReadingRefused :> Refusal {
        doc /* The meters were not read, because the radio was not keyed for a reading or
             no connection to it was ready (WstxCatControl::'CL-008-17'); nothing was sent
             to the radio. */
        ref item request : ReadMeters { doc /* The request it answers. */ }
    }
    item def MetersFailed :> Failure {
        doc /* The meters were not read. */
        ref item request : ReadMeters { doc /* The request it answers. */ }
        attribute reason : KeyFailureReason;
    }

    port def Keying {
        doc /* Written from Tx control's side; radio control uses the conjugate.
             Tx control asks; radio control keys and releases the radio and reports whether it
             is ready (RadioReadiness), at station start and at every change.
             While radio control reports ready it keys the radio on a KeyTransmitter and
             releases it on an UnkeyTransmitter, each confirmed by the radio's own answer; a key
             or a release it cannot carry out is a fault (KeyingCondition), and that
             RadioReadiness is all Tx control learns of it.
             A KeyTransmitter and an UnkeyTransmitter have no answer. A KeyTransmitter that comes
             while radio control is not ready is not carried out.
             Radio control gives one Released for each UnkeyTransmitter once the radio has
             confirmed its switch released after that UnkeyTransmitter, and at once when the switch
             is confirmed released and nothing was keyed since; one it cannot so confirm gets
             its Released when a later release or a check confirms the switch released, and
             none while no release confirms it.
             Each CheckRequest is answered by one CheckDone, after the RadioReadiness that
             gives the result of the check.
             Radio control carries out the KeyTransmitters, UnkeyTransmitters and CheckRequests
             in the order they come; an UnkeyTransmitter drops a KeyTransmitter whose command
             has not gone to the radio.
             Each ReadMeters is answered by MeterValues, MeterReadingRefused or MetersFailed
             within its withinMs. One ReadMeters is open at a time; Tx control asks the next
             only after the answer to the last. */
        @BuildStatus { build = ImplementationStatus::partial; }
        out item key : KeyTransmitter;
        out item unkey : UnkeyTransmitter;
        out item check : CheckRequest;
        out item readMeters : ReadMeters;
        in item readiness : RadioReadiness {
            doc /* Whether radio control is ready here (RadioReadiness::condition). */ }
        in item released : Released;
        in item checkDone : CheckDone;
        in item meters : MeterValues;
        in item meterReadingRefused : MeterReadingRefused;
        in item metersFailed : MetersFailed;
    }
    interface def KeyingLink {
        doc /* Tx control keys the radio through radio control. */
        end txControl : Keying;
        end radioControl : ~Keying;
    }
}
