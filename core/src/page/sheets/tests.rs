use super::*;
use crate::page::{
    Sight,
    tests::{PANE, fonts},
};

fn line(top: u32, bottom: u32) -> Piece {
    Piece { top, bottom, line: true }
}

fn whole_box(top: u32, bottom: u32) -> Piece {
    Piece { top, bottom, line: false }
}

/// Where the sheets begin and the last one ends.
fn cuts(height: u32, tallest: u32, pieces: Vec<Piece>) -> Vec<u32> {
    let sheets = cut(height, tallest, tallest, pieces).expect("sheets");
    for pair in sheets.windows(2) {
        assert_eq!(pair[0].top + pair[0].count, pair[1].top, "a gap or an overlap");
    }
    assert!(sheets.iter().all(|sheet| (1..=tallest).contains(&sheet.count)), "{sheets:?}");
    sheets.iter().map(|sheet| sheet.top).chain(sheets.last().map(|last| last.top + last.count)).collect()
}

#[test]
fn an_empty_page_has_no_sheet_and_a_short_one_has_one() {
    assert_eq!(cut(0, 100, 100, Vec::new()), Some(Vec::new()));
    assert_eq!(cuts(100, 100, vec![line(90, 110)]), [0, 100]);
    assert_eq!(cuts(101, 100, Vec::new()), [0, 100, 101]);
}

#[test]
fn a_line_is_never_cut() {
    let lines = (0..20).map(|at| line(at * 30, at * 30 + 30)).collect();
    assert_eq!(cuts(600, 100, lines), [0, 90, 180, 270, 360, 450, 540, 600]);
}

#[test]
fn neighbours_a_pixel_over_each_other_do_not_pull_the_cut_up() {
    let lines = (0..20).map(|at| line(at * 30, at * 30 + 31)).collect();
    assert_eq!(cuts(200, 100, lines), [0, 90, 180, 200]);
}

#[test]
fn a_picture_goes_whole_to_the_next_sheet_unless_it_is_taller_than_one() {
    assert_eq!(cuts(150, 100, vec![whole_box(10, 105)]), [0, 10, 110, 150]);
    assert_eq!(cuts(250, 100, vec![whole_box(10, 111)]), [0, 100, 200, 250]);
    assert_eq!(cuts(250, 100, vec![whole_box(10, 110)]), [0, 10, 110, 210, 250]);
}

#[test]
fn a_cut_moved_up_does_not_run_through_what_begins_higher() {
    assert_eq!(cuts(150, 100, vec![whole_box(40, 85), line(80, 110)]), [0, 40, 140, 150]);
}

/// Two columns whose lines never end together: there is no clean place, and a sheet for each line would be absurd.
#[test]
fn columns_out_of_step_fill_their_sheets() {
    let left = (0..50).map(|at| line(at * 20, at * 20 + 20));
    let right = (0..50).map(|at| line(at * 20 + 10, at * 20 + 30));
    let all = cuts(1000, 200, left.clone().chain(right.clone()).collect());
    assert!(all.len() <= 11, "{all:?}");
    // A picture beside them still stays whole.
    let all = cuts(1000, 200, left.chain(right).chain([whole_box(150, 250)]).collect());
    assert!(all.contains(&150), "{all:?}");
}

#[test]
fn a_page_of_too_many_sheets_is_refused() {
    let most = u32::try_from(MOST_SHEETS).expect("a count");
    assert!(cut(most * 100, 100, 100, Vec::new()).is_some());
    assert_eq!(cut(most * 100 + 1, 100, 100, Vec::new()), None);
    assert_eq!(cut(u32::MAX, u32::MAX, u32::MAX, Vec::new()).map(|sheets| sheets.len()), Some(1));
    assert_eq!(cut(100, 0, 0, Vec::new()), None);
}

fn page(body: &str, scale: f64) -> Page {
    let html = format!(
        "<!doctype html><html><head><style>body{{margin:0;font:16px/20px sans-serif}}p{{margin:0}}</style></head><body>{body}</body></html>"
    );
    Page::open(&html, &fonts(), Sight { scale, ..PANE }).expect("a page")
}

/// Rows of a page with any ink on them.
fn inked(page: &mut Page, row: u32) -> bool {
    page.paint(row, 1).iter().any(|value| *value < 250)
}

/// The places come from the page Blitz really laid out: at each cut there is paper, not a letter.
#[test]
fn lines_of_a_laid_out_page_are_found_where_they_are_painted() {
    for scale in [1.0, 2.0] {
        let words = "Many words that fill line after line, gjpqy. ".repeat(300);
        let mut page = page(&format!(r#"<div style="padding:7px;border:3px solid #fff">{words}</div>"#), scale);
        let sheets = page.sheets(130, 130).expect("sheets");
        assert!(sheets.len() > 3, "{sheets:?}");
        for sheet in sheets.iter().skip(1) {
            assert!(!inked(&mut page, sheet.top), "a line is cut at {}", sheet.top);
        }
        // The same cut a few pixels further down does run through letters.
        assert!(sheets.iter().skip(1).any(|sheet| inked(&mut page, sheet.top + 10)));
    }
}

#[test]
fn a_row_of_a_table_and_a_picture_stay_whole() {
    let row = r#"<tr><td style="height:60px">a</td><td>b</td></tr>"#;
    let table = format!(r#"<table cellspacing="0" cellpadding="0">{}</table>"#, row.repeat(6));
    for (scale, tallest, high) in [(1.0, 100, 60), (2.0, 200, 120)] {
        let sheets = page(&table, scale).sheets(tallest, tallest).expect("sheets");
        let tops: Vec<u32> = sheets.iter().map(|sheet| sheet.top).collect();
        assert_eq!(tops, [0, 1, 2, 3, 4, 5].map(|row| row * high), "at {scale}");
    }
}

/// What is left of a sheet begun already is filled, unless what the page begins with would be cut there.
#[test]
fn a_first_sheet_may_be_shorter_and_stays_empty_rather_than_cut_the_beginning() {
    let of = |first: u32, pieces: Vec<Piece>| -> Vec<(u32, u32)> {
        let sheets = cut(250, first, 100, pieces).expect("sheets");
        sheets.iter().map(|sheet| (sheet.top, sheet.count)).collect()
    };
    assert_eq!(of(40, Vec::new()), [(0, 40), (40, 100), (140, 100), (240, 10)]);
    assert_eq!(of(100, Vec::new()), [(0, 100), (100, 100), (200, 50)]);
    assert_eq!(of(0, Vec::new()), [(0, 0), (0, 100), (100, 100), (200, 50)]);
    assert_eq!(of(40, vec![whole_box(0, 60)]), [(0, 0), (0, 100), (100, 100), (200, 50)]);
    assert_eq!(of(40, vec![whole_box(0, 41)]), [(0, 40), (40, 100), (140, 100), (240, 10)]);
    assert_eq!(of(40, vec![line(0, 20), whole_box(20, 60)]), [(0, 20), (20, 100), (120, 100), (220, 30)]);
    // Two columns out of step: no cut spares every line, so a page that fits whole on the next sheet goes there.
    let columns = |lines: u32| -> Vec<Piece> { (0..lines).map(|at| line(at * 10, at * 10 + 20)).collect() };
    let short = cut(100, 80, 100, columns(9)).expect("sheets");
    assert_eq!(short, [Rows { top: 0, count: 0 }, Rows { top: 0, count: 100 }]);
    assert!(of(80, columns(24))[0].1 > 0, "a longer one is cut anyway, and fills the sheet it begins on");
    assert_eq!(cut(60, 80, 100, vec![line(50, 70)]), Some(vec![Rows { top: 0, count: 60 }]));
    // Taller than any sheet: it is cut wherever it stands.
    assert_eq!(of(40, vec![whole_box(0, 200)]), [(0, 40), (40, 100), (140, 100), (240, 10)]);
}
