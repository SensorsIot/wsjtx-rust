//! TC-000-019 'Periods only received, ranked and reported to PSK Reporter': its course, on the
//! assembled program with TestFakes at the OutsideThings and the test's clock. What holds in every
//! course, `common::course` checks at each step. PSK Reporter's collector is a socket of the test.

use std::cell::RefCell;
use std::net::UdpSocket;

use wsjt_rust_bandpicture::reception_report_limits::SEND_SECONDS;
use wsjt_rust_settings::{OperatingMode, SettingChange};

use crate::common::course::{Course, Other};
use crate::common::ipfix::{Heard, Reader};
use crate::common::program::{period_ms, taken, RadioSetup, Start, DIAL_20M_FT4};
use crate::common::TestFolder;

/// PSK Reporter as the shack reaches it.
struct Collector {
    socket: UdpSocket,
    reader: RefCell<Reader>,
    reported: RefCell<Vec<Heard>>,
}

impl Collector {
    fn new() -> Collector {
        let socket = UdpSocket::bind("127.0.0.1:0").expect("a free port");
        socket.set_nonblocking(true).expect("no waiting");
        Collector {
            socket,
            reader: RefCell::default(),
            reported: RefCell::default(),
        }
    }

    /// Every station reported so far, in order.
    fn reported(&self) -> Vec<Heard> {
        let mut datagram = [0; 65_536];
        while let Ok(length) = self.socket.recv(&mut datagram) {
            let heard = self.reader.borrow_mut().read(&datagram[..length]);
            self.reported.borrow_mut().extend(heard);
        }
        self.reported.borrow().clone()
    }

    fn callsigns(&self) -> Vec<String> {
        let reported = self.reported().into_iter();
        reported.map(|heard| heard.callsign).collect()
    }
}

#[track_caller]
fn sets_reports(course: &Course, on: bool) {
    let change = SettingChange::ReceptionReportsSent(on);
    let answer = course.program.save(vec![change]);
    assert!(taken(&answer), "the reports: {answer:?}");
}

// Proves: TC-000-019
#[test]
fn what_is_heard_is_reported_while_the_operator_allows_it_and_what_waits_goes_at_the_switch_off() {
    const FIRST: Other = Other::new("W9XYZ", "EN37", 700.0);
    const SECOND: Other = Other::new("N5KO", "EM12", 1200.0);
    const WAITS: Other = Other::new("K6ABC", "CM87", 1700.0);
    const AFTER: Other = Other::new("W3ABC", "FM19", 2300.0);

    let folder = TestFolder::new();
    let collector = Collector::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    let address = collector.socket.local_addr().expect("its address");
    start.collector = Some(address);
    let course = Course::start(&start, OperatingMode::Ft4);
    let sending = SEND_SECONDS * 1000 + period_ms(OperatingMode::Ft4);

    sets_reports(&course, true);
    course.hears_ranked(&FIRST);
    course.hears_ranked(&SECOND);
    course.run_until("the report", sending, |_| collector.reported().len() == 2);
    for (heard, other) in collector.reported().iter().zip([FIRST, SECOND]) {
        assert_eq!(heard.callsign, other.callsign);
        assert_eq!(heard.grid, other.grid);
        assert_eq!(heard.mode, "FT4");
        let off = heard.frequency_hz as f64 - (DIAL_20M_FT4 + other.hz);
        assert!(off.abs() <= 3.0, "{heard:?} is {off} Hz off");
    }

    course.hears_ranked(&WAITS);
    assert_eq!(collector.reported().len(), 2, "the next report waits");
    sets_reports(&course, false);
    let at_once = period_ms(OperatingMode::Ft4);
    course.run_until("what waited", at_once, |_| collector.reported().len() == 3);
    course.hears_ranked(&AFTER);
    course.run(sending);
    let all = [FIRST, SECOND, WAITS].map(|other| other.callsign);
    assert_eq!(collector.callsigns(), all, "each once, and none after it");
    course.ends();
}
