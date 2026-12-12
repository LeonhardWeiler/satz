use crate::color::ColorMode;
use crate::doc::{Command, Doc, NewKind, Props};
use crate::error::{Error, Res};
use crate::geom::{bounds, fit, valid};
use crate::style::{Align, Blend, Cap, Fill, FillKind, Join};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Shape {
    pub path: Vec<f32>,
    pub fills: Vec<Fill>,
    pub strokes: Vec<Fill>,
    pub weight: f32,
    pub join: Join,
    pub cap: Cap,
    pub opacity: f32,
    pub blend: Blend,
}

#[derive(Serialize, Deserialize)]
pub enum Item {
    Shape(Shape),
    Image(#[serde(skip)] Vec<u8>, [f32; 4], [f32; 4]),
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
            for item in sheet.items {
                match item {
                    Item::Shape(s) => shape(d, &frame, s)?,
                    Item::Image(bytes, [x, y, w, h], crop) => {
                        let Ok(info) = d.add_image(&bytes, None) else {
                            continue;
                        };
                        let id = d
                            .apply(Command::PlaceImage {
                                parent: frame.clone(),
                                image: info.hash,
                                name: "Image".into(),
                                x: x.into(),
                                y: y.into(),
                                w: w.into(),
                                h: h.into(),
                            })?
                            .remove(0);
                        if crop != [x, y, w, h] {
                            let [x, y, w, h] = crop.map(f64::from);
                            d.apply(Command::SetFrame { id, x, y, w, h, crop: true })?;
                        }
                    }
                }
            }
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

fn shape(d: &mut Doc, parent: &str, s: Shape) -> Res<()> {
    if !valid(&s.path) || s.path.is_empty() || s.fills.is_empty() && s.strokes.is_empty() {
        return Ok(());
    }
    let frame = bounds(&s.path);
    let local = |f: Vec<Fill>| f.into_iter().map(|f| unit(f, frame)).collect();
    let id = create(d, parent, NewKind::Path, frame)?;
    set(
        d,
        &id,
        Props {
            path: Some(fit(&s.path, [0.0, 0.0, 1.0, 1.0])),
            fills: Some(local(s.fills)),
            strokes: Some(local(s.strokes)),
            stroke_weight: Some(s.weight),
            stroke_align: Some(Align::Center),
            join: Some(s.join),
            cap: Some(s.cap),
            opacity: (s.opacity < 1.0).then_some(s.opacity),
            blend: (s.blend != Blend::Normal).then_some(s.blend),
            ..Props::default()
        },
    )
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

#[cfg(feature = "io")]
pub fn pack(mut sheets: Vec<Sheet>) -> Vec<Vec<u8>> {
    let images = sheets.iter_mut().flat_map(|s| &mut s.items).filter_map(|i| match i {
        Item::Image(bytes, ..) => Some(std::mem::take(bytes)),
        Item::Shape(_) => None,
    });
    let images: Vec<_> = images.collect();
    [serde_json::to_vec(&sheets).unwrap()].into_iter().chain(images).collect()
}

pub fn build_file(name: &str, parts: Vec<Vec<u8>>) -> Res<Vec<u8>> {
    let mut parts = parts.into_iter();
    let damaged = || Error::Internal { message: "a damaged import".into() };
    let mut sheets: Vec<Sheet> =
        serde_json::from_slice(&parts.next().ok_or_else(damaged)?).map_err(|_| damaged())?;
    for item in sheets.iter_mut().flat_map(|s| &mut s.items) {
        if let Item::Image(bytes, ..) = item {
            *bytes = parts.next().ok_or_else(damaged)?;
        }
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    build(name.strip_suffix(&format!(".{ext}")).unwrap_or(name), sheets)
}
