package WstxAudioControl {
    private import WstxTerms::OperatorAlert;
    private import WstxTerms::Records;
    private import WstxTerms::Config;
    private import WstxTerms::Status;
    private import WstxTerms::Failure;
    private import WstxTerms::Answer;
    private import WstxTerms::Command;
    private import WstxTerms::Context;
    private import WstxTerms::Limits;
    private import ScalarValues::*;
    private import WstxAudioStreams::SourceFailureReason;
    private import WstxRadioControl::RadioPlace;
    private import WstxStationCommands::NewAttempt;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    doc /* The configuration and the records of audio; what the supervisor gives the three
         parts of audio (the configuration, the records, the request for the
         AudioEndpointList) and what they report and hand back to be saved. */

    enum def AudioCondition {
        doc /* The condition of the capture.
             closed: no input AudioEndpoint is chosen, or none has been opened yet.
             opening: the connection is being opened.
             running: the connection is open, and its packets make the receive stream as
             they come.
             unavailable: the connection is missing and is tried again by itself, or it failed
             with an error that trying again cannot cure, which halts the station
             (WstxInputAudioEndpoint::'CL-008-08'). */
        enum closed;
        enum opening;
        enum running;
        enum unavailable;
    }
    enum def CaptureWarning :> OperatorAlert {
        doc /* What the operator should know about the capture clock.
             driftHigh: the capture clock drifts more than driftWarnPpm. */
        enum driftHigh;
    }

    attribute def AudioConfig :> Config {
        doc /* The configuration of audio: the two AudioEndpoints of the PC the operator
             chooses for the station, each by its id. Each of the two is set by itself:
             the one does not need the other, and neither needs a radio control. An entry
             names an AudioEndpoint; it does not say that the AudioEndpoint is present.
             An id is a text of UTF-8 of at least one byte and at most
             WstxEndpoints::AudioEndpointNaming::maxTextBytes, without a control character
             (U+0000 to U+001F and U+007F to U+009F): for an input
             {0.0.1.00000000}.{ and a GUID and }, for an output {0.0.0.00000000}.{ and
             a GUID and }. The GUID is 8, 4, 4, 4 and 12 hexadecimal digits with
             hyphens between, in either case. */
        @FollowsSource {
            reference = "Windows Core Audio: the endpoint ID string of an audio endpoint "
                + "device, Windows 10 and Windows 11";
        }
        attribute inputAudioEndpoint : String[0..1] = null {
            doc /* The input AudioEndpoint: the one the receive stream is made from.
                 Absent: none is chosen, and no input AudioEndpoint is opened; on a
                 profile of a radio's native connection the capture follows that
                 connection (CL-008-08). */ }
        attribute outputAudioEndpoint : String[0..1] = null {
            doc /* The output AudioEndpoint: the one the TransmissionAudio is played on.
                 Absent: none is chosen, and nothing is played. */ }
    }
    attribute def NamedAudioEndpoint {
        doc /* One AudioEndpoint: its id and the name its driver gives it. */
        attribute id : String;
        attribute name : String {
            doc /* The name as the endpoint list made it: 1 to
                 AudioEndpointNaming::maxTextBytes bytes. */ }
    }
    attribute def AudioRecords :> Records {
        doc /* What audio wants saved across the StationRuns. No menu shows its
             records. */
        attribute lastNames : NamedAudioEndpoint[0..2] {
            doc /* The last known name of each AudioEndpoint of AudioConfig: the name the
                 endpoint list gives an AudioEndpoint that is not present. Absent for an
                 AudioEndpoint whose name was never read. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    item def AudioContext :> Context {
        doc /* The configuration of audio, for each of its three parts. */
        attribute config : AudioConfig;
    }
    item def SaveAudioMemory :> Command {
        doc /* Save these records of audio: the endpoint list hands them back when it has
             changed one (WstxEndpoints::'CL-044-07'). */
        attribute records : AudioRecords;
    }
    item def AudioMemory :> Answer, Context {
        doc /* The records of audio as the profile has saved them. The supervisor gives them to
             the endpoint list unasked (WstxStationAuthority::'CL-005-08'), and as the
             answer to each SaveAudioMemory: the records handed back when the profile has
             saved them, the ones before when it could not
             (WstxStationAuthority::'CL-005-13'). */
        ref item request : SaveAudioMemory[0..1] {
            doc /* The SaveAudioMemory it answers; absent when it is given unasked. */ }
        attribute records : AudioRecords;
    }
    item def ListAudioEndpoints :> Command {
        doc /* List the AudioEndpoints of the PC, and renew the records of the endpoint
             list with them (WstxEndpoints::'CL-044-07'). */
        attribute radio : RadioPlace[0..1] {
            doc /* Absent while the profile controls no radio by CAT on a serial
                 port. */ }
    }

    attribute def AudioEndpointEntry {
        doc /* One AudioEndpoint in the list. */
        attribute id : String;
        attribute name : String[0..1] {
            doc /* Its name; for an AudioEndpoint that is not present its last known name,
                 absent when none is known. */ }
        attribute label : String { doc /* What a list shows for it. */ }
        attribute present : Boolean;
        attribute radio : String[0..1] {
            doc /* The model of the radio the AudioEndpoint belongs to; absent when that is
                 not known. */ }
    }
    item def AudioEndpointList :> Answer {
        doc /* The AudioEndpoints of the PC, as the list names them. */
        ref item request : ListAudioEndpoints { doc /* The request it answers. */ }
        attribute inputs : AudioEndpointEntry[0..*];
        attribute outputs : AudioEndpointEntry[0..*];
    }
    enum def ListFailureReason {
        doc /* Why the list of the AudioEndpoints cannot be given
             (WstxEndpoints::'CL-044-07'). */
        enum audioEndpointLimit;
        enum audioUnavailable;
    }
    item def ListFailed :> Failure {
        doc /* The list is not given: the endpoint list tried and could not. */
        ref item request : ListAudioEndpoints { doc /* The request it answers. */ }
        attribute reason : ListFailureReason;
    }
    item def AudioStatus :> Status {
        doc /* The status of the capture when it is given. */
        attribute condition : AudioCondition;
        attribute ready : Boolean = condition == AudioCondition::running {
            doc /* Whether the capture gives the receive stream. */ }
        attribute error : SourceFailureReason[0..1] {
            doc /* Present in the state unavailable. */ }
        attribute retryAfterMs : Integer[0..1] {
            doc /* The time to the next attempt to open; absent when none follows. */ }
        attribute captureDriftMs : Integer[0..1] {
            doc /* How far the capture clock has moved from its tie to the PCClock;
                 absent until measured. */ }
        attribute captureDriftPpm : Real[0..1] {
            doc /* The rate of that movement; absent until it is known. */ }
        attribute warning : CaptureWarning[0..1] { doc /* Absent while none applies. */ }
    }

    attribute def ReopenWait :> Limits {
        doc /* The wait of the capture and of the output before they open their
             AudioEndpoint again by themselves after it goes missing: firstRetryMs after the
             first failure in a row, twice as long after each further one, at most
             maxRetryMs, without end. The row starts anew when the AudioEndpoint opens, and
             when the capture or the output takes up another AudioEndpoint or none. */
        attribute firstRetryMs : Integer = 1000 {
            doc /* The wait after the first failure in a row. */ }
        attribute maxRetryMs : Integer = 8000 {
            doc /* The longest wait before an attempt to open again. */ }
    }

    port def CaptureControlPort {
        doc /* Written from the capture's side; the supervisor uses the conjugate. Neither
             AudioContext nor NewAttempt has an answer. */
        in item context : AudioContext;
        in item newAttempt : NewAttempt;
        out item status : AudioStatus;
    }
    interface def CaptureControl {
        doc /* The supervisor configures the capture and asks it for a new attempt; the
             capture reports its status. */
        end station : ~CaptureControlPort;
        end capture : CaptureControlPort;
    }
    port def OutputControlPort {
        doc /* Written from the output's side; the supervisor uses the conjugate. Neither
             AudioContext nor NewAttempt has an answer. */
        in item context : AudioContext;
        in item newAttempt : NewAttempt;
    }
    interface def OutputControl {
        doc /* The supervisor configures the output and asks it for a new attempt. */
        end station : ~OutputControlPort;
        end output : OutputControlPort;
    }
    port def EndpointListPort {
        doc /* Written from the side of the endpoint list; the supervisor uses the
             conjugate. A SaveAudioMemory of the endpoint list is answered by exactly one
             AudioMemory of the supervisor, which names it (AudioMemory::request). One
             SaveAudioMemory is open at a time: the endpoint list gives the next only after
             the answer to the one before. An AudioMemory without request is given unasked
             (WstxStationAuthority::'CL-005-08'), and so is AudioContext, which has no
             answer. One ListAudioEndpoints is open at a time, and its answer is the next
             AudioEndpointList or ListFailed, which names it. */
        in item context : AudioContext;
        in item savedRecords : AudioMemory;
        out item recordsToSave : SaveAudioMemory;
        in item list : ListAudioEndpoints;
        out item audioEndpointList : AudioEndpointList;
        out item failed : ListFailed;
    }
    interface def EndpointListControl {
        doc /* The supervisor asks for the AudioEndpointList and saves the records of the
             endpoint list. */
        end station : ~EndpointListPort;
        end endpoints : EndpointListPort;
    }
}
