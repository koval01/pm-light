//! A mail printed without a web engine: cleaned as the app does, then laid out as a document of two mails, with their
//! headings and marks, on paper that is upright for some inputs and turned for others, and written as a PDF. What it is
//! laid out by is fuzzed faster in `page`. On a thread with `STACK` of stack, as in the app.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pm_light_core::{
    html::protect,
    page::{Fonts, Page, STACK, Sight},
    print::{
        PrintDocument, PrintLabels, PrintOptions, PrintPart,
        paper::{Paper, on_paper},
        test_sheet,
    },
};

const FONT: &[u8] = include_bytes!("../../app/ui/fonts/InterVariable.ttf");
/// Longer mails take the fuzzer's time and pass through nothing new.
const MOST: usize = 4;

fn is_short(html: &str, fonts: &Fonts) -> bool {
    let sight = Sight { width: 1_200, height: 900, scale: 2.0 };
    let sheets = Page::open(html, fonts, sight).ok().and_then(|page| page.sheets(2_000, 2_000));
    sheets.is_some_and(|sheets| sheets.len() <= MOST)
}

fn print(html: &str) {
    let fonts = Fonts::only(FONT);
    let turned = html.len() % 2 == 1;
    let html = protect(html).html;
    if !is_short(&html, &fonts) {
        return;
    }
    let options = PrintOptions { new_sheet_each: turned, hole_mark: true, ..PrintOptions::default() };
    let sheet = test_sheet(&options, &PrintLabels::default());
    let marks = sheet.parts.first().map(|part| part.marks.clone()).unwrap_or_default();
    let part = || PrintPart { marks: marks.clone(), head: "<h1>A heading</h1>".into(), html: html.clone() };
    let document = PrintDocument { parts: vec![part(), part()], ..sheet };
    let paper = if turned { Paper { width: 842.0, height: 595.0 } } else { Paper { width: 595.0, height: 842.0 } };
    if let Some(file) = on_paper(&document, &options, paper, &fonts) {
        assert!(file.starts_with(b"%PDF-"), "not a PDF");
    }
}

fuzz_target!(|html: &str| {
    std::thread::scope(|scope| {
        let work = || print(html);
        let thread = std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work).expect("a thread");
        thread.join().expect("no panic while printing");
    });
});
