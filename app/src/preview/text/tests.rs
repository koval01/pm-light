use super::*;

fn joined(pieces: &[SharedString]) -> String {
    pieces.iter().map(SharedString::as_str).collect::<Vec<_>>().join("\n")
}

#[test]
fn an_ordinary_text_is_one_piece_as_it_was_written() {
    let text = "<b>one</b> &amp;\n  two\n\n";
    assert_eq!(pieces(text.as_bytes()), [text]);
    assert_eq!(pieces(b""), [""]);
}

#[test]
fn a_long_text_is_cut_at_line_ends_and_loses_nothing() {
    let text = (0..40_000).map(|n| format!("line {n} \u{e9}\u{4e2d}")).collect::<Vec<_>>().join("\n");
    let pieces = pieces(text.as_bytes());
    assert!(pieces.len() > 3 && pieces.iter().all(|piece| piece.len() <= PIECE), "{} pieces", pieces.len());
    assert!(pieces.iter().skip(1).filter(|piece| !piece.is_empty()).all(|piece| piece.starts_with("line ")));
    assert_eq!(joined(&pieces), text);
}

#[test]
fn a_line_longer_than_a_piece_is_cut_between_letters() {
    let text = "\u{4e2d}".repeat(PIECE);
    let pieces = pieces(text.as_bytes());
    assert!(pieces.len() > 3 && pieces.iter().all(|piece| piece.len() <= PIECE));
    assert_eq!(pieces.concat(), text);
}

#[test]
fn line_ends_and_the_mark_of_windows_are_not_letters() {
    assert_eq!(pieces("\u{feff}one\r\ntwo".as_bytes()), ["one\ntwo"]);
}

#[test]
fn bytes_that_are_no_text_do_no_harm() {
    assert_eq!(pieces(&[b'a', 0xff, 0xfe, b'b']), ["a\u{fffd}\u{fffd}b"]);
}

#[test]
fn tabs_lead_to_the_columns_they_did() {
    assert_eq!(pieces(b"a\tb\n12345678\tc\n\td"), ["a       b\n12345678        c\n        d"]);
    let many = "\t".repeat(ALIGNED + 1);
    assert_eq!(pieces(many.as_bytes()).concat().len(), many.len(), "a text of tabs does not grow past bounds");
}
