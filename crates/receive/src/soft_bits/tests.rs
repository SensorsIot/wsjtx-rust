use super::*;

#[test]
fn the_bits_of_a_group_take_the_best_sequence() {
    let on = |tone: usize| {
        let mut symbol = [Complex::ZERO; 4];
        symbol[tone] = Complex::new(1.0, 0.0);
        symbol
    };
    // Gray: the values 2 and 1 are sent as the tones 3 and 1.
    let powers = bit_powers(&[on(3), on(1)], &[0, 1, 3, 2]);
    assert_eq!(powers, [[1.0, 4.0], [4.0, 1.0], [4.0, 1.0], [1.0, 4.0]]);
}

#[test]
fn the_likelihoods_have_one_size() {
    let mut metrics = [7.0, -7.0, -7.0, 7.0];
    scale(&mut metrics);
    assert!((metrics[0] - SCALE).abs() < 1e-6);
    let mut silence = [0.0; 4];
    scale(&mut silence);
    assert_eq!(silence, [0.0; 4]);
}

#[test]
fn signals_do_not_lift_the_noise_floor() {
    let mut spectrum = vec![100.0; 1000];
    for bin in (50..1000).step_by(50) {
        spectrum[bin] = 1e6;
    }
    for level in noise_floor_db(&spectrum) {
        assert!((level - 20.65).abs() < 1e-3, "{level}");
    }
}
