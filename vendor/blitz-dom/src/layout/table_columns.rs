//! PATCHED: the widths of an `auto` table's columns, worked out as browsers do (CSS 2.2, 17.5.2.2, and what WebKit
//! makes of it). Upstream leaves them to the grid algorithm, which knows neither a percentage of a table nor how the
//! room left over is shared.

use taffy::{
    AvailableSpace, LayoutInput, LayoutPartialTree, Line, MaybeResolve, RequestedAxis, ResolveOrZero, RunMode, Size,
    SizingMode, style_helpers,
};

use super::resolve_calc_value;
use super::table::TableTreeWrapper;

/// What a cell or a `<col>` asks its column to be.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum AskedWidth {
    #[default]
    Auto,
    /// Pixels, the cell's padding and border within.
    Pixels(f32),
    /// A part of the table, from 0 to 1.
    Part(f32),
}

impl AskedWidth {
    /// A part goes before pixels, and the larger of two alike goes first.
    fn or_more(self, other: Self) -> Self {
        match (self, other) {
            (Self::Part(a), Self::Part(b)) => Self::Part(a.max(b)),
            (Self::Pixels(a), Self::Pixels(b)) => Self::Pixels(a.max(b)),
            (Self::Part(_), _) | (_, Self::Auto) => self,
            _ => other,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Column {
    min: f32,
    max: f32,
    asked: AskedWidth,
}

impl Column {
    fn part(&self) -> Option<f32> {
        match self.asked {
            AskedWidth::Part(part) => Some(part),
            _ => None,
        }
    }
}

/// Shares `extra` between columns in proportion to `weight`, or evenly when nothing weighs.
fn share(columns: &mut [Column], extra: f32, weight: impl Fn(&Column) -> f32, take: impl Fn(&mut Column, f32)) {
    let total: f32 = columns.iter().map(&weight).sum();
    let even = 1.0 / columns.len().max(1) as f32;
    for column in columns {
        let part = if total > 0.0 { weight(column) / total } else { even };
        take(column, extra * part);
    }
}

/// A cell across several columns: what it needs beyond what they have is shared between them.
fn spread(columns: &mut [Column], min: f32, max: f32, asked: AskedWidth) {
    if let AskedWidth::Part(part) = asked {
        let known: f32 = columns.iter().filter_map(Column::part).sum();
        let open: f32 = columns.iter().filter(|c| c.part().is_none()).map(|c| c.max).sum();
        let count = columns.iter().filter(|c| c.part().is_none()).count();
        if part > known && count > 0 {
            for column in columns.iter_mut().filter(|c| c.part().is_none()) {
                let weight = if open > 0.0 { column.max / open } else { 1.0 / count as f32 };
                column.asked = AskedWidth::Part((part - known) * weight);
            }
        }
    }
    let have: f32 = columns.iter().map(|c| c.min).sum();
    if min > have {
        share(columns, min - have, |c| c.max, |c, more| c.min += more);
    }
    let have: f32 = columns.iter().map(|c| c.max).sum();
    if max > have {
        share(columns, max - have, |c| c.max, |c, more| c.max += more);
    }
    for column in columns {
        column.max = column.max.max(column.min);
    }
}

/// The most a table would take with room without end. A column that is a part of the table makes the rest larger too.
fn widest(columns: &[Column]) -> f32 {
    let natural: f32 = columns.iter().map(|c| c.max).sum();
    let parts: f32 = columns.iter().filter_map(Column::part).sum();
    if parts <= 0.0 {
        return natural;
    }
    let of_parts = columns
        .iter()
        .filter_map(|c| c.part().filter(|part| *part > 0.0).map(|part| c.max / part))
        .fold(0.0, f32::max);
    let others: f32 = columns.iter().filter(|c| c.part().is_none()).map(|c| c.max).sum();
    let of_others = if others <= 0.0 {
        0.0
    } else if parts < 0.999 {
        others / (1.0 - parts)
    } else {
        f32::MAX
    };
    natural.max(of_parts).max(of_others)
}

/// The columns' widths in a table with `room` for them.
fn assign(columns: &[Column], room: f32) -> Vec<f32> {
    let mut widths: Vec<f32> = columns.iter().map(|c| c.min).collect();
    let mut left = room - widths.iter().sum::<f32>();
    if left <= 0.0 {
        return widths;
    }
    // Parts of the table first, up to the whole of it.
    let mut parts_left = 1.0f32;
    for (width, column) in widths.iter_mut().zip(columns) {
        let Some(part) = column.part() else { continue };
        let part = part.min(parts_left);
        parts_left -= part;
        let more = (part * room - *width).clamp(0.0, left.max(0.0));
        *width += more;
        left -= more;
    }
    // Then the widths asked for in pixels.
    let mut pixels = 0.0;
    for (width, column) in widths.iter_mut().zip(columns) {
        if matches!(column.asked, AskedWidth::Pixels(_)) {
            let more = (column.max - *width).clamp(0.0, left.max(0.0));
            *width += more;
            left -= more;
            pixels += column.max;
        }
    }
    if left <= 0.0 {
        return widths;
    }
    // What is left goes to the columns that asked for nothing, by how much their content would take.
    let is_auto = |c: &Column| c.asked == AskedWidth::Auto;
    let autos = columns.iter().filter(|c| is_auto(c)).count();
    if autos > 0 {
        let mut total: f32 = columns.iter().filter(|c| is_auto(c)).map(|c| c.max).sum();
        left += widths.iter().zip(columns).filter(|(_, c)| is_auto(c)).map(|(w, _)| *w).sum::<f32>();
        let mut count = autos;
        // A column whose least width is more than its share takes that, and the others share the rest.
        let mut open: Vec<usize> = (0..columns.len()).filter(|i| is_auto(&columns[*i])).collect();
        loop {
            let portion = |i: usize, left: f32, total: f32, count: usize| {
                if total > 0.0 { left * columns[i].max / total } else { left / count as f32 }
            };
            let (held, free): (Vec<usize>, Vec<usize>) =
                open.iter().partition(|i| columns[**i].min > portion(**i, left, total, count));
            if held.is_empty() {
                for i in free {
                    widths[i] = portion(i, left, total, count);
                }
                return widths;
            }
            for i in held {
                widths[i] = columns[i].min;
                left -= columns[i].min;
                total -= columns[i].max;
                count -= 1;
            }
            if free.is_empty() {
                return widths;
            }
            open = free;
        }
    }
    // With no such column, to those given in pixels, then to the parts.
    if pixels > 0.0 {
        for (width, column) in widths.iter_mut().zip(columns) {
            if matches!(column.asked, AskedWidth::Pixels(_)) {
                *width += left * column.max / pixels;
            }
        }
        return widths;
    }
    let parts: f32 = columns.iter().filter_map(Column::part).sum();
    for (width, column) in widths.iter_mut().zip(columns) {
        *width += if parts > 0.0 { left * column.part().unwrap_or(0.0) / parts } else { left / columns.len() as f32 };
    }
    widths
}

impl TableTreeWrapper<'_, '_> {
    /// A cell's least and natural width, its padding and border within.
    fn measure(&mut self, index: usize) -> (f32, f32) {
        let mut width = |space: AvailableSpace| {
            self.compute_child_layout(
                taffy::NodeId::from(index),
                LayoutInput {
                    known_dimensions: Size::NONE,
                    known_dimensions_are_definite: Size { width: true, height: true },
                    parent_size: Size::NONE,
                    available_space: Size { width: space, height: AvailableSpace::MaxContent },
                    sizing_mode: SizingMode::ContentSize,
                    axis: RequestedAxis::Horizontal,
                    run_mode: RunMode::ComputeSize,
                    vertical_margins_are_collapsible: Line::FALSE,
                },
            )
            .size
            .width
        };
        let min = width(AvailableSpace::MinContent);
        let max = width(AvailableSpace::MaxContent).max(min);
        (min, max)
    }

    fn columns(&mut self) -> Vec<Column> {
        let ctx = self.ctx.clone();
        let mut columns: Vec<Column> =
            ctx.asked_columns.iter().map(|asked| Column { asked: *asked, ..Column::default() }).collect();
        let mut wide: Vec<(usize, usize, f32, f32, AskedWidth)> = Vec::new();
        for (index, cell) in ctx.cells.iter().enumerate() {
            let (content_min, content_max) = self.measure(index);
            let min = content_min.max(cell.least_width);
            let max = match cell.asked {
                AskedWidth::Pixels(width) => width.max(min),
                _ => content_max.max(min),
            };
            let first = usize::from(cell.column).min(columns.len());
            let last = first.saturating_add(usize::from(cell.colspan)).min(columns.len());
            match columns.get_mut(first..last) {
                Some([column]) => {
                    column.min = column.min.max(min);
                    column.max = column.max.max(max);
                    column.asked = column.asked.or_more(cell.asked);
                }
                Some([]) | None => {}
                Some(_) => wide.push((first, last, min, max, cell.asked)),
            }
        }
        for column in &mut columns {
            if let AskedWidth::Pixels(width) = column.asked {
                column.max = width.max(column.min);
            }
        }
        wide.sort_by_key(|(first, last, ..)| last - first);
        for (first, last, min, max, asked) in wide {
            spread(&mut columns[first..last], min, max, asked);
        }
        columns
    }

    /// Gives the columns their widths and the table its own, for `inputs`.
    pub(crate) fn settle_columns(&mut self, inputs: &mut LayoutInput) {
        if self.ctx.is_fixed || self.ctx.asked_columns.is_empty() {
            return;
        }
        let columns = self.columns();
        let style = &self.ctx.style;
        let basis = inputs.parent_size.width;
        let padding = style.padding.resolve_or_zero(basis, resolve_calc_value);
        let border = style.border.resolve_or_zero(basis, resolve_calc_value);
        let gaps = style.gap.width.resolve_or_zero(basis, resolve_calc_value) * (columns.len() - 1) as f32;
        let around = padding.left + padding.right + border.left + border.right;
        let outside = around + gaps;
        let of_box = |width: f32| match style.box_sizing {
            taffy::BoxSizing::BorderBox => width,
            taffy::BoxSizing::ContentBox => width + around,
        };
        let is_own = inputs.sizing_mode == SizingMode::InherentSize;
        let own = |size: taffy::Dimension| {
            is_own.then(|| size.maybe_resolve(basis, resolve_calc_value)).flatten().map(of_box)
        };
        let narrowest = columns.iter().map(|c| c.min).sum::<f32>() + outside;
        let natural = columns.iter().map(|c| c.max).sum::<f32>() + outside;
        let width = inputs.known_dimensions.width.or_else(|| own(style.size.width)).unwrap_or_else(|| {
            match inputs.available_space.width {
                AvailableSpace::MinContent => narrowest,
                AvailableSpace::MaxContent => natural,
                AvailableSpace::Definite(room) => (widest(&columns) + outside).min(room),
            }
        });
        let width = own(style.max_size.width.into()).map_or(width, |most| width.min(most));
        let width = own(style.min_size.width.into()).map_or(width, |least| width.max(least)).max(narrowest);
        inputs.known_dimensions.width = Some(width);
        self.style.grid_template_columns = assign(&columns, width - outside)
            .into_iter()
            .map(|width| style_helpers::length::<f32, taffy::TrackSizingFunction>(width).into())
            .collect();
    }
}
