package WstxFlexControl {
    private import WstxTerms::Status;
    private import WstxTerms::Refusal;
    private import WstxTerms::Failure;
    private import WstxTerms::Answer;
    private import WstxTerms::Command;
    private import WstxTerms::Config;
    private import WstxTerms::Directive;
    private import ScalarValues::*;
    private import WstxRadioControl::ControlFailureReason;
    private import WstxStationCommands::StationRunEnds;
    private import WstxStationCommands::NewAttempt;

    doc /* The control of a radio on its native network connection: what the part that uses
         the Flex adapter asks of it and what the adapter answers and reports. */

    item def NativeAssignment :> Directive {
        doc /* The configuration of the adapter, given once, at station start. */
        attribute intent : NativeIntent;
        attribute shack : FlexShackConfig;
    }
    attribute def NativeIntent :> Config {
        doc /* What the profile says about its FlexRadio. A session is built from it, from
             FlexShackConfig and from the frequency last confirmed (CL-013-07). A radio
             identity, a slice number, a handle and a stream identity are never in it. */
        attribute clientId : String {
            doc /* The identity under which the station is a client of the radio: a UUID of
                 version 4 in lower case. */ }
        attribute rxAntenna : String {
            doc /* The receive antenna of the slice, by the radio's name for it: 1 to 16
                 capital letters, digits and underscores. */ }
    }
    attribute def FlexShackConfig :> Config {
        doc /* Where the shack's stations find the shack's FlexRadio, saved with the shack's
             settings (WstxProfileAccess::ShackSettings::flex). */
        attribute radioAddress : IPv4SocketAddress[0..1] {
            doc /* The address and port of the shack's FlexRadio (a saved address). Absent:
                 the adapter finds the radio by its Announcement. */ }
        attribute registerPort : Integer[0..1] {
            doc /* The radio's UDP port, 1 to 65535, that a Registration from a saved
                 address goes to. Absent: the radio's two registration ports of the
                 source. */ }
        attribute discoveryAddress : IPv4SocketAddress[0..1] {
            doc /* Where Announcements are listened for. Absent: every address of the PC on
                 the source's discovery port. */ }
    }
    attribute def IPv4Address :> String {
        doc /* An IPv4 address: four decimal numbers from 0 to 255 without a leading zero,
             joined by dots (192.0.2.10). */
    }
    attribute def IPv4SocketAddress :> String {
        doc /* An IPv4Address, a colon, and a port from 1 to 65535 in decimal without a
             leading zero (192.0.2.10:4992). */
    }

    item def TuneRadio :> Command {
        doc /* Bring the adapter's slice to this frequency (CL-013-07). */
        attribute dialFrequencyHz : Integer {
            doc /* The dial frequency the slice is brought to, in Hz. */ }
    }
    item def RadioTuned :> Answer {
        ref item request : TuneRadio { doc /* The request it answers. */ }
        attribute dialFrequencyHz : Integer {
            doc /* The frequency the radio's StatusLine of the slice shows. */ }
    }
    item def TuneRefused :> Refusal {
        doc /* The tune was not carried out; nothing was sent to the radio for it
             (CL-013-07). */
        ref item request : TuneRadio { doc /* The request it answers. */ }
    }
    item def TuneFailed :> Failure {
        ref item request : TuneRadio { doc /* The request it answers. */ }
        attribute error : ControlFailureReason {
            doc /* rejected, timeout, or unavailable when the session ends during the tune
                 (CL-013-07). */ }
    }

    enum def SessionCondition {
        doc /* The condition of the session: the literal of the state of SessionLifecycle of
             its name. */
        enum discovering;
        enum connecting;
        enum ready;
        enum unavailable;
        enum conflict;
        enum halted;
        enum stopped;
    }
    enum def SessionFailureReason {
        doc /* Why an attempt or a session failed.
             discoveryUnavailable: the adapter cannot listen for announcements.
             radioNotFound: no radio announced itself.
             severalRadios: more than one radio announced itself.
             capacityClients: the one radio that announced itself takes no further client.
             incompatibleAPI: the radio speaks another version than
             ProtocolVersion::admitted.
             clientIdentityInUse: another client of the radio carries the profile's
             client identity.
             ownershipAmbiguous: the radio attributes a slice to the adapter before the
             adapter has created one.
             capacitySlices: the radio has no slice to give.
             sliceOwnership: the radio reports the created slice as another client's.
             antennaUnavailable: the created slice has another antenna than the profile
             names.
             capacityDax: every DAX channel is in use.
             daxChannelConflict: a slice with a lower number uses the adapter's DAX
             channel.
             radioRefused: the radio refused a command; SessionStatus::radioCode gives
             the code of its CommandLineAnswer.
             transportLost: the control connection did not open, or it ended.
             protocolError: the radio sent a line the station cannot read (ControlLines),
             or a CommandLineAnswer that names what the station cannot take (CL-013-02
             steps 8 and 10).
             timeout: a RadioGreeting, a CommandLineAnswer or an awaited StatusLine did not
             come within SessionLifecycle::stepSeconds.
             resourceLost: the radio does not report the slice or the stream as the
             adapter's any more. */
        enum discoveryUnavailable;
        enum radioNotFound;
        enum severalRadios;
        enum capacityClients;
        enum incompatibleAPI;
        enum clientIdentityInUse;
        enum ownershipAmbiguous;
        enum capacitySlices;
        enum sliceOwnership;
        enum antennaUnavailable;
        enum capacityDax;
        enum daxChannelConflict;
        enum radioRefused;
        enum transportLost;
        enum protocolError;
        enum timeout;
        enum resourceLost;
    }

    attribute def FlexRadioReading {
        doc /* What the chosen radio says about itself: from its Announcement, or on a
             saved address from its answer to FlexCommandWord::info. */
        attribute serial : String {
            doc /* Empty while the radio has not given it: on a saved address before its
                 info, and after an info that failed. */ }
        attribute model : String[0..1];
        attribute firmware : String[0..1];
        attribute protocol : String[0..1] {
            doc /* RadioGreeting::version; absent until the radio has stated it. */ }
        attribute address : IPv4Address { doc /* The address of the chosen radio. */ }
    }
    attribute def SliceReading {
        doc /* The adapter's slice as the radio last reported it. A field the radio has
             not reported is absent. */
        attribute index : Integer { doc /* The number the radio gave the slice. */ }
        attribute letter : String[0..1];
        attribute dialFrequencyHz : Integer[0..1];
        attribute sliceMode : String[0..1] {
            doc /* The slice's RadioMode by the source's name, such as DIGU. */ }
        attribute rxAntenna : String[0..1];
        attribute daxChannel : Integer[0..1];
        attribute streamId : Integer[0..1] {
            doc /* The identity of the adapter's stream. */ }
        attribute observedAt : Integer[0..1] {
            doc /* When the radio last reported the slice, in ms since the station's start
                 on the MonotonicClock. */ }
    }
    item def SessionStatus :> Status {
        doc /* The status of the adapter's session. */
        attribute condition : SessionCondition;
        attribute error : SessionFailureReason[0..1] {
            doc /* Present in unavailable, conflict and halted. */ }
        attribute radioCode : Integer[0..1] {
            doc /* The code of the last CommandLineAnswer whose refusal ended an attempt
                 (CL-013-02) or a tune (CL-013-07), from that refusal until the next attempt
                 begins. */ }
        attribute session : Integer {
            doc /* The number of sessions that became ready since station start. A higher
                 number means that every handle, slice number and stream identity read
                 before is void. */ }
        attribute radio : FlexRadioReading[0..1] {
            doc /* The radio chosen last; present from the choice of a radio on. */ }
        attribute slice : SliceReading[0..1] { doc /* Present in ready. */ }
        attribute retryAfterMs : Integer[0..1] {
            doc /* The wait before the next attempt; present in unavailable and
                 conflict. */ }
        attribute ready : Boolean = condition == SessionCondition::ready {
            doc /* The adapter's readiness on control: its session can tune and gives
                 packets. */ }
    }

    port def NativeControlPort {
        doc /* Written from the side of the part that uses the adapter; the adapter uses the
             conjugate. NativeAssignment comes at station start, NewAttempt at a Tune and at a
             save of a COM, radio or sound setting, and StationRunEnds at the end of the
             StationRun; none has an answer. One TuneRadio is open at a time;
             RadioTuned, TuneRefused or TuneFailed answers it and names it. CL-013-01 and
             CL-013-07 say when the adapter gives SessionStatus. */
        out item assignment : NativeAssignment;
        out item tune : TuneRadio;
        out item newAttempt : NewAttempt;
        out item stationRunEnds : StationRunEnds;
        in item status : SessionStatus;
        in item tuned : RadioTuned;
        in item refused : TuneRefused;
        in item failed : TuneFailed;
    }
    interface def NativeControl {
        doc /* The adapter of a radio's native network connection and the part that uses
             it. */
        end controller : NativeControlPort;
        end adapter : ~NativeControlPort;
    }
}
