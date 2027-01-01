use super::*;
use crate::wire::{Job, Meta, Output};

pub(super) struct Kept {
    sheets: HashMap<TreeID, Rc<Page>>,
    dirty: HashSet<TreeID>,
    touched: HashSet<TreeID>,
    changed: HashSet<TreeID>,
}

pub(super) type Shown = Rc<Vec<(TreeID, bool)>>;

fn by_id<S: serde::Serializer>(m: &BTreeMap<TreeID, Rc<Story>>, s: S) -> Result<S::Ok, S::Error> {
    s.collect_map(m.iter().map(|(k, v)| (k.to_string(), v)))
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub pages: Vec<Rc<Page>>,
    pub masters: Vec<Rc<Page>>,
    pub facing_pages: bool,
    pub spreads: Vec<Vec<String>>,
    pub labels: Vec<String>,
    #[serde(serialize_with = "by_id")]
    #[cfg_attr(test, ts(type = "Record<string, Story>"))]
    pub stories: BTreeMap<TreeID, Rc<Story>>,
    pub raster_ppi: f64,
    pub color_mode: ColorMode,
    pub profile: Option<String>,
    pub ink_limit: f64,
    pub preset: Preset,
    pub crop_marks: bool,
    pub include_bleed: bool,
    pub image_ppi: f64,
    pub jpeg_quality: u8,
    pub date_format: DateFormat,
    pub link_images: bool,
    #[serde(flatten)]
    pub palette: Palette,
    pub fonts: Vec<Typeface>,
    pub axes: BTreeMap<String, Vec<text::Axis>>,
    pub lent_fonts: Vec<String>,
    pub missing_fonts: Vec<MissingFont>,
    pub images: BTreeMap<String, image::Space>,
    pub links: BTreeMap<String, String>,
    pub preflight: Vec<Issue>,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MissingFont {
    pub font: Typeface,
    pub stories: Vec<String>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Issue {
    pub page: String,
    pub layer: String,
    pub name: String,
    #[serde(flatten)]
    pub problem: Problem,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "problem", rename_all = "camelCase")]
pub enum Problem {
    Overset { words: usize },
    MissingFont { font: String },
    ShortOfBleed,
    Rgb,
    MissingImage { image: String },
    LowPpi { ppi: f64 },
    Gamut,
    Ink { ink: f64 },
    MissingGlyph { character: String },
    Wide,
    NearTrim { distance: f64 },
}

const SAFE: f64 = 3.0 * MM;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Page {
    pub id: String,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub bleed: f64,
    pub side: Option<Side>,
    pub x: f64,
    pub master: Option<String>,
    pub detached: Vec<String>,
    pub grids: Vec<Grid>,
    pub guides: Guides,
    pub section: Option<Section>,
    pub modes: Modes,
    pub pending: bool,
    pub children: Vec<Rc<Node>>,
}

impl Page {
    pub fn head(&self) -> Page {
        Page { children: Vec::new(), ..self.clone() }
    }
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
pub struct Story {
    pub text: String,
    pub spans: Vec<Span>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Left,
    Right,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub bounds: [f64; 4],
    pub modes: Modes,
    pub active_modes: Modes,
    pub bindings: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub override_of: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub ppi: Option<f64>,
    pub hidden: bool,
    pub locked: bool,
    pub keep_ratio: bool,
    pub rotation: f64,
    pub wrap: Wrap,
    pub wrap_offset_x: f64,
    pub wrap_offset_y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub anchored: Option<Anchoring>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub table: Option<Table>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub cell: Option<[usize; 4]>,
    #[serde(skip)]
    pub outline: Vec<f32>,
    #[serde(skip)]
    pub area: Option<Vec<f32>>,
    #[serde(flatten)]
    pub style: Style,
    #[serde(flatten)]
    pub layout: Layout,
    #[serde(flatten)]
    pub kind: Kind,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Kind {
    Shape(Shape),
    Text {
        #[serde(skip)]
        content: Rc<Story>,
        #[serde(flatten)]
        frame: Box<TextFrame>,
        story: String,
        prev: Option<String>,
        next: Option<String>,
        overset: Option<usize>,
        #[serde(skip)]
        placed: Rc<text::Placed>,
    },
    Group {
        children: Vec<Rc<Node>>,
    },
    Frame {
        clip: bool,
        radius: f32,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        corners: Vec<f32>,
        children: Vec<Rc<Node>>,
    },
}

fn untitled(kind: &Kind, style: &Style) -> String {
    match kind {
        Kind::Shape(Shape::Rect { .. }) => "Rectangle".into(),
        Kind::Shape(Shape::Ellipse { .. }) => "Ellipse".into(),
        Kind::Shape(Shape::Polygon { .. }) => "Polygon".into(),
        Kind::Shape(Shape::Star { .. }) => "Star".into(),
        Kind::Shape(Shape::Path { .. }) if style.arrow_start || style.arrow_end => "Arrow".into(),
        Kind::Shape(Shape::Path { path, .. }) if path.len() == 6 => "Line".into(),
        Kind::Shape(Shape::Path { .. }) => "Vector".into(),
        Kind::Text { content, frame, .. } => text_name(&content.text, frame),
        Kind::Group { .. } => "Group".into(),
        Kind::Frame { .. } => "Frame".into(),
    }
}

pub(super) fn address(mut c: usize, r: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (c % 26) as u8) as char);
        if c < 26 {
            return format!("{s}{}", r + 1);
        }
        c = c / 26 - 1;
    }
}

fn text_or_cell_name(lead: &str, tf: &TextFrame, cell: Option<[usize; 4]>) -> String {
    match cell {
        Some([c, r, ..]) if lead.trim().is_empty() => address(c, r),
        _ => text_name(lead, tf),
    }
}

fn text_name(lead: &str, tf: &TextFrame) -> String {
    let mut t = String::new();
    let chars = lead.chars().filter(|&c| c != text::ANCHOR && !text::UNSEEN.contains(&c));
    for c in chars.skip_while(|c| c.is_whitespace()).take(41) {
        match c {
            text::PAGE_NUMBER | text::DATE => t.push_str(tf.marker(c)),
            c => t.push(c),
        }
    }
    if t.is_empty() {
        return "Text".into();
    }
    match t.char_indices().nth(40) {
        Some((end, _)) => {
            let cut = t[..end].rfind(' ').unwrap_or(end);
            format!("{}…", t[..cut].trim_end_matches([',', '.', ';', ':']))
        }
        None => t,
    }
}

fn flowed(f: &Flow, frame: TextFrame) -> Kind {
    Kind::Text {
        content: f.content.clone(),
        frame: Box::new(frame),
        story: f.head.to_string(),
        prev: f.prev.map(|p| p.to_string()),
        next: f.next.map(|n| n.to_string()),
        overset: f.overset,
        placed: f.placed.clone(),
    }
}

pub(super) fn master_dx(m: &Page, p: &Page) -> f64 {
    match p.side {
        Some(Side::Left) => m.width,
        _ => 0.0,
    }
}

fn grow([x, y, w, h]: [f64; 4], m: f64) -> [f64; 4] {
    [x - m, y - m, w + 2.0 * m, h + 2.0 * m]
}

fn radii(n: &Node) -> [f32; 4] {
    match &n.kind {
        Kind::Shape(Shape::Rect { radius, corners }) | Kind::Frame { radius, corners, .. } => {
            geom::radii(*radius, corners, n.w as f32, n.h as f32)
        }
        _ => [0.0; 4],
    }
}

fn reach(n: &Node) -> [f64; 4] {
    let s = &n.style;
    let frame = [n.x, n.y, n.w, n.h];
    let children = match &n.kind {
        Kind::Group { children } | Kind::Frame { clip: false, children, .. } => &children[..],
        _ => &[],
    };
    let weight = s.stroke_sides.iter().fold(s.stroke_weight, |a, &b| a.max(b));
    let own = grow(frame, 3.0 * f64::from(weight));
    let [x, y, w, h] = union(children.iter().map(|c| reach(c)).chain([own]));
    let turn = geom::rotation(n.rotation, frame);
    let turned = [[x, y], [x + w, y], [x, y + h], [x + w, y + h]].map(|p| geom::apply(turn, p));
    let shadow = s.effects.iter().map(|e| e.x.abs().max(e.y.abs()) + 3.0 * e.radius);
    grow(
        union(turned.into_iter().map(|[x, y]| [x, y, 0.0, 0.0])),
        f64::from(shadow.fold(0.0, f32::max)),
    )
}

pub(super) fn preflight(snap: &Snapshot, old: Option<&Snapshot>) -> Vec<Issue> {
    let old = old.filter(|o| {
        (&o.palette, &o.missing_fonts, &o.images, o.color_mode, o.ink_limit)
            == (&snap.palette, &snap.missing_fonts, &snap.images, snap.color_mode, snap.ink_limit)
    });
    let was: HashMap<&str, (&Rc<Page>, [f64; 2])> = old
        .map_or_default(|o| trims(o).into_iter().map(|(p, t)| (p.id.as_str(), (p, t))).collect());
    let mut issues: HashMap<&str, Vec<&Issue>> = HashMap::new();
    for i in old.iter().flat_map(|o| &o.preflight) {
        issues.entry(i.page.as_str()).or_default().push(i);
    }
    let mut out = Vec::new();
    for (p, trim) in trims(snap) {
        if was.get(p.id.as_str()).is_some_and(|&(q, t)| Rc::ptr_eq(p, q) && t == trim) {
            out.extend(issues.get(p.id.as_str()).into_iter().flatten().copied().cloned());
        } else {
            let was = (was.get(p.id.as_str()))
                .filter(|&&(q, t)| t == trim && (q.height, q.bleed) == (p.height, p.bleed));
            let was =
                was.filter(|(q, _)| !p.children.iter().chain(&q.children).any(|n| n.style.mask));
            let area = Area {
                trim,
                seen: [f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY],
                turn: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            };
            for (i, (n, area)) in areas(&p.children, Some(area)).enumerate() {
                match was.and_then(|(q, _)| same_layer(&q.children, i, &n.id)) {
                    Some(o) if Rc::ptr_eq(o, n) || o == n => {
                        let mut ids = HashSet::new();
                        layers(o, &mut ids);
                        let old = issues.get(p.id.as_str()).into_iter().flatten();
                        out.extend(
                            old.filter(|i| ids.contains(i.layer.as_str())).copied().cloned(),
                        );
                    }
                    _ => visit(n, p, area, snap, &mut out),
                }
            }
        }
    }
    out
}

pub fn same_layer<'a>(nodes: &'a [Rc<Node>], i: usize, id: &str) -> Option<&'a Rc<Node>> {
    (nodes.get(i).filter(|n| n.id == id)).or_else(|| nodes.iter().find(|n| n.id == id))
}

fn layers<'a>(n: &'a Node, out: &mut HashSet<&'a str>) {
    out.insert(&n.id);
    if let Kind::Group { children } | Kind::Frame { children, .. } = &n.kind {
        for c in children {
            layers(c, out);
        }
    }
}

fn trims(snap: &Snapshot) -> Vec<(&Rc<Page>, [f64; 2])> {
    let spread: HashMap<&str, &Vec<String>> =
        snap.spreads.iter().flat_map(|s| s.iter().map(move |id| (id.as_str(), s))).collect();
    let page: HashMap<&str, &Rc<Page>> = snap.pages.iter().map(|p| (p.id.as_str(), p)).collect();
    let pages = snap.pages.iter().map(|p| {
        let s = spread[p.id.as_str()];
        let (l, r) = (page[s[0].as_str()], page[s.last().unwrap().as_str()]);
        let x0 = match l.side {
            Some(Side::Right) => f64::NEG_INFINITY,
            _ => l.x - p.x,
        };
        let x1 = match r.side {
            Some(Side::Left) => f64::INFINITY,
            _ => r.x + r.width - p.x,
        };
        (p, [x0, x1])
    });
    let masters = snap.masters.iter().map(|m| {
        let x0 = if snap.facing_pages { -m.width } else { 0.0 };
        (m, [x0, m.width])
    });
    pages.chain(masters).collect()
}

#[derive(Clone, Copy)]
struct Area {
    trim: [f64; 2],
    seen: [f64; 4],
    turn: [f64; 6],
}

fn cut([a, b, c, d]: [f64; 4], [x, y, w, h]: [f64; 4]) -> [f64; 4] {
    [a.max(x), b.max(y), c.min(x + w), d.min(y + h)]
}

fn areas(
    nodes: &[Rc<Node>],
    area: Option<Area>,
) -> impl Iterator<Item = (&Rc<Node>, Option<Area>)> {
    let masks: Vec<(usize, [f64; 4])> = (nodes.iter().enumerate())
        .filter(|(_, n)| n.style.mask && !n.hidden)
        .map(|(i, n)| (i, n.bounds))
        .collect();
    nodes.iter().enumerate().map(move |(i, n)| {
        let area = area.filter(|_| !n.style.mask).map(|a| Area {
            seen: masks.iter().filter(|m| m.0 > i).fold(a.seen, |s, m| cut(s, m.1)),
            ..a
        });
        (n, area)
    })
}

fn printed(n: &Node, turn: [f64; 6]) -> Option<[f64; 4]> {
    let boxes: Vec<[f64; 4]> = match &n.kind {
        Kind::Text { placed, .. } => (placed.geometry.iter())
            .map(|l| {
                let (x0, x1) =
                    (l.stops.iter()).fold((l.right, l.left), |(a, b), s| (a.min(s.1), b.max(s.1)));
                [x0, l.top, x1.min(l.right), l.bottom].map(f64::from)
            })
            .filter(|l| l[2] > l[0])
            .collect(),
        Kind::Shape(_) | Kind::Frame { .. }
            if n.style.fills.iter().chain(&n.style.strokes).any(|f| f.visible) =>
        {
            vec![[n.x, n.y, n.x + n.w, n.y + n.h]]
        }
        _ => vec![],
    };
    let corners = boxes.iter().flat_map(|&[l, t, r, b]| [[l, t], [r, t], [l, b], [r, b]]);
    let points = corners.map(|p| geom::apply(turn, p)).map(|[x, y]| [x, y, 0.0, 0.0]);
    (!boxes.is_empty()).then(|| union(points))
}

fn visit(n: &Node, p: &Page, area: Option<Area>, snap: &Snapshot, out: &mut Vec<Issue>) {
    if n.hidden {
        return;
    }
    let mut problems = Vec::new();
    let s = &n.style;
    let paints = || s.fills.iter().chain(&s.strokes).filter(|f| f.visible);
    let mut colors: Vec<&Color> = paints()
        .flat_map(|f| match f.kind {
            FillKind::Solid => vec![&f.color],
            FillKind::Linear | FillKind::Radial => f.stops.iter().map(|s| &s.color).collect(),
            FillKind::Image => vec![],
        })
        .chain(
            s.effects
                .iter()
                .filter(|e| e.visible && e.kind == EffectKind::DropShadow)
                .map(|e| &e.color),
        )
        .collect();
    let mut children: &[Rc<Node>] = &[];
    match &n.kind {
        Kind::Text { story, overset, frame, placed, .. } => {
            colors.extend(frame.column_rule.as_ref().map(|r| &r.color));
            if let Some(words) = *overset {
                problems.push(Problem::Overset { words });
            }
            if placed.wide {
                problems.push(Problem::Wide);
            }
            let head = TreeID::try_from(story.as_str()).ok().filter(|_| *story == n.id);
            if let Some(content) = head.and_then(|h| snap.stories.get(&h)) {
                colors.extend(
                    content.spans.iter().flat_map(|s| s.attrs.fill.iter().chain(&s.attrs.shading)),
                );
                if let Some(c) = text::missing_glyph(&content.text, &content.spans) {
                    problems.push(Problem::MissingGlyph { character: c.to_string() });
                }
                problems.extend(
                    snap.missing_fonts
                        .iter()
                        .filter(|m| m.stories.contains(story))
                        .map(|m| Problem::MissingFont { font: m.font.name.clone() }),
                );
            }
        }
        Kind::Group { children: c } | Kind::Frame { children: c, .. } => children = c,
        Kind::Shape(_) => {}
    }
    let area = area.map(|a| Area {
        turn: geom::then(geom::rotation(n.rotation, [n.x, n.y, n.w, n.h]), a.turn),
        ..a
    });
    if let Some(Area { trim: [x0, x1], seen, turn }) = area
        && let Some(own) = printed(n, turn)
        && let [left, top, right, bottom] = cut(seen, own)
        && left <= right
        && top <= bottom
        && left < x1
        && right > x0
        && top < p.height
        && bottom > 0.0
    {
        let insets = [left - x0, x1 - right, top, p.height - bottom];
        let near = insets.iter().copied().filter(|d| (0.01..SAFE - 0.01).contains(d));
        if insets.iter().any(|&d| d < 0.01 && d > 0.01 - p.bleed) {
            problems.push(Problem::ShortOfBleed);
        } else if let Some(distance) = near.reduce(f64::min) {
            problems.push(Problem::NearTrim { distance });
        }
    }
    let scope = Scope { palette: &snap.palette, modes: &n.active_modes };
    if snap.color_mode == ColorMode::Cmyk {
        let inks: Vec<Ink> = colors.iter().map(|c| c.ink(&scope)).collect();
        let mut rgb = colors.iter().zip(&inks).filter(|(_, i)| **i == Ink::Rgb);
        if rgb.clone().next().is_some() {
            problems.push(Problem::Rgb);
        }
        if rgb.any(|(c, _)| {
            let [r, g, b, _] = c.rgba(&scope);
            color::out_of_gamut([r, g, b])
        }) {
            problems.push(Problem::Gamut);
        }
        let ink = colors
            .iter()
            .zip(&inks)
            .map(|(c, i)| match i {
                Ink::Spot { tint, .. } => f64::from(*tint) * 100.0,
                _ => f64::from(i.cmyk(&c.rgba(&scope)).iter().sum::<f32>()) * 100.0,
            })
            .fold(0.0, f64::max);
        if ink > snap.ink_limit + 0.5 {
            problems.push(Problem::Ink { ink });
        }
    }
    let missing = paints().filter_map(|f| f.image.as_ref());
    for image in missing.filter(|h| !snap.images.contains_key(*h)) {
        problems.push(Problem::MissingImage { image: image.clone() });
    }
    if let Some(ppi) = n.ppi.filter(|&ppi| ppi < PRINT_PPI - 0.5) {
        problems.push(Problem::LowPpi { ppi });
    }
    out.extend(problems.into_iter().map(|problem| Issue {
        page: p.id.clone(),
        layer: n.id.clone(),
        name: n.name.clone(),
        problem,
    }));
    let inside = area.map(|a| match n.kind {
        Kind::Frame { clip: true, .. } => Area { seen: cut(a.seen, n.bounds), ..a },
        _ => a,
    });
    for (c, area) in areas(children, inside) {
        visit(c, p, area, snap, out);
    }
}

pub(super) fn renumber(nodes: &mut [Rc<Node>], number: &str, flows: &HashMap<TreeID, Flow>) {
    for n in nodes {
        let n = Rc::make_mut(n);
        let Sizing { horizontal, vertical } = n.layout.sizing;
        match &mut n.kind {
            Kind::Text { content, frame, next, placed, .. } => {
                let (story, from) =
                    match TreeID::try_from(n.id.as_str()).ok().and_then(|id| flows.get(&id)) {
                        Some(f) => (f.story.clone(), f.start),
                        None => (content.clone(), 0),
                    };
                frame.number = number.into();
                if vertical == Size::Hug && next.is_none() {
                    let auto_width = horizontal == Size::Hug;
                    let w = (!auto_width).then_some(n.w as f32);
                    let [w, h] = text::measure(&story.text, &story.spans, frame, w, from);
                    if auto_width {
                        n.w = w.into();
                    }
                    n.h = h.into();
                }
                let bounds = [n.x, n.y, n.w, n.h].map(|v| v as f32);
                let (set, rest) = set_from(&story.text, &story.spans, bounds, frame, from);
                let end = rest.unwrap_or(story.text.len());
                *content =
                    Rc::new(part(&story, from..end, [from, end].map(|b| utf16_of(&story.text, b))));
                *placed = Rc::new(set);
            }
            Kind::Group { children } | Kind::Frame { children, .. } => {
                renumber(children, number, flows);
            }
            Kind::Shape(_) => {}
        }
    }
}

pub fn prefix(name: &str) -> String {
    let head: String = name.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    let short = (1..=3).contains(&head.chars().count()) && name[head.len()..].starts_with('-');
    let p = if short { head } else { name.chars().take(1).collect() };
    p.to_uppercase()
}

pub(super) fn page_op(p: &Page) -> Op {
    Op::Page { width: p.width as f32, height: p.height as f32, bleed: p.bleed as f32 }
}

pub(super) fn draw_all(nodes: &[Rc<Node>], ops: &mut Vec<Op>, pal: &Palette) {
    let Some(i) = nodes.iter().rposition(|n| n.style.mask && !n.hidden) else {
        for n in nodes {
            draw(n, ops, pal);
        }
        return;
    };
    ops.push(Op::BeginMask);
    draw(&nodes[i], ops, pal);
    ops.push(Op::EndMask);
    draw_all(&nodes[..i], ops, pal);
    ops.push(Op::PopMask);
    for n in &nodes[i + 1..] {
        draw(n, ops, pal);
    }
}

pub(super) fn draw(n: &Node, ops: &mut Vec<Op>, pal: &Palette) {
    if n.hidden {
        return;
    }
    let frame = [n.x, n.y, n.w, n.h].map(|v| v as f32);
    let item = |ops: &mut Vec<Op>, body: Vec<Op>| {
        if body.is_empty() {
            return;
        }
        let key =
            n.id.bytes().fold(0x811c9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x01000193));
        ops.push(Op::BeginItem { item: key });
        ops.extend(body);
        ops.push(Op::EndItem);
    };
    let s = &Scope { palette: pal, modes: &n.active_modes };
    let layer = n.style.layer(s);
    let wrapped = layer.is_some();
    ops.extend(layer);
    let turned = n.rotation != 0.0;
    if turned {
        ops.push(Op::PushTransform {
            transform: geom::rotation(n.rotation, frame.map(f64::from)).map(|v| v as f32),
        });
    }
    match &n.kind {
        Kind::Shape(_) => {
            let fill = n.area.as_ref().unwrap_or(&n.outline);
            item(ops, n.style.shape(fill, &n.outline, radii(n), frame, s));
        }
        Kind::Text { content, frame: tf, placed, .. } => {
            let cell = n.cell.map(|_| Style { strokes: Vec::new(), ..n.style.clone() });
            let style = cell.as_ref().unwrap_or(&n.style);
            let mut body = text::draw(&content.text, &content.spans, style, frame, tf, s, placed);
            if cell.is_some() {
                let [x, y, w, h] = frame;
                body.extend(n.style.edges(&rect(x, y, w, h), [0.0; 4], frame, s));
            }
            item(ops, body);
        }
        Kind::Group { children } => draw_all(children, ops, pal),
        Kind::Frame { clip, children, .. } => {
            let r = &n.outline;
            item(ops, n.style.shape(r, r, radii(n), frame, s));
            if !*clip {
                draw_all(children, ops, pal);
            } else if n.w > 0.0 && n.h > 0.0 {
                ops.push(Op::PushClip { path: r.clone(), invert: false });
                draw_all(children, ops, pal);
                ops.push(Op::PopClip);
            }
        }
    }
    if turned {
        ops.push(Op::PopTransform);
    }
    if wrapped {
        ops.push(Op::PopLayer);
    }
}

pub(super) fn hit(
    nodes: &[Rc<Node>],
    x: f64,
    y: f64,
    tolerance: f64,
    locks: bool,
    path: &mut Vec<String>,
) -> bool {
    let mask = |i: &usize| nodes[*i].style.mask;
    let missed = (1..nodes.len()).rev().find(|&i| {
        let m = &nodes[i];
        m.style.mask && !m.hidden && !hit(&nodes[i..=i], x, y, tolerance, false, &mut Vec::new())
    });
    let order = (0..nodes.len()).rev().filter(|i| !mask(i));
    for i in order.chain((0..nodes.len()).rev().filter(mask)) {
        let n = &nodes[i];
        if n.hidden || locks && n.locked || missed.is_some_and(|m| m > i) {
            continue;
        }
        let [a, b, c, d, e, f] = geom::rotation(-n.rotation, [n.x, n.y, n.w, n.h]);
        let (x, y) = (a * x + c * y + e, b * x + d * y + f);
        let near_by =
            |t: f64| x >= n.x - t && x <= n.x + n.w + t && y >= n.y - t && y <= n.y + n.h + t;
        let inside = near_by(0.0);
        path.push(n.id.clone());
        let found = match &n.kind {
            Kind::Group { children } => hit(children, x, y, tolerance, locks, path),
            Kind::Frame { children, clip, .. } => {
                if inside || !clip {
                    hit(children, x, y, tolerance, locks, path) || inside
                } else {
                    false
                }
            }
            Kind::Shape(_) => {
                let stroke = if n.style.strokes.iter().any(|f| f.visible) {
                    n.style.stroke_weight / 2.0
                } else {
                    0.0
                };
                near_by(tolerance + f64::from(stroke) + 1.0) && {
                    let p = &n.outline;
                    let (x, y) = (x as f32, y as f32);
                    closed(p) && contains(p, x, y) || near(p, x, y, tolerance as f32 + stroke)
                }
            }
            Kind::Text { .. } => inside,
        };
        if found {
            return true;
        }
        path.pop();
    }
    false
}

impl Doc {
    pub fn snapshot(&self) -> Rc<Snapshot> {
        match &*self.snapshot.borrow() {
            Some(s) => s.clone(),
            None => Rc::new(self.build_snapshot()),
        }
    }

    pub(crate) fn build_snapshot(&self) -> Snapshot {
        let flows = self.flows();
        let kept = self.kept_sheets(&flows);
        let snap = self.snapshot_of(&flows, kept.as_ref());
        debug_assert!(
            kept.is_none() || snap == self.snapshot_of(&flows, None),
            "a kept page differs from one built again"
        );
        let sheets = snap.pages.iter().chain(&snap.masters);
        let sheets = sheets.map(|p| (TreeID::try_from(p.id.as_str()).unwrap(), p.clone()));
        self.sheets.replace((flows, sheets.collect()));
        snap
    }

    fn kept_sheets(&self, flows: &HashMap<TreeID, Flow>) -> Option<Kept> {
        let reflowed = self.reflowed.take();
        if self.doc.get_pending_txn_len() > 0 {
            return None;
        }
        self.purge();
        let nodes = self.changed.lock().unwrap().replace(HashSet::new());
        self.painted.replace(Some(self.palette()));
        let nodes = nodes?;
        let (old, sheets) = self.sheets.take();
        let reflowed = reflowed.unwrap_or_else(|| {
            (flows.iter())
                .filter(|(f, a)| !old.get(f).is_some_and(|b| b.shows(a)))
                .map(|(f, _)| *f)
                .collect()
        });
        let up = |nodes: &mut dyn Iterator<Item = &TreeID>| {
            let mut out = HashSet::new();
            for &n in nodes {
                let mut id = n;
                out.insert(id);
                while let Some(TreeParentId::Node(p)) = self.tree.parent(id) {
                    id = p;
                    out.insert(id);
                }
            }
            out
        };
        Some(Kept {
            sheets,
            dirty: up(&mut nodes.iter().chain(&reflowed)),
            touched: up(&mut nodes.iter()),
            changed: nodes,
        })
    }

    fn snapshot_of(&self, flows: &HashMap<TreeID, Flow>, kept: Option<&Kept>) -> Snapshot {
        let palette = self.palette();
        let places = self.places();
        let sheet = |p: TreeID, place: Option<&Place>| {
            let old = kept.and_then(|k| k.sheets.get(&p));
            if let Some(page) = old
                && !kept.unwrap().dirty.contains(&p)
            {
                return page.clone();
            }
            let old: HashMap<&str, &Rc<Node>> = old
                .filter(|_| !kept.unwrap().changed.contains(&p))
                .iter()
                .flat_map(|page| page.children.iter().map(|n| (n.id.as_str(), n)))
                .collect();
            let m = self.meta(p);
            let modes = self.modes(p);
            let laid = self.laid(p);
            Rc::new(Page {
                id: p.to_string(),
                name: self.json(p, "name"),
                width: num(&m, "width"),
                height: num(&m, "height"),
                bleed: num(&m, "bleed"),
                side: place.and_then(|p| p.side),
                x: place.map_or(0.0, |p| p.x),
                master: self.master_of(p).map(|m| m.to_string()),
                detached: self.detached(p),
                grids: self.json(p, GRIDS),
                guides: self.json(p, GUIDES),
                section: self.section(p),
                pending: !laid,
                children: (if laid { self.children(p) } else { Vec::new() })
                    .into_iter()
                    .map(|c| {
                        let k = || kept.unwrap();
                        match old.get(c.to_string().as_str()) {
                            Some(&n) if !k().dirty.contains(&c) => n.clone(),
                            Some(&n) if !k().touched.contains(&c) => {
                                let mut n = n.clone();
                                match self.reflow(Rc::make_mut(&mut n), flows) {
                                    Some(()) => {
                                        debug_assert_eq!(*n, self.snap(c, &modes, &palette, flows));
                                        n
                                    }
                                    None => Rc::new(self.snap(c, &modes, &palette, flows)),
                                }
                            }
                            _ => Rc::new(self.snap(c, &modes, &palette, flows)),
                        }
                    })
                    .collect(),
                modes,
            })
        };
        let facing_pages = self.facing_pages();
        let pages: Vec<_> = places.iter().map(|p| sheet(p.id, Some(p))).collect();
        let labels = places.iter().map(|p| self.number(p.id)).collect();
        let spreads = spreads(pages.len(), facing_pages);
        let stories: BTreeMap<_, _> = flows.values().map(|f| (f.head, f.story.clone())).collect();
        let mut missing_fonts: Vec<MissingFont> = Vec::new();
        for (id, story) in &stories {
            for font in story.spans.iter().filter_map(|s| s.attrs.font.as_ref()) {
                if text::font_id(Some(font)) & text::MISSING == 0 {
                    continue;
                }
                match missing_fonts.iter_mut().find(|m| m.font.hash == font.hash) {
                    Some(m) if m.stories.last() == Some(&id.to_string()) => {}
                    Some(m) => m.stories.push(id.to_string()),
                    None => missing_fonts
                        .push(MissingFont { font: font.clone(), stories: vec![id.to_string()] }),
                }
            }
        }
        let document = self.doc.get_map("document");
        let mut snap = Snapshot {
            fonts: text::fonts(),
            lent_fonts: text::lent_fonts(),
            axes: text::axes(),
            missing_fonts,
            images: self
                .doc
                .get_map("images")
                .keys()
                .filter_map(|h| Some((h.to_string(), image::info(&h)?.space)))
                .collect(),
            preflight: Vec::new(),
            stories,
            spreads: spreads
                .iter()
                .map(|s| s.iter().map(|&i| pages[i].id.clone()).collect())
                .collect(),
            pages,
            labels,
            masters: self.masters().into_iter().map(|m| sheet(m, None)).collect(),
            facing_pages,
            raster_ppi: num(&document, "rasterPpi"),
            ink_limit: Some(num(&document, "inkLimit")).filter(|&l| l > 0.0).unwrap_or(300.0),
            color_mode: self.color_mode(),
            profile: crate::color::profile_name(),
            preset: match self.setting("preset", Preset::X4) {
                Preset::X1a if self.color_mode() == ColorMode::Rgb => Preset::X4,
                p => p,
            },
            crop_marks: self.setting("cropMarks", true),
            include_bleed: self.setting("includeBleed", true),
            image_ppi: self.setting("imagePpi", 0.0),
            jpeg_quality: self.setting("jpegQuality", 0),
            date_format: self.setting("dateFormat", DateFormat::default()),
            link_images: self.setting("linkImages", false),
            links: self.image_links(),
            palette: (*palette).clone(),
            can_undo: self.undo.can_undo(),
            can_redo: self.undo.can_redo(),
        };
        let old = self.checked.borrow().clone().filter(|_| kept.is_some());
        snap.preflight = preflight(&snap, old.as_deref());
        debug_assert!(
            snap.preflight == preflight(&snap, None),
            "kept issues differ from those checked again"
        );
        snap
    }

    pub fn render(&self, id: &str) -> Vec<Op> {
        let snap = self.snapshot();
        let sheets = || snap.pages.iter().chain(&snap.masters);
        let Some(p) = sheets().find(|p| p.id == id) else {
            return Vec::new();
        };
        let mut ops = vec![page_op(p)];
        self.draw_sheet(&snap, p, None, &mut ops);
        ops
    }

    pub fn plate(&self, id: &str, k: bool) -> Vec<Op> {
        let mut ops = recolor(&self.render(id), &|c, ink, _| {
            let [cyan, m, y, black] = ink.cmyk(c);
            let [r, g, b] = if k { [black; 3] } else { [cyan, m, y] };
            [1.0 - r, 1.0 - g, 1.0 - b, c[3]]
        });
        for op in &mut ops {
            if let Op::Image { image, .. } = op {
                *image |= if k { image::K } else { image::CMY };
            }
        }
        ops
    }

    #[cfg(feature = "io")]
    pub fn inks(&self, id: &str, ppi: f32) -> Option<crate::inks::Inks> {
        crate::io::inks(&self.job(&[id.to_string()]).pack(), ppi).ok().flatten()
    }

    pub fn printed(&self, id: &str) -> Option<u64> {
        let snap = self.snapshot();
        let p = snap.pages.iter().find(|p| p.id == id)?;
        let of = |id: &str| snap.pages.iter().chain(&snap.masters).find(|p| p.id == id).cloned();
        let spread = snap.spreads.iter().find(|s| s.contains(&p.id)).cloned();
        let from: Vec<_> = spread
            .unwrap_or_else(|| vec![p.id.clone()])
            .iter()
            .filter_map(|q| of(q))
            .flat_map(|q| [q.master.as_deref().and_then(of), Some(q)])
            .collect();
        let profile = crate::color::profile_key();
        let same = |a: &[Option<Rc<Page>>], b: &[Option<Rc<Page>>]| {
            a.len() == b.len()
                && a.iter().zip(b).all(|pair| match pair {
                    (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                    (a, b) => a.is_none() && b.is_none(),
                })
        };
        let key = || {
            let mut h = std::hash::DefaultHasher::new();
            std::hash::Hash::hash(&crate::encode(&self.print(&snap, p)), &mut h);
            crate::color::hash_profile(&mut h);
            std::hash::Hasher::finish(&h)
        };
        let kept =
            self.keys.borrow().get(id).filter(|k| k.1 == profile && same(&k.0, &from)).map(|k| k.2);
        if let Some(k) = kept {
            debug_assert_eq!(k, key(), "a kept print key differs from the page printed again");
            return Some(k);
        }
        let k = key();
        let mut keys = self.keys.borrow_mut();
        keys.retain(|id, _| snap.pages.iter().any(|p| p.id == *id));
        keys.insert(id.to_string(), (from, profile, k));
        Some(k)
    }

    pub fn png(&self, id: &str, ppi: f32) -> Option<Vec<u8>> {
        let snap = self.snapshot();
        let p = snap.pages.iter().find(|p| p.id == id)?;
        crate::raster::png(&self.print(&snap, p), ppi)
    }

    pub fn job(&self, ids: &[String]) -> Job {
        let snap = self.snapshot();
        let mut images: Vec<(String, [f32; 3])> = Vec::new();
        let pages = ids
            .iter()
            .filter_map(|id| snap.pages.iter().find(|p| p.id == *id))
            .map(|p| {
                let mut ops = self.print(&snap, p);
                for op in &mut ops {
                    if let Op::Image { image, .. } = op {
                        let flags = *image & image::FLAGS;
                        *image = flags
                            | image::reference(*image & !flags).map_or(image::NONE, |r| {
                                let at = images.iter().position(|i| *i == r);
                                at.unwrap_or_else(|| {
                                    images.push(r);
                                    images.len() - 1
                                }) as u32
                            });
                    }
                }
                ops
            })
            .collect();
        let settings = Output {
            preset: snap.preset,
            crop_marks: snap.crop_marks,
            bleed: snap.include_bleed,
            ppi: snap.raster_ppi as f32,
            image_ppi: snap.image_ppi as f32,
            jpeg_quality: snap.jpeg_quality,
            mode: snap.color_mode,
        };
        Job { meta: Meta { settings, instances: text::instances(), images }, pages }
    }

    #[cfg(feature = "io")]
    pub fn pdf(&self, title: &str, date: &str, indices: &[u32]) -> Res<Vec<u8>> {
        crate::io::pdf(&self.job(&self.ids(indices)).pack(), title, date)
    }

    #[cfg(feature = "io")]
    pub fn package(&self, title: &str, date: &str, indices: &[u32]) -> Res<Vec<u8>> {
        let (names, data) = self.package_files(title).into_iter().unzip();
        crate::io::package(&self.job(&self.ids(indices)).pack(), title, date, names, data)
    }

    #[cfg(feature = "io")]
    fn ids(&self, indices: &[u32]) -> Vec<String> {
        let snap = self.snapshot();
        indices.iter().filter_map(|&i| snap.pages.get(i as usize)).map(|p| p.id.clone()).collect()
    }

    pub fn package_files(&self, title: &str) -> Vec<(String, Vec<u8>)> {
        let saved = self.save();
        let used = self.used_images();
        let images = self.doc.get_map("images").get_value().into_map();
        let mut files = vec![
            (format!("{title}/{title}.satz"), saved),
            (format!("{title}/{title}.pdf"), vec![]),
        ];
        let fonts: std::collections::BTreeSet<u32> = self
            .flows()
            .values()
            .flat_map(|f| f.story.spans.iter().map(|s| text::font_id(s.attrs.font.as_ref())))
            .filter(|id| id & text::MISSING == 0)
            .collect();
        for id in fonts {
            let bytes = text::font_bytes(id);
            let Ok(face) = text::typeface(&bytes) else {
                continue;
            };
            let ext = if bytes.starts_with(b"OTTO") { "otf" } else { "ttf" };
            let name = face.name.replace(['/', '\\'], "-");
            files.push((format!("{title}/Fonts/{name}.{ext}"), bytes.to_vec()));
        }
        for (hash, v) in images.unwrap_or_default().iter() {
            if let (true, LoroValue::Binary(bytes)) = (used.contains(hash), v) {
                let ext = if bytes.starts_with(b"\x89PNG") { "png" } else { "jpg" };
                files.push((format!("{title}/Images/{hash}.{ext}"), bytes.to_vec()));
            }
        }
        for (hash, name) in self.image_links() {
            if let Some(id) = image::id(&hash) {
                let name = name.replace(['/', '\\'], "-");
                files.push((format!("{title}/Images/{name}"), image::bytes(id)));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for (path, _) in &mut files {
            let dot = path.rfind('.').filter(|&i| i > path.rfind('/').unwrap_or(0));
            let (stem, ext) = path.split_at(dot.unwrap_or(path.len()));
            #[expect(clippy::maybe_infinite_iter, reason = "a free name is always found")]
            let unique = (1..)
                .map(|n| match n {
                    1 => path.clone(),
                    _ => format!("{stem}-{n}{ext}"),
                })
                .find(|p| seen.insert(p.to_lowercase()))
                .unwrap();
            *path = unique;
        }
        files
    }

    pub(super) fn print(&self, snap: &Snapshot, p: &Page) -> Vec<Op> {
        let mut ops = vec![page_op(p)];
        let spread = snap.spreads.iter().find(|s| s.contains(&p.id));
        for q in spread.into_iter().flatten() {
            let q = snap.pages.iter().find(|o| o.id == *q).unwrap();
            let dx = q.x - p.x;
            let b = p.bleed;
            let window =
                (q.id != p.id).then_some([-b - dx, -b, p.width + 2.0 * b, p.height + 2.0 * b]);
            let mut own = Vec::new();
            self.draw_sheet(snap, q, window, &mut own);
            ops.extend(shift(own, dx as f32, 0.0));
        }
        ops
    }

    pub(super) fn draw_sheet(
        &self,
        snap: &Snapshot,
        p: &Page,
        window: Option<[f64; 4]>,
        ops: &mut Vec<Op>,
    ) {
        let into = |n: &Node, dx: f64, r: [f64; 4]| {
            let [x, y, w, h] = reach(n);
            x + dx < r[0] + r[2] && x + dx + w > r[0] && y < r[1] + r[3] && y + h > r[1]
        };
        if let Some(m) = p.master.as_ref().and_then(|m| snap.masters.iter().find(|s| s.id == *m)) {
            let (w, h, b) = (p.width, p.height, p.bleed);
            let half = match p.side {
                Some(Side::Left) => [-b, -b, w + b, h + 2.0 * b],
                Some(Side::Right) => [0.0, -b, w + b, h + 2.0 * b],
                None => [-b, -b, w + 2.0 * b, h + 2.0 * b],
            };
            let dx = master_dx(m, p);
            let mut layers = self.master_layers(m, p);
            if !layers.iter().any(|n| n.style.mask) {
                layers.retain(|n| into(n, dx, half) && window.is_none_or(|r| into(n, dx, r)));
            }
            let mut shown = Vec::new();
            draw_all(&layers, &mut shown, &snap.palette);
            let clip = p.side.is_some() && !shown.is_empty();
            if clip {
                let [x, y, w, h] = half.map(|v| v as f32);
                ops.push(Op::PushClip { path: rect(x, y, w, h), invert: false });
            }
            ops.extend(shift(shown, dx as f32, 0.0));
            if clip {
                ops.push(Op::PopClip);
            }
        }
        match window {
            Some(r) if !p.children.iter().any(|n| n.style.mask) => {
                for n in p.children.iter().filter(|n| into(n, 0.0, r)) {
                    draw(n, ops, &snap.palette);
                }
            }
            _ => draw_all(&p.children, ops, &snap.palette),
        }
    }

    pub(super) fn master_layers(&self, m: &Page, p: &Page) -> Vec<Rc<Node>> {
        let palette = self.palette();
        let mut modes = m.modes.clone();
        modes.extend(p.modes.clone());
        let Ok(id) = self.sheet(&m.id) else {
            return Vec::new();
        };
        let flows = self.flows();
        let mut layers: Vec<_> = self
            .children(id)
            .into_iter()
            .filter(|c| !p.detached.contains(&c.to_string()))
            .map(|c| Rc::new(self.snap(c, &modes, &palette, &flows)))
            .collect();
        if let Ok(page) = self.page(&p.id) {
            renumber(&mut layers, &self.number(page), &flows);
        }
        layers
    }

    pub(super) fn text_frame_of(&self, n: TreeID) -> TextFrame {
        let root = self.root(n);
        let kept = self.doc.get_pending_txn_len() == 0;
        let kept_one = self.frames.borrow().get(&n).filter(|_| kept).map(|f| f.1.clone());
        let frame = match kept_one {
            Some(f) if !cfg!(debug_assertions) => f,
            kept_one => {
                let f = TextFrame {
                    wrap: self.wrap_of(n),
                    ..from_loro(self.meta(n).get_value()).unwrap_or_default()
                };
                if let Some(k) = kept_one {
                    assert_eq!(k, f, "a kept text frame differs from the one read again");
                }
                if kept {
                    self.frames.borrow_mut().insert(n, (root, f.clone()));
                }
                f
            }
        };
        TextFrame {
            number: self.number(root),
            date: self.setting("dateFormat", DateFormat::default()).show(self.today.get()),
            ..frame
        }
    }

    pub(super) fn purge(&self) {
        let Some(nodes) = self.changed.lock().unwrap().clone() else {
            self.shown.take();
            self.frames.take();
            return;
        };
        let roots: HashSet<TreeID> = nodes.iter().map(|&n| self.root(n)).collect();
        self.shown.borrow_mut().retain(|r, _| !roots.contains(r));
        self.frames.borrow_mut().retain(|_, (r, _)| !roots.contains(r));
    }

    fn wrap_of(&self, n: TreeID) -> Vec<([f32; 4], bool)> {
        if self.is_cell(n) {
            return Vec::new();
        }
        let all = self.shown(self.root(n));
        let Some(i) = all.iter().position(|&(id, _)| id == n) else {
            return Vec::new();
        };
        let mut after = all[i + 1..].iter().filter(|(_, wraps)| *wraps).peekable();
        if after.peek().is_none() || self.layout(n).sizing.horizontal == Size::Hug {
            return Vec::new();
        }
        let back = geom::invert(self.turn(n));
        let [fx, fy, ..] = self.bounds(n);
        after
            .filter_map(|&(id, _)| {
                let m = self.meta(id);
                let jump = match value(&m, "wrap")?.into_string().ok()?.as_str() {
                    "around" => false,
                    "jump" => true,
                    _ => return None,
                };
                let [dx, dy] = [num(&m, "wrapOffsetX"), num(&m, "wrapOffsetY")];
                let [x, y, w, h] = self.bounds(id);
                let turn = self.turn(id);
                let corners = [[x, y], [x + w, y], [x, y + h], [x + w, y + h]]
                    .map(|p| geom::apply(back, geom::apply(turn, p)));
                let [x0, y0, x1, y1] = corners.iter().fold(
                    [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY],
                    |[a, b, c, e], &[px, py]| [a.min(px), b.min(py), c.max(px), e.max(py)],
                );
                Some((
                    [x0 - dx - fx, y0 - dy - fy, x1 + dx - fx, y1 + dy - fy].map(|v| v as f32),
                    jump,
                ))
            })
            .collect()
    }

    fn shown(&self, root: TreeID) -> Shown {
        fn walk(d: &Doc, id: TreeID, out: &mut Vec<(TreeID, bool)>) {
            let m = d.meta(id);
            if value(&m, "hidden") != Some(true.into()) {
                let wraps = value(&m, "wrap").is_some() && value(&m, ANCHORED).is_none();
                out.push((id, wraps));
                d.children(id).into_iter().for_each(|c| walk(d, c, out));
            }
        }
        let kept = self.doc.get_pending_txn_len() == 0;
        let kept_one = self.shown.borrow().get(&root).filter(|_| kept).cloned();
        if let Some(s) = &kept_one
            && !cfg!(debug_assertions)
        {
            return s.clone();
        }
        let mut out = Vec::new();
        walk(self, root, &mut out);
        let out = Rc::new(out);
        if let Some(s) = kept_one {
            assert_eq!(s, out, "kept shown layers differ from those walked again");
        }
        if kept {
            self.shown.borrow_mut().insert(root, out.clone());
        }
        out
    }

    pub(super) fn number(&self, root: TreeID) -> String {
        if self.numbers.borrow().is_none() {
            let mut out = HashMap::new();
            let mut s = Section { start: 1, ..Section::default() };
            let mut n = 1;
            for p in self.pages() {
                if let Some(x) = self.section(p) {
                    n = x.start;
                    s = x;
                }
                out.insert(p, s.label(n));
                n += 1;
            }
            self.numbers.replace(Some(out));
        }
        match self.numbers.borrow().as_ref().unwrap().get(&root) {
            Some(n) => n.clone(),
            None => prefix(&self.name(root)),
        }
    }

    pub fn master_hit(&self, page: &str, x: f64, y: f64, tolerance: f64) -> Option<String> {
        let snap = self.snapshot();
        let p = snap.pages.iter().find(|p| p.id == page)?;
        let m = snap.masters.iter().find(|m| Some(&m.id) == p.master.as_ref())?;
        let within = match p.side {
            Some(Side::Left) => x <= p.width,
            Some(Side::Right) => x >= 0.0,
            None => true,
        };
        let mut path = Vec::new();
        if within {
            let x = x - master_dx(m, p);
            hit(&self.master_layers(m, p), x, y, tolerance, true, &mut path);
        }
        path.into_iter().next()
    }

    pub fn hit(&self, page: &str, x: f64, y: f64, tolerance: f64) -> Vec<String> {
        let mut path = Vec::new();
        let snap = self.snapshot();
        if let Some(p) = snap.pages.iter().chain(&snap.masters).find(|p| p.id == page) {
            hit(&p.children, x, y, tolerance, true, &mut path);
        }
        path
    }

    fn reflow(&self, n: &mut Node, flows: &HashMap<TreeID, Flow>) -> Option<()> {
        match &mut n.kind {
            Kind::Text { .. } => {
                let id = TreeID::try_from(n.id.as_str()).ok()?;
                let f = flows.get(&id)?;
                let frame = self.text_frame_of(id);
                if self.meta(id).get("name").is_none() {
                    n.name = text_or_cell_name(f.lead(), &frame, n.cell);
                }
                n.kind = flowed(f, frame);
            }
            Kind::Group { children } | Kind::Frame { children, .. } => {
                for c in children {
                    self.reflow(Rc::make_mut(c), flows)?;
                }
            }
            Kind::Shape(_) => {}
        }
        Some(())
    }

    pub(super) fn snap(
        &self,
        id: TreeID,
        inherited: &Modes,
        palette: &Palette,
        flows: &HashMap<TreeID, Flow>,
    ) -> Node {
        let m = self.meta(id);
        let v = m.get_deep_value();
        let modes = self.modes(id);
        let mut active_modes = inherited.clone();
        active_modes.extend(modes.clone());
        let children = || {
            self.children(id)
                .into_iter()
                .map(|c| Rc::new(self.snap(c, &active_modes, palette, flows)))
                .collect()
        };
        let kind = match self.kind(id) {
            Some(NodeKind::Text) => {
                if let Some(f) = flows.get(&id) {
                    flowed(f, self.text_frame_of(id))
                } else {
                    let v = serde_json::to_value(&v).unwrap_or_default();
                    let content = Story {
                        text: v["text"].as_str().unwrap_or_default().into(),
                        spans: self.spans(id, &v, &Scope { palette, modes: &active_modes }),
                    };
                    let frame = self.text_frame_of(id);
                    let bounds = self.bounds(id).map(|v| v as f32);
                    let placed = text::set(&content.text, &content.spans, bounds, &frame, 0).0;
                    Kind::Text {
                        content: Rc::new(content),
                        frame: Box::new(frame),
                        story: id.to_string(),
                        prev: None,
                        next: None,
                        overset: None,
                        placed: Rc::new(placed),
                    }
                }
            }
            Some(NodeKind::Group) => Kind::Group { children: children() },
            Some(NodeKind::Frame) => Kind::Frame {
                clip: field(&v, "clip") == Some(true),
                radius: field(&v, "radius").unwrap_or_default(),
                corners: field(&v, "corners").unwrap_or_default(),
                children: children(),
            },
            _ => Kind::Shape(
                from_loro(v.clone()).unwrap_or(Shape::Rect { radius: 0.0, corners: vec![] }),
            ),
        };
        let style: Style = from_loro(v.clone()).unwrap_or_default();
        let cell: Option<[usize; 4]> = field(&v, CELL);
        let name = field(&v, "name").unwrap_or_else(|| match flows.get(&id) {
            Some(f) => text_or_cell_name(f.lead(), &self.text_frame_of(id), cell),
            None => untitled(&kind, &style),
        });
        let [x, y, w, h] = self.bounds(id);
        let own = self.outer(id);
        let bounds = match &kind {
            Kind::Group { children } => union(children.iter().map(|c| c.bounds)),
            Kind::Frame { clip: false, children, .. } => {
                union([own].into_iter().chain(children.iter().map(|c| c.bounds)))
            }
            _ => own,
        };
        let frame = [x, y, w, h].map(|v| v as f32);
        let (outline, area) = match &kind {
            Kind::Shape(shape) => {
                let path = outline(shape, frame);
                let area = match shape {
                    Shape::Path { areas, .. } if !areas.is_empty() => {
                        let at = geom::map(areas, |[u, v]| {
                            [frame[0] + u * frame[2], frame[1] + v * frame[3]]
                        });
                        Some(boolean::areas(&path, &at).unwrap_or_default())
                    }
                    _ => None,
                };
                (path, area)
            }
            Kind::Frame { radius, corners, .. } => {
                let r = Shape::Rect { radius: *radius, corners: corners.clone() };
                (outline(&r, frame), None)
            }
            _ => (Vec::new(), None),
        };
        Node {
            outline,
            area,
            id: id.to_string(),
            name,
            x,
            y,
            w,
            h,
            bounds,
            modes,
            active_modes,
            bindings: self.bindings(id),
            override_of: field(&v, OVERRIDE_OF),
            hidden: field(&v, "hidden") == Some(true),
            locked: field(&v, "locked") == Some(true),
            keep_ratio: field(&v, "keepRatio") == Some(true),
            rotation: field(&v, "rotation").unwrap_or(0.0),
            wrap: field(&v, "wrap").unwrap_or_default(),
            anchored: field(&v, ANCHORED),
            table: self.table(id),
            cell,
            wrap_offset_x: field(&v, "wrapOffsetX").unwrap_or(0.0),
            wrap_offset_y: field(&v, "wrapOffsetY").unwrap_or(0.0),
            ppi: style
                .fills
                .iter()
                .filter(|f| f.visible)
                .filter_map(|f| f.ppi(w, h))
                .reduce(f64::min),
            layout: from_loro(v).unwrap_or_default(),
            style,
            kind,
        }
    }

    pub(super) fn spans(&self, id: TreeID, node: &serde_json::Value, s: &Scope) -> Vec<Span> {
        let resolve = |marks: serde_json::Map<String, serde_json::Value>| -> Attrs {
            let mut m = node.as_object().cloned().unwrap_or_default();
            let style = (marks.get("grep").or(marks.get("textStyle"))).or(m.get("textStyle"));
            let style = style.and_then(|v| v.as_str()).unwrap_or_default();
            if let Some(st) = s.palette.text_styles.iter().find(|t| t.id == style) {
                m.extend(st.values(s));
            }
            m.extend(marks);
            let mut a: Attrs =
                serde_json::from_value(serde_json::Value::Object(m)).unwrap_or_default();
            if !a.object.is_empty() {
                a.object_size = self.object_size(&a.object);
            }
            a.hidden = s.value(&a.condition) == Some(&Value::Boolean(false));
            a
        };
        let mut known: HashMap<String, Attrs> = HashMap::new();
        let mut attrs = |marks: &Marks| -> Attrs {
            let key = serde_json::Value::Object(marks.clone()).to_string();
            known.entry(key).or_insert_with(|| resolve(marks.clone())).clone()
        };
        let mut pieces: Vec<(String, Marks)> = Vec::new();
        for d in self.text(id).map_or_default(|t| t.to_delta()) {
            let TextDelta::Insert { insert, attributes } = d else {
                continue;
            };
            let marks = serde_json::to_value(attributes.unwrap_or_default())
                .ok()
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default();
            pieces.extend(insert.split_inclusive('\n').map(|p| (p.into(), marks.clone())));
        }
        let mut patterns = HashMap::new();
        let mut out: Vec<Span> = Vec::new();
        let mut rest = &pieces[..];
        while !rest.is_empty() {
            let n = rest.iter().position(|(t, _)| t.ends_with('\n')).map_or(rest.len(), |i| i + 1);
            let (para, tail) = rest.split_at(n);
            rest = tail;
            let p = attrs(&para[0].1);
            let grep = (s.palette.text_styles.iter())
                .find(|t| t.id == p.text_style)
                .map_or(&[][..], |t| &t.grep);
            for (piece, marks) in matched(para, &p.text_style, grep, &mut patterns) {
                let attrs = attrs(&marks);
                let a = Attrs {
                    text_align: p.text_align,
                    paragraph_spacing: p.paragraph_spacing,
                    paragraph_indent: p.paragraph_indent,
                    indent_left: p.indent_left,
                    indent_right: p.indent_right,
                    space_before: p.space_before,
                    hyphenate: p.hyphenate,
                    lang: p.lang,
                    drop_lines: p.drop_lines,
                    drop_chars: p.drop_chars,
                    keep_lines: p.keep_lines,
                    keep_together: p.keep_together,
                    keep_next: p.keep_next,
                    tabs: p.tabs.clone(),
                    list: p.list,
                    shading: p.shading.clone(),
                    ..attrs
                };
                let len = piece.encode_utf16().count();
                match out.last_mut() {
                    Some(l) if l.attrs == a => l.len += len,
                    _ => out.push(Span { len, attrs: a }),
                }
            }
        }
        if out.is_empty() {
            out.push(Span { len: 0, attrs: resolve(serde_json::Map::new()) });
        }
        out
    }
}

type Marks = serde_json::Map<String, serde_json::Value>;

fn matched(
    para: &[(String, Marks)],
    style: &str,
    grep: &[Grep],
    patterns: &mut HashMap<String, Option<regex::Regex>>,
) -> Vec<(String, Marks)> {
    if grep.is_empty() {
        return para.to_vec();
    }
    let text: String = para.iter().map(|(t, _)| t.as_str()).collect();
    let mut by = vec![None; text.len()];
    for g in grep {
        let re = (patterns.entry(g.pattern.clone()))
            .or_insert_with(|| regex::Regex::new(&g.pattern).ok());
        for m in re.iter().flat_map(|r| r.find_iter(text.trim_end_matches('\n'))) {
            by[m.range()].fill(Some(g.style.as_str()));
        }
    }
    let mut out = Vec::new();
    let mut at = 0;
    for (t, marks) in para {
        let mine = marks.get("textStyle").is_none_or(|v| v.as_str() == Some(style));
        let mut from = 0;
        while from < t.len() {
            let st = by[at + from].filter(|_| mine);
            let to =
                (from..t.len()).find(|&i| by[at + i].filter(|_| mine) != st).unwrap_or(t.len());
            let mut m = marks.clone();
            if let Some(st) = st {
                m.insert("grep".into(), st.into());
            }
            out.push((t[from..to].to_string(), m));
            from = to;
        }
        at += t.len();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::tests::*;

    #[test]
    fn the_kept_print_keys_are_those_printed_afresh() {
        random_commands(2, 300, |d| {
            for p in &d.snapshot().pages {
                let kept = d.printed(&p.id);
                d.keys.take();
                assert_eq!(kept, d.printed(&p.id));
            }
        });
    }

    #[test]
    fn png_shows_the_trim_box_on_white_paper() {
        let (mut d, p) = empty();
        let red = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 36.0, 72.0]);
        let solid = Props {
            fills: Some(vec![Fill { color: Color::Rgb(0xff0000ff), ..Fill::default() }]),
            ..Props::default()
        };
        set(&mut d, &red, solid);
        let png = d.png(&p, 72.0).unwrap();
        let mut r = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
        let mut px = vec![0; r.output_buffer_size().unwrap()];
        r.next_frame(&mut px).unwrap();
        let page = &d.snapshot().pages[0];
        assert_eq!(
            (r.info().width, r.info().height),
            (page.width.ceil() as u32, page.height.ceil() as u32)
        );
        let w = r.info().width as usize;
        assert_eq!(px[(10 * w + 10) * 4..][..4], [255, 0, 0, 255]);
        assert_eq!(px[(10 * w + 50) * 4..][..4], [255, 255, 255, 255]);
    }

    #[test]
    fn hit_returns_the_topmost_node_under_the_point() {
        let (mut d, p) = empty();
        let a = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let b = create(&mut d, &p, NewKind::Rect, [5.0, 5.0, 10.0, 10.0]);
        assert_eq!(hits(&d, 7.0, 7.0, 0.0), [b]);
        assert_eq!(hits(&d, 2.0, 2.0, 0.0), [a]);
        assert_eq!(hits(&d, 20.0, 2.0, 0.0), [] as [std::string::String; 0]);
    }

    #[test]
    fn hit_returns_the_path_down_to_the_deepest_node() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 100.0, 100.0]);
        let a = create(&mut d, &f, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let b = create(&mut d, &f, NewKind::Rect, [50.0, 50.0, 10.0, 10.0]);
        let g =
            d.apply(Command::Group { ids: vec![a.clone(), b], frame: false }).unwrap().remove(0);
        assert_eq!(hits(&d, 5.0, 5.0, 0.0), [f.clone(), g.clone(), a]);
        assert_eq!(hits(&d, 30.0, 30.0, 0.0), [f]);
    }

    #[test]
    fn clipped_content_is_only_hit_inside_its_frame() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 10.0, 10.0]);
        let a = create(&mut d, &f, NewKind::Rect, [5.0, 5.0, 20.0, 20.0]);
        assert_eq!(hits(&d, 15.0, 15.0, 0.0), [] as [std::string::String; 0]);
        assert_eq!(hits(&d, 8.0, 8.0, 0.0), [f.clone(), a.clone()]);
        d.apply(Command::Set {
            id: f.clone(),
            props: Props { clip: Some(false), ..Props::default() },
        })
        .unwrap();
        assert_eq!(hits(&d, 15.0, 15.0, 0.0), [f, a]);
    }

    #[test]
    fn a_frame_with_a_radius_clips_along_its_rounded_outline() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 40.0, 30.0]);
        create(&mut d, &f, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        set(&mut d, &f, Props { radius: Some(5.0), ..Props::default() });
        let clip = page_ops(&d).into_iter().find_map(|o| match o {
            Op::PushClip { path, .. } => Some(path),
            _ => None,
        });
        let round = outline(&Shape::Rect { radius: 5.0, corners: vec![] }, [0.0, 0.0, 40.0, 30.0]);
        assert_eq!(clip, Some(round));
    }

    #[test]
    fn render_emits_items_and_clips_frame_children() {
        let ops = page_ops(&Doc::sample());
        assert!(matches!(ops[0], Op::Page { .. }));
        assert_eq!(ops.iter().filter(|o| **o == Op::EndItem).count(), 11);
        assert!(ops.iter().any(|o| matches!(o, Op::GlyphRun { .. })));
        let at = |f: fn(&Op) -> bool| ops.iter().position(f).unwrap();
        assert!(
            at(|o| matches!(o, Op::PushClip { invert: false, .. })) < at(|o| *o == Op::PopClip)
        );
        assert!(at(|o| *o == Op::BeginMask) < at(|o| *o == Op::PopMask));
        assert!(ops.iter().any(|o| matches!(o, Op::PushLayer { blur, .. } if *blur > 0.0)));
        assert_eq!(Doc::sample().render("9@9"), [] as [crate::display_list::Op; 0]);
    }

    #[test]
    fn a_flattened_shape_is_a_path_along_its_outline() {
        let (mut d, p) = empty();
        let r = create(&mut d, &p, NewKind::Rect, [10.0, 20.0, 40.0, 30.0]);
        set(&mut d, &r, Props { radius: Some(5.0), ..Props::default() });
        let fills = |d: &Doc| {
            page_ops(d)
                .into_iter()
                .filter_map(|o| match o {
                    Op::FillPath { path, .. } => Some(path),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let before = fills(&d);
        let path = d.path_of(&r).unwrap();
        d.apply(Command::Flatten { id: r.clone() }).unwrap();
        assert_eq!(d.path_of(&r).unwrap(), path);
        assert!(matches!(page(&d).children[0].kind, Kind::Shape(Shape::Path { .. })));
        let after = fills(&d);
        assert_eq!(before.len(), after.len());
        for (a, b) in before.concat().iter().zip(after.concat()) {
            assert!((a - b).abs() < 1e-3, "{a} {b}");
        }
        assert_eq!(
            d.apply(Command::Flatten { id: p.clone() }).err(),
            Some(Error::NotALayer { id: p })
        );
    }

    #[test]
    fn flipping_a_group_mirrors_its_layers_across_its_centre() {
        let (mut d, p) = empty();
        let r = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let s = create(&mut d, &p, NewKind::Star, [30.0, 0.0, 10.0, 20.0]);
        set(
            &mut d,
            &r,
            Props {
                rotation: Some(30.0),
                corners: Some(vec![1.0, 2.0, 3.0, 4.0]),
                ..Props::default()
            },
        );
        let g = d
            .apply(Command::Group { ids: vec![r.clone(), s.clone()], frame: false })
            .unwrap()
            .remove(0);
        d.apply(Command::Flip { id: g.clone(), vertical: false }).unwrap();
        let pg = page(&d);
        let [a, b] = children(&pg.children[0]) else {
            panic!("not a group of 2");
        };
        assert_eq!(frame(a), [30.0, 0.0, 10.0, 10.0]);
        assert_eq!(a.rotation, -30.0);
        assert!(
            matches!(&a.kind, Kind::Shape(Shape::Rect { corners, .. }) if corners == &[2.0, 1.0, 4.0, 3.0])
        );
        assert_eq!(frame(b), [0.0, 0.0, 10.0, 20.0]);
        assert!(matches!(b.kind, Kind::Shape(Shape::Star { .. })));
        d.apply(Command::Flip { id: s, vertical: true }).unwrap();
        let pg = page(&d);
        let Kind::Shape(Shape::Path { path, .. }) = &children(&pg.children[0])[1].kind else {
            panic!("an odd star flipped upside down is a path");
        };
        assert_eq!(path[..3], [MOVE, 0.5, 1.0]);
    }

    #[test]
    fn a_rotated_layer_is_drawn_and_hit_turned_around_its_centre() {
        let (mut d, p) = empty();
        let r = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 20.0, 4.0]);
        set(&mut d, &r, Props { rotation: Some(90.0), ..Props::default() });
        assert_eq!(hits(&d, 10.0, 10.0, 0.0), std::slice::from_ref(&r));
        assert_eq!(hits(&d, 18.0, 2.0, 0.0), [] as [std::string::String; 0]);
        let ops = page_ops(&d);
        let Some(Op::PushTransform { transform }) =
            ops.iter().find(|o| matches!(o, Op::PushTransform { .. }))
        else {
            panic!("no transform");
        };
        let [a, b, c, dd, e, f] = *transform;
        let (x, y) = (a * 20.0 + c * 2.0 + e, b * 20.0 + dd * 2.0 + f);
        assert!((x - 10.0).abs() < 1e-4 && (y + 8.0).abs() < 1e-4, "{x} {y}");
        assert!(ops.contains(&Op::PopTransform));
        let moved = shift(ops.clone(), 5.0, 0.0);
        let Some(Op::PushTransform { transform: t }) =
            moved.iter().find(|o| matches!(o, Op::PushTransform { .. }))
        else {
            panic!("no transform");
        };
        assert!((t[0] * 25.0 + t[2] * 2.0 + t[4] - 15.0).abs() < 1e-4);

        d.apply(Command::Flatten { id: r.clone() }).unwrap();
        let n = &page(&d).children[0];
        assert_eq!(n.rotation, 0.0);
        assert!(frame(n).iter().zip([8.0, -8.0, 4.0, 20.0]).all(|(a, b)| (a - b).abs() < 1e-3));
        assert_eq!(hits(&d, 10.0, 10.0, 0.0), [r]);
    }

    #[test]
    fn shapes_are_hit_on_their_outline_not_their_box() {
        let (mut d, p) = empty();
        let e = create(&mut d, &p, NewKind::Ellipse, [0.0, 0.0, 10.0, 10.0]);
        assert_eq!(hits(&d, 5.0, 5.0, 0.0), [e]);
        assert_eq!(hits(&d, 0.5, 0.5, 0.0), [] as [std::string::String; 0]);

        let l = create(&mut d, &p, NewKind::Line, [0.0; 4]);
        d.apply(Command::SetPath { id: l.clone(), path: vec![MOVE, 20.0, 10.0, LINE, 10.0, 0.0] })
            .unwrap();
        let n = &page(&d).children[1];
        assert_eq!((frame(n), n.name.as_str()), ([10.0, 0.0, 10.0, 10.0], "Line"));
        assert_eq!(hits(&d, 15.0, 6.0, 0.5), [l]);
        assert_eq!(hits(&d, 12.0, 8.0, 0.5), [] as [std::string::String; 0]);
        assert_eq!(hits(&d, 15.0, 6.0, 0.0), [] as [std::string::String; 0]);
    }

    #[test]
    fn arrows_add_a_head_to_the_stroke() {
        let (mut d, p) = empty();
        let id = create(&mut d, &p, NewKind::Line, [0.0, 0.0, 10.0, 0.0]);
        set(&mut d, &id, Props { arrow_end: Some(true), ..Props::default() });
        let Op::StrokePath { path, .. } = &page_ops(&d)[2] else {
            panic!("no stroke");
        };
        assert_eq!(path[..6], [MOVE, 0.0, 0.0, LINE, 10.0, 0.0]);
        assert_eq!(path[6..], [MOVE, 5.0, -5.0, LINE, 10.0, 0.0, LINE, 5.0, 5.0]);
    }

    #[test]
    fn opacity_blend_and_effects_wrap_the_node_in_a_layer() {
        let (mut d, p) = empty();
        let r = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        assert!(!page_ops(&d).iter().any(|o| matches!(o, Op::PushLayer { .. })));
        set(
            &mut d,
            &r,
            Props {
                opacity: Some(0.5),
                effects: Some(vec![
                    Effect::default(),
                    Effect { kind: EffectKind::Blur, radius: 4.0, ..Effect::default() },
                    Effect { visible: false, ..Effect::default() },
                ]),
                ..Props::default()
            },
        );
        let ops = page_ops(&d);
        let Op::PushLayer { opacity, blur, shadows, .. } = &ops[1] else {
            panic!("no layer");
        };
        assert_eq!((*opacity, *blur, shadows.len()), (0.5, 2.0, 1));
        assert_eq!(shadows[0].offset, [0.0, 3.0]);
        assert_eq!(shadows[0].blur, 3.0);
        assert_eq!(ops.last(), Some(&Op::PopLayer));
    }

    #[test]
    fn a_mask_masks_the_siblings_below_it() {
        let (mut d, p) = empty();
        let [b, c, m, a] = [0; 4].map(|_| create(&mut d, &p, NewKind::Ellipse, [0.0; 4]));
        set(&mut d, &m, Props { mask: Some(true), ..Props::default() });
        let ops = page_ops(&d);
        let kinds: Vec<_> =
            ops[1..].iter().filter(|o| !matches!(o, Op::FillPath { .. } | Op::EndItem)).collect();
        let key = |id: &String| {
            id.bytes().fold(0x811c9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x01000193))
        };
        let item = |id| Op::BeginItem { item: key(id) };
        assert_eq!(
            kinds,
            [
                &Op::BeginMask,
                &item(&m),
                &Op::EndMask,
                &item(&b),
                &item(&c),
                &Op::PopMask,
                &item(&a),
            ]
        );
    }

    #[test]
    fn masking_several_layers_wraps_them_in_a_mask_group_under_the_highest() {
        let (mut d, p) = empty();
        let [a, b, c] = [0; 3].map(|_| create(&mut d, &p, NewKind::Rect, [0.0; 4]));
        let g = d.apply(Command::Mask { ids: vec![c.clone(), b.clone()] }).unwrap().remove(0);
        let pg = page(&d);
        assert_eq!(ids(&pg.children), [a.clone(), g.clone()]);
        assert_eq!(pg.children[1].name, "Mask group");
        let kids = children(&pg.children[1]);
        assert_eq!(ids(kids), [b.clone(), c]);
        assert_eq!((kids[0].style.mask, kids[1].style.mask), (false, true));

        assert_eq!(
            d.apply(Command::Mask { ids: vec![a.clone()] }).unwrap(),
            std::slice::from_ref(&a)
        );
        assert!(page(&d).children[0].style.mask);
        d.apply(Command::Mask { ids: vec![a] }).unwrap();
        assert!(!page(&d).children[0].style.mask);
        d.apply(Command::Undo).unwrap();
        d.apply(Command::Undo).unwrap();
        d.apply(Command::Undo).unwrap();
        assert_eq!(page(&d).children.len(), 3);
    }

    #[test]
    fn masked_layers_are_hit_only_inside_the_mask() {
        let (mut d, p) = empty();
        let below = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let m = create(&mut d, &p, NewKind::Ellipse, [0.0, 0.0, 10.0, 10.0]);
        d.apply(Command::Mask { ids: vec![m] }).unwrap();
        assert_eq!(hits(&d, 5.0, 5.0, 0.0), [below]);
        assert_eq!(hits(&d, 0.5, 0.5, 0.0), [] as [std::string::String; 0]);
        let above = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        assert_eq!(hits(&d, 0.5, 0.5, 0.0), [above]);
    }

    #[test]
    fn gradients_map_the_unit_box_into_the_frame_with_their_stops_in_order() {
        let (mut d, p) = empty();
        let r = create(&mut d, &p, NewKind::Rect, [10.0, 20.0, 100.0, 50.0]);
        set(
            &mut d,
            &r,
            Props {
                fills: Some(vec![Fill {
                    kind: FillKind::Linear,
                    transform: [0.0, 1.0, -1.0, 0.0, 0.5, 0.0],
                    stops: vec![
                        FillStop { at: 0.8, color: WHITE.into() },
                        FillStop { at: 0.2, color: BLACK.into() },
                    ],
                    ..Fill::default()
                }]),
                ..Props::default()
            },
        );
        let Op::FillPath { paint: Paint::Linear { transform, stops, .. }, .. } = &page_ops(&d)[2]
        else {
            panic!("no gradient");
        };
        assert_eq!(*transform, [0.0, 50.0, -100.0, 0.0, 60.0, 20.0]);
        assert_eq!(stops.iter().map(|s| s.at).collect::<Vec<_>>(), [0.2, 0.8]);
        assert_eq!(stops[1].color, [1.0; 4]);
    }

    #[test]
    fn preflight_reports_overset_missing_fonts_short_bleeds_and_rgb_in_cmyk() {
        let (mut d, p) = empty();
        facing(&mut d, false);
        let Page { width: w, height: h, bleed: b, .. } = *page(&d);
        let bleeds = create(&mut d, &p, NewKind::Rect, [-b, -b, w + 2.0 * b, 20.0]);
        let short = create(&mut d, &p, NewKind::Rect, [0.0, 50.0, 20.0, 20.0]);
        let inside = create(&mut d, &p, NewKind::Rect, [20.0, 100.0, 20.0, 20.0]);
        create(&mut d, &p, NewKind::Rect, [w + 50.0, h - 20.0, 20.0, 20.0]);
        let t = fixed_text(&mut d, &p, [20.0, 200.0, 40.0, 12.0]);
        set_text(&mut d, &t, SAMPLE);
        let gone = Typeface {
            name: "Gone Sans".into(),
            family: "Gone Sans".into(),
            style: "Regular".into(),
            hash: "0123456789abcdef".into(),
        };
        format(&mut d, &t, None, in_font(gone)).unwrap();
        let font = Problem::MissingFont { font: "Gone Sans".into() };
        let words = SAMPLE[d.frame_range(&t).unwrap()[1]..].split_whitespace().count();
        assert!(words > 0);
        assert_eq!(
            problems(&d),
            [
                (short.clone(), Problem::ShortOfBleed),
                (t.clone(), Problem::Overset { words }),
                (t.clone(), font),
            ]
        );
        let inks = |kind| Props {
            fills: Some(vec![Fill {
                kind,
                stops: vec![FillStop { at: 0.0, color: process(0.0, 0.0, 0.0, 1.0) }; 2],
                ..Fill::default()
            }]),
            effects: Some(vec![Effect { kind: EffectKind::Blur, ..Effect::default() }]),
            ..Props::default()
        };
        let gradient = create(&mut d, &p, NewKind::Rect, [20.0, 150.0, 20.0, 20.0]);
        set(&mut d, &gradient, inks(FillKind::Linear));
        cmyk(&mut d);
        for id in [&bleeds, &short, &inside, &t] {
            set(&mut d, id, rgb_fill());
        }
        assert!(!problems(&d).contains(&(gradient, Problem::Rgb)));
        let rgb: Vec<_> =
            problems(&d).into_iter().filter(|i| i.1 == Problem::Rgb).map(|i| i.0).collect();
        assert!([bleeds, short, inside, t].iter().all(|id| rgb.contains(id)));
    }

    #[test]
    fn pasted_line_breaks_break_lines_and_glyphs_the_font_lacks_are_a_problem() {
        let (mut d, p) = empty();
        let t = fixed_text(&mut d, &p, [20.0, 20.0, 400.0, 400.0]);
        set_text(&mut d, &t, "a\r\nb\u{2028}c\u{b}d\u{0}\te\u{18}");
        let content = |d: &Doc| match &page(d).children[0].kind {
            Kind::Text { content, .. } => content.text.clone(),
            _ => unreachable!(),
        };
        assert_eq!(content(&d), "a\nb\nc\nd\te\u{18}");
        assert_eq!(problems(&d), []);
        set_text(&mut d, &t, "a 漢");
        assert_eq!(problems(&d), [(t.clone(), Problem::MissingGlyph { character: "漢".into() })]);
        set_text(&mut d, &t, "a\u{ad}b\u{200b}c");
        assert_eq!(problems(&d), []);
        set_text(&mut d, &t, &format!("a {} {}", "b".repeat(20), " ".repeat(300)));
        assert_eq!(problems(&d), []);
        let narrow = fixed_text(&mut d, &p, [20.0, 440.0, 60.0, 80.0]);
        set_text(&mut d, &narrow, &format!("a {} b", "b".repeat(20)));
        assert_eq!(problems(&d), [(narrow, Problem::Wide)]);
    }

    #[test]
    fn preflight_reports_colors_out_of_gamut_ink_over_the_limit_and_layers_near_the_trim_where_they_show()
     {
        let (mut d, p) = empty();
        facing(&mut d, false);
        let solid = |color| Props {
            fills: Some(vec![Fill { color, ..Fill::default() }]),
            ..Props::default()
        };
        let near = create(&mut d, &p, NewKind::Rect, [5.0, 100.0, 20.0, 20.0]);
        let red = create(&mut d, &p, NewKind::Rect, [50.0, 100.0, 20.0, 20.0]);
        let dark = create(&mut d, &p, NewKind::Rect, [100.0, 100.0, 20.0, 20.0]);
        set(&mut d, &near, solid(process(0.0, 0.0, 0.0, 1.0)));
        set(&mut d, &red, solid(Color::Rgb(0xff0000ff)));
        set(&mut d, &dark, solid(process(1.0, 1.0, 1.0, 1.0)));
        assert_eq!(problems(&d), [(near.clone(), Problem::NearTrim { distance: 5.0 })]);
        let turned = create(&mut d, &p, NewKind::Rect, [3.0, 150.0, 20.0, 20.0]);
        set(&mut d, &turned, Props { rotation: Some(45.0), ..Props::default() });
        assert!(problems(&d).contains(&(turned, Problem::ShortOfBleed)));
        cmyk(&mut d);
        set(&mut d, &red, solid(Color::Rgb(0xff0000ff)));
        let found = problems(&d);
        assert!(found.contains(&(red.clone(), Problem::Gamut)));
        assert!(found.contains(&(dark.clone(), Problem::Ink { ink: 400.0 })));
        assert_eq!(found.iter().filter(|i| i.0 == near).count(), 1);
        let limit = |ink_limit| {
            Command::SetDocument(Settings { ink_limit: Some(ink_limit), ..Settings::default() })
        };
        d.apply(limit(400.0)).unwrap();
        assert!(!problems(&d).iter().any(|i| i.0 == dark));
        assert_eq!(d.apply(limit(401.0)).err(), Some(Error::InkLimit));
        assert_eq!(d.build_snapshot().ink_limit, 400.0);
    }

    #[test]
    fn pages_rasterize_the_coverage_of_each_ink_and_the_colors_out_of_gamut() {
        let (mut d, p) = empty();
        let Page { width, height, bleed, .. } = *page(&d);
        let solid = |color| Props {
            fills: Some(vec![Fill { color, ..Fill::default() }]),
            ..Props::default()
        };
        let dark = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 72.0, 72.0]);
        set(&mut d, &dark, solid(process(0.5, 0.0, 0.0, 1.0)));
        let orange = swatch(&mut d, "Orange", process(0.0, 0.5, 1.0, 0.0), true).unwrap();
        let spot = create(&mut d, &p, NewKind::Rect, [0.0, 144.0, 72.0, 72.0]);
        set(&mut d, &spot, solid(bound(&orange, 0.5)));
        let red = create(&mut d, &p, NewKind::Rect, [144.0, 0.0, 72.0, 72.0]);
        set(&mut d, &red, solid(Color::Rgb(0xff0000ff)));
        cmyk(&mut d);
        let inks = d.inks(&p, 10.0).unwrap();
        let px = |v: f64| (v * 10.0 / 72.0) as u32;
        let size = |v: f64| (v * 10.0 / 72.0).ceil() as u32;
        assert_eq!(
            (inks.width(), inks.height()),
            (size(width + 2.0 * bleed), size(height + 2.0 * bleed))
        );
        assert_eq!(inks.spots(), ["Orange"]);
        let max = inks.max();
        assert_eq!(max.len(), 5);
        assert!((max[3] - 100.0).abs() < 1.0 && (max[4] - 50.0).abs() < 1.0);
        let at =
            |x: f64, y: f64| (px(y + bleed + 36.0) * inks.width() + px(x + bleed + 36.0)) as usize;
        let coverage = inks.coverage();
        assert!((coverage[at(0.0, 0.0)] - 150.0).abs() < 1.0);
        assert!((coverage[at(0.0, 144.0)] - 50.0).abs() < 1.0);
        let image = inks.image(0b1111, vec![], 120.0, true, true);
        assert_eq!(image[at(0.0, 0.0) * 4..][..4], [204, 47, 131, 255]);
        assert_ne!(image[at(144.0, 0.0) * 4 + 3], 0);
        assert_eq!(image[at(0.0, 144.0) * 4 + 3], 0);
        let black = inks.image(0b1000, vec!["Orange".into()], 400.0, false, false);
        let [r, g, b, _] = black[at(0.0, 0.0) * 4..][..4] else { unreachable!() };
        assert!(r < 80 && g < 80 && b < 80);
        assert!(black[at(0.0, 144.0) * 4] > 240);
        let orange = inks.image(0b1000, vec!["Other".into()], 400.0, false, false);
        assert_eq!(orange[at(0.0, 144.0) * 4 + 3], 0);
    }

    #[test]
    fn an_overprinting_fill_leaves_the_inks_under_it() {
        let (mut d, p) = empty();
        let fill = |color, overprint| Props {
            fills: Some(vec![Fill { color, ..Fill::default() }]),
            overprint_fill: Some(overprint),
            ..Props::default()
        };
        let cyan = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 144.0, 72.0]);
        set(&mut d, &cyan, fill(process(1.0, 0.0, 0.0, 0.0), false));
        let black = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 72.0, 72.0]);
        set(&mut d, &black, fill(process(0.0, 0.0, 0.0, 1.0), true));
        cmyk(&mut d);
        let bleed = page(&d).bleed;
        let coverage = |d: &Doc| {
            let inks = d.inks(&p, 10.0).unwrap();
            let at = |x: f64| {
                ((bleed + 36.0) * 10.0 / 72.0) as u32 * inks.width()
                    + ((x + bleed + 36.0) * 10.0 / 72.0) as u32
            };
            let c = inks.coverage();
            [c[at(0.0) as usize], c[at(72.0) as usize]].map(f32::round)
        };
        assert_eq!(coverage(&d), [200.0, 100.0]);
        set(&mut d, &black, fill(process(0.0, 0.0, 0.0, 1.0), false));
        assert_eq!(coverage(&d), [100.0, 100.0]);
    }

    #[test]
    fn the_plates_show_rgb_colors_as_they_print() {
        let (mut d, p) = empty();
        let red = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 72.0, 72.0]);
        set(
            &mut d,
            &red,
            Props {
                fills: Some(vec![Fill { color: Color::Rgb(0xff0000ff), ..Fill::default() }]),
                ..Props::default()
            },
        );
        let solid = |ops: Vec<Op>| {
            ops.into_iter().find_map(|op| match op {
                Op::FillPath { paint: Paint::Solid { color, .. }, .. } => Some(color),
                _ => None,
            })
        };
        assert_eq!(solid(d.render(&p)).unwrap(), [1.0, 0.0, 0.0, 1.0]);
        let [c, m, y, k] = color::to_cmyk([1.0, 0.0, 0.0]);
        let [r, g, b, a] = solid(d.plate(&p, false)).unwrap();
        assert!((r - (1.0 - c)).abs() < 1e-4 && (g - (1.0 - m)).abs() < 1e-4);
        assert!((b - (1.0 - y)).abs() < 1e-4 && a == 1.0);
        let [r, g, b, _] = solid(d.plate(&p, true)).unwrap();
        assert!((r - (1.0 - k)).abs() < 1e-4 && r == g && g == b);
    }

    #[test]
    fn a_hidden_layer_and_its_children_are_not_drawn_hit_or_preflighted_until_undone() {
        let (mut d, p) = empty();
        let a = create(&mut d, &p, NewKind::Rect, [0.0, 50.0, 20.0, 20.0]);
        let b = create(&mut d, &p, NewKind::Rect, [0.0, 50.0, 10.0, 10.0]);
        let g = d.apply(Command::Group { ids: vec![b.clone()], frame: false }).unwrap().remove(0);
        cmyk(&mut d);
        set(&mut d, &b, rgb_fill());
        assert!(!page(&d).children.iter().any(|n| n.hidden || n.locked));
        let before = page_ops(&d);
        let shown = problems(&d);
        assert!(shown.iter().any(|i| i.0 == b));
        let hide = |hidden| Props { hidden: Some(hidden), ..Props::default() };
        set(&mut d, &g, hide(true));
        assert!(page(&d).children[1].hidden);
        assert_eq!(items(&page_ops(&d)).len(), 1);
        assert_eq!(hits(&d, 5.0, 55.0, 0.0), std::slice::from_ref(&a));
        assert!(!problems(&d).iter().any(|i| i.0 == b));
        set(&mut d, &a, hide(true));
        assert_eq!(items(&page_ops(&d)), [] as [u32; 0]);
        assert_eq!(hits(&d, 5.0, 55.0, 0.0), [] as [std::string::String; 0]);
        d.apply(Command::Undo).unwrap();
        d.apply(Command::Undo).unwrap();
        assert_eq!(page_ops(&d), before);
        assert_eq!(problems(&d), shown);
    }

    #[test]
    fn a_locked_layer_and_its_children_are_drawn_but_not_hit() {
        let (mut d, p) = empty();
        let a = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 20.0, 20.0]);
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 10.0, 10.0]);
        let b = create(&mut d, &f, NewKind::Rect, [0.0, 0.0, 5.0, 5.0]);
        assert_eq!(hits(&d, 2.0, 2.0, 0.0), [f.clone(), b.clone()]);
        let before = page_ops(&d);
        let lock = |locked| Props { locked: Some(locked), ..Props::default() };
        set(&mut d, &b, lock(true));
        assert_eq!(hits(&d, 2.0, 2.0, 0.0), std::slice::from_ref(&f));
        set(&mut d, &f, lock(true));
        assert_eq!(hits(&d, 2.0, 2.0, 0.0), std::slice::from_ref(&a));
        assert_eq!(page_ops(&d), before);
        set(&mut d, &a, lock(true));
        assert_eq!(hits(&d, 2.0, 2.0, 0.0), [] as [std::string::String; 0]);
    }

    #[test]
    fn a_locked_mask_still_masks_what_is_hit_and_a_hidden_one_masks_nothing() {
        let (mut d, p) = empty();
        let a = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 20.0, 20.0]);
        let m = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        d.apply(Command::Mask { ids: vec![m.clone()] }).unwrap();
        let props = |hidden, locked| Props {
            hidden: Some(hidden),
            locked: Some(locked),
            ..Props::default()
        };
        set(&mut d, &m, props(false, true));
        assert_eq!(hits(&d, 5.0, 5.0, 0.0), std::slice::from_ref(&a));
        assert_eq!(hits(&d, 15.0, 15.0, 0.0), [] as [std::string::String; 0]);
        set(&mut d, &m, props(true, false));
        assert_eq!(hits(&d, 15.0, 15.0, 0.0), [a]);
        assert!(!page_ops(&d).contains(&Op::BeginMask));
    }

    #[test]
    fn a_layer_on_a_spread_needs_no_bleed_at_the_spine() {
        let (mut d, first) = empty();
        let left = add_page(&mut d, Some(&first));
        let Page { width: w, height: h, bleed: b, .. } = *page(&d);
        create(&mut d, &left, NewKind::Rect, [-b, -b, w + b, h + 2.0 * b]);
        let top = create(&mut d, &left, NewKind::Rect, [w - 10.0, 0.0, 20.0, 10.0]);
        assert_eq!(problems(&d), [(top, Problem::ShortOfBleed)]);
    }

    #[test]
    fn preflight_checks_the_bleed_of_what_prints_in_groups_frames_masks_and_texts() {
        let (mut d, p) = empty();
        facing(&mut d, false);
        let Page { width: w, height: h, bleed: b, .. } = *page(&d);
        let full = [-b, -b, w + 2.0 * b, h + 2.0 * b];
        let near = |id: &String| (id.clone(), Problem::NearTrim { distance: 3.0 });
        let short = |id: &String| (id.clone(), Problem::ShortOfBleed);

        let back = create(&mut d, &p, NewKind::Rect, full);
        let ends = create(&mut d, &p, NewKind::Rect, [0.0, 50.0, 20.0, 20.0]);
        let close = create(&mut d, &p, NewKind::Rect, [3.0, 100.0, 20.0, 20.0]);
        let loose = problems(&d);
        assert_eq!(loose, [short(&ends), near(&close)]);
        let ids = vec![back, ends, close];
        let g = d.apply(Command::Group { ids, frame: false }).unwrap().remove(0);
        assert_eq!(problems(&d), loose);
        d.apply(Command::Delete { ids: vec![g] }).unwrap();

        let f = create(&mut d, &p, NewKind::Frame, [3.0, 50.0, 60.0, 60.0]);
        set(&mut d, &f, Props { fills: Some(vec![]), clip: Some(true), ..Props::default() });
        let inner = create(&mut d, &f, NewKind::Rect, [-b, 60.0, 40.0, 20.0]);
        assert_eq!(problems(&d), [near(&inner)]);
        set(&mut d, &f, Props { clip: Some(false), ..Props::default() });
        assert_eq!(problems(&d), []);
        d.apply(Command::Delete { ids: vec![f] }).unwrap();

        let art = create(&mut d, &p, NewKind::Rect, [0.0, 50.0, 60.0, 20.0]);
        let m = create(&mut d, &p, NewKind::Rect, [20.0, 50.0, 20.0, 20.0]);
        assert_eq!(problems(&d), [short(&art)]);
        d.apply(Command::Mask { ids: vec![m.clone()] }).unwrap();
        assert_eq!(problems(&d), []);
        set_frame(&mut d, &m, [3.0, 50.0, 20.0, 20.0]);
        assert_eq!(problems(&d), [near(&art)]);
        d.apply(Command::Delete { ids: vec![art, m] }).unwrap();

        let t = fixed_text(&mut d, &p, [3.0, 200.0, 100.0, 40.0]);
        assert_eq!(problems(&d), []);
        set_text(&mut d, &t, "word");
        assert_eq!(problems(&d), [near(&t)]);
        set_frame(&mut d, &t, [-1.0, 200.0, 100.0, 40.0]);
        assert_eq!(problems(&d), [short(&t)]);
        set_frame(&mut d, &t, [w - 90.0, 200.0, 100.0, 40.0]);
        assert_eq!(problems(&d), []);
    }
}
