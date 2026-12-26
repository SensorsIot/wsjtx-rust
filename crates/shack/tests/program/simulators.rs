//! The frame of the runs of the assembled program on the IC-7300 simulator and the FT-8 Band
//! Simulator, in the PC's own time. `OnSimulators` starts the program on the serial port or the
//! address the simulator's tool gives (`simulator_port_given`) with the radio named and station A on
//! 20 m, gives the shack another callsign where the test asks for it, and closes the program with
//! the port free and the simulator receiving; a loss of the band's sound on its way fails the test.
//! `qso_on_the_simulators` puts one whole QSO between the start and the close, from StartCQ until
//! it is kept. The output shows what station A receives and sends.

use std::collections::HashSet;
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{self, stderr, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wsjt_rust_qso::{Message, StartCQ};
use wsjt_rust_radiocontroller::{
    AudioInputEvent, AudioInputSeam, ChooseBand, HamlibAnswer, HamlibExchange,
};
use wsjt_rust_ranking::WorkedBeforeResult;
use wsjt_rust_receive::operating_mode_figures;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{OperatingMode, RadioKind, SettingChange};
use wsjt_rust_shack::{ShackLife, ShackProgram, UiAct, UiChange, UisSeam};
use wsjt_rust_shacklog::{LogQSO, QSOKept};
use wsjt_rust_transmit::transmit;
use wsjt_rust_ui::{
    ActAnswer, SetOperatingMode, ShackAct, ShackCloseAnswer, ShackValue, ShackValueName,
    SourcedItem, StationAct, StationItem, StationValue, StationValueName,
};

use crate::common::band_sound::{BandSound, ADDRESS_VARIABLE};
use crate::common::program::{
    bound_tcp, first_settings, free_port, judges_its_port_first, on_the_pc, put_settings,
    save_anew_on_the_pc, simulator_address, simulator_port_given, taken, HamlibEnd, INPUT,
    SIMULATOR_PORT_VARIABLE,
};
use crate::common::uis::ranked_list;
use crate::common::{TestFolder, T0};

/// What the run needs, all of it on this PC, under the reservation `simulator`. It stands in the
/// messages for the band's address or sound that is missing and for the looks before the program
/// starts.
fn prepare(mode: OperatingMode) -> String {
    let band_mode = match mode {
        OperatingMode::Ft8 => "FT8",
        OperatingMode::Ft4 => "FT4",
    };
    format!(
        "inconclusive: prepare, under the reservation simulator, the IC-7300 simulator at 115200 \
         baud and CI-V address 94, and the serial port or the address that reaches it in \
         {SIMULATOR_PORT_VARIABLE}, as project-settings/tools/ic7300_simulator.py gives it; the \
         FT-8 Band Simulator in {band_mode} with the callsign K1ABC and one station that answers a \
         CQ, and the address of its sound in {ADDRESS_VARIABLE}, as \
         project-settings/tools/band_simulator.py gives it"
    )
}

/// The band's sound, as the tool that plays the band offers it.
fn joined(prepare: &str) -> BandSound {
    let address = std::env::var(ADDRESS_VARIABLE)
        .unwrap_or_else(|_| panic!("{prepare}. Missing: {ADDRESS_VARIABLE}"));
    BandSound::join(&address).unwrap_or_else(|e| panic!("{prepare}. No sound at {address}: {e}"))
}

/// Fails the test where a block of the sound was lost on its way.
#[track_caller]
fn assert_whole(sound: &BandSound) {
    let lost = sound.lost();
    assert_eq!(lost, None, "the sound between the band and the program");
}

/// The time the band simulator and the IC-7300 simulator take at most to answer for a step.
pub const STEP_MAX: Duration = Duration::from_secs(180);
/// A QSO with one answer: CQ, report, RRR and the 73 heard, with periods of FT8 missed; a period
/// of FT4 is shorter.
const QSO_MAX: Duration = Duration::from_secs(8 * 60);
/// The time in which the band simulator's stations, which work each other, let each be heard.
const HEARD_MAX: Duration = Duration::from_secs(10 * 60);
/// The longest a run of the shack takes to start or to end.
const LIFE_MAX: Duration = Duration::from_secs(60);

/// HH:MM:SS.mmm in UTC of a time in ms since the Unix epoch.
fn utc(ms: i64) -> String {
    let (s, ms) = (ms.div_euclid(1000).rem_euclid(86_400), ms.rem_euclid(1000));
    format!("{:02}:{:02}:{:02}.{ms:03}", s / 3600, s / 60 % 60, s % 60)
}

/// The test's output of what station A receives and sends, as it comes.
#[derive(Default)]
struct Printed {
    /// The source and the message number of each decoded message printed.
    messages: HashSet<(Option<u64>, u32)>,
    /// The start of each period whose decoding is printed as done.
    periods: HashSet<i64>,
}

/// Prints the line after the PC's time of day. The test program holds the output back until the
/// test ends, so the line itself says when it came.
fn print_now(line: &str) {
    println!("{} {line}", utc(pc_now_ms()));
}

/// The PC's time of day, in ms since the Unix epoch.
fn pc_now_ms() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.expect("after 1970").as_millis() as i64
}

/// Prints a decoded message. The band picture and ranking have a type each for it, with the same
/// fields.
macro_rules! print_decoded {
    ($printed:expr, $source:expr, $message:expr) => {
        let m = $message;
        if $printed.messages.insert(($source, m.message_number)) {
            print_now(&format!(
                "decoded: period {}, SNR {} dB, dt {:.1} s, {:.0} Hz, {}",
                utc(m.period_start_ms),
                m.snr_db,
                m.dt_s,
                m.frequency_hz,
                m.content,
            ));
        }
    };
}

impl Printed {
    /// Prints the change where it has a line.
    fn print(&mut self, change: &UiChange) {
        match change {
            UiChange::StationValue(A, value) => match value {
                StationValue::AudioCondition(condition) => {
                    print_now(&format!("slice audio: {condition:?}"));
                }
                StationValue::ReceiveReady(true) => print_now("receive ready"),
                // ReceiveReady(false) comes with its reason, which has the line.
                StationValue::NotReadyReason(Some(reason)) => {
                    print_now(&format!("receive not ready: {reason:?}"));
                }
                _ => {}
            },
            UiChange::StationItem(A, sourced) => self.print_item(sourced),
            _ => {}
        }
    }

    /// No item alone has every decoded message: DecodedMessage only those for the Rx frequency,
    /// RankedMessage only those that name another station, and RankedList all, but only once the
    /// period's decoding is done. Each is printed where it comes first.
    fn print_item(&mut self, sourced: &SourcedItem) {
        let source = sourced.source;
        match &sourced.item {
            StationItem::DecodedMessage(message) => {
                print_decoded!(self, source, message);
            }
            StationItem::RankedMessage(ranked) => {
                print_decoded!(self, source, &ranked.decoded_message);
            }
            StationItem::RankedList(list) => {
                for ranked in &list.ranked_messages {
                    print_decoded!(self, source, &ranked.decoded_message);
                }
                // Ranking gives the latest list again when a worked set changes.
                let period = &list.period_decoded;
                if self.periods.insert(period.period_start_ms) {
                    let mark = |holds: bool, mark: &'static str| if holds { mark } else { "" };
                    print_now(&format!(
                        "decoding done: period {}, {} messages, {}complete{}{}",
                        utc(period.period_start_ms),
                        period.next_number.wrapping_sub(period.first_number),
                        mark(!period.complete, "in"),
                        mark(period.transmit_period, ", transmit period"),
                        mark(period.decoded_late, ", decoded late"),
                    ));
                }
            }
            StationItem::SentMessage(m) => print_now(&format!(
                "sent: period {}, {:.0} Hz, {}",
                utc(m.period_start_ms),
                m.frequency_hz,
                m.content,
            )),
            _ => {}
        }
    }
}

/// What the UIs of one run of the shack were given, in order.
pub struct Shown {
    changes: Arc<Mutex<Vec<Arc<UiChange>>>>,
    /// The run has ended and dropped its followers.
    ended: Arc<AtomicBool>,
}

impl Shown {
    /// Follows the UIs of a run; none where that run has ended, which keeps no follower.
    fn follow(uis: &Arc<dyn UisSeam>) -> Option<Shown> {
        let (changes, coming) = mpsc::channel();
        let mut first = uis.follow(changes);
        match coming.try_recv() {
            Ok(change) => first.push(change),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => return None,
        }
        let mut printed = Printed::default();
        first.iter().for_each(|change| printed.print(change));
        let shown = Arc::new(Mutex::new(first));
        let ended = Arc::new(AtomicBool::new(false));
        let (kept, over) = (Arc::clone(&shown), Arc::clone(&ended));
        thread::spawn(move || {
            for change in coming {
                printed.print(&change);
                kept.lock().expect("shown").push(change);
            }
            over.store(true, Ordering::SeqCst);
        });
        Some(Shown {
            changes: shown,
            ended,
        })
    }

    /// How many changes were shown: the place from which a test looks on.
    pub fn mark(&self) -> usize {
        self.changes.lock().expect("shown").len()
    }

    /// What `found` takes of each change from the mark on, in order.
    pub fn all_from<T>(&self, mark: usize, found: impl Fn(&UiChange) -> Option<T>) -> Vec<T> {
        let shown = self.changes.lock().expect("shown");
        shown[mark..].iter().filter_map(|c| found(c)).collect()
    }

    fn find<T>(&self, found: impl Fn(&UiChange) -> Option<T>) -> Option<T> {
        let shown = self.changes.lock().expect("shown");
        shown.iter().find_map(|c| found(c))
    }

    fn last<T>(&self, found: impl Fn(&UiChange) -> Option<T>) -> Option<T> {
        let shown = self.changes.lock().expect("shown");
        shown.iter().rev().find_map(|c| found(c))
    }

    pub fn last_station_value(&self, name: StationValueName) -> Option<StationValue> {
        self.last(|change| match change {
            UiChange::StationValue(A, value) if value.name() == name => Some(value.clone()),
            _ => None,
        })
    }

    pub fn last_shack_value(&self, name: ShackValueName) -> Option<ShackValue> {
        self.last(|change| match change {
            UiChange::ShackValue(value) if value.name() == name => Some(value.clone()),
            _ => None,
        })
    }

    fn revision(&self) -> Option<i64> {
        match self.last_shack_value(ShackValueName::Revision)? {
            ShackValue::Revision(revision) => Some(revision),
            _ => None,
        }
    }
}

/// The callsign of the station that sends this message: the word after the addressee, or after the
/// CQ and its directive.
pub fn sender(content: &str) -> Option<&str> {
    let mut words = content.split_whitespace();
    let is_cq = words.next()? == "CQ";
    let second = words.next()?;
    let is_directive = |word: &str| !word.chars().any(|c| c.is_ascii_digit()) || word.len() < 3;
    if is_cq && is_directive(second) {
        return words.next();
    }
    Some(second)
}

#[test]
fn the_sender_of_a_message_is_found() {
    assert_eq!(sender("CQ W9XYZ EN37"), Some("W9XYZ"));
    assert_eq!(sender("CQ DX W9XYZ EN37"), Some("W9XYZ"));
    assert_eq!(sender("CQ W9XYZ"), Some("W9XYZ"));
    assert_eq!(sender("K1ABC W9XYZ -10"), Some("W9XYZ"));
    assert_eq!(sender("CQ"), None);
}

/// Whether it holds before the time is up.
fn comes_within(max: Duration, mut holds: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + max;
    while !holds() {
        if Instant::now() >= end {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Waits for what the product owes: that it does not come is its fail.
#[track_caller]
fn holds_within(what: &str, max: Duration, holds: impl FnMut() -> bool) {
    let came = comes_within(max, holds);
    assert!(came, "{what}: did not come within {max:?}");
}

/// How long all that shows the end of a QSO without a log entry has to stand together. The station
/// shows its values at intervals of up to 100 ms (SHOW_INTERVAL of the shack's program), a sent
/// message and a RankedList at once: a limit that goes may show after the list, and one that is
/// reached before the message that reached it.
const STANDS_MS: i64 = 1000;

/// The end of the wait for the logged QSO.
#[derive(Debug, Clone, PartialEq, Eq)]
enum QsoEnd {
    /// The QSO with this callsign is kept.
    Kept(String),
    /// The CQ sent in this period has ended at the repetition limit. No answer continues it by
    /// itself: Call 1st takes one only while messageToSend is present ('CL-010-01', 'CL-039-06').
    CqEnded { period_start_ms: i64 },
    /// The message sent last to a station, at the repetition limit, has no answer in the period
    /// after it.
    Unanswered { sent: String, period_start_ms: i64 },
    /// The period after the message sent last to a station, at the repetition limit, was not
    /// decoded by the close of the next start window.
    NotDecoded { sent: String, period_start_ms: i64 },
}

impl QsoEnd {
    /// Why no QSO is logged; none where one is.
    fn failure(&self) -> Option<String> {
        let why = match self {
            QsoEnd::Kept(_) => return None,
            QsoEnd::CqEnded { period_start_ms } => format!(
                "the CQ of the period {} ended at the repetition limit, and no answer was taken",
                utc(*period_start_ms)
            ),
            QsoEnd::Unanswered {
                sent,
                period_start_ms,
            } => format!(
                "{sent:?}, sent last in the period {}, stayed unanswered at the repetition limit",
                utc(*period_start_ms)
            ),
            QsoEnd::NotDecoded {
                sent,
                period_start_ms,
            } => format!(
                "the period after {sent:?}, sent last in the period {}, was not decoded in time",
                utc(*period_start_ms)
            ),
        };
        Some(format!("no QSO logged: {why}"))
    }
}

/// The wait for the logged QSO.
struct QsoWait {
    /// The length of a period of the OperatingMode.
    period_ms: i64,
    /// The end that shows without a break, and since when.
    stands: Option<(QsoEnd, i64)>,
}

impl QsoWait {
    fn new(mode: OperatingMode) -> QsoWait {
        QsoWait {
            period_ms: match mode {
                OperatingMode::Ft8 => operating_mode_figures::FT8_PERIOD_MS,
                OperatingMode::Ft4 => operating_mode_figures::FT4_PERIOD_MS,
            },
            stands: None,
        }
    }

    /// One look at what the station shows at this time of day: the end, once the QSO is kept or
    /// another end has stood for STANDS_MS.
    fn look(&mut self, shown: &Shown, now_ms: i64) -> Option<QsoEnd> {
        let kept = shown.find(|c| match c {
            UiChange::StationItem(A, sourced) => match &sourced.item {
                StationItem::QsoKept(kept) => Some(kept.qso.call.clone()),
                _ => None,
            },
            _ => None,
        });
        if let Some(call) = kept {
            return Some(QsoEnd::Kept(call));
        }
        let Some(end) = self.end_shown(shown, now_ms) else {
            self.stands = None;
            return None;
        };
        let since = match &self.stands {
            Some((stands, since)) if *stands == end => *since,
            _ => now_ms,
        };
        self.stands = Some((end.clone(), since));
        (now_ms - since >= STANDS_MS).then_some(end)
    }

    /// The end without a log entry that the station shows now: only while the repetition limit
    /// stands, which is gone again once the QSO goes on.
    fn end_shown(&self, shown: &Shown, now_ms: i64) -> Option<QsoEnd> {
        let limit = shown.last_station_value(StationValueName::RepetitionLimitReached);
        if limit != Some(StationValue::RepetitionLimitReached(true)) {
            return None;
        }
        let (sent, period_start_ms) = shown.last(|c| match c {
            UiChange::StationItem(A, sourced) => match &sourced.item {
                StationItem::SentMessage(m) => Some((m.content.clone(), m.period_start_ms)),
                _ => None,
            },
            _ => None,
        })?;
        if sent.split_whitespace().next() == Some("CQ") {
            let on_air = shown.last_station_value(StationValueName::OnAir);
            let ended = on_air == Some(StationValue::OnAir(false));
            return ended.then_some(QsoEnd::CqEnded { period_start_ms });
        }
        let next_ms = period_start_ms + self.period_ms;
        let next_decoded = shown.last(|c| match c {
            UiChange::StationItem(A, sourced) => match &sourced.item {
                StationItem::RankedList(list) => {
                    (list.period_decoded.period_start_ms == next_ms).then_some(())
                }
                _ => None,
            },
            _ => None,
        });
        if next_decoded.is_some() {
            return Some(QsoEnd::Unanswered {
                sent,
                period_start_ms,
            });
        }
        let second_ms = next_ms + self.period_ms;
        let bound_ms = second_ms + self.period_ms * transmit::LATEST_START_PCT / 100;
        (now_ms >= bound_ms).then_some(QsoEnd::NotDecoded {
            sent,
            period_start_ms,
        })
    }
}

/// The self-tests of the wait for the logged QSO: what the station shows, and when.
mod qso_wait_ends {
    use super::*;

    /// The start of the period in which the last message is sent, but where a test says otherwise.
    const P: i64 = T0;
    /// A look at what is shown, often enough for every time below.
    const LOOK_MS: i64 = 25;
    const CQ: &str = "CQ K1ABC FN42";
    const REPORT: &str = "W9XYZ K1ABC -10";
    const RRR: &str = "W9XYZ K1ABC RRR";

    fn limit(reached: bool) -> UiChange {
        UiChange::StationValue(A, StationValue::RepetitionLimitReached(reached))
    }

    fn on_air(on: bool) -> UiChange {
        UiChange::StationValue(A, StationValue::OnAir(on))
    }

    fn item(item: StationItem) -> UiChange {
        let sourced = SourcedItem {
            source: None,
            hidden: false,
            item,
        };
        UiChange::StationItem(A, sourced)
    }

    fn sent(content: &str, period_start_ms: i64) -> UiChange {
        item(StationItem::SentMessage(Message {
            content: content.into(),
            frequency_hz: 1500.0,
            period_start_ms,
            snr_db: None,
        }))
    }

    fn list(period_start_ms: i64) -> UiChange {
        item(ranked_list(period_start_ms, 0, Vec::new()))
    }

    fn kept() -> UiChange {
        item(StationItem::QsoKept(QSOKept {
            qso: LogQSO {
                contact_id: "c-0001".into(),
                station_letter: "A".into(),
                call: "W9XYZ".into(),
                qso_date: "20261220".into(),
                time_on: "120130".into(),
            },
        }))
    }

    /// Both OperatingModes with the length of their period.
    fn modes() -> [(OperatingMode, i64); 2] {
        [
            (OperatingMode::Ft8, operating_mode_figures::FT8_PERIOD_MS),
            (OperatingMode::Ft4, operating_mode_figures::FT4_PERIOD_MS),
        ]
    }

    /// The close of the start window of the second period after P.
    fn bound(length: i64) -> i64 {
        P + 2 * length + length * transmit::LATEST_START_PCT / 100
    }

    /// When the wait ends, and how, where the station shows each change at its time; none where it
    /// still goes on ten periods after P.
    fn ends(mode: OperatingMode, shows: Vec<(i64, UiChange)>) -> Option<(i64, QsoEnd)> {
        let shown = Shown {
            changes: Arc::default(),
            ended: Arc::default(),
        };
        let mut wait = QsoWait::new(mode);
        let mut coming = shows.into_iter().peekable();
        let mut now = P;
        while now <= P + 10 * operating_mode_figures::FT8_PERIOD_MS {
            while let Some((_, change)) = coming.next_if(|(at, _)| *at <= now) {
                shown.changes.lock().expect("shown").push(Arc::new(change));
            }
            if let Some(end) = wait.look(&shown, now) {
                return Some((now, end));
            }
            now += LOOK_MS;
        }
        assert!(coming.next().is_none(), "every change is shown");
        None
    }

    fn unanswered(content: &str, period_start_ms: i64) -> QsoEnd {
        QsoEnd::Unanswered {
            sent: content.into(),
            period_start_ms,
        }
    }

    /// A transmission of this message in P that reaches the limit, on the air for `length` less 2 s.
    fn at_the_limit(content: &str, length: i64) -> Vec<(i64, UiChange)> {
        vec![
            (P, on_air(true)),
            (P, sent(content, P)),
            (P + 50, limit(true)),
            (P + length - 2000, on_air(false)),
        ]
    }

    fn with(mut shows: Vec<(i64, UiChange)>, more: Vec<(i64, UiChange)>) -> Vec<(i64, UiChange)> {
        shows.extend(more);
        shows.sort_by_key(|(at, _)| *at);
        shows
    }

    #[test]
    fn the_wait_goes_on_while_the_limit_is_not_reached_or_is_gone_again() {
        for (mode, length) in modes() {
            for content in [CQ, REPORT] {
                let lists = || vec![(P + 2 * length, list(P + length))];
                let mut never = at_the_limit(content, length);
                never.retain(|(_, change)| *change != limit(true));
                assert_eq!(ends(mode, never), None, "never reached, no list");
                let mut never = with(at_the_limit(content, length), lists());
                never.retain(|(_, change)| *change != limit(true));
                assert_eq!(ends(mode, never), None, "never reached");
                let gone = vec![(P + 500, limit(false))];
                let gone = with(at_the_limit(content, length), gone);
                assert_eq!(ends(mode, gone.clone()), None, "gone, no list");
                assert_eq!(ends(mode, with(gone, lists())), None, "gone again");
            }
        }
    }

    #[test]
    fn the_wait_ends_well_with_the_qso_kept_also_while_the_limit_stands() {
        for (mode, length) in modes() {
            let well = Some((P + 3000, QsoEnd::Kept("W9XYZ".into())));
            assert_eq!(ends(mode, vec![(P + 3000, kept())]), well);
            for content in [CQ, REPORT] {
                let shows = with(at_the_limit(content, length), vec![(P + 3000, kept())]);
                assert_eq!(ends(mode, shows), well, "{content}");
            }
        }
        assert_eq!(QsoEnd::Kept("W9XYZ".into()).failure(), None);
    }

    #[test]
    fn the_wait_ends_once_the_last_cq_has_been_off_the_air_for_the_time_it_stands() {
        for (mode, length) in modes() {
            let ended = (
                P + length - 2000 + STANDS_MS,
                QsoEnd::CqEnded { period_start_ms: P },
            );
            // The time also says that the CQ still on the air ended nothing.
            let shows = at_the_limit(CQ, length);
            assert_eq!(ends(mode, shows), Some(ended.clone()));
            let lists = vec![
                (P + 100, list(P - length)),
                (P + length - 1900, list(P + length)),
            ];
            let shows = with(at_the_limit(CQ, length), lists);
            assert_eq!(ends(mode, shows), Some(ended), "with RankedLists");
            // On the air until the end of the look.
            let mut on = at_the_limit(CQ, length);
            on.retain(|(_, change)| *change != on_air(false));
            assert_eq!(ends(mode, on), None, "still on the air");
        }
        let failure = QsoEnd::CqEnded { period_start_ms: P }.failure();
        let failure = failure.expect("a failure");
        assert!(failure.contains("CQ"), "{failure}");
        assert!(failure.contains("repetition limit"), "{failure}");
        assert!(failure.contains("no answer was taken"), "{failure}");
    }

    #[test]
    fn a_message_to_a_station_is_unanswered_once_its_next_period_is_decoded_and_the_limit_stands() {
        for (mode, length) in modes() {
            for content in [REPORT, RRR] {
                // Decoded just before the end of the period, and after it.
                for decoded in [P + 2 * length - 100, P + 2 * length + 2000] {
                    let lists = vec![(decoded, list(P + length))];
                    let shows = with(at_the_limit(content, length), lists);
                    let end = Some((decoded + STANDS_MS, unanswered(content, P)));
                    assert_eq!(ends(mode, shows), end);
                }
            }
        }
        for content in [REPORT, RRR] {
            let failure = unanswered(content, P).failure().expect("a failure");
            assert!(failure.contains("unanswered"), "{failure}");
            assert!(failure.contains(content), "{failure}");
            assert!(!failure.contains("CQ"), "{failure}");
        }
    }

    /// As after an answer to the CQ: the CQ stands before the report among what was sent.
    #[test]
    fn the_message_sent_last_is_named_where_a_cq_went_before_it() {
        for (mode, length) in modes() {
            let cq = vec![(P - 2 * length, sent(CQ, P - 2 * length))];
            let lists = vec![(P + 2 * length, list(P + length))];
            let shows = with(with(at_the_limit(REPORT, length), cq), lists);
            let end = Some((P + 2 * length + STANDS_MS, unanswered(REPORT, P)));
            assert_eq!(ends(mode, shows), end);
        }
    }

    #[test]
    fn an_answer_that_takes_the_limit_away_lets_the_wait_go_on() {
        for (mode, length) in modes() {
            let next_ended = P + 2 * length;
            // Decoded after the end of its period, by the bound at the latest.
            for decoded in [next_ended + 500, bound(length) - 100] {
                // The limit goes with the list, or shows a little later.
                for goes in [0, 100, STANDS_MS - LOOK_MS] {
                    let more = vec![(decoded, list(P + length)), (decoded + goes, limit(false))];
                    let shows = with(at_the_limit(REPORT, length), more);
                    assert_eq!(ends(mode, shows), None, "{decoded}, {goes}");
                }
            }
        }
    }

    #[test]
    fn the_list_of_an_earlier_period_ends_nothing() {
        for (mode, length) in modes() {
            // The limit shows just before the message that reached it, after one with its list.
            let earlier = vec![
                (P - 2 * length, sent(REPORT, P - 2 * length)),
                (P - 100, list(P - length)),
                (P, limit(true)),
                (P + 100, sent(REPORT, P)),
                (P + length, list(P)),
            ];
            let end = Some((
                bound(length) + STANDS_MS,
                QsoEnd::NotDecoded {
                    sent: REPORT.into(),
                    period_start_ms: P,
                },
            ));
            assert_eq!(ends(mode, earlier), end, "only the bound ends it");
        }
    }

    #[test]
    fn a_limit_reached_again_counts_from_the_later_transmission() {
        for (mode, length) in modes() {
            let later = P + 2 * length;
            let more = vec![
                (P + 2 * length - 100, list(P + length)),
                (P + 2 * length, limit(false)),
                (later + 200, sent(RRR, later)),
                (later + 300, limit(true)),
                (later + length, list(later)),
                (later + 2 * length, list(later + length)),
            ];
            let shows = with(at_the_limit(REPORT, length), more);
            let end = Some((later + 2 * length + STANDS_MS, unanswered(RRR, later)));
            assert_eq!(ends(mode, shows), end);
        }
    }

    #[test]
    fn the_wait_ends_at_the_bound_where_the_next_period_is_not_decoded() {
        for (mode, length) in modes() {
            let not_decoded = QsoEnd::NotDecoded {
                sent: REPORT.into(),
                period_start_ms: P,
            };
            // Not before the bound and the time it stands, though the next period has ended.
            let end = Some((bound(length) + STANDS_MS, not_decoded.clone()));
            assert_eq!(ends(mode, at_the_limit(REPORT, length)), end);
            // The limit goes within that time: the QSO sends again.
            let goes = vec![(bound(length) + STANDS_MS - LOOK_MS, limit(false))];
            let shows = with(at_the_limit(REPORT, length), goes);
            assert_eq!(ends(mode, shows), None);
            let failure = not_decoded.failure().expect("a failure");
            assert!(failure.contains("not decoded in time"), "{failure}");
            assert!(failure.contains(REPORT), "{failure}");
            assert!(!failure.contains("unanswered"), "{failure}");
        }
    }
}

#[track_caller]
fn act(uis: &Arc<dyn UisSeam>, act: UiAct) -> ActAnswer {
    let (answer, answered) = mpsc::channel();
    uis.act(
        act,
        Box::new(move |a| {
            let _ = answer.send(a);
        }),
    );
    answered
        .recv_timeout(Duration::from_secs(30))
        .expect("an answer")
}

/// Windows' COMMTIMEOUTS.
#[repr(C)]
struct CommTimeouts {
    read_interval: u32,
    read_multiplier: u32,
    read_constant: u32,
    write_multiplier: u32,
    write_constant: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn SetCommTimeouts(file: *mut c_void, timeouts: *const CommTimeouts) -> i32;
}

/// The test's own end of the way to the IC-7300 simulator, as `simulator_port_given` names it.
pub enum OwnEnd {
    /// Open for nobody else: it opens only where no other holds the port, before the program starts
    /// and once it has ended.
    SerialPort(File),
    Network(TcpStream),
}

/// How long a reading of the test's own end waits for a byte.
const BYTE_MAX: Duration = Duration::from_millis(50);
/// How long the simulator's address has to take a connection.
const CONNECT_MAX: Duration = Duration::from_secs(5);

impl OwnEnd {
    fn open(given: &str) -> io::Result<OwnEnd> {
        let Some(address) = simulator_address(given) else {
            return open_port(given).map(OwnEnd::SerialPort);
        };
        let stream = TcpStream::connect_timeout(&address, CONNECT_MAX)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(BYTE_MAX))?;
        Ok(OwnEnd::Network(stream))
    }

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            OwnEnd::SerialPort(port) => port.write_all(bytes),
            OwnEnd::Network(stream) => stream.write_all(bytes),
        }
    }

    /// The next byte; none where none came within BYTE_MAX.
    fn next_byte(&mut self) -> io::Result<Option<u8>> {
        let mut byte = [0];
        let count = match self {
            OwnEnd::SerialPort(port) => port.read(&mut byte)?,
            OwnEnd::Network(stream) => {
                // The wait only looks: Windows can lose what comes just as a read that takes it
                // runs out of time.
                match stream.peek(&mut byte) {
                    Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                    Ok(_) => stream.read(&mut byte)?,
                    Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => 0,
                    Err(e) => return Err(e),
                }
            }
        };
        Ok((count > 0).then_some(byte[0]))
    }
}

/// The serial port of this name; a reading ends after BYTE_MAX with nothing.
#[allow(unsafe_code, reason = "std sets no timeouts of a serial port")]
fn open_port(name: &str) -> io::Result<File> {
    let options = &mut OpenOptions::new();
    let options = options.read(true).write(true).share_mode(0);
    let port = options.open(format!(r"\\.\{name}"))?;
    let timeouts = CommTimeouts {
        read_interval: 0,
        read_multiplier: 0,
        read_constant: BYTE_MAX.as_millis() as u32,
        write_multiplier: 0,
        write_constant: 50,
    };
    // SAFETY: the handle is open, and Windows only reads the structure during the call.
    let set = unsafe { SetCommTimeouts(port.as_raw_handle(), &timeouts) };
    assert_ne!(set, 0, "the timeouts of {name}");
    Ok(port)
}

/// The IC-7300 simulator's own answer to a CI-V command, asked by the test at its own end: the data
/// after the command, empty for a command taken. It is asked `tries` times for 1 s each; a failed
/// write or read is no answer.
#[track_caller]
fn answer_within(port: &mut OwnEnd, command: &[u8], tries: u64) -> Option<Vec<u8>> {
    let ask = [&[0xFE, 0xFE, 0x94, 0xE0], command, &[0xFD]].concat();
    for _ in 0..tries {
        let _ = port.write_all(&ask);
        let until = Instant::now() + Duration::from_secs(1);
        let mut frame = Vec::new();
        while Instant::now() < until {
            let byte = match port.next_byte() {
                Ok(Some(byte)) => byte,
                Ok(None) => continue,
                // Also a connection the other end has closed: each reading of it ends at once.
                Err(_) => {
                    thread::sleep(BYTE_MAX);
                    continue;
                }
            };
            frame.push(byte);
            if byte != 0xFD {
                continue;
            }
            if let [0xFE, 0xFE, 0xE0, 0x94, body @ .., 0xFD] = &frame[..] {
                if body == [0xFB] {
                    return Some(Vec::new());
                }
                assert_ne!(body, [0xFA], "the simulator refused {command:02X?}");
                if let Some(data) = body.strip_prefix(command) {
                    return Some(data.to_vec());
                }
            }
            frame.clear();
        }
    }
    None
}

/// The test's own end at an address, with a listener of the test in the simulator's place.
mod own_end_at_an_address {
    use super::*;

    /// The listener's end of a connection, and the test's.
    fn connected() -> (TcpStream, OwnEnd) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
        let address = listener.local_addr().expect("its address").to_string();
        let own = OwnEnd::open(&address).expect("connected");
        let (simulator, _) = listener.accept().expect("the test's own end");
        (simulator, own)
    }

    /// As on the CI-V bus: the question comes back first, then the answer, here in two pieces with
    /// more than BYTE_MAX between them. The listener answers every question until the test's own end
    /// closes: on a busy PC an answer can come after its try has ended.
    #[test]
    fn a_question_gets_the_answer_that_comes_over_the_connection() {
        let (mut simulator, mut own) = connected();
        let answers = thread::spawn(move || {
            let answer = [0xFE, 0xFE, 0xE0, 0x94, 0x1C, 0x00, 0x01, 0xFD];
            let mut questions = Vec::new();
            let mut asked = [0; 7];
            while simulator.read_exact(&mut asked).is_ok() {
                questions.push(asked);
                // A write fails only once the test has its answer and has closed its end.
                let _ = simulator.write_all(&asked);
                let _ = simulator.write_all(&answer[..5]);
                thread::sleep(2 * BYTE_MAX);
                let _ = simulator.write_all(&answer[5..]);
            }
            questions
        });
        assert_eq!(answer_within(&mut own, &TRANSMITS, 10), Some(vec![1]));
        drop(own);
        let questions = answers.join().expect("the listener");
        assert_eq!(questions[0], [0xFE, 0xFE, 0x94, 0xE0, 0x1C, 0x00, 0xFD]);
    }

    /// No byte yet and the end of the connection are two things: a wait goes on after the first
    /// alone.
    #[test]
    fn a_connection_the_simulator_has_closed_is_an_error_and_gives_no_answer() {
        let (simulator, mut own) = connected();
        assert!(matches!(own.next_byte(), Ok(None)), "nothing yet");
        drop(simulator);
        assert!(own.next_byte().is_err(), "closed");
        assert_eq!(answer_within(&mut own, &TRANSMITS, 1), None);
    }

    #[test]
    fn an_address_where_nobody_listens_gives_an_error() {
        let port = free_port();
        // Bound without listening, so that no other program listens there meanwhile.
        let _held = bound_tcp(Ipv4Addr::LOCALHOST, port).expect("the port");
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        assert!(OwnEnd::open(&address.to_string()).is_err());
    }
}

/// Whether a sample of the band is not zero within STEP_MAX, heard at an input of the test's own
/// that is closed again. The band has noise at all times, so silence is the simulator's fault.
#[track_caller]
fn band_heard(sound: &BandSound) -> bool {
    let mut input = AudioInputSeam::open(&mut sound.clone(), INPUT);
    let not_zero = |data: &[u8]| {
        let (samples, _) = data.as_chunks::<4>();
        samples.iter().any(|s| f32::from_le_bytes(*s) != 0.0)
    };
    comes_within(STEP_MAX, || {
        assert_whole(sound);
        let events = input.events();
        events
            .iter()
            .any(|e| matches!(e, AudioInputEvent::Buffer(b) if not_zero(&b.data)))
    })
}

/// CI-V 1C 00: whether the radio transmits.
const TRANSMITS: [u8; 2] = [0x1C, 0x00];

/// The test's own end before the program starts, where the IC-7300 simulator answers: without it the
/// TestRun can judge nothing.
#[track_caller]
pub fn ic_7300_before_the_start(band_mode: OperatingMode) -> OwnEnd {
    let name = simulator_port_given();
    let prepare = prepare(band_mode);
    let mut port = OwnEnd::open(&name)
        .unwrap_or_else(|e| panic!("{prepare}. {name} is not there or not free: {e}"));
    assert!(
        answer_within(&mut port, &TRANSMITS, STEP_MAX.as_secs()).is_some(),
        "{prepare}. The IC-7300 simulator did not answer at {name} within {STEP_MAX:?}"
    );
    port
}

/// The simulator's answer to a CI-V command; where it gives none, the TestRun can judge nothing.
#[track_caller]
pub fn simulator_answers(port: &mut OwnEnd, command: &[u8]) -> Vec<u8> {
    answer_within(port, command, 10).unwrap_or_else(|| {
        panic!("inconclusive: the IC-7300 simulator did not answer {command:02X?}")
    })
}

/// Whether the simulator transmits, by its own answer.
#[track_caller]
pub fn simulator_transmits(port: &mut OwnEnd) -> bool {
    match simulator_answers(port, &TRANSMITS)[..] {
        [on] => on == 1,
        ref other => panic!("whether the simulator transmits: {other:02X?}"),
    }
}

/// An order to the simulator, in the words `ic7300_simulator.py` (class Tester) knows. The line
/// goes past the capture of the test's output, in one piece.
pub fn tester(does: &str) {
    let _ = stderr().write_all(format!("TESTER: {does}\n").as_bytes());
}

/// The program in service on the simulators, with the IC-7300 named and station A on 20 m. One
/// that is dropped without `close`, by a test that fails, is ended by the end of the PC's session,
/// so that the next test finds the port free.
pub struct OnSimulators {
    /// The serial port or the address given, which alone reaches the IC-7300 simulator.
    port: String,
    /// The OperatingMode of the band, which station A has for a QSO too.
    band_mode: OperatingMode,
    program: Option<ShackProgram>,
    uis: Arc<dyn UisSeam>,
    /// The exchanges with the radio, over every run of the shack.
    ends: Arc<Mutex<Vec<HamlibEnd>>>,
    session_ends: Arc<AtomicBool>,
    /// The band's sound, one over every run of the shack.
    sound: BandSound,
    /// What the present run of the shack has shown.
    pub shown: Shown,
    pub data_directory: PathBuf,
    folder: Option<TestFolder>,
}

impl OnSimulators {
    /// `band_mode` is the OperatingMode of the band simulator. The port is judged before all else,
    /// and both simulators are looked at before the program starts.
    #[track_caller]
    pub fn start(band_mode: OperatingMode) -> OnSimulators {
        let port = simulator_port_given();
        let prepare = prepare(band_mode);
        let sound = joined(&prepare);
        drop(ic_7300_before_the_start(band_mode));
        assert!(
            band_heard(&sound),
            "{prepare}. The band gave nothing but silence for {STEP_MAX:?}"
        );
        let folder = TestFolder::new();
        let directory = folder.join("data");
        // The test's own settings: PSK Reporter off, no UDPTarget, no LoTW station location.
        let settings = first_settings(format!("127.0.0.1:{}", free_port()));
        assert!(!settings.reception_reports_sent && !settings.psk_spots_read);
        assert!(settings.udp_targets.is_empty() && settings.lotw_station_locations.is_empty());
        put_settings(&directory, settings);

        let lock_file = folder.join("shack.lock");
        let on = on_the_pc(&sound, &port, directory.clone(), lock_file, || {
            Box::new(wsjt_rust_hamlib::LinkedHamlib::new())
        });
        let ends = Arc::clone(&on.hamlib_ends);
        let session_ends = Arc::clone(&on.pc_session_ends);
        let program = ShackProgram::start(on.seams);
        let uis = program.uis();
        let shown = Shown::follow(&uis).expect("the run goes on");
        let run = OnSimulators {
            port,
            band_mode,
            program: Some(program),
            uis,
            ends,
            session_ends,
            sound,
            shown,
            data_directory: directory,
            folder: Some(folder),
        };
        run.wait_in_service();

        // The link comes up: the IC-7300 named as the radio list offers it.
        let ic_7300 = || {
            let list = run.uis.radio_list();
            list.into_iter()
                .find(|c| c.kind == RadioKind::Cat && c.model.contains("IC-7300"))
        };
        run.until("the IC-7300 in the radio list", STEP_MAX, || {
            ic_7300().is_some()
        });
        let answer = run.save(vec![
            SettingChange::Radio(ic_7300()),
            SettingChange::SliceCount(1),
        ]);
        assert!(taken(&answer), "the radio named: {answer:?}");
        run.wait_active();
        let choose = StationAct::ChooseBand(ChooseBand {
            band: "20m".into(),
            dial_frequency_hz: None,
        });
        assert!(taken(&run.act(UiAct::Station(A, choose))));
        run
    }

    fn program(&self) -> &ShackProgram {
        self.program.as_ref().expect("the program runs")
    }

    /// Waits until this holds, while the band's sound is whole.
    #[track_caller]
    pub fn until(&self, what: &str, max: Duration, mut holds: impl FnMut() -> bool) {
        holds_within(what, max, || {
            assert_whole(&self.sound);
            holds()
        });
    }

    #[track_caller]
    fn wait_in_service(&self) {
        self.until("the shack in service", LIFE_MAX, || {
            self.program().life() == ShackLife::InService
        });
    }

    #[track_caller]
    fn wait_active(&self) {
        self.until("the link up and station A active", STEP_MAX, || {
            self.slice_live()
        });
    }

    #[track_caller]
    pub fn act(&self, asked: UiAct) -> ActAnswer {
        act(&self.uis, asked)
    }

    #[track_caller]
    fn save(&self, changes: Vec<SettingChange>) -> ActAnswer {
        save_anew_on_the_pc(
            || self.shown.revision(),
            |save| self.act(UiAct::Shack(ShackAct::SaveShack(save))),
            changes,
        )
    }

    pub fn slice_live(&self) -> bool {
        self.shown.last_station_value(StationValueName::SliceLive)
            == Some(StationValue::SliceLive(true))
    }

    /// A message of the band simulator decoded and ranked at station A since the mark.
    pub fn decoded_since(&self, mark: usize) -> bool {
        let decoded = |c: &UiChange| match c {
            UiChange::StationItem(A, sourced)
                if matches!(sourced.item, StationItem::RankedMessage(_)) =>
            {
                Some(())
            }
            _ => None,
        };
        !self.shown.all_from(mark, decoded).is_empty()
    }

    /// Every exchange with the radio that has ended, in order.
    pub fn exchanges(&self) -> Vec<HamlibEnd> {
        self.ends.lock().expect("the exchanges").clone()
    }

    /// One QSO, once Receive decodes the band: the CQ, the answer of the band simulator's station,
    /// and the QSO logged. Its call.
    #[track_caller]
    pub fn qso(&self) -> String {
        self.until("a message of the band decoded", STEP_MAX, || {
            self.decoded_since(0)
        });
        let cq = self.act(UiAct::Station(A, StationAct::StartCq(StartCQ)));
        assert!(taken(&cq), "StartCQ: {cq:?}");
        let mut wait = QsoWait::new(self.band_mode);
        let mut end = None;
        self.until("the QSO logged", QSO_MAX, || {
            end = wait.look(&self.shown, pc_now_ms());
            end.is_some()
        });
        match end.expect("the end of the wait") {
            QsoEnd::Kept(call) => call,
            end => panic!("{}", end.failure().expect("no QSO kept")),
        }
    }

    /// Nothing has transmitted since: no key was given, and the simulator answered no reading of
    /// its transmission with on.
    #[track_caller]
    pub fn nothing_transmitted_since(&self, from: usize) {
        let ends = self.exchanges().split_off(from);
        let transmits = |(x, a): &HamlibEnd| {
            matches!(x, HamlibExchange::Key { .. })
                || (*x == HamlibExchange::ReadTransmitting && *a == Ok(HamlibAnswer::Switch(true)))
        };
        let on = ends.iter().find(|end| transmits(end));
        assert_eq!(on, None, "nothing transmits");
        let read = |(x, a): &HamlibEnd| {
            *x == HamlibExchange::ReadTransmitting && *a == Ok(HamlibAnswer::Switch(false))
        };
        assert!(ends.iter().any(read), "the simulator says that it receives");
        let sending = self.shown.find(|c| match c {
            UiChange::StationValue(
                A,
                value @ (StationValue::OnAir(true)
                | StationValue::TuneOn(true)
                | StationValue::AutoOn(true)),
            ) => Some(value.clone()),
            _ => None,
        });
        assert_eq!(sending, None, "nothing transmits by itself");
    }

    /// The operator gives the shack another callsign: the shack ends, the release before the close
    /// of the link, and starts again. Returns once station A is active in the new run, with the
    /// exchanges that had ended when the run before had.
    #[track_caller]
    pub fn callsign_changed(&mut self, callsign: &str) -> usize {
        let from = self.exchanges().len();
        let answer = self.save(vec![SettingChange::Callsign(callsign.into())]);
        assert!(taken(&answer), "the callsign {callsign}: {answer:?}");
        self.until("the end of the run before", LIFE_MAX, || {
            self.shown.ended.load(Ordering::SeqCst)
        });
        let closed = self.released_before_closed(from);
        let started = Instant::now();
        loop {
            assert_eq!(self.program().start_refusal(), None);
            let uis = self.program().uis();
            if let Some(shown) = Shown::follow(&uis) {
                (self.uis, self.shown) = (uis, shown);
                break;
            }
            assert!(started.elapsed() < LIFE_MAX, "no new start of the shack");
            thread::sleep(Duration::from_millis(20));
        }
        self.wait_in_service();
        self.wait_active();
        assert_eq!(
            self.shown.last_shack_value(ShackValueName::Callsign),
            Some(ShackValue::Callsign(callsign.into()))
        );
        closed + 1
    }

    /// The link's release and close since `from`, in this order; the place of the close.
    #[track_caller]
    fn released_before_closed(&self, from: usize) -> usize {
        let since = self.exchanges().split_off(from);
        // The first close: a new run may have opened the link already.
        let closed = since.iter().position(|(x, _)| *x == HamlibExchange::Close);
        let closed = closed.unwrap_or_else(|| panic!("closed: {since:?}"));
        let released =
            |(x, a): &HamlibEnd| *x == HamlibExchange::Release && *a == Ok(HamlibAnswer::Done);
        assert!(
            since[..closed].iter().any(released),
            "released, then closed: {since:?}"
        );
        from + closed
    }

    /// The standing of the station of this call, as the first message it sends in this run of the
    /// shack is ranked.
    #[track_caller]
    pub fn standing_of(&self, call: &str) -> WorkedBeforeResult {
        let ranked = || {
            self.shown.find(|c| match c {
                UiChange::StationItem(A, sourced) => match &sourced.item {
                    StationItem::RankedMessage(ranked)
                        if sender(&ranked.decoded_message.content) == Some(call) =>
                    {
                        Some((**ranked).clone())
                    }
                    _ => None,
                },
                _ => None,
            })
        };
        let what = format!("inconclusive: {call} heard again");
        self.until(&what, HEARD_MAX, || ranked().is_some());
        let ranked = ranked().expect("its message");
        let content = &ranked.decoded_message.content;
        println!(
            "{call} heard again: {content}: {:?}",
            ranked.callsign_standing
        );
        ranked
            .callsign_standing
            .unwrap_or_else(|| panic!("a standing for {content}"))
    }

    /// The close: the program ends, the port is free and the simulator receives. The test has its own
    /// end then.
    #[track_caller]
    pub fn close(&mut self) -> OwnEnd {
        let _closing = self.act(UiAct::Shack(ShackAct::ShackCloseAnswer(ShackCloseAnswer)));
        self.until("the shack ended", LIFE_MAX, || {
            self.program().life() == ShackLife::Ended
        });
        let _ = self.program.take().expect("the program").wait();
        assert_whole(&self.sound);
        let name = &self.port;
        let mut port = OwnEnd::open(name)
            .unwrap_or_else(|e| panic!("{name} is free once the program has ended: {e}"));
        let transmits = simulator_transmits(&mut port);
        assert!(!transmits, "the simulator still transmits");
        port
    }

    /// The close after the QSO with this call, the release before the close of the link.
    #[track_caller]
    pub fn close_after(mut self, call: String) -> RunOnSimulators {
        let _port = self.close();
        let ends = self.exchanges();
        let keyed = ends
            .iter()
            .rposition(|(x, a)| matches!(x, HamlibExchange::Key { .. }) && a.is_ok());
        let keyed = keyed.unwrap_or_else(|| panic!("keyed for the QSO: {ends:?}"));
        self.released_before_closed(keyed);
        RunOnSimulators {
            _folder: self.folder.take().expect("the folder"),
            data_directory: self.data_directory.clone(),
            call,
        }
    }
}

impl Drop for OnSimulators {
    fn drop(&mut self) {
        let Some(program) = self.program.take() else {
            return;
        };
        self.session_ends.store(true, Ordering::SeqCst);
        let end = Instant::now() + LIFE_MAX;
        while program.life() != ShackLife::Ended {
            if Instant::now() > end {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let _ = program.wait();
    }
}

/// What a run on the simulators leaves for its test: the dataDirectory, in a folder kept
/// as long as this, and the call of the QSO kept.
pub struct RunOnSimulators {
    _folder: TestFolder,
    pub data_directory: PathBuf,
    pub call: String,
}

/// One run of the frame with a QSO. `set_mode` is the OperatingMode the operator sets at station A
/// before the CQ; `None` leaves the one the settings start with.
pub fn qso_on_the_simulators(set_mode: Option<OperatingMode>) -> RunOnSimulators {
    let run = OnSimulators::start(set_mode.unwrap_or(OperatingMode::Ft8));

    // The operator sets the OperatingMode, which the station shows.
    if let Some(operating_mode) = set_mode {
        let set = StationAct::SetOperatingMode(SetOperatingMode { operating_mode });
        let answer = run.act(UiAct::Station(A, set));
        assert!(taken(&answer), "the OperatingMode set: {answer:?}");
        run.until("the OperatingMode shown", STEP_MAX, || {
            run.shown
                .last_station_value(StationValueName::OperatingMode)
                == Some(StationValue::OperatingMode(operating_mode))
        });
    }
    let call = run.qso();
    run.close_after(call)
}

// Each test of this program that uses the frame judges its serial port before all else, so that its
// CQ never reaches the real IC-7300. No simulator is needed: the child stops at the port.

#[test]
fn the_qso_on_the_simulators_judges_its_port_before_the_sound() {
    judges_its_port_first(
        "tc_005_008_simulator::the_program_on_the_simulators_runs_a_qso_and_frees_the_port",
    );
}

#[test]
fn the_ft4_qso_on_the_simulators_judges_its_port_before_the_sound() {
    judges_its_port_first(
        "tc_000_001_ft4_simulator::\
         an_ft4_qso_started_on_the_simulators_is_carried_on_and_in_the_shack_log",
    );
}

#[test]
fn the_tests_of_a_lost_link_judge_their_port_before_the_sound() {
    for test in [
        "a_lost_link_is_shown_with_the_wait_and_a_start_transmits_nothing_without_a_halt",
        "a_link_that_is_back_has_the_stations_dial_and_radio_mode_without_an_act",
        "a_key_not_confirmed_halts_the_station_and_stays_when_the_radio_would_transmit_again",
    ] {
        judges_its_port_first(&format!("tc_000_005_radio_link::{test}"));
    }
}

#[test]
fn the_tests_of_another_callsign_judge_their_port_before_the_sound() {
    for test in [
        "a_station_worked_under_the_callsign_before_is_not_worked_under_the_new_one",
        "a_station_worked_under_the_first_callsign_is_worked_again_under_it_after_the_change_back",
    ] {
        judges_its_port_first(&format!("tc_000_015_callsign_changed::{test}"));
    }
}
