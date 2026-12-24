use super::*;

fn band(top: u32, rows: u32) -> Band {
    Band { top, rows }
}

#[test]
fn a_tile_is_a_third_of_a_screen_within_limits() {
    assert_eq!(band::tile_rows(1500), 500);
    assert_eq!(band::tile_rows(90), 128, "a pane barely open");
    assert_eq!(band::tile_rows(9000), 1024, "a tall screen");
}

#[test]
fn tiles_stand_on_one_grid_and_end_with_the_page() {
    assert_eq!(
        band::tiles_over(1200, 2600, 500, 20_000),
        [band(1000, 500), band(1500, 500), band(2000, 500), band(2500, 500)]
    );
    assert_eq!(band::tiles_over(0, 1000, 500, 700), [band(0, 500), band(500, 200)], "the last is as long as the page");
    assert!(band::tiles_over(800, 800, 500, 20_000).is_empty());
    assert!(band::tiles_over(0, 1000, 0, 20_000).is_empty());
    assert_eq!(band::tiles_over(u32::MAX - 10, u32::MAX, 500, u32::MAX).len(), 1, "no count runs past its end");
}

#[test]
fn a_page_not_measured_yet_is_taken_to_go_on() {
    assert_eq!(in_sight(0, 1500, None), [band(0, 500), band(500, 500), band(1000, 500)]);
    assert_eq!(in_sight(0, 1500, Some(600)), [band(0, 500), band(500, 100)]);
}

#[test]
fn what_is_painted_reaches_further_the_way_the_page_goes() {
    assert_eq!(band::reach(5000, 1000, 20_000, Way::Down), (4500, 7000));
    assert_eq!(band::reach(5000, 1000, 20_000, Way::Up), (4000, 6500));
    assert_eq!(band::reach(200, 1000, 1500, Way::Down), (0, 1500), "within the page");
}

#[test]
fn what_is_in_sight_is_painted_first_then_ahead_then_behind() {
    let (pane, length) = (1500, 30_000);
    let mut have = Vec::new();
    let mut order = Vec::new();
    while let Some(next) = next_tile(&have, 6000, pane, length, Way::Down) {
        have.push(next);
        order.push(next.top);
    }
    assert_eq!(order, [6000, 6500, 7000, 7500, 8000, 8500, 5500, 5000]);
    let mut have = Vec::new();
    let mut order = Vec::new();
    while let Some(next) = next_tile(&have, 6000, pane, length, Way::Up) {
        have.push(next);
        order.push(next.top);
    }
    assert_eq!(order, [7000, 6500, 6000, 5500, 5000, 4500, 7500, 8000], "going up, the lowest in sight is last");
}

#[test]
fn a_tile_in_sight_is_asked_for_even_where_the_scroll_is_off_the_grid() {
    let next = next_tile(&[], 6200, 1500, 30_000, Way::Down);
    assert_eq!(next, Some(band(6000, 500)), "the tile that holds the top of the pane");
}

#[test]
fn nothing_more_is_asked_of_a_page_painted_around_what_is_in_sight() {
    let have = band::tiles_over(0, 1500 + 1500, 500, 2400);
    assert_eq!(next_tile(&have, 0, 1500, 2400, Way::Down), None);
}

#[test]
fn tiles_far_from_what_is_in_sight_are_let_go() {
    assert!(kept(band(6000, 500), 6000, 1500, 30_000, Way::Down));
    assert!(kept(band(9000, 500), 6000, 1500, 30_000, Way::Down), "ahead, with a tile to spare");
    assert!(!kept(band(9500, 500), 6000, 1500, 30_000, Way::Down));
    assert!(kept(band(4500, 500), 6000, 1500, 30_000, Way::Down), "behind, with a tile to spare");
    assert!(!kept(band(4000, 500), 6000, 1500, 30_000, Way::Down));
    assert!(kept(band(4000, 500), 6000, 1500, 30_000, Way::Up), "going up, more is kept above");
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

fn tiles(number: u64, version: u64, whole: bool, tops: &[u32]) -> Tiles {
    Tiles { number, version, whole, bands: tops.iter().map(|top| band(*top, 10)).collect() }
}

fn paint(top: u32) -> Ask {
    Ask::Paint(tiles(1, 1, false, &[top]))
}

#[test]
fn only_the_last_of_a_run_of_paints_and_hovers_is_done() {
    let batch = vec![paint(0), Ask::Hover { x: 1.0, y: 1.0 }, paint(10), Ask::Hover { x: 2.0, y: 2.0 }, paint(20)];
    let kept = latest(batch);
    assert_eq!(kinds(&kept), ["hover", "paint"]);
    assert!(matches!(kept.last(), Some(Ask::Paint(tiles)) if tiles.bands == [band(20, 10)]));
}

#[test]
fn nothing_before_a_new_mail_is_done() {
    let batch = vec![
        paint(0),
        Ask::Copy,
        Ask::Open { html: String::new(), sight: Sight { width: 1, height: 1, scale: 1.0 }, tiles: Tiles::default() },
        Ask::Hover { x: 0.0, y: 0.0 },
    ];
    assert_eq!(kinds(&latest(batch)), ["open", "hover"]);
}

#[test]
fn presses_clicks_and_copies_keep_their_order() {
    let batch = vec![
        Ask::Press { x: 1.0, y: 1.0, tiles: Tiles::default() },
        Ask::Drag { x: 2.0, y: 1.0, tiles: Tiles::default() },
        Ask::Drag { x: 3.0, y: 1.0, tiles: Tiles::default() },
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
    let page = page_of(7, r#"<table><tr><td height="200">x</td></tr></table>"#, None);
    assert!(page.contains(pm_light_core::page::READER_STYLE), "{page}");
    assert!(page.contains("min-height:200px;"), "{page}");
}

#[test]
fn a_page_left_for_another_mail_does_not_come_back_when_its_last_tiles_are_painted() {
    SHOWN.set(Shown { number: 7, ..Shown::default() });
    NEXT.set(7);
    assert_eq!(taken(&tiles(7, 0, false, &[0]), 500), Some(false), "a tile of the page on screen");
    // What choosing another mail does first. The pane then changes its size, and the old page was painted for it.
    crate::mail_view::set_visible(false);
    assert_eq!(
        taken(&tiles(7, 0, false, &[100]), 500),
        None,
        "the old mail would stand beside the next one's placeholders"
    );
    assert_eq!(SHOWN.with_borrow(|shown| shown.length), 0);
}

#[test]
fn a_whole_set_takes_the_place_of_every_tile_and_older_ones_are_turned_away() {
    SHOWN.set(Shown { number: 3, ..Shown::default() });
    assert_eq!(taken(&tiles(3, 2, true, &[0, 500]), 5000), Some(true));
    assert_eq!(taken(&tiles(3, 2, false, &[1000]), 5000), Some(false), "a tile of the same version joins them");
    assert_eq!(SHOWN.with_borrow(|shown| shown.tiles.len()), 3);
    assert_eq!(taken(&tiles(3, 4, true, &[500]), 5000), Some(true), "a selection painted over what is in sight");
    assert_eq!(SHOWN.with_borrow(|shown| shown.tiles.clone()), [band(500, 10)]);
    assert_eq!(taken(&tiles(3, 2, false, &[0]), 5000), None, "painted before the selection");
    assert_eq!(taken(&tiles(3, 5, false, &[0]), 5000), None, "one tile of a selection not shown yet");
    assert_eq!(taken(&tiles(3, 3, true, &[0]), 5000), None, "a set older than the one shown");
    assert_eq!(taken(&tiles(3, 4, false, &[500]), 5000), Some(false), "painted again at its own place");
    assert_eq!(SHOWN.with_borrow(|shown| shown.tiles.clone()), [band(500, 10)], "and not twice");
}

#[test]
fn whatever_comes_ends_the_wait() {
    SHOWN.set(Shown { number: 3, version: 5, waiting: true, ..Shown::default() });
    assert_eq!(taken(&tiles(3, 4, false, &[0]), 5000), None);
    assert!(!SHOWN.with_borrow(|shown| shown.waiting), "a drag that selects nothing new never answers");
}

#[test]
fn a_page_drawn_anew_stands_where_the_old_one_was_scrolled_to() {
    let sight = Sight { width: 800, height: 1500, scale: 1.0 };
    let mut shown = Shown { number: 3, length: 20_000, scrolled: 5000, version: 4, asked: 6, ..Shown::default() };
    let asked = shown.renewed(4, sight);
    assert_eq!(asked, Tiles { number: 4, version: 7, whole: true, bands: in_sight(5000, 1500, None) });
    assert_eq!(
        (shown.number, shown.scrolled, shown.length),
        (4, 5000, 20_000),
        "the old page went before the new came"
    );
    assert!(shown.waiting, "more tiles would be asked of a page not there yet");
}
