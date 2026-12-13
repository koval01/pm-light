use super::*;

const FRAME: f64 = 1.0 / 60.0;

/// Where the page is at each frame until it stands.
fn way(glide: &mut Glide, frame: f64, most: f64) -> Vec<f64> {
    let mut places = Vec::new();
    for _ in 0..1000 {
        let (at, stands) = glide.step(frame, most);
        places.push(at);
        if stands {
            return places;
        }
    }
    panic!("the page never stands: {glide:?}");
}

#[test]
fn a_step_of_the_wheel_is_many_small_ones_and_ends_where_it_was_sent() {
    let mut glide = Glide::from(100.0);
    glide.push(120.0, 5000.0, STEPS);
    let places = way(&mut glide, FRAME, 5000.0);
    assert!((places.last().unwrap() - 220.0).abs() < f64::EPSILON);
    assert!(places.len() > 10, "a jump: {places:?}");
    assert!(places.len() < 60, "a second and more: {places:?}");
    let mut before = 100.0;
    for at in &places {
        assert!(*at >= before && at - before < 30.0, "a leap or a way back: {places:?}");
        before = *at;
    }
    assert!(places[0] > 100.0, "nothing moved at the first frame");
}

#[test]
fn steps_that_come_while_it_moves_add_up_and_never_stop_it() {
    let mut glide = Glide::from(0.0);
    glide.push(120.0, 5000.0, STEPS);
    let (first, _) = glide.step(FRAME, 5000.0);
    let (second, _) = glide.step(FRAME, 5000.0);
    glide.push(120.0, 5000.0, STEPS);
    let (third, _) = glide.step(FRAME, 5000.0);
    assert!(third - second >= second - first, "a second step held the page up");
    assert!((way(&mut glide, FRAME, 5000.0).last().unwrap() - 240.0).abs() < f64::EPSILON);
}

#[test]
fn the_ends_of_the_page_hold_it() {
    let mut glide = Glide::from(50.0);
    glide.push(-500.0, 1000.0, STEPS);
    assert!(way(&mut glide, FRAME, 1000.0).iter().all(|at| (0.0..=50.0).contains(at)));
    glide.push(9000.0, 1000.0, STEPS);
    assert!((way(&mut glide, FRAME, 1000.0).last().unwrap() - 1000.0).abs() < f64::EPSILON);
    glide.push(-10.0, 1000.0, STEPS);
    assert!((way(&mut glide, FRAME, 1000.0).last().unwrap() - 990.0).abs() < f64::EPSILON, "it was sent past the end");
}

#[test]
fn a_page_that_became_shorter_ends_at_its_new_end() {
    let mut glide = Glide::from(900.0);
    glide.push(100.0, 1000.0, STEPS);
    assert_eq!(glide.step(FRAME, 300.0).0.total_cmp(&300.0), std::cmp::Ordering::Equal);
    assert!((way(&mut glide, FRAME, -5.0).last().unwrap()).abs() < f64::EPSILON, "shorter than its pane");
}

#[test]
fn the_way_is_the_same_at_any_rate_of_frames() {
    let after = |frames: u32, rate: f64| {
        let mut glide = Glide::from(0.0);
        glide.push(600.0, 5000.0, STEPS);
        (0..frames).fold(0.0, |_, _| glide.step(1.0 / rate, 5000.0).0)
    };
    assert!((after(6, 60.0) - after(12, 120.0)).abs() < 0.01);
}

#[test]
fn a_window_held_up_for_long_does_not_make_the_page_leap() {
    let mut glide = Glide::from(0.0);
    glide.push(1000.0, 5000.0, STEPS);
    let (at, stands) = glide.step(30.0, 5000.0);
    assert!(at < 500.0 && !stands, "{at}");
}

/// An even hand, whose movement comes as often as the screen draws but not in time with it, so that a frame gets
/// nothing, one part or two. Without the spring the page stood at some frames and moved twice as far at others.
#[test]
fn an_even_hand_moves_the_page_evenly() {
    let mut glide = Glide::from(0.0);
    let mut before = 0.0;
    let mut steps = Vec::new();
    for parts in [1, 1, 2, 0, 1, 2, 0, 1, 1, 0, 2, 1, 0, 2, 1, 1].repeat(4) {
        for _ in 0..parts {
            glide.push(10.0, 5000.0, FINE);
        }
        let (at, _) = glide.step(FRAME, 5000.0);
        steps.push(at - before);
        before = at;
    }
    assert!(steps.iter().skip(8).all(|step| (6.0..14.0).contains(step)), "{steps:?}");
}

#[test]
fn a_trackpad_leaves_the_page_close_behind_the_fingers() {
    let mut glide = Glide::from(0.0);
    glide.push(100.0, 5000.0, FINE);
    let places = way(&mut glide, FRAME, 5000.0);
    assert!(places[3] > 85.0, "four frames later it is still far: {places:?}");
    assert!((places.last().unwrap() - 100.0).abs() < f64::EPSILON);
}

#[test]
fn parts_of_a_pixel_add_up() {
    let mut glide = Glide::from(0.0);
    for _ in 0..40 {
        glide.push(0.3, 5000.0, FINE);
        glide.step(FRAME, 5000.0);
    }
    assert!((way(&mut glide, FRAME, 5000.0).last().unwrap() - 12.0).abs() < 1e-6);
}
