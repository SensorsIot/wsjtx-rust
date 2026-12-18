use super::*;

/// A new empty folder under the PC's temporary folder, removed when it is dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("wstx-shacklog-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("the temporary folder takes a folder");
        Self(path)
    }

    fn files(&self) -> usize {
        fs::read_dir(&self.0).unwrap().count()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_log_file_is_created_once_and_replaced_also_where_it_has_gone() {
    let folder = Folder::new("write");
    let mut store = LogFolder::new(folder.0.clone());
    assert_eq!(store.read().unwrap(), None);
    store.create(b"one").unwrap();
    assert!(matches!(store.create(b"two"), Err(StoreError::Failed(_))));
    assert_eq!(store.read().unwrap().as_deref(), Some(&b"one"[..]));
    store.replace(b"three").unwrap();
    assert_eq!(store.read().unwrap().as_deref(), Some(&b"three"[..]));
    fs::remove_file(store.log_file()).unwrap();
    store.replace(b"four").unwrap();
    assert_eq!(store.read().unwrap().as_deref(), Some(&b"four"[..]));
    assert_eq!(folder.files(), 1);
}

#[test]
fn a_folder_that_does_not_exist_has_no_log_file_and_takes_none() {
    let folder = Folder::new("gone");
    let mut store = LogFolder::new(folder.0.join("not-there"));
    assert_eq!(store.read().unwrap(), None);
    assert!(matches!(store.create(b"one"), Err(StoreError::Failed(_))));
    assert!(matches!(store.replace(b"one"), Err(StoreError::Failed(_))));
    assert_eq!(folder.files(), 0);
}

#[test]
fn a_log_file_that_cannot_be_read_or_replaced_is_an_error() {
    let folder = Folder::new("unreadable");
    let mut store = LogFolder::new(folder.0.clone());
    fs::create_dir(store.log_file()).unwrap();
    assert!(matches!(store.read(), Err(StoreError::Failed(_))));
    assert!(matches!(store.replace(b"one"), Err(StoreError::Failed(_))));
    assert_eq!(folder.files(), 1);
}

#[cfg(windows)]
#[test]
fn a_log_file_another_has_open_is_locked_until_it_is_closed() {
    use std::os::windows::fs::OpenOptionsExt;
    /// FILE_SHARE_READ and FILE_SHARE_WRITE of CreateFileW: it is read, and not replaced.
    const SHARE_READ_WRITE: u32 = 3;
    let folder = Folder::new("locked");
    let mut store = LogFolder::new(folder.0.clone());
    store.create(b"one").unwrap();
    for share_mode in [0, SHARE_READ_WRITE] {
        let other = OpenOptions::new()
            .read(true)
            .share_mode(share_mode)
            .open(store.log_file())
            .unwrap();
        if share_mode == 0 {
            assert!(matches!(store.read(), Err(StoreError::Locked)));
        } else {
            assert_eq!(store.read().unwrap().as_deref(), Some(&b"one"[..]));
        }
        assert!(matches!(store.replace(b"two"), Err(StoreError::Locked)));
        assert!(matches!(store.create(b"two"), Err(StoreError::Failed(_))));
        assert_eq!(folder.files(), 1);
        drop(other);
        assert_eq!(store.read().unwrap().as_deref(), Some(&b"one"[..]));
    }
    store.replace(b"two").unwrap();
}

#[cfg(windows)]
#[test]
fn only_the_systems_answer_that_it_does_not_exist_is_no_log_file() {
    // File, path not found; drive not ready, network path and share name not found.
    for (code, expected) in [(2, true), (3, true), (21, false), (53, false), (67, false)] {
        let error = io::Error::from_raw_os_error(code);
        assert_eq!(does_not_exist(&error), expected, "{code}");
    }
    let lock_violation = io::Error::from_raw_os_error(33);
    assert!(matches!(store_error(lock_violation), StoreError::Locked));
}
#[test]
fn an_ip_address_opens_its_link_in_the_call() {
    let mut udp = OperatingSystemUdp::new();
    for address in ["127.0.0.1", "::1"] {
        // Nothing is sent here.
        let mut opening = udp.open(&opening_to(address));
        assert!(matches!(opening.ended(), Some(Ok(_))), "{address}");
    }
}

/// The end of `opening`, asked every 10 ms for at most 30 s.
fn end_of(mut opening: Box<dyn UdpOpening>) -> io::Result<Box<dyn UdpLink>> {
    for _ in 0..3000 {
        if let Some(end) = opening.ended() {
            return end;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the opening did not end within 30 s");
}

fn opening_to(address: &str) -> LinkOpening {
    LinkOpening {
        address: address.into(),
        port: 9,
        multicast: MulticastOptions {
            ttl: 1,
            interface: None,
            loopback: true,
        },
    }
}

#[test]
fn a_host_name_opens_its_link_once_it_resolves() {
    let mut udp = OperatingSystemUdp::new();
    assert!(end_of(udp.open(&opening_to("localhost"))).is_ok());
}

#[test]
fn a_host_name_that_does_not_resolve_cannot_be_opened() {
    let mut udp = OperatingSystemUdp::new();
    assert!(end_of(udp.open(&opening_to("wstx-no-such-host.invalid"))).is_err());
}
