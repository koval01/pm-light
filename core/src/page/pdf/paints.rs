//! Colours, gradients, pictures and outlines of Blitz as krilla takes them.

use crate::page::narrow;
use krilla::{
    blend::BlendMode,
    color::rgb,
    geom::{Path, PathBuilder, Transform},
    image::Image,
    num::NormalizedF32,
    paint::{LinearGradient, Paint, RadialGradient, SpreadMethod, Stop, SweepGradient},
};
use peniko::{
    Color, Extend, Gradient, GradientKind, ImageAlphaType, ImageData, ImageFormat, Mix,
    color::Srgb,
    kurbo::{Affine, PathEl, Shape},
};

/// How far a curve may stand from the outline it follows, in the page's pixels.
const CLOSE: f64 = 0.05;

pub fn transform(from: Affine) -> Transform {
    let [xx, yx, xy, yy, x, y] = from.as_coeffs().map(narrow);
    Transform::from_row(xx, yx, xy, yy, x, y)
}

pub fn share(of_one: f32) -> NormalizedF32 {
    NormalizedF32::new(of_one.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE)
}

/// Nothing for an outline with nothing in it, or one that is no number.
pub fn path(shape: &impl Shape, moved: Affine) -> Option<Path> {
    let mut path = PathBuilder::new();
    for part in shape.path_elements(CLOSE) {
        match moved * part {
            PathEl::MoveTo(to) => path.move_to(narrow(to.x), narrow(to.y)),
            PathEl::LineTo(to) => path.line_to(narrow(to.x), narrow(to.y)),
            PathEl::QuadTo(by, to) => path.quad_to(narrow(by.x), narrow(by.y), narrow(to.x), narrow(to.y)),
            PathEl::CurveTo(by, then, to) => {
                path.cubic_to(narrow(by.x), narrow(by.y), narrow(then.x), narrow(then.y), narrow(to.x), narrow(to.y));
            }
            PathEl::ClosePath => path.close(),
        }
    }
    path.finish()
}

/// A colour, and how much of what is under it it hides.
pub fn colour(from: Color) -> (rgb::Color, NormalizedF32) {
    let colour = from.to_rgba8();
    (rgb::Color::new(colour.r, colour.g, colour.b), share(from.components[3]))
}

pub fn gradient(from: &Gradient, moved: Affine) -> Option<Paint> {
    let stops: Vec<Stop> = from
        .stops
        .iter()
        .map(|stop| {
            let (color, opacity) = colour(stop.color.to_alpha_color::<Srgb>());
            Stop { offset: share(stop.offset), color: color.into(), opacity }
        })
        .collect();
    if stops.is_empty() {
        return None;
    }
    let spread_method = match from.extend {
        Extend::Pad => SpreadMethod::Pad,
        Extend::Repeat => SpreadMethod::Repeat,
        Extend::Reflect => SpreadMethod::Reflect,
    };
    let transform = transform(moved);
    Some(match from.kind {
        GradientKind::Linear(line) => LinearGradient {
            x1: narrow(line.start.x),
            y1: narrow(line.start.y),
            x2: narrow(line.end.x),
            y2: narrow(line.end.y),
            transform,
            spread_method,
            stops,
            anti_alias: false,
        }
        .into(),
        GradientKind::Radial(rings) => RadialGradient {
            fx: narrow(rings.start_center.x),
            fy: narrow(rings.start_center.y),
            fr: rings.start_radius,
            cx: narrow(rings.end_center.x),
            cy: narrow(rings.end_center.y),
            cr: rings.end_radius,
            transform,
            spread_method,
            stops,
            anti_alias: false,
        }
        .into(),
        GradientKind::Sweep(turn) => SweepGradient {
            cx: narrow(turn.center.x),
            cy: narrow(turn.center.y),
            start_angle: turn.start_angle.to_degrees(),
            end_angle: turn.end_angle.to_degrees(),
            transform,
            spread_method,
            stops,
            anti_alias: false,
        }
        .into(),
    })
}

/// A picture's points in the order and the kind krilla takes. Nothing when there are not as many as its size says.
pub fn picture(from: &ImageData) -> Option<Image> {
    let mut points = from.data.as_ref().to_vec();
    if points.is_empty() || from.format.size_in_bytes(from.width, from.height) != Some(points.len()) {
        return None;
    }
    for point in points.as_chunks_mut::<4>().0 {
        if from.format == ImageFormat::Bgra8 {
            point.swap(0, 2);
        }
        let [red, green, blue, alpha] = point;
        if from.alpha_type == ImageAlphaType::AlphaPremultiplied && *alpha != 0 {
            for part in [red, green, blue] {
                let whole = (u16::from(*part) * 255 + u16::from(*alpha) / 2) / u16::from(*alpha);
                *part = u8::try_from(whole).unwrap_or(u8::MAX);
            }
        }
    }
    Some(Image::from_rgba8(points, from.width, from.height))
}

pub const fn blend(from: Mix) -> BlendMode {
    match from {
        Mix::Normal => BlendMode::Normal,
        Mix::Multiply => BlendMode::Multiply,
        Mix::Screen => BlendMode::Screen,
        Mix::Overlay => BlendMode::Overlay,
        Mix::Darken => BlendMode::Darken,
        Mix::Lighten => BlendMode::Lighten,
        Mix::ColorDodge => BlendMode::ColorDodge,
        Mix::ColorBurn => BlendMode::ColorBurn,
        Mix::HardLight => BlendMode::HardLight,
        Mix::SoftLight => BlendMode::SoftLight,
        Mix::Difference => BlendMode::Difference,
        Mix::Exclusion => BlendMode::Exclusion,
        Mix::Hue => BlendMode::Hue,
        Mix::Saturation => BlendMode::Saturation,
        Mix::Color => BlendMode::Color,
        Mix::Luminosity => BlendMode::Luminosity,
    }
}
