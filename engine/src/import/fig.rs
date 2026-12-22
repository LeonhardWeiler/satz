use super::{
    Clip, Group, Item, Lost, Res, Shape, Tile, black, coeffs, gradient, image, luminance, moved,
    reach, resolved, rgba, scale,
};
use crate::color::{Color, byte};
use crate::doc::path_of;
use crate::error::Error;
use crate::fig::{Files, read};
use crate::sheets::Sheet;
use crate::style::{Blend, Effect, EffectKind, Fill, FillKind, FillStop};
use kurbo::{Affine, BezPath, Rect, RoundedRect, RoundedRectRadii, Shape as _};
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write;

const MAX_DEPTH: usize = 100;
const RASTER: u32 = 512;

type Guid = [u64; 2];

fn id(guid: &Value) -> Guid {
    ["sessionID", "localID"].map(|k| guid[k].as_u64().unwrap_or(u64::MAX))
}

fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> + use<'a> {
    v[key].as_array().into_iter().flatten()
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn part(v: &Value) -> f32 {
    v.as_f64().unwrap_or(1.0) as f32
}

fn point(v: &Value) -> (f64, f64) {
    (num(&v["x"]), num(&v["y"]))
}

fn affine(m: &Value) -> Affine {
    if m.is_null() {
        return Affine::IDENTITY;
    }
    Affine::new(["m00", "m10", "m01", "m11", "m02", "m12"].map(|k| num(&m[k])))
}

fn visible(v: &Value) -> bool {
    v["visible"] != false
}

fn color(c: &Value, opacity: f32) -> Color {
    let ch = |k: &str, by: f32| byte((num(&c[k]) as f32).clamp(0.0, 1.0) * by);
    rgba([ch("r", 1.0), ch("g", 1.0), ch("b", 1.0), ch("a", opacity)])
}

fn stops(p: &Value) -> Vec<FillStop> {
    list(p, "stops")
        .map(|s| FillStop {
            at: num(&s["position"]) as f32,
            color: color(&s["color"], part(&p["opacity"])),
        })
        .collect()
}

fn mixed(stops: &[(f64, [u8; 4])], at: f64) -> [u8; 4] {
    let after = stops.partition_point(|s| s.0 <= at);
    match (after.checked_sub(1).and_then(|i| stops.get(i)), stops.get(after)) {
        (Some(a), Some(b)) => {
            let f = (at - a.0) / (b.0 - a.0);
            let [mut out, to] = [a.1, b.1];
            for (o, t) in out.iter_mut().zip(to) {
                *o = (f64::from(*o) + (f64::from(t) - f64::from(*o)) * f).round() as u8;
            }
            out
        }
        (Some(s), None) | (None, Some(s)) => s.1,
        (None, None) => [0; 4],
    }
}

fn pixels(p: &Value) -> Option<Vec<u8>> {
    let t = affine(&p["transform"]);
    let colors: Vec<_> = list(p, "stops")
        .map(|s| {
            let Color::Rgb(c) = color(&s["color"], 1.0) else { return (0.0, [0; 4]) };
            (num(&s["position"]), c.to_be_bytes())
        })
        .collect();
    let at = |i: u32| (f64::from(i) + 0.5) / f64::from(RASTER);
    let angular = p["type"] == "GRADIENT_ANGULAR";
    let rgba: Vec<u8> = (0..RASTER)
        .flat_map(|y| (0..RASTER).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let v = t * kurbo::Point::new(at(x), at(y)) - kurbo::Point::new(0.5, 0.5);
            let place = if angular {
                v.y.atan2(v.x).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU
            } else {
                2.0 * (v.x.abs() + v.y.abs())
            };
            mixed(&colors, place)
        })
        .collect();
    crate::image::encode(&rgba, (RASTER, RASTER))
}

struct Tree<'a> {
    blobs: Vec<Vec<u8>>,
    images: Files,
    kids: HashMap<Guid, Vec<&'a Value>>,
}

impl<'a> Tree<'a> {
    fn kids(&self, of: Guid) -> impl Iterator<Item = &'a Value> + use<'a, '_> {
        self.kids.get(&of).into_iter().flatten().copied()
    }

    fn path(&self, g: &Value, t: Affine) -> BezPath {
        let mut out = BezPath::new();
        let blob = g["commandsBlob"].as_u64().and_then(|i| self.blobs.get(i as usize));
        let mut rest = blob.map_or(&[][..], Vec::as_slice);
        while let Some((&cmd, after)) = rest.split_first() {
            let points = after.as_chunks::<8>().0;
            let p = |i: usize| {
                let [a, b, c, d, e, f, g, h] = *points.get(i)?;
                let [x, y] = [[a, b, c, d], [e, f, g, h]].map(f32::from_le_bytes);
                Some(kurbo::Point::new(x.into(), y.into()))
            };
            let used = match (cmd, p(0), p(1), p(2)) {
                (0, ..) => {
                    if !matches!(out.elements().last(), None | Some(kurbo::PathEl::ClosePath)) {
                        out.close_path();
                    }
                    0
                }
                (1, Some(a), ..) => {
                    out.move_to(a);
                    1
                }
                _ if out.elements().is_empty() => break,
                (2, Some(a), ..) => {
                    out.line_to(a);
                    1
                }
                (3, Some(a), Some(b), _) => {
                    out.quad_to(a, b);
                    2
                }
                (4, Some(a), Some(b), Some(c)) => {
                    out.curve_to(a, b, c);
                    3
                }
                _ => break,
            };
            rest = after.get(8 * used..).unwrap_or(&[]);
        }
        let out = t * out;
        resolved(&out, g["windingRule"] == "ODD").unwrap_or(out)
    }
}

struct Change<'a> {
    path: Vec<Guid>,
    to: &'a Value,
    laid_out: bool,
}

#[derive(Default)]
struct Scope<'a> {
    changes: Vec<Change<'a>>,
    props: HashMap<Guid, &'a Value>,
}

fn key(n: &Value) -> Guid {
    id(if n["overrideKey"].is_object() { &n["overrideKey"] } else { &n["guid"] })
}

fn change(n: &mut Map<String, Value>, field: &str, to: &Value, laid_out: bool) {
    match (field, n.get_mut(field), to) {
        ("guidPath", ..) => {}
        ("textData", Some(Value::Object(old)), Value::Object(new)) if laid_out => {
            old.extend(new.clone());
        }
        ("componentPropAssignments", Some(Value::Array(old)), Value::Array(new)) => {
            old.extend(new.clone());
        }
        _ => {
            if field == "textData" && !laid_out {
                n.remove("derivedTextData");
            }
            n.insert(field.into(), to.clone());
        }
    }
}

impl Scope<'_> {
    fn applied<'n>(&self, n: &'n Value) -> Cow<'n, Value> {
        let key = key(n);
        let mut out = Cow::Borrowed(n);
        let mut set = |field: &str, to: &Value, laid_out| {
            if let (Value::Object(n), false) = (out.to_mut(), to.is_null()) {
                change(n, field, to, laid_out);
            }
        };
        for r in list(n, "componentPropRefs") {
            let Some(to) = self.props.get(&id(&r["defID"])) else { continue };
            match r["componentPropNodeField"].as_str() {
                Some("VISIBLE") => set("visible", &to["boolValue"], false),
                Some("TEXT_DATA") => set("textData", &to["textValue"], false),
                Some("OVERRIDDEN_SYMBOL_ID") => {
                    set("overriddenSymbolID", &to["guidValue"], false);
                }
                _ => {}
            }
        }
        for c in self.changes.iter().filter(|c| c.path == [key]) {
            for (field, to) in c.to.as_object().into_iter().flatten() {
                set(field, to, c.laid_out);
            }
        }
        out
    }

    fn inside<'n>(&self, n: &'n Value) -> Scope<'n>
    where
        Self: 'n,
    {
        let own = |v: &'n Value, field, laid_out| {
            list(v, field).map(move |to| Change {
                path: list(&to["guidPath"], "guids").map(id).collect(),
                to,
                laid_out,
            })
        };
        let key = key(n);
        let outer = self.changes.iter().filter_map(|c| match c.path.split_first() {
            Some((first, rest)) if *first == key && !rest.is_empty() => {
                Some(Change { path: rest.to_vec(), ..*c })
            }
            _ => None,
        });
        let props = list(n, "componentPropAssignments").map(|a| (id(&a["defID"]), &a["value"]));
        Scope {
            changes: own(&n["symbolData"], "symbolOverrides", false)
                .chain(own(n, "derivedSymbolData", true))
                .chain(outer)
                .collect(),
            props: props.chain(self.props.iter().map(|(k, v)| (*k, *v))).collect(),
        }
    }
}

struct Reader<'a> {
    tree: &'a Tree<'a>,
    lost: &'a mut Lost,
    open: Vec<Guid>,
}

impl Reader<'_> {
    fn blend(&mut self, v: &Value) -> Blend {
        let name = v["blendMode"].as_str().unwrap_or("NORMAL");
        if matches!(name, "NORMAL" | "PASS_THROUGH") {
            return Blend::Normal;
        }
        let mut upper = false;
        let camel: String = name
            .chars()
            .filter_map(|c| {
                let out = if upper { c } else { c.to_ascii_lowercase() };
                upper = c == '_';
                (!upper).then_some(out)
            })
            .collect();
        serde_json::from_value(camel.into()).unwrap_or_else(|_| {
            let name = name.to_lowercase().replace('_', "-");
            self.lost.insert(format!("the blend mode {name}"));
            Blend::Normal
        })
    }

    fn painted(&mut self, path: &BezPath, paints: &Value, unit: Affine) -> Vec<Item> {
        let mut out = vec![];
        if path.is_empty() {
            return out;
        }
        let shape = |fills, blend| {
            Item::Shape(Shape { path: path_of(path), fills, blend, ..Shape::default() })
        };
        let mut plain = vec![];
        for p in paints.as_array().into_iter().flatten().filter(|p| visible(p)) {
            let blend = self.blend(p);
            let to =
                |adjust| coeffs(unit * affine(&p["transform"]).inverse() * Affine::new(adjust));
            let kind = p["type"].as_str().unwrap_or("");
            let drawn = match kind {
                "SOLID" => Ok(Fill::solid(color(&p["color"], part(&p["opacity"])))),
                "GRADIENT_LINEAR" => {
                    Ok(gradient(FillKind::Linear, to([1.0, 0.0, 0.0, 1.0, 0.0, 0.5]), stops(p)))
                }
                "GRADIENT_RADIAL" => {
                    Ok(gradient(FillKind::Radial, to([0.5, 0.0, 0.0, 0.5, 0.5, 0.5]), stops(p)))
                }
                "GRADIENT_ANGULAR" | "GRADIENT_DIAMOND" => {
                    Err(pixels(p).map(|b| Item::Shape(image(b, unit))).into_iter().collect())
                }
                "IMAGE" => Err(self.image(p, unit, path.bounding_box())),
                _ => {
                    let name = kind.to_lowercase().replace('_', " ");
                    self.lost.insert(format!("{name} fills"));
                    continue;
                }
            };
            let mut next = vec![];
            match drawn {
                Ok(fill) if blend == Blend::Normal => {
                    plain.push(fill);
                    continue;
                }
                Ok(fill) => next.push(shape(vec![fill], blend)),
                Err(images) => {
                    let items = Clip::new(path.clone()).cut_all(images);
                    Group { items, opacity: part(&p["opacity"]), blend, ..Group::default() }
                        .finish(&mut next);
                }
            }
            if !plain.is_empty() {
                out.push(shape(std::mem::take(&mut plain), Blend::Normal));
            }
            out.append(&mut next);
        }
        if !plain.is_empty() {
            out.push(shape(plain, Blend::Normal));
        }
        out
    }

    fn image(&mut self, p: &Value, unit: Affine, area: Rect) -> Vec<Item> {
        let hash = list(&p["image"], "hash").fold(String::new(), |mut s, b| {
            let _ = write!(s, "{:02x}", b.as_u64().unwrap_or(0));
            s
        });
        let Some((_, bytes)) = self.tree.images.iter().find(|i| i.0 == hash) else {
            self.lost.insert("images missing from the file".into());
            return vec![];
        };
        let Ok((w, h)) = crate::image::size(bytes) else {
            self.lost.insert("GIF and WebP images".into());
            return vec![];
        };
        if ["paintFilter", "filterColorAdjust"]
            .iter()
            .any(|k| p[k].as_object().into_iter().flatten().any(|(_, v)| num(v) != 0.0))
        {
            self.lost.insert("image adjustments".into());
        }
        let [w, h] = [("originalImageWidth", w), ("originalImageHeight", h)]
            .map(|(k, v)| p[k].as_f64().filter(|v| *v > 0.0).unwrap_or(v.into()));
        let turn = (num(&p["rotation"]) / 90.0).round();
        let [iw, ih] = if turn % 2.0 == 0.0 { [w, h] } else { [h, w] };
        let [a, b, c, d, e, f] = unit.as_coeffs();
        let [bw, bh] = [a.hypot(b), c.hypot(d)];
        if bw == 0.0 || bh == 0.0 {
            return vec![];
        }
        let t = Affine::new([a / bw, b / bw, c / bh, d / bh, e, f]);
        let placed = |(cx, cy): (f64, f64), s: f64| {
            t * Affine::translate((cx, cy))
                * Affine::rotate(turn * std::f64::consts::FRAC_PI_2)
                * Affine::scale_non_uniform(w * s, h * s)
                * Affine::translate((-0.5, -0.5))
        };
        let middle = (bw / 2.0, bh / 2.0);
        let at = match p["imageScaleMode"].as_str() {
            Some("FILL") => placed(middle, (bw / iw).max(bh / ih)),
            Some("FIT") => placed(middle, (bw / iw).min(bh / ih)),
            Some("TILE") => {
                let s = p["scale"].as_f64().filter(|s| *s > 0.0).unwrap_or(1.0);
                let step = [iw * s, ih * s];
                let one = image(bytes.clone(), placed((step[0] / 2.0, step[1] / 2.0), s));
                let cell = Rect::new(0.0, 0.0, step[0], step[1]);
                return Tile { items: vec![Item::Shape(one)], cell, step, t }
                    .repeat(area, self.lost);
            }
            _ => unit * affine(&p["transform"]).inverse(),
        };
        vec![Item::Shape(image(bytes.clone(), at))]
    }

    fn text<'n>(&mut self, n: &'n Value, t: Affine) -> Vec<(BezPath, &'n Value)> {
        let text = &n["textData"];
        let set = [&n["derivedTextData"], text]
            .into_iter()
            .find(|v| list(v, "glyphs").next().is_some())
            .unwrap_or(&Value::Null);
        let paints = |style: &Value| {
            list(text, "styleOverrideTable")
                .find(|s| s["styleID"] == *style)
                .and_then(|s| s.get("fillPaints"))
                .unwrap_or(&n["fillPaints"])
        };
        let mut out: Vec<(BezPath, &Value)> = vec![];
        let mut add = |path: BezPath, own| match out.last_mut() {
            _ if path.is_empty() => {}
            Some((p, o)) if *o == own => p.extend(path),
            _ => out.push((path, own)),
        };
        for g in list(set, "glyphs") {
            let s = num(&g["fontSize"]);
            let (x, y) = point(&g["position"]);
            let char = g["firstCharacter"].as_u64().unwrap_or(0) as usize;
            let style = text["characterStyleIDs"].get(char).unwrap_or(&Value::Null);
            add(self.tree.path(g, t * Affine::new([s, 0.0, 0.0, -s, x, y])), paints(style));
            if num(&g["rotation"]) != 0.0 {
                self.lost.insert("turned letters".into());
            }
            if list(g, "emojiCodePoints").next().is_some() {
                self.lost.insert("emoji".into());
            }
        }
        for d in list(set, "decorations") {
            for r in list(d, "rects") {
                let rect = Rect::from_origin_size(point(r), (num(&r["w"]), num(&r["h"])));
                add(t * rect.to_path(0.1), paints(&d["styleID"]));
            }
        }
        let chars = text["characters"].as_str().unwrap_or("");
        if out.is_empty() && !chars.trim().is_empty() {
            self.lost.insert("text".into());
        }
        out
    }

    fn effects(&mut self, n: &Value, t: Affine, top: bool) -> Vec<Effect> {
        let mut out = vec![];
        for e in list(n, "effects").filter(|e| visible(e)) {
            let radius = num(&e["radius"]) as f32 * scale(t);
            let lost = match e["type"].as_str().unwrap_or("") {
                "DROP_SHADOW" if top => continue,
                "DROP_SHADOW" => {
                    let [a, b, c, d, ..] = t.as_coeffs();
                    let (x, y) = point(&e["offset"]);
                    out.push(Effect {
                        kind: EffectKind::DropShadow,
                        x: (a * x + c * y) as f32,
                        y: (b * x + d * y) as f32,
                        radius,
                        color: color(&e["color"], 1.0),
                        ..Effect::default()
                    });
                    if num(&e["spread"]) == 0.0 {
                        continue;
                    }
                    "the spread of shadows"
                }
                "FOREGROUND_BLUR" if e["blurOpType"] == "PROGRESSIVE" => "progressive blurs",
                "FOREGROUND_BLUR" => {
                    out.push(Effect {
                        kind: EffectKind::Blur,
                        x: 0.0,
                        y: 0.0,
                        radius,
                        ..Effect::default()
                    });
                    continue;
                }
                "INNER_SHADOW" => "inner shadows",
                "BACKGROUND_BLUR" => "background blurs",
                "GRAIN" | "NOISE" => "noise",
                "GLASS" => "glass",
                _ => "special effects",
            };
            self.lost.insert(lost.into());
        }
        out
    }

    fn draw(&mut self, n: &Value, t: Affine, scope: &Scope, top: bool) -> Vec<Item> {
        if !visible(n) {
            return vec![];
        }
        let (w, h) = point(&n["size"]);
        let unit = t * Affine::scale_non_uniform(w, h);
        let mut items = vec![];
        for g in list(n, "fillGeometry") {
            items.extend(self.painted(&self.tree.path(g, t), &n["fillPaints"], unit));
        }
        for (path, paints) in self.text(n, t) {
            items.extend(self.painted(&path, paints, unit));
        }
        for g in list(n, "strokeGeometry") {
            items.extend(self.painted(&self.tree.path(g, t), &n["strokePaints"], unit));
        }
        if n["type"] != "BOOLEAN_OPERATION" {
            let kids = self.children(n, t, scope);
            let clip = Clip::new(self.outline(n, t));
            let clips = matches!(n["type"].as_str(), Some("FRAME" | "SYMBOL" | "INSTANCE"))
                && n["frameMaskDisabled"] != true
                && n["resizeToFit"] != true
                && !(top && clip.rect.is_some());
            items.extend(if clips { clip.cut_all(kids) } else { kids });
        }
        let effects = self.effects(n, t, top);
        let blend = self.blend(n);
        let mut out = vec![];
        Group { items, opacity: part(&n["opacity"]), blend, effects, mask: None }.finish(&mut out);
        out
    }

    fn outline(&self, n: &Value, t: Affine) -> BezPath {
        let path: BezPath =
            list(n, "fillGeometry").flat_map(|g| self.tree.path(g, t).into_iter()).collect();
        if !path.is_empty() {
            return path;
        }
        let [tl, tr, br, bl] = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map(|corner| {
            let own = n[format!("rectangle{corner}CornerRadius")].as_f64();
            own.unwrap_or(num(&n["cornerRadius"]))
        });
        let rect = Rect::from_origin_size((0.0, 0.0), point(&n["size"]));
        t * if [tl, tr, br, bl] == [0.0; 4] {
            rect.to_path(0.1)
        } else {
            RoundedRect::from_rect(rect, RoundedRectRadii::new(tl, tr, br, bl)).to_path(0.01)
        }
    }

    fn children(&mut self, n: &Value, t: Affine, scope: &Scope) -> Vec<Item> {
        let own = id(&n["guid"]);
        let inner;
        let (of, scope) = if n["type"] == "INSTANCE" && !self.tree.kids.contains_key(&own) {
            inner = scope.inside(n);
            let own = &n["symbolData"];
            let swapped = &n["overriddenSymbolID"];
            let symbol = if swapped.is_object() { swapped } else { &own["symbolID"] };
            (id(symbol), &inner)
        } else {
            (own, scope)
        };
        if self.open.contains(&of) || self.open.len() >= MAX_DEPTH {
            self.lost.insert("very deeply nested layers".into());
            return vec![];
        }
        self.open.push(of);
        let mut out = vec![];
        let mut above = vec![];
        let mut mask = None;
        let mut done = |items, mask: Option<Vec<Item>>| {
            Group { items, mask, ..Group::default() }.finish(&mut out);
        };
        for k in self.tree.kids(of) {
            let k = &*scope.applied(k);
            let at = t * affine(&k["transform"]);
            let items = self.draw(k, at, scope, false);
            if k["mask"] == true && visible(k) {
                done(std::mem::take(&mut above), mask.replace(self.mask(k, at, items)));
            } else {
                above.extend(items);
            }
        }
        done(above, mask);
        self.open.pop();
        out
    }

    fn mask(&mut self, n: &Value, t: Affine, items: Vec<Item>) -> Vec<Item> {
        if n["maskIsOutline"] == true || n["maskType"] == "OUTLINE" {
            let path = self.outline(n, t);
            return vec![Item::Shape(black(&path))];
        }
        if n["maskType"] != "LUMINANCE" {
            return items;
        }
        luminance(items.clone()).unwrap_or_else(|| {
            self.lost.insert("masks by brightness".into());
            items
        })
    }
}

fn top<'a>(
    tree: &Tree<'a>,
    of: Guid,
    t: Affine,
    depth: usize,
    frames: &mut Vec<&'a Value>,
    loose: &mut Vec<(&'a Value, Affine)>,
) {
    for n in tree.kids(of).filter(|n| visible(n)) {
        let at = t * affine(&n["transform"]);
        match n["type"].as_str() {
            Some("FRAME" | "SYMBOL" | "INSTANCE") => frames.push(n),
            Some("SECTION") if depth < MAX_DEPTH => {
                top(tree, id(&n["guid"]), at, depth + 1, frames, loose);
            }
            _ => loose.push((n, at)),
        }
    }
}

pub fn sheets(file: &[u8], lost: &mut Lost) -> Res<Vec<Sheet>> {
    let (msg, images) = read(file)?;
    drawn(&msg, images, lost)
}

fn drawn(msg: &Value, images: Files, lost: &mut Lost) -> Res<Vec<Sheet>> {
    let bytes = |b: &Value| list(b, "bytes").map(|b| b.as_u64().unwrap_or(0) as u8).collect();
    let mut tree =
        Tree { blobs: list(msg, "blobs").map(bytes).collect(), images, kids: HashMap::new() };
    for n in list(msg, "nodeChanges") {
        let up = &n["parentIndex"];
        if up.is_object() {
            tree.kids.entry(id(&up["guid"])).or_default().push(n);
        }
    }
    for k in tree.kids.values_mut() {
        k.sort_by_key(|n| {
            let up = &n["parentIndex"];
            up["position"].as_str()
        });
    }
    let root = list(msg, "nodeChanges").find(|n| n["type"] == "DOCUMENT").ok_or(Error::NotFigma)?;
    let mut reader = Reader { tree: &tree, lost, open: vec![] };
    let mut out = Vec::new();
    for canvas in tree
        .kids(id(&root["guid"]))
        .filter(|c| visible(c) && c["type"] == "CANVAS" && c["name"] != "Internal Only Canvas")
    {
        let (mut frames, mut loose) = (vec![], vec![]);
        top(&tree, id(&canvas["guid"]), Affine::IDENTITY, 0, &mut frames, &mut loose);
        for n in frames {
            let (width, height) = point(&n["size"]);
            let items = reader.draw(n, Affine::IDENTITY, &Scope::default(), true);
            let name = n["name"].as_str().map(String::from);
            out.push(Sheet { name, width, height, items });
        }
        let items: Vec<_> = loose
            .into_iter()
            .flat_map(|(n, t)| reader.draw(n, t, &Scope::default(), false))
            .collect();
        let Some(area) = items.iter().map(reach).reduce(|a, b| a.union(b)) else { continue };
        let by = [-area.x0 as f32, -area.y0 as f32];
        out.push(Sheet {
            name: canvas["name"].as_str().map(String::from),
            width: area.width(),
            height: area.height(),
            items: items.iter().map(|i| moved(i, by)).collect(),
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
mod tests {
    use super::*;
    use crate::geom::bounds;
    use crate::import::tests::{BLUE, Dots, PINK, RED, WHITE, shows};
    use serde_json::json;

    #[test]
    fn a_figma_file_imports_with_a_page_for_each_frame_and_its_text_as_outlines() {
        let bytes = crate::sheets::build_file(
            "structure.fig",
            crate::import::import(include_bytes!("../../testdata/structure.fig"), "structure.fig")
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
                "guid": guid(2), "type": "FRAME", "parentIndex": under(1, ""),
                "size": { "x": 100.0, "y": 100.0 },
            }),
        ];
        all.extend(nodes);
        let mut lost = Lost::new();
        let msg = json!({ "nodeChanges": all, "blobs": blobs });
        let half = |c: [u8; 4]| [c; 10].concat();
        let pixels = [half([0, 0, 255, 255]), half([255, 0, 0, 255])].concat().repeat(10);
        let images = vec![("ab".into(), crate::image::encode(&pixels, (20, 10)).unwrap())];
        (drawn(&msg, images, &mut lost).unwrap(), lost.into_iter().collect())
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

    fn node(i: u32, kind: &str, up: u32, [x, y, w, h]: [f64; 4], more: &Value) -> Value {
        let mut n = json!({
            "guid": guid(i), "type": kind, "parentIndex": under(up, &format!("{i:03}")),
            "size": { "x": w, "y": h },
            "transform": { "m00": 1.0, "m01": 0.0, "m02": x, "m10": 0.0, "m11": 1.0, "m12": y },
        });
        n.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        n
    }

    fn rect(i: u32, up: u32, at: [f64; 4], more: &Value) -> Value {
        let [_, _, w, h] = at;
        let mut n = node(i, "RECTANGLE", up, at, &json!({ "fillPaints": solid(1.0) }));
        let geometry = json!([{ "commandsBlob": i32::from(w != 100.0) }]);
        let n_map = n.as_object_mut().unwrap();
        n_map.insert("fillGeometry".into(), geometry);
        n_map.extend(more.as_object().unwrap().clone());
        assert!([(100.0, 100.0), (50.0, 50.0)].contains(&(w, h)));
        n
    }

    fn square(w: f32) -> Value {
        blob(&[(1, &[0.0, 0.0]), (2, &[w, 0.0]), (2, &[w, w]), (2, &[0.0, w]), (0, &[])])
    }

    fn sheets_of(nodes: Vec<Value>) -> (Vec<Sheet>, Vec<String>) {
        page(nodes, &[square(100.0), square(50.0)])
    }

    #[test]
    fn a_figma_layer_looks_as_drawn() {
        let full = [0.0, 0.0, 100.0, 100.0];
        let small = [0.0, 0.0, 50.0, 50.0];
        let none = json!({});
        let blue =
            json!([{ "type": "SOLID", "color": { "r": 0.0, "g": 0.0, "b": 1.0, "a": 1.0 } }]);
        let image = |more: Value| {
            let mut p = json!({ "type": "IMAGE", "image": { "hash": [171] } });
            p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            json!({ "fillPaints": [p] })
        };
        let sweep = |kind: &str| {
            let end = |at: f64, r: f64| json!({ "position": at, "color": { "r": r, "g": 0.0, "b": 1.0 - r, "a": 1.0 } });
            json!({ "fillPaints": [{
                "type": kind, "stops": [end(0.0, 1.0), end(0.5, 1.0), end(0.5, 0.0), end(1.0, 0.0)],
            }] })
        };
        let effect = |e: Value| json!({ "effects": [e] });
        let shadow = json!({
            "type": "DROP_SHADOW", "radius": 0.0, "offset": { "x": 50.0, "y": 0.0 },
            "color": { "r": 0.0, "g": 0.0, "b": 1.0, "a": 1.0 },
        });
        let cases: Vec<(&str, Vec<Value>, Dots, &[&str])> = vec![
            (
                "operands of a boolean",
                vec![
                    node(
                        3,
                        "BOOLEAN_OPERATION",
                        2,
                        full,
                        &json!({
                            "fillPaints": solid(1.0), "fillGeometry": [{ "commandsBlob": 1 }],
                        }),
                    ),
                    rect(4, 3, full, &none),
                ],
                &[([25, 25], RED), ([75, 75], WHITE)],
                &[],
            ),
            (
                "a frame clips",
                vec![node(3, "FRAME", 2, small, &none), rect(4, 3, full, &none)],
                &[([25, 25], RED), ([75, 75], WHITE)],
                &[],
            ),
            (
                "a frame clips to its round corners",
                vec![
                    node(3, "FRAME", 2, full, &json!({ "cornerRadius": 50.0 })),
                    rect(4, 3, full, &none),
                ],
                &[([50, 50], RED), ([3, 3], WHITE)],
                &[],
            ),
            (
                "a frame that shows what reaches out",
                vec![
                    node(3, "FRAME", 2, small, &json!({ "frameMaskDisabled": true })),
                    rect(4, 3, full, &none),
                ],
                &[([75, 75], RED)],
                &[],
            ),
            (
                "a mask hides what is above it only",
                vec![
                    rect(3, 2, [50.0, 50.0, 50.0, 50.0], &json!({ "fillPaints": blue })),
                    rect(4, 2, small, &json!({ "mask": true })),
                    rect(5, 2, full, &none),
                ],
                &[([25, 25], RED), ([75, 25], WHITE), ([75, 75], BLUE)],
                &[],
            ),
            (
                "opacity of an image",
                vec![rect(3, 2, full, &image(json!({ "opacity": 0.5 })))],
                &[([75, 50], PINK)],
                &[],
            ),
            (
                "opacity of a layer with an image",
                vec![{
                    let mut n = rect(3, 2, full, &image(json!({})));
                    n["opacity"] = json!(0.5);
                    n
                }],
                &[([75, 50], PINK)],
                &[],
            ),
            (
                "image that fits",
                vec![rect(3, 2, full, &image(json!({ "imageScaleMode": "FIT" })))],
                &[([75, 50], RED), ([75, 10], WHITE), ([25, 50], BLUE)],
                &[],
            ),
            (
                "image that covers",
                vec![rect(3, 2, full, &image(json!({ "imageScaleMode": "FILL" })))],
                &[([75, 10], RED), ([25, 90], BLUE)],
                &[],
            ),
            (
                "turned image",
                vec![rect(
                    3,
                    2,
                    full,
                    &image(json!({ "imageScaleMode": "FILL", "rotation": 90.0 })),
                )],
                &[([50, 10], BLUE), ([50, 90], RED)],
                &[],
            ),
            (
                "tiled image",
                vec![rect(3, 2, full, &image(json!({ "imageScaleMode": "TILE", "scale": 1.0 })))],
                &[([5, 5], BLUE), ([15, 5], RED), ([25, 5], BLUE), ([95, 95], RED)],
                &[],
            ),
            (
                "shadow",
                vec![rect(3, 2, small, &effect(shadow))],
                &[([25, 25], RED), ([75, 25], BLUE), ([75, 75], WHITE)],
                &[],
            ),
            (
                "effects Satz does not have",
                vec![rect(
                    3,
                    2,
                    small,
                    &json!({ "effects": [
                    { "type": "INNER_SHADOW" },
                    { "type": "BACKGROUND_BLUR" },
                    { "type": "GLASS", "visible": false },
                ] }),
                )],
                &[([25, 25], RED)],
                &["background blurs", "inner shadows"],
            ),
            (
                "angular gradient",
                vec![rect(3, 2, full, &sweep("GRADIENT_ANGULAR"))],
                &[([50, 75], RED), ([50, 25], BLUE)],
                &[],
            ),
            (
                "diamond gradient",
                vec![rect(3, 2, full, &sweep("GRADIENT_DIAMOND"))],
                &[([50, 50], RED), ([5, 5], BLUE)],
                &[],
            ),
        ];
        for (case, nodes, dots, notes) in cases {
            let (mut sheets, lost) = sheets_of(nodes);
            assert_eq!(lost, notes, "{case}");
            sheets.truncate(1);
            shown(sheets, case, dots);
        }
    }

    fn shown(sheets: Vec<Sheet>, case: &str, dots: Dots) {
        shows(
            &crate::sheets::build_file("a.fig", crate::sheets::pack(sheets)).unwrap(),
            case,
            dots,
        );
    }

    #[test]
    fn a_layer_blur_keeps_its_radius() {
        let blur = json!({ "effects": [{ "type": "FOREGROUND_BLUR", "radius": 4.0 }] });
        let (sheets, _) = sheets_of(vec![rect(3, 2, [0.0, 0.0, 50.0, 50.0], &blur)]);
        let Item::Group(g) = &sheets[0].items[0] else { panic!() };
        assert_eq!((g.effects[0].kind, g.effects[0].radius), (EffectKind::Blur, 4.0));
    }

    #[test]
    fn frames_in_a_section_and_components_get_a_page_each() {
        let size = [0.0, 0.0, 50.0, 50.0];
        let (sheets, _) = sheets_of(vec![
            node(3, "SECTION", 1, [200.0, 0.0, 500.0, 500.0], &json!({})),
            node(4, "FRAME", 3, size, &json!({ "name": "a" })),
            node(5, "FRAME", 3, size, &json!({ "name": "b" })),
            node(6, "SYMBOL", 1, size, &json!({ "name": "c" })),
        ]);
        let names: Vec<_> = sheets.iter().map(|s| s.name.as_deref()).collect();
        assert_eq!(names, [None, Some("a"), Some("b"), Some("c")]);
    }

    #[test]
    fn an_instance_shows_its_own_changes() {
        let small = [0.0, 0.0, 50.0, 50.0];
        let blue =
            json!([{ "type": "SOLID", "color": { "r": 0.0, "g": 0.0, "b": 1.0, "a": 1.0 } }]);
        let of = |i: u32, more: Value| {
            let mut data = json!({ "symbolID": guid(i) });
            data.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            data
        };
        let at = |path: &[u32], more: Value| {
            let guids: Vec<_> = path.iter().map(|i| guid(*i)).collect();
            let mut to = json!({ "guidPath": { "guids": guids } });
            to.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            to
        };
        let parts = || {
            vec![
                node(10, "SYMBOL", 1, [0.0, 0.0, 100.0, 100.0], &json!({})),
                rect(11, 10, small, &json!({ "overrideKey": guid(90) })),
                node(20, "SYMBOL", 1, [0.0, 0.0, 100.0, 100.0], &json!({})),
                node(
                    21,
                    "INSTANCE",
                    20,
                    [0.0, 0.0, 100.0, 100.0],
                    &json!({ "symbolData": of(10, json!({})) }),
                ),
                node(30, "SYMBOL", 1, [0.0, 0.0, 100.0, 100.0], &json!({})),
                rect(
                    31,
                    30,
                    [50.0, 50.0, 50.0, 50.0],
                    &json!({
                        "componentPropRefs": [{ "defID": guid(80), "componentPropNodeField": "VISIBLE" }],
                    }),
                ),
            ]
        };
        let cases: Vec<(&str, Value, Dots)> = vec![
            ("as its component", json!({ "symbolData": of(10, json!({})) }), &[([25, 25], RED)]),
            (
                "another colour",
                json!({ "symbolData": of(10, json!({
                    "symbolOverrides": [at(&[90], json!({ "fillPaints": blue }))],
                })) }),
                &[([25, 25], BLUE)],
            ),
            (
                "another colour 2 levels down",
                json!({ "symbolData": of(20, json!({
                    "symbolOverrides": [at(&[21, 90], json!({ "fillPaints": blue }))],
                })) }),
                &[([25, 25], BLUE)],
            ),
            (
                "another size",
                json!({
                    "symbolData": of(10, json!({})),
                    "derivedSymbolData": [at(&[90], json!({ "fillGeometry": [{ "commandsBlob": 0 }] }))],
                }),
                &[([75, 75], RED)],
            ),
            (
                "swapped",
                json!({ "symbolData": of(10, json!({})), "overriddenSymbolID": guid(30) }),
                &[([25, 25], WHITE), ([75, 75], RED)],
            ),
            (
                "hidden by a property",
                json!({
                    "symbolData": of(30, json!({})),
                    "componentPropAssignments": [{ "defID": guid(80), "value": { "boolValue": false } }],
                }),
                &[([75, 75], WHITE)],
            ),
        ];
        for (case, instance, dots) in cases {
            let mut nodes = parts();
            nodes.push(node(3, "INSTANCE", 2, [0.0, 0.0, 100.0, 100.0], &instance));
            let (mut sheets, lost) = sheets_of(nodes);
            assert_eq!(lost, [""; 0], "{case}");
            sheets.truncate(1);
            shown(sheets, case, dots);
        }
    }

    #[test]
    fn an_instance_inside_its_own_component_ends() {
        let size = [0.0, 0.0, 50.0, 50.0];
        let (_, lost) = sheets_of(vec![
            node(3, "SYMBOL", 1, size, &json!({})),
            node(4, "INSTANCE", 3, size, &json!({ "symbolData": { "symbolID": guid(3) } })),
        ]);
        assert_eq!(lost, ["very deeply nested layers"]);
    }
}
