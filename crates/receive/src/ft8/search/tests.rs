use super::*;

#[test]
fn neighbouring_steps_are_near_duplicates_where_single_precision_puts_them_closer() {
    // The lags of two neighbouring bins that stay in the list when the first is the stronger.
    let kept = |strong: i64, weak: i64| -> usize {
        let peaks = [(1.0, 0), (1.0, 0), (5.0, strong), (4.0, weak)];
        let peaks = peaks.map(|(sync, lag)| [Peak { sync, lag }; 2]);
        let list = listed(&peaks, 100, 1.3);
        list.iter().filter(|c| c.sync > 0.0).count()
    };
    assert_eq!(kept(4, 4), 1);
    assert_eq!(kept(4, 5), 1);
    assert_eq!(kept(3, 4), 2);
    assert_eq!(kept(3, 5), 2);
}
