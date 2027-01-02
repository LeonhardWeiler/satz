use super::*;

pub(super) struct Place {
    pub(super) id: TreeID,
    pub(super) spread: usize,
    pub(super) side: Option<Side>,
    pub(super) x: f64,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Guides {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grid {
    pub kind: GridKind,
    pub count: u32,
    pub gutter: f64,
    pub margin: f64,
    pub size: f64,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub start: u32,
    pub style: Numbering,
    pub prefix: String,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Numbering {
    #[default]
    Arabic,
    UpperRoman,
    LowerRoman,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DateFormat {
    #[default]
    English,
    German,
    Us,
    Dotted,
    Iso,
}

impl DateFormat {
    pub fn show(self, [y, m, d]: [u32; 3]) -> String {
        const DE: [&str; 12] = [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ];
        const EN: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let i = (m - 1) as usize;
        match self {
            DateFormat::English => format!("{} {d}, {y}", EN[i]),
            DateFormat::German => format!("{d}. {} {y}", DE[i]),
            DateFormat::Us => format!("{m:02}/{d:02}/{y}"),
            DateFormat::Dotted => format!("{d:02}.{m:02}.{y}"),
            DateFormat::Iso => format!("{y}-{m:02}-{d:02}"),
        }
    }
}

impl Section {
    fn check(&self) -> Res<()> {
        let max = if self.style == Numbering::Arabic { 9999 } else { 3999 };
        if (1..=max).contains(&self.start) { Ok(()) } else { Err(Error::SectionStart { max }) }
    }
}

impl Grid {
    fn check(&self) -> Res<()> {
        within(Some(self.count.into()), 1.0, 100.0, "grid count")?;
        within(Some(self.gutter), 0.0, MAX_LENGTH, "gutter")?;
        within(Some(self.margin), 0.0, MAX_LENGTH, "margin")?;
        if self.kind == GridKind::Grid {
            within(Some(self.size), 1.0, MAX_LENGTH, "cell size")?;
        }
        Ok(())
    }
}

fn check_page(width: Option<f64>, height: Option<f64>, bleed: Option<f64>) -> Res<()> {
    within(width, 1.0, MAX_PAGE, "page width")?;
    within(height, 1.0, MAX_PAGE, "page height")?;
    within(bleed, 0.0, MAX_BLEED, "bleed")
}

#[derive(Deserialize)]
pub(super) struct Sheet {
    width: Option<f64>,
    height: Option<f64>,
    bleed: Option<f64>,
    section: Option<Section>,
    #[serde(default)]
    grids: Vec<Grid>,
}

impl Sheet {
    pub(super) fn check(&self) -> Res<()> {
        check_page(self.width, self.height, self.bleed)?;
        self.section.iter().try_for_each(Section::check)?;
        self.grids.iter().try_for_each(Grid::check)
    }
}

impl Section {
    pub(super) fn label(&self, mut n: u32) -> String {
        if self.style == Numbering::Arabic {
            return format!("{}{n}", self.prefix);
        }
        let mut s = self.prefix.clone();
        for (v, r) in [
            (1000, "m"),
            (900, "cm"),
            (500, "d"),
            (400, "cd"),
            (100, "c"),
            (90, "xc"),
            (50, "l"),
            (40, "xl"),
            (10, "x"),
            (9, "ix"),
            (5, "v"),
            (4, "iv"),
            (1, "i"),
        ] {
            while n >= v {
                s.push_str(&if self.style == Numbering::UpperRoman {
                    r.to_uppercase()
                } else {
                    r.into()
                });
                n -= v;
            }
        }
        s
    }
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GridKind {
    Columns,
    Rows,
    Grid,
}

pub(super) fn spreads(n: usize, facing: bool) -> Vec<Vec<usize>> {
    if facing {
        (0..n.min(1))
            .map(|i| vec![i])
            .chain((1..n).step_by(2).map(|i| (i..(i + 2).min(n)).collect()))
            .collect()
    } else {
        (0..n).map(|i| vec![i]).collect()
    }
}

impl Doc {
    pub(super) fn places(&self) -> Vec<Place> {
        let pages = self.pages();
        let facing = self.facing_pages();
        let mut out: Vec<Place> =
            pages.iter().map(|&id| Place { id, spread: 0, side: None, x: 0.0 }).collect();
        for (k, s) in spreads(pages.len(), facing).iter().enumerate() {
            for (j, &i) in s.iter().enumerate() {
                let side = facing.then_some(match (s.len(), i, j) {
                    (1, 0, _) | (2, _, 1) => Side::Right,
                    _ => Side::Left,
                });
                out[i].spread = k;
                out[i].side = side;
                if side == Some(Side::Left) {
                    out[i].x = -num(&self.meta(pages[i]), "width");
                }
            }
        }
        out
    }

    pub(super) fn apart(&self, places: &[Place], a: TreeID, b: TreeID) -> f64 {
        let place = |n: TreeID| places.iter().find(|q| q.id == self.root(n));
        match (place(a), place(b)) {
            (Some(a), Some(b)) if a.spread == b.spread => a.x - b.x,
            _ => 0.0,
        }
    }

    pub(super) fn split_masters(&self) -> Res<()> {
        let lefts = self.left_pages();
        for m in self.masters() {
            let w = num(&self.meta(m), "width");
            let mut clips = Vec::new();
            for c in self.children(m) {
                let clip = self.clip(c);
                let copy = self.paste(&clip, m.into(), self.index(c) + 1)?;
                clips.push((clip, copy));
                let [x, y, cw, ch] = self.bounds(copy);
                self.set_frame(copy, [x - w, y, cw, ch])?;
                self.meta(copy).insert(LEFT_OF, c.to_string())?;
                self.relink(&lefts, m, c, copy)?;
            }
            self.rethread(&clips)?;
        }
        Ok(())
    }

    pub(super) fn join_masters(&self) -> Res<()> {
        let lefts = self.left_pages();
        for m in self.masters() {
            for c in self.children(m) {
                let of = value(&self.meta(c), LEFT_OF).and_then(|v| v.into_string().ok());
                let [x, _, w, _] = self.bounds(c);
                if of.is_none() && x + w > 0.0 {
                    continue;
                }
                if let Some(o) = of.and_then(|o| self.node(&o).ok()) {
                    self.relink(&lefts, m, c, o)?;
                }
                self.remove(c)?;
            }
        }
        Ok(())
    }

    pub(super) fn left_pages(&self) -> Vec<TreeID> {
        let places = self.places().into_iter();
        places.filter(|p| p.side == Some(Side::Left)).map(|p| p.id).collect()
    }

    pub(super) fn relink(&self, pages: &[TreeID], m: TreeID, from: TreeID, to: TreeID) -> Res<()> {
        let (from, to) = (from.to_string(), to.to_string());
        for &p in pages.iter().filter(|&&p| self.master_of(p) == Some(m)) {
            let mut detached = self.detached(p);
            if !detached.contains(&from) {
                continue;
            }
            for d in detached.iter_mut().filter(|d| **d == from) {
                d.clone_from(&to);
            }
            self.meta(p).insert(DETACHED, loro(detached)?)?;
            for c in self.children(p) {
                if value(&self.meta(c), OVERRIDE_OF).and_then(|v| v.into_string().ok())
                    == Some(from.clone().into())
                {
                    self.meta(c).insert(OVERRIDE_OF, to.clone())?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn facing_pages(&self) -> bool {
        value(&self.doc.get_map("document"), "facingPages") == Some(LoroValue::Bool(true))
    }

    pub(super) fn pages(&self) -> Vec<TreeID> {
        let roots = self.tree.roots().into_iter();
        roots.filter(|&r| self.kind(r) == Some(NodeKind::Page)).collect()
    }

    pub(super) fn masters(&self) -> Vec<TreeID> {
        let roots = self.tree.roots().into_iter();
        roots.filter(|&r| self.kind(r) == Some(NodeKind::Master)).collect()
    }

    pub(super) fn page(&self, id: &str) -> Res<TreeID> {
        self.root_of_kind(id, NodeKind::Page)
    }

    pub(super) fn master(&self, id: &str) -> Res<TreeID> {
        self.root_of_kind(id, NodeKind::Master)
    }

    pub(super) fn sheet(&self, id: &str) -> Res<TreeID> {
        self.page(id).or_else(|_| self.master(id))
    }

    pub(super) fn root_of_kind(&self, id: &str, kind: NodeKind) -> Res<TreeID> {
        let t = TreeID::try_from(id)?;
        match self.tree.parent(t) {
            Some(TreeParentId::Root) if self.kind(t) == Some(kind) => Ok(t),
            _ => Err(Error::NotFound { what: kind.as_str(), id: id.into() }),
        }
    }

    pub(super) fn master_of(&self, p: TreeID) -> Option<TreeID> {
        let v = value(&self.meta(p), MASTER)?;
        self.master(&v.into_string().ok()?).ok()
    }

    pub(super) fn leave_master(&self, p: TreeID) -> Res<()> {
        for c in self.children(p) {
            if self.override_of(c).is_some() {
                clear(&self.meta(c), OVERRIDE_OF)?;
            }
        }
        clear(&self.meta(p), DETACHED).map_err(err)
    }

    pub(super) fn override_of(&self, id: TreeID) -> Option<String> {
        value(&self.meta(id), OVERRIDE_OF).and_then(|v| v.into_string().ok()).map(|s| s.to_string())
    }

    pub(super) fn detached(&self, p: TreeID) -> Vec<String> {
        self.json(p, DETACHED)
    }

    pub(super) fn set_document(&self, mut s: Settings) -> Res<Vec<String>> {
        s.check()?;
        if s.preset == Some(Preset::X1a)
            && s.color_mode.unwrap_or(self.color_mode()) == ColorMode::Rgb
        {
            return Err(Error::PdfX1aNeedsCmyk);
        }
        let m = self.doc.get_map("document");
        match s.facing_pages.take() {
            Some(true) if !self.facing_pages() => {
                m.insert("facingPages", true)?;
                self.split_masters()?;
            }
            Some(false) if self.facing_pages() => {
                self.join_masters()?;
                m.insert("facingPages", false)?;
            }
            _ => {}
        }
        if let Some(mode) = s.color_mode
            && mode != self.color_mode()
        {
            self.convert(mode)?;
        }
        write(&m, s)?;
        Ok(vec![])
    }

    pub(super) fn add_page(&self, after: Option<String>) -> Res<Vec<String>> {
        let pages = self.pages();
        let like = match after {
            Some(a) => self.page(&a)?,
            None => *pages.last().ok_or(Error::NoPage)?,
        };
        let p = self.new_node(TreeParentId::Root, None)?;
        self.tree.mov_after(p, like)?;
        let (m, from) = (self.meta(p), self.meta(like));
        m.insert(KIND, NodeKind::Page.as_str())?;
        for k in ["width", "height", "bleed", GRIDS] {
            if let Some(v) = value(&from, k) {
                m.insert(k, v)?;
            }
        }
        if let Some(master) = value(&from, MASTER) {
            m.insert(MASTER, master)?;
        }
        Ok(vec![p.to_string()])
    }

    pub(super) fn duplicate_page(&self, id: &str) -> Res<Vec<String>> {
        let from = self.page(id)?;
        let p = self.new_node(TreeParentId::Root, None)?;
        self.tree.mov_after(p, from)?;
        let m = self.meta(p);
        for (k, v) in self.meta(from).get_value().into_map().unwrap().iter() {
            if k == SECTION {
                continue;
            }
            m.insert(k, v.clone())?;
        }
        let mut clips = Vec::new();
        for (i, c) in self.children(from).into_iter().enumerate() {
            let clip = self.clip(c);
            let copy = self.paste(&clip, p.into(), i)?;
            clips.push((clip, copy));
        }
        self.rethread(&clips)?;
        Ok(vec![p.to_string()])
    }

    pub(super) fn set_page(
        &self,
        id: &str,
        width: Option<f64>,
        height: Option<f64>,
        bleed: Option<f64>,
        scale: bool,
    ) -> Res<Vec<String>> {
        let page = self.sheet(id)?;
        let m = self.meta(page);
        check_page(width, height, bleed)?;
        let sizes = [("width", width), ("height", height), ("bleed", bleed)];
        let by = |k, v: Option<f64>| {
            let old = num(&m, k);
            v.filter(|_| scale && old > 0.0).map_or(1.0, |v| v / old)
        };
        let (sx, sy) = (by("width", width), by("height", height));
        if sx * sy > 0.0 && (sx, sy) != (1.0, 1.0) {
            let mut all = Vec::new();
            for c in self.children(page) {
                self.walk(c, &mut all);
            }
            let heads: Vec<_> = all
                .iter()
                .filter(|&&n| self.kind(n) == Some(NodeKind::Text) && self.story(n) == n)
                .collect();
            for &n in &heads {
                self.check_scale(*n, (sx * sy).sqrt())?;
            }
            let frames: Vec<_> = all.iter().map(|&n| (n, self.bounds(n))).collect();
            for (n, [x, y, w, h]) in frames {
                self.resize(n, [x * sx, y * sy, w * sx, h * sy], false)?;
                self.scale_table(n, (w * sx).min(MAX_LENGTH), (h * sy).min(MAX_LENGTH))?;
                self.scale_lengths(n, sx, sy)?;
            }
            let mut grids: Vec<Grid> = self.json(page, GRIDS);
            for g in &mut grids {
                let by = match g.kind {
                    GridKind::Columns => sx,
                    GridKind::Rows => sy,
                    GridKind::Grid => (sx * sy).sqrt(),
                };
                g.gutter = (g.gutter * by).min(MAX_LENGTH);
                g.margin = (g.margin * by).min(MAX_LENGTH);
                g.size = (g.size * by).clamp(1.0, MAX_LENGTH);
            }
            if !grids.is_empty() {
                m.insert(GRIDS, loro(grids)?)?;
            }
            let mut guides: Guides = self.json(page, GUIDES);
            for (all, by) in [(&mut guides.x, sx), (&mut guides.y, sy)] {
                for v in all {
                    *v = (*v * by).clamp(-MAX_LENGTH, MAX_LENGTH);
                }
            }
            if guides != Guides::default() {
                m.insert(GUIDES, loro(guides)?)?;
            }
            for &n in heads {
                self.scale_text(n, (sx * sy).sqrt())?;
            }
        }
        for (k, v) in sizes {
            if let Some(v) = v {
                m.insert(k, v)?;
            }
        }
        Ok(vec![])
    }

    fn scale_lengths(&self, n: TreeID, sx: f64, sy: f64) -> Res<()> {
        let m = self.meta(n);
        let both = (sx * sy).sqrt();
        let gap = if self.layout(n).direction == Direction::Horizontal { sx } else { sy };
        for (k, unset, by) in [
            ("gap", 0.0, gap),
            ("paddingTop", 0.0, sy),
            ("paddingRight", 0.0, sx),
            ("paddingBottom", 0.0, sy),
            ("paddingLeft", 0.0, sx),
            ("insetTop", 0.0, sy),
            ("insetRight", 0.0, sx),
            ("insetBottom", 0.0, sy),
            ("insetLeft", 0.0, sx),
            ("gutter", 0.0, sx),
            ("minHeight", 0.0, sy),
            ("baselineStart", 0.0, sy),
            ("wrapOffsetX", 0.0, sx),
            ("wrapOffsetY", 0.0, sy),
            ("radius", 0.0, both),
            ("strokeWeight", 1.0, both),
        ] {
            let v = value(&m, k).map_or(unset, |_| num(&m, k));
            if v != 0.0 {
                m.insert(k, (v * by).clamp(-MAX_LENGTH, MAX_LENGTH))?;
            }
        }
        let grid = num(&m, "baselineGrid");
        if grid != 0.0 {
            m.insert("baselineGrid", (grid * both).clamp(1.0, MAX_LENGTH))?;
        }
        let scaled = |v: f32, by: f64| (f64::from(v) * by).clamp(-MAX_LENGTH, MAX_LENGTH) as f32;
        for k in ["corners", "strokeSides"] {
            let v: Vec<f32> = self.json(n, k);
            if !v.is_empty() {
                m.insert(k, loro(v.iter().map(|&v| scaled(v, both)).collect::<Vec<_>>())?)?;
            }
        }
        let mut effects: Vec<Effect> = self.json(n, "effects");
        for e in &mut effects {
            (e.x, e.y, e.radius) = (scaled(e.x, sx), scaled(e.y, sy), scaled(e.radius, both));
        }
        if !effects.is_empty() {
            m.insert("effects", loro(effects)?)?;
        }
        if let Some(rule) = self.json::<Option<text::Rule>>(n, "columnRule") {
            let weight = scaled(rule.weight, both);
            m.insert("columnRule", loro(text::Rule { weight, ..rule })?)?;
        }
        Ok(())
    }

    pub(super) fn set_section(&self, id: &str, section: Option<Section>) -> Res<Vec<String>> {
        let m = self.meta(self.page(id)?);
        match section {
            Some(s) => {
                s.check()?;
                m.insert(SECTION, loro(s)?)?;
            }
            None => clear(&m, SECTION)?,
        }
        Ok(vec![])
    }

    pub(super) fn section(&self, p: TreeID) -> Option<Section> {
        self.json(p, SECTION)
    }

    pub(super) fn set_grids(&self, id: &str, grids: Vec<Grid>) -> Res<Vec<String>> {
        let page = self.sheet(id)?;
        grids.iter().try_for_each(Grid::check)?;
        self.meta(page).insert(GRIDS, loro(grids)?)?;
        Ok(vec![])
    }

    pub(super) fn set_guides(&self, id: &str, guides: Guides) -> Res<Vec<String>> {
        let page = self.sheet(id)?;
        if !guides.x.iter().chain(&guides.y).all(|v| v.is_finite()) {
            return Err(Error::Guides);
        }
        self.meta(page).insert(GUIDES, loro(guides)?)?;
        Ok(vec![])
    }

    pub(super) fn delete_pages(&self, ids: &[String]) -> Res<Vec<String>> {
        let pages = ids.iter().map(|id| self.page(id)).collect::<Res<Vec<_>>>()?;
        if (1..pages.len()).any(|i| pages[..i].contains(&pages[i])) {
            return Err(Error::PageTwice);
        }
        if pages.len() >= self.pages().len() {
            return Err(Error::LastPage);
        }
        for p in pages {
            self.remove(p)?;
        }
        Ok(vec![])
    }

    pub(super) fn move_pages(&self, ids: &[String], index: usize) -> Res<Vec<String>> {
        let master = ids.first().is_some_and(|id| self.master(id).is_ok());
        let moving = ids
            .iter()
            .map(|id| if master { self.master(id) } else { self.page(id) })
            .collect::<Res<Vec<_>>>()?;
        if (1..moving.len()).any(|i| moving[..i].contains(&moving[i])) {
            return Err(Error::PageTwice);
        }
        let all = if master { self.masters() } else { self.pages() };
        let others: Vec<_> = all.into_iter().filter(|o| !moving.contains(o)).collect();
        for (i, &p) in moving.iter().enumerate() {
            match (i, others.get(index), others.last()) {
                (0, Some(&o), _) => self.tree.mov_before(p, o),
                (0, None, Some(&o)) => self.tree.mov_after(p, o),
                (0, None, None) => Ok(()),
                _ => self.tree.mov_after(p, moving[i - 1]),
            }?;
        }
        Ok(vec![])
    }

    pub(super) fn add_master(&self, like: Option<String>, layers: bool) -> Res<Vec<String>> {
        let like = match like {
            Some(l) => self.sheet(&l)?,
            None => *self.pages().first().ok_or(Error::NoPage)?,
        };
        let names: Vec<String> = self.masters().into_iter().map(|m| self.name(m)).collect();
        let name = ('A'..='Z')
            .map(|c| format!("{c}-Master"))
            .find(|n| !names.contains(n))
            .ok_or(Error::NoMasterName)?;
        let p = self.new_node(TreeParentId::Root, None)?;
        let (m, from) = (self.meta(p), self.meta(like));
        m.insert(KIND, NodeKind::Master.as_str())?;
        m.insert("name", name)?;
        for k in ["width", "height", "bleed", GRIDS] {
            if let Some(v) = value(&from, k) {
                m.insert(k, v)?;
            }
        }
        if layers {
            let detached = self.detached(like);
            let under = self.master_of(like).map_or_default(|o| self.children(o));
            let left = self.places().iter().any(|q| q.id == like && q.side == Some(Side::Left));
            let dx = if left { -num(&from, "width") } else { 0.0 };
            let mut clips = Vec::new();
            for (c, dx) in under
                .into_iter()
                .filter(|c| !detached.contains(&c.to_string()))
                .map(|c| (c, 0.0))
                .chain(self.children(like).into_iter().map(|c| (c, dx)))
            {
                let clip = self.clip(c);
                let copy = self.paste(&clip, p.into(), clips.len())?;
                clear(&self.meta(copy), OVERRIDE_OF)?;
                if dx != 0.0 {
                    let [x, y, w, h] = self.bounds(copy);
                    self.set_frame(copy, [x + dx, y, w, h])?;
                }
                clips.push((clip, copy));
            }
            self.rethread(&clips)?;
        }
        Ok(vec![p.to_string()])
    }

    pub(super) fn set_master(&self, id: &str, name: String) -> Res<Vec<String>> {
        let m = self.master(id)?;
        if self.masters().into_iter().any(|o| o != m && self.name(o) == name) {
            return Err(Error::MasterExists { name });
        }
        self.meta(m).insert("name", name)?;
        Ok(vec![])
    }

    pub(super) fn delete_masters(&self, ids: &[String]) -> Res<Vec<String>> {
        let masters = ids.iter().map(|id| self.master(id)).collect::<Res<Vec<_>>>()?;
        if (1..masters.len()).any(|i| masters[..i].contains(&masters[i])) {
            return Err(Error::PageTwice);
        }
        for m in masters {
            self.each(|p, _| {
                if self.master_of(p) == Some(m) {
                    self.leave_master(p)?;
                    clear(&self.meta(p), MASTER)?;
                }
                Ok(())
            })?;
            self.remove(m)?;
        }
        Ok(vec![])
    }

    pub(super) fn use_master(&self, pages: &[String], master: Option<String>) -> Res<Vec<String>> {
        let pages = pages.iter().map(|p| self.page(p)).collect::<Res<Vec<_>>>()?;
        let m = master.map(|m| self.master(&m)).transpose()?;
        for p in pages {
            if m != self.master_of(p) {
                self.leave_master(p)?;
            }
            match m {
                Some(m) => self.meta(p).insert(MASTER, m.to_string()),
                None => clear(&self.meta(p), MASTER),
            }?;
        }
        Ok(vec![])
    }

    pub(super) fn override_layer(&self, page: &str, id: String) -> Res<Vec<String>> {
        let p = self.page(page)?;
        let item = self.node(&id)?;
        let master = self.master_of(p).ok_or(Error::NoMaster)?;
        if self.tree.parent(item) != Some(master.into()) {
            return Err(Error::NotOnMaster);
        }
        let mut detached = self.detached(p);
        if detached.contains(&id) {
            return Err(Error::Overridden);
        }
        let clip = self.clip(item);
        let copy = self.paste(&clip, p.into(), 0)?;
        self.rethread(&[(clip, copy)])?;
        self.meta(copy).insert(OVERRIDE_OF, id.clone())?;
        if self.places().iter().any(|q| q.id == p && q.side == Some(Side::Left)) {
            let [x, y, w, h] = self.bounds(copy);
            self.set_frame(copy, [x + num(&self.meta(master), "width"), y, w, h])?;
        }
        detached.push(id);
        self.meta(p).insert(DETACHED, loro(detached)?)?;
        Ok(vec![copy.to_string()])
    }

    pub(super) fn reset_to_master(&self, ids: Vec<String>) -> Res<Vec<String>> {
        for id in &ids {
            if self.page(id).is_err() && self.override_of(self.node(id)?).is_none() {
                return Err(Error::NotAnOverride { id: id.clone() });
            }
        }
        for id in ids {
            if let Ok(p) = self.page(&id) {
                let copies: Vec<TreeID> = self
                    .children(p)
                    .into_iter()
                    .filter(|&c| value(&self.meta(c), OVERRIDE_OF).is_some())
                    .collect();
                for c in copies {
                    self.remove(c)?;
                }
                clear(&self.meta(p), DETACHED)?;
                continue;
            }
            let Ok(c) = self.node(&id) else { continue };
            let of = self.override_of(c).unwrap_or_default();
            let p = self.root(c);
            self.remove(c)?;
            let mut detached = self.detached(p);
            detached.retain(|d| *d != of);
            self.meta(p).insert(DETACHED, loro(detached)?)?;
        }
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::tests::*;

    #[test]
    fn several_pages_take_a_master_together_or_none_when_one_is_missing() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, Some(&p1));
        let m = d
            .apply(Command::AddMaster { like: Some(p1.clone()), layers: false })
            .unwrap()
            .remove(0);
        let set = |d: &mut Doc, pages: Vec<String>| {
            d.apply(Command::UseMaster { pages, master: Some(m.clone()) })
        };
        assert!(set(&mut d, vec![p1.clone(), "nope".into()]).is_err());
        assert!(d.snapshot().pages.iter().all(|p| p.master.is_none()));
        set(&mut d, vec![p1, p2]).unwrap();
        assert!(d.snapshot().pages.iter().all(|p| p.master.as_ref() == Some(&m)));
    }

    #[test]
    fn pages_delete_together_but_never_the_last_one() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, Some(&p1));
        let p3 = add_page(&mut d, Some(&p2));
        let del = |d: &mut Doc, ids: &[&String]| {
            d.apply(Command::DeletePages { ids: ids.iter().map(|&s| s.clone()).collect() })
        };
        assert_eq!(del(&mut d, &[&p1, &p2, &p3]).err(), Some(Error::LastPage));
        assert_eq!(del(&mut d, &[&p1, &p1]).err(), Some(Error::PageTwice));
        assert_eq!(page_ids(&d).len(), 3);
        del(&mut d, &[&p1, &p3]).unwrap();
        assert_eq!(page_ids(&d), std::slice::from_ref(&p2));
        d.apply(Command::Undo).unwrap();
        assert_eq!(page_ids(&d), [p1, p2, p3]);
    }

    #[test]
    fn the_document_rasterizes_at_300_ppi_until_changed_within_72_to_1200() {
        let mut d = Doc::sample();
        assert_eq!(d.snapshot().raster_ppi, 300.0);
        for bad in [0.0, 71.0, 1201.0] {
            assert_eq!(d.apply(ppi(bad)).err(), Some(Error::RasterPpi), "{bad}");
            assert_eq!(d.snapshot().raster_ppi, 300.0, "{bad}");
        }
        d.apply(ppi(1200.0)).unwrap();
        assert_eq!(d.snapshot().raster_ppi, 1200.0);
        d.apply(Command::Undo).unwrap();
        assert_eq!(d.snapshot().raster_ppi, 300.0);
    }

    #[test]
    fn the_pdf_exports_as_x4_with_crop_marks_and_bleed_until_changed() {
        let mut d = Doc::sample();
        let export = |d: &Doc| {
            let s = d.snapshot();
            (s.preset, s.crop_marks, s.include_bleed)
        };
        assert_eq!(export(&d), (Preset::X4, true, true));
        let set = |preset, crop_marks, include_bleed| {
            Command::SetDocument(Settings {
                preset,
                crop_marks,
                include_bleed,
                ..Settings::default()
            })
        };
        d.apply(set(Some(Preset::Screen), Some(false), Some(false))).unwrap();
        assert_eq!(export(&d), (Preset::Screen, false, false));
        d.apply(Command::Undo).unwrap();
        assert_eq!(export(&d), (Preset::X4, true, true));
    }

    #[test]
    fn pdf_x1a_is_for_cmyk_documents_only() {
        let mut d = Doc::sample();
        let x1a = |color_mode| {
            Command::SetDocument(Settings {
                preset: Some(Preset::X1a),
                color_mode,
                ..Settings::default()
            })
        };
        assert_eq!(d.apply(x1a(None)).err(), Some(Error::PdfX1aNeedsCmyk));
        assert_eq!(d.apply(x1a(Some(ColorMode::Rgb))).err(), Some(Error::PdfX1aNeedsCmyk));
        assert_eq!(d.snapshot().preset, Preset::X4);
        d.apply(x1a(Some(ColorMode::Cmyk))).unwrap();
        assert_eq!(d.snapshot().preset, Preset::X1a);
        d.apply(Command::SetDocument(Settings {
            color_mode: Some(ColorMode::Rgb),
            ..Settings::default()
        }))
        .unwrap();
        assert_eq!(d.snapshot().preset, Preset::X4);
    }

    #[test]
    fn pages_are_added_after_a_page_with_its_size_and_moved_and_deleted_with_undo() {
        let (mut d, p1) = empty();
        d.apply(Command::SetPage {
            id: p1.clone(),
            width: Some(100.0),
            height: Some(200.0),
            bleed: Some(5.0),
            scale: false,
        })
        .unwrap();
        let p3 = add_page(&mut d, None);
        let p2 = add_page(&mut d, Some(&p1));
        assert_eq!(page_ids(&d), [&p1, &p2, &p3].map(String::clone));
        let s = d.snapshot();
        assert_eq!([s.pages[1].width, s.pages[1].height, s.pages[1].bleed], [100.0, 200.0, 5.0]);
        assert_eq!(s.pages[1].children, [] as [std::rc::Rc<crate::doc::draw::Node>; 0]);
        let r = create(&mut d, &p3, NewKind::Rect, [1.0, 2.0, 3.0, 4.0]);
        let move_pages = |d: &mut Doc, ids: [&String; 2], index| {
            d.apply(Command::MovePages { ids: ids.map(String::clone).to_vec(), index })
        };
        move_pages(&mut d, [&p3, &p2], 0).unwrap();
        assert_eq!(page_ids(&d), [&p3, &p2, &p1].map(String::clone));
        move_pages(&mut d, [&p3, &p1], 9).unwrap();
        assert_eq!(page_ids(&d), [&p2, &p3, &p1].map(String::clone));
        move_pages(&mut d, [&p1, &p2], 1).unwrap();
        assert_eq!(page_ids(&d), [&p3, &p1, &p2].map(String::clone));
        assert_eq!(move_pages(&mut d, [&p1, &p1], 0).err(), Some(Error::PageTwice));
        d.apply(Command::Undo).unwrap();
        d.apply(Command::Undo).unwrap();
        d.apply(Command::Undo).unwrap();
        assert_eq!(page_ids(&d), [&p1, &p2, &p3].map(String::clone));
        d.apply(Command::DeletePages { ids: vec![p3.clone()] }).unwrap();
        assert_eq!(page_ids(&d), [&p1, &p2].map(String::clone));
        assert_eq!(
            d.apply(Command::Delete { ids: vec![r.clone()] }).err(),
            Some(Error::NotFound { what: "node", id: r.clone() })
        );
        d.apply(Command::Undo).unwrap();
        assert_eq!(page_ids(&d), [&p1, &p2, &p3].map(String::clone));
        assert_eq!(ids(&d.snapshot().pages[2].children), std::slice::from_ref(&r));
        d.apply(Command::DeletePages { ids: vec![p1.clone()] }).unwrap();
        d.apply(Command::DeletePages { ids: vec![p2.clone()] }).unwrap();
        assert_eq!(
            d.apply(Command::DeletePages { ids: vec![p3.clone()] }).err(),
            Some(Error::LastPage)
        );
        assert_eq!(
            d.apply(Command::MovePages { ids: vec![r.clone()], index: 0 }).err(),
            Some(Error::NotFound { what: "page", id: r })
        );
        assert_eq!(
            d.apply(Command::SetPage {
                id: p3,
                width: Some(-1.0),
                height: None,
                bleed: None,
                scale: false,
            })
            .err(),
            Some(Error::OutOfRange { what: "page width", lo: 1.0, hi: MAX_PAGE })
        );
    }

    #[test]
    fn layout_grids_are_set_per_page_and_new_pages_take_them_over() {
        let (mut d, p) = empty();
        let grids =
            vec![Grid { kind: GridKind::Columns, count: 4, gutter: 10.0, margin: 20.0, size: 0.0 }];
        d.apply(Command::SetGrids { id: p.clone(), grids: grids.clone() }).unwrap();
        let q = add_page(&mut d, Some(&p));
        let s = d.snapshot();
        assert_eq!(s.pages[0].grids, grids);
        assert_eq!(s.pages.iter().find(|x| x.id == q).unwrap().grids, grids);
        d.apply(Command::Undo).unwrap();
        d.apply(Command::Undo).unwrap();
        assert_eq!(d.snapshot().pages[0].grids, [] as [crate::doc::pages::Grid; 0]);
    }

    #[test]
    fn guides_are_set_per_page_and_need_finite_positions() {
        let (mut d, p) = empty();
        let guides = Guides { x: vec![10.0], y: vec![20.0, 30.0] };
        d.apply(Command::SetGuides { id: p.clone(), guides: guides.clone() }).unwrap();
        assert_eq!(d.snapshot().pages[0].guides, guides);
        let bad = Guides { x: vec![f64::NAN], y: vec![] };
        assert_eq!(d.apply(Command::SetGuides { id: p, guides: bad }).err(), Some(Error::Guides));
    }

    #[test]
    fn a_page_scaled_to_a_new_size_scales_its_layers_and_their_text() {
        let (mut d, p) = empty();
        let r = create(&mut d, &p, NewKind::Rect, [10.0, 20.0, 30.0, 40.0]);
        let t = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 100.0, 100.0]);
        d.apply(Command::SetText { id: t.clone(), text: "Hi".into() }).unwrap();
        let tab = text::Tab { at: 30.0, align: text::TabAlign::Left, leader: ".".into() };
        let tabs = TextProps { tabs: Some(vec![tab.clone()]), ..sized(20.0) };
        format(&mut d, &t, None, tabs).unwrap();
        let [w, h] = [page(&d).width, page(&d).height];
        d.apply(Command::SetPage {
            id: p,
            width: Some(w * 2.0),
            height: Some(h * 2.0),
            bleed: None,
            scale: true,
        })
        .unwrap();
        let s = page(&d);
        assert_eq!(frame(&s.children[0]), [20.0, 40.0, 60.0, 80.0]);
        assert_eq!(lens_and(&d, |a| a.size), [(2, 40.0)]);
        assert_eq!(lens_and(&d, |a| a.tabs.clone()), [(2, vec![text::Tab { at: 60.0, ..tab }])]);
        d.apply(Command::ScaleText { id: t, by: 0.5 }).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(2, 20.0)]);
        assert_eq!(ids(&s.children[..1]), [r]);
    }

    #[test]
    fn a_scaled_page_scales_every_length_on_it() {
        let (mut d, p) = empty();
        let page_grid = |kind, by: f64| Grid {
            kind,
            count: 3,
            gutter: 4.0 * by,
            margin: 5.0 * by,
            size: 6.0 * by,
        };
        let grids = |x, y, both| {
            vec![
                page_grid(GridKind::Columns, x),
                page_grid(GridKind::Rows, y),
                page_grid(GridKind::Grid, both),
            ]
        };
        let props = |x: f64, y: f64, both: f64| {
            let of = |v: f64| Some(v as f32);
            let effect = Effect {
                x: 2.0 * x as f32,
                y: 3.0 * y as f32,
                radius: 4.0 * both as f32,
                ..Effect::default()
            };
            Props {
                radius: of(3.0 * both),
                corners: Some([1.0, 2.0, 3.0, 4.0].map(|v| v * both as f32).to_vec()),
                stroke_weight: of(2.0 * both),
                stroke_sides: Some([1.0, 2.0, 3.0, 4.0].map(|v| v * both as f32).to_vec()),
                effects: Some(vec![effect]),
                wrap_offset_x: Some(5.0 * x),
                wrap_offset_y: Some(6.0 * y),
                ..Props::default()
            }
        };
        let r = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 30.0, 40.0]);
        set(&mut d, &r, props(1.0, 1.0, 1.0));
        let same = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 30.0, 40.0]);
        set(&mut d, &same, props(4.0, 1.0, 2.0));
        let expected = page(&d).children[1].clone();
        d.apply(Command::Delete { ids: vec![same] }).unwrap();
        let plain = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 30.0, 40.0]);
        let t = fixed_text(&mut d, &p, [0.0, 0.0, 100.0, 100.0]);
        let inset = |x: f64, y: f64, both: f64| Props {
            inset_top: Some(y),
            inset_right: Some(2.0 * x),
            inset_bottom: Some(3.0 * y),
            inset_left: Some(4.0 * x),
            gutter: Some(5.0 * x),
            baseline_grid: Some(6.0 * both),
            baseline_start: Some(7.0 * y),
            column_rule: Some(text::Rule { weight: 2.0 * both as f32, color: Color::Rgb(0) }),
            ..Props::default()
        };
        set(&mut d, &t, inset(1.0, 1.0, 1.0));
        let table = create(&mut d, &p, NewKind::Table, [0.0, 0.0, 90.0, 60.0]);
        let was = page(&d).children[3].table.clone().unwrap();
        d.apply(Command::SetGrids { id: p.clone(), grids: grids(1.0, 1.0, 1.0) }).unwrap();
        let guides = Guides { x: vec![10.0], y: vec![20.0, 30.0] };
        d.apply(Command::SetGuides { id: p.clone(), guides }).unwrap();
        d.apply(Command::SetPage {
            id: p.clone(),
            width: Some(page(&d).width * 4.0),
            height: None,
            bleed: None,
            scale: true,
        })
        .unwrap();
        let s = page(&d);
        assert_eq!(s.children[0].style, expected.style);
        assert_eq!(s.children[0].kind, expected.kind);
        assert_eq!([&s.children[0].wrap_offset_x, &s.children[0].wrap_offset_y], [&20.0, &6.0]);
        assert_eq!((s.children[1].id.as_str(), s.children[1].style.stroke_weight), (&*plain, 2.0));
        let Kind::Text { frame: tf, .. } = &s.children[2].kind else { panic!() };
        let tf = tf.clone();
        assert_eq!(s.children[3].id, table);
        let now = s.children[3].table.clone().unwrap();
        assert!(was.columns.iter().zip(&now.columns).all(|(a, b)| close(a * 4.0, *b)));
        assert_eq!(s.grids, grids(4.0, 1.0, 2.0));
        assert_eq!(s.guides, Guides { x: vec![40.0], y: vec![20.0, 30.0] });
        set(&mut d, &t, inset(4.0, 1.0, 2.0));
        let Kind::Text { frame, .. } = &page(&d).children[2].kind else { panic!() };
        assert_eq!(&tf, frame);
    }

    #[test]
    fn a_scaled_page_keeps_auto_layout_and_scales_its_gap_and_padding() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [10.0, 10.0, 100.0, 10.0]);
        let r = create(&mut d, &f, NewKind::Rect, [0.0, 0.0, 20.0, 10.0]);
        create(&mut d, &f, NewKind::Rect, [0.0, 0.0, 20.0, 10.0]);
        set(
            &mut d,
            &f,
            Props {
                direction: Some(Direction::Vertical),
                gap: Some(4.0),
                padding_top: Some(5.0),
                padding_right: Some(5.0),
                padding_bottom: Some(5.0),
                padding_left: Some(5.0),
                sizing: sizing(Size::Hug, Size::Hug),
                ..Props::default()
            },
        );
        set(&mut d, &r, Props { sizing: sizing(Size::Fill, Size::Fixed), ..Props::default() });
        assert_eq!(frames(&d, &f)[0], [10.0, 10.0, 30.0, 34.0]);
        let [w, h] = [page(&d).width, page(&d).height];
        d.apply(Command::SetPage {
            id: p,
            width: Some(w * 2.0),
            height: Some(h * 2.0),
            bleed: None,
            scale: true,
        })
        .unwrap();
        assert_eq!(
            frames(&d, &f),
            [[20.0, 20.0, 60.0, 68.0], [30.0, 30.0, 40.0, 20.0], [30.0, 58.0, 40.0, 20.0]]
        );
        assert_eq!(node_sizing(&d, &f), sizing(Size::Hug, Size::Hug).unwrap());
        assert_eq!(node_sizing(&d, &r), sizing(Size::Fill, Size::Fixed).unwrap());
    }

    #[test]
    fn facing_pages_pair_the_pages_into_spreads_after_the_first_right_page() {
        use Side::{Left, Right};
        let (mut d, p1) = empty();
        assert!(d.snapshot().facing_pages);
        let p2 = add_page(&mut d, None);
        assert_eq!(d.snapshot().spreads, [vec![p1.clone()], vec![p2.clone()]]);
        assert_eq!(sides(&d), [Some(Side::Right), Some(Side::Left)]);
        let p3 = add_page(&mut d, None);
        let p4 = add_page(&mut d, None);
        let s = d.snapshot();
        assert_eq!(s.spreads, [vec![p1.clone()], vec![p2.clone(), p3.clone()], vec![p4.clone()]]);
        assert_eq!(sides(&d), [Right, Left, Right, Left].map(Some));
        facing(&mut d, false);
        let s = d.snapshot();
        assert!(!s.facing_pages);
        assert_eq!(s.spreads, [p1, p2, p3, p4].map(|p| vec![p]));
        assert_eq!(sides(&d), [None; 4]);
        d.apply(Command::Undo).unwrap();
        assert!(d.snapshot().facing_pages);
    }

    #[test]
    fn the_pages_of_a_spread_sit_left_and_right_of_the_spine() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let p3 = add_page(&mut d, None);
        set_width(&mut d, &p2, 100.0);
        set_width(&mut d, &p3, 120.0);
        let xs = |d: &Doc| d.snapshot().pages.iter().map(|p| p.x).collect::<Vec<_>>();
        assert_eq!(xs(&d), [0.0, -100.0, 0.0]);
        facing(&mut d, false);
        assert_eq!(xs(&d), [0.0; 3]);
        let _ = p1;
    }

    #[test]
    fn a_layer_across_the_spine_prints_on_both_pages_of_its_spread() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let p3 = add_page(&mut d, None);
        set_width(&mut d, &p2, 100.0);
        create(&mut d, &p2, NewKind::Rect, [90.0, 0.0, 20.0, 10.0]);
        create(&mut d, &p3, NewKind::Rect, [5.0, 0.0, 10.0, 10.0]);
        create(&mut d, &p3, NewKind::Rect, [50.0, 0.0, 10.0, 10.0]);
        create(&mut d, &p1, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        assert_eq!(filled_x(&d.render(&p3)), [[5.0, 15.0], [50.0, 60.0]]);
        let snap = d.snapshot();
        let print = |i: usize| filled_x(&d.print(&snap, &snap.pages[i]));
        assert_eq!(print(1), [[90.0, 110.0], [105.0, 115.0]]);
        assert_eq!(print(2), [[-10.0, 10.0], [5.0, 15.0], [50.0, 60.0]]);
        assert_eq!(print(0), [[0.0, 10.0]]);
    }

    #[test]
    fn a_layer_that_only_crosses_the_spine_turned_or_by_its_children_prints_on_both_pages() {
        let (mut d, _) = empty();
        let p2 = add_page(&mut d, None);
        let p3 = add_page(&mut d, None);
        set_width(&mut d, &p2, 100.0);
        let turn = |d: &mut Doc, id: &str| {
            set(d, id, Props { rotation: Some(90.0), ..Props::default() });
        };
        let bar = [70.0, 0.0, 10.0, 100.0];
        let turned = create(&mut d, &p2, NewKind::Rect, bar);
        turn(&mut d, &turned);
        let grouped = create(&mut d, &p2, NewKind::Rect, bar);
        d.apply(Command::Group { ids: vec![grouped.clone()], frame: false }).unwrap();
        turn(&mut d, &grouped);
        let frame = |d: &mut Doc, clip| {
            let f = create(d, &p2, NewKind::Frame, [70.0, 0.0, 10.0, 10.0]);
            set(d, &f, Props { clip: Some(clip), fills: Some(vec![]), ..Props::default() });
            create(d, &f, NewKind::Rect, [75.0, 0.0, 30.0, 10.0]);
        };
        frame(&mut d, false);
        frame(&mut d, true);
        let snap = d.snapshot();
        let print = |i: usize| filled_x(&d.print(&snap, &snap.pages[i])).len();
        assert_eq!([print(1), print(2)], [4, 3]);
        let m = add_master(&mut d);
        set_width(&mut d, &m, 100.0);
        use_master(&mut d, &p3, Some(&m)).unwrap();
        let on_master = create(&mut d, &m, NewKind::Rect, [-20.0, 0.0, 10.0, 100.0]);
        turn(&mut d, &on_master);
        assert_eq!(filled_x(&d.render(&p3)).len(), 1);
    }

    #[test]
    fn a_layer_moved_onto_the_other_page_of_its_spread_keeps_its_place_on_the_spread() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let p3 = add_page(&mut d, None);
        set_width(&mut d, &p2, 100.0);
        let g = create(&mut d, &p2, NewKind::Frame, [95.0, 5.0, 20.0, 10.0]);
        let r = create(&mut d, &g, NewKind::Rect, [96.0, 6.0, 2.0, 2.0]);
        let mv = |d: &mut Doc, to: &str| {
            d.apply(Command::Move { ids: vec![g.clone()], parent: to.into(), index: 0 }).unwrap()
        };
        mv(&mut d, &p3);
        let s = d.snapshot();
        assert_eq!(frame(&s.pages[2].children[0]), [-5.0, 5.0, 20.0, 10.0]);
        assert_eq!(frame(&children(&s.pages[2].children[0])[0]), [-4.0, 6.0, 2.0, 2.0]);
        mv(&mut d, &p1);
        assert_eq!(frame(&d.snapshot().pages[0].children[0]), [-5.0, 5.0, 20.0, 10.0]);
        let _ = r;
    }

    #[test]
    fn a_duplicated_page_follows_its_original_with_copies_of_its_layers() {
        let (mut d, p1) = empty();
        let r = create(&mut d, &p1, NewKind::Rect, [1.0, 2.0, 3.0, 4.0]);
        let p2 = d.apply(Command::DuplicatePage { id: p1.clone() }).unwrap().remove(0);
        let s = d.snapshot();
        assert_eq!(page_ids(&d), [p1, p2]);
        assert_eq!(frame(&s.pages[1].children[0]), [1.0, 2.0, 3.0, 4.0]);
        assert_ne!(s.pages[1].children[0].id, r);
    }

    #[test]
    fn each_page_renders_and_hits_its_own_layers() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let a = create(&mut d, &p1, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let b = create(&mut d, &p2, NewKind::Ellipse, [0.0, 0.0, 10.0, 10.0]);
        assert_eq!(d.hit(&p1, 5.0, 5.0, 0.0), [a]);
        assert_eq!(d.hit(&p2, 5.0, 5.0, 0.0), [b]);
        let items = |p: &str| d.render(p).iter().filter(|o| **o == Op::EndItem).count();
        assert_eq!((items(&p1), items(&p2)), (1, 1));
        assert_ne!(d.render(&p1), d.render(&p2));
    }

    #[test]
    fn paste_without_a_target_goes_into_the_source_parent_only_on_the_same_page() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let f = create(&mut d, &p1, NewKind::Frame, [0.0, 0.0, 9.0, 9.0]);
        let r = create(&mut d, &f, NewKind::Rect, [1.0, 1.0, 2.0, 2.0]);
        d.apply(Command::Copy { ids: vec![r] }).unwrap();
        let paste = |d: &mut Doc, page: &str| {
            d.apply(Command::Paste { above: vec![], page: Some(page.into()), at: None, into: None })
                .unwrap()
                .remove(0)
        };
        let on2 = paste(&mut d, &p2);
        assert_eq!(ids(&d.snapshot().pages[1].children), [on2]);
        let on1 = paste(&mut d, &p1);
        assert_eq!(children(&d.snapshot().pages[0].children[0])[1].id, on1);
    }

    #[test]
    fn a_hidden_or_locked_master_layer_is_not_hit_and_a_hidden_one_not_drawn_on_its_pages() {
        let (mut d, p) = empty();
        let m = add_master(&mut d);
        let under = create(&mut d, &m, NewKind::Rect, [0.0, 0.0, 20.0, 20.0]);
        use_master(&mut d, &p, Some(&m)).unwrap();
        let props = |hidden, locked| Props {
            hidden: Some(hidden),
            locked: Some(locked),
            ..Props::default()
        };
        set(&mut d, &under, props(false, true));
        assert_eq!(d.master_hit(&p, 15.0, 15.0, 0.0), None);
        assert_eq!(items(&page_ops(&d)).len(), 1);
        set(&mut d, &under, props(true, false));
        assert_eq!(d.master_hit(&p, 15.0, 15.0, 0.0), None);
        assert_eq!(items(&page_ops(&d)), [] as [u32; 0]);
        assert_eq!(items(&d.render(&m)), [] as [u32; 0]);
    }

    #[test]
    fn a_master_made_with_layers_copies_what_its_page_shows() {
        let (mut d, p) = empty();
        let m = add_master(&mut d);
        let kept = create(&mut d, &m, NewKind::Rect, [0.0, 0.0, 20.0, 20.0]);
        let gone = create(&mut d, &m, NewKind::Rect, [30.0, 0.0, 20.0, 20.0]);
        create(&mut d, &p, NewKind::Ellipse, [5.0, 5.0, 5.0, 5.0]);
        use_master(&mut d, &p, Some(&m)).unwrap();
        d.apply(Command::Override { page: p.clone(), id: gone }).unwrap();
        let layers = |d: &mut Doc, like: &str| {
            let id = d
                .apply(Command::AddMaster { like: Some(like.into()), layers: true })
                .unwrap()
                .remove(0);
            let s = d.snapshot();
            let m = s.masters.iter().find(|o| o.id == id).unwrap();
            m.children.iter().map(|n| (n.id.clone(), n.override_of.clone())).collect::<Vec<_>>()
        };
        let copy = layers(&mut d, &p);
        assert_eq!(copy.len(), 3);
        assert!(copy.iter().all(|(id, o)| *id != kept && o.is_none()));
        assert_eq!(layers(&mut d, &m).len(), 2);
    }

    #[test]
    fn a_master_draws_under_the_layers_of_the_pages_that_use_it_and_is_not_hit_there() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let m = add_master(&mut d);
        let s = d.snapshot();
        assert_eq!(s.masters.len(), 1);
        assert_eq!(s.masters[0].name, "A-Master");
        assert_eq!(s.masters[0].width, s.pages[0].width);
        let under = create(&mut d, &m, NewKind::Rect, [0.0, 0.0, 20.0, 20.0]);
        let over = create(&mut d, &p1, NewKind::Ellipse, [5.0, 5.0, 5.0, 5.0]);
        use_master(&mut d, &p1, Some(&m)).unwrap();
        assert_eq!(d.snapshot().pages[0].master.as_deref(), Some(m.as_str()));
        let on = page_ops(&d);
        assert_eq!(items(&on).len(), 2);
        assert_eq!(items(&d.render(&m)), items(&on)[..1]);
        assert_eq!(items(&d.render(&p2)), [] as [u32; 0]);
        assert_eq!(hits(&d, 15.0, 15.0, 0.0), [] as [std::string::String; 0]);
        assert_eq!(hits(&d, 7.0, 7.0, 0.0), [over]);
        assert_eq!(d.hit(&m, 15.0, 15.0, 0.0), std::slice::from_ref(&under));
        assert_eq!(d.master_hit(&p1, 15.0, 15.0, 0.0), Some(under.clone()));
        assert_eq!(d.master_hit(&p2, 15.0, 15.0, 0.0), None);
        assert_eq!(
            use_master(&mut d, &p1, Some(&p2)).err(),
            Some(Error::NotFound { what: "master", id: p2.clone() })
        );
        assert_eq!(d.apply(Command::AddMaster { like: None, layers: false }).unwrap().len(), 1);
        assert_eq!(d.snapshot().masters[1].name, "B-Master");
        d.apply(Command::SetMaster { id: m.clone(), name: "Body".into() }).unwrap();
        assert_eq!(d.snapshot().masters[0].name, "Body");
        assert_eq!(
            d.apply(Command::SetMaster { id: m.clone(), name: "B-Master".into() }).err(),
            Some(Error::MasterExists { name: "B-Master".into() })
        );
    }

    #[test]
    fn new_pages_take_the_master_of_the_page_before_and_a_deleted_master_leaves_its_pages() {
        let (mut d, p1) = empty();
        let m = add_master(&mut d);
        use_master(&mut d, &p1, Some(&m)).unwrap();
        add_page(&mut d, Some(&p1));
        let dup = d.apply(Command::DuplicatePage { id: p1.clone() }).unwrap().remove(0);
        let masters = |d: &Doc| -> Vec<Option<String>> {
            d.build_snapshot().pages.iter().map(|p| p.master.clone()).collect()
        };
        assert_eq!(masters(&d), [Some(m.clone()), Some(m.clone()), Some(m.clone())]);
        assert_eq!(page_ids(&d)[1], dup);
        d.apply(Command::DeleteMasters { ids: vec![m.clone()] }).unwrap();
        assert_eq!(d.snapshot().masters, [] as [std::rc::Rc<crate::doc::draw::Page>; 0]);
        assert_eq!(masters(&d), [None, None, None]);
        d.apply(Command::Undo).unwrap();
        assert_eq!(masters(&d)[0], Some(m.clone()));
        d.apply(Command::DeletePages { ids: vec![dup] }).unwrap();
        d.apply(Command::DeleteMasters { ids: vec![m] }).unwrap();
        Doc::load(&d.save()).unwrap();
    }

    #[test]
    fn masters_are_deleted_together_as_one_step_or_not_at_all() {
        let (mut d, _) = empty();
        let add = |d: &mut Doc| {
            d.apply(Command::AddMaster { like: None, layers: false }).unwrap().remove(0)
        };
        let (a, b) = (add(&mut d), add(&mut d));
        let count = |d: &Doc| d.snapshot().masters.len();
        assert!(d.apply(Command::DeleteMasters { ids: vec![a.clone(), "x".into()] }).is_err());
        assert!(d.apply(Command::DeleteMasters { ids: vec![a.clone(), a.clone()] }).is_err());
        assert_eq!(count(&d), 2);
        d.apply(Command::DeleteMasters { ids: vec![a, b] }).unwrap();
        assert_eq!(count(&d), 0);
        d.apply(Command::Undo).unwrap();
        assert_eq!(count(&d), 2);
    }

    #[test]
    fn masters_move_among_masters_and_not_with_pages() {
        let (mut d, p) = empty();
        let [a, b, c] = [(); 3].map(|()| add_master(&mut d));
        let order = |d: &Doc| d.snapshot().masters.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
        d.apply(Command::MovePages { ids: vec![c.clone(), a.clone()], index: 0 }).unwrap();
        assert_eq!(order(&d), [&c, &a, &b].map(String::clone));
        assert_eq!(
            d.apply(Command::MovePages { ids: vec![b, p.clone()], index: 0 }).err(),
            Some(Error::NotFound { what: "master", id: p })
        );
    }

    #[test]
    fn overrides_become_page_layers_when_the_page_leaves_its_master() {
        for delete in [true, false] {
            let (mut d, p) = empty();
            let [a, b] = [add_master(&mut d), add_master(&mut d)];
            let r = create(&mut d, &a, NewKind::Rect, [0.0, 0.0, 20.0, 20.0]);
            use_master(&mut d, &p, Some(&a)).unwrap();
            let copy = d.apply(Command::Override { page: p.clone(), id: r }).unwrap().remove(0);
            if delete {
                d.apply(Command::DeleteMasters { ids: vec![a] }).unwrap();
            } else {
                use_master(&mut d, &p, Some(&b)).unwrap();
            }
            let pg = page(&d);
            assert!(pg.detached.is_empty(), "delete: {delete}");
            assert_eq!(pg.children[0].override_of, None, "delete: {delete}");
            d.apply(Command::ResetToMaster { ids: vec![p] }).unwrap();
            assert_eq!(ids(&page(&d).children), [copy], "delete: {delete}");
        }
    }

    #[test]
    fn an_overridden_master_layer_becomes_a_page_layer_until_reset_to_the_master() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let m = add_master(&mut d);
        let r = create(&mut d, &m, NewKind::Rect, [0.0, 0.0, 20.0, 20.0]);
        let top = create(&mut d, &p1, NewKind::Ellipse, [50.0, 50.0, 5.0, 5.0]);
        for p in [&p1, &p2] {
            use_master(&mut d, p, Some(&m)).unwrap();
        }
        let copy =
            d.apply(Command::Override { page: p1.clone(), id: r.clone() }).unwrap().remove(0);
        let pg = page(&d);
        assert_eq!(ids(&pg.children), [copy.clone(), top.clone()]);
        assert_eq!(pg.children[0].override_of.as_deref(), Some(r.as_str()));
        assert_eq!(frame(&pg.children[0]), [0.0, 0.0, 20.0, 20.0]);
        assert_eq!(pg.detached, std::slice::from_ref(&r));
        assert_eq!(items(&page_ops(&d)).len(), 2);
        assert_eq!(hits(&d, 15.0, 15.0, 0.0), std::slice::from_ref(&copy));
        assert_eq!(d.master_hit(&p1, 15.0, 15.0, 0.0), None);
        assert_eq!(items(&d.render(&p2)).len(), 1);
        assert_eq!(
            d.apply(Command::Override { page: p1.clone(), id: top.clone() }).err(),
            Some(Error::NotOnMaster)
        );
        d.apply(Command::Delete { ids: vec![copy.clone()] }).unwrap();
        assert_eq!(items(&page_ops(&d)).len(), 1);
        d.apply(Command::ResetToMaster { ids: vec![p1.clone()] }).unwrap();
        assert_eq!(page(&d).detached, [] as [std::string::String; 0]);
        assert_eq!(items(&page_ops(&d)).len(), 2);
        let copy =
            d.apply(Command::Override { page: p1.clone(), id: r.clone() }).unwrap().remove(0);
        d.apply(Command::ResetToMaster { ids: vec![copy] }).unwrap();
        let pg = page(&d);
        assert_eq!((ids(&pg.children), pg.detached.len()), (vec![top], 0));
        assert_eq!(d.master_hit(&p1, 15.0, 15.0, 0.0), Some(r));
    }

    #[test]
    fn a_threaded_override_reset_to_the_master_passes_its_story_on() {
        let (mut d, p) = empty();
        let m = add_master(&mut d);
        let t = fixed_text(&mut d, &m, [0.0, 0.0, 100.0, 100.0]);
        use_master(&mut d, &p, Some(&m)).unwrap();
        let copy = d.apply(Command::Override { page: p.clone(), id: t }).unwrap().remove(0);
        let f = fixed_text(&mut d, &p, [0.0, 150.0, 100.0, 100.0]);
        set_text(&mut d, &copy, "Hi");
        thread(&mut d, &copy, &f).unwrap();
        d.apply(Command::ResetToMaster { ids: vec![copy] }).unwrap();
        let (text, _, _, prev, ..) = flow(&d, &f);
        assert_eq!((text.as_str(), prev), ("Hi", None));
    }

    #[test]
    fn a_page_shows_the_side_of_its_master_spread_that_it_is_on() {
        let (d, [p1, p2, _, left, right]) = master_spread();
        assert_eq!(d.master_hit(&p1, 15.0, 5.0, 0.0), Some(right.clone()));
        assert_eq!(d.master_hit(&p2, 15.0, 5.0, 0.0), Some(left));
        assert_eq!(d.master_hit(&p2, 115.0, 5.0, 0.0), None);
        let [w, b] = [page(&d).width, page(&d).bleed].map(|v| v as f32);
        assert_eq!(filled_x(&d.render(&p1)), [[10.0, 20.0]]);
        assert_eq!(clips_x(&d.render(&p1)), [[0.0, w + b]]);
        assert_eq!(filled_x(&d.render(&p2)), [[10.0, 20.0]]);
        assert_eq!(clips_x(&d.render(&p2)), [[-b, w]]);
        let _ = right;
    }

    #[test]
    fn a_master_layer_overridden_on_a_left_page_stays_where_the_page_shows_it() {
        let (mut d, [_, p2, _, left, _]) = master_spread();
        d.apply(Command::Override { page: p2.clone(), id: left.clone() }).unwrap();
        let s = d.snapshot();
        assert_eq!(frame(&s.pages[1].children[0]), [10.0, 0.0, 10.0, 10.0]);
        assert_eq!(d.master_hit(&p2, 15.0, 5.0, 0.0), None);
    }

    #[test]
    fn with_facing_pages_a_master_gets_its_layers_on_both_pages_and_without_them_one_page() {
        let (mut d, p1) = empty();
        facing(&mut d, false);
        let p2 = add_page(&mut d, None);
        let m = add_master(&mut d);
        set_width(&mut d, &m, 100.0);
        let r = create(&mut d, &m, NewKind::Rect, [10.0, 0.0, 10.0, 10.0]);
        for p in [&p1, &p2] {
            use_master(&mut d, p, Some(&m)).unwrap();
        }
        let copies: Vec<String> = [&p1, &p2]
            .map(|p| {
                d.apply(Command::Override { page: p.clone(), id: r.clone() }).unwrap().remove(0)
            })
            .into();
        let master =
            |d: &Doc| d.snapshot().masters[0].children.iter().map(|n| frame(n)).collect::<Vec<_>>();
        let detached =
            |d: &Doc| d.snapshot().pages.iter().map(|p| p.detached.clone()).collect::<Vec<_>>();
        let of = |d: &Doc| {
            d.snapshot()
                .pages
                .iter()
                .map(|p| p.children[0].override_of.clone().unwrap())
                .collect::<Vec<_>>()
        };
        facing(&mut d, true);
        assert_eq!(master(&d), [[10.0, 0.0, 10.0, 10.0], [-90.0, 0.0, 10.0, 10.0]]);
        let l = d.snapshot().masters[0].children[1].id.clone();
        assert_eq!(detached(&d), [vec![r.clone()], vec![l.clone()]]);
        assert_eq!(of(&d), [r.clone(), l]);
        assert_eq!(ids(&d.snapshot().pages[1].children), [copies[1].clone()]);
        facing(&mut d, false);
        assert_eq!(master(&d), [[10.0, 0.0, 10.0, 10.0]]);
        assert_eq!(detached(&d), [vec![r.clone()], vec![r.clone()]]);
        assert_eq!(of(&d), [r.clone(), r]);
    }

    #[test]
    fn a_master_layer_across_the_spine_comes_back_once() {
        let (mut d, _) = empty();
        facing(&mut d, false);
        let m = add_master(&mut d);
        set_width(&mut d, &m, 100.0);
        create(&mut d, &m, NewKind::Rect, [90.0, 0.0, 20.0, 10.0]);
        facing(&mut d, true);
        create(&mut d, &m, NewKind::Rect, [-50.0, 0.0, 10.0, 10.0]);
        facing(&mut d, false);
        let frames: Vec<_> = d.snapshot().masters[0].children.iter().map(|n| frame(n)).collect();
        assert_eq!(frames, [[90.0, 0.0, 20.0, 10.0]]);
    }

    #[test]
    fn a_page_number_shows_the_number_of_its_page_and_on_a_master_its_prefix() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let p3 = add_page(&mut d, None);
        let m = add_master(&mut d);
        let marked = |d: &mut Doc, parent: &str, text: &str| {
            let t = create(d, parent, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
            d.apply(Command::SetText {
                id: t.clone(),
                text: text.replace('#', &text::PAGE_NUMBER.to_string()),
            })
            .unwrap();
            t
        };
        marked(&mut d, &p1, "#");
        marked(&mut d, &m, "Page #");
        for p in [&p2, &p3] {
            use_master(&mut d, p, Some(&m)).unwrap();
        }
        assert_eq!(run_texts(&d.render(&p1)), ["1"]);
        assert_eq!(run_texts(&d.render(&m)), ["PageA"]);
        assert_eq!(run_texts(&d.render(&p2)), ["Page2"]);
        assert_eq!(run_texts(&d.render(&p3)), ["Page3"]);
        assert_eq!(page(&d).children[0].name, "1");
        assert!(page(&d).children[0].w > 0.0);
        d.apply(Command::MovePages { ids: vec![p1.clone()], index: 2 }).unwrap();
        assert_eq!(run_texts(&d.render(&p1)), ["3"]);
        let moved = d.snapshot().pages.iter().find(|p| p.id == p1).unwrap().clone();
        assert_eq!(moved.children[0].name, "3");
    }

    #[test]
    fn a_date_marker_shows_today_in_the_format_of_the_document() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
        d.apply(Command::SetText { id: t, text: format!("on {}", text::DATE) }).unwrap();
        d.set_today(2026, 3, 9).unwrap();
        assert_eq!(run_texts(&d.render(&p)).concat(), "onMarch 9, 2026");
        assert_eq!(page(&d).children[0].name, "on March 9, 2026");
        let short = page(&d).children[0].w;
        for (f, shown) in [
            (DateFormat::German, "on9. März 2026"),
            (DateFormat::Us, "on03/09/2026"),
            (DateFormat::Dotted, "on09.03.2026"),
            (DateFormat::Iso, "on2026-03-09"),
        ] {
            d.apply(Command::SetDocument(Settings { date_format: Some(f), ..Settings::default() }))
                .unwrap();
            assert_eq!(run_texts(&d.render(&p)).concat(), shown);
            assert_eq!(d.snapshot().date_format, f);
        }
        d.set_today(2026, 12, 31).unwrap();
        assert_eq!(run_texts(&d.render(&p)).concat(), "on2026-12-31");
        d.apply(Command::SetDocument(Settings {
            date_format: Some(DateFormat::German),
            ..Settings::default()
        }))
        .unwrap();
        assert!(page(&d).children[0].w > short);
        assert_eq!(d.set_today(2026, 13, 1).err(), Some(Error::NoDate { y: 2026, m: 13, d: 1 }));
    }

    #[test]
    fn a_section_numbers_its_pages_from_its_start_in_its_style_after_its_prefix() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let p3 = add_page(&mut d, None);
        for p in [&p1, &p2, &p3] {
            let t = create(&mut d, p, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
            d.apply(Command::SetText { id: t, text: text::PAGE_NUMBER.to_string() }).unwrap();
        }
        let section = |start, style| Section { start, style, prefix: "A-".into() };
        let numbers = |d: &Doc| [&p1, &p2, &p3].map(|p| run_texts(&d.render(p)).concat());
        d.apply(Command::SetSection {
            id: p2.clone(),
            section: Some(section(4, Numbering::UpperRoman)),
        })
        .unwrap();
        assert_eq!(numbers(&d), ["1", "A-IV", "A-V"]);
        d.apply(Command::SetSection {
            id: p1.clone(),
            section: Some(section(9, Numbering::LowerRoman)),
        })
        .unwrap();
        assert_eq!(numbers(&d), ["A-ix", "A-IV", "A-V"]);
        d.apply(Command::SetSection { id: p2.clone(), section: None }).unwrap();
        assert_eq!(numbers(&d), ["A-ix", "A-x", "A-xi"]);
        d.apply(Command::Undo).unwrap();
        assert_eq!(numbers(&d), ["A-ix", "A-IV", "A-V"]);
        assert_eq!(
            d.apply(Command::SetSection {
                id: p1.clone(),
                section: Some(section(0, Numbering::Arabic)),
            })
            .err(),
            Some(Error::SectionStart { max: 9999 })
        );
        let copy = d.apply(Command::DuplicatePage { id: p2.clone() }).unwrap().remove(0);
        assert_eq!(numbers(&d), ["A-ix", "A-IV", "A-VI"]);
        assert_eq!(d.snapshot().pages[2].id, copy);
        assert!(d.snapshot().pages[2].section.is_none());
        d.apply(Command::SetSection { id: p2.clone(), section: None }).unwrap();
        assert_eq!(numbers(&d), ["A-ix", "A-x", "A-xii"]);
        assert_eq!(d.snapshot().labels, ["A-ix", "A-x", "A-xi", "A-xii"]);
    }

    #[test]
    fn a_master_page_number_wider_than_the_prefix_refits_its_text_on_the_page() {
        let (mut d, _) = empty();
        let mut last = String::new();
        for _ in 0..11 {
            last = add_page(&mut d, None);
        }
        let m = add_master(&mut d);
        let t = create(&mut d, &m, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
        d.apply(Command::SetText { id: t, text: format!("Page {}", text::PAGE_NUMBER) }).unwrap();
        use_master(&mut d, &last, Some(&m)).unwrap();
        assert_eq!(run_texts(&d.render(&last)), ["Page12"]);
    }

    #[test]
    fn a_master_text_draws_what_fits_with_the_number_of_the_page() {
        let (mut d, p) = empty();
        let m = add_master(&mut d);
        d.apply(Command::SetMaster { id: m.clone(), name: "WWW-Wide".into() }).unwrap();
        let t = fixed_text(&mut d, &m, [0.0, 0.0, 40.0, 60.0]);
        set_text(
            &mut d,
            &t,
            &["a", "b", "c", "d"].map(|c| format!("{} {c}", text::PAGE_NUMBER)).join("\n"),
        );
        use_master(&mut d, &p, Some(&m)).unwrap();
        assert_eq!(run_texts(&d.render(&p)), ["1a", "1b", "1c"]);
    }
}
