//! A mail laid out and painted by the app's own engine (Blitz), as it is when the system's webview is not used: the
//! HTML cleaned first, as the app does, then opened at a small and a large size and painted, into pixels and onto the
//! sheets of a PDF, as it is printed, which leave no gap and do not overlap. A short one is then printed as a document of
//! two mails, with their headings and marks, on paper upright and turned. As in the app, on one thread with `STACK`
//! of stack, which the limits of `page.rs` count on.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pm_light_core::{
    html::protect,
    page::{
        Fonts, Page, STACK, Sight,
        pdf::{Pdf, Place},
    },
    print::{
        PrintDocument, PrintLabels, PrintOptions, PrintPart,
        paper::{Paper, on_paper},
        test_sheet,
    },
};
use std::sync::{
    LazyLock, Mutex,
    mpsc::{Receiver, Sender, channel},
};

const FONT: &[u8] = include_bytes!("../../app/ui/fonts/InterVariable.ttf");

/// The worker's ends: a page goes in, and a word comes back once it was drawn. A panic on the worker closes them, and
/// the fuzzer reports it as the crash it is.
static WORKER: LazyLock<Mutex<(Sender<String>, Receiver<()>)>> = LazyLock::new(|| {
    let (pages, taken) = channel::<String>();
    let (done, finished) = channel();
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let fonts = Fonts::only(FONT);
            for html in taken {
                draw(&html, &fonts);
                if done.send(()).is_err() {
                    return;
                }
            }
        })
        .expect("a thread for the page");
    Mutex::new((pages, finished))
});

/// Longer ones take the fuzzer's time and pass through nothing new.
const SHORT: usize = 4;

fn print(html: &str, fonts: &Fonts) {
    for turned in [false, true] {
        let options = PrintOptions { new_sheet_each: turned, hole_mark: true, ..PrintOptions::default() };
        let sheet = test_sheet(&options, &PrintLabels::default());
        let marks = sheet.parts.first().map(|part| part.marks.clone()).unwrap_or_default();
        let part = || PrintPart { marks: marks.clone(), head: "<h1>A heading</h1>".into(), html: html.into() };
        let document = PrintDocument { parts: vec![part(), part()], ..sheet };
        let paper = if turned { Paper { width: 842.0, height: 595.0 } } else { Paper { width: 595.0, height: 842.0 } };
        if let Some(file) = on_paper(&document, &options, paper, fonts) {
            assert!(file.starts_with(b"%PDF-"), "not a PDF");
        }
    }
}

fn draw(html: &str, fonts: &Fonts) {
    let cleaned = protect(html).html;
    let mut short = false;
    for sight in [Sight { width: 320, height: 240, scale: 1.0 }, Sight { width: 1200, height: 900, scale: 2.0 }] {
        if let Ok(mut page) = Page::open(&cleaned, fonts, sight) {
            let _ = page.paint(0, 64);
            let _ = page.link_at(10.0, 10.0);
            let mut pdf = Pdf::default();
            let sheets = page.sheets(500, 2000).unwrap_or_default();
            let reached = sheets.iter().fold(0, |end, sheet| {
                assert!(
                    sheet.top == end && sheet.count <= 2000 && (sheet.count > 0 || end == 0),
                    "a gap, an overlap or no height"
                );
                end + sheet.count
            });
            short = (1..=SHORT).contains(&sheets.len());
            assert!(sheets.is_empty() || reached == page.height(), "the sheets end before the page or after it");
            for rows in sheets.into_iter().take(2) {
                let _ = pdf.sheet((595.0, 842.0), |sheet| sheet.put(&mut page, rows, Place { left: 0.0, top: 0.0 }));
            }
            let _ = pdf.finish();
        }
    }
    if short {
        print(&cleaned, fonts);
    }
}

fuzz_target!(|html: &str| {
    let worker = WORKER.lock().expect("the worker's ends");
    worker.0.send(html.to_string()).expect("the page worker ended");
    worker.1.recv().expect("the page worker ended while drawing");
});
