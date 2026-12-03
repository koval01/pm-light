use super::*;

#[test]
fn a_cyrillic_key_means_the_letter_in_its_place() {
    assert_eq!(translated(Some("\u{43c}"), KeyCode::KeyV), Some("v"));
    assert_eq!(translated(Some("\u{441}"), KeyCode::KeyC), Some("c"));
    assert_eq!(translated(Some("\u{44f}"), KeyCode::KeyZ), Some("z"));
}

#[test]
fn a_latin_layout_is_left_alone() {
    assert_eq!(translated(Some("v"), KeyCode::KeyV), None);
    assert_eq!(translated(Some("k"), KeyCode::KeyV), None);
}

#[test]
fn other_keys_are_left_alone() {
    assert_eq!(translated(Some("\u{439}"), KeyCode::KeyQ), None);
    assert_eq!(translated(Some("1"), KeyCode::Digit1), None);
}

#[test]
fn what_the_person_does_is_input_and_what_the_system_does_is_not() {
    use slint::winit_030::winit::event::{DeviceId, MouseButton, MouseScrollDelta, TouchPhase};
    let device = DeviceId::dummy();
    assert!(is_input(&WindowEvent::MouseInput {
        device_id: device,
        state: ElementState::Pressed,
        button: MouseButton::Left
    }));
    assert!(is_input(&WindowEvent::MouseWheel {
        device_id: device,
        delta: MouseScrollDelta::LineDelta(0.0, 1.0),
        phase: TouchPhase::Moved
    }));
    assert!(is_input(&WindowEvent::CursorMoved { device_id: device, position: (1.0, 1.0).into() }));
    assert!(!is_input(&WindowEvent::Focused(true)));
    assert!(!is_input(&WindowEvent::ModifiersChanged(slint::winit_030::winit::event::Modifiers::default())));
    assert!(!is_input(&WindowEvent::Moved((0, 0).into())));
}
