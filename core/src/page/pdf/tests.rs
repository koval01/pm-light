use super::*;
use crate::page::{Fonts, STACK, Sight};
use peniko::Color;

const SCALE: f64 = 3.0;
const EVERYTHING: &str = r##"<!doctype html><html><head><style>body{margin:0;font:15px sans-serif}h1{font:600 26px system-ui}p{margin:6px 0}</style></head><body>
<h1>System font: office affluent fjord 0123</h1>
<p style="font-family:system-ui">system-ui regular <b>bold words</b> <i>slanted words</i> <span style="font-weight:300">light words</span></p>
<p>sans-serif: The quick brown fox <b>bold</b> <i>italic</i></p>
<p style="font-family:Georgia,serif">serif: The quick brown fox <b>bold</b> <i>italic</i></p>
<p style="font-family:monospace">monospace: fn main() { 0 != 1 }</p>
<p>Russian: &#x421;&#x44a;&#x435;&#x448;&#x44c; &#x435;&#x449;&#x451; &#x44d;&#x442;&#x438;&#x445; &#x43c;&#x44f;&#x433;&#x43a;&#x438;&#x445; &#x431;&#x443;&#x43b;&#x43e;&#x43a;</p><p>Greek: Ξεσκεπάζω την ψυχοφθόρα</p>
<p>Japanese: 日本語のメールです</p><p>Chinese: 中文邮件测试</p><p>Korean: 한국어 메일</p>
<p dir="rtl">مرحبا بالعالم</p><p dir="rtl">שלום עולם</p>
<p>Thai: สวัสดีชาวโลก</p><p>Hindi: नमस्ते दुनिया</p><p>Emoji: 😀 👩‍👩‍👧 🇺🇦 ❤️ ✓ ★ →</p>
<ul><li>first</li><li>second</li></ul>
<p>x<sup>2</sup> <u>underlined</u> <s>struck</s> <a href="https://example.com/">a link</a></p>
<table border="1" cellpadding="6" style="border-collapse:collapse"><tr><td bgcolor="#d0e0ff">cell</td><td>1,234.50</td></tr></table>
<div style="margin:8px 0;height:40px;background:linear-gradient(90deg,#1e6fff,#ffd000)"></div>
<div style="width:200px;height:30px;border-radius:12px;border:2px dashed #a00;opacity:.5;background:#0a0">half</div>
<img width="64" height="64" src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFUlEQVR4nGP4z8DAsAWIGf7/P8EAABveBHosHJhfAAAAAElFTkSuQmCC">
</body></html>"##;

/// A page as mails are, with the fonts of the system: letters of many scripts, a table, a gradient and a picture.
#[test]
fn a_page_of_everything_is_written() {
    let work = || {
        let sight = Sight { width: 1_800, height: 2_400, scale: SCALE };
        let mut page = Page::open(EVERYTHING, &Fonts::system(), sight).expect("a page");
        let mut pdf = Pdf::default();
        let rows = Rows { top: 0, count: page.height() };
        assert!(pdf.sheet((500.0, 900.0), |sheet| sheet.put(&mut page, rows, Place { left: 25.0, top: 25.0 })));
        assert!(pdf.finish().expect("a file").starts_with(b"%PDF-"));
    };
    std::thread::Builder::new().stack_size(STACK).spawn(work).expect("a thread").join().expect("no panic");
}

fn on_a_worker<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(STACK).spawn(work).expect("a thread").join().expect("no panic")
}

/// A page of the app's own font on one sheet.
fn file(body: &str) -> Vec<u8> {
    written(body).expect("a file")
}

fn written(body: &str) -> Option<Vec<u8>> {
    let html = format!("<!doctype html><html><body>{body}</body></html>");
    on_a_worker(move || {
        let mut page = Page::open(&html, &crate::page::tests::fonts(), crate::page::tests::PANE).expect("a page");
        let mut pdf = Pdf::default();
        let rows = Rows { top: 0, count: page.height() };
        assert!(pdf.sheet((595.0, 842.0), |sheet| sheet.put(&mut page, rows, Place { left: 60.0, top: 50.0 })));
        pdf.finish()
    })
}

fn count(file: &[u8], wanted: &[u8]) -> usize {
    file.windows(wanted.len()).filter(|window| *window == wanted).count()
}

#[test]
fn a_picture_of_the_page_is_in_the_file_and_one_that_is_broken_is_not() {
    let picture = EVERYTHING.split("base64,").nth(1).and_then(|rest| rest.split('"').next()).expect("the picture");
    let img = |data: &str| format!(r#"<img width="64" height="64" src="data:image/png;base64,{data}">"#);
    let (whole, broken) = (file(&img(picture)), file(&img(picture.get(..40).expect("a part"))));
    assert!(whole.starts_with(b"%PDF-"));
    let pictures = |file: &[u8]| count(file, b"/Subtype/Image") + count(file, b"/Subtype /Image");
    assert_eq!(pictures(&whole), 1);
    assert_eq!(pictures(&broken), 0);
}

#[test]
fn every_sheet_is_a_page_and_one_without_a_size_is_refused() {
    let written = on_a_worker(|| {
        let mut page =
            Page::open("<p>words</p>", &crate::page::tests::fonts(), crate::page::tests::PANE).expect("a page");
        let mut pdf = Pdf::default();
        let (rows, place) = (Rows { top: 0, count: 100 }, Place { left: 0.0, top: 0.0 });
        for size in [(0.0, 842.0), (595.0, -1.0), (f64::NAN, 842.0), (595.0, f64::INFINITY)] {
            assert!(!pdf.sheet(size, |sheet| sheet.put(&mut page, rows, place)), "{size:?}");
        }
        for _ in 0..3 {
            assert!(pdf.sheet((595.0, 842.0), |sheet| sheet.put(&mut page, rows, place)));
        }
        pdf.finish().expect("a file")
    });
    assert_eq!(count(&written, b"/MediaBox"), 3);
}

/// Each of these opens a layer on the sheet, or draws through a place that is none: krilla panics on a layer left open.
#[test]
fn what_paper_cannot_show_is_left_out_and_nothing_panics() {
    for style in [
        "text-shadow:1px 1px 0 #000",
        "box-shadow:0 0 9px #000",
        "opacity:0",
        "opacity:.5;border-radius:9px;overflow:hidden",
        "mix-blend-mode:multiply",
        "transform:scale(0)",
        "transform:rotate(30deg) skewX(20deg)",
        "font-size:0",
        "background:radial-gradient(#f00,#00f)",
        "background:conic-gradient(#f00,#00f)",
        "background:linear-gradient(#f00,#f00 0%,#00f 0%)",
        "width:0;border:9px double #a00",
        "filter:grayscale(1)",
    ] {
        assert!(file(&format!(r#"<div style="{style}">words <b>bold</b></div><p>after</p>"#)).len() > 500, "{style}");
    }
}

/// Its words would be missing, and the file would look whole.
#[test]
fn a_page_with_something_blurred_gives_no_file() {
    for style in ["filter:blur(4px)", "filter:grayscale(1) blur(4px)", "text-shadow:1px 1px 4px #000"] {
        assert!(written(&format!(r#"<div style="{style}">words</div><p>after</p>"#)).is_none(), "{style}");
    }
}

/// krilla writes these two as small programs and never gives back the memory they took.
#[test]
fn a_gradient_that_turns_or_repeats_is_one_colour() {
    let drawn = |style: &str| file(&format!(r#"<div style="height:40px;background:{style}"></div>"#));
    let shadings = |file: &[u8]| count(file, b"/ShadingType");
    assert_eq!(shadings(&drawn("linear-gradient(#f00,#00f)")), 1);
    for style in [
        "conic-gradient(#f00,#00f)",
        "repeating-conic-gradient(#f00,#00f 20deg)",
        "repeating-linear-gradient(#f00,#00f 9px)",
    ] {
        assert_eq!(shadings(&drawn(style)), 0, "{style}");
    }
}

#[test]
fn a_middle_colour_leaves_out_what_is_clear() {
    let of = |colours: &[Color]| paints::middle(colours.iter().copied()).to_rgba8().to_u8_array();
    assert_eq!(of(&[Color::from_rgb8(200, 0, 0), Color::from_rgb8(0, 0, 100)]), [100, 0, 50, 255]);
    assert_eq!(of(&[Color::from_rgb8(200, 100, 0), Color::from_rgba8(255, 255, 255, 0)]), [200, 100, 0, 128]);
    assert_eq!(of(&[Color::from_rgba8(9, 9, 9, 0)]), [0, 0, 0, 0]);
}

#[test]
fn letters_without_a_size_and_a_box_without_one_are_not_drawn() {
    let fonts = |style: &str| count(&file(&format!(r#"<p style="{style}">words</p>"#)), b"/FontFile");
    assert_eq!(fonts("font-size:9px"), 1);
    assert_eq!(fonts("font-size:0"), 0);
    let filled = |style: &str| {
        let html = format!(r#"<div style="height:40px;background:linear-gradient(#f00,#00f);{style}"></div>"#);
        count(&file(&html), b"/ShadingType")
    };
    assert_eq!(filled("transform:scale(1)"), 1);
    assert_eq!(filled("transform:scale(0)"), 0);
}

#[test]
fn a_picture_without_colours_is_as_bright_as_it_was() {
    assert_eq!([[0, 0, 0], [255, 255, 255]].map(paints::grey), [0, 255]);
    assert_eq!([[255, 0, 0], [0, 255, 0], [0, 0, 255]].map(paints::grey), [46, 187, 7]);
    assert_eq!(paints::grey([128, 128, 128]), 128);
    let written = |grey: bool| {
        on_a_worker(move || {
            let mut page =
                Page::open(EVERYTHING, &crate::page::tests::fonts(), crate::page::tests::PANE).expect("a page");
            let mut pdf = Pdf::new(grey);
            let rows = Rows { top: 0, count: page.height() };
            assert!(pdf.sheet((595.0, 842.0), |sheet| sheet.put(&mut page, rows, Place { left: 0.0, top: 0.0 })));
            pdf.finish().expect("a file")
        })
    };
    assert_eq!(written(false), written(false));
    assert_ne!(written(false), written(true));
}
