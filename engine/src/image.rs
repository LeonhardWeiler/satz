use crate::color::{preview_pixels, separate_pixels, separate_profiled, srgb_pixels};
use crate::content_hash;
use crate::error::{Error, Res};
use krilla::Data;
use krilla::image::{BitsPerComponent, CustomImage, ImageColorspace};
use loro::LoroBinaryValue;
use serde::Serialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Cursor;
use std::rc::Rc;
use std::sync::Arc;
use tiny_skia::Pixmap;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImageInfo {
    pub hash: String,
    pub width: u32,
    pub height: u32,
    pub space: Space,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Space {
    Gray,
    #[serde(rename = "RGB")]
    Rgb,
    #[serde(rename = "CMYK")]
    Cmyk,
}

#[derive(Clone, Copy, PartialEq)]
enum Format {
    Png,
    Jpeg,
}

type PdfKey = (u32, bool, u32, u8);

struct Entry {
    info: ImageInfo,
    format: Format,
    bytes: LoroBinaryValue,
    source: Option<(Rc<Entry>, [f32; 3])>,
    #[expect(
        clippy::option_option,
        reason = "None is not decoded yet, Some(None) failed to decode"
    )]
    pixels: RefCell<Option<Option<Rc<Pixmap>>>>,
    #[expect(clippy::option_option, reason = "None is not converted yet, Some(None) has no CMYK")]
    cmyk: RefCell<Option<Option<Pixels>>>,
    small: RefCell<Option<(u32, Pixels)>>,
    pdf: RefCell<HashMap<PdfKey, Option<krilla::image::Image>>>,
}

#[derive(Hash, Clone)]
pub struct Pixels {
    pub color: Arc<[u8]>,
    pub alpha: Arc<[u8]>,
    pub size: (u32, u32),
}

impl CustomImage for Pixels {
    fn color_channel(&self) -> &[u8] {
        &self.color
    }

    fn alpha_channel(&self) -> Option<&[u8]> {
        self.alpha.iter().any(|&a| a < 255).then_some(&self.alpha)
    }

    fn bits_per_component(&self) -> BitsPerComponent {
        BitsPerComponent::Eight
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn icc_profile(&self) -> Option<&[u8]> {
        None
    }

    fn color_space(&self) -> ImageColorspace {
        if self.color.len() == 3 * self.alpha.len() {
            ImageColorspace::Rgb
        } else {
            ImageColorspace::Cmyk
        }
    }
}

pub const PROOF: u32 = 1 << 31;
pub const CMY: u32 = 1 << 30;
pub const K: u32 = 1 << 29;
pub const FLAGS: u32 = PROOF | CMY | K;
pub const NONE: u32 = !FLAGS;

thread_local! {
    static IMAGES: RefCell<Vec<Option<Rc<Entry>>>> = const { RefCell::new(Vec::new()) };
    static IDS: RefCell<HashMap<String, u32>> = RefCell::new(HashMap::new());
}

fn push(e: Entry) -> u32 {
    let hash = e.info.hash.clone();
    let id = IMAGES.with_borrow_mut(|images| {
        images.push(Some(Rc::new(e)));
        images.len() as u32 - 1
    });
    IDS.with_borrow_mut(|ids| ids.insert(hash, id));
    id
}

fn format(bytes: &[u8]) -> Res<Format> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Ok(Format::Png),
        [0xff, 0xd8, 0xff, ..] => Ok(Format::Jpeg),
        _ => Err(Error::NotAnImage),
    }
}

fn pdf_image(format: Format, bytes: &LoroBinaryValue) -> Res<krilla::image::Image> {
    let data =
        Data::from(std::sync::Arc::new(Shared(bytes.clone()))
            as std::sync::Arc<dyn AsRef<[u8]> + Send + Sync>);
    match format {
        Format::Png => krilla::image::Image::from_png(data, true),
        Format::Jpeg => krilla::image::Image::from_jpeg(data, true),
    }
    .map_err(crate::error::err)
}

struct Shared(LoroBinaryValue);

impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

#[cfg(feature = "io")]
pub fn pixels(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let format = format(bytes).ok()?;
    srgb(format, bytes, space(format, bytes))
}

pub const MAX_PIXELS: u64 = 50_000_000;

pub fn register(bytes: LoroBinaryValue) -> Res<ImageInfo> {
    let hash = content_hash(&bytes);
    if let Some(e) = entry_by_hash(&hash) {
        return Ok(e.info.clone());
    }
    let format = format(&bytes)?;
    let (w, h) = size(&bytes)?;
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(Error::TooManyPixels);
    }
    decode(format, &bytes).ok_or(Error::ImageDamaged)?;
    let (width, height) = pdf_image(format, &bytes).map_err(|_| Error::NotAnImage)?.size();
    let info = ImageInfo { hash, width, height, space: space(format, &bytes) };
    push(Entry {
        info: info.clone(),
        format,
        bytes,
        source: None,
        pixels: RefCell::new(None),
        cmyk: RefCell::new(None),
        small: RefCell::new(None),
        pdf: RefCell::default(),
    });
    Ok(info)
}

pub fn upright(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = JpegDecoder::new(Cursor::new(bytes));
    decoder.decode_headers().ok()?;
    let o = orientation(decoder.exif()?)?;
    if !(2..=8).contains(&o) || space(Format::Jpeg, bytes) == Space::Cmyk {
        return None;
    }
    let icc = profile(Format::Jpeg, bytes, Space::Rgb);
    let (rgba, w, h) = match icc {
        Some(_) => decode(Format::Jpeg, bytes)?,
        None => srgb(Format::Jpeg, bytes, Space::Gray)?,
    };
    let (ow, oh) = if o >= 5 { (h, w) } else { (w, h) };
    let mut out = Vec::with_capacity(rgba.len());
    for y in 0..oh {
        for x in 0..ow {
            let (a, b) = if o >= 5 { (y, x) } else { (x, y) };
            let a = if matches!(o, 2 | 3 | 7 | 8) { w - 1 - a } else { a };
            let b = if matches!(o, 3 | 4 | 6 | 7) { h - 1 - b } else { b };
            let i = 4 * (b * w + a) as usize;
            out.extend_from_slice(&rgba[i..i + 4]);
        }
    }
    let mut file = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut file, 95);
    if let Some(icc) = icc {
        encoder.add_icc_profile(&icc).ok()?;
    }
    encoder
        .encode(&out, ow.try_into().ok()?, oh.try_into().ok()?, jpeg_encoder::ColorType::Rgba)
        .ok()?;
    Some(file)
}

fn orientation(tiff: &[u8]) -> Option<u16> {
    let le = tiff.starts_with(b"II");
    let u16_at = |i: usize| {
        let b = [*tiff.get(i)?, *tiff.get(i + 1)?];
        Some(if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    };
    let u32_at = |i: usize| {
        let b: [u8; 4] = tiff.get(i..i + 4)?.try_into().ok()?;
        Some(if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    };
    let ifd = u32_at(4)? as usize;
    (0..u16_at(ifd)? as usize)
        .map(|n| ifd + 2 + 12 * n)
        .find(|&e| u16_at(e) == Some(0x0112))
        .and_then(|e| u16_at(e + 8))
}

pub fn size(bytes: &[u8]) -> Res<(u32, u32)> {
    let bad = || Error::NotAnImage;
    match format(bytes)? {
        Format::Png => {
            let r = png::Decoder::new(Cursor::new(bytes)).read_info().map_err(|_| bad())?;
            Ok((r.info().width, r.info().height))
        }
        Format::Jpeg => {
            let mut d = JpegDecoder::new(Cursor::new(bytes));
            d.decode_headers().map_err(|_| bad())?;
            let (w, h) = d.dimensions().ok_or_else(bad)?;
            Ok((w as u32, h as u32))
        }
    }
}

pub fn adjusted(hash: &str, adjust: [f32; 3]) -> Option<u32> {
    if adjust == [0.0; 3] {
        return id(hash);
    }
    let key = format!("{hash}{adjust:?}");
    if let Some(i) = id(&key) {
        return Some(i);
    }
    let source = entry_by_hash(hash)?;
    IMAGES.with_borrow(|images| {
        for e in images
            .iter()
            .flatten()
            .filter(|e| e.source.as_ref().is_some_and(|(s, _)| Rc::ptr_eq(s, &source)))
        {
            e.pixels.take();
            e.cmyk.take();
            e.small.take();
            e.pdf.take();
        }
    });
    Some(push(Entry {
        info: ImageInfo { hash: key, space: Space::Rgb, ..source.info.clone() },
        format: Format::Png,
        bytes: Vec::new().into(),
        source: Some((source, adjust)),
        pixels: RefCell::new(None),
        cmyk: RefCell::new(None),
        small: RefCell::new(None),
        pdf: RefCell::default(),
    }))
}

pub fn forget(keep: &[String]) {
    IMAGES.with_borrow(|images| {
        for e in images.iter().flatten().filter(|e| !keep.contains(&e.info.hash)) {
            e.pixels.take();
            e.cmyk.take();
            e.small.take();
            e.pdf.take();
        }
    });
}

pub fn retain(keep: &[String]) {
    IMAGES.with_borrow_mut(|images| {
        for slot in images.iter_mut() {
            let root = slot.as_ref().map(|e| e.source.as_ref().map_or(e, |(s, _)| s));
            if root.is_some_and(|r| !keep.contains(&r.info.hash)) {
                let e = slot.take().unwrap();
                IDS.with_borrow_mut(|ids| ids.remove(&e.info.hash));
            }
        }
    });
}

fn space(format: Format, bytes: &[u8]) -> Space {
    match format {
        Format::Png => match png::Decoder::new(Cursor::new(bytes)).read_info() {
            Ok(r)
                if matches!(
                    r.info().color_type,
                    png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha
                ) =>
            {
                Space::Gray
            }
            _ => Space::Rgb,
        },
        Format::Jpeg => {
            let mut decoder = JpegDecoder::new(Cursor::new(bytes));
            match decoder.decode_headers().ok().and(decoder.input_colorspace()) {
                Some(ColorSpace::CMYK | ColorSpace::YCCK) => Space::Cmyk,
                Some(ColorSpace::Luma | ColorSpace::LumaA) => Space::Gray,
                _ => Space::Rgb,
            }
        }
    }
}

fn entry_by_hash(hash: &str) -> Option<Rc<Entry>> {
    entry(id(hash)?)
}

fn entry(id: u32) -> Option<Rc<Entry>> {
    IMAGES.with_borrow(|images| images.get((id & !FLAGS) as usize)?.clone())
}

pub fn reference(id: u32) -> Option<(String, [f32; 3])> {
    let e = entry(id)?;
    Some(match &e.source {
        Some((root, adjust)) => (root.info.hash.clone(), *adjust),
        None => (e.info.hash.clone(), [0.0; 3]),
    })
}

pub fn id(hash: &str) -> Option<u32> {
    IDS.with_borrow(|ids| ids.get(hash).copied())
}

pub fn info(hash: &str) -> Option<ImageInfo> {
    entry_by_hash(hash).map(|e| e.info.clone())
}

pub fn bytes(id: u32) -> Vec<u8> {
    if id & (PROOF | CMY | K) == 0 {
        return entry(id).and_then(|e| file(&e)).unwrap_or_default();
    }
    let proof = || {
        let c = cmyk(id)?;
        let rgb: Vec<u8> = match id & K != 0 {
            true => c.color.chunks(4).flat_map(|p| [255 - p[3]; 3]).collect(),
            false if id & CMY != 0 => {
                c.color.chunks(4).flat_map(|p| [255 - p[0], 255 - p[1], 255 - p[2]]).collect()
            }
            false => preview_pixels(&c.color),
        };
        let rgba: Vec<u8> =
            rgb.chunks(3).zip(c.alpha.iter()).flat_map(|(p, &a)| [p[0], p[1], p[2], a]).collect();
        encode(&rgba, c.size)
    };
    proof().unwrap_or_default()
}

fn file(e: &Entry) -> Option<Vec<u8>> {
    match e.source {
        Some(_) => {
            let (rgba, w, h) = rgba(e)?;
            encode(&rgba, (w, h))
        }
        None => Some(e.bytes.to_vec()),
    }
}

pub fn encode(rgba: &[u8], (w, h): (u32, u32)) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fastest);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgba).ok()?;
    writer.finish().ok()?;
    Some(out)
}

#[cfg(feature = "io")]
pub fn pdf(
    id: u32,
    cmyk: bool,
    need: Option<[f32; 2]>,
    quality: u8,
) -> Option<krilla::image::Image> {
    let e = entry(id)?;
    let (w, h) = (e.info.width as f32, e.info.height as f32);
    let f = need.map_or(1, |[nw, nh]| (w / nw).min(h / nh).max(1.0) as u32);
    let key = (id & PROOF, cmyk, f, quality);
    if let Some(image) = e.pdf.borrow().get(&key) {
        return image.clone();
    }
    let image = build(&e, id, cmyk, f, quality);
    e.pdf.borrow_mut().insert(key, image.clone());
    image
}

#[cfg(feature = "io")]
fn build(e: &Entry, id: u32, cmyk: bool, f: u32, quality: u8) -> Option<krilla::image::Image> {
    let file = e.source.is_none() && id & PROOF == 0 && (!cmyk || e.info.space == Space::Cmyk);
    let kept = || {
        profile(e.format, &e.bytes, e.info.space).is_none_or(|icc| icc[8] <= 4 && icc[9] >> 4 <= 1)
    };
    if file && f == 1 && (quality == 0 || e.format == Format::Jpeg) && kept() {
        return pdf_image(e.format, &e.bytes).ok();
    }
    let px = if cmyk {
        self::cmyk(id)?
    } else {
        let (rgba, w, h) = match id & PROOF {
            0 => rgba(e)?,
            _ => decode(Format::Png, &bytes(id))?,
        };
        Pixels {
            color: rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
            alpha: rgba.chunks(4).map(|p| p[3]).collect(),
            size: (w, h),
        }
    };
    let px = if f > 1 { shrink(&px, f) } else { px };
    let kind = if cmyk { jpeg_encoder::ColorType::Cmyk } else { jpeg_encoder::ColorType::Rgb };
    let mut out = Vec::new();
    if quality > 0
        && px.alpha.iter().all(|&a| a == 255)
        && let (Ok(w), Ok(h)) = (u16::try_from(px.size.0), u16::try_from(px.size.1))
        && jpeg_encoder::Encoder::new(&mut out, quality).encode(&px.color, w, h, kind).is_ok()
    {
        return krilla::image::Image::from_jpeg(out.into(), true).ok();
    }
    krilla::image::Image::from_custom(px, true).ok()
}

pub fn pixmap(id: u32) -> Option<Rc<Pixmap>> {
    let e = entry(id)?;
    let mut pixels = e.pixels.borrow_mut();
    pixels
        .get_or_insert_with(|| {
            let (rgba, w, h) = rgba(&e)?;
            let premultiplied = rgba
                .chunks(4)
                .flat_map(|p| {
                    let a = u32::from(p[3]);
                    let m = |c: u8| ((u32::from(c) * a + 127) / 255) as u8;
                    [m(p[0]), m(p[1]), m(p[2]), p[3]]
                })
                .collect();
            Pixmap::from_vec(premultiplied, tiny_skia::IntSize::from_wh(w, h)?).map(Rc::new)
        })
        .clone()
}

pub fn cmyk(id: u32) -> Option<Pixels> {
    let e = entry(id)?;
    let mut cmyk = e.cmyk.borrow_mut();
    cmyk.get_or_insert_with(|| {
        if e.info.space == Space::Cmyk {
            let (color, w, h) = decode_cmyk(&e.bytes)?;
            return Some(Pixels {
                color: color.into(),
                alpha: vec![255; (w * h) as usize].into(),
                size: (w, h),
            });
        }
        let icc = profile(e.format, &e.bytes, e.info.space);
        let own = icc.and_then(|icc| {
            let (rgba, w, h) = decode(e.format, &e.bytes)?;
            Some((separate_profiled(&icc, &rgba)?, rgba, w, h))
        });
        let (color, rgba, w, h) = own.or_else(|| {
            let (rgba, w, h) = rgba(&e)?;
            Some((separate_pixels(&rgba), rgba, w, h))
        })?;
        Some(Pixels {
            color: color.into(),
            alpha: rgba.chunks(4).map(|p| p[3]).collect(),
            size: (w, h),
        })
    })
    .clone()
}

fn factors([b, c, s]: [f32; 3]) -> [f32; 3] {
    [(1.0 + c) * (1.0 + s), (1.0 + c) * s, b - 0.5 * c]
}

pub fn source(id: u32) -> Option<(u32, [f32; 3])> {
    let e = entry(id)?;
    let (root, adjust) = e.source.clone().unwrap_or((e, [0.0; 3]));
    if root.info.space == Space::Cmyk {
        return None;
    }
    Some((self::id(&root.info.hash)?, factors(adjust)))
}

fn rgba(e: &Entry) -> Option<(Vec<u8>, u32, u32)> {
    let Some((source, adjust)) = &e.source else {
        return srgb(e.format, &e.bytes, e.info.space);
    };
    let (mut rgba, w, h) = rgba(source)?;
    let [k, m, o] = factors(*adjust);
    let o = o * 255.0 + 0.5;
    for p in rgba.as_chunks_mut::<4>().0 {
        let l =
            m * (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]));
        for v in &mut p[..3] {
            *v = (k * f32::from(*v) - l + o) as u8;
        }
    }
    Some((rgba, w, h))
}

fn profile(format: Format, bytes: &[u8], space: Space) -> Option<Vec<u8>> {
    let icc = match format {
        Format::Png => {
            let reader = png::Decoder::new(Cursor::new(bytes)).read_info().ok()?;
            reader.info().icc_profile.clone()?.into_owned()
        }
        Format::Jpeg => {
            let mut decoder = JpegDecoder::new(Cursor::new(bytes));
            decoder.decode_headers().ok()?;
            decoder.icc_profile()?
        }
    };
    let of = match space {
        Space::Gray => b"GRAY",
        Space::Rgb => b"RGB ",
        Space::Cmyk => return None,
    };
    (icc.get(16..20)? == of).then_some(icc)
}

fn srgb(format: Format, bytes: &[u8], space: Space) -> Option<(Vec<u8>, u32, u32)> {
    let (mut rgba, w, h) = decode(format, bytes)?;
    if let Some(rgb) = profile(format, bytes, space).and_then(|icc| srgb_pixels(&icc, &rgba)) {
        for (p, c) in rgba.chunks_mut(4).zip(rgb.chunks(3)) {
            p[..3].copy_from_slice(c);
        }
    }
    Some((rgba, w, h))
}

fn decode(format: Format, bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    Some(match format {
        Format::Png => {
            let mut decoder = png::Decoder::new(Cursor::new(bytes));
            decoder.set_transformations(png::Transformations::normalize_to_color8());
            let mut reader = decoder.read_info().ok()?;
            let mut buf = vec![0; reader.output_buffer_size()?];
            let frame = reader.next_frame(&mut buf).ok()?;
            let rgba: Vec<u8> = match frame.color_type {
                png::ColorType::Rgba => buf,
                png::ColorType::Rgb => {
                    buf.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect()
                }
                png::ColorType::GrayscaleAlpha => {
                    buf.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect()
                }
                png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
                png::ColorType::Indexed => return None,
            };
            (rgba, frame.width, frame.height)
        }
        Format::Jpeg => {
            let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
            let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
            let rgba = decoder.decode().ok()?;
            let (w, h) = decoder.dimensions()?;
            (rgba, w as u32, h as u32)
        }
    })
}

fn decode_cmyk(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut decoder = JpegDecoder::new(Cursor::new(bytes));
    decoder.decode_headers().ok()?;
    let space = decoder.input_colorspace()?;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(space);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
    let raw = decoder.decode().ok()?;
    let (w, h) = decoder.dimensions()?;
    let ink = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    let color = match space {
        ColorSpace::CMYK => raw.iter().map(|v| 255 - v).collect(),
        ColorSpace::YCCK => raw
            .chunks(4)
            .flat_map(|p| {
                let [y, cb, cr] = [p[0], p[1], p[2]].map(f32::from);
                let (cb, cr) = (cb - 128.0, cr - 128.0);
                [
                    ink(y + 1.402 * cr),
                    ink(y - 0.344136 * cb - 0.714136 * cr),
                    ink(y + 1.772 * cb),
                    255 - p[3],
                ]
            })
            .collect(),
        _ => return None,
    };
    Some((color, w as u32, h as u32))
}

#[cfg(feature = "io")]
pub fn plate(id: u32, [w, h]: [f32; 2], pick: impl Fn([f32; 4]) -> [f32; 3]) -> Option<Rc<Pixmap>> {
    let c = cmyk(id)?;
    let (cw, ch) = c.size;
    let f = (cw as f32 / w).min(ch as f32 / h).clamp(1.0, cw.min(ch) as f32) as u32;
    let c = if f == 1 {
        c
    } else {
        let e = entry(id)?;
        let mut small = e.small.borrow_mut();
        match &*small {
            Some((g, s)) if *g == f => s.clone(),
            _ => small.insert((f, shrink(&c, f))).1.clone(),
        }
    };
    let data = c
        .color
        .chunks(4)
        .zip(c.alpha.iter())
        .flat_map(|(p, &a)| {
            let [x, y, z] = pick([p[0], p[1], p[2], p[3]].map(crate::color::unit));
            let a = crate::color::unit(a);
            [x * a, y * a, z * a, a].map(crate::color::byte)
        })
        .collect();
    Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(c.size.0, c.size.1)?).map(Rc::new)
}

#[cfg(feature = "io")]
fn shrink(c: &Pixels, f: u32) -> Pixels {
    let (w, h) = (c.size.0 / f, c.size.1 / f);
    let n = f * f;
    let k = c.color.len() / c.alpha.len();
    let (mut color, mut alpha) = (Vec::new(), Vec::new());
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 5];
            for i in (y * f..(y + 1) * f)
                .flat_map(|v| (x * f..(x + 1) * f).map(move |u| (v * c.size.0 + u) as usize))
            {
                let px = c.color[k * i..k * i + k].iter().chain([&c.alpha[i]]);
                for (s, &v) in sum.iter_mut().zip(px) {
                    *s += u32::from(v);
                }
            }
            let avg = sum.map(|s| ((s + n / 2) / n) as u8);
            color.extend(&avg[..k]);
            alpha.push(avg[k]);
        }
    }
    Pixels { color: color.into(), alpha: alpha.into(), size: (w, h) }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use moxcms::ColorProfile;

    pub fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        let data: Vec<u8> = (0..w * h).flat_map(|_| [255, 0, 0]).collect();
        writer.write_image_data(&data).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn an_image_is_registered_once_by_its_hash_and_decodes() {
        let info = register(png(3, 2).into()).unwrap();
        assert_eq!((info.width, info.height), (3, 2));
        assert_eq!(register(png(3, 2).into()).unwrap(), info);
        let id = id(&info.hash).unwrap();
        assert_eq!(bytes(id), png(3, 2));
        let proof = pixmap_of(&bytes(id | PROOF));
        assert!(proof.red() > 200 && proof.green() < 100, "{proof:?}");
        let [c, m, y, k] = [0, 1, 2, 3].map(|i| cmyk(id).unwrap().color[i]);
        let cmy = pixmap_of(&bytes(id | CMY));
        assert_eq!([cmy.red(), cmy.green(), cmy.blue()], [255 - c, 255 - m, 255 - y]);
        let black = pixmap_of(&bytes(id | K));
        assert_eq!([black.red(), black.green(), black.blue()], [255 - k; 3]);
        let px = pixmap(id).unwrap();
        assert_eq!((px.width(), px.height()), (3, 2));
        assert_eq!(px.pixel(0, 0).unwrap().red(), 255);
    }

    fn pixmap_of(png: &[u8]) -> tiny_skia::ColorU8 {
        let (rgba, ..) = decode(Format::Png, png).unwrap();
        tiny_skia::ColorU8::from_rgba(rgba[0], rgba[1], rgba[2], rgba[3])
    }

    #[test]
    fn a_cmyk_jpeg_keeps_its_own_inks() {
        for (file, want) in [
            (&include_bytes!("../testdata/cmyk-black.jpg")[..], [0, 0, 0, 255]),
            (include_bytes!("../testdata/ycck-cyan.jpg"), [255, 0, 0, 0]),
        ] {
            let info = register(file.to_vec().into()).unwrap();
            assert_eq!(info.space, Space::Cmyk);
            let c = cmyk(id(&info.hash).unwrap()).unwrap();
            assert!(
                c.color[..4].iter().zip(want).all(|(&a, b)| a.abs_diff(b) <= 2),
                "{:?}",
                &c.color[..4]
            );
        }
    }

    pub fn photo(icc: &[u8], px: &[u8], kind: jpeg_encoder::ColorType) -> Vec<u8> {
        let mut jpeg = Vec::new();
        let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, 100);
        encoder.add_icc_profile(icc).unwrap();
        encoder.encode(&px.repeat(256), 16, 16, kind).unwrap();
        jpeg
    }

    fn near(got: &[u8], want: &[u8], by: u8) {
        assert!(got.iter().zip(want).all(|(a, &b)| a.abs_diff(b) <= by), "{got:?} {want:?}");
    }

    #[test]
    fn the_embedded_profile_of_an_image_gives_its_colors() {
        use jpeg_encoder::ColorType::{Luma, Rgb};
        let gray = ColorProfile::new_gray_with_gamma(1.0);
        for (profile, px, kind, srgb, inks) in [
            (ColorProfile::new_srgb(), &[200, 60, 50][..], Rgb, [200, 60, 50], [0, 87, 84, 19]),
            (ColorProfile::new_adobe_rgb(), &[200, 60, 50], Rgb, [233, 57, 46], [0, 90, 91, 4]),
            (ColorProfile::new_display_p3(), &[200, 60, 50], Rgb, [217, 44, 38], [0, 94, 95, 9]),
            (ColorProfile::new_display_p3(), &[60, 160, 60], Rgb, [0, 163, 42], [76, 0, 100, 4]),
            (gray, &[55], Luma, [128; 3], [44, 36, 33, 25]),
        ] {
            let hash = register(photo(&profile.encode().unwrap(), px, kind).into()).unwrap().hash;
            let id = id(&hash).unwrap();
            let p = pixmap(id).unwrap().pixel(0, 0).unwrap();
            near(&[p.red(), p.green(), p.blue()], &srgb, 3);
            near(
                &cmyk(id).unwrap().color[..4]
                    .iter()
                    .map(|&v| (u32::from(v) * 100 / 255) as u8)
                    .collect::<Vec<_>>(),
                &inks,
                3,
            );
        }
    }

    #[test]
    fn retained_images_keep_their_ids_and_the_others_go_with_their_adjustments() {
        let a = register(png(2, 1).into()).unwrap().hash;
        let b = register(png(3, 1).into()).unwrap().hash;
        let (ia, ib) = (id(&a).unwrap(), id(&b).unwrap());
        let dark = adjusted(&a, [-0.5, 0.0, 0.0]).unwrap();
        retain(std::slice::from_ref(&b));
        assert_eq!((id(&a), entry(ia).is_none(), entry(dark).is_none()), (None, true, true));
        assert_eq!(id(&b), Some(ib));
        register(png(2, 1).into()).unwrap();
        assert!(id(&a).unwrap() > dark);
    }
    #[test]
    fn forgotten_images_drop_their_pixels() {
        let info = register(png(3, 1).into()).unwrap();
        let e = entry(id(&info.hash).unwrap()).unwrap();
        pixmap(id(&info.hash).unwrap()).unwrap();
        forget(std::slice::from_ref(&info.hash));
        assert!(e.pixels.borrow().is_some());
        forget(&[]);
        assert!(e.pixels.borrow().is_none());
    }

    #[test]
    fn adjusted_images_change_their_pixels_and_keep_the_pixels_of_one_adjustment() {
        let hash = register(png(4, 1).into()).unwrap().hash;
        assert_eq!(adjusted(&hash, [0.0; 3]), id(&hash));
        let dark = adjusted(&hash, [-0.5, 0.0, 0.0]).unwrap();
        assert_eq!(adjusted(&hash, [-0.5, 0.0, 0.0]), Some(dark));
        assert_eq!(pixmap_of(&bytes(dark)).red(), 128);
        assert_eq!(pixmap(dark).unwrap().pixel(0, 0).unwrap().red(), 128);
        let gray = adjusted(&hash, [0.0, 0.0, -1.0]).unwrap();
        let p = pixmap_of(&bytes(gray));
        assert_eq!([p.red(), p.green(), p.blue()], [54; 3]);
        assert!(entry(dark).unwrap().pixels.borrow().is_none());
        assert!(pdf(gray, false, None, 0).is_some() && cmyk(gray).is_some());
    }

    #[test]
    fn other_files_are_not_images() {
        assert_eq!(register(b"GIF89a".to_vec().into()).err(), Some(Error::NotAnImage));
        assert_eq!(register(b"\x89PNG broken".to_vec().into()).err(), Some(Error::NotAnImage));
        let mut cut = png(40, 40);
        cut.truncate(cut.len() - 30);
        assert_eq!(register(cut.into()).err(), Some(Error::ImageDamaged));
    }

    #[test]
    fn a_turned_photo_is_stored_upright() {
        let rgba: Vec<u8> = (0..16 * 32)
            .flat_map(|i| if i % 32 < 16 { [255, 0, 0, 255] } else { [0, 0, 255, 255] })
            .collect();
        let icc = ColorProfile::new_display_p3().encode().unwrap();
        let mut jpeg = Vec::new();
        let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, 95);
        encoder.add_icc_profile(&icc).unwrap();
        encoder.encode(&rgba, 32, 16, jpeg_encoder::ColorType::Rgba).unwrap();
        assert_eq!(upright(&jpeg), None);
        let tiff = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let mut app1 = vec![0xff, 0xe1, 0, (2 + 6 + tiff.len()) as u8];
        app1.extend_from_slice(b"Exif\0\0");
        app1.extend_from_slice(tiff);
        jpeg.splice(2..2, app1);
        let up = upright(&jpeg).unwrap();
        assert_eq!(profile(Format::Jpeg, &up, Space::Rgb), Some(icc));
        let (px, w, h) = decode(Format::Jpeg, &up).unwrap();
        assert_eq!((w, h), (16, 32));
        assert!(px[0] > 200 && px[2] < 50, "{:?}", &px[..4]);
        let last = px.len() - 4;
        assert!(px[last] < 50 && px[last + 2] > 200, "{:?}", &px[last..]);
    }
}
