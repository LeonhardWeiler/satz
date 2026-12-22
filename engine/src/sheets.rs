use crate::color::ColorMode;
use crate::display_list::{CLOSE, LINE, MOVE};
use crate::doc::{Command, Doc, NewKind, Props};
use crate::error::{Error, Res};
use crate::geom::{bounds, fit, segments, valid};
use crate::style::{Align, Blend, Cap, Effect, Fill, FillKind, Join};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub path: Vec<f32>,
    pub fills: Vec<Fill>,
    pub strokes: Vec<Fill>,
    pub weight: f32,
    pub join: Join,
    pub cap: Cap,
    pub opacity: f32,
    pub blend: Blend,
    #[serde(skip)]
    pub image: Vec<u8>,
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            path: vec![],
            fills: vec![],
            strokes: vec![],
            weight: 1.0,
            join: Join::Miter,
            cap: Cap::None,
            opacity: 1.0,
            blend: Blend::Normal,
            image: vec![],
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub items: Vec<Item>,
    pub mask: Option<Vec<Item>>,
    pub opacity: f32,
    pub blend: Blend,
    pub effects: Vec<Effect>,
}

impl Default for Group {
    fn default() -> Self {
        Group { items: vec![], mask: None, opacity: 1.0, blend: Blend::Normal, effects: vec![] }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum Item {
    Shape(Shape),
    Group(Group),
}

#[derive(Serialize, Deserialize)]
pub struct Sheet {
    pub name: Option<String>,
    pub width: f64,
    pub height: f64,
    pub items: Vec<Item>,
}

fn build(name: &str, sheets: Vec<Sheet>) -> Res<Vec<u8>> {
    let Some(first) = sheets.first() else {
        return Err(Error::NoPages);
    };
    let mut d = Doc::blank(first.width, first.height, sheets.len(), false, ColorMode::Rgb);
    let pages: Vec<String> = d.build_snapshot().pages.iter().map(|p| p.id.clone()).collect();
    d.batch(|d| {
        for (i, (sheet, page)) in sheets.into_iter().zip(pages).enumerate() {
            d.apply(Command::SetPage {
                id: page.clone(),
                width: Some(sheet.width),
                height: Some(sheet.height),
                bleed: Some(0.0),
                scale: false,
            })?;
            let title = if i == 0 { name.to_string() } else { format!("{name} {}", i + 1) };
            let frame = create(
                d,
                &page,
                NewKind::Frame,
                [0.0, 0.0, sheet.width as f32, sheet.height as f32],
            )?;
            set(
                d,
                &frame,
                Props {
                    name: Some(sheet.name.unwrap_or(title)),
                    fills: Some(vec![]),
                    clip: Some(true),
                    ..Props::default()
                },
            )?;
            let items = kept(d, sheet.items);
            add_all(d, &frame, items)?;
        }
        Ok(())
    })?;
    Ok(d.save())
}

fn create(d: &mut Doc, parent: &str, kind: NewKind, [x, y, w, h]: [f32; 4]) -> Res<String> {
    Ok(d.apply(Command::Create {
        parent: parent.into(),
        kind,
        x: x.into(),
        y: y.into(),
        w: w.into(),
        h: h.into(),
    })?
    .remove(0))
}

fn set(d: &mut Doc, id: &str, props: Props) -> Res<()> {
    d.apply(Command::Set { id: id.into(), props }).map(|_| ())
}

fn kept(d: &mut Doc, items: Vec<Item>) -> Vec<Item> {
    let mut keep = |item| match item {
        Item::Shape(mut s) => {
            if s.fills.iter().any(|f| f.kind == FillKind::Image) {
                let hash = d.add_image(&s.image, None).ok()?.hash;
                s.fills.first_mut()?.image = Some(hash);
            }
            let drawn = valid(&s.path) && !(s.fills.is_empty() && s.strokes.is_empty());
            (drawn && !s.path.is_empty()).then_some(Item::Shape(s))
        }
        Item::Group(mut g) => {
            g.items = kept(d, g.items);
            g.mask = g.mask.map(|m| kept(d, m));
            let empty = g.items.is_empty() || g.mask.as_ref().is_some_and(Vec::is_empty);
            (!empty).then_some(Item::Group(g))
        }
    };
    items.into_iter().filter_map(&mut keep).collect()
}

fn add_all(d: &mut Doc, parent: &str, items: Vec<Item>) -> Res<Vec<String>> {
    items
        .into_iter()
        .map(|item| match item {
            Item::Shape(s) => shape(d, parent, s),
            Item::Group(g) => group(d, parent, g),
        })
        .collect()
}

fn group(d: &mut Doc, parent: &str, g: Group) -> Res<String> {
    let mut ids = add_all(d, parent, g.items)?;
    if let Some(mask) = g.mask {
        let mut above = add_all(d, parent, mask)?;
        if above.len() > 1 {
            above = d.apply(Command::Group { ids: above, frame: false })?;
        }
        for id in above {
            let props = Props { name: Some("Mask".into()), mask: Some(true), ..Props::default() };
            set(d, &id, props)?;
            ids.push(id);
        }
    }
    let id = d.apply(Command::Group { ids, frame: false })?.remove(0);
    let props =
        Props { effects: (!g.effects.is_empty()).then_some(g.effects), ..look(g.opacity, g.blend) };
    set(d, &id, props)?;
    Ok(id)
}

fn look(opacity: f32, blend: Blend) -> Props {
    Props {
        opacity: (opacity < 1.0).then_some(opacity),
        blend: (blend != Blend::Normal).then_some(blend),
        ..Props::default()
    }
}

fn shape(d: &mut Doc, parent: &str, s: Shape) -> Res<String> {
    let frame = bounds(&s.path);
    let local = |f: Vec<Fill>| f.into_iter().map(|f| unit(f, frame)).collect();
    let image = !s.image.is_empty();
    let rect = image && is_rect(&s.path, frame);
    let id = create(d, parent, if rect { NewKind::Rect } else { NewKind::Path }, frame)?;
    set(
        d,
        &id,
        Props {
            name: image.then(|| "Image".into()),
            path: (!rect).then(|| fit(&s.path, [0.0, 0.0, 1.0, 1.0])),
            fills: Some(local(s.fills)),
            strokes: Some(local(s.strokes)),
            stroke_weight: Some(s.weight),
            stroke_align: Some(Align::Center),
            join: Some(s.join),
            cap: Some(s.cap),
            ..look(s.opacity, s.blend)
        },
    )?;
    Ok(id)
}

fn is_rect(path: &[f32], [x, y, w, h]: [f32; 4]) -> bool {
    let near = |v: f32, lo: f32, size: f32| (v - lo).abs() < 0.01 || (v - lo - size).abs() < 0.01;
    let mut corners = segments(path).filter(|(verb, _)| *verb != CLOSE);
    let (mut n, mut last) = (0, None::<[f32; 2]>);
    corners.all(|(verb, p)| {
        let &[px, py] = p else { return false };
        let side = last.is_none_or(|[a, b]| (a - px).abs() < 0.01 || (b - py).abs() < 0.01);
        n += 1;
        last = Some([px, py]);
        verb == if n == 1 { MOVE } else { LINE } && side && near(px, x, w) && near(py, y, h)
    }) && (4..=5).contains(&n)
}

fn unit(mut f: Fill, [x, y, w, h]: [f32; 4]) -> Fill {
    if f.kind == FillKind::Solid {
        return f;
    }
    if w <= 0.0 || h <= 0.0 {
        let color = f.stops.first().map_or(f.color, |s| s.color.clone());
        return Fill::solid(color);
    }
    let [a, b, c, dd, e, ff] = f.transform;
    f.transform = [a / w, b / h, c / w, dd / h, (e - x) / w, (ff - y) / h];
    f
}

fn images<'a>(items: &'a mut [Item], out: &mut Vec<&'a mut Vec<u8>>) {
    for item in items {
        match item {
            Item::Shape(s) if s.fills.iter().any(|f| f.kind == FillKind::Image) => {
                out.push(&mut s.image);
            }
            Item::Shape(_) => {}
            Item::Group(g) => {
                images(&mut g.items, out);
                images(g.mask.as_deref_mut().unwrap_or_default(), out);
            }
        }
    }
}

fn all_images(sheets: &mut [Sheet]) -> Vec<&mut Vec<u8>> {
    let mut out = vec![];
    for sheet in sheets {
        images(&mut sheet.items, &mut out);
    }
    out
}

#[cfg(feature = "io")]
pub fn pack(mut sheets: Vec<Sheet>) -> Vec<Vec<u8>> {
    let images: Vec<_> = all_images(&mut sheets).into_iter().map(std::mem::take).collect();
    [serde_json::to_vec(&sheets).unwrap()].into_iter().chain(images).collect()
}

pub fn build_file(name: &str, parts: Vec<Vec<u8>>) -> Res<Vec<u8>> {
    let mut parts = parts.into_iter();
    let damaged = || Error::Internal { message: "a damaged import".into() };
    let mut sheets: Vec<Sheet> =
        serde_json::from_slice(&parts.next().ok_or_else(damaged)?).map_err(|_| damaged())?;
    for image in all_images(&mut sheets) {
        *image = parts.next().ok_or_else(damaged)?;
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    build(name.strip_suffix(&format!(".{ext}")).unwrap_or(name), sheets)
}
