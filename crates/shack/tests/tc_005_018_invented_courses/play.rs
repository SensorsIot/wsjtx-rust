//! A course played on the assembled program and compared with the same QSO undisturbed.
//!
//! The clock goes by 100 ms where a message begins and after something has happened, and by up to
//! `LONG_STEP_MS` where nothing is due. The audio of each of his messages is made once.

use std::collections::{BTreeSet, HashMap};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use wsjt_rust_bandpicture::psk_spot_limits::HEARD_MAX;
use wsjt_rust_bandpicture::reception_report_limits::SEND_SECONDS;
use wsjt_rust_bandpicture::{FeedCondition, HearingCondition, PSKSpot};
use wsjt_rust_qso::{HaltQSO, Message};
use wsjt_rust_receive::operating_mode_figures::FT4_PERIOD_MS;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{
    DecodeDepth, OperatingMode, SettingChange, UDPMessage, UDPTarget, UpdateCountryFile,
    UpdateMostWanted,
};
use wsjt_rust_shack::{ShackLife, UiAct, UiChange};
use wsjt_rust_shacklog::UDPCondition;
use wsjt_rust_ui::{
    ActAnswer, RankedMessageRef, ShackAct, StationAct, StationChosen, StationItem, StationValue,
};

use super::invented::{own_start, Course, Thing, Wrong, GRID_MS};
use super::outside::{
    Answer, Asked, Broker, Outside, Question, Service, LOG, SECOND_LOG, SHUT_LOG,
};
use crate::common::adif::{adif_records, field};
use crate::common::program::{
    first_settings, log_file, page, put_settings, revision_conflict, taken, Band, PeriodAudio,
    RadioSetup, Start, TestProgram, CALLSIGN,
};
use crate::common::signal::signal;
use crate::common::web::Socket;
use crate::common::{receive, wait_until, HangGuard, TestFolder};

/// A round of our period and his.
const ROUND_MS: i64 = 2 * FT4_PERIOD_MS;
const LONG_STEP_MS: i64 = 1_000;
/// More than any act needs, also in a program that is slow on the test clock.
const ANSWERED_WITHIN_STEPS: usize = 120;
/// More than the two seconds in which Windows says that a connection is refused.
const CONNECTED_WITHIN: Duration = Duration::from_secs(6);
/// Longer than the shack takes to open the sound input again once it is back.
const HEARS_AGAIN_MS: i64 = 2 * ROUND_MS;
/// From the start of a period of ours: the tone sounds by then.
const BEGUN_MS: i64 = 500;
/// It ends after this.
const TONE_ENDS_MS: i64 = 5_300;
/// The radio is off the air by then.
const RECEIVES_MS: i64 = 6_100;
/// The next period of ours is near.
const BEFORE_OWN_MS: i64 = ROUND_MS - GRID_MS;

/// How long ago the last period of ours began.
fn into_own(at_ms: i64) -> i64 {
    (at_ms + FT4_PERIOD_MS).rem_euclid(ROUND_MS)
}

/// One message of ours as it went out, its times from the course's beginning.
#[derive(Debug, Clone, PartialEq)]
pub struct Sent {
    pub text: String,
    pub period_ms: i64,
    /// The start and the end of its tone; none where nothing sounded.
    pub tone: Option<(f64, f64)>,
}

/// The undisturbed QSOs, each with its messages.
pub type References = HashMap<(super::invented::Stretch, &'static str), Vec<Sent>>;

#[derive(Debug, Clone)]
pub struct Broken {
    /// The same words for every course that breaks it alike.
    pub rule: &'static str,
    pub what: String,
}

/// A thing that took effect.
#[derive(Debug, Clone, Copy)]
pub struct Effect {
    pub kind: usize,
    pub from_ms: i64,
    /// The end of what stayed open.
    pub to_ms: i64,
    pub in_transmission: bool,
    pub between_messages: bool,
}

pub struct Played {
    pub broken: Option<Broken>,
    pub sent: Vec<Sent>,
    pub effects: Vec<Effect>,
    /// The course in plain words.
    pub log: Vec<String>,
}

/// What the UIs were given since the course began, or since the program did where it says so.
#[derive(Default)]
struct Seen {
    sent: Vec<Message>,
    /// The last message heard of each text, since the program's start, with its period.
    ranked: HashMap<String, (RankedMessageRef, i64)>,
    kept: Vec<String>,
    receivers: BTreeSet<String>,
    most_receivers: usize,
    /// He hears others and not us.
    hears_others: bool,
    report_lost: bool,
    log_shut: bool,
    /// Since the program's start.
    message_to_send: Option<String>,
}

impl Seen {
    fn take(&mut self, change: &UiChange) {
        match change {
            UiChange::StationItem(_, sourced) => match &sourced.item {
                StationItem::SentMessage(message) => self.sent.push(message.clone()),
                StationItem::QsoKept(kept) => self.kept.push(kept.qso.call.clone()),
                StationItem::RankedMessage(ranked) => {
                    let decoded = &ranked.decoded_message;
                    let reference = RankedMessageRef {
                        source: sourced.source.unwrap_or(0),
                        message_number: decoded.message_number,
                        dxpedition_addressee: ranked.dxpedition_addressee,
                    };
                    let heard = (reference, decoded.period_start_ms);
                    self.ranked.insert(decoded.content.clone(), heard);
                }
                _ => {}
            },
            UiChange::StationValue(_, value) => match value {
                StationValue::HeardByReceivers(receivers) => {
                    self.most_receivers = self.most_receivers.max(receivers.len());
                    let callsigns = receivers.iter().map(|receiver| receiver.callsign.clone());
                    self.receivers.extend(callsigns);
                }
                StationValue::OtherStationHearing(Some(hearing)) => {
                    self.hears_others |= hearing.condition == HearingCondition::No;
                }
                StationValue::ReceptionReportLost(lost) => self.report_lost |= lost,
                StationValue::MessageToSend(message) => self.message_to_send.clone_from(message),
                StationValue::UdpConditions(conditions) => {
                    let shut = |port: i64| port == i64::from(SHUT_LOG);
                    self.log_shut |= conditions
                        .iter()
                        .any(|c| shut(c.port) && c.condition == UDPCondition::SocketUnavailable);
                }
                _ => {}
            },
            UiChange::ShackValue(_) | UiChange::Station(..) => {}
        }
    }

    fn course_begins(&mut self) {
        *self = Seen {
            ranked: std::mem::take(&mut self.ranked),
            message_to_send: self.message_to_send.take(),
            ..Seen::default()
        };
    }
}

/// His audio, made once for each message.
fn audio_of(text: &str) -> Arc<PeriodAudio> {
    static MADE: OnceLock<Mutex<HashMap<String, Arc<PeriodAudio>>>> = OnceLock::new();
    let made = MADE.get_or_init(Mutex::default);
    let known = made.lock().expect("the audio made").get(text).cloned();
    known.unwrap_or_else(|| {
        let signals = [signal(text, 1200.0).snr(-5.0)];
        let audio = Arc::new(Band::audio(OperatingMode::Ft4, &signals, 1));
        let mut made = made.lock().expect("the audio made");
        Arc::clone(made.entry(text.to_owned()).or_insert(audio))
    })
}

fn log_target(port: u16) -> UDPTarget {
    UDPTarget {
        address: "127.0.0.1".into(),
        port: port.into(),
        enabled: true,
        messages: vec![
            UDPMessage::Heartbeat,
            UDPMessage::Status,
            UDPMessage::Decode,
            UDPMessage::Clear,
            UDPMessage::QsoLogged,
            UDPMessage::LoggedAdif,
        ],
        multicast_ttl: 1,
        multicast_interface: None,
    }
}

fn targets(ports: &[u16]) -> SettingChange {
    SettingChange::UdpTargets(ports.iter().copied().map(log_target).collect())
}

/// The assembled program with its OutsideThings, in FT4 on 20 m, and the operator at it.
pub struct Player {
    p: TestProgram,
    outside: Outside,
    seen: Seen,
    coming: Receiver<Arc<UiChange>>,
    /// The start of his first message.
    begins_ms: i64,
    /// The records of the log file so far.
    records: usize,
    pages: Vec<Socket>,
    /// The acts of the course whose answers have not been waited for.
    answers: Vec<Receiver<ActAnswer>>,
    reads: Option<JoinHandle<usize>>,
    /// What a course does with the ExternalLogs is to be taken back.
    logs_changed: bool,
    next_proof: usize,
    /// The receiver whose spot ends a batch of spots, by the kind of the batch.
    proofs: HashMap<usize, String>,
    pages_opened: usize,
    pages_closed: usize,
    /// A message of ours began while a broker had not answered the handshake.
    handshake_open: bool,
    /// The shack has seen that the broker refuses the connection.
    is_refused: bool,
    log: Vec<(i64, String)>,
    /// The last one, so that the folder goes after the program.
    _folder: TestFolder,
}

impl Player {
    pub fn new() -> Player {
        let folder = TestFolder::new();
        let outside = Outside::new();
        let mut start = Start::in_folder(&folder, RadioSetup::Cat);
        let mut settings = first_settings("127.0.0.1:8080".into());
        settings.psk_spots_read = true;
        settings.reception_reports_sent = true;
        settings.decode_depth = DecodeDepth::Fast;
        settings.udp_targets = vec![log_target(LOG)];
        put_settings(&start.data_directory, settings);
        let of_course = outside.clone();
        start.put_in = Some(Box::new(move |seams, clock, pace| {
            of_course.put_in(seams, clock, pace);
        }));
        let p = TestProgram::start_active(&start);
        let answer = p.set_mode(A, OperatingMode::Ft4);
        assert!(taken(&answer), "FT4: {answer:?}");
        p.run_until("FT4 at the radio", |p| {
            let dial = p.cat.get(|c| c.dial_hz);
            p.operating_mode(A) == Some(OperatingMode::Ft4) && p.dial_shown(A) == Some(dial)
        });
        let (changes, coming) = mpsc::channel();
        let mut seen = Seen::default();
        for change in p.uis.follow(changes) {
            seen.take(&change);
        }
        Player {
            p,
            outside,
            seen,
            coming,
            begins_ms: 0,
            records: 0,
            pages: Vec::new(),
            answers: Vec::new(),
            reads: None,
            logs_changed: false,
            next_proof: 0,
            proofs: HashMap::new(),
            pages_opened: 0,
            pages_closed: 0,
            handshake_open: false,
            is_refused: false,
            log: Vec::new(),
            _folder: folder,
        }
    }

    // --- The clock.

    fn now(&self) -> i64 {
        self.p.clock.now()
    }

    /// The time of the course.
    fn at(&self) -> i64 {
        self.now() - self.begins_ms
    }

    fn step(&mut self, ms: i64) {
        self.p.run_by(ms, ms);
        self.outside.downloads_come();
        while let Ok(change) = self.coming.try_recv() {
            self.seen.take(&change);
        }
    }

    fn run_to(&mut self, now_ms: i64) {
        while self.now() < now_ms {
            // Back on the grid first.
            let off = GRID_MS - self.now().rem_euclid(GRID_MS);
            let step = if off < GRID_MS { off } else { LONG_STEP_MS };
            self.step(step.min(now_ms - self.now()));
        }
    }

    /// Every thread has done what was sent to it, the clock as it is now.
    fn settles(&mut self) {
        let over = || self.p.life() == ShackLife::Ended;
        self.p.pace.follow(0, || {}, over);
        while let Ok(change) = self.coming.try_recv() {
            self.seen.take(&change);
        }
    }

    /// What the course has written down, for one that ended by a panic.
    pub fn log_so_far(&self) -> Vec<String> {
        in_order(self.log.clone())
    }

    fn says(&mut self, line: impl Into<String>) {
        self.log.push((self.at(), line.into()));
    }

    // --- The operator between the courses.

    /// The answer to an act. It comes with the clock standing; a program that waits on the test
    /// clock gives it when the clock goes on.
    #[track_caller]
    fn answer(&mut self, answered: &Receiver<ActAnswer>) -> ActAnswer {
        for _ in 0..ANSWERED_WITHIN_STEPS {
            for _ in 0..50 {
                if let Some(answer) = receive(answered, Duration::ZERO) {
                    return answer;
                }
                // An update asked for while another's answer was open begins only now.
                self.outside.downloads_end();
            }
            self.step(LONG_STEP_MS);
        }
        panic!("the answer to an act did not come");
    }

    #[track_caller]
    fn saves(&mut self, change: SettingChange) {
        for _ in 0..5 {
            let saved = self.p.save_later(vec![change.clone()]);
            let answer = self.answer(&saved);
            self.settles();
            if taken(&answer) {
                return;
            }
            assert!(revision_conflict(&answer), "{change:?}: {answer:?}");
        }
        panic!("the revision keeps changing");
    }

    /// Opens the pages that a course closes and brings the send moment of the reports to its place;
    /// then goes on to the start of a period of his.
    fn prepare(&mut self, course: &Course) {
        let has = |is_it: fn(&Thing) -> bool| course.things.iter().find(|(_, t)| is_it(t));
        let pages = match () {
            () if has(|t| *t == Thing::PageCloses).is_some() => 2,
            () if has(|t| *t == Thing::LastPageCloses).is_some() => 1,
            () => 0,
        };
        self.pages = (0..pages).map(|_| page(&self.p)).collect();
        let next = |ms: i64| (ms.div_euclid(ROUND_MS) + 1) * ROUND_MS;
        let is_report = |t: &Thing| matches!(t, Thing::Collector(_) | Thing::CollectorTakesNothing);
        match has(is_report) {
            None => self.begins_ms = next(self.now() + LONG_STEP_MS),
            Some((at, _)) => {
                // The reports go out this long after they are allowed, one step after the thing.
                let sent_after = SEND_SECONDS * 1000 - GRID_MS - at;
                self.begins_ms = next(self.now() + LONG_STEP_MS + sent_after);
                self.saves(SettingChange::ReceptionReportsSent(false));
                self.run_to(self.begins_ms - sent_after);
                self.saves(SettingChange::ReceptionReportsSent(true));
                // Nobody listens in the two minutes until then, which saves the time to decode them.
                self.p.audio.input_there(false);
                self.run_to(self.begins_ms - HEARS_AGAIN_MS);
                self.p.audio.input_there(true);
            }
        }
        for (round, text) in course.his_messages().iter().enumerate() {
            let start = self.begins_ms + round as i64 * ROUND_MS;
            self.p
                .band
                .put_audio(start, OperatingMode::Ft4, audio_of(text));
        }
        self.run_to(self.begins_ms);
        assert!(self.p.receive_ready(A), "the station receives again");
        self.settles();
        self.seen.course_begins();
        self.proofs.clear();
        (self.pages_opened, self.pages_closed) = (0, 0);
        (self.handshake_open, self.is_refused) = (false, false);
        self.log.clear();
    }

    // --- The course.

    /// Plays the course. Without `references` nothing is compared: it is an undisturbed one.
    pub fn play(&mut self, course: &Course, references: Option<&References>) -> Played {
        self.prepare(course);
        let first = &course.his_messages()[0];
        let mut things = course.things.iter().peekable();
        let mut fine_until = 0;
        let mut is_chosen = false;
        let ends_ms = course.ends_ms();
        while self.at() < ends_ms {
            let now = self.at();
            let mut waits_for_broker = None;
            while let Some((_, thing)) = things.next_if(|(at, _)| *at <= now) {
                self.says(thing.words());
                self.happens(*thing, course);
                fine_until = now + 3 * GRID_MS;
                if let Thing::Spots(broker) = thing {
                    waits_for_broker = Some(*broker);
                }
            }
            let next_thing = things.peek().map_or(ends_ms, |(at, _)| *at);
            self.step(
                self.step_ms(now, fine_until)
                    .min(next_thing - now)
                    .min(ends_ms - now),
            );
            // What the network of the PC does takes its own time, and the clock stands meanwhile.
            match waits_for_broker {
                Some(Broker::Refuses) => {
                    self.is_refused = comes(|| self.outside.feed() == FeedCondition::Error);
                }
                Some(Broker::Silent) => {
                    comes(|| self.outside.is_connected());
                }
                _ => {}
            }
            // A message of ours begins and the handshake has no answer yet.
            let begins = (GRID_MS..=BEGUN_MS).contains(&into_own(self.at()));
            if begins && self.outside.feed() == FeedCondition::Connecting {
                self.handshake_open |= self.outside.is_connected();
            }
            let heard = self.seen.ranked.get(first);
            if let Some((ranked_message, _)) =
                heard.filter(|(_, period)| !is_chosen && *period == self.begins_ms)
            {
                let act = StationAct::StationChosen(StationChosen {
                    ranked_message: *ranked_message,
                });
                self.answers.push(self.p.act_later(UiAct::Station(A, act)));
                is_chosen = true;
                self.says(format!(
                    "the operator chooses {}, heard with '{first}'",
                    course.his
                ));
            }
        }
        // The record is written in the step after the tone's end.
        self.step(GRID_MS);
        self.step(GRID_MS);
        let life = self.p.life();
        let reads = self.reads_end();
        let sent = self.sent();
        let reference = references.map(|all| &all[&(course.stretch, course.his)][..course.own]);
        let effects = reference.map_or(Vec::new(), |r| self.effects(course, r, reads));
        let logged = (self.seen.kept.clone(), self.new_records());
        let mut broken = reference.and_then(|reference| judged(reference, &sent));
        if course.is_whole() && broken.is_none() {
            broken = judged_log(course.his, &logged);
        }
        if life != ShackLife::InService {
            broken = broken.or(Some(Broken {
                rule: "the shack stays in service",
                what: format!("the shack is in {life:?}"),
            }));
        }
        let log = self.words(&sent, course);
        // After a broken course the program is not used again, and what it still waits for would hide
        // what broke.
        match &broken {
            None => self.cleans_up(),
            Some(_) => self.outside.let_go(),
        }
        Played {
            broken,
            sent,
            effects,
            log,
        }
    }

    fn step_ms(&self, now: i64, fine_until: i64) -> i64 {
        if now < fine_until {
            return GRID_MS;
        }
        let into_own = into_own(now);
        // Our message begins; it sounds; it ends and the radio receives again; he is heard.
        for (until, step) in [
            (BEGUN_MS, GRID_MS),
            (TONE_ENDS_MS, LONG_STEP_MS),
            (RECEIVES_MS, 2 * GRID_MS),
            (BEFORE_OWN_MS, LONG_STEP_MS),
        ] {
            if into_own < until {
                return step.min(until - into_own);
            }
        }
        GRID_MS
    }

    fn happens(&mut self, thing: Thing, course: &Course) {
        match thing {
            Thing::Spots(broker) => self.outside.attempt(broker),
            Thing::LateSpots | Thing::WrongSpots(_) | Thing::FarTooManySpots => {
                let spots = self.spots(thing, course.his);
                self.outside.spots_come(spots);
            }
            Thing::Collector(answer) => self.outside.collector_answers(answer),
            Thing::CollectorTakesNothing => self.outside.collector_takes_nothing(),
            Thing::Update(service, answer, content) => {
                let status = if answer == Answer::Error { 503 } else { 200 };
                self.outside.answers(service, answer, content, status);
                let act = match service {
                    Service::ClubLog => ShackAct::UpdateMostWanted(UpdateMostWanted),
                    Service::CountryFiles => ShackAct::UpdateCountryFile(UpdateCountryFile),
                };
                self.answers.push(self.p.act_later(UiAct::Shack(act)));
            }
            Thing::LogAdded => self.logs_become(&[LOG, SECOND_LOG]),
            Thing::LogRemoved => self.logs_become(&[]),
            Thing::LogShut => self.logs_become(&[LOG, SHUT_LOG]),
            Thing::LogRefuses => self.outside.log_refuses(),
            Thing::LogFloods => self.outside.log_floods(),
            Thing::PageOpens => {
                self.pages.push(page(&self.p));
                self.pages_opened += 1;
            }
            Thing::PageCloses | Thing::LastPageCloses => {
                let page = self.pages.pop().expect("a page is open");
                page.closes();
                self.pages_closed += 1;
            }
            Thing::Reads => {
                let origin = self.p.program().origin().expect("the origin");
                self.reads = Some(thread::spawn(move || read_burst(&origin)));
            }
        }
    }

    fn logs_become(&mut self, ports: &[u16]) {
        self.logs_changed = true;
        let saved = self.p.save_later(vec![targets(ports)]);
        self.answers.push(saved);
    }

    /// The spots of the thing, and as the last one a right one of a receiver of its own, which
    /// the page shows once the band picture has taken all of them.
    fn spots(&mut self, thing: Thing, his: &str) -> Vec<PSKSpot> {
        let now = self.now() / 1000;
        let spot = |receiver: String, seconds: i64| PSKSpot {
            heard_callsign: CALLSIGN.into(),
            receiver,
            receiver_grid_square: Some("EN37".into()),
            operating_mode: Some(wsjt_rust_bandpicture::OperatingMode::Ft4),
            band: Some("20m".into()),
            sent_seconds: seconds,
            snr_db: Some(-12),
        };
        let mut spots: Vec<PSKSpot> = match thing {
            Thing::LateSpots => {
                let of_period = |period: i64| {
                    (0..4).map(move |n| (format!("D{n}LATE"), now - 15 * period - 60))
                };
                let late = (0..20).rev().flat_map(of_period);
                late.map(|(receiver, seconds)| spot(receiver, seconds))
                    .collect()
            }
            Thing::FarTooManySpots => {
                // They go again soon: a spot counts for ten minutes.
                let all = 0..2 * HEARD_MAX as i64;
                all.map(|n| spot(format!("D{n}MANY"), now - 560 - n % 30))
                    .collect()
            }
            Thing::WrongSpots(wrong) => {
                let mut wrongs = vec![spot("D1WRONG".into(), now), spot(his.into(), now)];
                for spot in &mut wrongs {
                    match wrong {
                        Wrong::Callsign => spot.heard_callsign = "G4ZZZ".into(),
                        Wrong::Band => spot.band = Some("40m".into()),
                        Wrong::Time => spot.sent_seconds = now + 86_400,
                    }
                }
                wrongs
            }
            other => panic!("no spots: {other:?}"),
        };
        let proof = format!("P{}ROOF", self.next_proof);
        self.next_proof += 1;
        spots.push(spot(proof.clone(), now));
        self.proofs.insert(thing.kind(), proof);
        spots
    }

    // --- What the course brought.

    fn sent(&self) -> Vec<Sent> {
        let tones = self.p.audio.tones();
        let begins = self.begins_ms as f64;
        let of_message = |message: &Message| {
            let period_ms = message.period_start_ms - self.begins_ms;
            let period = period_ms as f64..(period_ms + FT4_PERIOD_MS) as f64;
            let tones = tones.iter().rev();
            let tones = tones.map(|tone| (tone.from_ms - begins, tone.to_ms - begins));
            let tone = tones
                .take_while(|(from, _)| *from >= 0.0)
                .filter(|(from, _)| period.contains(from))
                .last();
            Sent {
                text: message.content.clone(),
                period_ms,
                tone,
            }
        };
        self.seen.sent.iter().map(of_message).collect()
    }

    /// The callsigns of the records the log file has got.
    fn new_records(&mut self) -> Vec<String> {
        let text = std::fs::read_to_string(log_file(&self.p.data_directory));
        let records = adif_records(&text.unwrap_or_default());
        let new = records.iter().skip(self.records);
        let calls = new.map(|r| field(r, "call").unwrap_or_default().to_owned());
        let calls = calls.collect();
        self.records = records.len();
        calls
    }

    /// The things that took effect, each with how long it did.
    fn effects(&self, course: &Course, reference: &[Sent], reads: usize) -> Vec<Effect> {
        let ends_ms = course.ends_ms();
        let questions = self.outside.questions();
        // The question open when a message of ours was due.
        let open = |asked: Asked, from_ms: i64| {
            let mut of_it = questions.iter().filter(|q| q.asked == asked);
            let span = |q: &Question| {
                let answered = q.answered_ms.map(|ms| ms - self.begins_ms);
                (q.at_ms - self.begins_ms, answered.unwrap_or(ends_ms))
            };
            let question = of_it.find(|q| span(q).0 >= from_ms)?;
            let (from, to) = span(question);
            let mut dues = reference.iter().filter_map(|sent| sent.tone);
            dues.any(|(due, _)| from as f64 <= due && due < to as f64)
                .then_some((from, to))
        };
        let answered = |asked: Asked| {
            let mut of_it = questions.iter().filter(|q| q.asked == asked);
            of_it.any(|q| q.answered_ms.is_some())
        };
        let mut effects = Vec::new();
        for &(at, thing) in &course.things {
            let came = |came: bool| came.then_some((at, at));
            let is_proven = || {
                let proof = self.proofs.get(&thing.kind());
                proof.is_some_and(|proof| self.seen.receivers.contains(proof))
            };
            let span = match thing {
                Thing::Spots(Broker::Refuses) => came(self.is_refused),
                Thing::Spots(Broker::Unnamed(Answer::Error)) => came(answered(Asked::SpotsBroker)),
                Thing::Spots(Broker::Silent) => self.handshake_open.then(|| {
                    let mut dues = reference.iter().filter_map(|sent| sent.tone);
                    let due = dues.find(|(due, _)| *due > at as f64);
                    (at, due.map_or(at, |(due, _)| due.ceil() as i64))
                }),
                Thing::Spots(_) => open(Asked::SpotsBroker, at),
                Thing::LateSpots | Thing::WrongSpots(Wrong::Band | Wrong::Time) => {
                    came(is_proven())
                }
                Thing::WrongSpots(Wrong::Callsign) => came(is_proven() && self.seen.hears_others),
                Thing::FarTooManySpots => came(self.seen.most_receivers == HEARD_MAX),
                Thing::Collector(Answer::Error) | Thing::CollectorTakesNothing => {
                    came(self.seen.report_lost)
                }
                Thing::Collector(_) => open(Asked::Collector, at),
                Thing::Update(service, ..) if thing.holds_an_answer() => {
                    open(Asked::Of(service), at)
                }
                Thing::Update(service, ..) => came(answered(Asked::Of(service))),
                Thing::LogAdded => came(self.outside.log_is_open(SECOND_LOG)),
                Thing::LogRemoved => came(!self.outside.log_is_open(LOG)),
                Thing::LogShut => came(self.seen.log_shut),
                Thing::LogRefuses => came(self.outside.refused_datagrams() > 0),
                Thing::LogFloods => came(self.outside.flood_datagrams() > 0),
                Thing::PageOpens => came(self.pages_opened > 0),
                Thing::PageCloses | Thing::LastPageCloses => came(self.pages_closed > 0),
                Thing::Reads => came(reads == READS),
            };
            let Some((from_ms, to_ms)) = span else {
                continue;
            };
            let tones = reference.iter().filter_map(|sent| sent.tone);
            let (mut in_transmission, mut between_messages) = (false, true);
            for (tone_from, tone_to) in tones {
                in_transmission |= from_ms as f64 <= tone_to && tone_from <= to_ms as f64;
                between_messages &= !(tone_from..=tone_to).contains(&(from_ms as f64));
            }
            effects.push(Effect {
                kind: thing.kind(),
                from_ms,
                to_ms,
                in_transmission,
                between_messages,
            });
        }
        effects
    }

    /// The course in plain words, in the order of time.
    fn words(&self, sent: &[Sent], course: &Course) -> Vec<String> {
        let mut lines = self.log.clone();
        for (round, text) in course.his_messages().iter().enumerate() {
            let at = round as i64 * ROUND_MS;
            if at < course.ends_ms() {
                lines.push((at, format!("{} sends '{text}'", course.his)));
            }
        }
        for message in sent {
            let Sent { text, tone, .. } = message;
            match tone {
                Some((from, to)) => {
                    lines.push((*from as i64, format!("we begin to send '{text}'")));
                    lines.push((*to as i64, format!("'{text}' has ended")));
                }
                None => lines.push((message.period_ms, format!("'{text}' has no sound"))),
            }
        }
        in_order(lines)
    }

    // --- After the course.

    /// The burst has its answers: how many of them were as they should be.
    fn reads_end(&mut self) -> usize {
        let Some(reads) = self.reads.take() else {
            return 0;
        };
        wait_until("the answers to the reads", || reads.is_finished());
        reads.join().unwrap_or(0)
    }

    /// Leaves the program ready for the next course: no page is open, no answer is awaited and no QSO
    /// runs.
    fn cleans_up(&mut self) {
        self.outside.let_go();
        self.pages.clear();
        for answered in std::mem::take(&mut self.answers) {
            self.answer(&answered);
        }
        if std::mem::take(&mut self.logs_changed) {
            self.saves(targets(&[LOG]));
        }
        let halt = StationAct::HaltQso(HaltQSO);
        let halted = self.p.act_later(UiAct::Station(A, halt));
        self.answer(&halted);
        self.settles();
        let limit = self.now() + 2 * ROUND_MS;
        while self.p.keyed() || self.seen.message_to_send.is_some() {
            assert!(self.now() < limit, "the QSO did not end after its course");
            self.step(GRID_MS);
        }
    }
}

/// Whether it comes with the clock standing. A program that waits on the test clock does nothing
/// until the course goes on.
fn comes(mut holds: impl FnMut() -> bool) -> bool {
    let mut guard = HangGuard::new(CONNECTED_WITHIN);
    while !holds() {
        if guard.is_over() {
            return false;
        }
        thread::sleep(Duration::from_millis(5));
    }
    true
}

fn in_order(mut lines: Vec<(i64, String)>) -> Vec<String> {
    lines.sort_by_key(|(at, _)| *at);
    let line = |(at, what): (i64, String)| format!("{:5.1} s: {what}", at as f64 / 1000.0);
    lines.into_iter().map(line).collect()
}

/// The requests of a burst: those of a page, and those of the agent.
const PAGE_READS: usize = 9;
const AGENT_READS: usize = 3;
pub const READS: usize = PAGE_READS + AGENT_READS;

/// Many requests that only read, as fast as they are answered; how many were answered well.
fn read_burst(origin: &str) -> usize {
    let address = origin.trim_start_matches("http://");
    let answered = |request: String| {
        let mut stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        stream.write_all(request.as_bytes())?;
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer)?;
        Ok::<_, std::io::Error>(String::from_utf8_lossy(&answer).into_owned())
    };
    let page = |n: usize| {
        let path = ["/shack/radio_list", "/", "/shack/radio_list"][n % 3];
        format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n")
    };
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"wsjt_rust_read","arguments":{"view":"radio_list"}}}"#;
    let agent = format!(
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\
         Content-Type: application/json\r\nMCP-Protocol-Version: 2025-11-25\r\n\
         Content-Length: {}\r\n\r\n{call}",
        call.len()
    );
    let is_good = |answer: &String| answer.starts_with("HTTP/1.1 200 ");
    let pages = (0..PAGE_READS).map(page).filter_map(|r| answered(r).ok());
    let agents = (0..AGENT_READS).filter_map(|_| answered(agent.clone()).ok());
    let agents = agents.filter(|answer| answer.contains(r#""isError":false"#));
    pages.chain(agents).filter(is_good).count()
}

/// One rule, since the same fault makes a message late in one course and missing in a shorter one.
const NOT_AS_DUE: &str = "a message is missing, late or another";

/// The first message that is not as in the undisturbed QSO.
fn judged(reference: &[Sent], sent: &[Sent]) -> Option<Broken> {
    let seconds = |ms: f64| format!("{:.1} s", ms / 1000.0);
    for (at, due) in reference.iter().enumerate() {
        let text = &due.text;
        let begins = due.tone.map_or(0.0, |(from, _)| from);
        let was_due = format!("our message '{text}', due at {}", seconds(begins));
        let broken = |rule, what: String| Some(Broken { rule, what });
        let Some(is) = sent.get(at) else {
            return broken(NOT_AS_DUE, format!("{was_due}, is missing"));
        };
        if is.text != *text && is.period_ms != due.period_ms {
            return broken(NOT_AS_DUE, format!("{was_due}, is missing"));
        }
        if is.text != *text {
            let what = format!("{was_due}, is another: '{}'", is.text);
            return broken(NOT_AS_DUE, what);
        }
        let Some((from, to)) = is.tone else {
            return broken(NOT_AS_DUE, format!("{was_due}, has no sound"));
        };
        let (due_from, due_to) = due.tone.expect("a reference with its sound");
        if is.period_ms != due.period_ms || (from - due_from).abs() > 1.0 {
            let what = format!("{was_due}, is late: it begins at {}", seconds(from));
            return broken(NOT_AS_DUE, what);
        }
        if (to - due_to).abs() > 1.0 {
            let what = format!(
                "{was_due}, is cut short: it ends at {} and not at {}",
                seconds(to),
                seconds(due_to)
            );
            return broken("a message is cut short", what);
        }
    }
    sent.get(reference.len()).map(|more| Broken {
        rule: "a message too many",
        what: format!("our message '{}' was not due", more.text),
    })
}

/// The QSO is logged once: on the page and in the file.
fn judged_log(his: &str, (page, file): &(Vec<String>, Vec<String>)) -> Option<Broken> {
    let once = |calls: &[String]| matches!(calls, [call] if call == his);
    if once(page) && once(file) {
        return None;
    }
    let rule = match page.len().max(file.len()) {
        0 => "the end of the QSO: it is not logged",
        _ => "the end of the QSO: it is not logged once",
    };
    Some(Broken {
        rule,
        what: format!(
            "the QSO with {his} is not logged once at its end: the page shows {page:?} logged, and \
             the log file has got {file:?}"
        ),
    })
}

/// The undisturbed QSOs of `courses`, played in one program.
pub fn references(courses: &[Course]) -> References {
    let mut player = Player::new();
    let mut all = References::new();
    for course in courses {
        let Played {
            broken, sent, log, ..
        } = player.play(course, None);
        let log = log.join("\n  ");
        assert!(broken.is_none(), "undisturbed: {broken:?}\n  {log}");
        let texts: Vec<&str> = sent.iter().map(|sent| sent.text.as_str()).collect();
        let starts: Vec<i64> = sent.iter().map(|sent| sent.period_ms).collect();
        let due: Vec<i64> = (0..course.own).map(own_start).collect();
        assert_eq!(starts, due, "our messages undisturbed: {texts:?}");
        let last = if course.own == 3 { " 73" } else { " RR73" };
        assert!(
            texts.last().is_some_and(|text| text.ends_with(last)),
            "{texts:?}"
        );
        all.insert((course.stretch, course.his), sent);
    }
    all
}
