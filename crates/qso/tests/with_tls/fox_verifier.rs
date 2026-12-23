//! The Fox verifier's end of the foxVerification connection: an HTTPS server on a free port of
//! 127.0.0.1 that records each request and answers it with what the test gives for its code, once
//! the test gives it. Every certificate is made at the test's run; nothing reaches the internet.

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rcgen::{
    date_time_ymd, BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use wsjt_rust_bandpicture::RootCertificate;

/// The certificate the server shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// Valid for 127.0.0.1, signed by the accepted root.
    Good,
    OtherName,
    Expired,
    /// Signed by a root that is not accepted.
    OtherRoot,
}

const SHOWN: [Shown; 4] = [
    Shown::Good,
    Shown::OtherName,
    Shown::Expired,
    Shown::OtherRoot,
];

struct Pki {
    root: Vec<u8>,
    configs: Vec<(Shown, Arc<ServerConfig>)>,
}

fn params(name: &str, hosts: &[&str], until: i32) -> CertificateParams {
    let hosts: Vec<String> = hosts.iter().map(|h| h.to_string()).collect();
    let mut params = CertificateParams::new(hosts).expect("the names");
    params.distinguished_name.push(DnType::CommonName, name);
    params.not_before = date_time_ymd(2020, 1, 1);
    params.not_after = date_time_ymd(until, 1, 1);
    params
}

/// A root certificate in DER, and what signs with it.
fn root(name: &str) -> (Vec<u8>, Issuer<'static, KeyPair>) {
    let mut params = params(name, &[], 2090);
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let key = KeyPair::generate().expect("a key");
    let certificate = params.self_signed(&key).expect("a root");
    (certificate.der().to_vec(), Issuer::new(params, key))
}

fn config(issuer: &Issuer<'static, KeyPair>, host: &str, until: i32) -> Arc<ServerConfig> {
    let mut params = params("the Fox verifier of a test", &[host], until);
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    let key = KeyPair::generate().expect("a key");
    let leaf = params.signed_by(&key, issuer).expect("a certificate");
    let chain: Vec<CertificateDer<'static>> = vec![leaf.der().clone()];
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("the TLS versions")
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .expect("the server's certificate");
    Arc::new(config)
}

fn pki() -> &'static Pki {
    static PKI: OnceLock<Pki> = OnceLock::new();
    PKI.get_or_init(|| {
        let (accepted, issuer) = root("Accepted root of the tests");
        let (_, other) = root("Another root");
        let configs = SHOWN.map(|shown| {
            let config = match shown {
                Shown::Good => config(&issuer, "127.0.0.1", 2090),
                Shown::OtherName => config(&issuer, "elsewhere.example", 2090),
                Shown::Expired => config(&issuer, "127.0.0.1", 2021),
                Shown::OtherRoot => config(&other, "127.0.0.1", 2090),
            };
            (shown, config)
        });
        Pki {
            root: accepted,
            configs: configs.into(),
        }
    })
}

/// The root the product accepts in these tests.
pub fn accepted_roots() -> Vec<RootCertificate> {
    vec![RootCertificate(pki().root.clone())]
}

/// What the server answers to a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Say(u16, String),
    Redirect(String),
    /// It closes the connection without an answer.
    Close,
}

/// An answer with status 200.
pub fn ok(body: &str) -> Reply {
    Reply::Say(200, body.into())
}

/// A request as it came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// "GET /check/... HTTP/1.1".
    pub line: String,
    /// The names in lower case.
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(n, _)| n == name);
        found.map(|(_, value)| value.as_str())
    }
}

struct State {
    shown: Shown,
    requests: Vec<Request>,
    handshakes_failed: usize,
    /// The answers given so far, by the code in the request's path.
    replies: HashMap<String, Reply>,
    answered: usize,
}

type Shared = Arc<Mutex<State>>;

/// The server; dropped, it stops and joins its threads.
pub struct FoxVerifier {
    port: u16,
    state: Shared,
    stop: Arc<AtomicBool>,
    acceptor: Option<JoinHandle<()>>,
}

const PAUSE: Duration = Duration::from_millis(1);
/// A test that waits longer for what must come fails.
const PATIENCE: Duration = Duration::from_secs(10);

fn waits(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
    )
}

/// Runs `step` until it is true.
#[track_caller]
pub fn until(what: &str, mut step: impl FnMut() -> bool) {
    let started = Instant::now();
    while !step() {
        assert!(started.elapsed() < PATIENCE, "{what} did not come");
        thread::sleep(PAUSE);
    }
}

impl FoxVerifier {
    pub fn start() -> FoxVerifier {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let port = listener.local_addr().expect("its address").port();
        listener.set_nonblocking(true).expect("no blocking");
        let state = Arc::new(Mutex::new(State {
            shown: Shown::Good,
            requests: Vec::new(),
            handshakes_failed: 0,
            replies: HashMap::new(),
            answered: 0,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (shared, stopping) = (state.clone(), stop.clone());
        let acceptor = thread::spawn(move || {
            let mut served = Vec::new();
            while !stopping.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let (state, stop) = (shared.clone(), stopping.clone());
                        served.push(thread::spawn(move || serve(stream, &state, &stop)));
                    }
                    Err(e) if waits(e.kind()) => thread::sleep(PAUSE),
                    Err(e) => panic!("a connection: {e}"),
                }
            }
            for thread in served {
                let _ = thread.join();
            }
        });
        FoxVerifier {
            port,
            state,
            stop,
            acceptor: Some(acceptor),
        }
    }

    pub fn url(&self) -> String {
        format!("https://127.0.0.1:{}", self.port)
    }

    /// The certificate of the connections from now on.
    pub fn show(&self, shown: Shown) {
        self.state.lock().unwrap().shown = shown;
    }

    /// The answer to every request with this code; the requests that wait for it get it now.
    pub fn answer(&self, code: &str, reply: Reply) {
        let mut state = self.state.lock().unwrap();
        state.replies.insert(code.into(), reply);
    }

    pub fn requests(&self) -> Vec<Request> {
        self.state.lock().unwrap().requests.clone()
    }

    pub fn answered(&self) -> usize {
        self.state.lock().unwrap().answered
    }

    pub fn handshakes_failed(&self) -> usize {
        self.state.lock().unwrap().handshakes_failed
    }
}

impl Drop for FoxVerifier {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(acceptor) = self.acceptor.take() {
            let _ = acceptor.join();
        }
    }
}

fn serve(stream: TcpStream, state: &Shared, stop: &AtomicBool) {
    stream.set_nonblocking(false).expect("blocking");
    let wait = Some(Duration::from_millis(20));
    stream.set_read_timeout(wait).expect("a read timeout");
    stream.set_nodelay(true).expect("no delay");
    let shown = state.lock().unwrap().shown;
    let configs = &pki().configs;
    let (_, config) = configs.iter().find(|(s, _)| *s == shown).expect("made");
    let connection = ServerConnection::new(config.clone()).expect("a TLS server");
    let mut tls = StreamOwned::new(connection, stream);
    while tls.conn.is_handshaking() {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match tls.conn.complete_io(&mut tls.sock) {
            Ok(_) => {}
            Err(e) if waits(e.kind()) => {}
            Err(_) => {
                state.lock().unwrap().handshakes_failed += 1;
                return;
            }
        }
    }
    let Some(request) = read_request(&mut tls, state, stop) else {
        return;
    };
    let code = code_of(&request);
    state.lock().unwrap().requests.push(request);
    let reply = loop {
        if let Some(reply) = state.lock().unwrap().replies.get(&code) {
            break reply.clone();
        }
        if stop.load(Ordering::Relaxed) {
            return;
        }
        thread::sleep(PAUSE);
    };
    let (status, header, body) = match reply {
        Reply::Say(status, body) => (status, String::new(), body),
        Reply::Redirect(to) => (302, format!("Location: {to}\r\n"), String::new()),
        Reply::Close => {
            state.lock().unwrap().answered += 1;
            return;
        }
    };
    let length = body.len();
    let text = format!(
        "HTTP/1.1 {status} Answer\r\n{header}Content-Type: text/plain\r\nContent-Length: {length}\r\n\
         Connection: close\r\n\r\n{body}"
    );
    // The product may have given the request up; then there is nobody to answer.
    let _ = tls.write_all(text.as_bytes());
    tls.conn.send_close_notify();
    let _ = tls.flush();
    state.lock().unwrap().answered += 1;
}

/// The six digits of ".../<code>.text".
fn code_of(request: &Request) -> String {
    let path = request.line.split(' ').nth(1).unwrap_or_default();
    let last = path.rsplit('/').next().unwrap_or_default();
    last.trim_end_matches(".text").into()
}

fn read_request(
    tls: &mut StreamOwned<ServerConnection, TcpStream>,
    state: &Shared,
    stop: &AtomicBool,
) -> Option<Request> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 2048];
    loop {
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&bytes[..end]).into_owned();
            let mut lines = head.split("\r\n");
            let line = lines.next().unwrap_or_default().into();
            let headers = lines.filter_map(|l| l.split_once(':'));
            return Some(Request {
                line,
                headers: headers
                    .map(|(name, value)| (name.to_lowercase(), value.trim().into()))
                    .collect(),
                body: String::from_utf8_lossy(&bytes[end + 4..]).into_owned(),
            });
        }
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        match tls.read(&mut buffer) {
            Ok(0) => return None,
            Ok(n) => bytes.extend_from_slice(&buffer[..n]),
            Err(e) if waits(e.kind()) => {}
            // In TLS 1.3 the product's refusal of the certificate comes after the server's end of
            // the handshake.
            Err(_) => {
                state.lock().unwrap().handshakes_failed += 1;
                return None;
            }
        }
    }
}
