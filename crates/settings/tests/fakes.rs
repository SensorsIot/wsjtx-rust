//! The tests of the TestFakes and the fixtures themselves; they carry no TestTag.

mod common;

use std::cell::RefCell;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::rc::Rc;

use common::files::BlockedAside;
use common::json::{beside, record_text, Changed, Json};
use common::*;
use wsjt_rust_settings::*;

#[test]
fn storage_applies_a_kept_step_and_keeps_aside_what_it_names() {
    let mut s = StorageState::default();
    s.put_read(None, KeptPartKind::ShackSettings, KeptRead::Unreadable);
    assert_eq!(s.get(None, KeptPartKind::WantedList), KeptRead::Absent);
    let part = KeptPart::WantedList {
        wanted_list: vec![],
        wanted_list_revision: 2,
    };
    s.apply(&KeepStep::Parts {
        directory: None,
        set_aside: vec![KeptPartKind::ShackSettings],
        removed: vec![],
        parts: vec![part.clone()],
    });
    assert_eq!(s.get(None, KeptPartKind::ShackSettings), KeptRead::Absent);
    assert_eq!(
        s.get(None, KeptPartKind::WantedList),
        KeptRead::Read(part.clone())
    );
    assert_eq!(
        s.set_aside,
        vec![(None, KeptPartKind::ShackSettings, KeptRead::Unreadable)]
    );
    let current = KeptPart::CountryFile("x".into());
    s.apply(&KeepStep::SettingsDirectory {
        directory: Some("D:/other".into()),
        parts: vec![part.clone()],
        current_directory: None,
        set_aside: vec![KeptPartKind::WantedList],
        current_parts: vec![current.clone()],
    });
    assert_eq!(s.named_directory.as_deref(), Some("D:/other"));
    assert_eq!(
        s.get(Some("D:/other"), KeptPartKind::WantedList),
        KeptRead::Read(part.clone())
    );
    assert_eq!(
        s.get(None, KeptPartKind::CountryFile),
        KeptRead::Read(current)
    );
    assert_eq!(
        s.set_aside[1],
        (None, KeptPartKind::WantedList, KeptRead::Read(part))
    );
    assert_eq!(s.get(None, KeptPartKind::WantedList), KeptRead::Absent);
}

#[test]
fn storage_applies_new_settings_and_a_directory_name_alone() {
    let mut s = StorageState::default();
    let kept = Box::new(kept_from(&Bench::new().values()));
    s.apply(&KeepStep::NewSettings {
        directory: Some("D:/s".into()),
        shack_settings: kept.clone(),
    });
    assert_eq!(
        s.get(Some("D:/s"), KeptPartKind::ShackSettings),
        KeptRead::Read(KeptPart::ShackSettings(kept))
    );
    assert_eq!(s.named_directory, None);
    s.apply(&KeepStep::DirectoryName {
        directory: Some("D:/other".into()),
    });
    assert_eq!(s.named_directory.as_deref(), Some("D:/other"));
    assert_eq!(
        s.get(Some("D:/other"), KeptPartKind::ShackSettings),
        KeptRead::Absent,
        "nothing is written there"
    );
}

#[test]
fn a_bench_asks_for_settings_only_where_its_directory_holds_none() {
    let asked = Bench::asking().values();
    assert_eq!(asked.settings_question, SettingsQuestion::Open);
    assert_eq!(
        asked.question_directory.as_deref(),
        Some(FAKE_DATA_DIRECTORY)
    );
    // The other starts with the same values, and keeps a change.
    let mut bench = Bench::new();
    let mut first = asked.clone();
    first.settings_question = SettingsQuestion::None;
    first.question_directory = None;
    assert_eq!(bench.values(), first);
    assert_taken(&bench.save(vec![SettingChange::HoldTx(true)]));
}

#[test]
fn a_change_ended_in_the_middle_leaves_the_file_before_it_and_the_text_of_its_record() {
    let folder = TestFolder::new();
    let file = folder.path().join("part.json");
    fs::write(&file, "before").unwrap();
    let change = Changed::replaced(&file).writing("after");
    change.done();
    assert_eq!(fs::read_to_string(&file).unwrap(), "after");
    let before = beside(&file, "before-1");
    assert_eq!(fs::read_to_string(before).unwrap(), "before");
    let record = record_text(std::slice::from_ref(&change));
    assert!(record.contains("\"written\":\"after\""), "{record}");
    let silent = record_text(&[Changed::replaced(&file)]);
    assert!(!silent.contains("written"), "{silent}");
}

#[test]
fn a_blocked_aside_name_looks_free_and_takes_no_file_until_it_is_freed() {
    let folder = TestFolder::new();
    let file = folder.join("part.json");
    fs::write(&file, "x").unwrap();
    let blocked = BlockedAside::of(&file);
    let aside = beside(&file, "aside-1");
    assert!(!aside.try_exists().unwrap(), "it looks free");
    for _ in 0..2 {
        assert!(fs::rename(&file, &aside).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "x");
    }
    blocked.free();
    fs::rename(&file, &aside).unwrap();
    assert_eq!(fs::read_to_string(&aside).unwrap(), "x");
}

#[test]
fn storage_takes_away_a_removed_part_of_its_directory_and_keeps_none_aside() {
    let mut s = StorageState::default();
    let part = KeptPart::CountryFile("x".into());
    s.put(None, part.clone());
    s.put(Some("D:/s"), part.clone());
    let step = KeepStep::Parts {
        directory: None,
        set_aside: vec![],
        removed: vec![KeptPartKind::CountryFile],
        parts: vec![],
    };
    // The second time the part is not there, which is no failure.
    for _ in 0..2 {
        s.apply(&step);
        assert_eq!(s.get(None, KeptPartKind::CountryFile), KeptRead::Absent);
    }
    assert!(s.set_aside.is_empty());
    assert_eq!(
        s.get(Some("D:/s"), KeptPartKind::CountryFile),
        KeptRead::Read(part)
    );
}

#[test]
fn fake_storage_holds_settings_only_where_a_part_stands_and_records_keepings() {
    let state = Rc::new(RefCell::new(StorageState::default()));
    let mut fake = FakeStorage(state.clone());
    assert!(!fake.holds_settings(None));
    let names = KeptPart::AudioLastNames(vec![]);
    state.borrow_mut().put(Some("D:/s"), names);
    assert!(!fake.holds_settings(Some("D:/s")), "no settings");
    state
        .borrow_mut()
        .put(Some("D:/s"), KeptPart::CountryFile("x".into()));
    assert!(fake.holds_settings(Some("D:/s")));
    assert!(!fake.holds_settings(None));
    assert_eq!(fake.absolute_path(Some("D:/s")), "D:/s");
    assert_eq!(fake.absolute_path(None), FAKE_DATA_DIRECTORY);
    assert_eq!(fake.named_directory(), NamedDirectory::NoneNamed);
    state.borrow_mut().named_directory = Some("D:/s".into());
    let named = NamedDirectory::Named {
        directory: "D:/s".into(),
        readable: true,
    };
    assert_eq!(fake.named_directory(), named);
    let step = KeepStep::SettingsDirectory {
        directory: None,
        parts: vec![],
        current_directory: None,
        set_aside: vec![],
        current_parts: vec![],
    };
    fake.keep(KeepingId(7), step.clone());
    assert_eq!(state.borrow().pending, vec![(KeepingId(7), step.clone())]);
    assert_eq!(state.borrow().steps, vec![step]);
}

#[test]
fn test_folders_are_apart_and_removed_also_when_the_test_fails() {
    let (one, two) = (TestFolder::new(), TestFolder::new());
    assert_ne!(one.path(), two.path());
    assert!(one.path().starts_with(std::env::temp_dir()));
    let path = one.path().to_path_buf();
    fs::create_dir(one.join("inner")).unwrap();
    fs::write(one.join("inner").join("file"), "x").unwrap();
    let failing = std::panic::catch_unwind(move || {
        let _held = one;
        std::panic::resume_unwind(Box::new("the test fails"));
    });
    assert!(failing.is_err());
    assert!(!path.exists());
    assert!(two.path().exists());
}

#[test]
fn settings_files_are_those_of_their_names_those_kept_aside_and_the_copies() {
    let folder = TestFolder::new();
    let ours = [
        "country_file.aside-2.txt",
        "country_file.txt",
        "settings_directory.json",
        "shack_settings.aside-1.json",
        "shack_settings.form-1-1.json",
    ];
    for name in ours
        .iter()
        .chain(&["country_file.json", "other.json", "wanted_list.json.new"])
    {
        fs::write(folder.join(name), name).unwrap();
    }
    let found = settings_files(folder.path());
    assert_eq!(found.len(), ours.len());
    for (file, name) in found.iter().zip(ours) {
        assert_eq!(file, &(name.to_string(), name.as_bytes().to_vec()));
    }
    assert!(settings_files(&folder.join("none")).is_empty());
    let copies = files::copies_in(folder.path());
    assert_eq!(copies, [found[4].clone()]);
}

#[test]
fn record_names_each_file_and_leaves_out_what_a_change_lacks() {
    use common::json::{record_text, Changed};
    let file = std::path::Path::new("D:\\s\\wanted_list.json");
    let taken_away = Changed {
        after: None,
        ..Changed::replaced(file)
    };
    let text = record_text(&[Changed::added(file), taken_away]);
    let expected = r#"{"changes":[
        {"file":"D:\\s\\wanted_list.json","aside":false,"after":"D:\\s\\wanted_list.after-1.json"},
        {"file":"D:\\s\\wanted_list.json","before":"D:\\s\\wanted_list.before-1.json","aside":false}
        ]}"#;
    assert_eq!(Json::read(&text), Json::read(expected));
}

#[test]
fn json_reads_what_it_writes_and_tells_numbers_apart_by_their_text() {
    let text = r#" { "b" : [1, -2.5, 3e0, true, null] , "a":"q\"\\\nü😀/" ,"c":{}} "#;
    let mut value = Json::read(text);
    assert_eq!(value.at(&["a"]), &Json::text("q\"\\\n\u{fc}\u{1f600}/"));
    assert_eq!(Json::read(&value.write()), value);
    let mut other = value.clone();
    *other.at(&["b"]) = Json::read("[1.0, -2.5, 3e0, true, null]");
    assert_ne!(other, value);
    assert_eq!(
        Json::read(r#"{"a":1,"b":2}"#),
        Json::read(r#"{"b":2,"a":1}"#)
    );
    for none in [
        "",
        "{",
        "[1 2]",
        "{\"a\" 1}",
        "{\"a\":1,\"a\":1}",
        "\"a",
        "1 x",
    ] {
        let read = std::panic::catch_unwind(|| Json::read(none));
        assert!(read.is_err(), "{none}");
    }
}

#[test]
fn fake_random_gives_the_scripted_numbers_then_zero() {
    let mut r = FakeRandom(Rc::new(RefCell::new(vec![5, 6])));
    assert_eq!((r.random_u32(), r.random_u32(), r.random_u32()), (5, 6, 0));
}

#[test]
fn flex_models_are_read_from_the_sysml_model() {
    let models = flex_models();
    assert!(models.len() > 3, "{models:?}");
    assert!(models.iter().all(|(m, n)| !m.contains(' ') && *n >= 1));
    assert!(
        models.iter().any(|(_, n)| *n > 6),
        "a model beyond six slices"
    );
}

#[test]
fn shipped_auto_keys_are_read_from_their_own_attribute() {
    let calls: i64 = shipped_auto_key(BUILTIN_BASE, "leaveCalls")
        .parse()
        .expect("a number");
    assert!(calls > 0);
    assert_eq!(shipped_auto_key(BUILTIN_BASE, "cqWhenIdle"), "false");
    // The contest's own, not the built-ins' that stand before it.
    assert_eq!(shipped_auto_key(CONTEST_AUTO_KEYS, "leaveCalls"), "()");
    assert_eq!(shipped_auto_key(CONTEST_AUTO_KEYS, "cqWhenIdle"), "true");
}

#[test]
fn dxcc_numbers_are_read_from_the_sysml_model() {
    let pairs = dxcc_numbers();
    assert!(pairs.len() > 300, "{}", pairs.len());
    assert!(pairs.iter().all(|(n, v)| !n.is_empty() && *v > 0));
    assert!(dxcc_number("Switzerland").is_some());
    assert_eq!(dxcc_number("Testland"), None);
}

#[test]
fn most_wanted_json_writes_rank_to_number_as_text() {
    assert_eq!(
        most_wanted_json(&[(1, 246), (2, 518)]),
        r#"{"1":"246","2":"518"}"#
    );
}

#[test]
fn cty_writes_entity_lines_with_their_entries() {
    let text = cty(&[(
        entity_line("Testland", "14", "28", "EU", "46.00", "-8.00", "TL"),
        "TL,TL0",
    )]);
    assert_eq!(
        text,
        "Testland: 14: 28: EU: 46.00: -8.00: -1.0: TL:\n    TL,TL0;\n"
    );
}

#[test]
fn shack_and_clock_fakes_give_what_the_test_sets() {
    let shack = Rc::new(RefCell::new(ShackState::default()));
    let fake = FakeShack(shack.clone());
    shack.borrow_mut().on_air_at_stations = vec![true];
    shack.borrow_mut().slices_offered = 4;
    assert_eq!(fake.on_air_at_stations(), [true]);
    assert_eq!(fake.slices_offered(), 4);
    let clock = Rc::new(RefCell::new(T0));
    let c = FakeClock(clock.clone());
    *clock.borrow_mut() += 5;
    assert_eq!(c.current_time_ms(), T0 + 5);
}

#[test]
fn redirecting_server_names_the_moved_page_gives_it_and_records_each_path() {
    let server = RedirectingServer::start("the page");
    let root = server.url("");
    let host = root.strip_prefix("http://").expect("an http address");
    let get = |path: &str| {
        let mut stream = TcpStream::connect(host).unwrap();
        let request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n");
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    };
    let redirect = get("/307");
    assert!(redirect.starts_with("HTTP/1.1 307 "), "{redirect}");
    let location = format!("\r\nLocation: {}\r\n", server.url("/moved"));
    assert!(redirect.contains(&location), "{redirect}");
    let end = format!("\r\n\r\n{REDIRECT_BODY}");
    assert!(redirect.ends_with(&end), "{redirect}");
    let moved = get("/moved");
    assert!(moved.starts_with("HTTP/1.1 200 OK\r\n"), "{moved}");
    assert!(moved.ends_with("\r\n\r\nthe page"), "{moved}");
    assert_eq!(server.take_asked(), ["/307", "/moved"]);
    assert!(server.take_asked().is_empty());
}

#[test]
fn answers_give_their_body_by_each_end() {
    let text = |end| String::from_utf8(answer_with(end, b"a body")).unwrap();
    let head = "HTTP/1.1 200 OK\r\n";
    let close = "Connection: close\r\n\r\n";
    assert_eq!(
        text(BodyEnd::ContentLength),
        format!("{head}Content-Length: 6\r\n{close}a body")
    );
    assert_eq!(text(BodyEnd::Closed), format!("{head}{close}a body"));
    assert_eq!(
        text(BodyEnd::Chunked),
        format!("{head}Transfer-Encoding: chunked\r\n{close}6\r\na body\r\n0\r\n\r\n")
    );
    assert_eq!(text(BodyEnd::ClosedWithoutStatusLine), "a body");
}

#[test]
fn most_bytes_of_an_answer_are_read_with_and_without_a_status_line() {
    let without = answer_body_max_bytes(BodyEnd::ClosedWithoutStatusLine);
    for end in [BodyEnd::ContentLength, BodyEnd::Closed, BodyEnd::Chunked] {
        assert!(answer_body_max_bytes(end) > without, "{end:?}");
    }
    assert!(without > CTY_TEXT.len());
}
