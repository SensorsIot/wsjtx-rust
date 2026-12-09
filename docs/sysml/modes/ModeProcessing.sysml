package WstxModeProcessing {
    private import WstxTerms::Message;
    private import WstxTerms::Callsign;
    private import WstxTerms::Grid;
    private import WstxTerms::Refusal;
    private import WstxTerms::Failure;
    private import WstxTerms::Answer;
    private import WstxTerms::Command;
    private import WstxTerms::Directive;
    private import WstxTerms::Status;
    private import WstxTerms::Limits;
    private import ScalarValues::*;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxQsoControl::Activity;

    doc /* The interfaces of OperatingModeFunctions. The FT8 and FT4 protocol, and the way WSJT-X
         decodes it, are WSJT-X's at WstxRequirements::BehaviorBaseline as Protocol.md
         describes them; this package states what the other parts and the operator rely
         on, and where the product differs. */

    enum def OperatingMode {
        doc /* is: FT8 or FT4: the OperatingModes OwnStation decodes and transmits
             (OperatingModeFigures). It sets the length of the period.
             source: WSJT-X */
        enum ft4;
        enum ft8;
    }
    enum def PeriodParity {
        doc /* is: Whether a period is even or odd. Two stations in a QSO transmit in opposite
             ones. */
        enum even;
        enum odd;
    }
    attribute def OperatingModeFigures {
        doc /* The figures of the two OperatingModes that other parts use. A period starts where UTC
             is a whole multiple of its length; it is even when its start divided by its
             length is even (PeriodParity). The nominal start is the moment at which a
             transmission's first sync symbol starts when the decoder reports DT 0; in FT4
             the ramp symbol before it begins one symbol earlier. When OwnStation starts its
             audio is TransmitService's (StartWindow): WSJT-X's FT4 transmitter starts earlier,
             and the decoder reports it near DT -0.15 s (Protocol.md 2.8). A transmission
             lasts the frame length: in FT8 79 symbols, in FT4 105 symbols with its two
             ramp symbols. Its tones span the bandwidth above the lowest tone. The decode
             samples are the samples of a period the decoder takes at 12 kHz. */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 2.1, 2.8, 3.2.1"; }
        attribute ft8PeriodMs : Integer = 15000;
        attribute ft4PeriodMs : Integer = 7500;
        attribute ft8NominalStartMs : Integer = 500;
        attribute ft4NominalStartMs : Integer = 500;
        attribute ft8FrameMs : Integer = 12640;
        attribute ft4FrameMs : Integer = 5040;
        attribute ft8BandwidthHz : Real = 50.0;
        attribute ft4BandwidthHz : Real = 83.333333;
        attribute ft8DecodeSamples : Integer = 180000;
        attribute ft4DecodeSamples : Integer = 72576;
    }

    attribute def AudioRange :> Limits {
        doc /* is: The slice of the received audio that the decoder searches: WSJT-X's nfa and
             nfb.
             limits: Both ends included. WSJT-X's FT8 search takes it as the range of the
             lowest tone, its FT4 search as the range of the middle of the four tones
             (Protocol.md 3.5.3, 3.6.2). */
        @DiffersFromSource {
            what = "WSJT-X searches the range its waterfall shows; the decoder searches "
                + "AudioRange, since the station shows its waterfall in browsers, of which "
                + "none, one or several are open (WstxRequirements::'FR-019'), and "
                + "AutoOperation and the agents operate it without one "
                + "(WstxRequirements::'FR-032'): no waterfall can set the range.";
        }
        attribute audioRangeLowHz : Integer = 200;
        attribute audioRangeHighHz : Integer = 3500;
        attribute houndHighHz : Integer = 1000 {
            doc /* The upper end for an FT8 request whose activity is hound. */ }
    }
    attribute def PayloadBits :> String {
        doc /* The 77 bits of a payload as text: 77 characters, each 0 or 1; character k is
             bit k, bit 1 first and most significant, as WSJT-X writes them. */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 1.1"; }
    }

    port def ReceiveProcessing {
        doc /* Written from ReceiveService's side; OperatingModeFunctions uses the conjugate.
             A request asks for one DecoderRun of WSJT-X's decoder on the audio of one period
             (ProcessingRequest). Its one answer is its DecodeEnd, a DecodeRefusal where it
             is not taken; before it the decoder gives, unasked, one ProcessingResult for each
             message it decodes. Each ProcessingResult and each DecodeEnd names its
             request. What OperatingModeFunctions does with them is CL-007-03's. */
        out item request : ProcessingRequest;
        out item cancel : Cancel;
        out item limit : DecoderRunLimit;
        out item restart : DecoderRestart;
        in item result : ProcessingResult;
        in item ended : DecodeEnd;
    }
    interface def ReceiveProcessingLink {
        doc /* The audio of a period to decode, and the ProcessingResults back. */
        end rxControl : ReceiveProcessing;
        end operatingModes : ~ReceiveProcessing;
    }

    item def ProcessingRequest :> Command {
        doc /* A request for one DecoderRun of WSJT-X's FT8 or FT4 decoder: the audio of one
             period up to a decode step, with the parameters of the DecoderRun (CL-007-03). */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.2.1, 3.2.2"; }
        attribute operatingMode : OperatingMode;
        attribute samples : Real[0..180000] {
            doc /* The audio of the period: place 0 is the period start, and a place where
                 the stream has no sample is 0; mono, at 12 kHz, full scale 1, each a
                 finite number. The decoder takes a sample x as the 16-bit sample 32768
                 times x of WSJT-X's audio. At most OperatingModeFigures::ft8DecodeSamples for FT8
                 and ft4DecodeSamples for FT4; the places after the last sample given count
                 as 0. */ }
        attribute periodStartUTCMs : Integer {
            doc /* The start of the period, in StationTime: WSJT-X's UTC of the period. It
                 is a whole multiple of the period length of the OperatingMode
                 (OperatingModeFigures). */ }
        attribute decoderRun : FT8DecoderRun[0..1] {
            doc /* Which FT8 DecoderRun it is; absent for FT4. */ }
        attribute knowledge : APrioriKnowledge;
    }
    enum def FT8DecoderRun {
        doc /* The three DecoderRuns of the FT8 decoder in a period, WSJT-X's nzhsym. */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.5.1"; }
        enum 'first' { doc /* nzhsym 41: the first ProcessingResults. */ }
        enum second {
            doc /* nzhsym 47: subtracts the messages of the first; gives no ProcessingResult. */ }
        enum 'final' { doc /* nzhsym 50: the last ProcessingResults, with a-priori decoding. */ }
    }
    item def Cancel :> Directive {
        doc /* ReceiveService withdraws the request in work. It carries nothing, because at
             most one request is in work. */
    }
    item def DecoderRunLimit :> Directive {
        doc /* The time limit of the FT8 DecoderRun in work has come (CL-007-03). It carries
             nothing. */
    }
    item def DecoderRestart :> Directive {
        doc /* ReceiveService restarts the decoder: the request in work ends at once, and the
             decoder drops what it holds (CL-007-03). It carries nothing, because at most
             one request is in work. */
    }

    enum def QSOStep {
        doc /* The step of the station's QSO, as the message the station transmits next:
             WSJT-X's nQSOProgress. */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.5.7"; }
        enum calling { doc /* 0: Tx6, the CQ. */ }
        enum replying { doc /* 1: Tx1. */ }
        enum signalReport { doc /* 2: Tx2. */ }
        enum rogerSignalReport { doc /* 3: Tx3. */ }
        enum rogers { doc /* 4: Tx4. */ }
        enum signoff { doc /* 5: Tx5. */ }
    }
    attribute def StationCallsigns {
        doc /* The two callsigns OperatingModeFunctions needs from the station. */
        attribute ownCallsign : Callsign[0..1] {
            doc /* The profile's callsign: WSJT-X's MyCall. Absent while the profile has
                 none. */ }
        attribute otherCallsign : Callsign[0..1] {
            doc /* The callsign of the station of the current QSO: WSJT-X's DxCall. Absent
                 without a QSO. */ }
    }
    attribute def APrioriKnowledge {
        doc /* What the station knows before a DecoderRun: WSJT-X's MyCall, DxCall, DxGrid,
             nQSOProgress, nfqso, nftx, lft8apon, CQ-only AP and ncontest, and the decoder's
             settings ndepth and the SuperFox F Tol. It is fixed for the whole DecoderRun. */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.2.1, 3.5.7"; }
        attribute callsigns : StationCallsigns;
        attribute step : QSOStep;
        attribute rxOffsetHz : Real { doc /* The receive audio frequency: WSJT-X's nfqso. */ }
        attribute txOffsetHz : Real { doc /* The transmit audio frequency: WSJT-X's nftx. */ }
        attribute otherGrid : Grid[0..1] {
            doc /* The grid of the station of the current QSO, 4 or 6 characters:
                 WSJT-X's DxGrid. Absent while it is not known. */ }
        attribute cqOnly : Boolean {
            doc /* WSJT-X's CQ-only AP: while it is true, a-priori decoding tries what WSJT-X's
                 decoder tries under it (CL-007-10). When it is true is QSOService's rule
                 (WstxStandardQso::'CL-010-26'). */ }
        attribute ft8APEnabled : Boolean {
            doc /* WSJT-X's lft8apon: the shack's setting Enable AP
                 (WstxQsoControl::QSOShared::ft8APEnabled), by which the FT8 decoder tries
                 a-priori decoding (CL-007-10). */ }
        attribute activity : Activity {
            doc /* The station's special activity: WSJT-X's ncontest, none 0, naVHF, wwDigi
                 and arrlDigi 1, euVHF 2, fieldDay 3, rtty 4, hound 7. */ }
        attribute decodeDepth : DecodeDepth {
            doc /* WSJT-X's ndepth: the shack's setting Decode depth
                 (WstxQsoControl::QSOShared::decodeDepth). */ }
        attribute superFoxToleranceHz : Integer {
            doc /* WSJT-X's F Tol of a Hound (its setting Ftol_SF): how far from where
                 WSJT-X's SuperFox decoder looks for a SuperFox signal at rxOffsetHz it
                 searches (WstxDecode::'CL-007-16'); the shack's setting
                 (WstxQsoControl::QSOShared::superFoxToleranceHz). */ }
    }
    enum def DecodeDepth {
        doc /* How deep the decoder searches: WSJT-X's Decode depth (ndepth 1, 2, 3). */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline: the Decode menu"; }
        enum fast;
        enum normal;
        enum deep;
    }
    item def DecodeEnd :> Answer {
        doc /* The end of a request, a result and no Failure: a cancelled DecoderRun ended
             where ReceiveService asked it to. The ProcessingResults given before it stay
             valid. Its DecoderRun went to its end when it is not cancelled and is no
             DecodeRefusal. */
        ref item request : ProcessingRequest { doc /* The request it ends. */ }
        attribute cancelled : Boolean {
            doc /* True when the DecoderRun ended before WSJT-X's decoder would have ended
                 it, because ReceiveService withdrew the request (Cancel) or restarted the
                 decoder (DecoderRestart); false when the DecoderRun went to its end, also
                 when it gave no ProcessingResult, and for a DecodeRefusal. */ }
    }
    enum def DecodeRefusalReason {
        doc /* Why a request is not taken. */
        enum busy {
            doc /* It came while another request was in work. */ }
        enum invalidRequest {
            doc /* A sample is not a finite number, more samples are given than
                 OperatingModeFigures allows for the OperatingMode, the period start is not a
                 whole multiple of the period length of the OperatingMode, an FT8 request
                 names no DecoderRun, or an FT4 request names one. */ }
    }
    item def DecodeRefusal :> DecodeEnd, Refusal {
        doc /* The end of a request that was not taken: nothing of it was decoded, and the
             decoder holds what it held before (CL-007-03). It ends the request as a
             DecodeEnd does. */
        attribute reason : DecodeRefusalReason;
        assert constraint notTaken { not cancelled }
    }

    enum def CallsignFieldKind {
        doc /* What a callsign field of a message contains: a callsign, a token such as CQ, or a
             hash. */
        enum callsign {
            doc /* A callsign: 1 to 13 upper-case characters, 11 at most in a nonstandard
                 message. */ }
        enum token { doc /* CQ, DE, QRZ, or CQ with its modifier (CQ DX, CQ 123). */ }
        enum hash { doc /* A hashed callsign. */ }
    }
    enum def QSOExchangeKind {
        enum blank { doc /* Nothing; neither value. */ }
        enum grid { doc /* A 4-character grid, in textValue. */ }
        enum signalReport {
            doc /* A report, as WSJT-X's unpacker gives it (Protocol.md 1.4.1). In
                 numericValue. */ }
        enum roger { doc /* RRR, RR73 or 73, in textValue. */ }
        enum 'state' {
            doc /* A state or province of WSJT-X's table (Protocol.md 1.2), in
                 textValue. */ }
        enum serial { doc /* A serial number, in numericValue. */ }
    }

    attribute def CallsignField {
        doc /* A callsign or a token has its text and no hash fields. A hash has its width (10,
             12 or 22 bits) and its value, WSJT-X's hash of the callsign (Protocol.md 1.6.1);
             its text is the callsign the station has learned for it, without brackets, and
             absent until then. */
        attribute kind : CallsignFieldKind;
        attribute text : String[0..1];
        attribute hashBits : Integer[0..1];
        attribute hashValue : Integer[0..1];
    }
    attribute def QSOExchange {
        doc /* is: What the two stations must give each other in a QSO - normally the
             SignalReport, in a contest what its rules say - as one message carries it. Its kind
             fills textValue or numericValue, as QSOExchangeKind says; the other one is absent.
             limits: A command to the radio with its response is a request and its answer; a
             name such as BrowserExchange between two parts is an interface and is named as
             one.
             source: amateur radio usage; the rules of a contest */
        attribute kind : QSOExchangeKind;
        attribute textValue : String[0..1];
        attribute numericValue : Integer[0..1];
        assert constraint bounded {
            (kind != QSOExchangeKind::signalReport or numericValue == null
                or (numericValue >= -50 and numericValue <= 231))
            and (kind != QSOExchangeKind::serial or numericValue == null
                or (numericValue >= 1 and numericValue <= 7999))
        }
    }
    attribute def PayloadFields {
        doc /* The fields of a message: one variant per message family, each with all its
             fields and no others; each field has the value of its word in the text.
             The text of a family is the words its variant names, in that order, written
             as WSJT-X writes them; a word in [ ] may be absent; a hashed callsign is written
             '<CALL>' when its callsign is known and '<...>' otherwise (CL-024-01). A
             message of the family wspr has its text and no fields.
             The 'type' of a variant is the name of its family (MessageFamily) in snake
             case; the families standard and portable share the variant of standard. */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 1.5, 1.6.5"; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }
    attribute def FreeTextFields :> PayloadFields {
        doc /* Family freeText. Text: the value, 1 to FreeText::maxCharacters characters of
             FreeText::alphabet with no blank at either end. */
        attribute 'type' : String = "free_text";
        attribute value : String;
    }
    attribute def TelemetryFields :> PayloadFields {
        doc /* Family telemetry. Text: the value, 18 upper-case hexadecimal digits, the
             first 0 to 7. */
        attribute 'type' : String = "telemetry";
        attribute value : String;
    }
    attribute def StandardFields :> PayloadFields {
        doc /* Families standard and portable. Text: to from [R] [QSOExchange]; a callsign
             that carries it is followed by /R (standard) or /P (portable). The QSOExchange is
             blank, a grid, a SignalReport written +NN or -NN, or with three digits and no
             sign from 100 on, or RRR, RR73 or 73; R and a SignalReport form one word, R-NN or
             R+NN.
             ack is the R. A grid field that contains RR73 has the QSOExchange roger RR73. */
        attribute 'type' : String = "standard";
        attribute 'to' : CallsignField;
        attribute 'from' : CallsignField;
        attribute ack : Boolean;
        attribute qsoExchange : QSOExchange;
    }
    attribute def RTTYRoundupFields :> PayloadFields {
        doc /* Family rttyRoundup. Text: [TU;] to from [R] SignalReport QSOExchange. tu is
             the TU;, ack the R; the SignalReport is 5N9; the QSOExchange is a serial, written
             with 4 digits, or a state or province. */
        attribute 'type' : String = "rtty_roundup";
        attribute tu : Boolean;
        attribute 'to' : CallsignField;
        attribute 'from' : CallsignField;
        attribute ack : Boolean;
        attribute signalReport : Integer;
        attribute qsoExchange : QSOExchange;
        assert constraint bounded {
            signalReport >= 529 and signalReport <= 599 and signalReport % 10 == 9
        }
    }
    attribute def DXpeditionFields :> PayloadFields {
        doc /* Family dxpedition. Text: first RR73; second hashed SignalReport. The
             SignalReport is even, written +NN or -NN. */

        attribute 'type' : String = "dxpedition";
        attribute 'first' : CallsignField;
        attribute 'second' : CallsignField;
        attribute hashed : CallsignField;
        attribute signalReport : Integer;
        assert constraint bounded { signalReport >= -30 and signalReport <= 32 }
    }
    attribute def FieldDayFields :> PayloadFields {
        doc /* Family fieldDay. Text: to from [R] <transmitters><class> section. class is
             A to F, or G or H as WSJT-X shows the classes 6 and 7; section is an entry of
             WSJT-X's ARRL and RAC table (Protocol.md 1.2). */
        attribute 'type' : String = "field_day";
        attribute 'to' : CallsignField;
        attribute 'from' : CallsignField;
        attribute ack : Boolean;
        attribute transmitters : Integer;
        attribute 'class' : String;
        attribute section : String;
        assert constraint bounded { transmitters >= 1 and transmitters <= 32 }
    }
    attribute def NonstandardFields :> PayloadFields {
        doc /* Family nonstandard. Text: hashedCallsign fullCallsign [roger];
             fullCallsign hashedCallsign [roger] when hashSecond; CQ fullCallsign when cq.
             roger is RRR, RR73 or 73, or the empty text when the message has none. */
        attribute 'type' : String = "nonstandard";
        attribute fullCallsign : CallsignField;
        attribute hashedCallsign : CallsignField;
        attribute hashSecond : Boolean;
        attribute cq : Boolean;
        attribute roger : String;
    }
    attribute def EuVHFFields :> PayloadFields {
        doc /* Family euVHF. Text: to from [R] <report><serial> grid. Both callsigns are
             hashes; serial is written with 4 digits; grid has 6 characters. */
        attribute 'type' : String = "eu_vhf";
        attribute 'to' : CallsignField;
        attribute 'from' : CallsignField;
        attribute ack : Boolean;
        attribute signalReport : Integer;
        attribute serial : Integer;
        attribute grid : Grid;
        assert constraint bounded {
            signalReport >= 52 and signalReport <= 59 and serial >= 1 and serial <= 2047
        }
    }

    item def ProcessingResult :> Status {
        doc /* What the decoder gives for one message it decodes: a message that WSJT-X's
             decoder shows, with the values it reports. The decoder gives it unasked, as it
             decodes the message; it is no answer to its request, whose one answer is its
             DecodeEnd. ReceiveService publishes it as a DecodedMessage
             (WstxDecodedMessages::DecodedMessage), which adds its source and its number. */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.1.4"; }
        ref item request : ProcessingRequest { doc /* The request whose DecoderRun found it. */ }
        attribute payload77 : PayloadBits[0..1] {
            doc /* The 77 bits of the message; absent for a message of a SuperFox
                 transmission (WstxDecode::'CL-007-16'). */ }
        attribute i3 : Integer[0..1] { doc /* Absent exactly when payload77 is absent. */ }
        attribute n3 : Integer[0..1] { doc /* Present only when i3 is 0. */ }
        attribute text : String {
            doc /* The message as WSJT-X shows it (PayloadFields), at most
                 MessageTextLimits::maxCharacters characters; of a SuperFox transmission as
                 WstxDecode::'CL-007-16' gives it. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute fields : PayloadFields[0..1] {
            doc /* Absent only for the family wspr, and for the free text and the
                 verification code of a SuperFox transmission. */ }
        attribute dtSeconds : Real {
            doc /* The start of the transmission against its nominal start (OperatingModeFigures),
                 with the first sample of the request's audio as the period start, as
                 WSJT-X's decoder reports it (Protocol.md 3.5.8, 3.6.6). */ }
        attribute measuredOffsetHz : Real {
            doc /* The audio frequency of its lowest tone, as WSJT-X's decoder finds it in
                 AudioRange (Protocol.md 3.5.3, 3.5.4, 3.6.2, 3.6.3). */ }
        attribute snrDb : Integer {
            doc /* The signal-to-noise ratio in whole dB on the 2500 Hz scale of WSJT-X,
                 as its decoder reports it (Protocol.md 3.5.8, 3.6.6). */ }
        attribute aPriori : Integer[0..1] {
            doc /* The a-priori type of a message decoded with the help of the request's
                 knowledge, as WSJT-X numbers it; absent for one decoded without it. 1: a CQ;
                 2: a message to the knowledge's ownCallsign; 3: a message of its
                 otherCallsign to its ownCallsign; 4, 5 and 6: that message with RRR, 73 or
                 RR73; 7: a message like one of the period before of the same parity (a7); 8:
                 a message of the otherCallsign to the ownCallsign, or its CQ, at the
                 knowledge's rxOffsetHz (a8) (Protocol.md 3.5.7, 3.5.10, 3.5.11, 3.6.5). */ }
        attribute lowConfidence : Boolean {
            doc /* True for an a-priori message whose quality is below WSJT-X's mark, which
                 WSJT-X shows with a question mark (Protocol.md 3.1.4); false for every
                 other message. */ }
        assert constraint bounded {
            (i3 == null or (i3 >= 0 and i3 <= 5))
                and (aPriori == null or (aPriori >= 1 and aPriori <= 8))
                and (n3 == null or (i3 == 0 and (n3 == 0 or n3 == 1 or n3 == 3 or n3 == 4
                or n3 == 5 or n3 == 6)))
        }
    }

    port def EncodeProcessing {
        doc /* Written from TransmitService's side; OperatingModeFunctions uses the conjugate.
             One EncodeRequest is open at a time, and its Waveform, EncodeRefusal or
             EncodeFailure, which names it, comes before TransmitService takes any other
             event. */
        out item request : EncodeRequest;
        in item waveform : Waveform;
        in item refusal : EncodeRefusal;
        in item failure : EncodeFailure;
    }
    interface def EncodeProcessingLink {
        doc /* A message to encode, and its waveform back. */
        end txControl : EncodeProcessing;
        end operatingModes : ~EncodeProcessing;
    }

    port def PackProcessing {
        doc /* Written from QSOService's side; OperatingModeFunctions uses the conjugate.
             Every PackRequest is answered at once by a PackAnswer or a PackRefusal that
             names it. */
        out item request : PackRequest;
        in item answer : PackAnswer;
        in item refusal : PackRefusal;
    }
    interface def PackProcessingLink {
        doc /* Whether a text can be transmitted, and as which message: from QSOService to
             OperatingModeFunctions. */
        end qso : PackProcessing;
        end operatingModes : ~PackProcessing;
    }
    item def PackRequest :> Command {
        doc /* A text of a message QSOService prepares, to be packed; the table of hashed
             callsigns learns from the text the encoder packs
             (WstxMessagePayload::'CL-024-01'). */
        attribute text : String;
    }
    item def PackAnswer :> Answer {
        doc /* The text packed. */
        ref item request : PackRequest { doc /* The request it answers. */ }
        attribute packed : PackedMessage;
    }
    item def PackRefusal :> Refusal {
        doc /* The text is not packed, for the reason for which the encoder would refuse it;
             nothing has changed. */
        ref item request : PackRequest { doc /* The request it answers. */ }
        attribute reason : EncodeRefusalReason;
    }

    item def EncodeRequest :> Command {
        doc /* One message to turn into audio; the table of hashed callsigns learns from the
             text the encoder packs (WstxMessagePayload::'CL-024-01'). */
        attribute text : String;
        attribute operatingMode : OperatingMode;
        attribute toneZeroHz : Real {
            doc /* The audio frequency of tone 0: WSJT-X's f0 (Protocol.md 2.7). */ }
    }
    enum def MessageFamily {
        doc /* The message families of the 77 bits, each with its type i3.n3. The reserved
             types 0.2, 0.7, 6 and 7 are no family. */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 1.1"; }
        enum freeText { doc /* 0.0 */ }
        enum dxpedition { doc /* 0.1 */ }
        enum fieldDay { doc /* 0.3 and 0.4 */ }
        enum telemetry { doc /* 0.5 */ }
        enum wspr { doc /* 0.6 */ }
        enum 'standard' { doc /* 1 */ }
        enum portable { doc /* 2: a standard message with /P */ }
        enum rttyRoundup { doc /* 3 */ }
        enum nonstandard { doc /* 4 */ }
        enum euVHF { doc /* 5 */ }
    }
    attribute def PackedMessage :> Message {
        doc /* A message as it goes on the air. */
        attribute normalizedText : String {
            doc /* The text that goes on the air: the normalized text in the form WSJT-X
                 transmits it (CL-009-10), each hashed callsign written as the callsign in
                 angle brackets. */ }
        attribute payload77 : PayloadBits;
        attribute i3 : Integer;
        attribute n3 : Integer[0..1] { doc /* Present only when i3 is 0. */ }
        attribute family : MessageFamily;
    }
    item def Waveform :> Answer {
        doc /* The audio of one message, as WSJT-X's transmitter makes it. */
        ref item request : EncodeRequest { doc /* The request it answers. */ }
        attribute packed : PackedMessage;
        attribute samples : Real[1..*] {
            doc /* Mono samples at 48 kHz from the first sample of the transmission to its
                 last, and nothing before or after them: 48 samples for each ms of the
                 frame length of the OperatingMode (OperatingModeFigures). The amplitude is 1,
                 with the ramp at each end; the first sample is 0 (Protocol.md 2.7). */ }
    }
    enum def EncodeRefusalReason {
        doc /* Why a text is not packed. */
        enum 'empty' { doc /* Nothing is left of the text after it is normalized. */ }
        enum tooLong {
            doc /* The normalized text has more than MessageTextLimits::maxCharacters
                 characters. */ }
        enum unsupportedFamily {
            doc /* A message of a family the station does not transmit: dxpedition, which a
                 semicolon other than one leading TU; marks. */ }
    }
    item def EncodeRefusal :> Refusal {
        doc /* The text of the message is not packed; nothing has changed. */
        ref item request : EncodeRequest { doc /* The request it answers. */ }
        attribute reason : EncodeRefusalReason;
    }
    item def EncodeFailure :> Failure {
        doc /* The text was packed, and the table of hashed callsigns has learned from it,
             but the lowest tone is outside the range of the OperatingMode
             (FT8WaveformContract, FT4WaveformContract): no Waveform is made. */
        ref item request : EncodeRequest { doc /* The request it answers. */ }
    }
    attribute def MessageTextLimits :> Limits {
        doc /* The limit of the text of a message. */
        attribute maxCharacters : Integer = 37;
    }
    attribute def FreeText {
        doc /* What a text of the family freeText may hold. */
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 1.2, 1.8.4"; }
        attribute alphabet : String = " 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ+-./?";
        attribute maxCharacters : Integer = 13;
    }
}
