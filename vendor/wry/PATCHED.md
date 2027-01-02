# wry 0.57.4, patched

The crate as published on crates.io, without its examples and its CI files. Five changes,
each marked `PATCHED`: the window of a webview on X11, in `src/webkitgtk/mod.rs`, `create_gtk_window`, below; and
`cfg(macos_12_unavailable)`, which `build.rs` sets, added to the configurations `Cargo.toml` declares, since without it
every build warned of an unexpected one; `sandbox_web_processes` and
`limit_web_processes`, in `src/webkitgtk/web_context.rs`; and a proxy's name and password, at the end.

On X11 wry puts each webview in a window of its own inside ours: an X window it makes, which GDK knows only as a
foreign one, under a `GtkWindow` that wry made a toplevel. GTK gives a toplevel's icon to its `GdkWindow` again
whenever the icon theme of its style changes. `gdk_x11_window_set_icon_list` lets a foreign window through, and
`gdk_window_update_icon` then reads the toplevel record that only a toplevel has: a null pointer, and the program
ends with SIGSEGV. GTK 3.24.41 did so in the long run, inside `gtk_window_show`, as a new webview for the mail or the
editor was shown. A small GTK program that builds a window the same way ends the same way when its icon is set.

Here the `GtkWindow` is a popup, which GTK gives no icon at all. Nothing of a toplevel is used: the window manager
never sees this window, which lives inside ours. A popup's size is allocated at once rather than after the window
manager answers, which a window under no window manager is better off with.

The picture check (`--check-picture`) gives the webview's window an icon on purpose (`webviews::icon_again`), so CI
ends on a build without this patch.

Drop this patch once upstream stops making the window a toplevel, or GTK stops reading a foreign window's toplevel
record.

WebKitGTK can keep the processes that draw pages in a sandbox of its own (`webkit_web_context_set_sandbox_enabled`),
and takes that only before a context's first process: later it ends the program. An incognito webview's context is
made inside wry and has its process before the caller gets the webview, so nothing outside could turn it on.
`wry::sandbox_web_processes()` turns it on for every context made after the call. `app/src/webviews/confined.rs` calls
it, once a trial says the system allows such a sandbox. Drop this patch once wry lets the caller do the same.

The memory a page's process is meant to live within (`WebKitMemoryPressureSettings`) is taken only while a context is
built, and so is out of the caller's reach in the same way. WebKitGTK's own limit is the computer's memory, three
gigabytes at most, looked at every thirty seconds, and it frees what it can spare only from a third of that on: stepping
through thirty mails with a large picture each left 535 MB held. `wry::limit_web_processes()` sets the limit for every
ephemeral context made after the call, looked at every second. `app/src/webviews/contexts.rs` calls it. Drop this patch
once wry lets the caller do the same.

A proxy may ask for a name and a password, and wry had no way to give them: the door through Tor for Proton's page
(`core/src/tor/connect.rs`) then stood open to every program on the computer. `ProxyEndpoint` has a `login` for them.
WebKit on macOS gets it through Network.framework (`src/wkwebview/proxy.rs`), WebKitGTK in the proxy's address
(`src/webkitgtk/mod.rs`), and WebView2 as the answer to its question (`src/webview2/mod.rs`, `log_in_to_proxy`), which
Chromium asks for an HTTP proxy and never for a SOCKS5 one. Drop this patch once wry takes a proxy's password.
