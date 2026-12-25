package WsjtRustReceiveRequirements {
    doc /* The rules of receive and their test cases. */
    private import ScalarValues::Boolean;
    private import WstxMarks::*;
    private import WsjtRustSettings::OperatingMode;
    private import WsjtRustSettings::DecodeDepth;
    private import WsjtRustQSO::PeriodParity;
    private import WsjtRustBandPicture::MessageFamily;

    requirement <'CL-006-02'> 'Receive readiness' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST tell, while the station is active, whether it is ready and, while it is
             not, why.
             It is ready while its slice twin gives audio (audioReady), and not ready otherwise,
             with the reason noSliceAudio. Its life is decoding while it is ready and a decoder
             run of CL-007-05 is in work (decoderRunInWork), waiting while it is ready and none
             is, and notReady otherwise. When the audio comes back while a decoder run it withdrew
             has not ended, it is decoding until that run ends. No part switches it on or off.
             It gives receiveReady to the band picture and the waterfall, and the reason
             (notReadyReason) to the waterfall. */
        require 'CL-007-05' { in :>> receive = receive; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-018-003'> 'Receive ready or not with its reason' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def AudioLoss { enum noLoss; enum lossWhileWaiting; enum lossWhileDecoding; }
        in audioLoss : AudioLoss default AudioLoss::noLoss {
            ref :> receive.sliceAudioPort.audioReady; }
        objective { verify 'CL-006-02'; }
    }

    requirement <'CL-003-11'> 'Live receive' {
        subject receive : WsjtRustReceive::Receive;
        doc /* While the station is active, receive MUST decode the messages the stations on its
             band transmit in the periods the station does not transmit in, as far as it keeps up,
             write each it does not drop (CL-007-01) into the band picture, give the waterfall the
             spectrum rows, keep the shack time in step with the stations it hears, and tell
             whether it is ready.
             The messageNumber of each decoded message written lies from the firstNumber up to the
             nextNumber of the PeriodDecoded of its period whenever that is given with
             transmitPeriod false. */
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
        doc /* Receive MUST, while it is ready, cut its slice audio into the periods of its
             OperatingMode on the shack time, decode each period in the decoder runs of CL-007-05,
             write each decoded message it does not drop into the band picture when it comes
             (CL-007-05), and give the band picture a PeriodDecoded when the decoding of a period
             is done.
             The shack time of a sample is the PC clock time the slice audio gives it plus the
             clock correction receive read from the shack time when it took the sample's block.
             A period begins with the first sample whose shack time lies in a later period of the
             OperatingMode than the period in work, and ends where the next begins.
             The shack time is set back when a sample's shack time lies more than one period length
             of the OperatingMode then in force before the start of the latest period in work, also
             at a new start. A smaller move back leaves the period in work as it is.
             The place of a sample is its distance from the period start in samples: the first
             sample of a period, whatever began it, is at its shack time less the period start, in
             samples rounded down; each later sample is at the place of that first sample plus the
             samples counted between them, so that the samples of a gap of known length keep their
             places.
             The audio of a decoder run is the period's samples from place 0 up to, and not
             including, the decoder run's place, each at its place; a place without a sample is 0.
             With the same times of the slice audio and the same clock correction, the periods and
             the decoder runs are the same however the slice audio is cut into blocks. What one
             block brings is done in the order of its samples, as if the block were cut before
             each sample that begins a period or reaches a place: a period ends with the first
             sample of the next, a decoder run comes due with the sample that reaches its place,
             and the decoder runs whose places one sample reaches come due in the order of their
             places.
             Each decoder run decodes with the OperatingMode, its audio, the period start on the
             shack time, which FT8DecoderRun it is in FT8 and none in FT4, and the a-priori
             knowledge of CL-010-26.
             The first sample of a new start, the first sample receive takes after a change of the
             OperatingMode, and the sample at which the shack time is set back, begin a new period,
             the one their shack time gives, also when it has the start of the period they end.
             With each new start, with each set back of the shack time, and with each change of the
             OperatingMode while it has a source, receive begins a new source (NewSource), one for
             a new start at which the shack time is set back, which ends the one before. The moment
             it halts being ready ends its source, and it has none until the next new start. A gap
             of known length keeps the source.
             Receive numbers the decoded messages it writes: messageNumber is 0 for the first of
             a source and one more for each after it, without a gap.
             The end of a source withdraws the decoder run in work, whatever its period, and ends
             the period in work. After it no period of that source gets a decoder run, and the
             decoding of each that was not done before, also of the one before the period in work,
             is never done.
             Each decoded message, but for a false one WSJT-X's decoder gives too (CL-007-03), is a
             message a station on the band transmitted in its period, heard in the slice audio.
             A decoder run belongs to the source that is current when it is made. Receive drops a
             message of a decoder run that does not belong to the current source, also while
             receive has none, and a message of a decoder run whose context has changed.
             The context of a decoder run has changed, and stays changed for it, once at one of
             its messages or at its end the station's dial frequency
             (sliceAudioPort.actualDialFrequency) is another than the period's dial frequency of
             the moment the decoder run was made, which receive finds for itself by the rule of
             'CL-039-28', or activityInForce or the shack's callsign is another than that of its
             knowledge (CL-010-26). An absent dial frequency, the station's or the period's, is no
             other one. No other change of the station, of its QSO or of the settings changes it.
             Dropping a message does not withdraw its decoder run; what the decoder holds
             (CL-007-03) and the table of hashed callsigns (CL-024-01) keep what they have of it.
             A decoded message's periodStartMs is the period start of its decoder run; its dt is
             its start against the nominal start of that period on the shack time
             (OperatingModeFigures), as the decoder reports it.
             The decoding of a period in which a decoder run comes due is done at the end of its
             decoder run in work when no later decoder run of the period will be made, and, when
             its last decoder run is not made while none of its decoder runs is in work, at the
             moment that decoder run is due, or at the period's end when that decoder run does not
             come due. The decoding of a period in which no decoder run comes due is never done,
             and a period whose decoding is never done has no PeriodDecoded.
             The PeriodDecoded of a period: firstNumber and nextNumber span the decoded messages
             written of its decoder runs, and are both the next number when there is none and when
             the period is a transmit period (CL-061-04); complete is true when its last decoder
             run was made, its end is not withdrawn, its audio has no gap of known length, and the
             context of none of its decoder runs has changed; transmitPeriod is as CL-061-04 says;
             decodedLate as CL-007-14 says. A PeriodDecoded is not given when one of a later
             period of its source was given before it.
             A gap of known length is a gap of the audio of each period one of whose places it
             covers, so one across a period start is a gap of both periods. complete judges the gaps
             known when the decoding of the period is done; a PeriodDecoded already given stays.
             A withdrawn end ends its decoder run as an end that is not withdrawn does; receiving
             goes on. The decoded messages written before a withdrawal or a restart of the decoder
             stay written. */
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
        @DiffersFromSource {
            what = "WSJT-X cuts its periods on the PC clock; receive cuts them on the shack time "
                + "('CL-043-01').";
        }
        @DiffersFromSource {
            what = "WSJT-X puts the first sample it takes in a period at sample 0, appends what "
                + "arrives after it, and begins a new period when the time in the period goes "
                + "back; receive puts each sample at its place by the time of the slice audio, "
                + "counts a missing sample as 0, and begins a period when the shack time reaches a "
                + "later one or is set back by more than a period length, so that the dt of a "
                + "decoded message is taken against the shack time, which is kept in step with "
                + "the stations heard ('CL-043-01').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-012'> 'Periods, DecodedMessage timing and PeriodDecoded' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def AudioStart {
            enum startBeforePeriod; enum startBeforeFirstRun; enum startAfterLastRun;
            enum laterStartAfterFirstRun;
        }
        enum def AudioGap { enum noGap; enum gapInPeriod; enum gapAcrossPeriodStart; }
        enum def TimeMove {
            enum noMove; enum movedForward;
            enum movedBack {
                doc /* The shack time moves back by less than a period: the period in work goes on,
                       and no new source begins. */
            }
            enum pcClockSetBack {
                doc /* The PC clock is set back so far that the shack time is set back, and the
                       slice audio runs on, or begins a new start at that moment: one NewSource
                       comes, not two, the periods after it are decoded, also one with the start of
                       a period decoded before, and each has its PeriodDecoded; its runs:
                       audioStart startBeforePeriod, and audioStart laterStartAfterFirstRun. */
            }
        }
        enum def EarlierRun {
            enum earlierEnded; enum earlierInWorkAtLastRun;
            enum earlierInWorkAtSourceEnd {
                doc /* A decoder run of the period before is in work when the source ends: no
                       decoded message and no PeriodDecoded of that source follows; its runs:
                       audioLostWhileDecoding true, and modeChangeWhileDecoding true. */
            }
        }
        enum def ContextChange {
            enum noContextChange;
            enum dialChangedInRun {
                doc /* The dial frequency changes after a message of the decoder run has come: that
                       message stays written, each later one of the decoder run is dropped, the
                       numbers have no gap, and complete is false. */
            }
            enum dialChangedJustBefore {
                doc /* The dial frequency changed less than ReceptionReportLimits::dialTakenFt8Ms
                       before the decoder run was made: each of its messages is dropped, and
                       complete is false. */
            }
            enum dialChangedLongBefore {
                doc /* The dial frequency changed more than ReceptionReportLimits::dialTakenFt8Ms
                       before the period's first decoder run was made: its messages are written,
                       and complete is true. */
            }
            enum activityChangedInRun { doc /* As dialChangedInRun, with activityInForce. */ }
            enum callsignChangedInRun { doc /* As dialChangedInRun, with the shack's callsign. */ }
        }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        in audioStart : AudioStart default AudioStart::startBeforePeriod {
            ref :> receive.sliceAudioPort.audioBlock; }
        in audioGap : AudioGap default AudioGap::noGap { ref :> receive.sliceAudioPort.audioBlock; }
        in modeChangeWhileDecoding : Boolean default false { ref :> receive.operatingMode; }
        in audioLostWhileDecoding : Boolean default false {
            ref :> receive.sliceAudioPort.audioReady; }
        in timeMove : TimeMove default TimeMove::noMove {
            ref :> receive.receiveShackTimePort.clockCorrection;
            ref :> receive.sliceAudioPort.audioBlock; }
        in earlierRun : EarlierRun default EarlierRun::earlierEnded {
            ref :> receive.decodingPort.periodDecoded; }
        in contextChange : ContextChange default ContextChange::noContextChange {
            ref :> receive.sliceAudioPort.actualDialFrequency; ref :> receive.activityInForce;
            ref :> receive.settingsPort.callsign; }
        assert constraint sourceEndNeedsItsCause {
            earlierRun == EarlierRun::earlierInWorkAtSourceEnd
                implies audioLostWhileDecoding or modeChangeWhileDecoding
                    or timeMove == TimeMove::pcClockSetBack }
        objective { verify 'CL-007-01'; }
    }

    requirement <'CL-007-05'> 'Decoder run schedule' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST make the decoder runs of each period at the places at which WSJT-X runs
             its decoder, make no decoder run while another is in work, and restart its decoder
             when a decoder run shows no progress, so that the operator or Auto can choose from the
             decoded messages of a period whom to call before the next period starts
             (DecoderRunSchedule).
             An FT8 period has three decoder runs (FT8DecoderRun): first at ft8FirstSamples,
             second at ft8SecondSamples and final at ft8FinalSamples; an FT4 period has one, at
             OperatingModeFigures::ft4DecodeSamples. The last decoder run of a period is its final
             one in FT8 and its one in FT4.
             The places count samples from the period start that CL-007-01 finds on the shack
             time; receive reads the shack time only as CL-007-01 says.
             A place of a period is reached only when it lies after the period's first sample:
             with the first block that brings a sample whose place is at least the place less one;
             a decoder run comes due when its place is reached. A decoder run whose place is not
             reached before a later period begins does not come due. No decoder run comes due in a
             period of a new start whose start equals that of a period of an earlier start in
             which a decoder run was made, unless the shack time has been set back (CL-007-01) since
             that earlier period.
             A decoder run is in work from when it is made to its end, also after receive has
             withdrawn it or restarted the decoder. A decoder run that is due while another is in
             work is not made, and is not made later.
             A message comes, and a decoder run ends, when receive takes it from its decoder, in
             the order in which the decoder gave them; only a restart ends a decoder run without
             that (CL-007-03). What its decoder has given, receive takes before it judges a time
             limit, a stall time or a period start on the shack time, and before it takes a block
             of the slice audio.
             While the first decoder run of a period is in work, receive ends it at its time limit
             when the shack time reaches the period start plus ft8FirstLimitMs; while its second
             is in work, at the period start plus ft8SecondLimitMs. The shack time at a moment is
             the PC clock then plus the clock correction receive read last.
             A decoder run shows progress when it is made and when a message of it comes. When the
             decoder run in work has shown no progress for its stall time, also after a
             withdrawal, receive withdraws it and restarts the decoder. The stall time counts the
             time that has passed, which no change of the PC clock or of the shack time moves. It
             is firstStallMs until a decoder run has gone to its end (an end not withdrawn) since
             the shack's start or since the last restart, and then ft8StallMs for an FT8 decoder
             run and ft4StallMs for an FT4 one, also after the OperatingMode has changed. What a
             restart loses, CL-007-03 says.
             No time is promised for a decoder run; the decoder runs of every period are made by
             these rules however long the decoder runs before took. */
        require 'CL-007-03' { in :>> receive = receive; }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.2.2, 3.2.3, "
            + "3.2.4, 3.5.13"; }
        @DiffersFromSource {
            what = "WSJT-X's decoder reads the time limits of its first and second decoder runs "
                + "on the PC clock; receive takes them on the shack time ('CL-043-01').";
        }
        @LeftOpen {
            what = "how soon after its decoder gave it receive takes a message or an end, and "
                + "which goes first where a time limit, a stall time, a period start on the shack "
                + "time and a block of the slice audio fall together; the limits: receive waits "
                + "for nothing before it takes a message or an end, and what its decoder has given "
                + "it takes before each of these four, as 'CL-007-05' says";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-004-004'> 'The decoder runs of a period on the shack time' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def RunEnd { enum endsBeforeLimit; enum endsAfterLimit; enum endsAfterNextPlace; }
        enum def Stall {
            enum noStall;
            enum afterRunEnded {
                doc /* Each OperatingMode has its own stall time; its runs: stationOperatingMode
                       ft8, and stationOperatingMode ft4. */
            }
            enum beforeAnyRunEnded; enum afterWithdrawal;
        }
        enum def PeriodJoin { enum fromPeriodStart; enum afterFirstPlace;
            enum laterStartAfterRunMade; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        in runEnd : RunEnd default RunEnd::endsBeforeLimit {
            ref :> receive.receiveShackTimePort.currentTimeMs;
                ref :> receive.decodingPort.decodedMessage; }
        in stall : Stall default Stall::noStall {
            ref :> receive.decoderRunInWork; ref :> receive.sliceAudioPort.audioReady; }
        in timeMovedForward : Boolean default false {
            ref :> receive.receiveShackTimePort.clockCorrection;
                ref :> receive.sliceAudioPort.audioBlock; }
        in periodJoin : PeriodJoin default PeriodJoin::fromPeriodStart {
            ref :> receive.sliceAudioPort.audioBlock; }
        objective { verify 'CL-007-05'; }
    }

    requirement <'CL-061-04'> 'Transmit periods not decoded' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST decode nothing and measure no receive level in a period the station
             transmitted in, and mark the PeriodDecoded and the spectrum rows of that period as a
             transmit period (transmitPeriod, TransmitPeriods).
             A period is a transmit period when it contains the shack time of a moment at which
             receive takes a block of the slice audio while onAir is true (currentTimeMs, as
             CL-007-05 reads it), whatever the shack times of the block's samples, and when the
             station's lastTransmissionStartMs lies in it. So a block that still holds the end of
             the period before, taken when the station has just gone on the air, marks the new
             period and not the one before, and a Tune across a period start marks both, each by a
             block taken in it.
             Receive remembers the latest keptPeriods of them that began with or after the latest
             set back of the shack time (CL-007-01). Neither a block taken before the one that
             brings that set back, nor a lastTransmissionStartMs receive first reads before that
             block or with it, also when it reads the same value again later, counts for any of
             these; the block that brings the set back marks its period as any other block does.
             Before the first transmission the station is not on the air and has no
             lastTransmissionStartMs.
             A decoder run and a row are judged by onAir and lastTransmissionStartMs as they stand
             before the decoder run is due or the row is finished; what was given before stays as
             it is.
             No decoder run of a transmit period is made. A decoder run in work when its period
             becomes a transmit period goes on, and the later decoder runs of that period are not
             made.
             The PeriodDecoded of a period that is a transmit period when its decoding is done
             (CL-007-01) has transmitPeriod true and spans no decoded message; the decoded messages
             of its decoder runs made before stay written.
             A spectrum row and a detailed spectrum row have transmitPeriod true when their middle
             sample lies in a transmit period, and when they are finished while the station is on
             the air (CL-006-03).
             The slice audio runs on through a transmit period, and no new start begins.
             The receive level is absent while the station is on the air, and for the rest of a
             transmit period; the samples of that time enter no later value. */
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.2.2"; }
        @DiffersFromSource {
            what = "WSJT-X halts its audio input while it transmits, draws no waterfall row and "
                + "shows the level 0, and after the transmission draws rows and shows the level "
                + "again for the rest of the period; receive takes the slice audio through the "
                + "transmit period, marks the rows of the whole period and gives no level until "
                + "the period ends, since it measures nothing in a period the station transmits "
                + "in ('CL-061-04').";
        }
        @DiffersFromSource {
            what = "After a transmission that ends no later than 3.192 s into an FT8 period or "
                + "1.452 s into an FT4 period, WSJT-X makes the decoder runs it then reaches, on "
                + "audio whose sample 0 is the restart; receive makes no decoder run of a "
                + "transmit period, since the station decodes only the periods it does not "
                + "transmit in ('CL-003-11').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-061-005'> 'Receive in a transmit period' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def TxMark { enum notOnAir; enum onAirWholePeriod; enum onAirAfterFirstRun;
            enum lastPeriodOnly;
            enum pcClockSetBackAfter {
                doc /* After a transmit period the PC clock is set back so far that the shack time
                       is set back (CL-007-01), and the slice audio runs on: the period that then
                       has the start of that transmit period is decoded, with transmitPeriod false.
                       */
            }
        }
        in txMark : TxMark default TxMark::notOnAir {
            ref :> receive.onAir; ref :> receive.lastTransmissionStartMs;
            ref :> receive.receiveShackTimePort.currentTimeMs;
            ref :> receive.sliceAudioPort.audioBlock; }
        objective { verify 'CL-061-04'; }
    }

    requirement <'CL-007-14'> 'Warning when decoding falls behind' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST mark, in the PeriodDecoded of each period, whether its decoded messages
             came too late to act on in the next period (decodedLate), which the UI shows
             ('CL-057-03').
             A period is decoded too late when its decoded messages are cut short (its last
             decoder run is not made because another is in work, or a decoder run of it is
             withdrawn for lack of progress, CL-007-05) or when its decoding is done (CL-007-01)
             after the start window of the next period has closed (latestStartPct of that
             period), on the shack time as CL-007-05 reads it at that moment. Every other period
             is decoded in time.
             The PeriodDecoded of a transmit period (CL-061-04) has decodedLate false and ends no
             warning; a period without a PeriodDecoded changes nothing of it. */
        require 'CL-007-01' { in :>> receive = receive; }
        require 'CL-007-05' { in :>> receive = receive; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-017'> 'A period decoded too late' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def LateCause {
            enum inTime; enum lastRunNotMade; enum runWithdrawn; enum doneAfterStartWindow;
            enum afterTransmitPeriod {
                doc /* The period becomes a transmit period while its first decoder run is in work,
                       and that decoder run ends after the start window of the next period has
                       closed: its PeriodDecoded has transmitPeriod true and decodedLate false. */
            }
        }
        in cause : LateCause default LateCause::inTime {
            ref :> receive.decodingPort.periodDecoded; ref :> receive.onAir;
            ref :> receive.receiveShackTimePort.currentTimeMs; }
        objective { verify 'CL-007-14'; }
    }

    requirement <'CL-006-09'> 'Receive level' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST measure the level of its slice audio while it is ready and give it as
             receiveLevelDb (ReceiveLevelScale).
             The level is the mean power of the samples receive took since the previous value, in
             dB above the power of one step, full scale being fullScale steps, rounded to the
             nearest whole dB with halves away from zero, then limited to maxDb; silence gives 0.
             A new value is formed with the first block that arrives once at least levelSeconds
             have passed since the previous value, or since measuring started again, whatever the
             PC clock and the shack time do; the value stays until then.
             Measuring starts again when the slice audio becomes ready, with each new start, with
             each change of the OperatingMode, and with the first block after a transmit period
             (CL-061-04); from then until the first value, and while the slice audio is not ready,
             the value is absent.
             Receive marks each value (levelMark): low while it is below
             LevelMarks::lowBelowDb, high while it is above LevelMarks::highAboveDb, else absent,
             as WSJT-X's signal meter; the mark is absent while the value is. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-006-005'> 'Level of the slice audio' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def Level {
            enum midLevel { doc /* From LevelMarks::lowBelowDb to highAboveDb: no mark. */ }
            enum lowLevel { doc /* Below LevelMarks::lowBelowDb, not silence: marked low. */ }
            enum highLevel {
                doc /* Above LevelMarks::highAboveDb, below full scale: marked high. */
            }
            enum silence { doc /* The value 0, marked low. */ }
            enum atFullScale { doc /* The value maxDb, marked high. */ }
        }
        enum def LevelRestart {
            enum noRestart; enum newAudioStart; enum audioLost; enum transmitPeriodEnded;
            enum operatingModeChanged;
        }
        in audioLevel : Level default Level::midLevel {
            ref :> receive.sliceAudioPort.audioBlock; ref :> receive.levelMark; }
        in levelRestart : LevelRestart default LevelRestart::noRestart {
            ref :> receive.sliceAudioPort.audioBlock; ref :> receive.sliceAudioPort.audioReady;
            ref :> receive.onAir; ref :> receive.operatingMode; }
        objective { verify 'CL-006-09'; }
    }

    requirement <'CL-006-03'> 'Spectrum rows' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST give the waterfall, for each second of its slice audio, a spectrum row,
             and for each fifth of a second a detailed spectrum row.
             A spectrum row has 128 levels over 0 to 3000 Hz for the 12000 samples from its
             firstSample on, a whole multiple of 12000: level g is the highest of the bins of a
             transform of 2048 samples centred at b times 12000 / 2048 Hz, for b from 4g to
             4g + 3. A detailed spectrum row has 1024 levels over 0 to 3000 Hz for the 2400
             samples from its firstSample on, a whole multiple of 2400: level k is the bin centred
             at k times 12000 / 4096 Hz of one transform of the 4096 samples from its firstSample
             on, under the Nuttall window of 4096 points (Protocol.md 3.3); its periodStartMs is
             the start of the period of the OperatingMode in which the shack time (CL-007-01) of
             its middle sample lies. The middle sample of a row is the one half the row's length
             after its firstSample: 1200 samples after it for a detailed spectrum row.
             Each level is in dB above -120 dBFS, rounded to the nearest whole dB with halves away
             from zero, then limited to 0 to 120. Every bin, the one at 0 Hz included, is scaled by
             the same factor, the one with which a sine of full scale centred on a bin above 0 Hz,
             its mirror image below 0 Hz left out, reads 0 dBFS. A row is for display; a reader may
             leave rows out.
             A row is finished when receive has taken the last sample its levels are formed from,
             for a detailed spectrum row the 4096th from its firstSample, and is given then.
             firstSample counts the samples of the slice audio since the shack's start: the first
             sample receive takes after it is 0, and each later one is one more, the samples of a
             gap of known length counted with them. The count runs on through a new start, a change
             of the OperatingMode and a set back of the shack time, and never starts again.
             No row is short and none spans a break in the slice audio (a new start, a gap of
             known length, a change of the OperatingMode, or a set back of the shack time,
             CL-007-01): a row is given only when every sample its levels are formed from has come
             before the next break, and a row whose later samples lie beyond a break, or never
             come, is not given; the next row begins at the first whole multiple of its row length
             at or after the break.
             Flatten concerns only the rows the waterfall is given: while the setting flatten is on
             (displaySettings via settingsPort), these levels of each such row are flattened as
             WSJT-X's Wide Graph: the row is cut into 10 segments of equal length, the last taking
             what is left; the levels at or below the 10th percentile of each segment form the
             lower envelope; a polynomial of degree 4 in the distance from the row's middle, fitted
             to the envelope by least squares, is subtracted from every level; each result is
             rounded and limited as a level is. The 10th percentile of n levels is the level at the
             rank 0.1 times n from the lowest up, rounded to the nearest whole, at least 1. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/flat4.f90 called from "
                + "widgets/plotter.cpp while Flatten is on, and lib/pctile.f90 (Protocol.md 3.3)";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the Nuttall window, in lib/symspec.f90 "
                + "for the waterfall while LowSidelobes of Configuration.cpp is on, as by default, "
                + "and in lib/ft8/get_spectrum_baseline.f90 for the decoder's baseline";
        }
        @LeftOpen {
            what = "of the spectrum row: the window of its transforms, how they combine, and how "
                + "many samples after the row its levels are formed from, and so how many whole "
                + "spectrum rows before a break are not given; the limits: a steady sine gives its "
                + "level as 'CL-006-03' says, and every row given is whole and begins on a "
                + "multiple of its row length";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-001'> 'Spectrum rows of the slice audio' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        in audioBreak : Boolean default false { ref :> receive.sliceAudioPort.audioBlock; }
        in flatten : Boolean default true { ref :> receive.settingsPort.displaySettings; }
        objective { verify 'CL-006-03'; }
    }

    requirement <'CL-065-01'> 'The FreeSlots' {
        subject receive : WsjtRustReceive::Receive;
        doc /* While the station is active, receive MUST give Auto, the QSO and the waterfall the
             free slots as each build finds them, with or without a QSO, and give them again from
             the first build after it was not ready (freeSlotStatus).
             The free slots are the offsets of the grid (FreeSlotLimits::stepHz) within the
             FreeSlotRange of the OperatingMode, from its low offset, whose level is at most
             FreeSlotLimits::highestFreeLevelDb and whose signal overlaps no decoded station of a
             counted period, one decoded as CL-007-13 says, so none by a message whose from is the
             shack's callsign; no clearance and no fallback apply to them.
             Every offset f stands for the signal [f, f + width) of the OperatingMode
             (FreeSlotLimits::ft8SignalHz, ft4SignalHz). The signal of a decoded station is
             [d, d + width), d the frequency of its decoded message as the DecodedMessage gives
             it, not rounded further.
             The judged parity is the parity of the periods the station receives in: while the QSO
             has an other station, the parity he transmits in; while the QSO calls CQ, the other of
             the parity its CQ is transmitted in; both are the parity opposite the station's
             ownParity, while the QSO's aPrioriContext has qsoActive; otherwise, and without a QSO,
             the parity of the period in progress. In each of these cases the judged parity is the
             other one while no period of that parity counts and at least one of the other does.
             Of each parity the received periods among its last FreeSlotLimits::periodsPerParity
             periods that are due count: a period is due once it has ended, or earlier, while in
             progress, once its complete PeriodDecoded is given, and never before it starts. A
             period the station transmitted in, or did not receive, leaves a gap that no older
             period fills. The counted periods of a build are those of the judged parity alone; no
             build mixes the two parities.
             Only periods that start at or after the last change of the dial frequency of the
             station's slice, and at or after the start of receive's source, count. For this a
             source starts at the shack time of its first sample, not when the sample's block is
             taken. A change of the dial frequency is what 'CL-039-28' calls one: a value other
             than the last one, and the first value since the shack's start, but no absence by
             itself; before that first value no period counts. Such a change stands at the shack
             time of the moment receive takes it, as CL-007-05 reads it, and no later correction
             of the shack time moves it.
             A change before the latest set back of the shack time (CL-007-01) lies before every
             period that starts after that set back, and the part of a period that begins with it
             does not count.
             The rows of a period are the detailed spectrum rows whose periodStartMs is that
             period's start and whose transmitPeriod is false; a row with transmitPeriod true is
             never read, also when its periodStartMs is that of a received period. A period
             without a row does not count.
             In a period each bin of its rows reads, in dB, the mean of its power over them: 10
             times log10 of the mean of 10^(L/10) over its levels L there, taken before Flatten
             (CL-006-03), whether the setting flatten is on or off.
             The period's passband floor is fitted to what the bins read, in dB, as WSJT-X's
             decoder fits its baseline: the bins whose centre is at least 300 and below 2700 Hz are
             cut, from the lowest up, into 10 segments of equal length, the bins left over being in
             none; the bins at or below the 10th percentile of their segment (CL-006-03) are the
             points; the floor is the polynomial of degree 4 fitted to all the points by least
             squares, plus 0.65 dB.
             In a counted period an offset reads the mean of the dB values the bins of its signal
             read, those whose centre lies in [f, f + width), less the mean of the period's
             passband floor over the same bins. Its level is the highest of these over the counted
             periods, then rounded to the nearest whole dB with halves away from zero; a level
             below the floor is negative. Without a counted period an offset has no level and is
             not free. Each build also gives every offset of the grid within the FreeSlotRange of
             the OperatingMode with its level and whether its signal overlaps a decoded station of
             a counted period (FreeSlotGridOffset), so that every reader reads the one judgement.
             The free slots are the union of their signals: overlapping ones join, touching ones
             stay apart, so each is at least one width long, and they ascend without overlap.
             A build happens at each period start, when the shack time at a moment, as CL-007-05
             reads it, reaches it, whether or not a sample of that period has come; with each
             decoded message of a counted period, when it is written, and when the complete
             PeriodDecoded of the period in progress is given and that period then counts; at once
             when qsoActive changes, as a QSO or a CQ starts, completes or ends, and when ownParity
             changes while qsoActive is true; at once when receive's source, its OperatingMode or
             the dial frequency of the station's slice changes. Which period is in progress and
             which has ended, a build takes from the same shack time of its moment. It reads the
             detailed spectrum rows given by then: one of the ended period that is not finished at
             the period start is read from the first build after it is given. While receive is not
             ready no freeSlotStatus is given.
             A new source starts empty. */
        require 'CL-007-01' { in :>> receive = receive; }
        require 'CL-006-03' { in :>> receive = receive; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/ft8/baseline.f90, Protocol.md 3.3; "
                + "its spectrum averaged in power in lib/ft8/get_spectrum_baseline.f90 and "
                + "lib/ft4/getcandidates4.f90";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-066-002'> 'The FreeSlots built' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def BuildTrigger {
            enum periodStart;
            enum decodedMessagesWritten {
                doc /* A decoded message of a counted period that has ended is written: in a QSO
                       that period has the judged parity while the next one is in progress; its run:
                       inQSO true, with atOffsets decodedStation. */
            }
            enum completePeriod; enum qsoStartsOrEnds;
            enum ownParityChanged {
                doc /* The station's ownParity changes while qsoActive is true; its run: inQSO true.
                       */
            }
            enum sourceModeOrBand;
        }
        enum def BuildCounted {
            enum someCounted;
            enum noneCounted { doc /* No period of either parity counts. */ }
            enum gapLeft;
            enum onlyOtherParity {
                doc /* Periods of the other parity count and none of the parity judged first: the
                       free slots are built from them; its runs: inQSO false, and inQSO true. */
            }
        }
        enum def AtOffsets {
            enum quiet {
                doc /* Noise only at the offsets judged in the counted periods, their level at most
                       FreeSlotLimits::highestFreeLevelDb: with a counted period they are free. */
            }
            enum signalNotDecoded {
                doc /* A signal that is not decoded, its level above
                       FreeSlotLimits::highestFreeLevelDb: its offsets are not free, and decoded
                       is false. */
            }
            enum decodedStation {
                doc /* An offset that the signal of a decoded station overlaps only in part, so that
                       its level is at most FreeSlotLimits::highestFreeLevelDb: it is not free, and
                       decoded is true. */
            }
        }
        in trigger : BuildTrigger default BuildTrigger::periodStart {
            ref :> receive.receiveShackTimePort.currentTimeMs;
                ref :> receive.decodingPort.periodDecoded;
            ref :> receive.qsoReceivePort.aPrioriContext; ref :> receive.ownParity;
                ref :> receive.sliceAudioPort.actualDialFrequency; }
        in readiness : Boolean default true { ref :> receive.sliceAudioPort.audioReady; }
        in inQSO : Boolean default false { ref :> receive.qsoReceivePort.aPrioriContext.qsoActive; }
        in countedPeriods : BuildCounted default BuildCounted::someCounted {
            ref :> receive.decodingPort.periodDecoded; ref :> receive.onAir; }
        in atOffsets : AtOffsets default AtOffsets::quiet {
            ref :> receive.sliceAudioPort.audioBlock;
            ref :> receive.decodingPort.decodedMessage; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        assert constraint signalNeedsACountedPeriod {
            countedPeriods == BuildCounted::noneCounted implies atOffsets == AtOffsets::quiet }
        assert constraint changeLeavesNoneCounted {
            trigger == BuildTrigger::sourceModeOrBand
                implies countedPeriods == BuildCounted::noneCounted }
        assert constraint messagesOfACountedPeriod {
            trigger == BuildTrigger::decodedMessagesWritten
                implies countedPeriods != BuildCounted::noneCounted }
        objective { verify 'CL-065-01'; }
    }

    requirement <'CL-010-26'> 'The a-priori knowledge given' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST give each decoder run the a-priori knowledge of the station as it stands
             when the decoder run is made.
             The knowledge is: the shack's callsign (WSJT-X's MyCall); the other station's
             callsign (DxCall) and his grid locator (DxGrid) from the QSO's aPrioriContext, each
             absent while it has none or there is no QSO; the step (nQSOProgress) as the
             aPrioriContext gives it, 5 also from a QSO that is logged, as WSJT-X keeps
             nQSOProgress after logging, and 0 without a QSO; the Rx offset (nfqso) and the Tx
             offset (nftx); Enable AP (lft8apon) and Decode depth (ndepth) as the shack's settings
             give them (enableAP, decodeDepth); the activity in force (activityInForce; ncontest:
             none 0, naVHF, wwDigi and arrlDigi 1, euVHF 2, fieldDay 3, rtty 4, hound 7); and
             cqOnly.
             cqOnly is true when more than CQOnlyRule::afterS have passed since the station was
             last allowed to transmit (transmitAllowed) or on the air (onAir, transmitting or
             tuning), whatever the PC clock and the shack time do, or neither happened since the
             shack's start.
             The shack's callsign is the settings' callsign (settingsPort.callsign). */
        require 'CL-006-10' { in :>> receive = receive; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp, "
                + "m_dateTimeLastTX "
                + "while m_transmitting, m_auto or m_tune, and lapcqonly";
        }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.2.1, 3.5.7"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-012'> 'The a-priori knowledge of a decoder run' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def SinceTransmission { enum withinAfterS; enum beyondAfterS; }
        enum def QSOContext {
            enum noQSO { doc /* The step 0, no other callsign and no grid locator. */ }
            enum activeQSO {
                doc /* The other station's callsign, his grid locator and the step, 0 to 4, as the
                       aPrioriContext gives them. */
            }
            enum loggedQSO { doc /* The step 5. */ }
        }
        enum def KnowledgeTaken {
            enum unchangedInRun;
            enum qsoStartsInRun {
                doc /* A QSO starts while a decoder run is in work: that decoder run keeps the
                       knowledge without it, the next one has it. */
            }
        }
        in qsoContext : QSOContext default QSOContext::noQSO {
            ref :> receive.qsoReceivePort.aPrioriContext; }
        in knowledgeTaken : KnowledgeTaken default KnowledgeTaken::unchangedInRun {
            ref :> receive.qsoReceivePort.aPrioriContext; }
        in sinceTransmission : SinceTransmission default SinceTransmission::withinAfterS {
            ref :> receive.onAir; ref :> receive.transmitAllowed; }
        objective { verify 'CL-010-26'; }
    }

    requirement <'CL-006-10'> 'The Rx offset kept and changed' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST keep the Rx offset of its station (rxOffset) and change it only as the
             QSO or the waterfall asks it to (SetRxOffset).
             At the shack's start the Rx offset is the one the station gives from its StationRecord
             ('CL-045-01'), else 1500 Hz; for one outside rxOffsetRange it is the nearer end of the
             range, and nothing is refused or told.
             The Rx offset is a whole number of Hz: the frequency of a SetRxOffset is first rounded
             to the nearest whole Hz with halves away from zero. Receive takes a SetRxOffset at
             once, whether it is ready or not, when its rounded frequency lies within
             rxOffsetRange, both ends included; the last one taken stands. It refuses one outside
             the range, and one of the waterfall while autoOn is true ('CL-119-09'); one of the
             QSO it takes also then. After a refused one the Rx offset stays, and no item tells
             the refusal: both ports go on giving the Rx offset as it stands.
             Nothing else changes the Rx offset. A decoder run in work keeps the one of its
             knowledge (CL-010-26). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow_settings.cpp gives "
                + "the stored RxFreq to RxFreqSpinBox, whose range limits it";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-006-007'> 'The Rx offset as the QSO and the waterfall ask for it' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def AskedBy {
            enum waterfall;
            enum qso { doc /* Taken also while Auto is on; its run: underAuto true. */ }
        }
        enum def FrequencyAsked { enum insideRange; enum outsideRange; }
        enum def StoredOffset {
            enum withinRange;
            enum belowRange { doc /* 100 Hz is stored: the Rx offset starts at 200 Hz. */ }
            enum aboveRange { doc /* 9000 Hz is stored: the Rx offset starts at 5000 Hz. */ }
        }
        in askedBy : AskedBy default AskedBy::waterfall {
            ref :> receive.receiveWaterfallPort.setRxOffset;
            ref :> receive.qsoReceivePort.setRxOffset; }
        in underAuto : Boolean default false { ref :> receive.autoOn; }
        in frequencyAsked : FrequencyAsked default FrequencyAsked::insideRange {
            ref :> receive.receiveWaterfallPort.setRxOffset; ref :> receive.rxOffsetRange; }
        in storedOffset : StoredOffset default StoredOffset::withinRange {
            ref :> receive.rxOffset; ref :> receive.rxOffsetRange; }
        objective { verify 'CL-006-10'; }
    }

    requirement <'CL-007-03'> 'Decoded messages of a decoder run' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive's decoder MUST give, in each decoder run, one decoded message for each
             message WSJT-X's decoder decodes in the same decoder run, and end each decoder run
             with exactly one end.
             A message is decoded, tested and valued as WSJT-X's decoder does it: a codeword gives
             a decoded message only when it passes the parity checks and the CRC, and WSJT-X's
             other tests and its unpacker accept it. A decoder run is decoded as WSJT-X's decoder
             decodes with what the decoder run has (CL-007-01), the period start as WSJT-X's UTC,
             and these parameters: WSJT-X's standard FT8 decoder, not the multithreaded one;
             a-priori decoding as CL-007-10 says; nfa and nfb from AudioRange, and nfb
             AudioRange::houndHighHz for an FT8 decoder run under the hound; new data (newdat),
             and nagain off; and WSJT-X's setting SuperFox off, so that an FT8 decoder run under
             the hound decodes the FT8 transmissions in every period, even or odd.
             The decoder holds from one decoder run to the next what WSJT-X's decoder holds: within
             a period, the messages of the FT8 decoder runs, their subtraction and the period's
             list of messages; from period to period, what a7 uses. A decoder run whose
             source (CL-007-01), OperatingMode or period start differs from that of the last
             decoder run before it first drops what the decoder holds of that period: its audio,
             its early messages and their subtraction, and the list of its messages; the a7
             tables stay, and an FT4 decoder run leaves them as they are. The messages of a
             withdrawn decoder run stay in the a7 table. The table of hashed callsigns is none of
             what the decoder drops (CL-024-01).
             A message whose text equals one in the period's list is not given again. An a7 or a8
             message is not compared with the list (FT8), and an FT4 message only with those of
             its own decoder run.
             The messages of a decoder run come in the order in which WSJT-X's decoder writes
             them.
             A time limit (CL-007-05) ends the first or second decoder run in work at its next halt
             point, with an end as usual; a withdrawal ends the decoder run in work, whichever it
             is, at its next halt point with a withdrawn end.
             When a time limit and a withdrawal have both come by the same halt point, the end is
             withdrawn, whichever of them came first.
             The halt points are: in the first decoder run after the candidate in work; in the
             second between two of its subtractions, so none before the first one; in the final and
             in FT4 after the candidate, the a7 entry or the a8 decoding in work. Up to its halt
             point a decoder run gives and holds the messages it gives without the time limit or
             the withdrawal, that of the candidate in work among them, and none after it. A
             withdrawn decoder run that meets no further halt point ends with the end its decoder
             gives, as usual and not withdrawn. A withdrawal while no decoder run is in work
             changes nothing.
             A restart of the decoder ends the decoder run in work at once, at a halt point or
             not, also after a withdrawal, as WSJT-X ends the open run when it restarts its
             decoder process: no message follows, and its end is withdrawn. The decoder then drops
             all it holds of the period and the a7 tables, which only FT8 has, and takes the next
             decoder run as a decoder that has just started.
             Each decoded message carries the text and the fields of CL-007-09.
             The decoded messages of a decoder run are compared with the messages WSJT-X's decoder
             decodes by its rules in the same decoder run, each with the text it was transmitted
             with. */
        require 'CL-007-09' { in :>> receive = receive; }
        require 'CL-007-10' { in :>> receive = receive; }
        require 'CL-024-01' { in :>> receive = receive; }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 3.1 to 3.6"; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/ft8_engine_kernel.f90 (the FT8 "
                + "decoder, unless ncontest is 7, b_superfox and b_even_seq are set) and "
                + "widgets/mainwindow.cpp (nfb 1000 for a Hound only while SuperFox is off)";
        }
        @DiffersFromSource {
            what = "WSJT-X lets the operator choose its multithreaded FT8 decoder; receive decodes "
                + "with the standard one only, so that its decoded messages do not depend on the "
                + "PC ('CL-057-02').";
        }
        @DiffersFromSource {
            what = "WSJT-X's restart of its decoder process also loses the table of hashed "
                + "callsigns; receive holds it, one table for each station ('CL-024-01').";
        }
        @DiffersFromSource {
            what = "WSJT-X looks at the time limit of its second decoder run after each message of "
                + "the first one, also one it does not subtract there (DT at least 0.396 s), so it "
                + "can end that decoder run without a subtraction; receive halts it only between "
                + "two subtractions ('CL-007-03').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-004-001'> 'Decoding FT8 and FT4' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def ActivityClass { enum noActivity; enum exchangeActivity; enum hound; }
        enum def During {
            enum nothingDuring; enum timeLimit; enum withdrawal; enum decoderRestart;
            enum withdrawalThenRestart;
        }
        enum def Moment {
            enum afterADecodedMessage;
            enum beforeFirstDecodedMessage {
                doc /* The decoder run has given no message yet; its runs: during withdrawal, and
                       during decoderRestart. */
            }
            enum afterEnd {
                doc /* The slice audio is lost while no decoder run is in work: nothing changes;
                       its run: during withdrawal. */
            }
        }
        enum def MetRun {
            enum wholePeriod {
                doc /* The decoder runs of a whole period; what comes during one meets the first.
                       */
            }
            enum ft8Second {
                doc /* It gives no message: what comes during it falls between two of its
                       subtractions. Its time limit ends it there, so that the final one is made at
                       its place; its runs: during timeLimit, and during withdrawal. */
            }
            enum finalOrFT4 {
                doc /* The final FT8 decoder run or the one of FT4; its runs: stationOperatingMode
                       ft8 during withdrawal, and stationOperatingMode ft4 during withdrawal. */
            }
        }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        in activity : ActivityClass default ActivityClass::noActivity {
            ref :> receive.activityInForce; }
        in during : During default During::nothingDuring {
            ref :> receive.receiveShackTimePort.currentTimeMs;
                ref :> receive.sliceAudioPort.audioReady;
            ref :> receive.decoderRunInWork; }
        in moment : Moment default Moment::afterADecodedMessage {
            ref :> receive.decodingPort.decodedMessage; }
        in decoderRun : MetRun default MetRun::wholePeriod { ref :> receive.operatingMode; }
        in depth : DecodeDepth default DecodeDepth::deep {
            ref :> receive.settingsPort.decodeDepth; }
        assert constraint houndOnlyInFT8 {
            activity == ActivityClass::hound implies stationOperatingMode == OperatingMode::ft8 }
        assert constraint limitInFirstOrSecond {
            during == During::timeLimit implies stationOperatingMode == OperatingMode::ft8
                and decoderRun != MetRun::finalOrFT4 }
        assert constraint withdrawalAloneAfterEnd {
            moment == Moment::afterEnd implies during == During::withdrawal }
        assert constraint secondOnlyInFT8 {
            decoderRun == MetRun::ft8Second implies stationOperatingMode == OperatingMode::ft8 }
        objective { verify 'CL-007-03'; }
    }

    requirement <'CL-007-10'> 'Expected messages tried' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive's decoder MUST try WSJT-X's a-priori decoding in every decoder run in which
             WSJT-X's decoder tries it (in FT8 the final decoder run; in FT4 every decoder run
             whose Decode depth is not fast), by the decoder run's a-priori knowledge (CL-010-26),
             and give each message decoded so with its a-priori type (aPriori).
             In FT8 it tries it as WSJT-X's decoder does with lft8apon as Enable AP: while Enable
             AP is off, only under the hound, and no a7 and no a8. In FT4 Enable AP changes
             nothing.
             The types, the bits they fix, which types each step and activity tries, and where in
             frequency they are tried, are WSJT-X's. With cqOnly type 1 is tried at every step in
             place of the step's types; a7 and a8 stay. The types 3 to 6 are tried only for a signal
             at most 50 Hz (WSJT-X's napwid) from the Rx offset or, in FT8 alone, from the Tx
             offset; the hound has no such window. A message of an a-priori type whose quality is
             below WSJT-X's mark is given with lowConfidence.
             aPriori is 1 for a CQ; 2 for a message to the shack's callsign; 3 for a message of
             the other station to the shack's callsign; 4, 5 and 6 for that message with RRR, 73
             or RR73; 7 for a message like one of the period before of the same parity (a7); 8 for
             a message of the other station to the shack's callsign, or his CQ, at the Rx offset
             (a8); absent for a message decoded without the knowledge.
             The decoder gives a decoded message for each message of the reference for the same
             audio, with its text and with lowConfidence where the reference shows ?, and no other.
             The reference is what jt9 prints, one run per file, the file of an earlier period of
             the same parity decoded before it first in the same run, with -8 or -5, -d 3, -c, -x
             and -g from the knowledge's callsigns and grid locator (each b where it has none), -Q
             the step's number, -X the activity's ncontest, -f the Rx offset, and -L and -H both
             ends of the search range of the decoder (CL-007-03).
             jt9 can be told neither cqOnly nor the Tx offset nor, in FT8, Enable AP off, and its
             FT8 window is 75 Hz. So in these cases the reference is instead what the baseline's
             program wsjt-codec --stream, the same decoder, gives: with cqOnly, in FT8 and FT4; and
             in FT8 without the hound also with Enable AP off, and where at the steps 1 to 5 the
             audio has a signal more than 50 and at most 75 Hz from the Rx offset or at most 50 Hz
             from the Tx offset. It is given the same files in the same order, each with the UTC of
             its period, the whole knowledge, the same search range, a window of 50 Hz (Protocol.md
             3.7) and SuperFox off (CL-007-03), and each FT8 file with its samples from place
             DecoderRunSchedule::ft8FinalSamples on set to 0, as jt9 sets them for its final decoder
             run.
             aPriori is N where jt9 marks aN. wsjt-codec --stream does not show the type: against it
             aPriori is absent or a type WSJT-X tries for that signal with that knowledge, so with
             cqOnly never 2 to 6, and in FT8 without the hound absent with Enable AP off.
             The audio is made in the way of CL-007-06, its signals and its noise, from its own
             messages, so that the reference and the decoder get the same samples at every run.
             After a restart that meets the final decoder run of the earlier period, the reference
             is that of no earlier period: no a7 message. An FT4 decoder run between the two
             periods, and a withdrawal that meets the decoder run of the earlier period after its
             message, leave the reference that of the earlier period decoded. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline, Protocol.md 1.5.1, 2.10, 3.1.4, 3.2.1, "
                + "3.5.7, 3.5.10, 3.5.11, 3.6.5, 3.7";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/jt9.f90 (id2a(50*3456+1:)=0 before "
                + "the final decoder run of a file) and lib/streaming_io.f90 (run_period_decode: "
                + "from a file the final decoder run reads the whole period)";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/ft8/ft8b.f90 "
                + "(lapon.or.ncontest.eq.7), lib/ft8_decode.f90 (a7 and a8 only for an ncontest "
                + "other than 6 and 7) and lib/ft8/sync8.f90 (the search range enters the noise "
                + "baseline and the threshold of the candidates)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-004-006'> 'A-priori decoding tried' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def StepClass {
            enum step0;
            enum step1or2 {
                doc /* The types 2 and 3; its run: callsigns bothWithGrid, signalAt atRxOffset. */
            }
            enum step3or4 {
                doc /* The types 3 to 6; its run: callsigns bothWithGrid, signalAt atRxOffset. */
            }
            enum step5 {
                doc /* The types 3, 1 and 2; its run: callsigns bothWithGrid, signalAt atRxOffset.
                       */
            }
        }
        enum def Callsigns {
            enum noOtherCallsign;
            enum bothWithGrid {
                doc /* Away from both offsets none of the types 3 to 6 and no a8; its run:
                       contextStep step3or4. */
            }
            enum bothWithoutGrid {
                doc /* No a8 without the grid locator; its run: signalAt atRxOffset. */
            }
            enum ownCompoundCallsign; enum noCallsigns;
        }
        enum def TypesTried {
            enum allTypes;
            enum onlyCQ {
                doc /* The audio has a CQ, which type 1 finds at every step, and a message of type 2
                       and one of the types 3 to 6, which are not tried; its runs: contextStep
                       step0, and contextStep step3or4, callsigns bothWithGrid, signalAt atRxOffset,
                       and stationOperatingMode ft4, contextStep step1or2, callsigns bothWithGrid,
                       signalAt atRxOffset. */
            }
        }
        enum def APSetting {
            enum apOn;
            enum apOff {
                doc /* Off, FT8 tries the a-priori decoding only under the hound, and FT4 tries it
                       as before; its runs: stationOperatingMode ft8, and stationOperatingMode ft4,
                       and activity hound, contextStep step3or4, callsigns bothWithGrid, signalAt
                       atRxOffset. */
            }
        }
        enum def APActivity {
            enum noActivity; enum naVHFOrDigi; enum euVHF; enum fieldDay; enum rtty;
            enum hound {
                doc /* Its types 2 and above need the other callsign; its run: contextStep step3or4,
                       callsigns bothWithGrid, signalAt atRxOffset. */
            }
        }
        enum def SignalAt {
            enum awayFromOffsets {
                doc /* More than 50 Hz from both offsets, and at most 75 Hz from the Rx offset,
                       where jt9 still tries the types 3 to 6 in FT8. */
            }
            enum atRxOffset { doc /* In FT8 an a8 message; its run: callsigns bothWithGrid. */ }
            enum atTxOffset {
                doc /* More than 50 Hz from the Rx offset: in FT8 the types 3 to 6 and no a8, in
                       FT4 none of the types 3 to 6; its runs: stationOperatingMode ft8,
                       contextStep step3or4, callsigns bothWithGrid, and stationOperatingMode ft4,
                       contextStep step3or4, callsigns bothWithGrid. */
            }
        }
        enum def Earlier {
            enum sameParityDecoded; enum noEarlier; enum restartedAfter; enum ft4Between;
            enum earlierWithdrawn;
        }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        in contextStep : StepClass default StepClass::step0 {
            ref :> receive.qsoReceivePort.aPrioriContext.step; }
        in callsigns : Callsigns default Callsigns::noOtherCallsign {
            ref :> receive.settingsPort.callsign; ref :> receive.qsoReceivePort.aPrioriContext; }
        in typesTried : TypesTried default TypesTried::allTypes {
            ref :> receive.cqOnly; ref :> receive.onAir; ref :> receive.transmitAllowed; }
        in apSetting : APSetting default APSetting::apOn {
            ref :> receive.settingsPort.enableAP; }
        in activity : APActivity default APActivity::noActivity { ref :> receive.activityInForce; }
        in signalAt : SignalAt default SignalAt::awayFromOffsets {
            ref :> receive.rxOffset; ref :> receive.txOffset; }
        in earlier : Earlier default Earlier::sameParityDecoded {
            ref :> receive.sliceAudioPort.audioBlock; ref :> receive.operatingMode; }
        assert constraint houndOnlyInFT8 {
            activity == APActivity::hound implies stationOperatingMode == OperatingMode::ft8 }
        objective { verify 'CL-007-10'; }
    }

    requirement <'CL-007-16'> 'SuperFox transmissions decoded for a Hound' {
        subject receive : WsjtRustReceive::Receive;
        doc /* For an FT8 decoder run of an even period under the hound, receive's decoder MUST
             decode the SuperFox transmission of that period as WSJT-X's decoder does with its
             setting SuperFox on, and give each message of it as a decoded message.
             For such a decoder run this requirement holds in place of what CL-007-03, CL-007-09
             and CL-007-10 say of the messages decoded.
             In such a period the first and second decoder runs give no message, and the final one
             decodes the SuperFox transmission in place of the FT8 transmissions, as WSJT-X's
             decoder does then (sfrx_decode): it looks for it at the Rx offset, as WSJT-X's at its
             nfqso, within F Tol of the shack's settings (superFoxTolerance) as it stands when the
             decoder run is made; a SuperFox signal farther away gives no message. A final decoder
             run that decodes a SuperFox transmission has no halt point before its end. In place of
             what CL-024-01 says of a decoder run, it has no a-priori preparation, no a7 and no a8
             to teach the table of hashed callsigns, and its SuperFox messages teach it nothing;
             the FT8 messages WSJT-X's decoder first takes out of the audio
             (sfox_remove_ft8_for_state) teach it as each message the unpacker accepts does. The
             first and second decoder runs of such a period have no a-priori preparation either
             and teach it nothing. None of the three teaches it the shack's callsign of its
             knowledge.
             Each message WSJT-X's SuperFox unpacker gives for a decoded transmission is one
             decoded message, in the order of the unpacker: the CQ of the Fox, each message to a
             Hound (its callsign, the Fox's callsign and RR73 or a signal report) and the free
             text. Each has the SNR, the dt and the frequency of the SuperFox signal, as that
             unpacker gives them; its text is the text WSJT-X shows; the CQ and each message to a
             Hound have the fields of a standard message, the free text none; none has 77 bits.
             The hashed callsigns are looked up in the table of CL-024-01 as WSJT-X's SuperFox
             unpacker looks them up.
             A transmission that does not pass WSJT-X's SuperFox check gives no message. Every
             SuperFox transmission carries a verification code, and of each decoded one the code
             is given last, as WSJT-X gives it: the text '$VERIFY$ <Fox's callsign> <six digits>',
             no fields ('CL-024-07'); a callsign sent as a hash stands there as in the other
             messages, in angle brackets. An odd period, every period of another activity than
             hound and every FT4 decoder run are decoded as CL-007-03 says.
             The decoder is compared with the messages the baseline's program wsjt-codec --stream
             gives, with superfox_mode, even_sequence and the contest type hound, for the same
             audio, in their order, the verification code last. The audio is a SuperFox
             transmission made by the program sfoxsim of WSJT-X v3.3.0-beta5, which makes the
             baseline's signal. It has noise, at an SNR below 90: from 90 on the samples sfoxsim
             makes overflow. sfoxsim refuses a Fox whose callsign is sent as a hash; the audio of
             that one is the signal sfoxsim would make without its packer's check of the callsign
             (valid_sfox_call), with the same kind of noise. */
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
        @FollowsSource {
            reference = "WSJT-X v3.3.0-beta5: of lib/superfox only sfox_wave_gfsk.f90 and "
                + "sftx_sub.f90 differ from the behaviour baseline, and sfoxsim calls neither, but "
                + "sfox_gen_gfsk and sfox_pack";
        }
        @FollowsSource {
            reference = "WSJT-X v3.0.1: lib/superfox/sfox_pack.f90, which has no check of the "
                + "Fox's callsign and sends a nonstandard one as its 22-bit hash";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-004-008'> 'A SuperFox decoded' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def SuperFoxContent { enum houndMessages; enum withCQ; enum withFreeText;
            enum hashedFox {
                doc /* The Fox's callsign is sent as its hash. The station has decoded an FT8
                       message that names that callsign in full in an earlier odd period; then the
                       SuperFox transmission comes, and its messages show the callsign in angle
                       brackets. wsjt-codec --stream is given both periods, in that order. */
            }
            enum notDecoded {
                doc /* The audio of a SuperFox transmission spoilt so that its check fails. */
            }
        }
        enum def SuperFoxActivity { enum hound; enum otherActivity; }
        enum def SuperFoxPlace { enum atRxOffset; enum awayFromRxOffset; }
        enum def FT8RunMet { enum finalRun; enum firstOrSecondRun; }
        in superFoxContent : SuperFoxContent default SuperFoxContent::houndMessages {
            ref :> receive.sliceAudioPort.audioBlock; }
        in parity : PeriodParity default PeriodParity::even {
            ref :> receive.receiveShackTimePort.currentTimeMs; }
        in activity : SuperFoxActivity default SuperFoxActivity::hound {
            ref :> receive.activityInForce; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        in place : SuperFoxPlace default SuperFoxPlace::atRxOffset {
            ref :> receive.rxOffset; ref :> receive.settingsPort.superFoxTolerance; }
        in decoderRun : FT8RunMet default FT8RunMet::finalRun {
            ref :> receive.sliceAudioPort.audioBlock; }
        assert constraint houndOnlyInFT8 {
            activity == SuperFoxActivity::hound implies stationOperatingMode == OperatingMode::ft8 }
        objective { verify 'CL-007-16'; }
    }

    requirement <'CL-007-09'> 'Text and fields of a decoded message' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive's decoder MUST give every decoded message the text WSJT-X's decoder shows
             for its 77 bits, and the fields of its message family (PayloadFields).
             The text (content) is the text WSJT-X's unpacker gives for a received message, its
             hashed callsigns looked up in the table of CL-024-01 as it stands before that message
             teaches it, at most 37 characters. The fields are those of the family's variant of
             PayloadFields; a message of the family wspr has none.
             A grid locator is never RR73, as in WSJT-X: the QSO exchange field of the families
             standard and portable that holds the grid locator RR73 gives the QSO exchange of the
             word RR73 (exchangeKind rogerOr73, textValue RR73), with R or without and also after
             CQ; the text shows RR73 as WSJT-X's unpacker does.
             It is compared with, for a message of each family, the text jt9 prints for the same
             audio with -8 or -5 and no other option, one run per file, and the fields by the words
             of PayloadFields; a payload WSJT-X's unpacker rejects gives no decoded message. jt9
             then has K1ABC as the shack's callsign, W9XYZ as the other station's and the grid
             EN37, and both callsigns enter its lookup of hashed callsigns; the decoder's runs have
             the same three in their knowledge. */
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 1.1, 1.5, "
            + "1.6.3, 1.6.5, 1.7, 1.10, 3.7"; }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline: the grid patterns of "
            + "Decoder/decodedtext.cpp, which exclude RR73, and the word RR73 read from the text "
            + "in DecodedMessageReaction.cpp"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-004-005'> 'Decoded messages and their fields' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        in messageFamily : MessageFamily default MessageFamily::'standard' {
            ref :> receive.sliceAudioPort.audioBlock; }
        in rr73InGridField : Boolean default false {
            doc /* The QSO exchange field holds the grid locator RR73, the grid number below the
                   special values: the QSO exchange is rogerOr73 with RR73. */
            ref :> receive.sliceAudioPort.audioBlock; }
        objective { verify 'CL-007-09'; }
    }

    requirement <'CL-024-01'> 'The table of hashed callsigns' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST hold one table of the callsigns the station learns, and show the
             hashed callsign of every decoded message as that callsign in angle brackets once the
             station has learned it, and as '<...>' until then, as WSJT-X shows it.
             One table exists for each station, until the shack ends, across bands and
             OperatingModes. Receive owns it and gives it transmit (hashedCallsignTable), whose
             packer checks against it; transmit gives receive each text it packs (packedText).
             For each hash the table gives the callsign learned last with it. Where the shack's
             callsign is learned, it is entered by its 22-bit hash only; the callsign so kept out
             of the 10-bit and 12-bit entries is for a decoder run that of its knowledge, for a
             packed text the settings' callsign when the text comes. Of the 22-bit entries the
             table keeps as many as WSJT-X does, as Protocol.md 1.6.3 says.
             It learns as WSJT-X's tables learn, from three things, each at once, from a message
             when the decoder has unpacked it and not only when it comes (CL-007-05): from each
             message WSJT-X's unpacker accepts in a decoder run, also one the decoder then rejects
             or does not give again (CL-007-03) and one receive drops (CL-007-01), the callsigns
             the unpacker adds to its tables from that message; from each text transmit packs
             ('CL-009-10'), also one whose tone is out of range and whether transmit then sends it
             or not, the callsigns WSJT-X's packer adds for that text, and then those its unpacker
             adds when WSJT-X transmits it, so only callsigns the text itself names; a text that is
             refused is not packed and teaches nothing; from each decoder run made, the callsigns
             Protocol.md 1.6.3 names for the decoder: those of its a-priori preparation also while
             Enable AP is off, those of a7 and a8 only in a final FT8 decoder run in which they
             run, the shack's callsign among them where a text the decoder packs names it; and the
             shack's callsign of its knowledge by itself only after it has changed, the first one
             counted as a change. A decoder run whose audio allows no decode (Protocol.md 3.2.1),
             and the first and second FT8 decoder runs at Decode depth fast, teach nothing at all,
             the shack's callsign included. An a7 entry or an a8 decoding that a decoder run does
             not reach because of a withdrawal teaches nothing.
             A hash is looked up and shown as WSJT-X's unpacker does it for a received message,
             with its rules for the shack's callsign and the other station's callsign of the
             decoder run's knowledge, which come after the lookup. A hash whose callsign is known
             is shown as that callsign in angle brackets, which is the text of its callsign field;
             one whose callsign is not known is shown as '<...>', and its callsign field has no
             text. The text of a decoded message stays as it was given when its callsign is
             learned later. */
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

    verification <'TC-024-001'> 'What the table learns and shows' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def LearnedFrom { enum fromDecodedMessage; enum fromPackedText;
            enum fromShackCallsign;
            enum fromOtherStation {
                doc /* The callsign of the QSO's other station, known from nothing else, is learned
                       by an FT8 decoder run made at Decode depth normal or deep with Enable AP
                       off; after the QSO has ended, a message with its hash shows it. The audio
                       has noise in every period. */
            }
            enum fromA7 {
                doc /* In FT8 with Enable AP on and no activity in force, W9XYZ K1ABC -11 is decoded
                       in one period, W9XYZ known from nothing else, and K1ABC sends nothing in the
                       next period of the same parity; after the final decoder run of that period a
                       message with the hash of W9XYZ shows <W9XYZ>. The audio has noise in every
                       period. */
            }
            enum fromRejectedMessage {
                doc /* In FT8 with no activity in force, the transmission K1ABC/R W9XYZ EN37 gives
                       no decoded message, W9XYZ known from nothing else; a later message with the
                       hash of W9XYZ shows <W9XYZ>. */
            }
            enum notLearned;
        }
        enum def HashWidth { enum h22; enum h12; enum h10; }
        enum def Between { enum nothingBetween; enum withdrawal; enum decoderRestart;
            enum otherOperatingMode; }
        enum def HashedStation {
            enum anyStation;
            enum qsoOtherStation {
                doc /* The hash is that of the other station of the decoder run's knowledge. The
                       same decoder run gives first a message of another callsign with the same
                       hash, which takes its place in the table, and then the hashed message: the
                       table alone would show the other callsign, and the rule after the lookup
                       shows the other station's; its run: hashWidth h10. */
            }
        }
        in learnedFrom : LearnedFrom default LearnedFrom::fromDecodedMessage {
            ref :> receive.sliceAudioPort.audioBlock; ref :> receive.hashedCallsignsPort.packedText;
            ref :> receive.settingsPort.callsign; ref :> receive.settingsPort.enableAP;
            ref :> receive.settingsPort.decodeDepth; ref :> receive.activityInForce;
            ref :> receive.qsoReceivePort.aPrioriContext; }
        in hashWidth : HashWidth default HashWidth::h22 {
            ref :> receive.sliceAudioPort.audioBlock; }
        in hashedStation : HashedStation default HashedStation::anyStation {
            ref :> receive.qsoReceivePort.aPrioriContext;
            ref :> receive.sliceAudioPort.audioBlock; }
        in between : Between default Between::nothingBetween {
            ref :> receive.sliceAudioPort.audioReady; ref :> receive.decoderRunInWork;
            ref :> receive.operatingMode; }
        objective { verify 'CL-024-01'; }
    }

    requirement <'CL-007-06'> 'Decode quality' {
        subject receive : WsjtRustReceive::Receive;
        doc /* For the decoder runs of the corpus of DecodeQuality, receive's decoder MUST give a
             decoded message for at least the shares of its transmissions that DecodeQuality
             states, with the accuracy of dt, frequency and SNR it states, and for at least
             jt9MatchedPct of the messages of the reference of its recorded periods, with Enable AP
             on and with it off. No share is promised beyond that corpus: for another input
             level, carrier phase, frequency drift or neighbouring signal the decoder gives what
             WSJT-X's decoder gives (CL-007-03).
             Each signal is the noise-free output of WSJT-X's ft8sim or ft4sim for its message,
             lowest tone and DT, with the SNR argument 99 and no fading, scaled to its level. The
             noise is white Gaussian noise at 12 kHz from a generator that is fixed, its seed
             included, with the VerificationCase: the noise and the signals of this corpus and of
             NoTransmissionCorpus are the same samples at every run. The SNR of a signal is its
             power over the power of the noise in 2500 Hz, as ft8sim and ft4sim reckon it.
             jt9, wsjt-codec and ft8sim are the behaviour baseline's own programs; ft4sim is that of
             WSJT-X v3.3.0-beta5, which makes the baseline's signal.
             A case is one period of OperatingModeFigures' decode samples, decoded as jt9 decodes a
             file: FT8 in the first, second and final decoder runs, each with the samples up to
             its place and none after; the knowledge has no callsigns, the step 0, the Rx
             and Tx offsets both DecodeQuality::rxOffsetHz, cqOnly false, Enable AP on, also where
             the recorded periods are decoded with it off, and the activity none.
             A level is levelSignals periods of one OperatingMode, each with one signal of CQ K1ABC
             FN42, at the lowest tones levelTonesHz and the DT values levelDTS, in turn; the
             strong level at ft8StrongSnrDb or ft4StrongSnrDb, decoded in at least
             strongDecodedPct, with its reported SNR within strongAwgnSnrToleranceDb of the true
             one; the weak level at ft8WeakSnrDb or ft4WeakSnrDb, decoded in at least
             weakDecodedPct.
             A pair is pairSignals periods with two signals that start together at DT 0: CQ K1ABC
             FN42 at pairTonesHz, in turn, and W1AW K1ABC RR73 one or two tone spacings above it,
             the stronger at pairSnrDb. Of the pairs two tone spacings apart, both at pairSnrDb,
             each signal is decoded in at least overlapDecodedPct. Of the pairs one tone spacing
             apart, the weaker oneSpacingDifferenceDb weaker, the stronger is decoded in at least
             oneSpacingStrongDecodedPct and the weaker in at least oneSpacingWeakDecodedPct.
             The shares, the accuracy and the comparison with the reference count the messages of
             whole periods: in FT8 those of the first, second and final decoder runs together, in
             FT4 those of its one decoder run.
             The accuracy is measured on accuracySignals periods of one signal without noise at
             accuracyAmplitude, at the lowest tones accuracyTonesHz and the DT values levelDTS, in
             turn: a decoded dt within ft8DTToleranceS or ft4DTToleranceS of the true DT, a decoded
             frequency within ft8FrequencyToleranceHz or ft4FrequencyToleranceHz of the true one.
             The recorded periods are the 22 FT8 recordings of ft8_lib at commit
             9fec6ca39886edbf96f4f5e71edc76da5074e871 (test/wav, 191111_*.wav and
             websdr_test*.wav), and WSJT-X's sample recordings ft8Recording and ft4Recording at the
             behaviour baseline. Their reference with Enable AP on is what jt9 prints for them with
             -8 or -5, -d 3, the search range of CL-007-10 and no other option: the callsigns K1ABC
             and W9XYZ, the grid EN37, the step 0, nfqso 1500 Hz, no CQ-only and the activity none.
             With Enable AP off it is, for an FT8 recording, what wsjt-codec --stream gives for it
             with the same values, Enable AP off and a window of 50 Hz, its last samples set to 0 as
             CL-007-10 says, and for an FT4 recording the same as with it on (CL-007-10). The
             decoder's runs for them have the same values, Enable AP as the reference has it, and
             the Tx offset 1500 Hz. A message of the reference counts when its transmission lies
             wholly inside the recording and its frequency is from AudioRange::lowHz to highHz less
             the OperatingMode's bandwidth (OperatingModeFigures); it matches when the decoder gives
             a decoded message of the same text within jt9MatchHz, its SNR within jt9SnrToleranceDb
             of the reference's.
             Each period of this corpus and of NoTransmissionCorpus is decoded from the shack's
             start, and jt9 or wsjt-codec --stream is run once for its file alone, so that no a7
             table carries over. A recording's decoder runs take as period start 00:00:00 UTC on
             2000-01-01. */
        @FollowsSource {
            reference = "WSJT-X v3.3.0-beta5: of what ft4sim runs only lib/ft4/gen_ft4wave.f90 "
                + "differs from the behaviour baseline, which makes its pulse anew when the rate "
                + "changes; ft4sim calls it once, at one rate";
        }
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-004-007'> 'Decode quality on whole periods' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        in enableAPOn : Boolean default true { ref :> receive.settingsPort.enableAP; }
        objective { verify 'CL-007-06'; }
    }

    requirement <'CL-007-07'> 'No false decoded messages' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Beyond the messages WSJT-X's jt9 prints for the same audio, receive's decoder MUST
             give, in each period of the levels, the pairs and the accuracy of DecodeQuality, no
             decoded message other than its signals, and in each period of NoTransmissionCorpus
             none.
             jt9 runs at Decode depth deep, with the same callsigns (none) and the search range of
             CL-007-10; a decoded message is one of those it prints when the text is the same.
             NoTransmissionCorpus is noisePeriods periods of each OperatingMode of noise made as
             CL-007-06 makes it, a quarter each at the standard deviations noiseStdDevs of full
             scale; and one period each of silence, of a transmission of the other OperatingMode,
             and of a transmission whose 91 bits carry a wrong CRC under a valid code (Protocol.md
             part 2), the last two without noise at the amplitude signalAmplitude; its decoder runs
             are those of DecodeQuality. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-08'> 'The same decoded messages for the same decoder runs' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive's decoder MUST give the same decoded messages in the same order whenever it
             is given the same decoder runs in the same order from the shack's start
             (Repeatability).
             Two runs on DecodeQuality::ft8Recording or ft4Recording give the same decoded
             messages when they give the same 77 bits in the same order with the same SNR, each dt
             within dtToleranceS and each frequency within ft8RepeatToleranceHz or
             ft4RepeatToleranceHz. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-04'> 'Memory of decoding' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive's decoder MUST decode every decoder run within the memory of DecodeBudgets,
             for one station that decodes DecodeQuality::ft8Recording or ft4Recording, a whole
             period: a process that does nothing but decode these decoder runs, one after the
             other, commits at most workerMemoryMaxMiB of private memory at its peak, and the
             station grows by at most processDeltaMaxMiB over idle while it decodes. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-004-003'> 'No false decoded message, the memory, the same ones again' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        objective { verify 'CL-007-04'; verify 'CL-007-07'; verify 'CL-007-08'; }
    }

    requirement <'CL-057-02'> 'The same decoded messages on any PC' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive's decoder MUST give for the same decoder runs the same decoded messages in
             the same order on any PC, whatever the number of its logical processors, as WSJT-X's
             standard decoder gives them on one thread.
             It is shown on DecodeQuality::ft8Recording and ft4Recording, the decoded messages
             compared as CL-007-08 says. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-057-002'> 'Decoded messages on one and on several processors' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        in oneProcessor : Boolean default false {
            doc /* The decoder runs are made on one logical processor, else on several. */ }
        objective { verify 'CL-057-02'; }
    }

    requirement <'CL-003-15'> 'Strong messages decoded as they were transmitted' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive SHOULD write into the band picture the strong messages of periods decoded
             whole, in the share DecodeQuality sets, each with the text it was transmitted with,
             its period and a dt within its OperatingMode's tolerance.
             The share is DecodeQuality::strongDecodedPct of the messages transmitted at its
             strong level; the dt differs from the true one by at most
             DecodeQuality::ft8DTToleranceS or ft4DTToleranceS. The true DT is the start of the
             message's signal in the slice audio, at the times the slice audio gives its samples,
             against the nominal start of its period on the shack time. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-003-004'> 'Message on the air to its DecodedMessage' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        objective { verify 'CL-003-11'; verify 'CL-003-15'; }
    }

    requirement <'CL-007-13'> 'Stations taken for the shack time' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST take every station it hears for its estimate of the shack time
             (CL-043-02), every station it decodes for the timing of the band (CL-043-04), and for
             both the end and the audio of every period whose decoding is done, but of no transmit
             period.
             A station is decoded with each decoded message receive writes (CL-007-01), of any
             family, and it is also heard when the message names it: the from of a standard,
             portable, Field Day or RTTY Roundup message, and the full callsign of a nonstandard
             message with CQ, each only when its callsign field holds a callsign; the callsign is
             that field's text, a /R or /P it carries included. No other family, and no hash or
             token, names an other station.
             With a message whose from is the shack's callsign, letter case ignored, no station is
             decoded and none heard: the from of any family that has one, and of a nonstandard
             message the full callsign with CQ, else the second of its two callsigns. Whether it is
             the shack's is judged by the text its field shows, the angle brackets of a hashed
             callsign left out (CL-024-01). So a message whose from shows as '<...>' decodes a
             station, and so does a DXpedition message, which has no from here.
             The DT on the PC clock of a station heard is the decoded message's dt in ms, rounded to
             the nearest whole ms with halves away from zero, less the clock correction receive
             used for the first sample of its period; it is not brought into a half period. Its SNR
             is the decoded message's.
             A period end counts when the decoding of a period that is not a transmit period is
             done (CL-007-01), also when its PeriodDecoded is not given, with its period length
             (OperatingModeFigures::ft8PeriodMs or ft4PeriodMs) and its audio: its samples from
             place 0 up to the last sample of the period receive has taken when the decoding is
             done, none at a place of the period length in samples or beyond, each at its place as
             CL-007-01 places them, a place without a sample 0; its start on the shack time, and
             the clock correction receive used for its first sample.
             A period whose decoding is never done (CL-007-01), and a transmit period, give no
             period end. */
        require 'CL-007-01' { in :>> receive = receive; }
        require 'CL-043-02' { in :>> receive = receive; }
        require 'CL-043-04' { in :>> receive = receive; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-014'> 'Stations and period ends for the shack time' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def NamedStation {
            enum standardFrom; enum nonstandardCQ;
            enum notNamed {
                doc /* A message that names no station: one is decoded, and none heard. */
            }
            enum shackCallsign {
                doc /* A standard message from the shack's callsign: no station is decoded and none
                       heard. */
            }
        }
        enum def CorrectionValue { enum zeroCorrection; enum ahead700; enum changedInPeriod; }
        enum def PeriodEndKind { enum decodingDone; enum periodDecodedNotGiven;
            enum decodingNeverDone; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        in namedStation : NamedStation default NamedStation::standardFrom {
            ref :> receive.decodingPort.decodedMessage; ref :> receive.settingsPort.callsign; }
        in correction : CorrectionValue default CorrectionValue::zeroCorrection {
            ref :> receive.receiveShackTimePort.clockCorrection; }
        in inTransmitPeriod : Boolean default false { ref :> receive.onAir; }
        in periodEnd : PeriodEndKind default PeriodEndKind::decodingDone {
            ref :> receive.sliceAudioPort.audioBlock; ref :> receive.decodingPort.periodDecoded; }
        objective { verify 'CL-007-13'; }
    }

    requirement <'CL-043-02'> 'Estimate from the stations heard' {
        subject receive : WsjtRustReceive::Receive;
        doc /* While the station is active, receive MUST estimate how far the shack time is off from
             the stations it hears, anew at each period end of CL-007-13, and, where the estimate is
             evidence and the own decoder runs of the period that ends heard a station, ask the
             shack time for the clock correction that puts it in step with them
             (clockCorrectionRequest, EstimateLimits).
             A station is heard at the moment receive writes the decoded message. An observation is
             a station heard whose SNR is at least minSnrDb, whose DT on the PC clock plus the
             clock correction at the period end is at most maxDTMs either way, and since which at
             most windowSeconds have passed at the period end, exactly windowSeconds included,
             whatever the PC clock and the shack time do. No station heard before the latest period
             end that ended an off period (CL-043-04), whatever receive told there, or before its
             latest source began (CL-007-01), is one.
             A station is its callsign, letter case ignored; its vote is the median of its
             observations' DTs on the PC clock in the window, for an even count the floor of the
             mean of the middle two. The estimate's median is the median of the votes, for an even
             count the floor of the mean of the middle two. The estimate is evidence when it has at
             least minStations votes and the larger of plus (the votes that with the clock
             correction at the period end added are above sideMarginMs) and minus (those that are
             then below -sideMarginMs) is at least sameSidePct percent of all votes. A period end
             without a vote leaves no estimate.
             The estimate at a period end is made from the observations of the windowSeconds before
             it, the stations heard in the period it ends among them.
             The request carries the estimate's median with the opposite sign, so that all stations
             that measure the same ask for the same clock correction. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-043-001'> 'The estimate from stations with known DT' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def StationCount { enum atLeastMinStations; enum fewerThanMinStations; }
        enum def HeardKind {
            enum observations;
            enum withOneNoObservation {
                doc /* minStations stations are heard, and one of them gives no observation: no
                       request. */
            }
            enum beforeOff {
                doc /* Stations enough for evidence are heard, then one off period (CL-043-04) ends,
                       with noEvidence told and no rhythmOff, and then fewer than minStations are
                       heard, the clock correction unchanged throughout: no request at the period
                       end after them. */
            }
            enum noneInPeriod {
                doc /* Stations enough for evidence are heard only in periods that then become
                       transmit periods (CL-061-04), and none in the period after them: no request
                       at its period end. One of them is heard again in the next period: a request
                       at that period's end. */
            }
            enum beforeSource {
                doc /* As beforeOff, but instead of the off period the slice audio is lost and comes
                       back. */
            }
        }
        enum def VoteSide { enum mixed; enum allLater; enum allEarlier; enum withinMargin; }
        enum def PerStation { enum severalObservations; enum oneObservation; }
        in stationCount : StationCount default StationCount::atLeastMinStations {
            ref :> receive.sliceAudioPort.audioBlock; }
        in heardKind : HeardKind default HeardKind::observations {
            ref :> receive.sliceAudioPort.audioBlock; ref :> receive.sliceAudioPort.audioReady;
            ref :> receive.onAir; ref :> receive.receiveShackTimePort.bandTiming;
            ref :> receive.receiveShackTimePort.clockCorrection; }
        in side : VoteSide default VoteSide::allLater { ref :> receive.sliceAudioPort.audioBlock; }
        in perStation : PerStation default PerStation::severalObservations {
            ref :> receive.sliceAudioPort.audioBlock; }
        in correctionInForce : Boolean default false {
            doc /* The clock correction in force is not 0 while the stations are heard: the request
                   carries the whole clock correction, not the difference from the one in force. */
            ref :> receive.receiveShackTimePort.clockCorrection; }
        objective { verify 'CL-043-02'; }
    }

    requirement <'CL-043-04'> 'The timing of the band told and coarsely corrected' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST tell the shack time what it has found of the timing of the transmissions
             on its station's band (bandTiming, TimingEvidence), and, when they are not decoded
             because the PC clock is far off, find their rhythm and ask the shack time for a coarse
             clock correction that puts the period starts on it (CoarseRule).
             At each period end (CL-007-13) receive looks in that period's audio for the rhythm's
             period start: the moment at which the period of the transmissions in that audio
             starts, their start less the nominal start of the OperatingMode
             (OperatingModeFigures). It finds it, within foundWithinMs of the stations' period
             start, whole periods apart not counted, for every arrangement of the transmissions with
             which the audio meets all of these:
             - it has no gap between the first and the last sample receive took of it, and its noise
               is made as CL-007-06 makes it, of any seed, at a standard deviation from the first to
               the last of NoTransmissionCorpus::noiseStdDevs;
             - it holds the part asked of at least one transmission: at least ft8MinPartMs or
               ft4MinPartMs, but where receive did not take the sample at place 0 of the period, or
               the audio ends before the place of the period's last decoder run, at least 10 s in
               FT8 and 4 s in FT4;
             - no transmission of which it holds less than the part asked is more than 10 dB above
               the strongest one of which it holds it;
             - all transmissions in it are of that OperatingMode;
             - each of them, also one with a shorter part, is at or above the strong level of
               DecodeQuality (ft8StrongSnrDb, ft4StrongSnrDb), and at most 40 dB above it, also
               where the audio is cut off at full scale;
             - each starts at a DT from the first to the last of DecodeQuality::levelDTS against
               that one period start, whole periods apart not counted;
             - each has its lowest tone from AudioRange::lowHz to AudioRange::highHz, both
               included, also while activityInForce is hound;
             - each has its beginning or its end in that audio;
             - no two of them overlap both in time and in frequency, each ft8BandwidthHz or
               ft4BandwidthHz (OperatingModeFigures) wide from its lowest tone up.
             A transmission that cannot be decoded, its CRC wrong under a valid code (CL-007-07),
             counts here like any other. It finds none in silence, and none in noise alone, made as
             the list says. One exception holds for audio that meets the list and for noise alone:
             the noise or the messages of a single period can still make it find another one or
             none, and in noise alone one; how often is not promised. A failure that stays with
             other noise and other messages is no such exception. In any other audio, a carrier
             among it, it may find one or none.
             The rhythm's period start on the PC clock is the one found in the period's audio less
             the clock correction receive used for the period's first sample. The rhythm's
             distance at a period end is that start plus the clock correction at the period end,
             less the shack time's period start, the nearer way round: at most half a period
             either way, and at exactly half a period either sign is right.
             The bound is that of the OperatingMode (DecoderWindow). A period is undecoded when the
             rhythm's period start was found in its audio and its own decoder runs decoded no
             station (CL-007-13); an undecoded period is off when the rhythm's distance at its
             period end is beyond the bound either way.
             A series stands at a period end when the last undecodedPeriods period ends, the present
             one among them, end undecoded periods of one period length, and the rhythm's period
             starts of those periods on the PC clock lie within agreeWithinMs of one another, whole
             periods apart not counted. A transmit period, a new source, another band or a change of
             the clock correction does not by itself break a series.
             Receive tells stationDecoded at once with each station decoded, and at the period end
             of each period whose own decoder runs decoded one, also where the rhythm's distance is
             beyond the bound. It tells rhythmOff at each period end at which a series stands whose
             periods are all off, whatever coarse request receive has made. It tells noEvidence at
             every other period end, and when its source ends (CL-007-01). The end of a transmit
             period tells nothing. At a period end it tells this before it asks for a clock
             correction, here or by CL-043-02.
             A coarse request is due at a period end at which a series stands and the rhythm's
             distance there is beyond the bound less foundWithinMs, also where it is within the
             bound, when none of the series' period ends came before receive's latest coarse request
             or with it. The coarse request (clockCorrectionRequest) carries the clock correction at
             the period end less that distance. */
        require 'CL-043-02' { in :>> receive = receive; }
        @LeftOpen {
            what = "how receive finds the rhythm's period start in a period's audio; the limit: it "
                + "finds it where and as near as 'CL-043-04' states";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-043-006'> 'The timing told and the coarse request' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def BandBefore {
            enum undecodedSignals {
                doc /* The PC clock is off by about half a period and stations transmit in both
                       parities: in each of the undecodedPeriods every transmission is cut, and the
                       longest part has at least ft8MinPartMs or ft4MinPartMs. noEvidence at each of
                       those period ends but the last, and at the last rhythmOff and then a coarse
                       request; its clock correction is compared with whole periods not counted,
                       since either sign is right there. */
            }
            enum noTransmissions { doc /* noEvidence at each period end, and no request. */ }
            enum withinBound {
                doc /* As undecodedSignals, but the PC clock is off by 1.5 s in FT8 and by 0 in FT4,
                       and the transmissions have a wrong CRC under a valid code (CL-007-07), so
                       that none is decoded: noEvidence at each of those period ends, and no
                       request; its runs: stationOperatingMode ft8, and stationOperatingMode ft4.
                       */
            }
            enum nearBound {
                doc /* As undecodedSignals, but the PC clock is off by just more than the bound, and
                       the transmissions are those of withinBound: noEvidence at each of those
                       period ends but the last, and a coarse request at the last, whether rhythmOff
                       or noEvidence is told there. */
            }
            enum betweenBounds {
                doc /* As undecodedSignals, but the PC clock is off so that the transmissions come
                       2 s earlier than the shack time, beyond the bound of FT4 and within that of
                       FT8, and they are those of withinBound: rhythmOff at the last of those period
                       ends only, and then a coarse request. Its clock correction is the one in
                       force plus 2 s, to within foundWithinMs; its run: stationOperatingMode ft4.
                       */
            }
            enum heardThenClockMoved {
                doc /* Stations are heard, and their estimate is evidence; then the PC clock is
                       moved ahead by 3.2 s: no rhythmOff before the last of the undecodedPeriods
                       undecoded period ends, and there rhythmOff and then a coarse request. Its
                       clock correction is the one in force less 3.2 s, to within foundWithinMs: a
                       negative one. */
            }
            enum fewerPeriods {
                doc /* As undecodedSignals, but one period fewer: noEvidence at each period end,
                       never rhythmOff, and no request. */
            }
            enum notAgreeing {
                doc /* As undecodedSignals, each period off, but their rhythms further than
                       agreeWithinMs apart: noEvidence at each period end, never rhythmOff, and no
                       request. */
            }
            enum periodLengthChanged {
                doc /* As undecodedSignals, but the PC clock is off by 4 s throughout, and after
                       half of the undecodedPeriods the OperatingMode changes from FT8 to FT4 and
                       the stations transmit in the new one. So every period is undecoded and off,
                       by 4 s in FT8 and by 3.5 s the other way in FT4, and the rhythms agree on the
                       PC clock, whole FT4 periods apart not counted: only the period length
                       differs. noEvidence at each period end and at the change, never rhythmOff,
                       and no request; its run: stationOperatingMode ft8. */
            }
            enum decodedBetween {
                doc /* As undecodedSignals, but with one more period before the last of them, in
                       which a station is decoded: stationDecoded for that one, noEvidence at the
                       period end of each of the others, never rhythmOff, and no request. */
            }
            enum silentEverySecond {
                doc /* As undecodedSignals, but in every second period only, until undecodedPeriods
                       periods had those transmissions; the audio of each period between holds no
                       part of a transmission: noEvidence at each period end, never rhythmOff, and
                       no request. */
            }
            enum silentAfterOff {
                doc /* As undecodedSignals, then no transmissions: rhythmOff once, with the one
                       coarse request, then noEvidence at each period end, and no further request.
                       */
            }
            enum silentAfterDecoded {
                doc /* One station is decoded in a period, then no transmissions: stationDecoded at
                       once and at that period's end, noEvidence at the next period end, and no
                       request. */
            }
            enum transmitAfterDecoded {
                doc /* As silentAfterDecoded, but the period in which the station is decoded then
                       becomes a transmit period (CL-061-04): stationDecoded at once, nothing at
                       that period's end, noEvidence at the next period end, and no request. */
            }
            enum freeTextAfterOff {
                doc /* As undecodedSignals, then a station in step with the shack time transmits
                       free text: rhythmOff once, with the one coarse request, then stationDecoded
                       at once with its message and at the period end, and no further request. */
            }
            enum decodedAmongOff {
                doc /* In each of undecodedPeriods periods one station is decoded, and other,
                       stronger transmissions are off by more than the bound: stationDecoded at once
                       and at each of those period ends, never rhythmOff, and no coarse request. */
            }
            enum correctedByOtherStation {
                doc /* As undecodedSignals, but another station's request moves the clock correction
                       to the rhythm before the last of those period ends: noEvidence at each of
                       them, the last one included, and no request. */
            }
            enum movedOffByOtherStation {
                doc /* As withinBound, every transmission at DT 0 against a period start 1.5 s later
                       than the shack time's, but after half of the undecodedPeriods another
                       station's request moves the clock correction by +2 s, more than
                       agreeWithinMs, so that this period start is 3.5 s later from then on:
                       noEvidence at each of those period ends, never rhythmOff, and a coarse
                       request at the last. Its clock correction is the one in force less 3.5 s, to
                       within foundWithinMs; its run: stationOperatingMode ft8. */
            }
        }
        enum def AfterCoarse {
            enum nothingAfter;
            enum stationDecoded {
                doc /* stationDecoded at once with the first station decoded; its runs: bandBefore
                       undecodedSignals, and bandBefore heardThenClockMoved. */
            }
            enum rhythmWithin {
                doc /* The shack time takes the request, and the transmissions are those of
                       withinBound: noEvidence at the first period end; its runs: bandBefore
                       undecodedSignals, and bandBefore heardThenClockMoved. */
            }
            enum stillUndecoded {
                doc /* The shack time does not take the request, and the transmissions go on as
                       before: rhythmOff at each of the next undecodedPeriods period ends, and the
                       next coarse request at the last of them; its run: bandBefore
                       undecodedSignals. */
            }
        }
        enum def SourceEnd {
            enum noSourceEnd;
            enum audioLostAtEnd {
                doc /* After what the other factors name, the slice audio is lost, which ends the
                       source: noEvidence at once, after rhythmOff and after stationDecoded; its
                       runs: afterCoarse nothingAfter, and afterCoarse stationDecoded. */
            }
            enum audioBackSilent {
                doc /* As audioLostAtEnd, but the audio is lost before the decoding of that
                       station's period is done, and comes back without transmissions: noEvidence
                       also at each period end after it; its run: afterCoarse stationDecoded. */
            }
        }
        in bandBefore : BandBefore default BandBefore::undecodedSignals {
            ref :> receive.sliceAudioPort.audioBlock; ref :> receive.onAir;
            ref :> receive.operatingMode;
            ref :> receive.receiveShackTimePort.clockCorrection;
            ref :> receive.receiveShackTimePort.bandTiming;
            ref :> receive.receiveShackTimePort.clockCorrectionRequest; }
        in afterCoarse : AfterCoarse default AfterCoarse::nothingAfter {
            ref :> receive.sliceAudioPort.audioBlock;
                ref :> receive.receiveShackTimePort.clockCorrection; }
        in sourceEnd : SourceEnd default SourceEnd::noSourceEnd {
            ref :> receive.sliceAudioPort.audioReady; ref :> receive.sliceAudioPort.audioBlock; }
        in stationOperatingMode : OperatingMode default OperatingMode::ft8 {
            ref :> receive.operatingMode; }
        assert constraint afterARequestOnly {
            afterCoarse != AfterCoarse::nothingAfter
                implies bandBefore == BandBefore::undecodedSignals
                    or bandBefore == BandBefore::heardThenClockMoved
                    or bandBefore == BandBefore::nearBound
                    or (bandBefore == BandBefore::betweenBounds
                        and stationOperatingMode == OperatingMode::ft4) }
        objective { verify 'CL-043-04'; }
    }

    requirement <'CL-007-17'> 'Decoded messages marked for Rx Frequency' {
        subject receive : WsjtRustReceive::Receive;
        doc /* Receive MUST mark each decoded message it gives that Rx Frequency shows
             (forRxFrequency): every message of at least two words within 10 Hz of the Rx offset,
             every message addressed to the shack's callsign anywhere in the passband, and every
             message that carries the shack's callsign followed by the callsign of the QSO's other
             station; while activityInForce is hound none for its offset alone.
             The words of a message are what its spaces separate. A message is addressed to the
             shack's callsign when it has at least two words and its first callsign is the shack's
             callsign (settingsPort.callsign); a compound callsign of the shack counts there only
             as written in full. The offset of a message is its frequency, the Rx offset is
             rxOffset when the message comes (CL-007-05), each rounded to the nearest whole Hz, a
             half away from zero; 10 Hz apart is within.
             A message carries the shack's callsign followed by the other station's
             (aPrioriContext.otherCallsign, absent with no QSO) when its text, the brackets of a
             hashed callsign left out, contains anywhere the base of the shack's callsign
             ('CL-039-28'), one space and the other station's callsign.
             The band picture gives Rx Frequency the marked messages ('CL-008-03'). */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: DecodeOutputPlan.cpp, decideRouting";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-007-018'> 'Each place of a message marked or not' {
        subject receive : WsjtRustReceive::Receive;
        @CaseLevel { level = 1; }
        enum def MessagePlace {
            enum nearRxOffset {
                doc /* Two words or more, exactly 10 Hz from the Rx offset, neither callsign the
                       shack's: marked, but not under the hound. */
            }
            enum oneWordAtRxOffset { doc /* Not marked. */ }
            enum toShackElsewhere {
                doc /* Marked under every activity; its runs: underHound false, and underHound
                       true. */
            }
            enum shackAndOtherCallsign {
                doc /* Away from the Rx offset, the base of the shack's compound callsign, one
                       space and the other station's callsign: marked under every activity; its
                       runs: underHound false, and underHound true. */
            }
            enum compoundShackCallsign {
                doc /* Away from the Rx offset, the first callsign only the base of the shack's
                       compound callsign, the next not the QSO's other station: not marked. */
            }
            enum otherElsewhere { doc /* Not marked. */ }
        }
        in messagePlace : MessagePlace default MessagePlace::nearRxOffset {
            ref :> receive.decodingPort.decodedMessage; ref :> receive.rxOffset;
            ref :> receive.qsoReceivePort.aPrioriContext; ref :> receive.settingsPort.callsign; }
        in underHound : Boolean default false { ref :> receive.activityInForce; }
        objective { verify 'CL-007-17'; }
    }
}
