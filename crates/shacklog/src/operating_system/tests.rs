use super::*;

/// A new empty folder under the PC's temporary folder, removed when it is dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("wsjt-rust-shacklog-{name}-{}", std::process::id()));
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
fn a_log_file_that_cannot_be_replaced_is_an_error() {
    let folder = Folder::new("unwritable");
    let mut store = LogFolder::new(folder.0.clone());
    fs::create_dir(store.log_file()).unwrap();
    assert!(matches!(store.replace(b"one"), Err(StoreError::Failed(_))));
    assert_eq!(folder.files(), 1);
}

#[cfg(windows)]
#[test]
fn a_new_file_another_program_holds_is_locked() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::new("held");
    let mut store = LogFolder::new(folder.0.clone());
    let hold = || {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(folder.0.join(LogFolder::NEW_FILE))
            .unwrap()
    };
    let held = hold();
    assert!(matches!(store.create(b"one"), Err(StoreError::Locked)));
    assert!(!store.log_file().exists());
    drop(held);
    store.create(b"one").unwrap();
    let held = hold();
    assert!(matches!(store.replace(b"two"), Err(StoreError::Locked)));
    assert_eq!(store.read().unwrap().as_deref(), Some(&b"one"[..]));
    drop(held);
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
}

#[cfg(windows)]
#[test]
fn only_a_sharing_and_a_lock_violation_count_as_locked() {
    // Access denied, sharing violation, lock violation, disk full.
    for (code, expected) in [(5, false), (32, true), (33, true), (112, false)] {
        let error = store_error(io::Error::from_raw_os_error(code));
        assert_eq!(matches!(error, StoreError::Locked), expected, "{code}");
    }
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
    assert!(end_of(udp.open(&opening_to("wsjt-rust-no-such-host.invalid"))).is_err());
}
