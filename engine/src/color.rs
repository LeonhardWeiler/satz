use crate::error::{Error, Res};
use crate::variable::{Scope, Value};
use moxcms::{
    ColorProfile, DataColorSpace, Layout, ProfileText, RenderingIntent, Transform8BitExecutor,
    TransformF32Executor, TransformOptions,
};
use serde::{Deserialize, Serialize};
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

pub fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

pub fn unit(b: u8) -> f32 {
    f32::from(b) / 255.0
}

const FOGRA51: &[u8] = include_bytes!("../icc/FOGRA51.icc");

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorMode {
    #[default]
    Rgb,
    Cmyk,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Color {
    Rgb(u32),
    Cmyk {
        #[cfg_attr(test, ts(as = "Vec<f32>"))]
        cmyk: [f32; 4],
        alpha: f32,
    },
    Swatch {
        swatch: String,
        tint: f32,
        alpha: f32,
    },
    Variable {
        variable: String,
        alpha: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Ink {
    #[default]
    Rgb,
    Cmyk([f32; 4]),
    Spot {
        name: String,
        cmyk: [f32; 4],
        tint: f32,
    },
}

impl Ink {
    pub fn cmyk(&self, rgba: &[f32; 4]) -> [f32; 4] {
        match self {
            Ink::Rgb => to_cmyk([rgba[0], rgba[1], rgba[2]]),
            Ink::Cmyk(c) => *c,
            Ink::Spot { cmyk, tint, .. } => cmyk.map(|v| v * tint),
        }
    }
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Swatch {
    pub id: String,
    pub name: String,
    pub color: Color,
    pub spot: bool,
}

impl Swatch {
    pub fn check(&self) -> Res<()> {
        self.color.check()?;
        match (&self.color, self.spot) {
            (Color::Swatch { .. } | Color::Variable { .. }, _) => Err(Error::SwatchOfSwatch),
            (Color::Rgb(_), true) => Err(Error::SpotNeedsCmyk),
            _ => Ok(()),
        }
    }
}

impl From<u32> for Color {
    fn from(c: u32) -> Color {
        Color::Rgb(c)
    }
}

impl Color {
    pub fn check(&self) -> Res<()> {
        let unit = |v: &f32| (0.0..=1.0).contains(v);
        let ok = match self {
            Color::Rgb(_) => true,
            Color::Cmyk { cmyk, alpha } => cmyk.iter().chain([alpha]).all(unit),
            Color::Swatch { tint, alpha, .. } => unit(tint) && unit(alpha),
            Color::Variable { alpha, .. } => unit(alpha),
        };
        ok.then_some(()).ok_or(Error::ColorRange)
    }

    pub fn black(mode: ColorMode) -> Color {
        Color::of(mode, 0x000000ff, 1.0)
    }

    pub fn white(mode: ColorMode) -> Color {
        Color::of(mode, 0xffffffff, 0.0)
    }

    pub fn gray(mode: ColorMode) -> Color {
        Color::of(mode, 0xd9d9d9ff, 0.15)
    }

    fn of(mode: ColorMode, rgb: u32, k: f32) -> Color {
        match mode {
            ColorMode::Rgb => Color::Rgb(rgb),
            ColorMode::Cmyk => Color::Cmyk { cmyk: [0.0, 0.0, 0.0, k], alpha: 1.0 },
        }
    }

    pub fn convert(&self, mode: ColorMode) -> Option<Color> {
        match (self, mode) {
            (Color::Rgb(c), ColorMode::Cmyk) => {
                Some(Color::Cmyk { cmyk: separate(c >> 8), alpha: unit((c & 0xff) as u8) })
            }
            (Color::Cmyk { cmyk, alpha }, ColorMode::Rgb) => {
                let [r, g, b] = to_rgb(*cmyk);
                Some(Color::Rgb(u32::from_be_bytes([r, g, b, *alpha].map(byte))))
            }
            _ => None,
        }
    }

    fn fade(&self, a: f32) -> Color {
        match self.clone() {
            Color::Rgb(c) => Color::Rgb(c & !0xff | ((c & 0xff) as f32 * a).round() as u32),
            Color::Cmyk { cmyk, alpha } => Color::Cmyk { cmyk, alpha: alpha * a },
            Color::Swatch { swatch, tint, alpha } => {
                Color::Swatch { swatch, tint, alpha: alpha * a }
            }
            Color::Variable { variable, alpha } => Color::Variable { variable, alpha: alpha * a },
        }
    }

    pub fn bind(&self, s: &Scope) -> Color {
        let Color::Variable { variable, alpha } = self else {
            return self.clone();
        };
        match s.value(variable) {
            Some(Value::Color(c)) if !matches!(c, Color::Variable { .. }) => c.fade(*alpha),
            _ => Color::Rgb(0),
        }
    }

    pub fn resolve(&self, s: &Scope) -> Color {
        match self.bind(s) {
            Color::Swatch { swatch, tint, alpha } => {
                match s.swatches().iter().find(|w| w.id == swatch) {
                    Some(Swatch { color: Color::Cmyk { cmyk, alpha: a }, spot: true, .. }) => {
                        Color::Cmyk { cmyk: cmyk.map(|v| v * tint), alpha: a * alpha }
                    }
                    Some(w) if matches!(w.color, Color::Rgb(_) | Color::Cmyk { .. }) => {
                        w.color.fade(alpha)
                    }
                    _ => Color::Rgb(0),
                }
            }
            c => c,
        }
    }

    pub fn ink(&self, s: &Scope) -> Ink {
        if let Color::Swatch { swatch, tint, .. } = self.bind(s)
            && let Some(Swatch { name, color: Color::Cmyk { cmyk, .. }, spot: true, .. }) =
                s.swatches().iter().find(|w| w.id == swatch)
        {
            return Ink::Spot { name: name.clone(), cmyk: *cmyk, tint };
        }
        match self.resolve(s) {
            Color::Cmyk { cmyk, .. } => Ink::Cmyk(cmyk),
            _ => Ink::Rgb,
        }
    }

    pub fn rgba(&self, s: &Scope) -> [f32; 4] {
        match self.resolve(s) {
            Color::Rgb(c) => c.to_be_bytes().map(unit),
            Color::Cmyk { cmyk, alpha } => {
                let [r, g, b] = to_rgb(cmyk);
                [r, g, b, alpha]
            }
            _ => [0.0; 4],
        }
    }
}

fn options() -> TransformOptions {
    TransformOptions {
        rendering_intent: RenderingIntent::RelativeColorimetric,
        ..TransformOptions::default()
    }
}

struct Cms {
    icc: Vec<u8>,
    name: String,
    profile: ColorProfile,
    to_srgb: OnceCell<Arc<TransformF32Executor>>,
    from_srgb: OnceCell<Arc<TransformF32Executor>>,
    separate: OnceCell<Arc<Transform8BitExecutor>>,
    preview: OnceCell<Arc<Transform8BitExecutor>>,
    lut: OnceCell<[[u8; 256]; 3]>,
    black: OnceCell<[f32; 3]>,
    rgb: RefCell<HashMap<[u32; 4], [f32; 3]>>,
    key: OnceCell<String>,
}

fn made<T, E>(cell: &OnceCell<T>, make: impl FnOnce() -> Result<T, E>) -> Res<&T> {
    if let Some(t) = cell.get() {
        return Ok(t);
    }
    let t = make().map_err(|_| Error::ProfileConversion)?;
    Ok(cell.get_or_init(|| t))
}

impl Cms {
    fn new(icc: &[u8]) -> Res<Cms> {
        let p = ColorProfile::new_from_slice(icc).map_err(|_| Error::NotIcc)?;
        if p.color_space != DataColorSpace::Cmyk {
            return Err(Error::NotCmykProfile);
        }
        let name = match &p.description {
            Some(ProfileText::PlainString(s)) => s.clone(),
            Some(ProfileText::Localizable(l)) => l.first().map_or_default(|l| l.value.clone()),
            Some(ProfileText::Description(d)) => d.ascii_string.clone(),
            None => String::new(),
        };
        let c = Cms {
            icc: icc.to_vec(),
            name: name.trim_end_matches('\0').trim().to_string(),
            profile: p,
            to_srgb: OnceCell::new(),
            from_srgb: OnceCell::new(),
            separate: OnceCell::new(),
            preview: OnceCell::new(),
            lut: OnceCell::new(),
            black: OnceCell::new(),
            rgb: RefCell::default(),
            key: OnceCell::new(),
        };
        if icc != FOGRA51 {
            c.to_srgb()?;
            c.srgb_to_cmyk()?;
            c.separate()?;
            c.preview()?;
        }
        Ok(c)
    }

    fn to_srgb(&self) -> Res<&Arc<TransformF32Executor>> {
        made(&self.to_srgb, || {
            self.profile.create_transform_f32(
                Layout::Rgba,
                &ColorProfile::new_srgb(),
                Layout::Rgb,
                options(),
            )
        })
    }

    fn srgb_to_cmyk(&self) -> Res<&Arc<TransformF32Executor>> {
        made(&self.from_srgb, || {
            ColorProfile::new_srgb().create_transform_f32(
                Layout::Rgb,
                &self.profile,
                Layout::Rgba,
                options(),
            )
        })
    }

    fn separate(&self) -> Res<&Arc<Transform8BitExecutor>> {
        made(&self.separate, || {
            ColorProfile::new_srgb().create_transform_8bit(
                Layout::Rgb,
                &self.profile,
                Layout::Rgba,
                options(),
            )
        })
    }

    fn preview(&self) -> Res<&Arc<Transform8BitExecutor>> {
        made(&self.preview, || {
            self.profile.create_transform_8bit(
                Layout::Rgba,
                &ColorProfile::new_srgb(),
                Layout::Rgb,
                options(),
            )
        })
    }

    fn black(&self) -> [f32; 3] {
        *self.black.get_or_init(|| self.srgb(self.cmyk([0.0; 3])).map(linear))
    }

    fn lut(&self) -> &[[u8; 256]; 3] {
        self.lut.get_or_init(|| {
            std::array::from_fn(|i| {
                std::array::from_fn(|v| {
                    let mut rgb = [0.0; 3];
                    rgb[i] = unit(v as u8);
                    byte(self.compensate(rgb)[i])
                })
            })
        })
    }

    fn srgb(&self, cmyk: [f32; 4]) -> [f32; 3] {
        let mut rgb = [0.0; 3];
        self.to_srgb().unwrap().transform(&cmyk, &mut rgb).unwrap();
        rgb.map(|v| v.clamp(0.0, 1.0))
    }

    fn cmyk(&self, rgb: [f32; 3]) -> [f32; 4] {
        let mut cmyk = [0.0; 4];
        self.srgb_to_cmyk().unwrap().transform(&rgb, &mut cmyk).unwrap();
        cmyk.map(|v| v.clamp(0.0, 1.0))
    }

    fn compensate(&self, rgb: [f32; 3]) -> [f32; 3] {
        let b = self.black();
        std::array::from_fn(|i| gamma(((linear(rgb[i]) - b[i]) / (1.0 - b[i])).clamp(0.0, 1.0)))
    }
}

thread_local! {
    static CMS: RefCell<Rc<Cms>> = RefCell::new(Rc::new(Cms::new(FOGRA51).unwrap()));
}

fn cms() -> Rc<Cms> {
    CMS.with(|c| c.borrow().clone())
}

pub fn check_profile(icc: &[u8]) -> Res<()> {
    if cms().icc == icc {
        return Ok(());
    }
    Cms::new(icc).map(|_| ())
}

pub fn profile_name() -> Option<String> {
    let c = cms();
    (c.icc != FOGRA51).then(|| c.name.clone())
}

pub fn use_profile(icc: Option<&[u8]>) -> bool {
    let icc = icc.unwrap_or(FOGRA51);
    let Some(c) = (cms().icc != icc).then(|| Cms::new(icc).ok()).flatten() else {
        return false;
    };
    CMS.with(|cell| *cell.borrow_mut() = Rc::new(c));
    true
}

pub fn hash_profile(h: &mut impl std::hash::Hasher) {
    std::hash::Hash::hash(&cms().icc, h);
}

pub fn profile_key() -> String {
    let c = cms();
    c.key.get_or_init(|| crate::content_hash(&c.icc)).clone()
}

pub fn custom_profile() -> Option<Vec<u8>> {
    let c = cms();
    (c.icc != FOGRA51).then(|| c.icc.clone())
}

#[cfg(feature = "io")]
pub fn profile() -> (Vec<u8>, String, bool) {
    let c = cms();
    (c.icc.clone(), c.name.clone(), c.icc == FOGRA51)
}

pub fn separate(rgb: u32) -> [f32; 4] {
    let rgba = Color::Rgb(rgb << 8 | 0xff);
    for neutral in [Color::black, Color::white, Color::gray] {
        if let (true, Color::Cmyk { cmyk, .. }) =
            (neutral(ColorMode::Rgb) == rgba, neutral(ColorMode::Cmyk))
        {
            return cmyk;
        }
    }
    to_cmyk([16, 8, 0].map(|s| unit((rgb >> s & 0xff) as u8)))
}

pub fn to_rgb(cmyk: [f32; 4]) -> [f32; 3] {
    let c = cms();
    *(c.rgb.borrow_mut().entry(cmyk.map(f32::to_bits)))
        .or_insert_with(|| c.compensate(c.srgb(cmyk)))
}

pub fn to_cmyk(rgb: [f32; 3]) -> [f32; 4] {
    cms().cmyk(rgb)
}

fn linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn gamma(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

pub fn out_of_gamut(rgb: [f32; 3]) -> bool {
    apart(rgb, to_rgb(to_cmyk(rgb)))
}

pub fn apart(a: [f32; 3], b: [f32; 3]) -> bool {
    let (a, b) = (chroma(a), chroma(b));
    (a[0] - b[0]).hypot(a[1] - b[1]) > 10.0
}

fn chroma(rgb: [f32; 3]) -> [f32; 2] {
    let [r, g, b] = rgb.map(linear);
    let xyz = [
        (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505,
        0.2126 * r + 0.7152 * g + 0.0722 * b,
        (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089,
    ]
    .map(|t| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 });
    [500.0 * (xyz[0] - xyz[1]), 200.0 * (xyz[1] - xyz[2])]
}

pub fn separate_pixels(rgba: &[u8]) -> Vec<u8> {
    let rgb: Vec<u8> = rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut cmyk = vec![0; rgb.len() / 3 * 4];
    cms().separate().unwrap().transform(&rgb, &mut cmyk).unwrap();
    cmyk
}

fn profiled(icc: &[u8], rgba: &[u8], to: &ColorProfile, layout: Layout) -> Option<Vec<u8>> {
    let from = ColorProfile::new_from_slice(icc).ok()?;
    let (of, n) = match from.color_space {
        DataColorSpace::Gray => (Layout::Gray, 1),
        _ => (Layout::Rgb, 3),
    };
    let px: Vec<u8> = rgba.chunks(4).flat_map(|p| &p[..n]).copied().collect();
    let mut out = vec![0; px.len() / n * layout.channels()];
    from.create_transform_8bit(of, to, layout, options()).ok()?.transform(&px, &mut out).ok()?;
    Some(out)
}

pub fn srgb_pixels(icc: &[u8], rgba: &[u8]) -> Option<Vec<u8>> {
    profiled(icc, rgba, &ColorProfile::new_srgb(), Layout::Rgb)
}

pub fn separate_profiled(icc: &[u8], rgba: &[u8]) -> Option<Vec<u8>> {
    profiled(icc, rgba, &cms().profile, Layout::Rgba)
}

pub fn preview_pixels(cmyk: &[u8]) -> Vec<u8> {
    let c = cms();
    let mut rgb = vec![0; cmyk.len() / 4 * 3];
    c.preview().unwrap().transform(cmyk, &mut rgb).unwrap();
    for (i, v) in rgb.iter_mut().enumerate() {
        *v = c.lut()[i % 3][*v as usize];
    }
    rgb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_white_and_gray_separate_to_pure_k() {
        assert_eq!(separate(0x000000), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(separate(0xffffff), [0.0; 4]);
        assert_eq!(separate(0xd9d9d9), [0.0, 0.0, 0.0, 0.15]);
        let [c, m, y, _] = separate(0xff0000);
        assert!(c < 0.05 && m > 0.9 && y > 0.9);
    }

    #[test]
    fn the_darkest_print_color_previews_as_black_and_paper_as_white() {
        let bytes = |cmyk| to_rgb(cmyk).map(byte);
        assert_eq!(bytes(to_cmyk([0.0; 3])), [0; 3]);
        assert_eq!(bytes([0.0; 4]), [255; 3]);
        assert!(to_rgb([0.0, 0.0, 0.0, 1.0]).iter().all(|&v| v > 0.0 && v < 0.1));
    }

    #[test]
    fn pixels_preview_as_single_colors_do() {
        let cmyk: [f32; 4] = [0.1, 0.6, 0.9, 0.05];
        let rgb = preview_pixels(&cmyk.map(byte));
        let one = to_rgb(cmyk).map(|v| i32::from(byte(v)));
        assert!(
            rgb.iter().zip(one).all(|(&a, b)| (i32::from(a) - b).abs() <= 2),
            "{rgb:?} vs {one:?}"
        );
    }

    #[test]
    fn pixels_separate_as_single_colors_do() {
        let cmyk = separate_pixels(&[255, 0, 0, 255, 0, 0, 0, 0]);
        let red = separate(0xff0000).map(|v| (v * 255.0).round() as i32);
        assert!(
            cmyk[..4].iter().zip(red).all(|(&a, b)| (i32::from(a) - b).abs() <= 2),
            "{cmyk:?} vs {red:?}"
        );
        assert!(cmyk[7] > 200);
    }
}
