//! PATCHED: the borders of a table whose borders collapse (CSS 2.2, 17.6.2). Upstream draws the first cell's border
//! around every cell, so a line under one row was lost, and a first cell with none took every line with it.

use app_units::Au;
use blitz_traits::node_id::NodeId;
use style::color::AbsoluteColor;
use style::properties::ComputedValues;
use style::properties::style_structs::Border;
use style::servo_arc::Arc as ServoArc;
use style::values::computed::{BorderSideWidth, BorderStyle};

use stylo_taffy::CopyStyleGetters as _;

use super::table::{TableCell, TableRow};
use crate::BaseDocument;

/// A table with more places than this for a line keeps its cells' borders as they are: a hostile mail can ask for
/// thousands of columns in thousands of rows.
const MOST_PLACES: usize = 250_000;
const NOBODY: u32 = u32::MAX;

/// A line between two cells, or at the table's edge.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub width: f32,
    pub style: BorderStyle,
    pub color: AbsoluteColor,
}

impl Line {
    const NONE: Self = Self { width: 0.0, style: BorderStyle::None, color: AbsoluteColor::TRANSPARENT_BLACK };

    fn new(width: Au, style: BorderStyle, color: &style::values::computed::Color, current: &AbsoluteColor) -> Self {
        let width = if style.none_or_hidden() { 0.0 } else { width.to_f32_px() };
        Self { width, style, color: color.resolve_to_absolute(current) }
    }

    fn rank(&self) -> u8 {
        match self.style {
            BorderStyle::Hidden | BorderStyle::None => 0,
            BorderStyle::Inset => 1,
            BorderStyle::Groove => 2,
            BorderStyle::Outset => 3,
            BorderStyle::Ridge => 4,
            BorderStyle::Dotted => 5,
            BorderStyle::Dashed => 6,
            BorderStyle::Solid => 7,
            BorderStyle::Double => 8,
        }
    }

    /// The line of the two that is drawn: a hidden one silences the rest, then the wider, then by style. The first
    /// stays when they are alike.
    fn against(self, other: Self) -> Self {
        if self.style == BorderStyle::Hidden {
            return self;
        }
        let other_wins = other.style == BorderStyle::Hidden
            || other.width > self.width
            || (other.width == self.width && other.rank() > self.rank());
        if other_wins { other } else { self }
    }

    /// How much of the line lies before the edge it stands on. A thin line lies after it, on a whole pixel.
    pub fn before(&self) -> f32 {
        (self.width / 2.0).floor()
    }

    pub fn after(&self) -> f32 {
        self.width - self.before()
    }
}

/// The four lines of a box, in the order of CSS.
#[derive(Debug, Clone, Copy)]
struct Sides {
    top: Line,
    right: Line,
    bottom: Line,
    left: Line,
}

impl Sides {
    const NONE: Self = Self { top: Line::NONE, right: Line::NONE, bottom: Line::NONE, left: Line::NONE };

    fn of(doc: &BaseDocument, node_id: NodeId) -> Self {
        let Some(style) = doc.get_node(node_id).and_then(|node| node.primary_styles()) else { return Self::NONE };
        let border: &Border = style.get_border();
        let current = style.clone_color();
        Self {
            top: Line::new(border.border_top_width.0, border.border_top_style, &border.border_top_color, &current),
            right: Line::new(
                border.border_right_width.0,
                border.border_right_style,
                &border.border_right_color,
                &current,
            ),
            bottom: Line::new(
                border.border_bottom_width.0,
                border.border_bottom_style,
                &border.border_bottom_color,
                &current,
            ),
            left: Line::new(
                border.border_left_width.0,
                border.border_left_style,
                &border.border_left_color,
                &current,
            ),
        }
    }
}

/// Every line of a table, by the place it stands in.
#[derive(Debug)]
pub struct CollapsedBorders {
    pub rows: usize,
    pub columns: usize,
    /// Before each column and after the last, row by row.
    upright: Vec<Line>,
    /// Above each row and below the last, row by row.
    level: Vec<Line>,
}

impl CollapsedBorders {
    /// The line before `column` in `row`.
    pub fn upright(&self, row: usize, column: usize) -> Line {
        self.upright.get(row * (self.columns + 1) + column).copied().unwrap_or(Line::NONE)
    }

    /// The line above `row` in `column`.
    pub fn level(&self, row: usize, column: usize) -> Line {
        self.level.get(row * self.columns + column).copied().unwrap_or(Line::NONE)
    }

    pub(super) fn new(
        doc: &BaseDocument,
        table: NodeId,
        cells: &[TableCell],
        rows: &[TableRow],
        body: std::ops::Range<usize>,
        columns: usize,
    ) -> Option<Self> {
        let count = rows.len();
        if (count + 1).checked_mul(columns + 1)? > MOST_PLACES {
            return None;
        }
        let mut held = vec![NOBODY; count * columns];
        for (index, cell) in cells.iter().enumerate() {
            let first = usize::from(cell.column);
            let last = first.saturating_add(usize::from(cell.colspan)).min(columns);
            let row = usize::from(cell.row);
            for r in row..row.saturating_add(usize::from(cell.rowspan)).min(count) {
                if let Some(places) = held.get_mut(r * columns + first..r * columns + last) {
                    places.fill(index as u32);
                }
            }
        }
        let of_cells: Vec<Sides> = cells
            .iter()
            .map(|cell| if body.contains(&usize::from(cell.row)) { Sides::of(doc, cell.node_id) } else { Sides::NONE })
            .collect();
        let of_rows: Vec<Sides> = rows
            .iter()
            .enumerate()
            .map(|(r, row)| if body.contains(&r) { Sides::of(doc, row.node_id) } else { Sides::NONE })
            .collect();
        let of_groups: Vec<Sides> = rows
            .iter()
            .map(|row| row.group.map_or(Sides::NONE, |group| Sides::of(doc, group)))
            .collect();
        let of_table = Sides::of(doc, table);
        let at = |r: usize, c: usize| held[r * columns + c];
        // The lines of the table itself go round its rows, not round a caption.
        let sides = |index: u32| of_cells.get(index as usize).copied().unwrap_or(Sides::NONE);

        let mut upright = Vec::with_capacity(count * (columns + 1));
        for r in 0..count {
            for c in 0..=columns {
                let left = if c > 0 { at(r, c - 1) } else { NOBODY };
                let right = if c < columns { at(r, c) } else { NOBODY };
                if left == right && left != NOBODY {
                    upright.push(Line::NONE);
                    continue;
                }
                let mut line = sides(left).right.against(sides(right).left);
                if !body.contains(&r) {
                    upright.push(Line::NONE);
                    continue;
                }
                if c == 0 {
                    line = line.against(of_rows[r].left).against(of_groups[r].left).against(of_table.left);
                }
                if c == columns {
                    line = line.against(of_rows[r].right).against(of_groups[r].right).against(of_table.right);
                }
                upright.push(line);
            }
        }
        let mut level = Vec::with_capacity((count + 1) * columns);
        for r in 0..=count {
            for c in 0..columns {
                let above = if r > 0 { at(r - 1, c) } else { NOBODY };
                let below = if r < count { at(r, c) } else { NOBODY };
                if above == below && above != NOBODY {
                    level.push(Line::NONE);
                    continue;
                }
                let mut line = sides(above).bottom.against(sides(below).top);
                if r > 0 {
                    line = line.against(of_rows[r - 1].bottom);
                }
                if r < count {
                    line = line.against(of_rows[r].top);
                }
                let edge = r == 0 || r == count || rows[r - 1].group != rows[r].group;
                if edge && r > 0 {
                    line = line.against(of_groups[r - 1].bottom);
                }
                if edge && r < count {
                    line = line.against(of_groups[r].top);
                }
                if r == body.start {
                    line = line.against(of_table.top);
                }
                if r == body.end {
                    line = line.against(of_table.bottom);
                }
                level.push(line);
            }
        }
        Some(Self { rows: count, columns, upright, level })
    }

    /// The part of the lines around it that lies within a cell.
    pub(super) fn within(&self, cell: &TableCell) -> taffy::Rect<f32> {
        let (top, left) = (usize::from(cell.row), usize::from(cell.column));
        let bottom = top.saturating_add(usize::from(cell.rowspan)).min(self.rows);
        let right = left.saturating_add(usize::from(cell.colspan)).min(self.columns);
        let most = |lines: &mut dyn Iterator<Item = f32>| lines.fold(0.0, f32::max);
        taffy::Rect {
            left: most(&mut (top..bottom).map(|r| self.upright(r, left).after())),
            right: most(&mut (top..bottom).map(|r| self.upright(r, right).before())),
            top: most(&mut (left..right).map(|c| self.level(top, c).after())),
            bottom: most(&mut (left..right).map(|c| self.level(bottom, c).before())),
        }
    }

    /// The part of the outer lines that lies outside every cell: the table's own border.
    pub(super) fn around(&self) -> taffy::Rect<f32> {
        let most = |lines: &mut dyn Iterator<Item = f32>| lines.fold(0.0, f32::max);
        taffy::Rect {
            left: most(&mut (0..self.rows).map(|r| self.upright(r, 0).before())),
            right: most(&mut (0..self.rows).map(|r| self.upright(r, self.columns).after())),
            top: most(&mut (0..self.columns).map(|c| self.level(0, c).before())),
            bottom: most(&mut (0..self.columns).map(|c| self.level(self.rows, c).after())),
        }
    }
}

/// A box's style with the borders layout is to count with. What the mail asked for stays in the node's own style.
pub(super) fn with_borders(style: &ComputedValues, widths: taffy::Rect<f32>) -> ServoArc<ComputedValues> {
    let mut style = style.clone();
    let border = style.mutate_border();
    let drawn = |width: f32| if width > 0.0 { BorderStyle::Solid } else { BorderStyle::None };
    let pixels = |width: f32| BorderSideWidth(Au::from_f32_px(width));
    border.border_left_width = pixels(widths.left);
    border.border_left_style = drawn(widths.left);
    border.border_right_width = pixels(widths.right);
    border.border_right_style = drawn(widths.right);
    border.border_top_width = pixels(widths.top);
    border.border_top_style = drawn(widths.top);
    border.border_bottom_width = pixels(widths.bottom);
    border.border_bottom_style = drawn(widths.bottom);
    ServoArc::new(style)
}
