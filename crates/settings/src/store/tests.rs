use super::*;
use crate::strategy::builtin_operating_strategies;

fn own(name: &str) -> OperatingStrategy {
    let mut s = builtin_operating_strategies().remove(4);
    s.name = name.into();
    s
}

fn kept(store: &Store) -> KeptShackSettings {
    match store.part(KeptPartKind::ShackSettings, &[]) {
        Some(KeptPart::ShackSettings(k)) => *k,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_saved_strategy_of_a_builtins_name_in_another_case_is_read_as_a_copy() {
    let read = read_strategies(&[
        own("default"),
        own("default copy"),
        own("Casual"),
        own("Mine"),
    ])
    .unwrap();
    assert_eq!(
        read.builtin_changes
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        ["Casual"]
    );
    let names: Vec<&str> = read.own.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["default copy 2", "default copy", "Mine"]);
    assert_eq!(
        read.renamed,
        [RenamedStrategy {
            saved_name: "default".into(),
            read_name: "default copy 2".into()
        }]
    );
}

#[test]
fn saved_strategies_beyond_their_rules_are_not_taken() {
    assert!(read_strategies(&[own("Mine"), own("MINE")]).is_none());
    assert!(read_strategies(&[own("Casual"), own("Casual")]).is_none());
    let many: Vec<OperatingStrategy> = (0..17).map(|i| own(&format!("S{i}"))).collect();
    assert!(read_strategies(&many).is_none());
    assert!(read_strategies(&many[..16]).is_some());
    let mut bad = own("Bad");
    bad.auto_keys.cq_calls = 100;
    assert!(read_strategies(&[bad]).is_none());
}

#[test]
fn nothing_kept_is_the_first_start() {
    let started = start(|_| KeptRead::Absent, || "abc1234".into(), &[]);
    let v = &started.store.values;
    assert_eq!(v.shack_id, "abc1234");
    assert_eq!(
        (v.revision, v.strategies_revision, v.wanted_list_revision),
        (0, 0, 0)
    );
    assert!(v.unusable_saved.is_empty());
    assert_eq!(v.operating_strategies, builtin_operating_strategies());
    assert_eq!(v.contests, contest_table());
    assert_eq!(v.country_file_status.source, CountryFileSource::Bundled);
    assert_eq!(kept_shack_settings_ok(&kept(&started.store)), Ok(()));
}

#[test]
fn only_the_operators_contest_file_is_a_part_also_when_it_equals_the_shipped_one() {
    let contest_part = |store: &Store| {
        store
            .all_parts(&[])
            .into_iter()
            .find(|p| matches!(p, KeptPart::ContestFile(_)))
    };
    let shipped = Store::first_start("1234567".into(), &[]);
    assert_eq!(contest_part(&shipped), None);
    let his = KeptPart::ContestFile(contest_table());
    let started = start(
        |kind| match kind {
            KeptPartKind::ContestFile => KeptRead::Read(his.clone()),
            _ => KeptRead::Absent,
        },
        || "1234567".into(),
        &[],
    );
    assert_eq!(contest_part(&started.store), Some(his));
}

#[test]
fn a_part_that_cannot_be_used_is_named_and_counts_as_never_kept() {
    let started = start(
        |kind| match kind {
            KeptPartKind::ShackSettings | KeptPartKind::CountryFile => KeptRead::Unreadable,
            KeptPartKind::WantedList => KeptRead::Read(KeptPart::WantedList {
                wanted_list: vec![WantedEntry {
                    pattern: "bad pattern".into(),
                    added_utc_ms: 0,
                }],
                wanted_list_revision: 3,
            }),
            _ => KeptRead::Absent,
        },
        || "0000001".into(),
        &[],
    );
    assert_eq!(
        started.store.values.unusable_saved,
        [
            SavedPart::ShackSettings,
            SavedPart::WantedList,
            SavedPart::CountryFile
        ]
    );
    assert_eq!(
        started.unusable,
        [
            KeptPartKind::ShackSettings,
            KeptPartKind::WantedList,
            KeptPartKind::CountryFile
        ]
    );
    assert_eq!(started.store.values.shack_id, "0000001");
    assert_eq!(started.store.values.wanted_list_revision, 0);
}

#[test]
fn kept_settings_are_taken_the_comment_only_while_it_is_retained() {
    let mut first = Store::first_start("1234567".into(), &[]);
    first.values.callsign = "HB9BLA".into();
    first.values.qso_comment = Some("73".into());
    first.values.revision = 5;
    let mut k = kept(&first);
    let read = |k: KeptShackSettings| {
        start(
            move |kind| match kind {
                KeptPartKind::ShackSettings => {
                    KeptRead::Read(KeptPart::ShackSettings(Box::new(k.clone())))
                }
                _ => KeptRead::Absent,
            },
            || panic!("no shackId drawn"),
            &[],
        )
    };
    let started = read(k.clone());
    assert_eq!(started.store.values.callsign, "HB9BLA");
    assert_eq!(started.store.values.revision, 5);
    assert_eq!(started.store.values.qso_comment, None);
    k.retain_qso_comment = true;
    assert_eq!(read(k).store.values.qso_comment.as_deref(), Some("73"));
}

#[test]
fn a_kept_value_outside_its_rule_makes_shack_settings_unusable() {
    let mut k = kept(&Store::first_start("1234567".into(), &[]));
    k.shack_id = "XYZ".into();
    assert_eq!(kept_shack_settings_ok(&k), Err("shackId".into()));
    k.shack_id = "1234567".into();
    k.web_bind = "localhost".into();
    assert_eq!(kept_shack_settings_ok(&k), Err("webBind".into()));
    k.web_bind = ShackSettings::WEB_BIND.into();
    k.slice_count = 6;
    assert_eq!(kept_shack_settings_ok(&k), Ok(()));
    let moment = || Some("2026-12-15T00:00:00Z".to_owned());
    for (contest, at, ok) in [
        (Some("ww_digi"), moment(), true),
        (Some("ww_digi"), None, false),
        (None, moment(), false),
        (Some("ww_digi"), Some("2026-12-15".into()), false),
    ] {
        k.selected_contest = contest.map(Into::into);
        k.contest_selected_at = at;
        let expected = if ok {
            Ok(())
        } else {
            Err("contestSelectedAt".into())
        };
        assert_eq!(kept_shack_settings_ok(&k), expected);
    }
}
