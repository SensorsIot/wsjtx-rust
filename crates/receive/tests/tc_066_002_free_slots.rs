//! TC-066-002: the free slots, built from the detailed spectrum rows and the decoded stations of
//! the counted periods (CL-065-01).
//!
//! Each build is compared offset by offset with the rule computed here from the words of CL-065-01
//! (common/spectrum.rs), from the same audio. A block of 100 ms is taken 30 ms after its last
//! sample, so the build at a period start is made before the last block of the period is taken.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::signal::*;
use common::spectrum::{judge, Rows, ROW, TRANSFORM};
use common::*;
use wstx_receive::free_slot_limits::{HIGHEST_FREE_LEVEL_DB, PERIODS_PER_PARITY};
use wstx_receive::DecoderPoint::{BeforeEnd, Begun, MessageGiven};
use wstx_receive::FT8DecoderRun::{Final, First};
use wstx_receive::OperatingMode::{self, Ft4, Ft8};
use wstx_receive::PeriodParity::{self, Even, Odd};
use wstx_receive::{APrioriContext, FreeSlotStatus};

/// The levels of the rows of one period.
type PeriodRows = Vec<Vec<u8>>;

/// A Bench and all the slice audio it has been given.
struct Band {
    b: Bench,
    audio: Vec<f32>,
    /// The shack time of the first sample, as the latest set back leaves it.
    start_ms: i64,
    /// The first sample after the latest break.
    from: usize,
}

impl Band {
    fn at(start_ms: i64, set: impl FnOnce(&mut World)) -> Band {
        let mut b = Bench::with(set);
        b.start_audio_at(start_ms);
        Band {
            b,
            audio: Vec::new(),
            start_ms,
            from: 0,
        }
    }

    fn new(set: impl FnOnce(&mut World)) -> Band {
        Band::at(T0, set)
    }

    fn mode(&self) -> OperatingMode {
        self.b.world.borrow().mode
    }

    fn feed(&mut self, audio: &[f32]) {
        self.audio.extend(audio);
        self.b.feed(audio);
    }

    /// Feeds whole periods of noise, each with these signals.
    fn periods(&mut self, periods: &[&[Signal]]) {
        for signals in periods {
            let seed = 40 + self.audio.len() as u64;
            self.feed(&period(self.mode(), signals, seed));
        }
    }

    /// The PC clock is set back by this much; the slice audio runs on.
    fn set_back(&mut self, ms: i64) {
        self.b.move_pc_clock(-ms);
        self.start_ms -= ms;
        self.from = self.audio.len();
    }

    /// The rows of a period that are finished once this many samples are taken.
    fn rows(&self, period_start_ms: i64, taken: usize) -> PeriodRows {
        let reference = Rows::new();
        let period = period_start_ms..period_start_ms + period_ms(self.mode());
        (self.from.div_ceil(ROW)..)
            .map(|n| n * ROW)
            .take_while(|first| first + TRANSFORM <= taken)
            .filter(|first| {
                let middle = self.start_ms + ms_of_samples((first + ROW / 2) as i64);
                period.contains(&middle)
            })
            .map(|first| reference.levels(&self.audio, first))
            .collect()
    }

    /// The rows of a period finished by now.
    fn rows_now(&self, period_start_ms: i64) -> PeriodRows {
        self.rows(period_start_ms, self.audio.len())
    }

    #[track_caller]
    fn status(&self) -> FreeSlotStatus {
        let status = self.b.receive.free_slot_status().cloned();
        status.expect("a build has been made")
    }

    /// The latest build judges this parity by these periods and the stations at these frequencies.
    #[track_caller]
    fn assert_build(&self, parity: PeriodParity, counted: &[PeriodRows], stations: &[f64]) {
        let status = self.status();
        assert_eq!(
            (status.operating_mode, status.judged_parity),
            (self.mode(), parity)
        );
        let expected = judge(self.mode(), counted, stations);
        assert!(!expected.undecided, "the test's audio is no test");
        assert_eq!(status.grid_offsets.len(), expected.offsets.len());
        let offsets = status.grid_offsets.iter().zip(&expected.offsets);
        for ((given, expected), unsure) in offsets.zip(&expected.unsure) {
            if *unsure {
                let level = expected.level_db.unwrap();
                assert_eq!(given.tx_offset_hz, expected.tx_offset_hz);
                assert_eq!(given.decoded, expected.decoded);
                assert!((given.level_db.unwrap() - level).abs() <= 1, "{given:?}");
            } else {
                assert_eq!(given, expected);
            }
        }
        let slots: Vec<(i64, i64)> = status.slots.iter().map(|s| (s.lo_hz, s.hi_hz)).collect();
        assert_eq!(slots, expected.slots);
    }

    /// The latest build judges this parity and has no counted period.
    #[track_caller]
    fn assert_none_counted(&self, parity: PeriodParity) {
        self.assert_build(parity, &[], &[]);
        let status = self.status();
        assert_eq!(status.slots, []);
        assert!(status.grid_offsets.iter().all(|o| o.level_db.is_none()));
    }

    /// The frequencies of the decoded messages written.
    fn stations(&self) -> Vec<f64> {
        let messages = self.b.messages().into_iter();
        messages.map(|m| m.frequency_hz).collect()
    }
}

/// A loud signal nobody decodes.
fn undecodable(hz: f64) -> Signal {
    signal("CQ K1ABC FN42", hz).undecodable()
}

/// A station between two offsets of the grid, so that one offset has only its last 2 Hz.
fn station(n: usize) -> Signal {
    let mut station = cq(n);
    station.hz += 242.0;
    station
}

fn in_qso() -> APrioriContext {
    qso_with("K1ABC", Some("FN42"), 1)
}

/// Adds a sine to these samples.
fn add_burst(audio: &mut [f32], hz: f64, amplitude: f64) {
    let mut sine = Mix::silence(audio.len());
    sine.add_sine(hz, amplitude);
    for (x, s) in audio.iter_mut().zip(sine.0) {
        *x += s as f32;
    }
}

// Factor: base run, with the setting flatten on too; from the requirement
// Proves: TC-066-002-P
#[test]
fn quiet_band_is_free_at_every_offset() {
    for flatten in [false, true] {
        let mut a = Band::new(|w| w.flatten = flatten);
        // The odd period's signal does not count while an even period is in progress.
        a.periods(&[&[], &[undecodable(1800.0)]]);
        a.assert_build(Even, &[a.rows_now(T0)], &[]);
        let slots = a.status().slots;
        assert_eq!(
            (slots.len(), slots[0].lo_hz, slots[0].hi_hz),
            (1, 300, 2700)
        );
    }
}

// Factor: stationOperatingMode=ft4
// Proves: TC-066-002-P
#[test]
fn ft4_is_judged_on_its_own_grid_and_signal_width() {
    let mut a = Band::new(|w| w.mode = Ft4);
    a.periods(&[&[station(2)], &[]]);
    let stations = a.stations();
    assert_eq!(stations.len(), 1);
    a.assert_build(Even, &[a.rows_now(T0)], &stations);
}

// Factor: trigger=decodedMessagesWritten, inQSO=true, atOffsets=decodedStation
// Factor: trigger=decodedMessagesWritten, inQSO=true, each of two messages; from the requirement
// Proves: TC-066-002-P
#[test]
fn each_message_of_an_ended_counted_period_is_judged_as_it_is_written() {
    let mut a = Band::new(|w| w.context = in_qso());
    a.periods(&[&[]]);
    // So that the final decoder run has messages of its own: the first is ended by its time
    // limit, and the second is not made.
    a.b.pace.hold(hold(First, Begun));
    a.b.pace.hold(hold(Final, MessageGiven));
    a.b.pace.hold(hold(Final, MessageGiven));
    let stations: Vec<Signal> = (0..5).map(station).collect();
    let audio = period(Ft8, &stations, 41);
    a.feed(&audio[..samples_of_ms(13_700)]);
    a.b.assert_held();
    a.b.release();
    a.feed(&audio[samples_of_ms(13_700)..]);
    a.feed(&noise(2 * BLOCK, 42));
    a.b.assert_held();

    // The build at the period start, before the last block of the period was taken.
    let counted = T0 + 15_000;
    let ended = 2 * period_samples(Ft8);
    let before = a.stations();
    assert!(!before.is_empty());
    a.assert_build(Odd, &[a.rows(counted, ended - BLOCK)], &before);
    a.b.release();
    a.b.assert_held();
    let after = a.stations();
    assert_eq!(after.len(), before.len() + 1);
    a.assert_build(Odd, &[a.rows_now(counted)], &after);

    let offsets = a.status().grid_offsets.into_iter();
    let overlapped = offsets
        .filter(|o| o.decoded && o.level_db.unwrap() <= HIGHEST_FREE_LEVEL_DB)
        .count();
    assert!(overlapped > 0, "an offset not free by its station alone");
}

// Factor: trigger=completePeriod
// Proves: TC-066-002-P
#[test]
fn period_in_progress_counts_once_its_complete_period_decoded_is_given() {
    let mut a = Band::new(|_| ());
    a.b.pace.hold(hold(Final, BeforeEnd));
    let audio = period(Ft8, &[undecodable(1000.0)], 43);
    a.feed(&audio[..place(Final)]);
    a.b.assert_held();
    a.assert_none_counted(Even);
    a.b.release();
    assert!(a.b.periods()[0].complete);
    a.assert_build(Even, &[a.rows(T0, place(Final))], &[]);
}

// Factor: trigger=qsoStartsOrEnds
// Proves: TC-066-002-P
#[test]
fn start_and_end_of_a_qso_or_a_cq_change_the_judged_parity_at_once() {
    let cq_called = APrioriContext {
        qso_active: true,
        ..no_qso()
    };
    let mut a = Band::new(|w| w.own_parity = Odd);
    a.periods(&[&[undecodable(1000.0)]]);
    a.feed(&noise(samples_of_ms(5000), 44));
    for active in [in_qso(), cq_called] {
        a.assert_none_counted(Odd);
        a.b.context(active);
        a.assert_build(Even, &[a.rows_now(T0)], &[]);
        a.b.context(no_qso());
    }
    a.assert_none_counted(Odd);
}

// Factor: trigger=ownParityChanged, inQSO=true
// Proves: TC-066-002-P
#[test]
fn change_of_the_own_parity_in_a_qso_judges_the_other_parity_at_once() {
    let mut a = Band::new(|w| {
        w.own_parity = Odd;
        w.context = in_qso();
    });
    a.periods(&[&[undecodable(1000.0)], &[undecodable(1800.0)]]);
    a.feed(&noise(samples_of_ms(1000), 45));
    a.assert_build(Even, &[a.rows_now(T0)], &[]);
    a.b.own_parity(Even);
    a.assert_build(Odd, &[a.rows_now(T0 + 15_000)], &[]);
}

// Factor: trigger=sourceModeOrBand, countedPeriods=noneCounted
// Proves: TC-066-002-P
#[test]
fn new_source_mode_or_band_starts_empty_at_once() {
    type Change = fn(&mut Band);
    let changes: [(&str, Change); 3] = [
        ("source", |a| {
            a.b.begin_new_start();
            a.feed(&noise(BLOCK, 46));
        }),
        ("mode", |a| a.b.mode(Ft4)),
        ("dial frequency", |a| a.b.dial(Some(DIAL_2))),
    ];
    for (name, change) in changes {
        let mut a = Band::new(|_| ());
        a.periods(&[&[], &[]]);
        a.feed(&noise(samples_of_ms(1000), 47));
        assert!(!a.status().slots.is_empty(), "before the change: {name}");
        change(&mut a);
        // T0 + 31 s lies in an even period of FT8 and of FT4.
        a.assert_none_counted(Even);
    }
}

// Factor: readiness=false
// Proves: TC-066-002-N
#[test]
fn free_slots_are_absent_until_the_first_build_after_receive_was_not_ready() {
    let mut a = Band::new(|_| ());
    a.periods(&[&[], &[]]);
    assert!(a.b.receive.free_slot_status().is_some());
    a.b.lose_audio();
    assert_eq!(a.b.receive.free_slot_status(), None);
    a.b.wait(40_000);
    assert_eq!(
        a.b.receive.free_slot_status(),
        None,
        "a period start builds nothing"
    );
    a.b.start_audio_at(T0 + 90_000);
    a.feed(&noise(BLOCK, 48));
    a.assert_none_counted(Even);
}

/// Two received periods and a second of the third, and then the slice audio is lost.
fn lost_after_two_periods(set: impl FnOnce(&mut World)) -> Band {
    let mut a = Band::new(set);
    a.periods(&[&[], &[]]);
    a.feed(&noise(samples_of_ms(1000), 64));
    assert!(!a.status().slots.is_empty(), "before the loss");
    a.b.lose_audio();
    a
}

// Factor: readiness=false, countedPeriods=noneCounted, a period start after the audio is ready
// again and before its first block; from the requirement
// Proves: TC-066-002-N
#[test]
fn period_start_before_the_first_block_counts_no_period_from_before_the_loss() {
    // The audio is ready again in the same period, or after a period start.
    for (lost_ms, next_start, parity) in [(0, T0 + 45_000, Odd), (15_000, T0 + 60_000, Even)] {
        let mut a = lost_after_two_periods(|_| ());
        a.b.wait(lost_ms);
        a.b.start_audio();
        a.b.wait_until(next_start);
        a.assert_none_counted(parity);
    }
}

// Factor: trigger=qsoStartsOrEnds, readiness=false, inQSO=true, countedPeriods=noneCounted, the
// QSO starts after the audio is ready again and before its first block; from the requirement
// Proves: TC-066-002-N
#[test]
fn qso_start_before_the_first_block_counts_no_period_from_before_the_loss() {
    let mut a = lost_after_two_periods(|w| w.own_parity = Odd);
    a.b.start_audio();
    a.b.context(in_qso());
    a.assert_none_counted(Even);
}

// Factor: trigger=sourceModeOrBand, readiness=false, countedPeriods=noneCounted, the OperatingMode
// changes while the audio is not ready; from the requirement
// Proves: TC-066-002-E
#[test]
fn mode_changed_without_audio_is_the_mode_of_the_first_build() {
    let mut a = Band {
        b: Bench::new(),
        audio: Vec::new(),
        start_ms: T0,
        from: 0,
    };
    a.b.mode(Ft4);
    assert_eq!(a.b.receive.free_slot_status(), None, "not ready");
    a.b.start_audio();
    // A period start of FT4 and none of FT8.
    a.b.wait_until(T0 + period_ms(Ft4));
    a.assert_none_counted(Odd);
}

// Factor: trigger=sourceModeOrBand, countedPeriods=noneCounted, the OperatingMode changes after
// the audio is ready and before its first block; from the requirement
// Proves: TC-066-002-E
#[test]
fn mode_changed_before_the_first_block_builds_at_once() {
    let mut a = Band::new(|_| ());
    a.b.wait(1000);
    a.b.mode(Ft4);
    a.assert_none_counted(Even);
}

// Factor: inQSO=true
// Proves: TC-066-002-P
#[test]
fn period_the_other_station_transmits_in_is_judged_at_each_period_start() {
    let mut a = Band::new(|w| {
        w.own_parity = Odd;
        w.context = in_qso();
    });
    a.periods(&[&[undecodable(1000.0)]]);
    // An odd period is in progress.
    let before_the_last_block = a.audio.len() - BLOCK;
    a.assert_build(Even, &[a.rows(T0, before_the_last_block)], &[]);
    a.periods(&[&[undecodable(1800.0)]]);
    a.assert_build(Even, &[a.rows_now(T0)], &[]);
}

// Factor: countedPeriods=noneCounted
// Proves: TC-066-002-N
#[test]
fn offset_without_a_counted_period_has_no_level_and_is_not_free() {
    let mut a = Band::new(|_| ());
    a.periods(&[&[]]);
    a.assert_none_counted(Odd);
}

// Factor: countedPeriods=gapLeft, a period the station transmitted in, and one not received
// Proves: TC-066-002-N
#[test]
fn period_not_received_leaves_a_gap_no_older_period_fills() {
    for transmitted in [true, false] {
        let mut a = Band::new(|w| w.mode = Ft4);
        let period = period_samples(Ft4);
        // Each even period has a signal at a place of its own; one more than count is received.
        let even: Vec<i64> = (0..=PERIODS_PER_PARITY as i64)
            .map(|n| T0 + 2 * n * period_ms(Ft4))
            .collect();
        for (n, start) in even.iter().enumerate() {
            if n == 2 {
                assert_eq!(a.b.shack_time_ms() / 1000, start / 1000);
                if transmitted {
                    a.b.transmit();
                    a.feed(&vec![0.0; period - BLOCK]);
                    a.b.on_air(false);
                    a.feed(&[0.0; BLOCK]);
                } else {
                    a.b.miss(period);
                    a.audio.extend(vec![0.0; period]);
                }
            } else {
                a.periods(&[&[undecodable(500.0 + 400.0 * n as f64)]]);
            }
            a.periods(&[&[]]);
        }
        let counted = [1, 3, 4].map(|n: usize| a.rows_now(even[n]));
        a.assert_build(Even, &counted, &[]);
    }
}

// Factor: atOffsets=signalNotDecoded
// Proves: TC-066-002-N
#[test]
fn signal_not_decoded_is_not_free_by_its_level() {
    let mut a = Band::new(|_| ());
    a.periods(&[&[undecodable(1000.0)], &[]]);
    assert_eq!(a.stations(), Vec::<f64>::new());
    a.assert_build(Even, &[a.rows_now(T0)], &[]);
    let offsets = a.status().grid_offsets;
    let on_it = offsets.iter().find(|o| o.tx_offset_hz == 1000).unwrap();
    assert!(on_it.level_db.unwrap() > HIGHEST_FREE_LEVEL_DB && !on_it.decoded);
}

// Factor: atOffsets=decodedStation
// Proves: TC-066-002-N
#[test]
fn offset_a_decoded_station_overlaps_a_little_is_not_free() {
    let mut a = Band::new(|_| ());
    let heard = station(1);
    a.periods(&[std::slice::from_ref(&heard), &[]]);
    let stations = a.stations();
    assert_eq!(stations.len(), 1);
    a.assert_build(Even, &[a.rows_now(T0)], &stations);
    // The station at x2 Hz reaches 2 Hz into the offset 48 Hz above it.
    let status = a.status();
    let offset = heard.hz as i64 + 48;
    let grid = &status.grid_offsets;
    let overlapped = grid.iter().find(|o| o.tx_offset_hz == offset).unwrap();
    assert!(overlapped.level_db.unwrap() <= HIGHEST_FREE_LEVEL_DB && overlapped.decoded);
    let free = |s: &wstx_receive::FreeSlot| s.lo_hz <= offset && offset + 50 <= s.hi_hz;
    assert!(!status.slots.iter().any(free));
}

// Factor: atOffsets=signalNotDecoded, levels of 1 and of 2 beside each other; from the requirement
// Proves: TC-066-002-E
#[test]
fn touching_slots_stay_apart_and_overlapping_ones_join() {
    let mut a = Band::new(|_| ());
    let weak = signal("CQ DL1ABC JO62", 1000.0).snr(-18.0).undecodable();
    a.feed(&period(Ft8, &[weak], 6));
    a.periods(&[&[]]);
    a.assert_build(Even, &[a.rows_now(T0)], &[]);
    let status = a.status();
    let touch = status.slots.windows(2).any(|s| s[0].hi_hz == s[1].lo_hz);
    assert!(touch, "{:?}", status.slots);
    for level in [HIGHEST_FREE_LEVEL_DB, HIGHEST_FREE_LEVEL_DB + 1] {
        let levels = status.grid_offsets.iter().map(|o| o.level_db);
        assert!(levels.into_iter().any(|l| l == Some(level)), "{level} dB");
    }
}

// Factor: atOffsets=signalNotDecoded, a signal in a part of the period; from the requirement
// Proves: TC-066-002-E
#[test]
fn rows_of_unequal_level_are_read_by_their_mean_power() {
    let mut a = Band::new(|w| w.mode = Ft4);
    let mut audio = period(Ft4, &[], 49);
    add_burst(&mut audio[..samples_of_ms(1500)], 1200.0, 0.02);
    a.feed(&audio);
    a.periods(&[&[]]);
    a.assert_build(Even, &[a.rows_now(T0)], &[]);
}

// Factor: atOffsets=signalNotDecoded, the signal is decoded and its from is the shack's callsign;
// from the requirement
// Proves: TC-066-002-E
#[test]
fn own_transmission_heard_is_no_decoded_station() {
    let mut a = Band::new(|_| ());
    let own = format!("CQ {SHACK} JN47");
    a.periods(&[&[signal(&own, 1042.0)], &[]]);
    assert_eq!(a.b.texts(), [own]);
    a.assert_build(Even, &[a.rows_now(T0)], &[]);
}

// Factor: inQSO=true, a row of the ended period is finished after the period start; from the
// requirement
// Proves: TC-066-002-E
#[test]
fn row_finished_after_the_period_start_is_read_by_the_next_build() {
    let mut a = Band::new(|w| {
        w.own_parity = Odd;
        w.context = in_qso();
    });
    let mut audio = period(Ft8, &[], 50);
    add_burst(&mut audio[samples_of_ms(14_750)..], 1200.0, 0.1);
    a.feed(&audio);
    let at_the_start = a.rows(T0, audio.len() - BLOCK);
    a.assert_build(Even, std::slice::from_ref(&at_the_start), &[]);
    a.feed(&noise(samples_of_ms(1000), 51));
    a.b.context(no_qso());
    a.b.context(in_qso());
    let all = a.rows_now(T0);
    assert!(all.len() > at_the_start.len());
    a.assert_build(Even, &[all], &[]);
}

// Factor: inQSO=true, the station transmits in the next period, and the last row of the received
// period is finished on the air; from the requirement
// Proves: TC-066-002-E
#[test]
fn loud_last_row_marked_as_of_a_transmit_period_is_never_read() {
    let mut a = Band::new(|w| {
        w.own_parity = Odd;
        w.context = in_qso();
    });
    let mut audio = period(Ft8, &[], 52);
    // In the last row only: the one before it is formed from samples up to 179296.
    add_burst(&mut audio[179_400..], 1200.0, 0.2);
    a.feed(&audio);
    a.b.transmit();
    a.feed(&noise(samples_of_ms(1000), 53));
    let last = a.b.detailed_rows();
    let last = last.iter().rfind(|r| r.period_start_ms == T0).unwrap();
    assert!(last.transmit_period);
    a.b.context(no_qso());
    a.b.context(in_qso());
    let mut rows = a.rows_now(T0);
    rows.pop();
    a.assert_build(Even, &[rows], &[]);
}

// Factor: countedPeriods=noneCounted, the source starts exactly at the period start or 1 ms after
// it; from the requirement
// Proves: TC-066-002-E
#[test]
fn period_counts_when_it_starts_at_the_start_of_the_source() {
    for (after_ms, counts) in [(0, true), (1, false)] {
        let mut a = Band::at(T0 + after_ms, |w| w.mode = Ft4);
        a.feed(&noise(
            2 * period_samples(Ft4) - samples_of_ms(after_ms),
            54,
        ));
        a.feed(&noise(BLOCK, 55));
        if counts {
            a.assert_build(Even, &[a.rows_now(T0)], &[]);
        } else {
            a.assert_none_counted(Even);
        }
    }
}

// Factor: countedPeriods=noneCounted, the station has no dial frequency at first; from the
// requirement
// Proves: TC-066-002-E
#[test]
fn no_period_counts_that_starts_before_the_first_dial_frequency() {
    let mut a = Band::new(|w| {
        w.mode = Ft4;
        w.dial = None;
    });
    let period = period_ms(Ft4);
    a.periods(&[&[], &[]]);
    a.assert_none_counted(Even);
    a.feed(&noise(BLOCK, 56));
    a.b.dial(Some(DIAL));
    a.assert_none_counted(Even);
    a.feed(&noise(2 * period_samples(Ft4) - BLOCK, 57));
    a.assert_none_counted(Even);
    a.periods(&[&[], &[]]);
    a.assert_build(Even, &[a.rows_now(T0 + 4 * period)], &[]);
    // An absence by itself is no change.
    a.b.dial(None);
    a.b.dial(Some(DIAL));
    a.assert_build(Even, &[a.rows_now(T0 + 4 * period)], &[]);
}

// Factor: countedPeriods=noneCounted, a change of the dial frequency just after the period start,
// and then a correction of the shack time back across it; from the requirement
// Proves: TC-066-002-E
#[test]
fn later_correction_does_not_move_a_change_of_the_dial_frequency() {
    let mut a = Band::new(|w| w.mode = Ft4);
    a.periods(&[&[], &[]]);
    a.feed(&noise(samples_of_ms(500), 58));
    a.b.dial(Some(DIAL_2));
    a.b.set_clock_correction(-1000);
    // To the start of the even period after this one.
    let left = 2 * period_ms(Ft4) + 1000 - 500;
    a.feed(&noise(samples_of_ms(left), 59));
    assert_eq!(
        a.b.shack_time_ms(),
        T0 + 4 * period_ms(Ft4) + LATENCY_MS as i64
    );
    a.assert_none_counted(Even);
}

// Factor: countedPeriods=noneCounted, the shack time is set back into the period; from the
// requirement
// Proves: TC-066-002-E
#[test]
fn part_of_a_period_that_begins_with_a_set_back_does_not_count() {
    let mut a = Band::new(|w| w.mode = Ft4);
    a.periods(&[&[], &[]]);
    a.feed(&noise(samples_of_ms(2500), 60));
    a.set_back(2 * period_ms(Ft4));
    let rest = period_samples(Ft4) - samples_of_ms(2500);
    a.feed(&noise(rest, 61));
    a.periods(&[&[]]);
    a.assert_none_counted(Even);
}

// Factor: base run, a change of the dial frequency before the shack time is set back; from the
// requirement
// Proves: TC-066-002-E
#[test]
fn change_of_the_dial_frequency_before_a_set_back_lies_before_every_later_period() {
    let mut a = Band::new(|w| w.mode = Ft4);
    a.periods(&[&[], &[]]);
    a.feed(&noise(samples_of_ms(2500), 62));
    a.b.dial(Some(DIAL_2));
    a.set_back(20_000);
    a.feed(&noise(samples_of_ms(2500), 63));
    a.periods(&[&[undecodable(1000.0)], &[]]);
    a.assert_build(Even, &[a.rows_now(T0)], &[]);
}
