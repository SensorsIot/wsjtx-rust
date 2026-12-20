use super::*;

#[test]
fn a_repeat_counts_the_newest_entry_of_its_direction() {
    let mut dialogue = Dialogue::default();
    dialogue.enter_transmitted("A B -05", 0);
    dialogue.enter_received("B A JN47", -3, 15_000);
    dialogue.enter_transmitted("A B -05", 30_000);
    dialogue.enter_received("B A JN47", -7, 45_000);
    let [own, other] = dialogue.entries() else {
        panic!("one entry of each direction");
    };
    assert_eq!((own.count, own.period_start_ms, own.snr_db), (2, 0, None));
    assert_eq!(
        (other.count, other.period_start_ms, other.snr_db),
        (2, 15_000, Some(-7))
    );
}

#[test]
fn a_new_count_opens_a_new_entry_of_the_same_message() {
    let mut dialogue = Dialogue::default();
    dialogue.enter_transmitted("<PJ4/A> B 1A EMA", 0);
    assert_eq!(dialogue.count_of("PJ4/A B 1A EMA"), 1);
    dialogue.close_own();
    assert_eq!(dialogue.count_of("PJ4/A B 1A EMA"), 0);
    dialogue.enter_transmitted("<PJ4/A> B 1A EMA", 30_000);
    assert_eq!(dialogue.entries().len(), 2);
    assert_eq!(dialogue.count_of("PJ4/A B 1A EMA"), 1);
}

#[test]
fn the_oldest_entry_goes_at_the_bound() {
    let mut dialogue = Dialogue::default();
    for number in 0..=dialogue_limits::MAX_ENTRIES {
        dialogue.enter_transmitted(&number.to_string(), 0);
    }
    assert_eq!(dialogue.entries().len(), dialogue_limits::MAX_ENTRIES);
    assert_eq!(dialogue.entries()[0].text, "1");
}
