package WstxRadioFacts {
    private import ScalarValues::*;
    private import WstxRadioPart::RadioService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-008-05'> 'Only what the radio answered' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, radio control MUST report of the radio only what the
             radio itself has answered on its connections, and mark a fact as not confirmed
             from the moment it may cease to be true (WstxRadioControl::RadioReadings).
             What the profile wants, what a request asks for and what the radio reported
             are kept apart: a fact is set by the radio's answer to the read of that fact
             and by nothing else. An acknowledgement, the echo of a CATPacket and a wanted
             value set no fact.
             Every answer that sets a fact gets the next RadioReading::querySequence. The read of
             one fact leaves the others as they are.
             A fact stops being confirmed, and keeps its value and its time: from the
             moment a change of its value is begun until it is read again (a change of
             that setting by CL-044-09; a key or a release by CL-008-09: the transmit fact);
             and all of them when the connection leaves the states of a ready connection
             (RadioLink::connected) or is asked to close.
             An answer that arrives after the connection was asked to close sets the value
             and leaves it not confirmed.
             A new connection starts with the frequency the radio answered with as its
             first fact and with the others empty.
             No state of a ready connection is entered before the radio has answered, nor
             again on a connection asked to close (RadioLink). */
        assume WstxCatControl::'CL-044-09' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        assume WstxCatControl::'CL-008-09' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-009-006'> 'Facts only from the radio\'s answers' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        enum def FactEvent {
            enum read; enum changeBegun; enum closeAsked;
            enum lateAnswer {
                doc /* Needs the radio keyed when the close is asked: the read of its release
                     answers after it. */ }
        }
        in 'event' : FactEvent default FactEvent::read {
            ref varies :> radioControl.backend.received;
            ref variesToo :> radioControl.supervisor.dial;
            ref variesAlso :> radioControl.supervisor.assignment; }
        objective { verify 'CL-008-05'; }
    }
}
