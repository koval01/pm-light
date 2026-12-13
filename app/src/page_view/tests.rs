use super::*;

#[test]
fn a_band_reaches_a_screen_above_and_below() {
    assert_eq!(band_around(5000, 1000, 20_000), Band { top: 4000, rows: 3000 });
}

#[test]
fn a_band_stays_within_the_page() {
    assert_eq!(band_around(0, 1000, 20_000), Band { top: 0, rows: 3000 });
    assert_eq!(band_around(19_500, 1000, 20_000), Band { top: 17_000, rows: 3000 });
    assert_eq!(band_around(0, 1000, 600), Band { top: 0, rows: 600 });
}

#[test]
fn a_band_is_never_taller_than_the_renderer_paints() {
    let band = band_around(30_000, 9000, 100_000);
    assert_eq!(band.rows, TALLEST_BAND);
}

#[test]
fn a_band_runs_out_half_a_screen_early() {
    let band = Band { top: 4000, rows: 3000 };
    assert!(!runs_out(band, 5000, 1000, 20_000));
    assert!(runs_out(band, 4400, 1000, 20_000));
    assert!(runs_out(band, 5600, 1000, 20_000));
}

#[test]
fn a_band_at_an_end_of_the_page_never_runs_out_there() {
    assert!(!runs_out(Band { top: 0, rows: 3000 }, 0, 1000, 20_000));
    assert!(!runs_out(Band { top: 17_000, rows: 3000 }, 19_000, 1000, 20_000));
}

fn kinds(asks: &[Ask]) -> Vec<&'static str> {
    asks.iter()
        .map(|ask| match ask {
            Ask::Open { .. } => "open",
            Ask::Resize { .. } => "resize",
            Ask::Paint { .. } => "paint",
            Ask::Hover { .. } => "hover",
            Ask::Press { .. } => "press",
            Ask::Drag { .. } => "drag",
            Ask::Click { .. } => "click",
            Ask::Copy => "copy",
            Ask::Rest => "rest",
            Ask::Close => "close",
        })
        .collect()
}

fn paint(top: u32) -> Ask {
    Ask::Paint { number: 1, band: Band { top, rows: 10 } }
}

#[test]
fn only_the_last_of_a_run_of_paints_and_hovers_is_done() {
    let batch = vec![paint(0), Ask::Hover { x: 1.0, y: 1.0 }, paint(10), Ask::Hover { x: 2.0, y: 2.0 }, paint(20)];
    let kept = latest(batch);
    assert_eq!(kinds(&kept), ["hover", "paint"]);
    assert!(matches!(kept.last(), Some(Ask::Paint { band: Band { top: 20, .. }, .. })));
}

#[test]
fn nothing_before_a_new_mail_is_done() {
    let batch = vec![
        paint(0),
        Ask::Copy,
        Ask::Open {
            number: 2,
            html: String::new(),
            sight: Sight { width: 1, height: 1, scale: 1.0 },
            band: Band::default(),
        },
        Ask::Hover { x: 0.0, y: 0.0 },
    ];
    assert_eq!(kinds(&latest(batch)), ["open", "hover"]);
}

#[test]
fn presses_clicks_and_copies_keep_their_order() {
    let band = Band::default();
    let batch = vec![
        Ask::Press { x: 1.0, y: 1.0, band },
        Ask::Drag { x: 2.0, y: 1.0, band },
        Ask::Drag { x: 3.0, y: 1.0, band },
        Ask::Copy,
        Ask::Click { x: 1.0, y: 1.0 },
    ];
    assert_eq!(kinds(&latest(batch)), ["press", "drag", "copy", "click"]);
}

#[test]
fn the_bar_reaches_both_ends_of_a_page_and_no_further() {
    for length in [1500, 20_000, 400_000] {
        assert_eq!(scrolled_at(0.0, length, 1000), 0);
        assert_eq!(scrolled_at(1.0, length, 1000), length - 1000);
        assert_eq!(scrolled_at(-3.0, length, 1000), 0, "a drag past the top");
        assert_eq!(scrolled_at(7.0, length, 1000), length - 1000, "a drag past the end");
        assert_eq!(scrolled_at(f32::NAN, length, 1000), 0);
    }
    assert_eq!(scrolled_at(0.5, 600, 1000), 0, "a page shorter than its pane");
}

#[test]
fn the_bar_s_place_and_the_scroll_agree() {
    for scrolled in [0, 1, 4711, 9000, 19_000] {
        let share = numbers::share(u64::from(scrolled), 19_000);
        assert!(scrolled_at(share, 20_000, 1000).abs_diff(scrolled) <= 1, "{scrolled}");
    }
}

#[test]
fn a_band_far_down_a_long_page_stands_where_the_scroll_says() {
    assert!((band_top(4000, 5000, 1.0) + 1000.0).abs() < f32::EPSILON);
    assert!((band_top(5000, 4000, 2.0) - 500.0).abs() < f32::EPSILON);
    // Past what a u16 counts, where the band stood still.
    assert!((band_top(99_000, 100_000, 2.0) + 500.0).abs() < f32::EPSILON);
}

#[test]
fn the_page_is_as_long_as_the_mail_and_its_cells_grow() {
    let page = page_of(7, r#"<table><tr><td height="200">x</td></tr></table>"#);
    assert!(page.contains(proton_core::page::READER_STYLE), "{page}");
    assert!(page.contains("min-height:200px;"), "{page}");
}

#[test]
fn a_page_left_for_another_mail_does_not_come_back_when_its_last_band_is_painted() {
    let band = Band { top: 0, rows: 100 };
    SHOWN.set(Shown { number: 7, ..Shown::default() });
    NEXT.set(7);
    assert!(taken(7, 500, band), "a band of the page on screen");
    // What choosing another mail does first. The pane then changes its size, and the old page was painted for it.
    crate::mail_view::set_visible(false);
    assert!(!taken(7, 500, band), "the old mail would stand beside the next one's placeholders");
    assert_eq!(SHOWN.with_borrow(|shown| shown.length), 0);
}

#[test]
fn a_page_drawn_anew_stands_where_the_old_one_was_scrolled_to() {
    let sight = Sight { width: 800, height: 1000, scale: 1.0 };
    let mut shown =
        Shown { number: 3, length: 20_000, scrolled: 5000, band: Band { top: 4000, rows: 3000 }, ..Shown::default() };
    assert_eq!(shown.renewed(4, sight), Band { top: 4000, rows: 3000 });
    assert_eq!(
        (shown.number, shown.scrolled, shown.length),
        (4, 5000, 20_000),
        "the old page went before the new came"
    );
    assert!(shown.waiting, "another band would be asked of a page not there yet");
}
