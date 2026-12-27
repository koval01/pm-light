# i-slint-backend-winit 1.19.1, patched

The crate as published on crates.io, with these changes:

- `renderer/sw.rs`: the length of a row comes from the buffer instead of being taken as the window's width. See
  `vendor/softbuffer/PATCHED.md` for why.
- `winitwindowadapter.rs`, `RedrawRequested`: on X11 and Wayland, a redraw the toolkit did not ask for marks the whole
  window dirty first. X11 sends one, through winit, when a child window, a webview, moves off the area it covered,
  and the system has lost what was shown there; only the changed parts were drawn and shown, so the rest stayed
  black (seen in the long run's pictures on Linux).
- `winitwindowadapter.rs`, `input_method_request` and `handle_focus_change`: once no field has the focus, macOS is told
  of a caret far from every screen. It shows the keyboard's language beside the caret when that is switched, and did so
  where a field of the sign-in had been. A field gone with its screen counts as having lost the focus.
- `renderer/sw.rs` and `winitwindowadapter.rs`: on macOS a window nobody sees gives back the frame it does not show,
  and one taken off the screen both, which are drawn anew before it comes back. See `vendor/softbuffer/PATCHED.md`.
- `Cargo.toml` and `xdg_desktop_settings.rs`: zbus 6.9 in place of 5, which has no fix for a message that cuts the
  program off from D-Bus (RUSTSEC-2026-0724). The names follow zbus 6, which also tells an unknown method and a missing
  service as errors of their own. Goes once Slint moves to zbus 6 itself.

Slint is pinned to this exact version, so an upgrade means carrying these changes over.
