use super::super::{Page, Sight, tests::fonts};

/// The reader's own styles, as `mail_view.rs` writes them.
const STYLE: &str = "body{margin:0;padding:16px 22px 24px;font:14px sans-serif;overflow-wrap:break-word}\
    img{max-width:100%;height:auto}table{max-width:100%!important}td,th{overflow-wrap:anywhere}";
/// The smallest window's pane: 438 points, on a display of two pixels to a point.
const NARROW: Sight = Sight { width: 876, height: 400, scale: 2.0 };
/// Content 600 wide with a red mark at its right edge.
const WIDE: &str = r#"<div style="width:600px;text-align:right"><span style="display:inline-block;width:20px;height:20px;background:#f00"></span></div>"#;

fn open(body: &str) -> Page {
    let html = format!(
        "<!doctype html><html><head><style>{STYLE}</style></head><body>{}</body></html>",
        body.replace('@', WIDE)
    );
    Page::open(&html, &fonts(), NARROW).expect("a page")
}

/// How much of the mark is painted, from 0 to 1.
fn seen(page: &mut Page) -> f64 {
    let rgba = page.paint(0, 400);
    let red = rgba.as_chunks::<4>().0.iter().filter(|p| p[0] > 200 && p[1] < 60 && p[2] < 60).count();
    let whole = (20.0 * page.scale).powi(2);
    f64::from(u32::try_from(red).expect("a screen's pixels")) / whole
}

#[test]
fn nothing_wide_loses_its_right_side() {
    for body in [
        "@",
        r#"<table width="600"><tr><td>@</td></tr></table>"#,
        r#"<table width="100%"><tr><td align="center"><table width="100%"><tr><td>@</td></tr></table></td></tr></table>"#,
        r#"<table width="100%"><tr><td align="center"><div style="margin:0 auto;max-width:600px">@</div></td></tr></table>"#,
        r#"<table align="center" style="max-width:600px;width:100%"><tr><td>@</td></tr></table>"#,
        r#"<table><tr><td style="min-width:600px">@</td></tr></table>"#,
        r#"<table style="table-layout:fixed;width:600px"><tr><td>@</td></tr></table>"#,
        r#"<table width="100%"><tr><td style="display:block">@</td></tr></table>"#,
        r#"<div style="display:inline-block;width:100%">@</div>"#,
        r#"<div style="display:flex"><div style="flex:none">@</div></div>"#,
        r#"<div style="display:grid">@</div>"#,
        r#"<div style="float:left">@</div>"#,
        r#"<div style="position:relative;width:100%">@</div>"#,
        "<style>body{overflow-x:hidden}</style>@",
        "<style>html{overflow-x:hidden}</style>@",
    ] {
        let mut page = open(body);
        let seen = seen(&mut page);
        assert!(seen > 0.85, "{body}: {seen:.2} of the mark at scale {:.2}", page.scale);
        assert!(page.scale < 1.6, "{body}: not drawn smaller, scale {:.2}", page.scale);
    }
}

#[test]
fn a_page_that_fits_keeps_its_size() {
    for body in [
        "<p>words</p>",
        r#"<table width="100%"><tr><td>words and more words that wrap where the pane ends, as they do in a mail</td></tr></table>"#,
        r#"<table width="600"><tr><td>a table asked to be wide, with nothing in it that is</td></tr></table>"#,
        r#"<img width="2000" height="10" src="data:image/gif;base64,R0lGODlhAQABAAAAACw=">"#,
        // Hidden as browsers hide it, and put away as mails put away what is not to be seen.
        r#"<div style="overflow:hidden">@</div>"#,
        r#"<div style="position:absolute;left:3000px;top:0">words</div><p>words</p>"#,
        r#"<div style="height:0;width:3000px;font-size:0"></div><p>words</p>"#,
    ] {
        let page = open(body);
        assert!((page.scale - 2.0).abs() < f64::EPSILON, "{body}: scale {:.2}", page.scale);
    }
}

#[test]
fn even_a_page_far_too_wide_is_never_smaller_than_half() {
    let page = open(r#"<table><tr><td><div style="width:9000px">x</div></td></tr></table>"#);
    assert!((page.scale - 1.0).abs() < f64::EPSILON, "{}", page.scale);
}

#[test]
fn a_deep_page_is_walked_without_recursion() {
    let body = format!("{}@{}", "<div>".repeat(400), "</div>".repeat(400));
    let worker = std::thread::Builder::new().stack_size(super::super::STACK).spawn(move || open(&body).scale);
    assert!(worker.expect("a thread").join().expect("no panic") < 1.6);
}
