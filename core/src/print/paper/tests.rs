use super::{super::PrintPart, *};
use crate::{
    page::STACK,
    print::{FoldMarks, PrintLabels, sample_document, test_sheet},
};

const INTER: &[u8] = include_bytes!("../../../../app/ui/fonts/InterVariable.ttf");
const A4: Paper = Paper { width: 595.28, height: 841.89 };

fn on_a_worker<T: Send + 'static>(work: impl FnOnce(&Fonts) -> T + Send + 'static) -> T {
    let work = move || work(&Fonts::only(INTER));
    std::thread::Builder::new().stack_size(STACK).spawn(work).expect("a thread").join().expect("no panic")
}

/// Mails that hold these, printed: how many sheets they took.
fn sheets(mails: &[&str], options: PrintOptions, paper: Paper) -> Option<usize> {
    let part = |html: &&str| PrintPart {
        marks: String::new(),
        head: r#"<div class="print-head"><h1>Head</h1></div>"#.into(),
        html: (*html).into(),
    };
    let document = PrintDocument { parts: mails.iter().map(part).collect(), ..sample(&options) };
    let file = on_a_worker(move |fonts| on_paper(&document, &options, paper, fonts))?;
    Some(file.windows(9).filter(|window| *window == b"/MediaBox").count())
}

fn sample(options: &PrintOptions) -> PrintDocument {
    sample_document(options, &PrintLabels::default())
}

fn box_of(mm: u32) -> String {
    format!(r#"<div style="height:{mm}mm"></div>"#)
}

#[test]
fn a_mail_begins_a_sheet_of_its_own_only_when_asked_to() {
    let mails = ["<p>one</p>", "<p>two</p>", "<p>three</p>"];
    assert_eq!(sheets(&mails, PrintOptions::default(), A4), Some(3));
    assert_eq!(sheets(&mails, PrintOptions { new_sheet_each: false, ..PrintOptions::default() }, A4), Some(1));
}

/// A4 has 263 mm between its margins, and a heading takes less than twenty of them.
#[test]
fn a_mail_goes_on_under_its_heading_and_over_as_many_sheets_as_it_needs() {
    for (mm, wanted) in [(230, 1), (257, 2), (300, 2), (540, 3)] {
        assert_eq!(sheets(&[&box_of(mm)], PrintOptions::default(), A4), Some(wanted), "{mm} mm");
    }
}

#[test]
fn a_mail_begins_on_the_next_sheet_when_little_is_left_of_this_one() {
    let options = || PrintOptions { new_sheet_each: false, ..PrintOptions::default() };
    assert_eq!(sheets(&[&box_of(150), "<p>two</p>"], options(), A4), Some(1));
    // The second heading alone would fit into what is left here, about 15 mm and then about 25.
    assert_eq!(sheets(&[&box_of(230), ""], options(), A4), Some(2));
    assert_eq!(sheets(&[&box_of(220), ""], options(), A4), Some(1));
    // Under that heading are about 15 mm: a short mail ends there, and a long one begins on a whole sheet.
    assert_eq!(sheets(&[&box_of(220), "<p>two</p>"], options(), A4), Some(1));
    assert_eq!(sheets(&[&box_of(220), &box_of(270)], options(), A4), Some(3));
}

#[test]
fn what_cannot_be_printed_whole_is_not_printed_at_all() {
    let endless = box_of(u32::try_from(MOST_SHEETS).expect("a count") * 300);
    assert_eq!(sheets(&["<p>one</p>", &endless], PrintOptions::default(), A4), None);
    let deep = "<div>".repeat(crate::page::DEEPEST + 10);
    assert_eq!(sheets(&["<p>one</p>", &deep], PrintOptions::default(), A4), None);
    let blurred = r#"<div style="filter:blur(4px)">words</div><p>after</p>"#;
    assert_eq!(sheets(&["<p>one</p>", blurred], PrintOptions::default(), A4), None);
    let shadow = r#"<div style="box-shadow:0 0 9px #000">words</div>"#;
    assert_eq!(sheets(&["<p>one</p>", shadow], PrintOptions::default(), A4), Some(2));
    for side in [0.0, -595.0, 199.0, 5_001.0, f64::NAN, f64::INFINITY] {
        assert_eq!(sheets(&["<p>one</p>"], PrintOptions::default(), Paper { width: side, ..A4 }), None, "{side}");
        assert_eq!(sheets(&["<p>one</p>"], PrintOptions::default(), Paper { height: side, ..A4 }), None, "{side}");
    }
    assert_eq!(sheets(&["<p>one</p>"], PrintOptions::default(), Paper { width: 200.0, height: 200.0 }), Some(1));
}

#[test]
fn text_lies_between_the_margins() {
    // 170 by 263 mm.
    assert_eq!(A4.text(), Some(Sight { width: 1_927, height: 2_982, scale: SCALE }));
    let at = |used: u32| [place(used).left, place(used).top].map(|points| (points * 100.0).round() / 100.0);
    assert_eq!(at(0), [62.36, 51.02]);
    assert_eq!(at(400), [62.36, 151.02]);
}

#[test]
fn the_foot_of_a_sheet_is_left_free_to_the_row() {
    let (tallest, gap, least) = (2_982, 90, 226);
    assert_eq!(after_gap(100, tallest), Some(190));
    assert_eq!(after_gap(tallest - gap - least, tallest), Some(tallest - least));
    assert_eq!(after_gap(tallest - gap - least + 1, tallest), None);
    assert_eq!(room(0, 9_999, tallest), tallest);
    assert_eq!(room(tallest - least, 9_999, tallest), least);
    assert_eq!(room(tallest - least + 1, least, tallest), 0);
    assert_eq!(room(tallest - least + 1, least - 1, tallest), least - 1);
}

#[test]
fn the_marks_are_on_the_sheet() {
    let file = |hole_mark: bool| {
        let options = PrintOptions { hole_mark, ..PrintOptions::default() };
        let document = test_sheet(&options, &PrintLabels::default());
        on_a_worker(move |fonts| on_paper(&document, &options, A4, fonts)).expect("a file")
    };
    assert_eq!(file(true), file(true));
    assert_ne!(file(true), file(false));
}

/// The rows of the marks' page with ink on them at `x_mm` from the paper's left edge, in millimetres from its top.
fn inked(options: PrintOptions, x_mm: f64) -> Vec<f64> {
    on_a_worker(move |fonts| {
        let document = test_sheet(&options, &PrintLabels::default());
        let marks = super::super::marks(&options);
        let mut page = A4.marks(&document, &marks, fonts).expect("a page");
        let (width, height) = (page.sight().width, page.sight().height);
        assert_eq!((width, height), (2_381, 3_367), "as large as the paper");
        let pixels = page.paint(0, height);
        let row = usize::try_from(width).expect("a width") * 4;
        let at = usize::try_from(dots(x_mm)).expect("a place") * 4;
        let dark = pixels.chunks(row).enumerate().filter(|(_, row)| row[at] < 128);
        dark.map(|(row, _)| f64::from(u32::try_from(row).expect("a row")) * 25.4 / 96.0 / SCALE).collect()
    })
}

#[test]
fn marks_land_where_din_5008_wants_them() {
    let options = || PrintOptions { fold_marks: FoldMarks::A, hole_mark: true, ..PrintOptions::default() };
    for shift in [0.0, 2.0, -3.0] {
        let found = inked(PrintOptions { shift_mm: shift, ..options() }, 8.0);
        for wanted in [87.0 + shift, 148.5 + shift, 192.0 + shift] {
            assert!(found.iter().any(|row| (row - wanted).abs() < 0.2), "{wanted}: {found:?}");
        }
        assert!(found.iter().all(|row| [87.0, 148.5, 192.0].iter().any(|at| (row - at - shift).abs() < 0.5)));
    }
    // From 6 mm on: 7 mm long at a fold, and 10 mm at the hole.
    assert!(inked(options(), 5.5).is_empty());
    assert!(inked(options(), 14.5).iter().all(|row| (row - 148.5).abs() < 0.5));
    assert!(!inked(options(), 14.5).is_empty());
    assert!(inked(options(), 17.0).is_empty());
}

#[test]
fn the_sample_and_the_test_sheet_are_written() {
    for grayscale in [false, true] {
        let options = PrintOptions { grayscale, fold_marks: FoldMarks::B, ..PrintOptions::default() };
        for document in [sample(&options), test_sheet(&options, &PrintLabels::default())] {
            let options = options.clone();
            let file = on_a_worker(move |fonts| on_paper(&document, &options, A4, fonts)).expect("a file");
            assert!(file.starts_with(b"%PDF-"));
        }
    }
}

/// The mail is the same and only the choice differs: its picture is what loses its colours.
#[test]
fn pictures_lose_their_colours_when_asked_to() {
    let file = |grayscale: bool| {
        let options = PrintOptions { grayscale, ..PrintOptions::default() };
        let document = sample(&PrintOptions::default());
        on_a_worker(move |fonts| on_paper(&document, &options, A4, fonts)).expect("a file")
    };
    assert_eq!(file(false), file(false));
    assert_ne!(file(false), file(true));
}
