//! What lies under the pointer on a page: a link, text, and the text selected.

use super::{Cursor, Page, narrow};
use blitz_dom::local_name;

impl Page {
    /// A point in screen pixels from the page's top left corner, as Blitz measures it.
    fn at(&self, x: f64, y: f64) -> (f32, f32) {
        (narrow(x / self.scale), narrow(y / self.scale))
    }

    /// The address of the link under a point, as the mail wrote it, if it is a whole address.
    #[must_use]
    pub fn link_at(&self, x: f64, y: f64) -> Option<String> {
        let (x, y) = self.at(x, y);
        let mut id = Some(self.document.hit(x, y)?.node_id);
        while let Some(node) = id.and_then(|id| self.document.get_node(id)) {
            if node.data.is_element_with_tag_name(&local_name!("a"))
                && let Some(address) = node.attr(local_name!("href"))
            {
                return url::Url::parse(address.trim()).ok().map(|url| url.to_string());
            }
            id = node.parent;
        }
        None
    }

    /// What the pointer shows over a point: a hand over a link, a caret over text.
    pub fn cursor_at(&mut self, x: f64, y: f64) -> Cursor {
        if self.link_at(x, y).is_some() {
            return Cursor::Pointer;
        }
        let (x, y) = self.at(x, y);
        if self.document.find_text_position(x, y).is_some() { Cursor::Text } else { Cursor::Default }
    }

    /// A press: a selection starts where it lands, and the old one goes.
    pub fn press(&mut self, x: f64, y: f64) {
        let (x, y) = self.at(x, y);
        self.document.clear_text_selection();
        if let Some((node, offset)) = self.document.find_text_position(x, y) {
            self.document.set_text_selection(node, offset, node, offset);
        }
    }

    /// The pointer moved while pressed: the selection reaches to it. Whether it changed.
    pub fn drag(&mut self, x: f64, y: f64) -> bool {
        let (x, y) = self.at(x, y);
        self.document.extend_text_selection_to_point(x, y)
    }

    /// The selected text, if any is selected.
    #[must_use]
    pub fn selected_text(&self) -> Option<String> {
        self.document.has_text_selection().then(|| self.document.get_selected_text()).flatten()
    }

    pub fn clear_selection(&mut self) {
        self.document.clear_text_selection();
    }
}
