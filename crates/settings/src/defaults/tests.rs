use super::*;
use crate::rules;

fn rig(manufacturer: &str, model: &str, serial: bool) -> HamlibRig {
    HamlibRig {
        manufacturer: manufacturer.into(),
        model_name: model.into(),
        on_serial_port: serial,
    }
}

#[test]
fn the_default_frequencies_are_wsjtx_ft8_and_ft4_rows_within_their_bands() {
    let rows = working_frequencies();
    assert_eq!(rows.len(), 37);
    assert_eq!(
        rows.iter()
            .filter(|r| r.operating_mode == OperatingMode::Ft4)
            .count(),
        12
    );
    for row in &rows {
        assert_eq!(rules::working_frequency(row, ""), Ok(()), "{row:?}");
    }
    let keys: std::collections::HashSet<String> = rows.iter().map(rules::frequency_key).collect();
    assert_eq!(keys.len(), rows.len());
}

#[test]
fn radio_list_takes_serial_rigs_once_beside_the_flexradio_models_sorted() {
    let rigs = [
        rig(" Yaesu ", " FT-991 ", true),
        rig("Hamlib", "NET rigctl", false),
        rig("Icom", "IC-7300", true),
        rig("Icom", "IC-7300", true),
        rig("Icom", "IC-705", false),
        rig("Icom", "IC-705", true),
    ];
    let list = radio_list(&rigs);
    let models: Vec<&str> = list.iter().map(|r| r.model.as_str()).collect();
    let mut sorted = models.clone();
    sorted.sort();
    assert_eq!(models, sorted);
    assert_eq!(list.len(), 15 + 3);
    assert!(models.contains(&"Yaesu FT-991"));
    assert!(!models.contains(&"Hamlib NET rigctl"));
    let ic705 = list.iter().find(|r| r.model == "Icom IC-705").unwrap();
    assert_eq!((ic705.kind, ic705.slices_offered), (RadioKind::Cat, 1));
    let flex = list.iter().find(|r| r.model == "FLEX-6700").unwrap();
    assert_eq!((flex.kind, flex.slices_offered), (RadioKind::FlexRadio, 8));
    assert!(
        models.iter().position(|m| *m == "FLEX-6400").unwrap()
            < models.iter().position(|m| *m == "FLEX-6400M").unwrap()
    );
}
