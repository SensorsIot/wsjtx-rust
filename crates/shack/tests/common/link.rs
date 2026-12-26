//! An operator link that listens on a free port of 127.0.0.1, over the real UIs of `uis`.

use std::ffi::OsString;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle, ThreadId};

use wsjt_rust_settings::StationLetter;
use wsjt_rust_shack::{
    socket_protocol, AgentLink, ListenRefusal, Listening, LogUpload, OperatorLink,
    OperatorLinkSeams, TrafficLine, TrafficLogSeam,
};

use super::json::Json;
use super::uis::TestUis;
use super::web::{self, Answer, Request, Settling, Socket};
use super::{wait_for, wait_until, TestClock, TestFolder, T0};

/// The commit of the program under test, as a build has it.
pub const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

/// The link byte log: every line the link gave.
#[derive(Clone, Default)]
pub struct FakeTrafficLog(pub Arc<Mutex<Vec<TrafficLine>>>);

impl TrafficLogSeam for FakeTrafficLog {
    fn line(&mut self, line: TrafficLine) {
        self.0.lock().expect("the lines").push(line);
    }
}

/// How a test sets up its link.
pub struct Setup {
    pub listening: Listening,
    pub stations: Vec<StationLetter>,
    pub source_commit: String,
    /// In place of the FakeTrafficLog.
    pub traffic_log: Option<Box<dyn TrafficLogSeam>>,
}

impl Setup {
    /// A plain listener on a free port of 127.0.0.1, of a shack with stations A and B.
    pub fn plain(folder: &TestFolder) -> Self {
        Setup {
            listening: Listening {
                web_bind: "127.0.0.1:0".into(),
                web_origin: None,
                tls_cert: None,
                tls_key: None,
                data_directory: folder.path().into(),
            },
            stations: vec![StationLetter::A, StationLetter::B],
            source_commit: COMMIT.into(),
            traffic_log: None,
        }
    }

    pub fn tls(mut self, cert: &str, key: &str) -> Self {
        self.listening.tls_cert = Some(OsString::from(cert));
        self.listening.tls_key = Some(OsString::from(key));
        self
    }

    /// Listens; else the refusal.
    pub fn listen(self, clock: &TestClock) -> Result<TestLink, ListenRefusal> {
        let uis = TestUis::new(&self.stations);
        let passed_time = Arc::new(clock.clone());
        let log_upload = Arc::new(LogUpload::new(uis.clone(), passed_time.clone()));
        let traffic = FakeTrafficLog::default();
        let seams = OperatorLinkSeams {
            uis: uis.clone(),
            agent_link: AgentLink::new(uis.clone(), log_upload.clone()),
            log_upload,
            shack_time: Box::new(clock.clone()),
            traffic_log: self
                .traffic_log
                .unwrap_or_else(|| Box::new(traffic.clone())),
            passed_time,
            source_commit: self.source_commit,
        };
        Ok(TestLink {
            link: Some(OperatorLink::listen(self.listening, seams)?),
            uis,
            clock: clock.clone(),
            traffic,
            sockets: Mutex::default(),
        })
    }
}

/// A link that listens.
pub struct TestLink {
    link: Option<OperatorLink>,
    pub uis: Arc<TestUis>,
    pub clock: TestClock,
    pub traffic: FakeTrafficLog,
    /// The sockets opened by `socket`.
    sockets: Mutex<Vec<Settling>>,
}

impl TestLink {
    /// A plain link of a shack with stations A and B at T0.
    #[track_caller]
    pub fn start() -> Self {
        let folder = TestFolder::new();
        Setup::plain(&folder)
            .listen(&TestClock::at(T0))
            .expect("the link listens")
    }

    pub fn link(&self) -> &OperatorLink {
        self.link.as_ref().expect("the link has not ended")
    }

    /// Where it listens, without the scheme.
    #[track_caller]
    pub fn address(&self) -> String {
        let (_, address) = self.link().address().split_once("://").expect("a scheme");
        address.into()
    }

    pub fn origin(&self) -> String {
        self.link().origin().into()
    }

    /// The answer to one request over a connection of its own.
    #[track_caller]
    pub fn ask(&self, request: &Request) -> Answer {
        web::ask(&self.address(), request)
    }

    #[track_caller]
    pub fn get(&self, target: &str) -> Answer {
        self.ask(&Request::get(target))
    }

    /// The POST of an act from the BrowserPage.
    pub fn post_of(&self, target: &str, body: &str) -> Request {
        Request::post(&self.origin(), target, body)
    }

    #[track_caller]
    pub fn post(&self, target: &str, body: &str) -> Answer {
        self.ask(&self.post_of(target, body))
    }

    /// The GET that opens a socket from the BrowserPage.
    pub fn opening(&self) -> Request {
        web::opening(
            &self.origin(),
            socket_protocol::PATH,
            socket_protocol::SUBPROTOCOL,
        )
    }

    /// A socket at its opening: nothing of it is read yet.
    #[track_caller]
    pub fn socket(&self) -> Socket {
        let socket = Socket::open(&self.address(), &self.opening()).expect("the socket opens");
        let mut sockets = self.sockets.lock().expect("the sockets");
        sockets.push(socket.settling());
        socket
    }

    /// Every socket of `socket` has settled.
    #[track_caller]
    fn settle(&self) {
        for socket in self.sockets.lock().expect("the sockets").iter() {
            socket.settle();
        }
    }

    /// A socket whose opening is over, with the messages of the opening.
    #[track_caller]
    pub fn opened(&self) -> (Socket, Vec<Json>) {
        let socket = self.socket();
        let mut messages = Vec::new();
        loop {
            let mut message = socket.message();
            let last = *message.at(&["type"]) == Json::text("values.whole");
            messages.push(message);
            if last {
                return (socket, messages);
            }
        }
    }

    /// The clock goes on by `ms`: what was given before is worked off at the time before the step,
    /// and every socket has settled at the time after it.
    #[track_caller]
    pub fn pass(&self, ms: i64) {
        self.settle();
        self.clock.step(ms);
        self.settle();
    }

    /// How many messages went out to the socket of this number, by the link byte log.
    pub fn messages_to(&self, browser_page: u64) -> usize {
        let lines = self.traffic.0.lock().expect("the lines");
        let of_page = lines.iter().filter(|l| l.browser_page == browser_page);
        of_page.count()
    }

    /// The number of the socket opened last, by the link byte log.
    pub fn last_page(&self) -> u64 {
        self.newest_page().expect("a message to a page")
    }

    /// The same; None while no message has gone out to a page.
    pub fn newest_page(&self) -> Option<u64> {
        let lines = self.traffic.0.lock().expect("the lines");
        lines.iter().map(|l| l.browser_page).max()
    }

    /// Waits until the socket of this number, which `thread` of the link runs, holds output that
    /// its page does not take: the thread looks at the clock again and again and sends nothing
    /// more. A socket with a message to send sends it within three looks; the looks beyond them
    /// are for the bytes still on their way into the connection's buffers.
    #[track_caller]
    pub fn wait_output_held(&self, thread: ThreadId, browser_page: u64) {
        const LOOKS: u64 = 20;
        let mut from = self.clock.reads_now(thread);
        let mut sent = self.messages_to(browser_page);
        wait_until("the output held", || {
            let looks = self.clock.reads_now(thread);
            let now = self.messages_to(browser_page);
            if now != sent {
                (sent, from) = (now, looks);
            }
            looks >= from + LOOKS
        });
    }

    /// The socket asks this detail of the station's waterfall, and has its answer.
    #[track_caller]
    pub fn subscribe(&self, socket: &Socket, detail: &str, id: u64, station: &str) {
        socket.send(&spectrum(detail, id, station));
        let mut answer = socket.message_of("spectrum.subscription");
        assert_eq!(answer.at(&["id"]).clone(), Json::Number(id.to_string()));
        assert_eq!(answer.at(&["station"]).clone(), Json::text(station));
        assert_eq!(answer.at(&["spectrum"]).clone(), Json::text(detail));
    }

    /// The socket opens this tab of Settings; the answer with the tab's values.
    #[track_caller]
    pub fn open_tab(&self, socket: &Socket, section: &str, id: u64) -> Json {
        socket.send(&settings(section, id));
        let mut answer = socket.message_of("settings.subscription");
        assert_eq!(answer.at(&["id"]).clone(), Json::Number(id.to_string()));
        assert_eq!(answer.at(&["section"]).clone(), Json::text(section));
        answer
    }

    /// The shack has ended.
    pub fn end(&mut self) {
        self.link.take().expect("the link has not ended").end();
    }

    /// The shack has ended; its link ends on a thread of its own, while the test goes on.
    pub fn begin_end(&mut self) -> Ending {
        let link = self.link.take().expect("the link has not ended");
        Ending {
            thread: thread::spawn(move || link.end()),
            clock: self.clock.clone(),
        }
    }
}

/// A link on its way to its end.
pub struct Ending {
    thread: JoinHandle<()>,
    clock: TestClock,
}

impl Ending {
    /// Whether the link still waits at the time on the clock: it has looked at this time and then
    /// once more, so the first look did not end it. False once it has ended.
    #[track_caller]
    pub fn waits(&self) -> bool {
        let thread = self.thread.thread().id();
        wait_for("a link that waits or has ended", || {
            if self.thread.is_finished() {
                return Some(false);
            }
            (self.clock.reads_now(thread) >= 2).then_some(true)
        })
    }

    /// Waits until the link has ended.
    #[track_caller]
    pub fn wait_ended(self) {
        wait_until("the end of the link", || self.thread.is_finished());
        self.thread.join().expect("the link ends in order");
    }
}

impl Drop for TestLink {
    fn drop(&mut self) {
        if let Some(link) = self.link.take() {
            if std::thread::panicking() {
                // The failure is told; the link's threads end with the process.
                std::mem::forget(link);
            } else {
                link.end();
            }
        }
    }
}

/// A message of the BrowserPage: the detail of a station's waterfall.
pub fn spectrum(detail: &str, id: u64, station: &str) -> String {
    format!(r#"{{"v":1,"type":"spectrum.{detail}","id":{id},"station":"{station}"}}"#)
}

/// A message of the BrowserPage: a tab of Settings opened, or `off`.
pub fn settings(section: &str, id: u64) -> String {
    format!(r#"{{"v":1,"type":"settings.{section}","id":{id}}}"#)
}

/// Asserts that an answer carries WsjtRustShack::AnswerHeaders, each once.
#[track_caller]
pub fn assert_answer_headers(answer: &Answer) {
    use wsjt_rust_shack::answer_headers::*;
    assert_eq!(answer.one("Cache-Control"), CACHE_CONTROL);
    assert_eq!(answer.one("X-Content-Type-Options"), CONTENT_TYPE_OPTIONS);
    let policy = answer.one("Content-Security-Policy");
    assert_eq!(policy, CONTENT_SECURITY_POLICY);
}

/// Asserts that an answer is this refusal: its status, its code, its field where it has one, and a
/// message for the operator.
#[track_caller]
pub fn assert_refused(answer: &Answer, status: u16, code: &str, field: Option<&str>) {
    let mut json = answer.json();
    assert_eq!(json.at(&["code"]).clone(), Json::text(code), "{json:?}");
    assert_eq!(answer.status, status, "the status of {code}");
    assert_answer_headers(answer);
    assert_eq!(
        json.members().get("field"),
        field.map(Json::text).as_ref(),
        "the field of {code}"
    );
    let Json::Text(message) = json.at(&["message"]) else {
        panic!("a message: {json:?}");
    };
    assert!(!message.trim().is_empty(), "the message of {code}");
}
