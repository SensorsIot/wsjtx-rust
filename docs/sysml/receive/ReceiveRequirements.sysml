package WsjtRustReceiveRequirements {
    doc /* The rules of receive and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-006-02'> 'Receive readiness' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST report receiveReady true while its slice supplies audio (audioReady)
             and false otherwise. No separate switch controls readiness. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-11'> 'Live receive' {
        subject receive : WsjtRustReceive::Receive;
        doc /* While the OwnStation is active, Receive MUST decode its SliceAudio as far as it
             keeps up, deliver the messages and period results to the band picture, supply the
             waterfall and give timing evidence to the shack time. */
        require 'CL-007-01' { in :>> receive = receive; }
        require 'CL-061-04' { in :>> receive = receive; }
        require 'CL-007-13' { in :>> receive = receive; }
        require 'CL-006-03' { in :>> receive = receive; }
        require 'CL-006-02' { in :>> receive = receive; }
        require 'CL-007-17' { in :>> receive = receive; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-01'> 'Periods decoded' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST group samples by OperatingMode on the shack time, using the slice
             timestamps and the clock correction at block arrival. A known gap keeps the source
             and the places of missing samples, which count as silence.
             A new audio start, a mode change with a source, or a setback starts a NewSource
             before its messages. A setback means that the sample time precedes the latest
             period start by more than one period in the current mode. Losing readiness ends
             the source.
             Receive writes accepted messages in order with messageNumber starting at zero for
             each source and increasing without gaps. periodStartMs identifies the run's period
             and dt measures the signal start against that period's nominal start.
             The end of a source withdraws outstanding work and discards its later results.
             Within a source, a different activity or a different known dial from the period
             dial captured for the run ('CL-039-28') invalidates the run from the first message
             or end showing that difference. An absent dial on either side does not establish a
             difference, and messages already delivered stand.
             When decoding ends, PeriodDecoded follows the written messages and spans them from
             firstNumber inclusive to nextNumber exclusive, with equal numbers for an empty
             span. No end is given for a period with no run due, for unfinished work abandoned
             with its source or after a newer end of that source.
             complete requires the last run to have been made and ended without withdrawal,
             with no known gap or invalidated run in that period. A gap learned later does not
             revise an end. 'CL-061-04' and 'CL-007-14' define the transmission and lateness
             flags. */
        require 'CL-007-05' { in :>> receive = receive; }
        require 'CL-010-26' { in :>> receive = receive; }
        require 'CL-006-02' { in :>> receive = receive; }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.1.4, 3.2.1, "
            + "3.2.2, 3.2.4"; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp "
                + "(handleDecoderOutputEvent, decodeOperatingContextMatchesCurrent, "
                + "displayDialFrequency) and DecodeOperatingContext.hpp (hasSameDecodeIdentity)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-05'> 'DecoderRun schedule' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST schedule the WSJT-X DecoderRuns for the selected mode, one at a
             time, and signal decoderRunInWork until the run ends. A run whose place has passed
             at the first sample or that falls due while the decoder is busy is skipped. A
             fresh audio start skips a period already run at that time while its start is
             remembered, unless the shack time was set back.
             Early FT8 work can be cut short for the next run. A stalled decoder is restarted
             even after withdrawal, so later periods can be received. No run has a guaranteed
             completion time. */
        require 'CL-007-03' { in :>> receive = receive; }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.2.2, 3.2.3, "
            + "3.2.4, 3.5.13"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-061-04'> 'Transmit periods not decoded' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST treat a period as a transmit period if it contains the reported
             transmission start or Receive takes an audio block while onAir during that period,
             including Tune. Block receipt uses the current shack time, independent of sample
             timestamps. Old marks expire from the bounded history and a setback clears them.
             Audio continues but no further DecoderRun starts for a marked period. A run
             already in progress may still deliver messages and earlier messages stay written.
             A PeriodDecoded for a marked period has transmitPeriod true and an empty span.
             A row is marked if its middle sample falls in a marked period or the OwnStation is
             on the air when the row finishes. Earlier output is unchanged. The receive level is
             absent on air and remains absent through the rest of the marked period. */
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.2.2"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-14'> 'Warning when decoding falls behind' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST set decodedLate on a received PeriodDecoded if a busy decoder
             prevented the last run, a stall cut decoding short, or completion came after the
             next period's latestStartPct window on the shack time. A transmit period has
             decodedLate false and leaves the warning alone, as does a missing period end
             ('CL-057-03'). */
        require 'CL-007-01' { in :>> receive = receive; }
        require 'CL-007-05' { in :>> receive = receive; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-006-09'> 'Receive level' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST give the waterfall the measured slice level as receiveLevelDb from 0
             to 90 dB, with silence at zero. levelMark is low or high for a level outside the
             normal range and absent otherwise.
             The level and mark are absent without ready audio and during the exclusion of
             'CL-061-04'. A new audio start, change of mode or resumption of measurement leaves
             them absent until the first new value. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-006-03'> 'Spectrum rows' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST supply whole SpectrumRow and DetailedSpectrumRow items to the
             waterfall at the rates and frequency span of those items. Levels from 0 to 120
             represent -120 to 0 dBFS before Flatten. The detailed row identifies the period of
             its middle sample.
             firstSample counts from zero since the shack started and includes known gaps. Rows
             start on multiples of their length and do not cross a gap, new audio start, mode
             change or clock setback. Flatten affects the displayed rows alone, and a reader
             may skip rows. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/flat4.f90 called from "
                + "widgets/plotter.cpp while Flatten is on, and lib/pctile.f90 (Protocol.md 3.3)";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Nuttall window, in lib/symspec.f90 "
                + "for the waterfall while LowSidelobes of Configuration.cpp is on, as by default, "
                + "and in lib/ft8/get_spectrum_baseline.f90 for the decoder's baseline";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-065-01'> 'The FreeSlots' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST give the QSO and the waterfall one FreeSlotStatus (freeSlotStatus) and
             Auto one for the received periods of each PeriodParity: freeSlotStatusEven is that of
             the even periods received, freeSlotStatusOdd that of the odd ones, and the other
             parity never supplies evidence for either. Each FreeSlotStatus is absent without
             ready audio or before the first build. A new source starts with no free offset.
             The receive parity of freeSlotStatus is opposite ownParity with an active QSO,
             otherwise it is the current parity. Only when that parity lacks evidence may the
             other alone supply it.
             Evidence comes from recent received periods with unflattened rows, starting no
             earlier than the source and the latest dial change ('CL-039-28'). No period counts
             before a dial is known. Transmit periods and marked rows are excluded.
             Whenever Auto reads the FreeSlotStatus of a parity, it includes every such period
             whose decoding has ended, and the place of every OtherStation decoded until then in such
             a received period of that parity whose decoding has not ended counts as decoded too,
             whether that period is still in progress or has ended.
             In every FreeSlotStatus a period still in progress gives no level before its decoding
             has ended, while one that has ended gives its levels also while it is still being
             decoded.
             Each grid offset in the range of the OperatingMode gives as levelDb the highest
             measured level above the local floor and as decoded whether its signal overlaps an
             OtherStation decoded in these periods ('CL-007-13'). Missing level means no evidence and
             no free offset. An offset with evidence is free when its signal overlaps no such
             OtherStation, whatever its level.
             The step is that of FreeSlotLimits, the range (lowestSlotOffsetHz to
             highestSlotOffsetHz) and signalWidthHz are those of the OperatingMode. FreeSlot
             intervals run from loHz inclusive to hiHz exclusive in ascending order, joining
             overlapping signals but keeping touching signals separate. */
        require 'CL-007-01' { in :>> receive = receive; }
        require 'CL-006-03' { in :>> receive = receive; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/ft8/baseline.f90, Protocol.md 3.3; "
                + "its spectrum averaged in power in lib/ft8/get_spectrum_baseline.f90 and "
                + "lib/ft4/getcandidates4.f90";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-26'> 'The a-priori knowledge given' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST use the settings, the OwnStation's values and the QSO context at the start of
             each DecoderRun. These include the shack callsign, APrioriContext, Rx and Tx offsets,
             Enable AP, decode depth and activity in force. The QSO supplies step zero without
             a QSO and can retain step five after logging.
             Without recent transmit permission or time on air, the decoder limits its ordinary
             expected messages to CQ ('CL-007-10'). */
        require 'CL-006-10' { in :>> receive = receive; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp, "
                + "m_dateTimeLastTX "
                + "while m_transmitting, m_auto or m_tune, and lapcqonly";
        }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.2.1, 3.5.7"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-006-10'> 'The Rx offset kept and changed' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST start with the OwnStation's saved Rx offset ('CL-045-01'), clamped to
             RxOffsetRange, or 1500 Hz without a saved value. It accepts SetRxOffset from the
             QSO or waterfall even without ready audio, except that Auto excludes the
             waterfall. An ongoing run keeps its original offset.
             The requested frequency rounds to whole Hz, halves away from zero. Both bounds are
             accepted. A refused or out-of-range request leaves both readers with the previous
             value and no separate refusal. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow_settings.cpp gives "
                + "the stored RxFreq to RxFreqSpinBox, whose range limits it";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-03'> 'Decoded messages of a DecoderRun' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST deliver the messages of the standard WSJT-X decoder in its order for
             the same audio and knowledge. A candidate must pass parity, CRC, decoder checks
             and unpacking. On a crowded band the decoder can reach its message limit.
             Ordinary duplicate texts are suppressed within the FT8 period or the FT4 run. The
             FT8 a7 and a8 passes bypass this comparison. Fast FT8 gives messages in the final
             run alone.
             With SuperFox off, Hound searches FT8 up to 1000 Hz in either parity. 'CL-007-16'
             describes the planned exception.
             An early deadline lets the current work finish at a halt point. Withdrawal takes
             precedence there, but a run already past its last halt point can finish normally.
             Restart cuts off delivery from the old worker immediately and clears period and
             FT8 prediction history while preserving the OwnStation's callsign table. */
        require 'CL-007-09' { in :>> receive = receive; }
        require 'CL-007-10' { in :>> receive = receive; }
        require 'CL-024-01' { in :>> receive = receive; }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.1 to 3.6"; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/ft8_engine_kernel.f90 (the FT8 "
                + "decoder, unless ncontest is 7, b_superfox and b_even_seq are set) and "
                + "widgets/mainwindow.cpp (nfb 1000 for a Hound only while SuperFox is off)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-004-001'> 'Decoding FT8 and FT4' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-007-03'; }
    }

    requirement <'CL-007-10'> 'Expected messages tried' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST identify a message decoded with a-priori knowledge by aPriori and
             mark it lowConfidence when WSJT-X would show a question mark. A decode without
             that help has no aPriori value.
             The types identify CQ (1), the shack as addressee (2), both calls (3), their RRR,
             73 or RR73 (4 to 6), the earlier FT8 period of the same parity (7) or the expected
             OtherStation at the Rx offset (8).
             FT8 uses AP in the final run when enabled or under Hound. Hound omits a7 and a8,
             as does FT8 with AP off. The setting does not control FT4, which skips AP at fast
             depth or with Hound.
             Under the CQ restriction of 'CL-010-26' type 1 is the only ordinary step choice
             and leaves eligible a7 and a8 attempts available. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline, Protocol.md 1.5.1, 2.10, 3.1.4, 3.2.1, "
                + "3.5.7, 3.5.10, 3.5.11, 3.6.5, 3.7";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/ft8/ft8b.f90 "
                + "(lapon.or.ncontest.eq.7), lib/ft8_decode.f90 (a7 and a8 only for an ncontest "
                + "other than 6 and 7) and lib/ft8/sync8.f90 (the search range enters the noise "
                + "baseline and the threshold of the candidates)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-16'> 'SuperFox transmissions decoded for a Hound' {
        subject receive : WsjtRustReceive::Receive;
        doc /* For a Hound using SuperFox in an even FT8 period, Receive MUST use WSJT-X's
             SuperFox decoding in place of ordinary FT8. Only the final run gives messages,
             within superFoxTolerance of the captured Rx offset and only after the SuperFox
             check passes. Other periods, activities and FT4 follow 'CL-007-03'.
             The CQ, replies to Hounds and free text follow WSJT-X unpacker order and share the
             signal's frequency, SNR and dt. CQ and replies have standard fields, free text has
             none and none carries a 77-bit payload. The final message has no fields and gives
             '$VERIFY$' followed by the Fox callsign and six digits ('CL-024-07').
             The table of 'CL-024-01' resolves hashes. SuperFox messages and preparation do not
             teach it callsigns, but accepted FT8 messages removed from the audio can. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/ft8_engine_kernel.f90 (the SuperFox "
                + "decoder of a Hound in an even period at nzhsym 50), lib/superfox/sfrx_sub.f90 "
                + "and lib/superfox/sfox_unpack.f90; the setting SuperFox of Configuration.cpp, "
                + "on by default";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/superfox (sfox_gen_gfsk.f90, "
                + "sfrx_sub.f90, sfox_unpack.f90) and lib/streaming_control.f90";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-007-09'> 'Text and fields of a decoded message' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST give the WSJT-X text of an accepted 77-bit payload, at most 37
             characters, with its message family and PayloadFields. WSPR has no fields. A
             rejected payload gives no message.
             The decoder resolves hashes as in 'CL-024-01', including the hash carried but
             omitted from the text of a nonstandard CQ.
             A standard or portable exchange reading RR73 denotes the closing word, even in the
             grid field, with R or after CQ. It is never a grid locator. */
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 1.1, 1.5, "
            + "1.6.3, 1.6.5, 1.7, 1.10, 3.7"; }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline: the grid patterns of "
            + "Decoder/decodedtext.cpp, which exclude RR73, and the word RR73 read from the text "
            + "in DecodedMessageReaction.cpp"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-024-01'> 'The table of hashed callsigns' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST keep one HashedCallsignTable per OwnStation for the shack run, across
             bands, modes and decoder restarts, and share it with Transmit. The last callsign
             learned for a hash wins, the shack's own callsign uses only 22 bits and the
             bounded 22-bit table can evict old entries.
             The table learns from decoder preparation even with AP off and from successful
             unpacking even if later checks or the receiving context suppress delivery. It also
             learns from PackedText even if Transmit never sends it. Refused texts, runs below
             the audio threshold and skipped work teach nothing.
             A received hash uses the table before learning from that message and the WSJT-X
             rules for the two known calls. A resolved callsign appears in angle brackets, an
             unresolved one as '<...>' with no callsign field text. Learning later leaves
             earlier messages unchanged. */
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 1.6, 1.5.1, "
            + "1.5.2, 1.5.4, 1.5.7"; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/ft8/ft8apset.f90, called by "
                + "lib/ft8_decode.f90, and lib/ft4_decode.f90 (the callsigns saved for the "
                + "a-priori decoding); ft8_a7d of lib/ft8/ft8_a7.f90 and ft8_a8d of "
                + "lib/ft8/ft8_a8d.f90, which call genft8_for_state (those saved by a7 and a8); "
                + "lib/ft8/ft8b.f90, where unpack77_for_state saves before the tests after it";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-06'> 'Decode quality' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST meet the WSJT-X reference targets for the recorded FT8 and FT4
             periods with AP on and off, matching the message text, frequency and SNR.
             Sensitivity, separation of overlapping signals and accuracy of frequency, DT and
             SNR are judged on known signals. Detection rates apply to the test audio alone. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-07'> 'No false decoded messages' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST give no extra messages on the reference audio beyond its transmitted
             signals and any false decodes also given by WSJT-X for that audio. This includes
             silence, noise, a signal of the other mode and valid parity with an invalid CRC.
             A false decode can appear without a warning because lowConfidence marks doubtful
             AP results only ('CL-007-10'). */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-08'> 'The same decoded messages for the same DecoderRuns' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST reproduce the decoded messages and their order from the same initial
             state, audio and DecoderRuns. The 77 bits and SNR must agree and the reported DT
             and frequency must agree within the replay tolerances. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-057-02'> 'The same decoded messages on any PC' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST meet 'CL-007-08' across PCs regardless of the number of logical
             processors. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-003-15'> 'Strong messages decoded as they were transmitted' {
        subject receive : WsjtRustReceive::Receive;
        doc /* For strong signals in complete periods, Receive SHOULD deliver the transmitted
             text to the band picture with the correct period and DT within the mode's
             tolerance ('CL-007-06'). True DT is measured from the nominal start on the shack
             time. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-13'> 'OtherStations taken for the shack time' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST give the shack time evidence of a decoded OtherStation when it writes
             a message, except when the sender field identifies the shack. An unresolved sender
             or a message without a sender still supplies evidence of decoding.
             Only a named sender in a standard, portable, Field Day or RTTY Roundup message or
             the full call in a nonstandard CQ can contribute an individual clock observation.
             A token or hash gives no such name. The observation uses SNR and DT relative to
             the PC clock, removing the correction applied at the period's first sample.
             A finished receive period contributes an end even if a later period was reported
             first. Unfinished and transmit periods contribute no end. */
        require 'CL-007-01' { in :>> receive = receive; }
        require 'CL-043-02' { in :>> receive = receive; }
        require 'CL-043-04' { in :>> receive = receive; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-043-02'> 'Estimate from the OtherStations heard' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST ask the shack time for a correction at a receive period end when that
             period heard a named OtherStation and enough distinct ones agree that the clock is
             off in the same direction. Each callsign has one vote from recent usable
             observations. A new source or an undecoded period with rhythm outside the decoder
             window clears previous observations.
             The request is the negative median of the OtherStations' timing votes on the PC clock,
             expressed as an absolute correction. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-043-04'> 'The timing of the band told and coarsely corrected' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST give the shack time stationDecoded with each decoded OtherStation and at
             the end of a receive period that decoded one. Without a decode it looks for the
             rhythm of the selected mode in the period audio. A consistent series of undecoded
             periods of that length, each outside the decoder window, gives rhythmOff.
             Other receive ends and loss of the source give noEvidence. A transmit period gives
             no end signal. A change of source, band or clock correction alone does not break a
             series.
             Receive gives the evidence before requesting a correction. A consistent rhythm
             near or outside the decoder window can prompt a coarse request even without
             rhythmOff. The request aligns the period starts and requires a fresh series after
             the previous request. */
        require 'CL-043-02' { in :>> receive = receive; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-17'> 'Decoded messages marked for Rx Frequency' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST mark messages for Rx Frequency at delivery (forRxFrequency,
             'CL-008-03'). For messages of at least two words it marks those near the current
             Rx offset except under Hound, and those addressed to the full shack callsign
             anywhere in the passband. An initial 'TU;' is skipped when identifying the
             addressee.
             It also marks text containing the base of the shack callsign ('CL-039-28'), a
             space and the current QSO peer's callsign when both are known. Hash brackets are
             ignored. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: DecodeOutputPlan.cpp, decideRouting";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-020'> 'Reception of the WSJT-X reference recordings' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-007-06'; }
    }

    verification <'TC-007-021'> 'Doubtful calls on the band' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-007-10'; }
    }

    verification <'TC-007-022'> 'The same recording played twice' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-007-08'; }
    }

    verification <'TC-007-023'> 'No caller without a valid signal' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-007-07'; }
    }

    verification <'TC-007-024'> 'A retune during decoding' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-007-01'; }
    }

    verification <'TC-061-010'> 'Reception through a transmit period' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-061-04'; verify 'CL-006-09'; }
    }

    verification <'TC-006-008'> 'Rx offset requests during Auto' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-006-10'; }
    }

    verification <'TC-007-025'> 'RR73 in a grid field' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-007-09'; }
    }

    verification <'TC-065-005'>
    'Occupied signals, a change of dial and the FreeSlots of each parity for Auto'
    {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-065-01'; }
    }

    verification <'TC-043-007'> 'Clock evidence from independent OtherStations' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-043-02'; verify 'CL-007-13'; }
    }

    verification <'TC-003-010'> 'Strong signals in their own period' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-003-15'; }
    }

    verification <'TC-007-026'> 'Sensitivity and separation of overlapping calls' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-007-06'; }
    }

    verification <'TC-007-027'> 'Timing and frequency of clean signals' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-007-06'; }
    }

    verification <'TC-007-028'> 'Quiet periods at different noise levels' {
        subject receive : WsjtRustReceive::Receive;
        objective { verify 'CL-007-07'; }
    }
}
