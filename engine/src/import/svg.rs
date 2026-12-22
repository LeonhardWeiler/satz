use super::{
    BLENDS, Clip, Group, Ink, Item, Lost, Paints, Res, Shape, Tile, coeffs, gradient, image,
    joined, luminance, painted, resolved, rgba, scale, then,
};
use crate::color::byte;
use crate::error::Error;
use crate::sheets::Sheet;
use crate::style::{Cap, Effect, EffectKind, Fill, FillKind, FillStop, Join};
use crate::text;
use kurbo::{Affine, BezPath, Rect};
use linesweeper::{BinaryOp, FillRule, binary_op};
use usvg::filter::{Input, Kind};
use usvg::tiny_skia_path::{PathSegment, Point};

const SERIF: &str = "Source Serif 4";

pub fn sheet(bytes: &[u8], lost: &mut Lost) -> Res<Sheet> {
    let mut options = usvg::Options { dpi: 72.0, font_family: SERIF.into(), ..Default::default() };
    let fonts = options.fontdb_mut();
    for id in 0..text::fonts_added() {
        fonts.load_font_data(text::font_bytes(id as u32).to_vec());
    }
    fonts.set_serif_family(SERIF);
    fonts.set_sans_serif_family(SERIF);
    fonts.set_cursive_family(SERIF);
    fonts.set_fantasy_family(SERIF);
    fonts.set_monospace_family(SERIF);
    let tree = usvg::Tree::from_data(bytes, &options)
        .map_err(|e| Error::NotAnSvg { message: e.to_string() })?;
    let mut items = Vec::new();
    Reader { fonts: tree.fontdb(), lost }.group(tree.root(), Affine::IDENTITY, &mut items);
    let size = tree.size();
    Ok(Sheet { name: None, width: size.width().into(), height: size.height().into(), items })
}

fn affine(t: usvg::Transform) -> Affine {
    Affine::new([t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(f64::from))
}

fn rect(r: usvg::NonZeroRect) -> Rect {
    Rect::new(r.x().into(), r.y().into(), r.right().into(), r.bottom().into())
}

fn bez(path: &usvg::tiny_skia_path::Path) -> BezPath {
    let at = |p: Point| (f64::from(p.x), f64::from(p.y));
    let mut out = BezPath::new();
    for s in path.segments() {
        match s {
            PathSegment::MoveTo(p) => out.move_to(at(p)),
            PathSegment::LineTo(p) => out.line_to(at(p)),
            PathSegment::QuadTo(q, p) => out.quad_to(at(q), at(p)),
            PathSegment::CubicTo(a, b, p) => out.curve_to(at(a), at(b), at(p)),
            PathSegment::Close => out.close_path(),
        }
    }
    out
}

fn outline(g: &usvg::Group, t: Affine) -> Option<BezPath> {
    let paths = g.children().iter().map(|n| match n {
        usvg::Node::Path(p) => {
            let path = t * bez(p.data());
            let even_odd = p.fill().is_some_and(|f| f.rule() == usvg::FillRule::EvenOdd);
            Some(resolved(&path, even_odd).unwrap_or(path))
        }
        usvg::Node::Text(p) => outline(p.flattened(), t * affine(p.flattened().transform())),
        usvg::Node::Group(g) if g.clip_path().is_none() => outline(g, t * affine(g.transform())),
        _ => None,
    });
    paths.reduce(|a, b| {
        let both = binary_op(&a?, &b?, FillRule::NonZero, BinaryOp::Union).ok()?;
        Some(joined(&both))
    })?
}

struct Reader<'a> {
    fonts: &'a usvg::fontdb::Database,
    lost: &'a mut Lost,
}

impl Reader<'_> {
    fn group(&mut self, g: &usvg::Group, t: Affine, out: &mut Vec<Item>) {
        let t = t * affine(g.transform());
        let mut items = Vec::new();
        for n in g.children() {
            self.node(n, t, &mut items);
        }
        if let Some(effects) = self.effects(g, t) {
            let inner = Group { items, effects, ..Group::default() };
            items = vec![];
            inner.finish(&mut items);
        }
        if let Some(c) = g.clip_path() {
            items = self.clipped(c, t, items);
        }
        if let Some(m) = g.mask() {
            items = self.masked(m, t, items);
        }
        let blend = BLENDS.get(g.blend_mode() as usize).copied();
        if blend.is_none() {
            self.lost.insert("the blend mode plus-lighter".into());
        }
        let blend = blend.unwrap_or(crate::style::Blend::Normal);
        Group { items, opacity: g.opacity().get(), blend, ..Group::default() }.finish(out);
    }

    fn node(&mut self, n: &usvg::Node, t: Affine, out: &mut Vec<Item>) {
        match n {
            usvg::Node::Group(g) => self.group(g, t, out),
            usvg::Node::Path(p) if p.is_visible() => out.extend(self.path(p, t)),
            usvg::Node::Text(p) => {
                for span in p.chunks().iter().flat_map(usvg::TextChunk::spans) {
                    if let Some(usvg::FontFamily::Named(name)) = span.font().families().first()
                        && !self.fonts.faces().any(|f| f.families.iter().any(|f| f.0 == *name))
                    {
                        self.lost.insert(format!("the font {name}"));
                    }
                }
                self.group(p.flattened(), t, out);
            }
            usvg::Node::Image(i) if i.is_visible() => match i.kind() {
                usvg::ImageKind::PNG(b) | usvg::ImageKind::JPEG(b) => {
                    let (w, h) = (i.size().width().into(), i.size().height().into());
                    let fit = t * Affine::scale_non_uniform(w, h);
                    out.push(Item::Shape(image(b.to_vec(), fit)));
                }
                usvg::ImageKind::SVG(tree) => self.group(tree.root(), t, out),
                usvg::ImageKind::GIF(_) | usvg::ImageKind::WEBP(_) => {
                    self.lost.insert("GIF and WebP images".into());
                }
            },
            usvg::Node::Path(_) | usvg::Node::Image(_) => {}
        }
    }

    fn effects(&mut self, g: &usvg::Group, t: Affine) -> Option<Vec<Effect>> {
        if g.filters().is_empty() {
            return None;
        }
        let effect = |f: &usvg::filter::Filter| {
            let [p] = f.primitives() else { return None };
            let of = |input: &Input, x: f32, y: f32| {
                (*input == Input::SourceGraphic && x == y).then_some(2.0 * x * scale(t))
            };
            match p.kind() {
                Kind::GaussianBlur(b) => Some(Effect {
                    kind: EffectKind::Blur,
                    x: 0.0,
                    y: 0.0,
                    radius: of(b.input(), b.std_dev_x().get(), b.std_dev_y().get())?,
                    ..Effect::default()
                }),
                Kind::DropShadow(s) => {
                    let [a, b, c, d, ..] = coeffs(t);
                    let color = s.color();
                    Some(Effect {
                        kind: EffectKind::DropShadow,
                        x: a * s.dx() + c * s.dy(),
                        y: b * s.dx() + d * s.dy(),
                        radius: of(s.input(), s.std_dev_x().get(), s.std_dev_y().get())?,
                        color: rgba([color.red, color.green, color.blue, byte(s.opacity().get())]),
                        ..Effect::default()
                    })
                }
                _ => None,
            }
        };
        let effects: Option<Vec<_>> = g.filters().iter().map(|f| effect(f)).collect();
        if effects.is_none() {
            self.lost.insert("filters".into());
        }
        effects
    }

    fn clipped(&mut self, c: &usvg::ClipPath, t: Affine, items: Vec<Item>) -> Vec<Item> {
        let items = match c.clip_path() {
            Some(outer) => self.clipped(outer, t, items),
            None => items,
        };
        let t = t * affine(c.transform());
        if let Some(path) = outline(c.root(), t) {
            return Clip::new(path).cut_all(items);
        }
        let mut mask = Vec::new();
        for n in c.root().children() {
            self.node(n, t, &mut mask);
        }
        let mut out = Vec::new();
        Group { items, mask: Some(mask), ..Group::default() }.finish(&mut out);
        out
    }

    fn masked(&mut self, m: &usvg::Mask, t: Affine, items: Vec<Item>) -> Vec<Item> {
        let mut mask = Vec::new();
        for n in m.root().children() {
            self.node(n, t, &mut mask);
        }
        let mask = match m.kind() {
            usvg::MaskType::Alpha => Some(mask),
            usvg::MaskType::Luminance => luminance(mask),
        };
        let Some(mask) = mask else {
            self.lost.insert("masks".into());
            return items;
        };
        let mut mask = Clip::new(t * kurbo::Shape::to_path(&rect(m.rect()), 0.1)).cut_all(mask);
        if let Some(outer) = m.mask() {
            mask = self.masked(outer, t, mask);
        }
        let mut out = Vec::new();
        Group { items, mask: Some(mask), ..Group::default() }.finish(&mut out);
        out
    }

    fn path(&mut self, p: &usvg::Path, t: Affine) -> Vec<Item> {
        let path = t * bez(p.data());
        let area = kurbo::Shape::bounding_box(&path);
        let stroke = p.stroke();
        let size = scale(t);
        let line = area.inflate(
            stroke.map_or(0.0, |s| f64::from(2.0 * s.width().get() * size)),
            stroke.map_or(0.0, |s| f64::from(2.0 * s.width().get() * size)),
        );
        let paints = Paints {
            fill: p.fill().and_then(|f| self.ink(f.paint(), f.opacity().get(), t, area)),
            stroke: stroke.and_then(|s| self.ink(s.paint(), s.opacity().get(), t, line)),
            dashes: stroke
                .and_then(usvg::Stroke::dasharray)
                .unwrap_or_default()
                .iter()
                .map(|d| f64::from(d * size))
                .collect(),
            offset: stroke.map_or(0.0, |s| (s.dashoffset() * size).into()),
            stroke_first: p.paint_order() == usvg::PaintOrder::StrokeAndFill,
            even_odd: p.fill().is_some_and(|f| f.rule() == usvg::FillRule::EvenOdd),
        };
        let shape = Shape {
            path: crate::doc::path_of(&path),
            weight: stroke.map_or(1.0, |s| s.width().get() * size),
            join: match stroke.map(usvg::Stroke::linejoin) {
                Some(usvg::LineJoin::Round) => Join::Round,
                Some(usvg::LineJoin::Bevel) => Join::Bevel,
                _ => Join::Miter,
            },
            cap: match stroke.map(usvg::Stroke::linecap) {
                Some(usvg::LineCap::Round) => Cap::Round,
                Some(usvg::LineCap::Square) => Cap::Square,
                _ => Cap::None,
            },
            ..Shape::default()
        };
        painted(shape, paints, self.lost)
    }

    fn ink(&mut self, p: &usvg::Paint, alpha: f32, t: Affine, area: Rect) -> Option<Ink> {
        let mut stops = |g: &usvg::BaseGradient| -> Vec<FillStop> {
            if g.spread_method() != usvg::SpreadMethod::Pad {
                self.lost.insert("repeating gradients".into());
            }
            g.stops()
                .iter()
                .map(|s| {
                    let c = s.color();
                    let a = byte(s.opacity().get() * alpha);
                    FillStop { at: s.offset().get(), color: rgba([c.red, c.green, c.blue, a]) }
                })
                .collect()
        };
        Some(Ink::Fill(match p {
            usvg::Paint::Color(c) => Fill::solid(rgba([c.red, c.green, c.blue, byte(alpha)])),
            usvg::Paint::LinearGradient(g) => {
                let (dx, dy) = (g.x2() - g.x1(), g.y2() - g.y1());
                let base = [dx, dy, -dy, dx, g.x1(), g.y1()];
                let m = coeffs(t * affine(g.transform()));
                gradient(FillKind::Linear, then(m, base), stops(g))
            }
            usvg::Paint::RadialGradient(g) => {
                let r = g.r().get();
                let m = coeffs(t * affine(g.transform()));
                gradient(FillKind::Radial, then(m, [r, 0.0, 0.0, r, g.cx(), g.cy()]), stops(g))
            }
            usvg::Paint::Pattern(p) => {
                let t = t * affine(p.transform());
                let cell = rect(p.rect());
                let mut items = Vec::new();
                self.group(p.root(), t * Affine::translate((cell.x0, cell.y0)), &mut items);
                let items = Clip::new(t * kurbo::Shape::to_path(&cell, 0.1)).cut_all(items);
                let tile = Tile { items, cell, step: [cell.width(), cell.height()], t };
                let items = tile.repeat(area, self.lost);
                let mut out = Vec::new();
                Group { items, opacity: alpha, ..Group::default() }.finish(&mut out);
                return Some(Ink::Tiles(out));
            }
        }))
    }
}
