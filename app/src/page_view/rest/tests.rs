use super::*;

fn band(top: u32, rows: u32) -> Band {
    Band { top, rows }
}

#[test]
fn a_tile_in_sight_is_one_that_holds_any_of_it() {
    assert!(seen(band(1500, 500), 2000 - 400, 1000), "it reaches into the pane from above");
    assert!(seen(band(2900, 500), 2000, 1000), "its top is in the pane");
    assert!(seen(band(0, 400), 0, 1000), "a mail shorter than the pane");
}

#[test]
fn a_tile_beside_what_is_in_sight_is_not() {
    assert!(!seen(band(1000, 1000), 2000, 1000), "it ends where the pane starts");
    assert!(!seen(band(3000, 500), 2000, 1000), "it starts where the pane ends");
    assert!(!seen(band(5000, 0), 5000, 1000), "it holds no rows");
}
