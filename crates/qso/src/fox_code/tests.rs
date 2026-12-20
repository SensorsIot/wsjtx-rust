use super::*;

#[test]
fn the_two_forms_of_a_code_are_found_and_nothing_else() {
    let found = |content: &str| code_in(content);
    assert_eq!(
        found("K8R.920749"),
        Some(("K8R".into(), "920749".into(), false))
    );
    assert_eq!(
        found("$VERIFY$ <KH1/KH7Z> 012345"),
        Some(("KH1/KH7Z".into(), "012345".into(), true))
    );
    for none in [
        "K8R.000000",
        "K.920749",
        "KH7ZABC.920749",
        "KH1/K.920749",
        "K8R.92074",
        "K8R.92074A",
        "$VERIFY$ K8R 000000",
        "$VERIFY$ K8R 920749 X",
        "CQ K8R EM00",
    ] {
        assert_eq!(found(none), None, "{none}");
    }
}

#[test]
fn the_results_of_the_latest_period_of_each_parity_are_kept() {
    let mut checks = FoxChecks::default();
    let mut keep = |period_start_ms, fox: &str| {
        checks.keep(FoxVerificationResult {
            result: FoxCheckResult::Verified,
            fox_callsign: fox.to_string(),
            period_start_ms,
            offset_hz: 750,
        });
        let kept: Vec<_> = checks
            .results()
            .iter()
            .map(|result| result.fox_callsign.clone())
            .collect();
        kept.join(" ")
    };
    assert_eq!(keep(30_000, "A"), "A");
    assert_eq!(keep(15_000, "B"), "A B");
    assert_eq!(keep(30_000, "C"), "A B C");
    assert_eq!(keep(0, "D"), "A B C");
    assert_eq!(keep(60_000, "E"), "B E");
}
