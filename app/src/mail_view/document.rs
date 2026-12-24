//! The reader's page around a cleaned mail, light as its sender saw it, or in the app's dark colours when the mail
//! names none of its own.

use super::POLICY;
use crate::{App, Theme, preview::css};
use slint::{Color, ComponentHandle as _};

/// The colours of a dark page: the window's own, so that the mail does not stand in it as a box.
pub struct Dark {
    paper: Color,
    ink: Color,
    link: Color,
}

impl Dark {
    /// The page's rules. A picture keeps the white it lay on: black lines on nothing would vanish on a dark page.
    fn style(&self) -> String {
        format!(
            "html{{background:{}}}body{{color:{}}}a[href]{{color:{}}}img[src]{{background:#fff;color:#000}}::-webkit-scrollbar-thumb{{background-color:#fff3}}",
            css(self.paper),
            css(self.ink),
            css(self.link)
        )
    }
}

/// Settles how the mail now opened is drawn: dark in a dark window if it sets no colour, or as it was made.
pub fn settle(app: &App, html: &str) {
    app.set_page_dark(app.global::<Theme>().get_dark() && !pm_light_core::html::colours::sets_colours(html));
}

/// The colours for the mail on screen, if it is drawn dark.
pub fn dark(app: &App) -> Option<Dark> {
    let theme = app.global::<Theme>();
    app.get_page_dark().then(|| Dark {
        paper: theme.get_panel(),
        ink: theme.get_foreground(),
        link: theme.get_accent(),
    })
}

/// The reader's page around a cleaned mail. `hints` are rules of no specificity that go before every other: the
/// legacy attributes Blitz does not read (`html::hints`).
pub fn document(number: u64, html: &str, hints: &str, dark: Option<&Dark>) -> String {
    let dark = dark.map_or_default(Dark::style);
    format!(
        r#"<!doctype html><html><head><title>{number}</title><meta charset="utf-8"><meta http-equiv="x-dns-prefetch-control" content="off"><meta http-equiv="Content-Security-Policy" content="{POLICY}"><style>{hints}</style><style>html{{background:#fff;overscroll-behavior:none}}::-webkit-scrollbar{{width:10px;height:0}}::-webkit-scrollbar-track{{background:transparent}}::-webkit-scrollbar-thumb{{background:#0003;border:2px solid transparent;background-clip:padding-box;border-radius:5px}}body{{margin:0;padding:16px 22px 24px;color:#000;font:14px system-ui,sans-serif;overflow-wrap:break-word;overscroll-behavior:none}}img{{max-width:100%;height:auto}}table{{max-width:100%!important}}td,th{{overflow-wrap:anywhere}}{dark}</style></head><body>{html}</body></html>"#
    )
}

#[cfg(test)]
mod tests;
