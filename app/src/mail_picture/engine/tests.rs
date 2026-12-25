use super::*;

#[test]
fn a_measured_page_is_drawn_at_its_height() {
    assert_eq!(drawn_height("1234"), (1234.0, false));
    assert_eq!(drawn_height("\"880\""), (880.0, false));
    assert_eq!(drawn_height(" 42 \n"), (42.0, false));
}

#[test]
fn a_page_past_the_tallest_is_cut_there() {
    assert_eq!(drawn_height("90000"), (TALLEST, true));
    assert_eq!(drawn_height(&format!("{TALLEST}")), (TALLEST, false));
}

#[test]
fn nonsense_from_the_page_is_one_line() {
    for measured in ["", "null", "NaN", "Infinity", "-5", "0", "1e999", "abc", "\"\""] {
        assert_eq!(drawn_height(measured), (1.0, false), "{measured:?}");
    }
}
