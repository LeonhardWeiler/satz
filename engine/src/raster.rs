use crate::color::{byte, unit};
use crate::display_list::{CUBIC, LINE, MOVE, Op, Paint as ListPaint, close};
use crate::geom;
use crate::text::outline;
use std::rc::Rc;
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Mask,
    MaskType, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point, RadialGradient, Shader,
    SpreadMode, Stroke, Transform,
};

pub type Images<'a> = &'a dyn Fn(u32, [f32; 2]) -> Option<Rc<Pixmap>>;

const PT_PER_IN: f32 = crate::doc::PT_PER_IN as f32;
const MAX_PIXELS: f32 = (1 << 26) as f32;

pub fn fit(w: f32, h: f32, ppi: f32) -> f32 {
    ppi.min((MAX_PIXELS / (w * h)).sqrt() * PT_PER_IN)
}

pub fn rasterize(ops: &[Op], [x, y, w, h]: [f32; 4], ppi: f32, images: Images) -> Option<Pixmap> {
    let scale = fit(w, h, ppi) / PT_PER_IN;
    let mut px = Pixmap::new(
        (w * scale).ceil().max(1.0) as u32,
        (h * scale).ceil().max(1.0) as u32,
    )?;
    let t = Transform::from_scale(scale, scale).pre_translate(-x, -y);
    render(&mut px, ops, t, None, images);
    Some(px)
}

pub fn extent(ops: &[Op]) -> Option<[f32; 4]> {
    let mut b = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    let mut add = |[x, y, w, h]: [f32; 4], pad: f32| {
        b = [
            b[0].min(x - pad),
            b[1].min(y - pad),
            b[2].max(x + w + pad),
            b[3].max(y + h + pad),
        ];
    };
    let mut i = 0;
    while i < ops.len() {
        match &ops[i] {
            Op::FillPath { path, .. } => add(geom::bounds(path), 0.0),
            Op::StrokePath { path, width, .. } => add(geom::bounds(path), 2.0 * width),
            Op::GlyphRun {
                positions, size, ..
            } => {
                for p in positions.chunks(2) {
                    add([p[0], p[1], 0.0, 0.0], *size);
                }
            }
            Op::Image {
                transform: [a, b, c, d, e, f],
                ..
            } => {
                let corners = [
                    MOVE,
                    *e,
                    *f,
                    LINE,
                    e + a,
                    f + b,
                    LINE,
                    e + a + c,
                    f + b + d,
                    LINE,
                    e + c,
                    f + d,
                ];
                add(geom::bounds(&corners), 0.0);
            }
            Op::PushTransform {
                transform: [a, b, c, d, e, f],
            } => {
                let end = close(ops, i);
                if let Some([x, y, w, h]) = extent(&ops[i + 1..end]) {
                    let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
                        .into_iter()
                        .enumerate()
                        .flat_map(|(k, [u, v])| {
                            [[MOVE, LINE][k.min(1)], a * u + c * v + e, b * u + d * v + f]
                        });
                    add(geom::bounds(&corners.collect::<Vec<_>>()), 0.0);
                }
                i = end;
            }
            _ => {}
        }
        i += 1;
    }
    (b[0] <= b[2]).then(|| [b[0], b[1], b[2] - b[0], b[3] - b[1]])
}

pub fn blur(px: &mut Pixmap, sigma: f32) {
    if sigma <= 0.0 {
        return;
    }
    let (w, h) = (px.width() as usize, px.height() as usize);
    let data = px.data_mut();
    let ideal = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let mut lo = ideal.floor() as i32;
    if lo % 2 == 0 {
        lo -= 1;
    }
    let lof = lo as f32;
    let m = ((12.0 * sigma * sigma - 3.0 * lof * lof - 12.0 * lof - 9.0) / (-4.0 * lof - 4.0))
        .round() as i32;
    let mut tmp = vec![0u8; data.len()];
    for pass in 0..3 {
        let r = (if pass < m { lo } else { lo + 2 } - 1) as usize / 2;
        box_blur(data, &mut tmp, w, h, r, true);
        box_blur(&tmp, data, w, h, r, false);
    }
}

fn box_blur(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize, horizontal: bool) {
    let n = 2 * r + 1;
    let most = 255 * n.min(if horizontal { w } else { h });
    let mean: Vec<u8> = (0..=most).map(|s| ((s + n / 2) / n) as u8).collect();
    let (src, dst) = (src.as_chunks::<4>().0, dst.as_chunks_mut::<4>().0);
    if horizontal {
        for (s, d) in src.chunks_exact(w).zip(dst.chunks_exact_mut(w)) {
            let mut sum = [0; 4];
            for &p in &s[..r.min(w)] {
                sum = add(sum, p);
            }
            for (i, d) in d.iter_mut().enumerate() {
                if let Some(&p) = s.get(i + r) {
                    sum = add(sum, p);
                }
                *d = means(sum, &mean);
                if i >= r {
                    sum = sub(sum, s[i - r]);
                }
            }
        }
    } else {
        let row = |y: usize| &src[y * w..][..w];
        let mut sum = vec![[0; 4]; w];
        for y in 0..r.min(h) {
            for (s, &p) in sum.iter_mut().zip(row(y)) {
                *s = add(*s, p);
            }
        }
        for (y, d) in dst.chunks_exact_mut(w).enumerate() {
            if y + r < h {
                for (s, &p) in sum.iter_mut().zip(row(y + r)) {
                    *s = add(*s, p);
                }
            }
            for (d, s) in d.iter_mut().zip(&sum) {
                *d = means(*s, &mean);
            }
            if y >= r {
                for (s, &p) in sum.iter_mut().zip(row(y - r)) {
                    *s = sub(*s, p);
                }
            }
        }
    }
}

#[expect(clippy::inline_always, reason = "the inner loop of the box blur")]
#[inline(always)]
fn add(s: [u32; 4], p: [u8; 4]) -> [u32; 4] {
    [
        s[0] + u32::from(p[0]),
        s[1] + u32::from(p[1]),
        s[2] + u32::from(p[2]),
        s[3] + u32::from(p[3]),
    ]
}

#[expect(clippy::inline_always, reason = "the inner loop of the box blur")]
#[inline(always)]
fn sub(s: [u32; 4], p: [u8; 4]) -> [u32; 4] {
    [
        s[0] - u32::from(p[0]),
        s[1] - u32::from(p[1]),
        s[2] - u32::from(p[2]),
        s[3] - u32::from(p[3]),
    ]
}

#[expect(clippy::inline_always, reason = "the inner loop of the box blur")]
#[inline(always)]
fn means(s: [u32; 4], mean: &[u8]) -> [u8; 4] {
    [
        mean[s[0] as usize],
        mean[s[1] as usize],
        mean[s[2] as usize],
        mean[s[3] as usize],
    ]
}

pub fn tint(px: &mut Pixmap, color: [f32; 4]) {
    let by_coverage: Vec<[u8; 4]> = (0..=255)
        .map(|v| {
            let a = unit(v) * color[3];
            let c = |x: f32| byte(x * a);
            [c(color[0]), c(color[1]), c(color[2]), c(1.0)]
        })
        .collect();
    for p in px.data_mut().as_chunks_mut::<4>().0 {
        *p = by_coverage[p[3] as usize];
    }
}

fn render(px: &mut Pixmap, ops: &[Op], t: Transform, clip: Option<&Mask>, images: Images) {
    let mut i = 0;
    while i < ops.len() {
        match &ops[i] {
            Op::FillPath { paint, path } => {
                if let (Some(p), Some(paint)) = (build(path), convert(paint)) {
                    px.fill_path(&p, &paint, FillRule::Winding, t, clip);
                }
            }
            Op::StrokePath {
                paint,
                width,
                cap,
                join,
                path,
            } => {
                if let (Some(p), Some(paint)) = (build(path), convert(paint)) {
                    let stroke = Stroke {
                        width: *width,
                        miter_limit: 4.0,
                        line_cap: [LineCap::Butt, LineCap::Round, LineCap::Square][*cap as usize],
                        line_join: [LineJoin::Miter, LineJoin::Round, LineJoin::Bevel]
                            [*join as usize],
                        dash: None,
                    };
                    px.stroke_path(&p, &paint, &stroke, t, clip);
                }
            }
            Op::GlyphRun {
                font,
                size,
                paint,
                glyphs,
                positions,
                ..
            } => {
                if let (Some(p), Some(paint)) = (
                    build(&outline(*font, *size, glyphs, positions)),
                    convert(paint),
                ) {
                    px.fill_path(&p, &paint, FillRule::Winding, t, clip);
                }
            }
            Op::Image { image, transform } => {
                let [a, b, c, d, e, f] = *transform;
                let to = t.pre_concat(Transform::from_row(a, b, c, d, e, f));
                if let Some(pm) = images(*image, [to.sx.hypot(to.ky), to.kx.hypot(to.sy)]) {
                    let to = to.pre_scale(1.0 / pm.width() as f32, 1.0 / pm.height() as f32);
                    let paint = PixmapPaint {
                        quality: FilterQuality::Bilinear,
                        ..PixmapPaint::default()
                    };
                    px.draw_pixmap(0, 0, pm.as_ref().as_ref(), &paint, to, clip);
                }
            }
            Op::PushClip { path, invert } => {
                let end = close(ops, i);
                if let Some(p) = build(path) {
                    let mut m = full(px, clip);
                    if *invert {
                        let mut sub = Mask::new(px.width(), px.height()).unwrap();
                        sub.fill_path(&p, FillRule::Winding, true, t);
                        sub.invert();
                        multiply(&mut m, &sub);
                    } else {
                        m.intersect_path(&p, FillRule::Winding, true, t);
                    }
                    render(px, &ops[i + 1..end], t, Some(&m), images);
                }
                i = end;
            }
            Op::PushLayer {
                opacity,
                blend,
                blur: sigma,
                shadows,
            } => {
                let end = close(ops, i);
                let scale = t.sx.hypot(t.ky);
                let pad = 3.0 * shadows.iter().map(|s| s.blur).fold(*sigma, f32::max) * scale + 1.0;
                let moves: Vec<[f32; 2]> = shadows
                    .iter()
                    .map(|s| {
                        let [ox, oy] = s.offset;
                        [t.sx * ox + t.kx * oy, t.ky * ox + t.sy * oy]
                    })
                    .collect();
                let (lo, hi) = moves
                    .iter()
                    .fold(([0.0f32; 2], [0.0f32; 2]), |(lo, hi), m| {
                        (
                            [lo[0].min(m[0]), lo[1].min(m[1])],
                            [hi[0].max(m[0]), hi[1].max(m[1])],
                        )
                    });
                let area = extent(&ops[i + 1..end])
                    .and_then(|[x, y, w, h]| tiny_skia::Rect::from_xywh(x, y, w, h)?.transform(t))
                    .and_then(|r| {
                        tiny_skia::Rect::from_ltrb(
                            (r.left() + lo[0] - pad).max(0.0),
                            (r.top() + lo[1] - pad).max(0.0),
                            (r.right() + hi[0] + pad).min(px.width() as f32),
                            (r.bottom() + hi[1] + pad).min(px.height() as f32),
                        )?
                        .round_out()
                    });
                if let Some(area) = area {
                    let t = t.post_translate(-area.x() as f32, -area.y() as f32);
                    let mut content = Pixmap::new(area.width(), area.height()).unwrap();
                    render(&mut content, &ops[i + 1..end], t, None, images);
                    let mut out = (!shadows.is_empty()).then(|| {
                        let mut out = Pixmap::new(area.width(), area.height()).unwrap();
                        for (s, [dx, dy]) in shadows.iter().zip(moves) {
                            let mut shadow = content.clone();
                            tint(&mut shadow, s.color);
                            blur(&mut shadow, s.blur * scale);
                            out.draw_pixmap(
                                0,
                                0,
                                shadow.as_ref(),
                                &PixmapPaint::default(),
                                Transform::from_translate(dx, dy),
                                None,
                            );
                        }
                        out
                    });
                    blur(&mut content, sigma * scale);
                    if let Some(out) = &mut out {
                        out.draw_pixmap(
                            0,
                            0,
                            content.as_ref(),
                            &PixmapPaint::default(),
                            Transform::identity(),
                            None,
                        );
                    }
                    let paint = PixmapPaint {
                        opacity: *opacity,
                        blend_mode: blend.skia(),
                        ..PixmapPaint::default()
                    };
                    px.draw_pixmap(
                        area.x(),
                        area.y(),
                        out.as_ref().unwrap_or(&content).as_ref(),
                        &paint,
                        Transform::identity(),
                        clip,
                    );
                }
                i = end;
            }
            Op::PushTransform {
                transform: [a, b, c, d, e, f],
            } => {
                let end = close(ops, i);
                let t = t.pre_concat(Transform::from_row(*a, *b, *c, *d, *e, *f));
                render(px, &ops[i + 1..end], t, clip, images);
                i = end;
            }
            Op::BeginMask => {
                let mid = close(ops, i);
                let end = close(ops, mid);
                let mut alpha = layer(px);
                render(&mut alpha, &ops[i + 1..mid], t, None, images);
                let mut content = layer(px);
                render(&mut content, &ops[mid + 1..end], t, None, images);
                let mut m = Mask::from_pixmap(alpha.as_ref(), MaskType::Alpha);
                if let Some(c) = clip {
                    multiply(&mut m, c);
                }
                px.draw_pixmap(
                    0,
                    0,
                    content.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    Some(&m),
                );
                i = end;
            }
            _ => {}
        }
        i += 1;
    }
}

fn layer(px: &Pixmap) -> Pixmap {
    Pixmap::new(px.width(), px.height()).unwrap()
}

fn full(px: &Pixmap, clip: Option<&Mask>) -> Mask {
    clip.cloned().unwrap_or_else(|| {
        let mut m = Mask::new(px.width(), px.height()).unwrap();
        m.invert();
        m
    })
}

fn multiply(m: &mut Mask, by: &Mask) {
    for (a, b) in m.data_mut().iter_mut().zip(by.data()) {
        *a = ((u32::from(*a) * u32::from(*b) + 127) / 255) as u8;
    }
}

fn color(c: &[f32; 4]) -> Color {
    Color::from_rgba(c[0], c[1], c[2], c[3]).unwrap_or(Color::TRANSPARENT)
}

fn convert(p: &ListPaint) -> Option<Paint<'static>> {
    let shader = match p {
        ListPaint::Solid { color: c, .. } => Shader::SolidColor(color(c)),
        ListPaint::Linear {
            transform, stops, ..
        }
        | ListPaint::Radial {
            transform, stops, ..
        } => {
            let [a, b, c, d, e, f] = *transform;
            let t = Transform::from_row(a, b, c, d, e, f);
            let stops = stops
                .iter()
                .map(|s| GradientStop::new(s.at, color(&s.color)))
                .collect();
            let zero = Point::from_xy(0.0, 0.0);
            match p {
                ListPaint::Linear { .. } => {
                    LinearGradient::new(zero, Point::from_xy(1.0, 0.0), stops, SpreadMode::Pad, t)?
                }
                _ => RadialGradient::new(zero, 0.0, zero, 1.0, stops, SpreadMode::Pad, t)?,
            }
        }
    };
    Some(Paint {
        shader,
        ..Paint::default()
    })
}

fn build(cmds: &[f32]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for (v, c) in geom::segments(cmds) {
        match v {
            MOVE => pb.move_to(c[0], c[1]),
            LINE => pb.line_to(c[0], c[1]),
            CUBIC => pb.cubic_to(c[0], c[1], c[2], c[3], c[4], c[5]),
            _ => pb.close(),
        }
    }
    pb.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display_list::{Shadow, rect};
    use crate::image;
    use crate::style::Blend;

    const BLACK: ListPaint = ListPaint::Solid {
        color: [0.0, 0.0, 0.0, 1.0],
        ink: crate::color::Ink::Rgb,
        overprint: false,
    };

    fn alpha(px: &Pixmap, x: u32, y: u32) -> u8 {
        px.pixel(x, y).unwrap().alpha()
    }

    #[test]
    fn rasterizes_a_rect_at_the_given_resolution() {
        let ops = [Op::FillPath {
            paint: BLACK,
            path: rect(1.0, 1.0, 2.0, 2.0),
        }];
        let px = rasterize(&ops, [0.0, 0.0, 4.0, 4.0], 144.0, &|id, _| {
            image::pixmap(id)
        })
        .unwrap();
        assert_eq!((px.width(), px.height()), (8, 8));
        assert_eq!(alpha(&px, 3, 3), 255);
        assert_eq!(alpha(&px, 1, 1), 0);
    }

    #[test]
    fn an_image_fills_the_box_its_transform_maps_it_into() {
        let png = crate::image::tests::png(2, 2);
        let hash = image::register(png.into()).unwrap().hash;
        let ops = [Op::Image {
            image: image::id(&hash).unwrap(),
            transform: [2.0, 0.0, 0.0, 2.0, 1.0, 1.0],
        }];
        assert_eq!(extent(&ops), Some([1.0, 1.0, 2.0, 2.0]));
        let px = rasterize(&ops, [0.0, 0.0, 4.0, 4.0], 144.0, &|id, _| {
            image::pixmap(id)
        })
        .unwrap();
        assert_eq!(px.pixel(4, 4).unwrap().red(), 255);
        assert_eq!(alpha(&px, 4, 4), 255);
        assert_eq!(alpha(&px, 1, 1), 0);
    }

    fn box_blur_per_channel(
        src: &[u8],
        dst: &mut [u8],
        w: usize,
        h: usize,
        r: usize,
        horizontal: bool,
    ) {
        let (lines, len) = if horizontal { (h, w) } else { (w, h) };
        let at = |line: usize, i: usize| {
            if horizontal {
                (line * w + i) * 4
            } else {
                (i * w + line) * 4
            }
        };
        let n = (2 * r + 1) as u32;
        for line in 0..lines {
            for c in 0..4 {
                let mut sum: u32 = (0..r.min(len))
                    .map(|i| u32::from(src[at(line, i) + c]))
                    .sum();
                for i in 0..len {
                    if i + r < len {
                        sum += u32::from(src[at(line, i + r) + c]);
                    }
                    dst[at(line, i) + c] = ((sum + n / 2) / n) as u8;
                    if i >= r {
                        sum -= u32::from(src[at(line, i - r) + c]);
                    }
                }
            }
        }
    }

    #[test]
    fn tint_is_the_same_as_per_pixel() {
        let mut px = Pixmap::new(256, 1).unwrap();
        for (v, p) in px.data_mut().chunks_mut(4).enumerate() {
            p[3] = v as u8;
        }
        for color in [[0.2, 0.5, 0.9, 1.0], [1.0, 0.0, 0.3, 0.37]] {
            let mut t = px.clone();
            tint(&mut t, color);
            for (v, p) in t.data().chunks(4).enumerate() {
                let a = unit(v as u8) * color[3];
                let c = |c: usize| byte(color[c] * a);
                assert_eq!(p, [c(0), c(1), c(2), byte(a)], "{color:?} at {v}");
            }
        }
    }

    #[test]
    fn box_blur_is_the_same_as_per_channel() {
        let mut seed = 7u32;
        for (w, h) in [(1, 1), (1, 9), (9, 1), (5, 3), (17, 31), (64, 40)] {
            let src: Vec<u8> = (0..w * h * 4)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed >> 24) as u8
                })
                .collect();
            for r in [0, 1, 2, 4, 8, 20, 70] {
                for horizontal in [true, false] {
                    let (mut a, mut b) = (vec![1; src.len()], vec![2; src.len()]);
                    box_blur(&src, &mut a, w, h, r, horizontal);
                    box_blur_per_channel(&src, &mut b, w, h, r, horizontal);
                    assert!(a == b, "{w}x{h} r {r} horizontal {horizontal}");
                }
            }
        }
    }

    #[test]
    fn blur_spreads_coverage_and_keeps_its_sum() {
        let ops = [Op::FillPath {
            paint: BLACK,
            path: rect(10.0, 10.0, 2.0, 2.0),
        }];
        let mut px = rasterize(&ops, [0.0, 0.0, 22.0, 22.0], 72.0, &|id, _| {
            image::pixmap(id)
        })
        .unwrap();
        let sum = |px: &Pixmap| {
            px.pixels()
                .iter()
                .map(|p| u32::from(p.alpha()))
                .sum::<u32>()
        };
        let before = sum(&px);
        blur(&mut px, 2.0);
        assert!(alpha(&px, 8, 11) > 0);
        assert!(alpha(&px, 11, 11) < 255);
        assert!(sum(&px).abs_diff(before) < before / 20);
    }

    #[test]
    fn a_layer_draws_its_shadow_below_the_content() {
        let ops = [
            Op::PushLayer {
                opacity: 1.0,
                blend: Blend::Normal,
                blur: 0.0,
                shadows: vec![Shadow {
                    offset: [4.0, 0.0],
                    blur: 0.0,
                    color: [1.0, 0.0, 0.0, 1.0],
                    ink: crate::color::Ink::Rgb,
                }],
            },
            Op::FillPath {
                paint: BLACK,
                path: rect(0.0, 0.0, 4.0, 4.0),
            },
            Op::PopLayer,
        ];
        let px = rasterize(&ops, [0.0, 0.0, 8.0, 4.0], 72.0, &|id, _| image::pixmap(id)).unwrap();
        let p = px.pixel(6, 2).unwrap();
        assert_eq!((p.red(), p.alpha()), (255, 255));
        assert_eq!(px.pixel(2, 2).unwrap().red(), 0);
    }

    #[test]
    fn a_shadow_turns_with_its_parent() {
        let ops = [
            Op::PushTransform {
                transform: [0.0, 1.0, -1.0, 0.0, 4.0, 0.0],
            },
            Op::PushLayer {
                opacity: 1.0,
                blend: Blend::Normal,
                blur: 0.0,
                shadows: vec![Shadow {
                    offset: [4.0, 0.0],
                    blur: 0.0,
                    color: [1.0, 0.0, 0.0, 1.0],
                    ink: crate::color::Ink::Rgb,
                }],
            },
            Op::FillPath {
                paint: BLACK,
                path: rect(0.0, 0.0, 4.0, 4.0),
            },
            Op::PopLayer,
            Op::PopTransform,
        ];
        assert_eq!(extent(&ops), Some([0.0, 0.0, 4.0, 4.0]));
        let px = rasterize(&ops, [0.0, 0.0, 4.0, 8.0], 72.0, &|id, _| image::pixmap(id)).unwrap();
        let p = px.pixel(2, 6).unwrap();
        assert_eq!((p.red(), p.alpha()), (255, 255));
    }

    #[test]
    fn a_mask_shows_its_content_only_where_it_covers() {
        let ops = [
            Op::BeginMask,
            Op::FillPath {
                paint: BLACK,
                path: rect(0.0, 0.0, 2.0, 4.0),
            },
            Op::EndMask,
            Op::FillPath {
                paint: BLACK,
                path: rect(0.0, 0.0, 4.0, 4.0),
            },
            Op::PopMask,
        ];
        let px = rasterize(&ops, [0.0, 0.0, 4.0, 4.0], 72.0, &|id, _| image::pixmap(id)).unwrap();
        assert_eq!((alpha(&px, 1, 2), alpha(&px, 3, 2)), (255, 0));
    }

    #[test]
    fn glyphs_are_rasterized_from_their_outlines() {
        let ops = [Op::GlyphRun {
            font: 0,
            size: 20.0,
            paint: BLACK,
            glyphs: vec![36],
            positions: vec![2.0, 18.0],
            text: String::new(),
            ranges: vec![],
        }];
        let px = rasterize(&ops, [0.0, 0.0, 20.0, 20.0], 72.0, &|id, _| {
            image::pixmap(id)
        })
        .unwrap();
        assert!(px.pixels().iter().any(|p| p.alpha() == 255));
    }

    #[test]
    fn extent_covers_paths_and_glyphs() {
        let ops = [
            Op::FillPath {
                paint: BLACK,
                path: rect(1.0, 2.0, 3.0, 4.0),
            },
            Op::GlyphRun {
                font: 0,
                size: 10.0,
                paint: BLACK,
                glyphs: vec![36],
                positions: vec![20.0, 20.0],
                text: String::new(),
                ranges: vec![],
            },
        ];
        assert_eq!(extent(&ops), Some([1.0, 2.0, 29.0, 28.0]));
        assert_eq!(extent(&[]), None);
    }

    #[test]
    fn a_huge_raster_lowers_its_ppi() {
        let px = rasterize(&[], [0.0, 0.0, 14400.0, 14400.0], 300.0, &|_, _| None).unwrap();
        assert!(px.width() <= 8193 && px.width() == px.height());
    }
}
