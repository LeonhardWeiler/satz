use crate::color::Color;
use crate::display_list::{Op, Paint, Shadow, Stop};
use crate::geom;
use crate::geom::{LineStyle, arrow, closed, pattern};
use crate::image;
use crate::variable::Scope;
use serde::{Deserialize, Serialize};

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Style {
    pub fills: Vec<Fill>,
    pub strokes: Vec<Fill>,
    pub stroke_weight: f32,
    pub stroke_align: Align,
    pub stroke_sides: Vec<f32>,
    pub join: Join,
    pub cap: Cap,
    pub line_style: LineStyle,
    pub arrow_start: bool,
    pub arrow_end: bool,
    pub opacity: f32,
    pub blend: Blend,
    pub effects: Vec<Effect>,
    pub mask: bool,
    pub overprint_fill: bool,
    pub overprint_stroke: bool,
    pub constraints: Constraints,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            fills: Vec::new(),
            strokes: Vec::new(),
            stroke_weight: 1.0,
            stroke_align: Align::Center,
            stroke_sides: Vec::new(),
            join: Join::Miter,
            cap: Cap::None,
            line_style: LineStyle::Solid,
            arrow_start: false,
            arrow_end: false,
            opacity: 1.0,
            blend: Blend::Normal,
            effects: Vec::new(),
            mask: false,
            overprint_fill: false,
            overprint_stroke: false,
            constraints: Constraints::default(),
        }
    }
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Constraint {
    #[default]
    Min,
    Max,
    Stretch,
    Center,
    Scale,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Constraints {
    pub horizontal: Constraint,
    pub vertical: Constraint,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Fill {
    #[serde(rename = "type")]
    pub kind: FillKind,
    pub color: Color,
    pub stops: Vec<FillStop>,
    #[cfg_attr(test, ts(as = "Vec<f32>"))]
    pub transform: [f32; 6],
    pub visible: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub image: Option<String>,
    #[cfg_attr(test, ts(as = "Option<[f32; 3]>", optional))]
    pub adjust: [f32; 3],
}

impl Default for Fill {
    fn default() -> Self {
        Fill {
            kind: FillKind::Solid,
            color: Color::Rgb(0x000000ff),
            stops: Vec::new(),
            transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            visible: true,
            image: None,
            adjust: [0.0; 3],
        }
    }
}

impl Fill {
    pub fn solid(color: impl Into<Color>) -> Fill {
        Fill { color: color.into(), ..Fill::default() }
    }

    pub fn image(hash: &str) -> Fill {
        Fill { kind: FillKind::Image, image: Some(hash.into()), ..Fill::default() }
    }

    fn place(&self, [x, y, w, h]: [f32; 4]) -> [f32; 6] {
        let [a, b, c, d, e, f] = self.transform;
        [w * a, h * b, w * c, h * d, x + w * e, y + h * f]
    }

    pub fn ppi(&self, w: f64, h: f64) -> Option<f64> {
        let info = image::info(self.image.as_deref()?)?;
        let [a, b, c, d, ..] = self.transform.map(f64::from);
        let across = (w * a).hypot(h * b);
        let down = (w * c).hypot(h * d);
        Some(
            (f64::from(info.width) / across).min(f64::from(info.height) / down)
                * crate::doc::PT_PER_IN,
        )
    }
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FillStop {
    pub at: f32,
    pub color: Color,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillKind {
    #[default]
    Solid,
    Linear,
    Radial,
    Image,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Effect {
    #[serde(rename = "type")]
    pub kind: EffectKind,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub color: Color,
    pub visible: bool,
}

impl Default for Effect {
    fn default() -> Self {
        Effect {
            kind: EffectKind::DropShadow,
            x: 0.0,
            y: 3.0,
            radius: 6.0,
            color: Color::Rgb(0x00000040),
            visible: true,
        }
    }
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EffectKind {
    #[default]
    DropShadow,
    Blur,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Inside,
    Center,
    Outside,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Join {
    Miter,
    Round,
    Bevel,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cap {
    None,
    Round,
    Square,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Blend {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

macro_rules! blend_modes {
    ($($mode:ident)*) => {
        impl Blend {
            pub const ALL: [Blend; 16] = [Blend::Normal, $(Blend::$mode,)*];

            pub fn krilla(self) -> krilla::blend::BlendMode {
                match self {
                    Blend::Normal => krilla::blend::BlendMode::Normal,
                    $(Blend::$mode => krilla::blend::BlendMode::$mode,)*
                }
            }

            pub fn skia(self) -> tiny_skia::BlendMode {
                match self {
                    Blend::Normal => tiny_skia::BlendMode::SourceOver,
                    $(Blend::$mode => tiny_skia::BlendMode::$mode,)*
                }
            }
        }
    };
}

blend_modes!(Multiply Screen Overlay Darken Lighten ColorDodge ColorBurn HardLight SoftLight Difference Exclusion Hue Saturation Color Luminosity);

fn paint(f: &Fill, frame: [f32; 4], s: &Scope, overprint: bool) -> Option<Paint> {
    let transform = f.place(frame);
    let mut stops: Vec<_> = f
        .stops
        .iter()
        .map(|stop| Stop { at: stop.at, color: stop.color.rgba(s), ink: stop.color.ink(s) })
        .collect();
    stops.sort_by(|a, b| a.at.total_cmp(&b.at));
    Some(match f.kind {
        FillKind::Solid => Paint::Solid { color: f.color.rgba(s), ink: f.color.ink(s), overprint },
        FillKind::Linear => Paint::Linear { transform, stops, overprint },
        FillKind::Radial => Paint::Radial { transform, stops, overprint },
        FillKind::Image => return None,
    })
}

pub fn paints<'a>(
    fills: &'a [Fill],
    frame: [f32; 4],
    s: &'a Scope<'a>,
    overprint: bool,
) -> impl Iterator<Item = Paint> + 'a {
    fills.iter().filter(|f| f.visible).filter_map(move |f| paint(f, frame, s, overprint))
}

impl Style {
    pub fn shape(
        &self,
        fill: &[f32],
        path: &[f32],
        radii: [f32; 4],
        frame: [f32; 4],
        s: &Scope,
    ) -> Vec<Op> {
        let mut ops = Vec::new();
        for f in self.fills.iter().filter(|f| f.visible) {
            if let Some(paint) = paint(f, frame, s, self.overprint_fill) {
                ops.push(Op::FillPath { paint, path: fill.to_vec() });
            } else if let Some(image) =
                f.image.as_deref().and_then(|h| image::adjusted(h, f.adjust))
            {
                ops.extend([
                    Op::PushClip { path: fill.to_vec(), invert: false },
                    Op::Image { image, transform: f.place(frame) },
                    Op::PopClip,
                ]);
            }
        }
        ops.extend(self.edges(path, radii, frame, s));
        ops
    }

    pub fn edges(&self, path: &[f32], radii: [f32; 4], frame: [f32; 4], s: &Scope) -> Vec<Op> {
        if self.stroke_sides.len() == 4 && closed(path) {
            self.sides(path, radii, frame, s)
        } else {
            self.stroke(path, frame, s)
        }
    }

    fn sides(&self, path: &[f32], radii: [f32; 4], [x, y, w, h]: [f32; 4], s: &Scope) -> Vec<Op> {
        let [t, r, b, l] = [0, 1, 2, 3].map(|i| self.stroke_sides[i]);
        let k = match self.stroke_align {
            Align::Inside => 0.0,
            Align::Center => 0.5,
            Align::Outside => 1.0,
        };
        let [x, y, w, h] = [x - l * k, y - t * k, w + (l + r) * k, h + (t + b) * k];
        let [iw, ih] = [(w - l - r).max(0.0), (h - t - b).max(0.0)];
        let weights = [[l, t], [r, t], [r, b], [l, b]];
        let grown = |k: f32| {
            [0, 1, 2, 3].map(|i| {
                let r = radii[i];
                weights[i].map(|w| if r > 0.0 { (r + w * k).max(0.0) } else { 0.0 })
            })
        };
        let mut ring = geom::round_rect([x, y, w, h], grown(k));
        let [a, b, c, d] = grown(k - 1.0).map(|[rx, ry]| [-rx.min(iw), ry.min(ih)]);
        ring.extend(geom::round_rect([x + l + iw, y + t, -iw, ih], [b, a, d, c]));
        let mut ops = Vec::new();
        for paint in paints(&self.strokes, [x, y, w, h], s, self.overprint_stroke) {
            ops.push(Op::FillPath { paint, path: ring.clone() });
        }
        if self.stroke_align == Align::Inside && !ops.is_empty() {
            ops.insert(0, Op::PushClip { path: path.to_vec(), invert: false });
            ops.push(Op::PopClip);
        }
        ops
    }

    pub fn stroke(&self, path: &[f32], frame: [f32; 4], s: &Scope) -> Vec<Op> {
        let mut ops = Vec::new();
        let closed = closed(path);
        let align = if closed { self.stroke_align } else { Align::Center };
        let mut line = pattern(path, self.line_style, self.stroke_weight);
        if !closed {
            for (on, end) in [(self.arrow_start, false), (self.arrow_end, true)] {
                if on {
                    line.extend(arrow(path, end, self.stroke_weight));
                }
            }
        }
        for paint in paints(&self.strokes, frame, s, self.overprint_stroke) {
            let stroke = Op::StrokePath {
                paint,
                width: self.stroke_weight * if align == Align::Center { 1.0 } else { 2.0 },
                cap: if self.line_style == LineStyle::Dotted { Cap::Round } else { self.cap }
                    as u32,
                join: self.join as u32,
                path: line.clone(),
            };
            if align == Align::Center {
                ops.push(stroke);
            } else {
                ops.push(Op::PushClip { path: path.to_vec(), invert: align == Align::Outside });
                ops.push(stroke);
                ops.push(Op::PopClip);
            }
        }
        ops
    }

    pub fn layer(&self, s: &Scope) -> Option<Op> {
        let effects = || self.effects.iter().filter(|e| e.visible);
        let blur = effects()
            .filter(|e| e.kind == EffectKind::Blur)
            .map(|e| e.radius / 2.0)
            .fold(0.0, f32::max);
        let shadows: Vec<Shadow> = effects()
            .filter(|e| e.kind == EffectKind::DropShadow)
            .map(|e| Shadow {
                offset: [e.x, e.y],
                blur: e.radius / 2.0,
                color: e.color.rgba(s),
                ink: e.color.ink(s),
            })
            .collect();
        (self.opacity < 1.0 || self.blend != Blend::Normal || blur > 0.0 || !shadows.is_empty())
            .then(|| Op::PushLayer {
                opacity: self.opacity.clamp(0.0, 1.0),
                blend: self.blend,
                blur,
                shadows,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display_list::{CLOSE, LINE, MOVE};
    use crate::geom;
    use crate::variable::{Modes, Palette};

    fn scope<T>(f: impl FnOnce(&Scope) -> T) -> T {
        let (palette, modes) = (Palette::default(), Modes::new());
        f(&Scope { palette: &palette, modes: &modes })
    }

    const SQUARE: [f32; 10] = [MOVE, 0.0, 0.0, LINE, 10.0, 0.0, LINE, 10.0, 10.0, CLOSE];

    #[test]
    fn hidden_fills_paint_nothing() {
        let fills = [Fill { visible: false, ..Fill::solid(Color::Rgb(0xff)) }];
        assert_eq!(scope(|s| paints(&fills, [0.0; 4], s, false).count()), 0);
    }

    #[test]
    fn inside_and_outside_strokes_clip_to_the_shape_at_twice_the_width_but_open_paths_stroke_centred()
     {
        for (align, invert) in [(Align::Inside, false), (Align::Outside, true)] {
            let style = Style {
                strokes: vec![Fill::solid(Color::Rgb(0xff))],
                stroke_align: align,
                stroke_weight: 2.0,
                ..Style::default()
            };
            let ops = scope(|s| style.shape(&SQUARE, &SQUARE, [0.0; 4], [0.0; 4], s));
            assert!(
                matches!(
                    ops[..],
                    [Op::PushClip { invert: i, .. }, Op::StrokePath { width: 4.0, .. }, Op::PopClip] if i == invert
                ),
                "{align:?}: {ops:?}"
            );
            let open = scope(|s| style.shape(&SQUARE[..9], &SQUARE[..9], [0.0; 4], [0.0; 4], s));
            assert!(matches!(open[..], [Op::StrokePath { width: 2.0, .. }]), "{align:?}: {open:?}");
        }
    }

    #[test]
    fn sides_fill_a_ring_of_their_own_weights_clipped_to_the_shape_inside() {
        let style = |stroke_align| Style {
            strokes: vec![Fill::solid(Color::Rgb(0xff))],
            stroke_align,
            stroke_sides: vec![1.0, 0.0, 2.0, 0.0],
            ..Style::default()
        };
        let ops = scope(|s| {
            style(Align::Outside).shape(&SQUARE, &SQUARE, [0.0; 4], [0.0, 0.0, 10.0, 10.0], s)
        });
        let [Op::FillPath { path, .. }] = &ops[..] else { panic!("{ops:?}") };
        assert_eq!(geom::bounds(path), [0.0, -1.0, 10.0, 13.0]);
        assert!(!geom::contains(path, 5.0, 5.0));
        assert!(geom::contains(path, 5.0, -0.5));
        assert!(geom::contains(path, 5.0, 11.0));
        let ops = scope(|s| {
            style(Align::Inside).shape(&SQUARE, &SQUARE, [0.0; 4], [0.0, 0.0, 10.0, 10.0], s)
        });
        let [Op::PushClip { invert: false, .. }, Op::FillPath { path, .. }, Op::PopClip] = &ops[..]
        else {
            panic!("{ops:?}")
        };
        assert_eq!(geom::bounds(path), [0.0, 0.0, 10.0, 10.0]);
        assert!(geom::contains(path, 5.0, 9.0) && !geom::contains(path, 5.0, 5.0));
    }

    #[test]
    fn sides_follow_the_corner_radius_on_both_edges() {
        let frame = [0.0, 0.0, 100.0, 100.0];
        let radii = [40.0, 0.0, 40.0, 5.0];
        let shape = geom::Shape::Rect { radius: 0.0, corners: radii.to_vec() };
        let path = geom::outline(&shape, frame);
        for (stroke_align, k) in
            [(Align::Inside, 0.0), (Align::Center, 5.0), (Align::Outside, 10.0)]
        {
            let style = Style {
                strokes: vec![Fill::solid(Color::Rgb(0xff))],
                stroke_align,
                stroke_sides: vec![10.0; 4],
                ..Style::default()
            };
            let ops = scope(|s| style.edges(&path, radii, frame, s));
            let ring = ops
                .iter()
                .find_map(|op| if let Op::FillPath { path, .. } = op { Some(path) } else { None })
                .unwrap();
            let across = |r: f32| {
                let at = 40.0 - (r + k) * std::f32::consts::FRAC_1_SQRT_2;
                geom::contains(ring, at, at) && geom::contains(ring, 100.0 - at, 100.0 - at)
            };
            assert!(!across(40.5) && across(39.5) && across(30.5) && !across(29.5));
            assert!(geom::contains(ring, 99.5 + k, 0.5 - k));
            assert!(!geom::contains(ring, 12.0 - k, 88.0 + k));
        }
        let wide = Style {
            strokes: vec![Fill::solid(Color::Rgb(0xff))],
            stroke_align: Align::Inside,
            stroke_sides: vec![0.0, 90.0, 0.0, 0.0],
            ..Style::default()
        };
        let ops = scope(|s| wide.edges(&path, radii, frame, s));
        let [_, Op::FillPath { path, .. }, _] = &ops[..] else { panic!("{ops:?}") };
        assert!(geom::contains(path, 20.0, 50.0) && !geom::contains(path, 5.0, 50.0));
    }
}
