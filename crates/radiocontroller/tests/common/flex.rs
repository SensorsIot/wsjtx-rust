//! A radio with several slices at FlexSessionSeam that carries out every command. It panics when
//! the radio controller breaks what FlexSessionSeam asks of its caller.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use wsjt_rust_radiocontroller::{
    AudioPacket, FlexCommand, FlexPlace, FlexReport, FlexSessionSeam, FlexSetup, RadioAbility,
    RadioMode,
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

/// How long a search and an attempt take, and how long a command and a close.
const LINK_MS: i64 = 20;
const COMMAND_MS: i64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Work {
    Nothing,
    Search,
    Attempt,
    Session,
    Closing,
}

pub struct Flex {
    slices: BTreeMap<char, Slice>,
    /// What a new slice has.
    pub new_slice: Slice,
    transmitting: bool,
    /// The slices the shack opened or had before.
    ours: BTreeSet<char>,
    work: Work,
    command: bool,
    reports: VecDeque<(i64, FlexReport)>,
}

#[derive(Clone)]
pub struct FakeFlex {
    state: Rc<RefCell<Flex>>,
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
    /// A radio with four slices that no client holds. Its transmitter can be keyed. A new slice stands on another band in another RadioMode.
    pub fn new(clock: Clock, events: Events) -> FakeFlex {
        let flex = Flex {
            slices: BTreeMap::new(),
            new_slice: Slice {
                dial_hz: 3_600_000.0,
                radio_mode: LSB,
                stream: false,
            },
            transmitting: false,
            ours: BTreeSet::new(),
            work: Work::Nothing,
            command: false,
            reports: VecDeque::new(),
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

    /// Carries a command out: what it reports, and its end.
    fn carry_out(&mut self, command: FlexCommand) -> Vec<FlexReport> {
        let mut reports = Vec::new();
        if let FlexCommand::CloseSlice(letter)
        | FlexCommand::TuneSlice { letter, .. }
        | FlexCommand::MoveTransmitter(letter) = command
        {
            let ours = self.ours.contains(&letter);
            assert!(ours, "{command:?} at a slice that is not the shack's");
        }
        match command {
            FlexCommand::OpenSlice => {
                let free = ('A'..='D').find(|l| !self.slices.contains_key(l));
                let letter = free.expect("a slice no client holds");
                self.slices.insert(letter, self.new_slice);
                self.ours.insert(letter);
                reports.push(FlexReport::SliceOpened(letter));
            }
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
                reports.push(FlexReport::TransmitterSlice(Some(letter)));
            }
            FlexCommand::Key => self.transmitting = true,
            FlexCommand::Release => self.transmitting = false,
            FlexCommand::ReadTransmitting => {
                reports.push(FlexReport::Transmitting(self.transmitting));
            }
        }
        reports.push(FlexReport::CommandEnded(Ok(())));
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
            let report = FlexReport::RadioFound(flex_choice());
            f.reports.push_back((now + LINK_MS, report));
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
            let at = now + LINK_MS;
            let there: Vec<char> = f.slices.keys().copied().collect();
            for letter in there {
                f.reports.push_back((at, FlexReport::SliceThere(letter)));
            }
            let opened = FlexReport::SessionOpened {
                abilities: vec![RadioAbility::KeyOverLink, RadioAbility::DataRadioMode],
                dial_range: Some(range(30_000, 54_000_000)),
                tx_ranges: Vec::new(),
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
            let reports = f.carry_out(command);
            let at = now + COMMAND_MS;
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
            f.reports.push_back((now + COMMAND_MS, FlexReport::Closed));
        });
    }

    fn reports(&mut self) -> Vec<FlexReport> {
        let now = self.clock.passed_ms();
        let mut due = Vec::new();
        self.set(|f| {
            while f.reports.front().is_some_and(|(at, _)| *at <= now) {
                let (_, report) = f.reports.pop_front().expect("a report");
                match &report {
                    FlexReport::RadioFound(_) | FlexReport::Closed => f.work = Work::Nothing,
                    FlexReport::SessionOpened { .. } => f.work = Work::Session,
                    FlexReport::CommandEnded(_) => f.command = false,
                    _ => {}
                }
                due.push(report);
            }
        });
        due
    }

    fn audio_packets(&mut self, _letter: char, _now: TimeOfDayMs) -> Vec<AudioPacket> {
        Vec::new()
    }
}
