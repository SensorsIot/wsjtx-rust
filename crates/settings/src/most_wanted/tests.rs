use super::*;

#[test]
fn a_download_fails_with_the_first_detail_that_holds() {
    let body = AnswerBody {
        bytes: b"{}".to_vec(),
    };
    assert_eq!(download_body(None, None), Err("no connection".into()));
    assert_eq!(
        download_body(None, Some(&body)),
        Err("no status line".into())
    );
    assert_eq!(download_body(Some(301), None), Err("status 301".into()));
    assert_eq!(download_body(Some(200), None), Err("no body".into()));
    assert_eq!(download_body(Some(200), Some(&body)), Ok(&b"{}"[..]));
}

#[test]
fn the_rows_stand_in_the_order_of_their_rank() {
    let rows = read_most_wanted(br#"{"2": "246", "1": 3, "3": "9999"}"#).unwrap();
    assert_eq!(
        rows,
        [
            MostWantedRow {
                most_wanted_rank: 1,
                adif_number: 3
            },
            MostWantedRow {
                most_wanted_rank: 2,
                adif_number: 246
            },
            MostWantedRow {
                most_wanted_rank: 3,
                adif_number: 9999
            },
        ]
    );
    assert_eq!(unmapped(&rows), 1);
}

#[test]
fn a_body_that_is_no_list_is_refused() {
    for body in [
        &b"{}"[..],
        b"[]",
        b"{\"1\": 3, \"1\": 4}",
        b"{\"1\": 3, \"2\": 3}",
        b"{\"0\": 3}",
        b"{\"1\": 0}",
        b"{\"1\": 10000}",
        b"{\"1\": 3.0}",
        b"{\"1\": 3e0}",
        b"{\"1\": \"03\"}",
        b"{\"1\": \"+3\"}",
        b"{\"1\": \"3.0\"}",
        b"{\"01\": 3}",
        b"{\"1\": \"-3\"}",
        b"{\"x\": 3}",
        b"{\"1\": true}",
        b"\xff",
    ] {
        assert_eq!(
            read_most_wanted(body),
            None,
            "{}",
            String::from_utf8_lossy(body)
        );
    }
}

#[test]
fn the_utc_date_of_a_moment() {
    assert_eq!(utc_date(0), "1970-01-01");
    assert_eq!(utc_date(1_709_251_199_000), "2024-02-29");
    assert_eq!(utc_date(1_798_761_600_000), "2027-01-01");
}

#[test]
fn a_kept_list_is_held_to_its_form() {
    let list = MostWantedList {
        date: "2026-12-15".into(),
        rows: vec![MostWantedRow {
            most_wanted_rank: 1,
            adif_number: 3,
        }],
        unmapped: 7,
    };
    assert_eq!(kept_list(&list).map(|l| l.unmapped), Some(0));
    assert_eq!(
        kept_list(&MostWantedList {
            date: "15.12.2026".into(),
            ..list.clone()
        }),
        None
    );
    assert_eq!(
        kept_list(&MostWantedList {
            rows: Vec::new(),
            ..list
        }),
        None
    );
}
