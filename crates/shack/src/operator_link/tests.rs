use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use wsjt_rust_settings::{RadioChoice, StationLetter};
use wsjt_rust_shacktime::CurrentTimeMs;

use super::{
    source_commit, Answered, ListenRefusalCode, Listening, OperatorLink, OperatorLinkSeams,
    ShackTimeSeam, TrafficLine, TrafficLogSeam, UiAct, UiChange, UisSeam,
};
use crate::agent_link::AgentLink;
use crate::limits::socket_protocol::{HEARTBEAT_MS, OUTPUT_MS};
use crate::log_import::{base64, LogUpload};
use crate::shack::{PassedTimeMs, PassedTimeSeam};

/// How long a test waits for what must come: a guard against a hang, never what it judges.
const HANGS: Duration = Duration::from_secs(60);

/// UIs with station A that show nothing; what they give their followers the test says.
#[derive(Default)]
struct FakeUis {
    followers: Mutex<Vec<Sender<Arc<UiChange>>>>,
}

impl UisSeam for FakeUis {
    fn has_station(&self, station: StationLetter) -> bool {
        station == StationLetter::A
    }
    fn act(&self, _: UiAct, _: Answered) {}
    fn radio_list(&self) -> Vec<RadioChoice> {
        Vec::new()
    }
    fn follow(&self, changes: Sender<Arc<UiChange>>) -> Vec<Arc<UiChange>> {
        self.followers.lock().unwrap().push(changes);
        Vec::new()
    }
}

#[derive(Default)]
struct FakeTime {
    now: AtomicI64,
    /// How long a read takes, in ms: what the page does on a message that is out comes before the
    /// end of a read begun after it.
    read_takes_ms: AtomicU64,
}

impl PassedTimeSeam for FakeTime {
    fn read(&self) -> PassedTimeMs {
        match self.read_takes_ms.load(Ordering::SeqCst) {
            0 => {}
            ms => std::thread::sleep(Duration::from_millis(ms)),
        }
        PassedTimeMs(self.now.load(Ordering::SeqCst))
    }
}

struct FakeShackTime;

impl ShackTimeSeam for FakeShackTime {
    fn current_time(&self) -> CurrentTimeMs {
        CurrentTimeMs(5)
    }
}

#[derive(Clone, Default)]
struct FakeLog(Arc<Mutex<Vec<String>>>);

impl TrafficLogSeam for FakeLog {
    fn line(&mut self, line: TrafficLine) {
        self.0.lock().unwrap().push(line.text());
    }
}

struct Setup {
    link: OperatorLink,
    uis: Arc<FakeUis>,
    time: Arc<FakeTime>,
    log: FakeLog,
}

fn plain() -> Listening {
    Listening {
        web_bind: "127.0.0.1:0".to_owned(),
        web_origin: None,
        tls_cert: None,
        tls_key: None,
        data_directory: std::env::temp_dir(),
    }
}

fn listen(listening: Listening) -> Result<Setup, ListenRefusalCode> {
    let uis = Arc::new(FakeUis::default());
    let time = Arc::new(FakeTime::default());
    let log = FakeLog::default();
    let seam: Arc<dyn UisSeam> = uis.clone();
    let passed_time: Arc<dyn PassedTimeSeam> = time.clone();
    let log_upload = Arc::new(LogUpload::new(Arc::clone(&seam), Arc::clone(&passed_time)));
    let seams = OperatorLinkSeams {
        uis: Arc::clone(&seam),
        agent_link: AgentLink::new(seam, Arc::clone(&log_upload)),
        log_upload,
        shack_time: Box::new(FakeShackTime),
        traffic_log: Box::new(log.clone()),
        passed_time,
        source_commit: "unknown".to_owned(),
    };
    let link = OperatorLink::listen(listening, seams).map_err(|refusal| refusal.code)?;
    Ok(Setup {
        link,
        uis,
        time,
        log,
    })
}

impl Setup {
    fn connect(&self) -> TcpStream {
        let (_, address) = self.link.address().split_once("://").unwrap();
        let stream = TcpStream::connect(address).unwrap();
        stream.set_read_timeout(Some(HANGS)).unwrap();
        stream
    }

    /// The answer to a request on a connection of its own.
    fn ask(&self, request: &str, headers: &str, body: &str) -> String {
        let mut stream = self.connect();
        stream
            .write_all(asked(request, headers, body).as_bytes())
            .unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).unwrap();
        String::from_utf8_lossy(&answer).into_owned()
    }

    fn open_socket(&self) -> TcpStream {
        self.open_socket_on(self.connect())
    }

    fn open_socket_on<S: Read + Write>(&self, mut stream: S) -> S {
        let request = format!(
            "GET /ws HTTP/1.1\r\nHost: x\r\nOrigin: {}\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Version: 13\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
             Sec-WebSocket-Protocol: wsjt-rust.v1\r\n\r\n",
            self.link.origin()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            head.push(byte[0]);
        }
        let head = String::from_utf8(head).unwrap();
        assert!(head.starts_with("HTTP/1.1 101 "), "{head}");
        assert!(head.contains("Cache-Control: no-store\r\n"));
        stream
    }
}

fn asked(request: &str, headers: &str, body: &str) -> String {
    let length = match body.len() {
        0 => String::new(),
        length => format!("Content-Length: {length}\r\n"),
    };
    format!("{request} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n{headers}{length}\r\n{body}")
}

/// The next frame of the socket: its first byte and its payload.
fn frame(stream: &mut impl Read) -> (u8, String) {
    let mut head = [0; 2];
    stream.read_exact(&mut head).unwrap();
    let length = match head[1] {
        126 => {
            let mut length = [0; 2];
            stream.read_exact(&mut length).unwrap();
            usize::from(u16::from_be_bytes(length))
        }
        short => usize::from(short),
    };
    let mut payload = vec![0; length];
    stream.read_exact(&mut payload).unwrap();
    (head[0], String::from_utf8(payload).unwrap())
}

/// Whether the connection ends without a further byte; false where it is still open after HANGS.
fn ends(stream: &mut TcpStream) -> bool {
    let mut rest = Vec::new();
    match stream.read_to_end(&mut rest) {
        Err(error) if matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => false,
        // A connection that is reset has ended too.
        _ => rest.is_empty(),
    }
}

/// Waits until the test alone holds it.
fn wait_let_go<T>(what: &str, held: &Arc<T>) {
    let begun = Instant::now();
    while Arc::strong_count(held) > 1 {
        assert!(begun.elapsed() < HANGS, "{what}");
        std::thread::sleep(Duration::from_micros(100));
    }
}

#[test]
fn requests_are_answered_by_the_first_check_that_fails() {
    let setup = listen(plain()).unwrap();
    let origin = format!("Origin: {}\r\n", setup.link.origin());
    let json = format!("{origin}Content-Type: application/json\r\n");
    let large = "a".repeat(1025);
    for (request, headers, body, status, text) in [
        ("GET /", "", "", 200, "x-wsjt-rust-source-commit: unknown"),
        (
            "GET /shack/radio_list",
            "",
            "",
            200,
            r#"{"v":1,"radio_list":[]}"#,
        ),
        ("GET /shack/radio_list?", "", "", 400, "invalidRequest"),
        ("GET /shack/radio_list", "", "{}", 400, "invalidRequest"),
        ("GET /", "Origin: http://x\r\n", "", 403, "forbiddenOrigin"),
        ("GET /none", "Origin: http://x\r\n", "", 404, "notFound"),
        ("PUT /", "", "", 405, "Allow: GET, HEAD"),
        ("GET /shack/set_audio_drive", "", "", 405, "Allow: POST"),
        (
            "POST /shack/set_audio_drive",
            "",
            "",
            403,
            "forbiddenOrigin",
        ),
        (
            "POST /shack/set_audio_drive",
            &origin,
            &large,
            415,
            "unsupportedMediaType",
        ),
        (
            "POST /shack/set_audio_drive?a",
            &json,
            &large,
            413,
            "requestTooLarge",
        ),
        (
            "POST /shack/set_audio_drive?a",
            &json,
            "{}",
            400,
            "invalidRequest",
        ),
        (
            "POST /shack/set_audio_drive",
            &json,
            "{",
            400,
            "invalidRequest",
        ),
        (
            "POST /shack/set_audio_drive",
            &json,
            r#"{"v":2}"#,
            400,
            "unsupportedVersion",
        ),
        (
            "POST /stations/%ff/halt_qso",
            &json,
            r#"{"v":1}"#,
            400,
            "invalidRequest",
        ),
        ("GET /ws", "", "", 403, "Content-Length: 0"),
        ("GET /ws", &origin, "", 400, "Content-Length: 0"),
        ("GET /mcp", "", "", 405, "Allow: POST"),
        ("POST /mcp/", &json, "", 404, "notFound"),
    ] {
        let answer = setup.ask(request, headers, body);
        assert!(
            answer.starts_with(&format!("HTTP/1.1 {status} ")) && answer.contains(text),
            "{request}: {answer}"
        );
        assert!(answer.contains("X-Content-Type-Options: nosniff\r\n"));
    }
}

#[test]
fn an_agent_is_answered_at_its_endpoint() {
    let setup = listen(plain()).unwrap();
    let answer = setup.ask(
        "POST /mcp",
        "Content-Type: application/json\r\nMCP-Protocol-Version: 2025-06-18\r\n",
        r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"wsjt_rust_read",
            "arguments":{"view":"ranked_list","station":"A"}}}"#,
    );
    let result = r#""structuredContent":{"v":1,"tool":"wsjt_rust_read","status":200,"result":[]}"#;
    assert!(answer.contains(result), "{answer}");
}

#[test]
fn a_socket_opens_with_its_values_whole_and_answers_a_message() {
    let setup = listen(plain()).unwrap();
    let mut socket = setup.open_socket();
    let (first, status) = frame(&mut socket);
    assert_eq!(first, 0x81);
    assert!(status.starts_with(r#"{"v":1,"type":"station.status","version":""#));
    let whole = r#"{"v":1,"type":"values.whole"}"#;
    assert_eq!(frame(&mut socket).1, whole);

    // Masked with zeros, which leave the text as it is.
    let text = r#"{"v":1,"type":"spectrum.thin","id":4,"station":"A"}"#;
    let mut message = vec![0x81, 0x80 | text.len() as u8, 0, 0, 0, 0];
    message.extend_from_slice(text.as_bytes());
    socket.write_all(&message).unwrap();
    let answer = frame(&mut socket).1;
    assert!(answer.contains("spectrum.subscription"), "{answer}");

    let lines = setup.log.0.lock().unwrap().clone();
    assert_eq!(lines[0], format!("5 1 {}", status.len()));
    assert_eq!(lines[1], format!("5 1 {}", whole.len()));
    assert_eq!(lines.len(), 3);

    // A binary message closes it with 1003.
    socket.write_all(&[0x82, 0x80, 0, 0, 0, 0]).unwrap();
    let mut close = [0; 4];
    socket.read_exact(&mut close).unwrap();
    assert_eq!(close, [0x88, 2, 0x03, 0xeb]);
    assert!(ends(&mut socket));
}

/// The time from the end of a message on is silence, however late the socket reads its clock.
#[test]
fn a_socket_that_answers_no_ping_ends_without_a_close_message() {
    let setup = listen(plain()).unwrap();
    setup.time.read_takes_ms.store(20, Ordering::SeqCst);
    let mut socket = setup.open_socket();
    frame(&mut socket);
    frame(&mut socket);
    for now in [5000, 10_000] {
        setup.time.now.store(now, Ordering::SeqCst);
        assert_eq!(frame(&mut socket).1, r#"{"v":1,"type":"heartbeat"}"#);
        assert_eq!(frame(&mut socket), (0x89, String::new()));
        assert!(frame(&mut socket).1.contains("station.tick"));
    }
    setup.time.now.store(15_000, Ordering::SeqCst);
    assert!(ends(&mut socket));
}

#[test]
fn a_change_while_the_socket_is_open_reaches_it() {
    let setup = listen(plain()).unwrap();
    let mut socket = setup.open_socket();
    frame(&mut socket);
    frame(&mut socket);
    let station = Arc::new(UiChange::Station(StationLetter::A, true));
    let sent = setup.uis.followers.lock().unwrap()[0].send(station);
    assert!(sent.is_ok());
    setup.time.now.store(5000, Ordering::SeqCst);
    assert!(frame(&mut socket).1.contains("heartbeat"));
}

#[test]
fn the_answer_of_an_upload_comes_back() {
    let setup = listen(plain()).unwrap();
    let headers = format!(
        "Origin: {}\r\nContent-Type: application/json\r\n",
        setup.link.origin()
    );
    let upload = r#""id":"0f8fad5b-d9cb-469f-a165-70867728950e","total_bytes":3"#;
    let body = format!(r#"{{"v":1,{upload}}}"#);
    let answer = setup.ask("POST /shack/log_import", &headers, &body);
    assert!(answer.starts_with("HTTP/1.1 201 "), "{answer}");
    let taken = format!("\r\n\r\n{{\"v\":1,{upload},\"taken\":0}}");
    assert!(answer.ends_with(&taken), "{answer}");
}

#[test]
fn a_page_that_takes_nothing_loses_its_socket_and_delays_no_other() {
    // Their answers are more than the buffers of the connection hold.
    const MESSAGES: usize = 5000;
    let setup = listen(plain()).unwrap();
    let mut slow = setup.open_socket();
    socket2::SockRef::from(&slow)
        .set_recv_buffer_size(4096)
        .unwrap();
    frame(&mut slow);
    frame(&mut slow);
    let mut other = setup.open_socket();
    frame(&mut other);
    frame(&mut other);
    // Each is an empty text, masked with zeros, and is answered by a refusal.
    slow.write_all(&[0x81, 0x80, 0, 0, 0, 0].repeat(MESSAGES))
        .unwrap();

    let to_slow = setup.uis.followers.lock().unwrap()[0].clone();
    let nothing = Arc::new(UiChange::Station(StationLetter::A, true));
    // Whether the socket takes a change; one that ends lets go what it was sent.
    let takes_one = || {
        let is_sent = to_slow.send(Arc::clone(&nothing)).is_ok();
        wait_let_go("the slow page's thread does not go on", &nothing);
        is_sent
    };
    // Its thread reads the time before it waits for a change, so with the second one it has mostly
    // followed the last step; where that ended it, the third is refused. A change that comes while it
    // still takes the one before is taken without a new reading: that step is followed with a later
    // one, and OUTPUT_MS is thousands of steps before the last.
    let is_open = || (0..3).all(|_| takes_one());
    while is_open() {
        let now = setup.time.now.load(Ordering::SeqCst);
        assert!(now < HEARTBEAT_MS - 1, "it stays open");
        setup.time.now.store(now + 1, Ordering::SeqCst);
    }
    assert!(setup.time.now.load(Ordering::SeqCst) >= OUTPUT_MS);
    // The two openings, and not every answer.
    assert!(setup.log.0.lock().unwrap().len() < MESSAGES);

    setup.time.now.store(HEARTBEAT_MS, Ordering::SeqCst);
    assert_eq!(frame(&mut other).1, r#"{"v":1,"type":"heartbeat"}"#);
}

/// At once: the time stands still.
#[test]
fn the_end_ends_every_connection_at_once() {
    let setup = listen(plain()).unwrap();
    let mut idle = setup.connect();
    let mut socket = setup.open_socket();
    frame(&mut socket);
    frame(&mut socket);
    let address = setup.link.address().to_owned();
    setup.link.end();
    assert!(ends(&mut idle), "the connection without a request");
    assert!(ends(&mut socket), "the socket");
    let (_, address) = address.split_once("://").unwrap();
    assert!(TcpStream::connect(address).is_err());
    // Each thread of a connection holds the link, and with it the time.
    wait_let_go("a thread of the link is left", &setup.time);
}

/// The next run of the shack listens where the one before it did, its pages still open.
#[test]
fn a_link_that_ended_leaves_its_address_to_the_next_one() {
    let setup = listen(plain()).unwrap();
    let (_, address) = taken_address(&setup);
    let _idle = setup.connect();
    let _socket = setup.open_socket();
    setup.link.end();
    let next = listen(Listening {
        web_bind: address.clone(),
        ..plain()
    });
    assert_eq!(taken_address(&next.unwrap()).1, address);
}

/// The text of a DER value in PEM (RFC 7468).
fn pem(label: &str, der: &[u8]) -> String {
    let text = base64::encode(der);
    let lines: Vec<_> = text
        .as_bytes()
        .chunks(64)
        .map(|line| std::str::from_utf8(line).unwrap())
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

/// The files of a certificate made for this run, in a directory of their own.
struct Files(PathBuf);

impl Files {
    fn new(name: &str) -> Self {
        let name = format!("wsjt-rust-453-{name}-{}", std::process::id());
        let directory = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&directory).unwrap();
        for own in ["own", "other"] {
            let made = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
            let cert = pem("CERTIFICATE", made.cert.der());
            std::fs::write(directory.join(format!("{own}.crt")), cert).unwrap();
            let key = pem("PRIVATE KEY", &made.signing_key.serialize_der());
            std::fs::write(directory.join(format!("{own}.key")), key).unwrap();
        }
        Files(directory)
    }

    fn listening(&self, cert: &str, key: &str) -> Listening {
        Listening {
            tls_cert: Some(cert.into()),
            tls_key: Some(key.into()),
            data_directory: self.0.clone(),
            ..plain()
        }
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A connection over TLS that trusts the certificate of the files.
fn connect_tls(
    setup: &Setup,
    files: &Files,
) -> rustls::StreamOwned<rustls::ClientConnection, TcpStream> {
    let mut roots = rustls::RootCertStore::empty();
    let cert = CertificateDer::from_pem_file(files.0.join("own.crt")).unwrap();
    roots.add(cert).unwrap();
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from("localhost").unwrap();
    let client = rustls::ClientConnection::new(Arc::new(config), name).unwrap();
    rustls::StreamOwned::new(client, setup.connect())
}

#[test]
fn the_link_speaks_tls_with_the_files_named() {
    let files = Files::new("tls");
    let setup = listen(files.listening("own.crt", "own.key")).unwrap();
    assert!(setup.link.address().starts_with("https://127.0.0.1:"));

    let mut stream = connect_tls(&setup, &files);
    let request = asked("GET /shack/radio_list", "", "");
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    assert!(answer.ends_with(r#"{"v":1,"radio_list":[]}"#), "{answer}");
}

#[test]
fn a_socket_speaks_tls_both_ways() {
    let files = Files::new("tls-socket");
    let setup = listen(files.listening("own.crt", "own.key")).unwrap();
    let mut socket = setup.open_socket_on(connect_tls(&setup, &files));
    assert!(frame(&mut socket).1.contains("station.status"));
    assert!(frame(&mut socket).1.contains("values.whole"));

    // A ping, masked with zeros, in two records; its answer carries the same bytes.
    socket.write_all(&[0x89, 0x82, 0, 0]).unwrap();
    socket.write_all(&[0, 0, b'h', b'i']).unwrap();
    assert_eq!(frame(&mut socket), (0x8a, "hi".to_owned()));

    // More answers than one record of TLS holds.
    let messages = 500;
    socket
        .write_all(&[0x81, 0x80, 0, 0, 0, 0].repeat(messages))
        .unwrap();
    for _ in 0..messages {
        assert!(frame(&mut socket).1.contains("invalidJSON"));
    }
}

#[test]
fn the_first_check_of_the_listener_that_fails_refuses_it() {
    use ListenRefusalCode::{EndpointInUse, InvalidRuntimeConfiguration, ResourceUnavailable};
    let files = Files::new("refused");
    let taken = listen(plain()).unwrap();
    let (_, taken) = taken_address(&taken);
    let tls = || files.listening("own.crt", "own.key");
    for (listening, code) in [
        (
            Listening {
                tls_key: None,
                web_bind: "0.0.0.0:0".to_owned(),
                ..tls()
            },
            InvalidRuntimeConfiguration,
        ),
        (
            Listening {
                web_bind: "0.0.0.0:0".to_owned(),
                ..plain()
            },
            InvalidRuntimeConfiguration,
        ),
        (
            Listening {
                web_bind: "0.0.0.0:0".to_owned(),
                ..tls()
            },
            InvalidRuntimeConfiguration,
        ),
        (
            Listening {
                web_origin: Some("http://shack.example".to_owned()),
                ..files.listening("none.crt", "own.key")
            },
            InvalidRuntimeConfiguration,
        ),
        (
            Listening {
                web_bind: taken.clone(),
                ..files.listening("none.crt", "own.key")
            },
            ResourceUnavailable,
        ),
        (files.listening("", "own.key"), ResourceUnavailable),
        (files.listening("own.key", "own.key"), ResourceUnavailable),
        (files.listening("own.crt", "own.crt"), ResourceUnavailable),
        (files.listening("own.crt", "other.key"), ResourceUnavailable),
        (
            Listening {
                web_bind: taken.clone(),
                ..plain()
            },
            EndpointInUse,
        ),
        (
            Listening {
                web_bind: "nowhere".to_owned(),
                ..plain()
            },
            ResourceUnavailable,
        ),
    ] {
        let given = format!("{listening:?}");
        assert_eq!(listen(listening).err(), Some(code), "{given}");
    }
}

fn taken_address(setup: &Setup) -> (String, String) {
    let (scheme, address) = setup.link.address().split_once("://").unwrap();
    (scheme.to_owned(), address.to_owned())
}

#[test]
fn a_source_commit_is_forty_small_hexadecimal_digits() {
    let commit = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(source_commit(Some(commit)), commit);
    let capitals = commit.to_uppercase();
    for other in [None, Some(""), Some(&commit[1..]), Some(capitals.as_str())] {
        assert_eq!(source_commit(other), "unknown");
    }
}
