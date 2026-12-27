//! The real ShackLog of the courses, its file in the folder of the test, with what stands around it:
//! no external log and no TQSL.

use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use wsjt_rust_shacklog as sl;
use wsjt_rust_shacktime::ShackTime;

use crate::folder::TestFolder;
use crate::real::RealSettings;
use crate::real_port::RealSettingsPort;

#[derive(Clone)]
struct Around;

impl sl::StationReportsSeam for Around {
    fn station_statuses(&self) -> Vec<wsjt_rust_bandpicture::StationStatus> {
        Vec::new()
    }
}

impl sl::PassedTimeSeam for Around {
    fn read(&self) -> sl::PassedTimeMs {
        sl::PassedTimeMs(1_000_000)
    }
}

impl sl::ControlsSeam for Around {
    fn log_again_answer(&mut self, _: sl::LogAgainAnswer) {}
    fn qso_kept(&mut self, _: sl::QSOKept) {}
}

impl sl::ShackUISeam for Around {
    fn cabrillo_file(&mut self, _: sl::CabrilloFile) {}
    fn cabrillo_refused(&mut self, _: sl::CabrilloRefused) {}
    fn adif_file(&mut self, _: sl::ADIFFile) {}
    fn import_result(&mut self, _: sl::ImportResult) {}
    fn import_refused(&mut self, _: sl::ImportRefused) {}
}

impl sl::ReadersSeam for Around {
    fn changed(&mut self, _: sl::ShackLogValue) {}
}

impl sl::UdpSeam for Around {
    fn open(&mut self, _: &sl::LinkOpening) -> Box<dyn sl::UdpOpening> {
        panic!("the settings of the courses have no UDPTarget");
    }
}

impl sl::TqslSeam for Around {
    fn start(&mut self, _: &sl::TqslCommand) -> io::Result<Box<dyn sl::TqslProcess>> {
        Err(io::ErrorKind::NotFound.into())
    }
}

impl sl::UploadFileSeam for Around {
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

impl sl::RandomSeam for Around {
    fn random_u32(&mut self) -> u32 {
        0x0123_4567
    }
}

pub fn shack_log(
    shack_time: &Rc<RefCell<ShackTime>>,
    settings: &Rc<RealSettings>,
    folder: &TestFolder,
) -> sl::ShackLog {
    sl::ShackLog::new(sl::ShackLogSeams {
        settings: Box::new(RealSettingsPort(settings.clone())),
        station_reports: Box::new(Around),
        shack_time: Box::new(shack_time.clone()),
        passed_time: Box::new(Around),
        controls: Box::new(Around),
        shack_ui: Box::new(Around),
        readers: Box::new(Around),
        store: Box::new(sl::LogFolder::new(folder.path().to_path_buf())),
        udp: Box::new(Around),
        tqsl: Box::new(Around),
        upload_file: Box::new(Around),
        random: Box::new(Around),
        program_version: "1.2.3".into(),
    })
}
