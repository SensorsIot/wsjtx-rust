//! TC-000-009 'An ADIF file taken into the shack log' (FR-034), its run logSize
//! undisturbedRecords: the assembled program receives at two stations while it takes the log.
//!
//! The clock goes on with the PC's time here, whatever the threads of the shack do: a thread that
//! the log keeps from its work falls behind, as in use. A second program receives the same periods
//! at the same moments and takes no log. A period counts as disturbed only where the second
//! program received it better, so that a slow PC, or other work of the PC meanwhile, meets both
//! and fails nothing. The test stands alone in its binary, so that no other test of the crate
//! loads the PC meanwhile.

#[path = "../common/mod.rs"]
mod common;

use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use common::program::{RadioSetup, Start, TestProgram, PERIOD_MS};
use common::{signal, TestClock, TestFolder, T0};
use wsjt_rust_ranking::WorkedBeforeResult;
use wsjt_rust_settings::{OperatingMode, StationLetter};
use wsjt_rust_shack::{UiAct, UiChange};
use wsjt_rust_shacklog::{ImportResult, LogImport};
use wsjt_rust_ui::{ActAnswer, AnswerItem, ShackAct, StationItem};

const STATIONS: [StationLetter; 2] = [StationLetter::A, StationLetter::B];

/// The periods the band has signals for; the imports end long before.
const PERIODS_ON_THE_BAND: i64 = 24;

/// A CQ of a station whose QSO on 20m in FT8 stands in the file, as call(0).
const CQ_OF_THE_FILE: &str = "CQ DL0AAA JO62";

/// 'FR-034'::undisturbedRecords.
fn undisturbed_records() -> usize {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/sysml/needs/Needs.sysml"
    );
    let text = std::fs::read_to_string(path).expect("the needs of the SysmlModel");
    let (_, value) = text
        .split_once("attribute undisturbedRecords : Integer = ")
        .expect("undisturbedRecords");
    let (value, _) = value.split_once(';').expect("the end of the value");
    value.trim().parse().expect("an Integer")
}

/// A callsign for each number, no two the same.
fn call(n: usize) -> String {
    let letter = |place: usize| (b'A' + (n / 26_usize.pow(place as u32) % 26) as u8) as char;
    format!(
        "DL{}{}{}{}",
        n / 26_usize.pow(3),
        letter(2),
        letter(1),
        letter(0)
    )
}

/// The file of another log program with this many QSOs, each with this field more.
fn log_of(records: usize, more: &str) -> Vec<u8> {
    let mut file = String::from("A large log\n<adif_ver:5>3.1.4 <programid:9>OTHER LOG\n<eoh>\n");
    for n in 0..records {
        let (hour, minute, second) = (n / 3600 % 24, n / 60 % 60, n % 60);
        file.push_str(&format!(
            "<call:6>{} <qso_date:8>20200314 <time_on:6>{hour:02}{minute:02}{second:02} \
             <band:3>20m <mode:3>FT8 <freq:6>14.074 <gridsquare:4>JO62 <rst_sent:3>-10 \
             <rst_rcvd:3>-12 <name:6>Jürgen <country:7>Germany <notes:3>tnx{more} <eor>\n",
            call(n)
        ));
    }
    file.into_bytes()
}

/// What a station gave for a period: its messages in the order of their texts, and whether it was
/// decoded too late.
#[derive(Debug, Clone, PartialEq)]
struct Received {
    messages: Vec<String>,
    late: bool,
}

/// The last whole list of the station for the period; none while the period is not decoded.
fn received(
    program: &TestProgram,
    station: StationLetter,
    period_start_ms: i64,
) -> Option<Received> {
    program.shown().iter().rev().find_map(|change| {
        let UiChange::StationItem(at, sourced) = &**change else {
            return None;
        };
        let StationItem::RankedList(list) = &sourced.item else {
            return None;
        };
        let decoded = &list.period_decoded;
        if *at != station || decoded.period_start_ms != period_start_ms || !decoded.complete {
            return None;
        }
        let mut messages: Vec<String> = list
            .ranked_messages
            .iter()
            .map(|r| r.decoded_message.content.clone())
            .collect();
        messages.sort();
        Some(Received {
            messages,
            late: decoded.decoded_late,
        })
    })
}

/// Whether the station counts the QSO of the file as worked before, in a list of these periods.
fn counts_as_worked(program: &TestProgram, station: StationLetter, periods: &[i64]) -> bool {
    program.shown().iter().any(|change| {
        let UiChange::StationItem(at, sourced) = &**change else {
            return false;
        };
        let StationItem::RankedList(list) = &sourced.item else {
            return false;
        };
        *at == station
            && periods.contains(&list.period_decoded.period_start_ms)
            && list.ranked_messages.iter().any(|r| {
                r.decoded_message.content == CQ_OF_THE_FILE
                    && r.callsign_standing
                        == Some(WorkedBeforeResult::WorkedThisBandAndOperatingMode)
            })
    })
}

/// A program with two stations active, by this clock.
fn receiving(folder: &TestFolder, clock: &TestClock) -> TestProgram {
    let start = Start::in_folder(folder, RadioSetup::Flex(2));
    let program = TestProgram::start_at(&start, clock.clone());
    program.wait_in_service();
    program.name_radio();
    program.wait_stations_active();
    program
}

/// The clock goes on as the PC's time does until `over`.
fn at_the_pcs_pace(clock: &TestClock, mut over: impl FnMut() -> bool) {
    let mut stepped = Instant::now();
    while !over() {
        thread::sleep(Duration::from_millis(10));
        let ms = stepped.elapsed().as_millis() as u64;
        clock.step(ms as i64);
        stepped += Duration::from_millis(ms);
    }
}

fn until(clock: &TestClock, at_ms: i64) {
    at_the_pcs_pace(clock, || clock.now() >= at_ms);
}

/// The import of the file from this moment on; its result, at the PC's pace.
#[track_caller]
fn import(program: &TestProgram, file: Vec<u8>, from_ms: i64, limit_ms: i64) -> ImportResult {
    let clock = &program.clock;
    until(clock, from_ms);
    let act = UiAct::Shack(ShackAct::LogImport(LogImport { file }));
    let answered: Receiver<ActAnswer> = program.act_later(act);
    let mut answer = None;
    at_the_pcs_pace(clock, || {
        assert!(clock.now() < limit_ms, "the import does not end");
        match answered.try_recv() {
            Ok(a) => answer = Some(a),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => panic!("the act was dropped"),
        }
        answer.is_some()
    });
    match answer {
        Some(ActAnswer::Item(item)) => match *item {
            AnswerItem::ImportResult(result) => result,
            other => panic!("an ImportResult: {other:?}"),
        },
        other => panic!("an ImportResult: {other:?}"),
    }
}

/// First the log comes new, then once more with a confirmation of each QSO.
// Factor: logSize=undisturbedRecords
// Proves: TC-000-009-P
#[test]
fn every_period_is_received_as_without_it_while_the_shack_takes_a_large_log() {
    let records = undisturbed_records();
    let new = log_of(records, "");
    let confirming = log_of(records, " <lotw_qsl_rcvd:1>Y");
    let (folder, other_folder) = (TestFolder::new(), TestFolder::new());
    let clock = TestClock::at(T0);
    let mut without = receiving(&other_folder, &clock);
    let mut program = receiving(&folder, &clock);

    // A moment at the PC's pace, so that both programs have caught up with the clock.
    let first = program.period_start() + 2 * PERIOD_MS;
    let limit = first + PERIODS_ON_THE_BAND * PERIOD_MS;
    let on_the_band = [
        (CQ_OF_THE_FILE, 700.0),
        ("CQ W9XYZ EN37", 1200.0),
        ("K9AN VE3NEA FN03", 1700.0),
        ("G4ABC JA1XYZ -12", 2200.0),
    ];
    let mut contents = on_the_band.map(|(text, _)| text.to_owned());
    contents.sort();
    let signals = on_the_band.map(|(text, hz)| signal::signal(text, hz).snr(-5.0));
    for n in 0..PERIODS_ON_THE_BAND {
        let at = first + n * PERIOD_MS;
        for band in [&program.band, &without.band] {
            band.put(at, OperatingMode::Ft8, &signals);
        }
    }

    let taken = import(&program, new, first + PERIOD_MS / 2, limit);
    assert_eq!((taken.added, taken.present), (records, 0));
    assert_eq!(taken.faults, []);
    // The second begins shortly before the end of a period, when that is decoded.
    let next = program.period_start() + 2 * PERIOD_MS - 2000;
    let taken = import(&program, confirming, next, limit);
    assert_eq!((taken.added, taken.present), (0, records));
    assert_eq!(taken.confirmed, records);
    // The period in which it ended, and one after it, each until the next has gone.
    let last = program.period_start() + PERIOD_MS;
    until(&clock, last + 2 * PERIOD_MS);

    let periods: Vec<i64> = (0..)
        .map(|n| first + n * PERIOD_MS)
        .take_while(|period| *period <= last)
        .collect();
    let mut compared = 0;
    let mut disturbed = Vec::new();
    for station in STATIONS {
        for (at, period) in periods.iter().enumerate() {
            // A period the PC was too slow for without the import says nothing about the import.
            let whole = match received(&without, station, *period) {
                Some(whole) if !whole.late => whole,
                _ => continue,
            };
            assert_eq!(whole.messages, contents, "without the import");
            compared += 1;
            let with = received(&program, station, *period);
            if with.as_ref() != Some(&whole) {
                disturbed.push(format!("{station:?}, period {}: {with:?}", at + 1));
            }
        }
        assert!(!counts_as_worked(&without, station, &periods));
        assert!(
            counts_as_worked(&program, station, &[last - PERIOD_MS, last]),
            "{station:?} counts the QSOs of the log"
        );
    }
    assert!(
        disturbed.is_empty(),
        "received whole and in time without the import, but with it (none: left undecoded): \
         {disturbed:#?}"
    );
    assert!(
        compared > 0,
        "inconclusive: the PC decoded no period in time even without the import"
    );
    program.close();
    without.close();
}

#[test]
fn the_large_log_has_as_many_qsos_each_with_its_own_callsign() {
    assert_eq!((call(0).as_str(), call(27).as_str()), ("DL0AAA", "DL0ABB"));
    let last = undisturbed_records() - 1;
    assert_eq!(call(last).len(), 6);
    let file = String::from_utf8(log_of(3, " <x:1>y")).expect("UTF-8");
    assert_eq!(file.matches(" <x:1>y <eor>\n").count(), 3);
    assert!(file.contains("<call:6>DL0AAC <qso_date:8>20200314 <time_on:6>000002 "));
}
