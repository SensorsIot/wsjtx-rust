use super::*;

/// A sine in the middle of a bin of both transforms: bin 256 of 2048 points, 512 of 4096.
fn sine(amplitude: f64, samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|i| (amplitude * (i as f64 * std::f64::consts::TAU / 8.0).sin()) as f32)
        .collect()
}

#[test]
fn a_sine_of_full_scale_reads_0_dbfs_in_both_rows() {
    let mut rows = Rows::new();
    let finished = rows.take(&sine(1.0, 12_000), SampleTime(0));
    let row = &finished.rows[0];
    assert_eq!((row.first_sample, row.middle), (0, SampleTime(6000)));
    assert_eq!(row.levels[64], 120);
    assert!(row.levels[70] < 40 && row.levels[10] < 40);
    let firsts: Vec<u64> = finished.detailed.iter().map(|r| r.first_sample).collect();
    assert_eq!(firsts, [0, 2400, 4800, 7200]);
    assert_eq!(finished.detailed[1].levels[512], 120);
    assert_eq!(finished.detailed[1].middle, SampleTime(3600));
}

#[test]
fn a_row_is_the_same_however_its_samples_come_and_spans_no_break() {
    let audio = sine(0.1, 30_000);
    let mut whole = Rows::new();
    let at_once = whole.take(&audio, SampleTime(500));
    let mut cut = Rows::new();
    let mut in_parts = FinishedRows::default();
    for (number, part) in audio.chunks(1337).enumerate() {
        let finished = cut.take(part, SampleTime(500 + 1337 * number as i64));
        in_parts.rows.extend(finished.rows);
        in_parts.detailed.extend(finished.detailed);
    }
    assert_eq!(at_once, in_parts);
    assert_eq!(at_once.rows.len(), 2);

    cut.break_off(700);
    let after = cut.take(&audio, SampleTime(90_000));
    assert_eq!(after.rows[0].first_sample, 36_000);
    assert_eq!(after.detailed[0].first_sample, 31_200);
    assert_eq!(after.detailed[0].middle, SampleTime(90_000 + 500 + 1200));
}

#[test]
fn flattening_takes_the_slope_of_the_floor_away() {
    let levels: [u8; 128] = std::array::from_fn(|i| if i == 40 { 90 } else { 30 + i as u8 / 4 });
    let flat = flattened(&levels);
    assert!(flat.iter().enumerate().all(|(i, &l)| i == 40 || l <= 2));
    assert!((48..=52).contains(&flat[40]));
}
