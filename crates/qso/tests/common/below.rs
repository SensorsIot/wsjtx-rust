//! The real Receive and the real ShackLog below the QSO, each with what stands around it: a radio
//! without audio, no external log, no TQSL.

use std::cell::{Cell, RefCell};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use wsjt_rust_receive as rx;
use wsjt_rust_settings::{Activity, OperatingMode};
use wsjt_rust_shacklog as sl;
use wsjt_rust_shacktime as sh;

use super::folder::TestFolder;
use super::real::{RealSettings, RealSettingsPort};
use super::{SharedMs, Values};

// ---------------------------------------------------------------------------------------------
// Receive.

/// The shack as the real Receive sees it.
#[derive(Clone)]
struct AroundReceive {
    shack_time: Rc<RefCell<sh::ShackTime>>,
    settings: Rc<RealSettings>,
    values: Rc<RefCell<Values>>,
    context: Rc<RefCell<rx::APrioriContext>>,
    passed: SharedMs,
}

impl rx::ShackTimeSeam for AroundReceive {
    fn read(&self) -> rx::ShackTimeReading {
        let values = self.shack_time.borrow().read_receive_shack_time();
        rx::ShackTimeReading {
            current_time: rx::CurrentTimeMs(values.current_time.0),
            clock_correction: rx::ClockCorrectionMs(values.clock_correction.0),
        }
    }
    fn band_timing(&mut self, _: rx::BandTiming) {}
    fn clock_correction_request(&mut self, _: rx::ClockCorrectionRequest) {}
}

impl rx::SliceAudioSeam for AroundReceive {
    fn audio_ready(&self) -> bool {
        false
    }
    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        self.values.borrow().dial_hz
    }
}

impl rx::SettingsSeam for AroundReceive {
    fn callsign(&self) -> String {
        self.settings.values(|v| v.callsign.clone())
    }
    fn enable_ap(&self) -> bool {
        false
    }
    fn decode_depth(&self) -> rx::DecodeDepth {
        rx::DecodeDepth::Fast
    }
    fn flatten(&self) -> bool {
        false
    }
}

impl rx::StationSeam for AroundReceive {
    fn operating_mode(&self) -> rx::OperatingMode {
        match self.values.borrow().mode {
            OperatingMode::Ft8 => rx::OperatingMode::Ft8,
            OperatingMode::Ft4 => rx::OperatingMode::Ft4,
        }
    }
    fn activity_in_force(&self) -> rx::Activity {
        match self.values.borrow().activity {
            Activity::None => rx::Activity::None,
            Activity::NaVhf => rx::Activity::NaVhf,
            Activity::EuVhf => rx::Activity::EuVhf,
            Activity::WwDigi => rx::Activity::WwDigi,
            Activity::ArrlDigi => rx::Activity::ArrlDigi,
            Activity::FieldDay => rx::Activity::FieldDay,
            Activity::Rtty => rx::Activity::Rtty,
            Activity::Hound => rx::Activity::Hound,
        }
    }
    fn transmit_allowed(&self) -> bool {
        false
    }
    fn auto_on(&self) -> bool {
        self.values.borrow().auto_on
    }
    fn own_parity(&self) -> rx::PeriodParity {
        self.values.borrow().own_parity
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.values.borrow().last_transmission_start_ms
    }
    fn tx_offset_hz(&self) -> f64 {
        self.values.borrow().tx_offset_hz
    }
    fn on_air(&self) -> bool {
        false
    }
    fn latest_start_pct(&self) -> i64 {
        60
    }
}

impl rx::QsoSeam for AroundReceive {
    fn a_priori_context(&self) -> rx::APrioriContext {
        self.context.borrow().clone()
    }
}

impl rx::BandPictureSeam for AroundReceive {
    fn receive_ready_changed(&mut self, _: bool) {}
    fn decoder_run_in_work_changed(&mut self, _: bool) {}
    fn new_source(&mut self, _: rx::NewSource) {}
    fn decoded_message(&mut self, _: rx::DecodedMessage) {}
    fn period_decoded(&mut self, _: rx::PeriodDecoded) {}
}

impl rx::WaterfallSeam for AroundReceive {
    fn spectrum_row(&mut self, _: rx::SpectrumRow) {}
    fn detailed_spectrum_row(&mut self, _: rx::DetailedSpectrumRow) {}
}

impl rx::PassedTimeSeam for AroundReceive {
    fn read(&self) -> rx::PassedTimeMs {
        rx::PassedTimeMs(self.passed.get())
    }
}

/// The real Receive of the station; it reads the QSO's aPrioriContext from `context`.
pub fn receive(
    shack_time: &Rc<RefCell<sh::ShackTime>>,
    settings: &Rc<RealSettings>,
    values: &Rc<RefCell<Values>>,
    context: &Rc<RefCell<rx::APrioriContext>>,
    passed: &SharedMs,
) -> rx::Receive {
    let around = AroundReceive {
        shack_time: shack_time.clone(),
        settings: settings.clone(),
        values: values.clone(),
        context: context.clone(),
        passed: passed.clone(),
    };
    let seams = rx::ReceiveSeams {
        slice_audio: Box::new(around.clone()),
        shack_time: Box::new(around.clone()),
        settings: Box::new(around.clone()),
        station: Box::new(around.clone()),
        qso: Box::new(around.clone()),
        band_picture: Box::new(around.clone()),
        waterfall: Box::new(around.clone()),
        passed_time: Box::new(around),
        decoder_pace: Arc::new(rx::OperatingSystemDecoderPace),
    };
    rx::Receive::new(seams, None)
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

impl sl::ShackSeam for AroundLog {
    fn auto_on_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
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
        shack: Box::new(around.clone()),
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
