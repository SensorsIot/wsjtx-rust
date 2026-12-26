use wsjt_rust_settings::SplitOperation;

use super::*;

fn settings() -> RadioControllerSettings {
    RadioControllerSettings {
        radio: None,
        cat_place: None,
        slice_count: 1,
        split: SplitOperation::NoSplit,
        working_frequencies: Vec::new(),
        station_records: Vec::new(),
        input_audio_endpoint: None,
        output_audio_endpoint: None,
        remember_tune_level: false,
        kept_audio_drives: Vec::new(),
        kept_tune_levels: Vec::new(),
        kept_tx_powers: Vec::new(),
        kept_common_audio_drive: -20,
        gui_client: None,
        flex_radio_address: None,
        flex_discovery_address: None,
        flex_register_port: None,
    }
}

fn remembering() -> Levels {
    let mut s = settings();
    s.remember_tune_level = true;
    Levels::new(&s)
}

fn reading(alc: i64, po_pct: i64, swr_times_ten: i64) -> MeterReadings {
    MeterReadings {
        alc: Some(alc),
        po_pct: Some(po_pct),
        swr_times_ten: Some(swr_times_ten),
    }
}

fn power(levels: &mut Levels, band: &str, power_pct: i64) {
    levels.set_tx_power(&SetTxPower {
        band: band.to_owned(),
        power_pct,
    });
}

const NO_ALC: MeterReadings = MeterReadings {
    alc: None,
    po_pct: None,
    swr_times_ten: Some(11),
};

#[test]
fn a_correction_moves_one_step_at_each_edge() {
    let limit = level_monitor::ALC_LIMIT_PCT;
    let target = level_monitor::TARGET_PCT;
    for (alc, po, moved) in [
        (limit, 100, 0),
        (limit + 1, 100, -1),
        (0, target, 0),
        (0, target - 1, 1),
        (limit - 1, target - 1, 1),
        (limit, target - 1, 0),
    ] {
        let mut levels = Levels::new(&settings());
        power(&mut levels, "20m", 100);
        assert!(!levels.transmission_read(reading(alc, po, 11), Some("20m")));
        assert_eq!(levels.common_audio_drive, -20 + moved, "alc {alc} po {po}");
    }
    let mut levels = Levels::new(&settings());
    power(&mut levels, "20m", 50);
    levels.transmission_read(reading(0, 51, 11), Some("20m"));
    assert_eq!(levels.common_audio_drive, -21);
    // At 50 % the target is 45 %.
    levels.transmission_read(reading(limit - 1, 45, 11), Some("20m"));
    assert_eq!(levels.common_audio_drive, -21);
    levels.transmission_read(reading(limit - 1, 44, 11), Some("20m"));
    assert_eq!(levels.common_audio_drive, -20);
    // Without the band nothing moves; without its output power the target counts against 100.
    levels.transmission_read(reading(0, 1, 11), None);
    assert_eq!(levels.common_audio_drive, -20);
    levels.transmission_read(reading(0, target, 11), Some("40m"));
    assert_eq!(levels.common_audio_drive, -20);
    levels.transmission_read(reading(0, target - 1, 11), Some("40m"));
    assert_eq!(levels.common_audio_drive, -19);
}

#[test]
fn a_level_is_kept_for_each_band_whatever_its_output_power() {
    let mut levels = remembering();
    levels.band_became("20m");
    power(&mut levels, "20m", 50);
    assert_eq!(levels.counting_db(Some("20m")), -20);
    let limit = level_monitor::ALC_LIMIT_PCT;
    levels.transmission_read(reading(limit + 1, 50, 11), Some("20m"));
    assert_eq!(levels.counting_db(Some("20m")), -21);
    // Another output power keeps the band's entry and adds none.
    power(&mut levels, "20m", 100);
    assert_eq!(levels.counting_db(Some("20m")), -21);
    // A band taken without an entry takes commonAudioDrive; one with an entry keeps its own.
    levels.band_became("40m");
    levels.transmission_read(reading(0, 10, 11), Some("40m"));
    levels.band_became("20m");
    let entries: Vec<_> = levels
        .audio_drives
        .iter()
        .map(|e| (e.band.as_str(), e.drive_db))
        .collect();
    assert_eq!(entries, [("20m", -21), ("40m", -20)]);
}

#[test]
fn a_level_lowered_right_after_it_was_raised_is_the_bands_ceiling() {
    let mut levels = remembering();
    levels.band_became("20m");
    levels.band_became("40m");
    power(&mut levels, "20m", 100);
    power(&mut levels, "40m", 100);
    let up = reading(0, 10, 11);
    let down = reading(20, 100, 11);
    levels.transmission_read(up, Some("20m"));
    levels.transmission_read(down, Some("20m"));
    levels.transmission_read(up, Some("20m"));
    assert_eq!(levels.counting_db(Some("20m")), -20);
    // Another band has no ceiling by it.
    levels.transmission_read(up, Some("40m"));
    assert_eq!(levels.counting_db(Some("40m")), -19);
    // Another output power ends it and keeps the band's level.
    power(&mut levels, "20m", 90);
    assert_eq!(levels.counting_db(Some("20m")), -20);
    levels.transmission_read(up, Some("20m"));
    assert_eq!(levels.counting_db(Some("20m")), -19);
}

#[test]
fn a_warning_comes_with_its_third_reading_and_goes_with_the_first_without() {
    let mut levels = Levels::new(&settings());
    power(&mut levels, "20m", 100);
    let bad = reading(
        level_monitor::ALC_HIGH_PCT,
        level_monitor::PO_LOW_PCT - 1,
        level_monitor::SWR_HIGH_X10,
    );
    for _ in 1..level_monitor::CONSECUTIVE_READINGS {
        levels.transmission_read(bad, Some("20m"));
        assert!(levels.warnings().is_empty());
    }
    levels.transmission_read(bad, Some("20m"));
    assert_eq!(
        levels.warnings(),
        [
            LevelWarning::AlcHigh,
            LevelWarning::PoLow,
            LevelWarning::SwrHigh
        ]
    );
    levels.transmission_read(NO_ALC, Some("20m"));
    assert!(levels.warnings().is_empty());
}

#[test]
fn a_finding_ends_by_the_first_rule_that_applies() {
    let fault = level_finding::SWR_FAULT_X10;
    let ended = ToneGoes::Ends(TransmitterRefusal::FindingEnded);
    let start = level_finding::START_DB;
    let limit = level_monitor::ALC_LIMIT_PCT;
    let mut silent = reading(5, 10, fault);
    silent.alc = None;
    for (read, goes, result, level) in [
        (NO_ALC, ended, Some(LevelResult::NoAlc), -20),
        (silent, ToneGoes::SwrFault, Some(LevelResult::NoAlc), -20),
        (
            reading(5, 10, fault),
            ToneGoes::SwrFault,
            Some(LevelResult::HighSwr),
            -20,
        ),
        (
            reading(limit + 1, 51, 11),
            ended,
            Some(LevelResult::AlcBeforeTarget),
            start - STEP_DB,
        ),
        (
            reading(limit, 51, 11),
            ended,
            Some(LevelResult::LevelSet),
            start - STEP_DB,
        ),
        (
            reading(limit, 45, 11),
            ended,
            Some(LevelResult::LevelSet),
            start,
        ),
        (reading(limit, 44, 11), ToneGoes::OnSettling, None, -20),
    ] {
        let mut levels = Levels::new(&settings());
        power(&mut levels, "20m", 50);
        levels.finding_begins();
        levels.tone_begins(true, Some("20m".to_owned()));
        assert_eq!(levels.tone_read(read), goes, "{read:?}");
        assert_eq!(levels.result, result, "{read:?}");
        assert_eq!(levels.common_audio_drive, level, "{read:?}");
        let warned = levels.warnings().contains(&LevelWarning::PowerNotReached);
        assert_eq!(
            warned,
            result == Some(LevelResult::AlcBeforeTarget),
            "{read:?}"
        );
    }
}

#[test]
fn power_not_reached_lasts_until_the_next_finding_or_a_level_set() {
    let mut levels = Levels::new(&settings());
    let over = reading(level_monitor::ALC_LIMIT_PCT + 1, 10, 11);
    let begin = |levels: &mut Levels| {
        levels.finding_begins();
        levels.tone_begins(true, Some("20m".to_owned()));
    };
    begin(&mut levels);
    levels.tone_read(over);
    levels.tone_ended();
    assert_eq!(levels.warnings(), [LevelWarning::PowerNotReached]);
    levels.band_became("40m");
    assert_eq!(levels.warnings(), [LevelWarning::PowerNotReached]);
    begin(&mut levels);
    assert!(levels.warnings().is_empty());
    levels.tone_read(over);
    levels.tone_ended();
    levels.take_meters(NO_ALC);
    levels.set_audio_drive(&SetAudioDrive {
        band: "20m".to_owned(),
        drive_db: -10,
    });
    assert!(levels.warnings().is_empty());
}

#[test]
fn a_finding_without_alc_drive_goes_to_the_top() {
    let mut levels = Levels::new(&settings());
    levels.finding_begins();
    levels.tone_begins(true, Some("20m".to_owned()));
    for _ in level_finding::START_DB..LEVEL_MAX_DB {
        assert_eq!(levels.tone_read(reading(0, 5, 11)), ToneGoes::OnSettling);
    }
    assert_eq!(levels.tone_level(), Some(LEVEL_MAX_DB));
    levels.tone_read(reading(0, 5, 11));
    assert_eq!(levels.result, Some(LevelResult::MaxWithoutAlc));
    assert_eq!(levels.common_audio_drive, LEVEL_MAX_DB);
}

#[test]
fn a_tune_clears_an_swr_fault_at_its_own_level_only() {
    let mut levels = Levels::new(&settings());
    let clean = reading(0, 5, level_finding::SWR_FAULT_X10 - 1);
    // At the power target: the reading moves no level.
    let fault = reading(0, level_monitor::TARGET_PCT, level_finding::SWR_FAULT_X10);
    assert!(levels.transmission_read(fault, Some("20m")));
    levels.tone_begins(false, Some("20m".to_owned()));
    assert_eq!(levels.tone_level(), Some(level_finding::START_DB));
    for _ in level_finding::START_DB..-20 {
        assert_eq!(levels.tone_read(clean), ToneGoes::OnSettling);
        assert!(levels.swr_fault);
    }
    assert_eq!(levels.tone_level(), Some(-20));
    assert_eq!(levels.tone_read(clean), ToneGoes::On);
    assert!(!levels.swr_fault);
}

#[test]
fn a_level_set_during_a_tone_goes_where_the_memory_says() {
    let set = |drive_db| SetAudioDrive {
        band: "20m".to_owned(),
        drive_db,
    };
    // rememberTuneLevel with the counting level after the tone and the tune entry: the band's own
    // level counts again after the tone either way.
    for (tune, counting, tune_level) in [(false, -20, None), (true, -20, Some(-5))] {
        let mut s = settings();
        s.remember_tune_level = tune;
        let mut levels = Levels::new(&s);
        levels.band_became("20m");
        levels.take_meters(NO_ALC);
        levels.tone_begins(false, Some("20m".to_owned()));
        levels.set_audio_drive(&set(-5));
        assert_eq!(levels.tone_level(), Some(-5));
        levels.tone_ended();
        assert_eq!(levels.counting_db(Some("20m")), counting, "{tune}");
        assert_eq!(
            entry(&levels.tune_levels, "20m").map(|e| e.drive_db),
            tune_level,
            "{tune}"
        );
    }
}

#[test]
fn a_level_is_taken_in_manual_and_within_its_range_only() {
    let set = |levels: &mut Levels, drive_db| {
        levels.set_audio_drive(&SetAudioDrive {
            band: "20m".to_owned(),
            drive_db,
        });
        levels.common_audio_drive
    };
    let mut levels = Levels::new(&settings());
    assert_eq!(set(&mut levels, -5), -20);
    levels.take_meters(NO_ALC);
    assert_eq!(set(&mut levels, LEVEL_MAX_DB + 1), -20);
    assert_eq!(set(&mut levels, LEVEL_MIN_DB - 1), -20);
    assert_eq!(set(&mut levels, LEVEL_MIN_DB), LEVEL_MIN_DB);
    assert_eq!(set(&mut levels, LEVEL_MAX_DB), LEVEL_MAX_DB);
}

#[test]
fn only_what_changed_and_is_remembered_is_kept() {
    let mut levels = Levels::new(&settings());
    levels.band_became("20m");
    power(&mut levels, "20m", 50);
    assert!(matches!(
        levels.changes_to_keep()[..],
        [
            SettingChange::KeptAudioDrives(_),
            SettingChange::KeptTxPowers(_)
        ]
    ));
    // A band with an entry adds none.
    levels.band_became("20m");
    assert!(levels.changes_to_keep().is_empty());
    // The Tune levels while their memory is off are not kept; it coming on keeps them.
    levels.take_meters(NO_ALC);
    levels.tone_begins(false, Some("20m".to_owned()));
    levels.tone_ended();
    assert!(levels.changes_to_keep().is_empty());
    levels.remember(true);
    assert!(matches!(
        levels.changes_to_keep()[..],
        [SettingChange::KeptTuneLevels(_)]
    ));
    levels.remember(true);
    assert!(levels.changes_to_keep().is_empty());
}
