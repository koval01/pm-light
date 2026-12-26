//! The fonts of a page as krilla takes them, and what each letter drawn stands for, so that a PDF can be searched and
//! copied from.

use anyrender::Glyph;
use blitz_dom::BaseDocument;
use krilla::text::{Font, GlyphId, KrillaGlyph, Tag};
use peniko::FontData;
use skrifa::{FontRef, MetadataProvider as _};
use std::collections::{HashMap, HashSet};

/// Halvings of an axis' range: enough for the fourteen bits a place on it is kept in.
const HALVINGS: u32 = 24;

/// A letter's shape: the font's file, the font in the file, and the shape's number there.
type Shape = (u64, u32, u32);

/// Fonts taken over so far. A font at another weight is another face.
#[derive(Default)]
pub struct Faces(HashMap<(u64, u32, Vec<i16>), Option<Font>>);

impl Faces {
    pub fn face(&mut self, font: &FontData, places: &[i16]) -> Option<Font> {
        self.0
            .entry((font.data.id(), font.index, places.to_vec()))
            .or_insert_with(|| {
                let axes = settings(&FontRef::from_index(font.data.as_ref(), font.index).ok()?, places);
                let (file, _) = font.data.clone().into_raw_parts();
                Font::new_variable(file.into(), font.index, &axes)
            })
            .clone()
    }
}

/// What to set each axis of a variable font to for it to stand at `places`. Blitz hands over where on an axis a font
/// stands between -1 and 1, the font's own table bent in, and krilla wants what was asked for: found by halving, as
/// that table never turns back.
fn settings(font: &FontRef<'_>, places: &[i16]) -> Vec<(Tag, f32)> {
    let axes = font.axes();
    let stands =
        |tag, value: f32, at: usize| axes.location([(tag, value)]).coords().get(at).map_or(0.0, |place| place.to_f32());
    let set = axes.iter().enumerate().map(|(at, axis)| {
        let wanted = f32::from(places.get(at).copied().unwrap_or(0)) / 16_384.0;
        let (mut low, mut high) = (axis.min_value(), axis.max_value());
        if wanted == 0.0 {
            (low, high) = (axis.default_value(), axis.default_value());
        }
        for _ in 0..HALVINGS {
            let middle = f32::midpoint(low, high);
            if stands(axis.tag(), middle, at) < wanted { low = middle } else { high = middle }
        }
        (Tag::new(&axis.tag().to_be_bytes()), high)
    });
    set.collect()
}

/// Ways one shape may begin a cluster that are told apart. A page with more is copied less exactly.
const MOST_FORMS: usize = 64;

/// Shapes drawn together after the first, and the characters all of them stand for.
type Form = (Vec<u32>, String);

/// The text behind the shapes drawn on a page. A shape is not a character: letters join, Arabic ones change with their
/// neighbours, and in Thai or Hindi one letter is several shapes, not always in the order it is written.
#[derive(Default)]
pub struct Words(HashMap<Shape, Vec<Form>>);

impl Words {
    /// Of every line of the page. Walked without recursion.
    pub fn of(document: &BaseDocument) -> Self {
        let mut words = Self::default();
        let mut seen = HashSet::new();
        let mut stack = vec![document.root_node().id];
        while let Some(id) = stack.pop() {
            let Some(node) = document.get_node(id).filter(|_| seen.insert(id)) else { continue };
            stack.extend(node.children.iter().copied());
            stack.extend(node.layout_children.borrow().iter().flatten().copied());
            if let Some(lines) = node.element_data().and_then(|element| element.inline_layout_data.as_deref()) {
                words.read(&lines.text, &lines.layout);
            }
        }
        // The longest first: one shape alone also begins every longer form of it.
        for forms in words.0.values_mut() {
            forms.sort_by_key(|(rest, _)| std::cmp::Reverse(rest.len()));
        }
        words
    }

    fn read<B: parley::Brush>(&mut self, text: &str, layout: &parley::Layout<B>) {
        for run in layout.lines().flat_map(|line| line.runs()) {
            let font = run.font();
            let mut last: Option<(Shape, Form)> = None;
            for cluster in run.clusters() {
                let part = text.get(cluster.text_range()).unwrap_or_default();
                if cluster.is_ligature_continuation() {
                    if let Some((_, (_, whole))) = &mut last {
                        whole.push_str(part);
                    }
                    continue;
                }
                self.keep(last.take());
                let mut shapes = cluster.glyphs().map(|glyph| glyph.id);
                last = shapes
                    .next()
                    .map(|first| ((font.data.id(), font.index, first), (shapes.collect(), part.to_string())));
            }
            self.keep(last);
        }
    }

    fn keep(&mut self, found: Option<(Shape, Form)>) {
        let Some((shape, form)) = found else { return };
        let forms = self.0.entry(shape).or_default();
        if forms.len() < MOST_FORMS && !forms.iter().any(|(rest, _)| *rest == form.0) {
            forms.push(form);
        }
    }

    /// How many of `glyphs` from the first are drawn together, and the text they stand for.
    fn behind(&self, font: &FontData, glyphs: &[Glyph]) -> (usize, &str) {
        let Some((first, rest)) = glyphs.split_first() else { return (0, "") };
        let forms = self.0.get(&(font.data.id(), font.index, first.id)).map_or(&[][..], Vec::as_slice);
        let drawn = |shapes: &[u32]| {
            rest.get(..shapes.len()).is_some_and(|next| next.iter().map(|glyph| glyph.id).eq(shapes.iter().copied()))
        };
        forms.iter().find(|(shapes, _)| drawn(shapes)).map_or((1, ""), |(shapes, text)| (shapes.len() + 1, text))
    }

    /// A row of glyphs as krilla takes it, measured in the size of the letters, and the text behind it.
    pub fn row(&self, font: &FontData, glyphs: &[Glyph], size: f32) -> (String, Vec<KrillaGlyph>) {
        let (mut text, mut row) = (String::new(), Vec::with_capacity(glyphs.len()));
        let foot = glyphs.first().map_or(0.0, |first| first.y);
        let mut left = glyphs;
        while !left.is_empty() {
            let (count, part) = self.behind(font, left);
            let from = text.len();
            text.push_str(part);
            for (at, glyph) in left.iter().take(count).enumerate() {
                let advance = left.get(at + 1).map_or(0.0, |next| next.x - glyph.x) / size;
                let raised = (foot - glyph.y) / size;
                row.push(KrillaGlyph::new(GlyphId::new(glyph.id), advance, 0.0, raised, 0.0, from..text.len(), None));
            }
            left = left.get(count..).unwrap_or_default();
        }
        (text, row)
    }
}

#[cfg(test)]
mod tests;
