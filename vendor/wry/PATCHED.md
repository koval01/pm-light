# wry 0.57.4, patched

The crate as published on crates.io, without its examples and its CI files. Two changes,
each marked `PATCHED`: the window of a webview on X11, in `src/webkitgtk/mod.rs`, `create_gtk_window`, below; and
`cfg(macos_12_unavailable)`, which `build.rs` sets, added to the configurations `Cargo.toml` declares, since without it
every build warned of an unexpected one.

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
