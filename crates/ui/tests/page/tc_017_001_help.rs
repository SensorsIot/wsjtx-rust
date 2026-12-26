//! TC-017-001 'Help, notices and what the radio cannot do' (CL-017-01).

use crate::prelude::*;
use crate::server::PAGE_BUILD;
use wsjt_rust_radiocontroller::{BandOffer, RadioAbility};

/// The base run: Help opens over the screen with the keys, the pointer's acts, the version and
/// build, the notice, the licence with its text, the sources and the links to the User Guide.
// Proves: TC-017-001-P
#[test]
fn help_shows_keys_pointer_version_notice_licence_and_sources() {
    let mut page = open_base();
    page.click(&a(&control("help")));
    let help = a(&overlay("help"));
    assert!(page.visible(&help));
    let text = page.shown_text(&help);
    for part in [
        "Tab",
        "Enter",
        "Esc",
        "0.1.0",
        PAGE_BUILD,
        "independent port of WSJT-X",
        "GPL-3.0-only",
        "GNU GENERAL PUBLIC LICENSE",
        "AD1C",
        "Club Log",
        "PSK Reporter",
    ] {
        assert!(text.contains(part), "{part} in the help");
    }
    for part in ["waterfall", "Band Activity", "Rx Frequency"] {
        assert!(text.contains(part), "what the pointer does in {part}");
    }
    let entries = page.texts(&format!("{help} li"));
    assert!(
        entries.iter().any(|entry| {
            let entry = entry.to_lowercase();
            [
                "band activity",
                "ignore",
                "wanted list",
                "other button",
                "long press",
                "some browsers",
            ]
            .iter()
            .all(|part| entry.contains(part))
        }),
        "one entry names both choices in Band Activity and both ways to them, the other button \
         and the long press that only some browsers give: {entries:?}"
    );
    assert!(
        entries.iter().any(|entry| {
            let entry = entry.to_lowercase();
            ["click", "bar", "free slot", "tx"]
                .iter()
                .all(|part| entry.contains(part))
        }),
        "the click on the bar of a free slot sets the Tx offset: {entries:?}"
    );
    let guide = page.eval(&format!(
        "[...__wsjtRust.one({}).querySelectorAll('a[href]')].some(l => \
         /User Guide/.test(l.textContent) && l.href.startsWith('https://'))",
        quoted(&help)
    ));
    assert_eq!(
        guide,
        Json::Bool(true),
        "a link to WSJT-X's online User Guide"
    );
    page.assert_no_post();
}

/// The controls of station A whose help says the radio cannot do this.
fn cannot(page: &mut Page, what: &str) -> Vec<bool> {
    match page.eval(&format!(
        "__wsjtRust.all({}).filter(e => e.title === {}).map(e => e.disabled === true || \
         e.getAttribute('aria-disabled') === 'true')",
        quoted(&a("[title]")),
        quoted(&format!("The radio cannot {what}"))
    )) {
        Json::Array(flags) => flags.into_iter().map(|f| f == Json::Bool(true)).collect(),
        other => panic!("the controls: {}", other.text()),
    }
}

// Proves: TC-017-001-N
// Factor: radio=lacksFunction
#[test]
fn a_function_the_radio_cannot_do_disables_its_control_until_it_can() {
    let mut abilities = vec![
        RadioAbility::KeyOverLink,
        RadioAbility::SetPower,
        RadioAbility::Split,
        RadioAbility::DataRadioMode,
        RadioAbility::ReadAlc,
        RadioAbility::ReadPower,
        RadioAbility::ReadSwr,
    ];
    abilities.retain(|a| *a != RadioAbility::KeyOverLink);
    let mut page = open(base_with(StationValue::RadioAbilities(abilities.clone())));
    let function = in_words(&mut page, "radio_abilities", "key_over_link");
    let lacking = cannot(&mut page, &function);
    assert!(
        !lacking.is_empty(),
        "a control says the radio cannot {function}"
    );
    assert!(lacking.iter().all(|d| *d), "and is disabled");
    abilities.push(RadioAbility::KeyOverLink);
    page.station(A, vec![StationValue::RadioAbilities(abilities)]);
    page.settle();
    assert!(cannot(&mut page, &function).is_empty(), "enabled anew");
}

// Proves: TC-017-001-N
// Factor: radio=bandOutside
#[test]
fn a_band_outside_the_radio_is_disabled_until_it_is_offered_inside() {
    let offers = |outside_radio: bool| {
        let fifteen = BandOffer {
            outside_radio,
            ..offer("15m", 21_074_000)
        };
        let twenty = desired(offer("20m", 14_074_000));
        StationValue::BandOffers(vec![offer("40m", 7_074_000), twenty, fifteen])
    };
    let mut page = open(base_with(offers(true)));
    let fifteen = format!("{} option[value=\"15m\"]", a(&act("choose_band")));
    assert_eq!(page.disabled(&fifteen), Some(true));
    assert_eq!(
        page.help(&fifteen).as_deref(),
        Some("The radio cannot transmit on 15m")
    );
    page.station(A, vec![offers(false)]);
    page.settle();
    assert_eq!(page.disabled(&fifteen), Some(false), "enabled anew");
}

/// Of two offers of 40 m, whether each is disabled, and its help where it is.
fn two_of_40_m(own: BandOffer, other: BandOffer) -> [(bool, Option<String>); 2] {
    let twenty = desired(offer("20m", 14_074_000));
    let offers = StationValue::BandOffers(vec![own, other, twenty]);
    let mut page = open(base_with(offers));
    ["40m · 7.074000 MHz", "40m · 7.056000 MHz"].map(|entry| {
        let option = format!("{} option[value=\"{entry}\"]", a(&act("choose_band")));
        let disabled = page.disabled(&option).expect("the entry");
        (disabled, page.help(&option).filter(|_| disabled))
    })
}

fn cannot_transmit_on(entry: &str) -> (bool, Option<String>) {
    let help = format!("The radio cannot transmit on {entry}");
    (true, Some(help))
}

// Proves: TC-017-001-N
// Factor: radio=bandOutside
#[test]
fn of_two_offers_of_a_band_the_one_outside_the_radio_alone_is_disabled() {
    let (own, other) = (offer("40m", 7_074_000), offer("40m", 7_056_000));
    assert_eq!(
        two_of_40_m(own.clone(), outside(other.clone())),
        [(false, None), cannot_transmit_on("40m · 7.056000 MHz")]
    );
    assert_eq!(
        two_of_40_m(outside(own), other),
        [cannot_transmit_on("40m · 7.074000 MHz"), (false, None)]
    );
}

// Proves: TC-017-001-N
// Factor: radio=bandOutside
#[test]
fn two_offers_of_a_band_both_outside_the_radio_are_both_disabled() {
    let (own, other) = (offer("40m", 7_074_000), offer("40m", 7_056_000));
    assert_eq!(
        two_of_40_m(outside(own), outside(other)),
        [
            cannot_transmit_on("40m · 7.074000 MHz"),
            cannot_transmit_on("40m · 7.056000 MHz"),
        ]
    );
}
