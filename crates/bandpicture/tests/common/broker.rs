//! The broker's end of the pskSpots connection: the TLS front that puts TLS before the PSK Reporter
//! simulator, which has none, and the witness that tells what that simulator published. Every
//! certificate is made at the test's run.

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rcgen::{
    date_time_ymd, BasicConstraints, Certificate, CertificateParams, DnType,
    ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair, KeyUsagePurpose,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use wsjt_rust_bandpicture::{feed_session, AcceptedRootsSeam, RootCertificate};

use super::HANGS;

// ---------------------------------------------------------------------------------------------
// The certificates.

struct Pki {
    root: Vec<u8>,
    /// With a certificate for PSK Reporter's broker, over an intermediate, to the root.
    server: Arc<ServerConfig>,
}

struct Authority {
    certificate: Certificate,
    issuer: Issuer<'static, KeyPair>,
}

fn params(name: &str, hosts: &[&str]) -> CertificateParams {
    let hosts: Vec<String> = hosts.iter().map(|h| h.to_string()).collect();
    let mut params = CertificateParams::new(hosts).expect("the names");
    params.distinguished_name.push(DnType::CommonName, name);
    params.not_before = date_time_ymd(2020, 1, 1);
    params.not_after = date_time_ymd(2090, 1, 1);
    params.use_authority_key_identifier_extension = true;
    params
}

fn authority(name: &str, issuer: Option<&Authority>) -> Authority {
    let mut params = params(name, &[]);
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let key = KeyPair::generate().expect("a key");
    let certificate = match issuer {
        Some(authority) => params.signed_by(&key, &authority.issuer),
        None => params.self_signed(&key),
    };
    Authority {
        certificate: certificate.expect("a certificate"),
        issuer: Issuer::new(params, key),
    }
}

fn server(intermediate: &Authority, hosts: &[&str]) -> Arc<ServerConfig> {
    let mut params = params("the broker of a test", hosts);
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    let key = KeyPair::generate().expect("a key");
    let leaf = params
        .signed_by(&key, &intermediate.issuer)
        .expect("a certificate");
    let chain: Vec<CertificateDer<'static>> =
        vec![leaf.der().clone(), intermediate.certificate.der().clone()];
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let config = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .expect("the TLS versions")
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .expect("the broker's certificate");
    Arc::new(config)
}

/// The cryptography of the tests' TLS.
pub fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

fn pki() -> &'static Pki {
    static PKI: OnceLock<Pki> = OnceLock::new();
    PKI.get_or_init(|| {
        let root = authority("Accepted root of the tests", None);
        let intermediate = authority("Intermediate of the tests", Some(&root));
        Pki {
            root: root.certificate.der().to_vec(),
            server: server(&intermediate, &[feed_session::BROKER_HOST]),
        }
    })
}

/// The root at which the certificate of the TLS front ends, in DER.
pub fn test_root() -> Vec<u8> {
    pki().root.clone()
}

/// The TestFake of the accepted roots: the root of the tests in place of the two built in.
pub struct TestRoots;

impl AcceptedRootsSeam for TestRoots {
    fn accepted_roots(&self) -> Vec<RootCertificate> {
        vec![RootCertificate(test_root())]
    }
}

// ---------------------------------------------------------------------------------------------
// MQTT 3.1.1.

/// A packet with its Remaining Length.
pub fn packet(first: u8, body: &[u8]) -> Vec<u8> {
    let mut bytes = vec![first];
    let mut length = body.len();
    loop {
        let digit = (length % 128) as u8;
        length /= 128;
        bytes.push(if length > 0 { digit | 0x80 } else { digit });
        if length == 0 {
            break;
        }
    }
    bytes.extend_from_slice(body);
    bytes
}

fn string(text: &str) -> Vec<u8> {
    let mut bytes = (text.len() as u16).to_be_bytes().to_vec();
    bytes.extend_from_slice(text.as_bytes());
    bytes
}

struct Body<'a>(&'a [u8]);

impl<'a> Body<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Some(head)
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }
    fn string(&mut self) -> Option<String> {
        let length = self.u16()?;
        String::from_utf8(self.take(length.into())?.to_vec()).ok()
    }
}

/// Takes the first whole packet off the buffer.
pub fn next_packet(buffer: &mut Vec<u8>) -> Option<(u8, Vec<u8>)> {
    let mut length = 0usize;
    let mut at = 1;
    loop {
        let digit = *buffer.get(at)?;
        length |= usize::from(digit & 0x7F) << (7 * (at - 1));
        at += 1;
        if digit & 0x80 == 0 {
            break;
        }
        assert!(at <= 4, "a Remaining Length of more than four bytes");
    }
    if buffer.len() < at + length {
        return None;
    }
    let first = buffer[0];
    let body = buffer[at..at + length].to_vec();
    buffer.drain(..at + length);
    Some((first, body))
}

// ---------------------------------------------------------------------------------------------
// The threads of a listener.

/// Set when the owner of the threads is dropped; every loop of a thread ends on it.
type Stop = Arc<AtomicBool>;

fn stopped(stop: &AtomicBool) -> bool {
    stop.load(Ordering::Relaxed)
}

/// A listener's thread, which serves each connection on a thread of its own. Dropped, it stops
/// and joins them all, so that none is inside TLS when the test returns.
struct Running {
    stop: Stop,
    acceptor: Option<JoinHandle<()>>,
}

impl Running {
    /// `each` makes, for an opened connection, what its thread does.
    fn start<F, G>(listener: TcpListener, stop: Stop, mut each: F) -> Self
    where
        F: FnMut(TcpStream) -> G + Send + 'static,
        G: FnOnce() + Send + 'static,
    {
        listener.set_nonblocking(true).expect("no blocking");
        let stopping = stop.clone();
        let acceptor = thread::spawn(move || {
            let mut served = Vec::new();
            while !stopped(&stopping) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        stream.set_nonblocking(false).expect("blocking");
                        served.push(thread::spawn(each(stream)));
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => pause(),
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(e) => panic!("a connection: {e}"),
                }
            }
            for thread in served {
                // A thread that panicked has said so already.
                let _ = thread.join();
            }
        });
        Running {
            stop,
            acceptor: Some(acceptor),
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(acceptor) = self.acceptor.take() {
            let _ = acceptor.join();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// TLS at the server's side.

/// A read of a connection that does not block.
enum Read1 {
    Bytes(usize),
    NothingYet,
    Ended,
}

fn read_some(stream: &mut impl Read, buffer: &mut [u8]) -> Read1 {
    match stream.read(buffer) {
        Ok(0) => Read1::Ended,
        Ok(n) => Read1::Bytes(n),
        Err(e) if e.kind() == ErrorKind::WouldBlock => Read1::NothingYet,
        Err(e) if e.kind() == ErrorKind::Interrupted => Read1::NothingYet,
        Err(_) => Read1::Ended,
    }
}

fn pause() {
    thread::sleep(Duration::from_millis(1));
}

/// The TLS handshake at the server's side; None when it fails or the owner stops.
fn secure(
    stream: TcpStream,
    stop: &AtomicBool,
) -> Option<StreamOwned<ServerConnection, TcpStream>> {
    stream.set_nodelay(true).expect("no delay");
    stream.set_nonblocking(true).expect("no blocking");
    let connection = ServerConnection::new(pki().server.clone()).expect("a TLS server");
    let mut tls = StreamOwned::new(connection, stream);
    while tls.conn.is_handshaking() {
        if stopped(stop) {
            return None;
        }
        match tls.conn.complete_io(&mut tls.sock) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => pause(),
            Err(_) => return None,
        }
    }
    // What the handshake left to send goes out.
    flush_tls(&mut tls, stop).then_some(tls)
}

/// Sends what TLS holds; false when the connection fails or the owner stops.
fn flush_tls(tls: &mut StreamOwned<ServerConnection, TcpStream>, stop: &AtomicBool) -> bool {
    while tls.conn.wants_write() {
        if stopped(stop) {
            return false;
        }
        match tls.conn.write_tls(&mut tls.sock) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => pause(),
            Err(_) => return false,
        }
    }
    true
}

fn write_all(
    tls: &mut StreamOwned<ServerConnection, TcpStream>,
    bytes: &[u8],
    stop: &AtomicBool,
) -> bool {
    if tls.conn.writer().write_all(bytes).is_err() {
        return false;
    }
    flush_tls(tls, stop)
}

// ---------------------------------------------------------------------------------------------
// The TLS front of the PSK Reporter simulator.

/// The TLS front; dropped, it stops and joins its threads.
pub struct Front {
    pub address: SocketAddr,
    _threads: Running,
}

/// Takes TLS connections and carries their bytes, unchanged, to and from the
/// simulator's plain MQTT port.
pub fn tls_front_of(simulator: SocketAddr) -> Front {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("its address");
    let stop = Stop::default();
    let stopping = stop.clone();
    let threads = Running::start(listener, stop, move |stream| {
        let stop = stopping.clone();
        move || carry(stream, simulator, &stop)
    });
    Front {
        address,
        _threads: threads,
    }
}

/// The variable that gives the address of the PSK Reporter simulator, such as 127.0.0.1:1883.
pub const SIMULATOR_ADDRESS_VARIABLE: &str = "WSJT_RUST_TEST_PSKREPORTER_ADDRESS";

/// The address of the PSK Reporter simulator from the value of SIMULATOR_ADDRESS_VARIABLE:
/// 127.0.0.1:1883 where it is not set or empty.
#[track_caller]
pub fn simulator_address(given: Option<&str>) -> SocketAddr {
    let address = given.filter(|value| !value.is_empty());
    let address = address.unwrap_or("127.0.0.1:1883");
    address.parse().unwrap_or_else(|_| {
        panic!("inconclusive: {SIMULATOR_ADDRESS_VARIABLE} holds no address: {address:?}")
    })
}

/// `simulator_address` of the environment.
#[track_caller]
pub fn simulator_address_given() -> SocketAddr {
    simulator_address(std::env::var(SIMULATOR_ADDRESS_VARIABLE).ok().as_deref())
}

/// The longest a step asked of `pskr_simulator.py` takes: a protection against hanging, after
/// which the run is INCONCLUSIVE.
pub const TESTER_HANGS: Duration = Duration::from_secs(180);

/// Asks `project-settings/tools/pskr_simulator.py`, which runs around these tests, for a step
/// of the PSK Reporter simulator; that file lists the steps.
pub fn ask_simulator(step: &str) {
    // Past libtest's capture, and in one write: the tool may read it from a shared stream.
    let _ = std::io::stderr().write_all(format!("TESTER: {step}\n").as_bytes());
}

/// What `get` gives once it succeeds; without that within TESTER_HANGS the simulator did not do
/// `step`, and the run is INCONCLUSIVE.
fn once_done<T>(step: &str, mut get: impl FnMut() -> std::io::Result<T>) -> T {
    let begun = Instant::now();
    loop {
        let why = match get() {
            Ok(got) => return got,
            Err(why) => why,
        };
        if begun.elapsed() >= TESTER_HANGS {
            inconclusive(&format!(
                "the simulator did not do {step} within {TESTER_HANGS:?}: {why}"
            ));
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Waits until the port of the simulator asked to stop is free, so that the next test does not
/// reach it while it ends. It opens no connection to look: the simulator keeps one that says
/// nothing, and its stop waits for it.
pub fn wait_for_simulators_stop(simulator: SocketAddr) {
    once_done("pskr_stop", || TcpListener::bind(simulator));
}

/// The exit code the gate reads as INCONCLUSIVE.
pub const INCONCLUSIVE: i32 = 77;

/// Ends the test binary as INCONCLUSIVE: the simulator did not do a step it was asked for, so
/// the run proves nothing of the product, neither a pass nor a fail.
pub fn inconclusive(why: &str) -> ! {
    // Past libtest's capture, which an exit drops.
    let _ = writeln!(std::io::stderr(), "INCONCLUSIVE: {why}");
    std::process::exit(INCONCLUSIVE)
}

/// A PUBLISH packet: its first byte and its body.
pub type Published = (u8, Vec<u8>);

/// The witness of the PSK Reporter simulator: a plain MQTT 3.1.1 subscriber of the tests at the
/// simulator itself, beside the TLS front and the product. What it holds the simulator published;
/// its connection's end is the simulator's stop (`pskr_stop` disconnects every client). Dropped,
/// it stops and joins its thread.
pub struct Witness {
    got: Arc<Mutex<Vec<Published>>>,
    ended: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Witness {
    /// Connects as `client_id` without keep-alive, subscribes to `filter` at QoS 0 and returns
    /// once the simulator has granted it. The simulator may still be starting: a session it does
    /// not take or grant is tried again.
    pub fn subscribe(simulator: SocketAddr, client_id: &str, filter: &str) -> Self {
        let (mut stream, mut unread) =
            once_done("pskr_start", || Self::session(simulator, client_id, filter));
        let got = Arc::new(Mutex::new(Vec::new()));
        let ended = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        stream
            .set_read_timeout(Some(Duration::from_millis(50)))
            .expect("a timeout");
        let thread = {
            let (got, ended, stop) = (got.clone(), ended.clone(), stop.clone());
            thread::spawn(move || {
                let mut buffer = [0u8; 4096];
                while !stop.load(Ordering::SeqCst) {
                    // The wait only looks: Windows can lose what comes just as a read that takes
                    // it runs out of time.
                    let come = stream.peek(&mut [0]);
                    match come.and_then(|_| stream.read(&mut buffer)) {
                        Ok(0) => break,
                        Ok(n) => unread.extend_from_slice(&buffer[..n]),
                        Err(e)
                            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                        Err(_) => break,
                    }
                    while let Some((first, body)) = next_packet(&mut unread) {
                        if first & 0xF0 == 0x30 {
                            got.lock().expect("the witness").push((first, body));
                        }
                    }
                }
                ended.store(true, Ordering::SeqCst);
            })
        };
        Witness {
            got,
            ended,
            stop,
            thread: Some(thread),
        }
    }

    /// One try of a session with its subscription granted: its stream and what was read beyond.
    fn session(
        simulator: SocketAddr,
        client_id: &str,
        filter: &str,
    ) -> std::io::Result<(TcpStream, Vec<u8>)> {
        let mut stream = TcpStream::connect_timeout(&simulator, Duration::from_secs(1))?;
        stream.set_read_timeout(Some(HANGS))?;
        let mut connect = string("MQTT");
        connect.extend_from_slice(&[4, 2, 0, 0]);
        connect.extend(string(client_id));
        stream.write_all(&packet(0x10, &connect))?;
        let mut subscribe = vec![0, 1];
        subscribe.extend(string(filter));
        subscribe.push(0);
        stream.write_all(&packet(0x82, &subscribe))?;
        let mut unread = Vec::new();
        for granted in [(0x20, vec![0, 0]), (0x90, vec![0, 1, 0])] {
            let answer = loop {
                if let Some(packet) = next_packet(&mut unread) {
                    break packet;
                }
                let mut buffer = [0u8; 4096];
                match stream.read(&mut buffer)? {
                    0 => return Err(ErrorKind::UnexpectedEof.into()),
                    n => unread.extend_from_slice(&buffer[..n]),
                }
            };
            if answer != granted {
                let why = format!("answered {answer:02X?}, not {granted:02X?}");
                return Err(std::io::Error::new(ErrorKind::InvalidData, why));
            }
        }
        Ok((stream, unread))
    }

    /// The PUBLISH packets the simulator sent it, in order: (first byte, body).
    pub fn published(&self) -> Vec<Published> {
        self.got.lock().expect("the witness").clone()
    }

    /// The simulator ended its session.
    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }
}

impl Drop for Witness {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The topic and the payload of the body of a PUBLISH at QoS 0.
pub fn topic_and_payload(body: &[u8]) -> (String, Vec<u8>) {
    let mut b = Body(body);
    let topic = b.string().expect("a topic");
    (topic, b.0.to_vec())
}

fn carry(stream: TcpStream, simulator: SocketAddr, stop: &AtomicBool) {
    let Some(mut tls) = secure(stream, stop) else {
        return;
    };
    let Ok(mut plain) = TcpStream::connect(simulator) else {
        return;
    };
    plain.set_nonblocking(true).expect("no blocking");
    let mut buffer = [0u8; 4096];
    while !stopped(stop) {
        let mut idle = true;
        match read_some(&mut tls, &mut buffer) {
            Read1::Bytes(n) => {
                idle = false;
                plain.set_nonblocking(false).expect("blocking");
                if plain.write_all(&buffer[..n]).is_err() {
                    return;
                }
                plain.set_nonblocking(true).expect("no blocking");
            }
            Read1::NothingYet => {}
            Read1::Ended => return,
        }
        match read_some(&mut plain, &mut buffer) {
            Read1::Bytes(n) => {
                idle = false;
                if !write_all(&mut tls, &buffer[..n], stop) {
                    return;
                }
            }
            Read1::NothingYet => {}
            Read1::Ended => return,
        }
        if idle {
            pause();
        }
    }
}
