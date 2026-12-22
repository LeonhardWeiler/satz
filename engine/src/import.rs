#![deny(
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

mod pdf;
mod svg;

use crate::color::{Color, byte};
use crate::display_list::CUBIC;
use crate::doc::{bez, path_of, subpaths};
use crate::error::{Error, Res};
use crate::geom;
use crate::sheets::{Group, Item, Shape};
use crate::style::{Blend, Cap, Fill, FillKind, FillStop, Join};
use kurbo::{Affine, BezPath, Rect, Shape as _};
use linesweeper::{BinaryOp, FillRule, binary_op};
use std::collections::BTreeSet;

pub(crate) type Lost = BTreeSet<String>;

const MAX_COPIES: f64 = 1000.0;
const MAX_REPEATS: f64 = 20_000.0;

pub fn import(bytes: &[u8], name: &str) -> Res<Vec<Vec<u8>>> {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let mut lost = Lost::new();
    let sheets = match ext.as_str() {
        "svg" => vec![svg::sheet(bytes, &mut lost)?],
        "pdf" => pdf::sheets(bytes, &mut lost)?,
        "fig" => crate::fig::sheets(bytes, &mut lost)?,
        _ => return Err(Error::NotImportable),
    };
    let lost = serde_json::to_vec(&lost).map_err(crate::error::err)?;
    Ok([lost].into_iter().chain(crate::sheets::pack(sheets)).collect())
}

pub(crate) fn rgba([r, g, b, a]: [u8; 4]) -> Color {
    Color::Rgb(u32::from_be_bytes([r, g, b, a]))
}

pub(crate) fn gradient(kind: FillKind, transform: [f32; 6], stops: Vec<FillStop>) -> Fill {
    Fill { kind, stops, transform, ..Fill::default() }
}

pub(crate) fn then([a, b, c, d, e, f]: [f32; 6], [p, q, r, s, t, u]: [f32; 6]) -> [f32; 6] {
    [
        a * p + c * q,
        b * p + d * q,
        a * r + c * s,
        b * r + d * s,
        a * t + c * u + e,
        b * t + d * u + f,
    ]
}

fn last(path: &[f32]) -> [f32; 2] {
    match path {
        [.., x, y] => [*x, *y],
        _ => [0.0; 2],
    }
}

pub(crate) fn quad(path: &mut Vec<f32>, [qx, qy]: [f32; 2], [x, y]: [f32; 2]) {
    let [sx, sy] = last(path);
    let k = 2.0 / 3.0;
    path.extend([
        CUBIC,
        sx + k * (qx - sx),
        sy + k * (qy - sy),
        x + k * (qx - x),
        y + k * (qy - y),
        x,
        y,
    ]);
}

pub(crate) fn image(bytes: Vec<u8>, t: Affine) -> Shape {
    Shape {
        path: path_of(&(t * Rect::new(0.0, 0.0, 1.0, 1.0).to_path(0.1))),
        fills: vec![Fill { kind: FillKind::Image, transform: coeffs(t), ..Fill::default() }],
        image: bytes,
        ..Shape::default()
    }
}

fn coeffs(t: Affine) -> [f32; 6] {
    t.as_coeffs().map(|v| v as f32)
}

fn scale(t: Affine) -> f32 {
    t.determinant().abs().sqrt() as f32
}

const BLENDS: [Blend; 16] = {
    use Blend::{
        Color, ColorBurn, ColorDodge, Darken, Difference, Exclusion, HardLight, Hue, Lighten,
        Luminosity, Multiply, Normal, Overlay, Saturation, Screen, SoftLight,
    };
    [
        Normal, Multiply, Screen, Overlay, Darken, Lighten, ColorDodge, ColorBurn, HardLight,
        SoftLight, Difference, Exclusion, Hue, Saturation, Color, Luminosity,
    ]
};

fn joined(c: &linesweeper::topology::Contours) -> BezPath {
    c.contours().flat_map(|c| c.path.elements().to_vec()).collect()
}

fn resolved(path: &BezPath, even_odd: bool) -> Option<BezPath> {
    if !even_odd {
        return None;
    }
    let flat = |rule| Some(joined(&binary_op(path, &BezPath::new(), rule, BinaryOp::Union).ok()?));
    let [a, b] = [flat(FillRule::EvenOdd)?, flat(FillRule::NonZero)?];
    ((a.area().abs() - b.area().abs()).abs() > 0.01).then_some(a)
}

fn black(path: &BezPath) -> Shape {
    Shape { path: path_of(path), fills: vec![Fill::default()], ..Shape::default() }
}

fn reach(item: &Item) -> Rect {
    match item {
        Item::Shape(s) => {
            let [x, y, w, h] = geom::bounds(&s.path).map(f64::from);
            let pad = if s.strokes.is_empty() { 0.0 } else { 2.0 * f64::from(s.weight) };
            Rect::new(x, y, x + w, y + h).inflate(pad, pad)
        }
        Item::Group(g) => {
            let r = g.items.iter().map(reach).reduce(|a, b| a.union(b)).unwrap_or_default();
            let far = g.effects.iter().map(|e| f64::from(e.radius + e.x.abs().max(e.y.abs())));
            let pad = far.sum();
            r.inflate(pad, pad)
        }
    }
}

fn apart(a: Rect, b: Rect) -> bool {
    a.x1 <= b.x0 && a.x0 < b.x0
        || b.x1 <= a.x0 && b.x0 < a.x0
        || a.y1 <= b.y0 && a.y0 < b.y0
        || b.y1 <= a.y0 && b.y0 < a.y0
}

struct Clip {
    path: BezPath,
    rect: Option<Rect>,
}

impl Clip {
    fn new(path: BezPath) -> Clip {
        let r = path.bounding_box();
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-4 * b.max(1.0);
        let whole =
            near(path.area().abs(), r.area()) && near(path.perimeter(0.1), r.perimeter(0.1));
        Clip { rect: whole.then_some(r), path }
    }

    fn cut_all(&self, items: Vec<Item>) -> Vec<Item> {
        let mut out = vec![];
        items.into_iter().filter_map(|i| self.cut(i)).for_each(|i| push(&mut out, i));
        out
    }

    fn cut(&self, mut item: Item) -> Option<Item> {
        let b = reach(&item);
        if apart(b, self.path.bounding_box()) {
            return None;
        }
        if self.rect.is_some_and(|r| r.union(b) == r) {
            return Some(item);
        }
        if let Item::Shape(s) = &mut item
            && s.strokes.is_empty()
        {
            let whole = path_of(&b.to_path(0.1));
            let cut = match self.rect {
                Some(r) if s.path == whole => Some(r.intersect(b).to_path(0.1)),
                _ => {
                    binary_op(&bez(&s.path), &self.path, FillRule::NonZero, BinaryOp::Intersection)
                        .ok()
                        .map(|c| joined(&c))
                }
            };
            if let Some(cut) = cut {
                s.path = path_of(&cut);
                return (!s.path.is_empty()).then_some(item);
            }
        }
        let over =
            binary_op(&b.to_path(0.1), &self.path, FillRule::NonZero, BinaryOp::Difference).ok();
        if over.is_some_and(|c| joined(&c).area().abs() < 0.01) {
            return Some(item);
        }
        let mask = Some(vec![Item::Shape(black(&self.path))]);
        let blend = std::mem::replace(look(&mut item).1, Blend::Normal);
        Some(Item::Group(Group { items: vec![item], mask, blend, ..Group::default() }))
    }
}

fn push(out: &mut Vec<Item>, item: Item) {
    if let (Some(Item::Group(a)), Item::Group(b)) = (out.last_mut(), &item)
        && b.mask.is_some()
        && b == &(Group { items: b.items.clone(), mask: a.mask.clone(), ..Group::default() })
        && a.opacity == 1.0
        && a.blend == Blend::Normal
        && a.effects.is_empty()
    {
        b.items.iter().for_each(|i| push(&mut a.items, i.clone()));
    } else {
        out.push(item);
    }
}

fn look(item: &mut Item) -> (&mut f32, &mut Blend) {
    match item {
        Item::Shape(s) => (&mut s.opacity, &mut s.blend),
        Item::Group(g) => (&mut g.opacity, &mut g.blend),
    }
}

impl Group {
    fn finish(mut self, out: &mut Vec<Item>) {
        if self.items.is_empty() || self.mask.as_ref().is_some_and(Vec::is_empty) {
            return;
        }
        if self.mask.is_none() && self.effects.is_empty() {
            let plain = self.opacity == 1.0 && self.blend == Blend::Normal;
            if let [one] = &mut self.items[..] {
                let (opacity, blend) = look(one);
                if *blend == Blend::Normal || self.blend == Blend::Normal {
                    *opacity *= self.opacity;
                    if self.blend != Blend::Normal {
                        *blend = self.blend;
                    }
                    out.append(&mut self.items);
                    return;
                }
            }
            if plain {
                self.items.into_iter().for_each(|i| push(out, i));
                return;
            }
        }
        push(out, Item::Group(self));
    }
}

enum Ink {
    Fill(Fill),
    Tiles(Vec<Item>),
}

#[derive(Default)]
struct Paints {
    fill: Option<Ink>,
    stroke: Option<Ink>,
    dashes: Vec<f64>,
    offset: f64,
    stroke_first: bool,
    even_odd: bool,
}

fn dashed(path: &[f32], dashes: &[f64], offset: f64, lost: &mut Lost) -> Option<Vec<f32>> {
    let period: f64 = dashes.iter().sum();
    if !(period > 0.0 && period.is_finite()) || dashes.iter().any(|d| *d < 0.0) {
        return None;
    }
    let path: BezPath = subpaths(path).into_iter().flat_map(BezPath::into_elements).collect();
    if path.perimeter(1.0) / period * dashes.len() as f64 > MAX_REPEATS {
        lost.insert("very fine dashes".into());
        return None;
    }
    Some(path_of(&kurbo::dash(path.elements().iter().copied(), offset, dashes).collect()))
}

fn painted(shape: Shape, paints: Paints, lost: &mut Lost) -> Vec<Item> {
    let Paints { fill, stroke, dashes, offset, stroke_first, even_odd } = paints;
    let area = if fill.is_some() { resolved(&bez(&shape.path), even_odd) } else { None };
    let dash = stroke.as_ref().and_then(|_| dashed(&shape.path, &dashes, offset, lost));
    let (fill, stroke) = match (fill, stroke) {
        (Some(Ink::Fill(f)), Some(Ink::Fill(s)))
            if dash.is_none() && area.is_none() && !stroke_first =>
        {
            return vec![Item::Shape(Shape { fills: vec![f], strokes: vec![s], ..shape })];
        }
        both => both,
    };
    let below = match fill {
        Some(Ink::Fill(f)) => {
            let path = area.map_or_else(|| shape.path.clone(), |a| path_of(&a));
            vec![Item::Shape(Shape { path, fills: vec![f], ..shape.clone() })]
        }
        Some(Ink::Tiles(items)) => {
            Clip::new(area.unwrap_or_else(|| bez(&shape.path))).cut_all(items)
        }
        None => vec![],
    };
    let path = dash.unwrap_or_else(|| shape.path.clone());
    let line = |f| Item::Shape(Shape { strokes: vec![f], path, ..shape });
    let above = match stroke {
        Some(Ink::Fill(f)) => vec![line(f)],
        Some(Ink::Tiles(items)) => {
            let mask = Some(vec![line(Fill::default())]);
            vec![Item::Group(Group { items, mask, ..Group::default() })]
        }
        None => vec![],
    };
    if stroke_first { [above, below].concat() } else { [below, above].concat() }
}

fn moved(item: &Item, [dx, dy]: [f32; 2]) -> Item {
    let all = |items: &[Item]| items.iter().map(|i| moved(i, [dx, dy])).collect();
    let paints = |fills: &[Fill]| {
        let mut fills = fills.to_vec();
        for f in &mut fills {
            f.transform = then([1.0, 0.0, 0.0, 1.0, dx, dy], f.transform);
        }
        fills
    };
    match item {
        Item::Shape(s) => Item::Shape(Shape {
            path: geom::map(&s.path, |[x, y]| [x + dx, y + dy]),
            fills: paints(&s.fills),
            strokes: paints(&s.strokes),
            ..s.clone()
        }),
        Item::Group(g) => Item::Group(Group {
            items: all(&g.items),
            mask: g.mask.as_deref().map(all),
            ..g.clone()
        }),
    }
}

struct Tile {
    items: Vec<Item>,
    cell: Rect,
    step: [f64; 2],
    t: Affine,
}

impl Tile {
    fn repeat(self, area: Rect, lost: &mut Lost) -> Vec<Item> {
        let r = self.t.inverse().transform_rect_bbox(area);
        let [sx, sy] = self.step.map(f64::abs);
        let span = |lo: f64, hi: f64, a: f64, b: f64, s: f64| {
            ((lo - b) / s).floor() + 1.0..=((hi - a) / s).ceil() - 1.0
        };
        let (xs, ys) = (
            span(r.x0, r.x1, self.cell.x0, self.cell.x1, sx),
            span(r.y0, r.y1, self.cell.y0, self.cell.y1, sy),
        );
        let count = |r: &std::ops::RangeInclusive<f64>| (r.end() - r.start() + 1.0).max(0.0);
        let n = count(&xs) * count(&ys);
        let flat = |i: &Item| {
            matches!(i, Item::Shape(s) if s.image.is_empty()
                && s.fills.iter().chain(&s.strokes).all(|f| f.kind == FillKind::Solid))
        };
        let limit = if self.items.iter().all(flat) { MAX_REPEATS } else { MAX_COPIES };
        let total = n * self.items.len() as f64;
        if total.is_nan() || total > limit {
            lost.insert("very fine patterns".into());
            return vec![];
        }
        let [a, b, c, d, ..] = self.t.as_coeffs();
        let steps: Vec<[f32; 2]> = (0..count(&ys) as u32)
            .flat_map(|j| (0..count(&xs) as u32).map(move |i| [i, j]))
            .map(|[i, j]| {
                let (x, y) = ((xs.start() + f64::from(i)) * sx, (ys.start() + f64::from(j)) * sy);
                [(a * x + c * y) as f32, (b * x + d * y) as f32]
            })
            .collect();
        self.items
            .iter()
            .flat_map(|item| match item {
                Item::Shape(s) if flat(item) => {
                    let path = steps
                        .iter()
                        .flat_map(|&[dx, dy]| geom::map(&s.path, |[x, y]| [x + dx, y + dy]))
                        .collect();
                    vec![Item::Shape(Shape { path, ..s.clone() })]
                }
                _ => steps.iter().map(|&by| moved(item, by)).collect(),
            })
            .collect()
    }
}

fn colors(s: &Shape) -> impl Iterator<Item = [u8; 4]> {
    let of = |c: &Color| match c {
        Color::Rgb(c) => c.to_be_bytes(),
        _ => [0, 0, 0, 255],
    };
    s.fills.iter().chain(&s.strokes).flat_map(move |f| match f.kind {
        FillKind::Solid => vec![of(&f.color)],
        FillKind::Image => vec![],
        _ => f.stops.iter().map(|s| of(&s.color)).collect(),
    })
}

fn white(item: &Item) -> bool {
    match item {
        Item::Shape(s) => s.image.is_empty() && colors(s).all(|c| c.starts_with(&[255; 3])),
        Item::Group(g) => g.items.iter().all(white),
    }
}

fn light([r, g, b, a]: [u8; 4]) -> u8 {
    let l = 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b);
    byte(l * f32::from(a) / (255.0 * 255.0))
}

fn outlined(s: Shape) -> Vec<Shape> {
    if s.strokes.is_empty() {
        return vec![s];
    }
    let style = kurbo::Stroke::new(s.weight.into())
        .with_join(match s.join {
            Join::Round => kurbo::Join::Round,
            Join::Bevel => kurbo::Join::Bevel,
            Join::Miter => kurbo::Join::Miter,
        })
        .with_caps(match s.cap {
            Cap::Round => kurbo::Cap::Round,
            Cap::Square => kurbo::Cap::Square,
            Cap::None => kurbo::Cap::Butt,
        });
    let path: BezPath = subpaths(&s.path).into_iter().flat_map(BezPath::into_elements).collect();
    let line = kurbo::stroke(path, &style, &kurbo::StrokeOpts::default(), 0.01);
    let above =
        Shape { path: path_of(&line), fills: s.strokes, image: vec![], strokes: vec![], ..s };
    let below = Shape { path: s.path, fills: s.fills, image: s.image, ..above.clone() };
    [below, above].into_iter().filter(|s| !s.fills.is_empty()).collect()
}

fn without(item: Item, path: &BezPath) -> Option<Vec<Item>> {
    if apart(reach(&item), path.bounding_box()) {
        return Some(vec![item]);
    }
    let Item::Shape(mut s) = item else { return None };
    let cut = binary_op(&bez(&s.path), path, FillRule::NonZero, BinaryOp::Difference).ok()?;
    s.path = path_of(&joined(&cut));
    Some(if s.path.is_empty() { vec![] } else { vec![Item::Shape(s)] })
}

fn luminance(items: Vec<Item>) -> Option<Vec<Item>> {
    if items.iter().all(white) {
        return Some(items);
    }
    let parts = items.into_iter().flat_map(|i| match i {
        Item::Shape(s) => outlined(s).into_iter().map(Item::Shape).collect(),
        Item::Group(_) => vec![i],
    });
    let mut out: Vec<Item> = vec![];
    for item in parts {
        let area = reach(&item);
        let over = white(&item) || out.iter().all(|i| apart(reach(i), area));
        match item {
            Item::Group(g) if over => {
                out.push(Item::Group(Group { items: luminance(g.items)?, ..g }));
            }
            Item::Group(_) => return None,
            Item::Shape(mut s) => {
                let mut opaque = s.opacity == 1.0 && colors(&s).all(|[.., a]| a == 255);
                if !s.image.is_empty() {
                    let (mut pixels, w, h) = crate::image::pixels(&s.image)?;
                    for p in pixels.as_chunks_mut::<4>().0 {
                        opaque &= p.ends_with(&[255]);
                        *p = [0, 0, 0, light(*p)];
                    }
                    s.image = crate::image::encode(&pixels, (w, h))?;
                }
                if opaque {
                    let path = bez(&s.path);
                    let rest: Option<Vec<_>> = out.into_iter().map(|i| without(i, &path)).collect();
                    out = rest?.into_iter().flatten().collect();
                } else if !over {
                    return None;
                }
                let dark = |c: &mut Color| {
                    if let Color::Rgb(v) = c {
                        *c = rgba([0, 0, 0, light(v.to_be_bytes())]);
                    }
                };
                for f in &mut s.fills {
                    dark(&mut f.color);
                    f.stops.iter_mut().for_each(|s| dark(&mut s.color));
                }
                if !s.image.is_empty() || colors(&s).any(|[.., a]| a > 0) {
                    out.push(Item::Shape(s));
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
#[expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;
    use crate::doc::{Command, Doc, Kind, Node};
    use std::fmt::Write;

    fn import(bytes: &[u8], name: &str) -> Res<Vec<u8>> {
        crate::sheets::build_file(name, super::import(bytes, name)?.split_off(1))
    }

    fn layers(bytes: &[u8]) -> Vec<(f64, f64, Vec<std::rc::Rc<Node>>)> {
        let d = Doc::load(bytes).unwrap();
        d.build_snapshot()
            .pages
            .iter()
            .map(|p| {
                let Kind::Frame { children, .. } = &p.children[0].kind else {
                    panic!("not a frame")
                };
                (p.width, p.height, children.clone())
            })
            .collect()
    }

    #[test]
    fn an_svg_imports_as_a_frame_of_paths_with_their_gradients_strokes_and_images() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
            <defs><linearGradient id="g"><stop offset="0" stop-color="#f00"/><stop offset="1" stop-color="#00f"/></linearGradient></defs>
            <rect x="10" y="10" width="80" height="80" fill="url(#g)"/>
            <g transform="translate(100 0)"><circle cx="50" cy="50" r="40" fill="#0f0" stroke="#000" stroke-width="2"/></g>
            <defs><radialGradient id="r"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#000"/></radialGradient></defs>
            <path d="M10 95 L90 95 L90 99 Z" fill="url(#r)" stroke="#000" stroke-linejoin="round" stroke-linecap="round"/>
            <image x="150" y="10" width="20" height="20" href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="/>
        </svg>"##;
        let bytes = import(svg, "logo.svg").unwrap();
        let pages = layers(&bytes);
        assert_eq!(pages.len(), 1);
        assert_eq!((pages[0].0, pages[0].1), (200.0, 100.0));
        assert_eq!(pages[0].2.len(), 4);
        let d = Doc::load(&bytes).unwrap();
        let s = d.build_snapshot();
        let Kind::Frame { children, .. } = &s.pages[0].children[0].kind else { panic!() };
        assert_eq!(s.pages[0].children[0].name, "logo");
        let [rect, circle, path, image] = [0, 1, 2, 3].map(|i| &children[i]);
        assert_eq!([rect.x, rect.y, rect.w, rect.h], [10.0, 10.0, 80.0, 80.0]);
        assert_eq!(rect.style.fills[0].kind, FillKind::Linear);
        assert_eq!(rect.style.fills[0].transform, [1.0, 0.0, -0.0, 1.0, 0.0, 0.0]);
        assert!(
            (circle.x - 110.0).abs() < 0.01 && (circle.w - 80.0).abs() < 0.01,
            "{} {} {}",
            circle.x,
            circle.w,
            circle.h
        );
        assert_eq!(circle.style.fills[0].color, Color::Rgb(0x00ff00ff));
        assert_eq!(circle.style.stroke_weight, 2.0);
        assert_eq!(path.style.fills[0].kind, FillKind::Radial);
        assert_eq!((path.style.join, path.style.cap), (Join::Round, Cap::Round));
        assert_eq!([image.x, image.y, image.w, image.h], [150.0, 10.0, 20.0, 20.0]);
        assert_eq!(image.style.fills[0].kind, FillKind::Image);
    }

    #[test]
    fn svg_sizes_in_absolute_units_import_as_points() {
        for (w, h, pt) in [
            ("210mm", "297mm", (595.28, 841.89)),
            ("2.54cm", "5.08cm", (72.0, 144.0)),
            ("1in", "0.5in", (72.0, 36.0)),
        ] {
            let svg =
                format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"/>"#);
            let pages = layers(&import(svg.as_bytes(), "a.svg").unwrap());
            let (pw, ph) = (pages[0].0, pages[0].1);
            assert!((pw - pt.0).abs() < 0.01 && (ph - pt.1).abs() < 0.01, "{w} {h}: {pw} {ph}");
        }
    }

    #[test]
    fn a_pdf_imports_with_a_page_of_vectors_for_each_of_its_pages() {
        let mut d = Doc::sample();
        d.apply(Command::AddPage { after: None }).unwrap();
        let pdf = d.pdf("Satz", "2026-09-28T12:00:00Z", &[0, 1]).unwrap();
        let pages = layers(&import(&pdf, "sample.pdf").unwrap());
        let page = &d.build_snapshot().pages[0];
        assert_eq!(pages.len(), 2);
        assert!(
            pages[0].0 > page.width && pages[0].1 > page.height,
            "the crop box with bleed and marks"
        );
        let all = || pages[0].2.iter();
        assert!(all().any(|n| n.style.blend == Blend::Multiply));
        assert!(all().any(|n| n.style.fills.iter().any(|f| f.kind == FillKind::Radial)));
        assert!(all().any(|n| n.style.fills.iter().any(|f| f.kind == FillKind::Linear)));
        assert!(all().any(|n| n.style.fills.iter().any(|f| f.kind == FillKind::Image)));
        assert!(pages[1].2.len() < pages[0].2.len());
    }

    #[test]
    fn a_file_that_is_neither_svg_nor_pdf_does_not_import() {
        assert_eq!(
            import(b"<svg", "a.svg").err(),
            Some(Error::NotAnSvg {
                message: "SVG data parsing failed cause the document does not have a root node"
                    .into()
            })
        );
        assert_eq!(
            import(b"%PDF-", "a.pdf").err(),
            Some(Error::NotAPdf { message: "Invalid".into() })
        );
        assert_eq!(import(b"", "a.txt").err(), Some(Error::NotImportable));
    }

    type Dots<'a> = &'a [([u32; 2], u32)];

    fn looks(name: &str, bytes: &[u8], case: &str, dots: Dots, notes: &[&str]) {
        let lost: Vec<String> =
            serde_json::from_slice(&super::import(bytes, name).unwrap()[0]).unwrap();
        assert_eq!(lost, notes, "{case}");
        let d = Doc::load(&import(bytes, name).unwrap()).unwrap();
        let png = d.png(&d.build_snapshot().pages[0].id, 72.0).unwrap();
        let (pixels, w, _) = crate::image::pixels(&png).unwrap();
        for &([x, y], want) in dots {
            let at = (y * w + x) as usize * 4;
            let got = [pixels[at], pixels[at + 1], pixels[at + 2]];
            let near = got.iter().zip(&want.to_be_bytes()[1..]).all(|(a, b)| a.abs_diff(*b) < 6);
            assert!(near, "{case} at {x} {y}: {got:02x?}, not {want:06x}");
        }
    }

    const WHITE: u32 = 0xffffff;
    const RED: u32 = 0xff0000;
    const PINK: u32 = 0xff8080;
    const BLUE: u32 = 0x0000ff;

    #[test]
    fn an_svg_looks_as_drawn() {
        let cases: &[(&str, &str, Dots, &[&str])] = &[
            (
                "even-odd fill",
                r##"<path fill="#f00" fill-rule="evenodd" d="M0 0H90V90H0ZM30 30H60V60H30Z"/>"##,
                &[([10, 10], RED), ([45, 45], WHITE)],
                &[],
            ),
            (
                "text",
                r##"<text x="0" y="80" font-size="100" font-weight="bold" fill="#f00">I</text>"##,
                &[([21, 50], RED), ([80, 50], WHITE)],
                &[],
            ),
            (
                "text in a font Satz does not have",
                r##"<text x="0" y="80" font-size="100" font-family="Nope" font-weight="bold" fill="#f00">I</text>"##,
                &[([21, 50], RED)],
                &["the font Nope"],
            ),
            (
                "clip path",
                r##"<clipPath id="c"><circle cx="50" cy="50" r="30"/></clipPath><g clip-path="url(#c)"><path fill="#f00" d="M0 0H50V100H0Z"/><path stroke="#00f" stroke-width="20" d="M70 0V100"/></g>"##,
                &[([10, 10], WHITE), ([40, 50], RED), ([70, 50], BLUE), ([70, 5], WHITE)],
                &[],
            ),
            (
                "even-odd clip path",
                r##"<clipPath id="c"><path clip-rule="evenodd" d="M0 0H90V90H0ZM30 30H60V60H30Z"/></clipPath><path clip-path="url(#c)" fill="#f00" d="M0 0H100V100H0Z"/>"##,
                &[([10, 10], RED), ([45, 45], WHITE), ([95, 50], WHITE)],
                &[],
            ),
            (
                "luminance mask",
                r##"<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="100"><path fill="#fff" d="M0 0H100V100H0Z"/><path d="M40 0H60V100H40Z"/></mask><path mask="url(#m)" fill="#f00" d="M0 0H100V100H0Z"/>"##,
                &[([20, 50], RED), ([50, 50], WHITE), ([80, 50], RED)],
                &[],
            ),
            (
                "alpha mask",
                r##"<mask id="m" mask-type="alpha" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="100"><path fill-opacity="0.5" d="M0 0H50V100H0Z"/></mask><path mask="url(#m)" fill="#f00" d="M0 0H100V100H0Z"/>"##,
                &[([20, 50], PINK), ([80, 50], WHITE)],
                &[],
            ),
            (
                "blur",
                r##"<filter id="f" x="-1" y="-1" width="3" height="3"><feGaussianBlur stdDeviation="4"/></filter><path filter="url(#f)" fill="#f00" d="M10 10H50V90H10Z"/>"##,
                &[([30, 50], RED), ([49, 50], 0xff7373), ([70, 50], WHITE)],
                &[],
            ),
            (
                "filter Satz does not have",
                r##"<filter id="f"><feTurbulence/></filter><path filter="url(#f)" fill="#f00" d="M0 0H50V100H0Z"/>"##,
                &[([20, 50], RED)],
                &["filters"],
            ),
            (
                "blend mode of a group",
                r##"<path fill="#00f" d="M0 0H100V50H0Z"/><g style="mix-blend-mode:multiply"><path fill="#f00" d="M0 0H50V100H0Z"/><path fill="#fff" d="M50 0H100V100H50Z"/></g>"##,
                &[([20, 20], 0), ([80, 20], BLUE), ([20, 80], RED)],
                &[],
            ),
            (
                "pattern",
                r##"<pattern id="p" patternUnits="userSpaceOnUse" x="10" width="20" height="20"><path fill="#f00" d="M0 0H10V20H0Z"/></pattern><path fill="url(#p)" d="M0 0H100V50H0Z"/>"##,
                &[
                    ([5, 20], WHITE),
                    ([15, 20], RED),
                    ([25, 20], WHITE),
                    ([95, 20], RED),
                    ([15, 70], WHITE),
                ],
                &[],
            ),
            (
                "dashes",
                r##"<path stroke="#f00" stroke-width="10" stroke-dasharray="20 20" stroke-dashoffset="10" d="M0 50H100"/>"##,
                &[([5, 50], RED), ([20, 50], WHITE), ([40, 50], RED), ([60, 50], WHITE)],
                &[],
            ),
            (
                "opacity of a group",
                r##"<g opacity="0.5"><path fill="#f00" d="M0 0H60V100H0Z"/><path fill="#f00" d="M40 0H100V100H40Z"/></g>"##,
                &[([20, 50], PINK), ([50, 50], PINK)],
                &[],
            ),
            (
                "turned image in a translucent group",
                r#"<g opacity="0.5"><image transform="translate(50 0) rotate(45)" width="70" height="70" href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR42mP4z8AAAAMBAQD3A0FDAAAAAElFTkSuQmCC"/></g>"#,
                &[([50, 50], PINK), ([5, 5], WHITE), ([95, 95], WHITE)],
                &[],
            ),
        ];
        for (case, body, dots, notes) in cases {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">{body}</svg>"#
            );
            looks("a.svg", svg.as_bytes(), case, dots, notes);
        }
    }

    fn pdf(resources: &str, content: &str, objects: &[(&str, &str)]) -> Vec<u8> {
        let mut out = format!(
            "%PDF-1.7\n1 0 obj <</Type/Catalog/Pages 2 0 R>> endobj\n\
             2 0 obj <</Type/Pages/Kids[3 0 R]/Count 1>> endobj\n\
             3 0 obj <</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]/Contents 4 0 R/Resources<<{resources}>>>> endobj\n"
        );
        let streams = [("", content)].into_iter().chain(objects.iter().copied());
        for (i, (dict, stream)) in streams.enumerate() {
            let (n, len) = (i + 4, stream.len());
            write!(out, "{n} 0 obj <<{dict}/Length {len}>> stream\n{stream}\nendstream endobj\n")
                .unwrap();
        }
        out += "trailer <</Root 1 0 R>>\n%%EOF";
        out.into_bytes()
    }

    #[test]
    fn a_pdf_looks_as_drawn() {
        type Case<'a> =
            (&'a str, &'a str, &'a str, &'a [(&'a str, &'a str)], Dots<'a>, &'a [&'a str]);
        const FORM: &str =
            "/Type/XObject/Subtype/Form/BBox[0 0 100 100]/Group<</S/Transparency/CS/DeviceGray>>";
        const IMAGE: &str = "/Type/XObject/Subtype/Image/BitsPerComponent 8/Filter/ASCIIHexDecode";
        let gray = format!("{IMAGE}/Width 4/Height 1/ColorSpace/DeviceGray");
        let rgb = format!("{IMAGE}/Width 1/Height 1/ColorSpace/DeviceRGB/SMask 6 0 R");
        let bits = "/Type/XObject/Subtype/Image/ImageMask true/BitsPerComponent 1/Width 2/Height 1/Filter/ASCIIHexDecode";
        let cases: &[Case] = &[
            (
                "stencil mask",
                "/XObject<</X 5 0 R>>",
                "1 0 0 rg 100 0 0 100 0 0 cm /X Do",
                &[(bits, "40>")],
                &[([20, 50], RED), ([80, 50], WHITE)],
                &[],
            ),
            (
                "text in a font that is not embedded",
                "/Font<</F<</Type/Font/Subtype/Type1/BaseFont/Helvetica-Bold>>>>",
                "BT 1 0 0 rg /F 100 Tf 0 20 Td (I) Tj ET",
                &[],
                &[([14, 50], RED), ([80, 50], WHITE)],
                &["the font Helvetica-Bold"],
            ),
            (
                "mesh gradient",
                "/Shading<</S 5 0 R>>",
                "/S sh",
                &[(
                    "/ShadingType 4/ColorSpace/DeviceRGB/BitsPerCoordinate 8/BitsPerComponent 8/BitsPerFlag 8/Decode[0 100 0 100 0 1 0 1 0 1]/Filter/ASCIIHexDecode",
                    "000000ff000000ff00ff00000000ffff0000>",
                )],
                &[],
                &["mesh gradients"],
            ),
            (
                "even-odd fill",
                "",
                "1 0 0 rg 0 0 90 90 re 30 30 30 30 re f*",
                &[],
                &[([10, 90], RED), ([45, 55], WHITE)],
                &[],
            ),
            (
                "even-odd clip of a stroke",
                "",
                "0 0 90 90 re 30 30 30 30 re W* n 1 0 0 RG 20 w 45 0 m 45 100 l S",
                &[],
                &[([45, 95], RED), ([45, 55], WHITE), ([45, 5], WHITE)],
                &[],
            ),
            (
                "dashes",
                "",
                "1 0 0 RG 10 w [20 20] 10 d 0 50 m 100 50 l S",
                &[],
                &[([5, 50], RED), ([20, 50], WHITE), ([40, 50], RED), ([60, 50], WHITE)],
                &[],
            ),
            (
                "tiling pattern",
                "/Pattern<</P 5 0 R>>",
                "/Pattern cs /P scn 0 50 100 50 re f",
                &[(
                    "/Type/Pattern/PatternType 1/PaintType 1/TilingType 1/BBox[0 0 20 20]/XStep 20/YStep 20/Matrix[1 0 0 1 10 0]/Resources<<>>",
                    "1 0 0 rg 0 0 10 20 re f",
                )],
                &[
                    ([5, 20], WHITE),
                    ([15, 20], RED),
                    ([25, 20], WHITE),
                    ([95, 20], RED),
                    ([15, 70], WHITE),
                ],
                &[],
            ),
            (
                "soft mask of the graphics state",
                "/ExtGState<</G<</SMask<</S/Luminosity/G 5 0 R>>>>>>",
                "/G gs 1 0 0 rg 0 0 100 100 re f",
                &[(FORM, "1 g 0 0 50 100 re f 0.5 g 50 0 25 100 re f")],
                &[([20, 50], RED), ([60, 50], PINK), ([90, 50], WHITE)],
                &[],
            ),
            (
                "group opacity",
                "/ExtGState<</G<</ca 0.5>>>>/XObject<</X 5 0 R>>",
                "/G gs /X Do",
                &[(FORM, "1 0 0 rg 0 0 60 100 re f 40 0 60 100 re f")],
                &[([20, 50], PINK), ([50, 50], PINK)],
                &[],
            ),
            (
                "image with a finer soft mask",
                "/XObject<</X 5 0 R>>",
                "100 0 0 100 0 0 cm /X Do",
                &[(&rgb, "ff0000>"), (&gray, "ff00ff00>")],
                &[([10, 50], RED), ([37, 50], WHITE), ([62, 50], RED), ([90, 50], WHITE)],
                &[],
            ),
        ];
        for (case, resources, content, objects, dots, notes) in cases {
            looks("a.pdf", &pdf(resources, content, objects), case, dots, notes);
        }
    }
}
