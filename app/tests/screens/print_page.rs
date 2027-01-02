//! The window of a printout on Windows, before its page is there.

use super::{MinimalSoftwareWindow, PrintPageWindow, compare, draw_scaled};
use slint::ComponentHandle;

pub fn pictures(window: &MinimalSoftwareWindow) -> Vec<String> {
    let page = PrintPageWindow::new().expect("the printout's window");
    slint::select_bundled_translation("en").expect("English");
    page.show().expect("shown");
    let mut problems: Vec<String> = compare("print-page", &draw_scaled(window, 860, 640, 1.0)).into_iter().collect();
    slint::select_bundled_translation("ru").expect("Russian");
    problems.extend(compare("print-page-smallest-ru", &draw_scaled(window, 420, 320, 1.0)));
    page.hide().expect("hidden");
    problems
}
