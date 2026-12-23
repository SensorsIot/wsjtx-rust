//! Tests of the inside of `OwnStation`: the order in which it tells its readers, what counts as a
//! change of its record, and the band a record keeps.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wsjt_rust_settings::WhatRuns;

use super::*;

/// What the station's parts say, and what the station told them, in order.
struct Parts {
    told: RefCell<Vec<String>>,
    records: RefCell<Vec<StationRecord>>,
    slice_live: Cell<bool>,
    rx_offset_hz: Cell<i64>,
    tune_on: Cell<bool>,
    on_air: Cell<bool>,
    tx_offset_hz: Cell<f64>,
    qso_active: Cell<bool>,
    strategies: RefCell<Vec<OperatingStrategy>>,
    kept: RefCell<Option<StationRecord>>,
}

impl Parts {
    fn new() -> Rc<Self> {
        Rc::new(Self {
            told: RefCell::default(),
            records: RefCell::default(),
            slice_live: Cell::new(false),
            rx_offset_hz: Cell::new(1500),
            tune_on: Cell::new(false),
            on_air: Cell::new(false),
            tx_offset_hz: Cell::new(1500.0),
            qso_active: Cell::new(false),
            strategies: RefCell::new(builtin_operating_strategies()),
            kept: RefCell::default(),
        })
    }

    fn take_told(&self) -> Vec<String> {
        self.told.take()
    }
}

struct Fake(Rc<Parts>);

impl ReceiveSeam for Fake {
    fn slice_live(&self) -> bool {
        self.0.slice_live.get()
    }
    fn receive_ready(&self) -> bool {
        self.0.slice_live.get()
    }
    fn rx_offset_hz(&self) -> i64 {
        self.0.rx_offset_hz.get()
    }
}

impl TransmitSeam for Fake {
    fn on_air(&self) -> bool {
        self.0.on_air.get()
    }
    fn tune_on(&self) -> bool {
        self.0.tune_on.get()
    }
    fn tx_offset_hz(&self) -> f64 {
        self.0.tx_offset_hz.get()
    }
}

impl StationQsoSeam for Fake {
    fn qso_active(&self) -> bool {
        self.0.qso_active.get()
    }
    fn started(&self) -> bool {
        false
    }
    fn halt_qso(&mut self) {
        self.0.qso_active.set(false);
        self.0.told.borrow_mut().push("haltQSO".to_owned());
    }
}

impl StationSettingsSeam for Fake {
    fn operating_strategies(&self) -> Vec<OperatingStrategy> {
        self.0.strategies.borrow().clone()
    }
    fn selected_contest(&self) -> Option<Contest> {
        None
    }
    fn station_record(&self, _letter: StationLetter) -> Option<StationRecord> {
        self.0.kept.borrow().clone()
    }
    fn retain_tx_power(&self) -> bool {
        false
    }
    fn retain_propagation_mode(&self) -> bool {
        true
    }
    fn update_station_record(&mut self, record: StationRecord) {
        self.0.told.borrow_mut().push("record".to_owned());
        self.0.records.borrow_mut().push(record);
    }
}

impl StationReadersSeam for Fake {
    fn changed(&mut self, value: StationValue) {
        self.0.told.borrow_mut().push(format!("{value:?}"));
    }
    fn transmit_allowed(&mut self, transmit_allowed: bool) {
        self.0
            .told
            .borrow_mut()
            .push(format!("allowed {transmit_allowed}"));
    }
}

fn station(parts: &Rc<Parts>) -> OwnStation {
    let fake = || Box::new(Fake(Rc::clone(parts)));
    OwnStation::new(
        StationLetter::B,
        StationSeams {
            receive: fake(),
            transmit: fake(),
            qso: fake(),
            settings: fake(),
            readers: fake(),
        },
    )
}

#[test]
fn a_record_sent_before_the_twin_gives_a_band_keeps_the_kept_band() {
    let parts = Parts::new();
    let mut kept = first_record(StationLetter::B, &builtin_operating_strategies());
    kept.band = Some("40m".to_owned());
    kept.tx_power = Some("100".to_owned());
    kept.propagation_mode = Some("TR".to_owned());
    *parts.kept.borrow_mut() = Some(kept);
    let mut station = station(&parts);
    assert_eq!(station.band(), None);
    assert_eq!(station.tx_power(), None);
    assert_eq!(station.propagation_mode(), Some("TR"));
    parts.rx_offset_hz.set(900);
    station.run();
    station.band_changed(Some("20m".to_owned()));
    station.band_changed(None);
    parts.rx_offset_hz.set(901);
    station.run();
    let bands: Vec<_> = parts
        .records
        .borrow()
        .iter()
        .map(|record| record.band.clone().unwrap())
        .collect();
    assert_eq!(bands, ["40m", "20m", "20m"]);
}

#[test]
fn without_a_record_the_twins_first_band_sends_none_and_the_next_does() {
    let parts = Parts::new();
    let mut station = station(&parts);
    station.run();
    station.band_changed(Some("20m".to_owned()));
    assert!(
        parts.records.borrow().is_empty(),
        "the band taken up at the start"
    );
    station.band_changed(Some("40m".to_owned()));
    let bands: Vec<_> = parts
        .records
        .borrow()
        .iter()
        .map(|record| record.band.clone())
        .collect();
    assert_eq!(bands, [Some("40m".to_owned())]);
}

#[test]
fn starting_and_a_changed_key_send_no_record() {
    let parts = Parts::new();
    parts.tx_offset_hz.set(1720.4);
    let mut station = station(&parts);
    station.run();
    parts.strategies.borrow_mut()[0].auto_keys.cq_calls = 9;
    station.settings_changed();
    assert_eq!(station.selected_strategy().auto_keys.cq_calls, 9);
    assert_eq!(parts.take_told(), ["SelectedStrategy"]);
    parts.tx_offset_hz.set(1720.0);
    station.run();
    assert!(parts.records.borrow().is_empty());
}

#[test]
fn one_call_goes_from_startup_to_transmit_and_one_halt_back() {
    let parts = Parts::new();
    let mut station = station(&parts);
    parts.slice_live.set(true);
    parts.qso_active.set(true);
    station.run();
    assert_eq!(station.life(), StationLife::Transmit);
    assert_eq!(parts.take_told(), ["allowed true", "TransmitCondition"]);
    station.emergency_halt(HaltCause::SwrFault);
    assert_eq!(station.life(), StationLife::Receive);
    assert_eq!(
        parts.take_told(),
        [
            "allowed false",
            "haltQSO",
            "EmergencyHaltCause",
            "TransmitCondition"
        ]
    );
}

#[test]
fn a_slice_gone_halts_once_and_the_station_says_shutdown_last() {
    let parts = Parts::new();
    let mut station = station(&parts);
    parts.slice_live.set(true);
    station.run();
    parts.slice_live.set(false);
    station.run();
    station.run();
    assert_eq!(
        parts.take_told(),
        [
            "TransmitCondition",
            "allowed false",
            "haltQSO",
            "TransmitCondition"
        ]
    );
    parts.rx_offset_hz.set(700);
    station.shut_down_station();
    station.shut_down_station();
    station.emergency_halt(HaltCause::OperatorAsked);
    station.set_auto(SetAuto { on: true });
    assert_eq!(
        parts.take_told(),
        ["allowed false", "haltQSO", "record", "InShutdown"]
    );
}

#[test]
fn the_refusal_names_the_first_that_runs() {
    let parts = Parts::new();
    let mut station = station(&parts);
    parts.slice_live.set(true);
    parts.on_air.set(true);
    let ft4 = SetOperatingMode {
        operating_mode: OperatingMode::Ft4,
    };
    let refused = |station: &mut OwnStation| {
        station
            .set_operating_mode(ft4)
            .map_err(|refusal| refusal.what_runs)
    };
    assert_eq!(refused(&mut station), Err(WhatRuns::Transmission));
    parts.tune_on.set(true);
    assert_eq!(refused(&mut station), Err(WhatRuns::Tune));
    parts.qso_active.set(true);
    assert_eq!(refused(&mut station), Err(WhatRuns::Qso));
    station.set_auto(SetAuto { on: true });
    assert_eq!(refused(&mut station), Err(WhatRuns::Auto));
    assert_eq!(station.operating_mode(), OperatingMode::Ft8);
}
