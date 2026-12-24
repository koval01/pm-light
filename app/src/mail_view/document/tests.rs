use super::{Dark, dark, document, settle};
use crate::{App, Theme};
use slint::{
    Color, ComponentHandle as _, PlatformError,
    platform::{
        Platform, WindowAdapter,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};
use std::rc::Rc;

struct Headless;

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
}

const DARK: Dark = Dark {
    paper: Color::from_rgb_u8(0x1b, 0x1c, 0x1f),
    ink: Color::from_rgb_u8(0xf2, 0xf3, 0xf5),
    link: Color::from_rgb_u8(0x6e, 0xa8, 0xff),
};

#[test]
fn a_page_is_light_unless_told_otherwise() {
    let page = document(1, "words", "", None);
    assert!(page.contains("html{background:#fff;"), "{page}");
    assert!(page.contains("color:#000;"), "{page}");
    assert!(!page.contains("rgb(27,28,31)"), "{page}");
}

#[test]
fn a_dark_page_has_the_windows_colours_after_the_light_ones() {
    let page = document(1, "words", "", Some(&DARK));
    let light = page.find("html{background:#fff;").expect("the light rules");
    let dark = page
        .find("html{background:rgb(27,28,31)}body{color:rgb(242,243,245)}a[href]{color:rgb(110,168,255)}")
        .expect("the dark rules");
    assert!(light < dark && dark < page.find("words").expect("the mail"), "the later rule wins: {page}");
}

/// A drawing in black on nothing was made for white paper.
#[test]
fn a_picture_on_a_dark_page_keeps_its_white() {
    assert!(document(1, "", "", Some(&DARK)).contains("img[src]{background:#fff;color:#000}"));
}

/// Drawn by the engine in this program: the paper goes to the pane's end, past the mail's own, and no word is lost.
#[test]
fn a_dark_page_is_dark_to_its_end_and_its_words_are_light() {
    use pm_light_core::page::{Fonts, Page, Sight};
    const CLEAR_DOT: &str = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
    let drawn = |dark: Option<&Dark>| {
        let mail = format!(r#"<p>words</p><img src="data:image/gif;base64,{CLEAR_DOT}" width="40" height="40">"#);
        let sight = Sight { width: 300, height: 400, scale: 1.0 };
        let rgba = Page::open(&document(1, &mail, "", dark), &Fonts::system(), sight).expect("a page").paint(0, 400);
        rgba.as_chunks::<4>().0.to_vec()
    };
    let dark = drawn(Some(&DARK));
    assert_eq!(dark.first(), Some(&[0x1b, 0x1c, 0x1f, 255]));
    assert_eq!(dark.last(), Some(&[0x1b, 0x1c, 0x1f, 255]));
    assert!(dark.contains(&[0xf2, 0xf3, 0xf5, 255]), "light words");
    let white = dark.iter().filter(|point| **point == [255; 4]).count();
    assert_eq!(white, 40 * 40, "the picture's own ground");
    assert_eq!(drawn(None).last(), Some(&[255; 4]));
}

/// Each mail is settled anew: the one before it, and the window's other theme, leave nothing behind.
#[test]
fn only_a_mail_without_colours_in_a_dark_window_is_drawn_dark() {
    const PLAIN: &str = "<p>words</p>";
    const COLOURED: &str = r#"<p style="color:#000">words</p>"#;
    slint::platform::set_platform(Box::new(Headless)).expect("one platform for these tests");
    let app = App::new().expect("the window");
    let drawn_dark = |choice: i32, mail: &str| {
        app.global::<Theme>().set_choice(choice);
        settle(&app, mail);
        dark(&app)
    };
    let colours = drawn_dark(2, PLAIN).expect("dark in a dark window");
    let theme = app.global::<Theme>();
    assert_eq!(
        [colours.paper, colours.ink, colours.link],
        [theme.get_panel(), theme.get_foreground(), theme.get_accent()]
    );
    assert!(drawn_dark(2, COLOURED).is_none(), "its black words would vanish");
    assert!(drawn_dark(2, PLAIN).is_some());
    assert!(drawn_dark(1, PLAIN).is_none(), "a light window");
    assert!(drawn_dark(1, COLOURED).is_none(), "a light window");
}
