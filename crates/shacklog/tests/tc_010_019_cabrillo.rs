//! TC-010-019 'The Cabrillo file of a contest's QSOs' ('CL-010-21').
//!
//! Base run: cabrilloQSO hfSinceSelection, cabrilloWindow selectedNow, headerSet true,
//! cabrilloAnswer fileGiven: a contest selected for the shack, QSOs of it on 20m since, the
//! Cabrillo file asked for.

mod support;

use support::adif::*;
use support::*;
use wsjt_rust_settings::Contest;
use wsjt_rust_shacklog::*;

const LOGGED_ID: &str = "ARRL-DIGI";

fn digi() -> Contest {
    contest("ARRLDIGI", Some(LOGGED_ID))
}

/// The moment of the selection of the base run: before the first QSO, qso(1).
const SELECTED: i64 = T0;

fn kept(b: &mut Bench, qsos: &[CompletedQSO]) {
    for q in qsos {
        b.complete("A", q.clone());
    }
}

/// The answer to an ExportCabrillo of a contest.
fn ask(b: &mut Bench, contest_id: &str) -> Vec<UiItem> {
    b.ui.take();
    b.log().export_cabrillo(ExportCabrillo {
        contest_id: contest_id.into(),
    });
    b.ui.take()
}

#[track_caller]
fn file_of(b: &mut Bench, contest_id: &str) -> String {
    let answer = ask(b, contest_id);
    match answer.as_slice() {
        [UiItem::Cabrillo(file)] => {
            assert_eq!(file.export_cabrillo.contest_id, contest_id);
            file.text.clone()
        }
        other => panic!("one CabrilloFile: {other:?}"),
    }
}

fn refusal(contest_id: &str) -> Vec<UiItem> {
    vec![UiItem::CabrilloRefused(CabrilloRefused {
        export_cabrillo: ExportCabrillo {
            contest_id: contest_id.into(),
        },
    })]
}

/// The QSO line of a QSO on 20m of the tests.
fn line(q: &CompletedQSO) -> String {
    let frequency = q.freq.as_deref().map(khz).unwrap_or_default();
    line_with(q, &frequency)
}

fn line_with(q: &CompletedQSO, frequency: &str) -> String {
    cabrillo_line(
        frequency,
        &q.qso_date,
        &q.time_on,
        SHACK_CALL,
        q.stx_string.as_deref().unwrap_or(""),
        &q.call,
        q.srx_string.as_deref().unwrap_or(""),
    )
}

/// freq in MHz as whole kHz, cut off.
fn khz(mhz: &str) -> String {
    let (whole, fraction) = mhz.split_once('.').unwrap_or((mhz, ""));
    let fraction = format!("{fraction:0<3}");
    format!("{}{}", whole, &fraction[..3])
        .trim_start_matches('0')
        .to_string()
}

fn digi_qso(n: u32) -> CompletedQSO {
    contest_qso(n, LOGGED_ID, &n.to_string(), &(n + 10).to_string())
}

/// A started shack log with digi selected for the shack at SELECTED.
fn selected() -> Bench {
    let mut b = Bench::started();
    b.select(Some((digi(), SELECTED)));
    b
}

// Proves: TC-010-019-P
#[test]
fn contest_qsos_since_its_selection_are_given_as_a_cabrillo_file() {
    let mut b = selected();
    let qsos = [digi_qso(1), digi_qso(2)];
    kept(&mut b, &qsos);

    let text = file_of(&mut b, &digi().id);
    assert_eq!(
        text,
        cabrillo_text(&full_header(), &[line(&qsos[0]), line(&qsos[1])])
    );
    assert!(text.contains(" 14075 DG "), "{text}");
}

// Factor: cabrilloQSO=vhfBand
// Proves: TC-010-019-P
#[test]
fn qso_from_6m_up_gives_the_band_cabrillo_name() {
    let mut b = selected();
    let q = CompletedQSO {
        band: Some("2m".into()),
        freq: Some("144.174000".into()),
        ..digi_qso(1)
    };
    kept(&mut b, std::slice::from_ref(&q));
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &[line_with(&q, "144")])
    );
}

// Factor: cabrilloQSO=beforeSelection
// Proves: TC-010-019-P
#[test]
fn qso_started_before_the_selection_is_left_out() {
    let mut b = Bench::started();
    let before = digi_qso(1);
    kept(&mut b, std::slice::from_ref(&before));
    b.select(Some((digi(), T0 + 2 * MINUTE_MS)));
    let since = digi_qso(2);
    kept(&mut b, std::slice::from_ref(&since));
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &[line(&since)])
    );
}

// Factor: cabrilloQSO=otherContest
// Proves: TC-010-019-P
#[test]
fn qso_of_another_contest_is_left_out() {
    let mut b = selected();
    let other = contest_qso(1, "CQ-WW-DIGI", "1", "2");
    let own = digi_qso(2);
    kept(&mut b, &[other, own.clone()]);
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &[line(&own)])
    );
}

// Factor: cabrilloQSO=withoutQSOExchange
// Proves: TC-010-019-P
#[test]
fn qso_without_an_exchange_has_empty_exchanges() {
    let mut b = selected();
    let q = CompletedQSO {
        contest_id: Some(LOGGED_ID.into()),
        ..qso(1)
    };
    kept(&mut b, std::slice::from_ref(&q));
    let text = file_of(&mut b, &digi().id);
    assert_eq!(text, cabrillo_text(&full_header(), &[line(&q)]));
    assert!(text.contains(&format!(
        "HB9BLA       {} {}",
        " ".repeat(13),
        left(&q.call, 12)
    )));
}

// Factor: cabrilloWindow=selectedBefore
// Proves: TC-010-019-P
#[test]
fn file_is_given_also_after_the_operator_has_selected_something_else() {
    let mut b = selected();
    let q = digi_qso(1);
    kept(&mut b, std::slice::from_ref(&q));
    b.select(Some((contest("CQWWDIGI", None), T0 + 30 * MINUTE_MS)));
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &[line(&q)])
    );
}

// Factor: cabrilloWindow=selectedAgain
// Proves: TC-010-019-P
#[test]
fn selection_again_starts_the_file_anew() {
    let mut b = selected();
    let first = digi_qso(1);
    kept(&mut b, std::slice::from_ref(&first));
    b.select(None);
    b.select(Some((digi(), T0 + 2 * MINUTE_MS)));
    let second = digi_qso(3);
    kept(&mut b, std::slice::from_ref(&second));
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &[line(&second)])
    );
}

// Proves: TC-010-019-E
#[test]
fn file_holds_the_qsos_of_every_station_of_the_shack() {
    let mut b = selected();
    b.stations(&["A", "B"]);
    let qsos = [digi_qso(1), digi_qso(2), digi_qso(3)];
    for (letter, q) in ["A", "B", "A"].iter().zip(&qsos) {
        b.complete(letter, q.clone());
    }
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &qsos.each_ref().map(line))
    );
}

// Factor: cabrilloWindow=keptOverRestart
// Proves: TC-010-019-P
#[test]
fn selection_is_kept_from_one_run_to_the_next() {
    let mut b = Bench::started();
    let before = digi_qso(1);
    kept(&mut b, std::slice::from_ref(&before));
    let at = T0 + 2 * MINUTE_MS;
    b.select(Some((digi(), at)));
    let since = digi_qso(3);
    kept(&mut b, std::slice::from_ref(&since));
    b.restart();
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &[line(&since)])
    );
}

// Factor: headerSet=false
// Proves: TC-010-019-P
#[test]
fn header_without_values_gives_empty_header_lines() {
    let mut b = selected();
    b.settings.0.borrow_mut().cabrillo_header = empty_header();
    let q = digi_qso(1);
    kept(&mut b, std::slice::from_ref(&q));
    let text = file_of(&mut b, &digi().id);
    assert_eq!(text, cabrillo_text(&empty_header(), &[line(&q)]));
    assert!(text.contains("\nLOCATION: \n"), "{text}");
}

// Factor: cabrilloAnswer=contestNeverSelected
// Proves: TC-010-019-P
#[test]
fn contest_never_selected_is_refused() {
    let mut b = selected();
    kept(&mut b, &[digi_qso(1)]);
    assert_eq!(ask(&mut b, "CQWWDIGI"), refusal("CQWWDIGI"));
    assert_eq!(
        ask(&mut b, "CQWWDIGI"),
        refusal("CQWWDIGI"),
        "a refused request changes nothing"
    );
}

// Proves: TC-010-019-E
#[test]
fn contest_without_a_qso_gives_a_file_without_a_qso_line() {
    let mut b = selected();
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &[])
    );
}

// Proves: TC-010-019-E
#[test]
fn qso_starting_at_the_selection_counts_one_second_before_does_not() {
    let mut b = Bench::started();
    let at = T0 + 3 * MINUTE_MS;
    let (date, time) = adif_date_time(at);
    let (date_before, time_before) = adif_date_time(at - 1000);
    let on = CompletedQSO {
        qso_date: date,
        time_on: time,
        ..digi_qso(1)
    };
    let before = CompletedQSO {
        qso_date: date_before,
        time_on: time_before,
        ..digi_qso(2)
    };
    kept(&mut b, &[before, on.clone()]);
    b.select(Some((digi(), at)));
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &[line(&on)])
    );
}

// Proves: TC-010-019-E
#[test]
fn qsos_stand_in_the_order_of_their_start_those_of_one_start_as_kept() {
    let mut b = selected();
    let late = digi_qso(5);
    let early = digi_qso(2);
    let same_start = CompletedQSO {
        app_wsjtrust_contact_id: uuid(102),
        call: "OK1XYZ".into(),
        ..digi_qso(2)
    };
    kept(&mut b, &[late.clone(), early.clone(), same_start.clone()]);
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(
            &full_header(),
            &[line(&early), line(&same_start), line(&late)]
        )
    );
}

// Proves: TC-010-019-E
#[test]
fn frequency_is_the_band_name_from_6m_up_else_whole_khz_cut_off() {
    let rows: [(Option<&str>, Option<&str>, &str); 8] = [
        (Some("6m"), Some("50.313000"), "50"),
        (Some("70cm"), Some("432.174000"), "432"),
        (Some("23cm"), Some("1296.174000"), "1.2G"),
        (Some("1mm"), None, "LIGHT"),
        (Some("20m"), Some("14.074999"), "14074"),
        (Some("10m"), Some("28.074000"), "28074"),
        (None, Some("7.074000"), "7074"),
        (None, None, ""),
    ];
    for (band, freq, frequency) in rows {
        let mut b = selected();
        let q = CompletedQSO {
            band: band.map(String::from),
            freq: freq.map(String::from),
            ..digi_qso(1)
        };
        kept(&mut b, std::slice::from_ref(&q));
        assert_eq!(
            file_of(&mut b, &digi().id),
            cabrillo_text(&full_header(), &[line_with(&q, frequency)]),
            "{band:?} {freq:?}"
        );
    }
}

// Proves: TC-010-019-E
#[test]
fn value_longer_than_its_width_is_written_whole() {
    let own = "HB9BLA/MM1234";
    let mut b = Bench::unstarted();
    b.set_callsign(own);
    b.start();
    b.select(Some((digi(), SELECTED)));
    let q = CompletedQSO {
        station_callsign: own.into(),
        call: "VK2XYZ/MM1234".into(),
        stx_string: Some("1234 JN47AB12XY".into()),
        srx_string: Some("5678 JO62CD34ZZ".into()),
        ..digi_qso(1)
    };
    kept(&mut b, std::slice::from_ref(&q));
    let text = file_of(&mut b, &digi().id);
    let expected = format!(
        "QSO: 14075 DG {} {} {own} 1234 JN47AB12XY VK2XYZ/MM1234 5678 JO62CD34ZZ\n",
        &format!(
            "{}-{}-{}",
            &q.qso_date[0..4],
            &q.qso_date[4..6],
            &q.qso_date[6..8]
        ),
        &q.time_on[0..4]
    );
    assert!(text.contains(&expected), "{text}");
}

/// The letters come with a log import; each stands for one character of its width.
// Proves: TC-010-019-E
#[test]
fn widths_count_characters_and_the_file_has_every_letter() {
    let mut b = selected();
    let mut header = full_header();
    header.operator_name = Some("Jürg Müßli".into());
    header.address1 = Some("Bahnhofstraße 1, 日本".into());
    b.settings.0.borrow_mut().cabrillo_header = header.clone();
    let q = CompletedQSO {
        stx_string: Some("1 Zürich".into()),
        srx_string: Some("2 Ångström".into()),
        ..digi_qso(1)
    };
    let answer = b.import(&file_of_records(&[record_of(&q)]));
    assert!(
        matches!(answer.as_slice(), [UiItem::Result(r)] if r.added == 1),
        "{answer:?}"
    );

    let text = file_of(&mut b, &digi().id);
    let ends = format!(
        " HB9BLA       1 Zürich      {} 2 Ångström   \n",
        left(&q.call, 12)
    );
    assert!(text.contains(&ends), "{text}");
    assert_eq!(text, cabrillo_text(&header, &[line(&q)]));
}

/// A changed callsign starts the shack again; until then the run goes on with that of its log.
// Factor: cabrilloWindow=callsignChangedBack, asked before the run ends
// Proves: TC-010-019-E
#[test]
fn header_is_that_of_the_settings_now_and_the_own_callsign_that_of_the_present_log() {
    let mut b = selected();
    let q = digi_qso(1);
    kept(&mut b, std::slice::from_ref(&q));
    let mut header = full_header();
    header.club = Some("Other Club".into());
    {
        let mut s = b.settings.0.borrow_mut();
        s.cabrillo_header = header.clone();
        s.callsign = "HB9XYZ".into();
    }
    let expected = cabrillo_text(&header, &[line(&q)]);
    assert_eq!(file_of(&mut b, &digi().id), expected);
}

// Factor: cabrilloWindow=callsignChangedBack
// Proves: TC-010-019-P
#[test]
fn file_of_the_first_callsign_goes_on_after_a_run_with_another() {
    let other = "DL1XYZ";
    let under_other = |n| CompletedQSO {
        station_callsign: other.into(),
        ..digi_qso(n)
    };
    let mut b = Bench::started();
    kept(&mut b, &[digi_qso(1)]);
    b.select(Some((digi(), T0 + 2 * MINUTE_MS)));
    kept(&mut b, &[digi_qso(3)]);

    b.restart_as(other);
    kept(&mut b, &[under_other(1), under_other(4)]);
    let q = under_other(4);
    let of_other = line(&q).replace(&left(SHACK_CALL, 12), &left(other, 12));
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &[of_other]),
        "since the same selection, under its own callsign"
    );

    b.restart_as(SHACK_CALL);
    kept(&mut b, &[digi_qso(5)]);
    assert_eq!(
        file_of(&mut b, &digi().id),
        cabrillo_text(&full_header(), &[line(&digi_qso(3)), line(&digi_qso(5))])
    );
}

// Proves: TC-010-019-E
#[test]
fn contest_without_an_adif_contest_id_takes_its_qsos_by_its_id() {
    let mut b = Bench::started();
    let plain = contest("NAQPRTTY", None);
    b.select(Some((plain.clone(), SELECTED)));
    let q = contest_qso(1, "NAQPRTTY", "1", "2");
    kept(&mut b, &[q.clone(), digi_qso(2)]);
    assert_eq!(
        file_of(&mut b, &plain.id),
        cabrillo_text(&full_header(), &[line(&q)])
    );
}
