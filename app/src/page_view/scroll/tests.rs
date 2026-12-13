use super::*;

#[test]
fn a_wheel_in_steps_is_told_from_a_trackpad() {
    use slint::winit_030::winit::dpi::PhysicalPosition;
    wheel_speaks(&MouseScrollDelta::LineDelta(0.0, -1.0));
    assert!(IN_STEPS.get());
    wheel_speaks(&MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -3.0)));
    assert!(!IN_STEPS.get(), "a trackpad would trail the fingers as a wheel's step does");
}
