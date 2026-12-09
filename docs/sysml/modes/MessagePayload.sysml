package WstxMessagePayload {
    private import ScalarValues::*;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelNotes::FollowsSource;
    private import WstxModesPart::OperatingModeFunctions;
    private import WstxModeProcessing::MessageFamily;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-007-09'> 'Text and fields of a ProcessingResult' {
        subject operatingModes : OperatingModeFunctions;
        doc /* The payload reader MUST give every ProcessingResult the text WSJT-X's decoder
             shows for its 77 bits, and the fields of its message family (ProcessingResult,
             PayloadFields, PayloadCorpus).
             The text is the text WSJT-X's unpacker gives for a received message, its hashed
             callsigns looked up in the table of CL-024-01 as it stands when that
             ProcessingResult is given.
             The fields are those of the family's variant of PayloadFields; a message of the
             family wspr has no fields. A message of a SuperFox transmission has no 77 bits: its
             text and fields are those of WstxDecode::'CL-007-16'. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, Protocol.md 1.5, 1.6.5, 1.7";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        @ImplementedIn { module = "server/src/modes/decoder/payload.rs"; }
    }

    attribute def PayloadCorpus {
        doc /* What the payload reader is compared with: for a message of each family, the
             text jt9 prints for the same audio, with no option, one run per file, and the
             fields by the words of PayloadFields; a payload WSJT-X's unpacker rejects gives
             no ProcessingResult (Protocol.md 1.7). */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, Protocol.md 1.1, 1.7, 1.10, 3.7";
        }
    }

    verification <'TC-004-005'> 'ProcessingResults and their fields' {
        subject operatingModes : OperatingModeFunctions;
        @CaseLevel { level = 1; }
        in family : MessageFamily default MessageFamily::'standard' {
            ref varies :> operatingModes.rxControl.request.samples; }
        objective { verify 'CL-007-09'; }
    }

    requirement <'CL-024-01'> 'The table of hashed callsigns' {
        subject operatingModes : OperatingModeFunctions;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, OperatingModeFunctions MUST hold one table of the
             callsigns the station learns, and show the hashed callsign of every
             ProcessingResult as that callsign in angle brackets once the station has
             learned it, and as '<...>' until then, as WSJT-X shows it (CallsignField).
             One table of callsigns exists for each station, in its StationRun
             (WstxShack::Backend), for as long as the StationRun lasts, across bands and
             OperatingModes.
             It learns as WSJT-X's tables learn, from three items, each when it comes.
             From each ProcessingResult the decoder gives (WstxDecode::'CL-007-03'), it
             learns the callsigns WSJT-X's unpacker adds to its tables from that message.
             From each text the encoder packs (WstxMessageEncode::'CL-009-10'), of a
             PackRequest of QSOService and of an EncodeRequest of TransmitService, also one
             answered with an EncodeFailure and whether TransmitService then accepts the
             message for transmission or not, it learns the callsigns WSJT-X's packer adds to
             its tables for that text, and then those its unpacker adds when WSJT-X transmits
             the message. A text the encoder refuses is not packed and teaches it nothing.
             From each ProcessingRequest that ReceiveService makes
             (WstxLiveReceive::'CL-007-01') and that does not end with a DecodeRefusal, it
             learns the ownCallsign of that request's knowledge.
             A hash is looked up and shown as WSJT-X's unpacker does it for a received
             message, with its rules for the ownCallsign and the otherCallsign of the
             request's knowledge, which come after the lookup.
             A hash whose callsign is known is shown as that callsign in angle brackets, and
             the callsign is the text of its CallsignField; one whose callsign is not known is
             shown as '<...>', and its CallsignField has no text.
             The text of a ProcessingResult stays as it was given when its callsign is
             learned later. */
        assume WstxDecode::'CL-007-03' { in :>> operatingModes = operatingModes; }
        assume WstxMessageEncode::'CL-009-10' { in :>> operatingModes = operatingModes; }
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, Protocol.md 1.6, 1.5.1, 1.5.2, 1.5.4, "
                + "1.5.7";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        @ImplementedIn { module = "server/src/modes/decoder/hashes.rs"; }
    }

    verification <'TC-024-001'> 'What the table learns and shows' {
        subject operatingModes : OperatingModeFunctions;
        @CaseLevel { level = 1; }
        enum def Source {
            enum processingResult;
            enum packed {
                doc /* Stands for a PackRequest and an EncodeRequest, answered with a Waveform
                     or an EncodeFailure and accepted for transmission or not, which teach the
                     table alike. */ }
            enum ownCallsign; enum nothing;
        }
        in learnedFrom : Source default Source::processingResult {
            ref onRequest :> operatingModes.rxControl.request;
            ref onPack :> operatingModes.pack.request;
            ref onEncode :> operatingModes.encode.request;
        }
        enum def Width { enum h22; enum h12; enum h10; }
        in width : Width default Width::h22 {
            ref varies :> operatingModes.rxControl.request.samples;
        }
        in otherCallsign : Boolean default false {
            doc /* true needs the width h12: the rule for the otherCallsign acts on a hashed
                 callsign of type 4 or 0.1. */
            ref varies :> operatingModes.rxControl.request.knowledge.callsigns.otherCallsign; }
        enum def Between {
            enum nothing;
            enum cancel {
                doc /* Needs a Cancel of the request that taught the callsign, after its
                     ProcessingResult: the table holds it. */ }
            enum restart {
                doc /* Needs a DecoderRestart between the learning and the showing: the table
                     holds the callsign. */ }
            enum otherOperatingMode {
                doc /* The callsign learned in an FT4 request and shown in an FT8 one: the
                     table holds it. */ }
        }
        in between : Between default Between::nothing {
            ref onCancel :> operatingModes.rxControl.cancel;
            ref onRestart :> operatingModes.rxControl.restart;
            ref onOperatingMode :> operatingModes.rxControl.request.operatingMode;
        }
        objective { verify 'CL-024-01'; }
    }
}
