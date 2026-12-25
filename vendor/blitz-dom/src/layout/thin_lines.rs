//! PATCHED: new. Boxes are laid out in fractions of a pixel and rounded to whole ones, so a border of half a pixel came
//! out as one pixel or none, by where the box stood. Browsers never round a border away.

use taffy::Layout;

use crate::node::Node;

/// Gives each border that rounding took away a pixel, and the box room for it.
///
/// The lines of a table whose borders collapse are left alone: `table_borders` keeps their widths, and a cell counts
/// only half of each.
pub(super) fn keep(node: &Node, layout: &mut Layout) {
    if node
        .element_data()
        .is_some_and(|element| element.layout_override.is_some())
    {
        return;
    }
    let asked = node.unrounded_layout().border;
    let kept = |asked: f32, rounded: f32| {
        if asked > 0.0 { rounded.max(1.0) } else { rounded }
    };
    let border = &mut layout.border;
    border.left = kept(asked.left, border.left);
    border.right = kept(asked.right, border.right);
    border.top = kept(asked.top, border.top);
    border.bottom = kept(asked.bottom, border.bottom);
    layout.size.width = layout.size.width.max(border.left + border.right);
    layout.size.height = layout.size.height.max(border.top + border.bottom);
}
