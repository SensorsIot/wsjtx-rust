//! The real Receive on a radio whose slice gives no audio, for the tests of the parts beside it:
//! they need its table of hashed callsigns and its free slots, not its decoding. What the
//! OwnStation has comes from the test, read anew at each call; nobody reads what Receive gives.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use wsjt_rust_receive as rx;
use wsjt_rust_shacktime as sh;

/// What Receive reads of the OwnStation, of the settings and of the QSO.
pub struct StationNow {
    pub callsign: String,
    pub operating_mode: rx::OperatingMode,
    pub activity_in_force: rx::Activity,
    pub transmit_allowed: bool,
    pub auto_on: bool,
    pub own_parity: rx::PeriodParity,
    pub last_transmission_start_ms: Option<i64>,
    pub tx_offset_hz: f64,
    pub dial_frequency_hz: Option<f64>,
    pub latest_start_pct: i64,
    pub a_priori_context: rx::APrioriContext,
}

#[derive(Clone)]
struct AroundReceive {
    shack_time: Rc<RefCell<sh::ShackTime>>,
    passed_ms: Rc<dyn Fn() -> i64>,
    own_station: Rc<dyn Fn() -> StationNow>,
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
        (self.own_station)().dial_frequency_hz
    }
}

impl rx::SettingsSeam for AroundReceive {
    fn callsign(&self) -> String {
        (self.own_station)().callsign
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
        (self.own_station)().operating_mode
    }
    fn activity_in_force(&self) -> rx::Activity {
        (self.own_station)().activity_in_force
    }
    fn transmit_allowed(&self) -> bool {
        (self.own_station)().transmit_allowed
    }
    fn auto_on(&self) -> bool {
        (self.own_station)().auto_on
    }
    fn own_parity(&self) -> rx::PeriodParity {
        (self.own_station)().own_parity
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        (self.own_station)().last_transmission_start_ms
    }
    fn tx_offset_hz(&self) -> f64 {
        (self.own_station)().tx_offset_hz
    }
    fn on_air(&self) -> bool {
        false
    }
    fn latest_start_pct(&self) -> i64 {
        (self.own_station)().latest_start_pct
    }
}

impl rx::QsoSeam for AroundReceive {
    fn a_priori_context(&self) -> rx::APrioriContext {
        (self.own_station)().a_priori_context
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
        rx::PassedTimeMs((self.passed_ms)())
    }
}

/// The real Receive of the OwnStation.
pub fn receive(
    shack_time: &Rc<RefCell<sh::ShackTime>>,
    passed_ms: impl Fn() -> i64 + 'static,
    own_station: impl Fn() -> StationNow + 'static,
) -> rx::Receive {
    let around = AroundReceive {
        shack_time: shack_time.clone(),
        passed_ms: Rc::new(passed_ms),
        own_station: Rc::new(own_station),
    };
    let seams = rx::ReceiveSeams {
        slice_audio: Box::new(around.clone()),
        shack_time: Box::new(around.clone()),
        settings: Box::new(around.clone()),
        own_station: Box::new(around.clone()),
        qso: Box::new(around.clone()),
        band_picture: Box::new(around.clone()),
        waterfall: Box::new(around.clone()),
        passed_time: Box::new(around),
        decoder_pace: Arc::new(rx::OperatingSystemDecoderPace),
    };
    rx::Receive::new(seams, None)
}
