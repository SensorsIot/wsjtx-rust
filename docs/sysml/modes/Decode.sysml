package WstxDecode {
    private import WstxTerms::Callsign;
    private import WstxTerms::Grid;
    private import ScalarValues::*;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelNotes::DesignGoal;
    private import WstxModesPart::OperatingModeFunctions;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModeProcessing::DecodeDepth;
    private import WstxModeProcessing::PeriodParity;
    private import WstxModeProcessing::ProcessingRequest;
    private import WstxModeProcessing::ProcessingResult;
    private import WstxModeProcessing::Cancel;
    private import WstxModeProcessing::DecoderRunLimit;
    private import WstxModeProcessing::DecoderRestart;
    private import WstxModeProcessing::DecodeEnd;
    private import WstxModeProcessing::DecodeRefusal;
    private import WstxModeProcessing::DecodeRefusalReason;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-007-03'> 'ProcessingResults of a DecoderRun' {
        subject operatingModes : OperatingModeFunctions;
        doc /* On every ProcessingRequest that ReceiveService gives, the decoder MUST give one
             ProcessingResult for each message that WSJT-X's decoder decodes in the same
             DecoderRun, and after them end the request with exactly one DecodeEnd, with at
             most one request in work at a time (ReceiveProcessing, DecoderRuns, DecodeRefusal,
             DecoderRunReference).
             A message is decoded, tested and valued as WSJT-X's decoder does it: a codeword
             gives a ProcessingResult only when it passes the parity checks and the CRC, and
             WSJT-X's other tests and its unpacker accept it.
             A request is decoded as WSJT-X's decoder decodes in a DecoderRun with these
             parameters: the audio, the UTC of the period, the DecoderRun and the knowledge of
             the request, its decodeDepth as WSJT-X's Decode depth among it; WSJT-X's standard
             FT8 decoder, not the multithreaded one; a-priori decoding as the knowledge's
             ft8APEnabled says (CL-007-10); nfa and nfb from AudioRange, and nfb
             AudioRange::houndHighHz for an FT8 request whose activity is hound; new data
             (newdat), and nagain off. It decodes every sample given, whatever the DecoderRun,
             as WSJT-X's decoder decodes the buffer it is given. An FT8 request of an even
             period whose activity is hound is decoded for the SuperFox transmission instead
             (CL-007-16).
             The decoder holds from one request to the next what WSJT-X's decoder holds:
             within a period, the messages of the FT8 DecoderRuns, their subtraction and the
             period's list of messages; from period to period, what a7 uses.
             A request whose OperatingMode or period start differs from that of the request
             before, the last request that did not end with a DecodeRefusal, first drops
             what the decoder holds of that period: its audio, its early messages and their
             subtraction, and the list of its messages, as WSJT-X's decoder releases its
             input; the a7 tables and the table of hashed callsigns stay, and an FT4 request
             leaves the FT8 a7 tables as they are.
             A cancelled request leaves what it has given: its messages stay in the period's
             list and in the a7 table, a cancelled first DecoderRun gives the second
             DecoderRun its messages to subtract, and the table of hashed callsigns holds
             what it learned.
             A request that ends with a DecodeRefusal is not taken and changes nothing the
             decoder holds.
             A message whose text equals one in the period's list, given earlier in the same
             period and not dropped since, is not given again: after a request of the other
             OperatingMode the final FT8 DecoderRun gives again a message its first
             DecoderRun gave. An a7 or a8 message is not compared with the list (FT8), and an
             FT4 message only with those of its own DecoderRun.
             A DecoderRun goes on to its end also when it gives no ProcessingResult, and
             whatever ReceiveService makes of the ProcessingResults it has given: one that
             ReceiveService refuses changes nothing of the DecoderRun.
             A request that is not of its form ends at once with a DecodeRefusal with the
             reason invalidRequest and is not decoded.
             A request that comes while another is in work ends at once with a DecodeRefusal
             with the reason busy and is not decoded; the request in work goes on.
             The two checks go in this order, and the order counts: busy, then
             invalidRequest; a request not of its form that comes while another is in work
             ends with busy.
             The ProcessingResults of a request come in the order in which WSJT-X's decoder
             writes their messages.
             A DecoderRunLimit ends the FT8 DecoderRun in work as WSJT-X's time limit ends it:
             the first DecoderRun after the candidate in work, the second DecoderRun before its
             next subtraction; the request then ends as usual.
             A Cancel ends the request in work at its next stop point: in the first DecoderRun
             after the candidate in work, in the second DecoderRun before its next subtraction,
             in the final DecoderRun and in FT4 after the candidate, the a7 entry or the a8
             decoding in work. A final DecoderRun that decodes a SuperFox transmission
             (CL-007-16) has no stop point before its end: it gives all the messages of the
             transmission. A message decoded up to the stop point is given and held, as
             WSJT-X gives and holds the message of the candidate in work when its time limit
             comes; no ProcessingResult follows it, and the DecodeEnd is cancelled.
             Up to its stop point a request gives the ProcessingResults it gives without the
             DecoderRunLimit or the Cancel; a request in work gives them also when another
             request comes.
             A Cancel or a DecoderRunLimit while no request is in work, and a DecoderRunLimit
             in the final DecoderRun or in FT4, changes nothing.
             A DecoderRestart ends the request in work at once, whether or not its DecoderRun
             reaches a stop point, also after a Cancel, as WSJT-X ends the open request when
             it restarts its decoder process: the ProcessingResults given before it stay given,
             no ProcessingResult follows it, and its DecodeEnd, cancelled, comes before the
             decoder takes any other item. The decoder then drops all it holds of the period
             and the a7 tables, which only FT8 has, as WSJT-X's decoder loses them with its
             process, and takes the next request as a decoder that has just started; the
             table of hashed callsigns stays (WstxMessagePayload::'CL-024-01'). A
             DecoderRestart while no request is in work changes nothing.
             Each ProcessingResult carries the text and the fields that the payload reader
             gives for its own payload77.
             The a-priori decoding of a DecoderRun is tried with the knowledge of that
             DecoderRun's ProcessingRequest, and each message it decodes is given in that
             DecoderRun with its a-priori type. */
        require WstxMessagePayload::'CL-007-09' { in :>> operatingModes = operatingModes; }
        require 'CL-007-10' { in :>> operatingModes = operatingModes; }
        require 'CL-007-16' { in :>> operatingModes = operatingModes; }
        @FollowsSource { reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.1 to 3.6"; }
        @DiffersFromSource {
            what = "WSJT-X lets the operator choose its multithreaded FT8 decoder; the decoder "
                + "decodes with the standard one only, the rule of 'CL-007-03', so that its "
                + "ProcessingResults do not depend on the PC (CL-057-02).";
        }
        @DiffersFromSource {
            what = "WSJT-X's restart of its decoder process also loses the table of hashed "
                + "callsigns; the decoder holds it, one table for each StationRun "
                + "(WstxMessagePayload::'CL-024-01').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        @ImplementedIn {
            module = "server/src/modes/decoder/mod.rs; server/src/modes/decoder/search.rs; "
                + "server/src/modes/decoder/subtraction.rs; server/src/modes/decoder/apriori.rs; "
                + "server/src/modes/decoder/baseband.rs; "
                + "server/src/modes/decoder/bitmetrics.rs; "
                + "server/src/modes/decoder/channel.rs; "
                + "server/src/modes/decoder/coarse_ft4.rs; server/src/modes/decoder/fit.rs; "
                + "server/src/modes/decoder/history.rs; "
                + "server/src/modes/decoder/parallel.rs; "
                + "server/src/modes/decoder/physical_ft4.rs; "
                + "server/src/modes/decoder/physical_sync.rs; "
                + "server/src/modes/decoder/snr.rs; "
                + "server/src/modes/decoder/synchronization.rs; "
                + "server/src/modes/decoder/waveform.rs";
        }
    }

    state def DecoderRuns {
        doc /* The DecoderRuns. An event in a state that has no transition for it
             changes nothing, and the machine sends nothing for it. */
        ref part operatingModes : OperatingModeFunctions;
        attribute validRequest : Boolean := false {
            doc /* True for a ProcessingRequest of its form (ProcessingRequest): the rule
                 of CL-007-03 that refuses any other with invalidRequest. */ }
        attribute decoderRunDone : Boolean := false {
            doc /* True when the DecoderRun in work has gone to its end, or has reached the
                 stop point a DecoderRunLimit sets (inWork), or has reached its stop point
                 after a Cancel (stopping), as CL-007-03 says. */ }
        attribute messageDecoded : Boolean := false {
            doc /* True when the DecoderRun in work has decoded a message that CL-007-03
                 gives, until its ProcessingResult is given. */ }
        ref item request : ProcessingRequest[0..1] {
            doc /* The request in work; absent in idle. */ }

        entry; then idle;
        state idle;
        state inWork { doc /* A request is in work. */ }
        state stopping {
            doc /* A Cancel has come; the DecoderRun goes on to its next stop point
                 (CL-007-03). */ }

        transition taken first idle accept req : ProcessingRequest via operatingModes.rxControl
            if validRequest do assign request := req then inWork;
        transition refused first idle accept req : ProcessingRequest via operatingModes.rxControl
            if not validRequest
            do send new DecodeRefusal(request = req, reason = DecodeRefusalReason::invalidRequest)
                via operatingModes.rxControl
            then idle;
        transition skipped first inWork accept req : ProcessingRequest via operatingModes.rxControl
            do send new DecodeRefusal(request = req, reason = DecodeRefusalReason::busy)
                via operatingModes.rxControl
            then inWork;
        transition found first inWork accept when messageDecoded
            do send new ProcessingResult(request = request)
                via operatingModes.rxControl then inWork;
        transition cancelled first inWork accept Cancel via operatingModes.rxControl then stopping;
        transition restartedInWork first inWork accept DecoderRestart via operatingModes.rxControl
            do action {
                send new DecodeEnd(request = request, cancelled = true)
                    via operatingModes.rxControl;
                assign request := null;
            }
            then idle {
            doc /* The DecoderRun ends at once, at a stop point or not; no ProcessingResult
                 follows, and the decoder drops all it holds but the table of hashed callsigns
                 (CL-007-03). */ }
        transition restartedStopping first stopping accept DecoderRestart
            via operatingModes.rxControl
            do action {
                send new DecodeEnd(request = request, cancelled = true)
                    via operatingModes.rxControl;
                assign request := null;
            }
            then idle {
            doc /* The DecoderRun that a Cancel has met ends at once, without waiting for its
                 stop point; no ProcessingResult follows, and the decoder drops all it holds but
                 the table of hashed callsigns (CL-007-03). */ }
        transition foundStopping first stopping accept when messageDecoded
            do send new ProcessingResult(request = request) via operatingModes.rxControl
            then stopping;
        transition stopped first stopping accept when decoderRunDone
            do action {
                send new DecodeEnd(request = request, cancelled = true)
                    via operatingModes.rxControl;
                assign request := null;
            }
            then idle;
        transition skippedStopping first stopping accept req : ProcessingRequest
            via operatingModes.rxControl
            do send new DecodeRefusal(request = req, reason = DecodeRefusalReason::busy)
                via operatingModes.rxControl
            then stopping;
        transition limited first inWork accept DecoderRunLimit
            via operatingModes.rxControl then inWork {
            doc /* The first or second DecoderRun in work ends at its stop point; in the final
                 DecoderRun and in FT4 nothing changes (CL-007-03). */ }
        transition ended first inWork accept when decoderRunDone
            do action {
                send new DecodeEnd(request = request, cancelled = false)
                    via operatingModes.rxControl;
                assign request := null;
            }
            then idle;
    }
    requirement <'CL-007-16'> 'SuperFox transmissions decoded for a Hound' {
        subject operatingModes : OperatingModeFunctions;
        doc /* For an FT8 ProcessingRequest of an even period whose activity is hound, the
             decoder MUST decode the SuperFox transmission of that period as WSJT-X's decoder
             does with its setting SuperFox on, and give each message of it as a
             ProcessingResult (SuperFoxReference).
             In such a period the first and second DecoderRuns give no ProcessingResult, and
             the final DecoderRun decodes the SuperFox transmission in place of the FT8
             transmissions, as WSJT-X's decoder does then (sfrx_decode): it looks for it at
             the knowledge's rxOffsetHz, as WSJT-X's at its nfqso, within the knowledge's
             superFoxToleranceHz; a SuperFox signal farther away gives no
             ProcessingResult.
             Each message that WSJT-X's SuperFox unpacker gives for a decoded transmission is
             one ProcessingResult, in the order of the unpacker: the CQ of the Fox, each
             message to a Hound (its callsign, the Fox's callsign and RR73 or a SignalReport)
             and the free text. Each has the SNR, the DT and the frequency of the SuperFox
             signal, as that unpacker gives them; its text is the text WSJT-X shows; the CQ and
             each message to a Hound have the fields of StandardFields, the free text none; none
             has payload77, i3 or n3. The hashed callsigns of the messages are looked up in the
             table of CL-024-01 as WSJT-X's SuperFox unpacker looks them up.
             A transmission that does not pass the SuperFox check of WSJT-X gives no
             ProcessingResult. Every SuperFox transmission carries a verification code, and of
             each decoded one the code is given last, as WSJT-X gives it: the text
             '$VERIFY$ <Fox's callsign> <six digits>', no fields
             (WstxSpecialActivities::'CL-024-07'). An odd period, every period of an
             activity other than hound and every FT4 request are decoded as CL-007-03 says. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: lib/ft8_engine_kernel.f90 (the SuperFox "
                + "decoder of a Hound in an even period at nzhsym 50), lib/superfox/sfrx_sub.f90 "
                + "and lib/superfox/sfox_unpack.f90; the setting SuperFox of Configuration.cpp, "
                + "on by default";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def SuperFoxReference {
        doc /* What the decoder of SuperFox transmissions is compared with: for a SuperFox
             transmission made by WSJT-X's SuperFox transmitter, the messages WSJT-X's decoder
             gives for it with its setting SuperFox on, in their order, the verification code
             last. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: lib/superfox (sfox_gen_gfsk.f90, "
                + "sfrx_sub.f90, sfox_unpack.f90)";
        }
    }

    verification <'TC-004-008'> 'A SuperFox decoded' {
        subject operatingModes : OperatingModeFunctions;
        @CaseLevel { level = 1; }
        enum def SuperFoxContent {
            enum houndMessages;
            enum withCQ;
            enum withFreeText {
                doc /* The free text gives a ProcessingResult without fields. */ }
            enum hashedHound {
                doc /* A message to a Hound whose callsign is not a standard one, transmitted as
                     its hash: its text shows the callsign the table holds. */ }
            enum notDecoded {
                doc /* A transmission that fails the SuperFox check: no ProcessingResult. */ }
        }
        in content : SuperFoxContent default SuperFoxContent::houndMessages {
            ref varies :> operatingModes.rxControl.request.samples; }
        in parity : PeriodParity default PeriodParity::even {
            doc /* odd: the period is decoded for FT8 transmissions (CL-007-03). */
            ref varies :> operatingModes.rxControl.request.periodStartUTCMs; }
        enum def SuperFoxActivity {
            enum hound;
            enum other {
                doc /* Stands for every activity but hound, which the rules treat alike: the
                     even period is decoded for FT8 transmissions (CL-007-03). */ }
        }
        in activity : SuperFoxActivity default SuperFoxActivity::hound {
            ref varies :> operatingModes.rxControl.request.knowledge.activity; }
        in operatingMode : OperatingMode :> operatingModes.rxControl.request.operatingMode
            default OperatingMode::ft8 {
            doc /* ft4: the even period is decoded as CL-007-03 says; the request names no
                 DecoderRun. */ }
        enum def SuperFoxPlace {
            enum atRxOffset;
            enum away {
                doc /* The SuperFox signal farther than the knowledge's superFoxToleranceHz
                     from where it is looked for: no ProcessingResult. */ }
        }
        in place : SuperFoxPlace default SuperFoxPlace::atRxOffset {
            ref varies :> operatingModes.rxControl.request.knowledge.rxOffsetHz;
            ref variesToo :> operatingModes.rxControl.request.knowledge.superFoxToleranceHz; }
        enum def FT8DecoderRunMet {
            enum 'final';
            enum earlier {
                doc /* Stands for the first and the second DecoderRun: no ProcessingResult. */ }
        }
        in decoderRun : FT8DecoderRunMet default FT8DecoderRunMet::'final' {
            ref varies :> operatingModes.rxControl.request.decoderRun; }
        objective { verify 'CL-007-16'; }
    }

    attribute def DecoderRunReference {
        doc /* What the ProcessingResults of a DecoderRun are compared with: the messages that
             WSJT-X's decoder decodes by its rules in the same DecoderRun, each with the text it
             was transmitted with. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.1.3, 3.2.1, 3.5.1, 3.5.13";
        }
    }

    requirement <'CL-007-06'> 'Decode quality' {
        subject operatingModes : OperatingModeFunctions;
        doc /* For the ProcessingRequests of the corpus of DecodeQuality the decoder MUST give
             a ProcessingResult for at least the shares of its transmissions that
             DecodeQuality states, with the accuracy of DT, frequency and SNR it states, and
             for at least jt9MatchedPct of the messages WSJT-X's jt9 prints for its recorded
             periods, with a-priori decoding on and with it off.
             No share is promised beyond that corpus: for another input level, carrier phase,
             frequency drift or neighbouring signal the decoder gives what WSJT-X's decoder
             gives (CL-007-03). */
        @DesignGoal;
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def DecodeQuality {
        doc /* The corpus of the decode quality and its shares.
             Each signal is the noise-free output of WSJT-X's ft8sim or ft4sim for its
             message, lowest tone and DT, with the SNR argument 99 and no fading, scaled to
             its level. The noise is white Gaussian noise at 12 kHz from a seeded
             generator. The SNR of a signal is its power over the power of the noise in
             2500 Hz, as ft8sim and ft4sim reckon it.
             A case is one period of OperatingModeFigures' decode samples, decoded as jt9
             decodes a file: FT8 in the first, second and final DecoderRuns, each with the
             samples up to its step and none after; the knowledge has no callsigns, the step
             calling, rxOffsetHz and txOffsetHz both this rxOffsetHz, cqOnly false,
             ft8APEnabled true, also where the recorded periods are decoded with it false, and
             the activity none.
             A level is levelSignals periods of one OperatingMode, each with one signal of CQ
             K1ABC FN42, at the lowest tones levelTonesHz and the DT values levelDTS, in turn.
             A pair is pairSignals periods with two signals that start together at DT 0:
             CQ K1ABC FN42 at pairTonesHz, in turn, and W1AW K1ABC RR73 one or two tone
             spacings above it; the stronger at pairSnrDb.
             The shares, the accuracy and the comparison with jt9 count the ProcessingResults
             of whole periods: in FT8 those of the first, second and final DecoderRuns of a
             period together, in FT4 those of its one request.
             The accuracy is measured on accuracySignals periods of one signal without
             noise at accuracyAmplitude, at the lowest tones accuracyTonesHz and the DT
             values levelDTS, in turn.
             The recorded periods are the 22 FT8 recordings of ft8_lib at commit
             9fec6ca39886edbf96f4f5e71edc76da5074e871 (test/wav, 191111_*.wav and
             websdr_test*.wav), and WSJT-X's sample recordings ft8Recording and
             ft4Recording at BehaviorBaseline. Their reference is what WSJT-X's jt9 prints
             for them with -8 or -5 and -d 3 and no other option: the callsigns K1ABC and
             W9XYZ and the grid EN37, nfqso 1500 Hz and no nftx, napwid 75 Hz, a-priori
             decoding on; with a-priori decoding off, what jt9 prints for them in its stream
             mode with its setting ft8_ap_on false, since its file mode always decodes with it.
             The decoder's requests for them have the knowledge ownCallsign K1ABC,
             otherCallsign W9XYZ, otherGrid EN37, the step calling, rxOffsetHz and txOffsetHz
             1500 Hz, cqOnly false, ft8APEnabled as that reference has it, and the activity
             none. With the step calling no message depends on nftx or txOffsetHz. A message
             jt9 prints counts when its transmission lies wholly inside the recording and its
             frequency is from AudioRange::audioRangeLowHz to audioRangeHighHz less the
             OperatingMode's bandwidth (OperatingModeFigures); it matches when the decoder
             gives a ProcessingResult of the same text within jt9MatchHz.
             The reference of each recording is what the baseline's own jt9 prints for it,
             run once for that file alone. The decoder decodes each recording from station
             start, as jt9 decodes it from its own start, so no a7 table carries over from
             one recording to the next. Its requests take as periodStartUTCMs 00:00:00 UTC on
             2000-01-01; with one recording per start a7 has no earlier period, so nothing of
             a ProcessingResult depends on it. */
        attribute strongDecodedPct : Integer = 90 {
            doc /* At least this share of the signals of the strong level is decoded. */ }
        attribute weakDecodedPct : Integer = 50 {
            doc /* At least this share of the signals of the weak level is decoded. */ }
        attribute ft8StrongSnrDb : Integer = -15;
        attribute ft8WeakSnrDb : Integer = -18;
        attribute ft4StrongSnrDb : Integer = -10;
        attribute ft4WeakSnrDb : Integer = -13;
        attribute overlapDecodedPct : Integer = 90 {
            doc /* Of the pairs two tone spacings apart, each signal is decoded in at least
                 this share; both are at pairSnrDb. */ }
        attribute oneSpacingDifferenceDb : Integer = 6 {
            doc /* The weaker signal of a pair one tone spacing apart is this much
                 weaker. */ }
        attribute oneSpacingStrongDecodedPct : Integer = 90 {
            doc /* Of such pairs, the stronger signal is decoded in at least this share. */ }
        attribute oneSpacingWeakDecodedPct : Integer = 50 {
            doc /* Of such pairs, the weaker signal is decoded in at least this share. */ }
        attribute ft8DTToleranceS : Real = 0.02 {
            doc /* A decoded FT8 DT lies within this of the true DT. */ }
        attribute ft4DTToleranceS : Real = 0.012 {
            doc /* A decoded FT4 DT lies within this of the true DT. */ }
        attribute ft8FrequencyToleranceHz : Integer = 1 {
            doc /* A decoded FT8 frequency lies within this of the true frequency. */ }
        attribute ft4FrequencyToleranceHz : Integer = 3 {
            doc /* A decoded FT4 frequency lies within this of the true frequency. */ }
        attribute jt9SnrToleranceDb : Integer = 1 {
            doc /* A matched ProcessingResult's SNR lies within this of jt9's. */ }
        attribute strongAwgnSnrToleranceDb : Integer = 3 {
            doc /* The reported SNR of a signal of the strong level lies within this of
                 its true SNR. */ }
        attribute levelSignals : Integer = 40;
        attribute pairSignals : Integer = 20;
        attribute accuracySignals : Integer = 20;
        attribute pairSnrDb : Integer = -10;
        attribute jt9MatchedPct : Integer = 98;
        attribute jt9MatchHz : Integer = 5;
        attribute levelTonesHz : Real[3] ordered = (250.0, 1000.3, 3400.0);
        attribute levelDTS : Real[3] ordered = (-0.4, 0.0, 0.5);
        attribute pairTonesHz : Real[3] ordered = (700.3, 950.3, 1200.3);
        attribute accuracyTonesHz : Real[3] ordered = (250.0, 250.5, 1000.3);
        attribute accuracyAmplitude : Real = 0.15;
        attribute rxOffsetHz : Real = 1500.0;
        attribute ft8Recording : String = "samples/FT8/210703_133430.wav" {
            doc /* The FT8 recording of WSJT-X at BehaviorBaseline on which memory,
                 repeatability, the logical processors and the DecoderRuns in work are
                 measured (DecodeBudgets, Repeatability, CL-057-02, CL-007-03). */ }
        attribute ft4Recording : String = "samples/FT4/000000_000002.wav" {
            doc /* The same for FT4. */ }
    }

    requirement <'CL-007-07'> 'No false ProcessingResults' {
        subject operatingModes : OperatingModeFunctions;
        doc /* The decoder MUST give, for a ProcessingRequest, no ProcessingResult that is not
             a transmission of its audio, beyond the messages WSJT-X's jt9 prints for the same
             audio (NoTransmissionCorpus).
             A period of the corpus of DecodeQuality gives no ProcessingResult other than its
             signals.
             A period of NoTransmissionCorpus gives no ProcessingResult, unless jt9 at depth
             Deep with the same callsigns prints the same message for it. */
        @DesignGoal;
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def NoTransmissionCorpus {
        doc /* The audio that contains no transmission of its OperatingMode: noisePeriods periods
             of each OperatingMode of white Gaussian noise from a seeded generator, a quarter
             each at the standard deviations noiseStdDevs of full scale; and one period each
             of silence, of a transmission of the other OperatingMode, and of a transmission
             whose 91 bits carry a wrong CRC under a valid code (Protocol.md part 2), the last two
             without noise at the amplitude signalAmplitude. The requests are those of
             DecodeQuality. */
        attribute noisePeriods : Integer = 1000;
        attribute noiseStdDevs : Real[4] ordered = (0.001, 0.01, 0.05, 0.1);
        attribute signalAmplitude : Real = 0.15;
    }

    requirement <'CL-007-08'> 'The same ProcessingResults for the same requests' {
        subject operatingModes : OperatingModeFunctions;
        doc /* The decoder MUST give the same ProcessingResults in the same order whenever it
             is given the same requests in the same order from station start
             (Repeatability).
             Two runs give the same ProcessingResults when they give the same payloads in the
             same order with the same SNR, each DT and each frequency within the tolerance of
             Repeatability. */
        @DesignGoal;
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def Repeatability {
        doc /* Two runs on DecodeQuality::ft8Recording or ft4Recording. */
        attribute dtToleranceS : Real = 0.0001;
        attribute ft8RepeatToleranceHz : Real = 0.2;
        attribute ft4RepeatToleranceHz : Real = 0.5;
    }

    requirement <'CL-007-04'> 'Memory of decoding' {
        subject operatingModes : OperatingModeFunctions;
        doc /* The decoder MUST decode every ProcessingRequest within the memory of
             DecodeBudgets. */
        @DesignGoal;
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def DecodeBudgets {
        doc /* The memory of decoding, for one station that decodes
             DecodeQuality::ft8Recording or ft4Recording, a whole period. */
        attribute workerMemoryMaxMiB : Integer = 64 {
            doc /* A process that does nothing but decode these requests, one after the
                 other, commits at most this much private memory at its peak. */ }
        attribute processDeltaMaxMiB : Integer = 96 {
            doc /* The station process grows by at most this much over idle while it
                 decodes. */ }
    }

    requirement <'CL-057-02'> 'The same ProcessingResults on any PC' {
        subject operatingModes : OperatingModeFunctions;
        doc /* The decoder MUST give for the same ProcessingRequests the same ProcessingResults
             in the same order on any PC, whatever the number of its logical processors
             (OperatingModeFunctions::pcLogicalProcessors), as WSJT-X's standard decoder gives
             them on one thread. */
        @DesignGoal;
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-057-002'> 'ProcessingResults on one and on several processors' {
        subject operatingModes : OperatingModeFunctions;
        @CaseLevel { level = 1; }
        enum def Processors {
            enum several;
            enum one { doc /* Needs the decoder to see one logical processor. */ }
        }
        in processors : Processors default Processors::several {
            ref varies :> operatingModes.pcLogicalProcessors; }
        objective { verify 'CL-057-02'; }
    }

    requirement <'CL-007-10'> 'Expected messages tried' {
        subject operatingModes : OperatingModeFunctions;
        doc /* The decoder MUST try the a-priori decoding of WSJT-X in every DecoderRun in
             which WSJT-X's decoder tries it (in FT8 the final DecoderRun; in FT4 every
             DecoderRun whose knowledge's decodeDepth is not fast), by the request's
             knowledge, and give each message decoded so with its a-priori type
             (APrioriKnowledge, ProcessingResult::aPriori, APrioriCorpus).
             In FT8 it tries it as WSJT-X's decoder does with lft8apon as the knowledge's
             ft8APEnabled: while it is false, only for a request whose activity is hound, and
             no a8.
             The types, the bits they fix, which types each step and activity tries and which
             of them cqOnly leaves, and where in frequency they are tried against rxOffsetHz
             and txOffsetHz, are WSJT-X's.
             A message of an a-priori type whose quality is below WSJT-X's mark is given with
             lowConfidence. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, Protocol.md 3.5.7, 3.5.10, 3.5.11, "
                + "3.6.5";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def APrioriCorpus {
        doc /* What a-priori decoding is compared with: what jt9 prints for the same audio,
             one run per file, the file of an earlier period of the same parity that the
             decoder decodes before it first in the same jt9 run, with -8 or
             -5, -d 3, -c, -x and -g from the knowledge's callsigns and otherGrid (each b where
             the knowledge has none), -Q the step's number, -X the activity's ncontest and -f
             the knowledge's rxOffsetHz, in its stream mode with ft8_ap_on false where the
             knowledge's ft8APEnabled is false: the decoder gives a ProcessingResult for each
             message jt9 prints, with its text, with aPriori N where jt9 marks aN and with
             lowConfidence where jt9 shows ?, and no other.
             jt9 has no nftx for a file and no CQ-only setting, so the messages that the rules
             of CL-007-10 exclude there are taken out of the reference, and the decoder gives
             none of them: for a signal away from rxOffsetHz and txOffsetHz, those of the
             types 3 to 6 and of a8; for a signal at txOffsetHz, decoded with -f txOffsetHz,
             those of a8; with cqOnly those of the types 2 to 6, where the decoder may give
             instead an a8 message of the same text.
             After a DecoderRestart that meets the final DecoderRun of the earlier period, the
             reference is that of no earlier period: the decoder gives no a7 message. An FT4
             request between the two periods, and a Cancel that meets the DecoderRun of the
             earlier period after its message, leave the reference that of the earlier period
             decoded. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline, Protocol.md 1.5.1, 2.10, 3.1.4, 3.2.1, "
                + "3.5.7, 3.5.10, 3.5.11, 3.6.5, 3.7";
        }
    }

    verification <'TC-004-006'> 'A-priori decoding tried' {
        subject operatingModes : OperatingModeFunctions;
        @CaseLevel { level = 1; }
        in operatingMode : OperatingMode :> operatingModes.rxControl.request.operatingMode
            default OperatingMode::ft8 {
            doc /* ft8: each period decoded whole; its final DecoderRun tries a-priori
                 decoding. */ }
        enum def StepClass {
            enum calling;
            enum replyingOrSignalReport {
                doc /* Needs the callsigns bothWithGrid and the signal at rxOffsetHz. */ }
            enum rogerSignalReportOrRogers {
                doc /* Needs the callsigns bothWithGrid and the signal at rxOffsetHz. */ }
            enum signoff {
                doc /* Needs the callsigns bothWithGrid and the signal at rxOffsetHz. */ }
        }
        in step : StepClass default StepClass::calling {
            ref varies :> operatingModes.rxControl.request.knowledge.step; }
        enum def Callsigns {
            enum noOtherCallsign;
            enum bothWithGrid { doc /* Needs the signal at rxOffsetHz. */ }
            enum bothWithoutGrid {
                doc /* Needs the step replyingOrSignalReport and the signal at rxOffsetHz. */ }
            enum ownCompoundCallsign;
            enum noCallsigns;
        }
        in callsigns : Callsigns default Callsigns::noOtherCallsign {
            ref onOwnCallsign
                :> operatingModes.rxControl.request.knowledge.callsigns.ownCallsign;
            ref onOtherCallsign
                :> operatingModes.rxControl.request.knowledge.callsigns.otherCallsign;
            ref onOtherGrid :> operatingModes.rxControl.request.knowledge.otherGrid;
        }
        in cqOnly : Boolean :> operatingModes.rxControl.request.knowledge.cqOnly default false;
        enum def APSetting {
            enum on;
            enum off { doc /* Needs ft8: no a-priori decoding is tried. */ }
            enum offHound {
                doc /* Needs ft8 and the activity hound: the final DecoderRun tries the
                     a-priori decoding of a Hound still, and no a8. */ }
        }
        in ft8APEnabled : APSetting default APSetting::on {
            ref varies :> operatingModes.rxControl.request.knowledge.ft8APEnabled; }
        enum def ApActivity {
            enum none;
            enum naVHFOrDigi { doc /* naVHF, wwDigi or arrlDigi: one ncontest. */ }
            enum euVHF;
            enum fieldDay;
            enum rtty;
            enum hound;
        }
        in activity : ApActivity default ApActivity::none {
            ref varies :> operatingModes.rxControl.request.knowledge.activity; }
        enum def SignalAt {
            enum away;
            enum atRx {
                doc /* Needs the callsigns bothWithGrid and the step replyingOrSignalReport. */ }
            enum atTx {
                doc /* Needs the callsigns bothWithGrid and the step replyingOrSignalReport. */ }
        }
        in signalAt : SignalAt default SignalAt::away {
            ref onRxOffsetHz :> operatingModes.rxControl.request.knowledge.rxOffsetHz;
            ref onTxOffsetHz :> operatingModes.rxControl.request.knowledge.txOffsetHz;
        }
        enum def Earlier {
            enum sameParityDecoded;
            enum none;
            enum restartedAfter {
                doc /* Needs a DecoderRestart that meets the final DecoderRun of the earlier
                     period. */ }
            enum ft4Between {
                doc /* Needs ft8: an FT4 request comes between the earlier period and this
                     one; the a7 tables stay. */ }
            enum earlierCancelled {
                doc /* Needs ft8: a Cancel meets the DecoderRun of the earlier period that
                     gives its message, after it; the message stays in the a7
                     table. */ }
        }
        in earlier : Earlier default Earlier::sameParityDecoded {
            ref varies :> operatingModes.rxControl.request;
            ref onRestart :> operatingModes.rxControl.restart;
            ref onCancel :> operatingModes.rxControl.cancel;
        }
        objective { verify 'CL-007-10'; }
    }

    verification <'TC-004-001'> 'Decoding FT8 and FT4' {
        subject operatingModes : OperatingModeFunctions;
        @CaseLevel { level = 1; }
        in operatingMode : OperatingMode :> operatingModes.rxControl.request.operatingMode
            default OperatingMode::ft8;
        enum def ActivityClass {
            enum none;
            enum qsoExchange {
                doc /* naVHF, wwDigi, arrlDigi, euVHF, fieldDay or rtty, which the rules
                     treat alike. */ }
            enum hound;
            enum houndFT4 {
                doc /* Needs ft4: the whole AudioRange is searched (CL-007-03). */ }
        }
        in activity : ActivityClass default ActivityClass::none {
            ref varies :> operatingModes.rxControl.request.knowledge.activity; }
        enum def Before {
            enum sameOperatingMode;
            enum otherOperatingMode {
                doc /* Needs a first FT8 DecoderRun, then an FT4 request with the same period
                     start, then the second and final FT8 DecoderRuns. */ }
        }
        in before : Before default Before::sameOperatingMode {
            ref varies :> operatingModes.rxControl.request;
        }
        enum def During {
            enum none; enum decoderRunLimit; enum cancel; enum cancelThenRequest;
            enum restart { doc /* Needs the next DecoderRun of the same period after it. */ }
            enum cancelThenRestart {
                doc /* The DecoderRestart before the stop point the Cancel waits for; needs the
                     next DecoderRun of the same period after it. */ }
        }
        in during : During default During::none {
            ref onLimit :> operatingModes.rxControl.limit;
            ref onCancel :> operatingModes.rxControl.cancel;
            ref onRequest :> operatingModes.rxControl.request;
            ref onRestart :> operatingModes.rxControl.restart;
        }
        enum def Moment {
            enum afterAProcessingResult;
            enum beforeFirstProcessingResult { doc /* Needs a DecoderRunLimit. */ }
            enum afterEnd {
                doc /* Needs a DecoderRunLimit, a Cancel and a DecoderRestart after the
                     DecodeEnd, and the next DecoderRun of the same period after them: none of
                     the three changes anything. */ }
        }
        in moment : Moment default Moment::afterAProcessingResult {
            ref onLimit :> operatingModes.rxControl.limit;
            ref onCancel :> operatingModes.rxControl.cancel;
            ref onRequest :> operatingModes.rxControl.request;
            ref onRestart :> operatingModes.rxControl.restart;
        }
        enum def MetDecoderRun {
            enum wholePeriod {
                doc /* The DecoderRuns of one period in turn; what during gives meets the
                     first. */ }
            enum ft8Second {
                doc /* Needs a DecoderRunLimit; in the second DecoderRun, which gives no
                     ProcessingResult, the moment afterAProcessingResult is after its first
                     subtraction. */ }
            enum ft8SecondCancelled {
                doc /* Needs a Cancel, after the first subtraction of the second DecoderRun. */ }
            enum finalOrFT4 {
                doc /* The final DecoderRun, or the FT4 DecoderRun, which the rules treat alike:
                     needs a DecoderRunLimit, which changes nothing, and after it a Cancel. */ }
        }
        in decoderRun : MetDecoderRun default MetDecoderRun::wholePeriod {
            ref onOperatingMode :> operatingModes.rxControl.request.operatingMode;
            ref onDecoderRun :> operatingModes.rxControl.request.decoderRun;
        }
        enum def SamplesGiven {
            enum upToStep;
            enum wholePeriod {
                doc /* Needs ft8: the first DecoderRun is given every sample of the period, and
                     decodes them all. */ }
        }
        in samplesGiven : SamplesGiven default SamplesGiven::upToStep {
            ref varies :> operatingModes.rxControl.request.samples; }
        in decodeDepth : DecodeDepth :> operatingModes.rxControl.request.knowledge.decodeDepth
            default DecodeDepth::deep;
        objective { verify 'CL-007-03'; }
    }

    verification <'TC-004-007'> 'Decode quality on whole periods' {
        subject operatingModes : OperatingModeFunctions;
        @CaseLevel { level = 1; }
        in operatingMode : OperatingMode :> operatingModes.rxControl.request.operatingMode
            default OperatingMode::ft8;
        in ft8APEnabled : Boolean :> operatingModes.rxControl.request.knowledge.ft8APEnabled
            default false { doc /* true: compared with jt9's file mode. */ }
        objective { verify 'CL-007-06'; }
    }

    verification <'TC-004-003'> 'No false ProcessingResult, the memory, the same ones again' {
        subject operatingModes : OperatingModeFunctions;
        @CaseLevel { level = 1; }
        in operatingMode : OperatingMode :> operatingModes.rxControl.request.operatingMode
            default OperatingMode::ft8;
        objective { verify 'CL-007-04'; verify 'CL-007-07'; verify 'CL-007-08'; }
    }
}
