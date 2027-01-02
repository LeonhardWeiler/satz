#![cfg_attr(
    feature = "worker",
    allow(dead_code, unused_imports, reason = "the worker exports only the io functions")
)]
mod color;
#[cfg(feature = "io")]
mod deflate;
mod display_list;
mod doc;
mod error;
#[cfg(test)]
mod examples;
#[cfg(feature = "io")]
mod fig;
mod geom;
mod hyph;
mod image;
#[cfg(feature = "io")]
mod import;
#[cfg(feature = "io")]
mod inks;
#[cfg(feature = "io")]
mod io;
mod layout;
mod linebreak;
mod lists;
#[cfg(feature = "io")]
mod pdf;
#[cfg(feature = "io")]
mod pdfx;
mod raster;
mod sheets;
mod style;
mod text;
mod variable;
mod wire;
#[cfg(feature = "io")]
mod zip;

pub use display_list::{Op, encode};
pub use doc::{Command, Doc, Snapshot};

use color::ColorMode;
use js_sys::{Uint8Array, Uint32Array};
use lists::Lists;
use serde::{Deserialize, Serialize};
use std::rc::Rc;
use wasm_bindgen::prelude::*;

fn js<T: Serialize + ?Sized>(v: &T) -> Result<JsValue, JsValue> {
    Ok(v.serialize(&serde_wasm_bindgen::Serializer::json_compatible())?)
}

impl From<error::Error> for JsValue {
    fn from(e: error::Error) -> JsValue {
        let out = js_sys::Error::new(&e.to_string());
        if let Ok(cause) = js(&e) {
            out.set_cause(&cause);
        }
        out.into()
    }
}

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"import type { Changes, Color, ColorMode, Command, ImageInfo, Lang, Process, Run, Scope, Typeface, Version } from "../types";"#;

#[cfg(not(feature = "worker"))]
#[wasm_bindgen]
#[derive(Default)]
pub struct Engine {
    doc: Doc,
    lists: Lists,
    sent: Option<Rc<Snapshot>>,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
fn start() {
    console_error_panic_hook::set_once();
}

#[cfg(not(feature = "worker"))]
#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Engine {
        Engine::default()
    }

    fn settled(&self) -> &Doc {
        self.doc.settle_pages(None).expect("a loaded document lays out");
        &self.doc
    }

    fn settled_mut(&mut self) -> &mut Doc {
        self.doc.settle_pages(None).expect("a loaded document lays out");
        &mut self.doc
    }

    pub fn settle(&mut self, ms: Option<f64>) -> Result<bool, JsValue> {
        Ok(self.doc.settle_pages(ms)?)
    }

    pub fn trap(&mut self) {
        panic!("trap");
    }

    pub fn sample() -> Engine {
        Engine { doc: Doc::sample(), ..Engine::default() }
    }

    pub fn open(bytes: &[u8]) -> Result<Engine, JsValue> {
        Ok(Engine { doc: Doc::open(bytes, &[])?, ..Engine::default() })
    }

    pub fn blank(w: f64, h: f64, pages: usize, facing: bool) -> Engine {
        Engine { doc: Doc::blank(w, h, pages, facing, ColorMode::Cmyk), ..Engine::default() }
    }

    pub fn apply(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Command")] cmd: JsValue,
    ) -> Result<Vec<String>, JsValue> {
        let cmd: Command = serde_wasm_bindgen::from_value(cmd)?;
        Ok(self.settled_mut().apply(cmd)?)
    }

    pub fn notes(&self) -> Vec<String> {
        self.doc.notes()
    }

    pub fn snapshot(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(&*self.doc.snapshot())?)
    }

    #[wasm_bindgen(unchecked_return_type = "Changes")]
    pub fn changes(&mut self) -> Result<JsValue, JsError> {
        let snap = self.doc.snapshot();
        let old = self.sent.replace(snap.clone());
        let out = doc::changes(old.as_deref(), &snap)?;
        Ok(js_sys::JSON::parse(&serde_json::to_string(&out)?)
            .map_err(serde_wasm_bindgen::Error::from)?)
    }

    #[wasm_bindgen(js_name = frameRange)]
    pub fn frame_range(&self, id: &str) -> Result<Vec<usize>, JsValue> {
        Ok(self.settled().frame_range(id)?.to_vec())
    }

    pub fn hit(&self, page: &str, x: f64, y: f64, tolerance: f64) -> Vec<String> {
        self.doc.hit(page, x, y, tolerance)
    }

    #[wasm_bindgen(js_name = masterHit)]
    pub fn master_hit(&self, page: &str, x: f64, y: f64, tolerance: f64) -> Option<String> {
        self.doc.master_hit(page, x, y, tolerance)
    }

    #[wasm_bindgen(js_name = displayList)]
    pub fn display_list(&mut self, page: &str) -> Uint32Array {
        Uint32Array::from(&self.lists.drawn(&self.doc, page).1[..])
    }

    #[wasm_bindgen(js_name = listVersion)]
    pub fn list_version(&mut self, page: &str) -> u32 {
        self.lists.drawn(&self.doc, page).0
    }

    pub fn plate(&mut self, page: &str, k: bool) -> Uint32Array {
        Uint32Array::from(self.lists.plate(&self.doc, page, k))
    }

    #[wasm_bindgen(js_name = imageSource)]
    pub fn image_source(&self, id: u32) -> Vec<f64> {
        image::source(id).map_or(Vec::new(), |(source, f)| {
            [f64::from(source)].into_iter().chain(f.map(f64::from)).collect()
        })
    }

    pub fn separation(&self) -> Vec<u8> {
        let rgba: Vec<u8> = grid(33, 3).chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        let cmyk = color::separate_pixels(&rgba);
        let cmy = cmyk.chunks(4).flat_map(|p| [p[0], p[1], p[2], 255]);
        let k = cmyk.chunks(4).flat_map(|p| [p[3], p[3], p[3], 255]);
        cmy.chain(k).collect()
    }

    pub fn lut(&self) -> Vec<u8> {
        color::preview_pixels(&grid(17, 4))
            .chunks(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect()
    }

    pub fn caret(&self, id: &str, index: u32) -> Result<Vec<f64>, JsValue> {
        Ok(self.settled().caret(id, index as usize)?.to_vec())
    }

    pub fn turn(&self, id: &str) -> Result<Vec<f32>, JsValue> {
        Ok(self.settled().turn_of(id)?.to_vec())
    }

    #[wasm_bindgen(js_name = pathOf)]
    pub fn path_of(&self, id: &str) -> Result<Vec<f32>, JsValue> {
        Ok(self.settled().path_of(id)?)
    }

    #[wasm_bindgen(js_name = canThread)]
    pub fn can_thread(&self, from: &str, to: &str) -> bool {
        self.settled().threadable(from, to).is_ok()
    }

    #[wasm_bindgen(js_name = textFrame)]
    pub fn text_frame(&self, id: &str, index: u32) -> Result<String, JsValue> {
        Ok(self.settled().text_frame(id, index as usize)?)
    }

    #[wasm_bindgen(js_name = textIndex)]
    pub fn text_index(&self, id: &str, x: f64, y: f64) -> Result<u32, JsValue> {
        let i = self.settled().text_index(id, x, y)?;
        Ok(i as u32)
    }

    #[wasm_bindgen(js_name = textLine)]
    pub fn text_line(&self, id: &str, index: u32) -> Result<Vec<u32>, JsValue> {
        let l = self.settled().text_line(id, index as usize);
        Ok(l?.map(|i| i as u32).to_vec())
    }

    #[wasm_bindgen(js_name = textOverlay)]
    pub fn text_overlay(
        &mut self,
        id: &str,
        anchor: u32,
        focus: u32,
        caret_width: f32,
        page: &str,
    ) -> Result<Uint32Array, JsValue> {
        let ops =
            self.settled().text_overlay(id, anchor as usize, focus as usize, caret_width, page)?;
        Ok(Uint32Array::from(&encode(&ops)[..]))
    }

    pub fn printed(&self, page: &str) -> Option<u64> {
        self.settled().printed(page)
    }

    pub fn png(&self, page: &str, ppi: f32) -> Option<Vec<u8>> {
        self.settled().png(page, ppi)
    }

    #[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen exports take owned arguments")]
    pub fn print(&self, pages: Vec<String>) -> Vec<u8> {
        self.settled().job(&pages).pack()
    }

    #[wasm_bindgen(js_name = packageFiles)]
    pub fn package_files(&self, title: &str) -> Vec<Uint8Array> {
        let (names, data): (Vec<_>, Vec<_>) =
            self.settled().package_files(title).into_iter().unzip();
        let names = serde_json::to_vec(&names).unwrap();
        [names].iter().chain(&data).map(|b| Uint8Array::from(&b[..])).collect()
    }

    #[wasm_bindgen(js_name = buildFile)]
    #[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen exports take owned arguments")]
    pub fn build_file(name: &str, parts: Vec<Uint8Array>) -> Result<Vec<u8>, JsValue> {
        Ok(sheets::build_file(name, parts.iter().map(Uint8Array::to_vec).collect())?)
    }

    #[wasm_bindgen(js_name = profileKey)]
    pub fn profile_key(&self) -> String {
        color::profile_key()
    }

    pub fn profile(&self) -> Option<Vec<u8>> {
        color::custom_profile()
    }

    #[wasm_bindgen(js_name = setProfile)]
    pub fn set_profile(&mut self, icc: Option<Vec<u8>>) -> Result<(), JsValue> {
        Ok(self.settled_mut().set_profile(icc)?)
    }

    #[wasm_bindgen(js_name = setToday)]
    pub fn set_today(&mut self, y: u32, m: u32, d: u32) -> Result<(), JsValue> {
        Ok(self.settled_mut().set_today(y, m, d)?)
    }

    pub fn save(&self) -> Vec<u8> {
        self.settled().save()
    }

    pub fn clip(&self) -> Vec<u8> {
        self.settled().clip_out()
    }

    #[wasm_bindgen(js_name = copyText, unchecked_return_type = "Run[]")]
    pub fn copy_text(&self, id: &str, a: u32, b: u32) -> Result<JsValue, JsValue> {
        js(&self.settled().copy_text(id, [a, b].map(|i| i as usize))?)
    }

    #[wasm_bindgen(js_name = takeClip)]
    pub fn take_clip(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        Ok(self.settled_mut().take_clip(bytes)?)
    }

    pub fn load(&mut self, bytes: &[u8], updates: Vec<Uint8Array>) -> Result<(), JsValue> {
        let updates: Vec<Vec<u8>> = updates.into_iter().map(|u| u.to_vec()).collect();
        let doc = Doc::open(bytes, &updates)?;
        doc.retain_images()?;
        self.doc = doc;
        Ok(())
    }

    pub fn merge(&mut self, bytes: &[u8], updates: Vec<Uint8Array>) -> Result<bool, JsValue> {
        let updates: Vec<Vec<u8>> = updates.into_iter().map(|u| u.to_vec()).collect();
        let own = self.settled_mut().merge(bytes, &updates)?;
        self.settled().retain_images()?;
        Ok(own)
    }

    #[wasm_bindgen(unchecked_return_type = "Version[]")]
    pub fn versions(&self) -> Result<JsValue, JsValue> {
        js(&self.settled().versions())
    }

    #[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen exports take owned arguments")]
    pub fn preview(&mut self, peer: Option<String>, counter: i32) -> Result<(), JsValue> {
        let v = peer.as_deref().map(|p| (p, counter));
        Ok(self.settled_mut().preview(v)?)
    }

    #[wasm_bindgen(js_name = versionVector)]
    pub fn version_vector(&self) -> Vec<u8> {
        self.settled().version_vector()
    }

    pub fn updates(&self, since: &[u8]) -> Vec<u8> {
        self.settled().updates(since)
    }

    pub fn sync(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        self.settled_mut().sync(bytes)?;
        Ok(self.settled().retain_images()?)
    }

    #[wasm_bindgen(js_name = goLive)]
    pub fn go_live(&mut self, known: &[u8]) {
        self.settled_mut().go_live(known);
    }

    pub fn shared(&self) -> Vec<u8> {
        self.doc.shared()
    }

    pub fn share(&mut self, all: bool) -> Option<Vec<u8>> {
        self.settled_mut().share(all)
    }

    pub fn receive(&mut self, updates: Vec<Uint8Array>) -> Result<(), JsValue> {
        let updates: Vec<Vec<u8>> = updates.into_iter().map(|u| u.to_vec()).collect();
        self.settled_mut().receive(&updates)?;
        Ok(self.settled().retain_images()?)
    }

    pub fn version(&self) -> String {
        self.doc.version()
    }

    pub fn font(&self, id: u32) -> Uint8Array {
        Uint8Array::from(&text::font_bytes(id)[..])
    }

    pub fn glyph(&self, font: u32, glyph: u16) -> Vec<f32> {
        text::outline(font, 1.0, &[glyph], &[0.0, 0.0])
    }

    pub fn extent(&self, font: u32, glyph: u16) -> Vec<f32> {
        text::extent(font, glyph).to_vec()
    }

    pub fn unite(&self, path: &[f32]) -> Vec<f32> {
        doc::unite(path)
    }

    #[wasm_bindgen(unchecked_return_type = "[number, number[]]")]
    #[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen exports take owned arguments")]
    pub fn characters(&self, hash: Option<String>) -> Result<JsValue, JsValue> {
        js(&text::characters(hash.as_deref()))
    }

    #[wasm_bindgen(js_name = addFont, unchecked_return_type = "Typeface")]
    pub fn add_font(&mut self, bytes: &[u8]) -> Result<JsValue, JsValue> {
        js(&self.settled_mut().add_font(bytes)?)
    }

    #[wasm_bindgen(js_name = removeFont)]
    pub fn remove_font(&mut self, hash: &str) -> Result<(), JsValue> {
        Ok(self.settled_mut().remove_font(hash)?)
    }

    #[wasm_bindgen(js_name = addPatterns)]
    pub fn add_patterns(&mut self, lang: &str, bytes: &[u8]) -> Result<(), JsValue> {
        Ok(self.doc.add_patterns(lang, bytes)?)
    }

    #[wasm_bindgen(js_name = wantedPatterns, unchecked_return_type = "Lang[]")]
    pub fn wanted_patterns(&self) -> Vec<String> {
        hyph::wanted().into_iter().map(String::from).collect()
    }

    #[wasm_bindgen(js_name = fontsAdded)]
    pub fn fonts_added(&self) -> usize {
        text::fonts_added()
    }

    #[wasm_bindgen(js_name = fontsBundled)]
    pub fn fonts_bundled(&self) -> usize {
        text::BUNDLED
    }

    #[wasm_bindgen(js_name = addImage, unchecked_return_type = "ImageInfo")]
    pub fn add_image(&mut self, bytes: &[u8], link: Option<String>) -> Result<JsValue, JsValue> {
        js(&self.settled_mut().add_image(bytes, link)?)
    }

    #[wasm_bindgen(js_name = registerImage, unchecked_return_type = "ImageInfo")]
    pub fn register_image(&mut self, bytes: &[u8]) -> Result<JsValue, JsValue> {
        js(&self.settled_mut().register_image(bytes)?)
    }

    pub fn image(&self, id: u32) -> Uint8Array {
        Uint8Array::from(&image::bytes(id)[..])
    }

    #[wasm_bindgen(js_name = imageFile)]
    pub fn image_file(&self, hash: &str) -> Option<Uint8Array> {
        image::id(hash).map(|id| self.image(id))
    }
}

fn grid(n: usize, dims: u32) -> Vec<u8> {
    let v = move |i: usize| ((i * 255 + (n - 1) / 2) / (n - 1)) as u8;
    (0..n.pow(dims)).flat_map(|i| (0..dims).map(move |d| v(i / n.pow(d) % n))).collect()
}

pub(crate) fn content_hash(bytes: &[u8]) -> String {
    let hash = bytes
        .iter()
        .fold(0xcbf29ce484222325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3));
    format!("{hash:016x}")
}

#[wasm_bindgen(unchecked_return_type = "Typeface")]
pub fn typeface(bytes: &[u8]) -> Result<JsValue, JsValue> {
    js(&text::typeface(bytes)?)
}

#[cfg(feature = "io")]
#[wasm_bindgen(js_name = putFont)]
pub fn put_font(id: usize, bytes: &[u8]) -> Result<(), JsValue> {
    Ok(text::put_font(id, bytes)?)
}

#[cfg(feature = "io")]
#[wasm_bindgen(js_name = registerImage)]
pub fn register_image(bytes: &[u8]) -> Result<(), JsValue> {
    image::register(bytes.to_vec().into())?;
    Ok(())
}

#[cfg(feature = "io")]
#[wasm_bindgen(js_name = retainImages)]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen exports take owned arguments")]
pub fn retain_images(keep: Vec<String>) {
    image::retain(&keep);
}

#[cfg(feature = "io")]
#[wasm_bindgen(js_name = setProfile)]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen exports take owned arguments")]
pub fn use_profile(icc: Option<Vec<u8>>) {
    color::use_profile(icc.as_deref());
}

#[cfg(feature = "io")]
#[wasm_bindgen]
pub fn pdf(job: &[u8], title: &str, date: &str) -> Result<Vec<u8>, JsValue> {
    Ok(io::pdf(job, title, date)?)
}

#[cfg(feature = "io")]
#[wasm_bindgen(js_name = packageFile)]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen exports take owned arguments")]
pub fn package(
    job: &[u8],
    title: &str,
    date: &str,
    names: Vec<String>,
    data: Vec<Uint8Array>,
) -> Result<Vec<u8>, JsValue> {
    Ok(io::package(job, title, date, names, data.iter().map(Uint8Array::to_vec).collect())?)
}

#[cfg(feature = "io")]
#[wasm_bindgen(js_name = pagePng)]
pub fn page_png(job: &[u8], ppi: f32) -> Result<Option<Vec<u8>>, JsValue> {
    Ok(io::png(job, ppi)?)
}

#[cfg(feature = "io")]
#[wasm_bindgen]
pub fn inks(job: &[u8], ppi: f32) -> Result<Option<inks::Inks>, JsValue> {
    Ok(io::inks(job, ppi)?)
}

#[cfg(feature = "io")]
#[wasm_bindgen(js_name = importFile)]
pub fn import_file(bytes: &[u8], name: &str) -> Result<Vec<Uint8Array>, JsValue> {
    Ok(import::import(bytes, name)?.iter().map(|b| Uint8Array::from(&b[..])).collect())
}

#[cfg(feature = "io")]
#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen exports take owned arguments")]
pub fn zip(names: Vec<String>, data: Vec<Uint8Array>, date: &str) -> Vec<u8> {
    let files: Vec<_> = names.into_iter().zip(data.iter().map(Uint8Array::to_vec)).collect();
    zip::zip(&files, date)
}

#[wasm_bindgen]
pub fn prefix(name: &str) -> String {
    doc::prefix(name)
}

#[wasm_bindgen]
pub fn preview(c: f32, m: f32, y: f32, k: f32) -> u32 {
    let [r, g, b] = color::to_rgb([c, m, y, k]).map(|v| (v * 255.0).round() as u32);
    r << 16 | g << 8 | b
}

#[wasm_bindgen(js_name = toCmyk)]
pub fn to_cmyk(rgb: u32) -> Vec<f32> {
    color::separate(rgb).to_vec()
}

#[wasm_bindgen(unchecked_return_type = "Color")]
pub fn neutral(
    #[wasm_bindgen(unchecked_param_type = "\"black\" | \"white\" | \"gray\"")] name: &str,
    #[wasm_bindgen(unchecked_param_type = "ColorMode")] mode: JsValue,
) -> Result<JsValue, JsValue> {
    let mode = serde_wasm_bindgen::from_value(mode)?;
    let color = match name {
        "black" => color::Color::black(mode),
        "white" => color::Color::white(mode),
        _ => color::Color::gray(mode),
    };
    js(&color)
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Deserialize)]
pub(crate) struct Scope {
    swatches: Vec<color::Swatch>,
    collections: Vec<variable::Collection>,
    variables: Vec<variable::Variable>,
    modes: variable::Modes,
}

#[wasm_bindgen(unchecked_return_type = "Process")]
pub fn resolve(
    #[wasm_bindgen(unchecked_param_type = "Color")] color: JsValue,
    #[wasm_bindgen(unchecked_param_type = "Scope")] scope: JsValue,
) -> Result<JsValue, JsValue> {
    let color: color::Color = serde_wasm_bindgen::from_value(color)?;
    let s: Scope = serde_wasm_bindgen::from_value(scope)?;
    let palette = variable::Palette {
        swatches: s.swatches,
        collections: s.collections,
        variables: s.variables,
        text_styles: Vec::new(),
    };
    let scope = variable::Scope { palette: &palette, modes: &s.modes };
    js(&color.resolve(&scope))
}

#[cfg(test)]
fn fixture(path: &str, data: &[u8]) {
    let path = format!("{}/../web/src/{path}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("SATZ_WRITE_FIXTURES").is_some() {
        std::fs::write(&path, data).unwrap();
    }
    assert!(
        std::fs::read(&path).is_ok_and(|f| f == data),
        "{path} is stale; SATZ_WRITE_FIXTURES=1 cargo test fixture writes it"
    );
}
