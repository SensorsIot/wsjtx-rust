use super::*;
use crate::audio::{AudioDirection, NamedAudioEndpoint};
use crate::values::WantedEntry;

/// A folder of the test's own, removed with it.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "wsjt-rust-settings-files-{}-{test}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        Folder(path)
    }

    fn files(&self) -> Files {
        Files::of(self.0.join("data"))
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
        wanted_list: vec![WantedEntry {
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
    let mut files = folder.files();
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
        listed(&files.data),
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
    assert_eq!(listed(&files.data), ["wanted_list.json"]);
}

#[test]
fn a_part_kept_aside_keeps_its_bytes_under_a_name_of_its_own_each_time() {
    let folder = Folder::new("aside");
    let mut files = folder.files();
    fs::create_dir(&files.data).unwrap();
    let file = files.data.join("wanted_list.json");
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
        fs::read_to_string(files.data.join(format!("wanted_list.aside-{n}.json"))).unwrap()
    };
    assert_eq!((aside(1).as_str(), aside(2).as_str()), ("{", "[]"));
    assert_eq!(listed(&files.data).len(), 3);
}

#[test]
fn the_names_of_the_audio_endpoints_alone_are_no_settings() {
    let folder = Folder::new("names");
    let mut files = folder.files();
    files.keep(keep_parts(None, vec![names("a")])).unwrap();
    assert!(!files.holds_settings(None));
}

/// A change of settingsDirectory from the dataDirectory to `new`.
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
fn a_new_directory_is_made_and_named_and_the_data_directory_again_without_the_small_file() {
    let folder = Folder::new("move");
    let mut files = folder.files();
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
    assert_eq!(listed(&files.data), ["wanted_list.json"]);
}

#[test]
fn the_data_directory_written_another_way_is_one_directory() {
    let folder = Folder::new("same");
    let mut files = folder.files();
    let same = folder.path("data/../data");
    files.keep(move_to(&same)).unwrap();
    assert_eq!(
        files.read(Some(&same), KeptPartKind::WantedList),
        read_back(wanted_list("B1B"))
    );
    assert_eq!(
        listed(&files.data),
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
    let mut files = folder.files();
    fs::create_dir(&files.data).unwrap();
    for text in [
        "",
        "C:/x",
        "{}",
        r#"{"settings_directory":""}"#,
        r#"{"settings_directory":"x"}"#,
        r#"{"settings_directory":1}"#,
    ] {
        fs::write(files.data.join(DIRECTORY_FILE), text).unwrap();
        assert_eq!(files.named_directory(), NamedDirectory::Unusable, "{text}");
    }
}

#[test]
fn a_small_file_that_cannot_be_read_cannot_be_used() {
    let folder = Folder::new("unread");
    let mut files = folder.files();
    fs::create_dir_all(files.data.join(DIRECTORY_FILE)).unwrap();
    assert_eq!(files.named_directory(), NamedDirectory::Unusable);
}

#[test]
fn a_named_directory_that_is_missing_or_a_file_is_not_readable() {
    let folder = Folder::new("missing");
    let mut files = folder.files();
    fs::create_dir(&files.data).unwrap();
    fs::write(folder.0.join("file"), "").unwrap();
    for (name, readable) in [("gone", false), ("file", false), ("data", true)] {
        let directory = folder.path(name);
        let text = kept_form::directory_text(&directory);
        fs::write(files.data.join(DIRECTORY_FILE), text).unwrap();
        assert_eq!(
            files.named_directory(),
            names_directory(&directory, readable)
        );
    }
}

#[test]
fn a_step_that_fails_leaves_every_file_and_no_new_directory() {
    let folder = Folder::new("fails");
    let mut files = folder.files();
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
    assert_eq!(listed(&files.data), ["wanted_list.json"]);
}

/// A file another program holds lets nobody rename it: the last change of the step fails after
/// the others were made.
#[cfg(windows)]
#[test]
fn a_step_that_fails_at_its_last_file_is_put_back_whole() {
    use std::os::windows::fs::OpenOptionsExt;

    let folder = Folder::new("held");
    let mut files = folder.files();
    let (old, new) = (folder.path("old"), folder.path("new/deep"));
    files
        .keep(keep_parts(None, vec![wanted_list("A1A")]))
        .unwrap();
    files
        .keep(KeepStep::SettingsDirectory {
            directory: Some(old.clone()),
            parts: vec![wanted_list("A1A")],
            current_directory: None,
            set_aside: Vec::new(),
            current_parts: Vec::new(),
        })
        .unwrap();
    let held = OpenOptions::new()
        .read(true)
        .share_mode(1) // FILE_SHARE_READ
        .open(files.data.join(DIRECTORY_FILE))
        .unwrap();
    assert!(files.keep(move_to(&new)).is_err());
    assert_eq!(files.named_directory(), names_directory(&old, true));
    assert_eq!(
        files.read(None, KeptPartKind::WantedList),
        read_back(wanted_list("A1A"))
    );
    assert!(!folder.0.join("new").exists());
    assert_eq!(listed(&files.data), [DIRECTORY_FILE, "wanted_list.json"]);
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
    let mut files = folder.files();
    let named = folder.path("named");
    files.keep(move_to(&named)).unwrap();
    let list = files.place(Some(&named)).join("wanted_list.json");
    let before = list.with_file_name("wanted_list.before-1.json");
    let changes = vec![Change {
        file: path_text(&list).unwrap(),
        before: Some(path_text(&before).unwrap()),
        aside: false,
        after: None,
        written: None,
    }];
    let journal = Json::Object(vec![("changes".into(), changes.to_json())]);
    let open = files.data.join(OPEN_JOURNAL);
    write_durably(&open, &journal.text()).unwrap();
    fs::rename(&list, &before).unwrap();
    let held = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&open)
        .unwrap();
    assert_eq!(files.named_directory(), names_directory(&named, true));
    assert!(files.holds_settings(Some(&named)));
    let read = |files: &mut Files| files.read(Some(&named), KeptPartKind::WantedList);
    assert_eq!(read(&mut files), KeptRead::Unreadable);
    let step = || keep_parts(Some(&named), vec![names("c")]);
    assert!(files.keep(step()).is_err());
    drop(held);
    assert_eq!(read(&mut files), read_back(wanted_list("B1B")));
    files.keep(step()).unwrap();
    assert_eq!(read(&mut files), read_back(wanted_list("B1B")));
    assert!(list.exists() && !before.exists() && !open.exists());
}

/// A run that ends after any number of the step's renamings: the next start finds everything
/// as it was, and its first keeping puts the files back. What it takes out of its place is kept
/// aside, but the last names ('CL-005-02'); so it is with the journal of an earlier version, which
/// does not have the texts.
#[test]
fn a_step_cut_off_anywhere_reads_as_before_it_and_is_put_back_by_the_next() {
    for (renamings, has_texts) in (0..=5).flat_map(|n| [(n, true), (n, false)]) {
        let row = format!("{renamings}, the texts in the journal: {has_texts}");
        let folder = Folder::new(&format!("cut-{renamings}-{has_texts}"));
        let mut files = folder.files();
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
            written: None,
        };
        let mut changes = vec![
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
        for (change, part) in changes.iter_mut().zip(&parts) {
            let text = kept_form::text_of(part);
            write_durably(Path::new(change.after.as_ref().unwrap()), &text).unwrap();
            change.written = has_texts.then_some(text);
        }
        let journal = Json::Object(vec![("changes".into(), changes.to_json())]);
        write_durably(&files.data.join(OPEN_JOURNAL), &journal.text()).unwrap();
        let steps = changes.iter().flat_map(|change| {
            let away = change.before.as_ref().map(|before| (&change.file, before));
            let into = change.after.as_ref().map(|after| (after, &change.file));
            away.into_iter().chain(into)
        });
        for (from, to) in steps.take(renamings) {
            fs::rename(from, to).unwrap();
        }

        let mut next = folder.files();
        let check = |next: &mut Files| {
            let mut read = |kind| next.read(None, kind);
            assert_eq!(
                read(KeptPartKind::WantedList),
                read_back(wanted_list("A1A")),
                "{row}"
            );
            assert_eq!(read(KeptPartKind::CountryFile), read_back(country("old")));
            assert_eq!(read(KeptPartKind::AudioLastNames), KeptRead::Absent);
            assert!(next.holds_settings(None));
        };
        check(&mut next);
        next.keep(keep_parts(Some(&folder.path("other")), Vec::new()))
            .unwrap();
        check(&mut next);
        let (aside, in_place): (Vec<String>, Vec<String>) = listed(&files.data)
            .into_iter()
            .partition(|name| name.contains(".aside-"));
        assert_eq!(in_place, ["country_file.txt", "wanted_list.json"], "{row}");
        // The step's own texts that stood in their places: the wanted list's from its second
        // renaming on, the country file's after the last.
        let mut taken_out = Vec::new();
        if renamings == 5 {
            taken_out.push(kept_form::text_of(&parts[2]));
        }
        if renamings >= 2 {
            taken_out.push(kept_form::text_of(&parts[0]));
        }
        let aside: Vec<String> = aside.iter().map(|n| text_in(&files.data, n)).collect();
        assert_eq!(aside, taken_out, "{row}");
    }
}

/// A change of settingsDirectory in a run whose directory `missing` was missing at the start.
fn name_while_missing(directory: &str, missing: &str) -> KeepStep {
    KeepStep::SettingsDirectory {
        directory: Some(directory.to_owned()),
        parts: vec![wanted_list("C1C")],
        current_directory: Some(missing.to_owned()),
        set_aside: Vec::new(),
        current_parts: Vec::new(),
    }
}

#[test]
fn a_path_is_compared_by_its_written_text_alone() {
    let folder = Folder::new("text");
    let files = folder.files();
    let place = |text: &str| files.place(Some(text));
    for same in [
        r"d:\WSJT-RUST",
        "D:/wsjt-rust/",
        r"D:\x\..\wsjt-rust",
        r"D:\.\wsjt-rust\.",
        r"D:\..\wsjt-rust",
        r"D:\\wsjt-rust",
    ] {
        assert!(same_path(&place(same), &place(r"D:\wsjt-rust")), "{same}");
    }
    let network = place(r"\\pc\share\\wsjt-rust\");
    assert_eq!(network, Path::new(r"\\pc\share\wsjt-rust"));
    for other in [
        r"D:\wsjt-rust\new",
        r"D:\wst",
        r"E:\wsjt-rust",
        r"\\?\D:\wsjt-rust",
        r"D:\",
    ] {
        assert!(
            !same_path(&place(other), &place(r"D:\wsjt-rust")),
            "{other}"
        );
    }
}

#[test]
fn the_directory_left_alone_named_again_changes_the_small_file_alone() {
    let folder = Folder::new("alone");
    let mut files = folder.files();
    let gone = folder.path("gone");
    let again = folder.path("x/../GONE/");
    files.keep(name_while_missing(&again, &gone)).unwrap();
    assert_eq!(files.named_directory(), names_directory(&again, false));
    assert_eq!(listed(&files.data), [DIRECTORY_FILE]);
    assert_eq!(listed(&folder.0), ["data"]);
}

#[test]
fn a_new_directory_is_checked_again_when_its_keeping_runs() {
    let folder = Folder::new("check");
    let mut files = folder.files();
    let new = folder.path("new");
    let step = |parts| KeepStep::SettingsDirectory {
        directory: Some(new.clone()),
        parts,
        current_directory: None,
        set_aside: Vec::new(),
        current_parts: vec![wanted_list("B1B")],
    };
    assert!(files.keep(step(Vec::new())).is_err(), "it is not there");
    fs::create_dir(&new).unwrap();
    assert!(files.keep(step(Vec::new())).is_err(), "it holds none");
    // A part the step does not write.
    fs::write(folder.0.join("new/country_file.txt"), "x").unwrap();
    assert!(files.keep(step(vec![wanted_list("B1B")])).is_err());
    assert_eq!(listed(Path::new(&new)), ["country_file.txt"]);
    assert!(!files.data.exists());
    files.keep(step(Vec::new())).unwrap();
    assert_eq!(listed(Path::new(&new)), ["country_file.txt"]);
}

/// A step broke off in a directory that is missing at the next start: the runs meanwhile leave
/// its files alone and lose nothing of them, also once it is back.
#[test]
fn a_step_cut_off_in_a_missing_directory_is_put_back_once_that_is_used_again() {
    let folder = Folder::new("left");
    let mut files = folder.files();
    let (named, away) = (folder.path("named"), folder.path("away"));
    let (other, third) = (folder.path("other"), folder.path("third"));
    files.keep(move_to(&named)).unwrap();
    // The renamings of a step that replaces the wanted list and adds the country file.
    let at = |name: &str| path_text(&files.place(Some(&named)).join(name)).unwrap();
    let changes = [
        Change {
            file: at("wanted_list.json"),
            before: Some(at("wanted_list.before-1.json")),
            aside: false,
            after: Some(at("wanted_list.after-1.json")),
            written: Some("new".into()),
        },
        Change {
            file: at("country_file.txt"),
            before: None,
            aside: false,
            after: Some(at("country_file.after-1.txt")),
            written: Some("new".into()),
        },
    ];
    files.write_journal(OPEN_JOURNAL, &changes).unwrap();
    fs::rename(&changes[0].file, changes[0].before.as_ref().unwrap()).unwrap();
    fs::write(&changes[1].file, "new").unwrap();
    let cut_off = listed(Path::new(&named));
    fs::rename(&named, &away).unwrap();

    // The directory is gone, then back, while this run names others.
    files.keep(name_while_missing(&other, &named)).unwrap();
    fs::rename(&away, &named).unwrap();
    files.keep(name_while_missing(&third, &named)).unwrap();
    assert_eq!(listed(Path::new(&named)), cut_off);
    assert_eq!(files.named_directory(), names_directory(&third, true));
    for directory in [&other, &third] {
        let read = files.read(Some(directory), KeptPartKind::WantedList);
        assert_eq!(read, read_back(wanted_list("C1C")));
    }
    let check = || {
        let read = |kind| folder.files().read(Some(&named), kind);
        assert_eq!(
            read(KeptPartKind::WantedList),
            read_back(wanted_list("B1B"))
        );
        assert_eq!(read(KeptPartKind::CountryFile), KeptRead::Absent);
    };
    check();

    files
        .keep(keep_parts(Some(&named), vec![names("d")]))
        .unwrap();
    check();
    assert_eq!(
        listed(Path::new(&named)),
        [
            "audio_last_names.json",
            "country_file.aside-1.txt",
            "wanted_list.json"
        ],
        "what the step wrote is kept aside"
    );
    assert_eq!(listed(&files.data), [DIRECTORY_FILE, "wanted_list.json"]);
}

/// Nothing is written over a file of an earlier step that cannot be put back; every other file
/// is kept meanwhile.
#[cfg(windows)]
#[test]
fn a_file_that_cannot_be_put_back_blocks_its_own_change_alone() {
    use std::os::windows::fs::OpenOptionsExt;

    let folder = Folder::new("blocked");
    let mut files = folder.files();
    files
        .keep(keep_parts(None, vec![wanted_list("A1A")]))
        .unwrap();
    let list = files.place(None).join("wanted_list.json");
    let before = list.with_file_name("wanted_list.before-1.json");
    let change = Change {
        file: path_text(&list).unwrap(),
        before: Some(path_text(&before).unwrap()),
        aside: false,
        after: None,
        written: None,
    };
    files.write_journal(OPEN_JOURNAL, &[change]).unwrap();
    fs::rename(&list, &before).unwrap();
    let held = OpenOptions::new()
        .read(true)
        .share_mode(1) // FILE_SHARE_READ
        .open(&before)
        .unwrap();
    let step = || keep_parts(None, vec![wanted_list("B1B")]);
    assert!(files.keep(step()).is_err());
    files.keep(keep_parts(None, vec![names("a")])).unwrap();
    let read = |files: &mut Files| files.read(None, KeptPartKind::WantedList);
    assert_eq!(read(&mut files), read_back(wanted_list("A1A")));
    drop(held);
    files.keep(step()).unwrap();
    assert_eq!(read(&mut files), read_back(wanted_list("B1B")));
    assert_eq!(
        listed(&files.data),
        ["audio_last_names.json", "wanted_list.json"]
    );
}

#[test]
fn the_keepings_run_in_their_order_and_each_end_is_reported() {
    let folder = Folder::new("thread");
    let (ends, ended) = mpsc::channel();
    let mut storage = FileStorage::new(folder.0.join("data"), ends);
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

/// The wanted list of `pattern` as a version before the form numbers wrote it.
fn first_form(pattern: &str) -> String {
    let text = kept_form::text_of(&wanted_list(pattern));
    let number = "\"form_number\":4,";
    assert!(text.contains(number), "{text}");
    text.replace(number, "")
}

fn text_in(directory: &Path, name: &str) -> String {
    fs::read_to_string(directory.join(name)).unwrap()
}

#[test]
fn the_first_change_of_a_file_of_an_earlier_form_leaves_its_copy_under_a_free_name() {
    let folder = Folder::new("copy");
    let mut files = folder.files();
    fs::create_dir(&files.data).unwrap();
    fs::write(files.data.join("wanted_list.json"), first_form("A1A")).unwrap();
    fs::write(files.data.join("wanted_list.form-1-1.json"), "taken").unwrap();
    assert_eq!(
        files.read(None, KeptPartKind::WantedList),
        read_back(wanted_list("A1A"))
    );
    for pattern in ["B1B", "C1C"] {
        files
            .keep(keep_parts(None, vec![wanted_list(pattern)]))
            .unwrap();
    }
    assert_eq!(
        listed(&files.data),
        [
            "wanted_list.form-1-1.json",
            "wanted_list.form-1-2.json",
            "wanted_list.json"
        ]
    );
    assert_eq!(
        text_in(&files.data, "wanted_list.form-1-2.json"),
        first_form("A1A")
    );
}

#[test]
fn a_file_that_could_not_be_used_and_one_of_the_present_form_get_no_copy() {
    for text in ["{", &kept_form::text_of(&names("a"))] {
        let folder = Folder::new("no-copy");
        let mut files = folder.files();
        fs::create_dir(&files.data).unwrap();
        fs::write(files.data.join("audio_last_names.json"), text).unwrap();
        files.read(None, KeptPartKind::AudioLastNames);
        files.keep(keep_parts(None, vec![names("b")])).unwrap();
        assert_eq!(listed(&files.data), ["audio_last_names.json"], "{text}");
    }
}

#[test]
fn a_change_that_fails_leaves_no_copy_and_the_next_one_still_makes_it() {
    let folder = Folder::new("copy-fails");
    let mut files = folder.files();
    fs::create_dir(&files.data).unwrap();
    fs::write(files.data.join("wanted_list.json"), first_form("A1A")).unwrap();
    files.read(None, KeptPartKind::WantedList);
    // A directory in the place of the journal: the step is prepared and cannot begin.
    let blocked = files.data.join("settings_step.json");
    fs::create_dir(&blocked).unwrap();
    let step = || keep_parts(None, vec![wanted_list("B1B")]);
    assert!(files.keep(step()).is_err());
    assert_eq!(
        listed(&files.data),
        ["settings_step.json", "wanted_list.json"]
    );
    fs::remove_dir(&blocked).unwrap();
    files.keep(step()).unwrap();
    assert_eq!(
        text_in(&files.data, "wanted_list.form-1-1.json"),
        first_form("A1A")
    );
}

/// The files to take over from the program's directory `program` of the folder.
fn taken_over(folder: &Folder) -> Vec<FileToTakeOver> {
    let (program, data) = (folder.0.join("program"), folder.0.join("data"));
    let mut all = settings_to_take_over(&program, &data).unwrap();
    all.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    all
}

fn of(file_name: &str, path: PathBuf) -> FileToTakeOver {
    FileToTakeOver {
        file_name: file_name.into(),
        content: ContentToTakeOver::Of(path),
    }
}

#[test]
fn the_settings_and_the_parts_kept_aside_are_taken_over_and_nothing_else() {
    let folder = Folder::new("take");
    let program = folder.0.join("program");
    fs::create_dir(&program).unwrap();
    for name in [
        "wanted_list.json",
        "wanted_list.aside-2.json",
        "wanted_list.before-1.json",
        "wanted_list.after-1.json",
        "settings_step.ended.json",
        "wsjt-rust.exe",
    ] {
        fs::write(program.join(name), "x").unwrap();
    }
    assert_eq!(
        taken_over(&folder),
        [
            of(
                "wanted_list.aside-2.json",
                program.join("wanted_list.aside-2.json")
            ),
            of("wanted_list.json", program.join("wanted_list.json")),
        ]
    );
}

/// A change cut off that replaced the wanted list, kept the country file aside and added the
/// contest file, in the program's directory and in one elsewhere.
#[test]
fn an_unfinished_change_is_taken_over_as_the_files_before_it_and_the_record_of_those_elsewhere() {
    let folder = Folder::new("take-unfinished");
    let program = Files::of(folder.0.join("program"));
    fs::create_dir(&program.data).unwrap();
    let elsewhere = folder.0.join("elsewhere");
    let change = |directory: &Path, file: &str, before: Option<&str>, aside| Change {
        file: path_text(&directory.join(file)).unwrap(),
        before: before.map(|name| path_text(&directory.join(name)).unwrap()),
        aside,
        after: Some(path_text(&directory.join(format!("{file}.after"))).unwrap()),
        written: Some("x".into()),
    };
    let list = |directory: &Path| {
        let before = Some("wanted_list.before-1.json");
        change(directory, "wanted_list.json", before, false)
    };
    let here = [
        list(&program.data),
        change(
            &program.data,
            "country_file.txt",
            Some("country_file.aside-1.txt"),
            true,
        ),
        change(&program.data, "contest_file.json", None, false),
    ];
    let there = list(&elsewhere);
    let changes = [&here[..], std::slice::from_ref(&there)].concat();
    program.write_journal(OPEN_JOURNAL, &changes).unwrap();
    for name in [
        "wanted_list.json",
        "wanted_list.before-1.json",
        "country_file.aside-1.txt",
        "contest_file.json",
    ] {
        fs::write(program.data.join(name), "x").unwrap();
    }
    let record = |changes: &[Change]| FileToTakeOver {
        file_name: LEFT_JOURNAL.into(),
        content: ContentToTakeOver::Text(journal_text(changes)),
    };
    let files = [
        of(
            "country_file.txt",
            program.data.join("country_file.aside-1.txt"),
        ),
        of(
            "wanted_list.json",
            program.data.join("wanted_list.before-1.json"),
        ),
    ];
    let [country_file, wanted] = &files;
    assert_eq!(
        taken_over(&folder),
        [country_file.clone(), record(&[there]), wanted.clone()]
    );

    // The small file names the program's directory: its files are still to be put back there.
    let small = program.data.join(DIRECTORY_FILE);
    fs::write(&small, kept_form::directory_text(&folder.path("program"))).unwrap();
    assert_eq!(
        taken_over(&folder),
        [
            country_file.clone(),
            of(DIRECTORY_FILE, small),
            record(&changes),
            wanted.clone()
        ]
    );
}

#[test]
fn a_program_directory_that_cannot_be_read_is_named() {
    let folder = Folder::new("take-missing");
    let program = folder.0.join("program");
    let failure = |program: &Path| {
        settings_to_take_over(program, &folder.0.join("data"))
            .unwrap_err()
            .path
    };
    assert_eq!(failure(&program), program);
    fs::create_dir_all(program.join(LEFT_JOURNAL)).unwrap();
    assert_eq!(failure(&program), program.join(LEFT_JOURNAL));
}

#[test]
fn the_files_of_the_settings_are_known_by_name() {
    for name in [
        DIRECTORY_FILE,
        OPEN_JOURNAL,
        LEFT_JOURNAL,
        "Country_File.TXT",
        "audio_last_names.json",
        "wanted_list.aside-12.json",
        "wanted_list.form-1-3.json",
    ] {
        assert!(is_settings_file(name), "{name}");
    }
    for name in [
        ENDED_JOURNAL,
        "wanted_list.json.bak",
        "wanted_list.before-1.json",
        "wanted_list.aside-.json",
        "wanted_list.aside-1-2.json",
        "wanted_list.form-1.json",
        "wanted_list.aside-1.txt",
        "shack.lock",
    ] {
        assert!(!is_settings_file(name), "{name}");
    }
}
