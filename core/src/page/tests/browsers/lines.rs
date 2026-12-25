//! Lines thinner than a CSS pixel. The page is laid out in whole ones, so such a line is one thick: two points here.

use super::*;

/// The rows and the columns that are not white, of a mail drawn at two points to a pixel.
fn inked(mail: &str) -> (Vec<u32>, Vec<u32>) {
    let html = format!("<!doctype html><html><body style=\"margin:0\">{mail}</body></html>");
    let wide = WIDE * 2;
    let sight = Sight { width: wide, height: 800, scale: 2.0 };
    let mut page = Page::open(&html, &fonts(), sight).expect("a page");
    let (rows, middle) = (page.height(), page.height() / 2);
    let rgba = page.paint(0, rows);
    let ink = |x, y| pixel(&rgba, wide, x, y) != WHITE;
    let rows = (0..rows).filter(|y| (0..wide).any(|x| ink(x, *y))).collect();
    (rows, (0..wide).filter(|x| ink(*x, middle)).collect())
}

#[test]
fn a_line_thinner_than_a_pixel_is_drawn_wherever_it_falls() {
    for tenth in 0..20 {
        let above = 10.0 + f64::from(tenth) / 10.0;
        for border in ["border-top", "border-bottom"] {
            for height in [0, 8] {
                let (rows, _) = inked(&format!(
                    r#"<div style="height:{above}px"></div><div style="height:{height}px;{border}:.5px solid #888"></div>"#
                ));
                assert_eq!(rows.len(), 2, "{border} of a box {height} high, {above} down: {rows:?}");
            }
        }
        for border in ["border-left", "border-right"] {
            let (_, columns) = inked(&format!(
                r#"<div style="margin-left:{above}px;width:40px;height:60px;{border}:.5px solid #888"></div>"#
            ));
            assert_eq!(columns.len(), 2, "{border}, {above} in: {columns:?}");
        }
    }
}

#[test]
fn a_line_of_a_pixel_and_more_is_as_thick_as_before() {
    for (asked, drawn) in [("1px", 2), ("2px", 4), ("3px", 6)] {
        let (rows, _) =
            inked(&format!(r#"<div style="height:10.3px"></div><div style="border-top:{asked} solid #888">"#));
        assert_eq!(rows.len(), drawn, "{asked}: {rows:?}");
    }
}

#[test]
fn a_thin_line_in_a_table_is_drawn_wherever_it_falls() {
    for collapse in ["collapse", "separate"] {
        for tenth in 0..20 {
            let above = 10.0 + f64::from(tenth) / 10.0;
            let (rows, _) = inked(&format!(
                r#"<div style="height:{above}px"></div><table cellspacing="0" cellpadding="0" style="border-collapse:{collapse}"><tr><td style="width:40px;height:20px;border-bottom:.5px solid #888"></td></tr></table><div style="height:5px"></div>"#
            ));
            assert!(!rows.is_empty() && rows.len() <= 2, "{collapse}, {above} down: {rows:?}");
        }
    }
}
