#![deny(
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

use crate::color::{Color, byte};
use crate::display_list::{CLOSE, CUBIC, LINE, MOVE};
use crate::doc::path_of;
use crate::geom::bounds;
use crate::import::{Lost, gradient, quad, rgba, then};
use crate::sheets::{Item, Shape, Sheet};
use crate::style::{Blend, Fill, FillKind, FillStop};
use kurbo::{Affine, Rect, Shape as _};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fmt::Write;

use crate::error::{Error, Res};
type Files = Vec<(String, Vec<u8>)>;

fn unzip(z: &[u8]) -> Res<Files> {
    let le = |i: usize, n: usize| {
        z.get(i..i + n)
            .map(|b| b.iter().rev().fold(0, |v, &x| v << 8 | usize::from(x)))
            .ok_or(Error::NotFigma)
    };
    let u16_at = |i| le(i, 2);
    let u32_at = |i| le(i, 4);
    let end = (0..z.len().saturating_sub(21))
        .rev()
        .find(|&i| z.get(i..i + 4) == Some(b"PK\x05\x06"))
        .ok_or(Error::NotFigma)?;
    let mut at = u32_at(end + 16)?;
    let mut out = Vec::new();
    for _ in 0..u16_at(end + 10)? {
        let (method, size, name_len) = (u16_at(at + 10)?, u32_at(at + 20)?, u16_at(at + 28)?);
        let name =
            String::from_utf8_lossy(z.get(at + 46..at + 46 + name_len).ok_or(Error::NotFigma)?)
                .into_owned();
        let local = u32_at(at + 42)?;
        let start = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
        let data = z.get(start..start + size).ok_or(Error::NotFigma)?;
        out.push((
            name,
            match method {
                0 => data.to_vec(),
                8 => crate::deflate::inflate(data).map_err(|_| Error::NotFigma)?,
                _ => return Err(Error::NotFigma),
            },
        ));
        at += 46 + name_len + u16_at(at + 30)? + u16_at(at + 32)?;
    }
    Ok(out)
}

struct Kiwi<'a> {
    b: &'a [u8],
    at: usize,
}

impl Kiwi<'_> {
    fn byte(&mut self) -> Res<u8> {
        let b = *self.b.get(self.at).ok_or(Error::NotFigma)?;
        self.at += 1;
        Ok(b)
    }

    fn uint(&mut self) -> Res<u64> {
        let mut v = 0;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            v |= u64::from(b & 127) << shift;
            if b < 128 {
                break;
            }
        }
        Ok(v)
    }

    fn int(&mut self) -> Res<i64> {
        let v = self.uint()?;
        Ok(if v & 1 == 1 { !(v >> 1) as i64 } else { (v >> 1) as i64 })
    }

    fn float(&mut self) -> Res<f32> {
        let b = self.byte()?;
        if b == 0 {
            return Ok(0.0);
        }
        let bits = u32::from_le_bytes([b, self.byte()?, self.byte()?, self.byte()?]);
        Ok(f32::from_bits(bits.rotate_left(23)))
    }

    fn string(&mut self) -> Res<String> {
        let rest = self.b.get(self.at..).unwrap_or_default();
        let end = rest.iter().position(|&c| c == 0).ok_or(Error::NotFigma)?;
        let s = String::from_utf8_lossy(rest.split_at(end).0).into_owned();
        self.at += end + 1;
        Ok(s)
    }
}

struct Field {
    name: String,
    ty: i64,
    array: bool,
    id: u64,
}

struct Type {
    name: String,
    kind: u8,
    fields: Vec<Field>,
}

fn schema(b: &[u8]) -> Res<Vec<Type>> {
    let mut k = Kiwi { b, at: 0 };
    (0..k.uint()?)
        .map(|_| {
            let (name, kind) = (k.string()?, k.byte()?);
            let fields = (0..k.uint()?)
                .map(|_| {
                    Ok(Field {
                        name: k.string()?,
                        ty: k.int()?,
                        array: k.byte()? > 0,
                        id: k.uint()?,
                    })
                })
                .collect::<Res<_>>()?;
            Ok(Type { name, kind, fields })
        })
        .collect()
}

fn value(k: &mut Kiwi, types: &[Type], ty: i64, array: bool) -> Res<Value> {
    if array {
        let n = k.uint()?;
        if n > k.b.len().saturating_sub(k.at) as u64 {
            return Err(Error::NotFigma);
        }
        if ty == -2 {
            let end = k.at.checked_add(n as usize).ok_or(Error::NotFigma)?;
            let bytes = k.b.get(k.at..end).ok_or(Error::NotFigma)?;
            k.at = end;
            return Ok(Value::Array(bytes.iter().map(|&b| b.into()).collect()));
        }
        return (0..n).map(|_| value(k, types, ty, false)).collect();
    }
    Ok(match ty {
        -1 => Value::Bool(k.byte()? > 0),
        -2 => k.byte()?.into(),
        -3 | -7 => k.int()?.into(),
        -4 | -8 => k.uint()?.into(),
        -5 => serde_json::Number::from_f64(k.float()?.into()).map_or(Value::Null, Value::Number),
        -6 => k.string()?.into(),
        _ => {
            let t = types
                .get(usize::try_from(ty).map_err(|_| Error::NotFigma)?)
                .ok_or(Error::NotFigma)?;
            match t.kind {
                0 => {
                    let v = k.uint()?;
                    t.fields
                        .iter()
                        .find(|f| f.id == v)
                        .map_or(Value::Null, |f| f.name.clone().into())
                }
                1 => {
                    let mut m = Map::new();
                    for f in &t.fields {
                        m.insert(f.name.clone(), value(k, types, f.ty, f.array)?);
                    }
                    Value::Object(m)
                }
                _ => {
                    let mut m = Map::new();
                    loop {
                        let id = k.uint()?;
                        if id == 0 {
                            break;
                        }
                        let f = t.fields.iter().find(|f| f.id == id).ok_or(Error::NotFigma)?;
                        m.insert(f.name.clone(), value(k, types, f.ty, f.array)?);
                    }
                    Value::Object(m)
                }
            }
        }
    })
}

fn segments(b: &[u8]) -> Res<Vec<Vec<u8>>> {
    let mut at = 12;
    let mut out = Vec::new();
    while let Some(len) = b.get(at..at + 4) {
        let n = len.iter().rev().fold(0, |v, &x| v << 8 | usize::from(x));
        let data = b.get(at + 4..at + 4 + n).ok_or(Error::NotFigma)?;
        out.push(if data.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
            let mut d =
                ruzstd::decoding::StreamingDecoder::new(data).map_err(|_| Error::NotFigma)?;
            let mut v = Vec::new();
            std::io::Read::read_to_end(&mut d, &mut v).map_err(|_| Error::NotFigma)?;
            v
        } else {
            crate::deflate::inflate(data).map_err(|_| Error::NotFigma)?
        });
        at += 4 + n;
    }
    Ok(out)
}

fn read(bytes: &[u8]) -> Res<(Value, Files)> {
    let (canvas, images) = if bytes.starts_with(b"PK") {
        let mut files = unzip(bytes)?;
        let i = files.iter().position(|f| f.0 == "canvas.fig").ok_or(Error::NotFigma)?;
        let canvas = files.swap_remove(i).1;
        let images = files
            .into_iter()
            .filter_map(|(n, b)| Some((n.strip_prefix("images/")?.to_string(), b)))
            .collect();
        (canvas, images)
    } else {
        (bytes.to_vec(), vec![])
    };
    if !canvas.starts_with(b"fig-kiwi") {
        return Err(Error::NotFigma);
    }
    let [schema_bytes, data, ..] = &segments(&canvas)?[..] else {
        return Err(Error::NotFigma);
    };
    let types = schema(schema_bytes)?;
    let root = types.iter().position(|t| t.name == "Message").ok_or(Error::NotFigma)?;
    Ok((value(&mut Kiwi { b: data, at: 0 }, &types, root as i64, false)?, images))
}

const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn at<'a>(v: &'a Value, path: &str) -> &'a Value {
    v.pointer(path).unwrap_or(&Value::Null)
}

fn num(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}

fn affine(m: &Value) -> [f32; 6] {
    if m.is_null() {
        return IDENTITY;
    }
    ["m00", "m10", "m01", "m11", "m02", "m12"].map(|k| num(&m[k]))
}

fn inverse([a, b, c, d, e, f]: [f32; 6]) -> [f32; 6] {
    let det = a * d - b * c;
    if det == 0.0 {
        return IDENTITY;
    }
    [d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det]
}

fn bytes(v: &Value) -> Vec<u8> {
    v.as_array().map_or(vec![], |a| a.iter().map(|b| b.as_u64().unwrap_or(0) as u8).collect())
}

fn color(c: &Value, opacity: f32) -> Color {
    let ch = |k: &str, by: f32| byte(num(&c[k]).clamp(0.0, 1.0) * by);
    rgba([ch("r", 1.0), ch("g", 1.0), ch("b", 1.0), ch("a", opacity)])
}

fn blend(v: &Value) -> Blend {
    let words: Vec<String> = v.as_str().unwrap_or("").split('_').map(str::to_lowercase).collect();
    let name = words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i == 0 {
                w.clone()
            } else {
                let mut c = w.chars();
                c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
            }
        })
        .collect::<String>();
    serde_json::from_value(name.into()).unwrap_or(Blend::Normal)
}

struct Fig<'a> {
    blobs: Vec<Vec<u8>>,
    images: Files,
    kids: HashMap<String, Vec<&'a Value>>,
}

fn id(guid: &Value) -> String {
    format!("{}:{}", guid["sessionID"], guid["localID"])
}

impl Fig<'_> {
    fn path(&self, i: &Value, t: [f32; 6]) -> Vec<f32> {
        let Some(b) = i.as_u64().and_then(|i| self.blobs.get(i as usize)) else {
            return vec![];
        };
        let [a, bb, c, d, e, f] = t;
        let mut out = Vec::new();
        let (mut at, mut open) = (0, false);
        let pts = |n: usize, at: &mut usize| -> Option<Vec<[f32; 2]>> {
            let v = (0..n)
                .map(|k| {
                    let p = |o: usize| {
                        b.get(*at + o..*at + o + 4)
                            .and_then(|s| s.try_into().ok())
                            .map(f32::from_le_bytes)
                    };
                    let (x, y) = (p(k * 8)?, p(k * 8 + 4)?);
                    Some([a * x + c * y + e, bb * x + d * y + f])
                })
                .collect();
            *at += n * 8;
            v
        };
        while let Some(&cmd) = b.get(at) {
            at += 1;
            let Some(p) = pts([0, 1, 1, 2, 3].get(cmd as usize).copied().unwrap_or(0), &mut at)
            else {
                break;
            };
            match (cmd, p.as_slice()) {
                (0, _) if open => {
                    out.push(CLOSE);
                    open = false;
                }
                (0, _) => {}
                (1, [[x, y]]) => {
                    out.extend([MOVE, *x, *y]);
                    open = true;
                }
                (2, [[x, y]]) => out.extend([LINE, *x, *y]),
                (3, [p1, p2]) => quad(&mut out, *p1, *p2),
                (4, [[x1, y1], [x2, y2], [x3, y3]]) => {
                    out.extend([CUBIC, *x1, *y1, *x2, *y2, *x3, *y3]);
                }
                _ => break,
            }
        }
        out
    }

    fn paints(paints: &Value, size: [f32; 2], t: [f32; 6]) -> Vec<Fill> {
        let box_ = then(t, [size[0], 0.0, 0.0, size[1], 0.0, 0.0]);
        paints
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["visible"] != false)
            .filter_map(|p| {
                let opacity = p["opacity"].as_f64().unwrap_or(1.0) as f32;
                let stops = || {
                    p["stops"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|s| FillStop {
                            at: num(&s["position"]),
                            color: color(&s["color"], opacity),
                        })
                        .collect()
                };
                let to = |adjust| then(box_, then(inverse(affine(&p["transform"])), adjust));
                Some(match p["type"].as_str()? {
                    "SOLID" => Fill::solid(color(&p["color"], opacity)),
                    "GRADIENT_LINEAR" => {
                        gradient(FillKind::Linear, to([1.0, 0.0, 0.0, 1.0, 0.0, 0.5]), stops())
                    }
                    "GRADIENT_RADIAL" | "GRADIENT_DIAMOND" => {
                        gradient(FillKind::Radial, to([0.5, 0.0, 0.0, 0.5, 0.5, 0.5]), stops())
                    }
                    _ => return None,
                })
            })
            .collect()
    }

    fn text<'n>(
        &self,
        n: &'n Value,
        t: [f32; 6],
        lost: &mut Lost,
    ) -> Vec<(Vec<f32>, Option<&'n Value>)> {
        let text = &n["textData"];
        let list = |v: &'n Value, key| v[key].as_array().into_iter().flatten();
        let set = [&n["derivedTextData"], text]
            .into_iter()
            .find(|v| list(v, "glyphs").next().is_some())
            .unwrap_or(&Value::Null);
        let paints = |style: &Value| {
            let own = list(text, "styleOverrideTable").find(|s| s["styleID"] == *style)?;
            own.get("fillPaints")
        };
        let mut out: Vec<(Vec<f32>, Option<&Value>)> = vec![];
        let mut add = |path: Vec<f32>, own| match out.last_mut() {
            _ if path.is_empty() => {}
            Some((p, o)) if *o == own => p.extend(path),
            _ => out.push((path, own)),
        };
        for g in list(set, "glyphs") {
            let s = num(&g["fontSize"]);
            let at = [s, 0.0, 0.0, -s, num(at(g, "/position/x")), num(at(g, "/position/y"))];
            let char = g["firstCharacter"].as_u64().unwrap_or(0) as usize;
            add(
                self.path(&g["commandsBlob"], then(t, at)),
                text["characterStyleIDs"].get(char).and_then(paints),
            );
            if num(&g["rotation"]) != 0.0 {
                lost.insert("turned letters".into());
            }
            if list(g, "emojiCodePoints").next().is_some() {
                lost.insert("emoji".into());
            }
        }
        for d in list(set, "decorations") {
            for r in list(d, "rects") {
                let [x, y, w, h] = ["x", "y", "w", "h"].map(|k| num(&r[k]).into());
                let rect = Affine::new(t.map(f64::from))
                    * Rect::from_origin_size((x, y), (w, h)).to_path(0.1);
                add(path_of(&rect), paints(&d["styleID"]));
            }
        }
        let chars = text["characters"].as_str().unwrap_or("");
        if out.is_empty() && !chars.trim().is_empty() {
            lost.insert("text".into());
        }
        out
    }

    fn draw(&self, n: &Value, t: [f32; 6], opacity: f32, out: &mut Vec<Item>, lost: &mut Lost) {
        if n["visible"] == false {
            return;
        }
        let opacity = opacity * n["opacity"].as_f64().unwrap_or(1.0) as f32;
        let size = [num(at(n, "/size/x")), num(at(n, "/size/y"))];
        let fills = Self::paints(&n["fillPaints"], size, t);
        let mut shape = |path: Vec<f32>, fills: Vec<Fill>| {
            out.push(Item::Shape(Shape {
                path,
                fills,
                opacity,
                blend: blend(&n["blendMode"]),
                ..Shape::default()
            }));
        };
        for g in n["fillGeometry"].as_array().into_iter().flatten() {
            shape(self.path(&g["commandsBlob"], t), fills.clone());
        }
        for (path, own) in self.text(n, t, lost) {
            shape(path, own.map_or_else(|| fills.clone(), |p| Self::paints(p, size, t)));
        }
        let strokes = Self::paints(&n["strokePaints"], size, t);
        for g in n["strokeGeometry"].as_array().into_iter().flatten() {
            shape(self.path(&g["commandsBlob"], t), strokes.clone());
        }
        for p in n["fillPaints"].as_array().into_iter().flatten().filter(|p| p["visible"] != false)
        {
            let hash = bytes(at(p, "/image/hash")).iter().fold(String::new(), |mut s, b| {
                let _ = write!(s, "{b:02x}");
                s
            });
            let Some((_, image)) = self.images.iter().find(|i| i.0 == hash) else {
                continue;
            };
            let corners = [[0.0, 0.0], [size[0], 0.0], [0.0, size[1]], size]
                .map(|[x, y]| [t[0] * x + t[2] * y + t[4], t[1] * x + t[3] * y + t[5]]);
            let [x, y, w, h] = bounds(&corners.map(|[x, y]| [MOVE, x, y]).concat()).map(f64::from);
            let rect = Affine::new([w, 0.0, 0.0, h, x, y]);
            out.push(Item::Shape(crate::import::image(image.clone(), rect)));
        }
        let key = if n["type"] == "INSTANCE" && !self.kids.contains_key(&id(&n["guid"])) {
            id(at(n, "/symbolData/symbolID"))
        } else {
            id(&n["guid"])
        };
        for k in self.kids.get(&key).into_iter().flatten() {
            self.draw(k, then(t, affine(&k["transform"])), opacity, out, lost);
        }
    }
}

pub fn sheets(file: &[u8], lost: &mut Lost) -> Res<Vec<Sheet>> {
    let (msg, images) = read(file)?;
    drawn(&msg, images, lost)
}

fn drawn(msg: &Value, images: Files, lost: &mut Lost) -> Res<Vec<Sheet>> {
    let all = msg["nodeChanges"].as_array().ok_or(Error::NotFigma)?;
    let mut fig = Fig {
        blobs: msg["blobs"].as_array().into_iter().flatten().map(|b| bytes(&b["bytes"])).collect(),
        images,
        kids: HashMap::new(),
    };
    for n in all.iter().filter(|n| n["parentIndex"].is_object()) {
        fig.kids.entry(id(at(n, "/parentIndex/guid"))).or_default().push(n);
    }
    for k in fig.kids.values_mut() {
        k.sort_by(|a, b| {
            at(a, "/parentIndex/position").as_str().cmp(&at(b, "/parentIndex/position").as_str())
        });
    }
    let kids = |n: &Value| {
        fig.kids.get(&id(&n["guid"])).into_iter().flatten().filter(|n| n["visible"] != false)
    };
    let root = all.iter().find(|n| n["type"] == "DOCUMENT").ok_or(Error::NotFigma)?;
    let mut out = Vec::new();
    for canvas in
        kids(root).filter(|c| c["type"] == "CANVAS" && c["name"] != "Internal Only Canvas")
    {
        for n in kids(canvas).filter(|n| n["type"] == "FRAME") {
            let mut items = Vec::new();
            fig.draw(n, IDENTITY, 1.0, &mut items, lost);
            let name = n["name"].as_str().map(String::from);
            out.push(Sheet {
                name,
                width: num(at(n, "/size/x")).into(),
                height: num(at(n, "/size/y")).into(),
                items,
            });
        }
        let mut loose = |dx: f32, dy: f32| {
            let mut items = Vec::new();
            for n in kids(canvas).filter(|n| n["type"] != "FRAME") {
                fig.draw(
                    n,
                    then([1.0, 0.0, 0.0, 1.0, dx, dy], affine(&n["transform"])),
                    1.0,
                    &mut items,
                    lost,
                );
            }
            items
        };
        let paths = loose(0.0, 0.0)
            .into_iter()
            .filter_map(|i| match i {
                Item::Shape(s) if s.image.is_empty() => Some(s.path),
                _ => None,
            })
            .filter(|p| !p.is_empty());
        let Some([x, y, w, h]) = paths.map(|p| bounds(&p)).reduce(|[x, y, w, h], [a, b, c, d]| {
            let (l, t) = (x.min(a), y.min(b));
            [l, t, (x + w).max(a + c) - l, (y + h).max(b + d) - t]
        }) else {
            continue;
        };
        out.push(Sheet {
            name: canvas["name"].as_str().map(String::from),
            width: w.into(),
            height: h.into(),
            items: loose(-x, -y),
        });
    }
    Ok(out)
}

#[cfg(test)]
#[expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub(crate) fn renamed(fig: &[u8], from: &str, to: &str) -> Vec<u8> {
        let files = unzip(fig).unwrap();
        let canvas = &files.iter().find(|f| f.0 == "canvas.fig").unwrap().1;
        let n = u32::from_le_bytes(canvas[12..16].try_into().unwrap()) as usize;
        let mut schema = crate::deflate::inflate(&canvas[16..16 + n]).unwrap();
        let at = schema.windows(from.len()).position(|w| w == from.as_bytes()).unwrap();
        schema[at..at + to.len()].copy_from_slice(to.as_bytes());
        let packed = crate::deflate::deflate(&schema);
        [&canvas[..12], &(packed.len() as u32).to_le_bytes(), &packed, &canvas[16 + n..]].concat()
    }

    #[test]
    fn a_figma_file_imports_with_a_page_for_each_frame_and_its_text_as_outlines() {
        let bytes = crate::sheets::build_file(
            "structure.fig",
            crate::import::import(include_bytes!("../testdata/structure.fig"), "structure.fig")
                .unwrap()
                .split_off(1),
        )
        .unwrap();
        let d = crate::doc::Doc::load(&bytes).unwrap();
        let s = d.build_snapshot();
        let pages: Vec<_> =
            s.pages.iter().map(|p| (p.children[0].name.as_str(), p.width, p.height)).collect();
        assert_eq!(pages, [("Groups", 500.0, 500.0), ("Symbols and images", 500.0, 500.0)]);
        let crate::doc::Kind::Frame { children, .. } = &s.pages[1].children[0].kind else {
            panic!()
        };
        assert!(children.iter().any(|c| c.style.fills.iter().any(|f| f.kind == FillKind::Image)));
        assert!(children.len() > 15, "{}", children.len());
    }

    fn blob(cmds: &[(u8, &[f32])]) -> Value {
        let bytes: Vec<u8> = cmds
            .iter()
            .flat_map(|(c, p)| {
                [*c].into_iter().chain(p.iter().flat_map(|v| v.to_le_bytes())).collect::<Vec<_>>()
            })
            .collect();
        json!({ "bytes": bytes })
    }

    fn guid(i: u32) -> Value {
        json!({ "sessionID": 0, "localID": i })
    }

    fn under(i: u32, position: &str) -> Value {
        json!({ "guid": guid(i), "position": position })
    }

    fn solid(r: f32) -> Value {
        json!([{ "type": "SOLID", "color": { "r": r, "g": 0.0, "b": 0.0, "a": 1.0 } }])
    }

    fn page(nodes: Vec<Value>, blobs: &[Value]) -> (Vec<Sheet>, Vec<String>) {
        let mut all = vec![
            json!({ "guid": guid(0), "type": "DOCUMENT" }),
            json!({ "guid": guid(1), "type": "CANVAS", "parentIndex": under(0, "a") }),
            json!({
                "guid": guid(2), "type": "FRAME", "parentIndex": under(1, "a"),
                "size": { "x": 100.0, "y": 100.0 },
            }),
        ];
        all.extend(nodes);
        let mut lost = Lost::new();
        let msg = json!({ "nodeChanges": all, "blobs": blobs });
        (drawn(&msg, vec![], &mut lost).unwrap(), lost.into_iter().collect())
    }

    #[test]
    fn text_draws_its_glyphs_wherever_the_file_keeps_them_and_says_when_it_has_none() {
        let dot = blob(&[(1, &[0.0, 0.0]), (2, &[1.0, 0.0]), (2, &[1.0, 1.0]), (0, &[])]);
        let glyph = |i: u32| {
            json!({
                "commandsBlob": 0, "fontSize": 10.0, "firstCharacter": i,
                "position": { "x": f64::from(i) * 10.0, "y": 20.0 },
            })
        };
        let line = json!({ "x": 20.0, "y": 21.0, "w": 10.0, "h": 1.0 });
        let glyphs = json!({
            "glyphs": [glyph(0), glyph(1), glyph(2)],
            "decorations": [{ "styleID": 7, "rects": [line] }],
        });
        let words = json!({
            "characters": "abc", "characterStyleIDs": [0, 0, 7],
            "styleOverrideTable": [{ "styleID": 7, "fillPaints": solid(1.0) }],
        });
        let mut old = words.clone();
        old.as_object_mut().unwrap().extend(glyphs.as_object().unwrap().clone());
        let shown = |text: &Value, derived: &Value| {
            let node = json!({
                "guid": guid(3), "type": "TEXT", "parentIndex": under(2, "a"),
                "fillPaints": solid(0.0), "textData": text, "derivedTextData": derived,
            });
            let (sheets, lost) = page(vec![node], std::slice::from_ref(&dot));
            let shapes: Vec<_> = sheets[0]
                .items
                .iter()
                .map(|i| match i {
                    Item::Shape(s) => (bounds(&s.path), s.fills.clone()),
                    Item::Group(_) => panic!(),
                })
                .collect();
            (shapes, lost)
        };
        let red = |r| vec![Fill::solid(rgba([r, 0, 0, 255]))];
        let want = vec![([0.0, 10.0, 20.0, 10.0], red(0)), ([20.0, 10.0, 10.0, 12.0], red(255))];
        assert_eq!(shown(&words, &glyphs), (want.clone(), vec![]));
        assert_eq!(shown(&old, &Value::Null), (want, vec![]));
        assert_eq!(shown(&words, &Value::Null), (vec![], vec!["text".to_string()]));
        assert_eq!(shown(&json!({ "characters": " " }), &Value::Null), (vec![], vec![]));
    }
}
