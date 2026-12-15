use super::*;

/// What happens to the readings, and what a reading then gives.
enum Event {
    /// A reading at this monotonic time, with the PC clock this far from it, its bracket this
    /// long; the offset of the pair it gives, and the step it notices.
    Reading(i64, i64, i64, i64, Option<i64>),
    /// A request is taken.
    Taken,
}
use Event::{Reading, Taken};

const IN: i64 = BRACKET_MAX_MS;
const FAILS: i64 = BRACKET_MAX_MS + 1;
const MOVE: i64 = MAX_STEP_MS;
const STEP: i64 = MAX_STEP_MS + 1;
/// The offset of the first reading.
const O: i64 = 1_000_000;

#[test]
fn the_pair_and_the_step_of_each_reading() {
    let cases: &[(&str, &[Event])] = &[
        (
            "a move of the limit is no step, one beyond it is, either way, and only once",
            &[
                Reading(0, O, IN, O, None),
                Reading(10, O + MOVE, IN, O + MOVE, None),
                Reading(20, O - MOVE, IN, O - MOVE, None),
                Reading(30, O + STEP, IN, O + STEP, Some(STEP)),
                Reading(40, O + STEP, IN, O + STEP, None),
                Reading(50, O, IN, O, Some(-STEP)),
            ],
        ),
        (
            "reads do not move the reference: small moves add up",
            &[
                Reading(0, O, 0, O, None),
                Reading(10, O + MOVE, 0, O + MOVE, None),
                Reading(20, O + 2 * MOVE, 0, O + 2 * MOVE, Some(2 * MOVE)),
            ],
        ),
        (
            "a request taken moves the reference",
            &[
                Reading(0, O, 0, O, None),
                Reading(10, O + MOVE, 0, O + MOVE, None),
                Taken,
                Reading(20, O + 2 * MOVE, 0, O + 2 * MOVE, None),
            ],
        ),
        (
            "a failed reading carries the last good one on and hides the step until a good one",
            &[
                Reading(0, O, 0, O, None),
                Reading(10, O + STEP, FAILS, O, None),
                Reading(5000, O + STEP, FAILS, O, None),
                Reading(5010, O + STEP, 0, O + STEP, Some(STEP)),
            ],
        ),
        (
            "a request taken on a failed reading stands for the last good one before it",
            &[
                Reading(0, O, 0, O, None),
                Reading(10, O + MOVE, 0, O + MOVE, None),
                Reading(20, O + MOVE + STEP, FAILS, O + MOVE, None),
                Taken,
                Reading(30, O + MOVE + STEP, 0, O + MOVE + STEP, Some(STEP)),
            ],
        ),
        (
            "without a good reading a failed one gives what it read; the first good one is the \
             reference, also of a request taken before it",
            &[
                Reading(0, O, FAILS, O, None),
                Taken,
                Reading(10, O + STEP, FAILS, O + STEP, None),
                Reading(20, O + 3 * STEP, 0, O + 3 * STEP, None),
                Reading(30, O + 4 * STEP, 0, O + 4 * STEP, Some(STEP)),
            ],
        ),
    ];
    for (name, events) in cases {
        let mut readings = PcClockReadings::default();
        for (index, event) in events.iter().enumerate() {
            match *event {
                Taken => readings.request_taken(),
                Reading(monotonic, offset, bracket, given, step) => {
                    let pair = ReadingPair {
                        time_of_day: TimeOfDayMs(monotonic + given),
                        monotonic: MonotonicMs(monotonic),
                    };
                    let reading = PcTimeReading {
                        monotonic: MonotonicMs(monotonic),
                        time_of_day: TimeOfDayMs(monotonic + offset),
                        monotonic_after: MonotonicMs(monotonic + bracket),
                    };
                    assert_eq!(
                        readings.take(reading),
                        (pair, step),
                        "{name}: event {index}"
                    );
                }
            }
        }
    }
}
