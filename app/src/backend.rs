//! The toolkit's backend, and what every window it makes is given before it exists.

/// The window's own buttons sit over the sidebar, with no title bar across the top. The toolkit's
/// default menu goes: it would take the menu bar back each time a window gets focus.
pub fn pick() -> Result<(), Box<dyn std::error::Error>> {
    let builder = i_slint_backend_winit::Backend::builder()
        .with_renderer_name("software")
        .with_custom_application_handler(Box::<crate::shortcuts::AnyLayout>::default());
    #[cfg(target_os = "macos")]
    let builder = builder.with_default_menu_bar(false).with_window_attributes_hook(|attributes| {
        use slint::winit_030::winit::platform::macos::WindowAttributesExtMacOS;
        attributes.with_title_hidden(true).with_titlebar_transparent(true).with_fullsize_content_view(true)
    });
    // The window goes where GTK went, which has just opened the display: a webview fits only into a window of X11.
    #[cfg(target_os = "linux")]
    let builder = if crate::gtk_loop::on_x11() {
        use slint::winit_030::winit::{event_loop::EventLoop, platform::x11::EventLoopBuilderExtX11};
        let mut events = EventLoop::with_user_event();
        events.with_x11();
        builder.with_event_loop_builder(events)
    } else {
        builder
    };
    #[cfg(target_os = "linux")]
    let builder = builder.with_window_attributes_hook(|attributes| {
        use slint::winit_030::winit::platform::x11::{WindowAttributesExtX11, WindowType};
        if crate::popup::opening_menu() {
            attributes.with_resizable(false).with_x11_window_type(vec![WindowType::Utility])
        } else {
            attributes
        }
    });
    // Windows takes the taskbar's picture apart from the title bar's, and the toolkit gives a new window neither, or
    // only the title bar's: until the app set them after the window was up, Windows showed its blank program.
    #[cfg(target_os = "windows")]
    let builder = builder.with_window_attributes_hook(|attributes| {
        use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
        let icon = crate::look::window_icon();
        let attributes = attributes.with_window_icon(icon.clone()).with_taskbar_icon(icon);
        match crate::modal::owner() {
            Some(owner) => attributes.with_owner_window(owner),
            None => attributes,
        }
    });
    slint::platform::set_platform(Box::new(builder.build()?))?;
    Ok(())
}
