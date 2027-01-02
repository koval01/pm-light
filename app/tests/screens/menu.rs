//! The window's own menu on Linux: plain with a rule, with ticks, and a long list scrolled to its end.

use super::{MenuLine, MenuWindow, MinimalSoftwareWindow, SharedString, compare, draw, draw_scaled, model};
use slint::ComponentHandle;
use std::{cell::Cell, rc::Rc};

pub fn pictures(window: &MinimalSoftwareWindow) -> Vec<String> {
    use slint::platform::{Key, WindowEvent};
    let press = |text: SharedString| {
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
    };
    let plain_line = |id: &str, text: &str| MenuLine { id: id.into(), text: text.into(), ticked: false, rule: false };
    let tick_line =
        |id: &str, text: &str, ticked: bool| MenuLine { id: id.into(), text: text.into(), ticked, rule: false };
    let rule = MenuLine { id: SharedString::new(), text: SharedString::new(), ticked: false, rule: true };

    let mut problems = Vec::new();
    let menu = MenuWindow::new().expect("the menu");
    slint::select_bundled_translation("en").expect("English");
    menu.set_has_ticks(false);
    menu.set_lines(model(vec![
        plain_line("details", "Message details"),
        plain_line("protection", "Sender protection"),
        plain_line("headers", "Headers"),
        plain_line("source", "Message source"),
        rule,
        plain_line("save-eml", "Save as .eml"),
        plain_line("print", "Print"),
        plain_line("copy-picture", "Copy as image"),
        plain_line("block", "Block sender"),
    ]));
    let chosen = Rc::new(Cell::new(SharedString::new()));
    let chosen_seen = chosen.clone();
    menu.on_chosen(move |id| chosen_seen.set(id));
    menu.show().expect("shown");
    let width = format!("{:.0}", menu.get_wanted_width()).parse::<u32>().unwrap();
    let height = format!("{:.0}", menu.get_wanted_height()).parse::<u32>().unwrap();
    draw(window, width, height);
    menu.invoke_begin();
    // Five steps down skip the rule at 4 and land on 5; one step back skips it again to 3.
    for _ in 0..5 {
        press(Key::DownArrow.into());
    }
    assert_eq!(menu.get_current(), 5, "DownArrow must step past a rule");
    press(Key::UpArrow.into());
    assert_eq!(menu.get_current(), 3, "UpArrow must step past a rule");
    press(Key::Return.into());
    assert_eq!(chosen.take().as_str(), "source");
    problems.extend(compare("menu-window", &draw_scaled(window, width, height, 1.0)));
    menu.hide().expect("hidden");

    let ticks = MenuWindow::new().expect("the ticked menu");
    ticks.set_has_ticks(true);
    ticks.set_lines(model(vec![
        tick_line("label:work", "Work", true),
        tick_line("label:travel", "Travel", false),
        tick_line("label:receipts", "Receipts", true),
    ]));
    ticks.set_current(0);
    ticks.show().expect("shown");
    let tick_width = format!("{:.0}", ticks.get_wanted_width()).parse::<u32>().unwrap();
    let tick_height = format!("{:.0}", ticks.get_wanted_height()).parse::<u32>().unwrap();
    assert_eq!(tick_height, 102, "three rows with padding and border must be 102 px tall");
    problems.extend(compare("menu-window-ticks", &draw_scaled(window, tick_width, tick_height, 1.0)));
    ticks.hide().expect("hidden");

    let long = MenuWindow::new().expect("the long menu");
    let zones: Vec<MenuLine> =
        (1..=24).map(|number| plain_line(&format!("choice:{number}"), &format!("Europe/Zone {number:02}"))).collect();
    long.set_has_ticks(false);
    long.set_lines(model(zones));
    let dismissed = Rc::new(Cell::new(false));
    let dismissed_seen = dismissed.clone();
    long.on_dismissed(move || dismissed_seen.set(true));
    long.show().expect("shown");
    let zone_width = format!("{:.0}", long.get_wanted_width()).parse::<u32>().unwrap();
    draw(window, zone_width, 210);
    long.invoke_begin();
    press(Key::End.into());
    assert_eq!(long.get_current(), 23);
    problems.extend(compare("menu-window-scrolled", &draw_scaled(window, zone_width, 210, 1.0)));
    press(Key::Escape.into());
    assert!(dismissed.get(), "Escape must dismiss the menu");

    long.hide().expect("hidden");
    problems
}
