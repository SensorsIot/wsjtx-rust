//! The OutsideThings of a course: the names of the network, the broker of the spots, PSK Reporter's
//! collector, Club Log, country-files.com and the ExternalLogs. Each does what the course says from
//! the moment it says so, and is as it should be again after `let_go`.
//!
//! The band picture has the product's own PSKSpotLink. It makes no attempt before a course gives it
//! one ('Outside::attempt'), and invented spots come beside its own.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use wsjt_rust_bandpicture::reception_report_link::COLLECTOR_HOST;
use wsjt_rust_bandpicture::{
    BuiltInRoots, FeedCondition, FeedInputs, MonotonicMs, NameResolutionSeam, PSKSpot, PSKSpotLink,
    PskSpotsSeam,
};
use wsjt_rust_settings::{
    AnswerBody, CountryFileDownload, CountryFileQuery, CountryFileSeam, MostWantedDownload,
    MostWantedListSeam, MostWantedQuery,
};
use wsjt_rust_shack::ProgramSeams;
use wsjt_rust_shacklog::{LinkOpening, UdpLink, UdpOpening, UdpSeam};

use crate::common::program::{free_port, TestPace};
use crate::common::TestClock;

/// A name that nobody has. The thread that resolves it waits on the test clock, for as many ms as the
/// port says: so product code that holds a NameResolutionSeam can be made slow, on any thread.
pub const WAITS: &str = "waits-on-the-test-clock";
/// The same for product code that holds an UdpLink: a datagram of this text, a space and the ms.
const WAITS_AT_SEND: &str = WAITS;

/// The ports of the ExternalLogs. The first is there in every course.
pub const LOG: u16 = 2237;
pub const SECOND_LOG: u16 = 2238;
/// It cannot be opened.
pub const SHUT_LOG: u16 = 2239;

/// How many datagrams an ExternalLog that sends far too much gives at each look.
const FLOOD: usize = 2_000;

/// How long an answer takes that is not late.
const PROMPT_MS: i64 = 300;

/// How a question to a name server, to Club Log or to country-files.com is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// As it should be, after so many ms.
    After(i64),
    /// With an error, at once.
    Error,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    ClubLog,
    CountryFiles,
}

/// What is in the answer of Club Log or country-files.com.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    List,
    NoList,
    /// The product's download gives the status alone.
    FarTooLong,
}

/// What a question is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    SpotsBroker,
    Collector,
    Of(Service),
}

/// A question of the course and its answer, on the test clock.
#[derive(Debug, Clone, Copy)]
pub struct Question {
    pub asked: Asked,
    pub at_ms: i64,
    pub answered_ms: Option<i64>,
}

/// What a broker of a course does with a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Broker {
    /// Its name has no answer that leads to it.
    Unnamed(Answer),
    Refuses,
    /// The connection is taken, and nobody answers the TLS handshake.
    Silent,
}

/// A download under way.
struct Fetch {
    question: usize,
    due_ms: Option<i64>,
    /// Gives the settings the status and the body.
    reply: Box<dyn FnOnce(Option<i64>, Option<AnswerBody>) + Send>,
    status: i64,
    body: Option<Vec<u8>>,
}

struct State {
    broker: Option<Broker>,
    /// A new attempt is asked for: true, or none to be held: false.
    attempt: Option<bool>,
    /// Where the broker of the attempt is.
    broker_at: Option<SocketAddr>,
    listener: Option<TcpListener>,
    /// The connection a silent broker has taken, on which it never says anything.
    taken: Option<TcpStream>,
    feed: FeedCondition,
    spots: Vec<PSKSpot>,
    collector: Answer,
    collector_takes_nothing: bool,
    downloads: [(Answer, Content, i64); 2],
    fetches: Vec<Fetch>,
    questions: Vec<Question>,
    log_refuses: bool,
    log_floods: bool,
    refused_datagrams: usize,
    flood_datagrams: usize,
    /// The ExternalLogs whose link is open, by port.
    logs_open: Vec<u16>,
}

impl State {
    fn quiet() -> Self {
        State {
            broker: None,
            attempt: Some(false),
            broker_at: None,
            listener: None,
            taken: None,
            feed: FeedCondition::Connected,
            spots: Vec::new(),
            collector: Answer::After(0),
            collector_takes_nothing: false,
            downloads: [(Answer::After(PROMPT_MS), Content::List, 200); 2],
            fetches: Vec::new(),
            questions: Vec::new(),
            log_refuses: false,
            log_floods: false,
            refused_datagrams: 0,
            flood_datagrams: 0,
            logs_open: Vec::new(),
        }
    }
}

struct Inner {
    state: Mutex<State>,
    /// The courses let go so far: who waits for an earlier one waits no more.
    let_go: AtomicU64,
    clock: OnceLock<(TestClock, Arc<TestPace>)>,
    /// It takes every ReceptionReport, and nobody reads them.
    collector: UdpSocket,
}

#[derive(Clone)]
pub struct Outside(Arc<Inner>);

impl Outside {
    pub fn new() -> Self {
        let collector =
            UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("a socket of the loopback");
        Outside(Arc::new(Inner {
            state: Mutex::new(State::quiet()),
            let_go: AtomicU64::new(0),
            clock: OnceLock::new(),
            collector,
        }))
    }

    /// Takes the places of the OutsideThings in the program.
    pub fn put_in(&self, seams: &mut ProgramSeams, clock: &TestClock, pace: &Arc<TestPace>) {
        let first = self.0.clock.set((clock.clone(), Arc::clone(pace)));
        assert!(first.is_ok(), "one program for one Outside");
        let of = || self.clone();
        let (spots, logs, club_log, country_files) = (of(), of(), of(), of());
        seams.name_resolution = Arc::new(of());
        seams.psk_spots = Arc::new(move || {
            let outside = spots.clone();
            Box::new(Spots {
                outside,
                link: None,
            })
        });
        seams.udp = Arc::new(move || Box::new(logs.clone()));
        seams.most_wanted_list = Arc::new(move |answers| {
            let outside = club_log.clone();
            Box::new(Downloads { outside, answers })
        });
        seams.country_file = Arc::new(move |answers| {
            let outside = country_files.clone();
            Box::new(Downloads { outside, answers })
        });
    }

    fn state(&self) -> MutexGuard<'_, State> {
        let state = self.0.state.lock();
        state.unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn clock(&self) -> &(TestClock, Arc<TestPace>) {
        self.0.clock.get().expect("the program has started")
    }

    fn now(&self) -> i64 {
        self.clock().0.now()
    }

    /// Waits on the test clock, or until the course is let go.
    fn waits(&self, ms: i64) {
        let (clock, pace) = self.clock();
        let course = self.0.let_go.load(Ordering::SeqCst);
        let let_go = || self.0.let_go.load(Ordering::SeqCst) != course;
        pace.waits_until(clock, clock.now().saturating_add(ms), let_go);
    }

    // --- What a course does.

    /// The link to the broker of the spots begins an attempt at once, as at the program's start.
    pub fn attempt(&self, broker: Broker) {
        let mut state = self.state();
        (state.listener, state.taken) = (None, None);
        state.broker_at = match broker {
            Broker::Unnamed(_) => None,
            Broker::Refuses => Some((Ipv4Addr::LOCALHOST, free_port()).into()),
            Broker::Silent => {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a listener");
                listener
                    .set_nonblocking(true)
                    .expect("a look for a connection");
                let address = listener.local_addr().expect("its address");
                state.listener = Some(listener);
                Some(address)
            }
        };
        state.broker = Some(broker);
        state.attempt = Some(true);
    }

    pub fn spots_come(&self, spots: Vec<PSKSpot>) {
        self.state().spots.extend(spots);
    }

    pub fn collector_answers(&self, answer: Answer) {
        self.state().collector = answer;
    }

    pub fn collector_takes_nothing(&self) {
        self.state().collector_takes_nothing = true;
    }

    /// How the service answers its next question.
    pub fn answers(&self, service: Service, answer: Answer, content: Content, status: i64) {
        self.state().downloads[service as usize] = (answer, content, status);
    }

    pub fn log_refuses(&self) {
        self.state().log_refuses = true;
    }

    pub fn log_floods(&self) {
        self.state().log_floods = true;
    }

    /// The downloads whose answer is due at the clock as it is now reach the settings.
    pub fn downloads_come(&self) {
        let now = self.now();
        self.give(|fetch| fetch.due_ms.is_some_and(|due| due <= now), true);
    }

    /// Every download ends without an answer.
    pub fn downloads_end(&self) {
        self.give(|_| true, false);
    }

    fn give(&self, is_it: impl Fn(&Fetch) -> bool, whole: bool) {
        let now = self.now();
        let mut state = self.state();
        let fetches = std::mem::take(&mut state.fetches);
        let (come, open): (Vec<Fetch>, Vec<Fetch>) = fetches.into_iter().partition(is_it);
        state.fetches = open;
        for fetch in &come {
            state.questions[fetch.question].answered_ms = Some(now);
        }
        drop(state);
        for fetch in come {
            let body = fetch.body.map(|bytes| AnswerBody { bytes });
            match whole {
                true => (fetch.reply)(Some(fetch.status), body),
                false => (fetch.reply)(None, None),
            }
        }
    }

    /// Everything is as it should be again: who still waits gets no answer, and no attempt is made.
    pub fn let_go(&self) {
        self.downloads_end();
        let mut state = self.state();
        let logs_open = std::mem::take(&mut state.logs_open);
        *state = State {
            logs_open,
            ..State::quiet()
        };
        self.0.let_go.fetch_add(1, Ordering::SeqCst);
    }

    // --- What a course has brought.

    pub fn questions(&self) -> Vec<Question> {
        self.state().questions.clone()
    }

    pub fn feed(&self) -> FeedCondition {
        self.state().feed
    }

    /// Whether the silent broker has taken the shack's connection.
    pub fn is_connected(&self) -> bool {
        let mut state = self.state();
        if state.taken.is_none() {
            let coming = state.listener.as_ref().map(TcpListener::accept);
            state.taken = coming.and_then(Result::ok).map(|(stream, _)| stream);
        }
        state.taken.is_some()
    }

    pub fn refused_datagrams(&self) -> usize {
        self.state().refused_datagrams
    }

    pub fn flood_datagrams(&self) -> usize {
        self.state().flood_datagrams
    }

    pub fn log_is_open(&self, port: u16) -> bool {
        self.state().logs_open.contains(&port)
    }

    fn asks(&self, asked: Asked) -> usize {
        let at_ms = self.now();
        let mut state = self.state();
        state.questions.push(Question {
            asked,
            at_ms,
            answered_ms: None,
        });
        state.questions.len() - 1
    }
}

impl NameResolutionSeam for Outside {
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        let no_answer = || io::Error::new(io::ErrorKind::NotFound, host.to_owned());
        if host == WAITS {
            self.waits(port.into());
            return Err(no_answer());
        }
        let course = self.0.let_go.load(Ordering::SeqCst);
        let is_collector = host == COLLECTOR_HOST;
        let (answer, address) = {
            let state = self.state();
            let own = self.0.collector.local_addr().expect("the collector");
            match state.broker {
                // Windows refuses it to a socket that has not asked to send to everyone, so nothing
                // goes out.
                _ if is_collector && state.collector_takes_nothing => {
                    let everyone = (Ipv4Addr::BROADCAST, own.port());
                    (state.collector, Some(everyone.into()))
                }
                _ if is_collector => (state.collector, Some(own)),
                Some(Broker::Unnamed(answer)) => (answer, None),
                _ => (Answer::After(0), state.broker_at),
            }
        };
        let question = self.asks(match is_collector {
            true => Asked::Collector,
            false => Asked::SpotsBroker,
        });
        match answer {
            Answer::After(ms) if ms > 0 => self.waits(ms),
            Answer::After(_) | Answer::Error => {}
            Answer::Never => self.waits(i64::MAX),
        }
        if self.0.let_go.load(Ordering::SeqCst) != course {
            return Err(no_answer());
        }
        let now = self.now();
        if let Some(question) = self.state().questions.get_mut(question) {
            question.answered_ms = Some(now);
        }
        match (answer, address) {
            (Answer::After(_), Some(address)) => Ok(vec![address]),
            _ => Err(no_answer()),
        }
    }
}

/// The product's link, and the invented spots beside its own.
struct Spots {
    outside: Outside,
    /// None while no course gives it a broker.
    link: Option<PSKSpotLink>,
}

impl PskSpotsSeam for Spots {
    fn run(&mut self, inputs: &FeedInputs, now: MonotonicMs) -> Vec<PSKSpot> {
        let attempt = self.outside.state().attempt.take();
        match attempt {
            Some(true) => {
                let names = Arc::new(self.outside.clone());
                self.link = Some(PSKSpotLink::new(names, Box::new(BuiltInRoots)));
            }
            Some(false) => self.link = None,
            None => {}
        }
        let link = self.link.as_mut();
        let mut spots = link.map_or_else(Vec::new, |link| link.run(inputs, now));
        let mut state = self.outside.state();
        if inputs.slice_live && inputs.psk_spots_read {
            spots.append(&mut state.spots);
        }
        state.feed = self.feed_condition();
        spots
    }

    fn feed_condition(&self) -> FeedCondition {
        let link = self.link.as_ref();
        link.map_or(FeedCondition::Connected, PSKSpotLink::feed_condition)
    }
}

struct Downloads<A> {
    outside: Outside,
    answers: Sender<A>,
}

impl<A> Downloads<A> {
    fn begins(
        &self,
        service: Service,
        list: &str,
        reply: Box<dyn FnOnce(Option<i64>, Option<AnswerBody>) + Send>,
    ) {
        let question = self.outside.asks(Asked::Of(service));
        let now = self.outside.now();
        let mut state = self.outside.state();
        let (answer, content, status) = state.downloads[service as usize];
        let due_ms = match answer {
            Answer::After(ms) => Some(now + ms),
            Answer::Error => Some(now + PROMPT_MS),
            Answer::Never => None,
        };
        let body = match content {
            Content::List => Some(list.as_bytes().to_vec()),
            Content::NoList => Some(b"<html>Service unavailable</html>".to_vec()),
            Content::FarTooLong => None,
        };
        state.fetches.push(Fetch {
            question,
            due_ms,
            reply,
            status,
            body,
        });
    }
}

const MOST_WANTED: &str = r#"{"1":"344","2":"24","3":"506"}"#;
const COUNTRIES: &str = "\
Switzerland:              14:  28:  EU:   46.87:    -8.12:    -1.0:  HB:\r
    HB;\r
United States:            05:  08:  NA:   37.60:    91.87:     5.0:  K:\r
    K,W,N;\r
";

impl MostWantedListSeam for Downloads<MostWantedDownload> {
    fn most_wanted_query(&mut self, query: MostWantedQuery) {
        let answers = self.answers.clone();
        let reply = move |status, body| {
            let query = query.query;
            // The settings are gone where the shack has ended.
            let _ = answers.send(MostWantedDownload {
                query,
                status,
                body,
            });
        };
        self.begins(Service::ClubLog, MOST_WANTED, Box::new(reply));
    }
}

impl CountryFileSeam for Downloads<CountryFileDownload> {
    fn country_file_query(&mut self, query: CountryFileQuery) {
        let answers = self.answers.clone();
        let reply = move |status, body| {
            let query = query.query;
            let _ = answers.send(CountryFileDownload {
                query,
                status,
                body,
            });
        };
        self.begins(Service::CountryFiles, COUNTRIES, Box::new(reply));
    }
}

struct Log {
    outside: Outside,
    port: u16,
    is_open: bool,
}

impl UdpSeam for Outside {
    fn open(&mut self, opening: &LinkOpening) -> Box<dyn UdpOpening> {
        Box::new(Log {
            outside: self.clone(),
            port: opening.port,
            is_open: false,
        })
    }
}

impl UdpOpening for Log {
    fn ended(&mut self) -> Option<io::Result<Box<dyn UdpLink>>> {
        if self.port == SHUT_LOG {
            return Some(Err(io::ErrorKind::AddrNotAvailable.into()));
        }
        self.outside.state().logs_open.push(self.port);
        Some(Ok(Box::new(Log {
            outside: self.outside.clone(),
            port: self.port,
            is_open: true,
        })))
    }
}

impl UdpLink for Log {
    fn send(&mut self, datagram: &[u8]) -> io::Result<()> {
        let text = std::str::from_utf8(datagram).ok();
        let ms = text.and_then(|text| text.strip_prefix(WAITS_AT_SEND)?.trim().parse().ok());
        if let Some(ms) = ms {
            self.outside.waits(ms);
            return Ok(());
        }
        let mut state = self.outside.state();
        if state.log_refuses {
            state.refused_datagrams += 1;
            return Err(io::ErrorKind::ConnectionRefused.into());
        }
        Ok(())
    }

    fn received(&mut self) -> Vec<Vec<u8>> {
        let mut state = self.outside.state();
        if !state.log_floods {
            return Vec::new();
        }
        state.flood_datagrams += FLOOD;
        vec![vec![0xAD; 64]; FLOOD]
    }
}

impl Drop for Log {
    fn drop(&mut self) {
        if self.is_open {
            let logs_open = &mut self.outside.state().logs_open;
            let at = logs_open.iter().position(|port| *port == self.port);
            at.map(|at| logs_open.remove(at));
        }
    }
}
