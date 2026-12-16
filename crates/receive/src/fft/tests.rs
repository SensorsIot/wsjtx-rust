use super::*;

fn samples(length: usize) -> Vec<Complex> {
    let value = |k: usize| ((k * 7919 + 13) % 101) as f32 / 101.0 - 0.5;
    (0..length)
        .map(|k| Complex::new(value(k), value(3 * k + 5)))
        .collect()
}

/// The transform by its definition.
fn defined(data: &[Complex]) -> Vec<Complex> {
    let length = data.len();
    (0..length)
        .map(|k| {
            let (mut re, mut im) = (0.0, 0.0);
            for (n, value) in data.iter().enumerate() {
                let (sine, cosine) = sin_cos_turns(-((n * k % length) as f64) / length as f64);
                re += f64::from(value.re) * cosine - f64::from(value.im) * sine;
                im += f64::from(value.re) * sine + f64::from(value.im) * cosine;
            }
            Complex::new(re as f32, im as f32)
        })
        .collect()
}

fn assert_near(found: &[Complex], expected: &[Complex]) {
    assert_eq!(found.len(), expected.len());
    for (k, (a, b)) in found.iter().zip(expected).enumerate() {
        assert!((*a - *b).abs() < 2e-4, "bin {k}: {a:?} is not {b:?}");
    }
}

#[test]
fn every_factor_gives_the_transform_of_the_definition() {
    for length in [1, 2, 3, 4, 5, 7, 32, 60, 126, 210, 600] {
        let mut data = samples(length);
        let expected = defined(&data);
        Fft::new(length).forward(&mut data);
        assert_near(&data, &expected);
    }
}

#[test]
fn backward_undoes_forward() {
    let length = 4032;
    let original = samples(length);
    let mut data = original.clone();
    let mut fft = Fft::new(length);
    fft.forward(&mut data);
    fft.backward(&mut data);
    for value in &mut data {
        *value = value.scaled(1.0 / length as f32);
    }
    assert_near(&data, &original);
}

#[test]
fn the_real_transform_is_the_complex_one_of_real_samples() {
    for length in [2, 4, 6, 126, 480] {
        let real: Vec<f32> = samples(length).iter().map(|value| value.re).collect();
        let complex: Vec<Complex> = real.iter().map(|&re| Complex::new(re, 0.0)).collect();
        let mut bins = Vec::new();
        RealFft::new(length).forward(real, &mut bins);
        assert_near(&bins, &defined(&complex)[..=length / 2]);
    }
}
