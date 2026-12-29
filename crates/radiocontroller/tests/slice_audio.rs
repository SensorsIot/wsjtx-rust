//! A controlled input supplies the controller with the frames and clock marks of a CAT radio.
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{sound::FLOAT_STEREO, Setup, World, A, IN};
use wsjt_rust_radiocontroller::{AudioInputEvent, AudioInputSeam, AudioInputStream, NativeBuffer};

#[derive(Clone, Default)]
struct Input(Rc<RefCell<Vec<AudioInputEvent>>>);

impl AudioInputSeam for Input {
    fn open(&mut self, id: &str) -> Box<dyn AudioInputStream> {
        assert_eq!(id, IN);
        self.0
            .borrow_mut()
            .push(AudioInputEvent::Opened(FLOAT_STEREO));
        Box::new(self.clone())
    }
}

impl AudioInputStream for Input {
    fn events(&mut self) -> Vec<AudioInputEvent> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}

impl Input {
    fn packet(&self, first_frame: u64, age_ms: Option<f64>) {
        let buffer = NativeBuffer {
            data: [0.25_f32.to_le_bytes(), (-0.5_f32).to_le_bytes()]
                .concat()
                .repeat(960),
            frames: 960,
            first_frame,
            age_ms,
            silent: false,
            discontinuity: false,
            read_late: false,
        };
        self.0.borrow_mut().push(AudioInputEvent::Buffer(buffer));
    }
}

// A missed buffer must leave a timed gap so Receive cannot join callers across a loss or restart.
// Proves: TC-008-011
#[test]
fn missing_frames_keep_their_place_until_input_restarts() {
    let input = Input::default();
    let mut w = World::filled(Setup::cat(), |seams| {
        seams.audio_input = Box::new(input.clone())
    });
    w.link();
    let mark = w.mark();
    input.packet(0, None);
    w.step();
    let first = w.blocks(mark, A);
    assert!(first[0].new_start);
    assert_eq!(first[0].gap_samples, 0);
    assert_eq!(first[0].first_sample_time_ms, w.clock.pc_ms() as f64);
    assert!((first[0].samples[60] - 0.25).abs() < 0.001);
    // Twenty milliseconds of missing stereo frames correspond to 240 mono samples.
    input.packet(1920, None);
    w.step();
    let blocks = w.blocks(mark, A);
    let after = blocks.last().unwrap();
    assert_eq!(after.gap_samples, 240);
    assert!(!after.new_start);
    assert_eq!(
        after.first_sample_time_ms,
        first[0].first_sample_time_ms + 40.0
    );
    w.name_input(None);
    assert!(!w.audio_ready(A));
    w.name_input(Some(IN));
    w.until_ready();
    let restart = w.mark();
    input.packet(9600, Some(5.0));
    w.step();
    let new = &w.blocks(restart, A)[0];
    assert!(new.new_start);
    assert_eq!(new.gap_samples, 0);
    assert_eq!(new.first_sample_time_ms, w.clock.pc_ms() as f64 - 5.0);
}
