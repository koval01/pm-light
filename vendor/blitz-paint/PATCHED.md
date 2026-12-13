# blitz-paint 0.3.0-beta.7, patched

The crate as published on crates.io, with the changes below, each marked `PATCHED` in the source. It paints what
`vendor/blitz-dom` lays out, and must stay on the same version.

- `src/render/border.rs`, `draw_collapsed_lines`: the lines of a table whose borders collapse, from
  `blitz_dom::CollapsedBorders`, on whole pixels of the screen and over the cells, whose backgrounds would cover them
  (`src/render.rs`). Upstream draws the first cell's border between all cells.
- `src/render/border.rs`, `beveled_edge_color`: `inset` and `outset` shaded as WebKit shades them. Upstream follows
  Chrome, and a grey or black border had no lit edge.
- `src/render.rs`, `draw_bullet`: the disc, the circle and the square are shapes of WebKit's size and place. As letters
  of the bullet font they sat unevenly from line to line, and the circle was faint at one pixel to a point.
- `src/render.rs`, `first_line`: a mark stands beside the first line of its item where that text lies in a box within
  the item, as it does before an inner list. It stood at the item's top.
- `src/render.rs`, `draw_marker`: in text written from the right the marks stand on the right.
- `src/render.rs`, `reduced`, and `src/render/background.rs`: pictures drawn smaller than they are, unless the mail asks
  for their points as they are, come from `RasterImageData::at_size`.
- `src/render.rs`, `in_paint`: a picture outside the band being painted is passed over before its points are made.
- `src/color.rs` and `src/render/background.rs`: no warnings about code the app's features leave unused.

Drop a change once Blitz does the same itself: `core/src/page/tests/browsers.rs` says whether it does.
