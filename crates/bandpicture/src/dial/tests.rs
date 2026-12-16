use super::*;
use crate::seams::CurrentTimeMs;
use OperatingMode::{Ft4, Ft8};

const F1: f64 = 14_074_000.0;
const F2: f64 = 7_074_000.0;
const F3: f64 = 3_573_000.0;

/// One thing that happens to the dial, at a time in ms.
#[derive(Debug)]
enum Event {
    Dial(Option<f64>, OperatingMode),
    Run,
    /// A decoded message, and the dial frequency that holds for it.
    Message(OperatingMode, Option<f64>),
}
use Event::{Dial as SetDial, Message, Run};

fn reading(ms: i64) -> ShackTimeReading {
    ShackTimeReading {
        current_time: CurrentTimeMs(ms),
        monotonic: MonotonicMs(ms),
    }
}

#[test]
fn the_dial_frequency_that_holds_follows_the_changes_and_the_runs() {
    // Every case begins with F1 at 0, taken long before the first event.
    let cases: [(&str, &[(i64, Event)]); 8] = [
        (
            "a later change does not cancel the moment of an earlier one",
            &[
                (100_000, SetDial(Some(F2), Ft8)),
                (108_000, SetDial(Some(F3), Ft8)),
                (110_000, Run),
                (122_000, Message(Ft8, Some(F3))),
            ],
        ),
        (
            "two moments gone by at once",
            &[
                (100_000, SetDial(Some(F2), Ft8)),
                (101_000, SetDial(Some(F3), Ft4)),
                (160_000, Run),
                (160_000, Message(Ft8, Some(F3))),
            ],
        ),
        (
            "a change after a moment gone by unseen does not move what was taken",
            &[
                (100_000, SetDial(Some(F2), Ft8)),
                (109_000, SetDial(Some(F3), Ft8)),
                (110_000, SetDial(Some(F2), Ft8)),
                (111_000, Run),
                (123_000, Message(Ft8, Some(F2))),
            ],
        ),
        (
            "absent at the moment",
            &[
                (100_000, SetDial(Some(F2), Ft8)),
                (101_000, SetDial(None, Ft8)),
                (110_000, SetDial(Some(F2), Ft8)),
                (111_000, Run),
                (113_000, Message(Ft8, Some(F2))),
            ],
        ),
        (
            "the run was made before the moment",
            &[
                (100_000, SetDial(Some(F2), Ft8)),
                (108_999, Run),
                (120_000, Message(Ft8, None)),
            ],
        ),
        (
            "the moment by the OperatingMode at the change, the wait by the one now",
            &[
                (100_000, SetDial(Some(F2), Ft4)),
                (104_500, Run),
                (106_999, Message(Ft4, None)),
                (107_000, Message(Ft8, None)),
                (107_000, Message(Ft4, Some(F2))),
            ],
        ),
        (
            "back on the old one, the run stays without it",
            &[
                (100_000, Run),
                (100_500, SetDial(Some(F2), Ft8)),
                (101_000, Message(Ft8, None)),
                (101_500, SetDial(Some(F1), Ft8)),
                (114_000, Message(Ft8, None)),
                (115_000, Run),
                (115_000, Message(Ft8, Some(F1))),
            ],
        ),
        (
            "no message while the dial is absent",
            &[
                (100_000, Run),
                (100_100, SetDial(None, Ft8)),
                (100_200, Message(Ft8, None)),
            ],
        ),
    ];
    for (name, events) in cases {
        let mut dial = Dial::default();
        dial.dial_frequency(Some(F1), Ft8, reading(0));
        for (ms, event) in events {
            dial.advance(MonotonicMs(*ms));
            match event {
                SetDial(hz, mode) => dial.dial_frequency(*hz, *mode, reading(*ms)),
                Run => dial.decoder_run_made(),
                Message(mode, expected) => {
                    let holds = dial.holds_for_message(*mode, reading(*ms).current_time.seconds());
                    assert_eq!(holds, *expected, "{name}, at {ms}");
                }
            }
        }
    }
}

#[test]
fn a_run_made_before_the_first_moment_takes_the_first_dial_frequency() {
    let mut dial = Dial::default();
    dial.decoder_run_made();
    assert_eq!(
        dial.holds_for_message(Ft8, 100),
        None,
        "no dial frequency yet"
    );
    dial.dial_frequency(Some(F1), Ft8, reading(100_000));
    dial.dial_frequency(None, Ft8, reading(101_000));
    dial.decoder_run_made();
    dial.dial_frequency(Some(F1), Ft8, reading(102_000));
    assert_eq!(dial.holds_for_message(Ft8, 112), None);
    assert_eq!(dial.holds_for_message(Ft8, 113), Some(F1));
}
