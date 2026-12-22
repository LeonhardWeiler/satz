use super::{
    BLENDS, Clip, Group, Ink, Item, Lost, Paints, Res, Shape, Tile, coeffs, gradient, image, light,
    luminance, painted, push, resolved, rgba, scale, then,
};
use crate::error::Error;
use crate::sheets::Sheet;
use crate::style::{Blend, Cap, Fill, FillKind, FillStop, Join};
use hayro_interpret::font::{FontData, FontQuery, Glyph, GlyphRun};
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::pattern::{Pattern, ShadingPattern};
use hayro_interpret::shading::ShadingType;
use hayro_interpret::{
    BlendMode, CacheKey, ClipPath, Context, Device, DrawMode, DrawProps, FillRule, Image,
    ImageData, ImageDrawProps, InterpreterCache, InterpreterSettings, InterpreterWarning, MaskType,
    Paint, SoftMask, StrokeProps, interpret_page,
};
use kurbo::{Affine, BezPath, Rect, Shape as _};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub fn sheets(bytes: &[u8], lost: &mut Lost) -> Res<Vec<Sheet>> {
    let pdf = Pdf::new(bytes.to_vec()).map_err(|e| Error::NotAPdf { message: format!("{e:?}") })?;
    let cache = InterpreterCache::new();
    let notes = Arc::new(Mutex::new(Lost::new()));
    let mut sheets = Vec::new();
    for page in pdf.pages().iter() {
        let (w, h) = page.render_dimensions();
        let area = Rect::new(0.0, 0.0, w.into(), h.into());
        let t = Affine::new(page.initial_transform(true).as_coeffs());
        let mut ctx = Context::new(t, area, &cache, page.xref(), settings(&notes));
        let mut sink = Sink::new(area, lost);
        interpret_page(page, &mut ctx, &mut sink);
        let items = sink.items();
        sheets.push(Sheet { name: None, width: w.into(), height: h.into(), items });
    }
    if let Ok(mut notes) = notes.lock() {
        lost.append(&mut notes);
    }
    Ok(sheets)
}

fn settings(notes: &Arc<Mutex<Lost>>) -> InterpreterSettings {
    let note = |notes: &Arc<Mutex<Lost>>| {
        let notes = notes.clone();
        move |s: String| {
            if let Ok(mut n) = notes.lock() {
                n.insert(s);
            }
        }
    };
    let (font, warn) = (note(notes), note(notes));
    InterpreterSettings {
        font_resolver: Arc::new(move |q| {
            let name = match q {
                FontQuery::Standard(s) => s.postscript_name().to_string(),
                FontQuery::Fallback(f) => {
                    let names = [&f.font_name, &f.post_script_name, &f.font_family];
                    names.into_iter().flatten().next().cloned().unwrap_or_default()
                }
            };
            let bold = u32::from(name.contains("Bold"));
            let italic = u32::from(name.contains("Italic") || name.contains("Oblique"));
            font(format!("the font {name}").trim_end().into());
            let data: FontData = Arc::new(crate::text::font_bytes(bold + 2 * italic).to_vec());
            Some((data, 0))
        }),
        warning_sink: Arc::new(move |w| {
            warn(
                match w {
                    InterpreterWarning::UnsupportedFont => "text in a damaged font",
                    InterpreterWarning::ImageDecodeFailure => "damaged images",
                    _ => "annotations",
                }
                .into(),
            );
        }),
        ..InterpreterSettings::default()
    }
}

struct Sink<'l> {
    page: Rect,
    layers: Vec<Group>,
    clips: Vec<Clip>,
    masks: HashMap<u128, Option<Vec<Item>>>,
    lost: &'l mut Lost,
}

fn shading(p: &ShadingPattern) -> Option<Fill> {
    let ShadingType::RadialAxial {
        coords: [x0, y0, a, b, c, d],
        domain: [t0, t1],
        function,
        axial,
        ..
    } = p.shading.shading_type.as_ref()
    else {
        return None;
    };
    let mut out = vec![0.0; function.num_outputs()];
    let stops = (0..=8)
        .map(|i| {
            let at = i as f32 / 8.0;
            function.eval(&[t0 + at * (t1 - t0)], &mut out)?;
            Some(FillStop {
                at: if *axial { at } else { (a + at * (d - a)) / d.max(f32::EPSILON) },
                color: rgba(p.shading.color_space.to_rgba(&out, p.opacity).to_rgba8()),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let m = coeffs(p.matrix);
    Some(if *axial {
        let (dx, dy) = (a - x0, b - y0);
        gradient(FillKind::Linear, then(m, [dx, dy, -dy, dx, *x0, *y0]), stops)
    } else {
        gradient(FillKind::Radial, then(m, [*d, 0.0, 0.0, *d, *b, *c]), stops)
    })
}

fn blend(mode: BlendMode) -> Blend {
    BLENDS.get(mode as usize).copied().unwrap_or(Blend::Normal)
}

fn sampled(data: &ImageData, alpha: Option<&hayro_interpret::LumaData>) -> (Vec<u8>, u32, u32) {
    let (w, h) = (data.width(), data.height());
    let (aw, ah) = alpha.map_or((w, h), |a| (a.width, a.height));
    let (ow, oh) = (w.max(aw), h.max(ah));
    let at = |x: u32, y: u32, w: u32, h: u32| {
        let of = |v: u32, from: u32, to: u32| u64::from(v) * u64::from(to) / u64::from(from);
        (of(y, oh, h) * u64::from(w) + of(x, ow, w)) as usize
    };
    let color = |i: usize| match data {
        ImageData::Rgb(d) => d.data.as_chunks::<3>().0.get(i).copied(),
        ImageData::Luma(d) => d.data.get(i).map(|&v| [v; 3]),
    };
    let mut out = Vec::with_capacity(4 * ow as usize * oh as usize);
    for y in 0..oh {
        for x in 0..ow {
            out.extend(color(at(x, y, w, h)).unwrap_or_default());
            let a = alpha.map_or(Some(&255), |a| a.data.get(at(x, y, aw, ah)));
            out.push(a.copied().unwrap_or(255));
        }
    }
    (out, ow, oh)
}

impl<'l> Sink<'l> {
    fn new(page: Rect, lost: &'l mut Lost) -> Self {
        Sink { page, layers: vec![Group::default()], clips: vec![], masks: HashMap::new(), lost }
    }

    fn items(self) -> Vec<Item> {
        self.layers.into_iter().next().unwrap_or_default().items
    }

    fn mask(&mut self, mask: Option<&SoftMask<'_>>) -> Option<Vec<Item>> {
        let mask = mask?;
        let key = mask.cache_key();
        if let Some(known) = self.masks.get(&key) {
            return known.clone();
        }
        let mut sub = Sink::new(self.page, self.lost);
        mask.interpret(&mut sub);
        let mut items = sub.items();
        if mask.mask_type() == MaskType::Luminosity {
            let back = mask.background_color().to_rgba().to_rgba8();
            if light(back) > 0 {
                let path = crate::doc::path_of(&self.page.to_path(0.1));
                let fills = vec![Fill::solid(rgba(back))];
                items.insert(0, Item::Shape(Shape { path, fills, ..Shape::default() }));
            }
        }
        let plain = mask.transfer_function().is_none_or(|f| {
            let all: Vec<u8> = (0..=255).collect();
            let mut out = all.clone();
            f.apply_to(&mut out);
            out.iter().zip(&all).all(|(a, b)| a.abs_diff(*b) <= 1)
        });
        let items = match mask.mask_type() {
            _ if !plain => None,
            MaskType::Alpha => Some(items),
            MaskType::Luminosity => luminance(items),
        };
        if items.is_none() {
            self.lost.insert("masks".into());
        }
        self.masks.insert(key, items.clone());
        items
    }

    fn put(&mut self, items: Vec<Item>, mode: BlendMode, mask: Option<&SoftMask<'_>>) {
        let mask = self.mask(mask);
        let mut out = vec![];
        Group { items, mask, blend: blend(mode), ..Group::default() }.finish(&mut out);
        for clip in &self.clips {
            out = clip.cut_all(out);
        }
        if let Some(top) = self.layers.last_mut() {
            for i in out {
                push(&mut top.items, i);
            }
        }
    }

    fn ink(&mut self, paint: &Paint<'_>, area: Rect, stroke: bool) -> Option<Ink> {
        let pattern = match paint {
            Paint::Color(c) => return Some(Ink::Fill(Fill::solid(rgba(c.to_rgba().to_rgba8())))),
            Paint::Pattern(p) => p.as_ref(),
        };
        match pattern {
            Pattern::Shading(s) => {
                let fill = shading(s);
                if fill.is_none() {
                    self.lost.insert("mesh gradients".into());
                }
                fill.map(Ink::Fill)
            }
            Pattern::Tiling(p) => {
                let mut sub = Sink::new(self.page, self.lost);
                p.interpret(&mut sub, p.matrix, stroke);
                let items = sub.items();
                let step = [p.x_step, p.y_step].map(f64::from);
                let tile = Tile { items, cell: p.bbox, step, t: p.matrix };
                let items = tile.repeat(area, self.lost);
                let mut out = vec![];
                Group { items, opacity: p.opacity, ..Group::default() }.finish(&mut out);
                Some(Ink::Tiles(out))
            }
        }
    }

    fn painted(
        &mut self,
        path: &BezPath,
        t: Affine,
        paint: &Paint<'_>,
        mode: &DrawMode,
    ) -> Vec<Item> {
        let (fill, stroke) = match mode {
            DrawMode::Fill(rule) => (Some(rule), None),
            DrawMode::Stroke(s) => (None, Some(s)),
            DrawMode::FillAndStroke(rule, s) => (Some(rule), Some(s)),
            DrawMode::Invisible => return vec![],
        };
        let size = scale(t);
        let area = path.bounding_box();
        let width = |s: &StrokeProps| s.line_width * size;
        let line = stroke.map_or(0.0, |s| f64::from(2.0 * width(s)));
        let paints = Paints {
            fill: fill.and_then(|_| self.ink(paint, area, false)),
            stroke: stroke.and_then(|_| self.ink(paint, area.inflate(line, line), true)),
            dashes: stroke
                .iter()
                .flat_map(|s| &s.dash_array)
                .map(|d| f64::from(d * size))
                .collect(),
            offset: stroke.map_or(0.0, |s| (s.dash_offset * size).into()),
            stroke_first: false,
            even_odd: fill == Some(&FillRule::EvenOdd),
        };
        let shape = Shape {
            path: crate::doc::path_of(path),
            weight: stroke.map_or(1.0, width),
            join: match stroke.map(|s| s.line_join) {
                Some(kurbo::Join::Round) => Join::Round,
                Some(kurbo::Join::Bevel) => Join::Bevel,
                _ => Join::Miter,
            },
            cap: match stroke.map(|s| s.line_cap) {
                Some(kurbo::Cap::Round) => Cap::Round,
                Some(kurbo::Cap::Square) => Cap::Square,
                _ => Cap::None,
            },
            ..Shape::default()
        };
        painted(shape, paints, self.lost)
    }

    fn draw(&mut self, path: &BezPath, props: &DrawProps<'_>, mode: &DrawMode) {
        let items = self.painted(path, props.transform, &props.paint, mode);
        self.put(items, props.blend_mode, props.soft_mask.as_ref());
    }
}

impl<'a> Device<'a> for Sink<'_> {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        self.draw(&(props.transform * path.clone()), &props, mode);
    }

    fn push_clip_path(&mut self, clip: &ClipPath) {
        let area = resolved(&clip.path, clip.fill == FillRule::EvenOdd);
        self.clips.push(Clip::new(area.unwrap_or_else(|| clip.path.clone())));
    }

    fn push_transparency_group(
        &mut self,
        opacity: f32,
        mask: Option<SoftMask<'a>>,
        mode: BlendMode,
    ) {
        let mask = self.mask(mask.as_ref());
        self.layers.push(Group { opacity, mask, blend: blend(mode), ..Group::default() });
    }

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        let mut out = BezPath::new();
        for g in run.glyphs() {
            match &**g {
                Glyph::Outline(o) => out.extend(
                    (props.transform * g.transform() * o.outline()).elements().iter().copied(),
                ),
                Glyph::Type3(t) => t.interpret(self, props.transform, g.transform(), &props.paint),
            }
        }
        if !out.is_empty() {
            self.draw(&out, &props, mode);
        }
    }

    fn draw_image(&mut self, picture: Image<'a, '_>, props: ImageDrawProps<'a>) {
        let size = [picture.width(), picture.height()].map(f64::from);
        let t = props.transform * Affine::scale_non_uniform(size[0], size[1]);
        let mut items = vec![];
        match picture {
            Image::Raster(r) => r.with_rgba(
                |data, alpha| {
                    let (pixels, w, h) = sampled(&data, alpha.as_ref());
                    let png = crate::image::encode(&pixels, (w, h));
                    items.extend(png.map(|png| Item::Shape(image(png, t))));
                },
                None,
            ),
            Image::Stencil(s) => s.with_stencil(
                |luma, paint| {
                    let color = match paint {
                        Paint::Color(c) => c.to_rgba().to_rgba8(),
                        Paint::Pattern(_) => [0, 0, 0, 255],
                    };
                    let [r, g, b, a] = color;
                    let alpha = |v: u8| (u16::from(v) * u16::from(a) / 255) as u8;
                    let pixels: Vec<u8> =
                        luma.data.iter().flat_map(|&v| [r, g, b, alpha(v)]).collect();
                    let Some(png) = crate::image::encode(&pixels, (luma.width, luma.height)) else {
                        return;
                    };
                    let stencil = vec![Item::Shape(image(png, t))];
                    if let Paint::Pattern(_) = paint {
                        let area = t * Rect::new(0.0, 0.0, 1.0, 1.0).to_path(0.1);
                        let fill = DrawMode::Fill(FillRule::NonZero);
                        let inside = self.painted(&area, t, paint, &fill);
                        let mask = Some(stencil);
                        Group { items: inside, mask, ..Group::default() }.finish(&mut items);
                    } else {
                        items = stencil;
                    }
                },
                None,
            ),
        }
        self.put(items, props.blend_mode, props.soft_mask.as_ref());
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn pop_transparency_group(&mut self) {
        if self.layers.len() > 1
            && let Some(group) = self.layers.pop()
            && let Some(top) = self.layers.last_mut()
        {
            group.finish(&mut top.items);
        }
    }
}
