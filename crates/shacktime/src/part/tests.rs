use std::cell::Cell;
use std::num::NonZeroU32;
use std::rc::Rc;

use super::*;
use crate::port::TimeOfDayMs;
use crate::seams::PcTimeReading;
use ShackTimeCondition::{Coarse, Synchronized, Unsynchronized};

/// The PC clock at a monotonic time, and how far its time of day is from it.
#[derive(Clone, Default)]
struct Clock {
    monotonic: Rc<Cell<i64>>,
    offset: Rc<Cell<i64>>,
}

impl PcTimeSeam for Clock {
    fn read(&self) -> PcTimeReading {
        let monotonic = self.monotonic.get();
        PcTimeReading {
            monotonic: MonotonicMs(monotonic),
            time_of_day: TimeOfDayMs(monotonic + self.offset.get()),
            monotonic_after: MonotonicMs(monotonic),
        }
    }
}

struct Receive(Rc<Cell<u32>>);

impl ReceiveShackTimeSeam for Receive {
    fn pc_clock_stepped(&mut self, _: PCClockStepped) {
        self.0.set(self.0.get() + 1);
    }
}

enum Event {
    /// The monotonic time runs on by this many ms.
    Wait(i64),
    /// The PC clock is set by this many ms.
    Set(i64),
    /// A request that is not coarse, with this difference.
    Request(i64),
    /// A coarse request, with this difference.
    CoarseRequest(i64),
    /// A read gives this clock correction and condition; so many steps were told by then.
    Read(i64, ShackTimeCondition, u32),
}
use Event::{CoarseRequest, Read, Request, Set, Wait};

const OFF: i64 = TX_BOUND_MS + 1;
const RESTART: i64 = MAX_STEP_RESTART_MS;
const AGE: i64 = REQUEST_MAX_AGE_S * 1000;

#[test]
fn the_correction_and_the_condition_after_each_event() {
    let cases: &[(&str, &[Event])] = &[
        (
            "a difference of the bound agrees, one beyond it does not, either way",
            &[
                Read(START_CORRECTION_MS, Synchronized, 0),
                Request(TX_BOUND_MS),
                Read(-TX_BOUND_MS, Synchronized, 0),
                Request(OFF),
                Read(-TX_BOUND_MS, Unsynchronized, 0),
                Request(-TX_BOUND_MS),
                Read(-TX_BOUND_MS, Synchronized, 0),
                Request(-OFF),
                Read(-TX_BOUND_MS, Unsynchronized, 0),
            ],
        ),
        (
            "a request counts up to its greatest age, the age included",
            &[
                Request(OFF),
                Wait(AGE),
                Read(-TX_BOUND_MS, Unsynchronized, 0),
                Wait(1),
                Read(-TX_BOUND_MS, Synchronized, 0),
            ],
        ),
        (
            "coarse requests are taken whole until the first that is not coarse",
            &[
                CoarseRequest(5000),
                Wait(2 * AGE),
                CoarseRequest(-7000),
                Read(2000, Coarse, 0),
                Request(OFF),
                Read(2000 - TX_BOUND_MS, Unsynchronized, 0),
                CoarseRequest(5000),
                Read(2000 - TX_BOUND_MS, Unsynchronized, 0),
            ],
        ),
        (
            "a step leaves coarse and a correction of 0 as they are",
            &[
                Read(0, Synchronized, 0),
                Set(500),
                Read(0, Synchronized, 1),
                CoarseRequest(-400),
                Set(500),
                Read(-100, Coarse, 2),
            ],
        ),
        (
            "a corrected value at the restart limit stays, one beyond it becomes 0, either way",
            &[
                CoarseRequest(-200),
                Set(200 - RESTART),
                Read(RESTART, Coarse, 1),
                Set(2 * RESTART),
                Read(-RESTART, Coarse, 2),
                Set(101),
                Read(0, Coarse, 3),
                CoarseRequest(-RESTART),
                Set(-101),
                Read(0, Coarse, 4),
            ],
        ),
        (
            "a request that notices a step is dropped, coarse or not, and ends what was found",
            &[
                Request(OFF),
                Set(-500),
                Request(OFF),
                Read(500 - TX_BOUND_MS, Synchronized, 1),
            ],
        ),
        (
            "a dropped request is no evidence, and a dropped coarse one is not coarse",
            &[
                Read(0, Synchronized, 0),
                Set(500),
                Request(OFF),
                Read(0, Synchronized, 1),
                Set(500),
                CoarseRequest(700),
                Read(0, Synchronized, 2),
                CoarseRequest(700),
                Read(-700, Coarse, 2),
            ],
        ),
        (
            "the widest differences do not overflow",
            &[
                CoarseRequest(i64::MIN),
                Read(i64::MAX, Coarse, 0),
                CoarseRequest(i64::MAX),
                CoarseRequest(i64::MAX),
                CoarseRequest(i64::MAX),
                Read(i64::MIN, Coarse, 0),
            ],
        ),
    ];
    for (name, events) in cases {
        let clock = Clock::default();
        let told = [Rc::new(Cell::new(0)), Rc::new(Cell::new(0))];
        let mut shack_time = ShackTime::new(ShackTimeSeams {
            pc_time: Box::new(clock.clone()),
            receives: told
                .iter()
                .map(|told| Box::new(Receive(told.clone())) as Box<dyn ReceiveShackTimeSeam>)
                .collect(),
        });
        for (index, event) in events.iter().enumerate() {
            let request = |difference_ms, coarse_change| ClockCorrectionRequest {
                difference_ms,
                coarse_change,
                period_ms: NonZeroU32::new(15_000).unwrap(),
            };
            match *event {
                Wait(ms) => clock.monotonic.set(clock.monotonic.get() + ms),
                Set(ms) => clock.offset.set(clock.offset.get() + ms),
                Request(difference) => {
                    shack_time.clock_correction_request(request(difference, false));
                }
                CoarseRequest(difference) => {
                    shack_time.clock_correction_request(request(difference, true));
                }
                Read(correction, condition, steps) => {
                    let time = clock.monotonic.get() + clock.offset.get();
                    let expected = ReceiveShackTimeValues {
                        current_time: CurrentTimeMs(time.saturating_add(correction)),
                        clock_correction: ClockCorrectionMs(correction),
                        time_condition: condition,
                        monotonic: MonotonicMs(clock.monotonic.get()),
                        tx_bound_ms: TX_BOUND_MS,
                    };
                    let read = shack_time.read_receive_shack_time();
                    assert_eq!(read, expected, "{name}: event {index}");
                    assert!(
                        told.iter().all(|told| told.get() == steps),
                        "{name}: event {index}: steps told {told:?}"
                    );
                }
            }
        }
    }
}
