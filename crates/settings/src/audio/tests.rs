use super::*;

fn read(
    id: &str,
    name: &str,
    direction: AudioDirection,
    container: Option<&str>,
    usb: Option<&str>,
) -> ReadAudioEndpoint {
    ReadAudioEndpoint {
        id: id.into(),
        friendly_name: name.into(),
        direction,
        container_id: container.map(Into::into),
        usb_parent: usb.map(Into::into),
    }
}

use AudioDirection::{Input, Output};

#[test]
fn an_entry_name_has_its_blanks_made_one() {
    assert_eq!(
        entry_name("  Line   In ( USB  Audio CODEC )  "),
        "Line In (USB Audio CODEC)"
    );
    assert_eq!(entry_name("Mic\t[ 2 ]"), "Mic [2]");
}

#[test]
fn shared_names_are_numbered_by_the_byte_order_of_their_ids() {
    let endpoints = [
        read("b", "Speakers", Output, None, None),
        read("a", "Speakers", Output, None, None),
        read("c", "Speakers", Input, None, None),
    ];
    let list = entries(&endpoints, &[(Input, None), (Output, None)], &[], None);
    let labels: Vec<&str> = list.iter().map(|e| e.label.as_str()).collect();
    let numbered = |n: u32| format!("Speakers #{n}");
    assert_eq!(labels, [numbered(2), numbered(1), "Speakers".into()]);
}

#[test]
fn the_one_endpoint_at_the_radios_place_has_its_model() {
    let place = RadioPlace {
        container: Some("C1".into()),
        usb_parent: Some("usb\\hub1".into()),
        model: Some("IC-7300".into()),
    };
    let endpoints = [
        read("1", "CODEC", Input, Some("C1"), None),
        read("2", "CODEC", Output, None, Some("USB\\HUB1")),
        read("3", "Mic", Input, Some("C2"), Some("USB\\ROOT_HUB30")),
    ];
    let list = entries(
        &endpoints,
        &[(Input, None), (Output, None)],
        &[],
        Some(&place),
    );
    assert_eq!(list[0].radio_model.as_deref(), Some("IC-7300"));
    assert_eq!(list[0].label, "CODEC \u{2014} IC-7300");
    assert_eq!(list[1].radio_model.as_deref(), Some("IC-7300"));
    assert_eq!(list[2].radio_model, None);
    let root = RadioPlace {
        container: None,
        usb_parent: Some("USB\\ROOT_HUB30".into()),
        model: Some("X".into()),
    };
    assert!(entries(
        &endpoints,
        &[(Input, None), (Output, None)],
        &[],
        Some(&root)
    )
    .iter()
    .all(|e| e.radio_model.is_none()));
    let two = [
        read("1", "A", Input, Some("C1"), None),
        read("2", "B", Input, Some("C1"), None),
    ];
    assert!(
        entries(&two, &[(Input, None), (Output, None)], &[], Some(&place))
            .iter()
            .all(|e| e.radio_model.is_none())
    );
}

#[test]
fn a_named_endpoint_not_present_is_one_more_entry_last() {
    let endpoints = [read("1", "Mic", Input, None, None)];
    let last = [NamedAudioEndpoint {
        direction: Output,
        id: "gone".into(),
        name: "Old Speakers".into(),
    }];
    let list = entries(
        &endpoints,
        &[(Input, Some("lost")), (Output, Some("gone"))],
        &last,
        None,
    );
    assert_eq!(list.len(), 3);
    assert_eq!(list[1].label, "Unknown device \u{b7} not present");
    assert_eq!(list[1].name, None);
    assert_eq!(
        (list[2].label.as_str(), list[2].present),
        ("Old Speakers \u{b7} not present", false)
    );
}

#[test]
fn last_names_keep_the_names_of_the_named_endpoints_only() {
    let endpoints = [
        read("1", " Mic  1 ", Input, None, None),
        read("2", "Out", Output, None, None),
    ];
    let last = [
        NamedAudioEndpoint {
            direction: Output,
            id: "9".into(),
            name: "Gone".into(),
        },
        NamedAudioEndpoint {
            direction: Input,
            id: "old".into(),
            name: "Old".into(),
        },
    ];
    let renewed = renewed_names(
        &endpoints,
        &[(Input, Some("1")), (Output, Some("9"))],
        &last,
    );
    assert_eq!(
        renewed,
        [
            NamedAudioEndpoint {
                direction: Input,
                id: "1".into(),
                name: "Mic 1".into()
            },
            NamedAudioEndpoint {
                direction: Output,
                id: "9".into(),
                name: "Gone".into()
            },
        ]
    );
}

#[test]
fn an_empty_or_long_id_or_name_fails_the_list() {
    assert_eq!(list_of(&[read("1", "ok", Input, None, None)]), Ok(()));
    assert_eq!(
        list_of(&[read("", "ok", Input, None, None)]),
        Err(AudioEndpointFailure::AudioEndpointLimit)
    );
    assert_eq!(
        list_of(&[read("1", "   ", Input, None, None)]),
        Err(AudioEndpointFailure::AudioEndpointLimit)
    );
    let long = "x".repeat(257);
    assert_eq!(
        list_of(&[read(&long, "ok", Input, None, None)]),
        Err(AudioEndpointFailure::AudioEndpointLimit)
    );
}
