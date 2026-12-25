//! What a browser draws and Blitz did not: each case was found by drawing made-up mails in both (docs/BLITZ.md).

use super::*;

mod lines;

const WIDE: u32 = 600;
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const WHITE: [u8; 4] = [255; 4];

/// A mail as the reader draws it, on a pane 600 pixels wide at one pixel to a CSS pixel.
struct Drawn {
    rgba: Vec<u8>,
    rows: u32,
}

impl Drawn {
    fn new(mail: &str) -> Self {
        let hinted = crate::html::hints::hints(mail);
        let html = format!(
            "<!doctype html><html><head><style>{READER_STYLE}{}</style><style>body{{margin:0;font:16px sans-serif}}\
             </style></head><body>{}</body></html>",
            hinted.style, hinted.html
        );
        let mut page = Page::open(&html, &fonts(), Sight { width: WIDE, height: 400, scale: 1.0 }).expect("a page");
        let rows = page.height();
        Self { rgba: page.paint(0, rows), rows }
    }

    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        pixel(&self.rgba, WIDE, x, y)
    }

    /// The columns of a row that have this colour, first and last.
    fn across(&self, y: u32, colour: [u8; 4]) -> Option<(u32, u32)> {
        let mut found = (0..WIDE).filter(|x| self.at(*x, y) == colour);
        found.next().map(|first| (first, found.next_back().unwrap_or(first)))
    }

    /// The rows of a column that have this colour.
    fn down(&self, x: u32, colour: [u8; 4]) -> Vec<u32> {
        (0..self.rows).filter(|y| self.at(x, *y) == colour).collect()
    }

    /// The box round everything that is not white between two columns: left, top, right, bottom.
    fn ink(&self, columns: std::ops::Range<u32>) -> Option<(u32, u32, u32, u32)> {
        let places = columns.flat_map(|x| (0..self.rows).map(move |y| (x, y)));
        places.filter(|(x, y)| self.at(*x, *y) != WHITE).fold(None, |found, (x, y)| {
            let (left, top, right, bottom) = found.unwrap_or((x, y, x, y));
            Some((left.min(x), top.min(y), right.max(x), bottom.max(y)))
        })
    }
}

#[test]
fn columns_take_the_parts_they_ask_for() {
    let two = |left: &str, right: &str| {
        let drawn = Drawn::new(&format!(
            r##"<table width="100%" cellspacing="0" cellpadding="0"><tr><td {left} bgcolor="#ff0000">a</td><td {right} bgcolor="#0000ff">a good deal more of text than in the other cell of this row</td></tr></table>"##
        ));
        drawn.across(1, RED).map(|(_, last)| last + 1)
    };
    assert_eq!(two(r#"width="50%""#, r#"width="50%""#), Some(300));
    assert_eq!(two(r#"width="30%""#, ""), Some(180));
    assert_eq!(two(r#"width="120""#, ""), Some(120));
    assert_eq!(two("", r#"width="75%""#), Some(150));
}

#[test]
fn the_lines_under_rows_are_drawn_in_a_table_whose_borders_collapse() {
    let row = r##"<tr style="border-bottom:2px solid #f00"><td bgcolor="#0000ff">a</td><td>b</td></tr>"##;
    let drawn = Drawn::new(&format!(r#"<table width="100%" style="border-collapse:collapse">{row}{row}{row}</table>"#));
    let lines = drawn.down(5, RED);
    assert_eq!(lines.len(), 6, "three lines two pixels thick: {lines:?}");
    assert_eq!(drawn.across(lines[2], RED), Some((0, WIDE - 1)), "from edge to edge, over the cells");
}

#[test]
fn a_shared_line_is_drawn_once_and_the_widest_wins() {
    let drawn = Drawn::new(
        r#"<table style="border-collapse:collapse"><tr><td style="border:none;width:50px">a</td><td style="border:1px solid #00f;border-left:4px solid #f00;width:50px">b</td><td style="border:1px solid #00f;width:50px">c</td></tr></table>"#,
    );
    let middle = drawn.rows / 2;
    let count = |colour| (0..WIDE).filter(|x| drawn.at(*x, middle) == colour).count();
    assert_eq!(count(RED), 4);
    assert_eq!(count(BLUE), 2, "one between the last two cells and one at the edge");
}

#[test]
fn a_caption_stands_over_its_table_or_under_it() {
    let table = |side: &str| {
        Drawn::new(&format!(
            "<table width=200 cellspacing=0 cellpadding=0>\n<caption style=\"background:#f00;caption-side:{side}\">words</caption>\n<tr><td bgcolor=\"#0000ff\">a</td></tr>\n</table>"
        ))
    };
    let (above, under) = (table("top"), table("bottom"));
    let tops = |drawn: &Drawn| (drawn.down(0, RED).first().copied(), drawn.down(0, BLUE).first().copied());
    let (caption, cell) = tops(&above);
    assert!(caption.is_some() && caption < cell, "{caption:?} {cell:?}");
    let (caption, cell) = tops(&under);
    assert!(cell.is_some() && cell < caption, "{caption:?} {cell:?}");
}

#[test]
fn cells_over_several_rows_and_columns_keep_their_places() {
    let drawn = Drawn::new(
        r##"<table width="300" cellspacing="0" cellpadding="0"><tr><td rowspan="2" width="100" bgcolor="#ff0000">a</td><td width="100" height="30">b</td><td width="100">c</td></tr><tr><td colspan="2" height="30" bgcolor="#0000ff">d</td></tr></table>"##,
    );
    assert_eq!(drawn.across(5, RED), Some((0, 99)));
    let last = drawn.rows - 1;
    assert_eq!(drawn.across(last, RED), Some((0, 99)));
    assert_eq!(drawn.across(last, BLUE), Some((100, 299)));
}

#[test]
fn a_cell_over_several_rows_has_no_line_through_it() {
    let drawn = Drawn::new(
        r#"<table style="border-collapse:collapse"><tr><td rowspan="2" style="border:1px solid #f00;width:60px">&nbsp;</td><td style="border:1px solid #f00;width:60px">&nbsp;</td><td style="border:1px solid #f00;width:60px">&nbsp;</td></tr><tr><td colspan="2" style="border:1px solid #f00">&nbsp;</td></tr></table>"#,
    );
    assert_eq!(drawn.down(30, RED).len(), 2, "its upper and lower lines");
    assert_eq!(drawn.down(90, RED).len(), 3, "and one more between the two beside it");
    let lower = drawn.rows - 5;
    let count = (0..WIDE).filter(|x| drawn.at(*x, lower) == RED).count();
    assert_eq!(count, 3, "nor has one over several columns: its own sides and the first cell's");
}

/// Many wide cells overflowed the counter of columns.
#[test]
fn no_row_of_wide_cells_is_too_wide() {
    let cells = r#"<td colspan="1000">a</td>"#.repeat(80);
    assert!(Drawn::new(&format!("<table><tr>{cells}</tr><tr>{cells}</tr></table>")).rows > 0);
}

#[test]
fn bullets_stand_beside_the_first_line_of_their_item() {
    let list = |item: &str| {
        Drawn::new(&format!(r#"<ul style="margin:0;padding-left:40px"><li>{item}</li></ul>"#))
            .ink(0..40)
            .expect("a bullet")
    };
    let plain = list("words");
    assert_eq!((plain.2 - plain.0, plain.3 - plain.1), (5, 5), "a disc of six pixels: {plain:?}");
    assert!(plain.1 > 5 && plain.3 < 15, "in the middle of a line of 19 pixels: {plain:?}");
    // The text lies in a box of its own when another follows it.
    assert_eq!(list("words<ul style='padding-left:200px'><li>more</li></ul>"), plain);
    assert_eq!(list("<div>words</div><div>more</div>"), plain);
    let lower = list("<div style='padding-top:30px'>words</div>");
    assert_eq!(lower, (plain.0, plain.1 + 30, plain.2, plain.3 + 30));
}

#[test]
fn a_list_written_from_the_right_has_its_marks_there() {
    for list in ["ul", "ol"] {
        let drawn =
            Drawn::new(&format!(r#"<{list} dir="rtl" style="margin:0;padding:0 40px 0 0"><li>words</li></{list}>"#));
        assert!(drawn.ink(560..600).is_some(), "{list}");
        assert_eq!(drawn.ink(0..400), None, "{list}");
    }
}

#[test]
fn lists_count_in_letters_and_roman_numerals() {
    let list = |kind: &str, last: &str| {
        let items = "<li style=\"list-style-type:none\">x</li>".repeat(3);
        Drawn::new(&format!(r#"<ol type="{kind}" style="margin:0;padding-left:60px">{items}<li {last}>x</li></ol>"#))
            .rgba
    };
    for (kind, mark) in [("a", "d. "), ("A", "D. "), ("i", "iv. "), ("I", "IV. "), ("1", "4. ")] {
        assert!(list(kind, "") == list("1", &format!("style=\"list-style-type:'{mark}'\"")), "{kind}");
    }
    assert!(list("a", "") != list("1", ""), "the marks are drawn at all");
}

#[test]
fn a_quotation_has_its_marks() {
    assert!(Drawn::new("<q>words</q>").rgba == Drawn::new("\"words\"").rgba);
}

#[test]
fn a_rule_has_the_size_and_the_colour_it_asks_for() {
    let rows = |mail: &str, colour| Drawn::new(mail).down(300, colour).len();
    assert_eq!(rows(r##"<hr size="6" color="#ff0000">"##, RED), 6);
    assert_eq!(rows(r##"<hr size="1" color="#ff0000">"##, RED), 1);
    let plain = Drawn::new(r#"<hr size="3" width="50%">"#);
    let dark = [44, 44, 44, 255];
    let top = plain.down(300, dark);
    assert_eq!(top.len(), 1, "a sunk line, dark above");
    assert_eq!(plain.across(top[0], dark), Some((149, 449)));
}

#[test]
fn raised_and_sunk_borders_are_shaded_as_in_webkit() {
    let edges = |style: &str, colour: &str| {
        let drawn = Drawn::new(&format!(r#"<div style="border:4px {style} {colour};height:20px"></div>"#));
        (drawn.at(300, 1)[0], drawn.at(300, 26)[0])
    };
    assert_eq!(edges("outset", "#808080"), (212, 44));
    assert_eq!(edges("inset", "#808080"), (44, 212));
    assert_eq!(edges("outset", "#000"), (168, 84));
    assert_eq!(edges("outset", "#eee"), (238, 154));
}

#[test]
fn a_picture_not_shown_is_a_frame_with_its_words() {
    let drawn = Drawn::new(r#"<img data-held-src="https://example.com/a.png" alt="words" width="200" height="50">"#);
    assert_eq!(drawn.ink(0..WIDE).map(|(left, _, right, _)| (left, right)), Some((0, 199)));
    let silver = [192, 192, 192, 255];
    assert_eq!(drawn.down(150, silver).len(), 2, "its upper and lower edges");
    assert_eq!(Drawn::new(r#"<img data-held-src="x" alt="" width="200" height="50">"#).ink(0..WIDE), None);
    // Pictures of one pixel only report that a mail was opened, and some are given words.
    assert_eq!(Drawn::new(r#"<img data-held-src="x" alt="words" width="1" height="1">"#).ink(0..WIDE), None);
}

#[test]
fn a_mark_is_yellow() {
    assert_eq!(Drawn::new("<mark>&nbsp;&nbsp;</mark>").at(3, 8), [255, 255, 0, 255]);
    assert_eq!(Drawn::new(r#"<mark style="background:#0f0">&nbsp;&nbsp;</mark>"#).at(3, 8), GREEN);
}

/// Signs belong to no script, and the system was asked for a font by script alone: each came out as a box.
#[test]
#[cfg(target_os = "macos")]
fn signs_no_text_font_has_are_drawn() {
    let fonts = Fonts::system();
    let draw = |text: &str| {
        let html = format!("<body style='margin:0;font:40px Helvetica'>{text}</body>");
        Page::open(&html, &fonts, Sight { width: 120, height: 60, scale: 1.0 }).expect("a page").paint(0, 60)
    };
    // No font has this one.
    let missing = draw("\u{10fffd}");
    for sign in ["\u{2709}", "\u{2605}", "\u{2776}", "\u{2714}", "\u{43f}\u{2709}"] {
        assert!(draw(sign) != missing && draw(sign) != draw(""), "{sign}");
        assert!(
            draw(sign) != draw(&sign.replace(['\u{2709}', '\u{2605}', '\u{2776}', '\u{2714}'], "\u{10fffd}")),
            "{sign}"
        );
    }
}

/// Black lines a point thick, six points apart, on white: a picture whose points are lost if only some are looked at.
fn striped(clear: bool) -> String {
    use base64::Engine;
    let picture = image::RgbaImage::from_fn(120, 120, |_, y| match (y % 6, clear) {
        (2, _) => image::Rgba([0, 0, 0, 255]),
        (_, true) => image::Rgba([255, 0, 0, 0]),
        _ => image::Rgba([255; 4]),
    });
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png.into_inner()))
}

#[test]
fn a_picture_drawn_smaller_keeps_its_thin_lines() {
    for clear in [false, true] {
        let address = striped(clear);
        let image = Drawn::new(&format!(r#"<img src="{address}" width="20" height="20" style="display:block">"#));
        let behind = Drawn::new(&format!(
            r#"<div style="width:20px;height:20px;background:url({address}) 0 0/20px 20px no-repeat"></div>"#
        ));
        for drawn in [image, behind] {
            for y in 2..18 {
                // A sixth of the points are black, so each row is a light grey, with nothing of a clear point's red.
                let [red, green, blue, _] = drawn.at(10, y);
                assert!((190..=235).contains(&red), "row {y} of a picture with clear parts {clear}: {red}");
                assert_eq!((red, red), (green, blue), "row {y}: the colour of clear points came through");
            }
        }
    }
}

#[test]
fn a_picture_that_asks_for_its_points_as_they_are_keeps_them() {
    let drawn = Drawn::new(&format!(
        r#"<img src="{}" width="20" height="20" style="display:block;image-rendering:pixelated">"#,
        striped(false)
    ));
    assert!((2..18).all(|y| matches!(drawn.at(10, y)[0], 0 | 255)));
}

#[test]
fn a_half_clear_picture_drawn_smaller_keeps_its_colour() {
    use base64::Engine;
    let mut png = std::io::Cursor::new(Vec::new());
    let picture = image::RgbaImage::from_pixel(120, 120, image::Rgba([255, 0, 0, 128]));
    picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let address = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
    let drawn = Drawn::new(&format!(
        r#"<img src="data:image/png;base64,{address}" width="20" height="20" style="display:block">"#
    ));
    let [red, green, blue, _] = drawn.at(10, 10);
    assert!(red > 250 && (120..=135).contains(&green) && green == blue, "{red} {green} {blue}");
}
