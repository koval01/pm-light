//! How far to the right and down a page reaches. Blitz's own measure leaves out what overflows a table, a flex box or
//! an inline block, and newsletters are made of those: such a mail was not drawn smaller and lost its right side, or
//! ended in the middle of a line.

use blitz_dom::BaseDocument;

/// Where what anyone could see of a page ends, in CSS pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub right: f32,
    pub bottom: f32,
}

/// The edges of the boxes that reach furthest. Walked without recursion.
///
/// What lies in a box that hides its overflow ends with that box, as in a browser, save for `html` and `body`: theirs
/// is the window's, and there is no scrolling sideways here. A box taken out of the flow does not count: mails put
/// what is not to be seen far off the page that way.
pub fn edges(document: &BaseDocument) -> Edges {
    let root = document.root_element();
    let root_id = root.id;
    let mut furthest = Edges::default();
    let mut stack = vec![(root_id, 0.0f32, 0.0f32)];
    while let Some((id, from, above)) = stack.pop() {
        // Text and comments have no box: the box around them counts.
        let Some(node) = document.get_node(id).filter(|node| node.is_element() || node.is_anonymous()) else {
            continue;
        };
        let layout = node.final_layout();
        let (left, top) = (from + layout.location.x, above + layout.location.y);
        let styles = node.primary_styles();
        if styles.as_ref().is_some_and(|styles| styles.get_box().position.is_absolutely_positioned()) {
            continue;
        }
        let is_the_window_s = id == root_id || node.parent == Some(root_id);
        let hides = !is_the_window_s && styles.is_some_and(|styles| styles.get_box().overflow_x.is_scrollable());
        if layout.size.height > 0.0 {
            furthest.right = furthest.right.max(left + layout.size.width);
            furthest.bottom = furthest.bottom.max(top + layout.size.height);
        }
        if !hides {
            let children = node.layout_children.borrow();
            let children = children.as_ref().unwrap_or(&node.children);
            stack.extend(children.iter().map(|child| (*child, left, top)));
        }
    }
    furthest
}

#[cfg(test)]
mod tests;
