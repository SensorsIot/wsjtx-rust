//! The product's fillers of the CodeSeams that reach the PC: the folder of the log files, UDP,
//! TQSL's process, the upload file, the passed time, the shack time and the random source.

use std::cell::RefCell;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use wsjt_rust_settings::OperatingSystemRandom;
use wsjt_rust_shacktime::{CurrentTimeMs, ShackTime};

use crate::callsign_logs::callsign_of;
use crate::limits::log_file::{FILE_NAME, FILE_NAME_WITHOUT_CALLSIGN};
use crate::seams::{
    signed_path, FileNotWritten, LinkOpening, MulticastInterface, MulticastOptions, PassedTimeMs,
    PassedTimeSeam, RandomSeam, ShackLogFile, ShackTimeSeam, StoreError, StoreSeam, TqslCommand,
    TqslProcess, TqslProgram, TqslSeam, UdpLink, UdpOpening, UdpSeam, UploadFileSeam,
};

/// StoreSeam on a folder of the PC.
pub struct LogFolder {
    folder: PathBuf,
}

impl LogFolder {
    /// The folder `folder`: the path of SettingsPort::runDirectory, or the dataDirectory where it
    /// has none, as the entry point takes it at the shack's start.
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// The first path without a file for what is kept beside `file` under `word`.
    fn free_path(&self, file: &ShackLogFile, word: &str) -> io::Result<PathBuf> {
        let mut number = 1u64;
        loop {
            let path = self
                .folder
                .join(format!("{}.{word}-{number}{ENDING}", stem_of(file)));
            if !path.try_exists()? {
                return Ok(path);
            }
            number += 1;
        }
    }

    /// Writes a copy of `file` under the first free name of `word` and gives its path; absent
    /// without such a file. It gets that name only once it is whole.
    fn keep_copy(&self, file: &ShackLogFile, word: &str) -> io::Result<Option<PathBuf>> {
        let content = match fs::read(self.path(file)) {
            Err(error) if does_not_exist(&error) => return Ok(None),
            content => content?,
        };
        let copy = self.free_path(file, word)?;
        put(&copy, &content)?;
        Ok(Some(copy))
    }

    /// `replace` with a copy of what `file` held under the first free name of `word`.
    fn replace_keeping(
        &mut self,
        file: &ShackLogFile,
        content: &[u8],
        word: &str,
    ) -> Result<(), StoreError> {
        // A log file held against its change costs no copy.
        self.check_free(file)?;
        let copy = self.keep_copy(file, word).map_err(store_error)?;
        let replaced = self.replace(file, content);
        if let (Err(_), Some(copy)) = (&replaced, copy) {
            let _ = fs::remove_file(copy);
        }
        replaced
    }

    /// An error where `file` stands there and cannot be replaced now. Its rename alone
    /// does not tell: Windows answers it "access denied" for a file another program has open,
    /// and replaces a file of which another has locked the content.
    fn check_free(&self, file: &ShackLogFile) -> Result<(), StoreError> {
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
            .open(self.path(file))
            .and_then(|mut file| io::copy(&mut file, &mut io::sink()))
        {
            Err(error) if !does_not_exist(&error) => Err(store_error(error)),
            _ => Ok(()),
        }
    }
}

/// Puts a file of `content` at `path`, in one step: it is written beside it and then renamed. A
/// run that ends within a write, as at a power cut, leaves the file as it was and never half
/// written.
fn put(path: &Path, content: &[u8]) -> io::Result<()> {
    // Beside the file until it takes its place.
    let mut new = path.to_owned().into_os_string();
    new.push(".new");
    let written = File::create(&new)
        .and_then(|mut file| file.write_all(content).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&new, path));
    if written.is_err() {
        let _ = fs::remove_file(&new);
    }
    written
}

/// The ending of every file of the shack log.
const ENDING: &str = ".adi";
/// The word in the name of a file kept aside.
const ASIDE: &str = "aside";
/// The word in the name of a copy, before the number of its form.
const FORM: &str = "form";
/// What stands for the callsign in the name of a callsign log's file.
const CALLSIGN: &str = "<callsign>";

/// The name of a file of the shack log without its ending.
fn stem_of(file: &ShackLogFile) -> String {
    let name = match file {
        ShackLogFile::OfCallsign(callsign) => {
            FILE_NAME.replace(CALLSIGN, &callsign.replace('/', "_"))
        }
        ShackLogFile::WithoutCallsign => FILE_NAME_WITHOUT_CALLSIGN.to_owned(),
    };
    name.strip_suffix(ENDING).unwrap_or(&name).to_owned()
}

/// The file of the shack log whose name without its ending is `stem`, in either case.
fn file_of(stem: &str) -> Option<ShackLogFile> {
    let stem = stem.to_ascii_lowercase();
    if stem == stem_of(&ShackLogFile::WithoutCallsign) {
        return Some(ShackLogFile::WithoutCallsign);
    }
    let (before, _) = FILE_NAME.split_once(CALLSIGN)?;
    let written = stem.strip_prefix(before)?;
    let callsign = callsign_of(&written.replace('_', "/"))?;
    Some(ShackLogFile::OfCallsign(callsign))
}

/// Whether a file of this name is one the shack log keeps, one it has kept aside or a copy of one of
/// an earlier form: with one in the dataDirectory no file of an earlier version is taken over
/// ('CL-005-20').
pub fn is_log_file(file_name: &str) -> bool {
    let name = file_name.to_ascii_lowercase();
    let Some(name) = name.strip_suffix(ENDING) else {
        return false;
    };
    let (stem, kept_beside) = match name.split_once('.') {
        Some((stem, word)) => (stem, Some(word)),
        None => (name, None),
    };
    let Some(file) = file_of(stem) else {
        return false;
    };
    let Some(word) = kept_beside else {
        return true;
    };
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    match word.split('-').collect::<Vec<_>>()[..] {
        [ASIDE, n] => file == ShackLogFile::WithoutCallsign && is_number(n),
        [FORM, form, n] => is_number(form) && is_number(n),
        _ => false,
    }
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

/// Unlike WorkedBefore::add of WSJT-X (logbook/WorkedBefore.cpp) it creates no directory, and it
/// does not write into a log file that has appeared since the start: that file can hold QSOs the
/// shack log has not read.
impl StoreSeam for LogFolder {
    fn path(&self, file: &ShackLogFile) -> PathBuf {
        self.folder.join(stem_of(file) + ENDING)
    }

    fn callsigns(&mut self) -> Result<Vec<String>, StoreError> {
        let entries = match fs::read_dir(&self.folder) {
            Err(error) if does_not_exist(&error) => return Ok(Vec::new()),
            entries => entries.map_err(store_error)?,
        };
        let mut callsigns = Vec::new();
        for entry in entries {
            let name = entry.map_err(store_error)?.file_name();
            let name = name.to_string_lossy().to_ascii_lowercase();
            if let Some(ShackLogFile::OfCallsign(callsign)) =
                name.strip_suffix(ENDING).and_then(file_of)
            {
                callsigns.push(callsign);
            }
        }
        Ok(callsigns)
    }

    fn read(&mut self, file: &ShackLogFile) -> Result<Option<Vec<u8>>, StoreError> {
        match fs::read(self.path(file)) {
            Ok(content) => Ok(Some(content)),
            Err(error) if does_not_exist(&error) => Ok(None),
            Err(error) => Err(store_error(error)),
        }
    }

    fn create(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError> {
        let path = self.path(file);
        if path.try_exists().map_err(StoreError::Failed)? {
            return Err(StoreError::Failed(io::ErrorKind::AlreadyExists.into()));
        }
        put(&path, content).map_err(store_error)
    }

    fn replace(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError> {
        self.check_free(file)?;
        // A file locked since the check is told by a second one.
        put(&self.path(file), content)
            .map_err(|error| self.check_free(file).err().unwrap_or(store_error(error)))
    }

    fn replace_with_copy(
        &mut self,
        file: &ShackLogFile,
        content: &[u8],
        form: i64,
    ) -> Result<(), StoreError> {
        self.replace_keeping(file, content, &format!("{FORM}-{form}"))
    }

    fn keep_aside(&mut self, waiting: Option<&[u8]>) -> Result<(), StoreError> {
        let file = ShackLogFile::WithoutCallsign;
        if let Some(waiting) = waiting {
            // The whole file has its copy before the other takes its place.
            return self.replace_keeping(&file, waiting, ASIDE);
        }
        self.check_free(&file)?;
        let aside = self.free_path(&file, ASIDE).map_err(store_error)?;
        fs::rename(self.path(&file), aside).map_err(store_error)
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
    /// on a thread of its own, and the link opens to the first address it gives, as WSJT-X does.
    /// The opening runs as long as the resolver takes: nothing waits for it, so that a time limit
    /// would only give up a name that still resolves.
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

/// TQSL's process of one run.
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

/// The number in the name of the next file of any UploadFolder. The process shares it, so that no
/// name comes twice and none removes the file of another.
static NEXT_UPLOAD_NUMBER: AtomicU64 = AtomicU64::new(1);

/// UploadFileSeam on a folder of the PC.
pub struct UploadFolder {
    folder: PathBuf,
}

impl UploadFolder {
    /// The folder `folder`, which the entry point names, in which each ADIF file and each signed
    /// file stands.
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }
}

impl UploadFileSeam for UploadFolder {
    fn write(&mut self, text: &str) -> Result<PathBuf, FileNotWritten> {
        let (path, mut file) = loop {
            let path = self.folder.join(format!(
                "wsjt-rust-lotw-upload-{}-{}.adi",
                std::process::id(),
                NEXT_UPLOAD_NUMBER.fetch_add(1, Ordering::Relaxed)
            ));
            // TQSL writes over the start of a signed file that stands there and leaves its rest.
            if matches!(signed_path(&path).try_exists(), Ok(true)) {
                continue;
            }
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

    fn read_signed(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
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
