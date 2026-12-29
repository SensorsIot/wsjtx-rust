use crate::bench::*;

// Auto must answer a station calling us without recording the silent station as given up.
// Proves: TC-039-069
#[test]
fn a_caller_takes_the_place_of_an_unanswered_station() {
    let mut b = Bench::new(keys());
    b.list(vec![cq(HIS)]);
    assert_eq!(b.asked(), [called(HIS)]);
    assert_eq!(b.other().as_deref(), Some(HIS));

    b.round(vec![cq(THIRD)]);
    assert_eq!(b.asked(), [], "another CQ is no answer to us");
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.remaining(), 2);

    b.round(vec![heard(standard(OWN, OTHER, "EN37"))]);
    assert_eq!(b.asked(), [Asked::Call("HB9BLA W9XYZ EN37".into())]);
    assert_eq!(b.other().as_deref(), Some(OTHER));
    assert_eq!(b.shack.borrow().text().as_deref(), Some("W9XYZ HB9BLA -07"));
    assert_eq!(b.left(), None);
    assert!(
        b.ends().is_empty(),
        "the new start went straight to the QSO"
    );

    b.round(vec![heard(standard(OWN, THIRD, "IO91"))]);
    assert_eq!(b.asked(), [], "the new station has already called us");
    assert_eq!(b.other().as_deref(), Some(OTHER));
}
