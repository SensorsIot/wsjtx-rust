package WstxMessageEncode {
    private import ScalarValues::*;
    private import WstxTerms::Limits;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModesPart::OperatingModeFunctions;
    private import WstxModeProcessing::OperatingMode;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-009-10'> 'A text packed as WSJT-X packs it' {
        subject operatingModes : OperatingModeFunctions;
        doc /* The encoder MUST pack the text of every PackRequest and every EncodeRequest
             into the 77 bits that WSJT-X's packer gives for it, in the form in which WSJT-X
             transmits it, and refuse only a text that it cannot transmit at all, with its
             EncodeRefusalReason (PackedMessage, PackAnswer, PackRefusal, EncodeRefusal,
             MessageTextLimits, FreeText, EncodeReference).
             The text is normalized as WSJT-X does: letters to upper case, NUL as a blank in
             FT8 and in FT4, runs of blanks to one blank, no blank at either end.
             The family is chosen in WSJT-X's order, and a form other than telemetry and
             free text fits only when it passes WSJT-X's round-trip check; a form that
             fails it is no refusal, and the next family is tried, as WSJT-X's packer does.
             The check runs with the table of CL-024-01 as it stands before this message,
             without the callsigns WSJT-X's packer adds to its tables for this message, which
             it adds only after the form is chosen; a hashed callsign that the table does not
             hold unpacks as '<...>', which the check takes for the callsign this form
             hashed.
             A text that fits no other family goes out as free text, as WSJT-X's packer makes
             it: its first FreeText::maxCharacters characters, each character outside
             FreeText::alphabet as a blank. A telemetry word of fewer than 18 digits, and a
             Field Day or RTTY Roundup message with a callsign that is not a standard one, go
             out in the form WSJT-X's packer gives them. The packed message names the text
             that goes on the air (PackedMessage::normalizedText).
             When several refusals hold, the first of these is given, and the order counts:
             empty; tooLong for the whole text; unsupportedFamily for dxpedition. empty and
             tooLong cannot both hold, since an empty text has no character; tooLong and
             unsupportedFamily can: a text longer than MessageTextLimits::maxCharacters with
             a semicolon other than one leading TU; is refused with tooLong.
             A PackRequest is answered by a PackAnswer with the packed message, or by a
             PackRefusal with the refusal; an EncodeRequest whose text is refused is answered
             by an EncodeRefusal (CL-009-01). A text that is refused is not packed, and
             nothing changes; the table of CL-024-01 learns from every text packed. */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 1.8, 1.9"; }
        @DiffersFromSource {
            what = "WSJT-X transmits the DXpedition message of a Fox; the encoder does not, "
                + "since the station never operates as a Fox "
                + "(WstxSpecialActivities::'CL-024-06').";
        }
        @DiffersFromSource {
            what = "genft4 ends an FT4 text at its first NUL; the encoder takes NUL as a "
                + "blank in both OperatingModes, as WSJT-X's FT8 packer does (CL-009-10).";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        @ImplementedIn {
            module = "server/src/modes/transmit/pack.rs; server/src/modes/transmit/mod.rs; "
                + "server/src/modes/transmit/waveform.rs";
        }
    }

    requirement <'CL-009-01'> 'FT8 and FT4 audio of a message' {
        subject operatingModes : OperatingModeFunctions;
        doc /* The encoder MUST turn the message of every EncodeRequest into the samples
             of the transmission WSJT-X's transmitter transmits for it in the request's
             OperatingMode and answer with its Waveform, or answer with an EncodeRefusal or an
             EncodeFailure for a message that it cannot transmit (Waveform, EncodeRefusal,
             EncodeFailure, FT8WaveformContract, FT4WaveformContract, WaveformMatch,
             EncodeReference).
             The 77 bits that the encoder packs from the text of the same EncodeRequest
             become the transmission as WSJT-X makes it in that OperatingMode: the checksum, the
             code, the tones, the sync and the waveform, sampled at 48 kHz as its
             transmitter samples it, with tone 0 at toneZeroHz.
             A text that is not packed is refused with the reason of its packing
             (EncodeRefusal).
             A lowest tone outside minTone0Hz to maxTone0Hz of the OperatingMode's contract,
             FT8WaveformContract for FT8 and FT4WaveformContract for FT4, is answered with an
             EncodeFailure after the text is packed, so that the table of
             WstxMessagePayload::'CL-024-01' has learned from it. The text is packed first,
             and the order counts: a text that is refused and whose lowest tone is outside
             the range is answered with its EncodeRefusal. */
        require 'CL-009-10' { in :>> operatingModes = operatingModes; }
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md part 2"; }
        @BuildStatus { build = ImplementationStatus::partial; }
        @ImplementedIn {
            module = "server/src/modes/transmit/pack.rs; server/src/modes/transmit/mod.rs; "
                + "server/src/modes/transmit/waveform.rs";
        }
    }

    attribute def FT8WaveformContract :> Limits {
        doc /* The range of the lowest tone of an FT8 transmission: the range WSJT-X's Tx
             frequency field allows; with it every tone lies from minTone0Hz to maxTone0Hz
             plus OperatingModeFigures::ft8BandwidthHz. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, widgets/mainwindow.ui, TxFreqSpinBox";
        }
        attribute minTone0Hz : Real = 200.0;
        attribute maxTone0Hz : Real = 5000.0 {
            @BuildStatus { build = ImplementationStatus::partial; } }
    }

    verification <'TC-005-001'> 'A message as FT8 or FT4 audio' {
        subject operatingModes : OperatingModeFunctions;
        @CaseLevel { level = 1; }
        enum def Trigger { enum pack; enum encode; }
        in trigger : Trigger default Trigger::encode {
            ref onPack :> operatingModes.pack.request;
            ref onEncode :> operatingModes.encode.request;
        }
        in operatingMode : OperatingMode :> operatingModes.encode.request.operatingMode
            default OperatingMode::ft8;
        enum def Transmitted {
            enum 'standard';
            enum portable;
            enum nonstandard;
            enum freeText;
            enum telemetry;
            enum fieldDay;
            enum rttyRoundup;
            enum euVHF;
            enum wspr;
            enum noFamily {
                doc /* A text that fits no other family: its first FreeText::maxCharacters
                     characters as free text, each outside FreeText::alphabet as a blank. */ }
            enum shortTelemetry { doc /* A telemetry word of fewer than 18 digits. */ }
            enum contestNonstandard {
                doc /* A Field Day or RTTY Roundup message with a callsign that is not a
                     standard one: in the form WSJT-X's packer gives it. */ }
            enum nextFamily {
                doc /* A text whose first form fails WSJT-X's round-trip check: the next
                     family is tried. */ }
        }
        in family : Transmitted default Transmitted::'standard' {
            ref onEncode :> operatingModes.encode.request.text;
            ref onPack :> operatingModes.pack.request.text;
        }
        enum def Before {
            enum noOtherCallsign {
                doc /* The table holds no other callsign of the message's hash: no callsign, or the
                     callsign itself, which the rules treat alike. */ }
            enum otherCallsignSameHash { doc /* Needs the family nonstandard. */ }
        }
        enum def TextForm {
            enum normalized;
            enum toNormalize {
                doc /* Lower-case letters, runs of blanks and blanks at either end, which the
                     rules treat alike. */ }
            enum withNUL { doc /* Needs ft4: a NUL inside the text goes out as a blank. */ }
        }
        in textForm : TextForm default TextForm::normalized {
            ref onEncode :> operatingModes.encode.request.text;
            ref onPack :> operatingModes.pack.request.text;
        }
        in before : Before default Before::noOtherCallsign {
            ref varies :> operatingModes.encode.request;
            ref variesToo :> operatingModes.pack.request; }
        objective { verify 'CL-009-01'; verify 'CL-009-10'; }
    }

    attribute def FT4WaveformContract :> Limits {
        doc /* The range of the lowest tone of an FT4 transmission: the range WSJT-X's Tx
             frequency field allows; with it every tone lies from minTone0Hz to maxTone0Hz
             plus OperatingModeFigures::ft4BandwidthHz. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, widgets/mainwindow.ui, TxFreqSpinBox";
        }
        attribute minTone0Hz : Real = 200.0;
        attribute maxTone0Hz : Real = 5000.0 {
            @BuildStatus { build = ImplementationStatus::partial; } }
    }

    attribute def EncodeReference {
        doc /* What the encoder is compared with: for each family the station transmits, the
             first vector of the family in WSJT-X's vector files, ft8code's for FT8 and
             ft4sim's for FT4, that the program of the file encodes and whose unpacked text
             equals its text.
             Its text, packed with an empty table, gives the vector's 77 bits; for FT4 the
             bits before the scrambling.
             The noise-free output of ft8sim or ft4sim for its text at toneZeroHz and DT 0
             is the Waveform's reference (WaveformMatch).
             For the family nonstandard the vector is the first nonstandard one with a callsign
             in angle brackets. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, Protocol.md 1.5.2, 1.10, part 2, 2.10";
        }
        attribute toneZeroHz : Real = 1500.0 {
            doc /* The lowest tone of the reference: that of WSJT-X's worked samples
                 (Protocol.md 2.10). */ }
    }

    attribute def WaveformMatch {
        doc /* How a Waveform is compared with WSJT-X's own output: its samples 0, 4, 8 and
             so on against the noise-free output at 12 kHz of WSJT-X's ft8sim or ft4sim
             for the same message at EncodeReference::toneZeroHz, both scaled to the same
             peak and turned to the same initial phase (ft4sim writes the cosine of the phase, the
             transmitter its sine). */
        attribute minCorrelation : Real = 0.9999 {
            doc /* The correlation of the two is at least this. */ }
        attribute maxDifference : Real = 0.02 {
            doc /* No sample differs by more than this, at full scale 1. */ }
    }
}
