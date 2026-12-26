//! Tests of the inside of the taking over: where it can end in the middle, and what it finds then.

use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

const LOG: &str = "wsjt-rust-shacklog.adi";
const LIST: &str = "wanted_list.json";

/// The two directories in a folder of the test alone, removed at its end.
struct Folder(PathBuf);

impl Folder {
    /// The program's directory holds the wanted list, the shack log and the link byte log.
    fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let folder = Self(std::env::temp_dir().join(format!(
            "wsjt-rust-data-directory-{}-{}",
            std::process::id(),
            NUMBER.fetch_add(1, Ordering::Relaxed)
        )));
        fs::create_dir_all(folder.program()).unwrap();
        for name in [LIST, LOG, link_traffic_log::FILE_NAME] {
            fs::write(folder.program().join(name), name).unwrap();
        }
        folder
    }

    fn data(&self) -> PathBuf {
        self.0.join("data")
    }

    fn program(&self) -> PathBuf {
        self.0.join("program")
    }

    fn staging(&self) -> PathBuf {
        self.data().join(STAGING)
    }

    fn make_ready(&self) -> Result<(), PathBuf> {
        self.make_ready_with(&mut OperatingSystemFileMove)
    }

    fn make_ready_with(&self, file_move: &mut dyn FileMoveSeam) -> Result<(), PathBuf> {
        make_ready(&self.data(), &self.program(), file_move).map_err(|failure| failure.path)
    }

    /// The files are taken over, and nothing of the taking over is left.
    fn assert_taken_over(&self) {
        assert_eq!(listed(&self.data()), [LOGS, LIST, LOG]);
        for name in [LIST, LOG] {
            assert_eq!(fs::read_to_string(self.data().join(name)).unwrap(), name);
        }
        assert_eq!(listed(&logs(&self.data())), [link_traffic_log::FILE_NAME]);
        assert_eq!(listed(&self.program()).len(), 3);
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn listed(directory: &Path) -> Vec<String> {
    let mut names = names_in(directory).unwrap();
    names.sort();
    names
}

/// Moves the files until the given number of them, then fails.
struct Moves(usize);

impl FileMoveSeam for Moves {
    fn move_file(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        if self.0 == 0 {
            return Err(ErrorKind::PermissionDenied.into());
        }
        self.0 -= 1;
        OperatingSystemFileMove.move_file(from, to)
    }
}

/// Moves every file but one of the link byte log.
struct NoLinkLog;

impl FileMoveSeam for NoLinkLog {
    fn move_file(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        if from.ends_with(link_traffic_log::FILE_NAME) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        OperatingSystemFileMove.move_file(from, to)
    }
}

#[test]
fn the_files_are_taken_over_once_and_nothing_of_it_is_left() {
    let folder = Folder::new();
    folder.make_ready().unwrap();
    folder.assert_taken_over();
    fs::write(folder.program().join(LIST), "later").unwrap();
    folder.make_ready().unwrap();
    assert_eq!(
        fs::read_to_string(folder.data().join(LIST)).unwrap(),
        LIST,
        "nothing is taken over a second time"
    );
}

#[test]
fn every_file_of_the_shack_log_is_taken_over_and_one_of_them_there_leaves_all() {
    let logs = [
        "wsjt-rust-shacklog-EA8_W1AW.adi",
        "wsjt-rust-shacklog-W1AW.form-2-1.adi",
        "wsjt-rust-shacklog.aside-1.adi",
        "wsjt-rust-shacklog.form-1-1.adi",
    ];
    let folder = Folder::new();
    for name in logs {
        fs::write(folder.program().join(name), name).unwrap();
    }
    folder.make_ready().unwrap();
    for name in logs {
        assert_eq!(fs::read_to_string(folder.data().join(name)).unwrap(), name);
    }

    for name in logs {
        let folder = Folder::new();
        fs::create_dir_all(folder.data()).unwrap();
        fs::write(folder.data().join(name), "its own").unwrap();
        folder.make_ready().unwrap();
        assert!(!folder.data().join(LIST).exists(), "{name}");
    }
}

#[test]
fn a_move_that_fails_with_the_moves_back_is_undone_by_the_next_start() {
    // The moves back fail too: the seam moves nothing more.
    for moves in 0..2 {
        let folder = Folder::new();
        let failed = folder.make_ready_with(&mut Moves(moves)).unwrap_err();
        assert_eq!(failed, folder.data().join([LIST, LOG][moves]));
        assert!(folder.staging().join(RECORD).exists() || moves == 0);
        folder.make_ready().unwrap();
        folder.assert_taken_over();
    }
}

#[test]
fn a_link_byte_log_that_is_there_or_cannot_be_put_is_left_out() {
    let there = Folder::new();
    fs::create_dir_all(logs(&there.data())).unwrap();
    let own = logs(&there.data()).join(link_traffic_log::FILE_NAME);
    fs::write(&own, "its own").unwrap();
    there.make_ready().unwrap();
    assert_eq!(fs::read_to_string(own).unwrap(), "its own");

    let not_put = Folder::new();
    not_put.make_ready_with(&mut NoLinkLog).unwrap();
    assert_eq!(listed(&not_put.data()), [LOGS, LIST, LOG]);
    assert!(listed(&logs(&not_put.data())).is_empty());
}

/// The files a run put before it ended, and the record it left.
fn unfinished(folder: &Folder, staged: &[&str], put: &[&str], record: &str) {
    fs::create_dir_all(folder.staging()).unwrap();
    for name in staged {
        fs::write(folder.staging().join(name), "staged").unwrap();
    }
    for name in put {
        fs::write(folder.data().join(name), "put").unwrap();
    }
    fs::write(folder.staging().join(RECORD), record).unwrap();
}

#[test]
fn a_file_the_taking_over_did_not_put_there_stays_and_counts_as_one_of_the_data_directory() {
    let folder = Folder::new();
    let record = format!("{LIST}\n{LOG}");
    unfinished(&folder, &[LOG], &[LIST, LOG], &record);
    folder.make_ready().unwrap();
    assert_eq!(listed(&folder.data()), [LOGS, LOG]);
    assert_eq!(
        fs::read_to_string(folder.data().join(LOG)).unwrap(),
        "put",
        "the log still waited in the folder, so another one stands in its place"
    );
}

#[test]
fn files_written_before_the_record_are_cleared_and_others_in_the_folder_stay() {
    let folder = Folder::new();
    fs::create_dir_all(folder.staging()).unwrap();
    for name in [LIST, WAITING_RECORD, ENDED_RECORD, "notes.txt"] {
        fs::write(folder.staging().join(name), "x").unwrap();
    }
    folder.make_ready().unwrap();
    assert_eq!(listed(&folder.staging()), ["notes.txt"]);
    assert_eq!(fs::read_to_string(folder.data().join(LIST)).unwrap(), LIST);
}

#[test]
fn what_a_finished_taking_over_left_keeps_no_start_from_working() {
    let folder = Folder::new();
    folder.make_ready().unwrap();
    // A directory of that name cannot be removed as a file, like one another program holds.
    let left = folder.staging().join(LIST);
    fs::create_dir_all(&left).unwrap();
    fs::write(folder.staging().join(ENDED_RECORD), LIST).unwrap();
    for _ in 0..2 {
        folder.make_ready().unwrap();
        assert_eq!(listed(&folder.staging()), [ENDED_RECORD, LIST]);
    }
    fs::remove_dir(&left).unwrap();
    folder.make_ready().unwrap();
    folder.assert_taken_over();
}

#[test]
fn a_record_that_names_another_file_tells_nothing_and_no_file_is_touched() {
    let folder = Folder::new();
    unfinished(
        &folder,
        &[],
        &[LIST],
        &format!("{LIST}\n..\\program\\{LOG}"),
    );
    let record = folder.staging().join(RECORD);
    assert_eq!(folder.make_ready(), Err(record));
    assert_eq!(fs::read_to_string(folder.data().join(LIST)).unwrap(), "put");
    assert!(folder.program().join(LOG).exists());
}

#[test]
fn a_file_in_the_place_of_a_directory_is_named() {
    let folder = Folder::new();
    fs::write(folder.data(), "").unwrap();
    assert_eq!(folder.make_ready(), Err(folder.data()));

    let folder = Folder::new();
    fs::create_dir(folder.data()).unwrap();
    fs::write(logs(&folder.data()), "").unwrap();
    folder.make_ready().unwrap();
    assert_eq!(listed(&folder.data()), [LOGS, LIST, LOG]);
}

#[test]
fn a_program_directory_that_is_the_data_directory_gives_nothing() {
    let folder = Folder::new();
    // The link byte log alone does not count as a file of the dataDirectory.
    for name in [LIST, LOG] {
        fs::remove_file(folder.program().join(name)).unwrap();
    }
    let same = folder.program().join(".");
    make_ready(&folder.program(), &same, &mut OperatingSystemFileMove).unwrap();
    assert_eq!(
        listed(&folder.program()),
        [LOGS, link_traffic_log::FILE_NAME]
    );
}
