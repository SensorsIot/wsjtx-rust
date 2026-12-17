use super::*;

fn end(now_ms: i64) -> PeriodEnd {
    PeriodEnd {
        mode: OperatingMode::Ft8,
        start_ms: 60_000,
        decoded: false,
        heard: false,
        rhythm_ms: None,
        correction: ClockCorrectionMs(0),
        now: PassedTimeMs(now_ms),
    }
}

/// Four stations, the DTs in ms.
fn four(dts: [i64; 4]) -> Timing {
    let mut timing = Timing::default();
    for (callsign, dt_ms) in ["A1A", "B1B", "C1C", "D1D"].into_iter().zip(dts) {
        timing.station_heard(callsign, 0, dt_ms, PassedTimeMs(0));
    }
    timing
}

fn estimate_of(mut timing: Timing, correction_ms: i64, now_ms: i64) -> Option<i64> {
    let heard = PeriodEnd {
        decoded: true,
        heard: true,
        correction: ClockCorrectionMs(correction_ms),
        ..end(now_ms)
    };
    timing.period_end(heard).1.map(|correction| correction.0)
}

#[test]
fn the_estimate_is_the_median_of_the_stations_with_the_opposite_sign() {
    assert_eq!(estimate_of(four([400, 500, 601, 700]), 0, 0), Some(-550));
    assert_eq!(estimate_of(four([-400, -500, -601, -700]), 0, 0), Some(551));
    // Three of four on one side are 75 percent.
    assert_eq!(estimate_of(four([100, 500, 601, 700]), 0, 0), None);
    // The whole clock correction, not the difference from the one in force.
    assert_eq!(estimate_of(four([400, 500, 601, 700]), 300, 0), Some(-550));
    assert_eq!(estimate_of(four([400, 500, 601, 700]), -550, 0), None);
}

#[test]
fn what_is_no_observation_gives_no_vote() {
    assert_eq!(
        estimate_of(four([400, 500, 601, 700]), 0, 120_000),
        Some(-550)
    );
    assert_eq!(estimate_of(four([400, 500, 601, 700]), 0, 120_001), None);
    assert_eq!(estimate_of(four([400, 500, 601, 3001]), 0, 0), None);
    let mut weak = four([400, 500, 601, 700]);
    weak.heard.pop();
    weak.station_heard("D1D", -21, 700, PassedTimeMs(0));
    assert_eq!(estimate_of(weak, 0, 0), None);
    let mut off = four([400, 500, 601, 700]);
    let rhythm_off = PeriodEnd {
        rhythm_ms: Some(67_000),
        ..end(0)
    };
    assert_eq!(
        off.period_end(rhythm_off),
        (TimingEvidence::NoEvidence, None)
    );
    assert_eq!(estimate_of(off, 0, 0), None);
}

#[test]
fn a_coarse_correction_comes_with_the_fourth_agreeing_period_end() {
    let mut timing = Timing::default();
    for number in 0..8 {
        let start_ms = number * 15_000;
        let (evidence, request) = timing.period_end(PeriodEnd {
            start_ms,
            // 7 s before the shack time's, and a whole period apart every second time.
            rhythm_ms: Some(start_ms - 7000 + 15_000 * (number % 2) + 100 * number),
            ..end(0)
        });
        let expected = if number < 3 {
            TimingEvidence::NoEvidence
        } else {
            TimingEvidence::RhythmOff
        };
        assert_eq!(evidence, expected);
        let due = number % 4 == 3;
        assert_eq!(
            request,
            due.then_some(ClockCorrectionMs(7000 - 100 * number))
        );
    }
}

#[test]
fn no_coarse_correction_without_agreement_or_within_the_bound() {
    for rhythms in [[7000, 7000, 7000, 8001], [2000, 2000, 2000, 2000]] {
        let mut timing = Timing::default();
        for rhythm_ms in rhythms {
            let told = timing.period_end(PeriodEnd {
                start_ms: 0,
                rhythm_ms: Some(rhythm_ms),
                ..end(0)
            });
            assert_eq!(told, (TimingEvidence::NoEvidence, None));
        }
    }
    let mut near_bound = Timing::default();
    let mut last = None;
    for _ in 0..4 {
        last = near_bound
            .period_end(PeriodEnd {
                start_ms: 0,
                rhythm_ms: Some(2001),
                ..end(0)
            })
            .1;
    }
    assert_eq!(last, Some(ClockCorrectionMs(-2001)));
}
