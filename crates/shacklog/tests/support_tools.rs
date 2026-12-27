//! The tests of the tools of the tests: the reader of the WSJT-X UDP protocol, the dates, the
//! expected texts and the TestFakes. They need no shack log and carry no TestTag.

mod support;

use std::cell::Cell;
use std::rc::Rc;

use support::adif::*;
use support::import::{call, time, DATE};
use support::wire::{self, Message};
use support::*;
use wsjt_rust_shacklog::*;

/// A Close of the Id "wsjt-rust - A" at schema 2, written byte by byte from the format.
const CLOSE_A: [u8; 29] = [
    0xad, 0xbc, 0xcb, 0xda, // magic
    0, 0, 0, 2, // schema
    0, 0, 0, 6, // Close
    0, 0, 0, 13, // the length of the Id
    b'w', b's', b'j', b't', b'-', b'r', b'u', b's', b't', b' ', b'-', b' ', b'A',
];

#[test]
fn reader_reads_a_close_written_by_hand() {
    let d = wire::read(&CLOSE_A).unwrap();
    assert_eq!(
        (d.schema, d.id.as_str(), d.message),
        (2, "wsjt-rust - A", Message::Close)
    );
}

#[test]
fn reader_refuses_a_wrong_magic_a_cut_datagram_and_bytes_left_over() {
    let mut wrong = CLOSE_A;
    wrong[0] = 0;
    assert!(wire::read(&wrong).is_err());
    assert!(wire::read(&CLOSE_A[..20]).is_err());
    let mut longer = CLOSE_A.to_vec();
    longer.push(0);
    assert!(wire::read(&longer).is_err());
}

#[test]
fn heartbeat_written_for_the_shack_log_is_read_back() {
    let bytes = wire::heartbeat_bytes(3, "JTAlert", 3);
    let d = wire::read(&bytes).unwrap();
    assert_eq!((d.schema, d.id.as_str()), (3, "JTAlert"));
    assert_eq!(
        d.message,
        Message::Heartbeat {
            maximum_schema: 3,
            version: "2.7.0".into(),
            revision: String::new(),
        }
    );
}

#[test]
fn dates_agree_with_known_days() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2000, 3, 1), 11_017);
    assert_eq!(utc_ms(2026, 12, 14, 12, 0, 0), T0);
    assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
    assert_eq!(
        adif_date_time(T0 + 61_500),
        ("20261214".into(), "120101".into())
    );
    assert_eq!(selected_at(T0), "2026-12-14T12:00:00Z");
    // The first day of the year 2000 is Julian day 2451545.
    assert_eq!(julian_day(utc_ms(2000, 1, 1, 0, 0, 0)), 2_451_545);
}

#[test]
fn record_line_writes_the_fields_without_a_value_only_where_the_rule_names_them() {
    let mut r = record_of(&qso(0));
    r.gridsquare = None;
    r.tx_pwr = None;
    let line = record_line(&r);
    assert!(line.starts_with("<call:6>DL1ABC <gridsquare:0> <mode:3>FT8 <rst_sent:3>-10 "));
    assert!(!line.contains("tx_pwr"));
    assert!(line.contains(" <lotw_qsl_sent:1>N "));
    assert!(line.ends_with(&format!("<app_wsjtrust_contact_id:36>{} <eor>\n", uuid(0))));
    assert_eq!(field("comment", "éé"), "<comment:2>éé");
}

#[test]
fn a_field_set_by_its_name_is_the_one_read_by_it() {
    for (name, value) in import::OTHER_FIELDS {
        let mut r = bare_record("DL1XYZ", "20261214", "121000", "");
        set_field(&mut r, name, value);
        let set: Vec<_> = fields_of(&r)
            .into_iter()
            .filter(|(n, v)| *n == name && v.as_deref() == Some(value))
            .collect();
        assert_eq!(set.len(), 1, "{name}");
    }
}

#[test]
fn files_of_the_tests_are_written_as_adif_writes_them() {
    assert_eq!(
        import::record(1, "<name:3>Bob"),
        "<call:6>DL1XYZ <qso_date:8>20261214 <time_on:6>121000 <mode:3>FT8 <name:3>Bob <eor>\n"
    );
    assert_eq!(
        import::four_where(1, "mode", "<mode 3>FT8"),
        "<call:6>DL1XYZ <qso_date:8>20261214 <time_on:6>121000 <mode 3>FT8"
    );
    assert_eq!(
        import::file_by("LoTW", &["x".into()]),
        "A log\n<adif_ver:5>3.1.4\n<programid:4>LoTW\n<eoh>\nx"
    );
    assert_eq!(import::windows_1252("aü€\u{81}"), [b'a', 0xFC, 0x80, 0x81]);
}

#[test]
fn cabrillo_line_pads_and_writes_long_values_whole() {
    let line = cabrillo_line(
        "14074", "20261214", "120000", "HB9BLA", "1 JN47", "DL1ABC", "2",
    );
    assert_eq!(
        line,
        "QSO: 14074 DG 2026-12-14 1200 HB9BLA       1 JN47        DL1ABC       2            \n"
    );
    let long = cabrillo_line("", "20261214", "120000", "HB9BLA/P/QRP1", "x", "y", "z");
    assert!(long.starts_with("QSO:       DG 2026-12-14 1200 HB9BLA/P/QRP1 x "));
}

#[test]
fn udp_fake_records_opening_sending_arriving_and_closing() {
    let mut udp = Udp::default();
    let opening = LinkOpening {
        address: "127.0.0.1".into(),
        port: 52_001,
        multicast: MulticastOptions {
            ttl: 1,
            interface: None,
            loopback: true,
        },
    };
    let mut link = udp.open(&opening).ended().unwrap().unwrap();
    link.send(&CLOSE_A).unwrap();
    udp.arrive(0, vec![1, 2]);
    assert_eq!(link.received(), vec![vec![1, 2]]);
    assert!(link.received().is_empty());
    drop(link);
    assert_eq!(
        udp.events(),
        vec![
            UdpEvent::Opened(0, opening.clone()),
            UdpEvent::Sent(0, CLOSE_A.to_vec()),
            UdpEvent::Closed(0),
        ]
    );
    let at = endpoint("127.0.0.1", 52_001);
    udp.0.borrow_mut().refuse_open.push(at.clone());
    assert!(udp.open(&opening).ended().unwrap().is_err());
    let other_port = LinkOpening {
        port: 52_002,
        ..opening.clone()
    };
    assert!(
        udp.open(&other_port).ended().unwrap().is_ok(),
        "refused by address and port"
    );
}

#[test]
fn taken_udp_passes_all_on_and_counts_what_the_shack_log_takes() {
    let udp = Udp::default();
    let taken = Rc::new(Cell::new(0));
    let mut counted = TakenUdp {
        inner: Box::new(udp.clone()),
        taken: taken.clone(),
    };
    let opening = LinkOpening {
        address: "127.0.0.1".into(),
        port: 52_001,
        multicast: MulticastOptions {
            ttl: 1,
            interface: None,
            loopback: true,
        },
    };
    let mut link = counted.open(&opening).ended().unwrap().unwrap();
    link.send(&CLOSE_A).unwrap();
    assert!(link.received().is_empty());
    udp.arrive(0, vec![1, 2]);
    assert_eq!(taken.get(), 0, "arrived and not taken");
    assert_eq!(link.received(), vec![vec![1, 2]]);
    assert_eq!(taken.get(), 1);
    drop(link);
    assert_eq!(
        udp.events(),
        vec![
            UdpEvent::Opened(0, opening.clone()),
            UdpEvent::Sent(0, CLOSE_A.to_vec()),
            UdpEvent::Closed(0),
        ]
    );
    let at = endpoint("127.0.0.1", 52_001);
    udp.0.borrow_mut().refuse_open.push(at);
    assert!(counted.open(&opening).ended().unwrap().is_err());
}

#[test]
fn udp_fake_ends_a_pending_opening_once_it_resolves() {
    let udp = Udp::default();
    let opening = LinkOpening {
        address: "logger.invalid".into(),
        port: 52_001,
        multicast: MulticastOptions {
            ttl: 1,
            interface: None,
            loopback: true,
        },
    };
    let at = endpoint("logger.invalid", 52_001);
    udp.0.borrow_mut().pending.push(at.clone());
    let mut opening = udp.clone().open(&opening);
    assert!(opening.ended().is_none());
    assert!(opening.ended().is_none());
    assert!(udp.events().is_empty(), "no link while it is pending");
    assert_eq!(udp.begun().len(), 1);
    udp.resolve(&at);
    let link = opening.ended().unwrap().expect("its link");
    assert_eq!(udp.open_links(), [0]);
    drop(link);
}

#[test]
fn store_fake_answers_as_told_and_leaves_the_file_alone_then() {
    let b = Bench::unstarted();
    let mut store = Store {
        control: b.store.clone(),
        inner: b.log_folder(),
    };
    let own = &of_callsign(SHACK_CALL);
    store.create(own, b"one").unwrap();
    b.store.answers(StoreAnswer::Locked);
    assert!(matches!(store.read(own), Err(StoreError::Locked)));
    assert!(matches!(store.create(own, b"two"), Err(StoreError::Locked)));
    assert!(matches!(
        store.replace(own, b"two"),
        Err(StoreError::Locked)
    ));
    b.store.answers(StoreAnswer::Failed);
    assert!(matches!(store.read(own), Err(StoreError::Failed(_))));
    assert!(matches!(
        store.create(own, b"two"),
        Err(StoreError::Failed(_))
    ));
    assert!(matches!(
        store.replace(own, b"two"),
        Err(StoreError::Failed(_))
    ));
    for answer in [StoreAnswer::Failed, StoreAnswer::CopyNotKept] {
        b.store.answers(answer);
        let with_copy = store.replace_with_copy(own, b"two", 1);
        assert!(matches!(with_copy, Err(StoreError::Failed(_))));
    }
    assert_eq!(std::fs::read(b.log_file()).unwrap(), b"one");
    assert_eq!(b.folder.files().len(), 1);
    store.replace(own, b"two").unwrap();
    assert_eq!(store.read(own).unwrap().as_deref(), Some(b"two".as_slice()));
    b.store.answers(StoreAnswer::Product);
    store.replace_with_copy(own, b"three", 1).unwrap();
    assert_eq!(std::fs::read(b.log_file()).unwrap(), b"three");
    assert_eq!(b.folder.files().len(), 2);
    assert_eq!((b.store.calls(), b.store.writes()), (12, 9));
    assert_eq!(b.store.calls_at(own), 12);
    assert_eq!(b.store.calls_at(&ShackLogFile::WithoutCallsign), 0);
}

#[test]
fn store_fake_answers_for_one_file_and_for_its_writes_alone() {
    let b = Bench::unstarted();
    let mut store = Store {
        control: b.store.clone(),
        inner: b.log_folder(),
    };
    let (own, other) = (&of_callsign(SHACK_CALL), &of_callsign("DL1XYZ"));
    let without = &ShackLogFile::WithoutCallsign;
    for file in [own, other, without] {
        store.create(file, b"one").unwrap();
    }
    b.store.answers_at(other, StoreAnswer::NotWritten);
    assert_eq!(
        store.read(other).unwrap().as_deref(),
        Some(b"one".as_slice())
    );
    assert!(matches!(
        store.replace(other, b"two"),
        Err(StoreError::Failed(_))
    ));
    store
        .replace(own, b"two")
        .expect("only the other file fails");
    b.store.answers_at(without, StoreAnswer::NotWritten);
    assert!(matches!(store.keep_aside(None), Err(StoreError::Failed(_))));
    assert_eq!(std::fs::read(b.file_without_callsign()).unwrap(), b"one");
    b.store.answers_at(without, StoreAnswer::Product);
    store.keep_aside(None).unwrap();
    assert!(!b.file_without_callsign().exists());
    assert_eq!(b.folder.files().len(), 3, "kept aside, not deleted");
}

#[test]
fn log_files_of_the_tests_are_written_as_the_forms_have_them() {
    let header = kept_selection("A", "BB", T0) + &kept_serial(42) + &kept_failure(6);
    assert_eq!(
        kept_text(Some(2), &header, &[]),
        "wsjt-rust shack log\n<adif_ver:5>3.1.8\n<programid:8>WSJTRUST\n\
         <app_wsjtrust_form_number:1>2\n\
         <app_wsjtrust_selection_contest_id:1>A \
         <app_wsjtrust_selection_logged_contest_id:2>BB \
         <app_wsjtrust_selection_selected_at:20>2026-12-14T12:00:00Z\n\
         <app_wsjtrust_next_contest_serial:2>42\n\
         <app_wsjtrust_lotw_failure_cause:10>tqslFailed \
         <app_wsjtrust_lotw_failure_exit_code:1>1 \
         <app_wsjtrust_lotw_failure_not_sent:1>6\n<eoh>\n"
    );
    assert!(!kept_text(None, "", &[]).contains("form_number"));
    assert_eq!(
        kept_not_signed(&["a".into(), "bc".into()]) + &kept_failure_of("timeLimit", None, 2),
        "<app_wsjtrust_lotw_not_signed_contact_id:1>a\n\
         <app_wsjtrust_lotw_not_signed_contact_id:2>bc\n\
         <app_wsjtrust_lotw_failure_cause:9>timeLimit \
         <app_wsjtrust_lotw_failure_not_sent:1>2\n"
    );
}

/// The TestFake of TQSL at the passed time 0, and that time.
fn tqsl_at_0() -> (Tqsl, Passed) {
    let passed = Passed(Rc::new(Cell::new(0)));
    let mut tqsl = Bench::unstarted().tqsl;
    tqsl.passed = passed.clone();
    (tqsl, passed)
}

fn command(arguments: &[&str]) -> TqslCommand {
    TqslCommand {
        program: TqslProgram::SearchPath,
        arguments: arguments.iter().map(Into::into).collect(),
    }
}

#[test]
fn tqsl_fake_ends_after_its_time_or_when_ended() {
    let (mut tqsl, passed) = tqsl_at_0();
    tqsl.state.borrow_mut().sign.end = TqslEnd::Exit {
        after_ms: 1000,
        code: 8,
    };
    let command = command(&[]);
    let mut process = tqsl.start(&command).unwrap();
    assert_eq!(process.exit_code(), None);
    passed.0.set(1000);
    assert_eq!(process.exit_code(), Some(8));

    tqsl.state.borrow_mut().sign.end = TqslEnd::NoEnd;
    let mut process = tqsl.start(&command).unwrap();
    passed.0.set(1_000_000);
    assert_eq!(process.exit_code(), None);
    process.end();
    assert!(process.exit_code().is_some());
    assert_eq!(tqsl.state.borrow().ended, 1);

    tqsl.state.borrow_mut().sign.end = TqslEnd::NotFound;
    assert!(tqsl.start(&command).is_err());

    let next = TqslEnd::Exit {
        after_ms: 0,
        code: 1,
    };
    tqsl.state.borrow_mut().sign.next.push_back(next);
    let process = tqsl.start(&command);
    assert_eq!(process.expect("the next run").exit_code(), Some(1));
    assert!(tqsl.start(&command).is_err(), "then as before");
}

/// What a gzip of the tests holds.
fn unpacked(bytes: &[u8]) -> String {
    use std::io::Read;
    let mut text = String::new();
    let mut gzip = flate2::read::MultiGzDecoder::new(bytes);
    gzip.read_to_string(&mut text).expect("a gzip of UTF-8");
    text
}

#[test]
fn tqsl_fake_signs_the_qsos_of_its_file_but_those_left_out() {
    let (mut tqsl, passed) = tqsl_at_0();
    let records = [1, 2].map(|n| record_of(&qso(n)));
    let text = upload_text("20261214 120000", &records);
    let file = tqsl.files.write(&text).unwrap();
    let signs = command(&["-o", "x.tq8", file.to_str().unwrap()]);
    let uploads = command(&["-u", file.to_str().unwrap()]);
    for (left_out, code, calls) in [(0, 0, vec![0, 1]), (1, 9, vec![1]), (2, 8, vec![])] {
        let calls = calls.into_iter().map(|n: usize| &records[n]);
        tqsl.state.borrow_mut().left_out =
            records[..left_out].iter().map(|r| r.call.clone()).collect();
        let mut process = tqsl.start(&signs).unwrap();
        passed.0.set(passed.0.get() + 2000);
        assert_eq!(process.exit_code(), Some(code));
        assert_eq!(process.exit_code(), Some(code), "asked again");
        let read = tqsl.files.read_signed(std::path::Path::new("x.tq8"));
        match code {
            8 => assert!(read.is_err()),
            _ => {
                let contacts: String = calls.map(|r| signed_contact(r, "20m", false)).collect();
                let whole = signed_head(SHACK_CALL) + &contacts;
                assert_eq!(unpacked(&read.unwrap()), whole);
            }
        }
        tqsl.files.0.borrow_mut().signed.clear();
    }
    tqsl.state.borrow_mut().left_out.clear();
    let mut process = tqsl.start(&uploads).unwrap();
    passed.0.set(passed.0.get() + 2000);
    assert_eq!(process.exit_code(), Some(0));
    assert_eq!(tqsl.files.standing(), [file], "an upload leaves none");
}

#[test]
fn signed_file_of_the_tests_is_written_as_tqsl_writes_it() {
    let mut r = record_of(&qso(0));
    r.time_on = "120159".into();
    r.call = "dl1abc".into();
    let contact = "<Rec_Type:8>tCONTACT\n<CALL:6>DL1ABC\n<BAND:3>20M\n<MODE:3>FT8\n\
                   <QSO_DATE:10>2026-12-14\n<QSO_TIME:9>12:01:59Z\n\
                   <SIGNATURE:17>none\nof the tests\n<eor>\n";
    assert_eq!(signed_contact(&r, "20m", false), contact);
    assert!(signed_contact(&r, "20m", true).contains("<QSO_TIME:9>12:01:00Z\n"));
    assert!(signed_head("HB9BLA").ends_with("<Rec_Type:8>tSTATION\n<CALL:6>HB9BLA\n<eor>\n"));
    assert_eq!(unpacked(&gzip(&[b"one ", b"two"])), "one two");
}

#[test]
fn file_for_tqsl_has_twelve_fields_with_their_lengths_in_bytes_and_is_read_back() {
    let mut r = record_of(&qso(0));
    r.prop_mode = Some("ES".into());
    r.sat_name = Some("Zü".into());
    let line = "<call:6>DL1ABC <mode:3>FT8 <qso_date:8>20261214 <time_on:6>120000 <band:3>20m \
                <freq:9>14.075500 <station_callsign:6>HB9BLA <my_gridsquare:4>JN47 \
                <prop_mode:2>ES <sat_name:3>Zü <eor>\n";
    assert_eq!(upload_line(&r), line);
    let text = upload_text("20261214 120000", std::slice::from_ref(&r));
    assert!(text.ends_with(&format!("<eoh>\n{line}")));
    let read = records_for_tqsl(&text);
    assert_eq!(read.len(), 1);
    assert_eq!(upload_line(&read[0]), line);
}

#[test]
fn upload_fake_keeps_the_text_and_a_part_that_stands() {
    let mut upload = Bench::unstarted().upload;
    let path = upload.write("text").unwrap();
    assert_eq!(upload.texts(), ["text"]);
    upload.0.borrow_mut().write = UploadWrite::NotWritten { part: true };
    let part = upload.write("more").unwrap_err().path.unwrap();
    assert_eq!(upload.standing(), [path.clone(), part.clone()]);
    upload.remove(&part).unwrap();
    upload.remove(&path).unwrap();
    assert!(upload.standing().is_empty());
}

/// The fixtures give each QSO of a file a start of its own, so that none is present by another.
#[test]
fn the_qsos_of_the_files_are_further_apart_than_one_qso() {
    assert_eq!(
        (call(1), time(1), DATE.len()),
        ("DL1XYZ".into(), "121000".into(), 8)
    );
    assert_eq!((call(7), time(7)), ("DL7XYZ".into(), "131000".into()));
}
