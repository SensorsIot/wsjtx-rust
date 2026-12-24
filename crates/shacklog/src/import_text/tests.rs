use super::*;

/// The value of the first tag of `bytes` by the length of the tag; none where no count applies.
fn first_value(bytes: &[u8], is_own: bool) -> Option<String> {
    let text = FileText::new(bytes);
    let TagKind::Field { length, .. } = text.tags[0].kind else {
        panic!("a field's tag")
    };
    let end = text.value_end(0, length, is_own)?;
    Some(text.text(text.tags[0].end..end).to_owned())
}

#[test]
fn the_kind_of_a_tag_follows_from_what_stands_in_it() {
    let field = |name, length| Some(TagKind::Field { name, length });
    for (inside, kind) in [
        ("EOR", Some(TagKind::EndOfRecord)),
        ("eoh", Some(TagKind::EndOfHeader)),
        ("call:6", field(Name::OfRecord(0), 6)),
        ("CALL :6:s", field(Name::OfRecord(0), 6)),
        (" call:06", field(Name::OfRecord(0), 6)),
        ("ProgramID:4", field(Name::ProgramId, 4)),
        ("my name:4", field(Name::Other, 4)),
        ("x:99999999999999999999999", field(Name::Other, usize::MAX)),
        ("call 6", Some(TagKind::Malformed(0))),
        (" call:x", Some(TagKind::Malformed(0))),
        ("call:", Some(TagKind::Malformed(0))),
        ("call:6:12", Some(TagKind::Malformed(0))),
        ("call:+6", Some(TagKind::Malformed(0))),
        ("call", None),
        ("call_x 6", None),
        ("x,y:6", None),
        (":6", None),
        ("APP_LoTW_EOF", None),
        ("", None),
    ] {
        assert_eq!(tag_kind(inside), kind, "{inside}");
    }
}

#[test]
fn a_tag_begins_at_the_last_opening_before_its_end() {
    let text = FileText::new(b"a < b > <x <call:1>y > <eor>");
    let tags: Vec<_> = text
        .tags
        .iter()
        .map(|t| text.text(t.start..t.end))
        .collect();
    assert_eq!(tags, ["<call:1>", "<eor>"]);
}

#[test]
fn bytes_are_utf8_or_else_all_windows_1252() {
    let text = |bytes: &[u8]| {
        let text = FileText::new(bytes);
        text.text(0..text.len()).to_owned()
    };
    assert_eq!(text("\u{feff}Grüße".as_bytes()), "Grüße");
    assert_eq!(text(b"Gr\xfc\xdfe \x80 \x81"), "Grüße € \u{81}");
    assert_eq!(text(b"\xef\xbb\xbf\xfc"), "ü");
}

#[test]
fn a_length_counts_bytes_or_characters_whichever_applies_first() {
    for (file, value) in [
        // 1: bytes up to the next tag, before a count in characters that takes a blank.
        ("<name:7>Grüße <eor>", Some("Grüße")),
        // 2: characters up to the next tag.
        ("<name:5>Grüße \r\n<eor>", Some("Grüße")),
        ("<name:5>Grüße", Some("Grüße")),
        // 3: bytes before a comment.
        ("<name:7>Grüße a comment <eor>", Some("Grüße")),
        // 4: characters before a comment, where the bytes end inside a word.
        ("<name:5>Grüße a comment <eor>", Some("Grüße")),
        ("<name:0><eor>", Some("")),
        ("<name:2>abc <eor>", None),
        ("<name:2>aü <eor>", Some("aü")),
        ("<name:99>abc <eor>", None),
        ("<name:9>abc <eor> ", None),
        ("<name:11>a <call:1>b c <eor>", None),
        ("<name:10>a <call:1>b <eor>", None),
    ] {
        assert_eq!(
            first_value(file.as_bytes(), false).as_deref(),
            value,
            "{file}"
        );
    }
    assert_eq!(
        first_value(b"<name:5>Gr\xfc\xdfe <eor>", false).as_deref(),
        Some("Grüße")
    );
}

#[test]
fn the_own_export_counts_characters_and_takes_an_end_tag_into_a_value() {
    let file = "<comment:9>a <eor> b <eor>".as_bytes();
    assert_eq!(first_value(file, true).as_deref(), Some("a <eor> b"));
    assert_eq!(first_value(file, false), None);
    assert_eq!(first_value("<name:7>Grüße <eor>".as_bytes(), true), None);
}

#[test]
fn the_characters_are_counted_across_the_blocks_as_one_by_one() {
    let text: String = "aü€😀".repeat(BLOCK);
    let count = CharacterCount::new(&text);
    let starts: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    for from in (0..starts.len()).step_by(7) {
        for length in [0, 1, 15, 16, 17, 63, 64, 65, 200] {
            let end = match starts.get(from + length) {
                Some(end) => Some(*end),
                None => (from + length == starts.len()).then_some(text.len()),
            };
            assert_eq!(
                count.end(&text, starts[from], length),
                end,
                "{from} {length}"
            );
        }
    }
    assert_eq!(count.end(&text, text.len(), 0), Some(text.len()));
    assert_eq!(count.end(&text, text.len(), 1), None);
    assert_eq!(count.end(&text, 0, usize::MAX), None);
}

#[test]
fn the_text_behind_a_tag_ends_at_the_next_tag_without_white_space() {
    let text = FileText::new(b"<call 6> \tDL1ABC x <b> \r\n<mode:3> \n");
    assert_eq!(text.text(text.text_behind(0)), "DL1ABC x <b>");
    assert_eq!(text.text(text.text_behind(1)), "");
}
