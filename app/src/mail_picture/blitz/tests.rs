use super::*;
use crate::mail_picture::{for_a_picture, options};
use pm_light_core::print::{PrintLabels, PrintPart, sample_document};

/// The app's own font, so that a page lays out alike on a system with no fonts.
const INTER: &[u8] = include_bytes!("../../../ui/fonts/InterVariable.ttf");

fn prepared(head: &str, html: &str) -> PrintDocument {
    let part = PrintPart { marks: String::new(), head: head.into(), html: html.into() };
    PrintDocument { style: String::new(), fit: String::new(), parts: vec![part] }
}

fn picture(prepared: &PrintDocument) -> (RgbaImage, bool) {
    let picture = drawn(prepared, &Fonts::only(INTER)).expect("a picture");
    (image::load_from_memory(&picture.png).expect("a PNG").to_rgba8(), picture.cut)
}

/// The first and the last row that hold a colour.
fn rows_of(picture: &RgbaImage, colour: [u8; 3]) -> Option<(u32, u32)> {
    let mut found = picture.enumerate_pixels().filter(|(_, _, pixel)| pixel.0[..3] == colour).map(|(_, y, _)| y);
    let first = found.next()?;
    Some((first, found.last().unwrap_or(first)))
}

const RED: &str = r#"<div style="height:100px;background:#ff0000"></div>"#;
const BLUE: &str = r#"<div style="height:300px;background:#0000ff"></div>"#;

#[test]
fn the_heading_is_painted_over_the_mail_twice_as_fine() {
    let (picture, cut) = picture(&prepared(RED, BLUE));
    assert_eq!(picture.width(), 1440);
    assert!(!cut);
    let (red, blue) = (rows_of(&picture, [255, 0, 0]).unwrap(), rows_of(&picture, [0, 0, 255]).unwrap());
    assert_eq!((red.1 - red.0 + 1, blue.1 - blue.0 + 1), (200, 600));
    assert!(red.1 < blue.0, "the heading ends at {}, the mail begins at {}", red.1, blue.0);
    assert!(picture.pixels().all(|pixel| pixel.0[3] == 255), "nothing is seen through");
}

/// A mail that could restyle its heading could hide its sender, or show another.
#[test]
fn a_mails_styles_do_not_reach_its_heading() {
    let hostile =
        format!("<style>*{{display:none!important}}div,.print-head,body{{background:#00ff00!important}}</style>{BLUE}");
    let head = format!(r#"<div class="print-head">{RED}</div>"#);
    let (plain, _) = picture(&prepared(&head, ""));
    let (attacked, _) = picture(&prepared(&head, &hostile));
    let red = rows_of(&attacked, [255, 0, 0]);
    assert!(red.is_some() && red == rows_of(&plain, [255, 0, 0]));
}

#[test]
fn a_mail_taller_than_a_band_has_no_seam() {
    let (picture, _) = picture(&prepared("", r#"<div style="height:3000px;background:#0000ff"></div>"#));
    let (first, last) = rows_of(&picture, [0, 0, 255]).unwrap();
    assert_eq!(last - first + 1, 6000);
    assert!((first..=last).all(|y| picture.get_pixel(700, y).0 == [0, 0, 255, 255]));
}

#[test]
fn a_mail_past_the_tallest_is_cut_within_its_pixels() {
    let (picture, cut) = picture(&prepared(RED, r#"<div style="height:40000px;background:#0000ff"></div>"#));
    let scale = scale_for(WIDTH, TALLEST);
    assert!(cut);
    assert_eq!(picture.dimensions(), (numbers::row(WIDTH * scale), numbers::row(TALLEST * scale)));
    assert_eq!(rows_of(&picture, [0, 0, 255]).unwrap().1, picture.height() - 1, "drawn to the last row");
}

#[test]
fn what_blitz_does_not_take_gives_no_picture() {
    let deep = "<div>".repeat(600);
    assert!(drawn(&prepared("", &deep), &Fonts::only(INTER)).is_none());
    let nothing = PrintDocument { style: String::new(), fit: String::new(), parts: Vec::new() };
    assert!(drawn(&nothing, &Fonts::only(INTER)).is_none());
}

#[test]
fn the_sample_mail_is_drawn_with_its_picture() {
    let sample = for_a_picture(sample_document(&options(true), &PrintLabels::default()));
    let (picture, cut) = picture(&sample);
    let blue = picture.pixels().filter(|pixel| pixel.0 == [0x2f, 0x62, 0xdc, 255]).count();
    assert!(!cut && blue >= 128 * 128, "{blue} pixels of its blue square");
}

/// On Windows, whose letters are of another height, the line under the heading was not drawn.
#[test]
fn the_line_under_the_heading_is_drawn_wherever_it_falls() {
    let fit = sample_document(&options(true), &PrintLabels::default()).fit;
    for tenth in 0..20 {
        let above = 40.0 + f64::from(tenth) / 10.0;
        let head = format!(r#"<div class="print-head"><div style="height:{above}px"></div><hr></div>"#);
        let (picture, _) = picture(&PrintDocument { fit: fit.clone(), ..prepared(&head, "") });
        let line = rows_of(&picture, [0x88, 0x88, 0x88]).map(|(first, last)| last - first + 1);
        assert_eq!(line, Some(2), "{above} points down");
    }
}

/// A mail of plain text came out as its heading alone.
#[test]
fn a_mail_of_plain_text_is_drawn_with_its_lines() {
    let height = |text: &str| {
        let html = format!(r#"<div class="print-body"><div style="white-space:pre-wrap">{text}</div></div>"#);
        let (picture, _) = picture(&prepared("", &html));
        rows_of(&picture, [0, 0, 0]).map(|(first, last)| last - first)
    };
    let (one, three) = (height("line").expect("ink"), height("line\n\nline").expect("ink"));
    assert!(three > one + 40, "its empty line is kept: {one} and {three}");
}
