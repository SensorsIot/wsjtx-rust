use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wsjt_rust_shacktime::{CurrentTimeMs, TxBeginValues};

use super::*;

#[derive(Debug, Clone, PartialEq)]
enum Out {
    Need(Option<TransmitterNeed>),
    Request(RequestTransmitter),
    Release { at_halt: bool },
    Waveform { length: usize, skip: usize },
    Tone(f64),
    HaltAudio,
    Started(Message),
    Sent(Message),
    Packed(String),
}

#[derive(Clone)]
struct World {
    shack_ms: Rc<Cell<i64>>,
    passed_ms: Rc<Cell<i64>>,
    synchronized: Rc<Cell<bool>>,
    out: Rc<RefCell<Vec<Out>>>,
}

impl ShackTimeSeam for World {
    fn read(&self) -> TxBeginValues {
        TxBeginValues {
            current_time: CurrentTimeMs(self.shack_ms.get()),
            time_condition: if self.synchronized.get() {
                ShackTimeCondition::Synchronized
            } else {
                ShackTimeCondition::Unsynchronized
            },
        }
    }
}

impl PassedTimeSeam for World {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.passed_ms.get())
    }
}

impl QsoSeam for World {
    fn transmission_started(&mut self, started: TransmissionStarted) {
        self.give(Out::Started(started.sent_message));
    }
}

impl ReceiveSeam for World {
    fn packed_text(&mut self, packed_text: PackedText) {
        self.give(Out::Packed(packed_text.text));
    }
}

impl RxFrequencySeam for World {
    fn sent_message(&mut self, sent_message: Message) {
        self.give(Out::Sent(sent_message));
    }
}

impl TransmitterTwinSeam for World {
    fn transmitter_need_changed(&mut self, transmitter_need: Option<TransmitterNeed>) {
        self.give(Out::Need(transmitter_need));
    }
    fn request_transmitter(&mut self, request_transmitter: RequestTransmitter) {
        self.give(Out::Request(request_transmitter));
    }
    fn release_transmitter(&mut self, release: ReleaseTransmitter) {
        self.give(Out::Release {
            at_halt: release.at_halt,
        });
    }
    fn waveform(&mut self, waveform: Waveform) {
        self.give(Out::Waveform {
            length: waveform.samples.len(),
            skip: waveform.skip_samples,
        });
    }
    fn tone(&mut self, tone: Tone) {
        self.give(Out::Tone(tone.played_frequency_hz));
    }
    fn halt_audio(&mut self, _halt_audio: HaltAudio) {
        self.give(Out::HaltAudio);
    }
}

impl World {
    fn give(&self, out: Out) {
        self.out.borrow_mut().push(out);
    }

    /// What transmit has given since the last call.
    fn taken(&self) -> Vec<Out> {
        self.out.take()
    }

    fn pass(&self, ms: i64) {
        self.shack_ms.set(self.shack_ms.get() + ms);
        self.passed_ms.set(self.passed_ms.get() + ms);
    }
}

/// A Transmit in the even period that starts at 0, with a live slice and transmitting allowed.
fn transmit(mode: OperatingMode) -> (Transmit, World) {
    let world = World {
        shack_ms: Rc::new(Cell::new(0)),
        passed_ms: Rc::new(Cell::new(777)),
        synchronized: Rc::new(Cell::new(true)),
        out: Rc::default(),
    };
    let seams = TransmitSeams {
        shack_time: Box::new(world.clone()),
        passed_time: Box::new(world.clone()),
        qso: Box::new(world.clone()),
        receive: Box::new(world.clone()),
        transmitter_twin: Box::new(world.clone()),
        rx_frequency: Box::new(world.clone()),
    };
    let mut part = Transmit::new(seams, mode, None);
    part.own_parity_changed(PeriodParity::Even);
    part.slice_live_changed(true);
    part.transmit_allowed_changed(true);
    (part, world)
}

fn cq(part: &mut Transmit) {
    part.message_to_send_changed(Some("CQ HB9BLA JN47".to_string()), None);
}

fn request(transmitter_use: TransmitterUse) -> Out {
    Out::Request(RequestTransmitter {
        tx_offset_hz: 1500.0,
        transmitter_use,
    })
}

fn sending() -> (Transmit, World) {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    part.approval_changed(true, 0);
    world.pass(500);
    part.run();
    part.audio_started(AudioStarted);
    world.taken();
    (part, world)
}

#[test]
fn a_transmission_runs_its_course_once_in_its_period() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    assert_eq!(
        world.taken(),
        [
            Out::Need(Some(TransmitterNeed::ForCq)),
            Out::Packed("CQ HB9BLA JN47".to_string()),
            request(TransmitterUse::ForMessage)
        ]
    );
    part.approval_changed(true, 0);
    world.pass(499);
    part.run();
    assert_eq!(world.taken(), []);
    world.pass(1);
    part.run();
    let length = 12_640 * 48;
    assert_eq!(world.taken(), [Out::Waveform { length, skip: 0 }]);
    part.audio_started(AudioStarted);
    let message = Message {
        content: "CQ HB9BLA JN47".to_string(),
        frequency_hz: 1500.0,
        period_start_ms: 0,
        snr_db: None,
    };
    assert_eq!(
        world.taken(),
        [Out::Started(message.clone()), Out::Sent(message)]
    );
    assert!(part.on_air());
    part.audio_ended(AudioEnded);
    assert!(!part.on_air());
    part.run();
    assert_eq!(world.taken(), [Out::Release { at_halt: false }]);
    world.pass(29_500);
    part.run();
    assert!(world.taken().contains(&request(TransmitterUse::ForMessage)));
}

#[test]
fn a_late_approval_skips_what_has_passed_whatever_the_shack_time_does() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    world.pass(1500);
    world.shack_ms.set(-3_600_000);
    world.taken();
    part.approval_changed(true, 0);
    let length = 12_640 * 48;
    assert_eq!(
        world.taken(),
        [Out::Waveform {
            length,
            skip: 48_000
        }]
    );
}

#[test]
fn an_approval_after_the_window_is_given_back_and_not_asked_for_again_there() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    world.pass(11_250);
    // A shack time set back makes the window look open again.
    world.shack_ms.set(1000);
    world.taken();
    part.approval_changed(true, 0);
    part.run();
    assert_eq!(world.taken(), [Out::Release { at_halt: false }]);
    assert_eq!(part.refusal(), None);
}

#[test]
fn a_transmission_whose_audio_never_starts_ends_as_if_it_had() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    part.approval_changed(true, 0);
    world.pass(500);
    part.run();
    world.taken();
    world.pass(12_640 + release_limits::RELEASE_MARGIN_MS - 1);
    part.run();
    assert_eq!(world.taken(), []);
    world.pass(1);
    part.run();
    assert_eq!(
        world.taken(),
        [Out::HaltAudio, Out::Release { at_halt: false }]
    );
}

#[test]
fn audio_that_starts_late_at_the_twin_keeps_the_deadline_fixed_with_the_waveform() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    part.approval_changed(true, 0);
    world.pass(500);
    part.run();
    // The twin waits 1 s for the key: the deadline counts from the waveform given, not from here.
    world.pass(1000);
    part.audio_started(AudioStarted);
    world.taken();
    world.pass(12_640 + release_limits::RELEASE_MARGIN_MS - 1001);
    part.run();
    assert_eq!(world.taken(), []);
    world.pass(1);
    part.run();
    assert_eq!(
        world.taken(),
        [Out::HaltAudio, Out::Release { at_halt: false }]
    );
}

#[test]
fn the_release_deadline_of_a_late_start_counts_the_samples_left() {
    let (mut part, world) = transmit(OperatingMode::Ft4);
    cq(&mut part);
    part.run();
    world.pass(5000);
    part.approval_changed(true, 0);
    part.audio_started(AudioStarted);
    world.taken();
    // 340 ms of the waveform are left, and the margin.
    world.pass(1339);
    part.run();
    assert_eq!(world.taken(), []);
    world.pass(1);
    part.run();
    assert_eq!(
        world.taken(),
        [Out::HaltAudio, Out::Release { at_halt: false }]
    );
}

#[test]
fn a_change_before_the_audio_is_transmitted_without_a_new_request() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    part.approval_changed(true, 0);
    world.taken();
    part.message_to_send_changed(
        Some("K1ABC HB9BLA JN47".to_string()),
        Some("K1ABC".to_string()),
    );
    part.set_tx_offset_by_qso(SetTxOffset {
        frequency_hz: 1800.0,
    });
    world.pass(500);
    part.run();
    part.audio_started(AudioStarted);
    let out = world.taken();
    assert!(out.contains(&Out::Packed("K1ABC HB9BLA JN47".to_string())));
    assert!(!out.iter().any(|out| matches!(out, Out::Request(_))));
    assert!(out.iter().any(|out| matches!(out, Out::Started(message)
        if message.content == "K1ABC HB9BLA JN47" && message.frequency_hz == 1800.0)));
}

#[test]
fn with_a_shift_the_offset_of_the_request_goes_out() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    part.approval_changed(true, 500);
    part.set_tx_offset_by_qso(SetTxOffset {
        frequency_hz: 1800.0,
    });
    world.pass(500);
    part.run();
    part.audio_started(AudioStarted);
    assert!(world
        .taken()
        .iter()
        .any(|out| matches!(out, Out::Started(message) if message.frequency_hz == 1500.0)));
}

#[test]
fn a_message_taken_away_gives_the_transmitter_back_before_the_waveform_is_given() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    world.taken();
    part.message_to_send_changed(None, None);
    assert_eq!(
        world.taken(),
        [Out::Need(None), Out::Release { at_halt: false }]
    );
    cq(&mut part);
    part.run();
    part.approval_changed(true, 0);
    world.taken();
    part.message_to_send_changed(None, None);
    assert_eq!(
        world.taken(),
        [Out::Need(None), Out::Release { at_halt: false }]
    );
}

#[test]
fn a_message_taken_away_after_the_waveform_is_given_leaves_the_transmission() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    part.approval_changed(true, 0);
    world.pass(500);
    part.run();
    world.taken();
    part.message_to_send_changed(None, None);
    assert_eq!(world.taken(), [Out::Need(None)]);
    // The audio that starts after the key tells of the transmission.
    part.audio_started(AudioStarted);
    assert!(world
        .taken()
        .iter()
        .any(|out| matches!(out, Out::Started(_))));
}

#[test]
fn a_message_taken_away_while_sending_leaves_the_transmission() {
    let (mut part, world) = sending();
    part.message_to_send_changed(None, None);
    assert_eq!(world.taken(), [Out::Need(None)]);
    part.audio_ended(AudioEnded);
    assert_eq!(world.taken(), [Out::Release { at_halt: false }]);
}

#[test]
fn another_parity_or_operating_mode_drops_what_is_only_asked_for() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    world.taken();
    part.own_parity_changed(PeriodParity::Odd);
    assert_eq!(world.taken(), [Out::Release { at_halt: false }]);
    part.own_parity_changed(PeriodParity::Even);
    part.run();
    world.taken();
    part.operating_mode_changed(OperatingMode::Ft4);
    assert_eq!(world.taken(), [Out::Release { at_halt: false }]);
}

#[test]
fn a_refusal_is_named_and_the_period_not_tried_again() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    world.synchronized.set(false);
    part.run();
    assert_eq!(
        part.refusal(),
        Some(TransmissionRefusal::ShackTimeNotSynchronized)
    );
    world.synchronized.set(true);
    world.taken();
    part.run();
    assert_eq!(world.taken(), []);
    world.pass(30_000);
    part.run();
    part.transmitter_refused(TransmitterRefused {
        reason: TransmitterRefusal::RadioNotReady,
    });
    assert_eq!(part.refusal(), Some(TransmissionRefusal::NotApproved));
    assert_eq!(
        part.transmitter_refusal(),
        Some(TransmitterRefusal::RadioNotReady)
    );
}

#[test]
fn a_text_refused_before_the_audio_gives_the_transmitter_back() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    cq(&mut part);
    part.run();
    part.approval_changed(true, 0);
    part.message_to_send_changed(Some("!".to_string()), None);
    world.taken();
    world.pass(500);
    part.run();
    assert_eq!(world.taken(), [Out::Release { at_halt: false }]);
    assert_eq!(part.refusal(), Some(TransmissionRefusal::PackRefused));
}

#[test]
fn every_halt_halts_and_releases() {
    let (mut part, world) = sending();
    for _ in 0..2 {
        part.transmit_allowed_changed(false);
        assert_eq!(
            world.taken(),
            [Out::HaltAudio, Out::Release { at_halt: true }]
        );
        assert!(!part.on_air());
    }
    world.pass(30_000);
    part.run();
    assert_eq!(world.taken(), []);
}

#[test]
fn an_approval_nobody_waits_for_is_given_back() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    part.approval_changed(true, 0);
    assert_eq!(world.taken(), [Out::Release { at_halt: false }]);
    assert!(!part.on_air());
}

#[test]
fn a_tune_waits_until_transmitting_is_allowed_and_ends_at_its_limit() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    part.transmit_allowed_changed(false);
    world.taken();
    part.set_tune(SetTune {
        enabled: true,
        tx_offset_hz: None,
    });
    assert!(part.tune_on());
    assert_eq!(world.taken(), []);
    part.transmit_allowed_changed(true);
    assert_eq!(world.taken(), [request(TransmitterUse::ForTune)]);
    part.transmit_allowed_changed(true);
    assert_eq!(world.taken(), []);
    part.approval_changed(true, 500);
    assert_eq!(world.taken(), [Out::Tone(1000.0)]);
    assert_eq!(part.tune_remaining_seconds(), 0);
    part.audio_started(AudioStarted);
    assert_eq!(part.tune_remaining_seconds(), 90);
    world.pass(89_001);
    assert_eq!(part.tune_remaining_seconds(), 1);
    world.pass(998);
    part.run();
    assert!(part.tune_on());
    world.pass(1);
    part.run();
    assert!(!part.tune_on());
    assert_eq!(
        world.taken(),
        [Out::HaltAudio, Out::Release { at_halt: false }]
    );
}

#[test]
fn a_tune_refuses_the_transmission_due_once_in_its_period() {
    let (mut part, world) = transmit(OperatingMode::Ft8);
    part.find_level(FindLevel);
    assert_eq!(world.taken(), [request(TransmitterUse::ForLevelFinding)]);
    cq(&mut part);
    part.run();
    assert_eq!(part.refusal(), Some(TransmissionRefusal::Busy));
    part.set_tune(SetTune {
        enabled: false,
        tx_offset_hz: None,
    });
    world.taken();
    part.run();
    assert_eq!(world.taken(), []);
    world.pass(30_000);
    part.run();
    assert!(world.taken().contains(&request(TransmitterUse::ForMessage)));
}

#[test]
fn a_tune_not_taken_names_the_first_reason() {
    let (mut part, _world) = transmit(OperatingMode::Ft8);
    let outside = SetTune {
        enabled: true,
        tx_offset_hz: Some(5000.5),
    };
    part.set_tune(outside);
    assert_eq!(
        part.refusal(),
        Some(TransmissionRefusal::FrequencyOutOfRange)
    );
    cq(&mut part);
    part.set_tune(outside);
    assert_eq!(part.refusal(), Some(TransmissionRefusal::Busy));
    part.qso_active_changed(true);
    part.set_tune(outside);
    assert_eq!(part.refusal(), Some(TransmissionRefusal::QsoActive));
    part.auto_on_changed(true);
    part.set_tune(outside);
    assert_eq!(part.refusal(), Some(TransmissionRefusal::AutoOn));
    part.slice_live_changed(false);
    part.auto_on_changed(false);
    part.set_tune(outside);
    assert_eq!(part.refusal(), Some(TransmissionRefusal::AutoOn));
}

#[test]
fn each_source_of_a_tx_offset_has_its_own_bar() {
    let (mut part, _world) = transmit(OperatingMode::Ft8);
    let to = |frequency_hz| SetTxOffset { frequency_hz };
    part.auto_on_changed(true);
    part.set_tx_offset_by_waterfall(to(700.0));
    assert_eq!(part.tx_offset_hz(), 1500.0);
    part.set_tx_offset_by_auto(to(700.0));
    assert_eq!(part.tx_offset_hz(), 700.0);
    for refused in [199.9, 5000.1, f64::NAN] {
        part.set_tx_offset_by_auto(to(refused));
        assert_eq!(part.tx_offset_hz(), 700.0);
    }
    part.auto_on_changed(false);
    part.set_tune(SetTune {
        enabled: true,
        tx_offset_hz: None,
    });
    assert_eq!(part.refusal(), None);
    part.set_tx_offset_by_qso(to(900.0));
    assert_eq!(part.tx_offset_hz(), 900.0);
    part.set_tx_offset_by_waterfall(to(1100.0));
    assert_eq!(part.tx_offset_hz(), 1100.0);
}
