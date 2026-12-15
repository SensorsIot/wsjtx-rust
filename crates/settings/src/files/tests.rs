use super::*;
use crate::audio::{AudioDirection, NamedAudioEndpoint};
use crate::values::WantedEntry;

/// A folder of the test's own, removed with it.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("wstx-settings-files-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        Folder(path)
    }

    fn files(&self) -> Files {
        Files {
            program: self.0.join("program"),
        }
    }

    fn path(&self, name: &str) -> String {
        path_text(&self.0.join(name)).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wanted_list(pattern: &str) -> KeptPart {
    KeptPart::WantedList {
        entries: vec![WantedEntry {
            pattern: pattern.into(),
            added_utc_ms: 1,
        }],
        wanted_list_revision: 1,
    }
}

fn names(id: &str) -> KeptPart {
    KeptPart::AudioLastNames(vec![NamedAudioEndpoint {
        direction: AudioDirection::Input,
        id: id.into(),
        name: "Line".into(),
    }])
}

fn country(text: &str) -> KeptPart {
    KeptPart::CountryFile(text.into())
}

fn keep_parts(directory: Option<&str>, parts: Vec<KeptPart>) -> KeepStep {
    KeepStep::Parts {
        directory: directory.map(str::to_owned),
        set_aside: Vec::new(),
        removed: Vec::new(),
        parts,
    }
}

fn read_back(part: KeptPart) -> KeptRead {
    KeptRead::Read(part)
}

/// What the small file says where it names this directory.
fn names_directory(directory: &str, readable: bool) -> NamedDirectory {
    NamedDirectory::Named {
        directory: directory.to_owned(),
        readable,
    }
}

/// The names in a directory, sorted.
fn listed(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_part_is_kept_replaced_and_taken_away_and_leaves_no_other_file() {
    let folder = Folder::new("replace");
    let files = folder.files();
    assert!(!files.holds_settings(None));
    files
        .keep(keep_parts(None, vec![wanted_list("A1A"), country("x\r\n")]))
        .unwrap();
    files
        .keep(keep_parts(None, vec![wanted_list("B1B")]))
        .unwrap();
    assert!(files.holds_settings(None));
    let read = |kind| folder.files().read(None, kind);
    assert_eq!(
        read(KeptPartKind::WantedList),
        read_back(wanted_list("B1B"))
    );
    assert_eq!(read(KeptPartKind::CountryFile), read_back(country("x\r\n")));
    assert_eq!(read(KeptPartKind::ContestFile), KeptRead::Absent);
    assert_eq!(
        listed(&files.program),
        ["country_file.txt", "wanted_list.json"]
    );
    files
        .keep(KeepStep::Parts {
            directory: None,
            set_aside: Vec::new(),
            removed: vec![KeptPartKind::CountryFile, KeptPartKind::ContestFile],
            parts: Vec::new(),
        })
        .unwrap();
    assert_eq!(listed(&files.program), ["wanted_list.json"]);
}

#[test]
fn a_part_kept_aside_keeps_its_bytes_under_a_name_of_its_own_each_time() {
    let folder = Folder::new("aside");
    let files = folder.files();
    fs::create_dir(&files.program).unwrap();
    let file = files.program.join("wanted_list.json");
    for broken in ["{", "[]"] {
        fs::write(&file, broken).unwrap();
        assert!(files.holds_settings(None));
        assert_eq!(
            files.read(None, KeptPartKind::WantedList),
            KeptRead::Unreadable
        );
        files
            .keep(KeepStep::Parts {
                directory: None,
                set_aside: vec![KeptPartKind::WantedList],
                removed: Vec::new(),
                parts: vec![wanted_list("A1A")],
            })
            .unwrap();
        assert_eq!(
            files.read(None, KeptPartKind::WantedList),
            read_back(wanted_list("A1A"))
        );
    }
    let aside = |n: u32| {
        fs::read_to_string(files.program.join(format!("wanted_list.aside-{n}.json"))).unwrap()
    };
    assert_eq!((aside(1).as_str(), aside(2).as_str()), ("{", "[]"));
    assert_eq!(listed(&files.program).len(), 3);
}

#[test]
fn the_names_of_the_audio_endpoints_alone_are_no_settings() {
    let folder = Folder::new("names");
    let files = folder.files();
    files.keep(keep_parts(None, vec![names("a")])).unwrap();
    assert!(!files.holds_settings(None));
}

/// A change of settingsDirectory from the program's directory to `new`.
fn move_to(new: &str) -> KeepStep {
    KeepStep::SettingsDirectory {
        directory: Some(new.to_owned()),
        parts: vec![wanted_list("B1B"), names("b")],
        current_directory: None,
        set_aside: Vec::new(),
        current_parts: vec![wanted_list("B1B")],
    }
}

#[test]
fn a_new_directory_is_made_and_named_and_the_program_s_again_without_the_small_file() {
    let folder = Folder::new("move");
    let files = folder.files();
    let new = folder.path("a/b");
    files.keep(move_to(&new)).unwrap();
    assert_eq!(files.named_directory(), names_directory(&new, true));
    assert_eq!(
        files.read(Some(&new), KeptPartKind::AudioLastNames),
        read_back(names("b"))
    );
    assert_eq!(
        files.read(None, KeptPartKind::WantedList),
        read_back(wanted_list("B1B"))
    );
    files
        .keep(KeepStep::SettingsDirectory {
            directory: None,
            parts: Vec::new(),
            current_directory: Some(new),
            set_aside: Vec::new(),
            current_parts: Vec::new(),
        })
        .unwrap();
    assert_eq!(files.named_directory(), NamedDirectory::NoneNamed);
    assert_eq!(listed(&files.program), ["wanted_list.json"]);
}

#[test]
fn the_program_s_directory_written_another_way_is_one_directory() {
    let folder = Folder::new("same");
    let files = folder.files();
    let same = folder.path("program/../program");
    files.keep(move_to(&same)).unwrap();
    assert_eq!(
        files.read(Some(&same), KeptPartKind::WantedList),
        read_back(wanted_list("B1B"))
    );
    assert_eq!(
        listed(&files.program),
        [
            "audio_last_names.json",
            "settings_directory.json",
            "wanted_list.json"
        ]
    );
}

#[test]
fn a_small_file_that_names_no_absolute_path_cannot_be_used() {
    let folder = Folder::new("small");
    let files = folder.files();
    fs::create_dir(&files.program).unwrap();
    for text in [
        "",
        "C:/x",
        "{}",
        r#"{"settings_directory":""}"#,
        r#"{"settings_directory":"x"}"#,
        r#"{"settings_directory":1}"#,
    ] {
        fs::write(files.program.join(DIRECTORY_FILE), text).unwrap();
        assert_eq!(files.named_directory(), NamedDirectory::Unusable, "{text}");
    }
}

#[test]
fn a_small_file_that_cannot_be_read_cannot_be_used() {
    let folder = Folder::new("unread");
    let files = folder.files();
    fs::create_dir_all(files.program.join(DIRECTORY_FILE)).unwrap();
    assert_eq!(files.named_directory(), NamedDirectory::Unusable);
}

#[test]
fn a_named_directory_that_is_missing_or_a_file_is_not_readable() {
    let folder = Folder::new("missing");
    let files = folder.files();
    fs::create_dir(&files.program).unwrap();
    fs::write(folder.0.join("file"), "").unwrap();
    for (name, readable) in [("gone", false), ("file", false), ("program", true)] {
        let directory = folder.path(name);
        let text = kept_form::directory_text(&directory);
        fs::write(files.program.join(DIRECTORY_FILE), text).unwrap();
        assert_eq!(
            files.named_directory(),
            names_directory(&directory, readable)
        );
    }
}

#[test]
fn a_step_that_fails_leaves_every_file_and_no_new_directory() {
    let folder = Folder::new("fails");
    let files = folder.files();
    files
        .keep(keep_parts(None, vec![wanted_list("A1A")]))
        .unwrap();
    // A file stands where the new directory would be.
    fs::write(folder.0.join("a"), "").unwrap();
    assert!(files.keep(move_to(&folder.path("a/b"))).is_err());
    assert_eq!(
        files.read(None, KeptPartKind::WantedList),
        read_back(wanted_list("A1A"))
    );
    assert_eq!(files.named_directory(), NamedDirectory::NoneNamed);
    assert_eq!(listed(&files.program), ["wanted_list.json"]);
}

/// A file another program holds lets nobody rename it: the last change of the step fails after
/// the others were made.
#[cfg(windows)]
#[test]
fn a_step_that_fails_at_its_last_file_is_put_back_whole() {
    use std::os::windows::fs::OpenOptionsExt;

    let folder = Folder::new("held");
    let files = folder.files();
    let (old, new) = (folder.path("old"), folder.path("new/deep"));
    files
        .keep(keep_parts(None, vec![wanted_list("A1A")]))
        .unwrap();
    files
        .keep(KeepStep::SettingsDirectory {
            directory: Some(old.clone()),
            parts: Vec::new(),
            current_directory: None,
            set_aside: Vec::new(),
            current_parts: Vec::new(),
        })
        .unwrap();
    let held = OpenOptions::new()
        .read(true)
        .share_mode(1) // FILE_SHARE_READ
        .open(files.program.join(DIRECTORY_FILE))
        .unwrap();
    assert!(files.keep(move_to(&new)).is_err());
    assert_eq!(files.named_directory(), names_directory(&old, true));
    assert_eq!(
        files.read(None, KeptPartKind::WantedList),
        read_back(wanted_list("A1A"))
    );
    assert!(!folder.0.join("new").exists());
    assert_eq!(listed(&files.program), [DIRECTORY_FILE, "wanted_list.json"]);
    drop(held);
    files.keep(move_to(&new)).unwrap();
    assert_eq!(files.named_directory(), names_directory(&new, true));
}

/// While another program holds the open journal, the files the step has changed are not known: no
/// part counts as never kept, and nothing is kept.
#[cfg(windows)]
#[test]
fn with_a_journal_that_cannot_be_read_no_part_is_absent_and_nothing_is_kept() {
    use std::os::windows::fs::OpenOptionsExt;

    let folder = Folder::new("journal");
    let files = folder.files();
    let named = folder.path("named");
    files.keep(move_to(&named)).unwrap();
    let list = files.place(Some(&named)).join("wanted_list.json");
    let before = list.with_file_name("wanted_list.before-1.json");
    let changes = vec![Change {
        file: path_text(&list).unwrap(),
        before: Some(path_text(&before).unwrap()),
        aside: false,
        after: None,
    }];
    let journal = Json::Object(vec![("changes".into(), changes.to_json())]);
    let open = files.program.join(OPEN_JOURNAL);
    write_durably(&open, &journal.text()).unwrap();
    fs::rename(&list, &before).unwrap();
    let held = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&open)
        .unwrap();
    assert_eq!(files.named_directory(), names_directory(&named, true));
    assert!(files.holds_settings(Some(&named)));
    let read = || files.read(Some(&named), KeptPartKind::WantedList);
    assert_eq!(read(), KeptRead::Unreadable);
    let step = || keep_parts(Some(&named), vec![names("c")]);
    assert!(files.keep(step()).is_err());
    drop(held);
    assert_eq!(read(), read_back(wanted_list("B1B")));
    files.keep(step()).unwrap();
    assert_eq!(read(), read_back(wanted_list("B1B")));
    assert!(list.exists() && !before.exists() && !open.exists());
}

/// A run that ends after any number of the step's renamings: the next start finds everything
/// as it was, and its first keeping puts the files back.
#[test]
fn a_step_cut_off_anywhere_reads_as_before_it_and_is_put_back_by_the_next() {
    for renamings in 0..=5 {
        let folder = Folder::new(&format!("cut-{renamings}"));
        let files = folder.files();
        files
            .keep(KeepStep::Parts {
                directory: None,
                set_aside: Vec::new(),
                removed: Vec::new(),
                parts: vec![wanted_list("A1A"), country("old")],
            })
            .unwrap();
        // The step replaces the wanted list, adds the names and keeps the country file aside.
        let at = |name: &str| path_text(&files.place(None).join(name)).unwrap();
        let change = |file: &str, before: Option<&str>, aside, after: Option<&str>| Change {
            file: at(file),
            before: before.map(at),
            aside,
            after: after.map(at),
        };
        let changes = vec![
            change(
                "wanted_list.json",
                Some("wanted_list.before-1.json"),
                false,
                Some("wanted_list.after-1.json"),
            ),
            change(
                "audio_last_names.json",
                None,
                false,
                Some("audio_last_names.after-1.json"),
            ),
            change(
                "country_file.txt",
                Some("country_file.aside-1.txt"),
                true,
                Some("country_file.after-1.txt"),
            ),
        ];
        let parts = [wanted_list("B1B"), names("b"), country("new")];
        for (change, part) in changes.iter().zip(&parts) {
            write_durably(
                Path::new(change.after.as_ref().unwrap()),
                &kept_form::text_of(part),
            )
            .unwrap();
        }
        let journal = Json::Object(vec![("changes".into(), changes.to_json())]);
        write_durably(&files.program.join(OPEN_JOURNAL), &journal.text()).unwrap();
        let steps = changes.iter().flat_map(|change| {
            let away = change.before.as_ref().map(|before| (&change.file, before));
            let into = change.after.as_ref().map(|after| (after, &change.file));
            away.into_iter().chain(into)
        });
        for (from, to) in steps.take(renamings) {
            fs::rename(from, to).unwrap();
        }

        let next = folder.files();
        let check = || {
            let read = |kind| next.read(None, kind);
            assert_eq!(
                read(KeptPartKind::WantedList),
                read_back(wanted_list("A1A")),
                "{renamings}"
            );
            assert_eq!(read(KeptPartKind::CountryFile), read_back(country("old")));
            assert_eq!(read(KeptPartKind::AudioLastNames), KeptRead::Absent);
            assert!(next.holds_settings(None));
        };
        check();
        next.keep(keep_parts(Some(&folder.path("other")), Vec::new()))
            .unwrap();
        check();
        assert_eq!(
            listed(&files.program),
            ["country_file.txt", "wanted_list.json"],
            "{renamings}"
        );
    }
}

#[test]
fn the_keepings_run_in_their_order_and_each_end_is_reported() {
    let folder = Folder::new("thread");
    let (ends, ended) = mpsc::channel();
    let mut storage = FileStorage::new(folder.0.join("program"), ends);
    let blocked = folder.path("file");
    fs::write(&blocked, "").unwrap();
    storage.keep(KeepingId(1), keep_parts(None, vec![wanted_list("A1A")]));
    storage.keep(KeepingId(2), keep_parts(Some(&blocked), vec![names("x")]));
    storage.keep(KeepingId(3), keep_parts(None, vec![wanted_list("B1B")]));
    let next = || ended.recv_timeout(std::time::Duration::from_secs(30));
    assert_eq!(next(), Ok((KeepingId(1), KeepOutcome::Kept)));
    assert_eq!(next(), Ok((KeepingId(2), KeepOutcome::Failed)));
    assert_eq!(next(), Ok((KeepingId(3), KeepOutcome::Kept)));
    assert_eq!(
        storage.read(None, KeptPartKind::WantedList),
        read_back(wanted_list("B1B"))
    );
}
