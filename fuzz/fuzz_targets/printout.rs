//! A mail printed without a web engine: cleaned as the app does, then laid out as a document of two mails, with their
//! headings and marks, on paper that is upright for some inputs and turned for others, and written as a PDF. What it is
//! laid out by is fuzzed faster in `page`. On one thread with `STACK` of stack: Stylo keeps 35 KB for every thread it ran
//! on and never gives them back.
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
use std::sync::{
    LazyLock, Mutex,
    mpsc::{Receiver, Sender, channel},
};

const FONT: &[u8] = include_bytes!("../../app/ui/fonts/InterVariable.ttf");
/// Longer mails take the fuzzer's time and pass through nothing new.
const MOST: usize = 4;

/// The worker's ends, as in `page`: a panic on the worker closes them, and the fuzzer reports the crash.
static WORKER: LazyLock<Mutex<(Sender<String>, Receiver<()>)>> = LazyLock::new(|| {
    let (mails, taken) = channel::<String>();
    let (done, finished) = channel();
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let fonts = Fonts::only(FONT);
            for html in taken {
                print(&html, &fonts);
                if done.send(()).is_err() {
                    return;
                }
            }
        })
        .expect("a thread for the printout");
    Mutex::new((mails, finished))
});

fn is_short(html: &str, fonts: &Fonts) -> bool {
    let sight = Sight { width: 1_200, height: 900, scale: 2.0 };
    let sheets = Page::open(html, fonts, sight).ok().and_then(|page| page.sheets(2_000, 2_000));
    sheets.is_some_and(|sheets| sheets.len() <= MOST)
}

fn print(html: &str, fonts: &Fonts) {
    let turned = html.len() % 2 == 1;
    let html = protect(html).html;
    if !is_short(&html, fonts) {
        return;
    }
    let options = PrintOptions { new_sheet_each: turned, hole_mark: true, ..PrintOptions::default() };
    let sheet = test_sheet(&options, &PrintLabels::default());
    let marks = sheet.parts.first().map(|part| part.marks.clone()).unwrap_or_default();
    let part = || PrintPart { marks: marks.clone(), head: "<h1>A heading</h1>".into(), html: html.clone() };
    let document = PrintDocument { parts: vec![part(), part()], ..sheet };
    let paper = if turned { Paper { width: 842.0, height: 595.0 } } else { Paper { width: 595.0, height: 842.0 } };
    if let Some(file) = on_paper(&document, &options, paper, fonts) {
        assert!(file.starts_with(b"%PDF-"), "not a PDF");
    }
}

fuzz_target!(|html: &str| {
    let worker = WORKER.lock().expect("the worker's ends");
    worker.0.send(html.to_string()).expect("the printout worker ended");
    worker.1.recv().expect("the printout worker ended while printing");
});
