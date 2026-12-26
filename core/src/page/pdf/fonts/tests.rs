use super::*;
use crate::page::{Fonts, Page, Sight};

const SIGHT: Sight = Sight { width: 800, height: 600, scale: 1.0 };

/// The text of each run of a page as a PDF would hold it, beside what the page says there.
fn runs(html: &str) -> Vec<(String, String)> {
    let page = Page::open(&format!("<!doctype html><html><body>{html}</body></html>"), &Fonts::system(), SIGHT)
        .expect("a page");
    let words = Words::of(&page.document);
    let mut found = Vec::new();
    let mut stack = vec![page.document.root_node().id];
    while let Some(id) = stack.pop() {
        let node = page.document.get_node(id).expect("a node");
        stack.extend(node.children.iter().copied());
        let Some(lines) = node.element_data().and_then(|element| element.inline_layout_data.as_deref()) else {
            continue;
        };
        for run in lines.layout.lines().flat_map(|line| line.runs()) {
            let glyphs: Vec<Glyph> = run
                .visual_clusters()
                .flat_map(|cluster| cluster.glyphs().collect::<Vec<_>>())
                .map(|glyph| Glyph { id: glyph.id, x: 0.0, y: 0.0 })
                .collect();
            // A system without a font for the script draws boxes, which stand for nothing.
            if glyphs.iter().all(|glyph| glyph.id != 0) {
                let (text, row) = words.row(run.font(), &glyphs, 10.0);
                assert_eq!(row.len(), glyphs.len(), "a letter is missing");
                found.push((text, lines.text.get(run.text_range()).expect("a run").to_string()));
            }
        }
    }
    found
}

#[test]
fn what_is_copied_is_what_was_written() {
    let html = "<p>office affluent fjord x\u{301}</p><p>\u{421}\u{44a}\u{435}\u{448}\u{44c} \u{435}\u{449}\u{451}</p>";
    let found = runs(html);
    assert!(found.len() >= 2, "{found:?}");
    for (copied, written) in found {
        assert_eq!(copied, written);
    }
}

/// One letter alone and the same with a sign over it: the sign came along wherever the letter stood.
#[test]
fn letters_of_several_shapes_keep_to_their_places() {
    let thai = "\u{e2a}\u{e27}\u{e31}\u{e2a}\u{e14}\u{e35}\u{e0a}\u{e32}\u{e27}\u{e42}\u{e25}\u{e01}";
    let hindi = "\u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947} \u{926}\u{941}\u{928}\u{93f}\u{92f}\u{93e}";
    for (copied, written) in runs(&format!("<p>{thai}</p><p>{hindi}</p>")) {
        assert_eq!(copied, written);
    }
}

#[test]
fn a_shape_no_line_holds_stands_for_nothing_and_is_still_drawn() {
    let data = FontData::new(vec![0_u8].into(), 0);
    let glyphs = [Glyph { id: 7, x: 0.0, y: 0.0 }, Glyph { id: 8, x: 5.0, y: 1.0 }];
    let (text, row) = Words::default().row(&data, &glyphs, 10.0);
    assert_eq!((text.as_str(), row.len()), ("", 2));
}
