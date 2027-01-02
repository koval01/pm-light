//! Text a mail's styles make: one string in a style sheet stands in the page once for every element it fits.

use super::*;
use blitz_dom::MOST_GENERATED_TEXT;

const PANE: Sight = Sight { width: 400, height: 300, scale: 1.0 };

fn page(style: &str, body: &str) -> Page {
    Page::open(&format!("<!doctype html><style>{style}</style><body>{body}"), &fonts(), PANE).expect("a page")
}

/// As much as fits, and then nothing: never a part of a string.
fn held_to_the_limit(made: usize, each: usize) {
    assert!(made <= MOST_GENERATED_TEXT && made > MOST_GENERATED_TEXT - each, "{made} bytes of {each} each");
}

#[test]
fn text_before_and_after_elements_is_held_to_the_limit() {
    let text = "a ".repeat(500);
    let elements = "<p>x</p>".repeat(MOST_GENERATED_TEXT / 1000 + 50);
    for rule in ["p::before", "p::after"] {
        held_to_the_limit(page(&format!("{rule}{{content:'{text}'}}"), &elements).document.generated_text(), 1000);
    }
    let put_together = format!("p{{--a:'{text}'}}p::before{{content:var(--a) var(--a)}}");
    held_to_the_limit(page(&put_together, &elements).document.generated_text(), 2000);
}

#[test]
fn the_marks_of_lists_are_held_to_the_limit() {
    let mark = "b".repeat(1000);
    let items = "<li>x".repeat(MOST_GENERATED_TEXT / 1000 + 50);
    for place in ["inside", "outside"] {
        let style = format!("li{{list-style-type:'{mark}';list-style-position:{place}}}");
        held_to_the_limit(page(&style, &format!("<ul>{items}</ul>")).document.generated_text(), 1000);
    }
}

#[test]
fn a_string_of_too_many_parts_is_left_out() {
    let parts = |count: usize| format!("p::before{{content:{}}}", "'a' ".repeat(count));
    assert_eq!(page(&parts(100), "<p>x").document.generated_text(), 100);
    assert_eq!(page(&parts(101), "<p>x").document.generated_text(), 0);
}

/// A page laid out again counts what it has now, and not what it once had.
#[test]
fn what_is_made_anew_is_counted_once() {
    let style = "p::before{content:'wide '}li{list-style-type:'mark'}\
        @media(max-width:300px){p::before{content:'a narrow one '}li::after{content:'more'}}";
    let mut page = page(style, "<p>x<p>y<ul><li>a<li>b</ul>");
    let wide = page.document.generated_text();
    assert_eq!(wide, 2 * 5 + 2 * 4);
    for _ in 0..3 {
        page.resize(Sight { width: 200, ..PANE });
        assert_eq!(page.document.generated_text(), 2 * 13 + 2 * 4 + 2 * 4);
        page.resize(PANE);
        assert_eq!(page.document.generated_text(), wide);
    }
}
