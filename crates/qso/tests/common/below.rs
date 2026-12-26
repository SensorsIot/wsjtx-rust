//! The real Receive and the real ShackLog below the QSO, each with what stands around it: a radio
//! without audio, no external log, no TQSL.

use std::cell::{Cell, RefCell};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use wsjt_rust_receive as rx;
use wsjt_rust_settings::{Activity, OperatingMode};
use wsjt_rust_shacklog as sl;
use wsjt_rust_shacktime as sh;

use super::around_receive::{self, StationNow};
use super::folder::TestFolder;
use super::real::RealSettings;
use super::real_port::RealSettingsPort;
use super::{SharedMs, Values};

// ---------------------------------------------------------------------------------------------
// Receive.

/// The real Receive of the station; it reads the QSO's aPrioriContext from `context`.
pub fn receive(
    shack_time: &Rc<RefCell<sh::ShackTime>>,
    settings: &Rc<RealSettings>,
    values: &Rc<RefCell<Values>>,
    context: &Rc<RefCell<rx::APrioriContext>>,
    passed: &SharedMs,
) -> rx::Receive {
    let (settings, values) = (settings.clone(), values.clone());
    let (context, passed) = (context.clone(), passed.clone());
    let station = move || {
        let values = values.borrow();
        StationNow {
            callsign: settings.values(|v| v.callsign.clone()),
            operating_mode: match values.mode {
                OperatingMode::Ft8 => rx::OperatingMode::Ft8,
                OperatingMode::Ft4 => rx::OperatingMode::Ft4,
            },
            activity_in_force: match values.activity {
                Activity::None => rx::Activity::None,
                Activity::NaVhf => rx::Activity::NaVhf,
                Activity::EuVhf => rx::Activity::EuVhf,
                Activity::WwDigi => rx::Activity::WwDigi,
                Activity::ArrlDigi => rx::Activity::ArrlDigi,
                Activity::FieldDay => rx::Activity::FieldDay,
                Activity::Rtty => rx::Activity::Rtty,
                Activity::Hound => rx::Activity::Hound,
            },
            transmit_allowed: false,
            auto_on: values.auto_on,
            own_parity: values.own_parity,
            last_transmission_start_ms: values.last_transmission_start_ms,
            tx_offset_hz: values.tx_offset_hz,
            dial_frequency_hz: values.dial_hz,
            latest_start_pct: 60,
            a_priori_context: context.borrow().clone(),
        }
    };
    around_receive::receive(shack_time, move || passed.get(), station)
}

// ---------------------------------------------------------------------------------------------
// The shack log.

/// What the shack log says of the QSOs it was given.
#[derive(Default)]
pub struct Said {
    /// The contact ids of its QSOKepts.
    pub kept: RefCell<Vec<String>>,
}

#[derive(Clone)]
struct AroundLog {
    said: Rc<Said>,
    passed: Rc<Cell<i64>>,
}

impl sl::StationReportsSeam for AroundLog {
    fn station_statuses(&self) -> Vec<wsjt_rust_bandpicture::StationStatus> {
        Vec::new()
    }
}

impl sl::PassedTimeSeam for AroundLog {
    fn read(&self) -> sl::PassedTimeMs {
        sl::PassedTimeMs(self.passed.get())
    }
}

impl sl::ControlsSeam for AroundLog {
    fn log_again_answer(&mut self, _: sl::LogAgainAnswer) {}
    fn qso_kept(&mut self, qso_kept: sl::QSOKept) {
        let mut kept = self.said.kept.borrow_mut();
        kept.push(qso_kept.qso.contact_id);
    }
}

impl sl::ShackUISeam for AroundLog {
    fn cabrillo_file(&mut self, _: sl::CabrilloFile) {}
    fn cabrillo_refused(&mut self, _: sl::CabrilloRefused) {}
    fn adif_file(&mut self, _: sl::ADIFFile) {}
    fn import_result(&mut self, _: sl::ImportResult) {}
    fn import_refused(&mut self, _: sl::ImportRefused) {}
}

impl sl::ReadersSeam for AroundLog {
    fn changed(&mut self, _: sl::ShackLogValue) {}
}

impl sl::UdpSeam for AroundLog {
    fn open(&mut self, _: &sl::LinkOpening) -> Box<dyn sl::UdpOpening> {
        panic!("the settings of these tests have no UDPTarget");
    }
}

impl sl::TqslSeam for AroundLog {
    fn start(&mut self, _: &sl::TqslCommand) -> io::Result<Box<dyn sl::TqslProcess>> {
        Err(io::ErrorKind::NotFound.into())
    }
}

impl sl::UploadFileSeam for AroundLog {
    fn write(&mut self, _: &str) -> Result<PathBuf, sl::FileNotWritten> {
        Err(sl::FileNotWritten {
            path: None,
            error: io::ErrorKind::PermissionDenied.into(),
        })
    }
    fn remove(&mut self, _: &Path) -> io::Result<()> {
        Ok(())
    }
}

impl sl::RandomSeam for AroundLog {
    fn random_u32(&mut self) -> u32 {
        0x0123_4567
    }
}

/// The real ShackLog of the shack, its file in the folder of the test.
pub fn shack_log(
    shack_time: &Rc<RefCell<sh::ShackTime>>,
    settings: &Rc<RealSettings>,
    folder: &TestFolder,
    said: &Rc<Said>,
) -> sl::ShackLog {
    let around = AroundLog {
        said: said.clone(),
        passed: Rc::new(Cell::new(1_000_000)),
    };
    sl::ShackLog::new(sl::ShackLogSeams {
        settings: Box::new(RealSettingsPort(settings.clone())),
        station_reports: Box::new(around.clone()),
        shack_time: Box::new(shack_time.clone()),
        passed_time: Box::new(around.clone()),
        controls: Box::new(around.clone()),
        shack_ui: Box::new(around.clone()),
        readers: Box::new(around.clone()),
        store: Box::new(sl::LogFolder::new(folder.path().to_path_buf())),
        udp: Box::new(around.clone()),
        tqsl: Box::new(around.clone()),
        upload_file: Box::new(around.clone()),
        random: Box::new(around),
        program_version: "1.2.3".into(),
    })
}
