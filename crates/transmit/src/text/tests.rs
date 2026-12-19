use super::*;

fn text_on_the_air(text: &str) -> Option<String> {
    let table = HashedCallsignTable {
        hashed_callsigns: Vec::new(),
    };
    packed(&normalized(text), &table).map(|packed| packed.text)
}

#[test]
fn a_text_is_normalized() {
    assert_eq!(normalized(" cq\0 hb9bla  jn47 "), "CQ HB9BLA JN47");
    assert_eq!(normalized(" \0 "), "");
}

#[test]
fn the_length_counts_after_the_text_is_normalized() {
    let blanks = " ".repeat(40);
    assert_eq!(
        text_on_the_air(&format!("{blanks}CQ HB9BLA JN47")).as_deref(),
        Some("CQ HB9BLA JN47")
    );
    assert!(text_on_the_air(&"A".repeat(message_text_limits::MAX_CHARACTERS)).is_some());
    assert!(text_on_the_air(&"A".repeat(message_text_limits::MAX_CHARACTERS + 1)).is_none());
}

#[test]
fn a_semicolon_is_refused_unless_it_ends_the_leading_thanks() {
    assert!(text_on_the_air("TU; K1ABC W9XYZ 579 MA").is_some());
    assert!(text_on_the_air("K1ABC RR73; W9XYZ <KH1/KH7Z> -08").is_none());
    assert!(text_on_the_air("HELLO WORLD ABC;").is_none());
    assert!(text_on_the_air("TU; TU; K1ABC W9XYZ 579 MA").is_none());
}

#[test]
fn only_the_characters_that_go_out_decide_a_free_text() {
    assert_eq!(
        text_on_the_air("HELLO WORLD 12!").as_deref(),
        Some("HELLO WORLD 1")
    );
    assert!(text_on_the_air("HELLO WORLD!").is_none());
}
