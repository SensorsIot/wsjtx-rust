use super::*;
use crate::active::Step;
use crate::messages::{Basis, Own, Tx4Form};

const KEPT_MS: i64 = unlogged_qso_limits::KEPT_MINUTES * MS_PER_MINUTE;

fn with(other_callsign: &str) -> Alike {
    Alike {
        other_callsign: other_callsign.to_string(),
        band: "20m".to_string(),
        operating_mode: OperatingMode::Ft8,
        activity: Activity::None,
        own_callsign: "HB9BLA".to_string(),
        contest: None,
    }
}

/// A QSO told from another by its start; `answered`: it has a message of his.
fn qso(started_ms: i64, answered: bool) -> Active {
    let own = Own {
        callsign: "HB9BLA".into(),
        grid_locator: "JN47".into(),
    };
    let basis = Basis {
        activity: Activity::None,
        qso_exchange: None,
        contest_serial: 1,
        report_db: 0,
        tx4_form: Tx4Form::Rrr,
        with_thanks: false,
    };
    let mut qso = Active::new(Step::Replying, own, basis, Vec::new(), started_ms);
    if answered {
        qso.dialogue.enter_received("HB9BLA K1ABC -12", -5, 0);
    }
    qso
}

fn started_ms(qso: Option<Active>) -> Option<i64> {
    qso.map(|qso| qso.started_ms)
}

#[test]
fn a_qso_is_kept_to_the_end_of_its_time_and_given_once() {
    let mut kept = UnloggedQSOs::default();
    kept.keep(with("K1ABC"), qso(1, true), 1000);
    assert!(kept.find(&with("K1ABC"), 1000 + KEPT_MS).is_some());
    assert!(kept.find(&with("K1ABC"), 1001 + KEPT_MS).is_none());
    assert_eq!(
        started_ms(kept.take(&with("K1ABC"), 1000 + KEPT_MS)),
        Some(1)
    );
    assert_eq!(started_ms(kept.take(&with("K1ABC"), 1000)), None);
}

#[test]
fn only_a_qso_alike_in_everything_is_found() {
    let mut kept = UnloggedQSOs::default();
    kept.keep(with("K1ABC"), qso(1, true), 0);
    let others = [
        with("K1ABC/P"),
        Alike {
            band: "40m".to_string(),
            ..with("K1ABC")
        },
        Alike {
            operating_mode: OperatingMode::Ft4,
            ..with("K1ABC")
        },
        Alike {
            activity: Activity::WwDigi,
            ..with("K1ABC")
        },
        Alike {
            own_callsign: "HB9XYZ".to_string(),
            ..with("K1ABC")
        },
        Alike {
            contest: Some(("ww_digi".to_string(), None)),
            ..with("K1ABC")
        },
    ];
    for other in &others {
        assert!(kept.find(other, 0).is_none(), "{other:?}");
    }
    kept.keep(with("W1AW"), qso(2, true), 0);
    assert_eq!(started_ms(kept.take(&with("K1ABC"), 0)), Some(1));
    assert_eq!(started_ms(kept.take(&with("W1AW"), 0)), Some(2));
}

#[test]
fn the_last_one_is_kept_unless_only_the_earlier_has_a_message_of_his() {
    for (earlier, last, expected) in [
        (true, true, 2),
        (true, false, 1),
        (false, true, 2),
        (false, false, 2),
    ] {
        let mut kept = UnloggedQSOs::default();
        kept.keep(with("K1ABC"), qso(1, earlier), 0);
        kept.keep(with("K1ABC"), qso(2, last), 10);
        assert_eq!(started_ms(kept.take(&with("K1ABC"), 10)), Some(expected));
        assert_eq!(started_ms(kept.take(&with("K1ABC"), 10)), None);
    }
}

#[test]
fn a_logged_qso_is_found_whatever_the_activity_and_the_contest() {
    let mut logged = LoggedQSOs::default();
    logged.remember(with("K1ABC"), 0);
    logged.count_answer(&with("K1ABC"));
    let answers = |logged: &LoggedQSOs, alike: &Alike, now_ms| {
        logged.find(alike, now_ms).map(|logged| logged.answers)
    };
    let in_contest = Alike {
        activity: Activity::WwDigi,
        contest: Some(("ww_digi".to_string(), None)),
        ..with("K1ABC")
    };
    assert_eq!(answers(&logged, &in_contest, KEPT_MS), Some(1));
    assert_eq!(answers(&logged, &in_contest, KEPT_MS + 1), None);
    let on_40m = Alike {
        band: "40m".to_string(),
        ..with("K1ABC")
    };
    assert_eq!(answers(&logged, &on_40m, 0), None);

    // The next one logged with him takes its place and has no answer yet.
    logged.remember(in_contest, 10);
    assert_eq!(answers(&logged, &with("K1ABC"), 10), Some(0));
    assert_eq!(logged.other_callsigns().count(), 1);
}

#[test]
fn an_earlier_one_past_its_time_gives_way() {
    let mut kept = UnloggedQSOs::default();
    kept.keep(with("K1ABC"), qso(1, true), 0);
    let now_ms = KEPT_MS + 1;
    kept.keep(with("K1ABC"), qso(2, false), now_ms);
    assert_eq!(started_ms(kept.take(&with("K1ABC"), now_ms)), Some(2));
}
