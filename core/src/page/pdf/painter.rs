//! Takes what Blitz paints and draws it on a sheet of a PDF.

use super::{
    fonts::{Faces, Words},
    paints,
};
use crate::page::narrow;
use anyrender::{
    AntiAliasing, BoxShadowKind, Filter, Glyph, GlyphPixelSnap, MaskMode, NonUniformRoundedRect, NormalizedCoord,
    PaintRef, PaintScene, RenderContext,
};
use image_filters_types::FilterEffect;
use krilla::{
    geom::{Point, Size, Transform},
    paint::{Fill as Ink, FillRule, LineCap, LineJoin, Paint, Pattern, Stroke as Pen, StrokeDash},
    surface::Surface,
};
use peniko::{
    BlendMode, Color, Extend, Fill, FontData, ImageBrushRef, Mix, StyleRef,
    kurbo::{Affine, Cap, Join, Shape, Stroke, Vec2},
};
use std::sync::Arc;

/// What a layer of Blitz left on the sheet.
enum Layer {
    /// This many things to take off again.
    Drawn(u8),
    /// Nothing of it is drawn: paper has no way to show it.
    Hidden,
}

pub struct Painter<'s, 'd> {
    surface: &'s mut Surface<'d>,
    faces: &'s mut Faces,
    words: &'s Words,
    layers: Vec<Layer>,
    hidden: usize,
    grey: bool,
    /// Something was hidden that may be more than a shadow: Blitz blurs a shadow's letters and a mail's own alike.
    pub lost: bool,
}

impl<'s, 'd> Painter<'s, 'd> {
    pub const fn new(surface: &'s mut Surface<'d>, faces: &'s mut Faces, words: &'s Words, grey: bool) -> Self {
        Self { surface, faces, words, layers: Vec::new(), hidden: 0, grey, lost: false }
    }

    /// Takes off what is still on: krilla panics on a sheet left with a layer.
    pub fn end(&mut self) {
        while !self.layers.is_empty() {
            self.pop_layer();
        }
    }

    fn hide(&mut self) {
        self.hidden += 1;
        self.layers.push(Layer::Hidden);
    }

    /// Whether there is anything to draw through this transform.
    fn draws(&self, transform: Affine) -> bool {
        self.hidden == 0 && transform.is_finite() && transform.determinant() != 0.0
    }

    fn ink(&mut self, paint: &PaintRef<'_>, brush: Option<Affine>) -> Option<(Paint, krilla::num::NormalizedF32)> {
        match paint {
            PaintRef::Solid(colour) => {
                let (colour, opacity) = paints::colour(*colour);
                Some((colour.into(), opacity))
            }
            PaintRef::Gradient(gradient) => {
                Some((paints::gradient(gradient, brush.unwrap_or_default())?, krilla::num::NormalizedF32::ONE))
            }
            PaintRef::Image(image) => {
                Some((self.tiles(*image, brush.unwrap_or_default())?, paints::share(image.sampler.alpha)))
            }
            // Blitz has none of these in a mail.
            PaintRef::Resource(_) | PaintRef::Custom(_) | PaintRef::Pattern(_) => None,
        }
    }

    /// A picture repeated both ways, as a background is.
    fn tiles(&mut self, image: ImageBrushRef<'_>, brush: Affine) -> Option<Paint> {
        let (picture, size) = drawable(image, self.grey)?;
        let mut stream = self.surface.stream_builder();
        let mut tile = stream.surface();
        tile.draw_image(picture, size);
        tile.finish();
        let stream = stream.finish();
        Some(Pattern { stream, transform: paints::transform(brush), width: size.width(), height: size.height() }.into())
    }

    /// A picture that fills its shape once. Tiles would show their seams.
    fn once(&mut self, rule: FillRule, transform: Affine, brush: Affine, image: ImageBrushRef<'_>, shape: &impl Shape) {
        let (Some(window), Some((picture, size))) = (paints::path(shape, transform), drawable(image, self.grey)) else {
            return;
        };
        self.surface.push_clip_path(&window, &rule);
        self.surface.push_opacity(paints::share(image.sampler.alpha));
        self.surface.push_transform(&paints::transform(transform * brush));
        self.surface.draw_image(picture, size);
        self.surface.pop();
        self.surface.pop();
        self.surface.pop();
    }
}

fn drawable(image: ImageBrushRef<'_>, grey: bool) -> Option<(krilla::image::Image, Size)> {
    let size = Size::from_wh(narrow(f64::from(image.image.width)), narrow(f64::from(image.image.height)))?;
    Some((paints::picture(image.image, grey)?, size))
}

/// Whether the shape reaches past the picture painted in it, so that the picture is repeated.
fn repeats(image: ImageBrushRef<'_>, brush: Affine, shape: &impl Shape) -> bool {
    const ALMOST: f64 = 1.01;
    let area = brush.inverse().transform_rect_bbox(shape.bounding_box());
    (image.sampler.x_extend == Extend::Repeat && area.x1 > f64::from(image.image.width) * ALMOST)
        || (image.sampler.y_extend == Extend::Repeat && area.y1 > f64::from(image.image.height) * ALMOST)
}

const fn rule(from: Fill) -> FillRule {
    match from {
        Fill::NonZero => FillRule::NonZero,
        Fill::EvenOdd => FillRule::EvenOdd,
    }
}

/// Whether a filter blurs.
fn blurs(filter: &Filter) -> bool {
    filter.nodes().iter().any(|node| matches!(node.effect, FilterEffect::GaussianBlur(_)))
}

impl RenderContext for Painter<'_, '_> {}

impl PaintScene for Painter<'_, '_> {
    fn reset(&mut self) {}

    fn push_layer(
        &mut self,
        fill: Fill,
        blend: impl Into<BlendMode>,
        alpha: f32,
        transform: Affine,
        clip: &impl Shape,
        filter: Option<Arc<Filter>>,
        _backdrop_filter: Option<Arc<Filter>>,
    ) {
        if filter.is_some_and(|filter| blurs(&filter)) {
            self.lost = true;
            return self.hide();
        }
        let Some(window) = paints::path(clip, transform) else { return self.hide() };
        self.surface.push_clip_path(&window, &rule(fill));
        let mix = blend.into().mix;
        let mut on = 1;
        if mix != Mix::Normal {
            self.surface.push_blend_mode(paints::blend(mix));
            self.surface.push_isolated();
            on += 2;
        }
        if alpha < 1.0 {
            self.surface.push_opacity(paints::share(alpha));
            on += 1;
        }
        self.layers.push(Layer::Drawn(on));
    }

    fn push_clip_layer(&mut self, fill: Fill, transform: Affine, clip: &impl Shape) {
        self.push_layer(fill, Mix::Normal, 1.0, transform, clip, None, None);
    }

    fn push_mask_layer(&mut self, _fill: Fill, _mode: MaskMode, _transform: Affine, _clip: &impl Shape) {
        self.hide();
    }

    fn pop_layer(&mut self) {
        match self.layers.pop() {
            Some(Layer::Drawn(on)) => (0..on).for_each(|_| self.surface.pop()),
            Some(Layer::Hidden) => self.hidden -= 1,
            None => {}
        }
    }

    fn stroke<'a>(
        &mut self,
        style: &Stroke,
        transform: Affine,
        brush: impl Into<PaintRef<'a>>,
        brush_transform: Option<Affine>,
        shape: &impl Shape,
        _anti_aliasing: AntiAliasing,
    ) {
        if !self.draws(transform) {
            return;
        }
        let Some(line) = paints::path(shape, Affine::IDENTITY) else { return };
        let Some((paint, opacity)) = self.ink(&brush.into(), brush_transform) else { return };
        let dashes: Vec<f32> = style.dash_pattern.iter().copied().map(narrow).collect();
        self.surface.set_fill(None);
        self.surface.set_stroke(Some(Pen {
            paint,
            width: narrow(style.width),
            miter_limit: narrow(style.miter_limit),
            line_cap: match style.start_cap {
                Cap::Butt => LineCap::Butt,
                Cap::Round => LineCap::Round,
                Cap::Square => LineCap::Square,
            },
            line_join: match style.join {
                Join::Bevel => LineJoin::Bevel,
                Join::Miter => LineJoin::Miter,
                Join::Round => LineJoin::Round,
            },
            opacity,
            dash: (!dashes.is_empty()).then(|| StrokeDash { array: dashes, offset: narrow(style.dash_offset) }),
        }));
        self.surface.push_transform(&paints::transform(transform));
        self.surface.draw_path(&line);
        self.surface.pop();
        self.surface.set_stroke(None);
    }

    fn fill<'a>(
        &mut self,
        style: Fill,
        transform: Affine,
        brush: impl Into<PaintRef<'a>>,
        brush_transform: Option<Affine>,
        shape: &impl Shape,
        _anti_aliasing: AntiAliasing,
    ) {
        if !self.draws(transform) {
            return;
        }
        let brush = brush.into();
        let placed = brush_transform.unwrap_or_default();
        if let PaintRef::Image(image) = &brush
            && !repeats(*image, placed, shape)
        {
            return self.once(rule(style), transform, placed, *image, shape);
        }
        let Some(area) = paints::path(shape, Affine::IDENTITY) else { return };
        let Some((paint, opacity)) = self.ink(&brush, brush_transform) else { return };
        self.surface.set_fill(Some(Ink { paint, opacity, rule: rule(style) }));
        self.surface.push_transform(&paints::transform(transform));
        self.surface.draw_path(&area);
        self.surface.pop();
    }

    fn draw_glyphs<'a, 'p: 'a>(
        &'p mut self,
        font: &'a FontData,
        font_size: f32,
        _pixel_snap: GlyphPixelSnap,
        normalized_coords: &'a [NormalizedCoord],
        _embolden: Vec2,
        _style: impl Into<StyleRef<'a>>,
        brush: impl Into<PaintRef<'a>>,
        brush_alpha: f32,
        transform: Affine,
        glyph_transform: Option<Affine>,
        glyphs: impl Iterator<Item = Glyph> + Clone,
        _anti_aliasing: AntiAliasing,
    ) {
        if !self.draws(transform) {
            return;
        }
        let Some(face) = self.faces.face(font, normalized_coords) else { return };
        let Some((paint, opacity)) = self.ink(&brush.into(), None) else { return };
        let Some(first) = glyphs.clone().next() else { return };
        let (text, row) = self.words.row(font, &glyphs.collect::<Vec<_>>(), font_size);
        self.surface.set_fill(Some(Ink {
            paint,
            opacity: paints::share(opacity.get() * brush_alpha),
            rule: FillRule::NonZero,
        }));
        self.surface.push_transform(&paints::transform(transform));
        // A slant leans each letter over its own foot: the row's foot is the line they share.
        self.surface.push_transform(&Transform::from_translate(first.x, first.y));
        self.surface.push_transform(&paints::transform(glyph_transform.unwrap_or_default()));
        self.surface.draw_glyphs(Point::from_xy(0.0, 0.0), &row, face, &text, font_size, false);
        self.surface.pop();
        self.surface.pop();
        self.surface.pop();
    }

    fn draw_box_shadow(
        &mut self,
        _transform: Affine,
        _box_shape: &NonUniformRoundedRect,
        _offset: Vec2,
        _spread: f64,
        _std_dev: f64,
        _color: Color,
        _kind: BoxShadowKind,
    ) {
        // PDF has no blur, and ink spent on a shadow says nothing.
    }
}
