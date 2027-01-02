//! A course on the assembled program: OwnStation A over CAT, from what starts it to what is left at
//! its end. The test tells what it expects, step by step; at every step of the clock the `Course`
//! checks all that has happened so far:
//!
//! - The transmitter is keyed only for a tone: keyed shortly before it and released shortly after it
//!   ('CL-008-09', 'CL-009-06'), and each tone lasts to the end of its message ('CL-009-02').
//! - A tone that a halt or a fault ends (`cut_now`, `cut_within`) ends at once, and nothing is sent
//!   after an emergency halt until the operator starts it.
//! - A Tune tone sounds only where the test has the operator tune (`tunes_until`), from the key on
//!   until he switches it off, or where he has the AudioDrive found (`finds_level`), until the
//!   finding ends.
//! - A radio that gives no answer when the tone ends stays keyed; the next link releases it
//!   ('CL-008-09').
//! - What is sent is what the test names (`sends`), each message in the next own period and once.
//! - The shack log has one record for each QSO the test says is logged (`logs`), and no other.
//!
//! A deviation fails the test at the step it comes in; a course that does not reach `ends` fails too.
//!
//! The OtherStations transmit in the even periods and the shack in the odd ones, its own parity at
//! the shack's start ('CL-010-11'), until the test has them change (`others_transmit_in`).

use std::cell::Cell;

use wsjt_rust_qso::{StartCQ, StartRefusal};
use wsjt_rust_radiocontroller::{
    audio_drive, level_finding, link_times, HaltCause, LevelResult, RadioNotReady, SetTxPower,
};
use wsjt_rust_receive::coarse_rule;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{
    contest_table, Activity, Contest, MultiplierRule, OperatingMode, PointsRule, SettingChange,
};
use wsjt_rust_shack::ShackLife;
use wsjt_rust_transmit::{start_window, FindLevel};
use wsjt_rust_ui::{ActAnswer, AnswerItem, ShackAct, StationAct, StationValue, StationValueName};

use super::adif::{adif_records, field, AdifRecord};
use super::program::{
    log_file_of, period_ms, taken, Start, TestProgram, Tone, CALLSIGN, PERIOD_MS, STEP_MS,
};
use super::signal::{self, signal, Signal};

/// Where the OtherStation is heard, unless the test says otherwise.
pub const OTHER_HZ: f64 = 1200.0;
pub const OTHER_SNR_DB: f64 = -5.0;

/// An OtherStation of a course, always at its own place on the band.
#[derive(Debug, Clone, Copy)]
pub struct Other {
    pub callsign: &'static str,
    pub grid: &'static str,
    pub hz: f64,
    pub snr_db: f64,
}

impl Other {
    pub const fn new(callsign: &'static str, grid: &'static str, hz: f64) -> Other {
        Other {
            callsign,
            grid,
            hz,
            snr_db: OTHER_SNR_DB,
        }
    }

    pub fn sends(&self, content: &str) -> Signal {
        signal(content, self.hz).snr(self.snr_db)
    }

    /// His CQ; `directive` is empty or a word with a space after it.
    pub fn cq(&self, directive: &str) -> Signal {
        self.sends(&format!("CQ {directive}{} {}", self.callsign, self.grid))
    }

    /// His message to the shack that ends with this.
    pub fn says(&self, end: &str) -> Signal {
        self.sends(&format!("{CALLSIGN} {} {end}", self.callsign))
    }

    /// He calls the shack with his grid locator.
    pub fn calls(&self) -> Signal {
        self.says(self.grid)
    }
}

/// How long after the last sample the release may come: the sound leaves the radio, which takes
/// 200 ms; then the OwnStation gives the transmitter back, a reading in work ends, and the release
/// goes out, each at most a step, with one for its end.
const RELEASED_WITHIN_MS: f64 = 200.0 + 4.0 * STEP_MS as f64;
/// At once: in the step of the halt or the fault or in the next.
const CUT_WITHIN_MS: i64 = 2 * STEP_MS;

/// A halt or a fault, and how long after it a tone may still sound.
#[derive(Debug)]
struct Cut {
    at_ms: f64,
    within_ms: f64,
}

/// Something that lasts from one act of the test to another, on the PC clock.
#[derive(Debug)]
struct Span {
    from_ms: f64,
    /// None while it lasts.
    to_ms: Option<f64>,
}

impl Span {
    fn holds(&self, ms: f64) -> bool {
        self.from_ms <= ms && self.to_ms.is_none_or(|to| ms <= to)
    }
}

/// How long after the radio answers again the next link is there at the latest: the longest wait
/// and one attempt ('CL-008-04').
const LINKED_WITHIN_MS: i64 = link_times::MAX_RETRY_SECONDS * 1000 + link_times::CONNECT_MAX_MS;

/// Longer than a finding takes that goes up by every step of the AudioDrive.
const FOUND_WITHIN_MS: i64 = 4 * PERIOD_MS;

pub struct Course {
    pub program: TestProgram,
    /// The callsign the shack has, whose log the course checks.
    callsign: String,
    mode: OperatingMode,
    /// The periods in which the OtherStations transmit, 0 even and 1 odd.
    others_parity: i64,
    /// How far the OtherStations' time of day is ahead of the PC clock.
    ahead_ms: i64,
    /// Each time the operator had the Tune on.
    tunes: Vec<Span>,
    /// Each time the operator had the AudioDrive found.
    findings: Vec<Span>,
    /// Each time the radio gave no answer over CAT.
    silences: Vec<Span>,
    /// The messages told, in order.
    told: Vec<String>,
    /// The OtherStations of the QSOs told logged, in order.
    logged: Vec<String>,
    /// The records of the shack log before the course.
    records_before: usize,
    cuts: Vec<Cut>,
    halted: bool,
    over: bool,
}

impl Course {
    /// The program started, in this OperatingMode.
    #[track_caller]
    pub fn start(start: &Start, mode: OperatingMode) -> Course {
        Self::of(TestProgram::start_active(start), mode)
    }

    /// The course of a program that runs with OwnStation A active.
    #[track_caller]
    pub fn of(program: TestProgram, mode: OperatingMode) -> Course {
        if program.operating_mode(A) != Some(mode) {
            let answer = program.set_mode(A, mode);
            assert!(taken(&answer), "the OperatingMode: {answer:?}");
        }
        // As `run_until_it_brings`.
        program.run(STEP_MS);
        program.run_until("the OperatingMode at the radio", |p| is_tuned(p, mode));
        let mut course = Course {
            callsign: program.callsign().expect("the shack's callsign"),
            program,
            mode,
            others_parity: 0,
            ahead_ms: 0,
            tunes: Vec::new(),
            findings: Vec::new(),
            silences: Vec::new(),
            told: Vec::new(),
            logged: Vec::new(),
            records_before: 0,
            cuts: Vec::new(),
            halted: false,
            over: false,
        };
        course.records_before = course.records().len();
        course
    }

    fn now(&self) -> i64 {
        self.program.clock.now()
    }

    /// The time of day of the OtherStations.
    fn on_the_band(&self) -> i64 {
        self.now() + self.ahead_ms
    }

    fn period(&self) -> i64 {
        period_ms(self.mode)
    }

    /// The start of the next period of this parity, 0 even and 1 odd, by the OtherStations' time.
    fn next_period(&self, parity: i64) -> i64 {
        let next = self.on_the_band().div_euclid(self.period()) + 1;
        (next + (next + parity).rem_euclid(2)) * self.period()
    }

    // --- The clock.

    /// The clock goes on by this many ms, everything checked at each step.
    #[track_caller]
    pub fn run(&self, ms: i64) {
        let until = self.now() + ms;
        while self.now() < until {
            self.program.run(STEP_MS.min(until - self.now()));
            self.check();
        }
    }

    /// The clock goes on until `holds`, for `within_ms` at most.
    #[track_caller]
    pub fn run_until(&self, what: &str, within_ms: i64, holds: impl Fn(&TestProgram) -> bool) {
        let limit = self.now() + within_ms;
        while !holds(&self.program) {
            assert!(
                self.now() < limit,
                "{what} did not come within {within_ms} ms"
            );
            self.run(STEP_MS);
        }
    }

    /// The same for what the act just given brings. It looks only after a step of the clock, at
    /// whose end the program's threads are at rest: before, the page and the radio may still be as
    /// they were before the act, and may change between two reads.
    #[track_caller]
    fn run_until_it_brings(
        &self,
        what: &str,
        within_ms: i64,
        holds: impl Fn(&TestProgram) -> bool,
    ) {
        self.run(STEP_MS);
        self.run_until(what, within_ms - STEP_MS, holds);
    }

    // --- The OtherStations.

    /// The OtherStations transmit in the periods of this parity from now on, 0 even and 1 odd, and
    /// what the shack sends to them goes out in the other ones.
    pub fn others_transmit_in(&mut self, parity: i64) {
        self.others_parity = parity;
    }

    /// The parity of the periods in which the shack transmits to the OtherStations.
    pub fn own_parity(&self) -> i64 {
        1 - self.others_parity
    }

    /// An OtherStation sends this in its next period, and the clock goes on until it is
    /// decoded.
    #[track_caller]
    pub fn hears(&self, content: &str) {
        self.hears_all(&[signal(content, OTHER_HZ).snr(OTHER_SNR_DB)]);
    }

    /// The same for several signals of one period.
    #[track_caller]
    pub fn hears_all(&self, signals: &[Signal]) {
        let start = self.next_period(self.others_parity);
        self.program.band.put(start, self.mode, signals);
        let within = start + self.period() - self.on_the_band() + self.off_by();
        for signal in signals {
            let what = format!("{} decoded", signal.text);
            self.run_until(&what, within, |p| {
                p.heard(A, &signal.text)
                    .is_some_and(|m| m.period_start_ms == start)
            });
        }
    }

    /// The same, and the operator acts once all of them are decoded and before the list of their
    /// period comes.
    #[track_caller]
    pub fn hears_all_and_before_the_list(
        &mut self,
        signals: &[Signal],
        acts: impl FnOnce(&mut Course),
    ) {
        let start = self.next_period(self.others_parity);
        self.program.pace.hold_run_end(start);
        self.hears_all(signals);
        acts(self);
        let is_listed = self.program.is_listed(A, start);
        assert!(!is_listed, "inconclusive: the list came before the acts");
        self.program.pace.release_run_end();
    }

    /// The next period of the OtherStations, with these signals in it, is decoded only this long
    /// after the own period behind it has begun. Returns the start of that own period, with the
    /// decoding let go at this moment.
    #[track_caller]
    pub fn decoded_late(&self, signals: &[Signal], late_ms: i64) -> i64 {
        let start = self.next_period(self.others_parity);
        let own_period = start + self.period();
        self.program.pace.hold_run(start);
        self.program.band.put(start, self.mode, signals);
        self.run(own_period + late_ms - self.on_the_band());
        self.program.pace.wait_run_held();
        let is_listed = self.program.is_listed(A, start);
        assert!(!is_listed, "inconclusive: the list came before its time");
        self.program.pace.release_run();
        own_period
    }

    /// The OtherStation calls CQ in its next period, and the clock goes on until the CQ is ranked:
    /// with the list that ranks it Band Activity shows its period and no older one.
    #[track_caller]
    pub fn hears_ranked(&self, other: &Other) {
        let cq = other.cq("");
        self.hears_all(std::slice::from_ref(&cq));
        self.run_until("the CQ ranked", self.period(), |p| {
            p.may_be_called(A, &cq.text)
        });
    }

    /// The PC clock is this far behind the OtherStations from now on.
    pub fn pc_clock_is_behind(&mut self, ms: i64) {
        self.ahead_ms = ms;
        self.program.band.is_ahead(ms);
    }

    /// OtherStations send these in every period, until `holds`; then all of them stop at once.
    #[track_caller]
    pub fn on_the_band_until(
        &self,
        signals: &[Signal],
        what: &str,
        periods: i64,
        holds: impl Fn(&TestProgram) -> bool,
    ) {
        let first = self.on_the_band().div_euclid(self.period()) + 1;
        for period in first..=first + periods {
            let start = period * self.period();
            self.program.band.put(start, self.mode, signals);
        }
        self.run_until(what, (periods + 1) * self.period(), holds);
        self.program.band.falls_quiet();
    }

    /// The report the shack gives in a QSO started on this message, heard before: its SNR with its
    /// sign and two digits ('CL-010-12').
    #[track_caller]
    pub fn report_for(&self, content: &str) -> String {
        let heard = self.program.heard(A, content).expect("heard before");
        format!("{:+03}", heard.snr_db)
    }

    // --- The operator.

    #[track_caller]
    pub fn starts_cq(&mut self) {
        let answer = self.program.station_act(A, StationAct::StartCq(StartCQ));
        assert!(taken(&answer), "StartCQ: {answer:?}");
        self.halted = false;
    }

    /// The operator double-clicks the last message of this content, and the start is taken.
    #[track_caller]
    pub fn double_clicks(&mut self, content: &str) {
        let answer = self.double_click_answer(content);
        assert!(taken(&answer), "the double-click on {content}: {answer:?}");
        self.halted = false;
    }

    /// The answer to a DoubleClick that may be refused.
    #[track_caller]
    pub fn double_click_answer(&self, content: &str) -> ActAnswer {
        let ranked = self.program.ranked(A, content);
        let ranked = ranked.unwrap_or_else(|| panic!("{content} in Band Activity"));
        self.program.double_click(A, ranked)
    }

    /// The DoubleClick on the last message of this content is refused, and the page is told why.
    #[track_caller]
    pub fn double_click_refused(&self, content: &str, reason: StartRefusal) {
        let answer = self.double_click_answer(content);
        let refused = match &answer {
            ActAnswer::Item(item) => match &**item {
                AnswerItem::StartRefused(refused) => Some(refused.reason),
                _ => None,
            },
            _ => None,
        };
        assert_eq!(refused, Some(reason), "{content}: {answer:?}");
    }

    #[track_caller]
    pub fn sets_auto(&mut self, on: bool) {
        let answer = self.program.set_auto(A, on);
        assert!(taken(&answer), "Auto: {answer:?}");
        self.run_until("Auto", self.period(), |p| p.auto_on(A) == on);
        self.halted &= !on;
    }

    /// The operator's Halt QSO: at once there is nothing to send; what is on the air goes on to its
    /// end.
    #[track_caller]
    pub fn halts_qso(&self) {
        let answer = self.program.halt_qso(A);
        assert!(taken(&answer), "Halt QSO: {answer:?}");
        self.run_until("nothing to send", 5 * STEP_MS, has_no_qso);
    }

    /// The input AudioEndpoint goes, so that receive turns not ready, which halts the QSO at once.
    #[track_caller]
    pub fn receive_turns_not_ready(&self) {
        self.program.audio.input_there(false);
        self.run_until_it_brings("nothing to send", 5 * STEP_MS, has_no_qso);
        assert!(!self.program.receive_ready(A), "receive not ready");
    }

    /// The operator asks for an emergency halt: what is on the air ends at once, and `sends` is
    /// refused until he starts something.
    #[track_caller]
    pub fn emergency_halt(&mut self) {
        self.cut_now();
        self.halted = true;
        assert_eq!(self.program.emergency_halt(), ActAnswer::Given, "the halt");
        self.run_until_it_brings("the transmitter off", 5 * STEP_MS, |p| {
            !p.keyed() && !p.on_air(A) && p.halt_cause(A) == Some(HaltCause::OperatorAsked)
        });
        assert_eq!(self.program.message_to_send(A), None);
    }

    /// Now comes a halt or a fault that ends what is on the air at once.
    pub fn cut_now(&mut self) {
        self.cut_within(CUT_WITHIN_MS);
    }

    /// Now comes a fault the shack sees within this many ms, at a reading of the radio for example:
    /// it ends what is on the air by then.
    pub fn cut_within(&mut self, ms: i64) {
        self.cuts.push(Cut {
            at_ms: self.now() as f64,
            within_ms: ms as f64,
        });
    }

    /// A fault has halted the shack, or does so within this many ms: the transmitter goes off, there
    /// is nothing to send, Auto is off, and `sends` is refused until the operator starts something.
    #[track_caller]
    pub fn fault_halts(&mut self, cause: HaltCause, within_ms: i64) {
        self.run_until("the halt by the fault", within_ms, |p| {
            let is_off = !p.on_air(A) && !p.auto_on(A);
            is_off && p.message_to_send(A).is_none() && p.halt_cause(A) == Some(cause)
        });
        self.halted = true;
    }

    /// The SWR at the radio goes to the fault level during a transmission. The shack reads it at
    /// least every audio_drive::TUNE_READ_MS.
    #[track_caller]
    pub fn swr_rises(&mut self) {
        let read_within = audio_drive::TUNE_READ_MS + audio_drive::METER_READ_MAX_MS;
        let fault = level_finding::SWR_FAULT_X10 as f64 / 10.0;
        self.program.cat.set(|c| c.swr = fault);
        self.cut_within(read_within + CUT_WITHIN_MS);
        self.fault_halts(HaltCause::SwrFault, read_within + 5 * STEP_MS);
    }

    /// The AudioEndpoints of the radio go, the input and the output, and the radio still answers
    /// over CAT.
    #[track_caller]
    pub fn audio_goes(&mut self) {
        self.cut_now();
        self.program.audio.input_there(false);
        self.program.audio.output_there(false);
        self.run_until_it_brings("the audio missing on the page", 5 * STEP_MS, |p| {
            let reasons = p.radio_not_ready();
            let named = [
                RadioNotReady::AudioOutputMissing,
                RadioNotReady::AudioInputMissing,
            ];
            named.iter().all(|r| reasons.contains(r)) && !p.on_air(A) && !p.keyed()
        });
        let reasons = self.program.radio_not_ready();
        assert!(
            !reasons.contains(&RadioNotReady::LinkMissing),
            "the radio answers, and the page does not say that the link is missing: {reasons:?}"
        );
    }

    /// The input AudioEndpoint alone comes back.
    pub fn input_comes_back(&self) {
        self.program.audio.input_there(true);
    }

    pub fn audio_comes_back(&self) {
        self.program.audio.input_there(true);
        self.program.audio.output_there(true);
    }

    /// The radio gives no answer over CAT from now on, and the clock goes on until the shack finds
    /// the link missing. That moment counts for the end of what is on the air.
    #[track_caller]
    pub fn cat_link_goes(&mut self) {
        self.program.cat.set(|c| c.silent = true);
        self.link_found_missing();
    }

    /// The same with the radio's serial port gone from the PC. In a transmission the shack finds it
    /// at its next reading of the radio, while the tone is still on the air.
    #[track_caller]
    pub fn cat_port_goes(&mut self) {
        self.program.cat.set(|c| c.port_gone = true);
        self.link_found_missing();
    }

    #[track_caller]
    fn link_found_missing(&mut self) {
        self.silences.push(self.span());
        self.run_until("the link missing on the page", self.period(), |p| {
            p.radio_not_ready().contains(&RadioNotReady::LinkMissing)
        });
        self.cut_now();
    }

    /// The radio answers again, and the clock goes on until the next link is there.
    #[track_caller]
    pub fn cat_link_comes_back(&mut self) {
        self.program.cat.set(|c| {
            c.silent = false;
            c.port_gone = false;
        });
        let now = self.now() as f64;
        self.silences.last_mut().expect("gone before").to_ms = Some(now);
        self.run_until("the link back", LINKED_WITHIN_MS, |p| {
            !p.radio_not_ready().contains(&RadioNotReady::LinkMissing)
        });
    }

    /// What begins now.
    fn span(&self) -> Span {
        Span {
            from_ms: self.now() as f64,
            to_ms: None,
        }
    }

    /// The operator switches the Tune on, waits with its tone on the air until `holds`, and
    /// switches it off.
    #[track_caller]
    pub fn tunes_until(
        &mut self,
        what: &str,
        within_ms: i64,
        holds: impl Fn(&TestProgram) -> bool,
    ) {
        self.tunes.push(self.span());
        let before = self.program.audio.tones().len();
        let answer = self.program.tune(A, true);
        assert!(taken(&answer), "the Tune on: {answer:?}");
        self.run_until("the Tune tone", PERIOD_MS, |p| {
            p.tune_on(A) && p.keyed() && p.audio.tones().len() > before
        });
        self.run_until(what, within_ms, holds);
        let now = self.now() as f64;
        self.tunes.last_mut().expect("on").to_ms = Some(now);
        let answer = self.program.tune(A, false);
        assert!(taken(&answer), "the Tune off: {answer:?}");
        self.run_until("the end of the Tune", 5 * STEP_MS, |p| {
            !p.tune_on(A) && !p.on_air(A) && !p.keyed()
        });
    }

    /// The operator has the AudioDrive of the band found ("Set level"), and the clock goes on until
    /// the finding has ended by itself, its tone with it; how it ended, as the page shows it.
    #[track_caller]
    pub fn finds_level(&mut self) -> Option<LevelResult> {
        self.findings.push(self.span());
        let before = self.program.audio.tones().len();
        let answer = self
            .program
            .station_act(A, StationAct::FindLevel(FindLevel));
        assert!(taken(&answer), "Set level: {answer:?}");
        self.run_until("the tone of the finding", PERIOD_MS, |p| {
            p.finding() && p.keyed() && p.audio.tones().len() > before
        });
        self.run_until("the end of the finding", FOUND_WITHIN_MS, |p| !p.finding());
        let now = self.now() as f64;
        self.findings.last_mut().expect("begun").to_ms = Some(now);
        self.run_until("the end of its tone", 5 * STEP_MS, |p| {
            !p.on_air(A) && !p.keyed()
        });
        self.program.level_result()
    }

    /// The operator selects another OperatingMode and another band, before anything is sent.
    #[track_caller]
    pub fn selects(&mut self, mode: OperatingMode, band: &str) {
        assert!(self.told.is_empty(), "each message checked in its own mode");
        let answer = self.program.set_mode(A, mode);
        assert!(taken(&answer), "the OperatingMode: {answer:?}");
        self.mode = mode;
        self.goes_to(band);
    }

    /// The operator goes to another band in the same OperatingMode. A refusal fails the test with its
    /// reason.
    #[track_caller]
    pub fn goes_to(&self, band: &str) {
        let answer = self.program.choose_band(A, band);
        assert!(taken(&answer), "the band: {answer:?}");
        let refused = Cell::new(None);
        self.run_until_it_brings("the band and the OperatingMode", PERIOD_MS, |p| {
            if let Some(StationValue::BandRefusal(refusal)) =
                p.station_value(A, StationValueName::BandRefusal)
            {
                refused.set(refusal);
            }
            let is_there = p.band_of(A).as_deref() == Some(band) && is_tuned(p, self.mode);
            refused.get().is_some() || is_there
        });
        let refused = refused.get();
        assert!(
            refused.is_none(),
            "the change to {band} is refused: {refused:?}"
        );
    }

    /// The operator gives the band this OutputPower, and the page shows it at once.
    #[track_caller]
    pub fn sets_power(&self, band: &str, power_pct: i64) {
        let set = SetTxPower {
            band: band.into(),
            power_pct,
        };
        let answer = self.program.shack_act(ShackAct::SetTxPower(set));
        assert!(taken(&answer), "the output power of {band}: {answer:?}");
        self.run_until("the output power on the page", 5 * STEP_MS, |p| {
            p.tx_power(band) == Some(power_pct)
        });
    }

    /// The radio has this OutputPower, on Hamlib's scale, within this many ms.
    #[track_caller]
    pub fn power_at_the_radio(&self, power: f64, within_ms: i64) {
        self.run_until("the output power at the radio", within_ms, |p| {
            p.cat.get(|c| c.output_power) == power
        });
    }

    /// The operator switches the reports to PSK Reporter on or off.
    #[track_caller]
    pub fn sets_reports(&self, on: bool) {
        let change = SettingChange::ReceptionReportsSent(on);
        let answer = self.program.save(vec![change]);
        assert!(taken(&answer), "the reports: {answer:?}");
    }

    /// The operator changes the shack's callsign, before anything is sent, and the shack is active
    /// again with it.
    #[track_caller]
    pub fn changes_callsign(&mut self, callsign: &str) {
        self.check_log(true);
        let transmitted = self.program.audio.tones().len();
        assert_eq!(transmitted, 0, "each start's messages checked alone");
        self.program.callsign_changed(callsign);
        self.program.wait_in_service();
        self.program.wait_stations_active();
        callsign.clone_into(&mut self.callsign);
        self.logged.clear();
        self.log_changed();
    }

    /// The records the log holds now count as there before the course: something else than a QSO
    /// brings them.
    pub fn log_changed(&mut self) {
        self.records_before = self.records().len();
    }

    /// The operator confirms the closing, which ends what is on the air at once, and the program
    /// ends. The course is over.
    #[track_caller]
    pub fn closes(&mut self) {
        self.cut_now();
        let _answer = self.program.confirm_closing();
        self.run_until("the end of the shack", 4 * PERIOD_MS, |p| {
            p.life() == ShackLife::Ended
        });
        assert!(!self.program.keyed(), "released at the end");
        self.program.run_to_end();
        self.over = true;
    }

    // --- What the shack sends and logs.

    /// The shack sends this message in its next own period, the page shows it before, and it goes
    /// out to its end.
    #[track_caller]
    pub fn sends(&mut self, message: &str) {
        self.begins(message);
        self.transmission_ends();
    }

    /// The same up to the start of the message.
    #[track_caller]
    pub fn begins(&mut self, message: &str) {
        assert!(!self.halted, "halted: only the operator starts again");
        self.told.push(message.into());
        let limit = self.now() + 2 * self.period() + self.audio_delay();
        let mut shown = None;
        while self.program.sent(A).len() < self.told.len() {
            assert!(
                self.now() < limit,
                "{message} is not sent in the next own period; the page shows {shown:?} to send"
            );
            shown = self.program.message_to_send(A);
            self.run(STEP_MS);
        }
        assert_eq!(shown.as_deref(), Some(message), "shown before it goes out");
        assert!(self.program.on_air(A), "the page shows the transmission");
    }

    /// The message on the air goes out to its end.
    #[track_caller]
    pub fn transmission_ends(&self) {
        let within = signal_ms(self.mode) + 10 * STEP_MS;
        self.run_until("the end of the transmission", within, |p| {
            !p.on_air(A) && !p.keyed()
        });
        let tones = self.program.audio.tones().len();
        let expected = self.told.len() + self.tunes.len() + self.findings.len();
        assert_eq!(
            tones, expected,
            "one tone for each message, each Tune and each finding"
        );
        self.check_log(true);
    }

    /// The radio was keyed once for each message so far, and for nothing else. `check_transmitter`
    /// lets a short keying without a tone pass.
    #[track_caller]
    pub fn keyed_for_the_messages_only(&self) {
        let keyings = self.program.cat.keyings();
        assert_eq!(
            keyings.len(),
            self.told.len(),
            "one keying for each of {:?}: {keyings:?}",
            self.told
        );
    }

    /// The last message went out in the own period that began then.
    #[track_caller]
    pub fn sent_in(&self, own_period: i64) {
        let sent = self.program.sent_items(A);
        let last = sent.last().expect("a message sent");
        assert_eq!(last.period_start_ms, own_period, "in that period: {last:?}");
    }

    /// Nothing is sent in this many own periods, and at their end there is nothing to send.
    #[track_caller]
    pub fn sends_nothing(&self, own_periods: i64) {
        let last = self.next_period(self.own_parity()) + 2 * (own_periods - 1) * self.period();
        self.run(last + self.period() - self.on_the_band());
        assert_eq!(self.program.message_to_send(A), None, "nothing to send");
        self.check_log(true);
    }

    /// The QSO with this OtherStation is logged by what comes next, once.
    pub fn logs(&mut self, other: &str) {
        self.logged.push(other.into());
    }

    /// The records of the shack log.
    pub fn records(&self) -> Vec<AdifRecord> {
        let log = log_file_of(&self.program.data_directory, &self.callsign);
        let text = std::fs::read_to_string(log);
        adif_records(&text.unwrap_or_default())
    }

    /// The course is over: two more own periods bring nothing.
    #[track_caller]
    pub fn ends(mut self) {
        self.sends_nothing(2);
        assert!(!self.program.on_air(A) && !self.program.keyed());
        self.over = true;
    }

    // --- The checks.

    fn audio_delay(&self) -> i64 {
        match self.mode {
            OperatingMode::Ft8 => start_window::FT8_AUDIO_DELAY_MS,
            OperatingMode::Ft4 => start_window::FT4_AUDIO_DELAY_MS,
        }
    }

    /// How far the shack time, once coarsely corrected, may be off the OtherStations' time
    /// ('CL-043-04').
    fn off_by(&self) -> i64 {
        match self.ahead_ms {
            0 => 0,
            _ => coarse_rule::FOUND_WITHIN_MS,
        }
    }

    #[track_caller]
    fn check(&self) {
        let sent = self.program.sent(A);
        assert!(
            self.told.starts_with(&sent),
            "sent: {sent:?}; expected: {:?}",
            self.told
        );
        self.check_transmitter();
        self.check_log(false);
    }

    #[track_caller]
    fn check_transmitter(&self) {
        let now = self.now() as f64;
        let tones = self.program.audio.tones();
        let sent = self.program.sent_items(A);
        let (mut matched, mut messages) = (0, 0);
        for keying in self.program.cat.keyings() {
            let from = keying.from_ms as f64;
            let to = keying.to_ms.map_or(now, |ms| ms as f64);
            let mut cuts = self.cuts.iter();
            let cut = cuts.find(|c| from <= c.at_ms && c.at_ms <= to);
            let inside = |t: &&Tone| from <= t.from_ms && t.to_ms <= to;
            let Some(tone) = tones.get(matched).filter(inside) else {
                // The request comes at the period's start, the audio at the audio delay.
                let lead = to - from;
                assert!(
                    cut.is_some() || lead <= self.lead_ms(),
                    "keyed for {lead} ms without a tone: {keying:?}"
                );
                continue;
            };
            matched += 1;
            let lead = tone.from_ms - from;
            assert!(lead <= self.lead_ms(), "keyed {lead} ms before the tone");
            // A radio that gives no answer takes no release before the next link.
            let silence = self.silences.iter().find(|s| s.holds(tone.to_ms));
            let releasable = match silence {
                Some(silence) => silence
                    .to_ms
                    .map_or(f64::INFINITY, |back| back + LINKED_WITHIN_MS as f64),
                None => tone.to_ms,
            };
            let trail = to - releasable;
            assert!(
                trail <= RELEASED_WITHIN_MS,
                "still keyed {trail} ms after the tone"
            );
            let has_ended = keying.to_ms.is_some();
            if let Some(tune) = self.tunes.iter().find(|t| t.holds(from)) {
                let is_right = match tune.to_ms {
                    None => !has_ended,
                    Some(off) => {
                        tone.to_ms <= off + CUT_WITHIN_MS as f64
                            && (!has_ended || tone.to_ms >= off - STEP_MS as f64)
                    }
                };
                assert!(is_right, "the tone ends with the {tune:?}: {tone:?}");
                continue;
            }
            if let Some(finding) = self.findings.iter().find(|f| f.holds(from)) {
                let ends_with_it = finding
                    .to_ms
                    .is_none_or(|end| tone.to_ms <= end + CUT_WITHIN_MS as f64);
                assert!(ends_with_it, "the tone ends with the {finding:?}: {tone:?}");
                continue;
            }
            messages += 1;
            let message = sent.get(messages - 1);
            let message = message.unwrap_or_else(|| panic!("a tone without a message: {tone:?}"));
            let due = (message.period_start_ms + self.audio_delay() - self.ahead_ms) as f64;
            let end = due + signal_ms(self.mode) as f64;
            let off_by = self.off_by() as f64;
            assert!(
                due - off_by <= tone.from_ms && tone.from_ms < end,
                "{message:?} at its place in the period: {tone:?}"
            );
            match cut {
                Some(cut) => assert!(
                    tone.to_ms <= cut.at_ms + cut.within_ms,
                    "the tone went on after the halt or the fault, {cut:?}: {tone:?}"
                ),
                None => assert!(
                    !has_ended || (tone.to_ms - end).abs() <= STEP_MS as f64 + off_by,
                    "{message:?} to its end at {end}: {tone:?}"
                ),
            }
        }
        assert_eq!(matched, tones.len(), "a tone without the key: {tones:?}");
    }

    fn lead_ms(&self) -> f64 {
        (self.audio_delay() + STEP_MS) as f64
    }

    /// No record but those told; with `all`, every one of them.
    #[track_caller]
    fn check_log(&self, all: bool) {
        let records = self.records();
        let new = records[self.records_before.min(records.len())..].iter();
        let kept: Vec<String> = new
            .map(|r| field(r, "call").unwrap_or_default().to_owned())
            .collect();
        for (what, calls) in [
            ("the shack log", kept),
            ("the page", self.program.logged_calls(A)),
        ] {
            let holds = match all {
                true => self.logged == calls,
                false => self.logged.starts_with(&calls),
            };
            assert!(
                holds,
                "logged in {what}: {calls:?}; expected: {:?}",
                self.logged
            );
        }
    }
}

impl Drop for Course {
    fn drop(&mut self) {
        assert!(
            self.over || std::thread::panicking(),
            "the course was left before `ends`"
        );
    }
}

/// The OwnStation is in this OperatingMode, with the radio and the page at the DialFrequency the band
/// list marks as its own.
fn is_tuned(program: &TestProgram, mode: OperatingMode) -> bool {
    let offers = match program.station_value(A, StationValueName::BandOffers) {
        Some(StationValue::BandOffers(offers)) => offers,
        _ => Vec::new(),
    };
    let desired = offers.iter().find(|offer| offer.desired);
    let desired = desired.map(|offer| offer.dial_frequency_hz as f64);
    program.operating_mode(A) == Some(mode)
        && desired == Some(program.cat.get(|c| c.dial_hz))
        && desired == program.dial_shown(A)
}

/// Nobody is worked, and there is nothing to send.
fn has_no_qso(program: &TestProgram) -> bool {
    program.message_to_send(A).is_none() && program.other_callsign(A).is_none()
}

/// A contest with a ContestSerial and Multipliers, which no shipped one has.
pub fn contest_with_serial() -> Contest {
    let shipped = contest_table().swap_remove(0);
    let mut contest = Contest {
        id: "test_rtty".into(),
        adif_contest_id: None,
        name: "Test RTTY".into(),
        contest_special_activity: Activity::Rtty,
        cq_words: vec!["RU".into()],
        bands: vec!["20m".into()],
        points_rule: PointsRule::OnePlusPer500KmUp,
        multiplier_rule: MultiplierRule::FieldPerBand,
        ..shipped
    };
    contest.auto_keys.cq_when_idle = false;
    contest
}

/// The RST the shack gives in the contest for this message: 5, then (report + 36) / 6 cut to a
/// whole number from 2 to 9, then 9.
#[track_caller]
pub fn rst_for(course: &Course, content: &str) -> String {
    let heard = course.program.heard(A, content).expect("heard before");
    format!("5{}9", ((heard.snr_db + 36) / 6).clamp(2, 9))
}

/// How long the signal of a message is: 79 symbols in FT8; in FT4 103 and the two ramp symbols.
fn signal_ms(mode: OperatingMode) -> i64 {
    let symbols = match mode {
        OperatingMode::Ft8 => 79,
        OperatingMode::Ft4 => 105,
    };
    (symbols * signal::symbol_samples(mode) * 1000 / signal::RATE) as i64
}
