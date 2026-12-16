use super::*;

fn close(value: f64, expected: f64, tolerance: f64) {
    assert!(
        (value - expected).abs() <= tolerance * expected.abs().max(1.0),
        "{value} is not {expected}"
    );
}

#[test]
fn the_functions_agree_with_the_standard_library() {
    for step in -400..=400 {
        let x = f64::from(step) / 37.0;
        let (sine, cosine) = sin_cos_turns(x);
        close(sine, (x * TAU).sin(), 1e-12);
        close(cosine, (x * TAU).cos(), 1e-12);
        close(exp(x) / x.exp(), 1.0, 1e-14);
        close(ln(x.exp()), x, 1e-14);
        close(f64::from(tanh(x as f32)), x.tanh(), 1e-7);
    }
    close(ln(1e-310), 1e-310f64.ln(), 1e-13);
    close(decibels(1000.0), 30.0, 1e-14);
    close(power_ratio(-20.0), 0.01, 1e-14);
}

#[test]
fn the_error_function_has_its_known_values() {
    close(erf(0.0), 0.0, 0.0);
    close(erf(0.5), 0.520_499_877_813_046_5, 1e-14);
    close(erf(2.0), 0.995_322_265_018_952_7, 1e-14);
    close(erf(-1.0), -0.842_700_792_949_714_9, 1e-14);
    close(erf(20.0), 1.0, 0.0);
}

#[test]
fn a_polynomial_is_found_from_its_points() {
    let wanted = [3.0, -0.25, 1e-3, 2e-7, -4e-11];
    let points: Vec<(f64, f64)> = (-500..500)
        .map(|x| (f64::from(x), polynomial(&wanted, f64::from(x))))
        .collect();
    let found = fit_polynomial(&points).expect("enough points");
    for x in [-480.0, 0.0, 333.0] {
        close(polynomial(&found, x), polynomial(&wanted, x), 1e-9);
    }
    assert_eq!(fit_polynomial(&points[..3]), None);
}

#[test]
fn a_percentile_is_a_value_of_the_sorted_list() {
    let values = [5.0, 1.0, 4.0, 2.0, 3.0];
    assert_eq!(percentile(&values, 10.0), 1.0);
    assert_eq!(percentile(&values, 40.0), 2.0);
    assert_eq!(percentile(&values, 100.0), 5.0);
}
