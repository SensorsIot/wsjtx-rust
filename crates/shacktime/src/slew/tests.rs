use super::*;

const MAX: i64 = MAX_SLEW_PER_SPAN_MS;
const LONG: u32 = 15_000;
const SHORT: u32 = 7_500;

#[test]
fn what_each_request_of_a_run_still_moves() {
    // Each request: its time of day, its period length, its difference, and what it moves.
    type Request = (i64, u32, i64, i64);
    let cases: &[(&str, &[Request])] = &[
        (
            "the limit itself, beyond it, and the widest values",
            &[
                (0, LONG, MAX, MAX),
                (15_000, LONG, MAX + 1, MAX),
                (30_000, LONG, i64::MIN, -MAX),
                (45_000, LONG, i64::MAX, MAX),
            ],
        ),
        (
            "the sizes add up whatever their direction, from the first to the last ms of a span",
            &[
                (15_000, LONG, MAX - 300, MAX - 300),
                (20_000, LONG, -200, -200),
                (29_999, LONG, -200, -100),
                (29_999, LONG, 1, 0),
                (30_000, LONG, 1, 1),
            ],
        ),
        (
            "an earlier span starts anew",
            &[(15_000, LONG, MAX, MAX), (14_999, LONG, MAX, MAX)],
        ),
        (
            "another period length is another span, also where both have the same number",
            &[
                (0, LONG, MAX, MAX),
                (0, SHORT, MAX, MAX),
                (7_500, SHORT, MAX, MAX),
            ],
        ),
        (
            "a request that moves nothing leaves the total kept",
            &[
                (0, LONG, MAX, MAX),
                (15_000, LONG, 0, 0),
                (0, SHORT, 0, 0),
                (1, LONG, MAX, 0),
            ],
        ),
        (
            "before the Unix epoch the spans are as long as after it",
            &[
                (-1, LONG, MAX, MAX),
                (-15_000, LONG, MAX, 0),
                (0, LONG, MAX, MAX),
            ],
        ),
    ];
    for (name, requests) in cases {
        let mut slew = SlewTotal::default();
        for (index, &(time, period, difference, moved)) in requests.iter().enumerate() {
            let period = NonZeroU32::new(period).unwrap();
            assert_eq!(
                slew.take(difference, period, TimeOfDayMs(time)),
                moved,
                "{name}: request {index}"
            );
        }
    }
}
