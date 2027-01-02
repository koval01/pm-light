# blitz-dom 0.3.0-beta.7, patched

The crate as published on crates.io, with the changes below, each marked `PATCHED` in the source. Blitz draws an HTML
mail when the preferences choose it over the system's web view (`core/src/page.rs`, `docs/BLITZ.md`).

- `src/layout/table.rs`, `collect_table_cells`: a child of a table row that is a block, flex or grid box was taken
  for a caption and left out, with all its content. Newsletters make their cells blocks on narrow screens, under a
  media query, so that their columns stack: on a narrow pane such a mail lost its text and pictures. CSS wraps such a
  child in an anonymous cell; here it takes a row of the table's grid to itself, across every column, which stacks
  the columns as browsers do. `stack_block` and `is_block` are new. `grid-lanes`, off in Stylo, is among them.
- `src/layout/table.rs`: `colspan` is clamped to 1,000, as browsers clamp it. Unclamped, two cells spanning 40,000
  columns overflowed the column counter, a `u16`, and the slice taken with it panicked.
- `src/stylo/presentational_hints.rs`, `parse_color_attr`: a colour attribute that is not ASCII is refused before it is read by byte
  offsets. `bgcolor="#aéé1"` cut a letter in two and panicked.

- `src/layout/table_columns.rs`, new: the widths of an `auto` table's columns, found as WebKit's `AutoTableLayout`
  finds them, from the cells' least and widest contents and the pixels and percentages they ask for. Upstream leaves
  percentages out, so a newsletter's halves came out as 85 and 15. `settle_columns` in `layout/mod.rs` runs it before
  the grid is laid out.
- `src/layout/table_borders.rs`, new: the lines of a table whose borders collapse, each chosen among the cells, rows,
  groups and the table beside it (CSS 2.2, 17.6.2). Upstream draws the first cell's border round every cell. Layout
  counts a cell with the half of each line that lies in it: `ElementData::layout_override`, which `layout_style()`
  goes by, holds that style and leaves the node's own alone. `vendor/blitz-paint` draws the lines. A table with more
  than 250,000 places for a line is drawn as upstream draws it.
- `src/layout/table.rs`: a caption takes a row of its own over the table or under it (`add_caption`); upstream left it
  out with its text. In a table whose borders do not collapse, the border still goes round the caption too.
- `src/layout/table.rs`, `ColumnCursor`: a cell of two rows was forgotten at the second, so the cells beside it were
  counted a column too early. Cells are now placed in the columns the cursor counted, and a table has 1,000 columns at
  most: many wide spans in a row overflowed the counter.
- `src/layout/list.rs`: Roman numerals, `lower-latin`, `upper-latin` and `decimal-leading-zero`, which were drawn as a
  box; an unknown name counts in digits, as CSS says. An item that shows no mark is counted, and in text written from
  the right the point stands on the left of its number.

- `src/layout/thin_lines.rs`, new, called by `set_final_layout` in `layout/mod.rs`: a border thinner than a pixel keeps
  one pixel, and its box the room for it. Upstream rounds every edge to whole pixels, which left out a line of half a
  pixel at about every other place it could stand.
- `src/node/reduced.rs`, new: a picture is held as its file, and its points are made at the size it is drawn, every
  point counted, when `vendor/blitz-paint` asks. Those the last paint drew stay for the next one, four sizes of each at
  most, and the rest are let go (`let_go_of_undrawn`, in `src/document.rs` for the page). Upstream decodes every picture
  as it comes and holds all of their points: a mail of twelve photographs took 72 MB. Points taken here and there also
  broke thin lines and small signs.
- `src/net.rs` and `src/util.rs`: only a picture's size is read as it comes. One that is broken past its header leaves
  its place empty, where upstream would show its words.
- `src/layout/construct.rs`, `src/layout/list.rs` and `src/document.rs`: the text styles make, by `content` and as the
  marks of lists, numbers included, is held to `MOST_GENERATED_TEXT` for a page. Upstream copies the string for every
  element it fits, so a small mail could ask for gigabytes.

`core/src/html` keeps spans and colours within these bounds too, for the system's web view and in case this patch
is dropped. The hostile mails of `scripts/attacks.sh` (`core/src/page/tests/hostile.rs`) run against both.

Drop a change once Blitz does the same itself: `core/src/page/tests.rs`, `tests/browsers.rs` and `tests/hostile.rs`
say whether it does.
