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
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn replace_puts_the_new_file_in_the_place_of_the_one_before() {
    let folder = Folder::new("replace");
    let mut store = LogFolder::new(folder.0.clone());
    store.write("log", b"before").unwrap();
    store.write("log.new", b"after").unwrap();
    store.replace("log.new", "log").unwrap();
    assert_eq!(store.read("log").unwrap().as_deref(), Some(&b"after"[..]));
    assert_eq!(store.read("log.new").unwrap(), None);
    // Also where the file `to` is not there yet.
    store.write("other.new", b"first").unwrap();
    store.replace("other.new", "other").unwrap();
    assert_eq!(store.read("other").unwrap().as_deref(), Some(&b"first"[..]));
}

#[test]
fn append_creates_and_extends_and_remove_takes_out() {
    let folder = Folder::new("append");
    let mut store = LogFolder::new(folder.0.clone());
    store.append("log", b"one").unwrap();
    store.append("log", b" two").unwrap();
    assert_eq!(store.read("log").unwrap().as_deref(), Some(&b"one two"[..]));
    store.remove("log").unwrap();
    assert_eq!(store.read("log").unwrap(), None);
    store.remove("log").unwrap();
}

#[test]
fn a_folder_that_is_not_there_refuses_every_call() {
    let folder = Folder::new("gone");
    let mut store = LogFolder::new(folder.0.join("not-there"));
    assert!(store.read("log").is_err());
    assert!(store.write("log", b"x").is_err());
    assert!(store.append("log", b"x").is_err());
    assert!(store.replace("log.new", "log").is_err());
    assert!(store.remove("log").is_err());
}

#[test]
fn replace_of_a_file_that_is_not_there_is_refused() {
    let folder = Folder::new("replace-none");
    let mut store = LogFolder::new(folder.0.clone());
    store.write("log", b"before").unwrap();
    assert!(store.replace("log.new", "log").is_err());
    assert_eq!(store.read("log").unwrap().as_deref(), Some(&b"before"[..]));
}
