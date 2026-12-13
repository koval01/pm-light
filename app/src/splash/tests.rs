use super::{FLIGHT, FRAMES, LARGE, SMALL, drawn, empty, flight_size, frame_svg, logo_svg, pose};
use slint::{Image, Model as _, ModelRc, VecModel};
use std::rc::Rc;

/// A turn ends where the next begins: shut, at rest, the letter out of sight. Otherwise every loop would jump.
#[test]
fn a_turn_ends_where_it_began() {
    let (first, last) = (pose(0.0), pose(1.0));
    assert_eq!(first, last);
    assert!((first.fold - 1.0).abs() < 1e-6 && first.lift.abs() < 1e-6 && first.squash.abs() < 1e-6);
    assert!(first.letter_shown.abs() < 1e-6, "the letter shows before the flap opens");
    let almost = pose(1.0 - 1.0 / crate::numbers::float(FRAMES));
    assert!((almost.fold - 1.0).abs() < 1e-3 && almost.lift < 0.02, "{almost:?}");
}

/// The flap opens before the letter goes in, and shuts after it is in.
#[test]
fn the_letter_goes_in_while_the_flap_is_open() {
    assert!(pose(0.12).fold < -0.99, "{:?}", pose(0.12));
    assert!(pose(0.34).letter_y > 11.9);
    assert!(pose(0.46).fold > 0.99);
    assert!(pose(0.78).lift > 0.99, "{:?}", pose(0.78));
    for step in 0..100 {
        let moment = pose(crate::numbers::float(step) / 100.0);
        assert!((-1.0..=1.0).contains(&moment.fold) && (0.0..=1.0).contains(&moment.lift), "{moment:?}");
    }
}

/// Once the flap is shut nothing of the letter shows: the frame is the same as one without a letter.
#[test]
fn a_shut_envelope_hides_its_letter() {
    for moment in [0.47, 0.5, 0.6, 0.76, 0.9, 0.99].map(pose) {
        assert!(moment.letter_shown > 0.99 && moment.fold > 0.99, "{moment:?}");
        let picture = |moment| drawn(&frame_svg(&moment, 352, 484)).expect("a frame");
        let (with, without) = (picture(moment), picture(super::Pose { letter_shown: 0.0, ..moment }));
        let seen = with.as_bytes().iter().zip(without.as_bytes()).filter(|(a, b)| a.abs_diff(**b) > 2).count();
        assert_eq!(seen, 0, "{moment:?}");
    }
}

#[test]
fn the_flight_goes_from_the_splash_to_the_logo_in_even_steps() {
    assert!((flight_size(0) - LARGE).abs() < 1e-4);
    assert!((flight_size(FLIGHT - 1) - SMALL).abs() < 1e-4);
    let sizes: Vec<f32> = (0..FLIGHT).map(flight_size).collect();
    assert!(sizes.windows(2).all(|pair| pair[1] < pair[0]));
}

/// Every frame is a drawing the SVG reader takes, at the pixels asked for.
#[test]
fn every_frame_draws_at_its_pixels() {
    for frame in [0, 5, 20, 40, 60, 77] {
        let moment = pose(crate::numbers::float(frame) / crate::numbers::float(FRAMES));
        let picture = drawn(&frame_svg(&moment, 176, 242)).expect("a frame");
        assert_eq!((picture.width(), picture.height()), (176, 242), "frame {frame}");
    }
    let logo = drawn(&logo_svg(52)).expect("the logo");
    assert_eq!((logo.width(), logo.height()), (52, 52));
}

#[test]
fn frames_go_from_whoever_still_holds_their_list() {
    let frames = ModelRc::from(Rc::new(VecModel::from(vec![Image::default(), Image::default()])));
    let held_by_the_logo = frames.clone();
    empty(&frames);
    assert_eq!(held_by_the_logo.row_count(), 0, "the pictures stay for as long as the app runs");
}
