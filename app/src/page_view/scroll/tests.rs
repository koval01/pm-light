use super::*;

#[test]
fn only_a_wheel_that_moves_in_steps_is_glided() {
    use slint::winit_030::winit::dpi::PhysicalPosition;
    wheel_speaks(&MouseScrollDelta::LineDelta(0.0, -1.0));
    assert!(IN_STEPS.get());
    wheel_speaks(&MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -3.0)));
    assert!(!IN_STEPS.get(), "a trackpad's own movement would lag behind the fingers");
}
