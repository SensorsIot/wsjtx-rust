//! The product's fillers of the CodeSeams that reach the PC: the folder of the log file, UDP,
//! TQSL's process, the upload file, the passed time, the shack time and the random source.

use std::cell::RefCell;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use wsjt_rust_settings::OperatingSystemRandom;
use wsjt_rust_shacktime::{CurrentTimeMs, ShackTime};

use crate::limits::log_file::FILE_NAME;
use crate::seams::{
    FileNotWritten, LinkOpening, MulticastInterface, MulticastOptions, PassedTimeMs,
    PassedTimeSeam, RandomSeam, ShackTimeSeam, StoreError, StoreSeam, TqslCommand, TqslProcess,
    TqslProgram, TqslSeam, UdpLink, UdpOpening, UdpSeam, UploadFileSeam,
};

/// StoreSeam on a folder of the PC.
pub struct LogFolder {
    folder: PathBuf,
}

impl LogFolder {
    /// The new content, beside the log file until it takes its place.
    const NEW_FILE: &'static str = "wsjt-rust-shacklog.adi.new";

    /// The folder `folder`: the path of SettingsPort::runDirectory, or the dataDirectory where it
    /// has none, as the entry point takes it at the shack's start.
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// The path of the log file, whether or not it stands there; the program names it to the
    /// operator at LogFileRead::ReadError ('CL-005-09').
    pub fn log_file(&self) -> PathBuf {
        self.folder.join(FILE_NAME)
    }

    /// Puts a file of `content` in the place of the log file, in one step.
    fn put(&self, content: &[u8]) -> Result<(), StoreError> {
        let new = self.folder.join(Self::NEW_FILE);
        File::create(&new)
            .and_then(|mut file| file.write_all(content).and_then(|()| file.sync_all()))
            .and_then(|()| fs::rename(&new, self.log_file()))
            .map_err(|error| {
                let _ = fs::remove_file(&new);
                store_error(error)
            })
    }

    /// Writes a copy of the log file, one of form `form`, under the first free name of its copies
    /// and gives its path; absent without a log file.
    fn keep_copy(&self, form: i64) -> io::Result<Option<PathBuf>> {
        let content = match fs::read(self.log_file()) {
            Err(error) if does_not_exist(&error) => return Ok(None),
            content => content?,
        };
        let mut number = 1u64;
        loop {
            let copy = self.folder.join(copy_name(form, number));
            match write_new(&copy, &content) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
                written => return written.map(|()| Some(copy)),
            }
        }
    }

    /// An error where the log file stands there and cannot be replaced now. Its rename alone
    /// does not tell: Windows answers it "access denied" for a file another program has open,
    /// and replaces a file of which another has locked the content.
    fn check_free(&self) -> Result<(), StoreError> {
        let mut options = OpenOptions::new();
        options.read(true).write(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            /// GENERIC_READ, GENERIC_WRITE and DELETE of CreateFileW.
            const READ_WRITE_DELETE: u32 = 0x8000_0000 | 0x4000_0000 | 0x0001_0000;
            options.access_mode(READ_WRITE_DELETE);
        }
        match options
            .open(self.log_file())
            .and_then(|mut file| io::copy(&mut file, &mut io::sink()))
        {
            Err(error) if !does_not_exist(&error) => Err(store_error(error)),
            _ => Ok(()),
        }
    }
}

/// Writes a file that is not there yet; it stands whole, or an error leaves none.
fn write_new(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let written = file.write_all(content).and_then(|()| file.sync_all());
    drop(file);
    if written.is_err() {
        let _ = fs::remove_file(path);
    }
    written
}

/// The name of the copy of a log file of form `form`, the `number`th.
fn copy_name(form: i64, number: u64) -> String {
    let (stem, ending) = name_pieces();
    format!("{stem}.{COPY_WORD}{form}-{number}.{ending}")
}

/// What stands before the form number in the name of a copy.
const COPY_WORD: &str = "form-";

/// The name of the log file before and after its last full stop.
fn name_pieces() -> (&'static str, &'static str) {
    FILE_NAME
        .rsplit_once('.')
        .expect("the log file has an ending")
}

/// Whether a file of this name is the log file or one of its copies: with one in the dataDirectory
/// no file of an earlier version is taken over ('CL-005-20').
pub fn is_log_file(file_name: &str) -> bool {
    let name = file_name.to_lowercase();
    let (stem, ending) = name_pieces();
    let numbers = name
        .strip_prefix(stem)
        .and_then(|rest| rest.strip_prefix('.'))
        .and_then(|rest| rest.strip_prefix(COPY_WORD))
        .and_then(|rest| rest.strip_suffix(ending))
        .and_then(|rest| rest.strip_suffix('.'))
        .and_then(|numbers| numbers.split_once('-'));
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    name == FILE_NAME || numbers.is_some_and(|(form, n)| is_number(form) && is_number(n))
}

/// Whether the PC's operating system answers that the file or its directory does not exist: on
/// Windows ERROR_FILE_NOT_FOUND and ERROR_PATH_NOT_FOUND, else ENOENT. io::ErrorKind::NotFound
/// also holds a network share that is not reached.
fn does_not_exist(error: &io::Error) -> bool {
    let code = error.raw_os_error();
    code == Some(2) || cfg!(windows) && code == Some(3)
}

/// `error` of a call on the log file: on Windows ERROR_SHARING_VIOLATION and
/// ERROR_LOCK_VIOLATION tell that another program has it locked.
fn store_error(error: io::Error) -> StoreError {
    if cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33)) {
        StoreError::Locked
    } else {
        StoreError::Failed(error)
    }
}

impl StoreSeam for LogFolder {
    fn read(&mut self) -> Result<Option<Vec<u8>>, StoreError> {
        match fs::read(self.log_file()) {
            Ok(content) => Ok(Some(content)),
            Err(error) if does_not_exist(&error) => Ok(None),
            Err(error) => Err(store_error(error)),
        }
    }

    fn create(&mut self, content: &[u8]) -> Result<(), StoreError> {
        if self.log_file().try_exists().map_err(StoreError::Failed)? {
            return Err(StoreError::Failed(io::ErrorKind::AlreadyExists.into()));
        }
        self.put(content)
    }

    fn replace(&mut self, content: &[u8]) -> Result<(), StoreError> {
        self.check_free()?;
        // A file locked since the check is told by a second one.
        self.put(content)
            .map_err(|error| self.check_free().err().unwrap_or(error))
    }

    fn replace_with_copy(&mut self, content: &[u8], form: i64) -> Result<(), StoreError> {
        // A log file held against its change costs no copy.
        self.check_free()?;
        let copy = self.keep_copy(form).map_err(store_error)?;
        let replaced = self.replace(content);
        if let (Err(_), Some(copy)) = (&replaced, copy) {
            let _ = fs::remove_file(copy);
        }
        replaced
    }
}

/// UdpSeam on the PC's UDP sockets.
pub struct OperatingSystemUdp {
    _private: (),
}

impl OperatingSystemUdp {
    /// The PC's UDP.
    pub fn new() -> Self {
        Self { _private: () }
    }
}

impl Default for OperatingSystemUdp {
    fn default() -> Self {
        Self::new()
    }
}

impl UdpSeam for OperatingSystemUdp {
    /// An IP address opens its link in the call. A host name is resolved by the PC's resolver
    /// on a thread of its own, and the link opens to the first address it gives; the opening
    /// runs as long as the resolver takes.
    fn open(&mut self, opening: &LinkOpening) -> Box<dyn UdpOpening> {
        if let Ok(ip) = opening.address.parse::<IpAddr>() {
            let link = open_link(SocketAddr::new(ip, opening.port), &opening.multicast);
            return Box::new(ResolvingOpening {
                resolved: Resolved::Ended(Some(link)),
                multicast: opening.multicast,
            });
        }
        let (sender, receiver) = mpsc::channel();
        let (address, port) = (opening.address.clone(), opening.port);
        let resolved = match thread::Builder::new()
            .name("wsjt-rust-shacklog-resolve".into())
            .spawn(move || {
                // The answer to an opening that was dropped is not taken.
                let _ = sender.send(resolve(&address, port));
            }) {
            Ok(_) => Resolved::Waiting(receiver),
            Err(error) => Resolved::Ended(Some(Err(error))),
        };
        Box::new(ResolvingOpening {
            resolved,
            multicast: opening.multicast,
        })
    }
}

/// The first address `address` resolves to, by the PC's resolver.
fn resolve(address: &str, port: u16) -> io::Result<SocketAddr> {
    (address, port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the address resolves to none"))
}

/// An opening of OperatingSystemUdp.
struct ResolvingOpening {
    resolved: Resolved,
    multicast: MulticastOptions,
}

enum Resolved {
    /// The resolver's thread answers here.
    Waiting(mpsc::Receiver<io::Result<SocketAddr>>),
    /// The end, until it is given.
    Ended(Option<io::Result<Box<dyn UdpLink>>>),
}

impl UdpOpening for ResolvingOpening {
    fn ended(&mut self) -> Option<io::Result<Box<dyn UdpLink>>> {
        match &mut self.resolved {
            Resolved::Ended(end) => end.take(),
            Resolved::Waiting(receiver) => match receiver.try_recv() {
                Ok(target) => Some(target.and_then(|target| open_link(target, &self.multicast))),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(io::Error::other(
                    "the resolver's thread ended without an answer",
                ))),
            },
        }
    }
}

/// The link to `target`, a socket bound to any local address and port.
fn open_link(target: SocketAddr, options: &MulticastOptions) -> io::Result<Box<dyn UdpLink>> {
    let socket = Socket::new(
        Domain::for_address(target),
        Type::DGRAM,
        Some(Protocol::UDP),
    )?;
    let local = match target.ip() {
        IpAddr::V4(ip) => {
            if ip.is_multicast() {
                socket.set_multicast_ttl_v4(options.ttl)?;
                socket.set_multicast_loop_v4(options.loopback)?;
                if let Some(MulticastInterface::V4Address(interface)) = options.interface {
                    socket.set_multicast_if_v4(&interface)?;
                }
            }
            SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))
        }
        IpAddr::V6(ip) => {
            if ip.is_multicast() {
                socket.set_multicast_hops_v6(options.ttl)?;
                socket.set_multicast_loop_v6(options.loopback)?;
                if let Some(MulticastInterface::V6Index(index)) = options.interface {
                    socket.set_multicast_if_v6(index)?;
                }
            }
            SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0))
        }
    };
    socket.bind(&SockAddr::from(local))?;
    socket.set_nonblocking(true)?;
    Ok(Box::new(OperatingSystemLink {
        socket: socket.into(),
        target,
    }))
}

/// One link of OperatingSystemUdp: its socket and its UDPTarget.
struct OperatingSystemLink {
    socket: UdpSocket,
    target: SocketAddr,
}

/// The largest datagram UDP carries.
const DATAGRAM_MAX: usize = 65_536;

impl UdpLink for OperatingSystemLink {
    fn send(&mut self, datagram: &[u8]) -> io::Result<()> {
        self.socket.send_to(datagram, self.target).map(|_| ())
    }

    fn received(&mut self) -> Vec<Vec<u8>> {
        let mut datagrams = Vec::new();
        let mut buffer = vec![0u8; DATAGRAM_MAX];
        loop {
            match self.socket.recv_from(&mut buffer) {
                Ok((length, _)) => datagrams.push(buffer[..length].to_vec()),
                // Windows tells an unreachable port of an earlier send here.
                Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return datagrams,
            }
        }
    }
}

/// CREATE_NO_WINDOW of Windows' process creation flags ('CL-005-23').
const NO_WINDOW: u32 = 0x0800_0000;

/// TqslSeam on the PC's processes.
pub struct OperatingSystemTqsl {
    _private: (),
}

impl OperatingSystemTqsl {
    /// The PC's processes.
    pub fn new() -> Self {
        Self { _private: () }
    }
}

impl Default for OperatingSystemTqsl {
    fn default() -> Self {
        Self::new()
    }
}

impl TqslSeam for OperatingSystemTqsl {
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>> {
        let program = match &command.program {
            TqslProgram::Path(path) => path.as_os_str(),
            TqslProgram::SearchPath => "tqsl".as_ref(),
        };
        let child = Command::new(program)
            .args(&command.arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(NO_WINDOW)
            .spawn()?;
        Ok(Box::new(OperatingSystemTqslProcess {
            child,
            exit_code: None,
        }))
    }
}

/// TQSL's process of one upload.
struct OperatingSystemTqslProcess {
    child: Child,
    exit_code: Option<i32>,
}

impl TqslProcess for OperatingSystemTqslProcess {
    fn exit_code(&mut self) -> Option<i32> {
        if self.exit_code.is_none() {
            if let Ok(Some(status)) = self.child.try_wait() {
                // A process ended by a signal has no code; it counts as a failure.
                self.exit_code = Some(status.code().unwrap_or(-1));
            }
        }
        self.exit_code
    }

    fn end(&mut self) {
        if self.exit_code().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

impl Drop for OperatingSystemTqslProcess {
    fn drop(&mut self) {
        self.end();
    }
}

/// UploadFileSeam on a folder of the PC.
pub struct UploadFolder {
    folder: PathBuf,
    /// The files written so far, which tells each new file its name.
    written: u32,
}

impl UploadFolder {
    /// The folder `folder`, which the entry point names, in which each upload file stands.
    pub fn new(folder: PathBuf) -> Self {
        Self { folder, written: 0 }
    }
}

impl UploadFileSeam for UploadFolder {
    fn write(&mut self, text: &str) -> Result<PathBuf, FileNotWritten> {
        let (path, mut file) = loop {
            self.written = self.written.wrapping_add(1);
            let path = self.folder.join(format!(
                "wsjt-rust-lotw-upload-{}-{}.adi",
                std::process::id(),
                self.written
            ));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => break (path, file),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(FileNotWritten { path: None, error }),
            }
        };
        match file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
        {
            Ok(()) => Ok(path),
            Err(error) => Err(FileNotWritten {
                path: Some(path),
                error,
            }),
        }
    }

    fn remove(&mut self, path: &Path) -> io::Result<()> {
        match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

/// The filler of PassedTimeSeam: the PC's monotonic clock, from the moment `new` is called. The
/// time the PC sleeps counts.
#[derive(Debug, Clone, Copy)]
pub struct OperatingSystemPassedTime {
    origin: Instant,
}

impl OperatingSystemPassedTime {
    /// The passed time, 0 at this moment.
    #[allow(
        clippy::new_without_default,
        reason = "it reads a clock, which a default does not tell"
    )]
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl PassedTimeSeam for OperatingSystemPassedTime {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(i64::try_from(self.origin.elapsed().as_millis()).unwrap_or(i64::MAX))
    }
}

/// The shack's one ShackTime, which the entry point shares among its readers.
impl ShackTimeSeam for Rc<RefCell<ShackTime>> {
    fn current_time(&self) -> CurrentTimeMs {
        self.borrow().read_shack_time()
    }
}

impl RandomSeam for OperatingSystemRandom {
    fn random_u32(&mut self) -> u32 {
        wsjt_rust_settings::RandomSeam::random_u32(self)
    }
}

#[cfg(test)]
mod tests;
