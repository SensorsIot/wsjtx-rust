package WstxEndpoints {
    private import ScalarValues::*;
    private import WstxTerms::Limits;
    private import WstxAudioPart::AudioEndpoints;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-044-07'> 'The endpoint list' {
        subject endpoints : AudioEndpoints;
        in ref backend : WstxShack::Backend;
        doc /* At station start and on every ListAudioEndpoints, the endpoint list MUST read
             the AudioEndpoints of the PC, renew the last known names of the AudioEndpoints
             of its configuration, and answer a ListAudioEndpoints with the AudioEndpoints by
             name, each told apart from the others and the radio's marked, or with the reason
             why it cannot (AudioEndpointNaming).
             It checks each reading as this requirement says. Each reading is a
             ReadAudioEndpoints to the audio adapter; the answer that counts is the
             AudioEndpointsAnswer or the AudioEndpointsUnreadable that names it
             (WstxAudioAdapter::'CL-044-20'). At station start, when it has the first
             AudioContext and the first AudioMemory the supervisor gives
             (WstxStationAuthority::'CL-005-08'), it reads the AudioEndpoints and renews
             AudioRecords::lastNames.
             The inputs of the AudioEndpointList are the active input AudioEndpoints, the
             outputs the active output AudioEndpoints; none is opened for the
             AudioEndpointList. The inputs and the outputs are its two directions, and each
             rule below applies to each direction by itself.
             The name is the friendly name with every run of blanks made one, without
             blanks at its ends, after an opening bracket or before a closing one.
             The label is the name. Present AudioEndpoints of one direction with the same
             name each get " #n" after it, n from 1 in the byte order of their ids.
             The one AudioEndpoint of a direction that is at the radio's place (RadioPlace)
             has the radio's model as radio, and its label ends with " — " and the model.
             An AudioEndpoint is at the radio's place when its container and
             RadioPlace::container are both present and equal, or when its usbParent and
             RadioPlace::usbParent are both present, equal without regard to case, and
             name no root hub (no ROOT_HUB in them, without regard to case).
             With none or several of a direction at that place, without a RadioPlace, and
             with a RadioPlace without a model (RadioPlace::model), no AudioEndpoint of that
             direction is the radio's.
             An AudioEndpoint of AudioConfig that is not present is one more entry of its
             direction: not present, without radio, with its last known name and the label
             "<name> · not present", or "Unknown device · not present" without a name.
             The entries of a direction stand in the order of the reading
             (AudioEndpointsAnswer), and the entry of an AudioEndpoint that is not present
             last. The list has no limit of entries.
             The last known name of each AudioEndpoint of AudioConfig is
             AudioRecords::lastNames. The endpoint list renews it at station start and
             with every ListAudioEndpoints, keeps the name of no other AudioEndpoint, and
             hands the record over to be saved (SaveAudioMemory) when the renewal makes it differ
             from its records, and only then. It has one SaveAudioMemory open at a time: a
             record that a renewal changes while one is open is handed over when the
             answer has come, if it differs from the records of that answer. Its records
             are those of the AudioMemory the supervisor gave last; the answer to a
             SaveAudioMemory is the AudioMemory that names it (AudioMemory::request,
             WstxStationAuthority::'CL-005-13').
             Without a record no name is known.
             A ListAudioEndpoints fails (ListFailed) with audioEndpointLimit when an entry
             of the list has an id, or a name, that is empty or longer than maxTextBytes: an
             AudioEndpoint of the reading, with its name made as above, and an AudioEndpoint
             of AudioConfig that is not present, with its id from AudioConfig and its last
             known name; and with audioUnavailable when the AudioEndpoints cannot be read
             (AudioEndpointsUnreadable).
             The two cannot both apply, since audioEndpointLimit is judged on the entries of
             a reading that was done. A ListAudioEndpoints that fails renews no name, and neither
             does a reading at station start that fails so. */
        require WstxAudioAdapter::'CL-044-20' { in :>> adapter = backend.audioAdapter; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        require WstxStationAuthority::'CL-005-13' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def AudioEndpointNaming :> Limits {
        doc /* The limits of the endpoint list. */
        attribute maxTextBytes : Integer = 256;
    }

    verification <'TC-044-006'> 'The names, labels and remembered names of the AudioEndpoints' {
        subject endpoints : AudioEndpoints;
        @CaseLevel { level = 1; }
        enum def ListTrigger { enum list; enum stationStart; }
        enum def RadioMatch {
            enum one;
            enum notOne {
                doc /* None or several at the place, no RadioPlace, or one without a
                     model. */ }
        }
        enum def ConfiguredAudioEndpoint { enum present; enum absentNamed; enum absentUnnamed; }
        enum def SaveAt {
            enum nothingOpen;
            enum whileSaving {
                doc /* A ListAudioEndpoints whose renewal changes the record while the
                     SaveAudioMemory before it is not answered yet. */ }
        }
        in trigger : ListTrigger default ListTrigger::list {
            ref varies :> endpoints.control.list; }
        in sharedName : Boolean default false {
            ref varies :> endpoints.soundDevice.audioEndpoints;
        }
        in radio : RadioMatch default RadioMatch::one {
            ref varies :> endpoints.control.list.radio; }
        in configured : ConfiguredAudioEndpoint default ConfiguredAudioEndpoint::present {
            ref varies :> endpoints.control.context;
            ref variesToo :> endpoints.control.savedRecords; }
        in saveAt : SaveAt default SaveAt::nothingOpen {
            ref varies :> endpoints.control.recordsToSave; }
        assert constraint savingOnList {
            trigger == ListTrigger::list or saveAt == SaveAt::nothingOpen }
        assert constraint radioOnList {
            trigger == ListTrigger::list or radio == RadioMatch::one }
        objective { verify 'CL-044-07'; }
    }
}
