//! A radio with several slices at FlexSessionSeam, whose answers a test writes. It panics when the
//! radio controller breaks what FlexSessionSeam asks of its caller.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use wsjt_rust_radiocontroller::{
    AudioPacket, FlexCommand, FlexCommandFailure, FlexPlace, FlexReport, FlexSessionSeam,
    FlexSetup, FrequencyRange, RadioAbility, RadioMode, SessionEnd,
};
use wsjt_rust_settings::{RadioChoice, RadioKind};
use wsjt_rust_shacktime::TimeOfDayMs;

use super::radio::{range, LSB};
use super::{Clock, Event, Events};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slice {
    pub dial_hz: f64,
    pub radio_mode: RadioMode,
    pub stream: bool,
}

/// What the radio does with a command in place of carrying it out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FlexDoes {
    Fails(FlexCommandFailure),
    /// It takes the command, and nothing changes.
    TakesOnly,
}

type Matcher = fn(&FlexCommand) -> bool;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Work {
    Nothing,
    Search,
    Attempt,
    Session,
    Closing,
}

pub struct Flex {
    /// How a search ends.
    pub found: Result<RadioChoice, SessionEnd>,
    /// How an attempt ends in place of a session.
    pub attempt_fails: Option<SessionEnd>,
    pub search_ms: i64,
    pub attempt_ms: i64,
    pub command_ms: i64,
    pub close_ms: i64,
    pub abilities: Vec<RadioAbility>,
    pub dial_range: Option<FrequencyRange>,
    pub tx_ranges: Vec<FrequencyRange>,
    pub slices: BTreeMap<char, Slice>,
    /// How many slices it holds at most.
    pub slices_max: usize,
    /// The letters it gives next; with none left the lowest free one.
    pub next_letters: VecDeque<char>,
    /// What a new slice has.
    pub new_slice: Slice,
    pub transmitter: Option<char>,
    pub transmitting: bool,
    pub packets: BTreeMap<char, VecDeque<AudioPacket>>,
    /// The slices the shack opened or had before.
    ours: BTreeSet<char>,
    work: Work,
    command: bool,
    reports: VecDeque<(i64, FlexReport)>,
    scripts: Vec<(Matcher, FlexDoes, Option<usize>)>,
}

#[derive(Clone)]
pub struct FakeFlex {
    pub state: Rc<RefCell<Flex>>,
    clock: Clock,
    events: Events,
}

pub fn flex_choice() -> RadioChoice {
    RadioChoice {
        model: "FLEX-6600".into(),
        kind: RadioKind::FlexRadio,
        slices_offered: 4,
    }
}

impl FakeFlex {
    /// A radio with four slices that no client holds. Its transmitter can be keyed and belongs to
    /// no slice. A new slice stands on another band in another RadioMode.
    pub fn new(clock: Clock, events: Events) -> FakeFlex {
        let flex = Flex {
            found: Ok(flex_choice()),
            attempt_fails: None,
            search_ms: 20,
            attempt_ms: 20,
            command_ms: 5,
            close_ms: 5,
            abilities: vec![RadioAbility::KeyOverLink, RadioAbility::DataRadioMode],
            dial_range: Some(range(30_000, 54_000_000)),
            tx_ranges: Vec::new(),
            slices: BTreeMap::new(),
            slices_max: 4,
            next_letters: VecDeque::new(),
            new_slice: Slice {
                dial_hz: 3_600_000.0,
                radio_mode: LSB,
                stream: false,
            },
            transmitter: None,
            transmitting: false,
            packets: BTreeMap::new(),
            ours: BTreeSet::new(),
            work: Work::Nothing,
            command: false,
            reports: VecDeque::new(),
            scripts: Vec::new(),
        };
        FakeFlex {
            state: Rc::new(RefCell::new(flex)),
            clock,
            events,
        }
    }

    pub fn set(&self, change: impl FnOnce(&mut Flex)) {
        change(&mut self.state.borrow_mut());
    }

    /// The next command that matches goes so.
    pub fn once(&self, on: Matcher, does: FlexDoes) {
        self.set(|f| f.scripts.push((on, does, Some(1))));
    }

    /// Every command that matches goes so until `cure`.
    pub fn always(&self, on: Matcher, does: FlexDoes) {
        self.set(|f| f.scripts.push((on, does, None)));
    }

    pub fn cure(&self) {
        self.set(|f| f.scripts.clear());
    }

    /// The session ends by itself.
    pub fn ends(&self, end: SessionEnd) {
        let now = self.clock.passed_ms();
        self.set(|f| {
            assert_eq!(f.work, Work::Session, "a session");
            f.command = false;
            f.work = Work::Nothing;
            f.slices.values_mut().for_each(|s| s.stream = false);
            f.reports.push_back((now, FlexReport::Ended(end)));
        });
    }

    /// The slice is closed at the radio, from outside the shack.
    pub fn slice_goes(&self, letter: char) {
        let now = self.clock.passed_ms();
        self.set(|f| {
            f.slices.remove(&letter).expect("the slice");
            f.ours.remove(&letter);
            if f.transmitter == Some(letter) {
                f.transmitter = None;
                let report = FlexReport::TransmitterSlice(None);
                f.reports.push_back((now, report));
            }
            f.reports.push_back((now, FlexReport::SliceGone(letter)));
        });
    }

    /// Another client opens a slice.
    pub fn slice_comes(&self, letter: char) {
        let now = self.clock.passed_ms();
        self.set(|f| {
            f.slices.insert(letter, f.new_slice);
            f.reports.push_back((now, FlexReport::SliceThere(letter)));
        });
    }

    /// The dial of a slice is changed at the radio, which reports it by itself.
    pub fn dial_moves(&self, letter: char, dial_frequency_hz: f64) {
        let now = self.clock.passed_ms();
        self.set(|f| {
            f.slices.get_mut(&letter).expect("the slice").dial_hz = dial_frequency_hz;
            let report = FlexReport::DialFrequency {
                letter,
                dial_frequency_hz,
            };
            f.reports.push_back((now, report));
        });
    }

    pub fn slice(&self, letter: char) -> Option<Slice> {
        self.state.borrow().slices.get(&letter).copied()
    }

    pub fn transmitting(&self) -> bool {
        self.state.borrow().transmitting
    }
}

impl Flex {
    fn begin(&mut self, work: Work) {
        assert_eq!(self.work, Work::Nothing, "{work:?} begun in other work");
        assert!(
            self.reports.is_empty(),
            "{work:?} begun with reports untaken"
        );
        self.work = work;
    }

    fn does(&mut self, command: &FlexCommand) -> Option<FlexDoes> {
        let at = self.scripts.iter().position(|(on, ..)| on(command))?;
        let (_, does, times) = &mut self.scripts[at];
        let does = *does;
        if let Some(times) = times {
            *times -= 1;
            if *times == 0 {
                self.scripts.remove(at);
            }
        }
        Some(does)
    }

    fn new_letter(&mut self) -> Option<char> {
        if self.slices.len() >= self.slices_max {
            return None;
        }
        let free = ('A'..='H').find(|l| !self.slices.contains_key(l));
        self.next_letters.pop_front().or(free)
    }

    /// Carries a command out: what it reports, and its end.
    fn carry_out(&mut self, command: FlexCommand) -> Vec<FlexReport> {
        let mut reports = Vec::new();
        let mut end = Ok(());
        if let FlexCommand::CloseSlice(letter)
        | FlexCommand::TuneSlice { letter, .. }
        | FlexCommand::MoveTransmitter(letter) = command
        {
            let ours = self.ours.contains(&letter);
            assert!(ours, "{command:?} at a slice that is not the shack's");
        }
        match command {
            FlexCommand::OpenSlice => match self.new_letter() {
                Some(letter) => {
                    self.slices.insert(letter, self.new_slice);
                    self.ours.insert(letter);
                    reports.push(FlexReport::SliceOpened(letter));
                }
                None => end = Err(FlexCommandFailure::Rejected),
            },
            FlexCommand::CloseSlice(letter) => {
                self.slices.remove(&letter).expect("a slice of the radio");
                self.ours.remove(&letter);
                reports.push(FlexReport::SliceGone(letter));
            }
            FlexCommand::OpenAudioStreams => {
                for (&letter, slice) in &mut self.slices {
                    if self.ours.contains(&letter) && !slice.stream {
                        slice.stream = true;
                        let there = true;
                        reports.push(FlexReport::AudioStream { letter, there });
                    }
                }
            }
            FlexCommand::ReadSlice(letter) => reports.extend(self.slice_reports(letter)),
            FlexCommand::TuneSlice {
                letter,
                dial_frequency_hz,
                radio_mode,
            } => {
                let slice = self.slices.get_mut(&letter).expect("a slice of the radio");
                slice.dial_hz = dial_frequency_hz.unwrap_or(slice.dial_hz);
                slice.radio_mode = radio_mode;
                reports.extend(self.slice_reports(letter));
            }
            FlexCommand::MoveTransmitter(letter) => {
                self.transmitter = Some(letter);
                reports.push(FlexReport::TransmitterSlice(Some(letter)));
            }
            FlexCommand::Key => self.transmitting = true,
            FlexCommand::Release => self.transmitting = false,
            FlexCommand::ReadTransmitting => {
                reports.push(FlexReport::Transmitting(self.transmitting));
            }
        }
        reports.push(FlexReport::CommandEnded(end));
        reports
    }

    fn slice_reports(&self, letter: char) -> [FlexReport; 2] {
        let slice = self.slices[&letter];
        let dial_frequency_hz = slice.dial_hz;
        let radio_mode = slice.radio_mode;
        [
            FlexReport::DialFrequency {
                letter,
                dial_frequency_hz,
            },
            FlexReport::RadioMode { letter, radio_mode },
        ]
    }
}

impl FlexSessionSeam for FakeFlex {
    fn begin_search(&mut self, place: FlexPlace) {
        let now = self.clock.passed_ms();
        self.events.push(Event::FlexSearch(place));
        self.set(|f| {
            f.begin(Work::Search);
            let report = match f.found.clone() {
                Ok(radio) => FlexReport::RadioFound(radio),
                Err(end) => FlexReport::Ended(end),
            };
            f.reports.push_back((now + f.search_ms, report));
        });
    }

    fn begin_attempt(&mut self, setup: FlexSetup) {
        let now = self.clock.passed_ms();
        let before = setup.slices_before.clone();
        self.events.push(Event::FlexAttempt(setup));
        self.set(|f| {
            f.begin(Work::Attempt);
            f.ours = before.into_iter().collect();
            f.ours.retain(|letter| f.slices.contains_key(letter));
            let at = now + f.attempt_ms;
            if let Some(end) = f.attempt_fails {
                f.reports.push_back((at, FlexReport::Ended(end)));
                return;
            }
            let there: Vec<char> = f.slices.keys().copied().collect();
            for letter in there {
                f.reports.push_back((at, FlexReport::SliceThere(letter)));
            }
            let opened = FlexReport::SessionOpened {
                abilities: f.abilities.clone(),
                dial_range: f.dial_range,
                tx_ranges: f.tx_ranges.clone(),
            };
            f.reports.push_back((at, opened));
        });
    }

    fn begin_command(&mut self, command: FlexCommand) {
        let now = self.clock.passed_ms();
        self.events.push(Event::Flex(command));
        self.set(|f| {
            assert_eq!(f.work, Work::Session, "{command:?} in a session");
            assert!(!f.command, "{command:?} begun in another command");
            f.command = true;
            let reports = match f.does(&command) {
                Some(FlexDoes::Fails(failure)) => vec![FlexReport::CommandEnded(Err(failure))],
                Some(FlexDoes::TakesOnly) => vec![FlexReport::CommandEnded(Ok(()))],
                None => f.carry_out(command),
            };
            let at = now + f.command_ms;
            f.reports.extend(reports.into_iter().map(|r| (at, r)));
        });
    }

    fn close(&mut self) {
        let now = self.clock.passed_ms();
        self.events.push(Event::FlexClose);
        self.set(|f| {
            assert_ne!(f.work, Work::Nothing, "a close of nothing");
            f.work = Work::Closing;
            f.command = false;
            f.slices.values_mut().for_each(|s| s.stream = false);
            f.reports.clear();
            f.reports.push_back((now + f.close_ms, FlexReport::Closed));
        });
    }

    fn reports(&mut self) -> Vec<FlexReport> {
        let now = self.clock.passed_ms();
        let mut due = Vec::new();
        self.set(|f| {
            while f.reports.front().is_some_and(|(at, _)| *at <= now) {
                let (_, report) = f.reports.pop_front().expect("a report");
                match &report {
                    FlexReport::RadioFound(_) | FlexReport::Ended(_) | FlexReport::Closed => {
                        f.work = Work::Nothing;
                    }
                    FlexReport::SessionOpened { .. } => f.work = Work::Session,
                    FlexReport::CommandEnded(_) => f.command = false,
                    _ => {}
                }
                due.push(report);
            }
        });
        due
    }

    fn audio_packets(&mut self, letter: char, _now: TimeOfDayMs) -> Vec<AudioPacket> {
        let mut flex = self.state.borrow_mut();
        let packets = flex.packets.entry(letter).or_default();
        packets.drain(..).collect()
    }
}
