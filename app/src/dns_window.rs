//! Whom the app asks for names, chosen by the person in a window of its own, from the settings or from the sign-in
//! screen. A choice restarts the app: one start asks one server, and nothing changes it but the person.

use crate::{App, Auth, DnsWindow, actions, auth, guard, look, modal, preferences, settings, tor_link};
use pm_light_core::dns::server::{IDS, Own, Server, Unusable};
use slint::{ComponentHandle, LogicalSize, SharedString, Timer, winit_030::WinitWindowAccessor};
use std::{cell::RefCell, time::Duration};

const WIDTH: f32 = 540.0;
const HEIGHT: f32 = 710.0;
const OWN: &str = "own";

thread_local! {
    static OPEN: RefCell<Option<DnsWindow>> = const { RefCell::new(None) };
}

/// The server this start asks. A kept choice that does not read is Quad9, the one that needs no trust in the network.
pub fn chosen() -> Server {
    let kept = preferences::get();
    Server::of(&kept.dns, &kept.dns_own).unwrap_or_else(|_| {
        log::warn!("the kept DNS server does not read: Quad9 is asked");
        Server::default()
    })
}

/// What a person calls it.
pub fn name(app: &App) -> String {
    match chosen() {
        Server::Public(service) => service.name.to_string(),
        Server::Own(_) => settings::say(app, "dns.own"),
        Server::System => settings::say(app, "dns.system"),
    }
}

/// Where the window's list stands for a kept choice.
fn position(id: &str) -> usize {
    IDS.iter().position(|known| *known == id).unwrap_or(0)
}

/// The words for an address that cannot be used, by number.
const fn code_of(unusable: Unusable) -> i32 {
    match unusable {
        Unusable::Empty => 1,
        Unusable::NotAnAddress => 2,
        Unusable::BadLink => 3,
    }
}

/// What a press on the button keeps: the id, and one's own server as it was typed. An own server that cannot be
/// asked is refused only when it is the one chosen, and kept only when it reads.
fn choice(selected: i32, own: &str) -> Result<(&'static str, String), Unusable> {
    let id = usize::try_from(selected).ok().and_then(|at| IDS.get(at)).copied().ok_or(Unusable::Empty)?;
    let own = own.trim();
    Server::of(id, own)?;
    Ok((id, if Own::parse(own).is_ok() { own.to_string() } else { String::new() }))
}

fn window() -> Option<DnsWindow> {
    OPEN.with_borrow(|open| open.as_ref().map(ComponentHandle::clone_strong))
}

fn apply(window: &DnsWindow) {
    match choice(window.get_selected(), &window.get_own()) {
        Ok((id, own)) => {
            let kept = preferences::get();
            if kept.dns == id && (id != OWN || kept.dns_own == own) {
                close();
                return;
            }
            log::info!("another DNS server chosen: {id}");
            preferences::change(|preferences| {
                preferences.dns = id.to_string();
                preferences.dns_own = own;
            });
            guard::relaunch();
        }
        Err(unusable) => window.set_error(code_of(unusable)),
    }
}

/// Through Tor nothing is looked up here, and there is nothing to choose.
pub fn open() {
    let Some(app) = actions::main_window() else { return };
    let allowed = auth::offers_journal(app.global::<Auth>().get_step()) && !tor_link::chosen();
    if crate::checks::refuses("the choice of a DNS server") || !allowed {
        return;
    }
    if let Some(window) = window() {
        window.window().with_winit_window(slint::winit_030::winit::window::Window::focus_window);
        return;
    }
    let Ok(window) = DnsWindow::new() else { return };
    log::info!("the choice of a DNS server opened");
    look::dress(&window.global::<crate::Theme>());
    let kept = preferences::get();
    let at = i32::try_from(position(&kept.dns)).unwrap_or(0);
    window.set_selected(at);
    window.set_used(at);
    window.set_own(SharedString::from(&kept.dns_own));
    window.set_used_own(SharedString::from(&kept.dns_own));
    window.on_dismissed(close);
    let weak = window.as_weak();
    window.on_apply(move || weak.upgrade().iter().for_each(apply));
    window.window().on_close_requested(|| {
        close();
        slint::CloseRequestResponse::KeepWindowShown
    });
    window.window().set_size(LogicalSize::new(WIDTH, HEIGHT));
    let _ = window.show();
    modal::after_show(&window, |window| {
        #[cfg(not(target_os = "macos"))]
        window.window().with_winit_window(|window| {
            window.set_theme(look::title_bar_theme());
            window.set_window_icon(look::window_icon());
        });
        drop(window);
    });
    OPEN.set(Some(window));
}

/// Also when the app locks or the session ends.
pub fn close() {
    let Some(window) = OPEN.take() else { return };
    let _ = window.hide();
    Timer::single_shot(Duration::ZERO, move || drop(window));
}

pub fn connect(app: &App) {
    app.global::<Auth>().on_dns_requested(open);
}

#[cfg(test)]
mod tests;
